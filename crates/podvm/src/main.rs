//! TOOL.md section 6.8: the docker and podman argument surface, the parity table, exit codes.
//!
//! Each verb dispatches here; [`TODO/cli.md`](../../../TODO/cli.md) holds
//! their work.
//!
//! ⚠ The full verb and flag parity table is [`TODO/cli.md`](../../../TODO/cli.md)
//! T-0801 and docker's own exit codes are T-0802, both of which land with M3.
//! Until then this file's contract is the one
//! [`TODO/probe.md`](../../../TODO/probe.md) T-0110 settled: invalid input
//! exits 2, and a runtime failure exits 125.
#![forbid(unsafe_op_in_unsafe_fn)]

mod assets;
mod boxes; // TODO/cli.md T-2272, T-2305
mod broker;
mod complete;
mod descriptors; // TODO/enter.md T-2246
mod diagnose;
mod disks; // TODO/machine.md T-2110
mod doctor;
mod environ; // TODO/cli.md T-2001 OP-01
mod exec;
mod format;
#[cfg(test)]
mod hosts_tests; // TODO/deps.md T-1679
mod images;
mod incus;
mod initns; // TODO/enter.md T-2002
mod interpose;
mod lab; // TODO/net.md T-1662
mod ladder;
mod lifecycle;
mod machine;
mod man;
mod names;
mod notebook;
mod number; // TODO/gate.md T-1947
mod parity;
mod profile;
mod qemu_choice; // TODO/machine.md T-2284
mod remote;
mod run;
mod runsc;
mod sandprobe;
mod store_reach; // TODO/cli.md T-2108
mod system;
#[cfg(test)]
mod test_socket; // TODO/gate.md T-2067
mod tier;
mod unkernel; // --podvm-tier=unkernel: unkernel-oci
mod userns; // TODO/probe.md T-1909
mod version;
mod width; // TODO/supervise.md T-1858
mod windows;

use podvm_probe::report;
use podvm_probe::select::{Selection, Strictness};
use std::io::Write;

// ⛔ **THE CODES ARE `podvm_image::error`'S, AND THEY ARE NOT RE-DECLARED
// HERE.** This file carried its own `const EXIT_RUNTIME_ERROR` and its own
// `const EXIT_USAGE`, which is the two-declarations-of-one-value shape
// [`TODO/RULES.md`](../../../TODO/RULES.md) names: on 2026-09-09 T-0802
// corrected the usage code against a measurement of docker and the copy here
// stayed at the old value, so `podvm probe --json --rows` and
// `podvm run --badflag` disagreed about what a flag error is.
use podvm_image::error::{EXIT_CLI_ERROR, EXIT_FLAG_ERROR, EXIT_RUNTIME_ERROR};

mod usage_text; // PodUtils/podvm#520
use usage_text::{PROBE_USAGE, USAGE};

