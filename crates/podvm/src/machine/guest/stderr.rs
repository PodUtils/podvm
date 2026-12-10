//! The second serial port of a guest: the command's stderr, apart from its
//! stdout, TODO/machine.md T-1656.
//!
//! The first serial port carries the console, the markers and the
//! command's stdout. The second (`ttyS1` in the guest) is a socket
//! chardev with `server=on,wait=on`: QEMU starts the guest only when podvm
//! has connected, so no early byte of stderr is lost. `/podvm-init` sends
//! the command's stderr there, and podvm copies it to its own stderr as it
//! comes, without the `\r` that the tty puts before each `\n` ([`Crlf`]).

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The socket of a run, under the temporary directory: a path under a
/// deep store can pass the 108 bytes of `sun_path`.
pub fn socket_path(nonce: &str) -> PathBuf {
    socket_in(&std::env::temp_dir(), nonce)
}

/// The length of `sun_path`, with its NUL.
const SUN_PATH: usize = 108;

/// [`socket_path`] under `tmp`, or under `/tmp` where a socket of the run
/// under `tmp` passes `sun_path` (TODO/gate.md T-2067: a long `TMPDIR`).
/// The longest socket of a run is the chardev one, `.chd/s` in place of
/// `.err` (`channel::socket_path`).
fn socket_in(tmp: &Path, nonce: &str) -> PathBuf {
    let name = format!("podvm-guest-{}.err", &nonce[..nonce.len().min(16)]);
    let p = tmp.join(&name);
    if p.as_os_str().len() + ".chd/s".len() - ".err".len() < SUN_PATH {
        p
    } else {
        Path::new("/tmp").join(name)
    }
}

/// The emulator's arguments for the second port.
pub fn argv(sock: &Path) -> Vec<String> {
    vec![
        "-chardev".to_string(),
        format!(
            "socket,id=podvmerr,path={},server=on,wait=on",
            pod_guest::plan::options::escape(sock)
        ),
        "-serial".to_string(),
        "chardev:podvmerr".to_string(),
    ]
}

/// The undo of the tty's `\r` before each `\n` on the port of stderr
/// (TODO/machine.md T-1954, PodUtils/podvm#537): `\r\n` gives `\n`, and
/// each other byte stays, a `\r` of the command too. A `\r` at the end of
/// one read waits for the first byte of the next.
#[derive(Debug, Default)]
pub struct Crlf {
    cr: bool,
}

impl Crlf {
    /// The bytes of `b` for the host.
    pub fn feed(&mut self, b: &[u8]) -> Vec<u8> {
        let mut out = Vec::with_capacity(b.len() + 1);
        for &c in b {
            if std::mem::take(&mut self.cr) && c != b'\n' {
                out.push(b'\r');
            }
            if c == b'\r' {
                self.cr = true;
            } else {
                out.push(c);
            }
        }
        out
    }

    /// The `\r` that waits at the end of the stream, if one does.
    pub fn end(&mut self) -> Vec<u8> {
        if std::mem::take(&mut self.cr) {
            vec![b'\r']
        } else {
            Vec::new()
        }
    }
}

/// TODO/machine.md T-2221: the marker of a line that podvm in the guest
/// writes on the console where the second port (stderr) is not there. The
/// host gives the text after `ERR_MARK` NONCE and a space to its stderr,
/// not to its stdout. The marker starts its line, as the guest writes it
/// after the ready marker or after a newline of its own.
pub const ERR_MARK: &str = "PODVM-ERR-";

/// `text` as the lines of [`ERR_MARK`] of `nonce` on the console: one
/// marked line for each line of `text`, each with its newline.
pub fn err_lines(nonce: &str, text: &str) -> String {
    text.lines()
        .map(|l| format!("{ERR_MARK}{nonce} {l}\n"))
        .collect()
}

/// The shell form of [`err_lines`]: each line that the command `src`
/// writes, with the marker of `nonce`, on stdout (the console).
pub(crate) fn sh_err_lines(nonce: &str, src: &str) -> String {
    format!(
        "{src} | while IFS= read -r x || [ -n \"$x\" ]; do \
         printf '%s\\n' \"{ERR_MARK}{nonce} $x\"; done"
    )
}

/// Guest side: the node of the second port under the device directory
/// `dev`, by the sysfs at `sys`, as `ERR_PORT` of the init script finds it
/// (TODO/machine.md T-2221): the virtio port named `podvm.err` wins
/// (T-1890, T-2197); else `ttyS1`, except where its UART type in sysfs is
/// 0 (`PORT_UNKNOWN`: the node has no port behind it, and a write fails).
/// `None` where the guest has no second port.
pub fn guest_port(sys: &Path, dev: &Path) -> Option<PathBuf> {
    let read = |p: PathBuf| std::fs::read_to_string(p).unwrap_or_default();
    if let Ok(ports) = std::fs::read_dir(sys.join("class/virtio-ports")) {
        for p in ports.flatten() {
            if read(p.path().join("name")).trim() == "podvm.err" {
                return Some(dev.join(p.file_name()));
            }
        }
    }
    (read(sys.join("class/tty/ttyS1/type")).trim() != "0").then(|| dev.join("ttyS1"))
}

