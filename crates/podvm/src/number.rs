//! The table of the numbers that podvm's flags and variables take
//! (TODO/gate.md T-1947, the owner's ruling "Quality first"; PodUtils/podvm#493,
//! #506).
//!
//! The parser, the edges and the one refusal line are `number` of
//! `pod-core` (COORD-270, PodUtils/podvm#698; T-2200 took it). This module
//! keeps podvm's own rules, the size of a key of a profile, and the two
//! wrappers that add the lead `podvm VERB:` and the exit of a flag error.
//! [`RULES`] is the table that the test of this module walks: each rule, a
//! value below, at each edge, above, overflowing and not a number, through
//! the production parser of each verb that takes the flag.

use pod_core::number::value;
pub(crate) use pod_core::number::{check, parse, Kind, Rule, I64_MAX, SECONDS_MAX, SIZE};
#[cfg(test)]
pub(crate) use pod_core::number::{show, Edge};

/// The kernel's `PID_MAX_LIMIT`: `pids.max` refuses a limit above it.
pub(crate) const PIDS_MAX: u64 = 4_194_304;

const fn rule(flag: &'static str, what: &'static str, kind: Kind, lo: u64, hi: u64) -> Rule {
    Rule::new(flag, what, kind, lo, hi)
}

/// `run --timeout`: the seconds of the wall bound (TODO/cli.md T-1655).
pub(crate) static TIMEOUT: Rule = rule("--timeout", "whole seconds", Kind::Whole, 1, SECONDS_MAX);
/// `stop -t`: the grace in seconds; 0 kills at once, as `docker stop -t 0`.
pub(crate) static STOP_GRACE: Rule = rule("-t", "whole seconds", Kind::Whole, 0, SECONDS_MAX);
/// `--podvm-timeout` of `machine ssh` and `windows`.
pub(crate) static PODVM_TIMEOUT: Rule = rule(
    "--podvm-timeout",
    "whole seconds",
    Kind::Whole,
    1,
    SECONDS_MAX,
);
pub(crate) static PODVM_CPUS: Rule = rule("--podvm-cpus", "a whole number", Kind::Whole, 1, 64);
/// TODO/cli.md T-2100 (OR-B41-15): 256 MiB is the least memory that a
/// measured guest booted with (T-1849: `MemTotal` of 256M); 64 MiB ended
/// the guest before the payload, and 128 MiB is not measured.
pub(crate) static PODVM_MEM: Rule =
    rule("--podvm-mem", SIZE, Kind::Bytes, 256 << 20, I64_MAX).needs("the machine tier");
pub(crate) static PIDS_LIMIT: Rule = rule(
    "--pids-limit",
    "a count of processes",
    Kind::Whole,
    1,
    PIDS_MAX,
);
pub(crate) static CPUS: Rule = rule("--cpus", "a number of CPUs", Kind::Milli, 10, 1_024_000);
/// 6 MiB, as docker holds it.
pub(crate) static MEMORY: Rule = rule("--memory", SIZE, Kind::Bytes, 6 << 20, I64_MAX);
pub(crate) static STORAGE_SIZE: Rule =
    rule("--storage-opt size", SIZE, Kind::Bytes, 64 << 20, I64_MAX);
/// `disk create --size` (TODO/machine.md T-2110): the sizes of an ext4
/// disk of `pod_guest::ext4`.
pub(crate) static DISK_SIZE: Rule = rule(
    "--size",
    SIZE,
    Kind::Bytes,
    pod_guest::ext4::MIN_BYTES,
    pod_guest::ext4::MAX_BYTES,
);
/// 0 is docker's "no limit".
pub(crate) static TMPFS_SIZE: Rule = rule("--tmpfs size", SIZE, Kind::Bytes, 0, I64_MAX);
pub(crate) static PORTS: Rule = rule("--ports", "a port", Kind::Whole, 1, 65535);
pub(crate) static PUBLISH: Rule = rule("-p port", "a port", Kind::Whole, 1, 65535);
pub(crate) static CHANNEL_PORT: Rule =
    rule("--podvm-channel port", "a port", Kind::Whole, 1, 65535);
/// TODO/net.md T-2198: the first line of the port socket of a box. A line
/// of a socket, not a flag: `machine::guest::link`'s table tests it.
pub(crate) static LINK_PORT: Rule = rule(
    "the line of .PodLink.PortSocket",
    "a port",
    Kind::Whole,
    1,
    65535,
);
pub(crate) static ALLOW_CONNECT: Rule = rule("--allow-connect", "a port", Kind::Whole, 1, 65535);
/// The number of a signal (`kill -s 9`); a name is another spelling.
pub(crate) static SIGNAL: Rule = rule("--signal", "a signal number", Kind::Whole, 1, 64);
pub(crate) static TAIL: Rule = rule(
    "--tail",
    "a non-negative line count",
    Kind::Whole,
    0,
    u64::MAX,
);
pub(crate) static LIMIT_BYTES: Rule =
    rule("--limit-bytes", "a byte count", Kind::Whole, 1, I64_MAX);
