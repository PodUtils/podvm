//! ⭐ **docker's exit codes, in one file, measured rather than read.**
//!
//! [`TODO/cli.md`](../../../TODO/cli.md) T-0802: an automated caller reads the
//! exit code before it reads anything else, so parity here is worth more than a
//! scheme podvm thinks is clearer. A runtime that returns its own codes breaks
//! every script that branches on docker's.
//!
//! ⛔ **This module is the only place these numbers are written.** They were in
//! three files before T-0802 -- `podvm-image::error`, `podvm::main` and
//! `podvm-enter` -- and the copies had already diverged: the usage code was
//! corrected against a measurement in one of them and stayed at the old value
//! in another, so two verbs of one binary disagreed about what a flag error is.
//! Check 20 of `crates/podvm-gate/src/main.rs` holds this file as the only declaration.
//!
//! ⭐ **The discriminator between 125 and 1 is not obvious and it is the whole
//! finding.** Measured against docker 29.3.1 by
//! `experiments/330-exit-codes.sh`, which runs both binaries on the same host:
//!
//! | what | docker | why |
//! | --- | --- | --- |
//! | `run --badflag`, `--pull=bogus`, `--memory=notasize` | **125** | the FLAG PARSER refused it |
//! | `images --format '{{.Nope}}'`, `rmi no-such-image`, `run` with no image | **1** | the verb refused it after the flags parsed |
//! | `run` could not run the command at all, an invalid reference, a failed pull or a name in use included (T-2180, T-2202) | **125** | docker's `run` maps each failure before the start to 125 |
//! | `create --name N` where a container has the name N | **1** | docker's `create` returns the error of the daemon (T-2202) |
//! | the command was found and is not invocable | **126** | |
//! | the command was not found | **127** | |
//! | anything else | the payload's own status, and `128+N` for a signal | |
//! | the bare name with no arguments | **0**, with the help on stdout | |
//! | a verb neither tool has | **1** | |

/// docker's code for "the runtime could not run the command", and for anything
/// a verb's **flag parser** refused. ⚠ One number for two meanings because
/// docker uses one number for both, not because they are the same thing;
/// [`EXIT_FLAG_ERROR`] is the other name so a call site says which it is.
pub const EXIT_RUNTIME_ERROR: i32 = 125;

/// A flag error: an unknown option, a missing value, a value the parser will
/// not take, or a flag the parity table refuses.
pub const EXIT_FLAG_ERROR: i32 = 125;

/// Everything the CLI refuses **after** the flags parsed: an invalid reference,
/// a `--format` template no verb can answer, a name that resolves to nothing, a
/// required argument that is not there, a verb neither tool has.
pub const EXIT_CLI_ERROR: i32 = 1;

/// The code of a failure before the payload starts, for `verb`: docker's
/// `run` maps each such failure to 125 (`toStatusError` of the docker CLI);
/// each other verb (`create`, `pull`) returns the error, and `code` is the
/// code of the error. One rule for an invalid reference, a failed pull
/// (TODO/cli.md T-2180) and a name in use (T-2202).
pub fn before_start(verb: &str, code: i32) -> i32 {
    if verb == "run" {
        EXIT_RUNTIME_ERROR
    } else {
        code
    }
}

/// The command was found and could not be invoked.
pub const EXIT_CANNOT_INVOKE: i32 = 126;

/// The command was not found.
pub const EXIT_NOT_FOUND: i32 = 127;

/// `podvm box` refused: the trust of the box asks for an isolation grade
/// that no rung of this host that the box can take gives, and no box was
/// made (TODO/cli.md T-2307, PodUtils/podvm#783). podvm's own code, not a
/// case of docker's table.
pub const EXIT_BELOW_TRUST: i32 = 79;

/// `podvm box` refused: the profile of the box (`--kernel own`, or
/// `kernel_policy` of .podvm.toml) admits no rung that is available to a
/// box on this host, or a kept box is on a rung that the profile of the
/// call does not admit; no box was made and no command ran (TODO/cli.md
/// T-2312). Not [`EXIT_BELOW_TRUST`]: no `--allow-degraded` crosses a
/// profile. podvm's own code, not a case of docker's table.
pub const EXIT_OUTSIDE_PROFILE: i32 = 80;

/// A bound of podvm ended the command: 128 + SIGTERM, as a shell reports a
/// process that SIGTERM ended (`podvm notebook --kill-after`, TODO/cli.md
/// T-1660). Not a case of docker's table below.
pub const EXIT_KILLED: i32 = 143;

