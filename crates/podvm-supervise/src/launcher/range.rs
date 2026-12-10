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
/// True where the range was entered.
pub(super) fn enter(ask: RangeAsk, rootfs: &str) -> bool {
    range_route(ask)
        .then(|| RANGE_ENTRY.get())
        .flatten()
        .and_then(|entry| entry(std::path::Path::new(rootfs)))
        .is_some()
}
