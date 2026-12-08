//! TODO/machine.md T-2269 (PodUtils/podvm#782 part 1): which drivers a
//! guest kernel builds in, on the host and in the guest.
//!
//! On the host, a kernel that a variable names (`PODVM_MACHINE_KERNEL`,
//! `PODVM_MACHINE_KERNEL_<ARCH>`) has no pin. podvm reads its config:
//!
//! 1. the file of [`CONFIG_VAR`], where the caller sets it;
//! 2. else the podos manifest beside the kernel (`TARGET-artifact.json`,
//!    schema `podos-artifact-1`) whose file of the role `kernel` has the
//!    SHA-256 of the kernel file, and its file of the role `kconfig`,
//!    checked against the SHA-256 of the manifest;
//! 3. else podvm does not know the drivers ([`Known::Unknown`]), with the
//!    true cause.
//!
//! `pod_guest::modloop::Tree` reads the config, as for the kernel of an
//! image ([`super::kernel_image`]). A driver is built in where its symbol
//! is `y`. A driver of `=m` is not there: podvm has no module file of
//! such a kernel. A config that does not match its manifest is refused,
//! not trusted. A wrong config only changes what podvm tries: each step of
//! the guest probes its drivers again ([`to_load`]).
//!
//! In the guest, `guest-9p` and `guest-net` read `/proc/filesystems` and
//! `/sys/bus/virtio/drivers` first, and load a module of `/podvm/modules`
//! only for a driver that is not there ([`missing`]).

use std::io::Read;
use std::path::Path;

use pod_guest::modloop::{Tree, Want};

use super::arch::Arch;
use super::kernel::Assets;

/// The variable that names the config of the kernel of a kernel variable.
pub const CONFIG_VAR: &str = "PODVM_MACHINE_KERNEL_CONFIG";
/// The longest kernel file that podvm hashes (as `kernel_image`).
const MAX_KERNEL: u64 = 256 << 20;
/// The longest config; a config of podos has some 160 KB.
const MAX_CONFIG: u64 = 4 << 20;
/// The most manifests of one directory that podvm reads.
const MAX_MANIFESTS: usize = 64;

/// What podvm knows of the drivers of the kernel of a guest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Known {
    /// The podos pin ([`super::kernel_podos`]): each driver of a guest is
    /// built in; the engine has no pinned modules for it.
    Pin,
    /// A kernel with its own module files (the Alpine pin, the kernel of
    /// the image, the pvm tier): the module lists of [`Assets`] decide.
    Modules,
    /// A kernel of a variable whose config podvm read.
    Config(Set),
    /// A kernel of a variable whose drivers podvm cannot read: the cause.
    Unknown(String),
}

/// A group of drivers of a step of a guest.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Group {
    Nine,
    Root,
    Net,
    Console,
    Engine,
}

/// The groups, in the order of [`Set`].
pub const GROUPS: [Group; 5] = [
    Group::Nine,
    Group::Root,
    Group::Net,
    Group::Console,
    Group::Engine,
];

/// What a container engine needs built in (iptables-nft): the netfilter
/// fragment of podos (`netfilter.config`) and overlayfs. The names are not
/// in `pod_guest::modloop::symbol`, so each has its symbol.
const ENGINE: &[(&str, &str)] = &[
    ("bridge", "BRIDGE"),
    ("br_netfilter", "BRIDGE_NETFILTER"),
    ("veth", "VETH"),
    ("overlay", "OVERLAY_FS"),
    ("nf_tables", "NF_TABLES"),
    ("nft_chain_nat", "NFT_NAT"),
    ("nft_masq", "NFT_MASQ"),
    ("nft_compat", "NFT_COMPAT"),
    ("xt_MASQUERADE", "NETFILTER_XT_TARGET_MASQUERADE"),
    ("xt_addrtype", "NETFILTER_XT_MATCH_ADDRTYPE"),
    ("xt_conntrack", "NETFILTER_XT_MATCH_CONNTRACK"),
];

