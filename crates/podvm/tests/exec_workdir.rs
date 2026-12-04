//! TODO/cli.md T-2100 (OR-B41-17): the refusal of a missing working
//! directory of `exec` does not say "docker creates it". docker's
//! `exec -w` to a missing directory fails too (runc exits 126); only `run`
//! makes the directory. podvm calls `check_workdir_as` with
//! `WorkdirMade::NotMade` for `exec` (podcrates `v0.87.0`, T-1427,
//! PodUtils/podvm#678).
//!
//! The image holds directories and a file only: the check refuses before a
//! program runs, so the test needs no binary in the image.

use std::path::Path;
use std::process::{Command, Output, Stdio};

fn image_tar() -> Vec<u8> {
    let mut b = tar::Builder::new(Vec::new());
    for dir in ["tmp", "etc", "data"] {
        let mut h = tar::Header::new_gnu();
        h.set_entry_type(tar::EntryType::Directory);
        h.set_mode(if dir == "tmp" { 0o1777 } else { 0o755 });
        h.set_size(0);
        h.set_cksum();
        b.append_data(&mut h, format!("{dir}/"), &[][..]).unwrap();
    }
    let mut h = tar::Header::new_gnu();
    h.set_size(3);
    h.set_mode(0o644);
    h.set_cksum();
    b.append_data(&mut h, "etc/file", &b"x\n"[..]).unwrap();
    b.into_inner().unwrap()
}

fn podvm(store: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_podvm"))
        // TODO/gate.md T-1859: no detached spare-tree fill writes into the
        // store after the test removed it.
        .env("PODVM_SPARE_TREE", "0")
        .env("PODVM_STORE", store)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

/// Eight bytes of the kernel's entropy: a name that is unique across PID
/// namespaces too (AGENTS.md 2b).
fn unique() -> String {
    let mut r = [0u8; 8];
    std::io::Read::read_exact(&mut std::fs::File::open("/dev/urandom").unwrap(), &mut r).unwrap();
    r.iter().map(|b| format!("{b:02x}")).collect()
}

/// One table of the working directories that `exec IMAGE` refuses: each
/// refusal exits non-zero, names the path and the image, and never says
/// that docker creates the directory.
#[test]
fn exec_refuses_a_missing_working_directory_with_no_docker_creates_clause() {
    let dir = std::env::temp_dir().join(format!("podvm-t2100-workdir-{}", unique()));
    std::fs::create_dir_all(&dir).unwrap();
    let tar = dir.join("img.tar");
    std::fs::write(&tar, image_tar()).unwrap();
    let store = dir.join("store");
    let i = podvm(&store, &["import", tar.to_str().unwrap(), "t2100wd:1"]);
    assert!(
        i.status.success(),
        "import: {}",
        String::from_utf8_lossy(&i.stderr)
    );
    // `exec IMAGE` re-enters the extracted root of the image.
    let x = podvm(&store, &["extract", "t2100wd:1"]);
    assert!(
        x.status.success(),
        "extract: {}",
        String::from_utf8_lossy(&x.stderr)
    );
    // (the working directory, the words of the refusal)
    let rows: [(&str, &str); 3] = [
        ("/nonexistent", "is not a directory in the image"),
        ("/data/none/deeper", "is not a directory in the image"),
        ("/etc/file", "is not a directory"),
    ];
    for (workdir, words) in rows {
        let o = podvm(&store, &["exec", "-w", workdir, "t2100wd:1", "pwd"]);
        let err = String::from_utf8_lossy(&o.stderr);
        assert!(!o.status.success(), "{workdir}: {err}");
        assert!(
            err.contains(workdir) && err.contains("t2100wd:1") && err.contains(words),
            "{workdir}: {words:?} in {err}"
        );
        assert!(!err.contains("docker creates it"), "{workdir}: {err}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
