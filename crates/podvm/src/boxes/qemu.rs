//! TODO/cli.md T-2317: the QEMU of a guest in the ladder of a box.
//!
//! The legs of the probe run the QEMU on PATH, or the store copy where it
//! is a file (T-2100). The machine tier of `run` takes the store copy
//! first and fetches it where the store has none (T-1875, T-2284). So a
//! host where `/dev/kvm` opens, with no QEMU on PATH and no store copy,
//! can give a guest: the ladder of a box counts the pinned store QEMU
//! there ([`lift`]), and `podvm box` fetches it before the guest starts
//! ([`fetch_first`]). Where the fetch fails, the emulator leg names the
//! failure, and the selection runs again on the measured legs.
//!
//! ⛔ Only an absent emulator (a skip with `ENOENT`) is lifted. A QEMU
//! that the legs ran and that failed stays a failure, and `PODVM_QEMU`
//! (a program that podvm did not pin) is not counted.

use podvm_probe::machine::{ACCEL_LEG, EMU_LEG};
use podvm_probe::verdict::{Outcome, Verdict};

use super::select::Choice;
use crate::doctor::machine_state::Qemu;
use crate::qemu_choice::Source;

/// The accelerators of the pinned static QEMU of the store
/// (`podvm_windows::tools::ARCHIVES`): the build has KVM and TCG.
pub(crate) const PINNED_ACCELERATORS: &str = "accelerators: kvm tcg";

