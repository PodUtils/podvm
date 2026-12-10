//! TODO/enter.md T-2313: the notices of the entry (the line of pod-enter
//! about a setup that fell back, as "the user namespace maps one id") go to
//! the file `notice` of the container, not to its log. The log holds what
//! the payload prints and nothing else: a line of the entry before the
//! output of the payload broke each test and each reader of `logs`.

use std::io::Write;
use std::path::PathBuf;

/// The name of the file of the notices, beside the record of the container.
pub const NOTICE_FILE: &str = "notice";

/// TODO/probe.md T-2220: the file beside the record that holds what the user
/// namespace of the launcher mapped, in the words of `podvm_probe::ownership`.
/// `inspect` and the `--report` of a detached run read it.
pub const OWNERSHIP_FILE: &str = "ownership";

/// Write the outcome of the entry of the launcher into [`OWNERSHIP_FILE`] of
/// `dir`: `entered`: the launcher took the route of the range; else the file is removed. A file that
/// cannot be written is dropped (a note never stops a payload). `planned`:
/// the ownership of the plan of pod-enter (the range of host root,
/// TODO/probe.md T-2286), in place of the map of the launcher.
pub fn record_ownership(
    dir: &std::path::Path,
    entered: bool,
    planned: Option<podvm_probe::ownership::Ownership>,
) {
    use podvm_probe::ownership::Ownership;
    let path = dir.join(OWNERSHIP_FILE);
    let map = std::fs::read_to_string("/proc/self/uid_map").unwrap_or_default();
    let got = planned.or_else(|| Ownership::of_uid_map(&map).filter(|_| entered));
    match got {
        Some(o) => {
            let _ = std::fs::write(&path, o.words());
        }
        None => {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// The words in [`OWNERSHIP_FILE`] of `dir`, or `None`.
pub fn read_ownership(dir: &std::path::Path) -> Option<String> {
    let t = std::fs::read_to_string(dir.join(OWNERSHIP_FILE)).ok()?;
    let t = t.trim();
    (!t.is_empty() && t.len() < 200).then(|| t.to_string())
}

/// A writer that appends to the file of the notices. It opens the file on
/// the first line, so a start with no notice leaves no file. A file that
/// cannot open drops the line and reports success: a notice never stops a
/// payload (the quality rule 2b: no edge turns a note into a failure).
pub struct Notices {
    path: PathBuf,
    file: Option<std::fs::File>,
}

impl Notices {
    pub fn new(path: PathBuf) -> Self {
        Self { path, file: None }
    }

    fn open(&mut self) -> Option<&mut std::fs::File> {
        if self.file.is_none() {
            use std::os::unix::fs::OpenOptionsExt;
            self.file = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .mode(0o600)
                .custom_flags(libc_nofollow())
                .open(&self.path)
                .ok();
        }
        self.file.as_mut()
    }
}

/// `O_NOFOLLOW`: a link in the place of the file takes no notice.
const fn libc_nofollow() -> i32 {
    0o400000
}

impl Write for Notices {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if let Some(f) = self.open() {
            // A notice that cannot be written is dropped: it is a line of
            // the setup, like a write to stderr, and never stops the run.
            f.write_all(buf).unwrap_or(());
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One rule: whatever the entry writes lands in the file of the
    /// notices, the log stays empty, and a path that cannot open drops the
    /// line with no error.
    #[test]
    fn a_notice_goes_to_its_file_and_never_to_the_log() {
        let dir = std::env::temp_dir().join(format!("podvm-notice-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (log, note) = (dir.join("log"), dir.join(NOTICE_FILE));
        std::fs::write(&log, "").unwrap();
        let mut n = Notices::new(note.clone());
        writeln!(
            n,
            "podvm: the user namespace maps one id: /etc/subuid is missing"
        )
        .unwrap();
        writeln!(n, "second").unwrap();
        assert_eq!(std::fs::read_to_string(&log).unwrap(), "");
        let text = std::fs::read_to_string(&note).unwrap();
        assert_eq!(text.lines().count(), 2, "{text:?}");
        let mut lost = Notices::new(dir.join("no/such/dir/notice"));
        assert!(writeln!(lost, "x").is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
