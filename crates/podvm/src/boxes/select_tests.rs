//! TODO/cli.md T-2307: one table of the selection of the rung of a box:
//! the facts of the ladder, the trust, `--allow-degraded`, and the rung or
//! the refusal.

use pod_hostprobe::ladder::{Assessed, Grade, Ladder, Rung};

use super::rung::Route;
use super::select::{answers, check_kept, choose, route_of, Choice, Policy, Trust};

/// A ladder of each rung of `Rung::ALL`, ranked, with the rungs of `on`
/// available and each other one refused with the reason `no WORD`.
fn ladder(on: &[Rung]) -> Ladder {
    let rungs = Rung::ALL
        .into_iter()
        .map(|rung| {
            let available = on.contains(&rung);
            Assessed {
                rung,
                available,
                isolation_grade: pod_hostprobe::ladder::grade_of(rung),
                reason: (!available).then(|| format!("no {}", rung.word())),
                fix: None,
                isolation: None,
            }
        })
        .collect();
    Ladder {
        rungs: pod_hostprobe::ladder::rank(rungs),
        minimum: None,
        selected: None,
    }
}

#[test]
fn the_rung_of_a_box_meets_its_trust_or_the_box_is_refused() {
    use Rung::*;
    let (t, u) = (Trust::Trusted, Trust::Untrusted);
    // (the available rungs, the trust, --allow-degraded, the rung taken
    // or None for a refusal, the route, words of the lines)
    #[allow(clippy::type_complexity)]
    let cases: &[(&[Rung], Trust, bool, Option<Option<Rung>>, Route, &[&str])] = &[
        // The cloud host: no KVM, TCG, the namespace rung.
        (
            &[Tcg, Namespace, OverlayChroot],
            t,
            false,
            Some(Some(Namespace)),
            Route::Host,
            &[],
        ),
        (
            &[Tcg, Namespace, OverlayChroot],
            u,
            false,
            None,
            Route::Host,
            &[
                "the trust untrusted asks for the grade isolated_container",
                "machine/kvm (hardware_vm): not available: no machine/kvm",
                "tcg (emulated_vm): available, and an emulated guest is an opt-in",
                "incus (isolated_container): not available: no incus",
                "runsc (isolated_container): not available: no runsc",
                "uml (isolated_container): not available: no uml",
                "exit 79",
            ],
        ),
        (
            &[Tcg, Namespace],
            u,
            true,
            Some(Some(Namespace)),
            Route::Host,
            &[
                "--allow-degraded: no rung at or above isolated_container",
                "tcg (emulated_vm)",
            ],
        ),
        // A KVM host: each trust takes the guest.
        (
            &[MachineKvm, Namespace],
            t,
            false,
            Some(Some(MachineKvm)),
            Route::Machine,
            &[],
        ),
        (
            &[MachineKvm, Namespace],
            u,
            false,
            Some(Some(MachineKvm)),
            Route::Machine,
            &[],
        ),
        // A rung that the ladder has and the box does not take is never a
        // way around the trust: runsc and incus are available here.
        (
            &[Runsc, Incus, Namespace],
            u,
            false,
            None,
            Route::Host,
            &["runsc (isolated_container): available, and podvm run -d does not take"],
        ),
        (
            &[Runsc, Incus, Namespace],
            t,
            false,
            Some(Some(Namespace)),
            Route::Host,
            &[],
        ),
        // No rung that a box takes: run -d decides (trusted), and the
        // refusal stays a refusal (untrusted).
        (&[Tcg], t, false, Some(None), Route::Host, &[]),
        (
            &[Tcg],
            u,
            false,
            None,
            Route::Host,
            &["tcg (emulated_vm): available"],
        ),
        (
            &[Tcg],
            u,
            true,
            Some(None),
            Route::Host,
            &["--allow-degraded"],
        ),
        (
            &[Userland],
            t,
            false,
            Some(Some(Userland)),
            Route::Host,
            &[],
        ),
    ];
    for (on, trust, allow, want, route, words) in cases {
        let p = Policy {
            trust: *trust,
            allow_degraded: *allow,
            ..Policy::default()
        };
        let got = choose(&ladder(on), p);
        let text = match (&got, want) {
            (
                Choice::Take {
                    rung,
                    route: r,
                    grade,
                    degraded,
                },
                Some(w),
            ) => {
                assert_eq!(rung, w, "{on:?} {p:?}");
                assert_eq!(r, route, "{on:?} {p:?}");
                assert_eq!(*grade, rung.map(pod_hostprobe::ladder::grade_of));
                assert_eq!(degraded.is_some(), !words.is_empty(), "{on:?} {p:?}");
                degraded.clone().unwrap_or_default()
            }
            (Choice::Refuse { code, lines }, None) => {
                assert_eq!(*code, 79, "{lines:?}");
                // One line for each stronger rung, after the head.
                let stronger = Rung::ALL
                    .iter()
                    .filter(|r| {
                        pod_hostprobe::ladder::grade_of(**r).meets(Grade::IsolatedContainer)
                    })
                    .count();
                assert_eq!(lines.len(), 1 + stronger, "{lines:?}");
                lines.join("\n")
            }
            (g, w) => panic!("{on:?} {p:?}: got {g:?}, want {w:?}"),
        };
        for w in *words {
            assert!(text.contains(w), "{on:?} {p:?}: no {w:?} in {text}");
        }
    }
    // Each rung has a route or a reason, and only these rungs have one.
    let routed: Vec<Rung> = Rung::ALL
        .into_iter()
        .filter(|r| route_of(*r).is_ok())
        .collect();
    assert_eq!(
        routed,
        [MachineKvm, Tcg, Namespace, OverlayChroot, Userland]
    );
    // The rows of doctor are the same choice: each profile, each trust.
    let l = ladder(&[Tcg, Namespace]);
    let a = answers(&l);
    assert_eq!(a.len(), 8);
    assert_eq!(
        a[0].line(),
        "box trusted, kernel shared, no emulation: namespace (grade cooperative_only); podvm \
         run -d with no tier flag"
    );
    assert!(
        a[1].line().starts_with(
            "box untrusted, kernel shared, no emulation: refused (exit 79): machine/kvm \
             (hardware_vm)"
        ),
        "{}",
        a[1].line()
    );
    assert_eq!(a[0].json()["rung"], "namespace");
    assert_eq!(a[0].json()["kernel_policy"], "shared");
    assert_eq!(a[0].json()["allow_emulation"], false);
    assert_eq!(a[1].json()["refusal"].as_array().map(Vec::len), Some(6));
    assert_eq!(a[1].json()["exit"], 79);
    // kernel own, no emulation: refused with the one admitted rung.
    assert!(
        a[4].line().starts_with(
            "box trusted, kernel own, no emulation: refused (exit 80): machine/kvm \
             (hardware_vm): not available"
        ),
        "{}",
        a[4].line()
    );
    assert_eq!(a[4].json()["refusal"].as_array().map(Vec::len), Some(1));
    // kernel own, emulation: TCG on the machine tier.
    assert_eq!(a[6].json()["rung"], "tcg");
    assert_eq!(a[6].json()["flags"][0], "--podvm-tier=machine");
}

