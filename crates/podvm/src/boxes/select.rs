//! TODO/cli.md T-2307 (PodUtils/podvm#783, requirement 2): the rung of a
//! box from the ladder of `pod-hostprobe`, under the trust of the box.
//!
//! One function, [`choose`], gives the rung for `podvm box` and for the
//! `box` rows of `podvm doctor`, so the two name the same rung.
//!
//! ⛔ The grade, the trust and the transport are independent (the comment
//! of 2026-12-07 on #783): podvm never takes an emulated guest, a weaker
//! kernel or a weaker trust to find a rung. Where the trust asks for a
//! grade that no rung that a box can take gives, the box is refused with
//! [`EXIT_BELOW_TRUST`] and one line for each stronger rung, unless the
//! caller gives `--allow-degraded`.
//!
//! T-2312: the profile of the box ([`Profile`]) filters the ladder
//! before the trust: a rung outside the profile is never taken, and
//! `--allow-degraded` does not cross it.

use pod_hostprobe::ladder::{Assessed, Grade, Ladder, Rung};
pub use podvm_probe::exit::EXIT_BELOW_TRUST;

use super::profile::{Kernel, Profile, EXIT_OUTSIDE_PROFILE};
use super::rung::Route;

/// The trust of the payload of a box.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Trust {
    /// The payload is the user's own: each grade holds (the default, the
    /// behaviour of T-2305).
    #[default]
    Trusted,
    /// The payload can be hostile: the box needs a boundary that holds
    /// against it, `isolated_container` or stronger.
    Untrusted,
}

impl Trust {
    pub const ALL: [Trust; 2] = [Trust::Trusted, Trust::Untrusted];

    pub fn word(self) -> &'static str {
        match self {
            Trust::Trusted => "trusted",
            Trust::Untrusted => "untrusted",
        }
    }

    pub fn of_word(w: &str) -> Option<Trust> {
        Trust::ALL.into_iter().find(|t| t.word() == w)
    }

    /// The weakest grade that the trust takes; `None`: each grade.
    pub fn minimum(self) -> Option<Grade> {
        match self {
            Trust::Trusted => None,
            Trust::Untrusted => Some(Grade::IsolatedContainer),
        }
    }
}

/// The trust and the profile of one call, and whether the caller takes a
/// weaker rung.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Policy {
    pub trust: Trust,
    /// `--allow-degraded`: take the strongest rung that a box can take
    /// and the profile admits where none meets the trust, with one line
    /// that says so.
    pub allow_degraded: bool,
    /// The kernel contract (TODO/cli.md T-2312).
    pub profile: Profile,
}

/// The route of a box on `rung`, or why `podvm box` does not take it.
pub fn route_of(rung: Rung) -> Result<Route, &'static str> {
    match rung {
        // T-2312: TCG is the machine tier where /dev/kvm does not open;
        // only a profile with allow_emulation admits it.
        Rung::MachineKvm | Rung::Tcg => Ok(Route::Machine),
        Rung::Namespace | Rung::OverlayChroot | Rung::Userland => Ok(Route::Host),
        Rung::MachinePvm => Err(
            "podvm box does not drive the PVM route of the machine tier (the settings of a \
             PVM host kernel) yet",
        ),
        Rung::Incus => Err(
            "the verbs of a box (exec, stop, start, rm) do not reach an instance of incus \
             yet (TODO/cli.md T-2307)",
        ),
        Rung::Runsc => Err(
            "podvm run -d does not take --podvm-tier=runsc: the runsc tier serves a \
             foreground run only (TODO/enter.md T-1729)",
        ),
        Rung::Uml => Err("podvm has no launcher of User Mode Linux"),
    }
}

/// The answer of [`choose`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Choice {
    /// Make the box on `route`. `rung` and `grade` are `None` where no
    /// rung of the ladder is available to a box: `run -d` then decides,
    /// and refuses with its own line. `degraded` is the line of a rung
    /// below the trust that `--allow-degraded` took.
    Take {
        rung: Option<Rung>,
        grade: Option<Grade>,
        route: Route,
        degraded: Option<String>,
    },
    /// No box: the exit code ([`EXIT_BELOW_TRUST`] or
    /// [`EXIT_OUTSIDE_PROFILE`]) and the lines of the refusal, the head
    /// and one for each rung that the box cannot take.
    Refuse { code: i32, lines: Vec<String> },
}

/// The line of one rung that the box does not take under `profile`.
fn why_not(a: &Assessed, profile: Profile) -> String {
    let why = match (a.available, profile.admits(a.rung), route_of(a.rung)) {
        (false, ..) => format!(
            "not available: {}",
            a.reason.as_deref().unwrap_or("no reason")
        ),
        (true, Err(why), _) | (true, Ok(()), Err(why)) => format!("available, and {why}"),
        (true, Ok(()), Ok(_)) => "available".to_string(),
    };
    format!("{} ({}): {why}", a.rung.word(), a.isolation_grade.word())
}

