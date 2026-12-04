//! TODO/enter.md T-2105: `exec` into a run whose payload is in a user
//! namespace under the one that owns the mounts of the run
//! (`podvm_enter::lock`).
//!
//! The kernel joins a mount namespace only for a holder of `CAP_SYS_ADMIN`
//! over its owner. The nested namespace of the payload holds none there,
//! so a join of the payload's user namespace first and of its mount
//! namespace after it gets `EPERM`. This process joins the owner of the
//! mounts first; pod-enter then joins the payload's user namespace and its
//! mount namespace in one call (`setns(pidfd, CLONE_NEWUSER |
//! CLONE_NEWNS)`, `ns_join`), which the owner holds the rights for.

use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::fs::MetadataExt;

unsafe extern "C" {
    fn ioctl(fd: i32, request: std::ffi::c_ulong, ...) -> i32;
}

/// `NS_GET_USERNS` of `<linux/nsfs.h>`: the owner of a namespace.
const NS_GET_USERNS: std::ffi::c_ulong = 0xb701;

/// The user namespace that a join of the run of `pid` enters first.
#[derive(Debug)]
pub(crate) enum Owner {
    /// The payload's own: its mount namespace belongs to it (as before).
    Payload,
    /// This process's own: no user namespace to join.
    Ours,
    /// Another one, which owns the mounts of the run.
    Other(OwnedFd),
}

/// The (device, inode) of the namespace file `path`.
fn id_of(path: &str) -> Option<(u64, u64)> {
    std::fs::metadata(path).ok().map(|m| (m.dev(), m.ino()))
}

/// The owner of the mount namespace of `pid` (a pid of this `/proc`). A read
/// that fails gives [`Owner::Payload`]: the join then goes as before.
pub(crate) fn mount_owner(pid: i64) -> Owner {
    owner_of(pid, "mnt")
}

/// The owner of the namespace `kind` (a name of `/proc/PID/ns`) of `pid`,
/// as [`mount_owner`] reads it.
fn owner_of(pid: i64, kind: &str) -> Owner {
    let user = id_of(&format!("/proc/{pid}/ns/user"));
    let Ok(ns) = std::fs::File::open(format!("/proc/{pid}/ns/{kind}")) else {
        return Owner::Payload;
    };
    // SAFETY: an open descriptor of a namespace and a request with no
    // argument; the kernel returns a new descriptor or -1.
    let fd = unsafe { ioctl(ns.as_raw_fd(), NS_GET_USERNS) };
    if fd < 0 {
        return Owner::Payload;
    }
    // SAFETY: the ioctl gave the descriptor, and nothing else owns it.
    let owner = unsafe { OwnedFd::from_raw_fd(fd) };
    let id = id_of(&format!("/proc/self/fd/{}", owner.as_raw_fd()));
    match route(user, id, id_of("/proc/self/ns/user")) {
        Route::Payload => Owner::Payload,
        Route::Ours => Owner::Ours,
        Route::Other => Owner::Other(owner),
    }
}

/// The kinds of [`Owner`], with no descriptor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Route {
    Payload,
    Ours,
    Other,
}

/// The owner of a namespace from three ids: the user namespace of the
/// process, the owner of its namespace, and the user namespace of this
/// process. An id that was not read gives [`Route::Payload`].
fn route(user: Option<(u64, u64)>, owner: Option<(u64, u64)>, ours: Option<(u64, u64)>) -> Route {
    match owner {
        None => Route::Payload,
        Some(i) if Some(i) == user => Route::Payload,
        Some(i) if Some(i) == ours => Route::Ours,
        Some(_) => Route::Other,
    }
}

/// TODO/enter.md T-2222: join the user namespace that owns the PID
/// namespace of `pid` (a pid of this `/proc`), where it is not the one of
/// this process, so that this process holds `CAP_SYS_ADMIN` over it for
/// `setns(CLONE_NEWPID)`. `exec` into a detached init of the image comes
/// here after [`super::rejoin`]: the record names the outer process of the
/// run, whose mount namespace belongs to the caller's user namespace, so
/// that join ([`Owner::Ours`], T-2105) leaves this process in the caller's
/// user namespace, and the PID namespace of the init refused it (EPERM).
///
/// ⛔ With one thread only (`setns(CLONE_NEWUSER)`).
pub(crate) fn join_pid_owner(pid: i64) -> std::io::Result<()> {
    const CLONE_NEWUSER: i32 = 0x1000_0000;
    let fd = match owner_of(pid, "pid") {
        Owner::Ours => return Ok(()),
        Owner::Other(fd) => fd,
        Owner::Payload => OwnedFd::from(std::fs::File::open(format!("/proc/{pid}/ns/user"))?),
    };
    // The user namespace of the process can be ours: nothing to join.
    if id_of(&format!("/proc/self/fd/{}", fd.as_raw_fd())) == id_of("/proc/self/ns/user") {
        return Ok(());
    }
    // SAFETY: an open descriptor of a user namespace, on one thread.
    if unsafe { super::setns(fd.as_raw_fd(), CLONE_NEWUSER) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// This process: its mount namespace belongs to its own user namespace;
    /// a pid that names no process reads as before.
    #[test]
    fn locked_owner_of_this_process_is_its_own_namespace() {
        let me = i64::from(std::process::id());
        assert!(
            matches!(mount_owner(me), Owner::Payload),
            "{:?}",
            mount_owner(me)
        );
        assert!(matches!(mount_owner(i64::from(i32::MAX)), Owner::Payload));
    }

    /// One rule for each row (TODO/enter.md T-2105, T-2222): a join enters
    /// first the user namespace that owns the namespace of the run, and
    /// none where that owner is the one of this process.
    #[test]
    fn a_join_enters_the_owner_of_the_namespace_first() {
        let (host, run, nested) = (Some((4, 1)), Some((4, 2)), Some((4, 3)));
        for (what, user, owner, ours, want) in [
            // The init of the image of `run -d`: its PID namespace
            // belongs to the user namespace of the run (the range).
            ("init of the image", run, run, host, Route::Payload),
            // `exec` after the join of that user namespace: the owner is
            // the process's own, and `join_pid_owner` sees that it is ours.
            ("joined already", run, run, run, Route::Payload),
            // The outer process of `run -d`: its mounts are the host's.
            ("outer process of run -d", run, host, host, Route::Ours),
            // A payload of pod-enter under the owner of its mounts.
            ("nested payload", nested, run, host, Route::Other),
            (
                "nested payload, owner joined",
                nested,
                run,
                run,
                Route::Ours,
            ),
            // A read that failed: the join goes as before.
            ("no owner", run, None, host, Route::Payload),
            ("no ids", None, None, None, Route::Payload),
        ] {
            assert_eq!(route(user, owner, ours), want, "{what}");
        }
    }

    /// This process owns its own PID namespace's user namespace already:
    /// the join changes nothing; a pid that names no process is an error.
    #[test]
    fn the_owner_of_an_own_pid_namespace_needs_no_join() {
        assert!(join_pid_owner(i64::from(std::process::id())).is_ok());
        assert!(join_pid_owner(i64::from(i32::MAX)).is_err());
    }
}
