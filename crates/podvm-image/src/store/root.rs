//! Where the store lives (TODO/cli.md T-2180, QA-B42-18): the variables,
//! then the home of the user database, then the probe's choice with one
//! line that names it.

use std::path::PathBuf;

use super::Store;
use crate::error::{Error, Result};

/// The most bytes of `/etc/passwd` that podvm reads, as pod-core's reader
/// of the home.
const PASSWD_MOST: u64 = 16 << 20;

/// The home of `uid`'s entry in `/etc/passwd`, when it is absolute: a file
/// that is missing or unreadable, or that has no such entry, gives none.
/// The parse is pod-core's (`passwd_home`).
fn passwd_home(uid: u32) -> Option<PathBuf> {
    use std::io::Read;
    let mut bytes = Vec::new();
    std::fs::File::open("/etc/passwd")
        .ok()?
        .take(PASSWD_MOST)
        .read_to_end(&mut bytes)
        .ok()?;
    pod_core::files::passwd_home(&String::from_utf8_lossy(&bytes), uid)
}

/// Print the line of a store that the probe chose once in a process.
fn fallback_note(line: &str) {
    static SAID: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if !SAID.swap(true, std::sync::atomic::Ordering::Relaxed) {
        eprintln!("{line}");
    }
}

impl Store {
    /// Where the store lives, and why.
    ///
    /// ⚠ `$PODVM_STORE` first, then the XDG data directory, then `$HOME`.
    /// Deliberately **not** `$TMPDIR`: on the runtime podvm targets `/tmp` is
    /// 64 MiB, which almost no image fits in, and `env::temp_dir()` with no
    /// space check is the shipped default this project read in the corpus at
    /// `references/VHSgunzo__memfd-exec/tree/src/executable.rs:580-584`.
    /// Where none of the three is set, `fallback` is consulted; the caller
    /// supplies the probe's write allowlist, ranked by free space (T-0203).
    ///
    /// TODO/cli.md T-2180 (QA-B42-18): where `$HOME` is unset (or empty or
    /// relative), the home of the effective uid's entry in `/etc/passwd`
    /// gives the store of a login, `HOME/.local/share/podvm`, as Rust's
    /// `home_dir` and the C library give the home. Only a uid with no such
    /// home goes to `fallback`, and then one line names the store.
    pub fn default_root(fallback: impl FnOnce() -> Option<String>) -> Result<PathBuf> {
        let (root, note) = Self::root_from(
            &|k| std::env::var_os(k),
            &passwd_home,
            pod_core::files::euid(),
            fallback,
        )?;
        if let Some(line) = note {
            fallback_note(&line);
        }
        Ok(root)
    }

    /// [`Store::default_root`] with its inputs as arguments: the variables
    /// (`env`), the home of a uid in the user database (`home_of`), the
    /// effective uid and the probe's choice. It gives the root, and the
    /// line that names it where the probe chose it.
    pub fn root_from(
        env: &dyn Fn(&str) -> Option<std::ffi::OsString>,
        home_of: &dyn Fn(u32) -> Option<PathBuf>,
        uid: u32,
        fallback: impl FnOnce() -> Option<String>,
    ) -> Result<(PathBuf, Option<String>)> {
        if let Some(p) = Self::configured_root(env) {
            return Ok((p, None));
        }
        if let Some(home) = home_of(uid).filter(|h| h.is_absolute()) {
            return Ok((home.join(".local/share/podvm"), None));
        }
        match fallback() {
            Some(p) => {
                let root = PathBuf::from(p).join("podvm");
                let line = format!(
                    "podvm: $PODVM_STORE, $XDG_DATA_HOME and $HOME are unset or relative, \
                     and uid {uid} has no home in /etc/passwd: the store is {} \
                     (set PODVM_STORE to choose it)",
                    root.display()
                );
                Ok((root, Some(line)))
            }
            None => Err(Error::Store(format!(
                "no store directory: $PODVM_STORE, $XDG_DATA_HOME and $HOME are \
                 all unset or relative, uid {uid} has no home in /etc/passwd, and \
                 no probed writable path could hold one. Set $PODVM_STORE to a \
                 directory podvm may write"
            ))),
        }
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
}
