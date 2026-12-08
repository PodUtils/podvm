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
    } else if opened {
        let why = match usize::try_from(n) {
            Ok(n) if n > 0 => String::from_utf8_lossy(&line[..n.min(PIPE_LINE)]).into_owned(),
            _ => "newuidmap and newgidmap did not write the maps".to_string(),
        };
        range::refused(uid, &why);
    }
    opened && (mapped || one_line(uid, gid))
}
