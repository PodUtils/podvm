use super::*;

fn v(xs: &[&str]) -> Vec<String> {
    xs.iter().map(|s| (*s).to_string()).collect()
}

/// T-0413: the guest path rides beside the exec, a stale one is
/// scrubbed first, and nothing rides where nothing resolves.
#[test]
fn push_guest_exe_sets_scrubs_and_skips() {
    let d = std::env::temp_dir().join(format!("podvm-run-exe-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(d.join("bin")).unwrap();
    std::fs::write(d.join("bin/prog"), b"\x7fELF").unwrap();
    let root = d.to_string_lossy().to_string();
    let dirs = vec![std::ffi::OsString::from("/bin")];
    let mut env = vec![
        "PODVM_GUEST_EXE=/stale".to_string(),
        "PATH=/bin".to_string(),
    ];
    push_guest_exe(&mut env, &root, "prog", &dirs);
    assert_eq!(
        env.iter()
            .filter(|e| e.starts_with("PODVM_GUEST_EXE="))
            .count(),
        1,
        "{env:?}"
    );
    assert!(
        env.iter().any(|e| e == "PODVM_GUEST_EXE=/bin/prog"),
        "{env:?}"
    );
    let mut env = vec!["A=1".to_string()];
    push_guest_exe(&mut env, &root, "absent", &dirs);
    assert!(
        !env.iter().any(|e| e.starts_with("PODVM_GUEST_EXE=")),
        "{env:?}"
    );
    let _ = std::fs::remove_dir_all(&d);
}

/// ⭐ TODO/enter.md T-1407: `--unsafe-host-paths` parses, and is off
/// unless asked for.
#[test]
fn unsafe_host_paths_parses_and_defaults_off() {
    assert!(
        parse("run", &v(&["--unsafe-host-paths", "img"]))
            .unwrap()
            .unsafe_host_paths
    );
    assert!(!parse("run", &v(&["img"])).unwrap().unsafe_host_paths);
}

/// ⭐ TODO/cli.md T-1415: `--strict=all` keeps the T-0804 refusal of
/// every difference, and anything else after `=` is a flag error.
#[test]
fn strict_all_parses_and_anything_else_is_a_flag_error() {
    let o = parse("run", &v(&["--strict=all", "img"])).unwrap();
    assert!(o.ask.strict);
    assert!(o.ask.strict_all);
    let o = parse("run", &v(&["--strict", "img"])).unwrap();
    assert!(o.ask.strict);
    assert!(!o.ask.strict_all);
    assert_eq!(
        parse("run", &v(&["--strict=sometimes", "img"])).unwrap_err(),
        EXIT_FLAG_ERROR
    );
}

/// ⭐ TODO/cli.md T-1416: `-q`/`--quiet` forces the banner off and
/// `--verbose` prints it, including bundled with `-i`. `-v` is NOT
/// among them: it is docker's `--volume` (TODO/enter.md T-1653), and it
/// takes the next argument as its value.
#[test]
fn quiet_and_verbose_parse() {
    let o = parse("run", &v(&["-q", "img"])).unwrap();
    assert!(o.ask.quiet);
    assert!(!o.ask.verbose);
    let o = parse("run", &v(&["--verbose", "img"])).unwrap();
    assert!(o.ask.verbose);
    let o = parse("run", &v(&["-qi", "img"])).unwrap();
    assert!(o.ask.quiet);
    assert_eq!(
        parse("run", &v(&["-v", "img"])).unwrap_err(),
        EXIT_FLAG_ERROR
    );
}

/// ⭐ TODO/enter.md T-1653. `-v`, `--volume`, `--volume=` and a cluster
/// each give one pair with the canonical host path; `:ro` marks its guest
/// path read-only (TODO/cli.md T-1655); a second pair at one guest path is
/// a flag error before anything is fetched.
#[test]
fn volumes_parse_in_each_spelling() {
    let d = std::env::temp_dir().join(format!("podvm-runvol-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let h = std::fs::canonicalize(&d)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let a = format!("{h}:/a");
    let b = format!("--volume={h}:/b");
    let c = format!("-iv{h}:/c");
    let o = parse(
        "run",
        &v(&["-v", &a, "--volume", &format!("{h}:/d"), &b, &c, "img"]),
    )
    .unwrap();
    let guests: Vec<_> = o.volumes.iter().map(|x| x.guest.as_str()).collect();
    assert_eq!(guests, ["/a", "/d", "/b", "/c"]);
    assert!(o.volumes.iter().all(|x| x.host == h), "{:?}", o.volumes);
    assert!(!o.ask.verbose);
    let ro = format!("{h}:/a:ro");
    let o = parse("run", &v(&["-v", &ro, "--read-only", "img"])).unwrap();
    assert_eq!(o.ro_volumes, ["/a"]);
    assert!(o.read_only);
    assert_eq!(
        parse("run", &v(&["-v", &a, "-v", &a, "img"])).unwrap_err(),
        EXIT_FLAG_ERROR
    );
    let _ = std::fs::remove_dir_all(&d);
}

/// TODO/enter.md T-1804: `--read-only -v H:/data/:ro` keeps one spelling
/// of the guest path, so the read-only table has no `rw:` entry for it.
#[test]
fn read_only_table_of_a_volume_with_a_trailing_slash() {
    let d = std::env::temp_dir().join(format!("podvm-t1804-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
    let h = std::fs::canonicalize(&d)
        .unwrap()
        .to_str()
        .unwrap()
        .to_string();
    let spec = format!("{h}:/data/:ro");
    let o = parse("run", &v(&["--read-only", "-v", &spec, "img"])).unwrap();
    assert_eq!(o.volumes[0].guest, "/data");
    assert_eq!(o.ro_volumes, ["/data"]);
    let table = crate::lifecycle::volume::read_only_table(true, &o.ro_volumes, &o.volumes);
    assert_eq!(table, "ro:/,rw:/dev,ro:/data");
    let _ = std::fs::remove_dir_all(&d);
}

/// ⭐ TODO/supervise.md T-1421. The foreground record shape this verb
/// relies on: `create` writes it, a table update lands it `Exited`
/// with the code and the times, `ps -a` lists it, and `logs` reads
/// the file at its log path. Pinned here so a record drift fails
/// here instead of on the drive.
#[test]
#[cfg(unix)]
fn a_foreground_record_lands_exited_with_logs() {
    let dir = std::env::temp_dir().join(format!("podvm-fg-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = podvm_image::Store::open(&dir).unwrap();
    let c = podvm_supervise::create(
        &store,
        Some("fg1"),
        "img",
        "sha256:0",
        "/tmp",
        vec!["echo".into(), "hi".into()],
        Vec::new(),
        "/".into(),
        "userland",
        Vec::new(),
        0,
        Vec::new(),
    )
    .unwrap();
    std::fs::write(podvm_supervise::table::log_path(&store, &c.id), b"hi\n").unwrap();
    let id = c.id.clone();
    podvm_supervise::table::update(&store, |t| {
        match t.containers.iter_mut().find(|x| x.id == id) {
            Some(x) => {
                x.state = podvm_supervise::table::State::Exited;
                x.exit_code = Some(0);
                x.started_at = Some("s".into());
                x.finished_at = Some("f".into());
                Ok(())
            }
            None => Err(podvm_supervise::Error::new("gone")),
        }
    })
    .unwrap();
    let list = podvm_supervise::list(&store, true).unwrap();
    let got = list
        .iter()
        .find(|x| x.name == "fg1")
        .expect("fg1 is listed");
    assert_eq!(got.status(), "Exited (0)");
    assert_eq!(
        podvm_supervise::logs(&store, "fg1").unwrap(),
        b"hi\n",
        "logs reads the recorded output"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn every_usage_string_is_plain_ascii() {
    // TODO/cli.md T-1336: every `--help` path prints bytes 0x00-0x7F
    // only. `run`'s usage is the shared one (`create` and `exec`
    // print it too), so holding this one holds all three.
    let text = usage("run") + &usage("create") + &long_usage("run") + &long_usage("create");
    let bad = text.bytes().filter(|b| *b > 0x7F).count();
    assert_eq!(bad, 0, "run usage carries {bad} non-ASCII bytes");
}

/// ⛔ The rule a caller cannot work around if podvm gets it wrong.
#[test]
fn parsing_stops_at_the_image_name() {
    let o = parse("run", &v(&["--rm", "alpine", "ls", "-l", "--rm"])).unwrap();
    assert!(o.rm);
    assert_eq!(o.image.as_deref(), Some("alpine"));
    // ⛔ `-l` and the SECOND `--rm` belong to `ls`, not to podvm.
    assert_eq!(o.command, v(&["ls", "-l", "--rm"]));
}

#[test]
fn a_flag_needing_a_value_does_not_swallow_the_image() {
    assert_eq!(
        parse("run", &v(&["--platform"])).unwrap_err(),
        EXIT_FLAG_ERROR
    );
    assert_eq!(parse("run", &v(&["-e"])).unwrap_err(), EXIT_FLAG_ERROR);
}

#[test]
fn both_spellings_of_every_valued_flag_reach_the_same_place() {
    let a = parse(
        "run",
        &v(&["-e", "A=1", "-w", "/w", "--entrypoint", "/e", "img"]),
    )
    .unwrap();
    let b = parse(
        "run",
        &v(&["--env=A=1", "--workdir=/w", "--entrypoint=/e", "img"]),
    )
    .unwrap();
    assert_eq!(a.env, b.env);
    assert_eq!(a.workdir, b.workdir);
    assert_eq!(a.entrypoint, b.entrypoint);
    assert_eq!(a.image, b.image);
}

#[test]
fn an_unknown_pull_mode_is_invalid_input_and_not_a_silent_default() {
    assert_eq!(
        parse("run", &v(&["--pull", "sometimes", "img"])).unwrap_err(),
        EXIT_FLAG_ERROR
    );
    assert_eq!(
        parse("run", &v(&["--pull", "always", "img"])).unwrap().pull,
        "always"
    );
    assert_eq!(parse("run", &v(&["img"])).unwrap().pull, "missing");
}

/// ⭐ TODO/cli.md T-0801. Every flag the table ADMITS for this verb reaches
/// an arm of this parser. The other direction is held by construction: an
/// argument starting with `-` goes through `parity::admit` first, so an arm
/// for a flag with no row is unreachable rather than a second surface.
#[test]
fn every_flag_the_table_admits_is_handled_by_this_parser() {
    for r in crate::parity::TABLE
        .iter()
        .filter(|r| r.verb == "run" && r.flag.is_some())
    {
        let first = r.flag.unwrap().split(',').next().unwrap().trim();
        if crate::parity::default_of("run", first).is_some() {
            continue; // TODO/cli.md T-2250: `parity::docker_tests` holds these
        }
        if r.status == crate::parity::Status::None {
            // ⚠ A `None` row is refused BY `admit`, so reaching an arm is
            // exactly what it must not do. Asserted the other way round.
            let got = parse(
                "run",
                &v(&[
                    r.flag.unwrap().split(',').next().unwrap().trim(),
                    "img",
                    "true",
                ]),
            );
            assert_eq!(
                got.unwrap_err(),
                EXIT_FLAG_ERROR,
                "{:?} was not refused",
                r.flag
            );
            continue;
        }
        // TODO/cli.md T-2070 (C34): the help is the row that names
        // `--help`; `-h` is a spelling of `--hostname` here.
        let help = crate::parity::help_spellings("run");
        for spelling in r.flag.unwrap().split(',') {
            let f = spelling.trim();
            if help.contains(&f) {
                assert_eq!(
                    parse("run", &v(&[f])).unwrap_err(),
                    0,
                    "{f} did not print usage"
                );
                continue;
            }
            // ⚠ THE ASSERTION IS `parity::no_arm`'s PANIC, not a code
            // comparison. It used to compare against EXIT_RUNTIME_ERROR,
            // which was the fallback arm's own code and distinguishable
            // from a legitimate refusal's 2; T-0802 measured docker and
            // made a flag error 125 as well, so that comparison started
            // asserting `125 != 125` and could no longer fail. Both shapes
            // are tried because a valued flag needs a value, a boolean one
            // does not, and one with a closed set of values (`--pull`)
            // refuses any value this test could invent: all three are
            // legitimate, and only reaching the fallback arm is not.
            for shape in [v(&[f, "V", "img", "true"]), v(&[f, "img", "true"])] {
                let _ = parse("run", &shape);
            }
        }
    }
}

#[test]
/// ⚠ docker's own code for a required argument that is not there is 1 and
/// not 125: measured, `docker run` with no image exits 1. T-0802.
fn no_image_is_a_cli_error() {
    assert_eq!(parse("run", &v(&["--rm"])).unwrap_err(), EXIT_CLI_ERROR);
}

/// ⭐ TODO/machine.md T-1302. The tier flag takes one value, and the
/// emulator arguments collect whole: one token per occurrence, and a
/// value with a space stays one token rather than splitting.
/// ⛔ TODO/cli.md T-1712: `chroot` is a flag error, in both spellings.
#[test]
fn the_tier_flag_takes_machine_only_and_qemu_args_collect_whole() {
    assert_eq!(
        parse("run", &v(&["--podvm-tier=machine", "img"]))
            .unwrap()
            .tier,
        Some(crate::tier::Want::Machine)
    );
    assert_eq!(
        parse("run", &v(&["--podvm-tier", "chroot", "img"])).unwrap_err(),
        EXIT_FLAG_ERROR
    );
    assert_eq!(
        parse("run", &v(&["--podvm-tier=chroot", "img"])).unwrap_err(),
        EXIT_FLAG_ERROR
    );
    assert_eq!(
        parse("run", &v(&["--podvm-tier=sandbox", "img"])).unwrap_err(),
        EXIT_FLAG_ERROR
    );
    assert_eq!(
        parse("run", &v(&["--podvm-tier", "img"])).unwrap_err(),
        EXIT_FLAG_ERROR
    );
    let o = parse(
        "run",
        &v(&["--podvm-qemu-arg", "a", "--podvm-qemu-arg=b c", "img"]),
    )
    .unwrap();
    assert_eq!(o.qemu_args, v(&["a", "b c"]));
}

/// ⭐ TODO/machine.md T-1305: the memory spelling parses to bytes in both
/// forms, and anything that is not a size is a flag error.
#[test]
fn the_mem_flag_parses_to_bytes_in_both_forms() {
    assert_eq!(
        parse("run", &v(&["--podvm-mem", "512M", "img"]))
            .unwrap()
            .mem,
        Some(512 << 20)
    );
    assert_eq!(
        parse("run", &v(&["--podvm-mem=1G", "img"])).unwrap().mem,
        Some(1 << 30)
    );
    assert_eq!(
        parse("run", &v(&["--podvm-mem=bogus", "img"])).unwrap_err(),
        EXIT_FLAG_ERROR
    );
    assert_eq!(
        parse("run", &v(&["--podvm-mem", "0", "img"])).unwrap_err(),
        EXIT_FLAG_ERROR
    );
}

/// TODO/machine.md T-1808: the machine tier names each flag that its guest
/// does not honour, so that `run` refuses it before the boot; a run with
/// none of them names nothing.
#[test]
fn machine_refuses_each_unhonoured_flag() {
    let cases: [(&[&str], &str); 9] = [
        (&["--podvm-confine", "read=/tmp"], "--podvm-confine"),
        (&["--user", "1000"], "--user"),
        (&["--add-host", "a:1.2.3.4"], "--add-host"),
        (&["--read-only"], "--read-only"),
        (&["--tmpfs", "/mnt/x"], "--tmpfs"),
        (&["--ulimit", "nofile=512:512"], "--ulimit"),
        (&["--security-opt", "no-new-privileges"], "--security-opt"),
        (&["--cap-drop", "ALL"], "--cap-drop"),
        (&["--label", "a=b"], "--label"),
    ];
    for (flags, name) in cases {
        let mut a = vec!["--podvm-tier=machine"];
        a.extend_from_slice(flags);
        a.extend_from_slice(&["img", "true"]);
        let o = parse("run", &v(&a)).unwrap();
        let named = super::machine::unhonoured_flags(&o);
        assert!(
            named.iter().any(|f| f.contains(name)),
            "{flags:?}: {named:?}"
        );
    }
    let o = parse("run", &v(&["--podvm-tier=machine", "img", "true"])).unwrap();
    assert!(super::machine::unhonoured_flags(&o).is_empty());
}

/// TODO/cli.md T-1811: the `=` forms of `--podvm-net` and `--podvm-channel`
/// parse as their space forms, and a bad value is refused by name.
#[test]
fn eq_form_of_the_machine_flags_parses_as_the_space_form() {
    let o = parse("run", &v(&["--podvm-net=none", "img", "true"])).unwrap();
    assert!(o.net_none);
    let c = "/run/test/podvm.sock:127.0.0.1:8080";
    let a = parse("run", &v(&["--podvm-channel", c, "img"])).unwrap();
    let b = parse("run", &v(&[&format!("--podvm-channel={c}"), "img"])).unwrap();
    assert_eq!(a.channel, b.channel);
    assert!(b.channel.is_some());
    assert_eq!(
        parse("run", &v(&["--podvm-net=host", "img"])).unwrap_err(),
        EXIT_FLAG_ERROR
    );
}

/// TODO/cli.md T-1815: `run -d -t` and `create -t` are refused by name;
/// `run -t` stays a foreground terminal.
#[test]
fn detach_tty_is_refused_by_name() {
    assert_eq!(
        parse("run", &v(&["-d", "-t", "img", "true"])).unwrap_err(),
        EXIT_FLAG_ERROR
    );
    assert_eq!(
        parse("run", &v(&["-dt", "img", "true"])).unwrap_err(),
        EXIT_FLAG_ERROR
    );
    assert_eq!(
        parse("create", &v(&["-t", "img", "true"])).unwrap_err(),
        EXIT_FLAG_ERROR
    );
    assert!(parse("run", &v(&["-t", "img", "true"])).unwrap().tty);
}

/// TODO/machine.md T-1849: the help names the emulator that the machine
/// tier needs and `doctor` beside `--podvm-tier`, and says that
/// `--podvm-mem` sizes the virtual machine.
#[test]
fn machine_help_names_the_emulator_and_what_mem_sizes() {
    // TODO/cli.md T-2292: the long help, with its line breaks as spaces.
    let long = long_usage("run");
    let long = long.split_whitespace().collect::<Vec<_>>().join(" ");
    let tier = long
        .split("--podvm-tier T select")
        .nth(1)
        .and_then(|t| t.split(" --podvm-").next())
        .unwrap();
    assert!(
        tier.contains("qemu-system-x86_64") && tier.contains("podvm doctor"),
        "{tier}"
    );
    let mem = long
        .split("--podvm-mem S the")
        .nth(1)
        .and_then(|t| t.split(" --podvm-").next())
        .unwrap();
    assert!(
        mem.contains("memory of the virtual machine") && mem.contains("kernel keeps"),
        "{mem}"
    );
}
