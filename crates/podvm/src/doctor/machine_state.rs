//! The standing of the machine tier in `podvm doctor` (TODO/cli.md T-2291,
//! PodUtils/podvm#804).
//!
//! The legs of the probe run the QEMU on PATH. A run takes the QEMU of the
//! store first (T-2284) and fetches it where the store has none (T-1875).
//! A host with no QEMU on PATH and an empty store is therefore not
//! refused: it is `fetchable`. One table gives the state, its profile
//! line, the rows of the rungs and the JSON, so they cannot disagree.
//!
//! The states:
//!
//! | QEMU of the run                    | state       | exit |
//! | ---------------------------------- | ----------- | ---- |
//! | `PODVM_QEMU`, the store, or PATH   | available   | 0    |
//! | none yet, a store pin for the host | fetchable   | 0    |
//! | none, no pin for the host          | refused     | 1    |
//! | none, and `--fetch` failed         | refused     | 1    |

use podvm_probe::machine::{self, Assessment, Profile};

use crate::qemu_choice::{look, Host, Source};

/// Where the QEMU of a run comes from, with no fetch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Qemu {
    /// `PODVM_QEMU` or the copy of the store: the probe legs, which run
    /// PATH, do not measure it.
    Chosen(Source),
    /// PATH only: the legs measured it.
    OnPath,
    /// No program yet, and a run fetches the pinned copy of this size.
    Fetchable { bytes: u64 },
    /// No program, and no fetch can give one. The text says why.
    Absent(String),
}

/// The bytes of the QEMU that a run fetches on this host: `None` where the
/// release pins no static QEMU for it.
pub(crate) fn pin_for_host() -> Option<u64> {
    cfg!(target_arch = "x86_64").then(podvm_windows::tools::total_bytes)
}

/// The QEMU of a run, by the rule of [`crate::qemu_choice`], with no fetch.
/// `pin` is [`pin_for_host`]; `failed` is the line of a fetch of this run
/// that failed.
pub(crate) fn qemu(host: &Host, pin: Option<u64>, failed: Option<&str>) -> Qemu {
    match look(host, "qemu-system-x86_64") {
        Some(c) if c.source == Source::Path => Qemu::OnPath,
        Some(c) => Qemu::Chosen(c.source),
        None => match (failed, pin) {
            (Some(why), _) => Qemu::Absent(format!("the fetch of the store QEMU failed: {why}")),
            (None, Some(bytes)) => Qemu::Fetchable { bytes },
            (None, None) => Qemu::Absent(
                "no qemu-system-x86_64 on PATH, and the store has no pinned QEMU for this host"
                    .into(),
            ),
        },
    }
}

/// The standing of the machine tier.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Standing {
    Available(Profile),
    Fetchable(String),
    /// The legs that block, as the line of the profile names them.
    Refused(String),
}

impl Standing {
    /// The word of the state, for the JSON key `machine_state`.
    pub fn word(&self) -> &'static str {
        match self {
            Standing::Available(_) => "available",
            Standing::Fetchable(_) => "fetchable",
            Standing::Refused(_) => "refused",
        }
    }

    /// The last line of the text and the value of `machine_profile`.
    pub fn line(&self) -> String {
        match self {
            Standing::Available(p) => p.word().to_string(),
            Standing::Fetchable(what) => format!("available after a fetch ({what})"),
            Standing::Refused(why) => format!("refused ({why})"),
        }
    }
}

/// The standing from the legs and the QEMU of a run. A QEMU that the legs
/// did not measure (the store, `PODVM_QEMU`, a fetch to come) lifts the two
/// emulator legs from the blockers; each other blocker stays.
pub(crate) fn standing(a: &Assessment, q: &Qemu) -> Standing {
    let lifted = !matches!(q, Qemu::OnPath | Qemu::Absent(_));
    let blockers: Vec<&str> = a
        .tcg_blocked_by
        .iter()
        .copied()
        .filter(|n| !(lifted && (*n == machine::EMU_LEG || *n == machine::ACCEL_LEG)))
        .collect();
    let mut needs = blockers.join(", ");
    if let Qemu::Absent(why) = q {
        if needs.is_empty() {
            needs = why.clone();
        } else {
            needs = format!("{needs}; {why}");
        }
        return Standing::Refused(format!("the machine tier needs: {needs}"));
    }
    if !blockers.is_empty() {
        return Standing::Refused(format!("the machine tier needs: {needs}"));
    }
    match q {
        Qemu::Fetchable { bytes } => Standing::Fetchable(format!(
            "QEMU {}, {} MiB with its firmware; the network is not tested",
            podvm_windows::tools::QEMU_VERSION,
            bytes.div_ceil(1 << 20)
        )),
        Qemu::OnPath => a.profile.map_or_else(
            || Standing::Refused("the legs gave no profile".into()),
            Standing::Available,
        ),
        _ => {
            let kvm = a.legs.iter().any(|l| {
                l.name == machine::KVM_LEG
                    && l.outcome
                        .as_ref()
                        .is_some_and(|o| o.verdict == podvm_probe::verdict::Verdict::Ok)
            });
            Standing::Available(if kvm { Profile::Full } else { Profile::Tcg })
        }
    }
}

