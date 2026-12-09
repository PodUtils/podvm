//! TODO/machine.md T-2262: the watch of a run through the mailbox. A run
//! whose agent gives no sign of life after the firmware started the root
//! disk ([`podvm_windows::silence`]) ends early, and the evidence of the
//! run goes into `PODVM_WINDOWS_KEEP_FAILED`, in a directory for each
//! boot (`timeout-TOKEN-bootN`): the caller can boot the run a second time
//! ([`podvm_windows::silence::boot_again`]).
//!
//! The run itself is `pod_guest::run`, in a thread of its own. This thread
//! reads COM1, the mailbox, the size of the root disk and the CPU ticks of
//! the vCPU threads of the emulator each [`EVERY`]. A root disk that grows,
//! or vCPUs that do not spin, extend the bound: a boot that is slow is not
//! a stall ([`podvm_windows::silence::Life`]). At a silence it takes the
//! screen and a sample of the emulator, asks the emulator to quit through
//! QMP, kills it, and waits for the run: the run sees the end of the
//! emulator (`pod_guest::run` polls the child each 500 ms) and reads the
//! mailbox. A run that has no sign to wait for (the agent lives, or the
//! run ended) goes on with no watch.
//!
//! The wait for the run after the kill has a bound ([`JOIN_FOR`]). In
//! `pod_guest` `v0.90.0` the run waits only for the end of its own child,
//! so a run that does not end in that bound has a child that a SIGKILL
//! did not end (a process in the kernel). The thread of that run stays
//! ([`Stall::left`]): it holds no descriptor of the next boot, and the
//! next boot takes other paths (`run::moved`), so the QMP stop of that
//! thread at the bound of its run reaches no other emulator. It ends at
//! that bound, or with podvm.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::thread::JoinHandle;
use std::time::{Duration, Instant, SystemTime};

use podvm_windows::silence::{self, Life, Silence, Ticks, Watch};
use podvm_windows::{evidence, Outcome, Plan, Request};

/// The pause between two looks at COM1 and the mailbox.
const EVERY: Duration = Duration::from_millis(500);
/// The bytes of COM1 that a look reads: the lines of the firmware and of
/// the agent come first, and a larger log is no sign that the rule needs.
const SERIAL_MAX: u64 = 4 << 20;
/// The time that the emulator gets to quit before podvm kills it.
const QUIT_FOR: Duration = Duration::from_secs(15);
/// The time that the run gets to end after the kill of the emulator. The
/// run polls its child each 500 ms and reads the mailbox once, so 10 s is
/// a large margin (an estimate).
const JOIN_FOR: Duration = Duration::from_secs(10);
/// The time between the two samples of the emulator.
const SAMPLE_GAP: Duration = Duration::from_secs(2);
/// The span of the CPU ticks of the vCPU threads that a look reads for a
/// sign of life: long enough that one slow tick of the host does not
/// make a spinning vCPU look idle.
const SPAN: Duration = Duration::from_secs(4);
/// The name of the sample of the emulator in the evidence directory.
pub(super) const SAMPLE: &str = "qemu-sample.txt";

/// The end of a watched run.
pub(super) enum Ended {
    /// The run ended by itself: its outcome, or the text of its failure.
    Run(Result<Outcome, String>),
    /// The watch ended the boot, and the agent answered in the time of the
    /// stop: its outcome is the result of the run. The stall names the
    /// evidence that the watch kept.
    Late(Outcome, Stall),
    /// The watch ended the boot.
    Silent(Stall),
}

/// A boot that the watch ended.
pub(super) struct Stall {
    /// What the rule saw.
    pub(super) silence: Silence,
    /// A sign of the agent after the stop (a line on COM1 or a write to
    /// the mailbox): the agent started in the time of the stop.
    pub(super) sign: bool,
    /// The growth of the root disk in the boot, in bytes.
    pub(super) growth: u64,
    /// The end of the line: what the mailbox tells of the agent, and the
    /// evidence that was kept.
    pub(super) more: String,
    /// The run did not end within [`JOIN_FOR`] after the kill of the
    /// emulator: its thread stays, and the next boot takes other paths.
    pub(super) left: bool,
}

