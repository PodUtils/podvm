use super::*;

#[test]
fn system_usage_is_plain_ascii() {
    // TODO/cli.md T-1336: `system --help` and its subverb usages
    // print on a constrained host; a glyph there is unrenderable.
    let bad = SYSTEM_USAGE.bytes().filter(|b| *b > 0x7F).count();
    assert_eq!(bad, 0, "system usage carries {bad} non-ASCII bytes");
}

/// ⛔ Every declared field is built, and every built field is declared. A
/// name in one list and not the other is a field that `--format` accepts
/// and renders blank, which is the wrong answer that looks right.
#[test]
fn the_declared_fields_are_the_built_ones() {
    let built: Vec<&str> = fields_from(Rung::Chroot, true, false, "/nowhere".into(), "env")
        .iter()
        .map(|(k, _)| *k)
        .collect();
    assert_eq!(built, FIELDS);
    for d in DOCUMENTS {
        assert!(FIELDS.contains(d), "{d} is a document and not a field");
    }
}

/// ⭐ T-0804 rule 4, as an assertion, for the namespace rung
/// (TODO/enter.md T-1339). Where the probe selects `namespace`,
/// podvm enters it: `.EnteredRung` reads `namespace`, equal to
/// `.Rung`, because "what podvm did" and "what this machine
/// would permit" agree here. The divergence the rule guards is
/// covered the other way by the userland test below.
#[test]
fn the_entered_rung_is_namespace_where_selected() {
    let fields = fields_from(Rung::Namespace, true, true, "/nowhere".into(), "env");
    assert_eq!(pick(&fields, "Rung"), "namespace");
    assert_eq!(pick(&fields, "EnteredRung"), "namespace");
}

/// ⭐ TODO/enter.md T-1317. Where the probe selects `interpose`
/// (chroot denied), the entered sequence is `userland`, not the
/// selection: the field names what `run` enters with.
#[test]
fn the_entered_rung_is_userland_where_chroot_is_denied() {
    let fields = fields_from(Rung::Interpose, false, false, "/nowhere".into(), "env");
    assert_eq!(pick(&fields, "Rung"), "interpose");
    assert_eq!(pick(&fields, "EnteredRung"), "userland");
    let fields = fields_from(Rung::Chroot, true, false, "/nowhere".into(), "env");
    assert_eq!(pick(&fields, "EnteredRung"), "chroot");
}

/// ⛔ TODO/cli.md T-1713. Where the probe selects `supervise` (ptrace and
/// the listener work) or `namespace` (user namespaces work) and chroot is
/// denied, `run` enters the userland rung, so the field reads `userland`:
/// what `run` enters, never what the probe selected. The cloud host of
/// experiment 356 selects `namespace` under its chroot-denied fixture.
#[test]
fn a_denied_chroot_reads_userland_whatever_the_selection() {
    for selection in [
        Rung::Supervise,
        Rung::Namespace,
        Rung::Chroot,
        Rung::Interpose,
    ] {
        let fields = fields_from(selection, false, false, "/nowhere".into(), "env");
        assert_eq!(pick(&fields, "Rung"), selection.word());
        assert_eq!(pick(&fields, "EnteredRung"), "userland", "{selection:?}");
    }
    let fields = fields_from(Rung::Supervise, true, false, "/nowhere".into(), "env");
    assert_eq!(pick(&fields, "EnteredRung"), "chroot");
}

/// ⭐ T-0801's `Prove`, without a shell: the template it names renders the
/// table, and what comes out parses as an array of the right shape.
#[test]
fn the_acceptance_template_renders_the_whole_table() {
    let fields = vec![("Parity", parity::json())];
    let out = format::render_with_documents("{{json .Parity}}", &fields, DOCUMENTS).unwrap();
    let doc: serde_json::Value = serde_json::from_str(&out).unwrap();
    let arr = doc.as_array().unwrap();
    assert!(arr.len() >= 60, "{} rows", arr.len());
    assert!(arr.iter().all(|r| {
        matches!(
            r["status"].as_str(),
            Some("Native") | Some("Degraded") | Some("Stub") | Some("None")
        )
    }));
}

/// TODO/cli.md T-1337: `system df` decides its arguments before it
/// touches the store, so `--help` prints without one and a bad flag
/// is a flag error without one. Both arms run hermetic here.
#[test]
fn df_help_and_bad_flag_need_no_store() {
    assert_eq!(df("system df", &["--help".to_string()]), 0);
    assert_eq!(
        df("system df", &["--bogus".to_string()]),
        podvm_image::error::EXIT_FLAG_ERROR
    );
    assert_eq!(
        df("system df", &["some-image".to_string()]),
        podvm_image::error::EXIT_FLAG_ERROR
    );
}

