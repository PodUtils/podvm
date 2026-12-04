//! `run -t`: a pty for the payload, TODO/cli.md T-1760.
//!
//! ⭐ docker's `-t` gives the payload a terminal also where the caller has
//! none: `docker run -t alpine sh -c 'test -t 1'` exits 0 in a pipe. podvm
//! opens `/dev/ptmx` of the host, hands the slave to the payload as its
//! descriptors 0, 1 and 2, and relays: the master to podvm's stdout (the
//! tee of the log, T-1421), and podvm's stdin to the master. Where podvm's
//! stdin is a terminal, the pty takes its window size, and that terminal is
//! raw for the run, so each key goes to the payload once and its echo comes
//! from the pty.
//!
//! With `-i` the slave is the controlling terminal of the payload, as in
//! docker: the payload starts a session of its own and takes the slave
//! (`Fds::ctty` of `pod-enter`, [`session`], TODO/cli.md T-2070, T-2171).
//! A job-control shell then has `/dev/tty`, takes a group of its own and
//! makes it the foreground group, and the line discipline sends the
//! signal of each key to that group.
//! ⚠ With `-t` and no `-i` the slave is the controlling terminal of no
//! process ([`session`]): `isatty`, `ttyname` and the line discipline
//! work; job control of an interactive shell does not.

use std::ffi::{c_int, c_ulong};
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::fs::OpenOptionsExt;
use std::time::Duration;

mod keys;
pub(crate) mod session;

unsafe extern "C" {
    fn ioctl(fd: c_int, req: c_ulong, ...) -> c_int;
}

/// Block in this thread each signal that the waiter of a foreground run
/// forwards (`pod_enter::block_forwarded`, podcrates `v0.80.0`): a
/// process-directed signal then goes to the waiter, not to a relay thread
/// whose default action ends podvm (OR-03 of the outside pass of
/// 2026-11-18). The copy before it took the number of `rt_sigprocmask` of
/// x86_64 (14) on each machine; on aarch64 it is 135.
fn block_forwarded() {
    let mut old = 0u64;
    let _ = podvm_enter::block_forwarded(&mut old);
}

use crate::machine::guest::tty::Raw;

const TIOCGPTN: c_ulong = 0x8004_5430;
const TIOCSPTLCK: c_ulong = 0x4004_5431;
const TIOCGWINSZ: c_ulong = 0x5413;
const TIOCSWINSZ: c_ulong = 0x5414;
const O_NOCTTY: i32 = 0o400;
const TIOCGPTPEER: c_ulong = 0x5441;
const O_RDWR: c_int = 0o2;
const O_CLOEXEC: c_int = 0o2_000_000;

/// The master and the slave of one pty.
pub struct Pty {
    master: std::fs::File,
    slave: OwnedFd,
}

impl Pty {
    /// Open a pty, unlocked, with the window size of podvm's terminal.
    ///
    /// TODO/cli.md T-2181 (QA-B42-01): the `ptmx` of the devpts instance
    /// on `/dev/pts` first, so that the slave is a terminal of that
    /// instance, the one that the tree of a run gets on its `/dev/pts`
    /// (`PtsSource::Caller` of pod-enter, COORD-289). podvm's user
    /// namespace mounts a new instance there
    /// (`podvm_enter::devices`), and a `/dev/ptmx` of the host can be a
    /// bind of another instance (an incus container). Where it does not
    /// open (`ptmxmode=000` of the host, no root), `/dev/ptmx`.
    pub fn open() -> std::io::Result<Pty> {
        Pty::open_at("/dev/pts/ptmx", "/dev/pts").or_else(|_| Pty::open_in("/dev"))
    }

