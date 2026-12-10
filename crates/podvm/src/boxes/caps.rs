//! TODO/cli.md T-2274, T-2309: the clamp of the size of a box by `[caps]`
//! of the user's `config.toml` (PodUtils/podvm#785, requirement 2: "global
//! [caps] always clamping lower layers"). `size::sized` calls it after the
//! size from the host.

use super::size::Place;

/// A clamped size: the CPUs (thousandths), the memory (bytes) and the
/// line of each clamp.
pub type Clamped = (Option<u64>, Option<u64>, Vec<String>);

/// The least memory of a guest that `--podvm-mem` takes.
pub const LEAST_GUEST: u64 = 256 << 20;

/// Clamp a size by `caps` of the file `file` (TODO/cli.md T-2274, #785:
/// "global [caps] always clamping lower layers"). A value above its cap
/// becomes the cap, with one line. Where the box has no value, the cap is
/// its limit (a guest: the least of the cap and the default of the
/// guest). A native rung with no delegated cgroup2 subtree holds no
/// limit: one line says so. `Err`: a cap under what a guest can take.
pub fn clamp(
    cpus: Option<u64>,
    memory: Option<u64>,
    caps: super::user::Caps,
    place: Place,
    file: &str,
) -> Result<Clamped, String> {
    let mut lines = Vec::new();
    if place == (Place::Native { delegated: false }) {
        if caps != super::user::Caps::default() {
            lines.push(format!(
                "the [caps] of {file} do not hold on this rung: it holds a limit only in a \
                 delegated cgroup2 subtree, and this host delegates none"
            ));
        }
        return Ok((cpus, memory, lines));
    }
    let guest = place == Place::Guest;
    let mut cpus_out = cpus;
    if let Some(cap) = caps.cpus {
        // A guest takes whole vCPUs, rounded up: its cap is whole too.
        let cap = if guest { cap / 1000 * 1000 } else { cap };
        if cap == 0 {
            return Err(format!(
                "caps.max_cpus of {file} is under 1, and a guest of the machine tier takes \
                 at least 1 vCPU; raise it"
            ));
        }
        match cpus {
            Some(c) if c > cap => {
                lines.push(format!(
                    "caps.max_cpus of {file} clamps the CPUs of the box from {} to {}",
                    super::config::cpus_word(c),
                    super::config::cpus_word(cap)
                ));
                cpus_out = Some(cap);
            }
            Some(_) => {}
            None => cpus_out = Some(cap),
        }
    }
    let mut memory_out = memory;
    if let Some(cap) = caps.memory {
        if guest && cap < LEAST_GUEST {
            return Err(format!(
                "caps.max_memory of {file} is {} MiB, under the {} MiB that a guest of the \
                 machine tier takes; raise it",
                super::size::mib(cap),
                super::size::mib(LEAST_GUEST)
            ));
        }
        match memory {
            Some(m) if m > cap => {
                lines.push(format!(
                    "caps.max_memory of {file} clamps the memory of the box from {} MiB to {} \
                     MiB",
                    super::size::mib(m),
                    super::size::mib(cap)
                ));
                memory_out = Some(cap);
            }
            Some(_) => {}
            None if guest => memory_out = Some(cap.min(super::size::FLOOR_GUEST)),
            None => memory_out = Some(cap),
        }
    }
    Ok((cpus_out, memory_out, lines))
}

#[cfg(test)]
mod tests {
    use super::*;

    const G: u64 = 1 << 30;
    const M: u64 = 1 << 20;

    #[test]
    fn the_caps_of_the_user_clamp_each_size() {
        use crate::boxes::user::Caps;
        let caps = |c, m| Caps { cpus: c, memory: m };
        let nat = Place::Native { delegated: true };
        let bare = Place::Native { delegated: false };
        type Out = Result<(Option<u64>, Option<u64>, usize), &'static str>;
        // (the case, the CPUs, the memory, the caps, the place, the CPUs,
        // the memory and the count of lines, or a word of the refusal)
        type Case = (&'static str, Option<u64>, Option<u64>, Caps, Place, Out);
        let cases: Vec<Case> = vec![
            (
                "no caps",
                Some(3000),
                Some(G),
                caps(None, None),
                Place::Guest,
                Ok((Some(3000), Some(G), 0)),
            ),
            (
                "both above",
                Some(3000),
                Some(G),
                caps(Some(1000), Some(256 * M)),
                Place::Guest,
                Ok((Some(1000), Some(256 * M), 2)),
            ),
            (
                "both under",
                Some(1000),
                Some(256 * M),
                caps(Some(2000), Some(G)),
                Place::Guest,
                Ok((Some(1000), Some(256 * M), 0)),
            ),
            (
                "a guest rounds the cap down",
                Some(3000),
                None,
                caps(Some(1500), None),
                Place::Guest,
                Ok((Some(1000), None, 1)),
            ),
            (
                "a cap under one vCPU",
                Some(3000),
                None,
                caps(Some(500), None),
                Place::Guest,
                Err("at least 1 vCPU"),
            ),
            (
                "a cap under the least guest",
                None,
                Some(G),
                caps(None, Some(128 * M)),
                Place::Guest,
                Err("under the 256 MiB"),
            ),
            (
                "no size takes the cap",
                None,
                None,
                caps(Some(2000), Some(300 * M)),
                Place::Guest,
                Ok((Some(2000), Some(300 * M), 0)),
            ),
            (
                "no size, the guest default",
                None,
                None,
                caps(None, Some(4 * G)),
                Place::Guest,
                Ok((None, Some(super::super::size::FLOOR_GUEST), 0)),
            ),
            (
                "a native cap keeps its fraction",
                Some(3000),
                None,
                caps(Some(500), None),
                nat,
                Ok((Some(500), None, 1)),
            ),
            (
                "a native cap under 256 MiB",
                None,
                Some(G),
                caps(None, Some(64 * M)),
                nat,
                Ok((None, Some(64 * M), 1)),
            ),
            (
                "no delegation holds no cap",
                Some(3000),
                Some(G),
                caps(Some(1000), Some(M)),
                bare,
                Ok((Some(3000), Some(G), 1)),
            ),
            (
                "no delegation, no caps",
                None,
                None,
                caps(None, None),
                bare,
                Ok((None, None, 0)),
            ),
        ];
        for (name, c, m, cp, place, want) in cases {
            let got = clamp(c, m, cp, place, "/u/config.toml");
            match (got, want) {
                (Ok((gc, gm, lines)), Ok((wc, wm, n))) => {
                    assert_eq!((gc, gm, lines.len()), (wc, wm, n), "{name}: {lines:?}");
                    assert!(lines.iter().all(|l| l.contains("/u/config.toml")), "{name}");
                }
                (Err(e), Err(w)) => {
                    assert!(e.contains(w) && e.contains("/u/config.toml"), "{name}: {e}")
                }
                (got, want) => panic!("{name}: {got:?}, not {want:?}"),
            }
        }
    }
}
