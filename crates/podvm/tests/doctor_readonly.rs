//! TODO/cli.md T-2273: `podvm doctor` has no side effect on the store.
//!
//! One table, driven through the built binary: each default form of the
//! doctor runs against a store root that does not exist and against an
//! empty one, and the tree of the root is the same after. The private
//! `TMPDIR` of the run holds nothing after it either (the probe of the
//! native-static rung puts a scratch directory there and removes it).
//! `--fetch` is the one form that writes: it creates the store, and a dead
//! proxy makes its network step fail at once, with no download.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Each path under `dir`, sorted, with its kind.
fn tree(dir: &Path) -> Vec<String> {
    fn walk(d: &Path, out: &mut Vec<String>) {
        let Ok(rd) = std::fs::read_dir(d) else { return };
        for e in rd.flatten() {
            let kind = e.file_type().map(|t| if t.is_dir() { "d" } else { "f" });
            out.push(format!("{} {}", kind.unwrap_or("?"), e.path().display()));
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                walk(&e.path(), out);
            }
        }
    }
    let mut out = Vec::new();
    walk(dir, &mut out);
    out.sort();
    out
}

fn run(args: &[&str], base: &Path, store: &Path) -> std::process::Output {
    let tmp = base.join("tmp");
    std::fs::create_dir_all(&tmp).unwrap();
    Command::new(env!("CARGO_BIN_EXE_podvm"))
        .args(args)
        .env("PODVM_STORE", store)
        .env("HOME", base.join("home"))
        .env("TMPDIR", &tmp)
        .env_remove("XDG_DATA_HOME")
        .env_remove("PODVM_TOOLS_DIR")
        .env("HTTPS_PROXY", "http://127.0.0.1:1")
        .env("HTTP_PROXY", "http://127.0.0.1:1")
        .stdin(Stdio::null())
        .output()
        .expect("run podvm")
}

fn base(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("podvm-t2273-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn a_default_doctor_writes_nothing_and_fetch_is_the_only_writer() {
    // (form, writes into the store)
    let table: &[(&[&str], bool)] = &[
        (&["doctor"], false),
        (&["doctor", "--json"], false),
        (&["doctor", "--strict", "--json"], false),
        (&["doctor", "--fetch"], true),
    ];
    for (args, writes) in table {
        for exists in [false, true] {
            let tag = format!("{}{exists}", args.join(""));
            let b = base(&tag.replace('-', ""));
            let store = b.join("store");
            if exists {
                std::fs::create_dir_all(&store).unwrap();
            }
            let before = tree(&b);
            let out = run(args, &b, &store);
            let text = String::from_utf8_lossy(&out.stdout).into_owned();
            assert!(
                text.contains("machine profile:") || text.contains("\"schema\""),
                "{args:?}: no report: {text} {}",
                String::from_utf8_lossy(&out.stderr)
            );
            let after = tree(&b);
            if *writes {
                assert!(
                    after.iter().any(|l| l.contains("/store/")),
                    "{args:?} exists={exists}: --fetch wrote nothing into the store: {after:?}"
                );
            } else {
                // The tree of the run, the private TMPDIR and HOME included.
                let mut want = before.clone();
                want.push(format!("d {}", b.join("tmp").display()));
                want.sort();
                want.dedup();
                let mut got = after.clone();
                got.sort();
                got.dedup();
                assert_eq!(got, want, "{args:?} exists={exists}: the tree changed");
            }
            let _ = std::fs::remove_dir_all(&b);
        }
    }
}
