//! `run --report PATH` (TODO/cli.md T-1695, A-V-09 and G-06 of
//! PodUtils/podcrates#39): one JSON document for each run, written to PATH
//! with a rename, also when the run refuses before its start.
//!
//! The document goes to a file, never to standard output, which belongs to
//! the payload. It holds no value of an environment variable. A value that
//! podvm does not know is `null`.

use std::path::{Path, PathBuf};
use std::time::Instant;

/// The version of the document's layout.
pub const SCHEMA: u32 = 1;

/// The report of one run, filled while the run goes.
#[derive(Debug)]
pub struct Report {
    pub schema: u32,
    pub podvm: &'static str,
    pub image: Option<String>,
    pub image_digest: Option<String>,
    /// The rung or tier that the run entered, and how podvm knows it.
    pub rung: Option<String>,
    pub measured_by: &'static str,
    pub argv: Vec<String>,
    /// The container of a detached run, which is still running.
    pub container: Option<String>,
    pub detached: bool,
    /// The exit code of the payload; null where the run refused or is
    /// detached.
    pub exit_code: Option<i32>,
    /// The signal that ended the payload, read from the code (128 + N).
    pub signal: Option<i32>,
    /// Why podvm did not run the payload: the exit code of the refusal.
    pub refused: Option<i32>,
    pub started: String,
    pub ended: Option<String>,
    pub wall_ms: Option<u64>,
    /// The CPU time and the peak resident set of the reaped children of
    /// the run (`getrusage(RUSAGE_CHILDREN)`): the payload's tree, and the
    /// steps of the completion layer before it.
    pub user_ms: Option<u64>,
    pub system_ms: Option<u64>,
    pub max_rss_kib: Option<u64>,
    /// The OOM kills of the cgroup leaf of the run (T-1969).
    pub oom_kills: Option<u64>,
    pub timed_out: bool,
    pub timeout_s: Option<u64>,
    pub limits: Vec<String>,
    pub no_new_privs: bool,
    pub confine: Option<String>,
    pub labels: Vec<String>,
    /// Each fixup of the completion layer that changed a byte or failed.
    pub degradations: Vec<String>,
    /// Each `--tmpfs` with a limit, `GUEST:size=BYTES (memory)`
    /// (TODO/machine.md T-1968).
    pub tmpfs: Vec<String>,
    /// The accelerator and the grade of a guest of the machine tier
    /// (TODO/machine.md T-2112).
    pub vm: Option<Vm>,
    /// The guest path and the mode of each `-v` of a guest of the machine
    /// tier (TODO/machine.md T-2290).
    pub volumes: Vec<(String, &'static str)>,
    /// The store that this process used (TODO/cli.md T-2289).
    pub store: Option<String>,
    /// The ownership of a run of uid 0 with its range (TODO/probe.md
    /// T-2286): `mapped (0 -> START, COUNT ids)`.
    pub ownership: Option<String>,
    clock: Option<Instant>,
    /// The payload was entered (or, detached, started): its code is its
    /// own. False is a refusal of podvm.
    pub ran: bool,
}

impl Report {
    /// TODO/cli.md T-1802: the report starts with no argv. The argv of
    /// podvm holds the values of `-e`; the report holds the command of the
    /// payload only, from the parse or from the prepared run.
    pub fn begin() -> Report {
        Report {
            schema: SCHEMA,
            podvm: env!("CARGO_PKG_VERSION"),
            image: None,
            image_digest: None,
            rung: None,
            measured_by: "the rung that podvm entered, as its banner names it",
            argv: Vec::new(),
            container: None,
            detached: false,
            exit_code: None,
            signal: None,
            refused: None,
            started: podvm_image::clock::now(),
            ended: None,
            wall_ms: None,
            user_ms: None,
            system_ms: None,
            max_rss_kib: None,
            oom_kills: None,
            timed_out: false,
            timeout_s: None,
            limits: Vec::new(),
            no_new_privs: false,
            confine: None,
            labels: Vec::new(),
            degradations: Vec::new(),
            tmpfs: Vec::new(),
            vm: None,
            volumes: Vec::new(),
            store: None,
            ownership: None,
            clock: Some(Instant::now()),
            ran: false,
        }
    }

