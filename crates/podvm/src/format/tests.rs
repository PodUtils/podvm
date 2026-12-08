use super::*;
use serde_json::{json, Value};

/// A document as `inspect` of a container gives it: typed fields, and the
/// word of `.State` for `{{.State}}`.
fn container() -> Data {
    Data::typed(
        &[
            ("Name", json!("web")),
            (
                "State",
                json!({"Status": "exited", "Running": false, "ExitCode": 3}),
            ),
            ("Config.Cmd", json!(["sh", "-c", "true"])),
            ("Config.Labels", json!({"team": "ci"})),
            ("Config.Env", Value::Null),
            ("Mounts", json!([])),
            ("Exec.Shares", json!("filesystem")),
        ],
        &[("State", "exited".to_string())],
    )
}

/// A row as `ps` gives it: each field is text, and an empty text is empty.
fn row() -> Data {
    Data::text(&[
        ("Names", "web".into()),
        ("Ports", String::new()),
        ("Status", "Exited (3)".into()),
    ])
}

/// TODO/cli.md T-2087 (OR-B40-15) and T-2070 (OR-B38-15): each template
/// against the fields of podvm's verbs, with its text or the start of its
/// one-line refusal. One rule: a template that the crate reads gives Go's
/// text (a value is empty as in Go: `false`, a zero, `""`, an empty list or
/// map, a null), and each other one is one line that names the part that
/// fails. The language itself has its tables in `pod-gotmpl`.
#[test]
fn each_template_over_podvm_fields_gives_its_text_or_one_true_refusal() {
    let c = container();
    let r = row();
    let cases: Vec<(&Data, &str, Result<&str, &str>)> = vec![
        (&c, "{{.State}} {{.State.Status}}", Ok("exited exited")),
        (&c, "{{json .Config.Cmd}}", Ok(r#"["sh","-c","true"]"#)),
        (&c, "{{.Config.Env}}", Ok("-")),
        (
            &c,
            "{{if .State.Running}}up{{else}}down {{.State.ExitCode}}{{end}}",
            Ok("down 3"),
        ),
        (&c, "{{if .State.ExitCode}}failed{{end}}", Ok("failed")),
        (
            &c,
            "{{if .Mounts}}m{{else}}no mounts{{end}}",
            Ok("no mounts"),
        ),
        (
            &c,
            "{{if .Config.Env}}env{{else if .Config.Cmd}}cmd{{end}}",
            Ok("cmd"),
        ),
        (&c, "{{with .Config.Labels}}{{.team}}{{end}}", Ok("ci")),
        (
            &c,
            "{{with .Config.Env}}x{{else}}no env{{end}}",
            Ok("no env"),
        ),
        (
            &c,
            "{{range .Mounts}}{{.Source}}{{else}}none{{end}}",
            Ok("none"),
        ),
        (&c, "{{if true}}t{{end}}{{if false}}f{{end}}", Ok("t")),
        (&r, "{{.Names}}{{if .Ports}} {{.Ports}}{{end}}", Ok("web")),
        (&r, "{{with .Status}}{{.}}{{end}}", Ok("Exited (3)")),
        // The refusals: one line each.
        (
            &c,
            "{{if eq .State.Status \"exited\"}}x{{end}}",
            Err("`eq (a function)` is not a part"),
        ),
        // `printf` reads %s, %d, %v, %q and %% (podcrates `v0.90.0`,
        // T-2763 of podcrates, T-2276); another verb is one line.
        (&c, "{{printf \"%d\" .State.ExitCode}}", Ok("3")),
        (
            &c,
            "{{printf \"%x\" .State.ExitCode}}",
            Err("the format has `%x`"),
        ),
        (
            &c,
            "{{range $i, $m := .Mounts}}{{end}}",
            Err("`$ (a variable)` is not a part"),
        ),
        (&c, "{{if .Name}}x", Err("the `if` has no `{{end}}`")),
        (
            &c,
            "x{{else}}y",
            Err("an `else` with no `range`, `if` or `with` before it"),
        ),
        (
            &c,
            "{{if .Nope}}x{{end}}",
            Err("there is no field \".Nope\""),
        ),
        (
            &r,
            "table {{.Names}}",
            Err("the `table` prefix lays out the rows of a list verb"),
        ),
    ];
    let mut bad = Vec::new();
    for (data, template, want) in &cases {
        let got = Template::parse(template).and_then(|t| t.render(data));
        let ok = match (&got, want) {
            (Ok(text), Ok(w)) => text == w,
            (Err(e), Err(w)) => {
                let line = e.to_string();
                line.contains(w) && !line.contains('\n')
            }
            _ => false,
        };
        if !ok {
            bad.push(format!(
                "{template:?}: {:?}",
                got.map_err(|e| e.to_string())
            ));
        }
    }
    // The check with no record reads each field at the root of a block.
    let known = ["Names", "Status"];
    for (template, ok) in [
        ("{{if .Names}}{{.Status}}{{end}}", true),
        ("{{with .Status}}{{.Anything}}{{end}}", true),
        ("{{if .Names}}x{{else}}{{.Nope}}{{end}}", false),
        ("{{if .Nope}}x{{end}}", false),
    ] {
        if check(template, &known).is_ok() != ok {
            bad.push(format!("check {template:?} is not {ok}"));
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
}
