//! TODO/cli.md T-2263 (QA-B46-02): a SIGTERM, a SIGHUP or a SIGINT of
//! `save -o F` while it writes removes the temporary file beside F, then
//! the signal ends podvm as before (the shell reads 128 + the signal). F
//! stays as it was. A SIGKILL cannot be caught: its temporary file stays
//! (`docs/limits.md`, the help of `save`).
//!
//! The handler does only what is safe in a signal: one `unlink` of a path
//! that was made before the signal could come, then the default action.

use std::ffi::{c_char, CString};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;
use std::sync::atomic::{AtomicPtr, Ordering};

const SIGHUP: i32 = 1;
const SIGINT: i32 = 2;
const SIGTERM: i32 = 15;
/// The signals that end a save and remove its temporary file.
pub(super) const SIGNALS: [i32; 3] = [SIGHUP, SIGINT, SIGTERM];

const SIG_DFL: usize = 0;
const SIG_IGN: usize = 1;
const SIG_ERR: usize = usize::MAX;

unsafe extern "C" {
    fn signal(sig: i32, handler: usize) -> usize;
    fn raise(sig: i32) -> i32;
    fn unlink(path: *const c_char) -> i32;
}

/// The temporary file that a signal removes; null where none.
static PATH: AtomicPtr<c_char> = AtomicPtr::new(std::ptr::null_mut());

extern "C" fn on_signal(sig: i32) {
    let p = PATH.swap(std::ptr::null_mut(), Ordering::SeqCst);
    // SAFETY: `p` is a C string that `arm` leaked and that only `Drop`
    // frees, after it took the pointer; unlink, signal and raise are
    // async-signal-safe. The signal stays blocked until the handler
    // returns, so the default action comes then.
    unsafe {
        if !p.is_null() {
            unlink(p);
        }
        signal(sig, SIG_DFL);
        raise(sig);
    }
}

/// While it lives, SIGHUP, SIGINT and SIGTERM remove the temporary file.
/// A signal that the caller ignored (`nohup`) stays ignored. At the drop
/// each signal gets its old action back.
pub(super) struct Removal {
    old: [usize; 3],
}

/// Remove `temp` at SIGHUP, SIGINT and SIGTERM until the drop.
pub(super) fn arm(temp: &Path) -> Removal {
    let mut old = [SIG_ERR; 3];
    // A path with a NUL byte cannot be made, so `new_temp_file` gave none.
    let Ok(c) = CString::new(temp.as_os_str().as_bytes()) else {
        return Removal { old };
    };
    let prev = PATH.swap(c.into_raw(), Ordering::SeqCst);
    free(prev);
    for (slot, sig) in old.iter_mut().zip(SIGNALS) {
        // SAFETY: a handler that is safe in a signal, for a signal that
        // can be caught.
        *slot = unsafe { signal(sig, on_signal as *const () as usize) };
        if *slot == SIG_IGN {
            // SAFETY: the old action, put back.
            unsafe { signal(sig, SIG_IGN) };
        }
    }
    Removal { old }
}

fn free(p: *mut c_char) {
    if !p.is_null() {
        // SAFETY: `p` came from `CString::into_raw` in `arm`, and the swap
        // that returned it made this the only owner.
        drop(unsafe { CString::from_raw(p) });
    }
}

impl Drop for Removal {
    fn drop(&mut self) {
        for (old, sig) in self.old.into_iter().zip(SIGNALS) {
            if old != SIG_ERR {
                // SAFETY: the action that `arm` replaced.
                unsafe { signal(sig, old) };
            }
        }
        free(PATH.swap(std::ptr::null_mut(), Ordering::SeqCst));
    }
}