impl Group {
    fn wants(self) -> Vec<Want> {
        use super::kernel_image as k;
        let g = match self {
            Group::Nine => &k::NINE,
            Group::Root => &k::ROOT,
            Group::Net => &k::NET,
            Group::Console => &k::CONSOLE,
            Group::Engine => {
                let by = "--podvm-engine";
                return ENGINE
                    .iter()
                    .map(|(n, s)| Want::need(n, by).with_symbol(s))
                    .collect();
            }
        };
        g.need.iter().map(|n| Want::need(n, g.what)).collect()
    }
}

/// The drivers of a config: for each group of [`GROUPS`], `None` where
/// each of its drivers is built in, else the words of what is not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Set {
    /// The SHA-256 of the kernel file (lower-case hex).
    pub sha256: String,
    /// The config file, for the lines.
    pub source: String,
    lack: [Option<String>; 5],
}

impl Set {
    /// The drivers of the config text `config` (of the file `source`) of
    /// the kernel of SHA-256 `sha256`.
    pub fn parse(config: &str, source: &str, sha256: &str) -> Result<Set, String> {
        if !config.lines().any(|l| l.starts_with("CONFIG_")) {
            return Err(format!(
                "{source} is not a kernel config: it has no CONFIG_ line"
            ));
        }
        let tree = Tree::parse("", None, Some(config))
            .map_err(|f| format!("{source}: {}", f.failure()))?;
        let mut lack: [Option<String>; 5] = Default::default();
        for (i, g) in GROUPS.iter().enumerate() {
            let c = tree
                .closure(&g.wants())
                .map_err(|f| format!("{source}: {}", f.failure()))?;
            if !c.missing.is_empty() {
                let words: Vec<String> = c.missing.iter().map(|m| m.to_string()).collect();
                lack[i] = Some(format!(
                    "the kernel config {source} does not build in {}",
                    words.join(", ")
                ));
            }
        }
        Ok(Set {
            sha256: sha256.to_string(),
            source: source.to_string(),
            lack,
        })
    }

    /// Why the kernel lacks `g`, or `None` where it builds `g` in.
    pub fn lack(&self, g: Group) -> Option<&str> {
        let i = GROUPS.iter().position(|x| *x == g).unwrap_or(0);
        self.lack[i].as_deref()
    }
}

/// A regular file of at most `max` bytes. A FIFO or a device is refused
/// before its open, so that the open does not wait.
fn read_plain(p: &Path, max: u64) -> Result<Vec<u8>, String> {
    let regular = |m: std::fs::Metadata| {
        if !m.is_file() {
            Err(format!("{} is not a regular file", p.display()))
        } else if m.len() > max {
            Err(format!("{}: {} bytes, over {max}", p.display(), m.len()))
        } else {
            Ok(())
        }
    };
    regular(std::fs::metadata(p).map_err(|e| format!("{}: {e}", p.display()))?)?;
    let f = std::fs::File::open(p).map_err(|e| format!("{}: {e}", p.display()))?;
    regular(f.metadata().map_err(|e| format!("{}: {e}", p.display()))?)?;
    let mut v = Vec::new();
    f.take(max + 1)
        .read_to_end(&mut v)
        .map_err(|e| format!("{}: {e}", p.display()))?;
    if v.len() as u64 > max {
        return Err(format!("{}: more than {max} bytes", p.display()));
    }
    Ok(v)
}

/// The text of a config file.
fn config_text(p: &Path) -> Result<String, String> {
    String::from_utf8(read_plain(p, MAX_CONFIG)?)
        .map_err(|_| format!("{} is not UTF-8 text", p.display()))
}

/// The SHA-256 of the kernel file `p`.
fn sha256_of(p: &Path) -> Result<String, String> {
    use sha2::{Digest, Sha256};
    let f = std::fs::File::open(p).map_err(|e| format!("{}: {e}", p.display()))?;
    let mut h = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    let mut r = f.take(MAX_KERNEL + 1);
    let mut seen = 0u64;
    loop {
        let n = match r.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(e) => return Err(format!("{}: {e}", p.display())),
        };
        seen += n as u64;
        if seen > MAX_KERNEL {
            return Err(format!("{}: more than {MAX_KERNEL} bytes", p.display()));
        }
        h.update(&buf[..n]);
    }
    Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect())
}

