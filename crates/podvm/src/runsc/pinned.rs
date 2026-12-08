//! The pinned runsc of gVisor (TODO/enter.md T-2009; COORD-208,
//! PodUtils/podvm#604).
//!
//! Where `PODVM_RUNSC` is unset and `PATH` holds no `runsc`, the runsc tier
//! takes the release of gVisor that the service `gvisor-release` of
//! `pod-services` pins: the archive of the architecture of the host, its
//! SHA-256 and its length, and the SHA-256 of each member (`runsc` and the
//! six files of `gvisor-bin/`). `pod_release::tool` fetches it once into
//! `<store>/tools/gvisor/` through the proxy and the trust of podvm: the
//! publisher's URL first, then the mirror on the release of podcrates. The
//! crate streams into a partial file bounded by the pinned length, resumes a
//! break, checks the SHA-256 of the archive before it unpacks a byte and the
//! SHA-256 of each member before it gives it mode 0755, and holds a lock of
//! the store, so two runs fetch it once. A cached copy is checked again by
//! its digests before each use. podvm keeps no second copy of a host or of a
//! sum: each pin is a fact of `pod-services`.

use std::path::{Path, PathBuf};

use pod_release::tool::{Asset, How, Limits, Pack, Tool};

/// The service of `pod-services` that holds the pins.
pub const SERVICE: &str = "gvisor-release";

/// The member that the tier runs.
pub const RUNSC: &str = "runsc";

/// The architectures of the pins: `std::env::consts::ARCH`, and the name
/// of the host in the facts of the service.
const HOSTS: [(&str, &str); 2] = [("x86_64", "amd64"), ("aarch64", "arm64")];

/// The name of the fact of a member: `amd64-gvisor-bin-gvisor-sentry` for
/// `gvisor-bin/gvisor_sentry` of an amd64 host.
fn member_fact(host: &str, member: &str) -> String {
    format!("{host}-{}", member.replace(['/', '_'], "-"))
}

/// The pins of `service` as a tool of `pod_release`; an error names the
/// fact that is missing or the pin that has no form.
pub fn tool_of(service: &pod_services::Service) -> Result<Tool, String> {
    let fact = |name: &str| {
        service
            .text(name)
            .ok_or_else(|| format!("the service {} has no fact {name}", service.id()))
    };
    let mut t = Tool::new("gvisor", fact("version")?);
    let members = service
        .texts("members")
        .ok_or_else(|| format!("the service {} has no fact members", service.id()))?;
    for (arch, host) in HOSTS {
        let url = |name: String| {
            service
                .endpoint(&name)
                .map(|e| e.url())
                .ok_or_else(|| format!("the service {} has no endpoint {name}", service.id()))
        };
        let bytes = service
            .int(&format!("archive-{host}-bytes"))
            .and_then(|b| u64::try_from(b).ok())
            .ok_or_else(|| {
                format!(
                    "the service {} has no length of archive-{host}",
                    service.id()
                )
            })?;
        let mut asset = Asset::archive(
            arch,
            &url(format!("archive-{host}"))?,
            fact(&format!("archive-{host}-sha256"))?,
            bytes,
            Pack::TarBz2,
        )
        .mirror(&url(format!("mirror-{host}"))?);
        for m in members {
            let m: &str = m.as_ref();
            asset = asset.member(m, fact(&format!("{}-sha256", member_fact(host, m)))?);
        }
        t = t.asset(asset);
    }
    t.check().map_err(|e| e.to_string())?;
    Ok(t)
}

/// The pinned tool of [`SERVICE`].
pub fn tool() -> Result<Tool, String> {
    let service = pod_services::get(SERVICE)
        .ok_or_else(|| format!("pod-services holds no service {SERVICE}"))?;
    tool_of(service)
}

/// The directory of the pinned tools in a store.
pub fn store_dir(store_root: &Path) -> PathBuf {
    store_root.join("tools")
}

/// True where the directory of the tools `dir` holds a copy of `t` (a
/// name that does not start with a dot). The copy is not checked here:
/// [`ensure`] checks it by its digests before each use, and `podvm doctor`
/// reads this only (TODO/cli.md T-2273).
pub fn held(dir: &Path, t: &Tool) -> bool {
    std::fs::read_dir(dir.join(&t.name)).is_ok_and(|entries| {
        entries
            .flatten()
            .any(|e| !e.file_name().to_string_lossy().starts_with('.'))
    })
}

/// The pinned `runsc` in the store of `store_root`, fetched where the store
/// does not hold it or its copy fails its check. `verb` names the command
/// in each line on stderr. An error is one line that says why: the network
/// or the proxy, a length or a digest that is not the pin, the store.
pub fn ensure(verb: &str, store_root: &Path) -> Result<PathBuf, String> {
    let t = tool()?;
    // `Tool::of_arch` (podcrates `v0.90.0`, T-2276) gives each asset of
    // the architecture; the line says the sum of their lengths.
    let assets = t.of_arch(std::env::consts::ARCH);
    if assets.is_empty() {
        return Err(format!(
            "gVisor {} has no pinned archive for the architecture {}",
            t.version,
            std::env::consts::ARCH
        ));
    }
    let bytes: u64 = assets.iter().map(|a| a.bytes).sum();
    let dir = store_dir(store_root);
    // A store that holds a copy says nothing before the check: the crate
    // checks the copy by its digests and fetches only where it fails.
    let held = held(&dir, &t);
    if !held {
        eprintln!(
            "podvm {verb}: no runsc on PATH and no {}: podvm takes gVisor {} of its store \
         ({}), and fetches it first where the store does not hold it ({} bytes; \
         TODO/enter.md T-2009)",
            super::VAR,
            t.version,
            dir.join(&t.name).display(),
            bytes
        );
    }
    let installed = crate::assets::pinned_tool(&t, &dir, &Limits::default())?;
    match &installed.how {
        How::Cached => {}
        How::Fetched => eprintln!(
            "podvm {verb}: fetched gVisor {} into {}",
            t.version,
            installed.dir.display()
        ),
        How::Repaired(why) => eprintln!(
            "podvm {verb}: the copy of gVisor {} in the store failed its check ({why}); \
             fetched it again into {}",
            t.version,
            installed.dir.display()
        ),
    }
    Ok(installed.path(RUNSC))
}

#[cfg(test)]
#[path = "pinned_tests.rs"]
mod tests;
