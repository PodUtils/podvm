//! `podvm disk create | ls | rm`: the persistent data disks of the machine
//! tier, TODO/machine.md T-2110 (PodUtils/podvm#712, requirement 1).
//!
//! A disk is a sparse file with an empty ext4 file system that
//! `pod_guest::ext4::write_empty` writes: no `mkfs` of the host, no root,
//! no mount on the host. A NAME is a disk of the store
//! (`disks/NAME.img`); a PATH (a word with a `/`) is a file of the caller.
//! `run --podvm-tier=machine --disk SRC:GUEST[:ro]` attaches it
//! ([`crate::machine::guest::data`]).
//!
//! ⛔ The zero-mutation rule: the parse returns before podvm opens the
//! store, so `--help` and a bad flag make no file.

#[cfg(test)]
mod tests;

use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::Path;

use podvm_image::error::{EXIT_FLAG_ERROR, EXIT_RUNTIME_ERROR};

use crate::machine::guest::data::{self, Src};

pub const USAGE: &str = "\
usage: podvm disk COMMAND

The persistent data disks of the machine tier, which run
--podvm-tier=machine --disk SRC:GUEST[:ro] attaches. A disk is a sparse
file with an ext4 file system: podvm writes it with no mkfs and no root,
and never mounts it on the host.

Commands:
  create  make a disk: podvm disk create NAME|PATH --size SIZE
  ls      list the disks of the store
  rm      remove a disk of the store

  -h, --help  print this usage and exit 0
";

pub const CREATE_USAGE: &str = "\
usage: podvm disk create NAME|PATH --size SIZE [--fs ext4]

Makes a data disk: a sparse file of SIZE bytes (in whole blocks of 4096
bytes) with an empty ext4 file system, mode 0600. NAME is a disk of the
store (disks/NAME.img under the root of the store,
[a-zA-Z0-9][a-zA-Z0-9_.-]*); PATH (a word with a /) is a new file. The
host must have SIZE bytes free, so that a write of the guest does not
fail with EIO. A file that is there already is refused. Prints NAME or
PATH.

  --size SIZE  the bytes of the disk, 67108864 (64m) to 17592186040320,
               with k, m, g or t
  --fs ext4    the file system; ext4 is the one value
  -h, --help   print this usage and exit 0

Exit: 0 made; 1 no NAME or PATH; 125 a bad flag or a failure, with one
line.
";

pub const LS_USAGE: &str = "\
usage: podvm disk ls [-q]

Lists the disks of the store: NAME, SIZE (the size of the disk), USED
(the space on the host) and IN USE (yes where a run holds the disk). A
disk of a PATH is not in the list.

  -q, --quiet  print the names only
  -h, --help   print this usage and exit 0
";

pub const RM_USAGE: &str = "\
usage: podvm disk rm NAME...

Removes each disk NAME of the store and prints NAME. A disk that a run
holds is refused with one line. podvm removes no PATH: a disk of a PATH
is a file of the caller.

  -h, --help  print this usage and exit 0

Exit: 0 each removed; 1 no NAME; 125 a disk that is not there, in use or
a PATH, with one line (the other names are removed).
";

