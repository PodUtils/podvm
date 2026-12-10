//! The rows of the runsc rung, the machine tier and the assets of `podvm
//! doctor` (TODO/cli.md T-2273), split from `rungs.rs` for the limit of 500
//! lines.

use super::*;

/// The runsc rung: a user namespace and a runsc program. `podvm box`
/// reads its fact of runsc from this row (TODO/cli.md T-2307).
pub fn runsc_row(
    userns: &Result<Result<(), String>, String>,
    local: &Result<Option<std::path::PathBuf>, String>,
    pinned_of: &Result<(String, bool), String>,
) -> Row {
    let pinned = match pinned_of {
        Ok((ver, true)) => format!("gVisor {ver} is in the store (checked at each use)"),
        Ok((ver, false)) => format!("gVisor {ver} is pinned and not in the store"),
        Err(e) => format!("no pin: {e}"),
    };
    let row = match (userns, local) {
        (Err(e), _) => Row::untested("runsc", e.clone()),
        (Ok(Err(e)), _) => Row::no("runsc", e.clone(), Some(USERNS_FIX.into())),
        (Ok(Ok(())), Err(e)) => Row::no(
            "runsc",
            e.clone(),
            Some(format!(
                "set {} to a runsc file, or unset it",
                crate::runsc::VAR
            )),
        ),
        (Ok(Ok(())), Ok(Some(p))) => Row::yes("runsc").with("runsc", p.display().to_string()),
        (Ok(Ok(())), Ok(None)) => match pinned_of {
            Ok((_, true)) => Row::yes("runsc"),
            _ => Row::untested(
                "runsc",
                format!(
                    "no runsc in {} or on PATH, and {pinned}: a run fetches it, and doctor \
                     fetches nothing",
                    crate::runsc::VAR
                ),
            ),
        },
    };
    row.with("pinned", pinned)
}

/// The fix of a refusal that no leg explains (T-2291).
pub(super) const FETCH_FIX: &str =
    "install a qemu-system-x86_64, or run `podvm doctor --fetch` where the \
     store pins a QEMU for this host";

