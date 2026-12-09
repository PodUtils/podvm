//! TODO/enter.md T-2280, T-2294, T-2295: the ids of the command of a run
//! against each tier that holds `--podvm-init=image`. Docker runs the
//! command as `-u`, else as the `USER` of the image; the init of the image
//! changes PID 1, not the user of the command. One rule
//! (`lifecycle::command_spec`, `lifecycle::ids_of`) serves each tier:
//!
//! * the namespace rung: `run/user_ns.rs::push` gives the supervisor the
//!   ids of `-u`, else of the `USER` (T-1927, T-2002; its own tests);
//! * runsc: `runsc exec --user= --additional-gids=` (the init is root of
//!   the sandbox);
//! * machine and pvm, with the root in the initramfs or in a held init:
//!   `guest-init --ids --groups`; with systemd of the image as PID 1 of the
//!   guest: `guest-exec --ids --groups`;
//! * incus (`run -d`, `create`): the `user` of `/.podvm/cmd`, which podvm
//!   in the instance resolves against the same files.
//!
//! With podvm's own init, the machine and incus tiers run the command as
//! root and refuse `-u` by name (T-1808, T-1854); the runsc tier honours
//! `-u` and keeps uid 0 for the `USER` of the image.

use super::*;
use crate::lifecycle::Ids;
use crate::machine::guest::init;

