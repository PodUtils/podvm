//! TODO/cli.md T-2305: find, make and start the box, then run the command
//! in it. Each step is a verb of podvm, run again from `/proc/self/exe`:
//! `run -d` makes the box, `start` starts a box that stopped, and `exec`
//! replaces this process at the end. The box is a container of the store
//! (the table, or the record of a guest of the machine tier), and the
//! record of T-2306 (`record.rs`) keeps its spec and why it stopped.

use std::io::IsTerminal;
use std::os::fd::AsFd;
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Command, Stdio};

use podvm_image::error::EXIT_RUNTIME_ERROR;
use podvm_supervise::table::{Mount, MountKind, State};

use pod_core::provision::Provision;
use pod_hostprobe::ladder::Ladder;

use super::record::{self, Record, Spec, Stopped};
use super::rung;
use super::size;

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
    /// The image of the record of the container or the machine.
    pub image: String,
    /// The isolation grade from the record ([`rung::grade`]); `None`
    /// where the record names none.
    pub grade: Option<String>,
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
                image: c.of.image.clone(),
                grade: rung::grade(&c.of.rung, None),
            }));
        }
        Err(e) if e.1 == Some(pod_core::Class::NotFound) => {}
        Err(e) => return Err(e.to_string()),
    }
    Ok(crate::windows::machine::find(name).map(|r| Kept {
        running: r.running(),
        rung: "machine".into(),
        binds_dir: machine_binds(&r.volumes, dir),
        image: r.image.clone(),
        grade: rung::grade("machine", Some(&r.grade)),
    }))
}

/// The argv of `podvm run -d` that makes the box. Each value of `spec`
/// is one word after its flag, and the image comes after each flag, so no
/// value of a `.podvm.toml` is read as a flag. The machine tier refuses
/// `--podvm-volume-base`: there the check of `config_paths::place` is
/// the only one. `data` (the binds or disks of `data::ready`) comes
/// before the bind of the directory, which goes over it.
pub fn make_argv(
    name: &str,
    dir: &str,
    spec: &Spec,
    route: rung::Route,
    data: &[String],
) -> Vec<String> {
    let mut v: Vec<String> = ["run", "-d", "--name", name]
        .iter()
        .map(|s| s.to_string())
        .collect();
    v.extend(data.iter().cloned());
    v.extend(["-v".to_string(), format!("{dir}:{dir}")]);
    for m in &spec.mounts {
        v.extend(["-v".to_string(), format!("{m}:{m}")]);
    }
    v.extend(["-w".to_string(), dir.to_string()]);
    for (k, val) in &spec.env {
        v.extend(["-e".to_string(), format!("{k}={val}")]);
    }
    if route == rung::Route::Machine {
        // A guest takes its size as RAM and vCPUs; `run` refuses --memory
        // and --cpus on the machine tier.
        if let Some(m) = spec.memory {
            v.push(format!("--podvm-mem={m}"));
        }
        if let Some(c) = spec.cpus {
            let n = c.div_ceil(1000).clamp(1, size::MOST_VCPUS);
            v.push(format!("--podvm-cpus={n}"));
        }
        v.push("--podvm-tier=machine".into());
    } else {
        if let Some(m) = spec.memory {
            v.extend(["--memory".to_string(), m.to_string()]);
        }
        if let Some(c) = spec.cpus {
            v.extend(["--cpus".to_string(), super::config::cpus_word(c)]);
        }
        if let Some(b) = &spec.base {
            v.push(format!("--podvm-volume-base={b}"));
        }
    }
    v.push(spec.image.clone());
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
pub fn step(args: &[String], shown: bool) -> Result<i32, String> {
    step_env(args, shown, &[])
}

/// [`step`] with the variables `env` set for the step.
fn step_env(args: &[String], shown: bool, env: &[(&str, &str)]) -> Result<i32, String> {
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
        .envs(env.iter().copied())
        .stdin(Stdio::null())
        .stdout(out)
        .status()
        .map_err(|e| format!("podvm {}: {e}", args[0]))?;
    Ok(st.code().unwrap_or_else(|| 128 + st.signal().unwrap_or(0)))
}

/// What the caller of [`ready`] wants of a box that stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Want {
    /// Run a command in it: a box that its user stopped is refused.
    Enter,
    /// `podvm box start`: start it, whoever stopped it.
    Start,
    /// `podvm box new` (TODO/cli.md T-2310): make it; a box, a container
    /// or a machine of the name is refused.
    Make,
    /// `podvm box rebuild`: remove the container or the machine and make
    /// it again, with the data of the box.
    Rebuild,
}

/// The line of a box that its user stopped (the rule of the issue).
pub fn refusal_of_stopped(name: &str) -> String {
    format!(
        "podvm box: the box {name} was stopped with podvm box stop; start it with: podvm \
         box start {name}"
    )
}

