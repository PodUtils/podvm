//! TODO/machine.md T-1890: the architecture of the guest of the machine
//! tier follows the image (`--platform linux/arm64`). An x86_64 guest
//! boots with `qemu-system-x86_64 -M pc`; an arm64 guest boots with
//! `qemu-system-aarch64 -M virt`; riscv64, loong64, ppc64le and s390x have
//! a row each (T-2121). A guest of another architecture than the host runs
//! under TCG only.
//!
//! TODO/machine.md T-2197: each guest boots the kernel of podos that its
//! row names ([`Spec::podos`], pinned by `pod-services`). The Alpine
//! netboot kernel of x86_64 and arm64 is the second path, where the podos
//! release cannot be read, and the kernel of `--podvm-engine`. A variable
//! of the row (`PODVM_MACHINE_KERNEL`, `PODVM_MACHINE_KERNEL_<ARCH>`) names
//! a kernel file of the caller in place of both; podvm records its first
//! use.

use std::path::{Path, PathBuf};

use podvm_windows::Accel;

use super::kernel::Assets;

/// The architecture of a guest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Arch {
    Amd64,
    Arm64,
    Riscv64,
    Loong64,
    Ppc64le,
    S390x,
}

/// The facts of one architecture: one row of [`TABLE`].
#[derive(Debug)]
pub struct Spec {
    pub arch: Arch,
    /// The OCI name.
    pub oci: &'static str,
    /// The emulator, and the package of Debian and Ubuntu that has it.
    pub emulator: &'static str,
    pub package: &'static str,
    /// The machine of `-M`.
    pub machine: &'static str,
    /// The first serial port in the guest: the console and the markers.
    pub console: &'static str,
    /// The CPU of `-cpu` under TCG; `None` drops `-cpu` (the default CPU of
    /// the machine: `pseries` has no `max`).
    pub tcg_cpu: Option<&'static str>,
    /// The variable that names a kernel file of the caller; `None` for
    /// amd64, whose variable is `PODVM_MACHINE_KERNEL` (kernel.rs).
    pub kernel_var: Option<&'static str>,
    /// The bus of the virtio devices: `pci`, or `ccw` on s390x.
    pub bus: &'static str,
    /// The balloon device (TODO/machine.md T-2110).
    pub balloon: &'static str,
    /// The port of stderr is the second UART of the machine (`-serial`),
    /// not a virtio port: x86_64 (`-M pc` has COM2), and loong64, whose
    /// `-M virt` has four UARTs and whose podos kernel finds no PCI host in
    /// the device tree (T-2121: `CONFIG_PCI_HOST_GENERIC` is not set in
    /// `tcg-loongarch64-config` of `kernels-20261202-656c3b3`).
    pub err_uart: bool,
    /// The endpoint of the podos kernel in the service `podos-kernels` of
    /// `pod-services` (TODO/machine.md T-2197, [`super::kernel_podos`]).
    pub podos: &'static str,
    /// The oldest emulator on PATH that serves the row; an older one (or
    /// none) takes the static store copy ([`super::qemu_store`], T-2121).
    pub min_qemu: (u32, u32),
    /// The firmware files that the store copy takes for the guest, out of
    /// `share/qemu/` of the archive `data` of `static-pkgs-qemu`.
    pub firmware: &'static [&'static str],
}

/// TODO/machine.md T-2121: QEMU 7.1 added SME to `-cpu max` of aarch64 and
/// its property `sme`; the CPU line of an arm64 guest under TCG
/// ([`ARM64_TCG_CPU`]) turns it off, which an older QEMU refuses.
pub const ARM64_CPU_QEMU: (u32, u32) = (7, 1);

/// TODO/machine.md T-2121: the oldest QEMU that booted the podos kernel
/// `tcg-loongarch64-vmlinux` here (11.1.3 of static-pkgs, measured
/// 2026-12-03). QEMU 8.2 did not load Alpine's EFI kernel (experiment 499);
/// the versions between are not measured, so they take the store copy.
pub const LOONG64_QEMU: (u32, u32) = (11, 1);

