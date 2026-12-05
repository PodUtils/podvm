//! TODO/enter.md T-2195: the calls that wait under a mask of their own
//! (`rt_sigsuspend`, `ppoll`, `pselect6`, `epoll_pwait`, `epoll_pwait2`,
//! `io_pgetevents`).
//!
//! ⛔ The handler makes such a call for the payload, so a signal that the
//! call's mask lets through stops podvm's code, and `signals::defer` blocks
//! it in the frame of the SIGSYS and queues it again. The SIGSYS frame then
//! held the payload's mask from before the call, which blocks the signal:
//! the call returned EINTR, the payload's handler did not run, and the next
//! call of the loop got the same signal again. `timeout 2 sleep 10` of
//! coreutils (a loop of `waitpid` and `sigsuspend` with SIGALRM blocked
//! outside it) spun so until its child ended, and exited 0 after 10 s.
//!
//! So where such a call returns EINTR and a signal that its mask lets
//! through is pending, the SIGSYS frame takes the call's mask: the kernel
//! delivers the signal in the payload's code at the return, as it does at
//! the end of the call in a native run. A native run gives the payload's
//! handler the mask from before the call in its frame, so that its return
//! restores that mask. [`at_delivery`] writes that mask into the frame of
//! the first handler that runs at the instruction after the call.

use core::sync::atomic::{AtomicI64, AtomicU64, Ordering};

use crate::handler::reg;
use crate::signals::SYS_BIT;
use crate::sys::{nr, sc6};

const EINTR: i64 = 4;
const RT_SIGSUSPEND: i64 = 130;
const PSELECT6: i64 = 270;
const PPOLL: i64 = 271;
const EPOLL_PWAIT: i64 = 281;
const IO_PGETEVENTS: i64 = 333;
const EPOLL_PWAIT2: i64 = 441;
const PROCESS_VM_READV: i64 = 310;
/// `uc_sigmask` in the x86_64 ucontext.
const UC_MASK: usize = 296;

/// The returns that wait for their handler: the thread, the payload's
/// RIP and RSP at the return, and the mask from before the call. A thread
/// has one at most; 0 is a free slot.
const SLOTS: usize = 64;
static TID: [AtomicI64; SLOTS] = [const { AtomicI64::new(0) }; SLOTS];
static RIP: [AtomicI64; SLOTS] = [const { AtomicI64::new(0) }; SLOTS];
static RSP: [AtomicI64; SLOTS] = [const { AtomicI64::new(0) }; SLOTS];
static MASK: [AtomicU64; SLOTS] = [const { AtomicU64::new(0) }; SLOTS];

/// Where the call `n` takes a mask of its own: the address of its
/// sigset, else `None`. `pselect6` and `io_pgetevents` give it in a struct
/// of a pointer and a size.
pub(crate) fn mask_arg(n: i64, a: [i64; 6]) -> Option<i64> {
    let (p, size) = match n {
        RT_SIGSUSPEND => (a[0], a[1]),
        PPOLL => (a[3], a[4]),
        EPOLL_PWAIT | EPOLL_PWAIT2 => (a[4], a[5]),
        PSELECT6 | IO_PGETEVENTS => {
            let mut s = [0i64; 2];
            if a[5] == 0 || !read(a[5], &mut s) {
                return None;
            }
            (s[0], s[1])
        }
        _ => return None,
    };
    (p != 0 && size == 8).then_some(p)
}

/// Read `out` from `addr` of this process; false where a page cannot be
/// read. ⛔ Another thread of the payload can unmap the memory after the
/// kernel read it: `process_vm_readv` answers EFAULT, a load would fault.
fn read<const N: usize>(addr: i64, out: &mut [i64; N]) -> bool {
    let len = (N * 8) as i64;
    let local = [out.as_mut_ptr() as i64, len];
    let remote = [addr, len];
    // SAFETY: getpid takes no argument; process_vm_readv writes at most
    // `len` bytes into `out`.
    let r = unsafe {
        let pid = sc6(nr::GETPID, 0, 0, 0, 0, 0, 0);
        sc6(
            PROCESS_VM_READV,
            pid,
            local.as_ptr() as i64,
            1,
            remote.as_ptr() as i64,
            1,
            0,
        )
    };
    r == len
}

