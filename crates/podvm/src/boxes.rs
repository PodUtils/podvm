//! `podvm box`: a box that stays, named from the directory (TODO/cli.md
//! T-2272, PodUtils/podvm#783; this first part is T-2305).
//!
//! `podvm box -- COMMAND` runs COMMAND in the box of the current
//! directory, and `podvm box` gives a shell there. The box is a container
//! of podvm that stays: the first call makes it with `podvm run -d`, a
//! later call takes it (and starts it again where it stopped), and each
//! call ends with `podvm exec` in it, so the exit code is the exit code of
//! the command. podvm adds no second runtime: each step is a verb of
//! podvm, run again from `/proc/self/exe`, with its own entry, its own
//! checks and its own messages.
//!
//! ⛔ The zero-mutation rule of the issue: `--help`, a bad flag and a bad
//! operand return before podvm opens the store, so they make no file and
//! no directory (`tests/box_verb.rs`).

mod config; // TODO/cli.md T-2274
mod config_paths;
#[cfg(test)]
mod config_tests;
mod keep;
mod name;
mod record; // TODO/cli.md T-2306
mod rung;
mod size; // TODO/cli.md T-2309
#[cfg(test)]
mod tests;
mod verbs; // TODO/cli.md T-2310
mod verbs_more;
#[cfg(test)]
mod verbs_tests;

use std::path::PathBuf;

use podvm_image::error::{EXIT_CLI_ERROR, EXIT_FLAG_ERROR, EXIT_RUNTIME_ERROR};

/// The image of a new box where `--image` gives none. TODO/cli.md T-2308
/// replaces it with the agent-box image of the pinned podos release.
pub const DEFAULT_IMAGE: &str = "mirror.gcr.io/library/debian:trixie-slim";

pub(crate) const USAGE: &str = "\
usage: podvm box [--name NAME] [--image IMAGE] [-- COMMAND [ARG...]]
       podvm box ls | exec | stop | start | rm [OPTIONS]

Runs COMMAND in the box of the current directory, or /bin/sh where no
COMMAND is given. The exit code is the exit code of COMMAND.

A box is a container that stays. Its name comes from the directory:
box-SLUG-HASH, with SLUG from the last part of the path and HASH the
first 6 hex digits of the SHA-256 of the path. A second podvm box in the
same directory takes the same box, and starts it again where it stopped.

The first podvm box makes the box with `podvm run -d`: the image, the
directory at the same path (-v DIR:DIR), and the directory as the
working directory. It takes the machine tier where the rung machine/kvm
is available (`podvm doctor` shows it), else the rung that `podvm run`
takes. One line on stderr names the box, its rung and its isolation
grade. The command runs with `podvm exec`: -i, and -t where stdin and
stdout are terminals.

  --name NAME    the box NAME, not the name from the directory
  --image IMAGE  the image of a new box (default:
                 mirror.gcr.io/library/debian:trixie-slim); a kept box
                 keeps its image. The image needs sh and sleep.
  -h, --help     print this usage and exit 0

The store keeps a record of each box: its directory, its image, its
rung, and why it stopped. A box that podvm box stop stopped is refused
until podvm box start; a box that stopped in another way starts again.
A guest of the machine tier has the image as its root, so a box on the
machine tier that stopped gets a new guest of its directory and image:
only the directory stays.
A signal or an error during the make of a box removes its container and
its record.

