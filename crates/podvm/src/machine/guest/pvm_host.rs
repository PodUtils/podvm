//! TODO/machine.md T-2112: `--podvm-tier=pvm`, a guest of TCG whose kernel
//! is a PVM host kernel, so that the payload gets a `/dev/kvm` of
//! `kvm_pvm` on a host with no `/dev/kvm` and no root.
//!
//! The guest boots under QEMU TCG with `-cpu max`, loads `kvm_pvm` and the
//! modules that `modules.dep` names before it (`irqbypass`, `kvm`), checks
//! that `/dev/kvm` makes a VM (the leg of `pod-hostprobe`, as on the host)
//! and that `/sys/module/kvm_pvm` is there, prints a marker with the nonce
//! of the run, and then runs the payload. A guest
//! that does not print the marker never runs the payload with exit 0.
//!
//! ⛔ The grade of the run is `emulated_vm`: the emulator process is the
//! boundary between the payload and the host, as on each run of the
//! machine tier under TCG. The `/dev/kvm` of the guest is a capability of
//! the payload, not its boundary. A guest that the payload starts on that
//! node is a PVM guest (`pvm_vm`), and its boundary is `kvm_pvm`, which is
//! fit for trusted code only (`docs/limits.md`, PodUtils/podvm#715).
//!
//! The kernel and its modules come from [`KERNEL_VAR`] and [`MODULES_VAR`]
//! (the `linux-image-*-podos-pvm` package of a PodUtils/podos kernels
//! release, unpacked), or from the image (`/boot/vmlinuz-RELEASE` and
//! `/lib/modules/RELEASE`). podvm fetches neither.
//!
//! This is not `machine/guest/pvm.rs`: that module boots a PVM guest
//! kernel on a host whose own `/dev/kvm` comes from `kvm_pvm` (T-2122).

use std::cell::Cell;
use std::path::{Path, PathBuf};

use podvm_image::error::EXIT_RUNTIME_ERROR;
use podvm_probe::pvm_host::Route;
use podvm_windows::plan::Accel;

use super::kernel::Assets;
use super::kernel_image::{self, Drivers, Group};

pub use podvm_probe::pvm_host::{KERNEL_VAR, MODULES_VAR, REFUSAL};

/// The internal verb that loads the modules in the guest.
pub const VERB: &str = "guest-pvm";
/// The prefix of the marker that the guest prints after `/dev/kvm` opened.
pub const MARKER: &str = "PODVM-PVM-";
/// The file of the run archive that tells `guest-net` to load no module of
/// the pinned kernel: this guest boots another kernel.
pub const MARK: &str = "/podvm/pvm";
/// The file of the error of the loader in the guest.
const ERR: &str = "/podvm/pvm.err";
/// The words that the rung adds to the kernel command line. TCG gives
/// `la57`, and a PVM host kernel has no 5-level paging (`no5lvl`).
/// `kvm_pvm` does not load where page-table isolation is on, and the
/// podos kernel has it built in (`pti=off`, PodUtils/podos
/// `kernels/linux/PVM-SECURITY.md`). The payload is root in the guest, so
/// the isolation of the guest kernel from guest user space guards no
/// boundary of the payload.
pub const CMDLINE: [&str; 2] = ["no5lvl", "pti=off"];
/// The drivers of the rung: `modules.dep` adds what they need.
pub const GROUP: Group = Group {
    what: "the /dev/kvm of kvm_pvm (the pvm tier)",
    need: &["kvm", "kvm_pvm"],
    optional: &[],
};
/// The modules that the rung loads. A `modules.dep` that names another
/// module before `kvm_pvm` is refused by name, not loaded blind.
const NAMES: [&str; 3] = ["irqbypass", "kvm", "kvm_pvm"];
/// The bound of a text file of a modules tree.
const MAX_TEXT: u64 = 16 << 20;

thread_local! {
    /// True where the guest of this run printed its marker ([`marker`]).
    static SEEN: Cell<bool> = const { Cell::new(false) };
}

