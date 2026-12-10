//! TODO/machine.md T-1750: `exec` into a running guest of the machine
//! tier. The guest of `run -d --podvm-tier=machine` has one more
//! `virtserialport`, `podvm.exec`, on a chardev socket of the host
//! ([`argv`]). In the guest, `podvm guest-channel exec` serves one command
//! at a time on the port ([`serve`]); on the host, `podvm exec NAME CMD`
//! connects to the socket ([`client`]).
//!
//! The request is one line of JSON: `{"argv": [...], "env": [...],
//! "workdir": "...", "tty": B, "stdin": B, "rows": N, "cols": N, "user":
//! "..."}`. With no `user` (`exec -u`) the command runs as the user of the
//! run, whose ids the server takes at its start (TODO/enter.md T-2302). The
//! answer is frames: a tag byte, a length (u32, big-endian) and the bytes:
//! `1` stdout, `2` stderr, `X` the exit code (i32, big-endian).
//!
//! TODO/cli.md T-2043: with `tty` (`exec -t`) the guest opens a pty of its
//! own devpts, gives its slave to the command as its controlling terminal
//! on descriptors 0, 1 and 2 with the window of `rows` and `cols`, and
//! sends the bytes of the master as `1`. With `stdin` (`exec -i`) the host
//! sends frames after the line: `0` bytes of its stdin, `E` the end of its
//! stdin (a pipe closes; a pty got VEOF in the bytes), and `Z` after it
//! read `X`: the host sends no more, and the port takes the line of the
//! next command. With no `stdin` the command's stdin is `/dev/null`, or a
//! pty that gets no input, as docker's `exec -t` with no `-i`.
//!
//! ⚠ One stream, one command at a time: QEMU's chardev server takes one
//! client, so a second `exec` waits for the first to end.

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The name of the port in the guest.
pub const PORT_NAME: &str = "podvm.exec";

/// The emulator's arguments for the port, on the socket `sock`.
pub fn argv(sock: &Path) -> Vec<String> {
    vec![
        "-device".into(),
        "virtio-serial-pci,id=podvmexb".into(),
        "-chardev".into(),
        format!(
            "socket,id=podvmexec,path={},server=on,wait=off",
            pod_guest::plan::options::escape(sock)
        ),
        "-device".into(),
        format!("virtserialport,chardev=podvmexec,name={PORT_NAME}"),
    ]
}

/// The host files of a detached guest (`run -d`): the exec port, the QMP
/// monitor that `stop` uses, the file where the boot writes the pid
/// and the start time of the emulator, and the stream sockets of the box
/// (TODO/net.md T-2198).
#[derive(Debug, Clone)]
pub struct Keeper {
    pub exec: PathBuf,
    pub qmp: PathBuf,
    pub pidfile: PathBuf,
    pub link: super::link::Paths,
}

/// The emulator's arguments of a detached guest: the exec port and QMP.
pub fn keeper_args(k: &Keeper) -> Vec<String> {
    let mut v = argv(&k.exec);
    v.push("-qmp".into());
    v.push(format!(
        "unix:{},server=on,wait=off",
        pod_guest::plan::options::escape(&k.qmp)
    ));
    v
}

/// The init of a detached guest (`on`) starts the exec server before the
/// payload, with the ids of the command of the run (`ids`, TODO/enter.md
/// T-2302); each other init stays as it is.
pub fn with_server_if(script: String, on: bool, ids: &crate::lifecycle::Ids) -> String {
    if !on {
        return script;
    }
    script.replacen(
        "mkfifo /podvm-out",
        &format!(
            "/podvm/podvm guest-channel exec{} >/dev/null 2>&1 &\nmkfifo /podvm-out",
            ids.words()
        ),
        1,
    )
}

/// One frame.
pub fn frame(tag: u8, bytes: &[u8]) -> Vec<u8> {
    let mut f = Vec::with_capacity(5 + bytes.len());
    f.push(tag);
    f.extend_from_slice(&(bytes.len() as u32).to_be_bytes());
    f.extend_from_slice(bytes);
    f
}

/// Read one frame: the tag and the bytes; `None` at the end of the stream.
pub fn read_frame(r: &mut impl Read) -> Option<(u8, Vec<u8>)> {
    let mut h = [0u8; 5];
    r.read_exact(&mut h).ok()?;
    let n = u32::from_be_bytes([h[1], h[2], h[3], h[4]]) as usize;
    // A chunk of the guest is 64 KiB; more is no frame of podvm.
    if n > 1 << 20 {
        return None;
    }
    let mut b = vec![0u8; n];
    r.read_exact(&mut b).ok()?;
    Some((h[0], b))
}