    /// [`Pty::open`] in the devpts instance of `dev` (`dev/pts/ptmx`, or
    /// `dev/ptmx` of the host): `exec -t` into a running container of the
    /// namespace rung takes one of its `/dev/pts`, so that the name of the
    /// slave resolves in the container (TODO/cli.md T-2043).
    pub fn open_in(dev: &str) -> std::io::Result<Pty> {
        let pts = format!("{dev}/pts");
        if dev == "/dev" {
            Pty::open_at("/dev/ptmx", &pts)
        } else {
            Pty::open_at(&format!("{pts}/ptmx"), &pts)
        }
    }

    /// A pty of the `ptmx` at `ptmx`, whose slave has its name in `pts`.
    fn open_at(ptmx: &str, pts: &str) -> std::io::Result<Pty> {
        let master = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .custom_flags(O_NOCTTY)
            .open(ptmx)?;
        let fd = master.as_raw_fd();
        let unlock: c_int = 0;
        let mut n: u32 = 0;
        // SAFETY: both requests take a pointer to an int of the kernel.
        if unsafe { ioctl(fd, TIOCSPTLCK, &unlock) } != 0
            || unsafe { ioctl(fd, TIOCGPTN, &mut n) } != 0
        {
            return Err(std::io::Error::last_os_error());
        }
        // TODO/cli.md T-2181 (QA-B42-01): the slave from the master
        // (`TIOCGPTPEER`, Linux 4.13), not by a name: a name resolves in
        // the devpts instance on `pts`, which can be another one than the
        // instance of the `ptmx` (ENOENT on the QA machine). By the name
        // only where the kernel has no `TIOCGPTPEER`.
        // SAFETY: TIOCGPTPEER takes the flags of the new descriptor.
        let peer = unsafe { ioctl(fd, TIOCGPTPEER, O_RDWR | O_NOCTTY | O_CLOEXEC) };
        let slave: OwnedFd = if peer >= 0 {
            // SAFETY: the kernel gave this new descriptor to this call.
            unsafe { std::os::fd::FromRawFd::from_raw_fd(peer) }
        } else {
            std::fs::OpenOptions::new()
                .read(true)
                .write(true)
                .custom_flags(O_NOCTTY)
                .open(format!("{pts}/{n}"))?
                .into()
        };
        let mut size = [0u16; 4];
        // SAFETY: `struct winsize` is four unsigned shorts.
        if unsafe { ioctl(0, TIOCGWINSZ, size.as_mut_ptr()) } == 0 {
            unsafe { ioctl(fd, TIOCSWINSZ, size.as_ptr()) };
        }
        Ok(Pty { master, slave })
    }

    /// TODO/enter.md T-2002: the slave in raw mode, before a byte goes
    /// through. The command of a run with the init of the image gets a pty
    /// of the devpts of the init, and this one only carries its bytes: in
    /// its first mode it made a second echo, and an end of input that came
    /// before the supervisor was ready became a NUL byte.
    pub fn carry_only(&self) {
        crate::machine::guest::tty::make_raw(self.slave.as_raw_fd());
    }

    /// The master and the slave, for a relay of another kind: the exec
    /// server of a guest sends the bytes of the master in frames
    /// (TODO/cli.md T-2043, `machine::guest::exec`).
    pub fn into_parts(self) -> (std::fs::File, OwnedFd) {
        (self.master, self.slave)
    }

    /// Three descriptors of the slave, for the payload's 0, 1 and 2: the
    /// child closes each host descriptor after its `dup2`, so each needs
    /// its own.
    pub fn slaves(&self) -> std::io::Result<[OwnedFd; 3]> {
        Ok([
            self.slave.try_clone()?,
            self.slave.try_clone()?,
            self.slave.try_clone()?,
        ])
    }

