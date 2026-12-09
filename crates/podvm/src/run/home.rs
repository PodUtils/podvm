//! OT-04 of the fourth outside pass (TODO/enter.md T-1986): the home of the
//! user of the run is writable on the userland rung.
//!
//! On a rung with no user namespace the payload runs as the host user, the
//! owner of the tree, not as uid 0, so a directory of mode 0550 denies it
//! the write that uid 0 of the image has. Fedora 42's `/root` is such a
//! directory, and `dnf` writes `$HOME/.local/state`. The home gets the
//! owner's write bit, in the container's own copy of the tree (T-1709);
//! each other mode stays the image's.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

/// The guest path of the home of the run: `HOME` of `env`, else `/root`,
/// as `pod-enter` sets it.
pub(super) fn home_of(env: &[String]) -> String {
    env.iter()
        .rev()
        .find_map(|e| e.strip_prefix("HOME="))
        .filter(|h| h.starts_with('/'))
        .unwrap_or("/root")
        .to_string()
}

/// TODO/cli.md T-2260 (QA-B44-05): docker's `HOME` for the user `spec`
/// (`--user`, else the image's `USER`, else uid 0) in the text of the
/// image's `/etc/passwd`: the home of the entry, else `/`. runc's
/// `setupUser` gives it so. A numeric user is found by its uid, a name by
/// its name; the part after `:` (the group) does not change it. An entry
/// with an empty or relative home gives `/`.
pub(super) fn passwd_home(passwd: Option<&str>, spec: &str) -> String {
    let user = spec.split(':').next().unwrap_or("").trim();
    let user = if user.is_empty() { "0" } else { user };
    let numeric = user.bytes().all(|b| b.is_ascii_digit());
    passwd
        .unwrap_or("")
        .lines()
        .filter(|l| !l.starts_with(['#', '+', '-']))
        .map(|l| l.split(':').collect::<Vec<_>>())
        .filter(|f| f.len() >= 7)
        .find(|f| {
            if numeric {
                f[2].parse::<u32>().ok() == user.parse::<u32>().ok()
            } else {
                f[0] == user
            }
        })
        .map(|f| f[5])
        .filter(|h| h.starts_with('/'))
        .unwrap_or("/")
        .to_string()
}

/// The environment of a run: `env_for` of the image's `Env` and `-e`, with
/// docker's `HOME` for `--user`, else the image's `USER` (TODO/cli.md
/// T-2260, QA-B44-05). The record of the run keeps whether the image or
/// `-e` gave `HOME`, for `exec -u` (TODO/cli.md T-2261, QA-B45-01).
pub(super) fn run_env(
    config: &podvm_image::oci::RunConfig,
    o: &mut super::Opts,
    rootfs: &str,
) -> Vec<String> {
    o.hardening.home_given = Some(home_given(&config.env, &o.env));
    let mut env = podvm_enter::env_for(&config.env, &o.env);
    let spec = o.user.as_deref().unwrap_or(&config.user);
    docker_home(&mut env, (&config.env, &o.env), rootfs, Some(spec));
    env
}

/// The most bytes of the image's `/etc/passwd` that podvm reads for `HOME`.
const PASSWD_MOST: u64 = 16 << 20;

/// True where the image's `Env` (`image`) or `-e` (`caller`) gives `HOME`:
/// the last entry of that name decides, as in `env_for`. An empty value is
/// not a value (runc then takes the home of the entry); a bare `HOME` (no
/// `=`) is the caller's, and stays.
pub(super) fn home_given(image: &[String], caller: &[String]) -> bool {
    image
        .iter()
        .chain(caller)
        .rfind(|e| *e == "HOME" || e.starts_with("HOME="))
        .is_some_and(|e| e != "HOME=")
}

/// TODO/cli.md T-2260 (QA-B44-05): set `HOME` in `env` as docker does where
/// the image and `-e` give none: the home of `spec`'s entry in the image's
/// `/etc/passwd` (resolved in the tree `rootfs`), else `/`. Before,
/// pod-enter's default `/root` stood for each user.
pub(crate) fn docker_home(
    env: &mut Vec<String>,
    (image, caller): (&[String], &[String]),
    rootfs: &str,
    spec: Option<&str>,
) {
    if home_given(image, caller) {
        return;
    }
    let home = home_at(rootfs, spec);
    env.retain(|e| e != "HOME" && !e.starts_with("HOME="));
    env.push(format!("HOME={home}"));
}

