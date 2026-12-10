//! `exec` and `cp` into a run in a user namespace (TODO/enter.md T-1910).

use super::*;

/// TODO/enter.md T-1910: the variable that asks a new podvm to join the
/// user, the UTS and the PID namespace of the process that it names (a
/// host pid), first in `main`.
pub const JOIN_VAR: &str = "PODVM_USERNS_JOIN";
pub(super) static JOINED: AtomicBool = AtomicBool::new(false);
pub(super) static JOIN_FD: AtomicI32 = AtomicI32::new(-1);
/// A descriptor of the mount namespace of the joined process, opened
/// before the join of its user namespace (TODO/cli.md T-2170), or -1.
static JOIN_MNT: AtomicI32 = AtomicI32::new(-1);
/// The host pid of the payload whose PID namespace this process joined, 0
/// for none (`joined_root`).
pub(super) static JOIN_PID: AtomicI64 = AtomicI64::new(0);

/// A new pidfd of the payload that this process joined, or `None`. The
/// record names a host pid, which names nothing in the PID namespace.
pub fn joined_pidfd() -> Option<std::os::fd::OwnedFd> {
    use std::os::fd::BorrowedFd;
    let fd = JOIN_FD.load(Ordering::Relaxed);
    if fd < 0 {
        return None;
    }
    // SAFETY: the descriptor stays open for the life of the process.
    let b = unsafe { BorrowedFd::borrow_raw(fd) };
    b.try_clone_to_owned().ok()
}

/// A new descriptor of the mount namespace of the process that this
/// process joined, or `None` (TODO/cli.md T-2170). A join of the mount
/// namespace through the pidfd needs the right to trace the process
/// (`setns(2)` with a pidfd, `PTRACE_MODE_READ_REALCREDS`). As root, the
/// joined process is the init of the run, which is not dumpable and whose
/// memory belongs to the host's user namespace; after the join of the user
/// namespace of the run this process has no `CAP_SYS_PTRACE` there, and the
/// kernel refuses with EPERM. A descriptor of `/proc/PID/ns/mnt` takes that
/// check at its open, before the join, and `setns(2)` of it checks only the
/// rights in the user namespace that owns the mounts.
pub fn joined_mount_ns() -> Option<std::os::fd::OwnedFd> {
    use std::os::fd::BorrowedFd;
    let fd = JOIN_MNT.load(Ordering::Relaxed);
    if fd < 0 {
        return None;
    }
    // SAFETY: the descriptor stays open for the life of the process.
    let b = unsafe { BorrowedFd::borrow_raw(fd) };
    b.try_clone_to_owned().ok()
}

/// `/proc/PID/root` of the payload (a host pid) of the run whose PID
/// namespace this process joined, or `None`: the `/proc` of the run is in
/// its mount namespace only, which this process did not join (T-2052).
pub fn joined_root() -> Option<std::path::PathBuf> {
    joined_pid().map(|pid| std::path::PathBuf::from(format!("/proc/{pid}/root")))
}

/// The host pid of the process of the run whose PID namespace this process
/// joined (T-1910): the payload of the run where the init does not open to
/// this process (podcrates@T-1113), or `None`.
pub fn joined_pid() -> Option<i64> {
    let pid = JOIN_PID.load(Ordering::Relaxed);
    (pid > 0).then_some(pid)
}

