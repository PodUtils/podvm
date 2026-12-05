//! The ids of `--user` (TODO/interpose.md T-0711, TODO/cli.md T-2261).

use super::*;

/// ⛔ A bare name means the passwd file's primary group, not the uid
/// repeated: the plant is a user whose gid differs from its uid, and
/// the old `(u, u)` answer fails it (TODO/interpose.md T-0711).
/// TODO/cli.md T-2261 (QA-B45-02): a decimal uid with no group takes the
/// group of its entry, and gid 0 where no entry (or no passwd file) has
/// it, as docker. One table: (the image's passwd, `--user`) to the ids, or
/// a refusal. Before, `-u 1000` gave gid 1000 and `-u 4242` gid 4242.
#[test]
fn a_user_without_a_group_takes_the_primary_group_of_its_entry() {
    const PW: &str = "root:x:0:0:root:/root:/bin/sh\n\
        # gone:x:4242:7::/:/bin/sh\n\
        app:x:1000:100:app::/bin/sh\n\
        guest:x:405:100:guest:/dev/null:/sbin/nologin\n";
    // (the passwd file or none, `--user`, the ids or a refusal)
    type Row<'a> = (Option<&'a str>, &'a str, Option<(u32, u32)>);
    let rows: [Row; 14] = [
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
        (Some(PW), "405:", None),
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
        let got = resolve_user("run", &d.to_string_lossy(), spec).ok();
        assert_eq!(got, want, "{spec:?} {}", passwd.is_some());
    }
    let _ = std::fs::remove_dir_all(&d);
}
