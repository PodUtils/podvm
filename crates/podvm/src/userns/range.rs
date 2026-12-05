//! TODO/probe.md T-1911: the user namespace of a run with the subordinate
//! range of the caller (`/etc/subuid`, `/etc/subgid`), so that `-u UID`
//! drops for real and the ids of an image map, as under rootless podman.
//!
//! The setuid helpers `newuidmap` and `newgidmap` write the maps. They run
//! OUTSIDE the namespace: inside it, host root is not mapped, so the kernel
//! does not give the setuid helper root. podvm forks a helper before it
//! calls `unshare`; the helper waits on a pipe, then runs both tools on the
//! pid of podvm.
//!
//! The default where the host has the tools and a range of the caller
//! (the Decision of T-1911: each verb that touches a tree keeps the store
//! rule). `PODVM_USERNS_RANGE=0` turns it off: the map is then the one line
//! of the caller. The verbs and the store rule:
//!
//! * a foreground `run`: podvm's own namespace ([`super::enter_if`]);
//! * `run -d`, `create` and `start`: the launcher enters a namespace with the
//!   range before pod-enter ([`launcher_entry`]);
//! * `exec` and `cp` of a running container join its namespaces (T-1910);
//!   of a container that is not running, they run again in a namespace with
//!   the range ([`again_in_range`]);
//! * `rm`, `container prune` and the removal of a `--rm` tree: a tree that
//!   the caller cannot remove goes in a namespace with the range ([`remover`]).

use std::path::Path;
use std::process::Command;

mod fits; // TODO/cli.md T-2263 (QA-B46-03)
use fits::outside;

/// The variable that asks for the range.
pub const VAR: &str = "PODVM_USERNS_RANGE";

/// One range: its first host id and its count.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Range {
    pub start: u64,
    pub count: u64,
}

/// The range of the user `uid` (named `name`) in the text of a file of the
/// form of `/etc/subuid`: the first line whose owner is the name or the
/// number.
pub fn range_in(text: &str, uid: u32, name: Option<&str>) -> Option<Range> {
    let id = uid.to_string();
    text.lines().find_map(|l| {
        let mut f = l.trim().split(':');
        let (who, start, count) = (f.next()?, f.next()?, f.next()?);
        if who != id && Some(who) != name {
            return None;
        }
        let r = Range {
            start: start.parse().ok()?,
            count: count.parse().ok()?,
        };
        (r.count > 0).then_some(r)
    })
}

/// The name of `uid` in `/etc/passwd`.
fn user_name(uid: u32) -> Option<String> {
    let text = std::fs::read_to_string("/etc/passwd").ok()?;
    text.lines().find_map(|l| {
        let f: Vec<&str> = l.split(':').collect();
        (f.len() > 2 && f[2] == uid.to_string()).then(|| f[0].to_string())
    })
}

/// The directories of the tools where the process has no `PATH`: the
/// detached helpers of podvm (the removal of the trash, T-1781) run with an
/// empty environment.
const SYSTEM_PATH: &str = "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin";

/// The tool on PATH, or on [`SYSTEM_PATH`] with no PATH, as an absolute
/// path.
fn tool(name: &str) -> Option<std::path::PathBuf> {
    let path = std::env::var_os("PATH").unwrap_or_else(|| SYSTEM_PATH.into());
    std::env::split_paths(&path)
        .map(|d| d.join(name))
        .find(|p| p.is_file())
}

/// The plan of the maps: the two tools and the two ranges. None where the
/// caller does not ask, or the host lacks a part.
pub struct Plan {
    uidmap: std::path::PathBuf,
    gidmap: std::path::PathBuf,
    uids: Range,
    gids: Range,
}

/// Does the value `var` of [`VAR`] leave the range on? Only `0` turns it
/// off, as `0` of `PODVM_USERNS` turns off the entry; no value is the
/// default, on.
pub fn wanted(var: Option<&str>) -> bool {
    var != Some("0")
}

/// The plan where the value `var` of [`VAR`] leaves the range on and the
/// host has the tools and a range of the caller.
pub fn plan(var: Option<&str>) -> Option<Plan> {
    if !wanted(var) {
        return None;
    }
    host_plan()
}

/// The plan of this process: [`plan`] of its own [`VAR`].
pub fn own_plan() -> Option<Plan> {
    plan(std::env::var(VAR).ok().as_deref())
}

/// True where the host has the tools and the ranges of the caller.
pub fn available() -> bool {
    host_plan().is_some()
}

