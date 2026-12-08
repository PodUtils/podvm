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
/// The plan keeps its ids: where the namespace maps them, pod-enter changes
/// the payload to them before the exec, with no nested namespace (podcrates
/// `v0.90.0`), so a write of root's file fails as in docker; else it nests
/// a namespace of one id, as before.
///
/// ⛔ PodUtils/podvm#754 (T-2220): an overlay volume or a read-only root
/// with ids that are not 0 stays off the range (a `:ro` volume takes the
/// range, and [`ids_after_range`] keeps its lock). With no nested namespace
/// the kernel does not lock the mounts (`MNT_LOCK_READONLY`), and a
/// setuid-root file of the image gives uid 0 of the namespace that owns
/// them: `mount -o remount,rw` would then write the files of the caller.
/// Its launcher keeps the user namespace of one id
/// (`podvm_enter::overlay`, T-2101, T-2108), whose nested map locks the
/// mounts. A payload of uid 0 takes the range: pod-enter nests the lock for
/// it.
pub fn range_route(ask: RangeAsk) -> bool {
    let unlocked = (ask.overlay || ask.read_only) && ask.user;
    ask.namespace_rung && !ask.loader && !ask.init && !unlocked
}

/// PodUtils/podvm#754: the ids of the plan after the entry with the range
/// that holds the ids up to `top`, for a run with a `:ro` volume where the
/// interposer drops to the ids (`locked`: `PODVM_IDENTITY` is set and a
/// bind is read-only). There the plan names none: the payload starts as
/// uid 0, pod-enter nests a namespace that locks the mounts, and the
/// interposer drops in it. With ids, pod-enter would change to them with no
/// nested namespace, and a setuid-root file of the image could remount the
/// volume read-write. Each other case keeps the ids.
pub fn ids_after_range(
    ids: Option<(u32, u32)>,
    top: Option<u64>,
    locked: bool,
) -> Option<(u32, u32)> {
    match (ids, top) {
        (Some((u, g)), Some(top)) if locked && u64::from(u.max(g)) <= top => None,
        _ => ids,
    }
}

/// True where the interposer loads into the payload: `LD_PRELOAD` of `env`
/// names it (`table::PRELOAD_GUEST_PATH`). The one parse of the variable for
/// the run and the launcher.
pub fn preloads<S: AsRef<std::ffi::OsStr>>(env: &[S]) -> bool {
    podvm_enter::envvar::last(env, "LD_PRELOAD").is_some_and(|v| {
        v.split([' ', ':'])
            .any(|p| p == crate::table::PRELOAD_GUEST_PATH)
    })
}

/// True where the interposer drops to the ids at load: it loads
/// ([`preloads`]) and `PODVM_IDENTITY` names the ids.
pub(super) fn interposer_drops<S: AsRef<std::ffi::OsStr>>(env: &[S]) -> bool {
    podvm_enter::envvar::first(env, "PODVM_IDENTITY").is_some() && preloads(env)
}

/// ⛔ PodUtils/podvm#754, COORD-319 (#794): the line of a run that podvm
/// refuses, or `None`. A payload of the ids `ids` (not 0) that the range up
/// to `top` holds, with a read-only surface (`locked`: `--read-only`, a
/// `:ro` volume, tmpfs or device, an overlay volume), that loads no
/// interposer (`preloaded` false): pod-enter of podcrates `v0.90.0` would
/// change it to the ids with no nested namespace, so the kernel would not
/// lock the mounts, and a setuid-root file of the image could make them
/// writable. Until pod-enter nests the lock, podvm refuses the run (exit
/// 125), as it did before the range (T-1757). The foreground run and the
/// launcher of `run -d`, `create` and `start` take this one rule.
pub fn refusal(
    ids: Option<(u32, u32)>,
    top: Option<u64>,
    locked: bool,
    preloaded: bool,
) -> Option<String> {
    let (u, g) = ids.filter(|ids| *ids != (0, 0))?;
    let held = top.is_some_and(|t| t > 0 && u64::from(u.max(g)) <= t);
    (held && locked && !preloaded).then(|| {
        format!(
            "the ids {u}:{g} with a read-only mount (--read-only, a :ro volume, tmpfs or device, \
             or an overlay volume) need the interposer to keep the mounts locked, and this \
             payload loads none; podvm refuses rather than run it as another user without the \
             lock (PodUtils/podvm#794)"
        )
    })
}

/// The launcher's entry with the range for the run of `ask` and the tree
/// `rootfs` ([`RANGE_ENTRY`]), then the ids of `plan`. The plan keeps its
/// ids: pod-enter changes to the ids that the range holds, except under a
/// `:ro` volume (`ro_binds`) where the interposer drops
/// ([`ids_after_range`]); a payload with no interposer under a read-only
/// surface is refused ([`refusal`]). True where the range was entered.
pub(super) fn enter<S: AsRef<std::ffi::OsStr>>(
    ask: RangeAsk,
    rootfs: &str,
    plan: &mut podvm_enter::Plan,
    env: &[S],
    ro_binds: bool,
) -> Result<bool, String> {
    let top = range_route(ask)
        .then(|| RANGE_ENTRY.get())
        .flatten()
        .and_then(|entry| entry(std::path::Path::new(rootfs)));
    let read_only = ask.read_only || ask.overlay || ro_binds;
    if let Some(why) = refusal(plan.userns_ids, top, read_only, preloads(env)) {
        return Err(format!("starting the payload: {why}"));
    }
    let drops = ro_binds && interposer_drops(env);
    plan.userns_ids = ids_after_range(plan.userns_ids, top, drops);
    Ok(top.is_some())
}
