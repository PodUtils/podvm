//! TODO/cli.md T-2310: the verbs of a box, `podvm box VERB`: `ls`,
//! `exec`, `stop`, `start` and `rm`. Each one reads the record of the box
//! (T-2306, `record.rs`) and is a call of the verbs of podvm, as in
//! T-2305: `stop`, `start`, `exec` and `rm -f` from `/proc/self/exe`.
//!
//! ⛔ The zero-mutation rule: the parse of each verb returns before podvm
//! opens the store, so `--help` and a bad flag make no file.

use podvm_image::error::{EXIT_CLI_ERROR, EXIT_FLAG_ERROR, EXIT_RUNTIME_ERROR};

use super::keep::{self, Want};
use super::record::{self, Stopped};
use super::verbs_more::{self as more, CP_USAGE, LOGS_USAGE, RESTART_USAGE};

/// A verb of a box and its words.
#[derive(Debug, PartialEq, Eq)]
pub enum Verb {
    Ls {
        quiet: bool,
    },
    Exec {
        name: Option<String>,
        cmd: Vec<String>,
    },
    Stop(Option<String>),
    Start(Option<String>),
    Rm(Option<String>),
    Logs {
        name: Option<String>,
        follow: bool,
        tail: Option<String>,
    },
    Restart(Option<String>),
    /// `local` is the host side (a path or `-`), `path` the path in the
    /// box; `to_box` is true where the host side is the source.
    Cp {
        name: Option<String>,
        recursive: bool,
        local: String,
        path: String,
        to_box: bool,
    },
}

pub(crate) const LS_USAGE: &str = "\
usage: podvm box ls [-q]

Lists the boxes from their records in the store (not each container):
NAME, STATE, RUNG, IMAGE and DIRECTORY. STATE is running, stopped,
stopped (user) where podvm box stop stopped the box, or missing where
the store has the record and no container or machine of the box.

  -q, --quiet  print the names only
  -h, --help   print this usage and exit 0
";

pub(crate) const EXEC_USAGE: &str = "\
usage: podvm box exec [NAME | --name NAME] -- COMMAND [ARG...]

Runs COMMAND in the box NAME, in the directory of the box, with podvm
exec (-i, and -t where stdin and stdout are terminals). The exit code is
the exit code of COMMAND. NAME is the box of the current directory where
none is given. A box that stopped by itself starts first. A box that
podvm box stop stopped is refused with exit 125 and the line
`start it with: podvm box start NAME`.

  --name NAME  the box NAME
  -h, --help   print this usage and exit 0
";

pub(crate) const STOP_USAGE: &str = "\
usage: podvm box stop [NAME | --name NAME]

Stops the box NAME with podvm stop, and writes in its record that its
user stopped it: podvm box exec and podvm box -- COMMAND then refuse it
until podvm box start. NAME is the box of the current directory where
none is given. Prints NAME.

  --name NAME  the box NAME
  -h, --help   print this usage and exit 0
";

pub(crate) const START_USAGE: &str = "\
usage: podvm box start [NAME | --name NAME]

Starts the box NAME with podvm start, whoever stopped it, and clears the
reason of the stop in its record. Where the store has the record and no
container or machine, it makes the box again from the record: the
directory and the image. A box on the machine tier gets a new guest in
the same way (podvm rm -f, then podvm run -d), as the root of a guest is
the image: only the directory stays. NAME is the box of the current
directory where none is given. Prints NAME.

  --name NAME  the box NAME
  -h, --help   print this usage and exit 0
";

pub(crate) const RM_USAGE: &str = "\
usage: podvm box rm [NAME | --name NAME]

Removes the box NAME: podvm rm -f of its container or machine, also
where it runs, then its record. The directory of the box stays. NAME is
the box of the current directory where none is given. Prints NAME.

  --name NAME  the box NAME
  -h, --help   print this usage and exit 0
";

/// The verbs: the word, the usage.
pub const VERBS: [(&str, &str); 8] = [
    ("ls", LS_USAGE),
    ("exec", EXEC_USAGE),
    ("stop", STOP_USAGE),
    ("start", START_USAGE),
    ("rm", RM_USAGE),
    ("logs", LOGS_USAGE),
    ("restart", RESTART_USAGE),
    ("cp", CP_USAGE),
];