/// The accelerator of the rung: TCG only. A host KVM would make this a
/// nested guest of another kind and hide whether `kvm_pvm` works.
pub fn accel(want: Option<&str>) -> Result<Accel, String> {
    match want {
        None | Some("tcg") => Ok(Accel::Tcg),
        Some("kvm") => Err(
            "PODVM_MACHINE_ACCEL=kvm asks for KVM, and --podvm-tier=pvm runs TCG only: the \
             rung is for a host with no usable /dev/kvm"
                .to_string(),
        ),
        Some(other) => Err(format!(
            "PODVM_MACHINE_ACCEL={other}: the values are kvm and tcg"
        )),
    }
}

/// The kernel and the modules of the run `r`, in their load order, with
/// the refusals of what the rung cannot hold.
pub fn assets(r: &super::Request) -> Result<Assets, String> {
    let why = if r.arch != super::arch::Arch::Amd64 {
        Some("the PVM host kernel is x86_64, and the image is not linux/amd64")
    } else if r.engine {
        Some("--podvm-engine loads modules of the pinned kernel")
    } else if r.disk.is_some() {
        Some("--storage-opt size= needs the disk modules of the pinned kernel")
    } else if std::env::var(super::disk::ROOT_VAR).as_deref() == Ok("disk") {
        Some("PODVM_MACHINE_ROOT=disk needs the disk modules of the pinned kernel")
    } else if std::env::var_os("PODVM_MACHINE_KERNEL").is_some() {
        Some("PODVM_MACHINE_KERNEL names a kernel of the machine tier; unset it")
    } else {
        None
    };
    if let Some(why) = why {
        return Err(format!(
            "the pvm tier refuses: {why} (TODO/machine.md T-2112)"
        ));
    }
    let (kernel, load) = match podvm_probe::pvm_host::route() {
        Route::Ready { kernel, tree } => {
            if std::env::var_os(kernel_image::VAR).is_some() {
                return Err(format!(
                    "{KERNEL_VAR} names the kernel of the pvm tier, and {} names a kernel of \
                     the image: set one",
                    kernel_image::VAR
                ));
            }
            caller(r.store_root, &kernel, &tree)?
        }
        Route::Incomplete(why) => return Err(format!("{why}; {REFUSAL}")),
        Route::Unset => image(r.rootfs)?,
    };
    let modules = known(load)?;
    Ok(Assets {
        kernel,
        modules,
        volume_modules: Vec::new(),
        known: super::drivers::Known::Modules,
    })
}

/// The modules of a plan as the names that the rung loads, in their
/// order; a module that the rung does not know is refused by name.
pub(super) fn known(load: Vec<(String, PathBuf)>) -> Result<Vec<(&'static str, PathBuf)>, String> {
    let mut out = Vec::new();
    for (n, p) in load {
        let name = NAMES.iter().find(|m| **m == n).ok_or_else(|| {
            format!(
                "modules.dep makes {n} a module that kvm_pvm needs, and the pvm tier loads \
                 {} only (TODO/machine.md T-2112)",
                NAMES.join(", ")
            )
        })?;
        out.push((*name, p));
    }
    Ok(out)
}

