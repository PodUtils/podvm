//! The Node.js of the unkernel runner (TODO/enter.md T-2119): the static
//! Node.js of a release of PodUtils/static-pkgs, pinned by `pod-services`
//! (`static-pkgs-node`, podcrates `v0.88.0`), so that the tier needs no
//! node on the host.
//!
//! The fetch is `pod_release::tool` (podcrates, the pinned fetch of a
//! static tool) through `crate::assets::pinned_tool`: the archive streams
//! through `pod-proxy` (the proxy and the trust of podvm) into a partial
//! file bounded by its pinned length, its SHA-256 is checked before a byte
//! is unpacked, a break keeps the partial file for a resume, `bin/node` gets mode 0755 only after its own SHA-256
//! matched, and one lock of the tool in the store serves two runs that
//! fetch at the same time. The directory is
//! `<store>/tools/node/<version>-<digest>/`.
//!
//! The caller's `UNKERNEL_NODE` wins, and podvm then fetches nothing.

use std::path::{Path, PathBuf};

use pod_release::tool::{Asset, Limits, Pack, Tool};

use crate::assets::pinned_present as present;

/// The service of `pod-services` that pins the archives.
pub const SERVICE: &str = "static-pkgs-node";

/// The variable of the runner that names node; where it is set, podvm
/// fetches no node.
pub const VAR: &str = "UNKERNEL_NODE";

/// The name of the tool in the store.
const NAME: &str = "node";

/// The most bytes that the archive gives out of its decoder before the
/// member comes: a bound of a stream that decompresses without end.
const UNPACKED: u64 = 1 << 30;

/// The endpoint of `pod-services` for the architecture `arch` of the host,
/// as `std::env::consts::ARCH` names it.
pub fn endpoint(arch: &str) -> Option<&'static str> {
    match arch {
        "x86_64" => Some("node-amd64"),
        "aarch64" => Some("node-arm64"),
        _ => None,
    }
}

/// One pin of the archive of `endpoint`: its URL, SHA-256 and length, and
/// the member with its SHA-256 and length.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Pin {
    pub url: String,
    pub sha256: String,
    pub bytes: u64,
    /// The path in the archive, with no `./` before it.
    pub member: String,
    pub bin_sha256: String,
    pub bin_bytes: u64,
}

fn service() -> Result<&'static pod_services::Service, String> {
    pod_services::get(SERVICE).ok_or_else(|| format!("pod-services has no service {SERVICE}"))
}

/// The version of the pinned release.
pub fn version() -> Result<&'static str, String> {
    service()?
        .text("version")
        .ok_or_else(|| format!("{SERVICE} has no fact version"))
}

/// The pin of `endpoint` from the facts of the service.
pub fn pin(endpoint: &str) -> Result<Pin, String> {
    let s = service()?;
    let text = |fact: &str| {
        s.text(&format!("{endpoint}-{fact}"))
            .ok_or_else(|| format!("{SERVICE} has no fact {endpoint}-{fact}"))
    };
    let bytes = |fact: &str| {
        s.int(&format!("{endpoint}-{fact}"))
            .and_then(|n| u64::try_from(n).ok())
            .filter(|n| *n > 0)
            .ok_or_else(|| format!("{SERVICE} has no length {endpoint}-{fact} above zero"))
    };
    let url = s
        .endpoint(endpoint)
        .ok_or_else(|| format!("{SERVICE} has no endpoint {endpoint}"))?
        .url();
    let member = text("member")?;
    let member = member.trim_start_matches("./").to_string();
    Ok(Pin {
        url,
        sha256: text("sha256")?.to_string(),
        bytes: bytes("bytes")?,
        member,
        bin_sha256: text("bin-sha256")?.to_string(),
        bin_bytes: bytes("bin-bytes")?,
    })
}

/// The tool of `pod_release` for the architecture `arch`.
pub fn tool(arch: &str) -> Result<(Tool, Pin), String> {
    let ep = endpoint(arch).ok_or_else(|| {
        format!("static-pkgs publishes no static Node.js for the architecture {arch}")
    })?;
    let p = pin(ep)?;
    let asset = Asset::archive(arch, &p.url, &p.sha256, p.bytes, Pack::TarGz)
        .member(&p.member, &p.bin_sha256);
    let t = Tool::new(NAME, version()?).asset(asset);
    t.check().map_err(|e| e.why().to_string())?;
    Ok((t, p))
}

