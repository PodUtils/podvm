Area: machine.

Record semantics: [task rules](RULES.md#5-entry-closure).


The machine tier. The chroot tier runs a payload on the host kernel; this tier runs one on
a kernel of its own, and it answers to the same verbs, flags and exit codes.

⛔ **It is a mode of podvm and not a second product.** One binary, one parity
table, one set of exit codes. A second product means two parity tables, and a
flag that means one thing in one and another thing in the other is the defect
[cli.md](cli.md) T-0803 already rules on for the `docker` name.

⭐ **Read this first, because it is the finding that shapes every entry here.**
Two restricted runtimes were studied and **they do not have the same walls**:

| | the runtime the machine tier was specified against | the runtime podvm was specified against |
| --- | --- | --- |
| `clone`/`clone3` with `NEWUSER`, `NEWNS`, `NEWPID`, `NEWNET` | work | `EPERM` |
| the new mount API, `fsopen` and `fsmount` | work | refused before entry |
| `move_mount` | `EPERM` | `EPERM` |
| `chroot(2)` | available | ⭐ available, and it is the whole solution there |
| `/dev/kvm` | absent and uncreatable | absent |
| `/dev/ptmx` | not stated | absent, and no `devpts` can be mounted |

⛔ **So neither set of walls may be compiled in.** A mode that assumes the
namespace gap is open is wrong on the runtime that refuses `unshare`, and a mode
that assumes it is closed gives up a tier it could have offered. Every entry
below probes. `AGENTS.md`'s routing row already says this about `TOOL.md`'s
floor, and the machine tier is where it costs the most to forget.

Sources, none of which is in the corpus. Each is read at the URL and the licence
determination is in [reference-map.md](reference-map.md):

- `https://github.com/talaria0101/vm-research`, and its podvm-spec document,
  which is the specification these entries derive from;
- `https://github.com/talaria0101/sandbox-insights`, the four walls and the mode
  ladder;
- `https://github.com/talaria0101/nix-experiment`, a real payload driven to
  completion on the second runtime, which is the acceptance
  [T-1111](milestones.md) drives through podvm.

# T-1301: The machine tier is probed leg by leg, and a present file is not a working one

**Source:** `https://github.com/talaria0101/vm-research`, its podvm-spec document, sections 0 and 3; [probe.md](probe.md) T-0103
**Category:** machine
**Milestone:** none
**Priority:** P0
**Effort:** M
**Status:** done

## Problem

podvm reports a rung and never claims a stronger one than it
achieved. The machine tier has no probe at all, so the machine tier today
could only assert it. ⛔ **Every way to get this wrong produces a
false report rather than an error**, which is the class
[`../docs/methodology/reviews.md`](../docs/methodology/reviews.md)
exists for.

## Premise

⭐ **podvm already holds the discipline and two of the legs.**
[T-0103](probe.md) probes creation and attachment separately and is
done; [T-0102](probe.md) separates a filtered syscall from an
executed one with a bogus argument; [T-0109](probe.md) keeps
"could not run" distinct from "denied". The machine tier adds legs
and reuses all three rules.
⚠ The specification measures `/dev/kvm` ABSENT and uncreatable on
its own target, and the emulator therefore runs under TCG. ⛔ A
boundary under TCG is the emulator process and not hardware, so the
banner may never say hardware isolation.

## Approach

Add a `machine` group to `podvm probe`, with one leg per fact and
a verdict per leg:
1. an emulator binary that runs and answers its own version;
2. `/dev/kvm` OPENED, not stat-ed. A node that exists and returns
   `EACCES` on open is not acceleration.
3. `RLIMIT_FSIZE`, read with `getrlimit`, because it bounds the
   memory image and a guest over it dies with `SIGXFSZ`;
4. `/dev/net/tun`, opened the same way;
5. the writable space for an image, blocks and inodes both, per
   [RULES.md](RULES.md) section 8;
6. ⭐ **ask the emulator which accelerator it will actually use**,
   rather than deciding from leg 2. `qemu-system-x86_64 -accel
   help` lists what this build supports, and an accelerator a
   build was compiled without is as absent as a missing node.
   ⚠ **`references/cubic-vm__cubic` reached this independently**,
   which is what makes it worth copying: its pull request #538 is
   `feat: ask qemu which accelerator works on the host` and its
   issue #6 is `Only use KVM if available`. That project has no
   connection to this one and no restricted host to defend
   against, and it still ended up probing rather than assuming.
⛔ Never infer a leg from another leg. The specification records a
runtime where the host drivers are listed in `/proc/misc` and the
device nodes are absent and uncreatable, so the driver's presence
says nothing about the caller's access.

## Decision

The tier is refused when any leg is missing, and the refusal names
the leg. ⛔ Not a reduced machine tier: the ladder in
[`../docs/architecture.md`](../docs/architecture.md) says a weaker
mode never satisfies a stronger request, and a machine tier with no
acceleration and no network is two different products depending on
which leg failed.

## Prove

`experiments/357-tcg-profile.sh` exits 0 (report in
`experiments/results/tcg-profile.txt`): `tiers.machine.refusal`
null with `profile` `tcg` on a kvm-less host whose emulator
lists tcg, the TCG holds message at 125 under both names,
refusal naming the emulator with qemu hidden, and 146
re-driven with the same binary booting to VMR-GUEST-READY.

## Done

**Done 2026-09-21.** Six legs in `Group::Machine`
(`pod_hostprobe::probes`, `MACHINE_LEGS`), one verdict per
leg, read back through `pod_hostprobe::machine`, which refuses
the tier naming every missing leg. `report::document` carries
`tiers.machine.legs` with a null verdict where a row is absent, so a
document written before the legs existed cannot read as a measured tier;
the stderr evidence lists the legs with the same refusal. The Prove exits
0 against a lane-built binary: 6 legs, no null verdict.

| leg | verdict on the lane |
| --- | --- |
| `qemu-system-x86_64 --version` | skip, no emulator on PATH (ENOENT) |
| `open(/dev/kvm, O_RDWR)` | denied ENOENT |
| `prlimit(RLIMIT_FSIZE)` | ok, `cur=infinity max=infinity` |
| `open(/dev/net/tun, O_RDWR)` | denied ENOENT |
| `image space (statfs .)` | ok, blocks and inodes free named |
| `qemu-system-x86_64 -accel help` | skip, no emulator on PATH (ENOENT) |

The review caught a wrong constant before it shipped: `RLIMIT_FSIZE` was
written as 7, which is `RLIMIT_NOFILE`, and the leg reported the
descriptor ceiling as a file size. The kernel's own headers settle it
(`RLIMIT_FSIZE` 1, `RLIMIT_NOFILE` 7, measured in the lane), the constant
is 1, and the re-drive above ran on the fixed code. Every non-ok leg on
that machine carries its errno, so T-0101's invariant holds.

**Partial, 2026-09-25.** Issue 35 reopens this entry: six legs and
a refuse-where-any-missing rule ship, so on hosts without
`/dev/kvm` or `/dev/net/tun` the whole machine tier is refused even
where QEMU TCG is present. Split the legs into required (emulator
present, `tcg` in the accelerator list, space, fsize), accelerated
(`kvm`) and networked (`tun`): TCG with user-mode networking runs
with a banner stating no hardware isolation and no tun, and refusal
stays only where no accelerator at all or no space holds. The
Premise already states a TCG boundary is the emulator process, not
hardware, and the reference refuses TCG as a different product, so
the banner must never claim hardware isolation under TCG. Measured
on the lane 2026-09-25
(`experiments/results/triage-353.txt` clauses `35-tier-machine`
and `35-podvm`): refusal names the missing legs at 125 on a host
whose only gap is the emulator and the two nodes; the `podvm`
subverb spelling is refused by name per T-1302 (the name is
`argv[0]`, not a verb). Fix area is `MACHINE_LEGS` in
`pod_hostprobe::probes` with the `machine.rs`
assessor. Risk if wrong is emulated execution claimed as hardware
isolated. Prove is `tiers.machine.refusal` null for the TCG
profile on a kvm-less but tcg-capable host, with the initramfs
boot and its ready marker through TCG.

**Done, 2026-09-25.** The legs split into required, accelerated and
networked without adding or renaming a row: `machine.rs` establishes
`full` where every leg holds and the emulator lists `kvm`, `tcg`
where the emulator, its `tcg` accelerator, the file-size bound and
image space hold without kvm or tun, and no profile elsewhere. The
accelerator list is read word-wise from the accel leg's own reason,
and kvm needs the list entry and the opened node together: neither
half infers the other. `tiers.machine` carries `profile`
(`full`, `tcg`, null) beside `refusal`, which is null where a
profile holds and otherwise names the legs blocking every profile
with the kvm leg beside them; the evidence prints the TCG boundary
(the emulator process, never hardware isolation) and the tun shape
(real tun, or user-mode networking) on every TCG run. `enter_machine`
prints the TCG holds message at 125 under both names, still 125
where the tier holds without a guest driver, and the unchanged
refusal where no profile holds. Three designs were weighed before
testing (a separate tcg_refusal key; a required-only weakening; the
profile split): the first fails the Prove as written (it demands
`refusal` null), the second drops the accelerated and networked
distinction the entry requires, so the split shipped. Prove is
`experiments/357-tcg-profile.sh` (exit 0,
`experiments/results/tcg-profile.txt`) on the lane with qemu
7.2.22 installed, kvm and tun absent:

```
$ podvm probe --json | jq -e '.tiers.machine.refusal == null'
0
$ jq -r '.tiers.machine.profile' probe.json
tcg
$ podvm run --podvm-tier=machine never-pulled-357:tag /bin/true; echo $?
podvm run: the machine tier runs TCG on this machine: the emulator
process is the boundary, not hardware isolation. /dev/net/tun is
missing, so guests use user-mode networking. [...]
125
$ podvm run never-pulled-357:tag /bin/true; echo $?
podvm: invoked as `podvm`. [...]
podvm run: the machine tier runs TCG on this machine: [...]
125
$ PATH=<empty> PODVM_STORE=<fresh> podvm run --podvm-tier=machine [...]; echo $?
podvm run: machine tier refused: qemu-system-x86_64 --version=skip:
no qemu-system-x86_64 on PATH [...] open(/dev/kvm, O_RDWR)=ENOENT [...]
125
```

and 146 re-driven inside with the same binary boots to
`VMR-GUEST-READY` under TCG (clause 5 green). Unit guards: the
`machine.rs` profile matrix (full, kvm-denied, tun-denied,
accel-without-tcg, node-without-listing, skipped emulator, absent
row, word-wise list parsing), the report document and evidence
tests, `tier.rs` still 125 on any machine; lane suites green beside
the drive (podvm 143, podvm-probe 101 passed, 0 failed). Two
limits ride named, not silent: 145 and 148 assert the refusal text
and run on qemu-less lanes, so a qemu host would need their TCG
arms; and a kvm node opening under an emulator that does not list
kvm is TCG, never full.

# T-1302: One binary, one parity table, and a VM-only flag that cannot collide

**Source:** `https://github.com/talaria0101/vm-research`, its podvm-spec document; [cli.md](cli.md) T-0803, T-0808
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

`podvm` has to feel like `podman` and `docker`, because its audience
is automated and an agent reaches for the verbs it knows. ⛔ A
second binary is a second parity table, and
[cli.md](cli.md) T-0808 already drives 141 rows through the shipped
binary because a flag accepted and unlisted is invisible from the
table's side.

## Premise

podvm already answers to more than one name:
[cli.md](cli.md) T-0803 rules that podvm refuses the `docker` name
where a working daemon is reachable unless a flag says otherwise.
The mechanism for a third name therefore exists and is ruled on.

## Approach

`podvm` is `podvm` invoked under that name, or `podvm` with the
machine tier selected explicitly. The verbs do not change: `run`,
`exec`, `ps`, `rm`, `images`, `logs`, `stop`.
⛔ **A flag that only the machine tier has carries a prefix that
neither `docker` nor `podman` uses**, so a flag cannot mean one
thing here and another there. A flag both tiers share keeps
docker's spelling and docker's meaning.
⚠ `--memory` is the trap in this shape and it is worth naming: the
machine tier can enforce it, and the chroot tier cannot. A flag
that is enforced in one tier and accepted in the other is the
silent degradation the honesty rules forbid, so the tier that
cannot enforce it says so.

## Decision

⭐ **Taken on 2026-09-12: BOTH, and the flag is the primitive.**
`--podvm-tier=machine` selects the tier, and `podvm` is a third
name in `crates/podvm/src/names.rs`'s `ALIASES` whose only
effect is to change that flag's DEFAULT. There is one
implementation and one parity table; the table lists the flag, and
the name is an entry point to it rather than a second code path,
which is what [cli.md](cli.md) T-0808 needs.
⛔ **The collision rule, because `podvm --podvm-tier=chroot` is
otherwise undefined: the explicit flag wins over `argv[0]`, and
podvm states the tier it selected whenever the two disagree.**
The tier is not cosmetic. This entry's own `Approach` names
`--memory` as enforced by the machine tier and not by the chroot
tier, so a caller who cannot tell which tier ran cannot tell
whether a limit was honoured.
⚠ **Neither shape alone survives this entry's own `Prove`**, which
asks that `podvm --help` AND `podvm --help` list one set of verbs
and that the parity experiment drive every row **from the flag**.
A name with no flag has nothing to drive; a flag with no name
leaves `podvm --help` unanswerable. (Superseded at the rename, 2026-11-06.)
⚠ **T-0803's refusal rule does not extend here.** That ruling is
about taking another tool's name where that tool works: `docker` is
refused where a daemon answers. `podvm` is podvm's own name, so
there is no foreign daemon to check for and no refusal to make.
The banner obligation is the tier, not the name.
⚠ **The prefix is fixed by this decision** so an implementer does
not reopen it: `--podvm-` is a prefix neither docker nor podman
uses, which is the rule the `Approach` above already states.
⛔ **One thing IS settled, and it is about the escape hatch rather
than the tier flag.** A machine tier needs a way to pass an
argument straight to the emulator, and
`references/cubic-vm__cubic` ships the defect that shape invites:
its open issue #448 records that the passthrough **splits its
string on a single space**, so any argument whose value contains a
space is torn into pieces and the emulator rejects the result. The
report names the splitting line in that project's own source, and
the user-visible effect is that quoting on the command line does
not survive.
⭐ **podvm takes the repeatable-flag shape**: one token per
occurrence, repeated as many times as needed, and no splitting of
anything. ⚠ **Rejected:** splitting on whitespace with a shell word
splitter, which is what that report suggests as its first option.
It is friendlier to type and it puts a quoting parser between the
caller and the emulator, so a mis-parse becomes podvm's bug in a
place podvm cannot test exhaustively. ⛔ docker and podman both
take the repeatable form for this class of flag, and
[cli.md](cli.md) is the parity rule that settles ties.

## Prove

`podvm --help` and `podvm --help` list one set of verbs, and `./experiments/145-podvm-parity.sh` drives every row from the flag rather than from the table

## Done

**Done 2026-09-21.** One flag and one name, in one implementation
(`crates/podvm/src/tier.rs`): `--podvm-tier=machine|chroot` on `run`
and `exec` (which also serves `create`), and `podvm` as a third entry in
`ALIASES` whose only effect is to default that flag to machine. The
explicit flag wins over `argv[0]`, and `podvm --podvm-tier=chroot` states
the override and runs the chroot tier. The machine tier assesses T-1301's
legs before anything is pulled and refuses naming every missing one;
where it holds, podvm says the guest driver arrives with T-1303/T-1304
rather than running something else. `--podvm-qemu-arg` is repeatable,
one token per occurrence, never split, machine-tier-only and refused
elsewhere. `podvm --help` and `podvm --help` print one text. Superseded at the rename of 2026-11-06: `podvm` is now the binary's own name, the argv0 default is gone, and only `--podvm-tier` selects the tier; `podvm-parity` drives the help parity over `podvm`, `docker` and `podman`.
`experiments/145-podvm-parity.sh` exits 0 on a lane-built binary: 19
driven, 0 mismatches (`experiments/results/podvm-parity.txt`).

Decisions taken inside the ruled shape: the flag takes exactly
`machine|chroot`, because those are the two tiers this binary knows; the
qemu arguments are parsed, tier-gated and carried for T-1303's driver, and
the collection contract (no splitting) is pinned by a parser unit test
rather than by a drive. The 325 driver needed no change: a bare new flag
reaches a message without a refusal marker, which clause 1 counts as
driven.

# T-1303: The image is a rootfs directory, and an initramfs with no console is a silent machine

**Source:** `https://github.com/talaria0101/vm-research`, its podvm-spec document, sections 1 and 2
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** L
**Status:** done

## Problem

podvm's image path ends in an extracted rootfs on disk
([extract.md](extract.md)), and the machine tier needs that same
rootfs wrapped so a kernel can start in it. The wrapping is where
the specification records the expensive failures.

## Premise

⭐ **Three measured traps, each of which produces a machine that
looks broken rather than one that reports a problem.**
1. A guest with no console device is a PID 1 that runs and says
   nothing. The specification records an initramfs that shipped an
   empty `/dev`, and the fix is a second raw cpio archive appended
   after the base one, carrying the console node.
2. A module that the guest needs may not load with the tool the
   guest has: busybox `insmod` fails on an unresolved dependency
   and says nothing, so the module tree ships and `modprobe` loads
   it.
3. The machine profile decides whether userspace output arrives at
   all. One profile delivers kernel messages to the serial port and
   drops userspace writes to it.
⚠ Every one of these is a reading of somebody else's measurement on
somebody else's host. ⛔ Reproduce the MECHANISM here and expect the
numbers to differ, per `AGENTS.md`'s "verify, do not accept".

## Approach

Reuse [extract.md](extract.md)'s output as the image. Build the
initramfs from it with the console node appended, and keep the
assembly in one script under `experiments/` so the measurement
ships with it.
⛔ The ownership rule does not change: extraction stays
ownership-neutral and the intended metadata stays in the sidecar,
because the wall that forces it is the kernel's mapping check and
not a property of the destination.

## Decision

A rootfs directory, not a disk image. ⚠ A disk image needs a
filesystem the host can make, and the runtimes studied refuse
`mount`, so the host cannot populate one it cannot attach.

## Prove

`./experiments/146-podvm-initramfs.sh` asserts the guest prints its ready marker and that the console node is present in the unpacked archive

## Done

**Done 2026-09-21.** `experiments/146-podvm-initramfs.sh` exits 0 on a
lane-built binary: the pinned Alpine image pulls and extracts through
podvm, the rootfs archives as newc cpio, an appended raw archive carries
`dev/`, `dev/console` 5:1 and the `/init` override, and the pinned kernel
boots the assembly under TCG to `VMR-GUEST-READY`
(`experiments/results/podvm-initramfs.txt`).

| clause | verdict on the lane |
| --- | --- |
| pull + extract `alpine@sha256:3e9b4b…` | ok, guest-executable `/bin/sh` |
| base archive | ok, 8,365,568 bytes |
| appended archive | ok, 8,366,168 bytes assembled |
| console node | ok, `dev/console` in the appended archive |
| boot `vmlinuz-virt` (sha256 `6b58e5d7…`), qemu 7.2.22 TCG | ok, marker printed; qemu rc 124, the halt the spec records |

Three findings on the way, each in the script now. The reference pin for
the kernel is stale: its tree names 6.12.94 and the mirror serves
6.12.110, so the pin here is measured, not inherited. A host `-x` test
lies about absolute symlinks: the image's `sh` points at `/bin/busybox`,
which the guest resolves inside the rootfs and the host resolves outside
it, so the check resolves the link as the guest does. `cpio -t` stops at
the base archive's TRAILER while the kernel's unpacker keeps going, so
the node is listed in the appended archive and the boot proves the full
assembly. The newc writer is this script's own: no host mknod, no
privilege.

# T-1304: The exec protocol is a serial pair with a nonce, and every wait is bounded

**Source:** `https://github.com/talaria0101/vm-research`, its podvm-spec document, section 4
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** L
**Status:** done

## Problem

`podvm exec` hands a command to a process. The machine tier has no
process to hand it to: the command crosses a serial line into a
shell that may not be listening yet.

## Premise

⭐ **The readiness handshake is the part that cannot be skipped.**
The specification records that feeding the console before it is up
is lossy, so the driver retries a newline plus a nonce until the
guest echoes that nonce back. ⛔ A driver that assumes the guest is
ready after a fixed sleep is the unbounded wait
[RULES.md](RULES.md) section 8 forbids, wearing a timer.
⚠ Two more, both measured there: the parent must hold both ends of
the serial pair open before the emulator starts, because the
emulator opens an existing pipe and blocks otherwise; and a guest
compiler must be invoked by absolute path, because it resolves its
own helpers from `argv[0]`.
⚠ A guest that powers off on one machine profile halts instead of
exiting, so the driver treats the halt message plus its own
completion marker as completion and then kills the emulator.

## Approach

One shot per command: a begin marker, the command, an end marker
carrying the status, matched line-anchored. The status crosses the
line as text and is then the process's own exit code, which is what
[cli.md](cli.md)'s exit-code contract requires.
⛔ Every read has a deadline and the deadline is reported, per
[RULES.md](RULES.md) section 8. A machine that stopped answering and
a command that is still running are different states.

## Decision

⭐ **Taken 2026-09-21: a per-command 128-bit nonce in every
marker, matched line-anchored and exact.** `VMR-BEGIN-<nonce>`
opens, `VMR-END-<nonce> <status>` closes, and the driver takes
the first exact line. The nonce comes from the host's entropy
per command and is never reused. What this defeats is the stated
threat: a payload printing a marker-SHAPED line, which a fixed
marker cannot tell from the real one. What it does not defeat is
a guest that reads the nonce off its own stdin and forges the
exact line: the nonce crosses the same serial line as the
command, so a hostile guest is outside this model, and the entry
says so rather than implying otherwise.
⚠ **Rejected:** fixed markers (the shape a payload collides
with by accident) and bare sequence numbers (the same shape
with arithmetic).

## Prove

`./experiments/147-podvm-exec.sh` asserts a zero status, a non-zero status and a deadline are each reported distinctly, and that a payload printing a marker-shaped line does not end the command

## Done

**Done 2026-09-21.** `experiments/147-podvm-exec.sh` exits 0 on a
lane-built binary: the guest boots, the shell answers the handshake,
`true` reports 0, `exit 3` reports 3, a marker-shaped line with the
wrong nonce is ignored with the real 7 reported, and `sleep 30` past
an 8 s deadline reports DEADLINE, which is no status
(`experiments/results/podvm-exec.txt`). The assembly moves to
`experiments/lib/podvm-guest.sh`, shared with 146; 146 re-driven on
the refactored tree exits 0 with evidence identical bar the date line,
so the committed `podvm-initramfs.txt` is that re-drive.

Five findings on the way, each in the script now. The serial speaks
CRLF, so the reader strips it once (`tr -d '\r'`) and no anchored
match has to know. `tr` block-buffers a file target, so the reader
runs unbuffered (`stdbuf -o0`). The pipe backend opens existing fifos
and blocks otherwise, so the parent holds both ends O_RDWR before qemu
starts. `od` reads to EOF and urandom has none, so the nonce reader
takes `-N16`: without it the first handshake hung unboundedly, which
is the shell form of the urandom trap
`src/devices.rs:218` of `pod-rootfs` (PodUtils/podcrates) records. A bare `exit 3`
ends the very shell that must print the end marker, so the command
runs in a subshell and the reporter outlives it. The end-marker
pattern accepts the exact line and rejects six forgery shapes,
checked host-side against the same pattern text. The kernel pin stays
measured: the mirror serves 6.12.110 and the reference names 6.12.94.

Residual, not in this change: `curl -fsSL` in 146 and 147 carries no
`--max-time`, so a stalled mirror is the one network wait without a
ceiling. It predates this entry (146 introduced it) and changing 146
would invalidate T-1303's evidence, so it needs its own entry.

# T-1305: The fleet and the fork, and the file-size ceiling that bounds both

**Source:** `https://github.com/talaria0101/vm-research`, its podvm-spec document, sections 3 and 5
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

The machine tier's value over the chroot tier is that a guest can be
copied, restarted and thrown away. Neither copying nor restarting
is free, and the ceiling that bounds them is not the one a reader
expects.

## Premise

⚠ **`RLIMIT_FSIZE` bounds a single file, and a guest's memory image
is a single file.** The specification measures a 500 MiB per-file
ceiling on its target and a guest above it dying from `SIGXFSZ`.
⛔ That is a different resource from the writable allowance
[RULES.md](RULES.md) section 8 already covers, and checking one does
not check the other: a machine with terabytes free still kills a
guest whose memory image crosses the per-file limit.
⚠ Every figure in the specification is that host's. Reproduce the
mechanism and re-measure.

## Approach

Read `RLIMIT_FSIZE` in the probe ([T-1301](#t-1301-the-machine-tier-is-probed-leg-by-leg-and-a-present-file-is-not-a-working-one)),
and refuse a guest whose configured memory would cross it, before it
starts, naming the number. Fork is a quiesce, a copy of the memory
image and a restore into a second guest.

## Decision

Ruled 2026-09-21 under the operator steer that podvm works on
every environment with as many features and fallbacks as it can
honestly carry. The fleet IS podvm's job, spelled with the verbs
it already has: `run`, `ps`, `stop`, `rm`, `images` and `logs`
over machine-tier guests. No new fleet verb: `docker` has none,
so one here is the extension this file's opening rule forbids,
and a second verb family is a second parity table
[cli.md](cli.md) T-0808 would have to drive. Fork (quiesce, copy
the memory image, restore into a second guest) is NOT this
entry: no guest driver ships yet (T-1302's holds-branch still
refuses), so there is nothing to fork; it stays future work for
when the driver lands. What this entry ships is the bound both
fleet operations share: `--podvm-mem` (machine-tier only,
`--podvm-`-prefixed per T-1302, refused elsewhere), judged
against `RLIMIT_FSIZE` BEFORE the legs, so an over-ceiling guest
is refused naming both numbers on every machine. The `--memory`
trap T-1302 names closes per tier: chroot keeps refusing
`-m`/`--memory` (no cgroup to enforce with), machine enforces
`--podvm-mem` against the file ceiling, and neither tier
accepts a limit it silently drops.
⚠ Rejected: a `fleet`/`fork` verb family (a second table), and
no fleet ruling at all (the Problem this entry states would stay
open silently).

## Prove

`./experiments/148-podvm-fleet.sh` asserts a guest over the file-size ceiling is refused BEFORE it starts, with the ceiling in the message

## Done

**Done 2026-09-21.** `--podvm-mem` on `run` and `exec` (`create` rides
`run`'s parser through `parity::rows_of`): bytes with an optional K/M/G/T
suffix (`tier::parse_mem`, zero and overflow refused), machine-tier-only
and refused elsewhere as needs-machine, judged in `enter_machine` BEFORE
the legs against `prlimit(RLIMIT_FSIZE)` with both numbers in the refusal
at exit 125. `experiments/148-podvm-fleet.sh` exits 0 on a lane-built
binary: 10 driven, 0 mismatches
(`experiments/results/podvm-fleet.txt`). The lane's natural ceiling is
infinity (conditions print `(-1, -1)`, python's infinity), so the script
lowers the limit to 1 GiB in the driven child only (python3 setrlimit +
exec, asserted on take): 4 GiB refused naming ceiling 1073741824 and guest
4294967296, 1 MiB passes through to the legs verdict with no ceiling
language, three not-a-size spellings are flag errors, and `exec` mirrors
`run`. Unit tests pin the spelling matrix, the ceiling comparison
(including infinity never refusing), and both parsers in both spellings;
`every_flag_the_table_admits_is_handled_by_this_parser` holds for the two
new rows on both verbs. 145 re-driven green unchanged (19 driven, 0
mismatches); 325 re-driven green at 160 rows, 199 driven, 0 mismatches,
which also retires the staleness T-1302 left in T-0808's record below.

# T-1306: The non-goals are refusals the code makes, not notes in a document

**Source:** `https://github.com/talaria0101/vm-research`, its podvm-spec document, section 7
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

The specification lists designs that were tried and do not work on
its target: a TCP listener of any kind, anything KVM-accelerated, a
runc-style OCI container, a user-mode Linux guest, an identity
switch through `uid_map`, and a guest file over the size ceiling.
⛔ **A list of non-goals in a document is a list the next session
re-discovers.** podvm's own rule is that a limit stated as a fact
is inherited as a fact, so each of these has to be a probe result
and a named refusal rather than a sentence.

## Premise

⭐ **This is the entry that keeps the mode honest on a runtime that
is not the one it was specified against.** Each non-goal above is
blocked by a MECHANISM on that host, and every mechanism is
something [probe.md](probe.md) can ask about. A mechanism that is
open on another runtime turns a non-goal back into a goal, and a
hard-coded refusal would hide that.
⚠ The specification itself records the contract moving under it: a
network rule that denied a port early in a session and permitted it
later. ⛔ So a refusal is re-probed per run and never cached across
one.

## Approach

One probe leg per non-goal, and a refusal that names the leg, the
errno and the remedy where there is one. The four-part diagnostic
[cli.md](cli.md) T-0805 defines is the shape, and this reuses it
rather than inventing a second one.

## Decision

A non-goal is a measured verdict with a date, never a constant.
⛔ Where the mechanism is genuinely unavailable the refusal says
which leg failed, so a reader can tell "this runtime refuses it"
from "podvm does not implement it".
Ruled 2026-09-22 on the one fork the Approach leaves open: ONE
new leg, five cited. Only the TCP bind had no measurement; the
other five mechanisms already have probe rows (the kvm open, the
UTS and user namespace rows, ptrace, setuid/setgroups, the fsize
bound), and a second row measuring the same denial is the
value-in-two-places drift the forbidden patterns refuse. The
per-non-goal verdict lives in the new assessment, not in new
legs. Cross-run staleness is bounded by the probe cache key
(T-0111), like every other verdict in the document.

## Prove

`./experiments/149-podvm-non-goals.sh` asserts each refusal names its leg and its errno, and that a leg the host permits turns the refusal off

## Done

**Done 2026-09-22.** One new census row (`bind(127.0.0.1:0)+listen`:
socket, bind port 0, listen once, close; the family in native order for
the big-endian targets) plus `nongoals::assess`: six stances over cited
rows, refused with leg, errno and remedy, open with no refusal language,
unestablished where the rows cannot say. The document carries
`non_goals[]` and the stderr evidence a block beside the machine one.
`experiments/149-podvm-non-goals.sh` exits 0 on a lane-built binary: 14
driven, 0 mismatches (`experiments/results/podvm-non-goals.txt`). Lane
stances: tcp open, kvm refused naming
`open(/dev/kvm, O_RDWR)=ENOENT`, runc refused naming its errno, uml,
uid_map and file open (ptrace permitted, setuid works as root, no finite
ceiling there). Five assessment unit tests and two report tests; 81 of 81
probe tests green in the lane.

**Partial, 2026-09-25.** Issue 36 reopens this entry: each non-goal
is a refusal the code makes, and none is implemented. Promote one
non-goal instead of banking all six as permanent refusals. Smallest
is guest networking through the user-mode hostfwd the TCP remedy
already names, or the TCG path from T-1301 that makes the kvm
refusal conditional. Fix area is the machine and non-goal
assessment with `149-podvm-non-goals.sh`. Risk if wrong is a new
implementation that weakens the honesty rules: the banner states
what is emulated. Prove is `149` extended with a positive arm
where the promoted goal runs (a guest reaching the host through
UDP hostfwd, for example) with the remaining refusals unchanged.

**Done 2026-09-26.** The promoted goal is guest user-mode
networking: the kvm node stays refused, and its remedy (TCG
instead of KVM) is now executable. `experiments/361-guest-usernet.sh`
builds a TCG guest from the podvm-extracted alpine rootfs with a
pinned kernel and modloop, loads the `failover`, `net_failover`
and `virtio_net` module chain the netboot kernel keeps out of the
image, brings up the first non-loopback interface, and crosses
datagrams both ways: the guest token reaches a host listener, and
a host reply forwarded into the guest prints on the guest
console. `149-podvm-non-goals.sh` gains the positive arm (clause
6 runs 361 for its exit code); its stance clauses are unchanged,
and the kvm node still refuses naming ENOENT beside them.

Driven on the lane (`rust:1.98.1-bookworm` job container, kernel
`7.2.0-WSL2-STABLE`, qemu 7.2.22 installed where absent):
149 exits 0 with 15 driven 0 mismatches
(`experiments/results/podvm-non-goals.txt`), 361 exits 0
(`experiments/results/guest-usernet.txt`): both applets and both
pins hold, three modules staged, `HOST-GOT: VMR-NET-PROBE` on the
host and the reply on the guest console. The full `podvm-probe`
suite is green on the same drive (107 passed, 0 failed). Three
findings paid for on the way, each in the script: the netboot
kernel carries no NIC driver (virtio_pci binds, no interface);
unsquashfs `-l` prints a `squashfs-root/` prefix its extractor
refuses (measured: 0 files); the module chain resolves link by
link (failover, then net_failover, then virtio_net). No product
code changed: the kvm remedy already names TCG, the TCG banner
already states user-mode networking, and the assessment already
turns a non-goal off where its mechanism works. What is new is
the measured capability with a standing arm that re-proves it.

# T-1307: The five Rust VM tools, ruled one by one, so nobody surveys them again

**Source:** [reference-map.md](reference-map.md); the sweep at
  [`../docs/history/2026-09-11-reference-sweep.md`](../docs/history/2026-09-11-reference-sweep.md)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

Five Rust projects were named as candidate microVM managers for the
machine tier. **A candidate list nobody rules on is a list the
next session surveys again.** Each needs one verdict, with the
reason recorded, so the survey is paid for once.

## Premise

**Read on 2026-09-11, and not one of the five is a microVM
manager for a capability-denied host.**
`references/hust-open-atom-club__Vex` is a Docker-like command line
that saves, shares and launches named `qemu-system-*`
configurations. It composes command lines and boots nothing itself.
`references/cubic-vm__cubic` boots official distribution cloud
images with `cloud-init`, and it **accelerates every machine with
KVM, Hypervisor or WHPX** - the one facility the target denies.
`references/Obirvalger__vml` presents machines as directories with
a `vml.toml` and requires `kvm` plus `rsync`, `socat` and
`cloud-localds`.
`references/gevico__tcg-rs` is a Rust reimplementation of QEMU's
TCG: a RISC-V guest translated to x86-64 host code, with 816 tests
and a differential test against QEMU. RISC-V guest only, so it
cannot carry an x86-64 payload today.
`references/qemu-rs__qemu-rs` is **not a manager at all**: it is a
Rust binding to QEMU's TCG **plugin** C API. And
`references/qemu-rs__qemu-rs/tree/Cargo.toml:7` declares
`GPL-2.0-or-later`, which `TOOL.md` section 3.3 already settles
against for this tree.
Correction 2026-09-22, read against the tree: the `cubic`
sentence above overstates. `tree/src/qemu/qemu_accelerator.rs:47-64`
defaults to one accelerator per host OS (kvm, hvf, whpx, nvmm,
else tcg), and `tree/src/actions/start_instance_action.rs:177-193`
falls back to software tcg on `Accel::Off`, arch mismatch, or a
failed probe. Unaccelerated machines exist there; the verdict
below stands unchanged.

## Approach

One row per tool in [reference-map.md](reference-map.md), which is
written, plus the two mechanisms that survive the reading:
1. **ask the emulator which accelerator works, never assume
   one.** `cubic` reached this independently: its pull request #538
   is `feat: ask qemu which accelerator works on the host` and its
   issue #6 is `Only use KVM if available`. T-1301 is where podvm
   does it;
2. the named-configuration shape from `Vex`, which is what a
   machine-tier profile is, and which T-1303 already carries.
Take no code from any of the five. Four permit it and the fifth
does not, and none of the four has a line podvm needs.

## Decision

`Vex` **confirms** and `vml` **confirms**: independent evidence
for the parity rule and for the machine-as-a-directory shape, no
new work. `cubic` is an **anti-pattern exhibit**, kept for T-1302's
defect. `tcg-rs` is **filed** here, below. `qemu-rs` is
**refused**, and the licence alone settles it.
**`tcg-rs` is filed rather than refused**, and the reason is
worth keeping: the target permits RWX `mmap`/`mprotect`, which is
exactly what a translator's code buffer needs, so a pure-Rust TCG
could in principle run where QEMU runs and would remove the QEMU
dependency entirely. It is a RISC-V guest today, so it is years
from useful here. Revisit only when it carries an x86-64 guest.

## Prove

`./target/release/podvm-gate` resolves every row, and each of the five names its verdict and the tree line that settles its licence

## Done

**Done 2026-09-22.** Every row of [reference-map.md](reference-map.md)
names its verdict and the tree line that settles it, and
`./scripts/check-todo.py` (now `podvm-gate`) resolves every row green. `Vex` **confirms**
(`tree/src/commands/exec.rs:39` builds the qemu command line and spawns
it: a composer, not a manager). `vml` **confirms**
(`tree/README.md:20-26` names kvm, rsync, socat and cloud-localds).
`cubic` is the **anti-pattern exhibit** (T-1302's space-splitting defect;
the acceleration premise above is corrected underneath it).
`tcg-rs` is **filed** (`tree/README.md:6-8`: a Rust TCG with a RISC-V
guest only). `qemu-rs` is **refused** (`tree/Cargo.toml:7` declares
`GPL-2.0-or-later`, and it binds the plugin API rather than managing
anything). No row moved and no verdict changed; the one overstatement
found on the way is corrected above with its lines.

# T-1308: One TCG number is a claim about one benchmark, and the range is 3x to 21x

**Source:** `references/talaria0101__vm-research/tree/experiments/logs/66-tcg-benchmarks.log`
  and `references/talaria0101__vm-research/tree/experiments/logs/72-bench-matrix.log`;
  `references/talaria0101__sandbox-insights/tree/experiments/logs/55-tcg-exec-and-bench.log`;
  `references/Azathothas__sandbox-insights/tree/docs/open-questions.md`
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

[T-1301](machine.md) selects the machine tier and the selection is a
cost decision, so podvm will have to tell an operator what the
tier costs. **Every source that states one number states a
different one**, and a reader who takes any of them as "the TCG
tax" will be wrong by up to seven times.

## Premise

**Measured, four times, on one host class, and the spread is
real.** Every checksum matched on every platform in both trees, so
none of these measures a different computation.
md5 of 16 MiB: host 0.026 s against guest 0.07 to 0.08 s, which is
about **3x**.
A tight integer loop of 30 M iterations: host 854.1 Mops/s against
guest 274.7 Mops/s, which is **3.1x**.
A dependent double chain: host 708.8 Mops/s against guest
78.4 Mops/s, which is **9.0x**.
xorshift32 with double accumulation and FNV mixing, 30 M
iterations: host 721.4 to 754.8 Mops/s against guest 31.4 to
35.3 Mops/s, which is about **21x**.
**A document in that corpus states "20-25x" as its decision-table
speed row and repeats it in its recommendation**, from the last
measurement alone. Both of its own numbers are right and they
measure different things.
Two of the four trees already say so. One writes that any
single-number multiplier is "a claim about a benchmark and a
moment, not about emulation". The other files it as an open
question and names the closure test.

## Approach

Adopt that closure test rather than inventing one: integer,
syscall, memory-bandwidth and I/O workloads, reported
as a distribution rather than a point, with same-day native and
chroot controls taken on the same host in the same run.
Compilation is a named gap, not a fifth row: the guest
carries no toolchain and has no network to fetch one, so no
compiler runs inside it. Carrying a static compiler into the
extras archive is future work; until then the spread rests on
the four classes one binary can cover on all three platforms.
Every row prints a checksum and the run is refused if two
platforms disagree, because a platform that computed something else
must say so rather than look fast.
podvm quotes the **range and the workload**, never a single
figure: the four-part diagnostic [cli.md](cli.md) T-0805 defines
has room for it.

## Decision

**podvm never prints a bare multiplier.** Where the machine tier
is selected the banner names the workload class and the measured
range for it, or it names nothing. **Rejected:** carrying the
"20-25x" figure as a default, which is a real measurement of
somebody else's benchmark on somebody else's host and would be read
here as a property of emulation.

## Prove

`./experiments/154-tcg-workload-spread.sh` prints one row per workload class with its checksum and its ratio, and exits 1 if any two platforms disagree on a checksum

## Done

**Done 2026-09-22.** `experiments/154-tcg-workload-spread.sh` exits 0
             on a lane-built binary: 14 driven, 0 mismatches
             (`experiments/results/tcg-workload-spread.txt`). One static
             binary per class runs on all three platforms, medians of three
             runs: int host 0.153 s, chroot 0.155 s (1.0x), guest 1.136 s
             (7.4x); syscall host 0.267 s, chroot 0.270 s (1.0x), guest
             3.060 s (11.5x); memory host 1.094 s, chroot 1.118 s (1.0x),
             guest 1.588 s (1.5x); file I/O host 0.087 s, chroot 0.092 s
             (1.1x), guest 0.453 s (5.2x). Every checksum agrees on every
             platform, so no platform computes a different thing. The chroot
             tier costs nothing measurable here (1.0 to 1.1x on all four
             classes). The TCG spread runs 1.5x (memory) to 11.5x
             (syscall): syscall-heavy payloads pay most, and no single
             multiplier describes the tier. That confirms the Decision: the
             banner names the class and its range, never a bare figure.
             Conditions: lane base `rust:1.98.1-bookworm`, host kernel
             7.2.0-WSL2-STABLE, qemu 7.2.22 with
             `-M pc,acpi=off -m 256 -accel tcg,thread=multi`, gcc 12.2.0
             with `-O2 -static`, the pinned image and kernel above. The
             guest file-I/O leg runs against initramfs (RAM): no disk
             device passes to qemu, so that row compares filesystems, not
             disks. Two notes stay open: an `io error=` line counts as a
             run in section 2 while section 4 still refuses it
             (report-internal only, the exit stays 1), and the conditions
             block does not repeat the qemu flags or CFLAGS (both pinned
             in the script). The results file was recovered from the kept
             job transcript: the run left no `PODVM_ARTIFACTS`, so the raw
             per-run logs stayed in the guest job directory. A measurement
             job always names `PODVM_ARTIFACTS`.

**Partial, 2026-09-25.** Issue 53 reopens this entry on its own
two notes: an `io error=` line counts as a run in section 2 while
section 4 still refuses it (report-internal only, the exit stays
1), and the conditions block does not repeat the qemu flags or
CFLAGS. Make section 2 count an `io error=` line the way section
4 does, or say in both why not, and repeat the flags in the
conditions block. Fix area is the measurement script with
`experiments/results`. Risk if wrong is a reader adding two
numbers that should agree and getting a total that does not.
Prove is the re-driven `154` with both tallies agreeing and the
flags in the conditions.

**Done 2026-09-26.** `experiments/154-tcg-workload-spread.sh`
exits 0 on the lane (`rust:1.98.1-bookworm` job container in
`wsl-toolkit-podvm`, host kernel `7.2.0-WSL2-STABLE`, lane-built
musl release binary): 14 driven, 0 mismatches
(`experiments/results/tcg-workload-spread.txt`). Section 1 now
counts `^workload=` lines requiring 3, exactly like sections 2
and 4, so an `io error=` line beside a zero exit can no longer
pass one tally and fail the other; the tallies agree by
construction. The conditions block prints the pinned
`QEMU_FLAGS` (`-M pc,acpi=off -m 256 -nographic -no-reboot
-accel tcg,thread=multi`) and `BENCH_CFLAGS` (`-O2 -static`)
beside the invocations that use them, so a re-drive that
changes a flag cannot silently compare against this report.
Rows: int host 0.155 s chroot 0.148 s (1.0x) guest 1.168 s
(7.5x); sys host 0.288 s chroot 0.257 s (0.9x) guest 3.093 s
(10.7x); mem host 1.131 s chroot 1.106 s (1.0x) guest 1.557 s
(1.4x); io host 0.094 s chroot 0.095 s (1.0x) guest 0.457 s
(4.9x). Every checksum agrees on every platform. The chroot
tier still costs nothing measurable (1.0x or better on three
classes, 1.0x on the fourth). The TCG spread on this run is
1.4x (memory) to 10.7x (syscall), confirming the Decision
again: no single multiplier describes the tier.

# T-1313: Every experiment fetch carries its own ceiling, and a stalled origin proves it

**Source:** `TODO/machine.md` T-1304 residual; `experiments/146-podvm-initramfs.sh:153`,
  `experiments/147-podvm-exec.sh:119`, `experiments/152-nix-acceptance.sh:94`
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

Three experiment fetches wait on the network with no ceiling:
the kernel fetch in 146 and 147 (`curl -fsSL`, no `--max-time`,
no `timeout` wrapper) and the nix tarball fetch in 152. A
stalled mirror turns any of the three into a hang no clause
names. [RULES.md](RULES.md) section 8 gives every
network-touching command a timeout, and podvm inherits that as
a product requirement; the project's own scripts are not exempt.

## Premise

Every OTHER wait in 146/147 is already bounded (146 boots under
`timeout BOOT_TIMEOUT`, 147 carries boot, command and handshake
deadlines), and the tree already bounds fetches both ways:
`timeout 300 curl` in `experiments/290-microvm.sh:91` and
`--max-time 60` in `scripts/common/mine-repo.sh:416`. The fix is
one flag per fetch, not a new mechanism.
`experiments/280-insecure-registry.sh:287,291` needs no change:
loopback health polls inside retry loops, where the loop is the
bound.

## Approach

`--max-time` on all three fetches, default 60, env-overridable
per script (`PODVM_146_CURL_TIMEOUT` and kin, following the
`BOOT_TIMEOUT` pattern already in 146/147) for a slow mirror.
A stalled-origin clause in 146 proves the bound bites: a
localhost server that accepts and never answers, fetched with a
2 s ceiling, must exit 28 inside 10 s. A bound nobody drove red
is a comment, not a ceiling. Changing 146 re-drives T-1303's
evidence and changing 152 re-drives T-1111's, so all three
scripts re-drive green in the same change.

## Decision

Recommendation: `curl --max-time`, not the `timeout` wrapper.
The ceiling travels with the transfer rather than with the
process, and 146 already gates on `curl`. Ruled out: leaving
152 out because its re-drive is heavy (that leaves the heaviest
fetch unbounded, which is the one that most needs the ceiling).

## Prove

`./experiments/146-podvm-initramfs.sh` exits 0 on a lane-built binary with the stalled-origin clause green

## Done

**Done 2026-09-22.** `--max-time` on all three fetches, default 60,
             env-overridable per script (`PODVM_146_CURL_TIMEOUT`,
             `PODVM_147_CURL_TIMEOUT`, `PODVM_NIX_CURL_TIMEOUT`),
             with the ceiling in each conditions block. 146 gains clause 6:
             a localhost python server that accepts and never answers,
             fetched with a 2 s ceiling under `timeout 10`, exits 28. All
             three re-drive green in this change: 146 exits 0 on a
             lane-built binary with clause 6 green
             (`experiments/results/podvm-initramfs.txt`), 147 exits 0 on a
             lane-built binary with every status distinct
             (`experiments/results/podvm-exec.txt`), and 152 exits 0 on the
             Windows host against host podman 6.1.2 with all seven rows
             green (`experiments/results/nix-acceptance.txt`). T-1303's and
             T-1111's evidence stand re-driven. Two findings belong to the
             driving, not the code: two `run-in-base.sh` jobs from one
             checkout stage through one job file, so both drove 146 while
             one was asked for 147 (recorded as the eighth trap in
             [`../docs/containers.md`](../docs/containers.md); 147 was
             re-run alone), and a measurement job always names
             `PODVM_ARTIFACTS` (146's binary rode home that way and drove
             152 on the host). One pre-existing wart, untouched: the
             subject prints `/bin/sh: 18: echo: echo: I/O error` where
             `grep -qm1` closes the pipe early; every row stays green.

# T-1568: Port `experiments/145-podvm-parity.sh` to `podvm-parity`

**Source:** `refactor/06-entries/T-R005.md`; `TODO/INDEX.md:55`;
  `experiments/145-podvm-parity.sh`; `TODO/machine.md` T-1302
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

The help parity proof is shell. The pure half asserts that
`podvm --help` and `podvm --help` list one set of verbs, and
that half becomes a unit test; the live-payload rows stay
driven, by the binary the same way the script drove them.
Nothing here pulls an image.

## Premise

The exit codes are data, read out of the binary like the
script reads them out of the exit-codes helper: a case the
table does not carry is a failure to read it, never a guess.
The name routes on the basename of argv[0], so a copy named
`podvm` drives exactly like the script's symlink, portably.

## Approach

Port the proof to binary `podvm-parity` with no
dependencies, parsing the parity and exit-code answers
in-process instead of `jq`. Keep the experiment path as a
compat shim that execs the binary, so T-1302 keeps its path.

## Decision

The script keeps its path and its exit codes; the binary
owns the clauses, the copy it stages, and the report.

## Prove

`cargo test -p podvm-measure` green in the lane; the proof
drives the shipped binary; `./target/release/podvm-gate`
exits 0.

## Done

**Done 2026-10-01.** The `podvm-measure` crate carries `podvm-parity`
and `podvm-workload` with no dependencies, and both experiment
paths stay as exec shims. Lane proof
([podvm-crate-proof](../experiments/results/podvm-crate-proof.txt)):
unit tests 3 and 4 passed; retired script and shim both exit 1 over
the same CLI with identical counts (14 driven, 5 mismatches);
verdicts agree retired-vs-binary; both shims reach their binaries;
clippy and fmt clean. Plant
([transcript](../experiments/results/podvm-crate-plant.txt)): unknown
flags exit 2, an unreadable exit-code table exits 2, the median unit
proof holds. Qualification: chroot rows intermittently report short
counts with rc 0 while checksums agree where runs complete, and the
guest half never reaches its done marker in the lane; both behaviours
are environmental and identical retired-vs-binary, and stay owned by
T-1302 and T-1308. The record gate exits 0 on the landed tree.

# T-1569: Port `experiments/154-tcg-workload-spread.sh` to `podvm-workload`

**Source:** `refactor/06-entries/T-R005.md`; `TODO/INDEX.md:55`;
  `experiments/154-tcg-workload-spread.sh`; `TODO/machine.md` T-1308
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

The workload spread measurement is shell. One payload binary
per class runs on three platforms, so equal checksums are the
control that every platform computed the same thing. It moves
into the `podvm-measure` crate beside `podvm-parity`.

## Premise

The pins are the contract: the image ref, the kernel URL and
hash, the qemu flags, and the payload flags print in the
conditions. The guest assembly is ported, not shelled out
to: the base is a `find`/`cpio` pipeline driven without a
shell, and the extras archive is a byte-exact newc writer. A
median of fewer than three runs is a wrong number, not an
approximation.

## Approach

Port the measurement to binary `podvm-workload` with
no dependencies. Keep the experiment path as a compat shim
that execs the binary, so T-1308 keeps its path.

## Decision

The script keeps its path, its pins, and its exit codes; the
binary owns the runs, the assembly, and the rows.

## Prove

`cargo test -p podvm-measure` green in the lane;
`./target/release/podvm-gate` exits 0.

## Done

**Done 2026-10-01.** Alongside `podvm-parity`, the dependency-free
`podvm-workload` binary joined the `podvm-measure` crate, and
T-1308 keeps its path through an exec shim. Lane proof
([podvm-crate-proof](../experiments/results/podvm-crate-proof.txt),
section 5, rows in
[tcg-workload-spread](../experiments/results/tcg-workload-spread.txt)):
the workload drives to a verdict (exit 1, 6 driven, 6 mismatches)
with the pins printed in the conditions; host and chroot checksums
agree where runs complete. Qualification: chroot int and sys rows run
short intermittently with rc 0, and the guest half never reaches its
done marker in the lane; both are environmental, identical
retired-vs-binary, and stay owned by T-1308. The record gate exits 0
on the landed tree.

# T-1606: Repoint all 47 `references/` citations before deleting the corpus

**Source:** End-state point 3; `refactor/DEFERRALS.md` section 3;
  `TODO/reference-map.md`; `crates/podvm-gate/src/main.rs`
  `check_tree`
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

`references/` is 46 repositories and 168 MB of other
people's source, tracked in this repository and cited 47
times from `TODO/reference-map.md` and the live documents.
The end state calls for deleting it. Deleting it today turns
the record gate red, because `check_tree` reads every cited
path and line and fails when one does not resolve.

## Premise

The corpus is evidence, not dead weight: every citation is a
recorded source and licence decision, and the gate validates
that each cited line still exists. Removing the corpus
without repointing would delete the evidence and the
validation together, and the gate would catch the loss only
as an unresolved link rather than as a missing decision.

## Approach

Keep `references/` for now and repoint first. Each of the
47 citations moves to podvm's own source or is dropped
with a recorded reason, and the gate stays green through the
move rather than after it. File the repoint as its own
reviewable batch, then delete the corpus as a separate
change once the gate is green without it. Do not delete
first and fix citations after: that is a red tree in the
middle.

## Decision

Repoint then delete, on the operator's answer of
2026-10-02 that `references/` stays and the repoint is filed
as work. The corpus is retained deliberately until this
entry closes, and its retention is a decision with a
clearing condition rather than an omission.

## Prove

`grep -rn "references/" TODO/ docs/` returns no citation
that `check_tree` resolves outside the corpus, or every
remaining hit is recorded with its reason; `./target/release/podvm-gate`
exits 0 with `references/` still tracked; after the
deletion lands, the gate exits 0 with the corpus absent and
`git status` shows no tracked file referencing it.

## Done

**Done 2026-11-06, under a new ruling.** The operator ruled on
2026-11-06 that the corpus leaves the live tree and that each reference is
tracked in a GitHub issue with the label `reference` instead. That replaces
the repoint above: the citations stay as written and are checked against a
manifest. The 46 issues are #132 to #192; `references/README.md` maps each
tree to its issue and records the state of its upstream.

`references/MANIFEST.tsv` lists the 7,974 files of the 46 trees with their
line counts, read from the blobs of commit `452d792`, and counted as
`count_lines_bytes` counts them. `crates/podvm-gate/src/main.rs` resolves
each `references/` citation against it: the `path:line` citations of
`check_tree` and of the TODO pass (`corpus_cite_problem`), the bare names
(`corpus_names`), and the trees of the reference map. An empty or missing
manifest is its own problem. Plant 6 now expects "and the map does not name
it", and the new plant 6b cites a corpus path the manifest does not list and
turns the gate red with "MANIFEST.tsv lists no such file".

The two bindings above are cleared. The template notice is now a tracked
file, `docs/notices/Azathothas__TEMPLATE-LICENSE.txt`, which
`THIRD_PARTY.md` links. The 155 mechanism citations resolve through the
manifest, so no podvm-side finding has to be written before the deletion.
Three experiments read corpus files at run time
(`experiments/20-enter-target.sh`, `experiments/80-interposer-abi.sh`,
`experiments/100-interpose-symbols.sh`); each now reads them from commit
`452d792` when the tree is absent. `.gitattributes`, `.gitignore` and
`.github/dependabot.yml` drop their corpus rules, and
`docs/methodology/references.md` states the new method.

Proof: with `references/` holding only `MANIFEST.tsv` and `README.md`,
`./target/release/podvm-gate` exits 0 at `corpus=46`, and `podvm-plant`
reports plants 6 and 6b caught. The last clause of the Prove, "no tracked
file referencing it", is superseded by the ruling: the citations into
`references/` stay by design.

**Partial 2026-10-02, and the entry's "47" was the wrong number twice.**
The reference map is repointed; the rest of the corpus is not freed, and
the clause cannot be met as written.

`grep -rn "references/" TODO/ docs/` returns 198 hits outside
`docs/history/`, and 156 of them are in superseded records that
`docs/methodology/history.md` requires be kept verbatim. Of the rest,
about 155 are `path:line` citations into third-party **source**, spread
across seventeen `TODO/*.md` files, and they resolve through
`check_document_state`. Repointing those is not a rewrite: each one
records a mechanism podvm adopted, and the honest move is to write the
finding into podvm's own record first and cite that. That is roughly an
order of magnitude larger than what this entry scoped, and it is the
work the entry should have been scoped to.

What was done. `TODO/reference-map.md` now states each licence
determination as a self-contained sentence with the file it was read
from, so the decision no longer needs the captured bytes; the orphan
pg-toolkit row, which sat in a stray one-row table after a blank line,
is merged into the main table, which is what `corpus=46` checks. Each
of the nine captures with no top-level licence file now says so instead
of implying one was read. `git status --porcelain references/` is empty:
no file under the corpus was touched, and the corpus stays tracked.
`./target/x86_64-pc-windows-msvc/debug/podvm-gate.exe` exits 0 at
`corpus=46`.

**Two corrections to the entry's premise, both measured on disk.** `ls
-d references/*/` is 46, not 47; the map held 46 rows plus one orphan,
and a markdown accident rather than a 47th citation. And none of them
ever cited a line of source: every one resolved to `tree/LICENSE`,
`tree/COPYING`, a manifest line, or the repository API capture, which
are licence determinations and carry no mechanism. So the instruction to
move each citation to podvm's own source has no answer for any of the
47, because nothing in `crates/` carries "fakeroot is GPL-3.0".

**The corpus cannot be deleted while the notice stays.** `THIRD_PARTY.md`
links `references/Azathothas__TEMPLATE/tree/LICENSE` as the retained
0BSD notice, and a licence obligation needs the notice as a file. That
citation is recorded, with its clearing condition, as the one binding
the corpus by licence rather than by evidence. The clearing condition
for the whole entry is therefore not "the 47 are moved": it is all the
`path:line` mechanism citations given a recorded podvm-side finding,
plus a licence decision on the template notice.

An attempt worth recording, because it cost a gate run: stripping the
`references/` prefix from the map's Tree cells turned the gate to 49
problems. The corpus registry at `crates/podvm-gate/src/main.rs` reads
that column to find every on-disk tree, so the path is load-bearing
infrastructure and not decoration.

# T-1626: Record that `149` clause 6 has no Rust arm and stays shell pending the guest fixture

**Source:** `refactor/recon-c.md:173`;
  `refactor/06-entries/PLAN.md:124`
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

Clause 6 of this script shells to another script under a
1500-second bound. No Rust arm exists, so the script is not
deletable and the tree does not say why.

## Premise

The other clauses of `149` are converted and their tests are
named in the source. This clause is the exception and it is
the one a reader counts when deciding whether the script is
finished.

## Approach

Record the clause, its bound, and the guest fixture it
waits on. Name the entry that owns the fixture.

## Decision

Record against the current guest entries rather than
opening a new one, so the gap has one owner.

## Prove

`grep -n "149-podvm-non-goals" TODO/machine.md` names clause
6 and the entry that clears it.

## Correction

**Recorded 2026-10-02.** Clause 6 of
`experiments/149-podvm-non-goals.sh:183-193` has no Rust arm and the
script is not deletable. The clause tests `[ -x
"$REPO/experiments/361-guest-usernet.sh" ]`, then runs that script
under `timeout 1500` with `PODVM_BIN` exported, writes its output to
`$WORK/361.log`, and appends the whole of it to the report on failure.
It owns the exit code and nothing else, so a red 361 reads here as a
missed promotion rather than a stance regression, which is what the
clause's own comment says. Clauses 0 through 5 are the converted
half: they read `podvm probe --json` and its stderr evidence, and
their tests are
`crates/podvm-probe/src/nongoals.rs:252-318` (five tests, `mod tests`
at `:227`) and `crates/podvm-probe/src/report/tests.rs:312` and line 1087 at `17569d355192`.
The audit calls the clause a claim about a different script
(`refactor/01-audit/group-9.md:117`), and the ledger keeps 149 at
SPLIT and 361 at KEEP-SHELL
(`refactor/06-entries/verdict-ledger.tsv:15` and `:65`).

The fixture clause 6 waits on is a booting guest, and no Rust test in
the tree builds one. `experiments/361-guest-usernet.sh` pulls the
pinned alpine image through the binary, fetches the netboot kernel and
its modloop against their pins, assembles the base and extras
archives, and drives `qemu-system-x86_64` with
`-netdev user,id=u0,hostfwd=udp::$HPORT-:$GPORT`
(`experiments/361-guest-usernet.sh:293-299`) so a token crosses guest
to host and a reply is forwarded back. The only Rust in this tree that
starts an emulator is `crates/podvm-measure/src/workload/drive.rs:323`, and
it runs TCG with a serial console and no forwarding, so it cannot
stand in for the fixture.

⛔ **T-1306 owns the fixture, and it is the entry that clears it.** Its
Done record at line 606 above is what built 361 and what carries its
pins, its result file and its conditions. The clause is removed only
when that entry's guest path has a Rust arm, which is new work and
not this entry's. The one thing that would remove the clause sooner is
a Rust guest-networking fixture, and
`refactor/06-entries/PLAN.md:154` states the shape such work takes: a
Rust fixture first, as its own wave-0-adjacent entry.

⚠ **One correction to the source above.** The plan's row for the
`149` script at `refactor/06-entries/PLAN.md:124` cites
a file nongoals.rs in `crates/podvm-supervise/src/` <!-- known-absent --> with
a line range. That path was never on disk.
`crates/podvm-supervise/src/` holds `launcher.rs`, `lib.rs` and
`table.rs` and no non-goals module. The tests are in
`crates/podvm-probe/src/nongoals.rs`, and the six row names they
assert are hard-coded at `experiments/149-podvm-non-goals.sh:95-100`.

## Done

**Done 2026-10-02.** The entry records that clause 6 of
`experiments/149-podvm-non-goals.sh:183-193` has no Rust arm while clauses
0 through 5 are converted and tested at
`crates/podvm-probe/src/nongoals.rs:252-318` and
`crates/podvm-probe/src/report/tests.rs:312` and line 1087 at `17569d355192`. Clause 6 runs
`experiments/361-guest-usernet.sh` under `timeout 1500` and owns that exit
code alone, so the `149` script is not deletable. The fixture is a booting
guest with UDP forwarding (`experiments/361-guest-usernet.sh:293-299`), no
Rust test builds one, and T-1306 owns it: its Done record at line 606 at `98112cb974e3`
built 361 and the ledger keeps 149 at SPLIT and 361 at KEEP-SHELL
(`refactor/06-entries/verdict-ledger.tsv:15` and `:65`). One correction to
the cited source: `refactor/06-entries/PLAN.md:124` names
a file nongoals.rs in `crates/podvm-supervise/src/` <!-- known-absent -->, a path
never on disk. The
proof is `grep -n "149-podvm-non-goals" TODO/machine.md`, now returning 9
matching lines.

# T-1656: MicroVMs: a fast disposable guest from an OCI image, on KVM or TCG

**Source:** issue 168; #193; the owner's ruling of 2026-11-06;
  A-V-08, G-02 of PodUtils/podcrates#39
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

The owner's scope says podvm will "quickly create full on
microvms". `podvm run --podvm-tier=machine` probes the tier and
then refuses: running a guest from `run` is not wired. sand-net
booted a QEMU `microvm` machine from an OCI image and returned
the exit status of one command.

## Premise

`enter_machine` (`crates/podvm/src/tier.rs:112`) assesses the
machine profile and exits 125 with "running a guest arrives
with TODO/machine.md T-1303 and T-1304" (`tier.rs:138-141`).
T-1303 builds the initramfs from an extracted rootfs with an
appended console archive, and T-1304 is the serial exec
protocol with a nonce; both closed on experiments, not on the
`run` path. The TCG cost is 3x to 21x (T-1308). User-mode
networking already carried a guest in
`experiments/361-guest-usernet.sh:299`. The issue names the
podcrates crate `pod-microvm` (podcrates wave M7, PodUtils
podcrates issue 3).

## Approach

Wire `run --podvm-tier=machine` to boot a guest. Cache the base
archive by image digest and append only the per-run archive
(`/init`, the project, `resolv.conf`). Pin a small virtio-mmio
kernel by digest. Count boots for each machine flag set and
record which flags boot reliably. Give the guest QEMU
user-mode networking. Return the exit status through the
T-1304 markers. Carry `/workspace` back through 9p
(`-virtfs local`) or a userland block image, else say it is a
copy. Separate stdout and stderr on a second serial or
virtio-console port. Measure cold and warm time to the ready
marker under KVM and under TCG. Build on `pod-microvm` once
podcrates releases it, and do not wait for it.

## Decision

The banner names the boundary: the emulator process under TCG,
never hardware. One boot proves nothing about the next: the
acceptance counts twenty. vsock needs `/dev/vhost-vsock`, so
the second channel is a serial or virtio-console port. The
owner lifted the KVM deferral on 2026-11-09 (`docs/decisions.md`). A
guest runs under KVM where `/dev/kvm` opens, and the TCG leg is the
proof where it does not.

## Prove

`cargo test -p podvm` exits 0 with tests for the archive cache
key and the exit marker parse.
`sh experiments/412-microvm-boot.sh` exits 0 on a TCG host:
`podvm run --podvm-tier=machine IMAGE sh -c 'uname -r; exit 7'`
prints the guest kernel and exits 7, twenty boots in a row
reach the command, a second run reuses the base archive, the
guest fetches a URL through the host's loopback proxy, and a
file written to `/workspace` is on the host or the run says it
is a copy. A run that asks for KVM, with `/dev/kvm` closed to the user,
refuses by name and does not boot under TCG.

## Correction

**Filed 2026-11-06.** Quoted from issue 168, measured on an 8 vCPU Incus
guest with `/dev/kvm` and QEMU 10.0.13:

```text
qemu-system-x86_64 -enable-kvm -M microvm,rtc=on,pit=off,pic=off -cpu host
  -m MEM -smp 1 -nodefaults -no-user-config -nographic -serial stdio -no-reboot
  -kernel vmlinux -initrd initrd -append "console=ttyS0 earlyprintk=serial,ttyS0
  reboot=k panic=1 tsc=reliable sand.cmd=BASE64 ..."
F15: virtkit 6.18 under -M microvm,rtc=on crashed (divide error in
     kmem_cache_init_late) or hung in 5 of 6 boots; with pit=off,pic=off and
     tsc=reliable, 24 of 24 booted; which setting matters was not isolated
F16: console=ttyS0 alone printed nothing; earlyprintk=serial,ttyS0 gave all
memory at least 512 MiB; timeout 600 s; exit 7 came back as 7
limits: no shared directory, so /workspace writes never return; stdout and
     stderr merged on one serial line; no stdin
not built: Firecracker, Cloud Hypervisor (same kernel boots on QEMU
     microvm), Kata (973 MB bundle), microsandbox and smolvm (need /dev/kvm)
```

**Amended 2026-11-09.** The asks A-V-08 and G-02 of PodUtils/podcrates#39
(COORD-015, a message from a peer session) want a microVM from an OCI image
through `run`, KVM for a user in the group `kvm`, and a unit kind for each
label with no fallback to a weaker kind. The Approach holds the microVM
through `run`. Two clauses are new. A run that asks for the machine tier
never falls back to a rootfs tier. A run that asks for KVM never falls back
to TCG: when the user cannot open `/dev/kvm` for read and write, the run
refuses by name, and the message names the group `kvm`. The spelling of the
request for KVM is the implementer's choice, recorded in this entry. The
Decision text about the KVM deferral is corrected in place, because the
owner lifted the deferral.

**Amended 2026-11-10, for podrunner.** The podrunner design review (the
owner's design review of PodUtils/podcrates#47; the ruling "podrunner",
2026-11-10; SPEC sections 6.6, 9.1, 10.1 and its question DR-5) uses a microVM
as the only unit that serves an untrusted job. Five clauses are new.
First, a guest can run with no network device and one host channel, a Unix
socket on the host bridged to a guest port (a virtio-console or serial
port; vsock where `/dev/vhost-vsock` opens), so a host broker is the only
way out. Second, the files that the caller stages for the guest (the
credential of the runner, PodUtils/podrunner#6) reach the guest's tmpfs,
and no per-run archive on disk keeps them after the boot. Third, a volume on this
tier is read-only 9p or a block image where the caller asks for read-only.
Fourth, `--timeout` and `rm -f` end the emulator, and no emulator stays
after the run (`AGENTS.md`, section 2). Fifth, the report of T-1695 names
the boundary (`kvm` or `tcg`) and the boot id of the guest. The acceptance
adds a guest that runs `--version` of a glibc .NET payload. The KVM leg
runs where `/dev/kvm` opens (T-1682). The position of this entry in the
work order stays as it is: if the owner answers DR-5 with "wait", this
entry blocks the `untrusted` tier of podrunner.

**Amended 2026-11-11, by the owner's answers to DR-5 and to its place.**
podrunner builds no microVM driver of its own: it waits for this entry, and
its `microvm` unit kind is an adapter over podvm (DR-5, PodUtils/podrunner#5,
relayed by PodUtils/podcrates#56). The owner answered "podrunner needs
first" for the place of this entry: it comes after the runner fixes on the
userland rung and after T-1682, before T-1652 (`TODO/PROGRESS.md`, item
3). T-1717 and T-1718 (incus) come after it.

The effort of T-1656 was XL before call C17 of `docs/decisions.md`; pod-todo has no XL.

## Done

**Done 2026-11-11.** Each clause of the Prove has a recorded run, as the
paragraphs below give: `cargo test -p podvm` with the tests of the cache
key and the marker parse; `PODVM_412_MIRROR=1 sh
experiments/412-microvm-boot.sh` exits 0 under TCG
([the run](../experiments/results/microvm-boot.txt)) with `uname -r; exit
7`, 20 of 20 boots, the cached base archive, the fetch through the host's
loopback proxy, `/workspace` as a copy that the run names, stderr apart,
stdin, and the refusal of a KVM ask with no `/dev/kvm`; under KVM on a
hosted runner a run takes about 0.6 s (kvm.yml run 42973225343). The
banner names the boundary under TCG. The `microvm` machine type, a shared
`/workspace` and an interactive stdin, which the Prove does not ask for,
are T-1723.

**Partial, 2026-11-11.** `run --podvm-tier=machine IMAGE CMD` boots a
guest (`crates/podvm/src/machine/guest.rs`, `crates/podvm/src/run/machine.rs`).
The rootfs becomes a `newc` base archive, cached in the store by the
manifest digest and a format number; each run copies it and appends a run
archive with `/podvm-init` and the console nodes. QEMU (`-M pc,acpi=off`,
`-no-reboot`, user-mode NIC) boots the pinned `vmlinuz-virt` of Alpine
3.22.6, which podvm fetches and checks against its SHA-256
(`crates/podvm/src/machine/guest/kernel.rs`). The exit code comes back
through markers with a nonce of 128 bits. KVM where `/dev/kvm` opens, TCG
elsewhere; `PODVM_MACHINE_ACCEL=kvm` refuses by name with no fall back
(call C16). `cargo test -p podvm` passes with the tests of the cache key,
the archive bytes, the accelerator rule, the marker parse and the init
quoting. `PODVM_412_MIRROR=1 sh experiments/412-microvm-boot.sh` exits 0
on the cloud host under TCG ([the run](../experiments/results/microvm-boot.txt)):
`uname -r; exit 7` prints `6.12.110-0-virt` and exits 7, a second run takes
the base archive from the cache, 20 of 20 boots reach the command (48 s,
about 2.4 s for each), and the KVM ask refuses with 125.

The guest network, the same day: the pinned kernel keeps `virtio_net` in
a module. `boot/initramfs-virt` of the same archive carries
`failover.ko`, `net_failover.ko` and `virtio_net.ko`, uncompressed; podvm
takes the three from it, each checked against its own SHA-256, and keeps
them in the store. The run archive carries podvm itself and the modules;
`/podvm-init` runs `podvm guest-net`
(`crates/podvm/src/machine/guest/net.rs`), which loads them with
`finit_module(2)`, configures `lo`, `eth0` (10.0.2.15/24) and the default
route through 10.0.2.2 with ioctls, and writes `/etc/resolv.conf`
(10.0.2.3). So no tool of the image is needed. Clause 5 of experiment 412
passes: `-e http_proxy=http://10.0.2.2:PORT` sends busybox wget to a
stand-in proxy on the host's loopback, which answers the guest.

Measured and left: Firecracker's CI kernel 6.1.102 (virtio-mmio and
virtio-net built in) for `-M microvm` did not boot under TCG. With
`pit=off,pic=off` it hung after "ACPI: Core revision"; with the PIT on and
ACPI it stopped in `kmem_cache_init_late` with a divide error (F15 of
issue 168); with ACPI off it booted, but it found no virtio-mmio device,
because it has no `CONFIG_VIRTIO_MMIO_CMDLINE_DEVICES`. `tsc_early_khz`
and `lpj` did not help. The machine stays `-M pc,acpi=off`.

`/workspace`, the same day: on the machine tier `run -v HOST:GUEST`
copies the host tree into the run archive at GUEST
(`Newc::tree_at` in `crates/podvm/src/machine/guest/cpio.rs`), and the run
says on stderr that the volume is a copy whose writes do not return to
the host, as the Prove allows. The 9p modules are not in
`initramfs-virt` (only in the xz modloop), and `virtiofs.ko` needs a
`virtiofsd` on the host, so a shared directory waits. Clause 6 of
experiment 412 passes: the guest reads a host file in `/workspace`, the
run names the copy, and the guest's write is not on the host.

stderr, the same day: a second serial port (`ttyS1`) is a socket
chardev with `server=on,wait=on` under the temporary directory, so QEMU
starts the guest only when podvm has connected; `/podvm-init` sends the
command's stderr there, and podvm copies it to its own stderr without the
tty's `\r` (`crates/podvm/src/machine/guest/stderr.rs`). Clause 7 of
experiment 412 passes: `echo out; echo err >&2; exit 4` gives `out` on
stdout alone, `err` on stderr, and exit 4.

stdin, the same day: where podvm's stdin is a pipe or a file, podvm reads
it (at most 64 MiB) into the run archive as `/podvm/stdin`, and
`/podvm-init` gives it to the command; else the command reads
`/dev/null`. A terminal does not reach the guest, so no interactive
stdin. Clause 8 of experiment 412 passes: 100000 random bytes give the
same SHA-256 in the guest.

Times under KVM: kvm.yml run 42973225343 ran experiment 412 on a hosted
runner ([the transcript](../experiments/results/microvm-boot-kvm.txt)):
the first run, with the kernel fetch and the base archive, took 3 s; 20
runs in a row took 12 s, about 0.6 s from `run` to the exit code; under
TCG on the cloud host the same 20 took 48 to 59 s.

Remaining then: the `microvm` machine type (Firecracker's kernel did not
boot under TCG; under KVM not tried); a shared `/workspace` (9p or
virtiofs); an interactive stdin. They are T-1723.

# T-1682: A `kvm.yml` workflow that runs the machine tier's Linux guest on a hosted runner

**Source:** the migration of 2026-11-06 to cloud sessions; `TODO/RULES.md:140`
  (the KVM deferral lifted); `experiments/392-kvm-guest.sh:1`;
  `crates/podvm/src/tier.rs:112`;
  A-V-08 of PodUtils/podcrates#39
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

The KVM proof of the machine tier has run only on the
operator's host. One run there left an emulator that SIGKILL
did not remove, and the host failed later. A cloud session
has no `/dev/kvm` (issue 114). No workflow runs the Linux guest
under KVM, so the KVM leg has no place to run that cannot harm
a host.

## Premise

GitHub's hosted Linux runners expose `/dev/kvm` to a job that
enables it with a udev rule; this is a documented runner
property, not measured here. The KVM guest experiment is
`experiments/392-kvm-guest.sh`. The machine tier's entry point
is `enter_machine` (`crates/podvm/src/tier.rs:112`). The
owner lifted the KVM deferral of 2026-10-02 on 2026-11-09
(`TODO/RULES.md:140`, `docs/decisions.md`).

## Approach

Add `.github/workflows/kvm.yml`, dispatched by hand. It checks
for `/dev/kvm`, builds podvm, runs the Linux guest experiment
with a job timeout and the T-1609 watchdog, and uploads the
transcript. A missing `/dev/kvm` exits 2, not red as denied.

## Decision

The owner lifted the deferral on 2026-11-09, so a session can add and
run the workflow. A hosted runner is the first choice over any
session host.

## Prove

`gh workflow run kvm.yml` starts a run whose guest experiment
exits 0, with the transcript saved under
`experiments/results/`, and `./target/x86_64-unknown-linux-musl/release/podvm-gate`
exits 0 with the result cited.

## Correction

**Blocked 2026-11-06, cleared 2026-11-09.** The blocker was the KVM
deferral of 2026-10-02 (`TODO/RULES.md` section 11). The owner lifted it
on 2026-11-09 (`docs/decisions.md`, row "KVM"). Nothing blocks this entry.

**Amended 2026-11-09.** The ask A-V-08 of PodUtils/podcrates#39 (COORD-015,
a message from a peer session) names KVM for a user in the group `kvm`. This
entry proves KVM on a hosted runner, where the udev rule gives the job
access to `/dev/kvm`. The clauses do not change. The Status moves from
`blocked` to `open`, because the deferral is lifted.

## Done

**Done 2026-11-11.** `.github/workflows/kvm.yml` (dispatched by hand) gives
the job `/dev/kvm` with a udev rule and a `chmod` (a job without it exits
2 before any guest), installs `qemu-system-x86` alone, and runs
experiment 390 with `PODVM_390_WANT_KVM=1`: the run must name the `kvm`
accelerator, which `podvm machine ssh` now prints on stderr. The job fails
where an emulator stays after the run, and it uploads the transcript.
Run 42972037125 at `aa25ab2` is green
([the transcript](../experiments/results/machine-ssh-kvm.txt)): the
guest booted under KVM, ran the command with exit 0 as root, passed exit
42 through, and left no process and no run directory. Six earlier runs
found the steps: no `/dev/kvm` mode at first; `qemu-user-static` failed
to install; and the guest's dropbear refused the key with "Permission
denied (publickey)", because a runner builds as a user and the base
archive gave `/root/.ssh` that uid (`podvm_base` writes 0:0 now;
`PODVM_MACHINE_SSH_LOG=DEBUG1` gave the reason).

# T-1702: The TCG guest of `podvm-workload` prints no console byte in 600 s on the cloud host

**Source:** T-1687 (its run of 2026-11-10);
  `crates/podvm-measure/src/workload/drive.rs:352`
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

On the cloud host (no `/dev/kvm`), clause 3 of
`podvm-workload` boots the pinned Alpine kernel under TCG with
the assembled initramfs. qemu did not return in 600 s, and
the console file held 0 bytes, so no row of the guest
column was measured. A kernel under TCG prints its first
console lines in seconds, so 0 bytes points at the console
path or the qemu arguments, not at speed.

## Premise

The flags are `-M pc,acpi=off -m 256 -nographic -no-reboot
-accel tcg,thread=multi`; the kernel hash matched the pin and
the assembly was 11883652 bytes. qemu 8.2.2 of Ubuntu 24.04.

## Approach

Boot the same kernel and initramfs by hand with the same
flags and `console=ttyS0`, read what reaches the console, and
compare with the arguments the tool passes. Fix the cause in
the tool, or record the host condition that stops it.

## Decision

A guest that prints nothing is not a slow guest; the tool
names the cause before it reports a time.

## Prove

`PODVM_WORKLOAD_MIRROR=1 podvm-workload` on the cloud host
reaches the done marker of clause 3 and exits 0, or the
entry records the measured host condition that stops it.

## Correction

**Filed 2026-11-10.** Found by the run of T-1687.

## Done

**Done 2026-11-10.** The Premise is refuted: the arguments were right,
and the kernel printed to the console within seconds (16536 bytes in
2.7 s by hand). Two faults of the tool hid it. The guest init ended with
`poweroff -f`, which halts on `-M pc,acpi=off` ("Power off not
available: System halted instead"), so qemu never exited. And
`run_capture` ran qemu through `wait_with_output`: at the timeout it
dropped the pipes, so the console was lost, and it never killed qemu.
Now `GUEST_INIT` ends with `reboot -f`, so `-no-reboot` makes qemu exit 0,
and the new `run_to_file` writes the console to `boot.log` and kills the
child at the timeout. `cargo test -p podvm-measure` exits 0 with
`guest_init_resets_so_qemu_exits` and
`run_to_file_keeps_output_and_kills_at_the_timeout`.
`PODVM_WORKLOAD_MIRROR=1 podvm-workload` exits 0 in 61 s: the guest
reaches `VMR-BENCH-DONE`, clause 4 has 14 driven and 0 mismatches, and
the checksums of all four classes agree ([the run](../experiments/results/tcg-workload-spread.txt),
[the hand boot](../experiments/results/tcg-console-1702.txt)). No qemu
process stays after either run.

# T-1717: Study incus without root and without heavy overhead, with errand-box, before an incus back end

**Source:** PodUtils/podcrates#56 (COORD-031, the owner's word relayed:
  "it must also support/have an adapter for incus since it seems
  to be best of both microvms & dockers"); the owner's answer of
  2026-11-11 ("study, and also study this:
  https://github.com/Azathothas/errand-box, find a way to use
  incus without root & without heavy overhead/performance loss,
  then api back end"); Azathothas/errand-box at `1ad2fc1`:
  `errand-box:docs/research/rootless.md`,
  `errand-box:docs/research/engines.md` and
  `errand-box:docs/incus-backend.md`
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

podvm has no incus back end. incus runs system containers
and virtual machines through one REST API on a local Unix
socket, but a standard install runs `incusd` as root, and
podvm's hosts give no root. Nobody in PodUtils has measured
which route gives incus to podvm without root and without a
large loss of speed.

## Premise

errand-box runs each session in an incus system container
and ranks two readings of "without root"
(`errand-box:docs/research/rootless.md`, measured 2026-10-23
on its own host). A: root prepares the host once (subordinate id ranges,
a btrfs file system that the user owns, cgroup delegation);
then `incusd` 6.0.6 runs as root of a user namespace at 0.6
to 1.1 times the cost of runc. It loses the disk quota, a new
instance takes 0.9 to 3.5 s in place of 0.5 s, a proxy device
cannot reach the host's loopback, and on cgroup v1 with no
init the cgroup delegation is a root step at each boot. B: no
root ever: no subordinate ids, so only a guest kernel without
KVM (User-Mode Linux or QEMU's TCG) runs a full system, at 18
to 53 times the cost of runc. Its scripts are under
`errand-box:research/experiments/rootless/` and
`errand-box:research/experiments/x92-rootless-cost.sh`. The cloud host of
2026-11-11 is uid 0 in a container, with user namespaces and
`/dev/fuse` and no `/dev/kvm` (`sh scripts/cloud-setup.sh`).
T-1656 is podvm's own route of reading B.

## Approach

Record errand-box as a reference issue (label `reference`,
`docs/methodology/references.md`). Read its rootless pages,
its survey (`errand-box:docs/research/rootless-survey.md`) and
its incus client specification. Rerun route A on the cloud host as a
non-root user with a new tracked script under `experiments/`
(`NNN-incus-rootless.sh`) and a pinned incus
version, and measure the cost against runc and against
podvm's own rungs with the workloads of errand-box. Answer
each question with a measurement or a cited source: the host
preconditions of each route (subordinate ids, `newuidmap`,
cgroup delegation, a storage pool that the user owns,
`/dev/kvm` for a VM); whether podvm can start and own an
`incusd` of its own (a static build of `incusd` and liblxc
with zig) or must use the socket of an `incusd` of the host;
which docker verbs and OCI image pulls map to the API; and
which part is generic enough to be a podcrates crate.

## Decision

The study gives the form of T-1718; it adds no code to the
podvm binary. A route that needs root at run time is recorded
with its reason and is not taken without a ruling of the
owner. podvm stays one static binary.

## Prove

A new page `incus.md` under `docs/` names each route with
its preconditions and its measured cost, and cites each
source. The new script `NNN-incus-rootless.sh` under
`experiments/` exits 0 (or 2 with the missing precondition
named) and saves its run under `experiments/results/`.

## Correction

**Filed 2026-11-11.** From the owner's ask relayed by COORD-031 and the
owner's answer in the session of 2026-11-11.

## Done

**Done 2026-11-11.** [The page](../docs/incus.md) names each route with
its preconditions, its measured cost and its source, and gives the form of
T-1718. `sh experiments/433-incus-rootless.sh` (with
`PODVM_433_MIRROR=1`) exits 0 on the cloud host as root, which is the
one preparation of route A ([the run](../experiments/results/incus-rootless.txt)):
incusd 6.0.0 runs as root of a user's own user namespace with the `lxc`
driver; an alpine 3.21 system container runs `/sbin/init` as an id of the
user's range; rootless incus runs the busybox workloads at 0.6 to 0.9
times podvm's userland rung (spawn 100 against 150 ms, files 450 against
730, cpu 1310 against 1510); a new instance takes about 0.4 to 0.5 s and
`exec` 48 ms; podvm's extracted OCI image imports as a unified tarball and
launches with its command as PID 1 (`lxc.init.cmd`) and its files owned by
root; nothing of the user or its id range stays. errand-box is reference
issue 251. The incus VM driver was not tried: no `/dev/kvm` here.

# T-1718: An incus back end: podvm drives incus over its REST API

**Source:** PodUtils/podcrates#56 (COORD-031); the owner's answer of
  2026-11-11 ("... then api back end"); T-1717
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

The owner asks that podvm support incus or have an adapter
for it, "since it seems to be best of both microvms &
dockers". podvm has no back end that drives an incus.

## Premise

incus serves its REST API on a local Unix socket. podvm is one
static musl binary and speaks HTTP through `pod-proxy`. A
client of the incus API is generic: podcrates offers to hold
it as a crate (COORD-031). T-1717 gives the route and its
preconditions.

## Approach

Build the back end that T-1717 names: a client of the incus
REST API (the generic part as a podcrates crate, asked by a
COORD issue `(to podcrates)`), the map of `run`, `exec`, `ps`,
`stop`, `rm` and `pull` to incus instances and images, the
selection of the back end by the ladder and by
`--podvm-tier`, and a refusal by name where the host gives no
usable incus. The banner and `.EnteredRung` name the back end.

## Decision

incus is a host service, as KVM is: podvm drives it and never
installs it as root. Each refusal names the missing
precondition.

## Prove

`cargo test --workspace` exits 0 with tests of the client
against a stand-in API server on a Unix socket. An experiment
runs the pinned image `ALPINE` of
`experiments/356-no-chroot-rung.sh` through the back end where
an `incusd` answers, and refuses by name where none answers.

## Correction

**Blocked 2026-11-11.** Blocker: T-1717 (the study gives the route).
Clears when: T-1717 is done and names the route.

**Unblocked 2026-11-11.** T-1717 is done. The route is A of
[the page](../docs/incus.md): podvm drives an incusd of the user's own
namespace (the host's package, prepared by root one time), imports its own
OCI pulls as unified tarballs, and names the image's command with
`lxc.init.cmd`. The page gives the map of the verbs and what the first
back end refuses (`-p`: no network in the namespace).

The effort of T-1718 was XL before call C17 of `docs/decisions.md`; pod-todo has no XL.

## Done

**Done 2026-11-11.** `run --podvm-tier=incus` drives an incusd over its
REST API (`crates/podvm/src/incus/`: the client on the unix socket, the
image, the run). `cargo test -p podvm incus::` exits 0 with seven tests,
one of them a whole run against a stand-in API server on a unix socket
(import, alias, create with `lxc.init.cmd`, push, start, exec, delete).
`PODVM_434_MIRROR=1 sh experiments/434-incus-tier.sh` exits 0 as root on
the cloud host ([the run](../experiments/results/incus-tier.txt)) with
the pinned image `ALPINE` of experiment 356: against the incusd of route
A, a run gives `hello` and 0, exit 7, stdout and stderr apart, piped
stdin, `-e` and `-w`; PID 1 is podvm's hold and `/etc/shadow` is `0:42`
as the image intended; a second run takes the image from incus; `create`
and `exec` refuse the tier by name; no instance and no process stays; and
with no incusd a run exits 125 and names the socket. The first run found
two defects, both fixed: incus refuses a `creation_date` of 0, and an
image with each file owned by 0 lost the image's groups. The rest of the
Approach (the verbs of an instance that stays, `-v`, the ladder's
selection, `.EnteredRung`) is T-1722. podcrates takes the client as
`pod-incus` (PodUtils/podcrates#63, COORD-038 of podcrates).

# T-1722: The incus back end: the verbs of an instance that stays, volumes and the ladder

**Source:** T-1718 (the rest of its Approach); docs/incus.md
**Category:** machine
**Milestone:** none
**Priority:** P3
**Effort:** L
**Status:** done

## Problem

`--podvm-tier=incus` serves `run` only. `create`, `start`,
`exec`, `ps`, `stop`, `rm` and `logs` refuse it, `-v` is
refused, the ladder never selects incus, and
`system info --format '{{.EnteredRung}}'` does not name it.
Each run pushes the podvm binary into the new instance.

## Premise

T-1718 has the client, the image and the run
(`crates/podvm/src/incus/`). incus keeps an instance by name,
and a container record of podvm can name it. A `disk` device
maps a host path into an instance.

## Approach

Keep a container record for an incus instance (its name and
its socket); map `create`, `start`, `exec`, `ps`, `stop`,
`rm` and `logs` to the API; map `-v HOST:GUEST[:ro]` to a
`disk` device; let the ladder select incus where an incusd
answers and the user asks for it by configuration; name the
tier in the banner and in `.EnteredRung`; push podvm one time
for each image, not for each run.

## Decision

incus stays a host service: podvm never installs or starts
it as root.

## Prove

`cargo test -p podvm incus::` exits 0 with tests of each verb
against the stand-in server, and a new experiment runs
`create`, `exec`, `ps`, `stop`, `rm` and `-v` against the
incusd of route A with exit 0.

## Correction

**Filed 2026-11-11.** From the rest of T-1718.

## Done

**Done 2026-11-13.** The last clauses. `tier = incus` in `$store/config`
selects the incus tier with no flag (`crates/podvm/src/incus/config.rs`):
`run` and `create` take it where the incusd socket is there and say so
where it is not; `system info` names `incus` as `.EnteredRung`; `exec`,
`start`, `stop`, `rm`, `logs` and `inspect` take it for a name that is an
instance of podvm in incus; an explicit `--podvm-tier` wins, and another
value of `tier` is refused by name. `logs -f` follows the log until the
instance stops, and `inspect` gives the state as JSON or through
`--format` (`crates/podvm/src/incus/inspect.rs`). incus 6.0.0 of the
Ubuntu archive is installed on the cloud host (the ruling "Missing
tools"). `PODVM_434_MIRROR=1 sh experiments/434-incus-tier.sh` exits 0
([the run](../experiments/results/incus-tier.txt)) with the new clause 13
and each earlier clause. `cargo test -p podvm` passes with the tests of
`incus::config`.

**Partial 2026-11-12, the volumes.** `run --podvm-tier=incus -v
HOST:GUEST[:ro]` adds one `disk` device for each volume to the new
instance (`disk_devices` of `crates/podvm/src/incus/run.rs`; `:ro` sets
`readonly`). The test of the stand-in server checks the devices of the
request. `sh experiments/434-incus-tier.sh` exits 0 against the incusd of
route A on this host with the new clause 11: the command reads a host file,
its write is on the host after the run, and a `:ro` volume refuses a write
([the run](../experiments/results/incus-tier.txt)). Under route A the root
of the instance is an id of the user's range, so a directory of mode 0755
of the user is read-only to it (measured: "Permission denied"); the clause
uses mode 0777. Clause 8 now takes the refusal of `exec` that names each
tier of `run` only.

**Partial 2026-11-12, podvm in the image.** The unified tarball carries
podvm at `/.podvm/podvm` (owner 0, mode 0755), and the alias names the
first 16 hex digits of podvm's own SHA-256 (`podvm-HEX16-PODVM16-v3`), so
a new podvm build imports the image again; a run pushes only its stdin.
The tests of `crates/podvm/src/incus/tests.rs` hold the alias, the entry
of the tarball and a run with no push of podvm. Experiment 434 now runs
the release binary and exits 0: PID 1 is still `/.podvm/podvm
guest-hold`, and a run of `true` takes 1 070 ms (median of 5). 

**Partial 2026-11-12, the verbs.** Decision (this session's call,
AGENTS.md section 10): incusd keeps the state of an instance that stays,
and podvm keeps no record of it in its container table, whose `reconcile`
calls a running record with no launcher lock dead. `run -d` and `create`
with the tier make an instance labelled `user.podvm=1` (and the image in
`user.podvm.image`) whose init is `podvm guest-hold --run`: it runs the
command of `/.podvm/cmd`, appends its output to `/.podvm/log`, writes its
code to `/.podvm/exit`, passes a stop signal to it, and ends with its code
(`crates/podvm/src/incus.rs`, `crates/podvm/src/incus/verbs.rs`). `ps
[-a]`, `start`, `stop`, `rm [-f]`, `logs` and `exec` with
`--podvm-tier=incus` call the API on the instance of that name and refuse
an instance with no label. `sh experiments/434-incus-tier.sh` exits 0 with
the new clause 12 (each verb, an instance that stops when its command
ends, nothing left) and clause 8 rewritten (`exec` on no instance exits
125 and names it). Remaining: the ladder selects incus by configuration and
`.EnteredRung` names it; `logs -f` and `inspect`.

# T-1723: The microVM of run: the microvm machine, a shared /workspace and an interactive stdin

**Source:** T-1656 (the rest of its Approach); issue 168
**Category:** machine
**Milestone:** none
**Priority:** P3
**Effort:** L
**Status:** done

## Problem

`run --podvm-tier=machine` boots `-M pc,acpi=off` with the
Alpine `vmlinuz-virt`. `-v` is a copy whose writes do not
return to the host, and a terminal on stdin does not reach the
guest.

## Premise

T-1656 measured that Firecracker's CI kernel 6.1.102 for `-M
microvm` did not boot under TCG; under KVM it was not tried.
The 9p modules are not in `initramfs-virt` (only in the xz
modloop), and `virtiofs.ko` needs a `virtiofsd` on the host.
`kvm.yml` (T-1682) gives a runner with `/dev/kvm`.

## Approach

Under KVM, try `-M microvm` with a pinned virtio-mmio kernel
and count twenty boots for each flag set, as issue 168 does;
keep `-M pc` where it does not boot. Take the 9p modules of
the modloop (by SHA-256) and mount `-v` with `-virtfs local`,
so that a write returns to the host. Carry a terminal on a
virtio-console port in raw mode.

## Decision

The TCG leg stays `-M pc` until a kernel boots there twenty
times in a row.

## Prove

`cargo test -p podvm` exits 0, and `sh experiments/412-microvm-boot.sh`
exits 0 in `kvm.yml` with new clauses: twenty boots of `-M
microvm` under KVM, a write in a `-v` directory that is on the
host after the run, and a command that reads a terminal.

## Correction

**Filed 2026-11-11.** From the rest of T-1656. Measured 2026-11-12: the
9p modules of the pinned kernel 6.12.110-0-virt are `netfs`, `9pnet`,
`9pnet_virtio` and `9p` (their `modules.dep` of the modloop), and none is
built in. Measured the same day under TCG on this host, with
`sh experiments/440-microvm-machine.sh` (20 boots of each machine; [the
run](../experiments/results/microvm-machine.txt)): the pinned kernel
boots `-M microvm` (ACPI on: with `acpi=off` it found no device and hung)
17 of 20 times, and the 3 others hang before the first console line;
`-M pc,acpi=off` boots 20 of 20 times, 3.0 s each. On microvm the NIC is
`virtio-net-device` and a volume `-fsdev` with `virtio-9p-device`
(`-virtfs` asks for PCI), and only the first serial port is wired, so
stderr apart needs a virtio console there. The TCG leg stays `-M pc`.

## Done

**Done 2026-11-12.** `kvm.yml` run 43210445190 (at `e8f5d131`, hosted
`ubuntu-latest` with `/dev/kvm`): experiment 412 exits 0 under KVM with
clause 6 (the 9p volume, also in run 43205956782) and clause 11 (the
terminal), and experiment 440 exits 0: `-M microvm` boots 20 of 20 times
with the two virtio devices and a 9p write each time, 1 808 ms a boot;
`-M pc,acpi=off` boots 20 of 20 times, 561 ms a boot. Decision (this
session's call, AGENTS.md section 10): `run --podvm-tier=machine` keeps
`-M pc,acpi=off` on both legs. Under KVM the pinned kernel boots it three
times faster than microvm, and under TCG microvm hangs in 3 of 20 boots;
microvm would also need a virtio console for stderr apart. `cargo test -p
podvm` exits 0.

**Partial 2026-11-12, the volumes.** `-v HOST:GUEST[:ro]` of `run
--podvm-tier=machine` is a 9p mount of the host directory. podvm reads
the four modules out of the pinned modloop (its SHA-256 is a fact of
`alpine-netboot`) with its own reader of squashfs and xz
(`crates/podvm/src/machine/guest/squashfs.rs`; its tests read a fixture of
`mksquashfs`, and the pinned modloop gives the same bytes as
`unsquashfs`). The guest loads them and mounts each tag before the `cd`
(`podvm guest-9p`, `crates/podvm/src/machine/guest/vol.rs`); the host
passes `-virtfs local,...,security_model=none` (`readonly=on` for
`:ro`). A failed mount ends the run with 125 before the command. A kernel
of `PODVM_MACHINE_KERNEL` keeps the copy, and the run says so. `sh
experiments/412-microvm-boot.sh` exits 0 under TCG on this host with the
new clause 6: the guest reads a host file with `-w` in the volume, its
write is on the host after the run, and a write in a `:ro` volume fails
with EROFS ([the run](../experiments/results/microvm-boot.txt)).
Remaining: `-M microvm` under KVM (twenty boots), a terminal on stdin,
and the run of 412 in `kvm.yml`.

**Partial 2026-11-12, the terminal.** `run -t --podvm-tier=machine` gives
the emulator a `virtconsole` on a unix socket of the run
(`crates/podvm/src/machine/guest/tty.rs`; `virtio_console` is built into
the pinned kernel). In the guest `podvm guest-tty` starts a session with
`/dev/hvc0` as its controlling terminal, sets the size of the host
terminal, and execs the command; on the host podvm puts its terminal in
raw mode and copies stdin and stdout through the socket. `sh
experiments/412-microvm-boot.sh` exits 0 under TCG with the new clause 11:
under script(1) with 33 rows and 99 columns, `[ -t 0 ]` and `[ -t 1 ]`
are true, `stty size` gives `33 99`, a typed line reaches `read`, and the
exit code 6 comes back. Remaining: `-M microvm` under KVM (twenty boots,
experiment 440 in `kvm.yml`) and the run of 412 in `kvm.yml`.

# T-1727: Take podcrates v0.21.0: `pod-incus` replaces the incus client of T-1718

**Source:** PodUtils/podcrates#65 (COORD-040 of podcrates) and #63
  (COORD-038), messages from a peer session; podvm#253
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

podvm keeps its own client of the incus REST API
(the module `incus::client` of T-1718, gone since this entry). podcrates
`v0.21.0` (`ada3699`) has `pod-incus`, made from podvm's ask.

## Premise

The README of `pod-incus` maps each call of podvm's client to a
call of the crate. The crate reads no variable of the
environment: `Settings::new(INCUS_DIR.join("unix.socket"))`.

## Approach

Move each pin of `pod-*` to `v0.21.0`, replace `incus/client.rs`
with `pod-incus` (`server`, `alias`, `import_image`,
`create_alias`, `create_instance`, `start`, `put_file`,
`exec_recorded`, `stop`, `delete_instance`), keep the image
conversion and the run in podvm, and answer on podcrates#63
with the commit.

## Decision

podvm keeps no second client of the incus API.

## Prove

`cargo test -p podvm incus::` exits 0 against the stand-in
server, and `PODVM_434_MIRROR=1 sh experiments/434-incus-tier.sh`
exits 0 as root on the cloud host.

## Correction

**Filed 2026-11-11.** From PodUtils/podcrates#65.

## Done

**Done 2026-11-11.** Each `pod-*` pin is at `v0.21.0`; the incus tier calls
`pod-incus` (`server` and `Server::check`, `alias`, `import_image`,
`create_instance`, `put_file`, `start`, `exec_recorded`, `stop`,
`delete_instance`) on a runtime of one thread (`crates/podvm/src/incus/run.rs`),
and `incus/client.rs` is gone. `cargo test -p podvm incus::` exits 0 against
the stand-in server (which answers as incus does: the extensions of
`NEEDED`, the logs under `logs/exec-output/` of the instance), and
`PODVM_434_MIRROR=1 sh experiments/434-incus-tier.sh` exits 0 as root on the
cloud host ([the run](../experiments/results/incus-tier.txt), each of its
ten clauses). The `--strict` gap of the loader family names T-1651 now: a
static child takes the native-static rung where it arms (T-1724).

# T-1728: Without `-t`, a command of the machine tier writes to a terminal

**Source:** Found by T-1654 (experiment 410 compares `ls /workspace` across the profiles)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

The guest init ran the command with stdout on the console
(`/dev/ttyS0`) and stderr on `/dev/ttyS1`. A serial port is a
terminal, so `[ -t 1 ]` was true without `-t`, and busybox `ls`
wrote colour escapes into podvm's stdout. docker without `-t`
gives a pipe, and a script that reads the output gets other
bytes.

## Premise

`crates/podvm/src/machine/guest/init.rs`, `script`: `exec
2>/dev/ttyS1` and the command with no redirection of stdout.
Measured on 2026-11-11: `run --podvm-tier=machine alpine sh -c
'[ -t 1 ] && echo tty'` printed `tty` with podvm's stdout on a
pipe.

## Approach

The init makes two FIFOs. The command writes to them, and one
`cat` copies each FIFO to its serial port. The script waits for
both copies before it writes the exit marker.

## Decision

A FIFO and not a pipe of the shell: the shell keeps the exit
code of the command without `pipefail`.

## Prove

`sh experiments/412-microvm-boot.sh` exits 0 with clause 10: `[ -t 1 ]` and `[ -t 2 ]` are false in the guest, and `ls` writes no colour escape

## Correction

**Filed 2026-11-11.** Found while T-1654 compared the output of the
profiles.

## Done

**Done 2026-11-11.** `PODVM_412_MIRROR=1 sh experiments/412-microvm-boot.sh`
exits 0 under TCG on the cloud host, each of its ten clauses
([the run](../experiments/results/microvm-boot.txt)): clause 10 reads
`out-pipe` and `err-pipe`, and clause 7 still reads stderr apart and exit
4. The unit test `the_command_writes_to_fifos_not_to_a_terminal` checks
the script.

# T-1736: A test of the refusal of `windows --dos` with no DOS base image

**Source:** row 1529 of the refactor plan (`refactor/recon-c.md` on the
  branch `archive/podbox-worktree`), filed by [T-1673](gate.md)
**Category:** machine
**Milestone:** none
**Priority:** P3
**Effort:** S
**Status:** done

## Problem

The DOS flavor of the Windows verbs refuses by name where no DOS base
image exists (`crates/podvm/src/windows/dos.rs:58-66`). No test proves
the refusal, so a change can turn it into a boot with no base, or a
fetch.

## Premise

The other refusals of the Windows verbs have tests
(`crates/podvm/src/lifecycle/tests/fields_and_copy.rs`, and the test of a
missing named image in `crates/podvm/src/windows/mod.rs`).

## Approach

Point the base cache at an empty directory and run the DOS path. Assert
the exit code 125, the name of the missing base in the message, and
that no file is fetched or written.

## Decision

The test needs no QEMU and no network.

## Prove

`cargo test -p podvm a_dos_run_with_no_base_is_refused_by_name` exits 0.

## Done

**Done 2026-11-11.** `cargo test -p podvm a_dos_run_with_no_base_is_refused_by_name`
exits 0 (`crates/podvm/tests/dos_refusal.rs`): `podvm windows run --guest
dos ver` with `PODVM_DOS_BASE` at a path that does not exist exits 125,
names the path in "no DOS base image at", and leaves its `HOME` empty. The
test runs the binary, so the variable stays in the child.

# T-1750: `exec` into a running guest of the machine tier

**Source:** PodUtils/podcrates#124 (the asks of podswarm to podvm, a message from a
  peer session; PodUtils/podcrates#107 is its tracker), ask V-6
**Category:** machine
**Milestone:** none
**Priority:** P3
**Effort:** L
**Status:** done

## Problem

podswarm keeps one warm sandbox for each slot and runs each attempt with
`exec`. The machine tier has no warm form, so each attempt boots a guest.

## Premise

The machine tier boots one guest for each `run` and reads the exit code
through markers (T-1656). `run -d` and `exec` exist for the rootfs rungs
(`pod-supervise`), not for a guest.

## Approach

`run -d --podvm-tier=machine` keeps the guest and its emulator under the
launcher. `exec` sends the command over one host channel (a
`virtio-serial` port on a Unix socket) to an agent in the guest init, and
reads its exit code back.

## Decision

The channel is the one of T-1751; one design serves both.

## Prove

`cargo test -p podvm` exits 0, with a test that `exec` into a running
guest gives the exit code of its command (under TCG on the cloud host)

## Correction

2026-11-15. The Prove names a test of `cargo test -p podvm` that boots a
guest under TCG; the workspace tests run on CI with no QEMU and no
network for the kernel, so the boot is experiment 457, and `cargo test -p
podvm --bin podvm machine_exec` holds the protocol and runs the guest side
of one command for real (a file in place of the port). Before this, `run -d
--podvm-tier=machine` ran in the foreground and ignored `-d` with exit 0
(a comment said that the machine tier refuses `-d`).

## Done

**Done 2026-11-15.** `run -d --podvm-tier=machine` keeps the guest
(`crates/podvm/src/machine/detach.rs`): podvm runs itself again as the
keeper, with the same argv and `PODVM_MACHINE_KEEPER=NAME`, which makes
the run a foreground boot with a `virtserialport` `podvm.exec` on a
socket of the host, a QMP monitor and a pid file
(`machine/guest/exec.rs`, `Keeper`); its stdout is `serial.log` of the
machine. The guest's init starts `podvm guest-channel exec`, which serves
one command at a time on the port (a request of one JSON line; frames of
stdout, stderr and the exit code). `podvm exec NAME CMD` sends the
command and gives its output and exit code (`-e` and `-w` taken). The
record is the machine record of T-1870 (flavor `linux`), so `ps`, `stop`
(QMP `quit` at once: the guest boots with `acpi=off`), `rm` and `logs`
serve it; the lifetime is `--timeout`, else 24 h; `start` of an ended
guest is refused by name. A virtio port opens one time (a second open is
EBUSY), so the guest side opens it once and duplicates the descriptor.
Experiment 457 under TCG on the cloud host: PASS; `run -d` returned in 2 s,
`exec w1 uname -r` printed `6.12.110-0-virt`, the streams case gave `v
/tmp`, `err` and 7, `/no/such` gave 127, ten execs took 2216 ms together,
and `stop` and `rm` left no emulator.


# T-1751: The guest plan of shield `guest`: no host file in the guest, no network card, one serial channel

**Source:** PodUtils/podcrates#124 (the asks of podswarm to podvm, a message from a
  peer session; PodUtils/podcrates#107 is its tracker), ask V-7
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** L
**Status:** done

## Problem

podswarm's shield `guest` requires that no file name, file content, argv
value or environment value of a run appears in a host file or in the argv
of a host process. The machine tier uses 9p volumes, a run archive on the
host and QEMU user-mode network.

## Premise

QEMU can boot with `-nic none`, one `virtio-serial` port on a `chardev`
Unix socket in a per-run directory of mode 0700, and one raw scratch
disk. `-overcommit mem-lock=on` needs `RLIMIT_MEMLOCK`.

## Approach

A plan of the machine tier for this shield: the run data go into the
guest through the `chardev` socket only, no 9p, no virtiofs, no host
stdin file, `-nic none`, a raw scratch disk, and `mem-lock=on` where the
limit allows it.

## Decision

podvm runs the canary tests itself. podswarm's tests E-19 to E-21 are its
adoption trial, not conditions of this entry.

**2026-11-13.** The run comes as a tar bundle on podvm's stdin
(`--podvm-sealed`): podvm's argv then holds no value of the run. The
guest gets the bundle as the first stream of `pod-link` over the one
port `podvm.ch`. The guest's root is RAM. podvm adds no raw scratch disk:
a disk that the guest writes is a host file that holds values of the
run, and the shield forbids that.

## Prove

`sh experiments/445-sealed-guest.sh` exits 0 as root: a run with a canary in a file name, a file body, an argv element and a variable leaves no canary in the argv or the environment of a host process, in the per-run directory or in the state of podvm, and `/sys/class/net` in the guest holds `lo` only; `cargo test -p podvm` exits 0

## Correction

**2026-11-13.** The Prove named a test of `cargo test -p podvm`. The
canary test needs QEMU and root (it reads `/proc/PID/environ` of each
process), so it is experiment 445. `cargo test -p podvm` holds the
bundle, the fragment of the run and the refusals that name no value.

## Done

**Done 2026-11-13.** podswarm's half (ask V-7). `run
--podvm-tier=machine --podvm-sealed IMAGE` reads the bundle from stdin
(`.podvm-run.json` with `argv`, `env` and `workdir`, and the files of the
guest; `crates/podvm/src/machine/guest/sealed.rs`) and keeps it in
memory. The initrd on the host holds the image and a generic init; the
guest has no NIC, no 9p volume and no stdin file. `podvm guest-channel
--sealed` fetches the bundle as the first stream, unpacks it into the
guest's root and writes the fragment of the run, which the init sources
after the image's command. A command, `-e`, `-w`, `-v`, `-t` and
`--network broker` are refused with no value of the bundle in the words.
`-overcommit mem-lock=on` is set where `RLIMIT_MEMLOCK` holds the guest's
memory and 64 MiB; elsewhere podvm names the limit (8 MiB on the cloud
host). Experiment 445 passes its 6 clauses on the cloud host (TCG), as
root: the guest reads the file by its canary name, the variable, the argv
and the working directory, and exits 7; during the run (with a control
that reads the emulator's environment) and after it, no canary is in the
argv or the environment of a host process or in a file name or body
under the store and TMPDIR; `/sys/class/net` holds `lo` only; no
emulator stays. A first run of clause 6 matched a process with
`qemu-system` in its argv that a second look did not find; the clause now
names each match. The tests `the_bundle_names_the_run_and_its_files` and
`a_bad_bundle_refuses_and_names_no_value` hold the bundle.

**The first part, 2026-11-13.** The part that PodUtils/podrunner#83 asks for, so
that podrunner's `microvm` kind can run an untrusted job: `--podvm-net
none` boots the guest with `-nic none` and no NIC module, and
`--podvm-channel HOST_SOCKET:127.0.0.1:PORT` gives the guest one
`virtio-serial` port, `podvm.ch`, on a chardev socket of the run
(`crates/podvm/src/machine/guest/channel.rs`). The socket is in a
directory of its own, mode 0700: QEMU's chardev server takes its first
client, and no other user may be that client. In the guest, `podvm
guest-channel PORT` listens on the loopback port and opens one stream of
`pod-link` for each connection; on the host, podvm dials `HOST_SOCKET` for
each stream. Both flags are refused on each other tier, and `--podvm-net
none` with `--network broker` is refused. In a TCG guest on the cloud
host, `ip -o link` shows `lo` only, and two connections to
`127.0.0.1:8080` reach a Unix socket of the host and its answers, within
the bound; no emulator stays after the run. The test
`the_flag_names_a_host_socket_and_a_port_of_the_loopback` holds the parse
and the arguments of the emulator.


# T-1776: Each file of a guest of the machine tier belongs to root

**Source:** PodUtils/podrunner#81 (COORD-021 of podrunner, for PodUtils/podrunner@T-037)
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

In a guest of the machine tier, each file of the image belongs to root:
`/home/runner` of podrunner's runner image is `root:root 750`, so the user
`runner` cannot run `/home/runner/run.sh` (exit 126). The rootfs rungs keep
the owners.

## Premise

The base archive (`newc`) writes 0 in the owner and the group of each
entry. The extraction keeps the ids of its own process and records the
image's ids in its sidecar, `.meta.jsonl` beside the rootfs.

## Approach

Write the owner and the group of the sidecar in each entry of the base
archive, and bump the format of the archive so that no cached archive is
used again.

## Decision

An entry that the sidecar does not name stays root's.

## Prove

`cargo test -p podvm the_base_archive_keeps_the_owners_of_the_image` passes, and a guest of the machine tier shows the owner of the image

## Done

**Done 2026-11-13.** `Newc::owners_from` in
`crates/podvm/src/machine/guest/cpio.rs` reads the sidecar, and each entry
of the base archive carries its uid and gid (`BASE_FORMAT` 3 in
`crates/podvm/src/machine/guest.rs`). In a TCG guest on the cloud host,
`run --rm --podvm-tier=machine alpine stat -c "%u:%g" /etc/shadow` prints
`0:42` (the group `shadow` of the image; `0:0` before), within the bound,
and no emulator stays after the run. The test
`the_base_archive_keeps_the_owners_of_the_image` holds the header fields.

# T-1777: The incus tier takes no stdin for an instance that stays

**Source:** PodUtils/podrunner#85 (COORD-025 of podrunner, for PodUtils/podrunner@T-105)
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

podrunner's `incus` kind runs one job in one instance of a name that it
chooses, and gives the runner its credential files through stdin, never in
argv or the environment. `run -d --name` of the incus tier makes the named
instance, but takes no stdin; the foreground `run` takes stdin, but has a
random name and no label of podvm.

## Premise

The foreground run pushes stdin to `/.podvm/stdin` (mode 0600, owner 0).
`detached` pushes only `/.podvm/cmd`, and `guest-hold --run` starts the
command with its stdin on `/dev/null`.

## Approach

With `-i`, `run -d` pushes the piped stdin to `/.podvm/stdin` before the
start, and `guest-hold` gives the file to the command as its stdin, then
removes it.

## Decision

Without `-i`, `run -d` pushes no stdin, as docker's `run -d` reads none.

## Prove

`sh experiments/434-incus-tier.sh` exits 0, with its clause 14: the command reads the piped stdin, the file is gone once the command holds it, and the recorded command does not carry it

## Done

**Done 2026-11-13.** `-i` of `run` sets `Opts::interactive`, which goes to
`Detach::stdin` (`crates/podvm/src/incus/verbs.rs`): `detached` pushes the
piped stdin to `/.podvm/stdin` (`STDIN` of `crates/podvm/src/incus.rs`),
root's, mode 0600, before the start; `start_cmd` of `guest-hold` opens it
as the command's stdin and removes it once the command holds it. On the
cloud host, with the incusd of route A, clause 14 of experiment 434 gives
`logs` = `sekret434 gone`, and `inspect --format '{{.Cmd}}'` does not hold
the secret. The parity row of `-i` for `run` is Native now.


# T-1778: The channel of a guest gets no request through a loopback proxy variable

**Source:** PodUtils/podrunner#87 (COORD-027 of podrunner, for PodUtils/podrunner@T-037)
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

podrunner's `microvm` kind runs `--podvm-net none --podvm-channel
SOCK:127.0.0.1:3128` with two 9p volumes and `-e
http_proxy=http://127.0.0.1:3128`. The official runner in the guest
reaches no proxy, and the host socket logs no connection. The same run
with `curl -x http://127.0.0.1:8080` and no volume reaches the socket.

## Premise

podrunner names the 9p volumes as a possible cause. On the cloud host,
the run of form 2 with `wget` gives "can't connect to remote host
(10.0.2.2): Network unreachable": the rewrite of T-1665 turns the
loopback host of each proxy variable into the gateway 10.0.2.2 of the
user-mode network, and a guest with no NIC has no gateway. The 9p
volumes are not the cause.

## Approach

With `--podvm-net none`, the machine tier keeps the proxy variables as
the caller gives them: the guest's loopback is where the channel
listens.

## Decision

With a NIC, the rewrite of T-1665 stays.

## Prove

`sh experiments/444-guest-channel.sh` exits 0: the channel alone, the channel with two 9p volumes and a loopback proxy variable for a user that is not root, the rewrite with the default network, and no emulator that stays

## Done

**Done 2026-11-13.** `machine_tier` (`crates/podvm/src/run/machine.rs`)
calls `rewrite_env` only where the guest has a NIC. Experiment 444 on
the cloud host (TCG) passes its 4 clauses: in clause 2, the user `runner`
fetches `http://broker.podrunner.test/two` through `http_proxy`, the host
socket logs the full URL, and the `:ro` volume reads.

# T-1779: The incus tier takes `--podvm-net none` and `--podvm-channel`

**Source:** PodUtils/podrunner#88 (COORD-028 of podrunner, for PodUtils/podrunner@T-109); PodUtils/podrunner#90 (COORD-030)
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

podrunner's `incus` kind runs one instance for each job. A `trusted` job
needs its egress held: each connection must pass podrunner's egress
module. An instance has the NIC of the default profile, and the incus
tier refused `--podvm-net none` and `--podvm-channel`.

## Premise

A device of the instance masks a device of the profile with the same
name; a device of type `none` gives no device. An incus `proxy` device
with `listen=tcp:127.0.0.1:PORT`, `connect=unix:HOST_SOCKET` and
`bind=instance` carries each connection in the instance to a socket of
the host. pod-incus has no update of an instance.

## Approach

`--podvm-net none` masks `eth0` with a device of type `none`; after the
create, podvm reads the expanded devices and, where a NIC of another
name stays, makes the instance again with that name masked too.
`--podvm-channel` adds the device `podvm-channel`. podvm's init of the
instance (`guest-hold`) brings `lo` up.

## Decision

The flags serve `run`, `run -d` and `create`, as podrunner asks.

## Prove

`sh experiments/434-incus-tier.sh` exits 0 as root, with its clause 15: with `--podvm-net none` the instance shows `lo` only, and a run and a `run -d -i` with `--podvm-channel` reach the host socket, which logs each request; `cargo test -p podvm` exits 0

## Correction

**2026-11-13.** The channel was an incus `proxy` device. On podrunner's
hosted runner (Ubuntu 24.04, kernel 7.0, the packaged incus 6.0.0 as
root), the start of the instance failed: "Error occurred when starting
proxy device: ... Failed to safely open namespace file descriptor based
on pidfd" (PodUtils/podrunner#90). The channel is now a `disk` device
that mounts the host socket at `/.podvm/channel.sock`; podvm pushes the
port to `/.podvm/channel.port` before the start, and `guest-hold` binds
`127.0.0.1:PORT` before any command starts, writes
`/.podvm/channel.ready`, and relays each connection to the socket. A
foreground run waits for the ready file before its `exec`. The root of
the instance must be able to connect to the socket file: the caller
gives the file the mode, inside a directory that guards it.

## Done

**Done 2026-11-13.** `crates/podvm/src/incus/net.rs` makes the mask and
the proxy device, and `create` checks the expanded devices; both paths of
the tier (`run_in`, `detached`) use it. `guest-hold` brings `lo` up: the
first run of clause 15 gave "Network unreachable" for 127.0.0.1, as no
init of the instance brought `lo` up. On the cloud host, with the
incusd of route A, clause 15 gives `lo` only with `--podvm-net none`,
`host434` from the host socket for the run and for `run -d -i`, and the
socket logs `/run434` and `/detach434`. The incusd of route A makes no
bridge (its user namespace), so its default profile has no NIC: the mask
of a real NIC of the profile is not measured on the cloud host; the test
`no_nic_masks_the_profile_and_the_channel_is_a_socket_device` holds the
device forms.

**Done again 2026-11-13, after the correction.** Clause 15 of
experiment 434 passes with the relay (socket mode 0666, in a directory
of the test user). By hand, with a packaged incusd 6.0.0 started as root
on the cloud host (kernel 6.18) and `incus admin init --minimal` (a NIC
`eth0` on `incusbr0` in the default profile): a run with no flag shows
`eth0 lo`, and with `--podvm-net none` `lo` only; with the channel, a
run and a `run -d -i` reach the host socket (it logs `/run` and
`/detach`), and `wget` of 1.1.1.1 gets "Network unreachable". The
`proxy` device of beta.12 also worked on that kernel, so the failure of
PodUtils/podrunner#90 is of podrunner's host; the relay needs no
`forkproxy`.

# T-1780: A guest of the machine tier runs a container engine

**Source:** PodUtils/podrunner#92 (COORD-032 of podrunner, for PodUtils/podrunner@T-103)
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

podrunner runs `services:`, `docker build` and Docker-in-Docker on a
container engine inside a guest of the machine tier. The guest loads no
module of a bridge, `veth`, netfilter or overlayfs, and the init mounts
no cgroup2: Docker 27.5.1 runs only with the driver `vfs` and with no
network of its own.

## Premise

The pinned kernel (Alpine `linux-virt` 6.12.110) has each part as a
module of its modloop, which podvm pins by its SHA-256; none is built
in. The modules are plain `.ko` files that `finit_module(2)` loads, as
the 9p modules of T-1723.

## Approach

`--podvm-engine` (machine tier): podvm takes the modules of a list and
each module that `modules.dep` of the modloop names for them, in the
order of their symbols, into the store once, and the run archive carries
them with a list; the init loads the list with `podvm guest-net --load`.
The init mounts cgroup2 at `/sys/fs/cgroup` in each guest.

## Decision

The modules load only with the flag: some 30 modules cost each boot.
podvm adds no `iptables` to the guest: the image of the engine brings it,
as podrunner's image does.

## Prove

`sh experiments/447-guest-engine.sh` exits 0: with `--podvm-engine` and no NIC, the static Docker 27.5.1 runs with overlay2 on cgroup2, a container on a bridge network resolves and pings another by its name, and a mapped port reaches its container; without the flag the guest has no bridge module and cgroup2 is mounted

## Done

**Done 2026-11-13.** `crates/podvm/src/machine/guest/engine.rs` names
the modules and resolves their order from `modules.dep`; `ensure` takes
them out of the pinned modloop into `machine/` of the store with a list
(`fetch_modloop` and `modloop_kver` of `kernel.rs`). `crc32c_generic`
comes first: `libcrc32c` has a soft dependency on the algorithm that
`modules.dep` does not name, and its load failed with ENOENT before it.
The init mounts cgroup2 and runs `podvm guest-net --load`, which also
brings `lo` up in each guest that carries podvm: before, a guest with no
NIC and no channel had `lo` down, and a mapped port at 127.0.0.1 was
unreachable. Experiment 447 on the cloud host (TCG) passes its 5
clauses: `info overlay2 2`, a bridge network, `nslookup srv` and `ping
srv` from a second container, `nc 127.0.0.1 8080` gives `mapped`, and no
emulator stays. Experiments 444 and 445 still pass. The test
`the_closure_puts_each_dependency_first_once` holds the order.


# T-1803: The `--report` of a machine-tier run reads as a refusal with no rung, image or exit code

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), O-01 (RUNS-03 second half, MACH-04; verify, "New observation")
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

`podvm run --podvm-tier=machine --report rep1.json alpine:3.20 sh -c 'exit 7'`
writes `"rung": null, "image": null, "image_digest": null,
"exit_code": null, "refused": 7`, and no CPU or RSS. A payload that exits
0 gives `"refused": 0`. A machine timeout gives `timed_out: false` and
`timeout_s: null`. The schema says `refused` is null where the payload
ran. The report is schema-valid, so a consumer cannot detect the fault.

## Premise

A guest run returns its code through the `Err` arm of the preparation
(`crates/podvm/src/run/prepare.rs:84`, `return Err(f(...))`, with
`machine_tier` at `crates/podvm/src/run/machine.rs:94`), so `prepared`
(`crates/podvm/src/run/foreground.rs:145`) is never reached and
`Report::end` treats the run as not started.

## Approach

Return a third outcome from the preparation: prepared for the rootfs
path, a guest run with its code, or a refusal with its code. Fill the
report from the parsed options and the acquired record before the
dispatch, set `ran` when the guest payload starts, and set `timed_out`
and the signal from the result of the driver. The CPU and RSS fields of
a guest are `null` with the reason in the schema description.

## Decision

The report describes the run that the caller asked for, on each tier.

## Prove

`PODVM_443_ONLY=machine sh experiments/443-qa-surface.sh` exits 0 on a host with `/dev/kvm`, with rows that a machine run of `exit 7` writes `exit_code: 7`, `refused: null`, `rung` and `image`, and that a machine `--timeout 2` writes `timed_out: true`

## Correction

**Amended, 2026-11-14.** No third outcome of the preparation: a guest
tier notes its run (`report::note_guest`, a slot of the thread, as the
parse of T-1802 notes its command) just before the guest boots, and
`run` gives it to the report after the run; a refusal before that line
stays a refusal.

## Done

**Done 2026-11-14.** `Report::guest` sets the tier as `rung`, the image
and its digest, `timeout_s`, `timed_out` (137 with a timeout, T-1809)
and `ran`, so `end` gives the payload's exit code and signal; the CPU
time and the resident set stay null for a guest, with `measured_by`
naming the tier. The machine and incus tiers note their run
(`run/machine.rs`, `note_guest_run`). By hand under TCG: `exit 7` gives
`rung: machine`, the image and its digest, `exit_code: 7`, `refused:
null`; `--timeout 2 sleep 30` gives `exit_code: 137`, `signal: 9`,
`timed_out: true`, `timeout_s: 2`; an empty sealed bundle stays
`refused: 125`; each is valid against `run-report.v1.schema.json`.
Experiment 443, section machine: 19 pass, 0 fail, with the rows
`machine.report` and `machine.report-timeout`, under TCG on the cloud
host, which has no `/dev/kvm`.


# T-1808: The machine tier accepts `--podvm-confine` and eight hardening flags and drops them

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), F-08 (MACH-01, blocker) and F-09 (RUNS-02, MACH-02; verify items 6a and 8 and V-5)
**Category:** machine
**Milestone:** none
**Priority:** P0
**Effort:** M
**Status:** done

## Problem

`podvm run --podvm-tier=machine --podvm-confine 'read=/tmp;exec=/bin' alpine:3.20 sh -c 'head -1 /etc/passwd'`
prints the line and exits 0; the help says the machine tier refuses the
layer by name. In the guest, `-u 1000` and `-u nosuchuser` run as uid 0,
`--read-only` permits a write to `/etc`, `--tmpfs /mnt/x` makes nothing,
`--ulimit nofile=512:512` leaves 1024, `--security-opt no-new-privileges`
and `--cap-drop ALL` leave `NoNewPrivs: 0` and the full capability set,
`--add-host` adds no line, and `--label a=b` gives `labels: []`. No line
on stderr says so, and plain `--strict` exits 0. The payload runs as root
with each capability where the caller asked otherwise.

## Premise

`machine_tier` (`crates/podvm/src/run/machine.rs:94`) builds the guest
request from argv, env, workdir, the volumes and the machine flags only
(`crates/podvm/src/run/machine.rs:209`). It never reads `o.confine`,
`o.user`, `o.add_hosts`, `o.read_only`, `o.tmpfs` or `o.hardening`, and the
machine path returns before `confine::decide`, which is only on the
rootfs path. The incus tier already refuses its unsupported flags by
name.

## Approach

Refuse each of `--podvm-confine`, `--user`, `--add-host`, `--read-only`,
`--tmpfs`, `--ulimit`, `--security-opt`, `--cap-drop` and `--label` on the
machine tier by name with exit 125, before the boot, unless a later
entry implements it in the guest init with a proof. `--strict` classes
each refused flag. T-1854 adds the test that each option of the run is
honoured or refused on each tier.

## Decision

A refusal now; an implementation in the guest (user, hosts, limits,
no-new-privs) is a separate entry when a caller asks. The QA patch
0003 is a candidate for the refusals, to be read before use.

## Prove

`cargo test -p podvm --bin podvm machine_refuses` exits 0, with a test that each of the nine flags with `--podvm-tier=machine` exits 125 and names the flag before any boot

## Done

**Done 2026-11-14.** `run/machine.rs`: `unhonoured_flags` names each of
the nine flags that a run gives, and `machine_tier` refuses them by name
with exit 125 before `prepare_image`, so before any pull or boot.
`--security-opt no-new-privileges` and `--cap-drop ALL` set one field
of the record, so the message names both. The test
`machine_refuses_each_unhonoured_flag` parses each flag with
`--podvm-tier=machine` and checks the name, and that a run with none of
them names nothing. By hand with the built binary and an image that the
store does not have: each of the nine exits 125 and its first line says
`machine tier refused: the guest does not honour FLAG yet`.
`docs/limits.md` states the rule; the help of `--podvm-confine` already
said that the machine tier refuses it. Experiment 443, section machine,
has the rows `machine.refuse-*`; the section gave 15 pass, 0 fail, with
four guests under TCG, and no emulator stayed. The incus tier is not changed here:
T-1854 tests each option on each tier.


# T-1809: `--timeout` on the machine tier kills 10 s late and exits 125 in place of 137

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), F-10 (RUNS-04, MACH-03; verify item 7)
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`podvm run --podvm-tier=machine --timeout 2 alpine:3.20 sleep 30` took
12.09 s and 12.10 s and exited 125 with "the guest gave no exit marker
before the timeout; qemu: ... QEMU waiting for connection". The rootfs
rung exits 137 at 2.07 s. The help says the payload and its tree are
killed with SIGKILL at the bound.

## Premise

`drive` sets the deadline (`crates/podvm/src/machine/guest/drive.rs:43`);
after it, the loop breaks and `wait_bounded` waits a fixed 10 s
(`crates/podvm/src/machine/guest/drive.rs:118`) before the kill, and a
run with no marker returns `EXIT_RUNTIME_ERROR`.

## Approach

At the deadline, kill the process group of the emulator and return 137
with the reason `wall`; keep the bounded wait only for the reap after the
kill. Name the timeout on stderr, not the chardev of QEMU.

## Decision

The machine tier keeps the contract of `--timeout` of the other rungs.
No emulator stays after the run (`AGENTS.md`, section 7).

## Prove

`PODVM_443_ONLY=machine sh experiments/443-qa-surface.sh` exits 0 on a host with `/dev/kvm`, with a row that `--timeout 2 ... sleep 30` exits 137 in less than 4 s and leaves no `qemu-system` process

## Done

**Done 2026-11-14.** `drive` (`machine/guest/drive.rs`) kills the
process group of the emulator at once where no exit marker came (the
deadline, or an emulator that ended), and keeps the wait of 10 s only
after a marker; a run past `--timeout` exits 137 with "the payload ran
past --timeout N s, and the guest was killed". By hand under TCG on the
cloud host: `run --rm --podvm-tier=machine --timeout 2 alpine:3.20 sleep
30` exits 137 after 2.03 s, and no `qemu-system` stays; `sh -c 'exit 3'`
still gives 3. Experiment 443 has the row `machine.timeout`. The Prove
names a host with `/dev/kvm`; the cloud host has none, and the row runs
under TCG there, which is the slower case.


# T-1810: A sealed bundle member that leaves the guest root is skipped and the run exits 0

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), F-11 (MACH-05; verify item 10), MACH-13 items 3 and 4
**Category:** machine
**Milestone:** none
**Priority:** P0
**Effort:** S
**Status:** done

## Problem

`podvm run --podvm-tier=machine --podvm-sealed alpine:3.20 < bundle.tar`
with a member `../mach-escape-clean.txt` exits 0; the member is neither
written nor named. `d/../../mach-deep.txt` is the same. An absolute
member `/mach-abs.txt` is accepted and lands at `/mach-abs.txt` in the
guest. Two nits of the same path: the files of the bundle carry an mtime
of 1970, and an empty pipe gets "reads the bundle of the run from stdin,
a pipe or a file", which does not say why it refused.

## Premise

`check` (`crates/podvm/src/machine/guest/sealed.rs:74`) validates only the
JSON; `unpack` (`crates/podvm/src/machine/guest/sealed.rs:99`) calls
`unpack_in` and ignores its `false` result
(`crates/podvm/src/machine/guest/sealed.rs:114`). The tar headers
that podvm writes for the guest have an mtime of 0.

## Approach

In `check`, refuse each member whose path has `..`, starts with `/`, or
has a component that is not normal, with exit 125, naming no bundle
value. Treat a `false` of `unpack_in` as an error. Keep the mtime of the
member. Say "the bundle is empty" for an empty stream.

## Decision

A sealed run fails loudly on a bad member; it never runs with a member
left out. The comment at `sealed.rs` line 96 is corrected to the new
check.

## Prove

`cargo test -p podvm --bin podvm sealed_members` exits 0, with tests that `../x`, `d/../../x` and `/x` members are refused with exit 125 and that an empty bundle names the reason

## Done

**Done 2026-11-14.** `machine/guest/sealed.rs`: `check` refuses, on the
host and before the boot, each member whose path has `..`, a leading
`/` or a component that is not a plain name (`inside`), and names no
member; `unpack` treats a member that `tar` did not land as an error;
an empty stream reads "the bundle is empty: stdin gave no bytes", and
a stdin that is not a pipe or a file says so. The test
`sealed_members_that_leave_the_root_refuse_the_bundle` refuses
`../canary-escape`, `d/../../canary-deep`, `/canary-abs` and `..` with
no `canary` in the message, lands `d/plain` and `./dot`, and keeps the
mtime of the header (1 700 000 000). By hand: a bundle with
`../mach-escape.txt` exits 125 at once, and an empty pipe exits 125 with
the new reason. The mtime of 1970 of the report: `unpack` keeps the
mtime of each header, and a `tarfile.TarInfo` of Python has mtime 0
when the writer sets none, which is the likely source. Experiment 445
passes its 6 clauses under TCG; experiment 443 has the row
`machine.sealed-escape`.


# T-1823: An early end of the guest init reads "the guest gave no exit marker" with the socket of QEMU

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), CODE-06, RUNS-12, RUNS-13, RUNS-20, MACH-13 item 2, `findings/code.md` "Not covered" (a full `/tmp`)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

On the machine tier, `-w /no/such/dir` and `-w /etc/hostname` exit 125
with "the guest gave no exit marker; qemu: ... -chardev socket ... QEMU
waiting for connection"; the rootfs rung makes the missing directory, as
docker does, and refuses a file by name. `--platform linux/arm64` boots
an x86_64 guest and gives the same text; the rootfs rung names the
architecture. `--entrypoint /no/such` gives exit 127 with only the line
of the guest shell. A full `/tmp` gives the same text. Each message
prints a host path `/tmp/podvm-guest-ID.err`.

## Premise

The guest init does `cd W || exit 125`
(`crates/podvm/src/machine/guest/init.rs:76`) and `. FRAGMENT || exit 125`
(`crates/podvm/src/machine/guest/init.rs:108`), and leaves without the
exit marker; `drive` reports each early end as a missing marker and
appends the stderr of QEMU. `prepare_image`
(`crates/podvm/src/run/machine.rs:37`) does not make the workdir and does
not compare the platform of the image with the guest.

## Approach

Before the boot: compare the platform of the image with the architecture
of the guest kernel and refuse by name; make a missing workdir in the
tree and refuse a file by name; check that the entrypoint resolves in
the tree. In the init: print the exit marker with a podvm reason before
each early exit. In `drive`: say "the emulator did not start" or "the
guest ended before the payload" and print the chardev path only under
`--verbose`.

## Decision

The rootfs rung and the machine tier give one answer for one input,
where the tree on the host can tell.

## Prove

`PODVM_443_ONLY=machine sh experiments/443-qa-surface.sh` exits 0 on a host with `/dev/kvm`, with rows for `-w /no/such/dir` (prints the directory, exit 0), `-w /etc/hostname`, `--platform linux/arm64` and `--entrypoint /no/such` (each refused by name, no "exit marker" text)

## Done

**Done 2026-11-15.** The init of a guest makes a missing working
directory and refuses a file there by name; each early end (the working
directory, the sealed fragment) prints the exit marker with 125 and a
reason on the second port (`init.rs`, `early_exit`). An absolute program
that the tree lacks refuses before the boot with 127, each link resolved
inside the tree (`podvm_enter::confine::host_resolved`). A guest that
ends with no marker reads "the guest ended before it gave the exit code
of the payload", and the last line of the emulator comes with
`--verbose` only. `--platform linux/arm64` refuses since T-1889.
`PODVM_443_ONLY=machine sh experiments/443-qa-surface.sh` exits 0 on the
cloud host under TCG (no `/dev/kvm` here): pass 24, fail 0, with the rows
`machine.workdir-made` (prints `/no/such/dir`, rc 0),
`machine.workdir-file` (125), `machine.platform` (125) and
`machine.entrypoint` (127), none with "exit marker".


# T-1846: A failed incus run leaves its instance, `ps` omits instances, `rm` calls an ERROR instance running, and `system info` takes `tier = bogus`

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), MACH-09, MACH-10 (tester-reported; the host could not start an instance)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

`podvm run --podvm-tier=incus alpine:3.20 true` exits 125 at the start of
the instance, and `incus list` then shows `podvm-42b540560a8d,ERROR`; a
second run leaves `incrun,ERROR`. With `tier = incus` in the
configuration, `podvm ps -a` omits a stopped instance. `podvm rm inc1`
on an instance in state ERROR says "the instance runs". With
`tier = bogus`, `system info` prints `supervise userland` and exits 0,
while `run` refuses the value.

## Premise

The error path of the incus run does not delete the instance. `ps` lists
the table of `pod-supervise` only. The text "the instance runs" is
`crates/podvm/src/incus/verbs.rs:280`, for each state that is not
stopped. `system info` does not read the configuration as `run` does.

## Approach

Delete the instance on each error after its creation, and name it in the
refusal if the delete fails. Merge the instances with the podvm label
into `ps` when the configuration selects incus. Name the state in the
`rm` refusal. Validate the configuration in `system info` as `run` does.

## Decision

docs/incus.md says that a run deletes its instance; a failed run too.

## Prove

`cargo test -p podvm --bin podvm incus_verbs` exits 0, with tests against the fake incus API of the tests: a failed start sends the DELETE, `ps` lists a labelled instance, `rm` of an ERROR instance names ERROR, and `system info` with `tier = bogus` exits 125

## Done

**Done 2026-11-15, later.** `podvm ps` lists the instances of podvm where
the configuration selects the incus tier and its incusd answers, beside
the containers and the machines, in their columns (`incus/verbs.rs`,
`rows` and `ps_rows`): the name, the image of `user.podvm.image`,
`(incus instance)`, the time of the creation and `Up` or `Exited
(STATE)`; an instance with no label `user.podvm` stays out. `cargo test -p
podvm --bin podvm incus_verbs` exits 0: against the stand-in of the incus
API, the list holds `inc1` (labelled, Running) as `Up`, and not `other`
(no label), beside the DELETE of a failed start and the state of an
ERROR instance.

**Partial, 2026-11-15.** A failed start of `run -d` or `create` stops and
deletes its instance, and a foreground run that cannot delete its
instance names it with `incus delete --force NAME`
(`incus/verbs.rs`, `discard`). `rm` names the state of the instance (an
ERROR instance does not "run") and stops one that is not Stopped before
the delete. `system info` refuses a `tier` value that `run` refuses (exit
125; by hand: `tier = bogus` gives 125 and names the file). `cargo test
-p podvm --bin podvm incus_verbs` exits 0, against a stand-in of the
incus API: the DELETE is sent, the instance that stays is named, and
`rm` of an ERROR instance names Error. The clause that remains: `ps`
lists the instances of podvm when the configuration selects incus; it
needs an incusd to check (none runs on the cloud host now).


# T-1849: `run` does not say that the machine tier needs `qemu-system`, and the guest sees less memory than `--podvm-mem` asks

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), benchmark P2 and P6 (`benchmarks/compare.md`, part C)
**Category:** machine
**Milestone:** none
**Priority:** P3
**Effort:** S
**Status:** done

## Problem

`run --podvm-tier=machine` without `qemu-system-x86_64` exits 125 with one
line; the help of `--podvm-tier` and the README ("Each binary is static:
it needs no library of the host") do not name the emulator. `doctor`
checks it. `--podvm-mem 256M` gives a guest `MemTotal` of 223 016 kB
(85.1 %), 512M gives 91.7 %, 1G gives 94.9 %.

## Premise

The guest kernel keeps a reserve; the help of `--podvm-mem` does not say
that the value is the memory of the virtual machine, not the memory free
for the payload.

## Approach

Name `qemu-system-ARCH` and `podvm doctor` in the help of `--podvm-tier`
for `machine`. Say in the help of `--podvm-mem` and in `docs/limits.md`
that the guest kernel keeps a part of the size.

## Decision

The value stays the size of the virtual machine, as QEMU's `-m` is.

## Prove

`cargo test -p podvm --bin podvm machine_help` exits 0, with a test that `run --help` names `qemu-system` and `doctor` beside `--podvm-tier` and says what `--podvm-mem` sizes

## Done

**Done 2026-11-15.** The help of `--podvm-tier` says that the machine
tier needs `qemu-system-x86_64` and that `podvm doctor` checks it. The
help of `--podvm-mem` and `docs/limits.md` say that the value sizes the
virtual machine, as QEMU's `-m`, and that the guest kernel keeps a part
of it (85 % of 256M reaches `MemTotal`). `cargo test -p podvm --bin
podvm machine_help` exits 0.


# T-1861: `podvm run windows:NAME` has no image name, no catalog and no `pull`, `images` or `rmi`

**Source:** the Windows guest review of 2026-11-14, section 5, item W2
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

A Windows guest takes a path, not a name. `crates/podvm/src/windows/mod.rs`
has `resolve_image` (:76) and `is_disk_request` (:179); the positional
argument is a path, a disk suffix, or an OCI-shaped token that only names a
banner (:136-139). `windows fetch --url` takes a raw disk URL, and the
DOS base comes from `experiments/369-windows-tcg-dos.sh`. No pin table is in
the binary. A user cannot type `windows:11`.

## Premise

The owner accepts the vendor terms (`docs/decisions.md`, 2026-11-14, "Windows
media"), so podvm can fetch, verify and keep the media itself. The Microsoft
evaluation ISOs have static CDN URLs with a fixed size and sha256. The review
checked on 2026-11-14 that the URLs of Windows 11 Enterprise Evaluation and of
Windows Server 2025 Evaluation answer `HEAD` with the pinned length. The pins
come from dockur/windows `src/define.sh`. The sha256 of each entry is taken
again from the download, not from the review.

## Approach

Add a catalog to `crates/podvm-windows`: one row for each of `validationos`
(alias `vos`), `11`, `2025`, `2022`, `2019`, `10` and `dos`, with URL, size,
sha256, build, kind (disk, ISO or zip) and a ceiling of size plus 1 percent.
Add the store layout `store/windows/{iso,images,virtio}` of the review (4.3).
Add the verbs `podvm pull NAME`, `podvm images` and `podvm rmi NAME` for the
Windows names. Make `podvm run windows:NAME` route to the Windows driver with
no `--platform` and no `--podvm-tier`. An unknown name is refused by name with
the list of known names. `windows:dos` fetches the pinned FreeDOS 1.4 LiteUSB
zip itself and writes the 32 MiB base (sha256 pins from experiment 369), so
`dos.rs` no longer needs a script. The download uses the verified fetch of
T-1862.

## Decision

A tag is the Windows release, as a docker tag is. `windows:validationos` and
`windows:dos` work under TCG. A full Windows image installs only where
T-1867 allows it. Language is a later flag with the default en-US.

## Prove

`cargo test -p podvm-windows catalog` exits 0, with new tests: the pin table
parses, each name resolves, an unknown name is refused with the list, and the
refusal text names the store path. `cargo test -p podvm --bin podvm
windows_name` exits 0, with new tests that `run windows:dos` and `run
windows:11` reach the Windows driver with no tier flag. A new experiment (the
next free number) pulls `windows:dos` end to end on the cloud host, with
`podvm images` listing it, and runs `ver` under TCG with exit 0.

## Done

**Done 2026-12-04.** The clause that remained, the run of a setup ISO
under KVM, passed with T-1867: run 44037861805 (`kvm.yml`, `only=install`,
on `0da1a9c`) installed `windows:2025`, and `podvm run windows:2025 ver`
printed "Microsoft Windows [Version 10.0.26100.32230]" with rc 0. A check
of the Prove against the code found one gap: the refusal of a setup ISO
with no golden image named `podvm pull` but not the store path. Now
`podvm_windows::catalog::not_installed` names the golden image file that
podvm looked for in the store (`catalog::golden_file`, which
`windows/install.rs` also takes), and the new test
`catalog_not_installed_names_the_store_path_and_the_pull` checks it for
each setup ISO. `cargo test -p podvm-windows catalog` exits 0 (three
tests: the pin table and each name, the unknown name with the list, the
store path). `cargo test -p podvm --bin podvm windows_name` exits 0
(`windows_name_takes_the_driver_door_with_no_flag`: `windows:dos` and
`windows:11`). Experiment 451 passed on the cloud host (2026-11-15, below).

**Partial 2026-11-15.** `podvm run windows:validationos CMD` runs: the
VHDX comes out of the ISO (T-1863), the first run provisions it one time
with each line on stderr, and the command runs through the mailbox
(`windows/named.rs`). `run windows:2025` (and each setup ISO) runs the
command in the golden image of `podvm pull` (T-1867), and names `podvm
pull` where none is installed (exit 125). `rmi windows:validationos` now
removes the provisioned image: `files_of` named
`X.vhdx.podvm.qcow2`, and the setup writes `X.podvm.qcow2`. The clause
that remains: the run of a setup ISO under KVM (T-1867).

**Partial 2026-11-14, later again.** `podvm images` lists each Windows
name that the store holds (`windows`, the name, the pin as IMAGE ID, the
bytes of its files), and `podvm rmi windows:NAME` removes its files
(`windows/pull.rs`, `image_rows`, `rmi_named`). In a fresh home after
`pull windows:dos`: `images` showed `windows dos 857dcd2ebf9d - 48.9
MiB`; `rmi windows:dos` printed `Deleted: windows:dos`, exit 0, and left
no file; a second `rmi` exits 1 with "no such image". The clauses that
remain: the setup ISO of a desktop (T-1867) and the experiment of the
Prove.

**Partial 2026-11-14, later.** `podvm pull windows:NAME` takes the
medium of the catalog (`windows/pull.rs`, `pull_named`): in a fresh home,
`pull windows:dos` fetched the zip with its progress lines, wrote the
base and printed its path, exit 0; `pull windows:95` exits 1 with the
list of names (`windows_pull_of_an_unknown_name_exits_1`). The clauses
that remain: `images` and `rmi` for the Windows names, the disk of
`validationos` (T-1863) and of a setup ISO (T-1867), and the experiment
of the Prove.

**Partial 2026-11-14.** The catalog and the name: `podvm-windows`
`catalog.rs` holds seven names (`dos`, `validationos`/`vos`, `11`,
`2025`, `2022`, `2019`, `10`) with URL, size, sha256, kind, store file
and a ceiling of size plus 1 percent; the pins of the evaluation ISOs
are dockur/windows `src/define.sh` (each URL answered `HEAD` with its
size, 2026-11-14), FreeDOS is experiment 369, and Validation OS
26100.9818 was hashed by podvm over its 2 509 025 280 bytes on
2026-11-14. `run windows:NAME` takes the door of the Windows driver with
no `--podvm-tier` and no `--platform` (`windows::should_drive`, `named`);
`windows:dos` fetches the pinned zip, checks it, writes the 32 MiB base
and boots (`windows/pull.rs`); an unknown name is refused with the list
of names. Tests: `catalog_pins_parse_and_each_name_resolves`,
`catalog_refuses_an_unknown_name_with_the_list`,
`catalog_zip_member_reads_a_stored_member_and_refuses_the_rest` and
`windows_name_takes_the_driver_door_with_no_flag`. By hand on the cloud
host with a fresh home: `podvm run windows:dos ver` fetched the zip,
wrote the base and printed `FreeCom version 0.86` with exit 0 in 62 s
under TCG; a second run took the base; `windows:11` is refused by name
with T-1867 and the store path; `windows:95` lists the names; no
emulator stays. The clauses that remain: `pull`, `images` and `rmi` for
the Windows names, the disk of `validationos` (T-1863) and of a setup
ISO (T-1867), and the experiment of the Prove.

**Partial 2026-11-15.** Experiment 451 (`451-windows-dos-pull.sh`) passes
on the cloud host under TCG: `pull windows:dos` exits 0 and prints the
base, `images` lists `windows dos` (48.9 MiB), `run windows:dos ver`
prints `FreeCom version 0.86` with exit 0 in 59 s, `rmi windows:dos`
exits 0 and `images` lists it no more, and no emulator stays
(`experiments/results/windows-dos-pull.txt`). `pull`, `images` and `rmi`
of the Windows names and the disk of `validationos` (T-1863) are done.
The clause that remains: the disk of a setup ISO (T-1867).

# T-1862: The download has no resume, no free-disk check and no `RLIMIT_FSIZE` check

**Source:** the Windows guest review of 2026-11-14, section 5, item W3
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

`windows fetch` is one HTTPS GET (`crates/podvm/src/windows/setup.rs:86-141`,
`DEFAULT_MAX_BYTES` 8 GiB at :17). It has no Range request and no resume. A
download of 2 to 8 GB that breaks starts again. Without `--sha256` the file is
bounded but not verified. The ceiling is one value for each image. The shared
`pod_guest::fetch::store` of podcrates v0.42.0 holds the bounded store.

## Premise

The static CDN answers `Accept-Ranges: bytes` (the review checked it on
2026-11-14 for the Windows 11 and Server 2025 ISOs and for the ValidationOS
ISO with `206`). A 64 GiB sparse qcow2 can hit `RLIMIT_FSIZE` late.

## Approach

Add Range requests with a `.part` file, resume after a break, a check of the
size against `Content-Length`, a sha256 check at the end, and a ceiling for
each catalog entry. Before the first byte, check the free disk and
`RLIMIT_FSIZE` and refuse by name. Print one progress line (bytes and rate).
The shared `fetch` belongs to podcrates. podvm asks podcrates by a COORD issue
for Range and resume in `pod_guest::fetch::store`, and writes a thin podvm
wrapper for the progress line and the pre-checks. Until the tag arrives, the
wrapper keeps the present behavior.

## Decision

The Range and resume logic is shared code, so it lives in podcrates. The
progress line and the pre-checks live in podvm.

## Prove

`cargo test -p podvm-windows download` exits 0, with new tests against a local
Range server (the pattern of experiment 370, clause 4): a break in the middle
then a resume gives the right digest, a sha256 mismatch removes the file, a
declared length above the ceiling is refused with no file left, and a
`RLIMIT_FSIZE` below the size is refused by name before the first byte.

## Done

**Done 2026-11-14.** `cargo test -p podvm-windows download` exits 0
with three tests of `fetch::store` against an origin in memory that
serves ranges (`podvm-windows/src/download_tests.rs`): a break at
70 000 of 200 000 bytes, then a resume from that byte, gives the digest
of a clean download and the same bytes; a wrong sha256 leaves no file;
a ceiling of 1000 bytes refuses a declared 200 000 and leaves no file.
The check of `RLIMIT_FSIZE` before the first byte is podvm's
(`windows_fetch_refuses`). podvm's HTTP origin (`windows/origin.rs`)
sends `Range: bytes=4-` on the resume to a server on the loopback and
reads the `206` (`windows_origin_sends_a_range_on_a_resume`), and prints
one line for each twentieth of the object: `podvm pull windows:dos` in a
fresh home printed "8 MiB of 16 MiB" and "16 MiB of 16 MiB".

**Partial 2026-11-14.** The pre-checks of podvm: before the first
byte, `windows/pull.rs` (`room_for`) compares the size of the catalog
entry with the free disk of the store and with `RLIMIT_FSIZE`, and
refuses by name with exit 125. Under `ulimit -f 1000`, `podvm run
windows:dos` refuses with "RLIMIT_FSIZE of this process is 1024000
bytes" and writes no file; `cargo test -p podvm --bin podvm
windows_fetch_refuses` exits 0. podcrates `v0.45.0` carries the Range
requests, the `.part` file and the resume (podcrates@T-590, issue 350),
and podvm takes it in `4a02d45e` (`windows/origin.rs`). Remaining: the
progress line, and the tests of the Prove against a local Range server.

# T-1863: `windows:validationos` has no fetch by range, and the extent of the VHDX is a fixed sector

**Source:** the Windows guest review of 2026-11-14, section 5, item W4
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

`experiments/371-validationos-stream.sh` reads the UDF structure of the
Microsoft ISO and fetches only the VHDX extent. `.github/workflows/kvm.yml`
(job `windows`) fixes the extent: sector 1010, 910163968 bytes, for build
26100.9278. The review checked on 2026-11-14 that `aka.ms/DownloadValidationOS`
now redirects to build 26100.9818 (2,509,025,280 bytes; the 9278 ISO is
2,460,880,896 bytes). A new ISO moves the extent. podvm has no UDF reader in
Rust.

## Premise

winquick `src/udf.rs` (470 lines, Apache-2.0) reads the UDF directory. The
captured copy is in the references (issue 149, `references/README.md`). The
UDF layout of the ISO can change in each build, so a fixed sector is wrong.

## Approach

Add a UDF reader in Rust and use it for `windows:validationos`: read the
directory by Range requests, find `ValidationOS.vhdx`, fetch only the extent
(about 0.9 GB, not 2.5 GB), verify the sha256, store it. Resolve the build
from the pin in the catalog or from the `Location` of the `aka.ms` redirect.
Prefer a crate `pod-udf` in podcrates: podvm asks podcrates by a COORD issue.
If podcrates declines, vendor `udf.rs` under `vendor/` with its notice in
`THIRD_PARTY.md` (Vendoring rules, `docs/methodology/vendoring.md`).

## Decision

The reader belongs to podcrates first, as it is generic. Vendoring is the
fallback and needs the notice.

## Prove

`cargo test -p podvm-windows udf` exits 0, with new tests on a small
synthetic UDF image: the file is found, the extent and length are right, and
a missing file is refused by name. A new experiment (the next free number) does
a live range test against the 9278 ISO and the 9818 ISO and prints extent,
length and sha256 for each. It starts no emulator and runs on the cloud host.

## Done

**Done 2026-11-14.** podcrates `v0.45.0` carries `pod-udf`
(podcrates@T-591), so nothing is vendored. `podvm-windows/src/udf.rs`
(`extent`) gives the one byte range of a file in a UDF image; podvm reads
the image by range requests (`windows/origin.rs`, `RangeRead`) and
fetches the range as the whole object (`Extent`). `cargo test -p
podvm-windows udf` exits 0 on a synthetic image of `genisoimage -udf`
(`src/fixtures/udf.iso.gz`, 4 280 bytes): the file is found with its
extent and length, and a missing file is refused by name. Experiment 449
(`podvm windows fetch --extent`, then `curl` of the range): build 9278 at
sector 1010, 910 163 968 bytes, sha256 `063442aa...fe7f`, as experiment
371 measured; build 9818 at sector 994, 943 718 400 bytes, sha256
`a0f7900b...3000`, which podvm's own fetch gives too; each starts with
`vhdxfile`; no emulator; 3 minutes. The catalog pins that digest
(`VALIDATIONOS_VHDX_SHA256`). `podvm pull windows:validationos` in a
fresh home fetched the 900 MiB extent in 65 s, and again with the pin.
The fixed extent of `kvm.yml` stays right for build 9278, which it
names.

# T-1864: The agent of a Windows guest runs the command with `call`, so a payload that ends in `exit` times out

**Source:** the Windows guest review of 2026-11-14, section 5, item W6
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`pod-guest` `agent.rs` (`AGENT_CMD`, podcrates v0.42.0) runs the command
through `call`. A payload that ends in `exit` ends the agent, and the run
runs to the timeout. The run on 2026-09 measured it and kept it as intended
behavior (`experiments/results/windows-guest.txt`: a payload that ends in
`exit` runs to the 300 s timeout and is refused). winquick runs a child
`cmd /c`, so `exit` cannot kill the agent.

## Premise

A user expects `cmd /c exit 42` and a payload with `exit` to return their
code, as in CI. A timeout is a wrong answer for a correct command.

## Approach

Ask podcrates by a COORD issue to run the command in a child `cmd /c`, to add
a `WQREADY` marker, and to add a keep-alive mode with no shutdown for the
later warm and `exec` use. podvm takes the new tag and updates the result
file. The stdin of the command stays NUL.

## Decision

The change is in `pod-guest`, so podcrates owns it. podvm owns the
experiment and the record.

## Prove

A new experiment (the next free number) runs the case "payload ends in `exit`"
on the ValidationOS image under TCG on the cloud host, and it returns the code
of the payload and not a timeout. `cmd /c exit 42` still gives 42. The result
goes under `experiments/results/`.

## Correction

**Corrected 2026-11-15.** The cloud host cannot hold the Prove: under TCG
the console of Validation OS does not draw within 15 minutes (the screen
dumps of the Partial below), so no command reaches the agent there. The
proof is the same experiment under KVM, in `kvm.yml`.

## Done

**Done 2026-11-15.** Experiment 450 passes under KVM in `kvm.yml` run
43672193303 (request 383), at podcrates `v0.49.0`: `exit 42` gives 42,
`cmd /c exit 42` gives 42, and `echo out & exit 7` prints `out` and gives
7; none is a timeout, and no emulator stays. The two timeouts of run
43660534832 did not come back (issue 380 keeps the question open).

**Partial 2026-11-14.** podcrates `v0.45.0` runs the command in a child
`cmd /c` (podcrates@T-592). Experiment 450 (`450-windows-agent-exit.sh`)
holds the three cases of the Prove, but its first clause, `windows setup`
of the 9818 VHDX, failed on the cloud host under TCG in four runs
(274 s to 985 s): "the installer wrote no SETUP.TXT". The readiness of
`v0.45.0` waits for a screen that settles; its 5 s took a still screen
at about 30 s for the shell. podvm now asks 60 s under TCG and 15 s
under KVM (`podvm_windows::ready_for`, estimates), and the setup still
failed: screen dumps at about 3 and 4 minutes show a black screen with
only the pointer, so the guest had no console yet, and a black screen
also settles. The proof moves to KVM with T-1867 (`kvm.yml`), where the
boot is fast. One run also found T-1893.

**Partial 2026-11-15.** With podcrates `v0.48.0` (`Sign::After`), the
setup under TCG on the cloud host still writes no SETUP.TXT, with a
fixed wait of 900 s (1813 s in all) and of 300 s. Screen dumps after the
keys, at 330 s, 420 s and 520 s, show the same black screen with the
pointer. Under KVM, `windows setup` passed in 37 s (`kvm.yml` run
43657522107), and experiment 450 failed there only on its own output
path (fixed in `a52d483d`). The proof stays on KVM: run request 377.

**Partial 2026-11-15, KVM.** `kvm.yml` run 43660534832 at `a52d483d`:
setup passed in 37 s; `cmd /c exit 42` gave 42 in 50 s, and `exit 42`
and `echo out & exit 7` each timed out at 600 s. Since the drop of the
`cmd /c` prefix, the first two runs gave the agent the same line, so one
cold boot of two does not reach the shutdown, whatever the command. The
ask is COORD-120 (issue 380); the clause that remains is the same.

# T-1865: The plan of a Windows guest has no NIC, no CD-ROM, no USB media, no VNC socket and no serial channel

**Source:** the Windows guest review of 2026-11-14, section 5, item W9
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

The boot line of `pod-guest` `plan.rs` (podcrates v0.42.0) is fixed: `-M q35`,
two OVMF pflash drives, a qcow2 overlay on NVMe, a mailbox disk on NVMe,
`-vga std -display none -nic none`, QMP on a socket. It has no option for a
user-mode NIC with host forwards, virtio devices, an install ISO as CD-ROM,
USB mass storage, a VNC socket, a serial channel for a guest agent or Hyper-V
enlightenments. `--podvm-qemu-arg` is the only way in.

## Premise

The install builder (T-1867) needs a NIC, a CD-ROM, USB media and USB input.
The guest agent (T-1868) needs a virtio-serial channel. ValidationOS has no
network driver, so its run keeps `-nic none`.

## Approach

Ask podcrates by a COORD issue for plan options: NIC (`user` with `hostfwd`),
virtio devices, CD-ROM and USB media, a VNC socket, a serial channel and the
Hyper-V flags of T-1877. `-nic none` stays the default of the mailbox run. In
podvm, pass the options from the flags. T-1867 may use `--podvm-qemu-arg` until
the tag arrives.

## Decision

The plan is in `pod-guest`, so podcrates owns it.

## Prove

`cargo test -p podvm-windows plan_options` exits 0, with new tests of the
argv for each option and a test that fails when a NIC device appears in the
argv of a ValidationOS run (the check that winquick has). `podvm windows run`
of ValidationOS keeps `-nic none`.

## Done

**Done 2026-11-14.** podcrates `v0.45.0` carries the plan options
(podcrates@T-593). `podvm-windows/src/options.rs` gives `mailbox()` (no
NIC, no media) for ValidationOS and DOS, and `desktop(accel, forwards)`
(a user-mode `e1000e` NIC with forwards on the loopback, a USB tablet, a
virtio RNG, and the Hyper-V flags under KVM only) for the install of
T-1867. `windows run`, `setup` and the DOS run use `mailbox()`.
`cargo test -p podvm-windows plan_options` exits 0: a ValidationOS plan
has `-nic none` and no `e1000`, `virtio-net`, `netdev` or `hostfwd`; a
desktop plan names each device, and `hv_` only under KVM.

# T-1866: There is no generator of the unattended answer file or of the USB FAT media

**Source:** the Windows guest review of 2026-11-14, section 5, item W8a
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

A full Windows install needs an `autounattend.xml` and media on which
Setup finds it. podvm has neither. `pod-guest/src/fat16.rs` builds a FAT16
volume in Rust (16 MiB behind an MBR) and needs no host tool.

## Premise

Setup finds the answer file at the root of a removable drive or a CD. The
plan is a USB mass storage FAT image (`-device usb-storage`). The review did
not run this; T-1867 proves it. The LabConfig bypass for Windows 11
(`BypassTPMCheck`, `BypassSecureBootCheck`, `BypassRAMCheck`) is taken from
dockur/windows `assets/win11x64.xml` lines 93-106 and is not tested here.

## Approach

Write pure functions in `crates/podvm-windows` that build the answer file
from a template for 11, 2025 and 10: GPT layout for UEFI, edition by name,
locale, a local account `podvm` with AutoLogon for the first logon, OOBE
skipped, the LabConfig bypass for 11, RDP on (`fDenyTSConnections=0` and the
firewall group), no sleep, and a `FirstLogonCommands` chain that ends with a
`READY` marker and a shutdown. The password is random for each machine, and is
never placed in argv or a log (`docs/decisions.md` and AGENTS.md section 7).
Write the XML into a FAT image with the writer of `fat16`.

## Decision

The template is in the binary and the user does not edit it. The password
goes to the machine record with mode 0600 (T-1869 prints it on request).

## Prove

`cargo test -p podvm-windows answer_file` exits 0, with new tests: golden

## Done

**Done 2026-11-14.** podcrates `v0.45.0` writes long names in `fat16`
(podcrates@T-610). `podvm-windows/src/media.rs` writes the stick:
`autounattend.xml` in a FAT image with mode 0600, and its medium, a
read-only USB drive on the xHCI bus. `cargo test -p podvm-windows
answer_file` exits 0 with five tests: the well-formed XML of each target
(before), the random password (before), the golden files of 11, Server
2025 and 10 (`src/golden/`, `PODVM_BLESS=1` writes them again), the round
trip of the image through the reader of `fat16`, and one `usb-storage`
line with `readonly=on` and no password in any argument. The boot of an
install with this stick is T-1867.

**Partial 2026-11-14.** The answer file: `podvm-windows/src/answer.rs`,
a pure `xml(&Answer)` for Windows 11, Server 2025 and Windows 10 (GPT
for UEFI, the image by its index, the locale, one administrator `podvm`
with one automatic logon, the out-of-box screens skipped, Remote Desktop
and its firewall group on, no sleep, and a first logon that writes
`PODVM-WINDOWS-READY` on COM1 and shuts down; the LabConfig keys for 11
only), and `password()`, 20 characters from `/dev/urandom`. Tests:
`answer_file_is_well_formed_for_each_target` (each element closes; the
index, the marker, Remote Desktop; LabConfig for 11 only; the password
escaped and in its two places only) and
`answer_file_password_is_random_and_complex`. The index of the server
image (2, the Standard edition with the Desktop Experience) is an
estimate until T-1867 reads the WIM. The clause that remains: the USB
FAT media, which needs the long name `autounattend.xml` that `fat16` of
`pod-guest` does not write (8.3 only): COORD-109 (issue 360) asks
podcrates; and the golden files, the round trip through `fat16` and the
pinned `-device usb-storage` line of the Prove come with it.
files for 11, 2025 and 10, XML well-formedness, a round trip of the FAT image
through the reader of `fat16`, a test that the password is not in any argv, and
a test that pins the `-device usb-storage` line.

# T-1867: `podvm pull windows:11` cannot install a full Windows guest

**Source:** the Windows guest review of 2026-11-14, section 5, item W8b
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** L
**Status:** done

## Problem

There is no route for a full Windows 10, 11 or Server install
(`crates/podvm/src/windows/mod.rs:57-69` and `:121-130` refuse what it
does not route). The setup of today (`pod_guest::provision`) only prepares
the ValidationOS image and sleeps the whole wait with no readiness check.

## Premise

The install uses devices with inbox Windows drivers: q35, OVMF, NVMe root
disk, the ISO as `ide-cd`, an `e1000e` NIC on slirp, `-vga std`, and
`qemu-xhci` with `usb-kbd` and `usb-tablet`. The stock ISO asks "Press any key
to boot from CD or DVD" under UEFI; the plan sends keys through QMP every 500 ms
for the first 20 s (`qmp::Monitor::keys` exists). Install time under KVM is
15 to 40 min (estimate). Under TCG it is hours (estimate). The review ran none
of this. The "press any key", the answer-file discovery on USB and the
LabConfig bypass on the current 25H2 build are taken from other tools and may
need an ISO repack.

## Approach

Build the installer on T-1865 (or `--podvm-qemu-arg` until then) and T-1866:
boot the ISO with the answer media, send the keys, watch the guest from
outside (QMP `screendump` every 30 s and the `READY` marker), print the
phases `copying files`, `installing` and `first logon` with elapsed time,
apply a hard timeout, then `qemu-img convert` the disk into `golden.qcow2`
with no backing file. The ISO stays in the cache. Refuse TCG by default and
name `--accel tcg` and the expected time in the refusal. Check the disk and
`RLIMIT_FSIZE` before the first write (T-1862). Disk 64 GiB sparse, 4 GiB
and 2 CPUs by default, all overridable.

## Decision

`podvm pull windows:2025` is the first proof (it has no TPM check), then
`windows:11`. ValidationOS and DOS stay allowed under TCG.

## Prove

A new experiment (the next free number) on `kvm.yml` (T-1682) runs `podvm pull
windows:2025` and then `windows:11`. It records the wall clock of each, checks
that `golden.qcow2` has no backing file, that the digest of the vendor ISO is
unchanged, that no emulator is left, and that a refusal under TCG names
`--accel tcg`. Record the first real install time; until then it is a dash.
The proof runs on `kvm.yml` (T-1682), because a cloud session has no `/dev/kvm`. `cargo test -p podvm-windows install_plan` exits 0, with new tests
of the phase lines and of the TCG refusal.

## Correction

2026-11-15. The Prove names `--accel tcg`, and `podvm pull` has no
`--accel` flag: the switch of the accelerator is `PODVM_MACHINE_ACCEL`
(T-1871, call C16). The refusal names `PODVM_MACHINE_ACCEL=tcg` and the
`--accel tcg` of this entry. The first run of experiment 452 installs
`windows:2025` only; `windows:11` follows when 2025 passes, on its own
runner (the room of one runner is for one install).

## Done

**Done (2026-11-17).** Each clause of the Prove ran on `kvm.yml` (T-1682), experiment 452, with `PODVM_MACHINE_ACCEL` left to its default (KVM):
- `windows:2025` (run 44037861805, on `0da1a9c`): installed in 9m17s (8 GiB, 4 CPUs) and 8m41s (4 GiB, 2 CPUs); the pull with its two downloads 702 s and 752 s; `run windows:2025 ver` prints "Microsoft Windows [Version 10.0.26100.32230]".
- `windows:11` (run 44041116169, on `acb8f37`, `kvm.yml` input `windows=11`): installed in 11m21s (8 GiB, 4 CPUs) and 13m29s (4 GiB, 2 CPUs); the pull 758 s and 1309 s; `run windows:11 ver` prints "Microsoft Windows [Version 10.0.26200.6584]".
- In each of the four legs: the golden image has no backing file (64 GiB virtual, 15.4 to 16.5 GiB on the disk), the sha256 of the vendor ISO is its pin, no emulator stays, and the refusal under TCG before the job gets `/dev/kvm` names `PODVM_MACHINE_ACCEL=tcg` (the step "experiment 452, the refusal under TCG").
- `cargo test -p podvm-windows install_plan` exits 0.

The first real install times replace the dash: about 9 min for `windows:2025` and 11 to 13 min for `windows:11` under KVM on a hosted runner. The guest tools of T-1868 report an empty `TOOLS.TXT` on both images; that is T-1868, not this entry.

**Partial (2026-11-17, windows:2025 installs).** Run 44037861805 (`kvm.yml`, `only=install`, on `0da1a9c`): experiment 452 passes on both legs for `windows:2025`. `podvm pull windows:2025` installs under KVM in 9m17s (8 GiB, 4 CPUs) and 8m41s (4 GiB, 2 CPUs): first logon at 6m34s and 6m38s, `ready` at 6m54s and 7m12s, with 16.35 and 16.65 GiB on the root disk; the whole pull, with the download of the two ISOs, took 702 s and 752 s. The golden image `windows-2025.golden.qcow2` has a virtual size of 64 GiB, 16.2 and 16.5 GiB on the disk, and no backing file (clause 2); the sha256 of the ISO is its pin (clause 3); no emulator stays (clause 4); `podvm run windows:2025 ver` prints "Microsoft Windows [Version 10.0.26100.32230]" (rc 0, in 15 s and 64 s; clause 5). The causes, in order: the root disk in the tmpfs of `$XDG_RUNTIME_DIR` (run 44017901200), `-no-reboot` (run 44021345080), and no password of the built-in Administrator in the OOBE of Windows Server (run 44037861805 passes with it). `kvm.yml` takes the input `windows` (2025, 11 or 10) for the job `install`. Remaining: `windows:11` on its own run.

**Partial (2026-11-17, the OOBE).** Run 44021345080 (`kvm.yml`, `only=install`, on `2bd8852`, with no `-no-reboot`): both legs ran through the reboot of Setup and reached the phase `installing` at 424 s and 446 s (the specialize pass wrote its marker); the root disk held 17.33 and 17.43 GiB. Then the guest waited until the bound of 2 h: the screen at 746 s shows the OOBE page "Customize settings", which asks for a password of the built-in Administrator, and the screen is black from then on. Windows Server asks for it where the answer file gives no `UserAccounts/AdministratorPassword`. The answer file now sets it to the random password of the install (the golden files changed; the unit test counts three places of the password). Remaining: the run to the golden image, then `windows:11`.

**Partial (2026-11-17, past the apply).** Run 44017901200 (`kvm.yml`, `only=install`, on `dd02f53`) proves the cause of the stall: with the work directory in the store, the root disk grew to 15.67 GiB in under 6 min (the store had 104 GiB free), and the log of Setup on the root disk ends with "Finalize: Clearing update and shutdown key after successful finalize" and "SetupManager: Requesting reboot of system" (8.5 k lines more than before). Clause 3 passes (the ISO of the entry, `7b052573...`). The install then ended at the first reboot: "the emulator exited in the phase \"copying files\"", because `pod-guest` gives each run `-no-reboot`. The install now drops `-no-reboot` from its own argv (`root_bus::rebooting`, with a unit test); it ends on the power-off of its answer file, and its deadline bounds a reboot loop. Remaining: the run that goes through the reboots to the golden image, then `windows:11`.

**Partial (2026-11-17, the cause).** Run 44000335653 (`kvm.yml`, `only=install`, on `b5dd321`): with `<Compact>false</Compact>` the apply is no longer compact ("Apply WIM file PathForNewOSFile, index 2"), and it still stops at "Image apply. Progress: 3" (and 1 in the other leg), so compact mode is not the cause. The probable cause: the install staged its per-run directory, with the blank root disk and the two sticks, under `$XDG_RUNTIME_DIR`, which is `/run/user/UID` on a hosted runner, a tmpfs of about 10% of the memory (some 1.6 GB). The root disk stopped at 1.51 to 1.53 GiB in each run since 43689812413, both disks of the guest stopped their writes in the same seconds (the root disk and the log stick, on two controllers), the guest ran on to the dialog "installation has failed", and no error reached a log on disk. `preflight` counted the room in the store, not in that directory. The install now puts its work directory (the root disk, the answer stick and the log stick) in the store, beside the ISO (`windows/install_dir.rs`); it is removed at the end, unless `PODVM_WINDOWS_KEEP`. Also fixed: clause 3 of experiment 452 read the first `.iso` of the store, which is now the virtio-win CD of T-1868 ("the ISO changed"); it reads the file of the catalog entry. Remaining: the run that proves it.

**Partial (2026-11-17, compact).** Run 43982761871 (`kvm.yml`, `only=install`, on `a1f5643`; both legs failed as before) copied WinPE's own logs (`PELOGS\XWIN`): `X:\Windows\setupact.log` holds 10 lines, the start of the new Setup (`SetupPrep.exe /boot`), and `setuperr.log` is empty, so the error is not in WinPE's logs. The log of the root disk (`$Windows.~BT\Sources\Panther\setupact.log`, 2765 lines) shows the operation "Apply WIM file PathForNewOSFile (compact), index 2", with the warning "CI EAs cannot be applied at this time" (`0xc144012e`), and ends at 00:02:33 at "Image apply. Progress: 4". The loop of the log stick made its last pass at 00:02:29, so each write of the guest stops in the same seconds; the screen shows "14% complete" at 344 s and the dialog "Windows Server installation has failed" at 7200 s. The setup ISO is the vendor file as fetched (sha256 checked), not a copy that podvm writes. The answer file sets no `Compact`, and Setup applies the image compressed (WOF). The answer file now sets `<Compact>false</Compact>` in `ImageInstall/OSImage` (the golden files changed). Remaining: that run; if it stops in the same way, the next suspect is the read of the ISO past about 2 GiB (the emulator's reads stopped at 2.14 to 2.22 GB in each sampled run).

**Partial (2026-11-16, the log stick ran).** Run 43898543916 (`kvm.yml`, `only=install`, on `c31b708`, both legs failed as before): the log stick worked in both legs (`install-shots/winpe/PELOGS` of each artifact). WinPE's modern Setup (`SetupHost.exe /Install /Boot`, `X:\$Windows.~BT\Sources\Panther\setupact.log`, 2126 lines) copies the layout of the ISO to `H:\$Windows.~BT` and ends at 15:58:23 with "SetupHost Logging End", with the scratch path `X:\windows\Panther`; its `setuperr.log` holds only the errors of an offline host. The list of the logs on X: names `X:\Windows\setupact.log` and `X:\Windows\setuperr.log`, which the loop did not copy: the apply of `install.wim` and its error are probably there. The loop made 5 passes in 35 min (not one each 30 s): the list of each `.log` of X: in each pass is the likely cost. The loop now copies `X:\Windows\*.log` and `winpeshl.log` to `PELOGS\XWIN` and lists the logs in its first pass only. Remaining: that run.

**Partial (2026-11-16, the WinPE logs).** The error of Setup is not on the root disk (run 43783602911), so the install now keeps the logs of WinPE. `podvm pull windows:NAME` attaches a second USB stick, writable, `pelogs.img` beside the root disk, with one script, `PVLOGS.CMD` (`crates/podvm-windows/src/pelogs.rs`). The answer stick stays read-only, as it holds the password. The first `RunSynchronous` command of the windowsPE pass finds the stick by the script and starts it with `start`, so Setup does not wait for it (the golden files changed). The script copies `X:\Windows\Panther`, `X:\$Windows.~BT\Sources\Panther`, `X:\Sources\Panther`, `X:\Windows\INF\setupapi*.log` and `X:\Windows\Logs` to `PELOGS` on the stick each 30 s, with a list of the `.log` files of X: and a time stamp. `PODVM_WINDOWS_KEEP_FAILED=DIR` also keeps the stick as `DIR/pelogs.img`. After a failure, the job `install` of `kvm.yml` keeps the image and its files (a read-only loop mount at 1 MiB) in `install-shots/winpe/` of its artifact, for example `install-shots/winpe/PELOGS/XPANTHER/setuperr.log`. `cargo test -p podvm-windows` exits 0 with 33 tests, two of them new. No guest ran this change. Remaining: a run of the job `install`, then the cause in those logs.

**Partial 2026-11-15.** `podvm pull windows:2025` (and `11`, `10`)
checks the answer file, the accelerator and the room before the download
(`crates/podvm/src/windows/install.rs`, `preflight`), then fetches the
ISO and installs it: a blank sparse 64 GiB qcow2, the ISO as the boot
CD-ROM, the answer stick on USB, the desktop options (T-1865), Enter each
500 ms for 20 s through QMP, and a watch from outside that prints the
phases `booting the setup ISO`, `copying files` (the root disk holds
256 MiB), `installing` (the specialize pass writes
`PODVM-WINDOWS-SPECIALIZE` on COM1), `first logon` and `ready`, each
with the elapsed time. After the guest powers off, `qemu-img convert`
writes `windows-NAME.golden.qcow2` with no backing file into the store,
and the random password goes beside it (mode 0600). TCG is refused unless
asked, with the bound (16 h, estimate). The answer file writes no empty
`RunSynchronous` now (the golden files changed). `cargo test -p
podvm-windows install_plan` exits 0 with five tests (the phases, the
lines, the refusal, the bounds, the markers). On the cloud host, a stand-in
ISO of 10 MiB under TCG booted the emulator line to the shell of the
firmware, the deadline override stopped it at 45 s, and no emulator
stayed. `kvm.yml` has the job `install` (experiment 452: the refusal
under TCG before the job gets /dev/kvm, then the install). The clauses
that remain: the run of the job under KVM, the first real install time
(a dash until then), and `windows:11`.

The install also puts the mailbox agent into the golden image: the
mailbox of the install holds the agent and its installer, and the first
logon runs the installer after the `READY` marker (`answer::AGENT_SETUP`);
the driver reads `SETUP.TXT` back and names a missing agent. `podvm run
windows:2025 ver` then boots the golden image and runs the command through
the mailbox (T-1861). Experiment 452 checks it (clause 5).

**Partial (2026-11-15, night).** Run 43709734103 (request 411) ran the install of `windows:2025` under KVM in three legs: the QEMU of Ubuntu (8.2), the QEMU of Ubuntu with no Hyper-V flags (`PODVM_WINDOWS_HYPERV=0`), and podvm's static QEMU 9.2 (it failed earlier, in the TCG refusal step, which needs a QEMU on PATH; fixed in `e69bd045`). Both install legs wrote 1.53 GiB to the disk in the first 5 minutes and none after; the screenshots show "Installing Windows Server, 56% complete" from minute 5, and the last screenshot of the leg with no Hyper-V flags shows the dialog "Windows Server installation has failed". So Setup fails at the apply of the image, and neither the QEMU nor the Hyper-V flags is the cause. `PODVM_WINDOWS_KEEP_FAILED=DIR` now keeps the root disk of a failed install (`windows/install.rs`, `keep_failed`), and the job mounts it read-only after a failure (`qemu-nbd`, `ntfs3`) and keeps `setupact.log` and `setuperr.log` of each Panther directory in its artifact. The job runs one leg now.

**Partial (2026-11-15, Panther).** Run 43726557269 (`kvm.yml`, `only=install`, request 419) kept the disk of the failed install and copied Setup's logs out of it (`$Windows.~BT\Sources\Panther`). `setuperr.log` holds only the errors of an offline host (OneSettings 0x80072EE7, the BitLocker probe 0x8031004A). `setupact.log` ends 37 s into the apply of `install.wim` index 2 from the setup ISO (E:) to the root disk (G:), at "Image apply. Progress: 5", and holds nothing after it. The screen after 2 h shows the spinner alive at 13%. So the guest runs and its I/O stops, with no error. The QEMU of Ubuntu and the Hyper-V flags were ruled out before (run 43709734103). The root disk is an emulated NVMe device (`nvme,drive=root`, pod-guest), and the ISO is `ide-cd` on AHCI. `PODVM_WINDOWS_ROOT_BUS=sata` now puts the root of the install on AHCI port 2 (`ide-hd`), and the job `install` has a second leg with it. Remaining: that run; a green SATA leg names the NVMe device, and the fix then goes to pod-guest.

**Partial (2026-11-15, the root bus).** Run 43740331439 (request 432): the leg with the root on SATA (`PODVM_WINDOWS_ROOT_BUS=sata`) stopped as the leg on NVMe: in the apply of `install.wim` from the ISO (`E:\Sources\Install.wim`, Panther at "Image apply. Progress: 1" on SATA and 5 on NVMe), with 1.53 GiB on the disk from minute 5 to the bound of 2 h. Each run since 43689812413 stopped at 1.53 GiB. So the bus of the root is not the cause; the source is the common part: the setup ISO of 8 152 356 864 bytes on `ide-cd`. `PODVM_WINDOWS_ISO_BUS=usb` now puts the ISO on a USB CD (`usb-bot` and `scsi-cd` on the xHCI bus), and the second leg of the job `install` uses it in place of the SATA leg. Remaining: that run.

**Partial (2026-11-15, the ISO bus).** Run 43754060132 (request 433): the leg with the setup ISO on a USB CD (`PODVM_WINDOWS_ISO_BUS=usb`, `usb-bot` and `scsi-cd`) stopped as the leg on `ide-cd`: 1.53 GiB on the disk from minute 5 to the bound, Panther at "Image apply. Progress: 5". So neither the bus of the root (run 43740331439) nor the bus of the ISO is the cause. The job `install` now runs one leg, and samples the emulator each 5 min: its CPU ticks, its I/O bytes (`/proc/PID/io`) and the size of the root disk. A busy emulator with no I/O is the guest (a spin, or the compact apply of `install.wim`); an idle one waits on a request. Remaining: that run.

**Partial (2026-11-16, the sampler).** Run 43767666467 (request 434): the sampler of the emulator shows the stall. Until minute 20 the emulator takes one core and reads the ISO; from then its CPU falls to about 7% (some 2 000 ticks for each 5 min), its reads stop at 2.14 GB, and its writes grow only by its own logs. So the guest waits, and no bus is the cause (the root on SATA and the ISO on USB stopped alike). The guest of an install had the defaults: 4096 MiB and 2 CPUs. `PODVM_WINDOWS_INSTALL_MEM` (as `--podvm-mem`) and `PODVM_WINDOWS_INSTALL_CPUS` now set them for an install, and the job `install` has a second leg with 8 GiB and 4 CPUs. Remaining: that run.

**Partial (2026-11-16, the dialog).** Run 43783602911 (request 441): both legs, 4096 MiB with 2 CPUs and 8 GiB with 4 CPUs, stopped as before: 1.53 GiB on the disk from minute 6 to the bound of 2 h, and `setupact.log` ends in the apply of `E:\Sources\Install.wim` index 2 (`Image apply. Progress: 6` and `4`). `setupact.log` shows the 8 GiB (`MEMORYTRACK_P: Total for process : 8583327744`), so the setting took effect. `setuperr.log` holds only the errors of an offline host. New: the screenshots show the dialog "Windows Server installation has failed" in both legs, from 1230 s (4 GiB, after "14% complete" at 330 to 930 s) and from 340 s (8 GiB). The emulator takes about one core for the whole wait, and its reads stay at about 2.19 GB from minute 10. So Setup fails in the apply within minutes, and the two hours are the guest on the dialog; the memory and the CPUs are not the cause. The error of Setup is not on the root disk: Setup probably wrote it to the RAM disk of WinPE (`X:\Windows\Panther`, `X:\$Windows.~BT`). Remaining: keep those logs before the power-off (for example a step of the answer file, or a close of the dialog through QMP so that Setup writes its error), then the cause.

# T-1868: A full Windows guest has no `exec`, `cp`, graceful `stop` or readiness probe

**Source:** the Windows guest review of 2026-11-14, section 5, item W10
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

The mailbox runs one command for each boot. A running full Windows guest has
no way to run a command, copy a file or stop in a graceful way.

## Premise

The QEMU Guest Agent offers `guest-ping`, `guest-exec`, `guest-exec-status`,
`guest-file-open`, `guest-file-read`, `guest-file-write`, `guest-file-close`,
`guest-get-osinfo` and `guest-shutdown`. The virtio-win tools install it as a
service, and it talks over virtio-serial. ValidationOS cannot run it (no
Windows Installer service, no PnP service), so ValidationOS keeps the
mailbox. `pod-guest/src/qmp.rs` is a client of the same style.

## Approach

Add the virtio-win guest tools to the install chain of T-1867 (a pinned
virtio-win ISO in the catalog, as a third CD). Write a JSON client of the agent
over a Unix socket (a crate `pod-qga` in podcrates, or in podvm). Add `podvm
exec NAME -- CMD` (exit code passes through, 0 to 124), `podvm cp` in both
directions, a graceful `stop` and the `guest-ping` readiness probe. The first
version needs the socket of T-1865.

## Decision

The client is generic, so podvm asks podcrates by a COORD issue first. If
podcrates declines, podvm owns it.

## Prove

`cargo test -p podvm-windows qga` exits 0, with new tests against a fake
socket. On the golden image of T-1867: `exec -- ver` returns the exit code,
a `cp` round trip keeps the sha256, and `stop` is graceful. The proof runs on `kvm.yml` (T-1682), because a cloud session has no `/dev/kvm`.

## Correction

**Amended 2026-11-15.** The ask to podcrates is COORD-127 (issue 393): a
client of the QEMU Guest Agent (`guest-ping`, `guest-exec`, the file calls,
`guest-shutdown`) and the plan option of its channel. The machines of
T-1870 are the running guests that it serves.

## Done

**Done (2026-11-17).** Run 44059854830 (`kvm.yml`, `only=install`, `windows=2025`, on `d16e303`): experiment 452 passes on both legs with clause 7, on the golden image of T-1867. A detached machine (`run -d --name pv452-2025 windows:2025`) answers `exec ver` with rc 0 and "Microsoft Windows [Version 10.0.26100.32230]", `exec exit 7` gives 7, a `cp` of 3 MB to `C:\Users\Public\` and back gives rc 0 both ways with the same sha256, and `stop` ends with rc 0 and `"ended":"stopped by podvm stop (guest-shutdown)"`: the graceful stop through the QEMU Guest Agent. The clause takes 14 s and 16 s. The guest tools of the install report `drivers` and `agent` 0 or 3010 (no warning). `cargo test -p podvm-windows qga` exits 0 (9 tests against a stand-in agent socket). The readiness probe (`guest-ping`) gates each `exec` and `cp`.

**Partial (2026-11-17, attempt 2).** The failed leg of run 44050312708 (4 GiB, 2 CPUs) passed in attempt 2: installed in 12m19s, `run windows:2025 ver` rc 0 in 19 s. So the bound of 600 s of attempt 1 was not a slow first boot; the agent of that boot did not start, once in two runs of the leg (a dash for the cause; watch it). Experiment 452 has a clause 7 for this entry: on the golden image, `run -d --name pv452-NAME`, `exec ver` (rc 0 and the version), `exec exit 7` (rc 7), a `cp` of 3 MB to `C:\Users\Public\` and back with the same sha256, and `stop` (rc 0, with the `ended` of `machine.json`). Remaining: that run.

**Partial (2026-11-17, the tools install).** Run 44050312708 (`kvm.yml`, `only=install`, `windows=2025`, on `764b40c`): neither leg warns about the guest tools, so `TOOLS.TXT` read `drivers=0|3010 agent=0|3010` in both (the fix of `agent=0>`). The leg with 8 GiB and 4 CPUs passes experiment 452 (installed in 10m36s; `run ver` rc 0 in 17 s). The leg with 4 GiB and 2 CPUs installed in 11m15s, then `run windows:2025 ver` failed at the bound of 600 s: "the agent did not write WQREADY.TXT". Before the guest tools, the same leg answered `ver` in 64 s and 117 s (runs 44037861805, 44041116169). A probable cause, not measured: the first boot of the golden image ends the setup of the drivers (a `3010` of `msiexec` wants a restart), which is slow on 2 CPUs. The failed leg runs again (attempt 2) to tell a slow first boot from a stop. Remaining: that attempt; then `exec`, `cp` and `stop` on the golden image (the Prove).

**Partial (2026-11-17, the report).** The probable cause of the empty `TOOLS.TXT` of runs 44037861805 and 44041116169: the line `echo drivers=%D% agent=%G%> "%R%"` of `VT.CMD`. With `G=0`, cmd reads `agent=0> "%R%"` as the redirection of handle 0 (`=` is a delimiter of cmd), so the file was made empty and the line went to the console; `sc query QEMU-GA >> "%R%"` then added its text, whose first line is empty. The driver read that empty first line. The script now puts each redirection of the report before its `echo` (`>"%R%" echo ...`), a unit test refuses `%G%>`, and the warning of a bad report gives the whole text (300 characters) and its length. Remaining: an install that reads `drivers=0 agent=0` (or 3010), then the Prove of this entry on the golden image.

**Partial (2026-11-17, the tools of the golden image).** Run 44037861805 installed `windows:2025` to its golden image, and the driver read `TOOLS.TXT` of the mailbox as an empty text: "the install of the guest tools reported \"\", so `podvm exec` and `podvm cp` cannot reach a machine of this image". So `VT.CMD` wrote no line, or did not run, at the first logon. Remaining: the cause of the empty `TOOLS.TXT` (the screenshots and the mailbox of a run), then the Prove of this entry on the golden image.

**Partial (2026-11-16).** podcrates `v0.63.0` carries `pod-qga` (COORD-127), and podvm uses it. The catalog pins the virtio-win CD 0.1.302 (`podvm_windows::catalog::VIRTIO_WIN`: the URL of the Fedora project, 877 373 440 bytes, the sha256 that podvm measured over its bytes on 2026-11-16). `podvm pull windows:NAME` fetches it and attaches it as one more CD-ROM, with the channel of the agent. The first logon runs `VT.CMD` from the mailbox before the `READY` marker (`podvm_windows::guest_tools`): it installs `virtio-win-gt-x64.msi` and `guest-agent\qemu-ga-x86_64.msi` with `msiexec /qn` and writes the exit codes to `TOOLS.TXT`, which the driver reads back (the golden files changed). A machine of `run -d windows:NAME` (flavor `desktop`) has the virtio-serial channel `org.qemu.guest_agent.0` on a socket beside its QMP socket (`machines::qga_socket`). `podvm exec NAME CMD` waits for `guest-ping` (at most 300 s, estimate), runs `cmd.exe /d /c CMD` and gives its exit code in 0 to 124; `-w` adds `cd /d DIR &&`, and `-e` and an argument with a double quote are refused by name. `podvm cp` copies one file either way in chunks of 1 MiB (`NAME:C:\path`; a guest path that ends with `\` is a directory). `podvm stop` sends `guest-shutdown` and waits at most 120 s (estimate) before the ACPI power-off, QMP `quit` and SIGKILL. A DOS or ValidationOS machine keeps the mailbox, and these verbs refuse it by name (`crates/podvm/src/windows/machine/agent.rs`, `crates/podvm-windows/src/qga.rs`). `cargo test -p podvm-windows qga` exits 0 with nine tests against a stand-in agent on a Unix socket (the channel line, the probe and its bound, the exit code, the refusals, a round trip of more than 2 MiB, the names of `cp`, the shutdown). On the cloud host, the debug binary against a stand-in agent, with a sleep process as the emulator: `exec ver` 0, `exec exit 7` 7, `-e` 125, a `cp` round trip of 3 MB kept its sha256, and `stop` ended as `guest-shutdown`. No guest ran this change. Remaining: the run on `kvm.yml`: `podvm pull windows:2025` with the new chain and `TOOLS.TXT` with `drivers=0 agent=0`, then `run -d --name w windows:2025`, `podvm exec w ver` (exit 0), `podvm exec w exit 7` (exit 7), a `cp` round trip with the same sha256, and `podvm stop w` that ends as `guest-shutdown`.


# T-1869: A Windows guest has no `-p`, no RDP check, no VNC, no screenshot and no `creds`

**Source:** the Windows guest review of 2026-11-14, section 5, item W11
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** partial

## Problem

A guest started by `podvm windows run` has `-nic none` and `-display none`.
It publishes no port and offers no desktop.

## Premise

QEMU user-mode networking needs no root and no tun. `-p HOST:GUEST` becomes
`hostfwd=tcp:127.0.0.1:HOST-:GUEST`. The review (6, item 14) notes that the
guest reaches the host loopback at 10.0.2.2 as in the Linux machine tier
(experiment 421); whether that stays on for Windows is open. Slirp gives no
ICMP echo to the internet, so `ping` fails while `curl` works. This is not
measured here.

## Approach

Add `-p` (loopback by default, `0.0.0.0:` only if written, a free port when no
host port is named), `podvm port NAME PORT`, the readiness chain (agent
answers, TCP 3389 accepts, X.224 confirm that podvm sends itself), `podvm
windows rdp`, `vnc` (a Unix socket), `screenshot` (QMP `screendump`) and
`creds`. The run prints a hint line and never the password. Full Windows gets
a user-mode NIC and `--podvm-net none` turns it off, as for the Linux machine
tier. Document the `ping` oddity in `docs/limits.md`. Decide the policy for
10.0.2.2 in this entry and record it in `docs/decisions.md`.

## Decision

The default is no published port and no host folder.

## Prove

After `run -d -p 3389:3389 windows:2025` the host sees the RDP confirm,
`podvm port` prints the host port, and `--podvm-net none` makes an outbound
`curl` in the guest fail. `cargo test -p podvm windows_ports` exits 0, with new
tests of the `hostfwd` line and of the loopback default. The proof runs on `kvm.yml` (T-1682), because a cloud session has no `/dev/kvm`. It needs
T-1865, T-1867 and T-1870.

## Done

**Partial 2026-12-04.** `podvm windows rdp NAME [--podvm-timeout S]`
sends the X.224 Connection Request of an RDP client to the forward of
3389/tcp and waits for the Connection Confirm (300 s by default, an
estimate), then prints the address (`podvm_windows::rdp`,
`crates/podvm/src/windows/machine/rdp.rs`). `podvm windows creds NAME`
prints the user `podvm` and the password from the file of mode 0600 beside
the golden image; `run -d` of a desktop prints one hint line with the two
verbs and never the password. `--podvm-net none` on `run -d` keeps the
NIC for `-p` and sets `restrict=on` (the record field `net`), so the guest
reaches no address. The policy of 10.0.2.2 is call C36 of
`docs/decisions.md`: the guest reaches the loopback of the host as the
Linux guest does, and `--podvm-net none` removes it. `docs/limits.md`
names the verbs, C36 and the `ping` behaviour of QEMU's user-mode network.
VNC is done by T-1899 (`windows view`: the keeper serves VNC on a Unix
socket). Tests: `cargo test -p podvm-windows windows_rdp` exits 0 (the
parse of six replies and two broken ones, and a stand-in server that
answers or closes); `cargo test -p podvm --bin podvm windows_ports` exits
0 (five tests, two new: the address of the forward, the file of the
password). Experiment 508 (new) checks under KVM on `kvm.yml` (job
`install`, after experiment 452 with `PODVM_452_KEEP=1`): the RDP confirm
after `run -d -p 127.0.0.1:33890:3389`, `podvm port`, `creds`, no password
in the output of `run -d`, 10.0.2.2 and the internet with the default NIC,
and with `--podvm-net none` RDP on the forward but no `curl.exe` to the
internet or to 10.0.2.2. The clause that remains: the run of experiment
508 on `kvm.yml`.

**Amended (2026-12-08).** `599a9ed3`: `windows rdp` takes `pod_guest::rdp::ready` of podcrates `v0.90.0` with one deadline of 5 s for each attempt, and the own RDP module of podvm-windows is gone (COORD-302, #755 ask 1). A confirm with an unknown negotiation type is now a parse error and the wait goes on (before: ready). The keeper of a machine takes `Plan::fit_vnc`, and its cause line goes to `keeper.log`.


**Partial 2026-11-15.** `podvm windows screenshot NAME FILE` writes a
screen dump (PPM) of a running machine of T-1870 through QMP `screendump`
(`crates/podvm/src/windows/machine/view.rs`); on the cloud host it gave a
720x400 dump of the FreeDOS screen of a `run -d windows:dos` machine, and
refused a machine that was removed (exit 125). The install of T-1867
writes a dump into `PODVM_WINDOWS_SHOTS` at each progress line and at the
deadline, and the job `install` of `kvm.yml` keeps them.

`run -d -p [IP:]HOST:GUEST[/tcp|/udp] windows:NAME` (or `-p GUEST` for a
free port of the host) records the forwards on the machine, and its keeper
gives them to the user-mode NIC of the desktop options as `hostfwd`, on
127.0.0.1 where no address is written (`crates/podvm/src/run/parse/publish.rs`).
The parity row of `-p` is Degraded: a DOS or Validation OS machine refuses
`-p` before any fetch (it has no network), and each other run refuses it by
name (exit 125). `cargo test -p podvm windows_ports` exits 0 with three
tests (the loopback default and the round trip, the bad values, the
`hostfwd` line of the plan). `podvm port NAME [PORT[/PROTO]]` prints the
forwards of a machine as docker does (`3389/tcp -> 127.0.0.1:33890`), and
exits 125 for a port that the machine does not publish or for a name of no
machine. The clauses that remain: the RDP confirm after `run -d -p 3389:3389 windows:2025` under KVM, `--podvm-net
none`, VNC, `creds`, and the policy of 10.0.2.2.


# T-1870: A Windows guest has no lifecycle: no `run -d`, `ps`, `stop`, `start`, `rm`, `logs` or `--name`

**Source:** the Windows guest review of 2026-11-14, section 5, item W7
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** partial

## Problem

Detached `run` and `create` are refused for a Windows guest
(`crates/podvm/src/windows/mod.rs:57-69`, `:121-130`). The guest has no
record, no pidfile and no lifetime. Each run is one boot, one command and
one removal (`RunGuard`).

## Premise

A detached machine without a lifetime is a leak. The emulator runs in its own
process group today, and the stop sequence is QMP `quit`, SIGKILL to the group
and a bounded reap, with the report `Confirmed` or `Attempted`. A pidfile
needs the start time, because a pid can be reused. DOS and ValidationOS can
prove the lifecycle under TCG on a cloud session, so this item can start
before T-1867.

## Approach

Add machine records under `store/machines/NAME/{machine.json,disk.qcow2,
vars.fd,qmp.sock,log}`. Add `run -d`, `--name`, `ps [-a]`, `stop`, `start`,
`rm [-f]` and `logs [-f]`. A launcher owns the process group and writes a
pidfile with the start time. `--podvm-timeout` on a `run -d` is the maximum
lifetime (0 is refused, the default is 24 h, estimate). `stop` and `rm -f` end
the group, and `rm` checks that no process of the machine stays. Reuse the
ideas of `pod-supervise`.

## Decision

Podvm owns the lifecycle. A machine is an overlay on the golden image, as a
container is on an image.

## Prove

A new experiment (the next free number): `run -d` a DOS or ValidationOS guest
under TCG on the cloud host, `ps` shows it, `stop` ends it, `rm` removes it,
then `pgrep qemu-system` is empty and the run directory is gone. A plant that
leaves the emulator makes the check fail (`podvm-plant`).
`cargo test -p podvm windows_lifecycle` exits 0, with new tests of the
record and the pidfile start-time check.

## Correction

2026-11-15. The Prove names `cargo test -p podvm windows_lifecycle`; the
record and the start-time check are in `podvm-windows`, so the tests run
with `cargo test -p podvm-windows windows_lifecycle`. The Prove also names
a plant of `podvm-plant`; that tool plants into the tree and runs the
static checks of the gate, which see no emulator. Experiment 454 plants the
fault at run time instead: it kills the keeper with SIGKILL, so the
emulator has no owner, and checks that `rm -f` still ends it.

## Done

**Partial 2026-12-04.** The door of the Windows driver honours a set of
flags of `run` and refuses each other one by name with exit 125
(`crates/podvm/src/run/windows_door.rs`). Before, `run -e A=1 windows:dos
ver`, `run -d --podvm-cpus 4 windows:2025` and a foreground `run --timeout
60 windows:dos` took the flag and dropped it. The door honours `--rm` and
`--podvm-qemu-arg` with no `-d`; `--name`, `--timeout`, `-p`,
`--podvm-net none` and `-v` with `-d`; `--podvm-mem`, `--platform` and
`--podvm-tier` on both. `cargo test -p podvm --bin podvm windows_door`
exits 0: a table of 25 flags, each on a foreground run and with `-d`, and
a test that names each field of `Opts`, so that a new flag fails the
build until the door has a rule for it. Experiment 508 (new) is the clause
that remains: on the golden image of `windows:2025` under KVM, `ps` shows
the machine Up, `logs` exits 0, `stop` gives Exited with no emulator,
`start` gives Up and `exec ver` answers, `rm` of the running machine exits
125, `rm -f` removes it, and no emulator stays. It runs on `kvm.yml` (job
`install`). Two defects found on the way, now fixed: (1) each detached
machine failed at once on a host with no QEMU of its own ("the emulator
ended at once ... exit status: 1"), because the keeper gave `-vnc` to the
static QEMU 11.1.3 of the store, which is built with no VNC ("-vnc:
invalid option"); the keeper now gives `-vnc` only where `-help` of the
emulator names it (`windows::plan::has_vnc`, the test
`windows_lifecycle_vnc_follows_the_options_of_the_build`), and `windows
view` of a machine with no screen socket names the cause (exit 125);
(2) `rm -f` of a machine whose keeper was killed left its QMP socket in
the runtime directory; `rm` now removes the sockets of the machine.
Experiment 454 was stale against T-2042 (`run -d` prints the id) and the
column order of `ps`, and pod-guest now gives the emulator
`PR_SET_PDEATHSIG(SIGKILL)`, so a killed keeper takes its emulator with
it: clause 6 now checks that the emulator ends with the keeper. Experiment
454 passes again on the cloud host under TCG with the store QEMU (each of
eight clauses, `experiments/results/windows-lifecycle.txt`). The clause
that remains: the run of experiment 508.


**Partial 2026-11-15.** `podvm run -d [--name N] [--timeout S]
windows:NAME` makes a machine in `windows/machines/NAME/`
(`crates/podvm/src/windows/machine.rs`; the record is
`podvm_windows::machines`): an overlay on the base (DOS), the provisioned
image (Validation OS) or the golden image (a setup ISO), a mailbox (with
`KEEP` for the agent of a Windows image), and `machine.json`. A keeper
(`podvm windows keeper NAME ACCEL`, its own process group) starts the
emulator, writes both pids with their start times (field 22 of
`/proc/PID/stat`; a zombie counts as gone), ends the emulator at the end
of its lifetime (24 h by default), and writes how it ended. `ps [-a]` lists
the machines beside the containers; `stop` sends ACPI power-off, then QMP
`quit` after 10 s, then SIGKILL to the process group; `rm` refuses a
running machine, `rm -f` stops it first; `logs` prints the serial line.
The QMP socket is in the runtime directory under a short name, as a socket
path holds at most 107 bytes. Before this, `run -d windows:dos` went to
Docker Hub and failed with HTTP 401. `cargo test -p podvm-windows
windows_lifecycle` exits 0 with five tests (the record, the start time,
the names and the status, the list, the socket). Experiment 454 under TCG
on the cloud host: PASS, each of eight clauses (run -d, ps, the refused
rm, stop in 11 s, rm, the killed keeper, the lifetime of 5 s, nothing
stays). `start` boots a stopped machine again from its own disk, and
`logs -f` follows the serial line until the machine ends; experiment 454
checks both in clause 5 (PASS: `start` Up, `logs -f` ended 0 s after
`stop`). The clause that remains: a Windows machine (`windows:2025`) under
KVM.


# T-1871: `podvm windows doctor` is thin

**Source:** the Windows guest review of 2026-11-14, section 5, item W14
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

`doctor` (`crates/podvm/src/windows/doctor.rs`) prints the profile, the
accelerator, the tool and firmware paths and the base image state. It has no
QEMU version check, no firmware-pair check, no free-disk check, no
`RLIMIT_FSIZE` check, no nested-virtualization note, no store state, no image
age check and no "next command" line. The first failure of a new user is "qemu
is not on this machine".

## Premise

winquick `doctor` checks the host architecture, the accelerator, the QEMU
version (it flags QEMU below 11, for NVMe state migration), the UEFI firmware
pair ("firmware from the wrong host is worse than none"), the free disk and
whether the host is a VM. The 2026-09-30 and 2026-10-02 KVM runs under WSL
failed or hung. The Microsoft evaluation media run for 90 days (client) or
180 days (Server): a vendor statement, not checked here.

## Approach

Add the checks above, each with its own exit code and a line that names the
next command (for example the apt, dnf or apk line for QEMU). Say "this host is
itself a VM" as a note. Warn when a golden image nears the end of the
evaluation period (the date is in `meta.json`). Make `PODVM_MACHINE_ACCEL=kvm`
work for `podvm windows` as for the Linux guest (C16): `kvm` with no
`/dev/kvm` refuses by name and names the `kvm` group, and it never falls back
to TCG without a word. The verb stays reachable as `podvm doctor`.

## Decision

The doctor refuses where `run` refuses, and shares `plan::accelerator`.

## Prove

`cargo test -p podvm windows_doctor` exits 0, with new tests for each check

## Done

**Done 2026-11-15, later.** The install of T-1867 writes
`windows-NAME.golden.meta` beside the golden image: the time of the install
and the days of the evaluation (`podvm_windows::install::eval_days`: 180
for Server 2025, 90 for the Enterprise evaluation of 10 and 11, the terms
that Microsoft publishes). `podvm windows doctor` prints the days left, or
how long ago the evaluation ended with the commands that install it again
(`eval_line`); `rmi` removes the meta file. With two meta files made by
hand on the cloud host the doctor printed "160 of 180 days of the
evaluation are left" for windows:2025 and "the evaluation of 90 days
ended 5 days ago" for windows:11. `PODVM_MACHINE_ACCEL` was done before.
`cargo test -p podvm windows_doctor` exits 0 (three tests), and the test
of the evaluation is `windows_doctor_eval_period_counts_down` in
`podvm-windows`.

**Partial 2026-11-14.** `windows/doctor_more.rs`: the QEMU version
(with a note below 11, for the warm start of T-1874), a missing emulator
as a failure with exit 1 and the install line for apt, dnf and apk, the
firmware pair, the free disk and the `RLIMIT_FSIZE` of the store of the
catalog, a note where the host is itself a VM, the state of each name of
the catalog, and a "next" line. The doctor found a defect: on the cloud
host (Ubuntu 24.04) `plan::firmware` found no OVMF, because Debian and
Ubuntu name it `OVMF_CODE_4M.fd`; the search is now by pairs of one
build (`windows_doctor_firmware_is_a_pair_of_one_directory`), and the
host's `/usr/share/OVMF/OVMF_{CODE,VARS}_4M.fd` is found. Tests:
`windows_doctor_reads_the_version_of_an_emulator` and the pair test. By
hand: exit 0 with each line on the cloud host, and exit 1 with the
install line where `PODVM_QEMU` names no emulator. The clauses that
remain: the end of the evaluation period of a golden image (T-1867
writes its `meta.json`), and `PODVM_MACHINE_ACCEL=kvm` for `podvm
windows`.

**Partial 2026-11-15.** `podvm windows` takes `PODVM_MACHINE_ACCEL` by
the rule of the Linux guest (`plan::asked`): `kvm` with no usable
`/dev/kvm` refuses with 125, says that podvm does not fall back to TCG,
and names the group kvm; `tcg` takes TCG; another value is refused.
`cargo test -p podvm --bin podvm windows_doctor` exits 0 with the new
test `windows_doctor_takes_the_asked_accelerator`. By hand on the cloud
host: `PODVM_MACHINE_ACCEL=kvm podvm windows doctor` exits 125 with the
refusal. The clause that remains: the end of the evaluation period of a
golden image (T-1867 writes its `meta.json`).
and for the `kvm` refusal. A plant that breaks one check turns the gate red
(`podvm-plant`).


# T-1872: A Windows guest has no `-v`: no way to bring a folder in or out

**Source:** the Windows guest review of 2026-11-14, section 5, item W12
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** partial

## Problem

There is no shared folder, and no copy-in or copy-out for a Windows guest.
winquick `-w` copies a directory into a fresh filesystem image that becomes
`C:\workspace`, and `-a` collects named files. The machine tier does the same
for Linux and the run says that it is a copy.

## Premise

A live share has three candidates and none is proven: slirp `smb=DIR` needs
a host `smbd` (not static); virtiofs needs `virtiofsd` and the WinFsp driver,
and `virtiofsd` needs namespaces that the target hosts deny; an in-process
WebDAV server on the slirp gateway needs the guest `WebClient` service and has
a Windows file size limit that the review did not check. 9p does not work on
Windows.

## Approach

First, add `-v HOST:C:/path[:ro]` as a one-way copy disk. The run says that it
is a copy, and `:ro` is honest. Second, run an experiment to choose a live
share (WebDAV in podvm, virtiofs or smb) with a write-back test. Do not
promise live sync before that proof. `podvm cp` of T-1868 covers both
directions with no share.

The copy disk needs a FAT writer with directories and a size from the
content: `pod_guest::fat16` is the fixed mailbox of 16 MiB, files in the
root only. podvm asks podcrates for it in COORD-123 (issue 386,
2026-11-15).

## Decision

The copy comes first. The live share waits for the experiment.

## Prove

`cargo test -p podvm windows_volume` exits 0, with new tests of the flag parse
and of the refusal of a path that escapes. Copy, on a guest of the cloud host:
a file appears in the guest, a write in the guest does not appear on the host,
and the run says that it is a copy. Live share: a new experiment (the next free number) shows that a guest
write lands on the host with the right owner. The proof runs on `kvm.yml` (T-1682), because a cloud session has no `/dev/kvm`.

## Done

**Partial 2026-12-04.** `run -d -v HOST:/GUEST[:ro] windows:NAME` of a
desktop guest copies HOST (a file, or a directory with its tree) into
`C:\GUEST` through the QEMU Guest Agent of T-1868, after the agent
answers and before `run -d` prints the id
(`crates/podvm/src/windows/machine/volume.rs`). The run says on stderr
that it is a copy: a write in the guest does not reach the host, so `:ro`
holds also. The plan is made before any fetch and refuses a symbolic link
(it can point out of the volume), a device, a `..` or `.` part, a name
that cmd.exe cannot take through the agent, more than 10 000 entries and
more than 4 GiB. A failed copy removes the machine and exits 125. A DOS or
ValidationOS guest refuses `-v` by name: the copy disk of the mailbox
needs the FAT writer with directories of podcrates (podcrates@T-649,
COORD-123). `-v` with no `-d` and `:overlay` or `:mapped` refuse by name
(T-1870). `cargo test -p podvm --bin podvm windows_volume` exits 0 (three
tests: nine guest paths, the walk with a link that escapes and a name with
a space, the parent at the drive). Experiment 508, clause 9, checks the
copy under KVM: the files of a directory with a subdirectory in
`C:\pv508\in`, the line that says it is a copy, and a file that the guest
writes does not appear on the host. The clauses that remain: the run of
experiment 508 on `kvm.yml`, the copy disk of a mailbox guest (podcrates@T-649), and
the experiment of a live share.


# T-1873: `windows setup` sleeps the whole wait with no readiness check

**Source:** the Windows guest review of 2026-11-14, section 5, item W5
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** partial

## Problem

`pod_guest::provision` sleeps the whole `wait` (default 240 s,
`crates/podvm/src/windows/setup.rs:190`) with no readiness check, then types
a drive-scan line through QMP `send-key` (8 ms a key, US layout). Setup takes
at least `wait` seconds even when Windows is ready in 20 s. The record flags the
same ambiguity (`TODO/gate.md`, T-1641 Correction); the hosted run 43148947380
took about 10 minutes.

## Premise

winquick sets up offline in about a minute: it writes `wqagent.cmd` into
`System32` with `ntfscp` at a byte offset and sets `Command Processor\AutoRun`
with `hivexsh`, with no boot. The review found a conflict: winquick says
`AutoRun` works on ValidationOS ARM64, and `pod-guest/src/agent.rs` says that on
the x64 image `AutoRun`, `Run` and `RunOnce` do not fire and an `onstart` task
as SYSTEM does. An x64 measurement is needed first. `ntfscp` and `hivexsh` are C
and can build static with zig; a small Rust NTFS overwrite of the same size is
the other way.

## Approach

Part (a): replace the sleep by a readiness poll (mailbox marker, serial text
or a change of the screen) and cut the time of `setup`. Part (b): measure whether
`AutoRun` fires on the x64 image, then evaluate the offline write. The
provision code is in `pod-guest`, so podvm asks podcrates by a COORD issue; the
NTFS and hive writer is a new shared crate.

## Decision

Part (b) starts only after the x64 `AutoRun` proof.

## Prove

`cargo test -p podvm-windows provision_ready` exits 0, with new tests of the readiness poll (a fake console and a fake mailbox). `sh experiments/392-kvm-guest.sh` records, for (a), a setup time under 90 s on KVM (estimate of the
target). (b) A new experiment shows that `AutoRun` fires or does not fire on the
x64 image. If it fires, setup takes under 60 s with no boot, and then `ver` and
exit 42 pass; the offline write has a unit test on an image from the hosted
runner. The proof runs on `kvm.yml` (T-1682), because a cloud session has no `/dev/kvm`.

## Done

**Partial 2026-11-15.** Part (a): podcrates `v0.48.0` gives `Sign::After`
and a screen sign that ignores a cursor (podcrates@T-633), and
`podvm_windows::ready_for` passes a screen settle of 15 s before the fixed
wait under KVM (T-1894). In `kvm.yml` run 43660534832, `windows setup` of
Validation OS passed in 37 s, not in the 240 s of the fixed wait. Under
TCG the fixed wait stays, as the console of Validation OS does not draw
there in time (T-1864). The clause that remains: part (b), the x64
measurement of `AutoRun` and then the offline write.


# T-1874: Each Windows run is a full boot: there is no warm start

**Source:** the Windows guest review of 2026-11-14, section 5, item W13
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** open

## Problem

Every run boots Windows: 29 s under TCG (measured 2026-09 with a harness);
under KVM the time is a dash. winquick restores a frozen guest in 0.23 to
0.31 s (Apple M4 Pro, HVF, QEMU 11.1).

## Premise

winquick freezes a prepared guest with `migrate` to a file, and each run
restores it with `-incoming file:` over a clone of the overlay. It keeps a
fingerprint of version, base, agent, QEMU, firmware, RAM and CPU, and it
remounts the mailbox volume by GUID to defeat the FAT cache. It needs QEMU 11
for the NVMe device state. The hosted runner has QEMU 10.2.1. x86 KVM is not
measured.

## Approach

Ask podcrates by a COORD issue for the mechanism: freeze, restore, the
fingerprint and the fallback to a cold boot. Start with ValidationOS. podvm
adds the flags and the doctor note about QEMU 11. Depends on T-1864 (keep-alive
mode).

## Decision

A wrong or stale state always falls back to a cold boot, never to a wrong
answer.

## Prove

A new experiment (the next free number) on `kvm.yml` runs 50 `cmd /c ver` runs
and records the p95. A changed QEMU or base invalidates the state, and a
wrong state falls back to a cold boot. The proof runs on `kvm.yml` (T-1682), because a cloud session has no `/dev/kvm`. It needs QEMU 11.


# T-1875: podvm needs `qemu-system-x86_64`, `qemu-img` and OVMF on the host

**Source:** the Windows guest review of 2026-11-14, section 5, item W15
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

`crates/podvm/src/windows/plan.rs:137-165` refuses by name when QEMU, `qemu-img`
or an OVMF pair is missing. This is the first failure of a new user, and it
breaks "download and use". The rule of the owner is that each released
binary is static.

## Premise

No pinned static `qemu-system-x86_64` source is in the record. A build with zig
is large. A vendor static build may exist; the review did not verify one. Until
a source is found, `podvm windows doctor` (T-1871) prints the install line.

## Approach

Find and pin a source of static `qemu-system-x86_64`, `qemu-img` and edk2
firmware. Fetch them into the store when the host has none, with a sha256
check. Record the source in `THIRD_PARTY.md`. If the answer is a build, write
the build as a tracked script. If a shared crate is the right home, ask
podcrates by a COORD issue.

## Decision

The host QEMU wins when it is present and passes the doctor checks.

## Prove

A clean container with no QEMU: `podvm run windows:dos` works under TCG, and
`podvm windows doctor` names the store copy. A new experiment (the next free
number) runs it and prints the sha256 of each fetched tool.

## Done

**Done 2026-11-15.** The source is pinned: the static musl builds of
QEMU 9.2.0 that pkgforge publishes (`ppkg.qemu`: `qemu-system-x86_64`,
`qemu-img`, no `PT_INTERP`), and the prebuilt `pc-bios/` files of the
QEMU tree at `v9.2.0` (SeaBIOS, the VGA BIOS, the iPXE EFI ROMs, edk2 code
and variables in bzip2). `crates/podvm-windows/src/tools.rs` pins the size
and sha256 of each of the 19 files; `crates/podvm/src/windows/tools.rs`
fetches them into `tools/qemu-9.2.0` of the store (a relocatable layout,
`bin/` and `share/qemu/`, so the emulator finds its firmware with no
`-L`), checks each one, decompresses edk2 (the crate `bzip2`, its pure
Rust backend), and renames the directory in one step. `windows/plan.rs`
takes the host QEMU first, then the store copy, and fetches it where the
host has no emulator, no `qemu-img` or no UEFI pair; with the store copy,
/dev/kvm decides the accelerator, as the probe looks on PATH only.
`THIRD_PARTY.md` names both sources. Experiment 453 hides the QEMU of
the host in a mount namespace: `podvm run windows:dos ver` fetched 54 MiB,
booted FreeDOS under TCG and printed the FreeCOM version, exit 0 in 73 s;
the store held 19 files (`qemu-system-x86_64` sha256 `b0597850...b0a1`,
`qemu-img` `7311a259...97c6`); `podvm windows doctor` named the store
copy; outside the namespace it named the QEMU of the host; no emulator
stayed. The Linux guest of `run --podvm-tier=machine` takes the store
copy too (`machine/guest.rs`): in the namespace, clause 6 printed
`guest-on-store 6.12.110-0-virt`, exit 0. `podvm machine ssh` and `podvm
doctor` look on PATH only (`docs/limits.md`).


# T-1876: Nothing checks the catalog pins for drift

**Source:** the Windows guest review of 2026-11-14, section 5, item W16
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

The pins (T-1861) point at Microsoft URLs that rot. `aka.ms/DownloadValidationOS`
moved from build 9278 to 9818 between the record and 2026-11-14. Old ISO URLs
can disappear.

## Premise

A `HEAD` request tells the size and the redirect target. A scheduled job can
compare them with the pins and open an issue on drift. How podvm refreshes a
catalog without a release (a signature, a pin in the binary or a git tag) is not
decided.

## Approach

Add a scheduled workflow that sends `HEAD` to each pinned URL, compares the
size and the `aka.ms` target, and opens an issue on a difference. Write a
proposal for the refresh path as a question for the owner in
`docs/decisions.md`, with a recommendation (AGENTS.md section 10).

## Decision

The job reads only. It never changes a pin.

## Prove

`sh scripts/common/check-catalog-drift.sh --plant` exits 1 for a planted URL
and `sh scripts/common/check-catalog-drift.sh` exits 0 on the live catalog. The
script is new and this entry adds it. The workflow runs it on a schedule.

## Done

**Done 2026-11-15.** `scripts/common/check-catalog-drift.sh` reads each
`url` and `size` of `crates/podvm-windows/src/catalog.rs`, sends HEAD,
and compares the `Content-Length` with the pin; a URL with no length is
a drift too. `.github/workflows/catalog-drift.yml` runs it each week,
first with `--plant`, and opens an issue on a drift. The question of the
refresh path is Q9 of `docs/decisions.md`. On the cloud host: `sh
scripts/common/check-catalog-drift.sh` exits 0 (7 pins hold), and
`--plant` (the FreeDOS size one byte off) exits 1.


# T-1877: A Windows desktop has no Hyper-V enlightenments, and no one measured its boot time

**Source:** the Windows guest review of 2026-11-14, section 5, item W17
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

The CPU flag is `-cpu host` under KVM and nothing else. The boot to RDP time is
a dash.

## Premise

The review proposes `-cpu host,hv_relaxed,hv_vapic,hv_spinlocks=0x1fff,hv_time`.
It is not tested. Other timer and `-rtc` settings may also help. Under TCG
`-cpu host` is never used (this part is done).

## Approach

Add the flags through the plan options of T-1865. Measure the boot to RDP time
with and without them on the hosted runner. Keep the flags only if the time
drops.

## Decision

2026-12-05, the lead's call: the flags stay the default under KVM. In two
runs of experiment 509 on two CPUs, the medians of the two legs are within
1 s (A: 15 s to the RDP confirm and 15 s to the agent; B: 14 to 15 s and
15 s), so the flags cost no time; the one slow start of the agent (53 s,
T-2266) was on the leg with no flags; and the set is the one of
pod-guest. The Approach kept the flags only where the time drops; that
rule stays open to the owner. `PODVM_WINDOWS_HYPERV=0` turns them off.

## Prove

`sh experiments/NNN-windows-hyperv.sh` (new; this entry adds it with the next
free number) does an A/B run of the boot to RDP time with and without the flags
and prints both. The proof runs on `kvm.yml` (T-1682), because a cloud session has no `/dev/kvm`. It needs T-1867 and
T-1869.

## Done

**Done (2026-12-05).** `kvm.yml` run 47501410444 on `43ef9b43`, AMD
EPYC 9V74, 4 CPUs: each of the six rounds passed (leg A 15/15, 15/15 and
14/15 s; leg B 14/15, 15/15 and 14/15 s); median of A: 15 s to the RDP
confirm and 15 s to the agent; of B: 14 s and 15 s. With the first run
below, the decision is in the Decision of this entry.

**Partial 2026-12-04.** The keeper of a desktop machine reads
`PODVM_WINDOWS_HYPERV=0`, as the install does, and boots with no Hyper-V
flag; the flags stay the default under KVM. Experiment 509
(`509-windows-hyperv.sh`, new) runs the A/B on the golden image of
experiment 452: three rounds, each with leg A (the flags) and leg B (none)
in turn, the time from `run -d` to the X.224 Connection Confirm of
`podvm windows rdp` and to the first `exec ver`, a check of the flags on
the line of the emulator, and the median of each leg. It runs on
`kvm.yml` (job `install`, after experiment 508). The clauses that remain:
the run of experiment 509 and the decision from its medians.

**Partial, the first run (2026-12-05).** `kvm.yml` run 47486539945 on
`4230e6a8`, Intel Xeon 6975P-C, 4 CPUs: leg A 15/15, 15/15 and 15/15 s
(the RDP confirm and the agent), leg B 22/53 (`exec` exit 125, T-2266),
15/16 and 15/15 s. Median of A: 15 and 15 s; of B: 15 and 15 s (2
rounds). The flags give no measured gain on this host. The decision waits
on a run with each round green, after the fix of T-2266.


# T-1878: `podvm run -it windows:11 -- powershell`, streamed logs, a web viewer and Windows ARM64 are not planned in detail

**Source:** the Windows guest review of 2026-11-14, section 5, item W18
**Category:** machine
**Milestone:** none
**Priority:** P3
**Effort:** L
**Status:** done

## Problem

`run` returns the output at the end. There is no PTY, no streaming, no web
viewer. A Windows guest follows the host architecture (`windows/mod.rs:121`),
so an arm64 host has no media.

## Premise

A PTY needs an own guest agent: a small Windows executable cross-built with
`x86_64-pc-windows-gnu` through zig and embedded with `include_bytes!`. A web
viewer is a separate crate (HTTP and noVNC). Windows 11 ARM64 media is another
project for dockur. `arm.yml` exists for an arm64 runner.

## Approach

Split this entry into its own entries when T-1867 and T-1868 are done: one for
the PTY and the streamed logs (podcrates for the agent), one for the web
viewer, one for ARM64. Each has its own proof.

## Decision

This entry is a holder. It closes when each part has an entry.

## Prove

`./target/x86_64-unknown-linux-musl/release/podvm-gate` exits 0 and the record
holds one entry for each part, each with a Prove that a session can run.

## Done

**Done 2026-11-15.** Each part has its own entry with a Prove that a
session can run: T-1898 (a terminal and streamed output, by an own agent of
podcrates), T-1899 (a viewer of the screen in a browser, by VNC on a Unix
socket), and T-1900 (a Windows guest on an arm64 host). T-1867 and T-1868
are not done; the split comes first so that each part has its own proof.


# T-1879: The messages of `dos.rs` and `doctor.rs` and the premise of T-1112 still say that podvm fetches no image

**Source:** the Windows guest review of 2026-11-14, section 5, item W1
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

The ruling of 2026-11-14 ("Windows media", `docs/decisions.md`), the paragraph
of `docs/limits.md` and the header of `experiments/370-windows-guest.sh` are
corrected on `main`. These texts stay. `crates/podvm/src/windows/dos.rs:58-66`
prints "No base is fetched or committed here" and sends the user to
`experiments/369-windows-tcg-dos.sh`. `crates/podvm/src/windows/doctor.rs:63`
prints that the script "fetches FreeDOS". The Premise of T-1112
(`TODO/milestones.md`) says that the licensed input "is supplied explicitly".
T-1112 is `done`, but its acceptance command needs a user who holds a VHDX, so
the goal for a user is not met.

## Premise

podvm fetches the FreeDOS base itself after T-1861. Until then, the messages
must not say that podvm cannot fetch. They must not tell a user to bring an
image for a reason of license.

## Approach

Rewrite the two messages so that they name the command that creates the base
(`podvm pull windows:dos` after T-1861, and the script before). Add a
`## Correction` section below the Premise of T-1112 that says that the owner
accepts the vendor terms and that the user goal is the work of T-1861 to
T-1878. Keep the title and the status of T-1112.

## Decision

Do the text now. Do not wait for T-1861: name the script until the verb
exists.

## Prove

`cargo test -p podvm --test dos_refusal` exits 0, with the test of T-1736
updated to the new text. `grep -rn "No base is fetched" crates` finds nothing.
`./target/x86_64-unknown-linux-musl/release/podvm-gate` exits 0, and its plant
for the removed sentence turns red when the sentence returns.

## Done

**Done 2026-11-14.** The message of `dos.rs` is gone: a DOS run fetches
the FreeDOS base of the catalog (T-1861), and the doctor says that
`podvm run windows:dos` fetches it. T-1112 has a `## Correction` that
names the ruling and T-1861 to T-1878. `podvm-gate` refuses the retired
sentence in a Rust source of `crates/` (`gate/retired.rs`); the plant
case 27d appends it to `dos.rs`, and the gate exits 1 with "a retired
sentence" (run by hand on this host), and 0 after the restore.
`cargo test -p podvm --test dos_refusal` exits 0, and `grep -rn "No base
is fetched" crates` finds only the check in `podvm-gate`.


# T-1884: A machine run that podvm ends on SIGTERM leaves its emulator running

**Source:** the check of T-1817 (2026-11-14)
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`printf 'x\n' | timeout 400 podvm run --rm --podvm-tier=machine -t
alpine:3.20 cat` with beta.17 hung, `timeout` sent SIGTERM to podvm at
400 s, podvm exited 124, and a `qemu-system-x86_64` process of that run
was still running afterwards (pid 7795 on the cloud host, ended by hand).
`AGENTS.md`, section 2: no emulator stays after the run.

## Premise

The machine tier starts QEMU in a process group of its own, and only the
normal end of the run (`drive`, its bounded wait and kill) ends it; a
signal to podvm does not reach that group.

## Approach

On SIGTERM, SIGINT and SIGHUP during a machine run, kill the process
group of the emulator, reap it within a bound, and exit 128 plus the
signal; a supervisor of the emulator that dies with podvm (a pidfd and
`PR_SET_PDEATHSIG` in the child) closes the case of SIGKILL.

## Decision

An emulator never outlives the podvm that started it.

## Prove

On the cloud host, `timeout 30 podvm run --rm --podvm-tier=machine mirror.gcr.io/library/alpine:3.20 sleep 300` exits 124 and `pgrep qemu-system` then finds nothing, and the same with `timeout -s KILL`

## Done

**Done 2026-11-14.** `machine::die_with_podvm` sets `PR_SET_PDEATHSIG`
to SIGKILL in the child of the emulator, and refuses the start where
podvm is already gone; `drive` (`machine/guest/drive.rs`) and `machine
ssh` (`machine/ssh/qemu.rs`) take it. Both spawn from the thread that
waits for the emulator until the end of podvm. By hand on the cloud
host, with `run --rm --podvm-tier=machine alpine:3.20 sleep 300`:
`timeout -s TERM 25` gives 124 and `timeout -s KILL 25` gives 137, and
no `qemu-system` stays after either; beta.17 left one after the KILL
(ended by hand). The signal and the bounded reap of the Approach are
not needed: the kernel ends the emulator with podvm.


# T-1885: Piped input to a machine run with `-t` is lost before the guest terminal opens

**Source:** the check of T-1817 (2026-11-14)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

`printf 'machine-in\n' | podvm run --rm --podvm-tier=machine -t
alpine:3.20 cat` ends in 3 s with exit 0 and prints no `machine-in`;
without `-t` the same run prints it. beta.17 printed nothing either (it
hung).

## Premise

The pump of `machine/guest/tty.rs` connects to the socket of the
console as soon as QEMU listens and writes stdin at once, before
`podvm guest-tty` in the guest opens `/dev/hvc0`; the bytes and the
VEOF of T-1817 reach a console that no reader holds.

## Approach

Hold stdin until the guest says that its terminal is open (a marker that
`guest-tty` writes on the console, which the pump waits for), then
relay.

## Decision

A `-t` run gets each byte of its stdin, as a run without `-t` does.

## Prove

`printf 'machine-in\n' | podvm run --rm --podvm-tier=machine -it mirror.gcr.io/library/alpine:3.20 cat` prints `machine-in` and exits 0 under TCG on the cloud host (`-it` since T-2180 of `TODO/cli.md`: with no `-i` the terminal takes no input, as docker's)

## Correction

**Corrected 2026-11-15.** The Premise named the wrong cause. A `-t` run
also lost stdin that arrived late, so the order of the pump and of
`guest-tty` was not the cause. `run/machine.rs` read a piped stdin to its
end for the run archive (`/podvm/stdin`, the input of a run without
`-t`) before the boot, and the pump of the terminal then read nothing but
the end of input, and sent only `^D`.

## Done

**Done 2026-11-15.** A machine run with `-t` reads no stdin for the run
archive, so the pump of `machine/guest/tty.rs` relays it live. The pump
also holds stdin until `podvm guest-tty` writes a marker on its terminal
(`OPEN_MARKER`, stripped from the output), so no byte reaches a console
that no reader holds. On the cloud host under TCG: `printf 'machine-in\n' | podvm run --rm
--podvm-tier=machine -t mirror.gcr.io/library/alpine:3.20 cat` prints
`machine-in` (the echo of the terminal, then the output of `cat`) and
exits 0; input that arrives 4 s late arrives too; a run without `-t`
still prints its input; no emulator stays.

# T-1889: The machine tier boots an image of another architecture and ends with "no exit marker"

**Source:** PodUtils/podrunner#102 (COORD-042 of podrunner, 2026-11-14), measured on `v0.2.0-beta.14`
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`podvm run --podvm-tier=machine --platform linux/arm64 busybox:1.37.0`
starts `qemu-system-x86_64`, and the x86_64 kernel cannot start the
arm64 rootfs. The run exits 125 after 1 s with "the guest gave no exit
marker", which names no cause.

## Premise

The guest of the machine tier is linux/amd64: `machine/guest.rs` looks
for `qemu-system-x86_64` only, and the kernel is the x86_64 kernel of
the Alpine archive.

## Approach

Refuse an image of another architecture than amd64 by name before the
boot, and name the entry that plans such a guest (T-1890).

## Decision

A run that cannot boot says why before it boots.

## Prove

`cargo test -p podvm --bin podvm machine_foreign_guest` exits 0, and `podvm run --rm --podvm-tier=machine --platform linux/arm64` of `mirror.gcr.io/library/alpine:3.20` exits 125 with a line that names linux/arm64 and starts no emulator

## Done

**Done 2026-11-14.** `run/machine.rs` (`foreign_guest`) refuses an
image whose architecture is not amd64 before the boot, with exit 125
and a line that names the architecture and T-1890.
`cargo test -p podvm --bin podvm machine_foreign_guest` exits 0. By
hand: `podvm run --rm --podvm-tier=machine --platform linux/arm64
mirror.gcr.io/library/alpine:3.20 uname -m` exits 125 with "the guest
of the machine tier is linux/amd64 ... --platform asks for linux/arm64",
and `pgrep qemu` finds nothing.


# T-1890: The machine tier has no guest of another architecture

**Source:** PodUtils/podrunner#102 (COORD-042 of podrunner, 2026-11-14)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

podrunner runs a job of another architecture in its local mode, as act
does with `--container-architecture`. podvm's machine tier boots only a
linux/amd64 guest, so a linux/arm64 job on an x86_64 host has no tier.

## Premise

`qemu-system-aarch64` with the machine `virt`, the CPU `max` and TCG
boots an aarch64 kernel on an x86_64 host. Alpine publishes an aarch64
`linux-virt` kernel and initramfs beside the x86_64 one. The packages
`qemu-system-arm` and `qemu-efi-aarch64` give the emulator and the
firmware. TCG of another architecture is slow (an estimate: five to ten
times the native time); no one measured it with podvm.

## Approach

Choose the emulator and the kernel from the architecture of the image:
`qemu-system-aarch64 -M virt -cpu max` with the aarch64 kernel, the same
init, channel and exit marker. Keep the bounds of each guest (timeout,
no emulator after the run). Measure the start time and a small job on a
hosted runner, and give podrunner the flag and the release.

## Decision

The architecture of the image chooses the guest; the caller names no
emulator. The refusal of T-1889 stays for each architecture with no
guest.

## Prove

On an x86_64 host with `qemu-system-aarch64`, `podvm run --rm --podvm-tier=machine --platform linux/arm64` of `mirror.gcr.io/library/alpine:3.20` with `uname -m` prints `aarch64` and exits 0, and no emulator stays after the run

## Done

**Done 2026-11-15.** `run --podvm-tier=machine --platform linux/arm64`
boots an aarch64 guest (`crates/podvm/src/machine/guest/arch.rs`): the
architecture of the image chooses `qemu-system-aarch64 -M virt` (from
PATH), the console `ttyAMA0`, and TCG for a guest of another architecture
than the host (`PODVM_MACHINE_ACCEL=kvm` is refused by name). `-M virt`
has one PL011, so the stderr port is a `virtserialport` named
`podvm.err`, and the init takes the named port before `ttyS1` (the 8250
driver of the arm64 kernel makes a `ttyS1` node with no port, and a write
there failed with EIO). The kernel of an arm64 guest has no pin in
`pod-services` yet (COORD-128, issue 394): `PODVM_MACHINE_KERNEL_ARM64`
names it, as the override path of x86_64 does, so the guest has no podvm
binary (no `-t`, no 9p `-v`, no guest network module). `foreign_guest`
refuses only an architecture with no guest (riscv64, for example).
Experiment 456 on the cloud host (x86_64) with the static
qemu-system-aarch64 9.2.0 and `boot/vmlinuz-virt` of
alpine-netboot-3.22.6-aarch64, each checked against its sha256: PASS;
`uname -m` printed `aarch64`, exit 0 in 10 s; `sh -c 'echo out; echo err
>&2; exit 3'` gave `out`, `err` and 3 in 12 s; KVM was refused; no
emulator stayed. The x86_64 guest keeps its stderr on `ttyS1` (checked:
`e2` on stderr, exit 4). `cargo test -p podvm --bin podvm` exits 0 (450
tests, with the two of `arch.rs`).

**Done, amended (2026-11-15, later).** podvm takes podcrates `v0.51.0`, whose `pod-services` has `alpine-netboot-aarch64` (COORD-128). With no `PODVM_MACHINE_KERNEL_ARM64`, an arm64 guest fetches the archive once, checks `boot/vmlinuz-virt` and `boot/modloop-virt` against the facts of the service, and keeps the kernel and the 9p modules under `machine/arm64/` of the store (`crates/podvm/src/machine/guest/kernel_arm64.rs`); the variable stays as an override. The guest still has no podvm binary of its own architecture, so the 9p modules wait in the store. Experiment 456 with no kernel variable: PASS (`uname -m` aarch64 in 15 s with the first fetch, the streams and exit 3, KVM refused, one pinned kernel in the store, no emulator stayed).

# T-1893: The provision of a Windows guest leaves the emulator running when the typing fails

**Source:** experiment 450 (2026-11-14): `podvm windows setup` exited 125 after 89 s, and `qemu-system-x86_64` stayed
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`pod_guest::provision` stops the emulator when its readiness wait fails,
but returns with `?` when the typing into the console fails, and the
emulator runs on after podvm ends. A second QMP client made the typing
fail with `qmp read: Resource temporarily unavailable (os error 11)`.

## Premise

`provision` is in `pod-guest` (podcrates `v0.45.0`, `src/provision.rs`).
AGENTS.md, section 2: no emulator stays after a run.

## Approach

Ask podcrates (COORD-115, issue 370) to stop the emulator on each error
path after the spawn, with a test. podvm takes the tag.

## Decision

The stop belongs to the code that spawned the emulator.

## Prove

`podvm windows setup` with a QMP socket that refuses the keys exits 125, and `pgrep qemu-system` finds no emulator after it

## Done

**Done 2026-11-15.** podcrates `v0.48.0` carries podcrates@T-622 (from
`v0.46.0`): a guard owns the emulator after the spawn and stops it on
each error. podvm takes the tag. On the cloud host, `podvm windows
setup` of Validation OS 26100.9818 under TCG with `--podvm-timeout 20`,
with a second QMP client on the socket of the run, exits 125 with `qmp
read: Resource temporarily unavailable (os error 11)`, and `pgrep -a
qemu-system` finds no emulator after it.

# T-1894: The provision of a Windows guest never types: the screen-settle readiness of podcrates v0.45.0 fails

**Source:** `kvm.yml` run 43619241341 (2026-11-14): experiments 392 and 450 fail under KVM; experiment 450 under TCG on the cloud host
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

Since podcrates `v0.45.0`, `pod_guest::provision` types into the
console when the screen changed and then stayed the same for `settle`.
Under KVM the console of Validation OS never stays the same for 15 s
(its cursor blinks), and the setup ends at the bound of 600 s: `the
guest was not ready within 600s`. Under TCG a black boot screen settles
first, the keys go nowhere, and the setup ends with `the installer
wrote no SETUP.TXT`. Experiment 392 passed in run 43171009630
(2026-11-12) with the fixed wait of the earlier tag, and fails now.

## Premise

Each sign of `pod_guest::ready::Sign` ends in an error at its deadline,
so podvm has no fixed wait to give. The readiness is in `pod-guest`.

## Approach

COORD-116 (issue 372) asks podcrates for a sign that holds after a
fixed time (`Sign::After`), or a screen sign that ignores the cursor.
podvm passes it from `podvm_windows::ready_for` and runs `kvm.yml`
again.

## Decision

A provision that worked must not stop working on a readiness sign that
cannot see the guest.

## Prove

`kvm.yml` passes experiment 392 and experiment 450 under KVM

## Done

**Done 2026-11-15.** `kvm.yml` run 43672193303 at `d37ca215` (request
383), with podcrates `v0.49.0`: experiment 392 and experiment 450 pass
under KVM, and no emulator stays. The setup of Validation OS types after
the screen settles, and the three runs of 450 give their codes.

**Partial, 2026-11-15.** podcrates `v0.48.0` carries podcrates@T-633:
`Sign::After` and a screen sign that ignores a cursor box. podvm takes
the tag, and `podvm_windows::ready_for(accel, wait)` passes
`Sign::After(wait)` under TCG and a screen settle of 15 s before it
under KVM, with a bound of `wait` and 60 s more. `cargo test -p
podvm-windows provision_readiness` exits 0. In `kvm.yml` run
43657522107, `podvm windows setup` of Validation OS passed under KVM in
37 s; experiment 450 then failed on its own path of the provisioned
image (`$VHDX.podvm.qcow2`, where setup writes the name with the
extension replaced). The clause that remains: `kvm.yml` passes
experiments 392 and 450 under KVM.


# T-1897: The incus tier and the native tiers hold no limit of memory, CPU or processes for a detached run

**Source:** PodUtils/podrunner#110 (COORD-050 of podrunner, podrunner@T-162, 2026-11-15); the answer is issue 382
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

A unit of podrunner of the incus tier, or of the native tiers with no
root, has no limit of memory, CPU or processes: one job can take the
memory of the host. `run` refused `--memory` and `--cpus` with "resource
limits need a cgroup this runtime does not grant", and `--pids-limit` had
a row of status None.

## Premise

incus holds limits as keys of the instance (`limits.memory`,
`limits.cpu`, `limits.cpu.allowance`, `limits.processes`). On the native
tiers `--ulimit nproc=` and `--ulimit as=` already hold on `run -d`
(T-1655): the record keeps them and the launcher sets them. A cgroup v2
subtree for the other limits is T-1747.

## Approach

Parse `--memory` (`-m`), `--cpus` and `--pids-limit` into the incus keys,
give them to the instance of `run`, `run -d` and `create` of the incus
tier, and refuse them by name on each other tier. The report names the
limits that the tier holds.

## Decision

A limit is held or refused, never dropped: no tier takes a limit that it
does not hold.

## Prove

`cargo test -p podvm --bin podvm incus_limits` exits 0, the run of the incus stand-in sends `limits.processes` in the config of the instance, and `run --memory 512m` off the incus tier exits 125 naming the incus tier

## Done

**Done 2026-11-15.** `run/parse/limits.rs` maps `--memory` (bytes with
b, k, m or g, at least 6m) to `limits.memory`, `--cpus` to `limits.cpu`
(a whole number) or `limits.cpu.allowance` (a part, as a percent), and
`--pids-limit` to `limits.processes`; `-m` bundles as a valued short. The
incus job puts the keys in the config of the instance, for a foreground
run and for `run -d` and `create`. `prepare` refuses each of them off the
incus tier with exit 125, naming the incus tier and `--ulimit nproc=` and
`--ulimit as=`. The `limits` of the report of an incus run names the
keys. `cargo test -p podvm --bin podvm incus_limits` exits 0, the
stand-in test of `incus/tests.rs` finds `limits.processes` = 64 in the
config of the created instance, and on the cloud host `run --memory 512m`
exits 125 with the refusal.


# T-1898: A Windows guest has no terminal and no streamed output: `run -it windows:11 -- powershell` and `logs -f` of the console

**Source:** the split of T-1878 (2026-11-15)
**Category:** machine
**Milestone:** none
**Priority:** P3
**Effort:** L
**Status:** open

## Problem

The mailbox agent runs one command and gives its output at the end
(`WQOUT.TXT`). `run -it windows:NAME -- powershell` has no terminal, and
`logs -f` of a machine (T-1870) follows only the serial line, which
Windows does not write to.

## Premise

A terminal needs an agent of its own in the guest: a small Windows
program, cross-built with `x86_64-pc-windows-gnu` through zig, that opens
a ConPTY (`CreatePseudoConsole`) and joins it to a virtio-serial channel of
the plan (`pod-guest`, T-1865). The agent is generic, so it belongs to
podcrates.

## Approach

Ask podcrates for the agent and its host half by a COORD issue. podvm then
embeds the program in the answer file of T-1867 (the first logon installs
it, as it installs the mailbox agent), and `run -it` and `exec -it` of a
machine join the terminal of the host to the channel.

## Decision

The mailbox stays the path of a command with no terminal.

## Prove

On `kvm.yml`, after `podvm pull windows:2025`: `podvm run -it windows:2025
-- cmd /c "echo hi & exit 3"` under `script(1)` prints `hi` and exits 3,
and `logs -f` of a machine prints a line that the guest writes to the
channel.


# T-1899: A Windows guest has no viewer of its screen in a browser

**Source:** the split of T-1878 (2026-11-15)
**Category:** machine
**Milestone:** none
**Priority:** P3
**Effort:** L
**Status:** done

## Problem

A user of a machine (T-1870) sees its screen only through `podvm windows
screenshot` (T-1869) or an RDP client of their own. There is no live view.

## Premise

QEMU serves VNC on a Unix socket (`-vnc unix:PATH`, the option `vnc` of
the plan). A browser viewer needs a WebSocket bridge to that socket and
the noVNC page, served on the loopback. A static noVNC copy adds about
1 MiB (estimate) to the binary, or is fetched into the store with a pin, as
the static QEMU of T-1875 is.

## Approach

`podvm windows view NAME [--port P]` starts the bridge on 127.0.0.1 and
prints the URL. The page and the bridge are a separate module; the
WebSocket half can be a crate of podcrates.

## Decision

The viewer listens on the loopback only.

## Prove

On the cloud host under TCG, with a `run -d windows:dos` machine: `podvm
windows view` prints a URL, a WebSocket client of the experiment gets the
RFB greeting `RFB 003.008` through it, and a second client on another
address of the host gets no answer.

## Done

**Done 2026-11-15, later.** `podvm windows view` fetches the npm package of
noVNC 1.7.0 (`@novnc/novnc`, 155 185 bytes, its sha256 pinned in
`podvm_windows::tools::NOVNC`) into `tools/novnc-1.7.0` of the store,
unpacks the regular files under `package/` with no `..`, and serves them
at `/novnc/`; the page at `/` imports `core/rfb.js` and connects to
`/websockify` on the same host. A failed fetch keeps the page of the
address. Experiment 455, clause 5: the page imports `rfb.js`, and GET
`/novnc/core/rfb.js` answered 200 with the module (122 306 bytes). In
Chromium (Playwright) on the cloud host, the page of a `run -d windows:dos`
machine drew a 720x400 canvas with the live FreeDOS screen. `cargo test -p
podvm --bin podvm viewer` exits 0 with three tests (a path out of the copy
is refused).

**Partial 2026-11-15.** The keeper of a machine (T-1870) starts QEMU with
`-vnc unix:` on a socket in the runtime directory
(`podvm_windows::machines::vnc_socket`). `podvm windows view NAME [--port
P]` (`crates/podvm/src/windows/machine/viewer.rs`) listens on 127.0.0.1,
prints the URL, serves a page at `/`, and bridges each WebSocket of
`/websockify` (RFC 6455, the accept key from `sha1` and `base64`, which
the tree had already) to the VNC socket, byte for byte; it ends with the
machine. `cargo test -p podvm --bin podvm viewer` exits 0 (the accept key
of the example of RFC 6455, the frames). Experiment 455 on the cloud host
under TCG: PASS; the page answered 200, the WebSocket got 101 with
`s3pPLMBiTxaQ9kYGzzhZRbK+xOo=` and the first frame `RFB 003.008`, the
address 192.0.2.2 of the host refused the connection, and `stop` ended the
viewer.


# T-1900: A Windows guest follows the host architecture, so an arm64 host has no Windows guest

**Source:** the split of T-1878 (2026-11-15)
**Category:** machine
**Milestone:** none
**Priority:** P3
**Effort:** L
**Status:** open

## Problem

`run windows:NAME` on an aarch64 host refuses: the catalog has x86_64
media only, and the guest follows the host (`crates/podvm/src/windows/mod.rs`,
`run_windows`).

## Premise

Microsoft publishes Windows 11 on Arm as an evaluation VHDX and as an ISO
for Insiders (an estimate of the source; not checked). The boot needs
`qemu-system-aarch64` with `-M virt`, edk2 for aarch64 and a
virtio-capable driver set, as Windows on Arm has no inbox driver for the
devices of the x86_64 plan. `arm.yml` has an arm64 runner with KVM where
the runner image allows it (not measured).

## Approach

Find and pin a medium, add an aarch64 plan to `pod-guest` (podcrates), and
add the static `qemu-system-aarch64` to the store of T-1875.

## Decision

An x86_64 host keeps refusing an arm64 Windows guest: emulation is a
different product at a different speed.

## Prove

On an arm64 runner: `podvm run windows:11-arm64 cmd /c ver` prints a
version string of Windows and exits 0, and a new experiment records the
boot time.

# T-1906: The store keeps `machine/run-PID-*` after each guest of the machine tier

**Source:** PodUtils/podvm#400 (the live run of 2026-11-15)
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

After microvm units, `STORE/machine/` holds one `run-PID-*` directory for each guest (6 after the live run; `machine/` is 1.7 GB).

## Premise

`boot` removes the directory of its run when the guest ends; a podvm that is killed (the stop of a unit, a timeout of the caller) never reaches that line.

## Approach

Remove each `run-PID-*` directory whose PID runs no podvm, at the start of each boot.

## Decision

The directory of a running podvm stays.

## Prove

`cargo test -p podvm --bin podvm machine_run_dirs` exits 0, with a test that a run directory of a dead PID goes at the next boot and the one of a live PID stays.

## Done

**Done 2026-11-15.** Each boot of the machine tier first removes each
`run-PID-*` directory of `STORE/machine/` whose PID is not a running
process (`machine/guest/drive.rs`, `sweep`); a live PID keeps its
directory. The removal at the end of a boot stays: the sweep serves a
podvm that was killed before it. `cargo test -p podvm --bin podvm
machine_run_dirs` exits 0: a directory of a dead PID goes, the one of the
test's own PID and a file that is no run directory stay.


# T-1922: The machine tier ends before the exit code for a user with no root that `sudo -u` makes

**Source:** PodUtils/podrunner#195 (COORD-069 of podrunner, podrunner@T-291)
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

On a GitHub-hosted runner with KVM, as podrunner's lab user (made with `sudo -u USER --preserve-env=PATH,TMPDIR`, a fresh HOME, no root, `/dev/kvm` mode 0666), `podvm run --verbose --rm --podvm-tier=machine --podvm-mem 4G IMAGE true` of `v0.2.0-beta.24` exits 125 with "the guest ended before it gave the exit code of the payload", and the only line of QEMU is its chardev notice ("QEMU waiting for connection on ... .err"). The user of the runner passes the same command. The message does not say how the emulator ended or how far the guest came.

## Premise

QEMU's standard output closed with no exit marker and no error line, so QEMU ended on a signal or exited with no message, or the guest reset before its ready marker. Each of these differs in the exit status of the emulator and in the last lines of the console.

## Approach

1. The message of this failure names the exit status of the emulator (a code or a signal), whether the guest reached the command, and the last eight lines of the console before the ready marker (`machine/guest/drive.rs`).
2. Experiment 463 (job `nonroot` of `kvm.yml`) runs the command as the user of the runner and as a new user through `sudo -u`, with 4 GiB and with 1 GiB, and keeps the limits of the user and the end of the kernel log.
3. Fix the cause that 463 shows, then tell podrunner the release.

## Decision

Measure before a fix: the issue gives no line that tells the causes apart.

## Prove

Experiment 463 passes in the job `nonroot` of `kvm.yml`; `cargo test -p podvm --bin podvm the_end_of_the_emulator_is_named`.

## Done

**Done (2026-11-16).** The cause of PodUtils/podrunner#195, #198 and #199 is the memory of the guest for a large initrd, not the user with no root, the cache or the size alone. The machine tier sizes the memory of a guest for its initrd (`machine/guest/mem.rs`, three times the initrd and 512 MiB, an estimate), warns on a smaller `--podvm-mem`, names the estimate after a guest resets with no line, and names how the emulator ended, the time and the initrd. Measured: experiment 463 passes in the job `nonroot` of `kvm.yml` (run 43878005842): a root of 1400 MiB fails at `--podvm-mem 4G` with "an initrd of 1416 MiB likely needs about 4864 MiB of memory: give --podvm-mem 4864M", boots at 5G, and boots with no `--podvm-mem`; the user of the runner and a user with no root through `sudo -u` boot Alpine and a root of 300 MiB.

**Partial (2026-11-16).** Clauses 1 and 2 of the Approach are on `main`: the message names the end of the emulator and the console lines, and experiment 463 is in `kvm.yml`. Remaining: the run of 463, and clause 3.

**Partial (2026-11-16, the first run of 463).** Run 43816612095: clause 1 (the user of the runner) passed. Clauses 2 and 3 stopped before any guest, with "/home/runner/.config/podvm/registries.conf: Permission denied": the sudo of the runner kept `XDG_CONFIG_HOME` of the runner's user. podrunner's lab user does not get it (its run reached QEMU), so 463 now removes each `XDG_*` variable for the lab user and logs the names of the variables that reach it. Remaining: the next run of 463, and clause 3.

**Partial (2026-11-16, 463 passes).** Run 43817543398: experiment 463 passes. The user of the runner, and a new user through `sudo -u` with no `XDG_*` of the runner, a fresh HOME and its own store, each boot the pinned Alpine image on the machine tier under KVM with 4 GiB and with 1 GiB, and no emulator stays. So a user with no root as such is not the cause of PodUtils/podrunner#195. The difference is in podrunner's run: its image (`runner@sha256:351eb4de...`, which passes for the user of the runner in podrunner's `runner-image.yml`), the store of its installer, or the environment of its lab. `0.2.0-beta.25` carries the message of clause 1 of the Approach. Remaining: podrunner's run of its probe with `0.2.0-beta.25`, whose message names how the emulator ended and the last console lines; then clause 3. `0.2.0-beta.25` is out (release run 43825580962), and COORD-151 (#444) asks podrunner for that run.

**Partial (2026-11-16, podrunner's run with beta.25).** PodUtils/podrunner#198: the lab user's probe of podrunner's runner image (293 MiB in the store; one of 460 MiB fails alike) with `--podvm-mem 4G` ends with "the emulator was still running, and podvm killed it, before the guest reached the command", and no console line. The run did not reach its bound, so the wait ended because the console of the emulator closed. `0.2.0-beta.26` names which of the two ended the wait, the seconds since the start and the size of the initrd. Experiment 463 has clause 5: an image of Alpine and 300 MiB of random bytes, as the user of the runner and as the lab user. Remaining: that run, podrunner's run with beta.26, then the cause.

**Partial (2026-11-16, podrunner's run with beta.27).** PodUtils/podrunner#199: with the cached base archive removed, the runner image fails as the lab user ("the console of the emulator closed 2.6 s after the start, with an initrd of 1348 MiB", no console line), and `alpine:3.20` passes on the same host for the same user. So the cache and the user are not the cause; the size of the initrd is the lead. A kernel panic prints at EMERG past `loglevel=0` (the note of `machine/ssh/qemu.rs`), and no console line came, so the guest likely did not start: the emulator ended while it loaded the initrd. podvm now waits up to 2 s for the emulator's status after its console closed, so the message names a code or a signal (an OOM kill) in place of "still running". Experiment 463 has clause 6: a root of 1400 MiB with `--podvm-mem 4G` and `8G`, with the lines of the kernel log that name an OOM kill. Remaining: that run, then the cause and its fix (more memory, or a root on a disk or on 9p in place of an initrd).

**Partial (2026-11-16, the threshold).** Runs 43875288378 and 43876504275 (experiment 463 clause 6): a root of 1400 MiB (an initrd of 1416 MiB) resets the guest at `-m 4G` (the emulator exits with 0 after 1.4 s, no console line) and boots at 5G, 6G and 8G; the cause of PodUtils/podrunner#199 is the memory of the guest. `machine/guest/mem.rs` estimates the need as three times the initrd and 512 MiB (an estimate from this measurement): with no `--podvm-mem` the guest of an initrd over 100 MiB gets the estimate in place of 512 MiB; a smaller `--podvm-mem` gives one line before the boot; and the message of a guest that reset with no line names the estimate. COORD-161 (#454) tells podrunner to give the unit 8G. Remaining: the run of clause 6 that holds the three cases; a root on a disk in place of an initrd, which removes the copy, is a separate entry when a caller needs it.

# T-1932: A foreground `run windows:NAME` writes its overlay into the tmpfs of the runtime directory

**Source:** the review of `v0.2.0-beta.31` (2026-11-17), after T-1867
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

A foreground `podvm run windows:NAME CMD` staged its per-run directory under `$XDG_RUNTIME_DIR`, overlay included. The overlay grows with each write of the guest, and on many hosts that directory is a small tmpfs: on a hosted runner it holds about 1.5 GiB, and the install of T-1867 failed with no error in a log when its root disk filled it. A detached machine (`run -d`) keeps its overlay beside the catalog already.

## Premise

The install of T-1867 moved its root disk into the store (`windows/install_dir.rs`); the run takes the same work directory.

## Approach

`WorkDir::run()` makes a work directory in the store, and the plan of the run takes its overlay there; the directory is removed at the end, unless `PODVM_WINDOWS_KEEP`.

## Decision

The sockets and the small files of the run stay in the runtime directory: a socket path holds at most 107 bytes.

## Prove

Experiment 452 on `kvm.yml` (`only=install`) passes clause 5 (`run windows:NAME ver`) with the overlay in the store, and no `podvm-windows-*-run` directory stays in the store after it.

## Done

**Done (2026-11-17, runs 44104748355 and 44126060517).** Clause 5 of experiment 452 passes on both legs for `windows:2025` and `windows:11`, with the overlay of the run in the store and no `podvm-windows-*-run` directory left after it (T-1933 ended the timeout on 2 CPUs).

**Partial (2026-11-17, run 44088895746).** Experiment 452 (`windows:2025`) counts the work directories of a run left in the store after clause 5: 0 on both legs; the leg with 4 CPUs passes clause 5 with the overlay in the store (rc 0 in 18 s). Remaining: clause 5 on the leg with 2 CPUs, which T-1933 holds.

**Partial (2026-11-17, run 44077136976).** `windows:11` on `b2d736a`: the leg with 8 GiB and 4 CPUs passes each clause, with the overlay of `run windows:11 ver` in the store (rc 0 in 53 s) and clause 7 on `windows:11` for the first time (`exec ver`, `exit 7`, `cp`, `stop` by `guest-shutdown`, in 34 s). The leg with 2 CPUs failed clause 5 at 600 s (the first boot of the fresh golden image, T-1933), and passed clause 7 on the next boot (51 s). Remaining: a run where clause 5 passes on both legs (after T-1933), and no `podvm-windows-*-run` directory left in the store.

**Partial (2026-11-17).** `windows/run.rs` puts the overlay of a foreground run into `WorkDir::run()` in the store (`windows/install_dir.rs`, which also serves the install). `cargo test -p podvm windows` passes. Remaining: the run of experiment 452.

# T-1933: The first `run windows:NAME` of a fresh golden image can miss its agent on 2 CPUs

**Source:** runs 44050312708 (attempt 1) and 44077136976 of `kvm.yml` (2026-11-17)
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

On the leg with 4 GiB and 2 CPUs, the first `podvm run windows:NAME ver` of a golden image fresh from `pull` failed at its bound of 600 s ("the agent did not write WQREADY.TXT") in two of three runs since the guest tools of T-1868 (`windows:2025` in run 44050312708, `windows:11` in run 44077136976). The next boot of the same image passed: the detached machine of clause 7 answered `exec`, `cp` and `stop` in 51 s.

## Premise

Measured (runs 44082202946, 44088895746): the boot after the install is short (16 to 31 s), so the first guess (a long setup of the drivers after the restart that `msiexec` asks for) is wrong. The fault is the foreground run through the mailbox on 2 CPUs, after the guest tools of T-1868; a detached machine, which uses the QEMU Guest Agent, passes on the same image.

## Approach

`pull` boots the installed disk once more before it becomes the golden image (`windows/settle.rs`): a `ver` through the mailbox agent with a bound of 20 min (an estimate). The golden image keeps the result of that boot.

Second (2026-11-17): a foreground `run windows:NAME CMD` of a golden image makes a machine with a free name, waits for its QEMU Guest Agent, runs the command as `exec` does, and removes the machine (`windows/machine/once.rs`). Where the agent gives no answer within 300 s, or the run has extra arguments of the emulator, or `PODVM_WINDOWS_MAILBOX` is set, the command goes through the mailbox, as before.

## Decision

A failed boot of the installed disk fails the `pull`, and the disk is kept as for any failed install: a golden image whose first boot does not answer is no golden image.

## Prove

Experiment 452 on `kvm.yml` passes clause 5 on the leg with 2 CPUs for `windows:11` and `windows:2025`, and `pull` names the time of the first boot.

## Done

**Done (2026-11-17, run 44126060517 on `fdd7f06`).** Experiment 452 passes for `windows:11` on both legs, after `windows:2025` passed on both in run 44104748355: on the leg with 2 CPUs the foreground `run windows:NAME ver` goes through the guest agent of a short-lived machine, no machine and no work directory of the run stay, and clause 7 passes. The mailbox stays the fallback (measured in each run, rc 0); COORD-175 (#468) asks for evidence of its old timeout.

**Partial (2026-11-17, the run on the agent).** `windows/machine/once.rs`: a foreground `run windows:NAME` of a golden image goes through the guest agent of a machine, which passed on 2 CPUs in each run; the mailbox stays the fallback. `machine::create` makes a machine with no line on stdout, and `life::remove` removes it with no line on stdout. Experiment 452 clause 5 also counts the machines that stay, and measures the run through the mailbox (`PODVM_WINDOWS_MAILBOX=1`) with no judgement. `cargo test -p podvm windows` passes. Remaining: a run of experiment 452 on `kvm.yml` where clause 5 passes on both legs.

**Partial (2026-11-17, run 44097296278 on `5e7ba3d`).** Both legs failed clause 5 the same way: `run windows:2025 ver` on the agent waited out the bound of 900 s of the experiment (rc 124), and its machine and its emulator stayed (clause 4). The cause is in `once.rs`: the client of the readiness probe (`qga::ready` gives a connected client) stayed open in the `match` while `exec` connected again, and QEMU serves one client of the channel at a time. The probe's client now ends before `exec`. In the same run, the run through the mailbox (measured) passed in 18 s on both legs, also on 2 CPUs, and clause 7 passed (14 s and 18 s). Remaining: the next run.

**Partial (2026-11-17, run 44104748355 on `89edd7f`).** Experiment 452 (`windows:2025`) passes on both legs. On the leg with 2 CPUs, `run windows:2025 ver` on the guest agent gives rc 0 in 15 s, no work directory and no machine of the run stay, the run through the mailbox (measured) gives rc 0 in 16 s, and clause 7 passes in 14 s. Remaining: the same run for `windows:11`.

**Partial (2026-11-17, run 44088895746, the fault is the mailbox run).** `windows:2025` on `9d6be71`: the extra boot of `pull` passes on both legs (16 s and 18 s), and the leg with 4 CPUs passes each clause. On the leg with 2 CPUs the next boot, the first `run windows:2025 ver`, failed again at 600 s ("the agent did not write WQREADY.TXT"), and the detached machine of clause 7 on the same image passed (`exec`, `cp`, `stop` in 16 s). So the fault is not the first boot of the image (the Premise was wrong): it is the foreground run through the mailbox, on 2 CPUs, in 3 of 4 runs since the guest tools of T-1868 (44050312708 attempt 1, 44077136976, 44088895746; 44082202946 passed). The detached machine reaches the guest through the QEMU Guest Agent, not the mailbox. The agent of the mailbox probes for its volume 600 times with a nap (about 20 min), and it writes no line before it finds the volume, so a run that times out cannot tell "the agent did not start" from "the volume did not come". The extra boot stays: it costs some 20 s and proves that the installed disk boots. Next: read what the guest did (a screen of the foreground run at its bound, or a line of the agent before the probe), and judge whether a foreground run of an image with the guest tools goes through the QEMU Guest Agent, as a detached machine does. COORD-175 (#468) asks podcrates for that evidence: a line of the agent before its first probe, or a screen of `pod_guest::run` at the bound.

**Partial (2026-11-17, run 44082202946).** `windows:11` on `2c18d67`: experiment 452 passes on both legs. `pull` prints "first boot of the installed disk in 31s" (8 GiB, 4 CPUs) and "in 29s" (4 GiB, 2 CPUs); the first `run windows:11 ver` of the golden image is rc 0 in 22 s and 19 s, and clause 7 passes in 17 s and 14 s. So the extra boot ends the fault, but the Premise is not confirmed: that boot is short, not a long setup of the drivers. Something of the first boot after the install held the agent once in two runs on 2 CPUs, and the extra boot takes it in the install. One pass after two failures of three is not a rate: more runs of the leg with 2 CPUs. Remaining: those runs (`windows:2025` next).

**Partial (2026-11-17).** `windows/settle.rs` boots the installed disk once after the power-off of the install (after the reports of the first logon are read) and runs `ver` through the agent with a bound of 20 min; `pull` prints "first boot of the installed disk in TIME". `cargo test -p podvm windows` passes. Remaining: the runs of experiment 452.

# T-1941: The built-in `machine` profile asks for 1 GiB, which a file-size ceiling under 1 GiB refuses

**Source:** the external QA of `0.2.0-beta.31` (2026-11-17), issue 481
**Category:** machine
**Milestone:** none
**Priority:** P3
**Effort:** S
**Status:** done

## Problem

With `RLIMIT_FSIZE` under 1 GiB (the tester's host had 1,000,000,000 bytes), `run --profile machine` and `--profile bun-runtime` refuse at once: "guest memory 1073741824 bytes over the RLIMIT_FSIZE ceiling". The Linux default is no limit.

## Premise

T-1305 refuses a guest memory over the soft `RLIMIT_FSIZE`, because a memory image is a file. A plain boot (`-m`) has anonymous memory, and nothing saves a guest yet.

**Corrected (2026-12-01).** A guest can now be saved: [T-2008](machine.md) (partial) writes a saved state of a guest of `--podvm-init=image` to a file. The check is then right for a run that writes or restores a state, and the question of the Approach is only for a plain boot.

**Checked (2026-11-24, 0.2.0-beta.40), as uid 1000.** `prlimit --fsize=1000000000 podvm run --profile machine IMAGE true` still refuses with the line of the Problem.

## Approach

Either the two profiles take the soft ceiling where it is under their memory, or the check applies only where a memory image is written to a file. The second changes T-1305: a question for the owner.

## Decision

The session took the second half of the Prove (2026-12-04): the check of T-1305 stays, and its line names the profile and the remedies. A check only where a memory image is written changes the ruling of T-1305, which belongs to the owner; it is not urgent, as the remedy is one flag.

## Prove

With `prlimit --fsize=1000000000`, `run --profile machine IMAGE true` passes the check, or refuses with a reason that names the profile and a remedy.

## Done

**Done (2026-12-04).** One line for a guest memory over the ceiling (`tier::mem_refusal`), for `run`, `create`, `exec` and `machine ssh`: both numbers, then with `--profile NAME` "give -s limits.memory=SIZE or --podvm-mem SIZE of at most CUR bytes", else "give --podvm-mem SIZE ...", and "or raise the ceiling with `ulimit -f unlimited`". The table test `the_ceiling_refusal_names_the_profile_and_a_remedy` holds the three forms. Measured as uid 1000 with `prlimit --fsize=1000000000`: `run --profile machine alpine:3.20 true`, `run --profile bun-runtime true` and `run --podvm-tier=machine --podvm-mem 2g ...` exit 125 before and after; before, the line named the two numbers only; after, it names the profile and each remedy. No guest started.


# T-1954: The external QA of `0.2.0-beta.31`, third batch: the machine tier

**Source:** the external QA of `0.2.0-beta.31` (2026-11-17), issues 516, 537, 538, 539, 540 (511 moved to [T-2109](machine.md) on 2026-12-01), verified by T-1950 from the code
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

A sealed bundle from `tar -C DIR -cf X .` is refused (516), and one with a directory member waits 120 s with a wrong cause (538); stdout of a guest is text (537); `stop` of a guest gives the payload no SIGTERM and no exit code (539); `logs` of a guest drops stderr and `--tail` (540).

## Premise

T-1950 traced each item in the code; a cloud session starts no guest.

**Checked (2026-11-24, 0.2.0-beta.40), from the code (no guest started).** Each of 511, 516, 537, 538, 539 and 540 is open. 511: `machines::root()` is `machines` beside the catalog under `$HOME` unless `PODVM_MACHINES_DIR` is set; T-2042 made `inspect` and `wait` find a record by name or id (fixed on 2026-11-27 in `42869bdb`: [T-2109](machine.md)). 516: `inside()` of `machine/guest/sealed.rs` refuses the `./` entry that `tar -C DIR -cf X .` writes. 538: `sealed.rs` has not changed since the report. 537: `machine/guest/drive.rs` splits the console by line and converts each line with `from_utf8_lossy`. 539: `stop_record()` of `windows/machine.rs` gives a Linux guest `system_powerdown` with no grace, then QMP `quit`. 540: `logs` reads `serial.log` only; `--tail` and `--limit-bytes` work since T-2046.

## Approach

One change for each item; each is measured on `kvm.yml` (a cloud session starts no guest).

## Decision

The authorization of the lead on 2026-12-03 let this session start guests: each repro ran on a guest under TCG with the static QEMU 11.1.3 that podvm fetches (the host has no `/dev/kvm`), one guest at a time, each bounded by `timeout`. The log of `run -d` holds stdout and stderr of the payload in one file (`serial.log`), as the log of the other tiers does (pod-supervise: "what its payload wrote to stdout and stderr"). The guest init ends each process that the command left when the command ends, as docker does.

## Prove

On a guest under TCG, the repro of each issue gives the result of the fix, and the beta.42 binary gives the fault; `cargo test -p podvm --bin podvm -- machine::` passes the table tests of the fix.

## Done

**Done (2026-12-03).** Commits `0d4ca738`, `43d66bfa` (516, 538), `d4b4f06c`, `d110dc7f`, `741ef985` (537), `ddbf4c31` (540) and `ed905b03` (539). Each repro ran on a guest of `alpine:3.20` under TCG, as root, against the beta.42 binary (before) and the fix (after). 516: the bundle of `tar -C DIR -cf X .` was refused with the cause `..` or a leading `/` and exit 125; after, it runs and the guest reads `/d/f`. 538: a bundle with the directory member `./var/run/` (a link to `/run` in Alpine) gave `does not unpack` and `did not reach the guest`; after, it runs and the link stays. A bundle that does not unpack (a file member `etc`) ended with 125 after 132 s; after, with 125 after 3 s and the line `a member of the bundle does not unpack: is a directory`. The table test `each_form_of_a_member_name_lands_or_refuses_by_one_rule` holds the forms `./`, `.`, `./d/`, `d/`, `././d/./f`, `..`, `/abs`, a symbolic link, a hard link, two run files, and a directory member over a link of the image. 537: `printf '\377\376a\r\nb'` gave `U+FFFD U+FFFD a \n b \n` on stdout; after, the 6 bytes. `printf 'e\377\r' >&2` lost the `\r`; after, the 3 bytes. The console of a guest is raw (`stty` in the guest: `-opost` on `ttyS0`), the port of stderr cooked (`opost onlcr` on `ttyS1`); the table test `the_output_of_a_guest_is_the_bytes_of_the_command` runs each payload through both. 540: `logs` of `run -d` gave the five lines of stdout and no line of stderr; after, both, each line whole, and `logs --tail 3` gives the last three. 539: `stop -t 3` of a payload with a trap of TERM and `sleep 120 &` took 10.5 s and recorded 137, though the payload wrote `got-term`; after, it took 0.2 s and recorded `the guest ended, exit code 7`. A payload that ignores TERM: `stop -t 2` took 2.5 s and recorded 137. `kvm.yml` did not run these repros. Not released: it ships in the beta after `0.2.0-beta.42`.

# T-1959: The donor study: the machine tier

**Source:** PodUtils/podvm#576, the donor study of 2026-11-17
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** open

## Problem

Path values in QEMU options have no comma escape, so a comma in a host path adds an option. The machine tier refuses `--memory`, `--cpus`, `--pids-limit` and `--ulimit` (T-1808). The guest has no typed agent and boots cold each run. The QEMU child keeps the invoking user's file view.

## Premise

Take `pod-guest` `escape()` for the quoting. Do not repeat T-1723, T-1874, T-1890 or T-1868.

## Approach

1. FD-03/TH-41: escape each QEMU path value; refuse a non-UTF-8 path.
2. FD-01: hold `--memory`, `--cpus` and `--pids-limit` in the guest.
3. TH-28/FD-02: typed guest agent (podcrates: ask by COORD).
4. FE-01/TH-32, FE-03, FD-04/TH-30 and the P2 and P3 items of the issue.

## Decision

-

## Prove

One table test: a `-v` host path with a comma gives one `-virtfs` option with the comma doubled, and a non-UTF-8 path gives a named refusal.

# T-1964: The incus tier cannot size the root disk of an instance

**Source:** PodUtils/podrunner#296 (COORD-089 of podrunner, ask 1), COORD-186 (PodUtils/podvm#582)
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

githome's units on the `incus` kind need a bounded root disk (40 GB).
The filesystem must refuse writes above that quota while the host pool
has room. Podrunner described the expected error as `ENOSPC`
(podrunner@T-482).

## Premise

The `root` device of a new instance must name the pool of its profile, and `pod-incus` of `v0.70.0` has no read of a profile. COORD-186 (PodUtils/podvm#582) asks podcrates for `Client::profile` or a device update.

## Approach

`run -d --podvm-tier=incus --storage-opt size=N`: podvm copies the `root` device of the default profile, adds `size`, and creates the instance with it. A pool driver with no quota is a refusal that names the driver (exit 125). The native tiers and the machine tier refuse `--storage-opt` by name until T-1968.

## Decision

-

## Prove

`sh experiments/474-incus-root-quota.sh` in the `incus` job of `kvm.yml`:
incusd reports a 1 GiB root on a btrfs pool with room. A write of 16 MiB
passes. A write of 2 GiB reaches the quota. Incus exec gives the command's
exit and the transcript records the kernel's error.

## Done

**Done (2026-11-25).** Hosted run 45616608586 at `ddb185b1` passed
experiment 474 on Btrfs. Incus reported a root quota of 1,073,741,824
bytes. The 16 MiB write succeeded. The 2 GiB write stopped at
1,039,343,616 bytes with `Quota exceeded` and payload exit 7. The pool
still had 7,507,083,264 bytes free. The experiment verified removal of
the instance. The job also passed experiment 471.
[Transcript](../experiments/results/incus-root-quota.txt)
[Hosted run](https://github.com/PodUtils/podvm/actions/runs/45616608586)

**Partial (2026-11-18).** podcrates `v0.71.0` (PodUtils/podcrates#228, podcrates@T-925) gives `Client::profile` and `Client::instance_state`. `run -d --podvm-tier=incus --storage-opt size=N` (also `run` and `create`; `N` as `1G`, `1GB`, `1GiB`, `512MiB` or bytes, at least 64m) copies the `root` device of the default profile with `size` (`incus::run::apply_limits`); after the start, `incus::run::size_held` reads the state of the root disk, and a pool that reports no limit refuses the run and leaves no instance. Each other tier refuses the flag by name; docker's other options of the flag are refusals. Experiment 434 clause 17, on the `dir` pool of route A: `run -d --storage-opt size=1GiB` exits 125 with "the storage pool of the instance holds no size of its root disk", no instance stays, and a native run refuses the flag by name. The run found a fault, fixed in `d812a02`: `size=1GiB` was refused. `storage_opt_takes_each_spelling_of_a_size` pins the spellings. The quota-backed pool proof followed on the hosted runner.


Hosted run 45593099465 on `04c8b7f4` reported a 1 GiB Btrfs root, then
`inspect` gave `Stopped -`. The run did not capture the write's result.
Experiment 474 now collects the write status and output over Incus exec.
The pool must still have more than 2 GiB free after the write.

Hosted run 45615157310 on `1697fe3d` wrote 16 MiB and stopped the large
write at 1,039,327,232 bytes. Incus exec gave exit 7. Alpine's `dd` said
`Quota exceeded`. The earlier assertion expected different wording and
stopped before recording the pool's free space. The experiment now
accepts that wording and records free space before the output checks.

# T-1965: The incus tier gives no CPU time and no peak memory of an instance

**Source:** PodUtils/podrunner#296 (COORD-089 of podrunner, ask 2), COORD-186 (PodUtils/podvm#582)
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

The processes of an incus instance belong to incusd, so podrunner cannot sample them on the host; githome needs the CPU time and the peak memory of each unit (podrunner@T-483).

## Premise

`GET /1.0/instances/NAME/state` gives `cpu.usage` and `memory.usage_peak`; `pod-incus` of `v0.70.0` has no read of it. COORD-186 (PodUtils/podvm#582) asks podcrates for `Client::instance_state`.

## Approach

`inspect` of an instance of the incus tier gives `CpuSeconds` and `PeakMemoryBytes` at each read; the run report of `run -d` takes them at the end of the run, from the last state that podvm read before the instance went.

## Decision

-

## Prove

Experiment 434: after `run -d --podvm-tier=incus public.ecr.aws/docker/library/alpine:3.20 sh -c 'yes >/dev/null & sleep 5; kill %1'`, `inspect --format '{{.CpuSeconds}} {{.PeakMemoryBytes}}'` prints two numbers greater than 0.

## Done

**Done (2026-11-18).** `inspect --podvm-tier=incus NAME` gives `CpuSeconds` (the `cpu.usage` of the state, in seconds), `PeakMemoryBytes` (`memory.usage_peak`) and `OomKills` (`Client::oom_kills`, from the metrics of incusd), as fields of `--format` and in the JSON; a value that incusd does not give is a dash (`incus::inspect::usage_of`). Experiment 434 clause 18: a `run -d` that counts to 300000 and holds 30 MB gives `1.162 61513728 0`. The values are those of a running instance. Corrected on 2026-11-23: the instance of a `run -d` stops when its command ends, and incusd then gives no value, so each was a dash after the end; [T-2076](machine.md) gives the usage of a stopped instance.


# T-1966: The incus tier cannot run a container engine in an instance

**Source:** PodUtils/podrunner#296 (COORD-089 of podrunner, ask 3)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

githome's G-21 needs `dockerd` in a unit of the `incus` kind with no NIC and one channel (podrunner@T-485). The incus tier refuses `--podvm-engine`, and podvm sets no `security.nesting`.

## Premise

An unprivileged incus container runs `dockerd` with `security.nesting=true` and the intercepts of `mknod` and `setxattr`, where the host loads `overlay` and `br_netfilter`.

## Approach

`--podvm-engine` on the incus tier sets `security.nesting=true`, `security.syscalls.intercept.mknod=true` and `security.syscalls.intercept.setxattr=true` on the instance; the refusal of the table of T-1854 goes for it; `inspect` names the keys.

## Decision

-

## Prove

Experiment 434: `PODVM_434_MIRROR=1 sh experiments/434-incus-tier.sh` exits 0: in clause 16, `run -d --podvm-tier=incus --podvm-engine --podvm-net none` of the image of the docker engine starts `dockerd`, `exec UNIT docker info` names a storage driver, and the instance has `security.nesting`.

## Done

**Done (2026-11-18).** `--podvm-engine` on the incus tier: the run of the tier no longer refuses it, and `incus::run::engine_keys` gives the instance `security.nesting=true`, `security.syscalls.intercept.mknod=true` and `security.syscalls.intercept.setxattr=true` (for `run`, `run -d` and `create`, through the keys of the job). The parity row and the help say it; `engine_gives_the_instance_nesting_and_the_two_intercepts` pins the keys. Experiment 434 on the cloud host (incus 6.0.0 of route A, as a user with no root, `PODVM_434_MIRROR=1`) exits 0, "THE INCUS TIER RUNS": in clause 16, `run -d --podvm-engine --podvm-net none` of `mirror.gcr.io/library/docker:dind` with `dockerd --iptables=false --ip6tables=false --bridge=none` answers `docker info` with the driver `overlayfs`, `security.nesting` is `true`, and `rm -f` leaves no instance (clause 9). Clause 12 takes the current wording of the refusal of `rm` of a running instance. Not measured: a network of the engine (no NIC by design of the unit), and the host modules `br_netfilter` for a bridge.


# T-1967: The machine tier has no limit of processes in a guest

**Source:** PodUtils/podrunner#296 (COORD-089 of podrunner, ask 4)
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

githome's G-12 needs `pids.max` for a unit of the `microvm` kind (podrunner@T-488). The machine tier refuses `--pids-limit`.

## Premise

The init of each guest mounts cgroup2 on `/sys/fs/cgroup` (T-1780), and the guest runs as root, so it can enable `pids` and make a child.

## Approach

`--pids-limit N` on the machine tier: the init writes `+pids` to `cgroup.subtree_control`, makes `/sys/fs/cgroup/payload`, writes `pids.max`, and moves the payload into it before the exec. The parity row and the table of T-1854 change with it.

## Decision

-

## Prove

As uid 1000, under KVM or TCG: `run --podvm-tier=machine --pids-limit 16 public.ecr.aws/docker/library/alpine:3.20 sh -c 'for i in $(seq 40); do sleep 5 & done; wait'` prints a failed fork and exits non-zero.

## Done

**Done (2026-11-18).** `--pids-limit N` on the machine tier: `run::cgroup::limits` takes the tier and lets `limits.processes` through for the machine tier only (each other limit there stays a refusal); the request of the guest carries it, and `machine::guest::init::with_pids` puts the shell of the init in the cgroup `/sys/fs/cgroup/podvm-payload` with `pids.max` before the ready marker, so the command and each child count. A guest that cannot hold it ends the run with 125 and one line. Measured as uid 1000 on the cloud host under TCG (`PODVM_MACHINE_ACCEL=tcg`, no `/dev/kvm` there) with `docker.io/library/alpine:3.20`: `--pids-limit 8` and a loop of 20 `sleep &` print `8` from `pids.max`, then `sh: can't fork: Resource temporarily unavailable`, and the run exits 2; no emulator stays. `--memory 64m` on the machine tier still exits 125 by name. The unit test `pids_limit_goes_into_a_cgroup_of_the_guest_before_the_ready_marker` pins the place of the block and the refusal of a value that is not digits.


# T-1968: No tier gives a sized writable disk to a unit

**Source:** PodUtils/podrunner#296 (COORD-089 of podrunner, ask 5)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

githome's G-18 needs `limits.disk`: a job past the size of the writable layer and the work directory gets `ENOSPC` (podrunner@T-496).

## Premise

Incus uses the root quota of T-1964. The machine tier can use a bounded
per-run block device for the writable layer and work directory. On the
namespace rung, a user without root can use tmpfs with `size=` (memory)
or a FUSE file system to limit bytes.

## Approach

Machine tier: a flag that sizes the writable disk of the guest. Namespace rung: `--tmpfs PATH:size=N` on the work directory, named as memory in the report; podrunner chooses. Each case that cannot hold a size refuses by name.

## Decision

Decision (2026-11-26): the machine tier takes docker's `--storage-opt
size=N` and adds no `--podvm-*` flag. Docker gives that option the size of
the writable layer of the container, and the guest disk holds that layer.
The incus tier already reads the same option as the size of the root disk
(T-1964), so one parser and one table serve both tiers. The size is 64m to
16 TiB: ext4 with 32-bit block numbers holds no more.

podvm writes the empty ext4 file system itself (`machine/guest/disk/ext.rs`).
The host needs no `mke2fs`, and the guest needs no tool of the image. The
podcrates `v0.85.0` search for an ext4 or a file system writer found only
`pod-guest::fat16` and `pod_guest::squashfs`. The writer is a candidate
for podcrates, beside `fat16`.

The guest root is an overlay with the initramfs as the lower layer and the
disk as the upper layer. `podvm guest-disk` moves `/dev`, `/proc` and
`/sys` into it, moves it onto `/` and changes the root, as `switch_root`
does. It does not delete the initramfs, because the initramfs is the lower
layer. A run with the size boots and does not use a saved state
(`state::refusal`, T-2008).

## Prove

Machine tier: `python3 -I experiments/481-machine-sized-disk.py` as a user
that is not root, under TCG: a guest with a 64 MiB disk writes 16 MiB in
`/work`, a write of 96 MiB gets `No space left on device`, the run gives the
exit code of the payload, and no disk file and no emulator stay. Namespace
rung: as uid 1000, `run -d --tmpfs /w:size=64m` gives the same to a write of
100 MiB in `/w`.

## Done

**Done (2026-11-26).** Both parts hold. The namespace rung: podcrates `v0.86.0` gives
`Plan::tmpfs` (T-2102, #667). `--tmpfs GUEST:size=N` is now a tmpfs of
pod-enter with `size=N`, `nosuid` and `nodev` on the namespace rung, for
`run`, `run -d` and `create`. The record carries it in `PODVM_TMPFS`, and
the foreground run and the launcher read it into the plan. The payload
does not see the variable. `exec` joins the mount namespace of the run and
mounts nothing. The banner (`--verbose`), `inspect` (`.Tmpfs`) and
`--report` (`tmpfs`) name each mount as memory. The chroot rung, the
userland rung, a rung that `PODVM_MODE` forces, `--podvm-init=image` and
the syscall tier (other than its `/tmp` cap) refuse the run by name with
125. podvm never gives a directory with no limit in their place. A path
at, under or over a volume, a path with a comma and `ro` refuse by name.
A `--tmpfs` with no `size=` stays the directory of T-1655.

The earlier `Permission denied` of `unshare -Ur -m` did not come back:
on this host, uid 1000 mounted a tmpfs with `size=64m` in its own user and
mount namespaces. Proof as uid 1000 with a private store and
`mirror.gcr.io/library/alpine:3.20`. Before (the release build of `main` in the
lead checkout): a foreground `run --tmpfs /w:size=64m` wrote 100 MiB into
`/w`, and `run -d` refused `--tmpfs`. After: the foreground run showed
`tmpfs /w tmpfs rw,nosuid,nodev,relatime,size=65536k` in `/proc/mounts`.
A write of 100 MiB stopped at 64 MiB with "No space left on device", and
a write of 16 MiB passed. `run -d --tmpfs /w:size=64m` ran. `exec` saw the
same mount, wrote 16 MiB, and the next write got "No space left on
device". `inspect --format '{{json .Tmpfs}}'` gave
`["/w:size=67108864 (memory)"]`. `create` and `start` gave `ENOSPC` past
8 MiB. With `PODVM_USERNS=0`, pod-enter's own user namespace held the
mount. Under `scripts/dev/nouserns.c`, `run`, `run -d` and `create` each
refused with 125: "--tmpfs /w:size=67108864 is refused: it needs the
namespace rung, and this host gives the userland rung, which has no mount
namespace of its own; podvm does not give a directory with no limit in its
place". No container stayed. The unit tests
`each_tmpfs_with_a_size_is_a_mount_with_its_limit`,
`each_entry_but_the_namespace_rung_refuses_a_tmpfs_by_name` and
`the_record_reads_back_each_tmpfs_or_names_the_bad_part` pin the parser,
the refusals and the record.

Remaining: none for the namespace rung. A rule of the confinement on a
tmpfs that the image does not hold stays open in podcrates (its
`v0.86.0` notes).

The machine tier (2026-11-26) holds `--storage-opt size=N`.
podvm makes a sparse file of N bytes in the run directory. It writes an
empty ext4 file system into the file. podvm gives the file to the guest as
a virtio disk with the serial `podvm-disk`, `cache=unsafe` and
`werror=report`. The run directory goes at the end of the run. A second
boot of T-2016 gets a new disk. The init execs `podvm guest-disk` after its
first mounts. That command loads the closure of `crc32c_generic`,
`virtio_blk`, `ext4` and `overlay` from the pinned modloop, mounts the disk
and makes the overlay the root. Then it execs the rest of the init. A
failure writes its reason, and the guest ends the run with 125 before the
command starts. The first guest run showed this path with one true line:
the closure was not loaded in order, and `finit_module` of `ext4.ko` gave
ENOENT. podvm refuses these cases by name with 125 before the pull: a size
over 16 TiB, an arm64 guest and `PODVM_MACHINE_KERNEL`. podvm refuses the run
before the boot when the store has fewer free bytes than N. A run with the
size and `--podvm-init=image` boots, and podvm names the refusal of the
saved state.

A `-v` volume, such as podrunner's `/podrunner-work`, is a 9p mount of a
host directory over the new root. The disk does not bound it. The line of
each volume, the help and `docs/limits.md` say so. A write of 80 MiB to a
9p volume of a run with a 64 MiB disk succeeded on the host.

Proof: experiment 481 on the cloud host as uid 1000 under TCG (no
`/dev/kvm`), QEMU 11.1.3 of the store, passed nine of nine clauses. The
16 MiB write succeeded, and the 96 MiB write stopped at 47,898,624 bytes
with `No space left on device`. The root was `overlay` with
`upperdir=/podvm-disk/upper`, and the run gave exit 7. No disk file, run
directory or emulator stayed. The control with no disk wrote 96 MiB into
the RAM root. `size=17T` and the size on the syscall tier each gave 125.
The unit tests `the_size_of_a_disk_holds_or_refuses_by_name`,
`storage_opt_takes_each_spelling_of_a_size` and
`the_machine_tier_takes_the_size_of_its_disk` pin the parser and the
refusals. `e2fsck_finds_no_fault_in_the_disk` runs `e2fsck -f -n` of
e2fsprogs on a 64 MiB disk and on a 9-group disk. It found the planted wrong
count of free blocks.
[Transcript](../experiments/results/machine-sized-disk.txt)

The earlier TCG probe of the virtio ext4 disk is in
[the virtio ext4 transcript](../experiments/results/machine-virtio-ext4.txt).

Amended (2026-11-26). podcrates imported `disk/ext.rs` into `pod-guest`
(`pod_guest::ext4`, podcrates task 1500, the answer to COORD-260, #680)
and found one fault (PodUtils/podcrates#273): the superblock copy of a
group past 65535 kept only the low 16 bits of its group number in
`s_block_group_nr` (group 78125 gave 12589); `mke2fs` records 65535.
`ext::group_nr` gives `min(group, 65535)`; the table test
`a_superblock_copy_past_group_65535_records_65535` holds it. Only a disk
over 8 TiB has such a group. podvm takes `pod_guest::ext4` at the next tag
of podcrates and removes its copy.
`e2fsck_finds_no_fault_in_the_disk` relies on `e2fsck -f -n` only, which
exits 0 where only the free count of the superblock is wrong (e2fsprogs
1.47.0, the note of PodUtils/podcrates#273); the test of `pod_guest::ext4`
checks each count against the bitmaps, and the take of the next tag brings
it (COORD-263, #687).

Amended (2026-12-03). podvm takes `pod_guest::ext4` of podcrates
`v0.88.0` and removes `disk/ext.rs` (#680; commit `58a21c2c`).
`disk::make` calls `ext4::write_empty` with `Names::random("podvm-disk")`.
A size that is not a whole number of 4096-byte blocks gives a disk of the
whole blocks (`disk::whole`): the rest held no block before either.
`pod_guest::ext4::Layout::of` refuses a size under 64 MiB, and the parser
refuses it before (`STORAGE_SIZE`). The tests of the layout, of the
superblock copies, of `group_nr` and `e2fsck_finds_no_fault_in_the_disk`
are now tests of `pod_guest::ext4`, which also check each count against
the bitmaps (COORD-263, #687). The tests of the flag
(`the_size_of_a_disk_holds_or_refuses_by_name`), of `make`
(`the_disk_is_a_sparse_file_of_the_size`) and of the init stay. A test of
both writers, before the removal, gave the same bytes for empty disks of
1 and of 9 groups.


# T-1993: On the incus tier, the init of the image (systemd) runs as PID 1

**Source:** PodUtils/podrunner#313 (COORD-103 of podrunner), ask 1; the owner's ruling "GitHub-hosted parity" (2026-11-19)
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

podvm is PID 1 of an incus instance (`raw.lxc lxc.init.cmd = /.podvm/podvm guest-hold`). A job of githome or cfb that runs `systemctl start postgresql.service`, `mysql.service` or `docker.service` finds no systemd.

## Premise

An unprivileged incus instance boots systemd as PID 1 (the images of incus do so); podvm talks to incusd on its socket and runs commands by the exec API.

## Approach

`run -d --podvm-tier=incus --podvm-init=image`: no `lxc.init.cmd`, so the init of the image (`/sbin/init`) is PID 1; podvm starts the relay of `--podvm-channel` by the exec API as its own process; it waits for `systemctl is-system-running --wait` to give `running` or `degraded` within a bound, else it ends the run with 125 and the state; it runs the command by the exec API as the user and the environment of today; `wait` gives its exit code; the instance stops when the command ends.

## Decision

-

## Prove

Experiment 434 (incus 6.0.0, route A), a new clause: `run -d --podvm-tier=incus --podvm-init=image` of an image with systemd; `podvm exec UNIT systemctl is-system-running` prints `running` or `degraded`; `systemctl start` of a unit of the image works; the instance stops; `inspect --format '{{.ExitCode}}'` gives the exit code of the command (the incus tier serves no `wait`, T-1722).

## Done

**Done (2026-11-19).** `--podvm-init=image|podvm` (`run/parse/opts.rs`; it needs `--podvm-tier=incus` with `run -d` or `create`, else 125), `incus/systemd.rs` (`boot_then_run`: the wait for `systemctl is-system-running --wait` in `BOOT_BOUND`, 180 s, then `guest-hold --run --detach` by the exec API), no `lxc.init.cmd` in `incus/verbs.rs::detached` with the flag, and `guest-hold --detach` (a child in a session of its own; SIGRTMIN+4 to PID 1 when the command ends). The unit test `the_state_of_systemd_gives_the_step` passes. Two faults of clause 19 are fixed: (1) ubi-init has files of mode 0000, and the unified tarball now reads each with the owner's bits and keeps the image's mode (`incus/image.rs`; the test `the_tarball_reads_a_file_and_a_directory_of_mode_0000` fails as uid 1000 without the fix); (2) systemctl gave no state and "Failed to connect to bus" before PID 1 opened its bus, so podvm now asks again each second within the bound, and the error of the bound names PID 1. Proof: experiment 434 on `7b565c0` (incus 6.0.0, route A) gives "THE INCUS TIER RUNS"; clause 19 with `registry.access.redhat.com/ubi9/ubi-init`: `run -d` starts `sd434`, the log of the command gives `state running pid1 systemd unit started` (`systemctl start systemd-tmpfiles-clean.service`), `exec` gives `running`, the instance stops when the command ends, `inspect` gives the exit code 7, and the flag off the incus tier refuses by name (125). `experiments/results/incus-tier.txt` has the run.

# T-1994: On the machine tier, a root on a disk for each image and the init of the image

**Source:** PodUtils/podrunner#313 (COORD-103 of podrunner), ask 2; PodUtils/podrunner#316 (COORD-106), ask 2; the owner's ruling "GitHub-hosted parity" (2026-11-19)
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** L
**Status:** done

## Problem

The root of a guest is an initramfs that must fit twice in the guest memory, and podvm's init runs the command. The GitHub-hosted image is about 55 GB (a "hosted-core" subset a few GiB), and its scripts need systemd.

## Premise

-

## Approach

In three steps, each released alone: (1) a root on a disk image made once for each image digest, with a copy-on-write overlay for each guest; (2) a switch to the init of the image (systemd), with a guest kernel that systemd accepts; (3) the exit status of the payload back to the host, by a unit of the image that ends the guest (`SuccessAction=exit-force`) and the status through the serial port or a file of the work mount. A choice boots the kernel and the initrd of the image (`/boot/vmlinuz-KVER`, `/boot/initrd.img-KVER`, `root=LABEL=cloudimg-rootfs`) beside the Alpine kernel, with the 9p and vsock modules from `/usr/lib/modules` of the image, and passes nested KVM where the host has it (PodUtils/podrunner#316 ask 2). Since T-2002, `run --podvm-tier=machine --podvm-init=image` boots the init of the image as PID 1 of a PID namespace of the guest, with the root in the initramfs and podvm's init as PID 1 of the guest; this entry keeps the root on a disk and the init of the image as PID 1 of the guest itself.

## Decision

Experiment 477 (2026-11-25, uid 1000) built SquashFS from a tar stream
with late directory entries. `sqfstar` 4.6.1 kept numeric ownership,
modes, links, the user xattr and `security.capability`. It warned and
omitted a valid `system.posix_acl_access` record and returned 0 even
with `-exit-on-error`. A full-fidelity disk builder must keep this ACL
or refuse the image. A run with a requested disk size must refuse when
the capped path is unavailable. The cached disk, overlay and guest boot
proof are still open.

Experiment 478 used `mkfs.erofs` 1.8.6 in full tar mode. A pipe supplied
the same fixture. The read-only image kept the ACL, both other xattrs,
late parent metadata, numeric IDs, the setuid mode, the hard link and
the symlink. The reader checked the exact attribute bytes offline.
Guest kernel support and disk use on a large image need a proof.
The shared static writer pin is requested in #668 (COORD-251). The
verified Alpine 3.22.6 amd64 and arm64 kernel configs for
`6.12.110-0-virt` disable EROFS. Each pinned modloop has virtio block,
ext4 with ACL and security xattrs, and overlay modules. An EROFS guest
proof needs a kernel pin with EROFS. An ext4 proof can use the current
pins after the guest loads the required modules before switching root.
The amd64 TCG probe mounted a virtio ext4 disk with the pinned modules.
The ext4 `modules.dep` closure alone gave `Cannot load crc32c driver`.
Load the pinned `crc32c_generic.ko` as well. The probe proved mount,
copy-up and bounded writes through a separate overlay. A root switch
still needs a proof.
Experiment 481 (2026-11-26, T-1968) proved a root switch on the pinned
amd64 kernel under TCG. `podvm guest-disk` moved `/dev`, `/proc` and `/sys`
into an overlay with the initramfs as the lower layer and a virtio ext4
upper layer, moved the overlay onto `/`, and changed the root. The image's
`/bin/sh` then ran the rest of the init. The cached disk image of each
digest, the init of the image as PID 1 and the exit status are still open.

Decision (2026-11-26, step 1): the root disk is ext4, and podvm writes it.
The pinned amd64 kernel has ext4 and overlay, and T-1968 loads them
already. ext4 keeps POSIX ACLs, so no image is refused for an ACL, as
SquashFS would need (experiment 477). The pinned kernels have no EROFS
(experiment 478). The podcrates `v0.85.0` search (`codegraph.py similar`
for an ext4, SquashFS or file system writer) found only readers
(`pod_guest::squashfs`) and `pod-guest::fat16`. podvm extends its own
empty ext4 writer of T-1968, which COORD-260 (#680) offers to podcrates.
The root disk is the default of an x86_64 guest with the pinned kernel,
because experiment 482 proves it and the old root stays one variable
away: `PODVM_MACHINE_ROOT=initramfs` selects the root in the initramfs.
The default keeps the initramfs for `--podvm-engine`, because the
overlay2 driver of an engine refuses a directory on overlayfs. The saved
state of T-2008 keeps its root in the initramfs: its guest holds the base
archive, and a run that cannot use a state boots on the root disk.

Decision (2026-11-26, steps 2 and 3): the saved state of T-2008 keeps its
priority. A run of `--podvm-init=image` on the machine tier takes the
saved state where the state serves it (`PODVM_MACHINE_STATE` is not 0,
and `state::refusal` gives no reason), with its root in the initramfs and
the PID namespace of T-2002, as in 0.2.0-beta.41. The reason: call C27
makes the save and the load the default, the owner's question Q10 on it
is open, and the state with channels and process limits (T-2094) is
podvm's answer to PodUtils/podrunner#355 in 0.2.0-beta.41. Each run that
the state does not serve, on the root disk where `/sbin/init` of the
image resolves to systemd, boots systemd as PID 1 of the guest itself; so
does a run whose state falls back to a boot. Since the saved state is on
the root disk (Decision of 2026-11-26 in T-2008), the state route also
has systemd as PID 1 of the guest there. The PID
namespace also stays for an init that is not systemd (podvm cannot ask
such an init for its state) and for `PODVM_MACHINE_ROOT=initramfs`. The command runs in a unit of the image, `podvm-run.service`,
because then systemd owns each process of the run, as on a host. The
exit code comes back in the exit marker on the serial line, as for each
other guest: the marker already carries the code and the count of OOM
kills, and `SuccessAction=exit-force` would give QEMU only the code of
the guest.

Decision (2026-11-27, part 2): a variable selects the kernel of the
image, not a flag (call C16: a variable needs no row of the parity
table; a flag can follow when a caller needs one): no value and `0` keep
the pinned kernel, `1` takes the one kernel of the image, and a release
takes the kernel of that release. The guest
boots that kernel with podvm's own initramfs, not with the initrd of the
image: the root of a guest is the read-only root disk under the overlay
of `guest-root`, and an initrd of a distribution (initramfs-tools, dracut,
mkinitcpio) mounts `root=` read-write itself and execs the init with no
unit of the run; an image can also have no initrd. The label
`cloudimg-rootfs` of the ask is then not needed: `guest-root` finds the
disk by its serial. The search of podcrates `v0.86.0` found the closure
of a module set only for a squashfs modloop (`pod_guest::modloop::modules`);
podvm extends its own `engine::closure` for the text of an image, and the
form from the text of `modules.dep` is an ask to podcrates (rule 2a).

## Prove

`kvm.yml`: `run --podvm-tier=machine --podvm-init=image` of an image with systemd boots from its disk image; `systemctl is-system-running` gives `running` or `degraded`; the exit code of the payload unit is the exit code of the run; a second run of the same digest reuses the disk image.

Step 1: `python3 -I experiments/482-machine-disk-root.py` as uid 1000
under TCG. Steps 2 and 3: `python3 -I experiments/483-machine-image-init.py`
as uid 1000 under TCG.
Part 2 (the kernel of the image): `python3 -I
experiments/491-machine-image-kernel.py` as uid 1000 under TCG.

## Done

**Done (2026-12-05).** `kvm.yml` run 47456327865 (`only=hosted`, on `f1a3f730`, request #769): experiment 507 passes under KVM ("THE HOSTED SLICE BOOTS ON THE MACHINE TIER"), with the notice of the root disk and the kernel on the route of a saved state (`da8bdf0f`). Run 47449363895 (`only=disk`, on `91a99fe0`) passed experiments 482, 483, 486, 487 and 491 under KVM. Each clause of the Prove holds.

**Partial (2026-11-26), step 1.** `run --podvm-tier=machine` of an
x86_64 image with the pinned kernel boots from a read-only ext4 disk of
the image. `machine/guest/disk/tree.rs` walks the extracted rootfs with
the owners and the modes of the sidecar, the hard links, the links, the
FIFOs and the devices. It takes `security.capability` (v2), `user.*` and
the POSIX ACLs of the tree, and the attributes of the sidecar that the
extraction did not set. `disk/image.rs` and `disk/inode.rs` fit a layout
with no spare block and write the extents, the linear directories, the
attributes in the inode or in a block of their own, and the ACLs in the
form of ext4. A block of zeros stays a hole, and the same tree gives the
same bytes. `disk/root.rs` keeps the disk at
`store/machine/root-DIGEST-v1.img`. One run builds it under a lock into a
name with a random part, syncs it, adds a trailer with the SHA-256 of the
file system, and renames it. A run uses the disk only where the trailer,
the size and the superblock agree and the file is the one of the `.ok`
record (device, inode, size, change time, modification time). Else the
run hashes the disk, and a disk with another hash is built again, with
one line that names it. The kernel runs `podvm guest-root` from an
initramfs of podvm and its modules only. It mounts the disk read-only
and makes the root an overlay of the initramfs (on top), the disk, and an
upper layer on a tmpfs or on the sized disk of T-1968. Then it execs the
image's `/bin/sh /podvm-init`. A failure gives the reason and exit 125.

Proof: experiment 482 as uid 1000 under TCG (QEMU 11.1.3 of the store),
nine of nine clauses PASS. The payload's code 7 passed through. The first
run built the disk, and the second run took it from the cache, with the
same inode, size, time and SHA-256; its first output came after 4.0 s
against 13.6 s. As nobody, the copy of busybox with `cap_net_raw+ep` had
CapEff `0000000000002000`, and the copy with no capability had none. The
root was `lowerdir=/:/podvm-lower,upperdir=/podvm-upper/upper`. With a
file of 220 MiB in the image, the guest had MemTotal 469 MiB, against
1475 MiB with `PODVM_MACHINE_ROOT=initramfs`, and the guest read the file
with the SHA-256 of the host. After a changed byte, the next run named
the damaged disk and built it again with the bytes of the first build.
`PODVM_MACHINE_ROOT=ram` gave 125. No emulator, run directory or partial
file stayed. The unit tests `the_root_disk_keeps_each_kind_of_file_and_each_attribute`
(debugfs and `e2fsck -f -n` of e2fsprogs as the reader),
`the_plan_refuses_what_the_disk_cannot_hold`,
`the_extents_of_each_count_of_runs`,
`the_cache_of_the_root_disk_takes_only_a_whole_disk` and
`the_root_of_the_guest_is_the_disk_where_it_can_be` pin the writer and
the cache. [Transcript](../experiments/results/machine-disk-root.txt)

**Partial (2026-11-26), steps 2 and 3.** A run of `run
--podvm-tier=machine --podvm-init=image` that the saved state does not
serve (`state::serves`), of an image whose `/sbin/init` resolves to
systemd (each link of each component in the image,
`machine/guest/pid1.rs`), boots systemd as PID 1 of the guest on the root
disk. The kernel line
gives `guest-root --init=SECS`, the bound of `PODVM_INIT_BOOT_TIMEOUT`
(180 s). After the root moves, `guest-root` writes `podvm-run.service`
(after `basic.target`, wanted by `multi-user.target`, output on
`/dev/ttyS0`) and a drop-in with `ShowStatus=no`. It masks the getty
units of the console and `systemd-firstboot.service`, writes the
deadline of the boot, forks a watchdog, and execs `/sbin/init`. The unit
runs `podvm guest-ready`, which asks `systemctl is-system-running --wait`
until `running` or `degraded`, by the deadline, and then execs the init
script of the run, with no variable of podvm's own entry. The watchdog
ends the run at the deadline where the unit did not start. Each fault
before the command gives one line on stderr and exit 125. systemd writes
terminal queries and its OSC 3008 context on the console with no
newline, so the host now takes the ready marker at the end of a line.

Proof: experiment 483 as uid 1000 under TCG, nine of nine clauses
PASS, with the Arch Linux image of experiment 473 (systemd 261.2).
Clauses 1 to 4 set `PODVM_MACHINE_STATE=0`. PID 1 was systemd and PID 2
kthreadd, the state `running`, the cgroup
`/system.slice/podvm-run.service`, and the run gave 7 (47 s with the
build of the root disk) and 0 (23 s). With a unit that fails, the state
was `degraded`, and the command ran and gave 7. With a unit that never
ends its start and `PODVM_INIT_BOOT_TIMEOUT=60`, the run gave 125 after
78 s with one line that named the bound and the state `starting`, and the
command did not run. With the default state, a run with `--storage-opt
size=256m`, which a state does not serve, took this route and gave 7.
Two runs with the default state kept the order of call C27: the first
saved a state and gave 7 in 40 s, the second started from it and gave 7
in 3 s, each with systemd in a PID namespace. The control with
`PODVM_MACHINE_ROOT=initramfs` and `PODVM_MACHINE_STATE=0` gave 7 with
systemd in a PID namespace. A bad bound gave 125 with no boot. No
emulator, run directory or partial file stayed. The unit tests of
`pid1/tests.rs` (`the_init_of_an_image_is_systemd_through_each_link`,
`the_unit_of_the_run_and_its_masks`, `the_deadline_of_the_boot_reads_back`,
`the_command_gets_no_variable_of_podvm`, `the_arguments_of_guest_root`),
`the_saved_state_takes_each_run_that_it_serves_first` and
`the_exit_marker_needs_the_nonce_of_the_run` pin the new parts.
[Transcript](../experiments/results/machine-image-init.txt)

Amended (2026-11-26). `rmi` and `image prune` now remove the machine files
of an image with its last record: `base-HEX-vN.cpio`, `root-HEX-vN.img`
with its `.ok` record and its lock, and each `state-HEX-*` file, with the
partial files of each (`images/machine_files.rs`). A group of files that
has a lock goes under the lock, taken with no wait. Where a run holds the
lock, the group stays and a line names it. A second name of the image, and
a container that references it, keep the record, so they keep the files.
`image prune` also removes the files of a digest that no record and no
container names (what an older podvm left). `system df` counts the bytes
in a new line "Machine files", in the line of the files that no image
names, and in "Reclaimable". podvm has no `system prune` verb; `image
prune` is the verb that reclaims. The table-driven tests
`the_machine_files_go_with_the_last_name_of_an_image_and_only_then`,
`machine_files_that_no_record_names_are_orphans` and
`only_a_name_with_a_sha256_digest_is_an_image_file` pin the rules. A
guest that runs holds the hold of its image, so the record of the image
stays; podvm does not scan for an open file of a guest. Not measured: a
removal during a build or a save under KVM.

Amended (2026-11-26). Gate 45812348716 on `930bc0e` failed in the test
`the_root_disk_keeps_each_kind_of_file_and_each_attribute` as the user of
the runner: `image::write` opened a file of mode 0000 in a directory of
mode 0000 after the walk had given each mode back, and the open gave
`Permission denied`. `image::open_own` gives each directory above the file
that its owner cannot search the owner's search bit for the open only,
and gives each mode back after it. The whole unit test binary (647 tests)
passes as uid 1000 and as root.

**Partial (2026-11-26), the saved state on the root disk.** The default
`run --podvm-tier=machine --podvm-init=image` of an image whose init is
systemd saves and loads its state on the root disk, with systemd as PID 1
of the guest; T-2008 has the parts. Experiment 486 as uid 1000 under TCG,
seven of seven clauses PASS: the first run saved a state of 175 MiB in
0.9 s and gave 7 in 48 s with PID 2 kthreadd; the second started from it
and gave its first output after 1.6 s, with the boot id of the save; the
channel and the process limit of three runs (one save, two loads) held;
another digest saved a state of its own; after a changed byte the disk
was built again with the same SHA-256 and the state loaded; and
`PODVM_MACHINE_ROOT=initramfs` saved a state of 1274 MiB with systemd in
a PID namespace. Experiment 483 clause 6 now expects systemd as PID 1 in
the saved and the loaded guest, and passed nine of nine clauses again.
[Transcript](../experiments/results/machine-disk-state.txt)

**Partial (2026-11-26), the lifecycle with systemd as PID 1.** `run -d
--podvm-tier=machine --podvm-init=image` now holds (`run/parse/opts.rs`
refused it): the keeper boots systemd as PID 1 of the guest, and `ps`,
`logs`, `exec` (`-e`, `-w`), `stop`, `inspect` and `rm` serve it. `create`
of the machine tier with the init stays a refusal by name, and `exec -t`
of a guest stays the refusal of T-2043. Two faults are fixed. (1) `stop`
of a guest of `run -d` ended the emulator by QMP `quit` with no signal to
the command and no exit code in the record; it now gives the keeper
SIGTERM, which the keeper forwards to the command (T-2041), waits 10 s,
and the exit code of the command ends the record; a command that runs on
is killed with its guest, and the record says exit code 137
(`windows/machine/life.rs::sigterm_keeper`). Where no keeper runs, no
SIGTERM goes out, and the record says "with no keeper", not "after 10 s
of SIGTERM" (`windows/machine.rs::stop_record`). (2) With systemd as PID 1 no
signal reached the command, in `run -d` and in a foreground run: the
unit of the run has no stdin, so the reader of signals in the guest read
an empty input, and the host did not see its ready marker after the
queries of systemd on the console. `guest-ready` now gives the init
script `/dev/ttyS0` as stdin (`pid1::console_in`), and the host takes the
marker at the end of a line (`signals::Forward::line`). The unit tests
`where_the_init_of_the_image_holds`,
`stop_gives_the_keeper_sigterm_and_waits_for_its_end` and
`each_forwarded_signal_reaches_the_guest_and_nothing_else_does` pin the
classes. Experiment 487 as uid 1000 under TCG, on the tree merged with
`main` at `cd3a664`, eleven of eleven clauses PASS: `run -d` gave an id and Up; `logs` gave the first output; `exec`
gave PID 1 systemd and PID 2 kthreadd, `running` and exit 3; `-e` and
`-w` held; `exec -t` gave 125 by name; `stop` gave the command SIGTERM in
0.9 s, its trap ran, and `ps`, `inspect` and `logs` gave exit code 5 and
its line; `rm` removed it; a foreground `run -t` had `/dev/hvc0` and
gave 6; a foreground run that got SIGTERM gave the trap's 5; `create`
gave 125; nothing stayed.
[Transcript](../experiments/results/machine-init-lifecycle.txt)
A check by hand on the same binary, as uid 1000 under TCG, ran two
guests of `run -d` with podvm's init: `stop` of a command with a trap of
SIGTERM took 1 s and gave Exited (7) and the trap's line, and `stop` of a
command that ignores SIGTERM took 11 s and gave Exited (137); no
emulator stayed.

**Partial (2026-11-27), part 2: the kernel of the image.** With
`PODVM_MACHINE_IMAGE_KERNEL=1` (the one kernel of the image) or
`=RELEASE`, a run of the machine tier boots the kernel of its image on
the root disk of step 1, with systemd as PID 1 where `--podvm-init=image`
asks for it (steps 2 and 3). `machine/guest/kernel_image.rs` finds each
`/boot/vmlinuz-RELEASE` and `/usr/lib/modules/RELEASE/vmlinuz` of the
image through its links, checks the bzImage magic, and reads
`modules.dep`, `modules.builtin` and the config of the release
(`/boot/config-RELEASE` or `/lib/modules/RELEASE/config`). The run takes
the drivers of its parts: virtio_pci, virtio_blk, ext4 and overlay (and
crc32c_generic where it is a module) for each run, virtio_net where the
guest has a NIC, 9pnet_virtio and 9p for a `-v`, and virtio_console for
`-t`, `run -d`, `--podvm-channel` and `--podvm-sealed`; each module comes
with the modules that `modules.dep` names for it (`engine::closure`, which
now takes the compressed suffixes). The serial console (8250), `DEVTMPFS`
and `BLK_DEV_INITRD` must be built in. A driver that is in neither list
and not `=y` in the config is a refusal before the boot, with exit 125
and one line that names each missing driver, what needs it and its config
symbol. podvm reads each module on the host within 64 MiB and
decompresses `.ko.gz`, `.ko.xz` and `.ko.zst`, so the kernel needs no
decompressor. The initramfs of the run holds podvm, the modules and the
file `/podvm/modules/image-kernel`; `guest-root` loads each module, and
`guest-net` and `guest-9p` then load no module of the pin. A module that
the kernel does not take is the one line of `guest-root` and exit 125.
The saved state does not serve the route (`state::refusal`), so each run
boots. `PODVM_MACHINE_KERNEL`, `PODVM_MACHINE_ROOT=initramfs`,
`--podvm-engine` and an arm64 guest are refusals by name.

Proof: experiment 491 as uid 1000 under TCG, eight of eight clauses
PASS. The fixture is the Arch Linux image of experiment 483 with one more
layer: the kernel package of Debian 13 `6.12.117+deb13-amd64` (4,230
modules as `.ko.xz`, 9p as modules) or `6.12.117+deb13-cloud-amd64`
(`# CONFIG_NET_9P is not set`), with a `modules.dep` of depmod's form.
(1) With the default state, `--podvm-init=image` and a 9p volume: exit 7
in 28.8 s with the build of the root disk, `uname -r`
`6.12.117+deb13-amd64`, PID 1 systemd and PID 2 kthreadd, `running`, the
host's file read in the guest and the guest's file on the host,
`/proc/modules` with 9p, 9pnet, 9pnet_virtio, netfs, ext4, jbd2, mbcache,
crc16, crc32c_generic, overlay and virtio_blk, and no saved state.
(2) podvm's init with the NIC and `--storage-opt size=256m`: exit 3,
10.0.2.15 on the NIC and a root of 258,016 KiB. (3) `run -d` with the
init: `exec` gave the release, PID 1 systemd and 4; `stop` and `rm` gave
0. (4) The cloud kernel by its release: exit 0 and its `uname -r`.
(5) The cloud kernel with `-v`: exit 125 with no boot and one line that
names 9pnet_virtio and 9p with `CONFIG_9P_FS is not set`. (6) No kernel,
an unknown release, both variables and `PODVM_MACHINE_ROOT=initramfs`:
125 by name. (7) With no variable the same image booted the pinned
`6.12.110-0-virt`. (8) No emulator, run directory or partial file
stayed. The table-driven unit tests
`the_choice_of_a_kernel_of_the_image_holds_or_refuses_by_name`,
`each_driver_is_a_module_built_in_or_named_missing`,
`the_kernel_of_an_image_is_found_through_its_links` and
`a_module_of_an_image_is_read_plain_or_decompressed_within_its_bound` pin
the choice, the closure, the refusals, the layouts and the bounds.
[Transcript](../experiments/results/machine-image-kernel.txt)

**Partial (2026-12-04), the hosted snapshot with its kernel.**
Experiment 507 (`experiments/507-machine-hosted-slice.sh`) boots the core
slice of podrunner's hosted snapshot (`sha256:d00306d8...`, ubuntu24
`20261116.376.1`; the layers base, boot, usr-share, usr-lib, usr-lib-arch
and snapd: a tree of 7.7 GB) with `PODVM_MACHINE_IMAGE_KERNEL=1
--podvm-init=image --podvm-net none --podvm-mem 4g --podvm-cpus 4`.
As uid 1000 under TCG on `2bfe7881`, PASS: the first run built a root
disk of 8.2 GB and gave the code 7 of the command in 129 s; the second
took the disk from the cache and gave 7 in 101 s. In each, `uname -r` was
`7.0.0-1017-azure` (the kernel of the image: virtio, ext4 and the serial
console built in, overlay and 9p as `.ko.zst`), PID 1 systemd and PID 2
kthreadd, and the state `degraded` with two failed units:
`systemd-remount-fs.service` (the fstab names `LABEL=cloudimg-rootfs`,
as in podrunner's incus boot) and `chrony.service` (no network). The
modules of the image are on the root disk, so the guest loads each
module itself: `modprobe vmw_vsock_virtio_transport` loaded it and
`vsock` (ask 2 of PodUtils/podrunner#316; no route of podvm uses vsock).
Under TCG, `-cpu max` has SVM: `kvm_amd` loaded and KVM_CREATE_VM on
`/dev/kvm` of the guest gave a VM (API 12); this is not nested KVM of a
host. The capabilities of the image held (T-1999).
[Transcript](../experiments/results/machine-hosted-slice.txt)
The job `hosted` of `kvm.yml` runs experiment 507 under KVM, where
clause 3 asks the guest for a VM of its own (nested KVM, `-cpu host`).

Under KVM (the job `hosted` of `kvm.yml`, run 47304877181 on `0af6d0f4`),
PASS: "a guest under KVM (hardware virtualization; grade hardware_vm)";
the first run built the root disk and gave 7 in 140 s, the second took it
from the cache and gave 7 in 92 s; PID 1 systemd and PID 2 kthreadd, the
same failed `systemd-remount-fs.service`; clause 3, nested KVM with `-cpu
host`: KVM_CREATE_VM in the guest gave a VM (`NESTED=yes api 12`).

**Partial (2026-12-04), the routes under KVM, `exec -t`, and arm64.**
(1) Experiments 482, 483, 486, 487 and 491 take `PODVM_4NN_ACCEL=kvm`
(default `tcg`): podvm then asks for KVM, and refuses a run with no KVM
rather than fall back to TCG. The new job `disk` of `kvm.yml` runs the
five under KVM as the user of the runner, each with a bound of 40 min and
a check that no emulator stays. The job `init` runs 468 and 469 under KVM
(its step of 469 makes the base archive with
`PODVM_MACHINE_ROOT=initramfs`). (2) `exec -t` and `exec -i` of a guest
hold (T-2043, amended); experiment 487 clause 5 expects them now and
passed as uid 1000 under TCG, eleven of eleven clauses. (3) The default
root of a guest is the disk also for an arm64 guest on an arm64 host
(`disk::Guest`, `root_choice`): podvm runs in a guest of the architecture
of the host only, and the podos kernel builds ext4, the virtio disk and
overlay in. An arm64 guest on an x86_64 host keeps the initramfs, and
`PODVM_MACHINE_ROOT=disk` refuses it by name. The init of the image keeps
its PID namespace on the disk of an arm64 guest: the unit of the run
writes to `ttyS0`, which a guest of `-M virt` does not have. The table
test `the_root_of_the_guest_is_the_disk_where_it_can_be` (15 cases)
pins the choice. The step "an arm64 guest on the root disk under TCG" of
`arm.yml` boots it twice under TCG on the arm64 runner (no /dev/kvm,
T-2197): the build, the cache, the overlay root, the exit code. Not run
yet: the job `disk`, the job `init` and that step of `arm.yml`.

The saved state of the kernel of the image (read 2026-12-04; not done:
it is more than a small change). `state::refusal` refuses it as "a
kernel that is not the pin". A state of it needs: (a) the group `NINE`
of `kernel_image::groups` in each guest of a state, also with no `-v`, as
the template loads the 9p modules before the save (`SLOTS` devices); an
image kernel with no 9p (`CONFIG_NET_9P` not set) saves a state with no
volume slot, or the state refuses a run with `-v`; (b) the release in
`state::Ctx`, so that the save builds its archive with
`archive::tools(.., Some(release), ..)` and the mark
`/podvm/modules/image-kernel`, and `RootLine::load` takes `Own::load` of
those groups; (c) the release and the length of the kernel file of the
image in the fingerprint (the digest of the image is in it already);
(d) `Asks::pinned_kernel` true for the kernel of the image; (e) the
proof: experiment 491 clause 1 expects a saved state (now: none) and a
second run that starts from it, as uid 1000 under TCG, then the job
`disk` of `kvm.yml`.

Remaining: the runs of the job `disk` and the job `init` of `kvm.yml`
and of the arm64 step of `arm.yml`; a saved state of the kernel of the
image (above, and the next entry of 2026-12-04).

**Partial (2026-12-04), the saved state of the kernel of the image: the
code.** Steps (a) to (d) are in the code; step (e) is not run.
(a) `kernel_image::of_run` takes the group `NINE` also for a run with no
`-v` where a state can serve the run (`groups_with`, the same order as a
run with `-v`, so both have one module list and one state). A kernel with
no 9p falls back to the groups of the run, and that run boots with no
state. `Own::nine` tells which. (b) `state::Ctx::image_kernel` holds the
release: the save builds its archive with `archive::tools(.., Some(release),
..)` and the mark `/podvm/modules/image-kernel`; `RootLine::load` is
`Own::load` through `disk::add_modules`. `state::run` boots with no state
where a kernel of the image has no root disk (only `guest-root` loads its
modules). (c) The fingerprint has the line `kernel-of` ("the pin" or "the
image, release R") beside the path and the length of the kernel file.
The table test `the_release_of_the_kernel_of_the_image_changes_the_state`
(`state/tests_kernel.rs`) pins it: four kernels, four texts and four
state files. (d) `guest.rs` sets the `pinned_kernel` of the state where
`Own::nine`, systemd as PID 1 and the root disk hold; the refusal of a
state names a kernel of the image with no 9p or no systemd as PID 1.
Experiment 491 clause 1 now expects the save, a second run from the state
and a third run with no volume from the same state. Remaining: (e) run
experiment 491 as uid 1000 under TCG, then the job `disk` of `kvm.yml`.

**Partial (2026-12-04), step (e) under TCG.** The binary of the merge of
`main` into this work (podvm SHA-256 `af00f167…`) ran as uid 1000 under
TCG on a cloud host with no /dev/kvm (QEMU 8.2.2 of the distribution).
`python3 -I experiments/491-machine-image-kernel.py` exited 0, eight of
eight clauses, in 3 min 12 s. Clause 1: the first run with the kernel of
the image `6.12.117+deb13-amd64` and a 9p volume exited 7 in 40.4 s and
saved a state of 188 MiB; the second run started from that state and
exited 7 in 2.5 s with the same release, systemd as PID 1, kthreadd as
PID 2, `running`, the volume in both directions and the modules
`virtio_blk`, `ext4`, `overlay` and `9p`; the third run, with no volume,
started from the same state and exited 5 in 1.7 s. Clauses 2 to 8 gave
the results of the entry before this change. `python3 -I
experiments/486-machine-disk-state.py` (the state of the pinned kernel,
whose fingerprint has the new line `kernel-of`) exited 0, seven of seven
clauses, in 3 min 35 s. No emulator stayed after either run. The lane
found no defect. Remaining: the jobs `disk` and `init` of `kvm.yml`, and
the arm64 step of `arm.yml`.

Amended (2026-12-03): the shared code. podvm takes `pod-guest` of
podcrates `v0.88.0` for the writer of the root disk and for the closure
of the modules, and removes its copies (#680, #705 ask 1, #697).
(1) The root disk (commit `58a21c2c`): `disk/tree.rs`, `image.rs` and
`inode.rs` go; `root.rs` writes with `pod_guest::ext4::image`.
`disk::walk` gives `ext4::tree::Tree::walk` the sidecar as the incus tier
of podvm reads it (`ext4::tree::Meant` from `incus::image::intended` and
`incus::xattrs::unset_of`: a row that does not parse is passed over).
Before the removal, a test walked a tree with each kind of file, a hard
link, a directory of mode 0000, attributes on the tree and in the
sidecar, and 300 names, with both writers: the nodes were equal and the
disks had the same bytes, so `root::FORMAT` stays 1. The tests of the
disk, of the refusals of the plan and of the extents are tests of
`pod_guest::ext4` (`tests_image.rs`); the new glue test
`the_walk_takes_the_owners_and_the_attributes_of_the_sidecar` and the
tests of the cache and of the choice of the root stay.
(2) The modules of the kernel of the image (commit `5c0a797a`):
`kernel_image::Drivers` reads the texts of the release with
`pod_guest::modloop::Tree` and plans with `Tree::closure`;
`engine::closure` of the pinned modloop takes `modloop::closure`;
`read_module` is `modloop::read_module`. podvm keeps its groups, the
words of a missing driver, the check of the console (`Drivers::base`)
and the check of a plain module name. Two changes of behaviour: the
modules load in the order of modprobe (the last dependency of a line of
`modules.dep` first; each order loads each module after its
dependencies), and a `modules.dep` with a line that does not parse (no
colon, a second line of one module, a path with `..`) is refused by its
line, also where the run needs no module of that line.
`a_module_of_an_image_is_read_plain_or_decompressed_within_its_bound`
and its fixture go: `modloop/tests_tree.rs` of pod-guest has each suffix,
both ceilings and a damaged stream. podvm's own squashfs reader of the
pinned modloop stays (T-1955).

**Partial (2026-12-04), the hosted proof.** `kvm.yml` run 47392222352 (each job, on `bd401725`, request #759): the job `disk` passes experiments 482, 483, 486, 487 and 491 under KVM (491: the saved state of the kernel of the image); the job `init` passes experiment 468 (the routes `machine`, `machine-save` and `machine-load`); `arm.yml` run 47392229407 passes the step "an arm64 guest on the root disk under TCG". The job `hosted` fails experiment 507 clauses 1 and 2: the runs exit 7 with systemd, but no notice names the root disk ("root disk built now", "root disk from the cache"). Since the merge of `wip/machine-state` a run with `PODVM_MACHINE_IMAGE_KERNEL=1` saves and loads a state of the guest, and the notices of that route do not name the source of the root. Remaining: the notice of the root disk on the route of a saved state (or experiment 507 adapted to that route, with the reason), then the job `hosted` of `kvm.yml`.

**Partial (2026-12-04), the notice of the root on the state routes.** Cause: `machine/guest.rs` made the notice of the tier (`line::notice_of` with `disk::root::source`) after the route of a saved state (`state::run`). A run that saved or loaded a state ended there with `Outcome::Done`, so `--verbose` gave only the notices of the state, and the run report had no `vm` facts. Fix: `guest.rs` makes the notice and calls `note_vm` before the state route, in a `line::Notice` that prints its line once: `state::run` says it before the drive of the save or the load, and the boot with no state says it where no state route said it before (also after a fall back). The words come from `line::source_of`. The table test `each_route_says_the_root_and_the_kernel_once` (`line.rs`) holds the routes (no state, save, load, a state route then a boot, a refused state) against a root disk built now and from the cache: one line, with the root, systemd as PID 1 and the kernel of the image. Experiment 491 clause 1 now also asks for one notice that names the kernel of the image on the save and on the load. Local evidence (TCG, uid 1000, `work/state-notice`): experiment 491 exits 0, 8 of 8 clauses; the save run gives "root disk built now, systemd of the image as PID 1 of the guest (T-1994), the kernel 6.12.117+deb13-amd64 of the image", and each load run "root disk from the cache, ..." with the same kernel, one line each; no emulator stays. Experiment 507 needs no change. Remaining: the job `hosted` of `kvm.yml` (experiment 507).

**Partial (2026-12-05), the disk proof.** `kvm.yml` run 47449363895 (`only=disk`, on `91a99fe0`, request #765) passes experiments 482, 483, 486, 487 and 491 under KVM, with the stricter clause 1 of experiment 491 (the notice of the root and the kernel on the routes of a saved state, `da8bdf0f`). The job `hosted` (experiment 507) of the same request was cancelled before it started; request #769 runs it.

# T-1996: On the incus tier, an instance of the hosted snapshot has 231,072 ids, `/dev/fuse` and a machine-id of its own

**Source:** PodUtils/podrunner#316 (COORD-106 of podrunner, the owner's ruling "The hosted snapshot" of podrunner)
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

The snapshot of a GitHub-hosted runner gives the user `runner` the subordinate ids `165536:65536`, so rootless podman needs ids up to 231071; `fuse-overlayfs` and `sshfs` need `/dev/fuse`; the snapshot ships `/etc/machine-id` empty. An instance of the incus tier has the default id map of incusd (65,536 ids), no `/dev/fuse`, and the machine-id of the image.

## Premise

incus sizes the id map of an unprivileged instance with `security.idmap.size` (and `security.idmap.isolated`) from the range that incusd has; a `unix-char` device `/dev/fuse` is allowed in an unprivileged instance; systemd writes a new machine-id at boot where the file is empty. `--podvm-engine` gives `security.nesting` and the intercepts (T-1966).

## Approach

With `--podvm-init=image` on the incus tier: `security.idmap.size` of at least 231,072 (refused by name with 125 where incusd has a smaller range), a `unix-char` device `/dev/fuse`, and an empty `/etc/machine-id` in the root of the instance, so that systemd writes a new one at each instance. `--podvm-engine` stays the choice of nesting.

## Decision

-

## Prove

Experiment 434, a new clause with `--podvm-init=image --podvm-engine` of an image with systemd, podman and fuse-overlayfs: `cat /proc/self/uid_map` in the instance gives a range of at least 231,072; as a user with the subordinate ids `165536:65536`, `podman run --rm` of a small image passes; `fuse-overlayfs` mounts; two instances of the same image have two machine-ids.

## Done

**Done (2026-12-04).** The last clause, rootless `podman run` and a
`fuse-overlayfs` mount as a user with `165536:65536`, is measured in the
hosted snapshot itself by podrunner (PodUtils/podrunner@T-674, done):
`hosted-boot.yml` run 45623615056, job 139237931039 (podrunner
`52f6e789`, podvm `0.2.0-beta.40`, the core slice of the snapshot
`sha256:baa8431a...`). The instance had `--podvm-tier=incus
--podvm-init=image --podvm-engine --podvm-net none`. Experiment 476 of
podvm (`0b87fa92`, SHA-256 `6505a840...`) ran as `runner`: Podman loaded
an OCI archive offline, mapped `runner` and the 65,536 subordinate ids,
and ran the image; `fuse-overlayfs` mounted, and a write through it went
to the upper layer. podvm reported `Stopped 0`, the probe exited 0, and
the transcript ends with "PASS: runner used rootless Podman offline and
read and wrote through fuse-overlayfs". With clause 20 of experiment 434
(231,072 ids, `/dev/fuse`, two machine-ids), each clause of the Prove
holds. systemd reported `degraded` with `systemd-remount-fs.service`
failed: the fstab of the snapshot names `LABEL=cloudimg-rootfs`, which an
instance does not have (podrunner allows this unit). Not run again on the
cloud host: the import of the slice (a tree of 7.7 GB) into incusd needs
about 18 GB (2.38 times the tree, T-1997) beside the store, more than the
free disk.

Partial (2026-11-19): with `--podvm-init=image` the instance takes `security.idmap.isolated` and `security.idmap.size` 231072 (`incus::run::snapshot_keys`), the device `podvm-fuse` (`unix-char` `/dev/fuse`), and an empty `/etc/machine-id` before its start (`incus::verbs::detached`). The unit test `the_init_of_the_image_gets_the_ids_and_the_fuse_of_the_snapshot` passes. Experiment 434 on `6a0c609` gives "THE INCUS TIER RUNS"; clause 20 with ubi-init: two instances map 231072 ids each, open `/dev/fuse`, and have the machine-ids `8c6d1642...` and `87bf538c...`. Where incusd has fewer free ids, the error of incusd names what the flag needs and `/etc/subuid`; a host with no `/dev/fuse` starts the instance with no device. Remaining: rootless `podman run` and a `fuse-overlayfs` mount of a user with `165536:65536`, which ubi-init does not carry: podrunner's snapshot measures them.

On 2026-11-25, hosted boot run 45276447058 confirmed systemd and a
machine ID. The full hosted run 45521078992 confirmed `/dev/fuse`.
Experiment 476 checks the nested UID and GID maps, runs one local OCI
image offline with Podman as `runner`, and checks copy-up in an actual
FUSE overlay. Shell syntax, map checks and refusal checks passed locally.
The experiment still needs a run inside the hosted snapshot (#599).

# T-1997: On the incus tier, the import of a large image keeps no third copy

**Source:** PodUtils/podrunner#316 (COORD-106 of podrunner, the owner's ruling "The hosted snapshot" of podrunner)
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

An image of 55 to 60 GB (the hosted snapshot) is held four times on the incus tier: the layers in the store, the extracted tree, the unified tarball, and the pool of incusd.

## Premise

incusd imports a unified tarball by a stream of the API, and the store keeps the layers by digest. podvm can write the tarball into the stream from the extracted tree, or from the layers, with no file between.

## Approach

Stream the unified tarball into the import of incusd (`POST /1.0/images` with the body as a stream), from the extracted tree; no tarball file. Measure the peak disk use of the import against the size of the image, and remove the extracted tree after the import where the store can make it again.

## Decision

-

## Prove

`sh experiments/434-incus-tier.sh`, clause 21: the first run of an image of about 850 MB of tree on the incus tier; the disk use of the store and of incusd grows by at most 2.6 times the tree (incusd's image and its volume, with no tarball file in the store, which would give about 3.4), no file stays in `store/incus`, and the image runs.

## Done

**Done (2026-11-19).** `incus::run::ensure_image` writes the unified tarball into a pipe in a thread (`image::unified_tarball_to`), and the import of incusd reads it in chunks: no tarball file lies in the store. The incus unit tests pass, among them the run against a stand-in of incusd. Experiment 434 on `18e5738` (incus 6.0.0) gives "THE INCUS TIER RUNS"; clause 21 with `mirror.gcr.io/library/golang:1.24-bookworm` (a tree of 850,228,783 bytes): the first run on the incus tier grows the disk use of the store and of incusd by 2,019,332,672 bytes (2.38 times the tree: incusd's image, its volume and its files), and no file stays in `store/incus`; a tarball file in the store would add the tree once more (about 3.4 times).

# T-1998: On the incus tier, an OCI image with a kernel runs as a virtual machine

**Source:** PodUtils/podrunner#316 (COORD-106 of podrunner, the owner's ruling "The hosted snapshot" of podrunner)
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** L
**Status:** done

## Problem

incus runs an OCI image only as a container (lxc/incus#1360). The hosted snapshot has its kernel and initrd in `/boot`, and podrunner's checks of the snapshot need `losetup -f` and a kernel of the image, which a container does not give.

## Premise

incusd runs a VM image (a qcow2 root with a GPT and an ESP, or a direct boot of a kernel) where `/dev/kvm` exists. The snapshot has `/boot/vmlinuz-KVER`, `/boot/initrd.img-KVER`, `/boot/efi`, and the root label `cloudimg-rootfs`.

## Approach

`--podvm-tier=incus --podvm-vm`: turn the image into a VM image of incus once for each digest (a qcow2 root with the label of the image, the ESP from `/boot/efi`, else a direct boot of the kernel and the initrd of the image), import it, and run it with `--podvm-init=image` as T-1993 runs a container. Refuse by name with 125 where incusd has no VM support.

## Decision

Decision (2026-11-27, T-1994 part 2): the direct boot of this mode takes
the kernel of the image from `machine/guest/kernel_image.rs` (the search
of `/boot/vmlinuz-RELEASE` and `/usr/lib/modules/RELEASE/vmlinuz` through
the links of the image, the choice by `PODVM_MACHINE_IMAGE_KERNEL`, the
bzImage check and the refusal of a missing driver by name), so that the
two tiers have one search. The mode itself is not started.

Decision (2026-11-27, T-1998): the direct boot is `raw.qemu` `-kernel`,
`-initrd` and `-append`, which incusd 6.0 serves (it starts the VM with no
UEFI firmware), with `raw.apparmor` for the two files of the store. This
needs no ESP, no GPT and no FAT writer; the ESP of `/boot/efi` is not used.
The kernel line has `fstab=no`, because the disks of the fstab of the image
are the host's. incusd reads the files of a VM only while it runs, so the
VM stays up after its command, at most 120 s, until `wait` read the exit
code.

## Prove

```sh
cargo test -p podvm --bin podvm -- incus::vm run::tier_options
gh workflow run kvm.yml -R PodUtils/podvm --ref main -f only=incusvm
```

The job `incusvm` of `kvm.yml` runs `experiments/492-incus-vm.sh`: `run -d --podvm-tier=incus --podvm-vm --podvm-init=image` of an image with a kernel boots it; `systemctl is-system-running` gives running or degraded; `losetup -f` prints a device; the exit code of the command is the exit code of the run; a second run of the same digest reuses the VM image.

## Done

**Done (2026-12-03).** The Prove on GitHub: run 47068528727 of `kvm.yml -f only=incusvm` on `2e511b79` (incusd 6.0.0, a hosted runner with KVM): experiment 492 passes each clause (`experiments/results/incus-vm.txt`): the first `run -d` imported the image and booted it in 17 s (the boot bound of 180 s holds), `systemctl is-system-running` gave `running`, `losetup -f` gave `/dev/loop0`, `wait` gave 7 and the VM stopped after 1 s, and the second run took the image from incus and exited 0.

**Amended (2026-12-08).** `c9852897` takes `pod_guest::qcow2::{Part, Disk, write_disk}` of podcrates `v0.90.0` (COORD-296, #743) in place of podvm's own copy in `crates/podvm/src/incus/vm/qcow2.rs`. `the_root_disk_keeps_its_file_system_through_the_grow_of_incusd` passes.

Amended (2026-12-03). podvm takes `pod_guest::qcow2` and
`pod_guest::ext4` of podcrates `v0.88.0` (#705; commits `58a21c2c`,
`aeae9138`). The disk of the VM is written with `ext4::image::plan_with`
and `ext4::image::write`; the bytes are the same, so `build::FORMAT`
stays 2. `incus/vm/qcow2.rs` keeps only the disk of parts (`Part`,
`Disk`, `write_disk`): the GPT of the root disk is bytes before and after
the file of its file system, and `pod_guest::qcow2::write` takes one raw
file only. Its `Layout`, `CLUSTER` and `used_clusters` come from
pod-guest, so podvm has no `unsafe` lseek of the holes now. The test of
one raw file (holes, an L2 table past the first, `qemu-img check` and
`compare`) is a test of `pod_guest::qcow2`;
`the_disk_of_a_vm_holds_the_image_the_agent_and_room` keeps the build of
the disk, and `the_root_disk_keeps_its_file_system_through_the_grow_of_incusd`
the disk of parts. Remaining: the disk of parts in pod-guest, an ask to
podcrates.

**Partial (2026-12-03), the cause.** The cause of "LABEL=podvm-root does not exist": incusd 6.0 grows the root volume of a VM to the size of its root device, and after the grow it runs `sgdisk --move-second-header` on the volume. The disk of podvm had the ext4 file system on the whole disk with no partition table, and on such a disk sgdisk makes a new empty GPT and writes it over sectors 0 to 33: the superblock went. On a test host (Debian 13, incus 6.0.4 of apt, nested KVM), the volume of the instance had an empty GPT, zeros at byte 1024 and the backup superblock at 128 MiB, while `qemu-img convert` of the image of incusd gave a whole file system (`blkid`: `LABEL="podvm-root" TYPE="ext4"`); `sgdisk --move-second-header` on a file of `mkfs.ext4` gave the same loss. The drivers were not the cause: the kernel 6.8.0-151 of Ubuntu 24.04 has virtio_pci, virtio_scsi, sd and ext4 built in, and its initramfs (`MODULES=most`, built in a container) has udev, blkid and `60-persistent-storage.rules`. The fix: the disk is a GPT with one partition of the type "Linux file system" from 1 MiB, with the label as its name, that holds the file system (`incus/vm/gpt.rs`); sgdisk then only moves the backup header. The qcow2 writer takes the disk as parts (the head of the GPT, the file of the file system, the last cluster with the backup GPT), so no second copy of the file system is written (`qcow2::Disk`). `build::FORMAT` is 2, so an image of an earlier build is not taken. The table-driven test `the_root_disk_keeps_its_file_system_through_the_grow_of_incusd` has one rule for eight sizes of a file system (two refused): the GPT reads as a kernel reads it (the MBR, both headers and both tables with their CRC32), the partition holds each byte of the file system through qcow2, and where the host has sgdisk, the step of incusd (a grow and `sgdisk --move-second-header`) keeps the partition and its bytes; a control with no GPT loses its first bytes. The cleanup of experiment 492 lists the aliases with the column `a` (`-c n` is refused, and the image stayed). Experiment 492 on that host (2 vCPU, 2.5 GiB) with `PODVM_INIT_BOOT_TIMEOUT=1400`, because the guest boots in about 10 minutes there (its kernel reaches `/init` at 260 s): "PASS: THE INCUS VM MODE RUNS"; clause 1: the first `run -d` took 731 s, a virtual-machine, the image imported now; clause 2: `running`; clause 3: `/dev/loop0`; clause 4: `wait` gives 7, and the VM stopped 28 s after it; clause 5: the second run takes the image "from incus", and `wait` gives 0. The root is `sda1` (`EXT4-fs (sda1): mounted filesystem`). No instance, image, emulator or registry stayed. An earlier run of the experiment with the bound at 1200 s passed clauses 1 to 4, and its second boot did not end in 1200 s; its console was not read, and a run of the same cached image with its console read booted to the login in about 10 minutes. Not done here: the hosted job (`kvm.yml -f only=incusvm`), which also shows whether the default bound of 180 s holds for a VM on a hosted runner.

**Partial (2026-12-03).** The stage that took the time is found and fixed. Run 47017643920 of `kvm.yml` (`dd138c2b`): the first `run -d` printed "Pulling from podvm492" and the HTTPS fallback line, then nothing until the bound of the experiment (02:16 to 02:41 UTC). Reproduced on a host with no incus: the same `run -d --podvm-tier=incus --podvm-vm` against `registry:2` on loopback hangs, while `podvm pull` of the same image (a 300 MB layer) ends in 2.9 s. A backtrace of a build with symbols: three threads of `pod_oci::pull::fetch_parallel` wait in `Stderr::lock` to print the fallback notice (`crates/podvm-image/src/registry.rs`), and the main thread joins them while `run/acquire.rs` holds `stderr().lock()` across the pull. So each `run`, `create` and `run -d` of an image from an insecure registry over plain HTTP, on each tier, hung for ever. `acquire` now writes to the unlocked handle; `crates/podvm/tests/pull_notices.rs` runs `run --rm` and `create` against the loopback fixture of podvm-image: without the fix `run --rm` did not end in 60 s, with it both end with the notice and the digest. Run 47024889109 (`afb16f7d`) then pulled, imported and started the VM; its agent never answered in 180 s. Run 47029715614 (`10dd7534`) read the console of the guest (a short attach; incus 6.0 keeps no console log of a VM): the kernel and the initramfs of the image boot, and the initramfs stops with "Gave up waiting for root file system device ... ALERT! LABEL=podvm-root does not exist. Dropping to a shell!". Remaining: the root disk of the VM that the initramfs of the image does not find (its driver or its label), then clauses 2 to 5 of experiment 492. The fallback notice prints once per request, not once per registry (cosmetic).

Partial (2026-11-27): `--podvm-vm` is in the parser, the help and the table, and `incus/vm.rs` serves it. The image: an ext4 root disk of the tree with 8 GiB free (the writer of T-1994, `plan_with`), the label of `/` of the image's fstab, `/.podvm/podvm`, an empty `/etc/machine-id` and a udev rule and a unit that start `incus-agent` from the 9p drive `config`; written as qcow2 (`incus/vm/qcow2.rs`) and imported as a split VM image (pod-incus `ImageData::Split { vm: true }`) under `podvm-vm-HEX16-PODVM16-v1`. The kernel and the initrd come from the search of `kernel_image.rs` (`chosen`, `drivers`, `initrd_file`) and stay in the store; a second run of the digest takes the alias. The boot: `raw.qemu` with `-kernel`, `-initrd` and `-append`, `raw.apparmor` for the two files, `fstab=no`. podvm waits for systemd, pushes the command and starts `guest-hold --run --detach --linger 120`; `wait` reads the exit code of a running VM and writes `/.podvm/exit.read`, and the VM stops. Refusals with 125: an incusd with no `qemu` driver, an image with no kernel, initrd or driver, `--podvm-engine`, `--podvm-channel`, `--pids-limit`, `--storage-opt`, a CPU allowance, and `--podvm-vm` without `--podvm-tier=incus`, `--podvm-init=image` or `-d`/`create`. The unit tests `the_vm_mode_takes_or_refuses_each_ask` and `the_disk_of_a_vm_holds_the_image_the_agent_and_room` pass (the qcow2 file passes `qemu-img check` and `qemu-img compare`; the disk passes `e2fsck -fn` and mounts read-write). Remaining: the hosted proof (the job `incusvm` of `kvm.yml`, experiment 492). The first hosted run (kvm 45990289364) stopped in the script (`incus query` refuses `--project`; fixed in `a6fa765`). The second (kvm 45991827383, incusd with the drivers `qemu | lxc`) pulled the fixture, then the first `run -d` gave no line until the bound of the experiment ended it at 1500 s: the boot wait has a bound of 180 s, so the time went before the boot (the disk, the qcow2 write or the import into incusd). The experiment now runs with `--verbose` and lists the instances, the images and the free space when clause 1 fails. Next: run the job again, find the stage, and give that stage a bound of its own with one line.

# T-1999: The `security.capability` xattrs of an image stay on the incus tier and the machine tier

**Source:** PodUtils/podrunner#316 (COORD-106 of podrunner, the owner's ruling "The hosted snapshot" of podrunner)
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

Files of the hosted snapshot carry `security.capability` (`ping`, `mtr-packet`). The extract of podvm drops the PAX records `SCHILY.xattr.*`, so the sidecar, the unified tarball of the incus tier and the root of the machine tier have none, and `ping` as a user fails.

## Premise

An unprivileged incus instance keeps `security.capability` of its root (a v3 capability with the root id of the instance). The extract of podcrates (`pod-extract`) has the same gap: podrunner's COORD-107 asks podcrates for it.

## Approach

Take the xattrs from `pod-extract` when podcrates has them (a COORD issue to podcrates names the need); keep them in `.meta.jsonl`, write them as PAX records into the unified tarball, and set them in the root of the machine tier. A file system that refuses an xattr gives one line that names the file.

## Decision

-

## Prove

Experiment 434, a new clause: an image whose `/bin/ping` has `cap_net_raw+ep`; `getcap /bin/ping` in the instance prints it, and `ping -c1 127.0.0.1` as a user passes; `kvm.yml`: the same on the machine tier.

The machine tier (amended 2026-12-04): `sh experiments/507-machine-hosted-slice.sh`
as a user that is not root, under TCG or KVM (`kvm.yml -f only=hosted`),
with the core slice of the hosted snapshot.

## Done

**Done (2026-12-04).** The machine tier keeps the capabilities of the
hosted snapshot. The cause of a fault that the first run of the slice
showed: since podvm took `pod_guest::ext4` (`58a21c2c`), the walk of the
root disk kept `security.capability` of the tree as it is. A tree that
the namespace rung extracted holds v3 with the uid of the user as its
root id (1000), and the kernel of the guest takes a v3 capability only
for its own root (0). So `getcap` (which hides the root id) printed
`/usr/bin/ping cap_net_raw=ep`, `debugfs` of the disk read v3 with the
root id `e8030000`, and `ping -4 -n -e 0 -c 1 -W 1 127.0.0.1` as `runner`
gave "socket: Operation not permitted" (exit 2). Experiment 482 did not
see it: its tree was extracted with no namespace, so the value came from
the sidecar. The fix: `disk::capabilities_of_the_tree_as_v2` writes the
value of the tree as v2, as the incus tier does (`incus::xattrs::v2_of`);
a value of the sidecar stays as the image has it. `root::FORMAT` is 2 and
the build of `--podvm-vm` is 3 (`incus::vm::build::FORMAT`, the same
walk), so each disk of the old writer is built again. The table-driven
test `a_capability_of_the_tree_goes_to_the_disk_as_v2_and_one_of_the_image_stays`
pins seven values of the tree and the sidecar for a file and a hard link.
Experiment 507 as uid 1000 under TCG, on the merged tree `2bfe7881`, with
the slice `sha256:028cd3d7...` of the snapshot `sha256:d00306d8...`
(the tree held v3, root id 1000): PASS. As `runner` (1001) in the guest,
`getcap` gave `cap_net_raw=ep` for `/usr/bin/ping` and
`/usr/bin/mtr-packet`, `ping -e 0` (a raw socket) got a reply (exit 0),
and an identical copy of mode 0755 with no capability failed with
"Operation not permitted" (exit 2), in each of two runs.
[Transcript](../experiments/results/machine-hosted-slice.txt) The walk of
`pod_guest` keeps the v3 value: an ask to podcrates (rule 2a). Not run:
the same experiment under KVM (`kvm.yml -f only=hosted`); the rule does
not depend on the accelerator.

**Amended (2026-12-08).** `c9852897` takes `Tree::walk` of podcrates `v0.90.0` (COORD-306, #753), which writes a capability of the tree as v2, and deletes `disk::capabilities_of_the_tree_as_v2`. A value that is not v1, v2 or v3 of its size now stops the walk with one line that names the file. The test `a_capability_of_the_tree_goes_to_the_disk_as_v2_and_one_of_the_image_stays` reads v2 from `disk::walk` for a v3 value of root id 1000 on a tree, for a file and its hard link (on a host with `CAP_SETFCAP`), and a value of the sidecar stays byte for byte.


Partial (2026-11-19): podcrates `v0.76.0` (podcrates@T-957) is taken (`16f2395`): `pod-extract` sets each `SCHILY.xattr.*` record that the kernel lets it set, and names each other one in the sidecar row with its value. The unified tarball of the incus tier carries the attributes of the image as PAX records (`incus/xattrs.rs`): `security.capability` and `user.*` of the tree, and each attribute of the sidecar with a value; a v3 capability of the tree (the root id of the extracting user's namespace) goes as v2, so that the kernel of the instance sets its own root id. The unit test `the_sidecar_and_the_records_carry_each_attribute` passes. Experiment 434 on `1bbc6cd` gives "THE INCUS TIER RUNS" (the result is in `5d40e15`); clause 22: alpine with a layer whose `/usr/bin/capfile` carries `cap_net_raw+ep` in a PAX record; the sidecar names it (`EPERM`, the v2 value of the layer), and in the root of the instance of the incus tier the file has `security.capability` `01000003...0020...3fd64477`: `cap_net_raw` effective and permitted, v3 with the instance's own root id. Remaining: the root of the machine tier, on `kvm.yml`.

Amended (2026-11-25). Hosted boot run 45276447058 showed
`/usr/bin/ping cap_net_raw=ep` in the Incus hosted-core slice. The
machine base archive writes `newc` ownership, modes, files and links
and omits the xattrs. The machine proof needs a root path that
preserves them, such as the disk path in T-1994. Use hosted-core slice
`sha256:847604d919c0e56c3d391153b8778ebdc8c609471455b6f2e25f16c3e6795b65`.
With only guest loopback up, `getcap` must show the file capability.
As uid 1000, `ping -4 -n -e 0 -c 1 -W 1 127.0.0.1` must get a reply.
The `-e 0` check requires a raw socket. An identical `0755` copy without
the file capability must fail under the same credentials.

Amended (2026-11-26). The root disk of the machine tier (T-1994) keeps
`security.capability` of the tree and of the sidecar. In experiment 482
under TCG, as the user nobody in the guest, a copy of busybox with
`cap_net_raw+ep` in a PAX record had CapEff `0000000000002000`, and an
identical copy with no capability had none. The control with the root in
the initramfs had CapEff 0 for both, as the `newc` archive keeps no
attribute. Remaining: the hosted-core slice on `kvm.yml` with `getcap` and
`ping` as above.

Amended (2026-11-26). `incus::xattrs::on_disk` read the names of the
attributes of a file into 4096 bytes, and a file with a longer list gave
an empty list: its attributes were lost with no word. The reader now asks
the kernel for the size (`listxattr` with a NULL list), reads that size,
and tries again where the list grew (`ERANGE`). A list over 64 KiB (the
limit of the kernel), a name of the image that is not UTF-8, and each
other failure of `listxattr` or `getxattr` are an error with the path;
the build of the image or of the root disk fails with that line. A file
system with no attributes (`ENOTSUP`) gives none, and an attribute that
goes between the list and the read is skipped. A file of mode 0000 is read
again with the owner's read bit where the first read gives `EACCES`; the
incus tier and the machine tier share this path (`on_disk_readable`). On
tmpfs, a file with 60 attributes of 100-byte names gave 0 of 60 before and
gives 60 of 60 now. The table-driven test
`a_list_of_names_of_any_size_is_read_in_full_or_refused_by_name` pins it.
podcrates has no reader of the attributes of a file on disk: `pod-extract`
reads PAX records, and `pod-hostprobe` has the system call numbers only.
Ask for the next podcrates release: a reader of the attributes of a path
with these bounds, so that podvm takes it (rule 2a).

# T-2008: The machine tier boots systemd at each run: a saved state of the guest for each digest

**Source:** the owner's direction of 2026-11-19, hint 7 of the scout (the backlog of #580, TH-35 and FE-02); T-2002
**Category:** machine
**Milestone:** none
**Priority:** P3
**Effort:** L
**Status:** partial

## Problem

A run of `--podvm-init=image` on the machine tier boots the kernel and systemd each time: under TCG with one vCPU the boot of systemd is 37 s of 51 s, and with four vCPUs 12 s of 24 s (T-2002). The machine tier is the last route of an init, for a host with no user namespace.

## Premise

QEMU saves and loads the state of a guest (`savevm`, `migrate` to a file, `-incoming`), with the disks on a copy-on-write overlay. Measured by hand on the cloud host as uid 1000 (2026-11-20, QEMU of the host under TCG, the guest of `run --podvm-tier=machine --podvm-init=image` of Debian 12 with MariaDB and PostgreSQL, 3072 MiB, four vCPUs, no volume, a QMP socket by `--podvm-qemu-arg`): after the boot (the command ran 17 s after the start), `migrate` to a file took 12 s and wrote 1.55 GiB; a new QEMU with the same arguments and `-incoming` ran the guest again 1.9 s and 2.1 s after its start (the loop of the command printed its next line), against 16.3 s to the first output of a boot. The clock of the guest stays at the time of the save. Not measured: a volume (QEMU refuses a migration with a mounted 9p export), the network, and KVM.

## Approach

Boot the init of the image once for each digest and each guest shape, save the state of the guest after `systemctl is-system-running`, and start each run from that state; the command, the volumes and the environment of the run go in after the load. The root in the initramfs is part of the state, so the root on a disk (T-1994) is not needed first; it makes the state smaller. What the design must hold: (1) `guest-init` in a serve mode: after the boot it waits for one job on the serial line (the nonce of the markers, the command, the environment, the directory, the volumes, the time, 32 bytes for the kernel's random pool); (2) the 9p devices of the volumes are in the saved guest as a fixed count of slots that are not mounted, and a run with more volumes boots as before; (3) the key of a state is the digest, the memory, the vCPUs, the kernel, the QEMU version and the version of podvm, and a state under a lock; (4) each run of one state has the machine-id and the boot id of the save: the limits name it.

## Decision

Decision (2026-11-26, T-1994): on the root disk of an image whose init is
systemd, the guest of a state has systemd as PID 1 of the guest itself.
The guest that podvm boots to save a state is the guest of T-1994 step 2
with `guest-root --init=SECS --held`: its unit of the run waits until
systemd is up, loads the 9p modules, prints the marker of a held guest
and reads the job from `/dev/ttyS0`; the job runs the command in that
unit (`init::Held::Pid1`). The root disk stays out of the state and is
attached read-only at the save and at the load; the fingerprint holds the
SHA-256 of its trailer, and the line holds the disk under a fixed name.
A fault of that guest before its job gives the marker of a job that it
did not take, so the rule of a failed state holds (one line, a boot with
no state, three failures in a row hold the state for one day). The state
route keeps its priority (call C27, Q10): it takes each run that it
serves, now with systemd as PID 1 where the image has it.
`PODVM_MACHINE_ROOT=initramfs` keeps the state of the initramfs and the
PID namespace of T-2002.

Calls of the session of 2026-11-20 (a change of one belongs to the owner): (1) the save is automatic, in the first run of an image and a guest shape; `PODVM_MACHINE_STATE=0` turns it off. (2) The job of a run goes to the guest on the serial line as one frame of text with a length and a SHA-256, not on a second device: the saved guest needs no device for it. (3) A state is one file for each fingerprint, and the store keeps the two that were used last for an image. (4) The guest of a state has four 9p devices; a run with more volumes boots. (5) A failure before the command gives a boot, and three failures in a row hold the state for one day. (6) The guest stops for the save (`stop`, `migrate`, `cont`), as `pod_guest::warm::save` does, and the load waits for `running` on QMP before it gives the job.

## Prove

`sh experiments/465-init-image.sh`, clause 3, on the cloud host as uid 1000 with `ghcr.io/pkgforge-dev/archlinux:latest`: the second run of the same digest comes from the saved state and gives exit 7, and its time is less than half of the time of the first run (clause 3 against clause 2); clause 9 passes.

## Done

Partial (2026-11-20). `machine/guest/state.rs` (what a state serves, the fingerprint, the files, the plan, the save, the sweep), `machine/guest/job.rs` (the frame of a job and the verb `guest-job`), `initns/hold.rs` (`guest-init --hold` and `--attach`), `machine/guest/init.rs` (`template`, `job`), `machine/guest/drive.rs` (the save at the marker of the held guest, the job, the fall back), `guest-9p --hold`. From podcrates: `pod_guest::qmp::Monitor`, `pod_guest::warm::qemu_version` and `host_cpu`, `pod_supervise::lock::Lock`, `pod_hostprobe::space`. The unit tests of `machine::guest::state`, `machine::guest::job` and `initns::hold` pass (14 tests, each a table of a class: what a state serves, each part of the fingerprint, a sidecar, the plan for each kind of file, the sweep, a save against a stand-in of the monitor that works, refuses `file:`, fails, writes no byte, leaves, or does not continue, the wait for a loaded guest, a frame that is not whole).

Measured on the cloud host of the session as uid 1000 (4 CPUs, 15 GB, no `/dev/kvm`, kernel 6.18.44, QEMU 8.2.2 of Ubuntu 24.04, TCG, four vCPUs):

* Experiment 465 (`experiments/results/init-image.txt`, "THE INIT OF THE IMAGE RUNS"): clause 2, the run that boots and saves, gives exit 7 in 46 s; clause 3, the second run of the digest, gives exit 7 in 15 s from the saved state. Two more runs of the experiment in this session gave 43 s and 13 s, and 53 s and 16 s while another session compiled: the check of clause 3 takes about 10 s in the guest under TCG, so the Prove names the half of the first run and no count of seconds. Clause 9: after a SIGKILL of podvm no emulator stays; a state file that is cut is not loaded, and the run saves a new one; a state that QEMU refuses ("load of migration failed: Input/output error", 0.4 s after the start) gives a boot with exit 7, one line, no state file and a marker with the count 1; `PODVM_MACHINE_STATE=0` writes no state; another value gives 125.
* Experiment 468 (`experiments/results/init-bench.txt`), Debian 12 with MariaDB 10.11 and PostgreSQL 15 under systemd 252, one run for each row:

| the run | the whole run | the first output | the peak memory | the rows |
| --- | --- | --- | --- | --- |
| a boot, with no state | 33.0 s to 35.4 s | 19.0 s to 20.3 s | 3,670 MiB | `boot`, `boot-again`, `boot-third` |
| the run that boots and saves | 36.3 s to 40.7 s | 22.0 s to 24.3 s | 3,275 MiB to 3,687 MiB | `state`, `tb-size=512+state`, `t2008` |
| a run from the state | 15.6 s to 18.3 s | 1.3 s to 1.6 s | 2,318 MiB to 2,330 MiB | `state`, `tb-size=512+state`, `t2008`, `t2008-again` |
| a run from the state through a pipe (`PODVM_MACHINE_STATE=pipe`) | 18.0 s | 2.4 s | 2,333 MiB | `t2008-pipe` |

  The command of the bench takes about 15 s in the guest (the restarts of the two databases). The save writes 1,539 MiB in 2.1 s. A run of `echo` from the state takes 3.9 s and 4.0 s (by hand). The rows `t2008` are from the committed build; the rows before them are from a build with two more variables for the measures of T-2010. The host was busy during the rows `t2008` (its boot with no state took 39.5 s and 51.3 s there). The rows `committed` and `committed-again` are from the build of the commit after the split of `state.rs` into modules: a boot 38.9 s with the first output after 22.7 s; from the state 17.9 s and 17.9 s, with the first output after 1.5 s and 1.9 s and a peak of 2,325 MiB. Experiment 465 with that build: clause 2 in 42 s, clause 3 in 13 s, clause 9 passes.
* By hand, a run from the state: the clock of the guest is the one of the host; 8 bytes of `/dev/urandom` differ in each run; the boot id and the machine-id are the same in each run; a 9p volume is read and written; a TCP connection to the host through the user-mode network answers; `-e`, `-w`, the exit code, stderr and 3 bytes of stdin hold. `--user` is refused on the machine tier as before (T-1808).

Faults that the runs found, each fixed: (1) a job that podvm wrote before the end of the load never came: the serial port of QEMU takes bytes before the load and the load drops them; podvm now waits for `running` on QMP, and each frame has a lead of 64 newlines. (2) QEMU that refused a state closed the pipe of the job, and SIGPIPE ended podvm with 141 before its boot of a guest; the writer thread blocks SIGPIPE. (3) QEMU 8.2.2 ended on SIGSEGV in the first seconds of a boot (T-2016); the guest that podvm boots to save its state boots again then, and the 9p modules load before the save, so that a guest from a state changes no PCI device. (4) The change time of podvm's binary in the fingerprint saved a second state for the same program, as experiment 468 copies the binary for each of its runs; the line holds the SHA-256 of the binary now (9 ms for 8.7 MB). (5) `init::with_image_init` replaced each `"$@"` of the script, also in an argument or a variable of the run (`sh -c 'exec "$@"'`): only the last one is the script's (T-2002).

Remaining: (1) a run under KVM (`kvm.yml`): the save and the load with `-cpu host`, and the clock of the guest after a load; the cloud host has TCG only. (2) What a state does not serve boots as before: `-t`, `run -d`, `--pids-limit`, `--podvm-engine`, `--podvm-channel`, `--podvm-sealed`, `--network broker`, more than four volumes, more than 64 KiB of stdin, an arm64 guest, a kernel of `PODVM_MACHINE_KERNEL`, and each run with no `--podvm-init=image`. (3) `rmi` and `image prune` remove the states and the base archive of an image with its last record (T-1994). (4) The pinned static QEMU 9.2.0 of the store is not measured (the host has QEMU 8.2.2); the pipe transport is measured with QEMU 8.2.2 by the variable, and the fall back of a QEMU before 8.2 from `file:` to the pipe by a stand-in of the monitor only. (5) podvm checks the length of a state file, not its bytes. (6) podcrates: `pod_guest::warm::save` and `restore` take a `Plan` of the UEFI flavour; podvm's `state::save` and `state::running` are a second form of them for a machine line of its own, and an ask for a form with no `Plan` is not written yet (rule 2a).

Measured under KVM (2026-11-20, `kvm.yml` run 44709519610, job `init`, on `2a23242`; a GitHub-hosted runner, 4 CPUs, QEMU 10.2.1, experiment 468 with `--podvm-tier=machine`): a boot with no state, run 12.4 s, first output 9.5 s, peak 3,005 MiB; the boot that saves, 18.7 s and 15.8 s; the next run, 15.9 s and 13.0 s. The save failed under KVM (0 MiB of state, one marker `.bad`), so the next run booted: the cause is not in that transcript (experiment 468 prints each line of podvm on the state since `2cdf1e6`). The second run (`kvm.yml` run 44713826631 on `afe8257`) saved the state: a boot with no state, run 15.0 s, first output 12.0 s; the boot that saves, 13.6 s and 10.5 s; the run from the state, 3.9 s and 0.8 s, peak 2,040 MiB; the state 1,546 MiB, no marker. Remaining (added): the save under KVM failed in 1 of 2 runs, and that cause is not known; a run of the job that fails names it now.

Partial (2026-11-20, the cause of a failed save). The cause of the failed save of `kvm.yml` run 44709519610 stays not known: this host has no KVM. Each failure of the save and of the guest that podvm boots to save now names its cause on stderr (`state/save.rs`, `drive.rs`; the unit tests `a_failure_of_the_save_names_the_request_and_the_reason` and `a_save_leaves_a_whole_state_or_nothing`): the transport (`file`, then `pipe`); the request of the monitor that failed (`the connection`, `stop`, `migrate`, `query-migrate`, `cont`); for a request with no answer within the bound of the monitor, a line of its own, as that is no refusal and no end of the connection; the status of the migration before the failure and the seconds since its start; the text of the emulator, and each reason for which it blocks a migration (`blocked-reasons` of `query-migrate`: a CPU feature of `-cpu host`, a device); the size of the partial file and the free space of its file system; for a guest that does not go on after the save, the answer to `cont`; for an emulator that ended on a signal before the command, the seconds since its start, its last line and the last line of the console. With `--verbose`, a save that worked gives the longest answer of the monitor.

What the code reading found, for the paths that differ under KVM: (1) `-cpu host`: the fingerprint of a state holds the CPU model of the host and the release of its kernel (`state::cpu`), so a runner with another CPU saves a state of its own; a feature that QEMU cannot migrate gives a failed `migrate` with its reason, which the line now holds. (2) The clock: the guest stops for the save, and the job of each run gives the time of the host; no path of the save reads a clock of the guest. (3) The migrate stream and the monitor: `pod_guest::qmp::Monitor` waits 5 s for one answer, and QEMU answers no request while it holds its lock for the last part of the state. podvm reads a missing answer of `query-migrate` as a failed migration: it removes the partial file, asks for a second migration through a pipe on the same connection, whose next answer is the late one of the first request, and counts one failure. Measured under TCG on the cloud host: the longest answer of the monitor during a save of 1,272 MiB in 1.7 s is 175 ms; a disk that writes the last part of the state in more than 5 s gives the failure. This is an estimate of the cause, not a measure: the run of `kvm.yml` that failed took about 6 s more than a boot before its first output (15.8 s against 9.5 s), which is the 5 s of the monitor and a save, and also the time of an emulator that ended early and a second boot. No change of the save follows from an estimate; the next run that fails prints the line. (4) The lock: `plan` takes the lock of the state with no wait, and a second run then boots with no state and no line without `--verbose` (no marker; the run that failed had a marker, so it held the lock). (5) The disk space: `plan` asks for two times the memory of the guest and 64 MiB before the boot; a disk that fills later gives a failed migration with the text of the emulator and the free space. Seen under TCG in one of three runs of experiment 465 on this day: the guest that podvm booted to save its state ended on signal 11 after 2.2 s (T-2016, QEMU 8.2.2), the run booted again with no state, and the next run of the digest booted and saved.

Remaining (added): (7) the cause under KVM: `kvm.yml`, job `init`, until one run fails and names it; (8) where the line is the missing answer of the monitor: a bound of the caller for one answer and a read that goes on after it in `pod_guest::qmp::Monitor` (an ask for podcrates, with COORD-217), then a `query-migrate` that waits for the late answer.

The cause under KVM (2026-11-20, `kvm.yml` run 44749207855 on `55a3dce`, experiment 468 with the lines of podvm on the state): "the monitor of the emulator gave no answer to query-migrate within its bound (qmp read: Resource temporarily unavailable)". The emulator answers nothing while it writes the last part of the state, for longer than the read bound of 5 s of `pod_guest::qmp::Monitor`, which the caller cannot set (ask 3 of COORD-217, #618). Fixed in podvm: where one `query-migrate` gets no answer, `state::save::migrate` drops that connection, connects again (`reconnect`, tried until the bound of the save) and asks again; the late answer goes to the closed connection. The unit test `a_save_leaves_a_whole_state_or_nothing` has the case `Peer::Late` (a first `query-migrate` with no answer for 5.6 s, then a second connection that answers): the save holds. Remaining (added): a run of `kvm.yml` job `init` with the fix.

Correction (2026-11-20, [T-2048](machine.md)): that fix opened the new connection while the old one was open. QEMU serves one client of its monitor at a time, so the save hung with no bound (`kvm.yml` run 44786700578: experiment 465 clause 2 and experiment 468 rows `mach-sav` and `mach-lod`, 900 s each). The stand-in of `Peer::Late` closed the first connection itself. T-2048 has the cause and the fix.

Partial (2026-11-26, the state on the root disk, T-1994). `state/line.rs`
(the line with the root disk and `guest-root --init=SECS --held`, the
fixed names of the fingerprint), `state.rs` (the SHA-256 of the root disk
in the fingerprint), `state/run.rs` (the template of systemd as PID 1, the
initrd of podvm's files only, the job of `Held::Pid1`), `init.rs`
(`template_pid1`, `Held`), `pid1.rs` (`--held`: the marker of a job that
the guest did not take), `disk/guest.rs` (`--held`). The unit tests
`each_part_of_the_shape_changes_the_fingerprint_and_the_files` (two
root disks give two states),
`the_state_of_systemd_as_pid1_has_the_root_disk_and_its_job_runs_in_the_unit`,
`the_unit_of_the_run_and_its_masks` and `the_arguments_of_guest_root` pin
the new parts. Experiment 486 (T-1994) passed seven of seven clauses
under TCG: a state of 175 MiB in place of 1274 MiB with the root in the
initramfs, a load with its first output after 1.6 s, and the channel and
the process limit of T-2094 after a load.
[Transcript](../experiments/results/machine-disk-state.txt)

# T-2011: `run -d --podvm-init=image` of an image whose Entrypoint is its init runs `/sbin/init CMD` and not the command

**Source:** PodUtils/podrunner#325 (COORD-112 of podrunner, podrunner@T-556): `hosted-boot.yml` run 44663656956 on `0.2.0-beta.36`
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

podrunner's hosted snapshot declares `"Entrypoint": ["/sbin/init"]`. `run -d --podvm-tier=incus --podvm-init=image IMAGE /bin/sh /out/checks.sh` booted systemd as PID 1 to `degraded`, then ran `/sbin/init /bin/sh /out/checks.sh` beside it, as docker's rule puts the Entrypoint before the command. That second systemd printed "Too many arguments." into the log and exited 1, so the command never ran and the instance powered off. podrunner read the line of `logs` as a fault of `logs`, and asked for three changes: a `degraded` boot runs the command, a boot that does not come up is a named failure with its failed units, and `logs` gives the output of the command.

## Premise

With `--podvm-init=image` the init of the image boots as PID 1, so the init stands for the Entrypoint of an image made for an init. A `degraded` state already ran the command (`incus::systemd::step`, T-1993), a state that does not come up already ended `run -d` with 125 and its state, and `logs` already gave the log of the command: the log held the line of the second systemd.

## Approach

`run::entrypoints` gives no Entrypoint of the image with `--podvm-init=image` (an explicit `--entrypoint` stays the caller's), for each route: the incus tier, the machine tier and the native routes of T-2002 and T-2007. The refusal of a run with no command names the init. The failure of a boot names the failed units of `systemctl --failed`.

## Decision

-

## Prove

The unit tests `the_entrypoint_of_the_image_is_the_init_with_podvm_init_image` and `the_failed_units_give_one_line` pass; experiment 434 clause 24: the image of clause 19 saved with `Entrypoint ["/sbin/init"]`, `run -d --podvm-init=image` of it logs the line of its command and `inspect` gives its exit code.

## Done

**Done (2026-11-20).** `run::entrypoints` gives no Entrypoint of the image with `--podvm-init=image` (an explicit `--entrypoint` stays the caller's), which `run::prepare` and `run::machine` share, so each route of the init takes it; `run::nothing_to_run` names the init where no command is left; `incus::systemd::failed_units` adds `; failed units: a, b` (`systemctl --failed`) to the line of a boot that does not come up. The unit tests `the_entrypoint_of_the_image_is_the_init_with_podvm_init_image` and `the_failed_units_give_one_line` pass. Experiment 434 (all clauses hold) clause 24 on the cloud host: the image of clause 19 saved with `Entrypoint ["/sbin/init"]` and no Cmd; `run -d --podvm-tier=incus --podvm-init=image` of it with `sh -c 'echo "started $(cat /proc/1/comm)"; exit 3'` gives the name, the instance stops, `logs` gives `started systemd` and `inspect` gives 3.

# T-2016: QEMU before 10.0.4 can end on SIGSEGV in the boot of a guest with more than one vCPU under TCG

**Source:** the measures of T-2008 (2026-11-20); qemu-devel, "system/physmem: fix use-after-free with dispatch" (2025-07, lists.nongnu.org/archive/html/qemu-devel/2025-07/msg06358.html)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** partial

## Problem

A guest that boots an init of the image gets the CPUs of the host, at most four (call C26), and under TCG each vCPU is a thread (`-accel tcg,thread=multi`). QEMU 8.2.2 of Ubuntu 24.04 ended on SIGSEGV 2 s to 5 s after its start in 6 of about 245 starts of such a guest on the cloud host, while other processes kept its 4 CPUs busy; one more start ended with the exit code 0 after 2.7 s (a reset of the guest with no line). The kernel log of the host names `address_space_translate_for_iotlb` and the function after `qemu_ram_set_migratable` of `system/physmem.c`. podvm then gives 125 ("the guest ended before it gave the exit code of the payload"), and the run is lost. Only the guest that podvm boots to save its state boots again (T-2008).

## Premise

The fault is in QEMU: "system/physmem: fix use-after-free with dispatch" says "A use-after-free bug was reported when booting a Linux kernel during the pci setup phase. It's quite hard to reproduce (needs smp, and favored by having several pci devices with BAR ...)". The fix is in QEMU 10.1 and in the stable 10.0.4. The pinned static QEMU of the store is 9.2.0 (T-1875), before the fix; it is not measured. Experiment 469 is the tracked form of the measure: N starts of the emulator line of the machine tier for 7 s each, with busy shells beside them. Measured by hand with the same line and the initrd of a run, with four busy shells: 2 of 42 starts ended on SIGSEGV with four 9p devices and a monitor, 0 of 60 with four 9p devices and no monitor, and 0 of 90 with one 9p device (one of them ended with the exit code 0); and 2 of about 20 runs of podvm that booted a guest to save its state, both while another session compiled. The counts are too small to tell which part of the line matters. The first run of experiment 469 (`experiments/results/tcg-smp-start.txt`): 2 of 30 starts ended on SIGSEGV, 3.6 s and 4.8 s after the start.

## Approach

In this order: (1) measure the pinned QEMU 9.2.0 and a QEMU with the fix (10.0.4 or later) with experiment 469, each with 200 starts or more; (2) where the fix holds, pin a static QEMU with it, and prefer the store copy to a QEMU of the host that is older than the fix, with one line that says so; (3) until then, a boot whose emulator ended on a signal before the ready marker boots one more time, as the guest of a state does. Ask podcrates first for (2): `pod-guest` holds the pin of QEMU. A guest of one vCPU has no such fault and boots systemd in 37 s in place of 12 s (T-2002): that is the other choice, and it changes call C26.

## Decision

-

## Prove

`sh experiments/469-tcg-smp-start.sh` with `PODVM_469_N=200` on the cloud host, for the QEMU that podvm takes: 0 starts end early; and a run of `--podvm-init=image` whose emulator ends on a signal before the ready marker gives the exit code of its command.

## Done

Partial (2026-11-20). Step (3) of the Approach: `drive` ends with `Driven::Again` where the emulator ended on SIGABRT, SIGBUS or SIGSEGV with no exit code of the payload, before the guest reached the command and before the bound (`drive::crashed_early`); `guest::boot` then boots the same guest once more, with one line that names the signal, and a second crash ends the run with 125 as before. A SIGKILL (of a person, of the OOM killer, of the bound) gives no more boot. A guest of a saved state takes `Again` as `Cold` (a boot with no state). The unit test `a_crash_of_the_emulator_before_the_command_boots_once_more` holds the table (each crash signal, SIGKILL and SIGTERM, after the command, with a code, at the bound). Steps (1) and (2) wait for podcrates (a pinned QEMU 10.0.4 or later, COORD-217, #618) and for `kvm.yml` job `init` (experiment 469 on the runner's QEMU, 200 starts). Measured in `kvm.yml` run 44709519610 (job `init`, on `2a23242`): the runner's QEMU is now 10.2.1 (Ubuntu), after the upstream fix, and experiment 469 gives 0 of 200 starts that ended early (4 vCPUs, 4 9p devices, 4 busy shells). Remaining: the Prove for the pinned static QEMU (9.2.0, before the fix) or a pin at 10.0.4 or later (COORD-217, #618), and 469 on the cloud host's QEMU 8.2.2 with the one more boot.

Partial, amended (2026-11-21, [T-2066](deps.md)). The store copy of QEMU is the static QEMU 11.1.3 of the service `static-pkgs-qemu` of podcrates `v0.81.0` (the release `qemu-11.1.3` of PodUtils/static-pkgs), which holds the fix (`2865bf1c`) and the migration of an NVMe device (`9d378cab`). Measured on the cloud host: the archives have the pinned sums, `--version` gives 11.1.3, and the firmware loads from `bin/../share/qemu`. The Prove (experiment 469 with `PODVM_469_N=200` on the store's QEMU) is not run for this take.

Partial, amended (2026-11-20). Step (2) of the Approach: podcrates `v0.80.0` (its call C852) gives the static QEMU 11.0.0 of the release `11.0.0.1` of hermeticbuild/qemu-prebuilt, which holds the fix (QEMU commit `2865bf1c`), as the service `hermeticbuild-qemu` of `pod-services`. The store of podvm takes it in place of QEMU 9.2.0 of pkgforge (`crates/podvm-windows/src/tools.rs`): the archives of `qemu-system-x86_64`, `qemu-img` and the data, each with its size and sha256, and each member that the store takes with its own size and sha256 (`crates/podvm/src/windows/tools.rs`, `unpack`). The unit test `the_store_copy_of_qemu_holds_the_facts_of_pod_services` holds each pin against the facts of `pod-services`, and `an_archive_member_lands_only_with_its_pinned_size_and_sum` holds the unpack (a member that is absent, twice, of another size or of another sum is a refusal by name). Measured on the cloud host: the three archives have the pinned sums, `qemu-system-x86_64 --version` gives `QEMU emulator version 11.0.0`, and the emulator finds its firmware in `bin/../share/qemu` with no `-L` (`could not load PC BIOS` without it). Remaining: the Prove (experiment 469 with `PODVM_469_N=200` on the static QEMU 11.0.0, and on the cloud host's QEMU 8.2.2 with the one more boot), and the preference of the store copy over a QEMU of the host that is older than the fix, with one line that says so.

# T-2041: On the machine tier, a SIGTERM, SIGINT or SIGHUP to a foreground run ends podvm and does not reach the payload

**Source:** the sixth outside pass ([T-2044](cli.md)), OQ-02 (P1)
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

`run --rm --podvm-tier=machine IMAGE sh -c "trap 'echo got; exit 4' TERM; ..."` and a `kill -TERM` of podvm: podvm ends with 143 (130 for SIGINT, 129 for SIGHUP), the trap of the guest never runs, and stderr names nothing. The manual says that these signals are forwarded to the payload and named on stderr; the namespace rung does so.

## Premise

The machine tier runs the payload in a guest: a forward is a message to the init of the guest, not a `kill`. No emulator stays after the run.

## Approach

The waiter of the machine tier blocks the set of `pod_enter::WAIT_FORWARDED` and gives each signal to the guest (the serial line or the channel of the init), which sends it to the command; one line names the forward; a guest that cannot take it ends as before, with one true line.

## Decision

-

## Prove

As uid 1000 under TCG: a `kill -TERM` of podvm of `run --rm --podvm-tier=machine ... trap ... TERM` prints the line of the trap, podvm exits 4, and stderr names the forward; the same for SIGINT and SIGHUP; no emulator stays.

## Done

**Done (2026-11-20).** The drive of the emulator blocks the set of `pod_enter::WAIT_FORWARDED` before it starts the emulator and each thread of the run, and reads each signal from a signalfd between the lines of the console (`crates/podvm/src/machine/guest/signals.rs`). The emulator's stdin (its first serial port) is a pipe on each run now; the host writes one line `PODVM-SIG-NONCE N` there. In the guest, `podvm guest-signals NONCE` starts before the ready marker: it puts the console in raw mode (no echo of the line), says `PODVM-SIGNALS-NONCE`, and sends each signal of a line of the run to the command, whose pid the init writes to `/podvm-cmd.pid` (`sh -c 'echo $$ >...; exec "$@"'`, so the command stays in the foreground and ignores no signal). stderr names each forward ("podvm run: forwarded SIGTERM to the payload in the guest"). A signal before the reader is up (the boot, a guest with no podvm) or a line that does not go out ends podvm with the signal as before, after one line that says so. The unit test `each_forwarded_signal_reaches_the_guest_and_nothing_else_does` holds the set against pod-enter, each frame, and the noise that gives no signal. As uid 1000 under TCG with `alpine:3.20`, `run --rm --podvm-tier=machine ... sh -c "trap 'echo guest-got-S; exit 4' S; ..."` and a `kill -S` of podvm: before (`d9b152f`), SIGTERM gave rc 143 and no trap line; now SIGTERM, SIGINT and SIGHUP each print `guest-got-S`, the forward line on stderr, and rc 4. With no trap, `sleep 100` gives 143 after the forward line. With `-t` the trap runs too (rc 5). A SIGTERM 0.5 s after the start gives the line "SIGTERM came, and the guest takes no signal yet ..." and 143. Exit codes (7, 127 for a missing command, with `/podvm-init: exec: line 0: nosuchcmd: not found`) and stdin of `-i` stay. No emulator stays after each run.

# T-2042: After `run -d --podvm-tier=machine`, `inspect`, `kill`, `wait` and the filters of `ps` do not find the container

**Source:** the sixth outside pass ([T-2044](cli.md)), OQ-03 (P1)
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

`run -d --name md2 --podvm-tier=machine IMAGE sleep 600` prints the name, not an id; `ps` and `ps -q` list it (ID `md2`, COMMAND `(linux guest)`), but `inspect md2` gives `no such image` and `[]` (rc 1), `ps --format` and `ps --filter name=md2` leave it out, and `kill` and `wait` give `no such container` (rc 1); `stop`, `rm -f`, `logs` and `exec` work.

## Premise

A detached guest of the machine tier is kept by its keeper (`exec::keeper_args`), with a record of its own, not a record of `podvm_supervise::table`.

## Approach

Each verb resolves a name in the records of both kinds, through one lookup; `run -d` prints an id as docker does; `inspect` gives the fields of a container; `kill` and `wait` reach the keeper.

## Decision

-

## Prove

As uid 1000 under TCG: after `run -d --name m --podvm-tier=machine IMAGE sleep 600`, `inspect m`, `ps --filter name=m`, `ps --format '{{.Names}}'`, `kill m` and `wait m` each find it; a table test of the lookup holds each verb.

## Done

**Done (2026-11-20).** Each verb that takes a container finds a detached machine (the machine tier and the Windows and DOS guests) through one lookup, `crate::windows::machine::find` over `podvm_windows::machines::find_in`: the name, else the id or a unique prefix of 12 hex digits or more. The record of a machine has an id of 64 hex digits (`machines::new_id`), and `run -d` prints it, as docker prints the id of a container. One view (`crates/podvm/src/lifecycle/target.rs`, `view`) reads a machine as a record of the container table, so `inspect` (the fields and the JSON of a container, with `Rung` machine and `LogPath` the serial log) and `ps` (`-q`, `--format`, `--filter`, the table) render it as a container. `kill` gives a signal of the forwarded set to the keeper, which forwards it to the command in the guest (T-2041), ends the emulator on SIGKILL (exit 137 in the record), and refuses another signal and a machine that does not run by name, with 1. `wait` waits for the keeper and the emulator, bounded, and prints the exit code of the guest, or refuses with 125 where the record has none. The keeper blocks the forwarded set from its start, so a `kill` during the boot ends it with the signal and writes the end (143). `stop`, `rm`, `logs`, `start` and `exec` take the name of the record that the lookup found, so an id works there too. The unit tests `a_machine_is_found_by_its_name_or_its_id` (the lookup), `a_machine_reads_as_a_container_of_the_table` (the view and the exit code of each end) and `kill_has_one_route_for_each_kind_of_guest_and_signal` (the routes of `kill`) hold each class. As uid 1000 under TCG with `alpine:3.20`, before (`d9b152f`): `run -d --name mb` printed `mb`; `inspect --format '{{.State.Status}}' mb` gave "no such image: mb" and 1; `ps --filter name=mb` and `ps --format` left it out; `kill mb` and `wait mb` gave "no such container" and 1. After: `run -d --name m` prints `0c91e63d029e...` (64 digits); `inspect --format '{{.Id}} {{.Name}} {{.State.Status}} {{.State.Running}} {{.State.Pid}} {{.Rung}} {{.LogPath}}' m` gives the id, `m running true 30120 machine .../machines/m/serial.log`; `ps --filter name=m` and `ps --format '{{.ID}} {{.Names}} {{.Status}} {{.Command}}'` give `0c91e63d029e m Up (linux guest)`; `inspect` of the 12 digits of `ps -q` gives `m`. With a guest whose command traps TERM: `kill -s TERM m2` gives `m2`, `wait m2` prints 4, `logs` shows the trap line, and `ps -a` shows `Exited (4)`. `exec` of the 12 digits works; `kill -s STOP` refuses by name with 1; `kill` (SIGKILL) and `wait` give 137; a second `kill` says that it does not run, with 1; `stop` of the 12 digits works; a `kill -s TERM` at once after `run -d` gives `wait` 143. No emulator stays.

# T-2047: The memory that a guest of the machine tier needs for an initrd of N bytes, as a curve

**Source:** PodUtils/podrunner#334 (COORD-116 of podrunner); the answer is #629 (COORD-219)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

The rule of T-1922 (three times the initrd and 512 MiB) comes from one image: an initrd of 1416 MiB resets the guest at `-m 4G` and boots at 5G. podrunner sets the bound of its microvm unit from it, and a rule from one point can be wrong for a small image and for a large one.

## Premise

The initrd is a `newc` cpio with no compression (`crates/podvm/src/machine/guest/cpio.rs`), so its size is the size of the unpacked tree and the headers.

## Approach

An experiment of `kvm.yml`: images of about 256, 512, 1024 and 2048 MiB of incompressible files on Alpine, and for each one the smallest `--podvm-mem` in steps of 256 MiB at which `run --podvm-tier=machine IMAGE true` ends with 0, each guest under a timeout. A line for each image: the size of the initrd and the smallest memory that boots.

## Decision

-

## Prove

The experiment's run on `kvm.yml` gives the smallest memory for each size; `mem.rs` takes the rule that holds each point, and its test holds each point of the table.

## Done

**Done (2026-11-21).** Experiment 470 (`experiments/470-machine-mem.sh`, job `mem` of `kvm.yml`) builds each image from the one layer of alpine 3.20 (`podvm save`, no docker) and a file of random bytes, and finds the smallest `--podvm-mem` in steps of 256 MiB; it fails where podvm's estimate is below a point. Under KVM (`kvm.yml` run 44854125431 on `8de9873`, QEMU 10.2.1): an initrd of 263, 519, 1031 and 2055 MiB does not boot at 768, 1536, 3072 and 6400 MiB and boots at 1024, 1792, 3328 and 6656 MiB (`experiments/results/machine-mem.txt`); under TCG on the cloud host the 263 MiB point is the same. The need grows faster than three times the initrd (3.25 times the growth from 1031 to 2055 MiB), and the rule of three times and 512 MiB was one step over the 2055 MiB point. `mem.rs` now takes 13/4 of the initrd and 512 MiB, rounded up to 256 MiB, and the unit test `the_estimate_holds_each_measured_point` holds each of the five points (with the 1416 MiB point of experiment 463). The answer to PodUtils/podrunner#334 is #629 (COORD-219), amended with the curve.

# T-2048: The save of the state of a guest hangs the run with no line when the monitor of the emulator answers late

**Source:** `kvm.yml` run 44786700578, job `init` (job 136463348114): experiment 465 clause 2 and experiment 468 rows `mach-sav` and `mach-lod`; T-2008
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

Under KVM on a GitHub-hosted runner (QEMU 10.2.1), a run of `--podvm-init=image` on the machine tier that boots and saves the state of its guest (T-2008) ran until the `timeout` of its caller and gave 124 after 900 s. Its stderr had the line of the route and no other line. Experiment 465 clause 2 (`run --rm --podvm-init=image` as uid 1001, no delegated cgroup, no user bus, `PODVM_RUNSC=/nonexistent/runsc`) and experiment 468 rows `mach-sav` and `mach-lod` (`--podvm-tier=machine`, each with no state before the run) hung so in the same job. Clause 3 (`PODVM_USERNS=0`) saved its state in 9 s, and the row `machine` (`PODVM_MACHINE_STATE=0`) took 11 s.

## Premise

The report of the session (2026-11-20) put the hang in the user namespace of the run and its fall back to the machine tier. The code does not do that: `initns::decide` refuses the namespace rung before `userns::enter_if`, so the run of clause 2 enters no user namespace, and a run with `--podvm-tier=machine` (experiment 468) enters none either. The route is not the cause; the save is.

## Approach

Reproduce under TCG as a user with no root, with an emulator that answers late: `SIGSTOP` of QEMU for 8 s when the partial file of the state appears. Read the stack of each thread of podvm and the sockets of the monitor. Then fix each wait of the save that has no bound.

## Decision

(1) The fix stays in podvm on podcrates `v0.79.0`. podcrates@0ac7745 (the ask of COORD-217) gives `Monitor::ask_within` and `Monitor::late`, which read a late answer on the same connection, but no tag holds it yet, and its `Monitor::connect` still calls a `connect` with no bound. An ask for podcrates: a bound for that `connect` (#633, COORD-222). (2) A monitor that does not come back within the bound of the save takes no second migration through the pipe: the run then says why, and boots a guest with no state.

## Prove

The unit test `a_save_leaves_a_whole_state_or_nothing` with the row `Peer::Late` (a stand-in of the monitor as QEMU: one client at a time, a queue of one connection, the late answer on the same connection) and the row `Peer::Hangs` (no answer, no new client, a full queue): the save ends within its bound in each row. Under TCG with QEMU stopped for 8 s at the start of the migration, the run gives 7 and saves the state. A run of `kvm.yml` job `init`: experiment 465 clause 2 gives 7 and saves a state, clause 9 passes on the machine tier, and the rows `mach-sav` and `mach-lod` of experiment 468 have their bench lines.

## Done

**Done (2026-11-26).** Item (2): the drive runs `state::save` in a scoped
thread and looks at the signalfd of the forward (`Forward::during` and `Forward::came`, T-2041)
each 100 ms while the save runs. A signal of the set during the save
ends the emulator with SIGKILL. The save then fails at once and removes its
partial files. The drive reaps the emulator, and `Forward::poll` ends podvm
with the signal after one line, as for each signal before the command
starts. Experiment 480 (`experiments/480-machine-save-sigterm.py`, as root
under TCG, the image of experiment 473) stops the emulator with SIGSTOP
when the partial file of the state appears, then sends SIGTERM to podvm.
With the fix, podvm ended on SIGTERM 0.1 s after the signal with one line,
no emulator stayed, and no partial file or state stayed. With the binary
of `7c2b161`, podvm had not ended 60 s after the signal and gave no line,
and the partial file stayed
([transcript](../experiments/results/machine-save-sigterm.txt)).

Partial (2026-11-20). The cause, measured on the cloud host (4 CPUs, no `/dev/kvm`, QEMU 8.2.2, TCG, uid 30034 with a subordinate range and no delegated cgroup, `XDG_RUNTIME_DIR` with no user bus, the build of `86144d0`): two runs of clause 2 by hand gave 0 and 7 in 34 s and 31 s (the save: 1,268 MiB in 1.9 s, the longest answer of the monitor 208 ms), so TCG with a fast disk does not show the hang. With QEMU stopped for 8 s at the start of the migration, the run hung. After 420 s the SIGTERM of `timeout` did not end it: SIGTERM was pending for the process (`ShdPnd` 0x4000) and blocked in each of its three threads, as the drive blocks the signals of the run (T-2041) and reads them only between two lines of the console. The stack of the main thread was `unix_stream_connect` and `unix_wait_for_peer`. `ss -xl` gave the socket of the monitor with 2 connections in its queue and a backlog of 1, and QEMU held the first connection open with 1,280 bytes that podvm did not read (the late answers). A SIGKILL ended the run after 467 s, and no emulator stayed.

So the reconnect of T-2008 (`kvm.yml` run 44749207855) caused the hang: where `query-migrate` got no answer in 5 s, `state::save::migrate` opened a new connection while the old one was open. QEMU serves one client of its monitor at a time and queues one more connection. Each try that waited 5 s for a greeting left its connection in the queue, and the third `connect` waited in the kernel with no bound. The stand-in of the monitor in the unit test closed the first connection itself and took each new client, so the test did not see it.

The fix (`machine/guest/state/save.rs`): `migrate` closes the old connection before a new one; each connection to the monitor (the first one, each one during a migration, the one for `cont`, and the one of `running` for a load) runs its tries in a thread of its own, and the caller waits for it within a bound (15 s; during a migration, the rest of the bound of the save and at least 6 s); a monitor that did not come back takes no second migration; `cont` connects again where the connection is closed. The stand-in of the test (`state/tests_monitor.rs`, now apart from `tests_save.rs` for the limit of 500 lines of a source file) takes one client at a time with a backlog of 1, gives the late answer on the same connection, and drops a client that closed in the queue. With the old order of the close and the connection (planted by hand), the row `Peer::Late` fails. The 11 tests of `machine::guest::state` pass.

Measured with the fix on the same host: QEMU stopped for 8 s at the start of the migration, the run gives 7 in 41 s, and the state is saved (1,274 MiB in 9.8 s, the longest answer of the monitor 5,029 ms: one new connection). QEMU stopped for 400 s (a monitor that does not come back): the run gives 7 in 252 s. Its stderr has one line for the save ("no connection within 174.9 s: the emulator takes no new client", 180.0 s after the start of the migration, 69 MiB written), one line for the boot with no state ("cont: a new connection to the monitor: no connection within 15.0 s"), and the marker of the state counts one failure.

Experiment 465 (`experiments/465-init-image.sh`): each run of clause 9 takes the machine tier on each host (no user bus, `PODVM_USERNS=0`, no runsc), checks that its stderr names that tier, and the first run of the clause saves the state that the later runs load and cut. Before, the runs of clause 9 had the user bus of the runner, took the namespace rung (their `uid_map` was the one of clause 1), and so tested no state: `PODVM_MACHINE_STATE=maybe` gave 0, as the machine tier never read the variable. Clause 2 now also fails where its run saved no state, and `run_check` keeps the lines of a save that failed.

Experiment 465 with the fix, as root for that user (`PODVM_465_USER`), under TCG, with the stand-in of a delegated cgroup2 directory on the hybrid hierarchy of the host: "THE INIT OF THE IMAGE RUNS" in 327 s (`experiments/results/init-image.txt`). Clause 2 gives 7 in 34 s and saves one state; clause 3 gives 7 in 11 s from that state. In clause 9 each run has the `uid_map` of the guest (`0 0 4294967295`): the run that saves, 39 s; the cut state, 33 s; the failed load, 29 s, one line and one marker; `PODVM_MACHINE_STATE=0`, 32 s; `maybe`, 125. No emulator stays. A first run of the experiment with a build with no interposer object failed only clause 4: the userland rung declines a payload with a volume when podvm has no interposer.

Under KVM on a hosted runner (`kvm.yml` run 44808044333 on `7324fe0`, QEMU 10.2.1): experiment 465 clause 2 gives 7 in 17 s and saves a state, clause 3 loads it in 1 s, each check of clause 9 runs on the machine tier and holds (`PODVM_MACHINE_STATE=maybe` gives 125); experiment 468 gives the rows `machine` 12.2 s, `mach-sav` 19.5 s and `mach-lod` 3.4 s (the first byte after 0.6 s; a state of 1545 MiB, no marker of a failed state); no emulator stays.

Remaining: (1) done (the run above). (2) A SIGTERM that comes during a save waits for the end of the save (at most about 7 minutes with each bound, an estimate from the bounds); the drive reads the signal after it. (3) The ask for podcrates of the Decision (#633), and the take of `Monitor::ask_within` when podcrates tags it.

Amended (2026-11-21, [T-2066](deps.md), [T-2051](machine.md)): (3) is done. podcrates `v0.81.0` bounds `Monitor::connect` itself (a connect with `O_NONBLOCK`, made again each 100 ms to its bound), so podvm has no thread around a connect. The save is `pod_guest::warm::line::save`: it opens one connection, reads the late answer of `query-migrate` on that connection within the bound of the save (180 s), and opens no second connection, so the queue of the monitor never fills by podvm. `tests_monitor.rs` holds one connection for each save. A save that fails says why in one line, and the guest boots with no state, as before. (2) stays: the bound of a save that hangs is now the bound of the migration and 5 s each for `migrate_cancel` and `cont` (about 190 s, an estimate from the bounds). Experiment 465 clauses 2, 3 and 9 pass under TCG as root for a user with no root (T-2066). Only `kvm.yml` can prove the save under KVM on the take.

Amended (2026-11-25). Hosted KVM run 45153867720 on `a43e80cd` proves
the save on the `warm::line` take. In the `init-state` artifact, experiment
465 clause 2 saved a state in a run of 17 s and returned 7. Clause 3
restored it in 2 s. Clause 9 passed its recovery checks, including an
invalid mode that returned 125. Experiment 468 measured `mach-sav` at
19.7 s and `mach-lod` at 3.6 s, with first output at 0.7 s, a 1541 MiB
state and zero failure markers. Item (2), SIGTERM during the save, stays.

# T-2051: The save and the load of the Linux guest of the machine tier keep their own code beside `pod_guest::warm::line`

**Source:** PodUtils/podcrates#250 (the COORD message of `v0.80.0`), the answer to #618 (COORD-217): `pod_guest::warm::line` and `qmp::Monitor::ask_within`; T-2050
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

podcrates `v0.80.0` gives `pod_guest::warm::line` (`save`, `check`, `running`, `Inputs`, `Record`): the saved state of any machine line, with the late answer of `query-migrate` read on the same connection (`Monitor::ask_within`, `Monitor::late`). podvm keeps its own save and load of the Linux guest (`crates/podvm/src/machine/guest/state/save.rs`, `store.rs`, `run.rs`), a second copy of the same steps (the rule "Shared code first").

## Premise

Read on 2026-11-21 at the tag `v0.80.0`: `line::freeze` connects once before the stop and polls on that connection, so a late answer within the bound is no failure, and a monitor that answers nothing ends at the bound. But `qmp::Monitor::connect` calls `UnixStream::connect` with no bound, and `line::running` connects again after each failed poll. QEMU serves one client of its monitor and queues one more connection (its backlog is 1), so a `connect` to a full queue waits in the kernel with no bound: the hang of T-2048 (`kvm.yml` run 44786700578). podvm's `connect` runs each try in a thread and waits within a bound (T-2048, `tests_monitor.rs`, the rows `Peer::Late` and `Peer::Hangs`). A take before the crate bounds its connect brings back an unbounded wait. The rows of `tests_monitor.rs` were not run against `warm::line`.

## Approach

When a tag of podcrates bounds `Monitor::connect` (COORD-222, #633): take `line::save` with the hooks of podvm (`Stopped`: the check of the mailbox, the copy of the disks), `line::check` and `Inputs` for the fingerprint, and `line::running` for the load; keep the lines of podvm's errors (the transport, the request, the status before, the late answers, the free disk) through the failures of the crate; make `tests_monitor.rs` drive `line::save` with each row. A state of the old record format loads as stale once and the guest boots cold.

## Decision

(1) 2026-11-21, the take of `v0.80.0` (T-2050): podvm keeps its save and its load, with the bounded connect of T-2048. The pins of #618 are taken: the static QEMU 11.0.0 of `hermeticbuild-qemu` (T-2016) and the doctor's QEMU 11.1 for a warm start. (2) 2026-11-21, the take of `v0.81.0` ([T-2066](deps.md)): podvm takes `line::save`, `line::check`, `line::Record` and `line::Inputs`, and keeps its wait for a loaded guest (the Done has the reason).

## Prove

`tests_monitor.rs` with each row (`Peer::Works`, `NoFile`, `Fails`, `Empty`, `Leaves`, `NoCont`, `Late`, `Hangs`) passes with `pod_guest::warm::line` in place of `state/save.rs`; `kvm.yml` experiment 468 rows `mach-sav` and `mach-lod` pass; `grep -n "fn migrate\|fn connect" crates/podvm/src/machine/guest/state/save.rs` finds nothing.

## Done

**Done (2026-11-21, [T-2066](deps.md)).** podcrates `v0.81.0` (`0707cfa`, the answer to #633) bounds `qmp::Monitor::connect`: each try is a connect with `O_NONBLOCK`, made again each 100 ms up to its bound, so a connect to the full queue of the monitor fails at once. podvm takes `pod_guest::warm::line` for the save of the Linux guest of the machine tier (`crates/podvm/src/machine/guest/state/save.rs`): `line::save` with no hooks (stop, the stream into `STATE.vm.part-NONCE`, the late answer of `query-migrate` read on the one connection within the bound of the save, the pipe after a refused or failed `file:` save, `cont` after each failure, the sync and the renames), `line::Record` with the memory of the guest as the note `mem_mib`, `line::check` for the load, and `line::Inputs` for the fingerprint (the layout `podvm-machine-state.v2`, the version and the SHA-256 of podvm, the emulator and the CPU, the file of the emulator, the kernel, the image, the memory, the script, each argument of the machine line). podvm's `migrate`, `connect`, `Meta::text` and `Meta::parse` and its own `Transport` are gone; `grep -n "fn migrate\|fn connect" crates/podvm/src/machine/guest/state/save.rs` finds nothing. A failed save is one line: the first transport, the text of the crate (for a missing answer also what the emulator does then), the free space of the directory of the state and the monitor. The record of a state is `STATE.record`; a state of the old layout (`STATE.json`) has another fingerprint and so another name, and the sweep takes its `.json` as a record, so it goes as each old state of the image goes.

The tests run against the crate: `tests_monitor.rs` passes with each row (`Peer::Works`, `NoFile`, `Fails`, `Empty`, `Leaves`, `NoCont`, `Late`, `Hangs`) and holds that a save opens one connection of the stand-in. The rows `Late` and `Hangs` act at the first `query-migrate` of a migration: `line::freeze` asks `query-migrate` before the stop for the reasons that block a migration, and a hang before the stop is a save that fails with a guest that goes on, which is a different row. `Hangs` ends in about 17 s with a bound of the save of 6 s (the migration, `migrate_cancel` and `cont`, 5 s each). `tests_save.rs` and `tests.rs` pass (the sweep of a state of the old layout, the record with no memory size, each part of the shape in the fingerprint).

Left in podvm, with the reason: the wait for a guest that loads a state (`save::running`). `line::running` takes the emulator (`Option<&mut Child>`) to see its end during the load, and podvm waits in the thread that writes the job, which does not hold the emulator: with `None`, an emulator that ends during the load costs the whole bound of 60 s before the guest boots with no state, where podvm's wait ends at the closed connection. podvm's wait uses the bounded `Monitor::connect` of the crate and no thread of its own. A `running` that ends at a closed connection, or that takes a probe of the end of the emulator, is a later ask for podcrates.

Measured: experiment 465, clauses 2, 3 and 9, under TCG as root for a user with no root ([T-2066](deps.md)). Only CI can prove the rows `mach-sav` and `mach-lod` of experiment 468 under KVM (`kvm.yml` job `init`).


# T-2076: `inspect` of a stopped instance of the incus tier gives a dash for the CPU time, the peak memory and the OOM kills

**Source:** PodUtils/podrunner#345 (COORD-123 of podrunner; podrunner@T-483, podrunner@T-515)
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

`podvm inspect --podvm-tier=incus --format '{{.CpuSeconds}} {{.PeakMemoryBytes}} {{.OomKills}}' NAME` gives `- - -` once the instance stopped, and the instance of `run -d` stops when its command ends. podrunner measured it in runner-image.yml 45163987810 with 0.2.0-beta.37: four units, each a dash after the payload ended; one used 2.3 s of CPU and 64 MiB.

## Premise

The init of the instance (`guest-hold --run`) writes the exit code and returns, so PID 1 ends and the instance stops. incusd fills the CPU and the memory of the state only while the instance runs, its metrics refuse a stopped instance, and the cgroup of the instance goes at the stop. `incus::inspect::usage_of` maps each missing value to a dash.

## Approach

The init, as PID 1, opens the files of the instance's cgroup before the command starts. After the command ended, it ends each other process of the instance, reads the files and writes `/.podvm/usage`; `inspect` of a stopped instance reads the file.

## Decision

-

## Prove

Unit tests: one table over the answer of incusd for the file (values, zero values, a missing value with its reason, an empty file, not JSON, another version, a value that is not a count, too large, a directory, a link) and one over the texts of the files of a cgroup v2 and v1. Experiment 434 clause 26 on the incusd of route A: a `run -d` that burns 2 s of CPU and holds 64 MiB gives values close to what the command counted after the stop; a command over `--memory 32m` gives `OomKills` 1 or more; a command that forges the file gives none of its values; a forced stop gives dashes and `--verbose` says why.

## Done

**Done (2026-11-23).** `incus::usage` (new): `Meter::open` mounts the cgroup file systems of the instance (the root of its cgroup namespace) at `/.podvm/.meter` before the command starts, opens `memory.peak`, `cpu.stat` and `memory.events` of cgroup v2 where its memory controller is there, else `memory.max_usage_in_bytes`, `memory.oom_control` and `cpuacct.usage` of cgroup v1, and detaches the mounts; the open files stay. A cgroup v2 with no memory controller is not taken: on a host with both versions its `cpu.stat` is that of the host (measured: 43 s in an instance that had run for 1 s). `incus::hold` as PID 1 with `--run` removes the exit and the usage of a run before, and after the command ended calls `finish`: SIGKILL to each other process of the PID namespace (`end_tree`, 5 s to reap), the root of the start back (`Anchor`: `fchdir` and `chroot`, as a command with root can `pivot_root`), then `seal` of `/.podvm/exit` and `/.podvm/usage`: it takes away a mount on `/.podvm` or on the path, a link or a file at `/.podvm`, a directory at the path and a file at a temporary name, and replaces the file atomically (`pod_core::files::replace`). `inspect` of a stopped instance whose init is `guest-hold --run` reads the file (`stopped_usage`, `usage_of_file`); a value that it does not give is a dash, and `inspect --verbose` (new, refused by name without the incus tier) says why on stderr. The command cannot give other values: no process of it lives when the init reads and writes, and the init reads through descriptors that it opened before the command started. Limits, in `docs/incus.md`: a command with root can reset the peak of cgroup v1 through the kernel, and a command that traces PID 1 can change any state of the init. The parse of `oom_kill` is `podvm_supervise::report::oom_kills_in`, one copy for the native run and the instance. Unit tests `the_usage_of_a_stopped_instance_comes_from_its_file`, `the_usage_file_reads_back` and `the_files_of_a_cgroup_give_their_counts` (`crates/podvm/src/incus/usage_tests.rs`). Experiment 434 clause 26 on the cloud host (cgroup v1), each value from the `inspect` that gives Stopped: the command counted 3.28 s of CPU (a loop of 2 s, then 64 MiB through `tr`), and `inspect` gave `3.321 135741440 0 0`; over `--memory 32m`: `0.526 33554432 1 137`; the forging command (a false file, a tmpfs on `/.podvm`, a child that writes false values and exit 5, then exit 4): `0.970 2568192 0 4`; after `incus stop --force`: `- - - -`, and `--verbose` names the 404 of the file and a forced stop. The full experiment passes (`PODVM_434_MIRROR=1`). Two faults that 0.2.0-beta.38 has too, recorded in `docs/incus.md`: the status of an instance that stops can go from Stopped back to Running for one read (one of six), so a caller takes the values from the read that gives Stopped; and under `--memory` the init ends with no exit file in about one run of six (2 of 12 with the binary of `2ae4b410`, 2 of 12 with this one), so clause 26 takes up to three runs and records the misses. Clause 19 took the last line of the native run, which on a host with no QEMU is the fetch of QEMU (T-1875): it now takes the line that names the route. Clause 23 fails in some runs on both binaries (in two series on one incusd, only the first run gave `oom_kills`, with either binary first: the metrics of incusd), as its text says. Before the fix (podrunner, 0.2.0-beta.37): `- - -`.

Amended (2026-11-24, [T-2084](deps.md)). The reader is `pod_hostprobe::usage` of podcrates `v0.82.1` (#650, podcrates task 1120): `incus::usage::Meter` holds the meter of the crate, and podvm's parsers, `podvm_supervise::report::oom_kills_in` and `oom_kills_of` are gone; the table test `the_files_of_a_cgroup_give_their_counts` is now the tests of the crate. The rules of this entry stay: the files open before the command, the read goes through those descriptors, and a cgroup2 with no memory controller is not taken on a host with both versions. The crate takes cgroup2 where `memory.events` opens: on Linux 5.8 to 5.18 with cgroup2 alone the peak is a dash with its reason, where podvm's copy went to cgroup v1. Experiment 434 clause 26 passes with the meter of the crate ([T-2084](deps.md) has the values).

# T-2077: Under `--memory`, the init of an incus instance can end with no exit file: `inspect` gives no exit code

**Source:** the work of T-2076 (2026-11-23), PodUtils/podrunner#345
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

On the incus tier, a `run -d --memory N` whose command passes the limit
sometimes ends with no `/.podvm/exit` and no `/.podvm/usage` in the
instance. `inspect` then gives no exit code and a dash for each value of
the use. The work of T-2076 measured it in experiment 434 clause 26 on the
cloud host (cgroup v1): 2 of 12 runs with 0.2.0-beta.38 (`2ae4b41`), and 2
of 12 runs with the fix of T-2076. podrunner reads the exit code of each
job, so a lost exit code is a wrong result of a job.

## Premise

Measured on the cloud host (cgroup v1, the incusd of route A, the release
binary of `8e72b4c4`): a loop of the payload of clause 26 (`run -d --memory
32m` of `head -c 200000000 /dev/zero | tail`) lost the exit code and the
use in 5 of 20 and 7 of 24 runs (12 of 44). The kernel log of each lost
run that it holds in full shows two OOM events of the cgroup of the
instance some 5 ms apart: the first kills `tail` (8063 pages); the second
comes (`head` writes to its pipe, `__GFP_ACCOUNT`, or `tail` exits) before
the memory of `tail` is free, and the OOM killer takes `podvm`, PID 1
(`guest-hold --run`, some 1100 pages, `oom_score_adj` 0, the largest task
that stays above `sh` and `head` with some 220 each). Then the instance
stops with no file. incusd gives the same events for a lost run and a good
one ("Instance initiated stop", then "Shut down instance"); its log and the
console log of the instance are empty. In an instance of this incusd,
`echo -1000 >/proc/1/oom_score_adj` gives EACCES (no `CAP_SYS_RESOURCE` of
the host), and a raise to 1000 and a return to 0 are allowed.

## Approach

PID 1, before the command starts, writes -1000 to its own
`oom_score_adj`; the command gets back the value that PID 1 had, in a
`pre_exec` that allocates nothing, and does not start where that write
fails (with -1000 no process of the command is killable). Where the kernel
refuses -1000, PID 1 keeps its value and the command gets 1000, so that
each process of the command has a score above each score of PID 1, and the
init writes the reason on the console of the instance.

## Decision

-

## Prove

Experiment 434 clause 26 with `--memory`: 24 runs on the cloud host, each
gives its exit code and its use; the clause keeps no retry for a missing
file.

## Done

**Done (2026-11-23).** `incus::oom` (new): `Guard::take` writes -1000 to the `oom_score_adj` of PID 1 (`guest-hold --run`) before the command starts and reads it back; the command gets the value that PID 1 had (`Guard::Immune`), and does not start where its write fails (`set_in_child` in the `pre_exec`, no allocation). Where the kernel refuses -1000 (route A: EACCES), PID 1 keeps its value, the command gets 1000 (`Guard::Last`), and the init writes the reason on the console of the instance. The T-2076 rules stay: the command cannot write the files, as no process of it lives when the init writes. No crate of podcrates and no sibling has a writer of `oom_score_adj`. Unit tests `pid1_takes_the_lowest_value_and_the_command_one_that_the_killer_takes_first` (one table: values, -1000 already, not a value, out of range, no directory, a directory, a write that does not hold) and `the_command_starts_with_its_value_or_not_at_all` (`crates/podvm/src/incus/oom_tests.rs`). Proof on the cloud host (route A, cgroup v1): the loop of the clause-26 payload, 24 runs, gave `Stopped`, an exit code 137 and the use in each (0 of 24 lost; before, 12 of 44): `OomKills` 1 in 18 runs and 2 in 6 runs, where the second event took `sh` or `head` of the command, not PID 1. A command that fills a tmpfs over the limit and exits with 3 kept its exit file and its usage file in 4 of 4 runs (exit 3 once, 137 three times when the killer took `sh`). Clause 26 keeps no retry: one run over `--memory 32m` gives `0.266 33554432 2 137`. The full experiment (`PODVM_434_MIRROR=1`) passed on the second run, "THE INCUS TIER RUNS". The first run disagreed only in clause 23, the metrics of incusd as T-2076 records: `run --rm` uses `incus exec` and `guest-hold` with no `--run`, which this change does not touch. Limits, in `docs/incus.md`: with 1000 the command reads 1000 and a host-wide OOM takes it first; a command can lower its own value to 0, and a process that `exec` starts (also the command of a foreground run) has the value of incusd, so with such processes the OOM killer can still take PID 1. Not measured: an incusd that gives -1000 (an incusd of root).

# T-2078: On the incus tier, a full storage pool gives "the response body is larger than allowed" with no word of the cause

**Source:** PodUtils/podrunner#346 (COORD-124 of podrunner), podrunner's run `hosted-measure.yml` 45276440474 (`f694571`), step "Import into incusd"
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** partial

## Problem

On a hosted `ubuntu-24.04` runner (incusd 6.0.0, a storage pool of the
driver `dir` on `/`, a user with no root in the group `incus-admin`),
`podvm create --name measure --podvm-tier=incus --podvm-init=image
--podvm-net none IMAGE /bin/true` of an image of 85 layers (about 16 GiB)
gave the line of the import, then `podvm create: incus tier: POST
/1.0/instances: the response body is larger than allowed`, and exit 125.
During the import and the create the use of `/` grew from 32.2 GB to
152.3 GB, with 2.6 GB free at the end. The line gives no cause.

## Premise

The text is pod-proxy's (podcrates `v0.82.0`: `decode_chunked` of its
module `http`, and `too_large` of `http::body`): an answer over the bound of the client
(`pod_incus::Settings::max_body`, 64 MiB; podvm takes the default). The
call is the wait of the operation of the create (`GET
/1.0/operations/ID/wait`), which pod-incus names with the call that
started it. The cause was not known: a real error of incusd over 64 MiB, a
bad chunk size, or a cut connection.

## Approach

Reproduce on the cloud host: a root incusd 6.0.0 with its own `INCUS_DIR`,
a pool of the driver `dir` on a loop-mounted ext4 of 400 MiB (359 MiB,
102,400 inodes), a user of the group `incus-admin`, an image larger than
the pool, and a recording proxy between podvm and the socket
(`PODVM_INCUS_SOCKET`). Then refuse an image that cannot fit before the
import, and name the free space after a failed transport.

## Decision

(1) The cause is a real answer of incusd over the bound: on a full pool,
incusd 6.0 puts the whole stderr of `tar` into the error of the operation,
one line for each file that it could not write (measured below). (2) The
check of the room is in podvm: pod-incus has no call of the resources of a
pool, so podvm reads `statfs` (pod-hostprobe `space::read`) of
`INCUS_DIR/storage-pools/NAME/containers`, where the root of a new
instance goes, for the pool of the `root` disk of the
default profile, only where each driver of the server is `dir` and the
pool shows that directory (an incusd in its own mount namespace mounts a
pool with a `source` where podvm does not see it). (3)
The need is a lower bound: the bytes of each file of the tree and one inode
for each entry, twice the bytes where incusd's images and the pool are on
one file system. A need over the free space (`f_bavail`) or over the free
inodes is a refusal (exit 125); a need over 77 % of the free space (the
estimate of experiment 434 clause 21: 1.3 times the bound) is a warning.
(4) The check runs before an import only: the walk of a large tree takes
about 1 s for 550,000 entries, and a run of an image that incus already has
does not pay it. After a create or an import that failed in its transport,
one more line gives the free space and the need; for a refusal by size it
comes each time, as incusd removes what it wrote. (5) The head of an answer
over the bound, its status and its size belong to pod-proxy and pod-incus:
a COORD issue to podcrates asks for them, and for a call of the resources
of a pool and of the size of an image.

## Prove

`cargo test -p podvm --bin podvm space_tests` (one table over the verdict:
bytes, inodes, the estimate, the hosted case; the loads on one or two file
systems; the drivers; the walk; the path of a pool; a stand-in incusd whose
wait declares a chunk of 80 MiB). Experiment 434 clause 27 (`PODVM_434_MIRROR=1
sh experiments/434-incus-tier.sh`): a pool of 8 MiB refuses the run before
the import, with one line and exit 125.
`cargo test -p podvm --bin podvm target_tests` (the driver and the
`source` of a pool against its storage and its clones; the loads on a pool
of clones; a stand-in incusd of the driver `btrfs`). Experiment 472 (`sh
experiments/472-incus-pool-api.sh` as root, with the system incusd of apt
and btrfs): a pool that podvm cannot read with `statfs` is measured by
incusd.

## Done

Partial (2026-11-23). Reproduced on the cloud host (a root incusd 6.0.0,
the pool `default` of the driver `dir` on an ext4 of 359 MiB with 102,400
inodes, a user of `incus-admin`, 0.2.0-beta.38 at `c47e323a`). An image of
one layer with 150,000 empty files with long paths: the create gave
`incus refused the call (500, error_code 500): Failed creating instance
from image: Unpack failed: Failed to run: tar ... -xf -: exit status 2
(tar: rootfs/...` with the text cut at 512 characters (pod-incus), before
the words "No space left on device". The recording proxy shows the answer
of the wait: HTTP 200, chunked, one chunk of 17,309,840 bytes, an envelope
of type `error` with 95,177 lines `tar: ...: Cannot open: No space left on
device` or `Cannot mkdir: No such file or directory`. With 400,000 files:
`POST /1.0/instances: the response body is larger than allowed`, exit 125,
the line of beta.38; the answer declares one chunk of `672fa06`
(108,198,406 bytes) and the client refuses it at the size line. So the
size is true; a chunk size line and a cut connection are not the cause.
After the failure incusd removed the volume: the pool had its 330 MiB
free again.

The fix (`incus::space`, new; `incus::run::ensure_image`, `incus::net::create`,
`incus::verbs::detached`): before an import, a refusal by name where the
image cannot fit; a warning below the estimate; after a create or an
import that failed in its transport, one more line with the free space and
the need. Measured with the fix on the same host: the image of 400,000
files is refused in 0.9 s before the import with ``the storage
pool `default` at .../storage-pools/default has 102380 free inodes and the
root of the instance needs at least 401207 (one for each file and
directory)``;
an image of one file of 350 MiB with `has 330.3 MiB free and the root of
the instance needs at least 358.7 MiB`; the image of 400,000 files that
incus already had (imported on a large pool) gives the line of the refusal
by size and then ``the answer of incusd was over podvm's bound of 64.0
MiB: where a pool fills, incusd's error holds a line of tar for each file
that it could not write (measured), and incusd then removes what it wrote;
the storage pool `default` at ... has 330.3 MiB free and 102380 free
inodes now, and the root of the instance needs at least 8.7 MiB and 401207
inodes``. Each exit is 125. These lines name the directory of the pool;
the final build reads its `containers` directory, on the same file system
there, and names it. Unit tests `incus::space_tests` (6).

Experiment 434 with clause 27 (`PODVM_434_MIRROR=1`, the incusd of route A,
`experiments/results/incus-tier.txt`): "THE INCUS TIER RUNS". Clause 27: a
pool `small` whose `containers` directory is a tmpfs of 8 MiB gives exit
125 and one line, ``the storage pool `small` at
.../storage-pools/small/containers has 8.0 MiB free and the root of the
instance needs at least 16.1 MiB``, with no image imported and no instance
left. The run before it disagreed only in clause 23 (the metrics of
incusd, the known fault of T-2076); the run before that one passed clause
23 and found two faults of clause 27 itself (a pool directory that incusd
must make, and a directory of root in the state of incusd). `cargo test
--workspace --no-fail-fast`: 1,147 passed, 0 failed, 1 ignored (96 test
binaries). `cargo check --target aarch64-unknown-linux-musl --workspace`
passes. The release `podvm` is 9,074,904 bytes.

Remaining: (1) podcrates: the head, the status, the size and the bound of
an answer over the bound (and the `error` of an incus envelope in the head),
a kind of its own for that refusal, `f_bfree` in `Statfs`, and the calls of
the resources of a pool and of an image (the COORD issue to podcrates);
then podvm takes them and reads the pool through the API. (2) A check
before the create of an image that incus already has, with the size of the
image from incusd. (3) A run on the hosted runner of PodUtils/podrunner#346
with the next beta after 0.2.0-beta.38.

Remaining (2) is done (2026-11-24, with OR-B39-13): pod-incus has no call
that reads an image (#651 asks podcrates), so the import writes the need
of the tree to `incus/ALIAS.need` of the store (`incus::held`, a record
`v1 BYTES ENTRIES`), and a run of an alias that incus has checks the pool
of the default profile with it before the create, as before an import; an
alias with no record (an older podvm, another store) is not checked. The
table test `the_need_of_an_image_that_incus_has_comes_from_its_record`
(`crates/podvm/src/incus/held_tests.rs`). Experiment 434 clause 27 (new
case): with the image of clause 1 in incusd and the default profile on the
pool of 8 MiB, a run exits 125 with the line "the storage pool `small` ...
has 8.0 MiB free and the root of the instance needs at least 16.2 MiB",
and no instance stays; clause 21 counts the records apart from a tarball.
(2026-11-24, podcrates `v0.83.0`, T-2089) An alias with no record (an
import of an older podvm, or of another store) is checked with the size
of its image file in incusd (`Client::image`), a lower bound of the root:
it refuses only what surely cannot fit and gives no warning of the
estimate. Experiment 434 clause 27 (the records removed): exit 125, "the
root of the instance needs at least 16.5 MiB", no instance stays; the
whole experiment passes, "THE INCUS TIER RUNS". Remaining: (1) the
resources of a pool through the API (`storage_pool_resources`) for a
driver other than `dir`, and (3).

Remaining (1) is done (2026-11-25, podcrates `v0.83.0`): where a server
has a driver other than `dir`, or podvm does not see the `containers`
directory of the pool, `incus::target` takes the free space from incusd
(`Client::storage_pool` and `Client::storage_pool_resources`), and the line
names the pool "(driver `NAME`, as incusd measures it)" with its `source`.
podvm does not know the file system under such a pool (`space::Dev`): the
store's tree that an import removes counts as room only where the pool can
share a file system (`dir`, a dataset, a directory), not on a loop file, a
block device or a volume group, and a pool and incusd's images keep a
load each. A driver other than `dir` and thick `lvm` makes the root of an
instance as a clone of one volume of the image (`space::clones`; an
unknown driver counts as one, so the need stays a lower bound): an import,
or the create after an import of the same run (`Plan::imported`), needs
the bytes of the tree for that volume; a create of an image that incus has
needs 0. Table tests `incus::target_tests` (3). Experiment 472
(`experiments/results/incus-pool-api.txt`, incusd 6.0.0 of apt as root,
the release `podvm` of this commit), "THE POOL OF INCUSD IS MEASURED
THROUGH ITS API": (1) a btrfs pool of 200 MiB that a file fills, a fresh
image: exit 125, and after incusd's error ``the storage pool `bt472`
(driver `btrfs`, as incusd measures it) at /var/lib/incus/disks/bt472.img
has 74.5 MiB free now, and the volume of the image (the root of the
instance is a clone of it) needs at least 15.0 MiB and 519 inodes``; (2)
with room, `hello` and exit 0; (3) a pool of the driver `dir` on an ext4 of
8 MiB that podvm does not see (`INCUS_DIR` elsewhere), an image that incus
has: exit 125 before the create with ``the storage pool `small472` (driver
`dir`, as incusd measures it) at ... has 3.4 MiB free and the root of the
instance needs at least 15.0 MiB``; no instance stays. Before this change,
a server with the drivers `btrfs` and `dir` gave no check, and the run got
incusd's raw error. Recorded: btrfs gives 74.5 MiB free while a write of
the pool fails with "No space left on device", so the check cannot refuse
there (a lower bound refuses only what surely cannot fit). Remaining: (3).

OR-B39-13 of the eighth outside pass (T-2079, 2026-11-24) was remaining
(2): on a full pool, a run of an image that incus already has gets incusd's
raw 500 "run out of disk space", as the check runs only before an import.
The pass also notes that the line of the check names a path of the host
(the directory of the pool); that stays, as it is the place that the user
frees.

Amended (2026-11-24, [T-2085](machine.md), PodUtils/podrunner#347 ask 1).
Decision (3) changes with the copies of an import: the root of the
instance needs the bytes of the tree; a plain upload needs the bytes of
the tree too (twice on one file system, as before); a gzip upload has no
lower bound before it is written, and its estimate (the bytes of the
layers) adds to the estimate of the warning only; where the import removes
the store's tree from the file system of the pool before the create, the
lower bound of the root is 0. The line after a failure with no tree in the
store (incus had the image) gives the need as a dash. `space_tests` has
the table of the loads with these cases.

Podrunner's hosted run 45731449004 on `724365bf` used beta.40 with
`full=slice` and `place=dir-small`. The 2 GiB ext4 directory pool had
1.86 GiB free, and podvm estimated at least 7.21 GiB for the upload and
instance root. `create` exited 125 before import, reported that incusd
would fill the pool, and left no instance. This is the released `dir`
pool control for #652. The same hosted lane still needs the next beta
to check the newer import path.

# T-2080: On the incus tier, an exit of 126 or 127 is a refusal of incusd, and a signal leaves the instance running

**Source:** the eighth outside pass (T-2079): OR-B39-01, OR-B39-03, and the P2 findings OR-B39-05, 06, 07, 09, 10, 12, 16 and 18
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

On the incus tier (podvm 0.2.0-beta.38, incusd 6.0.0):

* OR-B39-01: a foreground `run` or an `exec` whose command ends with 127
  or 126 gives `incus refused the call (400, error_code 400): Command not
  found` (or `Command not executable`), exit 125, and the output of the
  command is lost. A program that is not there gives the same line.
* OR-B39-03: SIGINT, SIGTERM or SIGHUP to a foreground `run --rm` ends
  podvm with 130, 143 or 129, and the instance stays RUNNING.
* OR-B39-05: `exec -i` drops stdin; `exec` lacks the `-e` of the run.
* OR-B39-06: a foreground run gives its output at the end, stderr after
  stdout.
* OR-B39-07: `run -d --rm` keeps the stopped instance; a foreground
  `--name` is ignored (no check of a name in use).
* OR-B39-09: `run -w /nonexistent` runs in `/` with exit 0.
* OR-B39-10: a socket that takes the connection and never answers holds
  each verb with no bound.
* OR-B39-12: after a failed create, a line says that the instance stays
  although the delete answered 404; the line starts `incus tier;`.
* OR-B39-16: an image of another architecture gives `Command not
  executable` with no word of the architecture.
* OR-B39-18: `container ls --podvm-tier incus` gives "a bug in podvm".

## Premise

The causes (beta.38, `b6a198f3`):

* OR-B39-01: `incus/run.rs` `run_in` and `incus/verbs.rs` `exec` used
  `pod_incus::Client::exec_recorded`. incusd 6.0 ends an operation of exec
  whose command ends with 127 (126) as a failure with the words "Command
  not found" ("Command not executable"); the answer of its wait is an
  envelope of type `error`, not the operation, so the crate gives an error
  of incusd and drops the logs. The operation (`GET /1.0/operations/ID`)
  still has `metadata.return` and the logs for some seconds (measured with
  curl, 2026-11-24). incusd gives the same answer for a program that is not
  there and for `exit 127` of a shell (measured: `return` 127 and empty
  logs for both), so its answer cannot tell them apart.
* OR-B39-03: nothing caught a signal: its default action ended podvm
  before the delete of `run_async`.
* OR-B39-05, 06: `exec_recorded` takes no stdin and gives the output at the
  end.
* OR-B39-09: incusd runs a command in `/` where the `cwd` of the exec is
  missing, with no error (measured).
* OR-B39-10: `pod_incus::Settings` has a bound of the connection and of a
  wait, not of an answer.
* OR-B39-12: `verbs::discard` named each error of the delete, a 404 too,
  and gave its text with a leading `; ` that `run_async` put after `incus
  tier`.
* OR-B39-18: `lifecycle::container_group` sent `ls` to the parser of `ps`
  with no look at `--podvm-tier incus`, which `main` intercepts for `ps`.

## Approach

Run the command with the websockets of the exec API
(`pod_incus::Client::exec_attached`), and podvm in the image as the start
of the command of a foreground run.

## Decision

(1) `incus::attach` (new): stdout and stderr go to podvm's own as each
message comes, stdin goes in, and the exit code of a failed wait with the
two words is the `return` of the operation, read after the wait
(`code_of_failure`; the words give 127 or 126 where the operation is gone).
(2) A foreground run and an `exec` block the signals of
`pod_enter::WAIT_FORWARDED` before each thread of the run starts, and read
them from a signalfd in the runtime. The first one goes to the command by
the control socket, with the line "forwarded SIGTERM to the payload in the
instance NAME"; a second one, or 10 s with no end, sends SIGKILL. The run
then deletes its instance. The exit code is the one of the command, else
128 + N. A signal before the command starts ends podvm with 128 + N, after
the delete of what the run made. A write to a pipe whose reader went gives
EPIPE (SIGPIPE is blocked in the thread), and the command gets SIGPIPE, as
a command that writes to that pipe itself does; before, SIGPIPE ended podvm
and left the instance (measured with `| head -2`). (3) The command of a
foreground run is `/.podvm/podvm guest-exec --cwd DIR -- ARGV`
(`incus::guest_exec`, new): podvm in the image (the build of the alias, so
always this one) makes the working directory where it is missing, as docker
does, searches `PATH`, and names the cause of a start that fails: docker's
`"X": executable file not found in $PATH` (127), a missing interpreter or
loader (127), no permission (126), an ELF of another architecture with the
two architectures (126). Then it replaces itself with the command
(`execve`): the pid, the streams and the signals are those of the command.
`exec` into an instance runs the argv as before (an instance of an older
podvm has no `guest-exec`); after an end of 126 or 127 with no output it
says that incusd gives the same end for a program that is not there. (4)
`exec` takes the environment and the working directory of the command of
the run (`/.podvm/cmd`), under its own `-e` and `-w`, and reads the piped
stdin with `-i`. (5) `run -d --rm` and `create --rm` make an ephemeral
instance. A foreground `--name` names the instance, after the check that no
instance has the name (docker's refusal, exit 125); a run that did not make
the instance does not delete it. (6) The first `GET /1.0` of each verb has
a bound of 30 s. (7) A 404 of the delete is an instance that is not there.
(8) `container ls|ps|rm|start|stop|logs|inspect` pass through the incus
intercept. (9) The asks to pod-incus (the exit code of the failed wait in
`exec_recorded` and `Attached::wait`, and a bound of each answer) are a
COORD issue to podcrates.

## Prove

`cargo test -p podvm --bin podvm incus` (`attach_tests`: one table of the
ends of a command against a stand-in incusd that speaks the websockets:
exit 7 with stdin, exit 127 through the failed wait, a trap of the first
signal, SIGKILL after a second; the words of a failed exec; the start of a
command by podvm in the image). Experiment 434 clauses 28 and 30. The
reproducers of the pass on a private incusd, on beta.38 and on the new
binary.

## Done

**Done (2026-11-24).** Reproduced on beta.38 (`b6a198f3`) against a
private root incusd 6.0.0 (`INCUS_DIR` of its own, a pool `dir`): `run --rm
alpine:3.20 sh -c 'echo before; exit 127'`, `nosuchcmd` and `exit 126` each
gave "incus refused the call (400, error_code 400): Command not found" (or
"not executable") and exit 125 with no output; SIGTERM 5 s into `run --rm
... sh -c 'echo started; sleep 60'` gave 143 with the instance RUNNING and
no `started`; `ps --podvm-tier incus` on a socket that never answers still
waited at 45 s; `run ... seq 1000000 | head -2` left the instance (SIGPIPE).
With the fix, on the same incusd: `before` and 127; `podvm: exec:
"nosuchcmd": executable file not found in $PATH` and 127; 126 with the
output; `/etc/passwd` gives "permission denied" and 126; `--platform
linux/arm64` gives `/bin/true: exec format error: the file is an ELF for
aarch64, and this machine runs x86_64; ...` and 126; `-w /nonexist/deep`
gives `/nonexist/deep`; stdout `out`, then 1 s later stderr `err`, as they
come; SIGINT, SIGTERM and SIGHUP give "forwarded SIG... to the payload in
the instance NAME", 130, 143 and 129, and no instance stays; a trap of
SIGTERM that exits 0 gives 0; a command that ignores SIGTERM gets SIGKILL
after 10 s (137), or at once after a second signal (137, 2 s); `| head -2`
gives 141 and no instance stays; `exec -i` gives `STDIN-DATA`; `exec` of
an instance of `run -d -e FOO=bar -w /tmp` gives `FOO=[bar] /tmp`, and
`-e FOO=over -w /` gives `FOO=[over] /`; `exec ... exit 127` gives `x` and
127; `exec ... nosuch` gives 127 and the line of a silent end; `container
ls --podvm-tier incus` lists the instance; `run -d --rm --name rr1 ... echo
x` leaves no instance; a foreground `--name e1` of a running `e1` gives the
line of a name in use and 125 and `e1` stays; the socket that never
answers gives the line of the bound after 30 s, exit 125.

Experiment 434 (`PODVM_434_MIRROR=1`, the incusd of route A,
`experiments/results/incus-tier.txt`): "THE INCUS TIER RUNS", each clause,
clause 23 too. Clause 28: `before` and 127, the line of a program that is
not there and 127, 126, `exec` 127 with its output. Clause 30: `trapped`,
the line of the forward, 143, no instance. Clause 7: a run of `true` with
the image in incus takes 781 ms (median of 5). `cargo test -p podvm --bin
podvm incus`: 38 passed (`attach_tests` 3, `run_tests` 1, `verbs_tests`).
The test totals and the size are in T-2079. The COORD issue to podcrates
(the exit code of the failed wait in pod-incus, a bound of each answer) is
drafted for the lead.

# T-2081: Parallel first runs of one image on the incus tier race on its import

**Source:** the eighth outside pass (T-2079): OR-B39-02
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

Six `podvm run --rm --podvm-tier incus busybox:1.36 ...` at once, of an
image in the store of podvm and not yet in incusd: one run passes; the
others end with `POST /1.0/images: incus refused the call (500): Image with
same fingerprint already exists`, or `POST /1.0/images/aliases ... (409):
Alias "podvm-..." already exists`, exit 125.

## Premise

`incus/run.rs` `ensure_image` read the alias, and imported the image where
the alias was not there, with no lock: each run of the six read "no alias"
and imported. The tarball of a run holds the time of its start in
`metadata.yaml`, so two imports in one second have one fingerprint (incusd
refuses the second: 500) and two in two seconds make two images, whose
second alias incusd refuses (409).

## Approach

A lock of the import of an alias in the store of podvm, and a second look
after a failed import.

## Decision

(1) `podvm_image::Store::try_lock_key` (new): an exclusive `flock` of
`locks/KEY.key.lock`, tried once; a key holds only letters, digits and
`-`. (2) `ensure_image` reads the alias, then takes the lock of
`incus-ALIAS` (a pause of 200 ms between tries, one line where it waits,
and a bound of 30 min, after which it refuses by name), reads the alias
again, and imports only where it is still not there. A holder that ends
frees the lock (the kernel ends the `flock`). (3) A run of another store on
the same incusd has no common lock: after a failed import, the alias is
read again (another podvm made it: success), and where incusd answered
"Image with same fingerprint already exists", podvm makes the alias to the
fingerprint of the bytes that it sent (the SHA-256 of the stream, counted
as the writer writes it), and takes an alias that another podvm made in
the meantime as a success. (4) The writer of the tarball blocks SIGPIPE in
its thread: a reader that went gives EPIPE, not a SIGPIPE that ends podvm.

## Prove

`cargo test -p podvm --bin podvm incus` (`the_class_of_a_failed_import`: one
table of `after_import`). Experiment 434 clause 29. Six parallel first runs
on a private incusd, on beta.38 and on the new binary; two stores at once on
one incusd.

## Done

**Done (2026-11-24).** Reproduced on beta.38 against the private incusd:
six parallel first runs of `busybox:1.36`: one passed, five gave "incus
refused the call (500, error_code 500): Image with same fingerprint already
exists", exit 125. With the fix: six of six give their line and exit 0;
five say "another podvm of this store imports the image ...; this run
waits for it"; incusd has one image of the alias. Two stores at once on the
same incusd (three runs each of `alpine:3.19`): six of six exit 0, one
image. Experiment 434 clause 29: six of six exit 0 with their line, one
image, no instance. `cargo test -p podvm --bin podvm incus`
(`the_class_of_a_failed_import`), `cargo test -p podvm-image key_lock`
(`a_key_lock_is_exclusive_and_takes_only_a_plain_key`). The SHA-256 of the
stream costs one pass over the bytes of an import, in the thread of the
writer.

# T-2082: On the incus tier, an upload of the image that incusd cuts ends podvm with SIGPIPE and no line

**Source:** PodUtils/podrunner#347 ask 2 (COORD-125 of podrunner, a report of a member of the team), podrunner's run `hosted-measure.yml` 45313526131, podvm 0.2.0-beta.38
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

During `podvm create --podvm-tier=incus` of a large image on a hosted
runner (a btrfs pool that filled), incusd closed the socket during the
upload of the image, and podvm ended with exit 141 (SIGPIPE) and no line;
its last line was `podvm: 290 entries were not materialised (Char,
Block)`. Ask 1 of the issue (fewer copies of the image during the import)
is not this entry.

## Premise

podvm sets SIGPIPE to its default action at its start (T-1769), so a write
to a socket that the peer closed ends the process. The upload of
`incus/import.rs` (`pod_incus::Client::import_image`, a chunked body from a
pipe) writes to the socket of incusd in the thread of the runtime. incusd
6.0 writes the upload to `INCUS_DIR/images` first; where that disk is full
it logs `Store image POST data to disk: ... no space left on device`,
answers 500 and closes the connection. The check of T-2078 runs only where
each driver is `dir`, so it gave no line on the btrfs pool.

## Approach

Reproduce on the cloud host: a second private root incusd 6.0.0 whose
`INCUS_DIR/images` is a tmpfs of 120 MiB (made before its start), a btrfs
pool `bt` of 300 MiB as the root disk of the default profile, and
`golang:1.24-bookworm` (823 MiB of tree).

## Decision

(1) SIGPIPE is ignored while the upload runs (`space::NoSigpipe`, which
gives back the action before it): the write gives EPIPE, and pod-incus then
reads the answer of incusd where it sent one. (2) An import that fails with
"no space left on device" in incusd's error, or with EPIPE or a reset of
the connection, gets one more line for each driver: what incusd does, the
free space of `INCUS_DIR/images` with the need of the upload, and the free
space of the mount of the pool of the default profile where podvm can read
it (`space::after_cut`). (3) The writer thread of the tarball already
blocks SIGPIPE (T-2081). (4) Where incusd sends no answer before it closes,
podvm cannot read it: the COORD draft to podcrates asks pod-incus to read
the answer after a failed write of the body.

## Prove

`cargo test -p podvm --bin podvm incus`
(`an_upload_that_incusd_cuts_gives_a_line_not_a_sigpipe`: a stand-in that
closes the connection after the head of `POST /1.0/images`). The
reproduction on the private incusd, on beta.38 and on the new binary.

## Done

**Done (2026-11-24).** On beta.38: `create --name big1 --podvm-tier incus
golang:1.24-bookworm true` on the second incusd ended with 141 and no line;
incusd logged `Store image POST data to disk: write
.../images/incus_build_.../incus_post_...: no space left on device`. With
the fix, four runs of four: `podvm create: incus tier: POST /1.0/images:
incus refused the call (500, error_code 500): write
.../images/incus_build_.../incus_post_...: no space left on device`; with
the line of (2) (the last build, one run), then `incusd has no room for the upload of the image; incusd's images at
.../images have 120.0 MiB free, and the upload needs at least 823.2 MiB;
the storage pool `bt` at .../storage-pools/bt has 219.0 MiB free`, exit 125,
no image and no instance left. The stand-in test pins the line of a cut
with no answer. The test totals and the size are in T-2079.

# T-2083: On the incus tier, `--podvm-init=image` takes "offline" of systemd as final and removes the instance

**Source:** PodUtils/podrunner#349 (COORD-127 of podrunner, a report of a member of the team), podrunner's run `hosted-measure.yml` 45333131256, podvm 0.2.0-beta.38, incusd 6.0.0 with a btrfs pool on a hosted runner
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

On a hosted runner, `podvm run -d --podvm-tier=incus --podvm-init=image`
ended 4 s after the start with `the init of the image is not up:
systemctl is-system-running gives "offline" (exit 1)`, exit 125, and podvm
removed the instance. incusd logged the exec of `systemctl
is-system-running --wait` in the second of the start, and its exit 1 in
the same second. The same instance, started by `incus start`, reached
`degraded`. On a `dir` pool, the same run exited 0.

## Premise

`crates/podvm/src/incus/systemd.rs`, `step` (T-1993), took `running` and
`degraded` as up, `initializing`, `starting` and an error of the bus as
"ask again", and each other answer as final. systemctl gives "offline"
while PID 1 has not made `/run/systemd/system`, and `--wait` waits only in
`initializing` and `starting`, so the first exec after the start can give
"offline" at once. A slow start (the remap of the ids on btrfs) widens the
time in which systemd is not up. A refused exec ended the wait too. The
namespace rung (`initns/join.rs`) already asked again on "offline" and
"unknown" with its own case; the runsc tier asks again on each answer that
is not up; the machine tier uses the code of the namespace rung in the
guest (`podvm guest-init`).

## Approach

Reproduce on the cloud host: a private root incusd 6.0.0 with a btrfs
pool as the root disk of the default profile, and an image whose init
starts systemd late, so that the time of "offline" is long enough to see.

## Decision

(1) `step` takes "offline" and "unknown" as "ask again", for each route
that reads it (incus, the namespace rung, runsc); the own case of the
namespace rung goes. (2) On the incus tier, the wait is a pure state
machine (`Waiter`): a refused exec of an instance in the state Running and
no answer are "ask again"; a refused exec of an instance that is not
running, `maintenance`, `stopping` and another word are final. podvm asks
each half second until the bound. (3) `PODVM_INIT_BOOT_TIMEOUT` sets the
bound, 1 to 3600 s; with no value, 180 s as before (larger than the 60 s
of the ask). Another value is an error with exit 125. (4) On `degraded`,
podvm prints the failed units in one line and continues. (5) Where the
bound passes, the error gives each poll (a run of equal answers once with
its count, at most twelve runs), PID 1 and the failed units, and the
instance stays with the commands that read it and remove it. A final
state removes the instance as before, and its line gives the polls too.

## Prove

`cargo test -p podvm --bin podvm incus::systemd`: one table of the states
(offline, initializing, starting, unknown, running, degraded, maintenance,
stopping, a garbage word, a refused exec of a running and of a stopped
instance, no answer) before the bound and at the bound; the line of the
polls; the values of the variable. A run on a private incusd 6.0.0 with a
btrfs pool, on beta.39 and on the new binary.

## Done

**Done (2026-11-24).** Measured on a private root incusd 6.0.0 with a
loop-backed btrfs pool of 6 GiB as the root disk of the default profile.
The stand-in image is `ubi9/ubi-init` with a `/sbin/init` that waits 4 s
before it executes systemd, so that systemctl gives "offline" in that time
(9 polls by `incus exec` gave "offline", then "running"). beta.39 (the
head before the fix): `the init of the image is not up: systemctl
is-system-running gives "offline" (exit 1)`, exit 125, no instance; the
same line as the report. The new binary: `run -d` exit 0 in 9.4 s, the
command saw `running` and gave exit 7 to `inspect`. With
`PODVM_INIT_BOOT_TIMEOUT=2`: exit 125, `the init of the image did not
finish its boot in 2 s; the polls: "offline" (exit 1) x4, no answer; PID 1
is init; ...; the instance late3 stays for a look (...): podvm rm -f
--podvm-tier incus late3 removes it`, and the instance stayed RUNNING. An
image with a unit that fails: `podvm: --podvm-init=image: systemd of deg1
is degraded; failed units: fail349.service`, exit 0, and the command saw
`degraded`. `PODVM_INIT_BOOT_TIMEOUT=abc`: one line, exit 125, no
instance. The unmodified `ubi9/ubi-init` on the btrfs pool: exit 0 (the
first poll gave the error of the bus, then "running").

# T-2085: On the incus tier, an import of a large image keeps three copies of its tree on one file system

**Source:** PodUtils/podrunner#347 ask 1 (COORD-125 of podrunner, a report of a member of the team), podrunner's run `hosted-measure.yml` 45313526131, podvm 0.2.0-beta.38, incusd 6.0.0 with a btrfs pool on a hosted runner
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

On a hosted runner, `podvm create --podvm-tier=incus` of a snapshot of 85
layers (17.0 GB of blobs, a tree of about 57 GB) on one btrfs (a loop file
of 125.7 GB) that held the podvm store, `/var/lib/incus` and a btrfs pool
needed about 188 GB: the blobs (17), podvm's tree in the store (57),
incusd's upload in its images (57) and the image volume in the pool (57).
The runner has about 136 GB. The ask: an import that keeps at most two
copies.

## Premise

`run::machine::prepare_image` extracted the tree for each tier before the
run; `incus::import::ensure_image` streamed the unified tarball of that
tree to incusd (T-1997: no tarball file), and the tree stayed in the store
after the import. incusd keeps the upload as a file in `INCUS_DIR/images`
and unpacks it into the pool at the first create from the image, not at
the import (measured below: the pool grows after the import ends).

## Approach

Measure the peak of the disk use (`df` each 0.2 s) on a small scale: a
private root incusd 6.0.0 with its `INCUS_DIR`, the store and a btrfs pool
on one loop-backed btrfs, and `golang:1.24-alpine` (a tree of 292 MB, 80
MB of blobs). Three designs: (a) a stream of the layers to incusd with no
tree (flatten the layers: whiteouts, opaque directories, hard links across
layers, the attributes); (b) the tree only for an import, removed after
the upload; (c) the root of the instance as a snapshot of a store
subvolume on one btrfs.

## Decision

(b), with a gzip upload where incusd's images lack room. Why not (a) now:
incusd unpacks the upload at the create, after the import, so with (b) the
tree is gone before the pool grows, and the peak of (a) and of (b) is the
same: the blobs, the upload and one tree. (a) saves the time of one
extraction, but it is a second writer of the semantics of pod-extract
(the containment of each path is pod-extract's today, and incusd unpacks
as root), and podcrates has no capability to flatten layers to one stream
(pod-extract and pod-oci at `v0.82.1`). It is the next step, by a COORD
issue to podcrates. (c) depends on the driver and on one file system.
With (b) alone the peak is two full copies (114 GB with the blobs: 131 GB),
over the 125.7 GB of the loop file of the report, so the upload is gzip
there.

1. `prepare_image` does not extract for the incus tier. `ensure_image`
   asks `import::Tree` for the tree under the lock of the import (T-2081),
   only where incusd lacks the alias. A run of an image that incus has
   needs no tree; the check of an absolute program (T-1823) runs only
   where the tree is there, and podvm in the instance gives the same 127.
2. After the import, also after a failed import, the tree that the import
   extracted goes: the run gives back its own hold, takes
   `Store::try_hold_tree_alone` (the exclusive hold of each record of that
   manifest and its extraction lock, under the index lock), puts the tree
   aside with one rename (`podvm_extract::put_aside`, prefix `.trash-`),
   and removes it after the locks. Where another process holds the image
   (a run, a copy, an extraction), the tree stays. A tree that was in the
   store before the import stays.
3. The upload is gzip (`incus::gzip::Members`) where incusd's images have
   less than three times the tree free, or where podvm cannot read their
   free space; else plain (no CPU). Each block of 2 MiB is one gzip
   member, up to eight threads compress one batch, and the members go out
   in order: the bytes do not depend on the threads, so the SHA-256 of the
   stream (the fingerprint of T-2081) stays. SIGPIPE stays ignored (T-2082).
4. The check of T-2078 counts the new copies (amended there).
5. The writer of gzip and a stream of the layers are not specific to
   podvm: the COORD draft to podcrates asks for both.

## Prove

`cargo test -p podvm --bin podvm incus::` (the members: each size and
each count of threads gives the input back with the same bytes, and a
reader that goes gives EPIPE; the tree of an import against a stand-in
incusd: made for an import only, removed after it and after a refused
import, kept where it was there, plain where the images have room; the
table of the loads). `cargo test -p podvm-image tree_alone` (each holder
of the tree refuses, a fill and another image do not), `cargo test -p
podvm-extract put_aside`. The peak before and after on a private incusd,
and the image volumes of the old path and of the new paths compared by
path, type, mode, owner, size, SHA-256 and attributes. Hosted experiment
475 checks all tree and import assertions of experiment 434 clause 31.

## Done

**Done (2026-11-25).** Hosted Incus run 45621890257 on `7fb9e481`
passed experiment 475 and regressions 471 and 474 against Incus 6.0.0.
The first import flattened 517 entries and left zero store trees. The
cached run reused the alias and read no layers. With the second image,
a native run extracted 520 entries and created one tree. A fresh Incus
import flattened the same 520 entries and retained the native tree at
the same device and inode. All payloads returned 0. All Incus instances
were removed. See [the transcript](../experiments/results/incus-layer-stream.txt).

Partial (2026-11-24). Measured on the cloud host (a private root incusd 6.0.0,
`INCUS_DIR`, the store and a btrfs pool on one loop-backed btrfs,
`golang:1.24-alpine`, a tree of 292 MB, 80 MB of blobs; the peak is over
the use after the pull):

| btrfs | binary | upload | exit | peak over the blobs |
| --- | --- | --- | --- | --- |
| 4 GB | before (`fa528278`) | plain, 271 MB | 0 | 852 MiB (tree, upload, volume) |
| 4 GB | after | plain, 271 MB | 0 | 565 MiB (upload, volume) |
| 1000 MB (817 MB free) | before | plain | 125 at the create (incusd's pool full) | 838 MiB |
| 1000 MB | after | gzip, 101 MB | 0 | 394 MiB (gzip upload, volume) |

The create with the fix took 18.9 s on the small btrfs (gzip on 4 CPUs)
and 9.2 s plain on the large one; before, 9.4 s. The image volumes of the
old path, of the plain path and of the gzip path have the same 16,716
entries with the same mode, owner, size, SHA-256 and attributes; only
`/.podvm/podvm` differs (the binary). A run with no tree in the store took
the image from incus and ran `go version`; `/no/such` gave 127 from podvm
in the instance. For the report's image the estimate is: blobs 17 GB, the
tree 57 GB during the upload with the gzip of about 21 GB (the ratio 2.7
of the measure; an estimate), then the volume 57 GB with the upload: a
peak of about 95 GB, where 188 GB were needed. The gzip runs at about 90
MB/s on 4 CPUs (an estimate from the time of the upload): about 11 min
for 57 GB (an estimate).

Experiment 434 (`PODVM_434_MIRROR=1`, the incusd of route A,
`experiments/results/incus-tier.txt`): each clause matches but clause 23
(the metrics of incusd, the known fault of T-2076). Clause 31: the import
leaves 0 trees, a run from incus extracts none, a native run extracts 1,
and an import from that tree keeps it. Clause 21 (a tree that was there):
a growth of 2.37 times the tree, as before. Clause 27: the same refusal
(16.2 MiB on a pool of 8 MiB). `cargo test --workspace --no-fail-fast`:
1,162 passed, 0 failed (97 test binaries). `cargo check --target
aarch64-unknown-linux-musl --workspace` passes. The release `podvm` is
9,197,784 bytes (9,152,728 before).

Remaining (1) is done. PodUtils/podrunner#347 closes with hosted run
45521073386 on `4fc871c` (`v0.2.0-beta.40`, `place=btrfs`, `full=all`).
The import took 1752 s. The btrfs pool held 102.79 GB of 129.17 GB, and
the instance booted and ended with exit 0. Run 45521078992 also passed
with `place=store-root`. The controlled low-space refusal of T-2078
still needs a hosted run.

Partial (2026-11-25). The take of podcrates `v0.84.0` replaces the local
gzip writer with `pod_gzip::Members`. Podvm keeps the selection of plain
or gzip and its test of the gzip upload against a stand-in incusd.
`cargo check --locked --workspace --all-targets` passes.
`cargo test --locked -p podvm --bin podvm incus::` passes 44 tests.
The import takes `pod_extract::flatten_with` (PodUtils/podcrates#260,
the answer to #657). It measures file bytes and inodes in a diskless pass
and checks the pool before it streams the unified archive. The tree path
serves images that require extraction. The same change reads the cut
marker of a response that pod-incus truncated. In the worker checkout,
`cargo test --locked -p podvm --bin podvm incus::` passed 45 tests.
Hosted run 45619039653 on `6bb0ae96` passed the first version of
experiment 475 against Incus 6.0.0. It proved the fresh import, cached
run and empty store. The later run above also proves native tree
creation and retention.

# T-2086: On a hosted runner with cgroup v2, `inspect` of an ended incus instance gives no peak memory and no OOM kill of a child

**Source:** PodUtils/podrunner#350 (COORD-128 of podrunner, a report of a member of the team), podrunner's run `runner-image.yml` 45359834173, podvm 0.2.0-beta.39, incus of apt, cgroup v2, a hosted `ubuntu-24.04` runner
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

On a hosted `ubuntu-24.04` runner (incus of apt, cgroup v2), after the
command of `podvm run -d -i --podvm-tier=incus --podvm-net none ...` ends
by itself: a load of four processes that burn CPU gives `CpuSeconds` 6
(the shell's `times` counted 6.92 s), but `PeakMemoryBytes` is `-`
("incusd gave no PeakMemoryBytes of the instance"); `dd` of 1 GiB under
`--memory 256m` exits 0 after the kill of the child, `PeakMemoryBytes` is
`-` and `OomKills` is 0. The cloud host of podvm has cgroup v1 (hybrid),
where experiment 434 clause 26 gives each value (T-2076, T-2077).

## Premise

T-2076 measured only cgroup v1. podrunner asks: (1) check on a hosted
runner that `/.podvm/usage` is written and read also after a short run
that ends by itself; (2) count an OOM kill of a child of the command (not
of the init) in `OomKills`; (3) say whether the peak is `memory.peak`
(the highest memory of the instance) or a sample. The text "incusd gave
no PeakMemoryBytes" is the line of a running instance, so the read of the
file of a stopped instance may not take place, or the file may lack the
peak under cgroup v2 (the view of cgroup2 in an instance of incus, the
place of PID 1 in it, `memory.peak` at the root of a cgroup namespace;
podcrates `v0.82.1` `pod_hostprobe::usage` takes cgroup2 where
`memory.events` opens).

## Approach

Reproduce on cgroup v2: `kvm.yml` or a new job of a workflow on a hosted
runner with incus of apt (the cloud host has cgroup v1), with
`inspect --verbose` and the file `/.podvm/usage` pulled after the end.
Then fix the read or the meter, and add the case to experiment 434.

## Decision

(2026-11-24, a call of the session) The proof on the hosted runner is
experiment 471, not experiment 434: 434 is the lane of route A (an incusd
as root of a user namespace, with a cgroup v1 directory for each
controller), and podrunner's hosted runner runs the system incusd of apt,
which 471 uses. 434 stays the proof on the cloud host (cgroup v1), and
passes with the change.

## Prove

`PODVM_434_MIRROR=1 sh experiments/434-incus-tier.sh` exits 0 on a hosted
runner with cgroup v2 (a job of a workflow), with clause 26 extended by the
two cases of the problem: `PeakMemoryBytes` near the truth, and
`OomKills` 1 for the OOM kill of a child.

## Done

**Done (2026-11-24).** The cause: on a hosted `ubuntu-24.04` runner (Linux 7.0, cgroup v2, incus 6.0.0 of apt), the AppArmor profile of incus allows a cgroup mount only under `/sys/fs/cgroup`. The init's mount at `/.podvm/.meter` failed with EACCES for cgroup2 and for each cgroup v1 hierarchy, and `/.podvm/usage` held each value as null with these reasons. podrunner's CPU time came from its sample of a running instance (incusd's state), up to one read before the stop: 6 s against 6.92 s of the shell. Measured in `kvm.yml` 45381917515 (job `incus`, new; experiment 471, new) on `4102518`: `usage - - - 0` for both cases, and the kernel log `apparmor="DENIED" operation="mount" ... name="/.podvm/.meter/" fstype="cgroup2"` under the profile `incus-use471_`. The fix (`88e1a0d`): `incus::usage::Meter::open` also opens the meter of the cgroup mounts that LXC made in the cgroup namespace of the instance (`incus::usage::mounts::Mounted`: a `cgroup2` or `cgroup` mount of mountinfo whose root is `/`, the octal escapes undone, the last line of a kind, `statfs(2)` of each mount point as the check), and takes the meter that reads more values (`incus::usage::better`; the init's own mount on a tie). The reasons of the failed mount stay in the record. Table tests `the_cgroup_mounts_of_the_instance_come_from_mountinfo` and `the_meter_that_reads_more_values_serves` (`crates/podvm/src/incus/usage_tests.rs`). Proof: `kvm.yml` 45384508724 on `88e1a0d`, experiment 471, "THE RECORD OF THE STOP HOLDS ON CGROUP V2" (`experiments/results/incus-usage-v2.txt`): a load of 64 MiB and four busy processes, which the shell counted at 13.22 s, gives `13.270 136134656 0 0`; podrunner's payload under `--memory 256m` (the kernel kills the child `dd` in `/lxc.payload.oom471`) gives `0.160 268435456 1 0`; the client of incus reads the same values from `/.podvm/usage`; a running instance gives `Running 0.754 - 0 -` (incusd 6.0 gives no peak on cgroup v2). Experiment 434 on the cloud host (cgroup v1, route A) passes with the change, "THE INCUS TIER RUNS"; clause 26 gives `3.375 135958528 0 0` and `0.447 33554432 1 137`. The answers to the three asks: (1) yes, on the fix; (2) the count is `oom_kill` of `memory.events` of the cgroup of the instance, which counts a kill of any process of the instance; (3) the peak is the high mark of the kernel for that cgroup (`memory.peak`, or `memory.max_usage_in_bytes` of cgroup v1), not a sample; it includes the page cache and the kernel memory that the cgroup is charged. The mount reader is asked of podcrates as #659 (COORD-243).

# T-2093: `podvm update --podvm-tier=incus NAME` changes the memory, CPU and process limits of a running instance

**Source:** PodUtils/podrunner#354 (COORD-132 of podrunner, from a member of the team, 2026-11-25; podrunner tasks 487 and 658)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

podrunner keeps warm incus instances: an instance boots before a job and
waits for one claim. An offer can ask for less memory, CPU or processes
than the kind gives (podrunner's ruling "apply offer values", its task 198).
podvm has no verb that changes the limits of a running instance: the row
`update` of the parity table is `None` ("there are no resource limits to
update"). So a warm instance serves only an offer whose limits are at or
above the limits of its kind; other offers start a cold instance. Nothing
in podrunner is blocked.

## Premise

incusd applies `limits.memory`, `limits.cpu` and `limits.processes` of
a running container live (`PATCH /1.0/instances/NAME`). `run` already
writes these keys at the create (`incus::run::apply_limits`, T-1897,
T-1964). The behaviour on cgroup v1 (the cloud host) and on cgroup v2 (a
hosted runner, the job `incus` of `kvm.yml`) is not measured.

Incus 6.0 merges the supplied `config` keys in a synchronous PATCH. The
endpoint checks `If-Match` under the instance operation lock. The
pod-incus client at `v0.84.0` has no public method for this call.

## Approach

Add `update` for the incus tier only: `--memory`, `--cpus` and
`--pids-limit` with the parsers of `run`; a PATCH of the three keys; then
read the instance back and exit 0 only where each key holds, else exit 125
with one line that names the key that does not hold. Each other tier and
each other flag refuses by name. Answer podrunner with a COORD issue `(to
podrunner)` when it is in a beta.

## Decision

Podcrates `v0.85.0` provides `Client::instance_with_etag`,
`patch_instance_config` and a typed 412 error (#664, T-2097). The call
sends `If-Match`, reports a conflict without resending the update,
and reads back each requested key. Podrunner uses cold instances for
offers with lower limits until podvm releases the update.

## Prove

`cargo test -p podvm --bin podvm incus::` passes with a table test of the
flags against the keys and a stand-in incusd that refuses one key. An
experiment on the job `incus` of `kvm.yml` (cgroup v2): `run -d` with
`--memory 512m`, then `update --memory 256m`. Incus config and the
guest cgroup show 256 MiB. The init PID and the running Incus tier
reported by `podvm inspect` stay the same.

## Done

**Done (2026-11-26).** Hosted Incus run 45735495867 on `9e49c275`
passed experiment 479 with Incus 6.0.0 and cgroup v2. Memory changed from
512 MiB to 256 MiB, `pids.max` from 128 to 64, and CPU affinity from two
CPUs to one. Config and kernel values matched at each stage. The
container stayed running with host init PID 8738. The experiment removed it
at exit. The stream, usage and root quota checks also passed. See
[the live-limits transcript](../experiments/results/incus-live-limits.txt).

The command `podvm update --podvm-tier=incus` uses the `run`
limit parsers and refuses other tiers and flags. It sends one ETag-guarded
PATCH for a running podvm container and verifies its identity and the
requested limits on read-back. A conflicting ETag returns 125. The
worker passed 47 Incus release tests, CLI contracts and CLI smoke cases.
Run 45734572732 stopped before the update when the Incus `query` CLI
refused the global `--project` flag. Run 45735495867 uses the query URL.

# T-2094: The saved state of the machine tier serves a run with `--podvm-channel` and `--pids-limit`

**Source:** PodUtils/podrunner#355 (COORD-133 of podrunner, from a member of the team, 2026-11-25; podrunner tasks 487 and 659)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

`state::refusal` (`crates/podvm/src/machine/guest/state.rs`) refuses a
saved state for `--podvm-channel` (with `--podvm-sealed`), `--pids-limit`
and `--podvm-engine`. Each microvm unit of podrunner has a channel, and most
have a pids limit, so each guest boots from the start (about 30 s,
podrunner's measure) and does not take the start from a state of T-2008
(1.3 s to 1.9 s under TCG, experiment 468). podrunner keeps warm units in
the meantime; nothing in podrunner is blocked.

## Premise

podrunner asks: the template guest carries the port of the channel, and
the job carries the pids limit; the host dials the socket for each stream,
so the socket of the run can come with the job. Each run stays a fresh
guest of a state that ran no job, with its own seed and time (call C27,
Q10 of `docs/decisions.md`). Not checked: whether the device of the
channel can be in the saved guest shape, and where the guest applies the
pids limit after the load.

## Approach

Read the channel and the pids path of the guest script. Make the channel
device part of the guest shape of the fingerprint (no host path in the
state), give the socket of the run to the host side after the load, and
send the pids limit in the job frame; the guest sets it before the
command. Keep `--podvm-engine` refused. Answer podrunner with a COORD issue
`(to podrunner)` when it is in a beta.

## Decision

-

## Prove

`cargo test -p podvm --bin podvm state` passes with a table test of
`state::refusal` with the new shapes. `python3
experiments/473-machine-state-channel.py` under TCG checks one save and two
loads. Each channel carries a stream both ways. The run's process limit,
clock and seed hold in the guest.

## Done

**Done (2026-11-25).** The guest shape includes a channel device when the
run has `--podvm-channel`. The fingerprint uses a fixed device path. The
host starts each run's relay after the save or confirmed restore. The
guest applies the channel port and process limit from the job frame.
Sealed and engine requests take a fresh boot.

Experiment 473 passed with QEMU 11.1.3 under TCG as uid 1000 on the
9,488,600-byte static build. One 1,262 MiB state saved in 2.8 s. Three
jobs used distinct host sockets and guest ports. The two loads saw
`pids.max` of 64 and 96 and used the same boot ID. Each job saw a current
clock and different random bytes. All three jobs and the experiment
exited 0, and each emulator ended. The transcript is
`experiments/results/machine-state-channel.txt`. Send podrunner the beta
tag when the release gate passes.

# T-2099: The bytes that a payload reads through each volume, in `--report`

**Source:** PodUtils/podrunner#359 (COORD-135 of podrunner, from a member of the team, 2026-11-26; podrunner task 649, githome G-19 and G-20)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** partial

## Problem

podrunner's `run-report.v1` gives `cache_read_bytes` as unknown for a job
with a cache. podrunner asks for the bytes read through each volume of a
run, keyed by its guest path (`/podrunner-cache` first), on the machine
tier (a 9p volume) and on the incus tier (a `disk` device). A measured
zero must differ from an unknown count. podrunner asks for the
feasibility and the limits of the counter before it selects the field.

## Premise

Read in the code on 2026-11-26 (`5377e4a`):

* Machine tier: each `-v` is `-virtfs local,...,security_model=none` of
  QEMU (`machine/guest/vol.rs`), mounted in the guest with
  `trans=virtio,version=9p2000.L,msize=262144` and no `cache=`. The 9p
  default is `cache=none`: the guest keeps no page cache for the volume,
  so each read of the payload is a 9p read that QEMU serves.
* QEMU serves each 9p device in its own process and threads, shared with
  the block devices. QMP gives no counter for a 9p device. The trace
  events of 9p carry the request tag, not the device. `/proc/PID/io` of
  QEMU sums each device, the network and the monitor. The `proxy` fsdev
  (an outside 9p server) left QEMU in 8.1. So no counter of a volume
  exists on this tier today.
* Incus tier: each instance is a container (`incus/update.rs` refuses any
  other kind), and a volume is a `disk` device, a bind mount of the host
  directory. The kernel of the host serves each read; no process is in
  the path. `io.stat` of the cgroup counts reads of a block device that
  miss the page cache, for each device and not for each directory. Two
  volumes on one file system are not separable, and a read from the page
  cache counts nothing.
* podcrates `v0.85.0` has no 9p server, no FUSE server and no counter of
  a volume (`codegraph.py similar`, 2026-11-26).

## Approach

1. Answer the feasibility first (COORD issue `(to podrunner)`), with the
   routes and their limits. Wait for podrunner's choice of the route and
   the field.
2. The recommended route: a counting pass-through file system that podvm
   serves in the guest (the machine tier, the init of the guest is root)
   and in the container (the incus tier, with the `unix-char` device
   `/dev/fuse` that `--podvm-init=image` already adds): mount the 9p or
   bind source at a hidden path, serve the guest path through FUSE with
   direct I/O, and count the bytes of each READ reply for each volume. The
   count is then the bytes that the payload read through the volume; no
   cache in the guest hides a read. A FUSE server is not in podcrates:
   ask podcrates first (`AGENTS.md`, section 2a).
3. The other route, for the machine tier only: one `virtiofsd` for each
   counted volume and its `/proc/PID/io`; it needs a pinned static
   `virtiofsd`, a shared memory backend, and a saved state (call C27)
   that keeps the device.

## Decision

Pending podrunner's choice of the route and the field (PodUtils/podrunner#359).

## Prove

A table test of the counter against each kind of volume (rw, `:ro`, a
volume with no reads). A run on the machine tier and a run on the incus
tier (the job `incus` of `kvm.yml`) with two volumes, one `:ro`: the
payload reads N bytes from the first and M bytes from the second, and
`--report` gives N and M for each guest path, and a null for a volume
whose count is unknown.

## Done

**Partial (2026-11-26).** The feasibility answer is COORD-255 (#672). Remaining:
the route and field of podrunner, the counter, the proof.

# T-2103: A writable host volume that the host user can remove, on the machine and incus tiers

**Source:** PodUtils/podrunner#371 (COORD-143 of podrunner, from a member of the team, 2026-11-26; podrunner task 648)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

podrunner mounts its job cache (`/podrunner-cache`) in microvm guests and
incus instances read-only only. On the machine tier the 9p share uses
`security_model=none` and the 9p2000.L default `access=client`: the image's
user writes only where its uid is the host uid. On the incus tier the
instance writes files as ids of its map, so the user of podrunner cannot
remove them under a 0755 directory; with `security.idmap.isolated` a later
instance cannot write them either. `shift=true` lets the root of the
instance write as host root.

## Premise

podrunner asks: (1) the machine tier: a volume mode with
`security_model=mapped-xattr` (and `fmode=0644,dmode=0755` for files that
the host makes), for `rw` and `ro` of one directory, so the guest keeps its
owner and mode in xattrs and the host user owns each file; (2) the incus
tier: a way for the host user to remove what an instance wrote in a volume
with the map kept, preferably a removal through incusd (for example a
`podvm volume rm`, or a cleanup run in a short instance with the same map)
over a map of the caller's uid into the instance.

## Approach

Machine tier: a mode of `-v` (or a variable) that gives `-virtfs
local,security_model=mapped-xattr,fmode=0644,dmode=0755` and mounts the tag
with `access=any` or the access that the guest's owners need. Incus tier: a
removal of a volume's content through a short instance with the same map,
named by a verb. Name the version of each in the answer.

## Decision

Machine tier: a mode of `-v`, beside `ro` and `overlay` (T-2101):
`-v HOST:GUEST:mapped` and `-v HOST:GUEST:mapped,ro`. A variable would set
the model of each volume of a run; the parity table and the help already
give each mode of a volume as an option of `-v`. The share is an `-fsdev
local,...,security_model=mapped-xattr,fmode=0644,dmode=0755[,readonly=on]`
with a `virtio-9p-pci` device: QEMU's `-virtfs` does not pass `fmode` and
`dmode` to its file system device (QEMU 11.1.3 made the files 0600 and
0700). The guest mounts the tag with `access=client` (the 9p2000.L
default, now explicit): the guest kernel checks each access against the
owner and the mode of the `user.virtfs.*` attributes, so a user of the
image acts as its own uid, and the host user owns each file. podvm refuses
the mode by name where the file system of HOST takes no user attribute (a
probe write of `user.podvm.probe`, removed again; for `ro` a read that
gives `ENOTSUP`), where the kernel has no 9p module, on a saved state, on
each other tier and rung, with `overlay`, and for a host file.

Incus tier: a removal through incusd, `podvm volume rm --podvm-tier=incus
HOST...`, with the map kept and no id of the caller in a map (podrunner's
preference over `raw.idmap`). Each run of the incus tier with a writable
volume records incusd's `volatile.idmap.next` of its instance (one range
for the uids and the same for the gids) in
`<store>/incus/volumes/HASH.map` (version `v1`). `volume rm` reads the
records of HOST, of a directory under it and of one above it, and for each
map creates an instance with no image (`source: none`),
`security.idmap.isolated=true` with that `security.idmap.base` and
`security.idmap.size` (incusd takes a set base as it is), no NIC, HOST as
a disk device and podvm pushed as its one file. `podvm guest-volume-rm`
there removes each entry that the root of the map can remove (with
`pod-extract`'s `remove_at`: no link followed), and the instance goes. Then
podvm, as the caller, removes HOST and the rest. HOST must be a directory
of the caller, not a link, not `/`, not the home directory or above it,
with no mount point at or under it. A host directory that no run of the
store recorded is removed by the caller alone, and a failure names the
missing record. No call of pod-incus was missing.

## Prove

A `run -d` with a writable volume where the image's user (a uid other than
the host's) writes a file; the host user then removes the directory with no
root; on the machine tier the next guest reads the file with its owner and
mode.

## Done

**Done (2026-11-26).** Machine tier: `lifecycle::volume::mode` (`Mode::Mapped`), `run::overlay::refuse_mapped`, `machine::guest::vol` (`argv`, `check_mapped`, `probe_xattrs`, `MAPPED_OPTIONS`, the `:mapped` word of `guest-9p`), the refusal of a saved state, the help of `-v` and the parity row. Incus tier: `incus::volmap` (the record and `note` after each create of `run`, `run -d` and `create`), `incus::volume` (`volume rm` and `guest-volume-rm`), the parity rows of `volume` and `volume rm`, and the line of `podvm --help`. The tests: `the_options_of_a_volume_give_one_mode` (mapped with rw, ro, z; with overlay a conflict; a host file refused), `a_mapped_volume_keeps_the_owners_in_attributes`, `the_probe_of_a_mapped_volume_leaves_no_attribute`, the saved-state table, `the_removal_stays_in_the_callers_own_directory`, `a_mount_under_the_directory_refuses_the_removal`, `the_map_of_an_instance_is_one_range_from_id_0`, `the_record_of_the_maps_reads_back` and `the_guest_pass_removes_each_entry_and_follows_no_link`. Experiment 488 (`experiments/488-volume-removal.py`) as root, each podvm as uid 1000 with a private store, the machine tier under TCG and a private incusd 6.0.0 (`experiments/results/volume-removal.txt`): 12 clauses in 12 pass. A guest user of uid 1001 writes a file of 0640 and a directory of 0700 in `-v H:/data:mapped`; on the host they belong to uid 1000 with 0644 and 0755 and `user.virtfs.uid` 1001; a second guest with `mapped,ro` sees uid 1001 and the modes, uid 1002 cannot list the directory, and a write fails with EROFS; uid 1000 removes them with `rm -rf`. On the incus tier, with `security.idmap.isolated=true` in the default profile, two `run -d` instances write as host uids 1066537 and 1132073; uid 1000 gets EACCES; the record holds the two maps; `volume rm` removes H2 in 1.8 s with two instances (the run on the merge with `main` at 04d8e00), and no instance and no record stay. `volume rm` refuses `/`, the home directory, a link, a file, a directory of root and a call with no tier at 125. The cleanup left no instance, image, incusd, dnsmasq or `incusbr0`.

# T-2109: Machine-tier records ignore `PODVM_STORE`, so `inspect` and `wait` cannot find them

**Source:** PodUtils/podvm#511 (the external QA of `0.2.0-beta.31`), moved out of [T-1954](machine.md) on 2026-12-01
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

The records of a detached guest, the copy of QEMU and the base caches go under `$HOME` where `PODVM_STORE` is set. `ps` lists the records from there, and `inspect` and `wait` cannot find them.

## Premise

T-1954 traced the item in the code on 2026-11-24 on `0.2.0-beta.40`. T-2042 made `inspect` and `wait` find a record by name or id.

## Approach

One rule for each place of the machine tier: its own variable, else the store of podvm-image.

## Decision

The sockets of a machine stay in `XDG_RUNTIME_DIR`, because of the 108 bytes of `sun_path`.

## Prove

`cargo test -p podvm-windows places` passes the table test `each_file_of_the_machine_tier_goes_where_the_variables_say`.

## Done

**Done (2026-11-27).** Commit `42869bdb` (T-2100, OR-B41-02): `podvm_windows::places` puts the copy of QEMU, the records, serial logs and pid files of each machine, and the base caches in the store (`Store::configured_root`: `PODVM_STORE`, else `XDG_DATA_HOME/podvm`, else `HOME/.local/share/podvm`), each after its own variable. The table test `each_file_of_the_machine_tier_goes_where_the_variables_say` holds the rule. As uid 1000 with a home of mode 555 and a private store, `doctor` and `ps -a` gave no error of the home. Not released: it ships in the beta after `0.2.0-beta.41`.

# T-2110: Persistent data disks, a crash-consistent stop and a balloon on the machine and incus tiers

**Source:** PodUtils/podvm#712 (the owner, 2026-11-28)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** partial

## Problem

The machine tier cannot attach a second persistent ext4 disk that `/podvm-init` mounts before systemd starts as PID 1. `stop` does not freeze the file systems before the poweroff. An idle guest does not give free memory back to the host. A detached guest has a bound of 24 hours and no persistent `create`, `start`, `stop` and `restart`. A `:mapped` volume is refused with a saved state.

## Premise

The issue gives the requirements and the acceptance criteria: `--disk HOST:GUEST[:ro]` and `podvm disk create`, `stop --sync` with `FIFREEZE`, `export-stream` with no host mount, `virtio-balloon` with free-page reporting, and the persistent lifecycle. Related: #539 ([T-1954](machine.md)), #680 and #705 (the ext4 writer, [T-1994](machine.md)), #596, #676, #576.

## Approach

One change for each requirement of the issue, in its order. Each one is proved on `kvm.yml` or under TCG.

## Decision

-

## Prove

The five acceptance criteria of PodUtils/podvm#712 pass on `kvm.yml` or under TCG.

## Done

**Partial (2026-12-10), the data disk.** Requirement 1 of the issue, on the machine tier. `podvm disk create NAME|PATH --size SIZE [--fs ext4]` (`crates/podvm/src/disks.rs`) writes a sparse file (mode 0600, in whole blocks of 4096 bytes, 64 MiB to 16 TiB less 4 KiB, the rule `DISK_SIZE` of `number.rs`) with an empty ext4 file system of `pod_guest::ext4::write_empty` (label `podvm-data`): no `mkfs`, no root, no mount on the host. A NAME is `disks/NAME.img` under the root of the store; a PATH (a word with a `/`) is a new file of the caller. The host must have SIZE bytes free; a file that is there already is refused. `podvm disk ls [-q]` lists NAME, SIZE, USED and IN USE; `podvm disk rm NAME...` removes a disk of the store under its exclusive lock, refuses a disk in use and a PATH. `run --podvm-tier=machine --disk SRC:GUEST[:ro]` (`machine/guest/data.rs`): before the boot, the host checks each disk (a regular file, not a link, of the caller, that others cannot write, at least 64 MiB, with the ext4 magic; for a writable disk the free space of the host for each block that is not on the host yet) and takes its lock (`pod_core::lock::FileLock`, exclusive to write, shared for `:ro`) until the emulator ends. Each disk is a `virtio-blk-pci` with the serial `podvm-dataN` (`cache=writeback`, `werror=report`; `:ro` is `snapshot=on`, so the file does not change and a dirty journal replays into the snapshot). The plan `/podvm/data-disks` of the initramfs (`SERIAL ro|rw GUEST`) goes to `podvm guest-root`, which mounts each disk by its serial at GUEST after the root is up and before it execs `/podvm-init` or the init of the image (systemd as PID 1); a disk that does not mount ends the run with 125 and one line. Each refusal is one line and exit 125: a guest path that is not absolute or has an empty, `.` or `..` part, two disks at one path, more than 8 disks, one file twice, a disk of the store that is not there (with the command that makes it), a disk that another run holds, a file that is no ext4 disk of the caller, a guest with its root in the initramfs (`--podvm-engine`, `PODVM_MACHINE_ROOT=initramfs`, a foreign guest), each other tier (the cell `rrrrnrrr` of `parity::flags` and the drift test), and a saved state (`state::Asks::data`). Tests: `the_value_of_disk_gives_one_spec_or_one_refusal` (20 values), `the_emulator_rows_of_a_disk_hold_its_mode_and_serial` (rw, ro, a comma), `the_plan_of_the_mounts_reads_back_in_the_guest`, `the_disks_of_a_run_clash_by_path_and_by_count`, `a_saved_state_refuses_a_data_disk`, `a_disk_file_is_checked_and_locked_before_the_boot`, `the_words_of_disk_give_one_command_or_one_exit_code` (26 rows), `a_disk_of_the_store_goes_from_create_to_rm`, and the rows of `--disk` and `--size` in the tables of `run::flags_tests` and `number::tests`. Evidence (the cloud host, root, no `/dev/kvm`, TCG, the release build of this change, a new `HOME`, the store copy of QEMU 11.1.3 and the podos kernel that the run fetched): `podvm disk create d1 --size 64M` printed `d1` (28 KiB on the host); `podvm run --rm --podvm-tier=machine --disk d1:/data mirror.gcr.io/library/alpine:3.20 sh -c 'echo hi > /data/f; mount | grep /data'` printed `/dev/vdb on /data type ext4 (rw,relatime)`, exit 0 in 10 s with the fetches; a second run printed `hi` (4 s); with `d1:/data:ro` it printed `hi`, `/dev/vdb on /data type ext4 (ro,relatime)` and `sh: can't create /data/g: Read-only file system`, exit 1, and the SHA-256 of the file did not change; a run with `:ro` beside a run that wrote the disk, and beside a guest of `run -d`, exited 125 in 0 s with `another run uses it: a disk has one writer, or readers with :ro only`, `podvm disk ls` said `yes`, and `podvm disk rm d1` exited 125 with `is in use`; after `podvm rm -f` of the guest of `run -d`, a run read what it wrote; a run with a PATH disk at `/state` and `d1:/data:ro` mounted `/dev/vdb` rw and `/dev/vdc` ro; `ghcr.io/pkgforge-dev/archlinux:latest` with `--podvm-init=image --disk st:/state` printed `PID1=systemd` and `/dev/vdb ext4 rw,relatime` (38 s), and a second run with `:ro` read the file and got `Read-only file system` (12 s); `podvm disk rm d1` printed `d1`. No emulator stayed after a run (`pgrep -a qemu`), and the directories of the runs went. Remaining: requirement 1 on the incus tier, a qcow2 disk, a disk on a guest with its root in the initramfs, the bind-submounts of the issue (`/state/workspace -> /workspace`), the acceptance criterion 1 (Debian 13, SQLite WAL stress, `overlay2` on `/state/docker`) on `kvm.yml`; requirement 2 (`stop --sync` with `FIFREEZE`, `export-stream`), requirement 3 (the balloon: T-2123 took the device), requirement 4 (the persistent `create`, `start`, `stop`, `restart` with no bound of 24 hours, `:mapped` with a saved state). The disks of a box (T-2306) and `rm --keep-data`, `volumes` and `rebuild` (T-2310) take this disk since 2026-12-10.

# T-2111: `--user`, a multiplexed `exec` with a pty, and host-to-guest forwarding on the machine and incus tiers

**Source:** PodUtils/podvm#713 (the owner, 2026-11-28)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** open

## Problem

The machine and incus tiers refuse `--user` and the `USER` of an image. `exec` on the machine tier serves one client with no input and refuses `-t`; `exec` on the incus tier has no `-t`. Under `--podvm-net none` the host cannot reach a port of the guest.

## Premise

The issue gives the requirements and the acceptance criteria: the user identity, a multiplexed channel with live input, `-t` and `SIGWINCH`, `--podvm-expose` and more than one `--podvm-channel` with `--add-host`, and a loopback-only `hostfwd` where a NIC is on. Related: #510, #576, #578, #584, PodUtils/podrunner#371.

## Approach

One change for each requirement of the issue, in its order.

## Decision

-

## Prove

The four acceptance criteria of PodUtils/podvm#713 pass on `kvm.yml` or under TCG, and on an incusd.

# T-2112: A trusted host rung and own-kernel rungs (PVM, UML, WASM), each with its measured cost

**Source:** PodUtils/podvm#715 (the owner, 2026-11-28)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** partial

## Problem

podvm has no rung that runs a trusted image as the host itself (`--podvm-tier host`), and no rung that runs the operator's own kernel without hardware virtualisation faster than TCG (PVM, UML). No rung reports its cost.

## Premise

The issue gives the measurements of one host, the requirements and the acceptance criteria, and its own limits (`wasm` is a placeholder that needs research). Related: #714 ([T-2113](enter.md), the `isolation_grade`), #580, #602 (UML), T-1740 (the cost measure), PodUtils/podos#1.

## Approach

`--podvm-tier host` first, then `pvm` and `uml` in ladder order after `machine` with KVM, then the cost report of each rung. `wasm` starts as a study.

## Decision

-

## Prove

`podvm run --podvm-tier host IMAGE true` on a root host runs, `podvm probe --json` then reports the host grade, and the four acceptance criteria of PodUtils/podvm#715 pass.

## Done

**Partial (2026-12-02).** `--podvm-tier=pvm` (wip/pvm-rung, a port of the outside proof of concept of 2026-12-02 by "kage", reworked): the machine tier boots a PVM host kernel under TCG (`-M pc`, `-cpu max`, `no5lvl pti=off`), and before the payload `podvm guest-pvm` loads `kvm_pvm` and its `modules.dep` dependencies, checks that `/dev/kvm` makes a VM (the leg of `pod-hostprobe`) and that `/sys/module/kvm_pvm` is there, and prints a marker with the nonce; no marker, no exit 0. The kernel and modules come from `PODVM_PVM_KERNEL` and `PODVM_PVM_MODULES` (an unpacked `linux-image-7.3.6-podos-pvm` of PodUtils/podos release `kernels-20261202-656c3b3` is the shape of the tests) or from the image. The grade of the run is `emulated_vm` (the outside version graded it `pvm_vm`, which is the grade of a guest on that node, not of the run); `--report` adds `machine.guest_kvm` `kvm_pvm`, and `probe --json` has `tiers.pvm`. Unit tests: the emulator line, the loader, the marker, the accelerator, the caller and image routes, and the refusals. Merged in `851f5b1e`. On the session's host (no `/dev/kvm`, no VMX or SVM), with the podos 7.3.6 host package: the gated boot (`PODVM_PVM_IT=1`, `machine::guest::pvm_host::tests::the_pvm_boot_gives_the_guest_a_dev_kvm_of_kvm_pvm`) passed (1 passed, 6.11 s), and `podvm run --podvm-tier=pvm` exited 0 in 9 s with `/dev/kvm` 10,232 and `kvm_pvm` in the guest, `grade emulated_vm` and `guest_kvm kvm_pvm` in its report. The cost of a PVM guest against the TCG instance (2 sets of 3 runs, static QEMU 11.1.3, host load 2 to 21): `getppid` 37 to 44 times, fork 17 to 24, page fault 14 to 18, pipe 19 to 28, a CPU loop 1.2 to 1.4, gzip 1.5 to 1.6, HTTP 6.8 to 8.5. QEMU 8.2.2 gave no output from the PVM guest in 826 s. The cause is QEMU's flush of its whole TLB at each CR3 write ([T-2129](machine.md)). Remaining: its measured cost (T-1740); `run -d`, `exec`, `-t` and the network on the tier; the `isolation_grade` of a detached machine in `inspect` (T-2113); the `host` rung; `uml`; `wasm`; and the four acceptance criteria of PodUtils/podvm#715.

**Amended (2026-12-09), the owner's measurements.** PodUtils/podvm#715 (comment of 2026-12-09): the owner measured the UML rung after the seccomp series of PodUtils/podos#36 (podos 0014-0033; `uml-smp` 7.3.7, `transparent_hugepage=always`, the memory file on a `huge=always` tmpfs, `ncpus=1`, `mem=2G`) against gVisor systrap (gvx v0.36) and native on a Google Colab CPU runtime (2 vCPU Xeon 2.20 GHz, COS 6.6, no `/dev/kvm`). Native, UML, gvx, in ns unless marked: system call 112-188, 2,106, 4,276-13,150; mmap + touch + unmap 7,360-11,454, 35,371, 180,654-298,073; fork + wait 95-145 us, 406 us, 1.73-2.42 ms; fork + exec 0.68-0.92 ms, 2.41 ms, 5.2-6.4 ms; fork of 64 MiB 1.45-2.35 ms, 0.65 ms (2 MiB pages), 2.15-2.47 ms; integer loop 3, 3, 3. UML is 2 to 5 times faster than gvx on each call that crosses into the kernel. On a dedicated KVM host the series gives a system call of about 3.4 us (was 23 us), fork of about 170 us, `clock_gettime` of 40 ns, a first page touch of 1.6 us (was 10.8 us), and `agent-box` with systemd and Docker (`ncpus=4`) `running` in 4.1 s. A patched UML came up on the tailnet with Tailscale SSH in 19 s through the fleet's launcher. The owner's answer to "which rung gives Incus-like full machines where no KVM exists": the patched UML rung (own kernel: systemd, Docker, Incus containers, a real `tailscale0`, its own netfilter). gVisor stays the choice where a smaller attack surface weighs more than compatibility ([T-2301](machine.md)). Effect on the Approach: the `uml` rung ([T-2131](machine.md)) must take the series of podos#36 as its kernel floor, and the cost report of each rung can use the owner's table (same static `ubench` binary on each side) as its reference shape. Open design points on the podos side: podos#39 (SMP TLB flush), podos#40 (FD 3), podos#42 (gaps Incus hit).

# T-2114: The bytes in use of the root disk of an incus instance in `inspect`

**Source:** PodUtils/podrunner#364 (COORD-138 of podrunner, 2026-11-26; podrunner task 685)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

`inspect --format` of the incus tier gives no size of the root disk of an instance, so podrunner cannot bound the disk of an incus unit.

## Premise

`pod_incus::InstanceState.disk["root"]` already has `usage` and `total` (`size_held` of `run.rs` reads `.total`).

## Approach

Add `RootDiskBytes` (`disk.root.usage` of a running instance; null with no `root` entry, a stopped instance or a failed read, with the reason under `--verbose`) and `RootDiskLimitBytes` (`disk.root.total`) to `inspect` and its JSON. Name the version that has it in the answer to podrunner.

## Decision

A stopped instance gives `-` for both fields, as the ask names, also where incusd 6.0.0 gives `disk.root` for it (measured: a stopped instance of a btrfs pool keeps its `usage` and `total` in the state). `0` is a value only where the state has a `root` entry; a negative usage is a dash. The read of the state is the one that gives `CpuSeconds` and `PeakMemoryBytes`: one request.

## Prove

On an incusd, `inspect --format '{{.RootDiskBytes}}'` of a running instance gives the `disk.root.usage` of `GET /1.0/instances/NAME/state`, and a stopped instance gives `-`.

## Done

**Done (2026-12-03).** `incus/inspect.rs` gives `RootDiskBytes` and `RootDiskLimitBytes` in `--format` (the table `FIELDS`) and in the JSON, from `root_disk` of the state of a running instance; `usage_by_status` gives each dash its reason under `--verbose`. The help of `inspect`, the parity rows and `docs/incus.md` name both fields. The test `incus::inspect_tests::the_root_disk_of_a_running_instance_comes_from_its_state` runs a stand-in of the REST socket: a root entry with a quota, with no quota, a zero, no root entry, a null disk, a root entry with no `usage` key, a negative usage, an error answer (500), and a stopped instance (no request of the state). Measured on a private incusd 6.0.0 (apt `incus` 6.0.0-1ubuntu0.3, cgroup v1 host, as root) with the release build of this change: a btrfs pool on a loop file, `run -d --storage-opt size=512m` that writes 50 MB gives `50307072 536870912` from `inspect --format '{{.RootDiskBytes}} {{.RootDiskLimitBytes}}'`, the same as `disk.root` of `incus query /1.0/instances/NAME/state`; with no size, `20299776 -` (`total` 0) and JSON `null` for the limit; after `stop`, `- -` with the reason under `--verbose`; on the pool of the driver `dir`, the state has no `disk` entry and `inspect` gives `- -` with the reason. A btrfs pool gives no `root` entry either until a volume with a size enables its quota groups.

# T-2117: Throwaway test machines from a podos image on every host, to replace Incus

**Source:** PodUtils/podvm#716 (the owner, 2026-12-01)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** open

## Problem

The operator's fleet runs Incus to give agents throwaway machines. Incus is a second runtime beside podvm, and it gives no VM on a host without `/dev/kvm`.

## Premise

The issue records the Incus trial: a cached base image per host, one ephemeral tailnet key per machine as a file, egress to the internet only, expiry kept on the instance with a reaper on the host, Docker inside, and what went wrong (a VM with no swap hung for ten minutes; Incus gives a memory-limited container no swap unless `limits.memory.swap` is a byte value; `df` showed the pool, not the quota). Its comment found the page-fault cost of the Incus VM in its shared memfd RAM ([T-2123](machine.md)). Related: PodUtils/podos#1, [T-2112](machine.md), [T-2122](machine.md), [T-2110](machine.md), [T-2111](machine.md).

## Approach

The seven requirements of the issue, in order, on the machine tier and a container rung, with images from podos.

## Decision

-

## Prove

On each host class of the issue, `podvm run -d --podvm-tier=machine IMAGE` of a podos image joins the tailnet and runs `docker run hello-world` inside, and the four acceptance criteria of PodUtils/podvm#716 pass.

**Amended (2026-12-09), the owner's measurements.** PodUtils/podvm#716 (comment of 2026-12-09): Incus runs inside the guest of the UML rung on a Colab CPU runtime (2 vCPU, no `/dev/kvm`, AppArmor, no `CAP_NET_ADMIN`). Guest: `uml-smp` 7.3.7 with the series of podos#36, `transparent_hugepage=always`, the `agent-box` image of `podos-20261208-766fa28`, `--mem 6G --cpus 2`, on the tailnet in 19 s. Incus 6.0.4 (`incus-base`, `--no-install-recommends`; lxc driver, nftables, cgroup2, idmapped mounts, seccomp notify) with a `dir` pool on a tmpfs and `incusbr0` with NAT: `incus launch images:debian/12 c1` is running in about 40 s with the image download (unprivileged, idmap 1000000 + 1e9; systemd `running`, 0 failed units; DHCP; `apt-get update` and install in 41 s; HTTP and HTTPS out after Docker's FORWARD DROP is opened for `incusbr0`). Containers c2 to c4 from the cached image: systemd ready in 26-27 s each; four at once use 2.3 GB of the 6 GB. No Incus VM, since no KVM. Effect on the Approach: on a host with neither KVM nor a working runsc, the machine is a UML guest for each tenant, with Incus containers inside it where a tenant wants several; this meets requirements 1, 4 and 5 there (Docker works inside; the guest has its own swap decision). The gaps are PodUtils/podos#42: the 3.1 GB root of the image is too small for `incus`; `CPUSETS`, `CFS_BANDWIDTH` and `FANOTIFY` are missing; Docker's FORWARD DROP needs a drop-in.

# T-2120: The speed of unkernel from inside the instance

**Source:** the owner's session of 2026-12-02 (the ruling "Speed from inside the instance")
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** L
**Status:** partial

## Problem

In unkernel, compiled guest code runs at about 40% of qemu-user's speed (7-Zip: 780 against 1943 MIPS), and a C build in the guest runs at about qemu-user's speed (the PoC: 23.35 s against 21.44 s). The owner ruled that the gain must come from inside the instance, not from host compilers.

## Premise

Upstream's profile and rejected designs are in its `.agents/a64/performance.md` and `.agents/kwemu.md`. Debian's `cc1`, `as` and `ld` are PIE, and a PIE program at a new base decodes again in each process; upstream's test of ASLR off covered only non-PIE programs. podos builds and publishes the patched bundle (COORD-276, #717).

## Approach

Build from source and reproduce the PoC's numbers. Profile a compile workload by tier, process and cause. Take the cheap levers first (guest configuration), then the structural levers by measured share: reuse of compiled code across processes for PIE programs, the data-TLB path, region entries and exits. Each patch goes to podos with its A/B measurement.

## Decision

-

## Prove

`podvm run --podvm-tier=unkernel` of the PoC's 17-file build, built only in the guest, runs at least as fast as qemu-user on the same host (interleaved medians), and the fork storm stays at least 10 times faster than qemu-user.

## Done

**Partial (2026-12-02).** Phase 1 on the session's host (x86_64, 4 vCPU, no KVM): unkernel at upstream `f06079e`, built from source (Zig 0.16.0, clang and lld 22, the patched wasm-ld), with a Debian root that holds gcc; the build runs only in the guest. Medians of 3 interleaved boots, host load 0.6 to 5, so each figure is rough. 17-file build: 54.9 s on 1 CPU and 17.9 to 20.7 s on 4, against qemu-user's 48 to 54 s (`-j1`) and 14.2 to 15.8 s (`-j4`) on the same host. 200 fork and exec: 1.11 s (0.72 s with guest ASLR off). One large `gcc -O2 -c`: 33.3 s against qemu-user's 12.2 to 12.6 s (native 0.8 s). 10 `gcc -c` of an empty file: 2.4 s against 4.5 to 5.3 s. Where the time goes: cc1 is 95% of the busy time and the guest kernel 2.7%. Debian's cc1, gcc and collect2 are not PIE; `as`, `ld`, make, the shell and each library are PIE. Of the 3.33 G instructions of one cc1 run, 47% run compiled and 53% run in the interpreter while their blocks count down to the compile threshold (2^17). Host time: the interpreter 49%, its dispatch 12.6%, decode 11.8%, compiled code 14%, the compiler 2 to 3%. cc1's hot code (about 1.1 M instructions on 525 pages) overflows the block table (32K blocks) and the nursery (320K ops). Levers measured: guest ASLR off (`norandmaps`) gives the storm -33%, the empty compile -31 to -40%, the 17-file build -8 to -15%; block caches sized for compilers (table 4x, nursery 2.8x, ring 4x, 32 MiB of kwemu state for each CPU) give one cc1 run -9 to -13% on 1 CPU; a lower compile threshold (2^16, 2^15) is 10 to 15% slower; a larger table alone gives nothing. Ranked next: translations and compile heat kept across processes, keyed by file and offset (an estimate of 15 to 30% on a many-file build), smaller compiled modules, one code cache for all CPUs. The changes of phase 1 (a variant build of the bundle, the cache sizes as build options) are local branches of the session's unkernel clone. Remaining: the levers as patches to podos (COORD-276, #717), and the Prove.

**Partial (2026-12-02), phase 2.** Each A/B ran on a test machine of the fleet (4 CPUs of an AMD EPYC-Milan, 2 of them for this work; 1 guest CPU; 3 or more interleaved boots for each arm). Lever 1: `--podvm-tier=unkernel` boots its VM with guest ASLR off by default (`PODVM_UNKERNEL_ASLR=1` keeps it on, in a second warm VM; another value exits 125; the banner and `daemon status` name the setting), merged from `wip/uk-phase2` (`5fd4996e`): the 17-file build 24 to 34% less time, 200 fork and exec 24 to 25%, 10 empty `gcc -c` 50 to 62%. The guest kernel, the WebAssembly boundary and the host's ASLR do not change; a guest service that parses hostile input is easier to exploit, and such a run has the opt-out. Lever 2: the cache sizes of kwemu as a boot option (`kw.cache=`, ABI 5, `kw_cpu_init_cache`); with the default sizes it costs nothing (-7 to +0.5%); `kw.cache=build` (16 MiB for each CPU) took an xz 5.8.4 configure and make from 650 s to 511 s (21.4% less) and 10 empty `gcc -c` 10 to 23% less; the 17-file build, one large compile and the storm move -9 to +6% with ranges that overlap. The next limit is the pool of 1024 compiled modules. podvm's runner can pass `kw.cache=build` once a podos bundle has the patch. Lever 3: with ASLR off, one CPU already keeps decoded ops, heat and compiled code across processes; code of the same file at another address is at most 6 K blocks for each 17-file run and none for cc1. A ledger of heat keyed by host address measured slower (v1 +156 to +254%, v2 +6 to +26%) and stays off. Sharing across CPUs is designed, not built. The unkernel patches (`git format-patch f06079e..`, 5 patches; 0004 is lever 2 with its kernel patch, 0005 the ledger) are on the branch `wip/qemu-patches`, `patches/unkernel/`. Remaining: the patches to podos (COORD-276), `kw.cache=build` in the runner, sharing across CPUs, smaller modules, and the Prove.

**Partial (2026-12-03), `kw.cache=build` in the runner.** podos took patches 0002 and 0004 as its 0007 and 0008 (release `podos-20261203-ac8389b`, ABI 5), and podvm's unkernel tier boots that bundle ([T-2119](enter.md)) with `kw.cache=build` by default: `tools/unkernel-oci` reads `UNKERNEL_OCI_KWCACHE` (`build`, `big`, or `0`/`off`), adds `kw.cache=` to the bundled command line of the kernel (its section `unkernel.cmdline`) and passes it to `createKernel({cmdline})` of `unkernel@0.3.0-261130-3ef745b`; podvm sets it from `PODVM_UNKERNEL_KWCACHE` (no value: `build`; `0` or `off`: the default caches; another value: 125); a VM of another setting is a second warm daemon. The guest prints `kwemu: caches of 2^15 sets, 896K ops, 256K tenured: 18214 KiB per CPU` and `/proc/cmdline` ends in `kw.cache=build`. Experiment 503 (`experiments/503-unkernel-kwcache.sh`, `experiments/results/unkernel-kwcache.txt`, the runner of `a2ede3f3`; the result names the base `200988eb`, as the script then printed the commit without `--dirty`) on the session's host (x86_64, 4 vCPUs, no KVM, static Node 26.14.0; a fresh VM of 1 vCPU and 2048 MiB per run, guest ASLR off; Alpine 3.21 arm64 with gcc 14.2.0; 3 interleaved rounds, medians; host load 1.2 to 4.1 from other builds): xz 5.8.4 configure and `make -j1` 817.0 s with the default caches and 774.8 s with `kw.cache=build` (-5.2%; configure -8.3%, make -4.9%; each round faster with it: -5.2%, -8.5%, -2.9%); 10 empty `gcc -c` 2.82 s against 2.84 s (no change). The gain is a quarter of phase 2's -21.4% on a Debian root (gcc 14.2, glibc) on the fleet machine; the root, the libc and the host differ, so the two figures do not compare directly. Remaining: sharing across CPUs, smaller modules, and the Prove.

**Partial (2026-12-03), the Prove with the bundle of podos: it does not hold.** Experiment 504 (`experiments/504-unkernel-prove.sh`, `experiments/results/unkernel-prove.txt`; tree `75820213` of `work/unkernel-speed`, with the static Node.js of [T-2119](enter.md)) on the session's host (x86_64, 4 vCPUs, no KVM; the lock of the builds held, so no Cargo build ran; load 3.7 to 4.5 from the runs themselves): one arm64 image (Alpine 3.21.3, gcc 14.2.0, zlib-dev, openssl-dev, and 17 C files: 15 modules that each use zlib and OpenSSL, `main.c` and `test.c`), run through `podvm run --rm`, a warm-up run of each arm, then 3 interleaved rounds, medians of the time inside the payload. unkernel: `--podvm-tier=unkernel --podvm-cpus 4` (the bundle `podos-20261203-ac8389b`, `kw.cache=build`, guest ASLR off, warm VM of 2048 MiB). qemu-user: `--podvm-tier=emulate --platform linux/arm64` with the static qemu-aarch64 11.1.3 of static-pkgs. `make -j4` of the 17 files and the test: unkernel 48.66 s (46.2 to 49.3), qemu-user 17.57 s (16.1 to 17.77): unkernel takes 2.8 times as long. 200 `sh -c` with a test and `uname`: unkernel 1.17 s, qemu-user 5.88 s: 5.0 times faster, not 10. Both clauses fail. The emulate rung forks faster than the PoC's qemu-user (5.9 s against its 21.6 s on another host), and unkernel builds over 9p, the qemu arm on the host's file system: the figures are of the two tiers as a user gets them. No kwemu lever was built in this session: each needs the full bundle build of podos (`kernels/unkernel/build.sh`: LLVM 22, Zig 0.16, Linux 7.3 for wasm64) on the shared 4-CPU host. Remaining: the levers (smaller compiled modules, the pool of 1024 modules; one code cache for all CPUs; the interpreter and decode share, 73% of the host time of cc1 in phase 1) as patches to podos with their A/B, then experiment 504 again; both clauses.

**Partial (2026-12-04), the levers on a fleet machine: the Prove does not hold.** Host: a container of the fleet (PodUtils/podvm#758, released; 8 vCPUs of an AMD EPYC 7663, 24 GiB, no KVM; static Node 26.14.0). The bundle of podos built on it in 29 minutes, the podos way at `podos-20261204-36fdae2` (`kernels/unkernel/build.sh toolchain` and `source`, then upstream's `kernel/build.sh kernel`, `smp`, `datadisk` and `base` with the podos fragment; no distro images: the Alpine image of the release); its `unkernel.wasm` (`ece3734d...`) boots, and it is as fast as the release kernel (`cc3` -2.2%, `build17` -4.7%, ranges that overlap). Each A/B is experiment 516 (`experiments/516-unkernel-levers.sh`, `experiments/results/unkernel-levers-1.txt` to `-4.txt`): `podvm run --podvm-tier=unkernel --podvm-cpus 4` of the image of experiment 504, `kw.cache=build`, guest ASLR off, a warm VM for each arm, a warm-up run of each arm, interleaved rounds, medians of the time in the guest. The workloads: `build17` (`make -j4` of the 17 files, 3 rounds), `storm` (200 `sh -c`) and `cc3` (3 `gcc -O2 -c` one after the other, 5 rounds). The spread of one arm from round to round is 5 to 10%, so a lever under about 5% does not show. (1) The runtime of unkernel-oci at npm `unkernel@0.3.0-261202-b033dc7` in place of `0.3.0-261130-3ef745b`: the JIT host of the older package offers kwemu no tail calls and no chaining between compiled modules (caps bits 7 and 9), the newer one offers both. `build17` 59.96 s (59.44 to 61.25) against 66.96 s (63.58 to 68.13) with the release kernel (-10.5%) and 63.83 s with the kernel of the session (-6.1%); `storm` 1.83 s against 1.86 s. Kept: `tools/unkernel-oci/package.json` and its lock take it. (2) `KW_JIT_COST=1` (the compile threshold never doubles): `build17` +3.7% against (1); dropped. (3) A pool of 4096 compiled modules (patches 0006 and 0007 of `wip/qemu-patches`, `KW_CPU_SIZE` + 448 KiB): `build17` 64.95 s against 63.83 s (+1.8%); with a compile threshold of 2^16 +1.8%; dropped, a record. (4) `kw.cache=big`: `build17` -4.9% with ranges that overlap, `cc3` +5.6%; dropped. (5) Module format v2 (`KW_JIT_V2=1`, smaller functions for each cluster of a region): `build17` +1.1%, `storm` +5.5%; dropped. (6) A compile threshold of 2^16 (a build option): `build17` -4.3% (its kernel is of the session, which alone gave -4.7%), `cc3` +3.3%; with `kw.cache=big` `cc3` +6.9%; dropped. (7) The tiering of V8 for the compiled modules (a node with `--wasm-tiering-budget=1000000`, `=100000`, `--no-liftoff`): `cc3` +1.9%, +7.3%, +30.6%; dropped. Experiment 504 with (1), the tree `1eb818b2` with the files of this branch (`experiments/results/unkernel-prove-2026-12-04.txt`): `build17` unkernel 60.8 s (58.18 to 61.1), qemu-user 23.23 s (22.69 to 23.46): 2.6 times as long; `storm` unkernel 1.89 s, qemu-user 10.31 s: 5.5 times faster, not 10. Both clauses fail. Where the time goes (experiment 517, `experiments/results/unkernel-cc1-split.txt`, two unkernel arms around one qemu-user arm): the preprocessor on 15 files 19.5 to 20.2 s against 11.5 s (1.7 times); cc1 and as on 3 preprocessed files 32.6 to 33.8 s against 15.5 s (2.1 times); `build17` in `/dev/shm` 60.8 to 61.4 s and in the 9p root 52.3 to 58.4 s, so 9p is not the cost. One process runs about 2.1 times as long as under qemu-user, and `make -j4` gives unkernel 3.3 to 3.5 times the speed of one CPU against 4.4 times for qemu-user, as each vCPU compiles the same code of cc1 again. The host profile (experiment 518, `experiments/results/unkernel-profile.txt`; V8's sampler, 4 vCPUs, busy samples): the run loop of the kernel with the interpreter of kwemu inlined 44.2%, V8 time with no function (compiles and frames that V8 cannot walk, chained modules among them) 36.0%, the compiled modules 15.3%, block validation and translation 1.6%. No lever above closes a factor of 2.6: what is left is structural. Remaining: one code cache for all vCPUs (the design in upstream's `.agents/kwemu.md`, "JIT on several CPUs": a module instantiated in each CPU's thread, a slot installed in each table before any CPU enters it), the share of the interpreter (fewer instructions interpreted before a block compiles, without the compile cost that a lower threshold adds), and the speed of compiled code against TCG; then experiment 504 again; both clauses. Q14 of `docs/decisions.md` (2026-12-04) asks the owner whether the Prove changes to the measured use; until the answer, podvm starts no more tuning of kwemu. COORD-311 (#763) tells podos that it has no patch to take.

# T-2121: riscv64, loong64, ppc64le and s390x guests on the machine tier, and faster TCG defaults

**Source:** the owner's session of 2026-12-02 (PodUtils/podvm#715)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** partial

## Problem

The machine tier boots a guest of amd64 or arm64 only (T-1890), so an image of riscv64, loong64, ppc64le or s390x has no guest. A guest under TCG is slow: issue 715 measured a build at 23.9 times the native time under QEMU TCG.

## Premise

QEMU boots each of the four with a machine of its own (`virt`, `virt`, `pseries`, `s390-ccw-virtio`) and a kernel of a distribution. Under TCG, pointer authentication of arm64 with the architected QARMA algorithm is slow, and `pauth-impdef=on` takes an implementation-defined algorithm. The translation cache size (`tb-size`) changes the time of a run.

## Approach

One table in `crates/podvm/src/machine/guest/arch.rs` for each architecture: the emulator and its package, the machine, the console, the CPU under TCG, the kernel variable (`PODVM_MACHINE_KERNEL_<ARCH>` until podos pins kernels, COORD-276), the virtio bus and the balloon device. A refusal by name where the emulator or the kernel is absent. Measure the CPU, the kernel line and `tb-size` of an arm64 guest with a fork and exec storm and a small C compile, interleaved, and set the defaults that win.

## Decision

-

## Prove

`cargo test -p podvm --bin podvm machine_arch` passes, and a run of an image of each of the four architectures with its kernel variable prints `uname -m` of the architecture and exits 0, with no emulator after the run.

## Done

**Partial (2026-12-02).** `9e842f09` and `fb1095eb` (merged in main): one table in `machine/guest/arch.rs` for amd64, arm64, riscv64, loong64, ppc64le and s390x, with a refusal by name when the emulator or the kernel is absent. Experiment 499 (`alpine:3.22`, Alpine 6.12.120 kernels): arm64 2 s, riscv64 2 s, ppc64le 8 s, s390x 3 s, each `uname -m` right and exit 3 back, no emulator left. Experiment 498: the arm64 default CPU `max,pauth=off,sve=off,sme=off` took a compile, 500 spawns and a benchmark from 93.7 s to 19.8 s and the boot to `/init` from 19.5 s to 2.3 s (medians of 3, `nice -n 10`, host load 3 to 11); `tb-size` 256 to 2048 MiB and `mitigations=off` gave no clear gain. Fixes: riscv64 needs `-cpu rv64`, s390x's NIC is `virtio`, stderr falls back to the console without a second UART. Remaining: loong64 end to end (QEMU 8.2 does not load Alpine's EFI kernel), a QEMU version check for the arm64 CPU line (7.1 or later), the same lines for `machine ssh` and `windows`, and kernels of podos with the virtio drivers built in (COORD-276).

**Amended (2026-12-08).** `599a9ed3`: the Linux guests of the machine tier, `machine ssh` and the PVM host take `Accel::line` and `ram_argv` of `pod_guest::plan` (podcrates `v0.90.0`; #748 ask 1, #755 ask 2). The RAM object is `pod-guest.ram` in place of `podvm.ram`; only the `pgrep` pattern of experiment 500 read it.

**Partial (2026-12-04).** `38311d04` and `dc4767ef` (branch `work/podos-kernels`): each foreign guest boots its podos kernel `tcg-ARCH` (T-2197) with no kernel variable. The emulator on PATH serves where its version is at least the minimum of the row (7.1 for arm64, 11.1 for loong64); else `machine/guest/qemu_store.rs` fetches the static QEMU 11.1.3 of PodUtils/static-pkgs (`static-pkgs-qemu-system`, `qemu-system-aarch64` of `static-pkgs-qemu`) and the firmware of the guest into `store/machine/qemu/`, each archive pinned by SHA-256. An arm64 line with an emulator before 7.1 drops `,sme=off`. `machine ssh` takes the TCG line (`tb-size=512`) and the RAM line (`memory-backend-ram,share=off`) of `run`. loong64 end to end (experiment 506): `loongarch64`, stderr apart and exit 3 with `ghcr.io/loong64/alpine:3.22` (library/alpine has no loong64 image). The loong64 kernel finds no PCI host on the device tree (`CONFIG_PCI_HOST_GENERIC` is not set): its stderr is the second UART of `-M virt`, and the guest has no NIC, 9p volume or balloon until podos sets that option. Remaining: the TCG and RAM lines of a `windows` guest come from `pod_guest::plan` (podcrates), the PCI host of the loong64 kernel (podos), and `qemu_store.rs` takes `pod_release::tool` (T-2210) when `pod-services` pins the SHA-256 of each firmware file of `static-pkgs-qemu` `data` (the crate checks each member; a COORD to podcrates).

**Partial (2026-12-04, the loong64 PCI host).** Branch `work/loong-pci`. podos answered COORD-300 (#747) in PodUtils/podos#13: `tcg-loongarch64-vmlinux` of `podos-20261204-36fdae2` (SHA-256 `65f387a0...ad38b`, the same in its `SHA256SUMS`) sets `CONFIG_PCI_HOST_GENERIC=y`. Measured with that kernel through `PODVM_MACHINE_KERNEL_LOONG64` (experiment 506, results file, TCG, QEMU 11.1.3 of the store, one guest under `/tmp/podvm-guest.lock`, no emulator left): `pci-host-generic` takes the ECAM of `-M virt`, and `virtio_net`, `9pnet_virtio`, `virtio_balloon` and `virtio_console` bind their devices. `run --rm --podvm-tier=machine ghcr.io/loong64/alpine:3.22 sh -c 'uname -m; echo to-stderr >&2; exit 3'` gives `loongarch64`, stderr apart and exit 3 in 4 s. A guest `mount -t 9p` of a `-virtfs` share writes a file that lands on the host; `udhcpc` gets 10.0.2.15 and `wget` reads a server on the host loopback through 10.0.2.2. 1 MiB of stderr took 2.1 s over the second UART and 0.2 s over the virtio port. The code: the port of stderr follows the kernel that the guest boots (`machine/guest/arch.rs`, `virtio_err`, `NO_PCI_HOST`): a podos kernel takes the virtio port unless its SHA-256 is one of `NO_PCI_HOST` (the loong64 kernel of `kernels-20261202-656c3b3`); a kernel of the variable keeps the UART. The pinned kernel still boots on the UART (exit 3, no PCI device), so the repin changes the port with no change of podvm. The `-v` line and the `:mapped` refusal of a foreign guest give the true cause of a copy (a foreign guest has no podvm to mount the 9p share), not "the kernel of PODVM_MACHINE_KERNEL" (`vol::copy_cause`). A foreign guest now never takes a 9p mount: before, an arm64 guest of the Alpine kernel (the second path, with the 9p modules) on an x86_64 host got the 9p devices and `podvm guest-9p` in a guest with no podvm of its architecture (read in the code, not run). The table tests `machine_arch_the_port_of_stderr_follows_the_kernel` and `the_line_of_a_volume_tells_the_true_cause_of_a_copy` pin both rules. Remaining: the repin of `podos-kernels` to `podos-20261204-36fdae2` or later (COORD-295, #742, podcrates), then experiment 506 for loong64 with the pin; the TCG and RAM lines of a `windows` guest from `pod_guest::plan`; `qemu_store.rs` on `pod_release::tool` (T-2210).

**Review (2026-12-04, branch `work/cross-arch`).** The two code clauses of the first Remaining are in `main`: the QEMU version check of the arm64 CPU line (`arch::cpu_for_version`, `ARM64_CPU_QEMU` 7.1, the table test in `qemu_store_tests.rs`; the run calls it in `machine/guest.rs`), and the TCG and RAM lines of `machine ssh` (`machine/ssh/qemu.rs`, `38311d04`). `machine ssh` boots an x86_64 guest only (`-M pc`), so the arm64 CPU line has no place in it. No code change. Each clause that remains waits on another party: loong64 with the pin and the podos kernels on the repin of `podos-kernels` (podcrates, COORD-295, #742); the `windows` lines on `pod_guest::plan` (podcrates, COORD-301, #748; the lane of `crates/podvm/src/windows/`); `qemu_store.rs` on T-2210.

# T-2122: PVM: the probe, the grade and the firmware rule

**Source:** PodUtils/podvm#715, its three comments (the owner, 2026-12-01)
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** partial

## Problem

On a PVM host the machine tier works, but it reports "a guest under KVM (hardware virtualization)", and its default `-M pc` boots SeaBIOS, which resets under PVM and left a host `WARNING` on one PVM host kernel.

## Premise

`/dev/kvm` of `kvm_pvm` is the same device node as hardware KVM's; `/sys/module/kvm_pvm` tells them apart. A PVM guest boots under qboot or by direct boot. podos gives the `pvm-guest` kernel (COORD-276, #717). Part of [T-2112](machine.md).

## Approach

Read the loaded module in the probe, grade the run `pvm_vm` in `probe --json`, the notice and the report, use qboot or direct boot on PVM, and refuse by name when neither is possible or the kernel is not a PVM guest.

## Decision

-

## Prove

Tests over fake sysfs roots give the grade of each module set; on a PVM host, `podvm run --podvm-tier=machine` reports PVM, boots no SeaBIOS, and returns the exit code.

## Done

**Partial (2026-12-02).** `9e842f09` (merged in main): `crates/podvm-probe/src/kvm.rs` reads `/sys/module` (`kvm_pvm` against `kvm_intel` and `kvm_amd`); `probe --json` gives `tiers.machine.kvm_backend`, `kvm_module` and `grade` (`pvm_vm`, `hardware_vm`, `unknown_vm`), as do the `--verbose` notice and the run report. On PVM the guest boots `-bios qboot.rom` (`machine/guest/pvm.rs`: `PODVM_MACHINE_QBOOT`, `PODVM_QEMU_SHARE`, beside the emulator, `/usr/share/qemu`), and with no qboot or with the pinned Alpine kernel the run exits 125 by name. Tests over fake sysfs roots only. Remaining: experiment 497 on a PVM host, `machine ssh` and a Windows guest on PVM, and the grade words (T-2113 owns `isolation_grade`).

**Partial (2026-12-04).** `38311d04` (branch `work/podos-kernels`): on a `/dev/kvm` of `kvm_pvm`, `machine ssh` boots qboot by the rule of `machine/guest/pvm.rs` (`-bios QBOOT` before the arguments of the caller, or the refusal by name), and its line names the KVM backend (`accelerator kvm (pvm)`). A test pins the place of `-bios` in the line. The x86_64 guest of `run` now boots the podos kernel `pvm-guest`, a PVM guest kernel (T-2197), so a run on PVM needs no `PODVM_MACHINE_KERNEL`. Remaining: experiment 497 on a PVM host (the fleet), a Windows guest on PVM, and the grade words (T-2113).

# T-2123: Guest RAM that THP backs, and a balloon with free-page reporting

**Source:** PodUtils/podvm#716, its first comment; PodUtils/podvm#712, requirement 3 (the owner, 2026-12-01)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

Under nested KVM a first touch of a page in a guest whose RAM THP does not back cost 40 to 60 us, against 4.5 to 8 us with anonymous RAM. An idle guest does not give memory back to a small host.

## Premise

QEMU's anonymous `memory-backend-ram` with `share=off` gets THP; a shared memfd does not. Only virtiofs needs shared guest memory.

## Approach

Back guest RAM with `memory-backend-ram,share=off` unless a device needs shared memory, and add `virtio-balloon-pci,free-page-reporting=on` with a switch to turn it off. Part of [T-2110](machine.md) for the balloon.

## Decision

-

## Prove

`cargo test -p podvm machine` shows the backend and the balloon in the QEMU argv of each guest shape, and on a KVM host the first-touch page fault of a guest is within 2x of native.

## Done

**Done (2026-12-04).** `kvm.yml` run 47392222352 (each job, on `bd401725`, request #759), job `touch`: experiment 510 clause 2 under KVM: "guest 1229 ns per page, host 1148: within 2 times".

**Partial (2026-12-02).** `9e842f09` and `c892f002` (merged in main): guest RAM is `memory-backend-ram,share=off` by name, and each guest has `virtio-balloon-pci,free-page-reporting=on` (`-ccw` on s390x); `PODVM_MACHINE_BALLOON=off` removes it. Experiment 500 (TCG): after the guest freed 1000 MiB, QEMU's memory fell from 1,259 MiB to 291 MiB within 8 s with the balloon and stayed at 1,257 MiB without it; 1,192 MiB of the guest RAM was transparent huge pages. Remaining: the first-touch page fault on a KVM host, a flag in place of the variable, and the balloon on a guest from a saved state.

**Partial (2026-12-04).** `dc4767ef` (branch `work/podos-kernels`): a guest from a saved state has the balloon too. The device is part of the line of the state and of its fingerprint (a test pins that the balloon and the port of stderr change the shape), and the Alpine kernel takes its `virtio_balloon` module through the module list of the state archive. Proof on TCG (experiment 506 results): with `PODVM_MACHINE_STATE=1` and `--podvm-init=image`, the run that saves and the run from the state each list a device under `/sys/bus/virtio/drivers/virtio_balloon/` (exit 0 in 25 s and in 1 s). Remaining: the first-touch page fault on a KVM host (`kvm.yml`), and the flag in place of `PODVM_MACHINE_BALLOON` (the refusal lists of the other tiers are in `run/prepare.rs`, `run/runsc.rs` and `run/unkernel.rs`, which other lanes change now).

**Partial (2026-12-04, the flag).** Branch `work/cross-arch`: `run --podvm-balloon on|off` replaces `PODVM_MACHINE_BALLOON` (the variable is gone, with its row of `podvm system env`). `on` is the default; `off` boots the guest with no balloon, also from a saved state (the device stays part of the shape of the state). Another value exits 125 and names the flag. The rootfs tiers (`run/prepare.rs`), the runsc tier, the unkernel tier and the incus tier refuse the flag by name (exit 125). The parser, the help and the parity table (which the manual reads) name it; `cli_contract` and `flag_equals` walk it. The table test `machine_only_flags_refuse_by_name_on_each_other_tier` (`crates/podvm/tests/curated_refusals.rs`) pins each flag of a guest tier against each tier that does not take it. It found that the help and the parity rows of `--podvm-mem` and `--podvm-cpus` said "machine tier only" where the unkernel tier takes both (T-2119); both texts now say "machine and unkernel tiers". Experiment 500 takes the flag. Experiment 510 (`experiments/510-machine-first-touch.sh`, the program `experiments/src/first-touch.c`) measures the first touch of a page: 1024 MiB that no one touched, one byte for each 4 KiB page, three runs on the host and three guests (`--podvm-mem 3G`) for each of `--podvm-balloon on` and `off`; under KVM, clause 2 asks that the median of the first rounds of the guests with the balloon is at most 2 times the host's. `kvm.yml` has the job `touch` for it. A trial under TCG on the session's host (no KVM, `PODVM_510_TCG=1`, one guest at a time under `/tmp/podvm-guest.lock`, no emulator left; `experiments/results/machine-first-touch.txt`): host 1,307 ns per page, guest 10,310 ns with the balloon and 11,282 ns without (TCG, not judged). The trial found a defect, fixed here: a command under the guest path of a `-v` (`run -v DIR:/t IMAGE /t/prog`) exited 127, as podvm looked for it in the image tree before the boot (`run/machine.rs`, T-1823); docker runs it. Now such a program passes that check (`machine::in_a_volume`, path components; the table test `a_program_under_a_volume_is_not_checked_in_the_image`). Remaining: the run of `kvm.yml` job `touch` on a KVM host (clause 2).

# T-2124: Front ends for riscv64 and the other CI targets in kwemu

**Source:** the owner's session of 2026-12-02 ([cross-arch](../docs/cross-arch.md))
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** open

## Problem

kwemu runs AArch64 user code only. The CI case also needs riscv64, loongarch64, ppc64le and ppc64. Inside unkernel such a program today needs a qemu-user that kwemu emulates in turn, or a qemu-user of the host.

## Premise

Upstream unkernel started with a riscv64 CPU on the same ISA-neutral core and removed it in commit `a1acf31` ("Remove the riscv64 CPU, reset the kwemu ABI to 2"). Its numbers were close to A64's (apk and shell rows within 6 to 25%).

## Approach

Bring the riscv64 front end back from `a1acf31^` onto the current core and ABI, with the kernel's riscv64 user ABI beside arm64's (selected by the ELF machine), then judge loongarch64 and ppc64 by their cost. podos publishes the bundle.

## Decision

-

## Prove

In one unkernel instance, a riscv64 Alpine image and an arm64 one both run `apk add gcc musl-dev` and compile a C file, with no qemu.

# T-2125: The decision on a native translator for foreign code: r64m's ideas with a PVM kernel

**Source:** the owner's session of 2026-12-02 ("r64m's ideas + pvm kernel combine is what i meant"; "Decide after numbers")
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** partial

## Problem

On compute, qemu-user and unkernel's JIT run a foreign build at about the same speed, and no demo found beats qemu-user on the compute of a C or C++ build ([cross-arch](../docs/cross-arch.md), Other projects). A native user-mode translator can: r64m (x86-64 code on arm64 hosts) runs a make build 2.32 times as fast as qemu-user. No such translator exists for riscv64, loongarch64 or ppc64 code on x86-64 hosts.

## Premise

The owner's direction: r64m's ideas (a translator with a translation cache kept across processes, keyed by file) combined with a PVM kernel (a guest of the host's architecture with a podos kernel at about native cost, and the translator in it through binfmt_misc). The owner decides whether PodUtils builds the translator after two measurements: the profile of a real riscv64 package build under qemu-user on a GitHub x86_64 runner (experiment 501, `xarch-profile.yml`), and the phase-1 numbers of unkernel ([T-2120](machine.md)).

## Approach

Run both measurements. Write the options with their measured basis: a patch of qemu's TCG (a persistent translation cache keyed by file content, more guest registers in host registers, larger units; an estimate of 1.2 to 1.6 times qemu-user on gcc), a new translator per ISA in r64m's style (an estimate of 2 to 3 times for riscv64, several person-months per ISA), or the unkernel levers only. The owner chooses.

## Decision

The owner's criteria (`docs/decisions.md`, "Translator criteria", 2026-12-02): the most gain for the least effort, and a part that a kernel or OS of PodUtils can take to any host. The session's call by those criteria: patch qemu-user first ([T-2127](machine.md)), for each target at once; decide a new translator in r64m's style on the measured gain of that patch.

## Prove

The result file of `gh workflow run xarch-profile.yml` splits the time of a riscv64 build under qemu-user into translated code, translation, start-up, system calls and page faults, and the owner's choice is a row of `docs/decisions.md`.

## Done

**Partial (2026-12-02).** The first measurement is done: experiment 501, `xarch-profile.yml` run 46862494346 on `323006e5` (GitHub `ubuntu-24.04`, x86_64), xz 5.8.4 built in an Arch riscv64 root under qemu-riscv64 11.1.3 with symbols, against the same build in an Arch x86_64 root on the same runner (`experiments/results/riscv-build-profile.txt`). `make`: 21.7 to 22.1 times native; configure: 25.2 to 26.8 times. Of the busy samples of `make`: qemu's translation (`tb_gen_code` and below) 37.2%, qemu's lookup of the next block and dispatch 27.8%, translated guest code 13.9%, libc, locks and other 10.5%, mmap and page emulation 3.3%, the host kernel 3.3%, helpers 2.5%, start-up 0.5%, the syscall layer 0.05%. configure: translation 49.1%, lookup and dispatch 19.3%, translated code 5.0%, and 74% of the CPU idle (one process at a time). 1686 and 2382 execs; qemu's own start-up is 1.4 ms each, about 1% of the time. So about two thirds of the time goes to translating the same code again in each new process and to finding the next block; the guest's own code is 5 to 14%. An earlier run with Ubuntu's stripped qemu 8.2.2 (run 46852835557) measured the same ratios (22.5 to 26.0, 26.1 to 34.4). The second measurement is done: the phase 1 of unkernel ([T-2120](machine.md)) measured process start-up about 3 times faster than qemu-user, cc1's compute 2.5 times slower, and a 17-file build at 1.05 to 1.3 times qemu-user's time; there too, most of cc1's time is code that each new process warms again. The measured gain of [T-2127](machine.md) on GitHub runners (2026-12-03, 8 runs): 1.64 to 1.74 times for the whole xz build with a warm cache, 1.72 times with a cache that `actions/cache` restored (run 47032545840), `make` 1.52 to 1.57 times; 98.9 to 99.8% of blocks come from the cache, so translation is no longer the cost, and the lookup of the next block (19 to 28% in experiment 501) is the next lever ([T-2140](machine.md)). Remaining: the decision on a new translator, on these numbers (`docs/decisions.md`, Q13).

# T-2126: r64m and arm64emu-user as emulators of the emulate rung and the userns rung

**Source:** the owner's session of 2026-12-02 (the studies of r64m and arm64emu-user)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** partial

## Problem

podvm runs each foreign image under qemu-user. r64m (Rust, MIT) runs x86-64 programs on arm64 hosts 2.32 to 3.14 times as fast as qemu-user (its benchmark R093 on Graviton3), which serves amd64 images on arm64 runners. arm64emu-user (static C11, Apache-2.0) runs arm64 programs on x86-64 and arm64 hosts with its own rootfs containment, which can serve a host that denies both syscall user dispatch and user namespaces.

## Premise

The emulator of a rung is a program found on PATH by one table ([T-2118](enter.md); `binfmt::arch` of `pod-enter` since T-2200). Neither project was run in this session.

## Approach

Add each as a choice of the table for its host and guest pair, measure it against qemu-user on a package build (interleaved medians), and make it the default only where it measures faster and passes podvm's tests of the rung.

## Decision

-

## Prove

On an arm64 runner, `podvm run --rm --platform linux/amd64 IMAGE` under r64m builds a C package faster than under qemu-x86_64 (interleaved medians recorded), with the same output.

## Done

**Partial (2026-12-04).** arm64emu-user is measured on an x86_64 host and is not a default there. Experiment 505 (`experiments/505-arm64emu-user.sh`, [result](../experiments/results/505-arm64emu-user.txt)) ran a pinned Alpine 3.20.10 aarch64 root two ways, 5 interleaved rounds: the static qemu-aarch64 11.1.3 of static-pkgs, registered with flags POF in the binfmt_misc instance of a new user namespace (as the userns rung does), and `arm64chroot -j` of arm64emu-user (upstream `90fe88c`, `make` with gcc -O2; a dynamic build for the experiment only). Medians, qemu against arm64emu-user, on 4 CPUs of an Intel Xeon at 2.30 GHz with a load of 3.4 to 3.6 from other work: 300 runs of `/bin/true` 3357 ms against 4146 ms, a shell loop of 200,000 sums 4408 against 4947 ms, `md5sum` of `seq 1 1500000` 2210 against 2140 ms, `gzip -6` of `seq 1 800000` 1348 against 1307 ms. Each output was the same both ways. qemu is 19% faster on the start of processes and 11% faster on the shell loop; arm64emu-user is 3% faster on md5 and gzip, which is in the noise of the load. Its value is a host that denies both syscall user dispatch and user namespaces, where podvm has no qemu-user rung. Remaining: a static release build of each emulator from podos (a COORD issue to podos), the r64m Prove on an arm64 runner (`arm.yml`), and arm64emu-user as a choice of the emulate rung for a host with no user namespace.

**Partial (2026-12-04, the wiring).** podos answered COORD-303 (#750; PodUtils/podos#14) with static builds in the release `podos-20261204-30d303b`: `arm64emu-user-1.6.0-178-g90fe88c-linux-amd64.tar.gz` and `-linux-arm64.tar.gz` (`bin/arm64chroot`) and `r64m-0.2.0-alpha.1-linux-arm64.tar.gz` (`bin/r64m`). Each SHA-256 matched the release's `SHA256SUMS`; each binary is a static ELF with no `PT_INTERP` and no `PT_DYNAMIC` (x86-64 for the amd64 arm64chroot, AArch64 for the other two), and the amd64 `arm64chroot --version` printed 1.6.0. The table of the choice is `run/foreign/emulator.rs` (`choose`, `PODVM_EMULATOR=qemu|r64m|arm64emu-user`; a man row in `environ.rs`): with no value, qemu-user where a step of qemu-user can serve the run (a registration of the host, a user namespace or syscall user dispatch), else `arm64chroot` on PATH for a foreground run of an arm64 image on an x86_64 host; `arm64emu-user` is also the last step after the emulate tier (`Step::OwnRoot`). `lifecycle/arm64emu.rs` runs `arm64chroot -j -w WD --fake-id=UID:GID -E VAR... -b HOST:GUEST[:ro]... -0 ARGV0 -- ROOT PROGRAM ARGS` as a host program of the loader family; `--read-only`, `:overlay`, `:mapped`, `--podvm-volume-base` and `--device` refuse by name with 125. `r64m` takes the place of qemu-user in podvm's binfmt_misc registration through the link `<store>/emulators/r64m-binfmt` (r64m reads that name to know that the kernel started it), with no translation cache of T-2127. Neither is a default over qemu-user: arm64emu-user is slower on the start of a process (experiment 505), and r64m is not measured by podvm. Tests: `the_emulator_of_a_foreign_image_follows_the_host_and_the_variable` (18 rows of host, emulators and variable), `the_steps_of_a_foreign_image_keep_their_order` (3 rows more), `the_argv_of_arm64chroot_holds_the_run_and_no_variable_of_podvm`, `find_takes_a_static_program_of_this_machine_only`, `the_link_of_r64m_has_the_name_that_r64m_reads`. As uid 1000 under `scripts/dev/nouserns.c --no-sud` (a seccomp filter: no user namespace, and EINVAL for `prctl(PR_SET_SYSCALL_USER_DISPATCH)`), with the podos `arm64chroot` on PATH: `podvm run --rm --platform linux/arm64 alpine:3.20 uname -m` printed `aarch64`, exit 0, and the line named arm64emu-user; `-e`, `-w`, a `:ro` volume (a write gave "Read-only file system") and the exit code 7 held, and the guest saw no `PODVM_*` variable; `run -d` exited 125 and named "arm64emu-user serves a foreground `run` only"; `PODVM_EMULATOR=box64`, `=r64m` on x86_64 and `=arm64emu-user` with no `arm64chroot` on PATH each exited 125 with one line. With the user namespace, the default stayed podvm's own qemu-aarch64 registration. A whole `podvm run` of a shell loop of 100,000 sums and 50 runs of `/bin/true` (5 interleaved rounds, medians, load 0.9 on 4 CPUs): qemu-aarch64 under the user namespace 2170 ms, arm64emu-user under the filter 2312 ms. `experiments/511-r64m-arm64.sh` and a step of `arm.yml` (the asset checked against `SHA256SUMS`, 60 minutes, exit 2 COULD NOT RUN with no input or on a host that is not arm64) prepare the Prove. Remaining: the run of `arm.yml` (experiment 511), then r64m as the default on arm64 hosts if it is faster there; the pins of both emulators in `pod-services` and the rows of the emulators in `binfmt::arch` (COORD-313, #767, and COORD-314, #768, to podcrates), until then PATH only.

Amended (2026-12-05): `arm.yml` run 47456332546 (request #769, on `f1a3f730`) ran experiment 511 on an arm64 runner (Linux 7.0, 4 CPUs): each of the 6 runs exited 0, through `qemu-x86_64` and through `r64m-binfmt`, but each build measured 0 ms, as busybox `date` of Alpine gives no `%N`, and the script said "r64m is not faster". No result. The guest now times the build with `/proc/uptime`, and a figure of 0 or none is COULD NOT RUN (exit 2). The next `arm.yml` run gives the figures.

Amended (2026-12-05): `arm.yml` run 47461084560 (request #770, on `405cd95c`) ran experiment 511 on an arm64 runner (Linux 7.0, 4 CPUs): each of the 6 runs exited 0. The build of the guest, 3 interleaved rounds: qemu-x86_64 14460, 14579 and 14609 ms; r64m 5960, 6030 and 6099 ms. Medians 14579 against 6030 ms: r64m is 2.42 times as fast as qemu-x86_64 for an x86_64 image on this arm64 host. The r64m clause of the Prove holds. The step after it in the job (experiment 356) failed on an HTTP 429 of `mirror.gcr.io`, which is not of this entry. Remaining: r64m as the default on an arm64 host where it is present, and the pins of COORD-313 (#767) and COORD-314 (#768).

Amended (2026-12-05, the default): `choose` of `run/foreign/emulator.rs` now takes r64m with no `PODVM_EMULATOR` for an amd64 image on an aarch64 host where `find` gives a static r64m and a user namespace can register it; a host registration with the flag F comes first, `PODVM_EMULATOR=qemu` keeps qemu-user, and a failed registration of r64m falls back to qemu-user. The line of the run names the emulator and the reason. The table test `the_emulator_of_a_foreign_image_follows_the_host_and_the_variable` has 25 rows (the new default, no r64m, dispatch only, an F registration of the host, `=qemu`, a riscv64 image). Experiment 511 now ends with a run with no `PODVM_EMULATOR` that must go through r64m. Remaining: that clause on the next `arm.yml` run, and the pins of COORD-313 (#767) and COORD-314 (#768).

Amended (2026-12-09, [T-2297](deps.md)): podcrates `v0.91.0` gives both. `run/foreign/emulator.rs` takes the program, the hosts, the kind and the `argv0_name` of each emulator from `binfmt::arch` (`Arch::emulators`), so arm64emu-user also serves arm and 386 images on an x86_64 host, and `emulator::program_for` takes r64m and arm64chroot from PATH, else the pinned asset of `podos-emulators` in the store. Tests: `each_emulator_takes_its_row_and_its_pin_from_podcrates`, `an_emulator_with_no_copy_names_path_and_the_store`, and 27 rows of `the_emulator_of_a_foreign_image_follows_the_host_and_the_variable`. No fetch of a pinned emulator and no run through it was made in that change. Remaining: the clause of experiment 511 on the next `arm.yml` run, and a run of a fetched `arm64chroot` under `scripts/dev/nouserns.c --no-sud`.

# T-2127: qemu-user: translations kept warm across processes

**Source:** the owner's session of 2026-12-02 (the ruling "Translator criteria"; experiment 501)
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** L
**Status:** partial

## Problem

Under qemu-user, a riscv64 package build on a GitHub x86_64 runner runs 22 to 27 times slower than native. 37 to 49% of qemu's time translates code that an earlier process of the same build already translated, and 19 to 28% looks up the next block (experiment 501, [T-2125](machine.md)).

## Premise

Each exec starts qemu-user with an empty translation cache, and a build runs the same programs (cc1, as, ld, sh, make) hundreds of times. podvm's static qemu-user is QEMU 11.1.3 of PodUtils/static-pkgs (the release `qemu-11.1.3.1`).

## Approach

On QEMU 11.1.3, `riscv64-linux-user` first: keep translations across processes, keyed by the content of the file (a cache on disk that a podos image or a CI cache can carry, or a warm process for each program that can fill such a cache later), and make the lookup of the next block cheaper. Measure against stock qemu-riscv64 11.1.3 on the xz build of experiment 501 and on a compile of many files (interleaved medians). The patches go to PodUtils/static-pkgs by a COORD issue, for each target.

## Decision

-

## Prove

`sh experiments/501-riscv-build-profile.sh` with the patched qemu-riscv64 builds xz 5.8.4 with the same `make check` result as stock qemu-riscv64 11.1.3, its `make` takes at most 0.67 times the stock time (interleaved medians), and a program changed in place never runs an old translation.

## Done

**Partial (2026-12-02).** A series of 10 patches on QEMU 11.1.3 (branch `wip/qemu-patches`, `patches/qemu-11.1.3/warm/`; sent to static-pkgs as COORD-282, #727): a persistent translation cache of qemu-user (`QEMU_PCACHE=DIR`), whose entry a process uses only when each guest byte that the translator read equals its own memory after the pages are write-protected; the code is relocated at load, so the static-pie qemu with ASLR works; the guest layout is stable under the cache; a jump cache of 64K entries and no `can_do_io` stores in user mode. The riscv64 xz 5.8.4 build (configure, make, make check; `make -j2` on 2 CPUs of an AMD EPYC-Milan test machine of the fleet, 3 interleaved runs, medians): stock 724.9 s (configure 209.2, make 351.2, check 164.7), an empty cache 421.0 s (1.72 times as fast), a warm cache 370.2 s (1.96 times; make 1.77, configure 2.42). A compile of 30 files of zstd with `gcc -O2 -c`: 218.5 s against 192.4 s warm (1.14 times), because each compile runs for seconds. 98.9% of blocks came from the cache in an empty-cache build and 99.8% warm (14,889 processes for each build); the cache holds 236 MB for xz. `make check` passed 22 of 22 in each of the 9 runs, the 30 zstd objects are byte-equal, `QEMU_PCACHE_VERIFY=1` found 0 differences in 22.5 M blocks, and a program changed in place (same path, size, mtime and inode) ran its new code. On a GitHub runner (experiment 502, `xarch-pcache.yml`, `ubuntu-24.04`, AMD EPYC 9V74, 4 CPUs, `make -j4`, 3 interleaved rounds, medians): run 46941587733 (`experiments/results/riscv-pcache-first-run.txt`) stock 534.6 s, an empty cache 340.4 s (1.57 times), the cache of its own first build 325.6 s (1.64 times), `make` 238.0 s against 156.8 s and 154.2 s (0.66 and 0.65 of stock); run 46941612488 (`experiments/results/riscv-pcache-second-run.txt`, a slower runner of the same CPU name) stock 687.3 s, empty 432.9 s (1.59 times), warm 410.8 s (1.67 times), `make` 0.65 and 0.63 of stock; its restore missed the saved cache, as it named another path than the save (the path is part of the version of an entry; fixed), so a run with a restored cache is still to come. `make check` passed 22 of 22 in each of the 18 builds. podvm gives each run that its own qemu-user serves (the userns binfmt rung, `--podvm-tier=emulate`) a private cache directory `<store>/pcache/QEMU-CPU/IMAGE` at `/.podvm-pcache` and `QEMU_PCACHE` (`run/pcache.rs`; `PODVM_PCACHE=0` turns it off); with alpine:3.22 riscv64, 40 runs of `ls` took 0.65 to 0.69 s against 1.24 to 1.41 s on both rungs. The patches 0011 to 0014 (`wip/qemu-patches`) take the `QEMU_PCACHE*` variables out of the guest's environment and give them to each `execve`, cap the file (`QEMU_PCACHE_MAX`, default 1 GiB, a reset of the whole file), put the first 16 guest bytes in each key, and offer position-independent blocks keyed by their bytes (`QEMU_PCACHE_PCREL=1`: 99.95% of blocks from a warm cache, but `make` 3% slower, so off); a key by file and offset cannot serve a program at a new base, as the code of a block that is not position-independent holds absolute guest addresses. A/B of each patch on the test machine (xz, 3 interleaved rounds, medians of the totals): 0010 371.7 s, 0012 382.0 s (no change on the hot path: noise), 0013 386.6 s; 0010 385.2 s against 0014 377.9 s; an index of 2M entries (100.00% hits) 390.7 s against 0014's 383.7 s, not taken. An arm64 host can have the cache with the same three changes in `tcg/aarch64` as patch 0001 made for x86_64 (helper calls and the epilogue through relocated pool slots, no ADR/ADRP of other values; about 60 to 80 lines, estimate). With the series 0001 to 0014, run 46972722660 on an Intel Xeon 6975P runner measured stock 487.7 s, an empty cache 293.9 s (1.66 times), a warm cache 280.8 s (1.74 times), `make` warm 0.64 of stock, 22 of 22 in each build (`experiments/results/riscv-pcache-third-run.txt`). The Prove's figures hold under experiment 502 (the build of experiment 501 with `make check`, interleaved; `make` 0.65 of stock); its text names the script of experiment 501, so the status stays partial for the owner's or the lead's reading. Run 46984067524 (the same series, an AMD EPYC 7763 runner): stock 713.1 s, empty 451.6 s (1.58 times), warm 429.5 s (1.66 times), 22 of 22 (`experiments/results/riscv-pcache-fourth-run.txt`). Four runs got three CPU models, so experiment 502 now keys the CI cache by the host features of TCG (the vendor and the CPUID flags of QEMU's `util/cpuinfo-i386.c`), which the qemu also checks in the header of the file. Runs 46998556675 (Intel Xeon 6975P) and 46998572891 (AMD EPYC 7763) with the new key: 1.67 and 1.67 times warm, 1.61 times with an empty cache (`experiments/results/riscv-pcache-fifth-run.txt`, `-sixth-run.txt`); the caches of both feature sets are now saved. Run 47018751807 got a third feature set (AMD EPYC 9V74): 1.64 times warm, 1.58 times with an empty cache (`experiments/results/riscv-pcache-seventh-run.txt`); its cache is saved too. Run 47032545840 (Intel Xeon 6975P) restored the cache that run 46998556675 saved (235 544 kB, `actions/cache`): stock 500.3 s, empty 305.4 s (1.64 times), restored and warm 291.0 s (1.72 times), `make` 1.57 times, 99.77% of blocks from the restored cache in its first build, 22 of 22 (`experiments/results/riscv-pcache-restored-run.txt`). Remaining: a build of static-pkgs (COORD-282), arm64 hosts, compression, and the removal of the cache directories of an image that `rmi` removes.

# T-2129: QEMU TCG: PCID, so that a CR3 write keeps the TLB of the other address spaces

**Source:** the owner's session of 2026-12-02 (the study of the PVM proof of concept)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

Under QEMU TCG, each write of CR3 empties the whole software TLB of the vCPU, with the entries of the page walker and the jump cache (QEMU 11.1.3, `target/i386/helper.c`). TCG has no PCID. A PVM guest writes CR3 at each system call, so in the TCG instance of `--podvm-tier=pvm` (T-2112) a `getppid` costs about 40 times the instance's own, and each Linux guest under TCG pays the same refill at each switch of process.

## Premise

QEMU upstream has no PCID for TCG and no merged prior work (2026-12-02). The direct switch of `kvm_pvm` does not need PCID; only its NOFLUSH tag does. static-pkgs builds podvm's QEMU 11.1.3.

## Approach

A patch of QEMU 11.1.3: a generic `tlb_switch_context` with 16 saved TLB contexts and their jump caches, swapped by pointer, which each flush also reaches; for x86, the CPUID bit PCID, the rules of CR4.PCIDE and the NOFLUSH bit 63 of CR3; INVPCID stays off. Measure it on the PVM rows and on plain TCG guests, test it with more than one vCPU (MTTCG), and send it to PodUtils/static-pkgs by a COORD issue. Later, the same contexts for the ASIDs of RISC-V `satp` and of Arm TTBR in the foreign guests of the machine tier.

## Decision

-

## Prove

`podvm run --podvm-tier=pvm` with the patched QEMU gives a `getppid` in the PVM guest at most 5 times the TCG instance's (medians of 3), and an amd64 guest of `podvm run --podvm-tier=machine` with `-smp 4` under the patched QEMU passes the machine tests of podvm with no `general protection`, `BUG` or `Oops` in its console.

## Done

**Done (2026-12-03).** The Prove passes with the static-pie test build of static-pkgs (run 47016492217, artifact `assets`; its patch has the SHA-256 `eb094e1d...79e9` of `patches/qemu-11.1.3/pcid/` on `wip/qemu-patches`), A/B against the stock `qemu-11.1.3.1`, on a host with no `/dev/kvm` ([result](../experiments/results/tcg-pcid-static.txt)). `podvm run --podvm-tier=pvm` (`-cpu max`, 3 interleaved runs of each arm, a PVM guest under Cloud Hypervisor in the TCG instance): `getppid` 2.2 times the instance (stock 30 times), pipe 3.0 times (stock 20 times); the page fault stays at about 21 times, and `pku=off` takes it to 5.0 times in the rig of 2026-12-02 (there `getppid` 2.8 times with `-cpu max`, 1.7 times with `pku=off`, stock 30 times). An amd64 guest of `--podvm-tier=machine` with `--podvm-cpus 4` (`-smp 4`, MTTCG): an MTTCG load gave the same data and output as a serial run, with 0 lines of `general protection`, `BUG` or `Oops` in the kernel log (3 runs); experiment 443, section machine, passed 23 of 24 rows and experiment 457 clauses 2 to 6. The row `machine.platform` of 443 and the check of clause 1 of 457 fail the same way with the stock build: the row is older than T-1890 (an arm64 guest boots now), and the check expects the name before the status in `ps`. No emulator stayed after a run. Remaining outside this Prove: a release of static-pkgs and the store copy of podvm on it.

**Partial (2026-12-02).** A prototype (+399/-11 lines in 9 files, against the source of static-pkgs' `qemu-11.1.3.tar.xz`) built static-pie. With one vCPU in the TCG instance and `-cpu max,svm=on`: `getppid` in the PVM guest from 35.7 us to 1.5 to 2.2 us, the pipe round trip from 136 us to 12 to 13 us (3 runs each); with `pku=off` also the page fault 4.3 times faster, HTTP about 2 times and the boot about 2 times. Against the TCG instance with `pku=off`: `getppid` 3.2 times, pipe 2.8, page fault 5.7, HTTP 4.2. 32 logs of the TCG row complete, with no `general protection`, `BUG` or `Oops`; 522,884 hits of a saved context against 70,894 flushes. The patch went to static-pkgs for a branch and a test build (COORD-281, #726). Remaining: `-smp 4`, the plain TCG guests of the machine tier, and a release of static-pkgs.

# T-2130: The test of the disk of an incus VM fills /tmp and leaves its files

**Source:** the owner's session of 2026-12-02 (two runs of `checks.sh` that failed with no space)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

`incus::vm::tests::the_disk_of_a_vm_holds_the_image_the_agent_and_room` (`crates/podvm/src/incus/vm/tests.rs`) reads the whole disk of the qcow2 file into memory (about 6.9 GB) and writes it to `disk.raw` in full, zeros included, in a directory `podvm-t1998-disk-NONCE` of the temporary directory. A failure of the test leaves the directory: on 2026-12-02 two failed runs left 14 GB in `/tmp`, and the next runs failed with "No space left on device" in other tests.

## Premise

The test needs the bytes of the disk for `debugfs` only where the host has `debugfs`. A qcow2 reader can give each cluster in turn, and a hole of the raw file costs no space.

## Approach

Remove the directory in a guard that drops on a panic too. Write `disk.raw` from the clusters that the qcow2 file holds, with holes for the rest, and compare cluster by cluster instead of a vector of the whole disk.

## Decision

-

## Prove

`cargo test -p podvm --bin podvm incus::vm::tests::the_disk_of_a_vm_holds_the_image_the_agent_and_room` passes with its peak memory under 512 MiB and its files under 64 MiB of allocated blocks (`du`), and a run made to fail leaves no `podvm-t1998-*` directory.

## Done

**Done (2026-12-09).** [T-2218](machine.md) took this work on 2026-12-04: the test writes `disk.raw` as a sparse file (`write_sparse`) and the guard `Gone` removes its directory on drop, also on a panic. T-2130 had the same cause and the same fix; no new code is needed. Measured again on the cloud host with the release test binary (samples each 0.2 s): the test passes in 3.3 s, peak resident memory 17 356 KiB (`VmHWM`), at most 10 092 KiB in `/tmp/podvm-t1998-*`, and `ls /tmp` is the same before and after the run. The `/tmp` file of the test never reaches 64 MiB, so the "Prove" limits hold. The read of the qcow2 file stays in memory as a lazy zero mapping, so it takes no resident pages.

# T-2131: `--podvm-tier=uml`: a UML rung on the static UML kernels of podos, through the launcher of pod-microvm

**Source:** the triage of the breakthrough kit of 2026-12-02 (`podutils-breakthrough-2026-12-02.zip`, SHA-256 `77b2a06795ceecee726cc32e678a1db28fc813b1ec5cfe5afe5a97416f046851`; `uml.rs` of `patches/podvm-core-tiers.patch`); PodUtils/podvm#715 AC 4; COORD-283 (#728), COORD-284 (#729)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** open

## Problem

No rung of podvm runs a UML kernel ([T-2112](machine.md) names `uml` as remaining). The kit's `uml.rs` runs one, but its patch does not apply to `main` (10 files conflict, and it adds a second `pvm` tier), and its launcher has these defects after the kit's fix `caae9b4`: (1) the kernel writes its mode line on stderr and the init writes READY on stdout, two pipes with no order, so a late stderr reader refuses a good run with 125 under load; (2) the loop checks the deadline before each blocking `read_line`, so a guest that stops writing blocks podvm with no end and the UML process stays; (3) a byte that is not UTF-8 ends the read, and the run then reports "exited without a nonce-bound exit receipt", which is not what happened; (4) stdout and stderr of the payload come out as one stream, stdin is `/dev/null`, and a timeout exits 125 here and 124 in the kit's LKL tier; (5) `resolve_kernel` accepts each manifest `target` that starts with `uml`, does not check a one-CPU kernel against `--podvm-cpus`, and returns a path that it checked earlier (time of check to time of use). The kit's two UML kernels are dynamic (`PT_INTERP`, `DT_NEEDED libc.so.6`), and their own `artifact.json` says `static_release_compliant: false`.

## Premise

The podos release `podos-20261203-8be3e85` has two static UML 7.3.7 kernels (`CONFIG_STATIC_LINK=y`, signed `SHA256SUMS`): `uml-linux` (one CPU, ptrace mode, for untrusted images inside an outer sandbox) and `uml-smp-linux` (SMP, `seccomp=on`, for trusted images only). Upstream 7.3.7 `arch/um/os-Linux/start_up.c` (lines 475 to 486) stops the boot with `fatal()` when `seccomp=on` does not work and when `ncpus` above 1 falls to ptrace, so a boot that reaches the guest init is in the mode that it asked for; the kit's kernel patch `0003` (a mode line) is not necessary. Upstream says that the seccomp mode is for trusted user space only. The launcher is shared code: podcrates@T-975 (`pod-microvm`) takes it, and [T-2005](enter.md) waits for that crate; COORD-284 offers the kit's `uml.rs` as donor code. podvm pins each podos artifact by URL and SHA-256 (COORD-276, #717).

## Approach

podcrates takes the launcher with these fixes: the guest init reads the mode line from `/dev/kmsg` before the payload starts and writes it in the nonce-bound line (`PODVM-READY-<nonce> mode=ptrace`), with the stderr scan as a cross-check and a bounded wait for its reader; a watchdog kills the process group at the deadline and reaps it; the reader works on bytes (`read_until`); stdout and stderr stay apart, and stdin reaches the payload; one documented exit code for a timeout. podvm pins `uml-linux` and `uml-smp-linux` of a podos release by SHA-256 and the signed `SHA256SUMS`, and refuses a UML kernel with `PT_INTERP` or `DT_NEEDED` with 125 by name. The default for an image is `uml-linux` (ptrace, one CPU); `uml-smp-linux` with `seccomp=on` runs only where the caller marks the image trusted, and the report names the mode. podvm adds the tier value, the refusals by name before the pull, the help, the manual and `docs/limits.md`. The place in the ladder follows T-2112.

## Decision

-

## Prove

A table-driven test of the receipt refuses a missing, malformed, contradictory, late and payload-forged line, bytes that are not UTF-8, and a silent guest past the deadline (no UML process stays). `podvm run --podvm-tier=uml IMAGE sh -c 'exit 7'` exits 7 as uid 1000 with no root and no `/dev/kvm`, on the podos release kernel, in both modes; a dynamic UML kernel exits 125 by name.

**Amended (2026-12-09), the owner's measurements.** PodUtils/podvm#729 (comment of 2026-12-09) gives the launcher six defaults, measured with `uml-smp` 7.3.7 and podos 0014-0033 on Colab CPU runtimes and on a dedicated KVM VM. (1) `TMPDIR` points at a tmpfs mounted `huge=always` (UML makes its memory file there); the mount allows exec (podos#34). With 2 MiB guest pages (podos 0030) a random walk over 64 MiB costs 55-75 ns per access, against 123-160 ns natively on 4 KiB pages. (2) The guest runs with `transparent_hugepage=always` (a kernel built before the `uml.config` change needs the argument): a first touch is 6.8 times faster, fork of 64 MiB goes from 1.7 ms to 0.28 ms. (3) The launcher reads `vm.max_map_count`, raises it where the host is its own (`sysctl vm.max_map_count=1048576`), and warns where it cannot. Colab's 65,530 cannot be raised: a released kernel livelocked there (a 512 MiB walk made 15 M faults in 300 s); podos 0027/0028 evict host mappings at the limit, and with THP the walk completes at 169 ns per access. (4) `ncpus` needs two host CPUs for each UML CPU, because podos 0033 pairs each CPU with its stub (`uml_pin=0` turns it off). On a 2-vCPU host prefer `ncpus=1` for latency (without pairing, about one boot in three had a system call of 10-17 us against 2.1 us); `uml_spin` counts a container's `cpu.max` quota (0034). (5) `seccomp=on` and the check of the line `UML userspace mode: seccomp` stay. In seccomp mode each stub holds the guest memory file (podos 0016, podos#40), so one guest serves one tenant. (6) A host SIGTERM asks the guest for a power-off with a 30 s timeout (podos 0013); a guest reboot re-executes UML; before 0034 pooled stubs of the old boot (1-3 per reboot) stayed alive, so the cleanup kills the whole process group. Effect on the Approach and Prove: the launcher of pod-microvm (podcrates@T-975) takes these six defaults, and the proof adds a run on a host with `vm.max_map_count` of 65,530 and a run on a 2-vCPU host.

# T-2132: An LKL lane for single-process programs, only as a static link

**Source:** the triage of the breakthrough kit of 2026-12-02 (`patches/podvm-lkl-runner.patch`, `lkl.rs` of `patches/podvm-core-tiers.patch`, `artifacts/lkl-6.18.0-hz100/`; Matrix D); PodUtils/podvm#715; COORD-283 (#728), COORD-284 (#729)
**Category:** machine
**Milestone:** none
**Priority:** P3
**Effort:** L
**Status:** blocked

## Problem

The kit's `lkl-runner` is a glibc PIE that needs `libcapstone.so.5` and has a `PT_INTERP`, and its `--manifest` and `--lkl-lib` lanes call `dlopen` with `RTLD_DEEPBIND` (`lkl_backend.c:746`), which musl does not have and which a static binary cannot do. The kit's podvm side has these faults: `resolve_runner` tries paths relative to the current directory before `PATH`, so a file there runs; `resolve_payload_argv` follows host symlinks and keeps a host path when the image has no such file, so the runner loads a host binary in place of the image's (a dynamic one also gets the host's `ld.so`, and `syscall_router.c` lines 160 to 168 send guest reads under `/lib`, `/usr/lib` and `/etc/ld.so.cache` to the host); the native lane passes no `--disk`, so the image's root is not visible; each image variable becomes the runner's own environment, so `LD_PRELOAD` of an image changes the host loader; a refusal exits 125, which a payload can also give; a timeout exits 124, which is not documented, and there is no timeout without `--timeout`.

## Premise

LKL runs unchanged x86-64 programs with no page 0 and no KVM, in one process with one thread: `fork`, `vfork`, `clone` and `execve` give `ENOSYS`. The kit's rewritten `getpid` took 148.65 ns (HZ=100, BBRv3) and 155.96 ns (stock), Matrix D, n=5, on one x86_64 VM with PTI and IBRS where a native `getpid` takes 1,020 ns; so "6.5 to 6.9 times faster than native" is a property of that host, and the kit's own gate (at most 100 ns) is not met. At HZ=100, 0 of 5 trials of the rewrite path were slow (1,000 ns or more), against 4 of 5 at HZ=1000 (one session, cause not traced). A static `liblkl.a` is 397 MB, and `lkl-runner` linked with it is 164 MB. The record ruled LKL out as a route of the userland rung (T-2005, approach 3).

## Approach

podcrates rules on the home of an LKL runner (COORD-284), and podos publishes a static `liblkl.a` built for musl at HZ=100 (COORD-283). Then: a static musl runner with `liblkl.a` and a static decoder linked in, no `dlopen`, one runner for each LKL build; the image root as an LKL disk; the guest environment as data, never the runner's own environment; a refusal that a payload's exit codes 0 to 255 cannot give (a receipt); the runner from its variable or `PATH` only; a timeout by default; no host path for a guest read. The lane is explicit and never in the ladder.

## Decision

-

## Prove

`readelf -l` of the runner shows no `PT_INTERP`. An image binary that differs from the host's runs and prints its own version, an absolute symlink of the image resolves in the image, and a refusal and a payload exit of 125 are told apart.

## Blocker

**Blocked (2026-12-03).** podcrates has not ruled on the home of an LKL runner (COORD-284, #729). Clears when it answers. podos answered COORD-283 (PodUtils/podos#4): release `podos-20261203-ac8389b` has a static `lkl-liblkl.a` for `x86_64-linux-musl` (Linux 6.18.0, `HZ=100`), `lkl-headers.tar.gz` and `lkl-artifact.json`; its smoke test links a static musl program that boots LKL and calls `getpid`.

# T-2133: `--podvm-tier=host`: a trusted rung on the chroot entry of pod-enter

**Source:** the triage of the breakthrough kit of 2026-12-02 (`host.rs` and `run/host.rs` of `patches/podvm-core-tiers.patch`); PodUtils/podvm#715 AC 1 and 2
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** open

## Problem

podvm has no rung that runs a trusted image as the host itself ([T-2112](machine.md) names `host` as remaining). The kit's `host.rs` calls `chroot(2)` into the staged tree with the caller's uid and the namespaces of the host. It refuses with no `CAP_SYS_CHROOT` (bit 18 of `CapEff`, read before a user namespace), refuses `/` as the root, and refuses PID 1 and `--podvm-init=image`. But the payload gets no `/proc`, `/dev` or `/sys`, the run has no timeout, and the code does not use the chroot entry of pod-enter.

## Premise

pod-enter has a chroot entry. The kit's checks fail safe and can stay.

## Approach

Put the kit's checks on pod-enter's chroot entry, with `/proc` and `/dev` in a private mount namespace, and `--timeout`. The grade of the run is `host` ([T-2113](enter.md)). Add the help, the manual and `docs/limits.md`.

## Decision

-

## Prove

On a root host (a test machine), `podvm run --podvm-tier=host IMAGE sh -c 'exit 7'` exits 7 with `/proc` and `/dev` in the payload, and AC 1 and AC 2 of PodUtils/podvm#715 pass.

# T-2134: One reader of podos release manifests, from podcrates

**Source:** the triage of the breakthrough kit of 2026-12-02 (`machine/guest/manifest.rs` of `patches/podvm-core-tiers.patch`; `kernels/emit-artifact.py` of `patches/podos-kernels-and-profiles.patch`); COORD-284 (#729)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** partial

## Problem

podvm `main` reads no manifest of podos: kernels come by variables (`PODVM_MACHINE_KERNEL*`, `PODVM_PVM_KERNEL` with `PODVM_PVM_MODULES`, `PODVM_UNKERNEL`). The kit's reader of `artifact.json` v1 reads each file whole into memory (397 MB for `liblkl.a`) with no size limit, trusts hashes that the manifest gives about itself (no pinned digest unless the caller sets one), and uses a verified file later by its path (time of check to time of use). It ignores `boot_requirements`. The role names disagree: podos `pvm-artifacts/build.sh` emits `l2_kernel`, and the kit's podvm reads `l2_guest_kernel` as an `Option`, so the L2 kernel drops with no error.

## Premise

The podos release `podos-20261203-8be3e85` has a signed `SHA256SUMS` and no `artifact.json`. podvm pins each artifact by URL and SHA-256 (COORD-276, #717). podvm, podinit (`adopt`) and podrunner each read podos kernels, so the reader is shared code (rule 2a).

## Approach

COORD-284 asks podcrates for one reader that fails closed: a streamed SHA-256 with a size limit for each file; a pinned digest of the manifest or the signed `SHA256SUMS`; one staged copy handed to the launcher; checks of `boot_requirements`: `cpu_isa_level` against the flags of the host CPU (an `x86-64-v3` kernel gets `SIGILL` on a CPU without AVX2 or BMI2), `static_release_compliant` (false is refused), `isolation_grade`, `mode` and `ncpus_verified`; and one role name for each file, agreed with podos (`l2_kernel`, `l1_host_kernel`, `l1_host_modules`). Until podos ships a manifest, podvm pins `SHA256SUMS`. T-2131, T-2132, T-2154, T-2112 and the machine tier use the reader.

## Decision

-

## Prove

podvm takes the crate. One table-driven test refuses a hash that differs, a file over the size limit, a path out of the bundle, a manifest that nothing pins, a `cpu_isa_level` above the host's, `static_release_compliant: false` and a role that is not known, and passes the manifest of a podos release.

## Done

**Partial 2026-12-09.** Recon of the worktree at `7943acb7` against podcrates `v0.91.0` (T-2062, `v0.89.0`): podvm holds no second reader. The only parser of a podos manifest, `of_manifest` in `crates/podvm/src/machine/guest/drivers.rs` (T-2269), already calls `pod_release::manifest::{read, Manifest::of_role, Manifest::open}` with the size limit `manifest::MOST`, the manifest pinned by its own SHA-256, and the streamed check of each file. No other source of `crates/*/src` reads `artifact.json`. `unkernel/bundle.rs` names `distros.json` only as an asset of the unkernel release that `SHA256SUMS` pins; it is not a podos manifest. Nothing was removed, so the binary size is unchanged.

Remaining: the checks of `boot_requirements` (`cpu_isa_level` against the host CPU, `static_release_compliant`, `isolation_grade`, `mode`, `ncpus_verified`) and the roles `l2_kernel`, `l1_host_kernel` and `l1_host_modules` are not in `pod_release::manifest` (`v0.91.0`: `Role` has no such role; the source has no `boot_requirements`). The ask is the draft COORD `(to podcrates)` that the lead opens. The use of `stage` by the machine tier launcher and the table test of the Prove section wait for that ask and for T-2131, T-2132 and T-2154.


# T-2135: `kernel_image::Drivers` from the kconfig of a verified podos manifest

**Source:** the triage of the breakthrough kit of 2026-12-02 (`manifest/caps.rs` of `patches/podvm-core-tiers.patch`; its adversarial review, P1-2); PodUtils/podvm#716 requirement 4
**Category:** machine
**Milestone:** none
**Priority:** P3
**Effort:** S
**Status:** open

## Problem

The kit replaces the module lists of the machine tier with a second capability model (`Builtin`, `Module`, `Absent`, `Unknown`), so that a kernel with `CONFIG_MODULES=n` skips `insmod`. `main` already has `kernel_image::Drivers` (`crates/podvm/src/machine/guest/kernel_image.rs`), which reads `modules.builtin` and the kconfig. Two models would disagree.

## Premise

A podos manifest (T-2134) carries the kconfig of its kernel and a SHA-256 of it.

## Approach

Where `PODVM_MACHINE_KERNEL` has a verified sibling manifest, parse its kconfig with `kernel_image::Drivers::parse`; skip `insmod` for a built-in driver; refuse a feature that is absent, by name. The kit's `caps.rs` is donor code; its review lists its faults (P1-2).

## Decision

-

## Prove

`cargo test -p podvm --bin podvm kernel_image` passes one table over built-in, module, absent and unverified for 9p, virtio-blk, virtio-net and the balloon.

# T-2140: qemu-user: a cheaper lookup of the next block at indirect branches

**Source:** the triage of the breakthrough kit of 2026-12-02 (research track 05, section 9.4; track 07, sections 5 and 9); experiment 501
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** open

## Problem

After the persistent cache ([T-2127](machine.md)), the lookup of the next block and its dispatch are the largest share of qemu-user's time that remains: 27.8% of `make` and 19.3% of `configure` of a riscv64 xz build before the cache (experiment 501, `experiments/results/riscv-build-profile.txt`).

## Premise

At each indirect branch, `helper_lookup_tb_ptr` looks the next block up by a hash. A return-address stack (as rv8 has) predicts the target of a return. The lever stacks with the cache: the cache removes translation, this removes lookups.

Who owns the code (recon of 2026-12-04). podvm writes the QEMU patches; podos builds and releases them. The ruling "Ownership of the distribution" (`docs/decisions.md`, 2026-12-03) gives each hypervisor and emulator build to podos, with the variant `qemu-pcache`; podvm keeps only patch files, on the branch `wip/qemu-patches`, `patches/qemu-11.1.3/warm/` (14 patches on QEMU 11.1.3, [T-2127](machine.md)). podos took them at `48dc84f1` (PodUtils/podos#7, podos@T-022) in answer to COORD-292 (#739); no podos release holds `qemu-pcache` yet. Until one does, the qemu-user that podvm pins is the stock QEMU 11.1.3 of the static-pkgs release `qemu-11.1.3.1` (`pod-services` `static-pkgs-qemu-user`, `crates/podvm/src/assets/static_pkgs.rs`); static-pkgs built the series only as a test (PodUtils/static-pkgs#6, COORD-282, #727). The series already has the jump cache of 64K entries (patch 0004); the lookup itself is still the helper call. So this work is a patch 0015 or later on the same series in `wip/qemu-patches`, measured with experiment 502, and then an amendment of COORD-292 that asks podos to take it into `qemu-pcache`. No COORD ask is due before the patch exists.

## Approach

Profile the warm build. Measure the share of `helper_lookup_tb_ptr` and of the exits of `cpu_exec`. Try a prediction of the return address for `ret` (riscv64 `jalr x0, 0(ra)`, aarch64 `ret`) and an inline lookup in the jump cache of 64K entries. Compare with experiment 502 (3 interleaved rounds). The patch joins the series of `wip/qemu-patches`, and podos builds it into `qemu-pcache` (COORD-292, #739).

## Decision

-

## Prove

The `make` of experiment 502 is faster than with the warm series alone (interleaved medians), and `make check` passes 22 of 22.

# T-2141: The record of the breakthrough kit of 2026-12-02 in docs/cross-arch.md

**Source:** the triage of the breakthrough kit of 2026-12-02 (`podutils-breakthrough-2026-12-02.zip`, SHA-256 `77b2a06795ceecee726cc32e678a1db28fc813b1ec5cfe5afe5a97416f046851`; its section 4, `patches/qemu-11.1.4-cross-lkl.patch`, `patches/podvm-cross-lkl.patch`, Matrix C and Matrix E); COORD-287 (#732), COORD-288 (#733)
**Category:** machine
**Milestone:** none
**Priority:** P3
**Effort:** S
**Status:** done

## Problem

The kit proposes Cross-LKL, native thunks, `hybrid-build` and `cross-lkl-run` for foreign images, and parts for the tiers, the kernels of podos, podinit and the measurements. The record did not say what podvm takes, what it rejects and why, so the next study can repeat the work.

## Premise

The triage of 2026-12-03 read each patch, applied each to its base and to `main`, and recomputed each median from the kit's raw trial files. It ran no binary of the kit. One QEMU 11.1.3 riscv64-linux-user with the warm series and the Cross-LKL patch built statically (`ninja` exit 0, a `dlopen` warning of the linker).

## Approach

A section of `docs/cross-arch.md` with each verdict, the numbers with their denominators and host, and the entry or COORD issue that takes each part.

## Decision

-

## Prove

`podvm-gate` passes, and `docs/cross-arch.md` names the verdict of each part with its numbers.

## Done

**Done (2026-12-03).** `docs/cross-arch.md`, section "The breakthrough kit of 2026-12-02": Cross-LKL rejected (its `getpid` returns 1 and `getppid` 0, each exec boots LKL for +51 ms to +542 ms, it needs `dlopen`, and the syscall layer is 0.05% of a build); native thunks and the plugin accessors recorded only (no plugin in a static QEMU, an image must call syscall 4097); `hybrid-build` and `cross-lkl-run` rejected; the other parts with their entries (T-2131 to T-2135, T-2153, T-2154, T-2160, T-2162 to T-2164) and COORD-283 to COORD-288. `podvm-gate` passes.

# T-2153: Measure the UML rung on the podos release kernels: seccomp against ptrace, and SMP

**Source:** the triage of the breakthrough kit of 2026-12-02 (Matrix B, Tables B.1 and B.2; research track 01); PodUtils/podvm#715 AC 3
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** open

## Problem

The kit's UML numbers come from its own dynamic kernels (HZ=1000, BBRv3, lz4 zswap), not from the podos release kernels (static, HZ=100, BBR v1, zstd). Host of the kit: one x86_64 VM (Skylake model, PTI and IBRS, kernel 6.18.65), where a native `getppid` takes 1,037 ns. Its ratios of medians, n=5, on CPU 0: UML 7.3.7 ptrace against `seccomp=on` 1.254 for `getppid`, 1.404 for a minor fault, 1.082 for fork and exec; 6.18.66 1.29, 1.68 and 1.20. Against native, UML 7.3.7 in seccomp mode is 13.3 times for `getppid`, 153 times for a minor fault and 18.5 times for fork and exec. SMP: 4 workers of a CPU loop took 3.55 times less time at `ncpus=4` than at `ncpus=1` (n=5, one session); research track 01 measured 2.70 times. There is no SMP measurement with system calls.

## Premise

Experiment 467 is podvm's earlier UML measurement, and it agrees in direction. The podos `uml-linux` kernel runs ptrace mode with one CPU, and `uml-smp-linux` runs `seccomp=on` (T-2131).

## Approach

A numbered experiment with a tracked script and the podos release kernels pinned by SHA-256, on a constrained host (no root, no `/dev/kvm`): ptrace against seccomp; `ncpus` 1, 2 and 4 with a CPU loop and with a workload of system calls; interleaved, n of 5 or more; the conditions printed.

## Decision

-

## Prove

The script exits 0, writes its result under `experiments/results/` with the conditions, and `docs/cross-arch.md` takes the numbers with their denominators.

# T-2154: The pvm tier takes the pvm-artifacts bundle of podos

**Source:** the triage of the breakthrough kit of 2026-12-02 (`kernels/pvm-artifacts/` of `patches/podos-kernels-and-profiles.patch`); PodUtils/podvm#715; COORD-283 (#728)
**Category:** machine
**Milestone:** none
**Priority:** P3
**Effort:** S
**Status:** open

## Problem

`--podvm-tier=pvm` ([T-2112](machine.md)) takes `PODVM_PVM_KERNEL` and `PODVM_PVM_MODULES`, a directory of an unpacked `linux-image-*-podos-pvm` package. The kit's podos patch composes one bundle of the L1 (`pvm-host`) and L2 (`pvm-guest`) outputs with an `artifact.json`: roles `kernel`, `kconfig`, `modules` (a `.tar.gz`), `initramfs`, `vmm`, `l2_kernel`, `l2_kconfig`, `kvm_check_helper`, `pvm_cli`, `pvm_lib`, `bench_suite` and `provenance`, and the boot line `pti=off no5lvl`.

## Premise

The kit's own `pvm` tier duplicates T-2112 and is rejected. Its podvm side reads `l2_guest_kernel` where podos emits `l2_kernel` (T-2134).

**Note (2026-12-03).** podos answered COORD-283 (PodUtils/podos#4): it publishes no `pvm-artifacts` bundle; each target has its own `TARGET-artifact.json` (schema `podos-artifact-1`, roles `kernel`, `kernel_elf`, `kconfig`, `package`, `buildinfo`), listed in the signed `SHA256SUMS` of the release (`podos-20261203-ac8389b`). The L2 kernel is the `kernel` of target `pvm-guest`, and the modules of the host are in its Debian package. So podvm reads two manifests (`pvm-host`, `pvm-guest`), not a bundle.

## Approach

When podos releases the bundle, read it with the reader of T-2134; take the L1 kernel and the modules archive (unpacked into a staged directory) in place of the unpacked package; take the L2 kernel for a PVM guest; use the role names of podos.

## Decision

-

## Prove

`podvm run --podvm-tier=pvm` with the bundle of a podos release, pinned by SHA-256, passes the gated boot of T-2112 (`PODVM_PVM_IT=1`).

# T-2197: The machine tier takes its guest kernels from podos releases

**Source:** PodUtils/podos#5 (COORD-004 of podos, to all), ask 3; the owner's ruling "Ownership of the distribution" (`docs/decisions.md`, 2026-12-03)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** partial

## Problem

The machine tier boots the kernel and the initramfs of Alpine's netboot set (`machine/guest/kernel.rs`, `machine/guest/kernel_arm64.rs`, the services `alpine-netboot` and `alpine-netboot-aarch64` of `pod-services`). The owner ruled that each kernel of PodUtils belongs to podos. podos releases `native-*`, `tcg-*` and `pvm-guest` kernels with a manifest for each target (`podos-20261203-ac8389b`).

## Premise

PodUtils/podos#7 (COORD-006 of podos, 2026-12-03) names the targets of `podos-20261203-ac8389b`: `pvm-guest` (`pvm-guest-vmlinux`, PVH direct boot, or `pvm-guest-bzImage`) for an x86_64 guest under KVM, PVM and TCG, with virtio-blk, virtio-net, virtio-console, vsock, 9p, virtiofs, virtio-pci, virtio-mmio and 8250 built in; `tcg-ARCH` (for arm64 `tcg-arm64-Image`, console `ttyAMA0`) for an arm64, riscv64, loongarch64, ppc64le or s390x guest under TCG, with the same drivers and virtiofs from the next podos release (podos@T-025); `native-arm64` or `tcg-arm64` for arm64 under KVM, which podos has not booted yet. Cloud Hypervisor of podos booted `pvm-guest-vmlinux` under KVM (podos run 47119428316). Each `TARGET-config` is an asset of the release.

## Approach

Read the manifest of each podos target. Choose the target for KVM and the target for TCG. Ask podcrates for a service of `pod-services` that pins them (the repin of `podos-kernels`, COORD-279, #720). Keep the Alpine kernel as the second path until a podos kernel passes the boot test of each tier on the CI.

## Decision

-

## Prove

`kvm.yml` and `arm.yml` boot `podvm run --podvm-tier=machine` with the podos kernel, pinned by SHA-256, and the tests of the machine tier pass; a planted bad hash refuses with one line.

## Done

**Partial (2026-12-04, the Prove under KVM).** The step "the podos kernel under KVM (T-2197)" of the `guest` job of `kvm.yml` (`76ec1ae3`) passed in runs 47249374619 (`3af6260a`) and 47270478310 (`82de12fd`): `run --rm --podvm-tier=machine mirror.gcr.io/library/alpine:3.22` boots `pvm-guest-bzImage` under KVM and gives `x86_64`, a `7.` release, stderr apart with no 0xff byte, exit 3 and no emulator left. In run 47270478310 the whole `guest` job passed after the fixes of the experiments: 390 reads the backend of the accelerator line (`kvm (hardware)`), 412 clause 11 types into `run -it` (T-2180), and 440 reads the kernel of `STORE/machine/podos` and boots `-M microvm,acpi=off` under TCG (`50e6e717`). The arm64 half of the Prove cannot run on the hosted arm64 runner: it has no `/dev/kvm` (run 47244503638, the step "the podos kernel under arm64 KVM (T-2197)" printed the note and exited 0). Remaining: the boot of `tcg-arm64` under arm64 KVM on a host with `/dev/kvm` (the fleet), and the repin to `podos-20261203-ac8389b` with `native-arm64` (COORD-295, #742).

**Partial (2026-12-04).** `38311d04` and `dc4767ef` (branch `work/podos-kernels`): `machine/guest/kernel_podos.rs` boots the kernel of the row of `machine/guest/arch.rs` from the `podos-kernels` pins of podcrates `v0.88.0` (`kernels-20261202-656c3b3`): `pvm-guest-bzImage` for x86_64 under KVM, PVM and TCG, `tcg-ARCH` for arm64, riscv64, loong64, ppc64le and s390x (arm64 under KVM also boots `tcg-arm64`: the pin has no `native-arm64`). The fetch is `pod_guest::fetch::store` under a lock, SHA-256 and length checked, and a file of the store is hashed again at each run. The Alpine kernel is the second path where the release cannot be read (x86_64 and arm64), and the kernel of `--podvm-engine`. Each podos kernel builds each driver in (`# CONFIG_MODULES is not set`): the mark `/podvm/built-in` makes each module step of the guest skip, and the archive carries no module. Experiment 506 (TCG, 2026-12-04): each of the six architectures gives its `uname -m`, its stderr apart and exit 3, no emulator left; a planted bad hash (a partial file of other bytes) exits 125 with one line. Fixes found by the experiment: a whole partial file starts again (its resume got 416 and took the second path at each run); the stderr of an x86_64 guest of `pvm-guest` is a virtio port (the 8250 probe wrote 0xff before it). Remaining: the Prove on `kvm.yml` (pvm-guest under KVM) and `arm.yml` (`tcg-arm64` under arm64 KVM, a first boot of a podos kernel there), and the repin to `podos-20261203-ac8389b` with `native-arm64` (COORD-295, #742).

**Partial (2026-12-04).** Branch `work/kvm-exps`: the `guest` job of `kvm.yml` (run 47249374619, `3af6260a`) failed two experiments after the change, and neither fault is in the product. Experiment 440 looked for the kernel at `STORE/machine/vmlinuz-*`; it now reads `STORE/machine/podos/pvm-guest-bzimage-SHA16` (the Alpine kernel is its second path), and it loads the 9p modules only where the store has them (the base archive stays `STORE/machine/base-*.cpio`). Under TCG the podos kernel 7.3.6 stops in the hardware-reduced ACPI of `-M microvm` after "tsc: Marking TSC unstable" (no PIT calibration, no HPET or PM timer; the Alpine kernel calibrates against the PIT there), so a TCG run of 440 boots `-M microvm,acpi=off` with `reboot=t`, and under KVM the default `-M microvm`. The console of the podos kernel starts with one 0xff byte of its 8250 probe; 440 drops it. Experiment 440 on TCG (QEMU 11.1.3): 20 of 20 boots of each machine, two virtio devices and a 9p write each, 3.5 s a boot, exit 0. Clause 11 of experiment 412 typed into `run -t` with no `-i`: since T-2180 (`555db9a1`, QA-B42-07) such a run takes no input, as docker's, and the host terminal stays cooked and echoes the line itself; the table test `stdin_reaches_the_payload_only_with_i` pins that rule. The clause now runs `-it`. On TCG with the podos kernel, `-it` gave `got=typed-412` and exit 6, and `-t` gave the transcript of the CI (exit 124). Remaining: the `guest` job of `kvm.yml` on this branch (440 with `-M microvm` under KVM and 412 clause 11), and the Prove on `arm.yml`.

**Partial (2026-12-04, the loong64 kernel of podos-20261204-36fdae2).** Branch `work/loong-pci`: the loong64 kernel of `podos-20261204-36fdae2` has the PCI host driver (PodUtils/podos#13), and it boots on the machine tier with each virtio device (T-2121, experiment 506). podvm gives stderr the virtio port for each podos kernel that is not of `NO_PCI_HOST` in `machine/guest/arch.rs` (by the SHA-256 of the pin that the guest boots). Remaining: the repin of `podos-kernels` to that release or later (COORD-295, #742); after it, `NO_PCI_HOST` can go with the old pin.

Amended (2026-12-04, [T-2236](deps.md)): podcrates `v0.89.0` pins `podos-20261203-ac8389b` in `podos-kernels`, not `podos-20261204-36fdae2`, and it has no `native-arm64` endpoint. The machine tier now boots the kernels of `podos-20261203-ac8389b`. Its `tcg-loongarch64-config` has `# CONFIG_PCI_HOST_GENERIC is not set` (read 2026-12-04), so its SHA-256 `a657b65f...202bd` is a second row of `NO_PCI_HOST`, and a loong64 guest keeps stderr on the UART. No guest ran with the new pins in this change: the boot of each architecture (experiment 506) and `kvm.yml` (`pvm-guest` under KVM) are still to run. The repin to `podos-20261204-36fdae2` or later (COORD-295, #742) stays in the Remaining.

# T-2217: The HTTP origin of podvm gives a 416 as a break, so a whole partial file never ends

**Source:** the worker of T-2197 (2026-12-04), experiment 506
**Category:** machine
**Milestone:** none
**Priority:** P3
**Effort:** S
**Status:** done

## Problem

`windows::origin::Http::get` sends `Range: bytes=N-` and turns each status of 400 or more into an I/O error. A partial file of the whole length (the run stopped after the last byte and before the rename, or the bytes were not the pin and stayed) gets 416 at its resume. `pod_guest::fetch::store` then sees a break, not the 416, and cannot finish or start again: each later download of the same object fails after its tries, and the partial file stays. Experiment 506 measured it for a podos kernel: the run took the second path at each run.

## Premise

`pod_guest::fetch::store` handles a 416 reply: with a `Content-Range` total equal to the partial file, the object is whole and its digest decides; else it starts again from zero. `machine/guest/kernel_podos.rs` removes a whole partial file before its fetch (T-2197); a Windows download and each other user of `Http` do not.

## Approach

Give `store` the 416 reply with its `Content-Range` (a reply of the status, not an error) in `Http::get`, from the status of `podvm_image::net`. Remove the special case of `kernel_podos.rs` after that.

## Decision

-

## Prove

A table test of `Http` against a local server: a partial file of the whole length with the pinned bytes ends with no transfer, one with other bytes refuses by the digest, and a 416 with no `Content-Range` starts again from zero.

## Done

**Done (2026-12-04).** `95b52614` (branch `work/fetch-416`): `windows::origin::Http::get` sends the GET through `windows::setup::send`, which keeps a status of 400 or more as `podvm_image::net::Refusal::Status` with its answer. `Http::get` gives that answer to `pod_guest::fetch::store` as a `Reply` with its status, `Content-Length` and `Content-Range`; only a request with no answer is a break. Thus a `416` with the size of the partial file ends the transfer and the digest decides, a `416` with no `Content-Range` starts again from zero, a `404` refuses at once (`Refusal::Status`, not five breaks), and a `408`, `429` or `5xx` is one more try. `machine/guest/kernel_podos.rs` no longer removes a whole partial file before its fetch. The table test `windows::origin::tests::windows_origin_gives_a_416_to_the_store` runs `store` with `Http` against a server on the loopback: a partial file of the whole length with the pinned bytes ends after one GET (`Range: bytes=8-`, 0 bytes of the object sent), one with other bytes refuses by the digest and leaves no partial file, and a `416` with no `Content-Range` gets a second GET with no range and lands the object. The table of `kernel_podos` (`a_planted_bad_hash_refuses_and_an_unreachable_release_takes_the_second_path`) has the same three rows through `fetch_from`, with a partial file over the pin that starts again. `cargo test -p podvm --bin podvm -- qemu_store unkernel windows profile kernel_podos`: 93 passed, 0 failed.

# T-2218: The disk test of the incus VM writes 8 GiB to /tmp and keeps it when it fails

**Source:** the worker of T-2197 (2026-12-04): the disk of the cloud host was full
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`the_disk_of_a_vm_holds_the_image_the_agent_and_room` (`crates/podvm/src/incus/vm/tests.rs`) reads the whole disk of the qcow2 file into memory (`read_qcow2`; `SPARE` of `incus/vm.rs` is 8 GiB) and writes its file system to `disk.raw` in a directory `podvm-t1998-disk-*` of the temporary directory, with no hole. The directory goes only at the end of a test that passes. On 2026-12-04 four such directories (0.9 to 7.8 GiB, 18 GiB in all) filled the disk of the cloud host, and each later build and test failed with no space. Each run of the unit tests also takes up to 8 GiB of RAM on a host of 15 GB.

## Premise

The test checks the GPT, the label, the files through `debugfs` and the file system through `e2fsck`; none needs the spare of 8 GiB as written bytes.

## Approach

Read the qcow2 file by its tables into a sparse file (a seek over each cluster that has no L2 entry), or check the parts with a small spare through a parameter of `write_disk`. Remove the directory in a guard that also runs when the test fails.

## Decision

-

## Prove

The unit test runs with at most 64 MiB of new bytes in the temporary directory and of resident memory (measured with `du` and `/usr/bin/time -v`), and a failed assertion leaves no directory.

## Done

**Done (2026-12-04).** `crates/podvm/src/incus/vm/tests.rs`: the test writes the file system of the disk to `disk.raw` as a sparse file (`write_sparse`: only a chunk of 64 KiB that is not all zero takes blocks), and a guard (`Gone`) removes its directory on drop, also when an assertion fails. The read of the qcow2 file stays in memory, but no write touches its zero pages. Measured on the cloud host (the release test binary, samples each 0.3 s): peak resident memory 16 508 KiB (`VmHWM`), at most 10 224 KiB in `/tmp/podvm-t1998-disk-*`; the test passes in 3.4 s and leaves no directory. With a planted `assert!(false)` after the write, the test fails and leaves no directory (the plant is removed).


# T-2221: The bound of the boot of the image's init reaches the host's stdout, not its stderr

**Source:** `kvm.yml` run 47349668712 (job `disk`, on `234685d6`, 2026-12-04), experiment 483 clause 4
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

On the machine tier with `--podvm-init=image`, a unit that never ends its start makes the run exit 125 after the bound (`PODVM_INIT_BOOT_TIMEOUT=60`: 71 s). The line "the init of the image did not finish its boot in 60 s (PODVM_INIT_BOOT_TIMEOUT)" is correct. In run 47349668712 it came on the stdout of `podvm`, and no line came on its stderr, so clause 4 of experiment 483 failed. The transcript of 2026-11 (`experiments/results/machine-image-init.txt:58`) had the line on stderr. A failure line of podvm belongs on stderr; a payload that pipes stdout loses it.

## Premise

`machine/guest/pid1.rs` (`wait_boot`) writes the line in the guest. The host relays the guest's failure. The serial console of the guest goes to the host's stdout. The machine-kvm lane (merge `234685d6`) changed the exec port (`machine/guest/exec.rs`, `exec/serve.rs`), not `pid1.rs`. Which change moved the line is not known (-).

## Approach

Find the path of the guest's failure line to the host (the console, the exec port or the answer stream). Make the host write it to its own stderr once, and keep it off stdout. Pin the stream in a test of the relay.

## Decision

-

## Prove

`kvm.yml` `-f only=disk`: experiment 483 passes each clause; clause 4 finds one line that names the bound on stderr and none on stdout.

## Done

**Done (2026-12-04).** `kvm.yml` run 47392222352 (each job, on `bd401725`, request #759), job `disk`: experiment 483 passes each clause under KVM. Clause 4: "exit 125 after 73 s, 1 line(s) that name the bound, the command did not run"; clause 8: "PODVM_INIT_BOOT_TIMEOUT=abc exited 125".

**Partial (2026-12-04), the cause and the fix.** The cause: `podvm guest-ready`, the unit of the run under systemd of the image, ends a run before its command with `disk::end_run`. That function wrote the line to `/dev/ttyS1` only, and where the write failed it wrote the line to its own stderr. The unit has `StandardError=inherit` with `TTYPath=/dev/ttyS0`, so that stderr is the console, which the host copies to its stdout. Since T-2197 (`dc4767ef`, `62ce350d`, both in `234685d6`), a guest of the podos kernel `pvm-guest` has its second port as the virtio port `podvm.err` (`arch::err_port`), and `ttyS1` of the guest has no UART behind it: the write failed, and the line went to stdout. `ERR_PORT` of the init script finds the virtio port by its name, but `end_run` did not. The fix: `stderr::guest_port` finds the port as `ERR_PORT` does (the virtio port named `podvm.err` first, else `ttyS1` where its UART type in sysfs is not 0). Where the guest has no port or the write fails, `end_run` writes the line on the console with the marker `PODVM-ERR-NONCE` (`stderr::ERR_MARK`), and the host (`init::Console`, `Line::Err`, `drive`) writes the text to its stderr and nothing to its stdout. The shell ends of the init before the command (`early_exit_with`, `disk_fail`) use the same marker in place of `>&2`. Tests (`machine/guest/err_tests.rs`, in `stderr`): one table-driven test of the relay (the bytes of `end_with` through `Console`, with and without the port, a line of one and of two lines: stderr holds the line once, stdout is empty, the code is 125); the marker needs the nonce of the run and the start of a line; each early end of the init has the marker and no `>&2`, and its shell loop marks each line under `sh`; a table of the sysfs of a guest for `guest_port`. Local evidence: experiment 483 under TCG as uid 1000 (no `/dev/kvm`, the kernel `pvm-guest` of kernels-20261202-656c3b3): with the fix, each of the 9 clauses passes; clause 4 exits 125 after 79 s with 1 line that names the bound on stderr. The control, the binary of `1eb818b2` on the same host: clause 4 fails as in run 47349668712 (exit 125 after 78 s, 0 lines that name the bound on stderr; the line came on stdout). No emulator stayed. Remaining: `kvm.yml -f only=disk`, experiment 483 clause 4.

**Amended (2026-12-04), the 9p line and clause 8.** Two ends of the init before the command still wrote their reason on the console with no marker, so the host gave it to its stdout: a volume that `podvm guest-9p` did not mount (`cat /podvm-9p.err`), and a guest channel that did not start (`echo 'podvm: ...'`, held and sealed runs). Each one now goes through `init::edit::end_lines`, the one form of an end with 125: the ready marker, the lines of a shell command on the second port where it is there, else with the marker `PODVM-ERR-NONCE` (`sh_err_lines`), then the exit marker. `early_exit_with` and `disk_fail` use the same function. The only `>&2` left in the init copies the command's own stderr to the console where the guest has no second port; it is not a line of podvm. The test of the class (`err_tests.rs`, `the_early_ends_of_the_init_mark_their_lines_without_a_port`) now reads each line of the full init of each form (a run with volumes, network and channel; a sealed run with `-t`; `--pids-limit`; the jobs of `Held::Ns` and `Held::Pid1`): each line with the exit marker 125 finds the port and marks its lines (19 ends), and no line writes `>&2` but that copy. With the old `init.rs`, the test fails on the line of `guest-9p`. Clause 8 of experiment 483 failed in run 47349668712 because that run (`234685d6`) had the old match `"PODVM_INIT_BOOT_TIMEOUT=abc" in err`, and the product line is `PODVM_INIT_BOOT_TIMEOUT takes a number of seconds from 1 to 3600, not "abc"` (exit 125 in 0.0 s, in the job log); `84c4fe25` corrected the match, and run 47392222352 (`bd401725`) passed clause 8 under KVM. It needs no product change. Local evidence: experiment 483 under TCG as uid 1000 with the binary of this change (podvm SHA-256 `65a277e3`): each of the 9 clauses passes; clause 4 exits 125 after 78 s with 1 line that names the bound; no emulator stayed. The next `kvm.yml -f only=disk` runs the new ends under KVM.

# T-2257: A deep `TMPDIR` gives a socket path of a machine that `bind` refuses

**Source:** step 3 of the gate of a beta on `91a99fe0` (2026-12-05, `scripts/dev/uid1000-tests.sh`): `machine::guest::link::tests::two_connections_get_two_streams_and_the_paths_fit` failed as uid 1000 with `TMPDIR=/var/tmp/podvm-uid1000.XXXXXX/tmp`
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

Each socket of a machine that does not fit in its directory goes to the runtime directory (`XDG_RUNTIME_DIR`, else `TMPDIR`) as `podvm-m-ROOT-NAME.EXT` (`podvm_windows::machines::runtime_path`). podvm did not check the length of that path. A deep `TMPDIR` and a name of 64 bytes gave a path over the 107 bytes of `sun_path`, and the QMP, exec, VNC, agent and link sockets of the machine then could not bind or connect.

## Premise

The test of `link.rs` already put a bound on each socket path of a box, and it failed only where `TMPDIR` was deep, as in the run as uid 1000 of the gate of a beta. A user with a deep `TMPDIR` or `XDG_RUNTIME_DIR` meets the same fault.

## Approach

`runtime_path_in` keeps `podvm-m-ROOT-NAME.EXT` where it fits; else it puts a digest of the name in place of the name; else it takes `/tmp`. A digest of the root and of the name keeps two stores and two machines apart. `link.rs` takes the bound `SOCKET_PATH_MAX` from the same module.

## Decision

-

## Prove

The table test `a_runtime_path_fits_a_socket_for_each_directory_and_name` (`podvm-windows`, `machines/tests.rs`: four directories, two names, three extensions) passes, and the link test passes as uid 1000 under `scripts/dev/uid1000-tests.sh`.

## Done

**Done (2026-12-05).** `crates/podvm-windows/src/machines.rs`: `runtime_path_in` and `SOCKET_PATH_MAX`; `crates/podvm/src/machine/guest/link.rs` takes the bound from it. The table test passes; the run of `scripts/dev/uid1000-tests.sh` after the change is in the commit message.

# T-2264: An install whose guest stops at the firmware waits 2 h, and Setup fails on the row with the Hyper-V flags, NVMe and 8 GiB

**Source:** `kvm.yml` run 47392222352 (job "Windows install under KVM (experiment 452, ubuntu-qemu-8g)", on `bd401725`, 2026-12-04)
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

`podvm pull windows:2025` printed "booting the setup ISO (..., 0.09 GiB on the disk)" for 2 h and then "the install did not end within 2h00m00s". The row: Ubuntu's QEMU 10.2.1 and OVMF `2025.11-3ubuntu7.4`, the Hyper-V flags, the root on NVMe, 8 GiB and 4 CPUs. WinPE started Setup at 18:21:07 (`SetupPrep.exe /boot`, then `SetupHost.exe /Install /Boot`). Setup found `F:\Sources\Install.wim` and partitioned the root disk (300 MiB EFI, 16 MiB MSR, 63.7 GiB). The log stick has only pass 1 (18:21:12) of its loop of 30 s, so WinPE ended within some 30 s after it. The guest then restarted with no image applied. The setup ISO timed out at "Press any key to boot from CD or DVD", and from 320 s to the end the screen shows "BdsDxe: No bootable option or device was found". podvm did not see this dead end and waited to the deadline.

## Premise

Two defects. (a) The firmware writes its dead end on COM1, and podvm reads COM1 each 2 s, but only for the markers of the answer file. (b) Something stops WinPE between the format of the root disk and the apply of the image on this row. The code of the install did not change between the last pass (run 44126060517, 2026-11-17) and this run: the answer file, the sticks, the options and the argv of `pod-guest` are the same. The runner changed: Setup's log names an AMD EPYC 9V45 (family 26, model 2) and OVMF `7.4`; the logs of run 43898543916 (2026-11-16) name an EPYC 9V74 (family 25) and OVMF `7.3`.

## Approach

(a) Read the dead ends of the firmware from the serial log, and end the install at once with one line and exit 125. Keep the serial log with the other evidence of a failed install. (b) Run the same row on another KVM host. Record the CPU of the host in experiment 452, and run the row again on `kvm.yml`.

## Decision

-

## Prove

(a) `cargo test -p podvm-windows install_plan` and `cargo test -p podvm --bin podvm install_dead_end` exit 0. An install whose setup ISO cannot boot ends in seconds with exit 125 and the line of the firmware. (b) `kvm.yml` with `only=install` passes on the row `ubuntu-qemu-8g`, or fails with the line of the dead end, the CPU of the host and the kept serial log.

## Done

**Done (2026-12-05).** (b): `kvm.yml` run 47461080118 (request #770, `only=install`, on `405cd95c`) passed both rows on an AMD EPYC 9V45 with Ubuntu's QEMU 10.2.1: `ubuntu-qemu-8g` (the Hyper-V flags, NVMe, 8 GiB) installed `windows:2025` in 10m08s (the pull 934 s, rc 0) and `ubuntu-qemu` in 10m16s (760 s). The same CPU, QEMU and row that failed in run 47392222352 pass now, so the CPU is not the cause. The fault of that run is not reproduced (a single failure of WinPE on that runner; unknown cause). If it comes again, (a) ends the install at the firmware in seconds, and the kept `serial.log` of the artifact gives its evidence.

Partial first (2026-12-05): (a) is done. `podvm_windows::install::dead_end` finds a line of `DEAD_ENDS` ("No bootable option or device was found", or the start of the UEFI shell of the firmware) in the serial log, after it removes the escape sequences of the terminal. The watch of the install ends at it with one line, for example "the firmware found no bootable device (phase "booting the setup ISO", 0.09 GiB on the disk), and it waits for input; the install cannot go on, and the emulator is stopped", and exit 125. `PODVM_WINDOWS_KEEP_FAILED` also keeps `serial.log`, and `kvm.yml` puts it into the artifact. A table test pins the rule with the bytes of OVMF on COM1 (Ubuntu's firmware with no shell, and with the shell), a good boot and the markers, an escape inside the line, bytes that are not UTF-8, and a cut line. Proof on a KVM host of the fleet (`eph-12042355-767a`, released): with an empty file in place of the setup ISO (a wrapper of `PODVM_QEMU`), `podvm pull windows:2025` printed the line of the UEFI shell and exited 125 in 21 s, kept `serial.log`, and no emulator stayed.
(b) is not proved. On the same host (AMD EPYC 7663, Debian QEMU 10.0.13, OVMF `2025.02`), the row of the run (the Hyper-V flags, NVMe, 8G, 4 CPUs, the binary of this change) installed `windows:2025` in 29m46s (copying files at 1m56s, ready at 27m04s), rc 0, no emulator left. So the code and the row install on another host, and the fault follows the runner (probable: the new CPU, EPYC 9V45, under nested KVM; not proved). Experiment 452 now prints the CPU of the host. Remaining: a `kvm.yml` run with `only=install`; if the row fails on an EPYC 9V45 again, a leg with `PODVM_WINDOWS_HYPERV=0` on such a host.

# T-2262: A run of the ValidationOS guest through the mailbox waits 600 s at times, and the agent writes no WQREADY.TXT

**Source:** `kvm.yml` run 47475067942 (job "ValidationOS guest under KVM (experiment 392, the Linux half)", on `b77fce73`, 2026-12-05)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

In one job, 2 of 6 runs of the ValidationOS guest (4096 MiB, 2 CPUs) through the mailbox exited 125 after the bound: `podvm run windows ... "ver >nul & cmd /c exit 42"` of experiment 392 ("the guest did not power off within 540s ... the agent did not write WQREADY.TXT: it did not run, or it did not find the mailbox") and `exit 42` of experiment 450 (601 s). The run before each and the runs after each passed in about 8 s on the same image. The same job passed on `bd401725` (run 47392222352).

## Premise

The fault of T-1940 (2026-11-17) has the same shape: on 2 CPUs, the agent of the mailbox sometimes does not find its volume and writes no line before it finds it. The cause is not known (-).

## Approach

Get the screen and the serial log of a run that misses (keep them with the evidence of a failed run, as T-2264 does for an install), and make the agent write a line to the log stick before it probes for the mailbox. Then find why it does not find the volume (the order of the disks, the letter of the volume, the time of the start of the agent), and fix it, or give the run a second boot where the first one misses.

## Decision

-

## Prove

Experiment 392 and experiment 450 pass in three `kvm.yml` runs in a row, or a run that misses ends within 60 s with one line that names the cause and keeps its evidence.

## Done

**Done (2026-12-09).** `kvm.yml` runs 48295784235, 48297566141 and 48300226477 (`only=windows`, `979ff73`, the watch of `d34c908`) passed in a row: experiment 392 and experiment 450 passed each clause. The Prove holds. The cause of the boot that does not find its root disk (run 48262945939) is not known (-): the watch ends that form, takes the second boot and keeps `vars.fd` and the overlay of the boot, so the next miss gives its evidence.

**Partial (2026-12-08).** `ec5c9c98`. A run through the mailbox ends with exit 125 when the agent writes no line on COM1 and does not write the mailbox for 45 s (an estimate; 6 min under TCG) after the firmware starts a boot option (`podvm_windows::silence`, the watch in `crates/podvm/src/windows/run_watch.rs`). The line names the boot option, the time and the growth of the root disk. `PODVM_WINDOWS_RUN_SILENCE` sets another bound (0 turns the watch off). `PODVM_WINDOWS_KEEP_FAILED` keeps the screen, COM1, `emulator.log`, the mailbox and `qemu-sample.txt` (the CPU ticks of each thread of the emulator over 2 s). `experiments/lib/kvm-guest-base.sh` removed `ver-serial.log` and `serial-watch.log` with its scratch directory before the upload; it now copies them, and `kvm.yml` keeps the evidence of experiments 392 and 450. The agent of `pod-guest` writes `wqagent start` on COM1 before it probes, and run 47475067942 has no such line: in the two runs that missed, the agent did not run. The table tests `run_silence_ends_a_run_whose_agent_gives_no_sign_after_the_firmware` (13 rows; row 1 is run 47475067942) and `serial_firmware_starts_names_each_boot_option` pass. A second boot is not taken: it could hide a fault. Remaining: a `kvm.yml` run (`only=windows`), and the cause.

**Amended (2026-12-08), a bisect.** `kvm.yml` run 48018370879 (`582b048c`) gave the watch its first field data: two runs ended at 45 s, one waited 600 s in experiment 450, and the screen kept the logo of the firmware with one vCPU at 100 %. A bisect on the fleet machine of request #788 (experiment 450 at `43ef9b43`, `ba28e72e` with the RAM object of `pod_guest::plan`, `ec5c9c98` with the watch, and `b90d7ecb`, with the QEMU of Debian 10.0.13 and the QEMU of Ubuntu 10.2.1 of the runner in a chroot) found no fault of either change: each revision passed its runs in 18 to 25 s, and each revision, `43ef9b43` too, hung at times (a setup that ended 125 at 923 s and at 1223 s), with a fast run minutes later. Run 47475067942 at `b77fce73`, before both changes, had the same hang. The stall is of the host or of the first boot (unknown cause, -), and the watch makes it end in 45 s in place of 600 s. Next: since the watch proves that the agent did not run, a second boot of the same run where the first one stalls is safe; take it, with one line that names the first stall.

**Amended (2026-12-08), the second boot.** `44f72fd1`: where the watch ends a boot with no sign of the agent, podvm keeps the evidence of that boot (`PODVM_WINDOWS_KEEP_FAILED/timeout-TOKEN-boot1`), stages the run again (a new mailbox, overlay and copy of the UEFI variables) and boots once more with the same token and command, with the line "the agent gave no sign 45s after the firmware started \"UEFI QEMU NVMe Ctrl wqroot 1\" at 3s (no line \"wqagent\" on COM1, no write to the mailbox: the command did not run); podvm boots the guest a second time". A sign of the agent (also one seen in the time of the stop), a signal or a second stall ends the run as before; a second stall names both. `PODVM_WINDOWS_RUN_RETRY` (0 or 1, default 1) turns off only the second boot. The table test `run_silence_boots_again_once_and_only_where_the_agent_gave_no_sign` (8 rows) pins that the command runs at most once. Remaining: a `kvm.yml` run (`only=windows`) in which a stall happens and the run passes on its second boot.

**Amended (2026-12-08), run 1 of 3.** `kvm.yml` run 48130990410 (`only=windows`, `45934444`, with the watch and the second boot) passed: experiment 450 gave `exit 42` in 7 s, `cmd /c exit 42` in 8 s and `exit 7` in 7 s after a setup of 36 s, with no stall. Open: in run 48018370879 one run of experiment 450 waited 600 s ("the guest did not power off within 600s") with no line of the watch, so the watch did not see a start of the firmware there; the watch should also count from the start of the emulator where the firmware prints no line.

**Amended (2026-12-08), run 2 of 3 failed.** `kvm.yml` run 48141799487 (`bf59da54`, with the QEMU 11.1.3 of podos since T-2284): the artifact holds `timeout-TOKEN-boot1` evidence in both experiments, each a first boot that stalled after "BdsDxe: starting ... wqroot 1" with `CPU 0/KVM` at 100 %. In experiment 450 the second boot passed (`exit 42` in 50 s and `cmd /c exit 42` in 60 s). In the step "the podvm run seam" of experiment 392 (`timeout 600 podvm run --podvm-tier=machine --platform windows/amd64 PROV cmd /c ver`) the second boot hung too, and nothing ended it before the bound: exit 124 ("SIGTERM came"). Two faults of `44f72fd1`: the watch does not end a second boot that stalls, and the line "podvm boots the guest a second time" is in no stderr of the job. Next: fix both, and keep the evidence of a run that SIGTERM ends.

**Amended (2026-12-09), the faults.** `993ec989`. A second reading of the artifact: the seam has no evidence directory of its token, so the watch never fired there (no line "BdsDxe: starting", or a boot that the watch took as alive until the bound of 600 s, which the outer `timeout 600` equalled); `pod_guest::run` polls its child each 500 ms and blocks on nothing after the end of the emulator. The fix: the run goes in an owned thread, and after the kill the watch waits at most 10 s for it; the second boot takes its own paths for the mailbox, the QMP socket, the variables, COM1 and the overlay (`NAME-boot2.EXT`). Each look reads the size of the root disk and the ticks of the vCPU threads over 4 s: a vCPU counts as pinned at 80 % of the span or more; a growing root disk or vCPUs that do not spin extend the window, up to 4 times the bound (180 s under KVM, an estimate); a stall with neither ends at the bound as before, and the line names the rule. Under `podvm run --verbose`, a boot that the watch stopped while the agent answered gets one line. The step of the seam in `experiments/lib/kvm-guest-base.sh` now has the outer bound 650 s, past the bound of podvm. The table tests `run_silence_tells_a_stall_from_a_slow_boot`, `run_silence_pinned_reads_the_ticks_of_the_vcpus` and `run_watch_ends_a_stopped_boot_within_its_bounds` pass, and `cargo test --workspace` passes. Remaining: a watch that counts from the start of the emulator where the firmware prints no line, the evidence of a run that SIGTERM ends, and three `kvm.yml` runs in a row.

**Amended (2026-12-09), run 48262945939 failed.** `kvm.yml` run 48262945939 (`only=windows`, `23aa6207`, with `993ec989`): in experiment 392 the `ver` run and `exit 42` passed, and the step "podvm run seam" exited 125 at 600 s ("the guest did not power off within 600s; the emulator ... was killed and reaped"; no WQREADY.TXT). This is a new form: the kept `serial.log` has only "BdsDxe: failed to load Boot0002 \"UEFI QEMU NVMe Ctrl wqroot 1\" ... Not Found" and the same for Boot0003 (wqmbox), and `emulator.log` is empty. The firmware did not find the root disk, so no "BdsDxe: starting" line came and the watch did not start. The 600 s bound ended the run, with exit 125, and the outer bound of 650 s did not. Next: the watch also counts from "failed to load ... Not Found" of each boot option of podvm (and from the start of the emulator where the firmware prints no line), so that this form takes the second boot; and find why the root NVMe was absent (the artifact `kvm-windows-transcript` of the run).

**Amended (2026-12-09), the firmware form and the signal.** `bad404c`. (a) The watch now also starts its clock where the firmware prints "BdsDxe: failed to load BootNNNN" of the boot option of the root disk (`wqroot`) with no start of the root disk after it (`podvm_windows::silence::Form::RootNotLoaded`), and, where the firmware prints no line of a boot option, at the start of the emulator (`Form::NoLine`). The bound is the bound of the run: 45 s under KVM and 6 min under TCG (estimates; the firmware starts the root disk about 3 s after the spawn under KVM). For `RootNotLoaded` a sign of life does not extend the bound: Windows does not start. Such a boot takes the second boot and keeps its evidence; the line names the form: "the firmware did not find the root disk at 3s (it failed to load \"UEFI QEMU NVMe Ctrl wqroot 1\": Not Found), and the agent gave no sign within 45s ...", or "... after the start of the emulator (the firmware printed no line of a boot option)". The evidence of a stopped boot now also holds `vars.fd` and `root.qcow2` (the overlay, up to 64 MiB), and `kvm.yml` prints `qemu-img info` of each kept overlay. Rows from run 48262945939 in `run_silence_ends_a_run_whose_agent_gives_no_sign_after_the_firmware` (18 rows), `run_silence_tells_a_stall_from_a_slow_boot` (12 rows) and `serial_firmware_starts_names_each_boot_option` (12 rows, now with the failures and their status). (b) The artifact of run 48262945939 holds no command line of the seam, no copy of the variable store and no disk; the transcript holds the command line of the `ver` run before it. Findings: the firmware made the boot option "UEFI QEMU NVMe Ctrl wqroot 1" at `PciRoot(0x0)/Pci(0x2,0x0)/NVMe(0x1,...)` in a fresh copy of `OVMF_VARS_4M.fd`, the same device path as in the runs that passed, so the controller and its namespace were there and the path agreed. OVMF printed no "loading" line before "failed to load ... Not Found": it found no boot loader on a file system of the disk, the line that it prints for a blank disk (T-2264). So the reads of the root disk in that boot failed or gave no partition table. Not the cause: the order or the path of the overlay (`pod_guest::stage` removes the old overlay and `qemu-img create` exits before the spawn, so the file is complete when QEMU opens it); the paths `NAME-boot2.EXT` (the seam failed in its first boot: the directory has no `-bootN`); the seam itself (`podvm run --platform windows/amd64 PROV` takes the same `windows::run::run` as `podvm windows run --image PROV`, on the same base that passed twice in the two minutes before). `emulator.log` is empty: QEMU reported no error. The screen shows the logo of the firmware under the two lines. The cause is not known (-). Hypothesis (not proven): the same fault as the stalls after "starting": an NVMe read of the guest that does not complete; the firmware gives up on it, and the boot loader of Windows waits for it with a vCPU at 100 %. Next test: the kept `vars.fd`, `root.qcow2` and `qemu-img info` of the next miss, then the root disk on another bus (virtio-blk or AHCI) in one `kvm.yml` run. (c) A SIGTERM to `podvm run` of a Windows guest: the signal watcher (`windows/stop.rs`) kills each child of podvm, the run thread reaps the emulator, and podvm ends with 143; but the run removed its directories and kept no evidence. Now each boot that a signal ends keeps COM1, the error stream, the mailbox, `vars.fd` and `root.qcow2` in `PODVM_WINDOWS_KEEP_FAILED/signal-TOKEN-bootN` before the removal, with one line; no screen (the emulator ended at the signal). Table test `run_watch_keeps_the_evidence_of_a_boot_that_a_signal_ended` (3 rows). Remaining: three `kvm.yml` runs (`only=windows`) in a row, and the cause.

**Amended (2026-12-09), passes 1 and 2 of 3.** `kvm.yml` runs 48295784235 and 48297566141 (`only=windows`, `979ff73`, with the watch of `d34c908`) passed: experiment 392 and experiment 450 passed each clause (for example `exit 42` in 7 s, `cmd /c exit 42` in 48 s, `echo out & exit 7` in 6 s after a setup of 38 s in the first run). Remaining: a third pass in a row, and the cause of the boot that does not find its root disk.

# T-2265: A Windows install that stops in "copying files" waits to its deadline of 2 h

**Source:** `kvm.yml` run 47475067942 (job "Windows install under KVM (experiment 452, ubuntu-qemu)", on `b77fce73`, 2026-12-05)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** partial

## Problem

`podvm pull windows:2025` on the row `ubuntu-qemu` (Ubuntu's QEMU 10.2.1, 4 GiB, 2 CPUs) on an AMD EPYC 9V74 printed "copying files (10m32s, 15.73 GiB on the disk)", and then the same size each 5 minutes until "the install did not end within 2h00m00s (phase "copying files")", exit 125 after 7638 s. The disk did not grow for 110 minutes: the guest stopped, and podvm waited to the deadline. The same row passed on `405cd95c` (run 47461080118, 10m16s) and the row with 8 GiB passed in the same run, on the same code. The fault of T-2264 (a WinPE that ends after the format) was on an EPYC 9V45, so neither fault follows the CPU.

## Premise

Two defects. (a) The watch of the install sees the size of the disk, but no rule ends an install whose disk does not grow for a long time in a phase that writes. (b) Something stops the guest in the copy of the files on this row at times (unknown cause; the artifact `kvm-install-transcript-ubuntu-qemu` of the run holds the logs of WinPE).

## Approach

(a) End an install whose disk does not grow for 20 minutes (an estimate: the copy writes some GiB in 10 minutes) in "copying files", with one line that names the phase, the size and the time, exit 125, and the screen and the serial log kept with the evidence (`PODVM_WINDOWS_KEEP_FAILED`). A table test of the rule (the phase and the sizes in time, to go on or to end). (b) Read the logs of WinPE in the artifact of the run (`setupact.log`, `setuperr.log`) for the last step, and record it here.

## Decision

-

## Prove

(a) The table test passes, and an install whose guest stops (a wrapper of `PODVM_QEMU` that stops the vCPUs with `stop` on the monitor after the copy starts) ends within 25 minutes with the line and exit 125, on a KVM host of the fleet. (b) The last step of the logs is in this entry.

## Done

**Partial (2026-12-08).** (a) is done in code (`8d59395a`). `podvm_windows::install::stall_step` ends an install when the root disk does not grow by 16 MiB (`GROWTH_BYTES`) for 20 minutes (`STALL_KVM`, an estimate; 2h40m under TCG) in "copying files". That label also covers the reboot of WinPE and the first boot of the root disk, where run 47475067942 looped. The line names the time, the size, the last phase that podvm saw and the number of starts of the Windows Boot Manager on COM1, and podvm exits 125. `PODVM_WINDOWS_KEEP_FAILED` keeps `serial.log`, and `kvm.yml` puts it into the artifact. `PODVM_WINDOWS_INSTALL_STALL` sets another bound. The table test `install_plan_stall_ends_a_phase_that_writes_and_no_other` (15 rows) passes, and with no rule it fails on the row of run 47475067942.

(b) The artifact `kvm-install-transcript-ubuntu-qemu` of run 47475067942 shows that the copy did not stop. Setup ended its phase. The last lines of `Windows/Panther/setupact.log` are "Setup phase change: [SetupPhaseInstall] -> [SetupPhasePostFinalize]" and "SetupManager: Requesting reboot of system" (05:14:09 to 05:14:10 UTC). `setuperr.log` also has "BCD: Failed to add system store from file ... \EFI\Microsoft\Boot\BCD Status: c000000f" and "BFSVC: Failed to check UEFI DB variable. Error code = 0xcb" (05:14:05 to 05:14:06). After the reboot, the serial log repeats "DVD-ROM ... Time out" and the start of Boot0005 "Windows Boot Manager" (`bootmgfw.efi`). Windows does not boot. The screen shows the logo of the firmware to 7200 s. `qemu-sample.txt` shows one vCPU busy at about 100 % and a disk that stays at 16888102912 bytes. podvm saw no change of phase, so its line kept the label "copying files". The cause of the stop at the first boot of the installed disk is not known (-). The run that passed (8 GiB) kept no Panther logs, so the BCD error cannot be compared.

KVM proof (2026-12-08, request #788): a wrapper of `PODVM_QEMU` stopped the vCPUs over QMP when `root.qcow2` passed 2 GiB (07:42:43), and `PODVM_WINDOWS_INSTALL_STALL=300 podvm pull windows:2025` exited 125 at 07:47:44 with "the root disk did not grow for 5m00s (2.02 GiB on the disk since 3m36s); the last phase that podvm saw is \"copying files\", and the firmware did not start the Windows Boot Manager of the root disk; the emulator is stopped". `PODVM_WINDOWS_KEEP_FAILED` kept `serial.log`, `root.qcow2` and `pelogs.img`; no emulator stayed. The bound of 20 minutes itself was not run.

Remaining: (b) the cause of the stop at the first boot of the installed disk.

**Amended (2026-12-09), an exit in the second stage of Setup.** `kvm.yml` run 48308776088 (`only=install`, `b755888`): both legs failed in the same way, a form unlike (b). Both took the static QEMU 11.1.3 of the store and its firmware (T-2284 puts the store before PATH, so the leg `ubuntu-qemu` no longer ran the QEMU of apt). Windows Boot Manager started the installed disk and Setup ran its second stage (the last line of `setupact.log`: "Attempting to create a new partition for WinRE"), then the emulator ended with no line (`emulator.log` empty) at 15.7 GiB on the disk, and podvm reported "the emulator exited in the phase \"copying files\"". The deciding run 48314324688 (`895a2ca`) passed both legs: the leg `ubuntu-qemu` with `PODVM_QEMU` of apt (installed in 11m12s), the leg of 8 GiB with the static QEMU 11.1.3 (installed in 11m04s). So the exit is intermittent and not bound to the QEMU (-). `310f73e6` makes the line of an early exit name the exit status or the signal of the emulator (`install_exit_note_tells_a_status_from_a_signal`, 5 rows), and `kvm.yml` gives the leg `ubuntu-qemu` the QEMU of apt by `PODVM_QEMU`, while the leg of 8 GiB keeps the QEMU of the store, the default of a user. Remaining: (b), and the cause of this exit at its next occurrence (the status or signal in the line).

**Amended (2026-12-10), no occurrence.** `kvm.yml` run 48472716824 (`only=install`, `7573e4f`) passed both legs: `ubuntu-qemu` (the QEMU of apt by `PODVM_QEMU`, 34 minutes for the job) and `ubuntu-qemu-8g` (the store QEMU, 21 minutes for the job). Remaining as before: (b), and the cause of the early exit at its next occurrence.


# T-2266: `exec` of a Windows machine says "no answer within 300 s" after 31 s

**Source:** `kvm.yml` run 47486539945 (job "Windows install under KVM (experiment 452, ubuntu-qemu)", step of experiment 509, on `4230e6a8`, 2026-12-05)
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

In round 1, leg B (no Hyper-V flags) of experiment 509, on an Intel Xeon 6975P-C, `podvm exec pv509 ver` exited 125 at 53 s after `run -d`, 31 s after the RDP confirm, with the line "the guest agent gave no answer within 300 s: guest-sync-delimited: the guest agent gave no answer within 30000 ms". The five other rounds passed at 15 to 16 s. The line was not true, and `exec` gave up before its bound.

## Premise

`qga::ready_with` probes the agent with connect, sync and `guest-ping`, and after the probe it opens a second connection with the bound of a call (30 s). The sync of that second connection got no answer, and `ready_with` gave its error at once, with 269 s of the wait left. The caller then printed the whole wait. The cause in the guest is unknown (the first boot of the golden image with no Hyper-V flags is slower; the agent can restart its service in the first minute).

## Approach

The second connection is a step of the probe: where its sync gets no answer and the wait has time left, the probe starts again. The line of the caller is then true. A table test with the stand-in agent: mute syncs of the probe, mute syncs after the first ping, and both.

## Decision

-

## Prove

`qga_ready_starts_again_where_a_sync_gets_no_answer` passes and fails on the old code; `sh scripts/dev/checks.sh` passes; the next run of experiment 509 on `kvm.yml` passes each round.

## Done

**Done (2026-12-05).** `kvm.yml` run 47501410444 on `43ef9b43` passed each job, and experiment 509 passed each of its six rounds (the agent at 15 s in each), with no line "gave no answer" in its stderr.

**Partial first (2026-12-05).** `ready_with` (`crates/podvm-windows/src/qga.rs`) now takes the second connection as a step of the probe: a sync with no answer starts the probe again while the wait has time left, and the error comes only at the end of the wait. The table test `qga_ready_starts_again_where_a_sync_gets_no_answer` (4 rows) passes, and on the old code the row with a mute sync after the ping fails. Remaining: the next run of experiment 509 on `kvm.yml`, with the CI request of the next candidate; T-1877 records its medians.

# T-2268: A test of the DOS cache changes `PODVM_WINDOWS_BASE` while the tests of the catalog read it

**Source:** `gate.yml` run 47505287932 on the version commit `ff609e5a`, 2026-12-05: `catalog::tests::catalog_not_installed_names_the_store_path_and_the_pull` of `podvm-windows` failed with `/tmp/catalog/windows-10.golden.qcow2`
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

The gate of the version commit of 0.2.0-beta.43 failed, so `release.yml` did not start. The test of the catalog compares the store path with the path of a golden image, and between the two reads the path moved under `/tmp`.

## Premise

`the_dos_cache_is_not_the_windows_cache` set `PODVM_DOS_BASE` and `PODVM_WINDOWS_BASE` for the whole process, and the tests of one binary run on threads at the same time. The catalog reads `PODVM_WINDOWS_BASE` for its store path. The race is old; it fails at times only.

## Approach

The test gives its own lookup to `places::dos_base_in` and `places::base_cache_in` and changes no variable of the process.

## Decision

-

## Prove

The tests of `podvm-windows` pass six times in a row here, `sh scripts/dev/checks.sh` passes, and the gate of the next version commit passes.

## Done

**Done (2026-12-05).** The test takes a lookup of its own (`crates/podvm-windows/src/lib.rs`), and its module needs no unsafe code now. The tests of `podvm-windows` passed six times in a row (50 of 50 each time); `sh scripts/dev/checks.sh` passes; the gate of the version commit is the release request.


# T-2269: The machine tier treats each kernel of `PODVM_MACHINE_KERNEL` as a kernel with no built-in drivers

**Source:** PodUtils/podvm#782, part 1 (moved from PodUtils/podcrates#301, COORD-167), 2026-12-07
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** L
**Status:** partial

## Problem

With `PODVM_MACHINE_KERNEL` (or `PODVM_MACHINE_KERNEL_<ARCH>`) set to a podos kernel that builds 9p, virtio and ext4 in (`native-x86_64-bzImage` of `podos-20261205-1ba8863`), `-v` is a copy into the initramfs, not a 9p mount. `guest/kernel.rs` and `arch.rs` give such a kernel `built_in: false` and no modules. Because of that, `has_9p` is false, `Assets::drivers()` is false, `/podvm/podvm` is not in the initramfs, `-t`, `--podvm-init=image`, `--podvm-sealed`, `:mapped`, the ext4 root disk and `--storage-opt size=` are refused, and the warm states are off. In the guest, `guest-9p` and `guest-net` exit 125 where they find no module and no marker, and do not read `/proc/filesystems`. `kernel_podos.rs` supposes `CONFIG_MODULES=n`, but the `native-*` kernels of podos set `CONFIG_MODULES=y` and build each guest driver in. `--podvm-engine` fails on each kernel with `built_in`, also where netfilter is built in.

## Premise

The issue names the lines (`kernel.rs:166-184`, `arch.rs:344-367,441-463`, `guest.rs:176-196`, `vol.rs:182-197,338-404`, `net.rs:212-260`, `disk.rs:143,176,252`, `archive.rs:117-171`) at `9b97898c`. Check each claim against the code before the change. The kernel config can come from the pinned podos `*-artifact.json` or `*-config`, or from the IKCONFIG reader of `pod-guest` (PodUtils/podcrates#308, AGENTS.md section 2a: take it from podcrates where it is there).

## Approach

1. On the host, find the built-in drivers of a given kernel (the podos manifest of a pinned set; else the IKCONFIG of the image; else none, as today). 2. In the guest, `guest-9p` and `guest-net` read `/proc/filesystems` and `/sys/bus/virtio/drivers/` first and load a module only for a driver that is not there. 3. Replace each check of `PODVM_MACHINE_KERNEL` by name in `disk.rs`, `archive.rs` and `guest.rs` with the check of the found drivers. 4. `--podvm-engine` checks netfilter, not `built_in`. 5. virtiofs as an opt-in share transport is a separate clause; record it, do not take it first. One table test pins the rule (drivers found or not, each feature allowed or refused, with its refusal line).

## Decision

-

## Prove

The repro of COORD-167 with `native-x86_64-bzImage` under KVM prints `9p` for `findmnt -T /mnt/probe -n -o FSTYPE`; a write in the guest is on the host; `-t`, `--podvm-init=image`, `:mapped` and an ext4 root disk work with that kernel; a kernel with no companion modules passes `guest-9p` and `guest-net` where the drivers are built in; a custom PVM kernel with `qboot` passes its smoke test. The table test passes and fails on the old code.

## Done

**Partial (2026-12-08).** The commits from `e00bcdab` to `b7306b13`. `Assets.built_in` is `known: Known { Pin, Modules, Config(Set), Unknown(why) }`. For a kernel of `PODVM_MACHINE_KERNEL` (and `_<ARCH>`), `drivers::of_variable` reads its drivers from `PODVM_MACHINE_KERNEL_CONFIG`, else from a podos `*-artifact.json` beside the kernel that names its SHA-256 (the `kconfig` file is checked by `pod_release::manifest`), else the drivers are unknown. Each read has a bound, does not follow a link, and opens with `O_NONBLOCK`. A config of another architecture is refused. The 9p mount, the root disk, `--storage-opt size=`, `--podvm-engine` (from the one table `engine::TOP` with a config symbol for each module), the virtio console (`-t`, `run -d`, `--podvm-channel`, `--podvm-sealed`), the warm states (keyed on the SHA-256 of the kernel) and the port of stderr follow the drivers, each with one true line where the kernel does not serve. In the guest, `guest-9p`, `guest-net`, `guest-disk` and `guest-root` read `/proc/filesystems` and `/sys/bus/virtio/drivers` and load only an absent driver; `/podvm/built-in` is gone. An independent review found a blocker (the engine on the native kernel, which has `xt_nat=m` and no `ip6table_nat`) and five more items; each is fixed. The table tests `each_ask_of_a_kernel_of_the_variable_follows_its_config` and `a_config_that_does_not_serve_is_one_line` fail on the old producer.

KVM proof on a fleet machine (request #788, 8 vCPU, at `1ef945a4`, before the fixes of the review) with `native-x86_64-bzImage` of `podos-20261205-1ba8863` (SHA-256 `65f204bf...e108`) and its manifest: `-v DIR:/mnt/probe` of `alpine:3.22` printed `7.3.7-podos`, `9p` and eth0 `10.0.2.15/24`, and the write was on the host; `:mapped` with `chown 1:1`, `--podvm-init=image`, `-t` (`/dev/hvc0`) and `PODVM_MACHINE_ROOT=disk --storage-opt size=1G` (a root of 1032088 KiB) exited 0; `agent-box:debian13` with `-v scripts:/mnt/probe:ro --podvm-mem=8G` printed `podvm0 9p`. With the manifest moved aside, the run exited 0 with the line that podvm cannot read the drivers, and `-v` was a copy. With the pinned kernel (`7.3.6`), `-v` was 9p. `cargo test -p podvm --bin podvm machine::` passed 149 tests. KVM proof on the head (`ec5c9c98`, request #788): with the native kernel and its manifest, `-v` is 9p with the write on the host, eth0 is up, devpts and a tmpfs are mounted; `:mapped`, `--podvm-init=image`, `-t` (`/dev/hvc0`) and a disk root of 1G exit 0; `--podvm-engine` exits 125 on the host with "the kernel config ... does not build in nft_reject (CONFIG_NFT_REJECT is not set) ...", which also names `xt_nat (CONFIG_NETFILTER_XT_NAT=m)` and `ip6table_nat (CONFIG_IP6_NF_NAT is not set)`, and no guest starts; with the manifest moved aside, `-v` is a copy with the line that podvm cannot read the drivers; with `PODVM_MACHINE_KERNEL_CONFIG` in its place, `-v` is 9p again; a config with `# CONFIG_X86_64 is not set` exits 125 with "... is not a config of a linux/amd64 kernel: CONFIG_X86_64 is not y"; the default kernel (`podos-20261204-30d303b`, `7.3.6`) keeps 9p. Two runs with the native kernel made no saved state (1.7 s each), as `docs/limits.md` says for a kernel of `PODVM_MACHINE_KERNEL`. `cargo test -p podvm --bin podvm machine::` passed 150 tests. Remaining: criterion 4 of the issue (a PVM kernel with `qboot`, on a PVM host).

# T-2270: `/podvm-init` mounts no `/tmp` and no `/dev/pts`

**Source:** PodUtils/podvm#782, part 2 (from PodUtils/podcrates#302, COORD-168), 2026-12-07
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`setup()` of `crates/podvm/src/machine/guest/init.rs` mounts `/proc`, `/sys`, `/dev` and `/sys/fs/cgroup` only. A payload that runs under `/podvm-init` (with no `--podvm-init=image`) has no tmpfs on `/tmp` and no devpts on `/dev/pts`, so `/dev/ptmx` does not work. The tests of `pod-enter` and `pod-lab` in an `agent-box` guest (`overlay_root.rs`, `hosts_payload.rs`, `payload.rs`) fail.

## Premise

A container engine gives each payload a tmpfs on `/tmp` only where the image asks; docker gives `/dev/pts` always. Check how the other tiers of podvm do it, and whether `pod-guest` has an init step for it (AGENTS.md section 2a).

## Approach

Mount devpts on `/dev/pts` (`newinstance,ptmxmode=0666`) and link `/dev/ptmx` to `pts/ptmx`, before the exec of the payload. Mount a tmpfs on `/tmp` where the root has no `/tmp` mount, with a size bound (an estimate: half of the memory of the guest) that a flag or the profile can change. Each mount that fails gives one line and does not stop the run where the payload does not need it.

## Decision

-

## Prove

In a machine run of `agent-box:debian13` with no `--podvm-init=image`, `findmnt /tmp` prints `tmpfs` and `findmnt /dev/pts` prints `devpts`, and `python3 -c 'import os,pty; pty.openpty()'` passes; the tests of `pod-enter` and `pod-lab` named in the issue pass in the guest.

## Done

**Done (2026-12-08).** On the fleet machine of request #788 (KVM), a release `podvm` with the change ran the test binaries of podcrates `v0.90.0` in `agent-box:debian13` with no `--podvm-init=image` (`--podvm-mem=8G --podvm-cpus=4`, `-v` of the podcrates tree): the guest showed `devpts on /dev/pts type devpts (rw,nosuid,noexec,relatime,mode=620,ptmxmode=666)` and `tmpfs on /tmp type tmpfs (rw,nosuid,nodev,relatime,size=4068112k)`; `overlay_root` passed (1 of 1), and `lab` (with the rows of `payload.rs` and `hosts_payload.rs`, as root and as uid 65534) passed with exit 0. With `native-x86_64-bzImage` of `podos-20261205-1ba8863`, `overlay_root` passed and `lab` failed at the row `ipv6-only` ("RTM_NEWLINK dummy lab0: EOPNOTSUPP"), with and without `--podvm-init=image`: that kernel has `# CONFIG_DUMMY is not set`, which is a gap of the kernel, not of the init (asked of podos in COORD-317).

**Partial first (2026-12-08).** `d598c0f8` and `bfbc2304`. `crates/podvm/src/machine/guest/init/mounts.rs` gives the init a shell snippet that runs after the root is in place and before `guest-9p`. It mounts devpts on `/dev/pts` (`nosuid,noexec` and `podvm_enter::DEVPTS_OPTIONS` of podcrates) where `/dev/pts/ptmx` is absent, links `/dev/ptmx` to `pts/ptmx` where devtmpfs gave none, and mounts a tmpfs on `/tmp` (`nosuid,nodev,mode=1777,size=50%`) where `/tmp` is not a mount and not a symlink. The host gives no tmpfs where a volume goes on `/tmp` or the root is on a disk (`--storage-opt size=`). A held init (T-2008) keeps the tmpfs, because the volumes of its jobs are not known when the template is built. A mount that fails gives one line on stderr after the ready marker, and the run goes on. The table test `the_mounts_of_the_init_keep_what_is_there_and_report_each_failure` (7 rows) runs the snippet under `sh` with a stub of `mount`; `each_init_of_podvm_mounts_the_devpts_and_the_tmpfs` fails on the old code. Under TCG on the cloud host (QEMU 11.1.3 of the store, the podos guest kernel), `podvm run --podvm-tier=machine alpine` showed `devpts /dev/pts devpts rw,nosuid,noexec,relatime,mode=620,ptmxmode=666` and `tmpfs /tmp tmpfs rw,nosuid,nodev,relatime,size=236204k`, and `exec 3<>/dev/ptmx` made pty 0; with `-v DIR:/tmp` only the 9p mount was on `/tmp`; with `--storage-opt size=1G` there was no mount on `/tmp`. No emulator stayed after each run. Remaining: the tests of `pod-enter` and `pod-lab` of the issue in an `agent-box` guest.

# T-2271: The Incus, PVM and gVisor rungs take the measurements of the vps-setup trials

**Source:** PodUtils/podvm#782, parts 3 and 4, 2026-12-07
**Category:** machine
**Milestone:** none
**Priority:** P3
**Effort:** M
**Status:** open

## Problem

The trials of vps-setup measured: an Incus VM with a shared memfd takes 37 to 61 us for each page fault, and 4.5 to 7.9 us with `memory-backend-ram` `share=off` (virtiofs then does not work); an Incus container with `limits.memory` and no byte value of `limits.memory.swap` gets `memory.swap.max=0`, so zswap is off; gVisor `--platform=systrap` (5.1 us) is faster than `--platform=kvm` (55.1 us) under nested KVM, and gVisor `>= 20261116.0` gets `EPERM` in an unprivileged Incus container (gvisor#17779). A PVM kernel under `PODVM_MACHINE_KERNEL` must keep the boot by `qboot` or PVH.

## Premise

The figures come from one provider host (the issue); they are not a podvm measurement. Experiment them again before a default changes (docs/methodology/experiments.md).

## Approach

Record an experiment for each figure on a fleet machine with KVM. Then: the Incus rung gives a byte value of `limits.memory.swap` and `share=off` where no virtiofs is asked; the runsc rung prefers `systrap` under nested KVM and refuses a gVisor version with the fault where the host is an unprivileged Incus container; a smoke test pins the PVM boot by `qboot`.

## Decision

-

## Prove

Each default changes only with its experiment; the smoke test of the PVM boot passes on `kvm.yml` or a fleet machine.


# T-2275: A named machine box keeps the same guest across a reboot of the guest

**Source:** PodUtils/podvm#786, 2026-12-07
**Category:** machine
**Milestone:** none
**Priority:** P3
**Effort:** L
**Status:** open

## Problem

The argv of QEMU of the machine tier (`guest/line.rs`) and of `machine ssh` (`ssh/qemu.rs`) has `-no-reboot`, so a reboot in the guest ends the emulator. A long-lived named box (PodUtils/podvm#783) needs a reboot of the guest on the same emulator, with the same disk and the same identity, and a way back in after it. This is not `restart` (stop, then start), and not a reboot of the provider.

## Premise

The issue records a trial with QEMU 11.1.3 and `podos-20261205-1ba8863` outside podvm: the guest rebooted on the same emulator and the disk kept its data. The foreground and one-shot runs keep `-no-reboot`; their exit codes do not change. PodUtils/podvm#712 has the disk and #713/#714 the channel and the lifecycle.

## Approach

Waits for the named box (T-2272) and the persistent disk (T-2110). A box gets a reboot policy (`same-world`): no `-no-reboot` for it, the supervisor sees the reset (QMP event `RESET`) and keeps the state `running`, and `exec` or `ssh` waits for the agent again with a bound. A table test of the states (a reset, a power-off, a crash) and the verb of each.

## Decision

-

## Prove

On a fleet machine with KVM: a box runs, writes a file, `reboot` in the guest, the emulator stays, `podvm box exec` reaches the same guest after it, and the file is there; a one-shot `podvm run` with a reboot in the guest still ends with its old exit code.

# T-2278: A command of a pty keeps an ignored SIGHUP of its caller

**Source:** QA of 2026-12-08 on the fleet machine of request #788: `cargo test -p podvm --bin podvm machine::` hung under `nohup`
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** partial

## Problem

`nohup` sets SIGHUP to ignored, and a child keeps that over `exec`. The exec port of the guest (`spawn_tty` of `crates/podvm/src/machine/guest/exec/serve.rs`) ends a pty command with `kill(-pid, SIGHUP)` when the host leaves. A command whose parent ignored SIGHUP did not end: it kept the pty, and the test "a pty, the host leaves: SIGHUP" hung for more than 16 minutes under `nohup`.

## Premise

Each place that starts a command on a new terminal or a new session must give the command the default action of SIGHUP. podvm also starts such commands in `run/pty.rs`, `incus/attach.rs` and `userns/sigrelay.rs`.

## Approach

Reset SIGHUP to its default in the `pre_exec` of each such spawn, before `setsid`. Pin it with the table test of each site run with SIGHUP ignored.

## Decision

-

## Prove

Each site's test passes with SIGHUP ignored in the test process and hangs on the old code; `cargo test -p podvm --bin podvm machine::` passes under `nohup` with an open pipe on stdin.

## Done

**Partial (2026-12-08).** `e29ae166`: `spawn_tty` resets SIGHUP to `SIG_DFL` before `setsid`, and the table test `the_exec_port_serves_each_mode_with_one_exit_code` sets SIGHUP to ignored itself; on the old code it hangs (rc 124 after 60 s under `nohup`), and on the new code `machine::` passes 151 tests under `nohup` with an open pipe on stdin (26 s) and with `/dev/null` (23 s). Remaining (first pass): `run/pty.rs`, `incus/attach.rs` and `userns/sigrelay.rs`.

**Amended (2026-12-08).** `9eebaa5a`: `run/pty.rs` starts no process (a test hook), `incus/attach.rs` starts none (incusd runs the command), `userns/sigrelay.rs` installs handlers only (they reset at `exec`), and the launcher of `incus --detach` keeps no terminal (a daemon). The places that podvm forks for a new session now reset SIGHUP through `machine::guest::signals::default_hangup`: the payload of the PID namespace (`userns.rs`), the join of a command on a pty (`initns/pty.rs` `take`), the init of an image (`initns/boot.rs`) and the command of guest-tty (`machine/guest/tty.rs`). The table test `a_command_of_a_new_session_gets_the_default_sighup` (3 rows, a bound of 20 s) ignores SIGHUP in the test process; with the reset of `take` removed, its row fails. Under `nohup` with stdin from a pipe, `cargo test -p podvm --bin podvm -- initns:: machine::guest:: userns::` passes 152 tests. Remaining: pod-enter execs the payload of the chroot, namespace and userland rungs with no reset (COORD-322, #797).

# T-2283: The default network of a machine guest reaches the services of the host on its loopback and its own addresses

**Source:** the comment of the owner on PodUtils/podvm#714, 2026-12-08 (a Google Colab runtime, podvm `v0.2.0-beta.43`)
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** open

## Problem

A guest of the machine tier on the default network (`-nic user,model=virtio`, the user-mode network of QEMU) reaches each TCP service of the host on `127.0.0.1` through the gateway `10.0.2.2`, and each service on the addresses of the host. On a Colab runtime the guest reached the sshd of the host on loopback, a proxy of `tailscaled` on `127.0.0.1:1055`, and the Jupyter server of the host at `172.28.0.12:9000`, which takes no authentication from the address of the container: `GET /api/kernels` gave 200. A guest that reaches it runs code as root on the host. So the virtual machine is not an isolation boundary for the network on such a host. Docker's default bridge does not give a container the loopback of the host.

## Premise

A recon of 2026-12-08 (on the fleet machine of request #788, TCG, `alpine:3.20`, the QEMU of Debian 10.0.13) reproduced it: with listeners on `127.0.0.1:18080` and on the address of the host, `nc -z 10.0.2.2 18080` and `nc -z HOSTADDR 18081` both gave 0, and `wget` of the internet worked. QEMU 11.1 has no option for `disable_host_loopback` of libslirp (`net/slirp.c` and `qapi/net.json` of `v11.1.0` and of master; `net_slirp_init` never sets it). In libslirp the flag stops only the map of the gateway to `127.0.0.1`; it does not stop the addresses of the host, which slirp connects from the stack of the host. `host=` moves the gateway and breaks the route of the guest. The store QEMU 11.1.3 has `-netdev passt`, and passt has `--no-map-gw`, but passt also connects from the host. So a full fix needs a filter of the frames between the guest and the user-mode network (COORD-321, #796), and the loopback part needs an option of QEMU (COORD-320, #795). `machine/proxy.rs` rewrites a proxy URL of `localhost` to `10.0.2.2` on purpose: the fix keeps that route with an exemption. The run used the QEMU on PATH, not the store QEMU (`environ.rs`), and `PODVM_QEMU` did not change it (unchecked, -).

## Approach

1. Make the default network of the machine tier refuse the loopback of the host and the addresses of the host (the gateway as a host route, and each address that `pod_hostprobe` gives for the interfaces of the host), and keep the outbound reach to the internet and the DNS of the host. A flag (or a value of `--podvm-net`) opens the host again for a caller that wants it, with one line that names the risk.
2. A table test of the argv of each network value against the reach of the host, and an experiment on a host with a service on `127.0.0.1` and one on its own address: the guest reaches neither by default, reaches the internet, and reaches both with the flag.

## Decision

-

## Prove

`podvm run --rm --podvm-tier=machine mirror.gcr.io/library/alpine:3.20 sh -c 'nc -z -w 2 10.0.2.2 PORT; echo $?'` gives 1 for a listener of the host on `127.0.0.1:PORT` and on the address of the host, and `wget -q -O- http://example.com` works; the table test fails on the old argv.

# T-2281: The runsc tier fails with "creating process: out of memory" on a Google Colab runtime

**Source:** PodUtils/podvm#793 (the owner, 2026-12-08)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** open

## Problem

On a Google Colab CPU runtime (a Docker container on a GCE VM, kernel `6.6.159+`, root with `SYS_ADMIN`, AppArmor in enforce, seccomp mode 2), each `podvm run --podvm-tier=runsc` of `v0.2.0-beta.43` ends with "running container: starting container: starting root container: starting sandbox: creating process: out of memory", exit 128, with 11.8 GiB available. The AppArmor profile of the host denies a fresh `proc` mount in each namespace (EACCES); crun and LXC fail at the same mount. The namespace rung and the machine tier (TCG) work there.

## Premise

The real cause is not known (-). An estimate: a denied mount or mmap of the sandbox that gVisor reports as ENOMEM.

## Approach

1. Keep the debug log of runsc for a failed run (a flag or `PODVM_RUNSC_DEBUG`), and name the real error in the line of podvm in place of "out of memory" where the log gives it.
2. `podvm probe` and `doctor --json` (T-2273) report the runsc tier as not available on such a host, with the reason (a probe of a fresh `proc` mount in a user namespace, bounded).
3. Where the cause is the `proc` mount: find a run of runsc that needs none, or refuse the tier with one line that names the denial of AppArmor, and let the ladder take the next rung.

## Decision

-

## Prove

On a host that denies a fresh `proc` mount (a Colab runtime, or a test container with an AppArmor profile that denies it), `podvm run --podvm-tier=runsc mirror.gcr.io/library/alpine:3.20 true` exits 125 with one line that names the denial, `podvm doctor --json` gives the runsc row `available: false` with that reason, and a run with no tier takes another rung.

**Amended (2026-12-09), the owner's measurements.** PodUtils/podvm#793 (comment of 2026-12-09): gvx (gfire-sigs/gvx, gVisor's systrap platform behind the rootless CLI `rungvx`, v0.36 and v0.37) runs on the same Colab runtime as an unprivileged user behind a user and network namespace fence, where runsc fails because AppArmor denies a fresh procfs. It runs OCI images and `apk` installs through its own NAT; systemd runs as PID 1 but prints nothing (no `/dev/console`, gfire-sigs/gvx#475). Patches filed upstream, each with a tested diff: gfire-sigs/gvx#472 (`TUNSETIFF` with `IFF_VNET_HDR`; with it tailscaled 1.106 joined a tailnet on a real `tailscale0` and Tailscale SSH worked), #473 (inotify `read(2)` with a short buffer gives EINVAL; wireguard-go exits), #474 (netlink refuses `RTMGRP_IPV4_RULE`), #475, #476 (no Landlock: `rungvx info` claims it, and the `-v` error does not name `--allow-bind-attach`), #477, #478 (`--link-socket`). Items 1 to 4 are in upstream gVisor too, so they would also help runsc once it can start. A packaged `rungvx` is PodUtils/static-pkgs#33. Effect on the Approach: step 3 has an answer for this host shape, a gvx rung ([T-2301](machine.md), PodUtils/podvm#812), beside the refusal of the runsc tier.

**Amended (2026-12-09), what the CI profile shows.** In `colab.yml` run 48288809321 (`6db288e`, the profile of the job: AppArmor `podvm-colab-like` and Docker's default seccomp plus `pivot_root`) the recorded runsc check gave `runsc rc=0`. With Docker's default seccomp (run 48279904708) it gave rc=128 (StartRoot, "connection reset by peer"). So in the CI profile the runsc failure followed the seccomp refusal of `pivot_root`, and the real Colab failure ("out of memory", #793) is not reproduced by the profile. The profile cannot yet prove the Prove clause of this entry: it needs a profile that refuses the fresh `proc` mount for runsc the way Colab does ([T-2288](gate.md) names the job).

# T-2282: Study urunc (the unikernel runtime of CNCF) as a reference

**Source:** PodUtils/podvm#792 (the owner, 2026-12-08)
**Category:** machine
**Milestone:** none
**Priority:** P3
**Effort:** M
**Status:** open

## Problem

The owner asks podvm to study, research and learn from https://github.com/urunc-dev/urunc, a runtime of container images as unikernels and microVMs.

## Premise

podvm has the machine tier, the unkernel rung and the PVM rung; urunc runs OCI images of unikernels on several monitors (QEMU, Firecracker, Solo5). Its lessons can touch T-2119 (unkernel), T-2272 (the box), T-2122 and the cost of each rung.

## Approach

Follow docs/methodology/references.md: capture the tree at a commit as an issue with the label `reference`, map it in `references/README.md`, and write the lessons that podvm takes as entries or as notes on the entries they touch, each with the file of urunc that it comes from.

## Decision

-

## Prove

`references/README.md` names urunc with its commit, and the lessons are recorded on the entries that take them (or the study records that none applies), with the files of urunc that they come from.

# T-2284: `PODVM_QEMU` is ignored on the Linux machine tier, and the QEMU of the host wins over the QEMU of podos

**Source:** a recon of 2026-12-08 on the fleet machine of request #788 (the side finding of T-2283)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

The manual (`crates/podvm/src/environ.rs`, `PODVM_QEMU`) says "Names the qemu-system-x86_64 program. With no value, podvm uses PATH, then the copy in the store", with no scope of a tier. A Windows guest reads it (`windows/plan.rs`, `program`). A Linux guest of the machine tier does not: `machine/guest/arch.rs` (`emulator`) calls `windows/tools.rs` (`emulator_for`), which takes `qemu-system-x86_64` on PATH, else the store copy, and never reads the variable. On the fleet machine, `PODVM_QEMU=.../qemu-11.1.3/bin/qemu-system-x86_64 podvm run --podvm-tier=machine ... true` ran `/usr/bin/qemu-system-x86_64` (Debian 10.0.13). The same run used TCG on a host with `/dev/kvm` and no `PODVM_MACHINE_ACCEL` (unchecked, -). The ruling "Ownership of the distribution" (`docs/decisions.md`, 2026-12-03) says that hypervisors come from podos, but the host QEMU on PATH wins over the QEMU of podos in the store (T-1875, older than the ruling).

## Premise

`windows/plan.rs` (`program`) has the order `PODVM_QEMU`, PATH, the store; `PODVM_QEMU_SHARE` defaults to `/usr/share/qemu` where `PODVM_QEMU` is outside the store. `doctor/scope.rs` takes PATH first too, so doctor and run agree today.

## Approach

1. One function gives the emulator of each tier (Linux machine, Windows, PVM, doctor): `PODVM_QEMU` first, then the QEMU of podos in the store (the ruling of 2026-12-03), then PATH where the store cannot give one (no network, an arch with no pin), with one line that names the choice where it is not the store. The firmware path (`PODVM_QEMU_SHARE`) follows the same choice.
2. Find why the run took TCG on a host with `/dev/kvm` (`arch::accel` and the probe of KVM in the context of the run), and fix it or record why.
3. The manual and `docs/limits.md` name the rule for each tier. A table test of the choice (the variable, the store, PATH, none) for each tier.

## Decision

The store before PATH applies the ruling of 2026-12-03 (a call of the lead; the owner can reverse it).

## Prove

`PODVM_QEMU=PATH podvm run --rm --verbose --podvm-tier=machine mirror.gcr.io/library/alpine:3.20 true` runs that program on a host with another `qemu-system-x86_64` on PATH, and with no variable the run takes the QEMU of podos in the store; the table test fails on the old code.

## Done

**Done (2026-12-08).** `49524424`: `crates/podvm/src/qemu_choice.rs` gives the one rule, `PODVM_QEMU`, then the QEMU of podos in the store, then PATH with one line, and the firmware directory that follows the choice (`PODVM_QEMU_SHARE`, else the store, else the `../share/qemu` of the program, else `/usr/share/qemu`). The Linux machine tier, `machine ssh`, the Windows plan, the PVM host and `doctor` take it; `PODVM_QEMU=OCI:PATH` of pod-enter stays. The table test of the order (the variable, the store, the store failed with PATH, none) passes, and the test of `emulator_for` and `arch::emulator` with the variable fails on the old code. On the fleet machine (request #788), with `/usr/bin/qemu-system-x86_64` (Debian 10.0.13) on PATH: no variable ran the store QEMU 11.1.3; `PODVM_QEMU=/usr/bin/qemu-system-x86_64` ran that program; `PODVM_QEMU=/nonexistent` exited 125 with "machine tier: /nonexistent: No such file or directory (os error 2)"; `doctor` and `windows doctor` name the store QEMU. The run took TCG because `/dev/kvm` of that machine was no longer a device (an empty regular file of mode 000; `doctor` gave "open(/dev/kvm, O_RDWR)=ENOTTY"), so the choice of TCG was right.

# T-2290: The machine tier prints a 9p notice for each -v on every run, whatever --verbose says, with the mapped-xattr text for :mapped,ro

**Source:** PodUtils/podvm#803 (the owner, 2026-12-08, a Google Colab CPU runtime, `v0.2.0-beta.43`)
**Category:** machine
**Milestone:** none
**Priority:** P3
**Effort:** S
**Status:** done

## Problem

On the machine tier each `-v` prints one notice line on stderr on every run, with no check of `--verbose` or `-q`. `vol::notices(...)` is called in `crates/podvm/src/machine/guest.rs`, and the lines come from `notice_lines` in `crates/podvm/src/machine/guest/vol.rs`. The `:mapped` line is about 300 characters. It also prints for `:mapped,ro`, where the guest writes nothing and the clause on ownership does not apply. It cites `TODO/machine.md T-2103`, a reference for the developers of podvm, not for its users. A launcher with two `:mapped` volumes writes two such lines into each guest start, in a stderr that it keeps for the errors of the payload. The plain `-v` and `:ro` lines (T-1723) have the same shape, and `--storage-opt size=` adds a clause to each. The text helps once, when a user picks a mode, and is noise on the hundredth run.

## Premise

The facts must stay available in a form that a program reads. The 9p mount on the machine kernel is #782. The notices of T-1723 and T-2103 are the source of the text.

## Approach

1. Print the lines only under `--verbose`, or once for each host path and store (a marker in the store).
2. `-q` (or `PODVM_QUIET=1`) silences them, and each other informational line of a successful run.
3. For `:ro` and `:mapped,ro`, drop the clause on where writes land and who owns them.
4. Give the mode of each volume (`9p`, `9p-mapped`, `copy`, with `ro`) in `inspect` and `--report`.
5. In all user-facing notices, put the references to the record (the paths under TODO) behind `--verbose`.
6. A table test of `notice_lines` (the mode, `ro`, the verbosity) pins the text.

## Decision

-

## Prove

`podvm run --rm --podvm-tier=machine -v /tmp/x:/x:mapped,ro mirror.gcr.io/library/alpine:3.20 true 2>&1 >/dev/null | wc -c` prints 0 once QEMU and the kernel are in the store. With `--verbose` it prints one line for each volume, with no clause on ownership for `ro`. `podvm inspect` of a detached machine container lists each volume with its mode. The table test fails on the old code.

## Done

**Done (2026-12-09).** The run on the fleet machine of #813 (below) holds each clause of the Prove under KVM: no line with no `--verbose`, one line for each volume with `--verbose`, the mode of each volume in `inspect` and in `--report`. The table test holds the rest.

**Partial (2026-12-09).** `73b2f963` and `19284180`: a 9p mount that works as asked (plain, `:ro`, `:mapped`, `:mapped,ro`) gives its line only under `--verbose`; a `-v` that became a copy keeps its line by default (a write does not return to the host), with its reference to the record only under `--verbose`; `:mapped,ro` has its own text (the guest sees the owners of `user.virtfs.*` and writes nothing). The table test `the_line_of_a_volume_tells_the_true_cause_of_a_copy` covers each kind of volume with and without `--verbose`. **Mode of each volume (2026-12-09).** `vol::Mode` and `vol::modes` (`crates/podvm/src/machine/guest/vol/mode.rs`) are the one decision: `notice_lines` matches on it, and its word (`9p`, `9p,ro`, `9p-mapped`, `9p-mapped,ro`, `copy`, `copy,ro`) goes to `--report` as the optional `machine.volumes` (`destination`, `mode`; the schema `run-report.v1.schema.json` names `machine`, so the id stays) and, for a detached machine, to the record of the keeper (`volumes` of `podvm_windows::machines::Record`) and to `PodvmMode` in `.Mounts` of `inspect` (the optional `tier_mode` of `Mount`). The table test `the_line_of_a_volume_tells_the_true_cause_of_a_copy` pins the word of each row; `the_machine_volumes_are_an_optional_field_of_the_same_layout` and `a_machine_lists_the_mode_of_each_volume` pin the two outputs. `docs/limits.md` documents the field. Remaining: a guest run of the Prove on KVM (the lead schedules it).

**Amended (2026-12-09), the run on the fleet machine.** Host: Incus container (4 vCPU, `/dev/kvm`), binary `podvm 0.2.0-beta.43` built from `4b5e691a` (`origin/main`). `run --rm --podvm-tier=machine -v /tmp/x:/x:mapped,ro alpine:3.20 true 2>&1 >/dev/null | wc -c`: 766 on the first run (QEMU and the kernel entered the store, the other notices of that start), 0 on the second. With `--verbose`: one line for the volume (`-v /tmp/x:/x:mapped,ro is a read-only 9p mount with security_model=mapped-xattr,...: the guest sees the owners and modes ... and writes nothing`), with no clause on ownership of writes, plus the tier line and the T-2296 line. `run -d ... sleep 300` then `inspect --format '{{json .Mounts}}'`: `-v /tmp/x:/x` gives `PodvmMode` `9p` (RW true); `:ro` gives `9p,ro` (RW false); `:mapped` gives `9p-mapped`; `:mapped,ro` gives `9p-mapped,ro`. `--report r.json`: `machine.volumes` is `[{destination: /x, mode: 9p-mapped,ro}]`. `pgrep -a qemu` was empty after the runs; each container removed with `rm -f`. The Prove holds on KVM.

# T-2296: The default NIC of a machine guest takes `host-loopback=off` of the QEMU of podos

**Source:** PodUtils/podos#35 (COORD-015 of podos), the answer to COORD-320 (#795), 2026-12-09
**Category:** machine
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

A guest on the default network reaches the services of the host on `127.0.0.1` through the gateway `10.0.2.2` (T-2283). podos added the option `host-loopback` to `-netdev user` (a patch of `qapi/net.json` that sets `disable_host_loopback` of libslirp 4.9.7) in each QEMU build of `podos-20261208-22f8048`; its check in CI shows that with `host-loopback=off` a connect of the guest to `10.0.2.2:PORT` fails with `Network unreachable`, and `hostfwd` still works.

## Premise

podvm takes its QEMU from the store (T-2284), pinned through `pod-services` of podcrates; the pin must name `podos-20261208-22f8048` or later. A QEMU on PATH or in `PODVM_QEMU` may not know the option. The option closes the loopback part only; the addresses of the host itself stay for COORD-321 (#796).

## Approach

Pin the podos release (check it with `pod-release verify --repo PodUtils/podos --branch main --commit 22f80486970272f07b0aacd924b87015aaf5bd4b DIR`); give `host-loopback=off` to the default user-mode NIC where the QEMU knows the option (read `-netdev user,help` once, or the version of the podos build), else one line that the loopback of the host stays open with that QEMU; keep the exemption of the proxy of `machine/proxy.rs` (a forward of its own in place of `10.0.2.2`). A table test of the argv for each QEMU (podos, other) and network mode.

## Decision

-

## Prove

On a fleet machine with a listener on `127.0.0.1:PORT`, `podvm run --rm --podvm-tier=machine mirror.gcr.io/library/alpine:3.20 sh -c 'nc -z -w 2 10.0.2.2 PORT; echo $?'` prints 1 with the QEMU of podos, and `wget -q -O- http://example.com` works; the table test fails on the old argv.

## Done

**Done (2026-12-10).** `kvm.yml` run 48449388667 (`only=guest`, `0c51b38`, under KVM, the static QEMU 11.1.3 of the store of `podos-20261209-fdc1262`, fetched by the run): clause 5b of experiment 412 starts a listener on the host's `127.0.0.1:PORT`; in the guest, `wget -T 3 http://10.0.2.2:PORT/` gives "can't connect to remote host (10.0.2.2): Network unreachable" (`loop=1`), and `wget http://example.com` exits 0 (`net=0`). Clause 5 (a proxy on the host's loopback through the forward `10.0.2.101`) passes in the same run. The table test `the_default_nic_takes_host_loopback_off_where_the_qemu_knows_it` fails with the option removed (the Partial paragraph below). The run before it, 48447438746 (`a95ff2b`), failed only clause 6 of experiment 412: the 9p notice comes only under `--verbose` since T-2290, and `0c51b38` gives the clause that flag.

**Partial (2026-12-09).** `a84d6f2` and `f71baa6`: the default user-mode NIC gets `host-loopback=off` where the QEMU accepts it (`machine/guest/loopback.rs`); `--podvm-net none` and `--network broker` stay as they were; a QEMU that does not accept it runs as before, with one line under `--verbose` and in `podvm doctor`. Premise corrected: QEMU 11.1.3 gives no help for `-netdev user,help` ("Parameter 'id' is missing", exit 1), so podvm probes each program once with `-machine none -nodefaults -display none -netdev user,id=podvm-probe,host-loopback=off -dump-vmstate /dev/null`, bounded at 10 s: exit 0 on the QEMU of `podos-20261208-22f8048` and `podos-20261209-fdc1262` (also its aarch64 and riscv64 emulators), exit 1 on `podos-20261204-30d303b` and `podos-20261208-766fa28` (measured 2026-12-09, each archive checked against the digest of the release API). A proxy variable on `127.0.0.1`, `localhost` or `::1` becomes `10.0.2.101:PORT` with a `guestfwd` to a relay of podvm, which tries `127.0.0.1:PORT`, then `[::1]:PORT`; the path of podvm in the command of each forward is quoted for `g_shell_parse_argv` of libslirp and its `,` doubled for QEMU (`broker::quote_cmd_word`). Tests: `the_default_nic_takes_host_loopback_off_where_the_qemu_knows_it` (QEMU x network mode x proxy; it fails with the option removed), `a_program_is_probed_once_and_each_failure_says_no`, `the_relay_command_keeps_the_path_one_word`. One TCG run on the cloud host (no `/dev/kvm`), `PODVM_QEMU` the QEMU of `podos-20261208-22f8048`, a listener on `127.0.0.1:38123`, `-e http_proxy=http://localhost:38123`: exit 0, `nc -z -w 2 10.0.2.2 38123` gave 1, the variable was `http://10.0.2.101:38123`, and the listener logged the request of the guest's `wget` through the forward; no emulator stayed (`pgrep` 1). Experiments 412 (clause 5) and 421 (clause 2) take the forward address. Remaining: podcrates `v0.91.0` pins the store QEMU at `podos-20261204-30d303b`, which does not accept the option, so the default QEMU of the machine tier keeps the loopback open until podcrates moves the pin (a COORD `(to podcrates)`); then the Prove with the store QEMU, with `wget` of the internet, on `kvm.yml` or a fleet machine. The desktop Windows guest has its own NIC, which this entry does not change (C36).

**Amended (2026-12-10, T-2315).** The pin is taken: podcrates `v0.92.0` moves `podos-qemu` and `podos-qemu-system` to `podos-20261209-fdc1262` (PodUtils/podvm#811), and `podvm-windows/src/tools.rs` takes the same release (the archive and the binary of `qemu-system-x86_64`; `qemu-img` and the data keep their pins). On the cloud host (root, no `/dev/kvm`, no QEMU on PATH), `PODVM_STORE=DIR podvm doctor --fetch` with an empty store fetched the store QEMU and printed `ok scope.user-net: DIR/tools/qemu-11.1.3/bin/qemu-system-x86_64 has the user netdev; it has host-loopback=off, which a guest run sets`, and `asset qemu: yes`; no emulator stayed (`pgrep qemu` 1). The first run found that the URL macro of the table still named the old release (sha256 mismatch: pinned `8b0dcfc1...`, downloaded `041d603c...`); the take fixes it. Remaining: `kvm.yml` (`only=guest`) with experiment 444 and the store QEMU, with `wget` of the internet.

# T-2298: A test of `save` hangs where the shell that starts it ignores SIGHUP or SIGINT

**Source:** the builds of the workers on 2026-12-09 (the cloud host and the fleet machine of request #807)
**Category:** gate
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

`tests/save_outputs` (`a_signal_of_save_...`) hung for about 65 minutes in `podvm save` (`wait_for_partner`) under `cargo test --workspace` on the cloud host, and passed on a second run. On the fleet machine it hangs where the shell that starts the run ignores SIGHUP or SIGINT (`nohup`, or `&`). The test sends a signal that the inherited ignore hides, so it waits for an end that does not come. T-2278 is the same class in the code of a pty.

## Premise

The test expects the default action of the signal in its child.

## Approach

The test resets the signals that it sends to their default in its child (`pre_exec`), or ignores them on purpose in the test process and asserts the behaviour of podvm under it, and bounds its own wait. If `podvm save` itself keeps an ignored signal that it relies on, reset it there as T-2278 does.

## Decision

-

## Prove

`nohup cargo test -p podvm --test save_outputs < /dev/null` passes in well under 5 minutes, with SIGHUP and SIGINT ignored by the shell, and fails (hangs past its bound) on the old code.

## Done

**Done (2026-12-09).** The cause was the test, not the product. `podvm save` keeps a SIGHUP or SIGINT that its caller ignored (`nohup` does so on purpose, `save_load/interrupt.rs`), and the test spawned podvm with the ignore of its own shell, so the signal had no effect and `wait()` never returned. Before: with `trap '' HUP INT` around the test binary (not `timeout`, which resets the actions), `a_signal_of_save_removes_its_temporary_file_and_keeps_the_output` hung until killed after 20 s of the harness. After: `tests/save_signals.rs` starts the child with `pre_exec` that sets SIG_DFL for SIGHUP and SIGINT, and its wait stops after 20 s (it kills the child and fails). The new test `a_signal_that_the_caller_ignored_stays_ignored_in_save` pins the class: the child ignores both signals, a SIGHUP and a SIGINT change nothing, and a SIGTERM still ends the save and removes its temporary file. Both tests pass in 0.6 s under `trap '' HUP INT`; `save_outputs` passes in 0.09 s. The helpers moved to `tests/save_common/mod.rs` (the file had 519 lines).

# T-2300: The host rung serves `podinit adopt`: the trusted image runs as the host with shared namespaces

**Source:** PodUtils/podinit#7 (the owner, 2026-11-28; comments of 2026-12-01 and 2026-12-06; to podvm)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** open

## Problem

`podinit adopt` runs a trusted host image through `--podvm-tier host` (PodUtils/podvm#715, [T-2112](machine.md)). The rung does not exist yet. The image must see the network, PID, IPC and cgroup namespaces of the host and must run its own init as PID 1. `podinit verify --json` must read the rung and its `isolation_grade` from podvm. `podinit replace` needs no podvm code (it writes a kernel and an image to the disk of the host); it uses podvm only where the host has no root, and there podvm's own-kernel rungs run the same distribution as a guest.

## Premise

The issue is a request of podinit to podvm and to podos. PodUtils/podos#5 gives the images and kernels to podos ([T-2120](machine.md)). The boundary of `podnode` (in the image or installed by `adopt`) belongs to podinit and podos (podos#3). Related: #715 (T-2112, the rung), #714 ([T-2113](enter.md), the grade), #732 ([T-2141](machine.md), the podinit patch). Not measured by the issue: the trusted host rung itself.

## Approach

After the host rung of T-2112 exists: the rung shares the namespaces named above, runs the init of the image as PID 1, and leaves the removal of the shim to podinit (no state of the rung stays on the host after `podvm rm`). `probe --json` and `inspect` give the rung and its `isolation_grade` as fields that podinit reads. A host with no root gets a refusal that names the own-kernel rung. Answer the issue by a COORD issue `(to podinit)` when the rung runs.

## Decision

-

## Prove

On a root host, `podvm run --podvm-tier host IMAGE` runs the init of the image as PID 1, with the namespaces of the host shared (`readlink /proc/self/ns/net` equal to the host's), and `podvm probe --json` gives the rung and its grade. After `podvm rm`, the managed surface of the host is byte-identical to the one before the run.

# T-2301: A gVisor systrap rung (`--podvm-tier gvx`) for hosts with no KVM where runsc cannot start

**Source:** PodUtils/podvm#812 (the owner, 2026-12-09)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** open

## Problem

On a Google Colab CPU runtime and on similar Docker-in-COS sandboxes, there is no `/dev/kvm` and the runsc tier cannot start, because AppArmor denies a fresh procfs ([T-2281](machine.md), PodUtils/podvm#793). The ladder has no rung that gives the syscall surface of gVisor there.

## Premise

The owner measured gvx (gfire-sigs/gvx, gVisor's systrap platform behind the rootless CLI `rungvx`) on a Colab CPU runtime on 2026-12-09. It runs OCI images as an unprivileged user behind a user and network namespace fence, with the sentry of gVisor (Go, behind its own seccomp filter) in place of a guest kernel. Cost against the UML rung and native, from PodUtils/podvm#715 (see [T-2112](machine.md)): system call 4.3 us, 2.1 us, 0.11 us; fork + exec 5.2-6.4 ms, 2.4 ms, 0.7-0.9 ms; integer loop equal to native on each rung.

The patched `rungvx` that the rung needs does not exist as a release. It needs a real TUN for tailscaled, a console for the output of systemd, and inotify for wireguard-go. Upstream issues: gfire-sigs/gvx#472 to #478. The package is requested as PodUtils/static-pkgs#33. Related: [T-2131](machine.md) (the UML rung), [T-2117](machine.md) (throwaway machines), [T-2288](gate.md) (the Colab-like CI profile; the issue says the profile of PodUtils/podvm#801 would test both rungs). Not known: the isolation grade that the rung reports (-), the exit codes on refusal (-), and the cost of the rung on a host other than Colab (-).

## Approach

1. A rung `gvx` that drives `rungvx`. Take the binary from static-pkgs by URL and SHA-256 (T-2009 style, as for runsc); it stays a stand-in until PodUtils/static-pkgs#33 ships the patched build. The ladder takes the rung where the namespace and machine rungs refuse and `/dev/kvm` is absent; the order is below the UML rung for compatibility and above it for attack surface, so `probe --json` lists it and the caller picks with the flag.
2. Rule 2a first: a driver of an external rung that a sibling (podrunner, podinit) can need goes through podcrates. Search `pod-*` for the runsc and UML launchers; if none has a shape for `rungvx`, open a COORD issue `(to podcrates)` and write nothing beside it. Only the choice of the rung and its probe stay in podvm.
3. Network, two modes. The default is the per-flow NAT of gvx (IPv4). The second is the L3 link mode, `rungvx run --link-socket PATH` (gfire-sigs/gvx#478, tested on Colab), with a TUN in podvm's own namespace: the kernel of the fence routes and filters the packets of the guest, so the slirp and nft fence of podvm applies. Prefer the second where the fence exists.
4. Bind mounts: on a host with no Landlock, pass `--allow-bind-attach` (gfire-sigs/gvx#476); `rungvx info` claims Landlock there, so podvm probes Landlock itself and does not trust that claim. Read a refusal of a read-write bind of a directory the user cannot write (gfire-sigs/gvx#477) as a named refusal, not as a bare error.
5. `probe` and `doctor` report the rung, its reason where it is not available (no `rungvx`, no user namespace, the build lacks the patches), and its measured cost. Each failure gives one true line and a documented exit code.
6. A CI row in the Colab-like profile ([T-2288](gate.md)) runs the rung and the UML rung on the same host shape.

## Decision

Waits (2026-12-10): static-pkgs released `gvx-0.37.10002026120700` with the five patches (PodUtils/static-pkgs#35, R-006). COORD-337 (#829) asks podcrates for the pin in `pod-services`, the rung of the ladder with its grade, and an answer on a shared launcher of an external OCI runtime (rule 2a).

## Prove

On a host with no `/dev/kvm` where `podvm run --podvm-tier=runsc` is refused (a Colab runtime, or the Colab-like profile of T-2288), `podvm run --podvm-tier=gvx mirror.gcr.io/library/alpine:3.20 true` exits 0 as an unprivileged user and reports the rung `gvx`; `apk add` works through the NAT, and with `--link-socket` the guest has a routed network that the fence filters. With the patched `rungvx`, tailscaled joins a tailnet on a real `tailscale0`. A host with no `rungvx`, or with a build that lacks the patches, gets a refusal with one line that names the missing part, and `doctor --json` gives the row `available: false` with that reason.

# T-2304: Experiment 479 sees two CPUs after `limits.cpu=1` of a running incus instance, at times

**Source:** `kvm.yml` runs 48018370879 (`582b048c`) and 48339904923 (`30fdab4`), job "incus tier on cgroup v2", step "experiment 479 (live instance limits)"
**Category:** machine
**Milestone:** none
**Priority:** P3
**Effort:** S
**Status:** done

## Problem

In 2 of 7 runs of the job, the phase "process-update" of experiment 479 lowered `limits.cpu` from 2 to 1 on a running instance; the configuration of incusd said 1, and `Cpus_allowed_list` in the instance still gave 2 CPUs after the 30 tries of the experiment (30 s). The memory and the process limits held. The other 5 runs passed.

## Premise

Cause (read in lxc/incus `v6.0.0`): incusd applies a count of CPUs only in its balancer `deviceTaskBalance` (`cmd/incusd/devices.go:416`). The balancer has no timer. It runs on a CPU hotplug event or on a message of `cgroup.DeviceSchedRebalance` (`devices.go:679-692`). `lxc.Update` sends that message with `cgroup.TaskSchedulerTrigger` for a changed `limits.cpu` (`internal/server/instance/drivers/driver_lxc.go:4695-4697`) during the live apply, before it writes the new config to the database (`driver_lxc.go:4804`). The balancer loads the instances from the database (`devices.go:472`, `instance.LoadNodeAll`). It can read the old count, 2, and set the old cpuset. The send is non-blocking on a channel of 2 slots, and a full channel drops the event (`internal/server/cgroup/cgroup_cpu.go:10-19`), so a busy balancer can also miss it. Nothing runs the balancer again, so a longer wait cannot help (the log of the last miss: 30 s, 2 CPUs). The incusd log of the missing run has no line "re-balancing" after the change (the log level is not debug, so this is -).

## Approach

Read the code of incusd 6.0 for the balancer of `limits.cpu` (when it runs), and the log of incusd of a run that misses. If the balancer runs only on an event, podvm can ask for it (a pinned set, for example `limits.cpu=0` for one CPU, applies at once), or the experiment can wait for the next event. Keep one true line where podvm cannot make the count hold.

## Decision

A second PATCH of the same count sends no event (incusd sends one only for a changed key), and a pinned set goes through the same balancer, so podvm sends a changed count. After `podvm update --cpus N` on a running container, `incus/update_cpu.rs` reads `Cpus_allowed_list` of the init process of the instance (`pid` of `GET /1.0/instances/NAME/state`, then `/proc/PID/status`: no exec, no root). It polls 12 times each 250 ms (3 s, an estimate: the balancer runs within milliseconds of an event it gets). Where the count does not hold, it sets N+1 (N-1 where the host has no more CPUs), then N, at most 3 rounds. Where it still does not hold, `podvm update` writes one line (incusd's CPU balancer did not apply the count; set it again) and exits 125, as for each other limit that does not hold (`docs/incus.md`). Where `/proc` has no such process (podvm and incusd in different PID namespaces), podvm says so on stderr and exits 0: the config holds, the count is not checked. A table test pins the decision (held at once, after a round, never, a host of 1 CPU, a count above the host). Experiment 479 keeps its strict poll of 30 s and does not repair the count.

## Prove

Experiment 479 passes in five `kvm.yml` runs (`only=incus`) in a row, with podvm alone sending the new events.

**Amended (2026-12-09), pass 1 of 5.** `kvm.yml` run 48362924836 (`only=incus`, `5ee4116`, with the check and the new event of `podvm update --cpus`) passed experiment 479 and experiment 520.

**Amended (2026-12-10), passes 2 and 3 of 5.** `kvm.yml` run 48369075626 (`only=incus`, `ec2fa04`) and run 48452156235 (`only=incus`, `54c61cd`) passed experiment 479 (and experiment 520 in the second). Two more passes in a row remain.

## Done

**Done (2026-12-10).** Experiment 479 passed in five `kvm.yml` runs (`only=incus`) in a row, with podvm alone sending the new events of `podvm update --cpus` (`incus/update_cpu.rs`): runs 48362924836 (`5ee4116`), 48369075626 (`ec2fa04`), 48452156235 (`54c61cd`), 48467157546 (`6c19786`) and 48470472570 (`577dde5`). The experiment keeps its strict poll of 30 s and does not repair the count.


# T-2320: The first guest after a fetch of the store QEMU can miss its exec port, and leaves its files in `/tmp`

**Source:** the worker of T-2306 (2026-12-10, the cloud host, TCG, the store QEMU 11.1.3)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

Once in a series of runs, the first `podvm box` on the machine route after the fetch of the store QEMU exited 125 with "podvm exec: the exec port of the guest (...): No such file or directory (TODO/machine.md T-1750)" (`machine/guest/exec.rs`). That guest left `/tmp/podvm-guest-HASH.chd` and `/tmp/podvm-guest-HASH.err` (`machine/guest/stderr.rs`, `channel.rs`). The next run did not repeat the fault. A failure must give the cause and leave nothing behind (T-1859).

## Premise

Not measured: whether `exec` reads the port before the guest made it (a race of the first boot, slower after a fetch), or whether the guest ended before (-). The files in `/tmp` are the stderr file and the channel directory of the guest; the path of the failure does not remove them.

## Approach

Find the order between the keeper that starts the guest and the `exec` of the box: wait for the port with a bound and say which side is missing. Remove the stderr file and the channel directory on each exit of a guest, the failure included. A test that ends a guest before its port exists and checks that no file stays.

## Decision

The cause is an order of two steps. `run -d` (`machine/detach.rs`, `wait_up`) returns when the keeper wrote `emulator.pid`, and the keeper (`machine/guest/drive.rs`) writes that file directly after the spawn of the emulator. The emulator makes the exec port (`-chardev socket,...,server=on,wait=off`) later: it first waits for the stderr port (`wait=on`) and makes the other chardevs in their order. `podvm box` starts `podvm exec` at once after `run -d`, and `exec` connected one time only: a slow start of the emulator (the first start of a QEMU that was just fetched) gave ENOENT. The files stayed because `podvm box rm` then gave SIGTERM to the keeper before the guest took signals: `signals::Forward::poll` ended podvm with the signal (`raise`), and no step removed the files of the run.

The fix: `exec::port` waits for the port while the emulator of the record runs, at most `PORT_WAIT` (60 s), and retries only ENOENT and ECONNREFUSED, each 50 ms. Its line names the missing side: "the guest ended before its exec port (...) came: WHY", or "the emulator of the guest runs, and its exec port (...) did not come within 60 s (ERROR): WHY". WHY is the end in the record, or the last line of `keeper.log` (`detach::keeper_tail`, its last 4 KiB; `wait_up` uses it too). The exit code stays 125. `Forward::own` gives the forward the stderr socket, the run directory and the emulator; before `raise`, `Forward::leave` gives SIGKILL to the process group of the emulator and calls `rundir::end`, which now also removes the QMP socket of a state's run. The failure of `pvm_host::adjust_argv` also calls `rundir::end`, as the channel directory exists then. A keeper that gets SIGKILL still leaves its files: no step of podvm runs then, and the next run does not sweep `/tmp/podvm-guest-*` (-).

## Prove

The test above fails on the old code. Ten runs in a row of `podvm box --kernel own --allow-emulation --image mirror.gcr.io/library/alpine:3.20 -- true` in a fresh `HOME` (each with a new fetch of the store QEMU) under TCG exit 0, and `/tmp` has no `podvm-guest-*` after them.

## Done

**Done (2026-12-10).** Each clause of the Prove holds. Tests (`cargo test --release -p podvm --bin podvm`): `exec_waits_for_the_port_and_names_the_side_that_is_missing` (4 rows with a stand-in emulator: it ends before the port, the port comes after 400 ms, the bound passes, a path that `connect` refuses) and `the_files_of_a_guest_go_when_a_signal_ends_podvm_before_its_port` (the test binary runs itself as a stand-in keeper with a stand-in emulator and the files of a run, and gets SIGTERM before the guest takes signals: the keeper ends with SIGTERM after its line, the emulator ends, and no file stays). With the old behavior (one `connect`, no `leave`) both fail: the first with "No such file or directory", the second with "podvm-guest-0123456789abcdef.err stays". Evidence (the cloud host, root, no `/dev/kvm`, TCG, the release build of this change): ten runs in a row of `podvm box --kernel own --allow-emulation --image mirror.gcr.io/library/alpine:3.20 -- true`, each with `timeout 900` in a new `HOME` and a new directory, each with a new fetch of the store QEMU 11.1.3 and a pull of the image, exited 0 in 17.5, 19.1, 21.9, 9.7, 9.3, 10.5, 17.9, 11.3, 10.1 and 10.2 s; `podvm box rm` after each exited 0 (0.2 to 0.3 s). After each run, `/tmp` had no `podvm-guest-*`, and `pgrep qemu` found no process. The ten `HOME`s were removed.
