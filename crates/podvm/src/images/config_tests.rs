//! The config blob of an image in `inspect` (TODO/cli.md T-2261).

use super::tests::a_record;
use super::*;

/// TODO/cli.md T-2261 (QA-B45-13, QA-B45-09): one table of the config
/// blobs of an image. Each row gives the `config` object that the blob
/// holds, or a damage of the blob, and the text of each template of
/// `inspect`. `.Config.ExposedPorts` and `.Config.StopSignal` are the
/// image's with docker's types, null (a dash) where it omits them or gives
/// another type; a blob that is gone or holds other bytes is refused by
/// `config_blob`, and `wrong_config` marks only the second (the first is
/// `missing_blobs`).
#[test]
fn the_config_of_an_image_has_dockers_fields_and_its_digest() {
    #[derive(Clone, Copy, PartialEq)]
    enum Damage {
        None,
        Gone,
        OtherBytes,
    }
    let nginx = serde_json::json!({
        "User": "101",
        "ExposedPorts": {"80/tcp": {}},
        "StopSignal": "SIGQUIT",
    });
    let bad_types = serde_json::json!({"ExposedPorts": ["80/tcp"], "StopSignal": 3});
    // (the row, the `config` object, the damage, (template, text) pairs)
    type Row<'a> = (&'a str, serde_json::Value, Damage, Vec<(&'a str, &'a str)>);
    let rows: Vec<Row> = vec![
        (
            "nginx",
            nginx.clone(),
            Damage::None,
            vec![
                ("{{json .Config.ExposedPorts}}", r#"{"80/tcp":{}}"#),
                ("{{.Config.ExposedPorts}}", "map[80/tcp:map[]]"),
                ("{{.Config.StopSignal}}", "SIGQUIT"),
                ("{{json .Config.StopSignal}}", r#""SIGQUIT""#),
                ("{{.Config.User}}", "101"),
            ],
        ),
        (
            "alpine (none of them)",
            serde_json::json!({"Cmd": ["/bin/sh"]}),
            Damage::None,
            vec![
                ("{{json .Config.ExposedPorts}}", "null"),
                ("{{json .Config.StopSignal}}", "null"),
                ("{{.Config.StopSignal}}", "-"),
                // T-1417: null where the image omits a field, a dash flat.
                ("{{.Config.User}}", "-"),
            ],
        ),
        (
            "other JSON types",
            bad_types,
            Damage::None,
            vec![
                ("{{json .Config.ExposedPorts}}", "null"),
                ("{{json .Config.StopSignal}}", "null"),
            ],
        ),
        ("a blob that is gone", nginx.clone(), Damage::Gone, vec![]),
        ("other bytes", nginx, Damage::OtherBytes, vec![]),
    ];
    for (n, (row, config, damage, want)) in rows.into_iter().enumerate() {
        let root = std::env::temp_dir().join(format!("podvm-cfgrow-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let store = Store::open(&root).unwrap();
        let bytes = serde_json::to_vec(&serde_json::json!({
            "architecture": "amd64", "os": "linux", "config": config,
        }))
        .unwrap();
        let d = podvm_image::digest::Digest::of(&bytes);
        store.put_bytes(&bytes, &d, "config").unwrap();
        let mut r = a_record();
        r.config_digest = d.to_string();
        let p = store.blob_path(&d);
        match damage {
            Damage::None => {}
            Damage::Gone => std::fs::remove_file(&p).unwrap(),
            Damage::OtherBytes => {
                std::fs::remove_file(&p).unwrap();
                std::fs::write(&p, b"{}").unwrap();
            }
        }
        assert_eq!(
            config_blob(&store, &r).is_ok(),
            damage == Damage::None,
            "{row}"
        );
        let wrong = wrong_config(&store, &r);
        assert_eq!(wrong.is_some(), damage == Damage::OtherBytes, "{row}");
        let missing = missing_blobs(&store, &r).contains(&r.config_digest);
        assert_eq!(missing, damage == Damage::Gone, "{row}");
        if damage == Damage::OtherBytes {
            let e = config_blob(&store, &r).unwrap_err();
            assert_eq!(e.exit_code(), EXIT_RUNTIME_ERROR, "{row}");
            assert!(e.to_string().contains("digest mismatch"), "{row}: {e}");
        }
        let fields = inspect_fields(&r, &store);
        for (template, text) in want {
            let got = format::render_typed(template, &fields, &[]).unwrap();
            assert_eq!(got, text, "{row}: {template}");
        }
        let _ = std::fs::remove_dir_all(&root);
    }
}
