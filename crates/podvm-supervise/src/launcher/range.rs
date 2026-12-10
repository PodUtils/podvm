//! TODO/probe.md T-1911: the launcher of `run -d`, `create` and `start`
//! in a user namespace with the subordinate id range of the caller.

/// TODO/probe.md T-1911: the entry of the launcher into a user namespace
/// with the subordinate id range of the caller (`/etc/subuid`,
/// `/etc/subgid`), before pod-enter. The binary sets it at its start. It
/// gets the tree of the container, enters where the host has the range and
/// the caller did not turn it off, gives the owners of the image to the
/// tree, and returns the highest id that the maps hold; `None` where the
/// launcher holds no range (it can then be in a user namespace of one id,
/// which pod-enter takes as before).
///
/// ⛔ With one thread only (`unshare(CLONE_NEWUSER)`): the launcher has one.
pub static RANGE_ENTRY: std::sync::OnceLock<RangeEntry> = std::sync::OnceLock::new();

/// The type of [`RANGE_ENTRY`].
pub type RangeEntry = fn(&std::path::Path) -> Option<u64>;

/// What a launch needs of the range, from the record: the rung, a loader
/// drive, the init of the image, an overlay volume, a read-only root, and
/// ids of the payload that are not 0.
#[derive(Clone, Copy, Debug)]
pub struct RangeAsk {
    pub namespace_rung: bool,
    pub loader: bool,
    pub init: bool,
    pub overlay: bool,
    pub read_only: bool,
    pub user: bool,
}

/// TODO/probe.md T-1911: does the launch of `ask` enter the user namespace
/// with the range? Only a payload of pod-enter on the namespace rung. The
/// loader family runs on the host with no root; the init of the image opens
/// its own namespace with the range (T-2002).
///
/// The plan keeps its ids. TODO/probe.md T-2279 (PodUtils/podvm#794,
/// podcrates `v0.92.0`): where the namespace maps them, pod-enter makes a
/// nested user namespace with the identity of the range lines, with no
/// uid 0 for a payload of another uid, and a mount namespace in it, and
/// then changes the payload to the ids. So the kernel locks each mount of
/// the run (`MNT_LOCK_READONLY`), and a setuid-root file of the image gives
/// no euid 0. An overlay volume, a read-only root, a `:ro` volume and a
/// static payload take the range as each other run: their fields do not
/// change the route.
pub fn range_route(ask: RangeAsk) -> bool {
    ask.namespace_rung && !ask.loader && !ask.init
}

/// The launcher's entry with the range for the run of `ask` and the tree
/// `rootfs` ([`RANGE_ENTRY`]). The plan keeps its ids: pod-enter changes to
/// the ids that the range holds under its nested lock ([`range_route`]).
/// The highest id that the maps hold where the range was entered, else
/// `None`.
pub(super) fn enter(ask: RangeAsk, rootfs: &str) -> Option<u64> {
    range_route(ask)
        .then(|| RANGE_ENTRY.get())
        .flatten()
        .and_then(|entry| entry(std::path::Path::new(rootfs)))
}

/// TODO/cli.md T-2316: the mark of a record of `run -d` or `create` whose
/// payload (the value: its program) loads no interposer under `--user`.
/// Only pod-enter in the user namespace with the range changes it to the
/// ids, so a start where the range does not hold them refuses
/// ([`check_user`]). The payload does not see the mark.
pub const USER_RANGE_VAR: &str = "PODVM_USER_RANGE";

/// The mark of [`USER_RANGE_VAR`] out of `env`: the program and the ids of
/// the record (`0:0` where it records none), or `None`.
pub(super) fn take_user_mark<S: AsRef<std::ffi::OsStr>>(
    env: &mut Vec<S>,
) -> Option<(String, (u32, u32))> {
    let program = podvm_enter::envvar::last(env, USER_RANGE_VAR)?.to_string();
    podvm_enter::envvar::remove(env, USER_RANGE_VAR);
    let ids = crate::table::userns_ids_of(env).unwrap_or((0, 0));
    Some((program, ids))
}

/// TODO/cli.md T-2316: the start of a marked record refuses (125) where the
/// range of the launcher (`top`, [`enter`]) does not hold the ids, with the
/// rule of TODO/cli.md T-1757: no step of the run changes the payload to
/// them. The one line, or `Ok`.
pub(super) fn check_user(
    mark: Option<(String, (u32, u32))>,
    top: Option<u64>,
) -> Result<(), String> {
    let Some((program, (uid, gid))) = mark else {
        return Ok(());
    };
    let why = match top {
        Some(t) if t > 0 && u64::from(uid.max(gid)) <= t => return Ok(()),
        Some(t) => format!("the subordinate range of this start holds the ids 0-{t}"),
        None => "this start entered no user namespace with the subordinate range of the caller"
            .to_string(),
    };
    Err(format!(
        "--user {uid}:{gid} cannot reach {program}: no interposer loads for it, and {why}. \
         podvm refuses rather than run it as another user (TODO/cli.md T-1757, T-2316)"
    ))
}

/// TODO/cli.md T-2316: one rule for each row: a marked start goes on only
/// where the range of the launcher holds the ids; an unmarked one always.
#[cfg(test)]
#[test]
fn a_marked_start_needs_a_range_that_holds_the_ids() {
    let mark = |ids| Some(("/probe".to_string(), ids));
    // (mark, the highest id of the range, the words of the refusal)
    let rows = [
        (None, None, None),
        (None, Some(0), None),
        (mark((1234, 1234)), Some(65536), None),
        (mark((65536, 1)), Some(65536), None),
        (
            mark((0, 0)),
            Some(0),
            Some("--user 0:0 cannot reach /probe: no interposer"),
        ),
        (
            mark((1234, 1234)),
            None,
            Some("entered no user namespace with"),
        ),
        (mark((1234, 1234)), Some(0), Some("holds the ids 0-0")),
        (
            mark((1, 70000)),
            Some(65536),
            Some("--user 1:70000 cannot reach /probe"),
        ),
    ];
    for (m, top, words) in rows {
        let row = format!("{m:?} {top:?}");
        match (check_user(m, top), words) {
            (Ok(()), None) => {}
            (Err(e), Some(w)) => assert!(
                e.contains(w)
                    && e.ends_with("as another user (TODO/cli.md T-1757, T-2316)")
                    && e.lines().count() == 1,
                "{row}: {e}"
            ),
            (got, _) => panic!("{row}: {got:?}"),
        }
    }
    let mut env = vec!["A=1".to_string(), format!("{USER_RANGE_VAR}=/probe")];
    env.push(format!("{}=7:8", crate::table::USERNS_IDS_VAR));
    assert_eq!(take_user_mark(&mut env), Some(("/probe".into(), (7, 8))));
    assert!(!env.iter().any(|e| e.starts_with(USER_RANGE_VAR)));
    assert_eq!(take_user_mark(&mut env), None);
}
