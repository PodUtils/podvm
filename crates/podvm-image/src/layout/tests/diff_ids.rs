use super::*;

/// TODO/cli.md T-2100 (OR-B41-09): `load` refuses an image whose config
/// does not name one `diff_id` for each layer of the manifest, as docker
/// does (`pod_oci::spec::check_layers`, PodUtils/podvm#677). One table of
/// the shapes of `rootfs`: the refusal is an error of the archive (exit 1)
/// that names both counts, and no record is written.
#[test]
fn load_refuses_a_config_whose_diff_ids_do_not_match_the_layers() {
    let _serialised = crate::store::STORE_TESTS
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    type Shape = fn(Vec<String>) -> Option<serde_json::Value>;
    // (name, the rootfs of the config, the words of the refusal or None)
    let rows: [(&str, Shape, Option<&[&str]>); 5] = [
        (
            "same",
            |ids| Some(serde_json::json!({"type": "layers", "diff_ids": ids})),
            None,
        ),
        ("absent", |_| None, None),
        (
            "fewer",
            |ids| Some(serde_json::json!({"type": "layers", "diff_ids": &ids[..1]})),
            Some(&["2 layer(s)", "1 diff_id(s)"]),
        ),
        (
            "more",
            |mut ids| {
                ids.push(ids[0].clone());
                Some(serde_json::json!({"type": "layers", "diff_ids": ids}))
            },
            Some(&["2 layer(s)", "3 diff_id(s)"]),
        ),
        (
            "kind",
            |ids| Some(serde_json::json!({"type": "tarballs", "diff_ids": ids})),
            Some(&["\"tarballs\"", "2 layer(s)"]),
        ),
    ];
    for (name, shape, refused) in rows {
        let s = scratch(&format!("t2100-diff-ids-{name}"));
        let contents = (0..2).map(|i| {
            let mut b = tar::Builder::new(Vec::new());
            let body = format!("{name} {i}\n");
            let mut h = tar::Header::new_gnu();
            h.set_size(body.len() as u64);
            h.set_mode(0o644);
            h.set_cksum();
            b.append_data(&mut h, format!("t2100/{i}"), body.as_bytes())
                .unwrap();
            b.into_inner().unwrap()
        });
        let (path, _) = layout_with_rootfs(name, contents, Order::IndexFirst, shape);
        let got = load(&s, &path, &path);
        let _ = std::fs::remove_file(&path);
        match refused {
            None => {
                got.unwrap_or_else(|e| panic!("{name}: {e}"));
            }
            Some(words) => {
                let e = got.map(|_| ()).expect_err(name);
                assert!(
                    matches!(e, Error::Oci(_)),
                    "{name}: an error of the archive: {e:?}"
                );
                let text = e.to_string();
                for w in words {
                    assert!(text.contains(w), "{name}: {w:?} in {text}");
                }
                assert!(s.list().unwrap().is_empty(), "{name}: no record");
            }
        }
        let _ = std::fs::remove_dir_all(s.root());
    }
}
