//! The host's view of a run in the user namespace: its pids and its
//! device nodes (TODO/probe.md T-1909).

use super::*;

/// A descriptor of the host's `/proc`, opened in pid 2 before its own
/// `/proc` covers it.
pub(super) static HOST_PROC: AtomicI32 = AtomicI32::new(-1);

/// The pid that the host gives the process `pid` of this namespace, or
/// `pid` where podvm entered no namespace. A pidfd of the process, read
/// through the `fdinfo` of the host's `/proc`, gives its `Pid:` in the
/// namespace of that `/proc`.
pub fn host_pid(pid: i64) -> Option<i64> {
    let host = HOST_PROC.load(Ordering::Relaxed);
    if !active() || host < 0 {
        return Some(pid);
    }
    const PIDFD_OPEN: i64 = 434;
    // SAFETY: pidfd_open takes two integers.
    let fd = unsafe { syscall(PIDFD_OPEN, pid, 0) };
    if fd < 0 {
        return None;
    }
    let text = std::fs::read_to_string(format!("/proc/self/fd/{host}/self/fdinfo/{fd}"));
    // SAFETY: fd is the pidfd of this call.
    unsafe { close(fd as i32) };
    text.ok()?
        .lines()
        .find_map(|l| l.strip_prefix("Pid:"))
        .and_then(|v| v.trim().parse().ok())
        .filter(|p: &i64| *p > 0)
}

/// The `binfmt_misc` directory of the host's `/proc`: under the descriptor
/// of [`HOST_PROC`] in pid 2, whose own `/proc` has no `binfmt_misc` mount;
/// the fixed path where podvm entered no namespace.
pub fn host_binfmt_dir() -> std::path::PathBuf {
    let host = HOST_PROC.load(Ordering::Relaxed);
    if active() && host >= 0 {
        return format!("/proc/self/fd/{host}/sys/fs/binfmt_misc").into();
    }
    podvm_enter::binfmt::BINFMT_DIR.into()
}

/// The device nodes of the host on the tree of a run in the user
/// namespace: `mknod` is refused there, and the fixups of `pod-rootfs`
/// would leave a regular file in their place (a `/dev/urandom` that ends
/// after 1 MiB). A bind in the mount namespace of pid 2, which the mount
/// namespace of the payload copies; the removal of the tree takes it off
/// first (`podvm_extract::tree::unbind_devices`). A path that is a link or
/// no regular file of the tree is left alone, with a line. The code is
/// `podvm_enter::devices` (TODO/enter.md T-2107), which the launcher of an
/// overlay volume uses too, with the list of pod-enter.
pub fn bind_devices(rootfs: &std::path::Path) {
    if !active() {
        return;
    }
    let names: Vec<&str> = podvm_extract::tree::BOUND_DEVICES
        .iter()
        .filter_map(|d| d.strip_prefix("dev/"))
        .collect();
    for line in podvm_enter::devices::bind(rootfs, &names) {
        eprintln!("{line}");
    }
}

/// TODO/enter.md T-1920: bind each volume onto the tree, in the mount
/// namespace of pid 2, so that the run keeps the namespace rung. The mounts
/// of pid 2 reach pod-enter's mount namespace, which copies them. A `:ro`
/// volume is remounted read-only, with the flags that the kernel locks in a
/// user namespace kept.
///
/// ⛔ No component of the guest path in the tree may be a symbolic link: the
/// tree came from a hostile archive, and a bind through a link would land
/// outside it. The removal of a tree unmounts each mount under it first
/// (`podvm_extract::live::unmount_under`).
pub fn bind_volumes(
    rootfs: &std::path::Path,
    volumes: &[podvm_enter::userland::Volume],
    ro: &[String],
    base: Option<&str>,
) -> Result<(), String> {
    if !active() {
        return Ok(());
    }
    bind_onto(rootfs, volumes, ro, base)
}

