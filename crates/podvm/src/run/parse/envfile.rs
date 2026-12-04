//! The files of `--env-file` and `--env-file0` (TODO/cli.md T-0801, T-1971).

use super::values::from_host;
use super::*;

/// The line and the byte of the first byte that is not UTF-8 (TODO/cli.md
/// T-2064); `(1, 0)` for bytes that are.
pub(crate) fn utf8_line(bytes: &[u8]) -> (usize, usize) {
    let at = std::str::from_utf8(bytes).map_or_else(|e| e.valid_up_to(), |_| 0);
    (bytes[..at].iter().filter(|b| **b == b'\n').count() + 1, at)
}

/// The ceiling of a file of `--env-file`, `--env-file0` and `--label-file`.
pub(crate) const MAX_FLAG_FILE: u64 = 1_048_576;

/// TODO/cli.md T-2250 (QA-B43-05): the bytes of the file that a flag
/// names, as docker reads it: each path that opens for reading and is not
/// a directory (a regular file, `/dev/null`, a pipe such as `/dev/fd/63`
/// of `<(...)`). The read stops one byte past [`MAX_FLAG_FILE`], so a pipe
/// or a device with no end is refused and never buffered whole. The error
/// is the end of the line after the path (`: why` or ` is ...`).
pub(crate) fn read_bounded(path: &str) -> std::result::Result<Vec<u8>, String> {
    use std::io::Read;
    if path.is_empty() {
        return Err(" is an empty path".into());
    }
    let file = std::fs::File::open(path).map_err(|e| format!(": {e}"))?;
    let meta = file.metadata().map_err(|e| format!(": {e}"))?;
    if meta.is_dir() {
        return Err(" is a directory".into());
    }
    if !super::access::caller_may(&meta, 0o400) {
        return Err(": Permission denied (the mode lets its owner not read it)".into());
    }
    if meta.is_file() && meta.len() > MAX_FLAG_FILE {
        return Err(format!(
            " is {} bytes, over the {MAX_FLAG_FILE}-byte ceiling",
            meta.len()
        ));
    }
    let mut bytes = Vec::new();
    file.take(MAX_FLAG_FILE + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| format!(": {e}"))?;
    if bytes.len() as u64 > MAX_FLAG_FILE {
        return Err(format!(" gives more than the {MAX_FLAG_FILE}-byte ceiling"));
    }
    Ok(bytes)
}

/// `--env-file`: docker's file of `KEY=VALUE` lines, loaded at the flag's
/// position so a later `-e` wins over the file and a later file over an
/// earlier flag, the same rule `-e` already documents. TODO/cli.md T-0801.
///
/// The file is bounded (1 MiB) and must be UTF-8: buffering an unbounded
/// body or guessing at bytes is the shape
/// `docs/conventions/forbidden-patterns.md` refuses. A line with a name
/// and no `=` takes the value of the name from the caller's environment,
/// and gives nothing where the caller has none, as docker does and as
/// `-e NAME` does (TODO/cli.md T-2070, OR-B38-11).
pub(crate) fn read_env_file(verb: &str, path: &str) -> std::result::Result<Vec<String>, i32> {
    let bytes = read_bounded(path).map_err(|why| {
        eprintln!("podvm {verb}: --env-file {path:?}{why}");
        EXIT_FLAG_ERROR
    })?;
    // TODO/cli.md T-2064: bytes that are not UTF-8 name the line.
    let text = String::from_utf8(bytes).map_err(|e| {
        let (line, at) = utf8_line(e.as_bytes());
        eprintln!(
            "podvm {verb}: --env-file {path:?} line {line} is not UTF-8 (byte {at} of the file)"
        );
        EXIT_FLAG_ERROR
    })?;
    env_lines(&text, &from_host).map_err(|(n, why)| {
        eprintln!("podvm {verb}: --env-file {path:?} line {n} {why}");
        EXIT_FLAG_ERROR
    })
}