/// The config of the kernel of SHA-256 `sha` from a podos manifest in
/// `dir`: `Ok(None)` where no manifest names the kernel; `Err` where the
/// manifest that names it has no config or a config of other bytes.
pub fn of_manifest(dir: &Path, sha: &str) -> Result<Option<(String, String)>, String> {
    use pod_release::manifest::{self, Role};
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Ok(None);
    };
    let mut names: Vec<String> = entries
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.ends_with("-artifact.json") && !n.starts_with('.'))
        .collect();
    names.sort();
    for name in names.into_iter().take(MAX_MANIFESTS) {
        let path = dir.join(&name);
        // A manifest that does not read or parse is not the one of this
        // kernel: the next one can be.
        let Ok(bytes) = read_plain(&path, manifest::MOST) else {
            continue;
        };
        let Ok(m) = manifest::read(&bytes, &pod_release::sha256(&bytes)) else {
            continue;
        };
        if !m.of_role(Role::Kernel).any(|e| e.sha256 == sha) {
            continue;
        }
        let shown = path.display();
        let Some(conf) = m.of_role(Role::Kconfig).next() else {
            return Err(format!(
                "the podos manifest {shown} of the kernel names no config"
            ));
        };
        let opened = m.open(dir, &conf.asset).map_err(|e| {
            format!(
                "the podos manifest {shown} names the kernel, and its config {}: {}; podvm \
                 does not trust the config",
                conf.asset,
                e.why()
            )
        })?;
        let mut text = String::new();
        opened
            .file
            .take(MAX_CONFIG + 1)
            .read_to_string(&mut text)
            .map_err(|e| format!("{}: {e}", dir.join(&conf.asset).display()))?;
        if text.len() as u64 > MAX_CONFIG {
            return Err(format!("{}: over {MAX_CONFIG} bytes", conf.asset));
        }
        return Ok(Some((dir.join(&conf.asset).display().to_string(), text)));
    }
    Ok(None)
}

/// What podvm knows of the drivers of the kernel file `kernel` that the
/// variable `var` names. `Err` only where [`CONFIG_VAR`] is set and its
/// file does not serve: the caller asked for it by name.
pub fn of_kernel_file(kernel: &Path, var: &str) -> Result<Known, String> {
    let config = std::env::var_os(CONFIG_VAR).filter(|v| !v.is_empty());
    of_kernel_with(kernel, var, config.as_deref().map(Path::new))
}

/// [`of_kernel_file`] with the value of [`CONFIG_VAR`] (`config`).
pub fn of_kernel_with(kernel: &Path, var: &str, config: Option<&Path>) -> Result<Known, String> {
    let sha = match sha256_of(kernel) {
        Ok(s) => s,
        Err(e) if config.is_some() => return Err(format!("{var}: {e}")),
        Err(e) => return Ok(Known::Unknown(format!("podvm cannot read the kernel: {e}"))),
    };
    if let Some(p) = config {
        let text = config_text(p).map_err(|e| format!("{CONFIG_VAR}: {e}"))?;
        let set = Set::parse(&text, &p.display().to_string(), &sha)
            .map_err(|e| format!("{CONFIG_VAR}: {e}"))?;
        return Ok(Known::Config(set));
    }
    let dir = kernel.parent().unwrap_or(Path::new("."));
    let unknown = |why: String| Known::Unknown(why);
    Ok(match of_manifest(dir, &sha) {
        Ok(Some((source, text))) => match Set::parse(&text, &source, &sha) {
            Ok(set) => Known::Config(set),
            Err(e) => unknown(format!("podvm cannot read the drivers of {var}: {e}")),
        },
        Ok(None) => unknown(format!(
            "podvm cannot read the drivers of the kernel of {var}: no podos manifest \
             (*-artifact.json) beside it names its SHA-256, and {CONFIG_VAR} is not set"
        )),
        Err(e) => unknown(e),
    })
}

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
    /// The stderr of the guest goes over a virtio port ([`super::arch::err_port`]).
    pub virtio_err: bool,
}

