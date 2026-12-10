//! TODO/cli.md T-2316: one rule for each row. A payload that loads no
//! interposer under `-u` runs only where pod-enter changes it to the ids
//! (the namespace rung of pod-enter with a range that holds them); each
//! other row keeps the refusal of TODO/cli.md T-1757, word for word. The
//! image's `USER` sets no identity, so it never refuses here. A dynamic
//! payload loads the interposer, which acts on `-u` itself (T-0711).

use crate::interpose::{apply, UserDrop};
use podvm_supervise::launcher::USER_RANGE_VAR;

#[derive(Clone, Copy, Debug)]
enum Rung {
    Namespace,
    Chroot,
    Userland,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Payload {
    Static,
    Dynamic,
}

#[derive(Clone, Copy, Debug)]
enum Source {
    Flag,
    ImageUser,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Want {
    /// The line of T-1757.
    Refused,
    /// The tier is declined; the step that changes to the ids, if any.
    Declined(UserDrop),
    /// The interposer loads.
    Interposer,
}

/// A directory of its own: the pid and the time, as a pid is not unique
/// across PID namespaces.
fn scratch(tag: &str) -> std::path::PathBuf {
    let t = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    let d = std::env::temp_dir().join(format!("podvm-t2316-{tag}-{}-{t}", std::process::id()));
    std::fs::create_dir_all(d.join("bin")).unwrap();
    d
}

/// A tree with a static program at `/bin/probe` (this test binary, static
/// musl).
fn static_tree() -> std::path::PathBuf {
    let d = scratch("static");
    std::fs::copy(std::env::current_exe().unwrap(), d.join("bin/probe")).unwrap();
    d
}

/// A Debian-shaped tree with the dynamic `/bin/true` of the host and its
/// glibc, or `None` where the host or this binary lacks one.
fn dynamic_tree() -> Option<std::path::PathBuf> {
    let lib = "/lib/x86_64-linux-gnu";
    let names = ["libc.so.6", "ld-linux-x86-64.so.2"];
    let have = crate::interpose::object(crate::interpose::Libc::Gnu).is_some()
        && names
            .iter()
            .all(|n| std::path::Path::new(&format!("{lib}/{n}")).exists())
        && std::path::Path::new("/bin/true").exists();
    if !have {
        return None;
    }
    let d = scratch("dynamic");
    std::fs::create_dir_all(d.join("lib/x86_64-linux-gnu")).unwrap();
    std::fs::create_dir_all(d.join("lib64")).unwrap();
    for n in names {
        std::fs::copy(format!("{lib}/{n}"), d.join("lib/x86_64-linux-gnu").join(n)).unwrap();
    }
    std::os::unix::fs::symlink(
        "/lib/x86_64-linux-gnu/ld-linux-x86-64.so.2",
        d.join("lib64/ld-linux-x86-64.so.2"),
    )
    .unwrap();
    std::fs::copy("/bin/true", d.join("bin/probe")).unwrap();
    Some(d)
}

#[test]
fn a_user_without_an_interposer_runs_only_where_pod_enter_drops() {
    use Payload::{Dynamic, Static};
    use Rung::{Chroot, Namespace, Userland};
    use Source::{Flag, ImageUser};
    use Want::{Declined, Interposer, Refused};
    let range = Some(65536);
    // (rung, the highest id of the range, payload, source, detached, want)
    let rows = [
        (
            Namespace,
            range,
            Static,
            Flag,
            false,
            Declined(UserDrop::Range),
        ),
        (
            Namespace,
            range,
            Static,
            Flag,
            true,
            Declined(UserDrop::AtStart),
        ),
        (Namespace, None, Static, Flag, false, Refused),
        (Namespace, None, Static, Flag, true, Refused),
        (Namespace, Some(0), Static, Flag, false, Refused),
        (Namespace, Some(1000), Static, Flag, false, Refused),
        (Namespace, Some(1000), Static, Flag, true, Refused),
        (Chroot, range, Static, Flag, false, Refused),
        (Chroot, range, Static, Flag, true, Refused),
        (Userland, range, Static, Flag, false, Refused),
        (
            Namespace,
            None,
            Static,
            ImageUser,
            false,
            Declined(UserDrop::None),
        ),
        (
            Chroot,
            None,
            Static,
            ImageUser,
            true,
            Declined(UserDrop::None),
        ),
        (Namespace, range, Dynamic, Flag, false, Interposer),
        (Namespace, None, Dynamic, Flag, true, Interposer),
        (Chroot, None, Dynamic, Flag, false, Interposer),
    ];
    let stat = static_tree();
    let dynamic = dynamic_tree();
    if dynamic.is_none() {
        eprintln!("SKIP the dynamic rows: no embedded glibc object, or no glibc or /bin/true here");
    }
    for (rung, top, payload, source, detached, want) in rows {
        let row = format!("{rung:?} {top:?} {payload:?} {source:?} detached={detached}");
        let root = match payload {
            Static => stat.clone(),
            Dynamic => match &dynamic {
                Some(d) => d.clone(),
                None => continue,
            },
        };
        let verb = if detached { "create" } else { "run" };
        let mut env = vec![
            "PATH=/bin".to_string(),
            podvm_supervise::table::memo_fd_env(),
        ];
        let ids = match source {
            Source::Flag => {
                env.push(format!("{}=1234:1234", crate::interpose::IDENTITY_VAR));
                Some((1234, 1234))
            }
            Source::ImageUser => None,
        };
        let namespace = matches!(rung, Rung::Namespace);
        let drop = super::drop_of(namespace, detached, top, ids);
        let mut note = String::new();
        let root_s = root.to_string_lossy().to_string();
        let got = apply(verb, &root_s, "/bin/probe", &mut env, &mut note, drop);
        let mark = podvm_enter::envvar::last(&env, USER_RANGE_VAR);
        match want {
            Refused => {
                let e = got.expect_err(&row);
                assert!(
                    e.starts_with(&format!("podvm {verb}: --user 1234:1234 cannot reach /bin/probe: "))
                        && e.contains("statically linked (no PT_INTERP)")
                        && e.ends_with(
                            ". podvm refuses rather than run it as another user (TODO/cli.md T-1757)"
                        )
                        && e.lines().count() == 1,
                    "{row}: {e}"
                );
            }
            Declined(d) => {
                assert!(got.is_ok(), "{row}: {got:?}");
                assert_eq!(drop, d, "{row}");
                assert!(note.contains("interpose: declined for"), "{row}: {note}");
                let said = note.contains("pod-enter changes the payload to the ids");
                assert_eq!(said, d != UserDrop::None, "{row}: {note}");
                let marked = d == UserDrop::AtStart;
                assert_eq!(mark, marked.then_some("/bin/probe"), "{row}");
            }
            Interposer => {
                assert!(got.is_ok(), "{row}: {got:?}");
                assert!(
                    note.contains("identity faked to 1234:1234"),
                    "{row}: {note}"
                );
                assert_eq!(mark, None, "{row}");
            }
        }
    }
    let _ = std::fs::remove_dir_all(&stat);
    if let Some(d) = dynamic {
        let _ = std::fs::remove_dir_all(d);
    }
}
