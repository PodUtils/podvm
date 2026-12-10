//! TODO/enter.md T-2285 (PodUtils/podvm#798): the `/proc` of the namespace
//! rung on a host that refuses a fresh procfs.
//!
//! pod-enter mounts a fresh proc on the `/proc` of the image in its child.
//! A refused mount does not stop the rung: the child writes one line to
//! the standard error of the payload, and the payload runs with no `/proc`
//! (T-1758 lists what then breaks). A Linux security module (AppArmor of a
//! Google Colab runtime) answers `EACCES`, and the kernel asks the module
//! before it checks the capability (`path_mount` calls `security_sb_mount`
//! before `may_mount` and `mount_capable`), so the module's errno comes
//! first in each shape of the entry. pod-enter `v0.92.0`
//! (PodUtils/podvm#806 ask 2, T-3453) binds the host's `/proc` in place of
//! it at `EPERM` and at `EACCES` where the entry has no PID namespace (in a
//! user namespace, and for a caller with `CAP_SYS_ADMIN`); an entry with a
//! PID namespace never binds (`ns_optional::binds_host_proc`).
//!
//! pod-enter `v0.92.0` gives the outcome of the mount in `Child::proc`
//! (PodUtils/podvm#806 ask 1) only after the fork, and it writes the
//! banner before it: `PODVM_PROC=require` must stop the run before the
//! banner and the payload. So, before the entry, podvm mounts a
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
    /// The entry has a PID namespace (pod-enter's or podvm's). Since
    /// pod-enter `v0.92.0` the bind does not depend on the user namespace.
    pub pid: bool,
}

/// What the payload gets, and what podvm does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Verdict {
    /// A fresh proc: the run goes on.
    Fresh,
    /// pod-enter binds the host's `/proc` (`EPERM` or `EACCES` with no PID
    /// namespace): the run goes on.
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
    // The rule of pod-enter `v0.92.0` (`ns_optional::binds_host_proc`,
    // which the crate does not export): with no PID namespace, `EPERM` and
    // `EACCES` call for the bind, in a user namespace and for a caller of
    // the initial namespace.
    let bind_errno = e == sys::EPERM || e == sys::EACCES;
    let why = if shape.pid {
        "in a PID namespace pod-enter does not bind the host's /proc: that /proc shows the \
         processes of another namespace (podcrates v0.92.0, PodUtils/podvm#806)"
    } else if bind_errno {
        return Verdict::Bound;
    } else {
        "pod-enter binds the host's /proc only at EPERM or EACCES (podcrates v0.92.0, \
         PodUtils/podvm#806)"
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

    /// One table: the outcome of the fresh proc, the PID namespace and
    /// `PODVM_PROC=require`. Before T-2285 each refused row ran with no
    /// `/proc`, no line of podvm, and exit 0.
    #[test]
    fn a_payload_with_no_proc_gets_a_line_and_stops_at_require() {
        const NS: Shape = Shape { pid: true };
        const NO_PID: Shape = Shape { pid: false };
        let (perm, acces) = (Fresh::Refused(sys::EPERM), Fresh::Refused(sys::EACCES));
        let noent = Fresh::Refused(sys::ENOENT);
        // (outcome, shape, opt-in, verdict: F fresh, B bound, U unknown,
        // W without, R refused, words of the line). pod-enter `v0.92.0`
        // binds at EPERM and EACCES with no PID namespace (T-2315).
        let rows: &[(Fresh, Shape, bool, char, &str)] = &[
            (Fresh::Mounted, NS, false, 'F', ""),
            (Fresh::Mounted, NO_PID, true, 'F', ""),
            (Fresh::Unknown, NS, false, 'U', ""),
            (perm, NO_PID, false, 'B', ""),
            (perm, NO_PID, true, 'B', ""),
            (acces, NO_PID, false, 'B', ""),
            (acces, NO_PID, true, 'B', ""),
            (noent, NO_PID, false, 'W', "only at EPERM or EACCES"),
            (noent, NO_PID, true, 'R', "ENOENT (2)"),
            (perm, NS, false, 'W', "in a PID namespace"),
            (acces, NS, false, 'W', "EACCES (13)"),
            (acces, NS, true, 'R', "in a PID namespace"),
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
        let shape = Shape { pid: true };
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
