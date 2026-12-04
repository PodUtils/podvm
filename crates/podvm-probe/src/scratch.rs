//! TODO/cli.md T-2250 (QA-B43-02): the device nodes that the census of
//! `pod-hostprobe` makes in `/tmp`, removed after each run of the probe.
//!
//! The census makes `/tmp/nodprobe-RANDOM` (a character device 1:3) and
//! `/tmp/wprobe-RANDOM` (the whiteout 0:0), and removes each one at once.
//! Where that removal fails (a child that ended between the two calls, a
//! host that refused the unlink), the node stayed in the shared `/tmp`, and
//! each later probe added one. podvm removes each such node of its own
//! effective uid after each run of the probe, also a node of an earlier
//! run. The census uses a node only for the verdict of the `mknod` call
//! itself, so the removal of a node of a probe that runs at the same time
//! changes no verdict.
//!
//! The base `/tmp` is pod-hostprobe's, not a setting (podcrates `v0.89.0`):
//! the request for a scratch directory of the caller goes to podcrates.

use std::os::unix::fs::{FileTypeExt, MetadataExt};
use std::path::{Path, PathBuf};

/// The directory of the scratch nodes of the census.
pub const DIR: &str = "/tmp";

/// The prefix of each scratch node of the census and its device number
/// (`makedev(major, minor)` as the kernel packs it for the two).
pub const NODES: [(&str, u64); 2] = [("nodprobe-", 0x103), ("wprobe-", 0)];

/// The length of the random part of a scratch name (pod-core's
/// `new_temp_with`: 16 hexadecimal digits).
const RANDOM_LEN: usize = 16;

/// What one sweep did.
#[derive(Debug, Default)]
pub struct Swept {
    pub removed: Vec<PathBuf>,
    /// Each node that matched and did not go, with the error of the unlink.
    pub kept: Vec<(PathBuf, std::io::Error)>,
}

/// True where an entry of [`DIR`] is a scratch node of the census that
/// belongs to `euid`: the name `PREFIX-HEX16`, a character device with the
/// number of that prefix, and the owner `euid`. Nothing else is touched: a
/// file of another user, a regular file or a node of another number keeps
/// its place.
pub fn is_scratch_node(name: &str, chr: bool, rdev: u64, owner: u32, euid: u32) -> bool {
    chr && owner == euid
        && NODES.iter().any(|(prefix, dev)| {
            *dev == rdev
                && name.strip_prefix(prefix).is_some_and(|r| {
                    r.len() == RANDOM_LEN && r.bytes().all(|b| b.is_ascii_hexdigit())
                })
        })
}

/// Remove each scratch node of `euid` in `dir` with `unlink`.
pub fn sweep_in(dir: &Path, euid: u32, unlink: &dyn Fn(&Path) -> std::io::Result<()>) -> Swept {
    remove_each(scratch_nodes(dir, euid), unlink)
}

/// The scratch nodes of `euid` in `dir` ([`is_scratch_node`]). A directory
/// that does not read has none.
pub fn scratch_nodes(dir: &Path, euid: u32) -> Vec<PathBuf> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter(|e| {
            let name = e.file_name();
            // `symlink_metadata`: a link with a scratch name is not a node.
            name.to_str().is_some_and(|name| {
                std::fs::symlink_metadata(e.path()).is_ok_and(|m| {
                    is_scratch_node(
                        name,
                        m.file_type().is_char_device(),
                        m.rdev(),
                        m.uid(),
                        euid,
                    )
                })
            })
        })
        .map(|e| e.path())
        .collect()
}

/// One unlink for each of `paths`: a node that does not go is reported in
/// [`Swept::kept`], never tried again in a loop; a node that another
/// process removed first is no failure.
fn remove_each(paths: Vec<PathBuf>, unlink: &dyn Fn(&Path) -> std::io::Result<()>) -> Swept {
    let mut swept = Swept::default();
    for path in paths {
        match unlink(&path) {
            Ok(()) => swept.removed.push(path),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => {}
            Err(err) => swept.kept.push((path, err)),
        }
    }
    swept
}

/// [`sweep_in`] of [`DIR`] for the effective uid of this process.
pub fn sweep() -> Swept {
    sweep_in(Path::new(DIR), effective_uid(), &|p| {
        std::fs::remove_file(p)
    })
}

