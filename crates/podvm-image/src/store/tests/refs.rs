use super::*;

#[test]
fn a_tag_points_at_the_same_manifest_without_copying_a_blob() {
    let _serialised = STORE_TESTS.lock().unwrap_or_else(|e| e.into_inner());
    let s = scratch("tag");
    let r = record("docker.io/library/alpine", Some("latest"), 13);
    s.put_record(r.clone()).unwrap();
    let tagged = s.tag("alpine:latest", "myalpine:v1").unwrap();
    assert_eq!(tagged.digest, r.digest);
    // ⚠ docker's normalisation, not a shortcut: a single-component name
    // is a hub `library/` repository whichever verb produced it, and
    // `display_repository` is what turns it back into `myalpine`.
    assert_eq!(tagged.repository, "docker.io/library/myalpine");
    assert_eq!(tagged.display_repository(), "myalpine");
    assert_eq!(s.list().unwrap().len(), 2);
    // Removing one name leaves the other and its blobs.
    s.remove("alpine:latest").unwrap();
    assert_eq!(s.find("myalpine:v1").unwrap().len(), 1);
    let _ = std::fs::remove_dir_all(s.root());
}

#[test]
fn tagging_something_a_digest_names_is_refused() {
    let _serialised = STORE_TESTS.lock().unwrap_or_else(|e| e.into_inner());
    let s = scratch("tagdigest");
    s.put_record(record("docker.io/library/alpine", Some("latest"), 17))
        .unwrap();
    let e = s
        .tag("alpine:latest", &format!("x@sha256:{}", "0".repeat(64)))
        .unwrap_err();
    // ⚠ 1 and not 125: an invalid reference is refused AFTER the flags
    // parsed, and docker's own code for that is 1 (T-0802).
    assert_eq!(e.exit_code(), crate::error::EXIT_CLI_ERROR);
    let _ = std::fs::remove_dir_all(s.root());
}

/// TODO/cli.md T-2100 (OR-B41-11): `tag` takes docker's bounds of a
/// reference (`Reference::parse` of podcrates `v0.87.0`, T-1426,
/// PodUtils/podvm#678): a name of at most 255 characters, a tag of at most
/// 128 that starts with a letter, a digit or `_`, and path components of
/// docker's grammar. One table: each refusal exits 1, names its bound or
/// its part, and writes no record.
#[test]
fn tag_takes_the_bounds_of_a_reference_of_docker() {
    let _serialised = STORE_TESTS.lock().unwrap_or_else(|e| e.into_inner());
    let s = scratch("tagbounds");
    s.put_record(record("docker.io/library/alpine", Some("latest"), 23))
        .unwrap();
    // The name counts the domain and the path: `docker.io/library/` is not
    // written, so `localhost/` + 245 is 255 characters.
    let name_255 = format!("localhost/{}", "a".repeat(245));
    let name_256 = format!("localhost/{}", "a".repeat(246));
    let long = "a".repeat(5000);
    let tag_128 = format!("x:{}", "t".repeat(128));
    let tag_129 = format!("x:{}", "t".repeat(129));
    // (target, the words of the refusal, or None where it is taken)
    let rows: [(&str, Option<&str>); 9] = [
        (&name_255, None),
        (&tag_128, None),
        (&name_256, Some("256")),
        (&long, Some("5000")),
        (&tag_129, Some("129")),
        ("x:.t", Some("tag")),
        ("x:-t", Some("tag")),
        ("-a", Some("-a")),
        ("a..b", Some("a..b")),
    ];
    for (target, refused) in rows {
        let got = s.tag("alpine:latest", target);
        match refused {
            None => {
                got.unwrap_or_else(|e| panic!("{target}: {e}"));
            }
            Some(words) => {
                let e = got.expect_err(target);
                assert_eq!(e.exit_code(), crate::error::EXIT_CLI_ERROR, "{target}: {e}");
                assert!(e.to_string().contains(words), "{target}: {words:?} in {e}");
            }
        }
    }
    assert_eq!(s.list().unwrap().len(), 3, "the source and the two taken");
    let _ = std::fs::remove_dir_all(s.root());
}

#[test]
fn re_pulling_one_tag_replaces_its_record_rather_than_adding_a_second() {
    let _serialised = STORE_TESTS.lock().unwrap_or_else(|e| e.into_inner());
    let s = scratch("retag");
    s.put_record(record("docker.io/library/alpine", Some("latest"), 19))
        .unwrap();
    let mut moved = record("docker.io/library/alpine", Some("latest"), 19);
    moved.digest = Digest::of(b"the tag moved").to_string();
    s.put_record(moved.clone()).unwrap();
    let got = s.find("alpine:latest").unwrap();
    assert_eq!(got.len(), 1);
    assert_eq!(got[0].digest, moved.digest);
    let _ = std::fs::remove_dir_all(s.root());
}