    /// The image and the command that the parse read, for a run that a
    /// step after the parse refuses (TODO/cli.md T-1802).
    pub fn parsed(&mut self, image: Option<String>, command: Vec<String>) {
        if self.image.is_none() {
            self.image = image;
        }
        if self.argv.is_empty() {
            self.argv = command;
        }
    }

    /// The facts of a run of a guest tier, which ran: its exit code is the
    /// payload's (TODO/machine.md T-1803). A code of 137 with a timeout is
    /// the timeout of T-1809. The CPU time and the resident set are of the
    /// guest's emulator, which `rusage` of podvm's children does not read
    /// for the payload, so they stay null.
    pub fn guest(&mut self, g: Guest, code: i32) {
        self.rung = Some(g.tier.to_string());
        self.measured_by = "the tier that podvm entered, which runs the payload in a guest";
        self.image = Some(g.image);
        self.image_digest = Some(g.digest);
        self.timeout_s = g.timeout_s;
        self.limits = g.limits;
        self.timed_out = code == 137 && g.timeout_s.is_some();
        self.vm = VM.with(|v| v.borrow_mut().take());
        self.volumes = VOLUMES.with(|v| v.take());
        self.ran = true;
    }

    /// The facts of a prepared run.
    pub fn prepared(&mut self, p: &crate::lifecycle::Prepared) {
        self.image = Some(p.image.clone());
        self.image_digest = Some(p.record.manifest_digest.clone());
        self.rung = Some(p.rung.clone());
        self.argv = p.argv.clone();
        self.detached = p.detach;
        self.timeout_s = p.wall_ms.map(|m| m / 1000);
        self.limits = p.hardening.ulimits.clone();
        self.no_new_privs = p.hardening.no_new_privs;
        self.confine = p.hardening.confine.clone();
        self.labels = p.hardening.labels.clone();
        self.degradations = p.completion.clone();
        self.tmpfs = super::tmpfs::words(&p.env);
    }

    /// The end of the run with exit code `code`: the payload's code where
    /// [`Report::ran`], else a refusal of podvm.
    pub fn end(&mut self, code: i32) {
        self.ended = Some(podvm_image::clock::now());
        // T-2289: where a later `ps` or `stop` must look for the run.
        self.store = podvm_image::default_root()
            .ok()
            .map(|p| p.to_string_lossy().into_owned());
        // TODO/probe.md T-2220: the outcome of the entry, for each caller.
        self.ownership = crate::userns::range::ownership().map(|o| o.words());
        self.wall_ms = self.clock.map(|c| c.elapsed().as_millis() as u64);
        if !self.ran {
            self.refused = Some(code);
        } else if !self.detached {
            self.exit_code = Some(code);
            self.signal = (129..=192).contains(&code).then(|| code - 128);
            // T-1969: the launcher of `run -d` writes its own at the end.
            self.oom_kills = super::cgroup::oom_kills();
            if self.measured_by.starts_with("the tier") {
                // A guest: no rusage of the payload (T-1803).
            } else if let Ok(u) = podvm_probe::sys::rusage_children() {
                self.user_ms = Some(u.user_us / 1000);
                self.system_ms = Some(u.system_us / 1000);
                self.max_rss_kib = Some(u.max_rss_kib);
            }
        }
    }