/// The route of the variables: the kernel and the plan of the modules of
/// the tree, each file checked against the record of its first use.
pub(super) fn caller(
    store: &Path,
    kernel: &Path,
    tree: &Path,
) -> Result<(PathBuf, Vec<(String, PathBuf)>), String> {
    kernel_image::check_bzimage(kernel).map_err(|e| format!("{KERNEL_VAR}: {e}"))?;
    crate::assets::verify(store, "pvm-kernel", kernel, None)
        .map_err(|e| format!("{KERNEL_VAR}: {e}"))?;
    let release = tree
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| format!("{MODULES_VAR}: {} has no release name", tree.display()))?;
    let text = |p: PathBuf| -> Result<Option<String>, String> {
        if !p.is_file() {
            return Ok(None);
        }
        let b = kernel_image::read_bounded(&p, MAX_TEXT)?;
        String::from_utf8(b)
            .map(Some)
            .map_err(|_| format!("{}: not UTF-8", p.display()))
    };
    let dep = text(tree.join("modules.dep"))?.unwrap_or_default();
    let builtin = text(tree.join("modules.builtin"))?.unwrap_or_default();
    let config = match text(tree.join("config"))? {
        Some(c) => Some(c),
        None => text(tree.join(format!("../../../boot/config-{release}")))?,
    };
    let d = Drivers::parse(release, &dep, &builtin, config.as_deref())
        .map_err(|e| format!("{MODULES_VAR}: {e}"))?;
    if let Some(why) = d.base() {
        return Err(format!("{KERNEL_VAR}: the kernel {release}: {why}"));
    }
    let mut load = Vec::new();
    for (n, rel) in d.plan(&[&GROUP])? {
        let p = tree.join(&rel);
        if !p.is_file() {
            return Err(format!(
                "{MODULES_VAR}: modules.dep of {release} names {rel}, and {} has no such file",
                tree.display()
            ));
        }
        crate::assets::verify(store, &format!("pvm-module-{n}"), &p, None)
            .map_err(|e| format!("{MODULES_VAR}: {e}"))?;
        load.push((n, p));
    }
    Ok((kernel.to_path_buf(), load))
}

/// The route of the image: the one kernel of the image whose modules have
/// `kvm_pvm`, or the release that `PODVM_MACHINE_IMAGE_KERNEL` names.
pub(super) fn image(rootfs: &Path) -> Result<(PathBuf, Vec<(String, PathBuf)>), String> {
    let var = match std::env::var_os(kernel_image::VAR) {
        None => None,
        Some(v) => Some(
            v.into_string()
                .map_err(|_| format!("{} is not UTF-8", kernel_image::VAR))?,
        ),
    };
    image_with(rootfs, var.as_deref())
}

/// [`image`] with the value of `PODVM_MACHINE_IMAGE_KERNEL`.
pub(super) fn image_with(
    rootfs: &Path,
    var: Option<&str>,
) -> Result<(PathBuf, Vec<(String, PathBuf)>), String> {
    let want = kernel_image::wanted(var, false)?.unwrap_or(kernel_image::Want::One);
    let have: Vec<String> = kernel_image::releases(rootfs)
        .into_iter()
        .filter(|r| kernel_image::drivers(rootfs, r).is_ok_and(|(d, _)| d.plan(&[&GROUP]).is_ok()))
        .collect();
    if have.is_empty() {
        return Err(format!("the image has no kernel with kvm_pvm; {REFUSAL}"));
    }
    let release = kernel_image::pick(&want, &have)?;
    let (kernel, own) = kernel_image::own(rootfs, &release, &[&GROUP])?;
    Ok((kernel, own.load))
}

/// The emulator line of the rung, changed in place: the standard machine
/// (the PVM host kernel reads its ACPI tables), TCG, `-cpu max` and
/// [`CMDLINE`]. Err where a flag is not in the line.
pub fn adjust_argv(argv: &mut [String]) -> Result<(), String> {
    let slot = |flag: &str| -> Result<usize, String> {
        argv.iter()
            .position(|a| a == flag)
            .map(|i| i + 1)
            .filter(|i| *i < argv.len())
            .ok_or_else(|| format!("the emulator line has no value of {flag}"))
    };
    let (m, a, c, k) = (
        slot("-M")?,
        slot("-accel")?,
        slot("-cpu")?,
        slot("-append")?,
    );
    argv[m] = "pc".to_string();
    argv[a] = Accel::Tcg.line();
    argv[c] = "max".to_string();
    for w in CMDLINE {
        if !argv[k].split_whitespace().any(|x| x == w) {
            argv[k].push(' ');
            argv[k].push_str(w);
        }
    }
    Ok(())
}

