use super::*;

/// ⭐ T-0710: the memo lives beside the container record, on the host, and
/// the environment names the constant descriptor number for it.
#[test]
fn the_memo_lives_beside_the_container_record() {
    let d = std::env::temp_dir().join(format!("podvm-memo-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let s = Store::open(&d).unwrap();
    let p = memo_path(&s, "abc123");
    assert!(p.ends_with("containers/abc123/ownership.memo"), "{p:?}");
    assert_eq!(memo_fd_env(), "PODVM_MEMO_FD=17");
    assert_eq!(MEMO_CHILD_FD, 17);
    // Creating twice keeps what is there: a second entry must not truncate
    // the first process's ownership memory.
    ensure_memo_file(&p).unwrap();
    std::fs::write(&p, b"first").unwrap();
    ensure_memo_file(&p).unwrap();
    assert_eq!(std::fs::read(&p).unwrap(), b"first");
    let _ = std::fs::remove_dir_all(&d);
}

/// TODO/enter.md T-1411. A table written before the userland drive
/// still parses, with an empty drive: old records enter through
/// `spawn_selected` exactly as before.
#[test]
fn a_table_without_the_userland_drive_still_parses() {
    let bytes = serde_json::to_vec(&serde_json::json!({
        "podvm_containers": TABLE_VERSION,
        "containers": [{
            "id": "abc",
            "name": "one",
            "image": "img",
            "manifest_digest": "sha256:0",
            "rootfs": "/tmp",
            "argv": ["true"],
            "env": [],
            "working_dir": "/",
            "created_at": "now",
            "started_at": null,
            "finished_at": null,
            "state": "created",
            "pid": null,
            "launcher_pid": null,
            "exit_code": null,
            "noticed": null,
            "rung": "chroot"
        }]
    }))
    .unwrap();
    let t: Table =
        pod_supervise::table::decode(&crate::settings_at(std::path::Path::new("/store")), &bytes)
            .unwrap();
    assert!(t.containers[0].userland_exec.is_empty());
}

/// TODO/gate.md T-1947, PodUtils/podvm#568 (podcrates `v0.70.0`, taken in
/// podvm): two writers of the table at once, and a third process that
/// sweeps the staging directory the way each `Store::open` does, lose no
/// write. The table lock and the lock of the temp file (`create_locked` of
/// pod-supervise) are the two paths; each write lands, and no temp file stays.
#[test]
fn two_writers_and_a_sweep_lose_no_write_of_the_table() {
    const EACH: usize = 30;
    let d = std::env::temp_dir().join(format!("podvm-t1947-table-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let store = std::sync::Arc::new(Store::open(&d).unwrap());
    let stop = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
    let sweeper = {
        let (store, stop) = (store.clone(), stop.clone());
        std::thread::spawn(move || {
            while !stop.load(std::sync::atomic::Ordering::Relaxed) {
                let _ = store.sweep_staging();
            }
        })
    };
    let writers: Vec<_> = ["a", "b"]
        .into_iter()
        .map(|who| {
            let store = store.clone();
            std::thread::spawn(move || {
                for i in 0..EACH {
                    let id = format!("{who}{i:03}");
                    let c: Container = serde_json::from_value(serde_json::json!({
                        "id": id, "name": id, "image": "img", "manifest_digest": "sha256:0",
                        "rootfs": "/tmp", "argv": ["true"], "env": [], "working_dir": "/",
                        "created_at": "now", "started_at": null, "finished_at": null,
                        "state": "created", "pid": null, "launcher_pid": null,
                        "exit_code": null, "noticed": null, "rung": "chroot"
                    }))
                    .unwrap();
                    update(&store, |t| {
                        t.containers.push(c);
                        Ok(())
                    })
                    .unwrap_or_else(|e| panic!("{who} write {i}: {e}"));
                }
            })
        })
        .collect();
    for w in writers {
        w.join().unwrap();
    }
    stop.store(true, std::sync::atomic::Ordering::Relaxed);
    sweeper.join().unwrap();
    let t = read(&store).unwrap();
    assert_eq!(t.containers.len(), 2 * EACH, "a write was lost");
    let left: Vec<_> = std::fs::read_dir(d.join("staging"))
        .map(|r| r.flatten().map(|e| e.file_name()).collect())
        .unwrap_or_default();
    assert!(left.is_empty(), "temp files stay: {left:?}");
    let _ = std::fs::remove_dir_all(&d);
}

fn tally_rec(dev: u64, ino: u64, uid: u32, gid: u32, set: u32) -> Vec<u8> {
    let mut r = Vec::with_capacity(32);
    r.extend(dev.to_le_bytes());
    r.extend(ino.to_le_bytes());
    r.extend(uid.to_le_bytes());
    r.extend(gid.to_le_bytes());
    r.extend(set.to_le_bytes());
    r.extend(0u32.to_le_bytes());
    r
}

fn tally_cont(path: &[u8; 16]) -> Vec<u8> {
    let mut r = Vec::with_capacity(32);
    r.extend(u64::MAX.to_le_bytes());
    r.extend(0u64.to_le_bytes());
    r.extend(path);
    r
}

/// T-0708: the tally scan counts complete records and drops torn chains.
#[test]
fn the_tally_scan_counts_complete_records_only() {
    let d = std::env::temp_dir().join(format!("podvm-tally-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    let p = d.join("memo");
    let mut b = Vec::new();
    // An ownership record passes through untouched.
    b.extend(tally_rec(7, 9, 0, 0, 0));
    // Two mknods, one unshare, one clone.
    b.extend(tally_rec(u64::MAX, TALLY_MKNOD, 0, 0, 0));
    b.extend(tally_rec(u64::MAX, TALLY_MKNOD, 0o644, 0, 0));
    b.extend(tally_rec(u64::MAX, TALLY_UNSHARE, 0x20000, 0, 0));
    b.extend(tally_rec(u64::MAX, TALLY_CLONE, 0x20000, 0, 0));
    // A mount with a one-record chain each side.
    b.extend(tally_rec(u64::MAX, TALLY_MOUNT, 0, 1, 1));
    b.extend(tally_cont(b"/src\0\0\0\0\0\0\0\0\0\0\0\0"));
    b.extend(tally_cont(b"/tgt\0\0\0\0\0\0\0\0\0\0\0\0"));
    // A header broken by an ownership record: a torn chain, dropped.
    b.extend(tally_rec(u64::MAX, TALLY_MOUNT, 0, 1, 0));
    b.extend(tally_rec(7, 9, 0, 0, 0));
    // A header at EOF with its chain missing: dropped too.
    b.extend(tally_rec(u64::MAX, TALLY_MOUNT, 0, 1, 0));
    // An unknown kind: skipped.
    b.extend(tally_rec(u64::MAX, 9, 0, 0, 0));
    // T-0413: two served /proc answers with their detail words.
    b.extend(tally_rec(u64::MAX, TALLY_PROC, 1, 0, 0));
    b.extend(tally_rec(u64::MAX, TALLY_PROC, 5, 0, 0));
    std::fs::write(&p, &b).unwrap();
    assert_eq!(
        emulated_counts(&p),
        EmulatedCounts {
            mknod: 2,
            mount: 1,
            unshare: 1,
            clone: 1,
            procfs: 2,
        }
    );
    // A missing file counts nothing rather than failing.
    assert_eq!(
        emulated_counts(&d.join("absent")),
        EmulatedCounts::default()
    );
    let _ = std::fs::remove_dir_all(&d);
}

/// PodUtils/podrunner#304 (TODO/enter.md T-1982): the confine layer of a
/// family of the userland rung lets the payload's process run podvm itself
/// and the emulator; the launcher of `run -d` takes the same spec, and the
/// exec of the syscall tier was denied without it.
#[test]
fn the_userland_layer_runs_podvm_itself_and_the_emulator() {
    use podvm_enter::confine::Access;
    let d = std::env::temp_dir().join(format!("podvm-t1982-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("tmp")).unwrap();
    let root = d.to_string_lossy().to_string();
    let maps = podvm_enter::userland::Maps::new(&podvm_enter::NAMES, &root, &[]).unwrap();
    let ask = podvm_enter::confine::parse("read=/;write=/tmp").unwrap();
    let rx = Access::READ | Access::EXECUTE;
    let me = std::env::current_exe()
        .unwrap()
        .to_string_lossy()
        .to_string();
    for (emu, want_emu) in [
        (None, None),
        (Some("62:/opt/qemu-x86_64"), Some("/opt/qemu-x86_64")),
    ] {
        let spec = userland_host_spec(&ask, &maps, emu).unwrap();
        let has = |p: &str| {
            spec.paths
                .iter()
                .any(|r| r.path == p && r.access.contains(rx))
        };
        assert!(has(&me), "podvm itself: {:?}", spec.paths);
        if let Some(e) = want_emu {
            assert!(has(e), "the emulator: {:?}", spec.paths);
        }
    }
    let _ = std::fs::remove_dir_all(&d);
}

/// TODO/enter.md T-2054 (OQ-08): an entry with a root gets no variable
/// that names a host path for the loader family; each other variable
/// stays, also one whose name starts with the same letters.
#[test]
fn an_entry_with_a_root_drops_the_host_paths_of_the_loader_family() {
    let longer = [
        format!("{MEMO_PATH_VAR}S=kept"),
        format!("{DISPATCH_SELF_VAR}ISH=kept"),
    ];
    let mut env = vec![
        format!("{MEMO_PATH_VAR}=/store/staging/memo-1.tmp"),
        format!("{DISPATCH_SELF_VAR}=/usr/bin/podvm"),
        memo_fd_env(),
        longer[0].clone(),
        longer[1].clone(),
        "PATH=/usr/bin".to_string(),
    ];
    drop_host_paths(&mut env);
    assert_eq!(
        env,
        [
            memo_fd_env(),
            longer[0].clone(),
            longer[1].clone(),
            "PATH=/usr/bin".to_string()
        ]
    );
}

/// TODO/enter.md T-2054 (items 2 and 3): an entry with a root hands the
/// memo descriptor and the variables that only the interposer reads only
/// where its `LD_PRELOAD` names podvm's object; `PODVM_ACTIVE_MODE`, the
/// caller's variables and each other descriptor stay in each row.
#[test]
fn the_interposer_gets_its_memo_and_variables_only_where_it_loads() {
    let ours = format!("LD_PRELOAD={PRELOAD_GUEST_PATH}");
    #[rustfmt::skip]
    let rows: &[(&str, Option<String>, bool)] = &[
        ("no preload: a static or a Go program, or no object", None, false),
        ("podvm's object", Some(ours.clone()), true),
        ("podvm's object first, then the caller's", Some(format!("{ours}:/usr/lib/libx.so")), true),
        ("the caller's preload after podvm's, with a space", Some(format!("LD_PRELOAD=/lib/a.so {PRELOAD_GUEST_PATH}")), true),
        ("the caller's preload only", Some("LD_PRELOAD=/usr/lib/libx.so".into()), false),
        ("a longer name with the same start", Some(format!("{ours}.old")), false),
        ("an empty preload", Some("LD_PRELOAD=".into()), false),
        ("podvm's object in an earlier entry, the last entry wins", Some("LD_PRELOAD=/lib/a.so".into()), false),
    ];
    for (why, preload, loads) in rows {
        let mut env = vec![
            format!("{MEMO_PATH_VAR}=/store/staging/memo-1.tmp"),
            memo_fd_env(),
            format!("{MEMO_ID_VAR}=65024:42"),
            "PODVM_GUEST_EXE=/bin/prog".to_string(),
            "PODVM_ACTIVE_MODE=namespace".to_string(),
            "PATH=/usr/bin".to_string(),
        ];
        if why.starts_with("podvm's object in an earlier") {
            env.insert(0, ours.clone());
        }
        env.extend(preload.iter().cloned());
        let mut pass = vec![(MEMO_CHILD_FD, 9), (3, 10)];
        for_a_root(&mut env, &mut pass);
        let has = |name: &str| env.iter().any(|e| e.starts_with(&format!("{name}=")));
        assert!(!has(MEMO_PATH_VAR), "{why}: {env:?}");
        for name in [MEMO_FD_VAR, MEMO_ID_VAR, "PODVM_GUEST_EXE"] {
            assert_eq!(has(name), *loads, "{why}: {name} in {env:?}");
        }
        assert!(has("PODVM_ACTIVE_MODE") && has("PATH"), "{why}: {env:?}");
        let memo_goes = pass.contains(&(MEMO_CHILD_FD, 9));
        assert_eq!(memo_goes, *loads, "{why}: {pass:?}");
        assert!(pass.contains(&(3, 10)), "{why}: {pass:?}");
    }
}
