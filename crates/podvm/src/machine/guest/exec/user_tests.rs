//! TODO/enter.md T-2302: the user and the `HOME` of `exec` into a run of
//! the incus and machine tiers, and the `HOME` of the run. Docker runs
//! `exec` as `-u`, else as the user of the run; the `HOME` is the one of
//! `exec -e`, else of the image or the run, else the home of that user in
//! `/etc/passwd`. `-u 0` takes the groups of root in the image.
//!
//! * incus: `incus::exec::as_user` on the host, then `guest-exec --user`
//!   in the instance; the run's `HOME` comes from `guest-hold`;
//! * machine: the exec server takes the ids of the run at its start
//!   (`with_server_if`) and the `user` of the request.

use crate::lifecycle::Ids;

/// A tree with the accounts of `nginxinc/nginx-unprivileged:alpine`; a
/// unique name for each call.
fn tree() -> std::path::PathBuf {
    let nonce = crate::machine::guest::init::nonce().unwrap_or_default();
    let d = std::env::temp_dir().join(format!("podvm-t2302-{}-{nonce}", std::process::id()));
    std::fs::create_dir_all(d.join("etc")).unwrap();
    std::fs::write(
        d.join("etc/passwd"),
        "root:x:0:0:root:/root:/bin/sh\n\
         nobody:x:65534:65534:nobody:/:/sbin/nologin\n\
         nginx:x:101:101:nginx:/var/cache/nginx:/sbin/nologin\n",
    )
    .unwrap();
    std::fs::write(
        d.join("etc/group"),
        "root:x:0:root\nwheel:x:10:root\nnginx:x:101:nginx\nwww:x:82:nginx\nnogroup:x:65533:\n",
    )
    .unwrap();
    d
}

fn v(xs: &[&str]) -> Vec<String> {
    xs.iter().map(|s| s.to_string()).collect()
}

