//! TODO/cli.md T-2306: the record of a box.
//!
//! One file for each box, `boxes/NAME.json` under the root of the store:
//! JSON with `"schema": 1`, mode 0600. One atomic replace writes it
//! (`pod_core::files::replace`), under the lock of the box
//! (`locks/box-NAME.lock`, `pod_core::lock::FileLock`), so a reader finds
//! the old record or the new one whole. A record of another schema, a
//! record that is not this user's or that others can read, and a field of
//! the wrong kind are refused by name: podvm reads no field of a record it
//! does not know.
//!
//! The record is the spec of the box (its directory, its image, the bind
//! of the directory, the rung of its last entry) and `stopped_reason`:
//! `user` where `podvm box stop` stopped it, `idle` and `ttl` where a
//! timer stopped it (no timer writes them yet: T-2310), `null` else.

use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use pod_core::lock::{FileLock, Mode};
use serde_json::{json, Value};

/// The schema that this podvm writes and reads.
pub const SCHEMA: u64 = 1;
/// The largest record that podvm reads, in bytes.
pub const MOST: u64 = 64 * 1024;
/// The most files of `boxes/` that `ls` reads.
pub const MAX_RECORDS: usize = 4096;
/// The directory of the records under the root of the store.
const DIR: &str = "boxes";
/// How long a verb waits for the lock of a box that another podvm holds
/// (the make of a box can pull its image).
pub const LOCK_WAIT: Duration = Duration::from_secs(600);

/// Why a box stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stopped {
    /// `podvm box stop`: `exec` refuses the box until `podvm box start`.
    User,
    /// An idle timer: `exec` starts the box again.
    Idle,
    /// The end of the life of the box: `exec` starts the box again.
    Ttl,
}

impl Stopped {
    pub fn word(self) -> &'static str {
        match self {
            Stopped::User => "user",
            Stopped::Idle => "idle",
            Stopped::Ttl => "ttl",
        }
    }

    fn of(word: &str) -> Option<Stopped> {
        [Stopped::User, Stopped::Idle, Stopped::Ttl]
            .into_iter()
            .find(|s| s.word() == word)
    }
}

/// The record of one box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub name: String,
    /// The canonical directory, bound at the same path.
    pub dir: String,
    pub image: String,
    /// The rung of the container record after the last entry; `machine`
    /// for a guest of the machine tier.
    pub rung: String,
    /// The time of the make, in seconds since the epoch.
    pub created: u64,
    pub stopped: Option<Stopped>,
}

impl Record {
    /// The text of the record, with a newline at the end.
    pub fn text(&self) -> String {
        let v = json!({
            "schema": SCHEMA,
            "name": self.name,
            "dir": self.dir,
            "image": self.image,
            "rung": self.rung,
            "mounts": [format!("{}:{}", self.dir, self.dir)],
            "created": self.created,
            "stopped_reason": self.stopped.map(Stopped::word),
        });
        format!("{v:#}\n")
    }

    /// Read the text of the record of `name` (the file at `shown`).
    pub fn parse(text: &str, name: &str, shown: &str) -> Result<Record, String> {
        let v: Value =
            serde_json::from_str(text).map_err(|e| format!("{shown}: no JSON record: {e}"))?;
        match v.get("schema").and_then(Value::as_u64) {
            Some(SCHEMA) => {}
            Some(n) => {
                return Err(format!(
                    "{shown}: the record has schema {n}, and this podvm reads only schema \
                     {SCHEMA}; another podvm wrote it"
                ));
            }
            None => return Err(format!("{shown}: the record has no number \"schema\"")),
        }
        let word = |key: &str| -> Result<String, String> {
            v.get(key)
                .and_then(Value::as_str)
                .map(str::to_string)
                .ok_or_else(|| format!("{shown}: the record has no text \"{key}\""))
        };
        let r = Record {
            name: word("name")?,
            dir: word("dir")?,
            image: word("image")?,
            rung: word("rung")?,
            created: v
                .get("created")
                .and_then(Value::as_u64)
                .ok_or_else(|| format!("{shown}: the record has no number \"created\""))?,
            stopped: match v.get("stopped_reason") {
                None | Some(Value::Null) => None,
                Some(Value::String(w)) => Some(Stopped::of(w).ok_or_else(|| {
                    format!(
                        "{shown}: \"stopped_reason\" is {w:?}, and podvm knows user, idle, \
                         ttl and null"
                    )
                })?),
                Some(_) => return Err(format!("{shown}: \"stopped_reason\" is not text")),
            },
        };
        if r.name != name {
            return Err(format!(
                "{shown}: the record names the box {:?}, not {name:?}",
                r.name
            ));
        }
        if !Path::new(&r.dir).is_absolute() {
            return Err(format!("{shown}: \"dir\" {:?} is not absolute", r.dir));
        }
        let bind = format!("{}:{}", r.dir, r.dir);
        if v.get("mounts") != Some(&json!([bind])) {
            return Err(format!(
                "{shown}: \"mounts\" is not the one bind {bind:?} of a box of schema {SCHEMA}"
            ));
        }
        Ok(r)
    }
}

