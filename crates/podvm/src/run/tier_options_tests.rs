//! TODO/gate.md T-1854: each option of `run` is honoured or refused by name
//! on each tier of a guest. An option that the parser takes and a tier
//! drops is the defect of T-1808 (the machine tier ran its payload as root
//! with each capability where `--user` and `--cap-drop ALL` asked otherwise).

use super::*;

fn v(xs: &[&str]) -> Vec<String> {
    xs.iter().map(|s| s.to_string()).collect()
}

/// Each option of a guest tier: its arguments, and whether the machine and
/// the incus tier refuse it by name (true) or honour it (false).
const TABLE: &[(&[&str], bool, bool)] = &[
    (&["--podvm-confine", "read=/tmp"], true, true),
    (&["--user", "1000"], true, true),
    (&["--hostname", "unit1"], true, true),
    (&["--add-host", "a:1.2.3.4"], true, true),
    (&["--read-only"], true, true),
    (&["--tmpfs", "/mnt/x"], true, true),
    (&["--ulimit", "nofile=512:512"], true, true),
    (&["--security-opt", "no-new-privileges"], true, true),
    (&["--cap-drop", "ALL"], true, true),
    (&["--cap-add", "NET_ADMIN"], true, true),
    (&["--privileged"], true, true),
    (&["--label", "a=b"], true, true),
    (&["--timeout", "5"], false, true),
    (&["-t"], false, true),
    (&["-e", "A=1"], false, false),
    (&["-w", "/tmp"], false, false),
    (&["-v", "/tmp:/data"], false, false),
    (&["--podvm-net", "none"], false, false),
    (&["--podvm-volume-base", "/tmp"], true, true),
];

#[test]
fn tier_option_table_holds_for_the_machine_and_incus_tiers() {
    for (flags, machine_refuses, incus_refused) in TABLE {
        let mut a = flags.to_vec();
        a.extend_from_slice(&["img", "true"]);
        let o = parse::parse("run", &v(&a)).unwrap_or_else(|c| panic!("{flags:?} parse: {c}"));
        let name = flags[0];
        let m = machine::unhonoured_flags(&o);
        assert_eq!(
            m.iter().any(|f| f.contains(name)),
            *machine_refuses,
            "machine tier, {flags:?}: {m:?}"
        );
        let i = machine::incus_unhonoured(&o);
        assert_eq!(
            i.iter().any(|f| f.contains(name)),
            *incus_refused,
            "incus tier, {flags:?}: {i:?}"
        );
    }
}

/// ⛔ Each field of `Opts`, named here with no `..`: a field added to `Opts`
/// fails the build of this test until its row in [`TABLE`] (or the note
/// beside it) says what a guest tier does with it.
#[allow(dead_code)]
fn every_field_of_opts_is_classified(o: Opts) {
    let Opts {
        rm: _,                // a guest is disposable on each tier
        detach: _,            // incus keeps the instance; machine refuses -d
        name: _,              // incus names the instance
        env: _,               // TABLE: -e
        workdir: _,           // TABLE: -w
        entrypoint: _,        // the argv of each tier
        platform: _,          // the image of each tier
        pull: _,              // the image of each tier
        insecure: _,          // the pull
        tls_verify: _,        // the pull
        tty: _,               // TABLE: -t
        image: _,             // each tier
        command: _,           // each tier
        user: _,              // TABLE: --user
        hostname: _,          // TABLE: --hostname
        tier: _,              // the dispatch
        limits: _,            // incus keys; each other tier refuses (T-1897)
        qemu_args: _,         // machine only; incus refuses (incus_tier)
        mem: _,               // machine only; incus refuses
        cpus: _,              // machine only; incus refuses
        net_none: _,          // TABLE: --podvm-net
        interactive: _,       // the stdin of each tier
        channel: _,           // machine and incus
        sealed: _,            // machine only; incus refuses
        engine: _,            // machine only; incus refuses
        balloon: _,           // machine only; each other tier refuses (T-2123)
        disks: _,             // machine only; each other tier refuses (T-2110)
        init_image: _,        // TABLE below: where_the_init_of_the_image_holds
        vm: _,                // incus only: crate::incus::vm::refusal, its table (T-1998)
        init: _,              // the namespace rung; each guest tier refuses (OR-B40-06)
        volume_base: _,       // a bind of the namespace rung; each guest tier refuses
        volume_given: _,      // the check of --podvm-volume-base at the parse
        volume_base_given: _, // the check of --podvm-volume-base at the parse
        profile: _,           // the parse
        sets: _,              // the parse
        wrap: _,              // the argv of each tier
        drops: _,             // the profile
        needs: _,             // the profile
        broker: _,            // machine; incus refuses
        net_host: _,          // the rootfs rungs and runsc; machine and incus refuse
        confine: _,           // TABLE: --podvm-confine
        ports: _,             // incus refuses (incus_refuses)
        allow: _,             // the broker
        publish: _,           // a detached Windows guest only (T-1869)
        devices: _,           // incus refuses
        device_guests: _,     // after the dispatch of the tiers (T-1939)
        unsafe_host_paths: _, // the rootfs rungs
        volumes: _,           // TABLE: -v
        timeout: _,           // TABLE: --timeout
        read_only: _,         // TABLE: --read-only
        ro_volumes: _,        // -v ...:ro on each tier
        overlay_volumes: _,   // T-2101: each guest tier refuses it first (run/overlay.rs)
        mapped_volumes: _,    // T-2103: machine only; refused first (run/overlay.rs)
        tmpfs: _,             // TABLE: --tmpfs
        tmp_size: _,          // with --tmpfs
        tmpfs_sizes: _,       // with --tmpfs; the rung (run::tmpfs, T-1968)
        tmpfs_modes: _,       // with --tmpfs: the mode of the directory (T-2070)
        hardening: _,         // TABLE: --ulimit, --security-opt, --cap-drop, --label
        ask: _,               // TABLE: --add-host
    } = o;
}