/// After the call `n` of the SIGSYS frame `uc` returned `r`: where it is a
/// call of a mask of its own that a signal stopped, and a signal that this
/// mask lets through is pending, give the frame that mask and keep the
/// payload's mask for [`at_delivery`].
///
/// # Safety
/// `uc` is the frame of this SIGSYS.
pub(crate) unsafe fn after_call(n: i64, a: [i64; 6], r: i64, uc: *mut u8) {
    if r != -EINTR {
        return;
    }
    let Some(p) = mask_arg(n, a) else { return };
    let mut set = [0i64; 1];
    if !read(p, &mut set) {
        return;
    }
    let temp = set[0] as u64 & !SYS_BIT;
    let mut pending = 0u64;
    // SAFETY: a set that lives for the call.
    unsafe {
        sc6(
            nr::RT_SIGPENDING,
            &mut pending as *mut u64 as i64,
            8,
            0,
            0,
            0,
            0,
        )
    };
    if pending & !temp & !SYS_BIT == 0 {
        return;
    }
    // SAFETY: the mask and the registers of this frame.
    unsafe {
        let m = uc.add(UC_MASK) as *mut u64;
        let g = uc.add(reg::OFFSET) as *const i64;
        keep(*g.add(reg::RIP), *g.add(reg::RSP), *m);
        *m = temp;
    }
}

/// Keep `mask` for the handler that runs at `rip` and `rsp` of this
/// thread. Where no slot is free, the payload's handler returns to the
/// call's mask: the signal still runs its handler.
fn keep(rip: i64, rsp: i64, mask: u64) {
    // SAFETY: gettid takes no argument.
    let tid = unsafe { sc6(nr::GETTID, 0, 0, 0, 0, 0, 0) };
    let slot = (0..SLOTS)
        .find(|&i| TID[i].load(Ordering::Acquire) == tid)
        .or_else(|| {
            (0..SLOTS).find(|&i| {
                TID[i]
                    .compare_exchange(0, tid, Ordering::AcqRel, Ordering::Relaxed)
                    .is_ok()
            })
        });
    if let Some(i) = slot {
        RIP[i].store(rip, Ordering::Relaxed);
        RSP[i].store(rsp, Ordering::Relaxed);
        MASK[i].store(mask, Ordering::Relaxed);
    }
}

/// In the wrapper of a payload's handler, before it runs: where the frame
/// `uc` is the first one at the return of a call of [`after_call`] (its
/// RIP and RSP are those of the return; a later signal's frame is at the
/// handler), give it the payload's mask from before the call.
///
/// # Safety
/// `uc` is the kernel's frame of a signal.
pub(crate) unsafe fn at_delivery(uc: *mut u8) {
    if TID.iter().all(|t| t.load(Ordering::Relaxed) == 0) {
        return;
    }
    // SAFETY: gettid takes no argument.
    let tid = unsafe { sc6(nr::GETTID, 0, 0, 0, 0, 0, 0) };
    let Some(i) = (0..SLOTS).find(|&i| TID[i].load(Ordering::Acquire) == tid) else {
        return;
    };
    // SAFETY: the registers and the mask of the frame.
    unsafe {
        let g = uc.add(reg::OFFSET) as *const i64;
        if *g.add(reg::RIP) != RIP[i].load(Ordering::Relaxed)
            || *g.add(reg::RSP) != RSP[i].load(Ordering::Relaxed)
        {
            return;
        }
        *(uc.add(UC_MASK) as *mut u64) = MASK[i].load(Ordering::Relaxed) & !SYS_BIT;
    }
    TID[i].store(0, Ordering::Release);
}
