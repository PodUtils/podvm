//! TODO/cli.md T-2310: the usage of each verb of a box, which the help and
//! the manual print, and the list of the verbs.

use super::verbs_data::{REBUILD_USAGE, RM_USAGE, VOLUMES_USAGE};
use super::verbs_more::{CP_USAGE, LOGS_USAGE, RESTART_USAGE};

pub(crate) const LS_USAGE: &str = "\
usage: podvm box ls [-q]

Lists the boxes from their records in the store (not each container):
NAME, STATE, RUNG, IMAGE and DIRECTORY. STATE is running, stopped,
stopped (user) where podvm box stop stopped the box, or missing where
the store has the record and no container or machine of the box.

  -q, --quiet  print the names only
  -h, --help   print this usage and exit 0
";

pub(crate) const EXEC_USAGE: &str = "\
usage: podvm box exec [NAME | --name NAME] -- COMMAND [ARG...]

Runs COMMAND in the box NAME, in the directory of the box, with podvm
exec (-i, and -t where stdin and stdout are terminals). The exit code is
the exit code of COMMAND. NAME is the box of the current directory where
none is given. A box that stopped by itself starts first. A box that
podvm box stop stopped is refused with exit 125 and the line
`start it with: podvm box start NAME`.

  --name NAME  the box NAME
  -h, --help   print this usage and exit 0
";

pub(crate) const STOP_USAGE: &str = "\
usage: podvm box stop [NAME | --name NAME]

Stops the box NAME with podvm stop, and writes in its record that its
user stopped it: podvm box exec and podvm box -- COMMAND then refuse it
until podvm box start. NAME is the box of the current directory where
none is given. Prints NAME.

  --name NAME  the box NAME
  -h, --help   print this usage and exit 0
";

pub(crate) const START_USAGE: &str = "\
usage: podvm box start [NAME | --name NAME]

Starts the box NAME with podvm start, whoever stopped it, and clears the
reason of the stop in its record. Where the store has the record and no
container or machine, it makes the box again from the record: the
directory and the image. A box on the machine tier gets a new guest in
the same way (podvm rm -f, then podvm run -d), as the root of a guest is
the image: only the directory stays. NAME is the box of the current
directory where none is given. Prints NAME.

  --name NAME  the box NAME
  -h, --help   print this usage and exit 0
";

pub(crate) const UP_USAGE: &str = "\
usage: podvm box up [NAME | --name NAME] [--image IMAGE] [--bundle DIR]
                    [--trust TRUST] [--allow-degraded] [--kernel KERNEL]
                    [--allow-emulation] [--trust-repo]

Makes the box of the current directory where the store has none, or
starts it where it stopped (also where podvm box stop stopped it), as
podvm box does, then prints NAME. It runs no command. The line of the
box (its name, its rung and its isolation grade) is on stderr. NAME is
the box of the current directory where none is given; a box NAME that
does not bind the current directory is refused, as in podvm box --name
NAME. Each flag is the flag of podvm box, and
`podvm box --help` gives the trust, the profile and the image.

  --name NAME    the box NAME, not the name from the directory
  --image IMAGE  the image of a new box; a kept box keeps its image
  --bundle DIR   the files of the podos set in DIR
  --trust TRUST  trusted or untrusted
  --allow-degraded
                 take a rung below the trust, with one line
  --kernel KERNEL
                 shared or own
  --allow-emulation
                 admit an emulated guest
  --trust-repo   run the [setup] of .podvm.toml in the new box
  -h, --help     print this usage and exit 0
";

pub(crate) const NEW_USAGE: &str = "\
usage: podvm box new [NAME | --name NAME] [--image IMAGE] [--bundle DIR]
                     [--trust TRUST] [--allow-degraded] [--kernel KERNEL]
                     [--allow-emulation] [--trust-repo]

