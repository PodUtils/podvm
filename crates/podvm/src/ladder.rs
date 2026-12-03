//! TODO/packaging.md T-1003: the CLI half of the launch ladder.
//!
//! Read `PODVM_MODE`, refuse it where no ladder drives, feed the ladder its
//! `Availability` from the probe rows, and drive the chosen rung. Unset means
//! the chroot-by-path entry, untouched: the ladder only engages on a request.

use std::io::Write;

use podvm_enter::ladder::{self, Availability, Mode};
use podvm_enter::memfd::{self, MemfdRefusal};
use podvm_enter::{Plan, RootDir};
use podvm_probe::Findings;

/// Read the request variable. None where unset or empty: the default entry is
/// the chroot by path, and the ladder only engages on a request. An unknown
/// word refuses with the rung list, never a guess.
/// TODO/probe.md T-1912: can a payload enter the namespace rung here?
/// `chroot` works, or the leg of pod-enter's entry through a user
/// namespace passes (podcrates `v0.52.0`; the device nodes of the host are
/// bound since `v0.53.0`, podcrates@T-688).
///
/// TODO/probe.md T-1923: the entry through a user namespace also needs
/// `chroot` there. A seccomp filter of the caller (experiment 356) refuses
/// it in each namespace, and the run then ended at "chroot into the rootfs
/// failed with EPERM". Where the probe has the row `chroot(/tmp) in
/// unshare(NEWUSER+maps)` (podcrates `v0.59.0`, podcrates@T-744), it must
/// pass too.
pub(crate) fn ns_reachable(findings: &podvm_probe::Findings) -> bool {
    use podvm_probe::verdict::Verdict;
    let row = |name: &str| findings.rows.iter().find(|(n, _)| *n == name);
    let leg = matches!(row(podvm_probe::probes::USERNS_LEG), Some((_, o)) if matches!(o.verdict, Verdict::Ok));
    let chroot_there = match row(podvm_probe::probes::USERNS_CHROOT) {
        Some((_, o)) => matches!(o.verdict, Verdict::Ok),
        None => true,
    };
    podvm_probe::probes::chroot_usable(findings) || (leg && chroot_there)
}

pub(crate) fn forced_mode() -> Result<Option<Mode>, podvm_enter::Error> {
    parse_request(&std::env::var(podvm_enter::NAMES.mode_request).unwrap_or_default())
}

/// The pure half of [`forced_mode`], over the value rather than the process
/// environment, so tests drive it without touching process-global state.
fn parse_request(raw: &str) -> Result<Option<Mode>, podvm_enter::Error> {
    let req = raw.trim();
    if req.is_empty() {
        return Ok(None);
    }
    ladder::parse_mode(req).map(Some)
}

/// Refuse a request the verb cannot honor. Only foreground `run` drives the
/// ladder: `create` and `run -d` launch through the supervisor, `exec`
/// re-enters, and the machine tier never reaches the chroot entry. A force
/// that fell through any of those would run the payload from a place the
/// caller forbade, so each refuses naming what was asked.
fn scope_refusal(verb: &str, detach: bool, machine_tier: bool, raw: &str) -> Option<String> {
    if raw.trim().is_empty() {
        return None;
    }
    if machine_tier {
        return Some(format!(
            "PODVM_MODE={raw:?} requests a launch rung, which the machine tier never reaches: it boots a guest rather than entering a rootfs"
        ));
    }
    if verb != "run" {
        return Some(format!(
            "PODVM_MODE={raw:?} requests a launch rung, which `{verb}` does not drive: only foreground `podvm run` honors it"
        ));
    }
    if detach {
        return Some(format!(
            "PODVM_MODE={raw:?} requests a launch rung, which `run -d` does not drive: the detached launcher enters by path"
        ));
    }
    None
}

/// Refuse `PODVM_MODE` on the verbs that never reach the ladder, and on the
/// machine tier. `run`'s `prepare` and `exec` both ask this before anything is
/// fetched, so a force refused here costs the caller nothing.
pub(crate) fn refuse_where_undriven(
    verb: &str,
    detach: bool,
    machine_tier: bool,
) -> Result<(), String> {
    let raw = std::env::var(podvm_enter::NAMES.mode_request).unwrap_or_default();
    if verb == "run" && !detach && !machine_tier {
        return Ok(());
    }
    match scope_refusal(verb, detach, machine_tier, &raw) {
        Some(text) => Err(text),
        None => Ok(()),
    }
}

