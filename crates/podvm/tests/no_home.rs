//! TODO/cli.md T-2251 (QA-B43-01): podvm as a uid with no entry in
//! `/etc/passwd` and no `HOME` (`docker run --user 4242` of an image with a
//! bare `/etc/passwd`). Before, each verb that asks for the store ended at
//! the guard page of the stack (exit 139, no line): the probe that chose a
//! store asked for the store copy of QEMU, which asked for the store again.
//!
//! One table: each shape of `HOME` (unset, empty, relative) for a verb that
//! needs the store gives one line that names the uid and 125; a verb that
//! needs no store (`system info` names the store "unavailable"), and each
//! verb with `PODVM_STORE`, works. The test runs
//! where it can take a uid with no entry: as root with `setpriv`.

use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// A uid that has no entry in `/etc/passwd` of this host, or `None`.
fn uid_without_entry() -> Option<u32> {
    let passwd = std::fs::read_to_string("/etc/passwd").ok()?;
    (4242..4342).find(|uid| {
        !passwd
            .lines()
            .any(|l| l.split(':').nth(2) == Some(&uid.to_string()))
    })
}

fn setpriv() -> Option<&'static str> {
    let root = Command::new("id").arg("-u").output().ok()?;
    if String::from_utf8_lossy(&root.stdout).trim() != "0" {
        return None;
    }
    ["/usr/bin/setpriv", "/bin/setpriv"]
        .into_iter()
        .find(|p| Path::new(p).exists())
}

/// A directory and a copy of podvm that each uid can use: the build tree
/// can be private.
fn shared_copy() -> (PathBuf, PathBuf) {
    let mut r = [0u8; 8];
    std::io::Read::read_exact(&mut std::fs::File::open("/dev/urandom").unwrap(), &mut r).unwrap();
    let tag: String = r.iter().map(|b| format!("{b:02x}")).collect();
    let d = std::env::temp_dir().join(format!("podvm-t2251-{tag}"));
    std::fs::create_dir_all(&d).unwrap();
    std::fs::set_permissions(&d, std::fs::Permissions::from_mode(0o777)).unwrap();
    let copy = d.join("podvm");
    std::fs::copy(env!("CARGO_BIN_EXE_podvm"), &copy).unwrap();
    std::fs::set_permissions(&copy, std::fs::Permissions::from_mode(0o755)).unwrap();
    (d, copy)
}

#[test]
fn a_uid_with_no_home_gets_one_line_and_125_never_a_crash() {
    let (Some(setpriv), Some(uid)) = (setpriv(), uid_without_entry()) else {
        eprintln!("SKIP: needs root, setpriv and a free uid");
        return;
    };
    let (d, podvm) = shared_copy();
    let store = d.join("store");
    // (the variables, the words of the command, the code; `true`: the line
    // of the missing home)
    type Row<'a> = (&'a [(&'a str, &'a str)], &'a [&'a str], i32, bool);
    let store_var = store.to_str().unwrap();
    let rows: [Row; 12] = [
        (&[], &["images"], 125, true),
        (&[("HOME", "")], &["images"], 125, true),
        (&[("HOME", "rel")], &["images"], 125, true),
        (&[], &["ps"], 125, true),
        (&[], &["system", "info"], 0, false),
        (&[], &["run", "--rm", "busybox", "true"], 125, true),
        (&[], &["version"], 0, false),
        (&[], &["--help"], 0, false),
        (&[], &["images", "--help"], 0, false),
        (&[("PODVM_STORE", store_var)], &["images"], 0, false),
        (
            &[("HOME", "rel"), ("PODVM_STORE", store_var)],
            &["ps"],
            0,
            false,
        ),
        (&[("XDG_DATA_HOME", store_var)], &["images"], 0, false),
    ];
    for (vars, words, code, line) in rows {
        let uid = uid.to_string();
        let out = Command::new(setpriv)
            .args(["--reuid", &uid, "--regid", &uid, "--clear-groups"])
            .args(["env", "-i", "PATH=/usr/bin:/bin"])
            .args(vars.iter().map(|(k, v)| format!("{k}={v}")))
            .arg(&podvm)
            .args(words)
            .current_dir(&d)
            .stdin(Stdio::null())
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        let case = format!("{vars:?} {words:?}: {:?}, stderr {err}", out.status);
        assert_eq!(out.status.code(), Some(code), "{case}");
        if line {
            let named: Vec<&str> = err.lines().filter(|l| l.contains("has no home")).collect();
            assert_eq!(named.len(), 1, "{case}");
            for words in [
                format!("uid {uid}"),
                "/etc/passwd".into(),
                "PODVM_STORE".into(),
            ] {
                assert!(named[0].contains(&words), "{case}");
            }
        }
    }
    let _ = std::fs::remove_dir_all(&d);
}
