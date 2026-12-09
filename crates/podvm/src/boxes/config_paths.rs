//! TODO/cli.md T-2274: where `.podvm.toml` is, and where its paths go on
//! the host.
//!
//! podvm looks for the file in the current directory, then in each
//! parent up to the first directory that holds `.git` (the root of the
//! repository or of the worktree). Where no parent holds `.git`, only the
//! current directory counts: a file in `/tmp` or another shared parent is
//! never the file of a project below it. A file that is a symbolic link is
//! refused.
//!
//! The base is the directory of the file. Each `box.mounts` path opens
//! under the base, and each `box.siblings` name opens under the parent of
//! the base, with `pod_beneath::open_under_base`
//! (`openat2(RESOLVE_BENEATH | RESOLVE_NO_SYMLINKS)`): a `..` or a
//! symbolic link on the way is a refusal, so no mount leaves the
//! repository or the parent of its siblings. The bind itself opens the
//! path again under the same base where the rung takes
//! `--podvm-volume-base` (the namespace rung, `run -d` of the host route).

use std::fs::OpenOptions;
use std::os::fd::{FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

use pod_beneath::Refusal;

use super::config::{self, Repo, FILE, MOST};

/// A `.podvm.toml` read, checked and placed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loaded {
    /// The path of the file.
    pub file: String,
    pub repo: Repo,
    /// Each host path to bind at the same path, after the directory of
    /// the box.
    pub mounts: Vec<String>,
    /// The base of `--podvm-volume-base`, where `mounts` is not empty.
    pub base: Option<String>,
}

/// The `.podvm.toml` of the canonical directory `dir`, or `None`.
pub fn find(dir: &Path) -> Option<PathBuf> {
    let root = dir
        .ancestors()
        .find(|d| std::fs::symlink_metadata(d.join(".git")).is_ok());
    let candidates: Vec<&Path> = match root {
        Some(r) => dir.ancestors().take_while(|d| *d != r).chain([r]).collect(),
        None => vec![dir],
    };
    candidates
        .into_iter()
        .map(|d| d.join(FILE))
        .find(|f| std::fs::symlink_metadata(f).is_ok())
}

/// The bytes of the file at `path`: no link followed, no wait at the open
/// (a FIFO is refused), a regular file of at most [`MOST`] bytes.
pub fn read(path: &Path) -> Result<Vec<u8>, String> {
    use podvm_probe::sys::{O_NOFOLLOW, O_NONBLOCK};
    let f = OpenOptions::new()
        .read(true)
        .custom_flags((O_NOFOLLOW | O_NONBLOCK) as i32)
        .open(path)
        .map_err(|e| {
            // ELOOP: the last name is a link (O_NOFOLLOW).
            if std::fs::symlink_metadata(path).is_ok_and(|m| m.file_type().is_symlink()) {
                "the file is a symbolic link; podvm reads no link of a repository".to_string()
            } else {
                e.to_string()
            }
        })?;
    let meta = f.metadata().map_err(|e| e.to_string())?;
    if !meta.is_file() {
        return Err("the file is not a regular file".into());
    }
    pod_core::files::read_up_to(&f, &meta, MOST).map_err(|e| match e.kind() {
        std::io::ErrorKind::FileTooLarge => format!("the file holds more than {MOST} bytes"),
        _ => e.to_string(),
    })
}

/// Find, read, check and place the `.podvm.toml` of the canonical
/// directory `dir`. `Ok(None)` where there is none. `Err` is one line
/// that names the file.
pub fn load(dir: &Path) -> Result<Option<Loaded>, String> {
    let Some(path) = find(dir) else {
        return Ok(None);
    };
    let shown = path.display().to_string();
    let named = |e: String| format!("{shown}: {e}");
    let repo = config::parse(&read(&path).map_err(named)?).map_err(named)?;
    let base = path.parent().unwrap_or(Path::new("/"));
    let (mounts, base) = place(base, &repo).map_err(named)?;
    Ok(Some(Loaded {
        file: shown,
        repo,
        mounts,
        base,
    }))
}

/// The host path of each mount and sibling of `repo`, under the canonical
/// directory `base` of the file, and the base of the binds. A sibling that
/// is not there is left out with one line on stderr.
pub fn place(base: &Path, repo: &Repo) -> Result<(Vec<String>, Option<String>), String> {
    let mut out = Vec::new();
    if !repo.mounts.is_empty()
        && let Some(why) = super::name::refusal(base)
    {
        return Err(format!("`box.mounts`: {why}"));
    }
    for m in &repo.mounts {
        let host = if m == "." {
            base.to_path_buf()
        } else {
            base.join(m)
        };
        match open(base, &host) {
            Ok(()) => out.push(text(&host)?),
            Err(r) => return Err(refused("box.mounts", m, base, r)),
        }
    }
    let mut vol_base = base;
    if !repo.siblings.is_empty() {
        let parent = match base.parent() {
            Some(p) if p != Path::new("/") => p,
            _ => {
                return Err(format!(
                    "`box.siblings`: the repository {} has no parent that can hold \
                     siblings (/ is not one)",
                    base.display()
                ));
            }
        };
        vol_base = parent;
        for s in &repo.siblings {
            let host = parent.join(s);
            match open(parent, &host) {
                Ok(()) => out.push(text(&host)?),
                Err(Refusal::Open(2)) => eprintln!(
                    "podvm box: the sibling {} is not there; the box does not mount it",
                    host.display()
                ),
                Err(r) => return Err(refused("box.siblings", s, parent, r)),
            }
        }
    }
    for m in &out {
        if let Some(why) = super::name::refusal(Path::new(m)) {
            return Err(why.replacen("the directory", "the mount", 1));
        }
    }
    out.sort();
    out.dedup();
    let vol_base = (!out.is_empty()).then(|| text(vol_base)).transpose()?;
    Ok((out, vol_base))
}

/// Open `host` under `base` with no link and no `..` above the base, and
/// close it.
fn open(base: &Path, host: &Path) -> Result<(), Refusal> {
    let mut buf = [0u8; 4096];
    let fd = pod_beneath::open_under_base(
        &pod_beneath::Libc,
        base.as_os_str().as_bytes(),
        host.as_os_str().as_bytes(),
        pod_beneath::O_PATH,
        &mut buf,
    )?;
    // SAFETY: `open_under_base` gave this descriptor, and only this value
    // closes it.
    drop(unsafe { OwnedFd::from_raw_fd(fd) });
    Ok(())
}

fn text(p: &Path) -> Result<String, String> {
    p.to_str()
        .map(str::to_string)
        .ok_or_else(|| format!("the path {} is not UTF-8", p.display()))
}

/// The line of a path of the file that does not open under its base.
fn refused(key: &str, entry: &str, base: &Path, r: Refusal) -> String {
    let why = match r {
        Refusal::Link => "holds a symbolic link".to_string(),
        Refusal::DotDot | Refusal::NotUnderBase => "leaves".to_string(),
        Refusal::Open(2) => "is not there".to_string(),
        other => format!("does not open ({other})"),
    };
    format!(
        "`{key}` entry {entry:?} is refused: its path {why} under {}, and a mount of the \
         file stays under the repository or the parent of its siblings",
        base.display()
    )
}
