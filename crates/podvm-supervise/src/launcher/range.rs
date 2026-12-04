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
/// drive, the init of the image, an overlay volume and a read-only root.
#[derive(Clone, Copy, Debug)]
pub struct RangeAsk {
    pub namespace_rung: bool,
    pub loader: bool,
    pub init: bool,
    pub overlay: bool,
    pub read_only: bool,
}

/// TODO/probe.md T-1911: does the launch of `ask` enter the user namespace
/// with the range? Only a payload of pod-enter on the namespace rung. The
/// loader family runs on the host with no root; the init of the image opens
/// its own namespace with the range (T-2002); an overlay volume and a
/// read-only root take a user namespace of one id in the launcher
/// (`podvm_enter::overlay`, T-2101, T-2108), which would nest under the range
/// and lose it.
pub fn range_route(ask: RangeAsk) -> bool {
    ask.namespace_rung && !ask.loader && !ask.init && !ask.overlay && !ask.read_only
}

/// TODO/probe.md T-1911: the ids of the plan after the entry with the range
/// that holds the ids up to `top`. Where the maps hold the ids and the
/// interposer drops to them (`identity`: `PODVM_IDENTITY` is set), the plan
/// names none: the payload starts as uid 0 of the namespace and drops for
/// real, so a write of root's file fails as in docker. A nested namespace
/// of the ids would map them to the caller, who owns each file of the tree.
/// Each other case keeps the ids.
pub fn ids_after_range(
    ids: Option<(u32, u32)>,
    top: Option<u64>,
    identity: bool,
) -> Option<(u32, u32)> {
    match (ids, top) {
        (Some((u, g)), Some(top)) if identity && u64::from(u.max(g)) <= top => None,
        _ => ids,
    }
}
