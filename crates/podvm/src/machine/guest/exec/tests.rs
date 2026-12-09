use super::serve::{parse, serve, Req};
use super::*;

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

/// The frames round-trip, and the request carries argv, env, workdir and
/// the mode, which the guest reads back.
#[test]
fn machine_exec_frames_round_trip() {
    let mut f = frame(b'1', b"out");
    f.extend(frame(b'X', &7i32.to_be_bytes()));
    let mut r = &f[..];
    assert_eq!(read_frame(&mut r), Some((b'1', b"out".to_vec())));
    assert_eq!(
        read_frame(&mut r),
        Some((b'X', 7i32.to_be_bytes().to_vec()))
    );
    assert_eq!(read_frame(&mut r), None);
    let mode = Mode {
        tty: true,
        stdin: true,
        size: Some((40, 120)),
    };
    let q = request(
        (&s(&["sh", "-c", "exit 3"]), Some("nobody")),
        &s(&["A=1"]),
        "/w",
        mode,
    );
    assert!(q.ends_with('\n') && !q.trim().contains('\n'));
    assert_eq!(
        parse(q.trim().as_bytes()),
        Req {
            argv: s(&["sh", "-c", "exit 3"]),
            env: s(&["A=1"]),
            workdir: Some("/w".into()),
            tty: true,
            stdin: true,
            size: Some((40, 120)),
            user: Some("nobody".into()),
        }
    );
    // No size, and a line that is no request: no command, no mode.
    let q = request((&[], None), &[], "", Mode::default());
    assert_eq!(parse(q.trim().as_bytes()), Req::default());
    assert_eq!(parse(b"not json"), Req::default());
    assert_eq!(
        parse(br#"{"argv":["a"],"rows":0,"cols":80}"#).size,
        None,
        "a window of 0 rows is none"
    );
    assert_eq!(
        parse(br#"{"argv":["a"],"rows":70000,"cols":80}"#).size,
        None,
        "a side past u16 is none"
    );
}

/// What one `serve` gave: the bytes of stdout (`1`), of stderr (`2`), and
/// the exit code.
fn answer_of(bytes: &[u8]) -> (String, String, Option<i32>, usize) {
    let mut r = bytes;
    let (mut out, mut err, mut code, mut codes) = (Vec::new(), Vec::new(), None, 0);
    while let Some((t, b)) = read_frame(&mut r) {
        match t {
            b'1' => out.extend(b),
            b'2' => err.extend(b),
            b'X' => {
                code = Some(i32::from_be_bytes([b[0], b[1], b[2], b[3]]));
                codes += 1;
            }
            other => panic!("tag {other}"),
        }
    }
    let text = |b: Vec<u8>| String::from_utf8_lossy(&b).into_owned();
    (text(out), text(err), code, codes)
}

/// TODO/cli.md T-2043, T-1750: one table for each mode of the exec port:
/// pipes or a pty, with or without the stdin of the host, the end of that
/// stdin, a host that leaves, and a command that does not start. Each
/// case gives one exit code, once, after its output. A pty case needs a
/// pty of this host; where none opens, the case is named as not run.
#[test]
fn the_exec_port_serves_each_mode_with_one_exit_code() {
    struct Case {
        what: &'static str,
        mode: Mode,
        argv: &'static [&'static str],
        // The frames of the host after the line.
        input: Vec<Vec<u8>>,
        code: i32,
        out: &'static str,
        err: &'static str,
    }
    let z = || frame(b'Z', &[]);
    let pipe = Mode::default();
    let piped_in = Mode {
        stdin: true,
        ..Mode::default()
    };
    let tty = Mode {
        tty: true,
        size: Some((33, 77)),
        ..Mode::default()
    };
    let tty_in = Mode { stdin: true, ..tty };
    let cases = [
        Case {
            what: "pipes, no stdin",
            mode: pipe,
            argv: &[
                "sh",
                "-c",
                "echo hi; echo e >&2; read x || echo eof; exit 4",
            ],
            input: vec![],
            code: 4,
            out: "hi\neof\n",
            err: "e\n",
        },
        Case {
            what: "pipes, stdin to its end",
            mode: piped_in,
            argv: &["sh", "-c", "cat; exit 6"],
            input: vec![
                frame(b'0', b"a\n"),
                frame(b'0', b"b"),
                frame(b'E', &[]),
                z(),
            ],
            code: 6,
            out: "a\nb",
            err: "",
        },
        Case {
            what: "pipes, the host leaves with no Z",
            mode: piped_in,
            argv: &["sh", "-c", "cat; exit 2"],
            input: vec![frame(b'0', b"part")],
            code: 2,
            out: "part",
            err: "",
        },
        Case {
            what: "a pty, no stdin",
            mode: tty,
            argv: &[
                "sh",
                "-c",
                "test -t 0 && test -t 1 && test -t 2 && stty size; exit 5",
            ],
            input: vec![],
            code: 5,
            out: "33 77",
            err: "",
        },
        Case {
            what: "a pty with stdin",
            mode: tty_in,
            argv: &["sh", "-c", "read x; echo got-$x; exit 3"],
            input: vec![frame(b'0', b"abc\n"), z()],
            code: 3,
            out: "got-abc",
            err: "",
        },
        Case {
            what: "a pty, the host leaves: SIGHUP",
            mode: tty_in,
            argv: &["sh", "-c", "read x; echo never"],
            input: vec![],
            code: 129,
            out: "",
            err: "",
        },
        Case {
            what: "a command that does not exist",
            mode: piped_in,
            argv: &["/nonexistent/podvm-exec-test"],
            input: vec![frame(b'0', b"lost"), z()],
            code: 127,
            out: "",
            err: "podvm guest-exec: /nonexistent/podvm-exec-test: ",
        },
        Case {
            what: "no command",
            mode: tty_in,
            argv: &[],
            input: vec![z()],
            code: 125,
            out: "",
            err: "no command",
        },
    ];
    // A harness under `nohup` ignores SIGHUP, and a child keeps that over
    // exec. The test makes it so, whatever the harness is: the hangup of
    // a pty must still reach the command. The test gives no stdin to a
    // child either: each mode sets its own.
    unsafe extern "C" {
        fn signal(sig: i32, handler: usize) -> usize;
    }
    // SAFETY: SIG_IGN (1) for SIGHUP; no handler of the test runs.
    unsafe { signal(1, 1) };
    let has_pty = crate::run::pty::Pty::open().is_ok();
    for (i, c) in cases.iter().enumerate() {
        if c.mode.tty && !has_pty && !c.argv.is_empty() {
            eprintln!(
                "T-2043: no pty opens here; the case {:?} did not run",
                c.what
            );
            continue;
        }
        let path = std::env::temp_dir().join(format!(
            "podvm-exec-{}-{i}-{:x}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_nanos())
        ));
        let file = std::fs::File::create(&path).unwrap();
        let line = request((&s(c.argv), None), &[], "", c.mode);
        let input: Vec<u8> = c.input.concat();
        let mut port = &input[..];
        serve(line.trim().as_bytes(), &mut port, &file, None);
        drop(file);
        let bytes = std::fs::read(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        let (out, err, code, codes) = answer_of(&bytes);
        assert_eq!(code, Some(c.code), "{}: {out:?} {err:?}", c.what);
        assert_eq!(codes, 1, "{}: one exit code", c.what);
        assert!(
            port.is_empty(),
            "{}: each frame of the host was read",
            c.what
        );
        if c.mode.tty {
            assert!(out.contains(c.out), "{}: {out:?}", c.what);
            assert!(!out.contains("never"), "{}: {out:?}", c.what);
        } else {
            assert_eq!(out, c.out, "{}", c.what);
        }
        assert!(err.contains(c.err), "{}: {err:?}", c.what);
    }
}
