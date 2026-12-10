//! TODO/cli.md T-2305: the name, the parse and the route of `podvm box`,
//! one table each.

use std::path::Path;

use super::keep::{binds, enter_argv, machine_binds, make_argv};
use super::name::{of_dir, refusal, slug};
use super::record::Spec;
use super::rung::{banner, grade, Route};
use super::verbs_up::first_free;

/// The route of a box with the default trust on `l` (TODO/cli.md T-2307).
fn route(l: &pod_hostprobe::ladder::Ladder) -> Route {
    match super::select::choose(l, super::select::Policy::default()) {
        super::select::Choice::Take { route, .. } => route,
        super::select::Choice::Refuse { .. } => Route::Host,
    }
}
use super::{parse, Args, Parsed};

fn s(v: &[&str]) -> Vec<String> {
    v.iter().map(|x| x.to_string()).collect()
}

#[test]
fn the_name_of_a_box_follows_one_rule() {
    // (the canonical directory, the slug)
    let cases: &[(&str, &str)] = &[
        ("/work/podvm", "podvm"),
        ("/work/My Repo.git", "my-repo-git"),
        ("/work/--a__b--", "a-b"),
        ("/work/a-very-long-name-of-a-repository", "a-very-long-name"),
        ("/work/abcdefghijklmno-x", "abcdefghijklmno"),
        ("/work/\u{dc}n\u{ef}Code", "n-code"),
        ("/work/...", "root"),
        ("/", "root"),
    ];
    for (dir, want) in cases {
        let p = Path::new(dir);
        assert_eq!(slug(p), *want, "{dir}");
        let name = of_dir(p);
        assert!(name.starts_with(&format!("box-{want}-")), "{dir}: {name}");
        let hash = &name[name.len() - 6..];
        assert!(
            hash.bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase()),
            "{name}"
        );
        assert!(podvm_windows::machines::valid_name(&name), "{name}");
        assert!(name.len() <= 4 + super::name::SLUG_MAX + 1 + 6, "{name}");
        assert_eq!(of_dir(p), name, "{dir}: one directory, one name");
    }
    // Two worktrees with the same last part: two names.
    assert_ne!(of_dir(Path::new("/a/podvm")), of_dir(Path::new("/b/podvm")));
    // The SHA-256 of "/work/podvm" starts with these 6 hex digits.
    let hex = {
        use sha2::{Digest, Sha256};
        let d = Sha256::digest(b"/work/podvm");
        format!("{:02x}{:02x}{:02x}", d[0], d[1], d[2])
    };
    assert_eq!(of_dir(Path::new("/work/podvm")), format!("box-podvm-{hex}"));
}

#[test]
fn a_directory_that_a_bind_cannot_carry_is_refused() {
    // (the directory, refused)
    let cases: &[(&str, bool)] = &[
        ("/", true),
        ("/usr", true),
        ("/usr/src/linux", true),
        ("/etc/x", true),
        ("/proc/1", true),
        ("/work/a:b", true),
        ("/usrx/work", false),
        ("/home/u/podvm", false),
        ("/workspace/podvm", false),
        ("/tmp/x", false),
    ];
    for (dir, refused) in cases {
        assert_eq!(refusal(Path::new(dir)).is_some(), *refused, "{dir}");
    }
}

