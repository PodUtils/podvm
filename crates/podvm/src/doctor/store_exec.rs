//! The `store_exec` row of `podvm doctor` (TODO/image.md T-1418), split
//! from `doctor.rs` for the limit of 500 lines.

/// TODO/image.md T-1418. The `store_exec` row alone: whether files
/// created under the store execute.
///
/// `yes` (0) runs the entry on; `no` (1) carries the probe's detail,
/// which names the directory and the `$PODVM_STORE` remedy; a probe
/// that cannot run (2) names its path and never reads as "no".
pub(super) fn store_exec_row() -> i32 {
    let store = match podvm_image::open_store() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("podvm doctor: {e}");
            return 2;
        }
    };
    store_exec_row_at(store.root())
}

/// The pure-addressable half of [`store_exec_row`], over a directory
/// rather than the process store, so tests drive it without touching
/// process-global state.
pub(super) fn store_exec_row_at(dir: &std::path::Path) -> i32 {
    match podvm_image::exec_probe::probe_store_exec(dir) {
        Ok(probe) => {
            println!(
                "store_exec: {}: {}",
                if probe.ok { "yes" } else { "no" },
                probe.detail
            );
            if probe.ok {
                0
            } else {
                1
            }
        }
        Err(e) => {
            eprintln!("podvm doctor: the store exec probe could not run: {e}");
            2
        }
    }
}
