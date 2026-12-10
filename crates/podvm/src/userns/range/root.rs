//! TODO/probe.md T-2286 (PodUtils/podvm#799): the subordinate range of a
//! caller that is uid 0, by opt-in. The identity stays the default: a host
//! root that sets no value of [`super::VAR`] gets the run as before.
//!
//! `PODVM_USERNS_RANGE=1` takes the lines of `root` in `/etc/subuid` and
//! `/etc/subgid`; `PODVM_USERNS_RANGE=START:COUNT` names the range. A run
//! on the namespace rung of pod-enter then gives the range to the plan
//! (`Plan::userns_range`, podcrates `v0.92.0`, PodUtils/podcrates#318):
//! pod-enter makes the user namespace of the payload only, writes `0 START
//! COUNT` itself (no `newuidmap`), and nests its lock (T-2279). Host uid 0
//! is in no map, so no process of the payload can become it. podvm itself
//! stays host root: the store, `HOME` and each verb of the store stay
//! those of host root, and `run -d`, `create`, `start` and `restart` take
//! the range from the record
//! (`podvm_supervise::launcher::ROOT_RANGE_VAR`).
//!
//! The tree of the run is given to the range before the entry
//! (`podvm_supervise::launcher::shift_tree`): an id X of the image becomes
//! host id START+X, so that uid 0 of the payload owns the files of root.

use pod_hostprobe::subid::{self, Range};

use super::fits::outside;
use super::plan::Refusal;

/// What the value of [`super::VAR`] asks of a caller that is uid 0.
#[derive(Debug, PartialEq, Eq)]
pub enum Ask {
    /// No range: the identity, as before (no value, `0`, or another word).
    No,
    /// `1`: the lines of `root` in `/etc/subuid` and `/etc/subgid`.
    Lines,
    /// `START:COUNT`: this range for the uids and the gids.
    Named(Range),
}

/// The [`Ask`] of the value `var`, or the line of a value `START:COUNT`
/// that is not a range: START of 1 or more (host uid 0 stays out of the
/// maps), COUNT of 1 or more, and the last id under `u32::MAX`.
pub fn ask(var: Option<&str>) -> Result<Ask, String> {
    let Some(v) = var else {
        return Ok(Ask::No);
    };
    if v == "1" {
        return Ok(Ask::Lines);
    }
    let Some((s, c)) = v.split_once(':') else {
        return Ok(Ask::No);
    };
    let number = |w: &str| {
        w.parse::<u32>()
            .ok()
            .filter(|_| !w.is_empty() && w.bytes().all(|b| b.is_ascii_digit()))
    };
    let bad = |why: &str| format!("{} value {v:?} is not START:COUNT: {why}", super::VAR);
    let (Some(start), Some(count)) = (number(s), number(c)) else {
        return Err(bad("each part is a decimal number of 32 bits"));
    };
    if start == 0 {
        return Err(bad("a START of 0 maps uid 0 of the host"));
    }
    if count == 0 {
        return Err(bad("a COUNT of 0 maps no id"));
    }
    if start.checked_add(count).is_none_or(|end| end == u32::MAX) {
        return Err(bad("the range goes past the last id"));
    }
    Ok(Ask::Named(Range { start, count }))
}

/// What the host gives for the range of uid 0.
pub(super) struct RootFacts<'a> {
    pub(super) ask: Result<Ask, String>,
    pub(super) subuid: Result<Option<Vec<u8>>, String>,
    pub(super) subgid: Result<Option<Vec<u8>>, String>,
    pub(super) maps: (&'a str, &'a str),
}

