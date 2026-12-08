//! `TOOL.md` section 6.6: pidfd, waitid, logs, the container lifecycle.
//!
//! Milestone M4, [`TODO/milestones.md`](../../../TODO/milestones.md) T-1105 and
//! [`TODO/supervise.md`](../../../TODO/supervise.md) T-0601 to T-0607.
//!
//! ⭐ **The mechanism is `pod-supervise` (PodUtils/podcrates).** The table,
//! the launcher, its lock, pidfd and control socket, the logs and the verbs
//! live there. This crate keeps what is podvm's: the settings (the store, its
//! lock, the `podvm_containers` key, the `podvm_` names, `podvm ps -a`,
//! docker's 125), the fields of a podvm record ([`table::Detail`]), the entry
//! of a payload ([`launcher`]: the probe, the plan of `podvm-enter`, the
//! image hold, the memo, the devices) and the ownership memo.
//!
//! ⭐ **Running state is launcher state.** [`table`] is the record and the
//! launcher is the only thing that writes `running` into it. A launcher that
//! was killed leaves a container marked [`table::State::Dead`] with the time
//! it was NOTICED rather than an exit code nobody measured.
//!
//! ⛔ **What podvm does not have, said once here rather than implied
//! everywhere:** a container is a chroot, not a namespace. There is no PID
//! namespace, so a payload's grandchildren that reparent are outside podvm's
//! reach; `stop` signals the payload and says so.

#![forbid(unsafe_op_in_unsafe_fn)]

pub mod launcher;
pub mod leaf; // TODO/supervise.md T-2201
pub mod report; // TODO/cli.md T-1825
/// TODO/cli.md T-2046: the log as a stream (`CHUNK`, `open`, `tail_start`,
/// `copy_range`, `Capped`), from `pod-supervise` (podcrates `v0.81.0`,
/// PodUtils/podvm#631). `open` and each read of a log refuse a symbolic
/// link at the place of the log.
pub use pod_supervise::stream;
pub mod table;

use podvm_image::Store;
use table::{Container, Detail};

pub use pod_supervise::end::{End, Reason, Residual};

pub mod tree;
pub use pod_supervise::{new_id, tail_offset};

/// Everything this crate can fail with, as one sentence for the caller,
/// and the class of `pod-supervise` where it gave one (TODO/supervise.md
/// T-1805): `NotFound` and `Usage` are the caller's error, exit 1.
#[derive(Debug)]
pub struct Error(pub String, pub Option<pod_core::Class>);

impl Error {
    /// An error of podvm's own, with no class.
    pub fn new(text: impl Into<String>) -> Error {
        Error(text.into(), None)
    }

