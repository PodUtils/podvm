//! TODO/machine.md T-2110: the parse of `podvm disk`, and a disk that
//! goes from create to rm.

use super::*;

fn v(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

/// One table for the words of `podvm disk`: the command they give, or the
/// exit code of their refusal. No row opens the store.
#[test]
fn the_words_of_disk_give_one_command_or_one_exit_code() {
    let create = |src: Src, word: &str, bytes: u64| Cmd::Create {
        src,
        word: word.to_string(),
        bytes,
    };
    let name = |n: &str| Src::Name(n.to_string());
    let cases: Vec<(&[&str], Result<Cmd, i32>)> = vec![
        (&[], Ok(Cmd::Help(USAGE))),
        (&["--help"], Ok(Cmd::Help(USAGE))),
        (&["create", "-h"], Ok(Cmd::Help(CREATE_USAGE))),
        (&["ls", "--help"], Ok(Cmd::Help(LS_USAGE))),
        (&["rm", "-h"], Ok(Cmd::Help(RM_USAGE))),
        (
            &["create", "d1", "--size", "64M"],
            Ok(create(name("d1"), "d1", 64 << 20)),
        ),
        (
            &["create", "--size=1g", "d1", "--fs", "ext4"],
            Ok(create(name("d1"), "d1", 1 << 30)),
        ),
        (
            &["create", "/tmp/s.img", "--size", "67108865"],
            Ok(create(
                Src::Path("/tmp/s.img".into()),
                "/tmp/s.img",
                64 << 20,
            )),
        ),
        (&["create", "d1"], Err(EXIT_FLAG_ERROR)),
        (&["create", "--size", "64m"], Err(1)),
        (
            &["create", "d1", "d2", "--size", "64m"],
            Err(EXIT_FLAG_ERROR),
        ),
        (&["create", "d1", "--size", "1m"], Err(EXIT_FLAG_ERROR)),
        (
            &["create", "d1", "--size", "17592186044416"],
            Err(EXIT_FLAG_ERROR),
        ),
        (&["create", "d1", "--size", "big"], Err(EXIT_FLAG_ERROR)),
        (&["create", "d1", "--size"], Err(EXIT_FLAG_ERROR)),
        (
            &["create", "d1", "--size", "64m", "--fs", "xfs"],
            Err(EXIT_FLAG_ERROR),
        ),
        (&["create", "d 1", "--size", "64m"], Err(EXIT_FLAG_ERROR)),
        (
            &["create", "d1", "--size", "64m", "--bogus"],
            Err(EXIT_FLAG_ERROR),
        ),
        (&["ls"], Ok(Cmd::Ls { quiet: false })),
        (&["list", "-q"], Ok(Cmd::Ls { quiet: true })),
        (&["ls", "d1"], Err(EXIT_FLAG_ERROR)),
        (&["ls", "--size", "64m"], Err(EXIT_FLAG_ERROR)),
        (&["rm", "d1", "d2"], Ok(Cmd::Rm(v(&["d1", "d2"])))),
        (&["rm"], Err(1)),
        (&["rm", "-q", "d1"], Err(EXIT_FLAG_ERROR)),
        (&["bogus"], Err(EXIT_FLAG_ERROR)),
    ];
    for (args, want) in cases {
        assert_eq!(parse(&v(args)), want, "{args:?}");
    }
}

/// A disk of the store from create to rm: its file system, its listing,
/// the refusal of a second create, of rm while a run holds it, and of rm
/// of a PATH.
#[test]
fn a_disk_of_the_store_goes_from_create_to_rm() {
    let root = std::env::temp_dir().join(format!("podvm-t2110-{}", podvm_supervise::new_id()));
    std::fs::create_dir(&root).unwrap();
    let d1 = Src::Name("d1".into());
    create(&root, &d1, 64 << 20).unwrap();
    let file = data::file_of(&root, &d1);
    let md = std::fs::metadata(&file).unwrap();
    assert_eq!(md.len(), 64 << 20);
    assert_eq!(md.mode() & 0o777, 0o600);
    assert!(md.blocks() * 512 < 64 << 20, "the disk is not sparse");
    let f = std::fs::File::open(&file).unwrap();
    assert_eq!(data::check_file(&f, data::euid()), None);
    let e = create(&root, &d1, 64 << 20).unwrap_err();
    assert!(e.contains("is there already"), "{e}");
    let list = entries(&root).unwrap();
    assert_eq!(list.len(), 1);
    assert_eq!(
        (list[0].name.as_str(), list[0].size, list[0].in_use),
        ("d1", 64 << 20, false)
    );
    // TODO/cli.md T-2319 (QA-B45-07): aligned columns with human sizes;
    // `-q` gives the names alone.
    let text = listing(&list, false);
    let lines: Vec<&str> = text.lines().collect();
    assert!(lines[0].starts_with("NAME   SIZE  "), "{text}");
    assert!(lines[1].starts_with("d1     64.0 MiB  "), "{text}");
    assert_eq!(lines[0].find("USED"), lines[1].find(&used_of(&list[0])));
    assert!(
        lines[0].ends_with("   IN USE") && lines[1].ends_with("no"),
        "{text}"
    );
    assert_eq!(listing(&list, true), "d1\n");
    let held = data::lock(&file, true).unwrap().unwrap();
    assert!(entries(&root).unwrap()[0].in_use);
    let e = rm(&root, "d1").unwrap_err();
    assert!(e.contains("in use"), "{e}");
    drop(held);
    let e = rm(&root, "/tmp/x.img").unwrap_err();
    assert!(e.contains("is a PATH"), "{e}");
    rm(&root, "d1").unwrap();
    assert!(!file.exists());
    let e = rm(&root, "d1").unwrap_err();
    assert!(e.contains("the store has no disk d1"), "{e}");
    std::fs::remove_dir_all(&root).unwrap();
}

fn used_of(e: &Entry) -> String {
    podvm_image::space::mib(e.used)
}
