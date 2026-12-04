//! `--storage-opt size=N` on the machine tier: a sized writable disk of
//! the guest, TODO/machine.md T-1968 (PodUtils/podrunner#296 ask 5).
//!
//! podvm makes a sparse file of N bytes in the directory of the run, writes
//! an empty ext4 file system into it with no tool of the host
//! (`pod_guest::ext4::write_empty`), and gives it to the guest as a virtio disk with the serial
//! [`SERIAL`]. In the guest, the init execs `podvm guest-disk` ([`guest`])
//! after its first mounts: it loads the modules of the pinned modloop,
//! mounts the disk, mounts an overlay with the root of the initramfs as the
//! lower layer and the disk as the upper layer, moves `/dev`, `/proc` and
//! `/sys` into it, makes it the root, and execs the rest of the init.
//! A write to the root of the guest and to its working directory then
//! lands on the disk, and a write past its size fails with ENOSPC.
//!
//! A `-v` volume is a 9p mount of a host directory over that root: the
//! disk does not bound it. The disk goes with the directory of the run.
//!
//! TODO/machine.md T-1994: the root disk of an image ([`root`]) is a
//! read-only ext4 of the image's tree ([`walk`], `pod_guest::ext4::image`),
//! built once for each digest. A guest of it boots `podvm guest-root`
//! from an initramfs of podvm's files only, with the same modules; the
//! upper layer of its root is the sized disk where the run has one.

mod guest;
pub mod root;

use std::path::{Path, PathBuf};

pub(crate) use guest::end_run;
#[cfg(test)]
pub(crate) use guest::end_with;
pub use guest::main as guest_main;
#[cfg(test)]
pub(crate) use guest::root_args;
pub use guest::root_main as guest_root_main;

/// The tree of the image at `rootfs` for a disk of it
/// (`pod_guest::ext4::tree`), with the owners, the modes and the
/// attributes of the sidecar `.meta.jsonl` beside it. With no sidecar,
/// each file is root's, with the mode of the tree. podvm reads the sidecar
/// as its incus tier does (`incus::image::intended`,
/// `incus::xattrs::unset_of`): a line that does not parse is passed over.
pub(crate) fn walk(rootfs: &Path) -> Result<pod_guest::ext4::tree::Tree, String> {
    let text = std::fs::read_to_string(rootfs.with_file_name(".meta.jsonl")).unwrap_or_default();
    let meant = pod_guest::ext4::tree::Meant {
        owners: crate::incus::image::intended(&text),
        unset: crate::incus::xattrs::unset_of(&text),
    };
    let mut tree = pod_guest::ext4::tree::Tree::walk(rootfs, &meant)
        .map_err(|e| format!("the root disk of {}: {e}", rootfs.display()))?;
    capabilities_of_the_tree_as_v2(&mut tree, &meant.unset);
    Ok(tree)
}

/// TODO/machine.md T-1999: an extraction in a user namespace (the
/// namespace rung) leaves `security.capability` on the tree as v3, with
/// the host uid of the namespace's root as its root id (1000 for the
/// user 1000). The kernel of a guest has no such namespace: it takes a v3
/// capability only where the root id is its own root (0), so `ping` of the
/// hosted snapshot ran with no `cap_net_raw`, while `getcap` (which hides
/// the root id) printed the capability. The value of the tree goes as v2,
/// as the incus tier writes it ([`crate::incus::xattrs::v2_of`]). A value
/// of the sidecar is the image's own bytes (the extraction could not set
/// it) and stays as the image has it. The walk of `pod_guest` keeps the
/// value of the tree; the change belongs in podcrates (rule 2a).
pub(crate) fn capabilities_of_the_tree_as_v2(
    tree: &mut pod_guest::ext4::tree::Tree,
    unset: &std::collections::HashMap<String, Vec<pod_guest::ext4::tree::Attr>>,
) {
    use pod_guest::ext4::tree::Kind;
    const CAP: &str = "security.capability";
    // The nodes with a capability of the sidecar, by each of their paths.
    let mut of_sidecar = std::collections::HashSet::new();
    let mut todo = vec![(0usize, String::new())];
    while let Some((n, rel)) = todo.pop() {
        if unset
            .get(&rel)
            .is_some_and(|a| a.iter().any(|(name, _)| name == CAP))
        {
            of_sidecar.insert(n);
        }
        if let Some(Kind::Dir(list)) = tree.nodes.get(n).map(|node| &node.kind) {
            for (name, child) in list {
                let name = String::from_utf8_lossy(name);
                let r = if rel.is_empty() {
                    name.into_owned()
                } else {
                    format!("{rel}/{name}")
                };
                todo.push((*child, r));
            }
        }
    }
    for (n, node) in tree.nodes.iter_mut().enumerate() {
        if of_sidecar.contains(&n) {
            continue;
        }
        for (name, value) in &mut node.xattrs {
            if name == CAP {
                *value = crate::incus::xattrs::v2_of(std::mem::take(value));
            }
        }
    }
}