/// T-2291: `--fetch`. The QEMU with its firmware, then the guest kernel of
/// the default run, into the store. Each step prints its lines on stderr
/// (the fetch of a run). Returns the line of a failed QEMU fetch, which the
/// standing reads; a failed kernel fetch is a failed check with its fix.
pub(crate) fn fetch_store(report: &mut super::Doctor) -> Option<String> {
    let mut failed = None;
    if pin_for_host().is_some() {
        if let Err(code) = crate::windows::tools::ensure("doctor") {
            failed = Some(format!("exit {code}, the line above names the cause"));
        }
    } else {
        eprintln!("podvm doctor: the store pins no QEMU for this host; --fetch fetches none");
    }
    match podvm_image::open_store() {
        Ok(store) => {
            let arch = crate::machine::guest::arch::Arch::host();
            if let Err(e) = crate::machine::guest::arch::kernel(store.root(), arch, "doctor", false)
            {
                report.fail(
                    "fetch.kernel",
                    format!("the guest kernel is not in the store: {e}"),
                    "check the network and the space of the store, then run `podvm doctor --fetch` again"
                        .into(),
                );
            }
        }
        Err(e) => report.fail(
            "fetch.kernel",
            format!("podvm cannot open its store: {e}"),
            "set PODVM_STORE to a writable directory".into(),
        ),
    }
    failed
}

#[cfg(test)]
mod tests {
    use super::*;
    use podvm_probe::verdict::Outcome;
    use podvm_probe::Findings;
    use std::path::PathBuf;

    fn assessed(emulator: bool) -> Assessment {
        let rows: Vec<(&'static str, Outcome)> = podvm_probe::probes::MACHINE_LEGS
            .iter()
            .map(|&n| {
                let o = match n {
                    machine::ACCEL_LEG if emulator => Outcome::ok_with("accelerators: tcg"),
                    machine::KVM_LEG | machine::TUN_LEG => {
                        Outcome::denied(podvm_probe::sys::Errno(2))
                    }
                    machine::EMU_LEG | machine::ACCEL_LEG if !emulator => {
                        Outcome::skip(None, "no qemu-system-x86_64 on PATH")
                    }
                    _ => Outcome::ok(),
                };
                (n, o)
            })
            .collect();
        machine::assess(&Findings {
            rows,
            ..Findings::empty()
        })
    }

    /// T-2291: the QEMU in the store, on PATH only, fetchable only and none
    /// give four states, with the lines and the exit codes of the manual.
    /// The old code read the legs of PATH alone: the store and the fetch
    /// gave `refused`.
    #[test]
    fn the_machine_profile_has_four_states() {
        let tmp = std::env::temp_dir().join(format!("podvm-t2291-{}", std::process::id()));
        let store = tmp.join("store");
        let bin = podvm_windows::tools::bin(&store, "qemu-system-x86_64");
        std::fs::create_dir_all(bin.parent().unwrap()).unwrap();
        std::fs::write(&bin, b"").unwrap();
        let empty = tmp.join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        let host = |root: &PathBuf, path: bool| Host {
            var: None,
            root: root.clone(),
            path: path.then(|| PathBuf::from("/usr/bin/qemu-system-x86_64")),
        };
        // (name, host, pin, PATH qemu runs, state, text of the profile, exit)
        let table = [
            (
                "store",
                host(&store, false),
                Some(9),
                false,
                "available",
                "tcg",
                0,
            ),
            (
                "path",
                host(&empty, true),
                Some(9),
                true,
                "available",
                "tcg",
                0,
            ),
            (
                "fetchable",
                host(&empty, false),
                Some(9 << 20),
                false,
                "fetchable",
                "available after a fetch (QEMU ",
                0,
            ),
            (
                "none",
                host(&empty, false),
                None,
                false,
                "refused",
                "refused (the machine tier needs: ",
                1,
            ),
        ];
        for (name, h, pin, on_path, state, line, exit) in table {
            let q = qemu(&h, pin, None);
            let s = standing(&assessed(on_path), &q);
            assert_eq!(s.word(), state, "{name}: {s:?}");
            assert!(s.line().starts_with(line), "{name}: {}", s.line());
            let mut d = super::super::Doctor::default();
            if s.word() == "refused" {
                d.fail("emu", "no qemu".into(), "install QEMU".into());
            }
            assert_eq!(d.exit_code(false), exit, "{name}");
        }
        // A failed fetch is a refusal, and its line says why.
        let q = qemu(&host(&empty, false), Some(9), Some("no network"));
        let s = standing(&assessed(false), &q);
        assert!(
            s.line()
                .contains("fetch of the store QEMU failed: no network"),
            "{}",
            s.line()
        );
        let _ = std::fs::remove_dir_all(&tmp);
    }
}
