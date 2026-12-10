use super::*;

/// TODO/probe.md T-2286: one rule for each row of the range of uid 0: no
/// value (or `0`, or another word) keeps the identity with no line; `1`
/// takes the lines of root, `START:COUNT` names the range; each defect (a
/// value that is not a range, no line of root, a range from 0, a range
/// outside the namespace, lines that name two ranges) is one line; else
/// one range from START of 1 or more for the plan of pod-enter.
#[test]
fn uid_0_gets_its_range_only_where_it_asks_and_else_one_line() {
    enum Want {
        Plan(u32, u32),
        Silent,
        Said(&'static str),
    }
    let initial = "         0          0 4294967295\n";
    let incus = "         0    1000000      65536\n";
    let line = |b: &[u8]| Ok(Some(b.to_vec()));
    let colab: &[u8] = b"root:1000000:1000000000\n";
    type Bytes = Result<Option<Vec<u8>>, String>;
    type Row<'a> = (Option<&'a str>, Bytes, Bytes, &'a str, Want);
    // (the value, subuid, subgid, uid_map, the result)
    let rows: Vec<Row> = vec![
        (None, line(colab), line(colab), initial, Want::Silent),
        (Some("0"), line(colab), line(colab), initial, Want::Silent),
        (Some("yes"), line(colab), line(colab), initial, Want::Silent),
        (
            Some("1"),
            line(colab),
            line(colab),
            initial,
            Want::Plan(1_000_000, 1_000_000_000),
        ),
        (
            Some("1"),
            line(b"0:200000:10\n"),
            line(b"root:300000:20\n"),
            initial,
            Want::Said("pod-enter maps one range for the uids and the gids"),
        ),
        (
            Some("400000:65536"),
            Ok(None),
            Ok(None),
            initial,
            Want::Plan(400_000, 65536),
        ),
        (
            Some("1"),
            line(b"ubuntu:100000:65536\n"),
            line(colab),
            initial,
            Want::Said("/etc/subuid has no line of root"),
        ),
        (
            Some("1"),
            Ok(None),
            line(colab),
            initial,
            Want::Said("/etc/subuid is missing"),
        ),
        (
            Some("1"),
            line(colab),
            Err("/etc/subgid cannot be read: Permission denied".into()),
            initial,
            Want::Said("/etc/subgid cannot be read"),
        ),
        (
            Some("1"),
            line(b"root:\xff:1\n"),
            line(colab),
            initial,
            Want::Said("/etc/subuid is not used: a byte that is not UTF-8"),
        ),
        (
            Some("1"),
            line(b"root:0:65536\n"),
            line(colab),
            initial,
            Want::Said("starts at 0, so it maps uid 0 of the host"),
        ),
        (
            Some("0:10"),
            Ok(None),
            Ok(None),
            initial,
            Want::Said("a START of 0"),
        ),
        (
            Some("1:0"),
            Ok(None),
            Ok(None),
            initial,
            Want::Said("a COUNT of 0"),
        ),
        (
            Some("x:10"),
            Ok(None),
            Ok(None),
            initial,
            Want::Said("is not START:COUNT"),
        ),
        (
            Some("4294967290:10"),
            Ok(None),
            Ok(None),
            initial,
            Want::Said("goes past the last id"),
        ),
        (
            Some("1"),
            line(colab),
            line(colab),
            incus,
            Want::Said("lies outside"),
        ),
    ];
    for (n, (var, subuid, subgid, map, want)) in rows.into_iter().enumerate() {
        let got = decide_root(RootFacts {
            ask: ask(var),
            subuid,
            subgid,
            maps: (map, map),
        });
        match (got, want) {
            (Ok(r), Want::Plan(start, count)) => {
                assert_eq!((r.start, r.count), (start, count), "row {n}");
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

/// TODO/probe.md T-2286: one table of the route of a range, for each caller,
/// value, host and verb. A caller that is not uid 0 keeps its own route
/// (T-1909, T-1911); uid 0 enters no namespace of podvm, and its range goes
/// to the plan of pod-enter: a foreground run, `run -d` and `create` take
/// it before the banner, `start` from the record, and `exec` and `cp` run
/// as host root. The old code opened podvm's own namespace for a
/// foreground run of uid 0, stopped `run -d`, `create` and `start` with
/// 125, and ran `exec` and `cp` of a stopped run again in the range.
#[test]
fn the_route_of_a_range_for_each_caller_value_host_and_verb() {
    use podvm_supervise::launcher::{root_range_entry, take_root_range as take};
    let colab: &[u8] = b"root:1000000:1000000000\n";
    let initial = "         0          0 4294967295\n";
    // (uid 0, value, a line of root, verb, ids, the outcome)
    type Row<'a> = (
        bool,
        Option<&'a str>,
        bool,
        &'a str,
        Option<(u32, u32)>,
        &'a str,
    );
    let rows: &[Row] = &[
        (false, None, false, "run", None, "podvm namespace"),
        (false, Some("1"), true, "run -d", None, "launcher"),
        (false, Some("1"), true, "exec", None, "again"),
        (true, None, true, "run", None, "host"),
        (true, None, true, "run -d", None, "host"),
        (
            true,
            Some("1"),
            true,
            "run",
            None,
            "plan 1000000:1000000000",
        ),
        (true, Some("1"), false, "run", None, "line"),
        (
            true,
            Some("1000000:65536"),
            false,
            "run",
            None,
            "plan 1000000:65536",
        ),
        (
            true,
            Some("1000000:65536"),
            false,
            "run",
            Some((1234, 1234)),
            "plan 1000000:65536",
        ),
        (
            true,
            Some("1000000:65536"),
            false,
            "run",
            Some((70000, 1)),
            "refuse",
        ),
        (
            true,
            Some("1000000:65536"),
            false,
            "run -d",
            None,
            "plan 1000000:65536",
        ),
        (
            true,
            Some("1000000:65536"),
            false,
            "create",
            Some((1234, 1234)),
            "plan 1000000:65536",
        ),
        (
            true,
            Some("1000000:65536"),
            false,
            "start",
            None,
            "plan 1000000:65536",
        ),
        (
            true,
            Some("1"),
            true,
            "start",
            None,
            "plan 1000000:1000000000",
        ),
        (true, Some("1000000:65536"), false, "exec", None, "itself"),
        (true, Some("1000000:65536"), false, "cp", None, "itself"),
        (true, Some("0:65536"), false, "run", None, "line"),
    ];
    for &(uid0, value, root_line, verb, ids, want) in rows {
        let row = format!("{uid0} {value:?} {root_line} {verb} {ids:?}");
        let argv: Vec<String> = std::iter::once("podvm")
            .chain(verb.split(' '))
            .chain(["img", "true"])
            .map(str::to_string)
            .collect();
        let euid = if uid0 { 0 } else { 1000 };
        let opens = super::super::super::wanted(&argv, euid, None);
        let file = || Ok(root_line.then(|| colab.to_vec()));
        let decided = decide_root(RootFacts {
            ask: ask(value),
            subuid: file(),
            subgid: file(),
            maps: (initial, initial),
        });
        let routed = route(&decided, None, ids);
        let got = match (uid0, verb) {
            (false, "exec" | "cp") => if super::super::runs_again(false, false, false) {
                "again"
            } else {
                "-"
            }
            .to_string(),
            (false, "run") if opens => "podvm namespace".to_string(),
            (false, _) => "launcher".to_string(),
            (true, "exec" | "cp") => {
                assert!(!super::super::runs_again(true, false, false), "{row}");
                "itself".to_string()
            }
            (true, _) => {
                assert!(!opens, "{row}: uid 0 opens no namespace of podvm");
                match routed {
                    Route::Host => "host".to_string(),
                    Route::Line(w) => {
                        assert!(w.lines().count() == 1, "{row}: {w}");
                        "line".to_string()
                    }
                    Route::Refuse(w) => {
                        assert!(
                            w.contains("are not in the subordinate id range"),
                            "{row}: {w}"
                        );
                        "refuse".to_string()
                    }
                    Route::Range(r) if verb == "start" => {
                        // The record of `run -d` or `create` carries it.
                        let mut env = vec![root_range_entry(r)];
                        let got = take(&mut env).unwrap().unwrap();
                        assert!(env.is_empty(), "{row}: the payload does not see it");
                        format!("plan {}:{}", got.start, got.count)
                    }
                    Route::Range(r) => format!("plan {}:{}", r.start, r.count),
                }
            }
        };
        assert_eq!(got, want, "{row}");
    }
    // An entry that is not a payload of pod-enter on the namespace rung
    // keeps the ids of the host, with one line.
    let r = Ok(Range {
        start: 1_000_000,
        count: 65536,
    });
    match route(&r, Some("this run enters the chroot rung"), None) {
        Route::Line(w) => assert!(w.contains("needs a payload of pod-enter"), "{w}"),
        got => panic!("{got:?}"),
    }
}

/// TODO/probe.md T-2318 (PodUtils/podvm#809 ask 2): one rule for each row:
/// the banner names the moved root only for a run with the range of host
/// root where the bogus call of `pivot_root` got `EPERM`.
#[test]
fn the_banner_names_the_moved_root_only_where_the_pivot_is_refused_for_a_range() {
    use pod_hostprobe::sys::{ENOENT, EPERM};
    use podvm_probe::verdict::Outcome;
    let rows = [
        (Some(Outcome::denied(EPERM)), true, true),
        (Some(Outcome::denied(EPERM)), false, false),
        (Some(Outcome::denied(ENOENT)), true, false),
        (Some(Outcome::ok()), true, false),
        (None, true, false),
    ];
    for (out, mapped, named) in rows {
        let row = format!("{out:?} {mapped}");
        let mut f = podvm_probe::Findings::empty();
        f.rows.extend(out.map(|o| (PIVOT_ROW, o)));
        let line = moved_root_line(&f, mapped);
        assert_eq!(line.is_some(), named, "{row}");
        if let Some(l) = line {
            assert!(l.starts_with("moved root: ") && l.ends_with(")\n"), "{l}");
            assert_eq!(l.lines().count(), 1, "{l}");
        }
    }
}
