//! TODO/cli.md T-2289 (PodUtils/podvm#802): the line that says where a
//! container is, when the store that a verb read does not hold it.
//!
//! The store is chosen for each process (`PODVM_STORE`, else the XDG data
//! directory, else `HOME`). A run made with another `PODVM_STORE`, or by
//! another user, is then not in the table that `ps`, `logs` and `stop`
//! read. The line goes to stderr only: stdout and the exit code stay as
//! they were.
//!
//! ⛔ The line reads only a store that the caller owns and that the
//! variables name ([`podvm_image::Store::other_roots`]). It gives the
//! number of records, or whether the one name the caller asked for exists:
//! never the name of another container.

use std::path::{Path, PathBuf};

/// The line for `verb`, or `None` where no other store holds what the
/// caller looked for. `want` is the name that the caller gave; `None` is
/// a listing (`ps`).
pub(crate) fn line(
    verb: &str,
    want: Option<&str>,
    current: &Path,
    others: &[PathBuf],
) -> Option<String> {
    for o in others {
        let Some(f) = podvm_supervise::foreign(o, want) else {
            continue;
        };
        let o = o.display();
        match want {
            None if f.count > 0 => {
                let word = if f.count == 1 {
                    "container"
                } else {
                    "containers"
                };
                return Some(format!(
                    "podvm {verb}: no containers in store {}; store {o} holds {} {word} \
                     (set PODVM_STORE={o} to read it)",
                    current.display(),
                    f.count
                ));
            }
            Some(w) if f.has => {
                return Some(format!(
                    "podvm {verb}: no container {w} in store {}; one exists in store {o} \
                     (set PODVM_STORE={o})",
                    current.display()
                ));
            }
            _ => {}
        }
    }
    None
}

/// Print [`line`] for the stores of this process: the store that the
/// verb read is the default root now.
pub(crate) fn hint(verb: &str, want: Option<&str>) {
    let Ok(current) = podvm_image::default_root() else {
        return;
    };
    let others = podvm_image::Store::other_roots(&current);
    if let Some(l) = line(verb, want, &current, &others) {
        eprintln!("{l}");
    }
}
