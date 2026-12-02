//! The refusals of the machine and incus tiers before the pull,
//! TODO/machine.md T-1808, T-1889, TODO/gate.md T-1854.

use super::super::*;

/// TODO/machine.md T-1889: the refusal of an image of an architecture
/// with no guest, or None.
pub(crate) fn foreign_guest(platform: &Platform) -> Option<String> {
    crate::machine::guest::arch::refusal(&platform.arch)
}

/// The flags of `o` that the guest of the machine tier does not honour
/// (TODO/machine.md T-1808), in the order of the help.
pub(crate) fn unhonoured_flags(o: &Opts) -> Vec<&'static str> {
    let h = &o.hardening;
    [
        (o.confine.is_some(), "--podvm-confine"),
        (o.init, "--init"),
        (o.net_host, "--network host"), // T-2087: the guest has its own network
        (o.user.is_some(), "--user"),
        (o.hostname.is_some(), "--hostname"),
        (!o.ask.add_hosts.is_empty(), "--add-host"),
        (o.read_only, "--read-only"),
        (!o.tmpfs.is_empty(), "--tmpfs"),
        (!h.ulimits.is_empty(), "--ulimit"),
        (
            h.no_new_privs,
            "--security-opt no-new-privileges or --cap-drop ALL",
        ),
        (!h.labels.is_empty(), "--label"),
        (o.volume_base.is_some(), "--podvm-volume-base"),
    ]
    .into_iter()
    .filter_map(|(given, flag)| given.then_some(flag))
    .collect()
}

/// The flags of `o` that an incus instance does not honour (TODO/gate.md
/// T-1854): those of the machine tier, and the timeout, the terminal, the
/// devices and the ports, which its job does not carry.
pub(crate) fn incus_unhonoured(o: &Opts) -> Vec<&'static str> {
    let mut u = unhonoured_flags(o);
    for (given, flag) in [
        (o.timeout.is_some(), "--timeout"),
        (o.tty, "-t"),
        (!o.devices.is_empty(), "--device"),
        (!o.ports.is_empty(), "--ports"),
    ] {
        if given {
            u.push(flag);
        }
    }
    u
}
