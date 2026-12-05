//! The ids of `--user` (TODO/interpose.md T-0711, TODO/cli.md T-2261).

use super::*;

/// ⛔ A bare name means the passwd file's primary group, not the uid
/// repeated: the plant is a user whose gid differs from its uid, and
/// the old `(u, u)` answer fails it (TODO/interpose.md T-0711).
/// TODO/cli.md T-2261 (QA-B45-02): a decimal uid with no group takes the
/// group of its entry, and gid 0 where no entry (or no passwd file) has
/// it, as docker. One table: (the image's passwd, `--user`) to the ids, or
/// a refusal. Before, `-u 1000` gave gid 1000 and `-u 4242` gid 4242.
/// TODO/cli.md T-2263 (QA-B46-06): runc's rule for an empty part: an empty
/// user is uid 0 with its entry's group (`:5` is `0:5`), an empty group is
/// no group (`5:` is `5`); an id above 2147483647 refuses. Before, `:5`
/// and `405:` refused with 125. The exit code of a refusal: 126 for
/// `exec`, 125 for `run`, as docker.
#[test]
fn a_user_without_a_group_takes_the_primary_group_of_its_entry() {
    const PW: &str = "root:x:0:0:root:/root:/bin/sh\n\
        # gone:x:4242:7::/:/bin/sh\n\
        app:x:1000:100:app::/bin/sh\n\
        guest:x:405:100:guest:/dev/null:/sbin/nologin\n";
    // (the passwd file or none, `--user`, the ids or a refusal)
    type Row<'a> = (Option<&'a str>, &'a str, Option<(u32, u32)>);
    let rows: [Row; 21] = [
        (Some(PW), "app", Some((1000, 100))),
        (Some(PW), "1000", Some((1000, 100))),
        (Some(PW), "405", Some((405, 100))),
        (Some(PW), "guest", Some((405, 100))),
        (Some(PW), "406", Some((406, 7))),
        (Some(PW), "0", Some((0, 0))),
        (Some(PW), "4242", Some((4242, 0))),
        (Some(PW), "app:wheel", Some((1000, 10))),
        (Some(PW), "1000:100", Some((1000, 100))),
        (Some(PW), "4242:4242", Some((4242, 4242))),
        (None, "1000", Some((1000, 0))),
        (Some(PW), "nobody", None),
        (Some(PW), "app:nogroup", None),
        (Some(PW), "405:", Some((405, 100))),
        (Some(PW), "guest:", Some((405, 100))),
        (Some(PW), ":5", Some((0, 5))),
        (Some(PW), ":wheel", Some((0, 10))),
        (Some(PW), ":", Some((0, 0))),
        (Some(PW), "2147483647", Some((2147483647, 0))),
        (Some(PW), "2147483648", None),
        (Some(PW), "0:99999999999999999999", None),
    ];
    let d = std::env::temp_dir().join(format!("podvm-user-{}", std::process::id()));
    for (passwd, spec, want) in rows {
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("etc")).unwrap();
        if let Some(text) = passwd {
            // A line that is not UTF-8 hides no other entry.
            let bytes = [text.as_bytes(), b"\xffbad:x:406:7::/:/bin/sh\n"].concat();
            std::fs::write(d.join("etc/passwd"), bytes).unwrap();
        }
        std::fs::write(
            d.join("etc/group"),
            "root:x:0:\nusers:x:100:app:\nwheel:x:10:app\n",
        )
        .unwrap();
        let got = resolve_user("run", &d.to_string_lossy(), spec);
        assert_eq!(got.ok(), want, "{spec:?} {}", passwd.is_some());
        if want.is_none() {
            for (verb, code) in [("run", 125), ("create", 125), ("exec", 126)] {
                let got = resolve_user(verb, &d.to_string_lossy(), spec);
                assert_eq!(got, Err(code), "{verb} {spec:?}");
            }
        }
    }
    let _ = std::fs::remove_dir_all(&d);
}

/// TODO/cli.md T-2261: `exec` with no `-u` runs as the user of the run, as
/// docker. One table: the `-u` of the exec and the ids that the record of
/// the run holds, to the uid and gid of the exec. `None` keeps the identity
/// of the caller (today's behaviour for a run that applied no ids, and for a
/// damaged record). Before, each exec with no `-u` dropped the ids of the
/// record and ran as uid 0 on the namespace rung with a range and as root.
#[test]
fn an_exec_with_no_user_runs_as_the_user_of_the_run() {
    const PW: &str = "root:x:0:0:root:/root:/bin/sh\n\
        guest:x:405:100:guest:/dev/null:/sbin/nologin\n\
        memcache:x:11211:11211::/home/memcache:/sbin/nologin\n";
    const ID: &str = "PODVM_IDENTITY";
    const NS: &str = "PODVM_USERNS_IDS";
    // (the `-u` of the exec, the variables of the record, the ids or none)
    type Row<'a> = (
        Option<&'a str>,
        &'a [(&'a str, &'a str)],
        Option<(u32, u32)>,
    );
    let rows: [Row; 12] = [
        // `run -u 405`: each rung records PODVM_IDENTITY.
        (None, &[(ID, "405:100"), (NS, "405:100")], Some((405, 100))),
        (None, &[(ID, "405:100")], Some((405, 100))),
        // The image's USER where the interposer drops to it.
        (None, &[(ID, "11211:11211")], Some((11211, 11211))),
        // The image's USER in a user namespace of one id.
        (None, &[(NS, "11211:11211")], Some((11211, 11211))),
        // A bare uid takes the group of its entry.
        (None, &[(ID, "405")], Some((405, 100))),
        // `exec -u` wins over the run.
        (Some("0"), &[(ID, "405:100")], Some((0, 0))),
        (Some("memcache"), &[(ID, "405:100")], Some((11211, 11211))),
        (Some("guest"), &[], Some((405, 100))),
        // A run that applied no ids, or an older record with none.
        (None, &[], None),
        (None, &[("HOME", "/root")], None),
        // A damaged record gives the old behaviour, not a refusal.
        (None, &[(ID, "guest"), (NS, "")], None),
        (None, &[(ID, "-1:0"), (NS, "405:100")], Some((405, 100))),
    ];
    let d = std::env::temp_dir().join(format!("podvm-exec-user-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("etc")).unwrap();
    std::fs::write(d.join("etc/passwd"), PW).unwrap();
    std::fs::write(d.join("etc/group"), "root:x:0:\nusers:x:100:\n").unwrap();
    let root = d.to_string_lossy().into_owned();
    for (asked, vars, want) in rows {
        let env: Vec<String> = vars.iter().map(|(k, v)| format!("{k}={v}")).collect();
        let got = exec_user(asked, &env).map(|spec| resolve_user("exec", &root, &spec).ok());
        assert_eq!(got, want.map(Some), "{asked:?} {vars:?}");
    }
    let _ = std::fs::remove_dir_all(&d);
}