/// Join the namespaces of [`JOIN_VAR`]. As the owner of the user
/// namespace, this process holds each capability in it after the join, so
/// the join of the mount namespace (T-1765) works after it. A refused
/// join is named, and the verb goes on as before.
pub(super) fn join_if() {
    let Ok(v) = std::env::var(JOIN_VAR) else {
        return;
    };
    JOINED.store(true, Ordering::Relaxed);
    // SAFETY: one thread (the contract of `enter_if`).
    unsafe { std::env::remove_var(JOIN_VAR) };
    let Ok(init) = v.parse::<i64>() else {
        return;
    };
    // podcrates `v0.82.1` (podcrates@T-1113, T-2054): the init of a PID
    // namespace of pod-enter is not dumpable, so this process cannot read
    // its `/proc/PID/ns` or join its pidfd; it joins the payload of the run.
    let (pid, fd) = match target(init) {
        Some((pid, fd)) => (pid, std::os::fd::IntoRawFd::into_raw_fd(fd) as i64),
        None => (init, -1),
    };
    // TODO/cli.md T-2170: before any join, while this process can still
    // trace the init of a run of root (`joined_mount_ns`). podcrates
    // `v0.89.0` (T-2270, TODO/deps.md T-2236): `pod_enter::mount_ns` reads
    // the pid of the pidfd before and after the open.
    let mnt = if fd < 0 {
        None
    } else {
        podvm_enter::mount_ns(fd)
    };
    // TODO/probe.md T-1912: only the namespaces that differ. The entry of
    // pod-enter through a user namespace (`run -d`) opens no PID and no UTS
    // namespace, and a join of the host's own PID namespace needs a right
    // that the caller lacks there (EPERM).
    let differs = |ns: &str| {
        let ours = std::fs::read_link(format!("/proc/self/ns/{ns}"));
        let theirs = std::fs::read_link(format!("/proc/{pid}/ns/{ns}"));
        matches!((&ours, &theirs), (Ok(a), Ok(b)) if a != b)
    };
    // TODO/enter.md T-2105: the payload of a foreground run is in a user
    // namespace under the one that owns the mounts of the run. This process
    // joins the owner, and pod-enter joins the payload's own namespace with
    // its mounts in one call (`ns_join`).
    use super::lock::Owner;
    let owner = super::lock::mount_owner(pid);
    let mut flags = match owner {
        Owner::Payload => CLONE_NEWUSER,
        Owner::Ours | Owner::Other(_) => 0,
    };
    if differs("uts") {
        flags |= CLONE_NEWUTS;
    }
    let pid_ns = differs("pid");
    if pid_ns {
        flags |= CLONE_NEWPID;
    }
    let into_owner = match &owner {
        // SAFETY: a descriptor of a user namespace, on one thread.
        Owner::Other(o) => unsafe { setns(std::os::fd::AsRawFd::as_raw_fd(o), CLONE_NEWUSER) == 0 },
        Owner::Payload | Owner::Ours => true,
    };
    // SAFETY: getuid cannot fail.
    let was_root = unsafe { getuid() } == 0;
    // SAFETY: a pidfd and namespace types, on one thread.
    let joined = fd >= 0 && into_owner && (flags == 0 || unsafe { setns(fd as i32, flags) } == 0);
    // TODO/probe.md T-2286: the maps of a run of uid 0 with its range do
    // not hold host uid 0, so host root shows as 65534 after the join; it
    // keeps its ids for the store of host root ([`unmapped_join_line`]).
    // SAFETY: getuid cannot fail.
    if joined && was_root && unsafe { getuid() } != 0 {
        UNMAPPED.store(true, Ordering::Relaxed);
    }
    if !joined {
        // ⛔ Not on with the verb: outside the namespaces of the run, the
        // command would act on the host's processes and files.
        let why = if fd < 0 {
            "the run has no process that this process can open".to_string()
        } else {
            std::io::Error::last_os_error().to_string()
        };
        eprintln!(
            "podvm: the namespaces of the run (pid {init}) refused the join: {why} (TODO/enter.md T-1910)"
        );
        std::process::exit(125);
    }
    JOIN_FD.store(fd as i32, Ordering::Relaxed);
    if let Some(m) = mnt {
        JOIN_MNT.store(std::os::fd::IntoRawFd::into_raw_fd(m), Ordering::Relaxed);
    }
    if !pid_ns {
        return;
    }
    JOIN_PID.store(pid, Ordering::Relaxed);
    // After `setns(CLONE_NEWPID)` this process makes no thread, and its
    // children go into the PID namespace: a child goes on with the verb as
    // a member of it, and this process waits and relays, as in `enter_if`.
    // SAFETY: one thread.
    let child = unsafe { fork() };
    if child < 0 {
        eprintln!(
            "podvm: fork in the PID namespace of the run: {} (TODO/enter.md T-1910)",
            std::io::Error::last_os_error()
        );
        std::process::exit(125);
    }
    if child > 0 {
        CHILD.store(child, Ordering::Relaxed);
        super::sigrelay::relay_signals();
        std::process::exit(wait_for(child));
    }
    // TODO/enter.md T-2054 (OQ-08): this process is in the PID namespace of
    // the run, so its argv (the values of `-e`) and its environment show
    // in the `/proc` of the payload. A refused title leaves them, as before.
    let _ = podvm_enter::title::hide(super::TITLE_EXEC);
    // T-2084: the strings stay in the memory of this process (podvm reads
    // its variables again), and a payload of the same ids can trace a
    // dumpable process and read that memory (measured: the variables of
    // the caller in its stack). Not dumpable, as the init and the relay of
    // pod-enter (podcrates@T-1113): the payload, with no capability in the
    // user namespace of the caller, cannot. A refusal leaves it as before.
    let _ = pod_hostprobe::sys::set_dumpable(false);
}

