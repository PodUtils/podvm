//! docker's umask of a payload (TODO/cli.md T-2180, QA-B42-09).

/// The umask of each `Plan` of podvm (`Plan::umask`, podcrates `v0.89.0`,
/// TODO/deps.md T-2236): the child of pod-enter sets it
/// after the setup of the tree and before its `execve`. podvm also sets it
/// in its own process for the tiers that enter with no `Plan`
/// (`names::umask` of the crate `podvm`).
pub const PAYLOAD: u32 = 0o022;
