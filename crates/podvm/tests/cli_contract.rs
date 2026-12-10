//! TODO/gate.md T-1946: the contract of the CLI, one table-driven walk of
//! each verb of the parity table (`system info --format '{{json .Parity}}'`).
//!
//! The parser, the help and the parity table are three texts that people
//! write by hand; the external QA of `0.2.0-beta.31` found 17 faults where
//! they disagreed, and two panics (`docs/methodology/quality.md`). For each
//! verb that podvm serves:
//!
//! 1. `VERB --help` exits 0;
//! 2. each flag row of the verb is named in that help;
//! 3. an unknown flag, and an argument that is not UTF-8, end with a code of
//!    the published table (0, 1, 79, 80, 125, 126, 127), never a panic, and with a
//!    line on stderr where the code is not 0.
//!
//! A new row, a new verb or a new flag is checked with no change here.

use std::os::unix::ffi::OsStrExt;
use std::process::{Command, Stdio};

mod host_image; // TODO/cli.md T-2087: an image of the host's programs

/// The exit codes of podvm's own answers (`podvm man`, EXIT STATUS).
const CODES: [i32; 7] = [0, 1, 79, 80, 125, 126, 127];

fn podvm<S: AsRef<std::ffi::OsStr>>(args: &[S], store: &std::path::Path) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_podvm"))
        .args(args)
        .current_dir(store)
        .env("PODVM_STORE", store.join("store"))
        .env("HOME", store)
        .env("PODVM_SPARE_TREE", "0")
        .env_remove("RUST_BACKTRACE")
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

/// Rows that are not verbs: the names that podvm answers to through
/// argv[0] (`docker`, `podman`, T-0803). `podvm docker` is no verb.
const NOT_VERBS: [&str; 2] = ["docker", "podman"];

/// Top-level names that only redirect to `podvm system VERB` (T-1832,
/// PodUtils/podvm#483): `podvm --help` names them under `system`.
const REDIRECTS: [&str; 5] = ["abi", "df", "info", "install-names", "prune"];

/// The verbs that podvm serves, each with the flags of its rows.
fn table(store: &std::path::Path) -> Vec<(String, Vec<String>)> {
    let out = podvm(&["system", "info", "--format", "{{json .Parity}}"], store);
    assert!(out.status.success());
    let rows: Vec<serde_json::Value> = serde_json::from_slice(&out.stdout).unwrap();
    let mut verbs: Vec<(String, Vec<String>)> = Vec::new();
    for r in &rows {
        let verb = r["verb"].as_str().unwrap_or_default().to_string();
        if NOT_VERBS.contains(&verb.as_str()) {
            continue;
        }
        match r["flag"].as_str() {
            // A verb that podvm refuses by name has no help to check.
            None if r["status"] == "None" => continue,
            None => {
                if !verbs.iter().any(|(v, _)| *v == verb) {
                    verbs.push((verb, Vec::new()));
                }
            }
            Some(f) if r["status"] != "None" => match verbs.iter_mut().find(|(v, _)| *v == verb) {
                Some((_, fs)) => fs.push(f.to_string()),
                None => verbs.push((verb, vec![f.to_string()])),
            },
            Some(_) => {}
        }
    }
    verbs
}

/// The spellings of one row (`-f, --force` gives `-f` and `--force`), each
/// with no value.
fn spellings(row: &str) -> Vec<String> {
    row.split(',')
        .map(|s| {
            let s = s.trim();
            let s = s.split(' ').next().unwrap_or(s);
            s.split('=').next().unwrap_or(s).to_string()
        })
        .filter(|s| !s.is_empty())
        .collect()
}

