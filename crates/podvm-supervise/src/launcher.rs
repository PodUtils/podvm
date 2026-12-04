//! The entry of a detached payload: what podvm's launcher does between its
//! lock and its pidfd.
//!
//! [`TODO/supervise.md`](../../../TODO/supervise.md) T-0601, T-0602, T-0603,
//! T-0605.
//!
//! ⭐ **The launcher is `pod_supervise::launcher` (PodUtils/podcrates).** It
//! double-forks, takes the container's lock, binds the control socket, puts
//! its own stdio on `/dev/null`, opens the payload's stdio on the log, holds
//! the pidfd, answers `SIG` and `WAIT`, and writes `running` and `exited`.
//! [`enter`] is podvm's part, run in that launcher before the root changes:
//! the ownership memo, the devices, the image hold, the plan, and the rung.
//!
//! ⛔ **Nothing here spawns a thread.** `PR_SET_PDEATHSIG` fires on the
//! creating THREAD's exit, and this runs on the path that clones, chroots and
//! execs (`nothing_on_the_spawn_path_can_spawn_a_thread`).

use std::os::fd::AsRawFd;

use pod_supervise::launcher::{EntryFailure, Launch, Payload};
use podvm_enter::{Fds, Plan, RootDir};
use podvm_image::Store;

use crate::table::{self, Container};

/// What the launcher keeps open while the payload runs, and drops after it.
struct Kept {
    // TODO/cli.md T-1825: first, so that it drops first, with the lock of
    // the image still held.
    _report: Option<Finish>,
    _memo: std::fs::File,
    _held: podvm_image::store::Lock,
    _root: RootDir,
    _child: podvm_enter::Child,
    // TODO/enter.md T-2002: after the end of each process of the run.
    _init: Option<Box<dyn std::any::Any>>,
    // TODO/cli.md T-2074: last, after each descriptor of the tree closed.
    _discard: Option<Discard>,
}

/// TODO/cli.md T-2074 (OR-B38-04): `--rm` of `run -d`. `pod_supervise`
/// removes the record and the directory of the container before it drops
/// `Payload::keep`; the drop puts the tree of the container aside, as
/// `podvm rm` does (`crate::remove`). A record that stays (the removal
/// failed) keeps its tree.
struct Discard {
    store: std::path::PathBuf,
    id: String,
    rootfs: String,
}

impl Drop for Discard {
    fn drop(&mut self) {
        let Ok(s) = Store::open(&self.store) else {
            return;
        };
        if crate::get(&s, &self.id).is_err_and(|e| e.is_callers()) {
            let _ = podvm_extract::tree::discard(&s, &self.rootfs);
        }
    }
}

/// TODO/cli.md T-1825: `pod_supervise` drops `Payload::keep` after it
/// wrote the end into the record, so the drop writes that end into the
/// `--report` of the detached run.
struct Finish {
    store: std::path::PathBuf,
    id: String,
    report: std::path::PathBuf,
    /// The leaf of the run, which the launcher left (T-2201).
    leaf: Option<std::path::PathBuf>,
}

impl Drop for Finish {
    fn drop(&mut self) {
        let Ok(s) = Store::open(&self.store) else {
            return;
        };
        if let Ok(c) = crate::get(&s, &self.id) {
            let _ = crate::report::finish(&self.report, &c, self.leaf.as_deref());
        }
    }
}

/// TODO/enter.md T-2002: what the entry of a container with the init of
/// its image (`--podvm-init=image` on the namespace rung) gets.
pub struct InitJob<'a> {
    pub container: &'a Container,
    /// The descriptors of the payload, as [`Launch::pass`] gives them.
    pub pass: &'a [(i64, i64)],
    /// The file of the state of the init, beside the record.
    pub state: std::path::PathBuf,
}

/// What the entry of [`InitJob`] started.
pub struct InitStarted {
    /// The pid of the supervisor of the init, a child of the launcher.
    pub pid: i64,
    /// What the launcher drops after the end of the run (the cgroups).
    pub keep: Box<dyn std::any::Any>,
}

/// The entry of [`InitJob`]: the binary sets it at its start. It starts the
/// supervisor of the init as a child of the launcher, and waits until the
/// boot of the init is complete; an `Err` is the line of the failure, with
/// no process left.
pub static INIT_ENTRY: std::sync::OnceLock<InitEntry> = std::sync::OnceLock::new();

