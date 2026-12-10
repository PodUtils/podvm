//! TODO/cli.md T-2274, T-2309: the user's `config.toml` (PodUtils/podvm#785,
//! requirement 2): `$XDG_CONFIG_HOME/podvm/config.toml`, else
//! `$HOME/.config/podvm/config.toml`.
//!
//! The file of the user holds what a repository cannot: `[caps]`, the
//! ceilings of each box (`max_cpus`, `max_memory`), which clamp each other
//! layer (`size::clamp`); `setup.trusted_repos`, the directories whose
//! `[setup]` runs with no `--trust-repo`; and `[profile.NAME]`, the tables
//! that a `.podvm.toml` names with `extends`. Its `[os]`, `[box]`, `[env]`
//! and `[limits]` are the defaults of each box, under the profile and the
//! file of the repository (`layers.rs`).
//!
//! podvm reads it as strictly as a `.podvm.toml`: UTF-8 of at most 64 KiB,
//! `schema = 1`, each unknown key refused by name, no link, a regular file
//! of this user that others cannot change (`pod_core::files::closed`). A
//! refusal is one line and exit 125 before the store opens.

use std::fs::OpenOptions;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use toml::{Table, Value};

use super::config::{self, LAYER, MAX_PATHS, MOST};
use crate::profile::values::{only_in, strings, want_table};

/// The keys at the top of the file.
const TOP: &[&str] = &[
    "schema", "caps", "setup", "profile", "os", "box", "env", "limits",
];
/// The keys at the top of a profile.
const PROFILE: &[&str] = &["extends", "os", "box", "env", "limits"];
const CAPS: &[&str] = &["max_cpus", "max_memory"];
const SETUP: &[&str] = &["trusted_repos"];
/// The most profiles of the file.
pub const MAX_PROFILES: usize = 64;
/// The longest chain of `extends`, the file of the repository first.
pub const MAX_DEPTH: usize = 8;

/// `[caps]`: the ceilings of each box.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Caps {
    /// `max_cpus`, in thousandths of a CPU.
    pub cpus: Option<u64>,
    /// `max_memory`, in bytes.
    pub memory: Option<u64>,
}

/// The user's file, checked.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct User {
    /// The path of the file.
    pub file: String,
    pub caps: Caps,
    /// `setup.trusted_repos`: absolute directories.
    pub trusted: Vec<String>,
    /// The tables of the defaults: `os`, `box`, `env`, `limits`.
    pub defaults: Table,
    /// Each `[profile.NAME]`, by name.
    pub profiles: Table,
}

/// The path of the file: `$XDG_CONFIG_HOME` where it is absolute, else
/// `$HOME/.config`; `None` where neither is set.
pub fn path() -> Option<PathBuf> {
    let base = match std::env::var_os("XDG_CONFIG_HOME") {
        Some(x) if Path::new(&x).is_absolute() => PathBuf::from(x),
        _ => PathBuf::from(std::env::var_os("HOME").filter(|h| Path::new(h).is_absolute())?)
            .join(".config"),
    };
    Some(base.join("podvm").join("config.toml"))
}

/// The user's file of this process, read once: `Ok(None)` where there is
/// none. `Err` is one line that names the file.
pub fn load() -> &'static Result<Option<User>, String> {
    static ONCE: OnceLock<Result<Option<User>, String>> = OnceLock::new();
    ONCE.get_or_init(|| match path() {
        Some(p) => read_at(&p),
        None => Ok(None),
    })
}

/// Read and check the file at `path`; `Ok(None)` where it is not there.
pub fn read_at(path: &Path) -> Result<Option<User>, String> {
    use podvm_probe::sys::{O_NOFOLLOW, O_NONBLOCK};
    let shown = path.display().to_string();
    let named = |e: String| format!("{shown}: {e}");
    match std::fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(named(e.to_string())),
        Ok(m) if m.file_type().is_symlink() => {
            return Err(named(
                "the file is a symbolic link; podvm reads the user's config.toml only as a \
                 regular file"
                    .into(),
            ));
        }
        Ok(_) => {}
    }
    let f = OpenOptions::new()
        .read(true)
        .custom_flags((O_NOFOLLOW | O_NONBLOCK) as i32)
        .open(path)
        .map_err(|e| named(e.to_string()))?;
    let meta = f.metadata().map_err(|e| named(e.to_string()))?;
    if !meta.is_file() {
        return Err(named("the file is not a regular file".into()));
    }
    pod_core::files::closed(path, &f, pod_core::files::Others::Read)?;
    let bytes = pod_core::files::read_up_to(&f, &meta, MOST).map_err(|e| match e.kind() {
        std::io::ErrorKind::FileTooLarge => named(format!("the file holds more than {MOST} bytes")),
        _ => named(e.to_string()),
    })?;
    parse(&bytes, &shown).map(Some).map_err(named)
}

