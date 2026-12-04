//! The kernel bundle of the unkernel tier from a release of podos
//! (TODO/enter.md T-2119; the owner's ruling of 2026-12-03, PodUtils/podos#5:
//! the kernels and the images of PodUtils belong to podos).
//!
//! podvm pins each file by its URL, its SHA-256 and its length, fetches it
//! once into `<store>/tools/podos-unkernel/<release>-<digest>/`, and gives
//! the runner the kernel (`UNKERNEL_KERNEL_WASM`) and the Alpine image of
//! the VM (`UNKERNEL_OCI_DISTRO`). The release `podos-20261203-ac8389b` has the
//! kernel of ABI 5, which takes `kw.cache=` (T-2120).
//!
//! ⛔ The pins are a local fact table, not `pod-services`: podcrates
//! `v0.87.0` has no `podos-kernels`, and `v0.88.0` pins only
//! `kernels-20261202-656c3b3` (ABI 4, no `kw.cache=`) in it. A COORD issue to podcrates asks for the
//! new tag; the test [`tests::pod_services_does_not_pin_this_release_yet`]
//! fails when it comes, so that this table goes.
//!
//! The fetch is `pod_release::tool` (TODO/deps.md T-2210), as for runsc
//! and node: each file is a tool asset of the form `Pack::File`, the bytes
//! stream into a partial file bounded by the pinned length, a break
//! resumes by `Range`, and the file gets its name only after its SHA-256
//! is the pin. One lock of the tool `podos-unkernel` in the store serves
//! two runs that fetch at the same time: the second waits, then finds the
//! files. Each file has its own directory (the crate keeps one member for
//! each file asset); the runner gets each path.

use std::path::{Path, PathBuf};

use pod_release::tool::{Asset, Limits, Tool};

/// The name of the tool in the store.
const NAME: &str = "podos-unkernel";

/// The architectures of the hosts of the tier: the files are WebAssembly
/// and an image of the guest, the same for each host.
const ARCHES: [&str; 2] = ["x86_64", "aarch64"];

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

impl Pin {
    pub fn url(&self) -> String {
        format!(
            "https://github.com/PodUtils/podos/releases/download/{RELEASE}/{}",
            self.name
        )
    }
}

/// The files of the bundle that the runner reads.
#[derive(Debug, PartialEq, Eq)]
pub struct Bundle {
    pub kernel: PathBuf,
    pub alpine: PathBuf,
}

impl Pin {
    /// The pin as a tool of `pod_release`: one asset of the form
    /// `Pack::File` for each architecture.
    pub fn tool(&self) -> Result<Tool, String> {
        let url = self.url();
        let t = ARCHES.iter().fold(Tool::new(NAME, RELEASE), |t, arch| {
            t.asset(Asset::file(arch, &url, self.sha256, self.bytes))
        });
        t.check().map_err(|e| e.to_string())?;
        Ok(t)
    }

    /// The file in `tools` (`<store>/tools`): the directory of
    /// `pod_release::tool`, the release and the first 16 digits of the
    /// SHA-256.
    fn path_in(&self, tools: &Path) -> PathBuf {
        tools
            .join(NAME)
            .join(format!("{RELEASE}-{}", &self.sha256[..16]))
            .join(self.name)
    }
}

/// True where `file` is a regular file of the pinned length. A file gets
/// its name only after its SHA-256 matched (`pod_release::tool`), so the
/// length finds a file that something else cut or replaced.
fn present(file: &Path, p: &Pin) -> bool {
    std::fs::symlink_metadata(file).is_ok_and(|m| m.is_file() && m.len() == p.bytes)
}

/// The files of the bundle, fetched where a file is not there yet. `verb`
/// names the command in the one line before a fetch.
pub fn ensure(store_root: &Path, verb: &str) -> Result<Bundle, String> {
    let tools = store_root.join("tools");
    let bundle = Bundle {
        kernel: KERNEL.path_in(&tools),
        alpine: ALPINE.path_in(&tools),
    };
    // The layout before T-2210: `tools/podos-unkernel-DIGEST/`. No run
    // reads it.
    let _ = std::fs::remove_dir_all(tools.join(format!("podos-unkernel-{}", &KERNEL.sha256[..16])));
    let missing: Vec<&Pin> = FILES
        .iter()
        .copied()
        .filter(|p| !present(&p.path_in(&tools), p))
        .collect();
    if missing.is_empty() {
        return Ok(bundle);
    }
    std::fs::create_dir_all(&tools).map_err(|e| format!("{}: {e}", tools.display()))?;
    let total: u64 = missing.iter().map(|p| p.bytes).sum();
    crate::assets::space_floor(&tools, "the kernel bundle of the unkernel tier", 2 * total)?;
    eprintln!(
        "podvm {verb}: podvm fetches the unkernel kernel bundle of the podos release {RELEASE} \
         ({} MiB, each file pinned by SHA-256 and length) into {}",
        total >> 20,
        tools.join(NAME).display()
    );
    for p in missing {
        let got = crate::assets::pinned_tool(&p.tool()?, &tools, &Limits::default())
            .map_err(|e| format!("{}: {e}", p.url()))?;
        let file = got.path(p.name);
        if !present(&file, p) {
            return Err(format!(
                "{}: not a file of the pinned {} bytes after the fetch",
                file.display(),
                p.bytes
            ));
        }
    }
    Ok(bundle)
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
        assert!(KERNEL.path_in(Path::new("/s/tools")).ends_with(
            "tools/podos-unkernel/podos-20261203-ac8389b-fd5d8756e24d4cef/unkernel.wasm"
        ));
        // Each pin is a tool of `pod_release`: one plain file with the
        // pinned URL, SHA-256 and length for each architecture of the tier.
        for p in FILES {
            let t = p.tool().unwrap();
            assert_eq!((t.name.as_str(), t.version.as_str()), (NAME, RELEASE));
            for arch in ARCHES {
                let a = t.for_arch(arch).unwrap();
                assert_eq!(a.urls, vec![p.url()]);
                assert_eq!((a.sha256.as_str(), a.bytes), (p.sha256, p.bytes));
                assert_eq!(a.pack, pod_release::tool::Pack::File);
                assert_eq!(a.members.len(), 1);
                assert_eq!(a.members[0].path, p.name);
            }
        }
    }

    /// A file of another length is not present: a cut file is fetched
    /// again.
    #[test]
    fn a_file_of_another_length_is_not_present() {
        let d = std::env::temp_dir().join(format!("podvm-uk-bundle-{}", crate::unkernel::run_id()));
        std::fs::create_dir_all(&d).unwrap();
        let small = Pin {
            name: "f",
            sha256: KERNEL.sha256,
            bytes: 3,
        };
        let f = d.join("f");
        assert!(!present(&f, &small));
        for (bytes, want) in [(&b"ab"[..], false), (b"abc", true), (b"abcd", false)] {
            std::fs::write(&f, bytes).unwrap();
            assert_eq!(present(&f, &small), want, "{bytes:?}");
        }
        std::fs::remove_file(&f).unwrap();
        std::fs::create_dir(&f).unwrap();
        assert!(!present(&f, &small), "a directory is no file");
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
