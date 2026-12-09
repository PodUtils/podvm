//! TODO/cli.md T-2305: find, make and start the box, then run the command
//! in it. Each step is a verb of podvm, run again from `/proc/self/exe`:
//! `run -d` makes the box, `start` starts a box that stopped, and `exec`
//! replaces this process at the end. The store of a box is the store of
//! containers (the table, or the record of a guest of the machine tier);
//! T-2306 adds the record of the spec of a box.

use std::io::IsTerminal;
use std::os::fd::AsFd;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Command, Stdio};

use podvm_image::error::EXIT_RUNTIME_ERROR;
use podvm_supervise::table::{Mount, MountKind, State};

use super::rung;

/// The command that keeps a box alive: a sleep of about 68 years, with the
/// `sleep` of the image (GNU and busybox both take the number).
pub const KEEPER: [&str; 2] = ["sleep", "2147483647"];

/// A box that the store holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Kept {
    pub running: bool,
    /// The rung of the record; `machine` for a guest of the machine tier.
    pub rung: String,
    /// True where the box binds the directory at the same path.
    pub binds_dir: bool,
}

/// True where `mounts` has a bind of `dir` at `dir`.
pub fn binds(mounts: Option<&[Mount]>, dir: &str) -> bool {
    mounts
        .unwrap_or_default()
        .iter()
        .any(|m| m.kind == MountKind::Bind && m.source == dir && m.destination == dir)
}

/// True where the `volumes` of a machine record (a line each: the mode,
/// the host path and the guest path, with a tab between) bind `dir` at
/// `dir`.
pub fn machine_binds(volumes: &str, dir: &str) -> bool {
    volumes.lines().any(|l| {
        let mut f = l.split('\t').skip(1);
        f.next() == Some(dir) && f.next() == Some(dir)
    })
}

/// The box `name`, or `None` where the store has no container and no
/// machine of that name.
pub fn find(store: &podvm_image::Store, name: &str, dir: &str) -> Result<Option<Kept>, String> {
    match podvm_supervise::get(store, name) {
        Ok(c) => {
            return Ok(Some(Kept {
                running: c.state == State::Running,
                rung: c.of.rung.clone(),
                binds_dir: binds(c.of.hardening.mounts.as_deref(), dir),
            }));
        }
        Err(e) if e.1 == Some(pod_core::Class::NotFound) => {}
        Err(e) => return Err(e.to_string()),
    }
    Ok(crate::windows::machine::find(name).map(|r| Kept {
        running: r.running(),
        rung: "machine".into(),
        binds_dir: machine_binds(&r.volumes, dir),
    }))
}

