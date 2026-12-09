//! TODO/cli.md T-1747 (PodUtils/podrunner#110, ask V-3 of podswarm):
//! `--memory`, `--cpus` and `--pids-limit` on the native tiers, by cgroup2
//! where the host delegates a subtree to the caller (`pod_hostprobe::cgroup`,
//! podcrates `v0.51.0`).
//!
//! podvm makes one leaf `podvm-ID` for the run under the delegated
//! directory, writes `memory.max`, `cpu.max` and `pids.max`, and moves
//! itself into it (`0` to `cgroup.procs`) before the payload or its
//! launcher is forked, so that each process of the run inherits it. podvm
//! and the launcher of `run -d` leave the leaf right after the spawn, so
//! that an OOM event of the leaf takes no process but the payload's
//! (TODO/supervise.md T-2201). At its
//! exit, podvm names an OOM kill of the leaf (`memory.events`), moves back
//! and removes the leaf; the leaf of a detached run stays until its
//! processes ended, and the next use removes each empty `podvm-*` leaf
//! (`rmdir` refuses a cgroup with a process).
//!
//! ⛔ No cgroup outside a delegated subtree, and no flag as a silent no-op:
//! each case that cannot hold the limit refuses by name (exit 125).

use std::path::{Path, PathBuf};
use std::sync::Mutex;

use podvm_image::error::EXIT_FLAG_ERROR;
use podvm_probe::cgroup;
use podvm_probe::leaf;

