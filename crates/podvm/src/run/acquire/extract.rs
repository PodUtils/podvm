//! The extracted tree of a record and its config, for `run`, `create`,
//! `exec` and `cp` (moved from `acquire.rs`, TODO/gate.md T-1674).

use std::io::Write;

/// Ensure the record is extracted, holding nothing: the caller holds the
/// image lock across the check and the extract (T-0204), because the
/// rootfs below must not be deleted between them. Shared by `run`'s
/// prepare and `cp`'s image addressing (TODO/cli.md T-1323): one path
/// for "the extracted rootfs in the store".
pub(crate) fn extract_now(
    verb: &str,
    store: &podvm_image::Store,
    record: &podvm_image::Record,
    loud: bool,
) -> std::result::Result<(), i32> {
    extract_lined(store, record, loud).map_err(|(line, code)| {
        eprintln!("podvm {verb}: {line}");
        code
    })
}

/// [`extract_now`], with the line of a failure given back, not printed
/// (TODO/machine.md T-2085: the incus tier prints it with its own prefix).
/// The lines of the layers and the warnings go to stderr as before.
pub(crate) fn extract_lined(
    store: &podvm_image::Store,
    record: &podvm_image::Record,
    loud: bool,
) -> std::result::Result<(), (String, i32)> {
    // ⛔ Every caller reads `is_extracted` before it calls this, and two of
    // them that read it together both extract the same tree. Measured
    // 2026-11-14: eight `podvm create` at once of a never-extracted image,
    // `v0.2.0-beta.16` created 12 of 48 containers over six rounds. The lock is
    // taken here, and the question is asked again under it, so the second
    // caller finds the tree of the first and does nothing.
    let _extracting = store
        .hold_extract(record)
        .map_err(|e| (e.to_string(), e.exit_code()))?;
    if podvm_extract::is_extracted(store, &record.manifest_digest) {
        return Ok(());
    }
    let d = podvm_image::digest::Digest::parse(&record.manifest_digest).map_err(|e| {
        let e = podvm_image::Error::from(e);
        (e.to_string(), e.exit_code())
    })?;
    let bytes = store
        .read_blob(&d)
        .map_err(|e| (e.to_string(), e.exit_code()))?;
    let manifest: podvm_image::oci::Manifest = serde_json::from_slice(&bytes).map_err(|e| {
        (
            format!("the manifest does not parse: {e}"),
            podvm_image::error::EXIT_RUNTIME_ERROR,
        )
    })?;
    // TODO/gate.md T-1852 (`img.load-run-quiet`): the line of each layer
    // is progress, which a quiet run does not print; `--verbose` prints it.
    // A failure and the warnings below print on each run.
    let mut layers: Vec<u8> = Vec::new();
    let done = podvm_extract::extract(store, &manifest, &record.manifest_digest, &mut layers);
    let mut err = std::io::stderr().lock();
    if loud || done.is_err() {
        let _ = err.write_all(&layers);
    }
    let done = done.map_err(|e| extract_failure(store, record, &manifest, &e))?;
    // TODO/probe.md T-1909: in the user namespace of a run, an id that the
    // map does not hold stays the caller's, as outside it; the sidecar
    // keeps the intended ids, and a quiet run says nothing.
    if !crate::userns::active() {
        crate::diagnose::report_dropped(&mut err, &done, &podvm_probe::identity::read(), false);
    }
    crate::diagnose::report_skipped(&mut err, &done); // TODO/image.md T-1883
    Ok(())
}

/// The line and the code of a failed extraction of `record`, for `run`,
/// `create` and `extract`. TODO/cli.md T-2263 (QA-B46-12): `pod_extract`
/// has removed the partial tree; its base directory goes too, and a layer
/// blob that is missing or damaged is named ([`damaged_layer`]).
pub(crate) fn extract_failure(
    store: &podvm_image::Store,
    record: &podvm_image::Record,
    manifest: &podvm_image::oci::Manifest,
    e: &podvm_extract::Error,
) -> (String, i32) {
    let _ = podvm_extract::remove_extracted(store, &record.manifest_digest);
    damaged_layer(store, record, manifest)
        .unwrap_or_else(|| (e.to_string(), podvm_image::error::EXIT_RUNTIME_ERROR))
}

/// TODO/cli.md T-2263 (QA-B46-12): the true line of a failed extraction
/// where a layer blob is missing or damaged. `pod_extract` hashes each
/// blob while it reads it, and finds a change that still inflates; a change
/// that breaks the compressed stream stops the read first, and its line
/// (`corrupt deflate stream`) did not name the blob. Only a failed
/// extraction hashes the layers again, so a good one costs nothing more.
/// The line is the line of `save` (the image, the blob, the expected and
/// the computed digest); the code is 125, as `run` gives for each failure
/// of the store before the payload starts.
fn damaged_layer(
    store: &podvm_image::Store,
    record: &podvm_image::Record,
    manifest: &podvm_image::oci::Manifest,
) -> Option<(String, i32)> {
    let layers: Vec<String> = manifest.layers.iter().map(|l| l.digest.clone()).collect();
    let bad = store.verify_blobs(&layers).ok()?.into_iter().next()?;
    let d = podvm_image::digest::Digest::parse(&bad.want).ok()?;
    let e = if bad.got == "absent" {
        podvm_image::Error::io(
            store.blob_path(&d).display().to_string(),
            std::io::Error::from(std::io::ErrorKind::NotFound),
        )
    } else {
        podvm_image::Error::DigestMismatch {
            what: format!("stored blob {}", store.blob_path(&d).display()),
            want: bad.want,
            got: bad.got,
        }
    };
    let (line, _) = crate::images::image_failure(&record.name(), &e);
    Some((line, podvm_image::error::EXIT_RUNTIME_ERROR))
}

/// The image's config blob.
///
/// ⚠ `pub(crate)` because `exec` reads the same blob for the same reason, and a
/// second copy of it is the copy that drifts: `docs/conventions/code.md`.
pub(crate) fn config_of(
    verb: &str,
    store: &podvm_image::Store,
    record: &podvm_image::Record,
) -> std::result::Result<podvm_image::oci::Config, i32> {
    let d = podvm_image::digest::Digest::parse(&record.config_digest).map_err(|e| {
        eprintln!("podvm {verb}: {e}");
        podvm_image::Error::from(e).exit_code()
    })?;
    let bytes = store.read_blob(&d).map_err(|e| {
        eprintln!("podvm {verb}: {e}");
        e.exit_code()
    })?;
    serde_json::from_slice(&bytes).map_err(|e| {
        eprintln!("podvm {verb}: the image config does not parse: {e}");
        podvm_image::error::EXIT_RUNTIME_ERROR
    })
}
