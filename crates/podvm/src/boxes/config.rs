//! TODO/cli.md T-2274: `.podvm.toml`, the configuration of a repository
//! for `podvm box` (PodUtils/podvm#785). This file reads its text; the
//! paths of the file and its discovery are `config_paths.rs`.
//!
//! ⛔ A file of a repository is input from a stranger. podvm reads it as
//! data and runs nothing of it on the host:
//!
//! * the text is UTF-8 of at most [`MOST`] bytes, with `schema = 1`, and
//!   each key outside the schema is refused by name, as in a profile
//!   (`profile::values`);
//! * each key of the schema of the issue that this podvm does not take yet
//!   ([`LATER`]: `[remote]`, `setup.script` and others) is refused by
//!   name, so that no file gets less than it asks for in silence;
//! * `[setup]` runs in the box, never on the host, and only with the
//!   opt-in of the caller (`setup.rs`); `extends` names a profile of the
//!   user's own file (`user.rs`), never a file of the repository;
//! * `[caps]` is ignored with one line: a repository cannot set a ceiling
//!   of the host;
//! * the image and the name cannot start with `-`, and each value goes to
//!   `podvm run -d` as one word after its flag, so no value is a flag;
//! * an environment variable that steers podvm, the loader or the start
//!   of a shell ([`STEERS`]) is refused: it would run code of the
//!   repository as a `[setup]` does, with no opt-in;
//! * no key joins a tailnet or reads a secret of the host.

use toml::{Table, Value};

use crate::profile::values::{article, boolean, only_in, string, strings, want_table};

/// The name of the file.
pub const FILE: &str = ".podvm.toml";
/// The largest file that podvm reads, in bytes.
pub const MOST: u64 = 64 * 1024;
/// The schema that this podvm reads.
pub const SCHEMA: i64 = 1;
/// The most siblings, and the most mounts.
pub const MAX_PATHS: usize = 64;
/// The most environment variables.
pub const MAX_ENV: usize = 256;
/// The longest value of a variable, an image or a path, in bytes.
pub const MAX_VALUE: usize = 4096;

/// The keys at the top of a `.podvm.toml`.
pub const TOP: &[&str] = &[
    "schema", "name", "extends", "os", "box", "env", "limits", "setup", "caps",
];
/// The tables of a layer under the file of a repository: the defaults and
/// each profile of the user's `config.toml` (`user.rs`).
pub const LAYER: &[&str] = &["os", "box", "env", "limits"];
const OS: &[&str] = &["image"];
const BOX: &[&str] = &[
    "siblings",
    "mounts",
    "trust",
    "kernel_policy",
    "allow_emulation",
    "persist",
    "persist_size",
];
const ENV: &[&str] = &["set"];
const LIMITS: &[&str] = &["memory", "cpus"];

/// The keys of the schema of PodUtils/podvm#785 that this podvm does not
/// take yet (TODO/cli.md T-2274, its remaining clauses).
pub const LATER: &[&str] = &[
    "remote",
    "setup.script",
    "os.podos",
    "os.digest",
    "os.kernel",
    "os.format",
    "os.init",
    "box.ttl",
    "box.idle_timeout",
    "box.workspace_mode",
    "box.ports",
    "box.url_command",
];

/// The names of variables that steer podvm, the loader or the start of a
/// shell: a prefix ends with `_`.
pub const STEERS: &[&str] = &["PODVM_", "LD_", "BASH_ENV", "ENV"];