/// TODO/machine.md T-1889, T-1890: an image of an architecture with no
/// guest refuses by name on the machine tier; linux/amd64 and linux/arm64
/// boot.
#[test]
fn machine_foreign_guest_refuses_another_architecture() {
    let p = |a: &str| Platform {
        os: "linux".into(),
        arch: a.into(),
        variant: None,
    };
    assert!(super::machine::foreign_guest(&p("amd64")).is_none());
    for a in ["arm64", "riscv64", "loong64", "ppc64le", "s390x"] {
        assert!(super::machine::foreign_guest(&p(a)).is_none(), "{a}");
    }
    let e = super::machine::foreign_guest(&p("mips64le")).unwrap();
    assert!(
        e.contains("linux/mips64le") && e.contains("linux/s390x"),
        "{e}"
    );
}

/// TODO/enter.md T-1908: `--hostname` takes a host name, in both spellings.
#[test]
fn hostname_flag_takes_a_host_name() {
    for a in [&["--hostname", "unit1"][..], &["--hostname=unit1"][..]] {
        let mut a = a.to_vec();
        a.extend_from_slice(&["img", "true"]);
        let o = parse::parse("run", &v(&a)).unwrap_or_else(|c| panic!("{a:?}: {c}"));
        assert_eq!(o.hostname.as_deref(), Some("unit1"));
    }
    for bad in ["-x", "a b", "a_b", "", &"a".repeat(64)] {
        let r = parse::parse("run", &v(&["--hostname", bad, "img", "true"]));
        assert_eq!(r.err(), Some(EXIT_FLAG_ERROR), "{bad:?}");
    }
}

/// OR-B40-24 (TODO/cli.md T-2087): `-w` takes an absolute path in each
/// spelling, an empty value is no `-w`, and a relative path is refused.
#[test]
fn workdir_takes_an_absolute_path() {
    for (spelling, value, want) in [
        (&["-w", "/srv"][..], "/srv", Ok(Some("/srv"))),
        (&["--workdir", "/srv"][..], "/srv", Ok(Some("/srv"))),
        (&["--workdir=/srv"][..], "/srv", Ok(Some("/srv"))),
        (&["-w/srv"][..], "/srv", Ok(Some("/srv"))),
        (&["-w", ""][..], "", Ok(None)),
        (&["-w", "tmp"][..], "tmp", Err(EXIT_FLAG_ERROR)),
        (&["--workdir=tmp"][..], "tmp", Err(EXIT_FLAG_ERROR)),
        (&["-w", "./x"][..], "./x", Err(EXIT_FLAG_ERROR)),
        (&["-w=tmp"][..], "tmp", Err(EXIT_FLAG_ERROR)),
    ] {
        for verb in ["run", "create"] {
            let mut a = spelling.to_vec();
            a.extend_from_slice(&["img", "true"]);
            let got = parse::parse(verb, &v(&a)).map(|o| o.workdir);
            assert_eq!(
                got,
                want.map(|w| w.map(str::to_string)),
                "{verb} {spelling:?} {value:?}"
            );
        }
    }
}

