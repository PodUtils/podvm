//! TODO/machine.md T-2126. The emulator of a foreign image: qemu-user, r64m
//! or arm64emu-user, and the choice between them.
//!
//! * qemu-user serves each row of `binfmt::arch`, through a registration of
//!   binfmt_misc (the host's, or one in a user namespace) or the emulate
//!   tier (syscall user dispatch).
//! * r64m serves an amd64 image on an arm64 host, through the same
//!   registration as qemu-user. It is the default there where podvm finds
//!   it on `PATH` (experiment 511: 2.42 times as fast as qemu-x86_64). It finds that the kernel started it by the
//!   name of its file, `r64m-binfmt` ([`R64M_BINFMT`]), so podvm registers a
//!   link of that name to it.
//! * arm64emu-user (`arm64chroot`) serves an arm64 image on an x86_64 host.
//!   It runs the root of the image itself, with no namespace, no chroot and
//!   no syscall user dispatch: the one emulator for a host that denies all
//!   three.
//!
//! The table of the architectures is `binfmt::arch` of `pod-enter`; the
//! rows of the other emulators wait on podcrates (T-2126, the COORD draft
//! of the lead). podvm finds each program on `PATH`: the pins of the
//! release of podos are not in `pod-services` yet.

/// The variable that names the emulator of a foreign image.
pub const VAR: &str = "PODVM_EMULATOR";

/// The program of arm64emu-user.
pub const ARM64CHROOT: &str = "arm64chroot";

/// The program of r64m.
pub const R64M: &str = "r64m";

/// The name of the link that podvm registers for r64m: r64m reads its own
/// name to know that the kernel started it (`src/main.rs` of r64m
/// 0.2.0-alpha.1).
pub const R64M_BINFMT: &str = "r64m-binfmt";

/// One emulator of a foreign image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Emulator {
    Qemu,
    R64m,
    Arm64emu,
}

impl Emulator {
    /// The word of [`VAR`] and of the lines of podvm.
    pub fn word(self) -> &'static str {
        match self {
            Emulator::Qemu => "qemu",
            Emulator::R64m => "r64m",
            Emulator::Arm64emu => "arm64emu-user",
        }
    }

    /// Does it serve an image of the OCI architecture `guest` on a host
    /// of `host` (`std::env::consts::ARCH`)?
    pub fn serves(self, host: &str, guest: &str) -> bool {
        match self {
            Emulator::Qemu => podvm_enter::binfmt::by_name(guest).is_some(),
            Emulator::R64m => host == "aarch64" && guest == "amd64",
            Emulator::Arm64emu => host == "x86_64" && guest == "arm64",
        }
    }

    /// True for an emulator that a binfmt_misc registration or the emulate
    /// tier serves; false for one that runs the root itself.
    pub fn registers(self) -> bool {
        self != Emulator::Arm64emu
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
        let prog = match e {
            Emulator::Qemu => "qemu-user",
            Emulator::R64m => R64M,
            Emulator::Arm64emu => ARM64CHROOT,
        };
        return Err(format!(
            "{VAR}={w}: no static {prog} of this host is on PATH"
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

/// The link `<store>/emulators/r64m-binfmt` to `r64m`, which the
/// registration names. A link of another target is replaced through a
/// name of its own and a rename, so a second run never sees half a link.
pub fn r64m_link(
    store_root: &std::path::Path,
    r64m: &std::path::Path,
) -> Result<std::path::PathBuf, String> {
    let dir = store_root.join("emulators");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let link = dir.join(R64M_BINFMT);
    if std::fs::read_link(&link).is_ok_and(|t| t == r64m) {
        return Ok(link);
    }
    let tmp = dir.join(format!(
        ".{R64M_BINFMT}.{}",
        crate::machine::guest::init::nonce()?
    ));
    std::os::unix::fs::symlink(r64m, &tmp).map_err(|e| format!("{}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, &link).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        format!("{}: {e}", link.display())
    })?;
    Ok(link)
}

#[cfg(test)]
mod tests;
