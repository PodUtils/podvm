//! TODO/cli.md T-1833: each verb of the parity table answers `-h` and
//! `--help` with exit 0 and its usage on stdout. The list comes from the
//! binary itself (`system info --format '{{json .Parity}}'`), so a new verb
//! is checked with no change here. `docker` and `podman` are names of the
//! binary (argv[0]), not verbs. TODO/cli.md T-2070 (decision C34): the row
//! that names `--help` gives the spellings of the help; `run` and `create`
//! take `-h` as `--hostname`, as docker's, and `-h` with no value is a
//! flag error there.

use std::process::Command;

fn podvm(args: &[&str], store: &std::path::Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_podvm"))
        .args(args)
        .env("PODVM_STORE", store)
        .env("HOME", store)
        .output()
        .unwrap()
}

#[test]
fn help_every_verb_exits_0_with_its_usage() {
    let store = std::env::temp_dir().join(format!("podvm-help-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&store);
    std::fs::create_dir_all(&store).unwrap();
    let out = podvm(&["system", "info", "--format", "{{json .Parity}}"], &store);
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let rows: Vec<serde_json::Value> = serde_json::from_str(&text).unwrap();
    let mut verbs: Vec<String> = rows
        .iter()
        .filter(|r| r["status"] != "None")
        .filter_map(|r| r["verb"].as_str().map(str::to_string))
        .filter(|v| v != "docker" && v != "podman")
        .collect();
    // The spellings of the help of a verb: its row that names `--help`;
    // `create` takes the rows of `run`, whose parser serves it.
    let help_of = |verb: &str| -> Vec<String> {
        let under = if verb == "create" { "run" } else { verb };
        rows.iter()
            .filter(|r| r["verb"] == under)
            .filter_map(|r| r["flag"].as_str())
            .map(|f| {
                f.split(',')
                    .map(|s| s.trim().to_string())
                    .collect::<Vec<_>>()
            })
            .find(|s| s.iter().any(|x| x == "--help"))
            .unwrap_or_else(|| vec!["-h".into(), "--help".into()])
    };
    verbs.sort();
    verbs.dedup();
    assert!(
        verbs.len() > 30,
        "the parity table lists {} verbs",
        verbs.len()
    );
    let mut bad = Vec::new();
    let mut short_not_help = Vec::new();
    for v in &verbs {
        let help = help_of(v);
        for h in ["-h", "--help"] {
            let mut args: Vec<&str> = v.split(' ').collect();
            args.push(h);
            let o = podvm(&args, &store);
            if help.iter().any(|x| x == h) {
                if o.status.code() != Some(0) || o.stdout.is_empty() {
                    bad.push(format!("{v} {h}: {:?}", o.status.code()));
                }
            } else if o.status.code() != Some(125)
                || !String::from_utf8_lossy(&o.stderr).contains("-h needs a value")
            {
                // `-h` is a flag that takes a value here (C34).
                bad.push(format!("{v} {h} with no value: {:?}", o.status.code()));
            } else {
                short_not_help.push(v.clone());
            }
        }
    }
    assert_eq!(
        short_not_help,
        ["create", "run"],
        "the verbs whose -h is not help"
    );
    let _ = std::fs::remove_dir_all(&store);
    assert!(bad.is_empty(), "verbs that refuse their help: {bad:?}");
}
