//! TODO/cli.md T-2181 (QA-B42-01): the binds of `/dev/pts` and `/dev/ptmx`
//! that a run with `-t` adds to the volumes of its plan, split out of
//! `run/pty.rs` (TODO/gate.md T-1674).

/// TODO/cli.md T-2181 (QA-B42-01): the binds that give the tree of a run
/// with `-t` the devpts instance of its slave, where podvm owns a user
/// namespace (`own`): `/dev/pts` of podvm's mount namespace, which holds
/// the instance of [`Pty::open`], on the `/dev/pts` of the tree, and its
/// `ptmx` on the `/dev/ptmx` of the tree. pod-enter mounts a new instance
/// on the `/dev/pts` of a tree in a user namespace (podcrates `v0.87.0`),
/// so with no bind the name of the slave resolves in no instance of the
/// payload, and `ttyname` fails ("not a tty"). The binds are volumes of the
/// plan, which pod-enter binds after its own mounts.
///
/// The tree takes no bind where its `/dev/pts` is no directory or a link
/// (pod-enter mounts nothing there), and no `ptmx` bind where its
/// `/dev/ptmx` is a link (`pts/ptmx` of the image follows the bind of
/// `/dev/pts`) or is missing.
/// TODO/enter.md T-2196: and no bind that shares a path with a volume of
/// the caller (`volumes`, the guest paths of the plan): the volume wins, as
/// in docker, and a bind after it would make its mount point (a directory
/// `pts`, a file `ptmx`) in the caller's directory.
pub fn pts_binds(
    rootfs: &std::path::Path,
    own: bool,
    volumes: &[&str],
) -> Vec<podvm_enter::VolumeBind> {
    let kind = |p: &str| std::fs::symlink_metadata(rootfs.join(p)).map(|m| m.file_type());
    if !own || !kind("dev/pts").is_ok_and(|t| t.is_dir()) {
        return Vec::new();
    }
    let at_or_under = |a: &str, b: &str| {
        let (a, b) = (a.trim_end_matches('/'), b.trim_end_matches('/'));
        a.strip_prefix(b)
            .is_some_and(|r| r.is_empty() || r.starts_with('/'))
    };
    let free = |guest: &str| {
        !volumes
            .iter()
            .any(|v| at_or_under(guest, v) || at_or_under(v, guest))
    };
    let bind = |host: &str, guest: &str| podvm_enter::VolumeBind {
        host: host.into(),
        guest: guest.into(),
        ..Default::default()
    };
    let mut out = Vec::new();
    if free("/dev/pts") {
        out.push(bind("/dev/pts", "/dev/pts"));
    }
    if free("/dev/ptmx") && kind("dev/ptmx").is_ok_and(|t| !t.is_symlink() && !t.is_dir()) {
        out.push(bind("/dev/pts/ptmx", "/dev/ptmx"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// TODO/cli.md T-2181 (QA-B42-01): one rule for each shape of the
    /// `/dev` of a tree: where podvm owns a user namespace and the tree has
    /// a `/dev/pts` directory, the tree takes podvm's `/dev/pts`, and its
    /// `ptmx` where `/dev/ptmx` is a node or a file; else no bind.
    /// TODO/enter.md T-2196: no bind shares a path with a volume.
    #[test]
    fn the_tree_of_run_t_gets_the_devpts_of_its_slave() {
        // (own user namespace, dev/pts, dev/ptmx, the volumes, the guest paths)
        #[derive(Clone, Copy)]
        enum Is {
            Dir,
            File,
            Link,
            None,
        }
        type Row = (
            bool,
            Is,
            Is,
            &'static [&'static str],
            &'static [&'static str],
        );
        let both: &[&str] = &["/dev/pts", "/dev/ptmx"];
        let no: &[&str] = &[];
        let cases: [Row; 15] = [
            (true, Is::Dir, Is::File, no, both),
            (true, Is::Dir, Is::Link, no, &["/dev/pts"]),
            (true, Is::Dir, Is::None, no, &["/dev/pts"]),
            (true, Is::Dir, Is::Dir, no, &["/dev/pts"]),
            (true, Is::Link, Is::File, no, &[]),
            (true, Is::File, Is::File, no, &[]),
            (true, Is::None, Is::None, no, &[]),
            (false, Is::Dir, Is::File, no, &[]),
            (true, Is::Dir, Is::File, &["/dev"], &[]),
            (true, Is::Dir, Is::File, &["/dev/"], &[]),
            (true, Is::Dir, Is::File, &["/dev/pts"], &["/dev/ptmx"]),
            (true, Is::Dir, Is::File, &["/dev/pts/x"], &["/dev/ptmx"]),
            (true, Is::Dir, Is::File, &["/dev/ptmx"], &["/dev/pts"]),
            (true, Is::Dir, Is::File, &["/dev/ptsx", "/dev/shm"], both),
            (true, Is::Dir, Is::File, &["/data", "/tmp"], both),
        ];
        let base = std::env::temp_dir().join(format!("t2181-{}", std::process::id()));
        for (i, (own, pts, ptmx, volumes, want)) in cases.into_iter().enumerate() {
            let root = base.join(i.to_string());
            std::fs::create_dir_all(root.join("dev")).unwrap();
            for (name, is) in [("dev/pts", pts), ("dev/ptmx", ptmx)] {
                let p = root.join(name);
                match is {
                    Is::Dir => std::fs::create_dir(&p).unwrap(),
                    Is::File => std::fs::write(&p, b"").unwrap(),
                    Is::Link => std::os::unix::fs::symlink("/proc", &p).unwrap(),
                    Is::None => {}
                }
            }
            let got: Vec<String> = pts_binds(&root, own, volumes)
                .into_iter()
                .map(|b| b.guest)
                .collect();
            assert_eq!(got, want, "row {i}");
        }
        let _ = std::fs::remove_dir_all(&base);
    }
}
