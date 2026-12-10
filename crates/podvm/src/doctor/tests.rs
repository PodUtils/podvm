use super::*;

#[test]
fn doctor_usage_is_plain_ascii() {
    // TODO/cli.md T-1336: usages print on a constrained host.
    let bad = DOCTOR_USAGE.bytes().filter(|b| *b > 0x7F).count();
    assert_eq!(bad, 0, "doctor usage carries {bad} non-ASCII bytes");
}

/// The winquick shape, held: a fail carries exactly one fix, health
/// agrees with the problem list, and the incomplete assessment
/// outranks a failed one.
#[test]
fn health_agrees_with_the_problem_list() {
    let mut d = Doctor::default();
    assert_eq!(d.exit_code(false), 0);
    d.ok("emu", "qemu=ok".to_string());
    d.note("kvm", "missing under tcg".to_string());
    assert_eq!(d.exit_code(false), 0);
    d.fail("accel", "denied".to_string(), "install QEMU".to_string());
    assert_eq!(d.exit_code(false), 1);
    let text = d.render("tcg");
    assert!(text.contains("fail accel: denied\n"));
    assert!(text.contains("fix: install QEMU\n"));
    assert!(text.contains("\nmachine profile: tcg\n"));
    assert_eq!(d.fixes.len(), 1);
    d.unrunnable("prlimit(RLIMIT_FSIZE)");
    assert_eq!(d.exit_code(false), 2);
    assert!(d.render("refused").contains("unmeasured: "));
}

/// TODO/cli.md T-1337: doctor decides its arguments before it
/// probes, so `--help` prints and a bad flag refuses hermetic.
#[test]
fn doctor_help_and_bad_flag_need_no_probe() {
    assert_eq!(doctor("doctor", &["--help".to_string()]), 0);
    assert_eq!(
        doctor("doctor", &["--bogus".to_string()]),
        podvm_image::error::EXIT_FLAG_ERROR
    );
    assert_eq!(
        doctor("doctor", &["some-thing".to_string()]),
        podvm_image::error::EXIT_FLAG_ERROR
    );
}