/// The entries of the text of an env file. `host` gives the entry of a
/// line with a name and no `=`. A UTF-8 byte order mark on line 1 is not
/// part of the first name (docker drops it). The error holds the line
/// number and the end of the line of the refusal.
pub(crate) fn env_lines(
    text: &str,
    host: &dyn Fn(&str) -> Option<String>,
) -> std::result::Result<Vec<String>, (usize, String)> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut out = Vec::new();
    for (n, raw) in text.lines().enumerate() {
        // As docker: the front of the line goes, and nothing else of a line
        // with an `=`; the value is the bytes after the first `=`, a trailing
        // space too (TODO/cli.md T-2108, OR-B42-08).
        let line = raw.trim_start();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, v)) = line.split_once('=') else {
            let line = line.trim_end();
            if line.contains(char::is_whitespace) {
                return Err((n + 1, format!("has white space in the name: {line:?}")));
            }
            name_ok(line).map_err(|why| (n + 1, why))?;
            out.extend(host(line));
            continue;
        };
        if key.is_empty() {
            return Err((n + 1, format!("has no name: {line:?}")));
        }
        if key.contains(char::is_whitespace) {
            let hint = if key.starts_with("export ") {
                "; an env file takes NAME=VALUE, and `export` is not part of it"
            } else {
                ""
            };
            return Err((n + 1, format!("has white space in the name: {key:?}{hint}")));
        }
        name_ok(key).map_err(|why| (n + 1, why))?;
        // TODO/cli.md T-1828: the value as the line gives it, quotes too,
        // as docker and podman keep it (`B="two words"` is `"two words"`).
        out.push(format!("{key}={v}"));
    }
    Ok(out)
}

/// A name of an env file does not start with a digit: no shell and no
/// payload reads it as a name (TODO/cli.md T-2108, OR-B42-08).
fn name_ok(key: &str) -> std::result::Result<(), String> {
    if key.starts_with(|c: char| c.is_ascii_digit()) {
        return Err(format!("has a name that starts with a digit: {key:?}"));
    }
    Ok(())
}

/// `--env-file0 PATH` (PodUtils/podrunner#300, TODO/cli.md T-1971): the
/// entries `KEY=VALUE` with a NUL after each, as `env -0` writes them, so
/// that a value can hold a newline. The checks of the file are those of
/// [`read_env_file`]; a value is kept byte for byte, with no trim.
pub(crate) fn read_env_file0(verb: &str, path: &str) -> std::result::Result<Vec<String>, i32> {
    let refuse = |why: String| {
        eprintln!("podvm {verb}: --env-file0 {path:?}{why}");
        EXIT_FLAG_ERROR
    };
    let bytes = read_bounded(path).map_err(refuse)?;
    let mut out = Vec::new();
    for (n, raw) in bytes.split(|b| *b == 0).enumerate() {
        if raw.is_empty() {
            continue;
        }
        let Ok(entry) = std::str::from_utf8(raw) else {
            return Err(refuse(format!(" entry {} is not UTF-8", n + 1)));
        };
        match entry.split_once('=') {
            Some((k, _)) if !k.is_empty() && !k.contains(['\n', '\r']) => {
                out.push(entry.to_string())
            }
            Some(_) => return Err(refuse(format!(" entry {} has no name", n + 1))),
            None => return Err(refuse(format!(" entry {} has no `=`", n + 1))),
        }
    }
    Ok(out)
}

/// `--label-file PATH` (TODO/cli.md T-2250, QA-B43-06): docker's file of
/// labels, one `KEY=VALUE` (or a bare `KEY`, an empty value) a line, with
/// `#` comments and blank lines ignored. The file opens as
/// [`read_bounded`] says and must be UTF-8; a key with white space names
/// its line, as docker does.
pub(crate) fn read_label_file(verb: &str, path: &str) -> std::result::Result<Vec<String>, i32> {
    let refuse = |why: String| {
        eprintln!("podvm {verb}: --label-file {path:?}{why}");
        EXIT_FLAG_ERROR
    };
    let bytes = read_bounded(path).map_err(refuse)?;
    let text = String::from_utf8(bytes).map_err(|e| {
        let (line, at) = utf8_line(e.as_bytes());
        refuse(format!(" line {line} is not UTF-8 (byte {at} of the file)"))
    })?;
    label_lines(text.strip_prefix('\u{feff}').unwrap_or(&text))
        .map_err(|(n, why)| refuse(format!(" line {n} {why}")))
}

/// `--label-file PATH` into `labels`, each as `--label` (TODO/cli.md T-2250).
pub(crate) fn label_file(verb: &str, path: &str, labels: &mut Vec<String>) -> Result<(), i32> {
    for l in read_label_file(verb, path)? {
        super::values::push_label(labels, super::values::label(verb, &l)?);
    }
    Ok(())
}

/// The labels of the text of a label file; the error holds the line.
pub(crate) fn label_lines(text: &str) -> std::result::Result<Vec<String>, (usize, String)> {
    let mut out = Vec::new();
    for (n, raw) in text.lines().enumerate() {
        let line = raw.trim_start();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let (key, value) = match line.split_once('=') {
            Some((k, v)) => (k, Some(v)),
            None => (line.trim_end(), None),
        };
        if key.is_empty() {
            return Err((n + 1, format!("has no key: {line:?}")));
        }
        if key.contains(char::is_whitespace) {
            return Err((n + 1, format!("has white space in the key: {key:?}")));
        }
        out.push(format!("{key}={}", value.unwrap_or("")));
    }
    Ok(out)
}
