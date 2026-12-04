//! TODO/machine.md T-2121: the emulator of a guest of another
//! architecture than x86_64, from the static QEMU of PodUtils/static-pkgs.
//!
//! The emulator on PATH serves where its version is at least the minimum
//! of the row ([`super::arch::Spec::min_qemu`]). Elsewhere podvm fetches the
//! store copy: the archive of the emulator (`static-pkgs-qemu-system`, or
//! `qemu-system-aarch64` of `static-pkgs-qemu`) and the firmware of the
//! guest out of the archive `data` of `static-pkgs-qemu`, each pinned by
//! its SHA-256 and length in `pod-services` (podcrates `v0.88.0`, the
//! release `qemu-11.1.3.1`). The emulator file is checked again against
//! its own SHA-256 and length as it lands; a firmware file is covered by
//! the digest of its archive. The copy is written into a directory beside
//! its place and renamed in one step, under a lock: a fetch that stops
//! leaves no half copy that a later run trusts.
//!
//! The static emulator finds its firmware in `bin/../share/qemu` of its
//! own place, so the copy keeps that layout.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::arch::{Arch, Spec};

/// The longest wait for the fetch of another run.
const LOCK_WAIT: Duration = Duration::from_secs(900);

/// The firmware archive.
const DATA_SERVICE: &str = "static-pkgs-qemu";
const DATA: &str = "data";

/// Where the store copy of `arch` comes from on a host of `host`: the
/// service and its endpoint; none where `pod-services` pins no static
/// emulator for the pair.
pub fn source(arch: Arch, host: Arch) -> Option<(&'static str, String)> {
    let host = match host {
        Arch::Amd64 => "amd64",
        Arch::Arm64 => "arm64",
        _ => return None,
    };
    match arch {
        Arch::Amd64 => None,
        Arch::Arm64 if host == "amd64" => Some(("static-pkgs-qemu", "qemu-system-aarch64".into())),
        Arch::Arm64 => None,
        _ => Some((
            "static-pkgs-qemu-system",
            format!("{}-{host}", arch.spec().emulator),
        )),
    }
}

/// The own pin of a member: its SHA-256 and its length.
pub type MemberPin = Option<(String, u64)>;

/// A member of an archive: its path in the archive, its place under the
/// root of the copy, and its own pin where the service has one.
pub type Member = (String, String, MemberPin);

/// One archive and the members that the copy takes from it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Archive {
    pub url: String,
    pub sha256: String,
    pub bytes: u64,
    pub members: Vec<Member>,
}

fn svc(id: &str) -> Result<&'static pod_services::Service, String> {
    pod_services::get(id).ok_or_else(|| format!("pod-services has no service {id}"))
}

fn text(s: &pod_services::Service, name: &str) -> Result<String, String> {
    s.text(name)
        .map(str::to_string)
        .ok_or_else(|| format!("the service {} has no fact {name}", s.id()))
}

fn bytes(s: &pod_services::Service, name: &str) -> Result<u64, String> {
    s.int(name)
        .and_then(|n| u64::try_from(n).ok())
        .filter(|n| *n > 0)
        .ok_or_else(|| format!("the service {} has no length fact {name}", s.id()))
}

/// The two archives of the copy of `spec` from `(service, endpoint)`: the
/// emulator, then its firmware (none where the row needs none).
pub fn plan(spec: &Spec, service: &str, endpoint: &str) -> Result<Vec<Archive>, String> {
    let s = svc(service)?;
    let e = s
        .endpoint(endpoint)
        .ok_or_else(|| format!("the service {service} has no endpoint {endpoint}"))?;
    let member = text(s, &format!("{endpoint}-member"))?;
    let bin = Archive {
        url: e.url(),
        sha256: text(s, &format!("{endpoint}-sha256"))?,
        bytes: bytes(s, &format!("{endpoint}-bytes"))?,
        members: vec![(
            member,
            format!("bin/{}", spec.emulator),
            Some((
                text(s, &format!("{endpoint}-bin-sha256"))?,
                bytes(s, &format!("{endpoint}-bin-bytes"))?,
            )),
        )],
    };
    let mut v = vec![bin];
    if !spec.firmware.is_empty() {
        let d = svc(DATA_SERVICE)?;
        let e = d
            .endpoint(DATA)
            .ok_or_else(|| format!("the service {DATA_SERVICE} has no endpoint {DATA}"))?;
        v.push(Archive {
            url: e.url(),
            sha256: text(d, "data-sha256")?,
            bytes: bytes(d, "data-bytes")?,
            members: spec
                .firmware
                .iter()
                .map(|f| (format!("./share/qemu/{f}"), format!("share/qemu/{f}"), None))
                .collect(),
        });
    }
    Ok(v)
}

