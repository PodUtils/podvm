//! `podvm run`: milestone M3.
//!
//! [`TODO/milestones.md`](../../../TODO/milestones.md) T-1104,
//! [`TODO/enter.md`](../../../TODO/enter.md) T-0501 to T-0506,
//! [`TODO/cli.md`](../../../TODO/cli.md) T-0802.
//!
//! ⭐ **This verb is the product requirement the whole specification exists
//! for**: an agent that knows `docker` needs zero new knowledge. So its
//! argument surface, its output channels and its exit codes are docker's, and
//! where podvm cannot honour something it says so in one line rather than
//! pretending.

use std::io::Write;

use podvm_enter::{binfmt, Fds, Plan, RootDir};
use podvm_image::error::{EXIT_CLI_ERROR, EXIT_FLAG_ERROR};
use podvm_image::platform::Platform;
use podvm_image::transport::Policy;

mod parse;

// TODO/cli.md T-2292: the help, from the table of the flags.
pub(crate) mod help;

/// The parser of `run` and `create` for the table of [`crate::number`].
#[cfg(test)]
pub(crate) fn parse_probe(verb: &str, args: &[String]) -> Result<(), i32> {
    parse::parse(verb, args).map(drop)
}
pub use parse::*;

mod foreground;
/// `run --report PATH` (TODO/cli.md T-1695).
pub(crate) mod report;
pub use foreground::*;

mod prepare;
// TODO/image.md T-1781: the spare tree of an image.
pub(crate) mod spare;
// TODO/probe.md T-1746: the findings from the cache of T-0111.
pub(crate) mod probe_cache;
pub(crate) use prepare::*;

pub(crate) mod home; // TODO/enter.md T-1986, TODO/cli.md T-2261
mod tree;
pub(crate) use tree::drop_unrecorded;

mod entrypoint; // `--entrypoint` and the refusal of a run with no command
use entrypoint::{entrypoints, nothing_to_run};

/// The command under the profile's `fs.wrap` (TODO/cli.md T-1654) or its
/// runtime (T-1661). An empty command stays empty, so that its refusal
/// names the image.
fn wrapped(o: &Opts, argv: Vec<String>) -> Vec<String> {
    crate::profile::runtime::under(&o.wrap, &o.drops, argv)
}

mod acquire;
pub(crate) mod binds; // TODO/enter.md T-1920
pub(crate) mod cgroup; // TODO/cli.md T-1747
mod devices; // TODO/enter.md T-1939
mod fallback; // TODO/enter.md T-1953
pub(crate) mod overlay; // TODO/enter.md T-2101
mod proc_mount; // TODO/enter.md T-2285
pub(crate) mod read_only; // TODO/cli.md T-2108
pub(crate) mod tmpfs; // TODO/machine.md T-1968
mod user_ns; // TODO/enter.md T-1927
mod wall;
pub(crate) use acquire::*;

// TODO/cli.md T-1760: the pty of `run -t`.
pub(crate) mod pty;

// TODO/machine.md T-1656: a guest from an OCI image.
mod foreign;
mod incus_tree; // TODO/machine.md T-2085
mod machine;
mod pcache;
pub(crate) mod windows_door; // TODO/machine.md T-1870
                             // TODO/enter.md T-1729: gVisor's runsc.
mod runsc;
mod unkernel; // --podvm-tier=unkernel: unkernel-oci
pub(crate) use runsc::unserved as runsc_unserved; // T-2007

// TODO/cli.md T-1706: the reason of a SIGXFSZ death.
mod exit_note;

#[cfg(test)]
mod caps_tests; // PodUtils/podvm#751 ask 3
#[cfg(test)]
mod flag_file_tests; // TODO/cli.md T-2250 (QA-B43-05)
#[cfg(test)]
mod messages_tests;
#[cfg(test)]
mod profile_tests;
#[cfg(test)]
mod timeout_tests;

// TODO/enter.md T-2017: the flags of the init route.
#[cfg(test)]
mod entry_tests; // TODO/machine.md T-1993, T-2123
#[cfg(test)]
mod flags_tests; // TODO/cli.md T-2292
#[cfg(test)]
mod init_route_tests;
#[cfg(test)]
mod short_h_tests; // TODO/cli.md T-2070
#[cfg(test)]
mod tests;
#[cfg(test)]
mod tier_options_tests; // TODO/gate.md T-1854