/// TODO/machine.md T-1993, TODO/enter.md T-2002: `--podvm-init=image`
/// holds on a foreground `run` (the namespace rung, else the machine
/// tier), on `run -d` of the machine tier (systemd as PID 1 of a guest
/// that stays, T-1994) and on the incus tier with `run -d` or `create`;
/// each other place refuses by name at the parse, and `podvm` holds
/// everywhere.
#[test]
fn where_the_init_of_the_image_holds() {
    for (verb, flags, holds) in [
        ("run", &[][..], true),
        ("run", &["--podvm-tier=machine"][..], true),
        ("run", &["--podvm-tier=pvm"][..], true), // T-2112
        // T-2002: a container that stays takes the namespace rung.
        ("run", &["-d"][..], true),
        ("run", &["-d", "--podvm-tier=machine"][..], true),
        ("run", &["-d", "--podvm-tier=incus"][..], true),
        ("run", &["--podvm-tier=incus"][..], false),
        ("run", &["--podvm-tier=syscall"][..], false),
        ("run", &["--podvm-tier=emulate"][..], false),
        ("run", &["--podvm-tier=runsc"][..], true),
        ("run", &["-d", "--podvm-tier=runsc"][..], false),
        ("create", &[][..], true),
        ("create", &["--podvm-tier=machine"][..], false),
        ("create", &["--podvm-tier=pvm"][..], false),
        ("create", &["--podvm-tier=runsc"][..], false),
        ("create", &["--podvm-tier=incus"][..], true),
    ] {
        for init in [&["--podvm-init=image"][..], &["--podvm-init", "image"][..]] {
            let mut a = flags.to_vec();
            a.extend_from_slice(init);
            a.extend_from_slice(&["img", "true"]);
            let r = parse::parse(verb, &v(&a));
            match (holds, r) {
                (true, Ok(o)) => assert!(o.init_image, "{verb} {a:?}"),
                (false, Err(c)) => assert_eq!(c, EXIT_FLAG_ERROR, "{verb} {a:?}"),
                (h, r) => panic!("{verb} {a:?}: holds={h}, parse ok={}", r.is_ok()),
            }
        }
        let mut a = flags.to_vec();
        a.extend_from_slice(&["--podvm-init=podvm", "img", "true"]);
        let o = parse::parse(verb, &v(&a)).unwrap_or_else(|c| panic!("{verb} {a:?}: {c}"));
        assert!(!o.init_image);
    }
    assert_eq!(
        parse::parse("run", &v(&["--podvm-init=runit", "img"])).err(),
        Some(EXIT_FLAG_ERROR)
    );
}

/// TODO/machine.md T-2112: the refusals of the pvm tier before the pull,
/// one table: a host KVM, another architecture, and each flag or variable
/// that needs the pinned kernel.
#[test]
fn the_pvm_tier_refuses_what_its_guest_cannot_hold() {
    use super::machine::checks::pvm_of;
    // (engine, arch, size, accel, root, a word of the refusal)
    type Case = (
        bool,
        &'static str,
        bool,
        Option<&'static str>,
        Option<&'static str>,
    );
    let cases: [(Case, Option<&str>); 8] = [
        ((false, "amd64", false, None, None), None),
        (
            (false, "amd64", false, Some("tcg"), Some("initramfs")),
            None,
        ),
        ((false, "amd64", false, Some("kvm"), None), Some("TCG only")),
        (
            (false, "amd64", false, Some("hvf"), None),
            Some("kvm and tcg"),
        ),
        ((false, "arm64", false, None, None), Some("linux/arm64")),
        ((true, "amd64", false, None, None), Some("--podvm-engine")),
        (
            (false, "amd64", true, None, None),
            Some("--storage-opt size="),
        ),
        (
            (false, "amd64", false, None, Some("disk")),
            Some("PODVM_MACHINE_ROOT=disk"),
        ),
    ];
    for (i, ((engine, arch, size, accel, root), want)) in cases.into_iter().enumerate() {
        let got = pvm_of(engine, arch, size, accel, root);
        match (want, &got) {
            (None, None) => {}
            (Some(w), Some(g)) => assert!(g.contains(w), "case {i}: {g}"),
            _ => panic!("case {i}: want {want:?}, got {got:?}"),
        }
    }
}
