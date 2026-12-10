//! TODO/machine.md T-2126. The emulator of a foreign image: qemu-user, r64m
//! or arm64emu-user, and the choice between them.
//!
//! * qemu-user serves each row of `binfmt::arch`, through a registration of
//!   binfmt_misc (the host's, or one in a user namespace) or the emulate
//!   tier (syscall user dispatch).
//! * r64m serves an amd64 image on an arm64 host, through the same
//!   registration as qemu-user. It is the default there where podvm has it
//!   (experiment 511: 2.42 times as fast as qemu-x86_64). It finds that the
//!   kernel started it by the name of its file, `r64m-binfmt` (the
//!   `argv0_name` of its row), so podvm registers a link of that name to it.
//! * arm64emu-user (`arm64chroot`) serves an arm64, arm or 386 image on an
//!   x86_64 host. It runs the root of the image itself, with no namespace,
//!   no chroot and no syscall user dispatch: the one emulator for a host
//!   that denies all three.
//!
//! The emulators of each architecture, their hosts and their kinds are the
//! rows of `binfmt::arch` of `pod-enter` (`Arch::emulators`, podcrates
//! `v0.91.0`, PodUtils/podvm#768); podvm keeps only the choice. podvm finds
//! each program on `PATH`, else the static one of the release of podos that
//! the service [`SERVICE`] of `pod-services` pins by SHA-256 (podcrates
//! `v0.91.0`, PodUtils/podvm#767), fetched once into the store.

use podvm_enter::binfmt::arch::{EmuKind, ARCHES};

/// The variable that names the emulator of a foreign image.
pub const VAR: &str = "PODVM_EMULATOR";

/// The service of `pod-services` that pins r64m and arm64emu-user.
pub const SERVICE: &pod_services::Service = &pod_services::id::PODOS_EMULATORS;

/// One emulator of a foreign image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emulator {
    Qemu,
    R64m,
    Arm64emu,
}

impl Emulator {
    /// The word of [`VAR`] and of the lines of podvm: the name of the
    /// emulator in `binfmt::arch`.
    pub fn word(self) -> &'static str {
        match self {
            Emulator::Qemu => "qemu",
            Emulator::R64m => "r64m",
            Emulator::Arm64emu => "arm64emu-user",
        }
    }

    /// The name of the emulator in the rows of `binfmt::arch`.
    fn row_name(self) -> &'static str {
        match self {
            Emulator::Qemu => "qemu-user",
            e => e.word(),
        }
    }

    /// The entry of the emulator in the row of the OCI architecture
    /// `guest`, if the row lists it.
    fn of_row(self, guest: &str) -> Option<&'static podvm_enter::binfmt::Emulator> {
        let row = podvm_enter::binfmt::by_name(guest)?;
        row.emulators.iter().find(|e| e.name == self.row_name())
    }

    /// The first entry of the emulator in the rows of `binfmt::arch`.
    fn any_row(self) -> Option<&'static podvm_enter::binfmt::Emulator> {
        ARCHES
            .iter()
            .flat_map(|a| a.emulators.iter())
            .find(|e| e.name == self.row_name())
    }

    /// The file name of its program: `r64m`, `arm64chroot`. qemu-user has
    /// one program for each row (`qemu-NAME`).
    pub fn program(self) -> Option<&'static str> {
        (self != Emulator::Qemu)
            .then(|| self.any_row().map(|e| e.program))
            .flatten()
    }

    /// Does it serve an image of the OCI architecture `guest` on a host
    /// of `host` (`std::env::consts::ARCH`)?
    pub fn serves(self, host: &str, guest: &str) -> bool {
        self.of_row(guest).is_some_and(|e| e.runs_on(host))
    }

    /// True for an emulator that a binfmt_misc registration or the emulate
    /// tier serves; false for one that runs the root itself.
    pub fn registers(self) -> bool {
        self.any_row().is_none_or(|e| e.registers())
    }

    /// The file name that its registration must have, where the emulator
    /// reads its own `argv[0]`: `r64m-binfmt`.
    pub fn argv0_name(self) -> Option<&'static str> {
        match self.any_row()?.kind {
            EmuKind::Binfmt { argv0_name } => argv0_name,
            EmuKind::OwnRoot => None,
        }
    }

    /// The endpoint of [`SERVICE`] for the emulator on a host of `host`:
    /// `arm64emu-user-amd64`. None for qemu-user, and for a host that the
    /// emulator does not run on.
    pub fn endpoint(self, host: &str) -> Option<String> {
        let e = self.any_row().filter(|_| self != Emulator::Qemu)?;
        let suffix = crate::assets::static_pkgs::host_suffix(host)?;
        e.runs_on(host).then(|| format!("{}-{suffix}", e.name))
    }
}