/// What a `.podvm.toml` asks for, checked. The paths are relative and
/// not yet placed on the host (`config_paths::place`).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Repo {
    pub name: Option<String>,
    pub image: Option<String>,
    /// `box.siblings`: names of directories beside the repository.
    pub siblings: Vec<String>,
    /// `box.mounts`: paths under the repository, `.` for the repository.
    pub mounts: Vec<String>,
    /// `env.set`, by name.
    pub env: Vec<(String, String)>,
    /// `limits.memory`, in bytes.
    pub memory: Option<u64>,
    /// `limits.cpus`, in thousandths of a CPU.
    pub cpus: Option<u64>,
    /// `box.trust` (TODO/cli.md T-2307): a file can ask for `untrusted`;
    /// `--trust` goes over it.
    pub trust: Option<super::select::Trust>,
    /// `box.kernel_policy` (TODO/cli.md T-2312); `--kernel` goes over it.
    pub kernel: Option<super::profile::Kernel>,
    /// `box.allow_emulation` (TODO/cli.md T-2312).
    pub allow_emulation: Option<bool>,
    /// `box.persist` (TODO/cli.md T-2306); `None`: the default.
    pub persist: Option<Vec<String>>,
    /// `box.persist_size`, in bytes.
    pub persist_size: Option<u64>,
    /// `extends`: the name of a profile of the user's `config.toml`.
    pub extends: Option<String>,
    /// `[setup]` (TODO/cli.md T-2274, `setup.rs`): it runs only with the
    /// opt-in of the caller.
    pub setup: Option<super::setup::Setup>,
    /// The lines of what podvm ignored.
    pub notes: Vec<String>,
}

/// Read the bytes of a `.podvm.toml`. `Err` is the line of the refusal,
/// with no path: the caller puts it first. The loader reads the table
/// and its layers (`config_paths::load`); the tests read one file.
#[cfg(test)]
pub fn parse(bytes: &[u8]) -> Result<Repo, String> {
    of_table(&table(bytes)?, TOP, "a .podvm.toml")
}

/// The table of the bytes of a file of podvm (`.podvm.toml` or the
/// user's `config.toml`): UTF-8 of at most [`MOST`] bytes, TOML, with
/// `schema = 1`.
pub fn table(bytes: &[u8]) -> Result<Table, String> {
    if bytes.len() as u64 > MOST {
        return Err(format!("the file holds more than {MOST} bytes"));
    }
    let text = std::str::from_utf8(bytes)
        .map_err(|e| format!("the file is not UTF-8 (at byte {})", e.valid_up_to()))?;
    let t = text
        .parse::<Table>()
        .map_err(|e| format!("no TOML: {}", e.message()))?;
    match t.get("schema") {
        Some(Value::Integer(SCHEMA)) => Ok(t),
        Some(Value::Integer(n)) => Err(format!(
            "`schema = {n}`: this podvm reads only `schema = {SCHEMA}`"
        )),
        Some(other) => Err(format!(
            "`schema` must be the integer {SCHEMA}, not {}",
            article(other)
        )),
        None => Err(format!("the file has no `schema = {SCHEMA}`")),
    }
}

