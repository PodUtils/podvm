//! The guest side of the exec port: `podvm guest-channel exec` serves one
//! command at a time (TODO/machine.md T-1750), with a pty of the guest for
//! `exec -t` and the stdin of the host for `exec -i` (TODO/cli.md T-2043).
//! The wire is in the head of [`super`].

use std::io::{Read, Write};
use std::os::fd::{AsRawFd, OwnedFd};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{mpsc, Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use super::{frame, read_frame, PORT_NAME};
use crate::lifecycle::Ids;

/// How long the output of a pty can still come after its command ended:
/// a process that the command left behind can hold the slave, and the
/// answer does not wait for it.
const PTY_DRAIN: Duration = Duration::from_secs(1);

unsafe extern "C" {
    fn setsid() -> i32;
    fn ioctl(fd: i32, req: u64, ...) -> i32;
    fn kill(pid: i32, sig: i32) -> i32;
    fn signal(sig: i32, handler: usize) -> usize;
    fn mount(
        src: *const std::ffi::c_char,
        target: *const std::ffi::c_char,
        fstype: *const std::ffi::c_char,
        flags: u64,
        data: *const u8,
    ) -> i32;
}

const TIOCSCTTY: u64 = 0x540e;
const TIOCSWINSZ: u64 = 0x5414;
const SIGHUP: i32 = 1;
const SIG_DFL: usize = 0;

/// One request, as the host wrote it.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Req {
    pub argv: Vec<String>,
    pub env: Vec<String>,
    pub workdir: Option<String>,
    pub tty: bool,
    pub stdin: bool,
    pub size: Option<(u16, u16)>,
    /// The `-u` of `exec` (TODO/enter.md T-2302).
    pub user: Option<String>,
}

/// The request of `line`. A line that is not a request of podvm gives no
/// command, and the answer is a refusal.
pub(super) fn parse(line: &[u8]) -> Req {
    let v: serde_json::Value = serde_json::from_slice(line).unwrap_or_default();
    let strings = |k: &str| -> Vec<String> {
        v[k].as_array()
            .map(|a| {
                a.iter()
                    .filter_map(|x| x.as_str().map(String::from))
                    .collect()
            })
            .unwrap_or_default()
    };
    let side = |k: &str| {
        v[k].as_u64()
            .and_then(|n| u16::try_from(n).ok())
            .filter(|n| *n > 0)
    };
    Req {
        argv: strings("argv"),
        env: strings("env"),
        workdir: v["workdir"]
            .as_str()
            .filter(|d| !d.is_empty())
            .map(String::from),
        tty: v["tty"].as_bool().unwrap_or(false),
        stdin: v["stdin"].as_bool().unwrap_or(false),
        size: side("rows").zip(side("cols")),
        user: v["user"].as_str().map(String::from),
    }
}

/// The answer of one command. After its `X` it is closed: a thread of the
/// command then writes nothing into the stream of the next command.
#[derive(Clone)]
struct Out(Arc<Mutex<Option<std::fs::File>>>);

impl Out {
    fn new(port: Option<std::fs::File>) -> Out {
        Out(Arc::new(Mutex::new(port)))
    }

    /// Send one frame; false where the answer is closed or the host left.
    fn send(&self, tag: u8, b: &[u8]) -> bool {
        match self.0.lock().as_deref_mut() {
            Ok(Some(f)) => f.write_all(&frame(tag, b)).is_ok(),
            _ => false,
        }
    }

    /// Send the exit code, once, and close the answer.
    fn end(&self, code: i32) {
        if let Ok(mut g) = self.0.lock()
            && let Some(mut f) = g.take()
        {
            f.write_all(&frame(b'X', &code.to_be_bytes())).unwrap_or(());
        }
    }

    fn open(&self) -> bool {
        self.0.lock().is_ok_and(|g| g.is_some())
    }
}

/// Where the stdin of the host goes.
enum Sink {
    None,
    Pipe(ChildStdin),
    Pty(std::fs::File),
}

