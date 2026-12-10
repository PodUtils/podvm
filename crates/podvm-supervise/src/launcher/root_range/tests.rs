use super::*;

/// TODO/probe.md T-2286: one rule for each row of the value of the record:
/// a range `START:COUNT` with START and COUNT of 1 or more and the last id
/// under `u32::MAX` goes to the plan, and is taken out of the environment;
/// each other value stops the run with one line; no value is no range.
#[test]
fn the_range_of_the_record_is_taken_or_refused_with_one_line() {
    let r = |start, count| Some(Range { start, count });
    let rows = [
        (Some("1000000:65536"), Ok(r(1_000_000, 65536))),
        (Some("1:1"), Ok(r(1, 1))),
        (None, Ok(None)),
        (Some("0:65536"), Err(())),
        (Some("1000000:0"), Err(())),
        (Some("4294967290:10"), Err(())),
        (Some("+1:2"), Err(())),
        (Some("1000000"), Err(())),
        (Some(""), Err(())),
    ];
    for (v, want) in rows {
        let mut env = vec!["A=1".to_string()];
        env.extend(v.map(|v| format!("{ROOT_RANGE_VAR}={v}")));
        let got = take(&mut env);
        assert!(
            !env.iter().any(|e| e.starts_with(ROOT_RANGE_VAR)),
            "{v:?}: the payload does not see it"
        );
        match (got, want) {
            (Ok(g), Ok(w)) => assert_eq!(g, w, "{v:?}"),
            (Err(line), Err(())) => {
                assert!(line.contains("is not START:COUNT"), "{line}");
                assert_eq!(line.lines().count(), 1, "{line}");
            }
            (got, _) => panic!("{v:?}: {got:?}"),
        }
        if let Ok(Some(range)) = want {
            assert_eq!(
                entry(range),
                format!("{ROOT_RANGE_VAR}={}", v.unwrap_or(""))
            );
        }
    }
}

/// One rule: an id of the image under START and under COUNT becomes
/// START+X; an id at START or above (a tree that a run gave the range
/// before) and an id outside the range stay.
#[test]
fn an_id_of_the_image_moves_into_the_range_once() {
    let r = Range {
        start: 1_000_000,
        count: 65536,
    };
    let colab = Range {
        start: 1_000_000,
        count: 1_000_000_000,
    };
    let rows = [
        (r, 0, 1_000_000),
        (r, 42, 1_000_042),
        (r, 65535, 1_065_535),
        (r, 65536, 65536),
        (r, 1_000_000, 1_000_000),
        (r, 1_001_234, 1_001_234),
        (colab, 0, 1_000_000),
        (colab, 999_999, 1_999_999),
        (colab, 1_000_000, 1_000_000),
    ];
    for (range, x, want) in rows {
        assert_eq!(shifted(x, range), want, "{range:?} {x}");
        assert_eq!(
            shifted(shifted(x, range), range),
            want,
            "{range:?} {x}: once"
        );
    }
}

/// The walk gives each entry of a tree to the range, keeps the setuid bit
/// of a regular file, follows no link, and a second walk changes nothing.
/// It needs the right to give a file away: a caller that is not uid 0 gets
/// the one line of the refusal.
#[test]
fn the_tree_goes_to_the_range_and_keeps_its_setuid_bit() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let mut b = [0u8; 8];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| std::io::Read::read_exact(&mut f, &mut b))
        .unwrap();
    let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
    let base = std::env::temp_dir().join(format!("podvm-t2286-{hex}"));
    std::fs::create_dir(&base).unwrap();
    let outside = base.join("outside");
    std::fs::write(&outside, "x").unwrap();
    let root = base.join("rootfs");
    std::fs::create_dir_all(root.join("bin")).unwrap();
    std::fs::write(root.join("bin/su"), "x").unwrap();
    std::fs::set_permissions(root.join("bin/su"), std::fs::Permissions::from_mode(0o4755)).unwrap();
    std::os::unix::fs::symlink(&outside, root.join("link")).unwrap();
    let r = Range {
        start: 1_000_000,
        count: 65536,
    };
    let me = std::fs::metadata(&base).unwrap().uid();
    let got = shift_tree(&root, r);
    if me != 0 {
        let line = got.unwrap_err();
        assert!(
            line.contains("EPERM") && line.lines().count() == 1,
            "{line}"
        );
        let _ = std::fs::remove_dir_all(&base);
        return;
    }
    assert_eq!(got, Ok(4), "the root, bin, bin/su and the link itself");
    let su = std::fs::metadata(root.join("bin/su")).unwrap();
    assert_eq!((su.uid(), su.gid()), (1_000_000, 1_000_000));
    assert_eq!(su.mode() & 0o7777, 0o4755);
    assert_eq!(
        std::fs::symlink_metadata(root.join("link")).unwrap().uid(),
        1_000_000
    );
    assert_eq!(
        std::fs::metadata(&outside).unwrap().uid(),
        0,
        "no link followed"
    );
    assert_eq!(shift_tree(&root, r), Ok(0), "a second walk");
    let _ = std::fs::remove_dir_all(&base);
}