/// The modules of the disk, out of the pinned modloop, with each module
/// that `modules.dep` names for them. `crc32c_generic` comes first: ext4
/// asks for the algorithm `crc32c` at its mount ("Cannot load crc32c
/// driver" without it), and `modules.dep` does not name it.
pub const MODULES: [&str; 4] = ["crc32c_generic", "virtio_blk", "ext4", "overlay"];
/// The serial of the virtio disk, by which the guest finds it.
pub const SERIAL: &str = "podvm-disk";
/// The subcommand that the kernel of a guest of the root disk runs first.
pub const ROOT_VERB: &str = "guest-root";
/// The serial of the root disk of the image (T-1994).
pub const ROOT_SERIAL: &str = "podvm-root";
/// `PODVM_MACHINE_ROOT`: `disk` (the default where the guest can have
/// it) or `initramfs`, the root of the guest before T-1994.
pub const ROOT_VAR: &str = "PODVM_MACHINE_ROOT";
/// The rest of the init after the root moved to the disk, the init of a
/// failure, and the reason of the failure.
pub const NEXT: &str = "/podvm/init-run";
pub const FAIL: &str = "/podvm/init-disk-fail";
pub const ERR: &str = "/podvm/disk.err";
const FILE: &str = "disk.raw";

/// The bytes of a value of `--storage-opt size=` as the parser keeps it
/// (`NB`, `run/parse/limits.rs`).
pub fn bytes_of(value: &str) -> Option<u64> {
    value.strip_suffix('B')?.parse().ok()
}

/// The disk of a run from the kept value of `--storage-opt size=`
/// (`None`: no flag), or the refusal of the run before its pull. `amd64`
/// is a guest of the pinned x86_64 kernel.
pub fn of_value(value: Option<&str>, amd64: bool) -> Result<Option<u64>, String> {
    let Some(v) = value else {
        return Ok(None);
    };
    let bytes = bytes_of(v).ok_or_else(|| {
        format!("--storage-opt size={v}: not a count of bytes (TODO/machine.md T-1968)")
    })?;
    let pinned = std::env::var_os("PODVM_MACHINE_KERNEL").is_none();
    match refusal(amd64, pinned, bytes) {
        Some(why) => Err(why),
        None => Ok(Some(bytes)),
    }
}

/// Why a guest cannot have a disk of `bytes`, or `None`. `amd64` is a
/// guest of the pinned x86_64 kernel; `pinned` is a kernel with the module
/// set of the pin (no `PODVM_MACHINE_KERNEL`).
pub fn refusal(amd64: bool, pinned: bool, bytes: u64) -> Option<String> {
    let why = if !amd64 {
        "the guest needs podvm and the modules of the pinned x86_64 kernel, and a guest of \
         linux/arm64 has neither yet (TODO/machine.md T-1890)"
            .to_string()
    } else if !pinned {
        "the guest needs the ext4, virtio disk and overlay modules of the pinned kernel, and \
         PODVM_MACHINE_KERNEL names another kernel"
            .to_string()
    } else {
        pod_guest::ext4::Layout::of(whole(bytes)).err()?.to_string()
    };
    Some(format!(
        "--storage-opt size={bytes}: {why} (TODO/machine.md T-1968)"
    ))
}

/// The module files of the disk in the store, beside the kernel.
pub fn modules(store_root: &Path) -> Result<Vec<(String, PathBuf)>, String> {
    super::engine::set(
        store_root,
        "disk",
        &MODULES,
        "--storage-opt size= on the machine tier needs the modules of the pinned kernel, and \
         PODVM_MACHINE_KERNEL names another kernel (TODO/machine.md T-1968)",
    )
}

/// The architectures of a guest and of its host, for the root disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Guest {
    pub arch: super::arch::Arch,
    pub host: super::arch::Arch,
}

impl Guest {
    /// Why the guest cannot run `guest-root` on a virtio-pci disk, or
    /// `None`: podvm puts its own binary in a guest of the architecture of
    /// the host only (T-1890), and the disk is `virtio-blk-pci`, which the
    /// guests of x86_64 and arm64 take ([`argv`]).
    pub fn not_native(self) -> Option<String> {
        use super::arch::Arch;
        if self.arch != self.host {
            Some(format!(
                "linux/{} on a linux/{} host, and podvm has no binary of linux/{} for the guest",
                self.arch.oci(),
                self.host.oci(),
                self.arch.oci()
            ))
        } else if !matches!(self.arch, Arch::Amd64 | Arch::Arm64) {
            Some(format!(
                "linux/{}, which takes no virtio-pci disk of podvm",
                self.arch.oci()
            ))
        } else {
            None
        }
    }
}