/// The pauses of a watch: [`EVERY`], [`QUIT_FOR`] and [`JOIN_FOR`]; a
/// test takes shorter ones.
#[derive(Clone, Copy)]
struct Pace {
    every: Duration,
    quit_for: Duration,
    join_for: Duration,
}

const PACE: Pace = Pace {
    every: EVERY,
    quit_for: QUIT_FOR,
    join_for: JOIN_FOR,
};

/// The parts of a watch that touch the host: the real one is [`Eye`], a
/// test gives a stand-in.
trait Host {
    /// One look: the serial log, a write to the mailbox, the signs of
    /// life of the emulator.
    fn look(&mut self) -> (Vec<u8>, bool, Life);
    /// The evidence before the stop, while the emulator runs.
    fn before_stop(&mut self);
    /// One request to the emulator to quit.
    fn quit(&mut self);
    /// The kill of the emulator.
    fn kill(&mut self);
    /// The stall after the stop; `left`: the run did not end.
    fn stall(&mut self, silence: Silence, left: bool) -> Stall;
}

/// The result of a run thread.
type Run = podvm_windows::Result<Outcome>;

/// Run `request` on `plan`, and end it where the agent gives no sign
/// within `bound` after the start of the root disk. `None` runs with no
/// watch. `boot` is the count of this boot in the run (1 for the first):
/// it names the directory of the evidence.
pub(super) fn run(plan: &Plan, request: &Request, bound: Option<Duration>, boot: u32) -> Ended {
    let Some(bound) = bound else {
        return Ended::Run(podvm_windows::run(plan, request).map_err(|e| e.to_string()));
    };
    let mut eye = Eye::new(plan, request, boot);
    // The thread owns its copies: a run that does not end after the kill
    // stays, and the watch does not wait for it ([`JOIN_FOR`]).
    let (p, r) = (plan.clone(), request.clone());
    let handle = match std::thread::Builder::new()
        .name("podvm-run".to_string())
        .spawn(move || podvm_windows::run(&p, &r))
    {
        Ok(h) => h,
        Err(e) => return Ended::Run(Err(format!("the thread of the run did not start: {e}"))),
    };
    watch(&mut eye, handle, bound, PACE)
}

/// The result of a run that ended.
fn join(h: JoinHandle<Run>) -> Result<Outcome, String> {
    match h.join() {
        Ok(r) => r.map_err(|e| e.to_string()),
        Err(_) => Err("the thread of the run ended with a panic".to_string()),
    }
}

/// The loop of the watch over the run `run`.
fn watch(host: &mut impl Host, run: JoinHandle<Run>, bound: Duration, pace: Pace) -> Ended {
    let start = Instant::now();
    let mut state = Watch::Firmware;
    loop {
        if run.is_finished() {
            return Ended::Run(join(run));
        }
        let (serial, written, life) = host.look();
        match silence::silence_step(state, start.elapsed(), &serial, written, life, bound) {
            Ok(Watch::Alive) => return Ended::Run(join(run)),
            Ok(w) => state = w,
            Err(s) => return stop(host, run, s, pace),
        }
        std::thread::sleep(pace.every);
    }
}

/// The end of a boot that the rule called silent: the evidence, QMP
/// `quit` again each pause for [`QUIT_FOR`] while the run goes on (QEMU
/// serves one QMP client at a time, and another client, a screen watcher
/// of a test, can hold the socket), then the kill, then a wait of at most
/// [`JOIN_FOR`] for the run.
fn stop(host: &mut impl Host, run: JoinHandle<Run>, s: Silence, pace: Pace) -> Ended {
    host.before_stop();
    let t = Instant::now();
    while !run.is_finished() && t.elapsed() < pace.quit_for {
        host.quit();
        std::thread::sleep(pace.every);
    }
    if !run.is_finished() {
        host.kill();
    }
    let t = Instant::now();
    let step = pace.every.min(Duration::from_millis(100));
    while !run.is_finished() && t.elapsed() < pace.join_for {
        std::thread::sleep(step);
    }
    if !run.is_finished() {
        // The handle goes: the thread stays, detached (the module note).
        drop(run);
        return Ended::Silent(host.stall(s, true));
    }
    // The agent can answer in the time of the stop: its result is the
    // result of the run.
    match join(run) {
        Ok(o) => Ended::Late(o, host.stall(s, false)),
        Err(_) => Ended::Silent(host.stall(s, false)),
    }
}