/// [`passwd_home`] of `spec` (`None`: uid 0) in the `/etc/passwd` of the
/// tree `rootfs`; `/` in an instance or a guest (TODO/enter.md T-2302).
pub(crate) fn home_at(rootfs: &str, spec: Option<&str>) -> String {
    use std::io::Read;
    let maps = podvm_enter::userland::Maps::of_root(rootfs);
    let mut bytes = Vec::new();
    let read = podvm_enter::confine::host_resolved(&maps, "/etc/passwd")
        .and_then(|p| std::fs::File::open(p).ok())
        .and_then(|f| f.take(PASSWD_MOST).read_to_end(&mut bytes).ok());
    let text = read.map(|_| String::from_utf8_lossy(&bytes).into_owned());
    passwd_home(text.as_deref(), spec.unwrap_or(""))
}

/// TODO/cli.md T-2261 (QA-B45-01, QA-B45-05): the `HOME` and the `TERM`
/// of an `exec` into a container. `env` holds the environment of the run
/// and the `-e` of the exec (`caller`). Where `--user` of the exec names a
/// user and the record says that neither the image nor the run gave
/// `HOME` (`recorded` is `Some(false)`), the exec gets the home of that
/// user's entry, as [`docker_home`] gives it for a run. A `HOME` of the
/// exec's `-e` wins. A record of an older podvm (`None`) keeps the `HOME`
/// of the run. `-t` gives `TERM=xterm` where `env` has no `TERM`, as
/// docker's `exec -t`.
pub(crate) fn exec_env(
    env: &mut Vec<String>,
    (recorded, caller): (Option<bool>, &[String]),
    rootfs: &str,
    user: Option<&str>,
    tty: bool,
) {
    if let (Some(false), Some(spec)) = (recorded, user) {
        docker_home(env, (&[], caller), rootfs, Some(spec));
    }
    tty_term(tty, env);
}

/// TODO/cli.md T-2061: docker gives `-t` the word `xterm` for `TERM` where
/// neither the image nor `-e` sets one.
pub(super) fn tty_term(tty: bool, env: &mut Vec<String>) {
    if tty && !env.iter().any(|e| e == "TERM" || e.starts_with("TERM=")) {
        env.push("TERM=xterm".to_string());
    }
}

/// On the userland rung, give the home of the run the owner's write bit
/// in the tree `rootfs`. A home that is no directory, a link, or a path
/// with `..` stays as it is: nothing out of the tree changes.
pub(super) fn writable(entered: podvm_probe::select::Rung, rootfs: &str, env: &[String]) {
    if entered == podvm_probe::select::Rung::Userland {
        give(rootfs, env);
    }
}

