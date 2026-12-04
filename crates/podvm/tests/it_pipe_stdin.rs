//! TODO/cli.md T-2070 (OR-B38-13 of the seventh outside pass, decision
//! C35): `-i` with `-t` needs a terminal on stdin, as docker's. With a pipe
//! on stdin, `run -it` and `exec -it` print "the input device is not a
//! TTY" and exit 1 before any pull or start: no record of `run --rm`
//! stays, and the payload reads nothing. `-i` alone pipes the input, `-t`
//! alone runs with no input, and `-it` on a terminal reads the keys.
//!
//! Before (T-2070, `f0f8292a`), podvm relayed the pipe into a pty: the
//! payload read a pipe as a terminal, and the hangup of the pty at the end
//! of the pipe ended podvm with 129 before its record (QA-B42-12).
//!
//! One table: (argv, stdin a pipe or a terminal) and the outcome.

mod host_image;
mod tty_session;
use host_image::{podvm, text};

use std::io::Write;
use std::process::{Command, Stdio};
use std::time::Duration;

const IMAGE: &str = "localhost/t2070it:1";
const NAME: &str = "t2070-it";
const LINE: &str = "the input device is not a TTY";

/// The outcome of one row.
enum Want {
    /// Exit 1 with the line, and the payload ran nothing.
    Refused,
    /// The exit code of the payload, and a text on stdout ("" for none).
    Code(i32, &'static str),
}

/// podvm with `args` and a pipe on stdin that carries one line; the code,
/// stdout and stderr, or the failure.
fn on_pipe(store: &std::path::Path, args: &[&str]) -> Result<(i32, String, String), String> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_podvm"))
        .env("PODVM_SPARE_TREE", "0")
        .env("PODVM_STORE", store)
        .args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| e.to_string())?;
    // A refusal can close the pipe before the write: that is no failure.
    let mut input = child.stdin.take().unwrap();
    let _ = input.write_all(b"line-t2070\n");
    drop(input);
    let pid = child.id();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(child.wait_with_output());
    });
    let Ok(Ok(out)) = rx.recv_timeout(Duration::from_secs(60)) else {
        let _ = Command::new("kill").args(["-9", &pid.to_string()]).status();
        return Err(format!("{args:?}: podvm did not end in 60 s"));
    };
    Ok((
        out.status.code().unwrap_or(-1),
        text(&out.stdout),
        text(&out.stderr),
    ))
}

#[test]
fn i_with_t_refuses_a_stdin_that_is_no_terminal() {
    let Some(tar) = host_image::layout(IMAGE, &["cat", "sleep"]) else {
        eprintln!("T-2070: this host has no glibc or dash at the x86_64 paths; skipped");
        return;
    };
    let (dir, store) = host_image::store_with("t2070it", tar);
    let d = podvm(
        &store,
        &["run", "-d", "--name", NAME, IMAGE, "sleep", "120"],
    );
    assert!(d.status.success(), "run -d: {}", text(&d.stderr));
    let cat3: &[&str] = &["sh", "-c", "cat; exit 3"];
    let exit3: &[&str] = &["sh", "-c", "exit 3"];
    let read3: &[&str] = &["sh", "-c", "read l; echo got-$l; exit 3"];
    let with = |head: &[&'static str], tail: &[&'static str]| -> Vec<&'static str> {
        head.iter().chain(tail).copied().collect()
    };
    // (argv, a terminal on stdin, the outcome)
    let rows: Vec<(Vec<&str>, bool, Want)> = vec![
        (
            with(&["run", "--rm", "-it", IMAGE], cat3),
            false,
            Want::Refused,
        ),
        (with(&["exec", "-it", NAME], cat3), false, Want::Refused),
        (
            with(&["run", "--rm", "-i", "-t", IMAGE], cat3),
            false,
            Want::Refused,
        ),
        (
            with(&["run", "--rm", "--interactive", "--tty", IMAGE], cat3),
            false,
            Want::Refused,
        ),
        (
            with(&["run", "--rm", "-i", IMAGE], cat3),
            false,
            Want::Code(3, "line-t2070"),
        ),
        (
            with(&["exec", "-i", NAME], cat3),
            false,
            Want::Code(3, "line-t2070"),
        ),
        (
            with(&["run", "--rm", "-t", IMAGE], exit3),
            false,
            Want::Code(3, ""),
        ),
        (with(&["exec", "-t", NAME], exit3), false, Want::Code(3, "")),
        (
            with(&["run", "--rm", "-it", IMAGE], read3),
            true,
            Want::Code(3, "got-k1"),
        ),
        (
            with(&["exec", "-it", NAME], read3),
            true,
            Want::Code(3, "got-k1"),
        ),
    ];
    let terminal = tty_session::pty().is_some();
    if !terminal {
        eprintln!("T-2070: /dev/ptmx does not open here; the rows of a terminal are skipped");
    }
    let mut failures = Vec::new();
    for (args, on_terminal, want) in &rows {
        let got = if *on_terminal {
            if !terminal {
                continue;
            }
            tty_session::session(&store, args, &[(b"k1\n", "got-k1", 1)])
                .map(|(code, out)| (code, out.clone(), out))
        } else {
            on_pipe(&store, args)
        };
        let (code, stdout, stderr) = match got {
            Ok(g) => g,
            Err(e) => {
                failures.push(e);
                continue;
            }
        };
        let ok = match want {
            Want::Refused => {
                code == 1
                    && stderr.contains(LINE)
                    && stderr.lines().count() == 1
                    && !stdout.contains("line-t2070")
            }
            Want::Code(c, out) => code == *c && stdout.contains(out) && !stderr.contains(LINE),
        };
        if !ok {
            failures.push(format!(
                "{args:?} (terminal {on_terminal}): exit {code}, stdout {stdout:?}, stderr {stderr:?}"
            ));
        }
    }
    let ps = podvm(&store, &["ps", "-a", "--format", "{{.Names}}"]);
    let names = text(&ps.stdout);
    let _ = podvm(&store, &["rm", "-f", NAME]);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(names.trim(), NAME, "a record of run --rm stays");
    assert!(failures.is_empty(), "{failures:#?}");
}
