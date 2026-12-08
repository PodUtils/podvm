//! TODO/enter.md T-1927 (PodUtils/podrunner#196): the user of a run on the
//! namespace rung, detached (pod-enter's user namespace) or in the
//! foreground (podvm's own, where podcrates `v0.63.0` nests one).
//!
//! pod-enter maps the caller to uid 0 of a one-uid namespace unless the
//! plan names other ids (`Plan::userns_ids`, podcrates `v0.62.0`). docker
//! runs the image's `USER`; so `run -d` and `create` on the namespace rung
//! record the ids of `--user`, else of the image's `USER`, resolved against
//! the tree, and the launcher hands them to the plan. Uid 0 records nothing.

use podvm_supervise::table::USERNS_IDS_VAR;

/// Record the ids for the launcher in `env`, where they apply.
pub(super) fn push(
    verb: &str,
    o: &super::Opts,
    image_user: &str,
    rootfs: &str,
    userland: Option<&crate::lifecycle::Userland>,
    findings: &podvm_probe::Findings,
    env: &mut Vec<String>,
) -> Result<(), i32> {
    env.retain(|e| !e.starts_with(&format!("{USERNS_IDS_VAR}=")));
    let discard = crate::initns::discards(o.rm, &o.volumes, &o.ro_volumes);
    crate::initns::mark_env(env, o.init_image, o.ask.verbose, discard, o.tty); // T-2002, T-2010
    let rung = podvm_enter::entered_rung(podvm_probe::select::Selection::choose(findings).rung);
    // A detached run (pod-enter's user namespace) and a foreground run in
    // podvm's own (podcrates `v0.63.0` nests one); a host root keeps its ids.
    if crate::userns::host_root() {
        return Ok(());
    }
    // TODO/cli.md T-2263 (QA-B46-03): `--verbose` with no `--user` names a
    // range of the caller that the run does not use (`-u` says it below).
    if o.ask.verbose
        && o.user.is_none()
        && let Some(line) = unused_line(verb, crate::userns::range::why_not().as_deref())
    {
        eprintln!("{line}");
    }
    if userland.is_some() || rung != podvm_probe::select::Rung::Namespace {
        // The interposer of the loader family says its own line of T-0711;
        // a rung with no interposer says nothing of its own.
        if let (Some(spec), Some(u)) = (o.user.as_deref(), userland)
            && u.dispatch_exe.is_some()
        {
            let (uid, _) = crate::lifecycle::resolve_user(verb, rootfs, spec)?;
            say_kept(o.ask.quiet, verb, spec, uid, Kept::Caller);
        }
        return Ok(());
    }
    let image = (!image_user.is_empty()).then(|| image_user.to_string());
    let Some(spec) = o.user.as_ref().or(image.as_ref()) else {
        return Ok(());
    };
    let (uid, gid) = crate::lifecycle::resolve_user(verb, rootfs, spec)?;
    if uid == 0 {
        return Ok(());
    }
    // TODO/probe.md T-1911: a run in a user namespace with the subordinate
    // range holds the ids: podvm's own of a foreground run, or the one that
    // the launcher of `run -d`, `create` and `start` enters. There pod-enter
    // changes the payload to the ids before the exec, with no nested
    // namespace (podcrates `v0.90.0`), also for a static payload that loads
    // no interposer; elsewhere it nests a namespace of one id, which maps
    // the ids to the caller, and the payload owns each file of root.
    //
    // ⛔ PodUtils/podvm#754: with no nested namespace the kernel does not
    // lock a read-only mount, and a setuid-root file of the image would
    // remount it. A run with one (`--read-only`, a `:ro` volume, tmpfs or
    // device, an overlay volume) keeps the lock: the launcher enters no
    // range with `--read-only` or an overlay volume
    // (`launcher::range_route`); else the interposer drops at load under the
    // lock of pod-enter, as before; a payload with no interposer is refused
    // (`launcher::refusal`, COORD-319).
    let locked = o.read_only || !o.ro_volumes.is_empty() || !o.overlay_volumes.is_empty();
    let top = if crate::userns::active() {
        Some(crate::userns::owners::TOP.load(std::sync::atomic::Ordering::Relaxed))
    } else if o.detach || verb == "create" {
        crate::userns::range::launcher_takes(podvm_supervise::launcher::RangeAsk {
            namespace_rung: true,
            loader: false,
            init: o.init_image,
            overlay: !o.overlay_volumes.is_empty(),
            read_only: o.read_only,
            user: true,
        })
    } else {
        None
    };
    let held = holds(top, uid, gid);
    let recorded = o.detach || verb == "create";
    let pre = podvm_supervise::launcher::preloads(env);
    // ⛔ COORD-319 (#794): a static payload of a user under a read-only
    // mount; the launcher takes the same rule at `start`.
    if let Some(why) = podvm_supervise::launcher::refusal(Some((uid, gid)), top, locked, pre) {
        eprintln!("podvm {verb}: {why}");
        return Err(podvm_image::error::EXIT_RUNTIME_ERROR);
    }
    // The plan names no ids: the payload starts as uid 0 under the lock of
    // pod-enter, and the interposer drops to `PODVM_IDENTITY`. A record
    // keeps the ids for the launcher, which decides again at `start`, where
    // the range can differ from `create` (`launcher::ids_after_range`).
    if o.user.is_none() && locked && (recorded || by_interposer(locked, held, pre)) {
        env.retain(|e| !e.starts_with(&format!("{}=", crate::interpose::IDENTITY_VAR)));
        env.push(format!("{}={uid}:{gid}", crate::interpose::IDENTITY_VAR));
    }
    if recorded || !by_interposer(locked, held, pre) {
        // The plan of pod-enter takes the ids, and a record keeps them: the
        // launcher drops them where it enters the range under a `:ro`
        // volume (`launcher::ids_after_range`).
        env.push(format!("{USERNS_IDS_VAR}={uid}:{gid}"));
    }
    if let (false, Some(spec)) = (held, o.user.as_deref()) {
        // TODO/cli.md T-2263 (QA-B46-03): with the reason of a range that
        // the run does not use.
        let off = (top.is_none() && locked && crate::userns::range_available()).then(|| {
            "a read-only mount or an overlay volume keeps a user namespace of one id, whose \
             nested map locks the mounts (PodUtils/podvm#754)"
                .to_string()
        });
        let why = crate::userns::range::why_not()
            .or_else(|| small(top, uid, gid))
            .or(off);
        say_kept(o.ask.quiet, verb, spec, uid, Kept::OneId(why));
    }
    Ok(())
}