/// [`bind_volumes`] for a process that owns its mount namespace in a user
/// namespace of its own: pid 2 of a foreground run, and the supervisor of
/// a detached init of the image (TODO/enter.md T-2002).
pub fn bind_onto(
    rootfs: &std::path::Path,
    volumes: &[podvm_enter::userland::Volume],
    ro: &[String],
    base: Option<&str>,
) -> Result<(), String> {
    for v in volumes {
        // PodUtils/podrunner#277: a source under `--podvm-volume-base`
        // opens under it with no symbolic link; the bind takes that
        // descriptor, so a link made after the check redirects nothing.
        let held = match base {
            // `O_PATH` alone: the volume can be a file.
            Some(b) => beneath(b, &v.host, pod_beneath::O_PATH)
                .map_err(|r| format!("-v {}:{}: {}", v.host, v.guest, refusal(b, r)))?,
            None => None,
        };
        let host = std::path::Path::new(&v.host);
        let meta = std::fs::metadata(host).map_err(|e| format!("-v {}: {e}", v.host))?;
        let rel = v.guest.trim_start_matches('/');
        let mut target = rootfs.to_path_buf();
        let parts: Vec<&str> = rel.split('/').filter(|p| !p.is_empty()).collect();
        for (i, part) in parts.iter().enumerate() {
            if matches!(*part, "." | "..") {
                return Err(format!("-v {}: the guest path names {part}", v.guest));
            }
            target.push(part);
            let last = i + 1 == parts.len();
            match std::fs::symlink_metadata(&target) {
                Ok(m) if m.file_type().is_symlink() => {
                    return Err(format!(
                        "-v {}: {} of the image is a symbolic link; podvm binds no volume through one",
                        v.guest,
                        target.strip_prefix(rootfs).unwrap_or(&target).display()
                    ));
                }
                Ok(_) => {}
                Err(_) if last && !meta.is_dir() => {
                    std::fs::File::create(&target).map_err(|e| format!("-v {}: {e}", v.guest))?;
                }
                Err(_) => {
                    std::fs::create_dir(&target).map_err(|e| format!("-v {}: {e}", v.guest))?
                }
            }
        }
        // PodUtils/podvm#565: a bind needs the same kind on both sides; the
        // kernel's "Not a directory" named neither path.
        if let Ok(t) = std::fs::metadata(&target)
            && t.is_dir() != meta.is_dir()
        {
            let kind = |d: bool| if d { "a directory" } else { "not a directory" };
            return Err(format!(
                "-v {}:{}: the host path is {} and {} of the image is {}; a volume \
                 binds a directory over a directory, or a file over a file or a new path",
                v.host,
                v.guest,
                kind(meta.is_dir()),
                v.guest,
                kind(t.is_dir())
            ));
        }
        let source = match &held {
            Some(fd) => std::path::PathBuf::from(format!("/proc/self/fd/{}", fd.0)),
            None => host.to_path_buf(),
        };
        let (Ok(src), Ok(dst)) = (
            std::ffi::CString::new(source.as_os_str().as_encoded_bytes()),
            std::ffi::CString::new(target.as_os_str().as_encoded_bytes()),
        ) else {
            return Err(format!("-v {}: a NUL byte in a path", v.guest));
        };
        const MS_RDONLY: u64 = 1;
        const MS_REMOUNT: u64 = 32;
        const MS_BIND: u64 = 0x1000;
        const MS_REC: u64 = 0x4000;
        // SAFETY: NUL-ended paths; a bind takes no type and no data.
        let r = unsafe {
            mount(
                src.as_ptr(),
                dst.as_ptr(),
                core::ptr::null(),
                MS_BIND | MS_REC,
                core::ptr::null(),
            )
        };
        if r != 0 {
            return Err(format!(
                "-v {}: bind: {}",
                v.guest,
                std::io::Error::last_os_error()
            ));
        }
        if ro.iter().any(|g| g == &v.guest) {
            let locked = locked_flags(&target);
            // SAFETY: as above.
            let r = unsafe {
                mount(
                    core::ptr::null(),
                    dst.as_ptr(),
                    core::ptr::null(),
                    MS_REMOUNT | MS_BIND | MS_RDONLY | locked,
                    core::ptr::null(),
                )
            };
            if r != 0 {
                return Err(format!(
                    "-v {}:ro: {}",
                    v.guest,
                    std::io::Error::last_os_error()
                ));
            }
        }
    }
    Ok(())
}

