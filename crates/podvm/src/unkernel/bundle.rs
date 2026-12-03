//! The kernel bundle of the unkernel tier from a release of podos
//! (TODO/enter.md T-2119; the owner's ruling of 2026-12-03, PodUtils/podos#5:
//! the kernels and the images of PodUtils belong to podos).
//!
//! podvm pins each file by its URL, its SHA-256 and its length, fetches it
//! once into `<store>/tools/podos-unkernel-<digest>/`, and gives the runner
//! the kernel (`UNKERNEL_KERNEL_WASM`) and the Alpine image of the VM
//! (`UNKERNEL_OCI_DISTRO`). The release `podos-20261203-ac8389b` has the
//! kernel of ABI 5, which takes `kw.cache=` (T-2120).
//!
//! ⛔ The pins are a local fact table, not `pod-services`: podcrates
//! `v0.87.0` has no `podos-kernels`, and `v0.88.0` pins only
//! `kernels-20261202-656c3b3` (ABI 4, no `kw.cache=`) in it. A COORD issue to podcrates asks for the
//! new tag; the test [`tests::pod_services_does_not_pin_this_release_yet`]
//! fails when it comes, so that this table goes.
//!
//! The fetch is `pod_guest::fetch::store` (podcrates T-590): the bytes go to
//! `NAME.part` under its lock, a break resumes by `Range`, more bytes than
//! the pinned length are a refusal, and the file gets its name only after
//! its SHA-256 is the pin. One lock of the directory serves two runs that
//! fetch at the same time: the second waits, then finds the files.

use std::path::{Path, PathBuf};
use std::time::Duration;

/// The release of podos.
pub const RELEASE: &str = "podos-20261203-ac8389b";

/// The ABI of kwemu in the kernel of [`RELEASE`] (its `distros.json`).
pub const ABI: u32 = 5;

/// One file of the release.
#[derive(Debug, PartialEq, Eq)]
pub struct Pin {
    pub name: &'static str,
    /// Lower-case hex, the line of the file in `SHA256SUMS` of the release.
    pub sha256: &'static str,
    pub bytes: u64,
}

/// The Linux kernel compiled to WebAssembly, with its initramfs.
pub const KERNEL: Pin = Pin {
    name: "unkernel.wasm",
    sha256: "fd5d8756e24d4cefb052221e18088bb0837e98b0b85929e56ada6c9e2647ce75",
    bytes: 12_731_661,
};

/// The Alpine image of the VM (alpine-3.24.4-bdb141120bd29586): the runner
/// boots Alpine only, so podvm does not fetch `debian.erofs`.
pub const ALPINE: Pin = Pin {
    name: "alpine.erofs",
    sha256: "fe5516e83204405bf87678927429c4dfc59160fc7433bbe3ad23c7addcccc5a1",
    bytes: 4_046_848,
};

/// The list of the images with the ABI, kept beside them.
pub const DISTROS: Pin = Pin {
    name: "distros.json",
    sha256: "db8afda8b82848f88a0f09478d88d7eda35cbc38bc6814a454fa3bf176af92e8",
    bytes: 470,
};

/// Each file that podvm fetches.
pub const FILES: [&Pin; 3] = [&KERNEL, &ALPINE, &DISTROS];

/// The longest wait for the fetch of another run.
const LOCK_WAIT: Duration = Duration::from_secs(600);

impl Pin {
    pub fn url(&self) -> String {
        format!(
            "https://github.com/PodUtils/podos/releases/download/{RELEASE}/{}",
            self.name
        )
    }
}

/// The directory of the bundle in `store_root`.
pub fn dir(store_root: &Path) -> PathBuf {
    store_root
        .join("tools")
        .join(format!("podos-unkernel-{}", &KERNEL.sha256[..16]))
}

/// True where `dir` has the file of `p` at its pinned length. A file gets
/// its name only after its SHA-256 matched (`store`), so the length finds a
/// file that something else cut or replaced.
fn present(dir: &Path, p: &Pin) -> bool {
    std::fs::metadata(dir.join(p.name)).is_ok_and(|m| m.is_file() && m.len() == p.bytes)
}

fn complete(dir: &Path) -> bool {
    FILES.iter().all(|p| present(dir, p))
}

/// The directory of the bundle, fetched where a file is not there yet.
/// `verb` names the command in the one line before a fetch.
pub fn ensure(store_root: &Path, verb: &str) -> Result<PathBuf, String> {
    let dir = dir(store_root);
    if complete(&dir) {
        return Ok(dir);
    }
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let lock_path = dir.join(".lock");
    let _lock = pod_core::lock::FileLock::lock_within(
        &lock_path,
        pod_core::lock::Mode::Exclusive,
        LOCK_WAIT,
    )
    .map_err(|e| format!("the lock of the kernel bundle {}: {e}", lock_path.display()))?;
    // Another run can have fetched the files while this one waited.
    if complete(&dir) {
        return Ok(dir);
    }
    let total: u64 = FILES.iter().map(|p| p.bytes).sum();
    crate::assets::space_floor(&dir, "the kernel bundle of the unkernel tier", 4 * total)?;
    let fsize = match podvm_probe::sys::prlimit(podvm_probe::sys::RLIMIT_FSIZE) {
        Ok((cur, _)) => cur,
        Err(e) => {
            return Err(format!(
                "prlimit(RLIMIT_FSIZE) could not be read: {}",
                e.name()
            ))
        }
    };
    eprintln!(
        "podvm {verb}: podvm fetches the unkernel kernel bundle of the podos release {RELEASE} \
         ({} MiB, each file pinned by SHA-256 and length) into {}",
        total >> 20,
        dir.display()
    );
    for p in FILES.iter().filter(|p| !present(&dir, p)) {
        fetch(&dir, p, fsize)?;
    }
    Ok(dir)
}

