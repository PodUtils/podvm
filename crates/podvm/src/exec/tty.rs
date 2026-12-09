//! `exec -t`: a pty for the command, as `run -t` gives one
//! (TODO/cli.md T-2043, OQ-04 of the sixth outside pass).
//!
//! Before, `exec` parsed `-t` and opened no pty: `exec -t NAME tty` printed
//! `not a tty`. Now each rung of `exec` that `run -t` serves (the chroot,
//! the namespace rung and its join, the userland families) gets the slave
//! of a host pty as its descriptors 0, 1 and 2, through the relay of
//! `run -t` ([`crate::run::pty`]). A Linux guest of the machine tier opens
//! a pty of its own for the command (`machine::guest::exec`). Where no pty
//! can serve, `exec -t` refuses by name ([`refusal`]): `/dev/ptmx` is
//! unusable, or the target is a Windows guest or an instance of the incus
//! tier, whose exec channel carries no terminal.

use std::io::Write;
use std::os::fd::OwnedFd;

use crate::run::pty::{Pty, Relay};

/// Where `exec -t` gives a pty, and where it refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Target {
    /// A container or an image of the store, entered on this host.
    Host,
    /// A detached Linux guest of the machine tier: the guest opens the pty
    /// (the host's `/dev/ptmx` does not count).
    Machine,
    /// A Windows guest of the machine tier: its QEMU Guest Agent carries
    /// stdout and stderr, not a terminal.
    Windows,
    /// An instance of the incus tier: its job carries no terminal.
    Incus,
}

/// The refusal of `exec -t`, or `None` where a pty serves. `ptmx` is the
/// shared predicate of the probe (`podvm_probe::probes::ptmx_usable`).
pub(crate) fn refusal(target: Target, ptmx: bool) -> Option<&'static str> {
    match target {
        Target::Host if ptmx => None,
        Target::Host => Some(super::TTY_REFUSAL),
        Target::Machine => None,
        Target::Windows => Some(
            "podvm exec: -t: the guest agent of a Windows guest of the machine tier \
             carries no terminal, so podvm refuses rather than running the command \
             without one (TODO/cli.md T-2043)",
        ),
        Target::Incus => Some(
            "podvm exec: -t: an instance of the incus tier gets no terminal from podvm, \
             so podvm refuses rather than running the command without one \
             (TODO/cli.md T-2043)",
        ),
    }
}

/// `exec` into a detached guest of the machine tier (T-1750): a Linux
/// guest opens a pty of its own for `-t` and takes stdin for `-i`; a
/// Windows guest carries no terminal (T-2043).
pub(super) fn machine(r: &podvm_windows::machines::Record, o: &super::Opts) -> i32 {
    let target = if r.flavor == "linux" {
        Target::Machine
    } else {
        Target::Windows
    };
    if let Some(text) = o.tty.then(|| refusal(target, true)).flatten() {
        eprintln!("{text}");
        return podvm_enter::EXIT_RUNTIME_ERROR;
    }
    // TODO/cli.md T-2261: the agent of a Windows guest runs each command
    // as its own user, so a --user is refused by name, not dropped with no
    // word. A Linux guest runs it as `-u`, else as the user of the run
    // (TODO/enter.md T-2302).
    if let Some(user) = o.user.as_deref().filter(|_| target == Target::Windows) {
        eprintln!(
            "podvm exec: --user {user}: a Windows guest of the machine tier runs the command \
             as the user of its agent, and does not take --user"
        );
        return podvm_enter::EXIT_RUNTIME_ERROR;
    }
    let mode = crate::machine::guest::exec::Mode {
        tty: o.tty,
        stdin: o.interactive,
        size: o.tty.then(crate::machine::guest::tty::size).flatten(),
    };
    let workdir = o.workdir.as_deref();
    let argv = (&o.command[..], o.user.as_deref());
    crate::machine::guest::exec::exec_machine(r, argv, &o.env, workdir, mode)
}

/// An open pty of one `exec -t`, before the entry.
pub(crate) struct Term {
    pty: Pty,
    slaves: [OwnedFd; 3],
}

