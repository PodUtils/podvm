//! TODO/cli.md T-2303: the flags of `run` that the runsc and unkernel tiers
//! apply: `--hostname`, `--add-host`, `--ulimit` and `--security-opt
//! no-new-privileges`. The tiers share the bundle of [`super::spec`], and
//! the files of the container's own tree that hold the name and the hosts.

use std::path::Path;

use podvm_complete::{net, Kind, Root};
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

/// Write `/etc/hostname` and `/etc/hosts` of the container's own tree for
/// `--hostname` and `--add-host`; no flag, no write. The text and the
/// writes are those of `pod-rootfs` (`net::write_hostname`,
/// `net::write_hosts`; podcrates `v0.93.0`, PodUtils/podvm#815): the lines
/// of a regular `/etc/hosts` of the image stay, a link at either name is
/// replaced and never followed, no path leaves the tree, and a name that is
/// not one word is refused. The completion rewrites each file of a tree,
/// which these tiers do not want (T-2303).
pub fn write_tree(rootfs: &Path, hostname: Option<&str>, added: &[String]) -> Result<(), String> {
    if hostname.is_none() && added.is_empty() {
        return Ok(());
    }
    let root = Root::open(rootfs).map_err(|e| e.to_string())?;
    if root.kind("etc").map_err(|e| e.to_string())? != Kind::Dir {
        return Err("etc is no directory of the tree".into());
    }
    if let Some(n) = hostname {
        net::write_hostname(&root, n).map_err(|e| format!("/etc/hostname of the tree: {e}"))?;
    }
    net::write_hosts(&root, hostname, added, true)
        .map(drop)
        .map_err(|e| format!("/etc/hosts of the tree: {e}"))
}

#[cfg(test)]
#[path = "applied_tests.rs"]
mod tests;
