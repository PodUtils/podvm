use super::*;

/// TODO/machine.md T-2126: one table of the choice. Each row is a host
/// and an image, what the host gives, the emulators that are there and
/// the value of `PODVM_EMULATOR`; then the emulator that podvm takes, or
/// `None` (the steps of qemu-user decide), or the words of the refusal.
/// r64m is the default for an amd64 image on an arm64 host where it is
/// there and a user namespace can register it (experiment 511).
#[test]
fn the_emulator_of_a_foreign_image_follows_the_host_and_the_variable() {
    use Emulator::*;
    let none = Host::default();
    let userns = Host {
        userns: true,
        ..none
    };
    let sud = Host {
        dispatch: true,
        ..none
    };
    let fixed = Host {
        host_fixed: true,
        ..none
    };
    let all = Have {
        qemu: true,
        r64m: true,
        arm64emu: true,
    };
    let no_qemu = Have { qemu: false, ..all };
    let no_r64m = Have { r64m: false, ..all };
    let only_r64m = Have {
        r64m: true,
        ..Have::default()
    };
    let only_qemu = Have {
        qemu: true,
        ..Have::default()
    };
    let x86 = ("x86_64", "arm64");
    let arm = ("aarch64", "amd64");
    type Row<'a> = (
        &'a str,
        (&'a str, &'a str),
        Host,
        Have,
        Option<Emulator>,
        Result<Option<Emulator>, &'a str>,
    );
    let rows: [Row; 27] = [
        ("userns: qemu first", x86, userns, all, None, Ok(None)),
        ("dispatch: qemu first", x86, sud, all, None, Ok(None)),
        ("host F: the host's qemu", x86, fixed, all, None, Ok(None)),
        (
            "nothing: arm64emu-user",
            x86,
            none,
            all,
            None,
            Ok(Some(Arm64emu)),
        ),
        (
            "userns, no qemu: arm64emu-user",
            x86,
            userns,
            no_qemu,
            None,
            Ok(Some(Arm64emu)),
        ),
        (
            "nothing, only qemu: qemu refuses",
            x86,
            none,
            only_qemu,
            None,
            Ok(None),
        ),
        (
            "riscv64: no arm64emu-user",
            ("x86_64", "riscv64"),
            none,
            all,
            None,
            Ok(None),
        ),
        (
            "arm64 host, userns, r64m: r64m by default",
            arm,
            userns,
            all,
            None,
            Ok(Some(R64m)),
        ),
        (
            "arm64 host, userns, only r64m: r64m",
            arm,
            userns,
            only_r64m,
            None,
            Ok(Some(R64m)),
        ),
        (
            "arm64 host, no r64m: qemu",
            arm,
            userns,
            no_r64m,
            None,
            Ok(None),
        ),
        (
            "arm64 host, dispatch only: qemu, not r64m",
            arm,
            sud,
            all,
            None,
            Ok(None),
        ),
        (
            "arm64 host, host F: the host's",
            arm,
            fixed,
            all,
            None,
            Ok(None),
        ),
        (
            "arm64 host, asked qemu: qemu",
            arm,
            userns,
            all,
            Some(Qemu),
            Ok(Some(Qemu)),
        ),
        (
            "arm64 host, riscv64: no r64m",
            ("aarch64", "riscv64"),
            userns,
            all,
            None,
            Ok(None),
        ),
        (
            "arm64 host, asked r64m for riscv64",
            ("aarch64", "riscv64"),
            userns,
            all,
            Some(R64m),
            Err("does not run riscv64 programs"),
        ),
        (
            "asked arm64emu-user",
            x86,
            userns,
            all,
            Some(Arm64emu),
            Ok(Some(Arm64emu)),
        ),
        (
            "asked arm64emu-user, not there",
            x86,
            none,
            only_qemu,
            Some(Arm64emu),
            Err("no static arm64chroot of this host"),
        ),
        (
            "nothing, an arm image: arm64emu-user (its row of binfmt::arch)",
            ("x86_64", "arm"),
            none,
            all,
            None,
            Ok(Some(Arm64emu)),
        ),
        (
            "arm64 host, asked arm64emu-user for arm",
            ("aarch64", "arm"),
            none,
            all,
            Some(Arm64emu),
            Err("does not run arm programs on a aarch64 host"),
        ),
        (
            "asked arm64emu-user for amd64",
            arm,
            none,
            all,
            Some(Arm64emu),
            Err("does not run amd64 programs"),
        ),
        ("asked r64m", arm, userns, all, Some(R64m), Ok(Some(R64m))),
        (
            "asked r64m, no user namespace",
            arm,
            sud,
            all,
            Some(R64m),
            Err("in a user namespace, and"),
        ),
        (
            "asked r64m on x86_64",
            x86,
            userns,
            all,
            Some(R64m),
            Err("does not run arm64 programs"),
        ),
        (
            "asked qemu, dispatch",
            x86,
            sud,
            all,
            Some(Qemu),
            Ok(Some(Qemu)),
        ),
        (
            "asked qemu, nothing",
            x86,
            none,
            all,
            Some(Qemu),
            Err("or syscall user dispatch"),
        ),
        (
            "asked qemu, not there",
            x86,
            userns,
            no_qemu,
            Some(Qemu),
            Err("no static qemu-user of this host"),
        ),
        (
            "asked qemu, no row",
            ("x86_64", "mips64"),
            userns,
            all,
            Some(Qemu),
            Err("does not run mips64"),
        ),
    ];
    for (what, pair, h, have, want, expect) in rows {
        let got = choose(pair, h, have, want);
        match (expect, got) {
            (Ok(e), Ok(g)) => assert_eq!(g, e, "{what}"),
            (Err(words), Err(line)) => {
                assert!(line.contains(words), "{what}: {line}");
                assert!(line.starts_with(VAR), "{what}: {line}");
            }
            (e, g) => panic!("{what}: expected {e:?}, got {g:?}"),
        }
    }
}