/// The host of a real run: the files of the plan, the threads of the
/// emulator, QMP and the kill.
struct Eye<'a> {
    plan: &'a Plan,
    request: &'a Request,
    boot: u32,
    /// The mailbox and the root disk as the host wrote them.
    mailbox0: Option<(u64, SystemTime)>,
    root0: u64,
    /// The size of the root disk at the last look.
    root_last: u64,
    /// The CPU ticks of the vCPU threads at each look of the last
    /// [`SPAN`], oldest first.
    ticks: VecDeque<(Instant, Vec<Ticks>)>,
    kept: Option<Kept>,
}

impl<'a> Eye<'a> {
    fn new(plan: &'a Plan, request: &'a Request, boot: u32) -> Eye<'a> {
        let root0 = size(&plan.root);
        Eye {
            plan,
            request,
            boot,
            mailbox0: stamp(&plan.mailbox),
            root0,
            root_last: root0,
            ticks: VecDeque::new(),
            kept: None,
        }
    }

    /// Whether a vCPU spins over the last [`SPAN`]: the ticks now against
    /// the oldest look in the span; `None` with less than half a span.
    fn vcpus(&mut self) -> Option<bool> {
        let now = Instant::now();
        let pids = super::stop::children_of(podvm_probe::sys::getpid());
        let sample: Vec<Ticks> = pids.iter().flat_map(|p| threads(*p)).collect();
        while self
            .ticks
            .get(1)
            .is_some_and(|(at, _)| now.duration_since(*at) >= SPAN)
        {
            self.ticks.pop_front();
        }
        let out = self.ticks.front().and_then(|(at, before)| {
            let span = now.duration_since(*at);
            (span >= SPAN / 2)
                .then(|| silence::pinned(before, &sample, span, silence::USER_HZ))
                .flatten()
        });
        self.ticks.push_back((now, sample));
        out
    }
}

impl Host for Eye<'_> {
    fn look(&mut self) -> (Vec<u8>, bool, Life) {
        let serial = read_capped(&self.plan.serial);
        let written = stamp(&self.plan.mailbox) != self.mailbox0;
        let root = size(&self.plan.root);
        let life = Life {
            disk_grew: root > self.root_last,
            vcpu_pinned: self.vcpus(),
        };
        self.root_last = self.root_last.max(root);
        (serial, written, life)
    }

    fn before_stop(&mut self) {
        self.kept = Some(Kept::before_stop(self.plan, &self.request.token, self.boot));
    }

    fn quit(&mut self) {
        podvm_windows::stop(self.plan);
    }

    fn kill(&mut self) {
        super::stop::kill_children_of(podvm_probe::sys::getpid(), None);
    }

    fn stall(&mut self, silence: Silence, left: bool) -> Stall {
        let sign = podvm_windows::serial::agent_wrote(&read_capped(&self.plan.serial))
            || stamp(&self.plan.mailbox) != self.mailbox0;
        let mut more = more(self.plan, self.request, self.kept.take());
        if left {
            more.push_str(&format!(
                "; the run of this boot did not end {}s after the kill of the emulator: its \
                 thread stays until the bound of the run, and a next boot takes other paths",
                JOIN_FOR.as_secs()
            ));
        }
        Stall {
            silence,
            sign,
            growth: size(&self.plan.root).saturating_sub(self.root0),
            more,
            left,
        }
    }
}

