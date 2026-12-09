//! One boot, one command, and the guest's own exit code.
//! `TODO/milestones.md` T-1112.

use std::time::Duration;

use podvm_image::error::{EXIT_FLAG_ERROR, EXIT_RUNTIME_ERROR};
use podvm_windows::{Plan, Request};

use super::args::{Args, USAGE};
use super::{plan, resolve_image};

/// The default wait for a boot that has to reach the mailbox, run one line
/// and power itself off. Measured at 28 s on a warm overlay under `tcg`, so
/// the margin is for a cold boot and a slow command rather than for luck.
pub(crate) const DEFAULT_TIMEOUT: u64 = 600;

/// `podvm windows run`, and the guest half of `podvm run`.
///
/// ⛔ **The exit status is the guest's, and a timeout is never a zero.** A
/// guest that ran the command reports its own status; `0..=124` passes
/// through, because that is the range docker reserves for a container's own
/// status. A guest status of 125 or more cannot be passed through without
/// reading as podvm itself failing, so it is capped and named out loud
/// rather than silently remapped.
///
/// ⚠ **`RLIMIT_FSIZE` does not gate this, and saying why matters.** The
/// Linux tiers hit that ceiling with a guest memory backing file
/// (`TODO/machine.md` T-1305); here QEMU's guest memory is anonymous and the
/// overlay is sparse, so the only file that must fit is the base image the
/// caller already has, and the ceiling binds where a file really is written
///, in [`super::setup::fetch`], whose download is one.
pub(crate) fn run(verb: &str, a: &Args) -> i32 {
    let image = match resolve_image(a.image.as_deref()) {
        Ok(p) => p,
        Err(c) => return c,
    };
    if !image.is_file() {
        eprintln!("podvm {verb}: {} is not a file\n{USAGE}", image.display());
        return EXIT_FLAG_ERROR;
    }
    let mut plan = match plan::build(a) {
        Ok(p) => p,
        Err(c) => return c,
    };
    // TODO/machine.md T-2262: the time in which the agent must give a sign
    // after the firmware starts the root disk; 0 turns the watch off.
    let silence = match crate::number::env(verb, &crate::number::RUN_SILENCE) {
        Ok(Some(0)) => None,
        Ok(Some(s)) => Some(Duration::from_secs(s)),
        Ok(None) => Some(podvm_windows::silence::silence_after(plan.accel)),
        Err(c) => return c,
    };
    // TODO/machine.md T-2262: the boots after the first that a silence
    // can take; 0 turns them off.
    let retries = match crate::number::env(verb, &crate::number::RUN_RETRY) {
        Ok(Some(n)) => u32::try_from(n).unwrap_or(u32::MAX),
        Ok(None) => podvm_windows::silence::RETRIES,
        Err(c) => return c,
    };
    // TODO/machine.md T-1932: the overlay of the run grows with each write
    // of the guest, so it goes into the store, not into the runtime
    // directory, a small tmpfs on many hosts (as the root disk of an
    // install, T-1867).
    let work = match super::install_dir::WorkDir::run() {
        Ok(w) => w,
        Err(e) => {
            eprintln!("podvm {verb}: {e}");
            podvm_windows::cleanup(&plan);
            return EXIT_RUNTIME_ERROR;
        }
    };
    plan.root = work.0.join("root.qcow2");
    // Backstops every explicit cleanup below: a panic past staging still
    // removes the per-run directory on unwind.
    let _run_guard = podvm_windows::RunGuard::arm(&plan);
    let command = if a.command.trim().is_empty() {
        "ver".to_string()
    } else {
        a.command.clone()
    };
    let token = match podvm_windows::agent::nonce() {
        Ok(t) => t,
        Err(e) => {
            eprintln!("podvm {verb}: {e}");
            podvm_windows::cleanup(&plan);
            return EXIT_RUNTIME_ERROR;
        }
    };
    let request = Request {
        command,
        token,
        // 0 is refused at the flag surface; the default still applies where
        // the flag is absent.
        timeout: super::request_timeout(a.timeout, DEFAULT_TIMEOUT),
        // One command, then the guest shuts down (podcrates `v0.45.0`).
        mode: Default::default(),
    };
    report(&plan, &request, &image);
    // ⭐ The per-run directory is about a hundred megabytes and is not the
    // caller's to remember: it goes unless `PODVM_WINDOWS_KEEP` says this
    // is the run somebody needs to look at.
    let kept = std::env::var_os("PODVM_WINDOWS_KEEP").is_some();
    let dir = plan.root.parent().map(|d| d.to_path_buf());
    // ⚠ The mailbox carries the agent text as well as the command, so the
    // volume a run is read back from is self-describing: an operator who
    // dumps it sees the exact agent that was installed, not a stale copy.
    if let Err(e) = podvm_windows::stage(
        &plan::qemu_img(),
        &image,
        &plan,
        podvm_windows::agent::AGENT_CMD,
        &request,
    ) {
        eprintln!("podvm {verb}: {e}");
        podvm_windows::cleanup(&plan);
        return EXIT_RUNTIME_ERROR;
    }
    // TODO/enter.md T-1953 (PodUtils/podvm#566): a signal ends the emulator,
    // then the run directory, then podvm with the signal.
    let stop = super::stop::Stop::arm(verb);
    let watch = Watched {
        silence,
        retries,
        verbose: a.verbose,
    };
    let run = boots(verb, &plan, &request, &image, &watch, &stop);
    if let Some(signo) = stop.signal() {
        after(&plan, kept, dir.as_deref());
        drop(work); // the end of podvm runs no destructor: the root disk goes now
        stop.end(signo);
    }
    match run {
        Ok(out) => {
            use std::io::Write;
            let _ = std::io::stdout().write_all(&out.stdout);
            let _ = std::io::stdout().flush();
            let _ = std::io::stderr().write_all(&out.stderr);
            after(&plan, kept, dir.as_deref());
            match podvm_windows::cap_status(out.code) {
                Some(c) => c,
                None => {
                    eprintln!(
                        "podvm {verb}: the guest exited {}, which is outside docker's \
                         0-124 range, so podvm reports {EXIT_RUNTIME_ERROR}",
                        out.code
                    );
                    EXIT_RUNTIME_ERROR
                }
            }
        }
        Err(e) => {
            if !e.is_empty() {
                eprintln!("podvm {verb}: {e}");
            }
            after(&plan, kept, dir.as_deref());
            EXIT_RUNTIME_ERROR
        }
    }
}