/// A tree with the accounts of `nginxinc/nginx-unprivileged:alpine`. The
/// name is unique for each call: a pid alone is not unique across PID
/// namespaces.
fn tree() -> std::path::PathBuf {
    let nonce = crate::machine::guest::init::nonce().unwrap_or_default();
    let d = std::env::temp_dir().join(format!("podvm-t2294-{}-{nonce}", std::process::id()));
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

/// The ids that the guest of `tier` gives the command of `ids`, read back
/// from what podvm hands it; `None` where the command keeps root.
fn in_the_guest(tier: &str, ids: &Ids, spec: Option<&str>, root: &str) -> Vec<Option<Ids>> {
    let argv = v(&["id"]);
    let back = |words: &str, guest_init: bool| -> Option<Ids> {
        let mut a: Vec<String> = words.split_whitespace().map(str::to_string).collect();
        if a.is_empty() {
            return None;
        }
        a.extend(v(&["--", "id"]));
        if guest_init {
            let s = crate::initns::parse(&a).unwrap();
            let (uid, gid) = s.ids?;
            return Some(Ids {
                uid,
                gid,
                groups: s.groups,
            });
        }
        crate::incus::guest_exec::parse(&a).unwrap().ids
    };
    let words = ids.words();
    match tier {
        "runsc" => {
            let a = crate::runsc::init::exec_args(
                std::path::Path::new("/s"),
                "id",
                Some(((ids.uid, ids.gid), &ids.groups)),
                "/",
                &[],
                &argv,
            );
            let mut want = vec![format!("--user={}:{}", ids.uid, ids.gid)];
            want.extend(ids.groups.iter().map(|g| format!("--additional-gids={g}")));
            assert_eq!(&a[3..3 + want.len()], &want[..]);
            vec![Some(ids.clone())]
        }
        "machine" | "pvm" => {
            let s = init::script("n", &argv, &[], "/", false, &[], None, None);
            let fresh = init::image_init_of(s.clone(), true, ids).unwrap();
            let gi = "/podvm/podvm guest-init";
            assert!(
                fresh.contains(&format!(
                    "{gi}{words} --cgroup auto --cwd \"$PWD\" -- \"$@\""
                )),
                "{fresh}"
            );
            let pid1 = init::with_ids(s.clone(), ids, false).unwrap();
            let ex = format!("/podvm/podvm guest-exec{words} -- \"$@\"");
            assert_eq!(pid1.contains(&ex), !words.is_empty(), "{pid1}");
            assert_eq!(pid1 == s, words.is_empty());
            let job = |held| init::job("n", &argv, &[], "/", &[], None, None, held);
            let held = init::with_ids(job(init::Held::Ns), ids, true).unwrap();
            assert!(held.contains(&format!("{gi}{words} --attach")), "{held}");
            let systemd = init::with_ids(job(init::Held::Pid1), ids, false).unwrap();
            assert_eq!(systemd.contains(&ex), !words.is_empty(), "{systemd}");
            vec![back(&words, true), back(&words, false)]
        }
        "incus" => {
            let c = crate::incus::Cmd {
                argv,
                env: Vec::new(),
                cwd: "/".into(),
                user: spec.map(str::to_string),
                home_given: true,
            };
            let c = crate::incus::Cmd::parse(&c.to_json()).unwrap();
            vec![c.ids(root).unwrap()]
        }
        _ => unreachable!("{tier}"),
    }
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
        (true, None, "4242", Ok(((4242, 0), &[]))),
        (true, None, "1000:2000", Ok(((1000, 2000), &[]))),
        (true, None, "nginx:nogroup", Ok(((101, 65533), &[]))),
        (true, Some("0"), "nginx", Ok(((0, 0), &[10]))),
        (true, Some("nobody"), "nginx", Ok(((65534, 65534), &[]))),
        (true, Some("5"), "nginx", Ok(((5, 0), &[]))),
        (true, None, "ghost", Err(125)),
        (true, Some("ghost"), "nginx", Err(125)),
        (true, Some("nginx:ghost"), "", Err(125)),
        // podvm's own init: the `USER` of the image stays uid 0; `-u`
        // holds on the runsc tier, also as a name.
        (false, None, "nginx", Ok(((0, 0), &[10]))),
        (false, Some("nginx"), "", Ok(((101, 101), &[82]))),
        (false, Some("1000:100"), "nginx", Ok(((1000, 100), &[]))),
    ];
    for (init, given, image, want) in rows {
        for tier in ["runsc", "machine", "pvm", "incus"] {
            let case = format!("{tier}: init {init}, -u {given:?}, USER {image:?}");
            let mut a = vec![format!("--podvm-tier={tier}")];
            if *init {
                a.push("--podvm-init=image".into());
            }
            if tier == "incus" {
                a.push("-d".into()); // the init holds on an instance that stays
            }
            if let Some(g) = given {
                a.extend(["-u".to_string(), g.to_string()]);
            }
            a.extend(v(&["img", "id"]));
            let o = parse("run", &a).unwrap_or_else(|c| panic!("{case}: parse gave {c}"));
            // With podvm's own init, a guest tier refuses `-u` by name.
            let guest = tier != "runsc";
            let refused = guest && super::machine::incus_unhonoured(&o).contains(&"--user");
            let named = super::machine::unhonoured_flags(&o).contains(&"--user");
            assert_eq!(named, !init && given.is_some(), "{case}");
            assert_eq!(refused, guest && named, "{case}");
            if refused {
                continue;
            }
            let spec = super::user_of(tier, &o, image);
            let got = match guest {
                true => crate::lifecycle::guest_ids("run", spec.as_deref(), &root),
                false => crate::lifecycle::command_ids("run", spec.as_deref(), &root),
            };
            // T-2302: with no user a guest keeps the ids of its init.
            let want = match want {
                Ok(_) if guest && spec.is_none() => Ok(((0, 0), &[][..])),
                w => *w,
            };
            let ids = match (&got, want) {
                (Ok(ids), Ok((w_ids, w_groups))) => {
                    let pair = ((ids.uid, ids.gid), ids.groups.as_slice());
                    assert_eq!(pair, (w_ids, w_groups), "{case}");
                    ids
                }
                (Err(code), Err(w)) => {
                    assert_eq!(*code, w, "{case}");
                    // In an incus instance the start refuses with the line.
                    let c = crate::incus::Cmd {
                        user: spec.clone(),
                        ..crate::incus::Cmd::parse(b"{}").unwrap()
                    };
                    let line = c.ids(&root).unwrap_err();
                    assert!(line.contains("unable to find"), "{case}: {line}");
                    continue;
                }
                _ => panic!("{case}: {got:?} against {want:?}"),
            };
            // The ids reach the command: root with no group keeps the ids of
            // the guest's init; each other user, and `-u 0` with the groups
            // of root (T-2302), has its ids and groups there.
            for back in in_the_guest(tier, ids, spec.as_deref(), &root) {
                let want = (tier == "runsc" || !ids.root()).then(|| ids.clone());
                assert_eq!(back, want, "{case}");
                if *given == Some("0") {
                    let groups = back.as_ref().map(|b| &b.groups[..]);
                    assert_eq!(groups, Some(&[10][..]), "{case}: -u 0 takes root's groups");
                }
            }
        }
    }
    let _ = std::fs::remove_dir_all(&d);
}
