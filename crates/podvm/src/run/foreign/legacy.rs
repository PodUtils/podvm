//! The steps of a registration of the host for a foreign image: the
//! registered interpreter, and the copy of an interpreter with no flag F.
//! Split out of `foreign.rs` (TODO/gate.md T-1674).

use super::binfmt;

/// The steps of a registration of the host, for an architecture with no
/// row in `binfmt::arch`, and the copy of an interpreter with no `F`.
pub(super) fn legacy(
    verb: &str,
    head: &str,
    rootfs: &str,
    support: binfmt::Support,
) -> Result<bool, i32> {
    match support {
        binfmt::Support::Native => Ok(true),
        binfmt::Support::Interpreter(r) => {
            eprintln!(
                "{head}: running it through the registered interpreter {} (binfmt flag F, \
                 so it is reachable inside the chroot)",
                r.interpreter
            );
            Ok(false)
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
                    Ok(false)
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