#[test]
fn an_image_is_found_by_tag_by_digest_and_by_docker_short_id() {
    let _serialised = STORE_TESTS.lock().unwrap_or_else(|e| e.into_inner());
    let s = scratch("find");
    let r = record("docker.io/library/alpine", Some("latest"), 23);
    s.put_record(r.clone()).unwrap();
    assert_eq!(s.find("alpine").unwrap().len(), 1);
    assert_eq!(s.find("alpine:latest").unwrap().len(), 1);
    assert_eq!(s.find(&format!("alpine@{}", r.digest)).unwrap().len(), 1);
    let short = &r.config_digest.trim_start_matches("sha256:")[..12];
    assert_eq!(s.find(short).unwrap().len(), 1);
    assert!(s.find("alpine:3.20").unwrap().is_empty());
    let _ = std::fs::remove_dir_all(s.root());
}

#[test]
fn an_index_written_by_a_later_podvm_is_refused_rather_than_reinterpreted() {
    let _serialised = STORE_TESTS.lock().unwrap_or_else(|e| e.into_inner());
    let d = std::env::temp_dir().join(format!("podvm-store-{}-future", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(
        d.join(INDEX_FILE),
        format!("{{\"podvm_store\":{},\"images\":[]}}", INDEX_VERSION + 1),
    )
    .unwrap();
    let e = Store::open(&d).unwrap_err();
    assert!(format!("{e}").contains("newer podvm"), "{e}");
    let _ = std::fs::remove_dir_all(&d);
}

/// TODO/cli.md T-2180 (QA-B42-18) and T-2251 (QA-B43-01): the root of the
/// store for each shape of `HOME` (unset, empty, relative, absolute), each
/// entry of the uid in the user database (an absolute home, a relative
/// home, none) and each variable that names the store (none,
/// `PODVM_STORE`, `XDG_DATA_HOME`). One rule: a variable first, then an
/// absolute `HOME`, then the home of the entry; with none of them one
/// error that names the uid and the cure. Before T-2251, the last case ran
/// the probe, which asked for this root again: the recursion ended at the
/// guard page of the stack. Never `$TMPDIR` (the corpus's shipped default
/// at `references/VHSgunzo__memfd-exec/tree/src/executable.rs:580-584`).
#[test]
fn the_store_root_is_a_variable_a_home_or_one_error_that_names_the_uid() {
    use std::ffi::OsString;
    let homes: [Option<&str>; 4] = [None, Some(""), Some("rel"), Some("/h")];
    let entries: [Option<&str>; 3] = [Some("/home/u"), Some("relative"), None];
    let named: [Option<(&str, &str)>; 3] = [
        None,
        Some(("PODVM_STORE", "/s")),
        Some(("XDG_DATA_HOME", "/x")),
    ];
    let mut rows = 0;
    for home in homes {
        for entry in entries {
            for var in named {
                rows += 1;
                let env = |k: &str| {
                    if k == "HOME" {
                        return home.map(OsString::from);
                    }
                    var.filter(|(n, _)| *n == k).map(|(_, v)| OsString::from(v))
                };
                let home_of = |uid: u32| entry.filter(|_| uid == 4242).map(PathBuf::from);
                let want = match (var, home, entry) {
                    (Some(("PODVM_STORE", v)), _, _) => Some(v.to_string()),
                    (Some((_, v)), _, _) => Some(format!("{v}/podvm")),
                    (None, Some(h), _) if h.starts_with('/') => {
                        Some(format!("{h}/.local/share/podvm"))
                    }
                    (None, _, Some(e)) if e.starts_with('/') => {
                        Some(format!("{e}/.local/share/podvm"))
                    }
                    _ => None,
                };
                let got = Store::root_from(&env, &home_of, 4242);
                let case = format!("HOME {home:?}, entry {entry:?}, {var:?}");
                match (want, got) {
                    (Some(w), Ok(root)) => assert_eq!(root, PathBuf::from(w), "{case}"),
                    (None, Err(e)) => {
                        let e = e.to_string();
                        assert_eq!(
                            e,
                            format!("store: {}", crate::store::root::no_home_line(4242))
                        );
                        for words in ["uid 4242", "/etc/passwd", "HOME", "PODVM_STORE"] {
                            assert!(e.contains(words), "{case}: {e}");
                        }
                        assert_eq!(e.lines().count(), 1, "{case}: {e}");
                    }
                    (w, g) => panic!("{case}: {g:?}, want {w:?}"),
                }
            }
        }
    }
    assert_eq!(rows, 36);
}

/// ⛔ T-1310's pin on the ceiling: sixteen slots, and the seventeenth is
/// refused by name.
///
/// Held under `STORE_TESTS`, so no other test in this process holds a slot
/// and the count is deterministic rather than scheduling-dependent. Without
/// the mutex this test is itself flaky: neighbours holding slots make the
/// table fill early and the refusal arrive before the sixteenth. That
/// flakiness is the signal the mutex works, and the suite passing is the
/// signal the table is big enough for one test's needs.
///
/// ⚠ `/dev/null` descriptors stand in for locks: what is counted here is
/// slots, not locks, and opening the real lock files would also contend
/// with the store under test.
#[test]
fn the_seventeenth_concurrent_registration_is_refused_by_name() {
    let _serialised = STORE_TESTS.lock().unwrap_or_else(|e| e.into_inner());
    // ⛔ The value in two places, with the check that they agree: sixteen is
    // the contract T-0207 is bounded by, so a change to the constant breaks
    // here on purpose rather than drifting past it in silence.
    assert_eq!(
        sys::FORK_CLOSE_SLOTS,
        16,
        "the ceiling moved: update T-0207's contract and this message with it"
    );
    let null = sys::CBuf::new("/dev/null").expect("/dev/null");
    let mut held = Vec::new();
    for _ in 0..sys::FORK_CLOSE_SLOTS {
        let fd = sys::open(&null, sys::O_RDONLY, 0).expect("open /dev/null");
        assert!(
            sys::close_in_children(fd),
            "slot table filled early: another holder in this process took slots \
                 outside STORE_TESTS"
        );
        held.push(fd);
    }
    let extra = sys::open(&null, sys::O_RDONLY, 0).expect("open /dev/null");
    assert!(
        !sys::close_in_children(extra),
        "a seventeenth slot was taken: the ceiling moved, and T-0207's \
             contract names sixteen"
    );
    for fd in held {
        sys::stop_closing_in_children(fd);
        let _ = sys::close(fd);
    }
    sys::stop_closing_in_children(extra);
    let _ = sys::close(extra);
    // ⛔ And a slot is usable again afterwards, so the test leaves the table
    // as it found it rather than consuming sixteen slots for the rest of
    // the run.
    let fd = sys::open(&null, sys::O_RDONLY, 0).expect("open /dev/null");
    assert!(sys::close_in_children(fd), "a freed slot was not reusable");
    sys::stop_closing_in_children(fd);
    let _ = sys::close(fd);
}

/// T-1337: reclaimable sizing matches `delete` without unlinking: a
/// shared blob counts once, and only where no survivor needs it.
#[test]
fn reclaimable_counts_unshared_blobs_once() {
    let _serialised = STORE_TESTS.lock().unwrap_or_else(|e| e.into_inner());
    let s = scratch("reclaimable");
    let shared = b"shared layer bytes";
    let a_only = b"a private layer";
    let b_only = b"b private layer!!";
    let ds = Digest::of(shared);
    let da = Digest::of(a_only);
    let db = Digest::of(b_only);
    s.put_bytes(shared, &ds, "blob").unwrap();
    s.put_bytes(a_only, &da, "blob").unwrap();
    s.put_bytes(b_only, &db, "blob").unwrap();
    let mut ra = record("t/a", Some("1"), 7);
    ra.layers = vec![ds.to_string(), da.to_string()];
    let mut rb = record("t/b", None, 8);
    rb.layers = vec![ds.to_string(), db.to_string()];
    s.put_record(ra).unwrap();
    s.put_record(rb).unwrap();
    let all = s.list().unwrap();
    let rb = all.iter().find(|r| r.tag.is_none()).unwrap().clone();
    // The shared blob survives with A: only B's own layer counts.
    assert_eq!(
        s.reclaimable_bytes(std::slice::from_ref(&rb)).unwrap(),
        b_only.len() as u64
    );
    // Both doomed: every blob once, the shared one included.
    let ra = all.iter().find(|r| r.tag.is_some()).unwrap().clone();
    assert_eq!(
        s.reclaimable_bytes(&[ra, rb]).unwrap(),
        (shared.len() + a_only.len() + b_only.len()) as u64
    );
    // A missing blob counts nothing rather than failing the report.
    assert_eq!(
        s.blob_bytes("sha256:0000000000000000000000000000000000000000000000000000000000000000"),
        0
    );
    assert_eq!(s.blob_bytes("bogus"), 0);
    let _ = std::fs::remove_dir_all(s.root());
}

/// PodUtils/podrunner#104: a pull by tag and a pull by digest of one
/// manifest are one image, so a reference by the digest finds one record.
#[test]
fn a_tag_record_and_a_digest_record_of_one_manifest_are_one_image() {
    let _serialised = STORE_TESTS.lock().unwrap_or_else(|e| e.into_inner());
    let s = scratch("one-manifest");
    let tagged = record("docker.io/library/busybox", Some("1.37.0"), 21);
    let bare = record("docker.io/library/busybox", None, 21);
    s.put_record(tagged.clone()).unwrap();
    s.put_record(bare).unwrap();
    let want = format!("busybox@{}", tagged.digest);
    let one = s.find_one(&want).unwrap();
    assert_eq!(one.tag, None, "{one:?}");
    let host = crate::platform::Platform::parse("linux/amd64").unwrap();
    assert_eq!(s.find_one_for(&want, Some(&host)).unwrap().tag, None);
    let _ = std::fs::remove_dir_all(s.root());
}

/// TODO/cli.md T-2260 (QA-B44-01): with no variable, the store is the home
/// of the caller's entry in `/etc/passwd`, and the refusal names that uid.
/// The uid is the one that `getuid()` gives in the namespace of the caller
/// (`id`), not a uid of the host through `/proc/self/uid_map` (1066536 in a
/// container of incus for uid 1000). One table: (the text of the passwd
/// file, the uid) to the root, or the uid that the refusal names.
#[test]
fn the_home_of_the_callers_uid_gives_the_store_or_one_true_refusal() {
    use std::path::PathBuf;
    const PASSWD: &str = "root:x:0:0:root:/root:/bin/sh\n\
        # comment:x:1000:1000::/nope:/bin/sh\n\
        +nis:x:1000:1000::/nis:/bin/sh\n\
        user:x:1000:1000:User:/home/user:/bin/sh\n\
        rel:x:2000:2000::home/rel:/bin/sh\n\
        short:x:3000:3000\n";
    let rows: [(&str, u32, std::result::Result<&str, u32>); 7] = [
        (PASSWD, 1000, Ok("/home/user/.local/share/podvm")),
        (PASSWD, 0, Ok("/root/.local/share/podvm")),
        // The uid of the host outside the map of incus has no entry.
        (PASSWD, 1_066_536, Err(1_066_536)),
        (PASSWD, 4242, Err(4242)),
        (PASSWD, 2000, Err(2000)),
        (PASSWD, 3000, Err(3000)),
        ("", 0, Err(0)),
    ];
    for (text, uid, want) in rows {
        let home_of = |u: u32| pod_core::files::passwd_home(text, u);
        let got = Store::root_from(&|_| None, &home_of, uid);
        match want {
            Ok(root) => assert_eq!(got.ok(), Some(PathBuf::from(root)), "{uid}"),
            Err(named) => assert_eq!(
                got.map_err(|e| e.to_string()).err(),
                Some(format!(
                    "store: {}",
                    crate::store::root::no_home_line(named)
                )),
                "{uid}"
            ),
        }
    }
}

/// TODO/cli.md T-2289: the word of `system info '{{.StoreSource}}'` follows
/// the order of `configured_root`, one table for the three sources.
#[test]
fn the_source_of_the_root_follows_the_order_of_the_variables() {
    let table: &[(&[(&str, &str)], &str)] = &[
        (
            &[
                ("PODVM_STORE", "/s"),
                ("XDG_DATA_HOME", "/x"),
                ("HOME", "/h"),
            ],
            "env",
        ),
        (
            &[("PODVM_STORE", ""), ("XDG_DATA_HOME", "/x"), ("HOME", "/h")],
            "xdg",
        ),
        (&[("XDG_DATA_HOME", "rel"), ("HOME", "/h")], "home"),
        (&[("HOME", "/h")], "home"),
        (&[], "home"),
    ];
    for (vars, want) in table {
        let env = |k: &str| {
            vars.iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| std::ffi::OsString::from(v))
        };
        assert_eq!(Store::source_from(&env), *want, "{vars:?}");
    }
}
