//! The payload's stdout, teed to the container log of a foreground run.

/// The payload's stdout, teed to the container log.
///
/// fd 1 is redirected into a pipe whose reader is a pump thread writing
/// every byte to the saved stdout and to the log file, so the payload
/// still owns stdout while `logs` reads the same bytes afterwards.
/// Restored by [`untee`] before the record is finalized, so no byte is
/// still in flight when `logs` runs.
///
/// ⚠ The payload's stdout becomes a pipe, which `isatty` answers
/// differently from a terminal. That is the cost of foreground records,
/// stated here rather than hidden: docker pays it too, for the same
/// reason.
pub(super) struct Tee {
    /// The descriptor the tee took over: fd 1 for a run.
    pub(super) fd: i64,
    pub(super) saved: i64,
    /// The pump; none for a descriptor that shares the pipe of another.
    pub(super) handle: Option<std::thread::JoinHandle<()>>,
}

/// TODO/supervise.md T-1806: stdout AND stderr into the one log. stderr
/// only reached the terminal, and a payload that wrote to stderr left
/// nothing in the log.
///
/// TODO/cli.md T-2087 (OR-B40-20): where podvm's stdout and stderr are one
/// destination ([`one_destination`]: a terminal, `2>&1`), one pipe and one
/// pump carry both, so the log keeps the order of the writes, as the log
/// of `run -d` does. Else each stream has its own pipe and pump, and the
/// order between the two streams in the log is the order of the reads of
/// the pumps, which can differ from the order of the writes: two pipes
/// carry no order between them (docker's two pipes neither).
pub(super) fn tee_output_to(log_path: &std::path::Path) -> Result<Vec<Tee>, String> {
    let one = one_destination(1, 2);
    let out = tee_fd_to(1, log_path)?;
    let err = if one {
        alias_fd(2, 1)
    } else {
        tee_fd_to(2, log_path)
    };
    match err {
        Ok(err) => Ok(vec![out, err]),
        Err(why) => {
            untee(out);
            Err(why)
        }
    }
}

/// Whether podvm's descriptors `a` and `b` write to one destination: one
/// open file description (`kcmp`), or one inode of a terminal, a device,
/// a pipe or a socket, which have no offset. Each other pair, and a pair
/// that `fstat` or `kcmp` cannot read (a kernel with no `kcmp`), is two.
pub(super) fn one_destination(a: i64, b: i64) -> bool {
    use std::os::unix::fs::{FileTypeExt, MetadataExt};
    use std::os::unix::io::FromRawFd;
    let meta = |fd: i64| {
        // SAFETY: borrowed for one `fstat`, never closed (ManuallyDrop).
        let f = std::mem::ManuallyDrop::new(unsafe { std::fs::File::from_raw_fd(fd as i32) });
        f.metadata().ok()
    };
    let (Some(ma), Some(mb)) = (meta(a), meta(b)) else {
        return false;
    };
    if (ma.dev(), ma.ino()) != (mb.dev(), mb.ino()) {
        return false;
    }
    let t = ma.file_type();
    if t.is_char_device() || t.is_fifo() || t.is_socket() {
        return true;
    }
    const KCMP_FILE: u64 = 0;
    let me = podvm_probe::sys::getpid() as u64;
    // SAFETY: kcmp reads no memory of this process.
    let r = unsafe {
        podvm_probe::sys::sys(
            podvm_probe::sys::SYS_KCMP,
            [me, me, KCMP_FILE, a as u64, b as u64, 0],
        )
    };
    matches!(r, Ok(0))
}

/// `fd` writes into the pipe of the tee on `onto`, until [`untee`]; the
/// pump of `onto` reads both.
pub(super) fn alias_fd(fd: i64, onto: i64) -> Result<Tee, String> {
    let saved = podvm_probe::sys::dup_cloexec(fd)
        .map_err(|e| format!("dup of stderr: {} ({})", e.name(), e.0))?;
    if let Err(e) = podvm_probe::sys::dup2(onto, fd) {
        let _ = podvm_probe::sys::close(saved);
        return Err(format!("dup2 of stderr: {} ({})", e.name(), e.0));
    }
    Ok(Tee {
        fd,
        saved,
        handle: None,
    })
}

