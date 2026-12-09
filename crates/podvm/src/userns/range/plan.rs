//! TODO/probe.md T-1911: the plan of the subordinate range of the caller.
//! PodUtils/podvm#754: pod-hostprobe parses `/etc/subuid` and
//! `/etc/subgid` and finds `newuidmap` and `newgidmap`
//! (`pod_hostprobe::subid`); the maps are its `Maps::of_range`.

use std::path::PathBuf;
use std::process::Command;

use pod_hostprobe::subid::{self, Range};
use pod_hostprobe::userns::Maps;

use super::fits::outside;
use super::VAR;

/// The most bytes of `/etc/subuid`, `/etc/subgid` and `/etc/passwd` that
/// podvm reads. A larger file is not used: podvm does not parse a part of
/// it.
const MOST: u64 = 1 << 20;

/// The bytes of the file `path`. `Ok(None)`: the file is missing. `Err`:
/// the words of a file that does not read or that is larger than [`MOST`].
pub(super) fn bounded(path: &str) -> Result<Option<Vec<u8>>, String> {
    use std::io::Read;
    let mut bytes = Vec::new();
    let got = std::fs::File::open(path).and_then(|f| f.take(MOST + 1).read_to_end(&mut bytes));
    match got {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{path} cannot be read: {e}")),
        Ok(_) if bytes.len() as u64 > MOST => Err(format!("{path} is larger than {MOST} bytes")),
        Ok(_) => Ok(Some(bytes)),
    }
}

/// What the host gives for the plan of the caller `uid`: the bytes of the
/// two files ([`bounded`]), the name of the caller (`/etc/passwd`), the two tools and the
/// maps of the user namespace of this process.
pub(super) struct Facts<'a> {
    pub(super) uid: u32,
    pub(super) gid: u32,
    /// The name of the caller, or the words of a `/etc/passwd` that is
    /// not used.
    pub(super) name: Result<Option<&'a str>, String>,
    pub(super) subuid: Result<Option<Vec<u8>>, String>,
    pub(super) subgid: Result<Option<Vec<u8>>, String>,
    pub(super) tools: [Option<PathBuf>; 2],
    pub(super) maps: (&'a str, &'a str),
}

/// The plan of the maps: the maps of the caller and its ranges, which
/// `newuidmap` and `newgidmap` write (pod-hostprobe's [`Maps::of_range`]),
/// and the highest id that they hold. None where the caller does not ask,
/// or the host lacks a part.
pub struct Plan {
    pub(super) maps: Maps,
    pub(super) top: u64,
    /// TODO/probe.md T-2286: the range `(START, COUNT)` of a caller that
    /// is uid 0 ([`super::root`]): host root writes the maps `0 START
    /// COUNT` itself, and the process changes to uid 0 inside after them.
    pub(super) root: Option<(u32, u32)>,
}

/// Does the value `var` of [`VAR`] leave the range on? Only `0` turns it
/// off, as `0` of `PODVM_USERNS` turns off the entry; no value is the
/// default, on.
pub fn wanted(var: Option<&str>) -> bool {
    var != Some("0")
}

/// The plan where the value `var` of [`VAR`] leaves the range on and the
/// host has the tools and a range of the caller.
pub fn plan(var: Option<&str>) -> Option<Plan> {
    if !wanted(var) {
        return None;
    }
    host_plan()
}

/// The plan of this process: [`plan`] of its own [`VAR`].
pub fn own_plan() -> Option<Plan> {
    plan(std::env::var(VAR).ok().as_deref())
}

/// True where the host has the tools and the ranges of the caller.
pub fn available() -> bool {
    host_plan().is_some()
}

/// The plan where the host has the tools and the ranges of the caller.
pub(super) fn host_plan() -> Option<Plan> {
    host_check().ok()
}

/// Why the host gives no plan.
#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The caller is uid 0, or has no range: podvm says nothing.
    Silent,
    /// The caller has a range, and podvm does not use it: the reason.
    Said(String),
}

