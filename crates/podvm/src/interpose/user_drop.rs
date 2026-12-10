//! TODO/cli.md T-2316: `--user` where the interposer does not load.
//!
//! TODO/cli.md T-1757 refuses a payload that loads no interposer (a static
//! program, for example) under `--user`, because the interposer was the
//! only step that acted on the flag. On the namespace rung with a
//! subordinate range that holds the ids, pod-enter changes the payload to
//! them itself, under its nested lock (TODO/probe.md T-2279). There the run
//! goes on with the tier declined; each other run keeps the refusal of
//! T-1757, word for word.

/// The step of a run, other than the interposer, that changes the payload
/// to the ids of `--user`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UserDrop {
    /// No step: only the interposer acts on `--user` (TODO/cli.md T-1757).
    None,
    /// pod-enter, in podvm's own user namespace with a subordinate range
    /// that holds the ids (a foreground `run`).
    Range,
    /// pod-enter, in the user namespace with the range that the launcher of
    /// `run -d`, `create` and `start` enters. The record carries the mark
    /// [`podvm_supervise::launcher::USER_RANGE_VAR`], and the launcher
    /// refuses a start whose range does not hold the ids.
    AtStart,
}

/// A declined tier of a run with the identity `id`: the refusal of T-1757
/// where no step changes the payload to the ids, else the decline note,
/// the note of the step, and the mark of a record that the launcher reads.
pub(super) fn declined(
    verb: &str,
    first: &str,
    why: String,
    id: &str,
    drop: UserDrop,
    env: &mut Vec<String>,
    note: &mut String,
) -> Result<(), String> {
    let by = match drop {
        UserDrop::None => {
            return Err(format!(
                "podvm {verb}: --user {id} cannot reach {first}: {why}. podvm refuses \
                 rather than run it as another user (TODO/cli.md T-1757)"
            ))
        }
        UserDrop::Range => "in the user namespace of this run with the subordinate range",
        UserDrop::AtStart => {
            let mark = podvm_supervise::launcher::USER_RANGE_VAR;
            podvm_enter::envvar::remove(env, mark);
            env.push(format!("{mark}={first}"));
            "in the user namespace with the subordinate range that the launcher enters at \
             each start, which refuses a start where the range does not hold the ids"
        }
    };
    super::decline(note, verb, first, why);
    note.push_str(&format!(
        "podvm {verb}: --user {id}: pod-enter changes the payload to the ids {by} \
         (TODO/cli.md T-2316)\n"
    ));
    Ok(())
}
