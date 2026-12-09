//! TODO/cli.md T-1825: the end of a detached run in its `--report`. `run
//! -d` writes the report at the start; the launcher, and `run -d` again
//! after its write, put the end of the record into it. Each writes the
//! same values, so the order of the two does not matter.

use crate::Container;
use pod_hostprobe::usage::oom_kills_of;
use pod_supervise::end::Reason;
use std::path::Path;

/// Write the end of `c` into the report at `path`, with the OOM kills of
/// the cgroup `leaf` of the run where it has one. A record with no end
/// yet, or a path with no report yet, changes nothing.
pub fn finish(
    path: &Path,
    c: &Container,
    leaf: Option<&Path>,
    ownership: Option<&str>,
) -> Result<(), String> {
    let Some(code) = c.exit_code else {
        return Ok(());
    };
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("{}: {e}", path.display())),
    };
    let mut r: serde_json::Value =
        serde_json::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    let end = c.end.as_ref();
    let signalled = end.is_some_and(|e| matches!(e.reason, Reason::Signal | Reason::Wall));
    r["exit_code"] = code.into();
    r["signal"] = if signalled && code > 128 {
        (code - 128).into()
    } else {
        serde_json::Value::Null
    };
    r["timed_out"] = end.is_some_and(|e| e.reason == Reason::Wall).into();
    r["ended"] = c.finished_at.clone().into();
    // PodUtils/podrunner#296 ask 6 (TODO/supervise.md T-1969): the OOM
    // kills of the leaf of the run, where the run has one. The reader is
    // `pod_hostprobe::usage` (podcrates `v0.82.1`). T-2201: the leaf is an
    // argument, as no writer of the report stays in it.
    if let Some(n) = leaf.and_then(oom_kills_of) {
        r["oom_kills"] = n.into();
    }
    // TODO/probe.md T-2220: an added optional field, as `oom_kills`; a call
    // with no words leaves the key that an earlier writer set.
    if let Some(o) = ownership {
        r["ownership"] = o.into();
    }
    if let Some(e) = end {
        r["wall_ms"] = e.run_ms.into();
        r["user_ms"] = e.user_ms.into();
        r["system_ms"] = e.system_ms.into();
        r["max_rss_kib"] = e.max_rss_kib.into();
    }
    let body = serde_json::to_string_pretty(&r).map_err(|e| e.to_string())? + "\n";
    // The one atomic replace of a file (TODO/deps.md T-2066): its error
    // names the step and the path.
    pod_core::files::replace(path, body.as_bytes(), pod_core::files::Mode::Exact(0o644))
        .map(drop)
        .map_err(|e| e.to_string())
}

/// The cgroup of this process where it is a leaf of podvm (`podvm-ID`,
/// TODO/cli.md T-1747), else `None`: a cgroup of another owner has no
/// count of this run.
pub fn own_leaf() -> Option<std::path::PathBuf> {
    let text = std::fs::read_to_string("/proc/self/cgroup").ok()?;
    let rel = text.lines().find_map(|l| l.strip_prefix("0::"))?;
    let leaf = Path::new("/sys/fs/cgroup").join(rel.trim_start_matches('/'));
    let name = leaf.file_name()?.to_str()?;
    (name.starts_with("podvm-") && !rel.contains("..")).then_some(leaf)
}