/// TODO/cli.md T-2312: the profile is a filter on the ladder before the
/// trust. `own` never takes a rung of the kernel of the host, no
/// emulation never takes tcg or pvm, and `--allow-degraded` never crosses
/// the profile.
#[test]
fn the_profile_of_a_box_filters_the_ladder_before_the_trust() {
    use super::profile::{emulated, own_kernel, Kernel, Profile};
    use Rung::*;
    let pr = |kernel, allow_emulation| Profile {
        kernel,
        allow_emulation,
    };
    let (sh, own) = (Kernel::Shared, Kernel::Own);
    // (the available rungs, the profile, the trust, --allow-degraded, the
    // rung taken or Err(the exit code), words of the lines)
    #[allow(clippy::type_complexity)]
    let cases: &[(
        &[Rung],
        Profile,
        Trust,
        bool,
        Result<Option<Rung>, i32>,
        &[&str],
    )] = &[
        // The cloud host: no KVM, TCG, the host rungs.
        (
            &[Tcg, Namespace, OverlayChroot, Userland],
            pr(own, false),
            Trust::Trusted,
            false,
            Err(80),
            &[
                "the profile (kernel own, no emulation) admits only",
                "  machine/kvm (hardware_vm): not available: no machine/kvm",
                "--allow-emulation also admits",
            ],
        ),
        // --allow-degraded weakens the trust, never the kernel.
        (
            &[Tcg, Namespace],
            pr(own, false),
            Trust::Untrusted,
            true,
            Err(80),
            &["exit 80"],
        ),
        (
            &[Tcg, Namespace],
            pr(own, true),
            Trust::Trusted,
            false,
            Ok(Some(Tcg)),
            &[],
        ),
        (
            &[Tcg, Namespace],
            pr(sh, true),
            Trust::Trusted,
            false,
            Ok(Some(Tcg)),
            &[],
        ),
        (
            &[Tcg, Namespace],
            pr(sh, false),
            Trust::Trusted,
            false,
            Ok(Some(Namespace)),
            &[],
        ),
        // own with emulation: an admitted rung with no route has its line.
        (
            &[MachinePvm, Uml, Namespace],
            pr(own, true),
            Trust::Trusted,
            false,
            Err(80),
            &[
                "  machine/pvm (emulated_vm): available, and podvm box does not drive",
                "  uml (isolated_container): available, and podvm has no launcher",
                "  tcg (emulated_vm): not available",
            ],
        ),
        // A KVM host: each profile takes the guest.
        (
            &[MachineKvm, Tcg, Namespace],
            pr(own, false),
            Trust::Untrusted,
            false,
            Ok(Some(MachineKvm)),
            &[],
        ),
        (
            &[MachineKvm, Tcg, Namespace],
            pr(sh, false),
            Trust::Trusted,
            false,
            Ok(Some(MachineKvm)),
            &[],
        ),
        // The trust under a profile that admits TCG: 79 stays 79.
        (
            &[Namespace],
            pr(sh, true),
            Trust::Untrusted,
            false,
            Err(79),
            &["tcg (emulated_vm): not available"],
        ),
    ];
    for (on, profile, trust, allow, want, words) in cases {
        let p = Policy {
            trust: *trust,
            allow_degraded: *allow,
            profile: *profile,
        };
        let got = choose(&ladder(on), p);
        let text = match (&got, want) {
            (Choice::Take { rung, .. }, Ok(w)) => {
                assert_eq!(rung, w, "{on:?} {p:?}");
                String::new()
            }
            (Choice::Refuse { code, lines }, Err(c)) => {
                assert_eq!(code, c, "{on:?} {p:?}");
                lines.join("\n")
            }
            (g, w) => panic!("{on:?} {p:?}: got {g:?}, want {w:?}"),
        };
        for w in *words {
            assert!(text.contains(w), "{on:?} {p:?}: no {w:?} in {text}");
        }
    }
    // The rule over each ladder of one available rung: own never takes a
    // rung of the kernel of the host, no emulation never an emulated one.
    for rung in Rung::ALL {
        for profile in Profile::ALL {
            for trust in Trust::ALL {
                let p = Policy {
                    trust,
                    allow_degraded: true,
                    profile,
                };
                if let Choice::Take { rung: Some(r), .. } = choose(&ladder(&[rung]), p) {
                    assert!(profile.kernel == sh || own_kernel(r), "{p:?} took {r:?}");
                    assert!(profile.allow_emulation || !emulated(r), "{p:?} took {r:?}");
                    assert!(
                        !matches!(r, Namespace | OverlayChroot | Userland) || profile.kernel == sh
                    );
                }
            }
        }
    }
}