/// The range of uid 0, or why there is none. [`Refusal::Silent`] where the
/// caller does not ask; else each defect is one line. pod-enter maps one
/// range for the uids and the gids, so the lines of root in the two files
/// must name the same range.
pub(super) fn decide_root(f: RootFacts) -> Result<Range, Refusal> {
    let said = |why: &str| Refusal::Said(super::plan::said_line(0, why));
    let ranges = match f.ask.map_err(|w| said(&w))? {
        Ask::No => return Err(Refusal::Silent),
        Ask::Named(r) => [r, r],
        Ask::Lines => {
            let range = |path: &str, bytes: Result<Option<Vec<u8>>, String>| match bytes {
                Ok(Some(b)) => match subid::find(&b, Some("root"), 0) {
                    Ok(Some(r)) => Ok(r),
                    Ok(None) => Err(format!("{path} has no line of root")),
                    Err(why) => Err(format!("{path} is not used: {why}")),
                },
                Ok(None) => Err(format!("{path} is missing")),
                Err(why) => Err(why),
            };
            [
                range(subid::SUBUID, f.subuid).map_err(|w| said(&w))?,
                range(subid::SUBGID, f.subgid).map_err(|w| said(&w))?,
            ]
        }
    };
    for (file, r) in [(subid::SUBUID, ranges[0]), (subid::SUBGID, ranges[1])] {
        if r.start == 0 {
            return Err(said(&format!(
                "the range of root in {file} starts at 0, so it maps uid 0 of the host"
            )));
        }
        if r.count == 0 || r.start.checked_add(r.count).is_none_or(|e| e == u32::MAX) {
            return Err(said(&format!(
                "the range of root in {file} holds no id, or goes past the last id"
            )));
        }
    }
    if ranges[0] != ranges[1] {
        let shown = |r: Range| format!("{}:{}", r.start, r.count);
        return Err(said(&format!(
            "the lines of root name {} in {} and {} in {}, and pod-enter maps one range for \
             the uids and the gids; set {}=START:COUNT",
            shown(ranges[0]),
            subid::SUBUID,
            shown(ranges[1]),
            subid::SUBGID,
            super::VAR
        )));
    }
    if let Some(why) = outside(f.maps.0, f.maps.1, ranges[0], ranges[1]) {
        return Err(said(&why));
    }
    Ok(ranges[0])
}

/// What a run of a caller that is uid 0 of the initial namespace gets.
#[derive(Debug, PartialEq, Eq)]
pub enum Route {
    /// The ids of the host, with no line: no value asks for the range.
    Host,
    /// The ids of the host, with this line: the value asks, and the host
    /// or the entry does not give the range.
    Line(String),
    /// The range goes to the plan of pod-enter.
    Range(Range),
    /// The run stops with this line and 125: the ids of the payload are
    /// not in the range.
    Refuse(String),
}

/// The route of a run of uid 0 ([`Route`]): `decided` is [`decide_root`];
/// `refused_entry` names the entry of the run where it is not a payload of
/// pod-enter on the namespace rung (a loader, a forced rung, the init of
/// the image), the only entry that takes the range; `ids` are the ids of
/// the payload (`-u`, the image's `USER`; `None`: uid 0).
pub fn route(
    decided: &Result<Range, Refusal>,
    refused_entry: Option<&str>,
    ids: Option<(u32, u32)>,
) -> Route {
    let r = match decided {
        Err(Refusal::Silent) => return Route::Host,
        Err(Refusal::Said(w)) => return Route::Line(w.clone()),
        Ok(r) => *r,
    };
    if let Some(what) = refused_entry {
        return Route::Line(super::plan::said_line(
            0,
            &format!("the range needs a payload of pod-enter on the namespace rung, and {what}"),
        ));
    }
    let (uid, gid) = ids.unwrap_or((0, 0));
    if uid >= r.count || gid >= r.count || (uid == 0 && gid != 0) {
        return Route::Refuse(format!(
            "the ids {uid}:{gid} of the payload are not in the subordinate id range of uid 0 \
             ({}:{}, the ids 0-{} inside; uid 0 takes gid 0), so podvm refuses rather than run \
             them as another id",
            r.start,
            r.count,
            r.count - 1
        ));
    }
    Route::Range(r)
}

