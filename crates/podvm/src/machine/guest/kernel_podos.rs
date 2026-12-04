//! TODO/machine.md T-2197: the guest kernels of the machine tier come from
//! podos releases (the owner's ruling "Ownership of the distribution",
//! `docs/decisions.md`, 2026-12-03).
//!
//! The pins are the service `podos-kernels` of `pod-services` (podcrates
//! `v0.88.0`: the release `kernels-20261202-656c3b3`): for each kernel
//! file the URL, its SHA-256 and its length. podvm keeps no second table.
//! The row of each architecture in [`super::arch::TABLE`] names its
//! endpoint: `pvm-guest-bzimage` for x86_64 (one kernel under KVM, PVM and
//! TCG; the bzImage boots with SeaBIOS and with qboot), and `tcg-ARCH` for
//! each other architecture. The release has no `native-arm64` pin yet, so an
//! arm64 guest under KVM boots `tcg-arm64-Image` too (PodUtils/podos#7 names
//! both for KVM) until the repin of COORD-295 (PodUtils/podvm#742).
//!
//! Each kernel of the release is built with no module support
//! (`# CONFIG_MODULES is not set` in each `TARGET-config` of the release,
//! read 2026-12-03): each driver of a guest (virtio-net, virtio-blk, 9p,
//! the balloon, ext4, overlayfs, vsock, the 8250 UART) is built in, so a
//! guest of a podos kernel loads no module ([`Assets::built_in`]).
//!
//! The fetch is `pod_guest::fetch::store`: the bytes go to `NAME.part`
//! under its lock, a break resumes by `Range`, more bytes than the pinned
//! length are a refusal, and the file gets its name only after its SHA-256
//! is the pin. A file of the store is hashed again at each use: a damaged
//! file goes, with one line, and the kernel is fetched again.
//!
//! The second path ([`Fetch::Unreachable`]): where the release cannot be
//! read (no route, a refusing proxy, a status), x86_64 and arm64 guests
//! boot the Alpine netboot kernel of [`super::kernel`] and
//! [`super::kernel_arm64`]. Bytes that are not the pin are never a second
//! path: the run refuses with one line ([`Fetch::Refused`]).

use std::path::{Path, PathBuf};
use std::time::Duration;

use pod_guest::fetch::{Ceiling, Origin, Refusal};

use super::kernel::Assets;

/// The service of `pod-services` that pins the kernels.
pub const SERVICE: &str = "podos-kernels";

/// The file of the run archive that tells each step of the guest that the
/// kernel builds each driver in: no step loads a module
/// ([`super::net::pinned`]).
pub const MARK: &str = "/podvm/built-in";

/// The longest wait for the fetch of another run.
const LOCK_WAIT: Duration = Duration::from_secs(600);

/// One kernel file of the release, as `pod-services` pins it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    /// The endpoint of the service, for example `tcg-riscv64-image`.
    pub endpoint: &'static str,
    pub url: String,
    /// Lower-case hex.
    pub sha256: &'static str,
    pub bytes: u64,
}

/// The pin of `endpoint`, or the line that tells which part is absent.
pub fn pin(endpoint: &'static str) -> Result<Pin, String> {
    let s = pod_services::get(SERVICE)
        .ok_or_else(|| format!("pod-services has no service {SERVICE}"))?;
    let e = s
        .endpoint(endpoint)
        .ok_or_else(|| format!("the service {SERVICE} has no endpoint {endpoint}"))?;
    let sha_name = format!("{endpoint}-sha256");
    let sha256 = s
        .text(&sha_name)
        .filter(|h| h.len() == 64 && h.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')))
        .ok_or_else(|| format!("the service {SERVICE} has no SHA-256 fact {sha_name}"))?;
    let bytes_name = format!("{endpoint}-bytes");
    let bytes = s
        .int(&bytes_name)
        .and_then(|n| u64::try_from(n).ok())
        .filter(|n| *n > 0)
        .ok_or_else(|| format!("the service {SERVICE} has no length fact {bytes_name}"))?;
    Ok(Pin {
        endpoint,
        url: e.url(),
        sha256,
        bytes,
    })
}

/// The release that the service pins (its fact `release`).
pub fn release() -> &'static str {
    pod_services::get(SERVICE)
        .and_then(|s| s.text("release"))
        .unwrap_or("-")
}

/// Why the kernel of podos is not there.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fetch {
    /// The release could not be read: the second path can serve.
    Unreachable(String),
    /// The bytes or the store are wrong: the run refuses.
    Refused(String),
}

#[cfg(test)]
impl Fetch {
    pub fn line(&self) -> &str {
        match self {
            Fetch::Unreachable(l) | Fetch::Refused(l) => l,
        }
    }
}

/// The file of `p` in `dir`: the endpoint and the first 16 hex digits of
/// its SHA-256.
pub fn path(dir: &Path, p: &Pin) -> PathBuf {
    dir.join(format!("{}-{}", p.endpoint, &p.sha256[..16]))
}

/// The directory of the kernels in `store_root`.
pub fn dir(store_root: &Path) -> PathBuf {
    store_root.join("machine").join("podos")
}

/// What the store holds for `p`.
#[derive(Debug, PartialEq, Eq)]
pub enum Held {
    /// The file has the pinned length and SHA-256.
    Good,
    Absent,
    /// A file with another length or SHA-256 (a cut or replaced file).
    Damaged(String),
}