fn main() -> std::process::ExitCode {
    // TODO/machine.md T-1994: the first process of a guest whose root is
    // the disk of its image, with no /proc yet: before each other step.
    if std::env::args_os().nth(1).as_deref() == Some(machine::guest::disk::ROOT_VERB.as_ref()) {
        let args: Vec<String> = std::env::args().skip(2).collect();
        return exit(machine::guest::disk::guest_root_main(&args));
    }
    names::start(); // T-1652 (the native-static rung) and SIGPIPE (T-1769)
                    // TODO/cli.md T-2250 (QA-B43-04): docker's global flags before the verb.
    let argv = match names::global::strip(names::argv()) {
        Ok(a) => a,
        Err(code) => return exit(code),
    };
    let argv: Vec<String> = names::help_verb(names::store::take(argv)); // T-1913, #505, OR-B38-18
    names::store::absolute(); // TODO/cli.md T-2180 (QA-B42-18)
    podvm_image::store::pin_caller_uid(); // T-2260 (QA-B44-01): before the user namespace
    if let Some(code) = names::bytes::gate(&argv) {
        return exit(code); // TODO/cli.md T-2087
    }
    let outer_mnt = podvm_probe::mount_namespace(); // PodUtils/podvm#558: before the entry's own
    userns::enter_if(&argv); // T-1909: before any thread
    if userns::active() || userns::joined() {
        podvm_probe::own_mount_namespace(outer_mnt);
    }
    names::umask::set(&argv); // TODO/cli.md T-2180 (QA-B42-09): 0022 for a payload
    initns::detach::start(&argv); // T-2002: the supervisor of a detached init
                                  // TODO/net.md T-1665: one connection of a guest, relayed to the broker.
    if argv.get(1).map(String::as_str) == Some(broker::RELAY_ARG) {
        return exit(broker::relay(argv.get(2..).unwrap_or_default()));
    }
    // TODO/probe.md T-1666: the probe inside a payload prints its report.
    if argv.get(1).map(String::as_str) == Some(podvm_probe::inside::ARG) {
        print!("{}", podvm_probe::inside::run("podvm"));
        return exit(0);
    }
    // ⛔ First, before the ordinary argument surface. A probe child must never
    // fall through into a verb, and nothing here may print before it does.
    if argv.get(1).map(String::as_str) == Some(podvm_probe::CHILD_FLAG) {
        let code = match argv.get(2) {
            Some(name) => podvm_probe::run_child(name),
            None => {
                eprintln!("podvm: {} needs a probe name", podvm_probe::CHILD_FLAG);
                EXIT_FLAG_ERROR
            }
        };
        return exit(code);
    }
    let argv0 = argv.first().cloned().unwrap_or_else(|| "podvm".into());
    let rest = if argv.len() > 2 { &argv[2..] } else { &[] };
    // TODO/machine.md T-1722: `tier = incus` of the configuration, and the
    // verbs of an incus instance that stays.
    let verb = argv.get(1).map(String::as_str);
    let routed = match incus::config::routed(verb, rest) {
        Ok(r) => r,
        Err(code) => return exit(code),
    };
    let rest: &[String] = &routed;
    if let Some(code) = incus::intercept(verb, rest) {
        return exit(code);
    }
    match argv.get(1).map(String::as_str) {
        Some("run") => exit(run::run(rest)),
        Some("exec") => exit(exec::exec(rest)),
        Some("cp") => exit(lifecycle::cp(rest)),
        Some("rm") => exit(lifecycle::rm(rest)),
        Some("wait") => exit(lifecycle::wait(rest)),
        Some("kill") => exit(lifecycle::kill(rest)),
        Some("stop") => exit(lifecycle::stop(rest)),
        Some("restart") => exit(lifecycle::restart(rest)),
        Some("logs") => exit(lifecycle::logs(rest)),
        Some("ps") => exit(lifecycle::ps(rest)),
        Some("port") => exit(windows::machine::port(rest)), // T-1869
        Some("start") => exit(lifecycle::start(rest)),
        Some("update") => exit(incus::update::dispatch(rest)),
        Some("volume") => exit(incus::volume::group(rest)), // TODO/machine.md T-2103
        Some("create") => exit(lifecycle::create(rest)),
        Some("container") => exit(lifecycle::container_group(rest)), // T-1848
        Some("probe") => exit(probe(rest)),
        // ⭐ `podvm remote ssh`, decided 2026-09-27 (docs/decisions/remote-verb.md).
        // `remote` is a NAMESPACE, not a synonym for `ssh`: `remote fetch`,
        // `remote download` and `remote wget` all reach another machine.
        // `local` is its counterpart; `machine ssh` (a guest podvm runs) is
        // a DIFFERENT axis and stays separate.
        Some("remote") => exit(remote::remote(rest)),
        Some("ssh") => ssh_refusal(),
        Some("doctor") => exit(doctor::doctor("doctor", rest)),
        Some("machine") => exit(machine::machine(rest)),
        Some("guest-net") => exit(machine::guest::net::main(rest)), // in a guest, T-1656
        Some("guest-pvm") => exit(machine::guest::pvm_host::guest_main(rest)), // T-2112
        Some("guest-channel") => exit(machine::guest::channel::guest_main(rest)), // T-1751
        Some("guest-hold") => exit(incus::hold(rest)),              // an incus init, T-1718
        Some(incus::guest_exec::VERB) => exit(incus::guest_exec::main(rest)), // T-2080
        Some(incus::waitkill::GUEST_KILL) => exit(incus::waitkill::guest_kill(rest)), // T-2087
        Some(incus::volume::GUEST_VERB) => exit(incus::volume::guest_main(rest)), // T-2103
        Some(initns::VERB) => exit(initns::main(rest)),             // an init of the image, T-2002
        Some("guest-9p") => exit(machine::guest::vol::main(rest)),  // in a guest, T-1723
        Some("guest-disk") => exit(machine::guest::disk::guest_main(rest)), // in a guest, T-1968
        Some(machine::guest::pid1::READY_VERB) => exit(machine::guest::pid1::ready_main(rest)), // T-1994
        Some("guest-job") => exit(machine::guest::job::guest_main(rest)), // in a guest, T-2008
        Some("guest-tty") => exit(machine::guest::tty::guest_main(rest)), // in a guest, T-1723
        Some("guest-signals") => exit(machine::guest::signals::guest_main(rest)), // T-2041
        Some(run::spare::VERB) => exit(run::spare::main(rest)),           // TODO/image.md T-1781
        Some("windows") => exit(windows::windows(rest)),
        Some("man") => exit(man::man(rest)),
        Some("profile") => exit(profile::main(rest)), // TODO/cli.md T-1654
        Some("notebook") => exit(notebook::main(rest)), // TODO/cli.md T-1660
        Some("box") => exit(boxes::main(rest)),       // TODO/cli.md T-2305
        Some("disk") => exit(disks::main(rest)),      // TODO/machine.md T-2110
        Some("lab") => exit(lab::main(rest)),         // TODO/net.md T-1662
        Some("probe-inside") => exit(sandprobe::probe_inside(rest)), // T-1666
        Some("compare") => exit(sandprobe::compare(rest)), // T-1666
        Some("pull") => exit(images::pull("pull", rest)),
        Some("save") => exit(images::save("save", rest)),
        Some("load") => exit(images::load("load", rest)),
        Some("import") => exit(images::import("import", rest)),
        Some("login") => exit(images::login("login", rest)),
        Some("logout") => exit(images::logout("logout", rest)),
        Some("extract") => exit(images::extract("extract", rest)),
        Some("images") => exit(images::images("images", rest)),
        Some("rmi") => exit(images::rmi("rmi", rest)),
        Some("tag") => exit(images::tag("tag", rest)),
        Some("inspect") => exit(images::inspect("inspect", rest)),
        Some("verify") => exit(images::verify("verify", rest)),
        Some("image") => exit(images::group(rest)),
        Some("system") => exit(system::system(rest)),
        Some("info") => exit(system::info("info", rest)),
        Some("version") | Some("--version") | Some("-v") => {
            // ⭐ TODO/cli.md T-1330: bundled shorts expand before admission.
            let rest: &[String] = &match crate::parity::expand("version", rest) {
                Ok(a) => a,
                Err(member) => {
                    return exit(crate::parity::refuse_member(
                        "version",
                        &member,
                        "usage: podvm version [--verbose]",
                    ))
                }
            };
            let mut verbose = false;
            for a in rest {
                if a == "-h" || a == "--help" {
                    println!("usage: podvm version [--verbose]");
                    return std::process::ExitCode::SUCCESS;
                }
                if a == "--verbose" {
                    verbose = true;
                    continue;
                }
                if a.starts_with('-') {
                    // ⛔ TODO/cli.md T-0801. The table decides: a flag with no
                    // row is refused, not taken with the version number.
                    if let Err(c) =
                        crate::parity::admit("version", a, "usage: podvm version [--verbose]")
                    {
                        return exit(c);
                    }
                    return exit(crate::parity::no_arm("version", a));
                }
                return exit(crate::version::operand(a)); // #486
            }
            if verbose {
                print!("{}", crate::version::info().render_verbose());
            } else {
                println!("podvm {}", env!("CARGO_PKG_VERSION"));
            }
            std::process::ExitCode::SUCCESS
        }
        // ⭐ T-0802, measured: `docker` with no arguments prints its help and
        // exits **0**. podvm does the same, because a script that runs the
        // bare name to see whether the tool is there reads that status.
        None | Some("-h") | Some("--help") | Some("help") => {
            print!("{USAGE}");
            std::process::ExitCode::SUCCESS
        }
        other => {
            let name = other.unwrap_or("");
            if let Some(code) = man::alias_help(name, argv.get(2..).unwrap_or(&[])) {
                return code; // TODO/cli.md T-1833
            }
            let mut err = std::io::stderr().lock();
            // ⛔ TODO/cli.md T-0801. The parity table answers, so a docker verb
            // podvm does not have gets the REASON it does not, from the one
            // place that records it, rather than a milestone number that ages.
            match parity::verb(name) {
                Some(row) => {
                    let _ = writeln!(err, "podvm: {name}: {}", row.note);
                    let _ = writeln!(
                        err,
                        "podvm: `podvm system info --format '{{{{json .Parity}}}}'` is \
                         every verb and flag podvm has and every one it does not"
                    );
                }
                None => {
                    let _ = writeln!(
                        err,
                        "podvm: {name}: podvm has no such command, and neither does \
                         the parity table (TOOL.md section 6.8); `podvm --help` lists the commands"
                    );
                }
            }
            // T-1769: the name matters where podvm runs under another one.
            if !argv0.ends_with("podvm") {
                let _ = writeln!(err, "podvm: invoked as {argv0}");
            }
            // ⭐ T-0802, and the two halves are different codes because
            // docker's are. A verb DOCKER HAS and podvm refuses is podvm
            // failing to run the caller's command: 125. A verb neither has is
            // a name docker itself answers with 1.
            exit(match parity::verb(name) {
                Some(_) => EXIT_RUNTIME_ERROR,
                None => EXIT_CLI_ERROR,
            })
        }
    }
}
/// ⛔ THE OLD SPELLING IS A USEFUL ANSWER, NOT "UNKNOWN COMMAND". An
/// agent that typed `podvm ssh` is asking a real question, and the
/// house rule is that a tool must not need its user to learn its
/// differences by guessing. So the message names the group and lists
/// what is in it, and the exit is 125: a verb podvm has and refuses
/// is podvm failing to run the caller's command.
///
/// `local` is the decided counterpart, not a command yet: the line says
/// so, pointing at the decision rather than at an arm that does not
/// exist.
fn ssh_refusal() -> std::process::ExitCode {
    eprintln!(
        "podvm: ssh: the verb is `podvm remote ssh`. The remote group has:\n  \
         podvm remote ssh        reach another machine over a relay\n  \
         podvm machine ssh       a shell in a guest podvm itself runs\n  \
         podvm local <verb>      act on THIS machine: planned, not a command yet \
         (see docs/decisions/remote-verb.md)"
    );
    exit(EXIT_RUNTIME_ERROR)
}