/// The tee of [`tee_stdout_to`] on any descriptor `fd`. The run tees fd
/// 1; the tests tee a pipe of their own, so they never take the stdout
/// of the test process.
pub(super) fn tee_fd_to(fd: i64, log_path: &std::path::Path) -> Result<Tee, String> {
    use std::os::unix::io::FromRawFd;
    let mut pipe = [0i32; 2];
    podvm_probe::sys::pipe2(&mut pipe, podvm_probe::sys::O_CLOEXEC)
        .map_err(|e| format!("pipe: {} ({})", e.name(), e.0))?;
    // ⛔ CLOEXEC on both ends: the payload must not inherit the reader
    // (it would hold the pipe open past its own stdout and the pump
    // would never see EOF), and the saved stdout must not leak into it
    // either. `dup2` below clears the flag on fd 1 itself, which is the
    // one descriptor the payload is meant to keep.
    let saved = podvm_probe::sys::dup_cloexec(fd)
        .map_err(|e| format!("dup of stdout: {} ({})", e.name(), e.0))?;
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(log_path)
        .map_err(|e| format!("{}: {e}", log_path.display()))?;
    // SAFETY: both descriptors were just created and are owned here; the
    // reader moves into the pump thread, the writer is closed below once
    // fd 1 carries the pipe.
    let reader = unsafe { std::fs::File::from_raw_fd(pipe[0]) };
    let writer = pipe[1] as i64;
    if let Err(e) = podvm_probe::sys::dup2(writer, fd) {
        let _ = podvm_probe::sys::close(writer);
        let _ = podvm_probe::sys::close(saved);
        return Err(format!("dup2 of stdout: {} ({})", e.name(), e.0));
    }
    let _ = podvm_probe::sys::close(writer);
    // SAFETY: as above; wrapped so the pump never closes it (the restore
    // below owns that close, and a double close would take an unrelated
    // reused descriptor with it). ⛔ TODO/enter.md T-1700: the restore
    // closes it only after the pump ends.
    let out = unsafe { std::mem::ManuallyDrop::new(std::fs::File::from_raw_fd(saved as i32)) };
    // ⛔ TODO/supervise.md T-1708: a signal mask is per thread, and the
    // waiter of `pod-enter` blocks SIGINT and SIGTERM in its own thread to
    // read them from a signalfd. A thread that leaves them unblocked takes
    // the signal with the default action: podvm ended 143, and the tree ran on.
    let handle = std::thread::spawn(move || {
        let mut old = 0u64;
        // T-2001 OP-05: each signal that the waiter forwards, the one list of
        // podcrates (`pod_enter::block_forwarded`, `v0.80.0`).
        let _ = podvm_enter::block_forwarded(&mut old);
        // PodUtils/podvm#534: a reader that closed stdout (`| head -1`) sent
        // SIGPIPE to this thread, and its default action ended podvm before
        // the record and `--rm`. Blocked here only (an ignored signal would
        // pass to the payload through `execve`), the write gives EPIPE.
        let _ = podvm_probe::sys::sigblock(1 << (SIGPIPE - 1), &mut old);
        pump(reader, out, log)
    });
    Ok(Tee {
        fd,
        saved,
        handle: Some(handle),
    })
}

/// The number of SIGPIPE on Linux.
const SIGPIPE: u64 = 13;

/// The pump behind [`tee_stdout_to`]: every byte to the saved stdout and
/// to the log, until EOF or a read error. Best-effort by design: the
/// payload's exit code is the verdict, and a logging failure must never
/// move it.
fn pump(
    mut reader: std::fs::File,
    mut out: std::mem::ManuallyDrop<std::fs::File>,
    mut log: std::fs::File,
) {
    use std::io::Read;
    let mut buf = [0u8; 65536];
    loop {
        match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => {
                let sent = std::io::Write::write_all(&mut *out, &buf[..n]);
                let _ = std::io::Write::write_all(&mut log, &buf[..n]);
                // PodUtils/podvm#534: the reader of stdout left. The pump
                // stops and closes its end of the pipe, so the payload gets
                // the broken pipe too, as in a pipeline with no podvm, and
                // the run ends with its record and its `--rm`.
                if sent
                    .as_ref()
                    .is_err_and(|e| e.kind() == std::io::ErrorKind::BrokenPipe)
                {
                    break;
                }
            }
            Err(_) => break,
        }
    }
    let _ = std::io::Write::flush(&mut *out);
    let _ = std::io::Write::flush(&mut log);
}

/// Restore stdout and join the pump. Runs before the record is
/// finalized, so `logs` never races bytes still in flight.
///
/// ⛔ TODO/enter.md T-1700. The order is the contract: the `dup2` closes
/// the last writer of the pipe that podvm holds, so the pump reads the
/// bytes that remain and then EOF; the join waits for those writes; the
/// close of the saved descriptor comes last. The pump writes to the saved
/// descriptor. A close before the join made each write after it fail
/// with EBADF, which the pump ignores: a payload that wrote and exited
/// just before the restore lost its output, and the run exited 0.
pub(super) fn untee(tee: Tee) {
    let _ = podvm_probe::sys::dup2(tee.saved, tee.fd);
    if let Some(h) = tee.handle {
        let _ = h.join();
    }
    let _ = podvm_probe::sys::close(tee.saved);
}
