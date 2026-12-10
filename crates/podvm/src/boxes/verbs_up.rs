//! TODO/cli.md T-2310: the parts of the verbs `new`, `attach` and `stat`
//! of a box. `up` and `new` are a make of `podvm box` (`boxes.rs`,
//! [`super::Mode`]); `attach` is `exec` of `/bin/sh` on a terminal; `stat`
//! prints the record of the box with its state.

use std::io::{IsTerminal, Write};

use podvm_image::error::EXIT_RUNTIME_ERROR;

use super::keep::{self, Kept};
use super::record::{self, Record};
use super::verbs::{no_box, Fail};

/// The highest number of a name that `podvm box new` makes.
pub const LAST_NUMBER: u32 = 99;

/// The first name of `BASE-2` to `BASE-99` that is a name of a container
/// and that `taken` does not hold, or `None`.
pub fn first_free(base: &str, taken: impl Fn(&str) -> bool) -> Option<String> {
    (2..=LAST_NUMBER)
        .map(|n| format!("{base}-{n}"))
        .find(|c| podvm_windows::machines::valid_name(c) && !taken(c))
}

/// The name of `podvm box new` with no NAME: the first name after `base`
/// with no record in the store. This reads the store and makes no file;
/// `keep::ready` refuses a container or a machine of the name under the
/// lock of the box. `Err` is the exit code; the line is on stderr.
pub fn free_name(base: &str) -> Result<String, i32> {
    let root = podvm_image::default_root().ok();
    let taken = |c: &str| {
        root.as_deref()
            .is_some_and(|r| !matches!(record::read(r, c), Ok(None)))
    };
    first_free(base, taken).ok_or_else(|| {
        eprintln!(
            "podvm box new: the names {base}-2 to {base}-{LAST_NUMBER} are taken or are no \
             name of a container; give NAME"
        );
        EXIT_RUNTIME_ERROR
    })
}

/// `podvm box attach` needs a terminal on stdin and stdout. `Err` is the
/// exit code; the line is on stderr.
pub fn terminal() -> Result<(), i32> {
    if std::io::stdin().is_terminal() && std::io::stdout().is_terminal() {
        return Ok(());
    }
    eprintln!(
        "podvm box attach: stdin or stdout is not a terminal; podvm box exec [NAME] -- \
         COMMAND runs a command with no terminal"
    );
    Err(EXIT_RUNTIME_ERROR)
}

/// The document of `podvm box stat`: the record, its state and the
/// isolation grade of its rung, from `found` (the box in the store).
pub fn document(r: &Record, found: &Result<Option<Kept>, String>) -> Result<String, String> {
    let mut v: serde_json::Value = serde_json::from_str(&r.text())
        .map_err(|e| format!("the record of {} as JSON: {e}", r.name))?;
    let (state, grade) = match found {
        Ok(Some(k)) => (
            Some(if k.running { "running" } else { "stopped" }),
            k.grade.clone(),
        ),
        Ok(None) => (Some("missing"), None),
        Err(_) => (None, None),
    };
    if let Some(o) = v.as_object_mut() {
        o.insert("state".into(), serde_json::json!(state));
        o.insert("isolation_grade".into(), serde_json::json!(grade));
    }
    Ok(format!("{v:#}\n"))
}

/// `podvm box stat NAME`.
pub(super) fn stat(store: &podvm_image::Store, name: &str) -> Result<(), Fail> {
    let Some(r) = record::read(store.root(), name)? else {
        return Err(Fail::Code(no_box("stat", name)));
    };
    let found = keep::find(store, name, &r.dir);
    let doc = document(&r, &found)?;
    if let Err(e) = std::io::stdout().lock().write_all(doc.as_bytes()) {
        return Err(format!("stdout: {e}").into());
    }
    match found {
        Ok(_) => Ok(()),
        Err(e) => Err(format!("the state of {name}: {e}").into()),
    }
}
