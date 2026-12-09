//! Where the store lives (TODO/cli.md T-2180, QA-B42-18): the variables,
//! then the home of the user database. With neither, one error names the
//! cause (TODO/cli.md T-2251, QA-B43-01).

use std::path::{Path, PathBuf};

use super::Store;
use crate::error::{Error, Result};

/// The words of the refusal where no variable and no entry of the user
/// database gives a store (TODO/cli.md T-2251).
pub fn no_home_line(uid: u32) -> String {
    format!(
        "HOME is unset, empty or relative, and uid {uid} has no home in \
         /etc/passwd; set HOME to an absolute path, or PODVM_STORE (or --store) to the \
         directory of the store"
    )
}

/// The uid of the caller, as `getuid()` gives it in the user namespace
/// where podvm started, pinned by [`pin_caller_uid`]; `u32::MAX` is not
/// pinned.
static CALLER_UID: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(u32::MAX);

unsafe extern "C" {
    fn getuid() -> u32;
}

/// Pin the uid whose entry in `/etc/passwd` gives the store: the real uid
/// of the caller in its own user namespace, as `id` shows it.
///
/// ⛔ TODO/cli.md T-2260 (QA-B44-01): call it in `main` before podvm enters
/// a user namespace of its own (`run`, `probe`), where the caller is uid 0
/// and the home of uid 0 is not the home of the caller (T-2251). Before,
/// podvm read the uid outside through `/proc/self/uid_map`; in a container
/// of incus (the map `0 1065536 65536`) that map gives the uid of the host
/// (1066536 for uid 1000), which has no entry in the `/etc/passwd` of the
/// container. A fork keeps the pinned value.
pub fn pin_caller_uid() {
    // SAFETY: getuid has no preconditions and cannot fail.
    let uid = unsafe { getuid() };
    let _ = CALLER_UID.compare_exchange(
        u32::MAX,
        uid,
        std::sync::atomic::Ordering::Relaxed,
        std::sync::atomic::Ordering::Relaxed,
    );
}

/// The pinned uid of the caller, else `getuid()` now.
fn caller_uid() -> u32 {
    match CALLER_UID.load(std::sync::atomic::Ordering::Relaxed) {
        // SAFETY: getuid has no preconditions and cannot fail.
        u32::MAX => unsafe { getuid() },
        uid => uid,
    }
}

impl Store {
    /// Where the store lives.
    ///
    /// ⚠ `$PODVM_STORE` first, then the XDG data directory, then `$HOME`.
    /// Deliberately **not** `$TMPDIR`: on the runtime podvm targets `/tmp` is
    /// 64 MiB, which almost no image fits in, and `env::temp_dir()` with no
    /// space check is the shipped default this project read in the corpus at
    /// `references/VHSgunzo__memfd-exec/tree/src/executable.rs:580-584`.
    ///
    /// TODO/cli.md T-2180 (QA-B42-18): where `$HOME` is unset (or empty or
    /// relative), the home of the caller's uid's entry in `/etc/passwd`
    /// gives the store of a login, `HOME/.local/share/podvm`, as Rust's
    /// `home_dir` and the C library give the home.
    ///
    /// ⛔ TODO/cli.md T-2251 (QA-B43-01): a uid with no such home gets one
    /// error that names the cause, and no probe. Before, the probe chose a
    /// root, and the probe asked for the store copy of QEMU, which asked
    /// for this root again: the recursion ended at the guard page of the
    /// stack (exit 139, no line).
    pub fn default_root() -> Result<PathBuf> {
        Self::root_from(
            &|k| std::env::var_os(k),
            &pod_core::files::entry_home,
            caller_uid(),
        )
    }

