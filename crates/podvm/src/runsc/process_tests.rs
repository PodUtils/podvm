use super::*;
use podvm_enter::caps::{names_of, CapSet};

fn job(user: (u32, u32), caps: CapSet) -> Job<'static> {
    Job {
        verb: "run",
        store_root: Path::new("/store"),
        rootfs: Path::new("/r"),
        argv: vec!["grep".into(), "Cap".into()],
        env: vec!["A=b".into()],
        workdir: String::new(),
        stdin: None,
        volumes: &[],
        ro: &[],
        read_only: false,
        user,
        groups: vec![4],
        init: Some("m".into()),
        caps,
        applied: Default::default(),
    }
}

/// The command takes the capability sets of docker for its user and its
/// run, not those of the init: the set of the run is the bounding set; only
/// uid 0 holds it as permitted and effective; none is inheritable or
/// ambient. One table over the options of the run.
#[test]
fn the_command_takes_the_capability_sets_of_the_run() {
    let docker = CapSet::DOCKER;
    let table: [(&str, (u32, u32), CapSet, bool); 7] = [
        ("default, root", (0, 0), docker, true),
        ("cap-add NET_ADMIN, root", (0, 0), docker.with(12), true),
        ("cap-drop CHOWN, root", (0, 0), docker.without(0), true),
        ("cap-drop ALL, root", (0, 0), CapSet::EMPTY, true),
        ("privileged, root", (0, 0), CapSet::ALL, true),
        ("default, -u 101", (101, 101), docker, false),
        ("privileged, -u 101", (101, 0), CapSet::ALL, false),
    ];
    for (what, user, caps, held) in table {
        let p = command(&job(user, caps));
        let c = &p["capabilities"];
        let names = serde_json::json!(names_of(caps));
        assert_eq!(c["bounding"], names, "{what}: bounding");
        let own = if held { names } else { serde_json::json!([]) };
        assert_eq!(c["effective"], own, "{what}: effective");
        assert_eq!(c["permitted"], own, "{what}: permitted");
        assert_eq!(c["inheritable"], serde_json::json!([]), "{what}");
        assert_eq!(c["ambient"], serde_json::json!([]), "{what}");
        assert_eq!(p["user"]["uid"], user.0, "{what}");
        assert_eq!(p["args"], serde_json::json!(["grep", "Cap"]), "{what}");
        assert_eq!(p["cwd"], "/", "{what}");
    }
    assert_eq!(
        exec_args(Path::new("/s"), "i", Path::new("/b/p.json")),
        [
            "--rootless",
            "--root=/s",
            "exec",
            "--process=/b/p.json",
            "i"
        ]
    );
}
