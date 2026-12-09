//! TODO/cli.md T-2292 (PodUtils/podvm#805): the help of `run` and `create`,
//! made from the table of the flags ([`crate::parity::flags`]).
//!
//! `run --help` gives one line of each flag, at most 80 columns, with the
//! tiers that take it; `run --help --long` (and `podvm help run --long`, and
//! the manual) gives the whole text of each flag; `run --help --podvm-tier T`
//! lists only the flags that T takes.

use crate::parity::flags::{self, Flag, Support, TIERS};
use podvm_image::error::EXIT_FLAG_ERROR;

/// The width of each line of the help.
pub const WIDTH: usize = 80;
/// The column of the text of a flag in the long help.
const TEXT_AT: usize = 19;
/// The column of the summary of a flag in the short help.
const SUMMARY_AT: usize = 24;

const LEGEND: &str = "  A line gives a flag, what it does, and the tiers that take it: the rungs
  that the ladder selects (namespace, chroot, userland; [rungs] is the
  three), and syscall, machine, runsc, incus and unkernel of --podvm-tier.
  [all] is each one, [none] is no one. Each other tier refuses the flag by
  name (exit 125).
  `--help --long` gives the whole text of each flag, `--help --podvm-tier T`
  the flags of T, and `podvm system info --format '{{json .Flags}}'` the
  tiers of each flag as data.
";

const NOTES: &str = "
  refused: podvm run enters a CHROOT, not a container: the payload shares
    the process table, network, IPC and mount namespaces of this machine.
    --verbose prints a banner that names what the rung does not give.
  note: The payload owns stdout; podvm writes each word to stderr, so
    `podvm run IMAGE cmd | consumer` gives the consumer the payload's bytes.
  note: The exit code is the payload's, 128+N for signal N. 125 is podvm
    failing to run the command, 126 a command that it cannot invoke, 127
    a command that it cannot find, as docker's.
";

const UID0_NOTE: &str = "  note: On a host that refuses the namespace rung at pivot_root (for
    example under Docker's default seccomp profile), a payload of uid 0
    exits 125 with `a payload of uid 0 needs the pivot and the lock of the
    namespace rung ... it does not run on the chroot rung`. podvm refuses
    by design: a uid 0 payload on a plain chroot can leave the tree. Run
    the payload as a user with --user 1000, or use --podvm-tier=machine
    (TODO/enter.md T-2105, T-2106; limits.md).
";

/// The index in [`TIERS`] of a tier name: a column, or `pvm` (the machine
/// tier) and `emulate` (the userland rung under qemu-user).
pub fn column(name: &str) -> Option<usize> {
    let name = match name {
        "pvm" => "machine",
        "emulate" => "userland",
        n => n,
    };
    TIERS.iter().position(|t| *t == name)
}

/// The names of the tiers whose cell of `f` is a refusal (`no`) or is
/// not; `rungs` stands for the three rungs.
fn names(f: &Flag, no: bool) -> String {
    let on = |i: usize| (f.tier(i) == Support::Refused) == no;
    let rungs = on(0) && on(1) && on(2);
    let mut out = String::new();
    for (i, t) in TIERS.iter().enumerate() {
        let t = match (i < 3, rungs) {
            (true, true) if i > 0 => continue,
            (true, true) => "rungs",
            _ if !on(i) => continue,
            _ => t,
        };
        out.push_str(if out.is_empty() { "" } else { "," });
        out.push_str(t);
    }
    out
}

/// The tag of the tiers that take `f`: `[all]`, `[none]`, a list, or
/// `[all but ...]`, whichever is shorter.
pub fn tag(f: &Flag) -> String {
    let (yes, no) = (names(f, false), names(f, true));
    if no.is_empty() {
        "[all]".to_string()
    } else if yes.is_empty() {
        "[none]".to_string() // -p: a detached Windows guest only
    } else if yes.len() <= no.len() + 8 {
        ["[", &yes, "]"].concat()
    } else {
        ["[all but ", &no, "]"].concat()
    }
}

