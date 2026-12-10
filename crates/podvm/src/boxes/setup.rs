//! TODO/cli.md T-2274: `[setup]` of a `.podvm.toml` and `podvm box
//! provision` (PodUtils/podvm#785, requirement 3 and 4).
//!
//! ⛔ `[setup]` is code of the repository. It runs in the box, never on the
//! host, and only where the caller asks for it: `--trust-repo`, or the
//! directory of the file in `setup.trusted_repos` of the user's
//! `config.toml`. With no opt-in, the record of the box holds no `[setup]`
//! and podvm says so in one line.
//!
//! The commands of `setup.run` run once in a new container or guest, after
//! the make and before the commit of the provision (`keep::make`): a
//! failure undoes the make as a signal does, so no box stays half made.
//! `podvm box provision NAME` runs the `[setup]` of the record again in the
//! box that runs, and a failure there leaves the box as it is. Each command
//! is `sh -c COMMAND` with `podvm exec` in the directory of the box, with a
//! timeout; its stdout and stderr go to the log of the box
//! (`boxes/NAME.setup.log`, mode 0600, at most [`LOG_MOST`] bytes of each
//! command). A failure names the command, its exit code and the log.

use std::fs::File;
use std::io::{Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use toml::{Table, Value};

use crate::profile::values::{article, integer, only_in, strings};

/// The keys of `[setup]` that this podvm takes.
const KEYS: &[&str] = &["run", "needs", "timeout"];
/// The most commands of `setup.run`, and the most names of `setup.needs`.
pub const MAX_COMMANDS: usize = 64;
/// The timeout of one command where `setup.timeout` gives none, in seconds.
pub const TIMEOUT: u64 = 600;
/// The longest timeout of one command, in seconds (one day).
pub const TIMEOUT_MOST: i64 = 86_400;
/// The most bytes of the log of one run of `[setup]`; the rest is dropped
/// with one line in the log.
pub const LOG_MOST: u64 = 16 << 20;
/// How long podvm reads the output after the command ends: a process that
/// the command left in the box can hold the pipe.
const DRAIN: Duration = Duration::from_secs(2);

/// `[setup]`, checked.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Setup {
    /// `setup.run`: each command, for `sh -c`.
    pub run: Vec<String>,
    /// `setup.needs`: the programs that must be on the PATH of the box.
    pub needs: Vec<String>,
    /// `setup.timeout`: the seconds of each command.
    pub timeout: u64,
}

/// Read `[setup]`. `setup.run` is one string or an array of strings.
pub fn parse(t: &Table) -> Result<Setup, String> {
    only_in(t, "setup", KEYS, "")?;
    let run = match t.get("run") {
        None => Vec::new(),
        Some(Value::String(s)) => vec![s.clone()],
        Some(Value::Array(_)) => strings(t, "setup", "run")?,
        Some(other) => {
            return Err(format!(
                "`setup.run` must be a string or an array of strings, not {}",
                article(other)
            ));
        }
    };
    let needs = strings(t, "setup", "needs")?;
    if run.len() > MAX_COMMANDS || needs.len() > MAX_COMMANDS {
        return Err(format!(
            "`setup.run` and `setup.needs` hold at most {MAX_COMMANDS} entries each"
        ));
    }
    for c in &run {
        if c.trim().is_empty() || c.contains('\0') || c.len() > super::config::MAX_VALUE {
            return Err(format!(
                "`setup.run` entry {c:?}: a command of 1 to {} bytes with no NUL",
                super::config::MAX_VALUE
            ));
        }
    }
    for n in &needs {
        let ok = !n.is_empty()
            && n.len() <= 255
            && !n.starts_with('-')
            && n.bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-' | b'+'));
        if !ok {
            return Err(format!(
                "`setup.needs` entry {n:?}: the name of a program (letters, digits, '_', \
                 '.', '-', '+'; not '-' first)"
            ));
        }
    }
    let timeout = integer(t, "setup", "timeout", 1, TIMEOUT_MOST)?.map_or(TIMEOUT, |n| n as u64);
    if run.is_empty() && needs.is_empty() {
        return Err("`[setup]` holds no `run` and no `needs`".into());
    }
    Ok(Setup {
        run,
        needs,
        timeout,
    })
}

/// The path of the log of `[setup]` of the box `name`.
pub fn log_path(root: &Path, name: &str) -> PathBuf {
    root.join("boxes").join(format!("{name}.setup.log"))
}

/// Remove the log of the box `name`; no log is no error.
pub fn forget(root: &Path, name: &str) {
    let _ = std::fs::remove_file(log_path(root, name));
}

/// A new, empty log (mode 0600, no link followed).
fn open_log(path: &Path) -> Result<File, String> {
    use podvm_probe::sys::O_NOFOLLOW;
    std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .custom_flags(O_NOFOLLOW as i32)
        .open(path)
        .map_err(|e| format!("the log {}: {e}", path.display()))
}

/// The commands of a run of `s`: a check of each name of `needs`, then
/// each command of `run`.
pub fn commands(s: &Setup) -> Vec<String> {
    let mut v: Vec<String> = s
        .needs
        .iter()
        .map(|n| format!("command -v '{n}' >/dev/null"))
        .collect();
    v.extend(s.run.iter().cloned());
    v
}

/// What one command gave.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Code(i32),
    /// The timeout ended it.
    Timeout,
}

/// The line of a command of `s` (the `i`th of [`commands`]) that failed.
pub fn failure(s: &Setup, i: usize, cmd: &str, out: Outcome, log: &Path) -> String {
    let what = if i < s.needs.len() {
        format!(
            "`setup.needs` names {}, and the box has no such program on its PATH",
            s.needs[i]
        )
    } else {
        match out {
            Outcome::Code(c) => format!("the command {cmd:?} of `setup.run` ended with {c}"),
            Outcome::Timeout => format!(
                "the command {cmd:?} of `setup.run` ran longer than its timeout of {} s, and \
                 podvm ended it",
                s.timeout
            ),
        }
    };
    format!("[setup]: {what} (the log: {})", log.display())
}

