use std::os::unix::fs::{MetadataExt, PermissionsExt};

use super::*;

/// TODO/probe.md T-2286: one rule for each row of the plan of uid 0: no
/// value (or `0`, or another word) keeps the identity with no line; `1`
/// takes the lines of root, `START:COUNT` names the range; each defect (a
/// value that is not a range, no line of root, a range from 0, a range
/// outside the namespace, a store that START cannot use) is one line; else
/// the maps `0 START COUNT`, with no line of host uid 0. The old code gave
/// uid 0 no plan for each row.
#[test]
fn uid_0_gets_its_range_only_where_it_asks_and_else_one_line() {
    enum Want {
        Plan(&'static str, &'static str, u64),
        Silent,
        Said(&'static str),
    }
    let initial = "         0          0 4294967295\n";
    let incus = "         0    1000000      65536\n";
    let ok = |_: u32, _: u32| Ok(());
    let far = |u: u32, _: u32| Err(format!("uid {u} cannot reach the store /root/x"));
    let line = |b: &[u8]| Ok(Some(b.to_vec()));
    let colab: &[u8] = b"root:1000000:1000000000\n";
    type Bytes = Result<Option<Vec<u8>>, String>;
    type Store = fn(u32, u32) -> Result<(), String>;
    type Row<'a> = (Option<&'a str>, Bytes, Bytes, &'a str, Store, Want);
    // (the value, subuid, subgid, uid_map, store, the result)
    let rows: Vec<Row> = vec![
        (None, line(colab), line(colab), initial, ok, Want::Silent),
        (
            Some("0"),
            line(colab),
            line(colab),
            initial,
            ok,
            Want::Silent,
        ),
        (
            Some("yes"),
            line(colab),
            line(colab),
            initial,
            ok,
            Want::Silent,
        ),
        (
            Some("1"),
            line(colab),
            line(colab),
            initial,
            ok,
            Want::Plan(
                "0 1000000 1000000000\n",
                "0 1000000 1000000000\n",
                999_999_999,
            ),
        ),
        (
            Some("1"),
            line(b"0:200000:10\n"),
            line(b"root:300000:20\n"),
            initial,
            ok,
            Want::Plan("0 200000 10\n", "0 300000 20\n", 9),
        ),
        (
            Some("400000:65536"),
            Ok(None),
            Ok(None),
            initial,
            ok,
            Want::Plan("0 400000 65536\n", "0 400000 65536\n", 65535),
        ),
        (
            Some("1"),
            line(b"ubuntu:100000:65536\n"),
            line(colab),
            initial,
            ok,
            Want::Said("/etc/subuid has no line of root"),
        ),
        (
            Some("1"),
            Ok(None),
            line(colab),
            initial,
            ok,
            Want::Said("/etc/subuid is missing"),
        ),
        (
            Some("1"),
            line(colab),
            Err("/etc/subgid cannot be read: Permission denied".into()),
            initial,
            ok,
            Want::Said("/etc/subgid cannot be read"),
        ),
        (
            Some("1"),
            line(b"root:\xff:1\n"),
            line(colab),
            initial,
            ok,
            Want::Said("/etc/subuid is not used: a byte that is not UTF-8"),
        ),
        (
            Some("1"),
            line(b"root:0:65536\n"),
            line(colab),
            initial,
            ok,
            Want::Said("starts at 0, so it maps uid 0 of the host"),
        ),
        (
            Some("0:10"),
            Ok(None),
            Ok(None),
            initial,
            ok,
            Want::Said("a START of 0"),
        ),
        (
            Some("1:0"),
            Ok(None),
            Ok(None),
            initial,
            ok,
            Want::Said("a COUNT of 0"),
        ),
        (
            Some("x:10"),
            Ok(None),
            Ok(None),
            initial,
            ok,
            Want::Said("is not START:COUNT"),
        ),
        (
            Some("4294967290:10"),
            Ok(None),
            Ok(None),
            initial,
            ok,
            Want::Said("goes past the last id"),
        ),
        (
            Some("1"),
            line(colab),
            line(colab),
            incus,
            ok,
            Want::Said("lies outside"),
        ),
        (
            Some("1"),
            line(colab),
            line(colab),
            initial,
            far,
            Want::Said("cannot reach the store"),
        ),
    ];
    for (n, (var, subuid, subgid, map, store, want)) in rows.into_iter().enumerate() {
        let got = decide_root(RootFacts {
            ask: ask(var),
            subuid,
            subgid,
            maps: (map, map),
            store: &store,
        });
        match (got, want) {
            (Ok(r), Want::Plan(u, g, top)) => {
                let p = plan_of(r);
                assert_eq!(String::from_utf8_lossy(p.maps.uid_line()), u, "row {n}");
                assert_eq!(String::from_utf8_lossy(p.maps.gid_line()), g, "row {n}");
                assert_eq!(p.top(), top, "row {n}");
                assert!(
                    p.maps.tools().is_none(),
                    "row {n}: host root writes the maps"
                );
                assert!(p.maps.needs_privilege(), "row {n}: setgroups stays allow");
                assert!(
                    !p.maps.uid_line().starts_with(b"0 0 "),
                    "row {n}: host uid 0"
                );
            }
            (Err(Refusal::Silent), Want::Silent) => {}
            (Err(Refusal::Said(w)), Want::Said(part)) => {
                assert!(w.contains(part), "row {n}: {w}");
                assert!(
                    w.starts_with("the subordinate id range of uid 0"),
                    "row {n}: {w}"
                );
                assert!(!w.contains('\n'), "row {n}: one line");
            }
            (got, _) => panic!(
                "row {n}: {}",
                if got.is_ok() { "a plan" } else { "a refusal" }
            ),
        }
    }
}

/// The bits that the kernel checks for a search: the owner's, else the
/// group's, else the others'.
#[test]
fn a_directory_is_searchable_by_the_bits_of_owner_group_or_others() {
    let me = (1_000_000, 1_000_000);
    let rows = [
        (0o700, (0, 0), false),
        (0o711, (0, 0), true),
        (0o755, (0, 0), true),
        (0o750, (0, 1_000_000), true),
        (0o705, (0, 1_000_000), false),
        (0o700, me, true),
        (0o077, me, false),
    ];
    for (mode, owner, want) in rows {
        assert_eq!(searchable(mode, owner, me), want, "{mode:o} {owner:?}");
    }
}

/// A store that does not exist is made for the uid; a store under a
/// directory that the uid cannot search is refused with one line that
/// names the directory.
#[test]
fn the_store_of_the_range_is_made_or_refused_with_one_line() {
    let base = std::env::temp_dir().join(format!("podvm-t2286-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let me = {
        let m = std::fs::metadata(&base).unwrap();
        (m.uid(), m.gid())
    };
    let store = base.join("a/b/store");
    assert_eq!(store_at(&store, me), Ok(()));
    assert_eq!(std::fs::metadata(&store).unwrap().uid(), me.0);
    assert_eq!(store_at(&store, me), Ok(()), "a second time");
    let closed = base.join("closed");
    std::fs::create_dir(&closed).unwrap();
    std::fs::set_permissions(&closed, std::fs::Permissions::from_mode(0o700)).unwrap();
    let other = (me.0.wrapping_add(1), me.1.wrapping_add(1));
    let why = store_at(&closed.join("store"), other).unwrap_err();
    assert!(why.contains("closed has the mode 700"), "{why}");
    assert!(
        !closed.join("store").exists(),
        "nothing made where it is refused"
    );
    let _ = std::fs::remove_dir_all(&base);
}

/// The verbs of the store run in the range; each other verb keeps the ids
/// of the host.
#[test]
fn only_the_verbs_of_the_store_take_the_range_in_a_namespace_of_their_own() {
    let v = |w: &str| -> Vec<String> {
        std::iter::once("podvm")
            .chain(w.split(' '))
            .map(str::to_string)
            .collect()
    };
    let store = [
        "rm c",
        "ps -a",
        "pull img",
        "images",
        "rmi img",
        "container prune -f",
        "container rm c",
        "image ls",
    ];
    for w in store {
        assert!(store_verb(&v(w)), "{w}");
    }
    let other = [
        "run img",
        "create img",
        "start c",
        "exec c true",
        "cp a b",
        "system info",
        "probe",
        "container run img",
        "doctor",
        "",
    ];
    for w in other {
        assert!(!store_verb(&v(w)), "{w}");
    }
}