/// TODO/machine.md T-1994: whether the root of the guest is the disk of
/// its image, for the value of [`ROOT_VAR`]. The default takes it where
/// podvm runs in the guest ([`Guest::not_native`]: x86_64 on x86_64, arm64
/// on arm64) and the kernel has ext4, the virtio disk and overlay
/// (`drivers`: the modules of the pin, a podos kernel that builds them in,
/// or the kernel of the image), and keeps the initramfs elsewhere; `disk`
/// refuses such a guest by name. The default keeps the initramfs for
/// `--podvm-engine` (`engine`) too: the overlay2 driver of an engine
/// refuses a directory on overlayfs.
pub fn root_choice(
    var: Option<&str>,
    guest: Guest,
    drivers: bool,
    engine: bool,
) -> Result<bool, String> {
    let foreign = guest.not_native();
    let can = foreign.is_none() && drivers;
    match var {
        None | Some("") => Ok(can && !engine),
        Some("initramfs") => Ok(false),
        Some("disk") if can => Ok(true),
        Some("disk") => Err(format!(
            "{ROOT_VAR}=disk: the root disk needs podvm in the guest and a kernel with ext4, \
             the virtio disk and overlay, and this guest is {} (TODO/machine.md T-1994)",
            foreign.unwrap_or_else(|| {
                "of a kernel with none of them (PODVM_MACHINE_KERNEL, \
                 PODVM_MACHINE_KERNEL_ARM64, or the Alpine kernel of linux/arm64)"
                    .to_string()
            })
        )),
        Some(other) => Err(format!(
            "{ROOT_VAR}={other}: the values are disk and initramfs (TODO/machine.md T-1994)"
        )),
    }
}

/// [`root_choice`] for the run `r`; `modules`: the kernel has the drivers
/// of the disk (modules of the pin, built in, or of the image).
pub fn root_wanted(r: &super::Request, modules: bool) -> Result<bool, String> {
    let drivers = modules && std::env::var_os("PODVM_MACHINE_KERNEL").is_none();
    let var = std::env::var(ROOT_VAR).ok();
    let guest = Guest {
        arch: r.arch,
        host: super::arch::Arch::host(),
    };
    root_choice(var.as_deref(), guest, drivers, r.engine)
}

/// The root disk of the run `r`, from the cache or built now; a damaged
/// disk of the cache is named on stderr before its build.
pub fn root_of(r: &super::Request) -> Result<(PathBuf, root::Got), String> {
    let got = root::ensure(r.store_root, r.digest, r.rootfs)?;
    if let root::Got::Built(Some(why)) = &got.1 {
        eprintln!(
            "podvm {}: machine tier: the root disk {} of the cache was damaged ({why}); podvm \
             built it again (TODO/machine.md T-1994)",
            r.verb,
            got.0.display()
        );
    }
    Ok(got)
}

/// TODO/machine.md T-1968, T-1994: where the run asks for a disk or its
/// root is the disk of its image (`root`), the refusal of a guest that
/// cannot have a disk, or the modules of the disk added to `modules`
/// (each name once). `pinned`: the kernel has the module set of the pin.
/// The names of the disk's modules come back in the order of their load;
/// none where the run has neither. `own`: the modules of the kernel of
/// the image in place of the pinned set (T-1994, `kernel_image`).
pub fn add_modules(
    r: &super::Request,
    root: bool,
    pinned: bool,
    own: Option<&[(String, PathBuf)]>,
    modules: &mut Vec<(String, PathBuf)>,
) -> Result<Vec<String>, String> {
    if let Some(bytes) = r.disk
        && let Some(why) = refusal(r.arch == super::arch::Arch::Amd64, pinned, bytes)
    {
        return Err(why);
    }
    if r.disk.is_none() && !root {
        return Ok(Vec::new());
    }
    let mut names = Vec::new();
    let set = match own {
        Some(o) => o.to_vec(),
        None => self::modules(r.store_root)?,
    };
    for (n, p) in set {
        names.push(n.clone());
        if !modules.iter().any(|(m, _)| *m == n) {
            modules.push((n, p));
        }
    }
    Ok(names)
}

/// The init of a run and the archive that its initrd adds: `script` as it
/// is and none where the run has no disk (`load` is `None`); else the
/// split of [`split`] with the modules of the disk in their order (none
/// where the kernel builds them in, TODO/machine.md T-2197), with [`NEXT`]
/// and [`FAIL`] in the archive.
pub fn init(
    script: String,
    load: Option<&[String]>,
    nonce: &str,
) -> std::io::Result<(String, Vec<u8>)> {
    let Some(load) = load else {
        return Ok((script, Vec::new()));
    };
    let head = super::init::head();
    let (init, rest) = split(&script, &head, load).map_err(std::io::Error::other)?;
    let more = archive(&rest, &super::init::disk_fail(nonce))?;
    Ok((init, more))
}