/// The value of [`VAR`]: `None` with no value. Err is the line of a value
/// that names no emulator.
pub fn want(value: Option<&str>) -> Result<Option<Emulator>, String> {
    match value {
        None | Some("") => Ok(None),
        Some("qemu") => Ok(Some(Emulator::Qemu)),
        Some("r64m") => Ok(Some(Emulator::R64m)),
        Some("arm64emu-user") => Ok(Some(Emulator::Arm64emu)),
        Some(v) => Err(format!(
            "{VAR} takes qemu, r64m or arm64emu-user, not {v:?}"
        )),
    }
}

/// What the host gives a foreign image.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Host {
    /// A registration of the host with flag F selects the image.
    pub host_fixed: bool,
    /// The kernel runs the image with no emulator (386 on amd64).
    pub compat: bool,
    /// podvm or pod-enter can register in a user namespace.
    pub userns: bool,
    /// Syscall user dispatch: the emulate tier.
    pub dispatch: bool,
}

/// Which emulator programs are there.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Have {
    pub qemu: bool,
    pub r64m: bool,
    pub arm64emu: bool,
}

impl Have {
    fn has(self, e: Emulator) -> bool {
        match e {
            Emulator::Qemu => self.qemu,
            Emulator::R64m => self.r64m,
            Emulator::Arm64emu => self.arm64emu,
        }
    }
}

/// The emulator of an image of `guest` on a host of `host`. With no
/// [`VAR`]:
///
/// * a registration of the host with flag F, or the kernel, serves it first
///   (`None`);
/// * r64m where it is there, serves the pair (amd64 on an arm64 host) and a
///   registration in a user namespace can run it: r64m built an x86_64
///   workload 2.42 times as fast as qemu-x86_64 on an arm64 runner
///   (experiment 511, `arm.yml` run 47461084560, medians 6030 against
///   14579 ms);
/// * qemu-user where a step can serve it;
/// * else arm64emu-user where it is there and serves the pair: qemu-user is
///   faster on the start of a process (experiment 505).
///
/// `None` leaves the steps of qemu-user to give their own refusal. With
/// [`VAR`], that emulator or a refusal that names the cause.
pub fn choose(
    (host, guest): (&str, &str),
    h: Host,
    have: Have,
    want: Option<Emulator>,
) -> Result<Option<Emulator>, String> {
    let Some(e) = want else {
        let first = h.host_fixed || h.compat;
        if !first && have.r64m && h.userns && Emulator::R64m.serves(host, guest) {
            return Ok(Some(Emulator::R64m));
        }
        let qemu = have.qemu && (h.userns || h.dispatch);
        let own = have.arm64emu && Emulator::Arm64emu.serves(host, guest);
        return Ok(if first || qemu || !own {
            None
        } else {
            Some(Emulator::Arm64emu)
        });
    };
    let w = e.word();
    if !e.serves(host, guest) {
        return Err(format!(
            "{VAR}={w}: {w} does not run {guest} programs on a {host} host"
        ));
    }
    if !have.has(e) {
        let prog = e.program().unwrap_or("qemu-user");
        return Err(format!(
            "{VAR}={w}: no static {prog} of this host is on PATH or in the store"
        ));
    }
    if e.registers() && !h.userns && !(e == Emulator::Qemu && h.dispatch) {
        let also = if e == Emulator::Qemu {
            " or syscall user dispatch"
        } else {
            ""
        };
        return Err(format!(
            "{VAR}={w}: {w} runs through a binfmt_misc registration in a user namespace{also}, \
             and this host gives none"
        ));
    }
    Ok(Some(e))
}

