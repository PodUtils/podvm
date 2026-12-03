//! TODO/machine.md T-2112 (PodUtils/podvm#715 AC 3, #716 req 6): a guest
//! on a `/dev/kvm` of `kvm_pvm`.
//!
//! The operator measured on 2026-12-01 (issue 715): QEMU 10.0.13 on a PVM
//! host boots a PVM guest kernel with `-bios qboot.rom`; with the default
//! SeaBIOS of `-M pc` the guest resets within 0.7 s with no output, and on
//! the PVM host kernel 6.12.33 of cocoonstack it left a host `WARNING`
//! (`kvm_pvm: Inject event in non-PVM mode`, taint 512). So a guest on PVM
//! never boots SeaBIOS: podvm passes qboot, or refuses by name. QEMU has
//! no boot of an x86 guest with no firmware (its PVH entry also runs the
//! firmware first), so qboot is the one path of this tier.
//!
//! A PVM guest needs a PVM guest kernel (`CONFIG_PVM_GUEST`). The x86_64
//! guest boots the podos kernel `pvm-guest` (TODO/machine.md T-2197), which
//! is one. The Alpine kernel (the second path, and the kernel of
//! `--podvm-engine`) is not one, so a run with it refuses and names
//! `PODVM_MACHINE_KERNEL`. podvm does not read a kernel of the caller to
//! find out whether it is a PVM guest: the boot tells.

use std::path::{Path, PathBuf};

use podvm_probe::kvm::Backend;
use podvm_windows::plan::Accel;

/// The variable that names the qboot image.
pub const QBOOT: &str = "PODVM_MACHINE_QBOOT";

/// The places of `qboot.rom`, in order: the variable, the share directory
/// of `PODVM_QEMU_SHARE`, the data beside the emulator (the store copy of
/// T-1875 keeps it in `share/qemu/`), and the data of a distribution.
pub fn candidates(var: Option<PathBuf>, share: Option<PathBuf>, qemu: &Path) -> Vec<PathBuf> {
    let mut v = Vec::new();
    v.extend(var);
    v.extend(share.map(|s| s.join("qboot.rom")));
    if let Some(bin) = qemu.parent() {
        v.push(bin.join("../share/qemu/qboot.rom"));
    }
    v.push(PathBuf::from("/usr/share/qemu/qboot.rom"));
    v.push(PathBuf::from("/usr/local/share/qemu/qboot.rom"));
    v
}

/// The facts of a run that decide its firmware on PVM.
pub struct Facts<'a> {
    pub accel: Accel,
    pub kvm: Backend,
    /// The guest boots the Alpine kernel (not the podos kernel, not one of
    /// `PODVM_MACHINE_KERNEL` and not the kernel of the image).
    pub pinned_kernel: bool,
    /// `--podvm-qemu-arg` holds `-bios`: the caller chose the firmware.
    pub bios_given: bool,
    /// The places of [`candidates`].
    pub places: &'a [PathBuf],
}

