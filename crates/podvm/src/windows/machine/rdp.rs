//! TODO/machine.md T-1869: `podvm windows rdp NAME` waits until the RDP
//! service of a desktop machine answers on its forward of `-p`, and
//! `podvm windows creds NAME` prints the user and the password of the
//! machine.
//!
//! ⛔ The password is printed only on request, by `creds`; `run -d`, `rdp`
//! and each log name the verb, never the password.

use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use podvm_image::error::{EXIT_FLAG_ERROR, EXIT_RUNTIME_ERROR};
use podvm_windows::machines::Record;

use super::find;

/// The wait of `rdp` with no `--podvm-timeout`: a boot of Windows Server
/// 2025 under KVM to its logon screen (estimate, T-1877 measures it).
const RDP_WAIT: Duration = Duration::from_secs(300);
/// The bound of one attempt, and the pause between two.
const ATTEMPT: Duration = Duration::from_secs(5);
const PAUSE: Duration = Duration::from_secs(2);

/// The user of a golden image (`podvm_windows::answer`, T-1867).
const USER: &str = "podvm";

const RDP_USAGE: &str = "usage: podvm windows rdp NAME [--podvm-timeout SECONDS]";
const CREDS_USAGE: &str = "usage: podvm windows creds NAME";

/// The desktop machine `name`, or the refusal on stderr.
fn desktop(verb: &str, name: &str) -> Result<Record, i32> {
    let Some(r) = find(name) else {
        eprintln!("podvm windows {verb}: no machine {name:?} (`podvm ps -a` lists them)");
        return Err(EXIT_RUNTIME_ERROR);
    };
    if r.flavor != "desktop" {
        eprintln!(
            "podvm windows {verb}: {} is a {} machine, which has no RDP service and no \
             account; a setup ISO of the catalog (windows:2025, 11, 10) has both",
            r.name, r.flavor
        );
        return Err(EXIT_RUNTIME_ERROR);
    }
    Ok(r)
}

/// The address of the host where the forward of guest port 3389/tcp of
/// `forwards` listens; 0.0.0.0 is reached on the loopback.
pub(crate) fn rdp_addr(forwards: &str) -> Option<SocketAddr> {
    forwards
        .split(',')
        .filter_map(crate::run::publish::forward_of)
        .find(|f| f.guest_port == 3389 && f.proto.word() == "tcp")
        .map(|f| {
            let ip = if f.host.is_unspecified() {
                Ipv4Addr::LOCALHOST
            } else {
                f.host
            };
            SocketAddr::V4(SocketAddrV4::new(ip, f.host_port))
        })
}

/// `podvm windows rdp NAME [--podvm-timeout SECONDS]`.
pub(crate) fn rdp(args: &[String]) -> i32 {
    let (mut name, mut wait) = (None, RDP_WAIT);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-h" | "--help" => {
                println!("{RDP_USAGE}");
                return 0;
            }
            "--podvm-timeout" => {
                let Some(v) = it.next() else {
                    eprintln!("podvm windows rdp: --podvm-timeout needs a value\n{RDP_USAGE}");
                    return EXIT_FLAG_ERROR;
                };
                match crate::number::flag("windows rdp", &crate::number::PODVM_TIMEOUT, v) {
                    Ok(s) => wait = Duration::from_secs(s),
                    Err(c) => return c,
                }
            }
            s if s.starts_with('-') || name.is_some() => {
                eprintln!("podvm windows rdp: {s:?} is no argument of rdp\n{RDP_USAGE}");
                return EXIT_FLAG_ERROR;
            }
            s => name = Some(s.to_string()),
        }
    }
    let Some(name) = name else {
        eprintln!("podvm windows rdp: a NAME is required\n{RDP_USAGE}");
        return EXIT_FLAG_ERROR;
    };
    let r = match desktop("rdp", &name) {
        Ok(r) => r,
        Err(c) => return c,
    };
    let Some(addr) = rdp_addr(&r.forwards) else {
        eprintln!(
            "podvm windows rdp: {} publishes no port 3389; `podvm run -d -p 3389 ...` \
             publishes it on a free port of the loopback",
            r.name
        );
        return EXIT_RUNTIME_ERROR;
    };
    let t0 = Instant::now();
    let mut last = String::from("no attempt");
    while t0.elapsed() < wait {
        if !find(&name).is_some_and(|r| r.running()) {
            eprintln!(
                "podvm windows rdp: the machine {name} does not run: {}",
                find(&name).map_or_else(|| "it is gone".to_string(), |r| r.status())
            );
            return EXIT_RUNTIME_ERROR;
        }
        // The bound of one attempt is a deadline (PodUtils/podvm#755 ask 1):
        // the connect, the request and each read share it.
        match pod_guest::rdp::ready(addr, Instant::now() + ATTEMPT) {
            Ok(answer) => {
                println!("{addr}");
                eprintln!(
                    "podvm windows rdp: {name}: {} after {} s; the user is {USER}, and \
                     `podvm windows creds {name}` prints the password",
                    confirm_line(answer),
                    t0.elapsed().as_secs()
                );
                return 0;
            }
            Err(why) => last = why.to_string(),
        }
        std::thread::sleep(PAUSE);
    }
    eprintln!(
        "podvm windows rdp: {name}: no X.224 Connection Confirm on {addr} within {} s; \
         the last attempt: {last}",
        wait.as_secs()
    );
    EXIT_RUNTIME_ERROR
}