    /// Start the relay. The caller drops the slaves that it passed after
    /// the payload exits, then calls [`Relay::finish`].
    /// PodUtils/podvm#545: stdin reaches the pty only with `stdin` (`-i`), as
    /// docker's `-t` with no `-i` attaches none.
    pub fn relay(self, stdin: bool) -> std::io::Result<Relay> {
        let mut from = self.master.try_clone()?;
        let mut to = self.master;
        // OR-03 of the outside pass of 2026-11-18: with no `-i` podvm relays
        // no input, and the terminal stays cooked, so its interrupt key is a
        // SIGINT of podvm, which the waiter forwards to the payload.
        let raw = stdin.then(Raw::new);
        let (done, wait) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            block_forwarded();
            let mut buf = [0u8; 8192];
            let mut out = std::io::stdout().lock();
            // EIO is the end: no slave is open any more.
            while let Ok(n) = from.read(&mut buf) {
                if n == 0 || out.write_all(&buf[..n]).is_err() {
                    break;
                }
                let _ = out.flush();
            }
            let _ = done.send(());
        });
        std::thread::spawn(move || {
            block_forwarded();
            if !stdin {
                // The master stays open for the payload's writes; no input.
                let _keep = to;
                return;
            }
            let mut buf = [0u8; 4096];
            let mut input = std::io::stdin().lock();
            let mut last: Option<u8> = None;
            while let Ok(n) = input.read(&mut buf) {
                if n == 0 {
                    // TODO/cli.md T-1817: a pty has no half-close, and the
                    // reader keeps a clone of the master, so the payload
                    // never read 0. The end of input of a terminal is VEOF:
                    // one at the start of a line, and one more after a
                    // partial line, which the first only delivers. A fresh
                    // pty's VEOF is 0x04.
                    let _ = to.write_all(crate::machine::guest::tty::end_of_input(last));
                    break;
                }
                if send(&mut to, &buf[..n]).is_err() {
                    break;
                }
                last = Some(buf[n - 1]);
            }
            // OR-B38-13 (TODO/cli.md T-2070): the master stays open until
            // podvm exits, as it does while a terminal gives keys. The
            // close of the last master hangs the pty up, and the kernel
            // sends SIGHUP to the session of the pty: the payload's
            // (`session`, T-2171), podvm's before. After a pipe on stdin
            // ended, the reader closed the last master after the payload:
            // podvm ended with 129 before its record, and `run --rm` left
            // it `Dead`.
            std::mem::forget(to);
        });
        Ok(Relay {
            slave: self.slave,
            wait,
            raw,
        })
    }
}

/// The payload of the run, for the interrupt key (0: none yet).
static PAYLOAD: std::sync::atomic::AtomicI64 = std::sync::atomic::AtomicI64::new(0);

/// The pid of the payload, as the entry gave it.
pub fn set_payload(pid: i64) {
    PAYLOAD.store(pid, std::sync::atomic::Ordering::Relaxed);
}

/// The procfs of the root of a container whose PID namespace `exec`
/// joined (T-2052): the processes of the interrupt key are read there.
pub fn set_proc(proc: std::path::PathBuf) {
    let _ = keys::PROC.set(proc);
}

/// The outside pass of 2026-11-18, OQ-02 (TODO/cli.md T-1970): where the
/// slave is the controlling terminal of a session (the payload's,
/// [`session`]), each byte goes to the pty, and the line discipline sends
/// the signal of a key to the foreground group of that session, as a
/// terminal does. Where it is the terminal of no session (before the
/// payload took it, or where `pod-enter` could not give it), the line
/// discipline signals no process: where the pty has `ISIG`, podvm takes
/// the byte of each key of [`keys::KEYS`] (`VINTR`, `VQUIT`) out of the
/// input and sends its signal to the processes of the payload, as a
/// terminal sends it to its foreground process group ([`keys::signal`],
/// OQ-05 of the sixth pass, T-2052). A raise on podvm itself reached the
/// relay thread, which does not block SIGINT, and ended podvm and its
/// payload with it (OR-02 of the second pass). A payload that turns
/// `ISIG` off (an editor) gets the byte.
fn send(to: &mut std::fs::File, mut input: &[u8]) -> std::io::Result<()> {
    if has_session(to.as_raw_fd()) {
        return to.write_all(input);
    }
    while !input.is_empty() {
        let keys = keys_of(to.as_raw_fd());
        let at = input
            .iter()
            .position(|b| keys.iter().any(|(k, _)| *k != 0 && k == b));
        let Some(at) = at else {
            return to.write_all(input);
        };
        to.write_all(&input[..at])?;
        let pid = PAYLOAD.load(std::sync::atomic::Ordering::Relaxed);
        if pid > 0
            && let Some((_, sig)) = keys.iter().find(|(k, _)| *k == input[at])
        {
            keys::signal(pid, *sig);
        }
        input = &input[at + 1..];
    }
    Ok(())
}

