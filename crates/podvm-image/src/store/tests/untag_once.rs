use super::*;

/// TODO/cli.md T-2260 (QA-B44-08): a removal prints each name that it
/// untags once, as docker does, and each record of the name goes.
/// TODO/cli.md T-2261 (QA-B45-03): an image ID removes the record of that
/// ID only, and each blob that no remaining record reaches goes at once.
/// One table: (the records of the store, the reference, the names
/// untagged, the records that stay).
/// The references of the rows that the records give.
const ARM_CONFIG: &str = "(the config of the arm64 record)";
const AMD_CONFIG: &str = "(the config of the amd64 record)";
const INDEX_REF: &str = "(the digest of the index)";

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
        // TODO/cli.md T-2261 (QA-B45-03): the image ID of one platform
        // removes that record only; the tag stays on the other platform,
        // so no name is untagged.
        (
            "the ID of the arm64 record of a tag of two platforms",
            vec![alpine(), arm(alpine())],
            ARM_CONFIG,
            &[],
            1,
        ),
        (
            "the ID of the amd64 record of a tag of two platforms",
            vec![alpine(), arm(alpine())],
            AMD_CONFIG,
            &[],
            1,
        ),
        // The digest of the index names each platform of the tag.
        (
            "the digest of the index of a tag of two platforms",
            vec![alpine(), arm(alpine())],
            INDEX_REF,
            &["alpine:3.20"],
            0,
        ),
    ];
    for (i, (what, records, want, untagged, left)) in rows.into_iter().enumerate() {
        let s = scratch(&format!("untagonce{i}"));
        let count = records.len();
        for r in records {
            s.put_record(r).unwrap();
        }
        assert_eq!(s.list().unwrap().len(), count, "{what}: the records");
        let before = s.list().unwrap();
        let want = match want {
            ARM_CONFIG => arm(alpine()).config_digest,
            AMD_CONFIG => alpine().config_digest,
            INDEX_REF => format!("alpine@{}", alpine().digest),
            other => other.to_string(),
        };
        let done = s.remove(&want).unwrap();
        assert_eq!(done.untagged, untagged, "{what}");
        let after = s.list().unwrap();
        assert_eq!(after.len(), left, "{what}");
        // TODO/cli.md T-2261 (QA-B45-03): the rule of the manual. Each blob
        // of a removed record that no remaining record reaches is deleted
        // at once, and no blob of a remaining record is deleted.
        let reached: Vec<&str> = after.iter().flat_map(|r| r.blobs()).collect();
        let mut owed: Vec<String> = before
            .iter()
            .filter(|r| {
                !after
                    .iter()
                    .any(|a| super::super::record_keys::same_record(a, r))
            })
            .flat_map(|r| r.blobs())
            .filter(|b| !reached.contains(b))
            .map(str::to_string)
            .collect();
        owed.sort();
        owed.dedup();
        let mut deleted = done.deleted.clone();
        deleted.sort();
        assert_eq!(deleted, owed, "{what}: the deleted blobs");
        let _ = std::fs::remove_dir_all(s.root());
    }
}
