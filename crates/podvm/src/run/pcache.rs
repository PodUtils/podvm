//! TODO/machine.md T-2127. The translation cache of qemu-user for a
//! foreign image.
//!
//! podvm's qemu-user (QEMU 11.1.3 with the series `patches/qemu-11.1.3/warm/`
//! of the branch `wip/qemu-patches`) keeps the host code of each block that
//! it translates in a file of the directory `QEMU_PCACHE`, and a later
//! process takes a block from there when its guest bytes are equal. A build
//! runs the same programs hundreds of times, so the second process of a
//! compiler, and the next run of the image, skip that work (1.72 to 1.96
//! times as fast on the riscv64 xz build, docs/cross-arch.md). A stock
//! qemu-user ignores the variable, so podvm sets it for each run that its
//! qemu-user serves: the userns binfmt rung and the emulate tier.
//!
//! ⛔ The cache is code that qemu runs, and qemu-user runs in the process
//! of the payload, so the payload can write the cache. A directory that two
//! images share would let one image put code into the runs of the other.
//! So each image has its own directory, under the store:
//! `<store>/pcache/<QEMU>-<CPU>/<IMAGE>/`, where QEMU is the SHA-256 of the
//! emulator file, CPU the host CPU model (the cache holds code for the CPU
//! features of the host) and IMAGE the manifest digest. Each component is
//! a directory of this user with mode 0700, never a symbolic link; else the
//! run goes on without the cache and one line says why. qemu itself takes
//! the lock of the file (flock), so podvm takes none. The payload sees the
//! directory at [`GUEST`]; qemu (0011) keeps the variable out of the
//! payload's environment. `PODVM_PCACHE=0` turns the cache off, and a
//! caller's own `-e QEMU_PCACHE=...` wins.

use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Path, PathBuf};

/// The variable of the caller: `0` turns the cache off.
pub const VAR: &str = "PODVM_PCACHE";
/// Where the payload's root has the cache directory.
pub const GUEST: &str = "/.podvm-pcache";
/// The variable of qemu-user.
const QEMU_VAR: &str = "QEMU_PCACHE";

unsafe extern "C" {
    fn geteuid() -> u32;
}

/// The cache directory of one run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Pcache {
    host: PathBuf,
}

/// Is the cache on for this run: `PODVM_PCACHE` is not `0`, and the
/// payload's environment (`-e`, the image) sets no `QEMU_PCACHE`?
pub(super) fn wanted(podvm_var: Option<&str>, payload_env: &[String]) -> bool {
    podvm_var != Some("0")
        && !payload_env
            .iter()
            .any(|e| e.starts_with(&format!("{QEMU_VAR}=")))
}

/// Give the run the cache of its foreign image under `qemu`: the volume
/// at [`GUEST`] and `QEMU_PCACHE` in `env`. Nothing where the cache is off,
/// where no qemu of podvm serves the run, where `--podvm-volume-base` holds
/// each volume of the run under a base of the caller, or where the
/// directory is not private (then one line on stderr names the reason).
pub(super) fn attach(
    verb: &str,
    store_root: &Path,
    qemu: Option<PathBuf>,
    record: &podvm_image::Record,
    o: &mut super::Opts,
    env: &mut Vec<String>,
) {
    let Some(qemu) = qemu else { return };
    if !wanted(std::env::var(VAR).ok().as_deref(), env) || o.volume_base.is_some() {
        return;
    }
    let off = |why: String| {
        eprintln!(
            "podvm {verb}: the translation cache of qemu-user is off for this run: {why} \
             (TODO/machine.md T-2127)"
        );
    };
    let id = match crate::assets::sha256_file(&qemu) {
        Ok(h) => h,
        Err(why) => return off(why),
    };
    let cpu = std::fs::read_to_string("/proc/cpuinfo").unwrap_or_default();
    let parts = components(&id, &cpu_model(&cpu), &record.manifest_digest);
    match private(&store_root.join("pcache"), &parts) {
        Ok(host) => apply(&Pcache { host }, &mut o.volumes, env),
        Err(why) => off(why),
    }
}

/// The two names under `<store>/pcache`: `QEMU-CPU` and `IMAGE`.
pub(super) fn components(qemu_sha: &str, cpu: &str, digest: &str) -> [String; 2] {
    let hex = |s: &str| -> String {
        s.chars()
            .filter(char::is_ascii_hexdigit)
            .take(16)
            .collect::<String>()
            .to_ascii_lowercase()
    };
    let image = hex(digest.strip_prefix("sha256:").unwrap_or(digest));
    let mut slug = String::new();
    for c in cpu.chars().take(64) {
        let c = if c.is_ascii_alphanumeric() { c } else { '-' };
        if !(c == '-' && slug.ends_with('-')) {
            slug.push(c);
        }
    }
    let slug = slug.trim_matches('-');
    let slug = if slug.is_empty() { "cpu" } else { slug };
    let image = if image.is_empty() {
        "image".into()
    } else {
        image
    };
    [format!("{}-{slug}", hex(qemu_sha)), image]
}

/// The host CPU model of `/proc/cpuinfo`: `model name` (x86), else
/// `CPU part` with `CPU implementer` (arm64), else `uarch` (riscv), else
/// an empty string.
pub(super) fn cpu_model(cpuinfo: &str) -> String {
    let field = |key: &str| {
        cpuinfo.lines().find_map(|l| {
            let (k, v) = l.split_once(':')?;
            (k.trim() == key).then(|| v.trim().to_string())
        })
    };
    if let Some(m) = field("model name") {
        return m;
    }
    match (field("CPU implementer"), field("CPU part")) {
        (Some(i), Some(p)) => format!("arm {i} {p}"),
        _ => field("uarch").unwrap_or_default(),
    }
}

/// Make `base/parts...` where it is not there, each new component with
/// mode 0700, and check each component: a directory (not a link) of this
/// user that nobody else can enter. Ok gives the leaf.
fn private(base: &Path, parts: &[String]) -> Result<PathBuf, String> {
    // SAFETY: geteuid cannot fail.
    let euid = unsafe { geteuid() };
    let mut dir = base.to_path_buf();
    for p in std::iter::once(None).chain(parts.iter().map(Some)) {
        if let Some(p) = p {
            dir.push(p);
        }
        match std::fs::DirBuilder::new().mode(0o700).create(&dir) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(format!("{}: {e}", dir.display())),
        }
        let m = std::fs::symlink_metadata(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        if !m.file_type().is_dir() {
            return Err(format!("{} is not a directory", dir.display()));
        }
        if m.uid() != euid || m.mode() & 0o077 != 0 {
            return Err(format!(
                "{} has the owner {} and the mode {:o}, not this user ({euid}) and 0700",
                dir.display(),
                m.uid(),
                m.mode() & 0o7777
            ));
        }
    }
    Ok(dir)
}

impl Pcache {
    /// The volume of the directory at [`GUEST`].
    pub(super) fn volume(&self) -> podvm_enter::userland::Volume {
        podvm_enter::userland::Volume {
            guest: GUEST.to_string(),
            host: self.host.to_string_lossy().into_owned(),
        }
    }
}

/// Add the volume and `QEMU_PCACHE`: the first qemu reads the variable,
/// and qemu gives it to each program that it starts.
fn apply(pc: &Pcache, volumes: &mut Vec<podvm_enter::userland::Volume>, env: &mut Vec<String>) {
    volumes.push(pc.volume());
    env.push(format!("{QEMU_VAR}={GUEST}"));
}

#[cfg(test)]
#[path = "pcache_tests.rs"]
mod tests;
