//! The image record of a container (TODO/enter.md T-2118): the record of
//! its manifest digest, not the record that its reference names on this
//! machine. A store can hold one record of a tag for each platform: a
//! container of a foreign image whose tag has more than one platform in
//! the store, and none of this machine, was refused at `start` ("names 6
//! images in this store"), and with a record of this machine in the store
//! the launcher took the lock of that other image.

/// The record of `c`: the one with its manifest digest among the records
/// of its reference, else the one record of the reference.
pub fn record_of(
    s: &podvm_image::Store,
    c: &podvm_supervise::table::Container,
) -> podvm_image::Result<podvm_image::Record> {
    let own = s.find(&c.image).ok().and_then(|all| {
        all.into_iter()
            .find(|r| r.manifest_digest == c.manifest_digest)
    });
    match own {
        Some(r) => Ok(r),
        None => s.find_one(&c.image),
    }
}
