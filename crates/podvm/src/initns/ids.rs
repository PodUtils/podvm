//! The ids of the payload of the init of an image (TODO/enter.md T-2002).
//!
//! PodUtils/podvm#754 (T-2220): a run records the ids of `--user` or of the
//! image's `USER` as `PODVM_USERNS_IDS`, and `-u` also as
//! `PODVM_IDENTITY`. The supervisor of the init changes the command to them
//! (`--ids`); no other entry does it there.

/// The ids of the command of the init: `PODVM_IDENTITY` (`identity`) first,
/// else `PODVM_USERNS_IDS` (`userns`). A value of `0:0` and a value that
/// does not parse count as none; with none, the command stays uid 0.
pub(crate) fn of(identity: Option<&str>, userns: Option<&str>) -> Option<(u32, u32)> {
    let ids = |v: Option<&str>| {
        v.and_then(podvm_supervise::table::ids_value)
            .filter(|ids| *ids != (0, 0))
    };
    ids(identity).or_else(|| ids(userns))
}

/// [`of`] for the variables of `env` (`NAME=VALUE`).
pub(crate) fn of_env<S: AsRef<std::ffi::OsStr>>(env: &[S]) -> Option<(u32, u32)> {
    of(
        podvm_enter::envvar::last(env, crate::interpose::IDENTITY_VAR),
        podvm_enter::envvar::last(env, podvm_supervise::table::USERNS_IDS_VAR),
    )
}

/// PodUtils/podvm#754: one rule for each row: the init takes the ids of
/// `-u`, else the ids of the image's `USER` that the run recorded (the
/// row that 1d45c203 lost: no `PODVM_IDENTITY`, so the command ran as uid
/// 0); `0:0` and a bad value keep uid 0.
#[cfg(test)]
#[test]
fn the_init_takes_the_ids_of_u_else_of_the_images_user() {
    let rows = [
        (Some("1234:1234"), Some("1001:1001"), Some((1234, 1234))),
        (None, Some("1001:1002"), Some((1001, 1002))),
        (Some("bogus"), Some("1001:1001"), Some((1001, 1001))),
        (None, None, None),
        (Some("0:0"), None, None),
        (Some("0:0"), Some("1001:1001"), Some((1001, 1001))),
        (None, Some("0:0"), None),
        (None, Some("1001"), None),
    ];
    for (identity, userns, want) in rows {
        assert_eq!(of(identity, userns), want, "{identity:?} {userns:?}");
    }
    let env = ["PATH=/bin", "PODVM_USERNS_IDS=1001:1001"];
    assert_eq!(of_env(&env), Some((1001, 1001)));
}
