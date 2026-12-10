//! The namespaces that `exec` joins: the UTS namespace of the payload
//! (T-1908). `cp` joins the mount namespace of a run only for a path on
//! a mount of the run (TODO/cli.md T-2170, `lifecycle::cp_join`). Split out of
//! [`super::enter`] (the limit of 500 lines, TODO/gate.md T-1674).

/// Join the UTS namespace of the payload of `pidfd`, so that `exec` sees
/// the name of `--hostname` (T-1908). Where it is the namespace of this
/// process already, or the join is refused, nothing changes.
pub(crate) fn join_uts(pidfd: &std::os::fd::OwnedFd) {
    use std::os::fd::AsRawFd;
    unsafe extern "C" {
        fn setns(fd: i32, nstype: i32) -> i32;
    }
    const CLONE_NEWUTS: i32 = 0x0400_0000;
    // SAFETY: a pidfd and a namespace type; a UTS join has no rule of one
    // thread.
    unsafe { setns(pidfd.as_raw_fd(), CLONE_NEWUTS) };
}

/// A pidfd of the process of the run `pid` (a host pid) that a join
/// opens (Linux 5.3), or `None`: the payload of the run where the init of
/// its PID namespace does not open to this process (podcrates@T-1113,
/// `userns::target`), else `pid`.
pub(crate) fn pidfd_of_run(pid: i64) -> Option<std::os::fd::OwnedFd> {
    crate::userns::target(pid).map(|(_, fd)| fd)
}

/// The host pid of the process of the run `pid` whose `/proc/PID` this
/// process reads (`/proc/PID/root/dev` of `exec -t`): the one whose PID
/// namespace this process joined (T-1910; a host pid names nothing for
/// `pidfd_open` there), else as [`pidfd_of_run`].
pub(crate) fn pid_of_run(pid: i64) -> i64 {
    crate::userns::joined_pid()
        .unwrap_or_else(|| crate::userns::target(pid).map_or(pid, |(p, _)| p))
}

/// True where `exec` enters the container by a join of its namespaces: a
/// running container of the namespace rung with a pid (PodUtils/podrunner#326).
pub(crate) fn joins_the_run(
    state: podvm_supervise::table::State,
    rung: &str,
    pid: Option<i64>,
) -> bool {
    state == podvm_supervise::table::State::Running && rung == "namespace" && pid.is_some()
}

/// TODO/enter.md T-2101: an overlay volume is a mount of the namespaces of
/// the running unit only; an `exec` that does not join them would see the
/// tree of the image at its guest path, so it refuses by name.
/// TODO/cli.md T-2108: so is the read-only root of `--read-only`.
pub(super) fn layers_need_join(env: &[String]) -> Result<(), i32> {
    if podvm_enter::read_only::wanted(env) {
        eprintln!(
            "podvm exec: --read-only of the container is a mount of the running container \
             only, and this exec does not join it; start the container first (TODO/cli.md T-2108)"
        );
        return Err(podvm_image::error::EXIT_RUNTIME_ERROR);
    }
    let layers = podvm_supervise::launcher::overlays_of(env);
    let Some(l) = layers.first() else {
        return Ok(());
    };
    eprintln!(
        "podvm exec: -v {}:{}:overlay is a mount of the running container only, and this \
         exec does not join it; start the container first (TODO/enter.md T-2101)",
        l.host, l.guest
    );
    Err(podvm_image::error::EXIT_RUNTIME_ERROR)
}

/// Open the device spec where one rides the plan's environment, T-0501.
///
/// `exec` takes no `--device` flag (docker parity: it re-enters), but a
/// container created with mappings carries the spec in its record, and a
/// re-entry that dropped it would serve nothing where `run` served. A
/// spec gone bad since `create` refuses the exec naming it.
pub(super) fn serve_devices(plan: &mut podvm_enter::Plan) -> std::result::Result<(), i32> {
    match podvm_enter::device::specs_of(&plan.env).and_then(|s| podvm_enter::device::open_all(&s)) {
        Ok(opened) => {
            plan.fds.pass.extend(opened.pass.iter().copied());
            podvm_enter::device::push_serve(&mut plan.env, &opened);
            Ok(())
        }
        Err(e) => {
            eprintln!("podvm exec: {e}"); // stderr is reentrant on this thread
            Err(podvm_enter::ExitCode::exit_code(&e))
        }
    }
}