/// The words of the variable, and a value that names no emulator.
#[test]
fn the_variable_takes_the_word_of_each_emulator() {
    for e in [Emulator::Qemu, Emulator::R64m, Emulator::Arm64emu] {
        assert_eq!(want(Some(e.word())), Ok(Some(e)));
    }
    assert_eq!(want(None), Ok(None));
    assert_eq!(want(Some("")), Ok(None));
    let line = want(Some("box64")).expect_err("box64");
    assert!(
        line.contains("\"box64\"") && line.contains("arm64emu-user"),
        "{line}"
    );
}

/// `find` takes a static program of this machine only, and names each
/// file that it passed over.
#[test]
fn find_takes_a_static_program_of_this_machine_only() {
    let dir = std::env::temp_dir().join(format!(
        "podvm-t2126-find-{}",
        crate::machine::guest::init::nonce().expect("nonce")
    ));
    std::fs::create_dir(&dir).expect("dir");
    let d = dir.to_str().expect("utf-8");
    let missing = find("arm64chroot", d).expect_err("none");
    assert!(missing.contains("no arm64chroot on PATH"), "{missing}");
    std::fs::write(dir.join("arm64chroot"), b"#!/bin/sh\n").expect("write");
    let script = find("arm64chroot", d).expect_err("a script");
    assert!(script.contains(&format!("{d}/arm64chroot")), "{script}");
    // The test binary is a static program of this machine (the musl target).
    let me = std::fs::read_link("/proc/self/exe").expect("exe");
    let bin = dir.join("bin");
    std::fs::create_dir(&bin).expect("bin");
    std::fs::copy(&me, bin.join("arm64chroot")).expect("copy");
    let path = format!("relative:{d}:{}", bin.display());
    assert_eq!(find("arm64chroot", &path), Ok(bin.join("arm64chroot")));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The link of r64m has the name that r64m reads, and a second call with
/// another target replaces it.
#[test]
fn the_link_of_r64m_has_the_name_that_r64m_reads() {
    let dir = std::env::temp_dir().join(format!(
        "podvm-t2126-link-{}",
        crate::machine::guest::init::nonce().expect("nonce")
    ));
    std::fs::create_dir(&dir).expect("dir");
    let a = std::path::Path::new("/opt/a/r64m");
    let link = r64m_link(&dir, a).expect("link");
    assert_eq!(
        link.file_name().and_then(|n| n.to_str()),
        Some("r64m-binfmt")
    );
    assert_eq!(std::fs::read_link(&link).expect("read"), a);
    let b = std::path::Path::new("/opt/b/r64m");
    assert_eq!(r64m_link(&dir, b).expect("again"), link);
    assert_eq!(std::fs::read_link(&link).expect("read"), b);
    let names = std::fs::read_dir(dir.join("emulators"))
        .expect("list")
        .count();
    assert_eq!(names, 1, "no name of a temporary link stays");
    let _ = std::fs::remove_dir_all(&dir);
}

/// PodUtils/podvm#767 and #768: the program, the kind, the hosts and the
/// pin of each emulator come from podcrates (`binfmt::arch` of `pod-enter`
/// and `podos-emulators` of `pod-services`), one row for each emulator. A
/// pin builds a tool of `pod_release` whose member is the program, from a
/// release of podos.
#[test]
fn each_emulator_takes_its_row_and_its_pin_from_podcrates() {
    use Emulator::*;
    type Row = (
        Emulator,
        Option<&'static str>,
        bool,
        Option<&'static str>,
        [(&'static str, Option<&'static str>); 2],
    );
    let rows: [Row; 3] = [
        (
            Qemu,
            None,
            true,
            None,
            [("x86_64", None), ("aarch64", None)],
        ),
        (
            R64m,
            Some("r64m"),
            true,
            Some("r64m-binfmt"),
            [("x86_64", None), ("aarch64", Some("r64m-arm64"))],
        ),
        (
            Arm64emu,
            Some("arm64chroot"),
            false,
            None,
            [("x86_64", Some("arm64emu-user-amd64")), ("aarch64", None)],
        ),
    ];
    for (e, program, registers, argv0, hosts) in rows {
        assert_eq!(e.program(), program, "{e:?}");
        assert_eq!(e.registers(), registers, "{e:?}");
        assert_eq!(e.argv0_name(), argv0, "{e:?}");
        for (host, ep) in hosts {
            assert_eq!(e.endpoint(host).as_deref(), ep, "{e:?} on {host}");
            let Some(ep) = ep else { continue };
            let (t, p) = crate::assets::static_pkgs::tool(SERVICE, ep, e.word(), host)
                .unwrap_or_else(|why| panic!("{ep}: {why}"));
            assert_eq!(
                Some(p.member.as_str()),
                program.map(|n| format!("bin/{n}")).as_deref()
            );
            assert!(
                p.url.starts_with("https://github.com/PodUtils/podos/"),
                "{p:?}"
            );
            assert!(p.url.contains(&t.version), "{p:?}");
        }
    }
    assert_eq!(R64m.endpoint("riscv64"), None);
}

/// With no program on PATH and no copy in the store, the lookup with no
/// fetch names both places and sends no request.
#[test]
fn an_emulator_with_no_copy_names_path_and_the_store() {
    let dir = std::env::temp_dir().join(format!(
        "podvm-t2297-emu-{}",
        crate::machine::guest::init::nonce().expect("nonce")
    ));
    std::fs::create_dir(&dir).expect("dir");
    let d = dir.to_str().expect("utf-8");
    let host = std::env::consts::ARCH;
    for e in [Emulator::R64m, Emulator::Arm64emu] {
        let name = e.program().expect("a program");
        let why = program_for(e, d, &dir, ("run", false)).expect_err("no copy");
        assert!(why.starts_with(&format!("no {name} on PATH; ")), "{why}");
        if e.endpoint(host).is_some() {
            assert!(
                why.contains(&format!("the pinned {name} of podos")),
                "{why}"
            );
        } else {
            assert!(
                why.contains(&format!("podos publishes no {name} for a {host} host")),
                "{why}"
            );
        }
    }
    assert!(!dir.join("tools").exists(), "no fetch made the store");
    let _ = std::fs::remove_dir_all(&dir);
}
