//! Where the store lives (TODO/cli.md T-2180, QA-B42-18): the variables,
//! then the home of the user database. With neither, one error names the
//! cause (TODO/cli.md T-2251, QA-B43-01).

use std::path::PathBuf;

use super::Store;
use crate::error::{Error, Result};

/// The most bytes of `/etc/passwd` that podvm reads, as pod-core's reader
/// of the home.
const PASSWD_MOST: u64 = 16 << 20;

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
        Self::root_from(&|k| std::env::var_os(k), &passwd_home, caller_uid())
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
}
