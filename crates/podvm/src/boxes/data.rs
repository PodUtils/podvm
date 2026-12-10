//! TODO/cli.md T-2306: the data of a box (PodUtils/podvm#783, requirement
//! 4; PodUtils/podvm#712). The data of a box stays apart from its
//! container or guest: `podvm box rm --keep-data` and `podvm box rebuild`
//! remove the container or the guest and keep it, and the next make of
//! the box with the same name takes it again.
//!
//! `box.persist` of `.podvm.toml` names the paths (default `["~"]`, the
//! home of the box). Each `~` path is one part of the data, with a key
//! from its path (`~` is `home`, `~/.cargo` is `home_.cargo`). A path
//! under the directory of the box gets no part: the directory is on the
//! host, and it stays. The parts of a box are in the store, under
//! `box-data/NAME/`:
//!
//! * on the machine route, a data disk `KEY.img` of `podvm disk create`
//!   (TODO/machine.md T-2110), which `run --disk FILE:PATH` attaches;
//! * on a host route, a directory `KEY` (mode 0700), which `run -v
//!   DIR:PATH` binds.
//!
//! The record of the box names the kind of its data (`record.rs`).
//!
//! ⛔ podvm takes only data of the caller: a part that is a link, that is
//! another user's or that others can write is refused with one line, and
//! a new disk that the host has no space for is refused with the size
//! and the free bytes. podvm never mounts a disk on the host.

use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use std::path::{Path, PathBuf};

use pod_core::provision::Provision;

use super::record::Spec;
use super::rung::Route;

/// The home of the box: `podvm box exec` runs each command as root.
pub const HOME: &str = "/root";
/// The directory of the data of each box, under the root of the store.
pub const DIR: &str = "box-data";
/// The size of a new disk where `box.persist_size` gives none.
pub const DEFAULT_SIZE: u64 = 8 << 30;
/// A default disk takes at most this part of the free space of the host.
pub const SHARE: u64 = 4;
/// The most parts of one box: the most data disks of one run.
pub const MOST_PARTS: usize = crate::machine::guest::data::MAX;
/// The most boxes and parts that `volumes` reads.
pub const MOST_ENTRIES: usize = 4096;

/// Where the data of a box is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// A directory of the store, bound with `-v`.
    Dir,
    /// A data disk of the store, attached with `--disk`.
    Disk,
}

impl Kind {
    pub fn word(self) -> &'static str {
        match self {
            Kind::Dir => "dir",
            Kind::Disk => "disk",
        }
    }

    pub fn of_word(w: &str) -> Option<Kind> {
        [Kind::Dir, Kind::Disk].into_iter().find(|k| k.word() == w)
    }

    /// The kind of the data of a box on `route`.
    pub fn of_route(route: Route) -> Kind {
        match route {
            Route::Machine => Kind::Disk,
            Route::Host => Kind::Dir,
        }
    }
}

/// One part of the data: its key and its path in the box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Part {
    pub key: String,
    pub path: String,
}

/// `box.persist` where `.podvm.toml` gives none: the home of the box.
pub fn default_persist() -> Vec<String> {
    vec!["~".to_string()]
}

/// One word of `box.persist`: `~`, `~/PATH`, or a PATH under the
/// directory of the box; each part of PATH is letters, digits, `_`, `.`
/// and `-`, and not `.` or `..`.
pub fn word(v: &str) -> Result<String, String> {
    if v == "~" {
        return Ok(v.to_string());
    }
    let rest = v.strip_prefix("~/").unwrap_or(v);
    let ok = !rest.is_empty()
        && rest.len() <= 255
        && rest.split('/').all(|p| {
            !p.is_empty()
                && p != "."
                && p != ".."
                && p.bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'.' | b'-'))
        });
    if ok {
        return Ok(v.to_string());
    }
    Err(format!(
        "`box.persist` entry {v:?}: takes `~`, `~/PATH` or a PATH under the repository, each \
         part of letters, digits, '_', '.' and '-' (not empty, `.` or `..`), at most 255 bytes"
    ))
}

