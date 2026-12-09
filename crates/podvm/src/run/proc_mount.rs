//! TODO/enter.md T-2285 (PodUtils/podvm#798): the `/proc` of the namespace
//! rung on a host that refuses a fresh procfs.
//!
//! pod-enter mounts a fresh proc on the `/proc` of the image in its child.
//! A refused mount does not stop the rung: the child writes one line to
//! the standard error of the payload, and the payload runs with no `/proc`
//! (T-1758 lists what then breaks). pod-enter `v0.90.0` binds the host's
//! `/proc` in place of it only where the kernel answers `EPERM` in a user
//! namespace and the entry has no PID namespace. A Linux security module
//! (AppArmor of a Google Colab runtime) answers `EACCES`, and the kernel
//! asks the module before it checks the capability (`path_mount` calls
//! `security_sb_mount` before `may_mount` and `mount_capable`), so the
//! module's errno comes first in each shape of the entry.
//!
//! podvm cannot see the outcome of the mount in the child of pod-enter
//! (PodUtils/podcrates#317 asks for it). Before the entry, podvm mounts a
//! fresh proc on the `/proc` of the tree in a child that it throws away,
//! with the namespaces of the entry, and [`decide`] takes the outcome:
//! a run whose payload would get no `/proc` goes on with one line that names
//! the cause (the owner's acceptance of PodUtils/podvm#798: "behaviour
//! unchanged, plus the explicit line"), and stops with that line and exit
//! 125 where the caller sets `PODVM_PROC=require`.

use pod_hostprobe::sys::{self, CBuf, Errno};

/// The variable of the opt-in: `require` stops a run whose payload would get
/// no `/proc`.
pub(crate) const VAR: &str = "PODVM_PROC";

/// The outcome of a fresh proc in the namespaces of the entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Fresh {
    Mounted,
    /// The mount failed with this errno.
    Refused(Errno),
    /// The probe could not make the namespaces of the entry.
    Unknown,
}

/// The shape of the entry: what pod-enter's fallback depends on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Shape {
    /// The entry has a PID namespace (pod-enter's or podvm's).
    pub pid: bool,
    /// The payload is in a user namespace: it is not uid 0 of the host.
    pub user: bool,
}

/// What the payload gets, and what podvm does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// A fresh proc: the run goes on.
    Fresh,
    /// pod-enter binds the host's `/proc` (`EPERM` in a user namespace with
    /// no PID namespace): the run goes on.
    Bound,
    /// The probe could not tell: the run goes on, and pod-enter's line
    /// names a refused mount.
    Unknown,
    /// No `/proc`: the run goes on, and podvm writes the line.
    Without(String),
    /// No `/proc`, at `PODVM_PROC=require`: the run stops with the line and
    /// exit 125.
    Refused(String),
}

/// The decision for the outcome `fresh` of the entry `shape`. `require`:
/// the caller set `PODVM_PROC=require`.
pub(crate) fn decide(fresh: Fresh, shape: Shape, require: bool) -> Verdict {
    let e = match fresh {
        Fresh::Mounted => return Verdict::Fresh,
        Fresh::Unknown => return Verdict::Unknown,
        Fresh::Refused(e) => e,
    };
    let why = if !shape.user {
        "the payload is uid 0 of the host, so podvm does not give it the host's /proc: \
         with it the payload could signal each process of the host (TODO/enter.md T-1930)"
    } else if shape.pid {
        "in a PID namespace pod-enter does not bind the host's /proc (podcrates v0.90.0, \
         PodUtils/podcrates#317)"
    } else if e == sys::EPERM {
        return Verdict::Bound;
    } else {
        "pod-enter binds the host's /proc only at EPERM (podcrates v0.90.0, \
         PodUtils/podcrates#317)"
    };
    let cause = format!(
        "the host refuses a fresh proc on the namespace rung (mount: {} ({})), and {why}",
        e.name(),
        e.0
    );
    if require {
        Verdict::Refused(format!(
            "{cause}; podvm stops the run at {VAR}=require (TODO/enter.md T-2285)"
        ))
    } else {
        Verdict::Without(format!(
            "the payload runs with no /proc: {cause}; {VAR}=require stops such a run \
             (TODO/enter.md T-2285)"
        ))
    }
}

/// The exit code of a child whose namespaces or maps failed: no errno
/// that a mount gives is this large.
const SETUP: i32 = 200;

