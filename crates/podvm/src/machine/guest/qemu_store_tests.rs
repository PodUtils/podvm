use super::*;
use crate::machine::guest::arch::TABLE;

/// One rule for each foreign row on an x86_64 host: `pod-services` pins
/// the archive of its emulator (with the member, its SHA-256 and length)
/// and, where the row needs firmware, the archive `data`; the copy of each
/// pin has a root of its own. arm64 on an arm64 host has no copy.
#[test]
fn machine_arch_each_foreign_row_has_a_pinned_store_copy() {
    let mut roots = std::collections::BTreeSet::new();
    for s in TABLE.iter().filter(|s| s.arch != Arch::Amd64) {
        let (service, endpoint) =
            source(s.arch, Arch::Amd64).unwrap_or_else(|| panic!("{}: no source", s.oci));
        let v = plan(s, service, &endpoint).unwrap_or_else(|e| panic!("{}: {e}", s.oci));
        assert_eq!(
            v.len(),
            if s.firmware.is_empty() { 1 } else { 2 },
            "{}",
            s.oci
        );
        let bin = &v[0];
        assert!(
            bin.url
                .contains("/PodUtils/podos/releases/download/podos-20261209-fdc1262/"),
            "{}",
            bin.url
        );
        assert_eq!(bin.sha256.len(), 64);
        let (member, at, pin) = &bin.members[0];
        assert!(member.ends_with(s.emulator), "{member}");
        assert_eq!(at, &format!("bin/{}", s.emulator));
        assert!(pin
            .as_ref()
            .is_some_and(|(sha, n)| sha.len() == 64 && *n > 1 << 20));
        if let Some(data) = v.get(1) {
            assert_eq!(data.members.len(), s.firmware.len());
            assert!(data
                .members
                .iter()
                .all(|(m, at, pin)| m.starts_with("./share/qemu/")
                    && at.starts_with("share/qemu/")
                    && pin.is_none()));
        }
        assert!(roots.insert(root(Path::new("/s"), &endpoint, &bin.sha256)));
    }
    assert_eq!(source(Arch::Arm64, Arch::Arm64), None);
    assert_eq!(source(Arch::Amd64, Arch::Amd64), None);
    assert!(source(Arch::S390x, Arch::Arm64).is_some_and(|(_, e)| e == "qemu-system-s390x-arm64"));
}

fn tgz(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut b = tar::Builder::new(flate2::write::GzEncoder::new(
        Vec::new(),
        flate2::Compression::fast(),
    ));
    for (path, data) in entries {
        let mut h = tar::Header::new_gnu();
        h.set_size(data.len() as u64);
        h.set_mode(0o644);
        h.set_cksum();
        b.append_data(&mut h, path, *data).unwrap();
    }
    b.into_inner().unwrap().finish().unwrap()
}

/// One table for the members of an archive: the pinned emulator and a
/// firmware file land; a member that is absent, twice, of another SHA-256
/// or past its bound is a refusal that names it and leaves no file.
#[test]
fn a_member_lands_only_with_its_pin() {
    let prog = &b"\x7fELF the emulator"[..];
    let rom = &b"firmware"[..];
    let sha = super::super::kernel::sha256_hex(prog);
    let a = Archive {
        url: "https://example.invalid/q.tar.gz".to_string(),
        sha256: String::new(),
        bytes: 0,
        members: vec![
            (
                "./bin/qemu-system-riscv64".into(),
                "bin/qemu-system-riscv64".into(),
                Some((sha, prog.len() as u64)),
            ),
            (
                "./share/qemu/fw.bin".into(),
                "share/qemu/fw.bin".into(),
                None,
            ),
        ],
    };
    // (the entries of the archive, a word of the refusal or none)
    type Case<'a> = (Vec<(&'a str, &'a [u8])>, Option<&'a str>);
    let cases: Vec<Case> = vec![
        (
            vec![
                ("./bin/qemu-system-riscv64", prog),
                ("./share/qemu/fw.bin", rom),
            ],
            None,
        ),
        (
            vec![
                ("bin/qemu-system-riscv64", prog),
                ("share/qemu/fw.bin", rom),
            ],
            None,
        ),
        (
            vec![("./bin/qemu-system-riscv64", prog)],
            Some("holds no ./share/qemu/fw.bin"),
        ),
        (
            vec![
                ("./bin/qemu-system-riscv64", &b"\x7fELF the emulatoR"[..]),
                ("./share/qemu/fw.bin", rom),
            ],
            Some("not the pin"),
        ),
        (
            vec![
                ("./bin/qemu-system-riscv64", prog),
                ("./bin/qemu-system-riscv64", prog),
                ("./share/qemu/fw.bin", rom),
            ],
            Some("in it twice"),
        ),
    ];
    for (n, (entries, want)) in cases.into_iter().enumerate() {
        let d = std::env::temp_dir().join(format!(
            "podvm-qstore-{n}-{}",
            super::super::init::nonce().unwrap()
        ));
        let got = unpack(&a, &tgz(&entries)[..], &d);
        match want {
            None => {
                got.unwrap_or_else(|e| panic!("case {n}: {e}"));
                assert_eq!(
                    std::fs::read(d.join("bin/qemu-system-riscv64")).unwrap(),
                    prog
                );
                assert_eq!(std::fs::read(d.join("share/qemu/fw.bin")).unwrap(), rom);
            }
            Some(w) => {
                let e = got.unwrap_err();
                assert!(e.contains(w) && e.contains(&a.url), "case {n}: {e}");
                if w == "not the pin" {
                    assert!(!d.join("bin/qemu-system-riscv64").exists(), "case {n}");
                }
            }
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}

/// TODO/machine.md T-2121: the CPU line of an arm64 guest keeps `sme=off`
/// from QEMU 7.1 on and drops it before; no other line changes.
#[test]
fn machine_arch_the_arm64_cpu_line_follows_the_qemu_version() {
    use crate::machine::guest::arch::{cpu_for_version, ARM64_TCG_CPU};
    for (arch, version, want) in [
        (Arch::Arm64, Some((6, 2)), "max,pauth=off,sve=off"),
        (Arch::Arm64, Some((7, 0)), "max,pauth=off,sve=off"),
        (Arch::Arm64, Some((7, 1)), ARM64_TCG_CPU),
        (Arch::Arm64, Some((11, 1)), ARM64_TCG_CPU),
        (Arch::Arm64, None, ARM64_TCG_CPU),
        (Arch::Riscv64, Some((6, 2)), ARM64_TCG_CPU),
    ] {
        let mut argv = vec!["-cpu".to_string(), ARM64_TCG_CPU.to_string()];
        cpu_for_version(&mut argv, arch, version);
        assert_eq!(argv[1], want, "{arch:?} {version:?}");
    }
    assert_eq!(
        crate::windows::doctor_more::release_of("QEMU emulator version 7.1.0 (Debian)"),
        Some((7, 1))
    );
}