/// PodUtils/podvm#754: does the interposer drop to the ids at load, in
/// place of pod-enter? Only with a read-only mount (`locked`), for ids that
/// the range holds (podvm's own namespace, or the launcher's), where the
/// interposer loads: pod-enter then starts the payload as uid 0 in its
/// nested namespace, which locks the mounts.
fn by_interposer(locked: bool, held: bool, preloaded: bool) -> bool {
    locked && held && preloaded
}

/// TODO/probe.md T-1911: does the range, whose highest id is `top`
/// (`None`: no range; `Some(0)`: a namespace of one id), hold the ids?
/// pod-enter then changes the payload to them for real.
fn holds(top: Option<u64>, uid: u32, gid: u32) -> bool {
    top.is_some_and(|t| t > 0 && u64::from(uid.max(gid)) <= t)
}

/// The reason of a range that is too small for the ids, or `None`. The
/// range holds id 0 (the caller) and the ids 1 to `top`.
fn small(top: Option<u64>, uid: u32, gid: u32) -> Option<String> {
    let t = top.filter(|&t| t > 0)?;
    (!holds(top, uid, gid)).then(|| {
        format!(
            "the subordinate id range of the caller holds the ids 0-{t}, and the run asks for \
             {uid}:{gid}"
        )
    })
}

/// How a run keeps the caller's access under `--user`.
pub(super) enum Kept {
    /// A user namespace that maps one id, the caller's, to the uid; why the
    /// range of the caller is not used, where the caller has one.
    OneId(Option<String>),
    /// The caller's uid, on a rung with no interposer (the syscall tier).
    Caller,
}

/// TODO/cli.md T-2087 (OR-B40-17): the one line of a run whose `--user`
/// does not drop the caller's access, as `exec -u` says it (T-0711). docker
/// drops to the uid; a script that gives `-u` to lower the privileges of
/// the payload learns that it did not.
pub(super) fn kept_line(verb: &str, spec: &str, uid: u32, how: &Kept) -> Option<String> {
    let head = format!("podvm {verb}: --user {spec}");
    match how {
        _ if uid == 0 => None,
        Kept::OneId(why) => Some(format!(
            "{head}: the payload runs as uid {uid} of a user namespace that maps one id, the \
             caller's, so it keeps the caller's access and owns each file of the tree; a write \
             that uid {uid} could not make in docker works here. {} (TODO/probe.md T-1911)",
            match why {
                Some(w) => {
                    let mut c = w.chars();
                    c.next()
                        .map(|f| f.to_uppercase().chain(c).collect())
                        .unwrap_or_default()
                }
                None => "A subordinate range of the caller (/etc/subuid, /etc/subgid), newuidmap \
                         and newgidmap let a run drop to the ids"
                    .to_string(),
            }
        )),
        Kept::Caller => Some(format!(
            "{head}: the payload keeps the caller's uid and access to each file of the tree; \
             a write that uid {uid} could not make in docker works here (TODO/interpose.md T-0711)"
        )),
    }
}

/// TODO/cli.md T-2263 (QA-B46-03): the `--verbose` line of a run with no
/// `--user` whose caller has a range that the run does not use.
fn unused_line(verb: &str, why: Option<&str>) -> Option<String> {
    why.map(|w| {
        format!(
            "podvm {verb}: {w}; the user namespace of the run maps one id, the caller's \
             (TODO/probe.md T-1911)"
        )
    })
}

