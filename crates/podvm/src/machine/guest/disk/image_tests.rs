//! TODO/machine.md T-1994, T-1999: the walk of an image tree for its
//! root disk, and the cache of the disk.

use super::root;
use std::path::{Path, PathBuf};

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "podvm-t1994-{name}-{}",
        super::super::init::nonce().unwrap()
    ));
    std::fs::create_dir(&d).unwrap();
    d
}

unsafe extern "C" {
    fn mkfifo(path: *const std::ffi::c_char, mode: u32) -> i32;
    fn lsetxattr(
        path: *const std::ffi::c_char,
        name: *const std::ffi::c_char,
        value: *const u8,
        size: usize,
        flags: i32,
    ) -> i32;
}

/// A v2 file capability with `cap_net_raw` (13) effective and permitted.
const CAP: &str = "0x0100000200200000000000000000000000000000";
/// A POSIX ACL of the VFS: the owner rw, the user 1000 r, the group r, the
/// mask r and the others r.
const ACL: &str =
    "0x02000000010006000000000002000400e8030000040004000000000010000400000000002000040000000000";

fn unhex(s: &str) -> Vec<u8> {
    let d = s.trim_start_matches("0x");
    (0..d.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(&d[i..i + 2], 16).unwrap())
        .collect()
}

/// The tree of the tests: each kind of file, a hard link, a directory of
/// mode 0000, and the owners, the modes and the attributes of a sidecar.
fn fixture(d: &Path) -> PathBuf {
    use std::os::unix::fs::{symlink, PermissionsExt};
    let r = d.join("rootfs");
    for dir in ["etc", "bin", "closed", "usr/share"] {
        std::fs::create_dir_all(r.join(dir)).unwrap();
    }
    std::fs::write(r.join("etc/hostname"), b"podvm\n").unwrap();
    std::fs::write(r.join("etc/shadow"), b"root:*::0:::::\n").unwrap();
    std::fs::write(r.join("etc/acl"), b"acl\n").unwrap();
    let big: Vec<u8> = (0..12_345u32).map(|i| (i % 251) as u8).collect();
    std::fs::write(r.join("bin/big"), &big).unwrap();
    std::fs::hard_link(r.join("bin/big"), r.join("bin/big2")).unwrap();
    let mut zeros = vec![0u8; 3 * 4096];
    zeros.push(b'x');
    std::fs::write(r.join("bin/zeros"), &zeros).unwrap();
    std::fs::write(r.join("bin/ping"), b"ping").unwrap();
    std::fs::write(r.join("empty"), b"").unwrap();
    std::fs::write(r.join("closed/inner"), b"inner").unwrap();
    symlink("busybox", r.join("bin/sh")).unwrap();
    symlink("x".repeat(100), r.join("long")).unwrap();
    let fifo = std::ffi::CString::new(r.join("fifo").to_str().unwrap()).unwrap();
    // SAFETY: a NUL-ended path of this frame.
    assert_eq!(unsafe { mkfifo(fifo.as_ptr(), 0o600) }, 0);
    std::fs::set_permissions(r.join("closed"), std::fs::Permissions::from_mode(0o000)).unwrap();
    let side = [
        r#"{"path":"etc/shadow","uid":0,"gid":42,"mode":"0640"}"#.to_string(),
        format!(
            r#"{{"path":"bin/ping","uid":0,"gid":0,"mode":"4755","xattrs":[{{"name":"security.capability","value":"{CAP}"}}]}}"#
        ),
        format!(
            r#"{{"path":"etc/acl","uid":7,"gid":8,"mode":"0644","xattrs":[{{"name":"system.posix_acl_access","value":"{ACL}"}},{{"name":"user.big","value":"0x{}"}}]}}"#,
            "ab".repeat(2000)
        ),
        r#"{"path":"etc/hostname","uid":0,"gid":0,"mode":"0644","xattrs":[{"name":"user.k","value":"0x76"}]}"#
            .to_string(),
    ];
    std::fs::write(d.join(".meta.jsonl"), side.join("\n") + "\n").unwrap();
    r
}

/// The node of the path `rel` (no leading `/`) of `t`.
fn node<'a>(t: &'a pod_guest::ext4::tree::Tree, rel: &str) -> &'a pod_guest::ext4::tree::Node {
    use pod_guest::ext4::tree::Kind;
    let mut n = 0;
    for part in rel.split('/') {
        let Kind::Dir(list) = &t.nodes[n].kind else {
            panic!("{rel}: {part} is under a file");
        };
        n = list
            .iter()
            .find(|(k, _)| k.as_slice() == part.as_bytes())
            .unwrap_or_else(|| panic!("{rel}: no {part}"))
            .1;
    }
    &t.nodes[n]
}