fn give(rootfs: &str, env: &[String]) {
    let home = home_of(env);
    if home.split('/').any(|c| c == "..") {
        return;
    }
    let p = Path::new(rootfs).join(home.trim_start_matches('/'));
    // A link at any name of the path could leave the tree.
    let mut at = Path::new(rootfs).to_path_buf();
    for c in Path::new(home.trim_start_matches('/')).components() {
        at.push(c);
        match std::fs::symlink_metadata(&at) {
            Ok(m) if !m.file_type().is_symlink() => {}
            _ => return,
        }
    }
    let Ok(m) = std::fs::symlink_metadata(&p) else {
        return;
    };
    let mode = m.permissions().mode();
    if m.is_dir() && mode & 0o200 == 0 {
        let _ = std::fs::set_permissions(&p, std::fs::Permissions::from_mode(mode | 0o200));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_home_of_the_run_gets_the_owners_write_bit_and_nothing_else() {
        let d = std::env::temp_dir().join(format!("podvm-t1986-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        for sub in ["root", "home/u", "etc"] {
            std::fs::create_dir_all(d.join(sub)).unwrap();
        }
        std::os::unix::fs::symlink("/etc", d.join("home/l")).unwrap();
        let set = |p: &str, m: u32| {
            std::fs::set_permissions(d.join(p), std::fs::Permissions::from_mode(m)).unwrap()
        };
        let mode = |p: &str| std::fs::metadata(d.join(p)).unwrap().permissions().mode() & 0o777;
        set("root", 0o550);
        set("home/u", 0o500);
        set("etc", 0o555);
        let r = d.to_string_lossy().to_string();
        give(&r, &[]);
        assert_eq!(mode("root"), 0o750, "the default home, /root");
        give(&r, &["HOME=/home/u".into()]);
        assert_eq!(mode("home/u"), 0o700);
        // A link, a path with .., and a missing home change nothing.
        give(&r, &["HOME=/home/l".into()]);
        give(&r, &["HOME=/home/u/../../etc".into()]);
        give(&r, &["HOME=/none".into()]);
        assert_eq!(mode("etc"), 0o555);
        assert_eq!(home_of(&["HOME=rel".into()]), "/root");
        for p in ["root", "home/u", "etc"] {
            set(p, 0o755);
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    /// TODO/cli.md T-2260 (QA-B44-05): docker's `HOME`. One table: (the
    /// user, the image's `/etc/passwd` or none, the image's `Env`, `-e`) to
    /// the `HOME` of the payload. Before, each user got `/root`.
    #[test]
    fn home_is_the_users_entry_else_slash_and_a_given_value_wins() {
        const PW: &str = "root:x:0:0:root:/root:/bin/sh\n\
            # c:x:1000:1000::/no:/bin/sh\n\
            app:x:1001:1001:App:/home/app:/bin/sh\n\
            rel:x:1002:1002::home/rel:/bin/sh\n\
            short:x:1003:1003\n";
        type Row<'a> = (
            Option<&'a str>,
            Option<&'a str>,
            &'a [&'a str],
            &'a [&'a str],
            &'a str,
        );
        let rows: [Row; 15] = [
            (Some("1000"), Some(PW), &[], &[], "/"),
            (Some("1001"), Some(PW), &[], &[], "/home/app"),
            (Some("app"), Some(PW), &[], &[], "/home/app"),
            (Some("app:0"), Some(PW), &[], &[], "/home/app"),
            (Some("1001:1001"), Some(PW), &[], &[], "/home/app"),
            (Some("nobody"), Some(PW), &[], &[], "/"),
            (Some("1002"), Some(PW), &[], &[], "/"),
            (Some("1003"), Some(PW), &[], &[], "/"),
            (None, Some(PW), &[], &[], "/root"),
            (Some(""), Some(PW), &[], &[], "/root"),
            (None, None, &[], &[], "/"),
            (Some("1000"), Some(PW), &[], &["HOME=/x"], "/x"),
            (Some("1001"), Some(PW), &["HOME=/img"], &[], "/img"),
            (
                Some("1001"),
                Some(PW),
                &["HOME=/img"],
                &["HOME="],
                "/home/app",
            ),
            (Some("1001"), Some(PW), &[], &["HOME"], "HOME"),
        ];
        let d = std::env::temp_dir().join(format!("podvm-t2260-{}", std::process::id()));
        for (user, passwd, image, caller, want) in rows {
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(d.join("etc")).unwrap();
            if let Some(text) = passwd {
                std::fs::write(d.join("etc/passwd"), text).unwrap();
            }
            let v = |xs: &[&str]| xs.iter().map(|x| x.to_string()).collect::<Vec<_>>();
            let (image, caller) = (v(image), v(caller));
            let mut env = podvm_enter::env_for(&image, &caller);
            docker_home(&mut env, (&image, &caller), &d.to_string_lossy(), user);
            let homes: Vec<_> = env.iter().filter(|e| e.starts_with("HOME")).collect();
            let want = if want == "HOME" {
                want.to_string()
            } else {
                format!("HOME={want}")
            };
            assert_eq!(homes, [&want], "{user:?} {passwd:?} {image:?} {caller:?}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    /// TODO/cli.md T-2261 (QA-B45-01, QA-B45-05): the `HOME` and the
    /// `TERM` of an `exec`. One table: (whether the record says the image
    /// or the run gave `HOME`, the environment of the run, `-e` of the
    /// exec, `-u` of the exec, `-t`) to the `HOME` and the `TERM` of the
    /// command. Before, each `exec -u` kept `HOME=/root` and `exec -t`
    /// gave no `TERM`.
    #[test]
    fn exec_gives_the_home_of_its_user_and_term_of_a_tty() {
        const PW: &str = "root:x:0:0:root:/root:/bin/sh\n\
            daemon:x:2:2:daemon:/sbin:/sbin/nologin\n\
            guest:x:405:100:guest:/dev/null:/sbin/nologin\n";
        type Row<'a> = (
            Option<bool>,
            &'a [&'a str],
            &'a [&'a str],
            Option<&'a str>,
            bool,
            &'a str,
            Option<&'a str>,
        );
        let root: &[&str] = &["HOME=/root"];
        let rows: [Row; 13] = [
            (
                Some(false),
                root,
                &[],
                Some("405"),
                false,
                "/dev/null",
                None,
            ),
            (Some(false), root, &[], Some("daemon"), false, "/sbin", None),
            (Some(false), root, &[], Some("4242:4242"), false, "/", None),
            (Some(false), root, &[], Some("1000"), false, "/", None),
            (Some(false), root, &[], Some("0"), false, "/root", None),
            (
                Some(false),
                &["HOME=/dev/null"],
                &[],
                None,
                false,
                "/dev/null",
                None,
            ),
            (
                Some(false),
                root,
                &["HOME=/x"],
                Some("405"),
                false,
                "/x",
                None,
            ),
            (
                Some(false),
                root,
                &["HOME="],
                Some("405"),
                false,
                "/dev/null",
                None,
            ),
            (
                Some(true),
                &["HOME=/given"],
                &[],
                Some("405"),
                false,
                "/given",
                None,
            ),
            (None, root, &[], Some("405"), false, "/root", None),
            (Some(false), root, &[], None, true, "/root", Some("xterm")),
            (
                Some(false),
                root,
                &["TERM=vt100"],
                None,
                true,
                "/root",
                Some("vt100"),
            ),
            (
                Some(false),
                &["HOME=/root", "TERM=dumb"],
                &[],
                None,
                true,
                "/root",
                Some("dumb"),
            ),
        ];
        let d = std::env::temp_dir().join(format!("podvm-t2261-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("etc")).unwrap();
        std::fs::write(d.join("etc/passwd"), PW).unwrap();
        let v = |xs: &[&str]| xs.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        for (recorded, run, caller, user, tty, home, term) in rows {
            let caller = v(caller);
            let mut env = podvm_enter::env_for(&v(run), &caller);
            exec_env(
                &mut env,
                (recorded, &caller),
                &d.to_string_lossy(),
                user,
                tty,
            );
            let last = |k: &str| {
                env.iter()
                    .rev()
                    .find_map(|e| e.strip_prefix(k).map(str::to_string))
            };
            let what = format!("{recorded:?} {run:?} {caller:?} {user:?} {tty}");
            assert_eq!(last("HOME=").as_deref(), Some(home), "{what}");
            assert_eq!(last("TERM=").as_deref(), term, "{what}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }

    /// TODO/cli.md T-2061: `-t` sets `TERM=xterm` where nothing sets it.
    #[test]
    fn a_tty_gets_term_xterm_unless_the_caller_set_one() {
        // (tty, the environment before, the environment after)
        let rows: [(bool, &[&str], &[&str]); 5] = [
            (true, &[], &["TERM=xterm"]),
            (true, &["A=1"], &["A=1", "TERM=xterm"]),
            (true, &["TERM=vt100"], &["TERM=vt100"]),
            (true, &["TERM"], &["TERM"]),
            (false, &["A=1"], &["A=1"]),
        ];
        for (tty, before, after) in rows {
            let mut env: Vec<String> = before.iter().map(|s| s.to_string()).collect();
            tty_term(tty, &mut env);
            assert_eq!(env, after, "{tty} {before:?}");
        }
    }
}