/// The type of [`INIT_ENTRY`].
pub type InitEntry = fn(&InitJob<'_>) -> Result<InitStarted, String>;

/// TODO/probe.md T-1911: the entry of the launcher into a user namespace
/// with the subordinate id range of the caller (`/etc/subuid`,
/// `/etc/subgid`), before pod-enter. The binary sets it at its start. It
/// gets the tree of the container, enters where the host has the range and
/// the caller did not turn it off, gives the owners of the image to the
/// tree, and returns the highest id that the maps hold; `None` where the
/// launcher holds no range (it can then be in a user namespace of one id,
/// which pod-enter takes as before).
///
/// ⛔ With one thread only (`unshare(CLONE_NEWUSER)`): the launcher has one.
pub static RANGE_ENTRY: std::sync::OnceLock<RangeEntry> = std::sync::OnceLock::new();

/// The type of [`RANGE_ENTRY`].
pub type RangeEntry = fn(&std::path::Path) -> Option<u64>;

/// What a launch needs of the range, from the record: the rung, a loader
/// drive, the init of the image, an overlay volume and a read-only root.
#[derive(Clone, Copy, Debug)]
pub struct RangeAsk {
    pub namespace_rung: bool,
    pub loader: bool,
    pub init: bool,
    pub overlay: bool,
    pub read_only: bool,
}

/// TODO/probe.md T-1911: does the launch of `ask` enter the user namespace
/// with the range? Only a payload of pod-enter on the namespace rung. The
/// loader family runs on the host with no root; the init of the image opens
/// its own namespace with the range (T-2002); an overlay volume and a
/// read-only root take a user namespace of one id in the launcher
/// (`podvm_enter::overlay`, T-2101, T-2108), which would nest under the range
/// and lose it.
pub fn range_route(ask: RangeAsk) -> bool {
    ask.namespace_rung && !ask.loader && !ask.init && !ask.overlay && !ask.read_only
}

/// TODO/probe.md T-1911: the ids of the plan after the entry with the range
/// that holds the ids up to `top`. Where the maps hold the ids and the
/// interposer drops to them (`identity`: `PODVM_IDENTITY` is set), the plan
/// names none: the payload starts as uid 0 of the namespace and drops for
/// real, so a write of root's file fails as in docker. A nested namespace
/// of the ids would map them to the caller, who owns each file of the tree.
/// Each other case keeps the ids.
pub fn ids_after_range(
    ids: Option<(u32, u32)>,
    top: Option<u64>,
    identity: bool,
) -> Option<(u32, u32)> {
    match (ids, top) {
        (Some((u, g)), Some(top)) if identity && u64::from(u.max(g)) <= top => None,
        _ => ids,
    }
}

/// The mark of a container whose PID 1 is the init of its image.
pub const INIT_MARK: &str = "PODVM_INIT=image";
/// The name of the state file of such a container, in its directory.
pub const INIT_STATE: &str = "init.state";

/// True where the record asks for the init of the image on the namespace
/// rung: the launcher then starts no payload of pod-enter.
pub fn init_of_image(container: &Container) -> bool {
    container.rung == "namespace" && container.env.iter().any(|e| e == INIT_MARK)
}

/// podvm's entry for `pod_supervise::start`: it runs in the launcher, and
/// its `Err` text reaches the caller as the start's failure.
pub fn enter<'a>(
    store: &'a Store,
    record: &'a podvm_image::Record,
) -> impl FnOnce(&Container, Launch<'_>) -> Result<Payload, EntryFailure> + 'a {
    move |container, launch| enter_in_launcher(store, record, container, launch)
}

/// The failure of a spawn of the entry: the sentence, and the exit code
/// that a foreground run gives for it (127 not found, 126 not invocable).
/// `pod_supervise` carries the code through the ready pipe beside the text
/// (podcrates `v0.88.0`, T-1581, PodUtils/podvm#692 ask 3), so `start` reads
/// it as a value (TODO/cli.md T-2070, OR-B38-12: `run -d IMAGE /nonexistent`
/// gave 125, a foreground run 127).
fn spawn_failure(e: podvm_enter::Error) -> EntryFailure {
    use podvm_enter::ExitCode;
    EntryFailure::coded(e.exit_code(), e.to_string())
}

fn enter_in_launcher(
    store: &Store,
    record: &podvm_image::Record,
    container: &Container,
    launch: Launch<'_>,
) -> Result<Payload, EntryFailure> {
    let Launch { mut pass, log } = launch;
    // ⭐ T-0710: the host memo, beside this container's record. Opened here,
    // before the root changes, and dup'd to the constant child number the
    // environment names. An entry that cannot be handed one refuses rather
    // than starting with no record.
    let memo_path = table::memo_path(store, &container.id);
    let memo = table::open_memo(&memo_path)
        .map_err(|e| format!("the ownership memo could not be opened: {e}"))?;
    pass.push((table::MEMO_CHILD_FD, memo.as_raw_fd() as i64));

    // ⭐ TODO/enter.md T-0501. The container's device spec re-opens HERE,
    // in the process that enters: a descriptor cannot cross the client
    // that ran `create`, so the record carries the spec and each entry
    // opens it before its own root changes. A host path gone since
    // `create` refuses the start naming it.
    let mut env = container.env.clone();
    let opened = podvm_enter::device::specs_of(&env)
        .and_then(|s| podvm_enter::device::open_all(&s))
        .map_err(|e| format!("starting with --device: {e}"))?;
    pass.extend(opened.pass.iter().copied());
    podvm_enter::device::push_serve(&mut env, &opened);

    let mut root = RootDir::open(&container.rootfs).map_err(|e| e.to_string())?;
    // The stored environment already carries the constant descriptor number
    // from `create`; containers made before T-0710 do not, so ensure it here
    // rather than refusing a record that predates the rule.
    // TODO/interpose.md T-1928: and the identity of the file opened here,
    // which is the container's memo, not the one that `create` named.
    table::hand_memo_file(&mut env, &memo, &memo_path)?;
    // TODO/enter.md T-1920: the volumes that pod-enter binds on the
    // namespace rung ride in `PODVM_BINDS`; the payload does not see it.
    let binds = binds_of(&env);
    let layers = overlays_of(&env); // TODO/enter.md T-2101
    let ro_root = podvm_enter::read_only::take(&mut env); // TODO/cli.md T-2108
    let ro_entry = container.rung == "namespace" && container.userland_exec.is_empty();
    if ro_root && (!ro_entry || init_of_image(container)) {
        return Err(format!(
            "--read-only of the record is a mount of the namespace rung, and the record \
             names {} (TODO/cli.md T-2108)",
            container.rung
        )
        .into());
    }
    podvm_enter::envvar::remove(&mut env, "PODVM_BINDS");
    let qemu = qemu::take(&mut env)?; // TODO/enter.md T-2118: `Plan::qemu`
    podvm_enter::envvar::remove(&mut env, "PODVM_BINDS_BASE");
    // TODO/machine.md T-1968: the size-limited tmpfs mounts, as the volumes.
    let tmpfs = tmpfs::of(&env)?;
    tmpfs::drop_var(&mut env);
    if container.userland_exec.is_empty() {
        table::for_a_root(&mut env, &mut pass); // T-2054: an entry with a root
    }
    let mut plan = Plan {
        argv: container.argv.clone(),
        env: env.clone(),
        working_dir: container.working_dir.clone(),
        fds: Fds { pass, ctty: None },
        // ⚠ Empty: the banner was printed by the process the caller was
        // watching, before it forked the launcher. Printing it again here
        // would put it in the container's LOG.
        banner: String::new(),
        path_dirs: podvm_enter::path_from(&env),
        names: podvm_enter::NAMES,
        limits: container.of.hardening.limits(),
        no_new_privs: container.of.hardening.no_new_privs,
        // podcrates v0.22.0 (COORD-046, T-205): the payload gets SIGKILL
        // when this launcher dies, so it never outlives a killed
        // supervisor. The launcher forks from its one thread.
        die_with_parent: true,
        // TODO/enter.md T-1658: the confine layer of `run -d`.
        confine: container.of.hardening.confine_spec(&container.rootfs)?,
        // TODO/enter.md T-1908: `--hostname` names a UTS namespace of the
        // namespace rung (podcrates v0.52.0, `Plan::hostname`); each other
        // entry refuses a plan with a name and holds it by its env.
        hostname: (container.rung == "namespace")
            .then(|| podvm_enter::envvar::first(&env, "PODVM_HOSTNAME").map(str::to_string))
            .flatten(),
        // TODO/enter.md T-1920: pod-enter binds them on the namespace
        // rung (podcrates `v0.59.0`); the loader family keeps its table.
        volumes: if container.userland_exec.is_empty() {
            binds
        } else {
            Vec::new()
        },
        // TODO/enter.md T-1927: the ids of `--user` or the image's `USER`
        // inside the user namespace of the namespace rung; T-2105: else
        // 0:0 in a namespace of one id (`podvm_enter::lock`).
        userns_ids: (container.rung == "namespace")
            .then(|| podvm_enter::lock::payload_ids(table::userns_ids_of(&env)))
            .flatten(),
        // TODO/enter.md T-1930 (PodUtils/podrunner#200): a PID namespace
        // with its own `/proc` on the namespace rung (podcrates `v0.65.0`;
        // its init closes the descriptors of the caller since `v0.66.0`,
        // COORD-167), so that a payload sees and signals only its own
        // processes.
        pid_namespace: container.rung == "namespace" && container.userland_exec.is_empty(),
        // TODO/enter.md T-2054 (PodUtils/podvm#646, podcrates `v0.82.1`):
        // the init of the PID namespace is a fork of this launcher; it sets
        // this title and an empty environment itself, and is not dumpable.
        relay_title: Some(podvm_enter::TITLE_INIT.into()),
        // TODO/machine.md T-1968 (podcrates `v0.86.0`): only the namespace
        // rung mounts them; each other entry of pod-enter refuses the plan.
        tmpfs,
        // podcrates `v0.87.0` (T-2128): podvm's own seal makes the root
        // read-only (`podvm_enter::read_only::seal`, T-2108); the take of
        // `Plan::read_only_root` in its place is T-2105.
        read_only_root: false,
        qemu,                             // podcrates `v0.88.0` (T-2118)
        pts: podvm_enter::PtsSource::New, // podcrates `v0.88.0` (T-2200)
    };
    // TODO/probe.md T-1911: the user namespace with the range, before the
    // fit of a qemu (which reads whether this process is a host root).
    let range = range_route(RangeAsk {
        namespace_rung: container.rung == "namespace",
        loader: !container.userland_exec.is_empty(),
        init: init_of_image(container),
        overlay: !layers.is_empty(),
        read_only: ro_root,
    })
    .then(|| RANGE_ENTRY.get())
    .flatten()
    .and_then(|entry| entry(std::path::Path::new(&container.rootfs)));
    let identity = podvm_enter::envvar::first(&env, "PODVM_IDENTITY").is_some();
    plan.userns_ids = ids_after_range(plan.userns_ids, range, identity);
    qemu::fit(&mut plan); // TODO/enter.md T-2118, T-2219

    // ⭐ TODO/image.md T-0204 and T-0211. The image lock is taken here and
    // handed to the payload immediately before the fork that leads to its
    // exec, so a concurrent `rmi` or `prune` cannot delete the rootfs a
    // running container is executing out of. ⛔ In the LAUNCHER and not in
    // the caller: the caller exits as soon as the container is up.
    let held = store
        .hold(record)
        .map_err(|e| format!("holding the image: {e}"))?;
    // TODO/enter.md T-2054 (OQ-08): with a PID namespace no process of the
    // payload outlives its init, and this launcher holds the lock until the
    // init ends, so the payload gets no descriptor of the store.
    if !plan.pid_namespace {
        held.hand_to_payload()
            .map_err(|e| format!("handing the image lock to the payload: {e}"))?;
    }

    // ⭐ TODO/enter.md T-1411: where the record carries the loader drive
    // `create` decided, the launcher execs it with no chroot through
    // `spawn_userland`; else T-1339: the rung the probe selects, decided
    // where the payload is entered. The fallback line joins the container
    // log: the launcher's stderr is /dev/null.
    let mut init = None;
    // TODO/machine.md T-1968: the init of the image mounts no tmpfs of the
    // plan, so a limit there would be lost; `create` refuses it, and so here.
    if init_of_image(container) && !plan.tmpfs.is_empty() {
        return Err(
            "--tmpfs with size= is refused with --podvm-init=image: the init of the image \
                    mounts no tmpfs with a limit (TODO/machine.md T-1968)"
                .into(),
        );
    }
    let child = if init_of_image(container) {
        // TODO/enter.md T-2002: the init of the image is PID 1 of a PID
        // namespace, and the command of the record joins it after the boot.
        let entry = INIT_ENTRY
            .get()
            .ok_or("this program has no entry for the init of an image (TODO/enter.md T-2002)")?;
        let started = entry(&InitJob {
            container,
            pass: &plan.fds.pass,
            state: table::dir(store, &container.id).join(INIT_STATE),
        })?;
        init = Some(started.keep);
        podvm_enter::Child::of(started.pid)
    } else if container.userland_exec.is_empty() && (!layers.is_empty() || ro_root) {
        // TODO/enter.md T-2101: pod-enter mounts no overlay volume yet, so
        // this launcher takes a mount namespace of its own (and a user
        // namespace where it is not root), mounts each layer on the tree,
        // and enters the namespace rung there, whose mount namespace copies
        // the layers. No other rung: a layer is never a writable bind.
        // TODO/cli.md T-2108: the read-only root takes the same namespace.
        if container.rung != "namespace" {
            return Err(format!(
                "-v {}:{}:overlay needs the namespace rung, and the record names {} \
                 (TODO/enter.md T-2101)",
                layers[0].host, layers[0].guest, container.rung
            )
            .into());
        }
        let base = podvm_enter::envvar::first(&env, "PODVM_BINDS_BASE");
        // TODO/enter.md T-2107: and the devices of the host, which pod-enter
        // binds only in a user namespace of its own, not in this one.
        let lines =
            podvm_enter::overlay::prepare(std::path::Path::new(&container.rootfs), &layers, base)
                .map_err(|e| format!("starting in the launcher's own namespace: {e}"))?;
        // A log that takes no line stops the notes; the payload still runs.
        for line in lines {
            if writeln!(log, "{line}").is_err() {
                break;
            }
        }
        // TODO/enter.md T-2105: the payload under the namespace of the layers.
        plan.userns_ids = podvm_enter::lock::payload_ids(plan.userns_ids);
        if ro_root {
            // TODO/cli.md T-2108: the read-only root, and the root of the entry on it.
            let tree = std::path::Path::new(&container.rootfs);
            podvm_enter::read_only::seal(tree, &plan.volumes, &plan.tmpfs)
                .map_err(|e| format!("starting with --read-only: {e} (TODO/cli.md T-2108)"))?;
            root = RootDir::open(&container.rootfs).map_err(|e| e.to_string())?;
        }
        podvm_enter::spawn_namespace(&root, &plan, log).map_err(spawn_failure)?
    } else if container.userland_exec.is_empty() {
        let findings = podvm_probe::run();
        let selection = podvm_probe::select::Selection::choose(&findings);
        // TODO/enter.md T-2054: the init of the PID namespace takes its
        // title (`Plan::relay_title`) in pod-enter, with one thread.
        podvm_enter::spawn_selected(&root, &plan, selection.rung, log).map_err(spawn_failure)?
    } else {
        // ⭐ TODO/enter.md T-1653: the volumes of the record join the root
        // pair, so a working directory in a volume resolves in the volume.
        let volumes = podvm_enter::userland::volumes_of(&container.env);
        let maps =
            podvm_enter::userland::Maps::new(&podvm_enter::NAMES, &container.rootfs, &volumes)
                .map_err(|why| format!("starting with -v: {why}"))?;
        // TODO/enter.md T-1658: no chroot here, so the layer takes host
        // paths, each guest path through the table.
        // The emulator of the emulate tier, as the drive names it.
        let emu = container
            .userland_exec
            .iter()
            .find_map(|a| a.strip_prefix("--podvm-dispatch-emu="));
        // TODO/enter.md T-1985: `pod-enter` writes the write table of the
        // spec (`NAMES.write_table`, podcrates `v0.80.0`).
        plan.confine = container.of.hardening.confine_host_spec(&maps, emu)?;
        // TODO/enter.md T-2013: `exec=` for the first program.
        podvm_enter::check_exec_guest(&plan, &maps, &plan.argv)
            .map_err(|e| format!("{e} (TODO/enter.md T-2013)"))?;
        podvm_enter::spawn_userland(
            &root,
            &plan,
            &maps,
            podvm_enter::envvar::os(container.userland_exec.clone()),
            podvm_probe::select::Rung::Userland.word(),
            None,
            log,
        )
        .map_err(spawn_failure)?
    };
    let pid = child.pid;
    // TODO/supervise.md T-2201: the payload is spawned, so the launcher
    // leaves the leaf: an OOM event of the leaf can then take no process
    // but the payload's, and the launcher writes the end.
    let leaf = crate::leaf::leave().or_else(crate::report::own_leaf);
    Ok(Payload {
        pid,
        keep: Box::new(Kept {
            _report: container.of.hardening.report.as_ref().map(|r| Finish {
                store: store.root().to_path_buf(),
                id: container.id.clone(),
                report: r.into(),
                leaf,
            }),
            _memo: memo,
            _held: held,
            _root: root,
            _child: child,
            _init: init,
            _discard: container.rm.then(|| Discard {
                store: store.root().to_path_buf(),
                id: container.id.clone(),
                rootfs: container.rootfs.clone(),
            }),
        }),
    })
}

#[cfg(test)]
mod tests;

pub mod qemu; // TODO/enter.md T-2118
pub mod tmpfs; // TODO/machine.md T-1968

/// Is `host` the directory `base` or a path under it?
fn under(host: &str, base: &str) -> bool {
    let base = base.trim_end_matches('/');
    host == base || host.strip_prefix(base).is_some_and(|r| r.starts_with('/'))
}

/// The volumes of `PODVM_BINDS` (`GUEST:HOST[:ro]`, comma separated), as
/// pod-enter binds them (TODO/enter.md T-1920).
pub fn binds_of<S: AsRef<std::ffi::OsStr>>(env: &[S]) -> Vec<podvm_enter::VolumeBind> {
    let Some(v) = podvm_enter::envvar::first(env, "PODVM_BINDS") else {
        return Vec::new();
    };
    // PodUtils/podrunner#277: a source under the base opens under it with
    // no symbolic link, and pod-enter binds that descriptor.
    let base = podvm_enter::envvar::first(env, "PODVM_BINDS_BASE");
    v.split(',')
        .filter_map(|p| {
            let (guest, rest) = p.split_once(':')?;
            if rest.ends_with(OVERLAY_SUFFIX) {
                return None; // `overlays_of`
            }
            let (host, read_only) = match rest.strip_suffix(":ro") {
                Some(h) => (h, true),
                None => (rest, false),
            };
            Some(podvm_enter::VolumeBind {
                host: host.to_string(),
                guest: guest.to_string(),
                read_only,
                host_base: base.filter(|b| under(host, b)).map(str::to_string),
                // podcrates `v0.87.0` (T-2128): a plain bind; podvm mounts
                // each overlay volume itself (`overlays_of`, T-2101).
                overlay: None,
            })
        })
        .collect()
}

/// The suffix of an overlay volume in `PODVM_BINDS` (TODO/enter.md T-2101).
const OVERLAY_SUFFIX: &str = ":overlay";

/// The overlay volumes of `PODVM_BINDS` (`GUEST:HOST:overlay`), in their
/// order, which the launcher mounts itself; [`binds_of`] leaves them out
/// (TODO/enter.md T-2101).
pub fn overlays_of<S: AsRef<std::ffi::OsStr>>(env: &[S]) -> Vec<podvm_enter::userland::Volume> {
    let Some(v) = podvm_enter::envvar::first(env, "PODVM_BINDS") else {
        return Vec::new();
    };
    v.split(',')
        .filter_map(|p| {
            let (guest, rest) = p.split_once(':')?;
            let host = rest.strip_suffix(OVERLAY_SUFFIX)?;
            Some(podvm_enter::userland::Volume {
                guest: guest.to_string(),
                host: host.to_string(),
            })
        })
        .collect()
}
