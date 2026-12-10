//! TODO/cli.md T-2274: the layers of the configuration of a box
//! (PodUtils/podvm#785, requirement 2).
//!
//! The order, the lowest first: the defaults of the user's `config.toml`,
//! each profile of the `extends` chain of the `.podvm.toml` (the root of
//! the chain first), and the `.podvm.toml` itself; the flags of the call go
//! over all of them (`boxes.rs`), and `[caps]` of the user clamps the size
//! that comes out (`size::clamp`). A table merges key by key
//! (`profile::model::merge`): `env.set` merges by variable, and each other
//! value (a list too) replaces the value below it. Each layer is checked
//! alone first, so a refusal names its file and its profile.

use toml::{Table, Value};

use super::config::{self, Repo, LAYER};
use super::user::User;

/// The resolved configuration: the merged values and the source of each
/// one.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Resolved {
    /// The values of `os`, `box`, `env` and `limits`, merged, with `name`,
    /// `setup` and the notes of the file of the repository.
    pub repo: Repo,
    /// Each key that a layer gives (`os.image`, `env.set.X`), and its
    /// source: the file, or the file and `[profile.NAME]`.
    pub sources: Vec<(String, String)>,
    /// The names of the `extends` chain, the first first.
    pub chain: Vec<String>,
    /// The merged table of the layers.
    pub merged: Table,
}

/// Resolve the layers. `project` is the path and the table of the
/// `.podvm.toml`, checked (`config::of_table`). `Err` is one line.
pub fn resolve(user: Option<&User>, project: Option<(&str, &Table)>) -> Result<Resolved, String> {
    let mut layers: Vec<(String, Table)> = Vec::new();
    if let Some(u) = user
        && !u.defaults.is_empty()
    {
        layers.push((u.file.clone(), u.defaults.clone()));
    }
    let mut out = Resolved::default();
    let mut top = Repo::default();
    if let Some((file, t)) = project {
        top = config::of_table(t, config::TOP, "a .podvm.toml")
            .map_err(|e| format!("{file}: {e}"))?;
        if let Some(first) = &top.extends {
            let Some(u) = user else {
                return Err(format!(
                    "{file}: `extends = {first:?}` names a profile of the user's config.toml, \
                     and there is none{}",
                    super::user::path()
                        .map(|p| format!(" at {}", p.display()))
                        .unwrap_or_default()
                ));
            };
            let chain = u.chain(first).map_err(|e| format!("{file}: {e}"))?;
            out.chain = chain.iter().map(|(n, _)| n.clone()).collect();
            for (n, mut pt) in chain.into_iter().rev() {
                pt.remove("extends");
                layers.push((format!("{} [profile.{n}]", u.file), pt));
            }
        }
        let mut own = Table::new();
        for k in LAYER {
            if let Some(v) = t.get(*k) {
                own.insert(k.to_string(), v.clone());
            }
        }
        layers.push((file.to_string(), own));
    }
    let mut merged = Table::new();
    let mut sources: Vec<(String, String)> = Vec::new();
    for (label, t) in layers {
        for key in leaves(&t, "") {
            match sources.iter_mut().find(|(k, _)| *k == key) {
                Some(s) => s.1 = label.clone(),
                None => sources.push((key, label.clone())),
            }
        }
        crate::profile::model::merge(&mut merged, t);
    }
    sources.sort();
    let mut repo = config::of_table(&merged, LAYER, "the merged configuration")?;
    out.merged = merged;
    repo.name = top.name;
    repo.extends = top.extends;
    repo.setup = top.setup;
    repo.notes = top.notes;
    out.repo = repo;
    out.sources = sources;
    Ok(out)
}

/// The path of each value of `t` that is not a table, by its keys.
fn leaves(t: &Table, prefix: &str) -> Vec<String> {
    let mut out = Vec::new();
    for (k, v) in t {
        let path = if prefix.is_empty() {
            k.clone()
        } else {
            format!("{prefix}.{k}")
        };
        match v {
            Value::Table(sub) => out.extend(leaves(sub, &path)),
            _ => out.push(path),
        }
    }
    out
}

/// The value at the dotted `key` of `t`.
fn at<'a>(t: &'a Table, key: &str) -> Option<&'a Value> {
    let mut parts = key.split('.');
    let mut v = t.get(parts.next()?)?;
    for p in parts {
        v = v.as_table()?.get(p)?;
    }
    Some(v)
}

/// TODO/cli.md T-2274: the resolved configuration of a box in `dir` for
/// `podvm doctor --json` (the key `config`), and its line: the files, the
/// `extends` chain, the caps, and each value with its source. A refusal
/// is the key `error`, with the line that `podvm box` gives.
pub fn report(dir: Option<&std::path::Path>) -> (serde_json::Value, String) {
    use serde_json::json;
    let user_path = super::user::path().map(|p| p.display().to_string());
    let user = match super::user::load() {
        Ok(u) => u.as_ref(),
        Err(e) => {
            return (
                json!({ "user": user_path, "error": e }),
                format!("box config: refused: {e}"),
            )
        }
    };
    let loaded = match dir.map(|d| super::config_paths::load(d, user)) {
        Some(Err(e)) => {
            return (
                json!({ "user": user_path, "error": e }),
                format!("box config: refused: {e}"),
            )
        }
        Some(Ok(l)) => l,
        None => None,
    };
    let caps = user.map(|u| u.caps).unwrap_or_default();
    let mut values: Vec<serde_json::Value> = Vec::new();
    if let Some(l) = &loaded {
        for (k, src) in &l.sources {
            let v = at(&l.merged, k).and_then(|v| serde_json::to_value(v).ok());
            values.push(json!({ "key": k, "value": v, "source": src }));
        }
    }
    if !values.iter().any(|v| v["key"] == "os.image") {
        values
            .push(json!({ "key": "os.image", "value": super::DEFAULT_IMAGE, "source": "default" }));
    }
    let project = loaded.as_ref().and_then(|l| l.project.clone());
    let chain = loaded.as_ref().map(|l| l.chain.clone()).unwrap_or_default();
    let setup = loaded.as_ref().and_then(|l| {
        l.repo.setup.as_ref().map(|s| {
            json!({
                "commands": super::setup::commands(s),
                "timeout": s.timeout,
                "runs_without_flag": l.trusted,
            })
        })
    });
    let doc = json!({
        "user": user.map(|u| u.file.clone()).or(user_path.clone()),
        "user_present": user.is_some(),
        "project": project,
        "extends": chain,
        "caps": { "max_cpus_milli": caps.cpus, "max_memory": caps.memory },
        "values": values,
        "setup": setup,
        "error": null,
    });
    let line = format!(
        "box config: project {}, extends [{}], user {} ({}), caps {}, {} values",
        project.as_deref().unwrap_or("none"),
        chain.join(" -> "),
        user_path.as_deref().unwrap_or("-"),
        if user.is_some() { "read" } else { "absent" },
        super::size::words(caps.cpus, caps.memory)
            .map_or("none".into(), |w| w.replacen("size ", "", 1)),
        doc["values"].as_array().map_or(0, Vec::len),
    );
    (doc, line)
}
