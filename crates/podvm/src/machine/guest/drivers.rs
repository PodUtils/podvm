//! TODO/machine.md T-2269 (PodUtils/podvm#782 part 1): which drivers a
//! guest kernel builds in, on the host and in the guest.
//!
//! On the host, a kernel that a variable names (`PODVM_MACHINE_KERNEL`,
//! `PODVM_MACHINE_KERNEL_<ARCH>`) has no pin. podvm reads its config:
//!
//! 1. the file of [`CONFIG_VAR`], where the caller sets it;
//! 2. else the podos manifest beside the kernel (`TARGET-artifact.json`,
//!    schema `podos-artifact-1`) whose file of the role `kernel` has the
//!    SHA-256 of the kernel file, and its file of the role `kconfig`,
//!    checked against the SHA-256 of the manifest;
//! 3. else podvm does not know the drivers ([`Known::Unknown`]), with the
//!    true cause.
//!
//! `pod_guest::modloop::Tree` reads the config, as for the kernel of an
//! image ([`super::kernel_image`]). A driver is built in where its symbol
//! is `y`. A driver of `=m` is not there: podvm has no module file of
//! such a kernel. A config that does not match its manifest is refused,
//! not trusted, and a config of another architecture is refused too. A
//! wrong config only changes what podvm tries: the steps of the guest
//! probe the drivers again ([`probe`]).
//!
//! In the guest, `guest-9p` and `guest-net` read `/proc/filesystems` and
//! `/sys/bus/virtio/drivers` first, and load a module of `/podvm/modules`
//! only for a driver that is not there ([`missing`]). `guest-disk` and
//! `guest-root` read `/proc/filesystems` for ext4 and overlay before they
//! mount the root ([`fs_there`]); `guest-tty` names the absent virtio
//! console.

use std::io::Read;
use std::path::Path;

use pod_guest::modloop::{Tree, Want};

use super::arch::Arch;
use super::kernel::Assets;

/// The variable that names the config of the kernel of a kernel variable.
pub const CONFIG_VAR: &str = "PODVM_MACHINE_KERNEL_CONFIG";
/// The longest kernel file that podvm hashes (as `kernel_image`).
const MAX_KERNEL: u64 = 256 << 20;
/// The longest config; a config of podos has some 160 KB.
const MAX_CONFIG: u64 = 4 << 20;
/// The most manifests of one directory that podvm reads.
const MAX_MANIFESTS: usize = 64;

/// What podvm knows of the drivers of the kernel of a guest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Known {
    /// The podos pin ([`super::kernel_podos`]): each driver of a guest is
    /// built in; the engine has no pinned modules for it.
    Pin,
    /// A kernel with its own module files (the Alpine pin, the kernel of
    /// the image, the pvm tier): the module lists of [`Assets`] decide.
    Modules,
    /// A kernel of a variable whose config podvm read.
    Config(Set),
    /// A kernel of a variable whose drivers podvm cannot read: the cause,
    /// and the SHA-256 of the kernel file.
    Unknown { why: String, sha256: String },
}

impl Known {
    /// The SHA-256 of a kernel of a variable, for the fingerprint of a
    /// saved state (TODO/machine.md T-2269); none for a pinned kernel.
    pub fn sha256(&self) -> Option<&str> {
        match self {
            Known::Config(s) => Some(&s.sha256),
            Known::Unknown { sha256, .. } => Some(sha256),
            Known::Pin | Known::Modules => None,
        }
    }
}

/// A group of drivers of a step of a guest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Nine,
    Root,
    Net,
    Console,
    Engine,
}

/// The groups, in the order of [`Set`].
pub const GROUPS: [Group; 5] = [
    Group::Nine,
    Group::Root,
    Group::Net,
    Group::Console,
    Group::Engine,
];

impl Group {
    fn wants(self) -> Vec<Want> {
        use super::kernel_image as k;
        let g = match self {
            Group::Nine => &k::NINE,
            Group::Root => &k::ROOT,
            Group::Net => &k::NET,
            Group::Console => &k::CONSOLE,
            // The module list of the engine, one table with its symbols.
            // `crc32c_generic` is a soft dependency only (engine::TOP).
            Group::Engine => {
                let by = "--podvm-engine";
                return super::engine::TOP
                    .iter()
                    .map(|(n, s)| match *n {
                        "crc32c_generic" => Want::optional(n, by).with_symbol(s),
                        _ => Want::need(n, by).with_symbol(s),
                    })
                    .collect();
            }
        };
        g.need.iter().map(|n| Want::need(n, g.what)).collect()
    }
}