fn probe(args: &[String]) -> i32 {
    // ⭐ TODO/cli.md T-1330: bundled shorts expand before admission.
    let expanded: Vec<String> = match crate::parity::expand("probe", args) {
        Ok(a) => a,
        Err(member) => return crate::parity::refuse_member("probe", &member, PROBE_USAGE),
    };
    let args: &[String] = &expanded;
    let mut json = false;
    let mut rows = false;
    let mut cached = false;
    let mut strictness = Strictness::Warn;
    for a in args {
        // ⛔ TODO/cli.md T-0801. The table decides, as in every other parser:
        // an unlisted flag never reaches an arm.
        if a.starts_with('-')
            && let Err(c) = crate::parity::admit("probe", a, PROBE_USAGE)
        {
            return c;
        }
        match a.as_str() {
            "--json" => json = true,
            "--rows" => rows = true,
            "--strict" => strictness = Strictness::Refuse,
            "--cached" => cached = true,
            "-h" | "--help" => {
                print!("{PROBE_USAGE}");
                return 0;
            }
            other if other.starts_with('-') => {
                return crate::parity::no_arm("probe", other);
            }
            other => {
                eprintln!("podvm probe: unknown option {other:?}");
                eprint!("{PROBE_USAGE}");
                return EXIT_FLAG_ERROR;
            }
        }
    }
    if json && rows {
        eprintln!("podvm probe: --json and --rows both write stdout; pick one");
        return EXIT_FLAG_ERROR;
    }

    // ⭐ TODO/probe.md T-0111. `--cached` is the hot path `run` and `exec` take
    // at M3; `--rows` is a per-probe rendering the cached document does not
    // carry, so the two are refused together rather than one silently winning.
    if cached && rows {
        eprintln!(
            "podvm probe: --cached serves the stored --json document, which \
             carries no per-probe rows; pick one"
        );
        return EXIT_FLAG_ERROR;
    }
    if cached {
        return cached_probe(json, strictness);
    }

    let findings = podvm_probe::run();
    podvm_image::probe_cache::fresh::refresh("probe", &findings); // T-2319: the cache of `box`
    let mut selection = Selection::choose(&findings);
    crate::system::to_entered(&findings, &mut selection);
    // ⛔ The rung goes to stdout, the evidence to stderr. A payload's stdout is
    // data to whatever consumes it.
    let mut err = std::io::stderr().lock();
    if json {
        print!("{}", report::document(&findings, &selection));
    } else if rows {
        print!("{}", report::rows(&findings));
    } else {
        println!("{}", selection.rung.word());
        // TODO/cli.md T-2070 (OR-B38-10): the parts of a foreground run of
        // this caller, which took the entry of `run` (T-1713).
        // TODO/probe.md T-2286: the range that a run of host root takes.
        let ns = selection.rung == podvm_probe::select::Rung::Namespace;
        let other = (!ns).then_some("this host selects another rung");
        let _ = userns::range::take_root_range("probe", other, None);
        let facts = podvm_probe::isolation::Facts {
            userns_active: userns::active(),
            host_root: userns::host_root() && userns::range::root_mapped().is_none(),
            pid_init: true,
            hostname: false,
            proc: podvm_probe::isolation::Proc::Unchecked,
        };
        let opened = podvm_probe::isolation::of_entry(selection.rung, facts)
            .with_ownership(userns::range::ownership()); // TODO/probe.md T-2286, T-2220
        let _ = write!(
            err,
            "{}",
            report::evidence_of(&findings, &selection, opened)
        );
        let pvm = podvm_probe::pvm_host::line(&podvm_probe::pvm_host::route()); // T-2112
        let _ = writeln!(err, "{pvm}");
    }

    let code = selection.exit_code(strictness);
    if code != 0 {
        let _ = writeln!(
            err,
            "podvm probe: --strict, and this machine is {} rather than {}{}",
            selection.rung.word(),
            Selection::STRICT_FLOOR.word(),
            if selection.controls_answered {
                ""
            } else {
                ", and a control of the bogus-argument discriminator could not answer"
            }
        );
    }
    code
}

