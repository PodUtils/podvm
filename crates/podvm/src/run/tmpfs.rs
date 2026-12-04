//! `--tmpfs GUEST:size=N`: a tmpfs in memory with a byte limit on the
//! namespace rung (TODO/machine.md T-1968, TODO/deps.md T-2102; podcrates
//! `v0.86.0`, `Plan::tmpfs`, PodUtils/podvm#667).
//!
//! A `--tmpfs` with `size=` is a mount of pod-enter, not a directory of the
//! store: `run`, `run -d` and `create` hold it, and a write past N gets
//! `ENOSPC`. Only the namespace rung has a mount namespace for it. Each
//! other entry (the chroot rung, the userland rung, a rung that
//! `PODVM_MODE` forces, the init of the image) refuses the run by name with
//! 125, and podvm never puts a directory with no limit in its place. On the
//! syscall tier, `--tmpfs /tmp:size=N` stays the cap of its handler
//! (TODO/enter.md T-1657).
//!
//! A `--tmpfs` with no `size=` (or `size=0`) is a tmpfs mount too where the
//! run enters the namespace rung (TODO/image.md T-1952, PodUtils/podvm#551):
//! its limit is half the memory of the machine, the kernel's own default of
//! a tmpfs with no `size=`, so `/proc/mounts` and `df` name a tmpfs, as in
//! docker. Each other entry keeps the directory of T-1655 ([`dirs`]).

use std::num::NonZeroU64;

use podvm_enter::TmpfsMount;
use podvm_image::error::EXIT_RUNTIME_ERROR;

use super::Opts;

pub(crate) mod dirs;

/// The `size=VALUE` of `--tmpfs PATH`: the cap of `/tmp` on the syscall
/// tier and the limit of the mount of PATH. `size=0` is docker's "no
/// limit": PATH stays a directory. `Err` is why VALUE is not a size.
pub(super) fn sized(path: &str, value: &str, o: &mut Opts) -> Result<(), String> {
    o.tmpfs_sizes.retain(|(p, _)| p != path);
    // TODO/gate.md T-1947: the rule `TMPFS_SIZE` of `crate::number`; 0 is
    // docker's "no limit".
    let n = crate::number::check(&crate::number::TMPFS_SIZE, value)?;
    if n == 0 {
        return Ok(());
    }
    if path == "/tmp" {
        o.tmp_size = Some(n);
    }
    o.tmpfs_sizes.push((path.to_string(), n));
    Ok(())
}

/// The mode that a tmpfs mount has when the options give none: the kernel's
/// own default, the one that docker's `--tmpfs P:mode=1777` spells, and the
/// only one of the cap of `/tmp` on the syscall tier.
const MOUNT_MODE: u32 = 0o1777;

/// The `mode=VALUE` of `--tmpfs PATH`: octal, up to 7777 (TODO/cli.md T-2070,
/// OR-B38-16). `Err` is why VALUE is not a mode. The directory form of PATH
/// takes the mode ([`super::add_tmpfs`]); the mount with a limit gives it to
/// the root of the mount ([`take`]).
pub(super) fn mode(path: &str, value: &str, o: &mut Opts) -> Result<(), String> {
    let digits = value.trim_start_matches('0');
    let octal = !value.is_empty() && value.bytes().all(|b| (b'0'..=b'7').contains(&b));
    let bits = if octal && digits.len() <= 4 {
        u32::from_str_radix(if digits.is_empty() { "0" } else { digits }, 8).ok()
    } else {
        None
    };
    let bits = bits.ok_or_else(|| format!("mode={value:?} is not an octal mode (0 to 7777)"))?;
    o.tmpfs_modes.retain(|(p, _)| p != path);
    o.tmpfs_modes.push((path.to_string(), bits));
    Ok(())
}