/// TODO/cli.md T-2312: a kept box on a rung that the profile of the call
/// does not admit is refused with one line; podvm makes it on no other
/// rung.
#[test]
fn a_kept_box_outside_the_profile_of_the_call_is_refused() {
    use super::profile::{check_kept as kept, Kernel, Profile};
    let pr = |kernel, allow_emulation| Profile {
        kernel,
        allow_emulation,
    };
    let (sh, own) = (Kernel::Shared, Kernel::Own);
    // (the rung, the grade of the record, the profile, Err(a word) or Ok)
    type Case<'a> = (&'a str, Option<&'a str>, Profile, Result<(), &'a str>);
    let cases: &[Case] = &[
        ("namespace", Some("cooperative_only"), pr(sh, false), Ok(())),
        (
            "namespace",
            None,
            pr(own, true),
            Err("shares the kernel of the host"),
        ),
        ("supervise", None, pr(sh, false), Ok(())),
        ("supervise", None, pr(own, false), Err("exit 80")),
        ("machine", Some("hardware_vm"), pr(own, false), Ok(())),
        ("machine", Some("pvm_vm"), pr(own, false), Ok(())),
        (
            "machine",
            Some("emulated_vm"),
            pr(own, false),
            Err("--allow-emulation"),
        ),
        (
            "machine",
            Some("emulated_vm"),
            pr(sh, false),
            Err("--allow-emulation"),
        ),
        ("machine", Some("emulated_vm"), pr(own, true), Ok(())),
        ("machine", Some(""), pr(own, false), Err("names no grade")),
        ("machine", None, pr(own, true), Ok(())),
    ];
    for (rung, grade, profile, want) in cases {
        match (kept("b", rung, *grade, *profile), want) {
            (Ok(()), Ok(())) => {}
            (Err(e), Err(w)) => {
                assert!(e.contains(w), "{e}");
                assert!(e.contains("podvm box rm b"), "{e}");
                assert!(!e.contains('\n'), "{e}");
            }
            (g, w) => panic!("{rung} {grade:?} {profile:?}: got {g:?}, want {w:?}"),
        }
    }
}

