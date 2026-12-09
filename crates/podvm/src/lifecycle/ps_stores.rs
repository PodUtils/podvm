//! TODO/cli.md T-2289 (PodUtils/podvm#802): `ps --all-stores`, the
//! containers of each store of the caller in one table.
//!
//! The stores are the current one and [`podvm_image::Store::other_roots`]
//! (the roots that the variables name and the index of the stores that the
//! verbs of the caller used): the same source as the line that `logs` and
//! `stop` print for a name of another store. Each other store is read as
//! `ps` reads its own (the table, the reconcile of the dead), so a state
//! is not stale. A store that cannot be read gives one line on stderr and
//! the exit code 125 at the end; the rows of the others still come out.
//! The flag is the one of `kubectl get --all-namespaces`: the column STORE
//! is added only with the flag, as the first one, and `{{.Store}}` is a
//! field of `--format` with and without it.

use podvm_supervise::table::Container;

/// The containers of the other stores of the caller, each with its store:
/// `(root, container)`, store by store, the newest of a store first.
/// `failed` is true where a store that holds a table could not be read.
pub(super) fn others(current: &std::path::Path, all: bool) -> (Vec<(String, Container)>, bool) {
    read(&podvm_image::Store::other_roots(current), all)
}

/// [`others`] over the given roots.
pub(super) fn read(roots: &[std::path::PathBuf], all: bool) -> (Vec<(String, Container)>, bool) {
    let mut rows = Vec::new();
    let mut failed = false;
    for root in roots {
        // A directory with no table is not a store: nothing to say.
        if podvm_supervise::foreign(root, None).is_none() {
            continue;
        }
        let shown = root.display().to_string();
        let read = podvm_image::Store::open(root)
            .map_err(|e| e.to_string())
            .and_then(|s| podvm_supervise::list(&s, all).map_err(|e| e.to_string()));
        match read {
            Ok(mut list) => {
                super::ps_view::newest_first(&mut list);
                rows.extend(list.into_iter().map(|c| (shown.clone(), c)));
            }
            Err(e) => {
                eprintln!("podvm ps: store {shown}: {e}");
                failed = true;
            }
        }
    }
    (rows, failed)
}