/// Open the pty of `exec -t` where `want`; `Ok(None)` without `-t`. A
/// refusal or a pty that does not open prints one line and gives the
/// exit code.
/// `joined` is the payload of a running container that the command joins:
/// the pty is then one of its `/dev/pts`, else one of the host's, where the
/// name of the slave does not resolve in the container but the terminal
/// works.
pub(crate) fn open(
    want: bool,
    ptmx: bool,
    joined: Option<i64>,
    err: &mut dyn Write,
) -> Result<Option<Term>, i32> {
    if !want {
        return Ok(None);
    }
    if let Some(text) = refusal(Target::Host, ptmx) {
        writeln!(err, "{text}").unwrap_or(());
        return Err(podvm_enter::EXIT_RUNTIME_ERROR);
    }
    let inner = joined.and_then(|p| inner_pty(p, err));
    match inner
        .map_or_else(Pty::open, Ok)
        .and_then(|pty| Ok((pty.slaves()?, pty)))
    {
        Ok((slaves, pty)) => Ok(Some(Term { pty, slaves })),
        Err(e) => {
            writeln!(
                err,
                "podvm exec: -t: podvm could not open a pty: {e} (TODO/cli.md T-2043)"
            )
            .unwrap_or(());
            Err(podvm_enter::EXIT_RUNTIME_ERROR)
        }
    }
}

/// TODO/gate.md T-2299: a pty of the devpts of the run `p` (the process
/// whose PID namespace this process joined), or `None` with one line that
/// says why. The init of a run in a user namespace (root in an Incus
/// container, where the mount of the run belongs to the payload's user
/// namespace) is not dumpable, and this process, which joined that user
/// namespace, has no `CAP_SYS_PTRACE` over the init: its `/proc/PID/root`
/// answers EACCES. A process of the payload is dumpable, so the open
/// goes on with each descendant of the init, in order. Before, the error
/// was dropped and the command got a pty of the host's devpts, whose slave
/// has no name in the run: `tty` printed "not a tty".
fn inner_pty(p: i64, err: &mut dyn Write) -> Option<Pty> {
    let at = |pid: i64| Pty::open_in(&format!("/proc/{pid}/root/dev"));
    let first = match at(p) {
        Ok(pty) => return Some(pty),
        Err(e) => e,
    };
    let kids = podvm_supervise::tree::descendants(std::path::Path::new("/proc"), p);
    if let Some(pty) = kids.into_iter().flatten().find_map(|k| at(k).ok()) {
        return Some(pty);
    }
    writeln!(
        err,
        "podvm exec: -t: a pty of the devpts of the run did not open ({first}): the command \
         gets a terminal of the host's devpts, so `tty` and `ttyname` fail in it \
         (TODO/gate.md T-2299)"
    )
    .unwrap_or(());
    None
}

impl Term {
    /// The slave as the command's 0, 1 and 2, for `Fds::pass`.
    pub(crate) fn pass(&self) -> [(i64, i64); 3] {
        let fd = |i: usize| crate::run::pty::raw(&self.slaves[i]);
        [(0, fd(0)), (1, fd(1)), (2, fd(2))]
    }

    /// Start the relay of `run -t`; stdin goes to the pty only with `-i`.
    pub(crate) fn start(self, stdin: bool) -> Running {
        Running {
            relay: self.pty.relay(stdin),
            slaves: self.slaves,
        }
    }
}

/// The relay of a running `exec -t`.
pub(crate) struct Running {
    relay: std::io::Result<Relay>,
    slaves: [OwnedFd; 3],
}

impl Running {
    /// After the command exited: close the slaves and drain the output.
    pub(crate) fn finish(self, err: &mut dyn Write) {
        drop(self.slaves);
        match self.relay {
            Ok(r) => r.finish(),
            Err(e) => {
                writeln!(err, "podvm exec: -t: the relay of the pty: {e}").unwrap_or(());
            }
        }
    }
}

/// The descriptor of the command that is its controlling terminal
/// (`Fds::ctty`): the slave of `term` with `-i` (`stdin`), as `run -it`
/// gives it (TODO/cli.md T-2171).
pub(crate) fn ctty(term: Option<&Term>, stdin: bool) -> Option<i64> {
    crate::run::pty::session::ctty(term.is_some() && stdin, false)
}

/// Start the relay where a pty is open; the target of the interrupt key
/// is set at the spawn ([`on_spawn`]).
pub(crate) fn start(term: Option<Term>, stdin: bool) -> Option<Running> {
    term.map(|t| t.start(stdin))
}

/// The hook of the spawn: the interrupt key of the pty goes to `pid`.
pub(crate) fn on_spawn(pid: i64) {
    crate::run::pty::set_payload(pid);
}