pub(crate) static MAX_BYTES: Rule = rule("--max-bytes", "a byte count", Kind::Whole, 1, I64_MAX);
pub(crate) static CYCLES: Rule = rule("--cycles", "a whole number", Kind::Whole, 1, 1000);
pub(crate) static KILL_AFTER: Rule = rule(
    "--kill-after",
    "a whole number",
    Kind::Whole,
    1,
    365 * 24 * 3600,
);
pub(crate) static RESTART_AFTER: Rule = rule(
    "--restart-kernel-after",
    "a whole number",
    Kind::Whole,
    1,
    u32::MAX as u64,
);
pub(crate) static BOOT_TIMEOUT: Rule = rule(
    "PODVM_INIT_BOOT_TIMEOUT",
    "a number of seconds",
    Kind::Whole,
    1,
    3600,
);
pub(crate) static INSTALL_MEM: Rule =
    rule("PODVM_WINDOWS_INSTALL_MEM", SIZE, Kind::Bytes, 1, I64_MAX);
pub(crate) static INSTALL_CPUS: Rule = rule(
    "PODVM_WINDOWS_INSTALL_CPUS",
    "a whole number",
    Kind::Whole,
    1,
    64,
);
pub(crate) static INSTALL_DEADLINE: Rule = rule(
    "PODVM_WINDOWS_INSTALL_DEADLINE",
    "whole seconds",
    Kind::Whole,
    1,
    SECONDS_MAX,
);
/// TODO/machine.md T-2265: the seconds with no growth of the root disk
/// that end an install in a phase that writes.
pub(crate) static INSTALL_STALL: Rule = rule(
    "PODVM_WINDOWS_INSTALL_STALL",
    "whole seconds",
    Kind::Whole,
    1,
    SECONDS_MAX,
);
/// TODO/machine.md T-2262: the seconds after the start of the root disk in
/// which the agent of a run must give a sign; 0 turns the watch off.
pub(crate) static RUN_SILENCE: Rule = rule(
    "PODVM_WINDOWS_RUN_SILENCE",
    "whole seconds",
    Kind::Whole,
    0,
    SECONDS_MAX,
);
/// TODO/machine.md T-2262: the boots after the first of a run whose agent
/// gave no sign; 0 turns the second boot off.
pub(crate) static RUN_RETRY: Rule = rule(
    "PODVM_WINDOWS_RUN_RETRY",
    "a count of boots",
    Kind::Whole,
    0,
    podvm_windows::silence::RETRIES as u64,
);

/// Each rule. The test (`number::tests`) walks it; a number with no row here has no bounded
/// parser, and the test of the production parsers names it.
#[cfg(test)]
pub(crate) static RULES: &[&Rule] = &[
    &TIMEOUT,
    &STOP_GRACE,
    &PODVM_TIMEOUT,
    &PODVM_CPUS,
    &PODVM_MEM,
    &PIDS_LIMIT,
    &CPUS,
    &MEMORY,
    &STORAGE_SIZE,
    &DISK_SIZE,
    &TMPFS_SIZE,
    &PORTS,
    &PUBLISH,
    &CHANNEL_PORT,
    &ALLOW_CONNECT,
    &SIGNAL,
    &TAIL,
    &LIMIT_BYTES,
    &MAX_BYTES,
    &CYCLES,
    &KILL_AFTER,
    &RESTART_AFTER,
    &BOOT_TIMEOUT,
    &INSTALL_MEM,
    &INSTALL_CPUS,
    &INSTALL_DEADLINE,
    &INSTALL_STALL,
    &RUN_SILENCE,
    &RUN_RETRY,
];

/// A size of a key of a profile (`limits.file_max`, `limits.memory`): the
/// spelling of [`Kind::Bytes`], from 1 to [`I64_MAX`]. A flag that the key
/// becomes checks its own rule (`--podvm-mem`: [`PODVM_MEM`]).
pub(crate) fn size(raw: &str) -> Option<u64> {
    value(Kind::Bytes, raw)
        .ok()
        .filter(|n| (1..=I64_MAX).contains(n))
}

/// [`check`] for a flag error: the line goes to stderr as
/// `podvm VERB: LINE`, and the error is the flag-error exit.
pub(crate) fn flag(verb: &str, rule: &Rule, raw: &str) -> Result<u64, i32> {
    check(rule, raw).map_err(|text| {
        eprintln!("podvm {verb}: {text}");
        podvm_image::error::EXIT_FLAG_ERROR
    })
}

/// The value of the variable that `rule` names: `None` where it is not set,
/// a flag error with the line where it is set to a value out of the rule.
pub(crate) fn env(verb: &str, rule: &Rule) -> Result<Option<u64>, i32> {
    from_env(verb, rule, std::env::var_os(rule.flag).as_deref())
}

/// [`env`] for the value `v` of the variable.
pub(crate) fn from_env(
    verb: &str,
    rule: &Rule,
    v: Option<&std::ffi::OsStr>,
) -> Result<Option<u64>, i32> {
    match v {
        None => Ok(None),
        Some(v) => flag(verb, rule, &v.to_string_lossy()).map(Some),
    }
}

#[cfg(test)]
mod tests;