.podvm.toml: podvm box reads the file in the current directory, or in
the nearest parent up to the root of the git repository (the first
directory with .git). Flags go over the file, and the file goes over the
defaults. The record of the box keeps the spec of its make, and a kept
box keeps that spec. The file is UTF-8 of at most 64 KiB, and each key
outside this schema is refused:

  schema = 1                     required
  name = \"NAME\"                  the name of the box (--name goes over it)
  [os] image = \"IMAGE\"           the image (--image goes over it)
  [box] mounts = [\"PATH\"]        paths under the directory of the file
  [box] siblings = [\"NAME\"]      directories beside it; an absent one is
                                 left out with a line
  [env.set] NAME = \"VALUE\"       the environment of the box
  [limits] memory, cpus          as run --memory and --cpus

Each path binds at the same path. A path with `..`, an absolute path and
a path through a symbolic link are refused. podvm runs no command of the
file on the host. [caps] is ignored with a line. extends, [setup],
[remote] and the other keys of PodUtils/podvm#785 are refused until
podvm takes them, and so are the variables PODVM_*, LD_*, BASH_ENV and
ENV. A refusal is one line and exit 125, before the store opens.

  ls      list the boxes from their records
  exec    run a command in a box
  stop    stop a box; podvm box start starts it again
  start   start a box
  rm      remove a box and its record
  logs    print the log of a box (-f, --tail N)
  restart stop a box and start it again
  cp      copy a file between the host and a box (NAME:PATH or :PATH)

`podvm box VERB --help` prints the usage of VERB. The help and a bad flag
make no file.
";

/// The arguments of `podvm box`.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Args {
    pub name: Option<String>,
    pub image: Option<String>,
    /// The command; empty for a shell.
    pub cmd: Vec<String>,
}

/// What the arguments ask for.
#[derive(Debug, PartialEq, Eq)]
pub enum Parsed {
    /// Print this usage.
    Help(&'static str),
    Run(Args),
    Verb(verbs::Verb),
}

/// Parse the arguments. `Err` is the exit code; the line is on stderr.
/// Each word after `--` is the command's.
pub fn parse(args: &[String]) -> Result<Parsed, i32> {
    if let Some(word) = args.first()
        && let Some(usage) = verbs::usage_of(word)
    {
        return Ok(match verbs::parse(word, &args[1..])? {
            Some(v) => Parsed::Verb(v),
            None => Parsed::Help(usage),
        });
    }
    let mut a = Args::default();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        if arg == "--" {
            a.cmd = it.cloned().collect();
            break;
        }
        if !arg.starts_with('-') || arg == "-" {
            eprintln!(
                "podvm box: {arg:?} is no verb of box: the verbs are ls, exec, stop, start \
                 and rm, and `podvm box -- COMMAND` runs COMMAND in the box of this \
                 directory (the other verbs of the box are TODO/cli.md T-2310)"
            );
            crate::parity::short_usage("box", USAGE);
            return Err(EXIT_CLI_ERROR);
        }
        crate::parity::admit("box", arg, USAGE)?;
        let (flag, inline) = match arg.split_once('=') {
            Some((f, v)) => (f, Some(v.to_string())),
            None => (arg.as_str(), None),
        };
        let mut value = || -> Result<String, i32> {
            inline
                .clone()
                .or_else(|| it.next().cloned())
                .ok_or_else(|| {
                    eprintln!("podvm box: {flag} needs a value");
                    crate::parity::short_usage("box", USAGE);
                    EXIT_FLAG_ERROR
                })
        };
        match flag {
            "-h" | "--help" => return Ok(Parsed::Help(USAGE)),
            "--name" => a.name = Some(crate::run::name_arg("box", &value()?)?),
            "--image" => {
                let v = value()?;
                if v.is_empty() {
                    eprintln!("podvm box: --image needs a reference, not an empty word");
                    return Err(EXIT_FLAG_ERROR);
                }
                a.image = Some(v);
            }
            other => return Err(crate::parity::no_arm("box", other)),
        }
    }
    Ok(Parsed::Run(a))
}

/// The canonical current directory, or the line of why there is none.
fn here() -> Result<PathBuf, String> {
    let cwd = std::env::current_dir().map_err(|e| format!("the current directory: {e}"))?;
    std::fs::canonicalize(&cwd).map_err(|e| format!("{}: {e}", cwd.display()))
}

/// The canonical current directory as text and the name of its box, or
/// the line of why it cannot be the directory of a box.
fn here_name() -> Result<(String, String), String> {
    let dir = here()?;
    if let Some(why) = name::refusal(&dir) {
        return Err(why);
    }
    let Some(text) = dir.to_str() else {
        return Err(format!(
            "the path {} is not UTF-8, and the verbs of podvm take UTF-8 words",
            dir.display()
        ));
    };
    Ok((text.to_string(), name::of_dir(&dir)))
}

/// `podvm box ...`.
pub fn main(args: &[String]) -> i32 {
    let a = match parse(args) {
        Ok(Parsed::Help(usage)) => {
            print!("{usage}");
            return 0;
        }
        Ok(Parsed::Verb(v)) => return verbs::run(v),
        Ok(Parsed::Run(a)) => a,
        Err(code) => return code,
    };
    let (dir, from_dir) = match here_name() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("podvm box: {e}");
            return EXIT_RUNTIME_ERROR;
        }
    };
    // T-2274: the file is read and checked before the store opens, so a
    // refusal makes no file and no box.
    let loaded = match config_paths::load(std::path::Path::new(&dir)) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("podvm box: {e}");
            return EXIT_RUNTIME_ERROR;
        }
    };
    if let Some(l) = &loaded {
        for note in &l.repo.notes {
            eprintln!("podvm box: {}: {note}", l.file);
        }
    }
    let name = a
        .name
        .clone()
        .or_else(|| loaded.as_ref().and_then(|l| l.repo.name.clone()))
        .unwrap_or(from_dir);
    let want = spec_of(&a, loaded.as_ref());
    let store = match podvm_image::open_store() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("podvm box: {e}");
            return e.exit_code();
        }
    };
    // A kept box keeps its spec: the record names it. --image still
    // names the image of a box that the store makes again.
    let spec = match record::read(store.root(), &name) {
        Ok(Some(r)) => {
            let kept = record::Spec {
                image: a.image.clone().unwrap_or(r.spec.image),
                ..r.spec
            };
            if let Some(l) = &loaded
                && kept != want
            {
                eprintln!(
                    "podvm box: the box {name} keeps the spec of its make, and {} now asks \
                     for another; `podvm box rm {name}` lets the next podvm box make it from \
                     the file",
                    l.file
                );
            }
            kept
        }
        _ => want,
    };
    match keep::ready(&store, &name, &dir, &spec, keep::Want::Enter) {
        Ok(()) => keep::enter(&name, &dir, &a.cmd),
        Err(code) => code,
    }
}

/// The spec of a new box: each flag over the `.podvm.toml`, and the file
/// over the defaults (TODO/cli.md T-2274).
fn spec_of(a: &Args, loaded: Option<&config_paths::Loaded>) -> record::Spec {
    let image = a
        .image
        .clone()
        .or_else(|| loaded.and_then(|l| l.repo.image.clone()))
        .unwrap_or_else(|| DEFAULT_IMAGE.to_string());
    match loaded {
        None => record::Spec::of_image(&image),
        Some(l) => record::Spec {
            image,
            mounts: l.mounts.clone(),
            env: l.repo.env.clone(),
            memory: l.repo.memory,
            cpus: l.repo.cpus,
            base: l.base.clone(),
            config: Some(l.file.clone()),
        },
    }
}
