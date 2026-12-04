//! The 32-bit image that the kernel of this host runs with no emulator
//! (TODO/enter.md T-2118): a 386 image on an amd64 host whose kernel has
//! `CONFIG_IA32_EMULATION` on (and not `ia32_emulation=0` at the boot).
//!
//! No file of the host tells it for each kernel (`/proc/config.gz` is
//! optional, and the boot option turns it off at run time), so podvm asks
//! the kernel: it executes a static i386 program of 96 bytes that ends with
//! the code 42 through `int 0x80`. The code 42 is the answer yes. An exec
//! that the kernel refuses (`ENOEXEC`) is the answer no. Each other result
//! is no answer, and the run takes the qemu-user steps, which serve a 386
//! image also where the kernel runs it.

use std::io::Write as _;
use std::os::unix::fs::OpenOptionsExt as _;

unsafe extern "C" {
    fn memfd_create(name: *const std::ffi::c_char, flags: u32) -> i32;
}

/// `MFD_CLOEXEC`: the kernel opens the program before it closes the
/// descriptor at the exec.
const MFD_CLOEXEC: u32 = 1;

/// The exit code of [`I386_EXIT_42`].
const ANSWER: i32 = 42;

/// A static ELF32 program for EM_386: one `PT_LOAD` at 0x08048000, and the
/// code `mov eax, 1; mov ebx, 42; int 0x80` at the entry 0x08048054.
pub const I386_EXIT_42: [u8; 96] = [
    // e_ident: ELF, ELFCLASS32, ELFDATA2LSB, EV_CURRENT, System V.
    0x7f, b'E', b'L', b'F', 1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, //
    2, 0, 3, 0, // e_type ET_EXEC, e_machine EM_386
    1, 0, 0, 0, // e_version
    0x54, 0x80, 0x04, 0x08, // e_entry
    0x34, 0, 0, 0, // e_phoff
    0, 0, 0, 0, // e_shoff
    0, 0, 0, 0, // e_flags
    0x34, 0, 0x20, 0, 1, 0, // e_ehsize, e_phentsize, e_phnum
    0, 0, 0, 0, 0, 0, // e_shentsize, e_shnum, e_shstrndx
    // The program header: PT_LOAD of the whole file, read and execute.
    1, 0, 0, 0, // p_type
    0, 0, 0, 0, // p_offset
    0x00, 0x80, 0x04, 0x08, // p_vaddr
    0x00, 0x80, 0x04, 0x08, // p_paddr
    0x60, 0, 0, 0, // p_filesz
    0x60, 0, 0, 0, // p_memsz
    5, 0, 0, 0, // p_flags
    0, 0x10, 0, 0, // p_align
    // The code.
    0xb8, 1, 0, 0, 0, // mov eax, 1 (exit)
    0xbb, 42, 0, 0, 0, // mov ebx, 42
    0xcd, 0x80, // int 0x80
];

/// What the kernel said to the probe.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Answer {
    /// The program ran natively.
    Yes,
    /// The kernel refused the format (`ENOEXEC`): it has no IA32 emulation.
    No,
    /// No answer: the text says what happened.
    Unknown(String),
}

/// The probe program of the pair (`host`, `image`) of OCI architectures,
/// where the kernel of `host` can run the 32-bit `image` natively.
pub fn probe_of(host: &str, image: &str) -> Option<&'static [u8]> {
    match (host, image) {
        ("amd64", "386") => Some(&I386_EXIT_42),
        _ => None,
    }
}

/// Run `program` and read the answer of the kernel.
pub fn ask(program: &[u8]) -> Answer {
    let first = match in_memfd(program) {
        Ok(a) => return a,
        Err(why) => why,
    };
    match in_temp_file(program) {
        Ok(a) => a,
        Err(why) => Answer::Unknown(format!("{first}; {why}")),
    }
}

/// The answer of an exec of `path`, or Err where the exec failed for a
/// cause that is not the format (a mount with `noexec`, a memfd with no
/// exec right).
fn answer_of(path: &str) -> Result<Answer, String> {
    match std::process::Command::new(path)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .env_clear()
        .status()
    {
        Ok(s) if s.code() == Some(ANSWER) => Ok(Answer::Yes),
        Ok(s) => Ok(Answer::Unknown(format!("the probe program ended with {s}"))),
        Err(e) if e.raw_os_error() == Some(8) => Ok(Answer::No),
        Err(e) => Err(format!("the exec of the probe program {path}: {e}")),
    }
}

fn in_memfd(program: &[u8]) -> Result<Answer, String> {
    use std::os::fd::FromRawFd as _;
    // SAFETY: the name is a C string; the kernel copies it.
    let fd = unsafe { memfd_create(c"podvm-ia32-probe".as_ptr(), MFD_CLOEXEC) };
    if fd < 0 {
        return Err(format!("memfd_create: {}", std::io::Error::last_os_error()));
    }
    // SAFETY: the descriptor is new and this function owns it.
    let mut f = unsafe { std::fs::File::from_raw_fd(fd) };
    f.write_all(program)
        .map_err(|e| format!("the memfd of the probe: {e}"))?;
    answer_of(&format!("/proc/self/fd/{fd}"))
}

/// The second path: a file in a new directory of `TMPDIR` with a random
/// name (`create_dir` refuses a directory that another user planted).
fn in_temp_file(program: &[u8]) -> Result<Answer, String> {
    let dir = std::env::temp_dir().join(format!(".podvm-ia32-{}", podvm_supervise::new_id()));
    std::fs::create_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let path = dir.join("probe");
    let made = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o700)
        .open(&path)
        .and_then(|mut f| f.write_all(program));
    let got = match made {
        Ok(()) => answer_of(&path.to_string_lossy()),
        Err(e) => Err(format!("{}: {e}", path.display())),
    };
    let _ = std::fs::remove_dir_all(&dir);
    got
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The probe program is an ELF32 file of EM_386 whose header selects
    /// the row 386 of the shared table and no other row, and only the pair
    /// (amd64, 386) has a probe.
    #[test]
    fn the_probe_is_an_i386_program_and_only_amd64_takes_it() {
        let p = &I386_EXIT_42;
        assert_eq!(&p[..4], b"\x7fELF");
        assert_eq!(u16::from_le_bytes([p[18], p[19]]), 3);
        for row in podvm_enter::binfmt::arch::ARCHES {
            assert_eq!(row.selects(p), row.oci == "386", "{}", row.oci);
        }
        for (host, image, want) in [
            ("amd64", "386", true),
            ("amd64", "arm", false),
            ("arm64", "arm", false),
            ("arm64", "386", false),
            ("386", "386", false),
        ] {
            assert_eq!(probe_of(host, image).is_some(), want, "{host} {image}");
        }
    }

    /// On an amd64 host the kernel answers yes or no; it never gives a
    /// probe that ran with another code.
    #[test]
    #[cfg(target_arch = "x86_64")]
    fn the_kernel_answers_the_probe() {
        let a = ask(&I386_EXIT_42);
        assert!(matches!(a, Answer::Yes | Answer::No), "{a:?}");
        // A file that is no format of the kernel is the answer no.
        assert_eq!(ask(&[0u8; 96]), Answer::No);
    }
}
