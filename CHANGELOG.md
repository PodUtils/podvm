# Changelog

Current behavior and limits are in [README](README.md) and
[Limits](docs/limits.md). Task status is in [INDEX](TODO/INDEX.md).
Earlier repository change records are retained in
[the captured changelog](docs/history/CHANGELOG.md-before-2026-09-30.txt).
They describe their recorded revision, not the current build.

## Unreleased

### The user's `config.toml`, `extends`, `[caps]`, `[setup]` and `podvm box provision`, 2026-12-10

Record: T-2274, T-2309, T-2310.
Deployed: not deployed; no version change.

`podvm box` reads the user's `config.toml`
(`$XDG_CONFIG_HOME/podvm/config.toml`, else
`~/.config/podvm/config.toml`) as strictly as `.podvm.toml`: an unknown
key, a bad value, a link, a file that others can change and a file over
64 KiB each give one line and exit 125, and no box is made. Its `[caps]`
(`max_cpus`, `max_memory`) clamps the size of each box with one line;
its `[os]`, `[box]`, `[env]` and `[limits]` are the defaults of each box;
its `[profile.NAME]` tables are the profiles that `extends = "NAME"` of a
`.podvm.toml` takes (at most 8 deep, no cycle). The order: the flags,
`.podvm.toml`, the `extends` chain, the user's defaults. `[setup]` of a
`.podvm.toml` (`run`, `needs`, `timeout`) runs in a new box only with
`--trust-repo` or a directory of `setup.trusted_repos`; a command that
fails undoes the make with one line and exit 125. `podvm box provision
[NAME]` runs the `[setup]` of the record again. The output goes to
`boxes/NAME.setup.log` (mode 0600). `podvm doctor` prints `box config:`,
and `--json` has the key `config` with the source of each value. The
record of a box has schema 6.

### The isolation grade of a run, `ipv6=off` on the brokered NIC, and the commas of each QEMU value, 2026-12-10

Record: T-2113, T-1959.
Deployed: not deployed; no version change.

`podvm probe --json` gives `isolation_grade` (the rung that a run with no
tier flag enters) and `tiers.machine.isolation_grade` (one grade for each
NIC of a guest); `--report` gives `isolation_grade`, and `podvm inspect`
gives `IsolationGrade`. The words are those of `pod_hostprobe::ladder`.
Each host rung is `cooperative_only`: the namespace rung opens no network
and no IPC namespace and has no seccomp filter yet, and runsc runs with
the network of the host. A guest of the machine tier has the grade of its
accelerator only with `--podvm-net none` or `--network broker`; with the
default NIC it is `cooperative_only`. The brokered NIC of the machine tier
takes `ipv6=off` beside `restrict=on` where the QEMU takes it, and one
line names a QEMU that does not. Each socket path of a QEMU option
(`-chardev`, `-qmp`, `-serial`, `-vnc`) now doubles its commas, as the
disk, data and 9p paths did, so a `TMPDIR` or a store path with `,id=evil`
adds no option.

### The data of a box: `box.persist`, `rm --keep-data`, `volumes`, `rebuild`, 2026-12-10

Record: T-2306, T-2310, T-2274, T-2110.
Deployed: not deployed; no version change.

`podvm box` keeps the data of a box apart from its container or guest:
`box.persist` of `.podvm.toml` (default `["~"]`, the home `/root`) gives
one part for each path under `~`, in the store under `box-data/NAME/`: a
data disk of `podvm disk create` that `--disk` attaches on the machine
tier, or a directory that `-v` binds on another rung. `box.persist_size`
sets the size of a new disk (default 8 GiB, at most a quarter of the free
space). `podvm box rm --keep-data` keeps the data, and the next make of
the name takes it; `podvm box volumes [NAME]` lists it; `podvm box
rebuild [NAME] [--image IMAGE]` makes the container or guest again from
the record and keeps it. A full disk and a part of another user are
refused with one line and exit 125. The record of a box has schema 5.

### Fixed: `exec` waits for the exec port of a new guest, and a guest that a signal ends leaves no files, 2026-12-10

Record: T-2320.
Deployed: not deployed; no version change.

`podvm run -d` of the machine tier returns when the emulator runs, and the
emulator makes the exec port of the guest later. A `podvm exec` directly
after it (the first `podvm box` after a fetch of the store QEMU) exited 125
with "No such file or directory". Now `exec` waits for the port while the
emulator runs, for at most 60 s. Where the port does not come, its line
says that the guest ended (with the end of the record or the last line of
`keeper.log`) or that the emulator runs and made no port; the exit code
stays 125. A keeper that a signal ends before its guest takes signals
(`podvm box rm` or `podvm stop` during the boot) now ends the emulator and
removes `/tmp/podvm-guest-*.err`, `.chd` and the run directory.

## 0.2.0-beta.45 (2026-12-10)

### Known gaps: what the checks of 0.2.0-beta.45 prove, and what stays open, 2026-12-10

Record: T-2319, T-2318, T-2317, T-2316, T-2315, T-2312, T-2310, T-2309, T-2308, T-2307, T-2306, T-2304, T-2303, T-2296, T-2286, T-2279, T-2274, T-2265, T-2110.
Deployed: version 0.2.0-beta.45.

What the checks of this beta prove: the gate, `workloads.yml`, the
nightly trial and `arm.yml` on `9a072f9` (the candidate) and the gate on
the version commit; `kvm.yml` `only=guest` on `0c51b38` (the default NIC
of a guest has no answer at 10.0.2.2, T-2296), `only=incus` with
experiment 479 in five runs in a row (T-2304), `only=init` with
experiment 521 on `be4c913` and `4ef3014` (a box under KVM),
`only=install` on `7573e4f` (both rows of the Windows install); the
KVM halves of the box on test machines of the fleet (T-2307, T-2309,
T-2312, T-2317); `colab.yml` on `ec5a196`, which also runs a run of host
root with its range under Docker's default seccomp profile (T-2318,
T-2286); the data disks under TCG (T-2110); the integration tests as uid
1000 (60 binaries, on `9a072f9`); the eighteenth outside pass on
`9a072f9` (T-2319), as uid 1000 on a test machine that holds no
checkout: no P0 and no P1. That pass was blind by its brief, not by its
tools (the tester could reach the host of the checkout).

Each open fault that a user can meet:

- `podvm exec` into a running run of host root with its subordinate
  range (`PODVM_USERNS_RANGE`) is refused with one line: pod-enter keeps
  the ids of the caller at a join (T-2286, COORD-335, #826).
- Where `pivot_root` gives EPERM (Docker's default seccomp profile), a run
  with the range of host root moves the root mount in place of the pivot:
  on Linux 6.8 and later the payload can list the mounts of the host
  (paths, types and sources; no file content). The banner says so
  (T-2318). A run of uid 0 with no range still exits 125 there.
- On a host that refuses a fresh procfs (an AppArmor profile, as on
  Colab), a namespace run goes on with no `/proc` and one line; the banner
  says `proc: unchecked`, because pod-enter gives the outcome of the
  `/proc` step after the banner (T-2285, T-2287, COORD-333, #823).
- `podvm box`: incus and runsc are not routes of a box (T-2307); the
  first box with no `--image` fetches the agent-box image of podos (about
  580 MiB, T-2308); `box cp` is refused for a box of the machine tier
  (T-2319); `ssh`, `url`, `expose`, `rebuild`, `volumes` and `rm
  --keep-data` are not there yet (T-2310).
- A data disk (`run --disk`) serves the machine tier only, needs the root
  disk of the image (not the initramfs root), and reaches the disk at the
  `sync` of the end of the run: there is no `stop --sync` yet (T-2110).
- A Windows install under KVM ends at times in the second stage of Setup;
  the line names the exit status or signal of the emulator (T-2265).
- docker differences: the namespace rung has no network namespace of its
  own (`--network none` and `bridge` are refused, T-2113); `/tmp` is a
  tmpfs of each run, also under `--read-only`; `-t` with `-d` is refused;
  `-p` serves a detached Windows guest only; `--mount`, named volumes,
  `--restart`, `start -a`, `exec -d`, `build` and `compose` are refused
  with 125 and a reason; `--memory`, `--cpus` and `--pids-limit` need a
  delegated cgroup2 subtree on the rungs; `save` and `load` take one
  image in an OCI layout; a missing operand exits 1, not 125.

### Fixed: the findings of the eighteenth outside pass, 2026-12-10

Record: T-2319.
Deployed: not deployed; no version change.

- The probe cache measures again where `/dev/kvm` now opens and the cache
  says that it did not, or the reverse (a new group of the caller, a
  module that loaded). `podvm box` then sees the KVM rung. `podvm probe`
  writes its answer to the cache.
- `podvm pull` prints `Pulling from` only after the registry gave the
  manifest: a name that does not resolve prints its error line only.
- `podvm disk ls` prints aligned columns with sizes such as `64.0 MiB`.
- `podvm box cp` of a box of the machine tier exits 125 with one line
  that names the directory that the guest shares with the host.

### Added: persistent data disks of the machine tier, 2026-12-10

Record: T-2110 (PodUtils/podvm#712, requirement 1), partial.
Deployed: not deployed; no version change.

- `podvm disk create NAME|PATH --size SIZE [--fs ext4]` writes a sparse
  ext4 disk with no `mkfs` and no root: NAME into the store
  (`disks/NAME.img`), PATH as a new file. `podvm disk ls [-q]` lists the
  disks of the store; `podvm disk rm NAME...` removes them.
- `run --podvm-tier=machine --disk SRC:GUEST[:ro]` attaches the disk as a
  virtio disk. `podvm guest-root` mounts it at GUEST before the init of
  the run or of the image (systemd), and a file that the guest writes
  there stays for the next run. `:ro` mounts a snapshot read-only (EROFS;
  the file does not change).
- A run holds a lock of each disk: one writer, or readers only. A second
  run that breaks the rule, `disk rm` of a disk in use, a file that is no
  ext4 disk of the caller and a guest with its root in the initramfs exit
  125 with one line. Each other tier refuses `--disk` by name.

### Changed: the range of host root goes to the plan of pod-enter, 2026-12-10

Record: T-2286 (PodUtils/podvm#799), partial; T-2318 (PodUtils/podvm#809
ask 2), partial.
Deployed: not deployed; no version change.

- A caller that is host root with `PODVM_USERNS_RANGE=1` or
  `=START:COUNT` keeps its own store and `HOME`: podvm opens no user
  namespace of its own, and gives the range to pod-enter, which maps
  `0 START COUNT` for the payload only. A store or a home of host root
  no longer turns the range off.
- `run -d`, `create`, `start` and `restart` with the value work (they
  stopped with exit 125). The record keeps the range, so `start` and
  `restart` need no value. `inspect` says `mapped (0 -> START, COUNT
  ids)`.
- A foreground run with a volume enters the namespace rung with the range
  (pod-enter binds the volume), where it entered the loader family.
- `-u UID` runs as host uid START+UID under the lock of T-2279; a UID
  outside the range stops the run with one line and exit 125.
- The tree of such a container goes to the range before the entry, and a
  `podvm cp` into it gives its files to the range.
- Where `pivot_root` gives `EPERM` (Docker's default seccomp profile),
  such a run enters the namespace rung by the moved root of pod-enter,
  where it exited 125. The banner names the accepted risk in the line
  `moved root: ...`.
- Not covered: `exec` into a running run with the range (`docs/limits.md`).
- The verbs of the store with the value are verbs of host root, as with
  no value.

### Changed: podcrates `v0.93.0`, 2026-12-10

Record: T-2318 (PodUtils/podcrates#335), partial.
Deployed: not deployed; no version change.

- `/etc/hostname` and `/etc/hosts` of the runsc and unkernel tiers come
  from `pod-rootfs` (PodUtils/podvm#815). The lines of a regular
  `/etc/hosts` of the image stay, and a name that is not one word is
  refused.
- `podvm man` pages with the pager of `pod-manual`: `PAGER`, else `less`
  with a `TERM`, else a built-in pager, only where stdin and stdout are
  terminals. A `PAGER` that cannot start gives one line, and the text
  follows with no pager.
- The row `machine-kvm` of `podvm doctor` names whether this host can
  load `kvm_pvm` (evidence `pvm_host`), and its fix names what is
  missing where `/dev/kvm` is refused.
- The kernels of podos are the release `podos-20261209-20df62d`.
- The release `podvm` links one copy of `curve25519-dalek`
  (`ed25519-dalek` 3); it is 32 768 bytes smaller on the cloud host.
- Not changed in this take: where `pivot_root` gives `EPERM` (Docker's
  default seccomp profile), a run of host root with `PODVM_USERNS_RANGE`
  still exited 125. The entry above (T-2286) changes it.

### Added: `podvm box up`, `new`, `attach` and `stat`, 2026-12-10

Record: T-2310 (PodUtils/podvm#783), partial.
Deployed: not deployed; no version change.

- `podvm box up [NAME]` makes the box of the current directory, or starts
  it where it stopped, runs no command, and prints NAME. It takes the
  flags of `podvm box`.
- `podvm box new [NAME]` makes a box of the current directory with a new
  name, also where the directory has a box. A name that the store holds
  is refused with exit 125, and the store does not change. With no NAME,
  the name is the first free one of `NAME-2` to `NAME-99`.
- `podvm box attach [NAME]` gives `/bin/sh` in the box on the terminal
  (`podvm exec -i -t`). With no terminal on stdin and stdout, it exits
  125. A box that `podvm box stop` stopped is refused, as by `box exec`.
- `podvm box stat [NAME]` prints the record of the box as one JSON
  document, with `state` and `isolation_grade`.

### Fixed: a box on a KVM host with no QEMU takes `machine/kvm`, and `inspect` of a guest gives its size, 2026-12-10

Record: T-2317, done; T-2309, partial.
Deployed: not deployed; no version change.

- `podvm box` and the `box` lines of `podvm doctor` count the pinned
  static QEMU of the store where `/dev/kvm` opens and the host has no
  QEMU. A new box on `machine/kvm` fetches it before the guest starts,
  with the lines of `podvm run`. Where the fetch fails, the line of
  `machine/kvm` names the failed fetch, and the box takes the next rung
  or is refused by its trust (exit 79) or its profile (exit 80).
- The `selected:` line of `podvm doctor` does not change: `podvm run`
  with no tier flag never takes the machine tier.
- `podvm inspect` of a guest of the machine tier gives docker's
  `HostConfig.Memory` (bytes) and `HostConfig.NanoCpus`; a container
  gives null for both. The record of a machine keeps `cpus`.

### Added: the profile of a box, `--kernel` and `--allow-emulation`, exit 80, 2026-12-10

Record: T-2312 (PodUtils/podvm#783), partial; T-2272, T-2307.
Deployed: not deployed; no version change.

- `podvm box --kernel own` takes only a rung with a kernel of its own
  (`machine/kvm`); `--allow-emulation` also admits `tcg`, `machine/pvm`
  and `uml`. `--kernel shared` (the default) admits each rung, as before.
  `.podvm.toml` takes `[box] kernel_policy` and `allow_emulation`; the
  flag goes over the file.
- Where `--kernel own` finds no admitted rung, podvm box exits 80 with
  one line for each admitted rung and its reason, and makes no box and no
  file. `--allow-degraded` does not cross the profile. A kept box on a
  rung that the profile of the call does not admit exits 80 too.
- With no emulation in the profile, a box on the machine tier runs with
  `PODVM_MACHINE_ACCEL=kvm`: a guest that cannot open `/dev/kvm` fails
  with its own error, not on TCG.
- The record of a box has schema 4 (`kernel_policy`, `allow_emulation`);
  an older record reads as `shared` with no emulation.
- `podvm doctor` gives one `box` line for each profile and each trust;
  `--json` adds `kernel_policy`, `allow_emulation` and `exit` to each
  `box` object. Exit 80 is in the exit table and the manual.

### Changed: the default image of a box is the agent-box image of podos, 2026-12-10

Record: T-2308 (PodUtils/podvm#783), done; T-2272, T-2306.
Deployed: not deployed; no version change.

- `podvm box` with no `--image` and no `[os] image` now runs
  `agent-box:debian13`, the agent-box image of the podos release that
  podvm pins (`podos-20261208-22f8048`), not `debian:trixie-slim`.
- Where the store does not have it, podvm box fetches `SHA256SUMS` and
  the OCI archive of the release with a lock and a resume, checks each
  file against its pin (SHA-256 and length) and the line of the archive in
  `SHA256SUMS`, loads the archive as `podvm load` does, and removes the
  fetched files. The store loads one set once: a later box loads nothing
  and dials nothing.
- `--bundle DIR` is the offline route: DIR holds the files of the set,
  podvm checks each one and dials nothing.
- A file that is missing or that is not its pin is refused with one line
  that names the file, the pinned and the found SHA-256, and exit 125,
  before the box is made.

### Fixed: `-u` runs a static payload where the range holds the ids, 2026-12-10

Record: T-2316, done; T-1757, T-2279.
Deployed: not deployed; no version change.

- `podvm run -u UID IMAGE /static-program` ran on no rung: podvm refused
  each payload that loads no interposer under `-u` with exit 125. On the
  namespace rung with a subordinate range that holds the ids, pod-enter
  changes the payload to them itself. Such a run now goes on there, in
  the foreground, with `run -d` and with `create`. Measured as uid 1000:
  a static probe with `-u 1234` prints `uid=1234 euid=1234`.
- Each other run keeps the refusal of T-1757 (exit 125, the same line): no
  range, a range that does not hold the ids, another rung, and `exec`.
- The `start` of a container of such a payload refuses with exit 125 and
  one line where its range does not hold the ids (for example
  `PODVM_USERNS_RANGE=0` at `start`).

### Added: the trust of a box and exit 79, 2026-12-10

Record: T-2307 (PodUtils/podvm#783), partial; T-2272, T-2273, T-2274.
Deployed: not deployed; no version change.

- `podvm box --trust untrusted` (or `trust = "untrusted"` in `[box]` of
  `.podvm.toml`) asks for the isolation grade `isolated_container` or
  stronger. Where no rung that a box takes has it, `podvm box` exits 79
  with one line for each stronger rung, its grade and why it is not
  available, and makes no box and no file. `--allow-degraded` takes the
  strongest rung with one line that names the gap. A kept box below the
  trust of the call exits 79 too. The default stays `trusted`.
- `podvm doctor` names the rung that a new box takes for each trust (the
  lines `box trusted:` and `box untrusted:`, the key `box` of `--json`),
  from the same ladder as `podvm box`. The facts of incus and runsc in
  that ladder are the rows of `doctor`.
- Exit 79 is in the exit table (`system info --format
  '{{json .ExitCodes}}'`, the case `below-trust`) and in the manual.

### Fixed: a setuid-root file of an image gives no euid 0 in a run with the range, 2026-12-10

Record: T-2279 (PodUtils/podvm#794), done; T-2220.
Deployed: not deployed; no version change.

- A run with the subordinate range of the caller gives its ids to
  pod-enter, which nests a user namespace with no uid 0 and a mount
  namespace before it changes to them (podcrates `v0.92.0`). So the
  kernel locks each mount of the run, and a setuid file of the caller or
  of the image gives no euid 0. Measured as uid 1000: a setuid probe that
  printed `euid=0` with `-u 1234` now prints `euid=1234`, with a `:ro`
  volume, `--read-only` and an overlay volume.
- `--read-only` and an overlay volume now take the range also for ids
  that are not 0, in place of a user namespace of one id.
- A static payload of the image's `USER` under a read-only mount runs; it
  was refused with exit 125. A static payload with `-u` stays refused
  (TODO/cli.md T-1757).

### Added: the size of a new box from the host, 2026-12-10

Record: T-2309, partial.
Deployed: not deployed; no version change.

- A new `podvm box` takes three quarters of the CPUs and of the memory
  that the host leaves (the cgroup limit of the caller counts), with a
  floor for a guest, where no flag and no `.podvm.toml` gives a value. A
  rung that cannot hold a limit gets none, with one line. The banner
  names the size. A guest of the machine tier now gets `--podvm-mem` and
  `--podvm-cpus` (T-2309).

### Changed: podcrates `v0.92.0`, 2026-12-10

Record: T-2315 (PodUtils/podcrates#328), partial; T-2203, T-2250, T-2285, T-2296.
Deployed: not deployed; no version change.

- The store QEMU is the release `podos-20261209-fdc1262` of PodUtils/podos.
  Its `-netdev user` accepts `host-loopback=off`, so the default NIC of a
  machine guest no longer reaches the loopback of the host
  (PodUtils/podvm#811).
- podvm links only the services of `pod-services` that it reads
  (`pod_services::id::NAME`, PodUtils/podvm#745). The release `podvm` is
  270 336 bytes smaller than at `686def2` on the cloud host.
- The census of `podvm probe` makes its device nodes in a private
  directory of `/tmp` and names a node that stays; podvm's own sweep of
  `/tmp` is removed (PodUtils/podvm#762).
- pod-enter binds the host's `/proc` at `EACCES` too, where the entry has
  no PID namespace. podvm says "no /proc", and `PODVM_PROC=require` stops
  the run, only where the payload gets no `/proc` (PodUtils/podvm#806).
- serde 1.0.230 in the locks.

### Added: `podvm box logs`, `restart` and `cp`, 2026-12-10

Record: T-2310 (PodUtils/podvm#783), partial.
Deployed: not deployed; no version change.

- `podvm box logs [NAME] [-f] [--tail N]` runs `podvm logs` for the box;
  `podvm box restart [NAME]` stops a box that runs and starts it, and
  clears the reason of a stop by its user; `podvm box cp SRC DST` runs
  `podvm cp` with one side `NAME:PATH` or `:PATH`, and refuses a box that
  `podvm box stop` stopped (TODO/cli.md T-2310).

### Added: `.podvm.toml`, the configuration of a repository for `podvm box`, 2026-12-09

Record: T-2274 (PodUtils/podvm#785), partial.
Deployed: not deployed; no version change.

- `podvm box` reads `.podvm.toml` in the current directory, or in the
  nearest parent up to the first directory with `.git`. The file gives
  the name of the box, the image (`[os] image`), binds under the
  repository (`[box] mounts`) and beside it (`[box] siblings`), the
  environment (`[env.set]`) and the limits (`[limits] memory`, `cpus`).
  Flags go over the file.
- The file is input from a stranger. It must be UTF-8 of at most 64 KiB
  with `schema = 1`. podvm refuses each key outside the schema, each key
  of the issue that it does not take yet (`extends`, `[setup]`,
  `[remote]` and others), a path with `..`, an absolute path, a path
  through a symbolic link (`pod-beneath`), and the variables `PODVM_*`,
  `LD_*`, `BASH_ENV` and `ENV`. `[caps]` is ignored with a line. A
  refusal is one line and exit 125 before the store opens, so it makes no
  box.
- The record of a box has schema 2: it keeps the binds, the
  environment, the limits, the base of the binds and the path of the
  file. podvm reads a record of schema 1 as a box of its image alone.

- The outcome of the user namespace of a run is reported for each caller (T-2220): the banner, `--report` (`ownership`) and `inspect` (`.Ownership`) say `mapped (1 -> START, COUNT ids)` or `one id`, and `--strict=all` refuses a run that maps one id where a subordinate range was planned (exit 125).

### Fixed: a stopped box on the machine tier, and the grade of a kept box, 2026-12-09

Record: T-2305 and T-2310 (PodUtils/podvm#783).
Deployed: not deployed; no version change.

- `podvm box start`, `podvm box exec` and `podvm box -- COMMAND` of a box
  on the machine tier that stopped exited 125, because `podvm start`
  refuses a stopped Linux guest (T-1750). podvm box now removes the
  stopped guest and makes a new one from the record of the box: the
  directory and the image. Only the directory stays, as the root of a
  guest is the image.
- The line of a kept box on the machine tier said `grade -`. The keeper
  of a guest now writes its isolation grade into the record of the
  machine, and the line of a new box and of a kept box read it there.
- A `podvm box start` that fails no longer leaves `stopped_reason: user`
  in the record: the next `podvm box exec` names the failure of the
  start, not `start it with: podvm box start`.

## 0.2.0-beta.44 (2026-12-09)

### Known gaps: what the checks of 0.2.0-beta.44 prove, and what stays open, 2026-12-09

Record: T-2314, T-2313, T-2304, T-2303, T-2302, T-2299, T-2297, T-2296, T-2294, T-2295, T-2293, T-2292, T-2290, T-2289, T-2288, T-2286, T-2285, T-2273, T-2265, T-2262.
Deployed: version 0.2.0-beta.44.

What the checks of this beta prove: the gate, `workloads.yml`, the
nightly trial and `arm.yml` on `4257b581` (the candidate) and the gate on
the version commit; `kvm.yml` `only=windows` three passes in a row on
`979ff73` (T-2262), `only=incus` with experiments 479 and 520 on
`5ee4116` and `ec2fa04` (T-2295, T-2302, T-2304), `only=install` on
`895a2ca` (both rows of the Windows install, T-2265); `colab.yml` on the
profile of a Colab runtime (T-2288, with the runsc clauses of T-2293 and
T-2303); the integration tests as uid 1000 (59 binaries, on `4257b581`);
the seventeenth outside pass on `ec2fa04e` (T-2314), as uid 1000 on a test
machine that holds no checkout: no P0 and no P1. That pass was blind by
its brief, not by its tools (the tester could reach the host of the
checkout).

Each open fault that a user can meet:

- The QEMU that podvm fetches into its store (`podos-20261204-30d303b`)
  does not take `host-loopback=off`, so a guest of the machine tier with
  that QEMU still reaches the services of the host on `127.0.0.1` through
  10.0.2.2; a QEMU of `podos-20261208-22f8048` or later (`PODVM_QEMU`)
  closes it, and podvm says so under `--verbose` (T-2296, #811).
- On a host that refuses a fresh procfs (an AppArmor profile, as on
  Colab), a namespace run goes on with no `/proc` and one line;
  `PODVM_PROC=require` stops it (T-2285). Under Docker's default seccomp
  profile a payload of uid 0 exits 125 at `pivot_root` (T-2288, #809).
- A host root gets its subordinate range only by opt-in
  (`PODVM_USERNS_RANGE=1`) and only for a foreground `run`; `run -d`,
  `create` and `start` with it are refused by name (T-2286).
- A Windows install under KVM ends at times in the second stage of Setup
  with no message of the emulator; the line now names its exit status or
  signal (T-2265). The cause of a first boot that finds no root disk is
  not known; the watch takes the second boot (T-2262).
- incusd can drop the change of `limits.cpu` of a running instance; podvm
  checks the count after `update --cpus` and sends the change again, and
  exits 125 with one line where it still does not hold (T-2304).
- The unkernel tier applies `--hostname` and `--add-host` with no run of
  the tier in CI (T-2303).
- docker differences: the namespace rung has no network namespace of its
  own (`--network none` and `bridge` are refused, T-2113); `/tmp` is a
  tmpfs of each run, also under `--read-only`; `-t` with `-d` is refused;
  `-p` serves a detached Windows guest only; `--mount`, named volumes,
  `--restart`, `start -a`, `exec -d`, `build` and `compose` are refused
  with 125 and a reason; `--memory`, `--cpus` and `--pids-limit` need a
  delegated cgroup2 subtree on the rungs; `save` and `load` take one
  image in an OCI layout (T-2260, T-2261, T-2070, T-2100, T-2314).

### Fixed: a line of the setup of a detached run no longer enters the log of the container, 2026-12-09

Record: T-2313.
Deployed: version 0.2.0-beta.44.

- On a host with `newuidmap` and no subordinate range for the caller,
  `run -d` and `create` + `start` wrote "the user namespace maps one id"
  into the log of the container, so `logs` and the output of the payload
  began with it. The lines of the setup of a detached run now go to the
  file `notice` of the record of the container.

### Fixed: `update --cpus` of an incus instance checks that the count holds, 2026-12-09

Record: T-2304.
Deployed: version 0.2.0-beta.44.

- incusd applies a count of CPUs through its balancer and can drop the
  change. podvm reads the allowed CPUs of the instance after
  `update --cpus N`, sends the change again where the count does not hold
  (at most three rounds), and exits 125 with one line where it never
  holds.

### Fixed: `exec -t` into a run in a user namespace gets a terminal of the run, 2026-12-09

Record: T-2299.
Deployed: version 0.2.0-beta.44.

- As root in an Incus container, a run enters through a user namespace,
  and `exec -t` could not open the devpts of the init of the run: the
  command got a terminal of the host, and `tty` printed "not a tty".
  `exec -t` now opens the devpts through a process of the payload, and
  says so in one line where none opens.

### Fixed: the findings of the seventeenth outside pass, 2026-12-09

Record: T-2314 (PodUtils/podvm#816).
Deployed: version 0.2.0-beta.44.

- `podvm rm -f NAME` of a container that is not there exits 0 and prints
  nothing, as docker does since 23.0. `rm` with no `-f` keeps its error.
- The help of `--pids-limit` says that it needs a delegated cgroup2
  subtree (as `--memory` and `--cpus` do), and the run is refused by name
  where the host has none.
- `docs/limits.md` names the gap of `--network none` on the namespace
  rung.

### Added: the verbs and the record of a box, 2026-12-09

Record: T-2306 and T-2310 (PodUtils/podvm#783).
Deployed: not deployed; no version change.

- `podvm box ls` lists the boxes from their records: the name, the state,
  the rung, the image and the directory.
- `podvm box exec [NAME] -- COMMAND`, `podvm box stop [NAME]`,
  `podvm box start [NAME]` and `podvm box rm [NAME]` act on the box NAME,
  or on the box of the current directory. `--name NAME` is the same as
  the operand NAME.
- A box that `podvm box stop` stopped is refused by `podvm box exec` and
  `podvm box -- COMMAND` with exit 125 and the line
  `start it with: podvm box start NAME`. A box that stopped in another
  way starts again.
- The store keeps one record of each box (`boxes/NAME.json`, schema 1),
  written under the lock of the box. A second `podvm box` in the same
  directory waits for the first. A signal or an error during the make of
  a box removes its container and its record.
- The help and a bad flag of each verb make no file.

### Added: `podvm box`, a box that stays, named from the directory, 2026-12-09

Record: T-2305 and T-2272 (PodUtils/podvm#783).
Deployed: not deployed; no version change.

- `podvm box -- COMMAND` runs COMMAND in the box of the current
  directory, and `podvm box` gives `/bin/sh` there. The exit code is the
  exit code of COMMAND. The box is a container that stays, named
  `box-SLUG-HASH` from the path: a second `podvm box` in the same
  directory takes the same box, and starts it again where it stopped.
- The first `podvm box` makes the box with `podvm run -d`: the image
  (`--image`, else `mirror.gcr.io/library/debian:trixie-slim`), the
  directory at the same path, and the directory as the working
  directory. It takes the machine tier where the rung `machine/kvm` is
  available, else the rung that `podvm run` takes. One line on stderr
  names the box, its rung and its isolation grade.
- `podvm box --help` and a bad flag make no file and no directory.

### Added: a host root can run its payload in its subordinate id range, 2026-12-09

Record: T-2286 (PodUtils/podvm#799).
Deployed: version 0.2.0-beta.44.

- A caller that is uid 0 always ran its payload as host uid 0. Now
  `PODVM_USERNS_RANGE=1` (the line of root in `/etc/subuid` and
  `/etc/subgid`) or `PODVM_USERNS_RANGE=START:COUNT` gives a foreground
  `run` of uid 0 a user namespace with the map `0 START COUNT`: the
  payload is host uid START, a file in a volume belongs to START, and
  the banner says `ownership: mapped (0 -> START, COUNT ids)` and no
  longer "user isolation" under "does NOT provide". `--report` has the
  field `ownership`. The identity stays the default.
- `HOME` and the store must be directories that START can reach; else
  one line says why and the run keeps the ids of the host. The verbs of
  the store, `cp` and `exec` take the same range with the value. `run -d`,
  `create`, `start` and `restart` of uid 0 with the value stop with exit
  125.

### Changed: the runsc and unkernel tiers apply or refuse seven flags of `run`, 2026-12-09

Record: T-2303.
Deployed: version 0.2.0-beta.44.

- Before, `--hostname`, `--add-host`, `--ulimit`, `--security-opt`,
  `--label`, `--label-file` and `--podvm-volume-base` were accepted on the
  runsc and unkernel tiers and did nothing. Now the runsc tier applies
  `--hostname` (`hostname` of the bundle, `/etc/hostname`, `/etc/hosts`,
  `HOSTNAME`), `--add-host` (`/etc/hosts` of the container's own tree),
  `--ulimit` (`process.rlimits`) and `--security-opt no-new-privileges`
  (`process.noNewPrivileges`). The unkernel tier applies `--hostname` and
  `--add-host`. Each other pair ends with exit 125 and one line that names
  the flag. `--ulimit` and `--security-opt` with `--podvm-init=image` on
  runsc are refused too. The table of the flags has no `d` cell for them.

### Changed: `run --help` is one line for each flag, with the tiers that take it, 2026-12-09

Record: T-2292 (PodUtils/podvm#805).
Deployed: version 0.2.0-beta.44.

- `podvm run --help` printed 374 lines of prose for the flags of `run`, and
  the tier of each flag was in the middle of a sentence. Now it prints one
  line for each flag in at most 80 columns, with a tag of the tiers that
  take it (`[all]`, `[machine]`, `[rungs,syscall]`, `[all but
  machine,incus]`). `run --help --long`, `podvm help run --long` and `podvm
  man` give the whole text. `run --help --podvm-tier T` lists only the
  flags that the tier T takes.
- `podvm system info --format '{{json .Flags}}'` is new: one object for
  each flag of `run`, with `flag`, `value`, `summary`, `tiers` (namespace,
  chroot, userland, syscall, machine, runsc, incus and unkernel, each
  `native`, `degraded` or `refused`) and `refusal`. `.Parity` does not
  change.
- One table in the parity module holds the flags and their tiers. A unit
  test runs the refusal checks of each tier on an example of each flag, and
  fails where a cell of the table and the code disagree.
- `exec --help` said that `exec -t` is refused in a guest of the machine
  tier. A Linux guest of the machine tier opens a pty; the help now says
  so, and names the Windows guest and the incus instance, which refuse it.
  The `exec` row of `.Parity` now names `exec` into a running guest of the
  machine tier and into an incus instance.

### Changed: `podvm doctor` writes nothing into the store; `doctor --json` has the assets of the machine tier, 2026-12-09

Record: T-2273 (partial).
Deployed: version 0.2.0-beta.44.

- `podvm doctor` (text and `--json`) opened the store, which created its
  root and its directories and swept its staging area. It now names the
  root and reads it; only `doctor --fetch` creates it. A root that does not
  exist gives the space of its nearest directory and a `store_mode` line
  that says so.
- `doctor --json` has three more `assets` rows (a key is only added):
  `qemu` (`PODVM_QEMU`, the store copy or PATH; `not_tested` with the fix
  `podvm doctor --fetch` where a run fetches it), `qemu-firmware` (the UEFI
  pair) and `guest-kernel` (the pinned Alpine kernel of the store). Each
  has `available`, `reason`, `fix` and `evidence`; none fetches.

### Fixed: `exec` into a run of the incus or machine tier runs as the user of the run, and the incus tier gives the command its `HOME`, 2026-12-09

Record: T-2302.
Deployed: version 0.2.0-beta.44.

- `podvm exec` into a run of the incus tier, or into a guest of `run -d
  --podvm-tier=machine`, ran the command as root, where docker runs it as
  the user of the run. Now `exec` runs as `-u`, else as the user of the
  run, with the home of that user where `-e`, the image and the run give no
  `HOME`. podvm in the instance or the guest resolves the user in its
  files; a user that it does not have ends `exec` with docker's words and
  exit 126. A Linux guest of the machine tier now takes `exec -u`.
- The command of `run -d` and `create` on the incus tier had no `HOME`
  where the image gives none. Now it gets the home of its user in the
  `/etc/passwd` of the instance, as in docker.
- `-u 0` on the machine and incus tiers with `--podvm-init=image`, and
  `exec -u 0`, now get the supplementary groups of root in the image, as
  in docker. With no `-u` and no `USER`, the command keeps the ids of the
  init.

### Fixed: the command of `--podvm-init=image` on the runsc tier gets the capabilities of the run, 2026-12-09

Record: T-2293.
Deployed: version 0.2.0-beta.44.

`runsc exec` gave the command the capability sets of the init. podvm now
starts the command with `runsc exec --process FILE`: the set of the run
(docker default, `--cap-add`, `--cap-drop`, `--privileged`) is the bounding
set, and only uid 0 holds it as permitted and effective. No inheritable set.

### Added: the store of a run in `--report` and `inspect`, `ps --all-stores`, `.StoreSource`, 2026-12-09

Record: T-2289.
Deployed: version 0.2.0-beta.44.

- `--report` has the optional field `store`, and `inspect` has `.Store`: the
  store that holds the run, for example `"store": "/tmp/a"`. Set
  `PODVM_STORE` to it to read the container with `ps`, `logs` or `stop`. The
  schema id stays; the property is added and optional.
- `podvm ps --all-stores` lists the containers of each other store of the
  caller too (the roots that `PODVM_STORE`, `XDG_DATA_HOME` and `HOME` name,
  and the index of stores). The column STORE comes first and only with the
  flag, as `kubectl get --all-namespaces` does; without the flag the table is
  as before. `{{.Store}}` is a field of `ps --format`. A store that cannot be
  read gives one line on stderr and exit 125; the other rows still come out.
- `podvm system info --format '{{.StoreSource}}'` gives `--store`, `env`,
  `xdg` or `home`.
- `exec` and `cp` of a container that only another store of the caller holds
  give the line `no container NAME in store A; one exists in store B (set
  PODVM_STORE=B)`, as `logs` and `stop` do.
- A store of another user is not read (the entry gives the reason).

### Fixed: the command of `--podvm-init=image` on the machine, pvm and incus tiers runs as the `USER` of the image, 2026-12-09

Record: T-2294, T-2295.
Deployed: version 0.2.0-beta.44.

- `podvm run --podvm-tier=machine --podvm-init=image IMAGE CMD` ran the
  command as root of the guest, also where the image has a `USER`, and
  refused `-u`. Now the command runs as `-u`, else as the `USER` of the
  image, with the supplementary groups that the image gives that user, as
  on the runsc tier (T-2280). podvm resolves the user in the files of the
  image before the boot; a user or a group that the image does not have
  refuses with docker's words and exit 125. The init of the image stays
  root. The ids reach each route of the guest: `guest-init` with the root
  in the initramfs and in a saved state, and `guest-exec` where systemd of
  the image is PID 1 of the guest. The pvm tier takes the same rule.
- `podvm run -d` and `podvm create` with `--podvm-tier=incus
  --podvm-init=image` ran the command as root of the instance and refused
  `-u`. Now `/.podvm/cmd` carries the user, and podvm in the instance
  resolves it in the files of the instance when the command starts. A user
  that the image does not have ends the start with docker's words and exit
  125, and the instance goes.
- With podvm's own init the machine and incus tiers still run the command
  as root and refuse `-u` by name.

### Fixed: the watch of a Windows run also ends a boot whose firmware did not load the root disk, 2026-12-09

Record: T-2262.
Deployed: version 0.2.0-beta.44.

- In `kvm.yml` run 48262945939 the firmware printed "failed to load Boot0002
  \"UEFI QEMU NVMe Ctrl wqroot 1\" ...: Not Found" and no start, and the run
  waited 600 s. The watch now also starts its clock at that line, and at the
  start of the emulator where the firmware prints no line of a boot option.
  A boot whose firmware did not load the root disk ends 45 s after the line
  (a sign of life does not extend it); the line of the stop names the form,
  for example "the firmware did not find the root disk at 3s (it failed to
  load ...: Not Found)". Such a boot takes the second boot, as a stall does.
- The evidence of a boot that the watch ends now also holds `vars.fd` (the
  copy of the UEFI variable store) and `root.qcow2` (the overlay of the root
  disk, up to 64 MiB).
- A signal that ends a run of a Windows guest now keeps the files of its
  boot in `PODVM_WINDOWS_KEEP_FAILED/signal-TOKEN-bootN` before the run
  removes its directories. Before, the run removed them and kept nothing.

### Changed: the default NIC of a machine guest closes the loopback of the host, 2026-12-09

Record: T-2296 (PodUtils/podos#35).
Deployed: version 0.2.0-beta.44.

- The default user-mode NIC of the machine tier now has
  `host-loopback=off` where the QEMU accepts that option (the QEMU of
  podos in `podos-20261208-22f8048` and later). A guest connect to
  `10.0.2.2:PORT` then fails, and `-p` (`hostfwd`) still works. podvm
  asks each QEMU program once: a QEMU with no machine and a user netdev
  with the option, which exits at once. QEMU 11.1 gives no help for
  `-netdev user,help`.
- A QEMU that refuses the option (the store QEMU of
  `podos-20261204-30d303b` that podcrates `v0.91.0` pins, PATH,
  `PODVM_QEMU`) runs as before, and the loopback of the host stays open.
  `--verbose` and `podvm doctor` say so. The store QEMU gets the option
  when podcrates moves its pin of the podos release.
- `--podvm-net none` and `--network broker` are unchanged.
- A proxy of the payload on `127.0.0.1`, `localhost` or `::1` is now
  `10.0.2.101:PORT` in the guest, with each QEMU. A relay of podvm takes
  each connection to that port of the host's loopback: `127.0.0.1`, then
  `::1`. It was `10.0.2.2:PORT`, which reached `127.0.0.1` only; libslirp
  serves no forward on the gateway.
- The path of podvm in the command of a forward (the broker and the proxy)
  is quoted where it holds a space, a quote or a `,`. Before, such a path
  broke each connection of the forward.
- The addresses of the host itself stay reachable (COORD-321). A desktop
  Windows guest keeps its own NIC and still reaches 10.0.2.2 (C36).

### Changed: podcrates `v0.91.0`; r64m and arm64chroot from the release of podos; `.Size` counts a repeated layer once, 2026-12-09

Record: T-2297 (PodUtils/podcrates#321).
Deployed: version 0.2.0-beta.44.

- `PODVM_EMULATOR=r64m` and `PODVM_EMULATOR=arm64emu-user` no longer need
  the program on PATH. podvm takes `r64m` and `arm64chroot` from PATH,
  else the static ones of the release `podos-20261204-30d303b` of
  PodUtils/podos, pinned by SHA-256 (`podos-emulators`). It fetches each
  one once into its store and prints one line before the fetch. With no
  `PODVM_EMULATOR`, podvm fetches `arm64chroot` only where no other step
  can run the image, and fetches `r64m` only where no qemu-user of the
  image is on PATH.
- arm64emu-user also serves a linux/arm or linux/386 image on an x86_64
  host, as `binfmt::arch` of podcrates gives it. Before, podvm used it for
  a linux/arm64 image only.
- `images --format '{{.Size}}'` counts a layer that a manifest names more
  than once one time, as docker does (OR-B41-09). A record that podvm
  wrote before keeps its old value until the next pull or `load`.
- `doctor` as a user that cannot search a directory of PATH, with no
  `qemu-system-x86_64` on PATH, gives "no qemu-system-x86_64 on PATH; DIR
  of PATH refused the search", not a failure with EACCES (T-2255).
- A payload that starts on a new session (`-it`) gets SIGHUP at its
  default action, also when podvm runs under `nohup`.
- The unkernel tier and the machine tier take the release
  `podos-20261208-766fa28` of `podos-kernels`. Its `unkernel.wasm`,
  `distros.json` and the TCG and PVM kernels changed (the kernel versions
  and `abi` 5 stay), so the first run of each tier after the update
  fetches its files again. The static QEMU stays at
  `podos-20261204-30d303b`.
- TLS uses `pod_tls::crypto::ring_classical` (rustls 0.23.48 deprecates
  its own function); the groups stay classical. The lock takes rustls
  0.23.48, rcgen 0.14.11 and serde_json 1.0.157 (RUSTSEC-2026-0649,
  RUSTSEC-2026-0650).

### Fixed: the watch of a Windows run tells a stall from a slow boot, and its stop has a bound, 2026-12-09

Record: T-2262.
Deployed: version 0.2.0-beta.44.

- In `kvm.yml` run 48141799487 the watch ended boots that were alive and slow
  (45 to 60 s under the QEMU 11.1.3 of podos with nested KVM). Now each look
  also reads the size of the root disk and the CPU ticks of the vCPU threads
  of the emulator over 4 s. A root disk that grows, or vCPUs that do not spin,
  extend the bound. A boot ends after the bound with no such sign (each real
  stall had one vCPU at 100 % and no growth of the root disk), or after 4
  times the bound in all cases (180 s under KVM, an estimate). The line of a
  stall says which rule ended the boot.
- After the kill of the emulator, the watch waits at most 10 s for the run.
  A run that does not end in that time stays in its thread until its own
  bound; the line says so, and the second boot then takes other paths for
  the mailbox, the QMP socket, the variable store, COM1 and the overlay.
- `podvm run --verbose` prints one line where the watch stopped a boot and
  the agent answered in the time of the stop, so that the evidence directory
  of a run that passed has a cause.

### Fixed: the machine tier prints a 9p notice for a `-v` only under `--verbose`, 2026-12-09

Record: T-2290.
Deployed: version 0.2.0-beta.44.

- Each `-v` printed one notice on stderr on every run, also for a 9p mount
  that works as asked, and `:mapped,ro` got the text on the owners that a
  guest writes. Now a 9p mount prints its line only under `--verbose`.
  The line of `:mapped,ro` says that the guest writes nothing.
- A `-v` that became a copy still prints its line by default, because a
  write in the guest does not return to the host. The reference to the
  record (a path under `TODO`) shows only under `--verbose`.
- `podvm inspect` and `--report` do not list the mode of each volume yet.

### Changed: `--cap-add`, `--cap-drop` and `--privileged` set the capabilities of the payload, 2026-12-08

Record: T-2070 (PodUtils/podvm#751 ask 3, podcrates `v0.90.0` `Plan::caps`).
Deployed: version 0.2.0-beta.44.

- A payload now gets docker's capability sets. pod-enter sets the
  bounding, permitted and effective sets before the exec: docker's
  default set (`00000000a80425fb`), or the set of `--cap-add`,
  `--cap-drop` and `--privileged`, as docker makes it. A payload of a
  user that is not root has 0 in `CapPrm` and `CapEff`. Before, the
  payload of a user namespace held each capability of the namespace,
  and `--cap-drop ALL` set only `no_new_privs`.
- `--cap-add` and a named `--cap-drop` are no longer refused. A name
  takes `CAP_` or not, in each case; an unknown name is refused with 125.
  `--cap-drop ALL` gives 0 in `CapPrm`, `CapEff` and `CapBnd`, and no
  longer sets `no_new_privs`.
- `run -d`, `create` and `start` keep the flags in the record; `exec`
  gets the set of the run. The runsc tier writes the set into
  `process.capabilities`. The machine, pvm, incus and unkernel tiers and
  `--podvm-init=image` refuse the three flags by name.
- Where podvm holds no `CAP_SETPCAP`, a run with no flag keeps the sets
  of the caller, and a run with a flag also gets `no_new_privs`.

### Fixed: `ps`, `logs` and `stop` say where a container is when the store differs, 2026-12-08

Record: T-2289.
Deployed: version 0.2.0-beta.44.

- A run made with another `PODVM_STORE` (or as another user, or with `sudo`)
  was not in the table that a shell without the variable reads. `ps` printed
  an empty table, and `logs NAME` said that no such container exists, with no
  hint. Now, where `ps` lists nothing and the other store of the caller holds
  records, one line on stderr names that store and the count, for example
  `podvm ps: no containers in store /root/.local/share/podvm; store /tmp/a holds 1 container (set PODVM_STORE=/tmp/a to read it)`.
  `logs`, `stop`, `kill`, `rm` (also `-f`) and `inspect` of a name that only
  the other store holds give `no container NAME in store A; one exists in store B (set PODVM_STORE=B)` after their own line.
- The other store is one that the variables name (the default store where
  `PODVM_STORE` is set, the one under `HOME` where `XDG_DATA_HOME` is set), or
  one that a run of the caller noted in its index of stores
  (`$XDG_STATE_HOME/podvm/stores`, else `~/.local/state/podvm/stores`: one
  file for each store, written under a unique name and renamed, with no lock;
  a failed write is ignored). podvm reads it only where it is a directory of the caller (not a link), with
  no lock and no write, and the line gives a count or the one name that the
  caller asked for, never the name of another container.
- Stdout and the exit codes do not change. The rest of the issue is in the
  entry of 2026-12-09 below.

### Fixed: a namespace run with no `/proc` says so in one line, 2026-12-08

Record: T-2285.
Deployed: version 0.2.0-beta.44.

- On a host that refuses each fresh procfs (the AppArmor profile of a
  Google Colab runtime answers `EACCES`), the namespace rung ran the
  payload with no `/proc`, with no line of podvm, and exited 0. Before the
  entry, `run`, `run -d` and `create` now mount a fresh proc in a child
  with the namespaces of the entry. Where the payload would get no
  `/proc`, podvm writes one line that names the errno and the cause, and
  the run goes on as before.
- `PODVM_PROC=require` stops such a run with that line and exit 125.

### Fixed: `podvm doctor` no longer refuses a host that only has to fetch QEMU, 2026-12-08

Record: T-2291 (PodUtils/podvm#804).
Deployed: version 0.2.0-beta.44.

- On a host with no QEMU on PATH and an empty store, `doctor` exited 1
  and ended with `machine profile: refused`, although the first run of
  the machine tier fetches the pinned QEMU. The legs ran PATH only, and
  a QEMU in the store was not seen either. The machine profile now has
  three states, from one table (`doctor/machine_state.rs`) that gives
  the text, the rung rows and the JSON key `machine_state`:
  `available` (a QEMU of the run is there: `PODVM_QEMU`, the store or
  PATH), `fetchable` (none yet, and the store pins one for this host:
  `machine profile: available after a fetch (QEMU 11.1.3, N MiB, ...)`,
  exit 0) and `refused` (no PATH QEMU and no pin for the host, a failed
  fetch, or another leg fails: exit 1, with the missing pieces named).
- A check that did not run prints `skip`, not `fail`, and never moves
  the exit code. The two emulator legs and `scope.user-net` are `skip`
  where a run takes the store QEMU or fetches it. In the fetchable case
  the rung rows `machine-kvm`, `machine-tcg` and `pvm` read `not_tested`
  with the reason. `doctor --help` documents which lines set the exit
  code.
- New: `podvm doctor --fetch` fetches the QEMU with its firmware and the
  guest kernel of the default run into the store, then checks again. A
  failed fetch makes the profile `refused` with the cause (exit 1).
- Not done: doctor does not test the network or the space of the store
  for the fetchable state (the text says so); `doctor --fetch` fetches
  no guest image; the guest kernel size is not in the profile line.

### Fixed: the banner no longer says that a `/proc` is provided from the directory of the image, 2026-12-08

Record: T-2287 (PodUtils/podvm#800).
Deployed: version 0.2.0-beta.44.

- The banner counted `/proc` as provided where the image had a `/proc`
  directory. On a host whose LSM denies a fresh procfs (Google Colab,
  AppArmor `EACCES`), pod-enter then printed "the namespace rung runs
  with no /proc", and the banner still said that a `/proc` was there.
  The directory is now an attempt (`Proc::Unchecked`), not an outcome.
  The banner names it on its first line (`pids: private; proc:
  unchecked`) and in a line of its own, and it no longer lists `proc`
  in the parts that the entry opened. `none` (no directory) and
  `fresh`, `bound` and refused (an outcome) are in the same type.
- Not done: podvm cannot read the outcome of the mount. pod-enter writes
  it to the standard error of the payload and not to the readiness pipe
  (`NS_PROC_STEP`). The ask to podcrates: return the outcome (fresh,
  bound, or the errno) to the parent. The `--report` and `inspect`
  field and the `--strict=all` refusal wait for it.

### Fixed: the command of `--podvm-init=image` on the runsc tier runs as the `USER` of the image, 2026-12-08

Record: T-2280.
Deployed: version 0.2.0-beta.44.

- `podvm run --podvm-init=image IMAGE CMD` on the runsc tier ran the
  command as uid 0, also where the image has a `USER`. Docker runs it as
  the `USER` of the image unless `-u` says otherwise. The init (PID 1)
  stays root of the sandbox; `runsc exec` now gives the command the ids of
  `-u`, else of the `USER` of the image, with the supplementary groups
  that the image gives that user.
- `--user` on the runsc tier takes a name of the image, as runc resolves
  it (before: a number only). A name that the image lacks refuses with
  docker's words and 125. A number with no group takes the group of its
  entry in the image, else gid 0, as runc gives it (before: the uid stood
  for the gid). `HOME` is the home of that user.
- A runsc run with no init keeps uid 0 for the `USER` of the image: its
  tree keeps the owners of the extraction.

### Changed: a Windows run whose agent gives no sign boots the guest a second time, 2026-12-08

A bisect found that the stall of the first boot of a run through the mailbox is intermittent and comes from the host or the first boot, not from podvm: the same revision passed minutes later. The silence watch proves that the agent did not run, so the command did not run either. When the watch ends a boot, podvm now stops the emulator, keeps the evidence of the boot, and boots the run once more on a new overlay, a new mailbox and a new copy of the UEFI variable store. It prints one line, for example `the agent gave no sign 45s after the firmware started "UEFI QEMU NVMe Ctrl wqroot 1" at 3s (no line "wqagent" on COM1, no write to the mailbox: the command did not run); podvm boots the guest a second time`. A second stall ends the run with exit 125 and a line that names both stalls. A line of the agent on COM1 or a write to the mailbox, also in the time of the stop, gives no second boot: the command runs at most once. `PODVM_WINDOWS_RUN_RETRY=0` turns the second boot off; `PODVM_WINDOWS_RUN_SILENCE=0` turns the watch off. `PODVM_WINDOWS_KEEP_FAILED` keeps the evidence of each boot in `timeout-TOKEN-bootN`.

Record: T-2262.
Deployed: version 0.2.0-beta.44.

### Fixed: `PODVM_QEMU` names the emulator of each machine tier, and the QEMU of podos wins over PATH, 2026-12-08

Record: T-2284.
Deployed: version 0.2.0-beta.44.

- The Linux machine tier ignored `PODVM_QEMU` and took the QEMU on PATH. One
  rule now gives the x86_64 emulator to the Linux machine tier, `machine ssh`,
  the Windows and DOS tiers, the PVM firmware search and `podvm doctor`: the
  program of `PODVM_QEMU`, else the QEMU of podos in the store (fetched where
  it is not there), else PATH where the fetch fails. A PATH choice prints one
  line. A foreign guest takes the same order, with its version minimum on
  PATH.
- `PODVM_QEMU_SHARE` defaults to the data of the chosen program. With the
  store copy, the Windows UEFI pair of the store comes before the pair of the
  host.
- A host with a QEMU on PATH now fetches the store copy once on its first
  machine run. Set `PODVM_QEMU` to keep the program of the host.

### Changed: the subordinate id range comes from pod-hostprobe, and the payload changes to its ids in pod-enter, 2026-12-08

Record: T-2220 (PodUtils/podvm#754).
Deployed: version 0.2.0-beta.44.

- podvm reads `/etc/subuid` and `/etc/subgid` with
  `pod_hostprobe::subid` of podcrates `v0.90.0`, and finds `newuidmap`
  and `newgidmap` with `subid::tool`. The maps are `Maps::of_range`. A
  file that is not UTF-8, that has a line that does not parse or a range
  past the last id, or that is larger than 1 MiB is not used: the run
  maps one id and `--user` names the cause in one line. Before, such a
  file gave no line, and a range past the last id went to the tools.
  With no `PATH`, the tools are looked up in `/usr/bin`, `/usr/sbin`,
  `/bin` and `/sbin` only (before, also in `/usr/local`).
- A `newuidmap` or `newgidmap` that refuses the map no longer writes its
  own text on the terminal. The run maps one id, as before, and gives one
  line that names the tool and its exit status.
- Where the range holds the ids of `--user` or of the image's `USER`,
  pod-enter changes the payload to them before the exec, with no nested
  namespace of one id. A static payload, which loads no interposer, now
  runs as its uid of the kernel and cannot write a file of root. The
  interposer no longer drops at load on this path.
- With no nested namespace, the kernel does not lock a read-only mount.
  So a run of a user with a read-only surface (`--read-only`, a `:ro`
  volume, tmpfs or device, an overlay volume) keeps the lock:
  `run -d`, `create` and `start` with an overlay volume or `--read-only`
  keep the user namespace of one id, as before; elsewhere the interposer
  drops at load under the lock of pod-enter, as before. `create` records
  the ids for the interposer, and `start` decides again with the range
  that it finds. `--user` names the cause in its line.
- A payload that loads no interposer (a static payload) with such a
  surface and ids that the range holds is refused with exit 125 and one
  line, on the foreground run and at `start`, as before the range
  (T-1757). It waits for pod-enter to nest the lock with the range
  (COORD-319, PodUtils/podvm#794).
- Residual: a launcher that enters no range on a host with a range lets
  pod-enter map the range itself (`ns_subid`); there a static payload of
  a user under a `:ro` volume still runs with no lock. COORD-319 covers
  it.
- The init of an image (`--podvm-init=image`) runs the command as the
  image's `USER` with no `-u` again: it takes the ids that the run
  recorded.
- Where the tools refuse and the map of one id then does not go in,
  podvm stops with exit 125 and one line that says whether the namespace
  has no map or a part of its maps. In the trial of a foreground run the
  stop reaches podvm too.
- A `/etc/passwd` that does not read or is larger than 1 MiB gives one
  line where a range by name could be in the files.
- A range that is too small for the ids gives a line with its size.

### Fixed: a command on a new terminal or in a new session gets the default SIGHUP, 2026-12-08

`nohup` makes a process ignore SIGHUP, and a child keeps that over `exec`. A payload that podvm started under `nohup` then did not end at the hangup of its terminal. Commit `e29ae166` fixed the exec port of the guest (`spawn_tty`). Now the payload of the PID namespace of a user run, the init of the image (`guest-init`), the command of `guest-tty` and the command that an init joins on a pty (`initns::pty::take`) reset SIGHUP to its default before `exec`. The launcher of `run -d` of the incus tier keeps what it has: it has no terminal, so no hangup reaches it.

Record: T-2278.
Deployed: version 0.2.0-beta.44.

### Added: `podvm doctor --json`, each rung with its cause and its fix, 2026-12-08

Record: T-2273 (PodUtils/podvm#784).
Deployed: version 0.2.0-beta.44.

- `podvm doctor` now gives one row for each rung of podvm: namespace,
  supervise, chroot, userland, native-static, runsc, machine-kvm,
  machine-tcg, pvm and incus. A row is `yes`, `no` with the reason and a
  fix, or `not_tested` where the probe cannot check the context of a
  launch (for example a runsc that a run fetches, or a pvm kernel that an
  image carries). The line `selected:` names the rung that a default
  `podvm run` enters, from the same function as `system info`.
- `podvm doctor --json` prints one JSON document on stdout with
  `"schema": 1`: `selected`, `rungs`, `assets`, `checks`, `fixes`,
  `unmeasured`, `machine_profile` and `exit`. Each rung and asset has
  `available` (true, false or `"not_tested"`), `reason`, `fix` and
  `evidence`. The text and the JSON come from one table. The exit codes do
  not change; a rung row never moves the code.
- A row is a prediction of the probe in the context of this process, not
  a receipt of a launch. The machine-kvm row says `vcpu_run: not_tested`:
  the KVM leg makes a VM and asks for the architecture, and it runs no
  vCPU. A check that gives no answer in 10 s gives `not_tested`.
- The assets part gives the interposer objects that the binary carries.
  The podos kernel set against its pin is `not_tested`: podvm has no
  read-only check of it yet.

### Changed: the gh route of a runtime profile and the unkernel bundle use `pod_release::tool` of podcrates `v0.90.0`, 2026-12-08

Record: T-2210 (PodUtils/podvm#752).
Deployed: version 0.2.0-beta.44.

- `gh release download` (the first route of wasmtime, T-1667) is now a
  source of `pod_release::tool::fetch_from`. The crate checks the length
  and the SHA-256 of the archive and places the program, as for the
  bytes of the URL. podvm removed its own check and placement. `gh` now
  writes to the disk, at most the pinned length, not to the memory. A
  wasmtime archive from `gh` with another SHA-256 stops the fetch with
  one line, as before.
- The three files of the unkernel bundle are one tool of one directory,
  `<store>/tools/podos-unkernel/<release>-<digest>/`. Before, each file
  had its own directory. The name of the directory changes, so the first
  unkernel run after this change fetches the bundle again (16 MiB).
  podvm removes the three old directories. A bad file now leaves no file
  of the bundle in the store.

### Changed: pod-enter holds the qemu-user registration of a foreign image, 2026-12-08

Record: T-2219.
Deployed: version 0.2.0-beta.44.

- A run whose qemu-user the namespace rung registers (`Plan::qemu`) no
  longer has the read-only bind `/.podvm-binfmt` in the tree. pod-enter of
  podcrates `v0.90.0` mounts the `binfmt_misc` instance read-only on
  `/proc/sys/fs/binfmt_misc` of the tree, and that mount holds the
  registration after the pivot (`ns_binfmt::hold`). A tree with no proc
  now stops the run with one line before the payload starts.
- For root of the host, such a run no longer maps one id (`0:0`). The
  user namespace of the run maps the identity again, so a file of another
  owner of the image keeps its owner; before, it showed as 65534. The fork
  that writes the nested maps keeps the descriptors of the child
  (podcrates T-2321).
- The line of the step names the mount on `/proc/sys/fs/binfmt_misc` of
  the tree, and no longer names T-2219 or the 65534 limit.

### Changed: `probe --json` reads Syscall User Dispatch from the census row, 2026-12-08

Record: T-2160 (PodUtils/podvm#731).
Deployed: version 0.2.0-beta.44.

- `measured_by.user_dispatch` and `user_dispatch_refused` come from the row
  `prctl(PR_SET_SYSCALL_USER_DISPATCH)` of pod-hostprobe. A refusal names
  the errno and the value of the sysctl (`... gives EPERM (sysctl 0)`).
  Before, it gave `errno 1` only. The check at run time is unchanged.

### Changed: the RDP check, the VNC check and the TCG and RAM lines come from pod-guest, 2026-12-08

Record: T-1869, T-2121 (PodUtils/podvm#755, #748 ask 1).
Deployed: version 0.2.0-beta.44.

- `podvm windows rdp NAME` uses the RDP check of pod-guest
  (`pod_guest::rdp::ready`). Each attempt has one deadline of 5 s for the
  connect, the request and each read. Before, each step had its own 5 s.
  A confirm with an unknown negotiation type is now no confirm, and the
  wait continues; before, `rdp` ended with 0 on it. The lines of a
  confirm do not change. A failed attempt now starts with the step, for
  example "rdp read: the peer closed after 0 bytes of the reply".
- The keeper of a detached Windows machine removes the VNC socket with
  `Plan::fit_vnc` of pod-guest when the emulator lists no `-vnc` in its
  `-help`. `keeper.log` now has one line with the cause. Before, the
  keeper removed the socket and wrote nothing.
- The machine tier, `podvm machine ssh` and the PVM host line take the
  TCG line (`tcg,thread=multi,tb-size=512`) and the RAM line from
  `pod_guest::plan`. The id of the memory backend is now `pod-guest.ram`
  (before: `podvm.ram`). No code of podvm reads the id. Experiment 500
  now finds the emulator by the new id.

### Changed: the root disk of an image and the qcow2 disk of an incus VM come from `pod_guest` of podcrates `v0.90.0`, 2026-12-08

Record: T-1998, T-1999.
Deployed: version 0.2.0-beta.44.

- The walk of `pod_guest::ext4` gives a `security.capability` of the
  tree to the root disk of the machine tier as v2 (PodUtils/podvm#753).
  podvm removed its own step after the walk. A v3 value with any root id
  goes as v2, and a value of the sidecar stays as the image has it, as
  before. A value of the tree that is not v1, v2 or v3 of its size now
  stops the build of the root disk with one line that names the file.
  Before, the disk took it unchanged. A kernel does not store such a
  value.
- The qcow2 disk of an incus VM comes from `pod_guest::qcow2::write_disk`
  (PodUtils/podvm#743). podvm removed its own writer of a disk of parts.
  The bytes of the disk do not change.

### Changed: podcrates `v0.90.0`; `printf` in `--format`; QEMU and guest kernels of podos `podos-20261204-30d303b`, 2026-12-08

Record: T-2276.
Deployed: version 0.2.0-beta.44.

- A `--format` template reads `printf` with the verbs `%s`, `%d`, `%v`,
  `%q` and `%%`. Before, podvm refused `printf` by name (exit 1). Another
  verb is refused with one line that names it (exit 1).
- The static QEMU of the store (the machine tier, the emulate tier and a
  Windows guest) comes from the release `podos-20261204-30d303b` of
  PodUtils/podos, with the same bytes as the release `qemu-11.1.3.1` of
  PodUtils/static-pkgs. The line before a fetch names PodUtils/podos.
- The machine tier boots the guest kernels of `podos-20261204-30d303b`.
  Its loong64 kernel has the PCI host, so a loong64 guest of the pin gets
  its NIC, its 9p device and a virtio port for stderr.
- The unkernel tier takes the same bundle files from the release
  `podos-20261204-30d303b`. The store keeps them in a new directory, so
  the first run after the update fetches them again (16 MiB).
- A relay name of `podvm-ssh` that the relay refuses gets one line with
  the name and its first cause.

### Fixed: `/podvm-init` mounts a devpts on `/dev/pts` and a tmpfs on `/tmp`, 2026-12-08

Record: T-2270.
Deployed: version 0.2.0-beta.44.

- The machine tier: `/podvm-init` mounts a devpts on `/dev/pts` and a
  tmpfs on `/tmp` (mode 1777, at most half of the memory of the guest)
  before the volumes, where nothing is mounted there. A `-v` on `/tmp`
  and a root on a disk (`--storage-opt size=`) get no tmpfs. `/dev/ptmx` and
  `openpty` now work in a payload with no `--podvm-init=image`. A mount
  that fails gives one line on stderr, and the run continues
  (T-2270, PodUtils/podvm#782).

### Fixed: a Windows run whose agent gives no sign after the boot ends within a minute, with its evidence, 2026-12-08

Record: T-2262.
Deployed: version 0.2.0-beta.44.

- `podvm windows run` and `podvm run` of a Windows image through the
  mailbox end the run when the guest agent writes no line on COM1 and
  does not write the mailbox for 45 s (an estimate; 6 min under TCG)
  after the firmware starts the root disk. podvm stops the emulator,
  prints one line, for example "the firmware started "UEFI QEMU NVMe Ctrl
  wqroot 1" at 2s, and the agent gave no sign within 45s (no line
  "wqagent" on COM1, no write to the mailbox); the root disk grew by 0.0
  MiB in the run; the emulator is stopped", and exits 125. Before, the
  run waited to its bound of 540 s or 600 s (`kvm.yml` run 47475067942).
  `PODVM_WINDOWS_RUN_SILENCE` (seconds) sets another bound, and 0 turns
  the watch off.
- `PODVM_WINDOWS_KEEP_FAILED` now also keeps the evidence of a failed
  run in `timeout-TOKEN`: the screen, COM1 (with its escapes), the error
  stream of the emulator and the mailbox, and after an early end
  `qemu-sample.txt`, the CPU ticks of each thread of the emulator in 2 s.
- `kvm.yml`: the ValidationOS job sets `PODVM_WINDOWS_KEEP_FAILED`, and
  its artifact now holds the serial logs of experiment 392
  (`ver-serial.log`, `serial-watch.log`), which the removal of the scratch
  directory took before.

### Fixed: a Windows install whose disk does not grow in "copying files" ends after 20 minutes, 2026-12-08

Record: T-2265.
Deployed: version 0.2.0-beta.44.

- `podvm pull` of a Windows ISO ends the install when the root disk does
  not grow by 16 MiB for 20 minutes under KVM (2h40m under TCG; both
  estimates) in the phase "copying files". This phase holds from the
  first write of Setup to the specialize pass, so it includes the reboot
  of WinPE and the first boot of the root disk. podvm prints one line
  with the time, the size on the disk, the last phase that it saw and the
  starts of the Windows Boot Manager on COM1, for example "the root disk
  did not grow for 20m00s (15.73 GiB on the disk since 10m32s); the last
  phase that podvm saw is "copying files", and the firmware started the
  Windows Boot Manager of the root disk 3 times; the emulator is
  stopped", and exits 125. Before, it waited to the deadline of 2 h.
  `PODVM_WINDOWS_KEEP_FAILED` keeps the log stick, the serial log and the
  root disk, and `PODVM_WINDOWS_SHOTS` gets a last screen.
  `PODVM_WINDOWS_INSTALL_STALL` (seconds) sets another bound. The other
  phases do not end by this rule.

### Changed: the machine tier reads the drivers of a kernel of PODVM_MACHINE_KERNEL, 2026-12-08

Record: T-2269.
Deployed: version 0.2.0-beta.44.

- The machine tier reads the drivers of a kernel of `PODVM_MACHINE_KERNEL`
  or `PODVM_MACHINE_KERNEL_<ARCH>` (T-2269, PodUtils/podvm#782 part 1):
  from the new variable `PODVM_MACHINE_KERNEL_CONFIG`, else from the podos
  manifest (`TARGET-artifact.json`) beside the kernel whose `kernel` file
  has the SHA-256 of the kernel, with its `kconfig` file checked against
  the manifest. A kernel that builds 9p in (the podos `native-x86_64`
  kernel) gives a 9p mount of `-v` and `:mapped`; ext4, the virtio disk
  and overlay give the root disk and `--storage-opt size=`; 9p gives the
  saved states, whose fingerprint holds the SHA-256 of the kernel.
  `--podvm-engine` needs each module of the engine list built in; the
  podos `native-x86_64` kernel of podos-20261205-1ba8863 has `xt_nat`,
  `ip_tables` and `iptable_nat` as modules and no `ip6table_nat`, so podvm
  refuses the engine on it by name. `-t`, `run -d`, `--podvm-channel` and
  `--podvm-sealed` need a virtio console: a config without it refuses
  them. podvm now goes into an x86_64 guest of such a kernel also where
  podvm cannot read its drivers: `--podvm-init=image` and the network of
  the guest are tried there, and a step that finds no driver (no 9p, no
  ext4, no `/dev/hvc0`) ends the run with one line and exit 125. Each
  refusal names the true cause. A config that does not match its manifest
  or the architecture of the guest is refused, not trusted.
  `--storage-opt size=` with such a kernel now refuses after the pull, not
  before it.
- `guest-9p` and `guest-net` in the guest read `/proc/filesystems` and
  `/sys/bus/virtio/drivers` first and load a module only for a driver that
  is not there; a driver with no module file is one line. `guest-disk` and
  `guest-root` check `/proc/filesystems` for ext4 and overlay before the
  mount of the root. The mark `/podvm/built-in` is gone.

## 0.2.0-beta.43 (2026-12-05)

### Known gaps: what the checks of 0.2.0-beta.43 prove, and what stays open, 2026-12-05

Record: T-2263, T-2267, T-2266, T-2261, T-2262, T-2265, T-2260, T-2250, T-2070, T-2100, T-2108, T-2264.
Deployed: version 0.2.0-beta.43.

What the checks of this beta prove: the gate, `workloads.yml`, the
nightly trial and `arm.yml` on `46413e58` (runs 47503684171, 47503687752,
47503692054 and 47503695586) and the gate on the head of the release,
with experiment 511 (r64m 2.37 times as
fast as qemu-x86_64 on arm64, and the default for an amd64 image there,
T-2126); `kvm.yml` on `43ef9b43` (run 47501410444: each job, the install
of both Windows rows and experiment 509 included; the changes since then
are `cp` and a test); the integration
tests as uid 1000 (57 binaries, on `e6be4d51`); the fourteenth outside
pass on `405cd95c` (T-2260), the fifteenth on `b77fce73` (T-2261) and the
sixteenth on `4230e6a8` (T-2263), each blind, as uid 1000 on a test
machine that holds no checkout: no P0; each P1 fixed, and the lead checked
the P1 fixes of the sixteenth again on its test machine.

Each open fault that a user can meet:

- As root, a run of an image with `USER` keeps uid 0 and only reports
  the `USER`; docker runs it as that user (T-2261).
- A run of a Windows guest through the mailbox (ValidationOS, 2 CPUs)
  waits 600 s at times and exits 125 with "the agent did not write
  WQREADY.TXT" (2 of 6 runs in one `kvm.yml` job; T-2262).
- A Windows install under KVM fails at times on a hosted runner, with no
  known cause: once WinPE ended after it formatted the disk (T-2264; the
  install now ends at once at the firmware), and once the guest stopped
  in "copying files", and podvm waited to the deadline of 2 h (T-2265).
- `printf` in a template of `inspect --format` is refused by name, and
  `tag` of an image with two platforms in the store tags one platform
  (T-2261, T-2263).
- docker differences: `/tmp` is a tmpfs of each run; `-t` with `-d` is
  refused; `-p`, `--mount`, named volumes, `--network` other than `host`,
  `--restart`, `--privileged`, `--cap-add`, `start -a`, `exec -d`, `build`
  and `compose` are refused with 125 and a reason; the payload takes the
  caller's umask and the host name (`/etc/hostname` holds `localhost`
  without `--hostname`); `save` and `load` take one image in an OCI
  layout, not the archive of `docker save`; `save -o F` replaces F with a
  new file of mode 0600; `logs -t`, `--since`, `--until`, `ps --filter
  status=` and `ancestor=`, `restart -t`, `version --format` and
  `inspect --type` are refused by name (T-2260, T-2261, T-2070, T-2100).

### Fixed: `exec` and `cp` of a Windows machine wait for the guest agent to the end of their bound, 2026-12-05

Record: T-2266.
Deployed: version 0.2.0-beta.43.

- Where the guest agent answered the probe and not the next connection,
  `exec` gave up at once with "no answer within 300 s", 31 s after the
  start. The probe now starts again while the wait has time left, and
  the line is true.

### Fixed: `save` to a closed stdout; a signal during `save -o`; `-u` and a user namespace; one record for each platform; a damaged layer named, 2026-12-05

Record: T-2263, T-2267.
Deployed: version 0.2.0-beta.43.

- `save` with no `-o` and a closed or read-only stdout wrote no tarball
  and said that it saved it, with exit 0. It now exits 1 with
  `stdout is closed; give -o FILE` or `stdout: Bad file descriptor`;
  `cp CTR:PATH -` takes the same rules, also as a user that is not root
  with a subordinate range (QA-B46-01, T-2267).
- SIGTERM, SIGHUP or SIGINT during `save -o F` removes the temporary
  file and keeps F; SIGKILL leaves `.podvm-save-HEX.partial`
  (QA-B46-02). `-o -` writes to stdout (QA-B46-11).
- `-u` inside a user namespace that is not the initial one now takes a
  range that lies inside the maps of that namespace. Before, podvm used
  one id with no word. Where podvm does not use a range, the notice of
  `-u` gives the reason (QA-B46-03).
- `--user` follows the rules of runc: an empty user is uid 0, an empty
  group is the group of the entry, an id over 2147483647 is refused, and
  a user that the image does not have exits 126 for `exec` and 125 for
  `run` and `create`, as docker (QA-B46-06).
- A pull and a load of one image now give one record: each writer
  records the normal form of the platform (`linux/arm64/v8`). An older
  store with two records shows one row, and `rmi` removes both
  (QA-B46-05).
- `run`, `create` and `extract` of a damaged layer blob give the two
  digests of the blob and exit 125, and leave no empty tree. Before, the
  line was `corrupt deflate stream` or a tar error (QA-B46-12).
- `inspect` of a name that is not an image and not a container says
  `no such image or container`, and with `--format` the lines keep the
  order of the operands (QA-B46-09).

### Added: more of docker's fields in `inspect`; a damaged config blob is refused, 2026-12-05

Record: T-2261.
Deployed: version 0.2.0-beta.43.

- `inspect` of a container gives `.Path`, `.Args`, `.Config.User`,
  `.Config.Tty` and `.Config.Hostname`; of an image, `.Config.ExposedPorts`
  and `.Config.StopSignal`. A container of an older podvm gives docker's
  empty values (QA-B45-13). `printf` in a template is still refused by
  name.
- `inspect IMG` checks the config blob against its digest, as `run`
  does, and refuses a damaged one with 125; `images` marks it on stderr.
  Before, `inspect` printed a record with a null config and exit 0
  (QA-B45-09).

### Fixed: a failed `save -o` no longer removes the file; `-u` as docker; `rmi ID` of one platform; `timeout` on the syscall tier, 2026-12-05

Record: T-2261, T-2195.
Deployed: version 0.2.0-beta.43.

- A failed `save -o F` removed F. A save that failed over a tarball of
  the user deleted that file, and as root `save -o /dev/full` deleted the
  device. `save -o F` now writes a new file beside F and renames it at the
  end; a failure removes only that new file (QA-B45-04).
- `save` exits 1 where its output cannot be written or the image or a
  blob is missing, as the manual says and as `load` does; 125 stays for a
  store that cannot be read and for a flag. Before, each gave 125 with
  "(os error N)". `save >/dev/full` exits 1 (QA-B45-04).
- `-u UID` with no group takes the primary group of the entry of UID in
  the image's `/etc/passwd`, and gid 0 for a uid with no entry, as docker
  does: `-u 405` of alpine gives `gid=100(users)`, `-u 1000` `gid=0`.
  Before, the gid was the uid (QA-B45-02).
- `exec -u USER` gives `HOME` the home of the entry of USER, where the
  image and `-e` of the run gave none; `exec -t` sets `TERM=xterm` where
  the environment has none (QA-B45-01, QA-B45-05).
- `rmi ID` of one platform of a tag that the store holds for two removes
  that record only; the tag stays on the other platform. Each blob that no
  image reaches goes at once. Before, the tag went for both, and the blobs
  of the other platform stayed (QA-B45-03).
- `exec` with no `-u` runs as the user of the run, as docker does.
  Before, on the namespace rung with a subordinate range and on the
  userland rung, it ran as root or as the caller. `exec -u` into a guest
  of the machine tier is refused by name with 125; before, the guest ran
  the command as root with no word (T-2261).
- `load` of a tarball that it refuses leaves the store as it was
  (QA-B45-08). `verify TAG` checks each platform of the tag once, and a
  line names the platform where the tag has more than one (QA-B45-10).
- On the syscall tier, `timeout` ends its command at the bound with 124.
  Before, a signal that a waiting call (`sigsuspend`, `ppoll`, `pselect6`,
  `epoll_pwait`) let through was blocked again at its return, and the
  command ran to its end (T-2195).

### Fixed: the findings of the fourteenth outside pass, 2026-12-05

Record: T-2260.
Deployed: version 0.2.0-beta.43.

- With `HOME` unset, the store is the home of the caller's entry in
  `/etc/passwd`, for the uid that `getuid()` gives. Before, on a host in a
  user namespace (an incus container), podvm looked up the uid of the
  parent namespace (1066536 for uid 1000), and refused (QA-B44-01).
- `HOME` of a run is docker's: the home of the entry of the user in the
  image's `/etc/passwd` (`--user`, else the image's `USER`, else root), and
  `/` for a uid with no entry. A `HOME` of the image's `Env` or of `-e`
  wins. Before, each user got `/root` (QA-B44-05).
- `exec -w DIR` where DIR is not a directory names the container:
  `the working directory "/nonexist" in container "e1" (image "...") is
  not a directory in the container` (QA-B44-11).
- `image rm` of a tag that the store holds for two platforms prints its
  `Untagged:` line once (QA-B44-08).
- `verify` names a blob that has no file with `MISSING IMAGE DIGEST`, in
  place of `MISMATCH ... computed absent`. Its help gives each exit code:
  0 good, 1 an image that is not in the store or a bad operand, 125 a
  missing or damaged blob, a store that cannot be read or a bad flag
  (QA-B44-09).
- `inspect` of a container gives `.Name` with a leading `/` and
  `.Config.Entrypoint`, as docker does; `.Config.Cmd` is the command
  without the entrypoint. A container of an older podvm has no
  entrypoint and the whole command in `.Config.Cmd` (QA-B44-10).

### Changed: r64m is the default emulator of an amd64 image on an arm64 host, 2026-12-05

Record: T-2126.
Deployed: version 0.2.0-beta.43.

- On an arm64 host with no `PODVM_EMULATOR`, a linux/amd64 image runs
  through r64m where podvm finds a static r64m of this machine on PATH and
  a user namespace can register it. Experiment 511 (`arm.yml` run
  47461084560) built a C program in such an image 2.42 times as fast as
  through qemu-x86_64 (medians 6030 and 14579 ms). A registration of the
  host with the flag F still comes first. `PODVM_EMULATOR=qemu` keeps
  qemu-user. Where the registration of r64m fails, podvm registers
  qemu-user in its place. x86_64 hosts and images of other architectures
  do not change.
- The line of a foreign run names the emulator by word (`r64m`,
  `qemu-user`) and why podvm chose it.
- With `PODVM_EMULATOR=r64m`, a failed registration no longer falls
  through to the emulate tier, which ran qemu-user under the name of r64m.

### Fixed: the words of `cp` for a missing source; the manual of `cp`, `pull`, `save` and `load`, 2026-12-05

Record: T-2260.
Deployed: version 0.2.0-beta.43.

- A source of `cp` that does not exist gives one line that names the
  container, the image or the host, with no "(os error 2)":
  `podvm cp: /etc/hostname: no such file or directory in the container k`.
  The exit code stays 1 (QA-B44-04).
- The manual of `cp` gives the rule of T-2235: a `..` above the root stays
  at the root of the container, as in docker. Before, it said that podvm
  refuses it (QA-B44-02).
- The manual says that the progress lines of `pull` go to stdout, as
  docker's do; the pull that `run` starts writes them to stderr
  (QA-B44-07).
- The help of `save` and `load` and [Limits](docs/limits.md) give the
  format: a tar of one OCI layout with one image; `load` refuses the
  archive of `docker save` by the name of its first other entry
  (QA-B44-03). [Limits](docs/limits.md) also says what a SIGKILL of
  `run --rm` leaves, and when the next command of podvm removes it
  (QA-B44-06), and when podvm writes `/etc/hostname`.

### Fixed: the warm daemon of the unkernel tier with no `XDG_RUNTIME_DIR`, 2026-12-05

Record: T-2259.
Deployed: version 0.2.0-beta.43.

- With no `XDG_RUNTIME_DIR`, the runner of the unkernel tier made its state
  directory in `/tmp` with mode 0755, and its warm daemon refused that
  directory. Each run then booted a VM of its own. The runner now makes the
  directory 0700, narrows one of the same user that an older runner made,
  and refuses a link or a directory of another user.

### Fixed: `--read-only` on the unkernel tier, 2026-12-05

Record: T-2258.
Deployed: version 0.2.0-beta.43.

- `--podvm-tier=unkernel --read-only` makes the root of the container
  read-only, as docker does: `touch /x` and `mkfifo /tmp/f` fail with
  "Read-only file system". A `-v` directory stays writable unless it has
  `:ro`. Before, the runner put a writable layer over the image, and each
  write to the root gave 0. A root that stays writable stops the run with
  exit 125 before the payload starts ([Limits](docs/limits.md)).

### Fixed: `mkfifo` in `/tmp` on the unkernel tier, 2026-12-05

Record: T-2256.
Deployed: version 0.2.0-beta.43.

- `--podvm-tier=unkernel` mounts a tmpfs of the VM on `/tmp` where the
  image's `/tmp` is absent or empty and no `-v` and no `--read-only` name
  `/tmp`. `mkfifo /tmp/f` works, and `make -j` uses its jobserver with no
  warning. Before, the 9p root of the VM refused each FIFO and socket node
  ("Not supported", PodUtils/podos#18). An image with files in `/tmp`
  keeps them, as docker does: `/tmp` then stays on 9p, and one line says
  that a FIFO there fails.

### Fixed: a Windows install that stops at the firmware ends at once, 2026-12-05

Record: T-2264.
Deployed: version 0.2.0-beta.43.

- `podvm pull windows:NAME` ends with exit 125 when the firmware of the
  guest finds no bootable device ("BdsDxe: No bootable option or device
  was found", or its UEFI shell), with one line that names it, the phase
  and the bytes on the disk. Before, the install waited to its deadline
  (2 h under KVM) at a screen that waits for a key.
- `PODVM_WINDOWS_KEEP_FAILED=DIR` also keeps the serial log of the guest
  as `DIR/serial.log`.

### Fixed: a deep `TMPDIR` and the sockets of a machine, 2026-12-05

Record: T-2257.
Deployed: version 0.2.0-beta.43.

- A socket of a machine (QMP, exec, VNC, the guest agent, the link of a
  box) that does not fit in its directory goes to the runtime directory.
  Where `XDG_RUNTIME_DIR` or `TMPDIR` is deep, its path was longer than
  the 107 bytes of a Unix socket, and the machine could not bind it. The
  path now takes a digest of the name, else `/tmp`, and always fits.

### Added: arm64emu-user and r64m as emulators of a foreign image, 2026-12-04

Record: T-2126.
Deployed: version 0.2.0-beta.43.

- On an x86_64 host with no user namespace and no syscall user dispatch,
  a foreground `run` of a linux/arm64 image runs through `arm64chroot` of
  arm64emu-user on `PATH` (the static build of the podos release
  `podos-20261204-30d303b`). One line on stderr names it. Before, podvm
  refused such a run with 125. qemu-user stays the first choice where a
  step of qemu-user can serve the run.
- `PODVM_EMULATOR` names the emulator: `qemu`, `r64m` (registered in place
  of qemu-user for a linux/amd64 image on an arm64 host) or
  `arm64emu-user`. An emulator that is not on `PATH`, or that does not
  serve the image on this host, exits 125 with one line.

### Fixed: a user with no home, and the scratch nodes of the probe, 2026-12-04

Record: T-2251, T-2250.
Deployed: version 0.2.0-beta.43.

- A uid with no `HOME` (unset, empty or relative) and no entry in
  `/etc/passwd` gets one line that names the uid and the cure, and exit
  125, from each command that needs the store. `version`, `man`, `--help`,
  `probe` and `doctor` work. In 0.2.0-beta.42 each such command ended in a
  segmentation fault, exit 139, with no line (QA-B43-01).
- With `HOME` unset, `run` and `probe --cached` take the store of the
  caller's home in `/etc/passwd`, also in the user namespace of the run.
  Before, they took the home of uid 0 and exited 125 ("Permission
  denied").
- podvm removes each device node `/tmp/nodprobe-HEX16` and
  `/tmp/wprobe-HEX16` of the probe of its user after each run of the
  probe, also a node of an earlier run. `start` and `run -d` take the
  cache of the probe, as `run` does, and do not run the probe again where
  the cache holds (QA-B43-02).

### Fixed: `--verbose` names the root disk and the kernel on the route of a saved state, 2026-12-04

Record: T-1994.
Deployed: version 0.2.0-beta.43.

- A machine run of `--podvm-init=image` that saves or loads the state of
  its guest gives the notice of the tier once, as a boot does: the source
  of the root (a root disk built now or from the cache), systemd of the
  image as PID 1 and the kernel of the image. Before, this route gave
  only the notices of the state, and a run report had no `vm` facts.

### Fixed: the docker surface of the thirteenth outside pass, 2026-12-04

Record: T-2250 (QA-B43-04 to QA-B43-14).
Deployed: version 0.2.0-beta.43.

- A global flag of docker before the verb (`docker -H unix:///x ps`,
  `--debug`, `-l info`, `--context`, `--config`, `--tls*`) is taken or
  refused by name with 125. `-D`, `--debug` and `-l` with a level of
  docker change nothing. Before, each one gave "podvm has no such
  command" and 1.
- `--env-file`, `--env-file0` and the new `--label-file` read each path
  that is not a directory, a pipe of `<(...)` and `/dev/null` too, up to
  1048576 bytes. Before, a pipe was "not a file".
- Each flag of docker's `run` has a row in the parity table. New:
  `--label-file`, `-l` (`--label`), `-a` (`--attach`), `--no-healthcheck`
  and `--sig-proxy` (true only); docker's default of a flag that podvm
  does not have (`--restart no`, `--privileged=false`,
  `--stop-timeout 10`) is taken and changes nothing. Each other new flag
  (`-P`, `--ip`, `--memory-swap`, `--health-interval` and others) is
  refused by name.
- `images -q` prints each image ID once, as docker does.
- `cp` with an empty source or destination exits 1 with one line. Before,
  `cp c:/f ''` wrote the file into the working directory.
- A TLS failure of a registry that answers in plain HTTP names
  `--insecure-registry HOST`. The line "did not answer over HTTPS" of an
  insecure registry prints once for each pull, not once for each worker.
- `run --read-only` on the namespace rung gives the payload `/dev/full`
  and `/dev/tty`, with no line on stderr. Before, both were missing and
  each gave a line.
- A verb with no operand (`pull`, `rm`, `exec`, `logs` and others) prints
  its synopsis and one line, and exits 1. Before, `pull` printed its whole
  usage (47 lines).

### Fixed: no descriptor of the caller reaches a payload, 2026-12-04

Record: T-2246.
Deployed: version 0.2.0-beta.43.

- `run` and `exec` start a payload with the descriptors 0, 1 and 2 only,
  as docker does. Before, a payload held each descriptor from 3 that the
  caller left open, a lock of `flock(1)` included, and the lock stayed
  locked until the payload ended.

### Fixed: `exec` into a detached container with the init of its image, 2026-12-04

Record: T-2222.
Deployed: version 0.2.0-beta.43.

- `exec NAME CMD` into a container of `run -d --podvm-init=image` on the
  namespace rung runs the command in the namespaces of the init again.
  In 0.2.0-beta.42 each `exec`, also `exec -u` and `exec -t`, exited 125
  with "the PID namespace of the init PID: Operation not permitted".

### Changed: podcrates `v0.89.0`; `cp` keeps a `..` at the root of the container, 2026-12-04

Record: T-2236, T-2235.
Deployed: version 0.2.0-beta.43.

- `cp` resolves a container path as the kernel and docker do: a `..` at
  the root of the container and a relative link that climbs above the
  root stay at the root. `podvm cp c:/etc/../../etc/hostname .` copies the
  `/etc/hostname` of the container. Before, podvm refused the copy with
  "goes above the root of the container" (exit 1).
- `pull http://HOST/REPO` names HOST as the registry, also where HOST has
  no `.` or `:`. Before, podvm read `HOST/REPO` as a repository of
  Docker Hub. `pull http://HOST` (no repository) is refused by name
  (exit 1).
- A tag that a registry serves as a schema 1 manifest is refused as schema
  1 (exit 125). Before, the pull said "digest mismatch".
- The unkernel tier reads the pins of its kernel bundle (the release
  `podos-20261203-ac8389b`) from `pod-services`. The machine tier boots the
  guest kernels of that release (it booted those of
  `kernels-20261202-656c3b3`); a loong64 guest of the pin keeps its stderr
  on the UART, as its kernel has no PCI host.
- A payload on the namespace rung gets the umask 0022 from pod-enter, set
  after the setup of the tree.

### Fixed: a failure of the machine tier before the command is on stderr, 2026-12-04

Record: T-2221.
Deployed: version 0.2.0-beta.43.

- On the machine tier, the line of a failure before the command (the
  bound of the boot of the image's init `PODVM_INIT_BOOT_TIMEOUT`, a root
  that did not come, an early end of the init) comes once on the stderr
  of podvm, with exit 125. Before, with `--podvm-init=image` on a guest
  whose second port is a virtio port, the line came on stdout, so a
  pipe of stdout took it.
- The reason of a volume that did not mount in the guest (`-v`) and of a
  guest channel that did not start (`--podvm-channel`) also comes on the
  stderr of podvm. Before, each came on its stdout.

### Changed: `--podvm-balloon` in place of `PODVM_MACHINE_BALLOON`, 2026-12-04

Record: T-2123.
Deployed: version 0.2.0-beta.43.

- `run --podvm-tier=machine --podvm-balloon off` boots the guest with no
  virtio balloon; `on` is the default. Each other tier refuses the flag by
  name (exit 125). Migration: `PODVM_MACHINE_BALLOON` has no effect now;
  use the flag.
- A command under the guest path of a `-v` runs on the machine, runsc and
  unkernel tiers, as in docker: `run -v DIR:/t IMAGE /t/prog`. Before,
  podvm looked for `/t/prog` in the image and exited 127.

### Added: `exec -t` and `exec -i` into a Linux guest of the machine tier, 2026-12-04

Record: T-2043, T-1994.
Deployed: version 0.2.0-beta.43.

- `exec -t NAME CMD` into a guest of `run -d --podvm-tier=machine` gives
  the command a pty of the guest as its controlling terminal, with the
  window of the host terminal. Before, it exited 125.
- `exec -i NAME CMD` gives the command the stdin of podvm, to its end.
  Before, the command read `/dev/null`. With `-it` and a terminal on
  stdin, the host terminal is raw until the command ends, as for `run -it`.
- Where the host leaves the stream before the command ends, the command
  gets the end of its input, or SIGHUP with a pty.
- `exec -t` into a Windows guest still exits 125 by name.

### Added: RDP check, `creds`, `--podvm-net none` and `-v` of a detached Windows guest; the door refuses each flag it drops, 2026-12-04

Record: T-1869, T-1870, T-1872, T-1877.
Deployed: version 0.2.0-beta.43.

- `podvm windows rdp NAME` waits for the X.224 Connection Confirm of RDP
  on the forward of `-p 3389` and prints the address. `podvm windows creds
  NAME` prints the user `podvm` and the password; `run -d` prints the two
  verbs, never the password.
- `run -d --podvm-net none windows:NAME` keeps the NIC for `-p` with
  `restrict=on`: the guest reaches no address. With no flag the guest
  reaches the host loopback at 10.0.2.2 (call C36).
- `run -d -v HOST:/GUEST[:ro] windows:NAME` copies HOST into `C:\GUEST`
  through the guest agent before `run -d` prints the id. It is a copy, and
  the run says so. A link, a `..` part or a name that cmd.exe cannot take
  is refused before the boot.
- The door of the Windows guest refuses by name, with exit 125, each flag
  of `run` that it does not honour (`-e`, `-w`, `--user`, `--podvm-cpus`,
  `--timeout` with no `-d` and the rest). Before, it dropped them with no
  line. Migration: remove such a flag from a script of `run windows:NAME`.
- The keeper of a desktop machine reads `PODVM_WINDOWS_HYPERV=0`, as the
  install does, for the A/B of experiment 509.
- The refusal of a setup ISO with no golden image names the file that
  podvm looked for in the store (T-1861).

### Changed: `-u UID` drops for real with the subordinate id range, by default, 2026-12-04

Record: T-1911.
Deployed: version 0.2.0-beta.43.

- For a user with no root, where `newuidmap`, `newgidmap` and a range of
  the caller in `/etc/subuid` and `/etc/subgid` exist, the user namespace
  of a run maps the caller to 0 and the range from 1, as rootless podman
  does. Before, this needed `PODVM_USERNS_RANGE=1` and held for a
  foreground run only. Now it is the default, also for `run -d`, `create`
  and `start` (the launcher enters the namespace before pod-enter).
  `PODVM_USERNS_RANGE=0` turns it off.
- `-u UID` and the image's `USER` drop to the ids for real in a payload
  that loads the interposer: the interposer changes the groups, the gid
  and the uid at load where the process is uid 0 for real. `run -u 1234
  alpine sh -c 'echo x > /root/qa'` fails with "Permission denied", as in
  docker; before, it worked on most payloads (only busybox dropped). A
  host root drops for real too.
- A file that the payload makes in a volume belongs to host uid
  `START+UID-1`. The caller cannot remove it on the host. Migration: use a
  volume directory that the payload may write, and remove such files with
  `podvm run --rm -v DIR:/d IMAGE rm -rf /d/...`, or set
  `PODVM_USERNS_RANGE=0`.
- `cp` of a running container takes the namespace with the range where it
  reads or writes the tree (a directory of mode 700 of uid 1234 refused it
  before), and the removal of the trash finds `newuidmap` with no `PATH`.
- A host root and a caller in a user namespace take no range: `cp` of
  root kept no right to a directory of uid 1234 in a namespace of root's
  own range.
### Fixed: `--tmpfs` is a tmpfs, `images` lists Windows in each form, the memory line names a remedy, 2026-12-04

Record: T-1952 (#529, #551), T-1940 (#476), T-1941 (#481), T-1938.
Deployed: version 0.2.0-beta.43.

- `--tmpfs PATH` with no `size=` is a tmpfs mount on the namespace rung,
  of half the memory of the machine (the default of the kernel), as in
  docker. Before, it was a directory of the store: `/proc/mounts` named
  the filesystem of the host and `df` read the disk. Another rung keeps
  the directory of the run.
- Two runs at once with `--tmpfs` lost their files: each run used
  `STORE/tmpfs/2`, as each foreground run is pid 2 in its own PID
  namespace. Each run now has its own directory with a lock, and a run
  removes a directory that a killed run left after 10 minutes.
- A refusal of a `--tmpfs` names `--tmpfs PATH`, not a `-v` of a
  directory of the store: a `--tmpfs` at the path of a `-v`, or at a file
  of the image such as `/etc/passwd`, exits 125 with one line.
- `images --format` and `images -q` list the Windows names that the store
  holds, as the table does. `images REPOSITORY` no longer lists
  `windows:dos` for another repository; `images windows` and
  `images windows:NAME` list it.
- A guest memory over `RLIMIT_FSIZE` gives the remedy on the same line:
  with `--profile machine` or `bun-runtime`, `-s limits.memory=SIZE` or
  `--podvm-mem SIZE`, or `ulimit -f unlimited`.
- The store exec probe runs in the store directly: the crate gives its
  file a random name, so podvm's directory for each process is gone.

### Fixed: a file capability of an image holds in a guest of the machine tier, 2026-12-04

Record: T-1999, T-1994 (PodUtils/podrunner#316 ask 4).
Deployed: version 0.2.0-beta.43.

- The root disk of the machine tier and the disk of `--podvm-vm` on the
  incus tier write a `security.capability` of the extracted tree as v2.
  Before, a tree that the namespace rung extracted held v3 with the
  user's uid as its root id, the disk kept it, and the kernel of the
  guest ignored it: as `runner`, `ping` of the hosted snapshot got no raw
  socket, while `getcap` printed `cap_net_raw=ep`. A value of the sidecar
  (one that the extraction could not set) stays as the image has it.
  The format of the root disk is 2 and of the VM image 3: podvm builds
  each disk again once; the disk of the old format goes with the image
  (`rmi`, `image prune`).

### Changed: `run -h` is `--hostname`, and `-it` needs a terminal, as docker, 2026-12-04

Record: T-2070 (OR-B38-09, OR-B38-13), decisions C34 and C35.
Deployed: version 0.2.0-beta.43.

- `run` and `create` take `-h NAME` as `--hostname NAME`, as docker
  does: alone, in a cluster (`-qh NAME`) and as `-h=NAME`. `--help`
  prints the usage of each verb. Each other verb keeps `-h` as its help.
  Before, `run -h hx IMAGE CMD` printed the usage and exited 0, so a
  script ran nothing and saw no error. `run -h` with no value now exits
  125 with "-h needs a value". Migration: a caller that typed `run -h`
  for the help types `run --help`.
- `run -it` and `exec -it` (`-i` with `-t`) refuse a stdin that is not a
  terminal: podvm prints "the input device is not a TTY" and exits 1
  before any pull or start, as docker does. `-t` with no `-i` and `-i`
  with no `-t` run as before. Before, podvm relayed the pipe into a pty,
  and the payload read a pipe as a terminal. Migration: a caller that
  pipes data drops `-t`, or puts a pty in front (`script -qec`).

### Added: foreign images for `run -d`, `create`, `start` and root, 2026-12-04

Record: T-2118, T-2219.
Deployed: version 0.2.0-beta.43.

- `run -d`, `create` and `start` of a foreign image, and each run of root
  of the host, register the static qemu-user in the user namespace of the
  run (`Plan::qemu` of pod-enter, podcrates `v0.88.0`). Before, only a
  foreground `run` of a user that is not root had the registration, and
  the other runs took the emulate tier or a refusal. Measured as uid 0 and
  as uid 1000 for arm64, arm/v7, riscv64, ppc64le, s390x, loong64 and
  ppc64 (big-endian): foreground, `-d` and `create` with `start`, with
  `-v` and the exact exit code. The host's registrations do not change.
- A host with no qemu-user on `PATH` takes the static qemu-user 11.1.3 of
  PodUtils/static-pkgs that `pod-services` pins by SHA-256. podvm fetches
  it once into `<store>/tools/qemu-user/`, with one line on stderr. The
  emulate tier takes it too.
- A 386 image on an amd64 host whose kernel runs 32-bit programs runs
  with no emulator. podvm asks the kernel with a probe program of 96
  bytes.
- `start` and `exec` find the image of a container by its manifest
  digest. Before, a store with several platforms of one tag refused
  `start` of a foreign container, or locked the image of another
  platform.
- Known limit (T-2219): such a run holds a read-only bind of its
  `binfmt_misc` instance at `/.podvm-binfmt`, and for root of the host a
  file of another owner of the image shows as 65534, until podcrates
  fixes two faults of the namespace rung.

### Fixed: the log of a foreground run keeps the order of stdout and stderr, 2026-12-04

Record: T-2087.
Deployed: version 0.2.0-beta.43.

- Where podvm's stdout and stderr go to one place (a terminal, or
  `>file 2>&1`), a foreground run carries both streams through one pipe.
  The log, and a file of `>file 2>&1`, keep the lines in the order that
  the payload wrote them, as the log of `run -d` does. Before, `echo out1; echo err1 >&2; echo
  out2; echo err2 >&2` could give `out1 out2 err1 err2` (OR-B40-20).
- Where stdout and stderr go to two places (`>o 2>e`), each stream keeps
  its own pipe, and the log has no order between the two streams, as
  docker's two pipes. `podvm man` says so in the row of `logs`.

### Fixed: no memo descriptor and no variable of the interposer in a payload that does not load it, 2026-12-04

Record: T-2054.
Deployed: version 0.2.0-beta.43.

- On an entry with a root (the namespace and the chroot rung), a payload
  that the interposer declines (a static or a Go program, a libc with no
  object) gets no descriptor 17 of the memo of the store and no
  `PODVM_MEMO_FD`, `PODVM_MEMO_ID` or `PODVM_GUEST_EXE`, in `run`,
  `run -d`, `create` with `start`, and `exec`. `PODVM_ACTIVE_MODE` stays.
  A payload that loads the interposer keeps them: the interposer reads
  them.

### Added: a stream from the host into a box of the machine tier, 2026-12-04

Record: T-2198 (PodUtils/podvm#740, PodUtils/podssh#382).
Deployed: version 0.2.0-beta.43.

- A box of `run -d --podvm-tier=machine` has two Unix sockets, mode 0600,
  in its directory. `inspect` gives them as `.PodLink.Socket` and
  `.PodLink.PortSocket`, with `.PodLink.Port` (22).
- Each connection to `.PodLink.Socket` is a plain stream to port 22 in the
  guest: `ssh -o ProxyCommand='socat - UNIX-CONNECT:SOCKET'` reaches an
  SSH server there. A stream that does not open gives one line
  `podvm: WHY`.
- On `.PodLink.PortSocket` the client writes the port on the first line;
  podvm answers `ok`, or `error: WHY` and closes.
- The box needs no NIC and no vsock: each stream is a `pod-link` stream
  over the port `podvm.ch`. A stopped box removes both sockets, and an
  open stream ends.

### Changed: the pinned programs of the profiles and the unkernel bundle take `pod_release::tool`, 2026-12-04

Record: T-2210.
Deployed: version 0.2.0-beta.43.

- `run --profile workerd-test` and `run --profile wasmtime-wasi` fetch
  their program through `pod_release::tool`, as the runsc tier does: a
  lock of the tool, a resume of a break, the SHA-256 of the archive
  before a byte is unpacked, and the SHA-256 of the program before mode
  0755. The program is in `<store>/tools/NAME/VERSION-DIGEST/`, and the
  run sees it under `/opt/podvm-NAME/tool/`. The config of workerd is in
  `<store>/tools/workerd-files-DIGEST/`, and the run sees it at
  `/opt/podvm-workerd/files/config.capnp`. podvm removes the directory of
  the earlier layout (`<store>/tools/NAME-DIGEST/`).
- On a host that is not x86_64, the two profiles stop with one line that
  names the architecture of the pin before a fetch.
- `--podvm-tier=unkernel` fetches its kernel bundle into
  `<store>/tools/podos-unkernel/` through `pod_release::tool`, and removes
  the directory of the earlier layout (`<store>/tools/podos-unkernel-*/`).

### Changed: one xz stream holds the embedded interposers, 2026-12-04

Record: T-0910.
Deployed: version 0.2.0-beta.43.

- The binary packs its three interposer objects as one xz stream, not as
  three gzip members. The release `podvm` is 409 760 bytes smaller. The
  placed ELF and the digests of `version --verbose` do not change.
- `110-bloat-delta.sh` gives the count of embedded interposer objects, and
  a warning line when a measured binary does not hold all of them.

### Changed: the guest kernels of the machine tier come from podos, 2026-12-04

Record: T-2197, T-2121, T-2122, T-2123, T-2217.
Deployed: version 0.2.0-beta.43.

- `run --podvm-tier=machine` boots the kernel of a podos release, pinned
  by SHA-256 and length in `pod-services` (`kernels-20261202-656c3b3`):
  `pvm-guest` for an x86_64 guest under KVM, PVM and TCG, and `tcg-ARCH`
  for an arm64, riscv64, loong64, ppc64le or s390x guest. Each driver of a
  guest is built in, so the guest loads no module.
- Where the podos release cannot be read, an x86_64 or arm64 guest boots
  the Alpine kernel with one line. Bytes that are not the pin exit 125
  with one line. `--podvm-engine` keeps the Alpine kernel.
- A riscv64, loong64, ppc64le or s390x guest needs no kernel variable
  now. Where the host has no emulator of the guest (or one older than 7.1
  for arm64 and 11.1 for loong64), podvm fetches the static QEMU 11.1.3 of
  PodUtils/static-pkgs and the firmware of the guest into the store. An
  arm64 guest with an emulator before 7.1 has no `sme=off` in its CPU line.
- A download of a Windows image or tool, a guest kernel or a QEMU
  file whose partial file holds the whole object (the run stopped before
  the rename) ends at the next run with no transfer when its bytes are
  the pin; other bytes stop the run by the digest. A status of the origin
  (`404`, `416`) is no break now: a `404` stops the download at once
  (T-2217).
- On a `/dev/kvm` of PVM, `machine ssh` boots qboot, as `run` does, and
  names the backend of KVM. Its TCG line has a translation cache of 512 MiB
  and its RAM is `memory-backend-ram` with `share=off`.
- The stderr of an x86_64 guest of the podos kernel is a virtio port: the
  8250 driver of `pvm-guest` wrote the byte 0xff before the stderr of each
  command. The stderr of a loong64 guest is the second UART: its podos
  kernel finds no PCI device, so that guest has no NIC, 9p volume or
  balloon yet.
- A partial kernel file of the whole length starts again; its resume got
  416 and each later run took the Alpine kernel.
- A guest from a saved state has the virtio balloon too.

### Fixed: `login` checks the password, and four more answers of podcrates, 2026-12-03

Record: T-2070, T-2087, T-2100, T-2108.
Deployed: version 0.2.0-beta.43.

- `login` sends the login to the registry (`GET /v2/`) before it stores
  it, as docker's. A login that the registry refuses, or a registry that
  does not answer, stores nothing and exits 1 with one line. Before,
  `login` stored each login and printed "Login Succeeded" with no contact
  to the registry (OR-B38-08). A registry that asks for no login takes
  it, with a line on stderr.
- `--tmpfs PATH:size=N,mode=M` gives the mode M to the root of the mount.
  Before, each mode but 1777 was refused (OR-B42-03). The cap of `/tmp`
  on the syscall tier still refuses each mode but 1777.
- `load` and `pull` refuse an image whose configuration does not name one
  `diff_id` for each layer of the manifest, as docker does (OR-B41-09).
  The line names both counts; `load` exits 1.
- A reference with a name of more than 255 characters, a tag of more than
  128 characters, a tag that starts with `.` or `-`, or a path component
  outside docker's grammar is refused with exit 1 (OR-B41-11). Before,
  `tag` recorded such a name and `pull` sent it to the registry.
- `exec -w DIR` with a missing DIR no longer says "docker creates it":
  docker's `exec` makes no directory (OR-B41-17).
- `doctor` and `probe` run the store copy of QEMU for the legs of the
  machine tier where PATH has no QEMU, as `run --podvm-tier=machine`
  does. Before, they said that the machine tier is refused on such a host
  (OR-B41-01).

### Fixed: the launcher of `run -d` is out of the cgroup of the payload, 2026-12-03

Record: T-2201.
Deployed: version 0.2.0-beta.43.

- With `--memory`, `--cpus` or `--pids-limit`, the launcher of `run -d`
  and `run -d` itself leave the cgroup of the run after the payload
  starts; only the payload stays in it. Before, an OOM kill of a payload
  that passed `--memory` could also end the launcher: the record then
  read `Dead` with no exit code, and the `--report` had no end. The
  threads of the launcher no longer count against `--pids-limit`.

### Fixed: `run` with a name in use exits 125, as docker's, 2026-12-03

Record: T-2202.
Deployed: version 0.2.0-beta.43.

- `run --name N` (foreground, `-d`, `container run`) where a container
  has the name N exits 125 with one line, as docker's `run` does for each
  failure before the start. `create` keeps 1, as docker's `create`.
  Before, `run` gave 1 (T-2100).
- On the incus tier, `create --name N` and `run -d --name N` where an
  instance has the name N give the same line and code (1 and 125). Before,
  both gave the error of incusd with 125.

### Added: the runsc tier fetches gVisor, 2026-12-03

Record: T-2009.
Deployed: version 0.2.0-beta.43.

- Where `PODVM_RUNSC` is unset and PATH has no `runsc`, the runsc tier
  and the route of `--podvm-init=image` take gVisor `20261102.0` from the
  store. podvm fetches it once (75,332,313 bytes for x86_64) through the
  proxy of the host, and checks the archive and each file by its SHA-256
  before it uses them. The fetch uses the shared `pod_release::tool` of
  podcrates (PodUtils/podvm#604). A fetch that fails stops the tier with
  exit 125 and one line that names the cause for each URL.

### Added: `if`, `with` and `else` in `--format`, 2026-12-03

Record: T-2087.
Deployed: version 0.2.0-beta.43.

- `--format` of `ps`, `images`, `inspect` and `system info` reads `if`
  ... `else if` ... `else` ... `end`, `with` ... `else` ... `end`,
  `range` ... `else` ... `end`, `true` and `false`. A value is empty as in
  Go: `false`, a zero, `""`, an empty list or map, and a null. The
  templates come from the shared crate `pod-gotmpl` of podcrates
  (PodUtils/podvm#703). A variable, `printf`, `eq` and each other function
  stay refused by name with exit 1. A letter that is not ASCII in an
  action is refused; before, it filled the memory.

### Added: the unkernel tier brings its own Node.js, runs an image with no shell and passes signals on, 2026-12-03

Record: T-2119.
Deployed: version 0.2.0-beta.43.

- `--podvm-tier=unkernel` fetches the static Node.js 26.14.0 of
  PodUtils/static-pkgs (the pin of `pod-services` `static-pkgs-node`, 44 MiB)
  into `<store>/tools/node/` at the first run and gives it to the runner, so
  the host needs no node. The archive and `bin/node` are each pinned by
  SHA-256; a file of another hash, a cut file or a refusal of the proxy
  stops the run with one line and exit 125, and a break keeps the partial
  file for the next run. `UNKERNEL_NODE` names another node, and podvm then
  fetches nothing. The banner names the node.
- An image with no `/bin/sh` runs (for example `hello-world`): the shell of
  the VM enters the working directory and busybox `nsenter --root` of the VM
  starts the payload. The runner writes no launcher into the image. The
  payload gets its own environment only (the image's, `-e`, and `PATH` and
  `HOME` where those give none), not the variables of the VM.
- SIGTERM, SIGHUP, SIGUSR1, SIGUSR2, SIGALRM, SIGPWR, and SIGINT and SIGQUIT
  of `kill` to podvm go to the payload in the VM, and the exit code is the
  payload's (143 for a payload that SIGTERM ends). Before, a SIGTERM ended
  podvm and left the runner and the payload. A signal that comes before the
  payload starts ends the run with 128 and its number.

### Fixed: the payload of `-it` leads its session with the pty as its terminal, 2026-12-03

Record: T-2171, T-2070 (OR-B38-17), T-2087 (OR-B40-13), T-1970.
Deployed: version 0.2.0-beta.43.

- With `run -it` and `exec -it`, the payload starts a session of its own
  and takes the pty as its controlling terminal, as in docker, on each
  rung (podcrates `v0.88.0`, COORD-188). On the namespace rung of root a
  shell now has a terminal and job control: Ctrl-C ends its foreground
  job, Ctrl-Z stops it, and the shell gets the input after Ctrl-C (T-2171).
- podvm no longer forks a second process at its start for `-it`, and
  passes Ctrl-C, Ctrl-\ and Ctrl-Z to the pty, whose line discipline
  sends the signal.
- Not changed: with `-t` and no `-i`, the pty is the controlling terminal
  of no process (T-2205).

### Changed: the disk writers and the module closure come from `pod-guest`, 2026-12-03

Record: T-1968, T-1994, T-1998.
Deployed: version 0.2.0-beta.43.

- The ext4 writer of the sized disk and of the root disk of an image, the
  qcow2 format of the disk of an incus VM and the closure of the modules
  of a kernel come from `pod-guest` of podcrates `v0.88.0`. podvm removed
  its copies (#680, #705, #697). The disks have the same bytes.
- A size of `--storage-opt size=` that is not a whole number of 4096-byte
  blocks gives a disk of the whole blocks: the rest held no block before
  either.
- The modules of a kernel load in the order of modprobe: the last
  dependency of a line of `modules.dep` first. A `modules.dep` with a line
  that does not parse is refused by its line number, also where the run
  needs no module of that line.

### Changed: a word of the payload that is not UTF-8 passes as bytes, 2026-12-03

Record: T-2087 (OR-B40-09), T-2108 (OR-B42-04), COORD-271.
Deployed: version 0.2.0-beta.43.

- The command, its arguments and an `-e` value that are not UTF-8 reach
  the payload as their bytes, as docker gives them: `run`, `run -d`,
  `exec`, `create` and `start`, on the namespace rung, the userland rung,
  the syscall tier and with `--init`. Before, podvm refused each such word
  with exit 125.
- A tier that gives the payload to a guest or a daemon as JSON refuses
  such a word by name, with 125 ([Limits](docs/limits.md)).
- A program name that is not UTF-8 is refused on the entry with no chroot
  (126) and on a rung that `PODVM_MODE` forces (125), with one line. A
  flag, a value or the image name of podvm that is not UTF-8 stays
  refused with 125 and one line that names its position.

### Changed: podcrates `v0.88.0`, 2026-12-03

Record: T-2200.
Deployed: version 0.2.0-beta.43.

- podvm takes the shared crates at `v0.88.0`. The crates give the command
  and the environment of the payload to the kernel as bytes.
- The entry with no chroot refuses a payload whose host path is not UTF-8
  with 126 and one line.
- The store copy of QEMU is the release `qemu-11.1.3.1` of
  PodUtils/static-pkgs: QEMU 11.1.3 built from the upstream tag with no
  patch. The firmware files are the same.
- The per-run directory of a Windows or DOS guest is
  `podvm-windows-TAG-RANDOM`, a new name for each run.

### Changed: the payload gets the umask 0022, as docker's, 2026-12-03

Record: T-2180.
Deployed: version 0.2.0-beta.43.

- The payload of `run`, `start`, `restart` and `exec` gets the umask
  0022 on each rung, as docker's. Before, it took the caller's umask, so
  a file that it made had other modes than under docker (QA-B42-09). A
  file that podvm makes on the host for such a verb (`--report`) takes
  0022 too.

### Fixed: a run with `--rm` that a SIGKILL ends leaves no record, 2026-12-03

Record: T-2180.
Deployed: version 0.2.0-beta.43.

- `kill -9` of a foreground `run --rm`, or of the launcher of
  `run -d --rm`, left a `Dead` record in `ps -a`, its tree, and its name
  in use (QA-B42-19). The next command that reads the containers (`ps`,
  `inspect`, `rm`, `rmi`, a `run` or `create` with a name) now removes
  such a record and its tree. A run with no `--rm` keeps its `Dead`
  record, as before.

### Fixed: the store with a relative `PODVM_STORE` or with no `HOME`, 2026-12-03

Record: T-2180.
Deployed: version 0.2.0-beta.43.

- A relative `PODVM_STORE` or `--store` is made absolute against the
  working directory when podvm starts. Before, `pull` failed in its
  middle with "is not an absolute path" (QA-B42-18).
- With `HOME` unset, the store is `.local/share/podvm` under the home of
  the user's entry in `/etc/passwd`, the same store as with `HOME` set.
  Before, the store moved to a directory that the probe chose, with no
  word. A user with no home in `/etc/passwd` gets one line and exit 125
  (T-2251).

### Fixed: `run` of an invalid image reference exits 125, as docker's, 2026-12-03

Record: T-2180.
Deployed: version 0.2.0-beta.43.

- `run` (foreground, `-d`, each tier) gives an invalid image reference,
  and each failure of its pull, exit 125 with one line, as docker's
  `run` does. Before, it gave 1, and `run --pull never` called the name
  "not in the store" (QA-B42-13 of the twelfth outside pass). `create`
  and `pull` keep 1, as docker's.

### Fixed: the machine tier after the external QA of 0.2.0-beta.31, 2026-12-03

Record: T-1954.
Deployed: version 0.2.0-beta.43.

- `--podvm-sealed` takes the bundle of `tar -C DIR -cf bundle.tar .`
  (#516). Before, podvm refused its root entry `./` and blamed `..` or a
  leading `/`. The root entry now changes nothing in the guest, and a
  refusal names its true cause: `..`, a leading `/`, or an empty path.
- A sealed bundle with a directory member over a link of the image to a
  directory (`./var/run/` on Alpine) runs (#538). Before, the guest did
  not unpack it, and podvm waited 120 s and blamed the transport. A bundle
  that does not unpack in the guest now ends the run at once with 125 and
  the reason of the guest.
- stdout and stderr of a machine-tier guest are the bytes of the command
  (#537). Before, podvm replaced each byte that is not UTF-8 with U+FFFD,
  dropped each `\r`, and added a newline after a last line with none.
  podvm now takes away only the `\r` that the tty of the guest puts before
  each `\n`.
- `logs` of a machine-tier container of `run -d` gives the stderr of the
  payload with its stdout, each line whole (#540). Before, the log
  held stdout only, and the stderr of the payload went to a file of the
  keeper that `logs` did not read. `--tail N` counts the lines of both.
- `stop -t N` of a machine-tier container of `run -d` gives the payload
  SIGTERM, waits N seconds, and records the exit code of the payload
  (#539). Before, podvm waited 10 s whatever `-t` said. When the command
  of a guest ends, each process that it left now ends too, as docker ends
  them: before, a process left by the command (`sleep 120 &`) held the
  output open, so a payload that ended on SIGTERM gave no exit code, and
  `stop` recorded 137.

### Added: the unkernel tier takes the kernel bundle of podos and boots with `kw.cache=build`, 2026-12-03

Record: T-2119, T-2120.
Deployed: -.

- `--podvm-tier=unkernel` fetches the kernel bundle of the podos release
  `podos-20261203-ac8389b` (ABI 5: `unkernel.wasm`, `alpine.erofs` and
  `distros.json`, 16 MiB) into `<store>/tools/podos-unkernel-*/` at the
  first run, each file pinned by its SHA-256 and its length, and gives it
  to the runner. A file of another hash or length, a break after five
  tries or a refusal of the host stops the run with one line and exit 125.
  `UNKERNEL_KERNEL_WASM` names another kernel, and podvm then fetches
  nothing.
- The VM boots with `kw.cache=build`: 16 MiB of JIT caches for each vCPU.
  `PODVM_UNKERNEL_KWCACHE=0` keeps the default sizes of the kernel, `big`
  takes 32 MiB, and another value exits 125. A VM of another setting, kernel
  or image is a second warm daemon. The banner names the kernel and the
  setting.

### Added: the root disk of an incus instance in `inspect`, 2026-12-03

Record: T-2114.
Deployed: version 0.2.0-beta.43.

- `inspect --podvm-tier=incus` has the fields `RootDiskBytes` and
  `RootDiskLimitBytes`, in `--format` and in the JSON: `disk.root.usage`
  and `disk.root.total` of `GET /1.0/instances/NAME/state` of a running
  instance. A dash (JSON null) is a value that podvm does not know, and
  `--verbose` names the reason; [the incus tier](docs/incus.md) lists the
  cases.

### Added: the cgroup leg of `probe --json`, 2026-12-03

Record: T-2115.
Deployed: version 0.2.0-beta.43.

- `podvm probe --json` has a key `cgroup`: `delegated` (the directory
  where `run --memory`, `--cpus` or `--pids-limit` makes its leaf, or
  null), `controllers` (the controllers of those limits that the leaf
  gets), `why` (null, or a word: `no-mount`, `cgroup-v1`,
  `no-membership`, `no-write`, `missing-controllers`, `root`,
  `holds-process`, `other-owner`, `controllers-refused`) and `reason`
  (the line). `run` and the probe take one decision, so a caller can
  read podvm's verdict instead of a copy of its rule. The probe writes
  no controller.
- `run` with a limit, where the nearest writable cgroup is the root of
  the hierarchy that the process sees (root in a container with a cgroup
  namespace), now names that cause. Before, the refusal had an empty
  reason.

### Fixed: `cp` onto a mount of a running container as root, 2026-12-03

Record: T-2170.
Deployed: version 0.2.0-beta.43.

- As root, `cp` onto a mount of a running container of the namespace rung
  (its `/tmp`, a volume) and out of it works, as docker gives it:
  `cp f c:/tmp/x` gives a file that `exec c cat /tmp/x` reads. Before, the
  kernel refused podvm the join of the mounts of the run (EPERM), and the
  copy was refused with 125. podvm now joins those mounts through a
  descriptor of the mount namespace that it opens before it joins the user
  namespace of the run. Where the kernel still refuses the join, and for a
  copy into a `--read-only` root, the copy is refused with 125 and a line
  that names the mount.

## 0.2.0-beta.42 (2026-12-03)

### Known gaps: what the checks of 0.2.0-beta.42 prove, and what stays open, 2026-12-03

Record: T-2180, T-2070, T-2087, T-2100, T-2108, T-2170, T-2171, T-2195, T-2054.
Deployed: version 0.2.0-beta.42.

What the checks of this beta prove: the gate and `arm.yml` on
`8f419625`, the nightly trial and `workloads.yml` on `0186f071` (the same
code: `8f419625` changes experiment 356 and the record only), and the gate
on the version commit; the integration tests as uid 1000 (49 binaries, on
`0186f071`); experiments 489 and 490 in full with no OPEN row (T-2105,
T-2106); experiment 492 on a hosted runner with KVM (an OCI image with a
kernel as an incus VM, T-1998); experiment 502 on hosted runners (the
translation cache of qemu-user, 1.64 to 1.74 times, T-2127); and the
twelfth outside pass, blind, as uid 1000 on a test machine that holds no
checkout (T-2180): no P0 finding, and each P1 fault fixed and checked
again on that machine.

Each open fault that a user can meet:

- The namespace rung: `cp` onto a mount of a running container (its
  `/tmp`, a volume) as root is refused with 125 and the name of the mount
  (T-2170); `exec -it CTR sh -i` as root loses its input after Ctrl-C
  (T-2171); podvm's descriptor of the memo of the interposer, and
  `/.podvm/interpose.so`, reach the payload (T-2054, QA-B42-11).
- The syscall tier: `timeout` in the payload does not end its command
  (T-2195).
- A map of one id (no `newuidmap` on the host): an image whose entrypoint
  changes its uid (redis, postgres) exits at once, and `run -d` gives no
  warning (QA-B42-05); a port under 1024 is refused by the host.
- docker differences: `/tmp` is a tmpfs of each run; `-t` with `-d` is
  refused; `-p`, `--mount`, named volumes, `--network` other than `host`,
  `--restart`, `--privileged`, `--cap-add`, `start -a`, `exec -d`, `build`
  and `compose` are refused with 125 and a reason; a name in use exits 1;
  a malformed image reference exits 1; the payload takes the caller's
  umask and the host name; `logs -t`, `--since`, `--until`, `ps --filter
  status=` and `ancestor=`, `restart -t`, `version --format` and `inspect
  --type` are refused by name (T-2180, T-2070, T-2100).
- Without `-i`, `run` and `exec` now give the payload no stdin, as docker
  does: a script that piped input into `podvm run` with no `-i` must add
  `-i` (T-2180, QA-B42-07).

### Changed: the payload gets no stdin without `-i`, as docker's, 2026-12-03

Record: T-2180, T-2070.
Deployed: version 0.2.0-beta.42.

- A behavior change. With no `-i`, `run` (foreground, each tier) and
  `exec` give the payload `/dev/null` as its stdin, and podvm reads
  nothing of its own stdin, as docker attaches no stdin. Before, the
  payload read the caller's stdin, so `podvm run IMAGE cat` in a
  `while read` loop ate the lines of the loop (QA-B42-07 of the twelfth
  outside pass). With `-t` and no `-i` the pty takes no input.
- Migration: add `-i` where data goes into `run` or `exec`:
  `printf 'x\n' | podvm run -i IMAGE cat`. `run -d` and
  `--podvm-sealed` do not change.

### Fixed: a volume at `/dev` gets no file of podvm, 2026-12-03

Record: T-2196, T-2072.
Deployed: version 0.2.0-beta.42.

- A foreground `run -v DIR:/dev` of a user with no root leaves DIR as the
  caller left it again. Since podcrates `v0.87.0` the run left the empty
  files `null`, `zero`, `full`, `random`, `urandom` and `tty` in DIR on the
  host. podvm now gives each volume at or under `/dev` to pod-enter, which
  binds it after its devices, and `run -t` binds no `/dev/pts` or
  `/dev/ptmx` over a volume. The payload sees DIR at `/dev`, as with
  0.2.0-beta.41.

### Fixed: `run` and `create` of an image from an insecure registry hung, 2026-12-03

Record: T-1998.
Deployed: version 0.2.0-beta.42.

- `run`, `run -d` and `create` of an image that podvm pulled from a
  registry named by `--insecure-registry` over plain HTTP hung after
  "Pulling from". The threads of the pull waited for a lock of stderr
  that the run held. They now print their notices, and the run goes on.

### Fixed: `run -t` gives a terminal that the payload can name, 2026-12-03

Record: T-2181.
Deployed: version 0.2.0-beta.42.

- `run -t` and `run -it` of a user with no root give the payload a pty
  whose name resolves in its `/dev/pts` again: `tty` prints `/dev/pts/0`.
  Since podcrates `v0.87.0` it printed "not a tty", and where the
  `/dev/ptmx` of the host is a bind of another devpts instance (an incus
  container) the run failed with "podvm could not open a pty: No such
  file or directory", exit 125 (QA-B42-01 of the twelfth outside pass).

### Fixed: `rmi` of the name of a created container, 2026-12-03

Record: T-2183.
Deployed: version 0.2.0-beta.42.

- `rmi NAME` refuses a name that a container was made from, also where
  another name keeps the image, as the help of `rmi` says. Before,
  `rmi bb:1` untagged the name with exit 0, and `start` of the container
  then failed with "no such image" (QA-B42-06 of the twelfth outside
  pass).

### Fixed: `cp` with a running container after `pivot_root`, 2026-12-03

Record: T-2170, T-2180.
Deployed: version 0.2.0-beta.42.

- `cp` with a running container of the namespace rung works again for a
  path that no mount of the run covers, such as `/etc`. Since podcrates
  `v0.87.0` it failed for a user with "the root of the container is not a
  directory", and for root a copy into `/tmp` exited 0 and landed where
  the run did not see it.
- A copy onto a mount of the run (its `/tmp`, `/proc`, `/dev`, a volume)
  or of a directory that holds one goes through the mounts of the run, as
  docker gives it (QA-B42-03 of the twelfth outside pass): `cp f c:/tmp/x`
  gives a file that `exec c cat /tmp/x` reads. Where the kernel refuses
  podvm the join of those mounts (root), and for a copy into a
  `--read-only` root, the copy is refused with 125 and a line that names
  the mount. Stop the container, or use `podvm exec`.

### Fixed: the open findings of the outside passes before 0.2.0-beta.42, 2026-12-03

Record: T-2070, T-2087, T-2088.
Deployed: version 0.2.0-beta.42.

- `run --rm -it` and `exec -it` with a pipe on stdin end with the code of
  the payload. Before, podvm ended with 129 after the payload, and `run
  --rm` left a `Dead` record.
- `-w` and `--workdir` of `run` and `create` refuse a relative path with
  125, as docker does. `-e=A=1` and each other short flag with `=` read
  the value after the `=`, as docker does.
- `podvm help VERB` prints the help of the verb. `system df` with an
  unknown option prints the usage of `system df`.
- A message of an image error shows each control character of an outside
  text as an escape: `load` of a damaged file prints one readable line.
- `cp` out of a container of the userland rung keeps the target of a
  symbolic link as the container reads it (`/tmp/f`), not the path of the
  store (PodUtils/podvm#495).
- `lab profiles` and `lab scenarios` refuse an extra word: an operand
  with 1, an option with 125 (PodUtils/podvm#486).
- The `exec` proxy of `remote ssh forward` exits with the code of its
  program, 128 plus a signal (PodUtils/podvm#502).
- `inspect --format` takes `.ManifestDigest` and `.PulledAt`
  (PodUtils/podvm#524).
- The line and the help of `exec` with a fresh entry say that it is in
  the process table of this machine; they said "not the process table"
  (PodUtils/podvm#510). The help of `--rm` says that the extracted rootfs
  of the image stays in the store. The help of `--podvm-sealed` says that
  an empty `argv` runs the command of the image (PodUtils/podvm#517).

### Fixed: a child that cannot arm Syscall User Dispatch, 2026-12-03

Record: T-2160.
Deployed: version 0.2.0-beta.42.

- On the native-static rung and the syscall tier, a fork child or a new
  thread whose arm of Syscall User Dispatch fails now ends the process
  with 125 and one line. Before, it ran unarmed: its calls and absolute
  paths went to the host. A seccomp filter of the payload or the sysctl
  `kernel.syscall_user_dispatch=0` can make the arm fail.

### Changed: podcrates `v0.87.0`, 2026-12-02

Record: T-2128.
Deployed: version 0.2.0-beta.42.

- podvm takes the shared crates at `v0.87.0`. On the namespace rung,
  pod-enter enters the tree with `pivot_root`, and a payload of uid 0 runs
  in a nested user and mount namespace, so that it cannot remount a `:ro`
  volume writable or leave the tree (PodUtils/podvm#695). A payload of
  host root cannot write `/proc/sys` or `/proc/sysrq-trigger`, and the
  ambient capabilities of the caller do not reach the payload.
- An image with no `/tmp` runs on the namespace rung: pod-enter makes the
  directory. Before, the run fell back to chroot and said so. An image
  whose `/tmp` is a symbolic link or a file is refused with 125; before,
  it ran on chroot.
- Where the setup of the namespace rung fails at the entry, a payload of
  uid 0 is refused with the cause, not run on chroot.
- `exec` of a run keeps the `/etc/hosts` of the run as one file: the
  completion no longer replaces it and writes it back.
- Some failure lines of the crates change: the words of the system have no
  ` (os error N)`, and an `https://` proxy is named as a proxy over TLS,
  which podvm's dialers do not take.

### Changed: the VM of the unkernel tier turns guest ASLR off, 2026-12-02

Record: T-2120 (lever 1).
Deployed: version 0.2.0-beta.42.

- `--podvm-tier=unkernel` boots its VM with guest ASLR off (as
  `norandmaps` does): the shell, make, as, ld, ld.so and the shared
  libraries map at the same guest addresses in each process, and the JIT
  of unkernel reuses their code from one process to the next. Measured
  on a C build in the guest: 33 to 36 % less time for 200 starts of a
  shell, 31 to 40 % for 10 `gcc -c` of an empty file, 8 to 15 % for a
  17-file build on 1 vCPU. It changes guest addresses only: the boundary
  (WebAssembly in node) and the host's ASLR stay.
  `PODVM_UNKERNEL_ASLR=1` keeps guest ASLR on, in a second warm VM; a
  value other than 0, off, 1 or on is an error (exit 125). The banner of
  the tier says which setting runs, and `unkernel-oci daemon status`
  shows it (`aslr`).

### Fixed: the files of the machine tier go to the store; `ps` has docker's order, columns and times, 2026-11-27

Record: T-2100 (OR-B41-02, OR-B41-17), T-2108 (OR-B42-08), T-2079 (OR-B39-19).
Deployed: version 0.2.0-beta.42.

- The copy of QEMU, the records and logs of each machine and the base
  caches of a Windows or DOS guest go to the store (`PODVM_STORE`, else
  `XDG_DATA_HOME/podvm`, else `HOME/.local/share/podvm`) or to the
  directory of their own variable. Before, the records of a machine and the
  base caches went under `$HOME` also where `PODVM_STORE` was set, and a
  run with a read-only home failed. The sockets of a machine stay in
  `XDG_RUNTIME_DIR`: a socket path has a limit of 108 bytes.
- `ps` lists the newest container first. CREATED is the age ("5 minutes
  ago", the new field `.RunningFor`), STATUS has the time of the state
  ("Up 5 minutes", "Exited (3) 2 hours ago"), and an empty PORTS column
  stands before NAMES, as docker has them. The age in CREATED of `images`
  takes docker's words too ("About an hour ago", "2 weeks ago").
- `ps` shows the command of a detached guest of the machine tier, not
  `(linux guest)`. `verify` names an image as `images` does (`dup:1`, not
  `docker.io/library/dup:1`).
- `rm -f` of a container that is not there names it and exits 0, as
  docker does. The usage of `rmi` says that `-f` does not remove an image
  that a container uses.

### Fixed: `inspect` of a container gives docker's `.Mounts` and `.HostConfig.Binds`, 2026-11-27

Record: T-2108 (OR-B42-08).
Deployed: version 0.2.0-beta.42.

- The record of a container keeps one list of the mounts of its run: each
  `-v` and each `--tmpfs`, the same for each rung and tier. `inspect`
  gives docker's `.Mounts` (one object for each `-v`, with `Type`,
  `Source`, `Destination`, `Mode`, `RW` and `Propagation`; `[]` where there
  is none), `.HostConfig.Binds` and `.HostConfig.Tmpfs`. Before, `.Mounts`
  and `.HostConfig` were unknown fields, and
  `{{range .Mounts}}{{.Source}}:{{.Destination}}{{end}}` failed with exit 1.
- A record of an older podvm has no list: `inspect` reads its mounts from
  `PODVM_BINDS` and `PODVM_TMPFS` of the record.

### Fixed: the init of the image on the namespace rung applies `--ulimit`, no-new-privileges and `--device`, 2026-11-27

Record: T-2017.
Deployed: version 0.2.0-beta.42.

- `run --podvm-init=image` on the namespace rung (in the foreground, with
  `-d`, and with `create` and `start`) applies `--ulimit` and
  `--security-opt no-new-privileges` (also `--cap-drop ALL`) to the init
  of the image before its exec, so systemd and each service get them, and
  to the command of the run. Before, the run refused these flags with 125.
- A `--device` that reads, and each volume at or under `/dev` or `/run`,
  is a bind on the mount of the init there. Before, the `/dev` of the init
  covered it.
- `--podvm-confine` stays refused by name with 125: its seccomp filter and
  its Landlock domain deny the mounts and the namespaces that systemd makes
  as PID 1. A `--device` with `w` and no `r` is refused by name with 125:
  no interposer loads in the init. `exec` into the init gets no limit, as
  on the namespace rung.
- Not measured: this host gives no user a subordinate range, so experiment
  465, clause 12, did not run.

### Added: an OCI image with a kernel runs as an incus VM, 2026-11-27

Record: T-1998 (partial: the hosted proof remains).
Deployed: version 0.2.0-beta.42.

- `--podvm-vm` with `--podvm-tier=incus`, `--podvm-init=image` and
  `run -d` or `create` makes the instance a VM (PodUtils/podrunner#316,
  [incus](docs/incus.md)). podvm writes an ext4 file system of the image
  with 8 GiB free into the one partition of a GPT, as qcow2, and imports
  it once for each digest; the
  kernel and the initrd of the image boot it directly (`raw.qemu`).
  incus-agent starts from the drive of incusd, so `exec` and `wait` work.
- An incusd with no VM driver, an image with no kernel, initrd or driver of
  the VM, and a flag that a VM does not hold are refused by name with 125.
- `kvm.yml` has the job `incusvm`, which runs experiment 492.

### Fixed: `--format` reads docker's `{{json .}}`, `table`, `range` and `index`, 2026-11-27

Record: T-2087 (OR-B40-15), T-2108 (OR-B42-08).
Deployed: version 0.2.0-beta.42.

- `--format` of `ps`, `images`, `inspect` and `system info` reads a part
  of Go's templates: fields (`.`, `.A.B`), strings, integers, `( )`, `|`,
  `range` ... `end`, and the functions `json`, `index`, `join`, `upper`,
  `lower`, `len` and `println`. `{{json .}}` prints the whole row, or the
  document of plain `inspect`. `ps` and `images` take the `table` prefix
  (a header and columns aligned as docker aligns them; `table` alone is the
  default table) and `json` alone. Before, each of these forms was refused
  with exit 1.
- `if`, `with`, a variable and each other function are refused by name
  with one line and exit 1. `inspect` with a template that fits no image
  and no container names the field that fails for each kind.

### Fixed: the pty of `-it` is the controlling terminal of the payload, 2026-11-27

Record: T-2070 (OR-B38-17), T-2087 (OR-B40-13).
Deployed: version 0.2.0-beta.42.

- `run -it IMAGE sh` and `exec -it CTR sh` into a `run -d` give the shell
  the pty as its controlling terminal on the namespace rung of a user and
  on the userland rung of a host with no user namespace (a GitHub
  runner). The shell no longer says "can't access tty; job control turned
  off": its group is the foreground group of the pty, Ctrl-C ends its
  foreground job and the shell goes on, and Ctrl-Z stops the job. podvm
  leads the session of the pty, as the parent of the payload. Where a
  shell started podvm, podvm forks once at its start to lead that
  session; before, the payload of such a run stayed in the caller's
  session, with the caller's terminal.
- Known gap: on the namespace rung of root and with `-t` and no `-i`, the
  pty is still the controlling terminal of no process. That needs the
  session of the payload in podcrates (podcrates@T-927, COORD-188).

### Fixed: findings of the outside passes: arguments that are not UTF-8, the least memory of a guest, the banner of `probe`, 2026-11-27

Record: T-2087 (OR-B40-09), T-2108 (OR-B42-04), T-2100 (OR-B41-15),
T-2070 (OR-B38-10).
Deployed: version 0.2.0-beta.42.

- An argument that is not UTF-8 gives one line with its position and
  its class, and exit 125: a flag, a value or the image name of podvm
  (`argument 3 ("caf\xe9") is not UTF-8: podvm takes its flags, their
  values and the image name as UTF-8`), or a word of the payload, which
  each tier hands to the plan of pod-enter, a UTF-8 text. Before, each
  had the same line, with `U+FFFD` for each byte. A word of the payload
  cannot pass as bytes yet.
- `--podvm-mem` takes 256M or more. A smaller value is refused before
  the boot with a line that names the minimum ("the machine tier needs
  at least 256 MiB"); before, `--podvm-mem 64M` gave "the guest ended
  before it gave the exit code of the payload".
- The banner of `podvm probe` gives the namespaces, the `pids:` cell and
  the "does NOT provide" words of a foreground `run` of its caller, as
  the banner of `run` does, with a line that says so. Before, it said
  `namespaces: mount-only`, no user or PID isolation and no `/proc` on a
  host where `run` opens user+pid+uts+mount and a `/proc`.

### Fixed: each number flag is refused outside its range with one true line, 2026-11-27

Record: T-1947.
Deployed: version 0.2.0-beta.42.

- Each number that a flag or a variable takes goes through one bounded
  parser with a range: `--timeout`, `--podvm-timeout`, `stop -t`,
  `--pids-limit`, `--cpus`, `--memory`, `--storage-opt size=`,
  `--tmpfs P:size=`, `--podvm-mem`, `--podvm-cpus`, `--ports`, `-p`,
  `--podvm-channel`, `--allow-connect`, `kill -s`, `--ulimit`, `logs --tail`
  and `--limit-bytes`, `windows --max-bytes`, the flags of `notebook`,
  `PODVM_INIT_BOOT_TIMEOUT` and `PODVM_WINDOWS_INSTALL_MEM`, `_CPUS` and
  `_DEADLINE`. A value out of the range, a sign, an exponent, a word and a
  value that overflows give one line with the flag, the range and the
  value (`--pids-limit takes a count of processes from 1 to 4194304, not
  "-1"`), and exit 125. Before, an overflow said "takes bytes with b, k, m
  or g" or "takes a count of processes", `--cpus 0.001` gave a share of
  0 %, `--pids-limit` took a count that the kernel refuses later, and a
  bad `PODVM_WINDOWS_INSTALL_MEM` was ignored.
- `stop -t -1` and `kill -s -1` say what is wrong with the value; before,
  they said that "-1" is an unknown option.
- `--memory`, `--storage-opt size=`, `--tmpfs size=` and `--podvm-mem` take
  the one spelling of a size (`512m`, `1GiB`, `100b`, `1gb`) up to
  9223372036854775807 bytes, docker's bound. `--podvm-mem` over it was
  taken before.
- Two processes that write the table of containers at once lose no write,
  and an end of a run that the table refuses goes to a file beside the
  record (`end.json`) that the next reconcile reads. Both are podcrates'
  (T-872, PodUtils/podvm#568, taken in `6b5a6cb`; `v0.86.0` has them); a
  test now holds the two writers.

### Added: the machine tier boots the kernel of the image, 2026-11-27

Record: T-1994 (PodUtils/podrunner#316 ask 2).
Deployed: version 0.2.0-beta.42.

- `PODVM_MACHINE_IMAGE_KERNEL=1` boots the one kernel of the image
  (`/boot/vmlinuz-RELEASE` or `/usr/lib/modules/RELEASE/vmlinuz`) in place
  of the pinned Alpine kernel, and `PODVM_MACHINE_IMAGE_KERNEL=RELEASE` the
  kernel of that release. The guest boots on the root disk of the image,
  with systemd as PID 1 for `--podvm-init=image`, a 9p volume, the
  network, `--storage-opt size=` and `run -d`. podvm loads the modules of
  the run out of `/lib/modules/RELEASE` of the image, with their
  dependencies from its `modules.dep`, and decompresses `.ko.gz`, `.ko.xz`
  and `.ko.zst` itself. With no value or `0` the pinned kernel boots, as
  before.
- A driver that the run needs and the kernel of the image lacks
  (virtio_pci, virtio_blk, ext4, overlay, virtio_net, 9p, virtio_console,
  the serial console) exits 125 before the boot, with one line that names
  it and its config symbol. An image with no kernel, a release that it
  does not have, `PODVM_MACHINE_KERNEL` beside the variable,
  `PODVM_MACHINE_ROOT=initramfs`, `--podvm-engine` and an arm64 guest exit
  125 by name. A saved state does not serve the route.

### Fixed: `cp` streams a tar and keeps the time, refusals exit 1, the words of the outside pass, 2026-11-27

Record: T-2108 (OR-B42-05, OR-B42-06, OR-B42-07, OR-B42-08).
Deployed: version 0.2.0-beta.42.

- `cp NAME:PATH -` writes a tar of the path to stdout, and `cp - NAME:PATH`
  unpacks a tar from stdin into the directory PATH, as docker does. The
  entries going out are named by the last name of the path (`./` where it
  ends with `/.`) and are owned by 0:0. A tar going in keeps the mode and
  the time of each entry. A name above the destination (`..`), a link on
  the way, a special file, a damaged or empty stream and a destination that
  is not a directory are refused with exit 1 and the name of the entry; no
  file lands outside the root of the container. A tar going out is checked
  for special files before its first byte. A terminal on stdout or stdin is
  refused. The row `-` of the parity table is `Native` now.
- `cp` of a directory with no `-r`, of a FIFO or another special file, and
  of two named sides, and `wait` of a container that was never started, exit
  1 (a refusal after the flags parsed, as the published table says), not
  125. `wait` of a created container says that it was never started and
  names `podvm start`. A flag that does not parse stays 125.
- `cp` keeps the modification time of each file, directory and link, in
  both directions, and never follows a link to set it. The access time is
  the modification time, as docker sets it.
- `-v H:G:overlay`: the help of `-v` and `docs/limits.md` name the limit of
  a lower file whose owner the user namespace does not map (`EOVERFLOW`,
  "Value too large for data type", at the copy-up). podvm does not walk the
  lower tree at the start: a tree that the payload only reads is a normal
  use.
- The warning "other users can read the container table" names the real
  modes now, and it appears only where the table or `containers/` is open to
  group or other. A store root of mode 755 with a table of 0600 and
  `containers/` of 0700 gives no warning, and `podvm doctor` says so.
- `-q` silences the `--user` line (the payload keeps the caller's access).
- `-v H:G:ro,rw` is refused (a conflict) where `ro` won silently.
- A line of an env file with a name that has white space (`export I=9`,
  `FOO BAR=2`, `FOO =2`) or that starts with a digit (`1BAD=1`) is refused
  with the line number. A value keeps its trailing space (and its leading
  one), as docker keeps it. Before, `B = x` was read as `B= x`.
- `stop -t -1` is refused with a line that says why: a wait for ever has
  no bound, and every wait of podvm has one. Give the seconds, as
  `-t 3600`.
- Left open with a reason (`TODO/cli.md`, T-2108): the order and the columns
  of `ps`, `{{json .}}`, `range` and `table` templates, the names of
  `verify` and `images` for an import, `doctor` and QEMU, the variables
  `PODVM_*` and the descriptor 17 of the payload, and `upperdir=` in the
  mount table.

### Fixed: `--read-only` keeps the namespace rung with a read-only root, 2026-11-27

Record: T-2108 (OR-B42-02).
Deployed: version 0.2.0-beta.42.

- Where the probe selects the namespace rung, `--read-only` no longer puts
  a run on the userland rung. A foreground `run`, `run -d`, `create`,
  `start` and `exec` keep the namespace rung, and the root of the payload
  is a bind of the tree that podvm remounts read-only in a mount namespace
  that it owns. A write to the root fails with `EROFS`, also by a raw
  `syscall` instruction. `/tmp`, each `--tmpfs` (with `size=` too), each
  volume with its own mode, and `/dev` stay writable. Before, a run of a
  user with no root got the userland rung and the PID table of the host,
  `--tmpfs P:size=N` was refused, and a raw `openat` of a dynamic payload
  wrote a file in the host's `/tmp`.
- For a user with no root and for uid 0 of a user namespace of one id, the
  payload cannot remount `/` writable (`EPERM`, T-2105). Known gap: a
  payload of root can, and can then write the tree of its container.
- A run where podvm owns no mount namespace (`PODVM_USERNS=0` of a user
  with no root, a forced launch rung, `--podvm-init=image`) keeps the
  read-only layer of the interposer, as before. An `exec` that does not
  join a running container with `--read-only` refuses by name.
- The removal of a tree detaches a mount that another mount at the same
  path hid, in more passes; before, one pass left it, and the tree stayed.

### Fixed: `run -d` with an `:overlay` volume gives the payload the device nodes, 2026-11-27

Record: T-2107.
Deployed: version 0.2.0-beta.42.

- As a user with no root, `run -d`, `create` and `start` with an
  `:overlay` volume gave the payload regular files for `/dev/null`,
  `/dev/zero` and `/dev/urandom` (the last one ended after 1 MiB) and no
  `/dev/ptmx`. The launcher takes a user and a mount namespace of its own
  for the layers, and pod-enter binds the devices of the host only in a
  user namespace that it makes itself. The launcher now binds the devices
  (`null`, `zero`, `full`, `random`, `urandom`, `tty`) and gives the tree a
  new devpts instance with its `ptmx`, as a run with no volume does, and
  `exec` into the unit sees them. The code is one module,
  `podvm_enter::devices`, which a foreground run uses too. As root the
  launcher binds nothing: the nodes of the image are real ones.

### Fixed: the payload no longer changes a mount of its run on most paths of the namespace rung, 2026-11-27

Record: T-2105 (PodUtils/podrunner#378).
Deployed: version 0.2.0-beta.42.

- A foreground `run` of a user with no root, `exec` into it, `run -d`,
  `create` and `start` with an overlay volume, and each verb of uid 0 of a
  user namespace of one id put the payload in a user namespace under the
  one that made the mounts of the run. The payload stays uid 0. A remount
  of a `:ro` volume writable, a remount that clears `nosuid`, `nodev` or
  `noexec`, a remount of `--tmpfs GUEST:size=N` with another size, and an
  unmount of a volume or a tmpfs fail with `EPERM`, also in a mount
  namespace that the payload opens. Before, each of them worked, and a
  write through the volume changed the host file.
- Known gap: `run -d`, `create` and `start` of a user with no root (with
  no overlay volume), each verb of root, and a foreground run with the
  subordinate range keep the fault until pod-enter nests the payload. On
  each path of the rung, a payload of uid 0 can leave the `chroot` of the
  tree and open host files with the rights of its ids, the source of a
  `:ro` volume included; this needs `pivot_root` in pod-enter. Where
  this matters, use `--podvm-confine` (measured as uid 1000: Landlock
  refuses the remount, and the write to the host file after the way out)
  or a copy of the data.

### Fixed: four findings of the external QA of 0.2.0-beta.31, 2026-11-27

Record: T-1953 (PodUtils/podvm#547, #558, #560, #566).
Deployed: version 0.2.0-beta.42.

- A run that enters chroot because the image has no `/tmp` mount point now
  names `chroot` in `--report`, `inspect` and the container record, and
  `--strict` refuses it for the rung. `run -d` of such an image is refused
  at once: a detached container has a PID namespace, which only the
  namespace rung gives. `create` makes the record, and `start` refuses it.
- `probe --cached` is served from the second call on for a caller with no
  capability: the key of a run in a mount namespace that podvm made reads the
  namespace that the run came from. That entry keeps its answer in
  `$store/probe-userns.json`; `pull` keeps `$store/probe.json`, so neither
  replaces the other.
- The reach check of the source fixup takes the first answer of the host: a
  301, 302 or 308 from `security.ubuntu.com` is an answer over HTTPS, and the
  host of the redirect is not asked and not named in an error.
- A SIGTERM, SIGINT or SIGHUP to a foreground run of a Windows or DOS guest
  ends the emulator and its children, removes the run directory (about a
  hundred megabytes) and ends podvm with 143, 130 or 129. Before, SIGTERM
  ended podvm and left the directory and the children of the emulator.

### Added: `run -d` of a guest with systemd as PID 1, and its stop, 2026-11-26

Record: T-1994 (PodUtils/podrunner#313 ask 2).
Deployed: version 0.2.0-beta.42.

- `run -d --podvm-tier=machine --podvm-init=image` starts a guest that
  stays, with systemd of the image as PID 1. `ps`, `logs`, `exec` (with
  `-e` and `-w`), `stop`, `inspect` and `rm` serve it. `exec -t` is
  refused by name, as for each guest of the machine tier.
- `stop` of a guest of the machine tier gives the command SIGTERM, as
  `docker stop` does, and the exit code of the command is the exit code
  of the container. Before, `stop` ended the emulator, and the record had
  no exit code.
- A signal to a foreground run with systemd as PID 1 now reaches the
  command: the reader of signals in the guest had no input there.

### Added: a writable host volume that the host user can remove, 2026-11-26

Record: T-2103 (PodUtils/podrunner#371).
Deployed: version 0.2.0-beta.42.

- `-v HOST:GUEST:mapped` (and `mapped,ro`) on the machine tier gives the
  directory HOST to the guest as a 9p share with
  `security_model=mapped-xattr,fmode=0644,dmode=0755`, mounted with
  `access=client`. A user of the image writes as its own uid. The guest
  owner and mode live in `user.virtfs.*` attributes of the host files. The
  host user owns each file (0644, a directory 0755) and removes it with no
  root. A file system of HOST with no user attributes, a kernel with no 9p
  module, a saved state, each other tier, `overlay` and a host file refuse
  the mode by name with 125.
- `podvm volume rm --podvm-tier=incus HOST...` removes a host directory
  that incus instances wrote in as the ids of their maps. Each run of the
  incus tier with a writable volume records the id map of its instance in
  the store. The removal starts one short instance with each recorded map
  (no image, no NIC, HOST as its disk device). The root of that map removes
  what it can, and podvm removes the rest as the caller. No id of the
  caller goes into a map. HOST must be a directory of the caller, not a
  link, not `/`, not the home directory, with no mount under it.

### Fixed: `--env-file`, `run -d`, `--tmpfs` mode, `cp` and `exec` faults of the outside passes, 2026-11-26

Record: T-2070 (OR-B38-11, OR-B38-12, OR-B38-16, OR-B38-07, OR-B38-14), T-2079 (OR-B39-15), T-2087 (OR-B40-12).
Deployed: version 0.2.0-beta.42.

- `--env-file` takes a line with a name and no `=` as docker does: the
  value of the name in the environment of the caller, and nothing where the
  caller has none. A UTF-8 byte order mark on line 1 is no part of the
  first name. White space in a bare name is refused with its line number.
- `run -d IMAGE /nonexistent` ends with 127 (126 for a command that is not
  invocable), as the foreground `run` and docker do. Before, it ended with
  125.
- `--tmpfs P:mode=M` gives the mode M to the directory of the run. A mode
  that is not octal up to 7777 is refused by name. A tmpfs with `size=` has
  the mode 1777 of the kernel; each other mode is refused by name, and no
  line was given before.
- `cp -r` onto an earlier copy of a tree with links replaces a link of the
  destination by the link or the file of the source, and writes through
  none. Before, it stopped half way. The lines of `cp` name the path of the
  container, no more a path of the store.
- `exec` of a run with no `--add-host` of its own keeps the edits of the
  payload to `/etc/hosts`. Before, each `exec` wrote the file again.

### Fixed: a foreground run of a user with no root leaves no zombie, 2026-11-26

Record: T-2087 (OR-B40-05, the follow-up of experiment 485).
Deployed: version 0.2.0-beta.42.

- After a foreground `run`, `system info` or `probe` of a user with no
  root, PID 1 of podvm's namespace ended after podvm and stayed a zombie
  until the init of the host reaped it. podvm now reaps it, except while
  the fill of a spare tree runs (`PODVM_SPARE_TREE=0` turns it off). The
  launcher of `run -d` outlives the verb by design, as the shim of docker
  does, and the init or the subreaper of the caller reaps it.

### Changed: the saved state of a machine guest holds systemd as PID 1, 2026-11-26

Record: T-1994, T-2008 (PodUtils/podrunner#313 ask 2, PodUtils/podrunner#355).
Deployed: version 0.2.0-beta.42.

- The default `run --podvm-tier=machine --podvm-init=image` of an image
  whose init is systemd saves and loads its state on the root disk of the
  image, with systemd as PID 1 of the guest. The first run saves the
  state; each later run starts from it in seconds.
- A run with `--podvm-channel` and `--pids-limit` gets its own socket,
  guest port and limit after the load, as on the route before.
- The state of one root disk never loads with another: the SHA-256 of
  the disk is a part of the fingerprint of the state.
- `PODVM_MACHINE_ROOT=initramfs` keeps the state of earlier releases, with
  systemd in a PID namespace.

### Added: `inspect` gives `.UnpackedBytes`, the unpacked bytes of an image, 2026-11-26

Record: T-2104 (PodUtils/podrunner#372).
Deployed: version 0.2.0-beta.42.

- `podvm inspect --format '{{.UnpackedBytes}}' IMAGE` and the JSON of
  `inspect` give the bytes of the unpacked root file system of the image:
  the sum of the sizes of the regular files of the layers after the
  whiteouts and the replacements of newer layers, each inode once. The
  number is known before the first run. `pull`, `load` and `import`
  measure it from the layers with the stream that the incus tier measures
  (`pod_extract::flatten`) and keep it in the record.
- A record of an older podvm has no value: the first `inspect` measures it
  from the layers in the store and keeps it. Where podvm cannot tell (a
  layer is not in the store, a layer does not read), the field is null in
  the JSON and `-` in a template, and `inspect --verbose` prints the reason
  on stderr. A failed measure never fails `pull`, `load` or `import`.
- `inspect --verbose` is no longer refused for an image: it prints the
  reason of a dash.

### Added: `-v HOST:GUEST:overlay`, a read-only host directory with a writable layer, 2026-11-26

Record: T-2101 (PodUtils/podrunner#368).
Deployed: version 0.2.0-beta.42.

- `-v HOST:GUEST:overlay` gives the directory HOST as the read-only lower
  layer of an overlayfs mount on GUEST, on the namespace rung, for a
  foreground `run`, `run -d`, `create` and `start`. Each write, `chmod`,
  `unlink` and `rename` goes to an upper layer in the tree of the
  container in the store, and no change reaches HOST. A removed file of
  HOST is a whiteout of the upper layer. `rm`, and the end of `run --rm`,
  remove the layer with the tree.
- Each rung and tier that cannot hold the layer refuses it by name with
  125: the userland rung, the syscall, emulate, machine, incus and runsc
  tiers, `--podvm-init=image`, a foreground run of uid 0 and
  `PODVM_USERNS=0`. `overlay` with `ro` or `rw` is a flag error.
- `system info --format '{{json .VolumeOverlay}}'` names the rungs that
  hold the mode, and whether the rung of this host is one of them.
- The removal of a tree opens a directory of mode 0000 (the `work/work`
  directory of overlayfs). Before, musl's `O_ACCMODE` removed `O_PATH`
  from the open, and the removal failed with "Permission denied".

### Fixed: the group number of a superblock copy past group 65535, 2026-11-26

Record: T-1968 (PodUtils/podcrates#273).
Deployed: version 0.2.0-beta.42.

- The ext4 writer of the machine tier records 65535 as the group number
  of a superblock copy past group 65535, as `mke2fs` does. Only a disk
  over 8 TiB has such a group.

### Changed: a foreground run of uid 0 has a PID namespace, 2026-11-26

Record: T-2054 (item 1).
Deployed: version 0.2.0-beta.42.

- On the namespace rung, a foreground `run` of uid 0, and a run with
  `PODVM_USERNS=0`, now has a PID namespace with `podvm-init` as PID 1, as
  `run -d` has. Before, the payload saw each process of the host and the
  command line of podvm, and held a descriptor of the image lock. Now it
  sees only the processes of its run, PID 1 reaps each orphan at once, and
  podvm keeps the lock.
- `--init` holds for such a run, and the banner, `inspect` and the manual
  name the PID namespace.
- Where the namespace rung falls back to chroot (an image with no `/tmp`),
  the run has no PID namespace, as before.

### Fixed: a foreground run reaps an orphan of the payload at once, 2026-11-26

Record: T-2087 (OR-B40-05).
Deployed: version 0.2.0-beta.42.

- In the PID namespace of a foreground run of a user with no root, an
  orphan of the payload that exited stayed a zombie until the run ended:
  podvm was the child subreaper. podvm is no longer a subreaper in its own
  namespace, so PID 1 (`podvm-init`) reaps each orphan at once, as the
  PID 1 of docker does. The end of the run, and the bound of `--timeout`,
  kill each process of the namespace, so no process of the payload stays
  after the run.

### Changed: systemd of the image is PID 1 of a machine guest, 2026-11-26

Record: T-1994 steps 2 and 3 (PodUtils/podrunner#313 ask 2,
PodUtils/podrunner#316 ask 2), T-2002.
Deployed: version 0.2.0-beta.42.

- `run --podvm-tier=machine --podvm-init=image` of an image whose
  `/sbin/init` is systemd boots systemd as PID 1 of the guest, on the
  root disk of the image, with or without the saved state (see the
  section above). The command runs in the unit
  `podvm-run.service` after `systemctl is-system-running` gives
  `running` or `degraded`, and its exit code is the exit code of the run.
- A unit that does not start, or an init that is not ready within
  `PODVM_INIT_BOOT_TIMEOUT` (180 s), ends the run with one line and 125.
- The saved state keeps its priority (call C27). An image whose init is
  not systemd keeps the PID namespace.

### Added: `--tmpfs PATH:size=N` is a tmpfs with a limit, 2026-11-26

Record: T-1968, T-2102 (PodUtils/podvm#667, PodUtils/podrunner#296 ask 5).
Deployed: version 0.2.0-beta.42.

- On the namespace rung, `--tmpfs PATH:size=N` is a tmpfs in memory of N
  bytes for `run`, `run -d` and `create`. A write past N fails with "No
  space left on device". `exec` sees the mount of the run. `inspect`
  (`.Tmpfs`) and `run --report` (`tmpfs`) name it as memory. Before, it
  was a directory with no limit, and `run -d` refused it.
- Each other rung refuses such a run by name with 125, and podvm never
  gives a directory with no limit in its place. On the syscall tier,
  `--tmpfs /tmp:size=N` stays the cap of its handler. `size=0` is docker's
  "no limit" and gives the directory of a foreground run, as before.

### Changed: podcrates `v0.86.0`, 2026-11-26

Record: T-2102.
Deployed: version 0.2.0-beta.42.

- podvm takes the shared crates at `v0.86.0`. Some failure lines of the
  crates change: a refused TLS certificate is named in words (for example
  "invalid peer certificate: a certificate that no trusted CA signed"),
  a CA bundle that does not read names its path once, and the lines of
  the crates keep the cause of a failure and drop ` (os error N)`.

### Fixed: a C build on the syscall tier no longer spins for ever, 2026-11-26

Record: T-1991 (PodUtils/podrunner#308, item 3).
Deployed: version 0.2.0-beta.42.

- On `--podvm-tier=syscall`, `cargo doc` of ripgrep printed `Compiling
  ripgrep` and then nothing: `cc1` of the vendored PCRE2 spun in a hash
  table with no empty slot. podvm's handler gives the payload its break
  (`brk`), and a shrink kept the old bytes of the pages above the new
  break. glibc's `calloc` does not clear memory that `sbrk` gives, so a
  break that grew again gave a table full of old data. The handler now
  discards each page above a shrunk break, as the kernel does, and a later
  growth gives zeros. Where it cannot discard the pages, the break does not
  move, as a failed `brk`.
- A static PIE program whose break cannot go just after it gets a break
  where the kernel puts a map. Before, each `brk` of such a program failed.

### Fixed: `rmi` and `image prune` remove the machine files of an image, 2026-11-26

Record: T-1994.
Deployed: version 0.2.0-beta.42.

- `rmi` of the last name of an image, and `image prune`, remove the root
  disk, the base archive and the saved states of the image from the store
  (`machine/`). Before, they stayed for ever. A second name or a container
  that keeps the image keeps its files. A file that a build or a save of a
  run holds under its lock stays, and a line names it.
- `image prune` also removes the machine files of a digest that no image
  names.
- `system df` counts the machine files in a new line, and in "Reclaimable".

### Fixed: an image with many extended attributes keeps all of them, 2026-11-26

Record: T-1999.
Deployed: version 0.2.0-beta.42.

- The incus tier and the machine tier read the extended attributes of a
  file of the image into a buffer of 4096 bytes. A file with more names
  lost all its attributes with no message. podvm now sizes the buffer from
  the kernel, and a read that fails stops the build with a line that names
  the file.

### Changed: the root of a machine guest is a disk of its image, 2026-11-26

Record: T-1994 (PodUtils/podrunner#313 ask 2, PodUtils/podrunner#316
ask 2), T-1999.
Deployed: version 0.2.0-beta.42.

- `run --podvm-tier=machine` of an x86_64 image boots from a read-only
  ext4 disk of the image, which podvm writes once for each image digest
  into the store. A second run of the digest uses the same disk. The
  initramfs holds only podvm and its modules, so the memory of the guest
  does not grow with the size of the image.
- The disk keeps owners, modes, hard links, `security.capability`,
  `user.*` attributes and POSIX ACLs: a file with `cap_net_raw+ep` in the
  image has that capability in the guest.
- A write to the root goes to a tmpfs, or to the disk of `--storage-opt
  size=`, and never to the cached disk. A damaged disk is found and built
  again.
- `PODVM_MACHINE_ROOT=initramfs` selects the root of earlier releases.
  `--podvm-engine` and the saved state of `--podvm-init=image` keep that
  root. [Limits](docs/limits.md) has the rules.

### Fixed: the incus tier keeps the hard links of an image, 2026-11-26

Record: T-2079 (OR-B39-08).
Deployed: version 0.2.0-beta.42.

- An image that the incus tier imports from the extracted tree (an image
  whose layers podvm cannot stream) keeps its hard links: each name of a
  file after the first is a hard link, as in the image. Before,
  `busybox:1.36` on this path took 392 MiB in `/bin` of each instance;
  now it takes 1 MiB. The streamed import already kept the links.
- The space check before the import counts the bytes of a linked file
  once.

### Added: a sized writable disk for a guest of the machine tier, 2026-11-26

Record: T-1968 (PodUtils/podrunner#296 ask 5).
Deployed: version 0.2.0-beta.42.

- `run --podvm-tier=machine --storage-opt size=N` (64m to 16T) gives the
  guest a disposable ext4 disk of N bytes. The root and the working
  directory of the guest are on it, and a write past it gets ENOSPC.
  podvm writes the file system itself; the host needs no `mke2fs`.
- The disk does not bound a `-v` volume. The refusals and the failure
  of the mount in the guest are in [Limits](docs/limits.md).

### Fixed: `wait`, `kill` and five other faults of the incus tier, 2026-11-26

Record: T-2079 (OR-B39-09, OR-B39-11, OR-B39-17), T-2087 (OR-B40-04,
OR-B40-18).
Deployed: version 0.2.0-beta.42.

- `wait --podvm-tier incus NAME` prints the exit code of the command when
  the instance stops, also for `run -d --rm`. `kill [-s SIG] --podvm-tier
  incus NAME` sends the signal (SIGKILL by default) to the command, and
  `wait` then gives 128 + the signal. `tier = incus` in the configuration
  routes both verbs. Where `wait`, `kill`, `rm` or `logs` finds no
  container, a second line names an instance of podvm in incus of that
  name.
- An instance that was created and never started reads `Created` in `ps`
  and `inspect`, not `Stopped`; `inspect --verbose` says that it never
  started, and `logs` of it prints nothing.
- `exec -w DIR` on the incus tier refuses a directory that is not there,
  or a file, with exit 126, as docker's `exec`; it ran the command in `/`.
  `run -d -w DIR` and `create -w DIR` make the directory, as docker does;
  the command did not start, and its log named the program.
- `--podvm-init=image` of an image with no `/sbin/init` ends with one line
  that names it, and podvm removes the instance.
- Where the payload removed `/.podvm`, `logs` says that the payload removed
  the log, not a 404 of incusd; `wait` and `inspect` still give the exit
  code.

### Fixed: `--network host`, 2026-11-26

Record: T-2087 (OR-B40-14).
Deployed: version 0.2.0-beta.42.

- `run --network host` and `create --network host` hold where the payload
  shares the network of this machine: each rootfs rung and the runsc
  tier. The machine and incus tiers refuse it by name. `--network` still
  refuses each other value, and `host` with `broker`.

### Fixed: `run -u` names the access that the payload keeps, 2026-11-26

Record: T-2087 (OR-B40-17).
Deployed: version 0.2.0-beta.42.

- `run -u` and `create -u` say one line where the payload keeps the
  caller's access to the tree (a user namespace that maps one id, with no
  subordinate range), as `exec -u` says it.

### Fixed: `--init` on the namespace rung, and the note of `top`, 2026-11-26

Record: T-2087 (OR-B40-06).
Deployed: version 0.2.0-beta.42.

- `run --init` and `create --init` hold where the run has a PID
  namespace: its PID 1 is podvm's init already. A rung with no PID
  namespace and each guest tier refuse `--init` by name.
- The refusal of `top` names each rung truly and names
  `podvm exec NAME ps` for the namespace rung.

### Fixed: `--device` with another guest path, 2026-11-26

Record: T-1939 (#473), T-2100 (OR-B41-08).
Deployed: version 0.2.0-beta.42.

- A `--device` that reads goes as a volume of one file: a bind on the
  namespace rung and the path table on the userland rung. `stat`, a
  listing and each open of the payload see the host node at the guest
  path, and a write reaches the host. `r` alone is read-only; the
  namespace rung refuses `r` alone for a device node by name, because a
  read-only bind does not refuse a write to a device node.

### Fixed: `cp` through a link of the container, 2026-11-26

Record: T-2087 (OR-B40-16), T-2100 (OR-B41-04).
Deployed: version 0.2.0-beta.42.

- `cp` resolves the container path in the root of the container, as
  docker does, in both directions: a link with an absolute target (stock
  alpine `/var/run -> /run`) and a `..` that stays in the root work. A
  `..` above the root, a loop of links and a link to a path that the
  container does not have are refused by name, and no host path is read
  or written.

### Fixed: an incus `--rm` run that the OOM killer ends, and the QEMU copy in the store, 2026-11-26

Record: T-2100 (OR-B41-02, OR-B41-07, OR-B41-13, OR-B41-14).
Deployed: version 0.2.0-beta.42.

- The incus tier stops and deletes the instance again where incusd says
  that it still runs, up to four times, so a `--rm` run that the OOM
  killer ends no longer keeps its instance.
- Where `PODVM_STORE` is set and `PODVM_TOOLS_DIR` is not, the machine
  tier keeps its copy of QEMU in `PODVM_STORE/tools`, not under `$HOME`.
- `notebook` with no notebook exits 1, the code of a missing argument.
- `system df` counts only whole extractions, as `inspect .Extracted` does.

### Fixed: a `--rm` record after SIGPIPE, the code of a name in use, and words of the outside pass, 2026-11-26

Record: T-2100 (OR-B41-06, OR-B41-10, OR-B41-17), T-2087 (OR-B40-10).
Deployed: version 0.2.0-beta.42.

- A foreground `run --rm` whose reader of stdout and stderr goes away
  removes its record: a closed pipe no longer ends podvm before the end
  of the record. The payload still gets SIGPIPE.
- A name that a container uses already exits 1 from `run` and `run -d`,
  as from `create`: the cli-error of the published table.
- The note of `exec` on a created container, a refusal of `windows` and
  a line of the incus tier lost the indentation of the source lines in
  them; `podvm-gate` counts that pattern.
- `exec` names a container in its usage and in the refusal of an unknown
  name; `load` of stdin names stdin, not a file of the store; the refusal
  of `cp -` names both directions; `save` to a full stdout gives one
  line; the usages of `stop`, `ps` and `rm` name the flags that the incus
  tier refuses; a file on the path of the store root names the store.

## 0.2.0-beta.41 (2026-11-26)

### Known gaps: what the checks of 0.2.0-beta.41 prove, and what stays open, 2026-11-26

Record: T-1949, T-2054, T-2070, T-2078, T-2079, T-2087, T-2100.
Deployed: version 0.2.0-beta.41.

What the checks of this beta prove: the gate, `arm.yml`, the nightly
trial and `workloads.yml` on the version commit; the integration tests as
uid 1000 (37 binaries, on `7c2b161`); experiment 479 on a hosted runner
with cgroup v2 (`update` of a running incus instance, T-2093); experiment
473 under TCG (a saved guest state with a channel and a process limit,
T-2094); experiment 480 under TCG (a SIGTERM during a save, T-2048); and
the tenth outside pass with the binary of `7c2b161` and `podvm man` only
(T-2100): no P0 and no P1 finding.

Each open fault that a user can meet:

- The incus tier: the import expands the hard links of an image; a
  payload can remove its own log; `exec -w` to a missing directory runs in
  `/`; `--podvm-init=image` of an image with no init gives a raw error of
  incusd and leaves the instance; `wait` and `kill` have no path of the
  tier; a created instance reads `Stopped`; a `--rm` run that the OOM
  killer ends can keep its instance (T-2079, T-2087, T-2100 OR-B41-07).
- The incus tier: an image that an older podvm imported is checked only
  against the size of its image file in incusd, a lower bound (T-2078).
- The machine tier: the fetched QEMU and the records of a detached guest
  go under `$HOME`, not `PODVM_STORE` (`PODVM_TOOLS_DIR` works around it);
  `doctor` calls the tier refused where `run` fetches its own QEMU; a
  guest with too little memory names no minimum (T-2087 OR-B40-07, T-2100
  OR-B41-02, OR-B41-15).
- The native tiers: the edits of a payload to `/etc/hosts` go at the next
  `exec`; `run -it sh` and `exec -it CTR sh` have no job control; a
  foreground run on the namespace rung reaps no orphan until it ends;
  `--device HOST:GUEST` with another guest path is visible only in part;
  a foreground `run --rm` that SIGPIPE ends keeps a `Created` record
  (T-2079, T-2070, T-2087, T-1939, T-2100 OR-B41-06, OR-B41-08).
- docker differences and texts of the outside passes: `login` contacts no
  registry; `--env-file` refuses a line with no `=`; a name in use exits 1
  from `create` and 125 from `run`; `run --rm` keeps the extracted tree of
  the image; `--network host`, `--format json`, `'{{json .}}'`, `table`
  and `index` are refused; a payload argument that is not UTF-8 is
  refused; `cp` refuses `..` and an absolute link of the container; `run
  -u` keeps the caller's privileges with no line; `--init` and `top` give
  a reason that is false on the namespace rung; a missing argument exits 1
  or 125 by verb; a reference has no bound of its length; `images` counts a
  repeated layer each time; `system df` counts an extraction that failed
  (T-2070, T-2079, T-2087, T-2100).
- The namespace rung: podvm's descriptors of the memo and the log, and the
  variables of the interposer reach the payload; a foreground run of uid 0
  has no PID namespace (T-2054 items 1 to 3).

### Fixed: a signal during the save of a guest state, and three outside-pass findings, 2026-11-26

Record: T-2048, T-2100 (OR-B41-03, OR-B41-05, OR-B41-16).
Deployed: version 0.2.0-beta.41.

- On the machine tier, a SIGTERM or another forwarded signal during the
  save of a guest state ends the run at once with one line. Before, the
  run waited for the end of the save (up to about 190 s, an estimate from
  the bounds) and kept a partial state file (experiment 480).
- `--format json` is refused by name. Before, it printed the word `json`
  and exited 0.
- `update --memory` with a value too large for a count of bytes says so,
  not "at least 6m".
- The usage of `system abi` says 125 for a file that podvm cannot read,
  the code that the verb gives.

### Fixed: no store path in the argv of the spare-tree helper, 2026-11-26

Record: T-2054 (item 5).
Deployed: version 0.2.0-beta.41.

- The detached `podvm tree-prefill` gets its store and digest on a pipe,
  so `ps` of another user shows no path of the store.

### Fixed: repeated OCI layer descriptors, 2026-11-26

Record: T-2098.
Deployed: version 0.2.0-beta.41.

- `podvm load` accepts repeated references to a blob verified from the
  same OCI archive and keeps the original layer order.

### Added: live Incus resource updates, 2026-11-26

Record: T-2093.
Deployed: version 0.2.0-beta.41.

- `podvm update --podvm-tier=incus` changes memory, CPU or process
  limits on a running podvm container. It uses the instance ETag and
  checks the limits before reporting success.

### Changed: podcrates `v0.85.0`, 2026-11-26

Record: T-2097.
Deployed: version 0.2.0-beta.41.

- Extraction and broker policy errors report the step and the underlying
  cause with the new podcrates error format.
- The binary packs the embedded interposers with gzip and decodes the
  selected object when needed. The placed ELF and reported hash are the
  original object's bytes and hash.

### Added: channels and process limits for saved Linux guests, 2026-11-25

Record: T-2094.
Deployed: version 0.2.0-beta.41.

- On the machine tier, a saved guest can use `--podvm-channel` and
  `--pids-limit`. Each run supplies its socket, port and limit after the
  save or restore. The guest applies the limit before the payload starts.

### Changed: podcrates `v0.84.0` and the shared gzip writer, 2026-11-25

Record: T-2085, T-2096.
Deployed: version 0.2.0-beta.41.

- The incus tier uses `pod_gzip::Members` for compressed image uploads.
  The same space check selects a plain or compressed upload.
- The Incus client bounds a write that stalls on the daemon socket.
- A fresh Incus import uses `pod_extract::flatten_with` to size and
  stream the image from its OCI layers. Images that require extraction
  use the tree-based path. The space check runs before the upload.

### Fixed: what the namespace rung opens, and the commit of a source build, 2026-11-25

Record: T-2091 (#531), T-2092 (#546).
Deployed: version 0.2.0-beta.41.

- `README.md`, `docs/architecture.md`, `SECURITY.md`, `docs/limits.md`,
  the probe field `rung_must_never_claim` and the refusal of `--pid`,
  `--ipc`, `--uts` and `--userns` say what a run on the namespace rung
  opens: a user, a PID and a UTS namespace by the caller and the verb, and
  no network namespace, as the banner says.
- `podvm-dev build` where `podvm-buildstate` is not built gives one line,
  and the build reads the commit from git: `version --verbose` no longer
  shows the error of the script as `commit:`.

### Changed: the room of a storage pool from incusd, for each driver, 2026-11-25

Record: T-2078.
Deployed: version 0.2.0-beta.41.

- On the incus tier, where the server has a driver other than `dir`, or
  podvm does not see the directory of the pool (route A), podvm takes the
  free space of the pool of the default profile from incusd, refuses a run
  that cannot fit by name with exit 125, and names the pool "(driver
  `NAME`, as incusd measures it)" (experiment 472).
- On a pool of clones (btrfs, ZFS, thin LVM, Ceph), an import needs the
  bytes of the tree for the volume of the image, and the line after a
  failure names that volume; a create of an image that incus has is not
  refused by size.

### Changed: podcrates `v0.83.0`, the bounds of each answer of incusd, 2026-11-24

Record: T-2089.
Deployed: version 0.2.0-beta.41.

- On the incus tier, each silence of incusd ends after 30 s with one line
  that names the socket, for each call, not only the first.
- An exec that ends with 126 or 127 gives its code from pod-incus, with no
  second read of the operation of incusd.
- On a full pool, the error of tar comes from incusd with its text cut;
  podvm reads its words of a full disk and gives the line of the room of
  the pool, as before.
- A run of an image that an older podvm imported (no record of its need)
  is checked against the room of the pool with the size of its image file
  in incusd, a lower bound (T-2078).

## 0.2.0-beta.40 (2026-11-24)

### Known gaps: what the checks of 0.2.0-beta.40 prove, and what stays open, 2026-11-24

Record: T-1949, T-2054, T-2070, T-2078, T-2079, T-2085, T-2087.
Deployed: version 0.2.0-beta.40.

What the checks of this beta prove: the gate, `arm.yml`, the nightly
trial, the integration tests as uid 1000, `workloads.yml`, experiment 434
(the incus tier, with the new case of clause 27), experiment 471 on a
hosted ubuntu-24.04 runner with cgroup v2 and AppArmor (T-2086), and the
ninth outside pass with the binary and `podvm man` only (T-2087), whose
three P1 faults are fixed.

Each open fault that a user can meet:

- The incus tier: the import expands the hard links of an image (busybox
  takes 420 MiB in each instance); a payload can remove its own log
  (`logs` then gives a 404 of incusd); `exec -w` to a missing directory
  runs in `/`; `--podvm-init=image` of an image with no init gives a raw
  error of incusd and leaves the instance; `wait` and `kill` have no path
  of the tier; an instance that was created and not started reads
  `Stopped` (T-2079, OR-B39-08, 09, 11, 17; T-2087, OR-B40-04, 18).
- The incus tier: an image that an older podvm imported has no record of
  its need, so its run is not checked against the room of the pool
  (T-2078).
- Each call to incusd after the first of a verb has no time bound
  (#653 asks podcrates; T-2080).
- The native tiers: the edits of a payload to `/etc/hosts` go at the next
  `exec`; `run -it sh` and `exec -it CTR sh` have no job control; a
  foreground run on the namespace rung reaps no orphan until it ends
  (T-2079, OR-B39-15; T-2070, OR-B38-17; T-2087, OR-B40-05, 13).
- docker differences and texts of the outside passes: `login` contacts no
  registry, `--env-file` refuses a line with no `=`, `run -d IMAGE
  /nonexistent` exits 125, `rm -f` of a missing container exits 1, a name
  in use exits 1 from `create` and 125 from `run`, `run --rm` keeps the
  extracted tree of the image, `--network host`, `--format '{{json .}}'`,
  `table` and `index` are refused, a payload argument that is not UTF-8 is
  refused, `cp` refuses `..` and an absolute link of the container, `run
  -u` keeps the caller's privileges with no line, `--init` and `top` give
  a reason that is false on the namespace rung, and `doctor` calls the
  machine tier refused where `run` fetches its own QEMU (T-2070, T-2079,
  T-2087, OR-B40-06 to 17, and the P3 items of the ninth pass).
- A SIGTERM during the save of the state of a machine guest waits for the
  end of the save: at most about 7 minutes, an estimate (T-2048).

### Fixed: the three P1 faults of the ninth outside pass, and the pool for an image that incus has, 2026-11-24

Record: T-2087, T-2078; T-2079 (OR-B39-13).
Deployed: version 0.2.0-beta.40.

- `rmi` of one name of an image that a running container uses removes
  that name ("Untagged:"), where another name keeps the image, as docker
  does. The last name is refused with exit 1, the code of the exit table;
  before, each name was refused with exit 125 (OR-B40-01).
- `inspect` of a container that was created and not started gives
  `.Exec.Mode` `fresh-chroot` and `.Exec.Shares` `filesystem`, which is
  what `exec` does there; before, it gave `join` and the namespaces of a
  run (OR-B40-02).
- `PODVM_MODE=tmpfs`, `rundir` and `cache` run for a user with no root;
  before, each failed with exit 125 and a copy error of `dev/random`
  (OR-B40-03).
- On the incus tier, a run of an image that incus already has checks the
  room of the pool before the create, as an import does; before, a full
  pool gave incusd's raw error ("run out of disk space"). The need comes
  from a record that the import writes in the store; an image that an
  older podvm imported is not checked (OR-B39-13, T-2078).

### Fixed: a killed pull or load no longer leaves its staging file, 2026-11-24

Record: T-2069; T-2070 (OR-B38-05).
Deployed: version 0.2.0-beta.40.

- A `pull`, `load` or `import` that a SIGKILL ends leaves its staging
  file under `store/staging` for at most 10 s: the next command after that
  removes it. Before, it stayed for 10 minutes, and `system prune` and
  `image prune` left it (40 to 71 MiB measured).
- The name of a staging file holds 64 random bits beside the pid, so two
  writers in two PID namespaces do not take one name.

### Fixed: the usage of an ended incus instance on a host with AppArmor and cgroup v2, 2026-11-24

Record: T-2086; PodUtils/podrunner#350.
Deployed: version 0.2.0-beta.40.

- On a host with AppArmor (a hosted ubuntu-24.04 runner with incus of
  apt), `inspect --podvm-tier=incus` of a stopped instance gave a dash for
  `CpuSeconds` and `PeakMemoryBytes` and 0 for `OomKills`: the profile of
  incus refused the init's mount of the cgroup file systems. The init now
  takes the cgroup mounts that the instance has from its start. Measured
  on such a runner: a load that the shell counted at 13.22 s gives
  `13.270 136134656 0`, and an OOM kill of a child under `--memory 256m`
  gives `OomKills` 1.
- The peak is the high mark of the kernel for the cgroup of the instance
  (`memory.peak` of cgroup v2), not a sample: it counts the page cache
  and the kernel memory of the instance too.

### Fixed: the import of a large image keeps at most one full copy beside the upload on the incus tier, 2026-11-24

Record: T-2085, T-2078; PodUtils/podrunner#347 (ask 1).
Deployed: version 0.2.0-beta.40.

- `create` and `run` of the incus tier extract the tree of the image only
  for an import. After the upload, and also after a failed import, podvm
  removes the tree that the import extracted, where no other process of
  the store uses the image. A tree that was in the store before stays.
- Where incusd's images have less than three times the tree free, the
  upload is gzip: incusd keeps about a third of the tree. Before, one
  file system that held the store, incusd's images and the pool needed
  three copies of the tree (blobs 17 GB + 3 x 57 GB for an image of 85
  layers). Measured with a tree of 292 MB on a btrfs of 1000 MB: before,
  `create` failed with exit 125 at 838 MiB; now it passes at 394 MiB.
- The check of the room of a pool of the driver `dir` (T-2078) counts the
  new copies.
- A run of an image that incus has needs no tree in the store, so an
  absolute program that the image lacks is no longer refused before the
  start: podvm in the instance gives the same exit 127.

### Changed: podcrates `v0.82.1`, the processes of podvm in the PID namespace of a run, 2026-11-24

Record: T-2084, T-2054, T-2076.
Deployed: version 0.2.0-beta.40.

- The init of `run -d` on the namespace rung and the relay of `exec` are
  not dumpable, and the payload cannot read their memory, their
  environment or their namespaces as a user with no root. The process of
  podvm's own join (`podvm-exec`) is not dumpable either: before, a
  payload could read the variables of the caller of `exec` in its memory.
- `exec`, `exec -t` and `cp` into a run of a user with no root join the
  payload of the run, not its init. An `exec` of an older podvm does not
  join a run of this one.
- On the incus tier, `inspect` of a stopped instance takes the CPU time
  and the OOM kills from cgroup2 on Linux 5.8 to 5.18 too; the peak memory
  is then a dash, and `inspect --verbose` gives the reason.

### Fixed: the boot of `--podvm-init=image` on the incus tier, 2026-11-24

Record: T-2083.
Deployed: version 0.2.0-beta.40.

- `run -d --podvm-tier=incus --podvm-init=image` asks `systemctl
  is-system-running` again while it gives `offline`, `unknown`,
  `initializing` or `starting`, or while incusd refuses the exec of a
  running instance. Before, "offline" in the first second of the start
  ended the run with exit 125 and removed the instance
  (PodUtils/podrunner#349). The namespace rung and the runsc tier take
  "offline" and "unknown" with the same rule.
- `PODVM_INIT_BOOT_TIMEOUT` sets the bound of the boot, 1 to 3600 s (180 s
  with no value), on the incus tier, the namespace rung and the runsc tier.
- On `degraded`, podvm prints the failed units in one line and runs the
  command. Where the bound passes, the error gives each poll, and the
  instance stays, with the command that removes it.

## 0.2.0-beta.39 (2026-11-24)

### Known gaps: what the checks of 0.2.0-beta.39 prove, and what stays open, 2026-11-24

Record: T-1949, T-2054, T-2069, T-2070, T-2076, T-2077, T-2078, T-2079.
Deployed: version 0.2.0-beta.39.

What the checks of this beta prove: the gate, `arm.yml`, the integration
tests as uid 1000, `workloads.yml`, the nightly trial, experiment 434 (the
incus tier, with the new clauses 26 to 30), and the eighth outside pass with
the binary and `podvm man` only (T-2079), whose four P1 faults are fixed
(T-2080, T-2081, and the rule of `cp`), with seven of its P2 faults.

Each open fault that a user can meet:

- The incus tier: the import expands the hard links of an image (busybox
  takes 420 MiB in each instance); a payload can remove its own log
  (`logs` then gives a 404 of incusd); `exec -w` to a missing directory
  runs in `/`; `--podvm-init=image` of an image with no init gives a raw
  error of incusd and leaves the instance; the pool is not checked for an
  image that incus already has (T-2079, OR-B39-08, 09, 11, 13, 17; T-2078).
- The incus tier keeps three copies of a large image on one file system
  during `create` (the unpacked tree of the store, the upload of incusd, the
  root of the instance): a host needs room for about three times the tree
  (PodUtils/podrunner#347, ask 1).
- Each call to incusd after the first of a verb has no time bound
  (#653 asks podcrates; T-2080).
- The native tiers: the edits of a payload to `/etc/hosts` go at the next
  `exec`; `run -it sh` and `exec -it CTR sh` have no job control (T-2079,
  OR-B39-15; T-2070, OR-B38-17).
- A killed `pull` or `load` leaves a `.partial` file in `store/staging`
  (T-2069).
- On the namespace rung, pod-enter's init and join relay stay dumpable
  until podvm takes podcrates `v0.82.1` (#646; T-2054).
- docker differences and texts of the seventh and eighth outside passes:
  `login` contacts no registry, `probe` describes the probing process,
  `--env-file` refuses a line with no `=`, `run -d IMAGE /nonexistent`
  exits 125, `--tmpfs P:mode=` drops the mode, `rm -f` of a missing
  container exits 1 (T-2070, T-2079, OR-B38-08 to 18, OR-B39-19).
- A SIGTERM during the save of the state of a machine guest waits for the
  end of the save: at most about 7 minutes, an estimate (T-2048).

### Changed: the incus tier (the use after the end, the exit code under --memory, a full pool, 126 and 127, signals, one import), the rule of cp, 2026-11-24

Record: T-2076, T-2077, T-2078, T-2079, T-2080, T-2081, T-2082.
Deployed: version 0.2.0-beta.39.

- `podvm cp` puts a copy where `docker cp` puts it, in each direction and
  from an image: a directory onto an existing directory goes into it as
  DEST/basename(SRC) (before, its contents merged into DEST); `SRC/.`
  gives the contents. A destination whose parent directory is missing
  refuses the copy with exit 1; before, podvm made the parent. A missing
  source exits 1 and makes nothing (T-2079, OR-B39-04, OR-B39-14).
- `inspect --podvm-tier=incus` of a stopped instance gives `CpuSeconds`,
  `PeakMemoryBytes` and `OomKills`: the init writes them to `/.podvm/usage`
  after the command and each other process of the instance ended; before,
  each was a dash once the instance stopped. `inspect --verbose` says why a
  value is a dash (T-2076, PodUtils/podrunner#345).
- On the incus tier, the OOM killer of an instance no longer takes its
  init when a command passes `--memory`: the init sets its own
  `oom_score_adj` to -1000 (or, where the kernel refuses it, gives the
  command 1000) before the command starts. Before, in 12 of 44 runs, the
  instance stopped with no exit code and no usage for `inspect` (T-2077,
  PodUtils/podrunner#345).
- On the incus tier, an image that cannot fit in the storage pool of the
  default profile (a pool of the driver `dir`) is refused before the
  import, with one line that names the pool, its free space or inodes and
  the need of the image; below an estimate of the need, a warning. A
  create or an import whose answer goes over the bound of 64 MiB (on a
  full pool incusd puts the error of `tar` for each file into its answer)
  gives one more line with the free space of the pool and the need. Before,
  the only line was "the response body is larger than allowed" (T-2078,
  PodUtils/podrunner#346).

- On the incus tier, a command that ends with 126 or 127 gives its exit
  code and its output; before, `run` and `exec` gave "incus refused the
  call (400): Command not found", exit 125, and lost the output. A program
  that is not there gives docker's line "executable file not found in
  $PATH" and 127; an image of another architecture names both
  architectures (T-2080).
- On the incus tier, a SIGINT, SIGTERM or SIGHUP to a foreground `run` goes
  to the command ("forwarded SIGTERM to the payload in the instance"); a
  second signal or 10 s with no end sends SIGKILL, and the instance of the
  run is deleted. Before, podvm ended and the instance stayed running
  (T-2080).
- On the incus tier, a foreground `run` gives stdout and stderr as they
  come; `exec -i` gives stdin to the command, and `exec` has the
  environment and the working directory of the run; `run -w DIR` makes a
  missing DIR, as docker does; `run -d --rm` removes the instance when it
  stops; a foreground `--name` names the instance and refuses a name in use;
  the first call to an incusd that does not answer ends after 30 s;
  `container ls --podvm-tier incus` works as `ps` (T-2080).
- On the incus tier, parallel first runs of one image import it once: a run
  waits for the import of another run of the store, and a race with another
  store ends in the image that is there. Before, all runs but one ended with
  "Image with same fingerprint already exists" or a 409 of the alias
  (T-2081).

- On the incus tier, an import that incusd cuts (a full disk) gives
  incusd's error ("no space left on device") and the free space of incusd's
  images and of the pool with the need of the image, for each driver;
  before, podvm ended with SIGPIPE (exit 141) and no line (T-2082,
  PodUtils/podrunner#347).

## 0.2.0-beta.38 (2026-11-23)

### Known gaps: what the checks of 0.2.0-beta.38 prove, and what stays open, 2026-11-23

Record: T-1949, T-2048, T-2054, T-2065, T-2066, T-2068, T-2069, T-2070.
Deployed: version 0.2.0-beta.38.

What the checks of this beta prove: the gate, `arm.yml`, the integration
tests as uid 1000, `workloads.yml`, the nightly trial, `kvm.yml` (job
`init`, on the take of podcrates `v0.82.0` and on the fixes of the sixth
outside pass), and the seventh outside pass with the binary and `podvm man`
only (T-2070), whose two P1 faults and three P2 faults are fixed (T-2071 to
T-2075). Experiment 465 did not run on this beta (the QEMU of the cloud
host crashes under TCG with four vCPUs, T-2016).

Each open fault that a user can meet:

- `run -it sh` and `exec -it CTR sh` have no job control ("can't access
  tty; job control turned off"): the pty is not the controlling terminal of
  the payload (T-2070, OR-B38-17; #584, COORD-188, asks pod-enter for it).
- On the namespace rung, pod-enter's init of a PID namespace and the relay
  of an `exec` join stay dumpable, and the relay of `exec -t` as uid 0 keeps
  podvm's argv (T-2054, OQ-08; #646 asks podcrates).
- A killed `pull` or `load` leaves a `.partial` file in `store/staging` that
  no verb removes and that `system df` does not count (T-2069, OR-B38-05).
- `cp -r` onto an existing copy of a tree with symbolic links stops half way
  (T-2070, OR-B38-07).
- `login` prints "Login Succeeded" for a registry that it did not contact;
  the registry checks the login at the next pull (T-2070, OR-B38-08).
- `probe` describes the process that probes (mount only, no PID or user
  isolation, no /proc), not the namespace rung that `run` enters; `run
  --verbose` and `system info` name the entered mechanism (T-2070,
  OR-B38-10).
- docker differences: `--env-file` refuses a line with no `=` and keeps a
  UTF-8 BOM; `run -d IMAGE /nonexistent` exits 125 (docker: 127); `run` with
  no `-i` passes stdin; `run -it` with a stdin that is no terminal is
  accepted; `cp` makes missing parents of a file; `--tmpfs P:mode=` drops
  the mode; `-h` is the help of each verb, not `--hostname` (T-2070,
  OR-B38-09, 11 to 14, 16).
- Some texts are wrong or odd: `cp` names paths of the store, `system df
  --verbose`, `podvm help run`, `rmi -f` with stopped containers, `pull -a`
  stops at a schema-1 tag, the `/proc/mounts` of `--read-only` (T-2070,
  OR-B38-14, OR-B38-18).
- With `-v DIR:/etc`, the payload gets no `hosts`, `hostname` or
  `resolv.conf` of podvm: podvm writes no file into a volume, and docker
  binds its own files over such a volume (T-2072, `docs/limits.md`).
- The image of the incus tier keeps only `security.capability` and `user.*`
  extended attributes, so the ACLs of a layer do not reach an incus
  instance; a layer with GNU sparse files is refused (T-2065).
- `load` of an image of 85 layers is measured with small layers only; the
  hosted image of podrunner (about 16 GiB) is not measured here (T-2068).
- A SIGTERM that comes during the save of the state of a machine guest
  waits for the end of the save: at most about 7 minutes, an estimate from
  the bounds (T-2048).

### Changed: podcrates v0.81.0 and v0.82.0, a load of many layers, the faults of the sixth and seventh outside passes, 2026-11-23

Record: T-2046, T-2047, T-2050, T-2051, T-2052, T-2053, T-2054, T-2055, T-2060, T-2061, T-2062, T-2063, T-2064, T-2065, T-2066, T-2067, T-2068, T-2071, T-2072, T-2073, T-2074, T-2075.
Deployed: version 0.2.0-beta.38.

- On the machine tier, podvm sizes the memory of a guest with no
  `--podvm-mem` from 13/4 of its initrd and 512 MiB, not three times and
  512 MiB: under KVM an initrd of 2055 MiB needs 6656 MiB, one step under
  the old estimate (T-2047, experiment 470, `kvm.yml` run 44854125431).
- podvm takes podcrates `v0.80.0` (PodUtils/podcrates#250). `pod-enter` writes the write table of the confine layer (`PODVM_WRITE_HOST`) for the entry with no chroot, and each entry removes a value of the caller (podcrates@T-999). The payload of each entry starts with an empty signal mask (podcrates task 1010).
- podvm no longer writes the write table of the confine layer itself: `pod-enter` writes it from the spec of the plan (`podvm_supervise::table::set_write_table` is gone; T-2050).
- The open of a volume under `--podvm-volume-base` is the crate `pod-beneath` of podcrates on each route (the namespace rung, the syscall tier and the interposer of the loader family), in place of three copies of podvm; each open tries `EAGAIN` again (T-2050, #611).
- A chain of five `#!` scripts runs on the userland rung, the syscall tier and through the interposer, as the kernel runs it; a sixth level is `ELOOP` (T-2050). Before, podvm refused a chain of five.
- Under `--podvm-confine exec=`, the first program of a run on the userland rung takes `pod_enter::check_exec_guest`: each `#!` interpreter of its chain and each program of a dynamic loader take the rule (T-2050, #613). The rule of the program of a dynamic loader is `pod_confine::loader` on each route; glibc's `libc.so.6` is no loader.
- Each thread of a relay of a foreground run blocks the one list of forwarded signals of podcrates (`pod_enter::block_forwarded`); on aarch64 the relay of `-t` no longer calls a wrong system call to block them (T-2050, #616).
- The end of the tree of a detached run whose payload holds the init of a PID namespace and a second process of it takes milliseconds, not 5 s (`pod-supervise` of podcrates `v0.80.0`; T-2018, #624).
- podvm takes podcrates `v0.81.0` (PodUtils/podcrates#254; T-2066).
- podvm takes podcrates `v0.82.0` (T-2066). A layer of GNU tar `--acls` extracts: each ACL in a PAX record `SCHILY.acl.access` or `SCHILY.acl.default`, one entry on each line, is set as `system.posix_acl_access` or `system.posix_acl_default`, or the sidecar names it as not set, and the mode of each entry stays (podcrates task 1086; T-2065, #643, PodUtils/podrunner#339). Before, the newline byte refused the layer whole.
- A layer that holds a GNU sparse file (`GNU.sparse.*` records) is refused: the `tar` reader gives its data with no holes, under another name (podcrates task 1087).
- An `execve` that finds the program and fails with `E2BIG`, `EINVAL` or `ELIBBAD` exits 126, as with `EPERM`, `ENOEXEC`, `EACCES`, `EISDIR` and `ETXTBSY`; a refused file on `PATH` is the answer also when a later directory has no such file (`pod-enter`, podcrates task 1080, #639). podvm no longer reads the text of the error for E2BIG (T-2062).
- The save of the state of a Linux guest of the machine tier is `pod_guest::warm::line` of podcrates: one connection to the monitor of the emulator, whose connect has a bound (#633), the late answer of `query-migrate` read on it, the pipe after a refused `file:` save, and the guest goes on after each failure. The record of a state is the one of the crate (`STATE.record`); a state of the old layout is not loaded, and the guest boots once and saves a new state. A failed save names the first transport, the cause, the free space and the monitor in one line (T-2051, T-2048).
- The store copy of QEMU for a host with none is the static QEMU 11.1.3 of PodUtils/static-pkgs (release `qemu-11.1.3`, the service `static-pkgs-qemu` of `pod-services`), in place of QEMU 9.2.0 of pkgforge. It holds the fix of the use-after-free of `address_space_translate_for_iotlb` (T-2016, #618) and the migration of an NVMe device, so `podvm windows doctor` passes its check of a warm start (QEMU 11.1 or later, podcrates task 1035) with it. podvm checks each archive and each member that it takes by its size and sha256.
- `logs --podvm-tier=incus` reads the log in pieces of 64 KiB from the offset that it wrote last (`Client::get_file_to` of `pod-incus`), so a log larger than 64 MiB is no longer refused. `logs` takes the stream of a log of `pod-supervise`, and each read of a log refuses a symbolic link at its place (T-2046, #631).
- Each atomic replace of a file of podvm (the report of a run and of a container, the hold state of an init, the record of a machine, the probe cache, the cache of the completion, a pulled base) is `pod_core::files::replace`: a temporary file with a name of its own that goes away on each failure, mode 0644, a sync of the file and of its directory, and an error that names the step and the path (T-2066).
- `inspect --format` gives each field its docker type: `{{json .Config.Env}}` is a list, `{{.Config.Cmd}}` prints `[python3]`, `{{json .Labels}}` is a map, and `Pid`, `ExitCode` and the counts of `End` are numbers. Plain `inspect` and `--format` read one model of the fields. A container has docker's `Config` (T-2060, OQ-06).
- `run -t` sets `TERM=xterm` where neither the image nor `-e` sets `TERM`. `exec` into a container that exited or died is refused with exit 1. `logs --tail all` is the whole log. `-v H:G:z` and `:Z` are accepted and do nothing. `start -a`, `cp NAME:PATH -` and the `HOSTNAME` of a run with no `--hostname` are named as known differences (T-2061, OQ-09).
- An E2BIG of `execve` exits 126. `rmi` of a referenced image, a refused `cp`, and a `load` or `import` that refuses its archive exit 1, as the manual says (T-2062, OQ-10).
- A foreground run holds a lock on its memo. A SIGKILL of podvm no longer leaves `store/staging/memo-*.tmp`: the next command that opens the store, and `container prune`, remove the memo of a run that has ended (T-2063, OQ-12).
- Texts: `--timeout` names its bound, `--report` says that its directory does not exist, `--env-file` names the line of bytes that are not UTF-8, the lines of a forwarded signal and of a signal exit start with `podvm:`, the manual shows the usage of `container prune` and says that `--read-only` works on the namespace rung (T-2064, OQ-13).
- The interrupt key (`^C`) and the quit key of `run -it` and `exec -it` go to each process of the payload's tree in its process group, as a terminal sends them: `sh -c 'sleep 6'` ends at once, not after the `sleep` (T-2052, OQ-05 of the sixth outside pass). Before, only the pid of the payload got SIGINT, and the quit key went to the payload as a byte.
- On the namespace rung, the banner of `--verbose`, `--strict` and `inspect` say what the run opened, from one table (`podvm man`, ISOLATION): a foreground run of a caller that is not uid 0 shows `namespaces: user+pid+uts+mount` and `pids: private`, and the banner no longer says "no /proc"; `--strict` no longer warns of the mtab of `/proc`; `.Exec.Mode` and `.Exec.Shares` of a container of the rung give `join` and the namespaces that `exec` joins (T-2053, OQ-07 of the sixth outside pass, #557).
- On the namespace rung, the payload no longer reads podvm's argv (the values of `-e`) or its environment in `/proc`: pid 1 and pid 2 of a foreground run, the init of `run -d` and the process of `exec` show `podvm-init`, `podvm-run` or `podvm-exec` and no variable (`prctl(PR_SET_MM_MAP)`, no capability). The payload gets no descriptor of the image lock where a PID namespace holds its tree, and no `PODVM_MEMO_PATH` or `PODVM_DISPATCH_SELF` in an entry with a root (T-2054, OQ-08 of the sixth outside pass; partial: the payload is not pid 1, and the variables of the interposer stay).
- `--podvm-volume-base` on the loader family: a link in a volume, also one that the host makes after the start, resolves in guest names, as on the namespace rung, so a link to `/etc` reads the image's `/etc`; `ELOOP` is the answer for a link that the host makes between that walk and the call. The manual gives this rule since T-2040, and a test of the interposer holds it (T-2055, OQ-11 of the sixth outside pass).
- Where the kernel refuses `prctl(PR_SET_MM_MAP)` (no `CONFIG_CHECKPOINT_RESTORE`), pid 1 of podvm's user namespace writes NUL over its own command line and environment, and `--verbose` says that `/proc/2` still shows them; the launcher of `run -d` gives back its own name after the fork of the init (T-2054).
- On the machine tier, podvm puts the sockets of a run under `/tmp` where their path under `TMPDIR` passes the 108 bytes of `sun_path`; before, a `TMPDIR` of 73 bytes or more stopped the run with "AF_UNIX path too long" (T-2067).
- `load` of an image of 14 layers or more (13 from stdin) no longer exits 125 with "this process already holds 16 locks": the load commits each blob as soon as its bytes are written and holds one staging lock at a time, as `pull` does. `pull`, `load` and `import` write the record only where each blob that it names is in the store; where an `rmi` or a prune of another image removed a shared blob during the command, the command names the blob and writes no record (T-2068, PodUtils/podrunner#344).
- Tests: the test of the path of `--report` and each stand-in with a unix socket use a new directory of their own, and a socket path that fits `sun_path`, so they pass as uid 1000 with a long `TMPDIR` (T-2067).
- `exec -it CTR sh` (and `sh -i`, `set -m`) into a `run -d` container of a caller with no root takes each line typed: the payload no longer shares podvm's session, so a job-control shell cannot take the caller's terminal from the relay of the pty (T-2071, OR-B38-01 of the seventh outside pass; also in `v0.2.0-beta.37`).
- A foreground run of a caller with no root writes no fixup of podvm (`passwd`, `hosts`, `resolv.conf`, the CA bundle, the device stand-ins) through a volume into the caller's directory: `-v DIR:/etc` and `-v DIR:/dev` leave DIR as it was, and `--verbose` names each fixup that a volume covers (T-2072, OR-B38-06).
- A foreground `run` whose record fails gives its cause (a name in use, a container table that does not parse) and no longer the owner of a store root of another uid that it may write; the refusal of a `containers.json` that does not parse says to move it aside (T-2073, OR-B38-02).
- `--rm` of `run -d` and of `create` removes the container, its record and its tree at the end of its run, as docker does; `wait` still gets the code (T-2074, OR-B38-04). Before, podvm took the flag and kept the container.
- `exec` into a running container keeps the `/etc/hosts` of the run: the lines of `--add-host` and of `--hostname` stay, for `exec` and for the payload (T-2075, OR-B38-03).

## 0.2.0-beta.37 (2026-11-21)

### Known gaps: what the checks of 0.2.0-beta.37 prove, and what stays open, 2026-11-21

Record: T-1949, T-2002, T-2008, T-2016, T-2044, T-2046, T-2048.
Deployed: version 0.2.0-beta.37.

What the checks of this beta prove: the gate, `arm.yml`, the integration
tests as uid 1000, `workloads.yml`, the nightly trial, `kvm.yml` (experiment
468: the saved state of a guest under KVM; experiment 469), experiments 434
and 465, and the sixth outside pass with the binary and `podvm man` only
(T-2044), whose one P0 and three P1 faults are fixed (T-2040 to T-2043), with
T-2045 that the work found beside them.

Each open fault that a user can meet:

- `run -it`: a Ctrl-C does not stop a child of the payload (T-2044, OQ-05).
- `inspect --format` gives lists and maps as flat strings, and the JSON of
  a container gives `Labels`, `ExitCode` and `Pid` as strings (T-2044,
  OQ-06).
- On the namespace rung, the banner of `--verbose` names no /proc and no PID
  isolation beside the PID namespace that it opens; podvm's process is
  PID 1 of the payload with its argv; the payload inherits descriptors of
  the store (T-2044, OQ-07, OQ-08).
- docker differences that the manual does not name: `TERM` of `-t`,
  `HOSTNAME`, `exec` into an exited container, `logs --tail all`, `start
  -a`, `cp CONTAINER:path -` (T-2044, OQ-09).
- Exit codes: an E2BIG at `execve` gives 127, and the refusals of `rmi` of
  a referenced image, of `load` and `import` of a file of the caller, and
  of `cp` with `..` give 125 where the manual says 1 (T-2044, OQ-10).
- A SIGKILL of podvm leaves a file `store/staging/memo-*.tmp`, and some
  texts of the manual and of messages are wrong (T-2044, OQ-12, OQ-13).
- The saved state of a guest under KVM holds on a hosted runner (`kvm.yml`
  run 44808044333: the run that saves took 19.5 s, the run from the state
  3.4 s, the first byte of its command after 0.6 s). A SIGTERM that comes
  during a save waits for the end of the save: at most about 7 minutes, an
  estimate from the bounds (T-2048).
- `logs --podvm-tier=incus` holds the log in memory, 64 MiB at most (a
  larger log is refused), and refuses `--tail` (T-2046).
- The pinned static QEMU 9.2.0 is older than the upstream fix of a crash of
  a guest with more than one vCPU under TCG; podvm boots once more after
  such a crash (T-2016).
- With `--podvm-init=image`, a caller that is uid 0 gets no namespace
  rung, and `run -d` is refused on the runsc and machine tiers (T-2002).
- The faults of `0.2.0-beta.36`'s known gaps stay open where this list
  does not name them as fixed.

### Fixed: the faults of the sixth outside pass, the confine layer, the signals of a run, 2026-11-20

Record: T-1984, T-2001, T-2002, T-2006, T-2011, T-2012, T-2013, T-2014, T-2015, T-2016, T-2040, T-2041, T-2042, T-2043, T-2045, T-2048.
Deployed: version 0.2.0-beta.37.

- On the machine tier, a run of `--podvm-init=image` that saves the state of
  its guest no longer hangs with no line when the monitor of the emulator
  answers late (under KVM, while QEMU writes the last part of the state).
  podvm opened a second connection to the monitor while the first one was
  open; QEMU takes one client at a time, and the third connection waited
  with no bound, also past a SIGTERM. podvm now closes the first connection,
  and each connection has a bound: the save holds, or one line says why and
  the run boots a guest with no state (T-2048, `kvm.yml` runs 44786700578
  and 44808044333). Experiments 465 (clause 9) and 468 now fail where a run
  of the machine tier does not run there or gives no line.
- On the userland rung (the loader family), a path that names the host
  path of the rootfs (`PODVM_MAPS` gives it) resolves its links from the
  rootfs, and `..` stops there. Before, a link to `ROOTFS/../../etc`, or
  `ROOTFS/tmp/l/f` with a relative link `l` that climbs out, read a host
  file (T-2045). An absolute link of the image under such a path resolves
  in the image now, not on the host.
- On the userland rung (the loader family), a write through the host path
  of a `:ro` volume (`echo X > HOST/f`, also `chmod`, `touch`, `mv`, `rm`,
  `ln`, `mkstemp`, or a link to the volume by its host or its guest path)
  fails with `EROFS`, as a write through the guest path did. Before, it
  changed the host file (T-2040, OQ-01 of the sixth outside pass). A host
  path of a volume now resolves its links in guest names, and a host path
  of the rootfs takes `--read-only` by its guest path.
- `link`, `rename` and their `*at` forms give the errno of their first
  path when it fails; before, the second path could replace it (`EINVAL`
  for `EROFS`).
- On the machine tier, a guest whose emulator crashes (SIGSEGV, SIGBUS,
  SIGABRT) before the command runs boots once more, with one line that
  names the signal (T-2016: QEMU 8.2 under TCG with more than one vCPU).
- A SIGQUIT, SIGUSR1, SIGUSR2, SIGALRM or SIGPWR to a foreground `run` is
  forwarded to the payload, as SIGHUP, SIGINT and SIGTERM were; before, it
  ended podvm and left the payload and a record `Dead` (T-2001, OP-05;
  podcrates `v0.79.0`).
- `ld-musl-ARCH.so.1`, a link to musl's libc, counts as a dynamic loader
  for `--podvm-confine exec=` (T-1984).
- `--podvm-confine exec=` holds for the first program of a run on the
  userland rung and the syscall tier, also through the dynamic loader and
  for the interpreter of a `#!` script: a program out of `exec=` exits 126
  with one line, as on the namespace rung (T-2013). Before, the first
  program ran.
- `exec` into a `run -d` container of the namespace rung enters by the
  join of its namespaces, where its volumes are, also where the probe of
  the host denies chroot to the user; before, it took the entry with no
  chroot and refused each volume (T-2012, PodUtils/podrunner#326).
- `run --podvm-init=image` of an image whose Entrypoint is its init
  (`/sbin/init`, as podrunner's hosted snapshot declares) runs the command
  beside the init; before, the instance ran `/sbin/init CMD` as a second
  process, which printed "Too many arguments." and ran nothing (T-2011,
  PodUtils/podrunner#325). An explicit `--entrypoint` stays the caller's. A
  boot that does not come up names the failed units of systemd.
- `inspect` of a container gives docker's `.State.Status`,
  `.State.Running`, `.State.ExitCode`, `.State.Pid`, `.State.StartedAt`
  and `.State.FinishedAt`, and its JSON gives `State` as docker's object
  (T-2001, OP-06). `--format '{{.State}}'` stays the word.
- `podvm man` has an ENVIRONMENT section: each variable that a user can
  set, its values and its effect, from one table (T-2001, OP-01). The
  `probes` line of `--verbose` says that its rows are of the host outside
  a user namespace.
- The help of `--podvm-tier` states the cap of `/tmp` of the syscall tier:
  256 MiB, set by `--tmpfs /tmp:size=N` (T-2001, OP-07).
- A run makes the mount point of each volume in its own tree, so `ls /`
  names a volume whose guest path the image lacks (T-2001).
- A SIGKILL of podvm during a foreground run of a user with no root ends
  each process of the run; before, the payload stayed (T-2006).
- On the syscall tier, a `-v` of one file works: the path is the file,
  `:ro` holds, a path under it is ENOTDIR, and `rm` or `mv` of it is
  EBUSY, as for a bound file (T-2001, OP-02 of the fifth outside pass).
- On the syscall tier, `npm` and `npx` run: a program that sets its process
  title (Node's `process.title`) no longer writes past its stack (T-2001,
  OP-03 of the fifth outside pass).
- `exec -t` gives the command a terminal, as `run -t` does: in a running
  container of the namespace rung a pty of its own devpts, elsewhere a
  pty of the host; it refuses by name where `/dev/ptmx` is unusable and
  in a guest (T-2043, OQ-04 of the sixth outside pass).
- On the machine tier, a SIGTERM, SIGINT or SIGHUP to a foreground run
  goes to the command in the guest, and stderr names the forward; before,
  it ended podvm and the guest's trap never ran (T-2041, OQ-02).
- After `run -d --podvm-tier=machine`, `inspect`, `kill`, `wait` and the
  filters and the format of `ps` find the container by its name or its id
  (T-2042, OQ-03).
- On the rungs with no chroot, `--podvm-confine read=/` covers a volume,
  and on the syscall tier each interpreter of a `#!` chain takes the rule
  of `exec=` (T-2014, T-2015).
- A SIGTERM of a foreground run of `--podvm-init=image` on the namespace
  rung reaches the command, and `rm -f` of such a container no longer
  waits 5 s (T-2002).

### Added: systemd as PID 1 on each route, the saved state of a guest, the volume base on the loader family, 2026-11-20

Record: T-1969, T-1972, T-1984, T-1985, T-1996, T-1997, T-1999, T-2002, T-2004, T-2007, T-2008, T-2010, T-2046.
Deployed: version 0.2.0-beta.37.

- `logs` writes the log through one buffer of 64 KiB, not a copy of the
  whole log in memory (a log of 200 MB: 4,952 KiB of peak memory, before
  200,160 KiB), and `logs --limit-bytes N` stops after the first N bytes
  with exit 0, also with `--tail`, `-f` and `--podvm-tier=incus` (T-2046,
  PodUtils/podrunner#333).
- The command of `run --podvm-init=image --user NAME` on the namespace
  rung gets the supplementary groups that `/etc/group` of the image gives
  the user (T-2002); before, it had the primary group only. On the machine
  tier, an argument of the run that holds `"$@"` (`sh -c 'exec "$@"'`)
  reaches the command as it is.
- The machine tier saves the state of a guest that booted the init of an
  image (`--podvm-init=image`), and each later run of the image and guest
  shape starts from that state (T-2008): under TCG on the cloud host the
  first output of a run with MariaDB and PostgreSQL under systemd comes
  after 1.3 s to 1.6 s, against 19 s to 20 s for a boot. A state that is
  missing, stale or does not load gives a boot. `PODVM_MACHINE_STATE=0`
  turns the save off; [the limits](docs/limits.md#the-init-of-an-image)
  name what each run of one state shares.
- The run report of a foreground run of the incus tier has `oom_kills`,
  read from the metrics of incusd (T-1969, PodUtils/podrunner#296 ask 6).
- `--podvm-confine` on the userland rung (T-1984, T-1985): an exec of the
  dynamic loader (`ld.so PROGRAM`, each name and link of the loader) takes
  the `exec=` rule of its program, and a change of mode, owner or times
  (`chmod`, `chown`, `utimes` and their kin, also through a link or a
  descriptor) needs a `write=` path. The interposer of the loader family
  and the handler of the native-static rung and the syscall tier answer
  `EACCES` with one line; Landlock checks neither, so on the namespace and
  chroot rungs the advice of a `:ro` volume stays. Cost with the layer: about
  2.5 microseconds for each change of mode, owner or times on the loader
  family, 1.9 on the syscall tier (an estimate).
- `--podvm-volume-base DIR` holds on the loader family of the userland
  rung (T-1972, PodUtils/podrunner#300 ask 3): each volume under DIR must
  open under it as a directory with no symbolic link at the start (else
  exit 125), and the interposer opens the volume and the rest of each
  path under DIR again at each path call, with `openat2(RESOLVE_BENEATH |
  RESOLVE_NO_SYMLINKS)`, so that a link that the host makes after the
  start gives `ELOOP`, not a file out of DIR. Cost: about 3 microseconds for each
  path call in such a volume.
- A run of `--podvm-init=image` waits for the boot with `systemctl
  is-system-running --wait` and no poll, and where nothing of the run can
  stay (each volume read-only, and `--rm` on the namespace rung) the init
  ends at once when the command ends (T-2010): 8.0 s to 7.4 s on the runsc
  tier for MariaDB and PostgreSQL under systemd. `PODVM_RUNSC_ARGS` gives
  more flags of `runsc`.
- `run --podvm-init=image` holds on the runsc tier (T-2007): the init of
  the image is PID 1 of a gVisor sandbox, with a cgroup2 tree and each uid
  from gVisor's kernel, so the host needs no delegated cgroup and no id
  range. A run with no tier takes it before a guest of the machine tier
  where `runsc` is there (call C26): 10 s against 46 s under TCG on the
  cloud host for MariaDB and PostgreSQL under systemd.
- `run --podvm-init=image` holds on a foreground run of a user with no
  root (T-2002): the init of the image (systemd) is PID 1 of a PID
  namespace, the command runs after `systemctl is-system-running` gives
  `running` or `degraded`, and a unit with `User=` runs as its own uid. On
  the namespace rung where the host gives the caller a subordinate id
  range and a delegated cgroup2 subtree; else, and from the userland rung,
  in a guest of the machine tier (KVM or TCG), with one line that names the
  missing part (call C26). Where a user manager of systemd answers, podvm
  asks it for the delegated subtree (a scope with `Delegate=yes`, T-2004).
- The machine tier boots an image with a file that its owner cannot read
  (a helper of mode 4110): the archive of the guest reads it with the
  owner's bits (T-2002).
- The wait for the boot of `--podvm-init=image` on the incus tier reads the
  bus error of systemd 262 as "not up yet" (T-2002).
- On the incus tier, `--podvm-init=image` gives the instance an isolated
  map of 231,072 ids, `/dev/fuse` and an empty machine-id for the hosted
  snapshot (T-1996), and the image goes to incusd through a pipe, with no
  tarball file in the store (T-1997, PodUtils/podrunner#316).
- On the incus tier, the tarball of the image carries `security.capability`
  and `user.*` as PAX records, so a file capability reaches the root of the
  instance (T-1999).
- `run -d`, `create`, `start`, `stop`, `rm -f` and `exec` (with `-t`,
  `-u`, `-e`, `-w`) hold with `--podvm-init=image` on the namespace rung,
  for a caller that is not uid 0 with a subordinate id range and a
  delegated cgroup2 subtree; `run -t` and `exec -t` of such a run get a pty
  of the devpts of the init (T-2002).

### Changed: podcrates v0.79.0, the refusals of an init, the id of run -d of a machine, 2026-11-20

Record: T-2010, T-2017, T-2042.
Deployed: version 0.2.0-beta.37.

- podcrates `v0.79.0`.
- podcrates `v0.78.1` (with `v0.77.0`).
- podvm takes podcrates `v0.75.0` (PodUtils/podcrates#238) and `v0.76.0`
  (PodUtils/podcrates#239: `pod-extract` sets the extended attributes of a
  layer and names each one that it cannot set).
- A guest under TCG takes a translation cache of 512 MiB in place of
  QEMU's 1 GiB (T-2010): the peak memory of a run with MariaDB and
  PostgreSQL under systemd goes from 3,670 MiB to about 3,300 MiB on the
  cloud host, and its time does not change.
- With `--podvm-init=image` on the namespace rung, `--podvm-confine`,
  `--ulimit`, `--security-opt no-new-privileges` and `--device` refuse by
  name with 125, and so does `run -d` on a host with no delegated cgroup2
  subtree; before, the route dropped the flags with no line (T-2017, call
  C28).
- `run -d --podvm-tier=machine` and `run -d windows:NAME` print the id of
  the container (64 hex digits), as docker does, in place of its name; each
  verb takes the id, a prefix of 12 digits, or the name (T-2042).

## 0.2.0-beta.36 (2026-11-19)

### Known gaps: what the checks of 0.2.0-beta.36 prove, and what stays open, 2026-11-19

Record: T-1949, T-1991, T-2001.
Deployed: version 0.2.0-beta.36.

What the checks of this beta prove: the gate, the integration tests as uid
1000, `workloads.yml`, `arm.yml`, the nightly trial, experiment 434 of the
incus tier (clause 19: systemd as PID 1), and an outside pass with the
binary and `podvm man` only (T-2001), whose one P1 fault is fixed (T-2000).

Each open fault that a user can meet:

- On the syscall tier, a `-v` of one file is refused with "errno 20", and
  `npm` and `npx` of `node:22-slim` end with SIGSEGV while `node` runs
  (T-2001, OP-02 and OP-03). Use a `-v` of a directory, or no tier.
- A SIGUSR1 or SIGHUP to a foreground `podvm run` ends podvm, which
  forwards only SIGINT and SIGTERM, and leaves a record `Dead` also with
  `--rm` (T-2001, OP-05); `container prune` removes it.
- `inspect` of a container names the exit code `.ExitCode`, not
  `.State.ExitCode` (T-2001, OP-06).
- On the incus tier the exit code of an instance is read with `inspect`;
  the tier serves no `wait` (T-1722).
- The hang of `cargo doc` on the syscall tier that podrunner saw is not
  reproduced here (T-1991).
- The faults of `0.2.0-beta.35`'s known gaps stay open where this list
  does not name them as fixed.

### Fixed: Go on the userland rung, apt-get install, the image of the incus tier, 2026-11-19

Record: T-1990, T-1993, T-1995, T-2000.
Deployed: version 0.2.0-beta.36.

- On the syscall tier, a path walk that a rename or a mount on the host
  raced is tried again, as openat2(2) asks, in place of "errno 11" at the
  start of a dynamic program (T-1990, PodUtils/podrunner#308).
- The image of the incus tier keeps a file or a directory of mode 0000
  (`/etc/shadow` of ubi-init) in place of a failure with EACCES (T-1993).
- On the userland rung and the syscall tier, a signal that stops a system
  call of a static program runs its handler in the program, after the
  call, on the program's own signal stack. A Go program (`tsc` of
  TypeScript 7) hung at its first signal of preemption (T-1995,
  PodUtils/podrunner#315).
- On the userland rung, `apt-get install` as `-u 0` works: a process
  whose parent closed the descriptor of the ownership memo (apt marks
  each one close-on-exec before it runs dpkg) opens the memo again from
  its path, so dpkg's `tar` can set the owners (T-2000, found by the
  fifth outside pass).

### Added: systemd as PID 1 on the incus tier, the image on ghcr.io, 2026-11-19

Record: T-1992, T-1993.
Deployed: version 0.2.0-beta.36.

- `--podvm-init=image` with `run -d` or `create` on the incus tier boots
  the init of the image (systemd) as PID 1. The command runs after
  `systemctl is-system-running` gives running or degraded, with its log and
  its exit code, and the instance stops when it ends (T-1993,
  PodUtils/podrunner#313).
- Each release publishes `ghcr.io/podutils/podvm:TAG`: one image `FROM
  scratch` for each architecture with the static binary, under one index
  that is attested in the registry; the notes name each digest beside the
  SHA-256 of its asset (T-1992).

### Changed: podcrates v0.74.0, 2026-11-19

Record: T-1955.
Deployed: version 0.2.0-beta.36.

- podvm takes podcrates `v0.73.0` and `v0.74.0` (PodUtils/podcrates#231,
  #237).

## 0.2.0-beta.35 (2026-11-18)

### Known gaps: what the checks of 0.2.0-beta.35 prove, and what stays open, 2026-11-18

Record: T-1949, T-1984, T-1985, T-1989.
Deployed: version 0.2.0-beta.35.

What the checks of this beta prove: the gate, the integration tests as uid
1000, `workloads.yml`, `arm.yml`, the nightly trial and an outside pass with
the binary and `podvm man` only (T-1989), whose P1 faults are fixed (T-1983,
T-1986, T-1987, T-1988) or named in the manual (T-1984, T-1985, call C25).

Each open fault that a user can meet:

- `--podvm-confine` does not check a program that the dynamic loader runs
  (`ld.so PROGRAM`), nor a change of mode, owner or times of a file in
  reach (T-1984, T-1985): give a `-v` that must stay as it is `:ro`.
- The P2 and P3 faults of the third and the fourth outside pass (T-1980,
  T-1989): `..` after a link on the userland rung and at the root of a
  volume on the syscall tier; wrong exit codes of `system abi`, `load`,
  `import`, `profile show` and `cp`; a refused run of the syscall tier
  leaves `tmpfs/PID/0` in the store.
- The faults of `0.2.0-beta.34`'s known gaps stay open where this list does
  not name them as fixed; T-1981 (Fedora 42) is fixed.

### Fixed: the confine layer, Fedora 42 and AlmaLinux 9, 2026-11-18

Record: T-1981, T-1982, T-1983, T-1986, T-1987, T-1988.
Deployed: version 0.2.0-beta.35.

- On the syscall tier, `--podvm-confine exec=` holds: the handler checks
  each exec against the exec table of the layer, as the interposer does,
  and a payload can neither drop nor widen the table (T-1983).
- On the userland rung, the home of the run is writable to the payload, as
  to uid 0 of the image: `dnf` of Fedora 42 runs (T-1986).
- On the syscall tier, a `-v` volume whose guest path the image does not
  have can be `stat`ed: `ls -d`, `stat`, `cp -r` and `find` of it work
  (T-1988).
- On AlmaLinux 9, `ls -l` no longer dies with SIGSEGV on the namespace and
  the userland rung: the interposer makes the system call of each
  attribute call itself (T-1987).
- On a host with no `chroot(2)` and no user namespace, a program whose
  `PT_INTERP` lies past its first 64 KiB runs: the shells of
  `quay.io/fedora/fedora:42` (T-1981; podcrates `v0.72.0`).
- `run -d --podvm-tier=syscall --podvm-confine SPEC` starts its payload:
  the launcher gives podvm's own binary read and execute in the layer, as
  a foreground run does (T-1982, PodUtils/podrunner#304).

### Changed: podcrates v0.72.0, 2026-11-18

Record: T-1981.
Deployed: version 0.2.0-beta.35.

- podvm takes podcrates `v0.72.0` (PodUtils/podcrates#229).

## 0.2.0-beta.34 (2026-11-18)

### Known gaps: what the checks of 0.2.0-beta.34 prove, and what stays open, 2026-11-18

Record: T-1949, T-1980, T-1981.
Deployed: version 0.2.0-beta.34.

What the checks of this beta prove: the gate, the integration tests as uid
1000, `workloads.yml`, `arm.yml`, the nightly trial and an outside pass with
the binary and `podvm man` only (T-1980), whose P1 faults (T-1978, T-1979)
are fixed.

Each open fault that a user can meet:

- On a host with no `chroot(2)` and no user namespace, a program whose
  `PT_INTERP` lies past its first 64 KiB is refused with 125: the shells of
  `quay.io/fedora/fedora:42` (T-1981; COORD-193 asks podcrates).
- The P2 and P3 faults of the third outside pass (T-1980): on the default
  userland rung with alpine, `ls -l` shows a link that the payload makes in
  the tree as `-> /`; on the syscall tier a file as a `-v` source and a
  command that is not runnable exit 125 or 127 with a message that names
  the wrong cause, and a refused run leaves `tmpfs/PID/0` in the store;
  `--podvm-volume-base` takes a source with `..` that leaves the base;
  `-t` sets no `TERM`.
- The run report of an incus unit has no `oom_kills` (`inspect` gives
  `OomKills`, T-1969).
- The faults of `0.2.0-beta.33`'s known gaps stay open where this list does
  not name them as fixed.

### Fixed: the syscall tier for podrunner's jobs, 2026-11-18

Record: T-1974, T-1976, T-1977, T-1978, T-1979.
Deployed: version 0.2.0-beta.34.

- On the syscall tier, a child of `posix_spawn` runs a link in `/tmp` or
  in a volume: the handler keeps the descriptors of the volumes through
  the child's `close_range` (T-1978). `python3 -m venv` with pip works.
- On the default userland rung, a link that the payload makes in a volume
  keeps the guest's target, so it works in the next run and on the host
  (T-1979).
- The handler of the syscall tier runs each call on a stack of its own, not
  on the payload's alternate signal stack, which Rust's std sizes to 8 KiB
  on a CPU without AMX (T-1976).
- `exec` into a container whose foreground run had `--tmpfs` works again;
  since `0.2.0-beta.33` it refused the ended run's tmpfs directory with
  125 (T-1974).
- On the syscall tier, a relative path of a glibc program through an
  absolute link resolves in the root, not on the host: the handler takes
  `AT_FDCWD` as the kernel does, from the low 32 bits of the register
  (T-1977, PodUtils/podrunner#303).

### Added: the OOM kills of a machine guest, 2026-11-18

Record: T-1969.
Deployed: version 0.2.0-beta.34.

- The run report of a machine guest has `oom_kills`: the guest init gives
  the count `oom_kill` of its kernel with the exit marker (T-1969,
  PodUtils/podrunner#296 ask 6). Measured under TCG with `--podvm-mem
  256M`: a payload that fills the memory ends with 137 and `oom_kills` 1,
  for `run --rm` and for `run -d`; a payload that exits 3 has
  `oom_kills` 0.

## 0.2.0-beta.33 (2026-11-18)

### Known gaps: what the checks of 0.2.0-beta.33 prove, and what stays open, 2026-11-18

Record: T-1949, T-1974.
Deployed: version 0.2.0-beta.33.

What the checks of this beta prove: the gate, the integration tests as uid
1000, `workloads.yml`, `arm.yml`, the nightly trial, experiment 434 (the
incus tier, clauses 1 to 18) and an outside pass with the binary and
`podvm man` only (T-1974), whose P0 and P1 faults are fixed.

Each open fault that a user can meet:

- `--storage-opt size=` is measured only where the pool holds no size (a
  refusal); a pool with a quota (btrfs, zfs, lvm) is not measured.
- On the syscall tier: `getsockname` of a socket in the container names
  `/proc/self/fd/N/...` (OR-07); a file as a `-v` source, a directory as
  the command and an environment over the kernel's limit exit 127 with a
  message that names the wrong cause (OR-10 to OR-12).
- `--podvm-volume-base` accepts a `-v` source that is not under DIR with no
  word (OR-08); the loader family of the userland rung refuses the flag.
- The pty of `-t` is still no controlling terminal: Ctrl-C works, `^Z` and
  the job control of a shell do not (COORD-188).
- The faults of `0.2.0-beta.32`'s known gaps stay open where this list does
  not name them as fixed (OQ-04, OQ-06 to OQ-10).

### Fixed: the faults of the second outside pass, 2026-11-18

Record: T-1974, T-1975.
Deployed: version 0.2.0-beta.33.

- On the syscall tier, `exec` opens each volume under the base of the run:
  a link that replaced a source after the start is refused (exit 125), not
  followed out of `--podvm-volume-base`.
- Ctrl-C of `run -it` and of `run -t` reaches the payload, and the run
  exits with the code of the payload.
- `exec` with no `-w` starts in a `-w` of the unit that is in a volume.
- On the syscall tier, `-v HOST:/tmp` of a foreground run replaces the
  tier's own `/tmp`, and a link in a volume that names an absolute path or
  leaves the volume resolves as in the container: `python -m venv` works
  in a work directory of a volume.
- The ceiling of the size of the binary is 9 000 000 bytes (call C24).

### Fixed: a Unix socket of a volume on the syscall tier, 2026-11-18

Record: T-1973.
Deployed: version 0.2.0-beta.33.

- On `--podvm-tier=syscall`, `connect` and `bind` of a Unix socket take the
  path in the container, as each other path call does: a payload reaches
  a socket of a `-v` directory, and a socket that it binds stays in the
  container (PodUtils/podrunner#301).

### Added: the size of the root disk and the usage of an incus instance, 2026-11-18

Record: T-1964, T-1965.
Deployed: version 0.2.0-beta.33.

- `--storage-opt size=N` of the incus tier sizes the root disk of the
  instance; a storage pool that holds no size (the driver `dir`) refuses
  the run by name and leaves no instance (PodUtils/podrunner#296, ask 1).
- `inspect` of an instance of the incus tier gives `CpuSeconds`,
  `PeakMemoryBytes` and `OomKills` (asks 2 and 6).
- podcrates `v0.71.0`.

### Added: `--env-file0` for a value with a newline, 2026-11-18

Record: T-1971, T-1972.
Deployed: version 0.2.0-beta.33.

- `run`, `run -d`, `create` and `exec` take `--env-file0 PATH`: entries
  `KEY=VALUE` with a NUL after each, as `env -0` writes them, so that a
  multi-line secret stays out of the argv of podvm
  (PodUtils/podrunner#300).
- `--podvm-volume-base` holds on the syscall tier too
  (`--podvm-tier=syscall`, a host with no user namespace): each volume
  under the base opens with no symbolic link, and the handler resolves
  each path under it (PodUtils/podrunner#300, ask 3).

## 0.2.0-beta.32 (2026-11-18)

### Known gaps: what the checks of 0.2.0-beta.32 prove, and what stays open, 2026-11-18

Record: T-1949, T-1970.
Deployed: version 0.2.0-beta.32.

What the checks of this beta prove: the gate (fmt, clippy, the unit and
contract tests, the static build), the integration tests as uid 1000, a
run of `workloads.yml`, experiment 434 (the incus tier, with a container
engine in an instance), and an outside pass of about 30 minutes with the
binary and `podvm man` only (T-1970). Its three P1 faults are fixed.

Each open fault that a user can meet:

- Ctrl-C under `run -it` works through podvm, but the pty is still no
  controlling terminal: `^\`, `^Z` and the job control of a shell do not
  work (COORD-188 asks pod-enter for a session).
- `run -t` with no `-i` hangs where the payload reads stdin (OQ-04).
- `inspect` of a container has no `.Config.*` fields (OQ-06); some
  refusals exit 125 where the exit table says 1 or 2 (OQ-07); `pull -q`
  can hide a registry error (OQ-08).
- `run -d --rm` keeps the record and its tree until `rm` (OQ-09, #474).
- Each `rm` starts a copy of a spare tree, with no bound on the number at
  once (OQ-10); `PODVM_SPARE_TREE=0` turns the copies off.
- The incus tier has no size of the root disk and no CPU time or peak
  memory of an instance yet (PodUtils/podrunner#296, asks 1 and 2: they
  wait for `pod-incus`); no tier gives a sized writable disk (ask 5).
- `oom_kills` of the run report is measured by unit tests only; the run
  of a host with a delegated cgroup2 subtree (`kvm.yml`) comes next.
- A dynamic program that issues raw system calls on the userland rung
  needs `--podvm-tier=syscall` (T-1935, T-1740).
- The other reports of the external QA of `0.2.0-beta.31` that stay open
  are in the record (T-1937 to T-1954).

### Added: the asks of podrunner, 2026-11-18

Record: T-1934, T-1945, T-1966, T-1967, T-1969, T-1970.
Deployed: version 0.2.0-beta.32.

- Each unit has a terminal of its own: `run -d`, `create`, `start` and a
  foreground run on the namespace rung mount a new devpts instance and
  its `ptmx`, so `openpty`, Python's `pty.spawn` and `script` work
  (PodUtils/podrunner#216).
- `--podvm-volume-base DIR` of `run`, `run -d` and `create`: each `-v`
  source under DIR opens with no symbolic link, and the bind takes that
  descriptor. A link under DIR is a refusal with exit 125. The userland
  rung and each guest tier refuse the flag (PodUtils/podrunner#277).
- `--pids-limit N` on the machine tier: the guest holds `pids.max` for
  the command and each child (PodUtils/podrunner#296, ask 4).
- The run report has `oom_kills` where the run has a cgroup leaf: the
  count of OOM kills of `--memory` (PodUtils/podrunner#296, ask 6).
- A foreground `-v HOST:/tmp` (or a path under `/tmp`) is no longer
  hidden by the tmpfs on `/tmp`.
- Ctrl-C in `run -it` interrupts the payload (exit 130).
- A `run -d` refused for a name in use leaves no rootfs tree.
- `exec` starts in the working directory of the container where `-w`
  names none, as docker's does.
- `--podvm-engine` on the incus tier: the instance gets `security.nesting`
  and the intercepts of `mknod` and `setxattr`, so `dockerd` runs in it
  (PodUtils/podrunner#296, ask 3).
- podcrates `v0.70.0`.

### Fixed: the first reports of the external QA of `0.2.0-beta.31`, 2026-11-17

Record: T-1937, T-1938.
Deployed: version 0.2.0-beta.32.

- Two podvm commands at once no longer lose the table of containers: a
  fast `run -d` no longer ends `Dead` with no exit code, and `run` no
  longer fails with "containers.json: No such file or directory" (#472,
  #501). Parallel foreground runs no longer share one file of the exec
  probe.
- `--name` takes docker's rule of a name (#484). `logs` refuses a second
  container and `version` an operand (#486). `image bogus` is a usage
  error (#487). `exec --platform` of a container refuses another
  platform (#489). `doctor` names what the machine profile needs (#491).
- `exec --env-file PATH`, as in `run`: a secret stays out of the argv of
  podvm (PodUtils/podrunner#277).
- An argument that is not UTF-8 is refused by name with exit 125, and any
  other panic ends with one named line and exit 125, not SIGABRT (#505,
  #506). `--tls-verify=false` works (#492). `notebook` bounds its numbers
  (#493, #494, #506). `exec --platform`, `--name`, `logs`, `version`,
  `image`, `doctor` and `man` keep their help (#484 to #491, #497, #520).
- The syscall tier refuses `-u` (it fakes no identity, #508), and the
  `USER` warning names the real uid (#507). A refused run leaves no memo
  file (#475). `save -o` writes nothing on stdout (#522). `system abi`
  exits 125 for an unreadable file (#521).
- `podvm run IMAGE CMD | head -1` ends as a pipeline does: the payload
  gets the broken pipe, and the run keeps its record and its `--rm` (#534).
- `inspect A B` prints one JSON array, and a container comes before an
  image of the same name (#514, #523). A bare `profile`, `lab` and
  `windows` print their help and exit 0 (#532).
- `cp` into an image is refused: it changed the shared extraction that
  each later container copies (#498, #563). A copy out of an image stays.
- `--env-file` and `--report` keep the caller's own file permissions in
  podvm's user namespace (#552), and `--report` refuses a path that the
  writer cannot use before the payload runs (#513).
- `--` ends the options of each verb (#488). `import` names each
  compressed form and refuses a hard link that `extract` would refuse
  (#503, #515, #525). `rmi` of one of several names of an image is an
  untag, also while a container uses the image (#548). `man --roff` and
  `--llms` write each usage line once (#518).
- A SIGINT that a process sends to podvm reaches the payload (#535).
  `run -t` with no `-i` attaches no stdin (#545). A `cp` destination
  that ends with `/` names a directory (#555). `system df` and `image
  prune` count each extraction once and in full (#526).
- `pull` hashes a blob that the store holds and fetches a corrupt one
  again (#490). A record takes the platform that the registry served, so
  `linux/arm64` and `linux/arm64/v8` make one record (#528, #544).
  `image prune` removes the blobs of a pull that a signal stopped, and
  `system df` counts them (#527).
  `--add-host NAME:host-gateway` writes 127.0.0.1 (#480). `load` takes a
  layout that `tar` packed again (#477). The Windows rows of `images`
  take `--filter` (#476).

### Added: the syscall tier for a detached container, 2026-11-17

Record: T-1935.
Deployed: version 0.2.0-beta.32.

- `podvm run -d --podvm-tier=syscall` and `create` keep the tier. `exec`
  in such a container enters the tier, and `inspect` has the field
  `Tier`. On a host with the userland rung only (a GitHub-hosted runner),
  this tier gives a raw `rename`, `renameat2` or `link` of a dynamic
  program (`uv`, `ruff`) the paths of the image: on the loader family
  these reach the host and fail with EACCES (PodUtils/podrunner#189).
- The syscall tier takes a `:ro` volume: a write in it fails with EROFS.
- The tier no longer kills a child of `posix_spawn` (each process spawn of
  a Rust program, such as `uv venv`): the handler read past the end of
  the stack of the child. Python's `subprocess` no longer loses the count
  of `/tmp` (its `close_range` closed it), so its child no longer exits
  127.

### Fixed: the first run of a fresh Windows golden image, 2026-11-17

Record: T-1933.
Deployed: version 0.2.0-beta.32.

- `podvm pull windows:NAME` boots the installed disk once more before it
  becomes the golden image, and so proves that the installed disk boots.
- A foreground `podvm run windows:NAME CMD` runs the command through the
  QEMU Guest Agent of a short-lived machine, as `podvm exec` does. On a
  host with 2 CPUs the run through the mailbox agent timed out at 600 s
  in 3 of 4 runs. The mailbox stays the fallback for an image with no
  agent; `PODVM_WINDOWS_MAILBOX=1` selects it. Measured on `windows:2025` and
  `windows:11`, with 2 and 4 CPUs (kvm runs 44104748355, 44126060517).

### Fixed: a Windows run keeps its overlay in the store, 2026-11-17

Record: T-1932.
Deployed: version 0.2.0-beta.32.

- A foreground `podvm run windows:NAME CMD` writes the overlay of the guest
  beside the catalog, not into the runtime directory, which is a small
  tmpfs on many hosts.

## 0.2.0-beta.31 (2026-11-17)

### Added: `exec`, `cp` and a graceful `stop` of a Windows machine, 2026-11-17

Record: T-1868.
Deployed: version 0.2.0-beta.31.

- The install of a full Windows guest adds the virtio-win drivers and the
  QEMU Guest Agent. A detached machine (`podvm run -d windows:NAME`) then
  takes `podvm exec NAME CMD` (with the exit code of CMD), `podvm cp` in
  both directions, and `podvm stop`, which shuts the guest down through
  its agent.

### Fixed: the source fixup reads no comment, 2026-11-17

Record: T-1931 (podcrates `v0.68.0`).
Deployed: version 0.2.0-beta.31.

- The `HEAD` of the source fixup goes only to the hosts of the lines that
  the package manager reads; a URL in a comment of a sources file (the
  `help.ubuntu.com` of Ubuntu 24.04) gets no request.

### Fixed: `podvm pull windows:2025` and `windows:11` install a full Windows guest, 2026-11-17

Record: T-1867.
Deployed: version 0.2.0-beta.31.

- The root disk of an install is in the store, not in the runtime
  directory, which is a small tmpfs on many hosts; Setup failed when it
  filled.
- The install runs through the reboots of Setup, and the answer file
  sets the password of the built-in Administrator that Windows Server
  asks for.
- Under KVM, `windows:2025` installs in about 9 min and `windows:11` in 11
  to 13 min, and `podvm run windows:NAME ver` answers.

### Changed: the documents name the request of the source fixup, 2026-11-17

Record: T-1931 (PodUtils/podrunner#202).
Deployed: version 0.2.0-beta.31.

- The notes of `--no-source-fixup` say that, without the flag, podvm sends
  one `HEAD https://HOST/` to each host of an `http://` package source of
  the image before the payload starts, and that the flag stops it.

## 0.2.0-beta.30 (2026-11-17)

### Fixed: a detached run sees and signals only its own processes, 2026-11-17

Record: T-1930 (PodUtils/podrunner#200).
Deployed: version 0.2.0-beta.30.

- `podvm run -d`, `create` and `start` on the namespace rung run the
  payload in a PID namespace of its own, with its own `/proc`. A job no
  longer sees or signals the processes of the host, and `podvm exec`
  enters the same PID namespace.

### Changed: podcrates `v0.64.0` and `v0.65.0`, 2026-11-17

Record: T-1924, T-1868 (COORD-166).
Deployed: version 0.2.0-beta.30.

- In `podvm lab run --way-out`, a program in the lab checks a real server
  with the roots of the host; it needs no `SSL_CERT_FILE` of its own.
  An `SSL_CERT_FILE` of the host that does not read refuses the way out
  with a line that names the file.

## 0.2.0-beta.29 (2026-11-16)

### Fixed: a run that `PODVM_MODE` forces is `Up` while it runs, 2026-11-16

Record: T-1786 (issue 330).
Deployed: version 0.2.0-beta.29.

- A foreground run on a rung that `PODVM_MODE` forces is recorded
  running while its payload runs: `ps`, `system df`, `kill`, `wait` and
  `stop` see it, as on each other rung.

### Fixed: `-u` with the subordinate range, and `cp` and `exec` of its trees, 2026-11-16

Record: T-1911.
Deployed: version 0.2.0-beta.29.

- With `PODVM_USERNS_RANGE=1`, a foreground `run -u UID` drops to UID
  for real again; since beta.28 it ran as the owner of the files of root.
- `cp` and `exec` of a container that is not running read and write the
  files that a payload of another id left in its tree.

### Added: `exec`, `cp` and a graceful `stop` of a Windows machine, 2026-11-16

Record: T-1868 (podcrates `v0.63.0`, `pod-qga`).
Deployed: version 0.2.0-beta.29.

- `podvm pull windows:2025` (and `11`, `10`) attaches the virtio-win CD
  0.1.302 (pinned sha256) and installs the virtio-win drivers and the
  QEMU Guest Agent at the first logon.
- A machine of `run -d windows:2025` has the channel of the agent.
  `podvm exec NAME CMD` runs `cmd.exe /d /c CMD` in it, and the exit code
  passes through in 0 to 124. `podvm cp` copies one file either way.
  `podvm stop` sends `guest-shutdown` first. No guest ran this change.

### Added: `podvm lab run --way-out`, 2026-11-16

Record: T-1924 (podcrates `v0.61.0`).
Deployed: version 0.2.0-beta.29.

- `podvm lab run --way-out PROFILE -- CMD` lets the stand-in proxy of a
  network lab send a `CONNECT` that its class passes to the real network,
  directly or through the proxy of the host. CMD never gets the proxy of
  the host or its credential.

### Fixed: `podvm lab run proxy-only` did not hold, 2026-11-16

Record: T-1924.
Deployed: version 0.2.0-beta.29.

- The stand-in proxy of a network lab died when a client closed its
  socket before the answer, and each later `CONNECT` got "Connection
  refused". The lab process now keeps the stand-in alive, and CMD still
  gets the default SIGPIPE.

### Changed: the installer checks the signature of `SHA256SUMS`, 2026-11-16

Record: T-1925 (podcrates `v0.63.0`).
Deployed: version 0.2.0-beta.29.

- `podvm-install.sh` is on the installer core of podcrates `v0.63.0`.
  Where `cosign` is on `PATH` and the run is not offline, it checks the
  keyless signature of `SHA256SUMS` for `nightly.yml` of PodUtils/podvm
  at the tag, and compares each pin and the installer with
  `SHA256SUMS` before a download. A failed check is a refusal, and no
  file changes. `PODVM_COSIGN=none` turns the check off.
- Each release carries `SHA256SUMS` (the binaries, the installer and the
  bundle) and its signature bundle `SHA256SUMS.sigstore.json`, in place
  of `podvm-SHA256SUMS`.

### Added: the manual page and `llms.txt` with each release, 2026-11-16

Record: T-1917.
Deployed: version 0.2.0-beta.29.

- Each release carries `podvm.1` (`podvm man --roff`) and
  `podvm-llms.txt` (`podvm man --llms`), each with its SHA-256 and its
  signature bundle. The release binary writes them, with the date of the
  release commit. `mandoc -Tlint` checks the page in the build.

## 0.2.0-beta.28 (2026-11-16)

### Changed: the machine tier sizes the memory for a large image, 2026-11-16

Record: T-1922 (PodUtils/podrunner#199).
Deployed: version 0.2.0-beta.28.

- With no `--podvm-mem`, a guest whose initrd is over 100 MiB gets about
  three times the initrd and 512 MiB of memory, in place of 512 MiB. A
  smaller `--podvm-mem` gives a warning before the boot, and a guest that
  resets with no output names the memory to give.
- Where the console of the emulator closes, the message gives the exit
  code or the signal of the emulator.

### Changed: a foreground `run` runs as the user of the image with no root, 2026-11-16

Record: T-1927 (podcrates `v0.63.0`).
Deployed: version 0.2.0-beta.28.

- On the namespace rung of a user with no root, a foreground `podvm run`
  runs the payload as the image's `USER`, or as `--user`, as `run -d`
  does since `0.2.0-beta.27`. `--user 0` keeps uid 0.

### Added: `podvm man --llms`, 2026-11-16

Record: T-1917.
Deployed: version 0.2.0-beta.28.

- `podvm man --llms` prints the whole manual as one `llms.txt`. The date
  of `podvm man --roff` comes from `SOURCE_DATE_EPOCH` where it is set.

## 0.2.0-beta.27 (2026-11-16)

### Changed: `run -d` runs as the user of the image with no root, 2026-11-16

Record: T-1927 (PodUtils/podrunner#196, podcrates `v0.62.0`).
Deployed: version 0.2.0-beta.27.

- On the namespace rung of a user with no root, `podvm run -d` and
  `create` run the payload as the image's `USER`, or as `--user`, inside
  the user namespace, as docker does. `--user 0` keeps uid 0.

## 0.2.0-beta.26 (2026-11-16)

### Changed: the machine tier says why it stopped waiting, 2026-11-16

Record: T-1922 (PodUtils/podrunner#198).
Deployed: version 0.2.0-beta.26.

- Where the guest ends before the exit code of the payload, the message
  also says whether the console of the emulator closed or the bound of the
  run came, the seconds since the start, and the size of the initrd.

### Fixed: a file on descriptor 17 reads empty, 2026-11-16

Record: T-1928 (PodUtils/podrunner#197).
Deployed: version 0.2.0-beta.26.

- A program that closes descriptor 17 and opens a file there (Node under
  npm 6) no longer reads that file as empty, and podvm no longer writes
  into it: the interposer uses 17 for its ownership memo only while 17 is
  still the memo.

### Fixed: `run -d --hostname` with no root, 2026-11-16

Record: T-1926 (PodUtils/podrunner#196).
Deployed: version 0.2.0-beta.26.

- `podvm run -d --hostname NAME` and `create --hostname NAME` of a user
  with no root on the namespace rung no longer exit 125: the run gets a
  UTS namespace with NAME.

## 0.2.0-beta.25 (2026-11-16)

### Fixed: a run where a filter refuses `chroot` in each namespace, 2026-11-16

Record: T-1923.
Deployed: version 0.2.0-beta.25.

- Where `chroot` is refused also inside a user namespace (a seccomp
  filter of the caller), `podvm run` takes a no-chroot family in place of
  the namespace rung, which ended with "chroot into the rootfs failed with
  EPERM".

### Fixed: `exec` of a stopped run with no root, 2026-11-16

Record: T-1921 (podcrates `v0.59.0`, COORD-150).
Deployed: version 0.2.0-beta.25.

- On a host that refuses `chroot` to a user with no root but opens a user
  namespace, `podvm exec` of a run that ended no longer exits 125 with
  "chroot into the rootfs failed with EPERM": it takes the loader family.
  The ladder, `doctor`, `system df` and `system info` read the same row.

### Changed: the machine tier says how the emulator ended, 2026-11-16

Record: T-1922 (PodUtils/podrunner#193, #195).
Deployed: version 0.2.0-beta.25.

- Where the guest ends before the exit code of the payload, the message
  names the exit code or the signal of the emulator, whether the guest
  reached the command, its last console lines, and the last line of QEMU,
  also with no `--verbose`.

### Added: `podvm-install.sh`, 2026-11-16

Record: T-1918 (the owner's ruling "Installer", podcrates `v0.58.0`).
Deployed: version 0.2.0-beta.25.

- Each release carries `podvm-install.sh` and the offline bundle
  `podvm-VERSION.tar.gz`. The installer needs no root, checks each file
  against its pin, and a second run changes nothing.

### Fixed: a volume keeps the namespace rung, 2026-11-16

Record: T-1920 (PodUtils/podrunner#189).
Deployed: version 0.2.0-beta.25.

- A foreground `run -v` of a user with no root binds the volume and stays
  on the namespace rung, so a raw `rename` of `uv` or `ruff` works.
- `podvm lab run --allow-connect PORT` lets `bind-denied` reach a proxy.

### Changed: `podvm lab` runs the profiles of `pod-lab`, 2026-11-15

Record: T-1916 (PodUtils/podcrates#188).
Deployed: version 0.2.0-beta.25.

- `podvm lab profiles`, `run` and `check` take the 16 profiles of podcrates
  `pod-lab`. The lab checks the profile from inside before CMD runs.
- `podvm lab check` measures this host: exit 0 holds, 1 fails, 3 unseen.
- `inherited-fds` holds descriptors 3 to 9.

### Changed: `run -d` and `create` enter the namespace rung with no root, 2026-11-15

Record: T-1912.
Deployed: version 0.2.0-beta.25.

- Where an unprivileged user can open a user namespace, `run -d` and
  `create` enter the namespace rung through pod-enter (podcrates
  `v0.53.0`), with the host's device nodes.

## 0.2.0-beta.24 (2026-11-15)

### Added: `podvm lab run` and `podvm lab check` of hostile host classes, 2026-11-15

Record: T-1916 (PodUtils/podrunner#180, #182).
Deployed: version 0.2.0-beta.24.

- `podvm lab run PROFILE[,PROFILE...] -- CMD` runs CMD in a hostile host
  class with no root: `bind-denied`, `getsockname-denied`, `userns-off`,
  `small-tmp`, `noexec-tmp` and `inherited-fds`. `podvm lab check` proves
  each part on this host; `podvm lab profiles` lists them. A part that the
  host cannot give refuses with exit 125.

### Fixed: `kvm` under QEMU user mode, 2026-11-15

Record: T-1907 (PodUtils/podvm#401).
Deployed: version 0.2.0-beta.24.

- The machine tier and the Windows guest use KVM only where `/dev/kvm`
  runs a guest of podvm's architecture. An aarch64 podvm in an emulated
  container on an x86_64 host now runs TCG, or refuses
  `PODVM_MACHINE_ACCEL=kvm` by name.

### Fixed: `tar -x` of a link before its target on the userland rung, 2026-11-15

Record: T-1915 (PodUtils/podrunner#178).
Deployed: version 0.2.0-beta.24.

- `utimensat` and `fchmodat` with `AT_SYMLINK_NOFOLLOW` act on the link,
  so GNU tar extracts a link that comes before its target, or a dangling
  one (`actions/setup-python` with Python 3.13).

### Fixed: "a passed descriptor goes onto 17", 2026-11-15

Record: T-1914 (PodUtils/podrunner#177).
Deployed: version 0.2.0-beta.24.

- `podvm run` and `run -d` from a parent that holds descriptors 3 to 15
  open (podrunner under `podnet pod`) no longer exit 125: podvm holds the
  number of the memo (17) from its start.

## 0.2.0-beta.23 (2026-11-15)

### Added: `--store DIR`, 2026-11-15

Record: T-1913 (PodUtils/podrunner#168).
Deployed: version 0.2.0-beta.23.

- `podvm --store DIR VERB` (or `podvm VERB --store DIR`) uses DIR as the
  store, with the meaning of `PODVM_STORE`.

### Changed: podvm takes podcrates `v0.52.0`, 2026-11-15

Record: T-1908, T-1912.
Deployed: version 0.2.0-beta.23.

- `run -d --hostname` names the UTS namespace of the namespace rung
  through `Plan::hostname` of pod-enter; the probe of KVM checks the
  architecture of the guest that the device runs (PodUtils/podvm#407).
- Each blob of a pull uses the registry token of the manifest, with no
  token request of its own (T-1850).

### Added: `--memory`, `--cpus` and `--pids-limit` in a delegated cgroup2 subtree, 2026-11-15

Record: T-1747 (PodUtils/podrunner#110).
Deployed: version 0.2.0-beta.23.

- Where the host delegates a cgroup v2 subtree to the user (a systemd user
  session, for example), `podvm run` and `podvm run -d` hold `--memory`,
  `--cpus` and `--pids-limit` in a leaf of the run, and name an OOM kill.
  Elsewhere each flag still refuses with exit 125 and the reason.

### Changed: podvm takes podcrates `v0.51.0`, 2026-11-15

Record: T-1890, T-1875, T-1909.
Deployed: version 0.2.0-beta.23.

- An arm64 guest of the machine tier fetches its pinned kernel itself
  (`alpine-netboot-aarch64` of `pod-services`); `PODVM_MACHINE_KERNEL_ARM64`
  is an override now, not a need.
- The Windows agent of `pod-guest` tries its shutdown again when `ping`
  fails (PodUtils/podvm#380).
- A run in the user namespace of T-1909 gets `/dev/null`, `/dev/zero`,
  `/dev/random` and `/dev/urandom` of the host, leaves no tree behind, says
  nothing of the ids of its first extraction, and `probe` and `system
  info` report the rung that `run` enters. A process that the payload left
  ends with the run.
- Two runs at the same time, one in a user namespace and one outside it,
  no longer remove each other's tree while it is filled.
- `exec` into a container of `--hostname` gives the name.

### Added: `exec` and `cp` join a run in a user namespace, 2026-11-15

Record: T-1910.
Deployed: version 0.2.0-beta.23.

- `podvm exec` and `podvm cp` into a foreground run that podvm put in a
  user namespace (T-1909) join its user, UTS, PID and mount namespace:
  the command sees the `/tmp` and the `/proc` of the run, as uid 0 of it.

## 0.2.0-beta.22 (2026-11-15)

### Changed: an unprivileged foreground `run` enters the namespace rung, 2026-11-15

Record: T-1909 (PodUtils/podvm#397), call C21.
Deployed: version 0.2.0-beta.22.

- Where the host opens user namespaces, `podvm run` of a user with no
  capability opens a user, a PID and a UTS namespace and enters the
  namespace rung: the payload runs as uid 0 of that namespace, with its
  own `/proc`, and `--hostname` holds (as it now does for uid 0 on the
  namespace rung). Before, such a user got the
  userland rung. `run -d`, `create` and `exec` are unchanged.
  `PODVM_USERNS=0` keeps the old entry.

### Changed: `podvm probe` names why a stronger rung is not taken, 2026-11-15

Record: T-1903 (PodUtils/podvm#397).
Deployed: version 0.2.0-beta.22.

- `podvm probe` names on stderr the call that keeps the namespace rung and
  the chroot rung from the run, and says when the host opens a user
  namespace that the namespace rung does not use yet (T-1909).

### Fixed: name resolution under `--podvm-confine`, 2026-11-15

Record: T-1902 (PodUtils/podvm#396).
Deployed: version 0.2.0-beta.22.

- Under `--podvm-confine`, a musl payload on the userland rung resolves
  names again. musl reads `/etc/resolv.conf` with a raw system call, and
  the confine layer refused that file, so each name failed with
  `EAI_AGAIN`.

### Added: `--hostname` for `run` and `create`, 2026-11-15

Record: T-1908 (PodUtils/podvm#402, PodUtils/podrunner#115).
Deployed: version 0.2.0-beta.22.

- `podvm run --hostname NAME` gives the payload NAME for `uname -n`,
  `hostname`, `/etc/hostname`, `$HOSTNAME` and `/etc/hosts`, on the
  userland rung (native-static and loader family). The namespace rung, the
  machine tier and the incus tier refuse it with exit 125 by name.

### Added: `podvm exec` into a running guest of the machine tier, 2026-11-15

Record: T-1750 (PodUtils/podcrates#124, ask of podswarm).
Deployed: version 0.2.0-beta.22.

- `podvm run -d --podvm-tier=machine IMAGE CMD` keeps the guest running,
  and `podvm exec NAME CMD` runs a command in it in about 0.2 s, with its
  stdout, stderr and exit code. `ps`, `stop`, `rm` and `logs` serve the
  guest. Before this, `-d` with the machine tier ran in the foreground and
  was ignored.

### Added: a linux/arm64 guest of the machine tier on an x86_64 host, 2026-11-15

Record: T-1890 (PodUtils/podrunner#102).
Deployed: version 0.2.0-beta.22.

- `podvm run --podvm-tier=machine --platform linux/arm64 IMAGE` boots an
  aarch64 guest under TCG with `qemu-system-aarch64` of the host, and
  gives stdout, stderr and the exit code as for x86_64. Until podcrates
  pins the kernel, `PODVM_MACHINE_KERNEL_ARM64` names it.

### Added: `podvm windows view` shows the screen of a guest in a browser, 2026-11-15

Record: T-1899.
Deployed: version 0.2.0-beta.22.

- `podvm windows view NAME` prints a URL on 127.0.0.1; the page is the
  noVNC client (fetched once into the store, its digest pinned), connected
  to the screen of the running guest.

## 0.2.0-beta.21 (2026-11-15)

### Fixed: a `:ro` volume holds for a static image where chroot is denied, 2026-11-15

Record: T-1901 (PodUtils/podrunner#111).
Deployed: version 0.2.0-beta.21.

- `podvm run -d -v SRC:DST:ro` of a static image (the native-static rung)
  was refused with exit 125. The handler of the rung now answers EROFS for
  each write into the volume, also from a static program; a read works.
  `--read-only` of the rootfs stays on the loader family only.

### Added: the guests of the machine tier need no QEMU on the host, 2026-11-15

Record: T-1875.
Deployed: version 0.2.0-beta.21.

- A host with no QEMU needs no install for Windows and DOS guests and for
  the Linux guest of `--podvm-tier=machine`: podvm
  fetches a pinned static QEMU 9.2.0 and its firmware (54 MiB) into its
  store on the first run (T-1875). A QEMU of the host still wins.

### Added: `podvm run -d windows:dos`, with `ps`, `stop`, `start`, `rm` and `logs -f`, 2026-11-15

Record: T-1870 (partial), T-1869 (partial), T-1899 (partial).
Deployed: version 0.2.0-beta.21.

- `podvm run -d --name NAME windows:dos` (also `windows:validationos`
  and an installed setup ISO) starts a detached guest; `podvm ps` lists it
  beside the containers, `podvm stop` powers it off, `podvm start` boots
  it again from its own disk, `podvm rm` removes it, and `podvm logs -f`
  follows its serial line. A guest ends at the end of
  its lifetime (`--timeout`, else 24 h), and no emulator stays after
  `stop`, `rm -f` or the lifetime. Before this, `run -d windows:dos` asked
  Docker Hub for an image and failed.
- `podvm run -d -p 33890:3389 windows:2025` publishes a port of the guest
  on 127.0.0.1 (an address in the value changes it), `podvm port NAME`
  prints the forwards, and `podvm windows
  screenshot NAME FILE` writes a screen dump of a running guest.
- `podvm windows view NAME` serves the VNC stream of a running guest as a
  WebSocket on 127.0.0.1 for a noVNC client (T-1899).

## 0.2.0-beta.20 (2026-11-15)

### Added: `podvm pull windows:2025` installs Windows from its setup ISO, 2026-11-15

Record: T-1867 (partial), T-1861 (partial), T-1871 (partial).
Deployed: version 0.2.0-beta.20.

- `podvm pull windows:2025` (also `11` and `10`) fetches the setup ISO,
  installs it unattended under KVM, prints each phase with the elapsed
  time, and writes a golden image with no backing file. The password of
  the user `podvm` goes into a file of mode 0600 beside it. Under TCG the
  install is refused unless `PODVM_MACHINE_ACCEL=tcg` asks for it. The
  first install under KVM is not measured yet.
- `podvm run windows:2025 CMD` and `podvm run windows:validationos CMD`
  run the command in the guest and give its exit code. The first run of
  Validation OS provisions it one time.
- `podvm windows` takes `PODVM_MACHINE_ACCEL` and names the group `kvm`
  when `/dev/kvm` does not open.

### Fixed: `exec` takes the cached probe, and one exec table reaches a confined payload, 2026-11-15

Record: T-1850 (partial), T-1892, T-1823, T-1849, T-1845, T-1858, T-1837, T-1846 (partial).
Deployed: version 0.2.0-beta.20.

- `exec IMAGE true` read the full probe on each call: 77 ms here, now 14
  ms, as `run` reads the cache.
- The interposer checks a confined exec against the one table of host
  paths that `pod-enter` writes (`PODVM_EXEC_HOST`).
- The incus tier deletes the instance of a failed start, `rm` names the
  state of an instance, and `system info` refuses a `tier` value that
  `run` refuses.

### Changed: podcrates `v0.50.0`; the Windows guest under KVM, 2026-11-15

Record: T-1864, T-1894, T-1873 (partial), T-1861 (partial), T-1876.
Deployed: version 0.2.0-beta.20.

- `kvm.yml` run 43672193303: `windows setup` of Validation OS and the
  exit codes of `windows run` pass under KVM.
- `podvm run windows:dos ver` works end to end under TCG (experiment
  451), and a weekly job checks the pins of the Windows catalog.

### Fixed: a quiet run prints no line of the extraction, 2026-11-15

Record: T-1852 (partial).
Deployed: version 0.2.0-beta.20.

- The first run of an image printed `<layer>: Extracted (N entries, M
  whiteouts)` on stderr also with no `--verbose`. It now prints the line
  only with `--verbose`, or with a failed extraction.

### Added: limits of memory, CPU and processes on the incus tier, 2026-11-15

Record: T-1897 (PodUtils/podrunner#110).
Deployed: version 0.2.0-beta.20.

- `--memory`, `--cpus` and `--pids-limit` become the limits of the incus
  instance (`limits.memory`, `limits.cpu`, `limits.processes`), and the
  report names them. Each other tier refuses them by name; `--ulimit
  nproc=` and `--ulimit as=` hold on each tier.

### Fixed: refusals and help texts name the cause and what the binary does, 2026-11-15

Record: T-1829, T-1832, T-1836, T-1838, T-1851, T-1857.
Deployed: version 0.2.0-beta.20.

- `run` with no image prints the usage line and the cause (exit 1); a
  flag with no value names the spelling of the caller; `logs --tail -1`
  says that the count is zero or more.
- A pull of a repository that does not exist says that it does not exist
  or is private; the platforms of an index show each one once, with no
  attestation; a changed blob of `load` names its entry.
- A run on a store of another user names the owner and `$PODVM_STORE`.
- The help of `exec`, `extract` and `pull`, the manual heads and the help
  columns of `windows` and `machine ssh` say what the binary does; the
  gate fails a text that waits for a done entry.

## 0.2.0-beta.19 (2026-11-15)

### Added: `container prune` and the `container` group, 2026-11-15

Record: T-1848.
Deployed: version 0.2.0-beta.19.

- `podvm container prune` removes each exited or dead container and its
  rootfs tree, and prints the bytes that the trees held. A created or
  running container stays.
- `podvm container ls|rm|start|stop|...` runs the top-level verb of the
  same name.

### Fixed: a detached run of a static image where chroot is denied, 2026-11-15

Record: T-1896 (PodUtils/podrunner#100, case 2).
Deployed: version 0.2.0-beta.19.

- `run -d` and `create` of a static image (`busybox:1.37.0-musl`) on a
  host that denies chroot refused with "the memfd family has no detached
  driver". The native-static rung now has a detached driver; `wait`,
  `logs` and `stop` work.

### Fixed: `save` by an index digest after a pull by tag, 2026-11-15

Record: T-1895 (PodUtils/podrunner#104), T-1841.
Deployed: version 0.2.0-beta.19.

- A pull by tag and a pull by the index digest gave two records of one
  manifest, and `save` of the digest refused them as two images. They are
  now one image.
- `save` takes `--platform`, which its refusal named.

### Fixed: each long flag takes `--flag=value`, 2026-11-15

Record: T-1853, T-1833.
Deployed: version 0.2.0-beta.19.

- 50 long flags refused `--flag=value` as a bug in podvm, for example
  `stop --time=1`, `kill --signal=KILL` and `ps --all=true`. A valued
  flag takes `=VALUE`, and a boolean takes docker's `=true` and `=false`.
- `run --attach` and `--expose` take their value, as docker's do; `run
  --expose 80 alpine` read `80` as the image.
- Each command answers `-h` and `--help` with exit 0.

### Fixed: `cp` onto a directory, and the modes of `cp -r`, 2026-11-15

Record: T-1822.
Deployed: version 0.2.0-beta.19.

- `cp FILE NAME:/etc` put nothing and blamed the source. A file onto a
  directory now goes into it under its own name, in both directions.
- `cp -r` keeps the modes 700 and 711 of the directories.

### Changed: the banner and the report, 2026-11-15

Record: T-1824, T-1826, T-1825, T-1834, T-1835.
Deployed: version 0.2.0-beta.19.

- The notice of the machine tier follows `-q` and `--verbose`, as the
  banner does; a default run prints nothing.
- `--no-steps` and an image with no `pacman-key` leave a row in the
  `degradations` of the report.
- A `--report` that cannot be written exits 125, and the report of a
  detached run gets the end of its payload: `exit_code`, `signal` and
  `timed_out`.
- `system info --format '{{json .X}}'` prints counts and `StrictOk` as
  numbers and booleans, and `compare --strict` refuses an empty or
  partial report.

### Fixed: the parse of `run` and the help of its options, 2026-11-15

Record: T-1828, T-1831, T-1839, T-1840.
Deployed: version 0.2.0-beta.19.

- `--add-host` refuses a value that is not an address, `-e =V` is
  refused, `--env-file` keeps the quotes of a value, and the help of
  `run` and `create` says only what the verbs do.
- `load` refuses an unknown `schemaVersion`, and the `images` table
  shows the platform where two records share a tag.

### Fixed: the answers of the machine tier, `profile show` and the `ps` table, 2026-11-15

Record: T-1823, T-1849, T-1845, T-1858.
Deployed: version 0.2.0-beta.19.

- The machine tier makes a missing `-w` directory, refuses a file there
  by name, and refuses a missing entrypoint before the boot with 127; no
  answer reads "no exit marker" any more. Its help names
  `qemu-system-x86_64` and says what `--podvm-mem` sizes.
- `profile show` writes nothing on stdout when it refuses.
- `ps` and the other tables pad by the columns of the terminal, so a
  CJK command keeps its row in line.

### Fixed: piped input to a machine run with `-t`, 2026-11-15

Record: T-1885.
Deployed: version 0.2.0-beta.19.

- `printf 'x\n' | podvm run --podvm-tier=machine -t IMAGE cat` printed
  nothing: podvm read the input for the run archive, and the terminal of
  the guest got only the end of input. It now gets each byte.

### Changed: podcrates `v0.49.0`, 2026-11-15

Record: T-1893, T-1894 (partial).
Deployed: version 0.2.0-beta.19.

- A provision of a Windows guest stops its emulator on each error.
- A provision types after a fixed wait (TCG), or when the screen settles
  (KVM). Under KVM, `windows setup` of Validation OS passed in 37 s.

### Added: `images` and `rmi` know the Windows names, 2026-11-14

Record: T-1861 (partial), T-1864 (partial).
Deployed: version 0.2.0-beta.19.

- `podvm images` lists each Windows name that the store holds, and
  `podvm rmi windows:NAME` removes its files.
- A provision of a Windows guest waits longer for its console under TCG
  (60 s of a still screen, an estimate) before it types.

### Added: `windows:validationos` fetches only its disk, by a UDF reader, 2026-11-14

Record: T-1863.
Deployed: version 0.2.0-beta.19.

- `podvm pull windows:validationos` reads the UDF directory of the ISO by
  range requests and fetches only the VHDX (900 MiB of 2.4 GiB), checked
  against a pinned sha256.
- `podvm windows fetch --url URL --extent FILE` prints the byte range of
  FILE in a UDF image and downloads nothing.

### Added: `podvm pull windows:NAME`, a resumable download with progress, and a test of the broker, 2026-11-14

Record: T-1820, T-1861 (partial), T-1862.
Deployed: version 0.2.0-beta.19.

- `podvm pull windows:NAME` fetches and checks the medium of the catalog
  (and makes the DOS base) instead of asking a registry; an unknown name
  exits 1 with the list of names.
- A Windows download prints one progress line for each twentieth, and
  resumes with a range request after a break.
- A fixture upstream proxy tests the broker: an allowed host gets 200,
  and an upstream refusal gives a 502 that names its status.

### Added: the answer-file stick and the boot options of a Windows guest, 2026-11-14

Record: T-1865, T-1866, T-1883.
Deployed: version 0.2.0-beta.19.

- `podvm-windows` writes `autounattend.xml` into a FAT stick (mode 0600)
  and gives its read-only USB medium; golden files pin the answer file
  of 11, Server 2025 and 10.
- The boot options of a Windows guest: the mailbox run of ValidationOS
  keeps `-nic none`; a desktop gets a user-mode NIC, a USB tablet and
  the Hyper-V flags under KVM, for the install of T-1867.
- `create` and `run` say which entries the extraction could not make (a
  fifo, a device node), as `extract` does.

### Changed: podcrates `v0.45.0`, 2026-11-14

Record: T-1827, T-1842, T-1881, T-1882, T-1891, T-1862 (partial).
Deployed: version 0.2.0-beta.19.

- Extraction keeps the exact mode of each directory of the image, also
  0555, and makes a directory where an earlier layer had a link.
  A user who is not root can remove such a tree.
- `--ulimit` keeps the last value of each resource; `-1` takes the hard
  limit podvm has; a hard value over it is refused with both numbers.
- `--insecure-registry` with a bad host exits 1 and names the value.
- A Windows download resumes with a range request where it broke.

## 0.2.0-beta.18 (2026-11-14)

### Fixed: the machine tier refuses an image of another architecture by name, 2026-11-14

Record: T-1889 (PodUtils/podrunner#102).
Deployed: version 0.2.0-beta.18.

- `run --podvm-tier=machine --platform linux/arm64` booted the x86_64
  guest and ended with "the guest gave no exit marker". It now refuses
  before the boot, exit 125, and names the entry that plans a guest of
  another architecture (T-1890).

### Fixed: `--podvm-confine` on the userland rung resolves the links of the image inside it, 2026-11-14

Record: T-1887, T-1888 (PodUtils/podvm#364, a patch of Nemo-010).
Deployed: version 0.2.0-beta.18.

- A path of the spec that is an absolute link of the image (`/bin/sh`
  of alpine links to `/bin/busybox`) was opened from the host root and
  refused at 125 where the host lacked the target. Each path now
  resolves inside the tree that serves it.
- A required path that the image lacks, or whose link leaves the tree,
  refuses with the guest path the caller wrote; it took a rule on a
  host file before.

### Fixed: `exec` after a `--tmpfs` run, the object of the interposer, and a fetch that cannot fit, 2026-11-14

Record: T-1830, T-1843, T-1844, T-1862 (partial), T-1786 (partial).
Deployed: version 0.2.0-beta.18.

- `exec` into a container whose run had `--tmpfs` refused at 125 or saw
  a removed directory; it now sees the tree of the image at that path.
- The object of the interposer is written through a file name of its own
  with `O_EXCL` and `O_NOFOLLOW`, so a symlink in the root of the image
  cannot redirect the write, and two entries into one root cannot mix
  two objects.
- A fetch of a Windows catalog name refuses before the first byte when
  the disk or `RLIMIT_FSIZE` cannot hold the file.
- The native-static rung also shows a foreground run as `Up`.

### Changed: podcrates `v0.44.0`; a foreground run is live in its record, 2026-11-14

Record: T-1786 (partial), T-1807, T-1813, T-1881 (partial), T-1879.
Deployed: version 0.2.0-beta.18.

- A foreground `run` reads `Up` in `ps` while its payload runs, on the
  chroot, namespace and userland rungs: `kill`, `stop`, `wait` and `exec`
  reach it, and `system df` counts it running.
- Extraction keeps the setuid and setgid bits of a file of mode 4755,
  2755 or 6755.
- Security: extraction changes the mode of a directory through a
  descriptor that does not follow a symlink, so a layer cannot change
  the mode of a directory outside the tree. `tmp` keeps 1777, and a
  directory that a later layer declares again takes its new mode.
- A restarted container shows no exit code of the run before, and a
  `Dead` record names no pid.

### Fixed: `system df` prints the IMAGE ID of `images`, 2026-11-14

Record: T-1814, T-1852 (partial).
Deployed: version 0.2.0-beta.18.

- `system df` printed the manifest digest in its IMAGE ID column; it now
  prints the config digest, as `images` and `inspect` do. Two platform
  records of one reference show the platform after the tag.
- Experiment 443 has rows for the checks of the external QA report.

### Fixed: `podvm windows doctor` checks more, and the UEFI firmware of Debian and Ubuntu is found, 2026-11-14

Record: T-1871 (partial).
Deployed: version 0.2.0-beta.18.

- The doctor names the QEMU version, the firmware pair, the free disk,
  the file-size ceiling, a host that is a VM, the state of each Windows
  name, and the next command; it exits 1 with the install line where no
  QEMU is found.
- The firmware search took `OVMF_CODE.fd`, and Debian and Ubuntu ship
  `OVMF_CODE_4M.fd`; podvm now finds the code and the vars of one build.

### Added: the answer file of an unattended Windows install, 2026-11-14

Record: T-1866 (partial).
Deployed: version 0.2.0-beta.18.

- `podvm-windows` builds `autounattend.xml` for Windows 11, Server 2025
  and Windows 10 with a random password; its media and the install
  itself come with T-1866 and T-1867.

### Added: `podvm run windows:NAME`, and `windows:dos` with no setup, 2026-11-14

Record: T-1861 (partial).
Deployed: version 0.2.0-beta.18.

- A catalog of Windows guests with pinned URL, size and sha256 of each:
  `windows:dos`, `windows:validationos`, `windows:11`, `windows:2025`,
  `windows:2022`, `windows:2019` and `windows:10`. `podvm run
  windows:dos ver` now fetches FreeDOS itself, checks it and boots it,
  with no flag and no script. The other names are refused by name until
  the steps that turn their download into a disk exist.

### Fixed: the incus tier refuses the options that its instance ignored, 2026-11-14

Record: T-1854.
Deployed: version 0.2.0-beta.18.

- `run --podvm-tier=incus` took `--user`, `--read-only`, `--podvm-confine`,
  the limits, `--timeout`, `-t` and more, and dropped them; it now
  refuses each by name with exit 125, as the machine tier does
  (T-1808). A test holds the table of each option on each guest tier.

### Fixed: a restarted container shows no exit code of the run before, 2026-11-14

Record: T-1807 (partial).
Deployed: version 0.2.0-beta.18.

- After `restart` or `start`, `inspect` showed `running` with the exit
  code and the end time of the run before; they are cleared now while
  the new run runs.

### Fixed: concurrent `create` of an image that was never extracted, 2026-11-14

Record: T-1886, PodUtils/podvm#358.
Deployed: version 0.2.0-beta.18.

- Several `create`, `run`, `cp` or `extract` at once of a pulled image
  that was never extracted wrote one tree together, and the first to
  fail removed it under the others: about half of eight containers were
  lost. One extraction of an image runs at a time now; the others wait
  and use its tree. (A patch of the tester Nemo-010.)

### Fixed: the `--report` of a machine run, 2026-11-14

Record: T-1803.
Deployed: version 0.2.0-beta.18.

- The report of a run on the machine or incus tier read as a refusal,
  with no rung, image or exit code; it now names the tier, the image and
  its digest, the payload's exit code, and the timeout.

### Fixed: `--timeout` on the machine tier, 2026-11-14

Record: T-1809.
Deployed: version 0.2.0-beta.18.

- `run --podvm-tier=machine --timeout 2` killed the guest 10 s late and
  exited 125 with a line about QEMU's socket; it now kills at the bound
  and exits 137, as the other rungs do.

### Fixed: no emulator outlives podvm, 2026-11-14

Record: T-1884.
Deployed: version 0.2.0-beta.18.

- A machine run that podvm left on a signal (the SIGTERM of `timeout`,
  a SIGKILL) left its QEMU running. The emulator now dies with podvm.

### Fixed: `-t` ends the input of the payload, and `-d -t` is refused, 2026-11-14

Record: T-1815, T-1817.
Deployed: version 0.2.0-beta.18.

- `run -t` never gave the payload the end of its input, so `cat
  </dev/null` hung; podvm now sends the terminal's end of input (VEOF)
  when its stdin ends, on the rootfs rungs and on the machine tier.
- `run -d -t` and `create -t` took `-t` and gave the payload no
  terminal; they are refused by name now.

### Fixed: `logs` of a foreground run, `probe --cached`, and the `=` forms of two machine flags, 2026-11-14

Record: T-1806, T-1811, T-1812.
Deployed: version 0.2.0-beta.18.

- The log of a foreground run held stdout only; it now holds stderr too,
  each write in its order.
- `probe --cached` gave the rung that the probes select, where `probe`
  gives the rung that `run` enters; both now give the entered rung.
- `--podvm-net=none` and `--podvm-channel=V` were refused as "a bug in
  podvm"; they parse as the space forms. `start`, `ps` and `rm` refuse a
  tier other than incus by name.

### Fixed: `remote ssh` runs no `node` of PATH that is not its helper, 2026-11-14

Record: T-1821.
Deployed: version 0.2.0-beta.18.

- With no podvm-ssh helper beside podvm, `remote ssh serve` ran the
  first `node` on PATH, Node.js on most hosts. podvm now takes a helper
  beside itself, or on PATH only as `podvm-ssh-NAME`, and refuses by
  name otherwise.

### Fixed: an `rmi` after `rm` is no longer refused while the spare tree fills, 2026-11-14

Record: T-1781 (correction), PodUtils/podvm#357.
Deployed: version 0.2.0-beta.18.

- The detached fill of the spare tree took the image's payload hold, so
  an `rmi` or `image prune` in the seconds after `rm` was refused as "in
  use by a running container" while `ps -a` was empty. The fill now
  holds a lock of its own, which a removal does not wait for; a fill
  that loses its source removes its partial tree. (A patch of the
  tester Nemo-010.)

### Fixed: `exec`, `save`, `load` and `import` exit 1 for a missing image or an invalid name, 2026-11-14

Record: T-1842 (partial), PodUtils/podvm#356.
Deployed: version 0.2.0-beta.18.

- `exec` of an image that the store does not have, `save` of a missing
  image and `import` of an invalid name exited 125; they exit 1 now, as
  `inspect`, `rmi` and docker do. An I/O failure stays 125.

## 0.2.0-beta.17 (2026-11-14)

### Fixed: a missing container name exits 1, 2026-11-14

Record: T-1805.
Deployed: version 0.2.0-beta.17.

- `start`, `stop`, `restart`, `rm`, `logs`, `wait`, `kill` and `cp` on a
  name that resolves to nothing exited 125; they now exit 1 with one
  line, as docker does. `kill` of an exited container and `rm` of a
  running one exit 1, and `start` of a running container exits 0.

### Fixed: a glibc 2.34 image with no `libdl.so.2` on the userland rung, 2026-11-14

Record: T-1880, PodUtils/podrunner#100.
Deployed: version 0.2.0-beta.17.

- Where chroot is denied, `podvm run busybox:1.37.0` refused: the glibc
  object of the interposer needed `libdl.so.2`, which a glibc 2.34 image
  can omit. podvm now carries a second glibc object for glibc 2.34 and
  later, which needs no `libdl.so.2`, and takes it where the first is
  declined.

### Fixed: a full stdout, 2026-11-14

Record: T-1816.
Deployed: version 0.2.0-beta.17.

- With stdout on a full disk (`/dev/full`), `version`, `ps`, `probe`,
  `doctor` and `inspect` aborted with exit 134, and `images` and `logs`
  exited 0 with their answer lost. Each verb now exits 125 with one line
  on stderr that names the error.

## 0.2.0-beta.16 (2026-11-14)

### Fixed: `exec=` of `--podvm-confine` on the userland rung, 2026-11-14

Record: T-1819.
Deployed: version 0.2.0-beta.16.

- On the userland rung, `--podvm-confine` did not deny a script or a
  program outside its `exec=` paths and the system directories: the
  kernel executed the loader of the image, which the layer grants. The
  interposer now checks each program against the exec table of the
  layer and refuses with EACCES. A static program that `exec=` grants
  ran with 126; it now runs.

### Fixed: `--no-host-cas` on an image with no CA bundle, 2026-11-14

Record: T-1818.
Deployed: version 0.2.0-beta.16.

- On an image that ships no CA bundle, `--no-host-cas` still put the
  host bundle (or the file that `SSL_CERT_FILE` names) into the image.
  podvm now gives the completion no host bundle under the flag.

### Fixed: a sealed bundle with a member outside the guest root is refused, 2026-11-14

Record: T-1810.
Deployed: version 0.2.0-beta.16.

- `run --podvm-sealed` skipped a member such as `../x` and exited 0, and
  put a member `/x` at the root of the guest. A member with `..` or a
  leading `/` now refuses the bundle with exit 125 before the boot, and
  an empty stream says that the bundle is empty.

### Fixed: the machine tier refuses the flags that its guest ignored, 2026-11-14

Record: T-1808.
Deployed: version 0.2.0-beta.16.

- `run --podvm-tier=machine` took `--podvm-confine`, `--user`,
  `--add-host`, `--read-only`, `--tmpfs`, `--ulimit`, `--security-opt`,
  `--cap-drop` and `--label` and dropped them: the payload ran as root
  with each capability. It now refuses each by name with exit 125 before
  the boot.

### Fixed: `--read-only` kept a `:ro` volume with a trailing `/` writable, 2026-11-14

Record: T-1804.
Deployed: version 0.2.0-beta.16.

- `run --read-only -v HOST:/data/:ro` let the payload write to the
  volume: the table held `rw:/data/` and `ro:/data`, and the `rw:` entry
  won. podvm now keeps one spelling of each guest path, and in the
  interposer an `ro:` entry wins a tie.

### Fixed: a refused run writes no `-e` value into its report, 2026-11-14

Record: T-1802.
Deployed: version 0.2.0-beta.16.

- The report of a run that podvm refused before it prepared the run held
  the argv of podvm in `argv`, with each `-e NAME=VALUE`. It now holds
  the command of the payload where the parse read it, and `[]` before
  that, and it names the image of the parse.

### Fixed: `--report` after the image is the payload's, 2026-11-14

Record: T-1801.
Deployed: version 0.2.0-beta.16.

- `run` read `--report PATH` anywhere before `--`, also among the
  arguments of the payload, and replaced PATH with the report: `podvm run
  IMG true --report important.txt` overwrote the file. Only the parser
  of `run` reads `--report` now, so each word after the image is the
  payload's, as the help says. A refusal after the flag still writes its
  report.

### Fixed: `ps` with a multibyte character in the command, 2026-11-14

Record: T-1800.
Deployed: version 0.2.0-beta.16.

- `ps` cut the COMMAND column at byte 17 and aborted (exit 134) when
  the cut fell inside a multibyte character; the listing stayed broken
  until the record was removed. It now cuts between characters.

### Changed: podcrates v0.43.0, 2026-11-14

Record: PodUtils/podcrates#149, PodUtils/podvm#331, #335, #337.
Deployed: version 0.2.0-beta.16.

- podvm takes the crates of podcrates at `v0.43.0`. It carries the
  completion of two layers of `pod-rootfs` (podcrates@T-567), and the
  text fixes podcrates@T-568 to podcrates@T-570: an ABI reason with no
  verdict word, the `noexec` remedy only on a `noexec` mount, and the
  legs of a refusal joined with `; `.
- `probe` prints the refusal of the machine and supervise tiers once,
  with no second `refused:` before it, and `system abi` wraps a refusal
  at 76 columns.

## 0.2.0-beta.15 (2026-11-14)

### Fixed: `system df` counts each byte of the store, 2026-11-14

Record: T-1787, PodUtils/podvm#329.
Deployed: version 0.2.0-beta.15.

- `system df` prints the bytes of the container trees, of the spare
  trees and of the extractions that no image names, and counts the last
  in what `image prune` frees; `image prune` removes them.

### Fixed: two lines of the interposer about identity, 2026-11-14

Record: T-1784, T-1785, PodUtils/podvm#333, #332.
Deployed: version 0.2.0-beta.15.

- A refused `setuid` or `setgid` names the uid that the payload keeps,
  as the kernel answers it; before, it said uid 0 on a host where the
  payload ran as another id.
- The notice of `--user` that a refused identity call was faked comes
  once in a run, not once in each process of the payload.

### Fixed: a usage error goes to stderr, 2026-11-14

Record: T-1783, PodUtils/podvm#334.
Deployed: version 0.2.0-beta.15.

- `save`, `import`, `start`, `logs`, `stop`, `kill`, `restart`, `wait`
  and `rm` print a usage error to stderr, so `podvm save > image.tar`
  with no image no longer writes the usage into the file. `--help`
  stays on stdout.

### Fixed: the stdin spool of `load`, 2026-11-14

Record: T-1782, PodUtils/podvm#336.
Deployed: version 0.2.0-beta.15.

- `podvm load` from stdin spools into the store's own staging area, not
  to a predictable name of `$TMPDIR`. A link planted there could make
  podvm overwrite another file, the spool was readable by other
  accounts, and a missing or small `$TMPDIR` refused the load.

### Changed: podcrates v0.42.0, 2026-11-14

Record: PodUtils/podcrates#145.
Deployed: version 0.2.0-beta.15.

- podvm takes the crates of podcrates at `v0.42.0`, which carries the
  overlay root of `pod-enter` (podcrates@T-486) and the published schema
  of the report of `pod-hostprobe` (podcrates@T-107); podvm builds and
  tests with no change of code.

### Changed: a spare tree of each image, 2026-11-14

Record: T-1781.
Deployed: version 0.2.0-beta.15.

- After a run, podvm fills the next tree of the same image in the
  background, and the next run takes it with one rename; the tree of a
  `--rm` run is removed after podvm exits. A repeated `run --rm
  golang true` takes 181 ms in place of 8.5 s on the cloud host.
  `PODVM_SPARE_TREE=0` turns it off.
- `rmi` and `image prune` remove the extracted root of an image that no
  tag names; before, it stayed on disk.

### Changed: podcrates v0.41.0, 2026-11-14

Record: PodUtils/podcrates#143.
Deployed: version 0.2.0-beta.15.

- podvm takes the crates of podcrates at `v0.41.0` (the termios mode of
  `pod-term`, relays of `pod-link`); podvm builds and tests with no
  change of code.

## 0.2.0-beta.14 (2026-11-13)

### Added: a container engine in a guest of the machine tier, 2026-11-13

Record: T-1780, PodUtils/podrunner#92.
Deployed: version 0.2.0-beta.14.

- `run --podvm-tier=machine --podvm-engine` loads the modules of a
  container engine in the guest: the bridge, `veth`, nf_tables and the
  modules of `iptables`, and overlayfs, out of the pinned modloop. Docker
  27.5.1 runs there with overlay2, its bridge networks with their DNS,
  and its port mappings, with no NIC in the guest.
- Each guest mounts cgroup2 at `/sys/fs/cgroup`, and a guest with no NIC
  has `lo` up.

## 0.2.0-beta.13 (2026-11-13)

### Fixed: the channel of the incus tier needs no proxy device, 2026-11-13

Record: T-1779, PodUtils/podrunner#90.
Deployed: version 0.2.0-beta.13.

- `--podvm-channel` on the incus tier mounts the host socket into the
  instance, and podvm's init relays `127.0.0.1:PORT` to it. The `proxy`
  device of beta.12 did not start on the packaged incus 6.0.0 of Ubuntu
  24.04 on kernel 7.0. The caller gives the socket file a mode that the
  root of the instance can use (T-1779 has the detail).

### Changed: `run` takes the probe from the cache, 2026-11-13

Record: T-1746, PodUtils/podcrates#124 (ask V-2 of podswarm).
Deployed: version 0.2.0-beta.13.

- `run` and `create` take the findings of the probe from
  `$PODVM_STORE/probe.json` where its key matches the confinement and
  the same podvm build wrote it, and probe again where it does not. A
  warm cache saves about 80 ms of each run on the cloud host.
  `PODVM_DEBUG=1` prints whether the probe came from the cache.
- `probe --json` holds the key `hostprobe`: the findings and the
  selection in the versioned object of `pod-hostprobe`.

### Changed: podcrates v0.40.0, 2026-11-13

Record: PodUtils/podcrates#140.
Deployed: version 0.2.0-beta.13.

- podvm takes the crates of podcrates at `v0.40.0`. The release adds
  carriers of `pod-link` and fields of `pod-job` that podvm does not use
  yet; podvm builds and tests with no change of code.

## 0.2.0-beta.12 (2026-11-13)

### Added: no NIC and a host channel on the incus tier, 2026-11-13

Record: T-1779, PodUtils/podrunner#88.
Deployed: version 0.2.0-beta.12.

- `--podvm-net none` and `--podvm-channel HOST_SOCKET:127.0.0.1:PORT`
  serve the incus tier (`run`, `run -d`, `create`): the instance has no
  NIC, and each connection to the port in the instance reaches the host
  socket through a proxy device. podvm's init of the instance brings
  `lo` up.

### Added: a sealed run of the machine tier, 2026-11-13

Record: T-1751, PodUtils/podcrates#124 (ask V-7 of podswarm).
Deployed: version 0.2.0-beta.12.

- `run --podvm-tier=machine --podvm-sealed IMAGE < bundle.tar` takes the
  command, the environment, the working directory and the files of the
  run from a tar bundle on stdin (`.podvm-run.json` names the run). The
  bundle reaches the guest through the channel only: no host file, no
  argv and no environment of a host process holds a value of the run.
  The guest has no NIC. The guest's memory is locked where
  `RLIMIT_MEMLOCK` allows it.

## 0.2.0-beta.11 (2026-11-13)

### Fixed: a loopback proxy of a guest with no NIC, 2026-11-13

Record: T-1778.
Deployed: version 0.2.0-beta.11.

- With `--podvm-net none`, the machine tier keeps a proxy variable on
  `127.0.0.1` as it is, so the payload reaches `--podvm-channel` through
  it. Before, podvm wrote the gateway 10.0.2.2, which a guest with no NIC
  does not have (PodUtils/podrunner#87).

### Fixed: the devices of the userland rung, 2026-11-13

Record: T-1774.
Deployed: version 0.2.0-beta.11.

- On the userland rung under a user namespace, `/dev/urandom`,
  `/dev/random`, `/dev/zero` and `/dev/null` are the host's devices, not
  the regular files of 1 MiB that the completion writes where mknod(2)
  is refused. busybox `head -c 2000000 /dev/urandom` gives 2000000 bytes.
- A static program on the native-static rung keeps the files of the tree
  for these paths: that rung serves directory volumes only.

## 0.2.0-beta.10 (2026-11-13)

### Changed: podcrates v0.39.0, 2026-11-13

Record: PodUtils/podcrates#137.
Deployed: version 0.2.0-beta.10.

- podvm takes the crates of podcrates at `v0.39.0`. The channel of a guest
  (`--podvm-channel`) runs on its `pod-link`; a guest still shows `lo`
  only and reaches the host socket.

### Fixed: the help of the channel, and the directory of its socket, 2026-11-13

Record: T-1751.
Deployed: version 0.2.0-beta.10.

- `run --help` and `podvm man` list `--podvm-net` and `--podvm-channel`.
- The socket of the channel is in a directory of mode 0700, new for each
  run: no other user of the host can connect to it before podvm.

### Added: stdin for an incus instance that stays, 2026-11-13

Record: T-1777, PodUtils/podrunner#85.
Deployed: version 0.2.0-beta.10.

- `run -d -i --name NAME --podvm-tier=incus` gives the piped stdin to the
  command of the instance: a file of root, mode 0600, that goes once the
  command holds it. It is never in argv or the environment.

## 0.2.0-beta.9 (2026-11-13)

### Fixed: `tty` on the namespace rung, the knob flags of `lab`, the owners in a guest, 2026-11-13

Record: T-1760, T-1770, T-1776, PodUtils/podcrates#136, PodUtils/podrunner#81.
Deployed: version 0.2.0-beta.9.

- podvm takes the crates of podcrates at `v0.38.0`. The namespace rung
  binds `/dev/pts`, and each rootfs has a `dev/pts`: `tty` in a `run -t`
  names its pty.
- `podvm lab scenarios` prints lines that `lab plan` takes, and a bad
  value of a knob names its range or its words.
- In a guest of the machine tier, each file of the image has the owner and
  the group that the image gives it, not root's: a non-root user of the
  image can run its programs.

### Added: a guest with no NIC and one channel to a host socket, 2026-11-13

Record: T-1751, PodUtils/podrunner#83.
Deployed: version 0.2.0-beta.9.

- `run --podvm-tier=machine --podvm-net none` boots a guest with no
  network card: `ip link` shows `lo` only.
- `--podvm-channel HOST_SOCKET:127.0.0.1:PORT` carries each TCP
  connection to the port in the guest to the Unix socket of the host, over
  one `virtio-serial` port.

## 0.2.0-beta.8 (2026-11-13)

### Fixed: /proc on the namespace rung, `exec` in the run's mounts, `-w`, 2026-11-13

Record: T-1758, T-1765, T-1772, T-1773, T-1775, PodUtils/podcrates#134.
Deployed: version 0.2.0-beta.8.

- podvm takes the crates of podcrates at `v0.37.0`. The namespace rung
  mounts /proc: `go version` and `/proc/self/status` work there.
- `exec` in a running container of the namespace rung joins the payload's
  mount namespace: it sees the run's `/tmp` and `/proc`, and `cp` to or
  from such a container goes through the same mounts.
- `run -w DIR` makes a directory that the image lacks, as docker does.
- On the userland rung, a step of the completion (`openssl rehash`) is
  skipped with a note, not failed on each run.

### Fixed: volumes, the image's users and hosts, and environments of programs, 2026-11-13

Record: T-1761, T-1753, T-1756, T-1765.
Deployed: version 0.2.0-beta.8.

- `run -v HOST:GUEST`, `:ro`, `--tmpfs` and `--read-only` work on the
  default rung of a root user. Before, each exited 125 with a message that
  named the chroot rung.
- On the userland rung, `getpwnam`, `getpwuid`, `getgr*`, `getgrouplist`,
  `gethostbyname*` and `getaddrinfo` read the image's `/etc/passwd`,
  `/etc/group` and `/etc/hosts`. Before, `id` named the host's users, and
  `--add-host` did not resolve.
- A program that runs a child with an environment of its own (the
  triggers of apk, `env -i`) keeps the path table of the userland rung.
  `apk add` works there.
- `-e NAME` takes the caller's value of NAME, as docker. `exec` takes the
  environment that the container started with, then its own `-e`.

### Fixed: terminals, /dev/shm, the loader under confine, and the rung of probe, 2026-11-13

Record: T-1760, T-1759, T-1764, T-1766.
Deployed: version 0.2.0-beta.8.

- `run -t` gives the payload a pty, also where podvm has no terminal, and
  makes the caller's terminal raw for the run.
- Each rootfs has a `/dev/shm` (mode 1777): python's `multiprocessing`
  works on both rungs.
- `--podvm-confine` lets the dynamic loader read `/etc/ld.so.cache`.
- `probe` names the rung that `run` enters: `userland` where chroot is
  denied. `probe --strict` gates on it.

### Fixed: speed and noise, 2026-11-13

Record: T-1762, T-1763, T-1767, T-1768, T-1769.
Deployed: version 0.2.0-beta.8.

- The verdicts of the HTTPS probe of the source fixup are cached in the
  store. A run of ubuntu takes about 1.4 s, not 3.6 s.
- A step of the completion prints its output only where it fails. A quiet
  python run printed 108 lines of `openssl rehash`.
- `extract` no longer claims a chown EINVAL that did not happen; `pull -q`
  prints nothing on stderr; `restart` prints the name once.
- `cp -r` keeps hard links (busybox's `/bin` was 480 MiB, now 1.5 MiB).
- An unknown verb or flag prints a short refusal and the help command;
  `profile list` aligns its columns; a closed pipe ends podvm quietly.

### Fixed: `-u` with an ENTRYPOINT script, and the path calls of common tools on the userland rung, 2026-11-13

Record: T-1757, T-1754, T-1755.
Deployed: version 0.2.0-beta.8.

- `run -u USER` reaches a payload whose first program is a `#!` script
  (the ENTRYPOINT of the node image). Where `-u` cannot reach the payload
  (a static program), the run refuses with exit 125; before, it ran as
  the image's user.
- On the userland rung the interposer maps the paths of `scandir64`,
  `lutimes`, `futimesat`, `lchmod`, `mkfifo`, `mkfifoat`, `mknodat`,
  `pathconf`, `statfs64`, `statvfs64`, `truncate64`, `inotify_add_watch`,
  `execl`, `execlp` and `execle`. `apt-get install` in ubuntu works, and
  node reads the directories of the image, not the host's.

### Changed: podcrates v0.36.0, 2026-11-13

Record: PodUtils/podcrates#129.
Deployed: version 0.2.0-beta.8.

- podvm takes the crates of podcrates at `v0.36.0`. No behaviour of podvm
  changes.

### Added: the incus tier by configuration, `logs -f` and `inspect`, 2026-11-13

Record: T-1722.
Deployed: version 0.2.0-beta.8.

- A line `tier = incus` in `$store/config` makes `run` and `create` take
  the incus tier with no flag where an incusd answers, and `system info`
  names it as `.EnteredRung`. `exec`, `start`, `stop`, `rm`, `logs` and
  `inspect` act on an instance of podvm in incus by its name.
- `logs -f` follows the log of an incus instance, and `inspect` gives its
  state as JSON or through `--format`.

### Added: the crate podvm-api, a typed call for `run`, 2026-11-13

Record: T-1745, PodUtils/podcrates#124 (V-1).
Deployed: version 0.2.0-beta.8.

- A program that runs podvm can link `podvm-api` (by the git tag of this
  repository): a typed `Run` request starts the podvm binary of the same
  version and gives back the record of `--report`. The values of the
  environment go through a private env file, never through argv.

### Added: the JSON Schema of `run --report`, 2026-11-13

Record: T-1752, PodUtils/podcrates#124 (V-8).
Deployed: version 0.2.0-beta.8.

- Each release publishes `podvm-run-report.v1.schema.json`, the JSON
  Schema of the record of `run --report` at layout version 1. The field
  `schema` of each record names its version; a reader refuses a version
  that it does not know.

### Changed: podcrates v0.35.0, 2026-11-13

Record: PodUtils/podcrates#127.
Deployed: version 0.2.0-beta.8.

- podvm takes the crates of podcrates at `v0.35.0`. `pod-oci` sends no
  login to a registry over plain HTTP. No other behaviour of podvm
  changes.

### Fixed: a foreground payload ends when its podvm is killed, 2026-11-13

Record: T-1748, PodUtils/podcrates#124 (V-4).
Deployed: version 0.2.0-beta.8.

- When the `podvm` of a foreground `run` dies by SIGKILL, its payload now
  gets SIGKILL too, as the payload of `run -d` does with its launcher.
  Before, the payload ran on with no supervisor.

### Fixed: the open flags of the interposer on aarch64, 2026-11-13

Record: T-1744.
Deployed: version 0.2.0-beta.8.

- On aarch64 the interposer read the x86_64 values of `O_NOFOLLOW`,
  `O_DIRECTORY`, `O_DIRECT` and `O_LARGEFILE`. An `O_NOFOLLOW` open of a
  link in the rootfs followed the link there. Each flag now has the value
  of the target.

### Added: `podvm lab scenarios` and `podvm lab plan`, 2026-11-13

Record: T-1662 (partial), PodUtils/podcrates#103.
Deployed: version 0.2.0-beta.8.

- `podvm lab scenarios` lists the 27 offline network labs of sand-net,
  and `podvm lab plan SCENARIO` (or the knob flags `--stack`, `--nat`,
  `--policy` and the rest) prints the steps that build and remove the lab
  in a guest and the verdict that each probe must give. A bad knob exits
  125 by name. `lab up`, `down`, `check`, `try` and `matrix` refuse until
  the guest parts of `pod-netlab` exist.

## 0.2.0-beta.7 (2026-11-13)

### Fixed: GNU tar with an absolute `-C` where chroot is denied, 2026-11-13

Record: T-1743, PodUtils/podcrates#102, PodUtils/podrunner#70.
Deployed: version 0.2.0-beta.7.

- The interposer maps the paths of the fortified opens of glibc
  (`__open_2`, `__open64_2`, `__openat_2`, `__openat64_2`). Before, a
  program built with `_FORTIFY_SOURCE` that opened a path with flags known
  only at run time opened it on the host. GNU tar of Ubuntu 24.04 does so
  for the directory of `-C`: `tar -xf x.tar -C /abs/dir` failed, or wrote
  the members into a host directory of that name.

### Changed: podcrates v0.34.0, 2026-11-13

Record: PodUtils/podcrates#103, PodUtils/podcrates#104.
Deployed: version 0.2.0-beta.7.

- podvm takes the crates of podcrates at `v0.34.0` (through `v0.33.0`).
  No behaviour of podvm changes. The breaking changes of the two tags
  (`pod-session`, `pod-netstack`) touch no crate that podvm uses.

## 0.2.0-beta.6 (2026-11-12)

### Changed: the relay of podvm-ssh is pod-relay, 2026-11-12

Record: T-1678, PodUtils/podcrates#93.
Deployed: version 0.2.0-beta.6.

- podvm takes podcrates `v0.32.0`. The relay node and operator of
  podvm-ssh run over `pod-relay`'s blocking facade; the wire stays
  `reverse-v1`. A token under 8 characters, or a name that starts with
  `-` or `.`, now exits 125; a wrong node token ends the node with 125;
  the lines that the node and the operator print change.

### Added: the interposer on aarch64, 2026-11-12

Record: T-1721, PodUtils/podrunner#52.
Deployed: version 0.2.0-beta.6.

- `podvm` for aarch64 embeds aarch64 interposer objects (glibc and musl),
  so the userland rung runs arm64 payloads where chroot is denied.
  Experiment 356 exits 0 on a hosted arm64 runner. The native-static rung
  stays x86_64 only.

### Fixed: podcrates v0.31.0, 2026-11-12

Record: PodUtils/podcrates#90, T-1741, T-1742.
Deployed: version 0.2.0-beta.6.

- podvm takes the crates of podcrates at `v0.31.0`. `extract` and `run` no
  longer refuse a correct plain tar layer whose end padding is past the last
  read (issue 281), and the loader family finds the glibc of a Debian image
  on arm64 (issue 282).

### Changed: a volume of the incus tier, 2026-11-12

Record: T-1722.
Deployed: version 0.2.0-beta.6.

- `run --podvm-tier=incus -v HOST:GUEST[:ro]` maps the host directory into
  the instance as a disk device, so a write lands on the host.
- The incus image of an OCI image carries podvm, so a run pushes no binary
  into the instance.
- `run -d` and `create` with `--podvm-tier=incus` keep the instance; `ps`,
  `start`, `stop`, `rm`, `logs` and `exec` with the tier act on it.

### Changed: a volume of the machine tier is a 9p mount, and -t a terminal, 2026-11-12

Record: T-1723.
Deployed: version 0.2.0-beta.6.

- `run -t --podvm-tier=machine` runs the command on a terminal of the
  guest with the size of the host terminal, and stdin goes there live.
- `run --podvm-tier=machine -v HOST:GUEST[:ro]` mounts the host directory
  in the guest with 9p, so a write in the guest lands on the host, and
  `:ro` refuses a write. podvm takes the 9p modules out of the pinned
  modloop of the guest kernel. A kernel of `PODVM_MACHINE_KERNEL` keeps the
  copy of before.
- The guest keeps `-M pc,acpi=off`: under KVM the pinned kernel boots it in
  561 ms against 1 808 ms for `-M microvm` (experiment 440).

### Added: the runsc tier, 2026-11-12

Record: T-1729.
Deployed: version 0.2.0-beta.6.

- `run --podvm-tier=runsc` runs the image under gVisor's `runsc`, rootless
  with platform systrap, where the host grants user namespaces. Each `-v`
  is a bind mount, so a write lands on the host. Where the host has no
  `runsc` or denies user namespaces, the tier refuses by name with exit
  125. Experiment 436 is the proof.

### Changed: podcrates v0.30.0, 2026-11-12

Record: PodUtils/podcrates#89.
Deployed: version 0.2.0-beta.6.

- podvm takes the crates of podcrates at `v0.30.0`. No behaviour of podvm
  changes.

### Changed: podcrates v0.29.0, 2026-11-12

Record: PodUtils/podcrates#87.
Deployed: version 0.2.0-beta.6.

- podvm takes the crates of podcrates at `v0.29.0`. No behaviour of podvm
  changes. `run --help` names each family of the userland rung that takes
  `--podvm-confine`.

### Changed: podcrates v0.28.0, 2026-11-12

Record: T-1641, T-1661, PodUtils/podcrates#86.
Deployed: version 0.2.0-beta.6.

- podvm takes the crates of podcrates at `v0.28.0`. `pod-guest` writes
  the provisioned image of `podvm windows setup` with `qemu-img convert`
  (COORD-056): `qemu-img commit` took no output file.
- The pins of workerd and wasmtime are facts of `pod-services` now
  (`cloudflare-workerd-npm`, `wasmtime-release`); podvm keeps no copy.
  No host of another party waits for `pod-services`.
- `pod-confine` refuses a TCP list on a target with `socketcall(2)` (i686,
  powerpc64le) by name.

### Added: a dynamic program on the native-static rung, 2026-11-12

Record: T-1731.
Deployed: version 0.2.0-beta.6.

- The native-static rung and `--podvm-tier=syscall` run a dynamic
  program of the image: podvm's loader maps the image's interpreter
  beside it, and each library resolves in the image. A raw system call
  of the program (Go with cgo, liburing) also reads the image's files.

### Changed: podcrates v0.27.0, 2026-11-12

Record: T-1658, PodUtils/podcrates#85.
Deployed: version 0.2.0-beta.6.

- podvm takes the crates of podcrates at `v0.27.0`. On the namespace
  rung, the confine layer now covers the tmpfs at `/tmp`: a profile that
  asks to write `/tmp` (`errand`) writes it. The layer is complete on each
  rung, and T-1658 is done.
- `mcr.microsoft.com` (the image of `playwright-chromium`) is in
  `pod-services`.

### Added: the profiles workerd-test and wasmtime-wasi, 2026-11-12

Record: T-1661.
Deployed: version 0.2.0-beta.6.

- `podvm run --profile wasmtime-wasi -- MODULE` runs `wasmtime run
  --dir=/workspace` of a WASI module: a pinned wasmtime 50.0.1, checked
  by SHA-256 and kept in the store. podvm fetches the release with `gh
  release download` first, and takes the public URL where that call
  fails (T-1667).
- `podvm run --profile workerd-test` runs `workerd test` of
  `/workspace/worker.js`: a pinned workerd (the npm package
  1.20261029.1, checked by SHA-256 and kept in the store), a config with
  no outbound service, and the confine layer with no TCP connect.
- `net.ports = []` in a profile holds each TCP connect of the confine
  layer; with no `net.ports`, TCP stays free.
- A profile that names its image runs with no command.

### Fixed: Chromium's child processes on the loader family, 2026-11-12

Record: T-1739.
Deployed: version 0.2.0-beta.6.

- A child process that closed the interposer's memo descriptor read the
  loader's path from `/proc/self/exe`, and Chromium's children stopped
  with SIGTRAP. The interposer now gives the program's path also with no
  memo descriptor. The profile `playwright-chromium` runs Chromium's
  default mode, with child processes, and no longer `--single-process`.

### Added: the confine layer on the dispatcher rungs, 2026-11-12

Record: T-1658.
Deployed: version 0.2.0-beta.6.

- `--podvm-confine` runs on the native-static rung, the syscall tier and
  the emulate tier. podvm gives the host path of its own dispatcher, and
  of the host qemu, read and execute. Before this change, these rungs
  refused the layer by name. Experiment 414 clause 4 shows it.

## 0.2.0-beta.5 (2026-11-12)

### Changed: podcrates v0.26.0, 2026-11-12

Record: PodUtils/podcrates#77.
Deployed: version 0.2.0-beta.5.

- podvm takes the crates of podcrates at `v0.26.0`. No behaviour of podvm
  changes.

### Added: headless Chromium of Playwright, 2026-11-12

Record: T-1694, T-1738, T-1739.
Deployed: version 0.2.0-beta.5.

- `podvm run --profile playwright-chromium -- --dump-dom file:///workspace/page.html`
  runs Playwright's headless Chromium under the confine layer where
  chroot is denied, and `--screenshot=/workspace/s.png` writes a PNG.
  `--no-sandbox` and `--single-process` are set; Chromium under podvm is
  no boundary against a hostile page.
- Fixed: the interposer allocated the buffers that a caller frees with
  libc's `malloc`, so a program with its own allocator (Chromium) aborted
  in `free`.
- A profile takes `fs.exec`: paths that the confine layer gives read and
  execute.

### Added: a JSON report of each run, and image labels, 2026-11-11

Record: T-1695.
Deployed: version 0.2.0-beta.5.

- `run --report PATH` writes one JSON document of the run to PATH, also
  when podvm refuses: the rung, the exit code or the signal, the times,
  the CPU time, the peak resident set, the limits and the labels.
- `images --filter label=KEY[=VALUE]` matches the labels of the image's
  OCI config.

### Added: labels on container records, 2026-11-11

Record: T-1695.
Deployed: version 0.2.0-beta.5.

- `run --label KEY=VALUE` and `create --label` are kept in the record:
  `ps --filter label=KEY[=VALUE]` finds the container, and `inspect
  --format '{{.Labels}}'` prints them. Before, the flag did nothing.

### Added: the confine layer on the loader family, 2026-11-11

Record: T-1658; issue 170.
Deployed: version 0.2.0-beta.5.

- Where chroot is denied, a dynamic program of the image (the loader
  family of the userland rung) runs under `--podvm-confine` too: each
  guest path becomes its host path, so a `-v` volume can be granted.

### Added: the profile errand, 2026-11-11

Record: T-1658; issue 170.
Deployed: version 0.2.0-beta.5.

- `podvm run --profile errand IMAGE CMD` confines CMD with the policy of
  errand's bailey backend: the system directories, the ld.so files, the
  CA stores and a few files of `/etc` read, `/tmp` and two devices
  written, each other path denied. A SPEC path written `?/P` is optional.

### Added: the confine layer for run -d and exec, 2026-11-11

Record: T-1658; issue 170.
Deployed: version 0.2.0-beta.5.

- The container record keeps the SPEC of `--podvm-confine`, so a
  detached payload and each `exec` into its container run under the same
  layer.

### Changed: podcrates v0.25.0, 2026-11-11

Record: T-1658; PodUtils/podcrates#76.
Deployed: version 0.2.0-beta.5.

- The confine layer closes the Landlock scopes (signals, abstract Unix
  sockets), MPTCP under a port list and io_uring, and a confined root
  payload keeps docker's default capabilities only.

## 0.2.0-beta.4 (2026-11-11)

### Added: the confine layer, 2026-11-11

Record: T-1658; issue 170.
Deployed: version 0.2.0-beta.4.

- `run --podvm-confine='read=/etc/passwd;write=/out;connect=443'` (or a
  profile with `confine = true`) confines the payload with Landlock, a
  seccomp deny filter and no_new_privs on a rung with a chroot. Each path
  that no rule names is denied. Each case with no mechanism (another
  rung, `run -d`, no Landlock) refuses by name; a payload never runs
  without the layer that it asked for.

### Fixed: the profile lambda-al2023 runs, 2026-11-11

Record: T-1659; issue 172.
Deployed: version 0.2.0-beta.4.

- The layers of `public.ecr.aws/lambda/provided:al2023` apply, and the
  profile clears the image's entrypoint (a new key `fs.entrypoint`), so
  `podvm run --profile lambda-al2023 -- CMD` runs CMD as user 993 on a
  read-only root.

### Changed: podcrates v0.24.0, 2026-11-11

Record: T-1679; issue 263.
Deployed: version 0.2.0-beta.4.

- podvm takes the crates of podcrates at `v0.24.0`. `pod-services` lists
  each host that podvm names, and the sums of the NIC modules of the
  guest; podvm keeps no list of its own. A layer whose root entry has an
  empty name applies (`pod-extract`).

### Added: a payload that ignores the proxy variables reaches the broker, 2026-11-11

Record: T-1665; issue 184.
Deployed: version 0.2.0-beta.4.

- With `--network broker` on the syscall tier, each exact name of
  `--allow` is in the container's `/etc/hosts` with a fake address
  `198.18.0.N`. A `connect` to it becomes a tunnel of the broker, with the
  credential of the run, so a program that reads no proxy variable reaches
  the allowed host, and the broker's policy still applies.

### Changed: the SSH archive is packaged by `podvm-package-ssh`, 2026-11-11

Record: T-1737.
Deployed: version 0.2.0-beta.4.

- The release archive of the SSH helpers comes from a Rust binary of
  `podvm-release` in place of a shell script. The archive is
  byte-identical, with the same names, notices and checks.

### Added: provider shapes as profiles, 2026-11-11

Record: T-1659; issue 172.
Deployed: version 0.2.0-beta.4.

- Six built-in profiles put a tool in the shape of its production host:
  `lambda-al2023`, `vercel-sandbox`, `cloudflare-sandbox`, `busybox-bare`,
  `distroless-static` and `node-shell`. A profile names its image
  (`podvm run --profile busybox-bare -- sh`), its user and its variables,
  and lists what it leaves out. `needs` refuses an image that lacks a
  program. `--` ends podvm's flags.
- A static program of a volume runs on the native-static rung.

### Added: the egress broker, 2026-11-11

Record: T-1665; issue 184.
Deployed: version 0.2.0-beta.4.

- `run --network broker --ports P --allow HOST` holds the payload to an
  egress broker of the run (`pod-broker`), chained to the host's proxy:
  407 without the run's credential, 403 for a port, a host or an address
  off the lists, 200 through it. The syscall tier and the machine tier
  hold the payload to it; each other rung refuses the flag by name.

### Added: a loopback proxy reaches a guest of the machine tier, 2026-11-11

Record: T-1665; issue 184.
Deployed: version 0.2.0-beta.4.

- On the machine tier, a proxy variable of the payload that names the
  host's loopback (`127.0.0.1`, `localhost`, `::1`) names the gateway
  10.0.2.2 in the guest, with the scheme, the credentials and the port
  byte for byte. A proxy URL with no scheme or no port refuses the run by
  the name of the variable.

### Added: the scope group of the doctor, and the asset rule, 2026-11-11

Record: T-1667; issue 188.
Deployed: version 0.2.0-beta.4.

- `podvm doctor` checks each capability of the widened scope (the
  native-static rung by a run, the syscall tier, openat2, Landlock,
  user-mode networking, the emulate and incus tiers, the proxy, the space
  of the store, the assets) with ok, MISSING and a fix, or cannot be fixed
  on this host. `--strict` exits 1 on a MISSING.
- A kernel that `PODVM_MACHINE_KERNEL` names is recorded at its first use,
  and a change of it refuses. The fetch of the guest kernel checks the
  free space first.

### Added: the probe inside the payload, and compare, 2026-11-11

Record: T-1666; issue 186.
Deployed: version 0.2.0-beta.4.

- `podvm probe-inside [--podvm-tier T] [--profile P] -o FILE IMAGE` runs
  podvm's static probe as the payload and writes what it gets there:
  records `SECTION TARGET VERDICT DETAIL` for identity, escalation, escape
  surface, procfs, raw sockets, proxy, DNS and the network paths, with
  each secret-shaped value REDACTED. It needs no shell in the image.
- `podvm compare REPORT --reference REF [--expected FILE] [--strict]`
  compares two reports; `--strict` fails only on a difference in an
  invariant section that the expected-differences file does not explain.

### Fixed: a detached thread on the native-static rung, 2026-11-11

Record: T-1730.
Deployed: version 0.2.0-beta.4.

- A static payload whose thread ends detached (musl unmaps the thread's
  own stack) no longer dies with SIGSEGV on the native-static rung and
  the syscall tier.

### Added: the syscall tier, 2026-11-11

Record: T-1657; issue 169.
Deployed: version 0.2.0-beta.4.

- `run --podvm-tier=syscall` runs a static program on the native-static
  rung with the view of a syscall-interpreting tier: `uname -r` names the
  tier, `/tmp` is a directory of the run with a cap (`--tmpfs
  /tmp:size=`, 256 MiB by default), `/proc/self` names guest paths, and a
  `-v` volume writes through. It needs no ptrace, no qemu and no user
  namespace. It is a compatibility layer, not a boundary.

### Added: profiles, 2026-11-11

Record: T-1654; issue 166.
Deployed: version 0.2.0-beta.4.

- `podvm run --profile NAME [-s KEY=VALUE]` runs with a TOML recipe of run
  flags: built in (`default`, `workspace`, `readonly`, `machine`,
  `incus`) or under `$XDG_CONFIG_HOME/podvm/profiles`. `extends` merges a
  profile over its parent, and `-s` sets one key. An unknown key and a
  wrong type refuse, naming the key. `podvm profile list` and `podvm
  profile show NAME` print them.
- `--podvm-cpus N` gives a guest of the machine tier N vCPUs.

### Fixed: no terminal in a guest without -t, 2026-11-11

Record: T-1728.
Deployed: version 0.2.0-beta.4.

- On the machine tier, the command's stdout and stderr are pipes, as
  docker's are without `-t`. Before, they were the serial terminals, and
  `ls` wrote colour escapes into podvm's stdout.

### Changed: each container has its own rootfs, 2026-11-11

Record: T-1709; issue 234.
Deployed: version 0.2.0-beta.4.

- `run` and `create` copy the extracted image into the container's own
  tree, `<store>/trees/<id>/`, by `FICLONE` where the filesystem supports
  it, else by a kernel copy. A write in one container is not read by
  another container or by a later run, and `--add-host` values of two
  concurrent runs stay apart. `rm` and `--rm` remove the tree; `--rm`
  keeps the image's extracted tree. `--verbose` prints the cost of the
  copy.

### Added: the emulate tier, 2026-11-11

Record: T-1651; issue 94.
Deployed: version 0.2.0-beta.4.

- `run --podvm-tier=emulate` runs the payload under a static qemu-user of
  `PATH` on the native-static rung: each path stays in the image (a path
  absent from it is ENOENT), and an exec of the guest enters the emulator
  again. With `--platform`, an image of another architecture runs on it.
  qemu needs no patch and no `-L`.

### Changed: podcrates v0.21.0, and pod-incus for the incus tier, 2026-11-11

Record: T-1727; PodUtils/podcrates#63 and #65.
Deployed: version 0.2.0-beta.4.

- Each `pod-*` crate is at podcrates `v0.21.0`. The incus tier calls the
  REST API through `pod-incus`; podvm's own client is gone.
  Experiment 434 runs again against the rootless incusd.

### Fixed: absolute links of the image, and exec under :ro, 2026-11-11

Record: T-1725, T-1726; PodUtils/podrunner#61 and #62.
Deployed: version 0.2.0-beta.4.

- On the loader family, a path call resolves each link of the image in
  guest names: an absolute link such as `/usr/bin/python3 ->
  /usr/bin/python3.12` reads the file of the rootfs, not of the host.
- `podvm exec` into a container with a `:ro` volume or `--read-only`
  applies the read-only layer of its run; it wrote there before.

### Added: a native-static rung, 2026-11-11

Record: T-1652, T-1724; issue 109.
Deployed: version 0.2.0-beta.4.

- Where chroot is denied, a static x86_64 payload runs in a podvm process
  of its own: Syscall User Dispatch gives each of its system calls to
  podvm, which resolves each path in the image with
  `openat2(RESOLVE_IN_ROOT)` (crate `podvm-dispatch`). The golang image's
  `go version` and `go build` run on it. It was a refusal at 125 (T-1648),
  which stays where the kernel refuses the `prctl`; `--unsafe-host-paths`
  keeps the memfd family. `podvm probe --json` reports
  `measured_by.user_dispatch`.
- A static child of a dynamic program on the loader family (`go build`
  under `sh`) enters the native-static rung through podvm, where it wrote
  on the host's root before (T-1724).
- A volume (`-v HOST:GUEST`) serves a static payload on the native-static
  rung; `:ro` and `--read-only` are refused there by name (T-1724).

### Added: run on an incusd, 2026-11-11

Record: T-1718; issues 243, 251 and 253.
Deployed: version 0.2.0-beta.4.

- `run --podvm-tier=incus IMAGE CMD` runs the command in a disposable
  instance of an incusd that answers on `PODVM_INCUS_SOCKET` or on
  `INCUS_DIR`'s socket, with the image's owners from `.meta.jsonl`, and
  gives its stdout, stderr and exit code apart. Piped stdin, `-e` and `-w`
  reach the command. `create`, `exec`, `-v`, `--podvm-mem` and
  `--podvm-qemu-arg` are refused by name with the tier, and so is a run
  where no incusd answers ([incus](docs/incus.md), experiment 434).

## 0.2.0-beta.3 (2026-11-11)

### Changed: a binary embeds no interposer of another machine, 2026-11-11

Record: T-1721; PodUtils/podrunner#52.
Deployed: version 0.2.0-beta.3.

- `podvm-aarch64` embedded the two x86_64 interposer objects, so the
  userland rung declined each arm64 payload with a machine mismatch. A
  binary for another target now embeds none and says so; the aarch64 port
  of the interposer is T-1721. The smoke of each binary (`podvm-smoke`, in
  `nightly.yml` and `gate.yml`) takes `absent` off x86_64 and fails an
  embed of another machine.

### Fixed: the loader finds the image's library directories, 2026-11-11

Record: T-1719; issue 247.
Deployed: version 0.2.0-beta.3.

- On the userland rung the image's loader searches `/usr/local/lib`, each
  directory of the image's `/etc/ld.so.conf` or `ld-musl-ARCH.path`, and
  not the host's `ld.so.cache` (podcrates `v0.19.0`, `--inhibit-cache` for
  glibc 2.16 and later, also for each child).

### Added: a microVM from an OCI image, 2026-11-11

Record: T-1656 (partial), T-1682 (in progress); issue 168.
Deployed: version 0.2.0-beta.3.

- `run --podvm-tier=machine IMAGE CMD` boots a disposable guest from the
  image and exits with the command's code: under KVM where `/dev/kvm`
  opens, under TCG elsewhere (about 2.4 s for each boot under TCG on the
  cloud host). `PODVM_MACHINE_ACCEL=kvm` refuses by name without KVM.
  The guest kernel and its network modules are pinned and fetched into
  the store; the guest reaches the host's loopback at 10.0.2.2. `-v` is a
  copy into the guest, and the run says so. stderr comes back apart; piped
  stdin reaches the guest. About 0.6 s for each run under KVM on a hosted
  runner.
- `podvm machine ssh` prints the accelerator that it took.
- `.github/workflows/kvm.yml` runs the guest of experiment 390 on a hosted
  runner with `/dev/kvm`, dispatched by hand.

### Fixed: a relative program runs from `-w`, and SIGXFSZ has a reason, 2026-11-11

Record: T-1707, T-1706; issues 232 and 231.
Deployed: version 0.2.0-beta.3.

- `run -w /opt/x ./bin/prog` runs `/opt/x/bin/prog`, as docker does, on
  each rung; `argv[0]` stays `./bin/prog`. On the userland rung the
  interposer and `/proc/self/exe` take the same name.
- A foreground payload that dies on SIGXFSZ (exit 153) gets a line that
  names its soft `RLIMIT_FSIZE`; for a .NET payload, a second line names
  `DOTNET_EnableWriteXorExecute=0`.
- The official `actions/runner` v2.338.2 runs on the userland rung with
  no `--unsafe-host-paths`: `--version`, `config.sh --help`, and `run.sh`
  up to the long poll of a loopback stand-in of the service.
- An empty path reaches the kernel without a line of the interposer.

### Fixed: children that libc starts on the userland rung, 2026-11-11

Record: T-1703, T-1710; issue 235.
Deployed: version 0.2.0-beta.3.

- On the userland loader family, a child that the payload starts through
  `system()`, `popen()`, `fexecve()` or `execveat()` with flags enters
  through the image's loader, as an `execve` child does. Before, libc
  started these past the interposer, and the kernel read the loader of
  the host.
- A child ELF of another machine fails its exec with `ENOEXEC` and a
  line that names it, not a run through the host.
- A Unix socket path in `bind`, `connect`, `sendto` and `sendmsg` takes
  the path table (T-1710, issue 235): a payload's socket is inside the
  rootfs, and `-v HOSTDIR:/run/ctl` puts a host socket at a guest path.
  `getsockname` and the other answers give the guest name.

### Fixed: `wait` of a payload that ends at once, 2026-11-11

Record: T-1720; PodUtils/podrunner#49.
Deployed: version 0.2.0-beta.3.

- `wait` reads the record again, for up to 10 s, where the launcher went
  before the record had the exit code, so it no longer answers "it is Up"
  for a payload that ended.

### Added: `--read-only`, `:ro` volumes and `--tmpfs`, 2026-11-11

Record: T-1655, T-1653; issue 130.
Deployed: version 0.2.0-beta.3.

- On the userland loader family, `run --read-only` and a `-v
  HOST:GUEST:ro` volume make a write under the read-only guest path fail
  with `EROFS`, through the interposer; `/dev` and each writable volume
  stay writable. A raw system call passes the layer. Each other entry
  refuses both by name.
- `run --tmpfs PATH[:OPTIONS]` gives a foreground run an empty writable
  directory at PATH, removed at its end. It is not a mount: `size=` is
  not enforced. A detached run refuses it by name.

### Added: `--timeout`, `--ulimit` and `--security-opt no-new-privileges`, 2026-11-11

Record: T-1655 (partial); PodUtils/podcrates#58.
Deployed: version 0.2.0-beta.3.

- podvm takes the 11 crates at podcrates `v0.17.0`. `run --ulimit
  NAME=SOFT[:HARD]` sets a resource limit of the payload, and
  `--security-opt no-new-privileges` sets `PR_SET_NO_NEW_PRIVS` in it, on
  each rung, for a foreground and a detached run. Each other
  `--security-opt` is refused by name. `--cap-drop ALL` sets the same
  bit; a named capability and `--cap-add` are refused.
- `run --timeout SECONDS` (podman's spelling) kills the payload and its
  tree with SIGKILL at the bound, in a detached run and in a foreground
  run; `.End.Reason` reads `wall`.

### Fixed: the tree of a payload, 2026-11-11

Record: T-1708; issue 233; call C15.
Deployed: version 0.2.0-beta.3.

- `stop`, `kill`, `rm -f` and the end of a foreground `run` end each
  process of the payload's tree, also a grandchild that called `setsid`.
  `inspect` gives the end of the last run (`.End.Reason`, `.End.RunMs`,
  `.End.UserMs`, `.End.SystemMs`, `.End.MaxRssKiB`, `.End.Residual`).
  `rm -f` exits 125 and keeps the record where processes stayed after
  SIGKILL.
- A foreground `run` that got SIGTERM ended with 143 and did not forward
  the signal to the payload. It forwards it now.

### Changed: podcrates v0.16.0, 2026-11-11

Record: T-1708 (partial), T-1715; PodUtils/podcrates#57.
Deployed: version 0.2.0-beta.3.

- podvm takes the 11 crates at `v0.16.0`. The launcher of a detached run
  is the subreaper of the payload's tree and kills each process of the
  tree at the end of the payload, also a grandchild that left the process
  group. The container table and each log are 0600, and each container
  directory is 0700.

### Fixed: the paths that the loader gives, 2026-11-11

Record: T-1705; issue 230.
Deployed: version 0.2.0-beta.3.

- On the userland rung, a path that the loader gives (`dladdr`, the link
  map, `/proc/self/maps`) is a host path under the rootfs, and the
  interposer added the rootfs prefix to it a second time, so an open of it
  failed with `ENOENT` (CoreCLR of the official runner exited 137). A path
  under the host side of the table now passes unchanged.

### Fixed: realpath of the exe on the userland rung, 2026-11-11

Record: T-1704; issue 229.
Deployed: version 0.2.0-beta.3.

- On the userland rung, `realpath` and `canonicalize_file_name` of
  `/proc/self/exe` gave the image's loader, while `readlink` gave the
  program; the .NET apphost of the official runner exited 154. Both now
  give the program. `/proc/PID/exe` with the process's own pid is the same
  link, so GNU `realpath /proc/self/exe` prints the program too.
- A program built with `_FORTIFY_SOURCE=2` called `__realpath_chk`,
  `__readlink_chk`, `__readlinkat_chk` and `__getcwd_chk` past the
  interposer and read host paths. The interposer exports the four, with
  glibc's length check.

### Breaking and fixed: the entered rung, 2026-11-11

Record: T-1712, T-1713, call C14 of `docs/decisions.md`; issues 237 and
238.
Deployed: version 0.2.0-beta.3.

- `--podvm-tier` of `run`, `create` and `exec` takes `machine` only.
  `--podvm-tier=chroot` had no effect: it ran the ladder, and on a
  chroot-denied host it entered the userland rung with exit 0. It is a
  flag error at 125 now, and the message names the value and
  `.EnteredRung`.
- `system info --format '{{.EnteredRung}}'` reads `userland` wherever
  chroot(2) is denied, whatever rung the probe selects. It read `chroot`
  where the probe selected `supervise`, and `namespace` where it selected
  `namespace`, while `run` entered the userland rung.

### Changed, 2026-11-11

Record: T-1716; PodUtils/podcrates#52 and #54.
Deployed: version 0.2.0-beta.3.

- podvm takes the 11 shared crates of `PodUtils/podcrates` at tag
  `v0.15.0`. The volume rules live in `pod-enter` only: a `-v` pair under
  `/proc` or `/.podvm` is refused by name, and a missing `-w` directory
  inside a volume names the volume `HOST:GUEST`, not the image.

## 0.2.0-beta.2 (2026-11-10)

### Breaking: podbox is podvm, 2026-11-10

Record: the owner's ruling of 2026-11-05, a clean break with no
compatibility with the released binaries; commit `98112cb`
(`rename: podbox is podvm`, 2026-11-06); T-1671.
Deployed: version 0.2.0-beta.2 is the first release with the name podvm.
The version moves to 0.2 because the rename breaks each caller.

- The binary is `podvm`, not `podbox`, and there is no `podbox` alias.
  The crates are `podvm` (was `podbox-cli`), `podvm-probe`, `podvm-image`,
  `podvm-extract`, `podvm-complete`, `podvm-enter`, `podvm-gate`,
  `podvm-buildstate`, `podvm-release`, `podvm-supervise`, `podvm-windows`,
  `podvm-ssh`, `podvm-interpose`, and `podvm-measure` (was `podbox-podvm`,
  bins `podvm-parity` and `podvm-workload`). The tool binaries follow:
  `podvm-gate`, `podvm-dev`, `podvm-count`, `podvm-plant`, `podvm-smoke`,
  `podvm-verify` and the rest.
- Every `PODBOX_*` variable is `PODVM_*`, with no fallback to the old
  name. `PODBOX_LANE_INSTANCE` and `PODBOX_WSL_INSTANCE` are both
  `PODVM_WSL_INSTANCE`.
- Every own flag `--podbox-*` is `--podvm-*`: `--podvm-tier`,
  `--podvm-qemu-arg`, `--podvm-mem`, `--podvm-timeout` and the rest.
- The name the binary is invoked under no longer selects the machine tier.
  `podvm` was an argv0 alias that defaulted to it; it is now the binary's
  own name and takes the ladder like every other name. Only
  `--podvm-tier=machine` selects the machine tier. `system install-names`
  installs `docker` and `podman` only.
- State and guest paths move with the name: `/.podbox/` is `/.podvm/`, the
  store, configuration and runtime directories are under `podvm`, not
  `podbox`. Nothing migrates existing state.
- The WSL instance is `podvm` (`wsl-toolkit --instance podvm`,
  `wsl-toolkit-podvm`), not `podbox`.
- The releases up to `v0.1.0-beta.12` keep their `podbox-*` asset names and
  their signing identity, the nightly workflow of `Azathothas/podbox`;
  `podvm-verify` checks each tag through `v0.1.0-beta.13` against that
  identity, and each later tag against the identity of `PodUtils/podvm`.
- The repository is `PodUtils/podvm`. From this release, the assets are
  `podvm-ARCH` and `podvm-ssh-ARCH.tar.gz`, and the nightly workflow of
  `PodUtils/podvm` at the tag signs each one.

### Security: a layer whiteout cannot delete outside the rootfs, 2026-11-10

Record: T-1698; commit `c89b769`.
Deployed: version 0.2.0-beta.2. Each earlier podbox and podvm release has
the defect.

- A whiteout entry of an image layer skipped the path check that every
  other layer entry gets. A whiteout of `..` at the root of a layer
  deleted the contents of the directory above the destination. On a
  kernel with no `openat2`, `../.wh.NAME` reached past the destination.
  Thus a crafted image could delete files outside its rootfs.
- Now podvm refuses such a layer, and the refusal names the layer digest
  and the entry. Do not pull an image that you do not trust with an
  earlier release.

### Fixed, 2026-11-10

Record: the release run 42800267302 and its nightly run 42800606497 on the
tag `v0.2.0-beta.1`; T-1671.
Deployed: version 0.2.0-beta.2.

- The licence inventory of a release lists only the packages that a
  release triple builds. Before, it read the packages of each platform and
  refused `r-efi`, a UEFI crate with no licence file.
- The nightly build installs `qemu-user-binfmt` on Ubuntu 26.04, where
  `qemu-user-static` is only a virtual package.

### Fixed in the code, 2026-11-10

Record: the task and the issue on each line, done on 2026-11-09 and
2026-11-10.
Deployed: version 0.2.0-beta.2.

- A foreground run sometimes exited 0 with no output. podvm closed the
  saved standard output before its copy thread wrote the last bytes. Each
  rung had the defect. T-1700, commit `72523d7`.
- npm can find its modules on the loader family. The interposer now sends
  a raw `syscall` of a path through the path table, because libuv calls
  `statx` that way. The `mkstemp` family keeps the guest name. T-1697,
  T-1699, T-1701.
- A payload larger than 128 MiB runs: podvm reads a bounded head to
  classify it and stages it in bounded parts. Before, podvm refused
  `node:alpine` and other large runtimes. T-1647, #90.
- On the loader family, `-v HOST:GUEST` and `-v HOST:GUEST:rw` work with
  no mount and no `/dev/fuse`. A working directory (`-w`) and a first
  program inside a volume work: each resolves to the file of the volume.
  podvm refuses `:ro`, named volumes and the other rungs by name. T-1653
  (partial), #130.
- On a host that denies `chroot`: a relative path gets the rootfs prefix
  once; a glibc payload is admitted against its full `NEEDED` closure,
  read inside the rootfs; `dlopen` and `dlmopen` load guest objects; and a
  dynamic child program runs through the image's loader. T-1643 to T-1646,
  #86 to #89, #127 to #129, #131.
- A static payload on a host that denies `chroot` refuses at exit 125 and
  names the opt-in `--unsafe-host-paths`. Before, a static Go payload ran
  into a `GOROOT` error. T-1648, #91.
- A `#!` payload runs its interpreter from the image, and `--strict` knows
  the capability gaps of the loader family. T-1649, T-1650, #92, #93.
- `doctor` measures whether a memfd can execute and names
  `vm.memfd_noexec`; the disk-free row reads the soft `RLIMIT_FSIZE`. The
  probe remedy agrees with its stance. `stop -t 0` sends SIGKILL at once.
  The `windows --podvm-mem` row states what the verb does. README and
  SECURITY name `v0.1.0-beta.12` as the last podbox release. T-1688 to
  T-1693, #212 to #217.

### Changed, 2026-11-10

Record: T-1681, T-1677, T-1669, T-1671; the commits `deps: podcrates ...`.
Deployed: version 0.2.0-beta.2.

- podvm takes the 11 shared crates of `PodUtils/podcrates` at tag `v0.12.0`:
  `pod-core`, `pod-hostprobe`, `pod-tls`, `pod-proxy`, `pod-term`,
  `pod-supervise`, `pod-guest`, `pod-enter`, `pod-oci`, `pod-extract` and
  `pod-rootfs`.
  Each HTTP request goes through `pod-proxy`, and `ureq` is gone. With
  `v0.12.0`, the table of a run (`pod-enter`'s `Maps`) resolves each guest
  path, the `#!` parser is `pod-enter`'s, and one `statfs` names a
  `noexec` volume source.
- The workspace builds with Rust 1.99 and edition 2024.
- A release starts from the dispatched workflow `release.yml`, which
  creates the tag and then starts the nightly workflow on it. A pushed tag
  no longer starts a release.

## 0.2.0-beta.1 (2026-11-10)

The tag `v0.2.0-beta.1` is at `16c9ec6` and has no release: its nightly
build failed before the publish (run 42800606497). Version 0.2.0-beta.2
carries each change of that version.

## 0.1.0-beta.13

The tag `v0.1.0-beta.13` has no release: its build failed. Version
0.2.0-beta.2 carries each change below.

- The static build compiles under Rust 1.99: the `open` family's fixed
  third argument is deliberate, so the deny-by-default
  `invalid_runtime_symbol_definitions` lint is allowed at the definition
  and stays a no-op on older toolchains through `unknown_lints`. See
  T-1601.
- The registry fixture's manifest, config, config-digest and layer fields
  are asserted on as bytes, not only as digests, in every test target
  that compiles the fixture. See T-1602.
- The secret-shape regex check is gone. Credential scanning is
  `.github/workflows/secrets.yml`, a pinned trufflehog binary over the
  working tree and the whole history. See T-1603.
- The detached-stdio serialisation mutex no longer turns one test's panic
  into the next test's failure, and a failed detached start now reports
  the exit it took instead of only counting. The one-of-three start
  failure is still open. See T-1604.
- Nine Batch 3 closure paragraphs read as nine paragraphs again, the
  source maps name the four crates the port added and mark each retired
  script as a shim, and the limits page stops describing closed gaps as
  open work. See T-1608, T-1611, T-1612.

## 0.1.0-beta.12

- The release tag names the workspace version. Beta.11's binary
  reports beta.10; the nightly build now refuses a mismatched tag
  before one arch builds. See T-1423.

## 0.1.0-beta.11

Superseded: its binary reports 0.1.0-beta.10. Beta.12 carries the
same source with the version string corrected. See T-1423.

- The no-chroot loader family is complete: anchored maps, loader-symlink
  resolution, payload-visible exe, image and container exec, a detached
  launcher, and script refusal naming the file and its shebang. See
  T-1407 through T-1413.
- Exit codes follow docker: absent reads 127, not invocable reads 126,
  podbox failures stay 125. Strict classifies degradations. Runs are
  quiet by default with a verbose banner. Inspect carries the OCI
  config. See T-1414 through T-1417.
- Store gates refuse on a noexec store, verify and heal blobs, and name
  the host once on transport errors. See T-1418 through T-1420.
- A foreground run leaves a container record. See T-1421.
- SSH carries DNS and write deadlines with reconnect, and the compiled
  shim serves exit 42 to a restricted sshd. See T-1406 and T-1401.
- The ladder runs FUSE, tmpfs, cache, rundir, and memfd rungs with an
  OCI-tarball pack flow. See T-1003 and T-1411.
- The gate plants its kept-session check with a batch-file vehicle on
  Windows. See T-1422.
- Known limits: the static golang binary answers exit 2 naming GOROOT;
  the full exit-code drive needs an engine; KVM and ReactOS stay
  deferred to an operator-present run. See T-1409, T-1414, T-1350,
  and T-1112.

## 0.1.0-beta.10

- The source-state page is generated from manifests, enum declarations, and helper entry points. The gate rejects a changed snapshot.
- Development builds verify input bytes, conditions, and all five output binaries. Interposer objects are built before the CLI.
- The Windows job can export the CLI, helpers, and build record. The KVM proof takes explicit binary and disk inputs.
- Release packaging adds four static SSH helpers, dependency licence texts, a checksum, and a signature for each target.
- Current documents separate source behavior from historical proof. T-1003 and T-1401 are partial because their original acceptance is incomplete.
- The read-only pg-toolkit review supplied the build-freshness method. No runtime code from that tree is linked.
- `podbox windows run` no longer pipes the emulator's output without reading it. A noisy emulator could block and read as a guest timeout. A failed run now names the end of `emulator.log`. See T-1112.
- The KVM proof driver refuses without `--accept-host-risk`, beside another emulator, or below 6144 MiB available. A 2026-09-30 run preceded a Windows host failure. See T-1350.

The full Linux gate and fault plants pass. KVM repetition and publication are
being checked. [PROGRESS](TODO/PROGRESS.md) owns their current state.

## 0.1.0-beta.9

The published assets contain the standalone CLI. The source now has relay,
interactive, remote, and machine SSH paths. The later source commits were
not part of the beta.9 assets. Helpers must be supplied separately for that
release. See the captured changelog for the earlier version sequence.