/// What a command of `exec` asks of the stream: a pty (`-t`), the stdin
/// of the host (`-i`), and the window of the pty.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mode {
    pub tty: bool,
    pub stdin: bool,
    /// Rows and columns of the host terminal, where it has one.
    pub size: Option<(u16, u16)>,
}

/// The request of one command; `user` is the `-u` of `exec`.
pub fn request(
    (argv, user): (&[String], Option<&str>),
    env: &[String],
    workdir: &str,
    mode: Mode,
) -> String {
    let mut v = serde_json::json!({
        "argv": argv,
        "env": env,
        "workdir": workdir,
        "tty": mode.tty,
        "stdin": mode.stdin,
    });
    if let Some((rows, cols)) = mode.size {
        v["rows"] = rows.into();
        v["cols"] = cols.into();
    }
    if let Some(u) = user {
        v["user"] = u.into();
    }
    let mut s = v.to_string();
    s.push('\n');
    s
}

/// The writer of the host's frames: the stdin thread writes `0` and `E`,
/// and the reader of the answer writes `Z` and closes it, so that no frame
/// of stdin follows `Z` (TODO/cli.md T-2043).
type Input = std::sync::Arc<std::sync::Mutex<Option<UnixStream>>>;

/// Copy stdin to the guest as `0` frames and end it with `E`; with a pty
/// (`tty`), the end is VEOF in the bytes as for `run -it` (T-1817).
fn send_stdin(to: Input, tty: bool) {
    let mut buf = [0u8; 4096];
    let mut stdin = std::io::stdin();
    let mut last: Option<u8> = None;
    let put = |tag: u8, b: &[u8]| -> bool {
        match to.lock() {
            Ok(mut g) => match g.as_mut() {
                Some(s) => s.write_all(&frame(tag, b)).is_ok(),
                None => false,
            },
            Err(_) => false,
        }
    };
    loop {
        match stdin.read(&mut buf) {
            Ok(0) | Err(_) => {
                if tty {
                    put(b'0', super::tty::end_of_input(last));
                } else {
                    put(b'E', &[]);
                }
                return;
            }
            Ok(n) => {
                if !put(b'0', &buf[..n]) {
                    return;
                }
                last = Some(buf[n - 1]);
            }
        }
    }
}

/// The host side: send the command to the guest on the stream `s` of its
/// exec port ([`port`]), copy its output, and give its exit code (125
/// where the guest takes no command or the stream ends with no code). With `mode.stdin` the stdin
/// of the host goes to the command; with `mode.tty` and a terminal on
/// stdin, that terminal is raw until the end, as for `run -it`.
pub fn client(
    verb: &str,
    mut s: UnixStream,
    argv: (&[String], Option<&str>),
    env: &[String],
    workdir: &str,
    mode: Mode,
) -> i32 {
    if s.write_all(request(argv, env, workdir, mode).as_bytes())
        .is_err()
    {
        eprintln!("podvm {verb}: the guest took no command (TODO/machine.md T-1750)");
        return podvm_image::error::EXIT_RUNTIME_ERROR;
    }
    // The raw mode holds to the return; its drop gives the terminal back.
    let _raw = (mode.tty && mode.stdin).then(super::tty::Raw::new);
    let input: Input = std::sync::Arc::new(std::sync::Mutex::new(None));
    if mode.stdin {
        match s.try_clone() {
            Ok(w) => {
                *input.lock().unwrap_or_else(|p| p.into_inner()) = Some(w);
                let to = input.clone();
                std::thread::spawn(move || send_stdin(to, mode.tty));
            }
            Err(e) => {
                eprintln!("podvm {verb}: -i: the stream of stdin: {e} (TODO/cli.md T-2043)");
                return podvm_image::error::EXIT_RUNTIME_ERROR;
            }
        }
    }
    let code = relay(verb, &mut s);
    // `Z`: the host sends no more frames, and the stdin thread stops.
    if let Some(mut w) = input.lock().unwrap_or_else(|p| p.into_inner()).take() {
        w.write_all(&frame(b'Z', &[])).unwrap_or(());
    }
    code
}

/// Copy the frames of the answer to stdout and stderr, and give the exit
/// code; 125 where the stream ends with no code.
fn relay(verb: &str, s: &mut impl Read) -> i32 {
    let (mut out, mut err) = (std::io::stdout(), std::io::stderr());
    while let Some((tag, b)) = read_frame(s) {
        match tag {
            b'1' => {
                if let Err(e) = out.write_all(&b).and_then(|()| out.flush()) {
                    eprintln!("podvm {verb}: stdout: {e}");
                    return podvm_image::error::EXIT_RUNTIME_ERROR;
                }
            }
            // stderr is the last report of podvm: a failed write there has
            // nowhere to be named.
            b'2' => err.write_all(&b).unwrap_or(()),
            b'X' if b.len() == 4 => return i32::from_be_bytes([b[0], b[1], b[2], b[3]]),
            _ => break,
        }
    }
    eprintln!(
        "podvm {verb}: the guest ended the stream with no exit code (TODO/machine.md T-1750)"
    );
    podvm_image::error::EXIT_RUNTIME_ERROR
}