/// The plan, or why there is none. [`Refusal::Silent`] for a uid 0 (a host
/// root holds each id already: its own range of `/etc/subuid` would hide
/// the ids of the host, and a `cp` of root lost the right to a directory
/// of uid 1234) and for a caller with no range.
///
/// PodUtils/podvm#754: pod-hostprobe parses the lines
/// ([`subid::find`], [`subid::user_name`]) and finds the tools
/// ([`subid::tool`]).
fn host_check() -> Result<Plan, Refusal> {
    // SAFETY: getuid and getgid cannot fail.
    let (uid, gid) = unsafe { (super::super::getuid(), super::super::getgid()) };
    if uid == 0 {
        return Err(Refusal::Silent);
    }
    // PodUtils/podvm#754: a passwd that does not read or is too large
    // gives a line where a range by name could be in the files.
    let passwd = bounded("/etc/passwd")
        .map(|b| subid::user_name(&String::from_utf8_lossy(&b.unwrap_or_default()), uid));
    let path = std::env::var_os("PATH");
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
    let maps = (read("/proc/self/uid_map"), read("/proc/self/gid_map"));
    decide(Facts {
        uid,
        gid,
        name: passwd.as_ref().map(Option::as_deref).map_err(Clone::clone),
        subuid: bounded(subid::SUBUID),
        subgid: bounded(subid::SUBGID),
        tools: [subid::NEWUIDMAP, subid::NEWGIDMAP].map(|t| subid::tool(t, path.as_deref())),
        maps: (&maps.0, &maps.1),
    })
}

/// [`host_check`] on the facts `f`.
///
/// TODO/cli.md T-2263 (QA-B46-03): a process in a user namespace that a
/// runtime made (an incus container, map `0 1000000 65536`) takes the range
/// where the map of its namespace holds the range and uid 0: there
/// `/etc/subuid` names ids of that namespace, and `newuidmap` maps them. A
/// range outside the map gets a [`Refusal::Said`].
pub(super) fn decide(f: Facts) -> Result<Plan, Refusal> {
    let uid = f.uid;
    let name = f.name.as_ref().ok().copied().flatten();
    let present = matches!(f.subuid, Ok(Some(_))) || matches!(f.subgid, Ok(Some(_)));
    let range = |path: &str, bytes: Result<Option<Vec<u8>>, String>| match bytes {
        Ok(None) => Ok(None),
        Ok(Some(b)) => {
            subid::find(&b, name, uid).map_err(|why| format!("{path} is not used: {why}"))
        }
        Err(why) => Err(why),
    };
    let uids = range(subid::SUBUID, f.subuid).map_err(|w| said(uid, &w))?;
    let gids = range(subid::SUBGID, f.subgid).map_err(|w| said(uid, &w))?;
    // A file with lines and no name of the caller: a line by name is not
    // found, so the passwd that is not used gets the line.
    if let (Err(why), true, false) = (&f.name, present, uids.is_some() && gids.is_some()) {
        return Err(said(
            uid,
            &format!("{why}, so a line of /etc/subuid or /etc/subgid by name is not found"),
        ));
    }
    let (uids, gids) = match (uids, gids) {
        (Some(u), Some(g)) => (u, g),
        (None, None) => return Err(Refusal::Silent),
        (None, Some(_)) => {
            return Err(said(
                uid,
                "/etc/subgid has a range and /etc/subuid has none",
            ))
        }
        (Some(_), None) => {
            return Err(said(
                uid,
                "/etc/subuid has a range and /etc/subgid has none",
            ))
        }
    };
    // The highest id inside is the count; u32::MAX is no id.
    let fit = |r: Range| Range {
        count: r.count.min(u32::MAX - 1),
        ..r
    };
    let (uids, gids) = (fit(uids), fit(gids));
    let [uidmap, gidmap] = f.tools;
    let found = |t: Option<PathBuf>, name: &str| {
        t.ok_or_else(|| {
            said(
                uid,
                &format!(
                    "{name} is not on PATH (or in {} where PATH is empty)",
                    subid::TOOL_DIRS.join(", ")
                ),
            )
        })
    };
    let tools = [
        found(uidmap, subid::NEWUIDMAP)?,
        found(gidmap, subid::NEWGIDMAP)?,
    ];
    if let Some(why) = outside(f.maps.0, f.maps.1, uids, gids) {
        return Err(said(uid, &why));
    }
    Ok(Plan {
        maps: Maps::of_range((uid, f.gid), [uids, gids], tools),
        top: u64::from(uids.count.min(gids.count)),
        root: None,
    })
}

