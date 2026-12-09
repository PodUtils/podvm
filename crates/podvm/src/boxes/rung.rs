//! TODO/cli.md T-2305: the rung of a new box, from the ladder of the rungs
//! of a box of `pod-hostprobe` (podcrates `v0.91.0`, GitHub #309, the call
//! C1734 of podcrates): podvm writes no second selection.
//!
//! This part drives two routes: `run -d --podvm-tier=machine` where the
//! rung `machine/kvm` is available, and `run -d` with no tier flag (the
//! rung that `podvm run` takes on this host) for each other host. It never
//! takes TCG or PVM: an emulated guest is an opt-in of the profile of
//! T-2312 (`allow_emulation`). incus, runsc and UML wait for T-2307; the
//! ladder reads them as not probed.

use pod_hostprobe::ladder::{Facts, Found, Grade, Ladder, Rung};
use pod_hostprobe::{kvm, pvm};

/// The rungs that a new box can take now, in no order: the rank of the
/// ladder orders them.
pub const DRIVEN: [Rung; 4] = [
    Rung::MachineKvm,
    Rung::Namespace,
    Rung::OverlayChroot,
    Rung::Userland,
];

/// The route of a new box.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// `run -d --podvm-tier=machine`.
    Machine,
    /// `run -d`: the ladder of `run` enters the rung.
    Host,
}

/// The route of the first available rung of [`DRIVEN`], in the order of
/// the rank of `l`. [`Route::Host`] where none is available: `run` then
/// refuses with its own line.
pub fn route(l: &Ladder) -> Route {
    match l
        .rungs
        .iter()
        .find(|a| a.available && DRIVEN.contains(&a.rung))
    {
        Some(a) if a.rung == Rung::MachineKvm => Route::Machine,
        _ => Route::Host,
    }
}

/// The ladder of this host, from `findings` (the cache of the probe), the
/// backend of `/dev/kvm` and the two settings of the PVM tier.
pub fn ladder(findings: &podvm_probe::Findings) -> Ladder {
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
        incus: Found::NotProbed,
        runsc: Found::NotProbed,
        uml: Found::NotProbed,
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
