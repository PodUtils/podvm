//! TODO/machine.md T-1994, part 2 (PodUtils/podrunner#316 ask 2): a guest
//! of the machine tier boots the kernel of its image in place of the
//! pinned kernel.
//!
//! `PODVM_MACHINE_IMAGE_KERNEL=1` takes the one kernel of the image, and
//! `PODVM_MACHINE_IMAGE_KERNEL=RELEASE` takes the kernel of that release:
//! `/boot/vmlinuz-RELEASE`, or `/usr/lib/modules/RELEASE/vmlinuz` where an
//! image keeps it there. The initrd of the guest is podvm's own: podvm and
//! the modules that the run needs, out of `/lib/modules/RELEASE` of the
//! image, each with each module that its `modules.dep` names for it. A
//! name of `modules.builtin`, or `=y` in the config of the release, needs
//! no file. `podvm guest-root` loads them, mounts the root disk of the
//! image, and execs the init of the run or the init of the image, as on
//! the pinned kernel. A compressed module (`.ko.gz`, `.ko.xz`, `.ko.zst`)
//! is decompressed on the host, so the kernel needs no decompressor.
//!
//! The initrd of the image does not serve: the root of a guest is the
//! read-only disk of the image under an overlay that `guest-root` makes,
//! and an initrd of a distribution mounts `root=` itself and execs the
//! init with no unit of the run.
//!
//! A driver that the run needs and the kernel does not have is a refusal
//! by name before the boot (exit 125). A module that the kernel does not
//! load is one line of `guest-root` in the guest, and exit 125.

use std::path::{Path, PathBuf};

use pod_guest::modloop::{self, Have};

use super::kernel::Assets;
use super::pid1::resolve;

mod files;
pub(crate) use files::{check_bzimage, read_bounded};
pub use files::{initrd_file, pick, releases};
use files::{kernel_file, text};

/// The variable of the choice.
pub const VAR: &str = "PODVM_MACHINE_IMAGE_KERNEL";
/// The file that tells `guest-net` and `guest-9p` that `guest-root`
/// loaded each module of the run: they load no module of the pin.
pub const MARK: &str = "/podvm/modules/image-kernel";

/// The bytes of a module file of the image, decompressed by its suffix
/// on the host (`pod_guest::modloop::read_module`: `.ko`, `.ko.gz`,
/// `.ko.xz` or `.ko.zst`, at most 64 MiB each way).
pub fn read_module(p: &Path) -> Result<Vec<u8>, String> {
    modloop::read_module(p).map_err(|e| e.to_string())
}

/// Which kernel of the image the variable asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Want {
    /// `1`: the one kernel of the image.
    One,
    /// The kernel of a release.
    Release(String),
}

/// One part of a path, in printable ASCII.
fn is_release(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s != "."
        && s != ".."
        && s.bytes().all(|b| b.is_ascii_graphic() && b != b'/')
}

/// The value of [`VAR`]: none for the pinned kernel. `other_kernel`:
/// `PODVM_MACHINE_KERNEL` names a kernel too.
pub fn wanted(var: Option<&str>, other_kernel: bool) -> Result<Option<Want>, String> {
    let want = match var {
        None | Some("") | Some("0") => return Ok(None),
        Some("1") => Want::One,
        Some(r) if is_release(r) => Want::Release(r.to_string()),
        Some(r) => {
            return Err(format!(
                "{VAR}={r:?}: the values are 0, 1 and the release of a kernel of the image"
            ))
        }
    };
    if other_kernel {
        return Err(format!(
            "{VAR} and PODVM_MACHINE_KERNEL each name a kernel of the guest: set one"
        ));
    }
    Ok(Some(want))
}

/// One group of drivers that a run needs: its words for a refusal, the
/// names that must be there, and the names that load only where they are
/// modules.
pub struct Group {
    pub what: &'static str,
    pub need: &'static [&'static str],
    pub optional: &'static [&'static str],
}

