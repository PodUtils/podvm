//! docker's fields of the config of a run in `inspect` (TODO/cli.md
//! T-2261, QA-B45-13).

use super::super::typed::{document, fields, plain};
use super::*;
use serde_json::{json, Value};

/// TODO/cli.md T-2261 (QA-B45-13): docker's `.Path`, `.Args`,
/// `.Config.User`, `.Config.Tty` and `.Config.Hostname` of a container,
/// one row for each shape of a run: a record of an older podvm (no
/// split of the command), the image's command alone, `-u` with `-t`,
/// `--hostname`, `--entrypoint` with words, and the image's `User`. The
/// text of `{{.X}}` and of `{{json .X}}` comes from the one list.
#[test]
fn the_config_of_a_run_has_dockers_values() {
    use podvm_supervise::table::RunCommand;
    let host = std::fs::read_to_string("/proc/sys/kernel/hostname")
        .map(|n| n.trim().to_string())
        .unwrap_or_default();
    let words = |w: &[&str]| Some(w.iter().map(|s| s.to_string()).collect::<Vec<_>>());
    let run = |entrypoint, cmd, user: Option<&str>, tty| RunCommand {
        entrypoint,
        cmd,
        user: user.map(str::to_string),
        tty,
    };
    // (the row, the command of the record, the env of the record,
    // (field, docker's JSON, the text of `{{.X}}`))
    type Row<'a> = (
        &'a str,
        Option<RunCommand>,
        Vec<&'a str>,
        Vec<(&'a str, Value, String)>,
    );
    let rows: Vec<Row> = vec![
        (
            "a record of an older podvm",
            None,
            vec![],
            vec![
                ("Path", json!("sleep"), "sleep".into()),
                ("Args", json!(["9"]), "[9]".into()),
                ("Config.User", json!(""), "".into()),
                ("Config.Tty", json!(false), "false".into()),
                ("Config.Hostname", json!(host), host.clone()),
            ],
        ),
        (
            "the image's command",
            Some(run(None, words(&["/bin/sh"]), None, false)),
            vec![],
            vec![
                ("Path", json!("/bin/sh"), "/bin/sh".into()),
                ("Args", json!([]), "[]".into()),
                ("Config.User", json!(""), "".into()),
                ("Config.Tty", json!(false), "false".into()),
            ],
        ),
        (
            "-u 1000:1000 -t",
            Some(run(None, words(&["id"]), Some("1000:1000"), true)),
            vec![],
            vec![
                ("Config.User", json!("1000:1000"), "1000:1000".into()),
                ("Config.Tty", json!(true), "true".into()),
                ("Path", json!("id"), "id".into()),
            ],
        ),
        (
            "--hostname h1",
            Some(run(None, words(&["true"]), None, false)),
            vec!["PODVM_HOSTNAME=h1", "HOSTNAME=h1"],
            vec![("Config.Hostname", json!("h1"), "h1".into())],
        ),
        (
            "--entrypoint /bin/echo hi there",
            Some(run(
                words(&["/bin/echo"]),
                words(&["hi", "there"]),
                None,
                false,
            )),
            vec![],
            vec![
                ("Path", json!("/bin/echo"), "/bin/echo".into()),
                ("Args", json!(["hi", "there"]), "[hi there]".into()),
            ],
        ),
        (
            "the image's User",
            Some(run(None, words(&["nginx"]), Some("101"), false)),
            vec![],
            vec![("Config.User", json!("101"), "101".into())],
        ),
    ];
    let d = std::env::temp_dir().join(format!("podvm-runcfg-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    let s = podvm_image::Store::open(&d).unwrap();
    for (row, command, env, want) in rows {
        let mut c = Container {
            id: "b".repeat(64),
            name: "r".into(),
            argv: vec!["sleep".into(), "9".into()],
            env: env.iter().map(|e| e.into()).collect(),
            working_dir: "/".into(),
            created_at: "now".into(),
            started_at: None,
            finished_at: None,
            state: State::Created,
            pid: None,
            launcher_pid: None,
            exit_code: None,
            noticed: None,
            wall_ms: None,
            end: None,
            rm: false,
            of: podvm_supervise::table::Detail::default(),
        };
        c.of.hardening.command = command;
        let text = container_fields(&s, &c);
        let typed = fields(&text, &c);
        let doc = document(&typed);
        let plain = plain(&c);
        let t = |x: &str| crate::format::render_typed(x, &typed, &plain).unwrap();
        for (field, json, flat) in &want {
            assert_eq!(t(&format!("{{{{.{field}}}}}")), *flat, "{row}: {field}");
            assert_eq!(
                t(&format!("{{{{json .{field}}}}}")),
                json.to_string(),
                "{row}: {field}"
            );
            // The document holds the same value: `Path` at the root,
            // `Config.X` in `Config`.
            let at = match field.strip_prefix("Config.") {
                Some(k) => &doc["Config"][k],
                None => &doc[*field],
            };
            assert_eq!(at, json, "{row}: the document's {field}");
        }
    }
    let _ = std::fs::remove_dir_all(&d);
}
