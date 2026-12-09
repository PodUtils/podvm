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

#[test]
fn the_hosts_file_keeps_the_image_lines_and_adds_the_name_and_the_entries() {
    let added = vec!["db:10.0.0.2".to_string(), "six:::1".to_string()];
    assert_eq!(
        hosts_text(Some("1.1.1.1\tx"), Some("h1"), &added),
        "1.1.1.1\tx\n127.0.0.1\th1\n10.0.0.2\tdb\n::1\tsix\n"
    );
    assert!(hosts_text(Some(" \n"), None, &[]).starts_with("127.0.0.1\tlocalhost\n"));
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