/// The flags of the mount at `p` that a remount in a user namespace must
/// keep (`nosuid`, `nodev`, `noexec` and the atime flags), as mount flags.
fn locked_flags(p: &std::path::Path) -> u64 {
    let info = std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
    let Ok(d) = std::fs::canonicalize(p) else {
        return 0;
    };
    let opts = info
        .lines()
        .rev()
        .find(|l| l.split(' ').nth(4).map(std::path::Path::new) == Some(d.as_path()))
        .and_then(|l| l.split(' ').nth(5).map(str::to_string))
        .unwrap_or_default();
    let mut f = 0;
    for (word, bit) in [
        ("nosuid", 2u64),
        ("nodev", 4),
        ("noexec", 8),
        ("noatime", 1024),
        ("nodiratime", 2048),
        ("relatime", 1 << 21),
    ] {
        if opts.split(',').any(|o| o == word) {
            f |= bit;
        }
    }
    f
}

/// A descriptor that closes when it goes.
struct Held(i32);

impl Drop for Held {
    fn drop(&mut self) {
        // SAFETY: the descriptor of this value, closed once.
        unsafe { close(self.0) };
    }
}

/// TODO/enter.md T-1972: the check at the start of the loader family of
/// the userland rung, whose interposer opens each volume under the base
/// again at each call. `Ok(())` where `host` is not under `base`, or opens
/// under it as a directory with no symbolic link; else the refusal.
pub fn check_volume_under_base(base: &str, host: &str) -> Result<(), String> {
    match beneath(base, host, pod_beneath::O_PATH | pod_beneath::O_DIRECTORY) {
        Ok(_) => Ok(()),
        Err(pod_beneath::Refusal::NotDirectory) => Err(format!(
            "the volume is refused: the loader family holds a directory under its base {} \
             (--podvm-volume-base), and its host path is not one",
            base.trim_end_matches('/')
        )),
        Err(r) => Err(refusal(base, r)),
    }
}

/// `host` opened under `base` with `flags` and no symbolic link
/// (`pod_beneath::open_under_base`: `openat2(RESOLVE_BENEATH |
/// RESOLVE_NO_SYMLINKS)` under the base), or `None` where `host` is not
/// under `base` (PodUtils/podrunner#277, podcrates' `pod-beneath`).
fn beneath(base: &str, host: &str, flags: u64) -> Result<Option<Held>, pod_beneath::Refusal> {
    let mut buf = [0u8; 4096];
    match pod_beneath::open_under_base(
        &pod_beneath::Libc,
        base.as_bytes(),
        host.as_bytes(),
        flags,
        &mut buf,
    ) {
        Ok(fd) => Ok(Some(Held(fd))),
        Err(pod_beneath::Refusal::NotUnderBase) => Ok(None),
        Err(r) => Err(r),
    }
}

/// The line of a refusal of the open of a volume under its base.
fn refusal(base: &str, r: pod_beneath::Refusal) -> String {
    use pod_beneath::Refusal;
    let b = base.trim_end_matches('/');
    let why = match r {
        Refusal::Base(_) => return format!("the volume base {b} does not open: {r}"),
        Refusal::Link => "holds a symbolic link".to_string(),
        Refusal::DotDot => "goes above its base by `..`".to_string(),
        other => format!("does not open ({other})"),
    };
    format!("the volume is refused: its host path {why} under its base {b} (--podvm-volume-base)")
}

#[cfg(test)]
mod tests {
    /// T-1972: at the start of the loader family, each volume under the
    /// base opens under it as a directory with no symbolic link; a path out
    /// of the base is no business of the base.
    #[test]
    fn a_volume_of_the_loader_family_opens_under_its_base_as_a_directory() {
        let d = std::env::temp_dir().join(format!("podvm-hostbase-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let (base, out) = (d.join("base"), d.join("out"));
        std::fs::create_dir_all(base.join("work/sub")).unwrap();
        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(base.join("file"), b"f").unwrap();
        std::os::unix::fs::symlink(&out, base.join("away")).unwrap();
        std::os::unix::fs::symlink(base.join("work"), base.join("near")).unwrap();
        let b = base.to_str().unwrap();
        let s = |p: &str| format!("{b}/{p}");
        for (host, ok, why) in [
            (s("work"), true, ""),
            (s("work/sub"), true, ""),
            (b.to_string(), true, ""),
            (out.to_str().unwrap().to_string(), true, ""),
            (s("away"), false, "symbolic link"),
            (s("near/sub"), false, "symbolic link"),
            (s("file"), false, "directory"),
            (s("absent"), false, "does not open"),
        ] {
            let r = super::check_volume_under_base(b, &host);
            assert_eq!(r.is_ok(), ok, "{host}: {r:?}");
            if let Err(e) = r {
                assert!(e.contains(why) && e.contains(b), "{host}: {e}");
            }
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}
