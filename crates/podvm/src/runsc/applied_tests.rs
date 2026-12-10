use super::*;

fn limit(word: &str) -> Limit {
    podvm_enter::ulimit(word).unwrap()
}

/// `--ulimit` goes to `process.rlimits` over the default of 1024 files, and
/// the last one of a resource wins.
#[test]
fn the_rlimits_take_each_ulimit_and_the_last_of_a_resource() {
    let a = Applied::default();
    assert_eq!(
        a.rlimits(),
        vec![serde_json::json!({"type": "RLIMIT_NOFILE", "soft": 1024, "hard": 1024})]
    );
    let a = Applied {
        ulimits: vec![
            limit("nofile=10"),
            limit("nproc=5:7"),
            limit("nofile=20:30"),
        ],
        ..Applied::default()
    };
    let r = a.rlimits();
    assert_eq!(r.len(), 2);
    assert_eq!(
        r[0],
        serde_json::json!({"type": "RLIMIT_NOFILE", "soft": 20, "hard": 30})
    );
    assert_eq!(
        r[1],
        serde_json::json!({"type": "RLIMIT_NPROC", "soft": 5, "hard": 7})
    );
}

/// The text of `pod_rootfs::net` (PodUtils/podvm#815): the lines of a
/// regular image file stay, the name and each added host follow once, and
/// a name that is not one word writes nothing.
#[test]
fn the_hosts_file_keeps_the_image_lines_and_adds_the_name_and_the_entries() {
    let d = std::env::temp_dir().join(format!("podvm-t2318-{}", podvm_supervise::new_id()));
    std::fs::create_dir_all(d.join("etc")).unwrap();
    std::fs::write(d.join("etc/hosts"), "1.1.1.1\tx").unwrap();
    let added = vec!["db:10.0.0.2".to_string(), "six:::1".to_string()];
    write_tree(&d, Some("h1"), &added).unwrap();
    write_tree(&d, Some("h1"), &added).unwrap();
    assert_eq!(
        std::fs::read_to_string(d.join("etc/hosts")).unwrap(),
        "1.1.1.1\tx\n127.0.0.1\th1\n10.0.0.2\tdb\n::1\tsix\n"
    );
    let e = write_tree(&d, Some("two words"), &[]).unwrap_err();
    assert!(e.contains("one word"), "{e}");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_tree_gets_its_files_and_a_link_does_not_leave_it() {
    let d = std::env::temp_dir().join(format!("podvm-t2303-{}", podvm_supervise::new_id()));
    std::fs::create_dir_all(d.join("etc")).unwrap();
    let outside = d.join("outside");
    std::fs::write(&outside, "keep\n").unwrap();
    std::os::unix::fs::symlink(&outside, d.join("etc/hosts")).unwrap();
    write_tree(&d, Some("h2"), &["a:1.2.3.4".to_string()]).unwrap();
    assert_eq!(
        std::fs::read_to_string(d.join("etc/hostname")).unwrap(),
        "h2\n"
    );
    let hosts = std::fs::read_to_string(d.join("etc/hosts")).unwrap();
    assert!(
        hosts.contains("1.2.3.4\ta\n") && !hosts.contains("keep"),
        "{hosts}"
    );
    assert_eq!(std::fs::read_to_string(&outside).unwrap(), "keep\n");
    // No flag, no write; no etc, a refusal.
    let e = std::env::temp_dir().join(format!("podvm-t2303-{}", podvm_supervise::new_id()));
    std::fs::create_dir_all(&e).unwrap();
    assert!(write_tree(&e, None, &[]).is_ok());
    assert!(write_tree(&e, Some("x"), &[]).unwrap_err().contains("etc"));
    let _ = std::fs::remove_dir_all(&d);
    let _ = std::fs::remove_dir_all(&e);
}

#[test]
fn hostname_in_the_environment_yields_to_the_flag_e() {
    let mut env = vec!["A=1".to_string(), "HOSTNAME=old".to_string()];
    hostname_env(&mut env, "n", &[]);
    assert_eq!(env, vec!["A=1", "HOSTNAME=n"]);
    let mut env = vec!["HOSTNAME=mine".to_string()];
    hostname_env(&mut env, "n", &["HOSTNAME=mine".to_string()]);
    assert_eq!(env, vec!["HOSTNAME=mine"]);
}

/// One rule for each name that a tree can hold at `etc/hosts` and
/// `etc/hostname`: after `write_tree` the name is a regular file with the
/// new text, and no file outside the tree changed.
#[test]
fn write_tree_never_writes_through_a_name_of_the_tree() {
    use std::os::unix::fs::symlink;
    type Setup = fn(&Path, &Path);
    let cases: [(&str, Setup); 4] = [
        ("hosts link out", |t, o| {
            symlink(o, t.join("etc/hosts")).unwrap()
        }),
        ("hostname link out", |t, o| {
            symlink(o, t.join("etc/hostname")).unwrap()
        }),
        ("dangling link", |t, _| {
            symlink("/nonexistent/podvm-t2303", t.join("etc/hosts")).unwrap()
        }),
        ("regular files", |t, _| {
            std::fs::write(t.join("etc/hosts"), "9.9.9.9\tkept\n").unwrap()
        }),
    ];
    for (what, setup) in cases {
        let d = std::env::temp_dir().join(format!("podvm-t2303-{}", podvm_supervise::new_id()));
        std::fs::create_dir_all(d.join("tree/etc")).unwrap();
        let out = d.join("outside");
        std::fs::write(&out, "keep\n").unwrap();
        setup(&d.join("tree"), &out);
        write_tree(&d.join("tree"), Some("h3"), &["a:1.2.3.4".to_string()]).unwrap();
        for n in ["hosts", "hostname"] {
            let m = std::fs::symlink_metadata(d.join("tree/etc").join(n)).unwrap();
            assert!(m.is_file(), "{what}: {n}");
        }
        assert_eq!(std::fs::read_to_string(&out).unwrap(), "keep\n", "{what}");
        let h = std::fs::read_to_string(d.join("tree/etc/hosts")).unwrap();
        let named = h
            .lines()
            .any(|l| l.starts_with("127.0.0.1\t") && l.ends_with("\th3"));
        assert!(named && h.contains("1.2.3.4\ta\n"), "{what}: {h}");
        assert_eq!(h.contains("kept"), what == "regular files", "{what}");
        let _ = std::fs::remove_dir_all(&d);
    }
}