/// Set where host root joined a run whose maps do not hold host uid 0: a
/// run of host root with its range ([`join_if`]).
static UNMAPPED: AtomicBool = AtomicBool::new(false);

/// TODO/probe.md T-2286: the line of the refusal of a command of `exec`
/// in a running run of host root with its range, or `None`. pod-enter keeps
/// the ids of the caller at a join, and host uid 0 is not in the maps of
/// the run: the command would run as host uid 0. The change to uid 0 of
/// the run before the join (host START) loses the store of host root, which
/// `exec` reads after the join; a change after the checks of pod-enter is a
/// step of pod-enter (a COORD ask to podcrates).
pub fn unmapped_join_line() -> Option<String> {
    UNMAPPED.load(Ordering::Relaxed).then(|| {
        "host root cannot run a command in a running run with its subordinate id range: \
         pod-enter keeps the ids of the caller at a join, and host uid 0 is not in the maps \
         of the run, so podvm refuses rather than run it as host uid 0; stop the run and \
         exec, or run the command with `podvm run` (TODO/probe.md T-2286)"
            .to_string()
    })
}

/// The process of the run `pid` (a host pid) that a join opens, with a
/// pidfd of it: the payload of the run where `pid` is the init of a PID
/// namespace that this process cannot open (`pod_enter::joinable`,
/// podcrates@T-1113), else `pid` itself. `None` where `pid` does not open.
pub fn target(pid: i64) -> Option<(i64, std::os::fd::OwnedFd)> {
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
    const PIDFD_OPEN: i64 = 434;
    // SAFETY: pidfd_open takes two integers.
    let fd = unsafe { syscall(PIDFD_OPEN, pid, 0) };
    if fd < 0 {
        return None;
    }
    // SAFETY: pidfd_open gave the descriptor, and nothing else owns it.
    let fd = unsafe { OwnedFd::from_raw_fd(fd as i32) };
    Some(match podvm_enter::joinable(fd.as_raw_fd() as i64) {
        Some(m) => (m.pid, m.pidfd),
        None => (pid, fd),
    })
}

/// TODO/enter.md T-1910: where the running payload `pid` (a host pid) is
/// in another user namespace, start this podvm again with the same
/// arguments and [`JOIN_VAR`]. It returns where nothing is to join, where
/// this process joined already, or where the new start fails.
pub fn rejoin(pid: Option<i64>) {
    use std::os::unix::process::CommandExt;
    let Some(pid) = pid.filter(|_| !JOINED.load(Ordering::Relaxed)) else {
        return;
    };
    // podcrates@T-1113: the user namespace of the payload where the init
    // does not open.
    let Some((open, _fd)) = target(pid) else {
        return;
    };
    let ours = std::fs::read_link("/proc/self/ns/user");
    let theirs = std::fs::read_link(format!("/proc/{open}/ns/user"));
    if !matches!((&ours, &theirs), (Ok(a), Ok(b)) if a != b) {
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let mut args = std::env::args_os();
    let arg0 = args.next().unwrap_or_default();
    let e = std::process::Command::new(exe)
        .arg0(arg0)
        .args(args)
        .env(JOIN_VAR, pid.to_string())
        .exec();
    eprintln!("podvm: starting again to join the run: {e} (TODO/enter.md T-1910)");
}
