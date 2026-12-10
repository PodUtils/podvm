//! TODO/cli.md T-2306 and T-2310: the parse of the verbs of a box, the
//! record of a box and the table of `ls`, one table each.

use super::record::{Record, Spec, Stopped, SCHEMA};
use super::verbs::{parse, table, Verb};
use super::verbs_usage::VERBS;
use super::{parse as parse_box, Args, Mode, Parsed};

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

/// The answer of the parse of a verb.
type Answer = Result<Option<Verb>, i32>;

fn cp(name: Option<String>, recursive: bool, local: &str, path: &str, to_box: bool) -> Answer {
    Ok(Some(Verb::Cp {
        name,
        recursive,
        local: local.into(),
        path: path.into(),
        to_box,
    }))
}

#[test]
fn the_parse_of_each_verb_takes_its_rows_and_refuses_the_rest() {
    let flag = podvm_image::error::EXIT_FLAG_ERROR;
    let cli = podvm_image::error::EXIT_CLI_ERROR;
    let n = |x: &str| Some(x.to_string());
    let exec = |name: Option<String>, cmd: &[&str]| Ok(Some(Verb::Exec { name, cmd: s(cmd) }));
    let make = |mode, a| Ok(Some(Verb::Make(mode, a)));
    let named = |x: &str| Args {
        name: n(x),
        ..Args::default()
    };
    // (the verb, its words, the answer); Ok(None) is the help.
    let cases: Vec<(&str, Vec<String>, Answer)> = vec![
        ("ls", s(&[]), Ok(Some(Verb::Ls { quiet: false }))),
        ("ls", s(&["-q"]), Ok(Some(Verb::Ls { quiet: true }))),
        ("ls", s(&["--quiet"]), Ok(Some(Verb::Ls { quiet: true }))),
        ("ls", s(&["--help"]), Ok(None)),
        ("ls", s(&["b1"]), Err(cli)),
        ("ls", s(&["--name", "b1"]), Err(flag)),
        ("ls", s(&["--", "true"]), Err(cli)),
        ("exec", s(&["--", "true"]), exec(None, &["true"])),
        (
            "exec",
            s(&["b1", "--", "sh", "-c", "exit 4"]),
            exec(n("b1"), &["sh", "-c", "exit 4"]),
        ),
        (
            "exec",
            s(&["--name", "b1", "--", "true"]),
            exec(n("b1"), &["true"]),
        ),
        (
            "exec",
            s(&["--name=b1", "--", "--help"]),
            exec(n("b1"), &["--help"]),
        ),
        ("exec", s(&["b1", "-h"]), Ok(None)),
        ("exec", s(&["b1"]), Err(cli)),
        ("exec", s(&["b1", "--"]), Err(cli)),
        ("exec", s(&["b1", "true"]), Err(cli)),
        ("exec", s(&["b1", "--name", "b2", "--", "true"]), Err(cli)),
        ("exec", s(&["bad/name", "--", "true"]), Err(flag)),
        ("exec", s(&["--name"]), Err(flag)),
        ("exec", s(&["-q", "--", "true"]), Err(flag)),
        ("exec", s(&["--bogus"]), Err(flag)),
        ("stop", s(&[]), Ok(Some(Verb::Stop(None)))),
        ("stop", s(&["b1"]), Ok(Some(Verb::Stop(n("b1"))))),
        ("stop", s(&["--name", "b1"]), Ok(Some(Verb::Stop(n("b1"))))),
        ("stop", s(&["b1", "b2"]), Err(cli)),
        ("stop", s(&["b1", "--", "true"]), Err(cli)),
        ("start", s(&["b1"]), Ok(Some(Verb::Start(n("b1"))))),
        ("start", s(&["-h"]), Ok(None)),
        ("start", s(&["--podvm-no-such-flag"]), Err(flag)),
        (
            "rm",
            s(&["b1"]),
            Ok(Some(Verb::Rm {
                name: n("b1"),
                keep_data: false,
            })),
        ),
        ("rm", s(&["--name="]), Err(flag)),
        ("rm", s(&["-f", "b1"]), Err(flag)),
        // T-2306: the data of a box.
        (
            "rm",
            s(&["--keep-data"]),
            Ok(Some(Verb::Rm {
                name: None,
                keep_data: true,
            })),
        ),
        (
            "rm",
            s(&["b1", "--keep-data"]),
            Ok(Some(Verb::Rm {
                name: n("b1"),
                keep_data: true,
            })),
        ),
        ("rm", s(&["--keep-data=yes"]), Err(flag)),
        ("stop", s(&["--keep-data"]), Err(flag)),
        ("volumes", s(&[]), Ok(Some(Verb::Volumes(None)))),
        ("volumes", s(&["b1"]), Ok(Some(Verb::Volumes(n("b1"))))),
        (
            "volumes",
            s(&["--name", "b1"]),
            Ok(Some(Verb::Volumes(n("b1")))),
        ),
        ("volumes", s(&["b1", "b2"]), Err(cli)),
        ("volumes", s(&["-q"]), Err(flag)),
        ("volumes", s(&["--help"]), Ok(None)),
        (
            "rebuild",
            s(&[]),
            Ok(Some(Verb::Rebuild {
                name: None,
                image: None,
            })),
        ),
        (
            "rebuild",
            s(&["b1", "--image", "alpine:3.20"]),
            Ok(Some(Verb::Rebuild {
                name: n("b1"),
                image: n("alpine:3.20"),
            })),
        ),
        (
            "rebuild",
            s(&["--image=alpine:3.20"]),
            Ok(Some(Verb::Rebuild {
                name: None,
                image: n("alpine:3.20"),
            })),
        ),
        ("rebuild", s(&["--image"]), Err(flag)),
        ("rebuild", s(&["--image", "-x"]), Err(flag)),
        ("rebuild", s(&["--image="]), Err(flag)),
        ("rebuild", s(&["--keep-data"]), Err(flag)),
        ("rebuild", s(&["--", "true"]), Err(cli)),
        ("rm", s(&["--image", "x"]), Err(flag)),
        (
            "logs",
            s(&[]),
            Ok(Some(Verb::Logs {
                name: None,
                follow: false,
                tail: None,
            })),
        ),
        (
            "logs",
            s(&["b1", "-f", "--tail", "20"]),
            Ok(Some(Verb::Logs {
                name: n("b1"),
                follow: true,
                tail: n("20"),
            })),
        ),
        (
            "logs",
            s(&["--follow", "--tail=all", "--name", "b1"]),
            Ok(Some(Verb::Logs {
                name: n("b1"),
                follow: true,
                tail: n("all"),
            })),
        ),
        ("logs", s(&["--tail", "x"]), Err(flag)),
        ("logs", s(&["--tail"]), Err(flag)),
        ("logs", s(&["--tail=-1"]), Err(flag)),
        ("logs", s(&["--limit-bytes", "9"]), Err(flag)),
        ("logs", s(&["b1", "b2"]), Err(cli)),
        ("logs", s(&["-h"]), Ok(None)),
        ("restart", s(&[]), Ok(Some(Verb::Restart(None)))),
        ("restart", s(&["b1"]), Ok(Some(Verb::Restart(n("b1"))))),
        ("restart", s(&["-f"]), Err(flag)),
        ("restart", s(&["b1", "b2"]), Err(cli)),
        ("provision", s(&[]), Ok(Some(Verb::Provision(None)))),
        (
            "provision",
            s(&["--name", "b1"]),
            Ok(Some(Verb::Provision(n("b1")))),
        ),
        ("provision", s(&["--trust-repo"]), Err(flag)),
        ("provision", s(&["b1", "b2"]), Err(cli)),
        (
            "cp",
            s(&[":/etc/os-release", "./x"]),
            cp(None, false, "./x", "/etc/os-release", false),
        ),
        (
            "cp",
            s(&["./x", ":/tmp/x"]),
            cp(None, false, "./x", "/tmp/x", true),
        ),
        (
            "cp",
            s(&["-r", "b1:/d", "out"]),
            cp(n("b1"), true, "out", "/d", false),
        ),
        (
            "cp",
            s(&["--name", "b1", "-", ":/d"]),
            cp(n("b1"), false, "-", "/d", true),
        ),
        (
            "cp",
            s(&["./a:b", "b1:/d"]),
            cp(n("b1"), false, "./a:b", "/d", true),
        ),
        ("cp", s(&["b1:/a", "--name", "b2", "x"]), Err(cli)),
        ("cp", s(&["b1:/a", "b2:/b"]), Err(cli)),
        ("cp", s(&["a", "b"]), Err(cli)),
        ("cp", s(&["a"]), Err(cli)),
        ("cp", s(&["a", "b", "c"]), Err(cli)),
        ("cp", s(&["b1:", "x"]), Err(cli)),
        ("cp", s(&["bad/n:/a", "x"]), Err(cli)),
        ("cp", s(&["-x", "a", ":b"]), Err(flag)),
        // `up` and `new`: the flags of a make of `podvm box`, one NAME, no
        // command.
        ("up", s(&[]), make(Mode::Up, Args::default())),
        (
            "up",
            s(&["--image", "img:1", "--trust", "untrusted"]),
            make(
                Mode::Up,
                Args {
                    image: n("img:1"),
                    trust: Some(super::select::Trust::Untrusted),
                    ..Args::default()
                },
            ),
        ),
        ("up", s(&["-h"]), Ok(None)),
        ("up", s(&["--", "true"]), Err(cli)),
        ("up", s(&["b1", "b2"]), Err(cli)),
        ("up", s(&["--bogus"]), Err(flag)),
        ("up", s(&["--image="]), Err(flag)),
        ("new", s(&["b1"]), make(Mode::New, named("b1"))),
        ("new", s(&["--name=b1"]), make(Mode::New, named("b1"))),
        ("new", s(&["b1", "--name", "b2"]), Err(cli)),
        ("new", s(&["bad/name"]), Err(flag)),
        ("new", s(&["--kernel", "mine"]), Err(flag)),
        ("new", s(&["--help"]), Ok(None)),
        ("attach", s(&[]), Ok(Some(Verb::Attach(None)))),
        ("attach", s(&["b1"]), Ok(Some(Verb::Attach(n("b1"))))),
        (
            "attach",
            s(&["--name", "b1"]),
            Ok(Some(Verb::Attach(n("b1")))),
        ),
        ("attach", s(&["b1", "--", "sh"]), Err(cli)),
        ("attach", s(&["-q"]), Err(flag)),
        ("stat", s(&["b1"]), Ok(Some(Verb::Stat(n("b1"))))),
        ("stat", s(&["b1", "b2"]), Err(cli)),
        ("stat", s(&["--json"]), Err(flag)),
    ];
    for (verb, args, want) in cases {
        assert_eq!(parse(verb, &args), want, "{verb} {args:?}");
    }
    // `podvm box WORD` reaches the verb, with the usage of the verb.
    for (word, usage) in VERBS {
        assert_eq!(
            parse_box(&s(&[word, "--help"])),
            Ok(Parsed::Help(usage)),
            "{word}"
        );
        assert!(
            usage.starts_with(&format!("usage: podvm box {word}")),
            "{word}"
        );
    }
}