/// podvm's walk of an image tree (`disk::walk`) gives `pod_guest::ext4`
/// the owners, the modes and the attributes of the sidecar as podvm's
/// incus tier reads them: a row that does not parse is passed over, and a
/// path with no row is root's with the mode of the tree. The disk of the
/// tree is a test of `pod_guest::ext4` (PodUtils/podvm#680, #705).
#[test]
fn the_walk_takes_the_owners_and_the_attributes_of_the_sidecar() {
    use std::os::unix::fs::PermissionsExt;
    let d = scratch("walk");
    let r = fixture(&d);
    let mut side = std::fs::read_to_string(d.join(".meta.jsonl")).unwrap();
    side.push_str("not json\n{\"path\":\"bin/sh\"}\n");
    std::fs::write(d.join(".meta.jsonl"), side).unwrap();
    let t = super::walk(&r).unwrap();
    let attr = |rel: &str, name: &str| {
        node(&t, rel)
            .xattrs
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.clone())
    };
    // (path, uid, gid, perm)
    for (rel, uid, gid, perm) in [
        ("etc/shadow", 0, 42, 0o640),
        ("etc/acl", 7, 8, 0o644),
        ("bin/ping", 0, 0, 0o4755),
        ("closed", 0, 0, 0o000),
    ] {
        let n = node(&t, rel);
        assert_eq!((n.uid, n.gid, n.perm), (uid, gid, perm), "{rel}");
    }
    assert_eq!(node(&t, "bin/big").links, 2);
    assert_eq!(attr("bin/ping", "security.capability"), Some(unhex(CAP)));
    assert_eq!(attr("etc/acl", "system.posix_acl_access"), Some(unhex(ACL)));
    assert_eq!(attr("etc/acl", "user.big"), Some(vec![0xab; 2000]));
    assert_eq!(attr("etc/hostname", "user.k"), Some(b"v".to_vec()));
    // No sidecar: each file is root's, with the mode of the tree.
    std::fs::remove_file(d.join(".meta.jsonl")).unwrap();
    let t = super::walk(&r).unwrap();
    let n = node(&t, "etc/shadow");
    let mode = std::fs::metadata(r.join("etc/shadow"))
        .unwrap()
        .permissions()
        .mode();
    assert_eq!((n.uid, n.gid, n.perm), (0, 0, mode & 0o7777));
    assert!(super::walk(&d.join("none")).is_err());
    restore(&d);
}

fn restore(d: &Path) {
    use std::os::unix::fs::PermissionsExt;
    let _ = std::fs::set_permissions(
        d.join("rootfs/closed"),
        std::fs::Permissions::from_mode(0o755),
    );
    let _ = std::fs::remove_dir_all(d);
}

