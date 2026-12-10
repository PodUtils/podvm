//! TODO/cli.md T-2309: the size of a new box from the host.
//!
//! One pure function ([`decide`]) from the facts of the host to the size,
//! and the readers of the facts ([`Facts::read`]). A flag or a
//! `.podvm.toml` that gives a value keeps it: only the missing value is
//! sized. The rule:
//!
//! * CPUs: three quarters of the CPUs that this process may use
//!   (`available_parallelism` reads the affinity and the cgroup quota),
//!   at least one.
//! * Memory: three quarters of what the host leaves, which is the least
//!   of `MemAvailable` and the room under the `memory.max` of the cgroup
//!   of the caller and of each parent. A guest gets at least
//!   [`FLOOR_GUEST`]: below that the guest does not boot. Where the host
//!   leaves less than the floor, the box has no size and says so.
//! * A rung with no guest (a native tier) holds a limit only in a
//!   delegated cgroup2 subtree. With none, the box passes no limit, and
//!   says so, because `run` refuses a limit there.

use std::path::{Path, PathBuf};

/// The least memory of a guest of the machine tier (the default of the
/// guest, `machine/guest.rs`).
pub const FLOOR_GUEST: u64 = 512 << 20;
/// The least memory limit of a native tier.
pub const FLOOR_NATIVE: u64 = 128 << 20;
/// The most vCPUs of a guest (`--podvm-cpus`).
pub const MOST_VCPUS: u64 = 64;

/// What podvm reads of the host.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Facts {
    /// The CPUs that this process may use.
    pub cpus: u64,
    /// `MemAvailable`, in bytes.
    pub mem_available: Option<u64>,
    /// The room under the cgroup limit of the caller, in bytes.
    pub cgroup_left: Option<u64>,
}

/// What the rung does with a size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// A guest of the machine tier: `--podvm-mem` and `--podvm-cpus`.
    Guest,
    /// A native tier: `--memory` and `--cpus`, held by a cgroup. The flag
    /// is true where the host delegates a cgroup2 subtree.
    Native { delegated: bool },
}

/// The size of a new box.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Size {
    Given {
        cpus_milli: Option<u64>,
        memory: Option<u64>,
    },
    /// No size, and the line that says why.
    None(String),
}

pub fn mib(b: u64) -> u64 {
    b >> 20
}

/// The size of a box where the spec holds `have_cpus` and `have_memory`.
pub fn decide(f: &Facts, place: Place, have_cpus: bool, have_memory: bool) -> Size {
    if have_cpus && have_memory {
        return Size::Given {
            cpus_milli: None,
            memory: None,
        };
    }
    if let Place::Native { delegated: false } = place {
        return Size::None(
            "no size: this rung holds --memory and --cpus only in a delegated cgroup2 \
             subtree, and this host delegates none, so the box passes no limit"
                .into(),
        );
    }
    let cap = if place == Place::Guest {
        MOST_VCPUS
    } else {
        u64::MAX
    };
    let cpus_milli = (!have_cpus).then(|| (f.cpus * 3 / 4).clamp(1, cap) * 1000);
    let memory = if have_memory {
        None
    } else {
        let floor = if place == Place::Guest {
            FLOOR_GUEST
        } else {
            FLOOR_NATIVE
        };
        let left = [f.mem_available, f.cgroup_left].into_iter().flatten().min();
        match left {
            None => {
                return Size::None(
                    "no size: podvm cannot read the memory that the host leaves \
                     (MemAvailable), so the box passes no size"
                        .into(),
                )
            }
            Some(l) if l < floor => {
                return Size::None(format!(
                    "no size: the host leaves {} MiB, under the floor of {} MiB for a box on \
                     this rung, so the box passes no size",
                    mib(l),
                    mib(floor)
                ))
            }
            Some(l) => Some((((l / 4 * 3) >> 20) << 20).max(floor)),
        }
    };
    Size::Given { cpus_milli, memory }
}

/// The line of a size, for the banner: `size 3 CPUs, 1024 MiB`.
pub fn words(cpus_milli: Option<u64>, memory: Option<u64>) -> Option<String> {
    let mut v = Vec::new();
    if let Some(c) = cpus_milli {
        v.push(format!("{} CPUs", super::config::cpus_word(c)));
    }
    if let Some(m) = memory {
        v.push(format!("{} MiB", mib(m)));
    }
    (!v.is_empty()).then(|| format!("size {}", v.join(", ")))
}

