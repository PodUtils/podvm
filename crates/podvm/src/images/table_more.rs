//! TODO/image.md T-1840: the parts of `images` and `inspect` that tell
//! records apart: the filter of a positional with no tag, the PLATFORM
//! column, and `.Config.Labels`. TODO/image.md T-1940 (#476): the rows of
//! Windows.

use podvm_image::{Record, Reference, Store};

/// `podvm images REPOSITORY` with no tag and no digest lists each record
/// of that repository, as docker reads the argument; None for a
/// positional with a tag or a digest, which names records itself.
pub(super) fn repository_filter(
    store: &Store,
    want: &str,
) -> Option<podvm_image::Result<Vec<Record>>> {
    let last = want.rsplit('/').next().unwrap_or(want);
    if last.contains(':') || want.contains('@') {
        return None;
    }
    let repo = match Reference::parse(want) {
        Ok(r) => r.canonical_repository(),
        Err(e) => return Some(Err(e.into())),
    };
    Some(
        store
            .list()
            .map(|all| all.into_iter().filter(|r| r.repository == repo).collect()),
    )
}

/// True where one reference has more than one record (one for each
/// platform): the table then needs a PLATFORM column to tell the rows
/// apart.
pub(super) fn needs_platform(records: &[Record]) -> bool {
    records.iter().enumerate().any(|(i, r)| {
        records[..i]
            .iter()
            .any(|o| o.repository == r.repository && o.tag == r.tag)
    })
}

/// `.Config.Labels` of the image's config: an object, or null where the
/// config has none.
pub(super) fn labels_json(store: &Store, r: &Record) -> serde_json::Value {
    let labels = super::list::labels_of(store, r);
    if labels.is_empty() {
        return serde_json::Value::Null;
    }
    let map: serde_json::Map<String, serde_json::Value> = labels
        .iter()
        .map(|kv| {
            let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
            (k.to_string(), serde_json::Value::from(v))
        })
        .collect();
    serde_json::Value::Object(map)
}

/// TODO/machine.md T-1861: the fields of `podvm images` (the names of
/// `IMAGE_FIELDS`) for each Windows name that the store holds: `windows`,
/// the name, the pin as the IMAGE ID and the digest, `-` for each time and
/// for the platform (a catalog entry names none), the bytes of its files,
/// and the directory of the catalog. TODO/image.md T-1940 (#476): the table,
/// `--format` and `-q` read the same fields.
fn windows_fields(no_trunc: bool) -> Vec<Vec<(&'static str, String)>> {
    podvm_windows::catalog::CATALOG
        .iter()
        .filter_map(|e| {
            let files = crate::windows::pull::files_of(e);
            if files.is_empty() {
                return None;
            }
            let bytes: u64 = files
                .iter()
                .filter_map(|p| std::fs::metadata(p).ok())
                .map(|m| m.len())
                .sum();
            let digest = format!("sha256:{}", e.sha256);
            let id = if no_trunc {
                digest.clone()
            } else {
                e.sha256[..12].to_string()
            };
            let store = podvm_windows::catalog::store_dir().display().to_string();
            Some(vec![
                ("Repository", "windows".to_string()),
                ("Tag", e.name.to_string()),
                ("ID", id),
                ("Digest", digest),
                ("CreatedSince", "-".to_string()),
                ("CreatedAt", "-".to_string()),
                ("Size", podvm_image::space::mib(bytes)),
                ("Platform", "-".to_string()),
                ("Store", store),
            ])
        })
        .collect()
}

/// TODO/image.md T-1940 (#476): does the operand of `podvm images` name the
/// Windows row of `name`? `windows` names each row; `windows:NAME` (or an
/// alias of the name) names its row. Each other operand names none.
pub(super) fn operand_names(operand: &str, name: &str) -> bool {
    if operand == "windows" {
        return true;
    }
    podvm_windows::catalog::name_of(operand)
        .and_then(|n| podvm_windows::catalog::resolve(n).ok())
        .is_some_and(|e| e.name == name)
}

/// The fields of each Windows row that `operand` and each filter take:
/// `name=` matches the repository (`windows`) or the catalog name, as for
/// a Linux row; `label=` takes no row (a catalog entry has no labels).
pub(super) fn windows_rows(
    no_trunc: bool,
    operand: Option<&str>,
    filters: &[crate::parity::Filter],
) -> Vec<Vec<(&'static str, String)>> {
    windows_fields(no_trunc)
        .into_iter()
        .filter(|w| windows_takes(w, operand, filters))
        .collect()
}

/// Does `operand` and each filter take the Windows row of the fields `w`?
pub(super) fn windows_takes(
    w: &[(&str, String)],
    operand: Option<&str>,
    filters: &[crate::parity::Filter],
) -> bool {
    let tag = super::pick(w, "Tag");
    operand.is_none_or(|f| operand_names(f, &tag))
        && filters.iter().all(|f| {
            f.key == "name"
                && (super::pick(w, "Repository").contains(&f.value) || tag.contains(&f.value))
        })
}