/// TODO/image.md T-1418. The `store_exec` row answers from the
/// directory, not the process store: `yes` with a 0 on a writable
/// directory, and a refusal naming the path where nothing can probe.
#[test]
#[cfg(unix)]
fn store_exec_row_reports_yes_on_a_writable_directory() {
    let d = std::env::temp_dir().join(format!("podvm-doctor-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    assert_eq!(store_exec_row_at(&d), 0);
    let _ = std::fs::remove_dir_all(&d);
    // Not a directory podvm can write a probe into: an error naming
    // the path, never a "no".
    assert_eq!(store_exec_row_at(&d.join("absent")), 2);
}

/// T-1690 (issue 214): the soft limit is the ceiling. A soft 1 GiB with
/// an infinite hard limit is judged at 1 GiB, not passed as "no ceiling".
#[test]
fn the_ceiling_is_the_soft_limit() {
    const GIB: u64 = 1 << 30;
    let ok = judge_ceiling(GIB, u64::MAX, 4 * GIB, "/s").unwrap();
    assert!(ok.contains("covers the 1.00 GiB"), "{ok}");
    assert!(ok.contains("hard limit is infinity"), "{ok}");
    let short = judge_ceiling(GIB, u64::MAX, GIB / 2, "/s").unwrap_err();
    assert!(short.contains("below the 1.00 GiB"), "{short}");
    let equal = judge_ceiling(GIB, GIB, 2 * GIB, "/s").unwrap();
    assert!(!equal.contains("hard"), "{equal}");
    let both = judge_ceiling(GIB, 2 * GIB, GIB / 2, "/s").unwrap_err();
    assert!(both.contains("hard limit is 2.00 GiB"), "{both}");
}

/// TODO/enter.md T-1688: the row `memfd_exec` reads the probe's answer.
/// A hold is ok, a denial fails with the fix where chroot is denied and
/// notes it where chroot holds, and an unmeasured probe is a note.
#[test]
fn the_memfd_exec_row_follows_the_probe() {
    use podvm_enter::memfd::MemfdExec;
    use podvm_probe::sys;
    let sealed = MemfdExec::NoMemfd {
        sysctl: Some(2),
        errno: sys::EACCES,
    };
    let mut d = Doctor::default();
    examine_memfd_exec(false, &sealed, &mut d);
    assert_eq!(d.exit_code(false), 1);
    let text = d.render("tcg");
    assert!(
        text.contains("fail memfd_exec: denied by vm.memfd_noexec=2"),
        "{text}"
    );
    assert!(text.contains("fix: set vm.memfd_noexec to 0"), "{text}");

    let mut d = Doctor::default();
    examine_memfd_exec(true, &sealed, &mut d);
    assert_eq!(d.exit_code(false), 0);
    let text = d.render("tcg");
    assert!(
        text.contains("note memfd_exec: denied by vm.memfd_noexec=2"),
        "{text}"
    );
    assert!(
        text.contains("only PODVM_MODE=memfd needs it; fix: set"),
        "{text}"
    );
    assert!(d.fixes.is_empty());

    let mut d = Doctor::default();
    examine_memfd_exec(false, &MemfdExec::Exec { sysctl: Some(1) }, &mut d);
    assert_eq!(d.exit_code(false), 0);
    assert!(d.render("tcg").contains("ok memfd_exec: a memfd executes"));

    let mut d = Doctor::default();
    let un = MemfdExec::Unmeasured {
        step: "clone(2) for the probe child",
        why: "EAGAIN (11)".to_string(),
    };
    examine_memfd_exec(false, &un, &mut d);
    assert_eq!(d.exit_code(false), 0);
    assert!(d.render("tcg").contains("note memfd_exec: not measured"));
}

/// TODO/supervise.md T-1715, T-2108 (OR-B42-08). A store whose table is open
/// to group or other is a note with the real modes and the `chmod` that
/// fixes it, never a failure; a root of mode 755 whose parts are closed, and
/// a private root, are ok.
#[test]
fn the_store_mode_row_names_an_exposed_table_by_its_modes() {
    use crate::store_reach::Reach;
    let root = std::path::Path::new("/s/podvm");
    let mut d = Doctor::default();
    let open = Reach {
        root: 0o755,
        table: Some(0o644),
        containers: Some(0o700),
    };
    examine_store_mode(root, Some(open), &mut d);
    assert_eq!(d.exit_code(false), 0);
    let text = d.render("tcg");
    assert!(
        text.contains("note store_mode: /s/podvm is mode 755 and the container table is mode 644"),
        "{text}"
    );
    assert!(text.contains("keeps each -e value"), "{text}");
    assert!(text.contains("chmod 700 /s/podvm"), "{text}");
    assert!(d.fixes.is_empty());

    // The report of OR-B42-08: root 755, table 600, containers/ 700.
    let mut d = Doctor::default();
    let closed = Reach {
        root: 0o755,
        table: Some(0o600),
        containers: Some(0o700),
    };
    examine_store_mode(root, Some(closed), &mut d);
    assert_eq!(d.exit_code(false), 0);
    let text = d.render("tcg");
    assert!(
        text.contains("ok store_mode: /s/podvm is mode 755"),
        "{text}"
    );
    assert!(text.contains("table is mode 600"), "{text}");
    assert!(!text.contains("note store_mode"), "{text}");

    // A root that exists and is closed; a root that is not there yet
    // (T-2273: a doctor creates none).
    let here = std::env::temp_dir();
    let mut d = Doctor::default();
    examine_store_mode(&here, None, &mut d);
    assert_eq!(d.exit_code(false), 0);
    let line = format!(
        "ok store_mode: {} is reachable by its owner only",
        here.display()
    );
    assert!(d.render("tcg").contains(&line));
    let mut d = Doctor::default();
    examine_store_mode(root, None, &mut d);
    assert!(d
        .render("tcg")
        .contains("ok store_mode: /s/podvm does not exist yet; podvm creates it"));
}

/// TODO/cli.md T-1667: a MISSING of the scope group fails only under
/// `--strict`, with its fix; "cannot be fixed on this host" never fails.
#[test]
fn a_missing_scope_capability_fails_only_under_strict() {
    let mut d = Doctor::default();
    d.ok("scope.openat2", "answers".into());
    d.cannot("scope.native-static", "the kernel refuses the prctl".into());
    assert_eq!((d.exit_code(false), d.exit_code(true)), (0, 0));
    d.missing("scope.incus", "no incusd".into(), "start one".into());
    assert_eq!((d.exit_code(false), d.exit_code(true)), (0, 1));
    let r = d.render("tcg");
    assert!(r.contains("MISSING scope.incus: no incusd"), "{r}");
    assert!(
        r.contains("cannot scope.native-static: cannot be fixed on this host: the kernel"),
        "{r}"
    );
    assert!(r.contains("fix: scope.incus: start one"), "{r}");
}

/// TODO/cli.md T-2273 (PodUtils/podvm#784). The facts of a host with no
/// probe row, and the facts that doctor measures beside the probe set.
fn bare_facts<'a>(
    f: &'a podvm_probe::Findings,
    a: &'a podvm_probe::machine::Assessment,
) -> rungs::Facts<'a> {
    rungs::Facts {
        findings: f,
        assessed: a,
        chroot_reachable: false,
        backend: podvm_probe::kvm::Backend::Unknown,
        accel_want: None,
        pvm: podvm_probe::pvm_host::Route::Unset,
        pvm_host: pod_hostprobe::hostfacts::Readiness {
            loaded: false,
            missing: vec!["the CPU flag fsgsbase".into()],
        },
        runsc_userns: Ok(Ok(())),
        runsc_local: Ok(None),
        runsc_pinned: Ok(("9".into(), false)),
        native_static: Some((Status::Cannot, "the kernel refuses the prctl".into())),
        incus: Some((
            Status::Missing,
            "no incusd".into(),
            Some("start one".into()),
        )),
        interposer: (true, false),
        machine: machine_state::standing(a, &machine_state::Qemu::OnPath),
        machine_assets: rungs::MachineAssets {
            qemu: machine_state::Qemu::OnPath,
            program: Some("/usr/bin/qemu-system-x86_64".into()),
            share: "/usr/share/qemu".into(),
            firmware: [("edk2-x86_64-code.fd", true), ("edk2-i386-vars.fd", false)],
            kernel_var: None,
            kernel_held: None,
            kernel_pinned: true,
        },
    }
}

