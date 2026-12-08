//! The rungs of `podvm doctor` (TODO/cli.md T-2273, PodUtils/podvm#784):
//! one row for each rung that podvm has, the rung that a default `podvm
//! run` enters, and the assets that a function of podvm can read with no
//! fetch.
//!
//! ⭐ Each row is a fact of the probe, not a receipt of a launch. The probe
//! runs in the context of this process (its user, its groups, its devices).
//! A launch checks again, and where the probe cannot check the context of
//! the launch, the row says `not_tested` with the reason
//! (PodUtils/podvm#784, the comment of 2026-12-07).
//!
//! ⛔ The rows reuse the decisions of the run: `Selection::choose` of
//! pod-hostprobe, the entered rung of `system info`, the machine legs, the
//! supervise legs, the accelerator rule of the machine tier, the route of
//! the pvm tier and the runsc checks. A row never copies a rule.

use podvm_probe::machine::{self, Assessment, Profile};
use podvm_probe::select::{Rung, Selection};
use podvm_probe::verdict::Verdict;
use podvm_probe::Findings;

/// The bound of one probe that doctor runs beside the probe set.
pub const BOUND: std::time::Duration = std::time::Duration::from_secs(10);

/// The answer of a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Avail {
    Yes,
    No,
    /// The probe cannot check the context that a launch needs, or it gave
    /// no answer in its bound.
    NotTested,
}

impl Avail {
    /// The word of the text output.
    pub fn word(self) -> &'static str {
        match self {
            Avail::Yes => "yes",
            Avail::No => "no",
            Avail::NotTested => "not_tested",
        }
    }

    /// The value of `available` in the JSON document.
    pub fn json(self) -> serde_json::Value {
        match self {
            Avail::Yes => serde_json::Value::Bool(true),
            Avail::No => serde_json::Value::Bool(false),
            Avail::NotTested => serde_json::Value::from("not_tested"),
        }
    }
}

/// One row: a rung or an asset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub name: &'static str,
    pub available: Avail,
    pub reason: Option<String>,
    pub fix: Option<String>,
    pub evidence: Vec<(&'static str, String)>,
}

impl Row {
    fn yes(name: &'static str) -> Row {
        Row {
            name,
            available: Avail::Yes,
            reason: None,
            fix: None,
            evidence: Vec::new(),
        }
    }

    fn no(name: &'static str, reason: String, fix: Option<String>) -> Row {
        Row {
            name,
            available: Avail::No,
            reason: Some(reason),
            fix,
            evidence: Vec::new(),
        }
    }

    fn untested(name: &'static str, reason: String) -> Row {
        Row {
            name,
            available: Avail::NotTested,
            reason: Some(reason),
            fix: None,
            evidence: Vec::new(),
        }
    }

    fn with(mut self, key: &'static str, value: impl Into<String>) -> Row {
        self.evidence.push((key, value.into()));
        self
    }

    /// The line of the text output. The JSON gives the same three facts.
    pub fn line(&self, kind: &str) -> String {
        let mut l = format!("{kind} {}: {}", self.name, self.available.word());
        if let Some(r) = &self.reason {
            l.push_str(&format!(": {r}"));
        }
        if let Some(f) = &self.fix {
            l.push_str(&format!("; fix: {f}"));
        }
        l
    }
}

/// The rung that a default `podvm run` enters, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selected {
    pub rung: &'static str,
    pub why: Vec<String>,
}

/// The names of the rungs, in the order of the rows. The table test pins
/// it against the rows.
pub const RUNGS: &[&str] = &[
    "namespace",
    "supervise",
    "chroot",
    "userland",
    "native-static",
    "runsc",
    "machine-kvm",
    "machine-tcg",
    "pvm",
    "incus",
];

/// The names of the asset rows, in order.
pub const ASSETS: &[&str] = &["interposer-glibc", "interposer-musl", "podos-kernel"];

/// The facts that the rows read, measured once by [`measure`].
pub struct Facts<'a> {
    pub findings: &'a Findings,
    pub assessed: &'a Assessment,
    /// `ladder::ns_reachable`: chroot(2) holds for the caller, or in a user
    /// namespace of its own.
    pub chroot_reachable: bool,
    pub backend: podvm_probe::kvm::Backend,
    /// `PODVM_MACHINE_ACCEL`, where it is set.
    pub accel_want: Option<String>,
    pub pvm: podvm_probe::pvm_host::Route,
    /// `runsc::user_namespaces`, in its bound: `Err` where it gave no
    /// answer.
    pub runsc_userns: Result<Result<(), String>, String>,
    /// `runsc::local`: `PODVM_RUNSC`, else `runsc` on PATH.
    pub runsc_local: Result<Option<std::path::PathBuf>, String>,
    /// The pinned gVisor: its version and whether the store holds a copy.
    pub runsc_pinned: Result<(String, bool), String>,
    /// The scope checks of the native-static rung and of incus, as
    /// (status, detail, fix).
    pub native_static: Option<(super::Status, String)>,
    pub incus: Option<(super::Status, String, Option<String>)>,
    /// The interposer objects that this binary carries (glibc, musl).
    pub interposer: (bool, bool),
}