/// The leaf of this run, the cgroup that podvm came from, and its pid.
static LEAF: Mutex<Option<(PathBuf, PathBuf, u32)>> = Mutex::new(None);
/// What [`limits`] found: the delegated directory, the cgroup of podvm,
/// and the files of the leaf, for [`apply`].
type Plan = (PathBuf, PathBuf, Vec<(&'static str, String)>);
static PLAN: Mutex<Option<Plan>> = Mutex::new(None);

unsafe extern "C" {
    fn atexit(f: extern "C" fn()) -> i32;
}

fn refuse(verb: &str, why: &str) -> i32 {
    eprintln!(
        "podvm {verb}: --memory, --cpus and --pids-limit need a delegated cgroup2 subtree: \
         {why}; the incus tier (--podvm-tier=incus) holds them as limits of the instance, \
         and --ulimit nproc= and --ulimit as= hold on each tier (TODO/cli.md T-1747)"
    );
    EXIT_FLAG_ERROR
}

/// The files of the leaf for the limits of `run` (flag, incus key, incus
/// value, as `parse::limits::incus_limit` gives them).
pub(crate) fn files(limits: &[(String, &'static str, String)]) -> Vec<(&'static str, String)> {
    let mut out: Vec<(&'static str, String)> = limits
        .iter()
        .filter_map(|(_, key, value)| match *key {
            "limits.memory" => Some(("memory.max", value.trim_end_matches('B').to_string())),
            "limits.cpu" => value
                .parse::<u64>()
                .ok()
                .map(|n| ("cpu.max", format!("{} 100000", n * 100_000))),
            "limits.cpu.allowance" => value
                .trim_end_matches('%')
                .parse::<u64>()
                .ok()
                .map(|p| ("cpu.max", format!("{} 100000", p * 1000))),
            "limits.processes" => Some(("pids.max", value.clone())),
            _ => None,
        })
        .collect();
    // docker's default: `--memory` with no `--memory-swap` allows as much
    // swap as memory. With no swap limit, a payload over `memory.max` goes
    // to swap and is not killed (run 43754060132: 200 MB held under 32 MiB,
    // with a swap file of 3 GiB on the runner).
    if let Some((_, m)) = out.iter().find(|(f, _)| *f == "memory.max") {
        let m = m.clone();
        out.push(("memory.swap.max", m));
    }
    out
}

/// Make the controllers of `needed` reach a child of `dir`: they are in its
/// `cgroup.subtree_control`, or this process writes them there.
fn give_controllers(dir: &Path, needed: &[&str]) -> Result<(), (leaf::Why, String)> {
    let control = dir.join("cgroup.subtree_control");
    let on = std::fs::read_to_string(&control).unwrap_or_default();
    let missing: Vec<String> = needed
        .iter()
        .filter(|n| !on.split_whitespace().any(|w| w == **n))
        .map(|n| format!("+{n}"))
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    let words = missing.join(" ");
    std::fs::write(&control, &words).map_err(|e| leaf::refused_write(&control, &words, &e))
}

/// Remove each empty `podvm-*` leaf under `dir`: a detached run that ended.
fn sweep(dir: &Path) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return;
    };
    for e in rd.flatten() {
        if e.file_name().to_string_lossy().starts_with("podvm-") {
            // EBUSY where a process is in it: the run goes on.
            let _ = std::fs::remove_dir(e.path());
        }
    }
}

/// The answer of `tier` alone to the limits, or `None` where the host
/// decides (a native tier). TODO/cli.md T-2292: the table of the flags is
/// checked against it.
pub(super) fn tier_rule(
    verb: &str,
    tier: crate::tier::Tier,
    limits: &[(String, &'static str, String)],
) -> Option<Result<(), i32>> {
    use crate::tier::Tier;
    if limits.is_empty() {
        return Some(Ok(()));
    }
    // TODO/machine.md T-1964, T-1968: the size of a root disk is a device
    // of an incus instance or the sized disk of a machine guest; no other
    // tier has one to size.
    if tier != Tier::Machine
        && limits
            .iter()
            .any(|(_, k, _)| *k == super::parse::limits::ROOT_SIZE)
    {
        eprintln!(
            "podvm {verb}: --storage-opt size= sizes the root disk of an instance of the \
             incus tier (--podvm-tier=incus) or the disk of a guest of the machine tier \
             (--podvm-tier=machine); this tier has no root disk to size \
             (TODO/machine.md T-1964, T-1968)"
        );
        return Some(Err(EXIT_FLAG_ERROR));
    }
    // PodUtils/podrunner#296 ask 4 (TODO/machine.md T-1967): the init of a
    // machine guest holds `--pids-limit` in a cgroup of the guest, and asks
    // 5 (T-1968): the guest has a disk of `--storage-opt size=`. The pvm
    // tier (T-2112) has the same init.
    if matches!(tier, Tier::Machine | Tier::Pvm) {
        let rest: Vec<_> = limits
            .iter()
            .filter(|(_, k, _)| *k != "limits.processes" && *k != super::parse::limits::ROOT_SIZE)
            .cloned()
            .collect();
        return Some(super::parse::limits::refuse_off_incus(verb, &rest));
    }
    if matches!(tier, Tier::Incus | Tier::Runsc | Tier::Unkernel) {
        return Some(super::parse::limits::refuse_off_incus(verb, limits));
    }
    None
}

/// Early in `prepare`, before anything is fetched: the guest tiers refuse
/// the limits (the machine tier takes `--podvm-mem` and `--podvm-cpus`);
/// a native tier checks the delegation and enables the controllers, or
/// refuses by name.
pub(super) fn limits(
    verb: &str,
    tier: crate::tier::Tier,
    limits: &[(String, &'static str, String)],
) -> Result<(), i32> {
    if let Some(r) = tier_rule(verb, tier, limits) {
        return r;
    }
    if verb == "create" {
        return Err(refuse(
            verb,
            "podvm makes the leaf when the payload starts, and `create` starts none; \
             `run` and `run -d` hold the limits",
        ));
    }
    let files = files(limits);
    let needed: Vec<&str> = files
        .iter()
        .map(|(f, _)| f.split('.').next().unwrap_or(f))
        .collect();
    // TODO/probe.md T-2115: the decision of `probe --json` (key
    // `cgroup`), with the write of the controllers.
    let leg = cgroup::probe();
    let place = leaf::decide(
        &leg,
        Path::new(cgroup::ROOT),
        &needed,
        &leaf::holds_process,
        &mut |d: &Path, n: &[&str]| give_controllers(d, n),
    )
    .map_err(|r| refuse(verb, &r.detail))?;
    let (target, home) = (place.dir, place.home);
    sweep(&target);
    if let Ok(mut p) = PLAN.lock() {
        *p = Some((target, home, files));
    }
    Ok(())
}

/// Right before the payload (or its launcher) is forked: the leaf of the
/// run, its limits, and podvm in it. Nothing where [`limits`] planned none.
pub(super) fn apply(verb: &str) -> Result<(), i32> {
    let Some((path, home, files)) = PLAN.lock().ok().and_then(|mut p| p.take()) else {
        return Ok(());
    };
    let id = podvm_supervise::new_id();
    let leaf = path.join(format!("podvm-{}", id.get(..12).unwrap_or(&id)));
    let made = std::fs::create_dir(&leaf).and_then(|()| {
        for (file, value) in &files {
            // A kernel with no swap accounting has no memory.swap.max.
            if *file == "memory.swap.max" && !leaf.join(file).exists() {
                continue;
            }
            std::fs::write(leaf.join(file), value)?;
        }
        std::fs::write(leaf.join("cgroup.procs"), "0")
    });
    if let Err(e) = made {
        let _ = std::fs::remove_dir(&leaf);
        return Err(refuse(verb, &format!("{}: {e}", leaf.display())));
    }
    // TODO/supervise.md T-2201: the launcher of `run -d` leaves the leaf
    // after the spawn of the payload, and reads it for the report.
    podvm_supervise::leaf::note(&leaf, &home);
    if let Ok(mut l) = LEAF.lock() {
        *l = Some((leaf, home, std::process::id()));
    }
    // SAFETY: a handler with no arguments, for the life of the process.
    unsafe { atexit(release) };
    Ok(())
}

/// Right after the payload is spawned: podvm leaves the leaf, so that its
/// own threads and memory do not count against the limits of the payload
/// (`pids.max` counts threads). The payload and each of its children stay.
pub(crate) fn leave() {
    let Some((_, home, pid)) = LEAF.lock().ok().and_then(|l| l.clone()) else {
        return;
    };
    if pid == std::process::id() {
        let _ = std::fs::write(home.join("cgroup.procs"), "0");
    }
}

/// TODO/supervise.md T-2201: `run -d` after the start of its launcher.
/// podvm leaves the leaf, so that an OOM event of the leaf cannot take it,
/// and the handler at the exit of podvm then does nothing: the leaf stays
/// for the report of the launcher, and the next run with a limit removes it
/// where it is empty ([`sweep`]).
pub(crate) fn hand_over() {
    let Some((_, home, pid)) = LEAF.lock().ok().and_then(|mut l| l.take()) else {
        return;
    };
    if pid == std::process::id() {
        let _ = std::fs::write(home.join("cgroup.procs"), "0");
    }
}

/// TODO/supervise.md T-1969: the OOM kills of the leaf of this run, for
/// the run report; `None` where the run has no leaf.
pub fn oom_kills() -> Option<u64> {
    let leaf = LEAF
        .lock()
        .ok()
        .and_then(|l| l.as_ref().map(|l| l.0.clone()));
    match leaf {
        Some(leaf) => pod_hostprobe::usage::oom_kills_of(&leaf),
        None => GUEST_OOM.get().copied(),
    }
}

/// The OOM kills that a machine guest gave with its exit marker
/// (TODO/machine.md T-1969): the count of the guest's kernel.
static GUEST_OOM: std::sync::OnceLock<u64> = std::sync::OnceLock::new();

/// Keep the OOM kills of the guest of this run for its report.
pub fn set_guest_oom_kills(n: u64) {
    let _ = GUEST_OOM.set(n);
}

/// At podvm's exit: name an OOM kill, move back, and remove the leaf.
extern "C" fn release() {
    let Some((leaf, home, pid)) = LEAF.lock().ok().and_then(|l| l.clone()) else {
        return;
    };
    // A child of fork inherits the handler: only the process of `hold`.
    if pid != std::process::id() {
        return;
    }
    // The reader is `pod_hostprobe::usage` (podcrates `v0.82.1`).
    if let Some(n) = pod_hostprobe::usage::oom_kills_of(&leaf).filter(|n| *n > 0) {
        eprintln!(
            "podvm: the run passed its --memory: the OOM killer of the kernel ended {n} \
             process(es) of it ({}: oom_kill {n}) (TODO/cli.md T-1747)",
            leaf.join("memory.events").display()
        );
    }
    let _ = std::fs::write(home.join("cgroup.procs"), "0");
    let _ = std::fs::remove_dir(&leaf);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limits_become_the_files_of_the_leaf() {
        let l = |f: &str, v: &str| {
            let (k, val) = crate::run::parse::limits::incus_limit("run", f, v).unwrap();
            (f.to_string(), k, val)
        };
        let got = files(&[
            l("--memory", "512m"),
            l("--cpus", "2"),
            l("--pids-limit", "64"),
        ]);
        assert_eq!(
            got,
            [
                ("memory.max", "536870912".to_string()),
                ("cpu.max", "200000 100000".to_string()),
                ("pids.max", "64".to_string()),
                ("memory.swap.max", "536870912".to_string()),
            ]
        );
        assert_eq!(
            files(&[l("--cpus", "1.5")]),
            [("cpu.max", "150000 100000".to_string())]
        );
    }

    /// TODO/machine.md T-1968: the machine tier takes `--storage-opt
    /// size=` and `--pids-limit` into its guest; a native tier and the
    /// runsc tier refuse the size by name, and the machine tier refuses
    /// `--memory`.
    #[test]
    fn the_machine_tier_takes_the_size_of_its_disk() {
        use crate::tier::Tier;
        let l = |f: &str, v: &str| {
            let (k, val) = crate::run::parse::limits::incus_limit("run", f, v).unwrap();
            (f.to_string(), k, val)
        };
        let size = l("--storage-opt", "size=64m");
        let pids = l("--pids-limit", "8");
        for (tier, limits, ok) in [
            (Tier::Machine, vec![size.clone()], true),
            (Tier::Machine, vec![size.clone(), pids.clone()], true),
            (
                Tier::Machine,
                vec![size.clone(), l("--memory", "64m")],
                false,
            ),
            (Tier::Runsc, vec![size.clone()], false),
            (Tier::Syscall, vec![size.clone()], false),
        ] {
            assert_eq!(limits_ok(tier, &limits), ok, "{tier:?} {limits:?}");
        }
    }

    fn limits_ok(tier: crate::tier::Tier, l: &[(String, &'static str, String)]) -> bool {
        limits("run", tier, l).is_ok()
    }
}
