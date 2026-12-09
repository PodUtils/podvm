//! TODO/machine.md T-2262: the evidence of a boot of a run that the watch
//! ended, or that a signal ended, in `PODVM_WINDOWS_KEEP_FAILED`.
//!
//! `kvm.yml` run 48262945939 kept the screen, COM1, the error stream of
//! the emulator and the mailbox of a boot whose firmware did not find the
//! root disk. Those files did not tell why: the copy of the UEFI variable
//! store and the overlay of the root disk (its header names the base) are
//! now kept too.

use std::path::{Path, PathBuf};
use std::time::Duration;

use podvm_windows::{evidence, Plan};

/// The name of the sample of the emulator in the evidence directory.
pub(in crate::windows) const SAMPLE: &str = "qemu-sample.txt";
/// The name of the copy of the UEFI variable store of the boot.
pub(in crate::windows) const VARS: &str = "vars.fd";
/// The name of the copy of the overlay of the root disk.
pub(in crate::windows) const ROOT: &str = "root.qcow2";
/// The largest overlay of the root disk that the evidence keeps: a boot
/// that stalled in the firmware wrote nothing to it (some 200 KiB of
/// qcow2 metadata), and a boot of Windows writes hundreds of MiB.
const ROOT_MAX: u64 = 64 << 20;
/// The time between the two samples of the emulator.
const SAMPLE_GAP: Duration = Duration::from_secs(2);

/// The evidence of a run that the watch ended, in
/// `PODVM_WINDOWS_KEEP_FAILED/timeout-TOKEN-bootN` (beside the directory
/// `timeout-TOKEN` of `pod_guest::evidence`, which a run that reaches its
/// own bound fills): the files kept and the steps that failed.
pub(super) struct Kept {
    dir: Option<PathBuf>,
    kept: Vec<String>,
    lost: Vec<String>,
}

impl Kept {
    /// The screen and the sample of the emulator, while it runs. Nothing
    /// where the variable is not set.
    pub(super) fn before_stop(plan: &Plan, token: &str, boot: u32) -> Kept {
        let mut k = Kept {
            dir: None,
            kept: Vec::new(),
            lost: Vec::new(),
        };
        let Some(root) = std::env::var_os(podvm_windows::KEEP_FAILED).map(PathBuf::from) else {
            return k;
        };
        let dir = evidence::dir(&root, &super::boot_token(token, boot));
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

    /// The copies of the files of the boot after the stop ([`copy_files`]);
    /// the text for the line.
    pub(super) fn after_stop(mut self, plan: &Plan) -> String {
        let Some(dir) = self.dir.take() else {
            return self.lost.iter().map(|l| format!("; {l}")).collect();
        };
        copy_files(plan, &dir, &mut self.kept, &mut self.lost);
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

/// Copy the files of the boot of `plan` into `dir`: COM1 (raw, with its
/// escapes), the error stream of the emulator, the mailbox, the UEFI
/// variable store and the overlay of the root disk (at most [`ROOT_MAX`]).
/// Each name copied goes to `kept`, each failure to `lost`.
fn copy_files(plan: &Plan, dir: &Path, kept: &mut Vec<String>, lost: &mut Vec<String>) {
    let log = podvm_windows::scratch_of(plan).map(|d| d.join(evidence::EMULATOR));
    let root_len = std::fs::metadata(&plan.root).map(|m| m.len()).unwrap_or(0);
    let root = if root_len <= ROOT_MAX {
        Some(plan.root.clone())
    } else {
        lost.push(format!(
            "no {ROOT}: {} MiB is more than {} MiB",
            root_len >> 20,
            ROOT_MAX >> 20
        ));
        None
    };
    let copies = [
        (Some(plan.serial.clone()), evidence::SERIAL),
        (log, evidence::EMULATOR),
        (Some(plan.mailbox.clone()), evidence::MAILBOX),
        (Some(plan.firmware_vars.clone()), VARS),
        (root, ROOT),
    ];
    for (from, name) in copies {
        let Some(from) = from else { continue };
        match std::fs::copy(&from, dir.join(name)) {
            Ok(_) => kept.push(name.to_string()),
            Err(e) => lost.push(format!("no {name}: {}: {e}", from.display())),
        }
    }
}

/// TODO/machine.md T-2262: the evidence of boot `boot` of the run of
/// `token` that the signal `signal` (its name) ended, in
/// `PODVM_WINDOWS_KEEP_FAILED/signal-TOKEN-bootN`, before the run removes
/// its directories: the line, or `None` where the variable is not set.
/// The emulator ended at the signal (`super::super::stop`), so no screen
/// and no sample are taken.
pub(in crate::windows) fn on_signal(
    plan: &Plan,
    token: &str,
    boot: u32,
    signal: &str,
) -> Option<String> {
    let root = std::env::var_os(podvm_windows::KEEP_FAILED).map(PathBuf::from)?;
    Some(signal_evidence(&root, plan, token, boot, signal))
}

/// [`on_signal`] into `root`.
pub(super) fn signal_evidence(
    root: &Path,
    plan: &Plan,
    token: &str,
    boot: u32,
    signal: &str,
) -> String {
    // `evidence::dir` makes the name safe and gives it the word `timeout`.
    let name = evidence::dir(Path::new(""), &super::boot_token(token, boot));
    let name = name.to_string_lossy().replacen("timeout-", "signal-", 1);
    let dir = root.join(name);
    if let Err(e) = std::fs::create_dir_all(&dir) {
        return format!(
            "{signal} came, and no evidence was kept: {}: {e}",
            dir.display()
        );
    }
    let (mut kept, mut lost) = (Vec::new(), Vec::new());
    copy_files(plan, &dir, &mut kept, &mut lost);
    let mut text = format!(
        "{signal} came; the evidence of boot {boot} is in {}: {}; no screen: the emulator \
         ended at the signal",
        dir.display(),
        kept.join(", ")
    );
    for l in &lost {
        text.push_str(&format!("; {l}"));
    }
    text
}

/// Two samples of each child of podvm (the emulator), [`SAMPLE_GAP`]
/// apart: the CPU ticks of each thread (a vCPU thread of QEMU is named
/// `CPU N/KVM`) and the I/O counts of the process. A busy vCPU with no
/// I/O is a guest that spins; an idle one waits.
fn sample_children() -> String {
    let pids = super::super::stop::children_of(podvm_probe::sys::getpid());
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
pub(super) fn threads(pid: i64) -> Vec<(i64, String, u64)> {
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
