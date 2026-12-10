//! TODO/cli.md T-2292 (PodUtils/podvm#805): the table of the flags of `run`
//! ([`crate::parity::flags`]) against the parity table, the help and the
//! refusal checks of each tier.
//!
//! ⛔ One rule for each cell: `r` is a refusal of the code of that tier,
//! and a cell that is not `r` is no refusal. The test parses an example of
//! each record with the `--podvm-tier` of the column, and runs the checks
//! of `prepare` and of the tier, in their order, on the options. Each check
//! that it runs is the function that a run calls; a check that needs the
//! host (a delegated cgroup2 subtree, a usable /dev/ptmx, Landlock) is not
//! a refusal of the tier.

use super::*;
use crate::parity::flags::{self, Support, TIERS};
use crate::tier::Tier;

/// An example of each record: its flag and value in the table, and the
/// arguments that give it.
#[rustfmt::skip]
const EXAMPLES: &[(&str, &str, &[&str])] = &[
    ("--help", "", &[]),
    ("-d, --detach", "", &["-d"]),
    ("--name", "NAME", &["--name", "t2292"]),
    ("--rm", "", &["--rm"]),
    ("-e, --env", "K=V", &["-e", "A=1"]),
    ("--env-file", "F", &["--env-file", "/dev/null"]),
    ("--env-file0", "F", &["--env-file0", "/dev/null"]),
    ("-w, --workdir", "D", &["-w", "/tmp"]),
    ("--device", "H[:G[:P]]", &["--device", "/dev/null"]),
    ("-v, --volume", "H:G[:ro]", &["-v", "/tmp:/data"]),
    ("-v, --volume", "H:G:overlay", &["-v", "/tmp:/data:overlay"]),
    ("-v, --volume", "H:G:mapped", &["-v", "/tmp:/data:mapped"]),
    ("--unsafe-host-paths", "", &["--unsafe-host-paths"]),
    ("-u, --user", "U:G", &["-u", "1000:1000"]),
    ("--entrypoint", "P", &["--entrypoint", "/bin/sh"]),
    ("--add-host", "N:IP", &["--add-host", "a:1.2.3.4"]),
    ("--no-source-fixup", "", &["--no-source-fixup"]),
    ("--no-host-cas", "", &["--no-host-cas"]),
    ("--no-steps", "", &["--no-steps"]),
    ("--strict", "", &["--strict"]),
    ("-q, --quiet", "", &["-q"]),
    ("--verbose", "", &["--verbose"]),
    ("--platform", "P", &["--platform", "linux/amd64"]),
    ("--pull", "WHEN", &["--pull", "never"]),
    ("--insecure-registry", "HOST", &["--insecure-registry", "r.example"]),
    ("--tls-verify", "=B", &["--tls-verify=true"]),
    ("-i, --interactive", "", &["-i"]),
    ("-t, --tty", "", &["-t"]),
    ("--podvm-tier", "T", &[]),
    ("--ulimit", "N=S[:H]", &["--ulimit", "nofile=512:512"]),
    ("-h, --hostname", "NAME", &["--hostname", "unit1"]),
    ("--profile", "NAME", &[]),
    ("-s, --set", "K=V", &[]),
    ("-m, --memory", "B", &["-m", "64m"]),
    ("--cpus", "N", &["--cpus", "1"]),
    ("--pids-limit", "N", &["--pids-limit", "64"]),
    ("--storage-opt", "size=N", &["--storage-opt", "size=1g"]),
    ("--network, --net", "host", &["--network", "host"]),
    ("--network, --net", "broker", &["--network", "broker"]),
    ("--allow", "HOST", &["--network", "broker", "--allow", "a.example"]),
    ("--ports", "P", &["--network", "broker", "--ports", "443"]),
    ("-p, --publish", "[IP:]H:G", &["-p", "8080:80"]),
    ("-a, --attach", "S", &["-a", "stdout"]),
    ("--expose", "P", &["--expose", "80"]),
    ("--log-driver", "json-file", &["--log-driver", "json-file"]),
    ("--no-healthcheck", "", &["--no-healthcheck"]),
    ("--sig-proxy", "=true", &["--sig-proxy=true"]),
    ("--security-opt", "OPT", &["--security-opt", "no-new-privileges"]),
    ("--tmpfs", "P[:O]", &["--tmpfs", "/mnt/x"]),
    ("--read-only", "", &["--read-only"]),
    ("--cap-add", "CAP", &["--cap-add", "NET_ADMIN"]),
    ("--cap-drop", "CAP", &["--cap-drop", "ALL"]),
    ("--privileged", "", &["--privileged"]),
    ("--timeout", "S", &["--timeout", "5"]),
    ("--podvm-qemu-arg", "A", &["--podvm-qemu-arg", "-nodefaults"]),
    ("--podvm-mem", "S", &["--podvm-mem", "512M"]),
    ("--podvm-cpus", "N", &["--podvm-cpus", "2"]),
    ("--podvm-volume-base", "DIR", &["--podvm-volume-base", "/tmp", "-v", "/tmp:/x"]),
    ("--podvm-net", "none", &["--podvm-net", "none"]),
    ("--podvm-channel", "H:127.0.0.1:P", &["--podvm-channel", "/tmp/s:127.0.0.1:80"]),
    ("--podvm-engine", "", &["--podvm-engine"]),
    ("--podvm-balloon", "on|off", &["--podvm-balloon", "off"]),
    ("--disk", "SRC:GUEST[:ro]", &["--disk", "d1:/data"]),
    ("--podvm-init", "image|podvm", &["--podvm-init", "image"]),
    ("--podvm-vm", "", &["--podvm-vm", "--podvm-init", "image", "-d"]),
    ("--podvm-sealed", "", &["--podvm-sealed"]),
    ("-l, --label", "K[=V]", &["--label", "a=b"]),
    ("--label-file", "F", &["--label-file", "@labels"]),
    ("--report", "PATH", &["--report", "/tmp/t2292-report.json"]),
    ("--podvm-confine", "SPEC", &["--podvm-confine", "read=/tmp"]),
    ("--init", "", &["--init"]),
];