/// The plan where the host has the tools and the ranges of the caller.
fn host_plan() -> Option<Plan> {
    host_check().ok()
}

/// Why the host gives no plan.
#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The caller is uid 0, or has no range: podvm says nothing.
    Silent,
    /// The caller has a range, and podvm does not use it: the reason.
    Said(String),
}

/// The plan, or why there is none. [`Refusal::Silent`] for a uid 0 (a host
/// root holds each id already: its own range of `/etc/subuid` would hide
/// the ids of the host, and a `cp` of root lost the right to a directory
/// of uid 1234) and for a caller with no range.
///
/// TODO/cli.md T-2263 (QA-B46-03): a process in a user namespace that a
/// runtime made (an incus container, map `0 1000000 65536`) takes the range
/// where the map of its namespace holds the range and uid 0: there
/// `/etc/subuid` names ids of that namespace, and `newuidmap` maps them. A
/// range outside the map gets a [`Refusal::Said`].
fn host_check() -> Result<Plan, Refusal> {
    // SAFETY: getuid cannot fail.
    let uid = unsafe { super::getuid() };
    if uid == 0 {
        return Err(Refusal::Silent);
    }
    let name = user_name(uid);
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
    let uids = range_in(&read("/etc/subuid"), uid, name.as_deref());
    let gids = range_in(&read("/etc/subgid"), uid, name.as_deref());
    let (uids, gids) = match (uids, gids) {
        (Some(u), Some(g)) => (u, g),
        (None, None) => return Err(Refusal::Silent),
        (None, Some(_)) => {
            return Err(said(
                uid,
                "/etc/subgid has a range and /etc/subuid has none",
            ))
        }
        (Some(_), None) => {
            return Err(said(
                uid,
                "/etc/subuid has a range and /etc/subgid has none",
            ))
        }
    };
    let found = |t: &str| tool(t).ok_or_else(|| said(uid, &format!("{t} is not on PATH")));
    let (uidmap, gidmap) = (found("newuidmap")?, found("newgidmap")?);
    let maps = (read("/proc/self/uid_map"), read("/proc/self/gid_map"));
    if let Some(why) = outside(&maps.0, &maps.1, uids, gids) {
        return Err(said(uid, &why));
    }
    Ok(Plan {
        uidmap,
        gidmap,
        uids,
        gids,
    })
}

fn said(uid: u32, why: &str) -> Refusal {
    Refusal::Said(format!(
        "the subordinate id range of uid {uid} is not used: {why}"
    ))
}

/// The line of a caller whose range podvm does not use, or `None`. A
/// foreground run computes it before it enters podvm's own namespace
/// ([`remember`]), where the caller is uid 0.
pub fn why_not() -> Option<String> {
    REFUSAL.get().cloned().unwrap_or_else(said_now)
}

fn said_now() -> Option<String> {
    match host_check() {
        Err(Refusal::Said(w)) => Some(w),
        _ => None,
    }
}

static REFUSAL: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();

/// Keep [`why_not`] of this process before it enters a namespace.
pub fn remember() {
    let _ = REFUSAL.set(said_now());
}

impl Plan {
    /// The highest id that the maps hold (0 is the caller).
    pub fn top(&self) -> u64 {
        self.uids.count.min(self.gids.count)
    }
}

/// The arguments of `newuidmap PID ...`: the caller on 0, the range from 1.
pub fn map_args(pid: i32, own: u32, r: Range) -> Vec<String> {
    let max = r.count.min(u64::from(u32::MAX) - 1);
    vec![
        pid.to_string(),
        "0".into(),
        own.to_string(),
        "1".into(),
        "1".into(),
        r.start.to_string(),
        max.to_string(),
    ]
}