#[test]
fn the_parse_of_box_takes_its_rows_and_refuses_the_rest() {
    let run = |name: Option<&str>, image: Option<&str>, cmd: &[&str]| {
        Ok(Parsed::Run(Args {
            name: name.map(str::to_string),
            image: image.map(str::to_string),
            cmd: s(cmd),
            ..Args::default()
        }))
    };
    let flag = podvm_image::error::EXIT_FLAG_ERROR;
    let cli = podvm_image::error::EXIT_CLI_ERROR;
    // (the arguments, the answer)
    let cases: Vec<(Vec<String>, Result<Parsed, i32>)> = vec![
        (s(&[]), run(None, None, &[])),
        (s(&["--help"]), Ok(Parsed::Help(super::USAGE))),
        (s(&["-h"]), Ok(Parsed::Help(super::USAGE))),
        (
            s(&["--name", "b1", "--help"]),
            Ok(Parsed::Help(super::USAGE)),
        ),
        (s(&["--", "--help"]), run(None, None, &["--help"])),
        (
            s(&["--", "sh", "-c", "exit 7"]),
            run(None, None, &["sh", "-c", "exit 7"]),
        ),
        (
            s(&["--name", "b1", "--", "true"]),
            run(Some("b1"), None, &["true"]),
        ),
        (
            s(&["--name=b1", "--image=img:1"]),
            run(Some("b1"), Some("img:1"), &[]),
        ),
        (
            s(&["--image", "img:1", "--"]),
            run(None, Some("img:1"), &[]),
        ),
        (s(&["--bogus"]), Err(flag)),
        (s(&["--podvm-no-such-flag"]), Err(flag)),
        (s(&["--name"]), Err(flag)),
        (s(&["--name", "bad/name"]), Err(flag)),
        (s(&["--name="]), Err(flag)),
        (s(&["--image="]), Err(flag)),
        // T-2307: the trust and --allow-degraded.
        (
            s(&["--trust", "untrusted", "--allow-degraded", "--", "true"]),
            Ok(Parsed::Run(Args {
                cmd: s(&["true"]),
                trust: Some(super::select::Trust::Untrusted),
                allow_degraded: true,
                ..Args::default()
            })),
        ),
        (
            s(&["--trust=trusted"]),
            Ok(Parsed::Run(Args {
                trust: Some(super::select::Trust::Trusted),
                ..Args::default()
            })),
        ),
        (s(&["--trust", "maybe"]), Err(flag)),
        (s(&["--trust"]), Err(flag)),
        (s(&["--allow-degraded=1"]), Err(flag)),
        // T-2312: the profile.
        (
            s(&["--kernel", "own", "--allow-emulation", "--", "true"]),
            Ok(Parsed::Run(Args {
                cmd: s(&["true"]),
                kernel: Some(super::profile::Kernel::Own),
                allow_emulation: true,
                ..Args::default()
            })),
        ),
        (
            s(&["--kernel=shared"]),
            Ok(Parsed::Run(Args {
                kernel: Some(super::profile::Kernel::Shared),
                ..Args::default()
            })),
        ),
        (s(&["--kernel", "mine"]), Err(flag)),
        (s(&["--kernel"]), Err(flag)),
        (s(&["--allow-emulation=yes"]), Err(flag)),
        // T-2274: the opt-in of `[setup]`.
        (
            s(&["--trust-repo"]),
            Ok(Parsed::Run(Args {
                trust_repo: true,
                ..Args::default()
            })),
        ),
        (s(&["--trust-repo=yes"]), Err(flag)),
        // T-2308: the bundle of the podos set.
        (
            s(&["--bundle", "/b", "--", "true"]),
            Ok(Parsed::Run(Args {
                cmd: s(&["true"]),
                bundle: Some("/b".to_string()),
                ..Args::default()
            })),
        ),
        (s(&["--bundle="]), Err(flag)),
        (s(&["--bundle"]), Err(flag)),
        (s(&["upp"]), Err(cli)),
        (s(&["true"]), Err(cli)),
        (s(&["-"]), Err(cli)),
    ];
    for (args, want) in cases {
        assert_eq!(parse(&args), want, "{args:?}");
    }
}

