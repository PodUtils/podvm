//! The kernel bundle of the unkernel tier from a release of podos
//! (TODO/enter.md T-2119; the owner's ruling of 2026-12-03, PodUtils/podos#5:
//! the kernels and the images of PodUtils belong to podos).
//!
//! The pins are the service `podos-kernels` of `pod-services` (podcrates
//! `v0.93.0`, the release `podos-20261209-20df62d`, PodUtils/podvm#742;
//! TODO/deps.md T-2236, T-2276, T-2297, T-2315 and T-2318): for each file the URL, its SHA-256 and its
//! length ([`crate::machine::guest::kernel_podos::pin`]), and the fact `abi`
//! (5: the kernel takes `kw.cache=`, T-2120). podvm keeps no second table.
//! podvm fetches the files once into one directory
//! `<store>/tools/podos-unkernel/<release>-<digest>/`, and gives the runner
//! the kernel (`UNKERNEL_KERNEL_WASM`) and the Alpine image of the VM
//! (`UNKERNEL_OCI_DISTRO`).
//!
//! The fetch is `pod_release::tool` (TODO/deps.md T-2210), as for runsc
//! and node: the bundle is one tool, and each file is an asset of the form
//! `Pack::File` of it (podcrates T-2326, PodUtils/podvm#752). The bytes
//! stream into a partial file bounded by the pinned length, a break
//! resumes by `Range`, and each file is checked against its SHA-256. The
//! files go into one new directory, which gets its name only after the
//! last file: a bad file leaves no directory. One lock of the tool
//! `podos-unkernel` in the store serves two runs that fetch at the same
//! time: the second waits, then finds the files.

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
    kernel_podos::SERVICE.int("abi")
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