/// The bytes of the disk of `--storage-opt size=N`: N in whole blocks of
/// the file system. The rest of a block (at most 4095 bytes) holds no
/// block, so the disk leaves it out.
pub fn whole(bytes: u64) -> u64 {
    bytes - bytes % pod_guest::ext4::BLOCK
}

/// Make the disk of a run in `dir`: a new sparse file of `bytes` (in whole
/// blocks, [`whole`]) with an empty ext4 file system. A disk of an earlier
/// boot of the same run goes first (TODO/machine.md T-2016): a guest that
/// crashed leaves no layer.
pub fn make(dir: &Path, bytes: u64) -> Result<PathBuf, String> {
    use std::os::unix::fs::OpenOptionsExt;
    let bytes = whole(bytes);
    pod_guest::ext4::Layout::of(bytes).map_err(|e| e.to_string())?;
    // The host must hold each byte that the guest can write: a write past
    // the free space of the host is EIO in the guest, not ENOSPC.
    crate::assets::space_floor(dir, "the disk of --storage-opt size=", bytes)?;
    let path = dir.join(FILE);
    let _ = std::fs::remove_file(&path);
    let what = |e: std::io::Error| format!("the disk {}: {e}", path.display());
    let file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&path)
        .map_err(what)?;
    // A random UUID and seed of the directory hashes for each disk.
    let made = pod_guest::ext4::Names::random("podvm-disk")
        .and_then(|names| pod_guest::ext4::write_empty(&file, bytes, &names))
        .map_err(|e| format!("the disk {}: {e}", path.display()));
    if made.is_err() {
        let _ = std::fs::remove_file(&path);
    }
    made.map(|()| path)
}

/// The emulator's arguments of the disk. A write error of the host goes to
/// the guest (`werror=report`): QEMU's default stops the guest on ENOSPC
/// of the host, and the run would wait for its timeout. The disk is
/// disposable, so no write waits for the host's disk (`cache=unsafe`).
pub fn argv(path: &Path) -> Vec<String> {
    // QEMU reads a comma of a value as the end of the option; two are one.
    let file = path.display().to_string().replace(',', ",,");
    vec![
        "-drive".to_string(),
        format!(
            "if=none,id=podvmdisk,format=raw,file={file},cache=unsafe,werror=report,\
             rerror=report"
        ),
        "-device".to_string(),
        format!("virtio-blk-pci,drive=podvmdisk,serial={SERIAL}"),
    ]
}

/// The init of a run with a disk: the first lines of `script` (`head`, the
/// mounts and the modules of each guest), then `podvm guest-disk`, which
/// loads `load` in its order (each module after the modules that it
/// needs: a module before its symbols fails with ENOENT) and execs
/// [`NEXT`], the rest of `script`. `Err` where `script` does not start
/// with `head`, or a name is not a word of a module.
pub fn split(script: &str, head: &str, load: &[String]) -> Result<(String, String), String> {
    let rest = script
        .strip_prefix(head)
        .ok_or("the init script does not start with its mounts")?;
    if let Some(bad) = load
        .iter()
        .find(|n| n.is_empty() || !n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))
    {
        return Err(format!("{bad:?} is not the name of a module"));
    }
    let load = load_word(load);
    let init = format!("{head}exec /podvm/podvm guest-disk --load {load} {NEXT} {FAIL}\n");
    Ok((init, format!("#!/bin/sh\n{rest}")))
}

/// The word of `--load`: the names joined by commas, or one comma for no
/// name (TODO/machine.md T-2197: a kernel with each driver built in). The
/// guest drops each empty name, and an empty word would fall out of the
/// line of the shell or of the kernel.
pub fn load_word(load: &[String]) -> String {
    if load.is_empty() {
        ",".to_string()
    } else {
        load.join(",")
    }
}

/// The archive that the initrd of a run with a disk adds: [`NEXT`] and
/// [`FAIL`].
pub fn archive(next: &str, fail: &str) -> std::io::Result<Vec<u8>> {
    use super::cpio;
    let mut w = cpio::Newc::new(Vec::new());
    w.entry("podvm", cpio::DIR | 0o755, &[], (0, 0))?;
    for (path, text) in [(NEXT, next), (FAIL, fail)] {
        let name = path.trim_start_matches('/');
        w.entry(name, cpio::REG | 0o755, text.as_bytes(), (0, 0))?;
    }
    w.finish()
}

#[cfg(test)]
mod image_tests;
#[cfg(test)]
mod tests;