/// `MemAvailable` of the text of `/proc/meminfo`, in bytes.
pub fn mem_available(meminfo: &str) -> Option<u64> {
    let kib: u64 = meminfo
        .lines()
        .find_map(|l| l.strip_prefix("MemAvailable:"))?
        .trim()
        .strip_suffix("kB")?
        .trim()
        .parse()
        .ok()?;
    kib.checked_mul(1024)
}

/// The room of one cgroup: its `memory.max` less its `memory.current`.
/// `None` where the limit is `max` or a word that is no number.
pub fn room(max: &str, current: &str) -> Option<u64> {
    let m: u64 = max.trim().parse().ok()?;
    let c: u64 = current.trim().parse().unwrap_or(0);
    Some(m.saturating_sub(c))
}

/// The cgroup2 path of a `/proc/self/cgroup` text (the line `0::PATH`).
pub fn own_cgroup(text: &str) -> Option<PathBuf> {
    let p = text.lines().find_map(|l| l.strip_prefix("0::"))?;
    let p = Path::new(p);
    (p.is_absolute() && !p.components().any(|c| c.as_os_str() == "..")).then(|| p.to_path_buf())
}

fn cgroup_left(root: &Path, own: &Path) -> Option<u64> {
    let mut dir = root.join(own.strip_prefix("/").unwrap_or(own));
    let mut least: Option<u64> = None;
    loop {
        if let Ok(max) = std::fs::read_to_string(dir.join("memory.max")) {
            let cur = std::fs::read_to_string(dir.join("memory.current")).unwrap_or_default();
            least = [least, room(&max, &cur)].into_iter().flatten().min();
        }
        if dir == root || !dir.pop() {
            return least;
        }
    }
}

impl Facts {
    pub fn read() -> Facts {
        let root = Path::new(podvm_probe::cgroup::ROOT);
        let own = std::fs::read_to_string("/proc/self/cgroup")
            .ok()
            .and_then(|t| own_cgroup(&t));
        Facts {
            cpus: std::thread::available_parallelism().map_or(1, |n| n.get() as u64),
            mem_available: std::fs::read_to_string("/proc/meminfo")
                .ok()
                .and_then(|t| mem_available(&t)),
            cgroup_left: own.and_then(|o| cgroup_left(root, &o)),
        }
    }
}

/// True where this host delegates a cgroup2 subtree to the caller.
pub fn delegated() -> bool {
    podvm_probe::cgroup::probe().verdict.is_delegated()
}

