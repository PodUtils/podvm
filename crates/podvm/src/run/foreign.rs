//! The platform of the image against this machine's: the binfmt
//! interpreter of a foreign image, or a refusal by name. Split out of
//! `prepare` (TODO/gate.md T-1674).
//!
//! The order for a foreign image ([`steps`], TODO/enter.md T-2118):
//!
//! 1. a registration of the host with `F`;
//! 2. the kernel runs the image natively (386 on amd64, [`compat`]);
//! 3. a registration in podvm's own user namespace: now, by pid 2 of a
//!    foreground run (`binfmt::register` of `pod-enter`, podcrates
//!    `v0.88.0`, COORD-278), else by pod-enter in the user namespace of the
//!    namespace rung (`Plan::qemu`: `run -d`, `create` and `start`, and a
//!    caller that is root of the host);
//! 4. a registration of the host with no `F` and the copy of its interpreter;
//! 5. the emulate tier (TODO/enter.md T-1651) for a foreground run;
//! 6. arm64emu-user for a foreground run of an arm64, arm or 386 image on
//!    an x86_64 host (TODO/machine.md T-2126, [`emulator`]);
//!
//! else a refusal that names each step. One line on stderr names the step
//! that serves the run. The qemu-user is the one on `PATH`, else the
//! pinned one of PodUtils/podos (`lifecycle::emulate::qemu_for`); r64m and
//! arm64chroot are the ones on `PATH`, else the pinned ones of
//! `podos-emulators` ([`emulator::program_for`]).
//! `PODVM_EMULATOR` names the emulator ([`emulator::VAR`]): `r64m` takes
//! the place of qemu-user in the registration, and `arm64emu-user` runs
//! the image with no other step. With no value, r64m takes the place of
//! qemu-user in step 3 for an amd64 image on an arm64 host where podvm has
//! a static r64m (experiment 511); a failed registration of r64m gives
//! qemu-user.

use super::*;
use crate::tier::Tier;

pub(crate) mod compat;
pub(crate) mod emulator;
mod legacy;
mod named; // TODO/machine.md T-2126

use legacy::legacy;

pub(in crate::run) use named::emulated_entry;
use named::{emulator_word, named_own_root, own_root, r64m_for, r64m_why, refuse_line, want_of};

use emulator::Emulator;

/// The prefix of the name of each registration of podvm in its own user
/// namespace: `podvm-qemu-riscv64`.
pub(crate) const BINFMT_PREFIX: &str = "podvm-qemu-";

/// One step of the order of a foreign image.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Step {
    /// The host's registration with `F`.
    HostFixed,
    /// The kernel runs the image with no emulator.
    Compat,
    /// podvm's registration now, in its own user namespace.
    OwnNow,
    /// pod-enter's registration in the user namespace of the rung.
    OwnPlan,
    /// The host's registration with no `F`: a copy of its interpreter.
    HostCopy,
    /// The emulate tier.
    Emulate,
    /// arm64emu-user runs the root (TODO/machine.md T-2126).
    OwnRoot,
}

/// What the order of the steps reads.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Facts {
    /// An enabled registration of the host selects the header: its `F`.
    pub host: Option<bool>,
    /// The kernel answered yes to the probe of [`compat`].
    pub compat: bool,
    /// A static qemu-user of the architecture is there.
    pub qemu: bool,
    /// This process is pid 2 of podvm's own user namespace.
    pub own_userns: bool,
    /// The namespace rung of pod-enter enters the run (`Plan::qemu`).
    pub rung: bool,
    /// `run -d` or `create`: the launcher enters the run later.
    pub detached: bool,
    /// An emulator that runs the root itself is there (arm64emu-user).
    pub own_root: bool,
}

/// The steps that the facts allow, in their order. A step that fails at
/// run time gives the next one.
pub(super) fn steps(f: &Facts) -> Vec<Step> {
    let mut s = Vec::new();
    if f.host == Some(true) {
        s.push(Step::HostFixed);
    }
    if f.compat {
        s.push(Step::Compat);
    }
    if f.qemu && f.own_userns && !f.detached {
        s.push(Step::OwnNow);
    } else if f.qemu && f.rung {
        s.push(Step::OwnPlan);
    }
    if f.host == Some(false) {
        s.push(Step::HostCopy);
    }
    if f.qemu && !f.detached {
        s.push(Step::Emulate);
    }
    if f.own_root && !f.detached {
        s.push(Step::OwnRoot);
    }
    s
}

