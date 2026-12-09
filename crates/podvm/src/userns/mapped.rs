//! TODO/probe.md T-1911: the namespaces with the subordinate range of the
//! caller. PodUtils/podvm#754: the maps are pod-hostprobe's
//! `Maps::of_range` ([`range::Plan`]), and a tool that refuses gives its
//! line back to this process.

use super::{_exit, close, fork, one_line, owners, pipe2, range, read, unshare, wait_for, write};

/// The most bytes of the line of a refused tool on the pipe of the helper.
const PIPE_LINE: usize = 512;

/// The namespaces with the range: a helper forked before the `unshare`
/// waits on a pipe, then runs `newuidmap` and `newgidmap` on this process
/// from outside. Where the tools fail, the one line of the caller, and
/// [`range::why_not`] gives the line of the refusal.
pub(super) fn with_range(p: &range::Plan, uid: u32, gid: u32, flags: i32) -> bool {
    let me = std::process::id() as i32;
    let mut ends = [-1i32; 2];
    // SAFETY: ends has room for two descriptors.
    if unsafe { pipe2(ends.as_mut_ptr(), 0o2000000) } != 0 {
        return false;
    }
    let (r, w) = (ends[0], ends[1]);
    // The line of a tool that refused, from the helper.
    let mut back = [-1i32; 2];
    // SAFETY: back has room for two descriptors.
    if unsafe { pipe2(back.as_mut_ptr(), 0o2000000) } != 0 {
        // SAFETY: both ends are open.
        unsafe {
            close(r);
            close(w);
        }
        return false;
    }
    // SAFETY: one thread; the child reads, runs the two tools, and exits.
    let helper = unsafe { fork() };
    if helper < 0 {
        // SAFETY: the four ends are open.
        unsafe {
            close(r);
            close(w);
            close(back[0]);
            close(back[1]);
        }
        return false;
    }
    if helper == 0 {
        let mut b = 0u8;
        // SAFETY: w and back[0] are the parent's ends; b lives for the read.
        let go = unsafe {
            close(w);
            close(back[0]);
            read(r, (&raw mut b).cast(), 1) == 1
        };
        // PodUtils/podvm#754: a tool that refuses the maps gives its line
        // on the pipe back, and the namespace maps one id.
        let code = match go.then(|| range::write_maps(p, me)) {
            Some(Ok(())) => 0,
            Some(Err(why)) => {
                // SAFETY: back is the helper's end; the bytes live for the write.
                unsafe { write(back[1], why.as_ptr().cast(), why.len().min(PIPE_LINE)) };
                1
            }
            None => 1,
        };
        // SAFETY: the end of the helper.
        unsafe { _exit(code) };
    }
    // SAFETY: r and back[1] are the helper's ends.
    unsafe {
        close(r);
        close(back[1]);
    }
    // SAFETY: one thread (the contract of the callers).
    let opened = unsafe { unshare(flags) } == 0;
    if opened {
        // SAFETY: w is open; one byte from a local.
        unsafe { write(w, [1u8].as_ptr().cast(), 1) };
    }
    // SAFETY: w is open; the helper sees EOF where nothing was written.
    unsafe { close(w) };
    let mapped = wait_for(helper) == 0;
    let mut line = [0u8; PIPE_LINE];
    // SAFETY: back[0] is open; the helper ended, so the read does not wait.
    let n = unsafe { read(back[0], line.as_mut_ptr().cast(), PIPE_LINE) };
    // SAFETY: back[0] is open.
    unsafe { close(back[0]) };
    if opened && mapped {
        owners::TOP.store(p.top(), std::sync::atomic::Ordering::Relaxed);
    }
    let refusal = (opened && !mapped).then(|| {
        let why = match usize::try_from(n) {
            Ok(n) if n > 0 => clean(&line[..n.min(PIPE_LINE)]),
            _ => "newuidmap and newgidmap did not write the maps".to_string(),
        };
        range::refused(uid, &why)
    });
    // TODO/probe.md T-2286: uid 0 takes no map of one id (`0 0 1` would
    // be host root again), and changes to uid 0 inside after its maps.
    let one = opened && !mapped && p.root().is_none() && one_line(uid, gid);
    let zero = match (opened && mapped, p.root()) {
        (true, Some(r)) => {
            let changed = range::become_zero();
            if changed.is_ok() {
                let _ = range::MAPPED.set(r);
            }
            changed
        }
        _ => Ok(()),
    };
    if let Err(why) = zero {
        eprintln!("podvm: {why}; the run of uid 0 with its range stops (TODO/probe.md T-2286)");
        // SAFETY: the end of this process; nothing of it is kept.
        unsafe { _exit(stop_code()) }
    }
    match after_maps(opened, mapped, one) {
        Outcome::Entered => true,
        Outcome::Refused => false,
        Outcome::Stop => {
            // The tools refused, and the map of one id did not go in: this
            // process cannot leave the namespace, so it stops with 125, the
            // exit code of a runtime error, as docker gives it. In the
            // child of a trial it exits with [`TRIAL_STOP`], and the trial
            // stops podvm with 125 (`super::trial`).
            let empty = |f: &str| std::fs::read_to_string(f).map_or(true, |m| m.trim().is_empty());
            let what = if empty("/proc/self/uid_map") && empty("/proc/self/gid_map") {
                "the user namespace has no map"
            } else {
                "the user namespace holds a part of its maps"
            };
            eprintln!(
                "podvm: {}; {what}, and the map of one id did not go in, so podvm stops",
                refusal.unwrap_or_default()
            );
            // SAFETY: the end of this process; nothing of it is kept.
            unsafe { _exit(stop_code()) }
        }
    }
}

