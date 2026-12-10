//! `--disk SRC:GUEST[:ro]`: the persistent data disks of the machine
//! tier, TODO/machine.md T-2110 (PodUtils/podvm#712, requirement 1).
//!
//! A data disk is a sparse file with an ext4 file system that
//! `podvm disk create` writes with no tool of the host
//! (`pod_guest::ext4::write_empty`, [`crate::disks`]). SRC is the NAME of
//! a disk in the store (`disks/NAME.img` under the root of the store) or
//! the path of a disk file (a SRC with a `/`). The run gives each disk to
//! the guest as a virtio disk with the serial `podvm-dataN`, and writes the
//! plan of the mounts into the initramfs ([`PLAN`]). `podvm guest-root`
//! reads the plan after the root of the guest is up and before it execs
//! the init of the run or the init of the image (systemd as PID 1): it
//! finds each disk by its serial (not by the order of the probe) and
//! mounts it at GUEST. A disk that does not mount ends the run with 125
//! and the reason, before the command.
//!
//! Before the boot, the host checks each disk: a regular file (not a
//! link) of the caller that others cannot write, with the ext4 magic, and,
//! for a writable disk, the free space of the host for each block of the
//! disk that is not on the host yet. The run holds a lock of each disk
//! file until its emulator ends: an exclusive lock for a writable disk and
//! a shared lock for `:ro`. So a second run that attaches a disk that a
//! run writes, or writes a disk that a run reads, is refused with one
//! line, and `podvm disk rm` refuses a disk in use.
//!
//! A disk of `:ro` is a snapshot of the emulator (`snapshot=on`): the
//! guest mounts it read-only, so a write gets EROFS, and the file of the
//! host does not change. The journal of a disk that an earlier guest did
//! not unmount replays into the snapshot, not into the file.
//!
//! The data disks need the root of the guest on the disk of its image
//! (T-1994): `podvm guest-root` mounts them, and it loads the drivers of
//! ext4 and of the virtio disk for that root.

#[cfg(test)]
mod tests;

use std::os::unix::fs::{FileExt, MetadataExt};
use std::path::{Path, PathBuf};

use pod_core::lock::{FileLock, Mode};

/// The plan of the mounts in the initramfs: one line `SERIAL ro|rw GUEST`
/// for each disk.
pub const PLAN: &str = "/podvm/data-disks";
/// The directory of the disks of the store, under its root.
pub const STORE_DIR: &str = "disks";
/// The label of the ext4 file system of a disk of `podvm disk create`.
pub const LABEL: &str = "podvm-data";
/// The most data disks of one run.
pub const MAX: usize = 8;
/// The most bytes of the plan that the guest reads.
const PLAN_MAX: u64 = 64 << 10;
/// The ext4 magic, at byte 56 of the superblock at byte 1024.
const MAGIC_AT: u64 = 1024 + 56;
const MAGIC: [u8; 2] = [0x53, 0xef];

/// Where a disk is: a NAME of the store, or a host path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Src {
    Name(String),
    Path(PathBuf),
}

/// One `--disk SRC:GUEST[:ro]`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Spec {
    pub src: Src,
    pub guest: String,
    pub ro: bool,
}

/// The SRC of `--disk` and of `podvm disk create` and `rm`: a word with a
/// `/` is a host path; another word is the NAME of a disk of the store
/// (`[a-zA-Z0-9][a-zA-Z0-9_.-]*`, at most 64 bytes).
pub fn src_of(word: &str) -> Result<Src, String> {
    if word.contains('/') {
        if word.contains('\0') {
            return Err(format!("{word:?}: a path with a NUL byte"));
        }
        return Ok(Src::Path(PathBuf::from(word)));
    }
    if podvm_windows::machines::valid_name(word) {
        return Ok(Src::Name(word.to_string()));
    }
    Err(format!(
        "{word:?} is neither the NAME of a disk of the store ([a-zA-Z0-9][a-zA-Z0-9_.-]*, at \
         most 64 bytes) nor a path (a word with a /)"
    ))
}

/// Parse a value of `--disk`: `SRC:GUEST`, `SRC:GUEST:ro` or
/// `SRC:GUEST:rw`. GUEST is an absolute path that is not `/`, with no `.`
/// or `..` part, no `:` and no control byte.
pub fn parse(value: &str) -> Result<Spec, String> {
    let (rest, ro) = match value.rsplit_once(':') {
        Some((r, "ro")) => (r, true),
        Some((r, "rw")) => (r, false),
        _ => (value, false),
    };
    let Some((src, guest)) = rest.rsplit_once(':') else {
        return Err(format!("{value:?} is not SRC:GUEST[:ro]"));
    };
    if src.is_empty() {
        return Err(format!("{value:?} has no SRC"));
    }
    let bad_part = guest
        .split('/')
        .skip(1)
        .any(|p| p.is_empty() || p == "." || p == "..");
    if !guest.starts_with('/') || guest == "/" || bad_part {
        return Err(format!(
            "the guest path {guest:?} is not an absolute path under / with no empty, . or .. part"
        ));
    }
    if guest.bytes().any(|b| b.is_ascii_control()) || guest.len() > 1024 {
        return Err(format!(
            "the guest path {guest:?} has a control byte or more than 1024 bytes"
        ));
    }
    Ok(Spec {
        src: src_of(src)?,
        guest: guest.to_string(),
        ro,
    })
}

