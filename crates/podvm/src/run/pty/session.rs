//! The session of the pty of `-it` (TODO/cli.md T-2070, OR-B38-17 and
//! OR-B40-13; T-2171).
//!
//! Docker makes the pty the controlling terminal of the payload: the
//! payload starts a new session, leads it and its process group, and its
//! foreground group is its own. podvm asks `pod-enter` for the same
//! (`Fds::ctty`, podcrates `v0.88.0`, T-927, COORD-188): the payload calls
//! `setsid` and takes the slave, its descriptor 0, with `TIOCSCTTY` before
//! its exec, after the split of a PID namespace. So the session is the
//! payload's on each rung that goes through `pod-enter` (the chroot, the
//! namespace rung of root and of a user, a join of a run, the userland
//! families), also in a PID namespace that holds no process of podvm.
//!
//! podvm does not make the slave its own controlling terminal: the kernel
//! then refuses the `TIOCSCTTY` of the payload (`EPERM`). podvm stays in
//! the session of the caller. Before (2026-11-27 to 2026-12-03) podvm made
//! a session of its own for the pty and forked first in `main` where it
//! led its process group. On the namespace rung of root the payload then
//! got no terminal, as its first group was podvm's, which it could not
//! name ("Cannot set tty process group (No such process)").
//!
//! ⚠ Only with `-i`. With `-t` and no `-i` the caller's terminal stays
//! cooked, and its interrupt key is a SIGINT of the caller's foreground
//! group, which holds podvm and the payload (OR-03 of the outside pass of
//! 2026-11-18). A payload in a session of its own would not get it: the
//! waiter of `pod-enter` forwards no SIGINT or SIGQUIT of a terminal
//! (`pod_hostprobe::sys::proxied_forwards`), as the terminal sends it to
//! the group of the payload too. So the slave there is the controlling
//! terminal of no process (`isatty`, `ttyname` and the line discipline
//! work), until `pod-enter` can give that key to the session of the
//! payload (a COORD draft of T-2171).

/// The descriptor of the payload that is its controlling terminal
/// (`Fds::ctty`): 0, the slave, with `-i` (`stdin`). `None` with `-t` and
/// no `-i` (the module), and where the slave only carries the bytes of an
/// init of the image that gives its command a pty of its own
/// (`carry_only`, TODO/enter.md T-2002).
pub fn ctty(stdin: bool, carry_only: bool) -> Option<i64> {
    (stdin && !carry_only).then_some(0)
}

#[cfg(test)]
mod tests {
    use super::ctty;

    /// One rule: the slave is the controlling terminal of the payload with
    /// `-i`, and not where the slave only carries bytes.
    #[test]
    fn the_payload_takes_the_slave_with_i_alone() {
        let cases = [
            (true, false, Some(0)),
            (false, false, None),
            (true, true, None),
            (false, true, None),
        ];
        for (stdin, carry_only, want) in cases {
            assert_eq!(
                ctty(stdin, carry_only),
                want,
                "-i {stdin}, carry {carry_only}"
            );
        }
    }
}
