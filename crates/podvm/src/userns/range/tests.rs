use std::path::PathBuf;

use pod_hostprobe::subid;
use pod_hostprobe::userns::Maps;

use super::plan::{decide, wanted, Facts, Refusal};
use super::*;

/// PodUtils/podvm#754: one rule for each row: a caller with no range
/// gets no plan and no line; each defect of a file, a missing tool or a
/// range outside the namespace gets one line that names it, and the
/// run maps one id; else the maps of pod-hostprobe's `Maps::of_range`.
#[test]
fn each_edge_of_the_range_gives_a_plan_or_one_true_line() {
    enum Want {
        Plan(u64, &'static str),
        Silent,
        Said(&'static str),
    }
    let initial = "         0          0 4294967295\n";
    let incus = "         0    1000000      65536\n";
    let line = |b: &[u8]| Ok(Some(b.to_vec()));
    let tool = |n: &str| Some(PathBuf::from(format!("/usr/bin/{n}")));
    type Bytes = Result<Option<Vec<u8>>, String>;
    // (subuid, subgid, newgidmap found, uid_map, the result)
    let ours: &[u8] = b"# a comment\nubuntu:100000:65536\n";
    let rows: Vec<(Bytes, Bytes, bool, &str, Want)> = vec![
        (
            line(ours),
            line(ours),
            true,
            initial,
            Want::Plan(65536, "0 1000 1\n1 100000 65536\n"),
        ),
        (
            line(b"1000:300000:10\n"),
            line(ours),
            true,
            initial,
            Want::Plan(10, "0 1000 1\n1 300000 10\n"),
        ),
        (
            line(b"ubuntu:1:0\n1000:7:1\n"),
            line(ours),
            true,
            initial,
            Want::Plan(1, "0 1000 1\n1 7 1\n"),
        ),
        (Ok(None), Ok(None), true, initial, Want::Silent),
        (
            line(b"other:1:5\n"),
            line(b"other:1:5\n"),
            true,
            initial,
            Want::Silent,
        ),
        (line(b"ubuntu:1:0\n"), Ok(None), true, initial, Want::Silent),
        (
            line(b"ubuntu:\xff:1\n"),
            line(ours),
            true,
            initial,
            Want::Said("/etc/subuid is not used: a byte that is not UTF-8"),
        ),
        (
            line(ours),
            line(b"ubuntu:4294967295:2\n"),
            true,
            initial,
            Want::Said("/etc/subgid is not used: line 1: the range goes past"),
        ),
        (
            line(b"ubuntu:1:99999999999\n"),
            line(ours),
            true,
            initial,
            Want::Said("not a decimal number of 32 bits"),
        ),
        (
            Err("/etc/subuid is larger than 1048576 bytes".into()),
            line(ours),
            true,
            initial,
            Want::Said("larger than 1048576 bytes"),
        ),
        (
            Err("/etc/subgid cannot be read: Permission denied".into()),
            Ok(None),
            true,
            initial,
            Want::Said("cannot be read"),
        ),
        (
            line(ours),
            Ok(None),
            true,
            initial,
            Want::Said("/etc/subuid has a range and /etc/subgid has none"),
        ),
        (
            line(ours),
            line(ours),
            false,
            initial,
            Want::Said("newgidmap is not on PATH"),
        ),
        (
            line(ours),
            line(ours),
            true,
            incus,
            Want::Said("lies outside"),
        ),
        // PASSWD_ROW: a passwd that is not used, and a line by name.
        (
            line(ours),
            line(ours),
            true,
            initial,
            Want::Said("/etc/passwd is larger than 1048576 bytes, so a line"),
        ),
        // A range by number needs no name.
        (
            line(b"1000:300000:10\n"),
            line(b"1000:300000:10\n"),
            true,
            initial,
            Want::Plan(10, "0 1000 1\n1 300000 10\n"),
        ),
        (Ok(None), Ok(None), true, initial, Want::Silent),
    ];
    const PASSWD_ROW: usize = 14;
    for (n, (subuid, subgid, gidmap, map, want)) in rows.into_iter().enumerate() {
        let got = decide(Facts {
            uid: 1000,
            gid: 1000,
            name: if n >= PASSWD_ROW {
                Err("/etc/passwd is larger than 1048576 bytes".into())
            } else {
                Ok(Some("ubuntu"))
            },
            subuid,
            subgid,
            tools: [
                tool("newuidmap"),
                gidmap.then(|| tool("newgidmap")).flatten(),
            ],
            maps: (map, map),
        });
        match (got, want) {
            (Ok(p), Want::Plan(top, uid_line)) => {
                assert_eq!(p.top(), top, "row {n}");
                assert_eq!(
                    String::from_utf8_lossy(p.maps.uid_line()),
                    uid_line,
                    "row {n}"
                );
            }
            (Err(Refusal::Silent), Want::Silent) => {}
            (Err(Refusal::Said(l)), Want::Said(words)) => {
                let head = "the subordinate id range of uid 1000 is not used: ";
                assert!(l.starts_with(head) && l.contains(words), "row {n}: {l}");
                assert_eq!(l.lines().count(), 1, "row {n}: {l}");
            }
            (got, _) => panic!("row {n}: {:?}", got.err()),
        }
    }
}

/// PodUtils/podvm#754: one rule for each row: a tool that does not
/// start or refuses the map gives one line that names it; the tools get
/// the pid, then the words of the lines of the maps.
#[test]
fn a_tool_that_refuses_gives_one_line() {
    let (Some(yes), Some(no)) = (subid::tool("true", None), subid::tool("false", None)) else {
        return;
    };
    let r = Range {
        start: 100000,
        count: 65536,
    };
    let none = PathBuf::from("/nonexistent/newuidmap");
    let rows = [
        ([yes.clone(), yes.clone()], None),
        (
            [no.clone(), yes.clone()],
            Some("refused the map `0 1000 1 1 100000 65536` (exit status: 1)"),
        ),
        (
            [yes.clone(), no.clone()],
            Some("refused the map `0 100 1 1 100000 65536`"),
        ),
        ([none, yes], Some("/nonexistent/newuidmap did not start")),
    ];
    for (tools, words) in rows {
        let p = Plan {
            maps: Maps::of_range((1000, 100), [r, r], tools),
            top: 65536,
            root: None,
        };
        let got = write_maps(&p, 42);
        match (got, words) {
            (Ok(()), None) => {}
            (Err(l), Some(w)) => assert!(l.contains(w) && l.lines().count() == 1, "{l}"),
            (got, w) => panic!("{got:?} {w:?}"),
        }
    }
}

/// One rule for each row: only `0` turns the range off; no value is the
/// default, on (TODO/probe.md T-1911).
#[test]
fn only_0_turns_the_range_off() {
    for (var, want) in [
        (None, true),
        (Some("1"), true),
        (Some(""), true),
        (Some("yes"), true),
        (Some("0"), false),
    ] {
        assert_eq!(wanted(var), want, "{var:?}");
    }
}