/// True where the slave of the master `fd` is the controlling terminal of
/// a session. `TIOCGSID` on a master reads the session of its slave, and
/// gives `ENOTTY` where no session has it; the number can be 0 where the
/// session is outside the PID namespace of podvm, so only the success
/// counts.
fn has_session(fd: c_int) -> bool {
    const TIOCGSID: c_ulong = 0x5429;
    let mut sid: c_int = 0;
    // SAFETY: TIOCGSID writes one int.
    unsafe { ioctl(fd, TIOCGSID, &mut sid) == 0 }
}

/// The byte and the signal of each key of [`keys::KEYS`] of the pty of
/// `fd`, where its `ISIG` is on; byte 0 (no key) where it is off, where
/// `TCGETS` fails, or where the pty has no such key.
fn keys_of(fd: c_int) -> [(u8, c_int); 2] {
    const TCGETS: c_ulong = 0x5401;
    const ISIG: u32 = 0o1;
    // `struct termios` of the kernel: four flags, the line, 19 controls.
    let mut t = [0u8; 4 * 4 + 1 + 19];
    let [(a, sa), (b, sb)] = keys::KEYS;
    // SAFETY: TCGETS writes one `struct termios` of 36 bytes.
    let on = unsafe { ioctl(fd, TCGETS, t.as_mut_ptr()) } == 0
        && u32::from_ne_bytes([t[12], t[13], t[14], t[15]]) & ISIG != 0;
    let key = |i: usize| if on { t[17 + i] } else { 0 };
    [(key(a), sa), (key(b), sb)]
}

/// The VEOF character of a fresh pty (`^D`).
#[cfg(test)]
const VEOF: u8 = 0x04;

/// The relay of a running payload.
pub struct Relay {
    slave: OwnedFd,
    wait: std::sync::mpsc::Receiver<()>,
    raw: Option<Raw>,
}

impl Relay {
    /// Drain the output of the payload after it exited, for at most two
    /// seconds: a process of the payload's tree that still holds the slave
    /// keeps the master open, and podvm does not wait for it.
    pub fn finish(self) {
        drop(self.slave);
        let _ = self.wait.recv_timeout(Duration::from_secs(2));
        drop(self.raw);
    }
}