/// Check the file of `p` against its pin.
pub fn held(file: &Path, p: &Pin) -> Held {
    let len = match std::fs::metadata(file) {
        Ok(m) if m.is_file() => m.len(),
        Ok(_) => return Held::Damaged("it is not a regular file".to_string()),
        Err(_) => return Held::Absent,
    };
    if len != p.bytes {
        return Held::Damaged(format!("it has {len} bytes, not the pinned {}", p.bytes));
    }
    match std::fs::read(file) {
        Ok(b) => {
            let got = super::kernel::sha256_hex(&b);
            if got == p.sha256 {
                Held::Good
            } else {
                Held::Damaged(format!("its SHA-256 is {got}, not the pin {}", p.sha256))
            }
        }
        Err(e) => Held::Damaged(format!("it cannot be read: {e}")),
    }
}

/// The class of a failure of the store: a refusal of the bytes refuses
/// the run, and each other failure of the transfer is a release that
/// could not be read.
pub fn classify(url: &str, f: &pod_core::Failure) -> Fetch {
    let line = format!("{url}: {f}");
    match pod_guest::fetch::refusal(f) {
        Some(
            Refusal::Digest { .. }
            | Refusal::Size { .. }
            | Refusal::Range { .. }
            | Refusal::OverCeiling { .. }
            | Refusal::DeclaredTooLarge { .. },
        ) => Fetch::Refused(line),
        Some(Refusal::Broken { .. } | Refusal::Status { .. } | Refusal::Busy { .. }) => {
            Fetch::Unreachable(line)
        }
        // A failure of the local file (no space, no permission): the second
        // path would write the same store.
        None => Fetch::Refused(line),
    }
}

/// Fetch `p` from `origin` to its file in `dir`.
pub fn fetch_from<O: Origin>(
    origin: &mut O,
    dir: &Path,
    p: &Pin,
    fsize: u64,
) -> Result<PathBuf, Fetch> {
    let dest = path(dir, p);
    // A partial file of the pinned length or more is no resume: it is a
    // whole file that did not get its name (its digest was not the pin, or
    // the run stopped before the rename). Its resume asks for the bytes
    // past its end, the origin answers 416, and the HTTP client of podvm
    // gives that as a break: each later run would take the second path
    // (measured 2026-12-04). The transfer starts again from zero.
    let part = pod_guest::fetch::partial(&dest);
    if std::fs::metadata(&part).is_ok_and(|m| m.len() >= p.bytes) {
        std::fs::remove_file(&part)
            .map_err(|e| Fetch::Refused(format!("{}: {e}", part.display())))?;
    }
    let ceiling = Ceiling {
        max_bytes: p.bytes,
        fsize,
    };
    pod_guest::fetch::store(
        origin,
        &dest,
        Some(p.sha256),
        ceiling,
        crate::windows::origin::TRIES,
    )
    .map_err(|f| classify(&p.url, &f))?;
    // The digest covers the length; the check stays for a pin of a wrong
    // length, so that the next run does not fetch the file again forever.
    match held(&dest, p) {
        Held::Good => Ok(dest),
        Held::Absent => Err(Fetch::Refused(format!(
            "{}: the kernel did not stay",
            dest.display()
        ))),
        Held::Damaged(why) => {
            let _ = std::fs::remove_file(&dest);
            Err(Fetch::Refused(format!("{}: {why}", p.url)))
        }
    }
}

/// The kernel of `endpoint` in the store of `store_root`, fetched where it
/// is not there yet. `verb` names the command in each line.
pub fn ensure(store_root: &Path, verb: &str, endpoint: &'static str) -> Result<Assets, Fetch> {
    let p = pin(endpoint).map_err(Fetch::Refused)?;
    let dir = dir(store_root);
    let file = path(&dir, &p);
    let assets = |kernel: PathBuf| Assets {
        kernel,
        modules: Vec::new(),
        volume_modules: Vec::new(),
        built_in: true,
    };
    let damaged = |why: &str| {
        eprintln!(
            "podvm {verb}: machine tier: the kernel {} of the store is damaged ({why}); podvm \
             fetches it again (TODO/machine.md T-2197)",
            file.display()
        );
        let _ = std::fs::remove_file(&file);
    };
    match held(&file, &p) {
        Held::Good => return Ok(assets(file)),
        Held::Absent => {}
        Held::Damaged(why) => damaged(&why),
    }
    std::fs::create_dir_all(&dir).map_err(|e| Fetch::Refused(format!("{}: {e}", dir.display())))?;
    let lock_path = dir.join(".lock");
    let _lock = pod_core::lock::FileLock::lock_within(
        &lock_path,
        pod_core::lock::Mode::Exclusive,
        LOCK_WAIT,
    )
    .map_err(|e| Fetch::Refused(format!("the lock {}: {e}", lock_path.display())))?;
    // Another run can have fetched the file while this one waited.
    match held(&file, &p) {
        Held::Good => return Ok(assets(file)),
        Held::Absent => {}
        Held::Damaged(why) => damaged(&why),
    }
    crate::assets::space_floor(&dir, "the guest kernel of the machine tier", 4 * p.bytes)
        .map_err(Fetch::Refused)?;
    let fsize = match podvm_probe::sys::prlimit(podvm_probe::sys::RLIMIT_FSIZE) {
        Ok((cur, _)) => cur,
        Err(e) => {
            return Err(Fetch::Refused(format!(
                "prlimit(RLIMIT_FSIZE) could not be read: {}",
                e.name()
            )))
        }
    };
    eprintln!(
        "podvm {verb}: machine tier: podvm fetches the guest kernel {endpoint} of the podos \
         release {} ({} MiB, pinned by SHA-256 and length) into {}",
        release(),
        p.bytes.div_ceil(1 << 20),
        dir.display()
    );
    let mut origin = crate::windows::origin::Http { url: p.url.clone() };
    fetch_from(&mut origin, &dir, &p, fsize).map(assets)
}

#[cfg(test)]
#[path = "kernel_podos_tests.rs"]
mod tests;