/// The effective uid of this process.
fn effective_uid() -> u32 {
    // SAFETY: geteuid(2) takes no argument and cannot fail.
    let r =
        unsafe { pod_hostprobe::sys::syscall6(pod_hostprobe::sys::SYS_GETEUID, 0, 0, 0, 0, 0, 0) };
    u32::try_from(r).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One table of the entries of `/tmp` that the sweep meets: only a
    /// character device of the census's name and number that belongs to the
    /// caller goes.
    #[test]
    fn only_a_census_node_of_the_caller_is_a_scratch_node() {
        let hex = "0123456789abcdef";
        // (name, character device, rdev, owner, removed)
        let rows: [(String, bool, u64, u32, bool); 11] = [
            (format!("nodprobe-{hex}"), true, 0x103, 1000, true),
            (format!("wprobe-{hex}"), true, 0, 1000, true),
            (format!("nodprobe-{hex}"), true, 0x103, 1001, false),
            (format!("nodprobe-{hex}"), false, 0, 1000, false),
            (format!("nodprobe-{hex}"), true, 0, 1000, false),
            (format!("wprobe-{hex}"), true, 0x103, 1000, false),
            ("nodprobe".into(), true, 0x103, 1000, false),
            ("nodprobe-0123".into(), true, 0x103, 1000, false),
            ("nodprobe-0123456789abcdeg".into(), true, 0x103, 1000, false),
            (format!("execprobe-{hex}"), true, 0x103, 1000, false),
            (format!("nodprobe-{hex}.x"), true, 0x103, 1000, false),
        ];
        for (name, chr, rdev, owner, want) in rows {
            assert_eq!(
                is_scratch_node(&name, chr, rdev, owner, 1000),
                want,
                "{name} {chr} {rdev:#x} {owner}"
            );
        }
    }

    /// The paths of the removal: a node goes; a node whose unlink fails is
    /// reported once and kept; a node that another process removed first
    /// is no failure. Each path takes one unlink.
    #[test]
    fn each_node_takes_one_unlink_and_a_failure_is_reported() {
        use std::io::ErrorKind::{NotFound, PermissionDenied, ResourceBusy};
        for (err, removed, kept) in [
            (None, 1, 0),
            (Some(PermissionDenied), 0, 1),
            (Some(ResourceBusy), 0, 1),
            (Some(NotFound), 0, 0),
        ] {
            let calls = std::cell::Cell::new(0);
            let unlink = |_: &Path| {
                calls.set(calls.get() + 1);
                err.map_or(Ok(()), |k| Err(std::io::Error::from(k)))
            };
            let got = remove_each(
                vec![PathBuf::from("/tmp/nodprobe-0123456789abcdef")],
                &unlink,
            );
            assert_eq!(
                (got.removed.len(), got.kept.len(), calls.get()),
                (removed, kept, 1),
                "{err:?}"
            );
        }
    }

    /// The listing on a real directory: a directory that does not read has
    /// no node, a regular file with a scratch name is not one, and, where
    /// this test may make a device node (uid 0), a node of the census is
    /// found and removed.
    #[test]
    fn the_listing_finds_only_device_nodes() {
        let mut r = [0u8; 8];
        std::io::Read::read_exact(&mut std::fs::File::open("/dev/urandom").unwrap(), &mut r)
            .unwrap();
        let tag: String = r.iter().map(|b| format!("{b:02x}")).collect();
        let d = std::env::temp_dir().join(format!("podvm-t2250-scratch-{tag}"));
        std::fs::create_dir_all(&d).unwrap();
        let me = std::fs::metadata(&d).unwrap().uid();
        assert!(scratch_nodes(&d.join("absent"), me).is_empty());
        std::fs::write(d.join("nodprobe-0123456789abcdef"), b"").unwrap();
        assert!(scratch_nodes(&d, me).is_empty());
        let node = d.join("nodprobe-fedcba9876543210");
        let made = std::process::Command::new("mknod")
            .args(["-m", "0600"])
            .arg(&node)
            .args(["c", "1", "3"])
            .status()
            .is_ok_and(|s| s.success());
        if made {
            assert_eq!(scratch_nodes(&d, me), vec![node.clone()]);
            assert_eq!(
                sweep_in(&d, me, &|p| std::fs::remove_file(p)).removed,
                vec![node.clone()]
            );
            assert!(!node.exists());
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}
