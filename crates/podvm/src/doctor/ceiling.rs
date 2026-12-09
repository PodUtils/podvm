//! The disk free against the file-size ceiling (TODO/cli.md T-1337,
//! T-1690), a check of `podvm doctor`.

use super::{nearest_existing, Doctor};

/// The disk free against the file-size ceiling: a guest over the
/// ceiling dies with SIGXFSZ (TODO/machine.md T-1301 leg 3), so free
/// room below it is a setup failure with a fix, not a note.
///
/// Measured here rather than read from the legs: the fsize leg
/// reports the bound and the space leg reports the room, and neither
/// compares the two. No ceiling (infinity) is a note. An unreadable
/// limit or room is a note too: the legs already refuse those, and a
/// second failure for one cause is noise.
pub(super) fn examine_ceiling(root: Option<&std::path::Path>, report: &mut Doctor) {
    const NAME: &str = "disk free against the file-size ceiling";
    // T-2273: the root is named, not opened; a root that is not there has
    // the room of its nearest directory.
    let at = root.map_or_else(
        || ".".to_string(),
        |r| nearest_existing(r).display().to_string(),
    );
    // ⛔ T-1690 (issue 214): the kernel raises SIGXFSZ at the SOFT limit,
    // and every other reader (tier.rs, machine/ssh/qemu.rs, windows/plan.rs,
    // nongoals.rs, pod_hostprobe::space) judges the soft one. The hard limit
    // is only printed when it differs.
    let (soft, hard) = match podvm_probe::sys::prlimit(podvm_probe::sys::RLIMIT_FSIZE) {
        Ok(limits) => limits,
        Err(e) => {
            report.note(
                NAME,
                format!(
                    "RLIMIT_FSIZE could not be read ({}); the legs say whether it matters",
                    e.name()
                ),
            );
            return;
        }
    };
    if soft == u64::MAX {
        report.note(
            NAME,
            "no file-size ceiling (the soft RLIMIT_FSIZE is infinity)".to_string(),
        );
        return;
    }
    let free = match podvm_image::space::read(&at) {
        Ok(have) => have.free.bytes,
        Err(e) => {
            report.note(NAME, format!("free space at {at} could not be read: {e}"));
            return;
        }
    };
    match judge_ceiling(soft, hard, free, &at) {
        Ok(detail) => report.ok(NAME, detail),
        Err(detail) => report.fail(
            NAME,
            detail,
            format!("free disk space at {at} or point PODVM_STORE at a roomier filesystem"),
        ),
    }
}

/// The free room at `at` against the soft file-size ceiling `soft`. `Ok`
/// when the room covers the ceiling, `Err` when it is below. Both name the
/// ceiling, and the hard limit as well when it differs (T-1690).
pub(super) fn judge_ceiling(soft: u64, hard: u64, free: u64, at: &str) -> Result<String, String> {
    let mib = podvm_image::space::mib;
    let ceiling = if hard == soft {
        format!("{} file-size ceiling", mib(soft))
    } else if hard == u64::MAX {
        format!(
            "{} file-size ceiling (soft; the hard limit is infinity)",
            mib(soft)
        )
    } else {
        format!(
            "{} file-size ceiling (soft; the hard limit is {})",
            mib(soft),
            mib(hard)
        )
    };
    if free < soft {
        Err(format!("free {} at {at} is below the {ceiling}", mib(free)))
    } else {
        Ok(format!("free {} at {at} covers the {ceiling}", mib(free)))
    }
}
