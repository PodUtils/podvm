use super::*;
use podvm_image::error::EXIT_CLI_ERROR;

fn v(xs: &[&str]) -> Vec<String> {
    xs.iter().map(|s| (*s).to_string()).collect()
}

/// ⭐ TODO/cli.md T-1416, as in `run`: `-q` forces the banner off,
/// `--verbose` prints it, and `-v` is no flag of `exec`, as docker's
/// `exec` takes no volume (TODO/enter.md T-1653).
#[test]
fn quiet_and_verbose_parse() {
    let o = parse(&v(&["-q", "img", "true"])).unwrap();
    assert!(o.ask.quiet);
    let o = parse(&v(&["--verbose", "img", "true"])).unwrap();
    assert!(o.ask.verbose);
    assert_eq!(
        parse(&v(&["-v", "img", "true"])).unwrap_err(),
        EXIT_FLAG_ERROR
    );
}

#[test]
fn exec_usage_is_plain_ascii() {
    // TODO/cli.md T-1336: `exec --help` prints on a constrained host
    // with no terminal; a glyph there is unrenderable bytes.
    let bad = EXEC_USAGE.bytes().filter(|b| *b > 0x7F).count();
    assert_eq!(bad, 0, "exec usage carries {bad} non-ASCII bytes");
}

/// TODO/cli.md T-2100 (OR-B41-17): the words of `exec` about its target.
/// `exec` takes a container first, so its usage and the refusal of a name
/// that resolves to nothing name a container, and no line carries the
/// indentation of a source line (a run of two spaces).
#[test]
fn the_words_of_exec_name_a_container_in_one_spacing() {
    let first = EXEC_USAGE.lines().next().unwrap_or_default().to_string();
    // (the text, the words that it must hold)
    let cases: [(String, &[&str]); 3] = [
        (
            super::ns::created_note("c1"),
            &["c1", "never started", "T-0505"],
        ),
        (
            super::ns::not_in_store("nosuch"),
            &["container", "nosuch", "never pulls"],
        ),
        (first, &["<container|image>"]),
    ];
    for (text, words) in &cases {
        for w in *words {
            assert!(text.contains(w), "{w:?} not in {text:?}");
        }
        assert!(
            !text.trim_start().contains("  "),
            "a run of spaces: {text:?}"
        );
    }
}

#[test]
fn parsing_stops_at_the_image_name() {
    let o = parse(&v(&["-e", "A=1", "alpine", "ls", "-l", "-e"])).unwrap();
    assert_eq!(o.env, v(&["A=1"]));
    assert_eq!(o.image.as_deref(), Some("alpine"));
    assert_eq!(o.command, v(&["ls", "-l", "-e"]));
}

/// ⛔ The difference from `run`, and it is deliberate rather than an
/// omission: an image's Cmd is what `run` starts.
#[test]
fn exec_has_no_default_command() {
    assert_eq!(parse(&v(&["alpine"])).unwrap_err(), EXIT_CLI_ERROR);
    assert!(parse(&v(&["alpine", "true"])).is_ok());
}

/// ⭐ TODO/cli.md T-0801. Every flag the table ADMITS for this verb reaches
/// an arm of this parser. The other direction is held by construction: an
/// argument starting with `-` goes through `parity::admit` first, so an arm
/// for a flag with no row is unreachable rather than a second surface.
#[test]
fn every_flag_the_table_admits_is_handled_by_this_parser() {
    for r in crate::parity::TABLE
        .iter()
        .filter(|r| r.verb == "exec" && r.flag.is_some())
    {
        if r.status == crate::parity::Status::None {
            // ⚠ A `None` row is refused BY `admit`, so reaching an arm is
            // exactly what it must not do. Asserted the other way round.
            let got = parse(&v(&[
                r.flag.unwrap().split(',').next().unwrap().trim(),
                "img",
                "true",
            ]));
            assert_eq!(
                got.unwrap_err(),
                EXIT_FLAG_ERROR,
                "{:?} was not refused",
                r.flag
            );
            continue;
        }
        for spelling in r.flag.unwrap().split(',') {
            let f = spelling.trim();
            if crate::parity::help_spellings("exec").contains(&f) {
                assert_eq!(parse(&v(&[f])).unwrap_err(), 0, "{f} did not print usage");
                continue;
            }
            // ⚠ ASSERTED ON THE EXIT CODE, not on a shape parsing. A
            // valued flag needs a value, a boolean one does not, and one
            // with a closed set of values (`--pull`) rejects any value this
            // test could invent: all three are legitimate and only one of
            // them parses. What no legitimate arm ever returns is
            // EXIT_RUNTIME_ERROR, which is the fallback arm's own code and
            // means exactly "the table admits this flag and nothing
            // implements it".
            // ⚠ The assertion is `parity::no_arm`'s panic. See the same
            // test in `run.rs` for why the code comparison it replaced
            // stopped being able to fail.
            for shape in [v(&[f, "V", "img", "true"]), v(&[f, "img", "true"])] {
                let _ = parse(&shape);
            }
        }
    }
}

