//! TODO/machine.md T-2269: the steps of the guest probe the drivers of
//! the kernel before they load a module, and before they mount a file
//! system: `guest-9p`, `guest-net`, `guest-disk` and `guest-root`.

use std::path::Path;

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

/// The modules of `guest-9p`, in their order ([`super::super::vol::MODULES`]).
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
                super::super::net::DIR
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
/// of the kernel of the image ([`super::super::kernel_image::MARK`]) or the guest
/// boots the pvm tier ([`super::super::pvm_host::MARK`]).
pub(crate) fn to_load(step: &[(&'static str, Probe)]) -> Result<Vec<&'static str>, String> {
    if [
        super::super::kernel_image::MARK,
        super::super::pvm_host::MARK,
    ]
    .iter()
    .any(|m| Path::new(m).exists())
    {
        return Ok(Vec::new());
    }
    let filesystems = filesystems();
    let virtio: Vec<String> = std::fs::read_dir("/sys/bus/virtio/drivers")
        .map(|d| {
            d.filter_map(|e| e.ok()?.file_name().into_string().ok())
                .collect()
        })
        .unwrap_or_default();
    let ko = |n: &str| Path::new(&format!("{}/{n}.ko", super::super::net::DIR)).is_file();
    missing(step, &filesystems, &virtio, &ko)
}

/// The text of `/proc/filesystems` of this guest; empty where it does not
/// read.
fn filesystems() -> String {
    super::read_plain(Path::new("/proc/filesystems"), 1 << 16)
        .map(|b| String::from_utf8_lossy(&b).into_owned())
        .unwrap_or_default()
}

/// The names of `names` that `filesystems` (the text of
/// `/proc/filesystems`) does not list, as one line, or `Ok`.
pub fn fs_absent(filesystems: &str, names: &[&str]) -> Result<(), String> {
    let lack: Vec<&str> = names
        .iter()
        .filter(|n| {
            !filesystems
                .lines()
                .any(|l| l.split_whitespace().last() == Some(**n))
        })
        .copied()
        .collect();
    match lack.as_slice() {
        [] => Ok(()),
        l => Err(format!(
            "{} not in /proc/filesystems after the load of the modules: the kernel does not \
             have the driver (TODO/machine.md T-2269)",
            match l {
                [one] => format!("{one} is"),
                more => format!("{} are", more.join(" and ")),
            }
        )),
    }
}

/// [`fs_absent`] in this guest, before a mount of the root on a disk.
pub(crate) fn fs_there(names: &[&str]) -> Result<(), String> {
    fs_absent(&filesystems(), names)
}

#[cfg(test)]
#[path = "probe_tests.rs"]
mod tests;