/// The init with the loader: before the ready marker, `podvm guest-pvm`
/// loads `names` in their order and prints the marker; where it fails,
/// the init ends with 125 and its error on stderr. Err where the init has
/// no ready marker to put the loader before.
pub fn with_loader(script: String, names: &[&str], nonce: &str) -> Result<String, String> {
    let words: Vec<String> = names.iter().map(|n| super::init::sh_quote(n)).collect();
    let fail = super::init::early_exit_with(
        nonce,
        "--podvm-tier=pvm: the PVM modules did not load, or /dev/kvm is not of kvm_pvm",
        Some(ERR),
    );
    let block = format!(
        "/podvm/podvm {VERB} {nonce} {} 2>{ERR} || {{ {fail}; exit 125; }}\n",
        words.join(" ")
    );
    let at = script
        .find(&format!("\necho PODVM-READY-{nonce}\n"))
        .ok_or("the init of the guest has no ready marker for the PVM loader")?;
    let mut s = script;
    s.insert_str(at + 1, &block);
    Ok(s)
}

/// Forget the marker of an earlier boot of this run.
pub fn reset() {
    SEEN.with(|s| s.set(false));
}

/// True where `line` is the marker of the run `nonce`, which [`report`]
/// then reads. Only a line before the ready marker reaches this check, so
/// the payload cannot print it.
pub fn marker(nonce: &str, line: &str) -> bool {
    let seen = is_marker(nonce, line);
    if seen {
        SEEN.with(|s| s.set(true));
    }
    seen
}

/// True where `line` is the marker of `nonce`: it names the node, the VM
/// that the node made, and the module.
pub fn is_marker(nonce: &str, line: &str) -> bool {
    let Some(rest) = line.trim_end().strip_prefix(&format!("{MARKER}{nonce} ")) else {
        return false;
    };
    let words: Vec<&str> = rest.split_whitespace().collect();
    words == ["kvm=/dev/kvm", "vm=made", "module=kvm_pvm"]
}

/// After the boot: note the `/dev/kvm` of the guest for `--report`, and
/// say it under `--verbose`. A guest that gave no marker never gives exit
/// 0: the rung did not do what the flag asked.
pub fn report(r: &super::Request, code: &mut i32) {
    if SEEN.with(Cell::take) {
        crate::run::report::note_vm(crate::run::report::Vm {
            accel: "tcg",
            kvm_backend: None,
            grade: podvm_probe::kvm::grade(false, podvm_probe::kvm::Backend::Pvm),
            guest_kvm: Some("kvm_pvm"),
            nic: r.nic(),
        });
        if r.loud {
            eprintln!(
                "podvm {}: pvm tier: the guest has /dev/kvm of kvm_pvm, which made a VM; the run \
                 is a guest of TCG (grade emulated_vm), and a guest on that node is pvm_vm \
                 (TODO/machine.md T-2112)",
                r.verb
            );
        }
    } else {
        eprintln!(
            "podvm {}: pvm tier: the guest printed no marker of /dev/kvm of kvm_pvm \
             (TODO/machine.md T-2112)",
            r.verb
        );
        if *code == 0 {
            *code = EXIT_RUNTIME_ERROR;
        }
    }
}

/// `podvm guest-pvm NONCE NAME...`, in the guest: load each module in its
/// order, check `/dev/kvm` and `/sys/module/kvm_pvm`, print the marker.
pub fn guest_main(args: &[String]) -> i32 {
    let Some((nonce, names)) = args.split_first().filter(|(_, n)| !n.is_empty()) else {
        eprintln!("podvm {VERB}: usage: podvm {VERB} NONCE MODULE...");
        return EXIT_RUNTIME_ERROR;
    };
    for n in names {
        if let Err(e) = super::net::load(n) {
            eprintln!("podvm {VERB}: {e}");
            return EXIT_RUNTIME_ERROR;
        }
    }
    if !crate::machine::ssh::kvm_opens() {
        eprintln!("podvm {VERB}: /dev/kvm does not open, or makes no VM, after the modules loaded");
        return EXIT_RUNTIME_ERROR;
    }
    if !Path::new("/sys/module/kvm_pvm").is_dir() {
        eprintln!("podvm {VERB}: /dev/kvm opened, and /sys/module/kvm_pvm is not there");
        return EXIT_RUNTIME_ERROR;
    }
    println!("{MARKER}{nonce} kvm=/dev/kvm vm=made module=kvm_pvm");
    0
}

#[cfg(test)]
#[path = "pvm_host_tests.rs"]
mod tests;
