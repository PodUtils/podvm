//! TODO/cli.md T-2306: the data of a box. One table pins the derivation
//! of the parts from `box.persist`, one the size of a new disk (the full
//! disk), one the refusal of a part that is not the caller's, and one run
//! makes, keeps, lists and removes the data of a box in a scratch store.

use std::path::{Path, PathBuf};

use super::data::{disk_size, foreign, parts, ready, source, Is, Kind, Part, DEFAULT_SIZE};
use super::record::Spec;
use super::rung::Route;
use super::verbs_data::{entries, listing, remove};

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

fn part(key: &str, path: &str) -> Part {
    Part {
        key: key.into(),
        path: path.into(),
    }
}

/// A case of the parts: `box.persist`, the parts or `None` for a refusal,
/// the words in the directory of the box.
type PartsCase = (Vec<String>, Option<Vec<Part>>, Vec<&'static str>);

#[test]
fn the_parts_of_the_data_of_a_box_follow_its_persist() {
    let cases: Vec<PartsCase> = vec![
        (s(&[]), Some(vec![]), vec![]),
        (s(&["~"]), Some(vec![part("home", "/root")]), vec![]),
        (
            s(&["~/.cargo", "~", "target"]),
            Some(vec![
                part("home", "/root"),
                part("home_.cargo", "/root/.cargo"),
            ]),
            vec!["target"],
        ),
        (
            s(&["~/a/b"]),
            Some(vec![part("home_a_b", "/root/a/b")]),
            vec![],
        ),
        (s(&["target", "a/b"]), Some(vec![]), vec!["target", "a/b"]),
        (s(&["~/a/b", "~/a_b"]), None, vec![]),
        (s(&["~", "~"]), None, vec![]),
        (s(&["~/"]), None, vec![]),
        (s(&["~user"]), None, vec![]),
        (s(&["/etc"]), None, vec![]),
        (s(&["~/../x"]), None, vec![]),
        (s(&["a/./b"]), None, vec![]),
        (s(&["a b"]), None, vec![]),
        (s(&[""]), None, vec![]),
        ((0..9).map(|i| format!("~/p{i}")).collect(), None, vec![]),
    ];
    for (persist, want, inside) in cases {
        match (parts(&persist), want) {
            (Ok((got, ins)), Some(w)) => {
                assert_eq!(got, w, "{persist:?}");
                assert_eq!(ins, s(&inside), "{persist:?}");
            }
            (Err(e), None) => assert!(e.contains("box.persist"), "{persist:?}: {e}"),
            (got, want) => panic!("{persist:?}: {got:?}, and the table wants {want:?}"),
        }
    }
    assert_eq!(Kind::of_route(Route::Machine), Kind::Disk);
    assert_eq!(Kind::of_route(Route::Host), Kind::Dir);
    let root = Path::new("/s");
    assert_eq!(
        source(root, "b", "home", Kind::Dir),
        PathBuf::from("/s/box-data/b/home")
    );
    assert_eq!(
        source(root, "b", "home", Kind::Disk),
        PathBuf::from("/s/box-data/b/home.img")
    );
    for k in [Kind::Dir, Kind::Disk] {
        assert_eq!(Kind::of_word(k.word()), Some(k));
    }
    assert_eq!(Kind::of_word("volume"), None);
}

#[test]
fn a_new_disk_takes_its_size_or_names_the_free_bytes() {
    let g = 1u64 << 30;
    let min = pod_guest::ext4::MIN_BYTES;
    // (the given size, new disks, the free bytes, the size or None)
    let cases: Vec<(Option<u64>, u64, u64, Option<u64>)> = vec![
        (None, 1, 100 * g, Some(DEFAULT_SIZE)),
        (None, 2, 100 * g, Some(DEFAULT_SIZE)),
        (None, 1, 8 * g, Some(2 * g)),
        (None, 2, 8 * g, Some(g)),
        (None, 1, 4 * min, Some(min)),
        (None, 1, 4 * min - 1, None),
        (None, 1, 0, None),
        (Some(g), 1, g, Some(g)),
        (Some(g), 2, g, None),
        (Some(g + 5), 1, 2 * g, Some(g)),
        (Some(g), 0, 0, Some(g)),
    ];
    for (given, new, free, want) in cases {
        match (disk_size(given, new, free), want) {
            (Ok(got), Some(w)) => assert_eq!(got, w, "{given:?} {new} {free}"),
            (Err(e), None) => {
                assert!(e.contains(&format!("{free} bytes free")), "{e}");
                assert!(e.contains("bytes need"), "{e}");
            }
            (got, want) => panic!("{given:?} {new} {free}: {got:?}, want {want:?}"),
        }
    }
}

#[test]
fn a_part_of_the_data_that_is_not_the_callers_is_refused() {
    // (what it is, what the part wants, its owner, its mode, the refusal)
    let cases: Vec<(Is, Is, u32, u32, Option<&str>)> = vec![
        (Is::Dir, Is::Dir, 1000, 0o40700, None),
        (Is::File, Is::File, 1000, 0o100600, None),
        (Is::Dir, Is::Dir, 1000, 0o40755, None),
        (Is::Link, Is::Dir, 1000, 0o120777, Some("symbolic link")),
        (Is::File, Is::Dir, 1000, 0o100600, Some("not a directory")),
        (Is::Other, Is::File, 1000, 0o10600, Some("not a file")),
        (Is::Dir, Is::Dir, 0, 0o40700, Some("owner is the uid 0")),
        (
            Is::File,
            Is::File,
            1001,
            0o100600,
            Some("owner is the uid 1001"),
        ),
        (
            Is::Dir,
            Is::Dir,
            1000,
            0o40770,
            Some("lets other users write"),
        ),
        (
            Is::File,
            Is::File,
            1000,
            0o100602,
            Some("lets other users write"),
        ),
    ];
    for (is, want, uid, mode, refusal) in cases {
        let got = foreign(is, want, uid, mode, 1000);
        match (got, refusal) {
            (None, None) => {}
            (Some(g), Some(r)) => assert!(g.contains(r), "{is:?} {uid} {mode:o}: {g}"),
            (g, r) => panic!("{is:?} {uid} {mode:o}: {g:?}, want {r:?}"),
        }
    }
}

/// A scratch store that no other test takes, removed at the drop.
struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn scratch() -> Scratch {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    let d = std::env::temp_dir().join(format!("podvm-t2306-{}-{nanos:x}", std::process::id()));
    std::fs::create_dir(&d).unwrap();
    Scratch(d)
}

#[test]
fn the_data_of_a_box_is_made_kept_listed_and_removed() {
    let st = scratch();
    let root = st.0.as_path();
    let spec = Spec {
        persist: s(&["~", "~/.cargo", "target"]),
        persist_size: Some(pod_guest::ext4::MIN_BYTES),
        ..Spec::of_image("img:1")
    };
    let make = |name: &str, route: Route| {
        let guard = pod_core::provision::Provision::start().unwrap();
        let made = ready(&guard, root, name, "/w/p", &spec, route);
        guard.commit();
        made
    };
    let src = |name: &str, key: &str, k: Kind| source(root, name, key, k);
    let dirs = make("b", Route::Host).unwrap();
    assert_eq!(dirs.kind, Some(Kind::Dir));
    let bind = |key: &str, at: &str| format!("{}:{at}", src("b", key, Kind::Dir).display());
    assert_eq!(
        dirs.argv,
        vec![
            "-v".to_string(),
            bind("home", "/root"),
            "-v".into(),
            bind("home_.cargo", "/root/.cargo")
        ]
    );
    std::fs::write(src("b", "home", Kind::Dir).join("f"), "hi").unwrap();
    // A second make takes the data as it is.
    assert_eq!(make("b", Route::Host).unwrap().argv, dirs.argv);
    assert_eq!(
        std::fs::read_to_string(src("b", "home", Kind::Dir).join("f")).unwrap(),
        "hi"
    );
    // The data of a host route is no data of the machine route.
    let e = make("b", Route::Machine).unwrap_err();
    assert!(e.contains("as a dir"), "{e}");
    // A guard that ends with no commit removes what it made, and only that.
    let guard = pod_core::provision::Provision::start().unwrap();
    ready(&guard, root, "c", "/w/p", &spec, Route::Host).unwrap();
    assert!(src("c", "home", Kind::Dir).is_dir());
    drop(guard);
    assert!(!root.join("box-data/c").exists());
    let disks = make("m", Route::Machine).unwrap();
    assert_eq!(disks.kind, Some(Kind::Disk));
    assert_eq!(disks.argv[0], "--disk");
    let f = src("m", "home", Kind::Disk);
    assert_eq!(disks.argv[1], format!("{}:/root", f.display()));
    assert_eq!(
        std::fs::metadata(&f).unwrap().len(),
        pod_guest::ext4::MIN_BYTES
    );
    let list = entries(root, None).unwrap();
    let keys: Vec<(&str, &str, Kind)> = list
        .iter()
        .map(|e| (e.name.as_str(), e.key.as_str(), e.kind))
        .collect();
    assert_eq!(
        keys,
        vec![
            ("b", "home", Kind::Dir),
            ("b", "home_.cargo", Kind::Dir),
            ("m", "home", Kind::Disk),
            ("m", "home_.cargo", Kind::Disk),
        ]
    );
    assert_eq!(list[0].used, 2);
    assert_eq!(list[2].size, Some(pod_guest::ext4::MIN_BYTES));
    assert!(list.iter().all(|e| e.path.is_none()), "no record: no path");
    let text = listing(&list);
    assert!(text.starts_with("NAME   KEY"), "{text}");
    assert_eq!(text.lines().count(), 5, "{text}");
    assert_eq!(entries(root, Some("m")).unwrap().len(), 2);
    assert!(entries(root, Some("none")).unwrap().is_empty());
    remove(root, "b").unwrap();
    remove(root, "m").unwrap();
    remove(root, "none").unwrap();
    assert!(entries(root, None).unwrap().is_empty());
}
