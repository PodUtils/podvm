//! The names that a user does not set: [`INTERNAL`] and [`DEV`] of
//! `environ.rs` (TODO/gate.md T-1674: each source file has at most 500
//! lines).

/// The variables that podvm sets or reads for its own processes: the hand-off
/// between the entry, the supervisor, the interposer and the payload. A user
/// does not set them, and a value of a user can break a run.
#[cfg_attr(not(test), allow(dead_code))] // read by the unit test only
pub const INTERNAL: &[&str] = &[
    "PODVM_ACTIVE_MODE",
    "PODVM_BINDS",
    "PODVM_BINDS_BASE",
    "PODVM_DEVICE_FDS",
    "PODVM_DEVICE_SPEC",
    "PODVM_DISPATCH_BROKER",
    "PODVM_DISPATCH_EMU",
    "PODVM_DISPATCH_EXE",
    "PODVM_DISPATCH_ROOT",
    "PODVM_DISPATCH_SELF",
    "PODVM_DISPATCH_TIER",
    "PODVM_EXEC_HOST",
    "PODVM_GUEST_EXE",
    "PODVM_GUEST_EXE_FORCE",
    "PODVM_HOSTNAME",
    "PODVM_IDENTITY",
    "PODVM_IDENTITY_SAID",
    "PODVM_INIT",
    "PODVM_INIT_DISCARD",
    "PODVM_INIT_LOG",
    "PODVM_INIT_TTY",
    "PODVM_LIB_PATH",
    "PODVM_MACHINE_KEEPER",
    "PODVM_MAPS",
    "PODVM_MEMO_FD",
    "PODVM_MEMO_ID",
    "PODVM_MEMO_PATH",
    "PODVM_RO",
    // `--read-only` as a mount of the namespace rung (TODO/cli.md T-2108).
    "PODVM_RO_ROOT",
    // The subordinate id range of host root in a record (TODO/probe.md T-2286).
    "PODVM_ROOT_RANGE",
    "PODVM_SANDPROBE_HOST",
    // `--tmpfs GUEST:size=N` in the record (TODO/machine.md T-1968).
    "PODVM_TMPFS",
    "PODVM_USERNS_IDS",
    "PODVM_USERNS_JOIN",
    // A record of a payload that only the range drops to (TODO/cli.md T-2316).
    "PODVM_USER_RANGE",
    // `--podvm-volume-base` for the handler and the interposer (T-1972).
    "PODVM_VOLUME_BASE",
    // The write table of `--podvm-confine` (TODO/enter.md T-1985).
    "PODVM_WRITE_HOST",
];

/// The variables of tests, measures, builds and developer tools. No run of a
/// released binary reads them for a user.
#[cfg_attr(not(test), allow(dead_code))] // read by the unit test only
pub const DEV: &[&str] = &[
    "PODVM_154_CURL_TIMEOUT",
    "PODVM_154_TIMEOUT",
    "PODVM_ARTIFACTS",
    "PODVM_BIN",
    "PODVM_BLESS",
    "PODVM_BUILD_COMMIT",
    "PODVM_BUILD_CRT_STATIC",
    "PODVM_BUILD_RUSTC",
    "PODVM_BUILD_TARGET",
    "PODVM_CHECK_STEP_TIMEOUT",
    "PODVM_DEV_LOG",
    "PODVM_DEV_ROOT",
    "PODVM_DEV_TARGET",
    "PODVM_DEV_WAIT",
    "PODVM_DL_STUB",
    "PODVM_INTERPOSE_GNU",
    "PODVM_INTERPOSE_GNU234",
    "PODVM_INTERPOSE_GNU234_SIZE",
    "PODVM_INTERPOSE_GNU_MACHINE",
    "PODVM_INTERPOSE_GNU_SIZE",
    "PODVM_INTERPOSE_MUSL",
    "PODVM_INTERPOSE_MUSL_MACHINE",
    "PODVM_INTERPOSE_MUSL_SIZE",
    "PODVM_LICENSES",
    "PODVM_PLANT_TRANSCRIPT",
    "PODVM_PROBE_ALT",
    "PODVM_PROVE_RUNS",
    // TODO/machine.md T-2112: the gated boot test of the pvm tier.
    "PODVM_PVM_BUSYBOX",
    "PODVM_PVM_IT",
    "PODVM_PVM_PODVM",
    "PODVM_SWEEP",
    "PODVM_T0215_CAPTURE",
    "PODVM_T1756",
    "PODVM_T2320_CHILD",
    "PODVM_TARGET",
    "PODVM_TEST_MODLOOP",
    "PODVM_WORKLOAD_MIRROR",
];
