//! TODO/enter.md T-2195: on the syscall tier, `timeout 2 sleep 10` of
//! coreutils exited 0 after 10 s. Its loop of `waitpid` and `sigsuspend`
//! got SIGALRM in the SIGSYS handler, and the handler gave the signal back
//! blocked: the payload's handler never ran.

#![cfg(target_arch = "x86_64")]

use std::os::unix::process::ExitStatusExt;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

mod common;
use common::root;

/// The bound of each row: the timer is 1 s, the child sleeps 10 s.
const BOUND: Duration = Duration::from_secs(5);
/// A run that a regression hangs is killed after this time.
const HANG: Duration = Duration::from_secs(20);

/// One class: a payload that bounds its child by a signal ends at the
/// bound, with the child's end as a native run gives it, and keeps its
/// mask. Each row is a MODE of the probe's verb `bound`, the line that it
/// prints (empty where it dies) and the signal that ends the probe.
#[test]
fn a_child_bounded_by_a_signal_ends_at_the_bound_on_the_syscall_tier() {
    let Some(r) = root("bound") else { return };
    let rows: &[(&str, &str, Option<i32>)] = &[
        // coreutils' `timeout`: timer_create, a loop of sigsuspend.
        ("sigsuspend", "sigsuspend signal 15 mask kept", None),
        ("ppoll", "ppoll signal 15 mask kept", None),
        ("pselect", "pselect signal 15 mask kept", None),
        ("epoll", "epoll signal 15 mask kept", None),
        // `kill -TERM` of a child.
        ("kill", "kill signal 15", None),
        // `alarm` with the default action ends the payload.
        ("alarm", "", Some(14)),
    ];
    let mut bad = Vec::new();
    for &(mode, want, sig) in rows {
        let mut child = Command::new(env!("CARGO_BIN_EXE_podvm-dispatch-run"))
            .env(podvm_dispatch::TIER_VAR, "268435456")
            .arg(&r.0)
            .arg("/bin/probe")
            .args(["probe", "bound", mode])
            .current_dir(&r.0)
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let t0 = Instant::now();
        let status = loop {
            if let Some(s) = child.try_wait().unwrap() {
                break Some(s);
            }
            if t0.elapsed() > HANG {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            std::thread::sleep(Duration::from_millis(20));
        };
        let took = t0.elapsed();
        let out = child.wait_with_output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout).trim_end().to_string();
        let got = status.map(|s| (s.code(), s.signal()));
        eprintln!("{mode}: {text:?} {got:?} {took:?}");
        let ok = status.is_some_and(|s| s.signal() == sig && (sig.is_some() || s.success()))
            && text == want
            && took < BOUND;
        if !ok {
            bad.push(format!("{mode}: {text:?} {got:?} in {took:?}"));
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}