/// The machine tier with KVM and with TCG, and the pvm tier.
pub(super) fn machine_rows(x: &Facts) -> Vec<Row> {
    let a = x.assessed;
    let leg = |name: &str| {
        a.legs
            .iter()
            .find(|l| l.name == name)
            .map(|l| l.detail())
            .unwrap_or_else(|| format!("{name}=(not probed)"))
    };
    let kvm_ok = a.legs.iter().any(|l| {
        l.name == machine::KVM_LEG && l.outcome.as_ref().is_some_and(|o| o.verdict == Verdict::Ok)
    });
    // The rule of the launch: `arch::accel` with the KVM leg.
    let accel = crate::machine::guest::arch::accel(
        crate::machine::guest::arch::Arch::host(),
        x.accel_want.as_deref(),
        kvm_ok,
    );
    let accel_word = match &accel {
        Ok(podvm_windows::plan::Accel::Kvm) => "kvm".to_string(),
        Ok(_) => "tcg".to_string(),
        Err(e) => format!("refused: {e}"),
    };
    use super::super::machine_state::Standing;
    // T-2291: the standing reads the QEMU that a run takes, not PATH alone.
    let tier_refusal = match &x.machine {
        Standing::Refused(why) => Some(format!("machine tier refused: {why}")),
        _ => None,
    };
    let blocked_fix = a
        .tcg_blocked_by
        .first()
        .map(|n| super::super::fix_for(n, leg(n)))
        .or_else(|| tier_refusal.as_ref().map(|_| FETCH_FIX.to_string()));
    // A QEMU that a run fetches: the rows are not tested, and doctor
    // fetches nothing without --fetch.
    if let Standing::Fetchable(what) = &x.machine {
        let why = format!(
            "no QEMU is there yet, and the first run of the machine tier fetches it ({what}); \
             `podvm doctor --fetch` fetches it now"
        );
        return ["machine-kvm", "machine-tcg", "pvm"]
            .map(|n| Row::untested(n, why.clone()).with("state", "fetchable"))
            .to_vec();
    }

    let kvm = match (&tier_refusal, kvm_ok, &accel) {
        (Some(r), _, _) => Row::no("machine-kvm", r.clone(), blocked_fix.clone()),
        // A /dev/kvm of kvm_pvm would serve too: the facts of the host say
        // whether it can load the module (podcrates `v0.93.0`).
        (None, false, _) => Row::no(
            "machine-kvm",
            leg(machine::KVM_LEG),
            Some(format!(
                "give the caller read-write access to /dev/kvm (the group of the node), or run on \
                 a host with KVM of this architecture (a PVM host: {})",
                x.pvm_host.reason()
            )),
        ),
        (None, true, Ok(podvm_windows::plan::Accel::Kvm)) => Row::yes("machine-kvm"),
        (None, true, Ok(_)) => Row::no(
            "machine-kvm",
            "PODVM_MACHINE_ACCEL asks for tcg".into(),
            Some("unset PODVM_MACHINE_ACCEL".into()),
        ),
        (None, true, Err(e)) => Row::no("machine-kvm", e.clone(), None),
    }
    .with(machine::KVM_LEG, leg(machine::KVM_LEG))
    .with("pvm_host", x.pvm_host.reason())
    .with("backend", x.backend.word())
    .with(
        "vcpu_run",
        "not_tested: the leg makes a VM and asks for the architecture; it runs no vCPU",
    )
    .with("accelerator", accel_word.clone());
    // A grade is a claim about a guest that runs: only an available row
    // carries it.
    let kvm = if kvm.available == Avail::Yes {
        kvm.with("grade", podvm_probe::kvm::grade(true, x.backend))
    } else {
        kvm
    };

    let profile = match &x.machine {
        Standing::Available(p) => Some(*p),
        _ => None,
    };
    let tcg = match (&tier_refusal, profile) {
        (Some(r), _) => Row::no("machine-tcg", r.clone(), blocked_fix.clone()),
        (None, Some(_)) => Row::yes("machine-tcg"),
        (None, None) => Row::untested("machine-tcg", "the legs gave no profile".into()),
    }
    .with("profile", profile.map(Profile::word).unwrap_or("none"))
    .with("grade", podvm_probe::kvm::grade(false, x.backend))
    .with("accelerator", accel_word);

    let pvm = match (&tier_refusal, &x.pvm) {
        (Some(r), _) => Row::no("pvm", r.clone(), blocked_fix),
        (None, podvm_probe::pvm_host::Route::Ready { .. }) => Row::yes("pvm"),
        (None, podvm_probe::pvm_host::Route::Incomplete(why)) => Row::no(
            "pvm",
            why.clone(),
            Some(podvm_probe::pvm_host::REFUSAL.into()),
        ),
        (None, podvm_probe::pvm_host::Route::Unset) => Row::untested(
            "pvm",
            format!(
                "{} and {} are not set, and an image can carry the kernel; doctor sees no image",
                podvm_probe::pvm_host::KERNEL_VAR,
                podvm_probe::pvm_host::MODULES_VAR
            ),
        ),
    }
    .with("route", podvm_probe::pvm_host::line(&x.pvm))
    .with("grade", podvm_probe::kvm::grade(false, x.backend));
    vec![kvm, tcg, pvm]
}

/// The rows of the assets that podvm can read with no fetch, in the order
/// of [`ASSETS`].
pub fn assets(x: &Facts) -> Vec<Row> {
    let obj = |name: &'static str, held: bool| {
        if held {
            Row::yes(name)
        } else {
            Row::no(
                name,
                "this binary carries no such object".into(),
                Some("./scripts/build-interpose.sh builds it; then build podvm again".into()),
            )
        }
        .with("carried", crate::interpose::carried())
    };
    let v = vec![
        obj("interposer-glibc", x.interposer.0),
        obj("interposer-musl", x.interposer.1),
        Row::untested(
            "podos-kernel",
            "podvm has no read-only check of the cached kernel set against its pin yet; the \
             first run of the machine tier fetches and checks it (TODO/cli.md T-2273)"
                .into(),
        ),
    ];
    let mut v = v;
    v.extend(super::machine_assets::rows(&x.machine_assets));
    debug_assert!(v.iter().map(|r| r.name).eq(ASSETS.iter().copied()));
    v
}
