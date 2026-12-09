//! TODO/cli.md T-2305 (PodUtils/podvm#783): `podvm box`.
//!
//! 1. The zero-mutation rule of the issue: the help and each refusal of
//!    the parse make no file in a clean `HOME` with no `PODVM_STORE`.
//! 2. The kept box: `podvm box -- sh -c 'exit 7'` exits 7, a second
//!    `podvm box` takes the same box (one container, the name from the
//!    directory), and the box sees the directory at the same path.

mod host_image;
use host_image::text;
use std::path::Path;
use std::process::{Command, Output, Stdio};

/// podvm `args` in `cwd`, with `HOME` at `home` and the store from `store`
/// (`None`: no `PODVM_STORE`, so the store is under `HOME`).
fn podvm(cwd: &Path, home: &Path, store: Option<&Path>, args: &[&str]) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_podvm"));
    c.args(args)
        .current_dir(cwd)
        .env("HOME", home)
        .env("PODVM_SPARE_TREE", "0")
        .env_remove("PODVM_STORE")
        .env_remove("XDG_DATA_HOME")
        .env_remove("XDG_STATE_HOME")
        .env_remove("XDG_CACHE_HOME")
        .env_remove("XDG_CONFIG_HOME")
        .stdin(Stdio::null());
    if let Some(s) = store {
        c.env("PODVM_STORE", s);
    }
    c.output().unwrap()
}

/// Each path under `dir`, sorted.
fn tree(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            out.push(e.path().display().to_string());
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                todo.push(e.path());
            }
        }
    }
    out.sort();
    out
}

#[test]
fn the_help_and_a_refusal_of_box_make_no_file() {
    let home = std::env::temp_dir().join(format!("podvm-t2305-home-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let work = home.join("work");
    std::fs::create_dir_all(&work).unwrap();
    // (the arguments, the exit code, the word of stderr)
    let cases: &[(&[&str], i32, &str)] = &[
        (&["box", "--help"], 0, ""),
        (&["box", "-h"], 0, ""),
        (&["help", "box"], 0, ""),
        (&["box", "--name", "b1", "--help"], 0, ""),
        (&["box", "--bogus"], 125, "--bogus"),
        (&["box", "--name"], 125, "needs a value"),
        (&["box", "--name", "bad/name"], 125, "--name takes"),
        (&["box", "--image="], 125, "--image"),
        (&["box", "up"], 1, "no verb of box"),
    ];
    for (args, code, word) in cases {
        let o = podvm(&work, &home, None, args);
        assert_eq!(
            o.status.code(),
            Some(*code),
            "{args:?}: {}",
            text(&o.stderr)
        );
        assert!(
            text(&o.stderr).contains(word),
            "{args:?}: {}",
            text(&o.stderr)
        );
        if *code == 0 {
            assert!(text(&o.stdout).starts_with("usage: podvm box"), "{args:?}");
        }
        assert_eq!(tree(&home), vec![work.display().to_string()], "{args:?}");
    }
    let _ = std::fs::remove_dir_all(&home);
}

const IMAGE: &str = "localhost/t2305:1";

#[test]
fn a_second_box_in_one_directory_takes_the_same_box() {
    let Some(tar) = host_image::layout(IMAGE, &["sleep", "pwd", "cat"]) else {
        eprintln!("T-2305: this host has no glibc or dash at the x86_64 paths; skipped");
        return;
    };
    let (dir, store) = host_image::store_with("t2305", tar);
    let work = dir.join("My Project");
    std::fs::create_dir_all(&work).unwrap();
    let work = std::fs::canonicalize(&work).unwrap();
    std::fs::write(work.join("marker"), "seen\n").unwrap();
    let image = ["box", "--image", IMAGE, "--"];
    let run = |cmd: &[&str]| {
        let args: Vec<&str> = image.iter().chain(cmd).copied().collect();
        podvm(&work, &dir, Some(&store), &args)
    };
    let first = run(&["sh", "-c", "exit 7"]);
    let err = text(&first.stderr);
    if first.status.code() == Some(125) && err.contains("podvm run -d of the box") {
        eprintln!("T-2305: run -d does not hold on this host; skipped: {err}");
        return;
    }
    assert_eq!(first.status.code(), Some(7), "{err}");
    let line = err
        .lines()
        .find(|l| l.starts_with("podvm box: box-my-project-"))
        .unwrap_or_else(|| panic!("no line of the box: {err}"));
    assert!(line.contains(": new box on the rung "), "{line}");
    let name = line["podvm box: ".len()..]
        .split(':')
        .next()
        .unwrap()
        .to_string();
    // The second box: the same name, a kept box, the directory at its path.
    let second = run(&["sh", "-c", "pwd; cat marker"]);
    let err2 = text(&second.stderr);
    assert_eq!(second.status.code(), Some(0), "{err2}");
    assert!(
        err2.contains(&format!("podvm box: {name}: kept box")),
        "{err2}"
    );
    assert_eq!(text(&second.stdout), format!("{}\nseen\n", work.display()));
    let ps = host_image::podvm(&store, &["ps", "-a", "--format", "{{.Names}}"]);
    let names: Vec<String> = text(&ps.stdout).lines().map(str::to_string).collect();
    assert_eq!(names, vec![name.clone()], "{}", text(&ps.stderr));
    let rm = host_image::podvm(&store, &["rm", "-f", &name]);
    assert!(rm.status.success(), "{}", text(&rm.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}
