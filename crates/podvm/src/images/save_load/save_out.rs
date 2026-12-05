//! Where `podvm save` writes its tarball, and the code and the line of each
//! failure (TODO/cli.md T-2261, QA-B45-04).
//!
//! The manual: a refusal after the flags parsed exits 1. An output that
//! cannot be written, an image that is not in the store and a blob of it
//! that is missing or damaged are such refusals, as `load` gives 1 for an
//! archive that it cannot read. A store that cannot be read stays 125.

use std::path::{Path, PathBuf};

use podvm_image::error::{EXIT_CLI_ERROR, EXIT_RUNTIME_ERROR};
use podvm_image::platform::Platform;
use podvm_image::Store;

use super::super::archive_exit::Watched;
use super::saved_line;

/// The name of the temporary file of `save -o F` beside F is
/// `PREFIX-RANDOM.SUFFIX`.
pub(crate) const TEMP_PREFIX: &str = ".podvm-save";
pub(crate) const TEMP_SUFFIX: &str = ".partial";

/// The kind of the output path of `save -o`.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Target {
    /// A directory: refused.
    Dir,
    /// A device, a pipe or a socket: written directly, never removed.
    Special,
    /// A regular file, a link or no file: a new file beside it, renamed
    /// over it at the end.
    Replace,
}

/// The kind of `path`, from the file that it names (a link is followed).
pub(crate) fn target_of(path: &Path) -> Target {
    match std::fs::metadata(path) {
        Ok(m) if m.is_dir() => Target::Dir,
        Ok(m) if !m.is_file() => Target::Special,
        _ => Target::Replace,
    }
}

/// `podvm save -o PATH`.
pub(crate) fn save_to_file(
    store: &Store,
    want: &str,
    platform: Option<&Platform>,
    path: &str,
) -> i32 {
    let target = Path::new(path);
    let (file, temp) = match target_of(target) {
        Target::Dir => {
            eprintln!("podvm save: {path}: is a directory; --output takes a file");
            return EXIT_CLI_ERROR;
        }
        Target::Special => match std::fs::OpenOptions::new().write(true).open(target) {
            Ok(f) => (f, None),
            Err(e) => return refused_output(path, &pod_core::text::file_words(target, &e)),
        },
        Target::Replace => {
            let dir = match target.parent() {
                Some(d) if !d.as_os_str().is_empty() => d,
                _ => Path::new("."),
            };
            match pod_core::files::new_temp_file(dir, TEMP_PREFIX, TEMP_SUFFIX) {
                Ok((p, f)) => (f, Some(p)),
                Err(e) => return refused_output(path, &pod_core::text::file_words(target, &e)),
            }
        }
    };
    // ⛔ Only the file that this save made goes on a failure: never the
    // path that the caller named. As root, the removal of `-o /dev/full`
    // removed the device node.
    let drop_temp = |temp: &Option<PathBuf>| {
        if let Some(t) = temp {
            let _ = std::fs::remove_file(t);
        }
    };
    // TODO/cli.md T-2263 (QA-B46-02): a signal while the save writes
    // removes the temporary file; the drop at the return ends that.
    let _removal = temp.as_deref().map(super::interrupt::arm);
    let mut out = Watched::new(file);
    let done = podvm_image::layout::save_for(store, want, platform, &mut out);
    let (failed, words) = (out.failed, out.words.take());
    let file = out.into_inner();
    let done = match done {
        Ok(d) => d,
        Err(_) if failed => {
            drop_temp(&temp);
            let words = words.unwrap_or_else(|| "the write failed".to_string());
            return refused_output(path, &words);
        }
        Err(e) => {
            drop_temp(&temp);
            return refused_image(want, &e);
        }
    };
    if let Some(t) = &temp {
        let finished = file.sync_all().and_then(|()| std::fs::rename(t, target));
        if let Err(e) = finished {
            drop_temp(&temp);
            return refused_output(path, &pod_core::text::io_words(&e));
        }
    }
    eprintln!("{}", saved_line(want, &done));
    0
}

/// `podvm save` to stdout (no `-o`, or `-o -`).
///
/// TODO/cli.md T-2263 (QA-B46-01): fd 1 itself takes the tarball, so that
/// each error of a write (EBADF of a stdout that is open for reading only
/// included) fails the save with exit 1 and one line. Where fd 1 was
/// closed when podvm started, the tarball would go to the `/dev/null`
/// that the runtime put there: `save` refuses it.
pub(crate) fn save_to_stdout(store: &Store, want: &str, platform: Option<&Platform>) -> i32 {
    if crate::names::stdout::closed_at_start() {
        return stdout_refused(CLOSED_STDOUT);
    }
    let mut out = Watched::new(std::io::BufWriter::with_capacity(
        64 * 1024,
        crate::names::stdout::fd1(),
    ));
    let done = podvm_image::layout::save_for(store, want, platform, &mut out);
    let flushed = std::io::Write::flush(&mut out);
    match done {
        Ok(done) if flushed.is_ok() => {
            eprintln!("{}", saved_line(want, &done));
            0
        }
        // TODO/cli.md T-2100: one line for a write that failed.
        _ if out.failed => {
            let words = out
                .words
                .take()
                .unwrap_or_else(|| "the write failed".into());
            stdout_refused(&words)
        }
        Ok(_) => stdout_refused("the write failed"),
        Err(e) => refused_image(want, &e),
    }
}

