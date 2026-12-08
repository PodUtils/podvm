//! The kernel bundle of the unkernel tier from a release of podos
//! (TODO/enter.md T-2119; the owner's ruling of 2026-12-03, PodUtils/podos#5:
//! the kernels and the images of PodUtils belong to podos).
//!
//! The pins are the service `podos-kernels` of `pod-services` (podcrates
//! `v0.90.0`, the release `podos-20261204-30d303b`, PodUtils/podvm#742;
//! TODO/deps.md T-2236 and T-2276): for each file the URL, its SHA-256 and its
//! length ([`crate::machine::guest::kernel_podos::pin`]), and the fact `abi`
//! (5: the kernel takes `kw.cache=`, T-2120). podvm keeps no second table.
//! podvm fetches each file once into
//! `<store>/tools/podos-unkernel/<release>-<digest>/`, and gives the runner
//! the kernel (`UNKERNEL_KERNEL_WASM`) and the Alpine image of the VM
//! (`UNKERNEL_OCI_DISTRO`).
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

use crate::machine::guest::kernel_podos;

/// The name of the tool in the store.
const NAME: &str = "podos-unkernel";

/// The architectures of the hosts of the tier: the files are WebAssembly
/// and an image of the guest, the same for each host.
const ARCHES: [&str; 2] = ["x86_64", "aarch64"];

/// The endpoint of the Linux kernel compiled to WebAssembly, with its
/// initramfs.
pub const KERNEL: &str = "unkernel-wasm";

/// The endpoint of the Alpine image of the VM: the runner boots Alpine
/// only, so podvm does not fetch `debian-erofs`.
pub const ALPINE: &str = "alpine-erofs";

/// The endpoint of the list of the images with the ABI, kept beside them.
pub const DISTROS: &str = "distros-json";

/// Each endpoint that podvm fetches.
pub const FILES: [&str; 3] = [KERNEL, ALPINE, DISTROS];

/// The release of podos that `pod-services` pins, or `-`.
pub fn release() -> &'static str {
    kernel_podos::release()
}

/// The ABI of kwemu in the pinned kernel (the fact `abi`, the member `abi`
/// of `distros.json`), or `None` where the service does not give it.
pub fn abi() -> Option<i64> {
    pod_services::get(kernel_podos::SERVICE).and_then(|s| s.int("abi"))
}

/// One file of the release, as `pod-services` pins it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    /// The file name of the release asset (the last part of the URL).
    pub name: String,
    pub url: String,
    /// Lower-case hex.
    pub sha256: &'static str,
    pub bytes: u64,
}

