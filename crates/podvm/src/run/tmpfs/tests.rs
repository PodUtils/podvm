use super::*;

/// (flags, the mounts of the namespace rung, the directories that stay)
type Held<'a> = (&'a [&'a str], &'a [(&'a str, u64)], &'a [&'a str]);
/// (rung, userland, forced, init_image, the words of the refusal)
type Entry<'a> = (&'a str, bool, Option<&'a str>, bool, Option<&'a str>);

fn parsed(args: &[&str]) -> Result<Opts, i32> {
    let mut a: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    a.extend(["alpine".to_string(), "true".to_string()]);
    super::super::parse("run", &a)
}

/// TODO/machine.md T-1968: one rule for each spelling of `--tmpfs`: a
/// `size=` over 0 is a tmpfs with that limit, which leaves the directories
/// of T-1655; `size=0` and no `size=` stay a directory; a bad size, a
/// comma, `ro` and a volume at, under or over the path refuse by name.
#[test]
fn each_tmpfs_with_a_size_is_a_mount_with_its_limit() {
    let held: &[Held] = &[
        (&["--tmpfs", "/w:size=64m"], &[("/w", 64 << 20)], &[]),
        (&["--tmpfs=/w/:size=4096,mode=1777"], &[("/w", 4096)], &[]),
        (&["--tmpfs", "/tmp:size=1g"], &[("/tmp", 1 << 30)], &[]),
        (&["--tmpfs", "/w:size=0"], &[], &["/w"]),
        (&["--tmpfs", "/w"], &[], &["/w"]),
        (
            &["--tmpfs", "/w:size=2m", "--tmpfs", "/x"],
            &[("/w", 2 << 20)],
            &["/x"],
        ),
        (
            &["--tmpfs", "/w:size=2m", "-v", "/tmp:/data"],
            &[("/w", 2 << 20)],
            &[],
        ),
    ];
    for (flags, mounts, dirs) in held {
        let mut o = parsed(flags).unwrap_or_else(|c| panic!("{flags:?}: {c}"));
        let got = take("run", false, None, &mut o).unwrap_or_else(|c| panic!("{flags:?}: {c}"));
        let got: Vec<(&str, u64)> = got
            .iter()
            .map(|m| (m.guest.as_str(), m.bytes.get()))
            .collect();
        assert_eq!(&got, mounts, "{flags:?}");
        assert_eq!(&o.tmpfs, dirs, "{flags:?}");
    }
    let refused: &[&[&str]] = &[
        &["--tmpfs", "/w:size=lots"],
        &["--tmpfs", "/w:size=64m,ro"],
        &["--tmpfs", "/w:size=64m", "-v", "/tmp:/w"],
        &["--tmpfs", "/w:size=64m", "-v", "/tmp:/w/sub"],
        &["--tmpfs", "/w/sub:size=64m", "-v", "/tmp:/w"],
    ];
    for flags in refused {
        let code = parsed(flags).and_then(|mut o| take("run", false, None, &mut o).map(|_| 0));
        assert_eq!(code, Err(125), "{flags:?}");
    }
    // The syscall tier: /tmp stays the cap of its handler; each other path
    // has no mount namespace there.
    let mut o = parsed(&["--tmpfs", "/tmp:size=8m"]).unwrap();
    assert!(take("run", true, None, &mut o).unwrap().is_empty());
    assert_eq!(
        (o.tmp_size, o.tmpfs.clone()),
        (Some(8 << 20), vec!["/tmp".to_string()])
    );
    let mut o = parsed(&["--tmpfs", "/w:size=8m"]).unwrap();
    assert_eq!(take("run", true, None, &mut o), Err(125));
}

/// TODO/machine.md T-1968: only the namespace rung of pod-enter holds a
/// tmpfs with a limit; each other entry gives one line that names the
/// mount and the cause, and never a directory with no limit.
#[test]
fn each_entry_but_the_namespace_rung_refuses_a_tmpfs_by_name() {
    let m = vec![TmpfsMount {
        guest: "/w".into(),
        bytes: NonZeroU64::new(64 << 20).unwrap(),
        mode: None,
    }];
    let rows: &[Entry] = &[
        ("namespace", false, None, false, None),
        (
            "chroot",
            false,
            None,
            false,
            Some("this host gives the chroot rung"),
        ),
        (
            "userland",
            true,
            None,
            false,
            Some("this host gives the userland rung"),
        ),
        ("namespace", true, None, false, Some("no mount namespace")),
        (
            "namespace",
            false,
            Some("tmpfs"),
            false,
            Some("PODVM_MODE forces the tmpfs rung"),
        ),
        ("namespace", false, None, true, Some("--podvm-init=image")),
    ];
    for (rung, userland, forced, init, want) in rows {
        let got = wrong_entry(
            (&m, &[("/w".into(), 64 << 20)]),
            rung,
            *userland,
            *forced,
            *init,
        );
        match want {
            None => assert_eq!(got, None, "{rung}"),
            Some(w) => {
                let line = got.unwrap_or_else(|| panic!("{rung}: no refusal"));
                assert!(
                    line.contains(w) && line.contains("/w:size=67108864"),
                    "{line}"
                );
                assert!(
                    line.contains("no limit in its place") && !line.contains('\n'),
                    "{line}"
                );
            }
        }
    }
    assert_eq!(
        wrong_entry((&[], &[]), "chroot", true, Some("x"), true),
        None
    );
    // The record and the words of `inspect` and `--report`.
    let (mut env, mut banner) = (vec!["A=1".to_string()], String::new());
    push(&mut env, (&m, &[("/w".into(), 64 << 20)]), &mut banner);
    assert_eq!(words(&env), vec!["/w:size=67108864 (memory)".to_string()]);
    assert!(
        banner.contains("in memory") && banner.contains("ENOSPC"),
        "{banner}"
    );
}

/// TODO/cli.md T-2070 (OR-B38-16): `--tmpfs P:mode=M` is not dropped. One
/// table: a mode that does not parse is refused by name; the directory form
/// gives M to the directory; the mount with a limit gives M to pod-enter
/// (`TmpfsMount::mode`, PodUtils/podvm#692 ask 2) and the record keeps it;
/// the cap of `/tmp` on the syscall tier refuses each mode but 1777.
#[test]
fn a_tmpfs_mode_is_given_or_refused_never_dropped() {
    // The spellings that are not an octal mode up to 7777.
    for bad in ["", "8", "17777", "rwx", "-1", "1777x", "0x1f"] {
        let spec = format!("/w:mode={bad}");
        assert_eq!(parsed(&["--tmpfs", &spec]).err(), Some(125), "{spec}");
    }
    // The directory form: the mode is kept for the directory, the last wins.
    for (flags, want) in [
        (&["--tmpfs", "/w:mode=1777"][..], Some(0o1777)),
        (&["--tmpfs", "/w:rw,mode=0700,nosuid"], Some(0o700)),
        (
            &["--tmpfs", "/w:mode=755", "--tmpfs", "/w:mode=0750"],
            Some(0o750),
        ),
        (&["--tmpfs", "/w:mode=0"], Some(0)),
        (&["--tmpfs", "/w"], None),
    ] {
        let o = parsed(flags).unwrap();
        let got = o.tmpfs_modes.iter().find(|(p, _)| p == "/w").map(|x| x.1);
        assert_eq!(got, want, "{flags:?}");
    }
    // A directory of the run gets the mode.
    let root = std::env::temp_dir().join(format!("podvm-tmpfs-mode-{}", std::process::id()));
    let store = podvm_image::Store::open(&root).unwrap();
    let mut o = parsed(&["--tmpfs", "/w:mode=0750"]).unwrap();
    super::super::add_tmpfs("run", &store, &mut o).unwrap();
    let host = std::path::PathBuf::from(&o.volumes.last().unwrap().host);
    {
        use std::os::unix::fs::PermissionsExt;
        let m = std::fs::metadata(&host).unwrap().permissions().mode();
        assert_eq!(m & 0o7777, 0o750);
    }
    let _ = std::fs::remove_dir_all(&root);
    // The mount with a limit: the mode goes to pod-enter and to the record.
    for (spec, want) in [
        ("/w:size=1m", None),
        ("/w:size=1m,mode=1777", Some(0o1777)),
        ("/w:size=1m,mode=0755", Some(0o755)),
        ("/w:mode=700,size=1m", Some(0o700)),
        ("/w:size=1m,mode=0", Some(0)),
        ("/w:size=1m,mode=7777", Some(0o7777)),
    ] {
        let mut o = parsed(&["--tmpfs", spec]).unwrap();
        let got = take("run", false, None, &mut o).unwrap();
        assert_eq!(got.len(), 1, "{spec}");
        assert_eq!(got[0].mode, want, "{spec}");
        let (mut env, mut banner) = (Vec::new(), String::new());
        push(&mut env, (&got, &o.tmpfs_sizes), &mut banner);
        assert_eq!(
            podvm_supervise::launcher::tmpfs::of(&env).unwrap(),
            got,
            "{spec}: {env:?}"
        );
    }
    // The syscall tier: the cap of /tmp has the mode 1777 alone.
    let mut o = parsed(&["--tmpfs", "/tmp:size=1m,mode=1777"]).unwrap();
    assert_eq!(take("run", true, None, &mut o).unwrap().len(), 0);
    for spec in ["/tmp:size=1m,mode=0755", "/tmp:mode=700,size=1m"] {
        let mut o = parsed(&["--tmpfs", spec]).unwrap();
        assert_eq!(take("run", true, None, &mut o).err(), Some(125), "{spec}");
    }
}

/// TODO/image.md T-1952 (PodUtils/podvm#551): one rule for a `--tmpfs`
/// with no limit where the run enters the namespace rung: it is a mount of
/// the kernel's default size, unless `ro` marks it, its path holds a comma,
/// or a volume is under or over it (then it stays a directory). A later
/// `--tmpfs` of a path takes the place of an earlier one. The syscall tier
/// and a run with no `whole` keep each directory.
#[test]
fn a_tmpfs_with_no_limit_is_a_mount_of_the_namespace_rung() {
    let w = NonZeroU64::new(8 << 30).unwrap();
    let held: &[Held] = &[
        (&["--tmpfs", "/w"], &[("/w", 8 << 30)], &[]),
        (&["--tmpfs", "/w:size=0"], &[("/w", 8 << 30)], &[]),
        (&["--tmpfs", "/w:mode=700"], &[("/w", 8 << 30)], &[]),
        (&["--tmpfs", "/w", "--tmpfs", "/w"], &[("/w", 8 << 30)], &[]),
        (
            &["--tmpfs", "/w:size=1m", "--tmpfs", "/x"],
            &[("/w", 1 << 20), ("/x", 8 << 30)],
            &[],
        ),
        (&["--tmpfs", "/w:ro"], &[], &["/w"]),
        (&["--tmpfs", "/w,x"], &[], &["/w,x"]),
        (&["--tmpfs", "/w", "-v", "/tmp:/w/sub"], &[], &["/w"]),
        (&["--tmpfs", "/w/sub", "-v", "/tmp:/w"], &[], &["/w/sub"]),
        (&["--tmpfs", "/w", "-v", "/tmp:/x"], &[("/w", 8 << 30)], &[]),
    ];
    for (flags, mounts, dirs) in held {
        let mut o = parsed(flags).unwrap_or_else(|c| panic!("{flags:?}: {c}"));
        let got = take("run", false, Some(w), &mut o).unwrap_or_else(|c| panic!("{flags:?}: {c}"));
        let got: Vec<(&str, u64)> = got
            .iter()
            .map(|m| (m.guest.as_str(), m.bytes.get()))
            .collect();
        assert_eq!(&got, mounts, "{flags:?}");
        assert_eq!(&o.tmpfs, dirs, "{flags:?}");
        // With no `whole` (another entry), each path with no limit is a
        // directory, once.
        let mut o = parsed(flags).unwrap();
        let got = take("run", false, None, &mut o).unwrap();
        let mut want: Vec<&str> = mounts
            .iter()
            .map(|m| m.0)
            .chain(dirs.iter().copied())
            .collect();
        want.retain(|p| !got.iter().any(|m| m.guest == *p));
        assert_eq!(o.tmpfs, want, "{flags:?} with no whole");
    }
    let mut o = parsed(&["--tmpfs", "/tmp"]).unwrap();
    assert!(take("run", true, Some(w), &mut o).unwrap().is_empty());
    assert_eq!(o.tmpfs, vec!["/tmp".to_string()]);
    // The mode of a mount with no limit goes to pod-enter.
    let mut o = parsed(&["--tmpfs", "/w:mode=0750"]).unwrap();
    assert_eq!(
        take("run", false, Some(w), &mut o).unwrap()[0].mode,
        Some(0o750)
    );
    // The size: half of MemTotal; no size where the line is not there.
    for (text, want) in [
        (
            "MemTotal:       16000000 kB\nMemFree: 1 kB\n",
            Some(8_192_000_000),
        ),
        ("MemFree: 1 kB\nMemTotal: 2 kB\n", Some(1024)),
        ("MemTotal: 1 kB\n", Some(512)),
        ("MemTotal: 0 kB\n", None),
        ("MemTotal: lots kB\n", None),
        ("MemTotal: 16000000\n", None),
        ("MemTotal: 99999999999999999999 kB\n", None),
        ("", None),
    ] {
        assert_eq!(whole_size(text).map(NonZeroU64::get), want, "{text:?}");
    }
    // The words of a mount with no limit: the banner names the default, and
    // a refusal names the flag as given, not a size the caller never wrote.
    let m = vec![TmpfsMount {
        guest: "/w".into(),
        bytes: w,
        mode: None,
    }];
    let (mut env, mut banner) = (Vec::new(), String::new());
    push(&mut env, (&m, &[]), &mut banner);
    assert!(banner.contains("the kernel's default"), "{banner}");
    let line = wrong_entry((&m, &[]), "chroot", false, None, false).unwrap();
    assert!(
        line.starts_with("--tmpfs /w is refused") && line.contains("chroot rung"),
        "{line}"
    );
}

/// TODO/image.md T-1952 (PodUtils/podvm#529): a `--tmpfs` path that cannot
/// be one is refused by its flag, not as a `-v` of a directory of the store.
#[test]
fn a_tmpfs_path_that_cannot_be_one_is_named_by_its_flag() {
    let root = std::env::temp_dir().join(format!("podvm-tmpfs-fault-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("etc")).unwrap();
    std::fs::write(root.join("etc/passwd"), "root:x:0:0::/:/bin/sh\n").unwrap();
    std::os::unix::fs::symlink("/etc", root.join("link")).unwrap();
    let vol = |g: &str| podvm_enter::userland::Volume {
        guest: g.into(),
        host: "/srv/data".into(),
    };
    let rows: &[(&str, &[&str], Option<&str>)] = &[
        ("/m", &[], None),
        ("/etc", &[], None),
        ("/etc/new/deep", &[], None),
        ("/link/passwd", &[], None),
        (
            "/etc/passwd",
            &[],
            Some("/etc/passwd of the image is not a directory"),
        ),
        (
            "/etc/passwd/x",
            &[],
            Some("/etc/passwd of the image is not a directory"),
        ),
        (
            "/m",
            &["/m"],
            Some("-v /srv/data:/m has the same guest path"),
        ),
        (
            "/m",
            &["/m/"],
            Some("-v /srv/data:/m/ has the same guest path"),
        ),
        ("/m", &["/m/sub"], None),
        ("/m/../etc/passwd", &[], Some("a . or .. part")),
    ];
    for (guest, vols, want) in rows {
        let vols: Vec<_> = vols.iter().map(|g| vol(g)).collect();
        let got = dirs::fault(guest, &vols, &root);
        match want {
            None => assert_eq!(got, None, "{guest}"),
            Some(w) => {
                let line = got.unwrap_or_else(|| panic!("{guest}: no refusal"));
                assert!(
                    line.contains(w) && !line.contains("tmpfs/"),
                    "{guest}: {line}"
                );
            }
        }
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// TODO/image.md T-1952: the directories of two runs at once are not one
/// directory (a pid repeats across PID namespaces), and a sweep removes
/// only a directory whose lock is free and that is old.
#[test]
fn each_run_has_its_own_tmpfs_directory_and_the_sweep_keeps_a_live_one() {
    let root = std::env::temp_dir().join(format!("podvm-tmpfs-dirs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    let store = podvm_image::Store::open(&root).unwrap();
    let mut o = parsed(&["--tmpfs", "/w", "--tmpfs", "/x"]).unwrap();
    super::super::add_tmpfs("run", &store, &mut o).unwrap();
    let hosts: Vec<std::path::PathBuf> = o.volumes.iter().map(|v| v.host.clone().into()).collect();
    let base = hosts[0].parent().unwrap().to_path_buf();
    assert_eq!(hosts[1].parent().unwrap(), base);
    let name = base.file_name().unwrap().to_str().unwrap().to_string();
    assert!(name.starts_with("run-") && name.len() > 8, "{name}");
    // A directory that a dead run left, made old: its lock is free.
    let left = root.join("tmpfs").join("run-0000000000000000");
    std::fs::create_dir_all(left.join("0")).unwrap();
    std::fs::write(left.join(".lock"), "").unwrap();
    let old = std::time::SystemTime::now() - std::time::Duration::from_secs(3600);
    let set_old = |p: &std::path::Path| {
        std::fs::File::open(p).unwrap().set_modified(old).unwrap();
    };
    set_old(&left);
    set_old(&base); // the live run: old, but its lock is held
                    // A young directory with no lock stays too: it can be a run that has
                    // not taken its lock yet.
    let young = root.join("tmpfs").join("run-1111111111111111");
    std::fs::create_dir_all(&young).unwrap();
    dirs::sweep_for_test(&root.join("tmpfs"));
    assert!(!left.exists(), "the left directory stays");
    assert!(base.is_dir() && young.is_dir());
    dirs::remove(&store);
    assert!(!base.exists());
    let _ = std::fs::remove_dir_all(&root);
}
