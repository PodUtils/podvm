//! A static tool of a release of PodUtils/static-pkgs, pinned by a service
//! of `pod-services` whose endpoints each give one archive and five facts:
//! `ENDPOINT-sha256`, `ENDPOINT-bytes`, `ENDPOINT-member`,
//! `ENDPOINT-bin-sha256` and `ENDPOINT-bin-bytes` (podcrates `v0.88.0`:
//! `static-pkgs-qemu-user`, `static-pkgs-qemu-system`, `static-pkgs-node`).
//!
//! The fetch is `pod_release::tool` (podcrates): the archive streams
//! through `pod-proxy` (the proxy of the environment) into a partial file
//! bounded by its pinned length, its SHA-256 is checked before a byte is
//! unpacked, the member gets mode 0755 only after its own SHA-256 matched,
//! and one lock of the tool in the store serves two runs that fetch at the
//! same time. A directory in the store whose member holds its SHA-256 is
//! used with no request. The directory is
//! `<store>/tools/NAME/VERSION-DIGEST/` (TODO/enter.md T-2118).

use std::path::{Path, PathBuf};

use pod_release::tool::{Asset, Limits, Pack, Tool};

/// The most bytes that an archive gives out of its decoder before the
/// member comes: a bound of a stream that decompresses without end.
const UNPACKED: u64 = 1 << 30;

/// The suffix of an endpoint for the architecture of the host, as
/// `std::env::consts::ARCH` names it: `amd64` or `arm64`.
pub fn host_suffix(arch: &str) -> Option<&'static str> {
    match arch {
        "x86_64" => Some("amd64"),
        "aarch64" => Some("arm64"),
        _ => None,
    }
}

/// One pin of the archive of an endpoint: its URL, SHA-256 and length, and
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

/// The pin of `endpoint` of `service` from the facts of the service.
pub fn pin(service: &str, endpoint: &str) -> Result<Pin, String> {
    let s = pod_services::get(service)
        .ok_or_else(|| format!("pod-services has no service {service}"))?;
    let text = |fact: &str| {
        s.text(&format!("{endpoint}-{fact}"))
            .ok_or_else(|| format!("{service} has no fact {endpoint}-{fact}"))
    };
    let bytes = |fact: &str| {
        s.int(&format!("{endpoint}-{fact}"))
            .and_then(|n| u64::try_from(n).ok())
            .filter(|n| *n > 0)
            .ok_or_else(|| format!("{service} has no length {endpoint}-{fact} above zero"))
    };
    let url = s
        .endpoint(endpoint)
        .ok_or_else(|| format!("{service} has no endpoint {endpoint}"))?
        .url();
    Ok(Pin {
        url,
        sha256: text("sha256")?.to_string(),
        bytes: bytes("bytes")?,
        member: text("member")?.trim_start_matches("./").to_string(),
        bin_sha256: text("bin-sha256")?.to_string(),
        bin_bytes: bytes("bin-bytes")?,
    })
}

/// The tool of `pod_release` named `name` for `endpoint` of `service`, for
/// the host architecture `arch`.
pub fn tool(service: &str, endpoint: &str, name: &str, arch: &str) -> Result<(Tool, Pin), String> {
    let s = pod_services::get(service)
        .ok_or_else(|| format!("pod-services has no service {service}"))?;
    let version = s
        .text("version")
        .ok_or_else(|| format!("{service} has no fact version"))?;
    let p = pin(service, endpoint)?;
    let asset = Asset::archive(arch, &p.url, &p.sha256, p.bytes, Pack::TarGz)
        .member(&p.member, &p.bin_sha256);
    let t = Tool::new(name, version).asset(asset);
    t.check().map_err(|e| e.why().to_string())?;
    Ok((t, p))
}

/// The path of the member of `p` in `tools` (the directory
/// `<store>/tools`): the directory of `pod_release::tool`.
pub fn path_in(tools: &Path, t: &Tool, p: &Pin) -> PathBuf {
    tools
        .join(&t.name)
        .join(format!("{}-{}", t.version, &p.sha256[..16]))
        .join(&p.member)
}

/// The member of `endpoint` of `service` in `store_root`, fetched where it
/// is not there or fails its SHA-256. `what` names the tool in the one line
/// that `verb` writes before a fetch.
pub fn ensure(
    store_root: &Path,
    verb: &str,
    (service, endpoint, name): (&str, &str, &str),
    what: &str,
) -> Result<PathBuf, String> {
    let arch = std::env::consts::ARCH;
    let (t, p) = tool(service, endpoint, name, arch)?;
    let tools = store_root.join("tools");
    let bin = path_in(&tools, &t, &p);
    if !bin.is_file() {
        std::fs::create_dir_all(&tools).map_err(|e| format!("{}: {e}", tools.display()))?;
        crate::assets::space_floor(&tools, what, 2 * (p.bytes + p.bin_bytes))?;
        eprintln!(
            "podvm {verb}: podvm fetches {what} {} of PodUtils/static-pkgs ({} KiB, pinned by \
             SHA-256) into {}",
            t.version,
            p.bytes >> 10,
            tools.join(&t.name).display()
        );
    }
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("the runtime of the HTTP client: {e}"))?;
    let fetcher = pod_release::fetch::Fetcher::new(client());
    let limits = Limits {
        unpacked: UNPACKED,
        ..Limits::default()
    };
    let got = rt
        .block_on(pod_release::tool::fetch_arch(
            &fetcher, &t, arch, &tools, &limits,
        ))
        .map_err(|e| e.why().to_string())?;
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

