//! TODO/supervise.md T-2201: the leaf of the cgroup of a detached run
//! holds the payload alone.
//!
//! `run -d --memory N` moves podvm into its leaf `podvm-ID` before the
//! launcher is forked, so that the payload inherits it. Before, the
//! launcher stayed in the leaf for the whole run. Where the payload passes
//! N, the kernel can give two OOM events some milliseconds apart: the
//! first kills the payload, and the second comes before its memory is
//! free, when the launcher is the largest task left. The killer then takes
//! the launcher, which writes no end into the record and none into the
//! `--report` (experiment 459, clause 5, one of four runs). The incus tier
//! has the same lesson for its PID 1 (`incus/oom.rs`, TODO/machine.md
//! T-2077).
//!
//! So the launcher leaves the leaf right after the payload is spawned, as
//! a foreground `run` does, and `run -d` leaves it after the start. Each
//! keeps the path of the leaf and reads its OOM kills into the report. The
//! leaf stays after the end, as before, and the next run with a limit
//! removes it where it is empty (`run/cgroup.rs`, `sweep`).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// The leaf of this run and the cgroup that podvm came from.
static NOTED: Mutex<Option<(PathBuf, PathBuf)>> = Mutex::new(None);

/// Keep the leaf of this run and the cgroup that podvm came from, for the
/// launcher that this process forks.
pub fn note(leaf: &Path, home: &Path) {
    if let Ok(mut n) = NOTED.lock() {
        *n = Some((leaf.to_path_buf(), home.to_path_buf()));
    }
}

/// The leaf of this run, where [`note`] kept one.
pub fn noted() -> Option<PathBuf> {
    NOTED.lock().ok()?.as_ref().map(|(leaf, _)| leaf.clone())
}

/// Move this process out of the leaf, back to the cgroup that podvm came
/// from; the payload and its children stay in the leaf. The leaf where
/// [`note`] kept one. A move that the kernel refuses leaves this process in
/// the leaf, as before T-2201: the run goes on.
pub fn leave() -> Option<PathBuf> {
    let (leaf, home) = NOTED.lock().ok()?.clone()?;
    let _ = std::fs::write(home.join("cgroup.procs"), "0");
    Some(leaf)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// T-2201: the launcher leaves for the cgroup that podvm came from (a
    /// `0` in its `cgroup.procs`) and keeps the path of the leaf; with no
    /// leaf noted it moves nowhere.
    #[test]
    fn the_launcher_leaves_the_leaf_and_keeps_its_path() {
        let d = std::env::temp_dir().join(format!("podvm-t2201-{}", crate::new_id()));
        let (leaf, home) = (d.join("podvm-abc"), d.join("home"));
        std::fs::create_dir_all(&home).unwrap();
        assert_eq!(leave(), None, "no leaf noted");
        assert!(!home.join("cgroup.procs").exists());
        note(&leaf, &home);
        assert_eq!(noted(), Some(leaf.clone()));
        assert_eq!(leave(), Some(leaf.clone()));
        assert_eq!(
            std::fs::read_to_string(home.join("cgroup.procs")).unwrap(),
            "0"
        );
        // A move that fails (no such cgroup) keeps the path for the report.
        std::fs::remove_dir_all(&d).unwrap();
        assert_eq!(leave(), Some(leaf));
    }
}
