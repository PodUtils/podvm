//! TODO/cli.md T-1769: an unknown verb or flag gets a short refusal.

/// An unknown flag prints the synopsis and where the
/// rest is, not the whole usage.
#[test]
fn an_unknown_flag_prints_a_short_refusal() {
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_podvm"))
        .args(["run", "--no-such-flag", "img"])
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(125));
    assert!(err.lines().count() < 5, "{err}");
    assert!(err.contains("--help"), "{err}");
    let out = std::process::Command::new(env!("CARGO_BIN_EXE_podvm"))
        .arg("frobnicate")
        .output()
        .unwrap();
    assert!(String::from_utf8_lossy(&out.stderr).lines().count() < 3);
}

/// TODO/cli.md T-2250 (QA-B43-04, QA-B43-13): one table. A verb with no
/// operand gives its synopsis and one line of the cause, with docker's 1;
/// a global flag of docker before the verb is taken or refused by name with
/// 125, never "no such command".
#[test]
fn a_missing_operand_and_a_global_flag_get_one_short_answer() {
    let store = std::env::temp_dir().join(format!("podvm-t2250-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&store);
    std::fs::create_dir_all(&store).unwrap();
    // (argv, exit code, a word of stderr)
    let rows: &[(&[&str], i32, &str)] = &[
        (&["pull"], 1, "podvm pull: needs an image"),
        (&["image", "pull"], 1, "needs an image"),
        (&["rm"], 1, "podvm rm: needs a container"),
        (&["container", "rm"], 1, "needs a container"),
        (&["rmi"], 1, "needs an image"),
        (&["tag"], 1, "needs a source and a target"),
        (&["save"], 1, "needs an image"),
        (&["import"], 1, "needs a tar archive"),
        (&["exec"], 1, "needs a container or an image"),
        (&["exec", "c1"], 1, "needs a command"),
        (&["inspect"], 1, "needs an image or a container"),
        (&["extract"], 1, "needs an image"),
        (&["logs"], 1, "needs a container"),
        (&["stop"], 1, "needs a container"),
        (&["start"], 1, "needs a container"),
        (&["restart"], 1, "needs a container"),
        (&["kill"], 1, "needs a container"),
        (&["wait"], 1, "needs a container"),
        (&["run"], 1, "an image is needed"),
        (&["create"], 1, "an image is needed"),
        (
            &["-H", "unix:///x", "ps"],
            125,
            "-H is a global flag of docker",
        ),
        (&["--host=", "ps"], 125, "--host is a global flag of docker"),
        (
            &["--context", "foo", "ps"],
            125,
            "--context takes only docker's default",
        ),
        (&["-l", "loud", "ps"], 125, "-l takes debug, info"),
        (&["--debug", "ps"], 0, ""),
        (&["-D", "-l", "debug", "--context=default", "ps"], 0, ""),
    ];
    let mut bad = Vec::new();
    for (argv, code, word) in rows {
        let out = std::process::Command::new(env!("CARGO_BIN_EXE_podvm"))
            .args(*argv)
            // TODO/gate.md T-1859: no detached spare-tree fill writes into
            // the store after the test removed it.
            .env("PODVM_SPARE_TREE", "0")
            .env("PODVM_STORE", store.join("store"))
            .env("HOME", &store)
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        let lines = err.lines().count();
        if out.status.code() != Some(*code)
            || !err.contains(word)
            || (*code != 0 && !(1..=2).contains(&lines))
        {
            bad.push(format!(
                "{argv:?}: exit {:?}, {lines} lines: {err}",
                out.status.code()
            ));
        }
    }
    let _ = std::fs::remove_dir_all(&store);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
