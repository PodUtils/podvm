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
//! of the directory and each other bind, the environment, the limits, the
//! `.podvm.toml` of T-2274 it came from, the trust of T-2307, the profile
//! of T-2312, the rung of its last entry) and
//! `stopped_reason`:
//! `user` where `podvm box stop` stopped it, `idle` and `ttl` where a
//! timer stopped it (no timer writes them yet: T-2310), `null` else.

use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use pod_core::lock::{FileLock, Mode};
use serde_json::{json, Value};

/// The schema that this podvm writes. Schema 2 (T-2274) adds the binds,
/// the environment and the limits of a `.podvm.toml`; podvm reads a
/// record of schema 1 as one with none of them. Schema 3 (T-2307) adds
/// `trust` and `allow_degraded`; a record of schema 1 or 2 is trusted.
/// Schema 4 (T-2312) adds `kernel_policy` and `allow_emulation`; a record
/// of schema 1 to 3 has the profile `shared` with no emulation. Schema 5
/// (T-2306) adds `persist`, `persist_size` and `data`; a record of
/// schema 1 to 4 has no data. Schema 6 (T-2274) adds `setup`; a record of
/// schema 1 to 5 has none.
pub const SCHEMA: u64 = 6;
/// The schemas that this podvm reads.
const READS: [u64; 6] = [1, 2, 3, 4, 5, SCHEMA];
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

/// What makes a box: `run -d` takes each field (`keep::make_argv`), and a
/// kept box keeps it.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Spec {
    pub image: String,
    /// The host paths bound at the same path after the directory.
    pub mounts: Vec<String>,
    /// The environment of the box, by name.
    pub env: Vec<(String, String)>,
    /// `--memory`, in bytes.
    pub memory: Option<u64>,
    /// `--cpus`, in thousandths of a CPU.
    pub cpus: Option<u64>,
    /// `--podvm-volume-base` of the binds.
    pub base: Option<String>,
    /// The `.podvm.toml` that gave the spec.
    pub config: Option<String>,
    /// The trust of the box (TODO/cli.md T-2307).
    pub trust: super::select::Trust,
    /// `--allow-degraded` at the make: the box takes a rung below its
    /// trust, with one line at each entry.
    pub allow_degraded: bool,
    /// The kernel contract of the box (TODO/cli.md T-2312).
    pub profile: super::profile::Profile,
    /// `box.persist`: the paths of the data of the box (T-2306).
    pub persist: Vec<String>,
    /// `box.persist_size`: the bytes of each new data disk.
    pub persist_size: Option<u64>,
    /// `[setup]` where the caller asked for it at the make (T-2274).
    pub setup: Option<super::setup::Setup>,
}

impl Spec {
    /// The spec of an image and nothing more.
    pub fn of_image(image: &str) -> Spec {
        Spec {
            image: image.to_string(),
            ..Spec::default()
        }
    }
}

/// The record of one box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Record {
    pub name: String,
    /// The canonical directory, bound at the same path.
    pub dir: String,
    pub spec: Spec,
    /// The rung of the container record after the last entry; `machine`
    /// for a guest of the machine tier.
    pub rung: String,
    /// The time of the make, in seconds since the epoch.
    pub created: u64,
    pub stopped: Option<Stopped>,
    /// The kind of the data that the make gave the box; `None`: no data.
    pub data: Option<super::data::Kind>,
}