/// The parts of `persist`, a parent before its child, and the words
/// under the directory of the box (no part). Two words with one key and
/// more than [`MOST_PARTS`] parts are refused.
pub fn parts(persist: &[String]) -> Result<(Vec<Part>, Vec<String>), String> {
    let (mut out, mut inside) = (Vec::<Part>::new(), Vec::new());
    for w in persist {
        let w = word(w)?;
        let Some(rest) = w.strip_prefix('~') else {
            inside.push(w);
            continue;
        };
        let rest = rest.trim_start_matches('/');
        let part = if rest.is_empty() {
            Part {
                key: "home".into(),
                path: HOME.into(),
            }
        } else {
            Part {
                key: format!("home_{}", rest.replace('/', "_")),
                path: format!("{HOME}/{rest}"),
            }
        };
        if out.iter().any(|p| p.key == part.key) {
            return Err(format!(
                "`box.persist` entry {w:?}: a second path with the key {} of the data",
                part.key
            ));
        }
        out.push(part);
    }
    if out.len() > MOST_PARTS {
        return Err(format!(
            "`box.persist` names {} paths under ~; the most is {MOST_PARTS}",
            out.len()
        ));
    }
    out.sort_by(|a, b| a.path.len().cmp(&b.path.len()).then(a.path.cmp(&b.path)));
    Ok((out, inside))
}

/// The directory of the data of the box `name`.
pub fn root_of(store_root: &Path, name: &str) -> PathBuf {
    store_root.join(DIR).join(name)
}

/// The file or the directory of the part `key` of the box `name`.
pub fn source(store_root: &Path, name: &str, key: &str, kind: Kind) -> PathBuf {
    let r = root_of(store_root, name);
    match kind {
        Kind::Dir => r.join(key),
        Kind::Disk => r.join(format!("{key}.img")),
    }
}

/// The size of each of `new` new disks: `given`, or [`DEFAULT_SIZE`] and
/// at most `1/SHARE` of `free` in all, in whole blocks. `Err` is the
/// line of a full disk: the size, the need and the free bytes.
pub fn disk_size(given: Option<u64>, new: u64, free: u64) -> Result<u64, String> {
    let min = pod_guest::ext4::MIN_BYTES;
    let size = match given {
        Some(s) => crate::machine::guest::disk::whole(s),
        None => {
            let share = free / SHARE.saturating_mul(new.max(1));
            crate::machine::guest::disk::whole(DEFAULT_SIZE.min(share)).max(min)
        }
    };
    let need = size.saturating_mul(new);
    let floor = if given.is_some() {
        need
    } else {
        need.saturating_mul(SHARE)
    };
    if new > 0 && floor > free {
        return Err(format!(
            "{new} new disk(s) of {size} bytes need {need} bytes{}, and the host has {free} \
             bytes free",
            if given.is_some() {
                String::new()
            } else {
                format!(" ({SHARE} times that free for a default size)")
            }
        ));
    }
    Ok(size)
}

/// What a file of the store is, for [`foreign`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Is {
    Link,
    Dir,
    File,
    Other,
}

impl Is {
    pub fn of(md: &std::fs::Metadata) -> Is {
        let t = md.file_type();
        if t.is_symlink() {
            Is::Link
        } else if t.is_dir() {
            Is::Dir
        } else if t.is_file() {
            Is::File
        } else {
            Is::Other
        }
    }
}

/// Why a part of the data (`is`, its owner `uid` and its `mode`) is not
/// data that podvm takes for `euid`, or `None`: the wrong kind, a link,
/// the wrong owner, or a mode that lets others write.
pub fn foreign(is: Is, want: Is, uid: u32, mode: u32, euid: u32) -> Option<String> {
    if is == Is::Link {
        return Some("it is a symbolic link, and podvm follows no link in the store".into());
    }
    if is != want {
        let w = |i: Is| match i {
            Is::Dir => "a directory",
            Is::File => "a file",
            _ => "no file or directory",
        };
        return Some(format!("it is {}, not {}", w(is), w(want)));
    }
    if uid != euid {
        return Some(format!(
            "its owner is the uid {uid}, and the caller is the uid {euid}; podvm takes no data \
             of another user"
        ));
    }
    if mode & 0o022 != 0 {
        return Some(format!(
            "its mode {:o} lets other users write it",
            mode & 0o7777
        ));
    }
    None
}

/// The refusal of the part at `p`, or `Ok(false)` where it is not there
/// and `Ok(true)` where podvm can take it.
pub fn there(p: &Path, want: Is) -> Result<bool, String> {
    match std::fs::symlink_metadata(p) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(e) => Err(format!("{}: {e}", p.display())),
        Ok(md) => match foreign(
            Is::of(&md),
            want,
            md.uid(),
            md.mode(),
            super::super::machine::guest::data::euid(),
        ) {
            Some(why) => Err(format!("the data {}: {why}", p.display())),
            None => Ok(true),
        },
    }
}

/// A private directory at `p`: made where it is not there. `Ok(true)`
/// where this call made it.
fn private_dir(p: &Path) -> Result<bool, String> {
    if there(p, Is::Dir)? {
        return Ok(false);
    }
    std::fs::DirBuilder::new()
        .mode(0o700)
        .create(p)
        .map_err(|e| format!("{}: {e}", p.display()))?;
    Ok(true)
}