/// The verbs of the parse and the verbs of the parity table under `box`
/// are one list, and each flag row of a verb is a word of its usage.
#[test]
fn the_verbs_of_the_parse_are_the_rows_of_box() {
    let mut rows: Vec<&str> = crate::parity::TABLE
        .iter()
        .filter(|r| r.flag.is_none())
        .filter_map(|r| r.verb.strip_prefix("box "))
        .collect();
    rows.sort_unstable();
    let mut words: Vec<&str> = VERBS.iter().map(|(w, _)| *w).collect();
    words.sort_unstable();
    assert_eq!(rows, words);
    for (word, usage) in VERBS {
        let verb = format!("box {word}");
        for r in crate::parity::TABLE.iter().filter(|r| r.verb == verb) {
            if let Some(f) = r.flag {
                assert!(
                    f.split(',').all(|x| usage.contains(x.trim())),
                    "{verb}: the usage does not name {f}"
                );
            }
        }
    }
}

fn rec(stopped: Option<Stopped>) -> Record {
    Record {
        name: "box-p-abc123".into(),
        dir: "/w/p".into(),
        spec: Spec::of_image("img:1"),
        rung: "namespace".into(),
        created: 1_765_000_000,
        stopped,
        data: None,
    }
}

#[test]
fn the_record_of_a_box_reads_back_and_refuses_what_it_does_not_know() {
    for st in [
        None,
        Some(Stopped::User),
        Some(Stopped::Idle),
        Some(Stopped::Ttl),
    ] {
        let r = rec(st);
        let text = r.text();
        assert!(text.contains(&format!("\"schema\": {SCHEMA}")), "{text}");
        assert!(
            text.contains("\"mounts\": [\n    \"/w/p:/w/p\"\n  ]"),
            "{text}"
        );
        assert_eq!(Record::parse(&text, &r.name, "f"), Ok(r), "{text}");
    }
    let good = rec(Some(Stopped::User)).text();
    // (the change of the text, a word of the refusal)
    let cases: &[(&str, &str, &str)] = &[
        ("\"schema\": 6", "\"schema\": 7", "schema 7"),
        ("\"schema\": 6", "\"schema\": \"6\"", "no number \"schema\""),
        // T-2274: the `[setup]` of the box.
        (
            "\"setup\": null",
            "\"setup\": 1",
            "\"setup\" is not an object",
        ),
        (
            "\"setup\": null",
            "\"setup\": {\"run\": [\" \"]}",
            "a command of 1 to",
        ),
        // T-2306: the data of the box.
        (
            "\"data\": null",
            "\"data\": \"volume\"",
            "\"data\" is \"volume\"",
        ),
        ("\"data\": null", "\"data\": 1", "\"data\" is not text"),
        (
            "\"persist\": []",
            "\"persist\": {}",
            "\"persist\" is not a list",
        ),
        ("\"persist\": []", "\"persist\": [1]", "\"persist\" holds 1"),
        ("\"persist\": []", "\"persist\": [\"/etc\"]", "box.persist"),
        (
            "\"persist_size\": null",
            "\"persist_size\": \"8g\"",
            "\"persist_size\" is not a number",
        ),
        // T-2307: the trust of the box.
        ("\"trusted\"", "\"none\"", "\"trust\" is \"none\""),
        ("\"trusted\"", "1", "\"trust\" is not text"),
        (
            "\"allow_degraded\": false",
            "\"allow_degraded\": 1",
            "not true or false",
        ),
        // T-2312: the profile of the box.
        (
            "\"kernel_policy\": \"shared\"",
            "\"kernel_policy\": \"mine\"",
            "\"kernel_policy\" is \"mine\"",
        ),
        (
            "\"kernel_policy\": \"shared\"",
            "\"kernel_policy\": 1",
            "\"kernel_policy\" is not text",
        ),
        (
            "\"allow_emulation\": false",
            "\"allow_emulation\": \"yes\"",
            "\"allow_emulation\" is not true or false",
        ),
        ("\"user\"", "\"later\"", "\"later\""),
        ("\"user\"", "7", "is not text"),
        ("\"img:1\"", "null", "no text \"image\""),
        ("\"/w/p\",", "\"w/p\",", "not absolute"),
        ("\"/w/p:/w/p\"", "\"/w/p:/x\"", "\"mounts\""),
        ("\"env\": {}", "\"env\": []", "\"env\" is not an object"),
        (
            "\"env\": {}",
            "\"env\": {\"1X\": \"a\"}",
            "\"env\" holds \"1X\"",
        ),
        (
            "\"memory\": null",
            "\"memory\": \"1g\"",
            "\"memory\" is not a number",
        ),
        (
            "\"config\": null",
            "\"config\": \"x\"",
            "\"config\" is not an absolute",
        ),
        (
            "\"/w/p:/w/p\"",
            "\"/w/p:/w/p\", \"/a:/b\"",
            "not a bind HOST:HOST",
        ),
        (
            "\"box-p-abc123\"",
            "\"box-q-abc123\"",
            "not \"box-p-abc123\"",
        ),
        ("{", "[", "no JSON record"),
    ];
    for (from, to, word) in cases {
        assert!(good.contains(from), "{from}");
        let bad = good.replacen(from, to, 1);
        let e = Record::parse(&bad, "box-p-abc123", "f").unwrap_err();
        assert!(e.contains(word), "{from} -> {to}: {e}");
        assert!(e.starts_with("f: "), "{e}");
    }
    // A null reason is no reason.
    let null = good.replacen("\"user\"", "null", 1);
    assert_eq!(Record::parse(&null, "box-p-abc123", "f"), Ok(rec(None)));
    // T-2274: a spec of a .podvm.toml reads back whole.
    let mut full = rec(None);
    full.spec = Spec {
        image: "img:1".into(),
        mounts: vec!["/w/sib".into(), "/w/p/sub".into()],
        env: vec![("A".into(), String::new()), ("X".into(), "a=b".into())],
        memory: Some(1 << 30),
        cpus: Some(1500),
        base: Some("/w".into()),
        config: Some("/w/p/.podvm.toml".into()),
        trust: super::select::Trust::Untrusted,
        allow_degraded: true,
        profile: super::profile::Profile {
            kernel: super::profile::Kernel::Own,
            allow_emulation: true,
        },
        persist: vec!["~".into(), "~/.cargo".into(), "target".into()],
        persist_size: Some(1 << 30),
        setup: Some(super::setup::Setup {
            run: vec!["make".into(), "echo 'a b'".into()],
            needs: vec!["git".into()],
            timeout: 30,
        }),
    };
    full.data = Some(super::data::Kind::Disk);
    assert_eq!(Record::parse(&full.text(), "box-p-abc123", "f"), Ok(full));
    // A record of schema 1 (T-2305) reads as a spec of its image alone.
    let one = "{\"schema\": 1, \"name\": \"box-p-abc123\", \"dir\": \"/w/p\", \"image\": \
               \"img:1\", \"rung\": \"namespace\", \"mounts\": [\"/w/p:/w/p\"], \"created\": \
               1765000000, \"stopped_reason\": null}";
    assert_eq!(Record::parse(one, "box-p-abc123", "f"), Ok(rec(None)));
    // A record of schema 3 (T-2307) has the profile shared, no emulation.
    let three = one.replacen("\"schema\": 1", "\"schema\": 3", 1);
    let r3 = Record::parse(&three, "box-p-abc123", "f").unwrap();
    assert_eq!(r3.spec.profile, super::profile::Profile::default());
    // A record of schema 4 (T-2312) has no data.
    let four = one.replacen("\"schema\": 1", "\"schema\": 4", 1);
    let r4 = Record::parse(&four, "box-p-abc123", "f").unwrap();
    assert_eq!((r4.spec.persist.len(), r4.data), (0, None));
}

#[test]
fn the_table_of_ls_aligns_each_column() {
    let row = |n: &str, st: &str| [n, st, "namespace", "img:1", "/w/p"].map(str::to_string);
    // (the rows, the text)
    let cases: Vec<(Vec<[String; 5]>, &str)> = vec![
        (vec![], "NAME   STATE   RUNG   IMAGE   DIRECTORY\n"),
        (
            vec![row("box-a-1", "running"), row("b", "stopped (user)")],
            "NAME      STATE            RUNG        IMAGE   DIRECTORY\n\
             box-a-1   running          namespace   img:1   /w/p\n\
             b         stopped (user)   namespace   img:1   /w/p\n",
        ),
    ];
    for (rows, want) in cases {
        assert_eq!(table(&rows), want);
    }
}
