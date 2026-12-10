//! The types of the fields of `inspect` of a container (TODO/cli.md T-2060).
//!
//! `container_fields` gives each field as text. docker gives numbers, a
//! boolean, lists and maps, and a caller of `{{json .Config.Env}}` or
//! `{{.Config.Cmd}}` reads them as such. This is the one place that types
//! them: plain `inspect` prints [`document`], and `--format` renders the
//! same [`fields`], so the two cannot differ.

use super::*;
use serde_json::{json, Value};

pub const CONTAINER_INSPECT_FIELDS: &[&str] = &[
    "Id",
    "Name",
    "Image",
    // TODO/cli.md T-2289: the store that holds the record.
    "Store",
    "State",
    "State.Status",
    "State.Running",
    "State.ExitCode",
    "State.Pid",
    "State.StartedAt",
    "State.FinishedAt",
    "Status",
    "Pid",
    "LauncherPid",
    "ExitCode",
    "Created",
    // TODO/cli.md T-2261 (QA-B45-13): docker's `Path` and `Args`.
    "Path",
    "Args",
    "StartedAt",
    "FinishedAt",
    "RootfsPath",
    "LogPath",
    "Rung",
    "IsolationGrade", // TODO/enter.md T-2113
    "Ownership",      // TODO/probe.md T-2220
    "Tier",
    "Labels",
    "Complete.Fixups",
    "Complete.Degraded",
    "Command",
    "Config",
    "Config.Env",
    "Config.Cmd",
    "Config.Entrypoint",
    "Config.Image",
    "Config.WorkingDir",
    "Config.Labels",
    // TODO/cli.md T-2261 (QA-B45-13).
    "Config.User",
    "Config.Tty",
    "Config.Hostname",
    "Mounts",
    "HostConfig",
    "HostConfig.Binds",
    "HostConfig.Tmpfs",
    // TODO/cli.md T-2309: the size of a guest of the machine tier.
    "HostConfig.Memory",
    "HostConfig.NanoCpus",
    "Tmpfs",
    "Exec.Mode",
    "Exec.Shares",
    "Contains",
    "Noticed",
    "End.Reason",
    "End.RunMs",
    "End.UserMs",
    "End.SystemMs",
    "End.MaxRssKiB",
    "End.Residual",
    "Interpose.Emulated.mknod",
    "Interpose.Emulated.mount",
    "Interpose.Emulated.unshare",
    "Interpose.Emulated.clone",
    "Interpose.Emulated.procfs",
    "PodLink.Socket",
    "PodLink.Port",
    "PodLink.PortSocket",
];

/// The fields that are whole numbers, and null where the record has none.
const NUMBERS: &[&str] = &[
    "Pid",
    "LauncherPid",
    "ExitCode",
    "State.Pid",
    "State.ExitCode",
    "Complete.Degraded",
    "End.RunMs",
    "End.UserMs",
    "End.SystemMs",
    "End.MaxRssKiB",
    "Interpose.Emulated.mknod",
    "Interpose.Emulated.mount",
    "Interpose.Emulated.unshare",
    "Interpose.Emulated.clone",
    "Interpose.Emulated.procfs",
    "PodLink.Port",
    "HostConfig.Memory",
    "HostConfig.NanoCpus",
];

/// The fields that are a time, a path or a grade, and null where the
/// record has none.
const TIMES: &[&str] = &[
    "IsolationGrade",
    "StartedAt",
    "FinishedAt",
    "State.StartedAt",
    "State.FinishedAt",
    "PodLink.Socket",
    "PodLink.PortSocket",
];

/// The labels of a run as docker's map: `KEY=VALUE` split at the first `=`.
fn labels(c: &Container) -> Value {
    let mut m = serde_json::Map::new();
    for l in &c.hardening.labels {
        let (k, v) = l.split_once('=').unwrap_or((l.as_str(), ""));
        m.insert(k.to_string(), Value::String(v.to_string()));
    }
    Value::Object(m)
}