/// Read a table of the schema: `top` names the keys it may hold at the
/// top, and `whole` names it in the line of an unknown key.
pub fn of_table(t: &Table, top: &[&str], whole: &str) -> Result<Repo, String> {
    later(t)?;
    only_in(t, "", top, whole)?;
    let mut r = Repo::default();
    if t.contains_key("caps") && top == TOP {
        r.notes.push(
            "`[caps]` is ignored: a file of a repository cannot set a ceiling of the host"
                .to_string(),
        );
    }
    r.name = string(t, "", "name")?.map(name).transpose()?;
    r.extends = string(t, "", "extends")?
        .map(super::user::profile_name)
        .transpose()?;
    r.setup = want_table(t, "setup")?
        .map(super::setup::parse)
        .transpose()?;
    if let Some(os) = want_table(t, "os")? {
        only_in(os, "os", OS, "")?;
        r.image = string(os, "os", "image")?.map(image).transpose()?;
    }
    if let Some(b) = want_table(t, "box")? {
        only_in(b, "box", BOX, "")?;
        r.siblings = bounded(strings(b, "box", "siblings")?, "box.siblings")?
            .into_iter()
            .map(sibling)
            .collect::<Result<_, _>>()?;
        r.mounts = bounded(strings(b, "box", "mounts")?, "box.mounts")?
            .into_iter()
            .map(|m| mount(&m))
            .collect::<Result<_, _>>()?;
        r.trust = string(b, "box", "trust")?
            .map(|w| {
                super::select::Trust::of_word(&w).ok_or_else(|| {
                    format!("`box.trust` takes \"trusted\" or \"untrusted\", not {w:?}")
                })
            })
            .transpose()?;
        r.kernel = string(b, "box", "kernel_policy")?
            .map(|w| {
                super::profile::Kernel::of_word(&w).ok_or_else(|| {
                    format!("`box.kernel_policy` takes \"shared\" or \"own\", not {w:?}")
                })
            })
            .transpose()?;
        r.allow_emulation = boolean(b, "box", "allow_emulation")?;
        if b.contains_key("persist") {
            let words = strings(b, "box", "persist")?;
            super::data::parts(&words)?;
            r.persist = Some(words);
        }
        r.persist_size = number(b, "box", "persist_size", &crate::number::DISK_SIZE)?;
        r.siblings.dedup();
        r.mounts.dedup();
    }
    if let Some(e) = want_table(t, "env")? {
        only_in(e, "env", ENV, "")?;
        if let Some(set) = want_table(e, "set")? {
            r.env = env(set)?;
        }
    }
    if let Some(l) = want_table(t, "limits")? {
        only_in(l, "limits", LIMITS, "")?;
        r.memory = number(l, "limits", "memory", &crate::number::MEMORY)?;
        r.cpus = number(l, "limits", "cpus", &crate::number::CPUS)?;
    }
    Ok(r)
}

/// Refuse the first key of [`LATER`] that `t` holds.
fn later(t: &Table) -> Result<(), String> {
    for key in LATER {
        let held = match key.split_once('.') {
            Some((table, k)) => matches!(t.get(table), Some(Value::Table(x)) if x.contains_key(k)),
            None => t.contains_key(*key),
        };
        if held {
            return Err(format!(
                "`{key}` is a key of PodUtils/podvm#785 that this podvm does not take yet \
                 (TODO/cli.md T-2274); remove it, and podvm box makes the box from the rest"
            ));
        }
    }
    Ok(())
}

fn bounded(v: Vec<String>, key: &str) -> Result<Vec<String>, String> {
    if v.len() > MAX_PATHS {
        return Err(format!(
            "`{key}` holds {} entries; the most is {MAX_PATHS}",
            v.len()
        ));
    }
    Ok(v)
}

fn name(v: String) -> Result<String, String> {
    if podvm_windows::machines::valid_name(&v) {
        return Ok(v);
    }
    Err(format!(
        "`name` takes 1 to 64 letters, digits, '_', '.' and '-', with a letter or a digit \
         first, not {v:?}"
    ))
}

fn image(v: String) -> Result<String, String> {
    if v.is_empty()
        || v.len() > MAX_VALUE
        || v.starts_with('-')
        || v.chars().any(|c| c.is_whitespace() || c.is_control())
    {
        return Err(format!(
            "`os.image` takes an image reference (no space, no control character, not \
             `-` first, at most {MAX_VALUE} bytes), not {v:?}"
        ));
    }
    Ok(v)
}

/// A name of a directory beside the repository: one part of a path.
fn sibling(v: String) -> Result<String, String> {
    let ok = !v.is_empty()
        && v.len() <= 255
        && v != "."
        && v != ".."
        && v.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'));
    if ok {
        return Ok(v);
    }
    Err(format!(
        "`box.siblings` takes names of directories beside the repository (letters, \
         digits, '_', '.' and '-'; not `.` or `..`), not {v:?}"
    ))
}