/// A planted fault for each rule of the cache: a second run takes the
/// disk of the first; a lost record is a new hash, not a build; a changed
/// byte, a cut file and a trailer of another format are built again; a
/// partial file of a dead build goes; the disk is read-only for its owner.
#[test]
fn the_cache_of_the_root_disk_takes_only_a_whole_disk() {
    use std::os::unix::fs::{FileExt, PermissionsExt};
    let d = scratch("cache");
    let r = d.join("rootfs");
    std::fs::create_dir_all(r.join("bin")).unwrap();
    std::fs::write(r.join("bin/sh"), b"#!sh").unwrap();
    let store = d.join("store");
    let digest = "sha256:00ff";
    let (p, got) = root::ensure(&store, digest, &r).unwrap();
    assert_eq!(got, root::Got::Built(None));
    assert_eq!(p, root::path(&store, digest));
    let mode = std::fs::metadata(&p).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode, 0o444, "the disk is not read-only");
    let writable =
        |p: &Path| std::fs::set_permissions(p, std::fs::Permissions::from_mode(0o644)).unwrap();
    type Plant = fn(&Path);
    let cases: [(&str, Plant, bool); 6] = [
        ("nothing", |_| {}, false),
        (
            "the record",
            |p| std::fs::remove_file(p.with_extension("ok")).unwrap(),
            false,
        ),
        (
            "a byte",
            |p| {
                let f = std::fs::OpenOptions::new().write(true).open(p).unwrap();
                f.write_all_at(b"Z", 4096 * 3).unwrap();
            },
            true,
        ),
        (
            "the end",
            |p| {
                let f = std::fs::OpenOptions::new().write(true).open(p).unwrap();
                let len = f.metadata().unwrap().len();
                f.set_len(len - 4096).unwrap();
            },
            true,
        ),
        (
            "the trailer",
            |p| {
                let f = std::fs::OpenOptions::new().write(true).open(p).unwrap();
                let len = f.metadata().unwrap().len();
                f.write_all_at(b"podvm-root-disk 0", len - 4096).unwrap();
            },
            true,
        ),
        (
            "a partial file",
            |p| {
                std::fs::write(PathBuf::from(format!("{}.partial-dead", p.display())), b"x")
                    .unwrap();
                std::fs::remove_file(p).unwrap();
            },
            true,
        ),
    ];
    for (what, plant, rebuilt) in cases {
        if p.exists() {
            writable(&p);
        }
        plant(&p);
        if p.exists() {
            std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o444)).unwrap();
        }
        let (_, got) = root::ensure(&store, digest, &r).unwrap();
        assert_eq!(
            matches!(got, root::Got::Built(_)),
            rebuilt,
            "{what}: {got:?}"
        );
        assert!(
            root::check(&p, "n").is_ok(),
            "{what}: the disk after the run"
        );
    }
    let left: Vec<_> = std::fs::read_dir(p.parent().unwrap())
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains("partial"))
        .collect();
    assert!(left.is_empty(), "{left:?}");
    let _ = std::fs::remove_dir_all(&d);
}

/// The choice of the root: the default takes the disk where the guest can
/// have it, a variable selects the initramfs, and each other value or an
/// asked disk that the guest cannot have refuses by name.
#[test]
fn the_root_of_the_guest_is_the_disk_where_it_can_be() {
    use super::super::arch::Arch;
    type Want = Result<bool, &'static str>;
    let g = |arch, host| super::Guest { arch, host };
    let x86 = g(Arch::Amd64, Arch::Amd64);
    let arm = g(Arch::Arm64, Arch::Arm64);
    let arm_on_x86 = g(Arch::Arm64, Arch::Amd64);
    let x86_on_arm = g(Arch::Amd64, Arch::Arm64);
    let rv = g(Arch::Riscv64, Arch::Riscv64);
    // (the variable, the guest and its host, the drivers of the disk,
    // --podvm-engine)
    let no =
        Some("the kernel of this guest brings no ext4, virtio disk and overlay module of podvm");
    type Case<'a> = (Option<&'a str>, super::Guest, Option<&'a str>, bool, Want);
    let cases: [Case; 15] = [
        (None, x86, None, false, Ok(true)),
        (None, arm, None, false, Ok(true)),
        (None, arm_on_x86, None, false, Ok(false)),
        (None, x86_on_arm, None, false, Ok(false)),
        (None, rv, None, false, Ok(false)),
        (None, x86, no, false, Ok(false)),
        (None, arm, no, false, Ok(false)),
        (None, x86, None, true, Ok(false)),
        (Some("initramfs"), x86, None, false, Ok(false)),
        (Some("disk"), x86, None, false, Ok(true)),
        (Some("disk"), arm, None, true, Ok(true)),
        (
            Some("disk"),
            arm_on_x86,
            None,
            false,
            Err("linux/arm64 on a linux/amd64 host, and podvm has no binary"),
        ),
        (
            Some("disk"),
            rv,
            None,
            false,
            Err("takes no virtio-pci disk"),
        ),
        (
            Some("disk"),
            arm,
            no,
            false,
            Err("the kernel of this guest brings no ext4"),
        ),
        (
            Some("ram"),
            x86,
            None,
            false,
            Err("the values are disk and initramfs"),
        ),
    ];
    for (var, guest, drivers, engine, want) in cases {
        match (super::root_choice(var, guest, drivers, engine), want) {
            (Ok(got), Ok(w)) => assert_eq!(got, w, "{var:?} {guest:?} {drivers:?}"),
            (Err(got), Err(w)) => assert!(got.contains(w) && got.contains("T-1994"), "{got}"),
            (got, w) => panic!("{var:?} {guest:?} {drivers:?}: want {w:?}, got {got:?}"),
        }
    }
    let mut argv: Vec<String> = ["-append", "console=ttyS0 rdinit=/podvm-init", "-m"]
        .map(String::from)
        .to_vec();
    root::with_init(
        &mut argv,
        &["virtio_blk".into(), "ext4".into()],
        true,
        None,
        "abc",
    );
    assert_eq!(
        argv[1],
        "console=ttyS0 rdinit=/podvm/podvm -- guest-root --load virtio_blk,ext4 --disk abc"
    );
}

