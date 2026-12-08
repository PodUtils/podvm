//! TODO/machine.md T-1968: the sized disk of a machine guest.

use super::*;

/// One table for the kept value of `--storage-opt size=` and each refusal
/// of a guest that cannot have its disk: the value, a guest of the pinned
/// x86_64 kernel or not, the pin or `PODVM_MACHINE_KERNEL`, and the bytes
/// or the words of the refusal.
#[test]
fn the_size_of_a_disk_holds_or_refuses_by_name() {
    type Want = Result<u64, &'static str>;
    let no = Some("the kernel config /k/config does not build in ext4 (CONFIG_EXT4_FS=m)");
    let cases: [(&str, bool, Option<&str>, Want); 9] = [
        ("67108864B", true, None, Ok(64 << 20)),
        ("1073741824B", true, None, Ok(1 << 30)),
        ("17592186040320B", true, None, Ok((1 << 44) - 4096)),
        ("17592186044416B", true, None, Err("16 TiB")),
        ("67108864B", false, None, Err("linux/arm64")),
        (
            "67108864B",
            true,
            no,
            Err("needs ext4, the virtio disk and overlay, and the kernel config"),
        ),
        ("1048576B", true, None, Err("fewer than 64 MiB")),
        ("64m", true, None, Err("not a count of bytes")),
        ("B", true, None, Err("not a count of bytes")),
    ];
    for (value, amd64, pinned, want) in cases {
        let got = match bytes_of(value) {
            None => Err(format!("--storage-opt size={value}: not a count of bytes")),
            Some(b) => refusal(amd64, pinned, b).map_or(Ok(b), Err),
        };
        match (want, got) {
            (Ok(w), Ok(g)) => assert_eq!(w, g, "{value}"),
            (Err(w), Err(g)) => {
                assert!(g.contains(w), "{value}: {w:?} is not in {g:?}");
                assert!(g.starts_with("--storage-opt size="), "{value}: {g}");
            }
            (w, g) => panic!("{value} amd64={amd64} pinned={pinned:?}: want {w:?}, got {g:?}"),
        }
    }
    assert_eq!(of_value(None, false), Ok(None), "no flag is no disk");
}

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("podvm-t1968-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The disk is a sparse file of the size in whole blocks: its metadata
/// take some blocks of the host, and a second make replaces it. The layout,
/// the counts and e2fsck of the disk are tests of `pod_guest::ext4`.
#[test]
fn the_disk_is_a_sparse_file_of_the_size() {
    use std::os::unix::fs::MetadataExt;
    let d = scratch("sparse");
    let p = make(&d, 64 << 20).unwrap();
    let m = std::fs::metadata(&p).unwrap();
    assert_eq!(m.len(), 64 << 20);
    assert!(
        m.blocks() * 512 < 1 << 20,
        "{} bytes on the host",
        m.blocks() * 512
    );
    let sb = std::fs::read(&p).unwrap();
    assert_eq!(&sb[1024 + 56..1024 + 58], &[0x53, 0xef], "the ext4 magic");
    // The rest of a block holds no block: the disk is the whole blocks.
    assert_eq!(
        make(&d, (64 << 20) + 4095).unwrap(),
        p,
        "a second make replaces the disk"
    );
    assert_eq!(std::fs::metadata(&p).unwrap().len(), 64 << 20);
    let _ = std::fs::remove_dir_all(&d);
}

/// The init of a run with a disk: its mounts, then the exec of `podvm
/// guest-disk`; the rest of the script is the script of the root on the
/// disk, and the failure ends the run with 125 and the reason.
#[test]
fn the_init_of_a_disk_execs_guest_disk_after_its_mounts() {
    let head = super::super::init::head();
    let script = format!("{head}echo body\n");
    let load: Vec<String> = ["crc16", "jbd2", "ext4"].map(String::from).to_vec();
    let (first, rest) = split(&script, &head, &load).unwrap();
    assert!(first.starts_with(&head));
    assert!(first.ends_with(&format!(
        "exec /podvm/podvm guest-disk --load crc16,jbd2,ext4 {NEXT} {FAIL}\n"
    )));
    assert_eq!(rest, "#!/bin/sh\necho body\n");
    assert!(split("#!/bin/sh\necho other\n", &head, &load).is_err());
    let bad = ["ext4 ; reboot".to_string()];
    assert!(split(&script, &head, &bad)
        .unwrap_err()
        .contains("not the name of a module"));
    let fail = super::super::init::disk_fail("N1");
    for want in ["PODVM-READY-N1", "PODVM-EXIT-N1 125", ERR, "T-1968"] {
        assert!(fail.contains(want), "{want} is not in {fail}");
    }
    let (same, none) = init(script.clone(), None, "N1").unwrap();
    assert_eq!((same.as_str(), none.len()), (script.as_str(), 0));
    // TODO/machine.md T-2197: a disk with no module (each driver built in)
    // still runs guest-disk, with one comma for the empty list.
    let (first, more) = init(script.clone(), Some(&[]), "N1").unwrap();
    assert!(
        first.ends_with(&format!("guest-disk --load , {NEXT} {FAIL}\n")) && !more.is_empty(),
        "{first}"
    );
    let a = argv(Path::new("/s,t/disk.raw"));
    assert!(a[1].contains("file=/s,,t/disk.raw,"), "{}", a[1]);
    assert!(a[3].ends_with(&format!("serial={SERIAL}")), "{}", a[3]);
}