impl Record {
    /// The text of the record, with a newline at the end.
    pub fn text(&self) -> String {
        let mut mounts = vec![format!("{}:{}", self.dir, self.dir)];
        mounts.extend(self.spec.mounts.iter().map(|m| format!("{m}:{m}")));
        let env: serde_json::Map<String, Value> = self
            .spec
            .env
            .iter()
            .map(|(k, v)| (k.clone(), Value::String(v.clone())))
            .collect();
        let v = json!({
            "schema": SCHEMA,
            "name": self.name,
            "dir": self.dir,
            "image": self.spec.image,
            "rung": self.rung,
            "mounts": mounts,
            "env": env,
            "memory": self.spec.memory,
            "cpus_milli": self.spec.cpus,
            "volume_base": self.spec.base,
            "config": self.spec.config,
            "trust": self.spec.trust.word(),
            "allow_degraded": self.spec.allow_degraded,
            "kernel_policy": self.spec.profile.kernel.word(),
            "allow_emulation": self.spec.profile.allow_emulation,
            "persist": self.spec.persist,
            "persist_size": self.spec.persist_size,
            "data": self.data.map(super::data::Kind::word),
            "setup": self.spec.setup.as_ref().map(|s| json!({
                "run": s.run, "needs": s.needs, "timeout": s.timeout,
            })),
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
            Some(n) if READS.contains(&n) => {}
            Some(n) => {
                return Err(format!(
                    "{shown}: the record has schema {n}, and this podvm reads only schema 1 \
                     to {SCHEMA}; another podvm wrote it"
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
        let dir = word("dir")?;
        let r = Record {
            name: word("name")?,
            spec: Spec {
                image: word("image")?,
                ..extra(&v, &dir, shown)?
            },
            dir,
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
            data: match v.get("data") {
                None | Some(Value::Null) => None,
                Some(Value::String(w)) => Some(super::data::Kind::of_word(w).ok_or_else(|| {
                    format!("{shown}: \"data\" is {w:?}, and podvm knows dir, disk and null")
                })?),
                Some(_) => return Err(format!("{shown}: \"data\" is not text")),
            },
        };
        if r.name != name {
            return Err(format!(
                "{shown}: the record names the box {:?}, not {name:?}",
                r.name
            ));
        }
        Ok(r)
    }
}

/// The fields of a spec after its image: the binds after the bind of
/// `dir`, the environment, the limits, the base and the file. A field of
/// schema 2 that is absent is empty.
fn extra(v: &Value, dir: &str, shown: &str) -> Result<Spec, String> {
    if !Path::new(dir).is_absolute() {
        return Err(format!("{shown}: \"dir\" {dir:?} is not absolute"));
    }
    let bind = format!("{dir}:{dir}");
    let binds = match v.get("mounts").and_then(Value::as_array) {
        Some(a) if a.first() == Some(&json!(bind)) => &a[1..],
        _ => {
            return Err(format!(
                "{shown}: \"mounts\" does not start with the bind {bind:?} of the directory"
            ));
        }
    };
    let mut s = Spec::default();
    for m in binds {
        let host = m.as_str().and_then(|t| {
            let (h, g) = t.split_once(':')?;
            (h == g && Path::new(h).is_absolute() && !h.contains(',')).then_some(h)
        });
        let Some(h) = host else {
            return Err(format!(
                "{shown}: \"mounts\" holds {m}, not a bind HOST:HOST of an absolute path"
            ));
        };
        s.mounts.push(h.to_string());
    }
    match v.get("env") {
        None | Some(Value::Null) => {}
        Some(Value::Object(o)) => {
            for (k, val) in o {
                match val.as_str() {
                    Some(t) if super::config::env_name(k) && !t.contains('\0') => {
                        s.env.push((k.clone(), t.to_string()));
                    }
                    _ => {
                        return Err(format!(
                            "{shown}: \"env\" holds {k:?}, not a variable with a text value"
                        ));
                    }
                }
            }
            s.env.sort();
        }
        Some(_) => return Err(format!("{shown}: \"env\" is not an object")),
    }
    let number = |key: &str| -> Result<Option<u64>, String> {
        match v.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(n) => n
                .as_u64()
                .map(Some)
                .ok_or_else(|| format!("{shown}: \"{key}\" is not a number")),
        }
    };
    let text = |key: &str| -> Result<Option<String>, String> {
        match v.get(key) {
            None | Some(Value::Null) => Ok(None),
            Some(Value::String(t)) if Path::new(t).is_absolute() => Ok(Some(t.clone())),
            Some(_) => Err(format!("{shown}: \"{key}\" is not an absolute path")),
        }
    };
    s.trust = match v.get("trust") {
        None | Some(Value::Null) => super::select::Trust::Trusted,
        Some(Value::String(w)) => super::select::Trust::of_word(w).ok_or_else(|| {
            format!("{shown}: \"trust\" is {w:?}, and podvm knows trusted and untrusted")
        })?,
        Some(_) => return Err(format!("{shown}: \"trust\" is not text")),
    };
    let flag = |key: &str| -> Result<bool, String> {
        match v.get(key) {
            None | Some(Value::Null) => Ok(false),
            Some(Value::Bool(b)) => Ok(*b),
            Some(_) => Err(format!("{shown}: \"{key}\" is not true or false")),
        }
    };
    s.allow_degraded = flag("allow_degraded")?;
    s.profile.allow_emulation = flag("allow_emulation")?;
    s.profile.kernel = match v.get("kernel_policy") {
        None | Some(Value::Null) => super::profile::Kernel::Shared,
        Some(Value::String(w)) => super::profile::Kernel::of_word(w).ok_or_else(|| {
            format!("{shown}: \"kernel_policy\" is {w:?}, and podvm knows shared and own")
        })?,
        Some(_) => return Err(format!("{shown}: \"kernel_policy\" is not text")),
    };
    s.persist = match v.get("persist") {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::Array(a)) => a
            .iter()
            .map(|w| match w.as_str() {
                Some(t) => super::data::word(t).map_err(|e| format!("{shown}: {e}")),
                None => Err(format!("{shown}: \"persist\" holds {w}, not text")),
            })
            .collect::<Result<_, _>>()?,
        Some(_) => return Err(format!("{shown}: \"persist\" is not a list")),
    };
    s.persist_size = number("persist_size")?;
    s.setup = match v.get("setup") {
        None | Some(Value::Null) => None,
        Some(o) => Some(setup_of(o).map_err(|e| format!("{shown}: \"setup\" {e}"))?),
    };
    s.memory = number("memory")?;
    s.cpus = number("cpus_milli")?;
    s.base = text("volume_base")?;
    s.config = text("config")?;
    Ok(s)
}

/// The `[setup]` of a record, through the checks of `setup::parse`.
fn setup_of(o: &Value) -> Result<super::setup::Setup, String> {
    let text = serde_json::from_value::<toml::Table>(o.clone())
        .map_err(|_| "is not an object of run, needs and timeout".to_string())?;
    super::setup::parse(&text)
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