#[test]
fn the_argv_of_each_step_is_a_verb_of_podvm() {
    let img = Spec::of_image("img:1");
    let made = make_argv("box-p-abc123", "/w/p", &img, Route::Host, &[]);
    assert_eq!(
        made,
        s(&[
            "run",
            "-d",
            "--name",
            "box-p-abc123",
            "-v",
            "/w/p:/w/p",
            "-w",
            "/w/p",
            "img:1",
            "sleep",
            "2147483647"
        ])
    );
    let machine = make_argv("b", "/w/p", &img, Route::Machine, &[]);
    assert!(machine.contains(&"--podvm-tier=machine".to_string()));
    assert_eq!(machine.last().map(String::as_str), Some("2147483647"));
    // T-2274: the spec of a .podvm.toml; each value is one word after its
    // flag, and the image comes after each flag.
    let spec = Spec {
        image: "-x".into(),
        mounts: vec!["/w/sib".into()],
        env: vec![("X".into(), "--privileged".into())],
        memory: Some(1 << 30),
        cpus: Some(1500),
        base: Some("/w".into()),
        config: Some("/w/p/.podvm.toml".into()),
        ..Spec::default()
    };
    let full = make_argv("b", "/w/p", &spec, Route::Host, &[]);
    assert_eq!(
        full,
        s(&[
            "run",
            "-d",
            "--name",
            "b",
            "-v",
            "/w/p:/w/p",
            "-v",
            "/w/sib:/w/sib",
            "-w",
            "/w/p",
            "-e",
            "X=--privileged",
            "--memory",
            "1073741824",
            "--cpus",
            "1.500",
            "--podvm-volume-base=/w",
            "-x",
            "sleep",
            "2147483647"
        ])
    );
    // The machine tier refuses --podvm-volume-base.
    let full_m = make_argv("b", "/w/p", &spec, Route::Machine, &[]);
    assert!(!full_m.iter().any(|a| a.starts_with("--podvm-volume-base")));
    // A guest takes its size as RAM and whole vCPUs (T-2309).
    assert!(full_m.contains(&"--podvm-mem=1073741824".to_string()));
    assert!(full_m.contains(&"--podvm-cpus=2".to_string()));
    assert!(!full_m.iter().any(|a| a == "--memory" || a == "--cpus"));
    // Each flag of a step has its row under the verb of the step.
    for (verb, argv) in [
        ("run", &made),
        ("run", &machine),
        ("run", &full[..17].to_vec()),
    ] {
        for a in argv.iter().filter(|a| a.starts_with('-')) {
            assert!(crate::parity::flag(verb, a).is_some(), "{verb} {a}");
        }
    }
    let shell = enter_argv("b", "/w/p", &[], true);
    assert_eq!(
        shell,
        s(&["exec", "-i", "-t", "-w", "/w/p", "b", "/bin/sh"])
    );
    let cmd = enter_argv("b", "/w/p", &s(&["sh", "-c", "exit 7"]), false);
    assert_eq!(
        cmd,
        s(&["exec", "-i", "-w", "/w/p", "b", "sh", "-c", "exit 7"])
    );
    for a in shell
        .iter()
        .chain(&cmd)
        .filter(|a| a.starts_with('-') && *a != "-c")
    {
        assert!(crate::parity::flag("exec", a).is_some(), "exec {a}");
    }
}

#[test]
fn a_box_is_the_container_that_binds_its_directory() {
    use podvm_supervise::table::{Mount, MountKind};
    let m = |kind, source: &str, destination: &str| Mount {
        kind,
        source: source.into(),
        destination: destination.into(),
        options: String::new(),
        rw: true,
        tier_mode: None,
    };
    // (the mounts, binds /w/p)
    let cases: Vec<(Option<Vec<Mount>>, bool)> = vec![
        (None, false),
        (Some(vec![]), false),
        (Some(vec![m(MountKind::Bind, "/w/p", "/w/p")]), true),
        (Some(vec![m(MountKind::Bind, "/w/p", "/work")]), false),
        (Some(vec![m(MountKind::Bind, "/w/q", "/w/p")]), false),
        (Some(vec![m(MountKind::Tmpfs, "", "/w/p")]), false),
    ];
    for (mounts, want) in cases {
        assert_eq!(binds(mounts.as_deref(), "/w/p"), want, "{mounts:?}");
    }
    assert!(machine_binds("rw\t/w/p\t/w/p\n", "/w/p"));
    assert!(machine_binds("ro\t/x\t/x\nrw\t/w/p\t/w/p", "/w/p"));
    assert!(!machine_binds("rw\t/w/p\t/work", "/w/p"));
    assert!(!machine_binds("", "/w/p"));
}