    /// The document.
    pub fn json(&self) -> serde_json::Value {
        let mut j = serde_json::json!({
            "schema": self.schema,
            "podvm": self.podvm,
            "image": self.image,
            "image_digest": self.image_digest,
            "rung": self.rung,
            "measured_by": self.measured_by,
            // TODO/cli.md T-2087: a byte that is not UTF-8 shows as U+FFFD.
            "argv": podvm_enter::envvar::lossy(&podvm_enter::envvar::os(&self.argv)),
            "container": self.container,
            "detached": self.detached,
            "exit_code": self.exit_code,
            "signal": self.signal,
            "refused": self.refused,
            "started": self.started,
            "ended": self.ended,
            "wall_ms": self.wall_ms,
            "user_ms": self.user_ms,
            "system_ms": self.system_ms,
            "max_rss_kib": self.max_rss_kib,
            "timed_out": self.timed_out,
            "timeout_s": self.timeout_s,
            "limits": self.limits,
            "no_new_privs": self.no_new_privs,
            "confine": self.confine,
            "labels": self.labels,
            "degradations": self.degradations,
        });
        // T-1969: an added optional field; the schema id stays.
        if let Some(n) = self.oom_kills {
            j["oom_kills"] = n.into();
        }
        // T-2289: an added optional field, as `oom_kills`.
        if let Some(st) = &self.store {
            j["store"] = st.clone().into();
        }
        // T-2286: an added optional field, as `oom_kills`.
        if let Some(o) = &self.ownership {
            j["ownership"] = o.clone().into();
        }
        // T-1968: an added optional field, as `oom_kills`.
        if !self.tmpfs.is_empty() {
            j["tmpfs"] = self.tmpfs.clone().into();
        }
        // TODO/enter.md T-2113: an added optional field, as `oom_kills`:
        // the grade of the rung that ran, or of the guest and its NIC.
        if let Some(g) = self.isolation_grade() {
            j["isolation_grade"] = g.word().into();
        }
        // T-2112: an added optional field, as `oom_kills`.
        if let Some(v) = &self.vm {
            j["machine"] = serde_json::json!({
                "accel": v.accel,
                "kvm_backend": v.kvm_backend,
                "grade": v.grade,
            });
            if let Some(g) = v.guest_kvm {
                j["machine"]["guest_kvm"] = g.into();
            }
            // T-2290: an added optional field, as `oom_kills`.
            if !self.volumes.is_empty() {
                j["machine"]["volumes"] = self
                    .volumes
                    .iter()
                    .map(|(d, m)| serde_json::json!({"destination": d, "mode": m}))
                    .collect();
            }
        }
        j
    }

    /// TODO/enter.md T-2113: the `isolation_grade` of the run, from the
    /// guest of the machine tier and its NIC, else from the rung that ran.
    pub fn isolation_grade(&self) -> Option<podvm_probe::grade::Grade> {
        match &self.vm {
            Some(v) => podvm_probe::grade::of_guest(v.grade, v.nic),
            None => self.rung.as_deref().and_then(podvm_probe::grade::of_rung),
        }
    }

