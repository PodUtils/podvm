use super::*;

/// One table, one rule: each row of [`TABLE`] gives the line of its
/// guest (the machine, the console, the CPU under TCG, the bus of the
/// NIC, the stderr port and the balloon), its OCI name maps back to it,
/// and the x86_64 line stays as it was.
#[test]
fn machine_arch_each_row_gives_its_emulator_line() {
    let base =
        super::super::qemu_argv(Accel::Tcg, 256 << 20, Path::new("/k"), Path::new("/i"), &[]);
    let mut x = base.clone();
    adapt(&mut x, Arch::Amd64);
    assert_eq!(x, base);
    let err = super::super::stderr::argv(Path::new("/s"));
    // T-2197: the x86_64 port of stderr is the second UART, and a
    // virtio port for a kernel with each driver built in.
    let (mut uart, mut virtio) = (err.clone(), err.clone());
    err_port(&mut uart, Arch::Amd64, false);
    err_port(&mut virtio, Arch::Amd64, true);
    assert_eq!(uart, err);
    let v = virtio.join(" ");
    assert!(
        v.contains("virtio-serial-pci,id=podvmes")
            && v.contains("virtserialport,chardev=podvmerr,name=podvm.err")
            && !v.contains("-serial chardev"),
        "{v}"
    );
    // (arch, the words the line holds, the words it must not hold)
    let rows: &[(Arch, &[&str], &[&str])] = &[
        (
            Arch::Arm64,
            &[
                "-M virt",
                "console=ttyAMA0",
                "-cpu max,pauth=off,sve=off,sme=off ",
            ],
            &["pc,acpi=off"],
        ),
        (
            Arch::Riscv64,
            &["-M virt", "console=ttyS0", "-cpu rv64 "],
            &["pc,acpi=off"],
        ),
        (
            Arch::Loong64,
            &["-M virt", "console=ttyS0", "-cpu max"],
            &["pc,acpi=off"],
        ),
        (
            Arch::Ppc64le,
            &["-M pseries", "console=hvc0"],
            &["-cpu", "ttyS0"],
        ),
        (
            Arch::S390x,
            &[
                "-M s390-ccw-virtio",
                "console=ttysclp0",
                "-nic user,model=virtio ",
                "-cpu max",
            ],
            &["virtio-net-pci", "ttyS0"],
        ),
    ];
    assert_eq!(rows.len() + 1, TABLE.len(), "a row of TABLE has no case");
    for (arch, has, not) in rows {
        let s = arch.spec();
        assert_eq!(Arch::of(s.oci), Some(*arch));
        let mut a = base.clone();
        adapt(&mut a, *arch);
        super::super::line::with_balloon(&mut a, *arch, true);
        let line = a.join(" ");
        for w in *has {
            assert!(line.contains(w), "{}: no {w}: {line}", s.oci);
        }
        for w in *not {
            assert!(!line.contains(w), "{}: {w}: {line}", s.oci);
        }
        assert!(
            line.contains(&format!("{},free-page-reporting=on", s.balloon)),
            "{line}"
        );
        assert!(
            line.contains("memory-backend-ram,id=pod-guest.ram"),
            "{line}"
        );
        // T-2121: a kernel with a virtio port takes it; with none, the
        // second UART of loong64 serves, and each other row keeps the
        // virtio port (it has no second UART for a kernel).
        for virtio in [true, false] {
            let mut e = err.clone();
            err_port(&mut e, *arch, virtio);
            let e = e.join(" ");
            if s.err_uart && !virtio {
                assert_eq!(e, err.join(" "), "{}", s.oci);
            } else {
                assert!(
                    e.contains(&format!("virtio-serial-{}", s.bus))
                        && e.contains("virtserialport,chardev=podvmerr")
                        && !e.contains("-serial chardev"),
                    "{}: {e}",
                    s.oci
                );
            }
        }
        assert!(s
            .kernel_var
            .is_some_and(|v| v.ends_with(&s.oci.to_uppercase())));
    }
    assert_eq!(Arch::of("loongarch64"), Some(Arch::Loong64));
    assert_eq!(Arch::of("mips64le"), None);
}