/// Read the bytes of the file at `file`. `Err` is the line with no path.
pub fn parse(bytes: &[u8], file: &str) -> Result<User, String> {
    let t = config::table(bytes)?;
    only_in(&t, "", TOP, "the user's config.toml")?;
    let mut u = User {
        file: file.to_string(),
        ..User::default()
    };
    if let Some(c) = want_table(&t, "caps")? {
        only_in(c, "caps", CAPS, "")?;
        u.caps.cpus = config::number(c, "caps", "max_cpus", &crate::number::CPUS)?;
        u.caps.memory = config::number(c, "caps", "max_memory", &crate::number::MEMORY)?;
    }
    if let Some(s) = want_table(&t, "setup")? {
        only_in(s, "setup", SETUP, "")?;
        u.trusted = strings(s, "setup", "trusted_repos")?;
        if u.trusted.len() > MAX_PATHS {
            return Err(format!(
                "`setup.trusted_repos` holds more than {MAX_PATHS} entries"
            ));
        }
        if let Some(p) = u.trusted.iter().find(|p| !Path::new(p).is_absolute()) {
            return Err(format!(
                "`setup.trusted_repos` entry {p:?}: an absolute directory"
            ));
        }
    }
    for k in LAYER {
        if let Some(v) = t.get(*k) {
            u.defaults.insert(k.to_string(), v.clone());
        }
    }
    config::of_table(&u.defaults, LAYER, "the user's config.toml")?;
    if let Some(p) = want_table(&t, "profile")? {
        if p.len() > MAX_PROFILES {
            return Err(format!(
                "`profile` holds {} profiles; the most is {MAX_PROFILES}",
                p.len()
            ));
        }
        for (name, v) in p {
            profile_name(name.clone())?;
            let Value::Table(pt) = v else {
                return Err(format!("`profile.{name}` must be a table"));
            };
            config::of_table(pt, PROFILE, "a profile")
                .map_err(|e| format!("[profile.{name}]: {e}"))?;
        }
        u.profiles = p.clone();
    }
    Ok(u)
}

/// A name of a profile: 1 to 64 letters, digits, `_`, `.` and `-`, with a
/// letter or a digit first.
pub fn profile_name(v: String) -> Result<String, String> {
    let ok = !v.is_empty()
        && v.len() <= 64
        && v.starts_with(|c: char| c.is_ascii_alphanumeric())
        && v.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'));
    if ok {
        return Ok(v);
    }
    Err(format!(
        "the name of a profile takes 1 to 64 letters, digits, '_', '.' and '-', with a \
         letter or a digit first, not {v:?}"
    ))
}

impl User {
    /// The chain of `extends` from `first`: each profile and its table,
    /// `first` first. A missing profile, a cycle and a chain longer than
    /// [`MAX_DEPTH`] are refused by name.
    pub fn chain(&self, first: &str) -> Result<Vec<(String, Table)>, String> {
        let mut out: Vec<(String, Table)> = Vec::new();
        let mut next = Some(first.to_string());
        while let Some(n) = next {
            let names = || {
                let mut v: Vec<&str> = out.iter().map(|(n, _)| n.as_str()).collect();
                v.push(&n);
                v.join(" -> ")
            };
            if out.iter().any(|(m, _)| *m == n) {
                return Err(format!("`extends` makes a cycle: {}", names()));
            }
            if out.len() >= MAX_DEPTH {
                return Err(format!("`extends` is deeper than {MAX_DEPTH}: {}", names()));
            }
            let Some(Value::Table(t)) = self.profiles.get(&n) else {
                return Err(format!(
                    "`extends = {n:?}`: {} has no [profile.{n}]",
                    self.file
                ));
            };
            next = match t.get("extends") {
                Some(Value::String(p)) => Some(p.clone()),
                _ => None,
            };
            out.push((n, t.clone()));
        }
        Ok(out)
    }

    /// True where `dir` (the canonical directory of a `.podvm.toml`) is in
    /// `setup.trusted_repos`.
    pub fn trusts(&self, dir: &Path) -> bool {
        self.trusted
            .iter()
            .any(|t| std::fs::canonicalize(t).is_ok_and(|c| c == dir) || Path::new(t) == dir)
    }
}
