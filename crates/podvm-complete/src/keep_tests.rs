//! The `/etc/hosts` of a run across the completion of an `exec`
//! (TODO/cli.md T-2079, OR-B39-15; TODO/deps.md T-2128).

use super::*;

/// TODO/cli.md T-2079 (OR-B39-15), T-2128: a completion with
/// `keep_hosts` leaves a regular `/etc/hosts` as the payload left it,
/// and writes each other kind; one table of the files that the
/// completion finds.
#[test]
fn a_kept_hosts_file_survives_the_completion() {
    // (the file before, the file after, whether the completion keeps it)
    let rows: [(Option<&str>, &str, bool); 3] = [
        (
            Some("127.0.0.1 localhost\n10.0.0.9 edited\n"),
            "10.0.0.9 edited",
            true,
        ),
        (Some(""), "", true),
        // No file: the completion writes it, and there is nothing to keep.
        (None, "localhost", false),
    ];
    let base = std::env::temp_dir().join(format!("podvm-t2128-keep-{}", std::process::id()));
    let opts = Options {
        keep_hosts: true,
        ..Options::default()
    };
    for (n, (before, want, kept)) in rows.iter().enumerate() {
        let d = base.join(n.to_string());
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("etc")).unwrap();
        if let Some(b) = before {
            std::fs::write(d.join("etc/hosts"), b).unwrap();
        }
        let r = complete(d.to_str().unwrap(), &opts).unwrap();
        let row = r.fixups.iter().find(|f| f.id == "hosts").unwrap();
        assert!(!row.degraded, "{row:?}");
        assert_eq!(
            row.action == Action::Unchanged,
            *kept,
            "{before:?}: {row:?}"
        );
        let got = std::fs::read_to_string(d.join("etc/hosts")).unwrap();
        assert!(got.contains(want), "{before:?}: {got:?}");
        if *kept {
            assert_eq!(&got, before.as_ref().unwrap());
        }
    }
    // A link is not a file to keep: the completion replaces the link
    // and never follows it.
    let d = base.join("link");
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("etc")).unwrap();
    std::os::unix::fs::symlink("/etc/passwd", d.join("etc/hosts")).unwrap();
    complete(d.to_str().unwrap(), &opts).unwrap();
    let meta = std::fs::symlink_metadata(d.join("etc/hosts")).unwrap();
    assert!(meta.file_type().is_file(), "{meta:?}");
    let _ = std::fs::remove_dir_all(&base);
}