/// A path under the repository, relative, with no `..`: its parts joined
/// by `/`, or `.` for the repository.
pub fn mount(v: &str) -> Result<String, String> {
    use std::path::{Component, Path};
    let refuse = |why: &str| Err(format!("`box.mounts` entry {v:?}: {why}"));
    if v.is_empty() || v.len() > MAX_VALUE {
        return refuse("takes a path of 1 to 4096 bytes");
    }
    if v.contains(['\0', ':', ',']) {
        return refuse("holds a NUL, a `:` or a `,`, which a bind cannot carry");
    }
    let mut parts = Vec::new();
    for c in Path::new(v).components() {
        match c {
            Component::Normal(n) => parts.push(n.to_str().unwrap_or_default()),
            Component::CurDir => {}
            Component::ParentDir => {
                return refuse("holds `..`, and a mount stays under the repository");
            }
            Component::RootDir | Component::Prefix(_) => {
                return refuse("is absolute, and a mount is a path under the repository");
            }
        }
    }
    Ok(if parts.is_empty() {
        ".".to_string()
    } else {
        parts.join("/")
    })
}

/// True where the name of a variable steers podvm, the loader or a shell.
pub fn steers(k: &str) -> bool {
    STEERS.iter().any(|s| {
        if s.ends_with('_') {
            k.starts_with(s)
        } else {
            k == *s
        }
    })
}

/// True where `k` is the name of a variable: `[A-Za-z_][A-Za-z0-9_]*`.
pub fn env_name(k: &str) -> bool {
    let mut b = k.bytes();
    b.next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == b'_')
        && b.all(|c| c.is_ascii_alphanumeric() || c == b'_')
}

fn env(set: &Table) -> Result<Vec<(String, String)>, String> {
    if set.len() > MAX_ENV {
        return Err(format!(
            "`env.set` holds {} variables; the most is {MAX_ENV}",
            set.len()
        ));
    }
    let mut out = Vec::with_capacity(set.len());
    for (k, v) in set {
        if !env_name(k) || k.len() > 255 {
            return Err(format!(
                "`env.set`: {k:?} is not the name of a variable ([A-Za-z_][A-Za-z0-9_]*)"
            ));
        }
        if steers(k) {
            return Err(format!(
                "`env.set.{k}` is refused: a variable that steers podvm, the loader or the \
                 start of a shell ({}) would run code of the repository with no opt-in",
                STEERS.join(", ")
            ));
        }
        let Value::String(v) = v else {
            return Err(format!(
                "`env.set.{k}` must be a string, not {}",
                article(v)
            ));
        };
        if v.contains('\0') || v.len() > MAX_VALUE {
            return Err(format!(
                "`env.set.{k}` holds a NUL or more than {MAX_VALUE} bytes"
            ));
        }
        out.push((k.clone(), v.clone()));
    }
    out.sort();
    Ok(out)
}

/// A number of `limits` or `box`, a string or an integer, through its
/// rule of `crate::number` (the rule of `run --memory`, `run --cpus` or
/// `disk create --size`).
pub(super) fn number(
    l: &Table,
    table: &str,
    key: &str,
    rule: &crate::number::Rule,
) -> Result<Option<u64>, String> {
    let raw = match l.get(key) {
        None => return Ok(None),
        Some(Value::String(s)) => s.clone(),
        Some(Value::Integer(n)) => n.to_string(),
        Some(Value::Float(f)) if key.ends_with("cpus") => f.to_string(),
        Some(other) => {
            return Err(format!(
                "`{table}.{key}` must be a string or a number, not {}",
                article(other)
            ));
        }
    };
    crate::number::check(rule, &raw)
        .map(Some)
        .map_err(|e| format!("`{table}.{key}`: {e}"))
}

/// `limits.cpus` as `run --cpus` takes it: thousandths as a decimal.
pub fn cpus_word(milli: u64) -> String {
    if milli.is_multiple_of(1000) {
        (milli / 1000).to_string()
    } else {
        format!("{}.{:03}", milli / 1000, milli % 1000)
    }
}
