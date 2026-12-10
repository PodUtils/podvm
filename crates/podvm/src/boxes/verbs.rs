//! TODO/cli.md T-2310: the verbs of a box, `podvm box VERB`: `ls`,
//! `exec`, `stop`, `start` (`rm`, `volumes` and `rebuild` are in
//! `verbs_data.rs`; `attach` is a shell with `exec`;
//! `up` and `new` are a make of `podvm box`, `boxes.rs`). Each one reads the record of the box
//! (T-2306, `record.rs`) and is a call of the verbs of podvm, as in
//! T-2305: `stop`, `start`, `exec` and `rm -f` from `/proc/self/exe`.
//!
//! ⛔ The zero-mutation rule: the parse of each verb returns before podvm
//! opens the store, so `--help` and a bad flag make no file.

use podvm_image::error::{EXIT_CLI_ERROR, EXIT_FLAG_ERROR, EXIT_RUNTIME_ERROR};

use super::keep::{self, Want};
use super::record::{self, Stopped};
use super::verbs_data as data;
use super::verbs_more::{self as more, CP_USAGE};
pub use super::verbs_usage::usage_of;

/// A verb of a box and its words.
#[derive(Debug, PartialEq, Eq)]
pub enum Verb {
    /// `up` and `new`: a make of `podvm box` and its flags.
    Make(super::Mode, super::Args),
    Attach(Option<String>),
    Stat(Option<String>),
    Ls {
        quiet: bool,
    },
    Exec {
        name: Option<String>,
        cmd: Vec<String>,
    },
    Stop(Option<String>),
    Start(Option<String>),
    Rm {
        name: Option<String>,
        keep_data: bool,
    },
    /// `volumes`: the data of each box, or of NAME.
    Volumes(Option<String>),
    Rebuild {
        name: Option<String>,
        image: Option<String>,
    },
    Logs {
        name: Option<String>,
        follow: bool,
        tail: Option<String>,
    },
    Restart(Option<String>),
    /// `provision` (TODO/cli.md T-2274): the `[setup]` of the record again.
    Provision(Option<String>),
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

/// Parse the words after `podvm box WORD`. `Ok(None)` is the help of the
/// verb. `Err` is the exit code; the line is on stderr.
pub fn parse(word: &str, args: &[String]) -> Result<Option<Verb>, i32> {
    let usage = usage_of(word).unwrap_or_default();
    let verb = format!("box {word}");
    if word == "up" || word == "new" {
        let a = super::args_of(&verb, usage, args)?;
        let mode = if word == "up" {
            super::Mode::Up
        } else {
            super::Mode::New
        };
        return Ok(a.map(|a| Verb::Make(mode, a)));
    }
    let (mut name, mut cmd, mut quiet, mut dashes) = (None, Vec::new(), false, false);
    let (mut follow, mut tail, mut recursive) = (false, None, false);
    let (mut keep_data, mut image) = (false, None);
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
            "--keep-data" => {
                if inline.is_some() {
                    eprintln!("podvm {verb}: --keep-data takes no value");
                    return Err(EXIT_FLAG_ERROR);
                }
                keep_data = true;
            }
            "--tail" | "--image" => {
                let Some(v) = inline.or_else(|| it.next().cloned()) else {
                    eprintln!("podvm {verb}: {flag} needs a value");
                    crate::parity::short_usage(&verb, usage);
                    return Err(EXIT_FLAG_ERROR);
                };
                if flag == "--image" {
                    if v.is_empty() || v.starts_with('-') {
                        eprintln!("podvm {verb}: --image needs a reference, not {v:?}");
                        return Err(EXIT_FLAG_ERROR);
                    }
                    image = Some(v);
                    continue;
                }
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
        "provision" => Verb::Provision(name),
        "attach" => Verb::Attach(name),
        "stat" => Verb::Stat(name),
        "cp" => return cp_verb(&verb, name, recursive, &ops).map(Some),
        "volumes" => Verb::Volumes(name),
        "rebuild" => Verb::Rebuild { name, image },
        _ => Verb::Rm { name, keep_data },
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
        Verb::Make(mode, a) => return super::take(a.clone(), *mode),
        Verb::Attach(n) => {
            if let Err(code) = super::verbs_up::terminal() {
                return code;
            }
            ("attach", n.clone())
        }
        Verb::Stat(n) => ("stat", n.clone()),
        Verb::Ls { .. } => ("ls", None),
        Verb::Exec { name, .. } => ("exec", name.clone()),
        Verb::Stop(n) => ("stop", n.clone()),
        Verb::Start(n) => ("start", n.clone()),
        Verb::Rm { name, .. } => ("rm", name.clone()),
        Verb::Volumes(n) => ("volumes", n.clone()),
        Verb::Rebuild { name, .. } => ("rebuild", name.clone()),
        Verb::Logs { name, .. } => ("logs", name.clone()),
        Verb::Restart(n) => ("restart", n.clone()),
        Verb::Provision(n) => ("provision", n.clone()),
        Verb::Cp { name, .. } => ("cp", name.clone()),
    };
    let name = match name {
        Some(n) => n,
        None if word == "ls" || word == "volumes" => String::new(),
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
        Verb::Attach(_) => exec(&store, &name, &[]),
        Verb::Stat(_) => super::verbs_up::stat(&store, &name),
        Verb::Make(..) => Ok(()),
        Verb::Stop(_) => stop(&store, &name),
        Verb::Start(_) => start(&store, &name),
        Verb::Rm { keep_data, .. } => data::rm(&store, &name, keep_data),
        Verb::Volumes(n) => data::volumes(&store, n.as_deref()),
        Verb::Rebuild { image, .. } => data::rebuild(&store, &name, image.as_deref()),
        Verb::Logs { follow, tail, .. } => more::logs(&store, &name, follow, &tail),
        Verb::Restart(_) => more::restart(&store, &name),
        Verb::Provision(_) => super::setup::provision(&store, &name),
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
