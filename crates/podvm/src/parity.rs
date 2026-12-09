//! The verb and flag parity table, as DATA.
//!
//! [`TODO/cli.md`](../../../TODO/cli.md) T-0801, `TOOL.md` section 6.8.
//!
//! ⭐ **A tool that needs its user to learn its differences has not replaced
//! anything.** Thousands of agents reach for `docker` because it is the only
//! container language they know, so the differences have to be enumerable
//! rather than discoverable: `podvm system info --format '{{json .Parity}}'`
//! prints this table, and a caller decides from it before running anything.
//!
//! ⛔ **This is the table, not a description of one.** The parsers ask it
//! whether a flag exists, so a flag with no row here is refused by the parser
//! with a message saying the table has no row for it, rather than quietly
//! working. That is what makes "the flag exists and is unlisted" impossible
//! instead of merely discouraged.
//!
//! ⭐ The posture is `dockless`'s, at
//! `references/ylang-ylang__dockless/tree/dockless/run.py:129-160`: it refuses
//! `run --name` up front because the engine beneath it cannot honour it, rather
//! than accepting the flag and losing it. ⛔ dockless carries no licence
//! statement of any kind ([`TODO/reference-map.md`](../../../TODO/reference-map.md)),
//! so the posture is adopted as a design and no line of it is copied.
//! ⚠ Its other half is worth keeping too: where it cannot determine the target
//! it says the guardrail itself is degraded and continues. A guard that goes
//! quiet is worse than one that says it went quiet.

mod status; // the statuses and the row of the table
pub use status::{Row, Status};
pub mod flags; // TODO/cli.md T-2292: the flags of run and their tiers

use Status::{Degraded, Native, None as NoneStatus, Stub};

/// Short flags that take a value, per rows-key (`rows_of` output).
///
/// Cluster expansion (TODO/cli.md T-1330) reads this and nothing else: a
/// cluster member that takes a value consumes the rest of the cluster as
/// its value, exactly as docker reads it. A short flag that takes a value
/// and is missing here splits wrong (`stop -t5` would read `-t` plus an
/// unknown `-5`), so adding a value-taking short means adding it here.
/// `cluster_expands_docker_clusters` pins the rule; the `podvm-gate` check
/// 26 reads this same list, so the gate expands what the binary expands.
#[rustfmt::skip]
pub const CLUSTER_VALUES: &[(&str, char)] = &[
    ("run", 'e'), ("run", 'w'), ("run", 'u'), ("run", 'v'),
    ("run", 'm'),    // TODO/machine.md T-1897
    ("update", 'm'), // TODO/machine.md T-2093
    ("run", 'p'),    // TODO/machine.md T-1869
    ("run", 'h'),    // TODO/cli.md T-2070 (C34): -h is --hostname
    ("run", 'a'), ("run", 'l'), ("run", 'c'), // TODO/cli.md T-2250 (QA-B43-06)
    ("exec", 'e'), ("exec", 'w'), ("exec", 'u'),
    ("stop", 't'), ("kill", 's'), ("inspect", 'f'), ("info", 'f'), ("login", 'u'),
    ("save", 'o'), ("load", 'i'), ("ps", 'f'), ("images", 'f'),
];

/// Rows-keys whose parsers stop at the image: everything past it is the
/// payload's, dashes and all, so clusters stop there too. Every other
/// verb reads its whole argv itself, and clusters expand anywhere in it.
const CLUSTER_BOUNDARY: &[&str] = &["run", "exec"];

mod filter;
pub use filter::*;

