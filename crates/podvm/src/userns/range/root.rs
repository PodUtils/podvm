//! TODO/probe.md T-2286 (PodUtils/podvm#799): the subordinate range of a
//! caller that is uid 0, by opt-in. The identity stays the default: a host
//! root that sets no value of [`super::VAR`] gets the run as before.
//!
//! `PODVM_USERNS_RANGE=1` takes the lines of `root` in `/etc/subuid` and
//! `/etc/subgid`; `PODVM_USERNS_RANGE=START:COUNT` names the range. A
//! foreground run then opens podvm's own user, PID and UTS namespace (as
//! for a caller that is not uid 0, T-1909) with the maps `0 START COUNT`:
//! host uid 0 is not in the maps, so no process of the run can become it.
//! The helper of the maps is host root, outside the namespace, and writes
//! both maps itself (`setgroups` stays `allow`): no `newuidmap` is
//! necessary. The process then changes to uid 0 of the namespace, which is
//! host uid START.
//!
//! ⛔ podvm itself runs as host uid START in that namespace, so the store
//! must be a directory of uid START that START can reach. A store of host
//! root (`/root/.local/share/podvm`) is not: the run then goes as before,
//! with one line that says why. `PODVM_STORE` names another store.

use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;

use pod_hostprobe::subid::{self, Range};
use pod_hostprobe::userns::Maps;

use super::fits::outside;
use super::plan::{Plan, Refusal};

/// What the value of [`super::VAR`] asks of a caller that is uid 0.
#[derive(Debug, PartialEq, Eq)]
pub enum Ask {
    /// No range: the identity, as before (no value, `0`, or another word).
    No,
    /// `1`: the lines of `root` in `/etc/subuid` and `/etc/subgid`.
    Lines,
    /// `START:COUNT`: this range for the uids and the gids.
    Named(Range),
}

/// The [`Ask`] of the value `var`, or the line of a value `START:COUNT`
/// that is not a range: START of 1 or more (host uid 0 stays out of the
/// maps), COUNT of 1 or more, and the last id under `u32::MAX`.
pub fn ask(var: Option<&str>) -> Result<Ask, String> {
    let Some(v) = var else {
        return Ok(Ask::No);
    };
    if v == "1" {
        return Ok(Ask::Lines);
    }
    let Some((s, c)) = v.split_once(':') else {
        return Ok(Ask::No);
    };
    let number = |w: &str| {
        w.parse::<u32>()
            .ok()
            .filter(|_| !w.is_empty() && w.bytes().all(|b| b.is_ascii_digit()))
    };
    let bad = |why: &str| format!("{} value {v:?} is not START:COUNT: {why}", super::VAR);
    let (Some(start), Some(count)) = (number(s), number(c)) else {
        return Err(bad("each part is a decimal number of 32 bits"));
    };
    if start == 0 {
        return Err(bad("a START of 0 maps uid 0 of the host"));
    }
    if count == 0 {
        return Err(bad("a COUNT of 0 maps no id"));
    }
    if start.checked_add(count).is_none_or(|end| end == u32::MAX) {
        return Err(bad("the range goes past the last id"));
    }
    Ok(Ask::Named(Range { start, count }))
}

/// What the host gives for the plan of uid 0.
pub(super) struct RootFacts<'a> {
    pub(super) ask: Result<Ask, String>,
    pub(super) subuid: Result<Option<Vec<u8>>, String>,
    pub(super) subgid: Result<Option<Vec<u8>>, String>,
    pub(super) maps: (&'a str, &'a str),
    /// The store, for the uid and the gid START: `Err` gives why START
    /// cannot use it ([`store_for`]).
    pub(super) store: &'a dyn Fn(u32, u32) -> Result<(), String>,
}