/// TODO/machine.md T-1999, PodUtils/podvm#753: a capability that the
/// extraction set on the tree in a user namespace is v3 with the host uid
/// of that namespace's root; the guest's kernel ignores it, so podvm's
/// walk (`disk::walk`, the walk of `pod_guest`) gives it to the disk as
/// v2. A value of the sidecar is the image's own and stays byte for byte.
/// One rule for each case: the value on the disk for (the value of the
/// tree, the value of the sidecar), for a file and for a hard link of two
/// names. The tree takes a v3 value only with CAP_SETFCAP: a host that
/// refuses it runs the cases of the sidecar only, and says so.
#[test]
fn a_capability_of_the_tree_goes_to_the_disk_as_v2_and_one_of_the_image_stays() {
    use std::os::unix::ffi::OsStrExt;
    const NAME: &str = "security.capability";
    // v3, cap_net_raw effective and permitted, root id 1000 and 0.
    let v3 = unhex("0x0100000300200000000000000000000000000000e8030000");
    let v3_root0 = unhex("0x010000030020000000000000000000000000000000000000");
    let v2 = unhex(CAP);
    // (file, value of the tree, value of the sidecar, value on the disk)
    type Case<'a> = (
        &'a str,
        Option<&'a [u8]>,
        Option<&'a [u8]>,
        Option<&'a [u8]>,
    );
    let cases: [Case; 6] = [
        ("v3-of-the-tree", Some(&v3), None, Some(&v2)),
        ("v3-of-root-0-of-the-tree", Some(&v3_root0), None, Some(&v2)),
        ("v2-of-the-tree", Some(&v2), None, Some(&v2)),
        ("v3-of-the-sidecar", Some(&v3), Some(&v3), Some(&v3)),
        ("v2-of-the-sidecar", None, Some(&v2), Some(&v2)),
        ("no-capability", None, None, None),
    ];
    let d = scratch("capability");
    let r = d.join("rootfs");
    std::fs::create_dir_all(r.join("bin")).unwrap();
    let mut side = String::new();
    let mut tree_refused = None;
    for (file, tree_value, side_value, _) in cases {
        let path = r.join("bin").join(file);
        std::fs::write(&path, file).unwrap();
        // The second name of a hard link: the walk gives it the node of
        // the first name.
        std::fs::hard_link(&path, r.join("bin").join(format!("{file}.link"))).unwrap();
        if let Some(v) = tree_value {
            let c = std::ffi::CString::new(path.as_os_str().as_bytes()).unwrap();
            let n = std::ffi::CString::new(NAME).unwrap();
            // SAFETY: NUL-ended strings and a slice of this frame.
            let rc = unsafe { lsetxattr(c.as_ptr(), n.as_ptr(), v.as_ptr(), v.len(), 0) };
            if rc != 0 {
                tree_refused = Some(std::io::Error::last_os_error());
            }
        }
        if let Some(v) = side_value {
            let hex: String = v.iter().map(|b| format!("{b:02x}")).collect();
            side.push_str(&format!(
                r#"{{"path":"bin/{file}","uid":0,"gid":0,"mode":"0755","xattrs":[{{"name":"{NAME}","value":"0x{hex}"}}]}}"#
            ));
            side.push('\n');
        }
    }
    std::fs::write(d.join(".meta.jsonl"), side).unwrap();
    let t = super::walk(&r).unwrap();
    if let Some(e) = &tree_refused {
        eprintln!(
            "T-1999: the host refused a {NAME} on the tree ({e}): the cases of the sidecar only"
        );
    }
    for (file, tree_value, _, want) in cases {
        if tree_value.is_some() && tree_refused.is_some() {
            continue;
        }
        for rel in [format!("bin/{file}"), format!("bin/{file}.link")] {
            let got = node(&t, &rel)
                .xattrs
                .iter()
                .find(|(n, _)| n == NAME)
                .map(|(_, v)| v.as_slice());
            assert_eq!(got, want, "{rel}");
        }
    }
    let _ = std::fs::remove_dir_all(&d);
}