/// Run the `[setup]` of the box `name` in its directory `dir`. `Err` is
/// the line of the first command that failed; the rest do not run.
pub fn run(root: &Path, name: &str, dir: &str, s: &Setup) -> Result<(), String> {
    let path = log_path(root, name);
    let log = open_log(&path)?;
    let timeout = Duration::from_secs(s.timeout);
    for (i, cmd) in commands(s).iter().enumerate() {
        let mut head = log.try_clone().map_err(|e| e.to_string())?;
        writeln!(head, "# podvm box setup: {cmd}").map_err(|e| e.to_string())?;
        match one(name, dir, cmd, &log, timeout)? {
            Outcome::Code(0) => {}
            out => return Err(failure(s, i, cmd, out, &path)),
        }
    }
    Ok(())
}

/// [`run`] in a new box, before the commit of its make: the line of a
/// failure says that the make is undone.
pub fn at_make(root: &Path, name: &str, dir: &str, s: &Setup) -> Result<(), String> {
    eprintln!(
        "podvm box: [setup] of {name}: {} command(s), each with a timeout of {} s",
        commands(s).len(),
        s.timeout
    );
    run(root, name, dir, s)
        .map_err(|e| format!("{e}; podvm box removes the box {name}, as a make that fails does"))
}

/// Run `sh -c cmd` in the box with `podvm exec`, its output to `log`,
/// and end its process group at the timeout.
fn one(name: &str, dir: &str, cmd: &str, log: &File, timeout: Duration) -> Result<Outcome, String> {
    let exe = std::env::current_exe().map_err(|e| format!("the path of podvm: {e}"))?;
    let (reader, writer) = std::io::pipe().map_err(|e| format!("a pipe: {e}"))?;
    let w2 = writer.try_clone().map_err(|e| format!("a pipe: {e}"))?;
    let mut child = {
        let mut c = Command::new(exe);
        c.args(["exec", "-w", dir, name, "sh", "-c", cmd])
            .stdin(Stdio::null())
            .stdout(writer)
            .stderr(w2)
            .process_group(0);
        c.spawn().map_err(|e| format!("podvm exec: {e}"))?
        // `c` drops here, and with it the copies of the pipe in podvm.
    };
    let out = log.try_clone().map_err(|e| e.to_string())?;
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(copy_bounded(reader, out));
    });
    let end = Instant::now() + timeout;
    let st = loop {
        match child.try_wait() {
            Ok(Some(st)) => break Some(st),
            Ok(None) if Instant::now() >= end => break None,
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(e) => return Err(format!("podvm exec: {e}")),
        }
    };
    let Some(st) = st else {
        let _ = podvm_probe::sys::kill(-i64::from(child.id()), 9);
        let _ = child.wait();
        return Ok(Outcome::Timeout);
    };
    // The reader ends with the pipe; a process left in the box can hold
    // it, and podvm does not wait for that.
    let _ = rx.recv_timeout(DRAIN);
    Ok(Outcome::Code(
        st.code().unwrap_or_else(|| 128 + st.signal().unwrap_or(0)),
    ))
}

/// Copy `r` to `w`, at most [`LOG_MOST`] bytes; read and drop the rest.
fn copy_bounded(mut r: impl Read, mut w: impl Write) -> std::io::Result<u64> {
    let mut buf = [0u8; 8192];
    let mut written = 0u64;
    let mut cut = false;
    loop {
        let n = match r.read(&mut buf) {
            Ok(0) => return Ok(written),
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(e),
        };
        let room = LOG_MOST.saturating_sub(written).min(n as u64) as usize;
        if room > 0 {
            w.write_all(&buf[..room])?;
            written += room as u64;
        }
        if room < n && !cut {
            cut = true;
            writeln!(w, "\n# podvm box setup: the log ends at {LOG_MOST} bytes")?;
        }
    }
}

/// The line where a `.podvm.toml` has a `[setup]` and the caller gave no
/// opt-in.
pub fn not_asked(file: &str) -> String {
    format!(
        "{file}: `[setup]` does not run: it is code of the repository, and podvm runs it \
         only with --trust-repo or with the directory in setup.trusted_repos of the \
         user's config.toml"
    )
}

/// `podvm box provision NAME`: the `[setup]` of the record, again, in the
/// box that runs.
pub(super) fn provision(store: &podvm_image::Store, name: &str) -> Result<(), super::verbs::Fail> {
    use super::verbs::{no_box, Fail};
    let root = store.root();
    let Some(r) = super::record::read(root, name)? else {
        return Err(Fail::Code(no_box("provision", name)));
    };
    let Some(s) = &r.spec.setup else {
        return Err(Fail::Line(format!(
            "the box {name} has no [setup]: its .podvm.toml has none, or podvm box made it \
             with no --trust-repo; podvm box rm {name}, then podvm box --trust-repo, makes \
             it with the [setup]"
        )));
    };
    if !super::keep::find(store, name, &r.dir)?.is_some_and(|k| k.running) {
        return Err(Fail::Line(format!(
            "the box {name} does not run; podvm box start {name} starts it"
        )));
    }
    run(root, name, &r.dir, s).map_err(Fail::Line)?;
    eprintln!(
        "podvm box provision: the [setup] of {name} ran ({} command(s); the log: {})",
        commands(s).len(),
        log_path(root, name).display()
    );
    println!("{name}");
    Ok(())
}
