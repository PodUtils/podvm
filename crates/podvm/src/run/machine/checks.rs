//! The refusals of the machine, pvm and incus tiers before the pull,
//! TODO/machine.md T-1808, T-1889, T-2112, TODO/gate.md T-1854.

use super::super::*;

/// TODO/machine.md T-1889: the refusal of an image of an architecture
/// with no guest, or None.
pub(crate) fn foreign_guest(platform: &Platform) -> Option<String> {
    crate::machine::guest::arch::refusal(&platform.arch)
}

/// True where `prog` lies under the guest path of a `-v` of the run: the
/// program comes from the host, so the tree of the image need not hold it
/// (TODO/machine.md T-1823, T-2123). Path components count, not bytes.
pub(crate) fn in_a_volume(prog: &str, o: &Opts) -> bool {
    (o.volumes.iter()).any(|v| std::path::Path::new(prog).starts_with(&v.guest))
}

/// The flags of `o` that the guest of the machine tier does not honour
/// (TODO/machine.md T-1808), in the order of the help.
pub(crate) fn unhonoured_flags(o: &Opts) -> Vec<&'static str> {
    let h = &o.hardening;
    [
        (o.confine.is_some(), "--podvm-confine"),
        (o.init, "--init"),
        (o.net_host, "--network host"), // T-2087: the guest has its own network
        // TODO/enter.md T-2294, T-2295: the init of the image takes it.
        (o.user.is_some() && !o.init_image, "--user"),
        (o.hostname.is_some(), "--hostname"),
        (!o.ask.add_hosts.is_empty(), "--add-host"),
        (o.read_only, "--read-only"),
        (!o.tmpfs.is_empty(), "--tmpfs"),
        (!h.ulimits.is_empty(), "--ulimit"),
        (h.no_new_privs, "--security-opt no-new-privileges"),
        // PodUtils/podvm#751 ask 3: the guest runs its command as root with
        // each capability of the guest.
        (h.caps_asked(), "--cap-add, --cap-drop or --privileged"),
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

/// TODO/machine.md T-2112: why `--podvm-tier=pvm` refuses the run before
/// the pull and the boot, or `None`. The guest boots a PVM host kernel
/// under TCG with its root in the initramfs, so nothing of the pinned
/// kernel or of a host KVM serves it.
pub(crate) fn pvm(o: &Opts, platform: &Platform) -> Option<String> {
    let accel = std::env::var("PODVM_MACHINE_ACCEL").ok();
    let root = std::env::var(crate::machine::guest::disk::ROOT_VAR).ok();
    let size = o
        .limits
        .iter()
        .any(|l| l.1 == super::super::parse::limits::ROOT_SIZE);
    pvm_of(
        o.engine,
        &platform.arch,
        size,
        accel.as_deref(),
        root.as_deref(),
    )
}

/// [`pvm`] of its facts, for the table of the tests.
pub(crate) fn pvm_of(
    engine: bool,
    arch: &str,
    size: bool,
    accel: Option<&str>,
    root: Option<&str>,
) -> Option<String> {
    if let Err(e) = crate::machine::guest::pvm_host::accel(accel) {
        return Some(e);
    }
    if arch != "amd64" {
        return Some(format!(
            "the PVM host kernel is x86_64, and --platform asks for linux/{arch}"
        ));
    }
    let why = if engine {
        "--podvm-engine loads modules of the pinned kernel"
    } else if size {
        "--storage-opt size= needs the disk modules of the pinned kernel"
    } else if root == Some("disk") {
        "PODVM_MACHINE_ROOT=disk needs the disk modules of the pinned kernel"
    } else {
        return None;
    };
    Some(format!("{why}, and the pvm tier boots a PVM host kernel"))
}