#[test]
fn the_route_and_the_line_come_from_the_ladder() {
    use pod_hostprobe::ladder::{Assessed, Grade, Ladder, Rung};
    let a = |rung, available, grade, reason: Option<&str>| Assessed {
        rung,
        available,
        isolation_grade: grade,
        reason: reason.map(str::to_string),
        fix: None,
        isolation: None,
    };
    let ladder = |kvm: bool, tcg: bool| Ladder {
        rungs: vec![
            a(
                Rung::MachineKvm,
                kvm,
                Grade::HardwareVm,
                (!kvm).then_some("kvm=ENOENT"),
            ),
            a(Rung::Tcg, tcg, Grade::EmulatedVm, None),
            a(Rung::Namespace, true, Grade::CooperativeOnly, None),
        ],
        minimum: None,
        selected: None,
    };
    // (KVM, TCG, the route)
    for (kvm, tcg, want) in [
        (true, true, Route::Machine),
        (true, false, Route::Machine),
        (false, true, Route::Host),
        (false, false, Route::Host),
    ] {
        assert_eq!(route(&ladder(kvm, tcg)), want, "kvm {kvm} tcg {tcg}");
    }
    let (host, kvm) = (ladder(false, true), ladder(true, true));
    // TODO/cli.md T-2305: the grade of a new box and of a kept one come
    // from one source, the record ([`grade`]): the rung of a container,
    // the grade that the keeper of a guest wrote. (the rung, the grade of
    // the record of the machine, the ladder of a new box, the line)
    let cases: [(&str, Option<&str>, Option<&Ladder>, &str); 8] = [
        (
            "namespace",
            None,
            Some(&host),
            "new box on the rung namespace (grade cooperative_only); machine/kvm: kvm=ENOENT",
        ),
        (
            "machine",
            Some("hardware_vm"),
            Some(&kvm),
            "new box on the rung machine (grade hardware_vm)",
        ),
        // The kept box of experiment 521, clause 3: it said "grade -".
        (
            "machine",
            Some("hardware_vm"),
            None,
            "kept box on the rung machine (grade hardware_vm)",
        ),
        (
            "machine",
            Some("emulated_vm"),
            Some(&kvm),
            "new box on the rung machine (grade emulated_vm)",
        ),
        (
            "machine",
            Some(""),
            None,
            "kept box on the rung machine (grade -)",
        ),
        (
            "machine",
            None,
            None,
            "kept box on the rung machine (grade -)",
        ),
        (
            "chroot",
            Some("hardware_vm"),
            None,
            "kept box on the rung chroot (grade cooperative_only)",
        ),
        (
            "supervise",
            None,
            Some(&host),
            "new box on the rung supervise (grade -); machine/kvm: kvm=ENOENT",
        ),
    ];
    for (rung, machine, new, want) in cases {
        let g = grade(rung, machine);
        assert_eq!(
            banner("b", rung, g.as_deref(), new),
            format!("podvm box: b: {want}"),
            "{rung} {machine:?}"
        );
    }
}

/// TODO/cli.md T-2310: `podvm box new` with no NAME: the first free name
/// of BASE-2 to BASE-99 that is a name of a container.
#[test]
fn a_new_box_takes_the_first_free_name() {
    let long = "b".repeat(62);
    // (the base, the names that are taken, the name)
    let cases: Vec<(&str, Vec<String>, Option<String>)> = vec![
        ("box-p-abc123", vec![], Some("box-p-abc123-2".into())),
        (
            "box-p-abc123",
            vec!["box-p-abc123-2".into(), "box-p-abc123-3".into()],
            Some("box-p-abc123-4".into()),
        ),
        ("b", (2..=99).map(|i| format!("b-{i}")).collect(), None),
        // 62 bytes and `-2` is 64, the longest name; `-10` is 65.
        (&long, vec![], Some(format!("{long}-2"))),
        (
            &long,
            (2..=9).map(|i| format!("{long}-{i}")).collect(),
            None,
        ),
    ];
    for (base, taken, want) in cases {
        assert_eq!(
            first_free(base, |c| taken.iter().any(|t| t == c)),
            want,
            "{base}"
        );
    }
}