/// Run `f` in a thread and wait at most `bound`: `Err` with one line
/// where it gives no answer. A thread that hangs stays behind; the process
/// ends after the report.
pub fn bounded<T: Send + 'static>(
    what: &str,
    bound: std::time::Duration,
    f: impl FnOnce() -> T + Send + 'static,
) -> Result<T, String> {
    let (tx, rx) = std::sync::mpsc::channel();
    let spawned = std::thread::Builder::new()
        .name("podvm-doctor".into())
        .spawn(move || {
            let _ = tx.send(f());
        });
    if let Err(e) = spawned {
        return Err(format!("{what}: no thread for the probe: {e}"));
    }
    rx.recv_timeout(bound)
        .map_err(|_| format!("{what} gave no answer in {} ms", bound.as_millis()))
}

/// Measure the facts that the probe set does not hold.
pub fn measure<'a>(
    findings: &'a Findings,
    assessed: &'a Assessment,
    store_root: Option<&std::path::Path>,
    report: &super::Doctor,
) -> Facts<'a> {
    let check = |name: &str| report.checks.iter().find(|c| c.name == name);
    let native_static = check("scope.native-static").map(|c| (c.status, c.detail.clone()));
    let incus = check("scope.incus").map(|c| {
        let prefix = format!("{}: ", c.name);
        let fix = report
            .fixes
            .iter()
            .find_map(|f| f.strip_prefix(&prefix).map(str::to_string));
        (c.status, c.detail.clone(), fix)
    });
    let runsc_pinned = crate::runsc::pinned::tool().map(|t| {
        let held = store_root
            .map(|r| crate::runsc::pinned::held(&crate::runsc::pinned::store_dir(r), &t))
            .unwrap_or(false);
        (t.version.clone(), held)
    });
    Facts {
        findings,
        assessed,
        chroot_reachable: crate::ladder::ns_reachable(findings),
        backend: podvm_probe::kvm::backend(),
        accel_want: std::env::var("PODVM_MACHINE_ACCEL").ok(),
        pvm: podvm_probe::pvm_host::route(),
        runsc_userns: bounded(
            "the check of user namespaces",
            BOUND,
            crate::runsc::user_namespaces,
        ),
        runsc_local: crate::runsc::local(),
        runsc_pinned,
        native_static,
        incus,
        interposer: (
            crate::interpose::object(crate::interpose::Libc::Gnu).is_some(),
            crate::interpose::object(crate::interpose::Libc::Musl).is_some(),
        ),
    }
}

/// `ok`, the errno name, `skip`, or `not probed`, for a row of the probe.
fn said(f: &Findings, name: &str) -> String {
    match f.get(name) {
        Some(o) if o.verdict == Verdict::Ok => "ok".into(),
        Some(o) => o.errno_name().unwrap_or_else(|| "skip".into()),
        None => "not probed".into(),
    }
}

/// The rung that a default `podvm run` enters: the entered rung of
/// `system info` and `probe` (TODO/cli.md T-1713, T-1766).
pub fn selected(f: &Findings, selection: &Selection) -> Selected {
    let entered = crate::system::entered_rung(selection.rung, crate::ladder::ns_reachable(f));
    let mut why = vec![format!(
        "the probes select `{}`, and `podvm run` enters `{}` (a prediction of this process's \
         context; a run checks again)",
        selection.rung.word(),
        entered.word()
    )];
    why.extend(crate::system::rung_why::why_not(f, entered));
    if let Ok(mode) = std::env::var(podvm_enter::NAMES.mode_request)
        && !mode.is_empty()
    {
        why.push(format!(
            "{}={mode} is set: a run takes that mode, and this prediction does not",
            podvm_enter::NAMES.mode_request
        ));
    }
    Selected {
        rung: entered.word(),
        why,
    }
}

/// The fix of a host that denies a user namespace. It names no package
/// manager (T-1337).
const USERNS_FIX: &str = "permit unprivileged user namespaces for the caller (sysctl \
     user.max_user_namespaces above 0, and no LSM or seccomp policy that denies \
     unshare(CLONE_NEWUSER))";