/// The two emulator legs of `rows` with the QEMU of a run `q`
/// ([`crate::doctor::machine_state::qemu`]) in place of an absent one:
/// the store copy or a fetch to come lifts an absent leg; a failed or
/// impossible fetch adds its cause to the reason of the absent emulator
/// leg. Each other row stays.
pub(crate) fn lift(rows: &mut [(&'static str, Outcome)], q: &Qemu) {
    let pinned = matches!(q, Qemu::Chosen(Source::Store) | Qemu::Fetchable { .. });
    for (name, o) in rows.iter_mut() {
        if o.verdict != Verdict::Skip || o.errno != Some(podvm_probe::sys::ENOENT) {
            continue;
        }
        *o = match (*name, q) {
            (EMU_LEG, _) if pinned => Outcome::ok_with(format!(
                "QEMU {} of the store of podvm, fetched before the guest starts where the \
                 store has none (TODO/machine.md T-1875); not measured",
                podvm_windows::tools::QEMU_VERSION
            )),
            (ACCEL_LEG, _) if pinned => Outcome::ok_with(PINNED_ACCELERATORS),
            (EMU_LEG, Qemu::Absent(why)) => Outcome::skip(o.errno, format!("{}; {why}", o.reason)),
            _ => continue,
        };
    }
}

/// True where the box takes a guest ([`super::rung::Route::Machine`]) and
/// the store copy of QEMU is not there yet: `podvm box` fetches it before
/// `run -d`, so that a failed fetch changes the selection, not the make.
pub(crate) fn fetch_first(choice: &Choice, q: &Qemu) -> bool {
    matches!(
        choice,
        Choice::Take {
            route: super::rung::Route::Machine,
            ..
        }
    ) && matches!(q, Qemu::Fetchable { .. })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boxes::rung::Route;
    use crate::boxes::select::{choose, Policy, Trust};
    use pod_hostprobe::ladder::{Facts, Found, Ladder, Rung};
    use pod_hostprobe::{kvm, pvm};
    use podvm_probe::machine::KVM_LEG;
    use podvm_probe::sys::ENOENT;

    /// The rows of a host: the machine legs, with `/dev/kvm` open or not
    /// and the two emulator legs `emu`, and the namespace and chroot rows.
    fn rows(kvm: bool, emu: &Emu) -> Vec<(&'static str, Outcome)> {
        let absent =
            |then: &str| Outcome::skip(Some(ENOENT), format!("no qemu on PATH, so {then}"));
        let mut rows: Vec<(&'static str, Outcome)> = podvm_probe::probes::MACHINE_LEGS
            .iter()
            .map(|&n| {
                let o = match (n, emu) {
                    (KVM_LEG, _) if !kvm => Outcome::denied(ENOENT),
                    (EMU_LEG, Emu::Ran) => Outcome::ok_with("QEMU emulator version 11.1.3"),
                    (ACCEL_LEG, Emu::Ran) => Outcome::ok_with("accelerators: kvm tcg"),
                    (EMU_LEG, Emu::Absent) => absent("the emulator leg could not run"),
                    (ACCEL_LEG, Emu::Absent) => absent("the accelerator list could not be read"),
                    (EMU_LEG | ACCEL_LEG, Emu::Broken) => Outcome::skip(None, "it exited 1"),
                    _ => Outcome::ok(),
                };
                (n, o)
            })
            .collect();
        for n in [
            "unshare(CLONE_NEWNS)",
            "mount(tmpfs,/mnt)",
            podvm_probe::probes::CHROOT,
        ] {
            rows.push((n, Outcome::ok()));
        }
        rows
    }

    /// What the emulator legs measured.
    enum Emu {
        Ran,
        Absent,
        Broken,
    }

    fn ladder(rows: Vec<(&'static str, Outcome)>) -> Ladder {
        let f = podvm_probe::Findings {
            rows,
            ..podvm_probe::Findings::empty()
        };
        let route = pvm::Route::Unset;
        let no = || Found::No("-".to_string());
        let facts = Facts {
            findings: &f,
            backend: kvm::Backend::Hardware("kvm_amd"),
            pvm: &route,
            pvm_names: pvm::Names {
                kernel: "K",
                modules: "M",
            },
            incus: no(),
            runsc: no(),
            uml: no(),
        };
        Ladder::of(&facts, None)
    }

    /// T-2317: one table of the rung of a new box from `/dev/kvm` and the
    /// QEMU of a run: on PATH, in the store (measured, or a cache from
    /// before the fetch), fetchable, not fetchable (no pin, or a failed
    /// fetch), and a QEMU that ran and failed. The old code counted no
    /// fetch: a KVM host with a fetchable QEMU took the namespace rung, and
    /// an untrusted box exited 79.
    #[test]
    fn a_box_counts_the_store_qemu_that_it_fetches() {
        let store = Qemu::Chosen(Source::Store);
        let fetch = Qemu::Fetchable { bytes: 9 };
        let no_pin = Qemu::Absent("the store has no pinned QEMU for this host".into());
        let failed = Qemu::Absent("the fetch of the store QEMU failed: refused".into());
        let (t, u) = (Trust::Trusted, Trust::Untrusted);
        // (kvm opens, legs, QEMU of a run, trust, the rung or None for a
        // refusal, a fetch first, words of the reason of machine/kvm)
        #[allow(clippy::type_complexity)]
        let table: &[(bool, Emu, &Qemu, Trust, Option<Rung>, bool, &str)] = &[
            (
                true,
                Emu::Ran,
                &Qemu::OnPath,
                t,
                Some(Rung::MachineKvm),
                false,
                "",
            ),
            (true, Emu::Ran, &store, t, Some(Rung::MachineKvm), false, ""),
            (
                true,
                Emu::Absent,
                &store,
                t,
                Some(Rung::MachineKvm),
                false,
                "",
            ),
            (
                true,
                Emu::Absent,
                &fetch,
                t,
                Some(Rung::MachineKvm),
                true,
                "",
            ),
            (
                true,
                Emu::Absent,
                &fetch,
                u,
                Some(Rung::MachineKvm),
                true,
                "",
            ),
            (
                true,
                Emu::Absent,
                &no_pin,
                t,
                Some(Rung::Namespace),
                false,
                "no pinned QEMU",
            ),
            (
                true,
                Emu::Absent,
                &failed,
                t,
                Some(Rung::Namespace),
                false,
                "fetch of the store QEMU failed: refused",
            ),
            (
                true,
                Emu::Absent,
                &failed,
                u,
                None,
                false,
                "failed: refused",
            ),
            (
                true,
                Emu::Broken,
                &store,
                t,
                Some(Rung::Namespace),
                false,
                "exited 1",
            ),
            (
                false,
                Emu::Ran,
                &Qemu::OnPath,
                t,
                Some(Rung::Namespace),
                false,
                "open(/dev/kvm",
            ),
            (
                false,
                Emu::Absent,
                &store,
                t,
                Some(Rung::Namespace),
                false,
                "open(/dev/kvm",
            ),
            (
                false,
                Emu::Absent,
                &fetch,
                t,
                Some(Rung::Namespace),
                false,
                "open(/dev/kvm",
            ),
            (false, Emu::Absent, &fetch, u, None, false, "open(/dev/kvm"),
            (
                false,
                Emu::Absent,
                &failed,
                t,
                Some(Rung::Namespace),
                false,
                "failed: refused",
            ),
        ];
        for (i, (kvm, emu, q, trust, want, first, why)) in table.iter().enumerate() {
            let mut r = rows(*kvm, emu);
            lift(&mut r, q);
            let l = ladder(r);
            let p = Policy {
                trust: *trust,
                ..Policy::default()
            };
            let c = choose(&l, p);
            let got = match &c {
                Choice::Take { rung, route, .. } => {
                    assert_eq!(
                        *route == Route::Machine,
                        *rung == Some(Rung::MachineKvm),
                        "row {i}: {c:?}"
                    );
                    *rung
                }
                Choice::Refuse { code, .. } => {
                    assert_eq!(*code, super::super::select::EXIT_BELOW_TRUST, "row {i}");
                    None
                }
            };
            assert_eq!(got, *want, "row {i}: {c:?}");
            assert_eq!(fetch_first(&c, q), *first, "row {i}");
            let reason = l
                .get(Rung::MachineKvm)
                .and_then(|a| a.reason.clone())
                .unwrap_or_default();
            assert!(reason.contains(why), "row {i}: {reason:?}");
        }
    }
}