/// What [`support`] decided for the run.
#[derive(Debug, Default)]
pub(super) struct Support {
    /// The image runs natively here, after the notes and the copy-in of a
    /// foreign interpreter.
    pub native: bool,
    /// The emulate tier serves it.
    pub emulate: bool,
    /// The qemu-user of podvm that serves it, where the run can take the
    /// translation cache (`super::pcache`).
    pub qemu: Option<std::path::PathBuf>,
    /// `PODVM_QEMU=OCI:PATH` for the env of the run: pod-enter registers
    /// the qemu in the user namespace of the namespace rung.
    pub plan: Option<String>,
    /// The `arm64chroot` that runs the image (TODO/machine.md T-2126).
    pub own_root: Option<std::path::PathBuf>,
}

impl Support {
    /// [`Support::plan`] in `env`, and no `PODVM_QEMU` of the image or of
    /// `-e`: only podvm's step names the interpreter of the run. It gives
    /// [`Support::qemu`].
    pub fn to_env(&self, env: &mut Vec<String>) -> Option<std::path::PathBuf> {
        podvm_enter::envvar::remove(env, podvm_supervise::launcher::qemu::VAR);
        env.extend(self.plan.clone());
        self.qemu.clone()
    }

    /// Does pod-enter bind the volumes of the run (`binds::served`)? A
    /// detached run, and a run whose qemu it registers: such a foreground
    /// run is of root of the host, and the loader family takes no foreign
    /// payload.
    /// Does an emulator of podvm run the payload as a host program (the
    /// emulate tier, arm64emu-user)? Then no mount of the rung serves it.
    pub fn emulated(&self) -> bool {
        self.emulate || self.own_root.is_some()
    }

    pub fn binds(&self, detach: bool) -> bool {
        detach || self.plan.is_some()
    }
}