/// The root disk of each guest of this route, and the sized disk. ext4
/// asks for the algorithm `crc32c` at its mount, and `modules.dep` does
/// not name it (`modules.softdep`), so `crc32c_generic` loads first where
/// it is a module (as on the pin, [`super::disk::MODULES`]).
pub const ROOT: Group = Group {
    what: "the root disk of the image",
    need: &["virtio_pci", "virtio_blk", "ext4", "overlay"],
    optional: &["crc32c_generic"],
};
/// The NIC of the guest.
pub const NET: Group = Group {
    what: "the network (--podvm-net none runs with no NIC)",
    need: &["virtio_net"],
    optional: &[],
};
/// A `-v` volume.
pub const NINE: Group = Group {
    what: "a -v volume (9p)",
    need: &["9pnet_virtio", "9p"],
    optional: &[],
};
/// `-t`, `run -d`, `--podvm-channel` and `--podvm-sealed`: a port of a
/// virtio console.
pub const CONSOLE: Group = Group {
    what: "-t, run -d, --podvm-channel and --podvm-sealed (a virtio console)",
    need: &["virtio_console"],
    optional: &[],
};

/// What podvm knows of the drivers of one release of the image: the
/// texts of its release as `pod_guest::modloop::Tree` reads them
/// (PodUtils/podvm#697).
pub struct Drivers {
    pub release: String,
    tree: modloop::Tree,
    /// `modules.builtin` has a line.
    listed: bool,
}

/// The words of a driver that the kernel does not have: its name and
/// what its config says.
fn words(name: &str, symbol: Option<&str>, config: Option<&str>) -> String {
    match (symbol, config) {
        (Some(s), Some("n")) => format!("{name} (CONFIG_{s} is not set)"),
        (Some(s), Some(v)) => format!("{name} (CONFIG_{s}={v})"),
        _ => name.to_string(),
    }
}

impl Drivers {
    /// The drivers of `release` from the text of its `modules.dep`, its
    /// `modules.builtin` and its config. A `modules.dep` that does not
    /// parse (a line with no colon, a second line of one module, a path
    /// that is not relative or that has `..`) is refused by its line.
    pub fn parse(
        release: &str,
        dep: &str,
        builtin: &str,
        config: Option<&str>,
    ) -> Result<Drivers, String> {
        let tree = modloop::Tree::parse(dep, Some(builtin), config)
            .map_err(|f| format!("the kernel {release}: {f}"))?;
        Ok(Drivers {
            release: release.to_string(),
            tree,
            listed: builtin.lines().any(|l| !l.trim().is_empty()),
        })
    }

    /// Why the kernel cannot run a guest of podvm at all, or `None`: the
    /// serial console of the markers and `devtmpfs` must be built in.
    /// With no config and no `modules.builtin`, only the boot can tell.
    pub fn base(&self) -> Option<String> {
        let mut no = Vec::new();
        // The tree gives a value of each symbol only where it has a config.
        let has_config = self.tree.config("DEVTMPFS").is_some();
        match self.tree.have("8250") {
            Have::Builtin => {}
            Have::Module(_) => no.push("8250 built in (it is a module)".to_string()),
            Have::Missing if !self.listed && !has_config => {}
            Have::Missing => {
                let symbol = modloop::symbol("8250");
                let config = symbol.and_then(|s| self.tree.config(s));
                no.push(format!("{} built in", words("8250", symbol, config)));
            }
        }
        for s in ["SERIAL_8250_CONSOLE", "DEVTMPFS", "BLK_DEV_INITRD"] {
            if let Some(v) = self.tree.config(s)
                && v != "y"
            {
                no.push(format!("CONFIG_{s}=y"));
            }
        }
        (!no.is_empty()).then(|| format!("the console of a guest of podvm needs {}", no.join(", ")))
    }