/// The tier of a column, and the flag that selects it.
fn tier_of(col: usize) -> (Tier, Option<&'static str>) {
    match TIERS[col] {
        "syscall" => (Tier::Syscall, Some("--podvm-tier=syscall")),
        "machine" => (Tier::Machine, Some("--podvm-tier=machine")),
        "runsc" => (Tier::Runsc, Some("--podvm-tier=runsc")),
        "incus" => (Tier::Incus, Some("--podvm-tier=incus")),
        "unkernel" => (Tier::Unkernel, Some("--podvm-tier=unkernel")),
        _ => (Tier::Ladder, None),
    }
}

/// True where the checks of `prepare` and of the tier of `col` refuse `o`,
/// in the order of a run. The rung of a ladder column is its name; the
/// syscall tier runs on the native-static rung of the userland rung.
fn refused(col: usize, mut opts: Opts) -> bool {
    let verb = "run";
    let (tier, _) = tier_of(col);
    let o = &opts;
    let rung = if col < 3 { TIERS[col] } else { "userland" };
    let pre = (o.init_image && o.tier.is_none())
        && crate::initns::stays::unserved(
            o.confine.is_some(),
            &o.devices,
            o.hardening.caps_asked(),
        )
        .is_some();
    let limits =
        tier != Tier::Incus && matches!(cgroup::tier_rule(verb, tier, &o.limits), Some(Err(_)));
    let windows = crate::windows::machine::publish_refused(verb, o);
    if pre
        || limits
        || overlay::refuse_tier(verb, tier, o).is_err()
        || machine::host_paths_unserved(verb, tier, o).is_some()
        || windows
    {
        return true;
    }
    match tier {
        Tier::Machine => {
            !machine::unhonoured_flags(o).is_empty() || machine::sealed_unserved(o).is_some()
        }
        Tier::Incus => {
            machine::incus_unserved(o).is_some() || !machine::incus_unhonoured(o).is_empty()
        }
        Tier::Runsc => runsc::unserved(verb, o).is_some(),
        Tier::Unkernel => unkernel::unserved(verb, o).is_some(),
        _ => {
            devices::fold(&mut opts); // as `prepare`: a device is a volume
            let o = &opts;
            let pid = rung == "namespace";
            o.guest_flag_on_a_rung().is_some()
                || (o.broker && tier != Tier::Syscall) // crate::broker::for_run
                || (!o.overlay_volumes.is_empty() && !overlay::RUNGS.contains(&rung))
                || crate::initns::stays::check_rung(verb, o, rung).is_err()
                || crate::initns::stays::check_init(verb, o.init, pid, rung).is_err()
                // The chroot rung: no path table, no user namespace.
                || (rung == "chroot"
                    && crate::lifecycle::volume::refuse_unserved(
                        verb,
                        (&o.volumes, &o.devices),
                        None,
                        None,
                    )
                    .is_err())
        }
    }
}