/// TODO/machine.md T-2262: the settings of the watch of a run.
pub(super) struct Watched {
    /// The bound of a silence; `None` turns the watch off.
    pub(super) silence: Option<Duration>,
    /// The boots after the first that a silence can take.
    pub(super) retries: u32,
    /// `--verbose` of `podvm run`: a line where the watch stopped a boot
    /// whose agent then answered.
    pub(super) verbose: bool,
}

/// TODO/machine.md T-2262: the boots of one run. A boot that the watch
/// ended with no sign of the agent did not run the command, so the run
/// boots again, at most `retries` times
/// ([`podvm_windows::silence::boot_again`]), on a new overlay, a new
/// mailbox and a new copy of the variable store. A signal, or any sign of
/// the agent, ends the run; after a signal, `PODVM_WINDOWS_KEEP_FAILED`
/// keeps the files of the boot (`signal-TOKEN-bootN`). The line of a last
/// stall names each stall.
fn boots(
    verb: &str,
    plan: &Plan,
    request: &Request,
    image: &std::path::Path,
    w: &Watched,
    stop: &super::stop::Stop,
) -> Result<podvm_windows::Outcome, String> {
    use podvm_windows::silence::{boot_again, retry_line, silence_line, BootEnd};
    let mut first = None;
    let mut boot = 1u32;
    let mut this = plan.clone();
    loop {
        let ended = super::run_watch::run(&this, request, w.silence, boot);
        // TODO/machine.md T-2262: the signal watcher killed the emulator,
        // and the run reaped it; the files of the boot go into the
        // evidence before the run removes its directories.
        if let Some(signo) = stop.signal() {
            let name = crate::machine::guest::signals::name(signo).unwrap_or("a signal");
            if let Some(line) = super::run_watch::on_signal(&this, &request.token, boot, name) {
                eprintln!("podvm {verb}: {line}");
            }
        }
        let stall = match ended {
            super::run_watch::Ended::Run(r) => return r,
            super::run_watch::Ended::Late(out, stall) => {
                if w.verbose {
                    eprintln!("podvm {verb}: {}{}", late_line(&stall), stall.more);
                }
                return Ok(out);
            }
            super::run_watch::Ended::Silent(stall) => stall,
        };
        let end = if stop.signal().is_some() {
            BootEnd::Other
        } else {
            BootEnd::Silence
        };
        if first.is_none() && boot_again(end, stall.sign, boot, w.retries) {
            eprintln!("podvm {verb}: {}{}", retry_line(&stall.silence), stall.more);
            // A run thread that stays holds the paths of its boot.
            if stall.left {
                this = moved(plan, boot + 1);
            }
            if let Err(e) = restage(&this, request, image) {
                eprintln!(
                    "podvm {verb}: {}{}",
                    silence_line(&stall.silence, stall.growth, None),
                    stall.more
                );
                return Err(format!("the second boot could not start: {e}"));
            }
            first = Some(stall.silence);
            boot += 1;
            continue;
        }
        let mut line = silence_line(&stall.silence, stall.growth, first.as_ref());
        if stall.sign {
            line.push_str(
                "; the agent wrote in the time of the stop, so podvm does not boot again",
            );
        }
        eprintln!("podvm {verb}: {line}{}", stall.more);
        return Err(String::new());
    }
}