/// TODO/cli.md T-2108: an `exec` that joins a run with a read-only root
/// makes the same root in a mount namespace of its own first, so that the
/// entry of pod-enter where the join is refused (its fallback to a mount
/// namespace of its own) also lands on a read-only root. Where it cannot,
/// the exec stops: no exec gets a writable root of such a run.
/// TODO/probe.md T-2286: a fresh entry of `exec` (a run that is not
/// running) of host root takes the range of host root that the record
/// names, as its run did. A value that is not a range stops the exec with
/// one line and 125.
pub(super) fn root_range(plan: &mut podvm_enter::Plan, env: &[String]) -> Result<(), i32> {
    if !crate::userns::host_root() {
        return Ok(());
    }
    let mut env = env.to_vec();
    match podvm_supervise::launcher::take_root_range(&mut env) {
        Ok(r) => {
            plan.userns_range = r;
            Ok(())
        }
        Err(why) => {
            eprintln!("podvm exec: {why}");
            Err(podvm_image::error::EXIT_RUNTIME_ERROR)
        }
    }
}

pub(super) fn seal_for_join(
    plan: &podvm_enter::Plan,
    env: &[String],
    rootfs: &str,
) -> Result<(), i32> {
    if !podvm_enter::read_only::wanted(env) {
        return Ok(());
    }
    podvm_enter::read_only::own_mounts()
        .and_then(|()| {
            let tree = std::path::Path::new(rootfs);
            podvm_enter::read_only::seal(tree, &plan.volumes, &plan.tmpfs)
        })
        .map_err(|e| {
            eprintln!("podvm exec: --read-only of the container: {e} (TODO/cli.md T-2108)");
            podvm_image::error::EXIT_RUNTIME_ERROR
        })
}

/// TODO/cli.md T-2061: the refusal of `exec` into a container that ended,
/// as docker words it, with its exit code; `None` where the entry goes on.
pub(super) fn not_running(name: &str, state: podvm_supervise::table::State) -> Option<i32> {
    use podvm_supervise::table::State;
    matches!(state, State::Exited | State::Dead).then(|| {
        eprintln!(
            "podvm exec: container {name} is not running ({}). Start it with `podvm start {name}`",
            state.word()
        );
        podvm_image::error::EXIT_CLI_ERROR
    })
}

/// The note of `exec` into a container that was created and never
/// started (T-0505): the entry goes on.
pub(super) fn created_note(name: &str) -> String {
    format!(
        "podvm exec: {name} was created and never started, so its rootfs is \
         there and nothing runs in it. podvm enters it all the same: a fresh \
         chroot shares only the filesystem and needs nothing to run \
         (TODO/enter.md T-0505)"
    )
}

/// The refusal of `exec` of a name that is no container and no image of
/// the store (T-1805: exit 1). `exec` takes a container first, so the
/// line names both.
pub(super) fn not_in_store(name: &str) -> String {
    format!(
        "podvm exec: no such container or image: {name}. `podvm exec` never \
         pulls: `podvm run -d --name NAME IMAGE ...` makes a container"
    )
}

