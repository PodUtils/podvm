//! TODO/cli.md T-2312 (the comment of the owner of 2026-12-07 on
//! PodUtils/podvm#783): the profile of a box, its kernel contract.
//!
//! The profile is a filter on the ladder of T-2307 before the selection
//! (`select::choose`). `kernel_policy` `shared` (the default) admits each
//! rung; `own` admits only a rung with a kernel of its own. With
//! `allow_emulation` false (the default) no rung whose guest kernel runs
//! with no hardware virtualization is admitted: TCG, PVM under TCG and
//! User Mode Linux.
//!
//! ⛔ The profile, the trust and the transport are independent. podvm
//! never takes a rung outside the profile to find one that runs:
//! `--allow-degraded` weakens the trust only, never the kernel. Where no
//! admitted rung is available to a box under `own`, the box is refused
//! with [`EXIT_OUTSIDE_PROFILE`] and one line for each admitted rung.

use pod_hostprobe::ladder::{Grade, Rung};
pub use podvm_probe::exit::EXIT_OUTSIDE_PROFILE;

/// `kernel_policy`: may the box share the kernel of the host?
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kernel {
    /// Each rung, the kernel of the host included (the behaviour of
    /// T-2305 and T-2307).
    #[default]
    Shared,
    /// Only a rung with a kernel of its own: a guest of the machine tier
    /// or User Mode Linux.
    Own,
}

impl Kernel {
    pub const ALL: [Kernel; 2] = [Kernel::Shared, Kernel::Own];

    pub fn word(self) -> &'static str {
        match self {
            Kernel::Shared => "shared",
            Kernel::Own => "own",
        }
    }

    pub fn of_word(w: &str) -> Option<Kernel> {
        Kernel::ALL.into_iter().find(|k| k.word() == w)
    }
}

/// The profile of a box: its kernel contract.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Profile {
    pub kernel: Kernel,
    /// `--allow-emulation`: admit a guest kernel with no hardware
    /// virtualization (TCG, PVM under TCG, UML).
    pub allow_emulation: bool,
}

/// True where `rung` runs a kernel of its own, not the kernel of the host.
pub fn own_kernel(rung: Rung) -> bool {
    matches!(
        rung,
        Rung::MachineKvm | Rung::MachinePvm | Rung::Tcg | Rung::Uml
    )
}

/// True where the kernel of `rung` runs with no hardware virtualization.
pub fn emulated(rung: Rung) -> bool {
    matches!(rung, Rung::MachinePvm | Rung::Tcg | Rung::Uml)
}

impl Profile {
    /// Each profile, the default first: the rows of `podvm doctor`.
    pub const ALL: [Profile; 4] = [
        Profile {
            kernel: Kernel::Shared,
            allow_emulation: false,
        },
        Profile {
            kernel: Kernel::Shared,
            allow_emulation: true,
        },
        Profile {
            kernel: Kernel::Own,
            allow_emulation: false,
        },
        Profile {
            kernel: Kernel::Own,
            allow_emulation: true,
        },
    ];

    /// The words of the profile in a line: `kernel own, no emulation`.
    pub fn words(self) -> String {
        format!(
            "kernel {}, {}",
            self.kernel.word(),
            if self.allow_emulation {
                "emulation"
            } else {
                "no emulation"
            }
        )
    }

    /// `Ok` where the profile admits `rung`; `Err`: why not.
    pub fn admits(self, rung: Rung) -> Result<(), &'static str> {
        if self.kernel == Kernel::Own && !own_kernel(rung) {
            return Err(
                "it shares the kernel of the host, and the profile asks for a kernel \
                 of its own (--kernel own)",
            );
        }
        if !self.allow_emulation && emulated(rung) {
            return Err(
                "an emulated guest is an opt-in of the profile (--allow-emulation, or \
                 allow_emulation of .podvm.toml)",
            );
        }
        Ok(())
    }

    /// The head line of the refusal where no admitted rung is available
    /// to a box; the caller adds one line for each admitted rung.
    pub fn refusal_head(self) -> String {
        let more = if self.allow_emulation {
            ""
        } else {
            " --allow-emulation also admits tcg, machine/pvm and uml."
        };
        format!(
            "the profile ({}) admits only a rung with a kernel of its own, and no such rung \
             is available to a box on this host; no box is made (exit {EXIT_OUTSIDE_PROFILE}). \
             podvm takes no rung that shares the kernel of the host in its place.{more} The \
             admitted rungs:",
            self.words()
        )
    }
}

/// The rung of the ladder of a kept box: the word of its record, and for
/// a guest of the machine tier the grade of its accelerator. `None` where
/// the record does not show it.
pub fn of_kept(rung: &str, grade: Option<&str>) -> Option<Rung> {
    if rung != "machine" {
        return super::rung::of_record(rung).map(|(r, _)| r);
    }
    // A guest under KVM has the grade of the module of /dev/kvm
    // (hardware, unknown or kvm_pvm); a guest under TCG, the PVM route of
    // the machine tier included, has emulated_vm.
    match grade.and_then(Grade::of_word)? {
        Grade::HardwareVm | Grade::UnknownVm | Grade::PvmVm => Some(Rung::MachineKvm),
        Grade::EmulatedVm => Some(Rung::Tcg),
        Grade::IsolatedContainer | Grade::CooperativeOnly => None,
    }
}

/// The check of a kept box `name` on the rung `rung` (the word of its
/// record) with the grade `grade` against the profile of the call. A
/// kept box is never made again on another rung: where the profile does
/// not admit it, the box is refused with one line (exit
/// [`EXIT_OUTSIDE_PROFILE`]).
pub fn check_kept(name: &str, rung: &str, grade: Option<&str>, p: Profile) -> Result<(), String> {
    let why = match of_kept(rung, grade) {
        Some(r) => match p.admits(r) {
            Ok(()) => return Ok(()),
            Err(why) => why.to_string(),
        },
        // A rung that no ladder rung names shares the kernel of the host
        // (supervise and the other rungs of run): only `own` refuses it.
        None if rung != "machine" && p.kernel == Kernel::Shared => return Ok(()),
        None if rung != "machine" => "it shares the kernel of the host".to_string(),
        // A guest whose record names no grade: podvm cannot show that it
        // is not emulated.
        None if p.allow_emulation => return Ok(()),
        None => "its record names no grade, so podvm cannot show that its guest is not \
                 emulated"
            .to_string(),
    };
    Err(format!(
        "the box {name} is on the rung {rung} (grade {}), and the profile of this call ({}) \
         does not admit it: {why}; no command runs (exit {EXIT_OUTSIDE_PROFILE}). Give the \
         profile of the box, or remove the box with podvm box rm {name}, so that the next \
         podvm box makes it on a rung that the profile admits",
        grade.filter(|g| !g.is_empty()).unwrap_or("-"),
        p.words()
    ))
}