/// The path of the record of `name` under the root of the store.
pub fn path(root: &Path, name: &str) -> PathBuf {
    root.join(DIR).join(format!("{name}.json"))
}

/// The lock of the box `name`: one try, then a wait of at most
/// [`LOCK_WAIT`] with one line on stderr. Hold it across each read,
/// change and write of the box and its record.
pub fn lock(root: &Path, name: &str) -> Result<FileLock, String> {
    let p = root.join("locks").join(format!("box-{name}.lock"));
    if let Some(l) = FileLock::try_lock(&p, Mode::Exclusive).map_err(|e| e.to_string())? {
        return Ok(l);
    }
    eprintln!(
        "podvm box: another podvm makes or changes the box {name}; waiting for it (at most \
         {} s)",
        LOCK_WAIT.as_secs()
    );
    FileLock::lock_within(&p, Mode::Exclusive, LOCK_WAIT).map_err(|e| e.to_string())
}

/// The record of `name`, or `None` where the store has none.
pub fn read(root: &Path, name: &str) -> Result<Option<Record>, String> {
    let p = path(root, name);
    let shown = p.display().to_string();
    match std::fs::symlink_metadata(&p) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("{shown}: {e}")),
        Ok(_) => {}
    }
    let text = pod_core::files::read_private_up_to(&p, MOST)?;
    Record::parse(&text, name, &shown).map(Some)
}

/// Write `r` in place of the record of its box.
pub fn write(root: &Path, r: &Record) -> Result<(), String> {
    let d = root.join(DIR);
    if let Err(e) = std::fs::DirBuilder::new().mode(0o700).create(&d)
        && e.kind() != std::io::ErrorKind::AlreadyExists
    {
        return Err(format!("{}: {e}", d.display()));
    }
    let p = path(root, &r.name);
    pod_core::files::replace(&p, r.text().as_bytes(), pod_core::files::Mode::Exact(0o600))
        .map(drop)
        .map_err(|e| format!("{}: {e}", p.display()))
}

/// Remove the record of `name`; no record is no error.
pub fn remove(root: &Path, name: &str) -> Result<(), String> {
    let p = path(root, name);
    match std::fs::remove_file(&p) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("{}: {e}", p.display())),
        _ => Ok(()),
    }
}

/// Each record of the store, by name, and the line of each file of
/// `boxes/` that is no record that podvm reads.
pub fn list(root: &Path) -> (Vec<Record>, Vec<String>) {
    let d = root.join(DIR);
    let (mut out, mut bad) = (Vec::new(), Vec::new());
    let it = match std::fs::read_dir(&d) {
        Ok(it) => it,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return (out, bad),
        Err(e) => return (out, vec![format!("{}: {e}", d.display())]),
    };
    for (n, e) in it.enumerate() {
        if n >= MAX_RECORDS {
            bad.push(format!(
                "{}: more than {MAX_RECORDS} files; the rest is not read",
                d.display()
            ));
            break;
        }
        let e = match e {
            Ok(e) => e,
            Err(e) => {
                bad.push(format!("{}: {e}", d.display()));
                continue;
            }
        };
        // A temporary file of a replace starts with a dot.
        let file = e.file_name();
        let Some(name) = file.to_str().and_then(|f| f.strip_suffix(".json")) else {
            continue;
        };
        if name.starts_with('.') {
            continue;
        }
        match read(root, name) {
            Ok(Some(r)) => out.push(r),
            Ok(None) => {}
            Err(e) => bad.push(e),
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    (out, bad)
}

/// The time now, in seconds since the epoch; 0 where the clock is before
/// it.
pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}
