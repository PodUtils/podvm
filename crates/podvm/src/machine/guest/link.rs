//! TODO/net.md T-2198: a stream from the host into a guest of `run -d
//! --podvm-tier=machine`, found by the name of the box (PodUtils/podvm#740,
//! the answer to PodUtils/podssh#382).
//!
//! ⭐ The keeper of a box binds two Unix sockets ([`paths`]); `inspect`
//! gives them as `.PodLink.Socket` and `.PodLink.PortSocket`:
//!
//! * `.PodLink.Socket`: each connection is a plain byte stream to
//!   `127.0.0.1:`[`DEFAULT_PORT`] in the guest (`.PodLink.Port`). Where the
//!   stream does not open, podvm writes one line `podvm: WHY` and closes.
//! * `.PodLink.PortSocket`: the client first writes one line, `PORT`;
//!   podvm answers `ok` and the stream starts, or `error: WHY` and closes.
//!
//! Each connection is one `pod-link` stream over the port `podvm.ch`
//! ([`super::channel`]), which the host opens. Its first bytes are the
//! line `tcp PORT`; the guest agent (`podvm guest-channel`) connects to
//! `127.0.0.1:PORT` and answers `ok` or `error: WHY` ([`answer`]). No
//! client sees that frame.
//!
//! ⚠ Each socket has the mode 0600 from its first instant
//! (`pod_core::files::bind_staged`): only the user of the keeper and root
//! connect. The keeper removes both when the box ends
//! ([`super::super::detach::ended`]); a stream that is open then ends.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use pod_link::Link;
use podvm_windows::machines;
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::sync::watch;

/// The guest port of `.PodLink.Socket`: an SSH server, as podssh's
/// `podvm://BOX` dials by default.
pub const DEFAULT_PORT: u16 = 22;
/// The names of the sockets in the directory of the box.
const SOCKET: &str = "link.sock";
const PORT_SOCKET: &str = "link-port.sock";
/// The longest path that a client can connect to (`sun_path` with its NUL).
const MAX_PATH: usize = machines::SOCKET_PATH_MAX;
/// The longest line of a request (`tcp 65535`, `65535`).
const LINE_MAX: usize = 32;
/// The longest answer of the guest.
const ANSWER_MAX: usize = 512;

/// The two sockets of a box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    /// The plain stream to [`DEFAULT_PORT`].
    pub socket: PathBuf,
    /// The stream to the port of the first line.
    pub port_socket: PathBuf,
}

/// The sockets of the box `name` under `root`: in the directory of the box,
/// or, where that path is too long for a client's connect, in the runtime
/// directory beside the exec port of the box.
pub fn paths(root: &Path, name: &str) -> Paths {
    let one = |leaf: &str, ext: &str| {
        let p = machines::dir_in(root, name).join(leaf);
        if p.as_os_str().len() <= MAX_PATH {
            p
        } else {
            machines::runtime_path(root, name, ext)
        }
    };
    Paths {
        socket: one(SOCKET, "link"),
        port_socket: one(PORT_SOCKET, "linkport"),
    }
}

/// Remove the sockets of a box. A file that is not a socket stays.
pub fn remove(p: &Paths) {
    use std::os::unix::fs::FileTypeExt;
    for f in [&p.socket, &p.port_socket] {
        if std::fs::symlink_metadata(f).is_ok_and(|m| m.file_type().is_socket()) {
            let _ = std::fs::remove_file(f);
        }
    }
}

/// The bounds of one connection.
#[derive(Debug, Clone, Copy)]
pub struct Waits {
    /// For the agent of the guest to start: a box under TCG boots slowly.
    pub link: Duration,
    /// For the line of a request.
    pub line: Duration,
    /// For the answer of the guest, and for its connect to the port.
    pub answer: Duration,
}

/// The bounds of a box.
pub const WAITS: Waits = Waits {
    link: Duration::from_secs(180),
    line: Duration::from_secs(10),
    answer: Duration::from_secs(30),
};

/// The link to the guest, once its agent answers.
pub type Shared = watch::Receiver<Option<Arc<Link>>>;

