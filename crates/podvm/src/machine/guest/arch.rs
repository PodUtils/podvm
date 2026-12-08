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
    /// The machine has a second UART that a kernel finds with no PCI host:
    /// x86_64 (`-M pc` has COM2) and loong64 (`-M virt` has four UARTs on
    /// the device tree). The port of stderr is that UART (`-serial`) where
    /// the kernel has no virtio port ([`virtio_err`]): a kernel of the
    /// variable of the row, the Alpine kernel, or a podos kernel of
    /// [`NO_PCI_HOST`].
    pub err_uart: bool,
    /// The endpoint of the podos kernel in the service `podos-kernels` of
    /// `pod-services` (TODO/machine.md T-2197, [`super::kernel_podos`]).
    pub podos: &'static str,
    /// The oldest emulator on PATH that serves the row; an older one (or
    /// none) takes the static store copy ([`super::qemu_store`], T-2121).
    pub min_qemu: (u32, u32),
    /// The firmware files that the store copy takes for the guest, out of
    /// `share/qemu/` of the archive `data` of `podos-qemu`.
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
                v.map_or(
                    "of no known version".to_string(),
                    super::qemu_store::version_text
                )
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
            known: super::drivers::of_kernel_file(&p, var)?,
            kernel: p,
            modules: Vec::new(),
            volume_modules: Vec::new(),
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

/// TODO/machine.md T-2121: the podos kernels that find no PCI host on the
/// device tree of their machine, by endpoint and SHA-256. Such a guest has
/// no NIC, no 9p device, no balloon and no virtio port, so its stderr is
/// the second UART of its row ([`Spec::err_uart`]). podvm reads the SHA-256
/// of the kernel that it boots (the pin of `pod-services`, checked at each
/// run), so a repin to a kernel with the PCI host takes the virtio port
/// with no change here.
#[rustfmt::skip]
pub const NO_PCI_HOST: &[(&str, &str)] = &[
    // No `CONFIG_PCI_HOST_GENERIC` in kernels-20261202-656c3b3 (experiment 506) and
    // podos-20261203-ac8389b (T-2236); podos-20261204-30d303b has it (T-2276).
    (LOONG, "8f390a0e83063ca367f1a5fd524bf1d890d4b25161ce3de14f7c1962a2b3a5d2"),
    (LOONG, "a657b65f6094b022541bb00f91d63a6f6018347b567e7ecc16be0dd3586202bd"),
];
const LOONG: &str = "tcg-loongarch64-vmlinux";

/// Whether the port of stderr of a guest of `arch` is a virtio port: the
/// kernel builds each driver in (`built_in`, a podos kernel) and is not of
/// [`NO_PCI_HOST`]. `sha256` is the SHA-256 of that kernel; an unknown
/// one (`None`) keeps the UART of a row that has one, which a kernel finds
/// with or without the PCI host.
pub fn virtio_err(arch: Arch, built_in: bool, sha256: Option<&str>) -> bool {
    let s = arch.spec();
    built_in && sha256.is_some_and(|h| !NO_PCI_HOST.iter().any(|(e, n)| *e == s.podos && *n == h))
}

/// [`virtio_err`] for the pin of the row: [`super::kernel_podos::ensure`]
/// gives `built_in` only for the file of the pin.
pub fn virtio_err_of_pin(arch: Arch, built_in: bool) -> bool {
    let pin = built_in.then(|| super::kernel_podos::pin(arch.spec().podos));
    virtio_err(arch, built_in, pin.and_then(Result::ok).map(|p| p.sha256))
}

/// The second port (stderr) of a guest. `-M virt` of arm64 has one PL011,
/// and riscv64, ppc64le and s390x have no second UART for a kernel, so the
/// port of the chardev `podvmerr` is a virtio port named `podvm.err`. A
/// row with [`Spec::err_uart`] keeps the second UART, except where the
/// kernel has a virtio port (`virtio`, [`virtio_err`]).
///
/// TODO/machine.md T-2197: the podos kernel `pvm-guest` of an x86_64 guest
/// has `CONFIG_SERIAL_8250_DETECT_IRQ=y`: at boot the 8250 driver writes
/// the byte 0xff to each legacy UART to find its IRQ, and on `ttyS1` that
/// byte came before the stderr of each command (measured 2026-12-04,
/// kernels-20261202-656c3b3). T-2121: a loong64 guest of a podos kernel
/// with the PCI host (podos-20261204-36fdae2) moved 1 MiB of stderr in
/// 2.1 s over the UART and in 0.2 s over the virtio port (measured
/// 2026-12-04, TCG, QEMU 11.1.3).
pub fn err_port(argv: &mut Vec<String>, arch: Arch, virtio: bool) {
    if arch.spec().err_uart && !virtio {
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
#[path = "arch_tests.rs"]
mod tests;
