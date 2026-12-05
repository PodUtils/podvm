//! The config blob of an image: its check against its digest for
//! `inspect` and `images`, and the fields that `pod_oci::spec::RunConfig`
//! does not keep (TODO/cli.md T-2261).

use super::*;

/// TODO/cli.md T-2261 (QA-B45-09): the bytes of the config blob of `r`,
/// checked against the digest that the record names. An error where the
/// digest does not parse, the file is gone or its bytes do not match.
pub(super) fn config_blob(store: &Store, r: &Record) -> std::result::Result<Vec<u8>, Error> {
    let d = podvm_image::digest::Digest::parse(&r.config_digest).map_err(Error::from)?;
    store.read_blob(&d)
}

/// TODO/cli.md T-2261 (QA-B45-09): the digest of the config blob of `r`
/// where its file is there and its bytes do not match the digest. A stat
/// and the hash of a few KB, never a layer: `images` marks the record on
/// stderr as it marks a missing blob (`missing_blobs`).
pub(super) fn wrong_config(store: &Store, r: &Record) -> Option<String> {
    let d = podvm_image::digest::Digest::parse(&r.config_digest).ok()?;
    if !store.blob_path(&d).exists() {
        return None; // `missing_blobs` names it.
    }
    match store.read_blob(&d) {
        Err(Error::DigestMismatch { .. }) => Some(r.config_digest.clone()),
        _ => None,
    }
}

/// TODO/cli.md T-2261 (QA-B45-09): the stderr mark of `images` for a
/// config blob with other bytes than its digest, beside the mark of a
/// missing blob (T-1419).
pub(super) fn mark_wrong_config(store: &Store, r: &Record) {
    if let Some(config) = wrong_config(store, r) {
        eprintln!(
            "podvm images: {}: its config blob {config} in the store at {} \
             does not match its digest. `podvm verify {}` reports it; \
             re-fetch with --pull always (TODO/image.md T-1419)",
            r.name(),
            store.root().display(),
            r.name(),
        );
    }
}

/// TODO/cli.md T-2261 (QA-B45-13): the value of `key` in the `config`
/// object of the image's config, where it has the JSON type `kind` gives;
/// null where the image omits it, as docker's document omits it.
pub(super) fn declared(
    store: &Store,
    r: &Record,
    key: &str,
    kind: fn(&serde_json::Value) -> bool,
) -> serde_json::Value {
    let Ok(d) = podvm_image::digest::Digest::parse(&r.config_digest) else {
        return serde_json::Value::Null;
    };
    let Ok(bytes) = store.read_blob(&d) else {
        return serde_json::Value::Null;
    };
    let Ok(v) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return serde_json::Value::Null;
    };
    v.get("config")
        .and_then(|c| c.get(key))
        .filter(|x| kind(x))
        .cloned()
        .unwrap_or(serde_json::Value::Null)
}