/// Make `path` free for the keeper: a socket that answers belongs to a
/// keeper that runs; a stale socket goes; any other file stays.
fn free(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::FileTypeExt;
    match std::fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(format!(
            "{}: {}",
            path.display(),
            pod_core::text::io_words(&e)
        )),
        Ok(m) if !m.file_type().is_socket() => Err(format!(
            "{} is there and is no socket: podvm leaves it",
            path.display()
        )),
        Ok(_) if pod_core::files::socket_answers(path) => Err(format!(
            "{} answers: another keeper serves it",
            path.display()
        )),
        Ok(_) => std::fs::remove_file(path)
            .map_err(|e| format!("{}: {}", path.display(), pod_core::text::io_words(&e))),
    }
}

/// Bind one socket, mode 0600 from its first instant.
pub(crate) fn bind(path: &Path) -> Result<tokio::net::UnixListener, String> {
    free(path)?;
    let l = pod_core::files::bind_staged(path, 0o600)
        .map_err(|e| format!("{}: {}", path.display(), pod_core::text::io_words(&e)))?;
    l.set_nonblocking(true)
        .and_then(|()| tokio::net::UnixListener::from_std(l))
        .map_err(|e| format!("{}: {}", path.display(), pod_core::text::io_words(&e)))
}

/// Serve both sockets of a box, on the runtime of the caller, until the
/// link ends. A socket that does not bind gives one line, and the box runs
/// on with the other.
pub(crate) fn serve(p: &Paths, link: Shared, waits: Waits) {
    for (path, port) in [(&p.socket, Some(DEFAULT_PORT)), (&p.port_socket, None)] {
        match bind(path) {
            Ok(l) => {
                tokio::spawn(accept(l, port, link.clone(), waits));
            }
            Err(why) => eprintln!(
                "podvm: machine tier: the stream socket of the box: {why} (TODO/net.md T-2198)"
            ),
        }
    }
}

/// Take each connection of `l`; `port` is the guest port, or `None` where
/// the first line names it.
pub(crate) async fn accept(
    l: tokio::net::UnixListener,
    port: Option<u16>,
    link: Shared,
    waits: Waits,
) {
    while let Ok((c, _)) = l.accept().await {
        tokio::spawn(carry(c, port, link.clone(), waits));
    }
}

/// One connection: the port, the stream over the link, then the bytes both
/// ways until one end closes.
async fn carry<C>(mut c: C, port: Option<u16>, mut link: Shared, waits: Waits)
where
    C: AsyncRead + AsyncWrite + Unpin,
{
    let chosen = port.is_none();
    let opened = async {
        let port = match port {
            Some(p) => p,
            None => {
                let line = tokio::time::timeout(waits.line, read_line(&mut c, LINE_MAX))
                    .await
                    .map_err(|_| format!("no line with the port within {}", took(waits.line)))??;
                parse_port(&line)?
            }
        };
        let l = link_of(&mut link, waits.link).await?;
        open(&l, port, waits.answer).await
    }
    .await;
    match opened {
        Ok(mut s) => {
            if chosen && c.write_all(b"ok\n").await.is_err() {
                return;
            }
            let _ = tokio::io::copy_bidirectional(&mut c, &mut s).await;
        }
        Err(why) => {
            let line = if chosen {
                format!("error: {why}\n")
            } else {
                format!("podvm: {why}\n")
            };
            // A client that left takes no line: nobody is there to read why.
            if c.write_all(line.as_bytes()).await.is_ok() {
                let _ = c.shutdown().await;
            }
        }
    }
}

/// The port of a line of the port socket.
fn parse_port(line: &str) -> Result<u16, String> {
    crate::number::check(&crate::number::LINK_PORT, line).map(|p| p as u16)
}

/// The link, once the agent of the guest answers, within `wait`.
async fn link_of(rx: &mut Shared, wait: Duration) -> Result<Arc<Link>, String> {
    let got = tokio::time::timeout(wait, async {
        rx.wait_for(Option::is_some).await.map(|l| l.clone())
    })
    .await;
    match got {
        Ok(Ok(Some(l))) => match l.ended() {
            Some(e) => Err(format!("the link to the guest ended: {e}")),
            None => Ok(l),
        },
        Ok(_) => Err("the box ended".to_string()),
        Err(_) => Err(format!(
            "the agent of the guest did not start within {}",
            took(wait)
        )),
    }
}

