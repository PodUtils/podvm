//! `cp` of a running container of the namespace rung (TODO/cli.md T-2170).
//!
//! Since podcrates `v0.87.0` (T-2128) `pod-enter` enters with `pivot_root`:
//! the mount namespace of the payload holds no path of the host. A join of
//! it (T-1775) lost the host side of the copy (a user), or the kernel
//! refused it (root, EPERM), and `cp` then wrote into the tree under the
//! mounts of the payload, where the payload does not see the file.
//!
//! The root of the payload is a bind of the tree, so `cp` reads and writes
//! the tree from the host. A mount of the payload (its `/tmp`, `/proc`,
//! `/dev`, a volume) hides the tree at its path, and a read-only root
//! (`--read-only`) refuses a write. So a path on or above such a mount,
//! and a copy into a read-only root, are refused by name; the mounts are
//! those of `/proc/PID/mountinfo` of the payload.

use std::path::Path;

/// One mount of the payload: its path in the container, and whether it is
/// read-only.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Mount {
    pub point: String,
    pub read_only: bool,
}

/// The mounts of `/proc/PID/mountinfo` (`text`). A line that does not
/// parse is skipped; the mount point keeps its octal escapes undone
/// (`\040` is a space).
pub(super) fn parse(text: &str) -> Vec<Mount> {
    text.lines()
        .filter_map(|line| {
            let mut fields = line.split(' ');
            let point = fields.nth(4)?;
            let options = fields.next()?;
            Some(Mount {
                point: unescape(point),
                read_only: options.split(',').any(|o| o == "ro"),
            })
        })
        .collect()
}

fn unescape(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        let octal = b
            .get(i + 1..i + 4)
            .filter(|d| d.iter().all(|c| (b'0'..=b'7').contains(c)));
        match (b[i], octal) {
            (b'\\', Some(d)) => {
                out.push((d[0] - b'0') * 64 + (d[1] - b'0') * 8 + (d[2] - b'0'));
                i += 4;
            }
            (c, _) => {
                out.push(c);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// True where `a` is `b` or under it.
fn under(a: &str, b: &str) -> bool {
    a == b || b == "/" || a.strip_prefix(b).is_some_and(|rest| rest.starts_with('/'))
}

/// Why a copy of the container path `path` (resolved in the tree) cannot
/// go through the tree, or `None`. `into`: the copy writes into the
/// container.
pub(super) fn blocked(mounts: &[Mount], path: &str, into: bool) -> Option<String> {
    for m in mounts {
        if m.point == "/" {
            if into && m.read_only {
                return Some("the root of the container is read-only (--read-only)".into());
            }
            continue;
        }
        if under(path, &m.point) {
            return Some(format!(
                "{path} is on the mount {} of the running container",
                m.point
            ));
        }
        if under(&m.point, path) {
            return Some(format!(
                "the mount {} of the running container is under {path}",
                m.point
            ));
        }
    }
    None
}

/// A copy that cannot go through the tree: the line to print, and
/// whether a mount of the run is on the path or under it (T-2170: a join
/// of the mounts of the run can take such a copy, `cp_join`).
pub(super) struct Refused {
    pub line: String,
    pub mount: bool,
}

/// True where a mount of the run other than its root is on the path
/// `path` or under it (T-2170): a join of the mounts of the run reaches
/// it. A write into a read-only root alone is no such case.
fn on_a_mount(mounts: &[Mount], path: &str) -> bool {
    mounts
        .iter()
        .any(|m| m.point != "/" && (under(path, &m.point) || under(&m.point, path)))
}

/// Check a copy of `inside` with the running container `c` of the
/// namespace rung, before it goes through the tree.
pub(super) fn check(
    c: &podvm_supervise::table::Container,
    name: &str,
    inside: &str,
    into: bool,
) -> Result<(), Refused> {
    let line = |line: String| Refused { line, mount: false };
    let tail = "cp reaches the tree of the container only, not the mounts of the \
                payload over it; stop the container for a copy of its tree, or \
                use `podvm exec` (TODO/cli.md T-2170)";
    let mounts = c
        .pid
        // T-2170: after a start again in the namespaces of the run
        // (`cp_join`), the host pid of the payload is the joined one.
        .map(crate::exec::ns::pid_of_run)
        .and_then(|pid| std::fs::read_to_string(format!("/proc/{pid}/mountinfo")).ok())
        .map(|text| parse(&text))
        .filter(|m| !m.is_empty())
        .ok_or_else(|| {
            line(format!(
                "podvm cp: the mounts of {name} do not read; {tail}"
            ))
        })?;
    let root = Path::new(&c.rootfs);
    let host = super::cp_root::in_root(root, inside, into)
        .map_err(|e| line(format!("podvm cp: the copy is refused: {e}")))?;
    let path = super::cp_root::shown(root, &host);
    match blocked(&mounts, &path, into) {
        Some(why) => Err(Refused {
            line: format!("podvm cp: {name}: {why}; {tail}"),
            mount: on_a_mount(&mounts, &path),
        }),
        None => Ok(()),
    }
}

/// TODO/probe.md T-1911: does a copy of `inside` with the running container
/// `c` of the namespace rung go through its tree, with no mount of the run
/// on the path? Such a copy can run in a user namespace with the range.
pub(crate) fn through_tree(
    c: &podvm_supervise::table::Container,
    name: &str,
    inside: &str,
    into: bool,
) -> bool {
    check(c, name, inside, into).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// T-2170: one rule for each path and each mount of a running
    /// payload: a path on or above a mount other than the root is
    /// refused, and a write into a read-only root.
    #[test]
    fn a_path_under_or_above_a_mount_of_the_run_is_refused() {
        let info = "\
53 52 254:0 /store/trees/x/rootfs / rw,relatime - ext4 /dev/vda rw
54 53 0:41 / /tmp rw,relatime - tmpfs tmpfs rw
55 53 0:42 / /proc rw,nosuid - proc proc rw
56 53 254:0 /home/u/data /da\\040ta rw - ext4 /dev/vda rw
";
        let mounts = parse(info);
        assert_eq!(mounts.len(), 4);
        assert_eq!(mounts[3].point, "/da ta");
        let ro = parse("53 52 254:0 /t / ro,relatime - ext4 /dev/vda rw\n");
        for (mounts, path, into, refused) in [
            (&mounts, "/etc/hostname", true, false),
            (&mounts, "/etc/hostname", false, false),
            (&mounts, "/tmpfile", true, false),
            (&mounts, "/tmp", true, true),
            (&mounts, "/tmp/x", false, true),
            (&mounts, "/proc/1/status", false, true),
            (&mounts, "/da ta/f", true, true),
            (&mounts, "/", false, true),
            (&ro, "/etc/x", true, true),
            (&ro, "/etc/x", false, false),
        ] {
            assert_eq!(
                blocked(mounts, path, into).is_some(),
                refused,
                "{path} {into}"
            );
            // T-2170: a refusal that a join of the mounts can take.
            let joins = refused && !(mounts.len() == 1 && into);
            assert_eq!(on_a_mount(mounts, path), joins, "join: {path} {into}");
        }
    }
}