/// The file of a disk: `STORE/disks/NAME.img`, or the host path (a
/// relative path from the working directory).
pub fn file_of(store_root: &Path, src: &Src) -> PathBuf {
    match src {
        Src::Name(n) => store_root.join(STORE_DIR).join(format!("{n}.img")),
        Src::Path(p) if p.is_relative() => std::env::current_dir()
            .map(|d| d.join(p))
            .unwrap_or_else(|_| p.clone()),
        Src::Path(p) => p.clone(),
    }
}

/// The word of a disk in a line: `NAME` or the path.
pub fn shown(src: &Src) -> String {
    match src {
        Src::Name(n) => n.clone(),
        Src::Path(p) => p.display().to_string(),
    }
}

unsafe extern "C" {
    fn geteuid() -> u32;
}

/// The caller's effective user.
pub fn euid() -> u32 {
    // SAFETY: geteuid(2) takes no argument and cannot fail.
    unsafe { geteuid() }
}

/// Why the open file `f` of a disk is not a disk that podvm attaches, or
/// `None`. `euid` is the caller.
pub fn check_file(f: &std::fs::File, euid: u32) -> Option<String> {
    let md = match f.metadata() {
        Ok(m) => m,
        Err(e) => return Some(format!("its metadata: {e}")),
    };
    if !md.file_type().is_file() {
        return Some("it is not a regular file".to_string());
    }
    if md.uid() != euid {
        return Some(format!(
            "its owner is the uid {}, and the caller is the uid {euid}",
            md.uid()
        ));
    }
    if md.mode() & 0o022 != 0 {
        return Some(format!(
            "its mode {:o} lets other users write it",
            md.mode() & 0o7777
        ));
    }
    if md.len() < pod_guest::ext4::MIN_BYTES {
        return Some(format!(
            "it has {} bytes, and an ext4 disk of podvm has at least {}",
            md.len(),
            pod_guest::ext4::MIN_BYTES
        ));
    }
    let mut magic = [0u8; 2];
    match f.read_exact_at(&mut magic, MAGIC_AT) {
        Ok(()) if magic == MAGIC => None,
        Ok(()) => Some("it has no ext4 file system (no ext4 magic)".to_string()),
        Err(e) => Some(format!("a read of its superblock: {e}")),
    }
}

/// The lock of a disk file for a run: exclusive to write, shared to read.
/// `Ok(None)` where another run holds a lock that excludes it.
pub fn lock(file: &Path, ro: bool) -> Result<Option<FileLock>, String> {
    let mode = if ro { Mode::Shared } else { Mode::Exclusive };
    FileLock::try_lock_existing(file, mode).map_err(|e| e.to_string())
}

/// The disks of a run, held until the emulator ends: the locks, the
/// arguments of the emulator and the plan of the mounts.
#[derive(Default)]
pub struct Attached {
    _locks: Vec<FileLock>,
    pub argv: Vec<String>,
    pub plan: String,
}

impl Attached {
    /// The archive that adds [`PLAN`] to the initrd; none with no disk.
    pub fn archive(&self) -> std::io::Result<Vec<u8>> {
        if self.plan.is_empty() {
            return Ok(Vec::new());
        }
        let mut w = super::cpio::Newc::new(Vec::new());
        w.entry("podvm", super::cpio::DIR | 0o755, &[], (0, 0))?;
        let name = PLAN.trim_start_matches('/');
        w.entry(name, super::cpio::REG | 0o644, self.plan.as_bytes(), (0, 0))?;
        w.finish()
    }
}

/// The serial of the disk `i` of a run.
pub fn serial(i: usize) -> String {
    format!("podvm-data{i}")
}

/// The emulator's arguments of the disk `i` at `file`. A write error of
/// the host goes to the guest (`werror=report`), as for the sized disk. A
/// disk of `:ro` is a snapshot: the host file does not change.
pub fn argv(i: usize, file: &Path, ro: bool) -> Vec<String> {
    let f = file.display().to_string().replace(',', ",,");
    let mode = if ro { "snapshot=on" } else { "cache=writeback" };
    vec![
        "-drive".to_string(),
        format!("if=none,id=podvmdata{i},format=raw,file={f},{mode},werror=report,rerror=report"),
        "-device".to_string(),
        format!("virtio-blk-pci,drive=podvmdata{i},serial={}", serial(i)),
    ]
}