impl Serves {
    /// A guest of the host architecture has podvm and 9p with no module
    /// file, as a saved state needs (TODO/machine.md T-2008).
    pub fn holds_state(&self) -> bool {
        self.podvm && self.no_9p.is_none()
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
            virtio_err: super::arch::virtio_err_of_pin(arch, true),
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
            virtio_err: super::arch::virtio_err(
                arch,
                s.lack(Group::Console).is_none(),
                Some(&s.sha256),
            ),
        },
        Known::Unknown(why) => Serves {
            no_9p: Some(why.clone()),
            no_disk: Some(why.clone()),
            podvm: true,
            disk_built_in: false,
            engine: Err(format!(
                "--podvm-engine needs netfilter, the bridge and veth in the kernel, and {why} \
                 (TODO/machine.md T-2269)"
            )),
            virtio_err: false,
        },
    }
}

/// How a step of the guest sees that a module is built in or loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Probe {
    /// A file system of `/proc/filesystems`.
    Fs(&'static str),
    /// A driver of `/sys/bus/virtio/drivers`.
    Virtio(&'static str),
    /// No probe: a dependency, loaded only where its file is there.
    Dep,
}

/// The modules of `guest-9p`, in their order ([`super::vol::MODULES`]).
pub const NINE_STEP: [(&str, Probe); 4] = [
    ("netfs", Probe::Dep),
    ("9pnet", Probe::Dep),
    ("9pnet_virtio", Probe::Virtio("9pnet_virtio")),
    ("9p", Probe::Fs("9p")),
];
/// The modules of `guest-net`, in the order that their symbols need.
pub const NET_STEP: [(&str, Probe); 3] = [
    ("failover", Probe::Dep),
    ("net_failover", Probe::Dep),
    ("virtio_net", Probe::Virtio("virtio_net")),
];

/// The modules of `step` that the guest loads: none where each probed
/// driver is there; else each module whose file is there (`ko`) and whose
/// driver is not. A probed driver that is not there and has no file is
/// the one line of `Err`. `filesystems` is the text of
/// `/proc/filesystems`; `virtio` the names of `/sys/bus/virtio/drivers`.
pub fn missing(
    step: &[(&'static str, Probe)],
    filesystems: &str,
    virtio: &[String],
    ko: &dyn Fn(&str) -> bool,
) -> Result<Vec<&'static str>, String> {
    let there = |p: Probe| match p {
        Probe::Fs(n) => filesystems
            .lines()
            .any(|l| l.split_whitespace().last() == Some(n)),
        Probe::Virtio(n) => virtio.iter().any(|v| v == n),
        Probe::Dep => true,
    };
    if step.iter().all(|(_, p)| there(*p)) {
        return Ok(Vec::new());
    }
    let mut load = Vec::new();
    let mut absent = Vec::new();
    for (name, p) in step {
        if *p != Probe::Dep && there(*p) {
            continue;
        }
        if ko(name) {
            load.push(*name);
        } else if let Probe::Fs(n) | Probe::Virtio(n) = p {
            let place = match p {
                Probe::Fs(_) => "/proc/filesystems",
                _ => "/sys/bus/virtio/drivers",
            };
            absent.push(format!(
                "{n} is not in {place} and {}/{name}.ko is absent",
                super::net::DIR
            ));
        }
    }
    if absent.is_empty() {
        Ok(load)
    } else {
        Err(format!(
            "{}: the kernel does not have the driver (TODO/machine.md T-2269)",
            absent.join("; ")
        ))
    }
}

/// [`missing`] in this guest. None where `guest-root` loaded the modules
/// of the kernel of the image ([`super::kernel_image::MARK`]) or the guest
/// boots the pvm tier ([`super::pvm_host::MARK`]).
pub(crate) fn to_load(step: &[(&'static str, Probe)]) -> Result<Vec<&'static str>, String> {
    if [super::kernel_image::MARK, super::pvm_host::MARK]
        .iter()
        .any(|m| Path::new(m).exists())
    {
        return Ok(Vec::new());
    }
    let filesystems = read_plain(Path::new("/proc/filesystems"), 1 << 16)
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default();
    let virtio: Vec<String> = std::fs::read_dir("/sys/bus/virtio/drivers")
        .map(|d| {
            d.filter_map(|e| e.ok()?.file_name().into_string().ok())
                .collect()
        })
        .unwrap_or_default();
    let ko = |n: &str| Path::new(&format!("{}/{n}.ko", super::net::DIR)).is_file();
    missing(step, &filesystems, &virtio, &ko)
}

#[cfg(test)]
#[path = "drivers_tests.rs"]
mod tests;