/// True where a run of `args` on the tier of `col` is refused: by the
/// parser, or by [`refused`]. `detach` adds `-d`. A sealed run takes no
/// command; `@labels` is a file with one label.
fn refused_with(args: &[&str], col: usize, detach: bool, labels: &str) -> bool {
    let mut a: Vec<String> = args
        .iter()
        .map(|s| if *s == "@labels" { labels } else { s })
        .map(String::from)
        .collect();
    if detach && !args.contains(&"-d") {
        a.push("-d".into());
    }
    a.extend(tier_of(col).1.map(String::from));
    a.push("img".into());
    if !args.contains(&"--podvm-sealed") {
        a.push("true".into());
    }
    match parse::parse("run", &a) {
        Ok(o) => refused(col, o),
        Err(c) => c != 0,
    }
}

/// ⛔ The drift test of PodUtils/podvm#805: each cell of each record agrees
/// with the refusal checks of its tier.
#[test]
fn each_tier_cell_agrees_with_the_refusal_checks_of_its_tier() {
    // A directory with a random part, made with create_dir.
    let dir = std::env::temp_dir().join(format!("podvm-t2292-{}", podvm_supervise::new_id()));
    std::fs::create_dir(&dir).unwrap();
    let path = dir.join("labels");
    std::fs::write(&path, "a=b\n").unwrap();
    let labels = path.to_str().unwrap();
    let mut bad = Vec::new();
    for f in flags::flags() {
        let Some((_, _, args)) = EXAMPLES
            .iter()
            .find(|(fl, va, _)| *fl == f.flag && *va == f.value)
        else {
            bad.push(format!("{} {}: no example", f.flag, f.value));
            continue;
        };
        for (col, name) in TIERS.iter().enumerate() {
            let code = [false, true]
                .iter()
                .all(|d| refused_with(args, col, *d, labels));
            let claim = f.tier(col) == Support::Refused;
            if code != claim {
                bad.push(format!(
                    "{} {} on {}: the table says {}, the code {}",
                    f.flag,
                    f.value,
                    name,
                    f.tier(col).word(),
                    if code { "refuses" } else { "takes it" }
                ));
            }
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(bad.is_empty(), "{} cells:\n{}", bad.len(), bad.join("\n"));
}

/// Each record names a row of `run` in the parity table, and each row of
/// `run` that podvm serves has a record; each record has an example.
#[test]
fn each_served_row_of_run_has_a_record_and_each_record_a_row() {
    let records = flags::flags();
    assert_eq!(records.len(), flags::FLAGS.lines().count(), "a bad line");
    let rows: Vec<&str> = (crate::parity::TABLE.iter())
        .filter(|r| r.verb == "run" && r.status != crate::parity::Status::None)
        .filter_map(|r| r.flag)
        .collect();
    for r in &rows {
        assert!(records.iter().any(|f| f.flag == *r), "no record of {r}");
    }
    for f in &records {
        assert!(rows.contains(&f.flag), "{}: no served row of run", f.flag);
    }
    assert_eq!(records.len(), EXAMPLES.len(), "an example with no record");
}

/// Each line of the help, short and long, of both verbs and of each tier,
/// is at most 80 columns, and the short help is under 120 lines.
#[test]
fn each_help_line_fits_in_80_columns() {
    for verb in ["run", "create"] {
        let mut texts = vec![help::short(verb, None), help::long(verb, None)];
        texts.extend((0..TIERS.len()).map(|t| help::short(verb, Some(t))));
        for t in &texts {
            for l in t.lines() {
                assert!(l.len() <= help::WIDTH, "{verb}: {} columns: {l}", l.len());
            }
        }
        assert!(texts[0].lines().count() < 120, "{verb}");
    }
}

/// A tier filter lists exactly the flags that the tier takes.
#[test]
fn the_help_of_a_tier_lists_the_flags_that_it_takes() {
    let m = help::column("machine").unwrap();
    let text = help::short("run", Some(m));
    for f in flags::flags() {
        let line = format!("  {} ", f.head());
        let shown = text.lines().any(|l| format!("{l} ").starts_with(&line));
        assert_eq!(shown, f.tier(m) != Support::Refused, "{}", f.head());
    }
    assert_eq!(help::column("pvm"), Some(m));
    assert_eq!(help::column("ladder"), None);
}