/// The path of node in `tools` (the directory `<store>/tools`) for the
/// pin `p` of version `version`: the directory of `pod_release::tool`.
fn path_in(tools: &Path, version: &str, p: &Pin) -> PathBuf {
    tools
        .join(NAME)
        .join(format!("{version}-{}", &p.sha256[..16]))
        .join(&p.member)
}

/// The static node in `store_root`, fetched where it is not there yet.
/// `verb` names the command in the one line before a fetch.
pub fn ensure(store_root: &Path, verb: &str) -> Result<PathBuf, String> {
    let (t, p) = tool(std::env::consts::ARCH)?;
    let tools = store_root.join("tools");
    let bin = path_in(&tools, &t.version, &p);
    if present(&bin, p.bin_bytes) {
        return Ok(bin);
    }
    std::fs::create_dir_all(&tools).map_err(|e| format!("{}: {e}", tools.display()))?;
    crate::assets::space_floor(
        &tools,
        "the static Node.js of the unkernel tier",
        2 * (p.bytes + p.bin_bytes),
    )?;
    eprintln!(
        "podvm {verb}: podvm fetches the static Node.js {} of PodUtils/static-pkgs ({} MiB, \
         pinned by SHA-256) into {}",
        t.version,
        p.bytes >> 20,
        tools.join(NAME).display()
    );
    let limits = Limits {
        unpacked: UNPACKED,
        ..Limits::default()
    };
    let got = crate::assets::pinned_tool(&t, &tools, &limits)?;
    let path = got.path(&p.member);
    if !present(&path, p.bin_bytes) {
        return Err(format!(
            "{}: not an executable file of the pinned {} bytes after the fetch",
            path.display(),
            p.bin_bytes
        ));
    }
    Ok(path)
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
            assert_eq!(endpoint(arch), Some(ep));
            let (t, p) = tool(arch).unwrap_or_else(|e| panic!("{arch}: {e}"));
            assert_eq!(t.name, "node");
            assert!(p.url.contains(&format!("node-{}", t.version)), "{p:?}");
            assert!(p
                .url
                .starts_with("https://github.com/PodUtils/static-pkgs/"));
            assert_eq!(p.member, "bin/node");
            assert!(p.bin_bytes > p.bytes, "{p:?}");
            assert!(
                path_in(Path::new("/s/tools"), &t.version, &p).starts_with(format!(
                    "/s/tools/node/{}-{}",
                    t.version,
                    &p.sha256[..16]
                ))
            );
        }
        for arch in ["riscv64", "x86", "arm", "", "powerpc64"] {
            assert_eq!(endpoint(arch), None);
            let e = tool(arch).unwrap_err();
            assert!(e.contains("no static Node.js") && e.contains(arch), "{e}");
        }
    }

    /// A file of another length, a file that is not executable and a
    /// symbolic link are not present: each is fetched again.
    #[test]
    fn only_an_executable_file_of_the_pinned_length_is_present() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("podvm-uk-node-{}", crate::unkernel::run_id()));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("node");
        assert!(!present(&f, 3));
        for (bytes, mode, want) in [
            (&b"ab"[..], 0o755, false),
            (b"abc", 0o755, true),
            (b"abc", 0o644, false),
            (b"abcd", 0o755, false),
        ] {
            std::fs::write(&f, bytes).unwrap();
            std::fs::set_permissions(&f, std::fs::Permissions::from_mode(mode)).unwrap();
            assert_eq!(present(&f, 3), want, "{bytes:?} {mode:o}");
        }
        let l = d.join("link");
        std::os::unix::fs::symlink(&f, &l).unwrap();
        std::fs::set_permissions(&f, std::fs::Permissions::from_mode(0o755)).unwrap();
        assert!(!present(&l, 3));
        let _ = std::fs::remove_dir_all(&d);
    }
}
