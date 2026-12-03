//! The containers that refuse `rmi` of a name (TODO/image.md T-1322).

/// The names of the containers that refuse the removal of the names
/// `records`, sorted and each once.
///
/// A created container takes no hold, so only its record sees the
/// reference, and docker's rule keys on any container, running or
/// stopped. PodUtils/podvm#548: a manifest that another record still
/// names stays, so a removal of this name is an untag, as docker's.
/// TODO/cli.md T-2183 (QA-B42-06): such an untag still refuses a name
/// that a container was made from: `start` finds its image by that name.
pub(super) fn referrers(
    store: &podvm_image::Store,
    records: &[podvm_image::Record],
) -> Result<Vec<String>, String> {
    let others = store.list().unwrap_or_default();
    let mut out: Vec<String> = Vec::new();
    for record in records {
        let named_elsewhere = others.iter().any(|o| {
            o.manifest_digest == record.manifest_digest
                && !records
                    .iter()
                    .any(|r| r.repository == o.repository && r.tag == o.tag)
        });
        let found = podvm_supervise::referencing(store, &record.manifest_digest)
            .map_err(|e| e.to_string())?;
        out.extend(
            found
                .iter()
                .filter(|c| !named_elsewhere || names_one_of(store, &c.image, records))
                .map(|c| c.name.clone()),
        );
    }
    out.sort();
    out.dedup();
    Ok(out)
}

/// Does the image name `image` of a container resolve only to names of
/// `records`, so that it resolves in nothing after their removal? An id
/// that another name keeps resolves.
fn names_one_of(store: &podvm_image::Store, image: &str, records: &[podvm_image::Record]) -> bool {
    store.find(image).is_ok_and(|found| {
        !found.is_empty()
            && found.iter().all(|f| {
                records
                    .iter()
                    .any(|r| r.repository == f.repository && r.tag == f.tag)
            })
    })
}