/// Give the `mode=` of `--tmpfs GUEST` to the directory `dir` of the run, if
/// the flag has one.
pub(super) fn give_mode(
    verb: &str,
    guest: &str,
    dir: &std::path::Path,
    o: &Opts,
) -> Result<(), i32> {
    use std::os::unix::fs::PermissionsExt;
    let Some((_, m)) = o.tmpfs_modes.iter().find(|(p, _)| p == guest) else {
        return Ok(());
    };
    std::fs::set_permissions(dir, std::fs::Permissions::from_mode(*m)).map_err(|e| {
        eprintln!(
            "podvm {verb}: --tmpfs {guest}: mode={m:o} could not be given to {}: {e}",
            dir.display()
        );
        EXIT_RUNTIME_ERROR
    })
}

/// Is `a` the path `b` or a path under it?
fn under(a: &str, b: &str) -> bool {
    let b = b.trim_end_matches('/');
    a == b || a.strip_prefix(b).is_some_and(|r| r.starts_with('/'))
}

/// The size of a `--tmpfs` with no `size=` that the namespace rung mounts:
/// half of `MemTotal` of `/proc/meminfo`, the kernel's default of a tmpfs
/// with no `size=`. `None` where the text gives no such line or its number
/// does not parse: the path then stays a directory of the run.
pub(super) fn whole_size(meminfo: &str) -> Option<NonZeroU64> {
    let kib: u64 = meminfo
        .lines()
        .find_map(|l| l.strip_prefix("MemTotal:"))?
        .trim()
        .strip_suffix("kB")?
        .trim()
        .parse()
        .ok()?;
    NonZeroU64::new(kib.checked_mul(1024)? / 2)
}

/// The size of [`whole_size`] where this run enters the namespace rung of
/// pod-enter, by what is known before the tree is entered: the probe
/// selects the namespace rung, no rung is forced, the init is podvm's, the
/// tier is not the syscall tier or qemu-user, a `--read-only` is a mount,
/// and each volume is a bind. [`check_entry`] refuses the run where the
/// entry that runs differs; it never puts a directory in its place.
pub(super) fn whole_on_namespace(
    planned: bool,
    findings: &podvm_probe::Findings,
) -> Option<NonZeroU64> {
    let ns = podvm_enter::entered_word(podvm_probe::select::Selection::choose(findings).rung);
    if !planned || ns != "namespace" {
        return None;
    }
    whole_size(&std::fs::read_to_string("/proc/meminfo").ok()?)
}

/// Each `--tmpfs` of a run of a rootfs tier: the checks of its paths
/// ([`dirs::check`]), the mounts of the namespace rung ([`take`]) and the
/// directories that are left ([`super::add_tmpfs`]). `syscall` is the
/// syscall tier, `other` qemu-user, `forced` a rung of `PODVM_MODE`.
pub(super) fn plan(
    verb: &str,
    (syscall, other, forced, detached): (bool, bool, bool, bool),
    (store, rootfs, findings): (&podvm_image::Store, &str, &podvm_probe::Findings),
    o: &mut Opts,
) -> Result<Vec<TmpfsMount>, i32> {
    dirs::check(verb, o, std::path::Path::new(rootfs))?;
    let uid0 = crate::userns::host_root();
    let read_only_held =
        !o.read_only || super::read_only::by_mount(detached, forced, o.init_image, uid0, findings);
    let bound = o.volumes.is_empty()
        || crate::userns::active()
        || super::binds::serves(verb, o.detach, &o.volumes, findings);
    let planned = !syscall && !other && !forced && !o.init_image && read_only_held && bound;
    let mounts = take(verb, syscall, whole_on_namespace(planned, findings), o)?;
    super::add_tmpfs(verb, store, o)?;
    Ok(mounts)
}

