//! `--podvm-channel HOST_SOCKET:127.0.0.1:PORT`: one channel from a TCP
//! port of a guest to a Unix socket of the host, TODO/machine.md T-1751
//! (PodUtils/podrunner#83).
//!
//! ⭐ The guest needs no NIC for it (`--podvm-net none`). QEMU gives the
//! guest one `virtio-serial` port, `podvm.ch`, on a chardev socket of the
//! run. In the guest, `podvm guest-channel PORT` listens on
//! `127.0.0.1:PORT` and opens one stream of `pod-link` over the port for
//! each connection; on the host, podvm accepts each stream and dials
//! `HOST_SOCKET` for it. The caller's socket decides what the guest can
//! reach: podrunner puts its egress module there.
//!
//! ⚠ The port is a character device, and a `tokio::fs::File` runs one
//! operation at a time: a read that waits for the host would stop each
//! write. The guest reads one descriptor of the port and writes a
//! duplicate of it.

use std::path::{Path, PathBuf};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};
use std::time::{Duration, Instant};

use podvm_image::error::EXIT_FLAG_ERROR;

/// The name of the port in the guest.
pub const PORT_NAME: &str = "podvm.ch";
/// The file that `guest-channel` writes once it listens.
pub const READY: &str = "/podvm-ch.ready";
/// The file that `guest-channel --sealed` writes, with the reason, where
/// the bundle does not unpack: the init ends the run at once with it, and
/// does not wait for [`READY`] to its bound (TODO/machine.md T-1954,
/// PodUtils/podvm#538).
pub const FAILED: &str = "/podvm-ch.failed";

/// `HOST_SOCKET:127.0.0.1:PORT`. The host socket is an absolute path; the
/// address in the guest is the loopback.
pub fn parse(verb: &str, a: &str) -> Result<(PathBuf, u16), i32> {
    let bad = |why: &str| {
        eprintln!(
            "podvm {verb}: --podvm-channel takes HOST_SOCKET:127.0.0.1:PORT, not {a:?}: {why} \
             (TODO/machine.md T-1751)"
        );
        EXIT_FLAG_ERROR
    };
    let mut it = a.rsplitn(3, ':');
    let (Some(port), Some(addr), Some(host)) = (it.next(), it.next(), it.next()) else {
        return Err(bad("three parts"));
    };
    if addr != "127.0.0.1" {
        return Err(bad("the address in the guest is 127.0.0.1"));
    }
    let port =
        crate::number::check(&crate::number::CHANNEL_PORT, port).map_err(|why| bad(&why))? as u16;
    if !host.starts_with('/') {
        return Err(bad("the host socket is an absolute path"));
    }
    Ok((PathBuf::from(host), port))
}

/// The chardev socket of the run, in a directory of its own beside the
/// stderr socket (a short path: a Unix socket path has at most 108 bytes).
/// QEMU's chardev server takes its first client, so no other user may
/// reach the socket before podvm: [`make_dir`] makes the directory 0700.
pub fn socket_path(err_sock: &Path) -> PathBuf {
    err_sock.with_extension("chd").join("s")
}

/// Make the directory of [`socket_path`], mode 0700, new for this run.
pub fn make_dir(sock: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    let dir = sock.parent().expect("a socket in a directory");
    let _ = std::fs::remove_dir_all(dir);
    std::fs::DirBuilder::new().mode(0o700).create(dir)
}

/// The emulator's arguments: a second `virtio-serial` bus with one port.
pub fn argv(sock: &Path) -> Vec<String> {
    vec![
        "-device".into(),
        "virtio-serial-pci,id=podvmch".into(),
        "-chardev".into(),
        format!(
            "socket,id=podvmchd,path={},server=on,wait=off",
            pod_guest::plan::options::escape(sock)
        ),
        "-device".into(),
        format!("virtserialport,bus=podvmch.0,chardev=podvmchd,name={PORT_NAME}"),
    ]
}

fn runtime() -> std::io::Result<tokio::runtime::Runtime> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
}

/// The host side for this run. The caller starts it once the emulator is
/// up, and after any save or load of its state.
pub(super) fn starter(
    r: &super::Request,
    err_sock: &Path,
    deadline: Instant,
    gone: Arc<AtomicBool>,
) -> Option<impl FnOnce() + Send + 'static> {
    let host = r.channel.as_ref().map(|(host, _)| host.clone());
    let bundle = r.sealed.clone();
    let sock = socket_path(err_sock);
    // TODO/net.md T-2198: the stream sockets of a box of `run -d`, where the
    // boot gave it the port (its directory, [`make_dir`]): a guest with no
    // podvm has no agent to answer.
    let boxed = r
        .keeper
        .as_ref()
        .filter(|_| sock.parent().is_some_and(Path::is_dir))
        .map(|k| k.link.clone());
    (host.is_some() || bundle.is_some() || boxed.is_some()).then(|| {
        let ends = Ends {
            host,
            bundle,
            boxed,
        };
        move || serve(sock, ends, deadline, gone)
    })
}