/// The usage of the verb `word`, or `None` where box has no such verb.
pub fn usage_of(word: &str) -> Option<&'static str> {
    VERBS.iter().find(|(w, _)| *w == word).map(|(_, u)| *u)
}

/// Parse the words after `podvm box WORD`. `Ok(None)` is the help of the
/// verb. `Err` is the exit code; the line is on stderr.
pub fn parse(word: &str, args: &[String]) -> Result<Option<Verb>, i32> {
    let usage = usage_of(word).unwrap_or_default();
    let verb = format!("box {word}");
    let (mut name, mut cmd, mut quiet, mut dashes) = (None, Vec::new(), false, false);
    let (mut follow, mut tail, mut recursive) = (false, None, false);
    let mut ops: Vec<String> = Vec::new();
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        if arg == "--" {
            if word != "exec" {
                eprintln!("podvm {verb}: takes no COMMAND; podvm box exec runs one");
                crate::parity::short_usage(&verb, usage);
                return Err(EXIT_CLI_ERROR);
            }
            cmd = it.by_ref().cloned().collect();
            dashes = true;
            break;
        }
        if !arg.starts_with('-') || arg == "-" {
            if word == "cp" {
                if ops.len() == 2 {
                    eprintln!(
                        "podvm {verb}: {arg:?} is one word too many; the verb takes SRC and DST"
                    );
                    crate::parity::short_usage(&verb, usage);
                    return Err(EXIT_CLI_ERROR);
                }
                ops.push(arg.clone());
                continue;
            }
            if word == "ls" || name.is_some() {
                eprintln!(
                    "podvm {verb}: {arg:?} is one word too many; the verb takes {}",
                    if word == "ls" {
                        "no NAME"
                    } else if word == "exec" {
                        "one NAME, and the COMMAND after --"
                    } else {
                        "one NAME"
                    }
                );
                crate::parity::short_usage(&verb, usage);
                return Err(EXIT_CLI_ERROR);
            }
            name = Some(crate::run::name_arg(&verb, arg)?);
            continue;
        }
        crate::parity::admit(&verb, arg, usage)?;
        let (flag, inline) = match arg.split_once('=') {
            Some((f, v)) => (f, Some(v.to_string())),
            None => (arg.as_str(), None),
        };
        match flag {
            "-h" | "--help" => return Ok(None),
            "-q" | "--quiet" => quiet = true,
            "-f" | "--follow" => follow = true,
            "-r" | "--recursive" => recursive = true,
            "--tail" => {
                let Some(v) = inline.or_else(|| it.next().cloned()) else {
                    eprintln!("podvm {verb}: --tail needs a value");
                    crate::parity::short_usage(&verb, usage);
                    return Err(EXIT_FLAG_ERROR);
                };
                if !more::tail_ok(&v) {
                    eprintln!("podvm {verb}: --tail takes a number or `all`, not {v:?}");
                    return Err(EXIT_FLAG_ERROR);
                }
                tail = Some(v);
            }
            "--name" => {
                let Some(v) = inline.or_else(|| it.next().cloned()) else {
                    eprintln!("podvm {verb}: --name needs a value");
                    crate::parity::short_usage(&verb, usage);
                    return Err(EXIT_FLAG_ERROR);
                };
                if name.is_some() {
                    eprintln!("podvm {verb}: two names of the box; give NAME or --name NAME");
                    return Err(EXIT_CLI_ERROR);
                }
                name = Some(crate::run::name_arg(&verb, &v)?);
            }
            other => return Err(crate::parity::no_arm(&verb, other)),
        }
    }
    Ok(Some(match word {
        "ls" => Verb::Ls { quiet },
        "exec" if !dashes || cmd.is_empty() => {
            return Err(crate::parity::missing(&verb, usage, "a COMMAND after --"));
        }
        "exec" => Verb::Exec { name, cmd },
        "stop" => Verb::Stop(name),
        "start" => Verb::Start(name),
        "logs" => Verb::Logs { name, follow, tail },
        "restart" => Verb::Restart(name),
        "cp" => return cp_verb(&verb, name, recursive, &ops).map(Some),
        _ => Verb::Rm(name),
    }))
}