/// The line of an answer of the RDP service. A Negotiation Failure is
/// also a service that answers: a client with standard RDP security can
/// connect, so `rdp` names the code and ends with 0, as before.
fn confirm_line(answer: pod_guest::rdp::Answer) -> String {
    use pod_guest::rdp::{Answer, Protocol};
    match answer {
        Answer::Ready(p) => format!(
            "X.224 Connection Confirm, {}",
            match p {
                Protocol::Standard => "standard RDP security".to_string(),
                Protocol::Tls => "TLS".to_string(),
                Protocol::CredSsp => "CredSSP".to_string(),
                Protocol::RdsTls => "RDSTLS".to_string(),
                Protocol::Other(v) => format!("protocol 0x{v:x}"),
            }
        ),
        Answer::Refused(code) => {
            format!("X.224 Connection Confirm, negotiation failure code {code}")
        }
    }
}

/// The file of the password beside the golden image `base`.
fn password_file(base: &str) -> PathBuf {
    super::super::install::password_path_of(Path::new(base))
}

/// `podvm windows creds NAME`: the user and the password of a desktop
/// machine, from the file of mode 0600 that the install wrote.
pub(crate) fn creds(args: &[String]) -> i32 {
    let name = match args {
        [h] if h == "-h" || h == "--help" => {
            println!("{CREDS_USAGE}");
            return 0;
        }
        [n] if !n.starts_with('-') => n,
        _ => {
            eprintln!("podvm windows creds: one NAME is required\n{CREDS_USAGE}");
            return EXIT_FLAG_ERROR;
        }
    };
    let r = match desktop("creds", name) {
        Ok(r) => r,
        Err(c) => return c,
    };
    let file = password_file(&r.base);
    match std::fs::read_to_string(&file) {
        Ok(p) if !p.trim().is_empty() => {
            println!("user: {USER}\npassword: {}", p.trim());
            0
        }
        Ok(_) => {
            eprintln!("podvm windows creds: {} is empty", file.display());
            EXIT_RUNTIME_ERROR
        }
        Err(e) => {
            eprintln!(
                "podvm windows creds: {}: {e}; `podvm pull {}` writes it with the golden image",
                file.display(),
                r.image
            );
            EXIT_RUNTIME_ERROR
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The forward of 3389/tcp gives the address; 0.0.0.0 is reached on
    /// the loopback; a machine with no such forward has none.
    #[test]
    fn windows_ports_rdp_address_of_the_forwards() {
        let cases: [(&str, Option<&str>); 5] = [
            ("tcp:127.0.0.1:33890:3389", Some("127.0.0.1:33890")),
            ("tcp:0.0.0.0:3390:3389", Some("127.0.0.1:3390")),
            (
                "tcp:127.0.0.1:8080:80,tcp:10.1.2.3:4000:3389",
                Some("10.1.2.3:4000"),
            ),
            ("udp:127.0.0.1:3389:3389", None),
            ("", None),
        ];
        for (forwards, want) in cases {
            assert_eq!(
                rdp_addr(forwards).map(|a| a.to_string()).as_deref(),
                want,
                "{forwards}"
            );
        }
    }

    /// Each answer of pod_guest::rdp gives the line of `rdp`; a
    /// Negotiation Failure names its code.
    #[test]
    fn windows_rdp_each_answer_has_its_line() {
        use pod_guest::rdp::{Answer, Protocol};
        let cases = [
            (Answer::Ready(Protocol::Standard), "standard RDP security"),
            (Answer::Ready(Protocol::Tls), "TLS"),
            (Answer::Ready(Protocol::CredSsp), "CredSSP"),
            (Answer::Ready(Protocol::RdsTls), "RDSTLS"),
            (Answer::Ready(Protocol::Other(0x10)), "protocol 0x10"),
            (Answer::Refused(5), "negotiation failure code 5"),
        ];
        for (answer, want) in cases {
            assert_eq!(
                confirm_line(answer),
                format!("X.224 Connection Confirm, {want}")
            );
        }
    }

    #[test]
    fn windows_ports_the_password_is_beside_the_golden_image() {
        assert_eq!(
            password_file("/s/windows/catalog/windows-2025.golden.qcow2"),
            Path::new("/s/windows/catalog/windows-2025.golden.password")
        );
    }
}
