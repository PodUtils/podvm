//! The registration of qemu-user in podvm's own user namespace.
//!
//! Since Linux 6.7 a user namespace can mount an instance of
//! `binfmt_misc` of its own. The kernel gives an exec to the instance of
//! the user namespace of the process, or of the nearest parent namespace
//! that has one. So pid 2 of a foreground run (`crate::userns`) mounts an
//! instance on the `/proc` of its own mount namespace and registers a
//! static qemu-user of the host there, with the flag `F`: the kernel opens
//! the interpreter at the registration, in the host's root, and holds it.
//! The payload runs in that user namespace (or in one nested under it),
//! so each exec of a foreign ELF in the image, nested ones too, goes to
//! qemu, with no file of the host in the image and no change of the host.
//!
//! ⛔ Only in podvm's own user namespace. In the initial one the mount
//! gives the instance of the host, and a registration there changes the
//! whole machine.

use super::Arch;
use std::io::Write;
use std::path::Path;

/// The flags of a registration: `P` keeps `argv[0]` (qemu reads
/// `AT_FLAGS`), `O` gives qemu the file as a descriptor, `F` opens the
/// interpreter now.
pub const FLAGS: &str = "POF";
/// The prefix of the name of each registration of podvm.
pub const PREFIX: &str = "podvm-qemu-";
/// Where pid 2 mounts the instance.
const DIR: &str = "/proc/sys/fs/binfmt_misc";

const MS_NOSUID: u64 = 2;
const MS_NODEV: u64 = 4;
const MS_NOEXEC: u64 = 8;

unsafe extern "C" {
    fn mount(
        src: *const std::ffi::c_char,
        target: *const std::ffi::c_char,
        fstype: *const std::ffi::c_char,
        flags: u64,
        data: *const u8,
    ) -> i32;
}

/// Is `uid_map` the map of the initial user namespace: all ids onto
/// themselves?
pub fn initial_map(uid_map: &str) -> bool {
    let words: Vec<&str> = uid_map.split_whitespace().collect();
    words == ["0", "0", "4294967295"]
}

/// Err where this process is not pid 2 of podvm's own user namespace.
pub fn own_namespace() -> Result<(), String> {
    if !crate::userns::active() {
        return Err("podvm entered no user namespace of its own for this run".into());
    }
    let map = std::fs::read_to_string("/proc/self/uid_map")
        .map_err(|e| format!("/proc/self/uid_map: {e}"))?;
    if initial_map(&map) {
        return Err("this process is in the initial user namespace".into());
    }
    Ok(())
}

/// Mount the instance where it is not there, and register `interpreter`
/// for `arch`. Ok gives the name of the registration.
pub fn register(arch: &Arch, interpreter: &Path) -> Result<String, String> {
    own_namespace()?;
    let dir = Path::new(DIR);
    if !dir.join("register").exists() {
        // SAFETY: each pointer is a NUL-ended literal.
        let r = unsafe {
            mount(
                c"binfmt_misc".as_ptr(),
                c"/proc/sys/fs/binfmt_misc".as_ptr(),
                c"binfmt_misc".as_ptr(),
                MS_NOSUID | MS_NODEV | MS_NOEXEC,
                std::ptr::null(),
            )
        };
        if r != 0 {
            let e = std::io::Error::last_os_error();
            return Err(format!(
                "mount -t binfmt_misc on {DIR} in the user namespace: {e} \
                 (a user namespace mounts binfmt_misc from Linux 6.7)"
            ));
        }
    }
    let name = format!("{PREFIX}{}", arch.qemu);
    if dir.join(&name).exists() {
        return Ok(name);
    }
    let interp = interpreter.to_str().ok_or_else(|| {
        format!(
            "the interpreter path {} is not UTF-8",
            interpreter.display()
        )
    })?;
    let line = arch.register_line(&name, interp, FLAGS)?;
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .open(dir.join("register"))
        .map_err(|e| format!("{DIR}/register: {e}"))?;
    // One write: the kernel parses each write as one registration.
    f.write_all(line.as_bytes())
        .map_err(|e| format!("the registration of {interp} in {DIR}/register: {e}"))?;
    // Read it back: the kernel answers with the flags that it took.
    let back = std::fs::read_to_string(dir.join(&name))
        .map_err(|e| format!("{DIR}/{name} after the registration: {e}"))?;
    if !back.lines().any(|l| l.trim() == "enabled")
        || !back
            .lines()
            .any(|l| l.trim_start().starts_with("flags:") && l.contains('F'))
    {
        return Err(format!(
            "{DIR}/{name} is not enabled with the flag F after the registration"
        ));
    }
    Ok(name)
}
