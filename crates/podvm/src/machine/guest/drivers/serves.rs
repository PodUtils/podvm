//! TODO/machine.md T-2269: what the kernel of a run serves, for the steps
//! of the host.

use super::super::arch::Arch;
use super::super::kernel::Assets;
use super::{Group, Known};

/// What the kernel of a run serves, for the steps of the host
/// (`super::guest_run`). `own`: the kernel of the image
/// ([`super::kernel_image`]) with its own modules.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Serves {
    /// Why a `-v` of a guest of the host architecture is a copy and not a
    /// 9p mount, or `None`.
    pub no_9p: Option<String>,
    /// Why the guest cannot hold the root disk or a sized disk, or `None`.
    pub no_disk: Option<String>,
    /// podvm goes into a guest of the host architecture also where no
    /// module file goes.
    pub podvm: bool,
    /// The drivers of the disk are built in: the disk loads no module.
    pub disk_built_in: bool,
    /// `--podvm-engine`: `Ok(true)` loads the engine modules of the Alpine
    /// pin, `Ok(false)` needs none (built in), `Err` refuses.
    pub engine: Result<bool, String>,
    /// The stderr of the guest goes over a virtio port ([`super::super::arch::err_port`]).
    pub virtio_err: bool,
    /// Why the guest has no virtio console (`-t`, `run -d`,
    /// `--podvm-channel`, `--podvm-sealed`), or `None`.
    pub no_console: Option<String>,
}

impl Serves {
    /// podvm goes into the guest of `arch` with no module file: the
    /// kernel builds its drivers in, and the guest is of the architecture
    /// of the host (T-1890).
    pub fn podvm_in(&self, arch: Arch) -> bool {
        self.podvm && arch == Arch::host()
    }

    /// The guest of a saved state has podvm and 9p (TODO/machine.md
    /// T-2008): the module set of the pin (`a`), a kernel of `arch` that
    /// builds them in, or the kernel of the image with 9p and systemd as PID
    /// 1 on its disk (`own_root`).
    pub fn holds_state(&self, a: &Assets, arch: Arch, own_root: bool) -> bool {
        (!a.volume_modules.is_empty() && !a.modules.is_empty())
            || (self.podvm_in(arch) && self.no_9p.is_none())
            || own_root
    }

    /// Why the run `r` cannot boot on this kernel before the pull of
    /// anything more: `--podvm-engine` that the kernel does not serve, and
    /// a port of a virtio console that it does not have. A line of stderr
    /// says where stderr of the guest goes with no virtio console, and
    /// that `PODVM_MACHINE_KERNEL_CONFIG` names no kernel of a variable.
    pub fn check(&self, r: &super::super::Request, known: &Known) -> Result<(), String> {
        if let (true, Err(e)) = (r.engine, &self.engine) {
            return Err(e.clone());
        }
        let say = |l: String| {
            eprintln!(
                "podvm {}: machine tier: {l} (TODO/machine.md T-2269)",
                r.verb
            )
        };
        if matches!(known, Known::Pin | Known::Modules)
            && std::env::var_os(super::CONFIG_VAR).is_some_and(|v| !v.is_empty())
        {
            say(format!(
                "{} is set, and no kernel variable names the kernel of this guest: podvm does \
                 not read it",
                super::CONFIG_VAR
            ));
        }
        let Some(why) = &self.no_console else {
            return Ok(());
        };
        let ask = [
            (r.tty, "-t"),
            (r.keeper.is_some(), "run -d"),
            (r.channel.is_some(), "--podvm-channel"),
            (r.sealed.is_some(), "--podvm-sealed"),
        ];
        if let Some((_, what)) = ask.iter().find(|(on, _)| *on) {
            return Err(format!(
                "{what} needs a virtio console in the guest, and {why} (TODO/machine.md T-2269)"
            ));
        }
        if !r.arch.spec().err_uart {
            say(format!(
                "a linux/{} guest sends stderr over a virtio port, and {why}: stderr of the \
                 guest goes to its console, mixed with the console of the kernel",
                r.arch.oci()
            ));
        }
        Ok(())
    }
}

/// [`Serves`] of the kernel of `a` for a guest of `arch`.
pub fn serves(a: &Assets, own: bool, arch: Arch) -> Serves {
    let modules = || {
        let none =
            |what: &str| format!("the kernel of this guest brings no {what} module of podvm");
        Serves {
            no_9p: (!own && a.volume_modules.is_empty()).then(|| none("9p")),
            no_disk: (!own && a.modules.is_empty()).then(|| none("ext4, virtio disk and overlay")),
            podvm: false,
            disk_built_in: false,
            engine: Ok(true),
            virtio_err: false,
            no_console: None,
        }
    };
    match &a.known {
        Known::Modules => modules(),
        Known::Pin => Serves {
            no_9p: None,
            no_disk: None,
            podvm: true,
            disk_built_in: true,
            engine: Err(format!(
                "--podvm-engine needs the Alpine kernel with its engine modules, and a linux/{} \
                 guest has only the podos kernel {} (TODO/machine.md T-1780, T-2197)",
                arch.oci(),
                arch.spec().podos
            )),
            virtio_err: super::super::arch::virtio_err_of_pin(arch, true),
            no_console: None,
        },
        Known::Config(s) => Serves {
            no_9p: s.lack(Group::Nine).map(str::to_string),
            no_disk: s.lack(Group::Root).map(str::to_string),
            podvm: true,
            disk_built_in: s.lack(Group::Root).is_none(),
            engine: match s.lack(Group::Engine) {
                None => Ok(false),
                Some(why) => Err(format!("--podvm-engine: {why} (TODO/machine.md T-2269)")),
            },
            virtio_err: super::super::arch::virtio_err(
                arch,
                s.lack(Group::Console).is_none(),
                Some(&s.sha256),
            ),
            no_console: s.lack(Group::Console).map(str::to_string),
        },
        Known::Unknown { why, .. } => Serves {
            no_9p: Some(why.clone()),
            no_disk: Some(why.clone()),
            podvm: true,
            disk_built_in: false,
            engine: Err(format!(
                "--podvm-engine needs netfilter, the bridge and veth in the kernel, and {why} \
                 (TODO/machine.md T-2269)"
            )),
            virtio_err: false,
            // The guest says so: `guest-tty` names the absent console.
            no_console: None,
        },
    }
}