    /// The modules that `groups` need, each module that `modules.dep`
    /// names for them first, each once (`pod_guest::modloop::Tree::closure`,
    /// in the order of modprobe): `(name, path)`, the path under the
    /// directory of the release. Err names each missing driver with what
    /// needs it.
    pub fn plan(&self, groups: &[&Group]) -> Result<Vec<(String, String)>, String> {
        let mut wants = Vec::new();
        for g in groups {
            wants.extend(
                g.optional
                    .iter()
                    .map(|n| modloop::Want::optional(n, g.what)),
            );
            wants.extend(g.need.iter().map(|n| modloop::Want::need(n, g.what)));
        }
        let c = self
            .tree
            .closure(&wants)
            .map_err(|f| format!("modules.dep of {}: {f}", self.release))?;
        let mut no = Vec::new();
        for g in groups {
            let lack: Vec<String> = c
                .missing
                .iter()
                .filter(|m| m.by.iter().any(|b| b == g.what))
                .map(|m| words(&m.name, m.symbol.as_deref(), m.config.as_deref()))
                .collect();
            if !lack.is_empty() {
                no.push(format!("{} for {}", lack.join(" and "), g.what));
            }
        }
        if !no.is_empty() {
            return Err(format!(
                "the kernel {} of the image has no {}: not in its modules.dep, not in its \
                 modules.builtin",
                self.release,
                no.join("; no ")
            ));
        }
        let mut set = Vec::new();
        for modloop::Load { name: n, path: p } in c.load {
            // The names go into the line of `guest-root --load`.
            let plain = !n.is_empty() && n.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
            if !plain {
                return Err(format!(
                    "modules.dep of {} names {p:?} ({n:?}), which is not a plain module path",
                    self.release
                ));
            }
            set.push((n, p));
        }
        Ok(set)
    }
}

/// The kernel of the image for a run: its file, its release and each
/// module of `groups` with the file of each in the image, in their order.
pub struct Own {
    pub release: String,
    pub load: Vec<(String, PathBuf)>,
    /// The 9p modules are in `load` (the group [`NINE`]): a guest of a
    /// saved state can take a volume (TODO/machine.md T-1994).
    pub nine: bool,
}

/// The drivers of the kernel `release` of the image at `rootfs`, and the
/// directory of its modules in the image. TODO/machine.md T-1998: the
/// incus tier reads them too, so that the two tiers have one search.
pub fn drivers(rootfs: &Path, release: &str) -> Result<(Drivers, String), String> {
    let dirs = [
        format!("/lib/modules/{release}"),
        format!("/usr/lib/modules/{release}"),
    ];
    let dir = dirs
        .iter()
        .find(|d| resolve(rootfs, &format!("{d}/modules.dep")).is_some_and(|p| p.is_file()))
        .ok_or_else(|| {
            format!(
                "the image has no /lib/modules/{release}/modules.dep: the modules of its kernel \
                 need one (depmod {release} in the image)"
            )
        })?;
    let dep = text(rootfs, &[format!("{dir}/modules.dep")])?.unwrap_or_default();
    let builtin = text(rootfs, &[format!("{dir}/modules.builtin")])?.unwrap_or_default();
    let config = text(
        rootfs,
        &[format!("/boot/config-{release}"), format!("{dir}/config")],
    )?;
    let d = Drivers::parse(release, &dep, &builtin, config.as_deref())?;
    Ok((d, dir.clone()))
}

/// TODO/machine.md T-1998: the kernel of the image that [`VAR`] chooses
/// (the one kernel of the image where it is not set), its release, and
/// its file after the bzImage check.
pub fn chosen(rootfs: &Path) -> Result<(String, PathBuf), String> {
    let var = match std::env::var_os(VAR) {
        None => None,
        Some(v) => Some(v.into_string().map_err(|_| format!("{VAR} is not UTF-8"))?),
    };
    let want = wanted(var.as_deref(), false)?.unwrap_or(Want::One);
    let release = pick(&want, &releases(rootfs))?;
    let kernel = kernel_file(rootfs, &release)
        .ok_or_else(|| format!("the image has no kernel file of {release}"))?;
    check_bzimage(&kernel)?;
    Ok((release, kernel))
}

