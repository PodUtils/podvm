//! TODO/cli.md T-2250 (QA-B43-05): the files of `--env-file`,
//! `--env-file0` and `--label-file` open as docker opens them: each path
//! that reads and is not a directory, with one ceiling for each shape.

use super::parse::envfile::{read_bounded, MAX_FLAG_FILE};
use std::io::Write;

/// One row: the shape of the path, and the start of the refusal (`None`:
/// taken, with this many bytes).
enum Want {
    Bytes(usize),
    Refused(&'static str),
}

#[test]
fn a_flag_file_is_each_readable_path_that_is_not_a_directory() {
    let dir = std::env::temp_dir().join(format!("podvm-flagfile-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let small = dir.join("small");
    std::fs::write(&small, "A=1\n").unwrap();
    let big = dir.join("big");
    std::fs::write(&big, vec![b'x'; MAX_FLAG_FILE as usize + 1]).unwrap();
    let at_ceiling = dir.join("ceiling");
    std::fs::write(&at_ceiling, vec![b'x'; MAX_FLAG_FILE as usize]).unwrap();

    // A pipe with a short body, and one with no end (the `<(...)` shape).
    let pipe = |body: Option<&'static [u8]>| {
        let (r, mut w) = std::io::pipe().unwrap();
        let t = std::thread::spawn(move || match body {
            Some(b) => {
                let _ = w.write_all(b);
            }
            None => while w.write_all(&[b'y'; 4096]).is_ok() {},
        });
        (r, t)
    };
    let (short_r, short_t) = pipe(Some(b"B=2\n"));
    let (endless_r, endless_t) = pipe(None);
    use std::os::fd::AsRawFd;
    let fd_path = |r: &std::io::PipeReader| format!("/proc/self/fd/{}", r.as_raw_fd());

    let rows: Vec<(String, Want)> = vec![
        (small.display().to_string(), Want::Bytes(4)),
        (
            at_ceiling.display().to_string(),
            Want::Bytes(MAX_FLAG_FILE as usize),
        ),
        ("/dev/null".into(), Want::Bytes(0)),
        (fd_path(&short_r), Want::Bytes(4)),
        (
            big.display().to_string(),
            Want::Refused(" is 1048577 bytes"),
        ),
        (fd_path(&endless_r), Want::Refused(" gives more than")),
        ("/dev/zero".into(), Want::Refused(" gives more than")),
        (dir.display().to_string(), Want::Refused(" is a directory")),
        (
            dir.join("none").display().to_string(),
            Want::Refused(": No such file"),
        ),
        (String::new(), Want::Refused(" is an empty path")),
    ];
    let mut bad = Vec::new();
    for (path, want) in &rows {
        match (read_bounded(path), want) {
            (Ok(b), Want::Bytes(n)) if b.len() == *n => {}
            (Err(e), Want::Refused(start)) if e.starts_with(start) => {}
            (got, _) => bad.push(format!("{path:?}: {:?}", got.map(|b| b.len()))),
        }
    }
    drop(short_r);
    drop(endless_r);
    let _ = short_t.join();
    let _ = endless_t.join();
    let _ = std::fs::remove_dir_all(&dir);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