/// The drivers of a config: for each group of [`GROUPS`], `None` where
/// each of its drivers is built in, else the words of what is not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Set {
    /// The SHA-256 of the kernel file (lower-case hex).
    pub sha256: String,
    /// The config file, for the lines.
    pub source: String,
    lack: [Option<String>; 5],
}

impl Set {
    /// The drivers of the config text `config` (of the file `source`) of
    /// the kernel of SHA-256 `sha256` of a guest of `arch`.
    pub fn parse(config: &str, source: &str, sha256: &str, arch: Arch) -> Result<Set, String> {
        if !config.lines().any(|l| l.starts_with("CONFIG_")) {
            return Err(format!(
                "{source} is not a kernel config: it has no CONFIG_ line"
            ));
        }
        let tree = Tree::parse("", None, Some(config))
            .map_err(|f| format!("{source}: {}", f.failure()))?;
        let symbol = arch_symbol(arch);
        if tree.config(symbol) != Some("y") {
            return Err(format!(
                "{source} is not a config of a linux/{} kernel: CONFIG_{symbol} is not y",
                arch.oci()
            ));
        }
        let mut lack: [Option<String>; 5] = Default::default();
        for (i, g) in GROUPS.iter().enumerate() {
            let c = tree
                .closure(&g.wants())
                .map_err(|f| format!("{source}: {}", f.failure()))?;
            if !c.missing.is_empty() {
                let words: Vec<String> = c.missing.iter().map(|m| m.to_string()).collect();
                lack[i] = Some(format!(
                    "the kernel config {source} does not build in {}",
                    words.join(", ")
                ));
            }
        }
        Ok(Set {
            sha256: sha256.to_string(),
            source: source.to_string(),
            lack,
        })
    }

    /// Why the kernel lacks `g`, or `None` where it builds `g` in.
    pub fn lack(&self, g: Group) -> Option<&str> {
        let i = GROUPS.iter().position(|x| *x == g).unwrap_or(0);
        self.lack[i].as_deref()
    }
}

/// The config symbol of the architecture of a guest of `arch`.
pub fn arch_symbol(arch: Arch) -> &'static str {
    match arch {
        Arch::Amd64 => "X86_64",
        Arch::Arm64 => "ARM64",
        Arch::Riscv64 => "RISCV",
        Arch::Loong64 => "LOONGARCH",
        Arch::Ppc64le => "PPC64",
        Arch::S390x => "S390",
    }
}

/// A regular file of at most `max` bytes, opened with no wait (a FIFO or a
/// device does not hold the run) and with no link followed at its last
/// part; each check is made on the open file.
fn read_plain(p: &Path, max: u64) -> Result<Vec<u8>, String> {
    use podvm_probe::sys::{O_NOFOLLOW, O_NONBLOCK};
    use std::os::unix::fs::OpenOptionsExt;
    let f = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags((O_NONBLOCK | O_NOFOLLOW) as i32)
        .open(p)
        .map_err(|e| match e.raw_os_error() {
            Some(40) => format!(
                "{} is a symbolic link, which podvm does not follow",
                p.display()
            ),
            _ => format!("{}: {e}", p.display()),
        })?;
    let m = f.metadata().map_err(|e| format!("{}: {e}", p.display()))?;
    if !m.is_file() {
        return Err(format!("{} is not a regular file", p.display()));
    } else if m.len() > max {
        return Err(format!("{}: {} bytes, over {max}", p.display(), m.len()));
    }
    let mut v = Vec::new();
    f.take(max + 1)
        .read_to_end(&mut v)
        .map_err(|e| format!("{}: {e}", p.display()))?;
    if v.len() as u64 > max {
        return Err(format!("{}: more than {max} bytes", p.display()));
    }
    Ok(v)
}

/// The text of a config file.
fn config_text(p: &Path) -> Result<String, String> {
    String::from_utf8(read_plain(p, MAX_CONFIG)?)
        .map_err(|_| format!("{} is not UTF-8 text", p.display()))
}

