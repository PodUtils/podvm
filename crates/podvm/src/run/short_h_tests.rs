//! TODO/cli.md T-2070 (OR-B38-09, decision C34): `-h` of `run` and
//! `create` is `--hostname`, as docker's; each other verb keeps `-h` as help.

use super::*;

fn v(xs: &[&str]) -> Vec<String> {
    xs.iter().map(|s| (*s).to_string()).collect()
}

/// TODO/cli.md T-2070 (OR-B38-09, decision C34): one table of the verbs
/// where docker reads `-h` as a flag and not as the help, and the three
/// readers of the parity table against it: the parser takes `-h VALUE`
/// (alone, in a cluster, with `=`) as that flag and `--help` as the help;
/// the help text names `-h, LONG`; the manual (its GLOBAL text and the
/// model of `pod-manual`) names the verb and the flag. Each other verb of
/// the table keeps `-h` as help (`help_every_verb.rs` runs each one).
#[test]
fn short_h_is_hostname_for_run_and_create_and_help_elsewhere() {
    const DOCKER_H: &[(&str, &str)] = &[("create", "--hostname"), ("run", "--hostname")];
    let mut got = crate::parity::short_h_not_help();
    got.sort();
    assert_eq!(got, DOCKER_H, "the verbs whose -h is not help");
    let manual = crate::man::render_for_test();
    let model = crate::man::model_for_test();
    for (verb, long) in DOCKER_H {
        assert_eq!(crate::parity::help_spellings(verb), ["--help"], "{verb}");
        assert_eq!(
            parse(verb, &v(&["--help"])).unwrap_err(),
            0,
            "{verb} --help"
        );
        for args in [
            &["-h", "hx", "img"][..],
            &["-hhx", "img"][..],
            &["-h=hx", "img"][..],
            &["-qh", "hx", "img"][..],
            &["--hostname", "hx", "img"][..],
        ] {
            let o = parse(verb, &v(args)).unwrap_or_else(|c| panic!("{verb} {args:?}: {c}"));
            assert_eq!(o.hostname.as_deref(), Some("hx"), "{verb} {args:?}");
            assert_eq!(o.image.as_deref(), Some("img"), "{verb} {args:?}");
        }
        assert_eq!(
            parse(verb, &v(&["-h"])).unwrap_err(),
            EXIT_FLAG_ERROR,
            "{verb} -h with no value"
        );
        assert!(
            usage(verb).contains(&format!("-h, {long}")),
            "the help of {verb} names -h, {long}"
        );
        assert!(
            manual.contains(&format!("{verb}, where -h is {long}")),
            "the GLOBAL text of the manual names {verb}"
        );
    }
    // The model: run's rows give `-h` to --hostname and none to --help.
    let run = model
        .commands
        .iter()
        .find(|c| c.path == ["run"])
        .expect("the model has run");
    let short_of = |long: &str| {
        run.flags
            .iter()
            .find(|f| f.long.as_deref() == Some(long))
            .map(|f| f.short)
    };
    assert_eq!(short_of("hostname"), Some(Some('h')));
    assert_eq!(short_of("help"), Some(None));
    // Each other verb with a help row keeps `-h` as help.
    for r in crate::parity::TABLE
        .iter()
        .filter(|r| r.flag.is_none() && !DOCKER_H.iter().any(|(v, _)| *v == r.verb))
    {
        let h = crate::parity::help_spellings(r.verb);
        assert!(h.is_empty() || h.contains(&"-h"), "{}: {h:?}", r.verb);
    }
}