#[test]
fn a_flag_needing_a_value_does_not_swallow_the_image() {
    assert_eq!(parse(&v(&["--platform"])).unwrap_err(), EXIT_FLAG_ERROR);
    assert_eq!(parse(&v(&["-w"])).unwrap_err(), EXIT_FLAG_ERROR);
}

/// ⭐ TODO/machine.md T-1302, as in `run`: one tier value, and emulator
/// arguments that collect whole rather than splitting on whitespace.
/// ⛔ TODO/cli.md T-1712: `chroot` is a flag error.
#[test]
fn the_tier_flag_takes_machine_only_and_qemu_args_collect_whole() {
    assert_eq!(
        parse(&v(&["--podvm-tier=machine", "img", "true"]))
            .unwrap()
            .tier,
        Some(crate::tier::Want::Machine)
    );
    assert_eq!(
        parse(&v(&["--podvm-tier", "chroot", "img", "true"])).unwrap_err(),
        EXIT_FLAG_ERROR
    );
    assert_eq!(
        parse(&v(&["--podvm-tier=chroot", "img", "true"])).unwrap_err(),
        EXIT_FLAG_ERROR
    );
    assert_eq!(
        parse(&v(&["--podvm-tier=sandbox", "img", "true"])).unwrap_err(),
        EXIT_FLAG_ERROR
    );
    let o = parse(&v(&["--podvm-qemu-arg", "a b", "img", "true"])).unwrap();
    assert_eq!(o.qemu_args, v(&["a b"]));
}

/// ⭐ TODO/machine.md T-1305, as in `run`: the memory spelling parses to
/// bytes in both forms, and anything that is not a size is a flag error.
#[test]
fn the_mem_flag_parses_to_bytes_in_both_forms() {
    assert_eq!(
        parse(&v(&["--podvm-mem", "512M", "img", "true"]))
            .unwrap()
            .mem,
        Some(512 << 20)
    );
    assert_eq!(
        parse(&v(&["--podvm-mem=1G", "img", "true"])).unwrap().mem,
        Some(1 << 30)
    );
    assert_eq!(
        parse(&v(&["--podvm-mem=bogus", "img", "true"])).unwrap_err(),
        EXIT_FLAG_ERROR
    );
    assert_eq!(
        parse(&v(&["--podvm-mem", "0", "img", "true"])).unwrap_err(),
        EXIT_FLAG_ERROR
    );
}

/// ⭐ The banner and the machine-readable field are one pair of constants,
/// so a caller reading either gets the same answer.
#[test]
fn the_banner_says_what_inspect_reports() {
    let d = degradation();
    assert!(d.contains(crate::images::EXEC_MODE), "{d}");
    assert!(d.contains(crate::images::EXEC_SHARES), "{d}");
    assert!(d.contains("T-0505"), "{d}");
    // #510 (T-2088): a fresh entry takes the chroot or the userland rung,
    // which open no PID namespace, so the line and the usage name the
    // process table of this machine and never deny it.
    for text in [d.as_str(), EXEC_USAGE] {
        assert!(!text.contains("not the process table"), "{text}");
        assert!(text.contains("process table of this"), "{text}");
    }
}

/// PodUtils/podrunner#326: only a running container of the namespace rung
/// with a pid is entered by the join of its namespaces; each other one
/// takes the entry decision of the probe.
#[test]
fn exec_joins_only_a_running_container_of_the_namespace_rung() {
    use podvm_supervise::table::State;
    for (state, rung, pid, want) in [
        (State::Running, "namespace", Some(7), true),
        (State::Running, "namespace", None, false),
        (State::Exited, "namespace", Some(7), false),
        (State::Created, "namespace", None, false),
        (State::Running, "chroot", Some(7), false),
        (State::Running, "userland", Some(7), false),
        (State::Running, "syscall", Some(7), false),
    ] {
        assert_eq!(
            super::enter::joins_the_run(state, rung, pid),
            want,
            "{state:?} {rung} {pid:?}"
        );
    }
}

/// TODO/cli.md T-2061: `exec` into a container that ended is refused with
/// the code of the table (1, as docker); a running or created one goes on.
#[test]
fn exec_into_a_container_that_ended_is_refused() {
    use podvm_supervise::table::State;
    for (state, refused) in [
        (State::Running, false),
        (State::Created, false),
        (State::Exited, true),
        (State::Dead, true),
    ] {
        let got = super::ns::not_running("c1", state);
        assert_eq!(
            got,
            refused.then_some(podvm_image::error::EXIT_CLI_ERROR),
            "{state:?}"
        );
    }
}