/// The argv of `podvm run -d` that makes the box.
pub fn make_argv(name: &str, dir: &str, image: &str, route: rung::Route) -> Vec<String> {
    let mut v: Vec<String> = ["run", "-d", "--name", name, "-v"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    v.push(format!("{dir}:{dir}"));
    v.extend(["-w".to_string(), dir.to_string()]);
    if route == rung::Route::Machine {
        v.push("--podvm-tier=machine".into());
    }
    v.push(image.to_string());
    v.extend(KEEPER.iter().map(|s| s.to_string()));
    v
}

/// The argv of `podvm exec` that runs `cmd` (or `/bin/sh`) in the box.
pub fn enter_argv(name: &str, dir: &str, cmd: &[String], tty: bool) -> Vec<String> {
    let mut v = vec!["exec".to_string(), "-i".to_string()];
    if tty {
        v.push("-t".into());
    }
    v.extend(["-w".to_string(), dir.to_string(), name.to_string()]);
    if cmd.is_empty() {
        v.push("/bin/sh".into());
    } else {
        v.extend(cmd.iter().cloned());
    }
    v
}

/// podvm itself, with `args`.
fn podvm(args: &[String]) -> Result<Command, String> {
    let exe = std::env::current_exe().map_err(|e| format!("the path of podvm: {e}"))?;
    let mut c = Command::new(exe);
    c.args(args);
    Ok(c)
}

/// Run `podvm ARGS` with no stdin. The stdout of `podvm box` is the
/// command's: the stdout of the step goes to stderr where `shown` (the
/// lines of a pull of `run -d`), else nowhere (the name that `start`
/// prints). The exit code, or 128 and the signal.
fn step(args: &[String], shown: bool) -> Result<i32, String> {
    let out = if shown {
        let err = std::io::stderr()
            .as_fd()
            .try_clone_to_owned()
            .map_err(|e| format!("a copy of stderr: {e}"))?;
        Stdio::from(err)
    } else {
        Stdio::null()
    };
    let st = podvm(args)?
        .stdin(Stdio::null())
        .stdout(out)
        .status()
        .map_err(|e| format!("podvm {}: {e}", args[0]))?;
    Ok(st.code().unwrap_or_else(|| 128 + st.signal().unwrap_or(0)))
}

/// Make the box `name` where the store has none, start it where it
/// stopped, and print its line. `Err` is the exit code; the line is on
/// stderr.
pub fn ready(name: &str, dir: &str, image: &str) -> Result<(), i32> {
    let fail = |e: String| {
        eprintln!("podvm box: {e}");
        EXIT_RUNTIME_ERROR
    };
    let store = podvm_image::open_store().map_err(|e| {
        eprintln!("podvm box: {e}");
        e.exit_code()
    })?;
    let mut new = None;
    let kept = match find(&store, name, dir).map_err(fail)? {
        Some(k) => k,
        None => {
            let findings = crate::run::probe_cache::findings("box", &store);
            let ladder = rung::ladder(&findings);
            let code =
                step(&make_argv(name, dir, image, rung::route(&ladder)), true).map_err(fail)?;
            // A second `podvm box` in the same directory can make the box
            // at the same time: its box is this box.
            match find(&store, name, dir).map_err(fail)? {
                Some(k) if code == 0 || k.binds_dir => {
                    new = (code == 0).then_some(ladder);
                    k
                }
                _ if code == 0 => {
                    eprintln!(
                        "podvm box: podvm run -d of the box {name} exited 0, and the store \
                         has no container or machine of that name"
                    );
                    return Err(EXIT_RUNTIME_ERROR);
                }
                _ => {
                    eprintln!("podvm box: podvm run -d of the box {name} ended with {code}");
                    return Err(code);
                }
            }
        }
    };
    if !kept.binds_dir {
        eprintln!(
            "podvm box: {name} is a container or a machine that does not bind {dir} at the \
             same path, so it is not the box of {dir}; give --name, or remove it with \
             `podvm rm -f {name}`"
        );
        return Err(EXIT_RUNTIME_ERROR);
    }
    let mut rung_now = kept.rung;
    if !kept.running {
        let code = step(&["start".to_string(), name.to_string()], false).map_err(fail)?;
        if code != 0 {
            eprintln!(
                "podvm box: podvm start {name} ended with {code}; `podvm logs {name}` shows \
                 the box, and `podvm rm -f {name}` lets the next podvm box make a new one"
            );
            return Err(code);
        }
        // The launcher selects the rung again at each start.
        if let Some(k) = find(&store, name, dir).map_err(fail)? {
            rung_now = k.rung;
        }
    }
    eprintln!("{}", rung::banner(name, &rung_now, new.as_ref()));
    Ok(())
}

/// Replace this process with `podvm exec` of `cmd` in the box: its exit
/// code is the exit code of the run, and a signal of the terminal reaches
/// it with no podvm between.
pub fn enter(name: &str, dir: &str, cmd: &[String]) -> i32 {
    let tty = std::io::stdin().is_terminal() && std::io::stdout().is_terminal();
    let argv = enter_argv(name, dir, cmd, tty);
    let err = match podvm(&argv) {
        Ok(mut c) => c.exec(),
        Err(e) => {
            eprintln!("podvm box: {e}");
            return EXIT_RUNTIME_ERROR;
        }
    };
    eprintln!("podvm box: podvm exec: {err}");
    EXIT_RUNTIME_ERROR
}