/// The exit code of a stop: [`TRIAL_STOP`] in the child of a trial, else
/// 125.
fn stop_code() -> i32 {
    if IN_TRIAL.load(std::sync::atomic::Ordering::Relaxed) {
        TRIAL_STOP
    } else {
        125
    }
}

/// True in the child of a trial (`super::trial`).
pub(super) static IN_TRIAL: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// The exit code of the child of a trial that stopped: no other code of
/// that child is 99 (0, 1, 125 or 128 and more).
pub(super) const TRIAL_STOP: i32 = 99;

/// What the entry gives after the maps.
#[derive(Debug, PartialEq, Eq)]
enum Outcome {
    /// The namespace is open, with the range or with one id.
    Entered,
    /// No namespace opened: the caller goes on as before.
    Refused,
    /// The namespace opened and holds neither map: stop with 125.
    Stop,
}

/// [`Outcome`] of a namespace that `opened`, whose tools `mapped` it, or
/// where the map of one id went in (`one`).
fn after_maps(opened: bool, mapped: bool, one: bool) -> Outcome {
    match (opened, mapped, one) {
        (false, _, _) => Outcome::Refused,
        (true, true, _) | (true, false, true) => Outcome::Entered,
        (true, false, false) => Outcome::Stop,
    }
}

/// The text of a refusal of a tool as one line: each control byte (a
/// newline of a path too) becomes a space, and bytes that are not UTF-8 a
/// replacement character.
fn clean(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes)
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// PodUtils/podvm#754: one rule for each row: a namespace whose tools
/// refused one map and that takes no map of one id stops with one line
/// (1d45c203 went on, with no line); else it enters, or goes on as before.
/// A refusal is one line.
#[cfg(test)]
#[test]
fn a_half_refusal_stops_with_one_line() {
    let rows = [
        (true, true, false, Outcome::Entered),
        (true, false, true, Outcome::Entered),
        (true, false, false, Outcome::Stop),
        (false, false, false, Outcome::Refused),
        (false, true, true, Outcome::Refused),
    ];
    for (opened, mapped, one, want) in rows {
        assert_eq!(
            after_maps(opened, mapped, one),
            want,
            "{opened} {mapped} {one}"
        );
    }
    assert_eq!(clean(b"/a\nb refused\x00 \xff"), "/a b refused  \u{fffd}");
}