/// TODO/cli.md T-2108 (OR-B42-08): `-q` silences the line, as it silences
/// the rest of the notes of a run that succeeds.
fn kept_note(quiet: bool, verb: &str, spec: &str, uid: u32, how: &Kept) -> Option<String> {
    if quiet {
        return None;
    }
    kept_line(verb, spec, uid, how)
}

fn say_kept(quiet: bool, verb: &str, spec: &str, uid: u32, how: Kept) {
    if let Some(line) = kept_note(quiet, verb, spec, uid, &how) {
        eprintln!("{line}");
    }
}

/// Whether `env` records ids, or the interposer drops to the ids of the
/// image's `USER` (T-1911): the banner then does not say that the run keeps
/// uid 0.
pub(super) fn applied(env: &[String]) -> bool {
    podvm_supervise::table::userns_ids_of(env).is_some()
        || podvm_enter::envvar::first(env, crate::interpose::IDENTITY_VAR).is_some()
}

/// TODO/cli.md T-2087 (OR-B40-17): one rule for each row: a uid other than
/// 0 that the run does not drop to gives one line that names how the
/// caller's access stays; uid 0 gives none. T-2108: `-q` gives none.
#[cfg(test)]
#[test]
fn a_user_that_keeps_the_callers_access_is_named() {
    // (uid, how, the words of the line, or none). T-2263 (QA-B46-03): a
    // caller with a range that the run does not use gets the reason.
    let why = || Some("the subordinate id range of uid 1000 is not used: X".to_string());
    let rows = [
        (0, Kept::OneId(None), None),
        (0, Kept::OneId(why()), None),
        (0, Kept::Caller, None),
        (65534, Kept::OneId(None), Some("maps one id")),
        (
            65534,
            Kept::OneId(None),
            Some("A subordinate range of the caller"),
        ),
        (
            1000,
            Kept::OneId(why()),
            Some("here. The subordinate id range of uid 1000 is not used: X ("),
        ),
        (1000, Kept::Caller, Some("keeps the caller's uid")),
    ];
    for (uid, how, words) in rows {
        let line = kept_line("run", "u", uid, &how);
        assert_eq!(line.is_some(), words.is_some(), "{uid}");
        assert_eq!(kept_note(false, "run", "u", uid, &how), line);
        assert_eq!(kept_note(true, "run", "u", uid, &how), None, "-q, {uid}");
        if let (Some(l), Some(w)) = (line, words) {
            assert!(
                l.contains(w) && l.starts_with("podvm run: --user u: "),
                "{l}"
            );
            assert_eq!(l.lines().count(), 1, "{l}");
        }
    }
}

/// TODO/probe.md T-1911: one rule for each row: the payload changes to
/// the ids for real only where a range holds them (PodUtils/podvm#754:
/// also with no interposer); each other run keeps a nested namespace of one
/// id and says why, with the size of a range that is too small.
#[cfg(test)]
#[test]
fn only_a_range_that_holds_the_ids_drops_for_real() {
    // (top, uid, gid, held, the words of the reason of a small range)
    let rows = [
        (Some(65536), 1234, 1234, true, None),
        (Some(65536), 65536, 1, true, None),
        (
            Some(65536),
            65537,
            1,
            false,
            Some("holds the ids 0-65536, and the run asks for 65537:1"),
        ),
        (Some(65536), 1, 70000, false, Some("asks for 1:70000")),
        (Some(1), 1, 1, true, None),
        (Some(1), 2, 2, false, Some("holds the ids 0-1,")),
        (Some(0), 1234, 1234, false, None),
        (None, 1234, 1234, false, None),
    ];
    for (top, uid, gid, held, words) in rows {
        assert_eq!(holds(top, uid, gid), held, "{top:?} {uid} {gid}");
        let got = small(top, uid, gid);
        assert_eq!(
            got.is_some(),
            words.is_some(),
            "{top:?} {uid} {gid}: {got:?}"
        );
        if let (Some(l), Some(w)) = (got, words) {
            assert!(l.contains(w) && l.lines().count() == 1, "{l}");
        }
    }
}

/// PodUtils/podvm#754: one rule for each row: the interposer drops at load
/// in place of pod-enter only with a read-only mount, for ids that the
/// range holds, where it loads; so the
/// nested namespace of pod-enter locks the mounts. 1d45c203 gave each of
/// these runs to pod-enter, with no lock.
#[cfg(test)]
#[test]
fn a_read_only_mount_keeps_the_lock_of_the_mounts() {
    // (locked, held, preloaded, by the interposer)
    let rows = [
        (true, true, true, true),
        (false, true, true, false),
        (true, false, true, false),
        (true, true, false, false),
    ];
    for (locked, held, pre, want) in rows {
        assert_eq!(
            by_interposer(locked, held, pre),
            want,
            "{locked} {held} {pre}"
        );
    }
}
