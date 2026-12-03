//! `cp` onto a mount of a running container of the namespace rung.
//!
//! TODO/cli.md T-2170 (QA-B42-03 of the twelfth outside pass). Since
//! podcrates `v0.87.0` (T-2128), pod-enter enters the tree with
//! `pivot_root`: the mount namespace of the payload holds the tree at `/`
//! and no path of the host. T-2170 (`cp_mounts`) copies through the tree
//! where no mount of the run hides the path. A path on or above a mount of
//! the run (its `/tmp`, a volume) needs the mounts of the payload: `cp`
//! joins its mount namespace, and the join moves the root of `cp` to the
//! root of the container (`setns(2)`).
//!
//! After such a join, the root of the container is `/`, and the host side
//! of the copy is a path relative to a descriptor of the host's root,
//! which `cp` opens before the join and makes its working directory after
//! it. The host path is resolved on the host before the join, so that no
//! link of the host resolves in the root of the container. Where the
//! namespace still holds the tree at its path of the store (the same
//! directory as before the join: an entry with `chroot`), the copy uses
//! that path, as before `v0.87.0`. Where the kernel refuses the join, the
//! refusal of T-2170 stays. As root the join goes through a descriptor of
//! the mount namespace that podvm opened before the join of the user
//! namespace of the run (`userns::joined_mount_ns`): the pidfd of the init
//! of the run gives EPERM after that join.

use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

/// Join the mounts of the running payload `pid`, for a copy of a path on
/// or above a mount of the run (T-2170 refuses it through the tree): the
/// root of the container and the host side after the join, or `None`
/// where the kernel refuses the join or the host root is not reachable
/// after it.
pub(super) fn join(pid: Option<i64>, tree: &Path, outside: &Path) -> Option<(PathBuf, PathBuf)> {
    // TODO/enter.md T-1910: this can start podvm again in the user
    // namespace of the run; that start comes back here.
    crate::userns::rejoin(pid);
    let b = before(tree, outside);
    // First the descriptor of the mount namespace that the start again
    // opened before the join of the user namespace of the run: as root the
    // pidfd of the init gives EPERM after that join (`joined_mount_ns`).
    // Then the pidfd, as before. A refused `setns` changes nothing.
    let into = |fd: OwnedFd| {
        unsafe extern "C" {
            fn setns(fd: i32, nstype: i32) -> i32;
        }
        const CLONE_NEWNS: i32 = 0x0002_0000;
        // SAFETY: a descriptor of a mount namespace or a pidfd, and a
        // namespace type; podvm cp runs on one thread.
        unsafe { setns(fd.as_raw_fd(), CLONE_NEWNS) == 0 }
    };
    let joined = crate::userns::joined_mount_ns().is_some_and(into)
        || crate::userns::joined_pidfd()
            .or_else(|| pid.and_then(crate::exec::ns::pidfd_of_run))
            .is_some_and(into);
    if !joined {
        return None;
    }
    after(b, tree).ok()
}

/// What `cp` takes from the host before the join.
struct Before {
    /// The device and the inode of the tree at its path of the store.
    tree: Option<(u64, u64)>,
    /// A descriptor of the host's root.
    host: Option<OwnedFd>,
    /// The host side, resolved on the host.
    outside: PathBuf,
}

/// Take what the copy needs from the host, before the join.
fn before(rootfs: &Path, outside: &Path) -> Before {
    let tree = std::fs::metadata(rootfs).ok().map(|m| (m.dev(), m.ino()));
    // `O_PATH`: the descriptor only names the directory.
    const O_PATH: i32 = 0o10_000_000;
    let host = {
        use std::os::unix::fs::OpenOptionsExt;
        std::fs::OpenOptions::new()
            .read(true)
            .custom_flags(O_PATH | 0o200_000) // O_DIRECTORY
            .open("/")
            .ok()
            .map(OwnedFd::from)
    };
    Before {
        tree,
        host,
        outside: resolved(outside),
    }
}

