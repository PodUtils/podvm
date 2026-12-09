//! What the handler reads: written one time before the payload runs, read
//! after that by each thread with no lock.

use core::cell::UnsafeCell;
use core::sync::atomic::{AtomicI64, AtomicUsize, Ordering};

pub const PATH_MAX: usize = 4096;

/// A path of at most `PATH_MAX - 1` bytes, written one time.
pub struct Fixed {
    buf: UnsafeCell<[u8; PATH_MAX]>,
    len: AtomicUsize,
}

// SAFETY: written before the payload starts (one thread), then only read.
unsafe impl Sync for Fixed {}

impl Fixed {
    pub const fn new() -> Fixed {
        Fixed {
            buf: UnsafeCell::new([0; PATH_MAX]),
            len: AtomicUsize::new(0),
        }
    }

    /// Set the value. Call it before any payload code runs.
    pub fn set(&self, v: &[u8]) -> bool {
        if v.len() >= PATH_MAX {
            return false;
        }
        // SAFETY: no reader runs yet (the contract of `set`).
        let b = unsafe { &mut *self.buf.get() };
        b[..v.len()].copy_from_slice(v);
        b[v.len()] = 0;
        self.len.store(v.len(), Ordering::Release);
        true
    }

    /// The value with no NUL.
    pub fn get(&self) -> &[u8] {
        let n = self.len.load(Ordering::Acquire);
        // SAFETY: the bytes before len are fixed after `set`.
        let b = unsafe { &*self.buf.get() };
        b.get(..n).unwrap_or(&[])
    }

    /// The value with its NUL.
    pub fn get_z(&self) -> &[u8] {
        let n = self.len.load(Ordering::Acquire);
        // SAFETY: as in `get`; `set` wrote the NUL at n.
        let b = unsafe { &*self.buf.get() };
        b.get(..n + 1).unwrap_or(&[0])
    }
}

/// The host path of the root, canonical, with no trailing slash.
pub static ROOT: Fixed = Fixed::new();
/// The guest path of the payload (`/proc/self/exe` answers it).
pub static EXE: Fixed = Fixed::new();
/// TODO/enter.md T-1983: the exec table of the confine layer
/// (`PODVM_EXEC_HOST`, host paths joined by `:`), where [`EXEC_ON`].
pub static EXEC_TABLE: Fixed = Fixed::new();
/// Whether the run has an exec table: an empty one lets nothing run.
pub static EXEC_ON: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
/// TODO/enter.md T-1985: the write table of the confine layer
/// (`PODVM_WRITE_HOST`, host paths joined by `:`), where [`WRITE_ON`].
pub static WRITE_TABLE: Fixed = Fixed::new();
/// Whether the run has a write table: an empty one lets no change of
/// mode, owner or times run.
pub static WRITE_ON: core::sync::atomic::AtomicBool = core::sync::atomic::AtomicBool::new(false);
/// The host path of podvm itself, for the re-exec of `execve`.
pub static SELF: Fixed = Fixed::new();
/// An `O_PATH` descriptor of the root, above the payload's usual range.
pub static ROOT_FD: AtomicI64 = AtomicI64::new(-1);
/// The region of podvm's own code: its system calls do not dispatch.
pub static REGION_START: AtomicUsize = AtomicUsize::new(0);
pub static REGION_LEN: AtomicUsize = AtomicUsize::new(0);
/// The payload's program break: the base, the current end and the end of
/// the reserved range.
pub static BRK_BASE: AtomicUsize = AtomicUsize::new(0);
pub static BRK_CUR: AtomicUsize = AtomicUsize::new(0);
pub static BRK_END: AtomicUsize = AtomicUsize::new(0);

pub fn root_fd() -> i64 {
    ROOT_FD.load(Ordering::Relaxed)
}

/// TODO/enter.md T-1724. The volumes of the run: a guest prefix, the host
/// directory, and an `O_PATH` descriptor of it, from `PODVM_MAPS`.
pub const MAX_VOLS: usize = 16;

/// A descriptor that reads -1 until it is set. It keeps the descriptor plus
/// one, so that its initial value is zero: [`VOLS`] then goes to `.bss` and
/// not to `.data` (131 584 bytes of the release binary, TODO/deps.md T-0910).
pub struct Fd(AtomicI64);

impl Fd {
    /// No descriptor: [`Fd::load`] gives -1.
    pub const fn none() -> Fd {
        Fd(AtomicI64::new(0))
    }

    pub fn load(&self, order: Ordering) -> i64 {
        self.0.load(order).wrapping_sub(1)
    }

    pub fn store(&self, fd: i64, order: Ordering) {
        self.0.store(fd.wrapping_add(1), order);
    }
}

pub struct Vol {
    pub guest: Fixed,
    pub host: Fixed,
    pub fd: Fd,
    /// A `:ro` volume of `PODVM_RO` (TODO/enter.md T-1901).
    pub ro: core::sync::atomic::AtomicBool,
    /// A volume of one file, not a directory (TODO/cli.md T-2001, OP-02).
    pub file: core::sync::atomic::AtomicBool,
}

#[allow(clippy::declare_interior_mutable_const)]
const NO_VOL: Vol = Vol {
    guest: Fixed::new(),
    host: Fixed::new(),
    fd: Fd::none(),
    ro: core::sync::atomic::AtomicBool::new(false),
    file: core::sync::atomic::AtomicBool::new(false),
};
pub static VOLS: [Vol; MAX_VOLS] = [NO_VOL; MAX_VOLS];
pub static NVOLS: AtomicUsize = AtomicUsize::new(0);

/// The volumes that are set.
pub fn vols() -> &'static [Vol] {
    &VOLS[..NVOLS.load(Ordering::Acquire).min(MAX_VOLS)]
}

/// TODO/enter.md T-1651. The emulator of the emulate tier: the host path of
/// a static qemu-user, and the ELF machine that it serves (0: each ELF).
/// No path: no emulator.
pub static EMU: Fixed = Fixed::new();
pub static EMU_MACHINE: AtomicUsize = AtomicUsize::new(0);

/// The emulator for an ELF of `machine`, where one is set and serves it.
pub fn emulator_for(machine: u16) -> Option<&'static [u8]> {
    let p = EMU.get();
    let m = EMU_MACHINE.load(Ordering::Relaxed);
    (!p.is_empty() && (m == 0 || m == machine as usize)).then_some(p)
}

/// Set the emulator from `MACHINE:HOSTPATH`. False where the spec does not
/// parse.
pub fn set_emulator(spec: &[u8]) -> bool {
    let Some(cut) = spec.iter().position(|&c| c == b':') else {
        return false;
    };
    let Some(m) = std::str::from_utf8(&spec[..cut])
        .ok()
        .and_then(|s| s.parse::<u16>().ok())
    else {
        return false;
    };
    EMU_MACHINE.store(m as usize, Ordering::Relaxed);
    EMU.set(&spec[cut + 1..])
}

#[cfg(test)]
mod tests {
    use super::{Fd, Ordering};

    /// T-0910: an `Fd` reads -1 until it is set, and each value that it
    /// takes reads back the same, at the edges of `i64` too.
    #[test]
    fn a_descriptor_reads_what_it_took_and_minus_one_before() {
        let fd = Fd::none();
        assert_eq!(fd.load(Ordering::Relaxed), -1);
        for v in [-1, 0, 3, 1 << 20, i64::MAX, i64::MIN] {
            fd.store(v, Ordering::Relaxed);
            assert_eq!(fd.load(Ordering::Relaxed), v, "{v}");
        }
    }
}