/// TODO/cli.md T-2052: the interrupt key reads the processes of the
/// payload in the `/proc` of the run where this process joined its PID
/// namespace (T-1910): its own `/proc` names the pids of the host, and the
/// pid of the payload is a pid of the run. That `/proc` is mounted in the
/// mount namespace of the run only, so the path of the root of the store
/// shows an empty directory: the key reads it through the root of the
/// payload of the run (`userns::joined_root`).
/// ⚠ Not a test of `self` in each procfs: `self` of a procfs of a PID
/// namespace that does not hold the reader is `ENOENT`.
pub(crate) fn proc_of() {
    if let Some(root) = crate::userns::joined_root() {
        crate::run::pty::set_proc(root.join("proc"));
    }
}

/// Finish the relay where one runs.
pub(crate) fn finish(running: Option<Running>, err: &mut dyn Write) {
    if let Some(r) = running {
        r.finish(err);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// T-2043: one rule for each target: a pty on the host where
    /// /dev/ptmx serves, a refusal by name in each other case, and never
    /// a run with no terminal.
    #[test]
    fn exec_t_gives_a_pty_or_refuses_by_name() {
        let cases = [
            (Target::Host, true, None),
            (Target::Host, false, Some("/dev/ptmx is not usable")),
            (Target::Machine, true, None),
            (Target::Machine, false, None),
            (Target::Windows, true, Some("Windows guest")),
            (Target::Windows, false, Some("Windows guest")),
            (Target::Incus, true, Some("incus tier")),
            (Target::Incus, false, Some("incus tier")),
        ];
        for (target, ptmx, want) in cases {
            let got = refusal(target, ptmx);
            match want {
                None => assert_eq!(got, None, "{target:?} ptmx={ptmx}"),
                Some(w) => {
                    let text = got.unwrap_or_else(|| panic!("{target:?} ptmx={ptmx}: no refusal"));
                    assert!(text.contains(w), "{target:?}: {text}");
                    assert!(text.starts_with("podvm exec: "), "{text}");
                }
            }
        }
        let mut err = Vec::new();
        assert_eq!(
            open(true, false, None, &mut err).err(),
            Some(podvm_enter::EXIT_RUNTIME_ERROR)
        );
        assert!(String::from_utf8_lossy(&err).contains("/dev/ptmx"));
        assert!(matches!(
            open(false, false, None, &mut Vec::new()),
            Ok(None)
        ));
    }

    /// TODO/cli.md T-2292 (PodUtils/podvm#805): the help of `exec -t`
    /// names each target that [`refusal`] refuses after "REFUSED BY NAME",
    /// and each target that it serves before it; the row of `exec` in the
    /// parity table names the entry into a guest, as the help does.
    #[test]
    fn the_help_of_exec_t_agrees_with_its_refusals() {
        let usage = crate::exec::EXEC_USAGE;
        let block = usage.split("-t, --tty").nth(1);
        let block = block.and_then(|t| t.split("\n  --").next()).unwrap();
        let block = block.split_whitespace().collect::<Vec<_>>().join(" ");
        let (served, refused) = block.split_once("REFUSED BY NAME").unwrap();
        for (target, word) in [
            (Target::Machine, "Linux guest"),
            (Target::Windows, "Windows guest"),
            (Target::Incus, "incus tier"),
        ] {
            let no = refusal(target, true).is_some();
            assert_eq!(refused.contains(word), no, "{target:?}: {block}");
            assert_eq!(served.contains(word), !no, "{target:?}: {block}");
        }
        let row = crate::parity::TABLE
            .iter()
            .find(|r| r.verb == "exec" && r.flag.is_none());
        let note = row.unwrap().note;
        for w in ["--podvm-tier=machine", "--podvm-tier=incus", "T-1750"] {
            assert!(note.contains(w) && usage.contains(w), "{w}: {note}");
        }
    }

    /// T-2299: a run whose devpts does not open (no such process) gives
    /// one line that names the cause and the effect, not a silent pty of
    /// the host.
    #[test]
    fn a_devpts_of_the_run_that_does_not_open_gives_one_line() {
        let mut err = Vec::new();
        assert!(inner_pty(i64::from(i32::MAX), &mut err).is_none());
        let text = String::from_utf8_lossy(&err);
        assert_eq!(text.lines().count(), 1, "{text}");
        assert!(
            text.starts_with("podvm exec: -t: a pty of the devpts of the run did not open"),
            "{text}"
        );
        assert!(text.contains("`tty`"), "{text}");
    }
}