/// A descriptor of the slave as the raw number that `Fds::pass` takes; the
/// caller keeps the `OwnedFd` until the payload exits.
pub fn raw(fd: &OwnedFd) -> i64 {
    i64::from(fd.as_raw_fd())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::fd::FromRawFd;

    #[test]
    fn a_pty_gives_a_terminal_to_its_slave() {
        let Ok(p) = Pty::open() else {
            eprintln!("T-1760: /dev/ptmx does not open here; skipped");
            return;
        };
        let [a, b, c] = p.slaves().unwrap();
        unsafe extern "C" {
            fn isatty(fd: c_int) -> c_int;
        }
        for fd in [&a, &b, &c] {
            assert_eq!(unsafe { isatty(fd.as_raw_fd()) }, 1);
        }
        let mut f = unsafe { std::fs::File::from_raw_fd(std::os::fd::IntoRawFd::into_raw_fd(a)) };
        f.write_all(b"hi\n").unwrap();
        let mut m = p.master.try_clone().unwrap();
        // Under load one read can give part of the line before the line
        // discipline sends the rest (checks of 2026-11-18): read to 4 bytes.
        let mut buf = [0u8; 16];
        let mut n = 0;
        for _ in 0..8 {
            n += m.read(&mut buf[n..]).unwrap();
            if n >= 4 {
                break;
            }
        }
        assert_eq!(&buf[..n], b"hi\r\n", "the line discipline maps NL to CR NL");
    }

    /// T-2052 (OQ-05): the keys that send a signal, as a fresh pty gives
    /// them: `^C` is SIGINT and `^\\` is SIGQUIT, and with `ISIG` off none.
    #[test]
    fn the_keys_of_a_fresh_pty_are_intr_and_quit() {
        let Ok(p) = Pty::open() else {
            eprintln!("T-1760: /dev/ptmx does not open here; skipped");
            return;
        };
        let fd = p.master.as_raw_fd();
        assert_eq!(keys_of(fd), [(0x03, 2), (0x1c, 3)]);
        crate::machine::guest::tty::make_raw(p.slave.as_raw_fd());
        assert_eq!(keys_of(fd), [(0, 2), (0, 3)], "raw: no ISIG");
    }

    /// T-2171: the relay passes each key to a pty that is the controlling
    /// terminal of a session, and takes the keys out where it is the
    /// terminal of none: a fresh pty has no session, and a child that
    /// leads a session of its own and takes the slave gives it one.
    #[test]
    fn a_pty_has_a_session_once_a_child_takes_it() {
        use std::os::unix::process::CommandExt;
        let Ok(p) = Pty::open() else {
            eprintln!("T-1760: /dev/ptmx does not open here; skipped");
            return;
        };
        let fd = p.master.as_raw_fd();
        assert!(!has_session(fd), "a fresh pty");
        unsafe extern "C" {
            fn setsid() -> c_int;
        }
        const TIOCSCTTY: c_ulong = 0x540E;
        let [a, _b, _c] = p.slaves().unwrap();
        let mut cmd = std::process::Command::new("/bin/sh");
        cmd.args(["-c", "sleep 5"])
            .stdin(std::process::Stdio::from(a));
        // SAFETY: the hook makes two system calls on descriptor 0.
        unsafe {
            cmd.pre_exec(|| {
                if setsid() < 0 || ioctl(0, TIOCSCTTY, 0) != 0 {
                    return Err(std::io::Error::last_os_error());
                }
                Ok(())
            })
        };
        let Ok(mut child) = cmd.spawn() else {
            eprintln!("T-2171: no /bin/sh, or the session was refused here; skipped");
            return;
        };
        let held = has_session(fd);
        let _ = child.kill();
        let _ = child.wait();
        assert!(held, "the child leads a session with the slave");
    }

    /// TODO/cli.md T-1817: VEOF written to the master is the end of input
    /// of the slave: after a full line one gives a read of 0, and after a
    /// partial line the first delivers the line and the second gives 0.
    #[test]
    fn veof_ends_the_input_of_the_slave() {
        let Ok(p) = Pty::open() else {
            eprintln!("T-1760: /dev/ptmx does not open here; skipped");
            return;
        };
        let [a, _b, _c] = p.slaves().unwrap();
        let mut slave =
            unsafe { std::fs::File::from_raw_fd(std::os::fd::IntoRawFd::into_raw_fd(a)) };
        let mut m = p.master.try_clone().unwrap();
        let mut buf = [0u8; 64];
        m.write_all(b"line\n").unwrap();
        m.write_all(&[VEOF]).unwrap();
        assert_eq!(slave.read(&mut buf).unwrap(), 5, "the line");
        assert_eq!(
            slave.read(&mut buf).unwrap(),
            0,
            "VEOF at the start of a line"
        );
        m.write_all(b"part").unwrap();
        m.write_all(&[VEOF, VEOF]).unwrap();
        assert_eq!(slave.read(&mut buf).unwrap(), 4, "the partial line");
        assert_eq!(slave.read(&mut buf).unwrap(), 0, "the second VEOF");
    }
}
