//! TODO/machine.md T-1890: the architecture of the guest of the machine
//! tier follows the image (`--platform linux/arm64`). An x86_64 guest is
//! the pinned path (`qemu-system-x86_64 -M pc`, the Alpine kernel of
//! `pod-services`); an arm64 guest boots with `qemu-system-aarch64 -M virt`
//! and an aarch64 kernel. A guest of another architecture than the host
//! runs under TCG only.
//!
//! ⛔ The kernel of an arm64 guest has no pin in `pod-services` yet
//! (COORD-128): until a tag of podcrates carries one,
//! `PODVM_MACHINE_KERNEL_ARM64` names the kernel file, as
//! `PODVM_MACHINE_KERNEL` does for x86_64, and podvm records its first use.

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
    /// The variable that names the kernel; `None` for amd64, whose
    /// variable is `PODVM_MACHINE_KERNEL` (kernel.rs).
    pub kernel_var: Option<&'static str>,
    /// The bus of the virtio devices: `pci`, or `ccw` on s390x.
    pub bus: &'static str,
    /// The balloon device (TODO/machine.md T-2110).
    pub balloon: &'static str,
}

/// TODO/machine.md T-1890 and T-2121: each architecture of a guest. The
/// kernel of riscv64, loong64, ppc64le and s390x has no pin: its variable
/// names it, until PodUtils/podos pins kernels (COORD-276).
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

/// The emulator of a guest of `arch`: for x86_64 the host one or the store
/// copy (T-1875); for each other architecture the one on PATH.
pub fn emulator(verb: &str, arch: Arch) -> Result<PathBuf, String> {
    if arch == Arch::Amd64 {
        return crate::windows::tools::emulator_for(verb)
            .map_err(|_| "no qemu-system-x86_64 and no store copy".to_string());
    }
    let s = arch.spec();
    crate::tier::which_qemu(s.emulator).ok_or_else(|| {
        format!(
            "a linux/{} guest needs {} on PATH (the package {}), and this host has none \
             (TODO/machine.md T-1890)",
            s.oci, s.emulator, s.package
        )
    })
}

/// The variable that names the kernel of an arm64 guest.
pub const KERNEL_ARM64: &str = "PODVM_MACHINE_KERNEL_ARM64";

/// The kernel of a guest of `arch`.
pub fn kernel(store_root: &Path, arch: Arch) -> Result<Assets, String> {
    let s = arch.spec();
    let Some(var) = s.kernel_var else {
        return super::kernel::ensure(store_root);
    };
    // T-1890: the pin of `alpine-netboot-aarch64` (podcrates v0.51.0), or
    // a kernel file of the caller. No other architecture has a pin yet.
    let Some(p) = std::env::var_os(var).map(PathBuf::from) else {
        if arch == Arch::Arm64 {
            return super::kernel_arm64::ensure(store_root);
        }
        return Err(format!(
            "a linux/{} guest needs a kernel, and {var} names none: podvm pins no kernel of \
             this architecture yet (PodUtils/podos ships them later, COORD-276; \
             TODO/machine.md T-2121)",
            s.oci
        ));
    };
    if !p.is_file() {
        return Err(format!("{var} names {}, which is not a file", p.display()));
    }
    let label = if arch == Arch::Arm64 {
        "machine-kernel-arm64".to_string()
    } else {
        format!("machine-kernel-{}", s.oci)
    };
    crate::assets::verify(store_root, &label, &p, None).map_err(|e| format!("{var}: {e}"))?;
    Ok(Assets {
        kernel: p,
        modules: Vec::new(),
        volume_modules: Vec::new(),
    })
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
/// is a virtio port named `podvm.err`.
pub fn err_port(argv: &mut Vec<String>, arch: Arch) {
    if arch == Arch::Amd64 {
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
            err_port(&mut e, *arch);
            let e = e.join(" ");
            assert!(
                e.contains(&format!("virtio-serial-{}", s.bus))
                    && e.contains("virtserialport,chardev=podvmerr")
                    && !e.contains("-serial chardev"),
                "{e}"
            );
            assert!(s
                .kernel_var
                .is_some_and(|v| v.ends_with(&s.oci.to_uppercase())));
        }
        assert_eq!(Arch::of("loongarch64"), Some(Arch::Loong64));
        assert_eq!(Arch::of("mips64le"), None);
    }

    /// Another architecture runs under TCG, and KVM for it is refused by
    /// name; a foreign guest with no kernel variable and no pin is refused
    /// by the name of its variable.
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
        for arch in [Arch::Riscv64, Arch::Loong64, Arch::Ppc64le, Arch::S390x] {
            let var = arch.spec().kernel_var.unwrap();
            if std::env::var_os(var).is_none() {
                let e = kernel(Path::new("/nonexistent"), arch).err().unwrap();
                assert!(e.contains(var) && e.contains("COORD-276"), "{e}");
            }
        }
    }
}