    /// True where the caller named something that is not there, or asked
    /// for a change that the state of the container refuses.
    pub fn is_callers(&self) -> bool {
        matches!(
            self.1,
            Some(pod_core::Class::NotFound | pod_core::Class::Usage)
        )
    }
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// A failure of `pod-supervise` is its sentence: podvm's callers print it.
/// OR-B38-02 of the seventh outside pass (TODO/cli.md T-2073): the refusal
/// of a container table that does not parse takes the remedy, as the one of
/// `store.json` has it ([`TABLE_REMEDY`]).
impl From<pod_core::Failure> for Error {
    fn from(f: pod_core::Failure) -> Error {
        let mut text = f.chain();
        if f.class == pod_core::Class::Protocol && text.contains(TABLE_UNPARSED) {
            text.push_str(TABLE_REMEDY);
        }
        Error(text, Some(f.class))
    }
}

/// The words of `pod_supervise::table::decode` for a table that does not
/// parse.
const TABLE_UNPARSED: &str = "It is the container table of this tool";
/// The remedy that podvm adds to them.
pub const TABLE_REMEDY: &str =
    "; move it aside to start an empty table (podvm then knows no container of it)";

pub type Result<T> = std::result::Result<T, Error>;

// ⛔ **docker's codes, from the one file that holds them.**
// [`TODO/cli.md`](../../../TODO/cli.md) T-0802.
pub use podvm_probe::exit::EXIT_RUNTIME_ERROR;

/// podvm's settings for `pod-supervise`, for a store root.
///
/// ⛔ The table lock is the store's own lock (invariant I1 of
/// `crates/podvm-image/src/store.rs`), so a `prune` and a container write
/// cannot interleave. The key, the names and the files stay what podvm wrote
/// before the crate, so a store keeps its containers.
pub fn settings_at(root: &std::path::Path) -> pod_supervise::Settings {
    let mut s = pod_supervise::Settings::new(root);
    s.table_lock = root.join("lock");
    s.table_key = "podvm_containers".to_string();
    s.name_prefix = "podvm".to_string();
    s.list_command = Some("podvm ps -a".to_string());
    s.failed_code = EXIT_RUNTIME_ERROR;
    s
}

/// [`settings_at`] for a store.
pub fn settings(store: &Store) -> pod_supervise::Settings {
    settings_at(store.root())
}

/// A container name docker would generate, for a caller that gave none.
pub fn generated_name(id: &str) -> String {
    pod_supervise::generated_name(&settings_at(std::path::Path::new("/")), id)
}

/// TODO/cli.md T-2289: note the store of a run in the index of stores of the
/// caller, so that a shell with other variables can say where the run is. The
/// entries of the verbs that make a run call it; [`create`] does not, so that
/// a test of the table writes nothing under the home. Best effort.
pub fn note_store(store: &Store) {
    let _ = Store::note_root(store.root());
}

/// Write a `created` record. ⛔ Nothing is started here: `create` and `start`
/// are two verbs because docker's are.
///
/// `userland_exec` is the detached userland drive TODO/enter.md T-1411
/// records: the exact loader argv, empty everywhere else. The launcher
/// execs it with no chroot where it is non-empty and enters through
/// `spawn_selected` where it is empty.
#[allow(clippy::too_many_arguments)]
pub fn create(
    store: &Store,
    name: Option<&str>,
    image: &str,
    manifest_digest: &str,
    rootfs: &str,
    argv: Vec<String>,
    env: Vec<String>,
    working_dir: String,
    rung: &str,
    completion: Vec<String>,
    completion_degraded: usize,
    userland_exec: Vec<String>,
) -> Result<Container> {
    let of = Detail {
        image: image.to_string(),
        manifest_digest: manifest_digest.to_string(),
        rootfs: rootfs.to_string(),
        rung: rung.to_string(),
        userland_exec,
        completion,
        completion_degraded,
        hardening: table::Hardening::default(),
    };
    // TODO/cli.md T-2180 (QA-B42-19): a name that a record of `--rm` of a
    // dead owner holds is free.
    if name.is_some() {
        let _ = list(store, true);
    }
    Ok(pod_supervise::create(
        &settings(store),
        name,
        podvm_enter::envvar::os(argv),
        podvm_enter::envvar::os(env),
        working_dir,
        of,
    )?)
}

/// Start a created container, returning once its payload is running.
///
/// TODO/supervise.md T-1807: since podcrates `v0.44.0` (podcrates@T-582)
/// `pod_supervise::start` clears the end fields of the run before itself.
pub fn start(store: &Store, want: &str, record: &podvm_image::Record) -> Result<Container> {
    start_coded(store, want, record).map_err(|(e, _)| e)
}

/// [`start`], and for a payload that the entry could not start the exit
/// code of that failure (126 or 127 for a command that is not invocable or
/// not found, as a foreground run gives), so that `run -d` ends with the
/// code of `run` (TODO/cli.md T-2070, OR-B38-12). The code comes from
/// `pod_supervise::launcher::EntryFailure` (podcrates `v0.88.0`, T-1581).
pub fn start_coded(
    store: &Store,
    want: &str,
    record: &podvm_image::Record,
) -> std::result::Result<Container, (Error, Option<i32>)> {
    pod_supervise::start(&settings(store), want, launcher::enter(store, record)).map_err(|f| {
        let code = pod_supervise::launcher::EntryFailure::of(&f).and_then(|e| e.code);
        (Error::from(f), code)
    })
}

/// The hold of a foreground payload: the record reads `Running` while it
/// runs, and `kill`, `stop`, `wait` and `ps` reach it.
pub type Hold = pod_supervise::Foreground<table::Detail>;

/// TODO/supervise.md T-1786: take the hold of the foreground payload
/// `payload_pid` of the container `want` (podcrates@T-573). The caller
/// reaps the payload and gives its code to [`Hold::finish`].
///
/// ⛔ TODO/supervise.md T-1708: a new thread takes the signal mask of its
/// creator, and a thread of the hold that leaves a forwarded signal
/// unblocked takes it with the default action: podvm ended 143 with the
/// payload still running. `pod_supervise::foreground` blocks the list of
/// `pod_enter::block_forwarded` around the spawn of its thread (podcrates
/// `v0.80.0`, PodUtils/podvm#616), so podvm no longer blocks it here.
pub fn foreground(store: &Store, want: &str, payload_pid: i64) -> Result<Hold> {
    Ok(pod_supervise::foreground(
        &settings(store),
        want,
        payload_pid,
    )?)
}

/// Send a signal to a running container's payload.
pub fn kill(store: &Store, want: &str, sig: i32) -> Result<Container> {
    reap_gone(store);
    Ok(pod_supervise::kill(&settings(store), want, sig)?)
}

/// SIGTERM, then wait, then SIGKILL. ⛔ Bounded at every step, and each
/// outcome is distinct: `TODO/RULES.md` section 8. A zero grace is SIGKILL at
/// once, as `docker stop -t 0` does (T-1691, issue 215).
pub fn stop(store: &Store, want: &str, timeout_ms: u64) -> Result<(Container, bool)> {
    reap_gone(store);
    Ok(pod_supervise::stop(&settings(store), want, timeout_ms)?)
}

/// Set the wall bound of a container before its start: at `wall_ms` after
/// the start the launcher kills the payload and its tree (TODO/cli.md
/// T-1655, `--timeout`).
pub fn set_wall(store: &Store, want: &str, wall_ms: Option<u64>) -> Result<Container> {
    Ok(pod_supervise::set_wall(&settings(store), want, wall_ms)?)
}

/// Keep the limits of a run in its record before its start (TODO/cli.md
/// T-1655): the launcher sets them in the child.
pub fn set_hardening(store: &Store, want: &str, h: table::Hardening) -> Result<()> {
    let s = settings(store);
    let c: Container = pod_supervise::get(&s, want)?;
    pod_supervise::table::update(&s, |t: &mut pod_supervise::table::Table<Detail>| {
        if let Some(x) = t.containers.iter_mut().find(|x| x.id == c.id) {
            x.of.hardening = h;
        }
        Ok::<_, pod_core::Failure>(())
    })?;
    Ok(())
}

/// TODO/probe.md T-1909: write the pids of a running record as the host
/// sees them. A run in a PID namespace of its own holds the pids of that
/// namespace, and `exec`, `cp` and `inspect` from outside read the record.
pub fn set_pids(store: &Store, want: &str, pid: i64, launcher_pid: i64) -> Result<()> {
    let s = settings(store);
    let c: Container = pod_supervise::get(&s, want)?;
    pod_supervise::table::update(&s, |t: &mut pod_supervise::table::Table<Detail>| {
        if let Some(x) = t.containers.iter_mut().find(|x| x.id == c.id) {
            x.pid = Some(pid);
            x.launcher_pid = Some(launcher_pid);
        }
        Ok::<_, pod_core::Failure>(())
    })?;
    Ok(())
}

/// Wait for a container to end. `None` is the bound, never a guess.
pub fn wait(store: &Store, want: &str, timeout_ms: u64) -> Result<(Container, Option<i32>)> {
    reap_gone(store);
    Ok(pod_supervise::wait(&settings(store), want, timeout_ms)?)
}

/// OR-B38-04 of the seventh outside pass (TODO/cli.md T-2074): `--rm` of
/// `run -d` and `create`. The launcher removes the record and the directory
/// of the container after the end of its run and the answer of each waiter
/// (`pod_supervise::auto_remove`, PodUtils/podvm#568), and podvm's part of
/// the launcher puts its tree aside after that (`launcher::Discard`). Set it
/// before the start.
pub fn auto_remove(store: &Store, want: &str) -> Result<()> {
    pod_supervise::auto_remove::<Detail>(&settings(store), want)?;
    Ok(())
}

/// Remove a container's record and its own directory.
///
/// TODO/image.md T-1709: the container's own tree goes with its record. A
/// record whose rootfs is not a container tree (an image's own tree, from
/// an older podvm) leaves that tree to the image verbs.
pub fn remove(store: &Store, want: &str, force: bool) -> Result<Container> {
    reap_gone(store);
    let c: Container = pod_supervise::remove(&settings(store), want, force)?;
    // TODO/image.md T-1781: put aside now, removed after podvm's exit.
    if let Err(e) = podvm_extract::tree::discard(store, &c.of.rootfs) {
        return Err(Error::new(format!(
            "{} is removed, and its rootfs {} stays: {e}",
            c.name, c.of.rootfs
        )));
    }
    Ok(c)
}

/// Every container, reconciled. A record of `--rm` whose owner is gone is
/// removed, not listed ([`reaped`]).
pub fn list(store: &Store, all: bool) -> Result<Vec<Container>> {
    reap_gone(store);
    let every = reap(store, pod_supervise::list(&settings(store), true)?);
    Ok(every
        .into_iter()
        .filter(|c| all || c.state == table::State::Running)
        .collect())
}

/// TODO/cli.md T-2289 (PodUtils/podvm#802): what the table of the store at
/// `root` holds, for the line that says where a container is. A read with
/// no lock, no reconcile and no write: the table is replaced by a rename.
/// `None` where the table is absent or does not parse. The caller checks
/// that it owns `root` ([`Store::other_roots`]).
pub struct Foreign {
    /// The records in the table.
    pub count: usize,
    /// Whether one of them has the name `want`, or an id that starts with it.
    pub has: bool,
}

pub fn foreign(root: &std::path::Path, want: Option<&str>) -> Option<Foreign> {
    let t = pod_supervise::table::read::<Detail>(&settings_at(root)).ok()?;
    let has = want.is_some_and(|w| {
        !w.is_empty()
            && t.containers
                .iter()
                .any(|c| c.name == w || c.id.starts_with(w))
    });
    Some(Foreign {
        count: t.containers.len(),
        has,
    })
}

pub fn get(store: &Store, want: &str) -> Result<Container> {
    reap_gone(store);
    let c = pod_supervise::get(&settings(store), want)?;
    if reaped(store, &c) {
        // The record is gone: the answer of a lookup now.
        return Ok(pod_supervise::get(&settings(store), want)?);
    }
    Ok(c)
}

/// TODO/cli.md T-2180 (QA-B42-19 of the twelfth outside pass): remove the
/// record of a run with `--rm` (`Container::rm`) whose owner a SIGKILL
/// ended, and its tree, and say whether it went. podvm runs no code after a
/// SIGKILL, so the next command that reads the table does what the run
/// could not, as the sweep of `Store::open` takes a staging file of a dead
/// writer (TODO/image.md T-2069). The owner is a lock that the hold of a
/// foreground run or the launcher holds for its whole life, not a pid: the
/// reconcile of pod-supervise calls a record whose lock is free `Dead`.
pub fn reaped(store: &Store, c: &Container) -> bool {
    c.state == table::State::Dead && c.rm && remove(store, &c.id, false).is_ok()
}

/// TODO/cli.md T-2180 and podcrates `v0.90.0` (T-2271 of podcrates,
/// T-2276): the reconcile of pod-supervise removes a record of `--rm`
/// whose launcher is gone, and the directory of the container, but it
/// does not know podvm's tree (`Detail::rootfs`). So podvm reads the
/// records of `--rm` that the table calls running before the reconcile
/// (a read with no lock: the table is replaced by a rename), and puts
/// aside the tree of each one that the reconcile removed. Each entry of
/// this crate that names or lists a container calls it first; the
/// reconcile in that entry then finds no change. A failed read or
/// reconcile removes no tree: the next command tries again.
pub fn reap_gone(store: &Store) {
    let held = |t: &table::Table| -> Vec<(String, String)> {
        t.containers
            .iter()
            .filter(|c| c.rm && c.state == table::State::Running)
            .map(|c| (c.id.clone(), c.of.rootfs.clone()))
            .collect()
    };
    let Ok(before) = table::read(store) else {
        return;
    };
    let before = held(&before);
    if before.is_empty() {
        return;
    }
    let Ok(after) = table::reconcile(store) else {
        return;
    };
    for (id, rootfs) in before {
        if after.containers.iter().all(|c| c.id != id) {
            // A run that ended as it should put its tree aside itself; a
            // tree that is gone already is no error.
            let _ = podvm_extract::tree::discard(store, &rootfs);
        }
    }
}

/// `cs` without each record that [`reaped`] removed.
fn reap(store: &Store, cs: Vec<Container>) -> Vec<Container> {
    cs.into_iter().filter(|c| !reaped(store, c)).collect()
}

/// Every container record referencing one manifest digest, running or not.
///
/// TODO/image.md T-1322. One query, three callers (`run --rm`, `rmi`,
/// `prune`): docker's removal rule keys on any container, and `create`
/// takes no hold, so only the records see a created container's
/// reference. Reconciled first, so a dead launcher's record reads `Dead`
/// rather than haunting the answer as `Running`.
pub fn referencing(store: &Store, manifest_digest: &str) -> Result<Vec<Container>> {
    reap_gone(store);
    Ok(reap(
        store,
        pod_supervise::matching(&settings(store), |c: &Container| {
            c.manifest_digest == manifest_digest
        })?,
    ))
}

/// The container's captured output.
pub fn logs(store: &Store, want: &str) -> Result<Vec<u8>> {
    reap_gone(store);
    Ok(pod_supervise::logs::<Detail>(&settings(store), want)?)
}

/// Follow a container's log until it reaches a terminal state
/// (TODO/supervise.md T-1318).
pub fn follow(store: &Store, want: &str, out: &mut dyn std::io::Write) -> Result<()> {
    Ok(pod_supervise::follow::<Detail>(
        &settings(store),
        want,
        out,
    )?)
}

/// The log file of the container `want`, open for a read with no link
/// followed, and its length at the open. `None`: the container wrote
/// nothing yet (TODO/cli.md T-2046).
pub fn open_log(store: &Store, want: &str) -> Result<Option<(std::fs::File, u64)>> {
    Ok(pod_supervise::stream::open_log::<Detail>(
        &settings(store),
        want,
    )?)
}

/// Follow the log of `want` from the byte `from` until the container ends
/// (TODO/cli.md T-1337).
pub fn follow_from(
    store: &Store,
    want: &str,
    out: &mut dyn std::io::Write,
    from: u64,
) -> Result<()> {
    Ok(pod_supervise::follow_from::<Detail>(
        &settings(store),
        want,
        out,
        from,
    )?)
}

/// [`follow_from`] up to `limit` bytes: the follow ends at the bound, or
/// at the end of the container. Gives the count of bytes written
/// (TODO/cli.md T-2046, `--limit-bytes`).
pub fn follow_from_limit(
    store: &Store,
    want: &str,
    out: &mut dyn std::io::Write,
    from: u64,
    limit: u64,
) -> Result<u64> {
    Ok(pod_supervise::follow_from_limit::<Detail>(
        &settings(store),
        want,
        out,
        from,
        limit,
    )?)
}

/// Follow a container's log from its last `n` lines (TODO/cli.md T-1337).
pub fn follow_tail(store: &Store, want: &str, out: &mut dyn std::io::Write, n: u64) -> Result<()> {
    Ok(pod_supervise::follow_tail::<Detail>(
        &settings(store),
        want,
        out,
        n,
    )?)
}

#[cfg(test)]
mod tests;
