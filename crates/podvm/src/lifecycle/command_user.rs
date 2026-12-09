//! TODO/enter.md T-2280, T-2294, T-2295: the user of the command of a run
//! whose PID 1 is the init of the image, one rule for the runsc, machine,
//! pvm and incus tiers.
//!
//! * [`command_spec`]: which `--user` the command takes;
//! * [`command_ids`] and [`ids_of`]: its uid, gid and supplementary groups
//!   in the files of the image, as runc's `GetExecUser` and `login` give
//!   them;
//! * [`Ids::words`] and [`parse_ids`], [`parse_groups`]: the arguments
//!   `--ids UID:GID --groups GID,GID` of the podvm in a guest
//!   (`guest-init`, T-2002; `guest-exec`);
//! * [`crate::initns::join::take_ids`]: the change of the ids in a child
//!   before its `execve`.

/// The ids of a command: the uid, the primary gid and the supplementary
/// groups (the primary group is not in `groups`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Ids {
    pub uid: u32,
    pub gid: u32,
    pub groups: Vec<u32>,
}

impl Ids {
    /// True for uid 0 and gid 0 with no supplementary group: the command
    /// keeps the ids of the init that starts it, as on the namespace rung
    /// (`initns::host_args`). Root with the groups of the image (`-u 0`)
    /// takes them, as in docker (TODO/enter.md T-2302).
    pub fn root(&self) -> bool {
        (self.uid, self.gid) == (0, 0) && self.groups.is_empty()
    }

    /// The arguments of the podvm in a guest, each after a space:
    /// ` --ids UID:GID`, then ` --groups GID,GID` where there are groups.
    /// Empty for [`Ids::root`].
    pub fn words(&self) -> String {
        if self.root() {
            return String::new();
        }
        let mut w = format!(" --ids {}:{}", self.uid, self.gid);
        if !self.groups.is_empty() {
            let list: Vec<String> = self.groups.iter().map(u32::to_string).collect();
            w.push_str(&format!(" --groups {}", list.join(",")));
        }
        w
    }

    /// The list of `setgroups`: the primary group first, as `login` does.
    pub fn list(&self) -> Vec<u32> {
        std::iter::once(self.gid)
            .chain(self.groups.iter().copied())
            .collect()
    }
}

/// The `--user` of the command, or `None` (uid 0). `-u` wins, as in
/// docker. Else, with the init of the image as PID 1 (`init`), the `USER`
/// of the image: the init changes PID 1, not the user of the command. With
/// no init, the tiers that call this keep uid 0 for the `USER` of the
/// image (the runsc tier: its tree keeps the owners of the extraction; the
/// machine and incus tiers refuse `-u` with podvm's own init, T-1808,
/// T-1854).
pub fn command_spec(given: Option<&str>, image_user: &str, init: bool) -> Option<String> {
    given
        .map(str::to_string)
        .or_else(|| (init && !image_user.is_empty()).then(|| image_user.to_string()))
}

/// The ids of `spec` in the tree `rootfs` ([`user_ids`](super::user_ids):
/// a name or a number, with an optional group), with the supplementary
/// groups of the image ([`crate::initns::image_groups`]). `None` is uid 0
/// with the groups of root. The refusal is one line after `podvm VERB: `,
/// with docker's words.
pub fn ids_of(spec: Option<&str>, rootfs: &str) -> Result<Ids, String> {
    let (uid, gid) = match spec {
        None => (0, 0),
        Some(s) => super::user_ids(rootfs, s)?,
    };
    let groups = crate::initns::image_groups(rootfs, (uid, gid));
    Ok(Ids { uid, gid, groups })
}

/// [`ids_of`] for a verb of the host: the refusal goes to stderr, and the
/// code is docker's ([`super::user_refusal_code`]: 125 for `run`).
pub fn command_ids(verb: &str, spec: Option<&str>, rootfs: &str) -> Result<Ids, i32> {
    ids_of(spec, rootfs).map_err(|line| {
        eprintln!("podvm {verb}: {line}");
        super::user_refusal_code(verb)
    })
}

/// [`command_ids`] for a guest (the machine and pvm tiers): no `--user`
/// keeps the ids of the init ([`Ids::root`]), as [`crate::incus::Cmd::ids`]
/// does in an instance (TODO/enter.md T-2302).
pub fn guest_ids(verb: &str, spec: Option<&str>, rootfs: &str) -> Result<Ids, i32> {
    match spec {
        None => Ok(Ids::default()),
        Some(_) => command_ids(verb, spec, rootfs),
    }
}

/// TODO/enter.md T-2302: the ids of the `--user` of an `exec` in the
/// files of the tree `root` (`/` in an incus instance or a guest of the
/// machine tier), `None` for root with no group, and the `HOME` of that
/// user where the exec gives none (`home_given` false). The refusal of a
/// user that the image lacks is docker's: its line and the code of `exec`.
pub type ExecUser = (Option<Ids>, Option<String>);

/// See [`ExecUser`].
pub fn exec_ids(spec: &str, root: &str, home_given: bool) -> Result<ExecUser, (i32, String)> {
    let ids = ids_of(Some(spec), root).map_err(|l| (super::user_refusal_code("exec"), l))?;
    let home = (!home_given).then(|| crate::run::home::home_at(root, Some(spec)));
    Ok(((!ids.root()).then_some(ids), home))
}

/// The value of `--ids UID:GID`.
pub fn parse_ids(v: &str) -> Result<(u32, u32), String> {
    v.split_once(':')
        .and_then(|(u, g)| Some((u.parse().ok()?, g.parse().ok()?)))
        .ok_or(format!("--ids takes UID:GID, not {v:?}"))
}

/// The value of `--groups GID,GID`.
pub fn parse_groups(v: &str) -> Result<Vec<u32>, String> {
    v.split(',')
        .map(|g| g.parse::<u32>())
        .collect::<Result<Vec<u32>, _>>()
        .map_err(|_| format!("--groups takes GID,GID, not {v:?}"))
}
