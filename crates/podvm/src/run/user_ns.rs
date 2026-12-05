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
    // the launcher of `run -d`, `create` and `start` enters. There the
    // interposer drops to the ids for real (`PODVM_IDENTITY`, also for the
    // image's `USER`); a nested namespace would map them to the caller, and
    // the payload would own each file of root.
    let top = if crate::userns::active() {
        Some(crate::userns::owners::TOP.load(std::sync::atomic::Ordering::Relaxed))
    } else if o.detach || verb == "create" {
        crate::userns::range::launcher_takes(podvm_supervise::launcher::RangeAsk {
            namespace_rung: true,
            loader: false,
            init: o.init_image,
            overlay: !o.overlay_volumes.is_empty(),
            read_only: o.read_only,
        })
    } else {
        None
    };
    let route = Route::of(top, uid, gid, preloaded(env), o.detach || verb == "create");
    if route.identity && o.user.is_none() {
        env.retain(|e| !e.starts_with(&format!("{}=", crate::interpose::IDENTITY_VAR)));
        env.push(format!("{}={uid}:{gid}", crate::interpose::IDENTITY_VAR));
    }
    if route.ids {
        // A record keeps them: the launcher gives them to pod-enter where it
        // enters no range (`podvm_supervise::launcher::ids_after_range`).
        env.push(format!("{USERNS_IDS_VAR}={uid}:{gid}"));
    }
    if let (true, Some(spec)) = (route.kept, o.user.as_deref()) {
        // TODO/cli.md T-2263 (QA-B46-03): with the reason of a range that
        // the run does not use.
        let why = crate::userns::range::why_not();
        say_kept(o.ask.quiet, verb, spec, uid, Kept::OneId(why));
    }
    Ok(())
}

/// True where the interposer loads into the payload (`interpose::apply`
/// put it in `LD_PRELOAD`): it then drops to `PODVM_IDENTITY` for real
/// where the kernel lets it.
fn preloaded(env: &[String]) -> bool {
    env.iter()
        .rev()
        .find_map(|e| e.strip_prefix("LD_PRELOAD="))
        .is_some_and(|v| {
            v.split([' ', ':'])
                .any(|p| p == crate::interpose::GUEST_PATH)
        })
}

/// TODO/probe.md T-1911: how a run of a uid other than 0 on the namespace
/// rung gets its ids.
#[derive(Debug, PartialEq, Eq)]
struct Route {
    /// `PODVM_IDENTITY` of the ids: the interposer drops to them.
    identity: bool,
    /// `PODVM_USERNS_IDS` in the env: a nested namespace of one id, or the
    /// record's fallback for a launcher with no range.
    ids: bool,
    /// The run keeps the caller's access: the line of T-2087.
    kept: bool,
}

impl Route {
    /// The route for the highest id `top` that the range holds (`None`: no
    /// range; `Some(0)`: a namespace of one id), the ids, whether the
    /// interposer loads, and whether a record keeps the ids for a launcher.
    fn of(top: Option<u64>, uid: u32, gid: u32, preloaded: bool, recorded: bool) -> Route {
        let holds = top.is_some_and(|t| t > 0 && u64::from(uid.max(gid)) <= t);
        if holds && preloaded {
            return Route {
                identity: true,
                ids: recorded,
                kept: false,
            };
        }
        Route {
            identity: false,
            ids: true,
            kept: true,
        }
    }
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

/// TODO/probe.md T-1911: one rule for each row: the interposer drops to
/// the ids only where a range holds them and the interposer loads; each
/// other run keeps a nested namespace of one id and says so. A record keeps
/// the ids for a launcher that enters no range.
#[cfg(test)]
#[test]
fn a_route_drops_for_real_only_where_the_range_holds_the_ids() {
    let real = |ids| Route {
        identity: true,
        ids,
        kept: false,
    };
    let one = || Route {
        identity: false,
        ids: true,
        kept: true,
    };
    // (top, uid, gid, preloaded, recorded, route)
    let rows = [
        (Some(65536), 1234, 1234, true, false, real(false)),
        (Some(65536), 1234, 1234, true, true, real(true)),
        (Some(65536), 65536, 1, true, false, real(false)),
        (Some(65536), 65537, 1, true, false, one()),
        (Some(65536), 1, 70000, true, true, one()),
        (Some(65536), 1234, 1234, false, false, one()),
        (Some(0), 1234, 1234, true, false, one()),
        (None, 1234, 1234, true, true, one()),
    ];
    for (top, uid, gid, pre, rec, want) in rows {
        assert_eq!(
            Route::of(top, uid, gid, pre, rec),
            want,
            "{top:?} {uid} {gid} {pre} {rec}"
        );
    }
}
