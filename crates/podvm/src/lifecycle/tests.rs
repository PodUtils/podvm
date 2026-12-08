use super::*;
use podvm_enter::userland::Maps;

/// TODO/enter.md T-1407. The maps table is set on a userland run, a
/// caller-supplied value is scrubbed first, and the banner names the
/// anchoring; `--unsafe-host-paths` opts out and the banner names the
/// opt-in instead.
#[test]
fn userland_env_anchors_paths_or_names_the_opt_out() {
    use podvm_enter::userland::{Family, MAPS_VAR};
    let env = vec![format!("{MAPS_VAR}=/:evil"), "PATH=/bin".to_string()];
    let mut err = Vec::new();
    let ue = userland_env(
        "run",
        &Maps::of_root("/store/rootfs"),
        env,
        Family::Loader,
        false,
        &mut err,
    )
    .unwrap();
    assert!(err.is_empty(), "{}", String::from_utf8_lossy(&err));
    assert_eq!(
        ue.env
            .iter()
            .filter(|e| e.starts_with("PODVM_MAPS="))
            .count(),
        1,
        "{:?}",
        ue.env
    );
    assert!(
        ue.env.iter().any(|e| e == "PODVM_MAPS=/:/store/rootfs"),
        "{:?}",
        ue.env
    );
    assert!(!ue.unsafe_paths);
    assert!(ue.banner.contains("PODVM_MAPS"), "{}", ue.banner);
    // T-1648: the opt-in's host-root line goes to the writer at once, so
    // the quiet default cannot hide it, and the banner does not repeat it.
    let mut err = Vec::new();
    let ue = userland_env(
        "run",
        &Maps::of_root("/store/rootfs"),
        vec!["PATH=/bin".to_string()],
        Family::Memfd,
        true,
        &mut err,
    )
    .unwrap();
    assert!(
        !ue.env.iter().any(|e| e.starts_with("PODVM_MAPS=")),
        "{:?}",
        ue.env
    );
    assert!(ue.unsafe_paths);
    let err = String::from_utf8(err).unwrap();
    assert_eq!(err, format!("{HOST_PATHS_LINE}\n"));
    assert!(err.contains("--unsafe-host-paths"), "{err}");
    assert!(!ue.banner.contains("--unsafe-host-paths"), "{}", ue.banner);
    // A rootfs the table cannot spell refuses rather than rewriting
    // nothing: an empty table on this rung is a silent host write.
    assert_eq!(
        userland_env(
            "run",
            &Maps::of_root("relative"),
            vec![],
            Family::Loader,
            false,
            &mut std::io::sink()
        )
        .unwrap_err(),
        podvm_image::error::EXIT_RUNTIME_ERROR
    );
}

/// TODO/enter.md T-1653. Each volume joins the table after the root
/// pair, and under `--unsafe-host-paths` the table keeps the volumes
/// without the root pair. The banner names each volume as a rewrite.
#[test]
fn userland_env_adds_one_pair_for_each_volume() {
    use podvm_enter::userland::{Family, Volume};
    let vols = [Volume {
        guest: "/data".to_string(),
        host: "/host/dir".to_string(),
    }];
    let ue = userland_env(
        "run",
        &Maps::new(&podvm_enter::NAMES, "/store/rootfs", &vols).unwrap(),
        vec![],
        Family::Loader,
        false,
        &mut std::io::sink(),
    )
    .unwrap();
    assert!(
        ue.env
            .iter()
            .any(|e| e == "PODVM_MAPS=/:/store/rootfs,/data:/host/dir"),
        "{:?}",
        ue.env
    );
    assert!(
        ue.banner.contains("-v /host/dir:/data is a path rewrite"),
        "{}",
        ue.banner
    );
    let ue = userland_env(
        "run",
        &Maps::new(&podvm_enter::NAMES, "/store/rootfs", &vols).unwrap(),
        vec![],
        Family::Loader,
        true,
        &mut std::io::sink(),
    )
    .unwrap();
    assert!(
        ue.env.iter().any(|e| e == "PODVM_MAPS=/data:/host/dir"),
        "{:?}",
        ue.env
    );
}