/// The rung of a box on the ladder `l` under `p`: the first rung in the
/// order of the rank that the profile admits, that is available, that a
/// box can take ([`route_of`]) and whose grade meets the minimum of the
/// trust. Under `kernel own` with no such rung, the box is refused
/// ([`EXIT_OUTSIDE_PROFILE`]) whatever the trust: `run -d` would decide
/// on a rung of the kernel of the host.
pub fn choose(l: &Ladder, p: Policy) -> Choice {
    let open: Vec<(&Assessed, Route)> = l
        .rungs
        .iter()
        .filter(|a| a.available && p.profile.admits(a.rung).is_ok())
        .filter_map(|a| route_of(a.rung).ok().map(|r| (a, r)))
        .collect();
    if p.profile.kernel == Kernel::Own && open.is_empty() {
        let mut lines = vec![p.profile.refusal_head()];
        lines.extend(
            l.rungs
                .iter()
                .filter(|a| p.profile.admits(a.rung).is_ok())
                .map(|a| format!("  {}", why_not(a, p.profile))),
        );
        return Choice::Refuse {
            code: EXIT_OUTSIDE_PROFILE,
            lines,
        };
    }
    let take = |c: Option<&(&Assessed, Route)>, degraded| Choice::Take {
        rung: c.map(|(a, _)| a.rung),
        grade: c.map(|(a, _)| a.isolation_grade),
        route: c.map_or(Route::Host, |(_, r)| *r),
        degraded,
    };
    let Some(min) = p.trust.minimum() else {
        return take(open.first(), None);
    };
    if let Some(c) = open.iter().find(|(a, _)| a.isolation_grade.meets(min)) {
        return take(Some(c), None);
    }
    let stronger: Vec<String> = l
        .rungs
        .iter()
        .filter(|a| a.isolation_grade.meets(min))
        .map(|a| why_not(a, p.profile))
        .collect();
    if p.allow_degraded {
        let line = format!(
            "--allow-degraded: no rung at or above {} that a box can take ({}); the box \
             takes a weaker rung",
            min.word(),
            stronger.join("; ")
        );
        return take(open.first(), Some(line));
    }
    let mut lines = vec![format!(
        "the trust {} asks for the grade {} or stronger, and no rung of this host that a box \
         can take has it; no box is made (exit {EXIT_BELOW_TRUST}). Give --allow-degraded to \
         take a weaker rung. The stronger rungs:",
        p.trust.word(),
        min.word()
    )];
    lines.extend(stronger.into_iter().map(|s| format!("  {s}")));
    Choice::Refuse {
        code: EXIT_BELOW_TRUST,
        lines,
    }
}

/// The check of a kept box, whose grade is `grade` (the word of its
/// record; `None` where the record names none) on the rung `rung`.
/// `Err`: the line of the refusal. `Ok(Some)`: the line of a weaker rung
/// that `--allow-degraded` took.
pub fn check_kept(
    name: &str,
    rung: &str,
    grade: Option<&str>,
    p: Policy,
) -> Result<Option<String>, String> {
    let Some(min) = p.trust.minimum() else {
        return Ok(None);
    };
    if grade.and_then(Grade::of_word).is_some_and(|g| g.meets(min)) {
        return Ok(None);
    }
    let what = format!(
        "the box {name} is on the rung {rung} (grade {}), and the trust {} asks for the \
         grade {} or stronger",
        grade.filter(|g| !g.is_empty()).unwrap_or("-"),
        p.trust.word(),
        min.word()
    );
    if p.allow_degraded {
        return Ok(Some(format!("--allow-degraded: {what}")));
    }
    Err(format!(
        "{what}; no command runs (exit {EXIT_BELOW_TRUST}). Give --allow-degraded, or \
         remove the box with podvm box rm {name}, so that the next podvm box makes it on a \
         rung that the trust takes"
    ))
}

impl super::record::Spec {
    /// The policy of the box of this spec.
    pub fn policy(&self) -> Policy {
        Policy {
            trust: self.trust,
            allow_degraded: self.allow_degraded,
            profile: self.profile,
        }
    }
}