/// The SHA-256 of the kernel file `p`.
fn sha256_of(p: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let f = std::fs::File::open(p).map_err(|e| format!("{}: {e}", p.display()))?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    let mut r = f.take(MAX_KERNEL + 1);
    let mut seen = 0u64;
    loop {
        let n = match r.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(format!("{}: {e}", p.display())),
        };
        seen += n as u64;
        if seen > MAX_KERNEL {
            return Err(format!("{}: more than {MAX_KERNEL} bytes", p.display()));
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// The config of the kernel of SHA-256 `sha` from a podos manifest in
/// `dir`: `Ok(None)` where no manifest names the kernel; `Err` where the
/// manifest that names it has no config or a config of other bytes.
pub fn of_manifest(dir: &Path, sha: &str) -> Result<Option<(String, String)>, String> {
    use pod_release::manifest::{self, Role};
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(None);
    };
    let mut names: Vec<String> = entries
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.ends_with("-artifact.json") && !n.starts_with('.'))
        .collect();
    names.sort();
    for name in names.into_iter().take(MAX_MANIFESTS) {
        let path = dir.join(&name);
        // A manifest that does not read or parse is not the one of this
        // kernel: the next one can be.
        let Ok(bytes) = read_plain(&path, manifest::MOST) else {
            continue;
        };
        let Ok(m) = manifest::read(&bytes, &pod_release::sha256(&bytes)) else {
            continue;
        };
        if !m.of_role(Role::Kernel).any(|e| e.sha256 == sha) {
            continue;
        }
        let shown = path.display();
        let Some(conf) = m.of_role(Role::Kconfig).next() else {
            return Err(format!(
                "the podos manifest {shown} of the kernel names no config"
            ));
        };
        let opened = m.open(dir, &conf.asset).map_err(|e| {
            format!(
                "the podos manifest {shown} names the kernel, and its config {}: {}; podvm \
                 does not trust the config",
                conf.asset,
                e.why()
            )
        })?;
        let mut text = String::new();
        opened
            .file
            .take(MAX_CONFIG + 1)
            .read_to_string(&mut text)
            .map_err(|e| format!("{}: {e}", dir.join(&conf.asset).display()))?;
        if text.len() as u64 > MAX_CONFIG {
            return Err(format!("{}: over {MAX_CONFIG} bytes", conf.asset));
        }
        return Ok(Some((dir.join(&conf.asset).display().to_string(), text)));
    }
    Ok(None)
}

/// The kernel file `kernel` that the variable `var` names for a guest of
/// `arch`: hashed once, checked against the record of its first use
/// (`label`, TODO/cli.md T-1667), and what podvm knows of its drivers.
/// `Err` where the file does not read or changed, and where [`CONFIG_VAR`]
/// is set and its file does not serve: the caller asked for it by name.
pub fn of_variable(
    store_root: &Path,
    label: &str,
    kernel: &Path,
    var: &str,
    arch: Arch,
) -> Result<Known, String> {
    let sha = sha256_of(kernel).map_err(|e| format!("{var}: {e}"))?;
    crate::assets::verify_hashed(store_root, label, kernel, None, &sha)
        .map_err(|e| format!("{var}: {e}"))?;
    let config = std::env::var_os(CONFIG_VAR).filter(|v| !v.is_empty());
    of_kernel_with(kernel, &sha, var, arch, config.as_deref().map(Path::new))
}

/// The drivers of the kernel file `kernel` of SHA-256 `sha`, with the
/// value of [`CONFIG_VAR`] (`config`).
pub fn of_kernel_with(
    kernel: &Path,
    sha: &str,
    var: &str,
    arch: Arch,
    config: Option<&Path>,
) -> Result<Known, String> {
    let sha = sha.to_string();
    if let Some(p) = config {
        let text = config_text(p).map_err(|e| format!("{CONFIG_VAR}: {e}"))?;
        let set = Set::parse(&text, &p.display().to_string(), &sha, arch)
            .map_err(|e| format!("{CONFIG_VAR}: {e}"))?;
        return Ok(Known::Config(set));
    }
    let dir = kernel.parent().unwrap_or(Path::new("."));
    let unknown = |why: String| Known::Unknown {
        why,
        sha256: sha.clone(),
    };
    Ok(match of_manifest(dir, &sha) {
        Ok(Some((source, text))) => match Set::parse(&text, &source, &sha, arch) {
            Ok(set) => Known::Config(set),
            Err(e) => unknown(format!("podvm cannot read the drivers of {var}: {e}")),
        },
        Ok(None) => unknown(format!(
            "podvm cannot read the drivers of the kernel of {var}: no podos manifest \
             (*-artifact.json) beside it names its SHA-256, and {CONFIG_VAR} is not set"
        )),
        Err(e) => unknown(e),
    })
}

mod probe;
mod serves;
pub use probe::*;
pub use serves::*;

#[cfg(test)]
#[path = "drivers_tests.rs"]
mod tests;
