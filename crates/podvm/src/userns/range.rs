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

pub use pod_hostprobe::subid::Range;

mod fits; // TODO/cli.md T-2263 (QA-B46-03)
mod outcome; // TODO/probe.md T-2220
mod plan; // PodUtils/podvm#754
mod root; // TODO/probe.md T-2286 (PodUtils/podvm#799)
pub use outcome::{ownership, planned, strict_reason};
pub use plan::{available, own_plan, plan, refused, remember, why_not, write_maps, Plan};
use plan::{host_plan, REFUSED};
pub(crate) use root::take_root_range;
pub(crate) use root::{moved_root_line, root_has_range, root_mapped};

/// The variable that asks for the range.
pub const VAR: &str = "PODVM_USERNS_RANGE";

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
    let in_range = super::owners::TOP.load(std::sync::atomic::Ordering::Relaxed) > 0;
    if !runs_again(super::host_root(), running, in_range) {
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

/// Does `cp` or `exec` of a container run again in a user namespace with
/// the range ([`again_in_range`])? Only a container that is not running,
/// from a process outside the range. TODO/probe.md T-2286: not for host
/// root, which holds each id of a run with its range and runs the verb as
/// itself, on the store of host root.
pub(crate) fn runs_again(host_root: bool, running: bool, in_range: bool) -> bool {
    !host_root && !running && !in_range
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
/// user namespace of one id ([`super::with_range`]) and says the line of
/// the tool; pod-enter takes a caller in a user namespace as before, and
/// the plan keeps its ids.
pub fn launcher_entry(rootfs: &Path) -> Option<u64> {
    // SAFETY: getuid and getgid cannot fail.
    let (uid, gid) = unsafe { (super::getuid(), super::getgid()) };
    let p = own_plan()?;
    if !super::with_range(&p, uid, gid, super::CLONE_NEWUSER) {
        return None;
    }
    let top = super::owners::TOP.load(std::sync::atomic::Ordering::Relaxed);
    if top == 0 {
        // PodUtils/podvm#754: the line of a tool that refused the maps.
        if let Some(why) = REFUSED.get() {
            eprintln!("podvm: {why}; the user namespace of the run maps one id");
        }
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
mod tests;
