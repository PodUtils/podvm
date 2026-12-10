//! TODO/probe.md T-2286 (PodUtils/podvm#799): the subordinate id range of a
//! caller that is host root goes to the plan of pod-enter
//! (`Plan::userns_range`, PodUtils/podcrates#318). `run` and `create` write
//! it into the environment of the record ([`ROOT_RANGE_VAR`]); the entry of
//! a foreground run and the launcher of `run -d`, `create`, `start` and
//! `restart` take it out ([`take`]) before the plan, so the payload does not
//! see it, and give the tree to the range ([`shift_tree`]).

use pod_hostprobe::subid::Range;
use pod_hostprobe::sys as k;

/// The variable of the record that names the range `START:COUNT` of the
/// run of host root. The payload does not see it.
pub const ROOT_RANGE_VAR: &str = "PODVM_ROOT_RANGE";

/// The entry of [`ROOT_RANGE_VAR`] for the range `r`.
pub fn entry(r: Range) -> String {
    format!("{ROOT_RANGE_VAR}={}:{}", r.start, r.count)
}

/// The range of the value `v`: START of 1 or more (host uid 0 stays out of
/// the maps), COUNT of 1 or more, and the last id under `u32::MAX`.
pub fn parse(v: &str) -> Option<Range> {
    let (s, c) = v.split_once(':')?;
    let digits = |w: &str| !w.is_empty() && w.bytes().all(|b| b.is_ascii_digit());
    if !digits(s) || !digits(c) {
        return None;
    }
    let (start, count) = (s.parse::<u32>().ok()?, c.parse::<u32>().ok()?);
    let fits = start > 0 && count > 0 && start.checked_add(count).is_some_and(|e| e < u32::MAX);
    fits.then_some(Range { start, count })
}

/// Take [`ROOT_RANGE_VAR`] out of `env`. `Ok(None)`: no value. `Err`: the
/// one line of a value that is not a range; the run stops, as a record
/// that asks for the range never runs with the ids of the host.
pub fn take<S: AsRef<std::ffi::OsStr>>(env: &mut Vec<S>) -> Result<Option<Range>, String> {
    let Some(v) = podvm_enter::envvar::last(env, ROOT_RANGE_VAR).map(str::to_string) else {
        return Ok(None);
    };
    podvm_enter::envvar::remove(env, ROOT_RANGE_VAR);
    parse(&v).map(Some).ok_or_else(|| {
        format!(
            "the record names the subordinate id range {v:?} of uid 0, which is not \
             START:COUNT, so the run does not start (TODO/probe.md T-2286)"
        )
    })
}

/// The launcher's part of a run of host root with the range `r`: the tree
/// `rootfs` goes to the range ([`shift_tree`]), and the file `ownership` of
/// the directory `dir` of the container says `mapped (0 -> START, COUNT
/// ids)` for `inspect` and the `--report` of a detached run. The highest id
/// inside, for the check of a marked record (TODO/cli.md T-2316).
pub(super) fn enter(rootfs: &str, r: Range, dir: &std::path::Path) -> Result<u64, String> {
    shift_tree(std::path::Path::new(rootfs), r)?;
    let planned = podvm_probe::ownership::Ownership::Root {
        start: r.start,
        count: r.count,
    };
    super::notice::record_ownership(dir, true, Some(planned));
    Ok(u64::from(r.count) - 1)
}

/// The id of the tree for the host id `x` in the range `r`: an id of the
/// image (under START and under COUNT) becomes START+X. An id at START or
/// above is the host id of a run before (the shift is done once), and an
/// id that the range does not hold stays: the payload sees it as 65534.
pub fn shifted(x: u32, r: Range) -> u32 {
    if x < r.start && x < r.count {
        r.start + x
    } else {
        x
    }
}

/// The most levels of directories that [`shift_tree`] descends.
const DEPTH: usize = 512;

/// Give the tree `rootfs` to the range `r` ([`shifted`]), as host root,
/// before the entry: uid 0 of the payload then owns the files of uid 0 of
/// the image. A setuid or setgid bit that the change of the owner clears is
/// set again. The walk goes through descriptors with no link followed:
/// the tree came from an archive. The count of the entries changed, or the
/// one line of the first entry that refused.
pub fn shift_tree(rootfs: &std::path::Path, r: Range) -> Result<u64, String> {
    let shown = rootfs.display();
    let path = rootfs
        .to_str()
        .and_then(k::CBuf::new)
        .ok_or_else(|| format!("the tree {shown} is not a path of UTF-8"))?;
    let flags = k::O_RDONLY | k::O_DIRECTORY | k::O_NOFOLLOW | k::O_CLOEXEC;
    let fd = k::open(&path, flags, 0).map_err(|e| format!("the tree {shown}: {}", e.name()))?;
    let mut n = 0;
    let got = one(fd, &k::cempty(), k::AT_EMPTY_PATH, r, &mut n)
        .and_then(|_| walk(fd, r, 0, &mut n))
        .map_err(|(at, e)| format!("the tree {shown}: {at}: {}", e.name()));
    let _ = k::close(fd);
    got.map(|()| n)
}

type Refused = (String, k::Errno);

/// Shift each entry of the directory `dir`, and descend.
fn walk(dir: i64, r: Range, depth: usize, n: &mut u64) -> Result<(), Refused> {
    if depth > DEPTH {
        return Err((format!("more than {DEPTH} levels"), k::ELOOP));
    }
    let names = k::getdents64(dir).map_err(|e| ("a directory".to_string(), e))?;
    for d in names {
        let shown = String::from_utf8_lossy(&d.name).into_owned();
        let Some(name) = k::CBuf::from_bytes(&d.name) else {
            continue;
        };
        let mode =
            one(dir, &name, k::AT_SYMLINK_NOFOLLOW, r, n).map_err(|(_, e)| (shown.clone(), e))?;
        if mode & 0o170000 == 0o040000 {
            let flags = k::O_RDONLY | k::O_DIRECTORY | k::O_NOFOLLOW | k::O_CLOEXEC;
            let sub = k::openat(dir, &name, flags, 0).map_err(|e| (shown.clone(), e))?;
            let got = walk(sub, r, depth + 1, n).map_err(|(at, e)| (format!("{shown}/{at}"), e));
            let _ = k::close(sub);
            got?;
        }
    }
    Ok(())
}

/// Shift the owners of the entry `name` of `dir` (`flags`: `AT_EMPTY_PATH`
/// for `dir` itself), and set a setuid or setgid bit of a regular file again.
/// The mode of the entry.
fn one(dir: i64, name: &k::CBuf, flags: u64, r: Range, n: &mut u64) -> Result<u32, Refused> {
    let at = |e| (String::new(), e);
    let s = k::fstatat(dir, name, flags).map_err(at)?;
    let (u, g) = (shifted(s.st_uid, r), shifted(s.st_gid, r));
    if (u, g) == (s.st_uid, s.st_gid) {
        return Ok(s.st_mode);
    }
    k::fchownat(dir, name, u, g, flags).map_err(at)?;
    *n += 1;
    let special = u64::from(s.st_mode & 0o6000);
    if special != 0 && s.st_mode & 0o170000 == 0o100000 {
        let f = k::O_RDONLY | k::O_NOFOLLOW | k::O_CLOEXEC | k::O_NONBLOCK;
        let fd = k::openat(dir, name, f, 0).map_err(at)?;
        let got = k::fchmod(fd, u64::from(s.st_mode & 0o7777)).map(|_| ());
        let _ = k::close(fd);
        got.map_err(at)?;
    }
    Ok(s.st_mode)
}

#[cfg(test)]
mod tests;
