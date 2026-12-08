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
/// drive and the init of the image.
#[derive(Clone, Copy, Debug)]
pub struct RangeAsk {
    pub namespace_rung: bool,
    pub loader: bool,
    pub init: bool,
}

/// TODO/probe.md T-1911: does the launch of `ask` enter the user namespace
/// with the range? Only a payload of pod-enter on the namespace rung. The
/// loader family runs on the host with no root; the init of the image opens
/// its own namespace with the range (T-2002). PodUtils/podvm#754 (T-2220):
/// an overlay volume and a read-only root take the range too: their mount
/// namespace then opens in it (`podvm_enter::overlay::prepare`), with no
/// user namespace of one id.
///
/// The plan keeps its ids: where the namespace maps them, pod-enter changes
/// the payload to them before the exec, with no nested namespace (podcrates
/// `v0.90.0`), so a write of root's file fails as in docker; else it nests
/// a namespace of one id, as before.
pub fn range_route(ask: RangeAsk) -> bool {
    ask.namespace_rung && !ask.loader && !ask.init
}
