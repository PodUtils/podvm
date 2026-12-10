//! TODO/machine.md T-2110: the data disks of `--disk`.

use super::*;

fn spec(src: Src, guest: &str, ro: bool) -> Spec {
    Spec {
        src,
        guest: guest.to_string(),
        ro,
    }
}

fn name(n: &str) -> Src {
    Src::Name(n.to_string())
}

/// One table for each value of `--disk`: the spec it gives, or the words
/// of its refusal.
#[test]
fn the_value_of_disk_gives_one_spec_or_one_refusal() {
    let path = |p: &str| Src::Path(PathBuf::from(p));
    let cases: Vec<(&str, Result<Spec, &str>)> = vec![
        ("d1:/data", Ok(spec(name("d1"), "/data", false))),
        ("d1:/data:ro", Ok(spec(name("d1"), "/data", true))),
        ("d1:/data:rw", Ok(spec(name("d1"), "/data", false))),
        ("d.1_a-b:/a b/c", Ok(spec(name("d.1_a-b"), "/a b/c", false))),
        (
            "/tmp/s.ext4:/state",
            Ok(spec(path("/tmp/s.ext4"), "/state", false)),
        ),
        (
            "./s.img:/state:ro",
            Ok(spec(path("./s.img"), "/state", true)),
        ),
        (
            "/a:b/s.img:/state",
            Ok(spec(path("/a:b/s.img"), "/state", false)),
        ),
        ("d1", Err("is not SRC:GUEST[:ro]")),
        ("d1:ro", Err("is not SRC:GUEST[:ro]")),
        (":/data", Err("has no SRC")),
        ("d1:data", Err("not an absolute path")),
        ("d1:/", Err("not an absolute path")),
        ("d1:/data/", Err("not an absolute path")),
        ("d1:/a/../b", Err("not an absolute path")),
        ("d1:/a/./b", Err("not an absolute path")),
        ("d1:/a//b", Err("not an absolute path")),
        ("d1:/a\nb", Err("control byte")),
        ("-d1:/data", Err("is neither the NAME")),
        ("d 1:/data", Err("is neither the NAME")),
        ("/a\0b:/data", Err("NUL")),
    ];
    for (value, want) in cases {
        match (want, parse(value)) {
            (Ok(w), Ok(g)) => assert_eq!(w, g, "{value:?}"),
            (Err(w), Err(g)) => assert!(g.contains(w), "{value:?}: {w:?} is not in {g:?}"),
            (w, g) => panic!("{value:?}: want {w:?}, got {g:?}"),
        }
    }
    let long = format!("d1:/{}", "a".repeat(1100));
    assert!(parse(&long).is_err(), "a guest path of 1101 bytes");
}

/// The emulator's rows of a disk: a writable disk writes back to the
/// file; a disk of `:ro` is a snapshot; the serial names the disk; a comma
/// of a path doubles.
#[test]
fn the_emulator_rows_of_a_disk_hold_its_mode_and_serial() {
    let rows: [(usize, &str, bool, [&str; 4]); 3] = [
        (
            0,
            "/s/disks/d1.img",
            false,
            [
                "-drive",
                "if=none,id=podvmdata0,format=raw,file=/s/disks/d1.img,cache=writeback,\
                 werror=report,rerror=report",
                "-device",
                "virtio-blk-pci,drive=podvmdata0,serial=podvm-data0",
            ],
        ),
        (
            1,
            "/s/disks/d1.img",
            true,
            [
                "-drive",
                "if=none,id=podvmdata1,format=raw,file=/s/disks/d1.img,snapshot=on,\
                 werror=report,rerror=report",
                "-device",
                "virtio-blk-pci,drive=podvmdata1,serial=podvm-data1",
            ],
        ),
        (
            2,
            "/s/a,b.img",
            false,
            [
                "-drive",
                "if=none,id=podvmdata2,format=raw,file=/s/a,,b.img,cache=writeback,\
                 werror=report,rerror=report",
                "-device",
                "virtio-blk-pci,drive=podvmdata2,serial=podvm-data2",
            ],
        ),
    ];
    for (i, file, ro, want) in rows {
        assert_eq!(argv(i, Path::new(file), ro), want, "{i} {file} ro={ro}");
        // A serial of virtio-blk holds at most 20 bytes.
        assert!(serial(i).len() <= 20);
    }
}