/// True where `bin` is a regular executable file of `bytes` bytes.
fn present(bin: &Path, bytes: u64) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::symlink_metadata(bin)
        .is_ok_and(|m| m.is_file() && m.len() == bytes && m.permissions().mode() & 0o111 != 0)
}

/// The HTTP client: the proxy of the environment (both spellings of
/// `NO_PROXY`, as each request of podvm), and the CA file of
/// `SSL_CERT_FILE` where it is set, else the system bundle and the
/// compiled-in roots.
pub fn client() -> pod_proxy::Client {
    use std::sync::Arc;
    let env = podvm_image::net::environment(&|n| std::env::var_os(n));
    let dialer = pod_proxy::Dialer::new(
        pod_proxy::Settings::new("podvm", pod_proxy::ProxyChoice::FromEnvironment(env)),
        Arc::new(pod_proxy::resolve::System::new()),
    );
    let mut settings = pod_tls::Settings::new(pod_tls::Words::new("podvm"));
    if let Some(f) = std::env::var_os("SSL_CERT_FILE").filter(|f| !f.is_empty()) {
        settings.ca_file = Some(pod_tls::CaFile::new("SSL_CERT_FILE", f));
    }
    let context = Arc::new(pod_tls::Context::new(
        Arc::new(rustls::crypto::ring::default_provider()),
        settings,
    ));
    pod_proxy::Client::new(context, Arc::new(dialer)).with_user_agent(podvm_image::net::USER_AGENT)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One rule for each emulator of `static-pkgs-qemu-user` and each host:
    /// the pin builds a tool of `pod_release` (plain member `bin/qemu-NAME`,
    /// SHA-256 of 64 hex digits, a URL of static-pkgs that names the
    /// version), and an endpoint or a service that is not there is
    /// refused by name.
    #[test]
    fn each_qemu_user_pin_builds_a_tool_and_a_missing_one_is_refused() {
        let names = [
            "aarch64",
            "arm",
            "i386",
            "loongarch64",
            "ppc64",
            "ppc64le",
            "riscv64",
            "s390x",
            "x86-64",
        ];
        for host in ["x86_64", "aarch64"] {
            let suffix = host_suffix(host).expect(host);
            for q in names {
                let ep = format!("qemu-{q}-{suffix}");
                let (t, p) = tool("static-pkgs-qemu-user", &ep, "qemu-user", host)
                    .unwrap_or_else(|e| panic!("{ep}: {e}"));
                assert_eq!(
                    p.member,
                    format!("bin/qemu-{}", q.replace('-', "_")),
                    "{ep}"
                );
                assert!(
                    p.url
                        .starts_with("https://github.com/PodUtils/static-pkgs/"),
                    "{p:?}"
                );
                assert!(p.url.contains(&t.version), "{p:?}");
                assert!(p.bin_bytes > p.bytes, "{p:?}");
                let at = path_in(Path::new("/s/tools"), &t, &p);
                assert!(
                    at.starts_with(format!("/s/tools/qemu-user/{}-", t.version)),
                    "{at:?}"
                );
            }
        }
        for (svc, ep) in [
            ("static-pkgs-qemu-user", "qemu-mips-amd64"),
            ("static-pkgs-qemu-user", ""),
            ("no-such-service", "qemu-riscv64-amd64"),
        ] {
            let e = tool(svc, ep, "qemu-user", "x86_64").unwrap_err();
            assert!(e.contains(svc) || e.contains(ep), "{e}");
        }
        assert_eq!(host_suffix("riscv64"), None);
    }

    /// A file of another length, a file that is not executable and a
    /// symbolic link are not present.
    #[test]
    fn only_an_executable_file_of_the_pinned_length_is_present() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!(
            "podvm-static-pkgs-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        std::fs::create_dir_all(&d).unwrap();
        let f = d.join("q");
        assert!(!present(&f, 3));
        for (bytes, mode, want) in [
            (&b"ab"[..], 0o755, false),
            (b"abc", 0o755, true),
            (b"abc", 0o644, false),
        ] {
            std::fs::write(&f, bytes).unwrap();
            std::fs::set_permissions(&f, std::fs::Permissions::from_mode(mode)).unwrap();
            assert_eq!(present(&f, 3), want, "{bytes:?} {mode:o}");
        }
        let l = d.join("link");
        std::os::unix::fs::symlink(&f, &l).unwrap();
        assert!(!present(&l, 3));
        let _ = std::fs::remove_dir_all(&d);
    }
}
