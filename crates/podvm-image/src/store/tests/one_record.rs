use super::*;

use super::super::record_keys::normal_platform;

/// TODO/cli.md T-2263 (QA-B46-05): the words of one platform have one
/// normal form, and two platforms keep two.
#[test]
fn each_spelling_of_a_platform_has_one_normal_form() {
    // (the text, its normal form)
    let rows = [
        ("linux/arm64", "linux/arm64/v8"),
        ("linux/arm64/v8", "linux/arm64/v8"),
        ("linux/aarch64", "linux/arm64/v8"),
        ("linux/amd64", "linux/amd64"),
        ("linux/x86_64", "linux/amd64"),
        ("linux/arm/v7", "linux/arm/v7"),
        ("linux/arm/v6", "linux/arm/v6"),
        // podvm does not guess the variant of an `arm`.
        ("linux/arm", "linux/arm"),
        ("linux/riscv64", "linux/riscv64"),
        // Text that does not parse stays as it is.
        ("a/b/c/d", "a/b/c/d"),
    ];
    for (text, want) in rows {
        assert_eq!(normal_platform(text), want, "{text}");
    }
}

/// TODO/cli.md T-2263 (QA-B46-05): one name of one image is one record,
/// whatever the order of the writers and the words of the platform. A
/// pull records the digest of the index and its platform; a load records
/// the digest of the manifest and the platform of the config. Two
/// platforms stay two records. One table: (the case, the first record,
/// the second, the records that `list` gives, the platform and the
/// digest of the record of the second).
#[test]
fn one_image_under_one_name_is_one_record() {
    let _serialised = STORE_TESTS.lock().unwrap_or_else(|e| e.into_inner());
    let base = || record("docker.io/library/alpine", Some("3.20"), 46);
    let pulled = |platform: &str| {
        let mut r = base();
        r.platform = platform.into();
        r
    };
    // The load of the same manifest: no index, the digest is the manifest.
    let loaded = |platform: &str| {
        let mut r = pulled(platform);
        r.digest = r.manifest_digest.clone();
        r.digest_media_type = oci::MEDIA_OCI_MANIFEST.into();
        r
    };
    let other = |platform: &str, seed: u8| {
        let mut r = pulled(platform);
        r.manifest_digest = Digest::of(&[9, seed]).to_string();
        r.config_digest = Digest::of(&[8, seed]).to_string();
        r
    };
    let index = base().digest;
    type Row = (&'static str, Record, Record, usize, &'static str, String);
    let rows: Vec<Row> = vec![
        (
            "a pull, then a load of the same image (QA-B46-05)",
            pulled("linux/arm64/v8"),
            loaded("linux/arm64"),
            1,
            "linux/arm64/v8",
            index.clone(),
        ),
        (
            "a load, then a pull of the same image",
            loaded("linux/arm64"),
            pulled("linux/arm64/v8"),
            1,
            "linux/arm64/v8",
            index.clone(),
        ),
        (
            "aarch64 and arm64",
            pulled("linux/aarch64"),
            pulled("linux/arm64"),
            1,
            "linux/arm64/v8",
            index.clone(),
        ),
        (
            "an arm/v7 pull and a load whose config has no variant",
            pulled("linux/arm/v7"),
            loaded("linux/arm"),
            1,
            "linux/arm/v7",
            index.clone(),
        ),
        (
            "arm/v6 and arm/v7 are two platforms",
            other("linux/arm/v6", 1),
            other("linux/arm/v7", 2),
            2,
            "linux/arm/v7",
            index.clone(),
        ),
        (
            "amd64 and arm64 are two platforms",
            other("linux/amd64", 3),
            other("linux/arm64", 4),
            2,
            "linux/arm64/v8",
            index.clone(),
        ),
    ];
    for (i, (what, first, second, count, platform, digest)) in rows.into_iter().enumerate() {
        let s = scratch(&format!("onerecord{i}"));
        let want_manifest = second.manifest_digest.clone();
        s.put_record(first).unwrap();
        s.put_record(second).unwrap();
        let all = s.list().unwrap();
        assert_eq!(all.len(), count, "{what}: {all:?}");
        assert_eq!(
            s.read_index().unwrap().images.len(),
            count,
            "{what}: the index"
        );
        let r = all
            .iter()
            .find(|r| r.manifest_digest == want_manifest)
            .expect("the record of the second write");
        assert_eq!(r.platform, platform, "{what}");
        assert_eq!(r.digest, digest, "{what}");
        let _ = std::fs::remove_dir_all(s.root());
    }
}

/// TODO/cli.md T-2263 (QA-B46-05): a store of an older podvm holds the
/// image twice (`linux/arm64/v8` from a pull, `linux/arm64` from a load).
/// `list` gives it once, a reference by its tag finds one, and its removal
/// takes both records out of the index.
#[test]
fn a_duplicate_of_an_older_store_reads_once_and_goes_whole() {
    let _serialised = STORE_TESTS.lock().unwrap_or_else(|e| e.into_inner());
    let s = scratch("onerecordold");
    let mut pulled = record("docker.io/library/alpine", Some("3.20"), 47);
    pulled.platform = "linux/arm64/v8".into();
    let mut loaded = pulled.clone();
    loaded.platform = "linux/arm64".into();
    loaded.digest = loaded.manifest_digest.clone();
    s.put_record(pulled).unwrap();
    // The write of the older podvm: the index as it was, with no rule.
    let mut index = s.read_index().unwrap();
    index.images.push(loaded);
    s.write_index(&index).unwrap();
    assert_eq!(s.read_index().unwrap().images.len(), 2);
    assert_eq!(s.list().unwrap().len(), 1, "images shows it once");
    assert_eq!(s.find("alpine:3.20").unwrap().len(), 1);
    s.remove("alpine:3.20").unwrap();
    assert!(s.read_index().unwrap().images.is_empty(), "both records go");
    let _ = std::fs::remove_dir_all(s.root());
}
