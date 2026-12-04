use super::*;

/// T-2108: one rule for each mount of the plan: a point for each volume
/// and each `--tmpfs` out of `/tmp`, a file for a volume of a file, and
/// none for a source that cannot be read.
#[test]
fn read_only_points_of_each_mount() {
    let vol = |host: &str, guest: &str| VolumeBind {
        host: host.to_string(),
        guest: guest.to_string(),
        read_only: false,
        host_base: None,
        overlay: None,
    };
    let tmp = |guest: &str| TmpfsMount {
        guest: guest.to_string(),
        bytes: std::num::NonZeroU64::new(1 << 20).unwrap(),
        mode: None,
    };
    let is_dir = |h: &str| match h {
        "/d" => Some(true),
        "/f" => Some(false),
        _ => None,
    };
    let d = |g: &str| Point::Dir(g.to_string());
    let f = |g: &str| Point::File(g.to_string());
    let rows: Vec<(Vec<VolumeBind>, Vec<TmpfsMount>, Vec<Point>)> = vec![
        (vec![], vec![], vec![]),
        (vec![vol("/d", "/data")], vec![], vec![d("/data")]),
        (vec![vol("/f", "/etc/conf")], vec![], vec![f("/etc/conf")]),
        (vec![vol("/gone", "/x")], vec![], vec![]),
        (vec![vol("/d", "/tmp/v"), vol("/d", "/tmp")], vec![], vec![]),
        (vec![vol("/d", "/tmpx")], vec![], vec![d("/tmpx")]),
        (
            vec![],
            vec![tmp("/w"), tmp("/tmp"), tmp("/tmp/s/")],
            vec![d("/w")],
        ),
        (
            vec![vol("/f", "/a")],
            vec![tmp("/run")],
            vec![f("/a"), d("/run")],
        ),
    ];
    for (v, t, want) in rows {
        assert_eq!(points(&v, &t, is_dir), want, "{v:?} {t:?}");
    }
}

/// T-2108: the variable of the record asks for the read-only root with
/// the value 1 only, and leaves the environment of the payload.
#[test]
fn read_only_variable_of_the_record() {
    let rows: [(&[&str], bool); 5] = [
        (&["PODVM_RO_ROOT=1", "A=1"], true),
        (&["PODVM_RO_ROOT=0", "A=1"], false),
        (&["PODVM_RO_ROOTX=1"], false),
        (&["A=PODVM_RO_ROOT=1"], false),
        (&[], false),
    ];
    for (env, want) in rows {
        let mut e: Vec<String> = env.iter().map(|s| s.to_string()).collect();
        assert_eq!(take(&mut e), want, "{env:?}");
        assert!(!e.iter().any(|x| x.starts_with("PODVM_RO_ROOT=")), "{e:?}");
    }
}

/// TODO/cli.md T-2250 (QA-B43-10): each device of pod-enter that the host
/// has and `/dev` of the tree lacks gets an empty file for its bind; a
/// name of the image (a file, a link) stays as it is.
#[test]
fn read_only_dev_takes_a_point_for_each_missing_device() {
    let root = std::env::temp_dir().join(format!("podvm-ro-dev-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("dev")).unwrap();
    std::fs::write(root.join("dev/null"), b"image").unwrap();
    std::os::unix::fs::symlink("/elsewhere", root.join("dev/zero")).unwrap();
    let dev = point(&root, "/dev").unwrap();
    device_points(dev.0, |n| n != "random").unwrap();
    for name in pod_enter::DEVICES {
        let m = std::fs::symlink_metadata(root.join("dev").join(name));
        let got = match &m {
            Ok(m) if m.file_type().is_symlink() => "link",
            Ok(m) if m.len() > 0 => "image",
            Ok(_) => "point",
            Err(_) => "none",
        };
        let want = match name {
            "null" => "image",
            "zero" => "link",
            "random" => "none",
            _ => "point",
        };
        assert_eq!(got, want, "/dev/{name}");
    }
    drop(dev);
    let _ = std::fs::remove_dir_all(&root);
}
