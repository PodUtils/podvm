//! The findings of the probe for `run` and `create`, TODO/probe.md T-1746
//! (ask V-2 of podswarm): from the cache of T-0111 where its key and the
//! build match, and from a probe now where they do not.

/// The findings, and, where `PODVM_DEBUG` is set, one line that says where
/// they came from.
pub(crate) fn findings(verb: &str, store: &podvm_image::Store) -> podvm_probe::Findings {
    let (findings, why) = podvm_image::probe_cache::findings_of(store);
    if std::env::var_os("PODVM_DEBUG").is_some() {
        match why {
            None => eprintln!("podvm {verb}: the probe came from the cache (TODO/probe.md T-1746)"),
            Some(why) => eprintln!("podvm {verb}: the probe ran now: {why} (TODO/probe.md T-1746)"),
        }
    }
    findings
}