/// TODO/machine.md T-2262: the `--verbose` line of a boot that the watch
/// stopped and whose agent answered in the time of the stop: it explains
/// the evidence directory of a run that passed.
fn late_line(stall: &super::run_watch::Stall) -> String {
    let s = &stall.silence;
    format!(
        "the watch stopped the boot {} after the firmware started it (no sign of the agent), \
         and the agent answered in the time of the stop: the result is the guest's",
        podvm_windows::install::elapsed(s.idle)
    )
}

/// TODO/machine.md T-2262: the plan of boot `boot` where the run thread
/// of the boot before stays ([`super::run_watch::Stall::left`]): the same
/// plan with other paths for the mailbox, the QMP socket, the variable
/// store, the serial log and the overlay (`NAME-bootN.EXT`), in the same
/// directories. The thread that stays then reaches no file and no socket
/// of this boot.
pub(super) fn moved(plan: &Plan, boot: u32) -> Plan {
    let other = |p: &std::path::Path| {
        let stem = p
            .file_stem()
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let name = match p.extension() {
            Some(e) => format!("{stem}-boot{boot}.{}", e.to_string_lossy()),
            None => format!("{stem}-boot{boot}"),
        };
        p.with_file_name(name)
    };
    let mut next = plan.clone();
    next.mailbox = other(&plan.mailbox);
    next.monitor = other(&plan.monitor);
    next.firmware_vars = other(&plan.firmware_vars);
    next.serial = other(&plan.serial);
    next.root = other(&plan.root);
    next
}

/// Stage a run again for its next boot: a new copy of the UEFI variable
/// store, no serial log of the boot before, and a new mailbox and overlay
/// ([`podvm_windows::stage`] removes the old overlay and the socket).
fn restage(plan: &Plan, request: &Request, image: &std::path::Path) -> Result<(), String> {
    let (_, vars) = super::plan::firmware();
    std::fs::copy(&vars, &plan.firmware_vars).map_err(|e| {
        format!(
            "{} to {}: {e}",
            vars.display(),
            plan.firmware_vars.display()
        )
    })?;
    match std::fs::remove_file(&plan.serial) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(format!("{}: {e}", plan.serial.display())),
    }
    podvm_windows::stage(
        &plan::qemu_img(),
        image,
        plan,
        podvm_windows::agent::AGENT_CMD,
        request,
    )
    .map(drop)
    .map_err(|e| e.to_string())
}

/// Remove the run's directory, or say where it was kept.
///
/// ⚠ Named after every exit, not only the good one: the run that needs
/// looking at is the one that failed, and a directory that survives a
/// failure by accident is how a hundred megabytes per attempt accumulates.
fn after(plan: &Plan, kept: bool, dir: Option<&std::path::Path>) {
    podvm_windows::cleanup(plan);
    if kept && let Some(d) = dir {
        eprintln!("podvm windows: kept {} (PODVM_WINDOWS_KEEP)", d.display());
    }
}

/// One line of what was asked and where, before the boot.
///
/// ⚠ On stderr, so the guest's own stdout is never mixed with ours: a
/// caller who pipes the command's output has to get the command's output.
fn report(plan: &Plan, request: &Request, image: &std::path::Path) {
    eprintln!(
        "podvm windows: {} {} {:?} over {}, {} MiB x{} cpu, token {}",
        plan.accel.word(),
        plan.accel.cpu(),
        request.command,
        image.display(),
        plan.memory_mib,
        plan.cpus,
        request.token
    );
}