/// The plan of the mounts: the line of each disk reads back in the guest
/// as its serial, its mode and its path; a line that is not of the plan is
/// refused.
#[test]
fn the_plan_of_the_mounts_reads_back_in_the_guest() {
    let specs = [
        spec(name("d1"), "/data", false),
        spec(name("d2"), "/state/a b", true),
    ];
    let text: String = specs
        .iter()
        .enumerate()
        .map(|(i, s)| plan_line(i, s))
        .collect();
    assert_eq!(text, "podvm-data0 rw /data\npodvm-data1 ro /state/a b\n");
    let got: Vec<_> = text.lines().map(parse_plan_line).collect();
    assert_eq!(
        got,
        [
            Some(("podvm-data0", false, "/data")),
            Some(("podvm-data1", true, "/state/a b")),
        ]
    );
    for bad in [
        "",
        "podvm-data0 rw",
        "podvm-data0 xx /d",
        "podvm-root rw /d",
        "podvm-data0 rw d",
        "podvm-data0 rw /",
    ] {
        assert_eq!(parse_plan_line(bad), None, "{bad:?}");
    }
}

/// Two disks at one guest path and more than [`MAX`] disks are refused
/// before a lock.
#[test]
fn the_disks_of_a_run_clash_by_path_and_by_count() {
    let one = spec(name("d1"), "/data", false);
    assert_eq!(clash(std::slice::from_ref(&one)), None);
    let two = [one.clone(), spec(name("d2"), "/data", true)];
    assert!(clash(&two)
        .unwrap()
        .contains("two disks at the guest path /data"));
    let many: Vec<Spec> = (0..=MAX)
        .map(|i| spec(name(&format!("d{i}")), &format!("/d{i}"), false))
        .collect();
    assert!(clash(&many).unwrap().contains("at most 8"));
}

/// A saved state does not serve a run with a data disk (its guest has no
/// such device), and names the flag.
#[test]
fn a_saved_state_refuses_a_data_disk() {
    use crate::machine::guest::state::{refusal, Asks};
    let base = Asks {
        init_image: true,
        native: true,
        pinned_kernel: true,
        ..Asks::default()
    };
    assert_eq!(refusal(&base), None);
    let why = refusal(&Asks { data: true, ..base }).unwrap();
    assert!(why.contains("--disk"), "{why}");
}

/// The checks of a disk file before the boot, and of its lock: each
/// refusal is one line that names the cause.
#[test]
fn a_disk_file_is_checked_and_locked_before_the_boot() {
    let dir = std::env::temp_dir().join(format!("podvm-t2110-{}", podvm_supervise::new_id()));
    std::fs::create_dir(&dir).unwrap();
    let good = dir.join("good.img");
    crate::disks::create(&dir, &Src::Path(good.clone()), 64 << 20).unwrap();
    let small = dir.join("small.img");
    std::fs::write(&small, b"x").unwrap();
    let zero = dir.join("zero.img");
    std::fs::File::create(&zero)
        .unwrap()
        .set_len(64 << 20)
        .unwrap();
    let open = |p: &Path| std::fs::File::open(p).unwrap();
    let me = euid();
    assert_eq!(check_file(&open(&good), me), None);
    let cases: [(&Path, u32, &str); 4] = [
        (&small, me, "at least"),
        (&zero, me, "no ext4 file system"),
        (&good, me.wrapping_add(1), "its owner is the uid"),
        (&dir, me, "not a regular file"),
    ];
    for (p, uid, want) in cases {
        let why = check_file(&open(p), uid).unwrap_or_default();
        assert!(
            why.contains(want),
            "{}: {want:?} is not in {why:?}",
            p.display()
        );
    }
    // One writer, or readers only.
    let w = lock(&good, false).unwrap().expect("the first writer");
    assert!(lock(&good, false).unwrap().is_none(), "a second writer");
    assert!(
        lock(&good, true).unwrap().is_none(),
        "a reader beside a writer"
    );
    drop(w);
    let r = lock(&good, true).unwrap().expect("a reader");
    assert!(lock(&good, true).unwrap().is_some(), "a second reader");
    assert!(
        lock(&good, false).unwrap().is_none(),
        "a writer beside a reader"
    );
    drop(r);
    // A run that names one file twice, a missing disk of the store, and a
    // guest with its root in the initramfs.
    let twice = [
        spec(Src::Path(good.clone()), "/a", false),
        spec(Src::Path(good.clone()), "/b", true),
    ];
    let e = attach(&dir, &twice, true).err().unwrap();
    assert!(e.contains("names it twice"), "{e}");
    let e = attach(&dir, &[spec(name("none"), "/a", false)], true)
        .err()
        .unwrap();
    assert!(e.contains("podvm disk create none"), "{e}");
    let e = attach(&dir, &[spec(name("d1"), "/a", false)], false)
        .err()
        .unwrap();
    assert!(
        e.contains("root of the guest on the disk of its image"),
        "{e}"
    );
    let a = attach(&dir, &[spec(Src::Path(good.clone()), "/a", true)], true).unwrap();
    assert_eq!(a.plan, "podvm-data0 ro /a\n");
    assert!(!a.archive().unwrap().is_empty());
    assert!(Attached::default().archive().unwrap().is_empty());
    drop(a);
    std::fs::remove_dir_all(&dir).unwrap();
}