/// The ranges of uid 0, or why there are none. [`Refusal::Silent`] where
/// the caller does not ask; else each defect is one line.
pub(super) fn decide_root(f: RootFacts) -> Result<[Range; 2], Refusal> {
    let said = |why: &str| Refusal::Said(super::plan::said_line(0, why));
    let ranges = match f.ask.map_err(|w| said(&w))? {
        Ask::No => return Err(Refusal::Silent),
        Ask::Named(r) => [r, r],
        Ask::Lines => {
            let range = |path: &str, bytes: Result<Option<Vec<u8>>, String>| match bytes {
                Ok(Some(b)) => match subid::find(&b, Some("root"), 0) {
                    Ok(Some(r)) => Ok(r),
                    Ok(None) => Err(format!("{path} has no line of root")),
                    Err(why) => Err(format!("{path} is not used: {why}")),
                },
                Ok(None) => Err(format!("{path} is missing")),
                Err(why) => Err(why),
            };
            [
                range(subid::SUBUID, f.subuid).map_err(|w| said(&w))?,
                range(subid::SUBGID, f.subgid).map_err(|w| said(&w))?,
            ]
        }
    };
    for (file, r) in [(subid::SUBUID, ranges[0]), (subid::SUBGID, ranges[1])] {
        if r.start == 0 {
            return Err(said(&format!(
                "the range of root in {file} starts at 0, so it maps uid 0 of the host"
            )));
        }
    }
    if let Some(why) = outside(f.maps.0, f.maps.1, ranges[0], ranges[1]) {
        return Err(said(&why));
    }
    (f.store)(ranges[0].start, ranges[1].start).map_err(|w| said(&w))?;
    Ok(ranges)
}

/// The plan of the ranges `r`: the maps `0 START COUNT`, which host root
/// writes itself, and the highest id inside (COUNT - 1).
pub(super) fn plan_of(r: [Range; 2]) -> Plan {
    let fit = |r: Range| Range {
        count: r.count.min(u32::MAX - 1),
        ..r
    };
    let (u, g) = (fit(r[0]), fit(r[1]));
    let line = |r: Range| format!("0 {} {}\n", r.start, r.count).into_bytes();
    Plan {
        maps: Maps::of_lines(line(u), line(g)),
        top: u64::from(u.count.min(g.count)) - 1,
        root: Some((u.start, u.count)),
    }
}

/// Can a process of the uid and the gid `id` search the directory of the
/// mode `mode` and of the owner `owner` (uid, gid)? The bits of the owner,
/// the group or the others, as the kernel checks them.
pub(super) fn searchable(mode: u32, owner: (u32, u32), id: (u32, u32)) -> bool {
    let bit = if owner.0 == id.0 {
        0o100
    } else if owner.1 == id.1 {
        0o010
    } else {
        0o001
    };
    mode & bit != 0
}

/// Can the uid and the gid `id` reach `dir`: each directory from `/` to it
/// (with `dir` where `this`) searchable? A directory that does not exist is
/// left out. `Err`: the first directory that refuses, in one line.
pub(super) fn reach(dir: &Path, id: (u32, u32), this: bool, what: &str) -> Result<(), String> {
    for a in dir.ancestors().skip(usize::from(!this)) {
        let m = match std::fs::metadata(a) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(format!("{what} {}: {}: {e}", dir.display(), a.display())),
        };
        if !searchable(m.mode(), (m.uid(), m.gid()), id) {
            return Err(format!(
                "uid {} cannot reach {what} {}: {} has the mode {:o} of uid {}",
                id.0,
                dir.display(),
                a.display(),
                m.mode() & 0o7777,
                m.uid()
            ));
        }
    }
    Ok(())
}

/// Is the store `root` usable by the uid and the gid `id`: each directory
/// above it searchable, and `root` a directory of the uid? A store that
/// does not exist yet is made, as podvm makes a store, and given to the
/// uid; a directory above it that this call makes takes the mode 755.
pub(super) fn store_at(root: &Path, id: (u32, u32)) -> Result<(), String> {
    let shown = root.display();
    let hint = |w: String| {
        format!(
            "{w}; set PODVM_STORE to a directory of uid {} that it can reach",
            id.0
        )
    };
    let above = || reach(root, id, false, "the store").map_err(hint);
    above()?;
    match std::fs::symlink_metadata(root) {
        Ok(m) if m.is_dir() && m.uid() == id.0 => return table_of(root, id),
        Ok(m) if m.is_dir() => {
            return Err(format!(
                "the store {shown} belongs to uid {}, not to uid {}; set PODVM_STORE to a \
                 directory of uid {}",
                m.uid(),
                id.0,
                id.0
            ))
        }
        Ok(_) => return Err(format!("the store {shown} is not a directory")),
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
            return Err(format!("the store {shown}: {e}"))
        }
        Err(_) => {}
    }
    let mut made = Vec::new();
    let mut at = Some(root);
    while let Some(d) = at.filter(|d| !d.exists()) {
        made.push(d.to_path_buf());
        at = d.parent();
    }
    let make = || -> std::io::Result<()> {
        for d in made.iter().rev() {
            std::fs::create_dir(d)?;
            std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o755))?;
        }
        std::os::unix::fs::chown(root, Some(id.0), Some(id.1))
    };
    make().map_err(|e| format!("the store {shown} could not be made for uid {}: {e}", id.0))?;
    above()
}