/// Feed the ladder from the probe rows. FUSE from the open row beside ptmx's
/// own rule; tmpfs from the attach verdict (an ephemeral tmpfs needs a mount
/// the payload can use, and `Mounts::summary` is the one predicate that says
/// so); rundir and cache from the store's staging directories, made where
/// missing: a rung is up where its staging is writable, down naming it
/// where it is not.
fn availability(
    findings: &Findings,
    memfd_up: bool,
    cache_requested: bool,
    store_root: &std::path::Path,
) -> Availability {
    Availability {
        memfd: memfd_up,
        fuse: podvm_probe::probes::fuse_usable(findings),
        tmpfs: podvm_probe::mounts::Mounts::of(findings).summary() == "full",
        rundir: ensure_stage_base(&store_root.join("runs")),
        cache: cache_requested && ensure_stage_base(&store_root.join("cache")),
        cache_requested,
    }
}

/// Make a staging base exist. True where it exists or was just made:
/// idempotent, empty, and the only mutation availability performs. False
/// names nothing here; the rung refusal names the base.
fn ensure_stage_base(base: &std::path::Path) -> bool {
    std::fs::create_dir_all(base).is_ok()
}

/// Whether `PODVM_CACHE` opts this launch into the cache rung: `1` or
/// `true`, case-insensitive. Anything else leaves it out, so an unset or
/// misspelled value cannot silently litter the disk.
fn cache_requested() -> bool {
    matches!(
        std::env::var("PODVM_CACHE")
            .unwrap_or_default()
            .to_ascii_lowercase()
            .as_str(),
        "1" | "true"
    )
}

/// Stage a private per-run root under the store's runs/ base: a unique
/// directory replicating the extracted tree, removed by the caller when
/// the payload exits. A tree that is already there refuses rather than
/// merging: staging never donates a stale file to a run.
fn stage_rundir(
    store_root: &std::path::Path,
    rootfs: &str,
) -> Result<std::path::PathBuf, podvm_enter::Error> {
    let base = store_root.join("runs");
    std::fs::create_dir_all(&base).map_err(|e| {
        podvm_enter::runtime(format!(
            "PODVM_MODE=rundir was forced but {} could not be prepared: {e}",
            base.display()
        ))
    })?;
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = base.join(format!("run-{}-{nanos}", std::process::id()));
    unbound(rootfs);
    podvm_enter::stage::copy_tree(std::path::Path::new(rootfs), &dir)
        .map_err(|r| podvm_enter::runtime(format!("PODVM_MODE=rundir was forced but {r}")))?;
    crate::userns::bind_devices(&dir);
    Ok(dir)
}

/// TODO/cli.md T-2087 (OR-B40-03): a run in a user namespace binds the
/// devices of the host onto the placeholder files of its tree
/// (`userns::bind_devices`, T-1909). The copy of the tree for the rundir,
/// cache and tmpfs rungs read such a file as a device and failed ("the
/// source path is neither a regular file ..."). The binds go off the
/// source first, in the mount namespace of this run only, and
/// `bind_devices` makes them again on the staged root.
fn unbound(rootfs: &str) {
    podvm_extract::live::unbind_devices_at(std::path::Path::new(rootfs));
}

/// The hold of a foreground run (TODO/supervise.md T-1786): called with
/// the pid of the payload after the spawn and before the wait.
pub(crate) type OnPid<'a> = &'a mut dyn FnMut(i64, &mut dyn Write);

/// `run_ladder` with the pid of the payload before its wait, so that the
/// record of the run reads `Running` (TODO/supervise.md T-1786, COORD-122).
/// The copy of the memfd in the parent closes after the spawn, on each
/// path, as `run_ladder` closes it.
fn run_held(
    root: &RootDir,
    plan: &Plan,
    mode: Mode,
    fd: Option<i64>,
    on_pid: OnPid,
    err: &mut dyn Write,
) -> podvm_enter::Result<i32> {
    let r = podvm_enter::spawn_ladder(root, plan, mode, fd, err);
    if let Some(f) = fd {
        use std::os::fd::FromRawFd as _;
        // SAFETY: the memfd of the parent is this function's to close; the
        // child holds its own copy.
        drop(unsafe { std::os::fd::OwnedFd::from_raw_fd(f as i32) });
    }
    let child = r?;
    on_pid(child.pid, err);
    podvm_enter::wait_forwarding(&child, err)
}

/// Enter a caller-staged directory rung and clean up behind it. `keep`
/// leaves the tree (the cache rung's persistence); otherwise the staged
/// root goes when the payload exits, on success and on failure alike.
fn enter_staged(
    staged: &std::path::Path,
    plan: &Plan,
    mode: Mode,
    keep: bool,
    on_pid: OnPid,
    err: &mut dyn Write,
) -> podvm_enter::Result<i32> {
    let staged_str = staged.to_string_lossy().into_owned();
    let code = (|| {
        let staged_root = RootDir::open(&staged_str)?;
        run_held(&staged_root, plan, mode, None, on_pid, err)
    })();
    if !keep {
        // T-2087: a bound device is a mount point, which `unlink` refuses.
        podvm_extract::live::unbind_devices_at(staged);
        let _ = std::fs::remove_dir_all(staged);
    }
    code
}