#[test]
fn a_kept_box_below_the_trust_of_the_call_is_refused() {
    let p = |trust, allow_degraded| Policy {
        trust,
        allow_degraded,
        ..Policy::default()
    };
    // (the rung, the grade of the record, the policy, Ok(a line) or Err)
    type Case<'a> = (&'a str, Option<&'a str>, Policy, Result<bool, &'a str>);
    let cases: &[Case] = &[
        (
            "namespace",
            Some("cooperative_only"),
            p(Trust::Trusted, false),
            Ok(false),
        ),
        (
            "namespace",
            Some("cooperative_only"),
            p(Trust::Untrusted, false),
            Err("exit 79"),
        ),
        (
            "namespace",
            Some("cooperative_only"),
            p(Trust::Untrusted, true),
            Ok(true),
        ),
        (
            "machine",
            Some("hardware_vm"),
            p(Trust::Untrusted, false),
            Ok(false),
        ),
        (
            "machine",
            Some("emulated_vm"),
            p(Trust::Untrusted, false),
            Ok(false),
        ),
        // A grade that the record does not name is below each minimum.
        (
            "machine",
            Some(""),
            p(Trust::Untrusted, false),
            Err("(grade -)"),
        ),
        (
            "supervise",
            None,
            p(Trust::Untrusted, false),
            Err("podvm box rm b"),
        ),
    ];
    for (rung, grade, policy, want) in cases {
        match (check_kept("b", rung, *grade, *policy), want) {
            (Ok(line), Ok(has)) => assert_eq!(line.is_some(), *has, "{rung} {grade:?}"),
            (Err(e), Err(w)) => {
                assert!(e.contains(w), "{e}");
                assert!(!e.contains('\n'), "{e}");
            }
            (g, w) => panic!("{rung} {grade:?} {policy:?}: got {g:?}, want {w:?}"),
        }
    }
}
