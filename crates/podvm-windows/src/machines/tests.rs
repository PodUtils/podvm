use super::*;

/// The record round-trips through its JSON, also with quotes and a
/// backslash in a value.
#[test]
fn windows_lifecycle_record_round_trips() {
    let r = Record {
        name: "dos1".into(),
        id: new_id("dos1"),
        image: "windows:dos".into(),
        base: "/s/windows/freedos-base.img".into(),
        flavor: "dos".into(),
        created: 1_794_700_000,
        lifetime: DEFAULT_LIFETIME_SECS,
        memory_mib: 512,
        cpus: 2,
        keeper_pid: 41,
        keeper_start: 900,
        emulator_pid: 42,
        emulator_start: 901,
        ended: "stopped by \"podvm stop\" C:\\".into(),
        forwards: "tcp:127.0.0.1:33890:3389".into(),
        command: "sh -c echo \"hi\"".into(),
        net: "none".into(),
        volumes: "9p,ro\t/h\t/g\ncopy\t/a b\t/c".into(),
        grade: "hardware_vm".into(),
    };
    assert_eq!(Record::from_json(&r.to_json()), Some(r));
    assert_eq!(Record::from_json("{\"name\":\"../x\"}"), None);
}

/// TODO/machine.md T-2042: one lookup of a machine: by its name, else
/// by its whole id or a unique prefix of 12 hex digits or more; a
/// shorter, ambiguous or unknown one finds none.
#[test]
fn a_machine_is_found_by_its_name_or_its_id() {
    let root = std::env::temp_dir().join(format!("podvm-find-{}", &new_id("t")[..16]));
    let id_a = format!("abcdef012345{}", "0".repeat(52));
    let id_b = format!("abcdef012399{}", "1".repeat(52));
    for (name, id) in [("ma", id_a.as_str()), ("mb", id_b.as_str()), ("old", "")] {
        std::fs::create_dir_all(dir_in(&root, name)).unwrap();
        let r = Record {
            name: name.into(),
            id: id.into(),
            ..Default::default()
        };
        write(&root, &r).unwrap();
    }
    let cases: [(&str, Option<&str>); 8] = [
        ("ma", Some("ma")),
        ("old", Some("old")),
        (id_a.as_str(), Some("ma")),
        ("abcdef012345", Some("ma")),
        ("abcdef012399", Some("mb")),
        ("abcdef01234", None),
        ("ffffffffffff", None),
        ("nosuch", None),
    ];
    for (want, got) in cases {
        assert_eq!(
            find_in(&root, want).map(|r| r.name),
            got.map(String::from),
            "{want}"
        );
    }
    assert_eq!(find_in(&root, "old").unwrap().id_or_name(), "old");
    assert_eq!(new_id("x").len(), 64);
    assert_ne!(new_id("x"), new_id("x"));
    let _ = std::fs::remove_dir_all(&root);
}

/// Field 22 is read after the last `)`, so a name with spaces and
/// parentheses does not move it.
#[test]
fn windows_lifecycle_start_time_is_field_22() {
    let stat =
        "4242 (qemu (x) y) S 1 4242 4242 0 -1 4194560 100 0 0 0 5 6 0 0 20 0 3 0 777123 1000 50";
    assert_eq!(parse_start(stat), Some(777_123));
    assert_eq!(parse_start("garbage"), None);
    assert_eq!(parse_state(stat), Some('S'));
    assert_eq!(parse_state("9 (z) Z 1 9"), Some('Z'));
    let me = std::process::id();
    let start = start_of(me).expect("the test process has a stat");
    assert!(alive(me, start));
    assert!(
        !alive(me, start + 1),
        "a pid with another start time is another process"
    );
    assert!(!alive(0, start));
}

/// The rule of a name, and the status of a machine whose emulator is
/// gone.
#[test]
fn windows_lifecycle_names_and_status() {
    for ok in ["dos1", "a", "win-11.test_2"] {
        assert!(valid_name(ok), "{ok}");
    }
    // TODO/enter.md T-2113: a comma or a control character never makes a
    // name, so no name adds an option to a line of the emulator.
    for bad in [
        "",
        "-a",
        "../x",
        "a/b",
        "a b",
        &"x".repeat(65),
        "a,id=evil",
        ",id=evil",
        "a\nb",
        "a\u{7}",
        "a\tb",
    ] {
        assert!(!valid_name(bad), "{bad}");
    }
    let mut r = Record {
        name: "gone".into(),
        emulator_pid: u32::MAX - 1,
        emulator_start: 5,
        ..Default::default()
    };
    assert_eq!(r.status(), "Exited (the emulator is gone)");
    r.ended = "lifetime of 60 s".into();
    assert_eq!(r.status(), "Exited (lifetime of 60 s)");
}

/// The socket of a machine fits the limit of a socket path for each
/// valid name, and two stores give two sockets.
#[test]
fn windows_lifecycle_socket_is_short() {
    let long =
        Path::new("/home/a-very-long-user-name/and/a/deep/store/path/of/podvm/windows/machines");
    let name = "x".repeat(64);
    let s = socket(long, &name);
    assert!(
        s.as_os_str().len() < 108 || std::env::var_os("XDG_RUNTIME_DIR").is_some(),
        "{}",
        s.display()
    );
    assert_ne!(socket(long, "a"), socket(Path::new("/other"), "a"));
}

/// The list reads each record under the root and skips a directory with
/// none.
#[test]
fn windows_lifecycle_list_reads_each_record() {
    let root = std::env::temp_dir().join(format!("podvm-machines-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    for n in ["b", "a"] {
        std::fs::create_dir_all(dir_in(&root, n)).unwrap();
        write(
            &root,
            &Record {
                name: n.into(),
                ..Default::default()
            },
        )
        .unwrap();
    }
    std::fs::create_dir_all(root.join("empty")).unwrap();
    let names: Vec<String> = list(&root).into_iter().map(|r| r.name).collect();
    assert_eq!(names, ["a", "b"]);
    let _ = std::fs::remove_dir_all(&root);
}

/// Each runtime path fits `sun_path`, also with a deep directory or a long
/// name, and two names or two roots give two paths.
#[test]
fn a_runtime_path_fits_a_socket_for_each_directory_and_name() {
    let deep = format!("/var/tmp/{}", "d".repeat(60));
    let deeper = format!("/{}", "x".repeat(120));
    let long = "n".repeat(64);
    for dir in ["/run/user/1000", "/tmp", deep.as_str(), deeper.as_str()] {
        for name in ["b", long.as_str()] {
            for ext in ["qmp", "link", "linkport"] {
                let p = runtime_path_in(Path::new(dir), Path::new("/r"), name, ext);
                assert!(p.as_os_str().len() <= SOCKET_PATH_MAX, "{p:?}");
                assert!(p.to_string_lossy().ends_with(ext), "{p:?}");
                let other = runtime_path_in(Path::new(dir), Path::new("/r"), "other", ext);
                assert_ne!(p, other);
                let root2 = runtime_path_in(Path::new(dir), Path::new("/s"), name, ext);
                assert_ne!(p, root2);
            }
        }
    }
    // A short path keeps the name, so a person can read it.
    let p = runtime_path_in(Path::new("/tmp"), Path::new("/r"), "b", "qmp");
    assert!(p.to_string_lossy().contains("-b.qmp"), "{p:?}");
}