/// TODO/machine.md T-1890, T-2121 and T-2197: each architecture of a
/// guest, with the podos kernel that it boots.
pub const TABLE: &[Spec] = &[
    Spec {
        arch: Arch::Amd64,
        oci: "amd64",
        emulator: "qemu-system-x86_64",
        package: "qemu-system-x86",
        machine: "pc,acpi=off",
        console: "ttyS0",
        tcg_cpu: Some("max"),
        kernel_var: None,
        bus: "pci",
        balloon: "virtio-balloon-pci",
        err_uart: true,
        podos: "pvm-guest-bzimage",
        min_qemu: (0, 0),
        firmware: &[],
    },
    Spec {
        arch: Arch::Arm64,
        oci: "arm64",
        emulator: "qemu-system-aarch64",
        package: "qemu-system-arm",
        machine: "virt",
        console: "ttyAMA0",
        tcg_cpu: Some(ARM64_TCG_CPU),
        kernel_var: Some(KERNEL_ARM64),
        bus: "pci",
        balloon: "virtio-balloon-pci",
        err_uart: false,
        podos: "tcg-arm64-image",
        min_qemu: ARM64_CPU_QEMU,
        firmware: &["efi-virtio.rom"],
    },
    Spec {
        arch: Arch::Riscv64,
        oci: "riscv64",
        emulator: "qemu-system-riscv64",
        package: "qemu-system-misc",
        machine: "virt",
        console: "ttyS0",
        // `max` of QEMU 8.2 has Zkr, and the Alpine 6.12 kernel reads the
        // `seed` CSR, which OpenSBI 1.3 does not open to S-mode: an
        // illegal instruction in `random_init_early` (measured 2026-12-02).
        tcg_cpu: Some("rv64"),
        kernel_var: Some("PODVM_MACHINE_KERNEL_RISCV64"),
        bus: "pci",
        balloon: "virtio-balloon-pci",
        err_uart: false,
        podos: "tcg-riscv64-image",
        min_qemu: (0, 0),
        firmware: &["opensbi-riscv64-generic-fw_dynamic.bin", "efi-virtio.rom"],
    },
    Spec {
        arch: Arch::Loong64,
        oci: "loong64",
        emulator: "qemu-system-loongarch64",
        package: "qemu-system-misc",
        machine: "virt",
        console: "ttyS0",
        tcg_cpu: Some("max"),
        kernel_var: Some("PODVM_MACHINE_KERNEL_LOONG64"),
        bus: "pci",
        balloon: "virtio-balloon-pci",
        err_uart: true,
        podos: "tcg-loongarch64-vmlinux",
        min_qemu: LOONG64_QEMU,
        firmware: &["efi-virtio.rom"],
    },
    Spec {
        arch: Arch::Ppc64le,
        oci: "ppc64le",
        emulator: "qemu-system-ppc64",
        package: "qemu-system-ppc",
        machine: "pseries",
        console: "hvc0",
        tcg_cpu: None,
        kernel_var: Some("PODVM_MACHINE_KERNEL_PPC64LE"),
        bus: "pci",
        balloon: "virtio-balloon-pci",
        err_uart: false,
        podos: "tcg-ppc64le-vmlinux",
        min_qemu: (0, 0),
        firmware: &["slof.bin", "efi-virtio.rom"],
    },
    Spec {
        arch: Arch::S390x,
        oci: "s390x",
        emulator: "qemu-system-s390x",
        package: "qemu-system-s390x",
        machine: "s390-ccw-virtio",
        console: "ttysclp0",
        tcg_cpu: Some("max"),
        kernel_var: Some("PODVM_MACHINE_KERNEL_S390X"),
        bus: "ccw",
        balloon: "virtio-balloon-ccw",
        err_uart: false,
        podos: "tcg-s390x-bzimage",
        min_qemu: (0, 0),
        firmware: &["s390-ccw.img"],
    },
];

