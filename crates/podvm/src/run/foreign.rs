//! The platform of the image against this machine's: the binfmt
//! interpreter of a foreign image, or a refusal by name. Split out of
//! `prepare` (TODO/gate.md T-1674).
//!
//! The order for a foreign image: a registration of the host with `F`;
//! a registration in podvm's own user namespace (`crate::crossarch`);
//! a registration of the host with no `F` and the copy of its interpreter;
//! the emulate tier (TODO/enter.md T-1651) for a foreground run; else a
//! refusal that names each step. One line on stderr names the step that
//! serves the run.

use super::*;
use crate::tier::Tier;

/// `(native, emulate)`: whether the image runs natively here, after the
/// notes and the copy-in of a foreign interpreter, and whether the emulate
/// tier serves it. Err is a refusal.
pub(super) fn support(
    verb: &str,
    image: &str,
    record: &podvm_image::Record,
    rootfs: &str,
    tier: Tier,
    detached: bool,
) -> Result<(bool, bool), i32> {
    let host = Platform::host();
    if tier == Tier::Emulate {
        // T-1651: qemu serves the image, not binfmt.
        return Ok((true, true));
    }
    let arch = &record.architecture;
    if arch == &host.arch {
        return Ok((true, false));
    }
    let head = format!(
        "podvm {verb}: {image} is {}/{arch} and this machine is {host}",
        record.os
    );
    let Some(row) = crate::crossarch::by_name(arch) else {
        let support = binfmt::support_for(arch, &host.arch);
        return legacy(verb, &head, rootfs, support);
    };
    let (found, enabled) = crate::crossarch::host::find_in(&crate::userns::host_binfmt_dir(), row);
    let mut tried = Vec::new();
    // 1. The host's registration with `F`.
    match &found {
        Some(r) if r.fix_binary => {
            // ⭐ The F flag: the kernel holds the interpreter open, so it works
            // inside the chroot with nothing copied in.
            eprintln!(
                "{head}: running it through the host's binfmt_misc registration {} \
                 ({}, flag F, so it is reachable inside the root)",
                r.name, r.interpreter
            );
            return Ok((false, false));
        }
        Some(r) => tried.push(format!("the host's registration {} has no flag F", r.name)),
        None => tried.push(format!(
            "none of the host's {enabled} binfmt_misc registration(s) selects {arch}"
        )),
    }
    // 2. A registration in podvm's own user namespace.
    let path = std::env::var("PATH").unwrap_or_default();
    let qemu = crate::lifecycle::emulate::find_qemu(arch, &path);
    match (&qemu, detached) {
        (Ok(q), false) => match crate::crossarch::register::register(row, q) {
            Ok(name) => {
                eprintln!(
                    "{head}: running it through {}, registered as binfmt_misc entry {name} \
                     (flags {}) in podvm's own user namespace; the host's registrations \
                     are not changed, and each exec in the image goes to qemu-user",
                    q.display(),
                    crate::crossarch::register::FLAGS
                );
                return Ok((false, false));
            }
            Err(why) => tried.push(format!("podvm's own registration: {why}")),
        },
        (Ok(_), true) => tried.push(
            "podvm registers binfmt_misc in its own user namespace for a foreground run only"
                .into(),
        ),
        (Err(why), _) => tried.push(why.clone()),
    }
    // 3. The host's registration with no `F`: the copy of its interpreter.
    if let Some(r) = found.filter(|r| !r.fix_binary) {
        return legacy(
            verb,
            &head,
            rootfs,
            binfmt::Support::InterpreterNeedsCopyIn(r),
        );
    }
    // 4. The emulate tier, for a foreground run.
    if !detached && qemu.is_ok() {
        match podvm_dispatch::available() {
            Ok(()) => {
                eprintln!(
                    "{head}: running it on the emulate tier, because {} (TODO/enter.md T-1651)",
                    tried.join("; ")
                );
                return Ok((true, true));
            }
            Err(why) => tried.push(format!("the emulate tier: {why}")),
        }
    } else if detached {
        tried.push("the emulate tier serves a foreground `run` only".into());
    }
    eprintln!("{head}. podvm cannot execute it: {}", tried.join("; "));
    Err(podvm_enter::EXIT_RUNTIME_ERROR)
}

/// The steps of a registration of the host, for an architecture with no
/// row in `crate::crossarch`, and the copy of an interpreter with no `F`.
fn legacy(
    verb: &str,
    head: &str,
    rootfs: &str,
    support: binfmt::Support,
) -> Result<(bool, bool), i32> {
    match support {
        binfmt::Support::Native => Ok((true, false)),
        binfmt::Support::Interpreter(r) => {
            eprintln!(
                "{head}: running it through the registered interpreter {} (binfmt flag F, \
                 so it is reachable inside the chroot)",
                r.interpreter
            );
            Ok((false, false))
        }
        binfmt::Support::InterpreterNeedsCopyIn(r) => {
            // ⛔ podvm is about to WRITE A FILE INTO SOMEBODY ELSE'S IMAGE.
            // T-0506: the honesty rules have no exception for a helpful edit,
            // and the payload can see this file.
            match binfmt::copy_interpreter_in(rootfs, &r) {
                Ok(dest) => {
                    eprintln!(
                        "{head}. Its interpreter {} is registered WITHOUT the binfmt F flag, \
                         so the kernel opens it by path at exec time and that path is \
                         inside the container. refused: podvm has COPIED it to {} inside \
                         the container's own rootfs; the payload can see that file.",
                        r.interpreter,
                        dest.display()
                    );
                    Ok((false, false))
                }
                Err(e) => {
                    eprintln!(
                        "{head}. Its interpreter {} lacks the binfmt F flag and could not be \
                         copied into the rootfs: {e}",
                        r.interpreter
                    );
                    Err(podvm_enter::EXIT_RUNTIME_ERROR)
                }
            }
        }
        binfmt::Support::None { why } => {
            // ⛔ Refused with everything a caller needs, never an `Exec format
            // error` from the kernel with nothing attached to it.
            eprintln!("{head}. podvm {verb} cannot execute it: {why}");
            Err(podvm_enter::EXIT_RUNTIME_ERROR)
        }
    }
}
