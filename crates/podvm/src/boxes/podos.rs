//! TODO/cli.md T-2308: the agent-box image of the pinned podos release,
//! the default image of a box.
//!
//! A box that takes the image [`IMAGE`] calls [`ready`] before `run -d`.
//! The store loads the OCI archive of the set once: a file
//! `podos-set/loaded-DIGEST` (DIGEST: the digest of the set,
//! [`Set::digest`]) holds the manifest digest of the load, and a later box
//! whose store still has [`IMAGE`] at that manifest loads nothing and
//! dials nothing.
//!
//! The online route: each file of the set goes to
//! `podos-set/RELEASE/ASSET` with `pod_guest::fetch::store` (a lock, a
//! resume by `Range`, a bound of the length, the SHA-256 before the name),
//! the directory is checked as a bundle ([`podos_check::check`]), the
//! archive is loaded with the code of `podvm load`
//! (`podvm_image::layout::load`), and the directory goes.
//!
//! The offline route: `--bundle DIR` is a directory with the files of the
//! set. podvm checks each file against its pin and dials nothing.
//!
//! Each failure is one line; the caller exits 125.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;
use std::time::Duration;

use pod_guest::fetch::Ceiling;

use super::podos_check::{self, Member, Set};
use crate::machine::guest::kernel_podos::{self, Fetch};

/// The name of the agent-box image: the member
/// `org.opencontainers.image.ref.name` of `index.json` of the pinned OCI
/// archive (read 2026-12-10, `podos-20261208-22f8048`). [`ready`] checks
/// that the store has this name at the manifest that the load gave.
pub const IMAGE: &str = "agent-box:debian13";

/// The directory of the set in the store.
const DIR: &str = "podos-set";

/// The longest wait for the fetch or the load of another podvm.
const LOCK_WAIT: Duration = Duration::from_secs(600);

/// `--bundle DIR` of this call (one process, one bundle).
static BUNDLE: OnceLock<PathBuf> = OnceLock::new();

/// Give the bundle of this call.
pub fn set_bundle(dir: PathBuf) {
    let _ = BUNDLE.set(dir);
}

/// The marker of the load of the set `digest`.
fn marker(base: &Path, digest: &str) -> PathBuf {
    base.join(format!("loaded-{digest}"))
}

/// True where the marker names a manifest and the store has [`IMAGE`] at
/// that manifest.
fn loaded(store: &podvm_image::Store, marker: &Path) -> bool {
    let Ok(text) = pod_core::files::read_private_up_to(marker, 256) else {
        return false;
    };
    store
        .find_one(IMAGE)
        .is_ok_and(|r| r.manifest_digest == text.trim())
}

/// Make the image [`IMAGE`] of the pinned set ready in `store`.
pub fn ready(store: &podvm_image::Store) -> Result<(), String> {
    let set = Set::pinned()?;
    let digest = set.digest();
    let base = store.root().join(DIR);
    mkdir(&base)?;
    let lock_path = base.join(".lock");
    let _lock = pod_core::lock::FileLock::lock_within(
        &lock_path,
        pod_core::lock::Mode::Exclusive,
        LOCK_WAIT,
    )
    .map_err(|e| format!("the lock {}: {e}", lock_path.display()))?;
    let mark = marker(&base, &digest);
    let have = loaded(store, &mark);
    if let Some(dir) = BUNDLE.get() {
        podos_check::check(dir, &set).map_err(|f| f.line())?;
        eprintln!(
            "podvm box: each file of the podos set {} in {} is its pin (SHA-256 and length; \
             set {})",
            set.release,
            dir.display(),
            digest.chars().take(16).collect::<String>()
        );
        return if have {
            Ok(())
        } else {
            load(store, &dir.join(&set.oci.asset), &mark, &set)
        };
    }
    if have {
        return Ok(());
    }
    let dir = base.join(&set.release);
    mkdir(&dir)?;
    for m in [&set.sums, &set.oci] {
        fetch(&dir, m, &set.release)?;
    }
    podos_check::check(&dir, &set).map_err(|f| f.line())?;
    load(store, &dir.join(&set.oci.asset), &mark, &set)?;
    // The store holds the image now: the archive goes.
    if let Err(e) = std::fs::remove_dir_all(&dir) {
        eprintln!(
            "podvm box: the fetched set {} did not go ({e}); remove it by hand",
            dir.display()
        );
    }
    Ok(())
}

/// A private directory of the store.
fn mkdir(d: &Path) -> Result<(), String> {
    use std::os::unix::fs::DirBuilderExt;
    std::fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(d)
        .map_err(|e| format!("{}: {e}", d.display()))
}

/// Fetch `m` to `dir/ASSET`, where a good file is not there yet.
fn fetch(dir: &Path, m: &Member, release: &str) -> Result<(), String> {
    match podos_check::check_file(dir, m) {
        Ok(()) => return Ok(()),
        Err(podos_check::Fault::Missing(_)) => {}
        Err(f) => {
            eprintln!("podvm box: {}; podvm fetches it again", f.line());
            let _ = std::fs::remove_file(dir.join(&m.asset));
        }
    }
    crate::assets::space_floor(dir, "the podos set of a box", 4 * m.bytes)?;
    let fsize = kernel_podos::fsize()?;
    eprintln!(
        "podvm box: podvm fetches {} of the podos release {release} ({} MiB, pinned by \
         SHA-256 and length) into {}",
        m.asset,
        m.bytes.div_ceil(1 << 20),
        dir.display()
    );
    let mut origin = crate::windows::origin::Http { url: m.url.clone() };
    let ceiling = Ceiling {
        max_bytes: m.bytes,
        fsize,
    };
    pod_guest::fetch::store(
        &mut origin,
        &dir.join(&m.asset),
        Some(&m.sha256),
        ceiling,
        crate::windows::origin::TRIES,
    )
    .map(drop)
    .map_err(|f| match kernel_podos::classify(&m.url, &f) {
        Fetch::Unreachable(l) => format!(
            "the podos release {release} could not be read ({l}); give --bundle DIR with the \
             files of the set, or --image IMAGE"
        ),
        Fetch::Refused(l) => l,
    })
}

/// Load the OCI archive `archive` (the code of `podvm load`) and write the
/// marker of the set.
fn load(store: &podvm_image::Store, archive: &Path, mark: &Path, set: &Set) -> Result<(), String> {
    let record = podvm_image::layout::load(store, archive, archive)
        .map_err(|e| format!("the load of {}: {e}", archive.display()))?;
    let named = store
        .find_one(IMAGE)
        .is_ok_and(|r| r.manifest_digest == record.manifest_digest);
    if !named {
        return Err(format!(
            "the archive {} of the podos release {} loaded as {}:{}, not as {IMAGE}",
            archive.display(),
            set.release,
            record.repository,
            record.tag.as_deref().unwrap_or("-")
        ));
    }
    pod_core::files::replace(
        mark,
        format!("{}\n", record.manifest_digest).as_bytes(),
        pod_core::files::Mode::Exact(0o600),
    )
    .map_err(|e| format!("{}: {e}", mark.display()))?;
    eprintln!(
        "podvm box: loaded the agent-box image {IMAGE} of the podos release {} ({})",
        set.release, record.manifest_digest
    );
    Ok(())
}
