//! TODO/enter.md T-2195: a child bounded by a signal, as `timeout` of
//! coreutils bounds it, for the probe's verb `bound MODE`. Raw calls of
//! x86_64; the verb is of x86_64, as Syscall User Dispatch is.

use std::sync::atomic::{AtomicI64, Ordering};

unsafe extern "C" {
    fn syscall(n: i64, ...) -> i64;
    fn _exit(c: i32) -> !;
}

const SIGALRM: i64 = 14;
const SIGTERM: i64 = 15;
const SIGCHLD: i64 = 17;
const HELD: u64 = (1 << (SIGALRM - 1)) | (1 << (SIGCHLD - 1));
static CHILD: AtomicI64 = AtomicI64::new(0);

/// A handler of SIGCHLD, as `timeout` has: with the default action the
/// kernel drops the signal, and the wait goes on.
extern "C" fn on_chld(_: i32) {}

extern "C" fn on_alrm(_: i32) {
    // SAFETY: kill(2) of the child.
    unsafe { syscall(62, CHILD.load(Ordering::SeqCst), SIGTERM) };
}

/// `rt_sigaction` of `sig` to `h`, with the restorer of the probe.
fn with_handler(sig: i64, h: extern "C" fn(i32)) {
    // `struct kernel_sigaction`: SA_RESTORER.
    let act: [u64; 4] = [
        h as *const () as usize as u64,
        0x0400_0000,
        super::probe_restorer as *const () as usize as u64,
        0,
    ];
    // SAFETY: an action whose handler and restorer live.
    unsafe { syscall(13, sig, act.as_ptr(), 0i64, 8i64) };
}

/// `nanosleep` of `s` seconds and `ns` nanoseconds.
fn nap(s: i64, ns: i64) {
    let ts = [s, ns];
    // SAFETY: a timespec that lives for the call.
    unsafe { syscall(35, ts.as_ptr(), 0i64) };
}

/// A child that sleeps 10 s, with the mask `mask`.
fn child(mask: u64) -> i64 {
    // SAFETY: fork(2) with no other thread; the child makes raw calls only.
    let pid = unsafe { syscall(57) };
    if pid == 0 {
        // SAFETY: rt_sigprocmask(SIG_SETMASK) of a set that lives.
        unsafe { syscall(14, 2i64, &mask as *const u64, 0i64, 8i64) };
        nap(10, 0);
        // SAFETY: the end of the child.
        unsafe { _exit(0) };
    }
    pid
}

/// `wait4` of `pid` with `opt`: its result and the status.
fn wait(pid: i64, opt: i64) -> (i64, i32) {
    let mut st = 0i32;
    // SAFETY: the status lives for the call.
    let r = unsafe { syscall(61, pid, &mut st as *mut i32, opt, 0i64) };
    (r, st)
}

fn how(st: i32) -> String {
    match st & 0x7f {
        0 => format!("exit {}", (st >> 8) & 0xff),
        s => format!("signal {s}"),
    }
}

/// MODE `kill`: SIGTERM to the child after 200 ms, then a blocking wait.
/// MODE `alarm`: `alarm(1)` with the default action, then a sleep of 10 s:
/// the probe dies of SIGALRM. Each other MODE bounds the child as
/// `timeout` does: SIGALRM and SIGCHLD blocked, a timer of 1 s whose
/// handler sends SIGTERM to the child, and a loop of `wait4(WNOHANG)` and
/// a call that waits with no signal blocked. It prints how the child ended
/// and whether the mask after the loop is the one from before it.
pub fn bound(mode: &str) {
    match mode {
        "kill" => {
            let pid = child(0);
            nap(0, 200_000_000);
            // SAFETY: kill(2) of the child.
            unsafe { syscall(62, pid, SIGTERM) };
            println!("kill {}", how(wait(pid, 0).1));
            return;
        }
        "alarm" => {
            // SAFETY: alarm(2).
            unsafe { syscall(37, 1i64) };
            nap(10, 0);
            println!("alarm not delivered");
            return;
        }
        _ => {}
    }
    with_handler(SIGALRM, on_alrm);
    with_handler(SIGCHLD, on_chld);
    let mut old = 0u64;
    // SAFETY: rt_sigprocmask(SIG_BLOCK) with sets that live.
    unsafe { syscall(14, 0i64, &HELD as *const u64, &mut old as *mut u64, 8i64) };
    CHILD.store(child(old), Ordering::SeqCst);
    if !arm(mode) {
        println!("ERR arm {mode}");
        return;
    }
    let none = 0u64;
    let pid = CHILD.load(Ordering::SeqCst);
    let st = loop {
        match wait(pid, 1) {
            (0, _) => {}
            (r, st) if r == pid => break st,
            (r, _) => {
                println!("ERR wait4 {r}");
                return;
            }
        }
        if !wait_once(mode, &none) {
            println!("ERR mode {mode}");
            return;
        }
    };
    let mut now = 0u64;
    // SAFETY: rt_sigprocmask that reads the mask into `now`.
    unsafe { syscall(14, 0i64, 0i64, &mut now as *mut u64, 8i64) };
    let kept = if now & HELD == HELD { "kept" } else { "lost" };
    println!("{mode} {} mask {kept}", how(st));
}

/// The timer of 1 s: `timer_create` and `timer_settime` for `sigsuspend`
/// (as coreutils arms it), `alarm` for each other MODE.
fn arm(mode: &str) -> bool {
    if mode != "sigsuspend" {
        // SAFETY: alarm(2).
        unsafe { syscall(37, 1i64) };
        return true;
    }
    // `struct sigevent`: value, signo, SIGEV_SIGNAL, padding.
    let mut ev = [0i32; 16];
    ev[2] = SIGALRM as i32;
    let mut id = 0i32;
    let spec = [0i64, 0, 1, 0];
    // SAFETY: timer_create(CLOCK_MONOTONIC) and timer_settime with
    // structs that live for the calls.
    unsafe {
        syscall(222, 1i64, ev.as_mut_ptr(), &mut id as *mut i32) == 0
            && syscall(223, id as i64, 0i64, spec.as_ptr(), 0i64) == 0
    }
}

/// One wait of MODE with the mask `none`; false for a MODE it does not know.
fn wait_once(mode: &str, none: &u64) -> bool {
    let set = none as *const u64;
    // SAFETY: each call gets a set of 8 bytes that lives for the call; the
    // others are NULL or live for the call.
    unsafe {
        match mode {
            "sigsuspend" => syscall(130, set, 8i64),
            "ppoll" => syscall(271, 0i64, 0i64, 0i64, set, 8i64),
            "pselect" => {
                let arg = [set as i64, 8];
                syscall(270, 0i64, 0i64, 0i64, 0i64, 0i64, arg.as_ptr())
            }
            "epoll" => {
                let fd = syscall(291, 0x80000i64);
                let mut ev = [0u8; 12];
                let r = syscall(281, fd, ev.as_mut_ptr(), 1i64, -1i64, set, 8i64);
                syscall(3, fd);
                r
            }
            _ => return false,
        };
    }
    true
}
