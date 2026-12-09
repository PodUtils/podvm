//! TODO/cli.md T-2289 (PodUtils/podvm#802): one table for the line that
//! says where a container is. Each row is a verb, the name that it was
//! given, the records of the other store, and the line (or none) that
//! comes out. The line is the only change: stdout and the exit code of
//! each verb stay as they were.

use super::super::other_store::line;
use podvm_image::Store;
use std::path::{Path, PathBuf};

type AllRow<'a> = (Vec<PathBuf>, bool, Vec<(&'a Path, &'a str)>);
type Row<'a> = (&'a str, Option<&'a str>, Vec<PathBuf>, Option<String>);

fn make(root: &Path, names: &[&str]) {
    let s = Store::open(root).unwrap();
    for n in names {
        podvm_supervise::create(
            &s,
            Some(n),
            "img",
            "sha256:0",
            "/tmp",
            vec!["true".into()],
            Vec::new(),
            "/".into(),
            "chroot",
            Vec::new(),
            0,
            Vec::new(),
        )
        .unwrap();
    }
}

#[test]
fn a_verb_names_the_other_store_that_holds_what_it_looked_for() {
    let base = std::env::temp_dir().join(format!("podvm-other-store-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (cur, one, two, none) = (
        base.join("cur"),
        base.join("one"),
        base.join("two"),
        base.join("none"),
    );
    make(&cur, &[]);
    make(&one, &["x"]);
    make(&two, &["x", "y"]);
    make(&none, &[]);
    let missing = base.join("missing");
    let (c, o, t) = (cur.display(), one.display(), two.display());
    // verb, name, other stores, the line on stderr (None: no line).
    let table: Vec<Row> = vec![
        ("ps", None, vec![one.clone()], Some(format!(
            "podvm ps: no containers in store {c}; store {o} holds 1 container (set PODVM_STORE={o} to read it)"))),
        ("ps", None, vec![two.clone()], Some(format!(
            "podvm ps: no containers in store {c}; store {t} holds 2 containers (set PODVM_STORE={t} to read it)"))),
        ("ps", None, vec![none.clone(), missing.clone()], None),
        ("ps", None, vec![], None),
        ("logs", Some("x"), vec![one.clone()], Some(format!(
            "podvm logs: no container x in store {c}; one exists in store {o} (set PODVM_STORE={o})"))),
        ("stop", Some("x"), vec![one.clone()], Some(format!(
            "podvm stop: no container x in store {c}; one exists in store {o} (set PODVM_STORE={o})"))),
        ("rm", Some("y"), vec![one.clone(), two.clone()], Some(format!(
            "podvm rm: no container y in store {c}; one exists in store {t} (set PODVM_STORE={t})"))),
        ("inspect", Some("x"), vec![one.clone()], Some(format!(
            "podvm inspect: no container x in store {c}; one exists in store {o} (set PODVM_STORE={o})"))),
        ("exec", Some("x"), vec![one.clone()], Some(format!(
            "podvm exec: no container x in store {c}; one exists in store {o} (set PODVM_STORE={o})"))),
        ("cp", Some("x"), vec![one.clone()], Some(format!(
            "podvm cp: no container x in store {c}; one exists in store {o} (set PODVM_STORE={o})"))),
        // The name is absent there too: no line, and no name of another container.
        ("logs", Some("z"), vec![one.clone(), two.clone()], None),
        ("stop", Some(""), vec![one.clone()], None),
    ];
    for (verb, want, others, expect) in table {
        assert_eq!(line(verb, want, &cur, &others), expect, "{verb} {want:?}");
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// The stores that a hint may read: those that the variables name and the
/// caller owns, never the current one, never a store of another user.
#[test]
fn the_hint_reads_only_a_store_that_the_caller_owns_and_the_variables_name() {
    let home = |_: u32| Some(PathBuf::from("/home/u"));
    let env_of = |pairs: &'static [(&'static str, &'static str)]| {
        move |k: &str| {
            pairs
                .iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| std::ffi::OsString::from(v))
        }
    };
    let all = |_: &Path| true;
    let none = |_: &Path| false;
    let cur = Path::new("/var/lib/podvm");
    let env = env_of(&[("PODVM_STORE", "/var/lib/podvm"), ("HOME", "/home/u")]);
    let got = |env: &dyn Fn(&str) -> Option<std::ffi::OsString>,
               cur: &Path,
               own: &dyn Fn(&Path) -> bool| {
        Store::other_roots_from(env, &home, 1000, cur, &[], own)
    };
    // PODVM_STORE set: the default store is the other one.
    assert_eq!(
        got(&env, cur, &all),
        [PathBuf::from("/home/u/.local/share/podvm")]
    );
    // A store that the caller does not own is not offered.
    assert!(got(&env, cur, &none).is_empty());
    // No variable: nothing is known beside the current store.
    let bare = env_of(&[("HOME", "/home/u")]);
    assert!(got(&bare, Path::new("/home/u/.local/share/podvm"), &all).is_empty());
    // A noted root: offered once, with the others, and never the current one.
    let noted = [PathBuf::from("/tmp/a"), cur.to_path_buf()];
    assert_eq!(
        Store::other_roots_from(
            &bare,
            &home,
            1000,
            Path::new("/home/u/.local/share/podvm"),
            &noted,
            &all
        ),
        [PathBuf::from("/tmp/a"), PathBuf::from("/var/lib/podvm")]
    );
    assert!(Store::other_roots_from(&bare, &home, 1000, cur, &noted, &none).is_empty());
    // XDG set: the store under HOME is the other one.
    let xdg = env_of(&[("XDG_DATA_HOME", "/x"), ("HOME", "/home/u")]);
    assert_eq!(
        got(&xdg, Path::new("/x/podvm"), &all),
        [PathBuf::from("/home/u/.local/share/podvm")]
    );
}

/// TODO/cli.md T-2289: `ps --all-stores` lists the stores that hold a table,
/// each row with its store; a directory with no table, and a missing one, give
/// no row and no line. The STORE column is first, and only with the flag.
#[test]
fn all_stores_lists_each_store_with_a_table_and_adds_the_column_only_with_the_flag() {
    use super::super::{ps_stores, ps_view};
    let base = std::env::temp_dir().join(format!("podvm-all-stores-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (one, two, empty, missing) = (
        base.join("one"),
        base.join("two"),
        base.join("empty"),
        base.join("missing"),
    );
    make(&one, &["x"]);
    make(&two, &["y", "z"]);
    std::fs::create_dir_all(&empty).unwrap();
    // roots, whether `-a` is set, the (store, name) rows that come out.
    let table: Vec<AllRow> = vec![
        (
            vec![one.clone(), empty.clone(), missing.clone()],
            true,
            vec![(&one, "x")],
        ),
        (
            vec![two.clone(), one.clone()],
            true,
            vec![(&two, "z"), (&two, "y"), (&one, "x")],
        ),
        // `create` leaves a container in state created: only `-a` shows it.
        (vec![one.clone(), two.clone()], false, vec![]),
        (vec![], true, vec![]),
    ];
    for (roots, all, want) in table {
        let (rows, failed) = ps_stores::read(&roots, all);
        assert!(!failed, "{roots:?}");
        let got: Vec<(String, String)> = rows
            .iter()
            .map(|(s, c)| (s.clone(), c.name.clone()))
            .collect();
        let want: Vec<(String, String)> = want
            .iter()
            .map(|(s, n)| (s.display().to_string(), n.to_string()))
            .collect();
        assert_eq!(got, want, "{roots:?} all={all}");
    }
    let (rows, _) = ps_stores::read(std::slice::from_ref(&one), true);
    let (store, c) = &rows[0];
    assert_eq!(
        ps_view::header(false).len() + 1,
        ps_view::header(true).len()
    );
    assert_eq!(ps_view::header(true)[0], "STORE");
    let plain = ps_view::table_row_in(store, c, false, 0, false);
    let wide = ps_view::table_row_in(store, c, false, 0, true);
    assert_eq!(wide[0], *store);
    assert_eq!(wide[1..], plain[..], "the other columns do not change");
    let fields = ps_view::ps_fields_in(store, c, false, 0);
    assert_eq!(
        fields.last().map(|(k, v)| (*k, v.as_str())),
        Some(("Store", store.as_str()))
    );
    let _ = std::fs::remove_dir_all(&base);
}
