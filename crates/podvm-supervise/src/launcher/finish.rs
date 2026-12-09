use super::{notice, table, Store};

/// TODO/cli.md T-1825: `pod_supervise` drops `Payload::keep` after it
/// wrote the end into the record, so the drop writes that end into the
/// `--report` of the detached run.
pub(super) struct Finish {
    pub(super) store: std::path::PathBuf,
    pub(super) id: String,
    pub(super) report: std::path::PathBuf,
    /// The leaf of the run, which the launcher left (T-2201).
    pub(super) leaf: Option<std::path::PathBuf>,
}

impl Drop for Finish {
    fn drop(&mut self) {
        let Ok(s) = Store::open(&self.store) else {
            return;
        };
        if let Ok(c) = crate::get(&s, &self.id) {
            let dir = table::dir(&s, &self.id);
            let own = notice::read_ownership(&dir);
            let _ = crate::report::finish(&self.report, &c, self.leaf.as_deref(), own.as_deref());
        }
    }
}