/// The line of the plan of the disk `i`.
pub fn plan_line(i: usize, s: &Spec) -> String {
    format!(
        "{} {} {}\n",
        serial(i),
        if s.ro { "ro" } else { "rw" },
        s.guest
    )
}

/// Why the specs of a run do not go together, or `None`: two disks at one
/// guest path, or more than [`MAX`] disks.
pub fn clash(specs: &[Spec]) -> Option<String> {
    if specs.len() > MAX {
        return Some(format!(
            "{} disks, and a run takes at most {MAX}",
            specs.len()
        ));
    }
    for (i, a) in specs.iter().enumerate() {
        if specs[..i].iter().any(|b| b.guest == a.guest) {
            return Some(format!("two disks at the guest path {}", a.guest));
        }
    }
    None
}

/// Check, lock and give each disk of `specs` to the guest. `root_disk`:
/// the root of the guest is the disk of its image. Each `Err` is one line.
pub fn attach(store_root: &Path, specs: &[Spec], root_disk: bool) -> Result<Attached, String> {
    let refuse = |why: String| format!("--disk: {why} (TODO/machine.md T-2110)");
    if specs.is_empty() {
        return Ok(Attached::default());
    }
    if !root_disk {
        return Err(refuse(
            "a data disk needs the root of the guest on the disk of its image, and this run \
             keeps its root in the initramfs (--podvm-engine, PODVM_MACHINE_ROOT=initramfs, a \
             guest of another architecture, or a kernel with no ext4 and no virtio disk)"
                .to_string(),
        ));
    }
    if let Some(why) = clash(specs) {
        return Err(refuse(why));
    }
    let mut a = Attached::default();
    let mut seen: Vec<PathBuf> = Vec::new();
    for (i, s) in specs.iter().enumerate() {
        let file = file_of(store_root, &s.src);
        let name = shown(&s.src);
        let what = |why: String| refuse(format!("the disk {name} ({}): {why}", file.display()));
        // One file twice: its second lock would read as another run.
        let real = std::fs::canonicalize(&file).unwrap_or_else(|_| file.clone());
        if seen.contains(&real) {
            return Err(what("the run names it twice".to_string()));
        }
        seen.push(real);
        let held = match lock(&file, s.ro) {
            Ok(Some(l)) => l,
            Ok(None) => {
                return Err(what(
                    "another run uses it: a disk has one writer, or readers with :ro only"
                        .to_string(),
                ))
            }
            Err(_) if matches!(s.src, Src::Name(_)) && !file.exists() => {
                return Err(what(format!(
                    "the store has no such disk; make it with podvm disk create {name} --size N"
                )))
            }
            Err(e) => return Err(what(e)),
        };
        if let Some(why) = check_file(held.file(), euid()) {
            return Err(what(why));
        }
        let md = held.file().metadata().map_err(|e| what(e.to_string()))?;
        if !s.ro {
            // Each block of the disk that is not on the host yet needs a
            // block of the host: a write past the free space is EIO.
            let need = md.len().saturating_sub(md.blocks() * 512);
            let dir = file.parent().unwrap_or(Path::new("/"));
            crate::assets::space_floor(dir, "the data disk", need).map_err(what)?;
        }
        a.argv.extend(argv(i, &file, s.ro));
        a.plan.push_str(&plan_line(i, s));
        a._locks.push(held);
    }
    Ok(a)
}

/// One line of the plan: the serial, read-only or not, and the guest path.
pub fn parse_plan_line(line: &str) -> Option<(&str, bool, &str)> {
    let mut it = line.splitn(3, ' ');
    let serial = it.next().filter(|s| s.starts_with("podvm-data"))?;
    let ro = match it.next()? {
        "ro" => true,
        "rw" => false,
        _ => return None,
    };
    let guest = it.next().filter(|g| g.starts_with('/') && *g != "/")?;
    Some((serial, ro, guest))
}

/// In the guest, after its root is up: mount each disk of [`PLAN`]. No
/// plan is no disk.
pub fn mount_plan() -> Result<(), String> {
    use std::io::Read;
    let f = match std::fs::File::open(PLAN) {
        Ok(f) => f,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(format!("{PLAN}: {e}")),
    };
    let mut text = String::new();
    f.take(PLAN_MAX)
        .read_to_string(&mut text)
        .map_err(|e| format!("{PLAN}: {e}"))?;
    for line in text.lines() {
        let (serial, ro, guest) =
            parse_plan_line(line).ok_or_else(|| format!("{PLAN}: the line {line:?}"))?;
        super::disk::mount_data(serial, ro, guest)
            .map_err(|e| format!("the disk {serial} at {guest}: {e}"))?;
    }
    Ok(())
}