/// The CPU of an arm64 guest under TCG (TODO/machine.md T-2121).
/// Pointer authentication of `max` uses the architected QARMA algorithm,
/// which TCG computes in software at each signed return. Measured on
/// 2026-12-02 (experiment 498: QEMU 8.2.2, Alpine 6.12 aarch64, 1 vCPU, a
/// small C compile, 500 spawns and a microbenchmark; medians of 3
/// interleaved runs under `nice -n 10`, host load 3 to 11): the boot to
/// `/init` took 19.5 s with `max` and 2.2 s with `pauth=off`, the whole run
/// 93.7 s and 21.9 s (`pauth-impdef=on`: 3.4 s and 26.9 s). Without SVE and
/// SME the kernel saves less state at each switch: the run took 19.8 s
/// against 21.8 s, a system call 3.3 us against 3.9 us. A program that
/// needs PAC outside the hint space, SVE or SME gets SIGILL; no image of a
/// distribution needs them (its baseline is armv8.0).
pub const ARM64_TCG_CPU: &str = "max,pauth=off,sve=off,sme=off";

impl Arch {
    /// The row of the architecture.
    pub fn spec(self) -> &'static Spec {
        TABLE
            .iter()
            .find(|s| s.arch == self)
            .expect("each Arch has a row of TABLE")
    }

    /// The guest of an OCI architecture, or `None` for one with no guest.
    pub fn of(oci: &str) -> Option<Arch> {
        let oci = if oci == "loongarch64" { "loong64" } else { oci };
        TABLE.iter().find(|s| s.oci == oci).map(|s| s.arch)
    }

    /// The architecture of this host.
    pub fn host() -> Arch {
        if cfg!(target_arch = "aarch64") {
            Arch::Arm64
        } else {
            Arch::Amd64
        }
    }

    /// The OCI name.
    pub fn oci(self) -> &'static str {
        self.spec().oci
    }
}

/// The refusal of an image of the OCI architecture `oci` with no guest, or
/// None (TODO/machine.md T-1889).
pub fn refusal(oci: &str) -> Option<String> {
    Arch::of(oci).is_none().then(|| {
        let all: Vec<&str> = TABLE.iter().map(|s| s.oci).collect();
        format!(
            "the guest of the machine tier is linux/{} (TODO/machine.md T-1890, T-2121), and \
             --platform asks for linux/{oci}: no guest of that architecture is planned",
            all.join(", linux/")
        )
    })
}

/// The accelerator of a guest of `arch`: the rule of the native guest, and
/// TCG only for another architecture (KVM runs the architecture of the
/// host only).
pub fn accel(arch: Arch, want: Option<&str>, kvm_opens: bool) -> Result<Accel, String> {
    if arch == Arch::host() {
        return super::accel(want, kvm_opens);
    }
    match want {
        Some("kvm") => Err(format!(
            "PODVM_MACHINE_ACCEL=kvm, and KVM runs a guest of the architecture of the host \
             only; a linux/{} guest runs under TCG on this host (TODO/machine.md T-1890)",
            arch.oci()
        )),
        _ => Ok(Accel::Tcg),
    }
}