/// The variables that the caller can see: the image's and the `-e` of the
/// run. The `PODVM_*` of the entry and its `LD_PRELOAD` are podvm's own, and
/// `exec` does not inherit them either (`exec::enter`).
fn visible_env(c: &Container) -> Vec<String> {
    let own = |e: &String| e.starts_with("PODVM_") || e.starts_with("LD_PRELOAD=");
    podvm_enter::envvar::lossy(&c.env)
        .into_iter()
        .filter(|e| !own(e))
        .collect()
}

/// docker's `Config.Entrypoint` and `Config.Cmd` of `c`, null where the run
/// has none (TODO/cli.md T-2260, QA-B44-10). A record of an older podvm has
/// no split: its whole argv is the `Cmd`.
pub(super) fn entrypoint_cmd(c: &Container) -> (Value, Value) {
    match &c.hardening.command {
        Some(rc) => (json!(rc.entrypoint), json!(rc.cmd)),
        None => (Value::Null, json!(podvm_enter::envvar::lossy(&c.argv))),
    }
}

/// docker's `Path` and `Args` of `c` (TODO/cli.md T-2261, QA-B45-13): the
/// first word of the entrypoint and the command, and the rest. A record of
/// an older podvm has no split: its argv gives both.
pub(super) fn path_args(c: &Container) -> (String, Vec<String>) {
    let words: Vec<String> = match &c.hardening.command {
        Some(rc) => rc
            .entrypoint
            .iter()
            .flatten()
            .chain(rc.cmd.iter().flatten())
            .cloned()
            .collect(),
        None => podvm_enter::envvar::lossy(&c.argv),
    };
    let mut it = words.into_iter();
    (it.next().unwrap_or_default(), it.collect())
}

/// docker's `Config.User` of `c`: the `-u` value as given, else the image's
/// `User`, else the empty string (also for a record of an older podvm).
pub(super) fn user(c: &Container) -> String {
    let rc = c.hardening.command.as_ref();
    rc.and_then(|rc| rc.user.clone()).unwrap_or_default()
}

/// docker's `Config.Tty` of `c`: `-t` of the run.
pub(super) fn tty(c: &Container) -> bool {
    c.hardening.command.as_ref().is_some_and(|rc| rc.tty)
}

/// docker's `Config.Hostname` of `c`: the name that its payload sees. That
/// is the `--hostname` of the run (`PODVM_HOSTNAME` of its env, also in a
/// record of an older podvm). With no `--hostname`, podvm opens no UTS
/// namespace and the payload sees the name of the host, not docker's short
/// container id (TODO/cli.md T-2061): `inspect` gives that name, and the
/// empty string where the host does not tell it.
pub(super) fn hostname(c: &Container) -> String {
    let env = podvm_enter::envvar::lossy(&c.env);
    let given = env
        .iter()
        .find_map(|e| e.strip_prefix("PODVM_HOSTNAME="))
        .map(str::to_string);
    given.unwrap_or_else(|| {
        std::fs::read_to_string("/proc/sys/kernel/hostname")
            .map(|n| n.trim().to_string())
            .unwrap_or_default()
    })
}

/// docker's `Config` of a container.
fn config(c: &Container) -> Value {
    let (entrypoint, cmd) = entrypoint_cmd(c);
    json!({
        "Env": visible_env(c),
        "Cmd": cmd,
        "Entrypoint": entrypoint,
        "Image": c.image,
        "WorkingDir": c.working_dir,
        "Labels": labels(c),
        "User": user(c),
        "Tty": tty(c),
        "Hostname": hostname(c),
    })
}

