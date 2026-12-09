use super::*;

/// T-2100 (OR-B41-09) and PodUtils/podvm#744: a manifest that names one
/// layer blob twice keeps the blob once, and the record of its load counts
/// it once (`Manifest::stored_bytes` of podcrates `v0.91.0`): `.Size` is the
/// bytes of the store, as docker counts them.
#[test]
fn a_layer_named_twice_counts_once_in_the_size() {
    let _serialised = STORE_TESTS.lock().unwrap_or_else(|e| e.into_inner());
    let a = scratch("twice-a");
    let layer = b"layer-named-twice";
    let config = br#"{"architecture":"amd64","os":"linux"}"#;
    let dl = Digest::of(layer);
    let dc = Digest::of(config);
    let one = format!(
        r#"{{"mediaType":"application/vnd.oci.image.layer.v1.tar","digest":"{dl}","size":{}}}"#,
        layer.len()
    );
    let manifest = format!(
        r#"{{"schemaVersion":2,"mediaType":"application/vnd.oci.image.manifest.v1+json","config":{{"mediaType":"application/vnd.oci.image.config.v1+json","digest":"{dc}","size":{}}},"layers":[{one},{one}]}}"#,
        config.len(),
    );
    let dm = Digest::of(manifest.as_bytes());
    a.put_bytes(layer, &dl, "layer").unwrap();
    a.put_bytes(config, &dc, "config").unwrap();
    a.put_bytes(manifest.as_bytes(), &dm, "manifest").unwrap();
    let once = (layer.len() + config.len()) as u64;
    a.put_record(Record {
        repository: "docker.io/library/twice-test".into(),
        tag: Some("v1".into()),
        digest: dm.to_string(),
        digest_media_type: crate::oci::MEDIA_OCI_MANIFEST.into(),
        manifest_digest: dm.to_string(),
        config_digest: dc.to_string(),
        platform: "linux/amd64".into(),
        layers: vec![dl.to_string(), dl.to_string()],
        stored_bytes: once,
        unpacked_bytes: None,
        architecture: "amd64".into(),
        os: "linux".into(),
        created: None,
        pulled_at: clock::now(),
    })
    .unwrap();
    let tarball = std::env::temp_dir().join(format!("podvm-twice-{}.tar", std::process::id()));
    let mut f = std::fs::File::create(&tarball).unwrap();
    crate::layout::save(&a, "twice-test:v1", &mut f).unwrap();
    drop(f);
    let b = scratch("twice-b");
    let loaded = crate::layout::load(&b, &tarball, &tarball).unwrap();
    assert_eq!(loaded.layers, vec![dl.to_string(), dl.to_string()]);
    assert_eq!(loaded.stored_bytes, once, "the layer counts once");
    let found = b.find_one("twice-test:v1").unwrap();
    assert_eq!(found.stored_bytes, once);
    let _ = std::fs::remove_dir_all(a.root());
    let _ = std::fs::remove_dir_all(b.root());
    let _ = std::fs::remove_file(&tarball);
}