/// The pin of `endpoint`, or the line that tells which part is absent.
/// A URL whose last part is not a plain file name is refused: the name
/// becomes a path in the store.
pub fn pin(endpoint: &'static str) -> Result<Pin, String> {
    let p = kernel_podos::pin(endpoint)?;
    let name = p
        .url
        .rsplit('/')
        .next()
        .filter(|n| {
            !n.is_empty()
                && *n != "."
                && *n != ".."
                && n.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        })
        .ok_or_else(|| format!("the URL {} of {endpoint} names no plain file", p.url))?
        .to_string();
    Ok(Pin {
        name,
        url: p.url,
        sha256: p.sha256,
        bytes: p.bytes,
    })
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
        let t = ARCHES.iter().fold(Tool::new(NAME, release()), |t, arch| {
            t.asset(Asset::file(arch, &self.url, self.sha256, self.bytes))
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
            .join(format!("{}-{}", release(), &self.sha256[..16]))
            .join(&self.name)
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
    let pins: Vec<Pin> = FILES.iter().map(|e| pin(e)).collect::<Result<_, _>>()?;
    let tools = store_root.join("tools");
    let bundle = Bundle {
        kernel: pins[0].path_in(&tools),
        alpine: pins[1].path_in(&tools),
    };
    // The layout before T-2210: `tools/podos-unkernel-DIGEST/`. No run
    // reads it.
    let _ =
        std::fs::remove_dir_all(tools.join(format!("podos-unkernel-{}", &pins[0].sha256[..16])));
    let missing: Vec<&Pin> = pins
        .iter()
        .filter(|p| !present(&p.path_in(&tools), p))
        .collect();
    if missing.is_empty() {
        return Ok(bundle);
    }
    std::fs::create_dir_all(&tools).map_err(|e| format!("{}: {e}", tools.display()))?;
    let total: u64 = missing.iter().map(|p| p.bytes).sum();
    crate::assets::space_floor(&tools, "the kernel bundle of the unkernel tier", 2 * total)?;
    eprintln!(
        "podvm {verb}: podvm fetches the unkernel kernel bundle of the podos release {} \
         ({} MiB, each file pinned by SHA-256 and length) into {}",
        release(),
        total >> 20,
        tools.join(NAME).display()
    );
    for p in missing {
        let got = crate::assets::pinned_tool(&p.tool()?, &tools, &Limits::default())
            .map_err(|e| format!("{}: {e}", p.url))?;
        let file = got.path(&p.name);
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

    /// One rule for each pin of the service: a plain file name of the
    /// release, a SHA-256 of 64 lower-case hex digits, a length above zero,
    /// a URL of the pinned release of podos, and no name twice. The facts
    /// of `podos-20261203-ac8389b` (its `SHA256SUMS` and `distros.json`,
    /// read 2026-12-03) are the ones of the local table that the take of
    /// podcrates `v0.89.0` removed (TODO/deps.md T-2236). The release
    /// `podos-20261204-30d303b` (podcrates `v0.90.0`, T-2276) has the same
    /// unkernel files.
    #[test]
    fn each_pin_is_a_file_of_the_release() {
        assert_eq!(release(), "podos-20261204-30d303b");
        assert_eq!(abi(), Some(5));
        let mut names = std::collections::BTreeSet::new();
        for (endpoint, name, sha, bytes) in [
            (
                KERNEL,
                "unkernel.wasm",
                "fd5d8756e24d4cefb052221e18088bb0837e98b0b85929e56ada6c9e2647ce75",
                12_731_661,
            ),
            (
                ALPINE,
                "alpine.erofs",
                "fe5516e83204405bf87678927429c4dfc59160fc7433bbe3ad23c7addcccc5a1",
                4_046_848,
            ),
            (
                DISTROS,
                "distros.json",
                "db8afda8b82848f88a0f09478d88d7eda35cbc38bc6814a454fa3bf176af92e8",
                470,
            ),
        ] {
            let p = pin(endpoint).unwrap();
            assert_eq!(
                (p.name.as_str(), p.sha256, p.bytes),
                (name, sha, bytes),
                "{endpoint}"
            );
            assert!(names.insert(p.name.clone()), "{} twice", p.name);
            assert_eq!(
                p.url,
                format!(
                    "https://github.com/PodUtils/podos/releases/download/{}/{name}",
                    release()
                )
            );
            // Each pin is a tool of `pod_release`: one plain file with the
            // pinned URL, SHA-256 and length for each architecture.
            let t = p.tool().unwrap();
            assert_eq!((t.name.as_str(), t.version.as_str()), (NAME, release()));
            for arch in ARCHES {
                let [a] = t.of_arch(arch)[..] else {
                    panic!("one asset for {arch}")
                };
                assert_eq!(a.urls, vec![p.url.clone()]);
                assert_eq!((a.sha256.as_str(), a.bytes), (p.sha256, p.bytes));
                assert_eq!(a.pack, pod_release::tool::Pack::File);
                assert_eq!(a.members.len(), 1);
                assert_eq!(a.members[0].path, p.name);
            }
        }
        assert!(pin(KERNEL)
            .unwrap()
            .path_in(Path::new("/s/tools"))
            .ends_with(
                "tools/podos-unkernel/podos-20261204-30d303b-fd5d8756e24d4cef/unkernel.wasm"
            ));
        // An endpoint that the service does not have is one line, not a
        // panic.
        let e = pin("no-such-endpoint").unwrap_err();
        assert!(e.contains("no endpoint no-such-endpoint"), "{e}");
    }

    /// A file of another length is not present: a cut file is fetched
    /// again.
    #[test]
    fn a_file_of_another_length_is_not_present() {
        let d = std::env::temp_dir().join(format!("podvm-uk-bundle-{}", crate::unkernel::run_id()));
        std::fs::create_dir_all(&d).unwrap();
        let small = Pin {
            name: "f".to_string(),
            url: String::new(),
            sha256: "fd5d8756e24d4cefb052221e18088bb0837e98b0b85929e56ada6c9e2647ce75",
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
}
