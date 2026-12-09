//! The ids of `--user UID[:GID]` in the image (TODO/interpose.md T-0711,
//! TODO/cli.md T-2261, T-2263), as runc's `GetExecUser` gives them.

/// Resolve `--user UID[:GID]` against the image, for T-0711.
///
/// Either side is a decimal id or a name from the image's own files: the
/// missing group means the user's own, as docker resolves it. A name that
/// the image does not have refuses, naming what was asked for rather than
/// running as somebody unintended.
///
/// TODO/cli.md T-2261 (QA-B45-02): a decimal uid with no group takes the
/// primary group of its entry in the image's passwd file, and gid 0 where
/// no entry has that uid, as runc's `GetExecUser` does (`-u 405` on
/// alpine gives `gid=100(users)`, `-u 1000` gives `gid=0(root)`). Before,
/// the uid stood for the gid.
///
/// TODO/cli.md T-2263 (QA-B46-06): the rest of `GetExecUser` (moby/sys
/// `user`): an empty user is uid 0 with the primary group of its entry
/// (`-u :5` is `0:5`), an empty group is no group (`-u 5:` is `-u 5`), and
/// an id above 2147483647 refuses. A refusal says docker's words. Its exit
/// code is docker's: 125 for `run` and `create` (the start of the
/// container fails), 126 for `exec` (the exec does not start).
pub fn resolve_user(verb: &str, rootfs: &str, spec: &str) -> Result<(u32, u32), i32> {
    user_ids(rootfs, spec).map_err(|line| {
        eprintln!("podvm {verb}: {line}");
        user_refusal_code(verb)
    })
}

/// [`resolve_user`] with no line and no code: the refusal is its line
/// after `podvm VERB: `, for a caller that is not a verb of the host (the
/// start of a command in an incus instance, TODO/enter.md T-2295).
pub fn user_ids(rootfs: &str, spec: &str) -> Result<(u32, u32), String> {
    // runc's range of an id (`maxID` of moby/sys `user`).
    const MAX_ID: u64 = (1 << 31) - 1;
    fn digits(s: &str) -> bool {
        !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit())
    }
    /// A decimal id in runc's range; `None` for a name or an id above it.
    fn num(s: &str) -> Option<u32> {
        let n = digits(s).then(|| s.parse::<u64>().ok()).flatten()?;
        u32::try_from(n).ok().filter(|&n| u64::from(n) <= MAX_ID)
    }
    /// The text of `name` in the tree: at most 16 MiB, with each byte that
    /// is not UTF-8 replaced, so that one bad line does not hide the rest.
    fn text(rootfs: &str, name: &str) -> Option<String> {
        use std::io::Read;
        let mut bytes = Vec::new();
        std::fs::File::open(format!("{rootfs}/{name}"))
            .ok()?
            .take(16 << 20)
            .read_to_end(&mut bytes)
            .ok()?;
        Some(String::from_utf8_lossy(&bytes).into_owned())
    }
    /// The `UID` and primary `GID` of the first entry of the image's own
    /// passwd file whose name is `want`, or whose uid is `want` where
    /// `by_uid`: fields 2 and 3 past the name. An entry that is not there
    /// is `None`, not zero.
    fn passwd(rootfs: &str, want: &str, by_uid: Option<u32>) -> Option<(u32, u32)> {
        let text = text(rootfs, "etc/passwd")?;
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut fields = line.split(':');
            let name = fields.next();
            fields.next();
            let ids = fields
                .next()
                .and_then(|u| u.trim().parse::<u32>().ok())
                .zip(fields.next().and_then(|g| g.trim().parse::<u32>().ok()));
            let hit = match by_uid {
                Some(u) => ids.is_some_and(|(x, _)| x == u),
                None => name == Some(want),
            };
            if hit {
                return ids;
            }
        }
        None
    }
    /// The id for `want` in the image's own group file: field 2 past the
    /// name. A name that is not there is `None`, not zero.
    fn lookup(rootfs: &str, want: &str) -> Option<u32> {
        let text = text(rootfs, "etc/group")?;
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let mut fields = line.split(':');
            if fields.next() != Some(want) {
                continue;
            }
            fields.next()?;
            return fields.next()?.trim().parse().ok();
        }
        None
    }
    let (user, group) = match spec.split_once(':') {
        Some((u, g)) => (u, (!g.is_empty()).then_some(g)),
        None => (spec, None),
    };
    let refuse = |why: String| Err(format!("--user {spec}: {why}"));
    if [Some(user), group]
        .into_iter()
        .flatten()
        .any(|s| digits(s) && num(s).is_none())
    {
        return refuse(format!("uids and gids must be in range 0-{MAX_ID}"));
    }
    // ⭐ A bare name means that user's own primary group from the image's
    // passwd file, not the uid repeated: the two agree on most images and
    // differ exactly where inventing one would run as somebody unintended.
    // T-2261 (QA-B45-02): a decimal uid takes its entry's group, else 0.
    // T-2263 (QA-B46-06): an empty user is uid 0.
    let user = if user.is_empty() { "0" } else { user };
    let (uid, primary) = match num(user) {
        Some(u) => (u, passwd(rootfs, user, Some(u)).map_or(0, |(_, g)| g)),
        None => match passwd(rootfs, user, None) {
            Some(ids) => ids,
            None => {
                return refuse(format!(
                    "unable to find user {user}: no matching entries in passwd file"
                ))
            }
        },
    };
    let gid = match group {
        Some(g) => match num(g).or_else(|| lookup(rootfs, g)) {
            Some(g) => g,
            None => {
                return refuse(format!(
                    "unable to find group {g}: no matching entries in group file"
                ))
            }
        },
        None => primary,
    };
    Ok((uid, gid))
}

/// TODO/cli.md T-2263 (QA-B46-06): the exit code of a `--user` that the
/// image cannot resolve, as docker gives it: `exec` 126 (the daemon of
/// docker 28.1 and before sets 126 on an exec that does not start; docker
/// 28.2 refuses the exec create with 1), each other verb 125 (`docker run`
/// maps a start error with neither "not found" nor "permission denied" to
/// 125).
pub fn user_refusal_code(verb: &str) -> i32 {
    if verb == "exec" {
        126
    } else {
        podvm_image::error::EXIT_FLAG_ERROR
    }
}