/// The static program `name` of this machine on `path`: the first file of
/// that name, which is an ELF of this machine with no `PT_INTERP`. Err
/// names each place that was read.
pub fn find(name: &str, path: &str) -> Result<std::path::PathBuf, String> {
    let host = std::env::consts::ARCH;
    let machine = podvm_enter::binfmt::by_name(host).map(|a| a.machine);
    let mut tried = Vec::new();
    for dir in path.split(':').filter(|d| d.starts_with('/')) {
        let p = std::path::Path::new(dir).join(name);
        if !p.is_file() {
            continue;
        }
        let Some(s) = p.to_str() else {
            tried.push(format!("{}: the path is not UTF-8", p.display()));
            continue;
        };
        match podvm_enter::abi::Elf::read(s) {
            Ok(e) if Some(e.machine) != machine => tried.push(format!(
                "{s}: ELF machine {} is not this {host} host's",
                e.machine
            )),
            Ok(e) if e.interp.is_some() => tried.push(format!(
                "{s}: a dynamic program (PT_INTERP), and podvm runs a static one only"
            )),
            Ok(_) => return Ok(p),
            Err(why) => tried.push(why.to_string()),
        }
    }
    if tried.is_empty() {
        tried.push(format!("no {name} on PATH"));
    }
    Err(tried.join("; "))
}

/// The static program of `e` (r64m, arm64emu-user) for this machine:
/// [`find`] on `path` first, else the pinned one of [`SERVICE`] in the
/// store at `store_root`: the copy that a fetch put there before, or, with
/// `fetch`, a copy that podvm fetches now and `verb` names. Err names each
/// place that was read.
pub fn program_for(
    e: Emulator,
    path: &str,
    store_root: &std::path::Path,
    (verb, fetch): (&str, bool),
) -> Result<std::path::PathBuf, String> {
    let name = e
        .program()
        .ok_or_else(|| format!("{} has no program of its own", e.word()))?;
    let on_path = match find(name, path) {
        Ok(p) => return Ok(p),
        Err(why) => why,
    };
    let host = std::env::consts::ARCH;
    let Some(ep) = e.endpoint(host) else {
        return Err(format!(
            "{on_path}; podos publishes no {name} for a {host} host"
        ));
    };
    let pinned = (SERVICE, ep.as_str(), e.word());
    let got = if fetch {
        let what = format!("the static {name}");
        crate::assets::static_pkgs::ensure(store_root, verb, pinned, &what)
    } else {
        crate::assets::static_pkgs::cached(store_root, pinned)
    };
    got.map_err(|why| format!("{on_path}; the pinned {name} of podos: {why}"))
}

/// The link `<store>/emulators/r64m-binfmt` to `r64m`, which the
/// registration names: the `argv0_name` of r64m in `binfmt::arch`. A link
/// of another target is replaced through a name of its own and a rename,
/// so a second run never sees half a link.
pub fn r64m_link(
    store_root: &std::path::Path,
    r64m: &std::path::Path,
) -> Result<std::path::PathBuf, String> {
    let name = Emulator::R64m
        .argv0_name()
        .ok_or("binfmt::arch gives r64m no file name of its registration")?;
    let dir = store_root.join("emulators");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let link = dir.join(name);
    if std::fs::read_link(&link).is_ok_and(|t| t == r64m) {
        return Ok(link);
    }
    let tmp = dir.join(format!(".{name}.{}", crate::machine::guest::init::nonce()?));
    std::os::unix::fs::symlink(r64m, &tmp).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &link).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("{}: {e}", link.display())
    })?;
    Ok(link)
}

#[cfg(test)]
mod tests;
