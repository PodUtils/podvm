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
/// its grade. `None` for `machine` (the record names no accelerator) and
/// for a word that no rung of the ladder has.
pub fn of_record(rung: &str) -> Option<(Rung, Grade)> {
    let r = match rung {
        "namespace" => Rung::Namespace,
        "chroot" => Rung::OverlayChroot,
        "userland" => Rung::Userland,
        _ => return None,
    };
    Some((r, pod_hostprobe::ladder::grade_of(r)))
}

/// The line of the box `name` on stderr: what the record says after the
/// entry, not what podvm asked for. `new` gives the grade of the rung of
/// the ladder that made a machine box, and the reason of `machine/kvm`
/// where the box is on a host rung.
pub fn banner(name: &str, rung: &str, new: Option<&Ladder>) -> String {
    let age = if new.is_some() { "new" } else { "kept" };
    let kvm = new.and_then(|l| l.get(Rung::MachineKvm));
    let grade = match (rung, of_record(rung), kvm) {
        (_, Some((_, g)), _) => g.word(),
        ("machine", None, Some(a)) if a.available => a.isolation_grade.word(),
        _ => "-",
    };
    let mut line = format!("podvm box: {name}: {age} box on the rung {rung} (grade {grade})");
    if rung != "machine"
        && let Some(why) = kvm.and_then(|a| a.reason.as_deref())
    {
        line.push_str(&format!("; machine/kvm: {why}"));
    }
    line
}