/// TODO/cli.md T-2273: one table pins the document of `--json`. Each case
/// changes one fact; each row of each case has the keys and the types of
/// the schema, the rungs and the assets come in the order of the tables,
/// and the text and the JSON give the same answer, reason and fix for each
/// row. The answer of a row never moves the exit code.
#[test]
fn the_json_document_and_the_text_come_from_one_table() {
    use podvm_probe::pvm_host::Route;
    let f = podvm_probe::Findings::empty();
    let a = podvm_probe::machine::assess(&f);
    let sel = podvm_probe::select::Selection::choose(&f);
    type Edit = fn(&mut rungs::Facts);
    // (case, edit of the facts, rung, the answer that the rung gives)
    let cases: &[(&str, Edit, &str, serde_json::Value)] = &[
        ("bare", |_| {}, "runsc", "not_tested".into()),
        (
            "a check that hangs",
            |x| x.runsc_userns = Err("the check gave no answer in 10 s".into()),
            "runsc",
            "not_tested".into(),
        ),
        (
            "no user namespace",
            |x| x.runsc_userns = Ok(Err("denied".into())),
            "runsc",
            false.into(),
        ),
        (
            "a runsc on PATH",
            |x| x.runsc_local = Ok(Some("/bin/runsc".into())),
            "runsc",
            true.into(),
        ),
        (
            "chroot reachable",
            |x| x.chroot_reachable = true,
            "chroot",
            true.into(),
        ),
        ("chroot denied", |_| {}, "chroot", false.into()),
        (
            "no scope check",
            |x| x.incus = None,
            "incus",
            "not_tested".into(),
        ),
        ("no incusd", |_| {}, "incus", false.into()),
        (
            "an incomplete pvm route",
            |x| x.pvm = Route::Incomplete("PODVM_PVM_MODULES is not set".into()),
            "pvm",
            false.into(),
        ),
        ("no emulator", |_| {}, "machine-tcg", false.into()),
        // podcrates `v0.93.0`: the refusal names what kvm_pvm needs.
        ("no /dev/kvm", |_| {}, "machine-kvm", false.into()),
        (
            "native-static cannot",
            |_| {},
            "native-static",
            false.into(),
        ),
    ];
    for (case, edit, rung, want) in cases {
        let mut x = bare_facts(&f, &a);
        edit(&mut x);
        let mut d = Doctor::default();
        d.ok("emu", "qemu=ok".into());
        let before = (d.exit_code(false), d.exit_code(true));
        d.rungs = rungs::rows(&x, &sel, "userland");
        d.assets = rungs::assets(&x);
        d.selected = Some(rungs::Selected {
            rung: "userland",
            why: vec!["because".into()],
        });
        // T-2307: the rung of a box, from the facts of the same rows.
        let ladder = crate::boxes::rung::ladder(&f, rungs::outside(&d.rungs));
        d.boxes = crate::boxes::select::answers(&ladder);
        assert_eq!((d.exit_code(false), d.exit_code(true)), before, "{case}");
        let doc = d.json("tcg", false);
        let text = d.render("tcg");
        let top: Vec<&str> = doc
            .as_object()
            .unwrap()
            .keys()
            .map(|k| k.as_str())
            .collect();
        let mut want_top = vec![
            "assets",
            "box",
            "checks",
            "config",
            "exit",
            "fixes",
            "machine_profile",
            "machine_state",
            "rungs",
            "schema",
            "selected",
            "unmeasured",
        ];
        want_top.sort();
        let mut got_top = top.clone();
        got_top.sort();
        assert_eq!(got_top, want_top, "{case}");
        assert_eq!(doc["schema"], 1, "{case}");
        assert_eq!(doc["selected"]["rung"], "userland", "{case}");
        for (a, j) in d.boxes.iter().zip(doc["box"].as_array().unwrap()) {
            assert_eq!(j, &a.json(), "{case}");
            assert!(text.lines().any(|l| l == a.line()), "{case}: {text}");
        }
        // T-2312: each profile with each trust.
        assert_eq!(doc["box"].as_array().map(Vec::len), Some(8), "{case}");
        assert!(
            text.contains("\nselected: userland (because)\n"),
            "{case}: {text}"
        );
        for (kind, list, names) in [
            ("rung", &doc["rungs"], rungs::RUNGS),
            ("asset", &doc["assets"], rungs::ASSETS),
        ] {
            let rows = list.as_array().unwrap();
            let got: Vec<&str> = rows.iter().map(|r| r[kind].as_str().unwrap()).collect();
            assert_eq!(got, names, "{case}: the order of the {kind} rows");
            for r in rows {
                let o = r.as_object().unwrap();
                let mut keys: Vec<&str> = o.keys().map(|k| k.as_str()).collect();
                keys.sort();
                let mut want_keys = vec![kind, "available", "evidence", "fix", "reason"];
                want_keys.sort();
                assert_eq!(keys, want_keys, "{case}: {r}");
                let av = &r["available"];
                assert!(av.is_boolean() || *av == "not_tested", "{case}: {r}");
                assert!(
                    r["reason"].is_null() || r["reason"].is_string(),
                    "{case}: {r}"
                );
                assert!(r["fix"].is_null() || r["fix"].is_string(), "{case}: {r}");
                assert!(
                    r["evidence"]
                        .as_object()
                        .unwrap()
                        .values()
                        .all(|v| v.is_string()),
                    "{case}: {r}"
                );
                // A refusal says why; an available row has no reason to fix.
                if *av == false {
                    assert!(r["reason"].is_string(), "{case}: {r}");
                }
                if *av == true {
                    assert!(r["fix"].is_null(), "{case}: {r}");
                }
                // The text line of the row, from the JSON.
                let word = match av {
                    serde_json::Value::Bool(true) => "yes",
                    serde_json::Value::Bool(false) => "no",
                    _ => "not_tested",
                };
                let mut line = format!("{kind} {}: {word}", r[kind].as_str().unwrap());
                if let Some(why) = r["reason"].as_str() {
                    line.push_str(&format!(": {why}"));
                }
                if let Some(fix) = r["fix"].as_str() {
                    line.push_str(&format!("; fix: {fix}"));
                }
                assert!(
                    text.lines().any(|l| l == line),
                    "{case}: the text has no line {line:?}:\n{text}"
                );
            }
        }
        let row = doc["rungs"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["rung"] == *rung)
            .unwrap();
        assert_eq!(row["available"], *want, "{case}: {row}");
        if *case == "no /dev/kvm" {
            let pvm = "kvm_pvm needs: the CPU flag fsgsbase";
            assert_eq!(row["evidence"]["pvm_host"], pvm, "{case}: {row}");
        }
    }
}

/// TODO/cli.md T-2273: `--json` with `store_exec` is a flag error, before
/// any probe.
#[test]
fn json_with_store_exec_is_refused() {
    assert_eq!(
        doctor("doctor", &["--json".to_string(), "store_exec".to_string()]),
        podvm_image::error::EXIT_FLAG_ERROR
    );
}

/// TODO/cli.md T-2273: a probe that gives no answer in its bound is an
/// `Err` with one line, not a hang.
#[test]
fn a_probe_with_no_answer_in_its_bound_is_an_error() {
    let quick = std::time::Duration::from_secs(5);
    assert_eq!(rungs::bounded("a test probe", quick, || 7), Ok(7));
    let hangs = rungs::bounded("a test probe", std::time::Duration::from_millis(50), || {
        std::thread::sleep(std::time::Duration::from_secs(2));
        7
    });
    assert_eq!(
        hangs,
        Err("a test probe gave no answer in 50 ms".to_string())
    );
}