/// Mount a fresh proc on `target` in a child with a new mount namespace,
/// a PID namespace where `shape.pid` is set, and a user namespace where
/// the caller is not uid 0 (as pod-enter makes them). The child makes `/`
/// private first, so nothing reaches the host, and ends at once.
pub(crate) fn probe(target: &str, shape: Shape) -> Fresh {
    let Some(target) = CBuf::new(target) else {
        return Fresh::Unknown;
    };
    // SAFETY: geteuid cannot fail and takes no argument.
    let euid = unsafe { sys::sys(sys::SYS_GETEUID, [0; 6]) }.unwrap_or(0);
    let maps = (euid != 0).then(pod_hostprobe::userns::Maps::of_caller);
    let mut flags = sys::SIGCHLD | sys::CLONE_NEWNS;
    if shape.pid {
        flags |= sys::CLONE_NEWPID;
    }
    if maps.is_some() {
        flags |= sys::CLONE_NEWUSER;
    }
    let proc_ = CBuf::new("proc").expect("a literal");
    let slash = CBuf::new("/").expect("a literal");
    let empty = sys::cempty();
    // SAFETY: the child only makes system calls on buffers made above.
    let pid = match unsafe { sys::clone_fork(flags) } {
        Ok(0) => {
            if let Some(m) = &maps
                && pod_hostprobe::userns::write_maps(m).is_err()
            {
                sys::exit_group(SETUP);
            }
            if sys::mount(&empty, &slash, &empty, sys::MS_REC | sys::MS_PRIVATE).is_err() {
                sys::exit_group(SETUP);
            }
            let fl = sys::MS_NOSUID | sys::MS_NODEV | sys::MS_NOEXEC;
            match sys::mount(&proc_, &target, &proc_, fl) {
                Ok(_) => sys::exit_group(0),
                Err(e) if (1..SETUP).contains(&e.0) => sys::exit_group(e.0),
                Err(_) => sys::exit_group(SETUP),
            }
        }
        Ok(p) => p,
        Err(_) => return Fresh::Unknown,
    };
    let mut status = 0i32;
    loop {
        match sys::wait4(pid, &mut status) {
            Err(e) if e == sys::EINTR => {}
            Err(_) => return Fresh::Unknown,
            Ok(_) => break,
        }
    }
    of_status(status)
}

/// The outcome that the wait status of the child of [`probe`] gives.
fn of_status(status: i32) -> Fresh {
    if status & 0x7f != 0 {
        return Fresh::Unknown;
    }
    match (status >> 8) & 0xff {
        0 => Fresh::Mounted,
        c if c < SETUP => Fresh::Refused(Errno(c)),
        _ => Fresh::Unknown,
    }
}

/// Does pod-enter try a fresh proc for this entry? Where the image has a
/// `/proc` directory, the proc state is `Unchecked` (the bit `Part::Proc`
/// comes only from an outcome), and pod-enter still tries the mount: the
/// check must run then, or `PODVM_PROC=require` never refuses first
/// (T-2285). Only an image with no directory (`NoDir`) or a known refusal
/// skips it.
fn probes(rung: &str, opened: podvm_probe::isolation::Opened, own_entry: bool) -> bool {
    rung == podvm_probe::select::Rung::Namespace.word() && !own_entry && opened.proc().possible()
}