/// The spec of a new box with the size of the host for each limit that it
/// does not hold (TODO/cli.md T-2309), clamped by `[caps]` of the user's
/// `config.toml` (T-2274). One line on stderr where the rung cannot hold
/// the size, and one for each clamp. `Err` is the line of a user's file
/// that podvm refuses, or of a cap under the least size of a guest.
pub fn sized(
    spec: &super::record::Spec,
    route: super::rung::Route,
) -> Result<super::record::Spec, String> {
    let user = super::user::load().as_ref().map_err(Clone::clone)?;
    let place = match route {
        super::rung::Route::Machine => Place::Guest,
        super::rung::Route::Host => Place::Native {
            delegated: delegated(),
        },
    };
    let mut out = spec.clone();
    match decide(
        &Facts::read(),
        place,
        spec.cpus.is_some(),
        spec.memory.is_some(),
    ) {
        Size::Given { cpus_milli, memory } => {
            out.cpus = out.cpus.or(cpus_milli);
            out.memory = out.memory.or(memory);
        }
        Size::None(why) => eprintln!("podvm box: {why}"),
    }
    let Some(u) = user else {
        return Ok(out);
    };
    let (cpus, memory, lines) = super::caps::clamp(out.cpus, out.memory, u.caps, place, &u.file)?;
    for l in lines {
        eprintln!("podvm box: {l}");
    }
    out.cpus = cpus;
    out.memory = memory;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    const G: u64 = 1 << 30;
    const M: u64 = 1 << 20;

    fn f(cpus: u64, avail: Option<u64>, cg: Option<u64>) -> Facts {
        Facts {
            cpus,
            mem_available: avail,
            cgroup_left: cg,
        }
    }

    #[test]
    fn the_size_comes_from_the_host_and_its_guards() {
        let nat = Place::Native { delegated: true };
        let giv = |c, m| Size::Given {
            cpus_milli: c,
            memory: m,
        };
        let cases: Vec<(&str, Facts, Place, bool, bool, Size)> = vec![
            ("guest, 8 CPUs, 8 GiB", f(8, Some(8 * G), None), Place::Guest, false, false, giv(Some(6000), Some(6 * G))),
            ("one CPU is one", f(1, Some(8 * G), None), Place::Guest, false, false, giv(Some(1000), Some(6 * G))),
            ("two CPUs leave one", f(2, Some(8 * G), None), Place::Guest, false, false, giv(Some(1000), Some(6 * G))),
            ("vCPUs end at 64", f(256, Some(8 * G), None), Place::Guest, false, false, giv(Some(64000), Some(6 * G))),
            ("a native tier has no vCPU end", f(256, Some(8 * G), None), nat, false, false, giv(Some(192000), Some(6 * G))),
            ("the cgroup is lower", f(8, Some(8 * G), Some(2 * G)), Place::Guest, false, false, giv(Some(6000), Some(1536 * M))),
            ("the host is lower", f(8, Some(G), Some(2 * G)), Place::Guest, false, false, giv(Some(6000), Some(768 * M))),
            ("75% under the floor takes the floor", f(4, Some(600 * M), None), Place::Guest, false, false, giv(Some(3000), Some(512 * M))),
            ("the host leaves under the floor", f(4, Some(400 * M), None), Place::Guest, false, false, Size::None(
                "no size: the host leaves 400 MiB, under the floor of 512 MiB for a box on this rung, so the box passes no size".into())),
            ("a native floor is lower", f(4, Some(200 * M), None), nat, false, false, giv(Some(3000), Some(150 * M))),
            ("memory is not readable", f(4, None, None), Place::Guest, false, false, Size::None(
                "no size: podvm cannot read the memory that the host leaves (MemAvailable), so the box passes no size".into())),
            ("a given memory is kept", f(8, Some(8 * G), None), Place::Guest, false, true, giv(Some(6000), None)),
            ("a given CPU count is kept", f(8, Some(8 * G), None), Place::Guest, true, false, giv(None, Some(6 * G))),
            ("both given", f(8, None, None), Place::Guest, true, true, giv(None, None)),
            ("a given memory needs no read", f(8, None, None), Place::Guest, false, true, giv(Some(6000), None)),
        ];
        for (name, facts, place, hc, hm, want) in cases {
            assert_eq!(decide(&facts, place, hc, hm), want, "{name}");
        }
        let Size::None(why) = decide(
            &f(8, Some(8 * G), None),
            Place::Native { delegated: false },
            false,
            false,
        ) else {
            panic!("a native tier with no cgroup has a size")
        };
        assert!(why.contains("delegated cgroup2"), "{why}");
        assert_eq!(
            decide(
                &f(8, Some(8 * G), None),
                Place::Native { delegated: false },
                true,
                true
            ),
            giv(None, None)
        );
    }

    #[test]
    fn the_readers_take_the_lines_they_know() {
        assert_eq!(
            mem_available("MemTotal: 9 kB\nMemAvailable:   2048 kB\n"),
            Some(2 << 20)
        );
        assert_eq!(mem_available("MemAvailable: x kB\n"), None);
        assert_eq!(mem_available("MemTotal: 9 kB\n"), None);
        assert_eq!(room("1000\n", "400\n"), Some(600));
        assert_eq!(room("max\n", "400\n"), None);
        assert_eq!(room("100", "400"), Some(0));
        assert_eq!(own_cgroup("0::/a/b\n"), Some("/a/b".into()));
        assert_eq!(own_cgroup("0::/a/../b\n"), None);
        assert_eq!(own_cgroup("1:cpu:/a\n"), None);
        assert_eq!(
            words(Some(3000), Some(1 << 30)).as_deref(),
            Some("size 3 CPUs, 1024 MiB")
        );
        assert_eq!(words(None, None), None);
    }
}