/// The flags of the help of `verb`: `create` starts nothing and writes no
/// report, so its help lists neither -d nor --report (TODO/cli.md T-1831).
fn listed(verb: &str, tier: Option<usize>) -> Vec<Flag<'static>> {
    let mut all = flags::flags();
    all.retain(|f| {
        let off = verb == "create" && matches!(f.flag, "-d, --detach" | "--report");
        !off && tier.is_none_or(|t| f.tier(t) != Support::Refused)
    });
    all
}

fn head_line(verb: &str) -> String {
    let mut s = [
        "usage: podvm ",
        verb,
        " [options] <image> [command] [arg...]\n\n",
    ]
    .concat();
    if verb != "run" {
        // ⭐ Said rather than implied: one parser serves both verbs.
        s.push_str("  note: podvm ");
        s.push_str(verb);
        s.push_str(
            " takes podvm run's option set, listed below, because one\n    \
             parser serves both. `podvm system info` lists those rows under `run`.\n\n",
        );
    }
    s
}

/// The short help of `verb`, for the tier of index `tier` or each tier.
pub fn short(verb: &str, tier: Option<usize>) -> String {
    let mut s = head_line(verb);
    s.push_str(LEGEND);
    if let Some(t) = tier {
        s.push_str("  Only the flags that this tier takes: ");
        s.push_str(TIERS[t]);
        s.push_str(".\n");
    }
    s.push('\n');
    for f in listed(verb, tier) {
        let at = s.len();
        s.push_str("  ");
        s.push_str(&f.head());
        s.push(' ');
        while s.len() - at < SUMMARY_AT {
            s.push(' ');
        }
        for p in [f.summary, " ", &tag(&f), "\n"] {
            s.push_str(p);
        }
    }
    s.push_str(NOTES);
    s
}

/// `words` wrapped at [`WIDTH`], each line after `first` at [`TEXT_AT`].
fn wrap(out: &mut String, first: &str, words: &str) {
    let mut line = first.to_string();
    let mut fresh = line.trim().is_empty();
    for w in words.split_whitespace() {
        if !fresh && line.len() + 1 + w.len() > WIDTH {
            out.push_str(line.trim_end());
            out.push('\n');
            line = " ".repeat(TEXT_AT);
            fresh = true;
        }
        if !fresh {
            line.push(' ');
        }
        line.push_str(w);
        fresh = false;
    }
    out.push_str(line.trim_end());
    out.push('\n');
}

/// The long help of `verb`: the whole text of each flag, and the notes.
pub fn long(verb: &str, tier: Option<usize>) -> String {
    let mut s = head_line(verb);
    for f in listed(verb, tier) {
        let mut head = ["  ", &f.head()].concat();
        // The words of the text start at TEXT_AT, after one space.
        let first = if head.len() < TEXT_AT - 1 {
            while head.len() < TEXT_AT - 1 {
                head.push(' ');
            }
            head
        } else {
            s.push_str(&head);
            s.push('\n');
            " ".repeat(TEXT_AT)
        };
        let join = match f.text.chars().next() {
            None => "",
            Some(c) if c.is_lowercase() => "; ",
            Some(_) => ". ",
        };
        let words = [f.summary, " ", &tag(&f), join, f.text].concat();
        wrap(&mut s, &first, &words);
    }
    s.push_str(NOTES);
    s.push_str(UID0_NOTE);
    s
}

/// `run --help`: print the help, and give its exit code. `args` are the
/// words of the verb: `--long` gives the long help, and a `--podvm-tier`
/// before or after `--help` the flags of that tier.
pub fn print(verb: &str, args: &[String]) -> i32 {
    let mut is_long = false;
    let mut name = None;
    let mut it = args.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "--long" => is_long = true,
            "--podvm-tier" => name = it.next().map(String::as_str),
            other => name = other.strip_prefix("--podvm-tier=").or(name),
        }
    }
    let tier = match name.map(|n| (n, column(n))) {
        None => None,
        Some((_, Some(i))) => Some(i),
        Some((n, None)) => {
            eprintln!(
                "podvm {verb}: --help --podvm-tier takes namespace, chroot, userland, syscall, \
                 machine, pvm, runsc, incus, unkernel or emulate, not {n:?}"
            );
            return EXIT_FLAG_ERROR;
        }
    };
    let text = if is_long {
        long(verb, tier)
    } else {
        short(verb, tier)
    };
    print!("{text}");
    0
}