/// The table of the runs of the store `root` (`containers.json`), where it
/// exists, belongs to the uid of `id` too: a verb of host root without the
/// range replaced it, and the run with the range could not record itself
/// (TODO/supervise.md T-1851).
fn table_of(root: &Path, id: (u32, u32)) -> Result<(), String> {
    let table = root.join("containers.json");
    match std::fs::symlink_metadata(&table) {
        Ok(m) if m.uid() != id.0 => Err(format!(
            "{} belongs to uid {}, not to uid {}: a verb of uid 0 without {} wrote it; \
             chown -R {}:{} {}",
            table.display(),
            m.uid(),
            id.0,
            super::VAR,
            id.0,
            id.1,
            root.display()
        )),
        _ => Ok(()),
    }
}

/// The places of this process for the ids START: `HOME` and
/// `XDG_CONFIG_HOME`, where podvm reads its configuration and the
/// credentials of a registry, reachable ([`reach`]), and [`store_at`] of
/// the store (`PODVM_STORE`, else the root under `XDG_DATA_HOME` or
/// `HOME`). A home of host root (`/root`, mode 700) is not reachable: the
/// line names it.
pub(super) fn places_for(uid: u32, gid: u32) -> Result<(), String> {
    for var in ["HOME", "XDG_CONFIG_HOME"] {
        let Some(dir) = std::env::var_os(var).map(std::path::PathBuf::from) else {
            continue;
        };
        if dir.is_absolute() {
            reach(&dir, (uid, gid), true, var)
                .map_err(|w| format!("{w}; set {var} to a directory that uid {uid} can reach"))?;
        }
    }
    let root = podvm_image::default_root().map_err(|e| format!("no store: {e}"))?;
    store_at(&root, (uid, gid))
}

unsafe extern "C" {
    fn setgroups(n: usize, list: *const u32) -> i32;
    fn setresgid(r: u32, e: u32, s: u32) -> i32;
    fn setresuid(r: u32, e: u32, s: u32) -> i32;
    fn prctl(option: i32, arg2: u64, arg3: u64, arg4: u64, arg5: u64) -> i32;
}

/// `PR_SET_DUMPABLE` of `<linux/prctl.h>`.
const PR_SET_DUMPABLE: i32 = 4;

/// After the maps of uid 0: this process is still host uid 0, which the
/// maps do not hold. It changes to uid 0 and gid 0 of the namespace (host
/// START), with no supplementary group. `Err`: the call that failed.
///
/// The change of the ids makes the process not dumpable, and the files of
/// `/proc/self` of a process that is not dumpable belong to uid 0 of the
/// namespace of its program: host root, which the maps do not hold. The
/// nested namespace of pod-enter then could not write its
/// `/proc/self/uid_map` (EACCES), so the process is dumpable again, as a
/// process of a caller that is not uid 0 is.
pub fn become_zero() -> Result<(), String> {
    let calls: [(&str, &dyn Fn() -> i32); 4] = [
        // SAFETY: an empty list.
        ("setgroups", &|| unsafe { setgroups(0, std::ptr::null()) }),
        // SAFETY: plain ids.
        ("setresgid", &|| unsafe { setresgid(0, 0, 0) }),
        // SAFETY: plain ids.
        ("setresuid", &|| unsafe { setresuid(0, 0, 0) }),
        // SAFETY: a plain option.
        ("prctl(PR_SET_DUMPABLE)", &|| unsafe {
            prctl(PR_SET_DUMPABLE, 1, 0, 0, 0)
        }),
    ];
    for (name, call) in calls {
        if call() != 0 {
            return Err(format!(
                "{name} in the user namespace of uid 0: {}",
                std::io::Error::last_os_error()
            ));
        }
    }
    Ok(())
}

/// The ranges of uid 0 of this process, or why there are none; one
/// computation for each process ([`root_plan`], [`root_check`]).
fn checked() -> &'static Result<[Range; 2], Refusal> {
    static ONCE: std::sync::OnceLock<Result<[Range; 2], Refusal>> = std::sync::OnceLock::new();
    ONCE.get_or_init(|| {
        let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
        let maps = (read("/proc/self/uid_map"), read("/proc/self/gid_map"));
        decide_root(RootFacts {
            ask: ask(std::env::var(super::VAR).ok().as_deref()),
            subuid: super::plan::bounded(subid::SUBUID),
            subgid: super::plan::bounded(subid::SUBGID),
            maps: (&maps.0, &maps.1),
            store: &places_for,
        })
    })
}

