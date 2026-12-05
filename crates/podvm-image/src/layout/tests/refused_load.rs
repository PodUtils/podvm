use super::*;

/// The files in `blobs/sha256` of the store `s`, sorted.
fn blob_files(s: &Store) -> Vec<String> {
    let dir = s.root().join("blobs").join("sha256");
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map(|d| {
            d.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// What a row does to the entries of a good tarball.
#[derive(Clone, Copy)]
enum Damage {
    /// One byte of the layer changes.
    ChangedByte,
    /// The layer is not in the tarball.
    MissingLayer,
    /// A blob that the manifest does not name comes after the others.
    ExtraBlob,
    /// An entry that is not of the layout comes after the blobs.
    LaterEntry,
}

/// The tarball at `saved` with `damage` applied, written back to `saved`.
fn damaged(saved: &std::path::Path, damage: Damage) {
    let mut a = tar::Archive::new(std::fs::File::open(saved).unwrap());
    let mut entries: Vec<(String, Vec<u8>)> = Vec::new();
    for e in a.entries().unwrap() {
        let mut e = e.unwrap();
        let path = e.path().unwrap().to_string_lossy().to_string();
        let mut bytes = Vec::new();
        std::io::Read::read_to_end(&mut e, &mut bytes).unwrap();
        entries.push((path, bytes));
    }
    // The layer: the largest blob.
    let layer = entries
        .iter()
        .enumerate()
        .filter(|(_, (p, _))| p.starts_with("blobs/sha256/"))
        .max_by_key(|(_, (_, b))| b.len())
        .map(|(i, _)| i)
        .unwrap();
    match damage {
        Damage::ChangedByte => entries[layer].1[100] ^= 0xff,
        Damage::MissingLayer => {
            entries.remove(layer);
        }
        Damage::ExtraBlob => {
            let extra = b"bytes that no descriptor names".to_vec();
            let hex = Digest::of(&extra).to_string();
            let hex = hex.trim_start_matches("sha256:").to_string();
            entries.push((format!("blobs/sha256/{hex}"), extra));
        }
        Damage::LaterEntry => entries.push(("manifest.json".into(), b"[]".to_vec())),
    }
    let mut b = tar::Builder::new(Vec::new());
    for (path, bytes) in entries {
        let mut h = tar::Header::new_gnu();
        h.set_size(bytes.len() as u64);
        h.set_mode(0o644);
        h.set_cksum();
        b.append_data(&mut h, &path, &bytes[..]).unwrap();
    }
    std::fs::write(saved, b.into_inner().unwrap()).unwrap();
}

/// TODO/cli.md T-2261 (QA-B45-08): a refused tarball leaves no blob in the
/// store. One table of the damages of a tarball: the load fails with the
/// words of the row, writes no record, and the files of `blobs/sha256` are
/// the files before the load. The store holds one blob of the tarball (the
/// manifest) before the load, and that blob stays. A missing blob is said
/// in plain words, not as a digest "computed" from no entry.
#[test]
fn a_refused_load_leaves_the_blobs_of_the_store_as_they_were() {
    let _serialised = crate::store::STORE_TESTS
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    // (the damage, the words of the refusal, words it must not have)
    let rows: [(Damage, &str, &str); 4] = [
        (Damage::ChangedByte, "for the entry blobs/sha256/", "absent"),
        (Damage::MissingLayer, "has no blob sha256:", "computed"),
        (Damage::ExtraBlob, "the manifest does not name", "prune"),
        (
            Damage::LaterEntry,
            "not part of a single-image OCI layout",
            "computed",
        ),
    ];
    for (i, (damage, words, not)) in rows.into_iter().enumerate() {
        let s = scratch(&format!("refused-src{i}"));
        let saved = saved_with_index(&s, &format!("ref{i}"), |_| {});
        let manifest = s.find_one(&format!("lay:ref{i}")).unwrap().manifest_digest;
        let manifest = Digest::parse(&manifest).unwrap();
        let manifest_bytes = s.read_blob(&manifest).unwrap();
        damaged(&saved, damage);
        let fresh = scratch(&format!("refused-load{i}"));
        fresh
            .put_bytes(&manifest_bytes, &manifest, "manifest")
            .unwrap();
        let before = blob_files(&fresh);
        let e = load(&fresh, &saved, &saved).unwrap_err().to_string();
        assert!(e.contains(words), "row {i}: {e}");
        assert!(!e.contains(not), "row {i}: {e}");
        assert!(fresh.list().unwrap().is_empty(), "row {i}: a record");
        assert_eq!(blob_files(&fresh), before, "row {i}: the blobs: {e}");
        let _ = std::fs::remove_file(&saved);
        let _ = std::fs::remove_dir_all(s.root());
        let _ = std::fs::remove_dir_all(fresh.root());
    }
}