/// `podvm exec NAME CMD` of a machine: a running Linux guest of `run -d
/// --podvm-tier=machine` takes the command on its exec port; a full Windows
/// machine takes it through its QEMU Guest Agent (T-1868).
pub fn exec_machine(
    r: &podvm_windows::machines::Record,
    (argv, user): (&[String], Option<&str>),
    env: &[String],
    workdir: Option<&str>,
    mode: Mode,
) -> i32 {
    // TODO/cli.md T-2087: the request of the agent is JSON text.
    let tier = if r.flavor == "linux" {
        "machine"
    } else {
        "windows"
    };
    let to = "the agent of the guest in a JSON request";
    if let Err(c) = crate::names::bytes::payload_text("exec", tier, to, argv, env) {
        return c;
    }
    if r.flavor != "linux" {
        return crate::windows::machine::exec(r, argv, env, workdir);
    }
    if !r.running() {
        eprintln!(
            "podvm exec: the machine {} does not run: {}",
            r.name,
            r.status()
        );
        return podvm_image::error::EXIT_RUNTIME_ERROR;
    }
    if argv.is_empty() {
        eprintln!("podvm exec: name a command to run in {}", r.name);
        return podvm_image::error::EXIT_FLAG_ERROR;
    }
    let root = podvm_windows::machines::root();
    let sock = podvm_windows::machines::exec_socket(&root, &r.name);
    // TODO/machine.md T-2320: `run -d` returns once the emulator runs, and
    // the emulator makes the port later.
    let alive = || podvm_windows::machines::read(&root, &r.name).is_some_and(|n| n.running());
    let why = || {
        let dir = podvm_windows::machines::dir_in(&root, &r.name);
        match podvm_windows::machines::read(&root, &r.name) {
            Some(n) if !n.ended.is_empty() => n.ended,
            _ => crate::machine::detach::keeper_tail(&dir),
        }
    };
    let s = match port(&sock, PORT_WAIT, alive, why) {
        Ok(s) => s,
        Err(line) => {
            eprintln!("podvm exec: {line}");
            return podvm_image::error::EXIT_RUNTIME_ERROR;
        }
    };
    client("exec", s, (argv, user), env, workdir.unwrap_or(""), mode)
}

/// The bound of the wait for the exec port of a guest whose emulator runs
/// (TODO/machine.md T-2320). The emulator makes the port at its start,
/// before the boot of the guest; under TCG a cold start of the emulator
/// takes seconds.
pub const PORT_WAIT: Duration = Duration::from_secs(60);

/// TODO/machine.md T-2320: connect to the exec port `sock` of a guest.
/// While the socket is not there or refuses, and `alive` holds (the
/// emulator runs), wait within `bound`. `Err` is the line: the guest ended
/// before the port came (with `why`, the end or the last line of its
/// keeper), or the emulator runs and made no port within the bound, or the
/// error of the socket.
pub fn port(
    sock: &Path,
    bound: Duration,
    alive: impl Fn() -> bool,
    why: impl Fn() -> String,
) -> Result<UnixStream, String> {
    use std::io::ErrorKind::{ConnectionRefused, NotFound};
    let t0 = Instant::now();
    loop {
        let e = match UnixStream::connect(sock) {
            Ok(s) => return Ok(s),
            Err(e) if matches!(e.kind(), NotFound | ConnectionRefused) => e,
            Err(e) => {
                return Err(format!(
                    "the exec port of the guest ({}): {e} (TODO/machine.md T-1750)",
                    sock.display()
                ))
            }
        };
        if !alive() {
            return Err(format!(
                "the guest ended before its exec port ({}) came: {} (TODO/machine.md T-2320)",
                sock.display(),
                why()
            ));
        }
        if t0.elapsed() >= bound {
            return Err(format!(
                "the emulator of the guest runs, and its exec port ({}) did not come within \
                 {} s ({e}): {} (TODO/machine.md T-2320)",
                sock.display(),
                bound.as_secs(),
                why()
            ));
        }
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The guest side: `podvm guest-channel exec`.
pub use serve::guest_main;

mod serve;
#[cfg(test)]
mod tests;
#[cfg(test)]
mod user_tests; // TODO/enter.md T-2302