/// Make the box `name` in a provision (TODO/cli.md T-2306): the container
/// or the guest of `run -d` and the record are its resources, and an
/// error, a panic, SIGINT, SIGTERM or SIGHUP before the commit removes
/// both. The caller holds the lock of the box, and the store has no
/// container or machine of the name, so each one of the name is this one.
fn make(
    store: &podvm_image::Store,
    name: &str,
    dir: &str,
    spec: &Spec,
) -> Result<(Kept, Ladder, Spec), i32> {
    let fail = |e: String| {
        eprintln!("podvm box: {e}");
        EXIT_RUNTIME_ERROR
    };
    let mut findings = crate::run::probe_cache::findings("box", store);
    // T-2307: the rung under the trust of the spec, or exit 79. T-2317:
    // a guest fetches the store QEMU here, before the provision.
    let (route, ladder) = super::select::route_for(&mut findings, Some(store.root()), spec, true)?;
    let spec = &size::sized(spec, route).map_err(fail)?;
    // T-2308: the agent-box image of the pinned podos set, loaded once.
    if spec.image == super::podos::IMAGE {
        super::podos::ready(store).map_err(fail)?;
    }
    let guard = Provision::start().map_err(|e| fail(format!("the guard of the make: {e}")))?;
    // T-2306: the data of the box, kept or new; a new part is a resource.
    let data = super::data::ready(&guard, store.root(), name, dir, spec, route).map_err(fail)?;
    let argv = make_argv(name, dir, spec, route, &data.argv);
    let gone = name.to_string();
    // T-2312: with no emulation in the profile, a guest runs on KVM or
    // fails with its own error; the machine tier does not fall back to TCG.
    let env: &[(&str, &str)] = match (route, spec.profile.allow_emulation) {
        (rung::Route::Machine, false) => &[("PODVM_MACHINE_ACCEL", "kvm")],
        _ => &[],
    };
    let code = guard
        .make(
            || step_env(&argv, true, env),
            |_| move || drop(step(&["rm".into(), "-f".into(), gone], false)),
        )
        .map_err(fail)?;
    if code != 0 {
        eprintln!("podvm box: podvm run -d of the box {name} ended with {code}");
        return Err(code);
    }
    let Some(kept) = find(store, name, dir).map_err(fail)? else {
        eprintln!(
            "podvm box: podvm run -d of the box {name} exited 0, and the store has no \
             container or machine of that name"
        );
        return Err(EXIT_RUNTIME_ERROR);
    };
    let r = Record {
        name: name.to_string(),
        dir: dir.to_string(),
        spec: spec.clone(),
        rung: kept.rung.clone(),
        created: record::now(),
        stopped: None,
        data: data.kind,
    };
    let (root, gone) = (store.root().to_path_buf(), name.to_string());
    guard
        .make(
            || record::write(store.root(), &r),
            |_| move || drop(record::remove(&root, &gone)),
        )
        .map_err(fail)?;
    // T-2274: `[setup]` of the opt-in; a failure undoes the make.
    if let Some(s) = &spec.setup {
        super::setup::at_make(store.root(), name, dir, s).map_err(fail)?;
    }
    guard.commit();
    Ok((kept, ladder, spec.clone()))
}

