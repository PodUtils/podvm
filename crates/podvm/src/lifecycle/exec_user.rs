//! The user of an `exec` into a container (TODO/cli.md T-2261).

/// TODO/cli.md T-2261: the `--user` of an `exec` into a container: its own
/// `-u` (`asked`), else the ids that the run gave its payload, as docker's
/// `exec` runs as the user of the run.
///
/// The record of the run (`run_env`) holds the ids that the run resolved:
/// `PODVM_IDENTITY` (the `-u` of the run, or the image's `USER` where the
/// interposer drops to it), else `PODVM_USERNS_IDS` (the ids of the user
/// namespace of the run). A record of each podvm since T-0711 holds them.
/// A run that applied no ids (uid 0, or an image's `USER` that the run only
/// reported) records neither, and the exec keeps the identity of the
/// caller, as the run did. A value that is not `UID[:GID]` in decimal is
/// ignored, so a damaged record gives the old behaviour and no refusal.
/// Only the ids go on: no other variable of the record reaches the payload
/// (TODO/cli.md T-2054).
pub fn exec_user<S: AsRef<std::ffi::OsStr>>(asked: Option<&str>, run_env: &[S]) -> Option<String> {
    fn ids(v: &str) -> bool {
        let num = |s: &str| !s.is_empty() && s.len() <= 10 && s.bytes().all(|c| c.is_ascii_digit());
        match v.split_once(':') {
            Some((u, g)) => num(u) && num(g),
            None => num(v),
        }
    }
    if let Some(spec) = asked {
        return Some(spec.to_string());
    }
    [
        crate::interpose::IDENTITY_VAR,
        podvm_supervise::table::USERNS_IDS_VAR,
    ]
    .into_iter()
    .find_map(|name| podvm_enter::envvar::last(run_env, name).filter(|v| ids(v)))
    .map(str::to_string)
}