/// ⭐ **THE TABLE, AS DATA**, for the same reason the verb and flag parity
/// table is: a caller decides from it, and a measurement asserts against it
/// rather than against a number somebody typed into a shell script.
///
/// `podvm system info --format '{{json .ExitCodes}}'` prints this, and
/// `experiments/330-exit-codes.sh` drives both podvm and docker through every
/// case below and asserts they agree.
///
/// ⛔ Two clauses of `experiments/320-cli-contract.sh` had `[ "$rc" -eq 2 ]`
/// written into them and went red the day T-0802 measured docker and moved the
/// number. They read it from here now.
pub const CASES: &[(&str, i32, &str)] = &[
    (
        "flag-error",
        EXIT_FLAG_ERROR,
        "a verb's flag parser refused: an unknown option, a missing value, a value \
         it will not take, or a flag the parity table refuses",
    ),
    (
        "cli-error",
        EXIT_CLI_ERROR,
        "the verb refused after the flags parsed: an invalid reference (pull, \
         create, rmi, tag), a template \
         no verb can answer, a name that resolves to nothing, a name that a \
         container uses already (create), a missing argument, \
         an image that a container uses (rmi), an archive that load or import \
         will not read, a copy that leaves its tree (cp), or a verb neither \
         podvm nor docker has",
    ),
    (
        "runtime-error",
        EXIT_RUNTIME_ERROR,
        "podvm could not run the command at all; for run, each failure before \
         the payload starts, an invalid reference, a failed pull and a name in \
         use included",
    ),
    (
        "cannot-invoke",
        EXIT_CANNOT_INVOKE,
        "the command was found and could not be invoked: the kernel refused it \
         (EPERM, ENOEXEC, EACCES, EISDIR, EINVAL, ETXTBSY, ELIBBAD) or its \
         arguments and environment are too large (E2BIG)",
    ),
    ("not-found", EXIT_NOT_FOUND, "the command was not found"),
    (
        "below-trust",
        EXIT_BELOW_TRUST,
        "podvm box: the trust of the box (--trust untrusted, or trust of \
         .podvm.toml) asks for an isolation grade that no rung of this host \
         gives, and --allow-degraded is not given; no box is made",
    ),
    (
        "outside-profile",
        EXIT_OUTSIDE_PROFILE,
        "podvm box: the profile of the box (--kernel own, or kernel_policy of \
         .podvm.toml) admits no rung that is available to a box on this host, \
         or a kept box is on a rung that the profile does not admit; no box is \
         made and no command runs",
    ),
    (
        "no-arguments",
        0,
        "the bare name with no arguments prints the help and succeeds",
    ),
];

/// One case's code, or `None` where nothing names it.
pub fn code(case: &str) -> Option<i32> {
    CASES.iter().find(|(k, ..)| *k == case).map(|(_, c, _)| *c)
}

/// The table as one JSON document.
pub fn json() -> String {
    let mut s = String::from("[");
    for (i, (case, code, what)) in CASES.iter().enumerate() {
        if i > 0 {
            s.push(',');
        }
        // ⚠ Hand-serialised, and the only escaping that matters is the prose's.
        let what = what.replace('\\', "\\\\").replace('"', "\\\"");
        s.push_str(&format!(
            r#"{{"case":"{case}","code":{code},"what":"{what}"}}"#
        ));
    }
    s.push(']');
    s
}

/// The status a signalled payload reports, which is a shell's convention and
/// docker's. ⚠ Measured: `docker kill` on a running container makes `docker
/// wait` print 137, which is `128 + SIGKILL`.
pub fn from_signal(sig: i32) -> i32 {
    128 + sig
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ⛔ 137 is the number `experiments/330-exit-codes.sh` reads out of
    /// `docker wait` after a `docker kill`, and it is the one podvm has to
    /// produce for the same event.
    #[test]
    fn a_sigkilled_payload_is_137() {
        assert_eq!(from_signal(9), 137);
        assert_eq!(from_signal(15), 143);
    }

    /// ⛔ Every case is in the table, so a caller and a measurement read the
    /// same list. A constant with no row is one nobody can assert against.
    #[test]
    fn every_code_has_a_row_and_every_row_parses() {
        for c in [
            EXIT_FLAG_ERROR,
            EXIT_CLI_ERROR,
            EXIT_RUNTIME_ERROR,
            EXIT_CANNOT_INVOKE,
            EXIT_NOT_FOUND,
            EXIT_BELOW_TRUST,
            EXIT_OUTSIDE_PROFILE,
        ] {
            assert!(
                CASES.iter().any(|(_, code, _)| *code == c),
                "{c} has no row"
            );
        }
        assert_eq!(code("flag-error"), Some(125));
        assert_eq!(code("cli-error"), Some(1));
        assert_eq!(code("nope"), None);
        let doc = json();
        assert!(doc.starts_with('['), "{doc}");
        assert!(doc.contains(r#""case":"not-found","code":127"#), "{doc}");
    }

    /// ⚠ An assertion that the two names for 125 have not been given different
    /// values by an edit that looked local.
    #[test]
    fn the_two_names_for_125_are_one_number() {
        assert_eq!(EXIT_RUNTIME_ERROR, EXIT_FLAG_ERROR);
        assert_ne!(EXIT_CLI_ERROR, EXIT_FLAG_ERROR);
    }

    /// T-1528 (`330-exit-codes.sh`). The drive compares fourteen case names
    /// against the codes this table serves; what is pinned here is the
    /// table's own name inventory, so a dropped or renamed case breaks here
    /// rather than as a disagreement on a host with an engine. The drive
    /// reads six; `below-trust` (T-2307) and `outside-profile` (T-2312) are
    /// podvm's own.
    #[test]
    fn the_case_name_set_is_the_six_the_drive_reads_and_the_box_codes() {
        let names: Vec<&str> = CASES.iter().map(|(k, ..)| *k).collect();
        assert_eq!(
            names,
            [
                "flag-error",
                "cli-error",
                "runtime-error",
                "cannot-invoke",
                "not-found",
                "below-trust",
                "outside-profile",
                "no-arguments"
            ]
        );
        for (name, want, _) in CASES.iter() {
            assert_eq!(code(name), Some(*want), "{name} does not resolve");
        }
    }
}
