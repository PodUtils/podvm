//! The directory form of `--tmpfs` (TODO/cli.md T-1655): an empty writable
//! directory of the store for a run whose entry mounts no tmpfs.
//!
//! PodUtils/podvm#529 and the parallel runs of TODO/image.md T-1952: the
//! directories of a run were `STORE/tmpfs/PID`, and each foreground run is
//! pid 2 in a PID namespace of its own (TODO/probe.md T-1909), so two runs
//! at once shared one directory and each removed the files of the other.
//! Now each run has `STORE/tmpfs/run-RANDOM` (`pod_core::files`), with a
//! lock file that the run holds until it ends. A directory whose lock is
//! free and that is older than `STAGING_AGE` was left by a run that a kill
//! ended, and the next run removes it.

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use podvm_image::error::{EXIT_FLAG_ERROR, EXIT_RUNTIME_ERROR};
use podvm_image::store::Lock;

use super::super::Opts;

/// The prefix of the directory of one run under `STORE/tmpfs`.
const PREFIX: &str = "run";
/// The lock file in the directory of one run.
const LOCK: &str = ".lock";

/// The directory of the `--tmpfs` directories of this process, and the lock
/// that keeps it from the sweep of another run.
struct RunDir {
    path: PathBuf,
    _lock: Lock,
}

/// One for each store that this process ran in (a test opens several).
static RUN_DIR: Mutex<Vec<RunDir>> = Mutex::new(Vec::new());

/// The directory of the `--tmpfs` directories of this run, made on the first
/// call: `STORE/tmpfs/run-RANDOM`, locked. `Err` is the line of the failure.
fn base(store: &podvm_image::Store) -> Result<PathBuf, String> {
    let mut slot = RUN_DIR.lock().unwrap_or_else(|p| p.into_inner());
    let parent = store.root().join("tmpfs");
    if let Some(d) = slot.iter().find(|d| d.path.starts_with(&parent)) {
        return Ok(d.path.clone());
    }
    std::fs::create_dir_all(&parent).map_err(|e| format!("{}: {e}", parent.display()))?;
    sweep(&parent);
    let path = pod_core::files::new_temp_dir(&parent, PREFIX)
        .map_err(|e| format!("{}: a new directory: {e}", parent.display()))?;
    let lock_path = path.join(LOCK);
    let lock = match Lock::try_exclusive(&lock_path) {
        Ok(Some(l)) => l,
        Ok(None) => {
            let _ = std::fs::remove_dir_all(&path);
            return Err(format!(
                "{}: another process holds the lock of a new directory",
                lock_path.display()
            ));
        }
        Err(e) => {
            let _ = std::fs::remove_dir_all(&path);
            return Err(format!("{}: {}", lock_path.display(), e.chain()));
        }
    };
    slot.push(RunDir {
        path: path.clone(),
        _lock: lock,
    });
    Ok(path)
}

/// Remove each directory of `parent` that a run left: its name is
/// `run-...`, it is older than `STAGING_AGE`, and no process holds its lock.
/// A directory that a live run holds stays. Each failure leaves the
/// directory: the sweep is a second chance, not a step of the run.
fn sweep(parent: &Path) {
    let Ok(entries) = std::fs::read_dir(parent) else {
        return;
    };
    for e in entries.flatten() {
        let name = e.file_name();
        let left = name
            .to_str()
            .is_some_and(|n| n.starts_with(&format!("{PREFIX}-")));
        let dir = e.path();
        let is_dir = e.file_type().is_ok_and(|t| t.is_dir());
        if !left
            || !is_dir
            || !podvm_image::store::abandoned_by_age(&dir, podvm_image::store::STAGING_AGE)
        {
            continue;
        }
        if let Ok(Some(held)) = Lock::try_exclusive_existing(&dir.join(LOCK)) {
            let _ = std::fs::remove_dir_all(&dir);
            drop(held);
        }
    }
}

#[cfg(test)]
pub(super) fn sweep_for_test(parent: &Path) {
    sweep(parent)
}

/// Is `host` a directory of [`add`] (`STORE/tmpfs/run-RANDOM/N`)? A rule of
/// the path alone, so that `exec` and the bind of pid 2 name a volume of a
/// `--tmpfs` by its flag too (PodUtils/podvm#529).
pub(crate) fn is_run_dir(host: &str) -> bool {
    let p = Path::new(host);
    let n = p.file_name().and_then(|n| n.to_str());
    let run = p
        .parent()
        .and_then(|r| r.file_name())
        .and_then(|n| n.to_str());
    let top = p
        .parent()
        .and_then(Path::parent)
        .and_then(|t| t.file_name());
    n.is_some_and(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()))
        && run.is_some_and(|r| r.starts_with(&format!("{PREFIX}-")))
        && top.is_some_and(|t| t == "tmpfs")
}