/// The words of a stdout that was closed when podvm started.
pub(crate) const CLOSED_STDOUT: &str = "stdout is closed; give -o FILE";

/// The line and the code of a stdout that does not take the tarball.
fn stdout_refused(words: &str) -> i32 {
    let line = if words == CLOSED_STDOUT {
        format!("podvm save: {words}")
    } else {
        format!("podvm save: stdout: {words}")
    };
    crate::names::stdout::reported(&line);
    EXIT_CLI_ERROR
}

/// The line and the code of an output that does not take the tarball.
fn refused_output(path: &str, words: &str) -> i32 {
    eprintln!("podvm save: {path}: {words}");
    EXIT_CLI_ERROR
}

/// The line and the code of a failure of the store or of the image.
pub(crate) fn refused_image(want: &str, e: &podvm_image::Error) -> i32 {
    let (line, code) = image_failure(want, e);
    eprintln!("podvm save: {line}");
    code
}

/// What a failure of the image or of the store says, and its code: a blob
/// that is missing or damaged is a refusal of this image (1); the image
/// that is not in the store keeps its own code (1); each other failure of
/// the store is podvm's (125).
pub(crate) fn image_failure(want: &str, e: &podvm_image::Error) -> (String, i32) {
    use podvm_image::Error as E;
    let blob = |path: &str| {
        let hex = Path::new(path)
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        format!("sha256:{hex}")
    };
    match e {
        E::Io { path, source } if source.kind() == std::io::ErrorKind::NotFound => (
            format!(
                "{want}: the store has no file for the blob {}; `podvm pull` of the \
                 image fetches it again",
                blob(path)
            ),
            EXIT_CLI_ERROR,
        ),
        E::DigestMismatch { want: d, got, .. } => (
            format!(
                "{want}: the blob {d} in the store is damaged: its bytes hash to {got}; \
                 `podvm verify` names each such blob"
            ),
            EXIT_CLI_ERROR,
        ),
        E::Io { path, source } => (
            format!("{path}: {}", pod_core::text::io_words(source)),
            EXIT_RUNTIME_ERROR,
        ),
        other => (other.to_string(), other.exit_code()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// TODO/cli.md T-2261 (QA-B45-04): one table of the failures of the
    /// store and of the image: the code that the manual gives, and a line
    /// with no "(os error N)".
    #[test]
    fn each_failure_of_the_image_has_the_code_of_the_manual() {
        use podvm_image::Error as E;
        let gone = || std::io::Error::from_raw_os_error(2);
        let denied = || std::io::Error::from_raw_os_error(13);
        let blob = "/s/blobs/sha256/abc";
        // (the failure, the code, the words of the line)
        let rows: Vec<(E, i32, &str)> = vec![
            (
                E::io(blob.to_string(), gone()),
                1,
                "no file for the blob sha256:abc",
            ),
            (
                E::DigestMismatch {
                    what: format!("stored blob {blob}"),
                    want: "sha256:abc".into(),
                    got: "sha256:def".into(),
                },
                1,
                "the blob sha256:abc in the store is damaged",
            ),
            (E::NoSuchImage("x:1".into()), 1, "no such image: x:1"),
            (E::io(blob.to_string(), denied()), 125, "Permission denied"),
        ];
        for (e, code, words) in rows {
            let (line, got) = image_failure("x:1", &e);
            assert_eq!(got, code, "{line}");
            assert!(line.contains(words), "{line}");
            assert!(!line.contains("os error"), "{line}");
        }
    }

    /// TODO/cli.md T-2261 (QA-B45-04): the kind of each output path. Only a
    /// regular file, a link or no file is replaced by a rename; a device is
    /// written directly and never removed.
    #[test]
    fn each_output_path_has_its_kind() {
        let dir = std::env::temp_dir().join(format!("podvm-save-target-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("f");
        std::fs::write(&file, b"x").unwrap();
        let link = dir.join("l");
        std::os::unix::fs::symlink(&file, &link).unwrap();
        let rows: [(&Path, Target); 6] = [
            (&dir, Target::Dir),
            (Path::new("/dev/full"), Target::Special),
            (Path::new("/dev/null"), Target::Special),
            (&file, Target::Replace),
            (&link, Target::Replace),
            (Path::new("/nonexistent/x.tar"), Target::Replace),
        ];
        for (path, kind) in rows {
            assert_eq!(target_of(path), kind, "{}", path.display());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }
}
