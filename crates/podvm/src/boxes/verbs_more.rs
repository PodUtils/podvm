//! TODO/cli.md T-2310: the verbs `logs`, `restart` and `cp` of a box, and
//! their usage. Each one reads the record of the box and is a call of the
//! verbs of podvm (`logs`, `stop` and `start`, `cp`) from `/proc/self/exe`.

use super::keep::{self, Want};
use super::record;
use super::verbs::{no_box, Fail};

pub(crate) const LOGS_USAGE: &str = "\
usage: podvm box logs [NAME | --name NAME] [-f] [--tail N]

Prints the log of the box NAME with podvm logs: what its container or
machine wrote. NAME is the box of the current directory where none is
given. The box needs no start: a stopped box has its log. The exit code
is the exit code of podvm logs.

  --name NAME  the box NAME
  -f, --follow follow the log until the box stops
  --tail N     the last N lines only (N is a number, or `all`)
  -h, --help   print this usage and exit 0
";

pub(crate) const RESTART_USAGE: &str = "\
usage: podvm box restart [NAME | --name NAME]

Stops the box NAME where it runs, then starts it, as podvm box stop and
podvm box start do: the reason of the stop in its record is cleared, so
a box that its user stopped runs again. NAME is the box of the current
directory where none is given. Prints NAME.

  --name NAME  the box NAME
  -h, --help   print this usage and exit 0
";

pub(crate) const CP_USAGE: &str = "\
usage: podvm box cp [--name NAME] [-r] SRC DST

Copies a file, or a tree with -r, between this host and a box, with podvm
cp. One of SRC and DST is NAME:PATH, or :PATH for the box of the current
directory (or the box of --name); the other is a path on the host, or `-`
for a tar stream. A path with a slash before its first colon is a path on
the host. A box that stopped by itself starts first. A box that podvm box
stop stopped is refused with exit 125 and the line `start it with:
podvm box start NAME`. A box of the machine tier is refused with exit
125: its guest shares the directory of the box with this host, at the
same path, so copy a file into that directory.

  --name NAME    the box of :PATH
  -r, --recursive  copy a directory tree
  -h, --help     print this usage and exit 0
";

/// The box side of a `cp` operand: `NAME:PATH` or `:PATH` gives
/// `(NAME, PATH)`. A word with a slash before its first colon, or with no
/// colon, or a lone `-`, is on the host.
pub(crate) fn box_side(arg: &str) -> Option<(&str, &str)> {
    let (name, path) = arg.split_once(':')?;
    if name.contains('/') {
        return None;
    }
    Some((name, path))
}

/// A tail that `podvm logs` takes: a number or `all`.
pub(crate) fn tail_ok(v: &str) -> bool {
    v == "all" || (!v.is_empty() && v.len() <= 19 && v.bytes().all(|b| b.is_ascii_digit()))
}

/// `podvm box logs NAME`: the log, with the terminal as it is.
pub(super) fn logs(
    store: &podvm_image::Store,
    name: &str,
    follow: bool,
    tail: &Option<String>,
) -> Result<(), Fail> {
    if record::read(store.root(), name)?.is_none() {
        return Err(Fail::Code(no_box("logs", name)));
    }
    let mut argv = vec!["logs".to_string()];
    if follow {
        argv.push("-f".into());
    }
    if let Some(t) = tail {
        argv.push("--tail".into());
        argv.push(t.clone());
    }
    argv.push(name.to_string());
    Err(Fail::Code(keep::handoff(&argv)))
}

/// `podvm box restart NAME`: the stop where it runs, then the start.
pub(super) fn restart(store: &podvm_image::Store, name: &str) -> Result<(), Fail> {
    let root = store.root();
    let Some(r) = record::read(root, name)? else {
        return Err(Fail::Code(no_box("restart", name)));
    };
    {
        let _lock = record::lock(root, name)?;
        if keep::find(store, name, &r.dir)?.is_some_and(|k| k.running) {
            let code = keep::step(&["stop".to_string(), name.to_string()], false)?;
            if code != 0 {
                return Err(format!("podvm stop {name} ended with {code}").into());
            }
        }
    }
    keep::ready(store, name, &r.dir, &r.spec, Want::Start).map_err(Fail::Code)?;
    println!("{name}");
    Ok(())
}

/// `podvm box cp`: the box ready (a box that its user stopped is
/// refused), then `podvm cp`.
pub(super) fn cp(
    store: &podvm_image::Store,
    name: &str,
    recursive: bool,
    local: &str,
    path: &str,
    to_box: bool,
) -> Result<(), Fail> {
    let Some(r) = record::read(store.root(), name)? else {
        return Err(Fail::Code(no_box("cp", name)));
    };
    keep::ready(store, name, &r.dir, &r.spec, Want::Enter).map_err(Fail::Code)?;
    // TODO/cli.md T-2319 (QA-B45-03): `podvm cp` has no route into a guest
    // of the machine tier; the guest shares the directory of the box.
    if keep::find(store, name, &r.dir)?.is_some_and(|k| k.rung == "machine") {
        return Err(format!(
            "the box {name} runs on the machine tier, where podvm cp has no route into \
             the guest; the guest shares {} with this host at the same path: copy the \
             file into it",
            r.dir
        )
        .into());
    }
    let mut argv = vec!["cp".to_string()];
    if recursive {
        argv.push("-r".into());
    }
    let remote = format!("{name}:{path}");
    if to_box {
        argv.extend([local.to_string(), remote]);
    } else {
        argv.extend([remote, local.to_string()]);
    }
    Err(Fail::Code(keep::handoff(&argv)))
}
