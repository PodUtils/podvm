//! TODO/image.md T-1840: `images` tells two platform records apart, lists
//! each tag of a repository named with no tag, and `inspect` gives
//! `.Config.Labels`.

use super::table_more::{labels_json, needs_platform, repository_filter};
use podvm_image::{clock, digest::Digest, Record, Store};

fn store(tag: &str) -> Store {
    let d = std::env::temp_dir().join(format!("podvm-table-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    Store::open(d).unwrap()
}

fn record(s: &Store, tag: &str, platform: &str, config: &serde_json::Value) -> Record {
    let bytes = serde_json::to_vec(config).unwrap();
    let want = Digest::of(&bytes);
    s.put_bytes(&bytes, &want, "a config of a test").unwrap();
    let arch = platform.rsplit('/').next().unwrap().to_string();
    Record {
        repository: "docker.io/library/alpine".into(),
        tag: Some(tag.into()),
        digest: format!("sha256:{}", "1".repeat(64)),
        digest_media_type: podvm_image::oci::MEDIA_OCI_INDEX.into(),
        manifest_digest: format!("sha256:{}{}", tag.len(), "2".repeat(63)),
        config_digest: want.to_string(),
        platform: platform.into(),
        layers: vec![],
        stored_bytes: 0,
        unpacked_bytes: None,
        architecture: arch,
        os: "linux".into(),
        created: None,
        pulled_at: clock::now(),
    }
}

#[test]
fn images_table_tells_platforms_apart_and_lists_each_tag() {
    let s = store("tags");
    let none = serde_json::json!({"config": {}});
    let a = record(&s, "3.20", "linux/amd64", &none);
    let b = record(&s, "3.20", "linux/arm64", &none);
    assert!(needs_platform(&[a.clone(), b.clone()]));
    assert!(!needs_platform(std::slice::from_ref(&a)));
    s.put_record(a).unwrap();
    s.put_record(record(&s, "3.18", "linux/amd64", &none))
        .unwrap();
    let got = repository_filter(&s, "alpine").unwrap().unwrap();
    let mut tags: Vec<_> = got.iter().filter_map(|r| r.tag.clone()).collect();
    tags.sort();
    assert_eq!(tags, ["3.18", "3.20"]);
    assert!(repository_filter(&s, "alpine:3.20").is_none());
    let _ = std::fs::remove_dir_all(s.root());
}

#[test]
fn images_table_inspect_gives_config_labels() {
    let s = store("labels");
    let with = record(
        &s,
        "l",
        "linux/amd64",
        &serde_json::json!({"config": {"Labels": {"team": "pod", "tier": "1"}}}),
    );
    assert_eq!(
        labels_json(&s, &with),
        serde_json::json!({"team": "pod", "tier": "1"})
    );
    let without = record(&s, "n", "linux/amd64", &serde_json::json!({"config": {}}));
    assert_eq!(labels_json(&s, &without), serde_json::Value::Null);
    let _ = std::fs::remove_dir_all(s.root());
}

/// TODO/image.md T-1841: `save --platform` parses, and it selects the
/// record of that platform among two of one reference.
#[test]
fn save_platform_selects_that_record() {
    let s = store("save");
    let none = serde_json::json!({"config": {}});
    s.put_record(record(&s, "3.20", "linux/amd64", &none))
        .unwrap();
    s.put_record(record(&s, "3.20", "linux/arm64", &none))
        .unwrap();
    let args: Vec<String> = ["--platform", "linux/arm64", "-o", "x.tar", "alpine:3.20"]
        .iter()
        .map(|a| a.to_string())
        .collect();
    let o = super::save_load::parse_save(&args).unwrap();
    assert_eq!(o.platform.as_deref(), Some("linux/arm64"));
    let p = podvm_image::platform::wanted(o.platform.as_deref()).unwrap();
    let r = s.find_one_for(&o.want, Some(&p)).unwrap();
    // TODO/cli.md T-2263 (QA-B46-05): the store keeps the normal form.
    assert_eq!(r.platform, "linux/arm64/v8");
    let _ = std::fs::remove_dir_all(s.root());
}

/// TODO/image.md T-1940 (#476): one rule for a Windows row in the table,
/// `--format` and `-q`: the operand `windows` or `windows:NAME` (or an
/// alias) names it and each other operand does not; `name=` matches the
/// repository or the catalog name; `label=` takes no row.
#[test]
fn a_windows_row_takes_the_operand_and_each_filter() {
    use super::table_more::windows_takes;
    let w: Vec<(&str, String)> = vec![
        ("Repository", "windows".to_string()),
        ("Tag", "dos".to_string()),
    ];
    let f = |k: &str, v: &str| crate::parity::Filter {
        key: k.to_string(),
        value: v.to_string(),
    };
    let rows: &[(Option<&str>, Vec<crate::parity::Filter>, bool)] = &[
        (None, vec![], true),
        (Some("windows"), vec![], true),
        (Some("windows:dos"), vec![], true),
        (Some("windows:freedos"), vec![], true),
        (Some("windows:DOS"), vec![], true),
        (Some("windows:xp"), vec![], false),
        (Some("windows:nope"), vec![], false),
        (Some("alpine"), vec![], false),
        (Some("mirror.gcr.io/library/alpine:3.20"), vec![], false),
        (Some("dos"), vec![], false),
        (None, vec![f("name", "dos")], true),
        (None, vec![f("name", "win")], true),
        (None, vec![f("name", "zzz")], false),
        (None, vec![f("label", "a=b")], false),
        (None, vec![f("name", "dos"), f("name", "zzz")], false),
        (Some("windows"), vec![f("name", "zzz")], false),
    ];
    for (operand, filters, want) in rows {
        assert_eq!(
            windows_takes(&w, *operand, filters),
            *want,
            "{operand:?} {:?}",
            filters
                .iter()
                .map(|x| (&x.key, &x.value))
                .collect::<Vec<_>>()
        );
    }
}

/// TODO/cli.md T-2250 (QA-B43-07): `images -q` gives each ID once, in the
/// order of the list; each other shape keeps a row for each tag.
#[test]
fn images_quiet_gives_each_id_once() {
    let row = |id: &str, tag: &str| vec![("ID", id.to_string()), ("Tag", tag.to_string())];
    let rows = || {
        vec![
            row("a1", "1"),
            row("b2", "x"),
            row("a1", "latest"),
            row("b2", "y"),
        ]
    };
    let ids = |once| {
        super::list::once_per_id(rows().into_iter(), once)
            .iter()
            .map(|f| f[0].1.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(ids(true), ["a1", "b2"]);
    assert_eq!(ids(false), ["a1", "b2", "a1", "b2"]);
}