/// The range of uid 0 of this process, or why there is none; one
/// computation for each process.
fn checked() -> &'static Result<Range, Refusal> {
    static ONCE: std::sync::OnceLock<Result<Range, Refusal>> = std::sync::OnceLock::new();
    ONCE.get_or_init(|| {
        let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
        let maps = (read("/proc/self/uid_map"), read("/proc/self/gid_map"));
        decide_root(RootFacts {
            ask: ask(std::env::var(super::VAR).ok().as_deref()),
            subuid: super::plan::bounded(subid::SUBUID),
            subgid: super::plan::bounded(subid::SUBGID),
            maps: (&maps.0, &maps.1),
        })
    })
}

/// Does this process of host root have a range that a run can take? A
/// foreground run then lets pod-enter bind its volumes
/// (`run::binds::serves`), so that it enters the namespace rung.
pub fn root_has_range() -> bool {
    super::super::host_root() && checked().is_ok()
}

/// The range that the run of this process gives to the plan of pod-enter.
static TAKEN: std::sync::OnceLock<Range> = std::sync::OnceLock::new();

/// In `run` and `create`, before the banner: the [`route`] of a caller that
/// is host root. The range goes into [`TAKEN`] (the banner, `--report` and
/// `inspect` say it), and its highest id inside is returned. A [`Route::Line`]
/// is said once on stderr; a [`Route::Refuse`] stops with its line and 125.
/// `None` for each other caller and route.
pub fn take_root_range(
    verb: &str,
    refused_entry: Option<&str>,
    ids: Option<(u32, u32)>,
) -> Result<Option<u64>, i32> {
    if let Some(r) = TAKEN.get() {
        return Ok(Some(u64::from(r.count) - 1));
    }
    if !super::super::host_root() {
        return Ok(None);
    }
    match route(checked(), refused_entry, ids) {
        Route::Host => Ok(None),
        Route::Line(w) => {
            eprintln!("podvm: {w}; the payload keeps the ids of the host (TODO/probe.md T-2286)");
            Ok(None)
        }
        Route::Refuse(w) => {
            eprintln!("podvm {verb}: {w} (TODO/probe.md T-2286)");
            Err(podvm_image::error::EXIT_RUNTIME_ERROR)
        }
        Route::Range(r) => {
            let _ = TAKEN.set(r);
            Ok(Some(u64::from(r.count) - 1))
        }
    }
}

/// The range of uid 0 that the payload of this run takes, `(START, COUNT)`:
/// the banner and the report say `ownership: mapped (0 -> START, COUNT ids)`.
pub fn root_mapped() -> Option<(u32, u32)> {
    TAKEN.get().map(|r| (r.start, r.count))
}

/// The name of the row of pod-hostprobe that calls `pivot_root(2)` with two
/// paths that do not exist: the kernel answers `ENOENT`, and a filter
/// (Docker's default seccomp profile) answers `EPERM` first.
pub const PIVOT_ROW: &str = "pivot_root(2) bogus paths";

/// The banner line of the moved root (PodUtils/podvm#809 ask 2, T-2318),
/// or `None`: where `mapped` (the range of this run) is set and the row
/// [`PIVOT_ROW`] of `findings` got `EPERM`, pod-enter moves the root mount
/// in place of the pivot. The line names the accepted risk.
pub fn moved_root_line(findings: &podvm_probe::Findings, mapped: bool) -> Option<String> {
    let eperm = pod_hostprobe::sys::EPERM;
    let refused = findings
        .rows
        .iter()
        .any(|(n, out)| *n == PIVOT_ROW && out.errno == Some(eperm));
    (mapped && refused).then(|| {
        "moved root: this host refuses pivot_root (EPERM), so pod-enter moves the root mount \
         in place of the pivot; the old root of the host stays under the root of the payload, \
         the payload can list the mounts of the host (paths, types and sources; no file \
         content) on Linux 6.8 and later, and each mount of the host stays busy until the run \
         ends (docs/limits.md, PodUtils/podvm#809)\n"
            .to_string()
    })
}

#[cfg(test)]
mod tests;