/// The tmpfs mounts of the run: each `--tmpfs` with a limit, and with
/// `whole`, each `--tmpfs` with no limit at that size, leave the
/// directories of [`super::add_tmpfs`]. A later `--tmpfs` of a path takes
/// the place of an earlier one. A path with a comma (the separator of the
/// record) and a path at, under or over a volume refuse a limit by name:
/// the volume would hide the mount, or the mount the volume. A path with
/// no limit that `ro` marks, that holds a comma, or that is under or over
/// a volume stays a directory.
pub(super) fn take(
    verb: &str,
    syscall: bool,
    whole: Option<NonZeroU64>,
    o: &mut Opts,
) -> Result<Vec<TmpfsMount>, i32> {
    let mut seen = std::collections::HashSet::new();
    let mut last_first: Vec<String> = o
        .tmpfs
        .drain(..)
        .rev()
        .filter(|p| seen.insert(p.clone()))
        .collect();
    last_first.reverse();
    o.tmpfs = last_first;
    let refuse = |guest: &str, n: u64, why: &str| {
        eprintln!(
            "podvm {verb}: --tmpfs {guest}:size={n} is refused: {why}; podvm does not give a \
             directory with no limit in its place (TODO/machine.md T-1968)"
        );
        EXIT_RUNTIME_ERROR
    };
    let mut out = Vec::new();
    for (guest, n) in &o.tmpfs_sizes {
        // TODO/cli.md T-2070 (OR-B38-16): pod-enter gives `mode=M` to the
        // root of the mount (podcrates `v0.87.0`, `TmpfsMount::mode`,
        // PodUtils/podvm#692 ask 2); no `mode=` is the kernel's 1777.
        let mode = o
            .tmpfs_modes
            .iter()
            .find(|(p, _)| p == guest)
            .map(|(_, m)| *m);
        if syscall {
            if guest != "/tmp" {
                let why = "the syscall tier has no mount namespace, and it caps /tmp alone";
                return Err(refuse(guest, *n, why));
            }
            // The cap of the handler has no mode: a mode that it cannot give
            // is refused, not dropped.
            if let Some(m) = mode.filter(|m| *m != MOUNT_MODE) {
                let why = format!(
                    "mode={m:o} cannot be given on the syscall tier, whose /tmp has the mode 1777"
                );
                return Err(refuse(guest, *n, &why));
            }
            continue; // the cap of the handler (T-1657)
        }
        if guest.contains(',') {
            return Err(refuse(guest, *n, "the path holds a comma"));
        }
        if o.ro_volumes.contains(guest) {
            return Err(refuse(
                guest,
                *n,
                "pod-enter mounts a tmpfs with a limit writable, not ro",
            ));
        }
        if let Some(v) = o
            .volumes
            .iter()
            .find(|v| under(&v.guest, guest) || under(guest, &v.guest))
        {
            let why = format!("it is at, under or over the volume of {}", v.guest);
            return Err(refuse(guest, *n, &why));
        }
        let Some(bytes) = NonZeroU64::new(*n) else {
            continue; // parse_mem gives no 0
        };
        out.push(TmpfsMount {
            guest: guest.clone(),
            bytes,
            mode,
        });
    }
    if let Some(bytes) = whole.filter(|_| !syscall) {
        for guest in &o.tmpfs {
            let near_volume = o
                .volumes
                .iter()
                .any(|v| under(&v.guest, guest) || under(guest, &v.guest));
            if out.iter().any(|m| &m.guest == guest)
                || o.ro_volumes.contains(guest)
                || guest.contains(',')
                || near_volume
            {
                continue;
            }
            let mode = o
                .tmpfs_modes
                .iter()
                .find(|(p, _)| p == guest)
                .map(|(_, m)| *m);
            out.push(TmpfsMount {
                guest: guest.clone(),
                bytes,
                mode,
            });
        }
    }
    o.tmpfs.retain(|t| !out.iter().any(|m| &m.guest == t));
    Ok(out)
}

/// Is the mount of `guest` one of a `--tmpfs` with no limit ([`take`] with
/// `whole`)? `sizes` is the `size=` of each `--tmpfs`.
fn whole(guest: &str, sizes: &[(String, u64)]) -> bool {
    !sizes.iter().any(|(p, _)| p == guest)
}

