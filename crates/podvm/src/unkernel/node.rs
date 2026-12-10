//! The Node.js of the unkernel runner (TODO/enter.md T-2119): the static
//! Node.js of a release of PodUtils/static-pkgs, pinned by `pod-services`
//! (`static-pkgs-node`, podcrates `v0.88.0`), so that the tier needs no
//! node on the host.
//!
//! The pin, the store copy and the fetch are those of
//! `crate::assets::static_pkgs` (one copy, T-2297): `Tool::cached` takes a
//! copy of the pinned length and mode 0755 with no hash and no request;
//! else `pod_release::tool` streams the archive through `pod-proxy` into a
//! partial file bounded by its pinned length, checks its SHA-256 before a
//! byte is unpacked, and gives `bin/node` mode 0755 only after its own
//! SHA-256 matched. The directory is `<store>/tools/node/<version>-<digest>/`.
//! Node differs from the podos emulators only by its service, its endpoint
//! and the size of its archive in the line before a fetch (MiB, not KiB).
//!
//! The caller's `UNKERNEL_NODE` wins, and podvm then fetches nothing.

use std::path::{Path, PathBuf};

use crate::assets::static_pkgs;

/// The service of `pod-services` that pins the archives (its handle:
/// podvm links only the services that it names, PodUtils/podvm#745).
pub const SERVICE: &pod_services::Service = &pod_services::id::STATIC_PKGS_NODE;

/// The variable of the runner that names node; where it is set, podvm
/// fetches no node.
pub const VAR: &str = "UNKERNEL_NODE";

/// The name of the tool in the store.
const NAME: &str = "node";

/// The endpoint of `pod-services` for the architecture `arch` of the host,
/// as `std::env::consts::ARCH` names it.
pub fn endpoint(arch: &str) -> Option<String> {
    static_pkgs::host_suffix(arch).map(|s| format!("node-{s}"))
}

/// The version of the pinned release.
pub fn version() -> Result<&'static str, String> {
    SERVICE
        .text("version")
        .ok_or_else(|| format!("{} has no fact version", SERVICE.id()))
}

/// The static node in `store_root`, fetched where it is not there yet.
/// `verb` names the command in the one line before a fetch.
pub fn ensure(store_root: &Path, verb: &str) -> Result<PathBuf, String> {
    let arch = std::env::consts::ARCH;
    let ep = endpoint(arch).ok_or_else(|| {
        format!("static-pkgs publishes no static Node.js for the architecture {arch}")
    })?;
    static_pkgs::ensure(
        store_root,
        verb,
        (SERVICE, &ep, NAME),
        "the static Node.js of the unkernel tier",
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One rule for each host: the pin of `pod-services` builds a tool of
    /// `pod_release` (plain member path, SHA-256 of 64 hex digits), its URL
    /// names the version, and a host with no build is refused by name.
    #[test]
    fn each_host_has_a_pin_and_another_host_is_refused() {
        for (arch, ep) in [("x86_64", "node-amd64"), ("aarch64", "node-arm64")] {
            assert_eq!(endpoint(arch).as_deref(), Some(ep));
            let (t, p) = static_pkgs::tool(SERVICE, ep, NAME, arch)
                .unwrap_or_else(|e| panic!("{arch}: {e}"));
            assert_eq!(t.name, "node");
            assert_eq!(Some(t.version.as_str()), version().ok());
            assert!(p.url.contains(&format!("node-{}", t.version)), "{p:?}");
            assert!(p
                .url
                .starts_with("https://github.com/PodUtils/static-pkgs/"));
            assert_eq!(p.member, "bin/node");
            assert!(p.bin_bytes > p.bytes, "{p:?}");
            assert!(
                static_pkgs::path_in(Path::new("/s/tools"), &t, &p).starts_with(format!(
                    "/s/tools/node/{}-{}",
                    t.version,
                    &p.sha256[..16]
                ))
            );
        }
        for arch in ["riscv64", "x86", "arm", "", "powerpc64"] {
            assert_eq!(endpoint(arch), None);
        }
    }
}
