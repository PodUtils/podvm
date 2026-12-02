//! TODO/enter.md T-1953 (PodUtils/podvm#547), TODO/deps.md T-2128: the
//! `/tmp` of the image and the rung that a run enters.
//!
//! pod-enter mounts its private tmpfs on the `/tmp` of the image. Since
//! podcrates `v0.87.0` (its T-1637) the child makes a missing `/tmp` on the
//! disk, so the image does not choose the rung: a tree with no `/tmp` runs
//! on the namespace rung that the probe selects. A `/tmp` that is a
//! symbolic link or a file is a refusal of pod-enter, never a fallback to
//! chroot. Before `v0.87.0` both sent the run to chroot, and podvm took
//! the same decision here so that the banner and the record named chroot.
//! Now podvm refuses such a tree before the banner and the record, with the
//! words of pod-enter. A fallback that depends on the host at the entry (a
//! mount that the host refuses after the probe) stays pod-enter's, and the
//! foreground run records the rung that its child reports.

/// Why the namespace rung that the probe selects refuses the tree
/// `rootfs`, or `None` where it does not. A forced launch rung, a loader
/// family and an init of the image (`own_entry`) enter by their own path.
pub(super) fn cause(
    entered: podvm_probe::select::Rung,
    userland: bool,
    own_entry: bool,
    rootfs: &str,
) -> Option<String> {
    let tmp = std::path::Path::new(rootfs).join("tmp");
    (entered == podvm_probe::select::Rung::Namespace
        && !userland
        && !own_entry
        && std::fs::symlink_metadata(&tmp).is_ok_and(|m| !m.is_dir()))
    .then(|| {
        format!(
            "the /tmp of the image under {rootfs} is a symbolic link or a file: the namespace \
             rung mounts its tmpfs on a directory there, and the entry does not fall back to \
             chroot"
        )
    })
}

/// [`cause`] for the findings of the probe: `run` and `run -d` are refused
/// at once with 125, before the banner and the record. `create` makes its
/// record as docker does (a container that is never started serves `cp`,
/// `inspect` and `rm`), and pod-enter refuses its `start` with the same
/// words.
pub(super) fn decide(
    verb: &str,
    findings: &podvm_probe::Findings,
    userland: bool,
    own_entry: bool,
    detached: bool,
    rootfs: &str,
) -> std::result::Result<(), i32> {
    let selected = podvm_probe::select::Selection::choose(findings).rung;
    let Some(why) = cause(
        podvm_enter::entered_rung(selected),
        userland,
        own_entry,
        rootfs,
    ) else {
        return Ok(());
    };
    if detached && verb == "create" {
        return Ok(());
    }
    eprintln!("podvm {verb}: {why}");
    Err(podvm_image::error::EXIT_RUNTIME_ERROR)
}

#[cfg(test)]
mod tests {
    use super::cause;
    use podvm_probe::select::Rung;

    /// One rule for each tree: a `/tmp` directory and a missing `/tmp`
    /// (pod-enter makes it) keep the namespace rung; a file and a link are
    /// refused; and an entry of its own, a family or another rung is never
    /// refused by it.
    #[test]
    fn a_tree_whose_tmp_is_a_link_or_a_file_is_refused() {
        let d = std::env::temp_dir().join(format!("podvm-fallback-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let mk = |name: &str| {
            let r = d.join(name);
            std::fs::create_dir_all(&r).unwrap();
            r
        };
        let (none, dir, file, link) = (mk("none"), mk("dir"), mk("file"), mk("link"));
        std::fs::create_dir(dir.join("tmp")).unwrap();
        std::fs::write(file.join("tmp"), b"x").unwrap();
        std::os::unix::fs::symlink("/var/tmp", link.join("tmp")).unwrap();
        let s = |p: &std::path::Path| p.to_str().unwrap().to_string();
        let ns = |p: &std::path::Path| cause(Rung::Namespace, false, false, &s(p));
        assert_eq!(ns(&dir), None);
        assert_eq!(ns(&none), None);
        for bad in [&file, &link] {
            let why = ns(bad).unwrap_or_else(|| panic!("{} runs", bad.display()));
            assert!(why.contains("is a symbolic link or a file"), "{why}");
            assert!(why.contains("does not fall back to chroot"), "{why}");
        }
        for (rung, userland, own) in [
            (Rung::Namespace, true, false),
            (Rung::Namespace, false, true),
            (Rung::Chroot, false, false),
            (Rung::Userland, false, false),
        ] {
            assert_eq!(cause(rung, userland, own, &s(&link)), None, "{rung:?}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}