/// One file of the release into `dir`.
fn fetch(dir: &Path, p: &Pin, fsize: u64) -> Result<(), String> {
    let url = p.url();
    let dest = dir.join(p.name);
    let mut origin = crate::windows::origin::Http { url: url.clone() };
    let ceiling = podvm_windows::Ceiling {
        max_bytes: p.bytes,
        fsize,
    };
    podvm_windows::fetch::store(
        &mut origin,
        &dest,
        Some(p.sha256),
        ceiling,
        crate::windows::origin::TRIES,
    )
    .map_err(|e| format!("{url}: {e}"))?;
    // The digest covers the length; the check stays for a pin of a wrong
    // length, so that the next run does not fetch the file again forever.
    let len = std::fs::metadata(&dest)
        .map_err(|e| format!("{}: {e}", dest.display()))?
        .len();
    if len != p.bytes {
        let _ = std::fs::remove_file(&dest);
        return Err(format!(
            "{url}: the file has {len} bytes, not the pinned {}",
            p.bytes
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One rule for each pin: a name of the release, a SHA-256 of 64
    /// lower-case hex digits, a length above zero, a URL of the release, and
    /// no name twice.
    #[test]
    fn each_pin_is_a_file_of_the_release() {
        let hex =
            |s: &str| s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
        let mut names = std::collections::BTreeSet::new();
        for p in FILES {
            assert!(hex(p.sha256), "{p:?}");
            assert!(p.bytes > 0, "{p:?}");
            assert!(names.insert(p.name), "{} twice", p.name);
            assert_eq!(
                p.url(),
                format!(
                    "https://github.com/PodUtils/podos/releases/download/podos-20261203-ac8389b/{}",
                    p.name
                )
            );
        }
        // The facts of the release (its SHA256SUMS and distros.json, read
        // 2026-12-03).
        for (p, sha, bytes) in [
            (
                &KERNEL,
                "fd5d8756e24d4cefb052221e18088bb0837e98b0b85929e56ada6c9e2647ce75",
                12_731_661,
            ),
            (
                &ALPINE,
                "fe5516e83204405bf87678927429c4dfc59160fc7433bbe3ad23c7addcccc5a1",
                4_046_848,
            ),
            (
                &DISTROS,
                "db8afda8b82848f88a0f09478d88d7eda35cbc38bc6814a454fa3bf176af92e8",
                470,
            ),
        ] {
            assert_eq!((p.sha256, p.bytes), (sha, bytes), "{}", p.name);
        }
        assert_eq!(ABI, 5);
        assert!(dir(Path::new("/s")).ends_with("tools/podos-unkernel-fd5d8756e24d4cef"));
    }

    /// A file of another length is not present: a cut file is fetched
    /// again, and a complete directory needs each file.
    #[test]
    fn a_file_of_another_length_is_not_present() {
        let d = std::env::temp_dir().join(format!("podvm-uk-bundle-{}", crate::unkernel::run_id()));
        std::fs::create_dir_all(&d).unwrap();
        let small = Pin {
            name: "f",
            sha256: KERNEL.sha256,
            bytes: 3,
        };
        assert!(!present(&d, &small));
        for (bytes, want) in [(&b"ab"[..], false), (b"abc", true), (b"abcd", false)] {
            std::fs::write(d.join("f"), bytes).unwrap();
            assert_eq!(present(&d, &small), want, "{bytes:?}");
        }
        assert!(!complete(&d));
        let _ = std::fs::remove_dir_all(&d);
    }

    /// The tripwire of the local table: when `pod-services` pins this
    /// release, the pins move there and this table goes (TODO/enter.md
    /// T-2119).
    #[test]
    fn pod_services_does_not_pin_this_release_yet() {
        // podcrates v0.87.0 has no podos-kernels; v0.88.0 pins
        // kernels-20261202-656c3b3.
        let wasm = pod_services::get("podos-kernels")
            .and_then(|s| s.endpoint("unkernel-wasm"))
            .map(|e| e.url());
        assert!(
            !wasm.as_deref().is_some_and(|u| u.contains(RELEASE)),
            "pod-services pins {RELEASE} now ({wasm:?}): take the pins of the unkernel bundle \
             from it and remove the table of unkernel/bundle.rs"
        );
    }
}