Makes a new box of the current directory with the name NAME, also where
the directory has a box, then prints NAME. It runs no command. Where
the store holds a box, a container or a machine with the name NAME, the
box is refused with exit 125, and the store does not change. With no
NAME, the name is the first free name of NAME-2 to NAME-99, with NAME the
name of the box of the directory (or the name of .podvm.toml). podvm
box exec NAME, podvm box attach NAME and the other verbs then take the
box by its name. Each flag is the flag of podvm box.

  --name NAME    the box NAME
  --image IMAGE  the image of the box
  --bundle DIR   the files of the podos set in DIR
  --trust TRUST  trusted or untrusted
  --allow-degraded
                 take a rung below the trust, with one line
  --kernel KERNEL
                 shared or own
  --allow-emulation
                 admit an emulated guest
  --trust-repo   run the [setup] of .podvm.toml in the new box
  -h, --help     print this usage and exit 0
";

pub(crate) const ATTACH_USAGE: &str = "\
usage: podvm box attach [NAME | --name NAME]

Gives a shell (/bin/sh) in the box NAME, in the directory of the box,
with podvm exec -i -t. stdin and stdout must be a terminal: where one is
not, podvm box attach exits 125 and podvm box exec NAME -- COMMAND runs
a command with no terminal. The exit code is the exit code of the
shell. NAME is the box of the current directory where none is given. A
box that stopped by itself starts first. A box that podvm box stop
stopped is refused with exit 125 and the line
`start it with: podvm box start NAME`.

  --name NAME  the box NAME
  -h, --help   print this usage and exit 0
";

pub(crate) const STAT_USAGE: &str = "\
usage: podvm box stat [NAME | --name NAME]

Prints the record of the box NAME as one JSON document, with two more
keys: state (running, stopped, or missing where the store has the record
and no container or machine of the box; null where podvm cannot read
it) and isolation_grade (the grade of the rung of the box; null where
podvm does not know it). stopped_reason is user where podvm box stop
stopped the box. NAME is the box of the current directory where none is
given. The box needs no start.

  --name NAME  the box NAME
  -h, --help   print this usage and exit 0
";

pub(crate) const PROVISION_USAGE: &str = "\
usage: podvm box provision [NAME | --name NAME]

Runs the [setup] of the box NAME again in the box, as at its make: each
name of setup.needs must be on the PATH of the box, then each command of
setup.run runs with sh -c in the directory of the box, with the timeout
of setup.timeout. The output goes to the log of the box
(boxes/NAME.setup.log in the store, mode 0600, at most 16 MiB of
each command). The [setup] is the one of the record of the box: podvm
box --trust-repo wrote it at the make. The box must run. A command that fails gives one
line with the command, its exit code and the log, exit 125, and the box
stays as it is. NAME is the box of the current directory where none is
given. Prints NAME.

  --name NAME  the box NAME
  -h, --help   print this usage and exit 0
";

/// The verbs: the word, the usage.
pub const VERBS: [(&str, &str); 15] = [
    ("up", UP_USAGE),
    ("new", NEW_USAGE),
    ("attach", ATTACH_USAGE),
    ("ls", LS_USAGE),
    ("stat", STAT_USAGE),
    ("exec", EXEC_USAGE),
    ("stop", STOP_USAGE),
    ("start", START_USAGE),
    ("rm", RM_USAGE),
    ("logs", LOGS_USAGE),
    ("restart", RESTART_USAGE),
    ("cp", CP_USAGE),
    ("volumes", VOLUMES_USAGE),
    ("rebuild", REBUILD_USAGE),
    ("provision", PROVISION_USAGE),
];

/// The usage of the verb `word`, or `None` where box has no such verb.
pub fn usage_of(word: &str) -> Option<&'static str> {
    VERBS.iter().find(|(w, _)| *w == word).map(|(_, u)| *u)
}

/// The words of the verbs, for a line: `up, new, ... and cp`.
pub fn words() -> String {
    let w: Vec<&str> = VERBS.iter().map(|(w, _)| *w).collect();
    match w.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} and {last}", rest.join(", ")),
        _ => w.join(""),
    }
}