/// The end of the line of a boot that the watch ended: what the mailbox
/// tells of the agent, and the evidence that was kept.
fn more(plan: &Plan, request: &Request, before: Option<Kept>) -> String {
    let mut text = String::new();
    match std::fs::read(&plan.mailbox)
        .ok()
        .and_then(podvm_windows::Fat16::from_image)
    {
        Some(m) => text.push_str(&format!("; {}", evidence::seen(&m, &request.token))),
        None => text.push_str(&format!(
            "; {} does not read as a mailbox",
            plan.mailbox.display()
        )),
    }
    if let Some(k) = before {
        text.push_str(&k.after_stop(plan));
    }
    text
}

/// The evidence of a run that the watch ended, in
/// `PODVM_WINDOWS_KEEP_FAILED/timeout-TOKEN-bootN` (beside the directory
/// `timeout-TOKEN` of `pod_guest::evidence`, which a run that reaches its
/// own bound fills): the files kept and the steps that failed.
struct Kept {
    dir: Option<PathBuf>,
    kept: Vec<String>,
    lost: Vec<String>,
}

impl Kept {
    /// The screen and the sample of the emulator, while it runs. Nothing
    /// where the variable is not set.
    fn before_stop(plan: &Plan, token: &str, boot: u32) -> Kept {
        let mut k = Kept {
            dir: None,
            kept: Vec::new(),
            lost: Vec::new(),
        };
        let Some(root) = std::env::var_os(podvm_windows::KEEP_FAILED).map(PathBuf::from) else {
            return k;
        };
        let dir = evidence::dir(&root, &boot_token(token, boot));
        if let Err(e) = std::fs::create_dir_all(&dir) {
            k.lost.push(format!("no evidence: {}: {e}", dir.display()));
            return k;
        }
        let file = dir.join(evidence::SCREEN);
        let shot = podvm_windows::qmp::Monitor::connect(&plan.monitor, Duration::from_secs(5))
            .and_then(|mut m| m.screendump(&file));
        match shot {
            Ok(()) => k.kept.push(evidence::SCREEN.to_string()),
            Err(e) => k.lost.push(format!("no screen: {}", e.chain())),
        }
        match std::fs::write(dir.join(SAMPLE), sample_children()) {
            Ok(()) => k.kept.push(SAMPLE.to_string()),
            Err(e) => k.lost.push(format!("no {SAMPLE}: {e}")),
        }
        k.dir = Some(dir);
        k
    }

    /// The copies of COM1 (raw, with its escapes), of the error stream of
    /// the emulator and of the mailbox, after the stop; the text for the
    /// line.
    fn after_stop(mut self, plan: &Plan) -> String {
        let Some(dir) = self.dir.take() else {
            return self.lost.iter().map(|l| format!("; {l}")).collect();
        };
        let log = podvm_windows::scratch_of(plan).map(|d| d.join(evidence::EMULATOR));
        let copies = [
            (Some(plan.serial.clone()), evidence::SERIAL),
            (log, evidence::EMULATOR),
            (Some(plan.mailbox.clone()), evidence::MAILBOX),
        ];
        for (from, name) in copies {
            let Some(from) = from else { continue };
            match std::fs::copy(&from, dir.join(name)) {
                Ok(_) => self.kept.push(name.to_string()),
                Err(e) => self
                    .lost
                    .push(format!("no {name}: {}: {e}", from.display())),
            }
        }
        let mut text = format!(
            "; the evidence is in {}: {}",
            dir.display(),
            self.kept.join(", ")
        );
        for l in &self.lost {
            text.push_str(&format!("; {l}"));
        }
        text
    }
}

/// The token that names the directory of the evidence of boot `boot` of
/// the run of `token`: one directory for each boot.
pub(super) fn boot_token(token: &str, boot: u32) -> String {
    format!("{token}-boot{boot}")
}