/// The rows of the rungs, in the order of [`RUNGS`].
pub fn rows(x: &Facts, selection: &Selection, entered: &str) -> Vec<Row> {
    let f = x.findings;
    let rejected = |rung: Rung| {
        selection
            .rejected
            .iter()
            .find(|r| r.rung == rung)
            .map(|r| format!("needs {}; the probe gave {}", r.requirement, r.evidence))
    };
    let mut v = Vec::new();

    // namespace: Selection::choose tries it first, so its answer is known.
    v.push(
        match rejected(Rung::Namespace) {
            Some(why) => Row::no("namespace", why, Some(USERNS_FIX.into())),
            None if selection.rung == Rung::Namespace => Row::yes("namespace"),
            None => Row::untested("namespace", "the selection did not run".into()),
        }
        .with("unshare(CLONE_NEWNS)", said(f, "unshare(CLONE_NEWNS)"))
        .with(
            podvm_probe::probes::USERNS_LEG,
            said(f, podvm_probe::probes::USERNS_LEG),
        ),
    );

    // supervise: its own legs.
    let sup = podvm_probe::supervise::assess(f);
    v.push(
        match sup.refusal() {
            Some(why) => Row::no(
                "supervise",
                why,
                Some(
                    "permit seccomp user notification, process_vm_readv and ptrace for the \
                 caller (a seccomp profile, or kernel.yama.ptrace_scope above 1, denies them)"
                        .into(),
                ),
            ),
            None => Row::yes("supervise"),
        }
        .with(
            "run_enters",
            "the ladder enters chroot for a supervise selection",
        ),
    );

    // chroot: for the caller, or in a user namespace of its own.
    let chroot_said = said(f, podvm_probe::probes::CHROOT);
    let userns_chroot = said(f, podvm_probe::probes::USERNS_CHROOT);
    v.push(
        if x.chroot_reachable {
            Row::yes("chroot")
        } else {
            Row::no(
                "chroot",
                format!(
                "chroot(2) gives {chroot_said}, and in a user namespace it gives {userns_chroot}"
            ),
                Some(format!("grant CAP_SYS_CHROOT, or {USERNS_FIX}")),
            )
        }
        .with(podvm_probe::probes::CHROOT, chroot_said)
        .with(podvm_probe::probes::USERNS_CHROOT, userns_chroot),
    );

    // userland: entered where chroot(2) is denied.
    v.push(
        if entered == Rung::Userland.word() {
            Row::yes("userland").with(
                "needs",
                "a static or loader family of the image; doctor sees no image",
            )
        } else if let Some(why) = rejected(Rung::Interpose) {
            Row::no(
                "userland",
                why,
                Some("permit the exec of a file under /tmp or of a memfd".into()),
            )
        } else {
            Row::untested(
                "userland",
                format!(
                    "`podvm run` enters `{entered}` here; the rung is entered only where \
                     chroot(2) is denied, and it needs a family of the image, which doctor \
                     does not see"
                ),
            )
        }
        .with("exec(/tmp/execprobe)", said(f, "exec(/tmp/execprobe)"))
        .with("memfd_create+exec", said(f, "memfd_create+exec")),
    );

    // native-static: the scope check runs a payload on the rung.
    v.push(match &x.native_static {
        Some((super::Status::Ok, d)) => Row::yes("native-static").with("run", d.clone()),
        Some((_, d)) => Row::no("native-static", d.clone(), None),
        None => Row::untested("native-static", "the scope check did not run".into()),
    });

    v.push(runsc(x));
    v.extend(machine_rows(x));

    // incus: an incusd that answers on its socket.
    v.push(match &x.incus {
        Some((super::Status::Ok, d, _)) => Row::yes("incus").with("socket", d.clone()),
        Some((_, d, fix)) => Row::no("incus", d.clone(), fix.clone()),
        None => Row::untested("incus", "the scope check did not run".into()),
    });
    debug_assert!(v.iter().map(|r| r.name).eq(RUNGS.iter().copied()));
    v
}

/// The runsc rung: a user namespace and a runsc program.
fn runsc(x: &Facts) -> Row {
    let pinned = match &x.runsc_pinned {
        Ok((ver, true)) => format!("gVisor {ver} is in the store (checked at each use)"),
        Ok((ver, false)) => format!("gVisor {ver} is pinned and not in the store"),
        Err(e) => format!("no pin: {e}"),
    };
    let row = match (&x.runsc_userns, &x.runsc_local) {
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
        (Ok(Ok(())), Ok(None)) => match &x.runsc_pinned {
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

/// The machine tier with KVM and with TCG, and the pvm tier.
fn machine_rows(x: &Facts) -> Vec<Row> {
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
    let tier_refusal = a.refusal();
    let blocked_fix = a.tcg_blocked_by.first().map(|n| super::fix_for(n, leg(n)));

    let kvm = match (&tier_refusal, kvm_ok, &accel) {
        (Some(r), _, _) => Row::no("machine-kvm", r.clone(), blocked_fix.clone()),
        (None, false, _) => Row::no(
            "machine-kvm",
            leg(machine::KVM_LEG),
            Some(
                "give the caller read-write access to /dev/kvm (the group of the node), or run on \
                 a host with KVM of this architecture"
                    .into(),
            ),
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

    let tcg = match (&tier_refusal, a.profile) {
        (Some(r), _) => Row::no("machine-tcg", r.clone(), blocked_fix.clone()),
        (None, Some(_)) => Row::yes("machine-tcg"),
        (None, None) => Row::untested("machine-tcg", "the legs gave no profile".into()),
    }
    .with("profile", a.profile.map(Profile::word).unwrap_or("none"))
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
    debug_assert!(v.iter().map(|r| r.name).eq(ASSETS.iter().copied()));
    v
}