/// The `cp` verb from its two operands: one is the box side.
fn cp_verb(verb: &str, name: Option<String>, recursive: bool, ops: &[String]) -> Result<Verb, i32> {
    let usage = CP_USAGE;
    if ops.len() != 2 {
        return Err(crate::parity::missing(verb, usage, "SRC and DST"));
    }
    let (a, b) = (more::box_side(&ops[0]), more::box_side(&ops[1]));
    let (side, local, to_box) = match (a, b) {
        (Some(_), Some(_)) => {
            eprintln!("podvm {verb}: both words are on a box; one is a path on the host");
            return Err(EXIT_CLI_ERROR);
        }
        (None, None) => {
            eprintln!("podvm {verb}: one word must be NAME:PATH or :PATH (the box)");
            crate::parity::short_usage(verb, usage);
            return Err(EXIT_CLI_ERROR);
        }
        (Some(s), None) => (s, ops[1].clone(), false),
        (None, Some(s)) => (s, ops[0].clone(), true),
    };
    let (named, path) = side;
    let name = match (named, name) {
        ("", n) => n,
        (n, None) => Some(crate::run::name_arg(verb, n)?),
        (_, Some(_)) => {
            eprintln!("podvm {verb}: two names of the box; give NAME:PATH or --name NAME");
            return Err(EXIT_CLI_ERROR);
        }
    };
    if path.is_empty() {
        eprintln!("podvm {verb}: the path in the box is empty");
        return Err(EXIT_CLI_ERROR);
    }
    Ok(Verb::Cp {
        name,
        recursive,
        local,
        path: path.to_string(),
        to_box,
    })
}

/// The line of a box that the store has no record of.
pub(super) fn no_box(verb: &str, name: &str) -> i32 {
    eprintln!(
        "podvm box {verb}: no box {name}; podvm box ls lists the boxes, and podvm box -- \
         COMMAND in a directory makes its box"
    );
    EXIT_CLI_ERROR
}

/// Run `v`.
pub fn run(v: Verb) -> i32 {
    let (word, name) = match &v {
        Verb::Ls { .. } => ("ls", None),
        Verb::Exec { name, .. } => ("exec", name.clone()),
        Verb::Stop(n) => ("stop", n.clone()),
        Verb::Start(n) => ("start", n.clone()),
        Verb::Rm(n) => ("rm", n.clone()),
        Verb::Logs { name, .. } => ("logs", name.clone()),
        Verb::Restart(n) => ("restart", n.clone()),
        Verb::Cp { name, .. } => ("cp", name.clone()),
    };
    let name = match name {
        Some(n) => n,
        None if word == "ls" => String::new(),
        None => match super::here_name() {
            Ok((_, n)) => n,
            Err(e) => {
                eprintln!("podvm box {word}: {e}");
                return EXIT_RUNTIME_ERROR;
            }
        },
    };
    let store = match podvm_image::open_store() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("podvm box {word}: {e}");
            return e.exit_code();
        }
    };
    let out = match v {
        Verb::Ls { quiet } => return ls(&store, quiet),
        Verb::Exec { cmd, .. } => exec(&store, &name, &cmd),
        Verb::Stop(_) => stop(&store, &name),
        Verb::Start(_) => start(&store, &name),
        Verb::Rm(_) => rm(&store, &name),
        Verb::Logs { follow, tail, .. } => more::logs(&store, &name, follow, &tail),
        Verb::Restart(_) => more::restart(&store, &name),
        Verb::Cp {
            recursive,
            local,
            path,
            to_box,
            ..
        } => more::cp(&store, &name, recursive, &local, &path, to_box),
    };
    match out {
        Ok(()) => 0,
        Err(Fail::Code(c)) => c,
        Err(Fail::Line(e)) => {
            eprintln!("podvm box {word}: {e}");
            EXIT_RUNTIME_ERROR
        }
    }
}

/// The failure of a verb: an exit code whose line is on stderr, or a
/// line to print with exit 125.
pub(super) enum Fail {
    Code(i32),
    Line(String),
}

impl From<String> for Fail {
    fn from(e: String) -> Fail {
        Fail::Line(e)
    }
}

/// `podvm box exec NAME -- CMD`.
fn exec(store: &podvm_image::Store, name: &str, cmd: &[String]) -> Result<(), Fail> {
    let Some(r) = record::read(store.root(), name)? else {
        return Err(Fail::Code(no_box("exec", name)));
    };
    keep::ready(store, name, &r.dir, &r.spec, Want::Enter).map_err(Fail::Code)?;
    Err(Fail::Code(keep::enter(name, &r.dir, cmd)))
}

