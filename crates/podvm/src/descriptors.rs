//! TODO/enter.md T-2246: no descriptor of the caller reaches a payload.
//!
//! A shell that runs podvm can hold a descriptor of 3 or above (a lock of
//! `flock(1)`, a pipe of a harness, a file of `exec 3>`). `execve` keeps it,
//! so each payload read it as its own, as `ls /proc/self/fd` showed. docker
//! gives a payload the descriptors 0, 1 and 2 only. podvm marks each
//! descriptor from 3 as close-on-exec before any other step. Its own later
//! opens are close-on-exec or handed on by name (`Fds::pass`, the memo on
//! 17), and podvm itself still reads and writes the marked ones.

unsafe extern "C" {
    fn syscall(n: i64, ...) -> i64;
}

/// Set close-on-exec on each descriptor from 3 (`close_range` with
/// `CLOSE_RANGE_CLOEXEC`, Linux 5.11); an older kernel gets one `fcntl`
/// for each entry of `/proc/self/fd`. Where neither works, nothing is
/// changed and the payload sees the descriptors, as before.
pub fn keep_here() {
    const CLOSE_RANGE: i64 = 436;
    const CLOSE_RANGE_CLOEXEC: u32 = 4;
    // SAFETY: three integers; the call changes a flag of each descriptor.
    if unsafe { syscall(CLOSE_RANGE, 3u32, u32::MAX, CLOSE_RANGE_CLOEXEC) } == 0 {
        return;
    }
    let Ok(entries) = std::fs::read_dir("/proc/self/fd") else {
        return;
    };
    let fds: Vec<i64> = entries
        .flatten()
        .filter_map(|e| e.file_name().to_string_lossy().parse().ok())
        .filter(|fd| *fd > 2)
        .collect();
    for fd in fds {
        const F_SETFD: u64 = 2;
        const FD_CLOEXEC: u64 = 1;
        let _ = podvm_probe::sys::fcntl(fd, F_SETFD, FD_CLOEXEC);
    }
}
