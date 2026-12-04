//! TODO/net.md T-2198: the faults of a stream through a socket of a box,
//! in one table. The host and the guest ends are the production code
//! ([`accept`], [`inbound`]) over one `pod-link` on a pipe in memory; the
//! guest ports are sockets of this process on the loopback.

use super::*;
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use tokio::net::{TcpListener, UnixStream};

const W: Waits = Waits {
    link: Duration::from_millis(300),
    line: Duration::from_millis(300),
    answer: Duration::from_millis(300),
};

/// What the guest end does.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Guest {
    /// The agent answers each stream.
    Answers,
    /// The agent takes each stream and never answers.
    Silent,
    /// The agent never starts: the host has no link.
    Absent,
    /// The agent answers; then the box ends while the stream is open.
    Ends,
}

/// Which socket, and the guest port of the plain one.
#[derive(Clone, Copy, Debug)]
enum Sock {
    Plain(Port),
    /// The port socket, with the bytes of the first line.
    Chosen(&'static [u8]),
}

#[derive(Clone, Copy, Debug)]
enum Port {
    Open,
    Closed,
}

fn rt() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
}

/// An echo server on the loopback; its port.
async fn echo() -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = l.local_addr().unwrap().port();
    tokio::spawn(async move {
        while let Ok((mut t, _)) = l.accept().await {
            tokio::spawn(async move {
                let (mut r, mut w) = t.split();
                let _ = tokio::io::copy(&mut r, &mut w).await;
            });
        }
    });
    port
}

/// A port of the loopback where nothing listens.
async fn closed() -> u16 {
    let l = TcpListener::bind("127.0.0.1:0").await.unwrap();
    l.local_addr().unwrap().port()
}