/// The pins as one tool of `pod_release`: for each architecture, one asset
/// of the form `Pack::File` for each pin, in its order. The crate places
/// the assets of one architecture in one directory.
pub fn tool(pins: &[Pin]) -> Result<Tool, String> {
    let t = ARCHES.iter().fold(Tool::new(NAME, release()), |t, arch| {
        pins.iter().fold(t, |t, p| {
            t.asset(Asset::file(arch, &p.url, p.sha256, p.bytes))
        })
    });
    t.check().map_err(|e| e.to_string())?;
    Ok(t)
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
    let bundle = |dir: &Path| Bundle {
        kernel: dir.join(&pins[0].name),
        alpine: dir.join(&pins[1].name),
    };
    // The layouts before: `tools/podos-unkernel-DIGEST/` (before T-2210),
    // and one directory for each file (before PodUtils/podvm#752). No run
    // reads them.
    let _ =
        std::fs::remove_dir_all(tools.join(format!("podos-unkernel-{}", &pins[0].sha256[..16])));
    for p in &pins {
        let _ = std::fs::remove_dir_all(tools.join(NAME).join(format!(
            "{}-{}",
            release(),
            &p.sha256[..16]
        )));
    }
    // The directory that `pod_release::tool` gives the assets of one
    // architecture (`Tool::dir_in`, podcrates `v0.92.0`, PodUtils/podvm#789
    // ask 3). Each architecture holds the same pins, so it is one directory.
    let t = tool(&pins)?;
    let dir = t
        .dir_in(&tools, ARCHES[0])
        .ok_or_else(|| format!("{NAME} has no asset for {}", ARCHES[0]))?;
    if pins.iter().all(|p| present(&dir.join(&p.name), p)) {
        return Ok(bundle(&dir));
    }
    std::fs::create_dir_all(&tools).map_err(|e| format!("{}: {e}", tools.display()))?;
    let total: u64 = pins.iter().map(|p| p.bytes).sum();
    crate::assets::space_floor(&tools, "the kernel bundle of the unkernel tier", 2 * total)?;
    eprintln!(
        "podvm {verb}: podvm fetches the unkernel kernel bundle of the podos release {} \
         ({} MiB, each file pinned by SHA-256 and length) into {}",
        release(),
        total >> 20,
        tools.join(NAME).display()
    );
    let got = crate::assets::pinned_tool(&t, &tools, &Limits::default())?;
    for p in &pins {
        let file = got.path(&p.name);
        if !present(&file, p) {
            return Err(format!(
                "{}: not a file of the pinned {} bytes after the fetch",
                file.display(),
                p.bytes
            ));
        }
    }
    Ok(bundle(&got.dir))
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
    /// `podos-20261204-30d303b` (podcrates `v0.90.0`, T-2276) had the same
    /// unkernel files. The release `podos-20261208-766fa28` (podcrates
    /// `v0.91.0`, T-2297) has a new `unkernel.wasm` of the same length and a
    /// new `distros.json`; `alpine.erofs` and `abi` 5 stay. The release
    /// `podos-20261208-22f8048` (podcrates `v0.92.0`, T-2315) and the release
    /// `podos-20261209-20df62d` (podcrates `v0.93.0`, T-2318) have the same
    /// three files.
    #[test]
    fn each_pin_is_a_file_of_the_release() {
        assert_eq!(release(), "podos-20261209-20df62d");
        assert_eq!(abi(), Some(5));
        let mut names = std::collections::BTreeSet::new();
        for (endpoint, name, sha, bytes) in [
            (
                KERNEL,
                "unkernel.wasm",
                "a051f408d7803f2278b9582e9e8049bc22b40c330fec3201f5b9301d1a2104b5",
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
                "0d7d9a90c521c5e47c617caeb617764749bcf58c31747866c2992c2d1d56cdd4",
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
        }
        // The pins are one tool of `pod_release`: for each architecture
        // one plain file for each pin, with its URL, SHA-256 and length, in
        // the order of FILES.
        let pins: Vec<Pin> = FILES.iter().map(|e| pin(e).unwrap()).collect();
        let t = tool(&pins).unwrap();
        assert_eq!((t.name.as_str(), t.version.as_str()), (NAME, release()));
        for arch in ARCHES {
            let assets = t.of_arch(arch);
            assert_eq!(assets.len(), pins.len(), "{arch}");
            for (a, p) in assets.iter().zip(&pins) {
                assert_eq!(a.urls, vec![p.url.clone()]);
                assert_eq!((a.sha256.as_str(), a.bytes), (p.sha256, p.bytes));
                assert_eq!(a.pack, pod_release::tool::Pack::File);
                assert_eq!(a.members.len(), 1);
                assert_eq!(a.members[0].path, p.name);
            }
        }
        // The directory of the bundle is the one of `Tool::dir_in`, the
        // same for each architecture.
        let want = Path::new("/s/tools/podos-unkernel").join(format!(
            "podos-20261209-20df62d-{}",
            &crate::machine::guest::kernel::sha256_hex(
                format!(
                    "{}\n{}\n{}\n",
                    pins[0].sha256, pins[1].sha256, pins[2].sha256
                )
                .as_bytes()
            )[..16]
        ));
        for arch in ARCHES {
            assert_eq!(t.dir_in(Path::new("/s/tools"), arch), Some(want.clone()));
        }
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
            sha256: "a051f408d7803f2278b9582e9e8049bc22b40c330fec3201f5b9301d1a2104b5",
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

    /// The Prove of PodUtils/podvm#752, ask 2: the files of the bundle land
    /// in one directory, the one that [`dir_in`] names; a bad second file
    /// leaves no directory. A source of the test gives the bytes, so no
    /// URL is fetched.
    #[test]
    fn the_bundle_is_one_directory_and_a_bad_file_leaves_none() {
        use pod_release::tool::Source;
        let files: [(&str, &[u8]); 3] = [
            ("k.wasm", b"kernel"),
            ("a.erofs", b"alpine"),
            ("d.json", b"{}"),
        ];
        let pins: Vec<Pin> = files
            .iter()
            .map(|(name, body)| Pin {
                name: name.to_string(),
                url: format!("https://127.0.0.1:9/{name}"),
                sha256: Box::leak(crate::machine::guest::kernel::sha256_hex(body).into_boxed_str()),
                bytes: body.len() as u64,
            })
            .collect();
        let t = tool(&pins).unwrap();
        let fetcher = pod_release::fetch::Fetcher::new(podvm_image::net::client_async(
            podvm_image::net::environment(&|_| None),
        ));
        for bad in [None, Some(1)] {
            let tools =
                std::env::temp_dir().join(format!("podvm-uk-one-{}", crate::unkernel::run_id()));
            let give = |a: &Asset, into: &Path| -> Result<bool, String> {
                let i = files
                    .iter()
                    .position(|(n, _)| a.members[0].path == *n)
                    .unwrap();
                let body = if Some(i) == bad {
                    &b"other!"[..]
                } else {
                    files[i].1
                };
                std::fs::write(into, body)
                    .map(|()| true)
                    .map_err(|e| e.to_string())
            };
            let got = crate::assets::fetch_with(
                &fetcher,
                &t,
                &tools,
                &Limits::default(),
                Some(&give as &dyn Source),
            );
            let mut left: Vec<String> = std::fs::read_dir(tools.join(NAME))
                .unwrap()
                .flatten()
                .map(|e| e.file_name().to_string_lossy().to_string())
                .collect();
            left.sort();
            match bad {
                None => {
                    let got = got.unwrap();
                    assert_eq!(
                        Some(got.dir.clone()),
                        t.dir_in(&tools, std::env::consts::ARCH)
                    );
                    for (p, (_, body)) in pins.iter().zip(files) {
                        assert!(present(&got.path(&p.name), p));
                        assert_eq!(std::fs::read(got.path(&p.name)).unwrap(), body);
                    }
                    let stem = got.dir.file_name().unwrap().to_string_lossy().to_string();
                    assert_eq!(left, [".lock".to_string(), stem]);
                }
                Some(_) => {
                    let e = got.unwrap_err();
                    assert!(
                        e.contains("the source of the caller") && !e.contains('\n'),
                        "{e}"
                    );
                    assert_eq!(left, [".lock"], "no partial directory stays");
                }
            }
            let _ = std::fs::remove_dir_all(&tools);
        }
    }
}