/// ⛔ THE TABLE. Every verb podvm answers to and every flag it accepts, plus
/// the docker verbs and flags it does not, each with the reason it does not.
///
/// ⚠ A `None` row is not a placeholder for future work: it is the sentence a
/// caller gets instead of a flag being ignored. Removing one makes podvm
/// quieter and less honest, not smaller.
pub const TABLE: &[Row] = &[
    // ------------------------------------------------------------- the verbs
    Row { verb: "run", flag: Option::None, status: Degraded, note: "enters the rung that the ladder selects (namespace, chroot or userland), which system info names as .EnteredRung. With --verbose, the banner names what the selected rung does not provide; a default run is quiet. A SIGHUP, SIGINT, SIGQUIT, SIGUSR1, SIGUSR2, SIGTERM, SIGALRM or SIGPWR to a foreground run is forwarded to the payload and named on stderr with the payload's exit; a SIGINT or SIGQUIT of the terminal reaches the payload once (TODO/supervise.md T-1335, TODO/cli.md T-2001 OP-05). On --podvm-tier=machine the signal goes to the command in the guest on its serial line; one that comes before the command starts, or to a guest with no podvm, ends podvm with it, as named on stderr (TODO/machine.md T-2041)" },
    Row { verb: "exec", flag: Option::None, status: Degraded, note: "into a running container of the namespace rung, it joins the namespaces that the run opened (T-1765, T-1910): inspect gives .Exec.Mode join and .Exec.Shares, and the ISOLATION section of the manual names each part (T-2053); into a running guest of `run -d --podvm-tier=machine`, the guest runs the command (exec --podvm-tier=machine NAME, T-1750), and into an instance of podvm in incus, incus runs it (exec --podvm-tier=incus NAME); into an image or a container of another rung, a fresh chroot re-entry sharing only the filesystem (T-0505, TODO/cli.md T-2292). A detached full Windows machine (run -d windows:2025) runs cmd.exe /d /c CMD through its QEMU Guest Agent, with the exit code in 0-124 and -e refused (TODO/machine.md T-1868). A container that ended (exited or dead) is refused with exit 1, as docker does: `exec` goes into a running container or one that was only created (TODO/cli.md T-2061)" },
    Row { verb: "pull", flag: Option::None, status: Native, note: "HTTPS only. A registry offering only http:// is a named refusal, never a downgrade" },
    Row { verb: "images", flag: Option::None, status: Native, note: "one record per platform of a tag" },
    Row { verb: "rmi", flag: Option::None, status: Native, note: "refuses an image any container references or a running container holds, and names it" },
    Row { verb: "tag", flag: Option::None, status: Native, note: "points a second name at one manifest digest; nothing is fetched" },
    Row { verb: "image", flag: Option::None, status: Native, note: "ls, rm, prune, tag, inspect, pull and extract" },
    Row { verb: "image", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "inspect", flag: Option::None, status: Degraded, note: "images by reference and containers by name, one document either way; --format reads the same fields (TODO/cli.md T-1319). A detached machine (run -d --podvm-tier=machine, run -d windows:NAME) reads as a container by its name, its id or 12 digits of it, with Rung machine and LogPath its serial log (TODO/machine.md T-2042). A container gives docker's .Mounts (each -v: Type bind, Source, Destination, Mode as the options of -v, RW, Propagation rprivate; [] where there is none), .HostConfig.Binds and .HostConfig.Tmpfs (each --tmpfs, which docker too leaves out of .Mounts) from the list of mounts of its record (TODO/cli.md T-2108). A container gives docker's .Path, .Args, .Config.User, .Config.Tty and .Config.Hostname (the name of the host where the run has no --hostname); an image gives .Config.ExposedPorts and .Config.StopSignal, and inspect refuses a config blob that does not match its digest with 125 (TODO/cli.md T-2261)" },
    Row { verb: "verify", flag: Option::None, status: Native, note: "hashes indexed blobs against their digests, one line for each missing or mismatched blob plus a summary; prints provenance for one image (TODO/image.md T-1321)" },
    Row { verb: "system", flag: Option::None, status: Degraded, note: "info, install-names, abi and df. `image prune` removes images; events are not implemented" },
    Row { verb: "info", flag: Option::None, status: Degraded, note: "podvm has no daemon, so the server half of docker's output is the rung this machine permits instead" },
    Row { verb: "version", flag: Option::None, status: Native, note: "one artefact, so there is one version and no client/server split" },
    Row { verb: "version", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "version", flag: Some("--verbose"), status: Native, note: "reports the build's recorded inputs: commit, toolchain, target, interposer digests, static mode (T-1004)" },
    Row { verb: "man", flag: Option::None, status: Native, note: "renders this manual from the binary's own usage strings and the parity table, paging through $PAGER unless --no-pager or a non-terminal stdout (TODO/cli.md T-1332)" },
    Row { verb: "man", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "man", flag: Some("--no-pager"), status: Native, note: "print to stdout even on a terminal; without it a terminal pages through $PAGER" },
    Row { verb: "man", flag: Some("--json"), status: Native, note: "the manual as one JSON object of the model of pod-manual: each command, its flags and its status against docker (TODO/cli.md T-1917)" },
    Row { verb: "man", flag: Some("--roff"), status: Native, note: "the manual as one man(7) page, from the same model (TODO/cli.md T-1917)" },
    Row { verb: "man", flag: Some("--llms"), status: Native, note: "the manual as one llms.txt of the whole model, for a reader that is a program (TODO/cli.md T-1917)" },
    Row { verb: "notebook", flag: Option::None, status: Native, note: "podvm's own: cycles of a Jupyter or marimo notebook, each a new container with a read-only root, with only --persist kept (TODO/cli.md T-1660)" },
    Row { verb: "notebook", flag: Some("--persist, --cycles, --kill-after, --restart-kernel-after, --image"), status: Native, note: "the kept directory at /persist, the count of cycles, the bound of a cycle (exit 143), a new kernel after a cell, and the image" },
    Row { verb: "notebook", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "box", flag: Option::None, status: Native, note: "podvm's own: runs a command (or /bin/sh) in the box of the current directory, a container that stays, named box-SLUG-HASH from the path; the first call makes it with run -d on the machine tier where machine/kvm is available, else on the rung of run, a later call takes it again, and refuses a box that box stop stopped; the exit code is the command's, and the help and a bad flag make no file; the store keeps a record of each box, and a signal during the make removes the box and its record (TODO/cli.md T-2305, T-2306)" },
    Row { verb: "box", flag: Some("--name"), status: Native, note: "the name of the box, in place of the name from the directory" },
    Row { verb: "box", flag: Some("--image"), status: Native, note: "the image of a new box; a kept box keeps its image" },
    Row { verb: "box", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "box ls", flag: Option::None, status: Native, note: "podvm's own: lists the boxes from their records in the store, not each container: the name, the state (running, stopped, stopped (user), missing), the rung, the image and the directory (TODO/cli.md T-2306, T-2310)" },
    Row { verb: "box ls", flag: Some("-q, --quiet"), status: Native, note: "the names of the boxes only" },
    Row { verb: "box ls", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "box exec", flag: Option::None, status: Native, note: "podvm's own: runs a command in the box NAME (default: the box of the current directory) in its directory, with exec; the exit code is the command's; a box that box stop stopped is refused with the line start it with: podvm box start NAME, and a box that stopped in another way starts first (TODO/cli.md T-2310)" },
    Row { verb: "box stop", flag: Option::None, status: Native, note: "podvm's own: stops the box NAME with stop and writes in its record that its user stopped it, so that box exec refuses it until box start (TODO/cli.md T-2310)" },
    Row { verb: "box start", flag: Option::None, status: Native, note: "podvm's own: starts the box NAME with start and clears the reason of the stop; a record with no container makes the box again from the record (TODO/cli.md T-2310)" },
    Row { verb: "box rm", flag: Option::None, status: Native, note: "podvm's own: removes the box NAME with rm -f, then its record; the directory stays (TODO/cli.md T-2310)" },
    Row { verb: "box exec", flag: Some("--name"), status: Native, note: "the box NAME, as the operand NAME" },
    Row { verb: "box exec", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "box stop", flag: Some("--name"), status: Native, note: "the box NAME, as the operand NAME" },
    Row { verb: "box stop", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "box start", flag: Some("--name"), status: Native, note: "the box NAME, as the operand NAME" },
    Row { verb: "box start", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "box rm", flag: Some("--name"), status: Native, note: "the box NAME, as the operand NAME" },
    Row { verb: "box rm", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "lab", flag: Option::None, status: Native, note: "podvm's own: profiles, run and check make a hostile host class on this host with no root (bind-denied, getsockname-denied, userns-off, small-tmp, noexec-tmp, inherited-fds; TODO/net.md T-1916); a network lab in one guest: scenarios and plan run on the host with the offline part of pod-netlab, and up, down, check, try and matrix refuse until its guest parts exist (TODO/net.md T-1662)" },
    Row { verb: "lab", flag: Some("--stack, --nat, --nat-flags, --policy, --tcp, --udp, --no-dns, --broken, --mtu, --icmp, --ping, --delay, --loss, --rate, --dnat, --hairpin, --nat64, --dns64, --cgnat"), status: Native, note: "the knobs of sand-net for lab plan, checked by pod-netlab: each range and each contradiction refuses by name" },
    Row { verb: "lab", flag: Some("--allow-connect"), status: Native, note: "lab run: a TCP connect to each port stays allowed where a part of the profile refuses each TCP connect (bind-denied): the proxy of a host whose only way out is that proxy (TODO/net.md T-1916)" },
    Row { verb: "lab", flag: Some("--way-out"), status: Native, note: "lab run: the stand-in proxy of a network lab sends a CONNECT that the rules of its class pass to the real network, directly or through the proxy of this host, and the command never gets that proxy or its credential; only a profile with a stand-in proxy takes it (TODO/net.md T-1924)" },
    Row { verb: "lab", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "probe-inside", flag: Option::None, status: Native, note: "podvm's own: runs podvm's static probe inside an image on the tier that a run takes, and writes its records (SECTION, TARGET, VERDICT, DETAIL), with each secret-shaped value REDACTED (TODO/probe.md T-1666)" },
    Row { verb: "probe-inside", flag: Some("-o, --output"), status: Native, note: "the file of the report; stdout without it" },
    Row { verb: "probe-inside", flag: Some("--podvm-tier, --profile, -s, --platform, --pull"), status: Native, note: "as in run: they select the tier and the shape that the probe measures" },
    Row { verb: "probe-inside", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "compare", flag: Option::None, status: Native, note: "podvm's own: compares a report of probe-inside with a reference; only a difference in an invariant section with no cause in the expected-differences file fails, and only with --strict (TODO/probe.md T-1666)" },
    Row { verb: "compare", flag: Some("--reference"), status: Native, note: "the report to compare with" },
    Row { verb: "compare", flag: Some("--expected"), status: Native, note: "the expected-differences file: SECTION, TARGET (or *), REASON a line" },
    Row { verb: "compare", flag: Some("--strict"), status: Native, note: "exit 1 for an unexplained difference in an invariant section" },
    Row { verb: "compare", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "profile", flag: Option::None, status: Native, note: "podvm's own: `profile list` names each profile, `profile show NAME [-s KEY=VALUE]` prints the effective profile and its run flags (TODO/cli.md T-1654)" },
    Row { verb: "profile", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "profile", flag: Some("-s, --set"), status: Native, note: "with `profile show NAME`: KEY=VALUE sets one key of the profile, as `run --profile NAME -s` does (TODO/cli.md T-1654)" },
    Row { verb: "probe", flag: Option::None, status: Native, note: "podvm's own verb, with no docker equivalent: what this machine permits, and the rung podvm selects" },
    Row { verb: "doctor", flag: Option::None, status: Native, note: "podvm's own verb, with no docker equivalent: the setup half beside probe, with one fix line per missing piece (T-1337)" },
    Row { verb: "doctor", flag: Some("--strict"), status: Native, note: "exit 1 on a MISSING of the scope group as well: a capability of the widened scope that this host could have and does not (TODO/cli.md T-1667)" },
    Row { verb: "doctor", flag: Some("--json"), status: Native, note: "one JSON document on stdout (schema 1): each rung with available, reason, fix and evidence, the selected rung, the assets and the checks, from the table of the text; the exit code of the text mode (TODO/cli.md T-2273)" },
    Row { verb: "doctor", flag: Some("--fetch"), status: Native, note: "fetch the pinned QEMU, its firmware and the guest kernel into the store, then check again; a failed fetch makes the machine profile refused (TODO/cli.md T-2291)" },
    Row { verb: "doctor", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "extract", flag: Option::None, status: Native, note: "podvm's own verb, with no docker equivalent: unpack the layers and write the ownership sidecar" },
    // ⭐ M4, and each says the difference from docker's rather than implying
    // there is none. TODO/supervise.md T-0601 to T-0607.
    Row { verb: "create", flag: Option::None, status: Native, note: "writes a created record and starts nothing, as docker's does. note: It is served by run's PARSER, so it takes run's flag set: those rows are listed once, under `run`, rather than copied here where the two could diverge (T-0801)" },
    Row { verb: "start", flag: Option::None, status: Native, note: "returns when the payload has reached its execve, established by a pipe rather than by a sleep (T-0602). A SIGINT or SIGTERM to the launcher is forwarded to the payload; the launcher holds no terminal to name it on, so the payload's signaled exit in the container record is the whole account (TODO/supervise.md T-1335)" },
    Row { verb: "stop", flag: Option::None, status: Degraded, note: "SIGTERM then SIGKILL to the PAYLOAD. A detached run on the namespace rung has its own PID namespace, so the SIGKILL ends each of its processes (TODO/enter.md T-1930); on each other rung a grandchild that reparented is outside its reach and is not signalled. A detached full Windows machine gets guest-shutdown through its QEMU Guest Agent first, then ACPI power-off, QMP quit and SIGKILL, each after a bound (TODO/machine.md T-1868)" },
    Row { verb: "restart", flag: Option::None, status: Native, note: "stop then start in one verb, naming which half failed (TODO/cli.md T-1331)" },
    Row { verb: "restart", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "kill", flag: Option::None, status: Degraded, note: "signals the payload. A pidfd addresses one process; it does not reach descendants that reparent. A detached guest of the machine tier gets SIGHUP, SIGINT, SIGQUIT, SIGUSR1, SIGUSR2, SIGTERM, SIGALRM or SIGPWR through its keeper, which forwards it to the command in the guest; SIGKILL ends the emulator of each machine (exit 137); another signal to a machine is refused by name (TODO/machine.md T-2042)" },
    Row { verb: "rm", flag: Option::None, status: Native, note: "removes the record and the container's own directory; -f kills a running one first" },
    Row { verb: "ps", flag: Option::None, status: Degraded, note: "reads the container table, never /proc. A container whose launcher was killed reads `dead` with the time it was noticed, and no exit code (T-0604). A detached machine is a row with its id, its fields for --format and --filter, and COMMAND (linux guest) (TODO/machine.md T-2042)" },
    Row { verb: "logs", flag: Option::None, status: Degraded, note: "the payload's stdout and stderr, interleaved into one file opened before the chroot, which `-f` follows with a bounded poll (TODO/supervise.md T-1318). The file keeps the order of the writes of both streams for run -d and start, and for a foreground run with a record where podvm's stdout and stderr are one destination (a terminal, 2>&1); where they are two, each stream has its own pipe, and the order between the two streams is the order in which podvm read them, as with docker's two pipes (TODO/cli.md T-2087)" },
    Row { verb: "wait", flag: Option::None, status: Degraded, note: "blocks on the launcher, bounded; on the keeper of a detached machine, and gives the exit code of the guest (TODO/machine.md T-2042). refused: A container podvm did not see end has NO exit code and `wait` refuses rather than printing one" },
    Row { verb: "cp", flag: Option::None, status: Degraded, note: "one file at a time either way, or a directory tree with -r; a container on either side, and an image as the source only (a copy into an image is refused: it would change the shared extraction, #498), gated through the containment check (TODO/cli.md T-1323). A detached full Windows machine copies one file either way through its QEMU Guest Agent, NAME:C:\\path, and refuses -r (TODO/machine.md T-1868)" },
    Row { verb: "cp", flag: Some("-"), status: Native, note: "as docker: `cp NAME:PATH -` writes a tar of PATH to stdout and `cp - NAME:PATH` unpacks a tar from stdin into the directory PATH. A link is never followed; a special file is refused by name; the entries going out are owned by 0:0 (TODO/cli.md T-2108)" },
    Row { verb: "cp", flag: Some("-r, --recursive"), status: Native, note: "copy a directory tree with the same checks; symlinks replicate as symlinks, special files are refused (TODO/cli.md T-1323)" },
    Row { verb: "top", flag: Option::None, status: NoneStatus, note: "podvm has no `top`. On the chroot and userland rungs the payload shares this machine's process table, so a list would hold the host's processes; on the namespace rung the container has a PID namespace, and `podvm exec NAME ps` lists its processes where the image has `ps` (TODO/cli.md T-2087)" },
    Row { verb: "attach", flag: Option::None, status: NoneStatus, note: "not implemented: `logs` is the same bytes and it does not need a signal proxy" },
    Row { verb: "pause", flag: Option::None, status: NoneStatus, note: "freezing a process group needs a cgroup this runtime does not grant" },
    Row { verb: "unpause", flag: Option::None, status: NoneStatus, note: "the counterpart of a verb podvm does not have" },
    Row { verb: "stats", flag: Option::None, status: NoneStatus, note: "resource accounting needs a cgroup this runtime does not grant" },
    Row { verb: "diff", flag: Option::None, status: NoneStatus, note: "podvm extracts into one directory and keeps no upper layer to difference against" },
    Row { verb: "port", flag: Option::None, status: Degraded, note: "the forwards of a detached Windows guest (run -d -p); a container publishes no ports, as its payload shares this machine's network namespace (TODO/machine.md T-1869)" },
    Row { verb: "rename", flag: Option::None, status: NoneStatus, note: "not implemented: `rm` and a fresh `create` under the other name is what podvm offers" },
    Row { verb: "update", flag: Option::None, status: Degraded, note: "changes resource limits of one running podvm container on the Incus tier (T-2093)" },
    Row { verb: "update", flag: Some("--podvm-tier"), status: Native, note: "requires incus" },
    Row { verb: "update", flag: Some("-m, --memory"), status: Native, note: "sets limits.memory as for run (T-1897)" },
    Row { verb: "update", flag: Some("--cpus"), status: Native, note: "sets a CPU count or a scheduler share as for run (T-1897)" },
    Row { verb: "update", flag: Some("--pids-limit"), status: Native, note: "sets limits.processes as for run (T-1897)" },
    Row { verb: "update", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    // Building and moving images.
    Row { verb: "build", flag: Option::None, status: NoneStatus, note: "building runs a payload per layer and commits the result; podvm can run one but cannot commit one" },
    Row { verb: "commit", flag: Option::None, status: NoneStatus, note: "podvm cannot restore ownership, so a committed layer would misrepresent what it holds (TODO/extract.md T-0302)" },
    Row { verb: "push", flag: Option::None, status: NoneStatus, note: "podvm reads registries and does not write to them" },
    Row { verb: "login", flag: Option::None, status: Native, note: "writes ~/.docker/config.json, or the configured credential helper where one is named; the password arrives on stdin, never as an argument (TODO/image.md T-0209)" },
    Row { verb: "login", flag: Some("-u, --username"), status: Native, note: "the registry user; the password arrives on stdin, never as an argument (TODO/image.md T-0209)" },
    Row { verb: "login", flag: Some("--password-stdin"), status: Native, note: "read the password from stdin; required, because podvm never prompts (TODO/image.md T-0209)" },
    Row { verb: "login", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "logout", flag: Option::None, status: Native, note: "removes the login `podvm login` stored, from the file holding it or through the configured credential helper; nothing stored reads as not logged in (TODO/image.md T-0209)" },
    Row { verb: "logout", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "save", flag: Option::None, status: Native, note: "writes one image as an OCI-layout tarball, to stdout or -o (TODO/image.md T-1320)" },
    Row { verb: "save", flag: Some("-o, --output"), status: Native, note: "write the tarball to a file instead of stdout (TODO/image.md T-1320)" },
    Row { verb: "save", flag: Some("--platform"), status: Native, note: "OS/ARCH[/VARIANT]: the record of that platform where the image has more than one (TODO/image.md T-1841)" },
    Row { verb: "save", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "load", flag: Option::None, status: Native, note: "reads an OCI-layout tarball into the store with every blob verified on the way in (TODO/image.md T-1320)" },
    Row { verb: "load", flag: Some("-i, --input"), status: Native, note: "read the tarball from a file instead of stdin (TODO/image.md T-1320)" },
    Row { verb: "load", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "export", flag: Option::None, status: NoneStatus, note: "an exported rootfs would carry the ownership podvm could not apply, and would misrepresent what it holds" },
    Row { verb: "import", flag: Option::None, status: Native, note: "builds a runnable record from a plain rootfs tar; a compressed file is refused by name (TODO/image.md T-1320)" },
    Row { verb: "import", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "history", flag: Option::None, status: NoneStatus, note: "not implemented; `inspect` prints the record podvm holds" },
    Row { verb: "events", flag: Option::None, status: NoneStatus, note: "there is no daemon to emit events" },
    Row { verb: "search", flag: Option::None, status: NoneStatus, note: "not implemented; podvm resolves a reference and does not browse a registry" },
    Row { verb: "network", flag: Option::None, status: NoneStatus, note: "the payload shares this machine's network namespace, so there is nothing to create or attach" },
    Row { verb: "volume", flag: Option::None, status: Degraded, note: "podvm keeps no named volumes: a volume is a host path of -v, and `volume rm --podvm-tier=incus HOST` is the one subverb (TODO/machine.md T-2103)" },
    Row { verb: "volume", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "volume rm", flag: Option::None, status: Degraded, note: "removes the host directory HOST of a volume of the incus tier and what its instances wrote there as the ids of their maps: a short instance with each map that the runs of the store recorded removes what its root can, then podvm removes the rest as the caller. HOST is the caller's own directory, not a link, not /, not the home directory, with no mount under it; no id of the caller goes into a map (TODO/machine.md T-2103)" },
    Row { verb: "volume rm", flag: Some("--podvm-tier"), status: Native, note: "requires incus" },
    Row { verb: "volume rm", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "compose", flag: Option::None, status: NoneStatus, note: "not implemented; it needs the lifecycle and a network" },
    Row { verb: "swarm", flag: Option::None, status: NoneStatus, note: "not implemented, and out of the shape TOOL.md section 2.0 describes" },
    Row { verb: "builder", flag: Option::None, status: NoneStatus, note: "the counterpart of a verb podvm does not have" },
    Row { verb: "context", flag: Option::None, status: NoneStatus, note: "there is no daemon to point a context at" },
    Row { verb: "container", flag: Option::None, status: Native, note: "ls (ps), rm, prune, start, stop, restart, kill, wait, logs, inspect, exec, create, run and cp: each the top-level verb of the same name (TODO/supervise.md T-1848)" },
    Row { verb: "container prune", flag: Option::None, status: Native, note: "removes each exited or dead container and its rootfs tree, and prints the bytes the trees held; a created or running one stays (TODO/supervise.md T-1848)" },
    Row { verb: "container prune", flag: Some("-f, --force"), status: Stub, note: "accepted for parity: podvm never prompts, so there is nothing to suppress" },
    Row { verb: "container prune", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    // ------------------------------------------------- issue 60: ten docker
    // verbs with no row anywhere. Each takes an existing reason: no daemon,
    // or out of the shape TOOL.md section 2.0 describes. TODO/cli.md T-0801.
    Row { verb: "manifest", flag: Option::None, status: NoneStatus, note: "podvm resolves a reference and does not browse a registry; `inspect` prints the record it holds" },
    Row { verb: "service", flag: Option::None, status: NoneStatus, note: "services need a swarm scheduler and a daemon, and podvm has neither: out of the shape TOOL.md section 2.0 describes" },
    Row { verb: "stack", flag: Option::None, status: NoneStatus, note: "stacks deploy to a swarm scheduler, and podvm has neither scheduler nor daemon: out of the shape TOOL.md section 2.0 describes" },
    Row { verb: "node", flag: Option::None, status: NoneStatus, note: "nodes are swarm members, and podvm has no swarm: out of the shape TOOL.md section 2.0 describes" },
    Row { verb: "secret", flag: Option::None, status: NoneStatus, note: "there is no daemon to hold secrets; the store holds images, and a credential never enters this tree (TODO/image.md T-0209)" },
    Row { verb: "config", flag: Option::None, status: NoneStatus, note: "there is no daemon to hold configs; the store holds images" },
    Row { verb: "trust", flag: Option::None, status: NoneStatus, note: "podvm always verifies digests (TODO/extract.md T-1315); there is no trust metadata to manage" },
    Row { verb: "plugin", flag: Option::None, status: NoneStatus, note: "there is no daemon to load plugins into" },
    Row { verb: "scan", flag: Option::None, status: NoneStatus, note: "podvm ships no image scanner" },
    Row { verb: "checkpoint", flag: Option::None, status: NoneStatus, note: "freezing a process group needs a cgroup this runtime does not grant, as `pause` says" },
    // ------------------------------------------------------- run's own flags
    Row { verb: "run", flag: Some("--rm"), status: Native, note: "removes the container and its own rootfs when the payload exits, also of `run -d` and `create` (TODO/cli.md T-2074); the image's extracted tree stays (TODO/image.md T-1709)" },
    Row { verb: "run", flag: Some("-e, --env"), status: Native, note: "repeatable; a later one wins; -e NAME takes the caller's value, and an unset NAME is dropped" },
    Row { verb: "run", flag: Some("-w, --workdir"), status: Native, note: "chdir inside the new root, after the chroot" },
    Row { verb: "run", flag: Some("--entrypoint"), status: Native, note: "as docker: replacing it also drops the image's Cmd" },
    Row { verb: "run", flag: Some("--platform"), status: Native, note: "a bare word is an architecture, as docker reads it" },
    Row { verb: "run", flag: Some("--pull"), status: Native, note: "never, missing (default) or always" },
    Row { verb: "run", flag: Some("--insecure-registry"), status: Native, note: "docker's daemon option of the same name, with its meaning; every use is disclosed on stderr" },
    Row { verb: "run", flag: Some("--tls-verify"), status: Native, note: "podman's flag and podman's meaning; every use is disclosed on stderr" },
    Row { verb: "run", flag: Some("-t, --tty"), status: Degraded, note: "a foreground run gives the payload a pty of the host's /dev/ptmx as its 0, 1 and 2, and relays it, also where podvm has no terminal (T-1760); with -i it is the controlling terminal of the payload, which leads a session of its own as in docker, so Ctrl-C, Ctrl-\\ and Ctrl-Z reach its foreground group and a shell has job control (T-2171); with -t and no -i it is the controlling terminal of no process, and a key of the caller's terminal reaches the group of podvm and the payload (T-2052). With -t and no -i podvm, as docker, leaves the mode of the caller's terminal as it is, so where podvm's stdout is a terminal that adds a carriage return before each newline (ONLCR), a line ends in \\r\\r\\n; -i makes that terminal raw for the run, and a pipe gets \\r\\n (TODO/cli.md T-2250). REFUSED BY NAME where /dev/ptmx is unusable (T-0503). On --podvm-tier=machine a terminal of a virtio console with the size of the host terminal (T-1723). TERM is xterm where neither the image nor -e sets it, as in docker (T-2061)" },
    Row { verb: "run", flag: Some("-i, --interactive"), status: Native, note: "stdin goes to the payload only with -i, as docker's: with no -i a foreground run gives the payload the end of input (/dev/null) on each tier, and podvm reads nothing of its own stdin; with -t and no -i the pty takes no input (TODO/cli.md T-2180). -i with -t needs a terminal on stdin: a pipe or a file there gets \"the input device is not a TTY\" and exit 1 before any pull, as docker (decision C35, T-2070). With run -d on --podvm-tier=incus the piped stdin goes to the command as a file of root, mode 0600, removed once the command holds it (T-1777)" },
    Row { verb: "run", flag: Some("--help"), status: Native, note: "prints this verb's usage and exits 0. -h is --hostname here, as in docker's run and create (decision C34, TODO/cli.md T-2070)" },
    Row { verb: "run", flag: Some("-d, --detach"), status: Native, note: "starts a detached launcher and prints the container id, returning when the payload is running" },
    Row { verb: "run", flag: Some("--name"), status: Native, note: "names the container. A name already in use is refused rather than making the second one unreachable. A foreground run leaves a record under it: `ps -a` lists it as Exited with `logs` reading its output (TODO/supervise.md T-1421)" },
    Row { verb: "run", flag: Some("-v, --volume"), status: Degraded, note: "HOST:GUEST[:rw|:ro|:overlay|:mapped|:z|:Z], repeatable (z and Z label a source for SELinux, which podvm does not: both are accepted and do nothing, T-2061): a path rewrite through PODVM_MAPS on the userland rung's loader family, never a mount or a copy. A write lands in HOST, as with a bind mount; a static program or a raw syscall instruction sees the image's path; /proc/mounts does not list it. On run --podvm-tier=machine a 9p mount of the host directory, :ro read-only (TODO/machine.md T-1723); on --podvm-tier=runsc a bind mount (T-1729); on --podvm-tier=incus a disk device of the instance (T-1722). Refused by name: on the chroot rung, the memfd family, a forced PODVM_MODE, create and exec on the machine tier; a named or anonymous volume. :ro fails a write with EROFS through the read-only layer of the interposer (T-1655), and on the native-static rung through its handler of Syscall User Dispatch, also for a static program (T-1901). A working directory or a first program in a volume resolves through the same table. The banner names a noexec source, and --strict refuses (TODO/enter.md T-1653, T-1655). :overlay (the namespace rung only, also -d, create and start): HOST is the read-only lower layer of an overlayfs mount on GUEST, each write goes to an upper layer in the tree of the container, which rm removes; a lower file whose owner the user namespace does not map can be read, and a write, chmod or rename of it fails with EOVERFLOW (\"Value too large for data type\") at the copy-up (TODO/cli.md T-2108); each other rung and tier refuses it by name, never a writable fallback (TODO/enter.md T-2101). :mapped (with rw or ro; the machine tier only): a 9p share with security_model=mapped-xattr,fmode=0644,dmode=0755 and access=client, so a user of the image writes as its own uid and keeps its owner and mode in user.virtfs.* attributes of the host files, which the host user owns and removes; a HOST with no user attributes is refused by name, and each other tier refuses it (TODO/machine.md T-2103)" },
    Row { verb: "run", flag: Some("-p, --publish"), status: Degraded, note: "a detached Windows guest only (run -d -p [IP:]HOST:GUEST windows:NAME): a forward of its user-mode NIC, on 127.0.0.1 where no address is written; each other run refuses it, as its payload shares this machine's network namespace, so a published port is already this machine's port (TODO/machine.md T-1869)" },
    Row { verb: "run", flag: Some("--network, --net"), status: Degraded, note: "host or broker. host: the payload shares the network of this machine, as each rung that opens no network namespace gives it (each rootfs rung, and the runsc tier); the machine and incus tiers refuse it, as their guest has its own network (TODO/cli.md T-2087). broker: an egress broker of the run (pod-broker) that allows the hosts of --allow on the ports of --ports and dials through the host's proxy; it needs a holding mechanism (--podvm-tier=syscall or machine), and each other rung refuses it. Each other value is refused: there is no network namespace to select (TODO/net.md T-1665)" },
    Row { verb: "run", flag: Some("--ports"), status: Native, note: "podvm's own, with --network broker: the ports that the broker allows, 443 by default (TODO/net.md T-1665)" },
    Row { verb: "run", flag: Some("--allow"), status: Native, note: "podvm's own, with --network broker: a host (or *.NAME) that the broker allows; repeatable or a comma list (TODO/net.md T-1665)" },
    Row { verb: "run", flag: Some("-u, --user"), status: Degraded, note: "uid[:gid] or a name from the image's own passwd, answered through the interposer identity memo for a reachable payload, which the banner names and --strict refuses (T-0711)" },
    Row { verb: "run", flag: Some("--privileged"), status: Degraded, note: "each capability in the bounding, permitted and effective sets of a payload of uid 0, as --cap-add ALL; the devices, the seccomp and the AppArmor parts of docker's flag are not given. The machine, pvm and incus tiers and --podvm-init=image refuse it by name (PodUtils/podvm#751)" },
    Row { verb: "run", flag: Some("--cap-add"), status: Native, note: "a capability of Linux with or without CAP_, in each case, or ALL, repeatable: added to docker's default set (CHOWN DAC_OVERRIDE FOWNER FSETID KILL SETGID SETUID SETPCAP NET_BIND_SERVICE NET_RAW SYS_CHROOT MKNOD AUDIT_WRITE SETFCAP). pod-enter sets the bounding, permitted and effective sets before the exec, on each rung and for run -d and exec; a user that is not root gets none in its permitted and effective sets, as in docker. An unknown name is refused with 125. A caller with no CAP_SETPCAP keeps its bounding set and gets no_new_privs. The machine, pvm and incus tiers and --podvm-init=image refuse it by name; the runsc tier writes the set into process.capabilities (PodUtils/podvm#751)" },
    Row { verb: "run", flag: Some("--cap-drop"), status: Native, note: "a capability or ALL, as --cap-add: removed from docker's default set; ALL empties the set, and each --cap-add then adds to the empty set. With --cap-drop ALL a payload has 0 in CapPrm, CapEff and CapBnd. The rungs and the refusals are those of --cap-add (PodUtils/podvm#751)" },
    Row { verb: "run", flag: Some("-m, --memory"), status: Degraded, note: "the incus tier: limits.memory of the instance; a native run (run, run -d) where the host delegates a cgroup2 subtree: memory.max of a leaf of the run, and an OOM kill is named (T-1747); each other case refuses it by name (TODO/machine.md T-1897)" },
    Row { verb: "run", flag: Some("--cpus"), status: Degraded, note: "the incus tier: limits.cpu (a whole number) or limits.cpu.allowance (a part) of the instance; a native run (run, run -d) where the host delegates a cgroup2 subtree: cpu.max of a leaf of the run (T-1747); each other case refuses it by name (TODO/machine.md T-1897)" },
    Row { verb: "run", flag: Some("--pids-limit"), status: Degraded, note: "the incus tier: limits.processes of the instance; a native run (run, run -d) where the host delegates a cgroup2 subtree: pids.max of a leaf of the run (T-1747); the machine tier: pids.max of a cgroup of the payload in the guest, and a guest with no pids controller ends the run with 125 (T-1967); each other case refuses it by name, and --ulimit nproc= holds on each tier (TODO/machine.md T-1897)" },
    Row { verb: "run", flag: Some("--storage-opt"), status: Degraded, note: "size=N only. The incus tier: the root disk of the instance is a copy of the root device of the default profile with size N; after the start podvm reads the state of the disk, and a pool that holds no size (the driver dir) refuses the run and leaves no instance (T-1964). The machine tier: a disposable ext4 disk of N bytes holds the writable layer of the root and the working directory of the guest, and a write past it gets ENOSPC; a -v volume is a 9p mount of the host and the disk does not bound it; a guest that cannot mount its disk ends the run with 125 before the command (T-1968). Each other tier refuses it by name, and docker's other options of the flag are refused (PodUtils/podrunner#296)" },
    Row { verb: "run", flag: Some("--restart"), status: NoneStatus, note: "not implemented: `stop` then `start` is the same thing and says which half failed (TODO/cli.md T-1331). docker's default (no) is accepted and changes nothing (TODO/cli.md T-2250)" },
    Row { verb: "run", flag: Some("-h, --hostname"), status: Degraded, note: "a UTS namespace on the namespace rung (uid 0, or the user namespace of a foreground run, T-1909); elsewhere the handler of the native-static rung and the interposer of the loader family answer uname and gethostname with the name. /etc/hostname, HOSTNAME and /etc/hosts hold it. An entry with none of these refuses by name (T-1908). Known difference from docker: with no --hostname, the host name in the payload is the host's and HOSTNAME is not set to the short container id (TODO/cli.md T-2061). -h is this flag, as in docker's run and create (decision C34, TODO/cli.md T-2070)" },
    // ⭐ M5 and TODO/cli.md T-0804. Four flags docker does not have, and each
    // is here for the same reason every other row is: a surface with no row is
    // a surface nobody documented.
    Row { verb: "run", flag: Some("--add-host"), status: Native, note: "name:ip, appended to the /etc/hosts the completion layer writes. Repeatable (T-0403)" },
    Row { verb: "run", flag: Some("--no-source-fixup"), status: Native, note: "podvm's own: leave the image's package sources exactly as extracted, http:// and all, and UNDO any rewrite an earlier run made (T-0411). Without it, before the payload starts, podvm sends one HEAD https://HOST/ (2 s to connect, 2 s to read, through the proxy of the environment) to each host of an http:// URL in the package sources of the image (etc/apt/sources.list and sources.list.d, etc/apk/repositories, etc/yum.repos.d and the others), and changes the scheme to https:// where the host answers; a verdict is cached for a day (a yes) or ten minutes (a no). With it, podvm makes no such connection. run -d and create take it too (TODO/cli.md T-1931)" },
    Row { verb: "run", flag: Some("--no-host-cas"), status: Native, note: "podvm's own: do not append this machine's announced CA bundle ($SSL_CERT_FILE and friends) to the image's own trust store, even where the machine intercepts TLS (T-0407)" },
    Row { verb: "run", flag: Some("--no-steps"), status: Native, note: "podvm's own: run no command inside the rootfs before the payload. Two fixups cannot be made from outside the chroot -- pacman-key for an empty keyring and openssl rehash for a hash-indexed CA directory -- and this refuses both (T-0412)" },
    Row { verb: "run", flag: Some("--strict"), status: Native, note: "podvm's own: refuse rather than run where anything safety-relevant about this invocation is Degraded or Stub: a flag, the selected rung, a failed fixup, a step, or the userland opt-outs. Dev-shim substitutions warn; --strict=all refuses every difference (T-0804, T-1415)" },
    Row { verb: "run", flag: Some("-q, --quiet"), status: Native, note: "podvm's own: force the banner off. Runs are already quiet by default; this forces silence under --verbose too (TODO/cli.md T-1416)" },
    Row { verb: "run", flag: Some("--verbose"), status: Native, note: "podvm's own: print the banner. Long-only: -v is docker's --volume (TODO/enter.md T-1653), so the banner switch cannot take it (TODO/cli.md T-1416)" },
    // ⭐ TODO/machine.md T-1302. Two flags podvm's own tools do not have, and
    // the prefix is the rule: neither docker nor podman uses `--podvm-`, so
    // no flag here can mean one thing here and another there.
    Row { verb: "run", flag: Some("--podvm-tier"), status: Native, note: "podvm's own: machine selects the machine tier: run boots a guest from the image (T-1656); pvm boots that guest under TCG on a PVM host kernel (PODVM_PVM_KERNEL and PODVM_PVM_MODULES, or the kernel of the image), so that the payload has a /dev/kvm of kvm_pvm, run only, with each -v a copy and the grade emulated_vm (T-2112); incus runs the image in a disposable instance of an incusd on INCUS_DIR's socket, with the image's intended owners, each -v a disk device, run -d and create make an instance that stays, and tier = incus in $store/config selects it with no flag where its socket is there (T-1722), no network (T-1718); emulate runs it under a static qemu-user of PATH, else the pinned one of static-pkgs in the store (T-2118), on the native-static rung, so each path stays in the image, run only (T-1651); syscall runs a static program on the native-static rung with a fixed uname release, a /tmp of the run capped by --tmpfs /tmp:size= (256 MiB by default) and guest paths in /proc/self, not a boundary (T-1657); run -d and create keep the tier with the /tmp of the container's own tree, and exec, start and inspect (Tier) know it (T-1935); runsc runs it under gVisor's runsc (PODVM_RUNSC, else PATH, else the pinned gVisor of the store, fetched once, T-2009) where the host grants user namespaces, rootless with platform systrap, each -v a bind mount, a foreground run only (T-1729); unkernel runs a linux/arm64 image (its default platform) in a warm VM of unkernel, Linux in WebAssembly, through unkernel-oci (PODVM_UNKERNEL or PATH), with --podvm-mem and --podvm-cpus as the shape of the VM and each -v directory a 9p mount, a foreground run only, never selected by the ladder; each other value is a flag error. With no flag the ladder selects, under every name the binary answers to, and `system info` names the entered rung (T-1302, T-1712)" },
    Row { verb: "run", flag: Some("--timeout"), status: Native, note: "podman's: whole seconds over 0. At the bound the launcher of a detached run, or podvm for a foreground run, kills the payload and its tree with SIGKILL, and .End.Reason reads wall (T-1655)" },
    Row { verb: "run", flag: Some("--podvm-qemu-arg"), status: Native, note: "podvm's own, machine tier only and refused elsewhere: one token for the emulator per occurrence, repeatable, never split on whitespace (T-1302)" },
    Row { verb: "run", flag: Some("--podvm-net"), status: Native, note: "podvm's own, machine and incus tiers: none boots the guest with no NIC (the incus tier masks the NIC of the profile), so `ip link` shows lo only (T-1751, T-1779); a detached Windows guest keeps its NIC for -p with restrict=on, so it reaches no address (T-1869)" },
    Row { verb: "run", flag: Some("--podvm-channel"), status: Native, note: "podvm's own, machine and incus tiers: HOST_SOCKET:127.0.0.1:PORT, each TCP connection to the port in the guest reaches the Unix socket HOST_SOCKET of the host: one stream over a virtio-serial port, or the socket mounted in the instance and a relay of podvm's init (T-1751, T-1779)" },
    Row { verb: "run", flag: Some("--podvm-engine"), status: Native, note: "podvm's own, machine and incus tiers: the guest loads the modules of a container engine (bridge, veth, nf_tables and iptables, overlay) out of the pinned modloop, and cgroup2 is mounted in each guest (T-1780); an incus instance gets security.nesting and the intercepts of mknod and setxattr, and its root stays an id of the subordinate range (T-1966)" },
    Row { verb: "run", flag: Some("--podvm-vm"), status: Native, note: "podvm's own, incus tier with run -d or create and --podvm-init=image: the instance is a virtual machine of incusd that boots the kernel and the initrd of the image (the search of the machine tier, PODVM_MACHINE_IMAGE_KERNEL) on an ext4 root disk that podvm writes and imports once for each digest; the VM stays up for at most 120 s after the command ends, until wait reads its exit code. incusd with no VM driver, an image with no kernel or initrd, a kernel with no driver of the VM, --podvm-engine, --podvm-channel, --pids-limit, --storage-opt and a CPU allowance refuse by name with 125 (T-1998)" },
    Row { verb: "run", flag: Some("--podvm-init"), status: Native, note: "podvm's own: image boots the init of the image (/sbin/init, systemd) as PID 1, waits for systemctl is-system-running to give running or degraded (180 s or PODVM_INIT_BOOT_TIMEOUT; offline, unknown, initializing and starting are asked again; else 125 and each poll), then runs the command with its log and exit code, and ends the init when the command ends; podvm (the default) keeps podvm's own init. On the incus tier with run -d or create, PID 1 of the instance (T-1993). On a foreground run with no tier, the first of three places that the host gives, with one line that names the missing part (call C26): the namespace rung, PID 1 of a PID namespace, where the host gives the caller a subordinate id range and a delegated cgroup2 subtree, so a unit with User= gets its uid from the kernel (T-2002, T-2004); the runsc tier, PID 1 of a gVisor sandbox, where the host gives a user namespace and runsc is there or its pinned fetch works (T-2007, T-2009); a guest of the machine tier under KVM or TCG (T-2002). --podvm-tier=runsc and --podvm-tier=machine name one. The userland rung has no PID 1 and one uid, so it takes the guest (T-2005). With run -d or create and no tier, the namespace rung only: the init stays as PID 1 of the container, exec joins its namespaces, and stop ends the command and then the init; a host with a missing part refuses by name with 125 (T-2002). A root of the image on a disk is T-1994" },
    Row { verb: "run", flag: Some("--podvm-sealed"), status: Native, note: "podvm's own, machine tier only: the command, the environment, the working directory and the files come as a tar bundle on stdin and reach the guest through the channel only; no NIC, no host file of the run (T-1751)" },
    Row { verb: "run", flag: Some("--podvm-mem"), status: Native, note: "podvm's own, machine and unkernel tiers, refused elsewhere: the guest memory in bytes with an optional K/M/G/T suffix, judged against the RLIMIT_FSIZE ceiling before anything starts (T-1305)" },
    Row { verb: "run", flag: Some("--podvm-balloon"), status: Native, note: "podvm's own, machine tier only and refused elsewhere: on (the default) gives the guest a virtio balloon with free-page reporting, so the host gets back the memory that the guest frees; off boots the guest with no balloon; another value exits 125 (TODO/machine.md T-2123)" },
    Row { verb: "run", flag: Some("--podvm-cpus"), status: Native, note: "podvm's own, machine and unkernel tiers, refused elsewhere: the guest's vCPUs, 1 to 64, as -smp of the machine tier or the CPUs of the unkernel VM (TODO/cli.md T-1654, TODO/machine.md T-2119)" },
    Row { verb: "run", flag: Some("--podvm-volume-base"), status: Native, note: "podvm's own, the namespace rung of run, run -d and create: each -v source under DIR opens under it with openat2(RESOLVE_BENEATH | RESOLVE_NO_SYMLINKS), and the bind takes that descriptor, so a symbolic link made in the source after a check of the caller cannot redirect the bind; a link under DIR is a refusal that names the volume (exit 125). The syscall tier (--podvm-tier=syscall) opens each volume under DIR the same way, and its handler resolves each path under that descriptor; the interposer of the loader family opens the volume and the rest of each path under DIR again at each path call, and the call takes that descriptor (/proc/self/fd/N), so a link that the host makes under DIR between the walk of links in guest names and the call gives ELOOP, and a link in a volume resolves in guest names, never to a host file out of DIR (T-1972, T-2040). Each guest tier refuses it by name (PodUtils/podrunner#277, #300, T-1945)" },
    Row { verb: "run", flag: Some("--report"), status: Native, note: "podvm's own: one JSON document of the run at PATH, written with a rename at its end, also when podvm refuses: the image and its digest, the rung, argv, the exit code or the signal, the times, the CPU time and the peak resident set, the timeout, the limits, the labels and the fixups; no value of an environment variable; its field schema names the layout version, and each release publishes the JSON Schema of it as podvm-run-report.v1.schema.json (TODO/cli.md T-1695 and T-1752)" },
    Row { verb: "run", flag: Some("--podvm-confine"), status: Native, note: "podvm's own: read=P,...;write=P,...;exec=P,...;connect=PORT,... is a Landlock ruleset with the seccomp deny filter and no_new_privs, applied before the exec on a rung with a chroot and on each family of the userland rung (host paths through the table); the system directories of the image are read and execute, /etc is not; the record keeps it for -d and exec, and each other rung refuses by name (TODO/enter.md T-1658)" },
    Row { verb: "run", flag: Some("--profile"), status: Native, note: "podvm's own: a TOML recipe of run flags, built in or under $XDG_CONFIG_HOME/podvm/profiles; an unknown key or a wrong type refuses naming the key (TODO/cli.md T-1654)" },
    Row { verb: "run", flag: Some("-s, --set"), status: Native, note: "podvm's own, with --profile: KEY=VALUE sets one key of the profile; the value parses as TOML, else it is a string (TODO/cli.md T-1654)" },
    // ------------------------------------------------ issue 60: the rest of
    // docker's `run` surface. TODO/cli.md T-0801: a flag with no row is a
    // bug in the table, so every docker spelling lands here, honored or
    // refused with its reason. `--env-file` is real behavior; `--label`,
    // `--attach` and `--expose` are Stub; the rest are None.
    Row { verb: "run", flag: Some("--env-file"), status: Native, note: "repeatable; entries load at the flag's position, so a later -e wins over the file and a later file over an earlier flag. Lines are KEY=VALUE, `#` comments and blank lines ignored, the value kept byte for byte with its quotes as docker keeps it (TODO/cli.md T-1828), a line with a name and no `=` takes the value of the name from the caller's environment (nothing where it has none), as docker does (TODO/cli.md T-2070); a UTF-8 byte order mark on line 1 is dropped. The path is any readable path that is not a directory (a pipe of `<(...)`, /dev/null), read up to 1048576 bytes (TODO/cli.md T-2250)" },
    Row { verb: "run", flag: Some("--env-file0"), status: Native, note: "podvm's own: as --env-file, with entries KEY=VALUE each ended by a NUL (env -0), so a value can hold a newline; at the flag's position, repeatable; a value is kept byte for byte. run, run -d and create on each tier: the machine tier puts the values in the init of the guest, the incus tier in a file of root of the instance, never in an argv (PodUtils/podrunner#300, T-1971)" },
    Row { verb: "run", flag: Some("-l, --label"), status: Native, note: "KEY=VALUE, repeatable: the container record keeps each label, `ps --filter label=KEY[=VALUE]` matches it, and `inspect` prints .Labels (TODO/cli.md T-1695)" },
    Row { verb: "run", flag: Some("--label-file"), status: Native, note: "a file of labels, one KEY=VALUE a line, `#` comments and blank lines ignored, as --label each; any readable path that is not a directory, up to 1048576 bytes (TODO/cli.md T-2250)" },
    Row { verb: "run", flag: Some("-a, --attach"), status: Stub, note: "accepted with its value (STDIN, STDOUT or STDERR) and does nothing: podvm always captures the payload's stdout and stderr together (TODO/supervise.md T-0605), and --strict refuses" },
    Row { verb: "run", flag: Some("--expose"), status: Stub, note: "accepted with its value (a port) and does nothing: docker's --expose only documents ports and podvm publishes none, so the run is unchanged, and --strict refuses" },
    Row { verb: "run", flag: Some("--read-only"), status: Degraded, note: "on the namespace rung, where podvm owns the mount namespace of the entry (a foreground run, run -d, create and start), a bind of the root remounted read-only: a write fails with EROFS, also a raw system call; /tmp, each --tmpfs, each volume and /dev stay writable, and a payload in the nested user namespace of T-2105 cannot remount it (T-2108). Elsewhere the read-only layer of the interposer of the userland loader family, which is not a boundary: a raw system call passes (T-1655); each other entry refuses by name" },
    Row { verb: "run", flag: Some("--mount"), status: NoneStatus, note: "podvm cannot mount(2) on this runtime, so a mount would be a copy pretending to be a mount" },
    Row { verb: "run", flag: Some("--tmpfs"), status: Degraded, note: "PATH:size=N: a tmpfs in memory with a limit of N bytes on the namespace rung, for run, run -d and create; a write past N gets ENOSPC, exec sees the mount of the run, and inspect (.Tmpfs) and --report name it as memory; each other rung refuses it by name with 125 and gives no directory in its place (T-1968). PATH with no size=: a foreground run only, an empty writable directory of the store as a volume, removed at the end; not a mount, so the mount options are not enforced; mode=M (octal, up to 7777) is the mode of the directory, and of the root of a tmpfs with size= (T-2070; the cap of /tmp on the syscall tier refuses each mode but 1777); ro makes it read-only; a detached run refuses it by name (T-1655)" },
    Row { verb: "run", flag: Some("--volume-driver"), status: NoneStatus, note: "podvm cannot mount(2) on this runtime, so a named volume would be a copy pretending to be a mount" },
    Row { verb: "run", flag: Some("--volumes-from"), status: NoneStatus, note: "podvm cannot mount(2) on this runtime, so another container's volumes cannot be attached" },
    Row { verb: "run", flag: Some("--device"), status: Native, note: "repeatable HOST[:GUEST[:PERMS]], both absolute; a device that reads goes as a -v of one file at GUEST (a bind on the namespace rung, the path table on the userland rung), so stat, a listing and each open see the host node; `r` alone is read-only, and the namespace rung refuses `r` alone for a device node, as a read-only bind does not refuse its writes; `w` alone keeps the descriptor serve of the interposer; `m` parses and grants nothing; a rung with no volume refuses it by name; refused on the machine tier (TODO/enter.md T-0501, T-1939)" },
    Row { verb: "run", flag: Some("--unsafe-host-paths"), status: Native, note: "podvm's own, userland rung only: opt into the pass-through with no PODVM_MAPS anchoring, so absolute guest paths resolve on the host. It also admits a static payload to the memfd family where chroot is denied; without it that payload refuses at 125 (TODO/enter.md T-1648). Its host-root line prints even under -q, and --strict refuses (TODO/enter.md T-1407)" },
    Row { verb: "run", flag: Some("--device-cgroup-rule"), status: NoneStatus, note: "a device rule needs a cgroup this runtime does not grant" },
    Row { verb: "run", flag: Some("--gpus"), status: NoneStatus, note: "no device passthrough: device nodes are shims, not devices (TODO/complete.md T-0401)" },
    Row { verb: "run", flag: Some("--shm-size"), status: NoneStatus, note: "sizing /dev/shm needs a tmpfs mount, and podvm cannot mount(2) on this runtime" },
    Row { verb: "run", flag: Some("--dns, --dns-opt, --dns-option, --dns-search"), status: NoneStatus, note: "podvm always installs the host's own resolv.conf (TODO/complete.md T-0402); there is no per-container resolver to configure" },
    Row { verb: "run", flag: Some("--domainname"), status: NoneStatus, note: "podvm sets the hostname of the UTS namespace of a run (--hostname) and no NIS domain name" },
    Row { verb: "run", flag: Some("--mac-address"), status: NoneStatus, note: "the payload shares this machine's network namespace and interface; there is no address to assign" },
    Row { verb: "run", flag: Some("--ip, --ip6, --link-local-ip, --network-alias, --net-alias"), status: NoneStatus, note: "the payload shares this machine's network namespace; there is no network of a container to give an address or an alias in" },
    Row { verb: "run", flag: Some("-P, --publish-all"), status: NoneStatus, note: "the payload shares this machine's network, so a port it opens is already on this machine and there is no port of a container to publish (-p is for a detached Windows guest). docker's default (false) is accepted and changes nothing" },
    Row { verb: "run", flag: Some("--sig-proxy"), status: Degraded, note: "true only, docker's default: a foreground run forwards each signal that podvm gets to the payload (see run). false is refused: podvm has no mode that keeps a signal from the payload" },
    Row { verb: "run", flag: Some("--annotation"), status: NoneStatus, note: "podvm selects no OCI runtime, so nothing reads an annotation" },
    Row { verb: "run", flag: Some("--use-api-socket"), status: NoneStatus, note: "podvm has no daemon and no API socket to give the payload. docker's default (false) is accepted and changes nothing" },
    Row { verb: "run", flag: Some("--link"), status: NoneStatus, note: "the payload shares this machine's network namespace, so there is nothing to link to" },
    Row { verb: "run", flag: Some("--blkio-weight, --blkio-weight-device, --cgroup-parent, --cpu-count, --cpu-percent, --cpu-period, --cpu-quota, --cpu-rt-period, --cpu-rt-runtime, -c, --cpu-shares, --cpuset-cpus, --cpuset-mems, --device-read-bps, --device-read-iops, --device-write-bps, --device-write-iops, --io-maxbandwidth, --io-maxiops, --kernel-memory, --memory-reservation, --memory-swap, --memory-swappiness"), status: NoneStatus, note: "resource limits need a cgroup this runtime does not grant" },
    Row { verb: "run", flag: Some("--oom-kill-disable"), status: NoneStatus, note: "the OOM killer of a run needs a cgroup this runtime does not grant. docker's default (false) is accepted and changes nothing" },
    Row { verb: "run", flag: Some("--oom-score-adj"), status: NoneStatus, note: "the payload keeps the OOM score of podvm's caller; podvm sets no other" },
    Row { verb: "run", flag: Some("--ulimit"), status: Native, note: "NAME=SOFT[:HARD], -1 for no limit, repeatable: set in the child before the exec on every rung and kept in the record for a detached run. A hard value over podvm's own is refused by name. fsize below 2 TiB ends a .NET payload with SIGXFSZ (T-1655)" },
    Row { verb: "run", flag: Some("--pid, --ipc, --uts, --userns, --cgroupns"), status: NoneStatus, note: "podvm selects the namespaces of a run by the caller and the verb, not by these flags: on the namespace rung a foreground run of a caller that is not root opens its own user, PID and UTS namespace, and each run shares the network and IPC namespaces of this machine (`podvm man`, ISOLATION); a share with the host or with another container is not offered" },
    Row { verb: "run", flag: Some("--isolation"), status: NoneStatus, note: "there is no isolation backend to select: the ladder selects the rung, and --podvm-tier selects a tier. docker's default (default) is accepted and changes nothing" },
    Row { verb: "run", flag: Some("--runtime"), status: NoneStatus, note: "one runtime, not a set: podvm enters a chroot and selects no OCI runtime" },
    Row { verb: "run", flag: Some("--security-opt"), status: Degraded, note: "no-new-privileges only: PR_SET_NO_NEW_PRIVS in the child before the exec (T-1655). Each other option (seccomp, apparmor, label) is refused by name: no security backend takes it" },
    Row { verb: "run", flag: Some("--group-add"), status: NoneStatus, note: "the runtime grants no supplementary groups; --user names the identity instead (TODO/interpose.md T-0711)" },
    Row { verb: "run", flag: Some("--health-cmd, --health-interval, --health-retries, --health-start-interval, --health-start-period, --health-timeout"), status: NoneStatus, note: "there is no daemon to run health checks; `ps` reads the container table" },
    Row { verb: "run", flag: Some("--no-healthcheck"), status: Native, note: "podvm runs no health check of an image (no daemon runs one), so a run has none with or without this flag" },
    Row { verb: "run", flag: Some("--cidfile"), status: NoneStatus, note: "a detached run prints its id on stdout and the record keeps it; no cidfile is written" },
    Row { verb: "run", flag: Some("--detach-keys"), status: NoneStatus, note: "there is no attach session to detach keys from" },
    Row { verb: "run", flag: Some("--log-driver"), status: Stub, note: "json-file accepted and changes nothing: the payload's output is captured into one interleaved file per container either way, raw bytes rather than JSON (TODO/supervise.md T-0605). Any other driver is refused naming it, and --strict refuses" },
    Row { verb: "run", flag: Some("--log-opt"), status: NoneStatus, note: "no log driver takes options here: one file per container (TODO/supervise.md T-0605)" },
    Row { verb: "run", flag: Some("--stop-signal"), status: NoneStatus, note: "stop always sends SIGTERM then SIGKILL after the bounded grace; no per-container stop signal is stored. docker's default (SIGTERM, TERM or 15) is accepted and changes nothing" },
    Row { verb: "run", flag: Some("--stop-timeout"), status: NoneStatus, note: "the stop grace is `stop -t` (default 10); `run` carries no per-container timeout. docker's default (10) is accepted and changes nothing" },
    Row { verb: "run", flag: Some("--sysctl"), status: NoneStatus, note: "the payload shares the host's namespaces, so a per-container sysctl would be a host sysctl; none is applied" },
    Row { verb: "run", flag: Some("--disable-content-trust"), status: NoneStatus, note: "podvm reads no signature of docker content trust (Notary), and it always verifies the digest of each blob (TODO/extract.md T-1315). docker's default (true: no signature check) is accepted and changes nothing; false is refused" },
    Row { verb: "run", flag: Some("--init"), status: Degraded, note: "held where the run has a PID namespace (the namespace rung): its PID 1 is podvm's init, which forwards each signal to the payload and reaps each process that the namespace orphans, so podvm adds no second init. It reaps an orphan of the payload at once, in a foreground run and in `run -d` (OR-B40-05). A rung with no PID namespace and each guest tier refuse it by name (TODO/cli.md T-2087)" },
    // ------------------------------------------------------ exec's own flags
    Row { verb: "exec", flag: Some("-e, --env"), status: Native, note: "repeatable; a later one wins over the environment that the container started with; -e NAME takes the caller's value" },
    Row { verb: "exec", flag: Some("--env-file"), status: Native, note: "as in run: KEY=VALUE lines, repeatable, at the flag's position; a secret stays out of the argv of podvm (PodUtils/podrunner#277)" },
    Row { verb: "exec", flag: Some("--env-file0"), status: Native, note: "as in run: NUL-ended KEY=VALUE entries, so a value can hold a newline (PodUtils/podrunner#300, T-1971)" },
    Row { verb: "exec", flag: Some("-w, --workdir"), status: Native, note: "chdir inside the new root, after the chroot" },
    Row { verb: "exec", flag: Some("--platform"), status: Native, note: "which platform of a multi-platform image to enter" },
    Row { verb: "exec", flag: Some("-t, --tty"), status: Degraded, note: "as run -t: a pty of the host's /dev/ptmx as the command's 0, 1 and 2, relayed, with stdin only under -i, and the controlling terminal of the command, which leads a session of its own, under -i (T-2043, T-2171). a Linux guest of the machine tier opens a pty of its own devpts for the command, with the window of the host terminal (T-2043). REFUSED BY NAME where /dev/ptmx is unusable (T-0503), and in a Windows guest or an instance of the incus tier, whose exec channel carries no terminal" },
    Row { verb: "exec", flag: Some("-i, --interactive"), status: Native, note: "stdin goes to the command only with -i, as docker's: with no -i the command reads the end of input (/dev/null), and with -t and no -i the pty takes no input (TODO/cli.md T-2180, T-2043); -i with -t needs a terminal on stdin, else \"the input device is not a TTY\" and exit 1, as docker (decision C35, T-2070); on --podvm-tier=incus the piped stdin goes to the command (T-2080); a Linux guest of the machine tier gets stdin in frames on its exec port, to its end (T-2043); a Windows guest takes no stdin" },
    Row { verb: "exec", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "exec", flag: Some("-d, --detach"), status: NoneStatus, note: "not implemented: an exec podvm does not watch has no exit code to report, which is the state T-0604 exists to avoid" },
    Row { verb: "exec", flag: Some("-u, --user"), status: Degraded, note: "as in run: faked through the interposer identity memo for a reachable payload (T-0711)" },
    Row { verb: "exec", flag: Some("--add-host"), status: Native, note: "name:ip, appended to the /etc/hosts the completion layer writes (T-0403)" },
    Row { verb: "exec", flag: Some("--no-source-fixup"), status: Native, note: "as in run: leave the image's package sources as extracted, undo an earlier rewrite, and send no HEAD to the hosts of the sources (T-0411, T-1931)" },
    Row { verb: "exec", flag: Some("--no-host-cas"), status: Native, note: "as in run: leave the image's own trust store alone (T-0407)" },
    Row { verb: "exec", flag: Some("--no-steps"), status: Native, note: "as in run: run no command inside the rootfs before the command asked for (T-0412)" },
    Row { verb: "exec", flag: Some("--strict"), status: Native, note: "as in run: refuse rather than re-enter where anything safety-relevant is Degraded or Stub; substitutions warn and --strict=all refuses every difference (T-0804, T-1415)" },
    Row { verb: "exec", flag: Some("-q, --quiet"), status: Native, note: "as in run: force the banner off (TODO/cli.md T-1416)" },
    Row { verb: "exec", flag: Some("--verbose"), status: Native, note: "as in run: print the banner, long-only (TODO/cli.md T-1416)" },
    Row { verb: "exec", flag: Some("--unsafe-host-paths"), status: Native, note: "as in run: userland rung only, opt into the pass-through with no PODVM_MAPS anchoring, and admit a static payload to the memfd family where chroot is denied (TODO/enter.md T-1407, T-1648)" },
    Row { verb: "exec", flag: Some("--podvm-tier"), status: Native, note: "as in run: machine and pvm select the machine tier (T-2112), and incus runs the command in a running instance of podvm in incus, with its exit code, its output as it comes, the stdin of -i, the environment and the working directory of the run under -e and -w, and a signal of podvm forwarded to it (T-1722, T-2080); emulate, syscall and runsc are refused as flags of exec; exec in a container whose run took the syscall tier enters that tier (T-1935); with no flag the ladder selects, or incus where tier = incus is configured and the name is an instance of podvm in incus (T-1302, T-1722)" },
    Row { verb: "exec", flag: Some("--podvm-qemu-arg"), status: Native, note: "as in run: machine tier only and refused elsewhere, one emulator token per occurrence, repeatable, never split (T-1302)" },
    Row { verb: "exec", flag: Some("--podvm-mem"), status: Native, note: "as in run: machine tier only and refused elsewhere, the guest memory in bytes with an optional K/M/G/T suffix, judged against the RLIMIT_FSIZE ceiling before anything starts (T-1305)" },
    // ------------------------------------------------------ pull's own flags
    Row { verb: "pull", flag: Some("--platform"), status: Native, note: "a bare word is an architecture, as docker reads it" },
    Row { verb: "pull", flag: Some("--insecure-registry"), status: Native, note: "docker's daemon option of the same name, with its meaning" },
    Row { verb: "pull", flag: Some("--tls-verify"), status: Native, note: "podman's flag and podman's meaning" },
    Row { verb: "pull", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "pull", flag: Some("-a, --all-tags"), status: Native, note: "fetch every offered tag of a bare repository; a tag on it is refused; a tag with no manifest for this platform is named and skipped (TODO/cli.md T-1331)" },
    Row { verb: "pull", flag: Some("-q, --quiet"), status: Native, note: "per-layer transcript goes nowhere; errors still reach stderr (TODO/cli.md T-1331)" },
    // ---------------------------------------------------- images' own flags
    Row { verb: "images", flag: Some("--format"), status: Native, note: "docker's templates: fields, `json`, `table` with a header and aligned columns, range, if and with with else and end, true and false, index, join, upper, lower, len, println, | and ( ), through the crate pod-gotmpl of podcrates. A variable, printf, eq and each other function are refused by name with exit 1 (TODO/cli.md T-2087)" },
    Row { verb: "images", flag: Some("-q, --quiet"), status: Native, note: "image IDs only, the same as --format '{{.ID}}'" },
    Row { verb: "images", flag: Some("--digests"), status: Native, note: "show the DIGEST column" },
    Row { verb: "images", flag: Some("--no-trunc"), status: Native, note: "print full IDs and digests" },
    Row { verb: "images", flag: Some("-a, --all"), status: Stub, note: "accepted for parity: podvm stores no intermediate images, so every image is already listed" },
    Row { verb: "images", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "images", flag: Some("-f, --filter"), status: Native, note: "caller-side predicate: name=<substring> over repository and tag, and label=KEY[=VALUE] over the labels of the image (TODO/cli.md T-1331, T-1695)" },
    // ------------------------------------------------------- the rest's flags
    Row { verb: "rmi", flag: Some("-f, --force"), status: Stub, note: "accepted for parity. podvm never prompts, so there is no confirmation to suppress, and it refuses a held image whether or not this is given" },
    Row { verb: "rmi", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "inspect", flag: Some("-f, --format"), status: Native, note: "the template language of `images --format`, with no `table`; `.` is the document of plain `inspect`" },
    Row { verb: "inspect", flag: Some("--podvm-tier"), status: Native, note: "podvm's own: incus inspects an instance of podvm in incus: JSON, or --format with .Id .Name .Image .State .State.Status .State.Running .State.ExitCode .Status .Running .ExitCode .Created .Cmd .EnteredRung .CpuSeconds .PeakMemoryBytes .OomKills .RootDiskBytes .RootDiskLimitBytes; with no flag, tier = incus in $store/config routes a name that is an instance of podvm in incus (TODO/machine.md T-1722). A stopped instance gives the usage that its init wrote at the end of its command (TODO/machine.md T-2076); .RootDiskBytes and .RootDiskLimitBytes are disk.root.usage and disk.root.total of a running instance (TODO/machine.md T-2114)" },
    Row { verb: "inspect", flag: Some("--verbose"), status: Native, note: "podvm's own, with --podvm-tier=incus: says on stderr why a value of .CpuSeconds .PeakMemoryBytes .OomKills .RootDiskBytes .RootDiskLimitBytes is a dash; without it, it says on stderr why .UnpackedBytes of an image is a dash (TODO/machine.md T-2076, TODO/image.md T-2104)" },
    Row { verb: "inspect", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "verify", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "extract", flag: Some("--force"), status: Native, note: "extract again over an existing rootfs" },
    Row { verb: "extract", flag: Some("--platform"), status: Native, note: "which platform, where the store holds more than one" },
    Row { verb: "extract", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "probe", flag: Some("--json"), status: Native, note: "the findings as one JSON document on stdout" },
    Row { verb: "probe", flag: Some("--rows"), status: Native, note: "every probe as one row, in the format verification/probe emits" },
    Row { verb: "probe", flag: Some("--strict"), status: Native, note: "exit non-zero below the namespace rung, so a caller gates without parsing" },
    Row { verb: "probe", flag: Some("--cached"), status: Native, note: "serve $store/probe.json (probe-userns.json in a user namespace of its own) where its key still holds" },
    Row { verb: "probe", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    // ⭐ TODO/milestones.md T-1112. The one verb with no docker equivalent
    // at all: a disposable Windows guest, which is a disk image rather than
    // an OCI rootfs, so it is stated separately instead of folded into `run`.
    Row { verb: "windows", flag: Option::None, status: Native, note: "podvm's own verb, with no docker equivalent: doctor, fetch, setup and run for a disposable Windows guest booted under the machine tier's own profile. The guest is a disk image and the command is one cmd.exe line" },
    Row { verb: "windows", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "windows", flag: Some("--image"), status: Native, note: "the Windows disk image to boot, or for fetch the path to write the download to; a path, not a registry reference" },
    Row { verb: "windows", flag: Some("--url"), status: Native, note: "fetch: the base image to download; nothing is fetched unless this names an origin and no Windows image is ever redistributed" },
    Row { verb: "windows", flag: Some("--sha256"), status: Native, note: "fetch: the pinned digest; without it the download is bounded but unverified, and a mismatch removes the file rather than keeping it" },
    Row { verb: "windows", flag: Some("--max-bytes"), status: Native, note: "fetch: the download ceiling, never above RLIMIT_FSIZE; judged against the declared length before the transfer and against the arriving bytes during it" },
    Row { verb: "windows", flag: Some("--podvm-mem"), status: Native, note: "guest memory in bytes. RLIMIT_FSIZE does not gate it: QEMU's guest memory here is anonymous and the overlay is sparse, so no memory backing file is written; the ceiling binds the download (--max-bytes) (T-1692)" },
    Row { verb: "windows", flag: Some("--podvm-cpus"), status: Native, note: "guest cpus" },
    Row { verb: "windows", flag: Some("--podvm-timeout"), status: Native, note: "how long a run may take before the guest is stopped; a timeout is a refusal, never an empty success" },
    Row { verb: "windows", flag: Some("--podvm-qemu-arg"), status: Native, note: "one extra emulator argument, appended last so a caller can override a default the driver set" },
    Row { verb: "windows", flag: Some("--guest"), status: Native, note: "dos or windows: FreeDOS from its base cache with one typed line, or the disk image with the autostarted agent. Default windows" },
    // ⭐ TODO/podssh.md T-1404. The machine group: podman parity for a
    // guest podvm itself runs. `ssh` is the only member: it boots a
    // disposable Linux guest from the named kernel and initramfs and runs
    // one SSH command in it, reporting the guest command's exit code.
    Row { verb: "machine", flag: Option::None, status: Native, note: "the machine group: ssh into a guest podvm runs (podman parity). ssh boots a Linux guest with an SSH server on its serial line and reports the guest command's exit code (TODO/podssh.md T-1404)" },
    Row { verb: "machine", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "machine ssh", flag: Option::None, status: Native, note: "podvm's own verb, with no docker equivalent: one SSH command in a Linux guest podvm boots, over the guest's serial line with a real ssh client; the exit code is the guest command's (TODO/podssh.md T-1404)" },
    Row { verb: "machine ssh", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "machine ssh", flag: Some("--kernel"), status: Native, note: "the guest kernel; a path that is not a file is refused, never replaced by another guest" },
    Row { verb: "machine ssh", flag: Some("--initramfs"), status: Native, note: "the guest initramfs, carrying the SSH server on its serial console and the account to log in as" },
    Row { verb: "machine ssh", flag: Some("--user-key"), status: Native, note: "the private key the guest authorises for --user" },
    Row { verb: "machine ssh", flag: Some("--user"), status: Native, note: "the guest account (default root)" },
    Row { verb: "machine ssh", flag: Some("--podvm-mem"), status: Native, note: "guest memory, judged against RLIMIT_FSIZE as the machine tier judges its own (T-1305)" },
    Row { verb: "machine ssh", flag: Some("--podvm-timeout"), status: Native, note: "how long the run may take before the guest is stopped; a timeout is a refusal, never an empty success" },
    Row { verb: "machine ssh", flag: Some("--podvm-qemu-arg"), status: Native, note: "one extra emulator argument, appended last so a caller can override a default the driver set" },
    // ⭐ TODO/podssh.md T-1404. The remote group: the verbs that act across
    // a machine boundary. `ssh` is the only member, brought from podvm
    // pull request 67 onto the transport main proves: serve registers with
    // the relay, connect is the operator's ProxyCommand, forward reaches
    // one fixed target with no relay.
    Row { verb: "remote", flag: Option::None, status: Native, note: "the remote group: ssh into a machine somebody else started, across a machine boundary. `ssh` is the only member (TODO/podssh.md T-1404)" },
    Row { verb: "remote", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "remote ssh", flag: Option::None, status: Native, note: "podvm's own verb, with no docker equivalent: ssh across a machine boundary, with a real ssh client on the operator side. The agent registers with `podvm remote ssh serve` and opens no listening socket; the operator reaches it with `podvm remote ssh connect` as an ssh ProxyCommand, or reaches one fixed target with `forward`. `remote` is a namespace, and `podvm ssh` is refused with this row in the message rather than as an unknown command (docs/decisions/remote-verb.md)" },
    Row { verb: "remote ssh", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "remote ssh", flag: Some("--relay"), status: Native, note: "serve and connect: the relay origin both sides dial out to; nothing here listens" },
    Row { verb: "remote ssh", flag: Some("--name"), status: Native, note: "serve and connect: the pair name registered on the relay" },
    Row { verb: "remote ssh", flag: Some("--node-token"), status: Native, note: "serve: the token that registers the pair name" },
    Row { verb: "remote ssh", flag: Some("--connect-token"), status: Native, note: "connect: the token that opens a session on the pair name" },
    Row { verb: "remote ssh", flag: Some("--server"), status: Native, note: "serve: the SSH server command per session; the default is probed before it serves" },
    Row { verb: "remote ssh", flag: Some("--once"), status: Native, note: "serve: exit after the first relay socket ends" },
    Row { verb: "remote ssh", flag: Some("--ready-wait"), status: Native, note: "connect: how long to wait for the far end's ready before failing loud" },
    // ------------------------------------------------ the lifecycle's flags
    Row { verb: "ps", flag: Some("-a, --all"), status: Native, note: "list containers that are not running too" },
    Row { verb: "ps", flag: Some("-q, --quiet"), status: Native, note: "ids only" },
    Row { verb: "ps", flag: Some("--no-trunc"), status: Native, note: "print full container ids" },
    Row { verb: "ps", flag: Some("--all-stores"), status: Native, note: "podvm's own: the containers of each other store of the caller too (the roots that PODVM_STORE, XDG_DATA_HOME and HOME name, and the stores that the verbs of the caller used), with the column STORE first, as kubectl's --all-namespaces; a store that cannot be read gives one line and exit 125, and the other rows still come out (TODO/cli.md T-2289)" },
    Row { verb: "ps", flag: Some("--format"), status: Native, note: "the template language of `images --format`, with `table` and `json`" },
    Row { verb: "ps", flag: Some("--podvm-tier"), status: Native, note: "podvm's own: incus acts on the instances of podvm in incus (the label user.podvm), never on another instance. With no flag, tier = incus in $store/config routes a name that is an instance of podvm in incus (TODO/machine.md T-1722)" },
    Row { verb: "ps", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "ps", flag: Some("-f, --filter"), status: Native, note: "caller-side predicate: name=<substring> over name and id prefix, and label=KEY[=VALUE] over the labels of --label (TODO/cli.md T-1331, T-1695)" },
    Row { verb: "stop", flag: Some("-t, --time, --timeout"), status: Native, note: "seconds between SIGTERM and SIGKILL. Default 10; 0 sends SIGKILL at once, as docker does (T-1691); a kill is reported on stderr" },
    Row { verb: "stop", flag: Some("--podvm-tier"), status: Native, note: "podvm's own: incus acts on the instances of podvm in incus (the label user.podvm), never on another instance. With no flag, tier = incus in $store/config routes a name that is an instance of podvm in incus (TODO/machine.md T-1722)" },
    Row { verb: "stop", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "kill", flag: Some("-s, --signal"), status: Native, note: "by name or number. refused: An unknown one is refused rather than defaulted: sending the wrong signal is not something a caller can notice" },
    Row { verb: "kill", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "kill", flag: Some("--podvm-tier"), status: Native, note: "podvm's own: incus sends the signal (SIGKILL where -s gives none) to the command of an instance of podvm in incus by podvm in the instance, and prints the name; an instance that does not run is refused with exit 1. With no flag, tier = incus in $store/config routes a name that is an instance of podvm in incus (TODO/cli.md T-2087)" },
    Row { verb: "rm", flag: Some("-f, --force"), status: Native, note: "kill a running container before removing it" },
    Row { verb: "rm", flag: Some("-v, --volumes"), status: Stub, note: "accepted for parity: podvm has no named or anonymous volumes, so there are none to remove; a -v HOST:GUEST source is the host's own directory, which docker's rm -v keeps too (TODO/enter.md T-1653)" },
    Row { verb: "rm", flag: Some("--podvm-tier"), status: Native, note: "podvm's own: incus acts on the instances of podvm in incus (the label user.podvm), never on another instance. With no flag, tier = incus in $store/config routes a name that is an instance of podvm in incus (TODO/machine.md T-1722)" },
    Row { verb: "rm", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "logs", flag: Some("--podvm-tier"), status: Native, note: "podvm's own: incus acts on the instances of podvm in incus (the label user.podvm), never on another instance. -f follows the log until the instance stops. With no flag, tier = incus in $store/config routes a name that is an instance of podvm in incus (TODO/machine.md T-1722)" },
    Row { verb: "logs", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "logs", flag: Some("-f, --follow"), status: Native, note: "follows the container's log file with a bounded poll and exits after the container ends" },
    Row { verb: "logs", flag: Some("--tail"), status: Native, note: "prints the last N lines of the captured file (`--tail N` or `--tail=N`, 0 prints nothing), then follows where `-f` is given instead of replaying the whole file (TODO/cli.md T-1337). `--tail all` is the whole log, as in docker (T-2061)" },
    Row { verb: "logs", flag: Some("--limit-bytes"), status: Native, note: "writes the first N bytes of the log and exits 0 (N from 1 to 9223372036854775807; 0, a sign, a letter or a larger N is refused). The log streams through one buffer of 64 KiB. With --tail, the first N bytes of the tail; with -f, the follow ends at N bytes. On --podvm-tier=incus podvm reads the file in pieces of 64 KiB, with no bound of its size (TODO/cli.md T-2046)" },
    Row { verb: "wait", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "wait", flag: Some("--podvm-tier"), status: Native, note: "podvm's own: incus waits until an instance of podvm in incus stops and prints the exit code of its command; an instance that never started has no exit code (exit 125), as a created container. With no flag, tier = incus in $store/config routes a name that is an instance of podvm in incus (TODO/cli.md T-2087)" },
    Row { verb: "start", flag: Some("-a, --attach"), status: NoneStatus, note: "known difference from docker: `start -a` is not implemented. `podvm start NAME`, then `podvm logs -f NAME` and `podvm wait NAME` give the same output and the exit code (TODO/cli.md T-2061)" },
    Row { verb: "start", flag: Some("--podvm-tier"), status: Native, note: "podvm's own: incus acts on the instances of podvm in incus (the label user.podvm), never on another instance. With no flag, tier = incus in $store/config routes a name that is an instance of podvm in incus (TODO/machine.md T-1722)" },
    Row { verb: "start", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "cp", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "tag", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "prune", flag: Option::None, status: Native, note: "removes untagged images, and tagged ones too with --all. Held or referenced ones are named and kept (T-0204, TODO/image.md T-1322). Invoke it as `image prune`" },
    Row { verb: "prune", flag: Some("-a, --all"), status: Native, note: "take tagged images too, where no container references or holds them" },
    Row { verb: "prune", flag: Some("-f, --force"), status: Stub, note: "accepted for parity: podvm never prompts, so there is nothing to suppress" },
    Row { verb: "prune", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "system", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "info", flag: Some("-f, --format"), status: Native, note: "the template language of `images --format`, with no `table`; a field that is a document is JSON to `json`, `range` and `index`" },
    Row { verb: "info", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "install-names", flag: Option::None, status: Native, note: "installs the docker and podman names as symlinks to this binary, refusing docker where a daemon answers unless --force (T-0803). Invoke it as `system install-names`" },
    Row { verb: "install-names", flag: Some("--dir"), status: Native, note: "install-names: where to put the symlinks. Default: the directory this binary is in" },
    Row { verb: "install-names", flag: Some("--force"), status: Native, note: "install-names: take the `docker` name even where a docker daemon answers, and replace a file that is not already a link to this binary" },
    Row { verb: "install-names", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "abi", flag: Option::None, status: Native, note: "answers whether an object may be preloaded into a libc payload (T-0709). Invoke it as `system abi`" },
    Row { verb: "abi", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    Row { verb: "df", flag: Option::None, status: Native, note: "disk usage: one row per image with stored and extracted bytes, container counts, and what `image prune` would reclaim; accounting never fails the verb (T-1337). Invoke it as `system df`" },
    Row { verb: "df", flag: Some("-h, --help"), status: Native, note: "prints this verb's usage and exits 0" },
    // ⭐ TODO/cli.md T-0803. The names podvm answers to are rows here for the
    // same reason every flag is: a surface with no row is a surface nobody
    // documented, and `names.rs` asserts these exist.
    Row { verb: "docker", flag: Option::None, status: Degraded, note: "podvm answers to the `docker` name on PATH through argv[0], and says so in the banner. It REFUSES to install that name where a working docker daemon is reachable, unless --force (T-0803)" },
    // TODO/cli.md T-2250 (QA-B43-04): docker's global flags, before the verb (`names::global`).
    Row { verb: "docker", flag: Some("-D, --debug"), status: Stub, note: "a global flag of docker, before the verb: accepted and changes nothing, as podvm has no daemon to debug; `run --verbose` prints the banner" },
    Row { verb: "docker", flag: Some("-l, --log-level"), status: Stub, note: "a global flag of docker, before the verb: debug, info, warn, error or fatal is accepted and changes nothing, as podvm has no daemon log; each other value is refused" },
    Row { verb: "docker", flag: Some("-H, --host, -c, --context"), status: NoneStatus, note: "a global flag of docker, before the verb: podvm has no daemon and reaches none, so the verb runs on this machine (`podvm remote ssh` reaches another). docker's default context (default) is accepted and changes nothing" },
    Row { verb: "docker", flag: Some("--config"), status: NoneStatus, note: "a global flag of docker, before the verb: podvm reads the credentials of $HOME/.docker/config.json and $XDG_RUNTIME_DIR/containers/auth.json; set HOME to read another" },
    Row { verb: "docker", flag: Some("--tls, --tlsverify, --tlscacert, --tlscert, --tlskey"), status: NoneStatus, note: "a global flag of docker, before the verb: podvm has no daemon to reach over TLS. docker's default (false) of --tls and --tlsverify is accepted and changes nothing" },
    Row { verb: "podman", flag: Option::None, status: Degraded, note: "podvm answers to the `podman` name on PATH through argv[0], and says so in the banner (T-0803)" },
];

mod defaults; // TODO/cli.md T-2250 (QA-B43-04, QA-B43-06)
pub use defaults::*;
mod lookup;
pub use lookup::*;
#[cfg(test)]
mod api_tests;
#[cfg(test)]
mod docker_tests; // TODO/cli.md T-2250 (QA-B43-06)
#[cfg(test)]
mod filter_tests;
#[cfg(test)]
mod tests; // TODO/cli.md T-1745 // PodUtils/podvm#479, #488, #492
