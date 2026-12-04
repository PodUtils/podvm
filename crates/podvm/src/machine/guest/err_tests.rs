//! TODO/machine.md T-2221: a line of podvm in the guest before the command
//! (the bound of the boot of the image's init, a root that did not come,
//! an early end of the init) reaches the stderr of the host once, and
//! never its stdout, with the second port of the guest or without it.

use crate::machine::guest::init::{self, Console, Line};
use std::path::{Path, PathBuf};

/// The host's relay of the console bytes `console` and the bytes of the
/// second port `port`: (stdout, stderr, the exit code), as `drive` gives
/// them.
fn relay(nonce: &str, console: &[u8], port: &[u8]) -> (Vec<u8>, Vec<u8>, Option<i32>) {
    let mut c = Console::new(nonce);
    let (mut out, mut err, mut code) = (Vec::new(), port.to_vec(), None);
    for l in console.split(|&b| b == b'\n') {
        let line = c.line(l);
        out.extend(init::stdout_bytes(&line));
        match line {
            Line::Err(text) => err.extend([text, b"\n"].concat()),
            Line::Exit(n, _) => {
                code = Some(n);
                break;
            }
            _ => {}
        }
    }
    (out, err, code)
}

/// One rule for each row: the line is on stderr once, stdout is empty, and
/// the code is 125. A row is (the second port takes the line, the line).
#[test]
fn a_line_before_the_command_reaches_stderr_once_and_not_stdout() {
    let bound = "podvm: machine tier: --podvm-init=image: the init of the image did not \
                 finish its boot in 60 s (PODVM_INIT_BOOT_TIMEOUT): systemctl \
                 is-system-running gives \"starting\":  (TODO/machine.md T-1994)\n";
    let two = "podvm: machine tier: first\nsecond\n";
    for (port_ok, line) in [(true, bound), (false, bound), (false, two), (true, two)] {
        let mut console = b"\x1b[6n\x1b]3008;type=boot\x1b\\".to_vec();
        let mut port = Vec::new();
        crate::machine::guest::disk::end_with("n1", line, &mut console, |t| {
            port.extend(t.as_bytes());
            port_ok
        });
        if !port_ok {
            port.clear();
        }
        let (out, err, code) = relay("n1", &console, &port);
        let row = format!("port {port_ok}, {line:?}");
        assert_eq!(String::from_utf8_lossy(&out), "", "{row}");
        assert_eq!(String::from_utf8_lossy(&err), line, "{row}");
        assert_eq!(code, Some(125), "{row}");
    }
}

/// The marker needs the nonce of the run and the start of a line after
/// the ready marker; each other form is output, as a forged exit marker is.
#[test]
fn the_err_marker_needs_the_nonce_and_the_start_of_a_line() {
    let mut c = Console::new("n1");
    assert_eq!(c.line(b"PODVM-ERR-n1 early"), Line::Before);
    assert_eq!(c.line(b"PODVM-READY-n1\r"), Line::Ready);
    for (line, want) in [
        (&b"PODVM-ERR-n1 why\r"[..], Line::Err(b"why")),
        (b"PODVM-ERR-n1 \xff", Line::Err(b"\xff")),
        (b"PODVM-ERR-n1 ", Line::Err(b"")),
        (b"PODVM-ERR-n2 why", Line::Out(b"PODVM-ERR-n2 why")),
        (b"PODVM-ERR-n1why", Line::Out(b"PODVM-ERR-n1why")),
        (b"x PODVM-ERR-n1 why", Line::Out(b"x PODVM-ERR-n1 why")),
    ] {
        assert_eq!(c.line(line), want, "{:?}", String::from_utf8_lossy(line));
    }
    assert_eq!(
        super::err_lines("n1", "a\nb\n"),
        "PODVM-ERR-n1 a\nPODVM-ERR-n1 b\n"
    );
}