/// The step of the image's platform for the run. Err is a refusal.
pub(super) fn support(
    verb: &str,
    (image, record): (&str, &podvm_image::Record),
    (rootfs, store_root): (&str, &std::path::Path),
    tier: Tier,
    detached: bool,
    findings: &podvm_probe::Findings,
) -> Result<Support, i32> {
    let host = Platform::host();
    let arch = &record.architecture;
    let path = std::env::var("PATH").unwrap_or_default();
    let qemu_for = |a: &str| crate::lifecycle::emulate::qemu_for(a, &path, store_root, verb);
    // TODO/machine.md T-2126: the emulator that the caller names.
    let want = want_of(verb)?;
    let head = format!(
        "podvm {verb}: {image} is {}/{arch} and this machine is {host}",
        record.os
    );
    // `fetch`: the pinned arm64chroot of podos may come into the store now
    // (PodUtils/podvm#767); else only the one on PATH or a checked copy of
    // the store.
    let own = |a: &str, fetch: bool| {
        let serves = Emulator::Arm64emu.serves(std::env::consts::ARCH, a);
        let named = matches!(want, None | Some(Emulator::Arm64emu));
        (serves && named)
            .then(|| emulator::program_for(Emulator::Arm64emu, &path, store_root, (verb, fetch)))
    };
    if want == Some(Emulator::Arm64emu) && arch != &host.arch {
        // arm64emu-user runs the image with no other step, on each tier
        // that is not a guest.
        return named_own_root(verb, &head, arch, own(arch, true));
    }
    if tier == Tier::Emulate {
        if want == Some(Emulator::R64m) {
            return refuse_line(
                verb,
                format!(
                    "{}=r64m: --podvm-tier=emulate runs qemu-user or arm64emu-user, not r64m",
                    emulator::VAR
                ),
            );
        }
        // T-1651: qemu serves the image, not binfmt.
        let qemu = qemu_for(arch).ok();
        return Ok(Support {
            native: true,
            emulate: true,
            qemu,
            ..Support::default()
        });
    }
    let native = || {
        Ok(Support {
            native: true,
            ..Support::default()
        })
    };
    if arch == &host.arch {
        return native();
    }
    let Some(row) = binfmt::by_name(arch) else {
        let support = binfmt::support_for(arch, &host.arch);
        return legacy(verb, &head, rootfs, support).map(|native| Support {
            native,
            ..Support::default()
        });
    };
    // The kernel's rule: the header of the row against the magic and the
    // mask of each enabled registration of the host (ppc64 is not ppc64le).
    let (found, enabled) = binfmt::find_for_header(&crate::userns::host_binfmt_dir(), &row.magic);
    let mut tried = Vec::new();
    match &found {
        Some(r) if r.fix_binary => {}
        Some(r) => tried.push(format!("the host's registration {} has no flag F", r.name)),
        None => tried.push(format!(
            "none of the host's {enabled} binfmt_misc registration(s) selects {arch}"
        )),
    }
    // The probe of the kernel, where no registration of the host with `F`
    // takes each exec of the image before the kernel's own loader.
    let probe = compat::probe_of(&host.arch, arch)
        .filter(|_| !found.as_ref().is_some_and(|r| r.fix_binary));
    let compat = match probe.map(compat::ask) {
        Some(compat::Answer::Yes) => true,
        Some(compat::Answer::No) => {
            tried.push(format!(
                "the kernel of this {} machine does not run {arch} programs (no IA32 emulation)",
                host.arch
            ));
            false
        }
        Some(compat::Answer::Unknown(why)) => {
            tried.push(format!(
                "the probe of the kernel for {arch} programs gave no answer: {why}"
            ));
            false
        }
        None => false,
    };
    // No fetch of a qemu-user where a step before it serves the run. A
    // named r64m takes the place of the host's registration too (T-2126).
    let named_r64m = want == Some(Emulator::R64m);
    let found = found.filter(|_| !named_r64m);
    let first = compat || found.as_ref().is_some_and(|r| r.fix_binary);
    let rung = podvm_probe::select::Selection::choose(findings).rung
        == podvm_probe::select::Rung::Namespace;
    let own_userns = crate::userns::active();
    let chroot_any = own(arch, false);
    let mut chroot = chroot_any.clone().filter(|_| !detached);
    let h = emulator::Host {
        host_fixed: found.as_ref().is_some_and(|r| r.fix_binary),
        compat,
        userns: own_userns || rung,
        dispatch: !detached && podvm_dispatch::available().is_ok(),
    };
    // PodUtils/podvm#767: the fetch of the pinned arm64chroot only where no
    // step before it and no step of qemu-user can serve the run.
    if matches!(chroot, Some(Err(_))) && !first && !h.userns && !h.dispatch {
        chroot = own(arch, true);
    }
    // T-2126: no fetch of a qemu-user that no step can run, where
    // arm64emu-user serves the run.
    let idle = !h.userns && !h.dispatch && matches!(chroot, Some(Ok(_)));
    // T-2126: r64m where it is named, or as the default where a
    // registration in a user namespace can run it.
    let ask_r64m = named_r64m || (want.is_none() && h.userns);
    let r64m_at = if first || idle || !ask_r64m {
        Err("-".to_string())
    } else {
        r64m_for(arch, &path, store_root, (verb, named_r64m))
    };
    let pair = (std::env::consts::ARCH, arch.as_str());
    let mut have = emulator::Have {
        qemu: false,
        // A named r64m is there where only its link failed: the steps name
        // that. The default takes r64m only where its link is there.
        r64m: r64m_at.is_ok()
            || (named_r64m && r64m_at.as_ref().is_err_and(|w| w.starts_with("the link"))),
        arm64emu: matches!(chroot, Some(Ok(_))),
    };
    let r64m = named_r64m || emulator::choose(pair, h, have, want) == Ok(Some(Emulator::R64m));
    let qemu = if first || idle {
        Err("-".to_string())
    } else if r64m {
        r64m_at
    } else {
        qemu_for(arch)
    };
    have.qemu = qemu.is_ok() && !r64m;
    // The second path of a default r64m: qemu-user, where the registration
    // of r64m fails.
    let fallback = || qemu_for(arch);
    match emulator::choose(pair, h, have, want) {
        Ok(Some(Emulator::Arm64emu)) => {
            if let Some(Ok(p)) = chroot.clone() {
                let why = "the host gives no user namespace and no syscall user dispatch, so no \
                           qemu-user step serves it";
                return Ok(own_root(&head, p, why));
            }
        }
        Ok(_) => {}
        Err(why) => {
            let more = qemu.as_ref().err().filter(|w| *w != "-");
            let more = more.map(|w| format!(" ({w})")).unwrap_or_default();
            return refuse_line(verb, format!("{head}: {why}{more}"));
        }
    }
    // The translation cache is of qemu-user (T-2127), not of r64m.
    let pcache = !r64m;
    let facts = Facts {
        host: found.as_ref().map(|r| r.fix_binary),
        compat,
        qemu: qemu.is_ok(),
        own_userns,
        rung,
        detached,
        own_root: matches!(chroot, Some(Ok(_))),
    };
    if let Some(Err(why)) = &chroot {
        tried.push(format!("arm64emu-user: {why}"));
    }
    if let (false, Err(why)) = (first, &qemu) {
        tried.push(why.clone());
    } else if !facts.own_userns && !rung {
        tried.push("podvm registers binfmt_misc in a user namespace of the namespace rung, and this machine does not select that rung".into());
    }
    for step in steps(&facts) {
        match step {
            Step::HostFixed => {
                let r = found.as_ref().expect("the step reads it");
                // ⭐ The F flag: the kernel holds the interpreter open, so it works
                // inside the chroot with nothing copied in.
                eprintln!(
                    "{head}: running it through the host's binfmt_misc registration {} \
                     ({}, flag F, so it is reachable inside the root)",
                    r.name, r.interpreter
                );
                return Ok(Support::default());
            }
            Step::Compat => {
                eprintln!("{head}: running it natively: the kernel of this machine runs {arch} programs (TODO/enter.md T-2118)");
                return native();
            }
            Step::OwnNow => {
                let q = qemu.as_ref().expect("the step reads it");
                let mut next = Some((q.clone(), r64m));
                while let Some((q, is_r64m)) = next.take() {
                    let word = emulator_word(is_r64m);
                    match binfmt::register::register(row, &q, BINFMT_PREFIX, true) {
                        Ok(name) => {
                            eprintln!(
                                "{head}: running it through {word} ({}), registered as binfmt_misc \
                                 entry {name} (flags {}) in podvm's own user namespace{}; the \
                                 host's registrations are not changed, and each exec in the image \
                                 goes to {word}",
                                q.display(),
                                binfmt::register::FLAGS,
                                r64m_why(is_r64m, named_r64m),
                            );
                            return Ok(Support {
                                qemu: (!is_r64m).then_some(q),
                                ..Support::default()
                            });
                        }
                        Err(why) => {
                            tried.push(format!("podvm's own registration of {word}: {why}"));
                            // A default r64m that does not register gives
                            // qemu-user (T-2126).
                            if is_r64m && !named_r64m {
                                match fallback() {
                                    Ok(f) => next = Some((f, false)),
                                    Err(why) => tried.push(why),
                                }
                            }
                        }
                    }
                }
            }
            Step::OwnPlan => {
                let q = qemu.as_ref().expect("the step reads it");
                match podvm_supervise::launcher::qemu::entry(row.oci, q) {
                    Some(plan) => {
                        // TODO/enter.md T-2219: pod-enter mounts the instance on
                        // /proc/sys/fs/binfmt_misc of the tree (podcrates `v0.90.0`).
                        eprintln!(
                            "{head}: running it through {} ({}), which the namespace rung \
                             registers as binfmt_misc entry {BINFMT_PREFIX}{} (flags {}) in the \
                             user namespace of the run{}; the host's registrations are not \
                             changed. The tree holds a read-only mount of that instance at \
                             {} of the tree",
                            emulator_word(r64m),
                            q.display(),
                            row.qemu,
                            binfmt::register::FLAGS,
                            r64m_why(r64m, named_r64m),
                            binfmt::BINFMT_DIR,
                        );
                        return Ok(Support {
                            qemu: pcache.then(|| q.clone()),
                            plan: Some(plan),
                            ..Support::default()
                        });
                    }
                    None => tried.push(format!("the path {} is not absolute UTF-8", q.display())),
                }
            }
            Step::HostCopy => {
                let r = found.clone().expect("the step reads it");
                let s = binfmt::Support::InterpreterNeedsCopyIn(r);
                return legacy(verb, &head, rootfs, s).map(|native| Support {
                    native,
                    ..Support::default()
                });
            }
            // A named r64m runs through a registration only (T-2126).
            Step::Emulate if named_r64m => tried.push(format!(
                "{}=r64m: the emulate tier runs qemu-user, not r64m",
                emulator::VAR
            )),
            Step::Emulate => match podvm_dispatch::available() {
                Ok(()) => {
                    // The emulate tier finds its own qemu-user; the cache
                    // is of that qemu-user, not of r64m.
                    let qemu = if r64m { fallback() } else { qemu };
                    eprintln!(
                        "{head}: running it on the emulate tier, because {} (TODO/enter.md T-1651)",
                        tried.join("; ")
                    );
                    return Ok(Support {
                        native: true,
                        emulate: true,
                        qemu: qemu.ok(),
                        ..Support::default()
                    });
                }
                Err(why) => tried.push(format!("the emulate tier: {why}")),
            },
            Step::OwnRoot => {
                if let Some(Ok(p)) = chroot.clone() {
                    return Ok(own_root(&head, p, &tried.join("; ")));
                }
            }
        }
    }
    if detached && facts.qemu {
        tried.push("the emulate tier serves a foreground `run` only".into());
    }
    if detached && matches!(chroot_any, Some(Ok(_))) {
        tried.push("arm64emu-user serves a foreground `run` only".into());
    }
    eprintln!("{head}. podvm cannot execute it: {}", tried.join("; "));
    Err(podvm_enter::EXIT_RUNTIME_ERROR)
}

/// A run whose qemu pod-enter registers enters on the namespace rung of
/// pod-enter, or refuses by name: a foreign payload never runs with no
/// interpreter.
pub(super) fn check_plan(verb: &str, s: &Support, rung: &str, userland: bool) -> Result<(), i32> {
    if s.plan.is_some() && (userland || rung != podvm_probe::select::Rung::Namespace.word()) {
        eprintln!(
            "podvm {verb}: the qemu-user of the foreign image needs the namespace rung, and the \
             run enters on the {} rung (TODO/enter.md T-2118)",
            if userland { "userland" } else { rung }
        );
        return Err(podvm_enter::EXIT_RUNTIME_ERROR);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
