//! TODO/cli.md T-2303: the flags of `run` that the runsc and unkernel tiers
//! apply: `--hostname`, `--add-host`, `--ulimit` and `--security-opt
//! no-new-privileges`. The tiers share the bundle of [`super::spec`], and
//! the files of the container's own tree that hold the name and the hosts.

use std::io::Write;
use std::path::Path;

use podvm_enter::{Limit, Resource};

/// The name of the sandbox when the caller gives none.
pub const DEFAULT_HOSTNAME: &str = "podvm";

/// What the flags of a run put in the bundle.
#[derive(Debug, Clone, Default)]
pub struct Applied {
    /// `--hostname`: the `hostname` of the bundle.
    pub hostname: Option<String>,
    /// Each `--ulimit`, in the order given: the last one of a resource wins.
    pub ulimits: Vec<Limit>,
    /// `--security-opt no-new-privileges`: `process.noNewPrivileges`.
    pub no_new_privs: bool,
}

impl Applied {
    /// The `hostname` of the bundle.
    pub fn name(&self) -> &str {
        self.hostname.as_deref().unwrap_or(DEFAULT_HOSTNAME)
    }

    /// The `rlimits` of the OCI process: 1024 open files, then each
    /// `--ulimit` over it (a later one of a resource replaces an earlier).
    pub fn rlimits(&self) -> Vec<serde_json::Value> {
        let mut all = vec![(Resource::Nofile, 1024, 1024)];
        for l in &self.ulimits {
            let row = (l.resource, l.soft, l.hard);
            match all.iter_mut().find(|r| r.0 == l.resource) {
                Some(r) => *r = row,
                None => all.push(row),
            }
        }
        all.into_iter()
            .map(
                |(r, soft, hard)| serde_json::json!({"type": r.name(), "soft": soft, "hard": hard}),
            )
            .collect()
    }
}

/// `HOSTNAME` of the payload, as docker sets it: the name, unless the
/// caller set `HOSTNAME` with `-e` (`asked` is the `-e` list).
pub fn hostname_env(env: &mut Vec<String>, name: &str, asked: &[String]) {
    if asked
        .iter()
        .any(|e| e == "HOSTNAME" || e.starts_with("HOSTNAME="))
    {
        return;
    }
    env.retain(|e| !e.starts_with("HOSTNAME="));
    env.push(format!("HOSTNAME={name}"));
}

/// The text of `/etc/hosts`: the lines of `existing` (or the two of
/// localhost), the line of the host name when `hostname` is set, and one
/// line for each `NAME:IP` of `added`.
pub fn hosts_text(existing: Option<&str>, hostname: Option<&str>, added: &[String]) -> String {
    let mut out = match existing.filter(|t| !t.trim().is_empty()) {
        Some(t) if t.ends_with('\n') => t.to_string(),
        Some(t) => format!("{t}\n"),
        None => "127.0.0.1\tlocalhost\n::1\tlocalhost ip6-localhost ip6-loopback\n".to_string(),
    };
    if let Some(n) = hostname {
        out.push_str(&format!("127.0.0.1\t{n}\n"));
    }
    for a in added {
        let (name, ip) = a.split_once(':').unwrap_or((a, ""));
        out.push_str(&format!("{ip}\t{name}\n"));
    }
    out
}

/// Write `/etc/hostname` and `/etc/hosts` of the container's own tree for
/// `--hostname` and `--add-host`; no flag, no write. A link at either
/// name is removed first, so that no write leaves the tree.
pub fn write_tree(rootfs: &Path, hostname: Option<&str>, added: &[String]) -> Result<(), String> {
    if hostname.is_none() && added.is_empty() {
        return Ok(());
    }
    let etc = rootfs.join("etc");
    if !std::fs::symlink_metadata(&etc).is_ok_and(|m| m.is_dir()) {
        return Err("etc is no directory of the tree".into());
    }
    let put = |name: &str, text: &str| -> Result<(), String> {
        let f = etc.join(name);
        match std::fs::remove_file(&f) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(format!("/etc/{name} of the tree: {e}"))
            }
            _ => {}
        }
        std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&f)
            .and_then(|mut o| o.write_all(text.as_bytes()))
            .map_err(|e| format!("/etc/{name} of the tree: {e}"))
    };
    let hosts = etc.join("hosts");
    // A link is no file of the tree: its target can lie outside it.
    let existing = std::fs::symlink_metadata(&hosts)
        .is_ok_and(|m| m.is_file())
        .then(|| std::fs::read(&hosts).ok())
        .flatten()
        .and_then(|b| String::from_utf8(b).ok());
    if let Some(n) = hostname {
        put("hostname", &format!("{n}\n"))?;
    }
    put("hosts", &hosts_text(existing.as_deref(), hostname, added))
}

#[cfg(test)]
#[path = "applied_tests.rs"]
mod tests;