/// The init scripts that end before the command take the same rule: the
/// second port where it is there, else the marked lines, never the bare
/// console (TODO/machine.md T-2221: the reason of `guest-9p` and of the
/// channel reached stdout). Each line of a script that ends the run with
/// 125 finds the port and marks its lines; no line writes `>&2` but the
/// copy of the command's own stderr. The shell form marks each line of its
/// source.
#[test]
fn the_early_ends_of_the_init_mark_their_lines_without_a_port() {
    use crate::machine::guest::{init::Chan, init::Held, vol::Vol};
    let n = "abc1";
    let argv = ["true".to_string()];
    let vols = [Vol {
        tag: "podvm0".into(),
        guest: "/v".into(),
        ro: false,
        mapped: false,
    }];
    let chan = |sealed| {
        Some(Chan {
            port: Some(5),
            sealed,
        })
    };
    let scripts = [
        init::early_exit_with(n, "why", None),
        init::early_exit_with(n, "why", Some("/podvm-pvm.err")),
        init::disk_fail(n),
        init::script(n, &argv, &[], "/w", true, &vols, None, chan(false)),
        init::script(n, &argv, &[], "/w", false, &vols, Some(""), chan(true)),
        init::with_pids(
            init::script(n, &argv, &[], "/w", false, &[], None, None),
            Some("9"),
            n,
        ),
        init::job(n, &argv, &[], "/w", &vols, Some(5), Some("9"), Held::Ns),
        init::job(n, &argv, &[], "/w", &vols, Some(5), None, Held::Pid1),
    ];
    let mut ends = 0;
    for s in &scripts {
        for l in s.lines() {
            assert!(
                !l.contains(">&2") || l.contains("cat /podvm-err >&2"),
                "{l}"
            );
            if l.contains(&format!("PODVM-EXIT-{n} 125")) {
                ends += 1;
                assert!(l.contains("-c \"$E\""), "{l}");
                assert!(l.contains(&format!("{}{n} $x", super::ERR_MARK)), "{l}");
            }
        }
    }
    // Each early end is there: the 3 alone, `cd` (5), `guest-9p` (4), the
    // process limit (2), the channel (2), the bundle (3).
    assert_eq!(ends, 19);
    let o = std::process::Command::new("sh")
        .arg("-c")
        .arg(super::sh_err_lines(n, "printf 'a b\\n\\\\t\\nlast'"))
        .output()
        .unwrap();
    assert!(o.status.success());
    assert_eq!(
        String::from_utf8_lossy(&o.stdout),
        "PODVM-ERR-abc1 a b\nPODVM-ERR-abc1 \\t\nPODVM-ERR-abc1 last\n"
    );
}

/// A sysfs under a directory of the test, removed on drop.
struct Sys(PathBuf);

impl Drop for Sys {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A row of the sysfs of a guest: the UART type of `ttyS1`, the virtio
/// ports as (node, name), and the node of the second port.
type Row<'a> = (Option<&'a str>, &'a [(&'a str, &'a str)], Option<&'a str>);

/// The guest finds its second port as `ERR_PORT` of the init does, one
/// [`Row`] at a time.
#[test]
fn the_guest_finds_its_second_port_as_the_init_does() {
    use std::sync::atomic::{AtomicU32, Ordering};
    static N: AtomicU32 = AtomicU32::new(0);
    let rows: &[Row] = &[
        (Some("4\n"), &[], Some("ttyS1")),
        (Some("0\n"), &[], None),
        (None, &[], Some("ttyS1")),
        (
            Some("0\n"),
            &[("vport0p1", "podvm.err\n")],
            Some("vport0p1"),
        ),
        (Some("4\n"), &[("vport0p1", "podvm.err")], Some("vport0p1")),
        (Some("0\n"), &[("vport0p1", "other\n")], None),
        (
            Some("4\n"),
            &[("vport0p1", "other"), ("vport1p1", "podvm.err")],
            Some("vport1p1"),
        ),
    ];
    for (i, (ty, ports, want)) in rows.iter().enumerate() {
        let sys = Sys(std::env::temp_dir().join(format!(
            "podvm-t2221-{}-{}-{i}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        )));
        let _ = std::fs::remove_dir_all(&sys.0);
        std::fs::create_dir_all(sys.0.join("class/tty/ttyS1")).unwrap();
        if let Some(t) = ty {
            std::fs::write(sys.0.join("class/tty/ttyS1/type"), t).unwrap();
        }
        for (node, name) in *ports {
            let d = sys.0.join("class/virtio-ports").join(node);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("name"), name).unwrap();
        }
        let got = super::guest_port(&sys.0, Path::new("/dev"));
        assert_eq!(got, want.map(|w| Path::new("/dev").join(w)), "row {i}");
    }
}
