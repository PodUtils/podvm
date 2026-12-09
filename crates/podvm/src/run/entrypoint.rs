//! The entrypoint of a run and the refusal of a run with no command.

use super::Opts;

/// The image's entrypoint and `--entrypoint` for `Plan::argv_for`.
/// docker's `--entrypoint ""` clears the image's entrypoint: the command
/// (or the image's `Cmd`) runs alone (TODO/cli.md T-1661).
pub(super) fn entrypoints<'a>(
    image: Option<&'a [String]>,
    o: &'a Opts,
) -> (Option<&'a [String]>, Option<&'a str>) {
    match o.entrypoint.as_deref() {
        Some("") => (None, None),
        // PodUtils/podrunner#325 (TODO/machine.md T-1993): with
        // `--podvm-init=image` the init of the image boots as PID 1 and
        // stands for its Entrypoint (an image made for an init declares
        // `/sbin/init`). The command runs beside it with no such prefix:
        // before, the instance ran `/sbin/init CMD...` as a second process,
        // which printed "Too many arguments." and ran nothing.
        None if o.init_image => (None, None),
        given => (image, given),
    }
}

/// The refusal of a run with no command. With `--podvm-init=image` the
/// Entrypoint of the image is its init, never the command
/// (PodUtils/podrunner#325).
pub(super) fn nothing_to_run(verb: &str, image: &str, init_image: bool) -> String {
    if init_image {
        format!(
            "podvm {verb}: --podvm-init=image boots the Entrypoint of {image} as its init, \
             and the image declares no Cmd and no command was given. There is nothing to \
             run beside the init"
        )
    } else {
        format!(
            "podvm {verb}: {image} declares neither an Entrypoint nor a Cmd, and no \
             command was given. There is nothing to run"
        )
    }
}