/// A command that runs: its waiter sends the exit code.
struct Job {
    waiter: JoinHandle<()>,
    sink: Sink,
    pid: i32,
}

/// A devpts on `/dev/pts` where the guest has none (podvm's init and
/// systemd mount one, TODO/machine.md T-2270; a mount of the image can
/// hide it). A failure stays silent: the open of the pty after
/// it names the fault.
fn devpts() {
    if Path::new("/dev/pts/ptmx").exists() {
        return;
    }
    let _ = std::fs::create_dir_all("/dev/pts");
    // SAFETY: each pointer is a string with its NUL, alive for the call.
    unsafe {
        mount(
            c"devpts".as_ptr(),
            c"/dev/pts".as_ptr(),
            c"devpts".as_ptr(),
            0,
            c"mode=0620,ptmxmode=0666".as_ptr().cast(),
        );
    }
}

/// The exit code of a status: its code, or 128 and the signal.
fn code_of(status: std::io::Result<std::process::ExitStatus>) -> i32 {
    use std::os::unix::process::ExitStatusExt;
    match status {
        Ok(s) => s.code().unwrap_or_else(|| 128 + s.signal().unwrap_or(0)),
        Err(_) => 125,
    }
}

/// Copy `r` to the answer as frames of `tag` to its end or an error (EIO
/// of a pty master whose slave closed), then signal `done`.
fn pump(mut r: impl Read + Send + 'static, tag: u8, out: Out, done: mpsc::Sender<()>) {
    std::thread::spawn(move || {
        let mut buf = vec![0u8; 64 << 10];
        while let Ok(n) = r.read(&mut buf) {
            if n == 0 || !out.send(tag, &buf[..n]) {
                break;
            }
        }
        let _ = done.send(());
    });
}

/// The command of `req` with a pty of the guest: the slave is its
/// controlling terminal on 0, 1 and 2, in a session of its own.
fn spawn_tty(req: &Req, mut cmd: Command) -> std::io::Result<(Child, std::fs::File)> {
    devpts();
    let (master, slave) = crate::run::pty::Pty::open()?.into_parts();
    if let Some((rows, cols)) = req.size {
        let ws = [rows, cols, 0u16, 0u16];
        // SAFETY: `struct winsize` is four unsigned shorts.
        unsafe { ioctl(master.as_raw_fd(), TIOCSWINSZ, ws.as_ptr()) };
    }
    let fd = |s: &OwnedFd| s.try_clone().map(Stdio::from);
    cmd.stdin(fd(&slave)?)
        .stdout(fd(&slave)?)
        .stderr(Stdio::from(slave));
    // SAFETY: setsid and ioctl are async-signal-safe and touch no memory of
    // the parent.
    unsafe {
        cmd.pre_exec(|| {
            // A server that runs under `nohup` ignores SIGHUP, and exec
            // keeps that: the command must get the hangup of its terminal.
            signal(SIGHUP, SIG_DFL);
            if setsid() < 0 || ioctl(0, TIOCSCTTY, 0) < 0 {
                return Err(std::io::Error::last_os_error());
            }
            Ok(())
        });
    }
    let child = cmd.spawn()?;
    // `cmd` drops here with the copies of the slave: the master reads EIO
    // once the command and its children close theirs.
    Ok((child, master))
}

/// The ids and the `HOME` of the command of `req` in the tree `root`: its
/// `-u` ([`crate::lifecycle::exec_ids`]), else the ids of the run (`run`,
/// with the `HOME` of the run). TODO/enter.md T-2302.
pub(super) fn user_of(
    req: &Req,
    run: Option<&Ids>,
    root: &str,
) -> Result<crate::lifecycle::ExecUser, (i32, String)> {
    let Some(spec) = req.user.as_deref() else {
        return Ok((run.cloned(), None));
    };
    let given = (req.env.iter()).any(|e| e.strip_prefix("HOME=").is_some_and(|h| !h.is_empty()));
    crate::lifecycle::exec_ids(spec, root, given)
}

