//! TODO/enter.md T-2113 (PodUtils/podvm#714, requirement 2, acceptance
//! criterion 3) and TODO/machine.md T-1959: each option value of the
//! emulator that podvm builds from a host path doubles each comma, so a
//! path with `,id=evil` adds no option.

use std::path::{Path, PathBuf};

use super::super::{channel, data, disk, exec, link, stderr, tty, vol};

/// The parts of one option list as QEMU reads it: a `,` ends a part, and
/// `,,` is one comma inside a part.
fn parts(value: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut part = String::new();
    let mut it = value.chars().peekable();
    while let Some(c) = it.next() {
        match (c, it.peek()) {
            (',', Some(',')) => {
                it.next();
                part.push(',');
            }
            (',', _) => out.push(std::mem::take(&mut part)),
            _ => part.push(c),
        }
    }
    out.push(part);
    out
}

/// One table: each builder of an option value with a host path, and the
/// key that carries the path. With a path that holds `,id=evil`, the list
/// has no part `id=evil`, the key gives the path back whole, and the text
/// holds `,,id=evil`.
#[test]
fn a_comma_of_a_host_path_is_doubled_in_each_option_value() {
    let evil = Path::new("/tmp/a,id=evil/b");
    let v = |mapped| vol::Vol {
        tag: "podvm0".into(),
        guest: "/g".into(),
        ro: false,
        mapped,
    };
    let keeper = exec::Keeper {
        exec: PathBuf::from("/e"),
        qmp: evil.join("qmp"),
        pidfile: PathBuf::from("/p"),
        link: link::Paths {
            socket: PathBuf::from("/s"),
            port_socket: PathBuf::from("/t"),
        },
    };
    let rows: Vec<(&str, Vec<String>, &str, PathBuf)> = vec![
        ("disk", disk::argv(evil), "file", evil.into()),
        ("disk root", disk::root::argv(evil), "file", evil.into()),
        ("data", data::argv(0, evil, false), "file", evil.into()),
        ("data ro", data::argv(1, evil, true), "file", evil.into()),
        ("-v", vol::argv(evil, &v(false)), "path", evil.into()),
        ("-v mapped", vol::argv(evil, &v(true)), "path", evil.into()),
        ("exec", exec::argv(evil), "path", evil.into()),
        ("qmp", exec::keeper_args(&keeper), "unix:", evil.join("qmp")),
        ("channel", channel::argv(evil), "path", evil.into()),
        ("stderr", stderr::argv(evil), "path", evil.into()),
        ("tty", tty::argv(evil), "path", evil.into()),
    ];
    for (what, argv, key, path) in rows {
        let want = path.display().to_string();
        let values: Vec<&String> = argv.iter().filter(|a| a.contains("evil")).collect();
        assert_eq!(values.len(), 1, "{what}: {argv:?}");
        let value = values[0];
        assert!(value.contains(",,id=evil"), "{what}: {value}");
        let p = parts(value);
        assert!(!p.iter().any(|x| x == "id=evil"), "{what}: {p:?}");
        let got = p.iter().find_map(|x| {
            x.strip_prefix(&format!("{key}="))
                .or_else(|| x.strip_prefix(key))
        });
        assert_eq!(got, Some(want.as_str()), "{what}: {p:?}");
    }
}