/// The fields of `c` with their types. A dash of the text form is a null.
pub(super) fn fields(text: &[(&'static str, String)], c: &Container) -> Vec<(&'static str, Value)> {
    let mounts = super::mounts::of(c); // TODO/cli.md T-2108
    text.iter()
        .map(|(k, v)| {
            let value = match *k {
                "State" => super::prepared::state_json(c),
                "State.Running" => Value::Bool(matches!(c.state, State::Running)),
                "Labels" | "Config.Labels" => labels(c),
                "Config" => config(c),
                "Config.Env" => json!(visible_env(c)),
                "Config.Cmd" => entrypoint_cmd(c).1,
                "Config.Entrypoint" => entrypoint_cmd(c).0,
                // TODO/cli.md T-2261 (QA-B45-13): `Args` is a list, `[]`
                // for none; `Config.Tty` is a boolean.
                "Args" => json!(path_args(c).1),
                "Config.Tty" => Value::Bool(tty(c)),
                "Tmpfs" => json!(crate::run::tmpfs::words(&c.env)), // T-1968
                // TODO/cli.md T-2108: docker's mounts of the record.
                "Mounts" => super::mounts::mounts_json(&mounts),
                "HostConfig" => with_size(super::mounts::host_config(&mounts), text),
                "HostConfig.Binds" => super::mounts::binds_json(&mounts),
                "HostConfig.Tmpfs" => super::mounts::tmpfs_json(&mounts),
                k if NUMBERS.contains(&k) => v.parse::<i64>().map_or(Value::Null, Value::from),
                k if TIMES.contains(&k) && v == "-" => Value::Null,
                _ => Value::String(v.clone()),
            };
            (*k, value)
        })
        .collect()
}

/// docker's `HostConfig` with `Memory` (bytes) and `NanoCpus` of the text
/// fields: a number, or null where the record has none (TODO/cli.md
/// T-2309: only a guest of the machine tier keeps its size).
fn with_size(mut host: Value, text: &[(&'static str, String)]) -> Value {
    for (key, field) in [
        ("Memory", "HostConfig.Memory"),
        ("NanoCpus", "HostConfig.NanoCpus"),
    ] {
        let v = text
            .iter()
            .find(|(k, _)| *k == field)
            .and_then(|(_, v)| v.parse::<i64>().ok())
            .map_or(Value::Null, Value::from);
        if let Some(o) = host.as_object_mut() {
            o.insert(key.to_string(), v);
        }
    }
    host
}

/// The text of `{{.X}}` where it is not the Go text of the value: `.State`
/// is the word, as docker's `ps` shows it; a null `.HostConfig.Binds` and
/// `.HostConfig.Tmpfs` are Go's empty list and map, as docker prints them
/// (TODO/cli.md T-2108).
pub(super) fn plain(c: &Container) -> Vec<(&'static str, String)> {
    let mounts = super::mounts::of(c);
    let mut out = vec![("State", c.state.word().to_string())];
    if super::mounts::binds_json(&mounts).is_null() {
        out.push(("HostConfig.Binds", "[]".to_string()));
    }
    if super::mounts::tmpfs_json(&mounts).is_null() {
        out.push(("HostConfig.Tmpfs", "map[]".to_string()));
    }
    // TODO/cli.md T-2260 (QA-B44-10): a null list is Go's empty list.
    let (entrypoint, cmd) = entrypoint_cmd(c);
    if entrypoint.is_null() {
        out.push(("Config.Entrypoint", "[]".to_string()));
    }
    if cmd.is_null() {
        out.push(("Config.Cmd", "[]".to_string()));
    }
    out
}

/// The document of `inspect`: one object. A name of two parts is a key of an
/// object of the first (`Exec`, `End`, `PodLink`), and `State`, `Config` and
/// `HostConfig` are whole.
pub(super) fn document(fields: &[(&'static str, Value)]) -> Value {
    let mut o = serde_json::Map::new();
    for (k, v) in fields {
        if k.starts_with("State.") || k.starts_with("Config.") || k.starts_with("HostConfig.") {
            continue;
        }
        if let Some((group, rest)) = k
            .strip_prefix("Exec.")
            .map(|r| ("Exec", r))
            .or_else(|| k.strip_prefix("End.").map(|r| ("End", r)))
            .or_else(|| k.strip_prefix("PodLink.").map(|r| ("PodLink", r)))
        {
            let e = o
                .entry(group.to_string())
                .or_insert_with(|| Value::Object(serde_json::Map::new()));
            if let Some(m) = e.as_object_mut() {
                m.insert(rest.to_string(), v.clone());
            }
            continue;
        }
        o.insert(k.to_string(), v.clone());
    }
    Value::Object(o)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// TODO/cli.md T-2060 (OQ-06): each field of `inspect` of a container
    /// has docker's JSON type, in the document and in `--format`, which read
    /// the one list. One row for each field, one rule.
    #[test]
    fn the_fields_of_a_container_have_dockers_types() {
        let d = std::env::temp_dir().join(format!("podvm-typed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let s = podvm_image::Store::open(&d).unwrap();
        let mut c = Container {
            id: "a".repeat(64),
            name: "n".into(),
            argv: vec!["sleep".into(), "9".into()],
            env: vec![
                "A=1".into(),
                "PODVM_MEMO_FD=17".into(),
                "LD_PRELOAD=x".into(),
                "PODVM_TMPFS=/w:size=4096".into(),
            ],
            working_dir: "/w".into(),
            created_at: "now".into(),
            started_at: Some("t0".into()),
            finished_at: None,
            state: State::Running,
            pid: Some(77),
            launcher_pid: Some(70),
            exit_code: None,
            noticed: None,
            wall_ms: None,
            end: None,
            rm: false,
            of: podvm_supervise::table::Detail {
                image: "img".into(),
                rung: "chroot".into(),
                ..Default::default()
            },
        };
        c.of.hardening.labels = vec!["team=ci".into(), "k=a=b".into()];
        let text = container_fields(&s, &c);
        let typed = fields(&text, &c);
        let doc = document(&typed);
        let labels = json!({"team": "ci", "k": "a=b"});
        // (field, docker's type as JSON, the text of `{{.X}}`)
        let table: Vec<(&str, Value, &str)> = vec![
            ("Pid", json!(77), "77"),
            ("State.Pid", json!(77), "77"),
            ("LauncherPid", json!(70), "70"),
            ("ExitCode", Value::Null, "-"),
            ("State.ExitCode", Value::Null, "-"),
            ("State.Running", json!(true), "true"),
            ("State.StartedAt", json!("t0"), "t0"),
            ("State.FinishedAt", Value::Null, "-"),
            ("Labels", labels.clone(), "map[k:a=b team:ci]"),
            ("Config.Labels", labels, "map[k:a=b team:ci]"),
            ("Config.Env", json!(["A=1"]), "[A=1]"),
            ("Config.Cmd", json!(["sleep", "9"]), "[sleep 9]"),
            ("Config.Image", json!("img"), "img"),
            // TODO/enter.md T-2113: the grade of the rung of the record.
            (
                "IsolationGrade",
                json!("cooperative_only"),
                "cooperative_only",
            ),
            ("Config.WorkingDir", json!("/w"), "/w"),
            // TODO/machine.md T-1968: each tmpfs with a limit is memory.
            (
                "Tmpfs",
                json!(["/w:size=4096 (memory)"]),
                "[/w:size=4096 (memory)]",
            ),
            ("Complete.Degraded", json!(0), "0"),
            ("End.RunMs", Value::Null, "-"),
            // TODO/cli.md T-2260 (QA-B44-10): docker's leading `/`.
            ("Name", json!("/n"), "/n"),
            ("Config.Entrypoint", Value::Null, "[]"),
            ("State", json!("running"), "running"),
        ];
        let plain = plain(&c);
        for (field, json, text) in &table {
            let at = typed.iter().find(|(k, _)| k == field).unwrap().1.clone();
            // `State` is docker's object in the JSON and the word in the text.
            if *field == "State" {
                assert_eq!(at["Status"], "running");
                assert_eq!(at["Running"], true);
            } else {
                assert_eq!(&at, json, "{field}");
            }
            let t = |x: &str| crate::format::render_typed(x, &typed, &plain).unwrap();
            assert_eq!(t(&format!("{{{{.{field}}}}}")), *text, "{field}");
            if *field != "State" {
                assert_eq!(
                    t(&format!("{{{{json .{field}}}}}")),
                    json.to_string(),
                    "{field}"
                );
            }
        }
        // The document nests as docker does and holds the same values.
        assert_eq!(doc["Pid"], 77);
        assert_eq!(doc["Labels"]["team"], "ci");
        assert_eq!(doc["Config"]["Cmd"], json!(["sleep", "9"]));
        assert_eq!(doc["State"]["Running"], true);
        assert!(doc["State"]["ExitCode"].is_null());
        assert!(doc.get("State.Pid").is_none() && doc.get("Config.Env").is_none());
        let _ = std::fs::remove_dir_all(&d);
    }
}
