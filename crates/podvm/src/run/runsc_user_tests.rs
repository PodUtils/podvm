//! TODO/enter.md T-2280: the ids of the command of a run against each tier
//! that holds `--podvm-init=image`. Docker runs the command as `-u`, else
//! as the `USER` of the image; the init of the image changes PID 1, not the
//! user of the command.
//!
//! * The namespace rung: `run/user_ns.rs::push` gives the supervisor the
//!   ids of `-u`, else of the `USER` (T-1927, T-2002; its own tests).
//! * The runsc tier: this table. The init is root of the sandbox
//!   (`runsc::init::spec`), and `runsc exec` runs the command with these ids.
//! * The machine and incus tiers: the guest runs the command as root. They
//!   refuse `-u` by name (T-1808, T-1854); the last rows pin that.

use super::*;

/// A tree with the accounts of `nginxinc/nginx-unprivileged:alpine`. The
/// name is unique for each call: a pid alone is not unique across PID
/// namespaces.
fn tree() -> std::path::PathBuf {
    let nonce = crate::machine::guest::init::nonce().unwrap_or_default();
    let d = std::env::temp_dir().join(format!("podvm-t2280-{}-{nonce}", std::process::id()));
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

#[test]
fn the_command_of_an_init_of_the_image_runs_as_the_user_of_the_image() {
    let d = tree();
    let root = d.to_string_lossy().to_string();
    // (the init of the image, `-u`, the `USER` of the image, the ids and
    // the supplementary groups, or the exit code of the refusal)
    type Want = Result<((u32, u32), &'static [u32]), i32>;
    let rows: &[(bool, Option<&str>, &str, Want)] = &[
        // The init of the image: `-u`, else the `USER`.
        (true, None, "", Ok(((0, 0), &[10]))),
        (true, None, "nginx", Ok(((101, 101), &[82]))),
        (true, None, "101", Ok(((101, 101), &[82]))),
        (true, None, "1000:2000", Ok(((1000, 2000), &[]))),
        (true, None, "nginx:nogroup", Ok(((101, 65533), &[]))),
        (true, Some("0"), "nginx", Ok(((0, 0), &[10]))),
        (true, Some("nobody"), "nginx", Ok(((65534, 65534), &[]))),
        (true, Some("5"), "nginx", Ok(((5, 0), &[]))),
        (true, None, "ghost", Err(125)),
        (true, Some("ghost"), "nginx", Err(125)),
        // No init: the tree keeps the owners of the extraction, so the
        // `USER` of the image stays uid 0; `-u` holds, also as a name.
        (false, None, "nginx", Ok(((0, 0), &[10]))),
        (false, Some("nginx"), "", Ok(((101, 101), &[82]))),
        (false, Some("1000:100"), "nginx", Ok(((1000, 100), &[]))),
    ];
    for (init, given, image, want) in rows {
        let spec = user_spec(*given, image, *init);
        let got = command_ids("run", spec.as_deref(), &root).map(|ids| {
            let groups = crate::initns::groups::image_groups(&root, ids);
            (ids, groups)
        });
        let case = format!("init {init}, -u {given:?}, USER {image:?}");
        match (&got, want) {
            (Ok((ids, groups)), Ok((w_ids, w_groups))) => {
                assert_eq!((ids, groups.as_slice()), (w_ids, *w_groups), "{case}");
                // `runsc exec` of the command gets the ids and the groups.
                let a = crate::runsc::init::exec_args(
                    std::path::Path::new("/s"),
                    "id",
                    Some((*ids, groups)),
                    "/",
                    &[],
                    &["id".to_string()],
                );
                let mut want_args = vec![format!("--user={}:{}", ids.0, ids.1)];
                want_args.extend(groups.iter().map(|g| format!("--additional-gids={g}")));
                assert_eq!(&a[3..3 + want_args.len()], &want_args[..], "{case}");
            }
            (Err(code), Err(w)) => assert_eq!(code, w, "{case}"),
            _ => panic!("{case}: {got:?} against {want:?}"),
        }
    }
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_guest_tiers_refuse_a_user_by_name_with_the_init_of_the_image() {
    let v = |xs: &[&str]| xs.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let o = parse(
        "run",
        &v(&["--podvm-init=image", "-u", "nginx", "img", "id"]),
    )
    .unwrap();
    assert!(super::machine::unhonoured_flags(&o).contains(&"--user"));
    assert!(super::machine::incus_unhonoured(&o).contains(&"--user"));
    let o = parse("run", &v(&["--podvm-init=image", "img", "id"])).unwrap();
    assert!(!super::machine::unhonoured_flags(&o).contains(&"--user"));
}
