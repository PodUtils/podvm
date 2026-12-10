//! TODO/cli.md T-2305: the usage of `podvm box`, which the help and the
//! manual print.

pub(crate) const USAGE: &str = "\
usage: podvm box [--name NAME] [--image IMAGE] [--bundle DIR] [--trust TRUST]
                 [--allow-degraded] [--kernel KERNEL] [--allow-emulation]
                 [--trust-repo] [-- COMMAND [ARG...]]
       podvm box up | new | attach | ls | stat | exec | stop | start | rm | logs
                 | restart | cp | volumes | rebuild | provision [OPTIONS]

Runs COMMAND in the box of the current directory, or /bin/sh where no
COMMAND is given. The exit code is the exit code of COMMAND.

A box is a container that stays. Its name comes from the directory:
box-SLUG-HASH, with SLUG from the last part of the path and HASH the
first 6 hex digits of the SHA-256 of the path. A second podvm box in the
same directory takes the same box, and starts it again where it stopped.

The first podvm box makes the box with `podvm run -d`: the image, the
directory at the same path (-v DIR:DIR), and the directory as the
working directory. The rung is the first rung of the ladder of the
host (`podvm doctor` names it on the lines `box TRUST, kernel ...:`)
that the profile admits, that is available, that podvm box takes and
whose isolation grade meets the trust: machine/kvm with
--podvm-tier=machine, else the rung that `podvm run` takes (namespace,
chroot, userland) with no tier flag. TCG (--podvm-tier=machine with no
/dev/kvm) needs --allow-emulation. podvm box does not take PVM (no
route yet), incus (its verbs do not reach an instance yet), runsc (run
-d does not take it) or UML (no launcher). Where /dev/kvm opens and the
host has no QEMU, machine/kvm counts the pinned static QEMU of the
store, and podvm box fetches it before the guest starts, with the lines
of `podvm run`; where the fetch fails, the ladder names the failed fetch
and the box takes the next rung or is refused by its trust or profile.
One line on stderr names the box, its rung and its isolation grade. The command runs with `podvm
exec`: -i, and -t where stdin and stdout are terminals.

Trust: trusted (the default) takes each grade. untrusted asks for the
grade isolated_container or stronger (hardware_vm, unknown_vm, pvm_vm,
emulated_vm, isolated_container), never cooperative_only. Where no rung
that podvm box takes meets it, podvm box exits 79 with one line for each
stronger rung, its grade and why it is not available, and makes no box
and no file. --allow-degraded takes the strongest rung that podvm box
takes, with one line that names the gap; the record keeps it. A kept
box whose grade is below the trust of the call exits 79 too. The grade,
the trust and the transport are independent: podvm never takes a weaker
kernel or an emulated guest to find a rung.

Profile: --kernel shared (the default) admits each rung; --kernel own
admits only a rung with a kernel of its own: machine/kvm, and with
--allow-emulation also tcg, machine/pvm and uml. Without
--allow-emulation no emulated guest is taken (tcg, machine/pvm, uml),
and a box on machine/kvm runs with PODVM_MACHINE_ACCEL=kvm, so a guest
that cannot open /dev/kvm fails with its own error and does not fall
back to TCG. Where --kernel own finds no admitted rung that is
available, podvm box exits 80 with one line for each admitted rung and
its reason, and makes no box and no file; --allow-degraded does not
cross the profile. A kept box on a rung that the profile of the call
does not admit exits 80 too. A failure after the selection (the image,
the boot) returns its own error, and podvm box tries no other rung.

  --name NAME    the box NAME, not the name from the directory
  --image IMAGE  the image of a new box (default: agent-box:debian13, the
                 agent-box image of the pinned podos release); a kept box
                 keeps its image. The image needs sh and sleep.
  --bundle DIR   the files of the podos set in DIR (SHA256SUMS and
                 agent-box-ARCH.oci.tar of the release): podvm checks
                 each one against its pin and dials nothing
  --trust TRUST  trusted or untrusted (default: trusted, or box.trust of
                 .podvm.toml)
  --allow-degraded
                 take a rung below the trust, with one line, in place of
                 exit 79
  --kernel KERNEL
                 shared or own (default: shared, or box.kernel_policy of
                 .podvm.toml)
  --allow-emulation
                 admit an emulated guest: tcg, machine/pvm, uml (default:
                 off, or box.allow_emulation of .podvm.toml)
  --trust-repo   run the [setup] of .podvm.toml in a new box
  -h, --help     print this usage and exit 0

The podos set: the default image comes from the podos release that
podvm pins (the service podos-kernels of pod-services): SHA256SUMS and
the OCI archive of agent-box for this architecture, each pinned by its
SHA-256 and its length. Where the store does not have the image, podvm
box fetches each file (a lock, a resume of a break, the SHA-256 before
the name), checks that the line of the archive in SHA256SUMS is its pin,
loads the archive as podvm load does, and removes the fetched files. The
store loads one set once: a second box loads nothing and dials nothing.
--bundle DIR is the offline route. A file that is missing, that has
another length or another SHA-256, or a SHA256SUMS that does not agree
with the pin is refused with one line that names the file, the pinned
value and the found value, and exit 125, before the box is made. A box
on the machine tier takes the guest kernel of the machine tier, which
the machine tier fetches where its store does not hold it: --bundle
gives the image, not that kernel.

The store keeps a record of each box: its directory, its image, its
rung, and why it stopped. A box that podvm box stop stopped is refused
until podvm box start; a box that stopped in another way starts again.
A guest of the machine tier has the image as its root, so a box on the
machine tier that stopped gets a new guest of its directory and image:
only the directory and the data stay.
A signal or an error during the make of a box removes its container, the
data that the make made, and its record.

