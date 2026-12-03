//! TODO/cli.md T-2070 (OR-B38-13 of the seventh outside pass): `-it` with a
//! pipe on stdin. podvm leads the session of the pty, so the close of the
//! last master hangs the pty up and the kernel sends SIGHUP to podvm.
//! Before, the relay of the input closed its master at the end of the
//! pipe, and the reader of the output closed the last one after the
//! payload: podvm ended with 129 before its record, and `run --rm` left the
//! record `Dead`. Each row: the payload reads the pipe to its end, then
//! exits with 3; podvm gives 3 and the line of the pipe, and no record of
//! `run --rm` stays.

mod host_image;
use host_image::{podvm, text};

use std::io::Write;
use std::process::{Command, Stdio};
use std::time::Duration;

const IMAGE: &str = "localhost/t2070it:1";
const NAME: &str = "t2070-it";

#[test]
fn run_it_and_exec_it_give_the_code_of_the_payload_after_a_pipe_on_stdin() {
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
    let rows: &[(&str, &[&str])] = &[
        (
            "run --rm -it",
            &["run", "--rm", "-it", IMAGE, "sh", "-c", "cat; exit 3"],
        ),
        (
            "exec -it",
            &["exec", "-it", NAME, "sh", "-c", "cat; exit 3"],
        ),
    ];
    let mut failures = Vec::new();
    for (what, args) in rows {
        let mut child = Command::new(env!("CARGO_BIN_EXE_podvm"))
            .env("PODVM_SPARE_TREE", "0")
            .env("PODVM_STORE", &store)
            .args(*args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        // The end of the pipe: the drop closes it.
        let mut input = child.stdin.take().unwrap();
        input.write_all(b"line-t2070\n").unwrap();
        drop(input);
        let pid = child.id();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(child.wait_with_output());
        });
        let Ok(Ok(out)) = rx.recv_timeout(Duration::from_secs(60)) else {
            let _ = Command::new("kill").args(["-9", &pid.to_string()]).status();
            failures.push(format!("{what}: podvm did not end in 60 s"));
            continue;
        };
        let stdout = text(&out.stdout);
        if out.status.code() != Some(3) || !stdout.contains("line-t2070") {
            failures.push(format!(
                "{what}: {:?}, stdout {stdout:?}, stderr {:?}",
                out.status,
                text(&out.stderr)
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
