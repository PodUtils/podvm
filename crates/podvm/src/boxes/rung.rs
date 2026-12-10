//! TODO/cli.md T-2305, T-2307: the rung of a new box, from the ladder of
//! the rungs of a box of `pod-hostprobe` (podcrates `v0.92.0`, GitHub #309,
//! the call C1734 of podcrates): podvm writes no second assessment.
//!
//! The facts of incus, runsc and User Mode Linux come from the rows of
//! `podvm doctor` ([`Outside`]), so `doctor` and `box` read one ladder;
//! `select.rs` gives the rung of a box from it, for `doctor --json` and
//! for `podvm box`.

use pod_hostprobe::ladder::{Facts, Found, Grade, Ladder, Rung};
use pod_hostprobe::{kvm, pvm};

/// The route of a new box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// `run -d --podvm-tier=machine`.
    Machine,
    /// `run -d`: the ladder of `run` enters the rung.
    Host,
}

impl Route {
    /// The flags of `run -d` that enter the route.
    pub fn flags(self) -> &'static [&'static str] {
        match self {
            Route::Machine => &["--podvm-tier=machine"],
            Route::Host => &[],
        }
    }
}

/// The facts of the rungs that no row of the probe measures: incus,
/// runsc and UML. `doctor` gives them from its rows; `podvm box` measures
/// them with the same functions ([`Outside::measure`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outside {
    pub incus: Found,
    pub runsc: Found,
    pub uml: Found,
}

impl Outside {
    /// The facts of this host, from the checks of the rows of `doctor`:
    /// an incusd that answers on its socket, and the runsc checks (user
    /// namespaces in their bound, `PODVM_RUNSC` or PATH, the pinned gVisor
    /// in the store at `store_root`). It reads and fetches nothing else.
    pub fn measure(store_root: Option<&std::path::Path>) -> Outside {
        use crate::doctor::rungs;
        Outside {
            incus: rungs::incus_row(Some(&rungs::incus_check())).found(),
            runsc: rungs::runsc_row(
                &rungs::bounded(
                    "the check of user namespaces",
                    rungs::BOUND,
                    crate::runsc::user_namespaces,
                ),
                &crate::runsc::local(),
                &rungs::runsc_pinned(store_root),
            )
            .found(),
            uml: uml(),
        }
    }
}

/// UML: podvm has no launcher of a User Mode Linux kernel.
pub fn uml() -> Found {
    Found::No(
        "podvm has no launcher of User Mode Linux: no tier of podvm run enters it".to_string(),
    )
}

/// The ladder of this host, from `findings` (the cache of the probe), the
/// backend of `/dev/kvm`, the two settings of the PVM tier and `outside`.
pub fn ladder(findings: &podvm_probe::Findings, outside: Outside) -> Ladder {
    let names = pvm::Names {
        kernel: podvm_probe::pvm_host::KERNEL_VAR,
        modules: podvm_probe::pvm_host::MODULES_VAR,
    };
    let route = pvm::route_of(
        names,
        std::env::var_os(names.kernel),
        std::env::var_os(names.modules),
    );
    let facts = Facts {
        findings,
        backend: kvm::backend(),
        pvm: &route,
        pvm_names: names,
        incus: outside.incus,
        runsc: outside.runsc,
        uml: outside.uml,
    };
    Ladder::of(&facts, None)
}

/// The rung of the ladder of the word `rung` of a container record, and
/// its grade. `None` for `machine` (the word names no accelerator: the
/// record of the machine has the grade, [`grade`]) and for a word that no
/// rung of the ladder has.
pub fn of_record(rung: &str) -> Option<(Rung, Grade)> {
    let r = match rung {
        "namespace" => Rung::Namespace,
        "chroot" => Rung::OverlayChroot,
        "userland" => Rung::Userland,
        _ => return None,
    };
    Some((r, pod_hostprobe::ladder::grade_of(r)))
}

/// The isolation grade of a box: for a container, the grade of the rung
/// of the ladder of its record ([`of_record`]); for a guest of the
/// machine tier, the grade that its keeper wrote into the record of the
/// machine from the accelerator of the guest (`machine_grade`). `None`
/// where the record names none.
pub fn grade(rung: &str, machine_grade: Option<&str>) -> Option<String> {
    match (rung, of_record(rung), machine_grade) {
        (_, Some((_, g)), _) => Some(g.word().to_string()),
        ("machine", None, Some(g)) if !g.is_empty() => Some(g.to_string()),
        _ => None,
    }
}

/// The line of the box `name` on stderr: what the record says after the
/// entry, not what podvm asked for. `grade` is the grade of the record
/// ([`grade`]), the same source for a new box and a kept one. `new` is the
/// ladder of a new box: it gives the reason of `machine/kvm` where the box
/// is on a host rung.
pub fn banner(name: &str, rung: &str, grade: Option<&str>, new: Option<&Ladder>) -> String {
    let age = if new.is_some() { "new" } else { "kept" };
    let grade = grade.unwrap_or("-");
    let mut line = format!("podvm box: {name}: {age} box on the rung {rung} (grade {grade})");
    if rung != "machine"
        && let Some(why) = new
            .and_then(|l| l.get(Rung::MachineKvm))
            .and_then(|a| a.reason.as_deref())
    {
        line.push_str(&format!("; machine/kvm: {why}"));
    }
    line
}