/// What the host side serves: the socket that each stream of the guest
/// dials, the bundle of a sealed run, and the sockets of a box.
struct Ends {
    host: Option<PathBuf>,
    bundle: Option<Vec<u8>>,
    boxed: Option<super::link::Paths>,
}

/// Connect to the chardev socket, then dial `host` for each stream
/// that the guest opens, until the emulator ends. With `bundle`
/// (`--podvm-sealed`), the first stream gets the bundle, and no host file
/// holds it ([`super::sealed`]). With `boxed`, the sockets of the box
/// open streams into the guest ([`super::link`]).
fn serve(sock: PathBuf, ends: Ends, deadline: Instant, gone: Arc<AtomicBool>) {
    let Ends {
        host,
        bundle,
        boxed,
    } = ends;
    std::thread::spawn(move || {
        let Ok(rt) = runtime() else { return };
        rt.block_on(async move {
            // The sockets of a box exist from the start: a connection waits
            // for the agent of the guest (`link::WAITS`).
            let (shared, rx) = tokio::sync::watch::channel(None);
            if let Some(p) = &boxed {
                super::link::serve(p, rx, super::link::WAITS);
            }
            let carrier = loop {
                if gone.load(Ordering::Acquire) {
                    return;
                }
                match tokio::net::UnixStream::connect(&sock).await {
                    Ok(s) => break s,
                    Err(_) if Instant::now() < deadline => {
                        tokio::time::sleep(Duration::from_millis(50)).await
                    }
                    Err(_) => return,
                }
            };
            // TODO/net.md T-2198: the link starts when the guest speaks.
            // Until the guest opens its port, QEMU reads nothing of the
            // socket, and a link that heard nothing for 30 s is dead: a boot
            // under TCG takes longer.
            loop {
                if gone.load(Ordering::Acquire) {
                    return;
                }
                match tokio::time::timeout(Duration::from_millis(500), carrier.readable()).await {
                    Ok(Ok(())) => break,
                    Ok(Err(_)) => return,
                    Err(_) => {}
                }
            }
            let Ok(link) =
                pod_link::Link::new(carrier, pod_link::Role::Listener, Default::default())
            else {
                return;
            };
            let link = Arc::new(link);
            let _ = shared.send(Some(link.clone()));
            let mut bundle = bundle;
            while let Ok(mut stream) = link.accept().await {
                if let Some(b) = bundle.take() {
                    tokio::spawn(async move {
                        use tokio::io::AsyncWriteExt;
                        let _ = stream.write_all(&b).await;
                        let _ = stream.shutdown().await;
                        // The guest closes the stream once it read all.
                        let _ = tokio::io::copy(&mut stream, &mut tokio::io::sink()).await;
                    });
                    continue;
                }
                let Some(host) = host.clone() else { continue };
                tokio::spawn(async move {
                    match tokio::net::UnixStream::connect(&host).await {
                        Ok(mut h) => {
                            let _ = tokio::io::copy_bidirectional(&mut stream, &mut h).await;
                        }
                        Err(e) => eprintln!(
                            "podvm: machine tier: --podvm-channel: {}: {e}",
                            host.display()
                        ),
                    }
                });
            }
        });
    });
}

/// The device of the port named [`PORT_NAME`], from sysfs.
fn port_device() -> Option<PathBuf> {
    for e in std::fs::read_dir("/sys/class/virtio-ports").ok()?.flatten() {
        let name = std::fs::read_to_string(e.path().join("name")).unwrap_or_default();
        if name.trim() == PORT_NAME {
            return Some(Path::new("/dev").join(e.file_name()));
        }
    }
    None
}