/// The host path `p` with each link before its last name resolved on the
/// host. The last name stays as it is: a link there is copied as a link,
/// and a missing last name is the new name of the copy. `-` (the tar
/// stream) and a path that does not resolve stay as they are.
fn resolved(p: &Path) -> PathBuf {
    if p == Path::new(super::cp_tar::STREAM) {
        return p.to_path_buf();
    }
    let s = p.as_os_str().as_encoded_bytes();
    // A last `/` or `/.` names the directory itself.
    if s.ends_with(b"/") || s.ends_with(b"/.") {
        let mut out = std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
        if s.ends_with(b"/.") {
            out.push(".");
        } else {
            out.as_mut_os_string().push("/");
        }
        return out;
    }
    match (p.parent(), p.file_name()) {
        (Some(parent), Some(name)) if !parent.as_os_str().is_empty() => {
            match std::fs::canonicalize(parent) {
                Ok(dir) => dir.join(name),
                Err(_) => p.to_path_buf(),
            }
        }
        _ => std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf()),
    }
}

/// The root of the container and the host side of the copy, after the
/// join of the mounts of the payload. `Err` is the line of a refusal.
fn after(b: Before, rootfs: &Path) -> Result<(PathBuf, PathBuf), String> {
    let now = std::fs::metadata(rootfs).ok().map(|m| (m.dev(), m.ino()));
    if now.is_some() && now == b.tree {
        return Ok((rootfs.to_path_buf(), b.outside));
    }
    let Some(host) = b.host else {
        return Err("the root of the host did not open before the join of the container".into());
    };
    unsafe extern "C" {
        fn fchdir(fd: i32) -> i32;
    }
    // SAFETY: a descriptor of a directory that this function owns.
    if unsafe { fchdir(host.as_raw_fd()) } != 0 {
        return Err(format!(
            "the root of the host is not reachable after the join of the container: {}",
            std::io::Error::last_os_error()
        ));
    }
    Ok((PathBuf::from("/"), relative(&b.outside)))
}

/// The host path `p` relative to the host's root, the working directory
/// after the join: `/a/b` is `a/b`, and `/` is `.`. `-` stays.
pub(super) fn relative(p: &Path) -> PathBuf {
    if p == Path::new(super::cp_tar::STREAM) {
        return p.to_path_buf();
    }
    let s = p.as_os_str().as_encoded_bytes();
    let rest = &s[s.iter().take_while(|b| **b == b'/').count()..];
    if rest.is_empty() {
        return PathBuf::from(".");
    }
    // SAFETY: a suffix of the bytes of an `OsStr` after ASCII `/` bytes.
    PathBuf::from(unsafe { std::ffi::OsStr::from_encoded_bytes_unchecked(rest) })
}

#[cfg(test)]
#[test]
fn the_host_side_after_a_join_is_relative_to_the_host_root() {
    // (the host path, the path after the join)
    let cases = [
        ("/a/b", "a/b"),
        ("/a/b/", "a/b/"),
        ("/a/b/.", "a/b/."),
        ("//a", "a"),
        ("/", "."),
        ("-", "-"),
    ];
    for (host, want) in cases {
        assert_eq!(relative(Path::new(host)), PathBuf::from(want), "{host}");
    }
    // A link before the last name resolves on the host; the last name
    // stays, also where it does not exist yet.
    let base = std::env::temp_dir().join(format!("t2182-{}", std::process::id()));
    let real = base.join("real");
    std::fs::create_dir_all(&real).unwrap();
    std::os::unix::fs::symlink(&real, base.join("link")).unwrap();
    std::os::unix::fs::symlink("/nowhere", real.join("last")).unwrap();
    let real = std::fs::canonicalize(&real).unwrap();
    let rows = [
        (base.join("link/new"), real.join("new")),
        (base.join("link/last"), real.join("last")),
        (
            base.join("link/"),
            PathBuf::from(format!("{}/", real.display())),
        ),
        (base.join("link/."), real.join(".")),
    ];
    for (host, want) in rows {
        assert_eq!(resolved(&host), want, "{}", host.display());
    }
    let _ = std::fs::remove_dir_all(&base);
}