/// The plan of uid 0 where it asks and the host gives the range.
pub fn root_plan() -> Option<Plan> {
    checked().as_ref().ok().map(|r| plan_of(*r))
}

/// Does uid 0 ask for the range ([`ask`])? A value that is not a range
/// asks too: [`root_check`] then says its line.
pub fn root_asks() -> bool {
    ask(std::env::var(super::VAR).ok().as_deref()) != Ok(Ask::No)
}

/// True where uid 0 gets the range; else its line on stderr where it
/// asked, and false.
pub fn root_check() -> bool {
    match checked() {
        Ok(_) => true,
        Err(Refusal::Said(w)) => {
            eprintln!("podvm: {w}; the payload keeps the ids of the host (TODO/probe.md T-2286)");
            false
        }
        Err(Refusal::Silent) => false,
    }
}

/// Does the verb of `argv` only read and write the store, so that uid 0
/// that asks for its range runs it in a user namespace with the range
/// ([`super::enter_alone`])? The store of such a run belongs to START: a
/// file that host root writes there (`containers.json` after `rm`) would
/// belong to host root, which the next run with the range sees as 65534
/// and cannot replace. Each other verb keeps the ids of the host: `run`
/// and `cp` and `exec` of a container that is not running take the range
/// on their own path, and `start`, `create` and `run -d` do not take it.
pub fn store_verb(argv: &[String]) -> bool {
    const VERBS: [&str; 19] = [
        "rm", "wait", "kill", "stop", "logs", "ps", "pull", "save", "load", "import", "login",
        "logout", "extract", "images", "rmi", "tag", "inspect", "verify", "image",
    ];
    const IN_CONTAINER: [&str; 11] = [
        "rm", "prune", "ls", "list", "ps", "inspect", "logs", "stop", "kill", "wait", "rename",
    ];
    let word = |n: usize| argv.get(n).map(String::as_str).unwrap_or("");
    VERBS.contains(&word(1)) || (word(1) == "container" && IN_CONTAINER.contains(&word(2)))
}

/// In `userns::enter_if`, with one thread: a verb of the store
/// ([`store_verb`]) of uid 0 that asks for its range enters a user
/// namespace with it. True where it entered; a namespace that does not
/// open stops podvm with one line and 125, as the store must stay START's.
pub fn root_store_entry(argv: &[String]) -> bool {
    if !(root_asks() && store_verb(argv) && root_plan().is_some()) {
        return false;
    }
    if !super::enter_alone() {
        eprintln!(
            "podvm: the user namespace with the subordinate id range of uid 0 did not open, \
             so the store of the range stays as it is (TODO/probe.md T-2286)"
        );
        std::process::exit(125);
    }
    true
}

/// Does uid 0 enter its foreground run with its range? `foreground`: the
/// entry of `userns::wanted` holds for the verb. Where uid 0 asks and the
/// host does not give the range, one line ([`root_check`]).
///
/// ⛔ `run -d`, `create`, `start` and `restart` (and a `run` that takes no
/// entry, `--podvm-tier`) of uid 0 that asks stop with one line and 125: a
/// launcher of host root writes the table of the store (`containers.json`,
/// mode 600) as host root, and each later verb with the range then cannot
/// read it.
pub fn root_run(argv: &[String], foreground: bool) -> bool {
    if !root_asks() {
        return false;
    }
    let verb = argv.get(1).map(String::as_str).unwrap_or("");
    if !foreground && ["run", "create", "start", "restart"].contains(&verb) {
        eprintln!(
            "podvm {verb}: the subordinate id range of uid 0 ({}) serves a foreground run only; \
             unset it for this verb (TODO/probe.md T-2286)",
            super::VAR
        );
        std::process::exit(125);
    }
    foreground && root_check()
}

/// The range of uid 0 that this namespace maps, `(START, COUNT)`: the
/// banner and the report say `ownership: mapped (0 -> START, COUNT ids)`.
pub fn root_mapped() -> Option<(u32, u32)> {
    MAPPED.get().copied()
}

/// Set where the maps of uid 0 went in (`userns::mapped`).
pub(crate) static MAPPED: std::sync::OnceLock<(u32, u32)> = std::sync::OnceLock::new();

#[cfg(test)]
mod tests;