/// T-1519 (`80-interposer-abi.sh` check E). `system abi` reports three
/// exit codes: 0 admitted, 1 refused with the reason on stderr, 2 a file
/// podvm could not read. The unreadable and refused arms are pinned
/// here with hermetic inputs: two bogus paths for 2, and the test
/// binary against itself for 1 (same machine, but no libc SONAME or
/// libc name, so gate 2 of `admits` refuses on every host). The
/// admitted arm needs a real admitted pair and stays with the live
/// `80` pairings; only the return codes are asserted, never the
/// streams.
#[test]
fn abi_reports_unreadable_refused_and_arity() {
    let bogus = |n: &str| {
        std::env::temp_dir()
            .join(format!("podvm-abi-{n}-{}", std::process::id()))
            .to_string_lossy()
            .into_owned()
    };
    assert_eq!(
        abi(
            "system abi",
            &[bogus("object"), bogus("libc")]
                .iter()
                .map(|s| s.to_string())
                .collect::<Vec<_>>()
        ),
        125,
        "#521: an unreadable file is a code of the published table"
    );
    let me = std::env::current_exe()
        .unwrap()
        .to_string_lossy()
        .into_owned();
    assert_eq!(
        abi("system abi", &[me.clone(), me]),
        1,
        "the binary against itself must refuse, not admit"
    );
    assert_eq!(
        abi("system abi", &["only-one-path".to_string()]),
        EXIT_CLI_ERROR
    );
}

/// TODO/cli.md T-1766: `probe` names the rung that `run` enters. Where the
/// probes select `namespace` and chroot is denied, it reads `userland`,
/// and `probe --strict` then refuses.
#[test]
fn probe_names_the_entered_rung() {
    use podvm_probe::verdict::Outcome;
    let ok = |n: &'static str| (n, Outcome::ok());
    let mut rows = vec![ok("clone(CLONE_NEWNS)"), ok("mount(tmpfs,/mnt)")];
    let usable = podvm_probe::Findings {
        rows: [rows.clone(), vec![ok("chroot(/tmp)")]].concat(),
        ..podvm_probe::Findings::empty()
    };
    let mut s = podvm_probe::select::Selection::choose(&usable);
    to_entered(&usable, &mut s);
    assert_eq!(s.rung, Rung::Namespace);
    rows.push(("chroot(/tmp)", Outcome::denied(podvm_probe::sys::EPERM)));
    let denied = podvm_probe::Findings {
        rows,
        ..podvm_probe::Findings::empty()
    };
    let mut s = podvm_probe::select::Selection::choose(&denied);
    assert_eq!(s.rung, Rung::Namespace, "the probes select namespace");
    to_entered(&denied, &mut s);
    assert_eq!(s.rung, Rung::Userland);
}

/// podcrates C338: podvm wraps a reason of pod-enter in its printer. Each
/// line holds at most 76 columns, the lines after the first are indented,
/// and no word is lost or cut.
#[test]
fn a_refusal_wraps_at_76_columns() {
    let text = format!(
        "refused: {}",
        "the object imports a symbol that the libc does not define ".repeat(5)
    );
    let out = wrap(&text, 76, "  ");
    for (i, l) in out.lines().enumerate() {
        assert!(
            l.chars().count() <= 76,
            "line {i} is {} columns: {l}",
            l.chars().count()
        );
        assert_eq!(l.starts_with("  "), i > 0, "{out}");
    }
    let words = |s: &str| s.split_whitespace().map(str::to_string).collect::<Vec<_>>();
    assert_eq!(words(&out), words(&text));
    assert_eq!(wrap("short", 76, "  "), "short\n");
}

/// TODO/probe.md T-1812: `probe --cached` answers from the findings of the
/// cache with the same selection and the same entered rung as the live
/// `probe`, so the two give one rung (the cache gave the selection alone:
/// `supervise` where `probe` gave `userland`).
#[test]
fn probe_cached_rung_is_the_live_rung() {
    let findings = podvm_probe::run();
    let mut live = podvm_probe::select::Selection::choose(&findings);
    to_entered(&findings, &mut live);
    let (document, _) = podvm_image::probe_cache::measure("a test");
    let probe = podvm_image::probe_cache::Probe {
        document,
        source: podvm_image::probe_cache::Source::Measured("a test".into()),
        path: std::path::PathBuf::new(),
        not_written: None,
    };
    let (cached, _) = probe.findings().expect("the document carries its findings");
    let mut served = podvm_probe::select::Selection::choose(&cached);
    to_entered(&cached, &mut served);
    assert_eq!(served.rung, live.rung);
}

/// TODO/cli.md T-1834: the boolean and the counts of `system info` are
/// JSON values, not strings; the text template prints them as before.
#[test]
fn info_json_types_are_a_boolean_and_numbers() {
    let f = vec![
        ("StrictOk", "false".to_string()),
        ("Verbs", "80".to_string()),
        ("Version", "0.0.0".to_string()),
    ];
    let r = |t: &str| crate::format::render_with_documents(t, &f, DOCUMENTS).unwrap();
    assert_eq!(r("{{json .StrictOk}}"), "false");
    assert_eq!(r("{{json .Verbs}}"), "80");
    assert_eq!(r("{{json .Version}}"), "\"0.0.0\"");
    assert_eq!(r("{{.StrictOk}} {{.Verbs}}"), "false 80");
}