/// Make the box `name` where the store has none, start it where it
/// stopped, keep its record, and print its line. `Err` is the exit code;
/// the line is on stderr. The lock of the box is held until the return.
pub fn ready(
    store: &podvm_image::Store,
    name: &str,
    dir: &str,
    spec: &Spec,
    want: Want,
) -> Result<(), i32> {
    let fail = |e: String| {
        eprintln!("podvm box: {e}");
        EXIT_RUNTIME_ERROR
    };
    let root = store.root();
    let _lock = record::lock(root, name).map_err(fail)?;
    let mut rec = record::read(root, name).map_err(fail)?;
    let mut new = None;
    let mut size_words = rec
        .as_ref()
        .and_then(|r| size::words(r.spec.cpus, r.spec.memory));
    let found = match find(store, name, dir).map_err(fail)? {
        Some(_) if want == Want::Rebuild => remove(name, "of the rebuild").map(|()| None)?,
        f => f,
    };
    if want == Want::Make && (rec.is_some() || found.is_some()) {
        eprintln!(
            "podvm box new: the store holds a box, a container or a machine with the name \
             {name}; give another NAME, or podvm box start {name} to start that box"
        );
        return Err(EXIT_RUNTIME_ERROR);
    }
    let mut kept = match found {
        Some(k) => k,
        None => {
            let (k, ladder, sized) = make(store, name, dir, spec)?;
            size_words = size::words(sized.cpus, sized.memory);
            new = Some(ladder);
            k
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
    // T-2307: a kept box under the trust of this call; a stopped guest
    // gets a new one below, and `make` checks that.
    if new.is_none() && (kept.running || kept.rung != "machine") {
        // T-2312: the profile first; no flag crosses it.
        let grade = kept.grade.as_deref();
        if let Err(l) = super::profile::check_kept(name, &kept.rung, grade, spec.profile) {
            eprintln!("podvm box: {l}");
            return Err(super::profile::EXIT_OUTSIDE_PROFILE);
        }
        match super::select::check_kept(name, &kept.rung, grade, spec.policy()) {
            Ok(line) => line.into_iter().for_each(|l| eprintln!("podvm box: {l}")),
            Err(l) => {
                eprintln!("podvm box: {l}");
                return Err(super::select::EXIT_BELOW_TRUST);
            }
        }
    }
    if !kept.running {
        if want == Want::Enter
            && rec
                .as_ref()
                .is_some_and(|r| r.stopped == Some(Stopped::User))
        {
            eprintln!("{}", refusal_of_stopped(name));
            return Err(EXIT_RUNTIME_ERROR);
        }
        // TODO/cli.md T-2310: a start revokes the reason of the stop
        // before it runs, so that a start that fails leaves no record
        // whose next line is "start it with: podvm box start".
        if let Some(r) = rec.as_mut().filter(|r| r.stopped.is_some()) {
            r.stopped = None;
            record::write(root, r).map_err(fail)?;
        }
        if kept.rung == "machine" {
            let again_spec = Spec {
                trust: spec.trust,
                allow_degraded: spec.allow_degraded,
                profile: spec.profile,
                ..rec
                    .as_ref()
                    .map_or_else(|| Spec::of_image(&kept.image), |r| r.spec.clone())
            };
            let (k, ladder, sized) = again(store, name, dir, &again_spec)?;
            size_words = size::words(sized.cpus, sized.memory);
            new = Some(ladder);
            kept = k;
        } else {
            let code = step(&["start".to_string(), name.to_string()], false).map_err(fail)?;
            if code != 0 {
                eprintln!(
                    "podvm box: podvm start {name} ended with {code}; `podvm logs {name}` \
                     shows the box, and `podvm box rm {name}` lets the next podvm box make \
                     a new one"
                );
                return Err(code);
            }
            // The launcher selects the rung again at each start.
            if let Some(k) = find(store, name, dir).map_err(fail)? {
                kept = k;
            }
        }
    }
    // A box of T-2305 has no record: the store keeps one from now.
    if new.is_none() {
        let want_rec = match &rec {
            Some(r) => Record {
                rung: kept.rung.clone(),
                stopped: None,
                ..r.clone()
            },
            None => Record {
                name: name.to_string(),
                dir: dir.to_string(),
                spec: Spec::of_image(&kept.image),
                rung: kept.rung.clone(),
                created: record::now(),
                stopped: None,
                data: None,
            },
        };
        if rec.as_ref() != Some(&want_rec) {
            record::write(root, &want_rec).map_err(fail)?;
        }
    }
    let mut line = rung::banner(name, &kept.rung, kept.grade.as_deref(), new.as_ref());
    if let Some(w) = size_words {
        line.push_str(&format!("; {w}"));
    }
    eprintln!("{line}");
    Ok(())
}

/// TODO/cli.md T-2305: a box on the machine tier that stopped. `podvm
/// start` refuses a stopped Linux guest (TODO/machine.md T-1750): the
/// guest has no disk of its own to boot again, as its root is the image
/// under a layer that ended with the guest. The box is its record (the
/// directory and the image), so podvm box removes the stopped guest with
/// `podvm rm -f` and makes a new one with `run -d`, as for a box whose
/// container is gone. The directory of the box is on the host and stays.
fn again(
    store: &podvm_image::Store,
    name: &str,
    dir: &str,
    spec: &Spec,
) -> Result<(Kept, Ladder, Spec), i32> {
    eprintln!(
        "podvm box: {name} is a stopped guest of the machine tier, whose root is the image \
         (TODO/machine.md T-1750); podvm box makes a new guest with the directory and the \
         image of the box, and a write of the old guest outside {dir} did not stay"
    );
    remove(name, "of the stopped guest")?;
    make(store, name, dir, spec)
}

/// `podvm rm -f NAME` of the container or the guest of a box; its data
/// and its record stay. `Err` is the exit code; the line is on stderr.
fn remove(name: &str, of: &str) -> Result<(), i32> {
    let rm = ["rm".to_string(), "-f".to_string(), name.to_string()];
    let code = step(&rm, false).map_err(|e| {
        eprintln!("podvm box: {e}");
        EXIT_RUNTIME_ERROR
    })?;
    if code != 0 {
        eprintln!(
            "podvm box: podvm rm -f {name} {of} ended with {code}; the record of the box \
             stays, and `podvm box rm {name}` removes the box"
        );
        return Err(code);
    }
    Ok(())
}

/// Replace this process with `podvm ARGS`: the terminal, the pipes and the
/// signals are the verb's own. The exit code of the run, or 125 and the
/// line where the call fails.
pub fn handoff(args: &[String]) -> i32 {
    let err = match podvm(args) {
        Ok(mut c) => c.exec(),
        Err(e) => {
            eprintln!("podvm box: {e}");
            return EXIT_RUNTIME_ERROR;
        }
    };
    eprintln!("podvm box: podvm {}: {err}", args[0]);
    EXIT_RUNTIME_ERROR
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