/// A directory of this test, removed by the drop.
struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Dir {
        let d = std::env::temp_dir().join(format!(
            "podvm-link-{tag}-{}-{}",
            std::process::id(),
            crate::machine::guest::init::nonce().unwrap()[..8].to_string()
        ));
        std::fs::create_dir_all(&d).unwrap();
        Dir(d)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// The guest end of a link: its handle and the task of its agent. A drop
/// ends the link, as the end of the emulator does.
struct GuestEnd(Arc<Link>, tokio::task::JoinHandle<()>);

impl Drop for GuestEnd {
    fn drop(&mut self) {
        self.1.abort();
    }
}

/// The two ends of a link and what the guest does; the end of the guest,
/// so that a case can end the box.
async fn link(guest: Guest) -> (watch::Sender<Option<Arc<Link>>>, Shared, Option<GuestEnd>) {
    let (tx, rx) = watch::channel(None);
    if guest == Guest::Absent {
        return (tx, rx, None);
    }
    let (a, b) = tokio::io::duplex(1 << 16);
    let host = Arc::new(Link::new(a, pod_link::Role::Listener, Default::default()).unwrap());
    let g = Arc::new(Link::new(b, pod_link::Role::Dialer, Default::default()).unwrap());
    let task = match guest {
        Guest::Silent => {
            let g2 = g.clone();
            tokio::spawn(async move {
                let mut held = Vec::new();
                while let Ok(s) = g2.accept().await {
                    held.push(s);
                }
            })
        }
        _ => tokio::spawn(inbound(g.clone(), W.line)),
    };
    tx.send(Some(host)).unwrap();
    (tx, rx, Some(GuestEnd(g, task)))
}

/// Read until the end of the stream, or for at most 3 s.
async fn read_all(c: &mut UnixStream) -> Vec<u8> {
    let mut out = Vec::new();
    let _ = tokio::time::timeout(Duration::from_secs(3), c.read_to_end(&mut out)).await;
    out
}

/// Each row: a socket, what the guest does, what the client writes, and
/// the first bytes that it reads. A row that reads `ECHO` gets its own
/// bytes back, and the stream then works both ways.
#[test]
fn each_fault_of_a_box_stream_gives_one_true_line() {
    const ECHO: &str = "ECHO";
    let rows: &[(&str, Sock, Guest, &str)] = &[
        (
            "an open port",
            Sock::Plain(Port::Open),
            Guest::Answers,
            ECHO,
        ),
        (
            "a closed port",
            Sock::Plain(Port::Closed),
            Guest::Answers,
            "podvm: the guest refused 127.0.0.1:",
        ),
        (
            "a guest that does not answer",
            Sock::Plain(Port::Open),
            Guest::Silent,
            "podvm: the guest did not answer within 300 ms\n",
        ),
        (
            "a box whose agent never starts",
            Sock::Plain(Port::Open),
            Guest::Absent,
            "podvm: the agent of the guest did not start within 300 ms\n",
        ),
        (
            "a box that ends",
            Sock::Plain(Port::Open),
            Guest::Ends,
            ECHO,
        ),
        (
            "a chosen open port",
            Sock::Chosen(b"OPEN\n"),
            Guest::Answers,
            "ok\nECHO",
        ),
        (
            "a chosen closed port",
            Sock::Chosen(b"CLOSED\n"),
            Guest::Answers,
            "error: the guest refused 127.0.0.1:",
        ),
        (
            "port 0",
            Sock::Chosen(b"0\n"),
            Guest::Answers,
            "error: the line of .PodLink.PortSocket",
        ),
        (
            "a port past 65535",
            Sock::Chosen(b"65536\r\n"),
            Guest::Answers,
            "error: the line of .PodLink.PortSocket",
        ),
        (
            "a name, not a port",
            Sock::Chosen(b"ssh\n"),
            Guest::Answers,
            "error: the line of .PodLink.PortSocket",
        ),
        (
            "a line too long",
            Sock::Chosen(b"111111111111111111111111111111111111111\n"),
            Guest::Answers,
            "error: a line of more than 32 bytes\n",
        ),
        (
            "a line that is not UTF-8",
            Sock::Chosen(b"\xff\xfe\n"),
            Guest::Answers,
            "error: a line that is not UTF-8\n",
        ),
        (
            "no line",
            Sock::Chosen(b""),
            Guest::Answers,
            "error: no line with the port within 300 ms\n",
        ),
        (
            "a line cut by the client",
            Sock::Chosen(b"22"),
            Guest::Answers,
            "error: the stream ended before the end of the line\n",
        ),
    ];
    let rt = rt();
    for (i, (what, sock, guest, want)) in rows.iter().enumerate() {
        rt.block_on(async {
            let dir = Dir::new(&i.to_string());
            let (open, shut) = (echo().await, closed().await);
            let (_tx, rx, g) = link(*guest).await;
            let path = dir.0.join("s");
            let l = bind(&path).unwrap();
            // The mode of the socket is 0600 from its bind.
            let m = std::fs::symlink_metadata(&path).unwrap();
            assert!(m.file_type().is_socket(), "{what}");
            assert_eq!(m.permissions().mode() & 0o777, 0o600, "{what}");
            let port = match sock {
                Sock::Plain(Port::Open) => Some(open),
                Sock::Plain(Port::Closed) => Some(shut),
                Sock::Chosen(_) => None,
            };
            tokio::spawn(accept(l, port, rx, W));
            let mut c = UnixStream::connect(&path).await.unwrap();
            if let Sock::Chosen(line) = sock {
                let line = String::from_utf8_lossy(line)
                    .replace("OPEN", &open.to_string())
                    .replace("CLOSED", &shut.to_string());
                let bytes = if line.contains('\u{fffd}') {
                    b"\xff\xfe\n".to_vec()
                } else {
                    line.into_bytes()
                };
                c.write_all(&bytes).await.unwrap();
                if bytes == b"22" {
                    c.shutdown().await.unwrap();
                }
            }
            let ok = want.strip_suffix(ECHO);
            match ok {
                Some(head) => {
                    let mut got = vec![0u8; head.len()];
                    c.read_exact(&mut got).await.unwrap();
                    assert_eq!(String::from_utf8_lossy(&got), head, "{what}");
                    c.write_all(b"hello\n").await.unwrap();
                    let mut back = [0u8; 6];
                    tokio::time::timeout(Duration::from_secs(3), c.read_exact(&mut back))
                        .await
                        .unwrap_or_else(|_| panic!("{what}: no echo"))
                        .unwrap();
                    assert_eq!(&back, b"hello\n", "{what}");
                    if *guest == Guest::Ends {
                        // The box ends: the stream ends, with no hang.
                        drop(g);
                        let mut one = [0u8; 1];
                        let end = tokio::time::timeout(Duration::from_secs(3), c.read(&mut one))
                            .await
                            .unwrap_or_else(|_| panic!("{what}: the stream stayed"));
                        assert!(matches!(end, Ok(0) | Err(_)), "{what}: {end:?}");
                    }
                }
                None => {
                    let got = String::from_utf8_lossy(&read_all(&mut c).await).to_string();
                    assert!(got.starts_with(want), "{what}: {got:?}");
                    assert_eq!(got.matches('\n').count(), 1, "{what}: one line: {got:?}");
                    // A range error names the range, and the value.
                    if want.contains("PortSocket") {
                        assert!(got.contains("65535"), "{what}: {got:?}");
                    }
                }
            }
        });
    }
}

/// Two connections at once get two streams of their own; the paths of a box
/// fit a connect, and `remove` takes only sockets.
#[test]
fn two_connections_get_two_streams_and_the_paths_fit() {
    let rt = rt();
    rt.block_on(async {
        let dir = Dir::new("two");
        let open = echo().await;
        let (_tx, rx, g) = link(Guest::Answers).await;
        let path = dir.0.join("s");
        tokio::spawn(accept(bind(&path).unwrap(), Some(open), rx, W));
        let mut a = UnixStream::connect(&path).await.unwrap();
        let mut b = UnixStream::connect(&path).await.unwrap();
        a.write_all(b"aaaa").await.unwrap();
        b.write_all(b"bbbb").await.unwrap();
        let (mut x, mut y) = ([0u8; 4], [0u8; 4]);
        b.read_exact(&mut y).await.unwrap();
        a.read_exact(&mut x).await.unwrap();
        assert_eq!((&x, &y), (b"aaaa", b"bbbb"));
        assert_eq!(g.as_ref().unwrap().0.streams(), 2);
        // A second keeper of the same box does not take a socket that
        // answers.
        assert!(bind(&path).unwrap_err().contains("answers"));
    });
    // A long root goes to the runtime directory; each path fits a connect.
    for root in ["/r", &format!("/{}", "x".repeat(90))] {
        let p = paths(Path::new(root), &"n".repeat(64));
        for f in [&p.socket, &p.port_socket] {
            assert!(f.as_os_str().len() <= MAX_PATH, "{f:?}");
        }
        assert_ne!(p.socket, p.port_socket);
    }
    let p = paths(Path::new("/r"), "b");
    assert_eq!(p.socket, Path::new("/r/b/link.sock"));
    // `remove` leaves a file that is not a socket.
    let dir = Dir::new("rm");
    let p = Paths {
        socket: dir.0.join("a"),
        port_socket: dir.0.join("b"),
    };
    std::fs::write(&p.socket, b"x").unwrap();
    let l = std::os::unix::net::UnixListener::bind(&p.port_socket).unwrap();
    remove(&p);
    assert!(p.socket.exists() && !p.port_socket.exists());
    drop(l);
    // A stale socket goes at the next bind; a regular file stays.
    let _ = std::os::unix::net::UnixListener::bind(&p.port_socket).unwrap();
    rt.block_on(async {
        assert!(bind(&p.port_socket).is_ok());
        assert!(bind(&p.socket).unwrap_err().contains("is no socket"));
    });
}