    /// [`Store::default_root`] with its inputs as arguments: the variables
    /// (`env`), the home of a uid in the user database (`home_of`) and the
    /// uid of the caller. A pure function: it reads no file and runs no probe.
    pub fn root_from(
        env: &dyn Fn(&str) -> Option<std::ffi::OsString>,
        home_of: &dyn Fn(u32) -> Option<PathBuf>,
        uid: u32,
    ) -> Result<PathBuf> {
        if let Some(p) = Self::configured_root(env) {
            return Ok(p);
        }
        if let Some(home) = home_of(uid).filter(|h| h.is_absolute()) {
            return Ok(home.join(".local/share/podvm"));
        }
        Err(Error::Store(no_home_line(uid)))
    }

    /// The root that the variables of `env` give: `PODVM_STORE`, then
    /// `XDG_DATA_HOME/podvm`, then `HOME/.local/share/podvm`; `None` where
    /// each is unset, empty or relative. The machine tier puts its files
    /// under this root too (TODO/cli.md T-2100, OR-B41-02).
    pub fn configured_root(env: &dyn Fn(&str) -> Option<std::ffi::OsString>) -> Option<PathBuf> {
        if let Some(p) = env("PODVM_STORE").filter(|p| !p.is_empty()) {
            return Some(PathBuf::from(p));
        }
        [("XDG_DATA_HOME", "podvm"), ("HOME", ".local/share/podvm")]
            .into_iter()
            .find_map(|(var, suffix)| {
                let base = PathBuf::from(env(var)?);
                base.is_absolute().then(|| base.join(suffix))
            })
    }