/// The emulator of a guest of `arch` and its version, where podvm knows
/// it: for x86_64 the host one or the store copy (T-1875); for each other
/// architecture the one on PATH where its version is at least the minimum
/// of the row, else the static store copy of `store_root`
/// ([`super::qemu_store`], T-2121).
pub fn emulator(
    verb: &str,
    arch: Arch,
    store_root: &Path,
) -> Result<(PathBuf, Option<(u32, u32)>), String> {
    if arch == Arch::Amd64 {
        return crate::windows::tools::emulator_for(verb)
            .map(|p| (p, None))
            .map_err(|_| "no qemu-system-x86_64 and no store copy".to_string());
    }
    let s = arch.spec();
    let on_path = crate::tier::which_qemu(s.emulator).map(|p| {
        let v = super::qemu_store::version_of(&p);
        (p, v)
    });
    if let Some((p, v)) = &on_path
        && (s.min_qemu == (0, 0) || v.is_some_and(|v| v >= s.min_qemu))
    {
        return Ok((p.clone(), *v));
    }
    match super::qemu_store::ensure(store_root, verb, s) {
        Ok(p) => {
            let v = super::qemu_store::version_of(&p);
            Ok((p, v))
        }
        // No store copy for this host: the emulator on PATH, with a CPU line
        // for its version ([`cpu_for_version`]), or the refusal by name.
        Err(e) => match on_path {
            Some((p, v)) if s.min_qemu == (0, 0) || arch == Arch::Arm64 => Ok((p, v)),
            Some((p, v)) => Err(format!(
                "a linux/{} guest needs {} {} or later, {} is {}, and the store copy failed: \
                 {e} (TODO/machine.md T-2121)",
                s.oci,
                s.emulator,
                super::qemu_store::version_text(s.min_qemu),
                p.display(),
                v.map_or("of no known version".to_string(), super::qemu_store::version_text)
            )),
            None => Err(format!(
                "a linux/{} guest needs {} on PATH (the package {}) or the static store copy, \
                 and both failed: {e} (TODO/machine.md T-1890, T-2121)",
                s.oci, s.emulator, s.package
            )),
        },
    }
}

/// TODO/machine.md T-2121: the CPU line of an arm64 guest under TCG for an
/// emulator older than [`ARM64_CPU_QEMU`]: its `max` has no SME, and it
/// refuses the property `sme`, so the line drops `,sme=off`. Each other
/// line stays.
pub fn cpu_for_version(argv: &mut [String], arch: Arch, version: Option<(u32, u32)>) {
    if arch != Arch::Arm64 || version.is_none_or(|v| v >= ARM64_CPU_QEMU) {
        return;
    }
    if let Some(i) = argv.iter().position(|a| a == "-cpu")
        && let Some(cpu) = argv.get_mut(i + 1)
    {
        *cpu = cpu.replace(",sme=off", "");
    }
}

/// The variable that names the kernel of an arm64 guest.
pub const KERNEL_ARM64: &str = "PODVM_MACHINE_KERNEL_ARM64";

/// The kernel of a guest of `arch`: the file of its variable, else the
/// podos kernel of its row, else (where the release cannot be read) the
/// Alpine kernel of x86_64 and arm64. `engine` (`--podvm-engine`) takes
/// the Alpine kernel: its engine modules are pinned with it, and the podos
/// kernel `pvm-guest` of `kernels-20261202-656c3b3` has no `ip6table_nat`
/// (its `pvm-guest-config`, read 2026-12-03). `verb` names the command in
/// the notice of the second path.
pub fn kernel(store_root: &Path, arch: Arch, verb: &str, engine: bool) -> Result<Assets, String> {
    let s = arch.spec();
    let var = s.kernel_var.unwrap_or("PODVM_MACHINE_KERNEL");
    if let Some(p) = std::env::var_os(var).map(PathBuf::from) {
        if arch == Arch::Amd64 {
            return super::kernel::ensure(store_root);
        }
        if !p.is_file() {
            return Err(format!("{var} names {}, which is not a file", p.display()));
        }
        let label = if arch == Arch::Arm64 {
            "machine-kernel-arm64".to_string()
        } else {
            format!("machine-kernel-{}", s.oci)
        };
        crate::assets::verify(store_root, &label, &p, None).map_err(|e| format!("{var}: {e}"))?;
        return Ok(Assets {
            kernel: p,
            modules: Vec::new(),
            volume_modules: Vec::new(),
            built_in: false,
        });
    }
    let alpine = |store_root: &Path| match arch {
        Arch::Amd64 => Some(super::kernel::ensure(store_root)),
        Arch::Arm64 => Some(super::kernel_arm64::ensure(store_root)),
        _ => None,
    };
    if engine && let Some(a) = alpine(store_root) {
        return a;
    }
    match super::kernel_podos::ensure(store_root, verb, s.podos) {
        Ok(a) => Ok(a),
        Err(super::kernel_podos::Fetch::Refused(line)) => Err(line),
        Err(super::kernel_podos::Fetch::Unreachable(line)) => match alpine(store_root) {
            Some(a) => {
                eprintln!(
                    "podvm {verb}: machine tier: the podos kernel {} cannot be read ({line}); \
                     the guest boots the Alpine kernel, the second path (TODO/machine.md T-2197)",
                    s.podos
                );
                a
            }
            None => Err(format!(
                "a linux/{} guest needs the podos kernel {}, and it cannot be read ({line}); \
                 {var} can name a kernel file (TODO/machine.md T-2197)",
                s.oci, s.podos
            )),
        },
    }
}