/// Another architecture runs under TCG, and KVM for it is refused by
/// name; a foreign guest boots the `tcg-ARCH` kernel of podos, and an
/// x86_64 guest the `pvm-guest` kernel (TODO/machine.md T-2197).
#[test]
fn machine_arch_runs_a_foreign_guest_under_tcg() {
    let foreign = if Arch::host() == Arch::Amd64 {
        Arch::Arm64
    } else {
        Arch::Amd64
    };
    assert_eq!(accel(foreign, None, true), Ok(Accel::Tcg));
    assert!(accel(foreign, Some("kvm"), true)
        .unwrap_err()
        .contains("TCG"));
    for s in TABLE {
        let tcg = format!("tcg-{}-", s.emulator.trim_start_matches("qemu-system-"));
        match s.arch {
            Arch::Amd64 => assert!(s.podos.starts_with("pvm-guest-"), "{}", s.podos),
            Arch::Ppc64le => assert!(s.podos.starts_with("tcg-ppc64le-"), "{}", s.podos),
            Arch::Arm64 => assert!(s.podos.starts_with("tcg-arm64-"), "{}", s.podos),
            _ => assert!(s.podos.starts_with(&tcg), "{}: {tcg}", s.podos),
        }
    }
}

/// TODO/machine.md T-2121: the port of stderr follows the kernel that the
/// guest boots. One table: the architecture, whether the kernel builds
/// each driver in, its SHA-256, and the port. The loong64 kernel of
/// `kernels-20261202-656c3b3` finds no PCI host and keeps the UART; the
/// kernel of `podos-20261204-36fdae2` (the repin, COORD-295) and each
/// other podos kernel take the virtio port; a kernel of a variable or of
/// Alpine (`built_in` false) or of no known SHA-256 keeps the UART of a
/// row that has one.
#[test]
fn machine_arch_the_port_of_stderr_follows_the_kernel() {
    const OLD: &str = "8f390a0e83063ca367f1a5fd524bf1d890d4b25161ce3de14f7c1962a2b3a5d2";
    const NEW: &str = "65f387a051134f42be6b479ec9f48a7ebc3fdab95a8d900ecc75e4c4904ad38b";
    // (arch, built_in, the SHA-256 of the kernel, a virtio port)
    let rows: &[(Arch, bool, Option<&str>, bool)] = &[
        (Arch::Loong64, true, Some(OLD), false),
        (Arch::Loong64, true, Some(NEW), true),
        (Arch::Loong64, false, Some(NEW), false),
        (Arch::Loong64, true, None, false),
        (Arch::Amd64, true, Some(NEW), true),
        (Arch::Amd64, false, None, false),
        // The SHA-256 of the loong64 kernel names no kernel of another row.
        (Arch::Riscv64, true, Some(OLD), true),
    ];
    for (arch, built_in, sha, want) in rows {
        assert_eq!(
            virtio_err(*arch, *built_in, *sha),
            *want,
            "{} built_in={built_in} {sha:?}",
            arch.oci()
        );
    }
    // Each entry of NO_PCI_HOST names the endpoint of a row and a SHA-256.
    for (endpoint, sha) in NO_PCI_HOST {
        assert!(TABLE.iter().any(|s| s.podos == *endpoint), "{endpoint}");
        assert!(sha.len() == 64 && sha.bytes().all(|b| b.is_ascii_hexdigit()));
    }
    // The pin of pod-services is the kernel that a guest of the row boots.
    // Each pin of podos-20261204-30d303b (podcrates `v0.90.0`, T-2276) has
    // the PCI host, so each takes the virtio port.
    for s in TABLE {
        let pinned = super::super::kernel_podos::pin(s.podos).expect("each row has a pin");
        let listed = NO_PCI_HOST.contains(&(s.podos, pinned.sha256));
        assert!(!listed, "{}: the pin is of NO_PCI_HOST", s.oci);
        assert_eq!(virtio_err_of_pin(s.arch, true), !listed, "{}", s.oci);
        assert!(!virtio_err_of_pin(s.arch, false), "{}", s.oci);
    }
}