/// Where the stderr of the command goes: podvm's stderr, or for the keeper
/// of `run -d` its stdout (TODO/machine.md T-1954, PodUtils/podvm#540).
/// The stdout of the keeper is `serial.log`, the log that `logs` reads, so
/// the log holds stdout and stderr of the command in the order they came,
/// as the log of a container of the other tiers does. The stderr of the
/// keeper (`keeper.log`) keeps podvm's own lines.
pub fn sink(keeper: bool) -> Box<dyn Write + Send> {
    if keeper {
        Box::new(std::io::stdout())
    } else {
        Box::new(std::io::stderr())
    }
}

/// Connect to `sock` as soon as QEMU listens there, then copy each byte to
/// `out` ([`sink`]) until the emulator closes the port. `gone` stops the
/// wait for a connection where the emulator ended before it listened.
pub fn pump(
    sock: PathBuf,
    deadline: Instant,
    gone: std::sync::Arc<std::sync::atomic::AtomicBool>,
    mut out: Box<dyn Write + Send>,
) -> std::thread::JoinHandle<()> {
    use std::sync::atomic::Ordering;
    std::thread::spawn(move || {
        let mut s = loop {
            match UnixStream::connect(&sock) {
                Ok(s) => break s,
                Err(_) if Instant::now() < deadline && !gone.load(Ordering::Acquire) => {
                    std::thread::sleep(Duration::from_millis(10))
                }
                Err(_) => return,
            }
        };
        let mut buf = [0u8; 4096];
        let mut crlf = Crlf::default();
        loop {
            let (b, done) = match s.read(&mut buf) {
                Ok(0) | Err(_) => (crlf.end(), true),
                Ok(n) => (crlf.feed(&buf[..n]), false),
            };
            if !b.is_empty() {
                let _ = out.write_all(&b).and_then(|()| out.flush());
            }
            if done {
                break;
            }
        }
        let _ = std::fs::remove_file(&sock);
    })
}

#[cfg(test)]
#[path = "err_tests.rs"]
mod err_tests;

#[cfg(test)]
mod tests {
    use super::*;

    /// A sink that a test reads.
    #[derive(Clone, Default)]
    struct Shared(std::sync::Arc<std::sync::Mutex<Vec<u8>>>);

    impl Write for Shared {
        fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(b);
            Ok(b.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// TODO/machine.md T-1954 (PodUtils/podvm#540, #537): the pump gives
    /// its sink each byte of the port, the tty's `\r` out, until the
    /// emulator closes the port; the keeper's sink is the log.
    #[test]
    fn the_pump_gives_its_sink_the_bytes_of_the_port() {
        use std::os::unix::net::UnixListener;
        let sock = std::env::temp_dir().join(format!("podvm-t1954-{}.err", std::process::id()));
        let _ = std::fs::remove_file(&sock);
        let l = UnixListener::bind(&sock).unwrap();
        let got = Shared::default();
        let gone = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let deadline = Instant::now() + Duration::from_secs(10);
        let h = pump(sock.clone(), deadline, gone, Box::new(got.clone()));
        let (mut s, _) = l.accept().unwrap();
        s.write_all(b"err1\r\n\xff\r").unwrap();
        std::thread::sleep(Duration::from_millis(50));
        s.write_all(b"\nlast\r").unwrap();
        drop(s);
        h.join().unwrap();
        assert_eq!(*got.0.lock().unwrap(), b"err1\n\xff\nlast\r");
        assert!(!sock.exists());
    }

    /// TODO/gate.md T-2067: each socket of a run fits `sun_path`; a
    /// `TMPDIR` that is too long gives `/tmp`.
    #[test]
    fn the_sockets_of_a_run_fit_sun_path() {
        let nonce = "0123456789abcdef0123";
        let at = |n: usize| PathBuf::from(format!("/{}", "d".repeat(n - 1)));
        // (the length of the temporary directory, the parent of the socket)
        let cases: &[(usize, Option<usize>)] =
            &[(4, Some(4)), (72, Some(72)), (73, None), (200, None)];
        for &(n, want) in cases {
            let p = socket_in(&at(n), nonce);
            let parent = p.parent().unwrap().to_path_buf();
            assert_eq!(parent, want.map_or(PathBuf::from("/tmp"), at), "{n}");
            assert!(p.ends_with("podvm-guest-0123456789abcdef.err"), "{n}");
            let chardev = crate::machine::guest::channel::socket_path(&p);
            assert!(chardev.as_os_str().len() < SUN_PATH, "{n}");
            assert!(
                crate::machine::guest::tty::socket_path(&p)
                    .as_os_str()
                    .len()
                    < SUN_PATH
            );
        }
    }
}
