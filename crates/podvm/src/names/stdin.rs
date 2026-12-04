//! TODO/cli.md T-2180 (QA-B42-07) and T-2070 (OR-B38-13): with no `-i`,
//! docker attaches no stdin. The payload reads the end of input at once,
//! from `/dev/null`, and the caller's stdin stays unread for its next
//! reader: the `while read` loop of a script that calls `podvm run`.
//!
//! [`detach`] gives descriptor 0 of podvm `/dev/null` before each tier and
//! each rung, so that no path of the payload reads the caller's stdin. The
//! parse of `run` and `exec` read each `--env-file` before; `run -d` and
//! `--podvm-sealed` (a bundle on stdin) keep stdin, and the caller says so
//! with `keep`. With
//! `-t` and a terminal on descriptor 0, the descriptor stays: podvm reads
//! the window size there, and each relay of a pty takes no input with no
//! `-i` (`run/pty.rs`, `initns/pty.rs`, `machine/guest/tty.rs`).

use std::io::IsTerminal;
use std::os::fd::AsRawFd;

/// The rule, over its three facts: true where podvm gives descriptor 0
/// the end of input. `-i` keeps the caller's stdin; `-t` with a terminal
/// keeps the terminal, whose relay takes no input with no `-i`.
pub fn detaches(interactive: bool, tty: bool, stdin_is_terminal: bool) -> bool {
    !interactive && !(tty && stdin_is_terminal)
}

/// TODO/cli.md T-2070 (OR-B38-13, decision C35): `-i` with `-t` needs a
/// terminal on stdin, as docker's. A pipe or a file there is refused
/// before any pull or start; `-t` with no `-i` and `-i` with no `-t` run.
pub fn refuses(interactive: bool, tty: bool, stdin_is_terminal: bool) -> bool {
    interactive && tty && !stdin_is_terminal
}

/// The line of [`refuses`]: docker's words after podvm's prefix.
pub fn not_a_tty_line(verb: &str) -> String {
    format!(
        "podvm {verb}: the input device is not a TTY: -i with -t needs a terminal on \
         stdin; give -i with no -t to pipe input (TODO/cli.md T-2070)"
    )
}

/// Apply [`refuses`] to this process: one line and docker's exit 1.
pub fn need_terminal(verb: &str, interactive: bool, tty: bool) -> Result<(), i32> {
    if refuses(interactive, tty, std::io::stdin().is_terminal()) {
        eprintln!("{}", not_a_tty_line(verb));
        return Err(podvm_image::error::EXIT_CLI_ERROR);
    }
    Ok(())
}

/// Apply [`detaches`] to this process, unless the caller must `keep`
/// stdin. A failure prints one line and gives 125.
pub fn detach(verb: &str, keep: bool, interactive: bool, tty: bool) -> Result<(), i32> {
    if keep || !detaches(interactive, tty, std::io::stdin().is_terminal()) {
        return Ok(());
    }
    end_of_input(verb).map_err(|line| {
        eprintln!("{line}");
        podvm_image::error::EXIT_RUNTIME_ERROR
    })
}

/// Give descriptor 0 the end of input; `Err` holds the line of a failure.
fn end_of_input(verb: &str) -> Result<(), String> {
    // `/dev/null` first, as docker gives it. A tree with no usable
    // `/dev/null` gets a pipe with no writer: its read gives the end of
    // input too.
    let null = std::fs::File::open("/dev/null");
    let end = match null {
        Ok(f) => std::os::fd::OwnedFd::from(f),
        Err(null_err) => match std::io::pipe() {
            Ok((r, w)) => {
                drop(w);
                std::os::fd::OwnedFd::from(r)
            }
            Err(pipe_err) => {
                return Err(format!(
                    "podvm {verb}: with no -i the payload gets no stdin, and podvm could not \
                     give it the end of input: /dev/null: {null_err}; a pipe: {pipe_err} \
                     (TODO/cli.md T-2180)"
                ));
            }
        },
    };
    unsafe extern "C" {
        fn dup2(old: i32, new: i32) -> i32;
    }
    // SAFETY: dup2 on a descriptor that this frame owns; descriptor 0
    // then names the same file, and the owned one closes at the drop.
    if unsafe { dup2(end.as_raw_fd(), 0) } < 0 {
        return Err(format!(
            "podvm {verb}: with no -i the payload gets no stdin, and podvm could not replace \
             its descriptor 0: {} (TODO/cli.md T-2180)",
            std::io::Error::last_os_error()
        ));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    /// TODO/cli.md T-2070 (C35): one rule over (`-i`, `-t`, a terminal on
    /// stdin): only `-i` with `-t` and no terminal refuses.
    #[test]
    fn only_i_with_t_and_no_terminal_refuses() {
        for (i, t, term, refuses) in [
            (false, false, false, false),
            (false, false, true, false),
            (false, true, false, false),
            (false, true, true, false),
            (true, false, false, false),
            (true, false, true, false),
            (true, true, false, true),
            (true, true, true, false),
        ] {
            assert_eq!(
                super::refuses(i, t, term),
                refuses,
                "-i {i} -t {t} terminal {term}"
            );
        }
        let line = super::not_a_tty_line("exec");
        assert!(
            line.starts_with("podvm exec: the input device is not a TTY"),
            "{line}"
        );
        assert_eq!(line.lines().count(), 1, "{line}");
    }

    /// One rule over (`-i`, `-t`, a terminal on stdin): only `-i` keeps a
    /// stdin that is no terminal, and `-t` keeps a terminal.
    #[test]
    fn only_i_or_a_terminal_of_t_keeps_descriptor_0() {
        for (i, t, term, detaches) in [
            (false, false, false, true),
            (false, false, true, true),
            (false, true, false, true),
            (false, true, true, false),
            (true, false, false, false),
            (true, false, true, false),
            (true, true, false, false),
            (true, true, true, false),
        ] {
            assert_eq!(
                super::detaches(i, t, term),
                detaches,
                "-i {i} -t {t} terminal {term}"
            );
        }
    }
}
