//! TODO/cli.md T-2319 (QA-B45-02): two checks that keep the cache true
//! where the confinement key stays the same.
//!
//! 1. The key of `pod-hostprobe` has no part for the groups of the caller
//!    or the mode of `/dev/kvm`. A user that a new group lets open
//!    `/dev/kvm` had the same key, and `box` read the old `EACCES` from
//!    the cache. One `open(2)` of the device is the check: where its
//!    answer is not the answer of the cache, the probe runs again.
//! 2. `podvm probe` measures now, and its answer replaces the cache that
//!    `run` and `box` read.

use pod_hostprobe::sys::Errno;
use pod_hostprobe::verdict::{Outcome, Verdict};
use podvm_probe::select::Selection;

/// The row of the KVM leg.
pub const KVM_ROW: &str = "open(/dev/kvm, O_RDWR)";

/// The answer of the open of `/dev/kvm`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Open {
    Opened,
    /// The name of the errno of the open (`EACCES`, `ENOENT`).
    Refused(String),
}

impl Open {
    fn word(&self) -> &str {
        match self {
            Open::Opened => "ok",
            Open::Refused(e) => e,
        }
    }
}

/// The open of a row of the cache. A denial with a reason came after the
/// open (`KVM_CREATE_VM failed`), so the device opened. `None` where the
/// row did not run.
pub fn of_row(o: &Outcome) -> Option<Open> {
    match o.verdict {
        Verdict::Ok => Some(Open::Opened),
        Verdict::Denied if !o.reason.is_empty() => Some(Open::Opened),
        Verdict::Denied => o.errno_name().map(Open::Refused),
        Verdict::Skip => None,
    }
}

/// The open of `/dev/kvm` now (read and write, close on exec).
pub fn live() -> Open {
    match std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/kvm")
    {
        Ok(_) => Open::Opened,
        Err(e) => Open::Refused(match e.raw_os_error() {
            Some(n) => Errno(n).name(),
            None => e.to_string(),
        }),
    }
}

/// Why the cache does not hold for the KVM leg, or `None` where it holds
/// or the cache has no answer of the leg.
pub fn moved(cached: Option<&Open>, now: &Open) -> Option<String> {
    let cached = cached?;
    (cached != now).then(|| {
        format!(
            "the KVM leg changed: {KVM_ROW} now gives {} and the cached answer gives {}",
            now.word(),
            cached.word()
        )
    })
}

/// [`moved`] for the cached document `text` and the open of now.
pub(super) fn kvm_moved(text: &str) -> Option<String> {
    let v: serde_json::Value = serde_json::from_str(text).ok()?;
    let (f, _) = pod_hostprobe::report::read(&v.get("hostprobe")?.to_string()).ok()?;
    let cached = f.get(KVM_ROW).and_then(of_row);
    moved(cached.as_ref(), &live())
}

/// Write the findings of a probe of now to the cache of the store. Where
/// the store does not open, nothing is written and nothing is said: the
/// probe does not need a store. Where the write fails, one line says so.
pub fn refresh(verb: &str, findings: &podvm_probe::Findings) {
    let Ok(store) = crate::open_store() else {
        return;
    };
    let path = store.root().join(super::cache_file());
    let document = podvm_probe::report::document(findings, &Selection::choose(findings));
    if let Err(e) = super::write(&path, &document) {
        eprintln!("podvm {verb}: note: the answer was not cached: {e}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One table for the KVM leg of the cache: the row of the cache and
    /// the open of now give a hit or one reason.
    #[test]
    fn the_kvm_leg_of_the_cache_holds_only_where_the_open_gives_the_same_answer() {
        let e = |n: &str| Open::Refused(n.to_string());
        let denied = |n: i32, why: &str| Outcome {
            verdict: Verdict::Denied,
            errno: Some(Errno(n)),
            reason: why.to_string(),
        };
        // (the row of the cache, the open of now, the cache holds)
        let rows: Vec<(Outcome, Open, bool)> = vec![
            (denied(13, ""), e("EACCES"), true),
            (denied(13, ""), Open::Opened, false), // QA-B45-02: a new group
            (denied(2, ""), Open::Opened, false),  // the module loaded
            (denied(2, ""), e("EACCES"), false),
            (Outcome::ok(), Open::Opened, true),
            (Outcome::ok(), e("EACCES"), false), // the group went
            (denied(25, "KVM_CREATE_VM failed"), Open::Opened, true),
            (Outcome::skip(None, "not measured"), Open::Opened, true),
        ];
        for (row, now, holds) in rows {
            let why = moved(of_row(&row).as_ref(), &now);
            assert_eq!(why.is_none(), holds, "{row:?} {now:?}: {why:?}");
            if let Some(why) = why {
                assert!(why.starts_with("the KVM leg changed"), "{why}");
            }
        }
    }
}