/// The arguments that the run adds on PVM (`-bios QBOOT`), none off PVM,
/// or the refusal.
pub fn firmware(f: &Facts, exists: impl Fn(&Path) -> bool) -> Result<Vec<String>, String> {
    if f.accel != Accel::Kvm || f.kvm != Backend::Pvm {
        return Ok(Vec::new());
    }
    if f.pinned_kernel {
        return Err(
            "/dev/kvm here comes from kvm_pvm (PVM), and the Alpine kernel (linux-virt, the \
             second path or the kernel of --podvm-engine) is not a PVM guest kernel: set \
             PODVM_MACHINE_KERNEL to a PVM guest kernel (the podos kernel pvm-guest, \
             TODO/machine.md T-2197), or PODVM_MACHINE_ACCEL=tcg (TODO/machine.md T-2112)"
                .to_string(),
        );
    }
    if f.bios_given {
        return Ok(Vec::new());
    }
    match f.places.iter().find(|p| exists(p)) {
        Some(p) => Ok(vec!["-bios".to_string(), p.display().to_string()]),
        None => Err(format!(
            "/dev/kvm here comes from kvm_pvm (PVM), where SeaBIOS resets the guest (and can \
             leave a host WARNING), and podvm finds no qboot.rom in {}: set {QBOOT} to a qboot \
             image (the package qemu-system-data has one), or PODVM_MACHINE_ACCEL=tcg \
             (TODO/machine.md T-2112)",
            f.places
                .iter()
                .map(|p| p.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// [`firmware`] of a run on this host.
pub fn of_run(
    accel: Accel,
    qemu: &Path,
    pinned_kernel: bool,
    qemu_args: &[String],
) -> Result<Vec<String>, String> {
    let kvm = podvm_probe::kvm::backend();
    let places = candidates(
        std::env::var_os(QBOOT).map(PathBuf::from),
        std::env::var_os("PODVM_QEMU_SHARE").map(PathBuf::from),
        qemu,
    );
    firmware(
        &Facts {
            accel,
            kvm,
            pinned_kernel,
            bios_given: qemu_args.iter().any(|a| a == "-bios"),
            places: &places,
        },
        |p| p.is_file(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One table: the accelerator, the backend of `/dev/kvm`, the kernel,
    /// the caller's `-bios` and whether a qboot exists; the line or the
    /// refusal. A PVM guest never boots with no firmware choice (SeaBIOS).
    #[test]
    fn a_pvm_guest_boots_qboot_or_refuses_by_name() {
        let hw = Backend::Hardware("kvm_intel");
        let pvm = Backend::Pvm;
        let q = PathBuf::from("/q/qboot.rom");
        // (accel, kvm, pinned, bios_given, qboot exists, want)
        type Case = (
            Accel,
            Backend,
            bool,
            bool,
            bool,
            Result<&'static str, &'static str>,
        );
        let cases: &[Case] = &[
            (Accel::Tcg, pvm, true, false, false, Ok("")),
            (Accel::Kvm, hw, true, false, false, Ok("")),
            (Accel::Kvm, Backend::Unknown, true, false, false, Ok("")),
            (
                Accel::Kvm,
                pvm,
                false,
                false,
                true,
                Ok("-bios /q/qboot.rom"),
            ),
            (Accel::Kvm, pvm, false, true, false, Ok("")),
            (
                Accel::Kvm,
                pvm,
                true,
                false,
                true,
                Err("PODVM_MACHINE_KERNEL"),
            ),
            (
                Accel::Kvm,
                pvm,
                true,
                true,
                true,
                Err("not a PVM guest kernel"),
            ),
            (Accel::Kvm, pvm, false, false, false, Err(QBOOT)),
        ];
        for (i, (accel, kvm, pinned, bios, has, want)) in cases.iter().enumerate() {
            let places = vec![PathBuf::from("/none/qboot.rom"), q.clone()];
            let f = Facts {
                accel: *accel,
                kvm: *kvm,
                pinned_kernel: *pinned,
                bios_given: *bios,
                places: &places,
            };
            let got = firmware(&f, |p| *has && p == q.as_path());
            match (want, got) {
                (Ok(w), Ok(v)) => assert_eq!(v.join(" "), *w, "case {i}"),
                (Err(w), Err(e)) => {
                    assert!(e.contains(w) && e.contains("T-2112"), "case {i}: {e}");
                    if !*has && !*pinned {
                        assert!(e.contains("/none/qboot.rom"), "case {i}: {e}");
                    }
                }
                (w, g) => panic!("case {i}: want {w:?}, got {g:?}"),
            }
        }
    }

    /// The variable comes first, then the share directory, then the data
    /// beside the emulator, then the distribution.
    #[test]
    fn the_qboot_places_keep_their_order() {
        let v = candidates(
            Some(PathBuf::from("/v.rom")),
            Some(PathBuf::from("/s")),
            Path::new("/store/bin/qemu-system-x86_64"),
        );
        let v: Vec<String> = v.iter().map(|p| p.display().to_string()).collect();
        assert_eq!(
            v,
            [
                "/v.rom",
                "/s/qboot.rom",
                "/store/bin/../share/qemu/qboot.rom",
                "/usr/share/qemu/qboot.rom",
                "/usr/local/share/qemu/qboot.rom"
            ]
        );
    }
}