/// The route of a new box of `spec` on the ladder of `findings` and of the
/// checks of incus and runsc ([`super::rung::Outside::measure`]), and the
/// ladder. `Err` is [`EXIT_BELOW_TRUST`] or [`EXIT_OUTSIDE_PROFILE`]
/// after the lines of the refusal.
///
/// T-2317: the ladder counts the pinned store QEMU ([`super::qemu::lift`]).
/// With `fetch`, a guest whose store copy is not there yet fetches it now,
/// with the lines of `run`; where the fetch fails, the selection runs again
/// on the measured legs, with the failure in the reason of the emulator.
pub fn route_for(
    findings: &mut podvm_probe::Findings,
    store_root: Option<&std::path::Path>,
    spec: &super::record::Spec,
    fetch: bool,
) -> Result<(Route, Ladder), i32> {
    use crate::doctor::machine_state::{pin_for_host, qemu};
    let outside = super::rung::Outside::measure(store_root);
    let host = crate::qemu_choice::Host::here("PODVM_QEMU", podvm_probe::QEMU);
    let measured = findings.rows.clone();
    let q = qemu(&host, pin_for_host(), None);
    super::qemu::lift(&mut findings.rows, &q);
    let mut ladder = super::rung::ladder(findings, outside.clone());
    let mut choice = choose(&ladder, spec.policy());
    if fetch
        && super::qemu::fetch_first(&choice, &q)
        && let Err(why) = crate::windows::tools::fetched("box")
    {
        findings.rows = measured;
        super::qemu::lift(&mut findings.rows, &qemu(&host, None, Some(&why)));
        ladder = super::rung::ladder(findings, outside);
        choice = choose(&ladder, spec.policy());
    }
    match choice {
        Choice::Take {
            route, degraded, ..
        } => {
            if let Some(l) = degraded {
                eprintln!("podvm box: {l}");
            }
            Ok((route, ladder))
        }
        Choice::Refuse { code, lines } => {
            for l in &lines {
                eprintln!("podvm box: {l}");
            }
            Err(code)
        }
    }
}

/// The refusal of a trust or a profile before the store opens, so that
/// it makes no file: where the trust has a minimum and no
/// `--allow-degraded` is given, or the profile asks for a kernel of its
/// own, and the store has no record of the box `name` (a kept box is
/// checked against its own rung in `keep::ready`). The probe runs now,
/// as in `podvm doctor`, and reads no cache of the store. It fetches no
/// QEMU: a fetch that fails later refuses in the make (T-2317).
pub fn precheck(name: &str, spec: &super::record::Spec) -> Result<(), i32> {
    let p = spec.policy();
    let trust = p.trust.minimum().is_some() && !p.allow_degraded;
    if !trust && p.profile.kernel == Kernel::Shared {
        return Ok(());
    }
    let root = podvm_image::default_root().ok();
    if let Some(r) = &root
        && !matches!(super::record::read(r, name), Ok(None))
    {
        return Ok(());
    }
    route_for(&mut podvm_probe::run(), root.as_deref(), spec, false).map(|_| ())
}

/// One `box` row of `podvm doctor`: the rung that a box of `trust` and
/// `profile` takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answer {
    pub trust: Trust,
    pub profile: Profile,
    pub choice: Choice,
}

/// The answer of each profile and each trust, with no
/// `--allow-degraded`: the default profile first.
pub fn answers(l: &Ladder) -> Vec<Answer> {
    Profile::ALL
        .into_iter()
        .flat_map(|profile| Trust::ALL.into_iter().map(move |trust| (profile, trust)))
        .map(|(profile, trust)| Answer {
            trust,
            profile,
            choice: choose(
                l,
                Policy {
                    trust,
                    allow_degraded: false,
                    profile,
                },
            ),
        })
        .collect()
}

impl Answer {
    /// The line of the text output of `doctor`; the JSON has the same
    /// facts.
    pub fn line(&self) -> String {
        let head = format!("box {}, {}", self.trust.word(), self.profile.words());
        match &self.choice {
            Choice::Take {
                rung, grade, route, ..
            } => format!(
                "{head}: {} (grade {}); podvm run -d {}",
                rung.map_or("-", Rung::word),
                grade.map_or("-", Grade::word),
                match route.flags() {
                    [] => "with no tier flag".to_string(),
                    f => f.join(" "),
                }
            ),
            Choice::Refuse { code, lines } => format!(
                "{head}: refused (exit {code}): {}",
                lines
                    .iter()
                    .skip(1)
                    .map(|l| l.trim())
                    .collect::<Vec<_>>()
                    .join("; ")
            ),
        }
    }

    /// The object of `doctor --json`.
    pub fn json(&self) -> serde_json::Value {
        use serde_json::json;
        let (rung, grade, flags, refusal, exit) = match &self.choice {
            Choice::Take {
                rung, grade, route, ..
            } => (
                json!(rung.map(Rung::word)),
                json!(grade.map(Grade::word)),
                json!(route.flags()),
                json!(null),
                json!(null),
            ),
            Choice::Refuse { code, lines } => (
                json!(null),
                json!(null),
                json!(null),
                json!(lines.iter().skip(1).map(|l| l.trim()).collect::<Vec<_>>()),
                json!(code),
            ),
        };
        json!({
            "trust": self.trust.word(),
            "kernel_policy": self.profile.kernel.word(),
            "allow_emulation": self.profile.allow_emulation,
            "rung": rung,
            "grade": grade,
            "flags": flags,
            "refusal": refusal,
            "exit": exit,
        })
    }
}
