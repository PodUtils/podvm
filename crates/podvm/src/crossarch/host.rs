//! The registrations of `binfmt_misc` that select an architecture, read
//! in a directory that the caller names.
//!
//! `pod_hostprobe::binfmt::registrations` reads `/proc/sys/fs/binfmt_misc`
//! only. In pid 2 of podvm's user namespace that path is in the `/proc` of
//! the PID namespace, which has no `binfmt_misc` mount: the registrations
//! of the host are under the descriptor of the host's `/proc`
//! (`crate::userns::host_binfmt_dir`). The kernel gives an exec in a user
//! namespace with no instance of its own to the instance of the parent, so
//! the host's registrations apply to the payload there.
//!
//! The match is the kernel's: the header of the row, masked by the mask of
//! the registration, against its magic. So a registration of ppc64le does
//! not match a ppc64 image, which the machine number alone (21 for both)
//! cannot tell apart.

use super::Arch;
use podvm_enter::binfmt::Registration;
use std::path::Path;

/// One registration file, as text.
#[derive(Debug, Default)]
struct Entry {
    enabled: bool,
    interpreter: String,
    flags: String,
    offset: usize,
    magic: Vec<u8>,
    mask: Option<Vec<u8>>,
}

fn unhex(s: &str) -> Option<Vec<u8>> {
    if !s.len().is_multiple_of(2) || s.len() > 256 {
        return None;
    }
    (0..s.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(s.get(i..i + 2)?, 16).ok())
        .collect()
}

fn parse(text: &str) -> Entry {
    let mut e = Entry::default();
    for line in text.lines().map(str::trim) {
        if line == "enabled" {
            e.enabled = true;
        } else if let Some(v) = line.strip_prefix("interpreter ") {
            e.interpreter = v.trim().to_string();
        } else if let Some(v) = line.strip_prefix("flags:") {
            e.flags = v.trim().to_string();
        } else if let Some(v) = line.strip_prefix("offset ") {
            e.offset = v.trim().parse().unwrap_or(usize::MAX);
        } else if let Some(v) = line.strip_prefix("magic ") {
            e.magic = unhex(v.trim()).unwrap_or_default();
        } else if let Some(v) = line.strip_prefix("mask ") {
            e.mask = unhex(v.trim());
        }
    }
    e
}

/// Does the entry select a file with the header of `arch`?
fn selects(e: &Entry, arch: &Arch) -> bool {
    if e.magic.is_empty() || e.offset == usize::MAX {
        return false;
    }
    e.magic.iter().enumerate().all(|(i, m)| {
        let k = e
            .mask
            .as_ref()
            .map_or(0xff, |k| k.get(i).copied().unwrap_or(0xff));
        match arch.magic.get(e.offset + i) {
            Some(h) => h & k == m & k,
            // A byte past the header of the row: the row cannot say. Only a
            // byte that the mask frees matches.
            None => k == 0,
        }
    })
}

/// The first enabled registration in `dir` that selects `arch`, and the
/// count of enabled ones. A missing directory gives none.
pub fn find_in(dir: &Path, arch: &Arch) -> (Option<Registration>, usize) {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return (None, 0);
    };
    let mut names: Vec<_> = rd.flatten().map(|e| e.file_name()).collect();
    names.sort();
    let mut enabled = 0;
    let mut found = None;
    for name in names {
        if name == "register" || name == "status" {
            continue;
        }
        // A registration file is small; a larger one is not of binfmt_misc.
        let Ok(text) = read_small(&dir.join(&name)) else {
            continue;
        };
        let e = parse(&text);
        if !e.enabled {
            continue;
        }
        enabled += 1;
        if found.is_none() && selects(&e, arch) {
            found = Some(Registration {
                name: name.to_string_lossy().into_owned(),
                interpreter: e.interpreter.clone(),
                enabled: true,
                fix_binary: e.flags.contains('F'),
                machine: Some(arch.machine),
                // podcrates `v0.88.0` (T-1730): the rule of the kernel.
                offset: e.offset,
                mask: e.mask.clone().unwrap_or_else(|| vec![0xff; e.magic.len()]),
                magic: e.magic.clone(),
            });
        }
    }
    (found, enabled)
}

fn read_small(p: &Path) -> std::io::Result<String> {
    use std::io::Read;
    let mut s = String::new();
    std::fs::File::open(p)?.take(8192).read_to_string(&mut s)?;
    Ok(s)
}

#[cfg(test)]
pub(super) fn parse_for_test(text: &str, arch: &Arch) -> bool {
    selects(&parse(text), arch)
}