/// The length and the time of the last change of `path`, or `None`.
fn stamp(path: &Path) -> Option<(u64, SystemTime)> {
    let m = std::fs::metadata(path).ok()?;
    Some((m.len(), m.modified().ok()?))
}

/// The bytes of the file `path` on the host, or 0.
fn size(path: &Path) -> u64 {
    std::fs::metadata(path).map(|m| m.len()).unwrap_or(0)
}

/// The first [`SERIAL_MAX`] bytes of `path`, or none.
fn read_capped(path: &Path) -> Vec<u8> {
    use std::io::Read;
    let mut out = Vec::new();
    if let Ok(f) = std::fs::File::open(path) {
        let _ = f.take(SERIAL_MAX).read_to_end(&mut out);
    }
    out
}

/// Two samples of each child of podvm (the emulator), [`SAMPLE_GAP`]
/// apart: the CPU ticks of each thread (a vCPU thread of QEMU is named
/// `CPU N/KVM`) and the I/O counts of the process. A busy vCPU with no
/// I/O is a guest that spins; an idle one waits.
fn sample_children() -> String {
    let pids = super::stop::children_of(podvm_probe::sys::getpid());
    if pids.is_empty() {
        return "no child of podvm\n".to_string();
    }
    let first: Vec<_> = pids.iter().map(|p| (*p, threads(*p), io(*p))).collect();
    std::thread::sleep(SAMPLE_GAP);
    let mut out = String::new();
    for (pid, before, io0) in first {
        let comm = stat_of(&format!("/proc/{pid}/stat")).map(|s| s.0);
        out.push_str(&format!(
            "pid {pid} {}; CPU ticks in {}s:\n",
            comm.as_deref().unwrap_or("-"),
            SAMPLE_GAP.as_secs()
        ));
        for (tid, name, t1) in threads(pid) {
            let t0 = before.iter().find(|b| b.0 == tid).map(|b| b.2);
            let delta = t0.map_or("-".to_string(), |t0| t1.saturating_sub(t0).to_string());
            out.push_str(&format!("  thread {tid} {name:?}: {t1} ticks, +{delta}\n"));
        }
        out.push_str(&format!("  io before: {io0}\n  io after:  {}\n", io(pid)));
    }
    out
}

/// The threads of `pid`: the id, the name and the CPU ticks of each.
fn threads(pid: i64) -> Vec<(i64, String, u64)> {
    let Ok(dir) = std::fs::read_dir(format!("/proc/{pid}/task")) else {
        return Vec::new();
    };
    let mut out: Vec<_> = dir
        .flatten()
        .filter_map(|e| {
            let tid = e.file_name().to_str()?.parse::<i64>().ok()?;
            let (name, ticks) = stat_of(&format!("/proc/{pid}/task/{tid}/stat"))?;
            Some((tid, name, ticks))
        })
        .collect();
    out.sort();
    out
}

/// The name and the user and system CPU ticks of a `stat` file: the name
/// is in parentheses and can hold a space or a parenthesis.
fn stat_of(path: &str) -> Option<(String, u64)> {
    let stat = std::fs::read_to_string(path).ok()?;
    let (open, close) = (stat.find('(')?, stat.rfind(')')?);
    let name = stat.get(open + 1..close)?.to_string();
    let f: Vec<&str> = stat.get(close + 1..)?.split_whitespace().collect();
    let user: u64 = f.get(11)?.parse().ok()?;
    let system: u64 = f.get(12)?.parse().ok()?;
    Some((name, user.saturating_add(system)))
}

/// The read and write counts of `pid` (`/proc/PID/io`) on one line.
fn io(pid: i64) -> String {
    std::fs::read_to_string(format!("/proc/{pid}/io"))
        .map(|t| {
            t.lines()
                .filter(|l| {
                    ["rchar", "wchar", "read_bytes", "write_bytes"]
                        .iter()
                        .any(|k| l.starts_with(k))
                })
                .collect::<Vec<_>>()
                .join(" ")
        })
        .unwrap_or_else(|e| format!("- ({e})"))
}

#[cfg(test)]
mod tests;
