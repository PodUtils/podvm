use super::*;

/// TODO/cli.md T-2260 (QA-B44-08): a removal prints each name that it
/// untags once, as docker does, and each record of the name goes. One
/// table: (the records of the store, the reference, the names untagged, the
/// records that stay).
#[test]
fn a_removal_untags_each_name_once() {
    let _serialised = STORE_TESTS.lock().unwrap_or_else(|e| e.into_inner());
    // Two platforms of one tag: the same name, two manifests and configs.
    let arm = |mut r: Record| {
        r.platform = "linux/arm64/v8".into();
        r.architecture = "arm64".into();
        r.manifest_digest = Digest::of(b"arm manifest").to_string();
        r.config_digest = Digest::of(b"arm config").to_string();
        r
    };
    let alpine = || record("docker.io/library/alpine", Some("3.20"), 41);
    let busybox = || record("docker.io/library/busybox", Some("1.36"), 42);
    type Row = (
        &'static str,
        Vec<Record>,
        &'static str,
        &'static [&'static str],
        usize,
    );
    let rows: Vec<Row> = vec![
        (
            "one platform",
            vec![alpine()],
            "alpine:3.20",
            &["alpine:3.20"],
            0,
        ),
        (
            "two platforms of one tag",
            vec![alpine(), arm(alpine())],
            "alpine:3.20",
            &["alpine:3.20"],
            0,
        ),
        (
            "two platforms and another image",
            vec![alpine(), arm(alpine()), busybox()],
            "alpine:3.20",
            &["alpine:3.20"],
            1,
        ),
    ];
    for (i, (what, records, want, untagged, left)) in rows.into_iter().enumerate() {
        let s = scratch(&format!("untagonce{i}"));
        let count = records.len();
        for r in records {
            s.put_record(r).unwrap();
        }
        assert_eq!(s.list().unwrap().len(), count, "{what}: the records");
        let done = s.remove(want).unwrap();
        assert_eq!(done.untagged, untagged, "{what}");
        assert_eq!(s.list().unwrap().len(), left, "{what}");
        let _ = std::fs::remove_dir_all(s.root());
    }
}
