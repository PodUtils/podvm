//! The parts of the emulator line that a run changes, and the notice of
//! the tier.

use std::cell::Cell;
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
pub(crate) fn ram(mem: u64) -> [String; 4] {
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

/// The balloon device of the guest of `arch` (TODO/machine.md T-2110,
/// PodUtils/podvm#712 req 3): with `on`, a virtio balloon with free-page
/// reporting, so an idle guest gives its free memory back to the host.
/// `--podvm-balloon off` gives `on` false (T-2123).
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

/// The words of the notice for the root, the init and the kernel of the
/// guest: `root` is [`super::disk::root::source`], `pid1` is systemd of
/// the image as PID 1 (T-1994), `own` the release of the kernel of the
/// image, `pvm` the PVM host kernel (T-2112).
pub fn source_of(root: String, pid1: bool, own: Option<&str>, pvm: Option<&Path>) -> String {
    let mut s = root;
    if pid1 {
        s.push_str(", systemd of the image as PID 1 of the guest (T-1994)");
    }
    if let Some(release) = own {
        s.push_str(&format!(", the kernel {release} of the image"));
    }
    if let Some(k) = pvm {
        s.push_str(&format!(", the PVM host kernel {}", k.display()));
    }
    s
}

/// The notice of the tier, said once by the route that starts the guest:
/// the save or the load of a state (T-2008), or the boot with no state,
/// also after a state route that fell back to a boot (TODO/machine.md
/// T-1994, the notice of the root on the state routes).
pub struct Notice(Cell<Option<String>>);

impl Notice {
    pub fn new(line: Option<String>) -> Self {
        Self(Cell::new(line))
    }

    /// The line the first time; later calls give none.
    pub fn take(&self) -> Option<String> {
        self.0.take()
    }

    /// Print the notice on stderr the first time; later calls print nothing.
    pub fn say(&self) {
        if let Some(line) = self.take() {
            eprintln!("{line}");
        }
    }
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
            balloon: true,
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

    /// TODO/machine.md T-1994: each route of a run with the kernel of the
    /// image says the notice of the root once: no state, the save of a
    /// state, the load of one, and a state route that falls back to a
    /// boot after it started the guest (`Driven::Cold`), or before it
    /// (`Outcome::Boot` from a refusal), each with a root disk built now
    /// and one from the cache.
    #[test]
    fn each_route_says_the_root_and_the_kernel_once() {
        use crate::machine::guest::disk::root::{source, Got};
        // The calls of `say`: the state route before the drive, then the
        // boot with no state where the run did not end there.
        let routes: [(&str, &[&str]); 5] = [
            ("no state", &["boot"]),
            ("save", &["state"]),
            ("load", &["state"]),
            ("state, then a boot", &["state", "boot"]),
            ("state refused", &["boot"]),
        ];
        let roots = [
            (Got::Built(None), "root disk built now"),
            (Got::Cached, "root disk from the cache"),
        ];
        for (route, calls) in routes {
            for (got, words) in &roots {
                let root = Some((std::path::PathBuf::from("/d"), got.clone()));
                let s = source_of(source(&root, &None), true, Some("7.0.0-1017-azure"), None);
                let notice = Notice::new(Some(format!("podvm run: machine tier: {s}")));
                let said: Vec<String> = calls.iter().filter_map(|_by| notice.take()).collect();
                assert_eq!(said.len(), 1, "{route}: {said:?}");
                let text = &said[0];
                let want = format!("{words}, systemd of the image as PID 1 of the guest (T-1994), the kernel 7.0.0-1017-azure of the image");
                assert!(text.contains(&want), "{route}: {text}");
            }
        }
        // `-q` and the default: no notice on any route.
        let quiet = Notice::new(None);
        assert_eq!((quiet.take(), quiet.take()), (None, None));
    }
}