/// TODO/enter.md T-1409. `PODVM_GUEST_EXE_FORCE=1` rides only the
/// loader family beside an already-set `PODVM_GUEST_EXE`, exact `"1"`,
/// named once on the banner; a stale value is scrubbed first and the
/// memfd family never sees it.
#[test]
fn userland_env_forces_the_guest_exe_only_beside_the_loader() {
    use podvm_enter::userland::Family;
    let exe = format!("{}=/bin/prog", podvm_enter::ladder::GUEST_EXE_VAR);
    let ue = userland_env(
        "run",
        &Maps::of_root("/store/rootfs"),
        vec![exe.clone(), "PODVM_GUEST_EXE_FORCE=0".to_string()],
        Family::Loader,
        false,
        &mut std::io::sink(),
    )
    .unwrap();
    assert_eq!(
        ue.env
            .iter()
            .filter(|e| e.starts_with("PODVM_GUEST_EXE_FORCE="))
            .count(),
        1,
        "{:?}",
        ue.env
    );
    assert!(
        ue.env.iter().any(|e| e == "PODVM_GUEST_EXE_FORCE=1"),
        "{:?}",
        ue.env
    );
    assert!(ue.banner.contains("PODVM_GUEST_EXE"), "{}", ue.banner);
    // No guest exe set: no force, even on the loader family.
    let ue = userland_env(
        "run",
        &Maps::of_root("/store/rootfs"),
        vec![],
        Family::Loader,
        false,
        &mut std::io::sink(),
    )
    .unwrap();
    assert!(
        !ue.env
            .iter()
            .any(|e| e.starts_with("PODVM_GUEST_EXE_FORCE=")),
        "{:?}",
        ue.env
    );
    // The memfd family never carries it, guest exe or not.
    let ue = userland_env(
        "run",
        &Maps::of_root("/store/rootfs"),
        vec![exe],
        Family::Memfd,
        false,
        &mut std::io::sink(),
    )
    .unwrap();
    assert!(
        !ue.env
            .iter()
            .any(|e| e.starts_with("PODVM_GUEST_EXE_FORCE=")),
        "{:?}",
        ue.env
    );
}