/// Stop a run of the namespace rung whose payload would get no `/proc`.
/// `opened` is what the entry opens; `own_entry` is a forced launch rung
/// or an init of the image, which mount their own proc.
pub(super) fn check_rung(
    verb: &str,
    rung: &str,
    opened: podvm_probe::isolation::Opened,
    own_entry: bool,
    rootfs: &str,
) -> Result<(), i32> {
    use podvm_probe::isolation::Part;
    if !probes(rung, opened, own_entry) || crate::userns::active() {
        // `userns::active`: podvm's own user namespace mounted its proc
        // already (`userns::trial`).
        return Ok(());
    }
    let shape = Shape {
        pid: opened.has(Part::Pid),
        user: opened.has(Part::User),
    };
    let target = std::path::Path::new(rootfs).join("proc");
    let fresh = probe(&target.to_string_lossy(), shape);
    let require = std::env::var(VAR).is_ok_and(|v| v == "require");
    match decide(fresh, shape, require) {
        Verdict::Fresh | Verdict::Bound | Verdict::Unknown => Ok(()),
        Verdict::Without(line) => {
            eprintln!("podvm {verb}: {line}");
            Ok(())
        }
        Verdict::Refused(line) => {
            eprintln!("podvm {verb}: {line}");
            Err(podvm_image::error::EXIT_RUNTIME_ERROR)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One table: the outcome of the fresh proc, the PID namespace, a
    /// payload of host uid 0 or not, and `PODVM_PROC=require`. Before T-2285
    /// each refused row ran with no `/proc`, no line of podvm, and exit 0.
    #[test]
    fn a_payload_with_no_proc_gets_a_line_and_stops_at_require() {
        const NS: Shape = Shape {
            pid: true,
            user: true,
        };
        const ROOT_PID: Shape = Shape {
            pid: true,
            user: false,
        };
        const USER: Shape = Shape {
            pid: false,
            user: true,
        };
        const ROOT: Shape = Shape {
            pid: false,
            user: false,
        };
        let (perm, acces) = (Fresh::Refused(sys::EPERM), Fresh::Refused(sys::EACCES));
        // (outcome, shape, opt-in, verdict: F fresh, B bound, U unknown,
        // W without, R refused, words of the line)
        let rows: &[(Fresh, Shape, bool, char, &str)] = &[
            (Fresh::Mounted, NS, false, 'F', ""),
            (Fresh::Mounted, ROOT_PID, true, 'F', ""),
            (Fresh::Unknown, ROOT_PID, false, 'U', ""),
            (perm, USER, false, 'B', ""),
            (perm, USER, true, 'B', ""),
            (acces, USER, false, 'W', "only at EPERM"),
            (acces, USER, true, 'R', "EACCES (13)"),
            (perm, NS, false, 'W', "in a PID namespace"),
            (acces, NS, false, 'W', "EACCES (13)"),
            (acces, NS, true, 'R', "in a PID namespace"),
            (acces, ROOT_PID, false, 'W', "uid 0 of the host"),
            (acces, ROOT_PID, true, 'R', "uid 0 of the host"),
            (perm, ROOT, false, 'W', "EPERM (1)"),
            (perm, ROOT, true, 'R', "uid 0 of the host"),
        ];
        // The guard of `check_rung`: a directory in the image (`Unchecked`)
        // is probed, as `PODVM_PROC=require` needs; no directory is not.
        use podvm_probe::isolation::{Opened, Part, Proc};
        let ns = podvm_probe::select::Rung::Namespace.word();
        let unchecked = Opened::of(&[Part::Mount, Part::User, Part::Pid]);
        assert!(!probes(ns, unchecked, false), "no proc state, no probe");
        let with_dir = podvm_probe::isolation::of_entry(
            podvm_probe::select::Rung::Namespace,
            podvm_probe::isolation::Facts {
                proc: Proc::Unchecked,
                ..Default::default()
            },
        );
        assert!(probes(ns, with_dir, false), "Unchecked is probed");
        assert!(!probes(ns, with_dir, true), "an own entry is not");
        assert!(!probes("chroot", with_dir, false));
        for (fresh, shape, require, want, words) in rows {
            let v = decide(*fresh, *shape, *require);
            let (got, line) = match &v {
                Verdict::Fresh => ('F', ""),
                Verdict::Bound => ('B', ""),
                Verdict::Unknown => ('U', ""),
                Verdict::Without(l) => ('W', l.as_str()),
                Verdict::Refused(l) => ('R', l.as_str()),
            };
            let row = format!("{fresh:?} {shape:?} require={require}");
            assert_eq!(got, *want, "{row}: {v:?}");
            assert!(line.contains(words), "{row}: {line}");
            assert_eq!(
                line.contains("PODVM_PROC=require"),
                got != 'F' && got != 'B' && got != 'U'
            );
            assert!(!line.contains('\n'), "{row}: one line");
        }
    }

    /// The errno of the mount comes back through the exit status of the
    /// child: a target that does not exist gives `ENOENT`. A host that
    /// cannot make the namespaces gives no outcome.
    #[test]
    fn the_probe_gives_the_errno_of_the_mount() {
        let shape = Shape {
            pid: true,
            user: true,
        };
        let got = probe("/nonexistent-podvm-t2285/proc", shape);
        assert!(
            matches!(got, Fresh::Refused(e) if e == sys::ENOENT) || got == Fresh::Unknown,
            "{got:?}"
        );
        assert_eq!(of_status(0), Fresh::Mounted);
        assert_eq!(of_status(13 << 8), Fresh::Refused(sys::EACCES));
        assert_eq!(of_status(SETUP << 8), Fresh::Unknown);
        assert_eq!(of_status(9), Fresh::Unknown);
    }
}
