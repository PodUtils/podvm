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

mod machine_assets;
mod tiers;
pub use machine_assets::MachineAssets;
use tiers::machine_rows;
pub use tiers::{assets, runsc_row};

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

    fn fixed(mut self, fix: &str) -> Row {
        self.fix = Some(fix.to_string());
        self
    }

    fn with(mut self, key: &'static str, value: impl Into<String>) -> Row {
        self.evidence.push((key, value.into()));
        self
    }

    /// The fact of the ladder of a box (TODO/cli.md T-2307): a row that
    /// is not tested is not available, with its reason.
    pub fn found(&self) -> pod_hostprobe::ladder::Found {
        use pod_hostprobe::ladder::Found;
        let why = self.reason.clone().unwrap_or_default();
        match self.available {
            Avail::Yes => Found::Yes(self.name.to_string()),
            Avail::No => Found::No(why),
            Avail::NotTested => Found::No(format!("not tested: {why}")),
        }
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
pub const ASSETS: &[&str] = &[
    "interposer-glibc",
    "interposer-musl",
    "podos-kernel",
    "qemu",
    "qemu-firmware",
    "guest-kernel",
];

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
    /// Whether this host can load `kvm_pvm` (`pod_hostprobe::hostfacts`,
    /// podcrates `v0.93.0`): the reason of a refused `machine-kvm` row.
    pub pvm_host: pod_hostprobe::hostfacts::Readiness,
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
    /// The standing of the machine tier (T-2291).
    pub machine: super::machine_state::Standing,
    /// The QEMU, its firmware and the guest kernel (T-2273).
    pub machine_assets: MachineAssets,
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
    qemu: &super::machine_state::Qemu,
    host: &crate::qemu_choice::Host,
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
    Facts {
        findings,
        assessed,
        chroot_reachable: crate::ladder::ns_reachable(findings),
        backend: podvm_probe::kvm::backend(),
        accel_want: std::env::var("PODVM_MACHINE_ACCEL").ok(),
        pvm: podvm_probe::pvm_host::route(),
        pvm_host: pod_hostprobe::hostfacts::read_at(&pod_hostprobe::hostfacts::Roots::host()).pvm(),
        runsc_userns: bounded(
            "the check of user namespaces",
            BOUND,
            crate::runsc::user_namespaces,
        ),
        runsc_local: crate::runsc::local(),
        runsc_pinned: runsc_pinned(store_root),
        native_static,
        incus,
        machine: report.machine.clone().unwrap_or_else(|| {
            super::machine_state::Standing::Refused("the standing was not measured".into())
        }),
        machine_assets: machine_assets::measure(qemu, host, store_root),
        interposer: (
            crate::interpose::object(crate::interpose::Libc::Gnu).is_some(),
            crate::interpose::object(crate::interpose::Libc::Musl).is_some(),
        ),
    }
}

/// The pinned gVisor: its version, and whether the store at `store_root`
/// holds a copy. A read, no fetch.
pub fn runsc_pinned(store_root: Option<&std::path::Path>) -> Result<(String, bool), String> {
    crate::runsc::pinned::tool().map(|t| {
        let held = store_root
            .map(|r| crate::runsc::pinned::held(&crate::runsc::pinned::store_dir(r), &t))
            .unwrap_or(false);
        (t.version.clone(), held)
    })
}

/// The check of the incus tier: an incusd that answers on its socket
/// (`PODVM_INCUS_SOCKET`, else `INCUS_DIR`, else the system daemon), as
/// (status, detail, fix). The scope group and `podvm box` read it.
pub fn incus_check() -> (super::Status, String, Option<String>) {
    let sock = crate::incus::run::socket_path();
    match std::os::unix::net::UnixStream::connect(&sock) {
        Ok(_) => (
            super::Status::Ok,
            format!("an incusd answers at {}", sock.display()),
            None,
        ),
        Err(e) => (
            super::Status::Missing,
            format!("no incusd answers at {}: {e}", sock.display()),
            Some(
                "start an incusd as in docs/incus.md (route A), or set INCUS_DIR \
                 (TODO/machine.md T-1718)"
                    .into(),
            ),
        ),
    }
}

/// The row of incus from its check ([`incus_check`]); `None` where the
/// check did not run.
pub fn incus_row(check: Option<&(super::Status, String, Option<String>)>) -> Row {
    match check {
        Some((super::Status::Ok, d, _)) => Row::yes("incus").with("socket", d.clone()),
        Some((_, d, fix)) => Row::no("incus", d.clone(), fix.clone()),
        None => Row::untested("incus", "the scope check did not run".into()),
    }
}

/// The facts of incus, runsc and UML for the ladder of a box, from the
/// rows of `rows` (TODO/cli.md T-2307): one source for `doctor` and `box`.
pub fn outside(rows: &[Row]) -> crate::boxes::rung::Outside {
    let found = |name: &str| {
        rows.iter().find(|r| r.name == name).map_or_else(
            || pod_hostprobe::ladder::Found::No(format!("doctor has no row {name}")),
            Row::found,
        )
    };
    crate::boxes::rung::Outside {
        incus: found("incus"),
        runsc: found("runsc"),
        uml: crate::boxes::rung::uml(),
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

    v.push(runsc_row(&x.runsc_userns, &x.runsc_local, &x.runsc_pinned));
    v.extend(machine_rows(x));
    // incus: an incusd that answers on its socket.
    v.push(incus_row(x.incus.as_ref()));
    debug_assert!(v.iter().map(|r| r.name).eq(RUNGS.iter().copied()));
    v
}