/// A parsed command.
#[derive(Debug, PartialEq, Eq)]
pub enum Cmd {
    Help(&'static str),
    Create { src: Src, word: String, bytes: u64 },
    Ls { quiet: bool },
    Rm(Vec<String>),
}

/// Parse the words after `podvm disk`. `Err` is the exit code; the line
/// is on stderr.
pub fn parse(args: &[String]) -> Result<Cmd, i32> {
    let (word, rest) = match args.split_first() {
        None => return Ok(Cmd::Help(USAGE)),
        Some((w, r)) => (w.as_str(), r),
    };
    let (sub, usage) = match word {
        "-h" | "--help" => return Ok(Cmd::Help(USAGE)),
        "create" => ("disk create", CREATE_USAGE),
        "ls" | "list" => ("disk ls", LS_USAGE),
        "rm" | "remove" => ("disk rm", RM_USAGE),
        other => {
            eprintln!(
                "podvm disk: {other:?} is not a command of disk: the commands are create, ls \
                 and rm (TODO/machine.md T-2110)"
            );
            crate::parity::short_usage("disk", USAGE);
            return Err(EXIT_FLAG_ERROR);
        }
    };
    let (mut ops, mut size, mut quiet) = (Vec::new(), None, false);
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        if !a.starts_with('-') || a == "-" {
            ops.push(a.clone());
            continue;
        }
        crate::parity::admit(sub, a, usage)?;
        let (flag, inline) = match a.split_once('=') {
            Some((f, v)) => (f, Some(v.to_string())),
            None => (a.as_str(), None),
        };
        let mut value = || {
            inline
                .clone()
                .or_else(|| it.next().cloned())
                .ok_or_else(|| {
                    eprintln!("podvm {sub}: {flag} needs a value");
                    EXIT_FLAG_ERROR
                })
        };
        match flag {
            "-h" | "--help" => return Ok(Cmd::Help(usage)),
            "-q" | "--quiet" => quiet = true,
            "--size" => {
                size = Some(crate::number::flag(
                    sub,
                    &crate::number::DISK_SIZE,
                    &value()?,
                )?)
            }
            "--fs" => match value()?.as_str() {
                "ext4" => {}
                other => {
                    eprintln!(
                        "podvm {sub}: --fs takes ext4, not {other:?} (TODO/machine.md T-2110)"
                    );
                    return Err(EXIT_FLAG_ERROR);
                }
            },
            _ => return Err(crate::parity::no_arm(sub, a)),
        }
    }
    match word {
        "create" => {
            let [w] = ops.as_slice() else {
                if ops.is_empty() {
                    return Err(crate::parity::missing(sub, usage, "NAME or PATH"));
                }
                eprintln!("podvm {sub}: takes one NAME or PATH, not {}", ops.len());
                return Err(EXIT_FLAG_ERROR);
            };
            let src = data::src_of(w).map_err(|why| {
                eprintln!("podvm {sub}: {why}");
                EXIT_FLAG_ERROR
            })?;
            let Some(bytes) = size else {
                eprintln!("podvm {sub}: needs --size SIZE");
                crate::parity::short_usage(sub, usage);
                return Err(EXIT_FLAG_ERROR);
            };
            Ok(Cmd::Create {
                src,
                word: w.clone(),
                bytes: crate::machine::guest::disk::whole(bytes),
            })
        }
        "ls" | "list" if ops.is_empty() => Ok(Cmd::Ls { quiet }),
        "ls" | "list" => {
            eprintln!("podvm {sub}: takes no operand, not {:?}", ops[0]);
            Err(EXIT_FLAG_ERROR)
        }
        _ if ops.is_empty() => Err(crate::parity::missing(sub, usage, "a NAME")),
        _ => Ok(Cmd::Rm(ops)),
    }
}

/// `podvm disk ...`.
pub fn main(args: &[String]) -> i32 {
    let cmd = match parse(args) {
        Ok(Cmd::Help(u)) => {
            print!("{u}");
            return 0;
        }
        Ok(c) => c,
        Err(code) => return code,
    };
    let store = match podvm_image::open_store() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("podvm disk: {e}");
            return e.exit_code();
        }
    };
    let root = store.root();
    match cmd {
        Cmd::Create { src, word, bytes } => match create(root, &src, bytes) {
            Ok(()) => {
                println!("{word}");
                0
            }
            Err(e) => {
                eprintln!("podvm disk create: {e} (TODO/machine.md T-2110)");
                EXIT_RUNTIME_ERROR
            }
        },
        Cmd::Ls { quiet } => ls(root, quiet),
        Cmd::Rm(names) => {
            let mut code = 0;
            for n in &names {
                match rm(root, n) {
                    Ok(()) => println!("{n}"),
                    Err(e) => {
                        eprintln!("podvm disk rm: {e} (TODO/machine.md T-2110)");
                        code = EXIT_RUNTIME_ERROR;
                    }
                }
            }
            code
        }
        Cmd::Help(_) => 0,
    }
}