/// `pod_enter::spawn_joined_mount_ns` of the payload of `pidfd`, with the
/// descriptor of the mount namespace of the run that this process opened
/// before its join of the user namespace of the run
/// (`userns::joined_mount_ns`; podcrates `v0.89.0`, T-2270, PodUtils/podvm#742
/// ask 1, TODO/deps.md T-2236). With no descriptor the child joins the
/// mounts by the pidfd, as `spawn_joined` did. TODO/enter.md
/// T-2054 (OQ-08): the relay that pod-enter leaves in the PID namespace of
/// the run is a fork of this process; it sets `Plan::relay_title` and an
/// empty environment itself, with one thread (also with the threads of
/// `-t`), and is not dumpable (podcrates `v0.82.1`, PodUtils/podvm#646).
pub(crate) fn spawn_joined(
    root: &podvm_enter::RootDir,
    plan: &podvm_enter::Plan,
    pidfd: &std::os::fd::OwnedFd,
    err: &mut dyn std::io::Write,
) -> podvm_enter::Result<podvm_enter::Child> {
    use std::os::fd::{AsFd, AsRawFd};
    let mnt = crate::userns::joined_mount_ns();
    if let Some(line) = crate::userns::unmapped_join_line() {
        return Err(podvm_enter::runtime(line)); // TODO/probe.md T-2286
    }
    podvm_enter::spawn_joined_mount_ns(
        podvm_enter::Root::Tree(root),
        plan,
        pidfd.as_raw_fd() as i64,
        mnt.as_ref().map(AsFd::as_fd),
        err,
    )
}

/// OR-B38-03 of the seventh outside pass (TODO/cli.md T-2075): the parts of
/// `/etc/hosts` that the completion of `exec` writes. The completion
/// rewrites the file, so `exec` gives it the parts of the run (its name and
/// each `--add-host` and `--hostname`), and its own `--add-host` after
/// them. Before, each `exec` wrote the name that the caller typed and its
/// own `--add-host` alone, and dropped those of the run. A record of an
/// older podvm keeps that rule.
pub(super) fn hosts_of(
    ask: &mut crate::complete::Ask,
    target: &str,
    hardening: &podvm_supervise::table::Hardening,
) {
    match &hardening.hosts {
        Some(h) => {
            ask.container_name = h.name.clone();
            // TODO/cli.md T-2079 (OR-B39-15): the run wrote the file at its
            // start; an `exec` with no `--add-host` of its own leaves the
            // file as the payload edited it.
            ask.keep_hosts = ask.add_hosts.is_empty();
            let mine = std::mem::take(&mut ask.add_hosts);
            ask.add_hosts = h.added.clone();
            ask.add_hosts
                .extend(mine.into_iter().filter(|m| !h.added.contains(m)));
        }
        None => ask.container_name = Some(target.to_string()),
    }
}

#[cfg(test)]
#[test]
fn exec_writes_the_hosts_of_the_run() {
    use podvm_supervise::table::{Hardening, Hosts};
    let run = Hosts {
        name: Some("ah".into()),
        added: vec!["a:192.0.2.1".into(), "hx:127.0.0.1".into()],
    };
    // (the record, the `--add-host` of exec, the name and the hosts written)
    type Case<'a> = (Option<Hosts>, Vec<&'a str>, Option<&'a str>, Vec<&'a str>);
    let cases: [Case; 4] = [
        (
            Some(run.clone()),
            vec![],
            Some("ah"),
            vec!["a:192.0.2.1", "hx:127.0.0.1"],
        ),
        (
            Some(run.clone()),
            vec!["b:192.0.2.2", "a:192.0.2.1"],
            Some("ah"),
            vec!["a:192.0.2.1", "hx:127.0.0.1", "b:192.0.2.2"],
        ),
        (Some(Hosts::default()), vec![], None, vec![]),
        (
            None,
            vec!["b:192.0.2.2"],
            Some("typed"),
            vec!["b:192.0.2.2"],
        ),
    ];
    for (hosts, mine, name, want) in cases {
        let mut ask = crate::complete::Ask {
            add_hosts: mine.iter().map(|s| s.to_string()).collect(),
            ..Default::default()
        };
        let h = Hardening {
            hosts: hosts.clone(),
            ..Default::default()
        };
        hosts_of(&mut ask, "typed", &h);
        assert_eq!(ask.container_name.as_deref(), name, "{hosts:?}");
        assert_eq!(ask.add_hosts, want, "{hosts:?} {mine:?}");
    }
}