The data of a box: box.persist of .podvm.toml (default [\"~\"], the home
/root: podvm box runs each command as root) names the paths of the box
that stay apart from its container or guest. Each path under ~ is one
part, with a key (home for ~, home_.cargo for ~/.cargo), in the store
under box-data/NAME: on the machine tier a data disk KEY.img (podvm disk
create, box.persist_size bytes, default 8 GiB and at most a quarter of
the free space), which run --disk attaches; on another rung a directory
KEY (mode 0700), which run -v binds. A new part starts empty and hides
what the image has at its path. A path under the directory of the box
needs no part: the directory stays on the host. podvm box rm --keep-data
keeps the data, and the next podvm box of the name takes it; podvm box
rebuild makes the container or guest again and keeps it; podvm box
volumes lists it. A part that is a link, of another user or that others
can write, a new disk that the host has no space for (the line names
the size and the free bytes), and data of the other kind (a directory
for a guest, a disk for a container) are refused with one line and exit
125.

.podvm.toml: podvm box reads the file in the current directory, or in
the nearest parent up to the root of the git repository (the first
directory with .git). The layers, the highest first: the flags, the
file, the profiles of its extends chain, the defaults of the user's
config.toml, the defaults of podvm; [caps] of the user's config.toml
clamps the size that comes out. A table merges key by key (env.set by
variable); a list replaces the list below it. The record of the box
keeps the spec of its make, and a kept box keeps that spec. The file is
UTF-8 of at most 64 KiB, and each key outside this schema is refused:

  schema = 1                     required
  name = \"NAME\"                  the name of the box (--name goes over it)
  extends = \"PROFILE\"            the [profile.PROFILE] of the user's
                                 config.toml under the file
  [os] image = \"IMAGE\"           the image (--image goes over it)
  [box] mounts = [\"PATH\"]        paths under the directory of the file
  [box] siblings = [\"NAME\"]      directories beside it; an absent one is
                                 left out with a line
  [env.set] NAME = \"VALUE\"       the environment of the box
  [limits] memory, cpus          as run --memory and --cpus
  [box] trust = \"untrusted\"      the trust (--trust goes over it)
  [box] kernel_policy = \"own\"    the profile (--kernel goes over it)
  [box] allow_emulation = true   admit an emulated guest
  [box] persist = [\"~\", \"target\"] the data of the box (default [\"~\"])
  [box] persist_size = \"8g\"      the bytes of each new data disk
  [setup] run = [\"CMD\"]          commands for sh -c in a new box, with
                                 --trust-repo only
  [setup] needs = [\"PROG\"]       programs that must be on the PATH of the box
  [setup] timeout = 600          the seconds of each command (1 to 86400)

Each path binds at the same path. A path with `..`, an absolute path and
a path through a symbolic link are refused. podvm runs no command of the
file on the host. [caps] is ignored with a line. [remote], setup.script
and the other keys of PodUtils/podvm#785 are refused until podvm takes
them, and so are the variables PODVM_*, LD_*, BASH_ENV and ENV. A
refusal is one line and exit 125, before the store opens.

[setup] is code of the repository. It runs in the box, never on the
host, and only with --trust-repo or where setup.trusted_repos of the
user's config.toml names the directory of the file; else one line says
that it does not run. It runs once in each new container or guest of the
box, after the make: each name of needs must be on the PATH, then each
command of run, in the directory of the box. The output goes to
boxes/NAME.setup.log in the store (mode 0600, at most 16 MiB of each
command). A command that fails or that runs longer than its timeout
gives one line with the command, its exit code and the log, and exit
125; the make is undone, as on a signal. podvm box provision NAME runs the [setup] of the record
again; there a failure leaves the box as it is.

The user's config.toml: $XDG_CONFIG_HOME/podvm/config.toml, else
~/.config/podvm/config.toml. podvm reads it as strictly as .podvm.toml,
and refuses a link, a file that is not a regular file of this user, and
a file that others can change:

  schema = 1                     required
  [caps] max_cpus = 4            the most CPUs of a box (as run --cpus)
  [caps] max_memory = \"8g\"       the most memory of a box (as run --memory)
  [setup] trusted_repos = [\"DIR\"] the directories whose [setup] runs
                                 with no --trust-repo
  [os], [box], [env], [limits]   the defaults of each box, as in .podvm.toml
  [profile.NAME]                 a profile: [os], [box], [env], [limits]
                                 and extends = \"OTHER\"

A value of a box above its cap becomes the cap, with one line; where the
box has no size, the cap is its limit. A guest takes whole vCPUs and at
least 256 MiB: a cap under that is refused. A rung with no delegated
cgroup2 subtree holds no limit, and one line says so. An extends chain
is at most 8 profiles deep; a cycle and a missing profile are refused.
podvm doctor --json gives the resolved values and the source of each.

  up      make or start the box of the directory; run nothing
  new     make a box with a new name in the directory; run nothing
  attach  a shell in a box, on the terminal
  ls      list the boxes from their records
  stat    print the record and the state of a box as JSON
  exec    run a command in a box
  stop    stop a box; podvm box start starts it again
  start   start a box
  rm      remove a box, its data (not with --keep-data) and its record
  logs    print the log of a box (-f, --tail N)
  restart stop a box and start it again
  cp      copy a file between the host and a box (NAME:PATH or :PATH)
  volumes list the data of the boxes
  rebuild make the container or guest of a box again, with its data
  provision run the [setup] of a box again

`podvm box VERB --help` prints the usage of VERB. The help and a bad flag
make no file.
";