/// Make the disk `src` of `bytes` (whole blocks). The new file is locked
/// until its file system is complete, so no run attaches a part of it; a
/// failure removes it.
pub fn create(root: &Path, src: &Src, bytes: u64) -> Result<(), String> {
    pod_guest::ext4::Layout::of(bytes).map_err(|e| e.to_string())?;
    let file = data::file_of(root, src);
    let shown = file.display().to_string();
    if let Src::Name(_) = src {
        let dir = root.join(data::STORE_DIR);
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&dir)
            .map_err(|e| format!("the directory {}: {e}", dir.display()))?;
    }
    let dir = file.parent().unwrap_or(Path::new("/"));
    crate::assets::space_floor(dir, "the data disk", bytes)?;
    let f = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&file)
        .map_err(|e| match e.kind() {
            std::io::ErrorKind::AlreadyExists => {
                format!("{shown} is there already; podvm does not write over a file")
            }
            _ => format!("{shown}: {e}"),
        })?;
    let made = data::lock(&file, false)
        .and_then(|l| l.ok_or_else(|| format!("{shown}: another process holds its lock")))
        .and_then(|_lock| {
            pod_guest::ext4::Names::random(data::LABEL)
                .and_then(|names| pod_guest::ext4::write_empty(&f, bytes, &names))
                .map_err(|e| format!("{shown}: {e}"))?;
            f.sync_all().map_err(|e| format!("{shown}: {e}"))
        });
    if made.is_err() {
        let _ = std::fs::remove_file(&file);
    }
    made
}

/// One disk of the store for `ls`: its name, its size, its bytes on the
/// host, and whether a run holds it.
#[derive(Debug, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub size: u64,
    pub used: u64,
    pub in_use: bool,
}

/// The disks of the store, by name. A file that is not `NAME.img` of a
/// valid NAME is passed over.
pub fn entries(root: &Path) -> Result<Vec<Entry>, String> {
    let dir = root.join(data::STORE_DIR);
    let rd = match std::fs::read_dir(&dir) {
        Ok(rd) => rd,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(format!("{}: {e}", dir.display())),
    };
    let mut out = Vec::new();
    for e in rd.flatten() {
        let file = e.file_name().to_string_lossy().into_owned();
        let Some(name) = file.strip_suffix(".img") else {
            continue;
        };
        if !podvm_windows::machines::valid_name(name) {
            continue;
        }
        let Ok(md) = std::fs::symlink_metadata(e.path()) else {
            continue;
        };
        if !md.file_type().is_file() {
            continue;
        }
        // An exclusive try: a run holds a shared or an exclusive lock.
        let in_use = !matches!(data::lock(&e.path(), false), Ok(Some(_)));
        out.push(Entry {
            name: name.to_string(),
            size: md.len(),
            used: md.blocks() * 512,
            in_use,
        });
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(out)
}

fn ls(root: &Path, quiet: bool) -> i32 {
    use std::io::Write;
    let list = match entries(root) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("podvm disk ls: {e}");
            return EXIT_RUNTIME_ERROR;
        }
    };
    let text = listing(&list, quiet);
    match std::io::stdout().write_all(text.as_bytes()) {
        Ok(()) => 0,
        Err(e) => {
            eprintln!("podvm disk ls: stdout: {e}");
            EXIT_RUNTIME_ERROR
        }
    }
}

/// The text of `disk ls`: the names alone with `-q`, else docker's
/// aligned columns with the sizes of `images` and `system df`
/// (TODO/cli.md T-2319, QA-B45-07).
fn listing(list: &[Entry], quiet: bool) -> String {
    if quiet {
        return list.iter().map(|e| format!("{}\n", e.name)).collect();
    }
    let mut rows = vec![["NAME", "SIZE", "USED", "IN USE"]
        .map(String::from)
        .to_vec()];
    for e in list {
        rows.push(vec![
            e.name.clone(),
            podvm_image::space::mib(e.size),
            podvm_image::space::mib(e.used),
            if e.in_use { "yes" } else { "no" }.to_string(),
        ]);
    }
    crate::images::table(&rows)
}

/// Remove the disk `word` of the store, under its exclusive lock.
pub fn rm(root: &Path, word: &str) -> Result<(), String> {
    let name = match data::src_of(word)? {
        Src::Name(n) => n,
        Src::Path(p) => {
            return Err(format!(
                "{} is a PATH: podvm removes only the disks of the store, and a disk of a PATH \
                 is a file of the caller",
                p.display()
            ))
        }
    };
    let file = data::file_of(root, &Src::Name(name.clone()));
    if std::fs::symlink_metadata(&file).is_err() {
        return Err(format!("the store has no disk {name}"));
    }
    let lock = data::lock(&file, false).map_err(|e| format!("the disk {name}: {e}"))?;
    let Some(_lock) = lock else {
        return Err(format!(
            "the disk {name} is in use: a run holds it; remove it after the run"
        ));
    };
    std::fs::remove_file(&file).map_err(|e| format!("the disk {name}: {e}"))
}