/// Resolve the payload for the memfd rung: the head and the open file, with
/// the eligibility answer of the head beside them. A payload that is not there is a refusal naming it,
/// not a rung decision: no rung can run what nothing resolved.
fn memfd_payload(
    rootfs: &str,
    argv0: &str,
    path_dirs: &[std::ffi::OsString],
) -> Result<(ladder::Payload, Option<MemfdRefusal>), podvm_enter::Error> {
    let payload = ladder::payload_head(rootfs, argv0, path_dirs)
        .map_err(|e| podvm_enter::runtime(format!("PODVM_MODE=memfd was forced but {e}")))?;
    let why = memfd::eligible_payload(&payload).err();
    Ok((payload, why))
}

/// Choose the forced rung and drive it. Admission (is the rung up?) and
/// execution (write this rung's bytes) meet in one place, so the two cannot
/// disagree about what "up" meant.
#[allow(clippy::too_many_arguments)]
pub(crate) fn enter_forced(
    root: &RootDir,
    plan: &Plan,
    mode: Mode,
    rootfs: &str,
    argv0: &str,
    path_dirs: &[std::ffi::OsString],
    findings: &Findings,
    store_root: &std::path::Path,
    cache_digest: &str,
    on_pid: OnPid,
    err: &mut dyn Write,
) -> podvm_enter::Result<i32> {
    // TODO/cli.md T-2087: each forced rung resolves the program as a UTF-8
    // path; the arguments of the payload pass as bytes.
    if podvm_enter::envvar::carries(argv0) {
        return Err(podvm_enter::runtime(format!(
            "PODVM_MODE was forced but the program {} is not UTF-8: a forced rung resolves \
             the program as a UTF-8 path (TODO/cli.md T-2087)",
            crate::names::bytes::shown(argv0)
        )));
    }
    let mut memfd_up = false;
    let mut memfd_why: Option<MemfdRefusal> = None;
    let mut staged: Option<ladder::Payload> = None;
    if mode == Mode::Memfd {
        let (payload, why) = memfd_payload(rootfs, argv0, path_dirs)?;
        memfd_why = why;
        // ⛔ TODO/enter.md T-1688: the rung is up only where a memfd
        // EXECUTES, measured by the one probe the doctor row reads. The
        // forced rung refuses here, before `memfd::stage`, and names the
        // sysctl where it is the cause.
        if memfd_why.is_none() {
            let probe = memfd::memfd_exec();
            if !probe.runs() {
                return Err(podvm_enter::runtime(format!(
                    "PODVM_MODE=memfd was forced but memfd mode is unavailable: \
                     {} (TODO/enter.md T-1688)",
                    memfd::probe::answer(probe).sentence()
                )));
            }
            memfd_up = true;
            staged = Some(payload);
        }
    }
    let avail = availability(findings, memfd_up, cache_requested(), store_root);
    // ⭐ TODO/enter.md T-1317. Without chroot the ladder's fd-exec still
    // runs a static payload: the memfd enters with the host's root. A
    // forced memfd over anything else refuses naming the force and the
    // unforced loader family, and every other forced rung refuses naming
    // the force: their mechanisms need what this host denies.
    if !ns_reachable(findings) {
        if mode == Mode::Memfd {
            match staged {
                Some(payload) => {
                    let fd = memfd::stage_file(payload.file())?;
                    // A forced rung serves no volume (the refusal of
                    // TODO/enter.md T-1653), so the table is the root pair.
                    let child = podvm_enter::spawn_userland(
                        root,
                        plan,
                        &podvm_enter::userland::Maps::of_root(rootfs),
                        plan.argv.clone(),
                        podvm_probe::select::Rung::Userland.word(),
                        Some(fd),
                        err,
                    );
                    {
                        use std::os::fd::FromRawFd as _;
                        // SAFETY: as in run_held: the copy of the parent.
                        drop(unsafe { std::os::fd::OwnedFd::from_raw_fd(fd as i32) });
                    }
                    let child = child?;
                    on_pid(child.pid, err);
                    return podvm_enter::wait_forwarding(&child, err);
                }
                None => {
                    return Err(podvm_enter::runtime(format!(
                        "PODVM_MODE=memfd was forced but {}: without chroot(2) \
                         only a static payload enters, through the unforced \
                         loader family where the tier reaches it: run without \
                         PODVM_MODE (TODO/enter.md T-1317)",
                        memfd_why
                            .as_ref()
                            .map(|w| w.to_string())
                            .unwrap_or_else(|| { "the payload did not stage".to_string() })
                    )));
                }
            }
        }
        return Err(podvm_enter::runtime(format!(
            "PODVM_MODE={} was forced but chroot(2) is denied on this machine, \
             and only the memfd rung enters without it (TODO/enter.md T-1317)",
            mode.name()
        )));
    }
    let chosen = ladder::choose(Some(mode), &avail, memfd_why.as_ref())?;
    if chosen == Mode::Memfd {
        match staged {
            Some(payload) => {
                let fd = memfd::stage_file(payload.file())?;
                run_held(root, plan, Mode::Memfd, Some(fd), on_pid, err)
            }
            // Admission staged the bytes it chose on. Reaching here means the
            // choice and the staging disagreed, which is a defect rather than
            // a rung, and it refuses as one.
            None => Err(podvm_enter::runtime(
                "the ladder chose the memfd rung it had just refused: this is a podvm defect, not a payload one (TODO/packaging.md T-1003)".to_string(),
            )),
        }
    } else if chosen == Mode::RunDir {
        // ⭐ TODO/packaging.md T-1003. The private per-run root: resolved
        // first (no rung runs what nothing resolved), staged from the
        // extracted tree, entered by path, removed on exit.
        ladder::resolve_payload(rootfs, argv0, path_dirs)
            .map_err(|e| podvm_enter::runtime(format!("PODVM_MODE=rundir was forced but {e}")))?;
        let staged = stage_rundir(store_root, rootfs)?;
        enter_staged(&staged, plan, Mode::RunDir, false, on_pid, err)
    } else if chosen == Mode::Cache {
        // ⭐ TODO/packaging.md T-1003. The persistent per-image root:
        // copied once under the digest, reused while its marker names
        // it, kept when the payload exits.
        ladder::resolve_payload(rootfs, argv0, path_dirs)
            .map_err(|e| podvm_enter::runtime(format!("PODVM_MODE=cache was forced but {e}")))?;
        unbound(rootfs);
        let staged =
            podvm_enter::stage::stage_cache(store_root, cache_digest, std::path::Path::new(rootfs))
                .map_err(|r| {
                    podvm_enter::runtime(format!("PODVM_MODE=cache was forced but {r}"))
                })?;
        crate::userns::bind_devices(&staged);
        enter_staged(&staged, plan, Mode::Cache, true, on_pid, err)
    } else if chosen == Mode::Tmpfs {
        // ⭐ TODO/packaging.md T-1003. The ephemeral per-run root: resolved
        // first (no rung runs what nothing resolved), mounted and staged
        // from the extracted tree, entered by path, unmounted and removed
        // on exit. Where the mount is refused the staging names it, after
        // the ladder's own attach verdict already refused it above.
        ladder::resolve_payload(rootfs, argv0, path_dirs)
            .map_err(|e| podvm_enter::runtime(format!("PODVM_MODE=tmpfs was forced but {e}")))?;
        unbound(rootfs);
        let staged = podvm_enter::stage::stage_tmpfs(store_root, std::path::Path::new(rootfs))
            .map_err(|r| podvm_enter::runtime(format!("PODVM_MODE=tmpfs was forced but {r}")))?;
        crate::userns::bind_devices(&staged);
        let staged_str = staged.to_string_lossy().into_owned();
        let code = (|| {
            let staged_root = RootDir::open(&staged_str)?;
            run_held(&staged_root, plan, Mode::Tmpfs, None, on_pid, err)
        })();
        podvm_enter::stage::release_tmpfs(&staged);
        code
    } else if chosen == Mode::Fuse {
        // ⭐ TODO/packaging.md T-1003. The served root: resolved first
        // (no rung runs what nothing resolved), served over a FUSE mount
        // straight from the extracted tree, entered by path on the
        // mount, killed, unmounted and removed on exit. Where the node
        // does not open or the mount is refused the staging names it,
        // after the ladder's own open row already refused it above.
        ladder::resolve_payload(rootfs, argv0, path_dirs)
            .map_err(|e| podvm_enter::runtime(format!("PODVM_MODE=fuse was forced but {e}")))?;
        let mounted = podvm_enter::fuse::serve_tree(store_root, std::path::Path::new(rootfs))
            .map_err(|r| podvm_enter::runtime(format!("PODVM_MODE=fuse was forced but {r}")))?;
        let mounted_str = mounted.dir.to_string_lossy().into_owned();
        let code = (|| {
            let mounted_root = RootDir::open(&mounted_str)?;
            run_held(&mounted_root, plan, Mode::Fuse, None, on_pid, err)
        })();
        podvm_enter::fuse::release_mount(&mounted);
        code
    } else {
        // Admission staged what it chose on. Reaching here means the
        // choice and the staging disagreed, which is a defect rather
        // than a rung, and it refuses as one.
        Err(podvm_enter::runtime(
            "the ladder chose a rung no arm drives: this is a podvm defect, not a payload one (TODO/packaging.md T-1003)".to_string(),
        ))
    }
}

#[cfg(test)]
mod tests;
