//! TODO/machine.md T-2284: the emulator of a guest, by the one rule of
//! [`crate::qemu_choice`].

use std::path::{Path, PathBuf};

use super::arch::Arch;

/// The emulator of a guest of `arch` and its version, where podvm knows
/// it, by the one rule of [`crate::qemu_choice`] (T-2284): for x86_64
/// `PODVM_QEMU`, the store copy, then PATH (T-1875); for each other
/// architecture the static store copy of `store_root`
/// ([`super::qemu_store`], T-2121), then the one on PATH where its
/// version is at least the minimum of the row. A PATH choice prints one
/// line.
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
    // PATH counts where its version meets the row; an arm64 emulator that
    // is older runs with a CPU line for its version ([`cpu_for_version`]).
    let usable = on_path.clone().filter(|(_, v)| {
        s.min_qemu == (0, 0) || arch == Arch::Arm64 || v.is_some_and(|v| v >= s.min_qemu)
    });
    let mut why = String::new();
    let chosen = crate::qemu_choice::pick(
        None,
        || super::qemu_store::ensure(store_root, verb, s).inspect_err(|e| why = e.clone()),
        usable.as_ref().map(|(p, _)| p.clone()),
    );
    match chosen {
        Ok(c) => {
            if let Some(line) = c.notice(verb, &why) {
                eprintln!("{line}");
            }
            let v = super::qemu_store::version_of(&c.program);
            Ok((c.program, v))
        }
        Err(e) => match on_path {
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