    /// Write the document to `path`: the one atomic replace of a file
    /// (`pod_core::files::replace`, TODO/deps.md T-2066). Its error names
    /// the step and the path.
    pub fn write(&self, path: &Path) -> Result<(), String> {
        use pod_core::files::{replace, Mode};
        let text = serde_json::to_string_pretty(&self.json()).map_err(|e| e.to_string())? + "\n";
        replace(path, text.as_bytes(), Mode::Exact(0o644))
            .map(drop)
            .map_err(|e| e.to_string())
    }
}

thread_local! {
    /// The PATH of `--report`, as the parser of `run` read it.
    static PATH: std::cell::RefCell<Option<PathBuf>> = const { std::cell::RefCell::new(None) };
}

/// The parser of `run` notes the PATH of `--report` when it reads the flag,
/// so that a run that a later word or a later step refuses still gets its
/// report. TODO/cli.md T-1801: only the parser decides which words are
/// podvm's; a word after the image is the payload's and is never read here.
pub(crate) fn note_path(p: &str) {
    PATH.with(|s| *s.borrow_mut() = Some(PathBuf::from(p)));
}

thread_local! {
    /// The image and the command of the payload, as the parse of `run` read
    /// them (TODO/cli.md T-1802).
    static PARSED: std::cell::RefCell<Option<(Option<String>, Vec<String>)>> =
        const { std::cell::RefCell::new(None) };
}

/// The parse of `run` notes the image and the command of the payload.
pub(crate) fn note_parsed(image: Option<String>, command: Vec<String>) {
    PARSED.with(|s| *s.borrow_mut() = Some((image, command)));
}

/// What the parse noted, once.
pub fn take_parsed() -> Option<(Option<String>, Vec<String>)> {
    PARSED.with(|s| s.borrow_mut().take())
}

/// A run of a guest tier (machine, incus), noted when its guest starts
/// (TODO/machine.md T-1803): the tier, the image and its digest, and the
/// timeout in seconds.
#[derive(Debug, Clone)]
pub struct Guest {
    pub tier: &'static str,
    pub image: String,
    pub digest: String,
    pub timeout_s: Option<u64>,
    /// The limits that the tier holds (TODO/machine.md T-1897: the keys
    /// of an incus instance), for `limits` of the report.
    pub limits: Vec<String>,
}

thread_local! {
    static GUEST: std::cell::RefCell<Option<Guest>> = const { std::cell::RefCell::new(None) };
}

/// A guest tier notes its run when the guest starts.
pub(crate) fn note_guest(g: Guest) {
    GUEST.with(|s| *s.borrow_mut() = Some(g));
}

/// What the guest tier noted, once.
pub fn take_guest() -> Option<Guest> {
    GUEST.with(|s| s.borrow_mut().take())
}

/// The accelerator of a guest of the machine tier, the module of its
/// `/dev/kvm` and its grade (TODO/machine.md T-2112: a PVM guest is
/// `pvm_vm`, never `hardware_vm`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Vm {
    pub accel: &'static str,
    pub kvm_backend: Option<&'static str>,
    pub grade: &'static str,
    /// The module of the `/dev/kvm` that the guest itself has: `kvm_pvm`
    /// on the pvm tier, after the guest's marker (T-2112).
    pub guest_kvm: Option<&'static str>,
    /// The NIC of the guest, for its `isolation_grade` (TODO/enter.md
    /// T-2113).
    pub nic: podvm_probe::grade::Nic,
}

thread_local! {
    static VM: std::cell::RefCell<Option<Vm>> = const { std::cell::RefCell::new(None) };
}

/// The machine tier notes its accelerator when the guest starts.
pub(crate) fn note_vm(v: Vm) {
    VM.with(|s| *s.borrow_mut() = Some(v));
}

thread_local! {
    static VOLUMES: std::cell::RefCell<Vec<(String, &'static str)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// The machine tier notes the mode of each `-v` when the guest starts
/// (TODO/machine.md T-2290): the guest path and the word of
/// `machine::guest::vol::Mode`.
pub(crate) fn note_volumes(v: Vec<(String, &'static str)>) {
    VOLUMES.with(|s| *s.borrow_mut() = v);
}

/// The PATH that the parser noted, once. A refusal before the parser read
/// the flag has none, and writes no report.
/// True where the parser noted `--report`: a tier then reads the facts that
/// cost a request (the OOM kills of an incus instance, T-1969).
pub(crate) fn wanted() -> bool {
    PATH.with(|s| s.borrow().is_some())
}

pub fn take_path() -> Option<PathBuf> {
    PATH.with(|s| s.borrow_mut().take())
}

/// TODO/supervise.md T-2201: the end of a detached run into its report,
/// with the OOM kills of the leaf that `run -d` left after the start.
pub fn finish_detached(path: &Path, c: &podvm_supervise::table::Container) -> Result<(), String> {
    podvm_supervise::report::finish(path, c, podvm_supervise::leaf::noted().as_deref(), None)
}

/// TODO/cli.md T-1825: the record of a detached run keeps the absolute
/// PATH of its report, which its launcher finishes from its own working
/// directory. The PATH stays for [`take_path`].
pub fn with_detached_path(
    mut h: podvm_supervise::table::Hardening,
    detach: bool,
) -> podvm_supervise::table::Hardening {
    if detach {
        h.report = PATH.with(|s| s.borrow().clone()).map(|p| {
            std::path::absolute(&p)
                .unwrap_or(p)
                .to_string_lossy()
                .into_owned()
        });
    }
    h
}

#[cfg(test)]
mod tests;