/// The data of a make: the words of `run -d` and the kind of the data
/// (`None`: the box has no data).
#[derive(Debug, Default)]
pub struct Made {
    pub argv: Vec<String>,
    pub kind: Option<Kind>,
}

/// Make or take the data of the box `name` (directory `dir`) for `route`,
/// in `guard`: each part that this call makes is a resource of the
/// provision, and a part that is there is taken as it is. Each `Err` is
/// one line.
pub fn ready(
    guard: &Provision,
    store_root: &Path,
    name: &str,
    dir: &str,
    spec: &Spec,
    route: Route,
) -> Result<Made, String> {
    let (all, inside) = parts(&spec.persist)?;
    for w in &inside {
        eprintln!(
            "podvm box: box.persist {w} is in the directory of the box, which stays on the \
             host; it needs no data of its own"
        );
    }
    let mut list = Vec::new();
    for p in all {
        if p.path == dir || p.path.starts_with(&format!("{dir}/")) {
            eprintln!(
                "podvm box: the data {} at {} is under the directory of the box, whose bind \
                 covers it; the directory stays on the host",
                p.key, p.path
            );
        } else {
            list.push(p);
        }
    }
    let kind = Kind::of_route(route);
    if list.is_empty() {
        return Ok(Made::default());
    }
    if let (Kind::Dir, Some(b)) = (kind, &spec.base) {
        eprintln!(
            "podvm box: the box {name} has no data: --podvm-volume-base of box.mounts opens \
             each bind under {b}, and the data of a box is in the store (TODO/cli.md T-2306)"
        );
        return Ok(Made::default());
    }
    let other = if kind == Kind::Dir {
        Kind::Disk
    } else {
        Kind::Dir
    };
    for p in &list {
        let o = source(store_root, name, &p.key, other);
        if std::fs::symlink_metadata(&o).is_ok() {
            return Err(format!(
                "the store keeps the data {} of the box {name} as a {} ({}), and this make \
                 takes the {} route, which needs a {}; podvm box rm {name} removes the data",
                p.key,
                other.word(),
                o.display(),
                if kind == Kind::Disk {
                    "machine"
                } else {
                    "host"
                },
                kind.word()
            ));
        }
    }
    let top = store_root.join(DIR);
    private_dir(&top)?;
    let mine = root_of(store_root, name);
    guard.make(
        || private_dir(&mine),
        |made| {
            let (made, gone) = (*made, mine.clone());
            move || drop(made.then(|| std::fs::remove_dir(&gone)))
        },
    )?;
    let want = if kind == Kind::Dir { Is::Dir } else { Is::File };
    let mut new = Vec::new();
    for p in &list {
        let src = source(store_root, name, &p.key, kind);
        if src.to_str().is_none_or(|s| s.contains([':', ','])) {
            return Err(format!(
                "the data {} has a ':', a ',' or a byte that is not UTF-8, which a bind \
                 cannot carry",
                src.display()
            ));
        }
        if !there(&src, want)? {
            new.push(src.clone());
        }
    }
    let size = match kind {
        Kind::Disk if !new.is_empty() => {
            let free = podvm_image::space::read(&mine.to_string_lossy())
                .map_err(|e| e.to_string())?
                .free
                .bytes;
            disk_size(spec.persist_size, new.len() as u64, free).map_err(|why| {
                format!(
                    "no space left for the data of the box {name} in {}: {why}",
                    mine.display()
                )
            })?
        }
        _ => 0,
    };
    for src in &new {
        let gone = src.clone();
        match kind {
            Kind::Dir => guard.make(
                || private_dir(src).map(drop),
                |_| move || drop(std::fs::remove_dir_all(&gone)),
            )?,
            Kind::Disk => guard.make(
                || {
                    let s = crate::machine::guest::data::Src::Path(src.clone());
                    crate::disks::create(store_root, &s, size)
                },
                |_| move || drop(std::fs::remove_file(&gone)),
            )?,
        }
    }
    let mut made = Made {
        argv: Vec::new(),
        kind: Some(kind),
    };
    let mut words = Vec::new();
    for p in &list {
        let src = source(store_root, name, &p.key, kind);
        let state = if new.contains(&src) { "new" } else { "kept" };
        words.push(format!("{} at {} ({state})", p.key, p.path));
        let flag = if kind == Kind::Dir { "-v" } else { "--disk" };
        made.argv
            .extend([flag.to_string(), format!("{}:{}", src.display(), p.path)]);
    }
    eprintln!(
        "podvm box: the data of {name} ({}): {}",
        kind.word(),
        words.join(", ")
    );
    Ok(made)
}