/// The emulator line of `arch`, from the line of the x86_64 guest: the
/// machine, the CPU under TCG, the console of the kernel and the bus of
/// the NIC.
pub fn adapt(argv: &mut Vec<String>, arch: Arch) {
    if arch == Arch::Amd64 {
        return;
    }
    let s = arch.spec();
    let mut i = 0;
    while i + 1 < argv.len() {
        let v = argv[i + 1].clone();
        let next = match argv[i].as_str() {
            "-M" => Some(s.machine.to_string()),
            "-append" => Some(v.replace("console=ttyS0", &format!("console={}", s.console))),
            // `max` is the CPU of TCG; KVM keeps `host`.
            "-cpu" if v == "max" => match s.tcg_cpu {
                Some(c) => Some(c.to_string()),
                None => {
                    argv.drain(i..i + 2);
                    continue;
                }
            },
            // QEMU names the NIC of s390x `virtio` (`-nic model=help`).
            "-nic" if s.bus == "ccw" => Some(v.replace("virtio-net-pci", "virtio")),
            _ => None,
        };
        match next {
            Some(n) => {
                argv[i + 1] = n;
                i += 2;
            }
            None => i += 1,
        }
    }
}

/// The second port (stderr) of a guest of another architecture than
/// x86_64: `-M virt` has one PL011, so the port of the chardev `podvmerr`
/// is a virtio port named `podvm.err`. A row with [`Spec::err_uart`] keeps
/// the second UART.
///
/// TODO/machine.md T-2197: an x86_64 guest of a kernel with each driver
/// built in (`virtio`, the podos kernel `pvm-guest`) takes the virtio port
/// too. That kernel has `CONFIG_SERIAL_8250_DETECT_IRQ=y`: at boot the
/// 8250 driver writes the byte 0xff to each legacy UART to find its IRQ,
/// and on `ttyS1` that byte came before the stderr of each command
/// (measured 2026-12-04, kernels-20261202-656c3b3).
pub fn err_port(argv: &mut Vec<String>, arch: Arch, virtio: bool) {
    if arch.spec().err_uart && !(arch == Arch::Amd64 && virtio) {
        return;
    }
    if let Some(i) = argv
        .windows(2)
        .position(|w| w[0] == "-serial" && w[1] == "chardev:podvmerr")
    {
        argv.splice(
            i..i + 2,
            [
                "-device".to_string(),
                format!("virtio-serial-{},id=podvmes", arch.spec().bus),
                "-device".to_string(),
                "virtserialport,chardev=podvmerr,name=podvm.err".to_string(),
            ],
        );
    }
}

#[cfg(test)]
mod tests {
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
            assert!(line.contains("memory-backend-ram,id=podvm.ram"), "{line}");
            let mut e = err.clone();
            err_port(&mut e, *arch, true);
            let e = e.join(" ");
            if s.err_uart {
                // T-2121: the second UART of loong64, also for a podos kernel.
                assert_eq!(e, err.join(" "), "{}", s.oci);
            } else {
                assert!(
                    e.contains(&format!("virtio-serial-{}", s.bus))
                        && e.contains("virtserialport,chardev=podvmerr")
                        && !e.contains("-serial chardev"),
                    "{e}"
                );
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
}
