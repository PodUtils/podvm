//! The working directory of `exec` (TODO/cli.md T-2100, OR-B41-17).

use pod_enter::{abi, check_workdir_as, Result, WorkdirMade};

/// The check of the working directory of `exec`: `check_workdir_as` with
/// [`WorkdirMade::NotMade`]. docker's `exec -w` makes no directory, so the
/// refusal of a missing one does not say "docker creates it" (TODO/cli.md
/// T-2100, OR-B41-17; podcrates `v0.87.0`, PodUtils/podvm#678).
pub fn check_exec_workdir<G: abi::GuestRoot + ?Sized>(
    root: &G,
    workdir: &str,
    image: &str,
) -> Result<()> {
    check_workdir_as(root, workdir, image, WorkdirMade::NotMade)
}