/// `podvm probe --cached`.
///
/// ⛔ Where the cache is served, the evidence says so on stderr. A rung read
/// from a file and a rung measured now are different sentences, and printing
/// the first as though it were the second is the failure T-0111 exists to stop.
fn cached_probe(json: bool, strictness: Strictness) -> i32 {
    let store = match podvm_image::open_store() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("podvm probe: {e}");
            return e.exit_code();
        }
    };
    let probe = podvm_image::probe_cache::resolve(&store);
    let mut err = std::io::stderr().lock();
    match &probe.source {
        podvm_image::probe_cache::Source::Cache => {
            let _ = writeln!(
                err,
                "podvm probe: served from {}, whose key still matches this \
                 machine's confinement",
                probe.path.display()
            );
        }
        podvm_image::probe_cache::Source::Measured(why) => {
            let _ = writeln!(err, "podvm probe: measured now, because {why}");
        }
    }
    if let Some(why) = &probe.not_written {
        let _ = writeln!(err, "podvm probe: note: the answer was not cached: {why}");
    }

    // TODO/probe.md T-1812: the answer of the live `probe`, from the
    // findings of the cache: the same selection, the same entered rung (a
    // cache of the selection alone read `supervise` where `probe` read
    // `userland`), and the same document.
    let Some((findings, _)) = probe.findings() else {
        let _ = writeln!(
            err,
            "podvm probe: {} carries no findings",
            probe.path.display()
        );
        return EXIT_RUNTIME_ERROR;
    };
    let mut selection = Selection::choose(&findings);
    crate::system::to_entered(&findings, &mut selection);
    if json {
        print!("{}", report::document(&findings, &selection));
    } else {
        println!("{}", selection.rung.word());
    }
    let code = selection.exit_code(strictness);
    if code != 0 {
        let _ = writeln!(
            err,
            "podvm probe: --strict, and this machine is {} rather than {}",
            selection.rung.word(),
            Selection::STRICT_FLOOR.word()
        );
        return code;
    }
    0
}

fn exit(code: i32) -> std::process::ExitCode {
    run::spare::spawn_pending(); // TODO/image.md T-1781
    let code = names::stdout::flushed(code); // TODO/cli.md T-1816: a lost answer is 125
                                             // ⚠ Eight bits: a wider code is clamped to one that is no verdict.
    std::process::ExitCode::from(u8::try_from(code).unwrap_or(EXIT_RUNTIME_ERROR as u8))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_old_ssh_spelling_is_a_runtime_refusal() {
        assert_eq!(ssh_refusal(), exit(EXIT_RUNTIME_ERROR));
    }
}