/// [`check_entry`], then [`push`]: the mounts of the run, or its refusal.
pub(super) fn enter(
    verb: &str,
    mounts: &[TmpfsMount],
    o: &Opts,
    (rung, userland, forced): (&str, bool, Option<&str>),
    (env, banner): (&mut Vec<String>, &mut String),
) -> Result<(), i32> {
    let given = (mounts, &o.tmpfs_sizes[..]);
    check_entry(verb, given, rung, userland, forced, o.init_image)?;
    push(env, given, banner);
    Ok(())
}

/// [`wrong_entry`] as a refusal: one line and the runtime error.
pub(super) fn check_entry(
    verb: &str,
    (mounts, sizes): (&[TmpfsMount], &[(String, u64)]),
    rung: &str,
    userland: bool,
    forced: Option<&str>,
    init_image: bool,
) -> Result<(), i32> {
    match wrong_entry((mounts, sizes), rung, userland, forced, init_image) {
        Some(why) => {
            eprintln!("podvm {verb}: {why}");
            Err(podvm_image::error::EXIT_RUNTIME_ERROR)
        }
        None => Ok(()),
    }
}

/// Why the entry of this run cannot hold `mounts`, or none: only the
/// namespace rung of pod-enter mounts a tmpfs with a limit. `rung` is the
/// word of the banner; `userland` an entry with no chroot; `forced` the
/// rung of `PODVM_MODE`; `init_image` the init of the image.
pub(super) fn wrong_entry(
    (mounts, sizes): (&[TmpfsMount], &[(String, u64)]),
    rung: &str,
    userland: bool,
    forced: Option<&str>,
    init_image: bool,
) -> Option<String> {
    let first = mounts.first()?;
    let why = if init_image {
        "the init of the image (--podvm-init=image) mounts no tmpfs with a limit".to_string()
    } else if let Some(mode) = forced {
        format!("PODVM_MODE forces the {mode} rung, which has no mount namespace of its own")
    } else if userland || rung != "namespace" {
        format!(
            "it needs the namespace rung, and this host gives the {rung} rung, which has no \
             mount namespace of its own"
        )
    } else {
        return None;
    };
    if whole(&first.guest, sizes) {
        return Some(format!(
            "--tmpfs {} is refused: podvm planned a tmpfs mount of the namespace rung for it, and \
             {why} (TODO/image.md T-1952)",
            first.guest
        ));
    }
    Some(format!(
        "--tmpfs {} is refused: {why}; podvm does not give a directory with no limit in its \
         place (TODO/machine.md T-1968)",
        podvm_enter::tmpfs_label(first)
    ))
}

/// The record of the mounts in `env` ([`podvm_supervise::launcher::tmpfs`]),
/// and one line of the banner for each: a tmpfs is memory.
pub(super) fn push(
    env: &mut Vec<String>,
    (mounts, sizes): (&[TmpfsMount], &[(String, u64)]),
    banner: &mut String,
) {
    use podvm_supervise::launcher::tmpfs;
    tmpfs::drop_var(env);
    if let Some(v) = tmpfs::value(mounts) {
        env.push(format!("{}={v}", tmpfs::VAR));
    }
    for m in mounts {
        let of = if whole(&m.guest, sizes) {
            " (half the memory of this machine, the kernel's default of a tmpfs with no size=)"
        } else {
            ""
        };
        banner.push_str(&format!(
            "podvm: --tmpfs {}: a tmpfs in memory of at most {} bytes{of} on the namespace rung; \
             a write past it gets ENOSPC (TODO/machine.md T-1968)\n",
            m.guest, m.bytes
        ));
    }
}

/// The words of each mount in `env` for `inspect` and `--report`:
/// `GUEST:size=BYTES (memory)`, or `GUEST:mode=M,size=BYTES (memory)`.
pub(crate) fn words<S: AsRef<std::ffi::OsStr>>(env: &[S]) -> Vec<String> {
    podvm_supervise::launcher::tmpfs::of(env)
        .unwrap_or_default()
        .iter()
        .map(|m| format!("{} (memory)", podvm_enter::tmpfs_label(m)))
        .collect()
}

#[cfg(test)]
mod tests;
