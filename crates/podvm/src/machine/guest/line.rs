//! The parts of the emulator line that a run changes, and the notice of
//! the tier.

use std::path::Path;

use podvm_probe::kvm::Backend;
use podvm_windows::plan::Accel;

use super::Request;

/// The accelerator: `Err` where KVM was asked for and does not open.
pub fn accel(want: Option<&str>, kvm_opens: bool) -> Result<Accel, String> {
    match want {
        Some("kvm") if kvm_opens => Ok(Accel::Kvm),
        Some("kvm") => Err("PODVM_MACHINE_ACCEL=kvm asks for KVM, and /dev/kvm does not open \
                            or runs no guest of this arch (T-1907): podvm does not fall back to TCG (TODO/machine.md T-1656)"
            .to_string()),
        Some("tcg") => Ok(Accel::Tcg),
        Some(other) => Err(format!("PODVM_MACHINE_ACCEL={other}: the values are kvm and tcg")),
        None if kvm_opens => Ok(Accel::Kvm),
        None => Ok(Accel::Tcg),
    }
}

/// The emulator's arguments.
pub fn qemu_argv(
    accel: Accel,
    mem: u64,
    kernel: &Path,
    initrd: &Path,
    extra: &[String],
) -> Vec<String> {
    let mut v: Vec<String> = [
        "-M",
        "pc,acpi=off",
        "-nodefaults",
        "-no-user-config",
        "-display",
        "none",
        "-serial",
        "stdio",
        "-no-reboot",
        "-smp",
        "1",
        "-nic",
        "user,model=virtio-net-pci",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    v.push("-accel".to_string());
    v.push(match accel {
        Accel::Kvm => "kvm".to_string(),
        // TODO/enter.md T-2010: a translation cache of 512 MiB, where QEMU
        // takes 1 GiB. Measured with experiment 468 under TCG: the peak
        // memory of a run goes from 3,670 MiB to 3,300 MiB, and its time
        // stays in the difference between two runs.
        Accel::Tcg => "tcg,thread=multi,tb-size=512".to_string(),
    });
    v.push("-cpu".to_string());
    v.push(accel.cpu().to_string());
    v.push("-m".to_string());
    v.push(format!("{}M", mem.div_ceil(1 << 20)));
    v.extend(ram(mem));
    v.push("-kernel".to_string());
    v.push(kernel.display().to_string());
    v.push("-initrd".to_string());
    v.push(initrd.display().to_string());
    v.push("-append".to_string());
    v.push("console=ttyS0 quiet loglevel=0 panic=-1 rdinit=/podvm-init".to_string());
    v.extend(extra.iter().cloned());
    v
}

/// TODO/machine.md T-2110 (PodUtils/podvm#716, comment 1): the RAM of
/// the guest is anonymous private memory, `memory-backend-ram` with
/// `share=off`, which QEMU advises for transparent huge pages
/// (`MADV_HUGEPAGE`). The operator measured under nested KVM: a first touch
/// cost 37 to 55 us with the shared memfd of Incus (no THP) and 4.5 to 5.0
/// us with this backend (native 3.0 to 3.4 us). QEMU's default for `-m`
/// is the same memory today; the line names it, so a change of the
/// default of QEMU or of a distribution does not change it. No device of
/// the machine tier needs shared memory (that is vhost-user, for example
/// virtiofs, which podvm does not use); a device that needs it must change
/// this line.
pub(super) fn ram(mem: u64) -> [String; 4] {
    [
        "-object".to_string(),
        format!(
            "memory-backend-ram,id=podvm.ram,size={}M,share=off",
            mem.div_ceil(1 << 20)
        ),
        "-machine".to_string(),
        "memory-backend=podvm.ram".to_string(),
    ]
}

/// The variable of the balloon (PodUtils/podvm#712, req 3).
pub const BALLOON: &str = "PODVM_MACHINE_BALLOON";

/// TODO/machine.md T-2110: `PODVM_MACHINE_BALLOON` unset or `on` attaches
/// a virtio balloon with free-page reporting, so an idle guest gives its
/// free memory back to the host; `off` attaches none. Another value is an
/// error that names the variable.
pub fn balloon_wanted(v: Option<&str>) -> Result<bool, String> {
    match v {
        None | Some("on") | Some("1") => Ok(true),
        Some("off") | Some("0") => Ok(false),
        Some(o) => Err(format!("{BALLOON}={o}: the values are on and off")),
    }
}

/// The balloon device of the guest of `arch` (TODO/machine.md T-2110).
pub(super) fn with_balloon(argv: &mut Vec<String>, arch: super::arch::Arch, on: bool) {
    if on {
        argv.push("-device".to_string());
        argv.push(format!("{},free-page-reporting=on", arch.spec().balloon));
    }
}

/// `--podvm-net none`: the guest has no NIC.
pub(super) fn no_nic(argv: &mut [String]) {
    if let Some(nic) = argv.iter_mut().find(|a| a.starts_with("user,model=virtio")) {
        *nic = "none".to_string();
    }
}

/// `--network broker` (TODO/net.md T-1665): the NIC is restricted, and
/// its one way out is a forward to the broker on `port` of the host.
pub(super) fn with_broker(argv: &mut [String], port: Option<u16>) {
    let Some(port) = port else {
        return;
    };
    let (h, p) = crate::broker::GUEST_FORWARD;
    if let Some(nic) = argv.iter_mut().find(|a| a.starts_with("user,model=virtio")) {
        // One relay of podvm for each connection of the guest: a
        // `tcp:` chardev would be one connection for the whole run.
        let me = std::env::current_exe().unwrap_or_default();
        *nic = format!(
            "{nic},restrict=on,guestfwd=tcp:{h}:{p}-cmd:{} {} 127.0.0.1:{port}",
            me.display(),
            crate::broker::RELAY_ARG
        );
    }
}

/// TODO/cli.md T-1654 (`limits.cpus`). With `acpi=off` the kernel reads
/// the MP table, which names one CPU, so a guest of more CPUs keeps ACPI
/// (measured on 2026-11-11: `nproc` 1 with `acpi=off`, 2 without it).
pub(super) fn with_cpus(argv: &mut [String], cpus: Option<u32>) {
    if let Some(n) = cpus.filter(|n| *n > 1) {
        if let Some(i) = argv.iter().position(|a| a == "-smp") {
            argv[i + 1] = n.to_string();
        }
        if let Some(m) = argv.iter_mut().find(|a| *a == "pc,acpi=off") {
            *m = "pc".to_string();
        }
    }
}

/// The notice of the machine tier, or `None` where the banner is off
/// (TODO/cli.md T-1824: `-q`, and the default, keep stderr silent), with
/// the backend of `/dev/kvm` (TODO/machine.md T-2112: a PVM node is the
/// same node as the node of hardware KVM).
pub fn notice_of(r: &Request, accel: Accel, kvm: Backend, source: &str) -> Option<String> {
    if !r.loud {
        return None;
    }
    Some(format!(
        "podvm {}: machine tier: a guest under {} ({}; grade {}), {} (TODO/machine.md T-1656)",
        r.verb,
        match accel {
            Accel::Kvm => "KVM",
            Accel::Tcg => "TCG",
        },
        match accel {
            Accel::Kvm => podvm_probe::kvm::says(kvm),
            Accel::Tcg => "the emulator process is the boundary, not hardware isolation",
        },
        podvm_probe::kvm::grade(accel == Accel::Kvm, kvm),
        source
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    /// TODO/cli.md T-1824: the notice of the machine tier follows the banner
    /// switch, so `-q` and the default print nothing, and `--verbose` prints it.
    #[test]
    fn banner_quiet_hides_the_machine_notice() {
        let p = Path::new("/x");
        let mut r = Request {
            verb: "run",
            pvm: false,
            keeper: None,
            pids: None,
            disk: None,
            arch: super::super::arch::Arch::Amd64,
            loud: false,
            store_root: p,
            rootfs: p,
            digest: "sha256:0",
            argv: Vec::new(),
            env: Vec::new(),
            workdir: "/".into(),
            mem: None,
            cpus: None,
            broker: None,
            timeout: None,
            qemu_args: Vec::new(),
            copies: Vec::new(),
            volumes: Vec::new(),
            mapped: Vec::new(),
            stdin: None,
            tty: false,
            interactive: false,
            net_none: false,
            channel: None,
            sealed: None,
            engine: false,
        };
        use podvm_probe::kvm::Backend;
        let notice = |r: &Request, a: Accel, b: Backend, s: &str| notice_of(r, a, b, s);
        let hw = Backend::Hardware("kvm_intel");
        assert_eq!(notice(&r, Accel::Kvm, hw, "root disk from the cache"), None);
        r.loud = true;
        let line = notice(&r, Accel::Tcg, hw, "root disk built now").unwrap();
        assert!(line.contains("TCG") && line.contains("built now"), "{line}");
        assert!(line.contains("grade emulated_vm"), "{line}");
        // TODO/machine.md T-2112: a PVM /dev/kvm never reads as hardware.
        let line = notice(&r, Accel::Kvm, hw, "x").unwrap();
        assert!(
            line.contains("(hardware virtualization; grade hardware_vm)"),
            "{line}"
        );
        let line = notice(&r, Accel::Kvm, Backend::Pvm, "x").unwrap();
        assert!(
            line.contains("PVM") && line.contains("grade pvm_vm"),
            "{line}"
        );
        assert!(!line.contains("hardware_vm"), "{line}");
    }
}