    /// TODO/cli.md T-2289 (PodUtils/podvm#802): where the root of `env`
    /// comes from: `env` (`PODVM_STORE`), `xdg` (`XDG_DATA_HOME`) or `home`
    /// (`HOME`, or the user database where `HOME` is unusable). The word
    /// `--store` is the caller's, which sets `PODVM_STORE` first.
    pub fn source_from(env: &dyn Fn(&str) -> Option<std::ffi::OsString>) -> &'static str {
        if env("PODVM_STORE").is_some_and(|p| !p.is_empty()) {
            "env"
        } else if env("XDG_DATA_HOME").is_some_and(|p| std::path::Path::new(&p).is_absolute()) {
            "xdg"
        } else {
            "home"
        }
    }

    /// TODO/cli.md T-2289 (PodUtils/podvm#802): the other roots that a
    /// caller can name without knowing them, for a line that says where a
    /// container is. With `PODVM_STORE` set, the root that the other
    /// variables give; with `XDG_DATA_HOME` set, the root under `HOME`; and
    /// each root in `noted`, the index of the stores where a run was made
    /// ([`Store::note_root`]).
    /// `own` says whether the caller owns a directory: only an existing
    /// directory of the caller is returned, so that no hint reads or names
    /// the store of another user. The root `current` is not returned.
    pub fn other_roots_from(
        env: &dyn Fn(&str) -> Option<std::ffi::OsString>,
        home_of: &dyn Fn(u32) -> Option<PathBuf>,
        uid: u32,
        current: &Path,
        noted: &[PathBuf],
        own: &dyn Fn(&Path) -> bool,
    ) -> Vec<PathBuf> {
        let without = |hide: &'static [&'static str]| {
            Self::root_from(
                &|k| if hide.contains(&k) { None } else { env(k) },
                home_of,
                uid,
            )
            .ok()
        };
        let mut out: Vec<PathBuf> = Vec::new();
        for r in [
            without(&["PODVM_STORE"]),
            without(&["PODVM_STORE", "XDG_DATA_HOME"]),
        ]
        .into_iter()
        .flatten()
        .chain(noted.iter().cloned())
        {
            if r != current && !out.contains(&r) && own(&r) {
                out.push(r);
            }
        }
        out
    }

    /// [`Store::other_roots_from`] with the variables, the user database and
    /// the uid of this process. A directory counts as the caller's where it
    /// is a real directory (not a link) of the caller's uid.
    pub fn other_roots(current: &Path) -> Vec<PathBuf> {
        use std::os::unix::fs::MetadataExt;
        let uid = caller_uid();
        Self::other_roots_from(
            &|k| std::env::var_os(k),
            &pod_core::files::entry_home,
            uid,
            current,
            &Self::noted_roots(),
            &|p| {
                std::fs::symlink_metadata(p)
                    .map(|m| m.is_dir() && m.uid() == uid)
                    .unwrap_or(false)
            },
        )
    }

    /// The directory of the index of stores: `XDG_STATE_HOME/podvm/stores`,
    /// else `HOME/.local/state/podvm/stores`. TODO/cli.md T-2289.
    fn index_dir(
        env: &dyn Fn(&str) -> Option<std::ffi::OsString>,
        home_of: &dyn Fn(u32) -> Option<PathBuf>,
        uid: u32,
    ) -> Option<PathBuf> {
        let abs = |k: &str| env(k).map(PathBuf::from).filter(|p| p.is_absolute());
        let base = abs("XDG_STATE_HOME").or_else(|| {
            abs("HOME")
                .or_else(|| home_of(uid).filter(|h| h.is_absolute()))
                .map(|h| h.join(".local/state"))
        })?;
        Some(base.join("podvm/stores"))
    }

    /// Note `root` in the index of stores of the caller, so that a verb of
    /// a shell with other variables can say where a run is. One file for
    /// each root, named by a hash of the path; a new file is written under
    /// a unique name and renamed, so that no lock is needed and two
    /// writers leave one whole file. The index is the caller's own
    /// directory (mode 0700). Best effort: a failure is returned, and the
    /// caller ignores it (a read-only home is not an error of a run).
    pub fn note_root(root: &Path) -> std::io::Result<()> {
        use std::io::Write;
        use std::os::unix::fs::DirBuilderExt;
        let uid = caller_uid();
        let dir = Self::index_dir(&|k| std::env::var_os(k), &pod_core::files::entry_home, uid)
            .ok_or_else(|| std::io::Error::other("no home for the index of stores"))?;
        let bytes = std::os::unix::ffi::OsStrExt::as_bytes(root.as_os_str());
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for b in bytes {
            h = (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
        }
        let file = dir.join(format!("{h:016x}"));
        if std::fs::read(&file).is_ok_and(|have| have == bytes) {
            return Ok(());
        }
        std::fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&dir)?;
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos());
        let tmp = dir.join(format!("{h:016x}.{}-{nanos:x}.tmp", std::process::id()));
        let mut f = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)?;
        f.write_all(bytes)?;
        drop(f);
        std::fs::rename(&tmp, &file).inspect_err(|_| {
            let _ = std::fs::remove_file(&tmp);
        })
    }

    /// The roots of the index of stores of the caller ([`Store::note_root`]):
    /// each regular file of the caller's own, at most 4096 bytes, that holds
    /// an absolute path. A stale root is returned too; the caller checks it.
    pub fn noted_roots_now() -> Vec<PathBuf> {
        Self::noted_roots()
    }

    fn noted_roots() -> Vec<PathBuf> {
        use std::os::unix::ffi::OsStringExt;
        use std::os::unix::fs::MetadataExt;
        let uid = caller_uid();
        let Some(dir) =
            Self::index_dir(&|k| std::env::var_os(k), &pod_core::files::entry_home, uid)
        else {
            return Vec::new();
        };
        let Ok(rd) = std::fs::read_dir(&dir) else {
            return Vec::new();
        };
        let mut out: Vec<PathBuf> = rd
            .flatten()
            .filter(|e| {
                e.file_name()
                    .as_encoded_bytes()
                    .iter()
                    .all(u8::is_ascii_hexdigit)
            })
            .filter_map(|e| {
                let m = std::fs::symlink_metadata(e.path()).ok()?;
                if !m.is_file() || m.uid() != uid || m.len() > 4096 {
                    return None;
                }
                let p = PathBuf::from(std::ffi::OsString::from_vec(std::fs::read(e.path()).ok()?));
                p.is_absolute().then_some(p)
            })
            .collect();
        out.sort();
        out
    }
}