/// TODO/image.md T-1418. The store-exec gate passes where a created
/// file executes and refuses naming the path where the probe cannot
/// run. The `no` verdict itself is the image crate's to prove; what
/// this pins is that the gate calls it and maps its answers.
#[test]
#[cfg(unix)]
fn store_exec_passes_where_a_created_file_executes() {
    let d = std::env::temp_dir().join(format!("podvm-storexec-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    assert!(ensure_store_exec("run", &d).is_ok());
    assert_eq!(
        ensure_store_exec("run", &d.join("absent")),
        Err(podvm_image::error::EXIT_RUNTIME_ERROR)
    );
    let _ = std::fs::remove_dir_all(&d);
}

/// TODO/enter.md T-1411. The detached refusal names the blocking
/// call and every affected verb, so a caller learns what would lift
/// it rather than just what failed. The loader drive is named beside
/// it, because that family runs instead of refusing.
#[test]
fn the_detached_refusal_names_the_blocking_call_and_the_verbs() {
    let s = detached_userland_refusal("start", "memfd");
    assert!(s.contains("spawn_selected"), "{s}");
    assert!(s.contains("spawn_userland"), "{s}");
    assert!(s.contains("memfd"), "{s}");
    for v in ["run -d", "create", "start"] {
        assert!(s.contains(v), "{s}");
    }
}

#[test]
fn lifecycle_usage_strings_are_plain_ascii() {
    // TODO/cli.md T-1336: `ps`, `logs`, `restart` and `cp` usages
    // print on every `--help`; a glyph there is unrenderable bytes
    // in an automated caller's stream.
    let text = [PS_USAGE, LOGS_USAGE, RESTART_USAGE, CP_USAGE].concat();
    let bad = text.bytes().filter(|b| *b > 0x7F).count();
    assert_eq!(bad, 0, "lifecycle usage carries {bad} non-ASCII bytes");
}

/// TODO/cli.md T-2100 (OR-B41-17): a usage that offers `--podvm-tier
/// incus` names each other flag of its synopsis that the incus tier
/// refuses, or says which one it takes. `stop -t` was offered and refused.
#[test]
fn a_usage_with_the_incus_tier_names_the_flags_it_refuses() {
    let served = crate::incus::verbs::served;
    // `logs` of the incus tier refuses --tail only (`incus::logs`).
    let logs: &[&str] = &["-f", "--follow", "--limit-bytes"];
    let cases: [(&str, &str, &[&str]); 4] = [
        ("ps", PS_USAGE, served("ps")),
        ("rm", RM_USAGE, served("rm")),
        ("stop", STOP_USAGE, served("stop")),
        ("logs", LOGS_USAGE, logs),
    ];
    for (verb, usage, takes) in cases {
        let synopsis: Vec<&str> = usage
            .lines()
            .take_while(|l| !l.trim().is_empty())
            .filter(|l| l.starts_with("usage:") || l.starts_with("       "))
            .flat_map(|l| l.split(|c: char| c.is_whitespace() || "[]|=".contains(c)))
            .filter(|w| w.starts_with('-') && *w != "--podvm-tier")
            .collect();
        assert!(!synopsis.is_empty(), "{verb}: no flag read");
        let at = usage
            .find("\n  --podvm-tier incus")
            .unwrap_or_else(|| panic!("{verb}: no line of the incus tier"));
        let rest = &usage[at + 3..];
        let para = rest.find("\n  -").map_or(rest, |n| &rest[..n]);
        let only = takes.first().map(|f| format!("it takes {f} only"));
        let squeezed = para.split_whitespace().collect::<Vec<_>>().join(" ");
        for f in synopsis.iter().filter(|f| !takes.contains(f)) {
            assert!(
                para.contains(f) || only.as_ref().is_some_and(|o| squeezed.contains(o)),
                "{verb}: {f} is in the usage and the incus tier refuses it: {para:?}"
            );
        }
    }
}

#[test]
fn a_container_path_is_split_from_a_plain_one() {
    assert_eq!(
        split("web:/etc/hosts"),
        Some(("web".into(), "/etc/hosts".into()))
    );
    assert_eq!(split("/etc/hosts"), None);
    // ⚠ A path with a colon in it is not a container reference.
    assert_eq!(split("/tmp/a:b"), None);
    assert_eq!(split("web:"), None);
}

#[test]
fn a_signal_is_taken_by_name_or_number_and_never_defaulted() {
    assert_eq!(signal_number("TERM"), Some(15));
    assert_eq!(signal_number("SIGKILL"), Some(9));
    assert_eq!(signal_number("9"), Some(9));
    // ⛔ Refused rather than defaulted: sending the wrong signal is not
    // something a caller can notice afterwards.
    assert_eq!(signal_number("NOPE"), None);
    assert_eq!(signal_number("0"), None);
    assert_eq!(signal_number("999"), None);
}

mod command_width;
mod emulate;
mod exec_fields; // TODO/cli.md T-2087
mod fields_and_copy;
// TODO/image.md T-1768, TODO/cli.md T-1772.
mod copy_more;
mod cp_root; // TODO/cli.md T-2087
mod native;
mod other_store; // TODO/cli.md T-2289
mod residual;
mod run_config; // TODO/cli.md T-2261
mod script;
mod user_ids; // TODO/cli.md T-2261

/// T-1691 (issue 215, call C12): `stop -t` takes whole seconds; zero is a
/// valid grace, and an overflow or a non-number is refused.
#[test]
fn the_stop_grace_is_checked_seconds_and_zero_is_valid() {
    assert_eq!(grace_of("0").ok(), Some(0));
    assert_eq!(grace_of("1").ok(), Some(1000));
    assert_eq!(grace_of("10").ok(), Some(10_000));
    assert_eq!(grace_of("").ok(), None);
    assert_eq!(grace_of("abc").ok(), None);
    assert_eq!(grace_of("-1").ok(), None);
    assert_eq!(grace_of("18446744073709551615").ok(), None);
    // TODO/cli.md T-2108 (OR-B42-08): `-t -1` is refused with its own line,
    // in each spelling that `expand` gives; no other value and no other
    // position is taken for it.
    let a = |s: &[&str]| s.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    for yes in [
        &["-t", "-1", "c"][..],
        &["c", "--time", "-1"],
        &["--timeout", "-1", "c"],
    ] {
        let line = wait_forever(&a(yes)).unwrap_or_default();
        assert!(
            line.contains("wait for ever") && line.contains("-t 3600"),
            "{yes:?}: {line}"
        );
    }
    for no in [
        &["-t", "1", "c"][..],
        &["c", "-1"],
        &["-1"],
        &["-t"],
        &["-t", "-2", "c"],
    ] {
        assert_eq!(wait_forever(&a(no)), None, "{no:?}");
    }
}

/// PodUtils/podvm#495 (TODO/cli.md T-2088): a link target under the root
/// of the container goes as the path of the container, also where the
/// root is given through a link; each other target goes as it is.
#[test]
fn a_link_target_under_the_root_goes_as_the_path_of_the_container() {
    use std::path::Path;
    let dir = std::env::temp_dir().join(format!("podvm-guest-of-{}", std::process::id()));
    let root = dir.join("tree/rootfs");
    std::fs::create_dir_all(&root).unwrap();
    let alias = dir.join("alias");
    std::os::unix::fs::symlink(dir.join("tree"), &alias).unwrap();
    let real = root.canonicalize().unwrap();
    let under = |r: &Path, rest: &str| r.join(rest).display().to_string();
    for (given_root, target, want) in [
        (root.clone(), under(&root, "tmp/f"), "/tmp/f".to_string()),
        (root.clone(), root.display().to_string(), "/".to_string()),
        (
            alias.join("rootfs"),
            under(&real, "tmp/f"),
            "/tmp/f".to_string(),
        ),
        (root.clone(), "/tmp/f".to_string(), "/tmp/f".to_string()),
        (
            root.clone(),
            "../lib/x.so".to_string(),
            "../lib/x.so".to_string(),
        ),
        (
            root.clone(),
            under(&dir, "tree/rootfs2/x"),
            under(&dir, "tree/rootfs2/x"),
        ),
        (
            Path::new("/").to_path_buf(),
            "/tmp/f".to_string(),
            "/tmp/f".to_string(),
        ),
    ] {
        let got = copy_tree::guest_of(Path::new(&target), &given_root);
        assert_eq!(got, Path::new(&want), "{given_root:?} {target}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
