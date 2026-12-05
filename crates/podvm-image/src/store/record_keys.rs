//! The identity of a record and the rules that select records by it, out
//! of `records.rs` for the limit of 500 lines of a source file
//! (TODO/gate.md T-1674).

use super::Record;

/// Do `a` and `b` name one record of the index? TODO/cli.md T-2261
/// (QA-B45-03): the platform and its manifest are part of the identity.
/// Two platforms of one tag have one repository, one tag and one digest
/// (the digest of the index), and a removal of one platform keyed by
/// those three removed the record of the other platform too.
///
/// TODO/cli.md T-2263 (QA-B46-05): one name of one image is one record.
/// A pull records the digest of the index and the platform of the index
/// (`linux/arm64/v8`); a load of the same image records the digest of the
/// manifest and the platform of the config (`linux/arm64`). The rule is
/// the key of [`super::Store::put_record`]: the repository, the tag, the
/// digest where there is no tag, and the platform in its normal form
/// ([`normal_platform`]) or the manifest (a manifest is of one platform).
pub(crate) fn same_record(a: &Record, b: &Record) -> bool {
    a.repository == b.repository
        && a.tag == b.tag
        && (a.tag.is_some() || a.digest == b.digest)
        && (a.manifest_digest == b.manifest_digest
            || normal_platform(&a.platform) == normal_platform(&b.platform))
}

/// The normal form of a platform of a record. TODO/cli.md T-2263
/// (QA-B46-05): `pod_oci::platform::Platform::parse` gives the words of
/// the architecture (`aarch64` is `arm64`), and `arm64` with no variant is
/// `arm64/v8`, as the OCI image index specification gives it. An `arm`
/// with no variant stays with none: `v6` and `v7` are two platforms, and
/// podvm does not guess one. Text that does not parse stays as it is.
pub(crate) fn normal_platform(s: &str) -> String {
    match crate::platform::Platform::parse(s) {
        Ok(mut p) => {
            if p.variant.as_deref().is_some_and(str::is_empty) {
                p.variant = None;
            }
            if p.arch == "arm64" && p.variant.is_none() {
                p.variant = Some("v8".to_string());
            }
            p.to_string()
        }
        Err(_) => s.to_string(),
    }
}

/// The records of `all` with each platform in its normal form and each
/// record once (TODO/cli.md T-2263, QA-B46-05). A store of an older podvm
/// can hold one image under one name twice (`linux/arm64` and
/// `linux/arm64/v8`); the first of `all` stays, so the caller orders it.
/// The index is not changed here: a removal takes each such record by
/// [`same_record`], and the next write of the name replaces both.
pub(crate) fn once_each(all: Vec<Record>) -> Vec<Record> {
    let mut out: Vec<Record> = Vec::with_capacity(all.len());
    for mut r in all {
        r.platform = normal_platform(&r.platform);
        if !out.iter().any(|o| same_record(o, &r)) {
            out.push(r);
        }
    }
    out
}

/// The names that a removal untags, each one once, in the order of the
/// records. TODO/cli.md T-2260 (QA-B44-08): two platforms of one tag are two
/// records with one name, and docker prints one `Untagged:` line for each
/// name that it removes, not one for each record. TODO/cli.md T-2261
/// (QA-B45-03): a name that a record in `kept` still holds (the other
/// platform of the tag) is not untagged, and gets no line.
pub(crate) fn untagged_names(doomed: &[Record], kept: &[Record]) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    for r in doomed {
        let name = r.name();
        let held = kept
            .iter()
            .any(|k| k.repository == r.repository && k.tag == r.tag && k.tag.is_some());
        if !held && !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// PodUtils/podrunner#104: a pull by tag and a pull by digest of one
/// manifest give two records of one image, and a reference by the digest
/// finds both. They are one image, not an ambiguity: keep one record for
/// each manifest and platform, the one with no tag first (it is the record
/// of the digest reference), then the least tag. The choice is by content,
/// never by position.
pub(crate) fn one_per_manifest(mut hits: Vec<Record>) -> Vec<Record> {
    hits.sort_by(|a, b| {
        (&a.manifest_digest, &a.platform, a.tag.is_some(), &a.tag).cmp(&(
            &b.manifest_digest,
            &b.platform,
            b.tag.is_some(),
            &b.tag,
        ))
    });
    hits.dedup_by(|b, a| {
        a.manifest_digest == b.manifest_digest
            && normal_platform(&a.platform) == normal_platform(&b.platform)
    });
    hits
}

/// PodUtils/podvm#528, #544: a record of the platform `recorded` serves a
/// request of `want`: the same text, or the same OS and architecture where
/// one side names no variant.
pub(crate) fn fits(want: &crate::platform::Platform, recorded: &str) -> bool {
    recorded == want.to_string()
        || crate::platform::Platform::parse(recorded)
            .is_ok_and(|p| want.matches(&p.os, &p.arch, p.variant.as_deref()))
}