/// Run both tools on `pid`; true where both wrote their map.
pub fn write_maps(p: &Plan, pid: i32, uid: u32, gid: u32) -> bool {
    let run = |tool: &Path, args: Vec<String>| {
        Command::new(tool)
            .args(args)
            .stdin(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    };
    run(&p.uidmap, map_args(pid, uid, p.uids)) && run(&p.gidmap, map_args(pid, gid, p.gids))
}

/// The hooks of the range in the crates below: a tree that a run with the
/// range left is removed in a namespace with it, and the launcher of `run
/// -d`, `create` and `start` enters it.
pub fn hooks() {
    let _ = podvm_extract::live::RANGE_REMOVER.set(remover);
    let _ = podvm_supervise::launcher::RANGE_ENTRY.set(launcher_entry);
}

/// The internal verb: remove the tree DIR in a user namespace with the
/// range (the hook `RANGE_REMOVER` of podvm-extract).
pub const RM_ARG: &str = "--podvm-range-rm";

/// The hook: run podvm again with [`RM_ARG`]; true where the tree is gone.
pub fn remover(dir: &Path) -> bool {
    if host_plan().is_none() {
        return false;
    }
    let Ok(me) = std::env::current_exe() else {
        return false;
    };
    let st = Command::new(me)
        .arg(RM_ARG)
        .arg(dir)
        .stdin(std::process::Stdio::null())
        .status();
    st.is_ok_and(|s| s.success()) && !dir.exists()
}

/// [`RM_ARG`], first in `main` with one thread: a user namespace with the
/// range, where the caller (0) holds each subordinate id, then the
/// removal. Only a tree of a store (`.../trees/ID` or a trash entry).
pub fn serve_rm(argv: &[String]) {
    if argv.get(1).map(String::as_str) == Some(AGAIN_ARG) {
        serve_again(argv);
    }
    if argv.get(1).map(String::as_str) != Some(RM_ARG) {
        return;
    }
    let dir = Path::new(argv.get(2).map(String::as_str).unwrap_or(""));
    let in_trees = dir
        .parent()
        .and_then(Path::file_name)
        .is_some_and(|n| n == "trees");
    let ok = in_trees
        && host_plan().is_some_and(|p| {
            // SAFETY: getuid and getgid cannot fail.
            let (uid, gid) = unsafe { (super::getuid(), super::getgid()) };
            super::with_range(&p, uid, gid, super::CLONE_NEWUSER)
        })
        && podvm_extract::live::remove_plain(dir).is_ok();
    std::process::exit(if ok { 0 } else { 1 });
}

/// The internal verb: `podvm VERB ARGS` (`cp` or `exec`) in a user
/// namespace with the range.
pub const AGAIN_ARG: &str = "--podvm-range-again";

/// `podvm cp` or `podvm exec` of a container that is not running, where
/// the range is asked for: the payload of a run could leave files of a
/// subordinate id with no right of the caller, so the verb runs again in a
/// user namespace with the range, where the caller (0) holds each of those
/// ids. A file that it writes on the host belongs to the caller. A running
/// container keeps its own path (`cp` and `exec` join it, T-1775, T-1910).
/// None: go on here.
pub fn again_in_range(verb: &str, running: bool, args: &[String]) -> Option<i32> {
    if running || super::owners::TOP.load(std::sync::atomic::Ordering::Relaxed) > 0 {
        return None;
    }
    own_plan()?;
    let me = std::env::current_exe().ok()?;
    let mut cmd = Command::new(me);
    // TODO/cli.md T-2087: the arguments go as bytes.
    cmd.arg(AGAIN_ARG)
        .arg(verb)
        .args(podvm_enter::envvar::os(args));

    // TODO/cli.md T-2267: the fd 1 of this process is the `/dev/null` of
    // the runtime where the caller closed it (`names::stdout`). The verb
    // that runs again gets a closed fd 1 too, so that `cp CTR:PATH -`
    // refuses there as here, not writes its stream to nothing with exit 0.
    if crate::names::stdout::closed_at_start() {
        use std::os::unix::process::CommandExt;
        // SAFETY: close is async-signal-safe; the child execs next.
        unsafe {
            cmd.pre_exec(|| {
                super::close(1);
                Ok(())
            });
        }
    }
    let st = cmd.status().ok()?;
    Some(st.code().unwrap_or(125))
}

/// The `cp` form of [`again_in_range`]: the container of either side. A
/// running payload of the namespace rung counts as not running where the
/// copy goes through its tree: a directory of a subordinate id there (mode
/// 700 of uid 1234, host uid `START+1233`) refuses the caller outside the
/// range. A path on a mount of the run goes through a join of its mounts
/// (T-2170), which a fresh user namespace cannot make, so it stays here.
pub fn cp_in_range(s: &podvm_image::Store, a: &str, b: &str, args: &[String]) -> Option<i32> {
    let (name, inside, into) = [(a, false), (b, true)]
        .into_iter()
        .find_map(|(x, into)| crate::lifecycle::split(x).map(|(n, p)| (n, p, into)))?;
    let c = podvm_supervise::get(s, &name).ok()?;
    let running = c.state == podvm_supervise::table::State::Running;
    let joins = running
        && (c.rung != "namespace"
            || !crate::lifecycle::cp_mounts::through_tree(&c, &name, &inside, into));
    again_in_range("cp", joins, args)
}

/// Open a user namespace with the subordinate range for this process, and
/// no other namespace: the caller is 0 in it and holds each id of the
/// range. True where the maps hold the range.
///
/// ⛔ With one thread only (`unshare(CLONE_NEWUSER)`).
pub fn enter_alone() -> bool {
    // SAFETY: getuid and getgid cannot fail.
    let (uid, gid) = unsafe { (super::getuid(), super::getgid()) };
    host_plan().is_some_and(|p| super::with_range(&p, uid, gid, super::CLONE_NEWUSER))
        && super::owners::TOP.load(std::sync::atomic::Ordering::Relaxed) > 0
}

/// [`podvm_supervise::launcher::RANGE_ENTRY`]: the launcher of `run -d`,
/// `create` and `start`, with one thread, enters a user namespace with the
/// range, where a caller that is not uid 0 of the initial namespace has it
/// and did not turn it off, and gives the owners of the image to the tree
/// `rootfs`. The highest id that the maps hold, or `None`.
///
/// ⚠ Where `newuidmap` fails after the `unshare`, the launcher stays in a
/// user namespace of one id ([`super::with_range`]); pod-enter takes a caller
/// in a user namespace as before, and the plan keeps its ids.
pub fn launcher_entry(rootfs: &Path) -> Option<u64> {
    // SAFETY: getuid and getgid cannot fail.
    let (uid, gid) = unsafe { (super::getuid(), super::getgid()) };
    let p = own_plan()?;
    if !super::with_range(&p, uid, gid, super::CLONE_NEWUSER) {
        return None;
    }
    let top = super::owners::TOP.load(std::sync::atomic::Ordering::Relaxed);
    if top == 0 {
        return None;
    }
    super::owners::apply(rootfs);
    Some(top)
}

/// TODO/probe.md T-1911: does the launcher of a run that `run -d` or
/// `create` records enter the range ([`launcher_entry`])? The same route as
/// the launcher's ([`podvm_supervise::launcher::range_route`]), and a range
/// of this host for a caller that is not uid 0. `run` asks it before the
/// record, to say the line of a run that keeps the caller's access only
/// where it does. The highest id that the maps would hold, or `None`.
pub fn launcher_takes(ask: podvm_supervise::launcher::RangeAsk) -> Option<u64> {
    podvm_supervise::launcher::range_route(ask)
        .then(own_plan)
        .flatten()
        .map(|p| p.top())
}

/// [`AGAIN_ARG`], first in `main` with one thread: the namespace with the
/// range, then the verb. With no range, podvm refuses (125).
fn serve_again(argv: &[String]) {
    let entered = enter_alone();
    let verb = argv.get(2).map(String::as_str).unwrap_or("");
    if !entered {
        eprintln!("podvm {verb}: the user namespace with the subordinate range did not open");
        std::process::exit(125);
    }
    let rest = &argv[3..];
    std::process::exit(match verb {
        "cp" => crate::lifecycle::cp(rest),
        "exec" => crate::exec::exec(rest),
        _ => 125,
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_range_is_found_by_name_or_by_number() {
        let t = "root:1000000:1000000000\nubuntu:100000:65536\n2000:300000:10\n";
        assert_eq!(
            range_in(t, 1000, Some("ubuntu")),
            Some(Range {
                start: 100000,
                count: 65536
            })
        );
        assert_eq!(
            range_in(t, 2000, None),
            Some(Range {
                start: 300000,
                count: 10
            })
        );
        assert_eq!(range_in(t, 3000, Some("nobody")), None);
        assert_eq!(range_in("x:1:0\n", 1, Some("x")), None);
    }

    /// One rule for each row: only `0` turns the range off; no value is the
    /// default, on (TODO/probe.md T-1911).
    #[test]
    fn only_0_turns_the_range_off() {
        for (var, want) in [
            (None, true),
            (Some("1"), true),
            (Some(""), true),
            (Some("yes"), true),
            (Some("0"), false),
        ] {
            assert_eq!(wanted(var), want, "{var:?}");
        }
    }

    #[test]
    fn the_caller_is_0_and_the_range_starts_at_1() {
        let a = map_args(
            42,
            1000,
            Range {
                start: 100000,
                count: 65536,
            },
        );
        assert_eq!(a, ["42", "0", "1000", "1", "1", "100000", "65536"]);
    }
}