/// The root of the copy of `endpoint` in `store_root`: the digest of its
/// archive names it, so a new pin is a new copy.
pub fn root(store_root: &Path, endpoint: &str, sha256: &str) -> PathBuf {
    store_root
        .join("machine")
        .join("qemu")
        .join(format!("{endpoint}-{}", sha256.get(..16).unwrap_or(sha256)))
}

/// True where each member of each archive is in `root`.
fn complete(root: &Path, archives: &[Archive]) -> bool {
    archives.iter().all(|a| {
        a.members.iter().all(|(_, at, pin)| {
            std::fs::metadata(root.join(at))
                .is_ok_and(|m| m.is_file() && pin.as_ref().is_none_or(|(_, n)| m.len() == *n))
        })
    })
}

/// The emulator of `spec` in the store, fetched where it is not there.
/// `verb` names the command in the line before a fetch.
pub fn ensure(store_root: &Path, verb: &str, spec: &Spec) -> Result<PathBuf, String> {
    let (service, endpoint) = source(spec.arch, Arch::host()).ok_or_else(|| {
        format!(
            "pod-services pins no static {} for this host (TODO/machine.md T-2121)",
            spec.emulator
        )
    })?;
    let archives = plan(spec, service, &endpoint)?;
    let root = root(store_root, &endpoint, &archives[0].sha256);
    let bin = root.join("bin").join(spec.emulator);
    if complete(&root, &archives) {
        return Ok(bin);
    }
    let parent = root.parent().unwrap_or(store_root);
    std::fs::create_dir_all(parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    let lock_path = parent.join(".lock");
    let _lock = pod_core::lock::FileLock::lock_within(
        &lock_path,
        pod_core::lock::Mode::Exclusive,
        LOCK_WAIT,
    )
    .map_err(|e| format!("the lock {}: {e}", lock_path.display()))?;
    if complete(&root, &archives) {
        return Ok(bin);
    }
    let total: u64 = archives.iter().map(|a| a.bytes).sum();
    crate::assets::space_floor(parent, "the static emulator of a foreign guest", 8 * total)?;
    let fsize = podvm_probe::sys::prlimit(podvm_probe::sys::RLIMIT_FSIZE)
        .map(|(cur, _)| cur)
        .map_err(|e| format!("prlimit(RLIMIT_FSIZE) could not be read: {}", e.name()))?;
    let wanted = if spec.min_qemu == (0, 0) {
        spec.emulator.to_string()
    } else {
        format!(
            "{} of QEMU {} or later",
            spec.emulator,
            version_text(spec.min_qemu)
        )
    };
    eprintln!(
        "podvm {verb}: machine tier: no {wanted} on PATH; podvm fetches the static {} of \
         PodUtils/static-pkgs and its firmware ({} MiB, pinned by SHA-256) into {} \
         (TODO/machine.md T-2121)",
        spec.emulator,
        total.div_ceil(1 << 20),
        root.display()
    );
    let part = root.with_extension(format!("part-{}", super::init::nonce()?));
    let made = fetch_all(&part, &archives, fsize);
    if let Err(e) = made {
        let _ = std::fs::remove_dir_all(&part);
        return Err(e);
    }
    let _ = std::fs::remove_dir_all(&root);
    std::fs::rename(&part, &root).map_err(|e| format!("{}: {e}", root.display()))?;
    Ok(bin)
}

/// `X.Y`.
pub fn version_text(v: (u32, u32)) -> String {
    format!("{}.{}", v.0, v.1)
}

fn fetch_all(part: &Path, archives: &[Archive], fsize: u64) -> Result<(), String> {
    std::fs::create_dir_all(part).map_err(|e| format!("{}: {e}", part.display()))?;
    for (i, a) in archives.iter().enumerate() {
        let download = part.join(format!(".download-{i}"));
        let mut origin = crate::windows::origin::Http { url: a.url.clone() };
        let ceiling = pod_guest::fetch::Ceiling {
            max_bytes: a.bytes,
            fsize,
        };
        pod_guest::fetch::store(
            &mut origin,
            &download,
            Some(&a.sha256),
            ceiling,
            crate::windows::origin::TRIES,
        )
        .map_err(|e| format!("{}: {e}", a.url))?;
        let f =
            std::fs::File::open(&download).map_err(|e| format!("{}: {e}", download.display()))?;
        unpack(a, f, part)?;
        std::fs::remove_file(&download).map_err(|e| format!("{}: {e}", download.display()))?;
    }
    Ok(())
}

/// True where the tar path `entry` names `want`, with or without `./`.
fn same(entry: &[u8], want: &str) -> bool {
    let trim = |p: &[u8]| -> Vec<u8> { p.strip_prefix(b"./").unwrap_or(p).to_vec() };
    trim(entry) == trim(want.as_bytes())
}

/// Each member of `a` out of the tar.gz `input` into `root`: a regular
/// file, at most its pinned length, with its pinned SHA-256 where it has
/// one. A member that is absent, twice or of another type is a refusal.
pub fn unpack(a: &Archive, input: impl Read, root: &Path) -> Result<(), String> {
    use sha2::Digest;
    use std::io::Write;
    use std::os::unix::fs::PermissionsExt;
    let mut got = vec![false; a.members.len()];
    let mut tar = tar::Archive::new(flate2::read::GzDecoder::new(input));
    let entries = tar
        .entries()
        .map_err(|e| format!("{}: not a tar.gz archive: {e}", a.url))?;
    for e in entries {
        let mut e = e.map_err(|e| format!("{}: a damaged entry: {e}", a.url))?;
        let path = e.path_bytes().into_owned();
        let Some(i) = a.members.iter().position(|(m, _, _)| same(&path, m)) else {
            continue;
        };
        let (member, at, pin) = &a.members[i];
        if got[i] {
            return Err(format!("{}: {member} is in it twice", a.url));
        }
        if !e.header().entry_type().is_file() {
            return Err(format!("{}: {member} is not a regular file", a.url));
        }
        let dest = root.join(at);
        let dir = dest.parent().unwrap_or(root);
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        let max = pin.as_ref().map_or(64 << 20, |(_, n)| *n);
        let mut out =
            std::fs::File::create(&dest).map_err(|e| format!("{}: {e}", dest.display()))?;
        let mut h = sha2::Sha256::new();
        let mut buf = vec![0u8; 1 << 16];
        let mut input = (&mut e).take(max + 1);
        let mut n = 0u64;
        loop {
            let k = input
                .read(&mut buf)
                .map_err(|e| format!("{}: {member}: {e}", a.url))?;
            if k == 0 {
                break;
            }
            h.update(&buf[..k]);
            out.write_all(&buf[..k])
                .map_err(|e| format!("{}: {e}", dest.display()))?;
            n += k as u64;
        }
        let sum: String = h.finalize().iter().map(|b| format!("{b:02x}")).collect();
        let bad = match pin {
            Some((sha, len)) => n != *len || sum != *sha,
            None => n > max,
        };
        if bad {
            drop(out);
            let _ = std::fs::remove_file(&dest);
            return Err(format!(
                "{}: {member} gave {n} bytes with the SHA-256 {sum}, not the pin {}",
                a.url,
                pin.as_ref()
                    .map_or(format!("of at most {max} bytes"), |(s, l)| format!(
                        "of {l} bytes with {s}"
                    ))
            ));
        }
        let mode = if at.starts_with("bin/") { 0o755 } else { 0o644 };
        std::fs::set_permissions(&dest, std::fs::Permissions::from_mode(mode))
            .map_err(|e| format!("{}: {e}", dest.display()))?;
        got[i] = true;
    }
    match a.members.iter().zip(&got).find(|(_, g)| !**g) {
        Some(((m, _, _), _)) => Err(format!("{}: it holds no {m}", a.url)),
        None => Ok(()),
    }
}

/// The major and the minor version of an emulator on PATH, from its
/// `--version` line; none where it gives no version. The parse is the one
/// of `windows doctor` (`release_of`); pod-guest keeps a private second one
/// (`warm::live::version`), and podcrates is asked for one public parse.
pub fn version_of(emulator: &Path) -> Option<(u32, u32)> {
    let line = pod_guest::warm::qemu_version(emulator).ok()?;
    crate::windows::doctor_more::release_of(&line)
}

#[cfg(test)]
#[path = "qemu_store_tests.rs"]
mod tests;
