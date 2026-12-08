//! The failure lines of the lifecycle verbs.

use super::*;

pub(super) fn store() -> Result<podvm_image::Store, i32> {
    podvm_image::open_store().map_err(|e| {
        eprintln!("podvm: {e}");
        e.exit_code()
    })
}

/// TODO/supervise.md T-1805: a name that resolves to nothing, and a change
/// that the state refuses, are the caller's error (exit 1, docker's code
/// and podvm's own table); each other failure is podvm's (125).
pub(super) fn fail(verb: &str, e: podvm_supervise::Error) -> i32 {
    eprintln!("podvm {verb}: {e}");
    code_of(&e)
}

/// The exit code of a failure of the container table: 1 for the
/// caller's (TODO/supervise.md T-1805), 125 for podvm's.
pub(crate) fn code_of(e: &podvm_supervise::Error) -> i32 {
    if e.is_callers() {
        EXIT_CLI_ERROR
    } else {
        EXIT_RUNTIME_ERROR
    }
}

/// The exit code of a record that `verb` could not make: [`code_of`] for
/// `create` (a name in use is 1), 125 for each `run` (foreground, `-d`,
/// `container run`), as docker's `run` maps each failure before the start
/// to 125 ([`podvm_probe::exit::before_start`], TODO/cli.md T-2202).
/// Before, `run` gave 1 for a name in use (T-2100, OR-B41-10).
pub(crate) fn record_code(verb: &str, e: &podvm_supervise::Error) -> i32 {
    podvm_probe::exit::before_start(verb, code_of(e))
}

/// TODO/cli.md T-2087 (OR-B40-04): [`fail`]; where `want` names no
/// container, a second line names an instance of podvm in incus of that
/// name ([`crate::incus::ps::hint`]).
pub(super) fn fail_named(verb: &str, want: &str, e: podvm_supervise::Error) -> i32 {
    let not_found = matches!(e.1, Some(pod_core::Class::NotFound));
    let code = fail(verb, e);
    if not_found {
        crate::incus::ps::hint(verb, want);
        other_store::hint(verb, Some(want));
    }
    code
}