/// `podvm guest-channel PORT`, in a guest: listen on `127.0.0.1:PORT` and
/// carry each connection over the port. It writes [`READY`] once it
/// listens, and runs until the guest ends.
pub fn guest_main(args: &[String]) -> i32 {
    // TODO/machine.md T-1750: the exec server of a detached guest.
    if args.first().is_some_and(|a| a == "exec") {
        return super::exec::guest_main(&args[1..]);
    }
    let sealed = args.first().is_some_and(|a| a == "--sealed");
    let rest = &args[usize::from(sealed)..];
    // TODO/net.md T-2198: with no port, the agent only answers the streams
    // of the host (a box of `run -d`).
    let port = match rest.first().map(|p| p.parse::<u16>()) {
        Some(Ok(p)) => Some(p),
        None => None,
        _ => {
            eprintln!("podvm guest-channel: name the port");
            return EXIT_FLAG_ERROR;
        }
    };
    if let Err(e) = super::net::lo_up() {
        eprintln!("podvm guest-channel: {e}");
    }
    let mut dev = port_device();
    for _ in 0..100 {
        if dev.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
        dev = port_device();
    }
    let Some(dev) = dev else {
        eprintln!("podvm guest-channel: no virtio port named {PORT_NAME}");
        return 1;
    };
    let opened = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open(&dev)
        .and_then(|f| Ok((f.try_clone()?, f)));
    let (r, w) = match opened {
        Ok(p) => p,
        Err(e) => {
            eprintln!("podvm guest-channel: {}: {e}", dev.display());
            return 1;
        }
    };
    let Ok(rt) = runtime() else { return 1 };
    rt.block_on(async move {
        let carrier = tokio::io::join(tokio::fs::File::from_std(r), tokio::fs::File::from_std(w));
        let link = match pod_link::Link::new(carrier, pod_link::Role::Dialer, Default::default()) {
            Ok(l) => Arc::new(l),
            Err(e) => {
                eprintln!("podvm guest-channel: {e}");
                return 1;
            }
        };
        // TODO/net.md T-2198: each stream that the host opens reaches a port.
        tokio::spawn(super::link::inbound(link.clone(), super::link::WAITS.line));
        // TODO/machine.md T-1751: the bundle is the first stream.
        if sealed && let Err(e) = fetch(&link).await {
            // The init gives the reason once; a line here would cut its line.
            if std::fs::write(FAILED, format!("{e}\n")).is_err() {
                eprintln!("podvm guest-channel: the run bundle: {e}");
            }
            return 1;
        }
        let Some(port) = port else {
            let _ = std::fs::write(READY, b"");
            // The streams of the host go on until the guest ends.
            link.closed().await;
            return 0;
        };
        let listener = match tokio::net::TcpListener::bind(("127.0.0.1", port)).await {
            Ok(l) => l,
            Err(e) => {
                eprintln!("podvm guest-channel: 127.0.0.1:{port}: {e}");
                return 1;
            }
        };
        let _ = std::fs::write(READY, b"");
        while let Ok((mut tcp, _)) = listener.accept().await {
            match link.open() {
                Ok(mut s) => {
                    tokio::spawn(async move {
                        let _ = tokio::io::copy_bidirectional(&mut tcp, &mut s).await;
                    });
                }
                Err(e) => {
                    eprintln!("podvm guest-channel: {e}");
                    return 1;
                }
            }
        }
        0
    })
}

/// Read the bundle from the first stream, unpack it into `/` and write
/// the fragment of the run.
async fn fetch(link: &pod_link::Link) -> Result<(), String> {
    use tokio::io::AsyncReadExt;
    let mut s = link.open().map_err(|e| e.to_string())?;
    let mut b = Vec::new();
    (&mut s)
        .take(super::MAX_STDIN + 1)
        .read_to_end(&mut b)
        .await
        .map_err(|e| e.to_string())?;
    drop(s);
    if b.len() as u64 > super::MAX_STDIN {
        return Err(format!("more than {} bytes", super::MAX_STDIN));
    }
    let run = super::sealed::unpack(&b, Path::new("/"))?;
    std::fs::write(super::sealed::FRAGMENT, super::sealed::fragment(&run))
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_flag_names_a_host_socket_and_a_port_of_the_loopback() {
        assert_eq!(
            parse("run", "/run/egress.sock:127.0.0.1:8080").unwrap(),
            (PathBuf::from("/run/egress.sock"), 8080)
        );
        for bad in [
            "egress.sock:127.0.0.1:80",
            "/s:0.0.0.0:80",
            "/s:127.0.0.1:0",
            "/s:80",
            "/s:127.0.0.1:x",
        ] {
            assert!(parse("run", bad).is_err(), "{bad}");
        }
        let sock = socket_path(Path::new("/run/test/podvm-guest-n.err"));
        assert_eq!(sock, Path::new("/run/test/podvm-guest-n.chd/s"));
        let a = argv(&sock);
        assert!(a
            .iter()
            .any(|w| w == "virtserialport,bus=podvmch.0,chardev=podvmchd,name=podvm.ch"));
    }

    /// QEMU's chardev server takes its first client: the directory of the
    /// socket is the run's own, mode 0700.
    #[test]
    fn the_socket_directory_is_the_runs_own() {
        use std::os::unix::fs::PermissionsExt;
        let err = std::env::temp_dir().join(format!("podvm-ch-{}.err", std::process::id()));
        let sock = socket_path(&err);
        make_dir(&sock).unwrap();
        let m = std::fs::metadata(sock.parent().unwrap()).unwrap();
        assert_eq!(m.permissions().mode() & 0o777, 0o700);
        let _ = std::fs::remove_dir_all(sock.parent().unwrap());
    }
}