/// One row: the user of the run, the `HOME` of the image, the `-u` and
/// the `-e HOME` of `exec`, whether the machine tier holds the row, and
/// the ids (`None`: the ids of the init, root) and the `HOME` of the
/// command, or the exit code of the refusal.
type Row = (
    Option<&'static str>,
    Option<&'static str>,
    Option<&'static str>,
    Option<&'static str>,
    bool,
    Result<(Option<(u32, u32, &'static [u32])>, &'static str), i32>,
);

/// The command file that the host writes for a run of the incus tier: its
/// `env` is `env_for` of the image (with podvm's default `HOME=/root`
/// where the image gives none), and `home_given` says which it is.
fn run_cmd(image_home: Option<&str>, user: Option<&str>) -> crate::incus::Cmd {
    let image: Vec<String> = image_home
        .map(|h| format!("HOME={h}"))
        .into_iter()
        .collect();
    let cmd = crate::incus::Cmd {
        argv: v(&["sleep", "600"]),
        env: podvm_enter::env_for(&image, &[] as &[String]),
        cwd: "/".into(),
        user: user.map(str::to_string),
        home_given: crate::run::home::home_given(&image, &[]),
    };
    crate::incus::Cmd::parse(&cmd.to_json()).unwrap()
}

/// The ids and the `HOME` that an `exec` into an incus instance gets.
fn incus(r: &Row, root: &str) -> Result<(Option<Ids>, String), i32> {
    let (run, image_home, user, exec_home, ..) = *r;
    let run = run_cmd(image_home, run);
    let exec_env: Vec<String> = exec_home.map(|h| format!("HOME={h}")).into_iter().collect();
    let (mut env, _) = crate::incus::exec::exec_env(Some(&run), &exec_env, None);
    let argv = crate::incus::exec::as_user(Some(&run), user, &v(&["id"]), &mut env);
    let home = env.get("HOME").cloned();
    if argv == v(&["id"]) {
        // Root of the run: incusd gives root `/root` where no HOME is sent.
        return Ok((None, home.unwrap_or_else(|| "/root".into())));
    }
    let start = crate::incus::guest_exec::parse(&argv[2..]).unwrap();
    assert_eq!(start.argv, v(&["id"]));
    let given = home.as_ref().is_some_and(|h| !h.is_empty());
    let (ids, got) =
        crate::lifecycle::exec_ids(start.user.unwrap(), root, given).map_err(|e| e.0)?;
    Ok((ids, got.or(home).unwrap()))
}

/// The ids and the `HOME` that an `exec` into a guest of the machine tier
/// gets.
fn machine(r: &Row, root: &str) -> Result<(Option<Ids>, String), i32> {
    let (run, image_home, user, exec_home, ..) = *r;
    let ids = crate::lifecycle::guest_ids("run", run, root).unwrap();
    // The server of `run -d`, as its init line starts it.
    let line = super::with_server_if("mkfifo /podvm-out".into(), true, &ids);
    let mut words = v(&line
        .split_whitespace()
        .skip(3)
        .take_while(|w| *w != ">/dev/null")
        .collect::<Vec<_>>());
    words.push("--".into());
    let at_start = crate::incus::guest_exec::parse(&words).unwrap().ids;
    // The HOME of the run: the export of the init (`run/machine.rs`).
    let image: Vec<String> = image_home
        .map(|h| format!("HOME={h}"))
        .into_iter()
        .collect();
    let mut run_env = image.clone();
    crate::run::home::docker_home(&mut run_env, (&image, &[]), root, run);
    let run_home = run_env
        .iter()
        .find_map(|e| e.strip_prefix("HOME="))
        .unwrap()
        .to_string();
    let exec_env: Vec<String> = exec_home.map(|h| format!("HOME={h}")).into_iter().collect();
    let q = super::request((&v(&["id"]), user), &exec_env, "", super::Mode::default());
    let req = super::serve::parse(q.trim().as_bytes());
    let (ids, home) = super::serve::user_of(&req, at_start.as_ref(), root).map_err(|e| e.0)?;
    Ok((
        ids,
        home.or(exec_home.map(str::to_string)).unwrap_or(run_home),
    ))
}

#[test]
fn an_exec_runs_as_the_user_of_the_run_with_the_home_of_its_user() {
    let d = tree();
    let root = d.to_string_lossy().to_string();
    const NGINX: Option<(u32, u32, &[u32])> = Some((101, 101, &[82]));
    let rows: &[Row] = &[
        // A run of root: as before.
        (None, None, None, None, true, Ok((None, "/root"))),
        // No -u: the user of the run, with its home.
        (
            Some("101"),
            None,
            None,
            None,
            true,
            Ok((NGINX, "/var/cache/nginx")),
        ),
        (
            Some("nginx"),
            None,
            None,
            None,
            true,
            Ok((NGINX, "/var/cache/nginx")),
        ),
        (
            Some("nginx"),
            Some("/srv"),
            None,
            None,
            true,
            Ok((NGINX, "/srv")),
        ),
        (
            Some("nginx"),
            None,
            None,
            Some("/x"),
            true,
            Ok((NGINX, "/x")),
        ),
        // -u wins; root takes its groups of the image.
        (
            Some("nginx"),
            None,
            Some("0"),
            None,
            true,
            Ok((Some((0, 0, &[10])), "/root")),
        ),
        (
            Some("nginx"),
            None,
            Some("root"),
            Some("/x"),
            true,
            Ok((Some((0, 0, &[10])), "/x")),
        ),
        (
            Some("nginx"),
            None,
            Some("nobody"),
            None,
            true,
            Ok((Some((65534, 65534, &[])), "/")),
        ),
        (
            None,
            None,
            Some("nginx"),
            None,
            true,
            Ok((NGINX, "/var/cache/nginx")),
        ),
        (
            None,
            None,
            Some("4242"),
            None,
            true,
            Ok((Some((4242, 0, &[])), "/")),
        ),
        (
            None,
            None,
            Some("1000:2000"),
            None,
            true,
            Ok((Some((1000, 2000, &[])), "/")),
        ),
        // The HOME of the image stays for -u (T-2261); the exec server of
        // a guest cannot tell it from the HOME of the run (remaining).
        (
            Some("nginx"),
            Some("/srv"),
            Some("0"),
            None,
            false,
            Ok((Some((0, 0, &[10])), "/srv")),
        ),
        // A user that the image lacks: docker's code of `exec`.
        (Some("nginx"), None, Some("ghost"), None, true, Err(126)),
        (None, None, Some("nginx:ghost"), None, true, Err(126)),
    ];
    for r in rows {
        let want = r.5.map(|(ids, home)| {
            let ids = ids.map(|(uid, gid, g)| Ids {
                uid,
                gid,
                groups: g.to_vec(),
            });
            (ids, home.to_string())
        });
        assert_eq!(incus(r, &root), want, "incus: {r:?}");
        if r.4 {
            assert_eq!(machine(r, &root), want, "machine: {r:?}");
        }
        // The HOME of the run in an instance (`guest-hold`), where the
        // exec gives none and takes the user of the run.
        if r.2.is_none() && r.3.is_none() {
            let env = crate::incus::command_env(&run_cmd(r.1, r.0), &root);
            assert_eq!(
                env.iter()
                    .rfind(|e| e.starts_with("HOME="))
                    .map(String::as_str),
                want.as_ref()
                    .ok()
                    .map(|w| format!("HOME={}", w.1))
                    .as_deref(),
                "hold: {r:?}"
            );
        }
    }
    let _ = std::fs::remove_dir_all(&d);
}