fn said(uid: u32, why: &str) -> Refusal {
    Refusal::Said(said_line(uid, why))
}

pub(super) fn said_line(uid: u32, why: &str) -> String {
    format!("the subordinate id range of uid {uid} is not used: {why}")
}

/// The line of a caller whose range podvm does not use, or `None`. A
/// foreground run computes it before it enters podvm's own namespace
/// ([`remember`]), where the caller is uid 0. A tool that refused the maps
/// ([`refused`]) comes first.
pub fn why_not() -> Option<String> {
    if let Some(w) = REFUSED.get() {
        return Some(w.clone());
    }
    REFUSAL.get().cloned().unwrap_or_else(said_now)
}

fn said_now() -> Option<String> {
    match host_check() {
        Err(Refusal::Said(w)) => Some(w),
        _ => None,
    }
}

static REFUSAL: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();

/// The line of a refusal of `newuidmap` or `newgidmap` in this process.
pub(super) static REFUSED: std::sync::OnceLock<String> = std::sync::OnceLock::new();

/// Keep [`why_not`] of this process before it enters a namespace.
pub fn remember() {
    let _ = REFUSAL.set(said_now());
    // TODO/probe.md T-2220: a range was planned where the host gives a plan.
    super::outcome::PLANNED.store(own_plan().is_some(), std::sync::atomic::Ordering::Relaxed);
}

/// Keep the line of a tool that refused the maps ([`write_maps`]): the
/// user namespace then maps one id, and [`why_not`] says why.
pub fn refused(uid: u32, why: &str) -> String {
    let line = said_line(uid, why);
    let _ = REFUSED.set(line.clone());
    line
}

impl Plan {
    /// The highest id that the maps hold (0 is the caller).
    pub fn top(&self) -> u64 {
        self.top
    }

    /// The range `(START, COUNT)` of a caller that is uid 0, or `None`.
    pub fn root(&self) -> Option<(u32, u32)> {
        self.root
    }
}

/// Run both tools of the plan on `pid`, the uid map first. `Err` gives
/// the one line of a tool that did not start or refused the map (a setuid
/// helper refuses a range that is not the caller's, or a host that gave it
/// no setuid bit). The tools say nothing on the terminal: the line says it.
pub fn write_maps(p: &Plan, pid: i32) -> Result<(), String> {
    if p.root.is_some() {
        return write_as_root(p, pid);
    }
    let Some(tools) = p.maps.tools() else {
        return Err("the plan names no newuidmap and newgidmap".into());
    };
    for (tool, line) in tools.iter().zip([p.maps.uid_line(), p.maps.gid_line()]) {
        let words: Vec<String> = String::from_utf8_lossy(line)
            .split_whitespace()
            .map(str::to_string)
            .collect();
        let status = Command::new(tool)
            .arg(pid.to_string())
            .args(&words)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
        match status {
            Err(e) => return Err(format!("{} did not start: {e}", tool.display())),
            Ok(s) if !s.success() => {
                return Err(format!(
                    "{} refused the map `{}` ({s})",
                    tool.display(),
                    words.join(" ")
                ))
            }
            Ok(_) => {}
        }
    }
    Ok(())
}

/// TODO/probe.md T-2286: host root writes the maps of `pid` itself, the
/// uid map first; `setgroups` stays `allow`, so the payload can change its
/// groups. `Err` gives the one line of the file that refused.
fn write_as_root(p: &Plan, pid: i32) -> Result<(), String> {
    for (name, line) in [
        ("uid_map", p.maps.uid_line()),
        ("gid_map", p.maps.gid_line()),
    ] {
        let path = format!("/proc/{pid}/{name}");
        std::fs::write(&path, line).map_err(|e| {
            let shown = String::from_utf8_lossy(line);
            format!("{path} refused the map `{}`: {e}", shown.trim())
        })?;
    }
    Ok(())
}
