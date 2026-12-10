//! TODO/enter.md T-2113 (PodUtils/podvm#714, requirement 3): the
//! `isolation_grade` of a run, in the words of
//! [`pod_hostprobe::ladder::Grade`].
//!
//! The grade says what holds against a hostile payload, the network
//! included (the comment of the owner on #714: "`isolation_grade` should
//! only say `hardware_vm` for the machine tier when the network isolation
//! is on"). So:
//!
//! * a guest of the machine tier has the grade of its accelerator
//!   ([`crate::kvm::grade`]) where its NIC reaches no service of the host:
//!   no NIC (`--podvm-net none`) or the brokered NIC (`restrict=on`, one
//!   forward to the broker, whose deny list refuses the loopback and the
//!   private ranges). The default NIC reaches the addresses of the host
//!   (TODO/machine.md T-2283), so that guest is `cooperative_only`;
//! * the namespace rung has no network and no IPC namespace yet (the COORD
//!   of T-2113 asks pod-enter for them), so it is `cooperative_only`, as
//!   chroot, userland and the tiers of a cooperative payload are;
//! * runsc runs with `--network=host` (`podvm::runsc::args`), so its
//!   payload reaches the loopback of the host: `cooperative_only`;
//! * incus is the grade of its rung of the ladder (`isolated_container`).

pub use pod_hostprobe::ladder::Grade;
use pod_hostprobe::ladder::{self, Rung};

/// The NIC of a guest of the machine tier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Nic {
    /// `--podvm-net none`: the guest has no NIC.
    None,
    /// `--network broker`: `restrict=on` and one forward to the broker.
    Broker,
    /// The default user-mode NIC.
    Default,
}

impl Nic {
    /// The NIC of the flags of a run.
    pub fn of(none: bool, broker: bool) -> Nic {
        match (none, broker) {
            (true, _) => Nic::None,
            (false, true) => Nic::Broker,
            (false, false) => Nic::Default,
        }
    }

    /// The word of the NIC in the record of a machine: `none`, `broker`, or
    /// empty for the default.
    pub fn word(self) -> &'static str {
        match self {
            Nic::None => "none",
            Nic::Broker => "broker",
            Nic::Default => "",
        }
    }

    /// The NIC of a word of a record; a word that is not known is the
    /// default NIC, the weakest.
    pub fn of_word(w: &str) -> Nic {
        match w {
            "none" => Nic::None,
            "broker" => Nic::Broker,
            _ => Nic::Default,
        }
    }
}

/// The grade of a guest: `accel` is the grade of its accelerator (the word
/// of [`crate::kvm::grade`]). `None` where the word names no grade.
pub fn of_guest(accel: &str, nic: Nic) -> Option<Grade> {
    let g = Grade::of_word(accel)?;
    Some(match nic {
        Nic::None | Nic::Broker => g,
        Nic::Default => Grade::CooperativeOnly,
    })
}

/// The grade of a run of a host rung or of a tier that is not a guest of
/// the machine tier, from the word of the rung in its record or report.
/// `None` for the machine tier (its grade needs the accelerator and the
/// NIC: [`of_guest`]) and for a word that is not known.
pub fn of_rung(rung: &str) -> Option<Grade> {
    match rung {
        "namespace" | "chroot" | "userland" | "supervise" | "interpose" | "syscall" | "emulate"
        | "runsc" => Some(Grade::CooperativeOnly),
        "incus" => Some(ladder::grade_of(Rung::Incus)),
        _ => None,
    }
}

/// The grade of the rung that a run with no tier flag enters, from the
/// selection of the probe. `None` where no rung is supported.
pub fn of_selected(rung: pod_hostprobe::select::Rung) -> Option<Grade> {
    of_rung(rung.word())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One table: the entry of a run and its grade. A guest is graded by
    /// its accelerator only where its NIC reaches no service of the host;
    /// no host rung is stronger than `cooperative_only` until the namespace
    /// rung opens a network and an IPC namespace.
    #[test]
    fn the_grade_of_a_run_follows_its_rung_and_its_network() {
        type Row<'a> = (&'a str, Option<(&'a str, Nic)>, Option<&'a str>);
        let rows: &[Row] = &[
            (
                "machine",
                Some(("hardware_vm", Nic::None)),
                Some("hardware_vm"),
            ),
            (
                "machine",
                Some(("hardware_vm", Nic::Broker)),
                Some("hardware_vm"),
            ),
            (
                "machine",
                Some(("hardware_vm", Nic::Default)),
                Some("cooperative_only"),
            ),
            (
                "machine",
                Some(("emulated_vm", Nic::None)),
                Some("emulated_vm"),
            ),
            (
                "machine",
                Some(("emulated_vm", Nic::Default)),
                Some("cooperative_only"),
            ),
            ("pvm", Some(("pvm_vm", Nic::None)), Some("pvm_vm")),
            (
                "machine",
                Some(("unknown_vm", Nic::Broker)),
                Some("unknown_vm"),
            ),
            ("machine", Some(("", Nic::None)), None),
            ("machine", None, None),
            ("namespace", None, Some("cooperative_only")),
            ("chroot", None, Some("cooperative_only")),
            ("userland", None, Some("cooperative_only")),
            ("supervise", None, Some("cooperative_only")),
            ("interpose", None, Some("cooperative_only")),
            ("syscall", None, Some("cooperative_only")),
            ("emulate", None, Some("cooperative_only")),
            ("runsc", None, Some("cooperative_only")),
            ("incus", None, Some("isolated_container")),
            ("unsupported", None, None),
            ("", None, None),
        ];
        for (rung, guest, want) in rows {
            let got = match guest {
                Some((accel, nic)) => of_guest(accel, *nic),
                None => of_rung(rung),
            };
            assert_eq!(got.map(Grade::word), *want, "{rung} {guest:?}");
        }
        for nic in [Nic::None, Nic::Broker, Nic::Default] {
            assert_eq!(Nic::of_word(nic.word()), nic);
        }
        assert_eq!(Nic::of(true, true), Nic::None);
        assert_eq!(Nic::of(false, true), Nic::Broker);
        assert_eq!(Nic::of_word("bogus"), Nic::Default);
        for r in [
            pod_hostprobe::select::Rung::Namespace,
            pod_hostprobe::select::Rung::Chroot,
            pod_hostprobe::select::Rung::Userland,
        ] {
            assert_eq!(of_selected(r), Some(Grade::CooperativeOnly), "{r:?}");
        }
        assert_eq!(of_selected(pod_hostprobe::select::Rung::Unsupported), None);
    }
}