#[test]
fn each_verb_keeps_its_contract() {
    let dir = std::env::temp_dir().join(format!("podvm-t1946-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let verbs = table(&dir);
    assert!(verbs.len() > 30, "only {} verbs", verbs.len());
    let mut bad: Vec<String> = Vec::new();
    // PodUtils/podvm#520: the top help names each one-word verb.
    let top = podvm(&["--help"], &dir);
    let top = String::from_utf8_lossy(&top.stdout).to_string();
    for (verb, _) in &verbs {
        if !verb.contains(' ')
            && !REDIRECTS.contains(&verb.as_str())
            && !top.contains(&format!("  {verb} "))
        {
            bad.push(format!("podvm --help: no line of the verb {verb}"));
        }
    }
    for (verb, rows) in &verbs {
        let argv: Vec<&str> = verb.split(' ').collect();
        let mut help_argv = argv.clone();
        help_argv.push("--help");
        let h = podvm(&help_argv, &dir);
        let text = format!(
            "{}{}",
            String::from_utf8_lossy(&h.stdout),
            String::from_utf8_lossy(&h.stderr)
        );
        if h.status.code() != Some(0) {
            bad.push(format!("{verb} --help: exit {:?}", h.status.code()));
        }
        for row in rows {
            let names = spellings(row);
            // The row of the help (`-h` is `--hostname` in run, T-2070).
            if names.iter().any(|n| n == "--help") {
                continue;
            }
            if !names.iter().any(|n| text.contains(n.as_str())) {
                bad.push(format!("{verb} --help: no word of the row {row:?}"));
            }
        }
        let hostile: [&std::ffi::OsStr; 2] = [
            std::ffi::OsStr::new("--podvm-no-such-flag"),
            std::ffi::OsStr::from_bytes(b"\xff"),
        ];
        for h in hostile {
            let mut a: Vec<&std::ffi::OsStr> = argv.iter().map(std::ffi::OsStr::new).collect();
            a.push(h);
            let o = podvm(&a, &dir);
            let code = o.status.code();
            let shown = h.to_string_lossy();
            match code {
                // The panic hook of T-1947 turns a panic into exit 125
                // with this line: the line is the sign of a bug here.
                Some(_) if String::from_utf8_lossy(&o.stderr).contains("internal error") => {
                    bad.push(format!("{verb} {shown}: a panic of podvm"))
                }
                Some(c) if CODES.contains(&c) => {
                    if c != 0 && o.stderr.is_empty() {
                        bad.push(format!("{verb} {shown}: exit {c} with no line on stderr"));
                    }
                }
                _ => bad.push(format!(
                    "{verb} {shown}: exit {code:?} (a panic or a signal)"
                )),
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(
        bad.is_empty(),
        "{} breaks of the contract:\n{}",
        bad.len(),
        bad.join("\n")
    );
}

/// TODO/cli.md T-2292 (PodUtils/podvm#805): `run --help` is one line of
/// each flag, in at most 80 columns and under 120 lines, with the tiers
/// that take it; `system info --format '{{json .Flags}}'` gives the tiers
/// of each flag of `run` from the same table, and a record for each row of
/// `run` that podvm serves.
#[test]
fn run_help_is_one_line_of_each_flag_with_its_tiers() {
    let dir = std::env::temp_dir().join(format!("podvm-t2292-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let text = |args: &[&str]| {
        let o = podvm(args, &dir);
        assert_eq!(o.status.code(), Some(0), "{args:?}");
        String::from_utf8_lossy(&o.stdout).into_owned()
    };
    let help = text(&["run", "--help"]);
    assert!(help.lines().count() < 120, "{} lines", help.lines().count());
    let wide: Vec<&str> = help.lines().filter(|l| l.len() > 80).collect();
    assert!(wide.is_empty(), "lines over 80 columns: {wide:#?}");
    let flags: Vec<serde_json::Value> =
        serde_json::from_str(&text(&["system", "info", "--format", "{{json .Flags}}"])).unwrap();
    let words = ["native", "degraded", "refused"];
    for f in &flags {
        let flag = f["flag"].as_str().unwrap();
        let tiers = f["tiers"].as_object().unwrap();
        assert_eq!(tiers.len(), 8, "{flag}");
        assert!(
            tiers.values().all(|t| words.contains(&t.as_str().unwrap())),
            "{f}"
        );
        assert!(
            help.contains(&format!("\n  {flag}")),
            "{flag}: no line in run --help"
        );
    }
    let rows = table(&dir);
    let (_, run) = rows.iter().find(|(v, _)| v == "run").unwrap();
    for r in run {
        assert!(
            flags.iter().any(|f| f["flag"] == r.as_str()),
            "{r}: no .Flags row"
        );
    }
    let mem = flags.iter().find(|f| f["flag"] == "--podvm-mem").unwrap();
    for (tier, want) in mem["tiers"].as_object().unwrap() {
        let takes = matches!(tier.as_str(), "machine" | "unkernel");
        assert_eq!(want, if takes { "native" } else { "refused" }, "{tier}");
    }
    let machine = text(&["run", "--help", "--podvm-tier=machine"]);
    assert!(machine.contains("\n  --podvm-mem ") && !machine.contains("\n  --init "));
    assert!(text(&["run", "--help", "--long"]).contains("qemu-system-x86_64"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_row_gives_each_of_its_spellings() {
    assert_eq!(spellings("-f, --force"), ["-f", "--force"]);
    assert_eq!(spellings("--tls-verify=B"), ["--tls-verify"]);
    assert_eq!(spellings("--network, --net"), ["--network", "--net"]);
    assert_eq!(spellings("-e, --env K=V"), ["-e", "--env"]);
}

/// TODO/cli.md T-2087 (OR-B40-09, OR-B42-04, COORD-271): an argument that
/// is not UTF-8. One rule for the family, never a panic: a word of the
/// payload (the command, an argument of it, an `-e` value) reaches the
/// payload as its bytes on each rung of this host and the verbs `run`,
/// `run -d`, `exec`, `create` and `start`; a tier that hands the payload
/// on as JSON text refuses it by name; a flag, a value or the image name of
/// podvm is refused with exit 125 and one line that names its position.
/// An argument that is UTF-8 (the empty one too) is not refused for it.
#[test]
fn an_argument_that_is_not_utf8_reaches_the_payload_or_is_refused_by_its_position() {
    // The refusals: the words of each line.
    const TIER: &str = "of the payload is not UTF-8: the";
    const PODVM: &str = "is not UTF-8: podvm takes its flags";
    const VERB: &str = "takes UTF-8 arguments only";
    const HOLDS: &str = "a character that podvm keeps for a byte";
    const PASSES: &str = "-";
    let dir = std::env::temp_dir().join(format!("podvm-t2087-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let i: &[u8] = b"mirror.gcr.io/library/alpine:3.20";
    #[rustfmt::skip]
    let rows: &[(&[&[u8]], &str, &str)] = &[
        // A tier that hands the payload on as JSON text.
        (&[b"run", b"--podvm-tier=machine", i, b"echo", b"\xff\xfe"], TIER, r#"argument 5 ("\xff\xfe") of the payload is not UTF-8: the machine tier"#),
        (&[b"run", b"--podvm-tier=incus", b"-e", b"K=caf\xe9", i, b"true"], TIER, r#"argument 4 ("K=caf\xe9") of the payload is not UTF-8: the incus tier"#),
        (&[b"run", b"--podvm-tier=runsc", i, b"printf", b"caf\xe9"], TIER, "the runsc tier"),
        (&[b"run", b"--podvm-tier=unkernel", b"--env=K=\xff", i, b"true"], TIER, "the unkernel tier"),
        (&[b"exec", b"--podvm-tier=incus", b"ctr", b"sh", b"-c", b"caf\xe9"], TIER, r#"argument 6 ("caf\xe9") of the payload is not UTF-8: the incus tier"#),
        // A flag, its value or the image name: podvm's own.
        (&[b"run", b"--name", b"caf\xe9", i, b"true"], PODVM, r#"argument 3 ("caf\xe9")"#),
        (&[b"run", b"-w", b"/\xff", i, b"true"], PODVM, r#"argument 3 ("/\xff")"#),
        (&[b"run", b"--\xff", i], PODVM, r#"argument 2 ("--\xff")"#),
        (&[b"run", b"caf\xe9:1"], PODVM, r#"argument 2 ("caf\xe9:1")"#),
        (&[b"exec", b"--user", b"\xff", b"ctr", b"true"], PODVM, r#"argument 3 ("\xff")"#),
        (&[b"container", b"run", b"--label", b"a=\xff", i], PODVM, r#"argument 4 ("a=\xff")"#),
        (&[b"--store", b"/tmp/\xff", b"images"], PODVM, r#"argument 2 ("/tmp/\xff")"#),
        // A verb with no payload.
        (&[b"rm", b"caf\xe9"], VERB, r#"argument 2 ("caf\xe9") is not UTF-8: `rm`"#),
        (&[b"\xff"], VERB, r#"argument 1 ("\xff") is not UTF-8: `podvm`"#),
        // A UTF-8 argument with a character of the carried range.
        (&[b"run", i, "\u{10FFE9}".as_bytes()], HOLDS, r#"argument 3 ("\u{10ffe9}") holds U+10FFE9"#),
        // A word of the payload, and UTF-8, and empty: not refused for it
        // (the image is not there).
        (&[b"run", b"--pull=never", b"nosuch.invalid/x:1", b"echo", b"\xff"], PASSES, ""),
        (&[b"create", b"--pull=never", b"-e", b"K=\xff", b"nosuch.invalid/x:1", b"\xe2\x28\xa1"], PASSES, ""),
        (&[b"run", b"--pull=never", b"nosuch.invalid/x:1", b"echo", b""], PASSES, ""),
    ];
    let mut bad: Vec<String> = Vec::new();
    for (args, class, want) in rows {
        let a: Vec<&std::ffi::OsStr> = args
            .iter()
            .map(|b| std::ffi::OsStr::from_bytes(b))
            .collect();
        let o = podvm(&a, &dir);
        let err = String::from_utf8_lossy(&o.stderr).to_string();
        let lines = err
            .lines()
            .filter(|l| l.contains("UTF-8") || l.contains("holds U+"))
            .count();
        let row = format!("{a:?}");
        let ok = if *class == PASSES {
            lines == 0
        } else {
            o.status.code() == Some(125) && lines == 1 && err.contains(want) && err.contains(class)
        };
        if !ok || err.contains("internal error") || err.contains("panicked") {
            bad.push(format!(
                "{row}: exit {:?}, want {class:?} {want:?}: {err}",
                o.status.code()
            ));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    bad.extend(payload_bytes());
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// The rows of [`an_argument_that_is_not_utf8_reaches_the_payload_or_is_refused_by_its_position`]
/// that run a payload: the bytes that `od` of the image prints are the
/// bytes of the argument. Each break is one line.
fn payload_bytes() -> Vec<String> {
    use host_image::text;
    const IMAGE: &str = "localhost/argvbytes:1";
    let Some(tar) = host_image::layout(IMAGE, &["od", "sleep"]) else {
        eprintln!("T-2087: this host has no glibc or dash at the x86_64 paths; skipped");
        return Vec::new();
    };
    let (dir, store) = host_image::store_with("t2087", tar);
    let os = |a: &[&[u8]]| -> Vec<std::ffi::OsString> {
        a.iter()
            .map(|b| std::ffi::OsStr::from_bytes(b).to_os_string())
            .collect()
    };
    // `mode`: the value of PODVM_MODE, or "" for the ladder's choice.
    let run = |mode: &str, a: &[&[u8]]| {
        let mut c = Command::new(env!("CARGO_BIN_EXE_podvm"));
        c.env("PODVM_SPARE_TREE", "0").env("PODVM_STORE", &store);
        if !mode.is_empty() {
            c.env("PODVM_MODE", mode); // the userland rung (TODO/packaging.md T-1003)
        }
        c.args(os(a)).stdin(Stdio::null()).output().unwrap()
    };
    let img = IMAGE.as_bytes();
    let arg: &[u8] = b"printf %s \"$1\" | od -An -tx1";
    let env: &[u8] = b"printf %s \"$K\" | od -An -tx1";
    let name = format!("t2087-{}", std::process::id());
    let n = name.as_bytes();
    let created = format!("{name}-c");
    let c = created.as_bytes();
    // (the step, PODVM_MODE, the arguments, the hex that stdout holds, or
    // "" for a step whose output is not read)
    #[rustfmt::skip]
    let steps: &[(&str, &str, Vec<&[u8]>, &str)] = &[
        ("run, an argument", "", vec![b"run", b"--rm", img, b"sh", b"-c", arg, b"sh", b"a\xffb"], "61 ff 62"),
        ("run, -e", "", vec![b"run", b"--rm", b"-e", b"K=caf\xe9", img, b"sh", b"-c", env], "63 61 66 e9"),
        ("run, --env=", "", vec![b"run", b"--rm", b"--env=K=\xe2\x28\xa1", img, b"sh", b"-c", env], "e2 28 a1"),
        ("run, the rundir rung", "rundir", vec![b"run", b"--rm", img, b"sh", b"-c", arg, b"sh", b"\xff\xfe"], "ff fe"),
        ("run -d", "", vec![b"run", b"-d", b"--name", n, b"-e", b"K=\xff", img, b"sleep", b"60"], ""),
        ("exec, an argument", "", vec![b"exec", n, b"sh", b"-c", arg, b"sh", b"caf\xe9"], "63 61 66 e9"),
        ("exec, -e", "", vec![b"exec", b"-e", b"K=\xfe", n, b"sh", b"-c", env], "fe"),
        ("exec, the record of run -d", "", vec![b"exec", n, b"sh", b"-c", env], "ff"),
        ("create", "", vec![b"create", b"--name", c, img, b"sh", b"-c", arg, b"sh", b"\xc3\x28"], ""),
        ("start", "", vec![b"start", c], ""),
        ("wait", "", vec![b"wait", c], ""),
        ("logs", "", vec![b"logs", c], "c3 28"),
    ];
    let mut bad = Vec::new();
    for (step, mode, args, hex) in steps {
        let o = run(mode, args);
        let (out, err) = (text(&o.stdout), text(&o.stderr));
        // A forced rung that the host denies (the hosted runner as a user
        // gives no chroot(2)) refuses before the payload: that is the
        // host, not the bytes, so the step proves nothing there.
        if !mode.is_empty()
            && o.status.code() == Some(125)
            && err.contains("is denied on this machine")
        {
            eprintln!("T-2087: {step}: the host denies the rung; skipped");
            continue;
        }
        if !o.status.success() || !out.contains(hex) || err.contains("panicked") {
            bad.push(format!(
                "{step}: exit {:?}, want {hex:?} in the output: out {out:?}, err {err:?}",
                o.status.code()
            ));
        }
    }
    for x in [n, c] {
        let _ = run("", &[b"rm", b"-f", x]);
    }
    let _ = std::fs::remove_dir_all(&dir);
    bad
}

/// TODO/cli.md T-2180 (QA-B42-13 of the twelfth outside pass): a name that
/// is no image reference exits as docker's verb does, with one line that
/// names the reference. docker's `run` gives 125 for each failure before
/// its payload starts (`toStatusError`); its `create` and `pull` give 1.
/// Before, `run` gave 1, and `run --pull never` called the name "not in
/// the store". No row reaches a registry: the refusal comes first.
#[test]
fn an_invalid_reference_exits_as_the_verb_of_docker_does() {
    let dir = std::env::temp_dir().join(format!("podvm-qa-b42-13-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    // (the arguments, the exit code, the words of the line)
    #[rustfmt::skip]
    let rows: &[(&[&str], i32, &str)] = &[
        (&["run", "--rm", "Bad:Ref", "true"], 125, "\"Bad\" is not lowercase"),
        (&["run", "--pull=never", "UPPER", "true"], 125, "\"UPPER\" is not lowercase"),
        (&["run", "--pull=always", ":x", "true"], 125, "names no repository"),
        (&["run", "-d", "a@sha256:xyz"], 125, "is not a digest"),
        (&["container", "run", "UPPER"], 125, "\"UPPER\" is not lowercase"),
        (&["create", "Bad:Ref"], 1, "\"Bad\" is not lowercase"),
        (&["pull", "UPPER"], 1, "\"UPPER\" is not lowercase"),
    ];
    let mut bad = Vec::new();
    for (args, code, words) in rows {
        let o = podvm(args, &dir);
        let err = String::from_utf8_lossy(&o.stderr).to_string();
        let lines = err
            .lines()
            .filter(|l| l.contains("invalid reference"))
            .count();
        if o.status.code() != Some(*code) || lines != 1 || !err.contains(words) {
            bad.push(format!(
                "{args:?}: exit {:?}, want {code} and one line with {words:?}: {err}",
                o.status.code()
            ));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