/// Start the command of `req` as its user (`run`: the ids of the run); `None`
/// where it did not start, after its line and its exit code went out.
fn start(req: &Req, out: &Out, run: Option<&Ids>) -> Option<Job> {
    let Some(prog) = req.argv.first() else {
        out.send(b'2', b"podvm guest-exec: no command\n");
        out.end(125);
        return None;
    };
    let mut cmd = Command::new(prog);
    cmd.args(&req.argv[1..]);
    for kv in &req.env {
        if let Some((k, v)) = kv.split_once('=') {
            cmd.env(k, v);
        }
    }
    if let Some(d) = &req.workdir {
        cmd.current_dir(d);
    }
    match user_of(req, run, "/") {
        Ok((ids, home)) => {
            if let Some(h) = home {
                cmd.env("HOME", h);
            }
            if let Some(ids) = ids {
                let (uid, gid, list) = (ids.uid, ids.gid, ids.list());
                // SAFETY: three system calls on values that the closure
                // owns (`initns::join::take_ids`).
                unsafe { cmd.pre_exec(move || crate::initns::join::take_ids(uid, gid, &list)) };
            }
        }
        Err((code, line)) => {
            out.send(b'2', format!("podvm exec: {line}\n").as_bytes());
            out.end(code);
            return None;
        }
    }
    let started = if req.tty {
        spawn_tty(req, cmd).map(|(c, m)| (c, Some(m)))
    } else {
        cmd.stdin(if req.stdin {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
        cmd.spawn().map(|c| (c, None))
    };
    let (mut child, master) = match started {
        Ok(s) => s,
        Err(e) => {
            let what = if req.tty { " (with a pty, -t)" } else { "" };
            out.send(
                b'2',
                format!("podvm guest-exec: {prog}{what}: {e}\n").as_bytes(),
            );
            out.end(if e.kind() == std::io::ErrorKind::NotFound {
                127
            } else {
                126
            });
            return None;
        }
    };
    let (tx, rx) = mpsc::channel();
    let sink = match master {
        Some(m) => {
            let input = m.try_clone().map_or(Sink::None, Sink::Pty);
            pump(m, b'1', out.clone(), tx);
            input
        }
        None => {
            pump(
                child.stdout.take().expect("piped"),
                b'1',
                out.clone(),
                tx.clone(),
            );
            pump(child.stderr.take().expect("piped"), b'2', out.clone(), tx);
            child.stdin.take().map_or(Sink::None, Sink::Pipe)
        }
    };
    let pid = i32::try_from(child.id()).unwrap_or(0);
    let tty = req.tty;
    let out = out.clone();
    let waiter = std::thread::spawn(move || {
        let code = code_of(child.wait());
        if tty {
            let _ = rx.recv_timeout(PTY_DRAIN);
        } else {
            // Both pipes to their end, as before T-2043.
            let _ = (rx.recv(), rx.recv());
        }
        out.end(code);
    });
    Some(Job { waiter, sink, pid })
}

/// Give the stdin frames of the host to `sink` until `Z`. Where the host
/// leaves first, a pipe gets its end and the session of a pty gets SIGHUP,
/// as a terminal that hangs up.
fn feed(r: &mut impl Read, job: Option<&mut Job>, out: &Out) {
    let mut none = Sink::None;
    let (sink, pid) = match job {
        Some(j) => (&mut j.sink, j.pid),
        None => (&mut none, 0),
    };
    loop {
        match read_frame(r) {
            Some((b'0', b)) => {
                let ok = match sink {
                    Sink::Pipe(p) => p.write_all(&b).is_ok(),
                    Sink::Pty(m) => m.write_all(&b).is_ok(),
                    Sink::None => true,
                };
                if !ok {
                    *sink = Sink::None;
                }
            }
            // The end of a pty is VEOF in the bytes; a pipe closes.
            Some((b'E', _)) if matches!(sink, Sink::Pipe(_)) => *sink = Sink::None,
            Some((b'Z', _)) => return,
            Some(_) => {}
            None => {
                let pty = matches!(sink, Sink::Pty(_));
                *sink = Sink::None;
                if pty && pid > 0 && out.open() {
                    // SAFETY: a signal to the group of the session leader.
                    unsafe { kill(-pid, SIGHUP) };
                }
                return;
            }
        }
    }
}

/// Serve the request `line`: start its command, give it the stdin frames
/// that follow where it asks for them, and wait for its exit code.
pub(super) fn serve(line: &[u8], port: &mut impl Read, answer: &std::fs::File, run: Option<&Ids>) {
    let req = parse(line);
    // Where no answer can go out, the stdin frames still go off the port.
    let out = Out::new(answer.try_clone().ok());
    let mut job = start(&req, &out, run);
    if req.stdin {
        feed(port, job.as_mut(), &out);
    }
    if let Some(j) = job {
        drop(j.sink);
        let _ = j.waiter.join();
    }
}

/// The device of the port named [`PORT_NAME`] in the guest.
fn port() -> Option<PathBuf> {
    std::fs::read_dir("/sys/class/virtio-ports")
        .ok()?
        .flatten()
        .find(|e| {
            std::fs::read_to_string(e.path().join("name")).is_ok_and(|n| n.trim() == PORT_NAME)
        })
        .map(|e| Path::new("/dev").join(e.file_name()))
}

/// `podvm guest-channel exec [--ids UID:GID [--groups GID,GID]]`, in the
/// guest: serve the commands of the port, as the user of the run.
pub fn guest_main(args: &[String]) -> i32 {
    let args: Vec<String> = args.iter().cloned().chain(["--".to_string()]).collect();
    let run = match crate::incus::guest_exec::parse(&args) {
        Ok(s) if s.user.is_none() && s.cwd.is_empty() => s.ids,
        _ => {
            eprintln!("podvm guest-exec: usage: podvm guest-channel exec [--ids UID:GID [--groups GID,GID]]");
            return 1;
        }
    };
    let Some(dev) = port() else {
        eprintln!(
            "podvm guest-exec: no port {PORT_NAME}: the kernel has no virtio console \
             (CONFIG_VIRTIO_CONSOLE), or the port did not come (TODO/machine.md T-2269)"
        );
        return 1;
    };
    // A virtio port opens one time (a second open is EBUSY): one open, and
    // a duplicate of the descriptor for the writes.
    let opened = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&dev)
        .and_then(|f| f.try_clone().map(|w| (f, w)));
    let Ok((mut r, w)) = opened else {
        eprintln!("podvm guest-exec: {} does not open", dev.display());
        return 1;
    };
    let mut line = Vec::new();
    let mut long = false;
    let mut b = [0u8; 1];
    loop {
        match r.read(&mut b) {
            // No host on the socket: the port reads nothing; wait for one.
            Ok(0) | Err(_) => std::thread::sleep(Duration::from_millis(200)),
            Ok(_) if b[0] == b'\n' && long => {
                let out = Out::new(w.try_clone().ok());
                out.send(
                    b'2',
                    format!("podvm guest-exec: a request over {MAX_LINE} bytes\n").as_bytes(),
                );
                out.end(125);
                long = false;
            }
            Ok(_) if b[0] == b'\n' => {
                serve(&line, &mut r, &w, run.as_ref());
                line.clear();
            }
            // A line has a bound: past it, the bytes are no request.
            Ok(_) if line.len() >= MAX_LINE => {
                line.clear();
                long = true;
            }
            Ok(_) if long => {}
            Ok(_) => line.push(b[0]),
        }
    }
}

/// The longest request line: argv and env of a command, as text.
const MAX_LINE: usize = 4 << 20;