/// `podvm box start NAME`.
fn start(store: &podvm_image::Store, name: &str) -> Result<(), Fail> {
    let Some(r) = record::read(store.root(), name)? else {
        return Err(Fail::Code(no_box("start", name)));
    };
    keep::ready(store, name, &r.dir, &r.spec, Want::Start).map_err(Fail::Code)?;
    println!("{name}");
    Ok(())
}

/// `podvm box stop NAME`: the stop, then the reason in the record, under
/// the lock of the box, so that no exec starts it between the two.
fn stop(store: &podvm_image::Store, name: &str) -> Result<(), Fail> {
    let root = store.root();
    let _lock = record::lock(root, name)?;
    let Some(mut r) = record::read(root, name)? else {
        return Err(Fail::Code(no_box("stop", name)));
    };
    if keep::find(store, name, &r.dir)?.is_some_and(|k| k.running) {
        let code = keep::step(&["stop".to_string(), name.to_string()], false)?;
        if code != 0 {
            return Err(format!("podvm stop {name} ended with {code}").into());
        }
    }
    r.stopped = Some(Stopped::User);
    record::write(root, &r)?;
    println!("{name}");
    Ok(())
}

/// `podvm box rm NAME`: the container or the machine, then the record.
fn rm(store: &podvm_image::Store, name: &str) -> Result<(), Fail> {
    let root = store.root();
    let _lock = record::lock(root, name)?;
    let Some(r) = record::read(root, name)? else {
        return Err(Fail::Code(no_box("rm", name)));
    };
    if keep::find(store, name, &r.dir)?.is_some() {
        let code = keep::step(
            &["rm".to_string(), "-f".to_string(), name.to_string()],
            false,
        )?;
        if code != 0 {
            return Err(format!(
                "podvm rm -f {name} ended with {code}; the record of the box stays"
            )
            .into());
        }
    }
    record::remove(root, name)?;
    println!("{name}");
    Ok(())
}

/// The word of the state of the box of `r`.
fn state(store: &podvm_image::Store, r: &record::Record) -> String {
    match keep::find(store, &r.name, &r.dir) {
        Ok(Some(k)) if k.running => "running".into(),
        Ok(Some(_)) => match r.stopped {
            Some(s) => format!("stopped ({})", s.word()),
            None => "stopped".into(),
        },
        Ok(None) => "missing".into(),
        Err(_) => "-".into(),
    }
}

/// `podvm box ls`: the records, not the table of containers.
fn ls(store: &podvm_image::Store, quiet: bool) -> i32 {
    use std::io::Write;
    let (records, bad) = record::list(store.root());
    let mut text = String::new();
    if quiet {
        for r in &records {
            text.push_str(&format!("{}\n", r.name));
        }
    } else {
        let rows: Vec<[String; 5]> = records
            .iter()
            .map(|r| {
                let s = state(store, r);
                [
                    r.name.clone(),
                    s,
                    r.rung.clone(),
                    r.spec.image.clone(),
                    r.dir.clone(),
                ]
            })
            .collect();
        text = table(&rows);
    }
    let code = match std::io::stdout().lock().write_all(text.as_bytes()) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("podvm box ls: stdout: {e}");
            EXIT_RUNTIME_ERROR
        }
    };
    for b in &bad {
        eprintln!("podvm box ls: {b}");
    }
    if bad.is_empty() {
        code
    } else {
        EXIT_RUNTIME_ERROR
    }
}

/// The table of `ls`: a header and the rows, each column as wide as its
/// widest cell, three spaces between two columns.
pub fn table(rows: &[[String; 5]]) -> String {
    let head = ["NAME", "STATE", "RUNG", "IMAGE", "DIRECTORY"].map(String::from);
    let all: Vec<&[String; 5]> = std::iter::once(&head).chain(rows).collect();
    let width: Vec<usize> = (0..5)
        .map(|i| all.iter().map(|r| r[i].chars().count()).max().unwrap_or(0))
        .collect();
    let mut out = String::new();
    for r in all {
        let mut line = String::new();
        for (i, cell) in r.iter().enumerate() {
            if i + 1 == r.len() {
                line.push_str(cell);
            } else {
                let pad = width[i] - cell.chars().count();
                line.push_str(&format!("{cell}{}   ", " ".repeat(pad)));
            }
        }
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out
}