/// The kernel of `release` of the image at `rootfs`, for `groups`.
pub fn own(rootfs: &Path, release: &str, groups: &[&Group]) -> Result<(PathBuf, Own), String> {
    let kernel = kernel_file(rootfs, release)
        .ok_or_else(|| format!("the image has no kernel file of {release}"))?;
    check_bzimage(&kernel)?;
    let (d, dir) = drivers(rootfs, release)?;
    if let Some(why) = d.base() {
        return Err(format!("the kernel {release} of the image: {why}"));
    }
    let mut load = Vec::new();
    for (n, rel) in d.plan(groups)? {
        let p = resolve(rootfs, &format!("{dir}/{rel}"))
            .filter(|p| p.is_file())
            .ok_or_else(|| {
                format!("modules.dep of {release} names {rel}, and the image has no such file")
            })?;
        load.push((n, p));
    }
    Ok((
        kernel,
        Own {
            release: release.to_string(),
            load,
            nine: groups.iter().any(|g| std::ptr::eq(*g, &NINE)),
        },
    ))
}

/// The groups of drivers of the run `r`.
pub fn groups(r: &super::Request) -> Vec<&'static Group> {
    groups_with(r, false)
}

/// [`groups`], with [`NINE`] also for a run with no volume where `nine`
/// (the guest of a saved state, TODO/machine.md T-1994): in one order, so
/// that each run of one shape has one module list.
pub fn groups_with(r: &super::Request, nine: bool) -> Vec<&'static Group> {
    let mut g = vec![&ROOT];
    if !r.net_none {
        g.push(&NET);
    }
    if nine || !r.volumes.is_empty() {
        g.push(&NINE);
    }
    if r.tty || r.keeper.is_some() || r.channel.is_some() || r.sealed.is_some() {
        g.push(&CONSOLE);
    }
    g
}

/// Why the run `r` cannot boot the kernel of its image, before a look at
/// the image, or `None`.
pub fn refusal(r: &super::Request, root_var: Option<&str>) -> Option<String> {
    let why = if r.arch != super::arch::Arch::Amd64 {
        "a guest of linux/arm64 (TODO/machine.md T-1890)"
    } else if r.engine {
        "--podvm-engine, whose modules come from the pinned kernel (TODO/machine.md T-1780)"
    } else if root_var == Some("initramfs") {
        "PODVM_MACHINE_ROOT=initramfs: the kernel of the image boots on the root disk of the \
         image only"
    } else {
        return None;
    };
    Some(format!("{VAR} does not serve {why}"))
}

/// The kernel and the modules of the run `r`: those of [`super::arch::kernel`],
/// or, where [`VAR`] asks for it, the kernel of the image with no module of
/// the pin and the [`Own`] modules of the run.
pub fn of_run(r: &super::Request) -> Result<(Assets, Option<Own>), String> {
    let var = match std::env::var_os(VAR) {
        None => None,
        Some(v) => Some(v.into_string().map_err(|_| format!("{VAR} is not UTF-8"))?),
    };
    let other = std::env::var_os("PODVM_MACHINE_KERNEL").is_some();
    let Some(want) = wanted(var.as_deref(), other)? else {
        return Ok((
            super::arch::kernel(r.store_root, r.arch, r.verb, r.engine)?,
            None,
        ));
    };
    let root_var = std::env::var(super::disk::ROOT_VAR).ok();
    if let Some(why) = refusal(r, root_var.as_deref()) {
        return Err(why);
    }
    let release = pick(&want, &releases(r.rootfs)).map_err(|e| format!("{VAR}: {e}"))?;
    // TODO/machine.md T-1994: the guest of a saved state has its volume
    // devices from the save, so it loads the 9p modules also for a run with
    // no -v. A kernel with no 9p boots each run with no state.
    let init_image = r.env.iter().any(|e| e == crate::initns::MARK);
    let state = init_image && r.volumes.is_empty() && super::state::serves(r, true);
    let got = match state.then(|| own(r.rootfs, &release, &groups_with(r, true))) {
        Some(Ok(got)) => got,
        _ => own(r.rootfs, &release, &groups(r)).map_err(|e| format!("{VAR}: {e}"))?,
    };
    let (kernel, own) = got;
    let assets = Assets {
        kernel,
        modules: Vec::new(),
        volume_modules: Vec::new(),
        known: super::drivers::Known::Modules,
    };
    Ok((assets, Some(own)))
}

#[cfg(test)]
#[path = "kernel_image_tests.rs"]
mod tests;