/// Remove the `--tmpfs` directories of this run in `store` at its end
/// (TODO/cli.md T-1655), and their lock.
pub(crate) fn remove(store: &podvm_image::Store) {
    let parent = store.root().join("tmpfs");
    let mut slot = RUN_DIR.lock().unwrap_or_else(|p| p.into_inner());
    if let Some(i) = slot.iter().position(|d| d.path.starts_with(&parent)) {
        let d = slot.remove(i);
        let _ = std::fs::remove_dir_all(&d.path);
    }
}

/// [`remove`], then `code`: a run that `prepare` refused after it made the
/// directories removes them at once, not by the sweep of a later run.
pub(crate) fn removed(store: &podvm_image::Store, code: i32) -> i32 {
    remove(store);
    code
}

/// Why `--tmpfs GUEST` cannot be a path of this run, or `None`.
/// PodUtils/podvm#529: these refusals named the directory of the store as a
/// `-v`. A volume at the same guest path is refused (a path takes one
/// mount), and so is a path of the image that is there and is not a
/// directory. A symbolic link of the image is not followed here: the bind
/// or the mount of the entry gives its own refusal.
pub(super) fn fault(
    guest: &str,
    volumes: &[podvm_enter::userland::Volume],
    rootfs: &Path,
) -> Option<String> {
    let parts: Vec<&str> = guest.split('/').filter(|p| !p.is_empty()).collect();
    if parts.iter().any(|p| *p == "." || *p == "..") {
        return Some("the path holds a . or .. part".to_string());
    }
    if let Some(v) = volumes
        .iter()
        .find(|v| v.guest.trim_end_matches('/') == guest)
    {
        return Some(format!(
            "-v {}:{} has the same guest path, and a path takes one mount",
            v.host, v.guest
        ));
    }
    let mut at = rootfs.to_path_buf();
    for (i, part) in parts.iter().enumerate() {
        at.push(part);
        match std::fs::symlink_metadata(&at) {
            Err(_) => return None, // the entry makes a path that is not there
            Ok(m) if m.file_type().is_symlink() => return None,
            Ok(m) if !m.is_dir() => {
                let shown = format!("/{}", parts[..=i].join("/"));
                return Some(format!(
                    "{shown} of the image is not a directory, and a tmpfs is one"
                ));
            }
            Ok(_) => {}
        }
    }
    None
}

/// [`fault`] for each `--tmpfs` of `o`, as one line and the flag-error exit.
pub(crate) fn check(verb: &str, o: &Opts, rootfs: &Path) -> Result<(), i32> {
    for guest in &o.tmpfs {
        if let Some(why) = fault(guest, &o.volumes, rootfs) {
            eprintln!("podvm {verb}: --tmpfs {guest}: {why}");
            return Err(EXIT_FLAG_ERROR);
        }
    }
    Ok(())
}

/// Make an empty writable directory for each `--tmpfs` that is left after
/// [`super::take`] and add it to the volumes of the run. TODO/cli.md T-1655.
/// It is a directory of the store, not a mount: its size and its mount
/// options are not enforced, and the row says so. A detached run refuses
/// it by name, because nothing would remove the directory at its end.
pub(crate) fn add(verb: &str, store: &podvm_image::Store, o: &mut Opts) -> Result<(), i32> {
    if o.tmpfs.is_empty() {
        return Ok(());
    }
    if o.detach || verb == "create" {
        eprintln!(
            "podvm {verb}: --tmpfs {} is refused for a detached container on this entry: \
             only the namespace rung mounts a tmpfs, and podvm would make a directory of the \
             run that it removes when a foreground run ends (TODO/cli.md T-1655)",
            o.tmpfs[0]
        );
        return Err(EXIT_FLAG_ERROR);
    }
    let base = base(store).map_err(|why| {
        eprintln!("podvm {verb}: --tmpfs: {why}");
        EXIT_RUNTIME_ERROR
    })?;
    for (i, guest) in o.tmpfs.clone().iter().enumerate() {
        let dir = base.join(i.to_string());
        if let Err(e) = std::fs::create_dir(&dir) {
            eprintln!("podvm {verb}: --tmpfs {guest}: {}: {e}", dir.display());
            return Err(EXIT_RUNTIME_ERROR);
        }
        super::give_mode(verb, guest, &dir, o)?; // T-2070
        o.volumes.push(podvm_enter::userland::Volume {
            guest: guest.clone(),
            host: dir.display().to_string(),
        });
    }
    Ok(())
}