/// Open a stream to `127.0.0.1:port` in the guest: the request, then the
/// answer of the guest within `wait`.
pub(crate) async fn open(
    link: &Link,
    port: u16,
    wait: Duration,
) -> Result<pod_link::Stream, String> {
    let mut s = link
        .open()
        .map_err(|e| format!("the link to the guest took no stream: {e}"))?;
    s.write_all(format!("tcp {port}\n").as_bytes())
        .await
        .map_err(|e| format!("the link to the guest: {}", pod_core::text::io_words(&e)))?;
    let answer = tokio::time::timeout(wait, read_line(&mut s, ANSWER_MAX))
        .await
        .map_err(|_| format!("the guest did not answer within {}", took(wait)))?
        .map_err(|why| format!("the guest gave no answer: {why}"))?;
    match answer.as_str() {
        "ok" => Ok(s),
        a => Err(a.strip_prefix("error: ").unwrap_or(a).to_string()),
    }
}

/// A bound as a line shows it: whole seconds, or milliseconds below one.
fn took(d: Duration) -> String {
    if d >= Duration::from_secs(1) {
        format!("{} s", d.as_secs())
    } else {
        format!("{} ms", d.as_millis())
    }
}

/// One line of at most `max` bytes, read one byte at a time, so that no byte
/// after it is taken from the stream.
async fn read_line<R: AsyncRead + Unpin>(r: &mut R, max: usize) -> Result<String, String> {
    let mut line = Vec::new();
    loop {
        let mut b = [0u8; 1];
        match r.read(&mut b).await {
            Ok(0) => return Err("the stream ended before the end of the line".into()),
            Ok(_) if b[0] == b'\n' => break,
            Ok(_) if line.len() == max => return Err(format!("a line of more than {max} bytes")),
            Ok(_) => line.push(b[0]),
            Err(e) => return Err(pod_core::text::io_words(&e)),
        }
    }
    if line.last() == Some(&b'\r') {
        line.pop();
    }
    String::from_utf8(line).map_err(|_| "a line that is not UTF-8".to_string())
}

/// In the guest: answer each stream that the host opens.
pub(crate) async fn inbound(link: Arc<Link>, wait: Duration) {
    while let Ok(s) = link.accept().await {
        tokio::spawn(answer(s, wait));
    }
}

/// In the guest: read the request of one stream, connect to the port, and
/// answer; then carry the bytes.
pub(crate) async fn answer<S>(mut s: S, wait: Duration)
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let port = match tokio::time::timeout(wait, read_line(&mut s, LINE_MAX)).await {
        Ok(Ok(l)) => l
            .strip_prefix("tcp ")
            .and_then(|p| p.parse::<u16>().ok())
            .filter(|p| *p != 0)
            .ok_or_else(|| format!("the request {l:?} is not `tcp PORT`")),
        Ok(Err(why)) => Err(format!("the request: {why}")),
        Err(_) => Err(format!("no request within {}", took(wait))),
    };
    let tcp = match port {
        Ok(port) => {
            match tokio::time::timeout(wait, tokio::net::TcpStream::connect(("127.0.0.1", port)))
                .await
            {
                Ok(Ok(t)) => Ok(t),
                Ok(Err(e)) => Err(format!(
                    "the guest refused 127.0.0.1:{port}: {}",
                    pod_core::text::io_words(&e)
                )),
                Err(_) => Err(format!(
                    "127.0.0.1:{port} in the guest did not answer within {}",
                    took(wait)
                )),
            }
        }
        Err(why) => Err(why),
    };
    match tcp {
        Ok(mut t) => {
            if s.write_all(b"ok\n").await.is_ok() {
                let _ = tokio::io::copy_bidirectional(&mut s, &mut t).await;
            }
        }
        Err(why) => {
            // A host that left takes no answer: its stream is gone.
            if s.write_all(format!("error: {why}\n").as_bytes())
                .await
                .is_ok()
            {
                let _ = s.shutdown().await;
            }
        }
    }
}

#[cfg(test)]
#[path = "link_tests.rs"]
mod tests;
