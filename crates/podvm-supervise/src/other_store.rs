//! TODO/cli.md T-2289: the index of stores and the read of another store.

use crate::table::Detail;
use crate::{settings_at, Store};

/// TODO/cli.md T-2289: note the store of a run in the index of stores of the
/// caller, so that a shell with other variables can say where the run is. The
/// entries of the verbs that make a run call it; [`create`] does not, so that
/// a test of the table writes nothing under the home. Best effort.
pub fn note_store(store: &Store) {
    let _ = Store::note_root(store.root());
}

/// TODO/cli.md T-2289 (PodUtils/podvm#802): what the table of the store at
/// `root` holds, for the line that says where a container is. A read with
/// no lock, no reconcile and no write: the table is replaced by a rename.
/// `None` where the table is absent or does not parse. The caller checks
/// that it owns `root` ([`Store::other_roots`]).
pub struct Foreign {
    /// The records in the table.
    pub count: usize,
    /// Whether one of them has the name `want`, or an id that starts with it.
    pub has: bool,
}

pub fn foreign(root: &std::path::Path, want: Option<&str>) -> Option<Foreign> {
    let t = pod_supervise::table::read::<Detail>(&settings_at(root)).ok()?;
    let has = want.is_some_and(|w| {
        !w.is_empty()
            && t.containers
                .iter()
                .any(|c| c.name == w || c.id.starts_with(w))
    });
    Some(Foreign {
        count: t.containers.len(),
        has,
    })
}
