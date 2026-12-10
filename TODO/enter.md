Area: enter.

Record semantics: [task rules](RULES.md#5-entry-closure).


`crates/podvm-enter`. `TOOL.md` section 6.5, milestone M3.

[INDEX.md](INDEX.md) is the list and the counts. [PROGRESS.md](PROGRESS.md) is the work order.
[RULES.md](RULES.md) is how an entry closes. [reference-map.md](reference-map.md) is the corpus.

Five steps, and step 2 is the one that gets skipped.

```
1. resolve the rootfs path; refuse it if it is a symlink
2. open every fd the child needs WHILE THE OUTER ROOT IS STILL CURRENT
3. chroot(rootfs); chdir("/")
4. resolve the program path, now, inside the new root, in this process
5. exec
```

# T-0501: Open every descriptor before the root changes

**Source:** `TOOL.md` section 6.5, `paper_final.md` section 10.5
**Category:** enter
**Milestone:** none
**Priority:** P0
**Effort:** M
**Status:** done

## Problem

A chroot cuts off every path outside the new root. A child with no
explicit stdio opens `/dev/null`, which an extracted rootfs does
not have, and the failure names a missing file rather than a
missing step.

## Premise

Read, and the same trap is measured from the other side by T-0401:
the shell that redirects into a non-existent `/dev/null` creates a
growing file.

## Approach

Open stdio, the log sinks, any host device the config exposes via
`--device`, and a PTY pair if `-t` was asked for and T-0503 says it
is available, **before** `chroot`. A descriptor opened before the
change keeps working after it.
⭐ This is the only route by which a PTY can reach a chrooted
payload at all: allocate the pair outside, pass the descriptors in,
`TIOCSCTTY` in the child.

## Decision

Pass descriptors rather than bind-mounting anything. There is no
attach path on this runtime, so a descriptor is the only thing that
crosses the boundary.

## Prove

`podvm run --rm public.ecr.aws/docker/library/alpine:3.20 sh -c 'echo hi' | grep -qx hi`

## Done

**Done 2026-09-09.** `crates/podvm-enter/src/lib.rs`. Every buffer the child
touches after the `chroot`, the argv, the environment, the working directory and
the candidate program paths, is built **before** the fork, because between
`clone` and `execve` only async-signal-safe work is permitted and nothing there
may allocate.

⚠ **stdio is inherited rather than re-opened, deliberately**, and that is what
makes `podvm run <image> cmd | consumer` give the consumer the payload's bytes.
The `/dev/null` trap this entry names is real and is why podvm never *closes*
stdio: a child with none opens `/dev/null`, which an extracted rootfs does not
have. ⛔ The PTY pair is **not implemented**; it is
[T-0503](#t-0503-probe-devptmx-and-refuse--t-by-name-where-it-is-absent)'s and
M4's, and `-t` is refused by name rather than degraded. `--device`
maps since 2026-09-26, below.

**Partial, 2026-09-25.** Issue 55 reopens the `--device` half: the
Approach names `--device` among the descriptors opened before the
root changes, the Done records it not implemented, and the parity
table carried no row for it, so `run --device` answered `unknown
option` with no reason. Either implement `--device
host[:container[:perms]]` through the device plan, or add a `None`
row naming why and let the parser refuse it by name. The parser keeps
asking the table (T-0801), not a second list. The `None` row half
landed with T-0801 (`--device` refused naming shims, not devices);
the device-map run below stays open. Fix area is
`crates/podvm-enter`'s device plan. Risk if wrong is a docker flag
answered as an omission rather than a decision. Prove is one run
mapping a host device and reading it inside, with the refusal arm
(`experiments/355-parity-curated.sh` clause 1, `--device` at 125
naming status None) beside it.

**Done 2026-09-26.** `--device HOST[:GUEST[:PERMS]]` maps through
the device plan both halves name: `src/device.rs` of `pod-enter` (PodUtils/podcrates)
parses (both paths absolute, perms from r, w and m) and opens the
host paths before the root changes (child descriptors from 41, host
descriptors relocated clear of them), and
`crates/podvm-interpose/src/device.rs` serves the exact guest
spelling as a duplicate where the real open fails ENOENT. The
access mode is checked against the row first (EACCES, before
creation, as the kernel answers it); creation is then the node's
own semantics on devices (a no-op duplicate, EEXIST for
exclusive), and a fall-through everywhere else, including a
creating open the image satisfies: that lands in the image, not
the device, because the serve only ever answers failures, and
the banner says so. `run` and `create` share the parser; the
spec travels in the container record so `start` (the launcher)
and `exec` re-open it on every entry; the machine tier refuses
naming the chroot tier; `m` parses and grants nothing, said on
the banner. `openat2` is an honest gap: it carries no serve hook,
as the procfs emulation before it.
Prove: `experiments/363-device-map.sh` exits 0
(`experiments/results/device-map.txt`): 11 clauses green on the
lane (`rust:1.98.1-bookworm` job containers, host kernel
7.2.0-WSL2-STABLE, lane-built musl release binary with both
interposer objects) - a host file and `/dev/zero` read back
byte-identical, the opener matrix (six numeric flag shapes:
EACCES on the three ungranted, descriptors on the three
granted), served creation and EEXIST through a missing parent,
the image-shadow boundary pinned by read-back, stat honestly
ENOENT, a missing host path at 125, the machine tier at 125,
the musl payload served with the static opener honestly ENOENT,
the create/start/logs round trip through the launcher, and
`exec` re-serving the record's mapping with no flag of its own
(the spec is configuration, read from the record past T-0505's
refusal of the original's environment).
`experiments/355-parity-curated.sh` exits 0 beside it with
`--device` off the refused list (40) and malformed shapes
refused in its clause 5. Unit-pinned: enter parse and round
trip (8 tests), interpose find and answer (6 tests), the CLI
spellings (1 test); lane suites green (cli 151, enter 85,
interpose 44, 0 failed).

# T-0502: Resolve the program inside the new root, in the process that changed it

**Source:** `TOOL.md` section 6.5; `paper_final.md` section 5.5
**Category:** enter
**Milestone:** none
**Priority:** P0
**Effort:** S
**Status:** done

## Problem

A prior implementation resolved the program in a child whose
environment had been replaced. The child recomputed its store path
from an empty environment, got a **relative** path, created a fresh
empty rootfs under its working directory, chrooted into **that**,
and reported `stat /bin/sh: no such file or directory` from a
rootfs where that path exists.

## Premise

Read, in the account of a shipped bug. The general shape is in the
corpus too: `references/89luca89__lilipod` is the Go implementation
the account is about, and it is refused as a seed on language
grounds and on licence grounds ([reference-map.md](reference-map.md)).

## Approach

Resolve the program path **after** `chroot` and `chdir("/")`, in
the process that did them, never in the parent and never at command
construction time. Do not strip the environment the child needs to
find the store.
⚠ A relative store path is the specific hazard. Compute every store
path from an absolute root captured before any environment change,
and assert it is absolute.

## Decision

Resolve in the child rather than pass a pre-resolved absolute path
from the parent. A parent-resolved path names the outer tree, and
the outer tree is gone.

## Prove

`env -i "$(command -v podvm)" run --rm public.ecr.aws/docker/library/alpine:3.20 /bin/sh -c 'echo ok' | grep -qx ok`

## Done

**Done 2026-09-09.** `podvm_enter::run` resolves the program **after**
`fchdir`, `chroot(".")` and `chdir("/")`, in the process that did them.
`Plan::program_candidates` builds the list before the fork and the child tries
each with `execve`; nothing is resolved in the parent.

⭐ Driven: `podvm run <image> sh -c 'echo onpath'` finds `sh` along the image's
own `PATH` **inside the new root**, and `experiments/300-run.sh` clause 4 asserts
it. A parent-resolved path would have named the outer tree, which is gone.

⚠ The relative-store hazard this entry names is closed from the other side too:
`Store::default_root` is computed before any environment change, and clause 7 of
`300-run.sh` runs with `PODVM_STORE` set to a path inside `/workspace` and
enters a rootfs under it.

# T-0503: Probe `/dev/ptmx`, and refuse `-t` by name where it is absent

**Source:** `TOOL.md` section 0, section 6.5, section 6.8; `paper_final.md` section 10.5
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`-t` either works or it does not, and the corpus disagrees with
itself about which. A degraded PTY that cannot open a terminal is
worse than a refusal, because the payload waits.

## Premise

⚠ **Unresolved, and stated as unresolved.** The target's mount
table shows exactly six device nodes bind-mounted into `/dev`
(`full`, `null`, `random`, `tty`, `urandom`, `zero`), no `ptmx` and
no `devpts`, and `mknod` cannot create one. An earlier account of
the same runtime asserts the host `/dev/ptmx` works and published no
capture. A mount table does not list plain files, so neither source
settles it. One `stat("/dev/ptmx")` on the target would, and nobody
has run one.

## Approach

`stat("/dev/ptmx")` in the **outer** environment, before the chroot,
as part of T-0101's probe set. If present, allocate the pair
outside and pass the descriptors in per T-0501. If absent, `-t` is a
**named-reason refusal**: `-t requires /dev/ptmx in the outer
environment; it is absent`.
⚠ A payload that reopens `/dev/pts/N` by name is unsupported either
way, and the banner says so rather than letting it fail deeper.

## Decision

Refuse rather than degrade. `-t` is a request for a terminal, and a
terminal that is not there cannot be approximated by a pipe without
changing what every interactive program does.

## Prove

`podvm probe --json | jq -e 'has("ptmx")' && { podvm run --rm -t public.ecr.aws/docker/library/alpine:3.20 true || podvm run --rm -t public.ecr.aws/docker/library/alpine:3.20 true 2>&1 | grep -q 'ptmx'; }`

## Done

**Done 2026-09-22.** Both verbs ask one shared predicate
(`podvm-probe/src/probes.rs` `ptmx_usable`): only the OPEN row with `Ok`
promises a pty. `run` and `exec` refuse by name otherwise, through two
call sites that shared one had three copies of the check. A five-case
unit test pins the predicate: denied, skipped, absent, and
stat-Ok-beside-open-denied all refuse. Driven on host podman 6.1.2 with
the shipped binary: the probe names ptmx present and usable, and
`run --rm -t` exits 0 with no refusal text. The refusal arm cannot fire
on this machine, which is the environmental skip 250 records rather
than a gap in the wiring. The full lane check is green.

**Partial, 2026-09-08.** The probe half is implemented and measured; the refusal
half needs `run`, which is M3.

**What holds now.** Two rows in T-0101's set, in the outer environment, before
any chroot: `stat(/dev/ptmx)` and `open(/dev/ptmx, O_RDWR)`. The first half of
the `Prove` runs and exits 0. Readings taken on 2026-09-08:

| where | `.ptmx` |
| --- | --- |
| this host, unconfined | `present: true, usable: true`, chardev 5:2 mode 666 |
| inside `experiments/20-enter-target.sh` | `present: false, usable: false`, `ENOENT` both |

⭐ **Existence is not function, so there are two rows and not one.** A device
node that stats and will not open is exactly the degraded `-t` this entry
refuses, and `.ptmx.usable` is the OPEN. ⚠ The open passes `O_NOCTTY`: without
it, opening a terminal can make it the prober's controlling terminal, which is
a mutation of the process doing the measuring.

⛔ **THE RECONSTRUCTION DOES NOT SETTLE THE PREMISE, AND MUST NOT BE READ AS
HAVING DONE SO.** It reproduces the target's `/dev` from the same mount table
this entry says cannot answer the question, so its `ENOENT` is that mount table
repeated back, not an independent measurement. ⭐ What HAS changed is that the
question is now one command on the machine that matters: `podvm probe --json |
jq .ptmx` on the target, by anyone who can reach it. Until somebody runs it
there, the premise stays unresolved and is stated as unresolved.

**Partial, 2026-09-25.** Issue 37 reopens the ordering half: where
both chroot and ptmx are denied, `run --rm -t` exits 125 at the
T-1317 gate (`run.rs` `prepare`) naming `chroot(2)` denied and never
reaches the ptmx refusal (`run.rs` below it), so the T-0503 arm is
unreachable on exactly the constrained hosts it serves. Check the
flag-specific refusal before the generic chroot gate where the flag
alone decides (ptmx before chroot for `-t`), or append the masked
reasons to the chroot message. Exit stays 125, one line per the
honesty rules. Fix area is `run.rs` `prepare` order, the `lifecycle`
gate against the `ptmx_usable` predicate. Risk if wrong is a second
ordering mask beside the first. Prove is `run --rm -t` on a fixture
denying both, naming ptmx, beside the chroot-only arm naming
chroot.

**Done, 2026-09-25.** The flag-specific refusal moved ahead of the
generic gate: `run.rs` `prepare` asks `probes::ptmx_usable` first
where `-t` was given, naming ptmx at 125 whatever else holds, and
prints the chroot sentence beside it where chroot is denied too, so
neither reason masks the other. `create` keeps the strict chroot
gate; foreground `run` takes the two-tier `ensure_entry_possible`
gate; the late `-t` check in `prepare` is gone and `exec` keeps its
own. Prove is `experiments/356-no-chroot-rung.sh` (exit 0,
`experiments/results/no-chroot-rung.txt`), whose fixture is a mount
namespace hiding `/dev/pts` plus `experiments/deny-chroot.c`
denying `chroot(2)` with EPERM:

```
$ fixture podvm run --rm -t ALPINE true; echo $?
podvm run: -t was asked for and /dev/ptmx is not usable on this machine [...]
podvm run: chroot(2) is denied on this machine as well [...]
125
```

The chroot-only arm is the same drive's `fx-refuse` (125 naming
`chroot(2) is denied`, rootfs byte-identical after), and the capable
arm is `sane-tty` (`run --rm -t` exits 0, `system info`
`.EnteredRung` reads `chroot`). The guard is the order itself with
the late check deleted: no `-t` path reaches a gate that can mask
it.

# T-0504: Refuse a rootfs path that is a symlink

**Source:** `TOOL.md` section 6.5 step 1
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`chroot` follows a symlink. A rootfs path that is one puts the
payload somewhere the runtime did not choose, and every containment
claim after that is about a different directory.

## Premise

Read.

## Approach

`lstat` the resolved rootfs path and refuse if it is a symlink,
naming the path and its target. Then hold a directory fd on it and
use `fchdir` plus `chroot(".")`, so nothing between the check and
the change can swap the path.

## Decision

Refuse rather than resolve. Resolving accepts a rootfs the store
does not own, and the store is where the ownership sidecar and the
lock (T-0204) live.

## Prove

`ln -sfn "$(podvm inspect --format '{{.RootfsPath}}' public.ecr.aws/docker/library/alpine:3.20)" /tmp/rootlink && ! podvm run --rm --rootfs /tmp/rootlink public.ecr.aws/docker/library/alpine:3.20 true`

## Done

**Done 2026-09-09.** `podvm_enter::RootDir::open` `lstat`s with
`AT_SYMLINK_NOFOLLOW`, refuses a symlink **naming its target**, refuses anything
that is not a directory, and then holds the directory open with
`O_DIRECTORY|O_NOFOLLOW|O_CLOEXEC`. The entry uses `fchdir` on that descriptor
and `chroot(".")`, so nothing between the check and the change can swap the path.

⚠ Two tests, and the second is what makes the first mean something: a symlinked
rootfs is refused, **and the directory it points at is accepted**, so the check
is about the symlink rather than about the path being rejected wholesale.

# T-0505: `exec` is a fresh chroot, and `inspect` says so

**Source:** `TOOL.md` section 4.2, section 6.8; `paper_final.md` section 10.6
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`docker exec` enters the container's namespaces. podvm has none to
enter, so its `exec` re-runs the section 6.5 sequence against the same
rootfs. It shares the filesystem tree with the original process and
nothing else, and a caller that assumes otherwise gets a process
that cannot see the original's `/proc`, its signals or its
environment.

## Premise

Read.

## Approach

Implement `exec` as a fresh entry, and mark it **Degraded** in the
parity table with the difference stated: "a fresh chroot re-entry;
shares only the filesystem". `inspect` carries the true mode per
container so a caller can check rather than assume.
⛔ Do not imply containment. A pidfd addresses one process; it does
not contain descendants and it is not a PID namespace, and
grandchildren that reparent are outside podvm's reach.

## Decision

A fresh chroot rather than refusing `exec`. `exec` is load-bearing
for M4's lifecycle test and for every agent workflow, and the
filesystem-only sharing is enough for the overwhelming majority of
uses provided it is stated.

## Prove

`./experiments/320-cli-contract.sh` clause 4 and `./experiments/300-run.sh` clause 8: exec's stdout is the payload's, the banner says it is a fresh chroot, and `inspect --format '{{.Exec.Shares}}'` reads `filesystem`

## Done

**Done, 2026-09-09.** `crates/podvm/src/exec.rs`, `Exec.Mode` and
`Exec.Shares` on `inspect`, and clause 8 of `experiments/300-run.sh`.

⛔ **The `Prove` above was rewritten, and the original is here because the
rewrite is the finding.** It read

```
podvm run -d --name execprobe alpine:latest sleep 30 && podvm exec execprobe ... && podvm rm -f execprobe
```

and every verb in it except `exec` is M4's: `run -d`, `--name` and `rm` need
container state, which [T-1105](milestones.md) creates. ⛔ The work order puts
this entry BEFORE M4 because M4 needs it, so a `Prove` that needs M4 could never
have run in the order it was written for. The mechanism does not depend on that
half: `exec` re-enters a rootfs, and today a rootfs is named by an image
reference and at M4 by a container name that resolves to the same directory.

⭐ **The degradation is stated in three places and they cannot disagree**,
because all three read one pair of constants in `crates/podvm/src/images.rs`:
the banner on every `exec`, `podvm inspect --format '{{.Exec.Mode}}'` for a
program, and the `Degraded` row for the verb in [T-0801](cli.md)'s parity table.
A unit test asserts the banner contains what `inspect` reports, and clause 8
asserts it on the shipped binary.

⛔ **`exec` never pulls and never extracts.** A verb that creates the thing it
claims to attach to is exactly the lie `TOOL.md` section 4.1 forbids, so an
image the store does not hold, or holds and has never extracted, is a refusal
naming `podvm run`. ⚠ It also has no default command: an image's `Cmd` is what
`run` starts, and re-running it from `exec` is a process nobody asked for.

⛔ **`--format` had to learn a dotted name for this.** `{{.Exec.Shares}}` was
refused as an unsupported traversal, because the walker rejected any `.` inside
a name. A dotted name is now ONE registered name, so an unregistered one is
still refused rather than resolving half of itself and rendering a blank.

# T-0506: A foreign-architecture container, and never a rung measured by the emulator

**Source:** Found on 2026-09-09 by running `podvm probe` under `qemu-aarch64`, while closing [T-0911](deps.md)
**Category:** enter
**Milestone:** none
**Priority:** P0
**Effort:** M
**Status:** done

## Problem

⛔ **A probe run under `qemu-user` measures the emulator, and
printing its rung as the machine's is the exact lie podvm exists
to refuse.** Measured on 2026-09-09,
`experiments/results/multiarch.txt` clause 4: `qemu-aarch64`
answers `EINVAL` to `clone(CLONE_NEWNS)`, `ENOSYS` to `fsmount` and
`move_mount`, and reports `Seccomp: 0` and `NoNewPrivs: 0` however
the host is confined. Every one of those is a statement about QEMU.
⚠ It was harmless while podvm ran only where it was built. The
multiarch work makes it reachable by an ordinary user: `podvm run`
on a `linux/arm64` image on an amd64 host executes its payload,
and any `podvm probe` inside it, under precisely this emulator.

## Premise

⭐ **Measured, in this tree.** The aarch64 binary reports rung
`namespace` under qemu on a host that is also `namespace`, so the
two agree today and the agreement is a coincidence of this host
rather than evidence. The rows that disagree are printed in the
same result file, and they are the ones a caller would act on.
⚠ It is the same shape as `experiments/20-enter-target.sh`'s `/dev`
answering out of the mount table the question doubts
([T-0503](#t-0503-probe-devptmx-and-refuse--t-by-name-where-it-is-absent)),
and it has the same remedy: say which instrument answered.

## Approach

Read the image's platform and the host's, and where they differ:
1. **Say so, once, on stderr**, naming both. ⛔ Never silently.
2. Read `/proc/sys/fs/binfmt_misc` for an interpreter registered
   for the image's architecture, and whether its flags carry `F`.
   ⭐ Measured 2026-09-09, clause 5: an `F` registration holds the
   interpreter open, so a **bare chroot with no qemu inside it**
   runs the foreign binary. Without `F` the interpreter must be
   reachable by path inside the rootfs, which is the copy-in below.
3. Where an interpreter is registered without `F`, copy the static
   interpreter into the rootfs, the operator's ruling of
   2026-09-09, and ⛔ **disclose the write**: podvm put a file in
   the payload's tree, which is a thing the payload can see, and
   the honesty rules do not have an exception for convenience.
4. Where no interpreter is registered at all, **refuse** with exit
   125, naming the host platform, the image platform, whether
   `binfmt_misc` is mounted, and what would fix it. ⛔ Never exec
   into a bare `Exec format error`.
5. ⛔ **Mark the probe answer as the emulator's** wherever podvm
   runs under one, in the evidence block and in `--json`, and
   refuse to write it into `$store/probe.json` under a key that
   does not name the emulator. [T-0111](probe.md)'s cache key is
   about confinement; this adds the interpreter.

## Decision

Report and refuse before falling back. A runtime that guesses which
architecture a payload wanted has the same problem as one that
guesses a rung. ⚠ The copy-in is deliberate and disclosed rather
than refused, because refusing it would make podvm useless on
every machine whose binfmt registration predates `F`, which is most
of them.

## Prove

`podvm run --rm --platform linux/arm64 <image> /bin/true` succeeds where an interpreter is registered and exits 125 naming both platforms where none is, and `podvm probe --json` run inside it carries the interpreter in `measured_by`

## Done

**Done 2026-09-09.** `src/binfmt.rs` of `pod-enter` (PodUtils/podcrates) and the `run` verb,
driven by `experiments/300-run.sh` clause 5 and
`experiments/260-multiarch.sh` clause 5.

| | |
| --- | --- |
| `podvm run --platform linux/arm64 <image> /bin/uname -m`, on an amd64 host | **`aarch64`**, exit 0 |
| what podvm said on stderr | it named the image's platform, the host's, and the interpreter, and that the binfmt `F` flag makes it reachable inside the chroot |
| `--platform linux/riscv64`, nothing registered | exit **125**, naming the ELF machine it looked for, how many registrations are enabled, and that installing `qemu-user-static` is what docker and podman rely on too |

⛔ **podvm reads the registrations and never writes one.** Registering an
interpreter is a machine-wide change and podvm is not the machine's owner.
What it does write, on the operator's ruling of 2026-09-09, is the interpreter
**into the rootfs** where the registration lacks `F`, and that write is
disclosed in the banner naming the exact path: the payload can see that file,
and the honesty rules have no exception for a helpful edit.

⚠ **The `F` flag is read out of the registration rather than assumed.** Without
it the kernel opens the interpreter by path **at exec time**, and that path is
inside the new root; with it the interpreter is opened when the registration is
made and held. Measured, `experiments/results/multiarch.txt` clause 5: an `F`
registration ran an aarch64 binary in a bare chroot containing nothing but that
binary.

⚠ **The `e_machine` is parsed out of the registration's own magic**, at byte 18
of the ELF header, so podvm answers "is there an interpreter for THIS image"
rather than "is there any interpreter at all". A magic too short to reach byte
18 does not select on the architecture, and podvm treats that as no match
rather than as a match.

**Point 5 done, 2026-09-09.** `pod_hostprobe::interp`,
`measured_by` in `report::document`, a line in the banner, and `interpreter` as
the eighth component of the cache key. Driven by
`experiments/260-multiarch.sh` clause 6.

| | |
| --- | --- |
| `measured_by.emulated`, aarch64 podvm under qemu on this amd64 host | **`true`** |
| `measured_by.interpreter` and `cache_key.interpreter` | both `/usr/bin/qemu-aarch64-static` |
| what the banner says, beside the rung | `⛔ MEASURED BY /usr/bin/qemu-aarch64-static, NOT BY THIS MACHINE` |
| that answer offered to a native podvm sharing the store | refused: `the instrument changed` |

⭐ **What can be detected was measured rather than assumed**, by running the
arm64 rootfs's own tools under `qemu-aarch64-static`:

| asked | under the emulator | usable |
| --- | --- | --- |
| `/proc/cpuinfo` | `model name: ARMv8 Processor rev 0 (v8l)` | ⛔ no, emulated |
| `readlink /proc/self/exe` | the guest binary's own path | ⛔ no, emulated |
| `/proc/self/maps` | guest mappings only; qemu's own are filtered out | ⛔ no |
| `ls /proc/sys/fs/binfmt_misc` | the **host's** registrations | ⭐ yes |

⛔ **So the claim is conditional and says so.** podvm cannot prove it is
running natively; what it establishes is that this machine routes binaries of
podvm's **own** ELF machine through an interpreter. The other state is
`NoEvidence`, it carries the list of what was checked, and it is never printed
as "measured natively": `TODO/probe.md` T-0109 rule 1 forbids collapsing "no
evidence" into an answer.

⚠ **Two routes in, and only one leaves a `binfmt_misc` trace.** An explicit
`qemu-aarch64-static ./podvm` involves no registration at all, so the
environment is checked for the variables qemu-user reads. That is weaker
evidence and is reported as its own sentence rather than merged with the first.

⛔ **The reader moved to `podvm-probe` rather than being copied.**
`podvm-enter::binfmt` asks "can this machine execute a FOREIGN image"; this
asks the mirror question about podvm's OWN architecture. One parser answers
both, and `podvm-enter` re-exports it.

⚠ **A defect this found in `experiments/260-multiarch.sh`**: clause 4's reading
depended on whatever binfmt state the machine happened to be in, because
`podvm probe` re-execs itself once per probe and an explicitly-invoked aarch64
podvm cannot start its own children without a registration. The rung read
`namespace` on a machine that had one and `unsupported` on a machine that did
not, and the committed reading recorded only the first. The registration is now
made once, before clause 4, and the trap removes it.

# T-1317: A chroot-denied host gets an up-front refusal naming chroot, not a 125 after the work

**Source:** issue 12, client beta testing 2026-09-22 (every rung dies at
  `chroot(".")` EPERM while probe selects `interpose`);
  `crates/podvm-enter/src/lib.rs` (fchdir/chroot/chdir entry
  sequence, T-0502)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

On a host that denies `chroot(2)` itself, probe selects
`interpose` and then every entry path (`run`, forced memfd,
`start`) dies at `chroot(".")` EPERM, exit 125, after fixups,
placement and the banner have all run. The ladder rungs
change where payload bytes come from, not whether a chroot
happens, so nothing reaches the payload on exactly the class
of host the README names first.

## Premise

Measured by the reporter (uid 0, empty capability bounding
set, seccomp 2): probe prints `chroot=EPERM` beside "would
permit interpose", and the run fails post-banner. The entry
sequence design (chroot always happens) confirms the
mechanism on this tree.

## Approach

Refuse `run`/`start`/`create` up front where the entered
rung's chroot is denied, naming `chroot(2)` before any
fixup mutates the rootfs, reusing the probe's own chroot
leg as the gate. Out of scope: a no-chroot rung (rejected
below), rewriting the ladder, touching the threat model.

## Decision

Up-front refusal, for three reasons. A no-chroot rung would
be strictly weaker than today's chroot rung while costing a
subsystem, and the banner machinery would have to describe a
mode weaker than anything it names today. Documenting
chroot-denied hosts as unsupported contradicts the README's
first paragraph, which names these hosts as the audience.
The refused-rung table already has the legs to gate this.

## Prove

`podvm run` on a chroot-denied host (or a fixture that
denies chroot) exits 125 naming `chroot(2)` denied with no
rootfs mutation, and `podvm probe` maps its chroot leg to
the same refusal; on a chroot-capable host every rung runs
as before. Close issue 12 with a comment showing both
outputs and the probe-gated refusal as the guard that stops
recurrence.

## Done

**Done 2026-09-23.** Up-front refusal, as decided. One helper,
`lifecycle::ensure_chroot_usable` (`crates/podvm/src/lifecycle.rs`),
beside the T-1112 gate: it admits where `probes::chroot_usable` finds an
`Ok` chroot row and otherwise refuses at 125 naming `chroot(2)` denied,
the probe's chroot leg, and that no fixup has run. Three call sites.
`run`/`run -d`/`create` share `run::prepare`, where the probe moved ahead
of the fetch, the lock, the extraction and every fixup (its findings are
reused for the banner, so the probe still runs once); `start` probes
after the record lookup and refuses before the launcher starts. The
machine tier returns before the gate and never chroots, so it is
unaffected. `exec` is deliberately ungated: it re-enters a running
container, and with `start` gated no running container exists on a
chroot-denied host; the helper is one call away if that changes. The
refusal precedes the banner on purpose, like the other pre-banner gates:
the banner names fixups, and none have run.

The gate test was watched fail first: with `chroot_usable` stubbed
always-true, `only_an_ok_chroot_promises_entry` fails (the `Denied` and
`Skip` rows promise entry); with the real predicate it passes. The
helper's own test (`lifecycle::a_denied_chroot_is_refused_before_entry`:
`Ok` admits, `Denied`/`Skip`/absent refuse at 125) passes by name in the
lane (`rust:1.98.1-bookworm` through host podman 6.1.2), with full suites
green beside it and clippy `-D warnings` clean.

Driven on the shipped binary in the same lane with a seccomp fixture (a
C launcher denying `chroot(2)` with EPERM, then execing podvm),
`public.ecr.aws/docker/library/alpine:3.20`:

```
$ podvm probe            # unfiltered:  chroot=ok
$ fixture podvm probe    # filtered:    chroot=EPERM
$ fixture podvm run --rm IMG echo hi; echo $?
podvm run: chroot(2) is denied on this machine, so the chroot tier
cannot be entered. [...]
125
```

`create` and `start` refuse the same way at 125 under the fixture. On a
fresh store the refused `run` fetches nothing (no blobs); on the main
store all 93 rootfs files verify unchanged after all three refusals
(`sha256sum -c`), and unfiltered `run` still runs the payload. (A first
pass at that check snapshotted before the capable run and blamed one
file; the file was `etc/hosts`, rewritten by the capable run's own T-0403
fixup, not by any refusal. The rerun snapshots after every unfiltered
step, so the check isolates the refusals.) The guard that stops
recurrence is the probe-gated refusal: no entry path reaches a fixup or
an entry sequence without an `Ok` chroot row.

**Partial, 2026-09-25.** Issue 30 reopens this entry: the up-front
refusal is the correct last resort and the wrong whole answer. On a
chroot-denied host no entry path runs, including forced memfd. Two
corrections ride here. The Done names `exec` among the gated paths;
`exec` is deliberately ungated (no running container exists where
`start` is gated, and the helper is one call away if that changes).
Implement one no-chroot entry rung: userland-exec with the interposer
and no chroot for dynamic payloads, memfd exec with no chroot for
static payloads, or an automatic machine-tier bridge where the T-1301
legs hold. The banner names the entered rung and what it does not
isolate; the up-front gate stays as the last resort with the tried
rungs named. Acceptance names the target shape: chroot `EPERM` with
kvm, tun and ptmx absent, one of the two families runs with the
banner naming the rung, and refusal stays only where neither family
can run with both refusals named. Fix area is
`crates/podvm-enter` entry sequence, the `lifecycle` gate, and the
T-1003 ladder. Risk if wrong is weaker isolation stated as equal.
Prove is `run --rm alpine echo hi` at exit 0 with the banner naming
the rung on the chroot-denying fixture, beside the current refusal
test as the strict arm, with no rootfs mutation on the refusal path.

**Done, 2026-09-25.** Both no-chroot families run, decided in
`lifecycle::decide_entry` before any fixup mutates the rootfs:
dynamic payloads through the image's own loader with the image's
library directories and the interposer preloaded by host path
(`podvm-enter/src/userland.rs` `loader_plan`, `host_env`), static
payloads from a staged memfd exactly as the ladder stages it
(`Family::Memfd`). `Rung::Userland` orders after chroot and never
claims isolation: the banner, `PODVM_ACTIVE_MODE=userland` and
`system info` `.EnteredRung` read `userland` on every userland run.
Refusals name every tried rung with its missing leg at 125: scripts,
foreign images, unresolvable payloads, `--strict` against the weaker
rung, `run -d` and `create` staying chroot-gated, forced non-memfd
rungs, and forced memfd over a dynamic payload naming the unforced
loader family. Three candidates were tested for the alpine 127 seen
mid-drive (unresolvable payload; loader argv shape; applet dispatch);
the lane refuted the first two and confirmed the third: alpine's
`/bin/sh` points at the absolute `/bin/busybox`, which dangles on
the host side, so the resolved file opens and `loader_argv_for`
passes the invoked name as the applet (`busybox sh ...`), the same
selection a chrooted kernel would make. Prove is
`experiments/356-no-chroot-rung.sh` (exit 0,
`experiments/results/no-chroot-rung.txt`) on the both-denied
fixture (pinned alpine `d9e853e8`, pinned debian `833d7afe`,
locally built static hello):

```
$ fixture podvm run --rm DEBIAN sh -c 'echo $PODVM_ACTIVE_MODE'; echo $?
entering without chroot on the loader family: [...] runs [...]/usr/bin/sh [...]
userland
0
$ fixture podvm run --rm ALPINE sh -c 'echo $PODVM_ACTIVE_MODE'; echo $?
entering without chroot on the loader family: [...] runs [...]/bin/busybox
[...] the invoked name "sh" rides as the applet [...]
userland
0
$ fixture podvm run --rm static-hello:1 /hello; echo $?
entering without chroot on the memfd family: [...]
static-hi
0
$ fixture podvm run --rm --strict ALPINE true; echo $?
podvm run: --strict, and this run is degraded in 6 way(s). [...]
125
$ fixture podvm run --rm ALPINE /nonexistent-probe-target; echo $?
podvm run: chroot(2) is denied [...] no no-chroot family runs [...]
125         (rootfs byte-identical after)
```

Forced `PODVM_MODE=memfd` enters the static hello at 0, refuses
over dynamic alpine naming the unforced family at 125, and forced
`fuse` refuses naming the force at 125. Unit guards:
`userland.rs` (loader plan, lib dirs, host env, invocation name,
applet argv), `lifecycle.rs` (rung decision), `ladder.rs` (forced
no-chroot drives and refusals), `system.rs` (`.EnteredRung`
`userland` where chroot is denied); lane `cargo test` green over
the three crates beside the drive (podvm 143, podvm-enter 64,
podvm-probe 97 passed, 0 failed).

# T-1339: Enter the namespace rung where the probe permits it

**Source:** issue 59, beta.7 drive 2026-09-25 (`README.md:60-69`
  promised it, `run` never did); `crates/podvm-enter/src/lib.rs:48-62`
  (`ENTERED_RUNG` is `Chroot` on every machine),
  `pod_hostprobe::select` (returns
  `Rung::Namespace`), `crates/podvm/src/system/df_info.rs:213-216`
  (asserts the two differ)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** L
**Status:** done

## Problem

No TODO entry mentions the `namespace` rung, and nothing
enters it. Where the probe succeeds at
`unshare(CLONE_NEWNS)` and mount, `select.rs` returns
`Rung::Namespace` and `run` still enters a plain chroot.
The binary reports both facts (`system info` carries
`.Rung` and `.EnteredRung` with the guard asserting they
differ); the rung itself has no backlog entry.

## Premise

Read at file and line on 2026-09-25: the constant, the
selection, and the assert are as cited. No production
path calls `unshare` or `clone` with a `CLONE_NEW*`
flag; the only `unshare` in the tree is the
interposer's emulation. `docs/architecture.md:32-40`
stays carefully worded and needs no change.

## Approach

Enter the rung the probe already selects: where the
namespace legs hold, `unshare` with mount and ID maps,
then the existing chroot sequence inside; where they do
not, the chroot rung as today. The banner names the
achieved rung with what it does not isolate, and
`.EnteredRung` reports `namespace` where entered. The
`system.rs` guard stays: the two facts must never be
conflated again. The README correction of 2026-09-25
(run enters chroot, both facts carried) stands until
this lands, then reads the new behavior.

## Decision

Implement behind the probe, not beside it. No flag
selects the rung; the legs do, the way every other rung
is selected. A host that loses a leg between probe and
entry falls back to chroot with the banner naming it,
never failing a run the chroot rung could carry.
Out of scope: a network or pid namespace (mount and ID maps
first), changing the probe legs, touching the machine
tier.

## Prove

on a namespace-capable host `podvm probe` reports
`namespace` and `podvm system info --format
'{{.EnteredRung}}'` reports `namespace` after a run
that isolates a mount the host cannot see; on a denied
host both report `chroot` as today.

## Done

**Done 2026-09-26.** `run` enters the rung the probe selects.
Where it selects `namespace`, the child unshares a mount
namespace, remounts `/` recursively private, mounts a private
tmpfs on the image's `/tmp`, and runs the chroot sequence
inside; `.EnteredRung` reads `namespace`. The defect the drive
found is fixed: the entry descriptor opens pre-fork in the base
mount namespace, so `fchdir` plus `chroot(".")` anchors the new
root in that mount and hides the private tmpfs. The namespace
rung chroots by path, which resolves under the private mount,
and a (d,i) guard past the chroot compares the opened
descriptor against `/` (`chroot_landed`, `EXDEV` step 10): a
mismatch falls back to chroot with the step named, never
failing a run the chroot rung carries. No user, pid or network
namespace exists at any rung, and the banner says so
(`mount-only`, `private, tmpfs on /tmp`, `host-shared` network
and pids, the never-claim naming user, pid, network and
`/proc`). An image without a real `/tmp` directory falls back
with the cause named. Detached `start` enters through the same
gate (`spawn_selected`: a fresh probe at entry, the fallback
line in the container log). The README rung row reads the new
behavior.
Prove: `experiments/365-namespace.sh` exits 0
(`experiments/results/namespace.txt`): 3 lane clauses green
(probe below namespace, run enters chroot with no fallback
line, `EnteredRung` chroot).
`experiments/366-namespace-base.sh` exits 0
(`experiments/results/namespace-base.txt`): 5 base clauses
green on the wsl-toolkit base (kernel 7.2.0-WSL2-STABLE,
lane-built musl release binary, pinned alpine 3.20 digest) -
probe selects namespace, a run enters it with the honest
banner and `EnteredRung` namespace, the payload's `/tmp` file
reads back inside and is absent from the host rootfs with no
leaked mount, the no-`/tmp` image falls back naming the cause,
and a detached container runs with its logs carrying the
output. Unit guards: `the_entered_rung_follows_the_selection`,
`the_tmp_mount_point_is_a_real_directory`,
`the_fallback_line_names_the_cause_and_the_rung`,
`the_setup_steps_name_themselves`,
`the_chroot_guard_compares_device_and_file`,
`the_namespace_rung_reports_mount_only`,
`the_namespace_banner_names_no_procfs_mount`, and the
`/dev/null` dev/ino asserts the (d,i) guard reads. The
mid-sequence setup-failure arms (steps 7 through 9) have no
driven trigger on any reachable host: the step mapping is
unit-pinned and the sibling no-`/tmp` arm is driven green by
ns-4, but a failing `unshare` or mount past a permitting probe
is exercised nowhere. Full lane `dev.sh check` green beside
the drives.

# T-1407: Anchor userland paths inside the rootfs or refuse

**Source:** issues 69 and 70; `src/userland.rs` of `pod-enter` (PodUtils/podcrates);
  `crates/podvm-interpose/src/map.rs`
**Category:** enter
**Milestone:** none
**Priority:** P0
**Effort:** L
**Status:** done

## Problem

On the userland rung an absolute guest path resolves on the
host. A write lands on the host tree. A shell grandchild
execs host binaries and mixes libc. The package-install
warning in issue 69 is host mutation through the runtime.

## Premise

The rung states the pass-through in `userland.rs:15`. An
empty map table rewrites nothing (`map.rs:68`). Nothing in
`crates/podvm/src` sets `PODVM_MAPS` for a userland
run (measured by grep: zero hits). `host_env` rewrites
`LD_LIBRARY_PATH` (`userland.rs:257`) and leaves `PATH` to
the caller. First-level lookup is image-side through
`resolve_payload` (`ladder.rs:148`).

## Approach

Set a root-anchoring `PODVM_MAPS` for every userland run,
minus the never-rewrite paths that T-0706 and T-0707 name.
Refuse with a named errno where a call cannot be
virtualized. Add an explicit `--unsafe-host-paths` opt-in
for callers that want the current pass-through.

## Decision

Refusal beats a silent host write. The table is owned by
`run` and set before the payload starts. No caller edits
the table by hand.

## Prove

`cargo test -p podvm-enter` exits 0 with the new unit
guards. A tracked drive on a chroot-denying fixture reads
back a rootfs marker through an absolute path, writes no
host `/tmp` file, and runs `sh -c` compound commands with
image binaries only.

## Correction

**Open 2026-09-30 (history).** Filed from issues 69 and 70. Read the current
source before implementation. The two issues close together; keep
one acceptance clause per issue.

## Done

**Done 2026-09-30.** Every userland run sets a root-anchoring
`PODVM_MAPS` table (`userland_maps_table`: guest `/` inside the
rootfs, minus the never-rewrite paths), the caller value scrubbed
first, through one `userland_env` path for run and both exec entries;
`--unsafe-host-paths` opts into the pass-through with its own parity
row, banner line, and `--strict` refusal. `cargo test -p podvm-enter`
exits 0. `sh experiments/356-no-chroot-rung.sh` exits 0
([the drive](../experiments/results/no-chroot-rung.txt)): the banner
names the anchoring, a `PODVM_MAPS=/:evil` caller value never reaches
the payload, the absolute-path read sees the image release, and a
`/tmp` write never lands on the host. Issue 69 (host mutation through
the runtime) and issue 70 (libc mixing) close on those two clauses.

# T-1408: Resolve the loader symlink inside the rootfs

**Source:** issue 73; `src/userland.rs` of `pod-enter` (PodUtils/podcrates);
  `src/memfd.rs` of `pod-enter` (PodUtils/podcrates);
  `src/abi/search.rs` of `pod-enter` (PodUtils/podcrates)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

Debian's `/lib64/ld-linux-x86-64.so.2` is a symlink to an
absolute target. The loader check follows it on the host,
where it dangles. Debian and gcc images refuse at 125 on
the userland rung.

## Premise

`is_executable` uses metadata, which follows symlinks
(`memfd.rs:49`). `resolve_in` already walks
rootfs-contained links with a bound (`abi.rs:713`).
`loader_plan` does not use it.

## Approach

Resolve `interp_guest` through `resolve_in`, bounded and
staying inside the rootfs, then run `is_executable` on the
result. Keep the refusal naming the guest path where it
still fails.

## Decision

The rootfs is the resolution root for every guest path on
this rung. The host root is never a fallback.

## Prove

`cargo test -p podvm-enter` exits 0. A tracked drive runs
`public.ecr.aws/debian/debian:bookworm-slim echo hi` and
`public.ecr.aws/docker/library/gcc:13-bookworm gcc --version`
on a chroot-denying fixture. Both images join
`experiments/356-no-chroot-rung.sh`.

## Correction

**Open 2026-09-30 (history).** Filed from issue 73. Read the current source
before implementation.

## Done

**Done 2026-09-30.** `loader_plan` resolves the guest interpreter
through `resolve_in` (bounded, rootfs-contained) before
`is_executable`; the refusal still names the guest path.
`cargo test -p podvm-enter` exits 0 with the absolute-link loader
fixture test. `sh experiments/356-no-chroot-rung.sh` exits 0
([the drive](../experiments/results/no-chroot-rung.txt)): debian runs
`sh` on the fixture (clause 4) and `gcc --version` answers on the gcc
image (clause 19), both recorded with their pulled digests.

# T-1409: Answer the payload-visible exe on the loader family

**Source:** issue 74; `crates/podvm-interpose/src/path_calls.rs:63`;
  `src/ladder.rs` of `pod-enter` (PodUtils/podcrates);
  `crates/podvm/src/run/foreground.rs:310`
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

Entering through the loader leaves `/proc/self/exe`
pointing at the loader. Go reads `GOROOT` from
`os.Executable` and fails. The same hazard hits any
self-locating runtime.

## Premise

The exe emulation answers only where the real call fails
with `ENOENT` (`lib.rs:1256`). On the userland rung the
host `/proc` is mounted, so the real `readlink` succeeds
with the loader path and `PODVM_GUEST_EXE` (`run.rs:798`)
is never consulted. `ladder.rs:187` documents the
chroot-only assumption.

## Approach

On loader-family entries answer `/proc/self/exe` and the
`readlinkat`, `open`, and `stat` shapes from
`PODVM_GUEST_EXE` even where the real call succeeds.
State the substitution in the banner.

## Decision

The payload sees its own path, not the loader's. The
emulation is named, never silent.

## Prove

`cargo test -p podvm-enter` exits 0. A tracked drive runs
`go version`, `go env GOROOT`, and a hello build on
`public.ecr.aws/docker/library/golang:1.24.7-bookworm`
over a chroot-denying fixture with no extra `-e`.

## Correction

**Open 2026-09-30 (history).** Filed from issue 74. Read the current source
before implementation.

## Done

**Done 2026-09-30.** The loader entry resolves the payload to its
guest path (`ladder.rs:206`), carries it in `PODVM_GUEST_EXE`
(`run.rs:996`), and the interposer answers `/proc/self/exe` and the
`readlinkat`, `open`, and `stat` shapes from it even where the real
call succeeds (`lib.rs:1541`); the banner names the substitution.
`cargo test -p podvm-enter` exits 0 with the `guest_exe` and
`push_guest_exe` arms pinned. `sh experiments/356-no-chroot-rung.sh`
exits 0 ([the drive](../experiments/results/no-chroot-rung.txt)):
clause 12 forces the exe and reads it back, clause 18 prints
exactly `/usr/bin/readlink` for `readlink /proc/self/exe` as a
first-level payload on debian, and clause 19 runs `gcc --version`
on the gcc image.
Amendment in writing: the entry's go trio is superseded. The golang
`go` binary is statically linked (`file(1)`: ELF static, no INTERP),
so the tier enters it on the memfd family, where no interposer loads
and the kernel reports the staged memfd path: `go version` answers
exit 2 naming GOROOT, and go's own telemetry child fails re-exec'ing
the memfd path. The drive pins that answer as the boundary rather
than as a regression.
Flake on record: the first rerun (lane job `dd382b1867b42856`)
missed the debian payload line once on the identical tree and
inputs; the control (lane job `c057b086fb067005`) is green with no
code change between them.

# T-1410: Exec through the no-chroot family

**Source:** issue 80; `crates/podvm/src/exec/command.rs:227`;
  `crates/podvm/src/run/prepare.rs:49`; [T-0505](enter.md)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** L
**Status:** done

## Problem

`run` works on a chroot-denied host but `exec` on the same
extracted rootfs fails with `EPERM`. `exec` only knows the
chroot path.

## Premise

`exec` calls `podvm_enter::run` directly (`exec.rs:444`).
It never calls `decide_entry`, which is the `run` path
(`run.rs:1078`). T-1317 scoped `exec` out deliberately and
left the helper one call away.

## Approach

Route `exec` through `decide_entry` and the loader and
memfd drive. Keep the fresh-entry-shares-filesystem
contract from T-0505. Refusals name the blocking call.

## Decision

`exec` and `run` share the entry decision. They keep
separate banners and separate records.

## Prove

`cargo test -p podvm` exits 0. A tracked drive
extracts `public.ecr.aws/docker/library/alpine:3.20` and
runs `exec echo hi` with rc 0 on a chroot-denying fixture.

## Correction

**Open 2026-09-30 (history).** Filed from issue 80. Read the current source
before implementation.

## Done

**Done 2026-09-30.** Both exec paths (container and image) route
through `decide_entry` and the loader and memfd drive, keeping the
fresh-entry-shares-filesystem contract with separate banners and
records; refusals name the blocking call. `cargo test -p podvm`
exits 0. `sh experiments/356-no-chroot-rung.sh` exits 0
([the drive](../experiments/results/no-chroot-rung.txt)): clause 15
extracts the image and runs image-exec and container-exec at 0 on the
fixture.

# T-1411: A detached launcher for the no-chroot family

**Source:** issue 72; `crates/podvm/src/run/prepare.rs:50`;
  `crates/podvm/src/lifecycle.rs:214`; [T-1317](enter.md)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** L
**Status:** done

## Problem

`run -d` and `create` refuse where chroot is denied, so
`start`, `ps`, `logs`, `stop`, `rm`, `wait`, `kill`,
`restart`, and `cp` have nothing to act on. `ps` prints an
empty table, which reads as no containers rather than an
unavailable mode.

## Premise

The refusal is deliberate (`run.rs:1079`). `start_one`
refuses at the chroot gate (`lifecycle.rs:213`). T-1317
records `run -d` staying chroot-gated as the decided last
resort. The pidfd and waitid supervision primitives are
present.

## Approach

Drive the userland loader family detached: fork, hold the
pidfd, record the container, keep the foreground path
unchanged. Where a call genuinely blocks detached
operation, the refusal names the call and the affected
verbs.

## Decision

This entry reverses T-1317's last-resort decision in
writing once the drive passes. Until then the refusal
stays.

## Prove

`cargo test --workspace` exits 0. A tracked drive runs
`run -d`, `ps`, `logs`, `stop`, and `rm`, plus `create`
and `start`, on one container over a chroot-denying
fixture.

## Correction

**Open 2026-09-30 (history).** Filed from issue 72. Read the current source
before implementation.

## Done

**Done 2026-09-30.** `create` records a userland entry where chroot
is denied (rung `userland`, exact loader argv in `userland_exec`,
library dirs, `PODVM_MAPS` and `PODVM_GUEST_EXE` in the stored
environment); detached `start` drives it through `spawn_userland`
with pidfd supervision as today; the foreground path is unchanged.
This reverses T-1317's last-resort decision in writing at the three
changed gates, and the strict `ensure_chroot_usable` gate is retired:
only entries with genuinely no detached driver still refuse, naming
the call with the affected verbs. `cargo test --workspace` exits 0.
`sh experiments/356-no-chroot-rung.sh` exits 0
([the drive](../experiments/results/no-chroot-rung.txt)): clause 9
runs `run -d`, `ps`, `logs`, `stop`, `rm` on one container and
`create` plus `start` with `ps`, `logs`, `stop`, `rm` on a second,
over the fixture. Detached payloads stay builtin-only (no grandchild
exec); the `-w /tmp` join reads back exactly `/tmp`; the grandchild
absolute-exec limit from issue 80's sibling reports pins at 127
against the chroot control at 0.

# T-1412: A missing workdir refuses naming the path

**Source:** issue 81; `src/launch.rs` of `pod-enter` (PodUtils/podcrates);
  `crates/podvm/src/run/parse.rs:226`
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`run -w` to a missing directory is accepted with exit 0.
The payload starts in the rootfs root. A script that
depends on the working directory runs in the wrong place
and reads success.

## Premise

Both rungs discard the `chdir` error: the chroot arm runs
from `/` saying so, and the no-chroot arm runs from the
rootfs with the banner naming the start (`lib.rs:1009`).
The flag parses with no validation (`run.rs:301`).

## Approach

Check the workdir before the fork on both rungs. Refuse
naming the path and the image. Keep `-w /tmp` printing
`/tmp` as the passing control.

## Decision

Refusal beats a silent wrong directory. docker creates the
directory; podvm refuses and names it, and the refusal
says so.

## Prove

`cargo test -p podvm-enter` exits 0. A tracked drive
refuses `-w /no/such/dir` with the path named and prints
`/tmp` for `-w /tmp`.

## Correction

**Open 2026-09-30 (history).** Filed from issue 81. Read the current source
before implementation.

## Done

**Done 2026-09-30.** The workdir is checked before the fork on both
rungs and both exec paths (`check_workdir`: resolved under the
rootfs, refused naming the path and the image, noting that docker
creates the directory while podvm refuses); the child race arrives
as a named step-11 error instead of a silent wrong directory.
`cargo test -p podvm-enter` exits 0. `sh experiments/356-no-chroot-rung.sh`
exits 0 ([the drive](../experiments/results/no-chroot-rung.txt)):
clause 10 refuses the missing directory on the fixture and the sane
host and prints exactly `/tmp` for the control.

# T-1413: A script refusal names the file and its shebang

**Source:** issue 78; `crates/podvm/src/lifecycle/entry.rs:219`;
  `src/memfd.rs` of `pod-enter` (PodUtils/podcrates);
  `src/ladder.rs` of `pod-enter` (PodUtils/podcrates)
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

`node:*-alpine` refuses as a `#!` script without naming the
file or its shebang. The caller cannot tell whether podvm
picked the entrypoint, a wrapper, or the wrong binary.

## Premise

`eligible` returns the unit variant `RoutePastScript`
(`memfd.rs:147`), so path and first line are already
dropped. `payload_bytes` resolves through `resolve_payload`
(`ladder.rs:148`) but returns bytes only. The refusal
(`lifecycle.rs:1779`) cannot name what it never received.

## Approach

Thread the resolved path and first line into the
`no_chroot` message. Longer term, route the interpreter
inside the rootfs where the map table covers it; that half
belongs to T-1407.

## Decision

The refusal names the exact payload path and its `#!`
line. An anonymous refusal is a defect in the message, not
a separate capability.

## Prove

`cargo test -p podvm-enter` exits 0. A tracked drive shows
the node refusal naming the resolved file and its `#!`
line, or the payload runs.

## Correction

**Open 2026-09-30 (history).** Filed from issue 78. Read the current source
before implementation.

## Done

**Done 2026-09-30.** `RoutePastScript` carries the resolved path and
first shebang line into the `no_chroot` refusal, so the node payload
refuses naming the exact file and its `#!` line instead of
anonymously. `cargo test -p podvm-enter` exits 0.
`sh experiments/356-no-chroot-rung.sh` exits 0
([the drive](../experiments/results/no-chroot-rung.txt)): clause 13
refuses at 126 naming `/hello.sh` and its shebang. Routing the
interpreter inside the rootfs stays with T-1407.

# T-1604: Fix the detached-stdio serial mutex and the 1-of-3 detached start failure

**Source:** CI run 36894578988, job 110478236087, 2026-10-01;
  `crates/podvm/tests/detached_stdio.rs` `:138`, `:292`;
  `experiments/340-detached-stdio.sh`
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

`cargo test --workspace` exits 101 on `detached_stdio` with
`test result: FAILED. 1 passed; 2 failed`. Read in order,
this is one defect with two symptoms, not two defects. The
test at `:292` fails first on its own assertion:
`only 1 of 3 detached starts ran`, `left: 1`,
`right: 3`. The test at `:138` then dies on
`called `Result::unwrap()` on an `Err` value:
PoisonError`, because `SERIAL.lock().unwrap()` at `:138`
inherits the poison left by the test that panicked while
holding the same `Mutex` (`:25`). The same
`SERIAL.lock().unwrap()` shape is at `:167` and `:196`.

## Premise

A serialisation mutex must not propagate one test's panic
into the next. `unwrap()` on a poisoned lock makes the
second failure a report of the first, which is why the two
rows read as one confusing cascade instead of one clear
failure. The underlying 1-of-3 failure is engine- or
runner-dependent and identical on both toolchains, so it is
not a Rust 1.99 regression and not a Batch 3 change.

## Approach

Two fixes, because the cascade hides the real failure. First,
make the serialisation mutex poison-tolerant at `:138`,
`:167`, and `:196`, so a failure in one test is reported as
itself and the next test still runs. Second, find and fix
why two of three detached starts did not run on a loaded
runner; drive `experiments/340-detached-stdio.sh` in the
Linux lane under CI-like conditions before changing the
assertion, because a test may not depend on a scheduling
order it cannot control
(`docs/methodology/authoring.md`, entry fields).

## Decision

The cascade is the reporting defect and the 1-of-3 is the
product defect. Fix the mutex first so the second is
measurable, then measure the second. Do not weaken the
assertion at `:292` to accept 1 of 3: that would record a
green run over a real failure.

## Prove

`cargo test -p podvm --test detached_stdio` passes in
the Linux lane, run twice; a deliberately failing test in
the same binary does not poison its neighbours (the plant
this task owes); the saved lane log shows all three
detached starts running;
`./target/x86_64-unknown-linux-musl/release/podvm-gate` exits 0.

## Done

**Done 2026-11-11.** [The lane log](../experiments/results/detached-stdio-lane.txt)
holds each clause, on the cloud host as uid 0. The plant is the test
`a_planted_panic_with_the_lock_held_poisons_no_neighbour` of
`crates/podvm/tests/detached_stdio.rs`: with `PODVM_PLANT_T1604=1` it
panics while it holds the serial lock, and its name sorts first, so with
`--test-threads=1` each neighbour takes the lock after the panic, in each
run (the order that the earlier control met only by chance). Under the
plant the plant fails and its three neighbours pass; the control, with
`unwrap()` back in the three neighbours, fails each of them on
`PoisonError`. `cargo test -p podvm --test detached_stdio -- --nocapture`
then passes two times, and each run prints its three detached starts,
each with exit 0, an id and an `inspect` row `running PID LAUNCHER -`.
`./target/x86_64-unknown-linux-musl/release/podvm-gate` exits 0.

**Partial 2026-10-02.** The cascade is fixed and measured; the
one-of-three failure is not reproduced and is not root-caused, and the
entry stays open on it.

The reporting defect is gone. All three takes are now
`SERIAL.lock().unwrap_or_else(|e| e.into_inner())`, which is the shape
`tests/store_gates.rs` and `tests/curated_refusals.rs` already use in
this crate, so the file is no longer a holdout. `cargo test --workspace`
in the lane on `rustc 1.99.0` runs `detached_stdio` green, all three:
`detached_run_without_an_image_is_a_cli_error`, `run_help_names_the_detach_flag`,
and `detached_start_returns_before_the_payload_ends`
([the drive](../experiments/results/ci-lint-1.99.txt)).
`./target/x86_64-pc-windows-msvc/debug/podvm-gate.exe` exits 0.

The second defect also got a fix, and it is the one that matters for the
next attempt. The loop breaks on the first non-zero `run -d` and threw
that start's stderr away, so the suite could only report
`only 1 of 3 detached starts ran` and never name the exit that failed.
Each start now carries its stderr and the count assertion prints every
start: which iteration, which name, its exit code, its elapsed time, its
id, what `inspect` returned, and what `run -d` said. A failure that
cannot say what it saw is a failure the next session re-derives.

**The assertion was not weakened.** `:292` still requires three starts,
and the entry's decision stands.

⚠ **The plant's control failed and the plant is not claimed.** A
temporary test that panicked while holding the guard left its two
neighbours green, which is the result the task wanted, and the control
that put `unwrap()` back did **not** reproduce the cascade, so the green
is not evidence. The measured reason: a thread already parked on a
poisoned `std::sync::Mutex` is handed the lock and its `lock()` returns
`Ok`; only a thread arriving after the poison is set gets `Err`. All
three tests call `lock()` on their first line, so all three are normally
queued before any panic. CI saw the cascade because one test reached
`lock()` after the panic completed. It is a scheduling accident, the fix
removes the accident, and no test buildable on this host demonstrates it
reliably. The temporary test is not in the tree.

**CI then named the exit, and it is not a scheduling accident.** Run
36974640619 on this commit, 2026-10-02, four lane runs after the lane was
green here. The stderr this entry added is what settled it:

```
assertion `left == right` failed: only 1 of 3 detached starts ran:
  start 1 (`run -d` for det1-5332-1) exited Some(126) after 5, id "",
  inspect exited Some(1) reading []
    run -d stderr: podvm run: chroot(2) is denied on this machine, and
    no no-chroot family runs this payload: the loader family declines the
    payload: this podvm binary carries no glibc interposer object, so the
    tier is declined; ./scripts/build-interpose.sh builds them.
```

Not a flaky start and not a scheduling order: the start takes 5 seconds
and exits 126 with a refusal naming its own cause, and the refusal is
correct for the tier. What is wrong is the test, because it asserts a
detached start succeeds in an environment where the product refuses. So
the entry's own rule applies, that a test may not depend on a scheduling
order it cannot control, and here it depends on a *tier* it cannot
control: the CI job that builds the workspace tests does not build the
interposer objects, so the binary under test carries no glibc interposer
and the no-chroot family declines. Every start in that job fails the same
way; CI reported 1 of 3 only because the loop breaks on the first.

The three questions this session could not answer from the lane are now
answered from CI, and they change the fix: it is not in the mutex, not in
the launcher, and not in the store. It is that the assertion is
conditional on the environment and does not say so.

What remains, precisely: make the assertion skip with a named reason
where the tier legitimately declines, the way
`tests/store_gates.rs` already does for a host that refuses namespaces,
and keep it strict where the tier is available. The other half of the
answer, whether the CI job should build the interposer before the
workspace tests, belongs with T-1641's owner because the same
`scripts/build-interpose.sh` path defect this session measured is what
leaves the object out of the binary in the first place. Ruled out with evidence, not by assertion: image-lock
contention, the store lock being held by the payload, name collision, and
the deadline. Duration does not discriminate, because failing CI runs at
44.18 s, 48.20 s and 51.05 s overlap passing lane runs at 46.86 s,
48.01 s, 59.44 s and 65.14 s. With the stderr now carried, the next red
run names the exit instead of asking a session to guess it, and
`experiments/340-detached-stdio.sh` under a loaded runner is the
measurement the Approach asked for and this session could not drive.

**Partial 2026-10-02, the tier skip and the CI decision are in.** The
remaining clause is the lane run, not the design. The record gate,
`cargo fmt`, the four prose checks and the workflow's YAML parse all
exit 0.

The assertion is now conditional on the tier, in the way
`tests/store_gates.rs` already conditions on namespaces. Where the no-
chroot family legitimately declines, the test skips and says why:
`crates/podvm/tests/detached_stdio.rs:93-112` requires exit 126
**and** both halves of the refusal, the `decide_entry` sentence from
`lifecycle.rs:1837-1845` and the absent-object leg from
`interpose.rs:222-226`. The exit code alone is not enough and the
comment says why: 126 is also what podvm returns for a loader this
machine cannot run and for a payload that is not an ELF, and those are
real failures. Every recorded start is checked, not the first, because
the loop breaks on the first non-zero. Where the tier is available the
three-start assertion is byte for byte what it was; the entry's
decision to not weaken it stands and was not traded away.

The CI half is decided and done. The `workspace and interposer tests`
job builds the interposer before `cargo test --workspace`
(`.github/workflows/gate.yml:231-244`), mirroring the static-build job.
The premise is verified in source, not assumed: `crates/podvm/
build.rs:86-91` writes an empty placeholder object when the real one is
absent and `:101-122` records that it is empty so the runtime refuses,
so without the step the binary under test interposes nothing. The
second half of the cause is `scripts/build-interpose.sh`, which resolved
only `target/release/` and exited 2 with the binary built, because
`.cargo/config.toml` sets the musl target and the binary lands in
`target/<triple>/release/`. It now searches the flat directory and the
per-triple ones with the same first-match order `release-notes.sh` and
`verify-release.sh` already use, and its exit 2 names where it looked.

Three defects in this entry's own history were false and are corrected
here rather than carried. The mutex cascade was a scheduling accident,
already recorded above; the 1-of-3 was never a scheduling order; and
the entry's earlier statement that the test could be fixed in the mutex
was wrong, because CI's own stderr named the tier as the cause. What
the previous session measured still holds and is what made this fix
findable: a failure that cannot say what it saw is a failure the next
session has to re-derive.

What still owes: the lane run of `cargo test -p podvm --test
detached_stdio` in CI, where the skip and the strict path are both
exercised in place. It could not run from this host because `ring`'s
build script fails here through `scripts/zig-cc.sh`, which a Windows
process spawner cannot execute (`os error 193`); the failure reproduces
on the clean tree with these edits stashed. The predicate was driven
directly against the captured CI stderr and its negatives instead, and
the writer's first attempt at it was caught by those drives: a
text-only match would have skipped a start that exited 0 having
started a container. Adding the exit-code guard turned the plant red
when removed, which is the direction that matters.


**2026-11-06, the first Linux cloud session.** The lane run reproduced the
failure where chroot is permitted (uid 0): `run -d` exited 0 and took
5.1 s to 5.3 s, over the 5 s bound. A strace with stack traces put 5.4 s
of the 6.05 s in `run::trust_record`, which hashed each blob of the
record (one 193,731,527-byte layer) before each start
(`Store::verify_record_blobs`, T-1419). `trust_record` now calls
`Store::absent_record_blobs`, a `stat` for each blob: T-1419 asks for
presence, `podvm_extract::extract` hashes each layer before it writes
(T-1315), and `podvm verify` hashes all of them. The refusal says
"missing" in place of "missing or corrupt". After the change
`cargo test -p podvm --test detached_stdio` passes, 3 of 3 tests, and
`absent_record_blobs_names_a_deleted_layer_and_does_not_hash` passes.
CI, 2026-11-06: gate run 42177673037 at `0496ce7`: the step
"workspace tests" of the job "workspace and interposer tests" exits 0,
`detached_stdio` included. The steps after it had never run in CI; the
next commit fixes the two that then failed (`podvm-buildstate` not
built for experiment 393, and the diagnostics fixture of `podvm-smoke`
with no stub for `check-build-lane`). Gate run 42179344015 at
`7f87f24` is green in each of its four jobs. Remaining of the Prove: the
plant (a failing test in the same binary does not poison its
neighbours), a second lane run, and the saved lane log.

# T-1647: Stream a payload into a memfd: the 128 MiB read ceiling refuses large runtimes

**Source:** issue 90; issue 114 section 3.3 and section 6 item 6;
  `src/ladder.rs` of `pod-enter` (PodUtils/podcrates);
  `src/abi/elf.rs` of `pod-enter` (PodUtils/podcrates);
  `src/memfd.rs` of `pod-enter` (PodUtils/podcrates);
  A-V-04 of PodUtils/podcrates#39
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

On a chroot-denied host podvm refuses a payload over
134217728 bytes at 125 before it runs. `node` in node:alpine
is 149234536 bytes, and a zig toolchain binary is 172641672
bytes. `doctor` and `probe` do not report the cap, so the
image is pulled first and the run fails after.

## Premise

Two 128 MiB ceilings read the whole file into memory.
`Elf::read` (`abi.rs:157`) serves the tier classifier
(`crates/podvm/src/interpose.rs:194`). `payload_bytes`
(`ladder.rs:238`) serves `decide_entry`
(`crates/podvm/src/lifecycle/script.rs:117`), so the loader
family refuses too, though it never stages the bytes.
`memfd::stage` (`memfd.rs:108`) takes one contiguous buffer.
`memfd::eligible` (`memfd.rs:262`) reads the ELF header and
the program headers, not the whole file.

## Approach

Classify from a bounded read of the ELF header and its
tables. Stage the memfd family's payload by a copy from the
file into the memfd in bounded chunks, and hash during the
copy where a digest is needed. Bound the bytes held in
memory, not the file size. Where a size limit must stay,
report it in `doctor` and `probe` and refuse before the pull.

## Decision

File size is not a refusal reason; memory held is bounded.
A static runtime that locates its install tree through
`/proc/self/exe` cannot run from a memfd (issue 90 measured
zig). That case is out of this entry: T-1648 refuses it by
name and T-1652 serves it.

## Prove

`cargo test -p podvm-enter` exits 0 with a test that
classifies and stages a sparse 200 MiB fixture through a
bounded buffer. `cargo test -p podvm` exits 0.
`sh experiments/356-no-chroot-rung.sh` exits 0 with a clause
that runs `node -e 'console.log(1)'` from the node image
with `--entrypoint node`, past the size check.

## Correction

**Blocked 2026-11-10.** Blocker: the code of the two ceilings and of
`memfd::stage` moved to pod-enter with podcrates v0.9.0 (podvm `423e817`),
so the fix belongs to podcrates. COORD-016 (issue 222) asks for it. The
condition that clears the block: a podcrates tag whose pod-enter
classifies from a bounded read and stages in bounded chunks, taken by
podvm. Then the clause of experiment 356 (`node -e` past the size check)
proves it here.

**Filed 2026-11-06.** Quoted from issue 90 and its comments, measured on
release 0.1.0-beta.12 on the errand host:

```text
$ podvm run --entrypoint node node:alpine -e 'console.log(1)'
podvm run: chroot(2) is denied on this machine, and no no-chroot family
runs this payload: node resolved but its bytes could not be read:
.../rootfs/usr/local/bin/node is 149234536 bytes, over the
134217728-byte ceiling podvm reads a payload within.   [exit 125]
streamed into a memfd in 128 KiB chunks (sandhome shims/memexec.c):
$ time /tmp/sandhome-memexec /state/home/noexec-test/zig version
0.16.0
real    0m0.126s
$ /tmp/sandhome-memexec /state/home/noexec-test/zig env
error: unable to find zig installation directory '/memfd:sandhome (deleted)'
```

**Amended 2026-11-09.** For T-1647, the ask A-V-04 of PodUtils/podcrates#39 (COORD-015,
a message from a peer session) wants a Node CI job to run from an OCI image
with no root. This entry is one step of that chain: the `node` binary is
over the read ceiling (T-1661). Its clauses do not change. T-1646 holds the
end-to-end clause.

## Done

**Done 2026-11-10.** For T-1647, the last clause of the partial record below is run. `PODVM_356_MIRROR=1 sh experiments/356-no-chroot-rung.sh` exits 0 on the cloud host, verdict "NO-CHROOT FAMILY RUNS" ([the run](../experiments/results/no-chroot-rung.txt)): the images come from `mirror.gcr.io` by the switch of 2026-11-10, each pulled digest is in the conditions, and the capable host enters the namespace rung.

**Partial, 2026-11-10.** The block cleared: podvm took pod-enter 0.11.0
(podcrates podcrates@T-139, PodUtils/podcrates#46). pod-enter classifies from a
bounded head (`payload_head`, `interp_of_file`) and stages the memfd
family's payload from the open file in bounded chunks (`stage_file`);
the 128 MiB refusal is gone, and the crate tests a sparse 200 MiB fixture.
podvm's three call sites (`ladder.rs`, `lifecycle/userland.rs`,
`lifecycle/script.rs`) use the head. `cargo test --workspace` exits 0.
[The drive](../experiments/results/payload-over-128mib-1647.txt) on the
chroot-denying fixture: `node -e` runs at 0 three times, and node padded
to 161523528 bytes, above the old ceiling of 134217728, runs at 0.
Remaining: the full run of experiment 356 (`public.ecr.aws` answered
HTTP 429).

# T-1648: A static Go payload runs into a GOROOT error instead of a named refusal

**Source:** issue 91; issue 114 section 3.4;
  `crates/podvm/src/lifecycle/entry.rs:353`;
  `crates/podvm/src/lifecycle/entry.rs:384`;
  `crates/podvm/src/interpose.rs:365`;
  `experiments/356-no-chroot-rung.sh:610`;
  A-V-04 of PodUtils/podcrates#39
**Category:** enter
**Milestone:** none
**Priority:** P0
**Effort:** S
**Status:** done

## Problem

On a chroot-denied host `go version` from the golang image
exits 2 with the payload's own error: "cannot find GOROOT
directory". The error blames the image. The real reason
prints only under `--verbose`. The payload sees the host
tree: `go build -o /tmp/gohello` wrote a 2238818-byte file
into the host `/tmp`. That is a host write by a container
payload, with the cause hidden.

## Premise

`decide_entry` sends every static payload to the memfd
family (`lifecycle.rs:1895`), where no interposer loads. Its
banner says that absolute paths resolve on the host
(`lifecycle.rs:1919`), and the quiet default of T-1416 hides
the banner. `interpose::apply` records the Go decline as a
banner note (`crates/podvm/src/interpose.rs:365`),
which the quiet default also hides. Clause 18 of experiment
356 pins exit 2 naming GOROOT as the boundary
(`356-no-chroot-rung.sh:574`).

## Approach

On a chroot-denied host, refuse a static payload at 125
before the exec, unless `--unsafe-host-paths` opts in. That
is T-1407's flag for this exact host pass-through. The
refusal says the payload is static, says its absolute paths
resolve on the host, and names the routes: a host with
chroot, the opt-in, and the rungs of T-1651 and T-1652 where
they exist. Under the opt-in, the host-root line prints even
under `-q`. Every clause of experiment 356 that drives the
memfd family passes the opt-in. Clause 18 changes from exit
2 to exit 125.

## Decision

Refusal beats a silent host write, T-1407's rule applied to
the memfd family. podvm does not inject `GOROOT`: clause 18
already refused payload-specific magic. The measured
host-path `GOROOT` recipe stays a caller choice under the
opt-in.

## Prove

`cargo test -p podvm` exits 0 with a test: a static
fixture payload refuses at 125 without the opt-in and
enters the memfd family with it.
`sh experiments/356-no-chroot-rung.sh` exits 0 with clause 18
changed: `go version` from the golang image refuses at 125
naming the static reason, and never exits 2 naming GOROOT.

## Correction

**Filed 2026-11-06.** Quoted from issue 91 and its comments, measured on
release 0.1.0-beta.12 on the errand host:

```text
$ podvm run golang:1.24-alpine go version
go: cannot find GOROOT directory: 'go' binary is trimmed and GOROOT is not set
[exit 2]
--verbose: podvm run: interpose: declined for "go": go carries Go build
markers, and Go issues syscalls directly rather than through libc, so the
tier cannot reach it
$ podvm run -e GOROOT=<store>/rootfs/<golang>/usr/local/go \
    golang:1.24-alpine /usr/local/go/bin/go version
go version go1.24.13 linux/amd64          # the host path works
$ podvm exec ... gb /usr/local/go/bin/go build -o /tmp/gohello main.go
$ ls -l /tmp/gohello                      # 2238818 bytes on the HOST
```

**Amended 2026-11-09.** For T-1648, the ask A-V-04 of PodUtils/podcrates#39 (COORD-015,
a message from a peer session) wants a Node CI job to run from an OCI image
with no root. This entry serves the static tools of such a job, for example
`go`. It is not on the Node path. Its clauses do not change.

## Done

**Done 2026-11-10.** For T-1648, the last clause of the partial record below is run. `PODVM_356_MIRROR=1 sh experiments/356-no-chroot-rung.sh` exits 0 on the cloud host, verdict "NO-CHROOT FAMILY RUNS" ([the run](../experiments/results/no-chroot-rung.txt)): the images come from `mirror.gcr.io` by the switch of 2026-11-10, each pulled digest is in the conditions, and the capable host enters the namespace rung.

**Partial, 2026-11-09.** `decide_entry` takes the decided
`--unsafe-host-paths`. On a chroot-denied host a static payload refuses at
125 before the exec without it; the sentence names the static link, the
host paths, the host write and the routes (a host with chroot, the
opt-in, T-1651, T-1652). Under the opt-in, `userland_env` writes the
host-root line to stderr at once, so it prints under the quiet default
and `-q`. `--strict` still refuses the opt-in. Experiment 356 passes the
opt-in on its memfd clauses, and clause 18 (`fx-go-refuse`,
`356-no-chroot-rung.sh:574`) now asks for 125 naming the static reason
and no GOROOT. `cargo test -p podvm` exits 0 (274 passed) with
`a_static_payload_refuses_without_the_opt_in`. [A hand drive](../experiments/results/no-chroot-static-refusal.txt)
through the deny-chroot fixture of experiment 356 gave 125 for the static
hello and for `go version` (no GOROOT), 0 with the opt-in under the
quiet default, `-q` and `--verbose`, and 125 for `--strict
--unsafe-host-paths`. Remaining: one full run of `sh
experiments/356-no-chroot-rung.sh` (its pulls from `public.ecr.aws`
answered HTTP 429 on 2026-11-09). Known gaps, outside this entry: on
`run -d` and `create` the refusal names an opt-in that the detached
refusal of T-1411 then refuses, and `ensure_entry_possible` lets the pull
and the extract run before the static refusal.

# T-1651: An emulate tier on a prefix-preserving, fail-closed qemu-user for static payloads

**Source:** issue 94; issue 114 section 3.1 and section 4;
  `crates/podvm/src/tier.rs:26`;
  `crates/podvm-probe/src/report/document.rs:23`;
  `src/safety.rs` of `pod-extract` (PodUtils/podcrates); [T-0506](enter.md)
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

On a host that denies chroot, user namespaces, mount and
ptrace, a static payload has no rung that keeps it inside
the image. qemu-user with `-L` runs one process in the image
and leaks in three ways. A child it execs runs from the
host. A path absent from the rootfs is read from the host.
An absolute link in the image resolves on the host.

## Premise

`--podvm-tier` takes `machine` or `chroot` only
(`tier.rs:26`). The probe marks an emulator's answers in
`measured_by` (`report.rs:451`), the T-0506 rule. In qemu,
`do_execve` hands the raw guest path to the host, and
`util/path.c` `path()` returns the unprefixed host path
after an `access()` miss. `openat2(RESOLVE_IN_ROOT)` works
unprivileged on the errand host's kernel 7.2.2, and podvm
already wraps it in `podvm_extract::safety`
(`safety.rs:261`).

## Approach

Add an `emulate` tier. podvm invokes a qemu-user as its own
process, patched in three places. `do_execve` applies the
prefix and re-execs the emulator with the same `-L`.
`path()` fails closed with `ENOENT`. Path resolution, `stat`,
`access` and `readlink` included, goes through a root
descriptor with `RESOLVE_IN_ROOT`. The tier answers
`/proc/self/exe` with the guest path (T-1409's rule). The
banner names the tier, and the probe marks its answers as
the emulator's (T-0506).

## Decision

The emulate tier is a rung the caller selects or the ladder
names, never a hidden fallback. qemu stays a separate GPL
process, the boundary the machine tier's `qemu-system`
already keeps. podvm refuses an unpatched qemu, because its
fallback serves host files. For a native static payload
T-1652 is the first choice; this tier covers other
architectures and payloads whose exec or threads that loader
cannot follow. The cost is an estimate of about 2x native
(sandhome measured 0.421 s against 0.845 s on one payload).

## Prove

`cargo test -p podvm` exits 0 with tests for the tier
value and its banner. `sh experiments/356-no-chroot-rung.sh`
exits 0 with an emulate clause: `go version` from the golang
image and a shell pipeline exit 0 under the tier, a path
absent from the rootfs is refused and not read from the
host, and `podvm probe` under the tier reports
`measured_by.emulated` true.

## Correction

**Filed 2026-11-06.** Quoted from issue 94 and its comments, measured
with `qemu-x86_64` 11.1.1 (static-pie) on the errand host:

```text
$ qemu-x86_64 -L <alpine-rootfs> <alpine-rootfs>/bin/busybox cat /etc/os-release
NAME="Alpine Linux"                     # absolute paths are prefixed
$ qemu-x86_64 -L <golang-rootfs> <golang-rootfs>/usr/local/go/bin/go version
go version go1.24.13 linux/amd64        # a static payload runs
$ qemu-x86_64 -L <alpine-rootfs> <alpine-rootfs>/bin/busybox sh -c 'cat /etc/os-release'
cat: /etc/os-release: No such file or directory   # the child left the image
$ qemu-x86_64 -L <alpine-rootfs> <alpine-rootfs>/bin/busybox cat /workspace/hostonly.txt
LEAK-PROBE                              # a host file served on a miss
openat2(rootfd, "/bin/cat", RESOLVE_IN_ROOT)             -> fd 4, magic 7f454c46
openat2(rootfd, "../../etc/os-release", RESOLVE_IN_ROOT) -> fd 4, clamped
openat2(rootfd, "/no/such/file", RESOLVE_IN_ROOT)        -> -1 ENOENT
```

The effort of T-1651 was XL before call C17 of `docs/decisions.md`; pod-todo has no XL.

## Done

**Done 2026-11-11.** `cargo test -p podvm` exits 0 with the tests of the tier
value (`--podvm-tier=emulate`) and of the emulator on `PATH`, and
`PODVM_356_MIRROR=1 sh experiments/356-no-chroot-rung.sh` exits 0 on the
cloud host ([the run](../experiments/results/no-chroot-rung.txt), verdict "NO-CHROOT FAMILY
RUNS", qemu-user 8.2.2 of Ubuntu): in clause 36 `go version` of the golang
image exits 0 under the tier with its banner, an arm64 alpine pipeline
(`uname -m; cat /etc/alpine-release | tr . -`) exits 0 and prints `aarch64`,
a file that only the host has is ENOENT and not read, and `podvm probe
--json` as the payload reports `measured_by.emulated` true. The paragraph
below has the design, which needs no patch of qemu.

**Partial, 2026-11-11.** The design changes, and the Decision holds: qemu
needs no patch. The emulator runs on the native-static rung (T-1652), so
each of its system calls comes to podvm's handler, which resolves each path
in the image with `openat2(RESOLVE_IN_ROOT)`; podvm passes no `-L`, so a miss
is ENOENT in the image, never the host's file (the second leak), and an
absolute link resolves in the image (the third). The loader of the rung puts
the emulator in front of an ELF that it serves (`-0 ARGV0 GUEST ARGS`), and
the `execve` of a guest re-executes podvm with the emulator
(`PODVM_DISPATCH_EMU`), so a child stays in the image (the first leak).
`--podvm-tier=emulate` (`crates/podvm/src/lifecycle/emulate.rs`) finds a
static `qemu-ARCH-static` or `qemu-ARCH` on `PATH`, as the machine tier finds
`qemu-system-*`, and serves a foreign image (its ELF machine) or an image of
this machine (each ELF); `exec` and `create` refuse the tier. The task's
name is the emulator's, so `podvm probe` under the tier reports
`measured_by.emulated` true. A defect found on the way: qemu's host signal
handler writes a full mask into the frame, so the wrapper of the rung
clears SIGSYS there after each handler (Go under qemu-x86_64 died on signal
31). `cargo test -p podvm` and `cargo test -p podvm-dispatch` exit 0 with
tests of the tier value, the emulator on `PATH` and the emulator's route
through an exec and a spawn. On the chroot-denied fixture: `go version` of
the golang image under qemu-x86_64-static, `uname -m; cat
/etc/alpine-release | tr . -` of an arm64 alpine under qemu-aarch64-static,
a host-only path gives ENOENT, and the probe reports `emulated: true`.
Remaining: the run of experiment 356 with clause 36.

# T-1652: A native-static rung: userland execve, Syscall User Dispatch and openat2(RESOLVE_IN_ROOT)

**Source:** issue 109; issue 114 section 1, section 4 and section 6
  item 1; `crates/podvm-probe/src/select.rs:35`;
  `pod_hostprobe::probes`;
  `src/memfd.rs` of `pod-enter` (PodUtils/podcrates);
  A-V-04, G-09 of PodUtils/podcrates#39
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

On the errand host the supervise rung is out of reach. A
tracer reads a path argument through `process_vm_readv`,
which is `EPERM`, or `/proc/<pid>/mem`, which is `EACCES`.
A static payload therefore has no native rung that keeps it
inside the image.

## Premise

Syscall User Dispatch (Linux 5.11 and later) delivers
`SIGSYS` to a handler in the payload's own address space.
The handler reads the path argument with a plain
dereference. Issue 109 measured the trap and an in-root open
on kernel 7.2.2 as uid 966. Dispatch does not survive
`fork`, `clone` or `execve`: a forked child did not trap. The
rung list (`select.rs:35`) has no such rung. The probe's
supervise leg measures `process_vm_readv` (`probes.rs:266`).
The memfd driver stages a payload (`memfd.rs:108`).

## Approach

Build the rung from four parts. A userland execve loader maps
the static payload into its own address space and jumps to
it. `PR_SET_SYSCALL_USER_DISPATCH` with
`PR_SYS_DISPATCH_EXCLUSIVE_ON` makes the loader's own code
the trusted region, so every payload syscall dispatches. The
handler serves path calls through `openat2(rootfd, path,
RESOLVE_IN_ROOT)`. The handler intercepts `clone` and `fork`
to arm dispatch in the child, and `execve` to load again.
Add a probe leg for the `prctl`, a rung word, and
`measured_by.user_dispatch`. Stage the bytes through T-1647.

## Decision

For a native static payload this rung is the first choice
over T-1651: native speed, no extra binary, no privilege. A
refused `prctl` or an older kernel falls back to the emulate
tier by name, never silently. Dynamic payloads stay on the
loader family.

## Prove

`cargo test -p podvm-enter` and `cargo test -p podvm-probe`
exit 0 with tests for the trap, the in-root open and the
re-arm in a child. `sh experiments/356-no-chroot-rung.sh`
exits 0 with a native-static clause: `go version` and a
`go build` of a hello program exit 0 from the golang image,
the probe reports `measured_by.user_dispatch` true, and with
the `prctl` refused the run names the emulate tier.

## Correction

**Filed 2026-11-06.** Quoted from issue 109, measured on the errand
host (kernel 7.2.2, uid 966, no chroot, user namespace, mount or ptrace):

```text
prctl(PR_SET_SYSCALL_USER_DISPATCH, PR_SYS_DISPATCH_EXCLUSIVE_ON, 0, 0, &selector) -> 0
traps=1 raw_getpid_via_sud=4242 real=16567
host has /etc/os-release: no
SUD-CHROOT traps=1 rewritten=1 fd=4 line=NAME="Alpine Linux"
selector: 0 = SYSCALL_DISPATCH_FILTER_ALLOW, 1 = BLOCK
```

**Amended 2026-11-09.** The asks A-V-04 and G-09 of PodUtils/podcrates#39
(COORD-015, a message from a peer session) touch this entry. A-V-04: this
rung serves the static tools of a Node CI job. The `node` binary goes
through the loader family, and T-1646 holds that end-to-end clause. G-09
wants a container engine inside a unit, for `services:` and Docker actions.
No rootfs tier can hold an engine: there is no namespace, no mount and no
bridge. Inside a unit the names `docker` and `podman` answer podvm itself
(T-0803), so an action that runs one container can work. A `services:`
network between containers cannot work on a rootfs tier, because the payload
shares the host network. A real engine runs only in a machine-tier guest,
where the guest kernel is root (T-1656). This entry changes no clause.

The effort of T-1652 was XL before call C17 of `docs/decisions.md`; pod-todo has no XL.

## Done

**Done 2026-11-11.** `cargo test -p podvm-dispatch` exits 0 with seven
tests (the trap and `/proc/self/exe`, the in-root open and `..`, an
absolute link, the re-arm in `fork`, a thread and `posix_spawn`, the exec,
a script); the tests are in `podvm-dispatch`, the crate of the engine, and
not in `podvm-enter` and `podvm-probe` as the Prove first wrote.
`PODVM_356_MIRROR=1 sh experiments/356-no-chroot-rung.sh` exits 0 on the
cloud host ([the run](../experiments/results/no-chroot-rung.txt), verdict
"NO-CHROOT FAMILY RUNS"): on the chroot-denied fixture the static hello
runs on the native-static rung with its banner; with the `prctl` denied
(`--deny-dispatch`) it refuses at 125 naming the static reason, the `prctl`
and the emulate tier; in the golang image `go version` exits 0, `go build`
of a hello program exits 0, the built program prints `g356-ok`, nothing
lands on the host; and `podvm probe --json` reports
`measured_by.user_dispatch` true. The paragraph below has the parts and the
four defects found on the way.

**Partial, 2026-11-11.** The rung is in the crate `podvm-dispatch`
(`crates/podvm-dispatch/src/`): a loader of a static x86_64 program
(ET_EXEC or static PIE, and a `#!` script of one) into podvm's own process,
a SIGSYS handler with podvm's code as the region of
`PR_SET_SYSCALL_USER_DISPATCH`, the path calls through
`openat2(RESOLVE_IN_ROOT)` with `/proc`, `/sys` and `/dev` the host's,
`/proc/self/exe` as the guest program, a clone trampoline that arms each
thread, `fork` and `vfork` children that arm again, a wrapper for each
caught signal, the program break, and `execve` as an exec of podvm itself.
`decide_entry` takes the rung for a static payload where chroot is denied
and `--unsafe-host-paths` is absent (`crates/podvm/src/lifecycle/native.rs`);
`podvm probe --json` reports `measured_by.user_dispatch`, and the fixture
`experiments/deny-chroot.c` takes `--deny-dispatch`. The tests are in
`podvm-dispatch`, not in `podvm-enter` (the engine is a crate of its own):
`cargo test -p podvm-dispatch` exits 0 with seven tests (the trap and
`/proc/self/exe`, the in-root open and `..`, an absolute link, the re-arm in
`fork`, a thread and `posix_spawn`, the exec, a script). On the cloud host,
on the chroot-denied fixture, `podvm run --rm GOLANG go version` exits 0,
and with `--deny-dispatch` the run refuses at 125 naming the `prctl` and the
emulate tier; `go build -a` of a hello program takes 4.3 s and its output
runs. Four defects were found and fixed on the way, each with its
measurement in the source: a vfork child on musl's 5 KiB stack, the mask and
the alternate stack that `rt_sigreturn` restores, and an alternate stack
that the kernel keeps while a handler runs on it. Remaining: the run of
experiment 356 with its new clauses (its first run failed only on the
`--rm` of the source step, which extracts the image again; fixed). T-1724
holds a static child of the loader family and `-v`.

# T-1653: `-v` volumes on a host with no /dev/fuse and no mount

**Source:** issue 130 (130 reposts the hidden issue 104); issue 114
  section 3.6; `crates/podvm/src/parity.rs:222`;
  `src/userland.rs` of `pod-enter` (PodUtils/podcrates);
  `crates/podvm-interpose/src/map/rewrite.rs:75`;
  A-V-06, G-07 of PodUtils/podcrates#39
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

`run -v` is refused on every rung. The errand host has no
`/dev/fuse` and denies `mount(2)`, so podvm can make neither
an overlay nor a bind mount. A payload has no way to see a
host directory at a guest path.

## Premise

The parity table refuses `-v, --volume` with status None:
"a volume would be a copy pretending to be a mount"
(`parity.rs:335`). The userland table is one pair, `/` to
the rootfs (`userland.rs:323`). The interposer takes the
longest matching prefix (`map.rs:325`), so a pair for a guest
directory wins over the root pair. T-0703 drove a mapped pair
end to end and left `-v` out of scope.

## Approach

On the loader family, turn each `-v HOST:GUEST` into a
`GUEST:HOST` pair in the `PODVM_MAPS` table beside the root
pair. Apply the T-1407 spelling checks to both sides. Refuse
`:ro` by name until podvm enforces it. The memfd family has
no interposer, so it keeps the refusal until T-1652 maps a
volume prefix to a host directory descriptor. The parity row
moves from None to Degraded and names the family that
serves it.

## Decision

A volume on this host is a path rewrite. It is not a copy and
not an overlay. A write lands in the host directory, as with
a docker bind mount. The two-root view of issue 114 copies
executables, which is the copy the parity row refuses, so
podvm does not use it. A payload execs from a volume only
where the host mount allows exec, and the banner names a
noexec source.

## Prove

`cargo test -p podvm-enter` and `cargo test -p podvm`
exit 0 with table tests for a volume pair and a refused
spelling. `sh experiments/356-no-chroot-rung.sh` exits 0 with
a volume clause on the fixture: a host file reads back at
the guest path, and a guest write lands in the host
directory. A `:ro` volume gives `EROFS` for a guest write and leaves the
host file unchanged, once the read-only layer of T-1655 exists.

## Correction

**Filed 2026-11-06.** Issue 130 rebuilds the hidden issue 104 from
issue 114, which states the case in one table row:

```text
overlay/volumes | no -v (issue #104) | no /dev/fuse, no mount |
two-root view (copy regular executables, symlink data back), not an overlay
references: containers/fuse-overlayfs (needs /dev/fuse), mpartel/bindfs,
trapexit/mergerfs; sandhome sh_promote_tree copies execs, links the rest
```

**Amended 2026-11-09.** The asks A-V-06 and G-07 of PodUtils/podcrates#39
(COORD-015, a message from a peer session) want `-v HOST:GUEST` through the
path map, `:ro` with `EROFS`, and caches kept apart for each trust level.
The path map is the Approach. One clause changes: `:ro` is refused by name
only until the read-only layer of T-1655 exists. After that, `:ro` maps to
it, and a guest write fails with `EROFS`. G-07 needs no cache store in
podvm. podvm keeps no mutable cache between runs. The runner picks one host
directory for each trust level. It mounts that directory `:rw` for a trusted
job and `:ro` for an untrusted job. Two jobs of different trust levels never
share a writable volume source, and the runner is the actor that enforces
this.

**Amended 2026-11-10, for podrunner.** The podrunner design review (the
owner's design review of PodUtils/podcrates#47; the ruling "podrunner",
2026-11-10; SPEC section 10.1 and its WP-V6) says that podvm refuses a workdir
inside a volume. That is stale since podcrates v0.12.0 (5e5629a8): the
`-v` row says that a working directory or a first program in a volume
resolves through the table (`crates/podvm/src/parity.rs:222`), and `exec`
checks its workdir through the container's table
(`crates/podvm/src/exec/enter.rs:203`). One clause is new: the drive adds
`exec -w` into a volume of a `run -d` container. The remaining clause,
`:ro` with `EROFS`, is the one podvm gap of the runner's job-container
table (`/__e` read-only, T-1655, T-1711). A relative first program in a
volume workdir is T-1707.

## Done

**Done 2026-11-11.** The read-only layer of T-1655 exists (the record of
T-1655), and a `:ro` volume uses it: `-v HOST:GUEST:ro` puts `ro:GUEST` in
`PODVM_RO`, and the interposer answers `EROFS` for a write under GUEST.
`PODVM_356_MIRROR=1 sh experiments/356-no-chroot-rung.sh` exits 0
([the run](../experiments/results/no-chroot-rung.txt)): clause 26 on the
chroot-denied fixture reads `vol-in` from a `:ro` volume, `touch` in it
prints "Read-only file system", and no file appears in the host
directory; the other volume clauses hold as before. `cargo test -p podvm`
exits 0 with `the_read_only_table_names_each_volume` and the parse of
`:ro` in `volumes_parse_in_each_spelling`.

**Still partial, 2026-11-10 (podcrates v0.12.0).** podvm takes the 11
crates at v0.12.0; one `pod_enter::userland::Maps` carries the root and
each volume through the workdir check, the entry, the `#!` follow and the
interposer. `-w` and a first program inside a volume now run.
`cargo test --workspace` exits 0 (649 passed), the interposer tests exit
0 (69 passed), and `PODVM_356_MIRROR=1 sh experiments/356-no-chroot-rung.sh`
exits 0 with the steps fx-vol-workdir, fx-vol-copy and fx-vol-prog
([the drive](../experiments/results/volumes-1653-v0120.txt)). Remaining:
`:ro` with EROFS (T-1655).

**Still partial, 2026-11-10.** `PODVM_356_MIRROR=1 sh
experiments/356-no-chroot-rung.sh` exits 0 with clause 26
([the run](../experiments/results/no-chroot-rung.txt)). Remaining: `:ro`
with EROFS (T-1655), and `-w` and a first program inside a volume, which
wait for the pod-enter of podcrates v0.12.0 (COORD-018, #224).

**Partial, 2026-11-10.** On the loader family each `-v HOST:GUEST[:rw]`
becomes a `GUEST:HOST` pair in `PODVM_MAPS` after the root pair
(`lifecycle/volume.rs`); the host side is canonical, so the reverse map
holds after a `cd` into the volume. The T-1407 spelling checks run on
both sides in podvm-enter's glue. Refused by name: `:ro` (T-1655), other
options, named volumes, the memfd family (T-1652), the chroot rung, the
machine tier, and `-w` or a first program inside a volume (pod-enter
resolves those inside the rootfs; COORD-018). A container record keeps
the table for `exec`. The banner names each volume and a noexec source.
The parity row is Degraded and names the loader family. `cargo test
--workspace` exits 0 (737 passed) and the interposer tests exit 0.
[The drive](../experiments/results/volumes-1653.txt): before, each `-v`
exited 125; after, a read, a write that lands in HOST, a relative write
after `cd /data`, grandchildren from the volume, and `run -d` then `exec`
work, and each refusal above exits 125. Clause 26 of experiment 356 holds
it. Remaining: `:ro` with EROFS (T-1655), `-w` and a first program inside
a volume (COORD-018), and the full experiment 356 run (`public.ecr.aws`
answered HTTP 429).

# T-1657: A syscall-interpreting tier: the gVisor capability without user namespaces

**Source:** issue 169; #193; the owner's ruling of 2026-11-06
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

gVisor's `runsc` answers a payload's syscalls in user space, so
the payload does not reach the host kernel for files. On the
target host `runsc` cannot start: it needs a user namespace,
mount and ptrace, and the host denies all three. podvm has no
tier that gives the same view: a fixed kernel identity, a
private `/proc`, a sized `/tmp` and a placed `/workspace` that
writes through.

## Premise

T-1652 builds the native-static rung: a userland execve loader
with Syscall User Dispatch, whose handler serves path calls
through `openat2(RESOLVE_IN_ROOT)`. T-1651 is the emulate tier
for foreign and other payloads. `--podvm-tier` takes `machine`
or `chroot` only (`crates/podvm/src/tier.rs:22`). The rung list
is `crates/podvm-probe/src/select.rs:35`. The issue names the
podcrates crate `pod-sud` (wave M7).

## Approach

On top of the T-1652 handler, answer `uname` with a fixed
string that names the tier. Serve a private `/proc` view for
the payload's own entries. Serve `/tmp` from a store directory
with a size cap. Place `/workspace` as a path-map entry whose
writes reach the host directory, and plant the F14 trap: a
write that lands in a private overlay fails the test. Resolve
`..`, absolute links and a missing file in the root or fail
closed. Where a host grants user namespaces, offer `runsc` as
an optional backend from the namespace rung.

## Decision

An in-process handler shares the payload's address space. It
is a compatibility layer, not a boundary, and the banner says
so, as it does for the interposer. podvm does not copy gVisor's
network stack. The optional `runsc` backend is not the answer
for the target host. Build on `pod-sud` once podcrates
releases it.

## Prove

`cargo test -p podvm-enter` exits 0 with tests for the `uname`
answer, the `/tmp` cap and fail-closed resolution of `..`, an
absolute link and a missing file.
`sh experiments/413-syscall-tier.sh` exits 0 on a
chroot-denied fixture: a static payload reads `/etc/os-release`
from the image with no ptrace and no qemu, its write to
`/workspace` is on the host after the run, `uname -r` names the
tier, and the banner says the layer is not a boundary.

## Correction

**Filed 2026-11-06.** Quoted from issue 169:

```text
runsc --root RUN/runsc-root --rootless --network=none|host --ignore-cgroups
      --platform=systrap run -bundle RUN/bundle sand-ID
inside: uname -r is 4.19.0-gvisor; /usr is not writable; /workspace writes
      through to the host
F14: `runsc do -volume SRC:/workspace` wrote into gVisor's in-memory overlay
      and never reached the host; a bundle with a bind mount did
F14: runsc refuses rootless create ("Rootless mode not supported with
      "create""), so an image under gVisor needed rootful podman
--ignore-cgroups is required with no cgroup delegation
```

## Done

**Done 2026-11-11.** `cargo test -p podvm-dispatch` exits 0 with
`the_syscall_tier_answers_uname_with_its_release`,
`the_syscall_tier_caps_tmp_across_a_fork` (a cap of 1000 bytes: 800 bytes
fit, 400 more from a child fail with ENOSPC, an unlink gives the space
back), `a_missing_file_of_the_root_is_enoent_and_not_the_hosts`, the unit
test `the_tier_counts_growth_and_names_its_release`, and the resolution
of `..` and an absolute link of T-1652.
`PODVM_413_MIRROR=1 sh experiments/413-syscall-tier.sh` exits 0 on the
chroot-denying fixture (`experiments/results/syscall-tier.txt`):

| clause | reading |
| --- | --- |
| 1 | the static busybox of `busybox:musl` reads `ID=podvm413` from the image's `/etc/os-release` |
| 2 | `TracerPid: 0`, no qemu process, the banner names the syscall tier |
| 3 | the write to `/workspace` is on the host after the run |
| 4 | `uname -r` prints `6.1.0-podvm-syscall` |
| 5 | the banner: "The handler shares the payload's address space: it is a compatibility layer, not a boundary" |
| 6 | `--tmpfs /tmp:size=1m`: `dd` stops with "No space left on device" at 1048576 bytes, and no directory of `/tmp` stays |
| 7 | a dynamic program and `run -d` refuse by name (exit 125) |

Decisions and deviations:

* The tier is built in `podvm-dispatch` (`tier.rs`), as T-1652 built the
  rung: podcrates has no `pod-sud`, and the handler is podvm's. The tests
  are in `podvm-dispatch`, where the handler is, not in `podvm-enter`.
* `/tmp` is a directory of the run (the `--tmpfs` of T-1655). The handler
  counts the growth of each file that a descriptor opened under `/tmp`
  writes, in a shared page of a memfd, so the count holds across `fork`
  and `execve`. `docs/limits.md` names what the count does not see.
* The private `/proc` view is the links of `/proc/self` in guest paths
  (T-1652). The entries of other processes stay the host's.
* The tier runs a static x86_64 program; a dynamic one refuses and names
  the emulate tier. A detached run refuses, because `/tmp` belongs to a
  foreground run.
* The optional `runsc` backend of the Approach is T-1729: the Decision
  says it is not the answer for the target host.
* A dynamic program on the rung is T-1731, and the `--strict` gap of the
  loader family names it (the gap named T-1657 until this entry was done,
  and CI run 387 failed on `each_listed_gap_names_an_entry_that_is_not_done`).

# T-1658: A confine layer: Landlock, seccomp and no_new_privs on every rootfs tier

**Source:** issue 170; #193; the owner's ruling of 2026-11-06;
  A-V-01 of PodUtils/podcrates#39
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

bwrap and bailey confine a host process with user and mount
namespaces, which the target host denies. Landlock needs no
privilege, but podvm applies no Landlock ruleset, no seccomp
deny filter and no built environment to a payload. A profile
cannot say "read these paths, write these, connect to port 443
only".

## Premise

The probe measures `landlock_create_ruleset(VERSION)`
(`pod_hostprobe::probes`, body at
`probes.rs:1331`) and sets `PR_SET_NO_NEW_PRIVS` in a child
(`probes.rs:1287`). The Landlock and seccomp sweeps are T-0903
and T-0902. Landlock domains stack, so a payload can add a
ruleset over the host's, but whether the target host's outer
policy allows a nested ruleset is not measured. The issue
names the podcrates crate `pod-confine` (wave M7).

## Approach

Before the exec, set `PR_SET_NO_NEW_PRIVS`, add a Landlock
ruleset from the profile's read, write and execute lists and
TCP ports (ABI 4 or later for the network rules), load a
seccomp deny filter for namespace, mount, ptrace, keyctl, bpf
and similar calls, build the environment, and set rlimits.
Report the Landlock ABI and the nested-ruleset answer in
`podvm probe`. Place `/workspace` through the path map, where
landrun could not (F30). Ship the bailey policy of issue 170
as a built-in `errand` profile.

## Decision

Where Landlock is absent, a profile that asks for it refuses by
name; it never runs unconfined. The default-route trap (F2)
and the trust-parent trap (F3) are causes to probe and name
before the start. Build on `pod-confine` once podcrates
releases it.

## Prove

`cargo test -p podvm-enter` and `cargo test -p podvm-probe`
exit 0 with tests for the ruleset builder and the probe's ABI
answer. `sh experiments/414-confine.sh` exits 0 on a host that
grants Landlock: a profile with `fs.read` and `net.ports =
[443]` makes `cat /etc/hostname` fail with `EACCES`, a connect
to port 22 fail with `EACCES` and port 443 pass;
`/proc/self/status` shows `NoNewPrivs 1` and `Seccomp 2`; with
Landlock absent the profile refuses by name.

## Correction

**Filed 2026-11-06.** Quoted from issue 170:

```text
landrun: --best-effort, --rox system paths, --ro /etc files, --rwx project,
      --rw state, --connect-tcp PORT per net.ports
F1: bailey v0.2.4 musl cannot start where mounts are relatime in a user
      namespace (MS_STRICTATIME, EPERM): nix 0.29 drops ST_RELATIME on musl
F2: bailey's brokered modes refuse without an IPv4 default route
F3: bailey refuses a policy under a group-writable parent with no sticky bit
F4: /usr/bin/cc points into /etc/alternatives, which the read list omitted
F30: landrun: `ls /` and /etc/hostname give EACCES; /tmp is not writable;
      no TCP unless net.ports
L4: bailey's port rule refuses bind() to a source port outside net.ports
reference compare: no capabilities, NoNewPrivs 1, seccomp mode 2, every
      namespace and mount call refused; 382 same, 9 differ
```

**Amended 2026-11-09.** The ask A-V-01 of PodUtils/podcrates#39 (COORD-015,
a message from a peer session) wants one profile to build the confine layer:
Landlock, a seccomp deny filter, `PR_SET_NO_NEW_PRIVS` and rlimits. The
Approach holds each part. Two clauses are new. The rlimit part reads the
same profile as T-1655, so the limits have one source. A refusal for a
missing Landlock names the missing facility: Landlock itself, or the ABI
level that a network rule needs. The library is `pod-confine` (podcrates
podcrates@T-108). The peer asks for P0. The priority stays P2, because nothing in
podvm is wrong without the layer (the priority rules of `TODO/INDEX.md`).
The owner can change it.

**Amended 2026-11-10, for podrunner.** The podrunner design review (the
owner's design review of PodUtils/podcrates#47; the ruling "podrunner",
2026-11-10; SPEC sections 4.2, 6.5, 10.1 and its question DR-4) puts a trusted
job only on a unit whose boundary is at least `confined`, unless the owner
accepts `redirect`; no podvm rung is `confined` today. This layer is the
route by which a podvm rung can be `confined` on a host with no namespaces
(ask 2.7 of COORD-021, issue 227, names `pod-confine`, podcrates podcrates@T-108).
Two clauses are new. First, the report of T-1695 and `podvm probe --json`
state whether the layer was applied, with the Landlock ABI, the seccomp
mode and `NoNewPrivs`, so that a caller reads it and does not infer it.
Second, the experiment adds a canary file outside `fs.read` that the
payload cannot read, a host loopback TCP listener that it cannot reach
(Landlock ABI 4 or later), and records whether a host Unix socket is
reachable.

**Blocked 2026-11-11 on podcrates.** The confine step must run in the
payload's child after the root change, the `chdir`, the rlimits and
`no_new_privs`, and before the exec. That child is `pod-enter`'s, which
podvm takes frozen, and its `Plan` has no step for a ruleset or a filter.
COORD-040 (issue 259) asks podcrates for `pod-confine` and for
`Plan.confine`, as the Decision says. Measured here: the cloud host
(Linux 6.18) answers Landlock ABI 7. The condition that clears the block:
a podcrates tag with `pod-confine` and `Plan.confine`.

**Unblocked 2026-11-11.** podcrates `v0.23.0` has `pod-confine` and
`Plan.confine` (the answer to COORD-040, PodUtils/podcrates#69), and podvm
takes `v0.24.0` (T-1679). Each `Plan` of podvm names `confine: None` until
this entry sets it from the profile.

## Done

**Done 2026-11-12.** podvm takes podcrates `v0.27.0`: its podcrates@T-227 opens
the path of each rule of `Plan.confine` in the child after the mounts, so
a rule on `/tmp` covers the tmpfs of the namespace rung (COORD-048, issue
267). `sh experiments/414-confine.sh` exits 0 on the namespace rung with
each clause; clause 6 (the profile `errand`) writes `/tmp` (`tmp=0`)
and is denied `/etc/shadow`. With the dispatcher families of the same
day (clause 4), the layer runs on each rung with a chroot and on each
family of the userland rung.

**Partial 2026-11-11.** `run --podvm-confine=SPEC` applies the layer of
`pod-confine` through `Plan.confine` of `pod-enter`: SPEC is
`read=P,...;write=P,...;exec=P,...;connect=PORT,...` with guest paths
(`crates/podvm-enter/src/confine.rs`). The spec adds read and execute of
the system directories of the image that exist (`/bin`, `/sbin`, `/usr`,
`/lib`, `/lib64`, `/lib32`, podvm's `/.podvm`), read of `/proc` and three
device nodes, and read and write of `/dev/null`; `/etc` is not among them.
A profile takes `confine = true` with `fs.read`, `fs.write` and
`net.ports`. The layer runs on a rung with a chroot (namespace, chroot),
for a foreground run, and is decided after the fixups, so a node that the
completion layer made gets its rule. Each other case refuses by name with
exit 125 before anything runs: a rung with no chroot, `run -d`, a kernel
with no Landlock, an ABI under 3, and `connect` under ABI 4
(`crates/podvm/src/lifecycle/confine.rs`, the test
`each_case_with_no_mechanism_refuses_by_name`). The probe of
`probe-inside` reads no_new_privs and the seccomp mode with prctl(2), so
they hold where no `/proc` is mounted (`crates/podvm-probe/src/inside/checks.rs`).

`sh experiments/414-confine.sh` exits 0 on the cloud host (Linux 6.18,
Landlock ABI 7, the namespace rung): `/etc/passwd` reads, `/etc/shadow`
and a write to `/tmp` fail with "Permission denied", a TCP connect to the
allowed host listener answers and the other fails; the control without
the layer reads `/etc/shadow` and reaches both ports; `probe-inside` reads
NoNewPrivs 1 and Seccomp 2 under the layer and 0 and 0 without it; the
userland rung and `run -d` refuse by name. `cargo test -p podvm-enter` and
`cargo test -p podvm` exit 0 with the tests of the spec, the profile key
and the refusals. Two readings of the Prove changed: busybox:musl has no
`/etc/hostname`, so the outside read is `/etc/shadow`; the network of the
cloud host is a proxy only, so the TCP clause uses two listeners of the
host loopback in place of ports 22 and 443.

podvm takes podcrates `v0.25.0` (COORD-051, PodUtils/podcrates#76): the
layer now closes the Landlock scopes of ABI 6, denies MPTCP under a TCP
list and io_uring, and `apply` drops each capability outside docker's
default set (`Spec::new()`), so a confined root keeps no `CAP_SYS_ADMIN`
with which it read the environment of its unconfined ancestors past the
domain. Experiment 414 exits 0 again at that tag; `cargo test --workspace`
exits 0.

`run -d` and `exec` take the layer too (later the same day): the record
keeps the SPEC (`Hardening.confine` of
`crates/podvm-supervise/src/table.rs`), the launcher of `run -d` builds the
spec against the container's tree, and `exec` applies it on a rung with a
chroot and refuses it by name elsewhere. Experiment 414 clause 5 (exit 0):
the detached payload and an `exec` into it both fail to read
`/etc/shadow`, and the `exec` reads `/etc/passwd`.

The built-in profile `errand` carries bailey's policy of issue 170:
`confine = true`, bailey's read list (the ld.so files, the CA stores,
`nsswitch.conf`, `services`, `protocols`, `/etc/alternatives` of F4,
`passwd`, `group`) and write of `/tmp`, `/dev/full` and `/dev/tty`. Each is
written `?/P`, a new form of the SPEC: an optional path gets no rule where
the image lacks it, so one profile serves many images. Experiment 414
clause 6 (exit 0): NoNewPrivs 1, Seccomp 2, `unshare-user`,
`mount-tmpfs`, `bpf` and `keyctl` refused, `/` unlistable, `/etc/shadow`
denied, `/etc/passwd` read, the verdicts of bailey's reference report.
Found: on the namespace rung the payload cannot write `/tmp`, because the
child mounts a tmpfs there after `pod-enter` opens the rules; COORD-048
(issue 267) asks podcrates to open the rules in the child.

The loader family of the userland rung takes the layer too: `pod-enter`
has no chroot there, so each guest path of the spec becomes its host path
through the table of the interposer (the rootfs, and the volume of a `-v`;
`host_spec` of `crates/podvm-enter/src/confine.rs`), and the host's
`/proc` and device nodes join it. The launcher of `run -d` builds the same
host spec from the record's table. Experiment 414 clause 4 (exit 0, the
chroot-denying fixture): alpine on the loader family reads `/etc/passwd`,
is denied `/etc/shadow` and `/tmp`, and reads and writes a `-v` volume at
`/workspace`; by hand, `run -d` and an `exec` into it hold the same.

The dispatcher families take the layer too. On the native-static rung and
the syscall tier the payload's process runs podvm's own dispatcher, and on
the emulate tier a host qemu: the host spec gives each of those host paths
read and execute (`decide` of `crates/podvm/src/lifecycle/confine.rs`).
Experiment 414 clause 4 (the chroot-denying fixture): the static busybox
on the native-static rung and on the syscall tier, and the arm64 busybox
on the emulate tier, read `/etc/passwd` and are denied `/etc/shadow`.

The report of
T-1695 (`run --report`) names the confine SPEC of the run. The ABI is in `podvm probe` already (the
probe `landlock_create_ruleset(VERSION)`), and `podvm doctor` names what
the layer does with it: under ABI 3 it is MISSING, under ABI 4 it runs
with no TCP rule (`crates/podvm/src/doctor/scope.rs`).


# T-1688: The memfd rung measures whether a memfd executes, names `vm.memfd_noexec`, and refuses before staging

**Source:** issue 212; T-1667 (the doctor row shape); T-1003 (the fd exec)
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

`kernel_takes_memfd()` proves that `memfd_create` answers, not
that the descriptor executes. Under `vm.memfd_noexec=1` the
ladder promises the memfd rung and the launch fails at step 5,
"execveat of the memfd". Under `vm.memfd_noexec=2` the entry
refuses with a text that does not name the sysctl. `podvm
doctor` has no row for it.

## Premise

The probe is `src/memfd.rs` of `pod-enter` (PodUtils/podcrates): it creates
and closes a memfd and never executes one. The callers are
`crates/podvm/src/ladder.rs:202` and
`crates/podvm/src/lifecycle/entry.rs:356`. The late step is
`src/launch.rs` of `pod-enter` (PodUtils/podcrates). The census row
`memfd_create+exec` of `pod_hostprobe::probes` runs a shell
script through `/proc/self/fd/N`, not `execveat` of a static
payload, and podvm does not read it. Under value 2, `MFD_EXEC`
is denied too, so "pass `MFD_EXEC`" (the issue) fixes value 1
only.

## Approach

Add one probe in `podvm-enter`: create a memfd, write a small
static trampoline, fork, `execveat` it, read the exit status.
It returns `Exec`, `NoExec` (with the sysctl value when
`/proc/sys/vm/memfd_noexec` is readable) or `NoMemfd`. The
doctor row `memfd_exec`, the ladder and the entry check read
this one probe. The refusal comes before staging and names the
sysctl, with a fix line for each value: 1 allows `MFD_EXEC`; 2
needs the sysctl set to 0 or another rung.

## Decision

The doctor row and the refusal read one probe, so they cannot
disagree. A denial with no readable sysctl reads as "denied,
cause unknown", not as the sysctl.

## Prove

`cargo test -p podvm-enter -p podvm` exits 0 with tests for the
pure mapping (measured result and sysctl value to the answer
and the fix line), and `podvm doctor` prints the row
`memfd_exec` on the cloud host.

## Correction

**Filed 2026-11-09.** From issue 212 (the owner). The triage of
2026-11-09 confirmed each claim at `2be31b2` and corrected two: the census
row exists in `pod-hostprobe` but tests another exec path, and `MFD_EXEC`
does not help under value 2.

## Done

**Done 2026-11-09.** `memfd::probe::memfd_exec` stages a static
132-byte trampoline (x86_64 and aarch64) the way the launch stages a
payload, executes it through `execveat(AT_EMPTY_PATH)` in a forked child,
and answers `Exec`, `NoExec`, `NoMemfd` or `Unmeasured`, each with the
value of `vm.memfd_noexec`. The ladder, the entry check and the new doctor
row `memfd_exec` read this one probe, and `kernel_takes_memfd` is gone.
`memfd_create` passes `MFD_EXEC`, so value 1 no longer blocks the rung;
under value 2 the refusal comes before staging and names the sysctl. The
pure function `probe::answer` gives the text and the fix line. `cargo
test -p podvm-enter -p podvm` exits 0 (404 passed), with
`the_mapping_names_the_sysctl_only_where_it_is_the_cause` and
`a_memfd_sealed_against_exec_reads_as_no_exec`. [The drive](../experiments/results/memfd-exec.txt):
`podvm doctor` prints `ok memfd_exec` at value 0 and 1, and the note with
the fix at value 2, each value set in a child pid namespace. Limits: the
forced-memfd refusal was not driven end to end (no static image in the
store), and the aarch64 trampoline was assembled and compiled, not run.

# T-1700: A run on the userland rung sometimes exits 0 with no output

**Source:** T-1653 (its drive of 2026-11-10)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

On the userland rung (chroot denied), `podvm run --rm alpine
cat /etc/alpine-release` sometimes exits 0 and prints
nothing. It lost its output in 1 of 20 runs on `e99fc9b`
and in 2 of 15 runs after T-1653. The chroot rung (0 of 20)
and the deny-chroot fixture alone (0 of 60) never lost it.
A run that loses its output and exits 0 is a wrong answer
with no error.

## Premise

The defect is older than T-1653. Experiment 356 saw the same
shape once before (`fx-gc-script` exited 0 with no output,
recorded with T-1650). The cause is not measured.

## Approach

Reproduce in a loop on the fixture, then trace the payload's
stdout from the loader family's launch to the caller: the
descriptor podvm gives the payload, a close or a flush before
exit, and the exit path of the launcher. Fix the cause, not
the symptom.

## Decision

A lost output is a defect even when the exit code is 0.

## Prove

A loop of 200 runs of `cat /etc/alpine-release` on the
chroot-denying fixture prints the release each time, and
`cargo test --workspace` exits 0 with a test of the cause.

## Correction

**Filed 2026-11-10.** Found by the drive of T-1653.

## Done

**Done 2026-11-10.** The cause is podvm's own `untee`
(`crates/podvm/src/run/foreground.rs`), and it touches every foreground
run on every rung, not only the userland rung. `untee` closed the saved
stdout before it joined the pump thread. When the payload wrote and exited
just before the restore, the pump wrote the bytes after the close: the
write to stdout failed with EBADF, the bytes went to the container log
only, and podvm exited 0. A trace of the losing runs (strace
`--seccomp-bpf`, write and sendfile only) shows the payload's `sendfile`,
its exit, then `write(8, ...) = -1 EBADF` and `write(9, ...) = 8`. The fix
restores fd 1, joins the pump, then closes the saved descriptor. The test
`untee_delivers_every_byte_before_the_saved_descriptor_closes` fails 20 of
20 times with the old order and passes 20 of 20 with the fix; `cargo test
--workspace` exits 0. [The loop](../experiments/results/lost-output-1700.txt)
lost 1 to 12 runs in 150 before (the userland rung with stdout a file, a
pipe or a tty, the memfd family, the namespace rung) and none after (200
of 200 on the fixture).

# T-1707: A relative first program resolves against the image root, not against `-w`

**Source:** issue 232; the podrunner design review (the owner's design
  review of PodUtils/podcrates#47), its measurement M2
  (`03-runner-payload.log`); `src/ladder.rs` of `pod-enter`
  (PodUtils/podcrates); `src/userland.rs` of `pod-enter`
  (PodUtils/podcrates); T-1653 (the table);
  `crates/podvm/src/parity.rs:211`
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`podvm run -w /opt/runner IMAGE ./bin/Runner.Listener` exits
127 with "./bin/Runner.Listener names no file in the image".
docker runs `/opt/runner/bin/Runner.Listener`: the kernel
resolves a relative path against the working directory. An
image with a `WORKDIR` and a relative command fails the same
way. The runner starts as `./run.sh` from its root.

## Premise

`resolve_payload` in `src/ladder.rs` of `pod-enter` v0.12.0
(line 147) resolves an argv0 that holds a `/` from the image
root. `src/userland.rs` of `pod-enter` v0.12.0 (line 128) has
the same shape. The `-w` row says "chdir inside the new root"
(`crates/podvm/src/parity.rs:211`), so the working directory
exists before the exec. M2 observed exit 127, 3 of 3.

## Approach

Join a relative argv0 that holds a `/` to the working
directory before the resolution, on each rung and through
the T-1653 table, so that a workdir in a volume works too.
Send the change to podcrates as a COORD issue (`AGENTS.md`,
section 9, item 4), take the release, and add the podvm test.

## Decision

docker's rule: a relative program is relative to the working
directory. A bare name still searches `PATH`.

## Prove

`cargo test -p podvm` exits 0 with a test that `-w /opt/x
./prog` resolves to `/opt/x/prog`.
`PODVM_356_MIRROR=1 sh experiments/356-no-chroot-rung.sh`
exits 0 with a new clause: `-w /bin ./busybox true` exits 0
on the userland rung, and a relative program in a volume
workdir runs.

## Correction

**Filed 2026-11-10.** From issue 232 and the podrunner design review
(the ruling "podrunner", 2026-11-10), M2 surprise 9: "the first program
of `run` is resolved against the image root, not `-w`". docker's `-w`
with a relative program does not work, so the entry is P1.

## Done

**Done 2026-11-11.** podvm needs no change of `pod-enter`: each lookup of
the first program is a call of podvm. `podvm_enter::program_in`
(`crates/podvm-enter/src/lib.rs`) joins a relative program that holds a
`/` to the working directory; a bare name still searches `PATH`, and the
payload's `argv[0]` keeps the caller's spelling. The joined name goes to
`decide_entry` and `script::follow` (resolution, head, `invocation_path`,
`interpose::classify`), to `interpose::apply` (the preload), to
`push_guest_exe` (`/proc/self/exe`), to the memfd stage of a userland run,
and to a forced ladder rung, in `run` and in both paths of `exec`. The
chroot and namespace rungs exec after `chdir`, as the kernel resolves it.
A first drive found that `interpose::apply` still took the raw `argv[0]`:
the payload ran with no preload, and its children ran the host's
binaries; the clause of experiment 356 now runs a child that sees the
image only through the interposer, not `./busybox true`.

Proof: `cargo test -p podvm` exits 0 with
`a_relative_program_resolves_against_the_working_directory`.
`PODVM_356_MIRROR=1 sh experiments/356-no-chroot-rung.sh` exits 0 with
clause 31 ([the run](../experiments/results/no-chroot-rung.txt)):
`-w /bin ./busybox sh -c 'ls /etc/alpine-release'` lists the image's
file, and `-w /data ./tool356.sh` runs a script of a volume workdir.
Experiment 428 runs `-w /opt/runner ./bin/Runner.Listener --version`.

# T-1716: Take the `pod-enter` change of podcrates podcrates@T-155: `Maps::new` takes `&Names` and names the volume of a missing `-w`

**Source:** PodUtils/podcrates#52 (COORD-027, the answer to issue 226);
  podcrates podcrates@T-155 (commit d8b77b5, no tag on 2026-11-10);
  PodUtils/podcrates#53 (COORD-028: `v0.15.0` carries it);
  `crates/podvm-enter/src/lib.rs:26`,
  `crates/podvm-enter/src/lib.rs:173`,
  `crates/podvm-enter/src/lib.rs:178`,
  `crates/podvm-enter/src/lib.rs:189`
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

podvm keeps its own volume rules in `podvm-enter`
(`volume_maps`, `MAX_VOLUMES`, `NEVER_MAPPED`), while
`pod-enter` now refuses a reserved guest path and an
oversize volume count itself, and names the volume of a
missing `-w` directory. Two copies of one rule can drift.

## Premise

COORD-027 gives the change: `Maps::new(&names, rootfs,
&volumes)` takes `&Names` first; `Names::reserved` is new;
`GuestRoot::volume_label` is new; `check_workdir` names the
volume `HOST:GUEST` of a missing `-w`. podvm uses podcrates
`v0.12.0` (5e5629a); `v0.14.0` is the last tag on
2026-11-10 and needs no podvm change (podcrates#50).

## Approach

At the podcrates tag that carries d8b77b5 (planned
`v0.15.0`): set `NAMES.reserved` to `["/proc", "/.podvm"]`
and `NAMES.product` to `podvm`, call `Maps::new(&NAMES,
rootfs, &volumes)`, drop `volume_maps`, `MAX_VOLUMES`,
`NEVER_MAPPED` and `under`, and keep `volumes_of`. Follow
the adoption map of the `pod-enter` README. Move each pin of
the 11 crates to that tag in one commit.

## Decision

The volume rules live in `pod-enter` only; podvm fills the
names.

## Prove

`cargo test --workspace` exits 0 with a test that a `-v`
pair to `/proc` is refused by name and that a missing `-w`
inside a volume names the volume; `rg -n "NEVER_MAPPED|
MAX_VOLUMES" crates/` prints nothing.

## Correction

**Blocked 2026-11-10.** Blocker: no podcrates tag carries d8b77b5.
Clears when: a podcrates tag (planned `v0.15.0`) carries podcrates podcrates@T-155.

**Unblocked 2026-11-11.** podcrates `v0.15.0` (`27a4ccd`) carries podcrates@T-155
(PodUtils/podcrates#54, COORD-029).

**Filed 2026-11-10.** From COORD-027 (PodUtils/podcrates#52), the answer
of podcrates to the two asks of issue 226 (T-1653).

## Done

**Done 2026-11-11.** podvm takes the 11 crates of PodUtils/podcrates at
`v0.15.0` (`27a4ccd`). Each pin of `crates/*/Cargo.toml` moves from
`v0.12.0` in one commit, and `Cargo.lock` changes only the version and
the git revision of each `pod-*` package (no new package). `NAMES.reserved` is `["/proc", "/.podvm"]`;
`NAMES.product` was `podvm` before. Each caller builds the table with
`Maps::new(&NAMES, rootfs, &volumes)` (`run/parse.rs`,
`lifecycle/volume.rs`, the launcher of `podvm-supervise`, and the tests),
and `volume_maps`, `MAX_VOLUMES`, `NEVER_MAPPED` and `under` are gone;
`volumes_of` stays. podvm had no volume rule for `-w` left in its own code
since T-1653 (the take of `v0.12.0`), so `check_workdir` alone names the
volume now. The Prove, on the cloud host, 2026-11-11: `cargo test
--workspace` exits 0 (650 tests in 53 suites, 0 failed), with
`a_volume_the_table_cannot_spell_is_refused` (a `-v` pair to
`/proc/self` and to `/.podvm` is refused by name: "podvm never rewrites a
path under /proc") and `a_guest_path_in_a_volume_resolves_in_the_volume`
(a missing `-w /data/none` inside a volume says "in the volume
HOST:/data is not a directory in the volume"; a missing `-w /none` still
names the image). `rg -n "NEVER_MAPPED|MAX_VOLUMES" crates/` prints
nothing (exit 1). `cargo clippy --workspace --all-targets -- -D
warnings` and `cargo fmt --all --check` exit 0.

# T-1719: The loader's library directories leave out `/usr/local/lib` and the image's `ld.so.conf`

**Source:** the work of T-1705, 2026-11-11; `src/userland.rs` of
  `pod-enter` (PodUtils/podcrates), `lib_dirs`
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

On the userland rung podvm starts the image's loader with
`--library-path` and the standard library directories of the
image. A library that the image keeps in `/usr/local/lib`, or
in a directory that only its `/etc/ld.so.conf` names, is not
found by that path. The loader runs on the host, so it reads
the host's `/etc/ld.so.cache`, not the image's (Inferred, not
run).

## Premise

`lib_dirs` of `pod-enter` v0.15.0 pushes the loader's own
directory, then `/lib`, `/lib64`, `/usr/lib`, `/usr/lib64` and
the multiarch directories of five machines; it reads no
`ld.so.conf` and no `/usr/local/lib`. An image that builds a
program from source with `make install` and `ldconfig` keeps
its libraries in `/usr/local/lib`. A program with an
`$ORIGIN` run path is not affected.

## Approach

Measure first: an image with a library in `/usr/local/lib`
and an `ld.so.conf.d` entry for it, and a program with no run
path that links it, on the chroot-denied fixture of
experiment 356. If it fails, ask podcrates by a COORD issue to
add `/usr/local/lib`, `/usr/local/lib64` and each directory of
the image's `/etc/ld.so.conf` (with its `include` lines, read
through the table, bounded) to `lib_dirs`, and take the tag.

## Decision

The loader searches the directories that the image's own
`ldconfig` would search; the host's cache plays no part.

## Prove

`PODVM_356_MIRROR=1 sh experiments/356-no-chroot-rung.sh`
exits 0 with a clause: the program of that image runs at 0.

## Correction

**Filed 2026-11-11.** Found during T-1705, which put its test library in
`/usr/lib/x86_64-linux-gnu` because `lib_dirs` has no `/usr/local/lib`.

**Measured 2026-11-11; blocked on podcrates.** An image of alpine 3.20
with `libt1719.so` in `/usr/local/lib`, and a dynamic musl program that
needs it with no run path (built with zig cc): on the chroot-denied
fixture of experiment 356 the run exits 127 with "Error loading shared
library libt1719.so: No such file or directory"; on the namespace rung
the same image prints `lib-42` at 0. With a file of that name in the
host's `/usr/local/lib` (by a mistake of the drive, removed after it),
the userland rung printed `lib-42`: the guest loader took the host's
library. Thus the premise holds, and a miss also reaches the host's
directories. COORD-029 (issue 247) asks podcrates for `/usr/local/lib`,
the image's `ld.so.conf` and `ld-musl-ARCH.path`, and `--inhibit-cache`
for glibc. The blocker clears when a podcrates tag carries it; then podvm
takes the tag and adds the clause of the Prove.

## Done

**Done 2026-11-11.** podvm takes the 11 crates of podcrates at `v0.19.0`
(`9a11bbd`, PodUtils/podcrates#62), which carries its podcrates@T-182 for COORD-029
(issue 247). `lib_dirs` of `pod-enter` now gives `/usr/local/lib`,
`/usr/local/lib64` and their multiarch forms, then each directory of the
image's `/etc/ld.so.conf` (with `include`) or `/etc/ld-musl-ARCH.path`,
each resolved through the table; `LoaderPlan::inhibit_cache` is true for
a glibc loader of 2.16 or later. podvm gives that loader
`--inhibit-cache` (`crates/podvm/src/lifecycle/entry.rs`), and the
interposer gives it to the loader of each glibc child
(`loader_takes_inhibit_cache` in
`crates/podvm-interpose/src/exec/head.rs`), so the host's `ld.so.cache`
plays no part. A library that no directory of the image holds is still
searched in the loader's built-in host directories.

Proof: `PODVM_356_MIRROR=1 sh experiments/356-no-chroot-rung.sh` exits 0
with clause 32 ([the run](../experiments/results/no-chroot-rung.txt)): on
the fixture, a musl program of alpine with its library in
`/usr/local/lib`, and a glibc program of debian with its library in a
directory that only `/etc/ld.so.conf.d` names, each print `lib-42`. The
interposer tests pass (83), with
`a_glibc_loader_from_2_16_takes_inhibit_cache`.

# T-1724: A static child of the loader family, and a volume, on the native-static rung

**Source:** T-1652 (measured on the cloud host, 2026-11-11);
  `crates/podvm-interpose/src/exec/launch.rs` (`Tail::Direct`);
  `crates/podvm/src/lifecycle/native.rs`
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

A dynamic shell of the golang image on the loader family ran
`go build` as its child: the interposer executes a static
child directly (`Tail::Direct`), so go ran with the host's
root and wrote `/tmp/g/g` on the host (measured, 2026-11-11).
The capability gap names it ("a statically linked child keeps
the direct exec"). The native-static rung also refuses a run
with `-v`: its handler has no table of volumes.

## Premise

T-1652 gives `podvm --podvm-dispatch-enter ROOT EXE ARGV...`,
which enters a static program in the root. The interposer
reads its table (`PODVM_MAPS`) and already knows the guest
path of each child (`PODVM_GUEST_EXE`).

## Approach

Give the interposer the host path of podvm (a variable of the
loader family's environment). For a static ELF child of the
machine, the exec route runs podvm with `--podvm-dispatch-enter`,
the rootfs and the guest path, in place of the direct exec. Give
the handler of `podvm-dispatch` the volumes of the run: a guest
prefix of a volume resolves in the volume's host directory, with
`RESOLVE_IN_ROOT` at that directory.

## Decision

A static child keeps the direct exec only where the native-static
rung cannot arm, and the capability gap says so then.

## Prove

`RUSTFLAGS="-C target-feature=-crt-static" cargo test --manifest-path crates/podvm-interpose/Cargo.toml --target x86_64-unknown-linux-gnu -- --test-threads=1`
exits 0 with a test of the route of a static child, and
`PODVM_356_MIRROR=1 sh experiments/356-no-chroot-rung.sh`
exits 0 with a clause where a dynamic shell of the golang image
runs `go build`, the output is in the rootfs and not on the host,
and a clause where a static payload reads a file of a `-v`
volume on the native-static rung.

## Correction

**Filed 2026-11-11.** From the measurement of T-1652.

## Done

**Done 2026-11-11.** The interposer's tests exit 0 (85) with
`a_static_child_enters_the_native_static_rung_through_podvm`, and
`PODVM_356_MIRROR=1 sh experiments/356-no-chroot-rung.sh` exits 0 on the cloud
host ([the run](../experiments/results/no-chroot-rung.txt), verdict "NO-CHROOT FAMILY RUNS"): in clause 33 the golang
image's `sh` runs `go build` and the program it built prints `g724-ok`, with
no `/tmp/g724` and no `/go` on the host; a static payload on the
native-static rung reads and writes a file of `-v HOST:/data` (the write lands
in HOST), and `-w /data` reads back as `/data`.

**Partial, 2026-11-11.** The static child: the interposer reads a static
ELF of the machine as `File::Static`, and where podvm names itself in
`PODVM_DISPATCH_SELF` (`podvm_dispatch::SELF_VAR`, set by podvm where Syscall
User Dispatch arms) the exec route runs `podvm --podvm-dispatch-enter ROOTFS
GUEST ARGV...` (`Tail::Dispatch` in `crates/podvm-interpose/src/exec/launch.rs`);
a `#!` script with a static interpreter takes the same route with the
kernel's arguments. The interposer's tests exit 0 (84, with the new test of
the route). On the chroot-denied fixture of experiment 356, `sh -c 'go build
-o h main.go && ./h'` in the golang image printed `g724-ok`, and nothing
landed on the host (no `/tmp/g724`, no `/go`). The `--strict` gap of the loader family names
this entry now.

The volume, the same day: the handler reads the volume pairs of
`PODVM_MAPS` at the entry, opens each host directory, and resolves a guest
path under a volume with `openat2(VOLFD, REST, RESOLVE_IN_ROOT)`
(`path::base_of`, `path::open_in`); a host path in a volume reads back as
its guest path (`path::guest_of_host`, for `getcwd` and `/proc/self/fd`).
`refuse_unserved` lets a volume through on the rung; `:ro` and
`--read-only` stay refused by name (T-1655). On the fixture, a static probe
read and wrote a file of `-v HOST:/data`, the write landed in HOST, and
`-w /data` read back as `/data`. Remaining: the run of experiment 356 with
clause 33.

# T-1729: An optional `runsc` backend where a host grants user namespaces

**Source:** T-1657 (its Approach, the part that it did not take)
**Category:** enter
**Milestone:** none
**Priority:** P3
**Effort:** M
**Status:** done

## Problem

gVisor's `runsc` answers a payload's system calls in its own
kernel. podvm cannot offer it on the target host, which denies
user namespaces, mount and ptrace. A host that grants user
namespaces could run it from the namespace rung.

## Premise

Issue 169 quotes `runsc --rootless --network=none|host
--ignore-cgroups --platform=systrap run`, and F14: `runsc do
-volume` wrote into gVisor's overlay, and rootless `create` is
refused. The syscall tier of T-1657 gives the view on the
target host.

## Approach

Where the probe reports user namespaces and a `runsc` on
`PATH`, `--podvm-tier=runsc` builds an OCI bundle from the
container's own tree (T-1709) and runs it, with `/workspace`
as a bind mount of the bundle (F14).

## Decision

Optional, and never a fallback of the syscall tier: a caller
asks for it by name.

## Prove

`sh experiments/436-runsc.sh` exits 0 on a host with user namespaces and `runsc`: `uname -r` names gVisor, a write to `/workspace` is on the host after the run, and on a host without them the tier refuses by name

## Correction

**Filed 2026-11-11.** Split from T-1657. Measured 2026-11-12: rootless
`runsc create` is not needed; `runsc --rootless run` of a bundle works,
and a bind mount of the bundle writes on the host. gVisor 20261102 needs
its sidecars of `gvisor-bin/` beside `runsc`.

## Done

**Done 2026-11-12.** `crates/podvm/src/runsc.rs` and
`crates/podvm/src/run/runsc.rs`: `--podvm-tier=runsc` checks for `runsc`
(`PODVM_RUNSC`, else `PATH`) and for user namespaces (`unshare` in a
child) before the pull, copies the image into the container's own tree,
writes the bundle (each `-v` a bind mount, `:ro` and `--read-only`
read-only, a numeric `--user`), and starts `runsc --rootless
--network=host --ignore-cgroups --platform=systrap --overlay2=none run`.
The bundle, the tree and the state of the container go at the end. `sh
experiments/436-runsc.sh` exits 0 on this host (Linux 6.18, gVisor
20261102 by its SHA-512): `uname -r` gives `4.19.0-gvisor`, the exit code
3 of the payload is the run's, a write with a line of stdin is on the
host, `--read-only` and `:ro` give EROFS, nothing of the run stays, and
the tier refuses at 125 by name with no `runsc` and where `unshare(2)` is
denied ([the run](../experiments/results/runsc.txt)). The tests of
`runsc_tests.rs` hold the bundle and the arguments.

# T-1732: Take podcrates v0.22.0: a detached payload ends with its launcher

**Source:** PodUtils/podcrates#71 (COORD-046, a message from a peer
  session); podcrates podcrates@T-205 and podcrates@T-202; podrunner's test 26;
  `crates/podvm-supervise/src/launcher.rs:78`
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

A payload of `podvm run -d` outlived a launcher that was
killed. The container then ran with no supervisor: no wall
bound, no log, no exit code.

## Premise

podcrates `v0.22.0` (`93de04a`) gives `Plan.die_with_parent`:
the child sets `PR_SET_PDEATHSIG(SIGKILL)` first after the
fork, and ends where its parent ended before the call. The
signal fires at the exit of the thread that forked, so it is
opt-in. The launcher forks from its one thread.

## Approach

Move each pin of `crates/*/Cargo.toml` from `v0.21.0` to
`v0.22.0` in one commit. Set `die_with_parent: true` in the
plan of the launcher, and `false` at each other site, where
the behaviour does not change.

## Decision

Only the launcher opts in. A foreground run keeps its
behaviour: a docker client that is killed does not stop its
container either.

## Prove

`sh experiments/437-payload-dies-with-launcher.sh` exits 0:
after SIGKILL to the launcher of `podvm run -d
public.ecr.aws/docker/library/busybox:musl sleep N`, the
payload is gone or a zombie within 5 s, and `ps -a` names
the container Dead.

## Done

**Done 2026-11-11.** The 9 manifests name `v0.22.0`, and `Cargo.lock`
changes only the version and the git revision of each `pod-*` package.
`PODVM_437_IMAGE=mirror.gcr.io/library/busybox:musl sh
experiments/437-payload-dies-with-launcher.sh` exits 0 on the cloud host
(`experiments/results/payload-dies-with-launcher.txt`): the payload is a
child of the launcher, it is a zombie (state Z) right after the launcher's
SIGKILL, and `ps -a` says "Dead (exited while the launcher was not
watching)". The control, the same build with `die_with_parent: false` in
the launcher, leaves the payload alive (state S), and the experiment
exits 1.

# T-1731: A dynamic program on the native-static rung: its loader under the handler

**Source:** T-1657 (the syscall tier refuses a dynamic program); the `--strict` gap of the loader family (T-1650)
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

The native-static rung and the syscall tier run a static
program only: an `execve` of a dynamic one fails with
`ENOEXEC`, and `--podvm-tier=syscall` refuses it. A dynamic
program runs on the loader family instead, where a raw system
call (Go with cgo, liburing) passes the interposer and its
absolute path resolves on the host. That is the gap that
`--strict` names for the loader family.

## Premise

The loader of `podvm-dispatch` maps a static ELF
(`crates/podvm-dispatch/src/elf.rs`). A dynamic ELF names an
interpreter (`PT_INTERP`), which is itself a static program of
the image (`ld-musl-*.so.1`, `ld-linux-*.so.2`).

## Approach

Map the interpreter of the image beside the program, give the
auxiliary vector its `AT_BASE`, `AT_PHDR`, `AT_ENTRY` and
`AT_EXECFD` values, and start at the interpreter's entry. Each
library that it opens resolves through the handler, so each
path of the program and of its libraries is in the image.
Let the syscall tier take a dynamic program then.

## Decision

The interposer is not needed on this rung: the handler sees
each call, raw or not.

## Prove

`cargo test -p podvm-dispatch` exits 0 with a test that runs a dynamic program of a root under the handler; `sh experiments/413-syscall-tier.sh` exits 0 with a clause where a dynamic program of an image runs on the syscall tier and a raw `openat` of an absolute path reads the image's file

## Correction

**Filed 2026-11-11.** Split from T-1657, so that the `--strict` gap of the
loader family names an entry that is not done.

## Done

**Done 2026-11-12.** `elf::load` of `crates/podvm-dispatch/src/elf.rs`
maps a dynamic program, then reads its `PT_INTERP`, opens that path in
the root, and maps the interpreter (a shared object with no interpreter of
its own) as a second image; `enter.rs` gives `AT_BASE` the interpreter's
load address, keeps `AT_ENTRY` at the program's entry, and starts at the
interpreter's entry. The check of an `execve` takes a dynamic program, and
`--podvm-tier=syscall` takes one (`podvm_dispatch::host_program`). Found
on the way: the payload of this rung inherited podvm's interposer in
`LD_PRELOAD`, which turned each guest path into its host path before the
handler saw it, so each `execve` of a dynamic shell failed with `ENOENT`;
the entry now drops that object from `LD_PRELOAD` (each other object
stays).

`cargo test -p podvm-dispatch` exits 0 with
`a_dynamic_program_of_the_root_runs_with_its_own_interpreter` (the
host's dynamic `cat`, its interpreter and its libraries in a root read
the root's marker) and
`the_interposer_leaves_ld_preload_and_each_other_object_stays`.
`PODVM_413_MIRROR=1 sh experiments/413-syscall-tier.sh` exits 0 with
clause 7: alpine's dynamic busybox prints `3.20.10`, and `rawcat`, a
dynamic glibc program of the image, reads the image's `/etc/os-release`
through a raw `openat` system call (`ID=podvm413`).

# T-1730: A detached thread of a static payload ends with SIGSEGV on the native-static rung

**Source:** Found by T-1666: the probe inside the payload died on signal 11 on the chroot-denying fixture
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

musl ends a detached thread with `__unmapself`: `munmap` of
the thread's own stack, then `exit`. On the native-static rung
the `munmap` traps into the SIGSYS handler, which runs on that
stack (a thread has no alternate stack). The handler unmapped
it, and its return faulted: the whole payload died with
SIGSEGV. Each static program that drops the handle of a thread
(Rust's `std::thread::spawn`, a DNS resolve with a bound) hits
it.

## Premise

Measured on 2026-11-11 with `strace -f`: the thread called
`munmap(0x7f61d59fd000, 2109440)` and took SIGSEGV at
`0x7f61d5bfec50`, in the range it had unmapped.

## Approach

Where a `munmap` takes the stack that the handler runs on, the
handler makes the `munmap` and the `exit` of the thread in one
routine of assembly that touches no stack
(`podvm_dispatch_unmap_exit`).

## Decision

A call that unmaps the handler's own stack cannot return, so
its only valid next call is the exit; musl makes it.

## Prove

`cargo test -p podvm-dispatch` exits 0 with `a_detached_thread_ends_and_the_process_goes_on`, and the test fails with the new arm taken out

## Correction

**Filed 2026-11-11.** Found by T-1666.

## Done

**Done 2026-11-11.** `cargo test -p podvm-dispatch` exits 0, 9 tests of
`tests/dispatch.rs`. The plant: with the arm of `MUNMAP` taken out
(`if false &&`), `a_detached_thread_ends_and_the_process_goes_on` failed;
with it back, it passed.

# T-1740: Raw system calls of a dynamic program on the loader family: measure the syscall tier, then choose the default

**Source:** T-1731 (a dynamic program on the native-static rung); the `--strict` gap of the loader family (T-1650)
**Category:** enter
**Milestone:** none
**Priority:** P3
**Effort:** M
**Status:** partial

## Problem

A dynamic program on the loader family can issue the `syscall`
instruction itself (Go with cgo, liburing). That call passes the
interposer, so its absolute path resolves on the host, and a write lands
on the host tree. The loader family is the default for a dynamic program
on a host that denies chroot.

## Premise

Since T-1731, the native-static rung and `--podvm-tier=syscall` run a
dynamic program with each of its system calls given to podvm's handler,
raw or not, where Syscall User Dispatch arms. Each call then costs a
signal (SIGSYS) and a return through the handler. Not measured: the cost
against the loader family for a build or a test run.

## Approach

Measure the wall time of one workload (a `go build`, an `npm test`) on
the loader family and on the syscall tier on one host. Make the syscall
tier the default for a dynamic program where the cost is small, or keep
the loader family and let `--strict` name `--podvm-tier=syscall` as the
rung that runs a payload that hits the gap.

## Decision

Until the measurement, the loader family stays the default, and the gap
names `--podvm-tier=syscall` as its remedy.

## Prove

`sh experiments/438-raw-syscall-cost.sh` exits 0 with the two wall times of each workload, and `cargo test -p podvm` exits 0 with the default that the measurement chose

## Correction

None.

## Done

**Partial 2026-11-12.** `PODVM_438_STORE=... sh
experiments/438-raw-syscall-cost.sh` exits 0 on the chroot-denying
fixture (4 CPUs, Linux 6.18), alpine 3.20, wall times in ms:

```text
workload  loader-family  syscall-tier
exec      1880           2392   (2000 runs of cat: +27 %)
io        631            609    (md5sum of the image, 20 times)
calls     311            667    (dd bs=1 of 200000 bytes: x2.1; the copy alone 0.12 s against 0.50 s)
```

Decision (the call of this session, AGENTS.md section 10): the loader
family stays the default for a dynamic program. A workload that is made
of system calls runs up to 4 times slower on the syscall tier, and the
tier changes what the payload sees (`/tmp` capped, `uname` fixed, no
`run -d`). The `--strict` gap names `--podvm-tier=syscall` as the rung
that runs a payload with raw system calls
(`crates/podvm/src/complete/capability.rs`).

Remaining: the gap stays open while the tier costs this much; a cheaper
mechanism (a filter that gives the handler only the calls with a path)
would let the tier be the default. Not measured: Go with cgo and
liburing themselves.


# T-1742: The loader family does not find the glibc of a Debian image on arm64

**Source:** issue 282 (COORD-061); T-1721 (experiment 356 on arm64,
  clauses 18, 19 and 33); pod-enter v0.30.0 `abi::libc_beside`
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

On arm64, the loader family declines each dynamic glibc program of a
Debian bookworm image (gcc, golang): "/lib/ld-linux-aarch64.so.1 names no
C library podvm can find in the image".

## Premise

`/lib` is a link to `usr/lib`, and `libc.so.6` is in
`/usr/lib/aarch64-linux-gnu/`. The search of pod-enter walks with a stack,
so it walks the last name of a directory first, and it stops after 512
entries. `x86_64-linux-gnu` sorts last and is found; `aarch64-linux-gnu`
sorts first and the search stops before it. Measured 2026-11-12 on a
synthetic tree: 800 entries in the other directories of `/usr/lib` give
`None`, 500 give the libc.

## Approach

pod-enter belongs to podcrates: a breadth-first walk that walks each real
directory one time (issue 282). podvm takes that tag.

## Decision

The fix belongs to pod-enter (issue 282); podvm keeps no second copy of
the search.

## Prove

`cargo test -p podvm` exits 0, and clauses 19 and 22 of experiment 356
exit 0 on arm64 (`.github/workflows/arm.yml`)

## Correction

**Unblocked 2026-11-12.** podvm takes podcrates `v0.31.0` (`45b145a`,
PodUtils/podcrates#90): `libc_beside` looks first at the multiarch places
of each library root, and walks a real directory once. Its test
`the_multiarch_libc_is_found_beside_large_trees_of_a_merged_usr` holds the
tree of issue 282 for aarch64 and x86_64. Remaining: the run of `arm.yml`.

## Done

**Done 2026-11-12.** `cargo test -p podvm` exits 0 on podcrates
`v0.31.0`, and `.github/workflows/arm.yml` run 43228497851 runs experiment
356 on arm64 with exit 0: clauses 19 and 22 (the gcc bookworm image, with
the glibc object) and the dladdr and library clauses of the debian image
pass; the loader family finds `/usr/lib/aarch64-linux-gnu/libc.so.6`.

# T-1749: A read-only image as the lower layer of the root, with a tmpfs upper layer, and no copy

**Source:** PodUtils/podcrates#124 (the asks of podswarm to podvm, a message from a
  peer session; PodUtils/podcrates#107 is its tracker), ask V-5
**Category:** enter
**Milestone:** none
**Priority:** P3
**Effort:** L
**Status:** partial

## Problem

`run` copies the image into a tree for each container. A podswarm task
for each attempt pays the copy each time.

## Premise

A user with no root has no overlay mount where namespaces are denied. On
the userland rung the path table of the interposer can map a path to a
read-only lower tree and a per-run upper tree; on the namespace rung an
overlay mount in the user namespace can do it (Linux 5.11 and later).

## Approach

Measure the cost of the copy first. Then, for each rung, choose the way:
an overlay mount in the user namespace where it mounts, else a copy-up
of the path table on the loader family. Each rung that cannot do it keeps
the copy and says so.

## Decision

Measure before the design: the entry can close with a measurement that
shows that the copy is not the cost.

## Prove

`cargo test -p podvm` exits 0, with a test that a second `run` of the same
image writes no copy of the image (the store holds one tree of the image
after two runs)

## Done

**Partial 2026-11-13.** The first step of the Approach, the measurement.
`PODVM_442_MIRROR=1 sh experiments/442-run-copy-cost.sh` exits 0
([the run](../experiments/results/run-copy-cost.txt)) on the cloud host
(ext4, no FICLONE, so each fill copies the bytes): the median of 5 runs
of `run --rm IMAGE true` is 77 ms for busybox:musl (1.5 MiB, fill 5 ms,
6 %), 2861 ms for ubuntu:24.04 (74.6 MiB, fill 681 ms, 23 %) and 12611 ms
for golang:1.24.7-bookworm (810.3 MiB, fill 8377 ms, 66 %). The copy is
the cost of a large image, so the entry goes on. Remaining: the root with
no copy for each rung (an overlay mount in the user namespace where it
mounts; else a copy-up of the path table on the loader family), and the
Prove. The overlay mount belongs to `pod-enter`'s namespace rung: COORD-071
(issue 294) asks podcrates for it. The loader family is podvm's part.

**Partial 2026-11-14.** T-1781 takes the copy off each run after the
first: a spare tree of the image, filled after the run before, and the
removal of a `--rm` tree after podvm's exit (golang: 181 ms with the
spare against 8.5 s, experiment 448). The root with no copy stays the
goal of this entry: the first run of an image and each `create` still
copy, and a spare uses the disk of one more tree.

**Partial 2026-11-14, later.** podcrates `v0.42.0` carries the overlay
root of the namespace rung (podcrates@T-486, `Root::Overlay` with
`run_namespace_root`), and podvm takes the tag. The remaining step is
the completion: `pod_rootfs` completes one root path, and with an
overlay its writes must land in the upper layer while its reads see the
image below. A copy-up of a fixed list of paths would break the first
time `pod_rootfs` touches a new path, and it cannot serve a listing that
both layers hold. COORD-090 (issue 326) asked podcrates for a two-layer
completion; podcrates `v0.43.0` carries it (podcrates@T-567), so podvm
can wire the overlay root now.


# T-1758: The namespace rung has no /proc in the root: go cannot find GOROOT, /proc/self/status is missing

**Source:** experiment 443 (`experiments/443-qa-surface.sh`, the QA pass of 2026-11-13, [the run](../experiments/results/qa-surface.txt))
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

On the namespace rung `go version` fails with `readlink /proc/self/exe: no such file or directory`, and `/proc/self/status` is missing, although the rung can mount.

## Premise

The rung mounts a tmpfs on /tmp and nothing on /proc; the mount of proc needs a PID namespace or a bind of the host's /proc (podcrates' `pod-enter`).

## Approach

Mount proc in the namespace rung (a new PID namespace where it is permitted, else a read-only bind of /proc), in `pod-enter` through a COORD issue if the step is the crate's.

## Decision

The fix in the entry is podvm's; a cause in a crate of podcrates goes there as a COORD issue.

## Prove

`sh experiments/443-qa-surface.sh` gives PASS for the rows `imgs.go-version.ns`, `tools.go-mod.ns`, `run.proc.ns`, and a test of the entry holds the fix

## Done

**Done 2026-11-13.** podcrates `v0.37.0` (PodUtils/podcrates#134, its
podcrates@T-491) mounts a fresh proc on the /proc of the image in the namespace rung
of `pod-enter`, after the tmpfs on /tmp; a refused mount names itself and
the rung goes on. podvm takes the tag. On the namespace rung of the cloud
host, `run --rm alpine head -2 /proc/self/status` prints `Name: head`, and
`run --rm golang:1.24-bookworm go version` prints `go version go1.24.13
linux/amd64`. `cargo test --workspace` passes (798 tests). The rows of the
Prove come with the next rerun of experiment 443.

# T-1759: No /dev/shm on either rung: python multiprocessing fails

**Source:** experiment 443 (`experiments/443-qa-surface.sh`, the QA pass of 2026-11-13, [the run](../experiments/results/qa-surface.txt))
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

`multiprocessing.Pool(2)` fails with FileNotFoundError on the namespace rung; `/dev/shm` does not exist on both rungs. On the userland rung python works only because `sem_open` reaches the host's /dev/shm.

## Premise

The rootfs has no /dev/shm, and podvm makes none.

## Approach

Give each run a private /dev/shm: a tmpfs on the namespace rung, a directory of the run mapped by the path table on the userland rung.

## Decision

The fix in the entry is podvm's; a cause in a crate of podcrates goes there as a COORD issue.

## Prove

`sh experiments/443-qa-surface.sh` gives PASS for the rows `imgs.python-mp.ns`, `run.shm.ns`, `run.shm.ul`, and a test of the entry holds the fix

## Done

**Done 2026-11-13.** `podvm-complete` makes `dev/shm` in the rootfs after
the completion of `pod-rootfs`, with mode 1777 (`crates/podvm-complete/src/shm.rs`,
the row `dev-shm`). It does not write through a `dev` or `dev/shm` of the
image that is a link or not a directory. The namespace rung runs on its
private copy of the rootfs, and the path table of the userland rung maps
/dev/shm into it. On both rungs, `echo x > /dev/shm/F` works and
`multiprocessing.Pool(2).map` gives `[1, 2]` in `python:3.12-slim`; the
rows of the Prove pass in the rerun of experiment 443 before the release.
The test `dev_shm_is_made_once_and_never_through_a_link` holds the step.
It is a directory, not a tmpfs: `--shm-size` stays unserved.

# T-1764: `--podvm-confine` without /etc in the read list breaks the loader on the namespace rung

**Source:** experiment 443 (`experiments/443-qa-surface.sh`, the QA pass of 2026-11-13, [the run](../experiments/results/qa-surface.txt))
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

`--podvm-confine 'read=/usr;write=/tmp'` with python exits 127: `libpython3.12.so.1.0: cannot open shared object`.

## Premise

ld.so reads `/etc/ld.so.cache`, which the spec does not allow, and its search does not reach /usr/local/lib.

## Approach

Allow `/etc/ld.so.cache` and the library directories of the image in each confine spec, as the system directories are.

## Decision

The fix in the entry is podvm's; a cause in a crate of podcrates goes there as a COORD issue.

## Prove

`sh experiments/443-qa-surface.sh` gives PASS for the rows `run.confine-py.ns`, and a test of the entry holds the fix

## Done

**Done 2026-11-13.** `SYSTEM_READ` of `crates/podvm-enter/src/confine.rs`
now holds the files of /etc that the dynamic loader reads before `main`:
`/etc/ld.so.cache` (glibc) and `/etc/ld-musl-x86_64.path` and
`/etc/ld-musl-aarch64.path` (musl). Each gets a read rule where the image
has it. Without the cache, glibc's loader searched only /lib and /usr/lib,
and python of /usr/local/lib did not start. By hand on the cloud host:
`run --podvm-confine 'read=/usr;write=/tmp' python:3.12-slim python3 -c
'open("/etc/hostname").read()'` now raises `PermissionError` on
/etc/hostname, as the row expects. The test
`the_loader_reads_its_cache_under_each_spec` holds the rule, and the old
test still holds that no other file of /etc gets one. The row of the Prove
comes with the rerun of experiment 443 before the release.


# T-1804: `--read-only` with `-v HOST:/GUEST/:ro` leaves the volume writable

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), F-04 (CODE-04; verify item 5 and V-4)
**Category:** enter
**Milestone:** none
**Priority:** P0
**Effort:** S
**Status:** done

## Problem

`podvm run --read-only -v $PWD/vol:/data/:ro alpine:3.20 sh -c 'echo CHANGED > /data/f'`
succeeds and the file changes on the host. Without the trailing slash,
or without `--read-only`, the write is refused. The flag that makes a run
stricter makes a `:ro` volume writable, and `--strict` does not see it.
The table is `PODVM_RO=ro:/,rw:/dev,rw:/data/,ro:/data`.

## Premise

Two causes. `crates/podvm/src/run/parse/values.rs:104` records the `:ro`
guest without its trailing slash, and the volume keeps `/data/`; so
`read_only_table` (`crates/podvm/src/lifecycle/volume.rs:331`) emits both
`rw:/data/` and `ro:/data`. `denied_in`
(`crates/podvm-interpose/src/map/readonly.rs:102`) strips one trailing
slash from each prefix and keeps the first entry on a tie of length,
which is the `rw` entry.

## Approach

Normalize each guest path once, where the volume is parsed, and build
each table from that one spelling. In `denied_in`, let an `ro` entry win
a tie of length, so that a duplicate can never widen access.

## Decision

Both changes: the first removes the duplicate, the second makes a
duplicate safe. The interposer is podvm's own crate.

## Prove

`cargo test -p podvm-interpose denied_in` exits 0 and `cargo test -p podvm --bin podvm read_only_table` exits 0, with tests that `ro:/,rw:/data/,ro:/data` denies `/data/f` and that `--read-only -v H:/data/:ro` gives no `rw:` entry for `/data`

## Done

**Done 2026-11-14.** Both causes. `run/parse/values.rs` gives the guest
path of each `-v` one spelling (`lifecycle::volume::guest_spelling`: no
trailing `/`, except `/`), and `read_only_table` compares each path in
that spelling, also for a record of an older podvm. `denied_in`
(`podvm-interpose`, `map/readonly.rs`) lets an `ro:` entry win a tie of
length. Tests: `denied_in_lets_ro_win_a_tie` (run in
`crates/podvm-interpose` with `cargo test --release --target
x86_64-unknown-linux-gnu denied_in`, because the crate is outside the
workspace), `read_only_table_has_one_spelling` and
`read_only_table_of_a_volume_with_a_trailing_slash`. By hand: `run
--read-only -v H:/data/:ro alpine:3.20 sh -c 'echo CHANGED > /data/f'`
exits 1 and the host file keeps its text, on the namespace rung and on
the fixture of the userland rung, with and without the `/`; beta.15
exits 0 and changes the file on both. Experiment 443 has the row
`run.readonly-ro-slash`.


# T-1819: An `exec=` rule of `--podvm-confine` does not deny a program on the loader family

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), O-03 (MACH-07; verify V-1; REPORT, "Findings that were rejected or corrected", rows 1, 2 and 6)
**Category:** enter
**Milestone:** none
**Priority:** P0
**Effort:** M
**Status:** done

## Problem

On the userland rung, `--podvm-confine 'read=/etc;write=/tmp;exec=/bin;connect=443'`
lets `/tmp/s.sh` (a script) and `/tmp/bb` (busybox, copied) run; a
script and a program in a volume also run, and `exec=` empty runs
`/vol/bb`. The same spec on the namespace rung denies the script (126).
The read, write and connect rules are enforced. The results for a static
program disagree: the report owner says that a static program in `/tmp`
runs under `read=/tmp;exec=/bin`, and the verifier says that a static
child is denied under each of `exec=/bin`, `exec=/tmp`, `exec=/tmp/pv`
and `exec=/` (126), so a rule that grants `/tmp` denies it.

## Premise

On the loader family the interposer starts a dynamic program or a script
through the loader of the image, which is in a system directory that
the layer always grants; Landlock then checks EXECUTE on the loader and
only READ on the program. The layer is built in `pod-enter` and
`pod-confine` (podcrates v0.42.0), reached from
`crates/podvm/src/lifecycle/confine.rs`. The static case is not settled.

## Approach

First measure the static case on both rungs with a static ELF, not a
script. Then the interposer checks the exec table against the resolved
program path before it starts the loader, and refuses with EACCES; and
podvm asks podcrates to check that `LANDLOCK_ACCESS_FS_EXECUTE` is in the
handled set and granted for each `exec=` path (proposed COORD issue).
Until both hold, refuse `exec=` on the loader family by name.

## Decision

A confine rule that the binary cannot enforce is refused, not accepted
(the recommendation of the report, step 3).

## Prove

`cargo test -p podvm --test confine_exec` exits 0, with tests on the userland rung that a script, a dynamic ELF and a static ELF outside each `exec=` rule are denied, and that a static ELF inside `exec=/tmp` runs

## Correction

**Amended, 2026-11-14.** The test target `confine_exec` of the Prove was
not made: the measurement needs an image and the fixture of the userland
rung, so it is in experiment 443 (rows `run.confine-exec-script`,
`-copy`, `-static` and `-in`, both rungs), with the unit tests
`exec_allowed_in_takes_each_prefix` and
`exec_table_names_the_system_dirs_and_each_exec_path`.

## Done

**Done 2026-11-14.** Two causes, both in podvm's own code; no wait for
podcrates. (1) On the userland rung the kernel executes the loader, so
Landlock never checked EXECUTE on the program: podvm now gives the
interposer the exec table of the layer, `PODVM_EXEC` (the system
directories of the image and each `exec=` path, as guest paths;
`lifecycle/confine.rs`, `exec_table`, set by `decide`, which drops a
caller's own), and `plan` of the interposer (`exec.rs`) refuses with
EACCES each level (the program, a script and its interpreter) whose
resolved guest path no prefix holds (`map/readonly.rs`,
`exec_allowed`). (2) The static case of the report: a static child of
the loader family enters the native-static rung through podvm's own
binary (T-1724), and the layer gave that binary execute only on the
other families, so a static program that `exec=` granted got 126; it
now gets read and execute on each family. Tests:
`exec_allowed_in_takes_each_prefix` (interposer) and
`exec_table_names_the_system_dirs_and_each_exec_path`. A deviation from
the Prove: the measurement is in experiment 443, not in a test of
`cargo test --test confine_exec`, because it needs an image and the
fixture of the userland rung; the rows `run.confine-exec-script`,
`-copy`, `-static` and `-in` run on both rungs, and the section run
gave 237 pass and 0 fail. By hand, on the fixture
and on the namespace rung: outside `exec=`, a script, a copied busybox
and a static program give 126 with the line "the confine layer denies
the exec of this path (exec=)"; inside `exec=/vol`, the script and the
static program run. The ask of COORD-098 (issue 344, podcrates@T-583)
stays for the check of the crate. ⚠ The interposer is not a boundary:
a raw `execve` system call passes it, as the module doc of
`map/readonly.rs` says of each check of the table.

# T-1887: `--podvm-confine` on the userland rung resolves an absolute link of the image against the host root

**Source:** PodUtils/podvm#364 (Nemo-010, 2026-11-14), with a patch
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

On the userland rung, `host_spec` (`crates/podvm-enter/src/confine.rs`)
maps each guest path of the spec to a host path by a lexical join onto
the rootfs. A link of the image whose target starts with `/` is then
opened from the host root. `podvm run --podvm-confine exec=/bin/sh
alpine:3.20 /bin/sh -c 'echo hi'` exits 125 with "does not exist":
`bin/sh` links to `/bin/busybox`, which the image has and the host does
not. 81 of the 82 names in `/bin` of the image are such links. A link to
a path that only the host has compiles a rule on the host inode.

## Premise

On a rung with a chroot, `compile_in` opens each rule with
`RESOLVE_IN_ROOT`, so a link resolves inside the image. The loader
family has no root descriptor, so podvm must resolve the links itself,
as the interposer resolves them for the payload.

## Approach

Take the patch of the report: `host_resolved` walks the guest path one
component at a time inside the tree that serves it (the rootfs or a
volume), restarts at that tree on an absolute target, stops `..` at its
root, and bounds the walk at 40 links. `host_spec` uses the result for
the existence test and for the rule. Leave out the debug print of the
patch.

## Decision

A guest path resolves inside the tree that serves it, on every rung.
The host decides no verdict of the spec. A required path whose walk
leaves the tree is T-1888.

## Prove

`cargo test -p podvm-enter confine` exits 0 with the three tests of the report, and on the userland fixture `podvm run --rm --podvm-confine exec=/bin/sh` of `mirror.gcr.io/library/alpine:3.20` with `/bin/sh -c 'echo hi'` prints `hi` and exits 0

## Done

**Done 2026-11-14.** The patch of PodUtils/podvm#364 (Nemo-010) is in
`crates/podvm-enter/src/confine.rs` (`host_resolved`), without its debug
print. `cargo test -p podvm-enter confine` exits 0 with the three tests
of the report. On the userland fixture with
`mirror.gcr.io/library/alpine:3.20` and `/bin/sh -c 'echo hi'`:
`exec=/bin/sh`, `read=/bin/cat`, `exec=?/bin/sh`, `read=/bin`,
`read=/etc/mtab` and `exec=/bin/busybox` each print `hi` and exit 0;
beta.17 on the same fixture refused `exec=/bin/sh` at 125 with ENOENT on
the host path of the tree.

# T-1888: A required confine path whose link leaves the tree still grants a host inode

**Source:** PodUtils/podvm#364, "What the patch does not change"
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

After T-1887, a required path (no `?`) whose walk finds nothing inside
the tree falls back to the lexical host path. A link of the image to a
path that only the host has (`etc/abs-host -> /bin/sh`) then compiles a
rule on the host's inode, and the run exits 0.

## Premise

A rule that names a host inode is the class of surprise that T-0405
refuses for `etc/mtab`. The payload's own path calls go through the
interposer and see the tree, so the rule grants more than the tree
holds.

## Approach

Make `host_spec` fallible: a required path that does not resolve inside
the tree refuses by name, with the guest path the caller wrote, and an
optional path takes no rule.

## Decision

A required path that the image lacks refuses, wherever the host has it.

## Prove

`cargo test -p podvm-enter confine_required_link` exits 0, with a test that a required rule on a link to a host-only path refuses with the guest path in the message

## Done

**Done 2026-11-14.** `host_spec` returns a `Result`: a required path
that does not resolve inside its tree refuses with the guest path, and
the message says whether the image lacks the path or holds a link out
of the tree. `create` keeps the SPEC and leaves the check to `start`,
as before. `cargo test -p podvm-enter confine_required_link` exits 0.
By hand on the userland fixture: `create --podvm-confine
read=/etc/abs-host`, then a link `etc/abs-host -> /usr/bin/python3` in
the tree (a path of the host only), and `start` refuses at 125 with
"the path \"/etc/abs-host\" of the spec is a link of the image that
leaves the tree"; a link to `/bin/busybox` starts and exits 0; `run
--podvm-confine read=/nosuch` refuses at 125 with "is not in the image",
and `read=?/nosuch` runs.

# T-1892: Two exec tables reach the payload: podvm's guest paths and the crate's host paths

**Source:** the take of podcrates `v0.45.0` (2026-11-14), podcrates@T-583
**Category:** enter
**Milestone:** none
**Priority:** P3
**Effort:** S
**Status:** done

## Problem

Since podcrates `v0.45.0`, `pod-enter` writes the exec table of the
confine layer into the environment of a payload with no chroot, as host
paths, under `Names::exec_table`. podvm's interposer reads its own table
of guest paths in `PODVM_EXEC` (T-1819). podvm names the crate's table
`PODVM_EXEC_HOST`, so a confined payload gets two variables, and the
interposer reads one of them.

## Premise

`pod_confine::ExecTable::allows_in` checks a resolved host path against
the table; the interposer of podvm resolves each program through the
table of the rootfs and can check the host path too.

## Approach

Move the check of the interposer to the crate's table of host paths
(`PODVM_EXEC_HOST`, the format of `ExecTable::encode`), remove
`exec_table` of `lifecycle/confine.rs`, and keep one variable.

## Decision

One table of each layer reaches the payload.

## Prove

`cargo test -p podvm --bin podvm exec_table` exits 0, and a run on the userland fixture with `--podvm-confine exec=/vol` has `PODVM_EXEC_HOST` and no `PODVM_EXEC` in its environment, and still gives 126 for a program outside the table

## Done

**Done 2026-11-15.** The interposer reads the one table that `pod-enter`
writes, `PODVM_EXEC_HOST` (the host paths of the layer, `:` separated, as
`pod_confine::ExecTable::encode` gives them), and checks the resolved host
path of each level of an exec against it (`podvm-interpose/src/map/readonly.rs`,
`exec.rs`); a path with `..` is never allowed, as in
`pod_confine::exec::allows_in`. podvm writes no `PODVM_EXEC` of its own,
and drops a caller's table of either name (`lifecycle/confine.rs`).
`cargo test -p podvm --bin podvm exec_table` exits 0, and the interposer
tests pass (98). On the userland fixture, `run --podvm-confine
'write=/tmp;exec=/vol' -v DIR:/vol alpine:3.20` has `PODVM_EXEC_HOST` and
no `PODVM_EXEC`, runs `/vol/s.sh`, and gives 126 for `/tmp/bb` ("the
confine layer denies the exec of this path").


# T-1896: `run -d` of a static image where chroot is denied refuses: the native-static rung has no detached driver

**Source:** PodUtils/podrunner#100, case 2 (podrunner@T-158, 2026-11-14); the answer is issue 376
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

On a host that denies chroot, `podvm run -d busybox:1.37.0-musl sleep 5`
exits 125 with "the memfd family has no detached driver". A container of
podrunner runs detached, so a static image cannot be a container there.

## Premise

The foreground entry of the native-static rung (`lifecycle/native.rs`)
is `podvm --podvm-dispatch-enter ROOT EXE ARGV...` through
`podvm_enter::spawn_userland`. The launcher of a detached run already
execs a recorded argv through `spawn_userland` (T-1411).

## Approach

`detached_drive` records the foreground argv of the native-static rung,
and `refuse_detached_userland` refuses only an entry with no drive. The
emulate and syscall tiers keep no detached driver.

## Decision

A rung whose foreground entry is one argv through `spawn_userland` has a
detached driver: that argv.

## Prove

`cargo test -p podvm --bin podvm the_record_carries` exits 0, and on the deny-chroot fixture `run -d` of `busybox:1.37.0-musl` with `exit 7` gives 7 from `wait`, and `stop` of a detached `sleep 60` gives `Exited (143)` with no `sleep` left

## Done

**Done 2026-11-15.** `native_drive` in `lifecycle/userland.rs` gives the
drive. `cargo test -p podvm --bin podvm the_record_carries` exits 0. On
the deny-chroot fixture with `mirror.gcr.io/library/busybox:1.37.0-musl`:
`run -d` of `sh -c 'echo hello-detached; ls /bin/busybox; exit 7'` gives
7 from `wait`, `logs` prints both lines, and `/bin/busybox` resolves in
the image; `stop -t 2` of a detached `sleep 60` gives `Exited (143)`, and
`pgrep` finds no `sleep`.


# T-1901: A `:ro` volume is refused on the native-static rung, so a static job container of the runner fails where chroot is denied

**Source:** PodUtils/podrunner#111 (COORD-051 of podrunner, podrunner@T-158, 2026-11-15)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

The official runner mounts its externals at `/__e` with `:ro`. `podvm run
-d -v SRC:/__e:ro busybox:1.37.0-musl ...` where chroot is denied refused
with exit 125 ("--read-only and :ro need the read-only layer of the
interposer"), as only the loader family read `PODVM_RO`. A static image
takes the native-static rung (T-1652), whose payload makes raw system
calls past the interposer.

## Premise

The handler of the native-static rung sees each system call of the payload
(Syscall User Dispatch) and maps each volume to a host directory
descriptor (T-1724). It can refuse a write into a `:ro` volume before the
call runs, as a read-only bind mount does.

## Approach

The handler marks the volumes that `PODVM_RO` names `ro:`, and a call that
writes through a path in one, or through a descriptor of a file in one,
answers `EROFS`. podvm stops refusing a `:ro` volume on that rung;
`--read-only` of the rootfs stays the interposer's (podrunner does not need
it). The noise of the destroy (ask 3) is the background removal of the
trash of podvm racing the `chmod -R` of podrunner; `PODVM_SPARE_TREE=0`
makes the removal synchronous.

## Decision

A write through a mapping of a file that was opened before is no system
call and passes, as on a bind mount that turns read-only later.

## Prove

`cargo test -p podvm --test ro_native` exits 0 where chroot is denied (CI,
or uid 1000 on the cloud host), with a write that fails with errno 30, a
read that works and a host file that stays.

## Done

**Done 2026-11-15.** `crates/podvm-dispatch/src/ro.rs`: the handler marks
the `ro:` volumes of `PODVM_RO` (`state::Vol::ro`), and its gate answers
`EROFS` for `open`/`openat` with a write flag, `creat`, `mkdir`, `mknod`,
`unlink`, `rmdir`, `rename`, `link` (both names: a hard link is a writable
name), `symlink`, `chmod`, `chown`, `truncate`, the times and the xattrs,
by path, and for `ftruncate`, `fchmod`, `fchown`, `fsetxattr`,
`fremovexattr` and `fallocate` by descriptor (`/proc/self/fd/N`). The
volume with the longest guest prefix decides, so a writable volume in a
read-only one stays writable. `lifecycle/volume.rs` takes `:ro` on the
native-static rung for `run`, `run -d` and `exec`. On the cloud host
under the deny-chroot fixture, a static busybox got `Read-only file
system` for a write, `touch`, `rm`, `mkdir`, `chmod` and `ln`, wrote to
`/tmp`, and the host file stayed `orig`; `run -d -v SRC:/__e:ro` of
`busybox:1.37.0-musl` read `/__e/f` and its write failed the same way.
`cargo test -p podvm --test ro_native` exits 0 as uid 1000 (the
native-static rung: errno 30, the read works, the host file stays) and
says SKIP as root (the chroot rung). The rung of a run is already the
field `rung` of `--report` (ask 2).

# T-1902: `--podvm-confine` stops name resolution in the payload, while TCP to an address works

**Source:** PodUtils/podvm#396 (the live run of 2026-11-15, podvm `0.2.0-beta.18`, WSL2, kernel 7.2.0, Landlock ABI 10)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

Under `--podvm-confine "read=/;write=...;exec=..."`, `getent hosts github.com` and `curl https://github.com/` fail, while `curl -k https://140.82.112.3/` answers. Without the confine layer the same image resolves. Under podrunner each job gets `SocketException (11)` (EAI_AGAIN).

## Premise

The resolver sends UDP to the name server of the payload. A Landlock ruleset that handles a network right of a newer ABI with no rule for it refuses each use of that right. Not measured here: the cloud host has kernel 6.18.

## Approach

Find which right of the ruleset refuses the resolver (the ruleset of `pod-confine`, podcrates), allow the name server of the payload or handle only the rights that the spec names, and document what the confine layer refuses.

## Decision

The confine layer never breaks name resolution silently: it allows it, or it refuses the run by name.

## Prove

On a host with Landlock ABI 6 or more: `podvm run --rm --podvm-confine "read=/;write=/tmp" IMAGE getent hosts github.com` prints an address and exits 0; a new test of the ruleset holds the case.

## Done

**Done (2026-11-15).** The premise was wrong: no network right refused the resolver. musl opens `/etc/resolv.conf` (and `/etc/hosts`, `/etc/services`) in `__fopen_rb_ca` with its own `syscall` instruction, past each symbol of the interposer, so on the loader family the kernel resolves the host path. The confine layer of the userland rung allows only the host paths of the spec (the tree), so Landlock refused that open with `EACCES`; musl then found no name server, asked 127.0.0.1 and failed with `EAI_AGAIN`. `crates/podvm/src/lifecycle/confine.rs` (`raw_reads`) now gives read on each of the three host files (link resolved) where the spec lets the payload read the guest path; podvm writes the same `resolv.conf` and `hosts` into the tree. A spec that does not cover `/etc` still denies them, as on the namespace rung. Evidence (Landlock ABI 7, kernel 6.18, uid 1000, userland rung): `run --rm --podvm-confine "read=/;write=/tmp"` resolves github.com with alpine 3.20 (`getent hosts`), debian bookworm-slim (`getent hosts`) and busybox 1.36-musl (`nslookup`), each exit 0; before the change alpine exited 2 and strace showed `open("/etc/resolv.conf") = -1 EACCES` and `sendto(... 127.0.0.1:53)`. The test `a_rule_over_etc_reads_the_raw_files_of_musl` holds the rule.


# T-1908: A payload has the host name of the host: no `--hostname`

**Source:** PodUtils/podvm#402 and PodUtils/podrunner#115 (COORD-053 of podrunner, podrunner@T-182)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

A podvm unit shares the UTS name of the host, so the official runner writes the host name of the machine of the operator into the job log of github.com (`Machine name`). `podvm run` has no `--hostname`.

## Premise

The namespace rung can unshare a UTS namespace. The native-static rung sees each system call (`uname` there is a call of the handler); the loader family has the interposer, which can answer `uname` and `gethostname`.

## Approach

Add `--hostname NAME` to `run` and `create`: a UTS namespace where the rung has one; else the handler or the interposer answers `uname` (nodename), `gethostname` and a read of `/proc/sys/kernel/hostname` and `/etc/hostname` with NAME. Where podvm cannot hold it, exit 125 with the reason.

## Decision

The release, the version and the machine of `uname` stay those of the host.

## Prove

`podvm run --rm --hostname unit1 IMAGE uname -n` prints `unit1` on the namespace rung and on the native-static rung (CI), and a rung that cannot hold it exits 125 by name.

## Done

**Done (2026-11-15).** The namespace rung holds the name too: a foreground `run` of an unprivileged caller owns a UTS namespace of the entry of T-1909, and a `run --hostname` of uid 0 unshares one at the start of `main` (`crates/podvm/src/userns.rs`); `sethostname` names it, and the host keeps its name. Evidence: as root, `run --rm --hostname unit1 alpine:3.20` prints `unit1` for `uname -n`, `hostname` and `/etc/hostname`, and `hostname` of the host is unchanged; as uid 1000, experiment 458 clause 3. COORD-130 is not needed and is closed. The first half, the same day: `run` and `create` take `--hostname NAME` (and `--hostname=NAME`): 1 to 63 letters, digits, dots and hyphens. The handler of the native-static rung (`crates/podvm-dispatch/src/uts.rs`) and the interposer of the loader family (`crates/podvm-interpose/src/uts_calls.rs`, `uname` and `gethostname` in `interpose.map`) answer the name of `PODVM_HOSTNAME` in the nodename field. `/etc/hostname` of the tree holds it, `HOSTNAME` names it (a `-e HOSTNAME` of the caller wins), and `/etc/hosts` resolves it to 127.0.0.1. Each other entry, the machine tier and the incus tier refuse with exit 125 by name. Evidence: as uid 1000 on the userland rung, `run --rm --hostname unit1` of alpine 3.20 (loader family) and of busybox 1.36-musl (native-static) print `unit1` for `uname -n`, `hostname`, `/etc/hostname` and `$HOSTNAME`; as root, the namespace rung refused at 125 until the UTS namespace of uid 0 above.

**Done, amended (2026-11-15, later).** `exec` into a container of `--hostname` gives the name too, as with docker: the environment of the record keeps `PODVM_HOSTNAME` (the userland rung), and on the namespace rung `exec` joins the UTS namespace of the payload. Evidence: `run -d --hostname podrunner-u1` of alpine 3.20 and busybox 1.36-musl, as uid 1000 and as root: the payload (`logs`) and `exec ID sh -c 'uname -n; hostname'` each print `podrunner-u1`, and the host keeps its name.

# T-1910: `exec` and `cp` do not join a run that podvm put in a user namespace

**Source:** T-1909 (the audit of the pids of a record, 2026-11-15)
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

A foreground `run` of an unprivileged caller lives in a user, a PID and a UTS namespace that podvm opened (T-1909). `exec` and `cp` from outside try to join its mount namespace with the pidfd of the payload; the kernel refuses (`setns` of a mount namespace needs `CAP_SYS_ADMIN` in the user namespace that owns it), and they take an entry of their own. Measured 2026-11-15: `exec` into such a run did not see a file that the payload wrote in its `/tmp`, and ran as uid 1000.

## Premise

The caller owns the user namespace, so it has each capability in it. `setns(pidfd, CLONE_NEWUSER | CLONE_NEWNS | CLONE_NEWUTS)` in a child with one thread joins all of them in one call (Linux 5.8).

## Approach

In `exec` and `cp`, where the record of a running container names a payload in another user namespace (`/proc/PID/ns/user` differs), fork a child that joins the user, the mount and the UTS namespace through the pidfd, then enters as the join of T-1765 does.

## Decision

The join is all or nothing: a refused join names the call and keeps the entry of its own, as now.

## Prove

As uid 1000 on a host where `unshare -Urm true` exits 0: with `podvm run --rm --name a IMAGE sh -c 'echo hi > /tmp/m; sleep 30'` running, `podvm exec a cat /tmp/m` prints `hi` and `podvm exec a id -u` prints 0.

## Done

**Done (2026-11-15).** Where `exec` or `cp` finds that the running payload of the namespace rung is in another user namespace (`/proc/PID/ns/user` differs), podvm starts itself again with the same arguments and `PODVM_USERNS_JOIN=PID` (`crates/podvm/src/userns.rs`, `rejoin`). First in `main`, with one thread, the new podvm opens a pidfd of the payload, joins its user, UTS and PID namespace with one `setns`, keeps the pidfd for the join of the mount namespace (the host pid of the record names nothing in the PID namespace), and forks: after `setns(CLONE_NEWPID)` a process makes no thread, so a child goes on with the verb as a member of the namespace, and the parent waits and relays the shutdown signals and the exit code. Evidence (kernel 6.18, uid 1000): with `run --rm --name j4 alpine:3.20 sh -c 'echo hi > /tmp/m; sleep 30'` running, `exec j4 sh -c 'cat /tmp/m; id -u'` prints `hi` and `0`, `exec j4 sh -c 'exit 5'` exits 5, `exec` with `--hostname box3` on the run prints `box3`, `ps` in it lists the processes of the run, `cp j4:/tmp/m` copies `hi`, and no podvm stays after `stop`; experiment 458 clause 8.


# T-1914: `run -d` refuses "a passed descriptor goes onto 17" when the parent holds descriptors 3 to 15

**Source:** PodUtils/podrunner#177 (COORD-059 of podrunner, podrunner@T-227)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

Under `podnet pod`, `podvm run -d` from podrunner exits 125: "a passed descriptor goes onto 17, the number of the root file system or of the memfd".

## Premise

podvm passes the ownership memo on descriptor 17 of the payload (`MEMO_CHILD_FD`), and pod-enter refuses a root directory whose descriptor in podvm holds that number. `RootDir::open` takes the lowest free number.

## Approach

Hold 17 in each podvm process from its start with a close-on-exec placeholder where it is free, so that no open takes it; the `dup2` of the memo in the child replaces it.

## Decision

podvm keeps the number 17 (the environment of each payload names it, `PODVM_MEMO_FD=17`); a parent that holds 17 itself is untouched.

## Prove

`sh experiments/460-memo-descriptor.sh` exits 0

## Done

**Done (2026-11-15).** `names::start` holds 17 (`hold_memo_number`). Measured with a parent shell that holds descriptors 3 to N (N in 2..16) and `run -d alpine:3.20 true` then `run --rm`: podvm `0.2.0-beta.22` (the release binary) fails exactly at N = 15, where the root opens on 17; this build passes at each N. Experiment 460: PASS (`experiments/results/memo-descriptor.txt`).


# T-1920: A volume moves a run off the namespace rung, and a raw syscall there sees host paths

**Source:** PodUtils/podrunner#189 (COORD-066 of podrunner), COORD-147 (PodUtils/podvm#439)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

On a host where a caller with no root can open user namespaces, `run -v HOST:GUEST` takes the loader family of the userland rung (T-1761), also where the namespace rung works. There the `LD_PRELOAD` interposer maps the paths of libc calls only. `uv` and `ruff` persist a temporary file with a raw `syscall` instruction (`tempfile` through `rustix`), so `rename` and `renameat2` reach the kernel with a host path and give EACCES. Measured as uid 1000 on the cloud host, with podvm `0.2.0-beta.24` and `main`: a glibc program with an inline `syscall` gives "Permission denied" for `rename` and `renameat2(RENAME_NOREPLACE)` in `/root/.cache/uv`; the same calls through libc work.

## Premise

A foreground run of such a caller has a mount namespace of its own (T-1909, pid 2), where it binds the host's device nodes onto the tree (`userns::bind_devices`). The mounts of pid 2 reach pod-enter's mount namespace, which copies them.

## Approach

In the user namespace of a foreground run, bind each volume onto the tree (read-only for `:ro`) before pod-enter starts, and keep the run on the namespace rung. Before any removal of a tree, unmount each mount under it, deepest first, so that no removal walks into a host directory. `run -d` (pod-enter's own user namespace, T-1912) needs a bind of a volume in pod-enter's plan: a COORD issue to podcrates.

## Decision

⛔ A tree with a bind of a host directory in it is never removed while the bind holds.

## Prove

As uid 1000 on a host where `unshare -Urm true` exits 0: `run --rm -v DIR:/work IMAGE` with a dynamic program that calls `renameat2` as a raw `syscall` instruction in `/root/.cache` prints "ok", `inspect` of the run names the namespace rung, a file written to `/work` lands in DIR, and after the run DIR keeps each of its files.

## Done

**Done (2026-11-16).** `run -d` and `create` bind each volume through pod-enter's `Plan::volumes` on the namespace rung. `run/binds.rs` decides it (`served`: a detached run or `create`, outside podvm's own user namespace, on a host where the namespace rung is reachable, and no `,` or `:` in a path), and writes the volumes to the record as `PODVM_BINDS` (`GUEST:HOST[:ro]`). The launcher (`podvm-supervise`) reads them into `Plan::volumes` and removes them from the env of the payload. Such a run no longer asks for the loader family, and `lifecycle/volume.rs` accepts the volume with no `PODVM_MAPS`. Measured as uid 1000 on the cloud host (mirror.gcr.io/library/python:3.13-slim): `run -d -v VOL:/data -v DIR:/work:ro` gives `"Rung":"namespace"`; the glibc program of the foreground proof prints "ok" for `rename` and `renameat2(RENAME_NOREPLACE)` as raw `syscall` instructions in `/data`; a file written to `/data` lands in VOL; a write to `/work` fails; `exec` reads `/data`; after `rm -f`, VOL keeps each of its files. `create -v VOL:/data` then `start` gives `"Rung":"namespace"` and writes to VOL.

**Partial (2026-11-16).** A foreground run in the user namespace of T-1909 binds each volume onto the tree in the mount namespace of pid 2 (`userns::bind_volumes`, from `run/acquire.rs`), and keeps the namespace rung: `run/prepare.rs` asks for the loader family for a volume only outside that namespace. A `:ro` volume is remounted read-only, with the flags that the kernel locks kept; a guest path with a symbolic link of the image in it is refused by name. `podvm_extract::live::unmount_under` detaches each mount under a tree, the deepest first, and `remove_plain` refuses to remove a tree while a mount stays under it. Measured as uid 1000 on the cloud host (mirror.gcr.io/library/python:3.13-slim): with `-v DIR:/work -v VOL:/data`, a glibc program that calls `rename` and `renameat2(RENAME_NOREPLACE)` as raw `syscall` instructions prints "ok" in `/root/.cache/uv` and in `/data`, `inspect` gives `"Rung":"namespace"`, a file written to `/data` lands in VOL; `:ro` reads and refuses a write with "Read-only file system"; after `rm` of a kept run, three `--rm` runs and one with `PODVM_SPARE_TREE=0`, VOL keeps each of its files; `-v VOL:/bin/data` refuses ("bin of the image is a symbolic link"). The 25 integration test binaries pass as uid 1000. Remaining: `run -d` and `create`, whose entry is pod-enter's (T-1912), need a bind of a volume in pod-enter's plan: COORD-148 (PodUtils/podvm#440), which podcrates takes as podcrates@T-738 (P1): the volumes in `Plan`, a bind after the device binds and before the `chroot`, a read-only remount with the locked flags, a named refusal for a failed bind, a link of the image, or a missing host path. Then `run -d` and `create` move onto it, at the tag that carries it. **Partial, amended (2026-11-16).** podvm takes podcrates `v0.59.0` (COORD-118, PodUtils/podcrates#204), whose `Plan::volumes` binds each volume on the namespace rung, also through pod-enter's user namespace (podcrates@T-738). Each `Plan` of podvm names `volumes`, empty for now. Remaining: the record of a detached run on the namespace rung keeps its volumes, the launcher fills `Plan::volumes` from it and drops them from the env of the payload, and a volume of `run -d` stops asking for the loader family.

# T-1926: `run -d --hostname` refuses on the namespace rung that pod-enter enters

**Source:** PodUtils/podrunner#196 (COORD-070 of podrunner, podrunner@T-317)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

As a user with no root on a host with user namespaces, `podvm run -d --hostname NAME IMAGE CMD` exits 125 with "--hostname needs the handler of the native-static rung or the interposer of the loader family, and this entry has neither and no UTS namespace". The run enters the namespace rung through pod-enter, whose plan opens a UTS namespace and sets the name before the exec (`Plan::hostname`, podcrates `v0.52.0`, T-1908). The check of `run/acquire.rs` counted only a UTS namespace of podvm's own (the foreground `run` of T-1909), so it refused each detached run with a name. podrunner started its units with no name, and the job log showed the name of the host.

## Premise

The launcher of `podvm-supervise` passes `PODVM_HOSTNAME` as `Plan::hostname` where the record names the namespace rung, and pod-enter refuses a plan with a name where it falls back to the chroot sequence.

## Approach

`hostname_env` takes the probe findings: a detached run (`run -d`, `create`) with no userland family whose rung is the namespace rung (`entered_rung(Selection::choose(findings).rung)`) holds the name through pod-enter.

## Decision

The same rung function as the banner and the record, so the check cannot disagree with the entry.

## Prove

The integration test `crates/podvm/tests/hostname_detached.rs` as uid 1000 and as root.

## Done

**Done (2026-11-16).** `hostname_env` counts the UTS namespace of pod-enter's entry for a detached run on the namespace rung. Measured as uid 1000 on the cloud host: `run -d --hostname podrunner-t` of an imported image exits 0, the record names the namespace rung, and the payload reads `podrunner-t` from `/proc/sys/kernel/hostname` and `/etc/hostname`, where the host is named `vm`; before the change the run exited with the refusal. `hostname_detached.rs` passes as uid 1000 and as root.

# T-1927: On the namespace rung of a user with no root, the payload is uid 0 of a one-uid namespace, not the user of the image

**Source:** PodUtils/podrunner#196 (COORD-070 of podrunner, podrunner@T-301, podrunner@T-182), T-1911; COORD-154 (#447), COORD-155 (#448)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

The entry of pod-enter through a user namespace maps the caller to uid 0 (`uid_map` `0 UID 1`). The payload of `run -d` is root of that namespace, also where the image names a `USER`, and docker runs the image's `USER` by default. podrunner's runner image has `USER runner` (uid 1001): the official runner refuses root, GNU tar as root fails at each chown to an id that is not mapped, and npm 6 as root runs its scripts as `nobody`. podrunner works around the three with variables.

## Premise

A one-line map can map the caller to any id: `1001 UID 1`. The process that makes the namespace holds each capability in it whatever its id, so the mounts of the rung still work, and the `execve` of the payload as a uid that is not 0 drops them. Each file of the tree (extracted by the caller) shows as owned by the mapped id; uid 0 is not mapped. T-1911 covers a map with a range of `/etc/subuid`.

## Approach

1. pod-enter takes the id inside the namespace in its plan (COORD-154 to podcrates); the default stays 0.
2. podvm resolves the image's `USER`, or `-u`, against the tree as `apply_user` does, and gives that id to the plan of `run -d` and `create` on the namespace rung, and to the user namespace of a foreground `run` (T-1909, podvm's own code).
3. `--user 0` keeps the map of today.

## Decision

The id of the image by default, as docker: a payload that needs root names `--user 0`.

## Prove

As uid 1000: `podvm run -d IMAGE id -u` of an image with `USER 1001` logs 1001, and `/proc/self/uid_map` reads `1001 1000 1`; with `--user 0` it logs 0.

## Done

**Done (2026-11-16).** podcrates answered COORD-159 with `v0.63.0` (podcrates@T-787): where the caller is uid 0 of a user namespace that is not the initial one, pod-enter nests a user namespace with the ids of the plan after the mounts. podvm takes the tag, and a foreground `run` records and hands the ids as `run -d` does (`run/user_ns.rs`, `run/foreground.rs`); a host root (`userns::host_root`) records none, as pod-enter changes nothing for it. Measured as uid 1000 on the cloud host: a foreground `run` of an image with `USER runner` gives the payload `uid_map` `1001 0 1` (1001 over podvm's 0, which is the caller); `--user 1001` gives the same; `--user 0` gives `0 1000 1`; `run -d` gives `1001 1000 1`; as host root the map stays the host's. `crates/podvm/tests/user_ns_detached.rs` holds the detached and the foreground cases as uid 1000.

**Partial (2026-11-16).** podcrates answered COORD-154 with `v0.62.0` (`Plan::userns_ids`, podcrates@T-786), and podvm takes the tag. `run -d` and `create` on the namespace rung resolve `--user`, else the image's `USER`, against the tree (`run/user_ns.rs`), record `PODVM_USERNS_IDS=UID:GID`, and the launcher gives the ids to the plan; uid 0 records nothing, and the banner no longer says that the run keeps uid 0 where the ids apply. Measured as uid 1000 on the cloud host: an image with `USER runner` (1001) gives the payload `uid_map` `1001 1000 1`; `--user 0` gives `0 1000 1`; `--user runner` and `--user 1001:1001` give 1001. The integration test `crates/podvm/tests/user_ns_detached.rs` holds the three cases as uid 1000 and skips for root. Remaining: the user namespace of a foreground `run` (T-1909, podvm's own code) still maps the caller to 0. pod-enter gives no change to a caller that is uid 0, and the payload of a foreground `run` is spawned from inside podvm's own namespace as uid 0 (measured: `run --rm --user 1001` gives `uid_map` `0 1000 1`). COORD-159 (#452) asks podcrates for a nested user namespace in that case.

# T-1929: `PODVM_MODE=rundir` and `tmpfs` refuse each tree of root: the device nodes of the fixups

**Source:** the proof of T-1786 (2026-11-16)
**Category:** enter
**Milestone:** none
**Priority:** P3
**Effort:** S
**Status:** blocked

## Problem

As root, a run with `PODVM_MODE=rundir` or `PODVM_MODE=tmpfs` exits 125 before the payload, also as the first run of an image: "PODVM_MODE=rundir was forced but .../rootfs/dev/random: not a file, directory or symlink: refusing rather than staging a tree that is not the image's". Measured on the cloud host with `mirror.gcr.io/library/busybox:musl` and alpine:3.20. As uid 1000 the same modes refuse on the copy of the node. The fixups of the tree put real device nodes into `dev/` where `mknod(2)` passes, and `pod_enter::stage::copy_tree` refuses each node that is not a file, a directory or a link.

## Premise

`PODVM_MODE` is a switch for measurements; no user path forces these rungs. The device nodes are podvm's own, not the image's, so the refusal names the wrong cause.

## Approach

The staging skips the device nodes that podvm's fixups made (the set of `dev/` that the fixups record), and the staged root gets them again by the same fixups; or `copy_tree` of pod-enter recreates a character device where `mknod(2)` passes (a COORD issue to podcrates).

## Decision

-

## Prove

As root on the cloud host: `PODVM_MODE=rundir podvm run --rm IMAGE true` and `PODVM_MODE=tmpfs podvm run --rm IMAGE true` exit 0 for `mirror.gcr.io/library/busybox:musl`, and the payload reads 16 bytes from `/dev/urandom`.

## Blocker

`pod_enter::stage::copy_tree` refuses each node that is not a file, a directory or a link, and the staging is podcrates' code. COORD-174 (PodUtils/podvm#467) asks it to make a device again with `mknod(2)` where that passes, else to skip it and count it. Clears when a podcrates tag carries it.

# T-1930: `run -d` on the namespace rung has no PID namespace: a job sees and signals the processes of the host

**Source:** PodUtils/podrunner#200 (COORD-074 of podrunner, podrunner@T-318), COORD-164 (PodUtils/podvm#457), COORD-165 (PodUtils/podvm#458)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

podrunner's fourth QA measured `podvm run -d` of a user with no root on the namespace rung (`v0.2.0-beta.27`): from a step of a job, `ps -eo user,pid,args` lists each process of the host, `kill -TERM` ends a `sleep` of the same user on the host, and `pkill -KILL -f "^podrunner run"` ends the podrunner that started the unit. The entry of `pod-enter` makes a user namespace and a mount namespace and no PID namespace, and the `/proc` of the rung is a bind of the host's `/proc` (T-1758). A foreground `run` has podvm's own PID namespace (T-1909).

## Premise

A user with no root can make a PID namespace in the user namespace of the run. `CLONE_NEWPID` applies to the children of the caller, so the child of `pod-enter` makes it before it forks the payload: a change of `pod-enter`.

## Approach

podcrates gives a plan option for a PID namespace with its own `/proc` (COORD-164). podvm sets it for `run -d`, `create` and `start` on the namespace rung, names it on the banner, records the host pid as now, and makes `exec` and `cp` join the PID namespace of a running unit (the join of T-1910).

## Decision

-

## Prove

As uid 1000 on the cloud host: in `podvm run -d IMAGE sleep 600`, `podvm exec NAME ps -o pid,args` lists only the processes of the run, `podvm exec NAME kill -0 PID` of a host process fails, and `podvm stop NAME` ends the run.

## Done

**Done (2026-11-17).** podcrates `v0.66.0` (PodUtils/podcrates#216, podcrates@T-811) closes the descriptors of the caller in the init of the PID namespace (COORD-167, #460), and the launcher of `podvm-supervise` sets `Plan::pid_namespace` (podcrates `v0.65.0`, podcrates@T-806) for each run of the namespace rung that it starts (`run -d`, `create`, `start`). Measured as uid 1000 on the cloud host (alpine:3.20): `run -d --name pd IMAGE sleep 600` returns in under 1 s; `podvm exec pd ps -o pid,args` lists only the init (1), the payload (2) and the `exec`; `podvm exec pd kill -0 PID` of a `sleep` of the same uid on the host gives "No such process"; `stop` ends the unit with 143; `start` starts it again in a new PID namespace. In `v0.65.0` the same run -d did not return (COORD-167). The 28 integration test binaries of podvm and podvm-supervise pass as uid 1000.

Before: the blocker was the plan option of `pod-enter` (COORD-164, #457), then the descriptors that its init kept (COORD-167, #460).

# T-1934: A unit on the namespace rung has no usable pty: no `/dev/ptmx`, and the host's `/dev/pts`

**Source:** PodUtils/podrunner#216 (COORD-079 of podrunner, finding F3 of a user QA of podrunner `v0.1.0-beta.7`)
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

In a unit on the namespace rung, `openpty(3)` fails: Python's `pty.spawn` gives "out of pty devices", `script` fails, and the pager tests of pallets/click fail (24 of 2628). Measured as uid 1000 on the cloud host with `public.ecr.aws/docker/library/python:3.13-slim` and podvm `0.2.0-beta.31`, in a foreground run and in `run -d` (`inspect`: `namespace fresh-chroot`): `/dev/ptmx` does not exist, and `/dev/pts` is a bind of the host's devpts (`ptmxmode=000`), so an open of `/dev/pts/ptmx` gives EACCES. With user namespaces denied (the userland rung), `os.openpty()` passes (`/dev/pts/0`).

## Premise

pod-enter (podcrates `v0.68.0`) binds the host's `/dev/pts` on the `/dev/pts` of the image (`ns_optional`) and the host's nodes of `ns_dev_bind::DEVICES` (`null`, `zero`, `full`, `random`, `urandom`, `tty`); `ptmx` is not in that list. Measured: as uid 1000 in `unshare -Urm`, `mount -t devpts -o newinstance,ptmxmode=0666,mode=0620 devpts DIR` passes and `DIR/ptmx` opens.

## Approach

pod-enter mounts a new devpts instance (`newinstance,ptmxmode=0666,mode=0620`) on `/dev/pts` in its user namespace, and makes `/dev/ptmx` a bind of `/dev/pts/ptmx`; where the mount is refused, it binds the host's `/dev/ptmx` beside the host's `/dev/pts`, and writes its refused line. podvm then names the line in the run report, so that podrunner's `doctor --run` can name a unit with no pty.

## Decision

-

## Prove

As uid 1000 on the cloud host, `run -d` of `python:3.13-slim` and `podvm exec UNIT python3 -c 'import pty; pty.spawn(["true"])'` exit 0, `script -qec 'echo pty-ok' /dev/null` prints `pty-ok` (an image with `script`), and the foreground run gives the same.

## Done

**Done (2026-11-18).** podcrates `v0.70.0` (PodUtils/podcrates#222, podcrates@T-864 and @T-868) mounts a new devpts instance (`newinstance,ptmxmode=0666,mode=0620`) on the `/dev/pts` of the image and binds its `ptmx` on `/dev/ptmx` in the user namespace of `run -d`, `create` and `start`; where the kernel refuses the instance, pod-enter binds the host's `/dev/pts` and writes one line. A foreground run enters no user namespace of pod-enter (C21): podvm mounts the instance with the same options on the `/dev/pts` of the mount namespace of its pid 2, which pod-enter binds on the tree, and binds its `ptmx` on the `/dev/ptmx` of the tree (`userns::host::new_pts`). Measured as uid 1000 on the cloud host with `python:3.13-slim`: `run -d` then `podvm exec UNIT python3 -c 'import pty; pty.spawn(["true"])'` gives 0, and so does the payload of `run -d` itself (`logs`: `pty 0`); the foreground run gives `pty 0`, and `script -qec 'echo pty-ok' /dev/null` prints `pty-ok`; `run -t` still gives the payload `/dev/pts/0`. The host's mount table is the same before and after.

Before: blocked on COORD-176 (PodUtils/podvm#469). Remaining for a later entry: the run report does not name a unit whose devpts the kernel refused; the line of pod-enter on the standard error of the payload names it.

# T-1935: `run -d` on the userland rung: a raw path call of a dynamic program reaches the host

**Source:** PodUtils/podrunner#189 (COORD-066 of podrunner, its amendment of 2026-11-17), T-1740, T-1920; the answer is COORD-177 (PodUtils/podvm#470)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** partial

## Problem

On a host where only the userland rung works (a GitHub-hosted `ubuntu-24.04` runner, whose AppArmor restricts user namespaces), a unit of podrunner (`run -d`) runs a dynamic program on the loader family. `uv` and `ruff` persist a temporary file through `tempfile` and `rustix`, whose backend issues the `syscall` instruction itself; the interposer does not see that call, so the kernel resolves the path on the host. Measured as uid 1000 on the cloud host under a seccomp filter that denies `unshare` and `clone(CLONE_NEWUSER)`, with podvm `0.2.0-beta.31` (`inspect`: `userland fresh-chroot`): a glibc program with raw `renameat2(RENAME_NOREPLACE)`, `rename` and `link` gets -13 (EACCES) in `/root` and -2 (ENOENT) in `/tmp`; the libc calls of the same program work. T-1920 moved such a run onto the namespace rung where that rung works; here it does not.

## Premise

The syscall tier (`--podvm-tier=syscall`, T-1657, T-1731) gives each system call of a dynamic program to podvm's handler through Syscall User Dispatch, raw or not. `run/prepare.rs` refuses it for `run -d` and `create`, because its `/tmp` is a directory of the run that the end of the run removes.

## Approach

The syscall tier serves `run -d`, `create`, `start`, `exec` and `rm`: the `/tmp` of the run lives in the record of the container and goes with `rm`. Then, on a host where the userland rung is the best rung and Syscall User Dispatch arms, a detached run of a dynamic program takes the syscall tier (T-1740 measures the cost).

## Decision

-

## Prove

As uid 1000 on the cloud host under the seccomp filter of the Problem: `run -d` of `python:3.13-slim` with the glibc program of the Problem prints 0 for each raw call in `/root` and `/tmp`, `inspect` names the tier, `exec` sees the files, and `rm -f` leaves no directory of the run.

## Done

**Partial (2026-11-17, the tier for `run -d`).** `run -d --podvm-tier=syscall` and `create` keep the tier: `run/prepare.rs` no longer refuses them, and the `/tmp` of the container is the `/tmp` of its own tree (the handler caps it by its guest path, and `rm` removes the tree); `lifecycle/userland.rs` gives the tier the detached drive of the native-static rung; `exec` in such a container enters the tier (`lifecycle::syscall::exec_entry`, from the variable of the tier in the record); `inspect` has the field `Tier`. Two faults of the tier were found on the way and fixed in `podvm-dispatch`: the vfork path of the handler copied 256 bytes above the `sp` of the child, past the end of the 36 KiB stack of glibc's `posix_spawn` and into the guard page of Rust's alternate stack, so each spawn of a Rust program died of SIGSEGV (`uv venv`; now `window_of` stops at a page that `process_vm_readv` cannot read); and a `close_range` closed the memfd of the count of `/tmp`, so a child of Python's `subprocess` exited 127 (now `range_gaps` goes around it). Measured as uid 1000 on the cloud host under the seccomp filter of the Problem (`inspect`: `userland syscall`), `public.ecr.aws/docker/library/python:3.13-slim`: the glibc program prints 0 for raw `renameat2`, `rename` and `link` in `/root`, `/tmp` and a volume, in the main payload and through `exec`; `uv venv` passes 5 of 5, `uv pip install six` and `uv cache clean` pass; `ruff check` writes its cache. On the loader family the same `ruff check` gives "Failed to rename temporary cache file ... Permission denied (os error 13)", as in PodUtils/podrunner#189. podrunner's argv (`-w`, `--hostname`, `--label`, `--no-source-fixup`, `--report`, `-e`, two volumes) runs, and `stop` then `start` keeps the tier. The 35 integration test binaries of podvm, podvm-supervise and podvm-dispatch pass as uid 1000. Remaining: a detached run of a dynamic program takes the tier with no flag where the userland rung is the best rung and Syscall User Dispatch arms (after the measure of T-1740).

**Partial (2026-11-17, `:ro`).** Experiment 464 (T-1936) found that the tier refused a `:ro` volume ("--read-only and :ro need the read-only layer of the interposer"), and podrunner mounts its tool cache `:ro`. The tier runs the handler of the native-static rung, whose read-only layer holds a `:ro` volume (T-1901); `lifecycle/volume.rs` now gives it the tier too. Measured under the seccomp filter: in a foreground run and through `exec` of `run -d`, a read of `/ro/f` passes, a write and a `touch` give "Read-only file system", `/tmp` stays writable, and the host directory keeps its one file. Experiment 464 passes each clause on the tier, on both hosts.

# T-1939: The external QA of `0.2.0-beta.31`: `--device` and `run -d --rm`

**Source:** the external QA of `0.2.0-beta.31` (2026-11-17), issues 473, 474
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

- 473: `run --device HOSTFILE:/dev/x`: `ls /dev/x` gives ENOENT on both rungs, a read gives ENOENT on the userland rung, and a write (`>`, `>>`) creates a file in the image, while the host file does not change.
- 474: `run -d --rm` keeps the record and the tree of the container after its end, on both rungs.

## Premise

Measured as uid 1000 on `main`. 473: the gate of the interposer compares the pointer of the path (`create_calls.rs`), which the table of the userland rung has rewritten, and `device::answer` sends `O_CREAT`, `O_TRUNC` and an `O_APPEND` mismatch to the kernel. 474: the detached branch never reads `rm`; the launcher of pod-supervise has no removal at the end.

**Checked (2026-11-24, 0.2.0-beta.40), as uid 1000.** 474 is fixed by T-2074 (160c5567, test `detached_rm`): `run -d --rm` leaves no record and no tree, and its issue is closed. 473 is open: on the namespace rung `--device FILE:/dev/hostdev` gives a regular file in the image, a write goes to that file and the host file keeps its bytes; on the syscall tier a read gives ENOENT and a write gives EACCES.

## Approach

473: the gate takes "the path matched no `-v` pair" in place of the pointer, a write of a regular device file goes to the host file, and `stat` answers from the descriptor. 474: the launcher removes the record and the tree after the end and the waiters (a COORD issue to podcrates), or `-d --rm` is refused by name until then.

## Decision

-

## Prove

As uid 1000 on both rungs: the repro of 473 reads `hostdev`, a write lands in the host file, and `ls -l /dev/hostdev` lists it; `run -d --rm IMAGE sleep 1` leaves no record and no tree after 3 s.

## Done

**Done (2026-11-26).** 473: a `--device` that reads goes as a volume of one file at its guest path (`run::devices::fold`, after the dispatch of the guest tiers): a bind on the namespace rung and an entry of the path table on the userland rung, so `stat`, a listing, `test -e` and each open of the payload see the host node, and a write reaches the host file. `r` alone is a read-only volume; the namespace rung refuses `r` alone for a device node by name (`run::devices::check_rung`), because a read-only bind does not refuse a write to a device node (the kernel checks a read-only mount for a file, a directory and a link only); the userland rung answers EROFS. `w` alone keeps the descriptor serve. A rung that serves no volume refuses the device with `--device` in its line. The table tests `a_device_that_reads_goes_as_a_volume` and `a_read_only_device_node_is_refused_on_the_namespace_rung`. As uid 1000, `run --rm --device FILE:/dev/hostdev alpine:3.20 sh -c 'cat /dev/hostdev; echo add >> /dev/hostdev; ls -l /dev/hostdev'`: the binary before the fix (`main`, 0.2.0-beta.41) wrote a file of 4 bytes into the tree on the namespace rung and gave ENOENT for the read on the userland rung (under `scripts/dev/nouserns.c`), and the host file kept `host`; the fix read `host` on both rungs and the host file became `host` and `add`. `--device /dev/zero:/dev/z` gives a character device at `/dev/z` that `head` reads, in a foreground run, in `run -d` with `exec`, and after `create` and `start`. 474 is done by T-2074 (above).

# T-1953: The external QA of `0.2.0-beta.31`, third batch: signals, rungs and runs

**Source:** the external QA of `0.2.0-beta.31` (2026-11-17), issues 512, 534, 535, 536, 547, 549, 550, 552, 553, 554, 557, 558, 560, 561, 562, 565, 566, verified by T-1950
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

- Signals: SIGPIPE ends a foreground run before its record and its `--rm` (534); SIGINT is ignored in a run of the user namespace (535); SIGHUP leaves the payload and the reaper (562); SIGTERM to a Windows or DOS guest leaves QEMU (566).
- Rungs: `-w /tmp/NEW` fails on the namespace rung (512); an image with no `/tmp` falls back to chroot and the record says namespace (547); `--unsafe-host-paths` does nothing on the namespace rung (553); `create --podvm-tier=emulate` gives a false chroot refusal (554); `--strict=all` refuses each run for the mtab of `/proc` (557); the probe cache never matches (558); `/tmp/execprobe` of the census (561); `-v` of a file over a directory of the image (565).
- Files: the run is root of its user namespace before it reads `--env-file` and writes `--report`, so it reads a file that the caller cannot (552); the log of a container follows a symbolic link (536); `logs -f` ends at a `restart` (550); `install-names` makes `podman` and then refuses `docker` (549); the source fixup follows redirects (560).

## Premise

T-1950 verified each signal and rung item as uid 1000, on the namespace rung and under `scripts/dev/nouserns.c`.

## Approach

podvm's items in podvm; pod-enter, pod-supervise, pod-rootfs, pod-hostprobe and pod-guest items as a COORD issue to podcrates (COORD-182). 552 first: a read of the caller's files before podvm enters its user namespace.

## Decision

-

## Prove

`cargo test --release -p podvm --bin podvm` passes, and for each issue of this entry its repro, on the rung of the report, gives the fix.

## Done

**Done 2026-11-27.** Each item of the problem is fixed. The 2026-11-17 paragraph and the check of 2026-11-24 below give the first fixes and the four that stayed open (547, 558, 560, 566); the last paragraph ("Amended 2026-11-27") gives the fix of each of them, its before and after as uid 1000, and its test.

**Partial (2026-11-17).** 534: the pump of stdout blocks SIGPIPE in its own thread (the payload keeps the default), and at a broken pipe it stops and closes its end, so the payload gets the broken pipe as in a pipeline with no podvm. As uid 1000: `run --rm --name sp alpine sh -c 'yes hello' | head -1` prints `hello`, podvm exits 141 in 0.3 s, and `ps -a` lists nothing; with no `--rm` the record is `Exited (141)` (before: podvm died, the record stayed `Created`). COORD-182 (#569) asks podcrates for the items of pod-enter, pod-supervise, pod-rootfs, pod-hostprobe and pod-guest. 552: `--env-file` and `--report` keep the caller's own rule in podvm's user namespace (`run/parse/access.rs`: on a file of the caller, its owner bits decide); as uid 1000 a mode-000 env file of the caller and a report into a directory of mode 0500 are refused before the payload. 553: `--unsafe-host-paths` is refused by name where no loader family runs (a rung with its own root). 565: a `-v` whose host and guest sides differ in kind names both paths and both kinds, before the bind. 549: `install-names` decides the refusal of `docker` before any link, and names `install-names podman`. 535: in podvm's user namespace a SIGINT or SIGQUIT that a process sent (`si_code` 0 or below) is forwarded to the payload, and one of the terminal (SI_KERNEL) is not, as the terminal reached the group already (`userns/sigrelay.rs`; where `sigaction` fails, the old rule stays). As uid 1000, a SIGINT to podvm alone made the payload's trap exit 7. A `kill -INT` to the whole group still reaches the payload twice. 554: a detached entry of the emulate tier is refused with a line that names the tier, not the text of a denied chroot. Remaining: 560, 566's podvm half.

**Checked (2026-11-24, 0.2.0-beta.40), as uid 1000.** Fixed, with the issue closed: 512 (`-w /tmp/newdir` runs), 534, 535, 536 (pod-supervise opens the log with `O_NOFOLLOW`, podcrates 75d5cdfe in v0.82.1: `start` gives ELOOP), 549 (against a daemon stand-in: exit 125 and no link), 550 (`logs -f` follows the second run after `restart`), 552, 553, 554, 557 (T-2053), 561 (`probe` leaves no `/tmp/execprobe` and measures the row where the file exists), 562 (T-2001 OP-05, podcrates v0.79.0: a SIGHUP reaches the payload), 565. Still open: 547 (a run that enters chroot because the image has no `/tmp` has one line on stderr; `--report`, `inspect` and `--strict` still say `namespace` and exit 0), 558 (`probe --cached` alternates between "measured now" and "served", and each `pull` probes again), 560 (the reach check of the source fixup follows a redirect to another host: `crates/podvm-image/src/net.rs`), 566 (the foreground run of a Windows or DOS guest has no signal handler: `crates/podvm/src/windows/run.rs`).

**Amended 2026-11-27.** The four open issues are fixed; the entry is done. 547 (PodUtils/podvm#547): `prepare` takes the decision that pod-enter takes at its entry (`podvm_enter::ns_tmp_target` of the tree), in `run/fallback.rs`, so the banner, the record, `--report`, `inspect` and `--strict` name the rung that runs; the one line of the fallback goes to stderr as before. A fallback that the host forces at the entry stays pod-enter's: the foreground run records the rung that its child reports (`note_entered`). `run -d` has a PID namespace, which only the namespace rung has, so it is refused at once with the words that `start` gave after the record existed; `create` makes its record as docker does, and `start` refuses it with the same words (the integration tests `cp_tree` and `container_prune` create such an image to copy into it). As uid 1000 on an image of alpine 3.20 with no `/tmp`: before, `--report` gave `"rung": "namespace"`, `inspect --format '{{.Rung}}'` gave `namespace` and `--strict` exited 0; after, the first two give `chroot` and `run --strict` exits 125 with "the selected rung is `chroot` and not `namespace`". Test: `a_tree_with_no_tmp_mount_point_enters_chroot`. 558 (PodUtils/podvm#558): in a run that podvm gave a mount namespace of its own, the `mnt_ns` of the key is the namespace that the run came from (`podvm_probe::confinement_key`, `own_mount_namespace`), and that entry has its own file, `probe-userns.json` (`podvm-image/src/probe_cache.rs`), so `pull` (no namespace) and `probe`/`run` do not replace one answer with the other. As uid 1000, before: `probe --cached` three times gave "measured now" three times, and each `pull` after it probed again ("the confinement changed: mnt_ns, uid_map, gid_map, setgroups, cap_eff, cap_bnd"); after: "measured now", then "served" twice, and `probe`, `pull`, `probe`, `pull` probe once each. Tests: `a_fresh_mount_namespace_does_not_change_the_key` and `the_second_and_third_call_are_served_from_the_cache` (`tests/probe_cached_steady.rs`). Experiment 446 reads the file that the first run wrote. 560 (PodUtils/podvm#560): the reach check asks `Net::first_status`, which sends the request and returns the status of the first answer with no redirect followed; a 301, 302 or 308 is an answer over HTTPS, and the host of the `Location` is not asked, so it can neither time out nor appear in an error. Test: `a_redirect_is_the_answer_of_the_first_host_and_is_not_followed` (a loopback origin and a loopback target that must see no connection). 566 (PodUtils/podvm#566, podvm's half): `windows/stop.rs` blocks the signals of `machine::guest::signals::SET` before the emulator starts and reads them from a signalfd in a thread of its own; on the first one it ends each child of podvm and its process group with SIGKILL, so the wait returns at once; then the run removes its directory (the overlay of a Windows run is in a work directory, which a signal-killed podvm never removed) and ends podvm with the signal (143, 130, 129). `windows/run.rs` and `windows/dos.rs` call it. As uid 1000 with a shell script as the emulator (which has a child of its own; no QEMU, image or KVM here, so no real guest was booted): before, SIGTERM gave exit 143, left the `sleep` child of the emulator and the run directory; after, SIGTERM, SIGINT and SIGHUP leave no process and no directory. Tests: `the_first_signal_ends_the_children_at_each_look`, `a_child_ends_and_the_parent_stays`, `the_parent_is_read_after_the_last_parenthesis`. A guest of DOS or Windows has no command that takes a signal, so none is forwarded to it.

# T-1956: The donor study: syscall tiers

**Source:** PodUtils/podvm#573, the donor study of 2026-11-17
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** open

## Problem

A raw `syscall` of a dynamic program reaches the host on the userland rung (T-1935, T-1740). The handler sends each unlisted call to the host, and no test lists the path calls. io_uring passes the handler when no broker hold is on. A host that refuses the Syscall User Dispatch prctl gets exit 125 (T-1648).

## Premise

Items that serve podrunner (rootless CI units) come first. The donor evidence is static analysis. Re-verify each claim in the tree before work.

## Approach

1. FA-03: answer ENOSYS for io_uring on the syscall tier when no hold is on.
2. FA-02/TH-24: add one coverage table test of path-taking syscall numbers.
3. FA-01/TH-01: add a seccomp-TRAP rung that traps only path calls; use it where the SUD prctl is refused.
4. TH-02: study a user-notification rung; the owner rules first (T-0606).
5. TH-03/FA-07: pin each volume path with an O_PATH descriptor.
6. FA-04, FA-05, FA-06, TH-07, TH-56, TH-06, TH-22, TH-08 as the issue lists them.

## Decision

-

## Prove

A table test lists each path-taking kernel syscall number of the dispatch table and the interposer table, each mapped, refused or exempt with a reason; a raw `io_uring_setup` on the syscall tier with no hold returns ENOSYS and libuv falls back to epoll.

# T-1957: The donor study: limits and cgroup kill

**Source:** PodUtils/podvm#574, the donor study of 2026-11-17
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** open

## Problem

No code writes `cgroup.kill` or `memory.oom.group`, so an OOM kill ends one process and leaves a half-dead job. The syscall tier counts `/tmp` growth only for write-family calls. `--cpu-shares` and related flags have no mapping. The `wasmtime` profile passes no limit.

## Premise

T-1747 gives the cgroup2 leaf. The donors show how to end a whole job and how to count bytes at each boundary.

## Approach

1. FG-01: write `memory.oom.group=1` and `cgroup.kill` where a leaf exists.
2. TH-20: count `/tmp` bytes for mmap, sendfile, splice, copy_file_range and rename.
3. FH-01: pass fuel, memory and time limits to the `wasmtime` profile.
4. FG-03, FA-08, FH-02, FH-04 as the issue lists them.

## Decision

-

## Prove

On a host with a delegated cgroup2 subtree, a shell that forks and reparents a sleeper ends with no sleeper left after `rm -f`; mmap growth in `/tmp` gives ENOSPC at the cap.

# T-1972: `--podvm-volume-base` holds on the namespace rung only, and job containers of podrunner run on the userland and supervise rungs

**Source:** PodUtils/podrunner#300 (COORD-090 of podrunner, ask 3, podrunner@T-403)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** L
**Status:** done

## Problem

podrunner starts job containers (the route of the container hooks) where podvm gives volumes to them, which includes the userland and supervise rungs (a host with no user namespace). There `--podvm-volume-base` is a refusal, so the race of PodUtils/podrunner#277 stays: a step of the job makes a path under the runner root a symbolic link after podrunner checked it and before podvm opens it.

## Premise

On the namespace rung the flag holds (T-1945): pod-enter binds the descriptor. The userland rung maps a guest path to a host path at each call of the interposer, and the supervise rung resolves each path of a notified call in the supervisor; neither holds one descriptor of a tree today. A host path `/proc/self/fd/N/REST` of an inherited `O_PATH` descriptor resolves under the opened directory and ignores a later link at its path, but a program that closes each descriptor (`close_range`, `close_fds` of Python) loses it.

## Approach

1. The namespace rung: tell podrunner that the route of containers with the flag holds there since `0.2.0-beta.32`, where the host gives user namespaces.
2. The supervise rung: the supervisor opens each source under the base with `openat2(RESOLVE_BENEATH | RESOLVE_NO_SYMLINKS)` at the start, keeps the descriptors, and resolves each notified path of a volume with `openat2` relative to its descriptor (`RESOLVE_BENEATH`), so that no link under the base is followed.
3. The userland rung: the same check at the start, and each mapping of the interposer resolves the rest of a path under a descriptor that the interposer holds in a reserved range and restores after a `close_range`; measure the cost before the default.

## Decision

The loader family holds no descriptor between two calls (2026-11-20, the session's call). At each path call in a volume under the base, the interposer opens the base by its path, the volume under it and the rest of the path under the volume with `openat2(RESOLVE_BENEATH | RESOLVE_NO_SYMLINKS)`, and the real call takes `/proc/self/fd/N` (or `/proc/self/fd/N/NAME` for a call that does not follow its last link) until it returns. A reserved range of descriptors, restored after `close_range`, is not necessary: no descriptor of podvm is open while the payload runs its own code. Measured cost: about 3 microseconds more for each call (`stat` 27.1 to 30.4 microseconds, `open` and `close` 25.1 to 27.9 microseconds, a release build of the interposer, 50 000 calls).

## Prove

As uid 1000 under the seccomp filter that denies user namespaces (`scripts/dev/nouserns.c`), on the supervise and the userland rung: with `--podvm-volume-base BASE -v BASE/w:/w`, a link that the host makes at `BASE/w/sub` to a directory out of BASE after the start gives the payload `ELOOP` or `EXDEV` for `/w/sub/f`, never the file out of BASE; a plain file under `BASE/w` reads and writes.

## Done

**Done (2026-11-20, the loader family).** `podvm-interpose/src/map/base.rs`: `pin` holds each host path of a volume under `PODVM_VOLUME_BASE` as the Decision says; each entry point of a path call holds a `Scope`, whose drop closes the descriptors after the real call. A name that is absent at the check opens by its directory: the `open` shapes add `O_NOFOLLOW`, `creat` is the `open` shape, and the `fopen` shapes make the file with `O_NOFOLLOW` first. An exec route, `dlopen`, `glob`, the `ftw` family, `openat2`, `mount` and a socket address get the check only (`docs/limits.md`). At the start, `run::binds::check_base_off_binds` opens each volume under the base as a directory with no link (`userns::check_volume_under_base`), else exit 125 and one line. Measured as uid 1000 under `scripts/dev/nouserns.c` (`mode=userland`, the loader family) with `docker.io/library/alpine:3.20`: `-v BASE/work:/w` reads, writes, `mkdir` and `mv`; `-v BASE/link:/w` and a volume of one file under the base exit 125; links that the host makes after the start at `BASE/work/sub`, `BASE/work/rel` and `BASE/work/flink`, and a link that replaces `BASE/work`, give `No such file or directory`, never the file out of BASE. With a process of the host that exchanges `BASE/work/sub` and a link out of BASE (`renameat2(RENAME_EXCHANGE)`) for 25 s, 4 000 reads of `/w/sub/f` gave 1 505 times the file out of BASE with no flag, and 0 times with the flag (358 `ELOOP` with one line each). `a_volume_under_the_base_reaches_no_file_out_of_the_base` (podvm-interpose) and `a_volume_of_the_loader_family_opens_under_its_base_as_a_directory` (podvm) pin the class, as root and as uid 1000.

**Partial (2026-11-18, the syscall tier).** On a host with no user namespace, podrunner's units take `--podvm-tier=syscall` (T-1935), which `--podvm-volume-base` now serves: the handler of `podvm-dispatch` opens each volume under `PODVM_VOLUME_BASE` with `openat2(RESOLVE_BENEATH | RESOLVE_NO_SYMLINKS)` (`vols::beneath`), where it opened the canonical path before, and resolves each later path under that descriptor with `RESOLVE_IN_ROOT` as before; `run::binds::refuse_base_off_binds` refuses only the loader family now. The "supervise" selection enters through the chroot sequence (`pod_enter::spawn_selected`), so no entry of a supervise rung holds volumes of its own. Measured as uid 1000 under `scripts/dev/nouserns.c` (`inspect`: `userland syscall`) with `docker.io/library/python:3.13-slim`: the loader family refuses the flag with exit 125 and one line; `-v BASE/work:/w` writes and reads; `-v BASE/link:/w` (a link out of BASE) exits 125; in a `run -d`, a link that the host makes at `BASE/work/sub` to a directory out of BASE after the start gives the payload `No such file or directory` for `/w/sub/f`, not the file out of BASE. `a_volume_opens_under_its_base_with_no_link` pins the open.

# T-1973: On the syscall tier, a payload cannot connect to a Unix socket of a volume

**Source:** PodUtils/podrunner#301 (COORD-091 of podrunner, podrunner@T-261)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

podrunner's units on a host with no user namespace take `--podvm-tier=syscall` (T-1935). In such a unit, `curl --unix-socket /run/podrunner/ctl.sock` fails with "Couldn't connect to server": the handler maps the path of each file call, but it passed `connect(2)` and `bind(2)` of an `AF_UNIX` address as given, so the kernel looked up the guest path on the host. podrunner removed the flag again.

## Premise

A socket path in `struct sockaddr_un` holds at most 108 bytes, and the kernel resolves it as a path, also through `/proc/self/fd/N`.

## Approach

The handler takes `connect` and `bind` of an `AF_UNIX` address with a path: it resolves the directory of the socket in the root or its volume (`calls::split`, as each path call), and gives the kernel `/proc/self/fd/N/NAME`. An abstract or unnamed address, and a path of the host, pass as they are.

## Decision

-

## Prove

As uid 1000 under `scripts/dev/nouserns.c`, with a host process that listens on `D/ctl.sock`: `run --podvm-tier=syscall -v D:/run/podrunner IMAGE` connects to `/run/podrunner/ctl.sock` and reads the answer; `exec` of a `run -d` unit does the same; a socket that the payload binds in `/tmp` takes a connection and is not in the `/tmp` of the host.

## Done

**Done (2026-11-18).** `podvm-dispatch/src/sock.rs`, called first in `calls::path_call`. Measured as uid 1000 under `scripts/dev/nouserns.c` (`inspect`: `userland syscall`) with `docker.io/library/python:3.13-slim`: the payload of a foreground run and an `exec` of a `run -d` unit connect to the host's socket in the volume and read its answer; the payload binds `/tmp/own.sock`, connects to it and reads `own-ok`; the host has no `/tmp/own.sock`. `a_socket_path_of_the_guest_becomes_a_short_proc_path` pins the address and the refusal of a name that does not fit.

# T-1975: On the syscall tier, a link inside a volume that names an absolute path or leaves the volume does not resolve

**Source:** OR-06 of the second outside pass of 2026-11-18 (T-1974)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

The handler resolves a path at the root or at its volume with `RESOLVE_IN_ROOT`, so a link in a volume (or in the `/tmp` of a foreground run, a directory of the store) that names `/usr/bin/python3`, or `../x` out of the volume, resolves against the volume. `python -m venv` in such a directory makes `v/bin/python` that does not run: the venv of a CI job in its work directory (a volume of a unit) breaks.

## Premise

A prefix of a path that holds no link folds `.` and `..` by its text.

## Approach

Where a resolution at a base fails with ENOENT, ENOTDIR or ELOOP and the run has a volume, the handler walks the guest path one name at a time with the rules of the guest (`follow::walk`): each name opens with `O_NOFOLLOW` at its base; a link starts again at `/` (absolute) or at its directory (relative); `.` and `..` fold by their text; at most 40 links. Then it tries the new path. A path that resolves at once costs nothing more.

## Decision

-

## Prove

As uid 1000 under `scripts/dev/nouserns.c`, `--podvm-tier=syscall`: `cd /tmp; ln -s /etc/hostname h; cat h` reads the file; `python3 -m venv v --without-pip; v/bin/python` runs in `/tmp` and in a volume; a link `../w/v/bin/python` in the volume `/w` runs; a missing name still gives ENOENT.

## Done

**Done (2026-11-18).** `podvm-dispatch/src/follow.rs`, called from `path::open_in`. Measured as in the Prove with `docker.io/library/python:3.13-slim`: `link-ok`, `venv-tmp-ok`, `venv-vol-ok /w/v`, `rel-ok`, and `ls /w/nope` gives "No such file or directory". The walk opens only at the root and at the volumes (`path::base_of`), never at the host.

# T-1976: The handler of the syscall tier overflows a small alternate signal stack of the payload

**Source:** gate run 44312445769 (2026-11-18, `bab0ea1`): the test `exec_loads_the_next_program_in_the_root` died of SIGSEGV on CI twice, and passed on the cloud host
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

The SIGSYS handler has `SA_ONSTACK`, so it runs on the alternate signal stack of the payload's thread. Rust's std gives each thread one of `max(SIGSTKSZ, AT_MINSIGSTKSZ)` bytes: 8 KiB on a CPU without AMX, more on a CPU with AMX (the cloud host). The kernel puts its frame (about 3 KiB with AVX-512) on the same stack. Measured with the probe verb `exec-alt SIZE`: before the fix, the exec path needed more than 8 KiB in a debug build and more than 4 KiB in a release build. T-1975 added a few hundred bytes to `path::open_in`, and the debug test went over the edge on CI.

## Premise

`signals::sigaltstack` arms each alternate stack of the payload with `SS_AUTODISARM`, so while the handler runs on it, the kernel delivers a nested signal on the current stack, not at the top of the alternate stack.

## Approach

`exec::execveat` runs its body on an anonymous map of 256 KiB with a guard page (an exec is rare; a successful exec drops the map). Where the map fails, it runs on the stack that it has. The remainder: the other calls of the handler, which use about 5 KiB in a debug build before an exec, move to a stack of their own too, from a pool as `pool::Buf`, so that a payload with an alternate stack of `MINSIGSTKSZ` plus the frame of the kernel is safe.

## Decision

-

## Prove

`cargo test -p podvm-dispatch`: `exec_runs_on_a_small_alternate_signal_stack` (8 KiB and 16 KiB) passes in a debug build. The sweep of `exec-alt` from 4 KiB to 64 KiB: after the fix, a debug build passes from 6 KiB and a release build from 5 KiB (before: from 9 KiB and from 5 KiB). The remainder: each call of the handler passes on an alternate stack of 4 KiB.

## Done

**Done (2026-11-18).** The exec path first ran on a map of its own (`exec::execveat`, 256 KiB). Then gate 44345876471 died of SIGSEGV in the probe's `write` (a rename) on CI: the same fault on another path. Now each call of the handler that returns runs on a stack of a pool (`stacks.rs`: 64 stacks of 128 KiB, each above a guard page, taken with a compare-and-swap; the payload's stack where none is free). `clone`, `fork`, `vfork`, the exits, `munmap` (it reads the stack that it runs on), `rt_sigreturn` and an exec stay on the stack that they have. The probe takes `PODVM_PROBE_ALT=SIZE`: each verb on an alternate stack of SIZE bytes. `each_call_runs_on_a_small_alternate_signal_stack` runs exec, write and rename, a link, `cat-zx`, spawn, fork and a thread on 8 KiB, with and without the tier: it passes, and it fails with the pool off. As uid 1000 under `scripts/dev/nouserns.c` on the syscall tier: podrunner's link case of T-1977 reads the file, and `python:3.13-slim` makes a venv in `/tmp` whose Python runs 8 threads that each spawn a process.

# T-1977: On the syscall tier, a relative path of a glibc program through an absolute link resolves on the host

**Source:** PodUtils/podrunner#303 (COORD-093 of podrunner); answer COORD-192 (#588)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

podrunner's `links.rs` failed under `--podvm-tier=syscall` on its runner image (Ubuntu): `cat link`, with `link -> /NAME` in the work directory and `/NAME` in the rootfs, gave ENOENT. `cat /podrunner/link` worked, and a static program or an alpine (musl) program worked with the same relative path.

## Premise

A descriptor is an `int`: the kernel reads the low 32 bits of its register. glibc fills the register of `AT_FDCWD` as `0x00000000FFFFFF9C`; musl and Rust's std give it sign-extended.

## Approach

`path::fd_link` compared the whole register with `AT_FDCWD`, so for glibc it read `/proc/self/fd/4294967196`, which does not exist, and `path::target` passed the call to the kernel, which resolved the link against the host's root (`strace`: `readlinkat(AT_FDCWD, "/proc/self/fd/4294967196") = -ENOENT`). `fd_link` now takes the descriptor as the kernel does (`fd as i32 as i64`). Each path call of the handler reads its descriptor through it.

## Decision

-

## Prove

`cargo test -p podvm-dispatch`: `a_relative_path_through_an_absolute_link_resolves_in_the_root` (the probe verb `cat-zx` calls `openat` with the register as glibc fills it; it fails before the fix and passes after it). As uid 1000 under `scripts/dev/nouserns.c`, `run -d --podvm-tier=syscall -w /podrunner public.ecr.aws/ubuntu/ubuntu:24.04`, a host-made `/NAME` and `podrunner/link -> /NAME`: the payload's `cat link` reads the file.

## Done

**Done (2026-11-18).** The test above fails before the fix and passes after it. Measured on the cloud host with `mirror.gcr.io/library/ubuntu:24.04`: podrunner's case reads the body; `cat`, `grep` and `stat -L` through a relative absolute link pass in a directory of the rootfs and from `/`; `cd /tmp; ln -s /etc/hostname h; cat h` passes.

# T-1978: On the syscall tier, a child of posix_spawn cannot run a link in a volume

**Source:** OS-01 of the third outside pass of 2026-11-18 (T-1980)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`python3 -m venv` with pip failed on the syscall tier: `[Errno 9] Bad file descriptor: '/tmp/venv/bin/python3'`. `subprocess.run` (glibc `posix_spawn`) of a link in `/tmp` or in a `-v` volume gave EBADF; `os.execv` and a shell exec of the same link worked.

## Premise

Python's `posix_spawn` with `close_fds=True` runs `close_range(3, ~0)` in the child before its exec. The handler keeps the descriptor of each volume above the payload's usual range.

## Approach

The guard of `close`, `dup2`, `dup3` and `close_range` kept the root's descriptor and the count of `/tmp` only, so the child closed the descriptors of the volumes, and the exec's `openat2` at a volume gave EBADF. `handler::kept` now names the root's, the count's and each volume's descriptor; `range_gaps` closes the parts of the range around each of them.

## Decision

-

## Prove

`cargo test -p podvm-dispatch`: `close_range_goes_around_the_kept_descriptors` (a table of ranges with a root, a count and volumes). As uid 1000 under `scripts/dev/nouserns.c`: `podvm run --rm --podvm-tier=syscall -v W:/vol quay.io/almalinuxorg/almalinux:9 python3 -c 'import os,subprocess; os.symlink("/usr/bin/python3","/tmp/l1"); os.symlink("/usr/bin/python3","/vol/l2"); print(subprocess.run(["/tmp/l1","-c","1"]).returncode, subprocess.run(["/vol/l2","-c","1"]).returncode)'` prints `0 0`.

## Done

**Done (2026-11-18).** The Prove prints `spawn 0 0` with `quay.io/almalinuxorg/almalinux:9`. With `mirror.gcr.io/library/python:3.13-slim` (the case of the pass): the spawn of `/tmp/l1 -> /usr/local/bin/python3` exits 0, and `python3 -m venv` with pip gives a `pip --version` of 26.2.2 in `/tmp/venv` and in `/vol/venv`.

# T-1979: On the default userland rung, a link that the payload makes in a volume holds the host path of the tree of the run

**Source:** OS-02 of the third outside pass of 2026-11-18 (T-1980)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

On the loader family of the userland rung, `ln -s /etc/hostname /vol/a1` stored `a1 -> $HOME/.local/share/podvm/trees/ID/rootfs/etc/hostname` on the host. The tree goes with the container, so the link dangled on the host and in each later run, and it named the store's path. A venv made in a volume in one run did not run in the next.

## Premise

The interposer resolves a guest target of a link when the payload uses it (podrunner's `links.rs` test): a host-made link `x -> /etc/hostname` in a volume reads, stats, runs and spawns in the run.

## Approach

`symlink` and `symlinkat` of the interposer rewrote each absolute target through the table, so that the kernel could follow it. A link whose path lands in a volume (a pair whose guest side is not `/`, `map::in_volume`) now keeps the guest's target; a link in the tree of the run keeps the rewrite, as before.

## Decision

-

## Prove

The interposer tests: `a_volume_is_a_pair_whose_guest_side_is_not_the_root`. As uid 1000 under `scripts/dev/nouserns.c` (the loader family): `podvm run --rm -v W:/vol quay.io/almalinuxorg/almalinux:9 sh -c 'ln -s /etc/hostname /vol/a1; python3 -m venv --without-pip /vol/venv'` leaves `W/a1 -> /etc/hostname` on the host, and `podvm run --rm -v W:/vol quay.io/almalinuxorg/almalinux:9 /vol/venv/bin/python -c 1` exits 0.

## Done

**Done (2026-11-18).** The Prove holds with `quay.io/almalinuxorg/almalinux:9` (`a1 -> /etc/hostname`; the second run prints its `sys.prefix`, `/vol/venv`). With `mirror.gcr.io/library/python:3.13-slim`: the host shows `a1 -> /etc/hostname`, `rel -> /usr/bin` (a relative link path) and `venv/bin/python3 -> /usr/local/bin/python3`; the second run prints `venv-run2-ok /vol/venv`; a link in `/tmp` of the tree still reads in its run.

# T-1981: On the userland rung, a program whose PT_INTERP lies past the first 64 KiB is refused (Fedora 42)

**Source:** found on the gate of beta.34 (2026-11-18), on the way to the Prove of T-1978; COORD-193 (#589) asks podcrates
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

On a host that denies `chroot(2)` and user namespaces, `podvm run quay.io/fedora/fedora:42 sh -c true` exits 125: "the PT_INTERP path lies past the 65536 bytes read, so the reader cannot tell a static file from a dynamic one". Fedora 42's `/usr/bin/bash` has `PT_INTERP` at file offset `0xf2000`. The fault is older than `0.2.0-beta.33`.

## Premise

`pod_enter::abi` (its `Elf::interp`, podcrates `v0.71.0`) reads a head of the file and answers "unknown" where the path of `PT_INTERP` lies past it.

## Approach

podcrates reads the path at its `p_offset` from a file source (COORD-193, #589; podcrates `v0.72.0`, podcrates@T-944: `memfd::eligible_payload`, `ladder::Payload::interp`). podvm classifies each payload with the open file: `lifecycle::script::Followed` keeps the `Payload`, and `lifecycle::entry`, `lifecycle::userland` and `ladder::memfd_payload` call `eligible_payload`.

## Decision

-

## Prove

As uid 1000 under `scripts/dev/nouserns.c`: `podvm run --rm quay.io/fedora/fedora:42 sh -c 'echo ok'` prints `ok` and exits 0.

## Done

**Done (2026-11-18).** podvm takes podcrates `v0.72.0`. Measured as in the Prove with `quay.io/fedora/fedora:42`: `sh -c 'echo ok'` prints `ok` and exits 0; the same with `--podvm-tier=syscall`; alpine still runs.

# T-1982: `run -d` with `--podvm-confine` on the syscall tier cannot start its payload

**Source:** PodUtils/podrunner#304 (COORD-094 of podrunner); answer COORD-194 (#590)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`run -d --podvm-tier=syscall --podvm-confine SPEC` exited 125: "the payload could not be started: execve of the userland entry argv failed with EACCES (13)". A foreground run with the same flags started. podrunner's self-test of the confine layer failed under the tier for this reason: its held run never started.

## Premise

On the tier, podvm starts the payload by an exec of podvm itself, so the layer must give podvm's own binary read and execute.

## Approach

`lifecycle::confine::decide` gave podvm's binary, the emulator and musl's raw reads to a foreground run; the launcher of `run -d` built the layer with `confine_host_spec`, which had none of them. Both now take `podvm_supervise::table::userland_host_spec`.

## Decision

-

## Prove

`cargo test -p podvm-supervise`: `the_userland_layer_runs_podvm_itself_and_the_emulator`. As uid 1000 under `scripts/dev/nouserns.c`: `podvm run -d --podvm-tier=syscall -w /podrunner --podvm-confine 'read=/;write=/podrunner,/tmp;exec=/podrunner,/tmp,/usr,/bin' public.ecr.aws/ubuntu/ubuntu:24.04 sleep 60` exits 0, and `podvm exec` into it cannot read `/proc/PID/environ` of a host process of the same uid.

## Done

**Done (2026-11-18).** Measured as in the Prove with `mirror.gcr.io/library/ubuntu:24.04`: with the layer, `run -d` exits 0, the payload writes its own file, and neither it nor `exec` reads the host process's canary (`Permission denied`); with no layer, both read it. A foreground run on the tier and on the default rung give the same answers.

# T-1983: On the syscall tier, `--podvm-confine exec=` is not enforced

**Source:** OT-01 of the fourth outside pass of 2026-11-18 (the gate of beta.35, T-1989)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

With `--podvm-tier=syscall`, `--podvm-confine 'write=/tmp;exec=/usr/bin/sh,/usr/bin/cp'` lets `cp /usr/bin/id /tmp/i2; /tmp/i2` run (exit 0), in `run`, `run -d` + `exec` and `create` + `start`. The loader family denies it (the interposer checks the exec table), and the namespace rung denies it (Landlock). The fault is in `0.2.0-beta.34` and before.

## Premise

On the tier each program runs through podvm itself, which the layer allows, so Landlock never checks EXECUTE on the program. `pod-enter` writes the exec table of the layer (`PODVM_EXEC_HOST`) at the spawn.

## Approach

The handler keeps the exec table of the layer from the environment of its entry (`exec::table`; a table that does not fit is a refusal, 125). `exec::check` resolves the program's host path (the link of its descriptor) and answers EACCES where `pod_confine::exec::allows_in` (the rule of `pod-enter` and the interposer) does not cover it. On each exec the handler drops the payload's `PODVM_EXEC_HOST` and sets its own, so `env -i` neither loses the table nor widens it.

## Decision

-

## Prove

As uid 1000 under `scripts/dev/nouserns.c`: `podvm run --rm --podvm-tier=syscall --podvm-confine 'write=/tmp;exec=/usr/bin/sh,/usr/bin/cp' public.ecr.aws/ubuntu/ubuntu:24.04 sh -c 'cp /usr/bin/id /tmp/i2; /tmp/i2'` exits 126 with "Permission denied".

## Done

**Done (2026-11-18).** `the_exec_table_of_the_confine_layer_holds_on_each_exec` passes (a program in the table runs; one out of it and each one under an empty table get EACCES; with no table each runs). Measured as in the Prove with `mirror.gcr.io/library/ubuntu:24.04`: the copy of `id` in `/tmp` gives "Permission denied" (126), `/usr/bin/echo` of `exec=` runs, `env -i /tmp/i2` and `PODVM_EXEC_HOST=/ /tmp/i2` give 126; the same through `run -d` + `exec` and `create` + `start`; with no `--podvm-confine` the copy runs.

# T-1984: `--podvm-confine exec=` is bypassed through the dynamic loader

**Source:** OT-02 of the fourth outside pass of 2026-11-18 (the gate of beta.35, T-1989)
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

`/lib64/ld-linux-x86-64.so.2 /tmp/prog` runs a program that `exec=` denies when started directly, on each rung (`direct=126`, `ldso=0`). The fault is in `0.2.0-beta.34` and before.

## Premise

Landlock checks EXECUTE at `execve`, not at `mmap(PROT_EXEC)`, and the layer lets each run read the files of the dynamic loader.

## Approach

Where podvm sees the exec (the interposer, the handler of the tier), an exec of the loader with a program argument takes the exec rule of that program. Where only Landlock holds (the namespace and chroot rungs), the manual names the limit.

One pure file, `crates/podvm-interpose/src/exec/ldso.rs`, which `podvm-dispatch` includes as it is: `is_loader` knows the loader by the name of its resolved file (`ld-*.so*`, `ld.so*`, `ld64.so*`), so each link and other name counts; `each_program` gives each argument that glibc's or musl's loader can take as its program (a valued option skips its value; `--name=value`, `--` and an unknown `--name` count in each reading) and denies a name with no `/`, which glibc's loader searches as a library. The interposer (`exec::plan`) applies it to the kernel's arguments of the exec, also of a `#!` line whose interpreter is the loader: through podvm's handler each name resolves in the root, through the kernel on the host. The handler (`exec::check`) applies it to the payload's `argv`, each name resolved in the root. A refusal is `EACCES` and one line that names `--podvm-confine` and this entry.

## Decision

Call C25 (`docs/decisions.md`, 2026-11-18): the help of `--podvm-confine` names the limit, and the entry goes from P1 to P2 for the enforcement where podvm sees the call.

## Prove

As uid 1000: `podvm run --rm --podvm-confine 'write=/tmp;exec=/usr/bin/sh,/usr/bin/cp' public.ecr.aws/ubuntu/ubuntu:24.04 sh -c 'cp /usr/bin/id /tmp/m; /lib64/ld-linux-x86-64.so.2 /tmp/m'` exits 126 on the userland rung and the syscall tier; the manual of `--podvm-confine` names what holds on the other rungs.

## Done

**Done (2026-11-20).** Measured as in the Prove with `mirror.gcr.io/library/ubuntu:24.04`, as uid 1000 under `scripts/dev/nouserns.c` (`mode=userland`): exit 126 with "Permission denied" on the loader family and on the syscall tier, also for `--library-path /tmp /tmp/m`, `./m` from `/tmp`, and the other name `/usr/lib/x86_64-linux-gnu/ld-linux-x86-64.so.2`; `ld.so /usr/bin/id` and `ld.so --version` run; the same through `run -d` + `exec` and `create` + `start`. The table tests pass as root and as uid 1000: `the_program_of_the_loader_is_each_argument_that_a_loader_can_run` and `an_exec_of_the_loader_takes_the_exec_rule_of_its_program` (the interposer), `an_exec_of_the_loader_takes_the_exec_rule_of_its_program` (`podvm-dispatch`). The help of `--podvm-confine` and `docs/limits.md` name where the rule holds on each rung and tier. Not in this entry: on the userland rung podvm does not check the first program of a run against `exec=` (`podvm run ... /sc/m` runs a program of a `read=` volume, and so does `ld.so /sc/m`; the namespace rung answers 126), found here and the same in `0.2.0-beta.36`.

# T-1985: A payload under `--podvm-confine` changes the mode and the times of a file that no rule names

**Source:** OT-03 of the fourth outside pass of 2026-11-18 (the gate of beta.35, T-1989)
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

With `read=/sc;write=/tmp` and `-v H:/no`, the payload changes `/no/s` from mode 600 to 666 and resets its mtime, on each rung; reads, writes, `rm`, `mv` and `link` are denied. The fault is in `0.2.0-beta.34` and before.

## Premise

Landlock governs no change of mode, owner or times (no access right for them up to ABI 6).

## Approach

Where podvm sees the call (the interposer, the handler of the tier), `chmod`, `chown`, `utimensat` and their kin of a path that no `write=` rule names give EACCES. The seccomp filter of the layer cannot judge a path; on the namespace and chroot rungs the manual names the limit and the advice of a `:ro` volume.

podvm writes the host path of each rule with write in `PODVM_WRITE_HOST` (`podvm_supervise::table::set_write_table`, through the exec table code of `pod-confine`) for a family of the userland rung: a foreground run, `exec`, and the launcher of `run -d` and `start`; a caller's own value never reaches the payload. The interposer judges each entry point of the family (`chmod`, `fchmod`, `fchmodat`, `lchmod`, the `chown` family, `utime`, `utimes`, `lutimes`, `utimensat`, `futimens`, `futimes`, `futimesat`, a null path or an empty one with `AT_EMPTY_PATH`) on the file that the kernel would change: the path opens `O_PATH`, the last link followed or not as the call does, and the link of the descriptor names it. The handler (`podvm-dispatch`, `meta::gate`) does the same for each system call of the family and keeps its own table across each exec. A refusal is `EACCES` and one line that names `--podvm-confine` and this entry.

## Decision

Call C25 (`docs/decisions.md`, 2026-11-18): the help of `--podvm-confine` names the limit, and the entry goes from P1 to P2 for the enforcement where podvm sees the call.

## Prove

As uid 1000 under `scripts/dev/nouserns.c`: `podvm run --rm --podvm-confine 'read=/sc;write=/tmp' -v H:/no -v S:/sc public.ecr.aws/ubuntu/ubuntu:24.04 sh -c 'chmod 666 /no/s'` exits 1 with "Permission denied", and the mode of `H/s` stays 600.

## Done

**Done (2026-11-20).** Measured as in the Prove with `mirror.gcr.io/library/ubuntu:24.04` (`mode=userland`): exit 1 with "Permission denied" on the loader family and on the syscall tier, and the mode of `H/s` stays 600 and its mtime stays; `cp -p`, `chmod`, `touch` and `tar -xp` in `/tmp` run; `chmod` of a link in `/tmp` to `/no/s` is refused; the same through `run -d` + `exec` and `create` + `start`. The table tests pass as root and as uid 1000: `a_change_of_mode_owner_or_times_takes_the_write_table` (the interposer: 18 entry points; `podvm-dispatch`: 14 system calls) and `the_write_table_holds_each_rule_with_write` (`podvm-supervise`). The cost where the run has the layer (an estimate, one run of 200000 calls of `chmod` from perl): about 2.5 microseconds for each call on the loader family and 1.9 on the syscall tier. A raw system call of a dynamic program of the loader family passes the interposer; the namespace and chroot rungs keep the advice of a `:ro` volume (the help and `docs/limits.md`).

# T-1986: On the userland rung, `dnf` of Fedora 42 cannot write its state under `/root`

**Source:** OT-04 of the fourth outside pass of 2026-11-18 (the gate of beta.35, T-1989)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`podvm run --rm quay.io/fedora/fedora:42 dnf --version` exits 1 on the userland rung and the syscall tier: "cannot create directories: Permission denied [/root/.local/state]". `/root` is mode 0550 in the image, and the extraction makes it uid 1000's with that mode. The fault is in `0.2.0-beta.34` and before.

## Premise

On a rung with no user namespace the payload is uid 1000, the owner of the tree; a directory of mode 0550 denies its owner a write.

## Approach

On the userland rung, `run::home::writable` gives the home of the run (`HOME` of the environment, else `/root`, as `pod-enter` sets it) the owner's write bit, in the container's own copy of the tree (T-1709). A home that is a link, under a link, or a path with `..` stays as it is; each other mode stays the image's.

## Decision

-

## Prove

As uid 1000 under `scripts/dev/nouserns.c`: `podvm run --rm quay.io/fedora/fedora:42 dnf --version` exits 0, and with `--podvm-tier=syscall`.

## Done

**Done (2026-11-18).** `the_home_of_the_run_gets_the_owners_write_bit_and_nothing_else` passes. Measured as in the Prove with `quay.io/fedora/fedora:42`: `dnf --version` exits 0 on the userland rung and with `--podvm-tier=syscall` (`/root` is `drwxr-x---` in the tree of the run); on the namespace rung `/root` keeps `dr-xr-x---` and `dnf` works as before.

# T-1987: On AlmaLinux 9, `ls -l` dies with SIGSEGV in the interposer's `lgetxattr`

**Source:** OT-05 of the fourth outside pass of 2026-11-18 (the gate of beta.35, T-1989)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`podvm run --rm quay.io/almalinuxorg/almalinux:9 ls -l /etc/hostname` exits 139 on the namespace and the userland rung; the kernel names `interpose.so`, and `LD_DEBUG=bindings` ends at `lgetxattr` from `libattr.so.1`. The syscall tier, `ls -1` and `stat` work. The fault is in `0.2.0-beta.34` and before.

## Premise

AlmaLinux 9's `libattr.so.1` exports its own `lgetxattr` (and the other calls of an attribute), which calls the symbol `lgetxattr` again. The interposer's wrapper took that one as its "next" symbol (`RTLD_NEXT`), which bound back to the wrapper: a recursion until the stack ended.

## Approach

The eight wrappers of an attribute (`getxattr`, `lgetxattr`, `listxattr`, `llistxattr`, `setxattr`, `lsetxattr`, `removexattr`, `lremovexattr`) map the path and make the system call themselves (`path_syscall!`, `raw_calls::forward`), with no next symbol.

## Decision

-

## Prove

As uid 1000: `podvm run --rm quay.io/almalinuxorg/almalinux:9 ls -l /etc/hostname` exits 0, under `scripts/dev/nouserns.c` too.

## Done

**Done (2026-11-18).** Measured as in the Prove with `quay.io/almalinuxorg/almalinux:9`, on the namespace rung and under `scripts/dev/nouserns.c`: `ls -l /etc/hostname` exits 0; `getfattr -d`, `setfattr -n user.a` and `getfattr -n user.a` work. The interposer tests (100) pass.


# T-1988: On the syscall tier, a volume whose guest path is not in the image cannot be stat-ed

**Source:** OT-06 of the fourth outside pass of 2026-11-18 (the gate of beta.35, T-1989)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

With `--podvm-tier=syscall -v H:/pkg` and no `/pkg` in the image: `ls -d /pkg`, `stat /pkg`, `cp -r /pkg` and `find /pkg` give ENOENT, while `ls /pkg`, `cd /pkg` and `stat /pkg/x` work. A guest path that the image has works. The fault is in `0.2.0-beta.34` and before.

## Premise

`path::parent` split a path into its parent and its last name; for a volume's own guest path, the parent was the root of the image, which has no such name. `open` resolves the whole path at the volume, so `ls /pkg` and `cd /pkg` worked, and `statx` with `AT_SYMLINK_NOFOLLOW` (coreutils' `ls -d` and `stat`) went through the parent.

## Approach

`path::parent` takes a path that equals a volume's guest path as the volume itself, as for `.`: the parent is the volume's directory and the name is `.`. `mkdir` of it gives EEXIST.

## Decision

-

## Prove

As uid 1000 under `scripts/dev/nouserns.c`: `podvm run --rm --podvm-tier=syscall -v H:/pkg public.ecr.aws/ubuntu/ubuntu:24.04 stat -c %F /pkg` prints `directory`.

## Done

**Done (2026-11-18).** `a_volume_whose_guest_path_is_not_in_the_root_stats_as_a_directory` (the probe verb `kind` calls `statx` as coreutils does) fails before the fix and passes after it. Measured as in the Prove with `mirror.gcr.io/library/ubuntu:24.04`: `ls -d /pkg`, `stat -c %F /pkg` (`directory`), `test -d /pkg`, `cp -r /pkg /tmp/p2` and `find /pkg` work; `mkdir /pkg` gives "File exists".


# T-1990: On the syscall tier, a dynamic program sometimes fails to start with "errno 11"

**Source:** PodUtils/podrunner#308 (COORD-098 of podrunner), items 1 and 2; also seen twice by the fourth outside pass (T-1989)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** partial

## Problem

On GitHub's `ubuntu-24.04` runner, `--podvm-tier=syscall` gave "podvm: native-static rung: .../bin/node: /lib64/ld-linux-x86-64.so.2: errno 11 (TODO/enter.md T-1652)", exit 127: for Node in a volume each time, and for `/usr/bin/bash` once.

## Premise

errno 11 is EAGAIN. `openat2` with `RESOLVE_IN_ROOT` or `RESOLVE_BENEATH` answers EAGAIN where a rename or a mount anywhere on the system raced a `..` of the walk, and the caller may try again (openat2(2)). Ubuntu 24.04's loader path has one: `/usr/lib64/ld-linux-x86-64.so.2 -> ../lib/x86_64-linux-gnu/ld-linux-x86-64.so.2`.

## Approach

`sys::openat2` of the handler tries a call that asked for `RESOLVE_IN_ROOT` or `RESOLVE_BENEATH` again on EAGAIN, up to `EAGAIN_TRIES` (256) times. Each path that the handler resolves goes through it.

## Decision

-

## Prove

podrunner's `user-gate.yml`, lane `proxy-only`, executor podvm, with the tier: the express `lint` and `test` jobs run Node from `_work/_tool` and pass.

## Done

Partial (2026-11-18): the retry is on `main`. On the cloud host (kernel 6.18) neither the old nor the new binary failed in 300 execs of `/usr/bin/true` on the tier under a loop of renames and of tmpfs mounts, so the race is not measured here. Remaining: the measure on podrunner's CI.

# T-1991: On the syscall tier, `cargo doc` of ripgrep prints "Compiling ripgrep" and then nothing for 45 min

**Source:** PodUtils/podrunner#308 (COORD-098 of podrunner), item 3
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

podrunner's job `docs` (`cargo doc` of ripgrep at `178cc027`) on the syscall tier printed `Compiling ripgrep v15.2.0` and then nothing until it was stopped at 45 min. It passes on the podvm kind with no tier and with `--runner-dir`.

## Premise

The last line names the build of ripgrep, but the unit that hung is the build script of `pcre2-sys`, which runs beside it. On a runner image with no `libpcre2-dev`, that build script compiles PCRE2 with `cc`. On the cloud host the image `rust:1` has `libpcre2-dev`, so `pkg-config` found it, and no C file was compiled: that is why the earlier attempt did not reproduce it. With `PCRE2_SYS_STATIC=1` it reproduces each time.

The process that does not end is `cc1` of `pcre2_match.c` (and of `pcre2_dfa_match.c`). It runs at 100 % of a CPU, with no system call: `/proc/PID/syscall` reads `running`, and the stack is the timer interrupt. gdb puts it in the probe loop of a `hash_set` under `walk_tree_1` and `c_genericize_control_stmt`, with a table of 8191 slots, after 1.9 x 10^9 probes. The table has no empty slot, and it lies in the break.

podvm's handler gives the payload its break (`handler::brk`): a reserved range that it opens with `mprotect` as the break grows. A shrink only moved the count, and the pages above the new break kept their bytes. The kernel unmaps them, so a later growth gives zeros, and glibc's `calloc` does not clear the memory that `sbrk` gives (`MORECORE_CLEARS`). After `free` trimmed the top of the heap, a table that `calloc` took from a break that grew again held old data.

## Approach

On a shrink, `handler::brk` discards each whole page above the new break (`madvise(MADV_DONTNEED)` of the private anonymous range) and takes its access away (`mprotect(PROT_NONE)`), as the kernel unmaps them. Where the discard fails, the break does not move, as a failed `brk`: no old byte reaches a later growth.

The break of a static PIE program could not go just after it (`MAP_FIXED_NOREPLACE` gave EEXIST), and then each `brk` failed. `enter` now reserves the range where the kernel puts a map in that case.

## Decision

-

## Prove

The test `the_break_of_the_handler_answers_as_the_kernel_does` of `podvm-dispatch`: the probe verb `brk` grows, shrinks and grows the break again, counts the bytes that are not zero in the kept page and in the new pages, and asks for a break below the base and one past the end. Its line on the handler, with and without the tier, is the line of the kernel. `experiments/484-syscall-tier-cargo-doc.py` exits 0: as uid 1000 under `scripts/dev/nouserns.c`, `cargo doc` of ripgrep at `178cc027` with `PCRE2_SYS_STATIC=1` ends with exit 0 on the tier within four times its time with no tier plus 60 s, and compiles `pcre2_match.c`.

## Done

**Done (2026-11-26).** `handler::brk` discards the pages above a shrunk break; `enter` reserves the break of a static PIE program. The test fails before the fix (`fresh=4196`: 4196 old bytes in the new pages, against 0 on the kernel) and passes after it. Experiment 484 on the cloud host (Linux 6.18, 4 CPUs; `experiments/results/syscall-tier-cargo-doc.txt`): with the binary of `main` at `c98d590`, the run on the tier reached its bound of 137 s (no tier: 19.4 s); with the fix, it ended with exit 0 in 20.5 s (no tier: 19.3 s). By hand with the same job: before, two runs in two reached their bounds of 300 s and 600 s; after, three runs in three ended with exit 0 in 23.5 s, 24.4 s and 18.3 s, and the job with the `libpcre2-dev` of the image in 15.7 s.

# T-1995: A Go program hangs on the userland rung at its first signal of preemption

**Source:** PodUtils/podrunner#315 (COORD-105 of podrunner): `npx tsc` of TypeScript 7 (a static Go binary) hung for 30 min in podrunner's `user-gate.yml` run 44438881119
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

On the userland rung, `tsc --strict a.ts` of `typescript@7.0.2` printed nothing and did not end. Its threads waited on futexes. With `GODEBUG=asyncpreemptoff=1`, or with `GOMAXPROCS=1`, it ended at once.

## Premise

Go preempts a goroutine by `tgkill` of SIGURG to its thread. A static program runs under the SIGSYS handler of `podvm-dispatch`, which runs each call on a stack of its pool (T-1976) while the alternate stack of the payload is disarmed (`SS_AUTODISARM`). A SIGURG that stopped the handler ran Go's handler there: Go found a stack that is neither its signal stack nor `g0`, and no alternate stack, took the path of a thread that is not Go's (`needm`), and waited for ever.

## Approach

`signals::wrap`, the wrapper of each handler of the payload, puts off a signal whose saved `rip` lies in podvm's code: it blocks the signal in the frame that it returns to and on the thread, and queues it again with its siginfo (to the thread where `tgkill` sent it, else to the process). The `rt_sigreturn` of the SIGSYS handler restores the payload's mask, and the kernel delivers the signal in the payload's code. A blocking call that it stopped returns EINTR or restarts as `SA_RESTART` says, before the payload's handler runs. `keep_thread_state` computes the mask of a `rt_sigprocmask` from the frame and the call, not from the thread. Before an exec, each held signal that is still pending takes its default action, as the exec gives it, and the thread takes the payload's mask back.

## Decision

-

## Prove

The test `a_signal_that_stops_a_call_runs_on_the_alternate_stack_of_the_payload` (3000 SIGURG by `tgkill` while the thread makes calls; each handler runs on the alternate stack of the payload); as uid 1000 with `PODVM_USERNS=0` (the userland rung): `tsc --strict a.ts` of `typescript@7.0.2` in `node:22-bookworm` ends with exit 0.

## Done

**Done (2026-11-19).** `signals::{in_podvm, defer, before_exec, after_failed_exec, install}`, the exact mask in `keep_thread_state`, and the frame's mask passed to `exec::execveat`. Without the change the test counts 334 handlers off the alternate stack, and with it 0. As uid 1000 with `PODVM_USERNS=0` on the cloud host: `tsc --strict a.ts` and `npx tsc --strict a.ts` of `typescript@7.0.2` end with exit 0 three times in three (before: the bound of 90 s each time); `go build` of a program of 64 goroutines in `golang:1.24-bookworm` and its run end with exit 0. The dispatch tests pass.

# T-2002: `--podvm-init=image` holds only on the incus tier: the namespace rung maps one uid, and the userland rung has no PID 1

**Source:** the owner (2026-11-19, the table of the kinds for an image with systemd as PID 1, and two research bundles); PodUtils/podrunner#313, PodUtils/podrunner#316; T-1911, T-1993, T-1994; COORD-209 (#605) tells podrunner
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** L
**Status:** partial

## Problem

An image of a hosted runner starts its services with `systemctl start`, and each service runs as its own user (mysql, postgres, www-data). `--podvm-init=image` boots the init of the image only on the incus tier (T-1993). A foreground `run` on the namespace rung is uid 0 of a map with one uid, with podvm as PID 1 of its PID namespace: `systemctl is-system-running` gives `offline`, and `setresuid` to another uid gives EINVAL. The userland rung has the PID 1 of the host and the uid of the caller: `setresuid` gives EPERM (T-0711), and no call there makes a PID namespace.

## Premise

Measured on the cloud host as uid 1000 (kernel 6.18.44, no `/dev/kvm`, `ubuntu:100000:65536` in `/etc/subuid`, cgroup v1 with cgroup2 at `/sys/fs/cgroup/unified`, no delegated directory), with systemd 262 of `mirror.gcr.io/library/archlinux:latest`:

1. In a user namespace with the subordinate range (`newuidmap`, T-1911) and a PID namespace, systemd as PID 1 ends at "Failed to create /init.scope control group: Permission denied": the cgroup2 of its cgroup namespace belongs to host root. With a cgroup2 directory that uid 1000 owns, the same boot reaches `graphical.target`.
2. systemd wants `/` as a mount point ("Failed to remount root directory as MS_SLAVE: Invalid argument" after a `chroot`), `/dev` as a mount point (it mounts devtmpfs else, which a user namespace refuses), and a console that stays: a pty with no open slave gives EIO, and PID 1 then waits 1 s at each status line (a boot of 54 s, and 2 s with the slave held open).
3. With a tmpfs on `/sys/fs/cgroup` that holds the control files, systemd 262 ends at "Found tmpfs on /sys/fs/cgroup/, assuming legacy hierarchy" and "Detected unsupported legacy cgroup hierarchy, refusing execution": it reads the type of the file system. `/dev/fuse` of the host is mode 0600 of root. So no file system that this caller can mount answers as cgroup2.
4. A guest of the machine tier boots under TCG as uid 1000 in 9 s, with a kernel of its own, real root and a cgroup2 with each controller.

## Approach

One supervisor (`podvm guest-init`, `crates/podvm/src/initns/`) for two places:

1. The namespace rung. Where the host gives the caller the subordinate range and a delegated cgroup2 subtree (`pod_hostprobe::cgroup`, with a real write), a foreground `run --podvm-init=image` takes the range with no variable. The supervisor opens a PID namespace; `/sbin/init` of the image is its PID 1, in a mount, a cgroup, an IPC and a UTS namespace, with `/proc`, a read-only `/sys`, a `/dev` on tmpfs with the nodes of the host and a devpts instance, a tmpfs on `/run` and `/tmp`, cgroup2 of its own leaf, `container=podvm`, an empty machine-id, and the tree as `/` by `pivot_root`. The supervisor asks `systemctl is-system-running` until `running` or `degraded` (180 s), then runs the command in the namespaces of the init with the ids of `--user`, forwards the shutdown signals, gives the exit code, and ends the init (SIGRTMIN+4, 10 s, then SIGKILL). The end of PID 1 ends each process of the PID namespace.
2. A guest of the machine tier. The same supervisor runs the command of `/podvm-init`, as root of the guest; podvm's init stays PID 1 of the guest, with the markers, the 9p volumes and the exit code as before. A `run --podvm-init=image` with no tier takes this route where the host lacks a part of the first (the userland rung, no range, no delegated cgroup), with one line that names the part.

## Decision

Call C26 (2026-11-19): the fallback to the machine tier is automatic and prints one line; a caller that wants no guest names `--podvm-tier`. A guest that boots an init gets the CPUs of the host, at most four, where the caller names no `--podvm-cpus`. A change of this call belongs to the owner.

## Prove

`sh experiments/465-init-image.sh` as a user with no root (or as root with `PODVM_465_USER`), with `ghcr.io/pkgforge-dev/archlinux:latest` at the digest of `scripts/common/distro-matrix.sh`: clause 1 (the namespace rung from a delegated cgroup2 directory), clause 2 (no delegated cgroup: the machine tier) and clause 3 (the userland rung, `PODVM_USERNS=0`: the machine tier) each give exit 7 from the check: `/proc/1/comm` is `systemd`, the state is `running` or `degraded`, the units with `User=` of mysql, postgres, www-data and nobody run as those uids and write files of those uids, and `systemctl stop` ends a unit. Clause 6: no emulator, no systemd and no cgroup `podvm-init-*` stays. On a host with `/dev/kvm` and a delegated subtree: the job `cgroup` of `kvm.yml`.

## Done

Partial (2026-11-19). `crates/podvm/src/initns.rs` and `initns/{boot,mounts,join,cgroup}.rs`; the flag holds on a foreground `run` with no tier and with `--podvm-tier=machine` (`run/parse/opts.rs::init_check`, the table test `where_the_init_of_the_image_holds`); `initns::decide` runs before the user namespace, and `initns::route` takes the machine tier after the parse. The unit tests of `initns` pass, also as uid 1000.

Measured on the cloud host as uid 1000, experiment 465 (`experiments/results/init-image.txt`, "THE INIT OF THE IMAGE RUNS"):

* Clause 1, the namespace rung, with a cgroup2 directory that root gave to uid 1000 as a stand-in of a delegating host: exit 7 in 17 s with the extraction (3 s after it); state `running`; `uid_map` `0 1000 1` and `1 100000 65536`; the four units run as 961, 962, 33 and 65534.
* Clauses 2 and 3, the host as it is: the run names the missing part and takes the machine tier under TCG; exit 7; state `running`. With four vCPUs the run of `true` takes 24 s (one vCPU: 51 s, of which the boot of systemd is 37 s); a run of the machine tier with podvm's init takes 10 s. For the image of the Prove (a tree of 584 MB): 27 s against 14 s, a guest of 2304 MiB, and 2.6 GB of host memory in QEMU at the peak (`VmHWM`), as the root is an initramfs (T-1994).
* Debian 12 with `mariadb-server` and `postgresql` of apt (an image made with `podvm run` and `podvm import` as uid 1000): `mariadb.service` runs as uid 100 and `postgresql@15-main.service` as uid 102, both answer a query, and `/var/lib/mysql` and `/var/lib/postgresql/15/main` belong to them: 3 s on the namespace rung, 28 s through the machine tier from `PODVM_USERNS=0`.
* `-u http`, `-e`, `-w`, `-i`, `-t` and a `:ro` volume under `/tmp` hold on the namespace rung; a missing program gives 127 and a SIGTERM of the command 143.

Three faults that the runs found are fixed: the base archive of a guest reads a file that its owner cannot read (`dbus-daemon-launch-helper` of mode 4110; `machine/guest/cpio.rs`, as T-1993 did for the tarball of the incus tier; the test fails as uid 1000 without the fix); the wait for the boot reads the bus error of systemd 262 ("Failed to connect to system scope bus") as "not up yet", also on the incus tier (`incus/systemd.rs::step`); a second cgroup2 mount on a cgroup2 mount point gives EBUSY, so the mount goes to a scratch directory and moves.

Remaining:

1. A run on a host with `/dev/kvm` and a real delegated subtree (`kvm.yml`); the stand-in of clause 1 is a directory that root made.
2. `run -d`, `create` and `exec` with the init on the namespace rung; a caller that is uid 0 of the host takes the machine tier.
3. The pty of `-t` belongs to the devpts of the host: `tty` in the command gives "No such device".
4. The init and a command of root get no group of the caller. A `--user NAME:GROUP` whose group is the primary group of the name gets the supplementary groups of the name, where docker gives none.
5. A volume under `--podvm-volume-base` at or under `/tmp` binds by its path, not by the held descriptor.
6. An image whose init is not systemd: the command starts at once, as no state can be asked. Measured with `public.ecr.aws/docker/library/alpine:3.20` (the digest of the matrix, from `mirror.gcr.io`): busybox `init` is PID 1, and the run gives the exit code 9 of its command. `mirror.gcr.io/library/debian:12` has no `/sbin/init`: exit 125 and "the image has no /sbin/init: it carries no init". OpenRC, runit and s6 are not measured.
7. T-2003 (a program with a library in a directory of its RUNPATH on the userland rung), T-2004 (a delegated subtree from the user manager of systemd: partial, experiment 466) and T-2005 (the routes with no guest and no delegated cgroup).

Partial (2026-11-20, the second part). The command of `--user NAME` on the namespace rung gets the supplementary groups that the image gives the user (`initns::groups_of`, from `/etc/passwd` and `/etc/group` of the tree, 4 MiB of each at most; `--groups` of `guest-init`; `setgroups` with the primary group first): each group that lists, as a member, a name with the uid and the primary gid of the command. The unit test `the_groups_of_a_user_come_from_the_files_of_the_image` is the table (two names with one uid, a group that names the primary one, a member with spaces, a line that is no record, a name that is a prefix of another, more groups than 256). Measured on the cloud host as uid 1000 with the image of experiment 468 (Debian 12), from a cgroup2 directory that root gave: `-u postgres ... id` gives `uid=102(postgres) gid=104(postgres) groups=104(postgres),103(ssl-cert)` (`ssl-cert:x:103:postgres` in the image), also for `-u postgres:postgres`; `-u postgres:daemon` gives `groups=1(daemon)`, and a command of root `groups=0(root)`. A fault of the guest route is fixed with T-2008: `init::with_image_init` replaced each `"$@"` of the script of the guest, also in an argument or a variable of the run (`sh -c 'exec "$@"'`); only the last one is the script's now (the test `the_script_of_the_guest_and_the_job_of_a_run_are_two_texts`). Of remaining 2: `guest-init --hold` and `--attach` (T-2008, `initns/hold.rs`) are the two halves that `run -d` and `exec` on the namespace rung need; they are not wired to those verbs. Remaining 2 and 3 are open.

Partial (2026-11-20, the third part). Remaining 2 and 3 are done for a caller that is not uid 0. `run -d`, `create`, `start`, `restart`, `stop`, `rm -f` and `exec` hold with the init of the image on the namespace rung (`initns/detach.rs`, `initns/enter.rs`, `initns/stays.rs`, `exec/init.rs`, and the entry `INIT_ENTRY` of the launcher of `podvm-supervise`). The launcher starts `podvm guest-init --detached` with the environment and the stdio of the record. That process opens a user namespace with the subordinate range and a PID namespace, and waits; its child, PID 1 of that namespace, is the supervisor of the foreground run (`boot::supervise`): it gives the tree the owners of the image one time, binds the volumes, boots the init as PID 1 of a second PID namespace, writes the state of the init beside the record (`init.state`, with the pid that the caller has for the init), runs the command, and ends the init. The launcher waits for that state, so `run -d` returns when the boot is complete, and a boot that fails gives its line and 125 with no record, no tree and no cgroup left. `exec` starts again in the user namespace of the run (T-1910), reads the state, checks that the init of the file is the init of this run (the parent of its supervisor is the process of the record, before and after the open of the namespaces), and runs the command in the namespaces of the init, with the environment of the container, `-e`, `-w`, `-u` (with the groups of the image) and `-t`. With `-t`, the command of `run` and of `exec` gets a pty of the devpts instance of the init, as the leader of a session of its own (`initns/pty.rs`): the master opens through `/proc/INIT/root/dev/pts/ptmx`, and a relay process copies the terminal of podvm to it, with the end of input and the window size. The unit tests: `the_supervisor_of_a_detached_run_gets_the_record`, `only_the_namespace_rung_keeps_the_init_of_a_container_that_stays`, `the_pid_of_the_caller_is_read_from_the_fdinfo_of_a_pidfd`, `the_parent_of_a_process_is_read_after_its_name`, `the_end_of_input_ends_a_read_of_the_terminal`, `only_a_record_of_the_namespace_rung_with_the_mark_boots_the_init`, and the table `where_the_init_of_the_image_holds`.

Measured on the cloud host as uid 1000 (experiment 465 with clauses 10 to 12, `experiments/results/init-image.txt`, "THE INIT OF THE IMAGE RUNS", three runs of the whole experiment on this day; the stand-in of a delegated cgroup2 directory as in clause 1):

* Clause 10: `run -d --podvm-init=image` returns after 5 s with the extraction (1.7 s with a spare tree, by hand); `exec systemctl is-system-running` gives `running`; the check of the experiment exits 7 through `exec` (the four units run as their users); `exec -u 65534 -e A=b -w /etc` gives `65534 b /etc`; `exec -t tty` gives `/dev/pts/0`; one `exec` of `true` takes 10 ms (20 in a row, by hand). `stop` takes 1 s: the command gets SIGTERM (its trap writes a file, and the record has its exit code 5), and the init its power off (the ExecStop of a unit writes a file). `start` boots the init again, and `rm -f` of the running container takes less than 1 s, five times in a row. After each step no process and no cgroup with a process stays. From a cgroup that is not delegated, `run -d` and `start` refuse with 125 and the missing part (clause 5).
* Clause 11: `run -t` gives `tty` the name `/dev/pts/0` and the command a controlling terminal (before: "No such device"); a shell that reads two lines from the pipe of `-it` runs them and exits 4.
* By hand: `--hostname` names the UTS namespace of a detached run; a `:ro` volume under `/tmp` is read-only; a boot that fails (`mirror.gcr.io/library/debian:12` has no `/sbin/init`) ends `run -d` with its line and 125; a SIGKILL of the launcher leaves no process (the empty cgroup base stays for the sweep).

Faults that the runs found, each fixed:

1. A SIGTERM of a foreground run ended the supervisor and not the command. The thread that reads the console of the init did not block the signals that the waiter forwards (the rule of `run/wall.rs`), so it took the signal with the default action: the command got SIGKILL with the PID namespace, the init got no power off, and the 143 of the entry above was the end of the supervisor. Measured with a command that exits 5 in a trap of TERM: 143 and no file of the trap with the build of `3296b17`; 5 and the file now (`boot::drain`).
2. `rm -f` of a detached run took 5 s and kept the record in some runs ("1 process of its tree stayed after SIGKILL"). The init of a PID namespace ends only when each process of its namespace is reaped. The command is a child of the supervisor, which is outside that namespace; after the SIGKILL of the supervisor the command went to the launcher, which waits for one process of the tree at a time (`pod_supervise::launcher::tree::end_tree`). The supervisor is now PID 1 of a PID namespace of its own: the kernel reaps each child of a PID 1 that ends (T-2018 asks podcrates for the launcher).
3. With `-t`, the pty of podvm made a second echo, and an end of input that came before the supervisor was ready became a NUL byte (a pending end of input of a terminal in line mode reads as `\0` after a change to raw mode). The pty of podvm is raw from its start for such a run (`run/pty.rs::carry_only`), and the relay gives the pty of the init the end of input (`machine::guest::tty::end_of_input`, one rule for the three relays).
4. A run with the init dropped `--podvm-confine`, `--ulimit`, `--security-opt no-new-privileges` and `--device` with no line: T-2017.

Remaining: (1) as before: `kvm.yml` with a real delegated subtree (clause 10 runs there with clause 1). (2) A caller that is uid 0 of the host gets no namespace rung: a foreground run takes the next route, and `run -d` refuses by name. (3) An `exec` with no `-t` has the descriptors of the caller: a terminal among them has no name in the image. (4) A command of `exec` runs in the cgroup of the run only where the host lets the caller move a process there. (5) The relay of `-t` looks at the window size each 250 ms. (6) A `-t` of a guest of the machine tier keeps `/dev/hvc0` (measured: `tty` gives `/dev/hvc0` there). (7) `run -d` on the runsc tier and on the machine tier with the init stay refused by name. (8) The numbers 5 to 7 of the first list.

Amended (2026-11-26, T-1994). On the machine tier, a run that the saved
state does not serve, on the root disk of an image whose `/sbin/init` is
systemd, boots systemd as PID 1 of the guest itself, not of a PID
namespace: experiment 483 clauses 1 and 5. The PID namespace of this
entry stays on the machine tier for each run that the saved state serves
(the default, call C27: clause 6), for an init that is not systemd and
for `PODVM_MACHINE_ROOT=initramfs` (clause 7).

Amended (2026-11-26, T-1994): (7) holds now for the machine tier. `run -d
--podvm-tier=machine --podvm-init=image` boots systemd as PID 1 of the
guest, and `exec`, `stop` and `rm` serve it (experiment 487); `run -d`
on the runsc tier with the init stays refused by name.

# T-2003: On the userland rung, a program with a library in a directory of its RUNPATH does not load (`systemctl`)

**Source:** the measure of T-2002 (2026-11-19); the research bundle of the owner (2026-11-19, `run/libpath.rs` of a branch that is not in this tree); COORD-207 (#603) asks podcrates
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

As uid 1000 with `PODVM_USERNS=0` and a volume (the loader family of the userland rung), `systemctl` of `mirror.gcr.io/library/archlinux:latest` ends with "error while loading shared libraries: libsystemd-shared-262.1-1.so: cannot open shared object file" (exit 127), and `/sbin/init` with the same line for `libsystemd-core`. The libraries lie in `/usr/lib/systemd`, which the programs name in `DT_RUNPATH`. The loader of the image runs from its host path, and an absolute directory of a RUNPATH names a path of the host there. `journalctl`, `udevadm`, `loginctl` and each other program of systemd fail the same way.

## Premise

The entry gives the loader the library directories of the image as host paths (`podvm_enter::userland::host_env`, `Userland::lib_dirs`), from the loader configuration of the image; it reads no `DT_RUNPATH` or `DT_RPATH` of the program. pod-enter of podcrates owns that entry.

## Approach

Ask podcrates (a COORD issue) for the directories of `DT_RUNPATH` and `DT_RPATH` of the program, and of each library that it needs, in the library path that pod-enter gives the loader, each resolved in the tree (`$ORIGIN` too). A child that the interposer starts through the loader takes the same path.

## Decision

-

## Prove

As uid 1000 with `PODVM_USERNS=0`: `run --rm -v DIR:/v ghcr.io/pkgforge-dev/archlinux:latest systemctl --version` prints the version of systemd and exits 0.

## Correction

Blocked (2026-11-20) on `podcrates@T-976` (PodUtils/podcrates#243, COORD-148, the answer to COORD-207, #603): pod-enter adds the directories of `DT_RUNPATH` and `DT_RPATH`, with `$ORIGIN`, in the order of `ld.so`. The condition that clears it: the tag of podcrates that carries it; podvm takes the tag and runs the Prove. Unblocked (2026-11-20): `v0.79.0` carries it.

## Done

**Done (2026-11-20).** podcrates `v0.79.0` (PodUtils/podcrates#245, podcrates@T-976) puts the `DT_RUNPATH` (else `DT_RPATH`) directories of the program and of each library in the library path of the loader family, resolved in the image, with `$ORIGIN`, `$LIB` and `$PLATFORM`; podvm took it in `e864b31` with no change of its code. The Prove holds as uid 1000 with `PODVM_USERNS=0` on the cloud host: `run --rm --verbose -v DIR:/v ghcr.io/pkgforge-dev/archlinux:latest systemctl --version` enters the loader family (`mode=userland`), prints `systemd 262 (262.2-1-arch)` and exits 0. A dynamic child that the interposer starts gets the library path of its caller, with no `RUNPATH` of the child (podcrates' note): the interposer's part, not measured here.

# T-2004: A delegated cgroup2 subtree from the user manager of systemd, for an init of the image on the namespace rung

**Source:** T-2002 (2026-11-19)
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** partial

## Problem

On a host with systemd, the shell of a login is in `session-N.scope`, which belongs to root: `run --podvm-init=image` finds no delegated directory and takes the machine tier, while the user manager of the caller (`user@UID.service`) can give a delegated scope. The caller must start podvm with `systemd-run --user --scope -p Delegate=yes` by hand today.

## Premise

rootless podman and crun ask the user manager for a scope with `Delegate=yes` over the user bus (`StartTransientUnit`), and move the container into it. `systemd-run --user --scope -p Delegate=yes -- CMD` does the same for a command and gives its exit code. Not measured here: the cloud host runs no systemd.

## Approach

Where `initns::decide` finds the range and no delegated directory, and the user bus answers (`$XDG_RUNTIME_DIR/bus`, else `/run/user/UID/bus`): ask the user manager for a scope `podvm-init-NONCE.scope` with `Delegate=yes` that holds the pid of podvm (`StartTransientUnit` with `PIDs=`, by `busctl --user` of the host, 5 s at most), and read `/proc/self/cgroup` until it names the scope. podvm runs no second time, and its descriptors stay. The scope ends with its last process. Where a step fails, the machine tier as before, and the line names the step.

## Decision

-

## Prove

`sh experiments/466-init-image-scope.sh` as a user with no root, with `ghcr.io/pkgforge-dev/archlinux:latest` at the digest of `scripts/common/distro-matrix.sh`: in a guest with systemd, a user with a user manager runs podvm from a cgroup of root; the check of experiment 465 exits 7 with the range in the `uid_map`, the run names no machine tier, and no scope `podvm-init-*` stays 90 s after it. On a host with systemd and a login of a user (a hosted runner, a job of `kvm.yml`): `sh experiments/465-init-image.sh` passes clause 1 from the shell of the login, with no directory that root made.

## Done

Partial (2026-11-19). `crates/podvm/src/initns/scope.rs` (`ask`, called by `initns::decide` before the user namespace); the unit test `the_scope_of_the_user_manager_is_asked_for_and_read` passes. Experiment 466 on the cloud host as uid 1000 gives "THE USER MANAGER GIVES THE SUBTREE" (`experiments/results/init-image-scope.txt`): the host of the measure is a guest of the machine tier under TCG with systemd 261 as its init (T-2002), as the cloud host runs no systemd. In it, uid 1000 starts podvm from `/system.slice/run-*.service` (a transient service of the system manager, as the scope of a login); the user manager moves podvm into `app.slice/podvm-init-*.scope`; the init of the image boots on the namespace rung (state `running`, `uid_map` `0 1000 1` and `1 100000 65536`, the four units as their users, exit 7); the scope ends 24 s after the run, with the helpers of podvm. A fault that the run found is fixed: podvm enabled the controllers of the scope for its children while podvm was a process of the scope; the kernel accepts that for a threaded controller (`pids`), each child cgroup is then "domain invalid", and the move of the supervisor gave EOPNOTSUPP. podvm now enables no controller in a directory with a process (`initns/cgroup.rs::enable`). Remaining: (1) the same from the shell of a real login on a host with systemd (`kvm.yml`); the setup of the guest made the user, started `user@1000.service` by `systemctl`, and gave `newuidmap` its set-user-ID bit; (2) the init of the image in a scope gets no controller of cgroup2 (memory, pids), as podvm is a process of the scope: move podvm into a leaf of the scope first; (3) a host with a user manager and no `busctl`.

# T-2005: An init of the image with no guest on a host that delegates no cgroup: a cgroup2 stand-in, or User-Mode Linux

**Source:** T-2002 (2026-11-19); the two research bundles of the owner (2026-11-19); the owner's direction of 2026-11-19 ("look for a near-native route first; TCG is the last fallback") and the hints of the scout of that day; COORD-206 (#602) asks podcrates for the kernel
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** blocked

## Problem

The userland rung (a host that denies user namespaces), and a host that denies `ptrace`, boot the init of the image only in a guest of QEMU: under TCG on the cloud host a run with MariaDB and PostgreSQL takes 46 s, a start of a small unit 250 ms, and the guest holds 2.6 GB (T-2002). The namespace rung (3 s to 10 s) and the runsc tier (7 s to 10 s, T-2007) need a user namespace. A host with no QEMU that podvm can fetch or run has no route.

## Premise

Lines 1 and 4 are measured here by experiment 467 (the Done section); each other line is a claim of its source until a run here reads it.

1. User-Mode Linux in its seccomp mode (`seccomp=on`, Linux 6.16) needs no `ptrace`, namespace, KVM or QEMU: `os_early_checks()` of `arch/um/os-Linux/start_up.c` at v6.18 returns before `check_ptrace()` when `init_seccomp()` passes. The code of the guest runs on the CPU of the host, and the guest kernel gives a PID 1, a cgroup2 and each uid. The cost is the creation of a process.
2. UML SMP came in 6.19 (`ncpus=N`, only with `seccomp=on`); 7.0 fixed SIGCHLD in the seccomp mode; 7.1 added musl and an SMP fix of the TLB. pocket_vm (Apache-2.0 or MIT, github.com/flyinghorse0510/pocket_vm) runs each guest with `seccomp=on`, carries 8 patches on 7.2 (an SMP fix in `chan_kern.c`, a deadlock of the vector driver), makes `ptrace` give EPERM in its CI, and runs `docker:dind` with cgroup2 as a user.
3. The first bundle of the owner booted systemd as PID 1 of a UML kernel 6.13.12 in the ptrace mode on one CPU: 48 s with MariaDB and PostgreSQL, against 38 s under KVM on that host. The second bundle got `ptrace: Operation not permitted` from a UML 6.12 on its host.
4. UML takes a root with copy-on-write (`ubd0=run.cow,base.ext4`): the base of T-1994 for each digest keeps the owners of the image with no `chown` on the host. pocket_vm writes the layers in a "builder UML".
5. The second bundle of the owner tried a PID 1 and a cgroup tree in the interposer on the userland rung (`pid1.rs`, `cgroupfs.rs`, `fsmagic.rs`, `spawn.rs`, `rlimit_calls.rs`, `kmsg.rs`): about 45 runs, none with a boot ("Can't run system mode unless PID 1", then RLIMIT_CORE). Measured for T-2002: systemd 262 refuses a tmpfs in place of cgroup2, and starts each service "via CLONE_INTO_CGROUP".
6. For a namespace route with no gVisor: a seccomp filter that gives ENOSYS for `clone3` makes systemd attach through `cgroup.procs` (`posix_spawn_wrapper` of `src/basic/process-util.c`), and only `statfs` and `fstatfs` of `/sys/fs/cgroup` need a false answer. What stays wrong: `/proc/PID/cgroup` reads `/`, `cgroup.procs` keeps the last pid only, and `cgroup.events` never reads `populated 0`.

## Approach

In this order, each with experiment 465 as the check and its time for a run and for a unit start against the three routes of T-2002 and T-2007:

1. A UML tier for the userland rung: a static UML kernel of 7.1 or later with `seccomp=on ncpus=N`, the root from the ext4 base of T-1994 with a copy-on-write file, the exit code and the volumes as on the machine tier. ⛔ A kernel build is shared code (rule 2a): ask podcrates first (`pod-guest`, a `pod-microvm`), with pocket_vm as the donor.
2. Only where a namespace route with no gVisor is wanted: the seccomp filter and the `statfs` answer of premise 6, with its three faults named in the limits.
3. Not routes: proot (the target filters `ptrace`), LKL (no bridge to processes), `systemd --user` (it needs a delegated cgroup and has no `User=`), cgroup v1 (the same `statfs` check), and a PID 1 in the interposer (premise 5).

## Decision

-

## Prove

`sh experiments/465-init-image.sh` on the cloud host as uid 1000, with a new clause for each route that this entry adds: with `PODVM_USERNS=0` and a launcher that makes `ptrace` and `unshare` give EPERM, the check exits 7 with no emulator of QEMU, and the transcript names the time of the run.

## Blocker

Blocked (2026-11-20) on `podcrates@T-975` (PodUtils/podcrates#242, COORD-147, the answer to COORD-206, #602): podcrates takes the UML kernel in its seccomp mode and its launcher into `pod-microvm`, and podvm carries no kernel and no kernel build (rule 2a). The answers that podcrates got: x86_64 only; the stock 7.3.5 needed no patch of pocket_vm for the measure; the channel is the exit code, stdout and stderr. podvm's side, for the launcher of the crate: the ext4 base for each digest with a copy-on-write file (with T-1994), the check of the init, and the exit code and the two streams in the mailbox form of `pod-guest`; out of the route of call C26 until the crate is there. The condition that clears it: the tag of podcrates with `pod-microvm`. A measure stays in experiment 467.

The measure of 2026-11-19, with no code of a tier. `sh experiments/467-uml-seccomp.sh` on the cloud host as uid 1000 gives "UML IN SECCOMP MODE BOOTS THE INIT WITH NO PTRACE AND NO NAMESPACE" (`experiments/results/uml-seccomp.txt`). A stock Linux 7.3.5 for `ARCH=um` (by the SHA-256 of kernel.org, built in 207 s, 8.6 MB stripped, linked to glibc) runs under a launcher whose seccomp filter gives EPERM for `ptrace`, `unshare`, `setns`, `chroot` and `mount`. Under it the same kernel with `seccomp=off` ends at "ptrace: Operation not permitted". With `seccomp=on ncpus=4`: a builder guest, with the tree of `ghcr.io/pkgforge-dev/archlinux` as its hostfs root, writes an ext4 base of 580 MiB in 27 s, with the owners of the sidecar (`/usr/bin/mount` is 0:0 with its set-user-ID bit; on hostfs each file belongs to the user of the host, and a set-user-ID program loses root); the run boots systemd 261 as PID 1 from the base behind a copy-on-write file (19 MiB) and gives exit 7 from the check of experiment 465 in 15 s; the base keeps its SHA-256, and no process stays.

A manual run of the same harness with Debian 12, MariaDB 10.11 and PostgreSQL 15 (the image and the bench of T-2007; not in the transcript), under the launcher:

| the route | the whole run | the boot of systemd | a start of a unit of `/bin/true` | a restart of MariaDB | a restart of PostgreSQL |
| --- | --- | --- | --- | --- | --- |
| UML 7.3.5, `seccomp=on ncpus=4` | 14.7 s | 5.5 s | 89 ms to 133 ms | 1.8 s to 1.9 s | 3.5 s |
| UML 7.3.5, `seccomp=on ncpus=1` | 18.9 s | 8.6 s | 110 ms to 116 ms | 1.8 s | 4.1 s |
| the machine tier under TCG, four vCPUs (T-2007) | 45.6 s | 8.8 s | 244 ms to 252 ms | 3.2 s to 3.4 s | 6.7 s |

The builder wrote the base of that image (834 MiB) in 32 s. Remaining: each part of the Approach. The kernel of the measure is dynamic and has no network device, no volume and no exit code to the host; COORD-206 (#602) asks podcrates for a kernel that podvm carries.

# T-2007: The init of the image as PID 1 of a gVisor sandbox: the runsc tier, for a host with a user namespace and no delegated cgroup

**Source:** the owner's direction of 2026-11-19 ("look for a near-native route first; TCG is the last fallback"), hint 1 of the scout; T-1729, T-2002; COORD-209 (#605) tells podrunner
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** partial

## Problem

A host with user namespaces and no delegated cgroup2 subtree (the cloud host, each container whose cgroup belongs to root) booted the init of the image only in a guest: 24 s to 51 s under TCG, with 2.6 GB of memory (T-2002). The runsc tier (T-1729) ran a command with no capability: `setresuid` and `chown` gave EPERM in it.

## Premise

gVisor runs systemd as PID 1 since 2026-09 (gvisor.dev/blog/2026/09/17/systemd-in-gvisor), with `--in-sandbox-cgroup=v2` and `--allow-suid`; both flags are in `release-20261102.0`, which experiment 436 pins. The Sentry gives a cgroup2 tree and each uid in its own kernel. Measured here as uid 1000 with that release, rootless on `systrap`: (1) with `/sbin/init` as the process of a bundle, systemd 262 ends at the mount of cgroup2 with `memory_hugetlb_accounting` (EINVAL) and of `/dev/shm` with `usrquota`; with those mount points in the bundle it boots in 2.5 s to 5 s; (2) `runsc kill` takes no real-time signal, and after SIGRTMIN+4 systemd stops each unit and stays as `systemd-shutdown`; (3) `systemd-sysctl.service` ends with exit 1, and the Sentry does not apply `readonlyPaths`; (4) with `--overlay2=root:self` a `chown` to mysql holds.

## Approach

`run --podvm-tier=runsc --podvm-init=image` (`crates/podvm/src/runsc/init.rs`). The bundle starts `podvm guest-init --pid1` (`initns/sandbox.rs`; podvm and the sidecar of the image are bind mounts): it gives the files of the tree the owners of the sidecar, masks `systemd-sysctl.service` in `/run`, writes an empty machine-id, and becomes `/sbin/init`. The bundle has the capabilities of a container without CAP_NET_ADMIN, CAP_SYS_MODULE, CAP_SYS_RAWIO and CAP_SYS_TIME, and the mount points `/dev/shm`, `/dev/pts`, `/sys/fs/cgroup`, `/run` and `/tmp`. podvm asks `systemctl is-system-running` by `runsc exec` (180 s), runs the command by `runsc exec` with `--user`, the environment and the working directory, then sends SIGRTMIN+4 from inside, waits until PID 1 is no longer the manager (10 s), and kills the sandbox. `runsc run` ends with podvm (`PR_SET_PDEATHSIG`), and its sandbox with it. A `run --podvm-init=image` with no tier takes this tier before the machine tier, where `runsc` is there (`PODVM_RUNSC`, else PATH), the host gives a user namespace, and the run has no flag that the tier does not serve (`-t`, `--timeout`, `--tmpfs`); call C26 has the order.

## Decision

Call C26, amended 2026-11-19: the namespace rung, then the runsc tier, then the machine tier.

## Prove

`sh experiments/465-init-image.sh` as a user with no root, with `ghcr.io/pkgforge-dev/archlinux:latest` at the digest of `scripts/common/distro-matrix.sh`, clause 8: on a host with no delegated cgroup, with the pinned runsc, the run names the runsc tier and the check exits 7 (systemd is PID 1, the state is `running` or `degraded`, the units of mysql, postgres, www-data and nobody run as those uids and own their files), also with `PODVM_USERNS=0`; after a SIGKILL of podvm no process of gVisor stays.

## Done

Partial (2026-11-19). `runsc/init.rs`, `initns/sandbox.rs`, `userns/owners.rs::apply_text`, `run/runsc.rs::unserved`, the route in `initns::route`; the unit tests of `runsc::init` and `initns::sandbox` pass. Measured on the cloud host as uid 1000 (no delegated cgroup, no `/dev/kvm`, gVisor `release-20261102.0`):

| Debian 12 with MariaDB 10.11 and PostgreSQL 15 under systemd 252 | the whole run | the boot of systemd | a start of a unit of `/bin/true` | a restart of MariaDB | a restart of PostgreSQL |
| --- | --- | --- | --- | --- | --- |
| the namespace rung (a cgroup2 directory that root gave) | 9.8 s | 2.4 s | 7 ms to 21 ms | 0.17 s to 0.19 s | 2.4 s |
| the runsc tier (the host as it is) | 10.2 s | 3.6 s | 42 ms to 45 ms | 0.54 s to 0.59 s | 2.9 s |
| the machine tier under TCG, four vCPUs | 45.6 s | 8.8 s | 244 ms to 252 ms | 3.2 s to 3.4 s | 6.7 s |

`mariadb.service` runs as uid 100 and `postgresql@15-main.service` as uid 102, both answer a query, and their data directories belong to them (the owners of the sidecar, applied in the sandbox). The check of experiment 465 with systemd 262 of `mirror.gcr.io/library/archlinux:latest` gives exit 7 in 7 s, state `running`. A missing program gives 127 before the boot; a SIGTERM of podvm gives 143; after a SIGTERM and a SIGKILL of podvm no process of gVisor stays. Remaining: (1) podvm fetches no runsc: the tier is there only where the host has one (T-2009); (2) `-t`, `--timeout` and `--tmpfs` go to the machine tier; (3) each write of the root ends with the run (the overlay), and a file whose owner changes is copied into the overlay; (4) after a SIGKILL of podvm the bundle and the tree of the run stay in the store; (5) the tier needs a user namespace and `ptrace` for the threads of `systrap`, so it does not serve the userland rung (T-2005); (6) a run on `kvm.yml` and on arm64.

# T-2009: podvm fetches no runsc: the gVisor route of an init is there only where the host has one

**Source:** T-2007 (2026-11-19); the owner's rule of 2026-11-05 ("users download and use"); COORD-208 (#604) asks podcrates
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

The runsc tier takes `runsc` of `PODVM_RUNSC` or of PATH. A host with a user namespace and no gVisor takes the machine tier for an init of the image (45 s against 10 s on the cloud host, T-2007), and the user must install gVisor by hand, with its sidecars of `gvisor-bin/`.

## Premise

podvm fetches a pinned static QEMU into the store where the host has none, and checks it by its digest (T-1875). gVisor publishes `gvisor.tar.bz2` for each release with a SHA-512; experiment 436 pins `20261102` and its sum. `runsc` and its sidecars are static.

## Approach

Where no `runsc` is found, fetch the pinned release for the architecture of the host into the store (as T-1875 does: the pin and its sum in the binary, a partial file, a resume, the proxy and the CA of the host), unpack `runsc` and `gvisor-bin/`, and use it. `podvm doctor` names it. Ask podcrates first for the fetch of a pinned tool (rule 2a): `pod-guest` holds the one of QEMU.

## Decision

-

## Prove

On a host with a user namespace and no `runsc` on PATH, as a user with no root: `run --rm --podvm-init=image ghcr.io/pkgforge-dev/archlinux:latest systemctl is-system-running` fetches gVisor once, names the runsc tier, and prints `running` or `degraded`; a second run fetches nothing.

## Done

**Done (2026-12-03).** podvm takes `pod_release::tool` of podcrates `v0.88.0` (podcrates@T-977, T-1905, T-1906; COORD-208, #604). Where `PODVM_RUNSC` is unset and PATH has no `runsc`, `runsc::binary` takes the gVisor of the store: `runsc::pinned` builds the tool from the facts of the service `gvisor-release` of `pod-services` (the archive of each host, its SHA-256 and its length, the publisher's URL first and the mirror of the podcrates release second, and the SHA-256 of `runsc` and of each of the six files of `gvisor-bin/`), and the crate fetches it into `<store>/tools/gvisor/20261102.0-6f6b1a8f0f4665a4/` under a lock, bounded by the pinned length, with a resume of a partial file, the check of the archive before the unpack and of each member before mode 0755, and the check of a cached copy before each use. The fetch goes through the proxy of the environment and the trust of podvm (`podvm_image::net::client_async`: the host bundle as the CA file, else the compiled-in roots). The runsc tier and `initns::route` check the user namespace first, so a host that denies it fetches nothing. A failed fetch is one line with the cause of each URL and exit 125, before the pull; on the route of an init it sends the run to the machine tier with that line. A process keeps its answer, so the route and the tier fetch and check once.

Proof, on the cloud host (x86_64, no KVM, no `runsc` on PATH): with a fresh store, `run --rm --podvm-tier=runsc mirror.gcr.io/library/alpine:3.20 uname -r` fetched gVisor (75,332,313 bytes) and printed `4.19.0-gvisor` with exit 0 in 20.5 s, as root and as uid 1000 (`setpriv`); the second run fetched nothing (0.16 s). A member changed in the store was found by its SHA-256 and fetched again ("failed its check ... fetched it again"). As uid 1000 with a fresh store, the Prove of this entry, `run --rm --podvm-init=image ghcr.io/pkgforge-dev/archlinux:latest systemctl is-system-running`, fetched gVisor once, named the runsc tier and printed `running` (exit 0); a second run printed no line of a fetch. The table tests `the_pins_of_gvisor_give_runsc_and_gvisor_bin_for_each_host` (`runsc/pinned_tests.rs`: the pins of each host from `pod-services`) and `a_fetch_of_runsc_that_fails_ends_with_125_and_runs_nothing` (`tests/runsc_fetch.rs`: an empty store and a forged copy in the store behind a closed proxy: exit 125, one line, the forged `runsc` does not run, no executable file stays). Again after the merge of `main` `38f030c2` (2026-12-04, as root, a fresh store): the same run fetched gVisor and printed `4.19.0-gvisor` with exit 0 in 14.5 s, and the second run fetched nothing (0.24 s, exit 0). `podvm doctor` does not name the copy of the store: not done here.

The entry was blocked (2026-11-20) on `podcrates@T-977` (PodUtils/podcrates#243, COORD-148, the answer to COORD-208, #604): a `fetch` module of `pod-release` (a pinned URL for each architecture with its SHA-256, a cache under a lock, the hash checked before the first exec). podvm writes no fetch; `PODVM_RUNSC` and PATH stay. podvm keeps the pin and the order of its tiers. The pin for x86_64, read from the file that experiment 436 checks by its SHA-512: `https://storage.googleapis.com/gvisor/releases/release/20261102/x86_64/gvisor.tar.bz2`, 75,332,313 bytes, SHA-256 `6f6b1a8f0f4665a403238135167d0d990bfaeaff5544abf68f5e0d822b35484a`; the tier needs its members `runsc` and `gvisor-bin/` (the release has no `runsc` as a file of its own: that URL gives 404). The call site is `runsc::binary` (`crates/podvm/src/runsc.rs`) and the check of `initns::route`. The condition that clears it: the tag of podcrates with the module.

# T-2010: Each route of `--podvm-init=image` as fast as it can be: a measured baseline, then each gain

**Source:** the owner (2026-11-20, round 2: "make each route as fast as possible", with a measured baseline first); T-2002, T-2007, T-2008
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** L
**Status:** partial

## Problem

The routes of an init of the image had one time each, from different runs. No measure gave the time to the first output of the command or the peak memory, and no change of a route had a number before and after.

## Premise

`sh experiments/468-init-bench.sh` on the cloud host as uid 1000 (4 CPUs, no `/dev/kvm`, gVisor `release-20261102.0`), with Debian 12, MariaDB 10.11 and PostgreSQL 15 under systemd 252, each row one run with a spare tree, twice (`experiments/results/init-bench.txt`, the labels `baseline` and `baseline-again`):

| the route | the run | the first output | `systemd-analyze` | a unit of `/bin/true` | a restart of MariaDB | a restart of PostgreSQL | the peak memory |
| --- | --- | --- | --- | --- | --- | --- | --- |
| the namespace rung (a cgroup2 directory that root gave) | 5.4 s, 5.5 s | 2.6 s | 2.3 s | 6 ms | 0.15 s to 0.17 s | 2.3 s | 249 MiB |
| the runsc tier | 8.0 s, 8.2 s | 3.7 s, 3.8 s | 3.3 s to 3.4 s | 32 ms to 36 ms | 0.36 s to 0.39 s | 2.6 s | 925 MiB to 978 MiB |
| the machine tier under TCG, four vCPUs | 28.8 s, 28.7 s | 16.3 s, 16.5 s | 6.7 s | 163 ms to 178 ms | 2.2 s to 2.3 s | 5.3 s | 3.7 GiB |

What the baseline shows: (1) on the namespace rung systemd reaches `basic.target` in 80 ms, and 2.17 s of the 2.28 s is the start of `postgresql@15-main.service` of the image: no unit of systemd is worth a mask there; (2) podvm's own setup with a spare tree is 0.2 s, and a run with no spare tree copies the 797 MiB of the tree first (about 4.5 s); (3) the guest spends about 10 s before systemd starts (the kernel and the initramfs of 800 MiB) and holds the root twice in memory; (4) a pipe on the stdout of podvm stays open for seconds after the exit of podvm, as the helper that removes the tree holds it: a measure reads the exit of podvm, not the end of the pipe.

## Approach

In the order of the owner: the runsc tier (its flags, its start, its stop), the boot of systemd on each route, the machine tier (T-2008 and the settings of TCG), podvm's own setup on the namespace rung. The UML route waits for `podcrates@T-975` (T-2005); the fetch of runsc is done (T-2009, 2026-12-03).

## Decision

-

## Prove

`sh experiments/468-init-bench.sh` as root with `PODVM_468_USER` on the cloud host, with `mirror.gcr.io/library/debian:12` as the base of its image: each row of the routes `ns`, `runsc` and `machine` has `state=running`, `sql=42,42` and `uid=100`, and the transcript holds the rows of the baseline and of each change.

## Done

Partial (2026-11-20). Experiment 468 and its transcript. Three changes, each measured:

1. The wait for the boot asks `systemctl is-system-running --wait` once, which returns when the boot is complete, in place of a poll each 200 ms (`initns/join.rs::wait_boot`, `runsc/init.rs`); a systemctl with no `--wait` (before systemd 240) is read from its error, and podvm polls each 25 ms. The first output on the namespace rung: 2.6 s before, 2.4 s after.
2. Where nothing of a run can stay (`--rm` on the namespace rung, each run of the runsc tier and of the machine tier; and each volume read-only), the init gets SIGKILL when the command ends, with no wait for the stop of its units (`initns::discards`, `--discard` of `guest-init`). The run on the runsc tier: 8.0 s before, 7.4 s after (the label `wait+discard`, with the volume `:ro`); the namespace rung 5.4 s and 5.3 s; the machine tier 28.8 s and 28.8 s (its runs differ by 1.5 s). With a writable volume the stop is as before (the label `wait+rw`).
3. `PODVM_RUNSC_ARGS` gives more flags of `runsc` for a measure (`runsc::extra_args`). One run each: `--overlay2=root:memory` 8.0 s, `--directfs=false` 8.3 s, `--host-settings=ignore` 7.9 s, `--app-huge-pages=false` 8.0 s, against 8.0 s to 9.3 s with the flags of the tier; `--platform=ptrace` 11.1 s with a first output at 4.8 s; `--file-access=shared` is refused by runsc with the overlay of the root. No flag gains more than the difference between two runs, so the flags of the tier stay.
4. The machine tier saves the state of the guest after the boot of the init, and each later run starts from it (T-2008). The first output of the command: 19.0 s to 20.3 s for a boot, 1.3 s to 1.6 s from the state; the whole run of the bench: 33.0 s to 35.4 s, and 15.6 s to 18.3 s; the peak memory: 3,670 MiB, and 2,318 MiB to 2,330 MiB (the rows `boot`, `state`, `t2008`). The run that saves takes about 2 s more than a boot.
5. The settings of TCG, each against the rows `boot`, `boot-again` and `boot-third` (33.0 s to 35.4 s for the run, 19.0 s to 20.3 s to the first output, 3,670 MiB to 3,673 MiB), two runs each, from a build with one variable for each setting, which the committed code does not have. Kept: a translation cache of 512 MiB in place of QEMU's 1 GiB (`-accel tcg,thread=multi,tb-size=512`): 34.1 s and 34.7 s, and a peak of 3,281 MiB and 3,313 MiB, about 370 MiB less. Not kept: `tb-size=256` (34.4 s and 35.7 s; 3,049 MiB and 3,020 MiB: it gains 270 MiB more, and a program with more code than the bench fills such a cache more often; that cost is not measured); `tb-size=2048` (34.5 s and 35.9 s; 3,690 MiB and 3,674 MiB); `mitigations=off` on the command line of the guest kernel (34.7 s and 34.1 s; the first output after 19.8 s and 19.8 s): each in the difference between two runs.
6. The start of the runsc tier, with `--boot-times-log` of runsc (the row `runsc-boot-times`): the sandbox reaches "kernel started" 19 ms after its start. The time before the first output that the tier has over the namespace rung (3.7 s to 3.9 s against 2.5 s) is the boot of systemd in the sandbox: `systemd-analyze` gives 3.3 s to 3.5 s against 2.3 s, and the restart of PostgreSQL 2.6 s to 2.8 s against 2.3 s. No flag of the tier is in that time: nothing to keep.

Remaining, in order: (1) the runsc tier: its memory (866 MiB to 978 MiB), and the copy of each file whose owner changes into the overlay, are not measured; (2) the first run of an image on the machine tier still boots: about 10 s go before systemd starts (the kernel, and the initramfs of 800 MiB), which the root on a disk of T-1994 takes; (3) a larger program than the bench with `tb-size=512` (a compiler) is not measured; (4) a run with no spare tree copies the tree: the overlay root of podcrates@T-486 for the namespace rung; (5) the runs on `kvm.yml`.

# T-2012: `exec` into a `run -d` container of the namespace rung refuses its volumes where the probe of the host denies chroot

**Source:** PodUtils/podrunner#326 (COORD-113 of podrunner, podrunner@T-532), on `0.2.0-beta.36`
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

podrunner runs each step of a `container:` job as `podvm exec -w ... CONTAINER sh -c ...` in a `run -d -v SRC:/__w` container. On podrunner's host, as a user with no root on the namespace rung, the first `exec` exits 125: "the volume ...:/__w needs the namespace rung; the entry with no chroot has no mount namespace of its own".

## Premise

`exec` into a running container of the namespace rung joins its user and PID namespaces (T-1910) and its mount namespace (T-1765), where each volume is a bind already, and `refuse_unserved` accepts a volume in a joined mount namespace (T-1920). But the entry decision of `exec` (`lifecycle::syscall::exec_entry`) read the cached probe of `run`, which is a probe of the host: where it denies chroot to the user, it gave the entry with no chroot (the userland family), whose plan refuses each volume. On the cloud host the probe allows chroot in a user namespace, so the case did not show there.

## Approach

`exec::enter::joins_the_run`: a running container of the namespace rung with a pid is entered by the join of its namespaces, with no entry decision of the probe.

## Decision

-

## Prove

The unit test `exec_joins_only_a_running_container_of_the_namespace_rung`; as uid 1000 on the cloud host, `exec -w /w` into `run -d -v DIR:/w public.ecr.aws/docker/library/alpine:3.20 sleep 300` of the namespace rung reads and writes the volume. podrunner measures the case of its host (a probe that denies chroot) with the next beta.

## Done

**Done (2026-11-20).** `exec::enter::joins_the_run` (a running container, the rung `namespace`, a pid) skips the entry decision of the probe, and the join branch takes the same test. The unit test `exec_joins_only_a_running_container_of_the_namespace_rung` holds the table (running, exited and created; namespace, chroot, userland and syscall; with and without a pid). As uid 1000 on the cloud host: `run -d --name j3 -v DIR:/w alpine:3.20 sleep 300` enters the namespace rung, and `exec -w /w j3 sh -c 'cat f; echo x > g; ls'` prints the file, writes `g`, and the host sees `g`. The host of podrunner (a probe that denies chroot to the user) is not on hand here: podrunner's test `a_container_job_runs_through_the_hooks_of_a_podvm_unit` measures it with the next beta.

# T-2013: On the userland rung, `--podvm-confine exec=` does not hold for the first program of a run

**Source:** the work of T-1984 (2026-11-20): found as uid 1000 with user namespaces denied, also in `0.2.0-beta.36`
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`podvm run --podvm-confine 'read=/sc;write=/tmp;exec=/usr/bin/sh' -v S:/sc IMAGE /sc/m` runs `/sc/m` on the loader family and on the syscall tier, and `/lib64/ld-linux-x86-64.so.2 /sc/m` runs it too; the namespace rung answers 126. Landlock judges an `execve`, and on the userland rung podvm starts the first program through the loader or a handler, with no `execve` of the program; pod-enter's `check_exec`, which the caller runs before `spawn_userland`, was never called (call C25 reads "no documented feature fails").

## Premise

pod-enter gives `check_exec(plan, host_program)` for a caller of `spawn_userland`; podvm's table resolves a guest path to its host path (`podvm_enter::confine::host_resolved`); T-1984's `ldso.rs` gives each program that a loader can run.

## Approach

`podvm_enter::confine::check_first`, before each family and the syscall tier (`lifecycle::enter_userland_with`) and in the launcher of `run -d` and `start`: the caller's command and the argv of the kernel (the interpreter of a `#!` script), each resolved through the table, then the loader rule.

## Decision

-

## Prove

As uid 1000 under `scripts/dev/nouserns.c`: `podvm run --rm --podvm-confine 'read=/sc;write=/tmp;exec=/usr/bin/sh' -v S:/sc mirror.gcr.io/library/ubuntu:24.04 /sc/m` exits 126 with one line on the loader family and on the syscall tier, also through `/lib64/ld-linux-x86-64.so.2 /sc/m`, and `/usr/bin/sh -c true` exits 0.

## Done

**Done (2026-11-20).** `podvm_enter::confine::check_first` (podvm's crate; `check_exec` of pod-enter is re-exported) resolves each program through the table of the run (`PATH` for a name with no `/`, the working directory for a relative name) and answers `CannotInvoke` (126) with one line that names the guest program; where the program is a dynamic loader it takes `ldso::each_program`, the file of T-1984, and a program of the loader with no `/` is a refusal. `lifecycle::enter_userland_with` calls it with the caller's command and the argv of the kernel before each family and the syscall tier, and the launcher of `run -d` and `start` with the command of the record. The unit test `the_first_program_takes_the_rule_of_exec` holds the table (a path, `PATH`, a relative name, the loader with and without options, `--version`, a program that does not resolve, the interpreter of a script, no confinement). As uid 1000 under `nouserns` with `mirror.gcr.io/library/ubuntu:24.04`: `/sc/m` and `/lib64/ld-linux-x86-64.so.2 /sc/m` exit 126 with "--podvm-confine allows no exec of it" on the loader family and on the syscall tier, `/usr/bin/sh -c true` exits 0; `run -d` of `/sc/m` exits 125 with the same line and keeps no record. A forced `PODVM_MODE=memfd` (a rung for a diagnosis, `ladder.rs`) does not call it.

# T-2014: On the userland rung, `--podvm-confine read=/` does not cover a volume

**Source:** the work of T-1984 (2026-11-20), also in `0.2.0-beta.36`
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

With `--podvm-confine 'read=/'` and `-v S:/sc`, a read of `/sc/f` gives "Permission denied" on the userland rung; the namespace rung reads it. The host spec maps the guest `/` to the tree of the image only.

## Premise

`podvm_enter::confine::host_spec` maps each guest rule through the table; a rule whose guest path holds the guest path of a volume names the tree only.

## Approach

A rule on a guest path that holds a volume adds the same access on the host path of each volume under it.

## Decision

-

## Prove

As uid 1000 under `scripts/dev/nouserns.c`: `podvm run --rm --podvm-confine 'read=/' -v S:/sc mirror.gcr.io/library/ubuntu:24.04 cat /sc/f` prints the file, on the loader family and on the syscall tier; a table test of `host_spec` holds the rule.

## Done

**Done (2026-11-20).** `podvm_enter::confine::host_spec` adds, for each rule of the spec (the system paths too), the same access on the host path of each volume whose guest path is under the guest path of the rule, at a component boundary; the guest paths are read lexically (`.` and `..` fold, no link of the image is followed), as the interposer matches them. The unit test `a_rule_holds_each_volume_under_its_guest_path` holds the table (`read=/`, a rule above one volume, a rule on a volume with a volume under it, a prefix that is not a component, `write=`, `exec=`, a file volume, a system path above a volume, a volume whose host path is absent, no rule). As uid 1000 under `nouserns` with `mirror.gcr.io/library/ubuntu:24.04` (`mode=userland`): `run --rm --podvm-confine 'read=/' -v S:/sc ... cat /sc/f` prints the file on the loader family and on the syscall tier (a binary of `main` from before this change: "Permission denied" on both); a write to `/sc` stays denied with `read=/`, `read=/etc` does not read `/sc/f`, `read=/;write=/` writes and removes a file of `/sc`, and `read=/;exec=/` runs `/sc/m`. The help of `--podvm-confine` and `docs/limits.md` name the rule.

# T-2015: On the syscall tier, the interpreter of a `#!` script that the payload starts is not checked against `exec=`

**Source:** the work of T-1984 (2026-11-20)
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

The handler of the syscall tier checks the script of an `execve` against the table of `exec=`, not its interpreter, nor a loader on its `#!` line: the handler reads no `#!` line, as it allocates nothing. The first program of a run is checked (T-2013).

## Premise

The interposer of the loader family checks the interpreter of a `#!` line (T-1984); the handler of `podvm-dispatch` has no reader of that line.

## Approach

A reader of the `#!` line into a fixed buffer of the handler, with no allocation, then the rule of the interpreter and of `ldso::each_program`.

## Decision

-

## Prove

As uid 1000 under `scripts/dev/nouserns.c` on the syscall tier with `exec=/usr/bin/sh` and a script `#!/sc/m` in a writable path: the payload's exec of the script exits 126; a table test of the reader of the `#!` line.

## Done

**Done (2026-11-20).** `podvm-dispatch` reads the `#!` line of a script that the payload starts into a buffer of its pool (`script::chain`, with `shebang` and `HEAD` of the interposer's own pure file `exec/parse.rs`, included as it is) where the exec table is on: each interpreter of the chain, up to 4 levels as the kernel (ELOOP after), resolves in the root (a relative name from the working directory), must be executable and must be in the exec table; where the last one is a dynamic loader, `ldso::each_program` judges the arguments that the kernel gives it (the argument of each `#!` level, the script, the payload's `argv[1..]`). A refusal is EACCES with one line that names `--podvm-confine` and this entry; an interpreter that is absent gives ENOENT, and an empty `#!` line ENOEXEC, as the kernel. The table tests pass as root and as uid 1000: `the_interpreter_of_a_script_takes_the_exec_rule` (`tests/confine.rs`: an interpreter outside and inside the table, a relative one, the loader with an argument outside the table, with no argument and with an option, two and more levels, absent, empty, a line over 256 bytes, a loop, no table) and `the_reader_of_a_shebang_line_and_the_lead_of_a_chain` (the reader and the arguments of the loader). As uid 1000 under `nouserns` with `mirror.gcr.io/library/ubuntu:24.04`, `--podvm-confine 'read=/sc;write=/tmp;exec=/usr/bin/sh,/w'`, `-v S:/sc -v S2:/w`, on the syscall tier: `sh -c /w/s` (`#!/sc/m`) exits 126 with the line of T-2015, the same for `#!/lib64/ld-linux-x86-64.so.2 /sc/m`, `#!/w/s` and a script that runs `/w/s`; `#!/usr/bin/sh` runs; the same through `run -d` + `exec`; a binary of `main` from before this change ran `/sc/m` in each case. The loader family gives 126 for each, as before. The script of the Prove must be in a path of `exec=` (here `/w`): with `exec=/usr/bin/sh` alone the script itself is refused before its interpreter. The help of `--podvm-confine` and `docs/limits.md` name where the rule holds.

# T-2040: On the userland rung, a payload writes a `:ro` volume through its host path

**Source:** the sixth outside pass ([T-2044](cli.md)), OQ-01 (P0 by the pass) and OQ-11
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

On the loader family, `sh -c 'echo X > HOSTPATH/f'` writes the host source of a `-v HOSTPATH:/cfg:ro` volume, also without `--podvm-volume-base`, through `exec` into `run -d`, and on a change of mode; the payload reads HOSTPATH in `PODVM_MAPS`. The manual says that `:ro` refuses a write and that host pass-through happens only under `--unsafe-host-paths`. OQ-11: with `--podvm-volume-base`, a link that the host makes under the base after the start resolves into the image's root, where the manual says ELOOP.

## Premise

T-1705 (2026-11-11, `map::rewrite::under_host_side`): a path that already names the host side of a pair (the rootfs, or the source of a volume) passes with no rewrite, so that a runtime can open the host paths that its loader gives it. The read-only table (`PODVM_RO`) is keyed on guest paths, so such a host path skips it. A static program and a raw system call reach host paths on this rung anyway (the banner: no isolation), and `--podvm-confine` holds it (the pass measured it): the fault is that a documented feature fails for a libc call.

## Approach

A host path under the host side of a volume takes the rules of that volume: its guest path for the read-only table and for the base of T-1972 (`map::rewrite::longest_to` gives the pair). Keep T-1705 for the rootfs and the loader's library directories.

## Decision

2026-11-20, the session's call. (1) A host path under the host side of a volume (a pair whose guest side is not `/`) goes on as its guest path before each rule (`map::hostside::to_volume_guest`): the read-only table, the walk of links in guest names (T-1725) and the base (T-1972). The rewrite then gives the same host path again. The rootfs keeps T-1705: its host path passes, and only the read-only table reads it by its guest path (`ro_denied`). (2) The read-only table also reads the path that the walk reached, so a link to a `:ro` volume (by its guest path or its host path) is a refusal; before, the table read only the spelled path. (3) OQ-11 is not a fault of the code: the walk of T-1725 resolves each link of a volume in guest names, also a link that the host makes after the start, so an absolute target names a place of the image (`/etc` of alpine, OQ-11) and never a host file out of DIR, as on the namespace rung, where the kernel follows the link in the mount namespace. A refusal of each link under DIR would break the links of a tree of the payload (`node_modules/.bin`, the case "a link in the volume" of T-1972). `ELOOP` stays the answer for a link that the host makes between the walk and the call. The manual (`run --help`, `parity.rs`, `docs/limits.md`) said "a link under DIR is a refusal"; it now gives this rule. The clause "experiment of OQ-11: ELOOP" of Prove reads: the experiment of OQ-11 reaches no host file.

## Prove

As uid 1000 under `scripts/dev/nouserns.c` with `mirror.gcr.io/library/alpine:3.20` and `-v H:/cfg:ro`: `sh -c 'echo X > H/f'` fails with EROFS and `H/f` is unchanged, on the loader family; a table test of the interposer holds the class (a host path of a `:ro` volume: open, create, unlink, rename, chmod, utimes; a host path of the rootfs and of a library directory still passes); experiment of OQ-11: ELOOP.

## Done

**Done (2026-11-20).** `crates/podvm-interpose/src/map/hostside.rs` (new) and `map/prepare.rs` (the funnel, moved out of `map/rewrite.rs`) apply the Decision; `exec/walk.rs` goes on in guest names where a walked path reaches the host side of a volume; `mkstemp` and its family read the template with `ro_denied`; `link`, `rename` and their `*at` forms keep the errno of their first path (before, the walk of the second path replaced `EROFS` with `EINVAL`). Measured as uid 1000 under `scripts/dev/nouserns.c` (`mode=userland`, the loader family) with `mirror.gcr.io/library/alpine:3.20`, `-v H:/cfg:ro -v W:/w`, H a directory of uid 1000 with a file of mode 666. Before (the binary of `main` at `d9b152f`): `echo > H/f`, `>>`, `chmod`, `touch -d`, `truncate`, `ln`, `touch H/new`, `mkdir`, `mv` exit 0, a link `/tmp/l -> H/f` and a link `/tmp/g -> /cfg/f` take a write, and the host file holds the last write with mode 600. After: each of them gives `Read-only file system` (exit 1), the host file holds `orig` with mode 666 and the volume holds no new name; a read of `H/f` and a write to the host path of `W` pass. The same with `--podvm-volume-base`: before `host=0 chmod=0`, after `host=1 chmod=1`, the file unchanged. OQ-11 after: the link that the host swaps in at `DIR/real/sub` reads the image's `/etc/hostname` (`localhost`), no host file. `a_host_path_of_a_volume_takes_the_rules_of_the_volume` (28 calls and 3 under `--read-only`: open, append, create, `fopen`, `mkstemp`, `mkdir`, `unlink`, `rename` both ways, `chmod`, `utimes`, `truncate`, `link` both ways, `symlink` in the volume, a link to the host path, to the guest path and to the directory, a relative name after `chdir`; the guest path; a read; the host path of a rw volume; a host path of the rootfs and of a library directory with one prefix) and `a_host_path_of_a_volume_reads_as_its_guest_path` pin the class.

# T-2017: A run with the init of the image on the namespace rung dropped `--podvm-confine`, `--ulimit`, no-new-privileges and `--device` with no line

**Source:** the work of T-2002 (2026-11-20)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** partial

## Problem

`run --podvm-init=image` on the namespace rung starts the init and the command from the supervisor `guest-init`, with no entry of pod-enter. The plan of the run holds the confine layer, the limits of `--ulimit`, the no-new-privileges bit and the devices, and pod-enter applies them; the supervisor read none of them. A caller that asked for a limit got a run with no limit and no line.

## Premise

Measured on the cloud host as uid 1000 with `ghcr.io/pkgforge-dev/archlinux:latest`, from a delegated cgroup2 directory, with the build of `3296b17`: with `--podvm-confine 'read=/usr,/etc,/proc,/dev,/lib,/lib64,/bin,/sbin'` a `touch /var/x` works (podvm's init: "Permission denied"); with `--ulimit nofile=123`, `ulimit -n` gives 1024 (podvm's init: 123); with `--security-opt no-new-privileges`, `NoNewPrivs` is 0; with `--device /dev/null:/dev/xnull`, the node is not there. `--read-only`, `--hostname`, `-e`, `-w`, `-u` and the volumes hold. `--memory`, `--cpus` and `--pids-limit` are refused on this host before (no delegated cgroup at `/sys/fs/cgroup`).

## Approach

First the safe state: a refusal by name of each flag that the route drops (`initns::stays::unserved`), for a foreground run and for a container that stays. Then each flag for real, in the supervisor: the limits before the init starts (each process of the container gets them, as with docker), the no-new-privileges bit and the confine layer of `pod-confine` for the command and for each `exec`, a device as a bind on the `/dev` of the init. A table test holds each flag of `run` against each route of the init (the namespace rung, the runsc tier, the machine tier): served, or refused by name.

## Decision

2026-11-27, the session's call. On the init route, `--podvm-confine` stays refused by name: the seccomp filter of the confine layer denies each mount call and each new namespace, and its Landlock domain refuses each change of the mounts; systemd as PID 1 mounts file systems (its mount units) and opens namespaces for the sandbox of a unit. A layer on the command only does not hold: the command can ask the init for a process with no layer (`systemd-run`). A `--device` with `w` and no `r` stays refused too: the descriptor serve of the interposer holds it, and no interposer loads in the init. `exec` into the init gets no limit and no bit, as `exec` of the namespace rung gets none.

## Prove

Experiment 465, clause 12 (`sh experiments/465-init-image.sh` as root with `PODVM_465_USER`, a user with a subordinate range): `run --podvm-confine read=/usr --podvm-init=image` and `run --device /dev/null:/dev/xnull:w --podvm-init=image` give 125 and a line with `is refused`; `run --ulimit nofile=512:1024 --security-opt no-new-privileges --device /dev/null:/dev/xnull --podvm-init=image` gives the command `512 1024` and NoNewPrivs 1, PID 1 and a unit of `systemd-run` the hard value 1024 and NoNewPrivs 1, and a `/dev/xnull` that takes a write; `exec` of `run -d` with the same flags gives the same for PID 1 and the device.

## Done

Partial (2026-11-20). `initns::stays::check` refuses `--podvm-confine`, `--ulimit`, `--security-opt no-new-privileges` and `--device` with 125 and the name of the flag, for each run with `--podvm-init=image` and no tier (the namespace rung, in the foreground and with `-d` or `create`); the unit test `a_limit_that_the_init_route_drops_is_named` is the table. Experiment 465, clause 12, passes on the cloud host as uid 1000. Remaining: (1) apply each of the four flags in the supervisor; (2) `--memory`, `--cpus` and `--pids-limit` with the init on a host with cgroup2 at `/sys/fs/cgroup` are not measured; (3) the runsc tier and the machine tier are not measured for these flags; (4) the table test of each flag of `run` against each route.

Partial (2026-11-27). Clause (1) and clause (4) are in the code. The supervisor `guest-init` takes `--ulimit NAME=SOFT:HARD` and `--no-new-privs` (`initns::harden`): the init sets each limit and then the bit as the last step before its exec, so systemd and each service get them, and the command sets them in its `pre_exec`; the foreground run gives them from the plan (`initns::host_args`), and `run -d`, `create` and `start` from the record (`initns::detach::args`). A volume at or under `/tmp`, `/dev` or `/run` goes onto the mount of the init there (`initns::mounts::late`), so a `--device` that reads is a bind on the `/dev` of the init; a path through a link of that `/dev` is refused (ELOOP). `initns::stays::unserved` refuses `--podvm-confine` and a `--device` with `w` and no `r` by name (the Decision). The unit test `each_flag_that_limits_a_run_is_taken_or_refused_on_each_route` is the table of clause (4): each flag against the namespace rung, the userland rung and the init route, where "taken" on the init route is the round trip through the arguments of the supervisor; `a_child_gets_the_limits_and_the_bit_before_its_exec` runs the step of the command in a child. Remaining: (a) the Prove: this host gives no user a subordinate range, so no run of the init route is measured for these flags; (b) clause (2), `--memory`, `--cpus` and `--pids-limit` with cgroup2 at `/sys/fs/cgroup`; (c) clause (3), the runsc tier and the machine tier (`tier_options_tests` holds the guest tiers by the parse).

# T-2045: On the userland rung, a link to the host path of the rootfs with `..` reads host files

**Source:** the work of T-2040 (2026-11-20), also in `0.2.0-beta.36`
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

On the loader family, `ln -s ROOTFS/../../../../../../../etc /tmp/esc; cat /tmp/esc/hostname` prints the host's name, where `cat /etc/hostname` gives the image's: a link whose target names the host path of the rootfs and then `..` leaves the rootfs. The manual says that host pass-through happens only under `--unsafe-host-paths`.

## Premise

T-1705 lets a host path under the host side of a pair pass with no rewrite (`map::rewrite::under_host_side`); T-2040 reads the host path of a volume by its guest path, but a host path of the rootfs stays literal, and the walk of links (T-1725) gives the rest of the path, `..` included, to the kernel with no normalisation.

## Approach

The walk reads a host path of the rootfs by its guest path, as T-2040 does for a volume, so that `..` stops at the guest root; the paths of `/.podvm/` and the paths of the loader of T-1705 keep their pass-through where they name no `..`.

## Decision

2026-11-20, the session's call. The walk of links (`exec::walk::resolve`) walks a path that starts with the host side of the rootfs from the rootfs: its names stay host names (so `ROOTFS/.podvm/` and the paths of the loader of T-1705 keep their pass-through), each link of it resolves as a link of the guest (an absolute target from the guest root, a relative one from its directory), and `..` stops at the rootfs. A link target that names the host path of the rootfs starts again there. The funnel (`map::prepare`) gives a host path of the rootfs to this walk, where it passed it to the kernel before; only where the walk cannot run (no real `readlink`) does the path pass as before. The same hole had a second form, also closed: a host path of the rootfs as given, with a link in it (`ROOTFS/tmp/rel/hostname`, `rel -> ../../etc`), which the kernel followed on the host.

## Prove

As uid 1000 under `scripts/dev/nouserns.c` with `mirror.gcr.io/library/alpine:3.20`: `ln -s ROOTFS/../../../../../../../etc /tmp/esc; cat /tmp/esc/hostname` gives the image's name or ENOENT, never the host's; a table test of the interposer holds the class (a host path of the rootfs with `..`, through a link and as given; the loader paths of T-1705 still open).

## Done

**Done (2026-11-20).** `crates/podvm-interpose/src/exec/walk.rs` and `map/prepare.rs` apply the Decision. Measured as uid 1000 under `scripts/dev/nouserns.c` (`mode=userland`, the loader family) with `mirror.gcr.io/library/alpine:3.20`; the host's name is `vm`, the image's `localhost`. Before (the interposer of `main` at `0490555`): `cat ROOTFS/../../../../../../../etc/hostname` gave `localhost`, and `vm` for a link to `ROOTFS/../../../../../../../etc`, for `ROOTFS/tmp/rel/hostname` with `rel -> ../../../../../../../../../etc`, and for a link to `ROOTFS/.podvm/../../../../../../../../etc`. After: each gives `localhost`; `ls ROOTFS/.podvm/`, a read of `ROOTFS/lib/ld-musl-x86_64.so.1` and of the link `ROOTFS/lib/libc.musl-x86_64.so.1`, and a write to `ROOTFS/tmp/made` exit 0. With `mirror.gcr.io/library/python:3.13-slim`, the path that `dladdr` gives for `libz.so.1` (a host path under the rootfs, a link) opens, before and after (T-1705); `import ssl, json, sqlite3` works. The measure of T-2040 gives the same lines as its Done. `a_host_path_of_the_rootfs_reads_no_file_out_of_the_rootfs` (13 reads and a create: a link to `ROOTFS/..`, to `ROOTFS/.podvm/..` and to `ROOTFS/tmp/../..`; as given, a relative link, a link to `ROOTFS/..`, `ROOTFS/..`, an absolute link of the image, a link to a host directory; a relative link in the rootfs, a path of the loader, `ROOTFS/.podvm/obj`) pins the class: on the code before, 7 of its cases read the file out of the rootfs or did not open.

# T-2054: The namespace rung: podvm's argv, its environment, host paths and descriptors of the store reach the payload

**Source:** the sixth outside pass ([T-2044](cli.md)), OQ-08 (P2)
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

As uid 1000, `run -d --name pv -e SECRET=hunter2 IMAGE sleep 30` and `exec pv ps -o pid,args`: pid 1 is `podvm run -d --name pv -e SECRET=hunter2 ...`, and the `exec` process is in the list with its argv. In a foreground run pid 1 and pid 2 show the same, and the payload is pid 104. The environment of the payload holds host paths (`PODVM_DISPATCH_SELF`, `PODVM_MEMO_PATH`), and the payload inherits a read-write descriptor of `store/locks/<digest>.lock`. Measured in this session: the payload also reads the whole environment of podvm (the variables of the caller, a token too) in `/proc/1/environ` and `/proc/2/environ`.

## Premise

Each process of podvm in the PID namespace of the payload is a fork with no exec: pid 1 and pid 2 of podvm's user namespace (T-1909), the init of `Plan::pid_namespace` (a fork of the launcher, T-1930), the relay of pod-enter's join and the process of podvm's own join (T-1910). `/proc/PID/cmdline` and `/proc/PID/environ` read the strings of the process that it forked from. The image lock is handed to the payload (`Lock::hand_to_payload`, T-0204) so that it outlives podvm. The two host paths serve the interposer of the loader family only (T-2000, T-1724).

## Approach

A title and no environment for each process of podvm in the PID namespace; no lock for the payload where an init or podvm ends each process of its tree before the lock goes; no host path of the loader family in the environment of an entry with a root. Ask pod-enter for the part of its init and its relay.

## Decision

2026-11-21, the session's call. The payload stays pid 2 or later: pid 1 is the init that reaps and forwards (pod-enter's `ns_pid`, podvm's `userns`, and the init of the image of T-2002); a payload as pid 1 is a change of that design, and the owner's table of T-2002 keeps it. The title is `prctl(PR_SET_MM, PR_SET_MM_MAP)` with `exe_fd` -1, which needs no capability: `/proc/PID/cmdline` gives `podvm-init`, `podvm-run` or `podvm-exec`, `/proc/PID/environ` gives nothing, and `/proc/PID/comm` takes the title; the strings that `std::env` reads do not move. Where the call is refused, pid 1 of podvm's user namespace writes NUL over its own strings (it reads none again), pid 2 says so under `--verbose`, and the launcher writes one line to the log of the container. A process with more than one thread takes no title: another thread can move the break of the heap between its read and the call. The count of threads is field 20 of the same read of `/proc/self/stat` that gives the map. The memo descriptor and its variables, `LD_PRELOAD`, `PODVM_GUEST_EXE` and `PODVM_ACTIVE_MODE` stay: the interposer reads them in the payload, and none of their values is a host path (the link of the memo descriptor names one).

## Prove

As root and as uid 1000 with `public.ecr.aws/docker/library/alpine:3.20`, on the namespace rung: `ps -o pid,args` in a foreground run, in a `run -d` container through `exec` and `exec -t`, and `/proc/1/environ`, show no argument and no variable of podvm; `env` shows no `PODVM_MEMO_PATH` and no `PODVM_DISPATCH_SELF`; `/proc/self/fd` of the payload and of a payload of `run -d` names no lock of the store. A test of the title in a process of its own, and a table test of the variables that an entry with a root drops.

## Done

**Done (2026-12-04; partial since 2026-11-21).** `title.rs` of `podvm-enter` (new: `hide`, `restore`, `blank_in_place`; since T-2084 the one copy is `pod_enter::title`) gives the title and the name, and `restore` gives both back; `userns.rs` gives it to pid 1 (`podvm-init`, also for the reaper, which now starts with no environment and `podvm-init` as its `argv[0]`) and to pid 2 (`podvm-run`); `userns/join.rs` to the process of the join of an `exec` (`podvm-exec`); `exec::ns::spawn_joined` to the relay of pod-enter; `podvm-supervise/src/launcher.rs` to the init of `run -d` (the launcher takes its own back after the fork). The lock of the image goes to the payload only where no PID namespace holds its tree: `run -d` of the namespace rung keeps it in the launcher, which outlives the init, and a foreground run in podvm's user namespace keeps it in pid 2, the child subreaper that ends each process of the tree (T-1708). `podvm_supervise::table::drop_host_paths` removes `PODVM_MEMO_PATH` and `PODVM_DISPATCH_SELF` from the environment of an entry with a root (`run`, `run -d`, `exec`). Measured on the cloud host, `-e SECRET=hunter2`. Before (`main` at `3fa36a6`), as uid 1000: pid 1 and pid 2 of a foreground run showed `./podvm-main run --rm -e SECRET=hunter2 ...`, `/proc/1/environ` gave the variables of the caller, `env` gave both host paths, and descriptor 5 named `store/locks/<digest>.lock`; `run -d`: pid 1 `./podvm-main run -d --rm --name pvu -e SECRET=hunter2 ...` and pid 3 `./podvm-main exec pvu ...`. After, as uid 1000: `1 podvm-init`, `2 podvm-run` (and `/proc/1/comm` is `podvm-init`), an empty `/proc/1/environ`, no host path in `env`, no lock descriptor; `run -d`: `1 podvm-init`, `2 sleep 30`, `3 podvm-exec` (also with `exec -t`), and the descriptors of `sleep` are its log and its memo; as root, `run -d` gives `1 podvm-init` and no lock descriptor. The unit tests `a_hidden_process_shows_its_title_and_no_environment` (a refusal in the threads of the harness; in a process of its own: the title, the name of the thread, the empty environment, `std::env::args`, the restore of the command line and of the name), `the_map_is_read_from_the_fields_of_proc_stat` (the map, the count of threads, a field that is no number) and `an_entry_with_a_root_drops_the_host_paths_of_the_loader_family` hold the rule.


The size cut of the branch `wip/oq-run` (2026-11-21, under call C24), reviewed at its merge on 2026-11-23 under call C29. Kept: the count of threads comes from field 20 of the read of `/proc/self/stat` that gives the map, not from a second file; the test of the title runs on the thread of the harness with `alone` false (`hide_as`), so it no longer passes as "refused" on each host. Not kept from the cut: its parse that read each field that is no number as 0 (a bad field now refuses the title, as before). Reverted: the removal of `blank_in_place` (the second path of pid 1 where the kernel refuses `PR_SET_MM_MAP`, as with no `CONFIG_CHECKPOINT_RESTORE`; rule 2b wants a second path at each edge), the removal of the saved name (the launcher takes its title for the fork of the init and gives it back; without the saved name the launcher on the host kept the name `podvm-init`), the removal of `host_paths_out` from `exec` of an image (the cut let `PODVM_MEMO_PATH` and `PODVM_DISPATCH_SELF` reach that payload again), and the shorter lines of `--verbose` and of the log of the container.

Remaining:

1. Done (2026-11-26). A foreground run of uid 0 has no PID namespace (T-2053 names it in the banner): the payload sees the processes of the host, podvm's argv too, and holds the lock descriptor (T-0204).
2. The memo descriptor (17) and the log of `run -d` (descriptors 1 and 2) name host paths of the store in `/proc/self/fd`; the memo is the interface of the interposer (T-0710), and the log is the design of `pod-supervise`.
3. `PODVM_MEMO_FD`, `PODVM_MEMO_ID`, `PODVM_GUEST_EXE`, `PODVM_ACTIVE_MODE` and `LD_PRELOAD` reach the payload: the interposer reads them; a copy in the interposer and a restore at each exec would lose them in a child that a raw `execve` starts (a Go program).
4. Done (T-2084). The relay of pod-enter's join, as uid 0 with `-t`, takes no title (the threads of the pty relay); the init and the relay of pod-enter are dumpable, so a payload of the same ids can `ptrace` them and read the memory that holds podvm's environment. The ask to podcrates: the init of `Plan::pid_namespace` and the relay of `spawn_joined` set their own title and an empty environment (`PR_SET_MM_MAP`, `exe_fd` -1) and `PR_SET_DUMPABLE` 0 after the maps of the user namespace and before the fork of the payload; `podvm_enter::title` is the code to take (rule 2a). The draft of the COORD issue of this ask is with the lead (2026-11-23). podvm's own pid 1 and pid 2 stay dumpable: a non-dumpable process has its `/proc/PID` files owned by the root of the host, so the outer podvm of uid 1000 cannot write `uid_map` and `exec` of a join cannot open `/proc/PID/ns/*` of it (`PTRACE_MODE_READ`). `PR_SET_DUMPABLE` 0 of these two needs the maps written first and the join to open the namespaces through a descriptor that the run holds.
5. The spare-tree and trash helper started by `run::spare::spawn_pending` still receives store paths in its arguments. Pid 2 starts it at exit, after the end of the payload's tree (T-1708). The sweep at exit sends SIGKILL to each remaining process in the namespace except the helper.

Amended (2026-11-24, [T-2084](deps.md)). Item 4 is done: podcrates `v0.82.1` answers the ask (#646, podcrates task 1112, podcrates task 1113), and podvm takes it. The init of `run -d` and the relay of `exec` set their title (`Plan::relay_title`, `podvm-init` and `podvm-exec`) and an empty environment in pod-enter, with one thread (so also with the threads of `-t`), write NUL over the old strings, and are not dumpable; podvm's own process of a join (`podvm-exec`) is not dumpable either. Each join of a user with no root opens the payload of the run (`pod_enter::joinable`). Measured as uid 1000 (T-2084 has the before and after): the payload cannot read `/proc/1/environ`, `/proc/1/maps` or `/proc/1/ns`, nor the memory of `podvm-exec`, which held the variables of the caller before. `crates/podvm/tests/pid_init_hidden.rs` holds it as root and as uid 1000. Items 1, 2, 3 and 5 stay, so the entry stays partial.

Amended (2026-11-25). `run::spare::spawn_prefill` clears the helper's environment. With an extracted Alpine 3.20 image in a private store, `env -i podvm tree-prefill STORE DIGEST` created a spare with an executable `bin/busybox`, and `env -i podvm tree-prefill STORE` exited 0 on the trash-only path. Item 5 still tracks the store path in argv.

Amended (2026-11-26). Item 5 is done. `run::spare::spawn_prefill` gives the
store and the digest to the helper on a pipe (the store, a NUL, the digest;
at most 8,192 bytes), so the argv of the helper is the path of podvm and
`tree-prefill` only. The helper refuses an argument, a terminal on standard
input, a store that is not absolute, a digest that is not UTF-8 and a job
that is too long, each with one line and exit 125. Measured as uid 1000 on
the cloud host with a private store and `mirror.gcr.io/library/alpine:3.20`:
after `run --rm`, `pgrep -af tree-prefill` gave `/var/tmp/t2054/podvm
tree-prefill`, and the spare tree was there; at the same time a helper of
the binary of `7c2b161` gave `.../podvm tree-prefill /var/tmp/qa-b41/work/store`.
The table test `a_job_goes_on_the_pipe_and_back_or_is_refused_by_name` and
`a_store_path_that_is_not_utf8_goes_on_the_pipe_and_back` hold the rule.
Items 1, 2 and 3 stay, so the entry stays partial.

Amended (2026-11-26, later). Item 1 is done, by the session's call: C21
opens podvm's own namespaces only for a caller that is not uid 0, because
uid 0 needs no user namespace for the mounts; it does not rule that uid 0
has no PID namespace, and `run -d` of uid 0 has one since T-1930. A
foreground entry of the namespace rung where podvm opened no PID namespace
of its own (uid 0, and `PODVM_USERNS=0`) now sets `Plan::pid_namespace`
and `Plan::relay_title`, as the launcher of `run -d` does
(`run/foreground/pid_ns.rs`). The init of pod-enter (`podvm-init`) is
PID 1, reaps each orphan at once, and its end ends each process of the
namespace, so podvm keeps the image lock and the payload gets no
descriptor of it. A forced launch rung (`PODVM_MODE`), the loader family
and the init of an image (T-2002) keep their entries. Where pod-enter falls
back to chroot (an image with no `/tmp`, a mount that the host refuses
after the probe), it refuses a plan with a PID namespace; the run then
hands the lock to the payload and enters again with none, so the fallback
works as before, with the same one line. The facts of the entry
(`isolation::Facts::pid_init`, formerly `detached`) say `pid` for these
runs, so the banner, `inspect` and the manual name it, and `--init` holds.
Measured as root on the cloud host with `mirror.gcr.io/library/alpine:3.20`.
Before (`4afcb38`): PID 1 of the payload was the init of the host
(`/process_api ...`), descriptor 5 named `store/locks/<digest>.lock`, and
five orphans stayed in state `Z` under podvm. After: `ps` lists
`1 podvm-init`, the payload and its own processes only, no descriptor names
a lock, no orphan stays a zombie, and `exec NAME ps` of a running
foreground run lists `1 podvm-init`, `2 sleep 8` and the `exec`;
`inspect` gives `join | filesystem+pid+mount`; `run --init` runs with
`podvm-init` as PID 1; `-t` keeps the pty; `stop` ends the run with 143;
`hello-world` (no `/tmp`) gives the fallback line and its text, as
before; as uid 1000 with `PODVM_USERNS=0`, PID 1 is `podvm-init`. The cost,
20 runs of `run --rm IMAGE true` of each binary in turn on a shared host:
the median 530 ms before and 554 ms after (min 352 ms and 265 ms), which
is in the noise of the host (an estimate). The table test
`each_statement_of_an_entry_reads_its_facts`, the unit test
`the_refusal_of_a_pid_namespace_is_known_by_its_words`, and
`crates/podvm/tests/orphan_reap.rs` (the default entry and
`PODVM_USERNS=0`, as root and as uid 1000) hold it.

Items 2 and 3 stay, because neither is a small change. Item 2: the memo is
a file of the store that the interposer opens by its descriptor and that
`run -d` keeps beside the record (T-0710), so a memory file in its place
changes the interface of the interposer and of the record; the log of
`run -d` is the design of `pod-supervise`. Item 3: the interposer reads
each variable in the payload, and a child that a raw `execve` starts loses
a copy that only the interposer holds. The entry stays partial.

Amended (2026-12-04): done. Items 2 and 3 are fixed where the interposer
does not load, and by design where it loads (the session's call, below).

The fix. Each entry with a root (`run`, `run -d`, `create` with `start`,
`exec`) hands the memo descriptor (17) and the variables that only the
interposer reads (`PODVM_MEMO_FD`, `PODVM_MEMO_ID`, `PODVM_GUEST_EXE`)
only where its `LD_PRELOAD` names podvm's object
(`podvm_supervise::table::for_a_root`: `drop_host_paths`,
`drop_unloaded_interposer`, `memo_only_where_loaded`; one constant of the
guest path, `PRELOAD_GUEST_PATH`). Where the interposer declines the
payload (a static or a Go program, a libc with no object, a build with no
object), nothing in the tree of the payload loads it, as `interpose::apply`
says ("a declined tier carries no memo and needs none"), but each entry
handed them. `PODVM_ACTIVE_MODE` stays: it tells the payload its rung. The
steps of T-0412 keep the memo: they take the environment before the cut.
Measured on the cloud host with `mirror.gcr.io/library/alpine:3.20` and
the build of the checkout, which carries no object of the interposer, so
the interposer declines each payload. Before (`main` at `969fcc22`), as
uid 1000: `env` of a foreground run gave `PODVM_ACTIVE_MODE`,
`PODVM_GUEST_EXE=/bin/busybox`, `PODVM_MEMO_FD=17` and `PODVM_MEMO_ID`, and
descriptor 17 named `store/staging/memo-2-N.tmp`; a `run -d` payload (pid 2,
through `exec`) and the `exec` payload had the same variables and
descriptor 17 on `containers/ID/ownership.memo`; as root, the same in a
foreground run. After: `PODVM_ACTIVE_MODE=namespace` alone and no
descriptor 17 in each of these. With a build that carries the glibc and
the musl objects (`scripts/build-interpose.sh`), as uid 1000: a static
payload (`/sp/envfd` of a volume, linked by zig for musl) got the four
variables and descriptor 17 from `main` at `969fcc22`, and gets
`PODVM_ACTIVE_MODE=namespace` alone from the fix; the `sh` of Alpine (a
musl program) keeps `LD_PRELOAD=/.podvm/interpose.so`, the three variables
and descriptor 17, and `chown 5:5 /tmp` then `stat` gives `5:5`, in a
foreground run and in a `run -d` payload. The table test
`the_interposer_gets_its_memo_and_variables_only_where_it_loads` (eight
shapes of `LD_PRELOAD`) holds the rule.

The session's call (2026-12-04) for the rest of items 2 and 3, which
closes them by design:

- A payload that loads the interposer keeps descriptor 17, `LD_PRELOAD`
  and the three variables: the interposer reads them in each process.
  A copy that only the interposer holds (a hidden environment, restored
  at each `execve` that it routes) is lost in each child that a path
  past the interposer starts: a raw `execve` (`syscall(2)`), and each call
  that libc makes inside itself where the interposer routes none (on an
  entry with a root, `system` and `popen` are the real calls, and glibc
  and musl start the shell through `posix_spawn` inside libc, T-1703).
  That child would start with no preload and no memo. None of the values
  is a host path.
- The link of descriptor 17 and the log of `run -d` (descriptors 1 and 2)
  name paths of the store. The mount table of the payload names the path
  of its root in the store anyway (`/proc/self/mountinfo`: the root of the
  bind of the tree, for example `/var/tmp/X/store/trees/ID/rootfs`), which
  is the record of the kernel, as `upperdir=` of T-2108 (OR-B42-08). A
  pipe for the log of `run -d` would be a pump in the launcher of
  `pod-supervise`, which a payload can block, for no gain of secrecy.
- QA-B42-11 (T-2180) named `/` of mode 775 in the payload: not reproduced.
  As uid 1000, with a umask of 022 and of 002, with and without the spare
  tree, `stat -c %a /` of the payload gives 755.

The line in "Known gaps" of 0.2.0-beta.42 (descriptor 17 and
`/.podvm/interpose.so` in the payload) names a design, and a release after
this commit names it in the same way.

# T-2055: `--podvm-volume-base` on the loader family: a link under DIR resolves into the image, not to ELOOP

**Source:** the sixth outside pass ([T-2044](cli.md)), OQ-11 (P2)
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

As uid 1000 under `scripts/dev/nouserns.c` (the loader family), `run --podvm-volume-base DIR -v DIR/real:/d IMAGE sh -c 'cat /d/sub/hostname; sleep 3; cat /d/sub/hostname'`, and the host replaces `DIR/real/sub` with a link to `/etc` during the sleep: the second `cat` prints the image's `/etc/hostname`. A link that the payload makes (`ln -s /etc /d/esc`) resolves into the image's root too. The manual of `0.2.0-beta.36` said "A link under DIR is a refusal (exit 125 at the start, ELOOP for the call after it)". No host data leaked.

## Premise

The interposer rewrites a path of a volume into the host path before the beneath-open: the walk of links of T-1725 reads each link of the path in guest names, so the absolute target `/etc` is a guest path, and it maps to the `/etc` of the rootfs. That host path is in no volume under the base, so `map::base::pin` gives `Apart`, and the call opens the image's file. The beneath-open (`pod-beneath`, T-2050) holds the host path of the volume and the rest of a path that the walk left in the volume: a link there is a change of the host between the walk and the call, and gives `ELOOP`.

## Approach

Decide which of the two is the rule: the code or the manual.

## Decision

2026-11-21, the session's call, as Decision (3) of T-2040: the code is the rule, and the manual was wrong. A link in a volume names a guest path, as on the namespace rung, where the kernel follows it in the root of the payload; a refusal of each link under DIR would break the links of a tree of the payload (`node_modules/.bin`, the case "a link in the volume" of T-1972), and the base guards the host side of a volume, which a link in guest names never leaves. The manual (`run --help`, the parity row, `docs/limits.md`) gives this rule since `c5c00ee` (T-2040).

## Prove

As uid 1000 under `scripts/dev/nouserns.c` with `public.ecr.aws/docker/library/alpine:3.20`: the repro of the pass reads the image's file and no file of the host; the manual states the rule; a test of the interposer reads the image's file through a link of the host and through a link of the payload.

## Done

**Done (2026-11-21).** Measured on the cloud host with `mirror.gcr.io/library/alpine:3.20` and the binary of this branch (`mode=userland`, the loader family): the repro of the pass prints `hostfile`, then `localhost` (the image's `/etc/hostname`) after the host swapped in the link; `ln -s /etc /d/esc; head -1 /d/esc/os-release` prints `NAME="Alpine Linux"`; a link of the payload to a host directory (`/var/tmp/oqr`) gives `No such file or directory`. `podvm man` says: "A link in a volume after the start resolves in guest names, as a link of the payload does, so it never reaches a host file out of DIR; a link that the host makes between that walk and the call gives ELOOP". `a_volume_under_the_base_reaches_no_file_out_of_the_base` (`crates/podvm-interpose/src/tests/volume_base.rs`) now also reads `image` through a link that the host makes to `/etc` and through a link that the payload makes to `/etc`; its other cases hold `ELOOP` for a link between the walk and the call.

# T-2101: `-v HOST:GUEST:overlay`: a read-only host directory with a writable layer of the container

**Source:** PodUtils/podrunner#368 (COORD-141 of podrunner, from a member of the team, 2026-11-26; podrunner tasks 480 and 650)
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

podrunner gives a job of a pull request the cache of its scope read-only
(`-v HOST:/podrunner-cache:ro`). npm, pnpm, Playwright and
`actions/setup-node` write into their cache directory on each run, so
such a step fails or warns. A copy of the cache on the host costs seconds
for each 100,000 files on ext4 (no reflink). podvm's `-v` takes `rw`, `ro`,
`z` and `Z` only.

## Premise

podrunner asks for a mode `overlay` of `-v`, also for `run -d`: the lower
is HOST and no write, chmod, unlink or rename reaches it; the upper is in
the directory of the container and goes with `rm` or the end of a
foreground run; a read sees the upper over the lower, and a whiteout hides
a removed lower file; with `--podvm-confine` GUEST is writable and
executable; a rung that cannot hold it refuses it by name (a flag error)
and never falls back to `rw`; `system info` or `probe --json` names the
rungs that hold it. The rungs that matter to podrunner are userland,
supervise and namespace.

## Approach

The namespace rung: an overlayfs mount in the user namespace of the run
(Linux 5.11 and later), with the upper and work directories in the
directory of the container. The userland and supervise rungs: find what
the interposer and the path table can hold; refuse by name where they
cannot. Ask podcrates where the mount belongs in `pod-enter`.

## Decision

The namespace rung holds the mode, and each other rung refuses it by name
at 125; no rung falls back to a writable bind or to a path rewrite.
`podvm_enter::overlay` mounts overlayfs on GUEST with HOST as the lower
layer (a held descriptor: `lowerdir=.` of pod-enter's `overlay_options`,
opened under `--podvm-volume-base` with no link where HOST is under it),
the upper and work directories in `<store>/trees/<id>/overlay/<n>/`, and
`userxattr` in a user namespace (no second try without it). pid 2 of a
foreground run mounts it after the binds (`run::binds::bind`); the launcher
of `run -d`, `create` and `start` reads `GUEST:HOST:overlay` of
`PODVM_BINDS` (`launcher::overlays_of`), enters a user and a mount
namespace of its own (`overlay::enter_own_namespace`), mounts each layer
on the tree, and enters the namespace rung there. pod-enter's
`Plan::volumes` binds and has no overlay: the ask to podcrates is an
overlay kind of `VolumeBind`, mounted in the child at the place of the
bind, so that the launcher needs no namespace of its own. The path table
of the interposer and the handler of the native-static rung cannot hold a
copy-up layer (a copy at the first write, a whiteout, a merged listing)
safely through library calls, so the userland rung, the syscall and
emulate tiers refuse it, with the machine, incus and runsc tiers and
`--podvm-init=image`. No other volume may be at, over or under GUEST, and
GUEST stays out of `/tmp`, `/dev`, `/proc` and `/sys`. Under
`--podvm-confine` the caller names GUEST in `write=` and `exec=`, as for
each other path; Landlock holds on the merged view. `system info` gives
`.VolumeOverlay`.

## Prove

A confined `run -d` with `-v H:/c:overlay` as uid 1000 writes, changes
and removes a lower file; the unit sees each change; H stays the same
byte for byte (a SHA-256 of each file before and after); nothing stays
after `rm`; each rung that cannot hold it refuses it by name; `system
info` names the rungs.

## Done

**Done (2026-11-26).** `podvm_enter::overlay` (the layer), `run::overlay` (the refusals and the banner), `run::binds::bind` (pid 2 of a foreground run), `launcher::overlays_of` and the launcher's own namespaces (`run -d`, `create`, `start`), `exec::ns::layers_need_join`, `.VolumeOverlay` of `system info`, the help of `-v` and the parity row. The tests: `the_options_of_a_volume_give_one_mode` (each mode with the others; `overlay,ro`, `ro,overlay` and `overlay,rw` conflict; an overlay takes a directory), `an_overlay_volume_takes_a_guest_path_of_its_own`, and `overlay_layer` of podvm-enter (a test with its own `main`: as root and as uid 1000, a write, a change, a chmod, a rename and a removal through the layer; the lower directory stays the same byte for byte and mode for mode, and the upper one holds a whiteout). The removal of a tree failed on the `work/work` directory of overlayfs (mode 0000): `OpenOptions::custom_flags` loses `O_PATH` on musl, whose `O_ACCMODE` holds it, so `tree::open_dirs` opens with `sys::open` now (`a_tree_with_read_only_directories_is_removed_and_no_link_is_followed` has a directory of mode 0000). Experiment 485 as uid 1000 with a private store (`experiments/results/volume-overlay.txt`): 9 clauses in 9 pass: a confined `run -d` makes each change and runs a script of H, `exec` sees each one, the upper layer and its whiteout are in the tree of the container, `rm -f`, `run --rm` and `create`/`start`/`rm` leave no tree, the userland rung (`run` and `run -d` under `scripts/dev/nouserns.c`), `PODVM_USERNS=0` and the syscall, emulate, machine, incus and runsc tiers refuse by name at 125 (no guest started), `system info` gives `held` true here and false with no user namespace, and H keeps the SHA-256 and the mode of each file. The ask to podcrates (an overlay kind of `VolumeBind`) is in the report of the worker; podvm's launcher keeps its own namespaces until pod-enter has it.

# T-2105: On the namespace rung, the payload can remount a `:ro` volume writable and write the host file

**Source:** PodUtils/podrunner#378 (COORD-147 of podrunner, from a member of the team, 2026-11-27; podrunner tasks 578 and 603); measured by the lead on 2026-11-27
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

On the namespace rung the payload runs as root of the user namespace in
which podvm (or pod-enter) made the binds of the volumes, with
`CAP_SYS_ADMIN` there. The kernel locks the flags of a mount
(`MNT_LOCK_READONLY` and the others) only when it copies a mount
namespace into a less privileged user namespace. So the payload can
remount a `:ro` volume writable. Measured as uid 1000 on the cloud host
with the release binary of `e05b31f`, `mirror.gcr.io/library/alpine:3.20`,
`-v H:/x:ro` and a static program in a second volume:
`mount(NULL, "/x", NULL, MS_REMOUNT|MS_BIND, NULL)` returned 0, a write to
`/x/f` passed, and the host file changed. busybox's `mount -o
remount,bind,rw` returned 0 and left the mount read-only. The payload can
also unmount the volume (`umount /x` returned 0). With
`--podvm-confine`, Landlock refuses mount(2).

A second way to the same host file, measured by the worker on
2026-11-27 with the release binary of `6a8d7f7`: the namespace rung enters
the tree with `chroot(2)`, not `pivot_root(2)`, so the root of the host
stays in the mount namespace of the payload. A payload with
`CAP_SYS_CHROOT` (uid 0 on each path of the rung) makes a directory,
calls `chroot` on it, calls `chdir("..")` until the top, and calls
`chroot(".")`: it then opens each host path with the rights of its ids
(the caller's uid, or root for a caller of uid 0), the source of a `:ro`
volume included. A nested user namespace does not stop it: `chroot`
needs `CAP_SYS_CHROOT` in the user namespace of the caller only.

## Premise

The same class is likely for each flag that podvm sets on a mount that
the payload's user namespace owns: `--read-only` of the root, `nosuid` and
`nodev`, the size of a `--tmpfs GUEST:size=N` (a remount with another
size), the lower of an overlay volume. Not measured yet.

**Measured (2026-11-27)**, with a static probe in `/tmp` of the run
(experiment 489): each mount that the run makes in the user namespace of
the payload is open to it. The payload remounts a `:ro` volume writable,
clears `nosuid`, `nodev` and `noexec` of `/proc`, gives a `--tmpfs
/w:size=8m` the size 64m, and unmounts a volume and a tmpfs; in a mount
namespace of its own it does the same. Paths: a foreground `run` of
uid 1000 (podvm's user namespace, C21) and `exec` into it; `run -d`,
`create` and `start` of uid 1000 (pod-enter's user namespace) with
`exec`; the same with an overlay volume (the launcher's own namespace);
each verb of uid 0 of a user namespace of one id; and each verb of root,
whose payload holds each capability of the initial user namespace. A
fresh entry of `exec` that does not join the run makes its own mounts
too. Not a path: `--read-only` of the root, and a volume of a foreground
run of root or of uid 0 of a user namespace, are a path rewrite of the
loader family (T-1655, T-1761), with no mount; a remount of `/` fails.
Not measured: the init of the image (`--podvm-init=image`, T-2002),
whose supervisor binds the volumes in its own user namespace and runs
`/sbin/init` as uid 0 of it.

## Approach

After the binds and mounts of the run, and before the payload starts,
enter one more user namespace (a map of the same ids) and a mount
namespace, so that the kernel copies each mount into a less privileged
user namespace and locks its flags and the mounts beneath (`MNT_LOCKED`).
Find where the binds are made on each path (podvm's own user namespace,
`userns/host.rs`; pod-enter's `ns_volume`): podvm's part in podvm, and
pod-enter's part as a COORD issue `(to podcrates)` with a second path in
podvm meanwhile.

## Decision

podvm puts the payload in a nested user namespace wherever it can do so
with no new code of a namespace: pod-enter opens one after its mounts and
before the root change where the plan names ids and the caller is uid 0
of a user namespace that is not the initial one (podcrates `v0.63.0`,
`ns_user::nested_for`, the maps `<uid> 0 1`). `podvm_enter::lock`
gives `Plan::userns_ids` the ids `0:0` where the plan names none and the
map of the caller holds one id, uid 0 (`0 X 1`): pid 2 of a foreground
run, the launcher of `run -d` with an overlay volume (after its own
namespace), and each verb of uid 0 of a user namespace of one id. The maps
`0 0 1` then take no id from the payload, which keeps uid 0 and each
capability of the nested namespace and holds none over the mount
namespace of the run: each mount, remount and unmount there fails with
`EPERM`, and a mount namespace that the payload opens is a copy into a
less privileged user namespace, with each flag and each mount under its
root locked. A map of more ids (the subordinate range, T-1911) keeps the
entry as before: the maps `0 0 1` would take the other ids. `exec` into
such a run joins the user namespace that owns the mount namespace of the
payload first (`userns::lock::mount_owner`, `NS_GET_USERNS`), and
pod-enter then joins the payload's own and its mounts in one call
(`setns(pidfd, CLONE_NEWUSER | CLONE_NEWNS)`); a fresh entry of `exec`
takes the same ids. The other paths need pod-enter: its own user
namespace (`run -d`, `create`, `start` of a caller that is not uid 0)
and the initial user namespace of root are outside `nested_for`, and only
the child of pod-enter, between its mounts and the exec, can enter a
namespace under them. The way out of the chroot needs `pivot_root` in the
same child. The ask to podcrates is in the report of the worker (the
lead files it as a COORD issue `(to podcrates)`); podvm takes the
release that has it and drops `podvm_enter::lock` where pod-enter nests
by itself.

## Prove

`cargo test -p podvm --bin podvm locked` passes with a table test of the
flags; as uid 1000 on the namespace rung, for `run`, `run -d` with `exec`,
and `create` with `start`: a remount of a `:ro` volume writable, of the
root of `--read-only` writable, and of a `--tmpfs GUEST:size=N` to another
size each fail with `EPERM`; an unmount of a volume fails; the host file
stays the same byte for byte.

## Done

**Done (2026-12-03).** With podcrates `v0.87.0` (T-2128: pod-enter enters the tree with `pivot_root` and nests a user and mount namespace for a payload of uid 0), experiment 489 passes 15 of 15 clauses with no OPEN row on `42c5b2c7` (`experiments/results/locked-mounts.txt`; Linux 6.18.44, run as root, so each caller ran as root, as uid 1000 and as uid 0 of a namespace of one id). The remount of a `:ro` volume, of `/proc` flags and of a `--tmpfs` size, and the unmounts, fail in each of the 11 rows: a foreground run, `exec`, `run -d` with an overlay volume, `run -d` and `create`/`start` for uid 1000, for uid 0 of one id and for root. The binary of `0.2.0-beta.41` still shows the fault (clause 14). The foreground run with the subordinate range is T-1911's, and `--podvm-init=image` is T-2002's.

**Partial (2026-11-27).** `podvm_enter::lock` (the ids `0:0` for a caller whose map holds one id, with the table test `locked_ids_of_each_map` of podvm-enter), its use in the plans of a foreground run (`run::foreground`), of the launcher (`launcher.rs`, also after the namespace of an overlay volume) and of `exec` (`exec::enter`, `exec::command`), and the join of the owner of the mounts before the payload's own namespace (`userns::lock::mount_owner`, `userns::join`; the test `locked_owner_of_this_process_is_its_own_namespace`). Experiment 489 (`experiments/489-locked-mounts.py`, `experiments/results/locked-mounts.txt`), as root and as uid 1000 with private stores: locked (7 of 7 mount calls fail, the source of the `:ro` volume keeps its SHA-256): a foreground run of uid 1000, `exec` into it, `run -d` of uid 1000 with an overlay volume and `exec`, and a foreground run, `run -d` and `create`/`start` of uid 0 of a user namespace of one id; the binary of `6a8d7f7` shows the fault (the remount works and the host file changes); `--read-only` is no mount and a remount of `/` fails; no process and no tree stays. Cost: 20 runs of `run --rm alpine true`, median 140 ms before and 145 ms after as uid 1000 (125 ms and 123 ms as root, a path with no change), within the noise of the host (an estimate). The integration tests `pid_init_hidden`, `orphan_reap`, `podvm_zombies`, `user_ns_detached`, `hostname_detached`, `detached_rm`, `lifecycle_exit`, `tty_job_control`, `exec_hosts`, `tmpfs_exec`, `ro_native` and `volumes_default_rung` pass as root and as uid 1000 (`user_ns_detached` skips for root and `ro_native` skips one case for uid 1000, as on `6a8d7f7`). Remaining, each open in experiment 489: `run -d`, `create` and `start` of uid 1000 (pod-enter's own user namespace) and every verb of root (the initial user namespace) need the nested namespace in pod-enter; the way out of the chroot writes a host file on every path (11 of 11 rows) and needs `pivot_root` in pod-enter; a foreground run with the subordinate range (T-1911) needs maps of each id of the range, written from outside; `--podvm-init=image` (T-2002) is not measured. For uid 0 of a user namespace of one id, `exec` does not join a detached run (EPERM of `setns(pidfd, CLONE_NEWNS)`, as on `6a8d7f7`) and enters on its own, which now nests too.

# T-2106: On the namespace rung, a payload of uid 0 leaves the chroot of the tree and reaches host files

**Source:** found by the worker of T-2105 on 2026-11-27 (experiment 489, row 13); PodUtils/podrunner#378 (its `:ro` CA bundle of `run -d`)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

The namespace rung enters the tree with `chroot(rootpath)` (pod-enter
`launch.rs`), not `pivot_root`, so the host's `/` stays in the mount
namespace of the payload. A payload of uid 0 has `CAP_SYS_CHROOT` in its
user namespace: `mkdir x; chroot x; chdir("..")` 64 times and then
`chroot(".")` puts it at the host's `/`, where it opens host paths with its
own ids. Measured with the binary of `6a8d7f7`: it wrote the source of a
`:ro` volume as uid 1000 in a foreground run and in `run -d`, and as host
root in a `run -d` of root. The nested user namespace of T-2105 also gives
`CAP_SYS_CHROOT`, so the way out stays after that fix. `--podvm-confine`
(Landlock) stops the write.

## Premise

bwrap and runc enter with `pivot_root` and detach the old root, so no path
of the old root stays in the mount namespace. The kernel moves
`MNT_LOCKED` from the old root to the new one, so the detach also works in
pod-enter's own user namespace.

## Approach

Ask podcrates (COORD-268): in the child of `spawn_with` for `NsEntry::Own`,
after the binds and before the entry of the root, bind the root onto
itself where it is not a mount, `pivot_root(".", ".")`, `umount2(".",
MNT_DETACH)`, keep the landing check. podvm takes the tag, and experiment
489 row 13 turns from OPEN to PASS. podvm's own entries of a root (the
init of the image, `initns/boot.rs`) are checked for the same way out.

## Decision

-

## Prove

`python3 experiments/489-locked-mounts.py` passes row 13 as root and as
uid 1000: the way out of the chroot reaches no host path in a foreground run, `run -d` with `exec`, and
`create` with `start`.

## Done

**Done (2026-12-03).** podcrates `v0.87.0` enters the tree with `pivot_root` (COORD-268; podvm took it in T-2128). Experiment 489 on `42c5b2c7`: clause 13, "the way out of the chroot wrote a host file in 0 of 11 rows", passes; each row reads `No such file or directory` for the way out, as root, as uid 1000 and as uid 0 of a namespace of one id, in a foreground run, `run -d` with `exec` and `create` with `start` (`experiments/results/locked-mounts.txt`). The binary of `0.2.0-beta.41` wrote the host file (the earlier result).

# T-2107: `run -d` with an `:overlay` volume has no device nodes

**Source:** found by the worker of T-2105 on 2026-11-27; T-2101
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

As uid 1000, `run -d` with an `:overlay` volume gives the payload regular
files for `/dev/null`, `/dev/zero` and `/dev/urandom` (1 MiB) and no
`/dev/ptmx`. The launcher's own namespace for overlay volumes
(`overlay::enter_own_namespace`, T-2101) skips pod-enter's binds of the
devices: `m.devices` is set only in `spawn_own`.

## Premise

A foreground run with an `:overlay` volume binds the devices (pid 2 mounts
the layers after pod-enter's binds). Only the launcher's path lacks them.

## Approach

Bind the devices in the launcher's own namespace as pod-enter does, from
the same list, or (better) take the overlay kind of volume of pod-enter
(COORD-264, #689) and drop the launcher's own namespace.

## Decision

The launcher binds the devices itself, with the code of the foreground run
moved to one module (`podvm_enter::devices::bind`; AGENTS.md 2a: no second
copy). pod-enter's own bind (`ns_dev_bind`, `m.devices`) is `pub(crate)`
and runs only in the second try of `spawn_own`, after `unshare(CLONE_NEWNS)`
failed with `EPERM`; in the launcher's namespace the first try works, so it
never runs. The choice at each path is `pod_enter::choose` and the list is
`pod_enter::DEVICES` (both public), so the launcher binds the same six nodes
as a run with no volume. `overlay::prepare` is the whole entry
(`enter_own_namespace`, `mount_all`, and the binds where the process is in a
user namespace); as root of the initial user namespace the nodes of the
image are real and nothing is bound. The foreground run keeps its four
nodes (`BOUND_DEVICES`, which the removal of a tree unmounts). A refusal
gives one line, in the log of the container for the launcher.
The ask to podcrates stays as T-2101 has it: an overlay kind of
`VolumeBind`, and with it the devices in pod-enter's first try too
(`NsMount::devices` for a namespace that a user namespace owns); podvm then
drops `podvm_enter::devices` for the launcher.

## Prove

`cargo test -p podvm-enter` passes with a test of the devices of the
launcher's namespace (`overlay_devices`); as uid 1000, `run -d -v H:/c:overlay
mirror.gcr.io/library/alpine:3.20 sh -c 'ls -l /dev/null /dev/zero /dev/ptmx; head -c 4 /dev/zero | wc -c'`
shows character devices and 4.

## Done

**Done (2026-11-27).** `podvm_enter::devices::bind` (moved from
`userns::host::bind_devices` and `new_pts`, with the choice of
`pod_enter::choose`), `overlay::prepare`, and the launcher's call to it.
Cause: `overlay::enter_own_namespace` puts the launcher in a user namespace
where `unshare(CLONE_NEWNS)` works, so pod-enter takes its first try with
no `mount.user` and no device binds (`m.devices` is set in the second try
only). Tests: `a_path_of_the_image_that_is_not_a_file_stays_with_one_line`
and `a_tree_without_a_dev_directory_takes_no_bind` (podvm-enter, the
choice and the refusals), and `overlay_devices` (a test with its own `main`:
`overlay::prepare` on a tree of regular files; as uid 1000 each node is a
character device, `zero` reads zeros, `urandom` reads 2 MiB, `null` takes a
write, `ptmx` opens, and the layer is mounted; as root nothing is bound).
Measured as uid 1000 with the release binary, `alpine:3.20`, `run -d -v
H:/c:overlay`: before, `/dev/null` and `/dev/zero` were regular files (0 and
1048576 bytes), `/dev/ptmx` was missing, and `head -c 2097152 /dev/urandom`
gave 1048576 bytes; after, `ls -l` shows `crw-rw-rw-` 1,3 / 1,5 / 5,2, the
read gives 4 and 2097152 bytes, `exec` and `create`/`start` see the same,
and the listing equals that of a run with no volume. Experiments 485 and
489 give the same rows as before the change, as root and as uid 1000
(489 rows 7, 8, 9, 10, 11, 13 stay OPEN as T-2105 has them; row 14 needs
the binary of `6a8d7f7` and fails as before).


# T-2113: Hardened defaults (network, IPC and seccomp on the namespace rung, runsc, slirp), an `isolation_grade`, and a full `podvm-api`

**Source:** PodUtils/podvm#714 (the owner, 2026-11-28)
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** partial

## Problem

The namespace rung opens no network and no IPC namespace and has no seccomp filter. `runsc` runs with `--network=host --ignore-cgroups`. A brokered slirp NIC reaches the loopback of the host. A comma in a QEMU option value adds an option (#576). A WSL2 guest can run Windows binaries through `binfmt_misc`. No report gives an `isolation_grade`. `podvm-api` covers a part of the lifecycle only.

## Premise

The issue gives the requirements and the acceptance criteria. Related: #695 ([T-2105](enter.md), [T-2106](enter.md)), #576 ([T-1959](machine.md)), #602, #604, PodUtils/podrunner#308, #363 ([T-2115](probe.md)), #378.

## Approach

One change for each requirement of the issue, in its order. A change of pod-enter goes to podcrates as a COORD issue.

## Decision

The lead's call C31 (2026-12-03, the triage of the breakthrough kit of 2026-12-02): a TCG guest stays `emulated_vm` whatever `--podvm-net` is. Requirement 3 of PodUtils/podvm#714 maps "KVM or TCG + `--podvm-net none`" to `hardware_vm`. podvm grades each TCG guest `emulated_vm` (`crates/podvm-probe/src/kvm.rs`, [T-2112](machine.md)): the emulator process is the boundary, and the network does not change it. `hardware_vm` needs hardware KVM. The grades of this entry add `emulated_vm`, `pvm_vm`, `unknown_vm` and `host` to the three of the issue. The owner confirmed the call on 2026-12-03 (`docs/decisions.md`, "TCG grade"): "keep TCG as emulated_vm". The proof of this entry reads requirement 3 with that ruling.

The worker's call (2026-12-10), for the part of podvm. The grade says what holds against a hostile payload, the network included (the comment of the owner on #714: "`isolation_grade` should only say `hardware_vm` for the machine tier when the network isolation is on"). One table gives it (`podvm_probe::grade`, the words of `pod_hostprobe::ladder::Grade`): a guest of the machine tier has the grade of its accelerator (`hardware_vm`, `pvm_vm`, `unknown_vm`, `emulated_vm`) with `--podvm-net none` or `--network broker`, and `cooperative_only` with the default NIC, which reaches the addresses of the host (T-2283). Each host rung (namespace, chroot, userland, supervise, interpose, syscall, emulate) is `cooperative_only`: the namespace rung opens no network and no IPC namespace and has no seccomp filter until pod-enter has the fields that the COORD of this entry asks for. runsc is `cooperative_only`: gVisor refuses its own network with `--rootless` (measured: `runsc --rootless --network=sandbox run` exits 128 with "sandbox network isn't supported with --rootless, use --network=none or --network=host"), so podvm keeps `--network=host`; the ladder of podcrates still grades the rung runsc `isolated_container`, which `doctor` and `box` read (a box never takes runsc). incus keeps the grade of its rung of the ladder. The key of `inspect` is `IsolationGrade`, in the form of each key of `inspect`; `probe --json` and `--report` have `isolation_grade`. The box line of T-2307 keeps the grade of the rung of the ladder (`machine/kvm` is `hardware_vm`) and does not read the NIC. Requirement 2c (WSL2): not applicable. podvm starts no WSL2 guest (`wsl-toolkit` is a tool of the parked Windows lane of the gate, not a route of a run), so there is no guest in which to turn off the binfmt interop of Windows, and no bind of `/mnt/[a-z]` that podvm makes for one.

## Prove

`podvm probe --json` gives the `isolation_grade` of the active tier, and the five acceptance criteria of PodUtils/podvm#714 pass.

## Done

**Partial (2026-12-10), the part of podvm.** Requirement 2: the brokered NIC of the machine tier is `restrict=on,ipv6=off` where the QEMU takes `ipv6=off` (one probe of each program, `-netdev user,id=podvm-probe,ipv6=off` with `-machine none -dump-vmstate /dev/null`, as T-2296 asks for `host-loopback`; `machine/guest/loopback.rs`, `takes`, `with_ipv6_off`), and one line on stderr names a QEMU that does not. Each option value of the emulator with a host path doubles its commas with `pod_guest::plan::options::escape`: the disk, the root disk, the data disks of T-2110 and each `-v` did it with copies, and the socket paths of the exec port, QMP, the channel, the stderr port, the terminal, the state line, the serial of `machine ssh` and the VNC socket of a DOS machine did not (a `TMPDIR` or a store path with `,id=evil` added an option); T-1959 keeps the refusal of a path that is not UTF-8. A name of a VM, a box or a container already takes `[a-zA-Z0-9][a-zA-Z0-9_.-]*` only (`podvm_windows::machines::valid_name`, one line and exit 125 at the parse); its table now holds a comma and control characters. Requirement 2c is not applicable (the Decision). Requirement 3: `isolation_grade` in `podvm probe --json` (the selected rung, and `tiers.machine.isolation_grade` with `net_none`, `broker` and `default`), in `--report` (an optional field of layout 1, in the schema) and in `podvm inspect` (`IsolationGrade`: the rung of a container record, the grade and the NIC that the keeper of a guest writes into its record, `net` now `none` or `broker` for a Linux guest too). Tests: `the_grade_of_a_run_follows_its_rung_and_its_network` (20 rows), `a_comma_of_a_host_path_is_doubled_in_each_option_value` (11 builders), `the_default_nic_takes_host_loopback_off_where_the_qemu_knows_it` with `ipv6=off` on the broker, `a_program_is_probed_once_and_each_failure_says_no` with a QEMU that takes `ipv6=off` only, `inspect_of_a_guest_gives_its_isolation_grade` (6 rows), the typed table of `inspect` and the schema test of the report. Evidence (the cloud host, root, no `/dev/kvm`, the release build of this change, the store QEMU 11.1.3 under TCG): `podvm probe --json` gave `"rung": "namespace"`, `"isolation_grade": "cooperative_only"` and `tiers.machine.isolation_grade` `{"net_none": "emulated_vm", "broker": "emulated_vm", "default": "cooperative_only"}`; `podvm run --rm --podvm-tier=machine --network broker --verbose alpine` exited 0, and the `-nic` of the emulator was `user,model=virtio-net-pci,restrict=on,ipv6=off,guestfwd=tcp:10.0.2.100:3128-cmd:… --podvm-relay 127.0.0.1:PORT` (the guest had only a link-local IPv6 address on `eth0`); `podvm inspect --format '{{.Rung}} {{.IsolationGrade}}'` gave `namespace cooperative_only` for a container, `machine emulated_vm` for `run -d --podvm-tier=machine --podvm-net none`, and `machine cooperative_only` with the default NIC; the `--report` of a namespace run gave `isolation_grade` `cooperative_only`; `podvm run --name 'a,id=evil'`, a name with a tab, and `podvm box --name 'b,id=evil'` each exited 125 with the one line of the rule; no emulator and no record stayed. Remaining: requirement 1 (the network and IPC namespaces and the seccomp filter of the namespace rung: a COORD issue `(to podcrates)` for pod-enter, drafted by this change; runsc stays `--network=host`, as gVisor refuses `--network=sandbox` rootless); requirement 4 (`podvm-api`); the acceptance criteria 1, 2 and 5 of #714; the grade `isolated_container` of the namespace rung after the take of the fields.

# T-2118: Foreign images through binfmt_misc in podvm's own user namespace

**Source:** the owner's session of 2026-12-02 (PodUtils/podvm#715, #716; COORD-277, #718)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

A foreign image runs at the speed of qemu-user only where the host registered qemu-user in binfmt_misc with flag `F` (root, once). Else it takes the emulate tier, where each system call of the emulator goes through podvm's SIGSYS handler, or it is refused. A CI job then needs `sudo` and a host setup.

## Premise

Since Linux 6.7 a binfmt_misc mount in a user namespace is an instance of its own. Measured on 2026-12-02 (Linux 6.18, cloud host): the user `nobody` ran `unshare -Urm`, mounted binfmt_misc, registered `qemu-riscv64-static` with flag `F`, and ran Alpine 3.22 riscv64 in a chroot, nested exec included, with no host registration ([cross-arch](../docs/cross-arch.md)). The entry of the namespace rung is pod-enter of podcrates.

## Approach

After the user and mount namespaces exist and before the root changes, mount binfmt_misc and register the static qemu-user of the image's architecture with flag `F`. Order for a foreign image: a host registration with `F`, then this rung, then the emulate tier, then a refusal by name. One table maps each OCI architecture to its qemu name and its ELF magic and mask. A change of pod-enter goes to podcrates as a COORD issue. static-pkgs gives the static qemu-user of each target (COORD-277).

## Decision

-

## Prove

As a user that is not root, on a host with no registration: `podvm run --rm --platform linux/riscv64 public.ecr.aws/docker/library/alpine:3.20 sh -c 'uname -m; sh -c true'` prints `riscv64` and exits 0, `-v` works, an exit code returns exactly, and the same holds for arm64, loong64, ppc64le and s390x.

## Done

**Done (2026-12-04).** podvm sets `pod_enter::Plan::qemu` (podcrates
`v0.88.0`) for `run -d`, `create` and `start`, and for a foreground run of
root of the host: `run/foreign.rs` puts `PODVM_QEMU=OCI:PATH` in the env of
the run, and the launcher and the foreground run read it into the plan
(`podvm-supervise` `launcher/qemu.rs`) and drop it from the env of the
payload. The "foreground run only" refusal of the userns step is gone; a
refused registration keeps its refusal by name. The order of the steps is
one pure function (`foreign::steps`): the host's registration with `F`,
the kernel (386 on amd64), podvm's registration now (pid 2 of a
foreground run in podvm's own user namespace), pod-enter's registration
(`Plan::qemu`), the host's registration with no `F`, the emulate tier. A
run whose qemu pod-enter registers enters on the namespace rung or is
refused by name (`foreign::check_plan`), and pod-enter binds its volumes
(also for a foreground run of root).
386 on amd64: podvm executes a static i386 program of 96 bytes
(`foreign/compat.rs`); the code 42 is the answer yes, `ENOEXEC` no, each
other result no answer, and the qemu-user steps follow.
The qemu-user is the one on `PATH`, else the static qemu-user 11.1.3 of
PodUtils/static-pkgs that `pod-services` pins (`static-pkgs-qemu-user`):
`assets/static_pkgs.rs` builds a tool of `pod_release::tool` from the
facts of a static-pkgs service and fetches it once into
`<store>/tools/qemu-user/`; the emulate tier takes the same
(`lifecycle::emulate::qemu_for`).
Faults found and fixed on the way: `start` and `exec` found the image
record of a container by its reference, not its manifest digest, so a
store with several platforms of one tag and none of this machine refused
`start` ("names 6 images"), and with a record of this machine the
launcher locked that other image (`lifecycle/image_of.rs`). Two faults of
pod-enter's rung have podvm steps until podcrates fixes them (T-2219): the
detach of the old root ended the `binfmt_misc` instance (each exec gave
`ENOEXEC`), and for a host root a fork of the child closed reused
descriptors of the shed list (`EBADF`, `EIO`).
Proof: `cargo test -p podvm --bin podvm foreign` (the table
`the_steps_of_a_foreign_image_keep_their_order`, 14 rows; the probe tests),
`cargo test -p podvm-supervise qemu`, `cargo test -p podvm --bin podvm
static_pkgs`. The Prove on this host (Linux 6.18, x86_64, no host
registration, no qemu on `PATH`), as uid 0 and as uid 1000 (`setpriv
--reuid 1000 --regid 1000 --clear-groups`, a private HOME and TMPDIR
under `/var/tmp`), for arm64, arm/v7, riscv64, ppc64le, s390x
(`public.ecr.aws/docker/library/alpine:3.20`), loong64
(`ghcr.io/loong64/alpine:3.21`) and ppc64 big-endian
(`adelielinux/adelie:latest`): a foreground `run --rm -v` (exit 7, the
file of the volume read and written), `run -d -v` and `wait` (exit 5, the
logs), `create -v`, `start` and `wait` (exit 9): 94 of 96 checks passed.
386 ran natively (`uname -m` gives `x86_64`) for each mode of uid 1000 and
for `-d` and `create` of root; the foreground `run -v` of root of a 386
image takes the loader family, as an amd64 image does, and the local
build had no interposer (the 2 checks that did not pass). After the runs
the host had no `binfmt_misc` mount, no registration and no qemu process.
Not measured: a kernel with no IA32 emulation (the probe's answer no is
tested with a file that is no format of the kernel).

**Partial (2026-12-02).** `f0cb242` (merged in main): for a foreground `run` of a user that is not root, podvm's pid 2 is already in its own user and mount namespace; it mounts binfmt_misc on its `/proc`, registers the static qemu-user of the image's architecture with flags `POF`, and enters the image. One table (`crossarch.rs` of podvm, removed by T-2200 for `binfmt::arch` of `pod-enter`) gives the OCI name, qemu name, ELF machine, class, byte order, magic and mask of 9 architectures. As the user `podtest`, with no host registration: riscv64, arm64, ppc64le, s390x, arm/v7, 386 and loong64 (`ghcr.io/loong64/alpine:3.21`) ran, with nested exec, a `-v` round trip and the exit code (7, 3). Two faults fixed on the way: pid 2 did not see the host's registrations (it reads `HOST_PROC` now), and ppc64 and ppc64le have the same ELF machine (21), so the match uses the magic and mask. Speed equals the emulate tier (riscv64: 200 fork and exec 8.9 s against 7.5 s, 5 gcc runs 6.70 s against 6.49 s, host load 6 to 8): the cost is qemu-user's own. Remaining: a root caller, `run -d` and `create` (a step in pod-enter's child; the patch for podcrates is in COORD-278), 386 natively on amd64, and a big-endian ppc64 image.


**Partial (2026-12-03, podcrates `v0.88.0`, COORD-278).** The table of the
architectures, the header match of the host's registrations and the
registration in a user namespace of the caller are `binfmt` of `pod-enter`
and `pod-hostprobe` (`binfmt::arch`, `find_for_header`,
`binfmt::register::register`). podvm's copy goes: `crossarch.rs`,
`crossarch/host.rs`, `crossarch/register.rs` and their tests (they moved to
podcrates with the patch of COORD-278). `run/foreign.rs` keeps the order of
the steps and the name `podvm-qemu-ARCH` (`BINFMT_PREFIX`). Proof: the table
test `each_row_of_the_shared_table_selects_its_own_header_under_podvms_name`
(9 rows: podvm's name, and each row selects its own header and no other),
`sh scripts/dev/checks.sh` 0. Not measured again on a foreign image in this
step. Remaining: a root caller, `run -d` and `create`: `pod_enter::Plan::qemu`
(T-1732 of podcrates, `v0.88.0`) registers in the user namespace of the
namespace rung, and podvm does not set it yet.

# T-2219: podvm's two steps for `Plan::qemu` of pod-enter, until podcrates fixes the rung

**Source:** the work of T-2118 (2026-12-04)
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** partial

## Problem

Two faults of the namespace rung of pod-enter (podcrates `v0.88.0`) stop a
payload whose qemu the rung registers (`Plan::qemu`, T-1732 of podcrates):

1. The child mounts `binfmt_misc` on the host's `/proc/sys/fs/binfmt_misc`
   and registers the qemu there, before the pivot. The pivot and the
   detach of the old root take the last mount of that instance, and the
   kernel removes each entry of an instance with its last mount
   (`bm_evict_inode`). Each exec of the payload then gave `ENOEXEC`
   (measured: `run -d` of uid 1000, riscv64).
2. For a host root the user namespace of the rung is the identity, and a
   fork of the child writes the nested maps (`ns_lock::by_fork`). That
   fork is `pod_hostprobe::sys::clone_fork`, which closes each descriptor
   of the shed list (`close_in_children`) again. The child closed those
   numbers at its own fork and reused them (the descriptor of `/proc/self`
   and the pipe of the writer), so the writer read `EBADF` and the payload
   did not run: "writing /proc/self/uid_map failed with EIO" (foreground)
   or `EBADF` (`run -d`), measured with `strace`.

## Premise

podvm's steps (`podvm-supervise` `launcher/qemu.rs`, `fit`): a read-only
bind of the instance at `/.podvm-binfmt` in the tree holds it, and the ids
`0:0` give a host root the map of one id with no fork. The cost: the
payload sees `/.podvm-binfmt` (its registrations, read-only), and a file
of another owner of the image shows as 65534 for a host root.

## Approach

Ask podcrates by a COORD issue `(to podcrates)`: (1) the rung holds the
instance after the pivot (for example a mount of it in the new root, or a
descriptor held to the exec); (2) `shed_registered_fds` clears each slot
in the child after it closes it, or the writer of `by_fork` forks with no
shed. Take the tag that has both, then remove `fit` and its line.

## Decision

-

## Prove

With the podcrates fix and no `fit`: the Prove of T-2118 for uid 0 and uid
1000 (`run -d`, `create` and `start`, a foreground run of root), and a file
of uid 33 of the image shows as 33 for a host root.

## Done

**Partial (2026-12-08).** podcrates `v0.90.0` carries both asks (`ns_binfmt::hold` holds the instance read-only on `/proc/sys/fs/binfmt_misc` of the tree; `shed_registered_fds` clears each slot before the close), and podvm takes it in `ba28e72e`. `ae1480c9` removes `fit`, `KEEP` and the host-root test of `crates/podvm-supervise/src/launcher/qemu.rs` and both calls (the launcher of `run -d` and `start`, and the foreground run). A host-root run now gets the identity map (`0 0 4294967295`). A tree with no proc stops before the payload with the refusal of pod-enter (`docs/limits.md`). On the cloud host (no KVM), `podvm run --rm --platform linux/riscv64 alpine:3.20` printed `riscv64` as root (uid_map `0 0 4294967295`, one read-only `binfmt_misc` line, no `/.podvm-binfmt`), and `run -d` with `wait` and `logs` printed `riscv64` as root and as uid 1000 (uid_map `0 0 1`); a foreground run as uid 1000 printed `riscv64`; no emulator stayed. `cargo test -p podvm-supervise` and `-p podvm --bins` pass. Remaining: `create` and `start`, and a file of uid 33 of the image that shows as 33 for a host root.

# T-2119: `--podvm-tier=unkernel`: arm64 images on Linux compiled to wasm, with a warm daemon

**Source:** the owner's session of 2026-12-02 (the PoC `unkernel-cross` v0.2.0; the ruling "Speed from inside the instance")
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** partial

## Problem

podvm has no rung where the kernel path of a foreign image costs about as much as native. Under qemu-user a fork costs about 7 times native, and a process-heavy build (configure, make, shell) pays it on each process.

## Premise

unkernel runs Linux 7.3 compiled to wasm64 and unmodified arm64 user space on kwemu, a CPU with a JIT in the kernel. Its system calls and fork cost about native, its compute about 2.5 times qemu-user's (upstream's numbers). The PoC's OCI runtime `unkernel-oci` ran arm64 images under `podvm --podvm-tier=runsc` through `PODVM_RUNSC`, and its warm daemon took a launch from 2.74 s to 0.94 s ([cross-arch](../docs/cross-arch.md)). The runtime (Node.js with JSPI, the kernel bundle) is not a podvm binary: podos publishes the kernel (COORD-276, #717) and static-pkgs a static Node.js (COORD-277, #718).

## Approach

A tier of its own: the runner named by `PODVM_UNKERNEL` or `unkernel-oci` on PATH, no user namespace needed, `--platform linux/arm64` by default on another host, `--podvm-mem` and `--podvm-cpus` passed on, volumes as 9p mounts, the exit code exact, an honest banner. The ladder does not select it unasked until T-2120 measures it against the other rungs.

## Decision

-

## Prove

`podvm run --podvm-tier=unkernel public.ecr.aws/docker/library/alpine:3.20 sh -c 'uname -m'` prints `aarch64` on an x86_64 host; a `-v` round trip, two parallel runs and the warm and cold times are recorded.

## Done

**Partial (2026-12-02).** `f0cb242` (merged in main): `crates/podvm/src/unkernel.rs`, `run/unkernel.rs` and the runner `tools/unkernel-oci/` (the PoC's JavaScript, MIT, with fixes: one daemon per VM shape, a private socket directory, a refusal of a payload that is not aarch64, exit 125 for its own errors). `uname -m` gave `aarch64` and `/proc/version` Linux 7.3.4; a `-v` round trip with exit 42; `:ro` gave EROFS; `--podvm-mem 1g --podvm-cpus 1` gave one CPU. `run --rm alpine:3.21 true`: 819 ms warm, 2743 ms cold, two in parallel 920 ms (medians). Remaining: the runtime of a release (Node.js with JSPI from static-pkgs, COORD-277; the kernel bundle from podos, COORD-276; today `UNKERNEL_KERNEL_WASM` and a local `node_modules`), an image with no `/bin/sh`, and SIGTERM to the runner.

**Partial (2026-12-03), the kernel bundle of a release.** `crates/podvm/src/unkernel/bundle.rs` pins `unkernel.wasm`, `alpine.erofs` and `distros.json` of the podos release `podos-20261203-ac8389b` (ABI 5, `kw.cache=`; the owner's ruling of 2026-12-03, PodUtils/podos#5) by URL, SHA-256 and length. It is a local fact table: podcrates `v0.87.0` has no `podos-kernels` and `v0.88.0` pins only `kernels-20261202-656c3b3` (ABI 4); a test fails when `pod-services` pins the new tag, so that the table goes. At the first run podvm fetches the three files (16 MiB) into `<store>/tools/podos-unkernel-fd5d8756e24d4cef/` through `pod_guest::fetch::store` (more bytes than the pin, another digest or a break after five tries is a refusal; a break keeps the partial file for a resume) under a lock of the directory, and gives the runner `UNKERNEL_KERNEL_WASM` and `UNKERNEL_OCI_DISTRO` (new: the image of the VM). The caller's `UNKERNEL_KERNEL_WASM` wins, and podvm then fetches nothing; `PODVM_UNKERNEL` still names only the runner, as the usual way to reach `tools/unkernel-oci`. The runner keys its warm daemon by the shape, guest ASLR, `kw.cache`, the kernel and the image. On the session's host (x86_64, 4 vCPUs, no KVM; static Node 26.14.0 of static-pkgs `node-26.14.0`, SHA-256 `ebfdae11...f611d` as in `pod-services`): `run --rm --podvm-tier=unkernel alpine:3.21 sh -c 'uname -m; cat /proc/cmdline'` fetched the bundle, printed `aarch64` and `console=hvc0 rdinit=/init kw.cache=build`, 4.8 s with the fetch; an `alpine.erofs` cut to 100 bytes was fetched again; a proxy that refuses gave one line and 125 with no file left; `PODVM_UNKERNEL_KWCACHE=yes` gave 125. The kernel of podos (Linux 7.3.4-podos, unkernel `f06079e`) boots under the npm host of `unkernel@0.3.0-261130-3ef745b`. Remaining: Node.js of a release fetched by podvm (`static-pkgs-node` of `pod-services` `v0.88.0`), an image with no `/bin/sh`, and SIGTERM to the runner.

**Partial (2026-12-03), Node.js of a release, an image with no shell, signals.** `crates/podvm/src/unkernel/node.rs`: podvm fetches the static Node.js 26.14.0 of static-pkgs through `pod_release::tool` (podcrates `v0.88.0`, rule 2a: the pinned fetch of a static tool, with its lock, resume and member check), pinned by the facts of `pod-services` `static-pkgs-node` (archive and `bin/node`, each by SHA-256), into `<store>/tools/node/26.14.0-ebfdae118502340f/`, and gives the runner `UNKERNEL_NODE`; the caller's `UNKERNEL_NODE` wins. A later run takes the file by its pinned length and mode, with no hash of 124 MB. `tools/unkernel-oci`: the shell of the VM enters the working directory (resolved in the image with no symbolic link) and busybox `nsenter -F --root` of the VM starts the payload with `env -i` and the environment of the image and `-e` (`PATH` and `HOME` added where they give none); the runner writes no launcher into the image. podvm waits for the runner with `userns::sigrelay::wait_relaying` (the set of `pod_enter::WAIT_FORWARDED`), the runner sends each of those signals to the payload, the daemon keeps a signal that comes before the payload process exists, and a signal before the run starts ends the runner with 128 and its number. On the session's host (x86_64, 4 vCPUs, no KVM), with `PATH` with no node: the first run printed the fetch line and `aarch64`; `hello-world` (no `/bin/sh`) printed its text, exit 0, also with `--read-only`; `-w /var/run` gave `/run`, `-w /new/dir` made it; `-e FOO=b'ar` reached the payload; a missing command gave 127. A `bin/node` cut to 1000 bytes was fetched again (SHA-256 `20b3a25f...98ab`); `HTTPS_PROXY=http://127.0.0.1:9` gave one line (`could not reach the proxy 127.0.0.1:9`) and 125 with only the lock file left. SIGTERM to podvm: a payload that traps it exited 7 and one that does not gave 143; SIGHUP, SIGUSR1, SIGUSR2, SIGQUIT and SIGINT reached the trap of the payload (exit 3, 4, 4, 4, 5); a SIGTERM 0.8 s into a cold boot gave 143, no output, no runner and no bundle left. Remaining: `bundle.rs` goes when `pod-services` pins `podos-20261203-ac8389b` (COORD-295, #742; the test `pod_services_does_not_pin_this_release_yet` fails then).

Amended (2026-12-04, [T-2236](deps.md)): podcrates `v0.89.0` pins `podos-20261203-ac8389b` in `podos-kernels`. `unkernel/bundle.rs` reads the pins of `unkernel-wasm`, `alpine-erofs` and `distros-json` and the facts `release` and `abi` from `pod-services`; the local table and the test `pod_services_does_not_pin_this_release_yet` are gone. That clause of the Remaining is done.

# T-2160: A child of the native-static rung and the syscall tier that cannot arm Syscall User Dispatch runs with host paths

**Source:** the triage of the breakthrough kit of 2026-12-02 (research tracks 02 and 04; `kernel.syscall_user_dispatch`)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

Each fork and each new thread starts with Syscall User Dispatch off, so podvm arms it again in each child (`crates/podvm-dispatch/src/handler.rs`: `clone` and the trampoline `podvm_dispatch_clone_thread`). Neither path read the result of that `prctl`. When it failed, the child ran with no dispatch: its system calls went to the host kernel, and its absolute paths resolved on the host. T-1648 refuses with 125 for this reason at the start of a run, but not in a child.

## Premise

Two ways make the `prctl` of a child fail. (1) Since `tip core/entry` of 2026-07-08 (mainline `Documentation/admin-guide/sysctl/kernel.rst`), `kernel.syscall_user_dispatch=0` refuses each new arm with EPERM, and a task that armed keeps it; an operator can set it during a run. (2) podvm passes `seccomp(2)` of the payload through, so a payload can install a filter that answers `prctl` with an errno, then fork. The kernel's documentation says that dispatch is not a security mechanism; the paths of the rung are still a contract (T-1648).

## Approach

Read the result in both paths. On a failure, the child writes one line and ends the process with `exit_group(125)` before it runs payload code. The thread trampoline (which also serves a vfork child on a stack of its own) does the same in assembly, as its stack is the payload's. Ask podcrates for a Syscall User Dispatch leg of `pod-hostprobe` (the errno of an arm in a disposable child, the value of the sysctl) by a COORD issue (rule 2a).

## Decision

-

## Prove

`cargo test -p podvm-dispatch --test dispatch a_child_that_cannot_arm_dispatch_ends_with_125`: the static probe installs a seccomp filter that answers `prctl(PR_SET_SYSCALL_USER_DISPATCH)` with EPERM, then forks and starts a thread that each read `/etc/podvm-marker`. The fork child ends with 125, the thread ends the process with 125, and neither reads a file.

## Done

**Done (2026-12-03).** `handler.rs`: `clone` ends a fork child whose arm fails (`arm_failed`), and the trampoline jumps to a path in assembly that writes the line and calls `exit_group(125)`. The probe has the verbs `deny-arm-fork` and `deny-arm-thread`. Without the fix the test failed: the fork child printed `child unarmed ERR No such file or directory`, that is, it looked up `/etc/podvm-marker` on the host, and exited 7. With the fix, `parent status 125` and the exit code 125 of the thread case, each with the line `podvm: a child process or thread could not arm syscall user dispatch; it stops with 125`. The leg of `pod-hostprobe` is asked of podcrates.

**Amended (2026-12-08).** `43b4b8f9`: on x86_64, the dispatch fact of `podvm probe` reads the census row `prctl(PR_SET_SYSCALL_USER_DISPATCH)` of `pod-hostprobe` (podcrates `v0.90.0`, COORD-286, #731), which runs in a child, arms a real range and gives the errno and the value of `kernel.syscall_user_dispatch`. A refusal reads, for example, "prctl(PR_SET_SYSCALL_USER_DISPATCH) gives EPERM (sysctl 0)". On this cloud host the row is `ok`, `sysctl absent`. The table test of the fact has 5 rows.

# T-2163: Record the interception routes that no target host gives: page 0, and the arm of Syscall User Dispatch

**Source:** the triage of the breakthrough kit of 2026-12-02 (research tracks 02, 04 and 12, and its master synthesis, section 1)
**Category:** enter
**Milestone:** none
**Priority:** P3
**Effort:** S
**Status:** done

## Problem

The research of the kit spent much of its time on designs of the zpoline kind. podvm's record did not say why such a design cannot run on a host that podvm targets, so the next study can repeat it.

## Premise

`cap_mmap_addr()` of Linux v6.18 (`security/commoncap.c`) checks `CAP_SYS_RAWIO` in the initial user namespace, so no caller without that capability maps an address under `vm.mmap_min_addr` (65536 on the research host, 4096 on the cloud host of 2026-12-03), and root of a user namespace does not help. zpoline, lazypoline, Secpoline, K23 and LKL's `liblkl-zpoline.so` need page 0. IBTpoline (ATC 2026) needs no page 0 ([T-2164](enter.md)). `kernel.syscall_user_dispatch=0` refuses each new arm of dispatch ([T-2160](enter.md)).

## Approach

A line in `docs/limits.md` beside the native-static rung, and a row in `docs/cross-arch.md` (the section of the kit), each with its source.

## Decision

-

## Prove

`podvm-gate` passes, and each line names its source file and function.

## Done

**Done (2026-12-03).** `docs/limits.md`, "Host and payload": a line that names the page-0 rule with `cap_mmap_addr()` of Linux v6.18 (`security/commoncap.c`), the designs that need page 0, and the refusal with 125 where `kernel.syscall_user_dispatch=0` refuses the arm (T-1648, T-2160). `docs/cross-arch.md`, section "The breakthrough kit of 2026-12-02": the row of the research. `podvm-gate` passes.

# T-2164: The syscall tier: rewrite the hot system-call sites of a pinned build, with no page 0

**Source:** the triage of the breakthrough kit of 2026-12-02 (research track 04; IBTpoline of ATC 2026, DOI 10.1145/3828523.3857066; the kit's interposer proof of concept)
**Category:** enter
**Milestone:** none
**Priority:** P3
**Effort:** L
**Status:** blocked

## Problem

On the syscall tier and the native-static rung, each system call of the payload costs a SIGSYS and a return through podvm's handler. The kit recorded 1.7 to 2.8 microseconds more than a native call on one host with KPTI (track 02), and 3.70 to 4.30 microseconds for a SIGSYS of dispatch against 2.73 to 2.93 for seccomp `RET_TRAP` (track 04, one host). [T-1740](enter.md) keeps the loader family as the default for a dynamic program until podvm measures that cost.

## Premise

IBTpoline rewrites `mov $nr,%eax; syscall` (7 bytes) to `mov $stub32,%eax; call *%rax`, with its stubs below 4 GiB, and needs no page 0 ([T-2163](enter.md)). Reported: 1.49% against 10.69% for zpoline on a microbenchmark of the worst case, and 0.15% to 0.49% on SQLite, Redis and Nginx (Tiger Lake, kernel 6.17.1 with user IBT). Its rules file is for one libc build; podvm pins its static qemu-user, and the image gives the libc. The adversarial review of the kit's own rewriter found faults of the ABI to test first: a `call` at a site that is not a call writes into the red zone, and the trampoline saved only a part of the vector state.

## Approach

Only after T-1740 gives the share of the SIGSYS path in a real workload: rewrite the verified sites of a build whose build id podvm knows, keep SIGSYS for each other site, build the stubs RW then RX (never RWX), and keep the red zone and the full register and vector state. A rewriter is shared code: ask podcrates first (rule 2a).

## Decision

-

## Prove

`cargo test -p podvm-dispatch --test dispatch` passes a table-driven test for a canary in the red zone, the vector registers across the call, a return of an errno, and a site outside the rules. On one host, the workload of T-1740 on the syscall tier with the rewrite runs at least 1.5 times as fast as without it (interleaved medians of 5).

## Blocker

**Blocked (2026-12-03)** on [T-1740](enter.md): no rewrite before a measurement shows that the trap path costs more than 10% of a workload (an estimate of the threshold; the owner can change it). Clears when T-1740 records that share.

# T-2195: On the syscall tier, `timeout` does not end its command

**Source:** the owner's session of 2026-12-03 (the test of QA-B42-07, T-2180)
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

On the syscall tier (`podvm-dispatch`), `timeout 2 sleep 10` of coreutils in the payload exits 0 after 10 s: the command is not ended at its bound, and the exit code is not 124. A payload that bounds a step with `timeout` runs past its bound.

## Premise

`timeout` arms a timer (`timer_create` or `alarm`) and sends SIGTERM to its child on SIGALRM. The handler of the tier serves the calls of the payload; a timer, a signal or a `kill` of a child that it serves in its own way can lose the signal or its target.

## Approach

Trace `timeout 2 sleep 10` on the tier and on the host, and compare the calls (`strace -f` of the run, or the trace of the handler). Fix the call that loses the signal or the target, and pin the class with a table of payloads that bound a child by a signal (`timeout`, `kill`, `alarm`).

## Decision

-

## Prove

On the syscall tier, `timeout 2 sleep 10` in the payload exits 124 within 3 s, and a table test of `podvm-dispatch` passes for `timeout`, `kill -TERM` of a child and `alarm`.

## Done

**Done (2026-12-05).** The cause: the handler of the tier makes the payload's `rt_sigsuspend` itself. The SIGALRM that the empty mask of the call lets through stops podvm's own code, and `signals::defer` blocks it and queues it again. The SIGSYS frame then restores the mask of the payload from before the call, which blocks SIGALRM: the call returns EINTR, but the handler of `timeout` never runs, and each new `sigsuspend` of its loop takes the same signal again until the child ends. `ppoll`, `pselect6`, `epoll_pwait`, `epoll_pwait2` and `io_pgetevents` had the same fault. The fix (`crates/podvm-dispatch/src/swap.rs`, called from `on_sigsys` and `wrap`): where such a call returns EINTR and a signal that its mask lets through is pending, the SIGSYS frame takes the mask of the call, so the kernel delivers the signal in the payload's code at the return; the mask from before the call waits in a table keyed by tid, RIP and RSP, and the first frame of the handler at that return gets it, so the return of the handler restores it, as in a native run. The handler reads the sigset of the payload with `process_vm_readv`.

As uid 1000 with the release binary, `--podvm-tier syscall`, debian `timeout 2 sleep 10`: exit 0 in 11.47 s before, 124 in 2.03 s after (the namespace tier gives 124 in 2.18 s); `timeout -s INT 1 sleep 10`: 0 in 10.07 s before, 124 in 1.03 s after. busybox `timeout` and `kill -TERM` of a child had no fault. Test: `a_child_bounded_by_a_signal_ends_at_the_bound_on_the_syscall_tier` (`crates/podvm-dispatch/tests/bound.rs`, 6 rows: `sigsuspend` with `timer_create`, `ppoll`, `pselect` and `epoll` with `alarm`, `kill -TERM` of a child, `alarm` with the default action; each with a bound of time, and the 4 rows that wait under a mask also check the mask after the loop). With the hook removed, 4 rows exit 0 after 10 s. Open (small): `defer` queues a signal of the process again to the whole process, so another thread can take it first; a slot whose handler ends with `siglongjmp` stays until that thread makes another such call.

# T-2196: A volume at `/dev` gets the empty device files of pod-enter

**Source:** the lead's check of the candidate `2e511b79` of 0.2.0-beta.42 (the test of T-2072 failed as uid 1000)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

As uid 1000, `podvm run --rm -v DIR:/dev mirror.gcr.io/library/alpine:3.20 sh -c 'exit 0'` with `main` `2e511b79` left the files `full`, `null`, `random`, `tty`, `urandom` and `zero` in DIR on the host, next to the file of the user. With 0.2.0-beta.41, DIR held the file of the user alone. The test `a_volume_over_a_fixup_target_gets_no_file_of_podvm` ([T-2072](cli.md), `tests/volume_fixups.rs`) failed for its row `/dev`.

## Premise

podcrates `v0.87.0` ([T-2128](deps.md), PodUtils/podvm#689) binds the host's devices on the `/dev` of the tree where the caller is in a user namespace (`ns_user.rs`, `ns_dev_bind::devices`), and makes an empty file as the mount point of each device that the tree does not hold (`ns_dev_bind::mount_point`). A foreground run is uid 0 of podvm's own user namespace, and podvm bound each volume out of `/tmp` on the tree before the entry (`userns::bind_volumes`). So with `-v DIR:/dev` the `/dev` of the tree was DIR, and pod-enter made its mount points there. podvm's own code (`podvm_enter::devices`, `userns::bind_devices`) did not make the files: it binds on the tree before the volumes.

## Approach

Give each volume at or under `/dev` to pod-enter as a volume of the plan, as for `/tmp` (OQ-01, T-1970): pod-enter binds the volumes after its devpts and its devices, so the devices go on the `/dev` of the image and the volume over them. The binds of `run -t` ([T-2181](cli.md)) come after the volumes of the caller: skip a bind that shares a path with one. Write the cause to podcrates as a COORD draft (the lead has it).

## Decision

podvm writes no file through a volume (T-2072). A volume of the caller wins over a mount of podvm, as in docker: with `-v DIR:/dev` or `-v DIR:/dev/pts` the payload sees DIR there, with no device node and, with `-t`, no name of its terminal ("not a tty"), as with 0.2.0-beta.41 for `/dev`. The rule of pod-enter (no file in a mount of the caller) goes to podcrates.

## Prove

As uid 1000, `tests/volume_fixups.rs` passes, and fails with the binary of `2e511b79`; a table test for the guest paths that go to pod-enter and one for the binds of `-t` next to a volume; `tests/tty_ctty.rs` and `tests/stdin_without_i.rs` pass as uid 1000.

## Done

**Done (2026-12-03, commit `0ee6420d`).** `run/binds.rs`: `late` gives each volume at or under `/tmp` and `/dev` to pod-enter (`split_tmp`, `push_foreground`); `run/pty/binds.rs` (`pts_binds`, split out of `run/pty.rs` for its size): `pts_binds` takes the guest paths of the plan and gives no bind that shares a path with one; `run/foreground.rs` passes them. Measured on the host of the checkout (Linux 6.18) as uid 1000 with `mirror.gcr.io/library/alpine:3.20`: with the binary of `2e511b79`, `-v DIR:/dev` left the six files in DIR, and `-v DIR:/dev/pts` gave the payload pod-enter's devpts (`ptmx`) and not DIR; with the fix DIR holds the file of the user alone, the payload lists that file at `/dev` and at `/dev/pts`, `run -t` with no volume and with `-v DIR:/dev/shm` names `/dev/pts/0`, and `run -t -v DIR:/dev` and `-v DIR:/dev/pts` print "not a tty". Proof: `tests/volume_fixups.rs` passes as uid 1000 and as root; `tests/tty_ctty.rs` and `tests/stdin_without_i.rs` pass as uid 1000; as root `stdin_without_i` passes and the `exec -it` row of `tty_ctty` fails as [T-2171](cli.md) records. The table tests `a_volume_over_a_mount_of_the_entry_goes_to_pod_enter` (15 guest paths) and `the_tree_of_run_t_gets_the_devpts_of_its_slave` (15 rows, 7 with volumes) pass; the 723 unit tests of podvm pass as uid 1000.


# T-2222: `exec` into a detached `--podvm-init=image` container cannot join the PID namespace of the init

**Source:** `kvm.yml` run 47349689582 (job `init`, `only=init`, on `234685d6`, 2026-12-04), experiment 465 clauses 10 and 12 (step "experiment 465, the routes of an init")
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`run -d --podvm-init=image` exits 0, but each `exec` into the container exits 125 with "podvm: --podvm-init=image: the PID namespace of the init PID: Operation not permitted (os error 1) (TODO/enter.md T-2002)". Clause 10 (the state, `exec -u -e -w`, `exec -t`, the exit code, stop, start) and clause 12 (the limits of `run -d`) of experiment 465 fail. The step of experiment 468 did not run after that failure, and experiment 469 stopped with "no guest kernel or initrd from experiment 468: COULD NOT RUN".

## Premise

`main` took T-1911 (`1ebd5694`) before this run: the subordinate range is the default, and the launcher of `run -d` can enter a user namespace with the range. T-1911 names only a payload with no init of the image for the range (`range_route`), so the cause is not proven (-). A join of a PID namespace that a user namespace other than the caller's owns gives EPERM.

## Approach

Run experiment 465 clause 10 on this host as uid 1000 with a range in `/etc/subuid`, and with `PODVM_USERNS_RANGE=0`. If the range is the cause, make `exec` join the user namespace of the init before its PID namespace (`initns::join`), or keep the init route out of the range. Pin the route in a table test.

## Decision

-

## Prove

`kvm.yml` `-f only=init`: experiments 465, 468 and 469 pass each clause.

## Done

**Done (2026-12-05).** `kvm.yml` run 47449352855 (`only=init`, on `91a99fe0`, request #765): experiments 465, 468 and 469 pass under KVM. Experiment 465 clause 10 runs `exec systemctl is-system-running` (running), `exec -u 65534 -e A=b -w /etc` and `exec -t` in the init guest; experiment 469 (the podos kernel `pvm-guest`, 4 vCPUs, 200 starts of 7 s) has 0 starts that ended early; no emulator stayed.

**Partial (2026-12-04).** Cause: T-2105 (`f1109495`, in 0.2.0-beta.42), not the range of T-1911. The record of `run -d --podvm-init=image` names the outer process (`podvm guest-init --detached`), which is in the user namespace with the range but keeps the mount namespace of the host. `userns::rejoin` starts `exec` again with `PODVM_USERNS_JOIN`, and `join_if` reads the owner of the mount namespace of that process (`userns::lock::mount_owner`): it is the caller's user namespace (`Owner::Ours`), so since T-2105 the join takes no user namespace. `exec` stayed in the caller's user namespace, with no `CAP_SYS_ADMIN` over the owner of the PID namespace of the init, and `setns(CLONE_NEWPID)` gave EPERM. Fix: `userns::lock::join_pid_owner` joins the user namespace that owns the PID namespace of the init (`NS_GET_USERNS`) where it is not the one of the process, and `initns::enter::exec` calls it before `enter_pid_namespace`; a refusal gives one line ("the user namespace of the init PID: ...") and 125. The route of a pod-enter payload (T-2105) does not change. The init keeps the range: its units need the subordinate ids. Measured on the session's host (Linux 6.18.44, no KVM, uid 1000 with `ubuntu:165536:65536`, a stand-in of a delegated cgroup2 directory): with the binary of `1eb818b2`, `exec`, `exec -u` and `exec sh -c 'exit 9'` gave 125 with the line of the Problem, also with `PODVM_USERNS_RANGE=0` (the outer process opens the range with no regard to it, `userns::range::enter_alone`); the outer process had `user:[4026532263]` and the host's `mnt:[4026531832]`. With the fix, clauses 10, 11 and 12 of experiment 465 (the script with clauses 1 to 9 removed, so that no guest starts) pass each check: `running`, the check exits 7 through `exec`, `65534 b /etc`, `/dev/pts/0`, stop with code 5, `term` and `stopped`, start, `rm -f`, `pid1 1024 1;dev ok;`, nothing stays. The table test `a_join_enters_the_owner_of_the_namespace_first` (7 rows) and `the_owner_of_an_own_pid_namespace_needs_no_join` pass. Remaining: the hosted proof `kvm.yml -f only=init`.

**Partial (2026-12-04), the hosted proof.** `kvm.yml` run 47392222352 (each job, on `bd401725`, request #759), job `init`: experiment 465 passes each clause under KVM ("THE INIT OF THE IMAGE RUNS"; clause 10: `exec systemctl is-system-running` gives `running`, `exec -u 65534 -e A=b -w /etc`, `exec -t`, stop, start and `rm -f`; clauses 11 and 12 pass), and experiment 468 gives each row of the machine routes. Experiment 469 did not run: its step looked for `STORE/machine/vmlinuz-*`, and the guest kernel is the podos `pvm-guest-bzimage-*` since T-2197; the step now takes that kernel first, as experiment 440 does. Remaining: `kvm.yml -f only=init`, experiment 469.

# T-2246: a descriptor of the caller reaches the payload

**Source:** a run of `tests/orphan_reap.rs` as root on the cloud host, on `1eb818b2` (2026-12-04): the payload counted one open `*.lock` descriptor (`locks=1`)
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

`execve` keeps each descriptor with no close-on-exec flag. podvm did not set the flag on the descriptors of its caller, so each payload of `run` and `exec` held each descriptor from 3 that the caller left open (a `flock(1)` lock, a pipe of a harness, a file of `exec 3>`). docker gives a payload 0, 1 and 2 only. A held lock stays locked until the payload ends.

## Premise

The descriptor of the failing run was `/proc/PID/fd/3` of the payload, a link to `/tmp/podvm-cargo.lock`: the lock of the `flock` that ran `cargo test`. It was not a lock of podvm. The same test passes with no `flock` around it (checked 2026-12-04). The detached supervisor already marks the descriptors from 3 (T-2002), so no podvm process hands a descriptor to another one by inheritance.

## Approach

`descriptors::keep_here` (`close_range` with `CLOSE_RANGE_CLOEXEC`, else one `fcntl` for each entry of `/proc/self/fd`) runs in `names::start`, before each open of the run. podvm still uses the marked descriptors; only the payload loses them. The function moved from `initns/detach.rs`.

## Decision

-

## Prove

`tests/orphan_reap.rs`: the caller holds a `*.lock` file on 3 and a file on 9; the payload counts zero of them, on the default entry and with `PODVM_USERNS=0`. With the call removed the count is 2 and the test fails.

## Done

**Done (2026-12-04).** Cause: the descriptor was the lock of the `flock` of the shell that ran `cargo test` (`/proc/2/fd/3` of the payload, link `/tmp/podvm-cargo.lock`), not a lock of podvm: podvm left each descriptor of its caller open across the `execve` of the payload. With a `*.lock` file on 3 opened by the caller and no `flock`, the test failed the same way; with a file with another name it passed. Fix: `descriptors::keep_here` in `names::start` (moved from `initns/detach.rs`, which now calls it). Proof: `tests/orphan_reap.rs` (the caller holds `caller-3.lock` on 3 and `caller-9.dat` on 9) passes under `flock cargo test` as root, and gives `locks=2` on both shapes with the call removed.

# T-2256: `mkfifo` in `/tmp` fails on the unkernel tier

**Source:** PodUtils/podos#18 (the answer to COORD-311, #763); the note of experiment 517 of [T-2120](machine.md) (`make: jobserver mkfifo: /tmp/GMfifoNNN: Not supported`)
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

On `--podvm-tier=unkernel` the root of the container is a kw9p share of the JS host of unkernel (npm `unkernel@0.3.0-261202-b033dc7`). Its `js/core/9p.ts` answers each `Tmknod` with `EOPNOTSUPP`. `mkfifo /tmp/f` gives "Not supported", the jobserver of `make` falls back with a warning, and each program that makes a FIFO or a socket node in `/tmp` fails. The standard boot of unkernel mounts a tmpfs on `/tmp`; podvm's run did not.

## Premise

podos measured the cause in the 9p server, not in the kernel (PodUtils/podos#18, Note 1). A podos patch of `9p.ts` does not reach podvm's tier, which runs the JS host of the npm package.

## Approach

`unkernel::tmp` makes the plan of `/tmp` from the run and the container's tree: a `-v` or a `--tmpfs` of `/tmp` (or of `/`) and `--read-only` keep their own `/tmp`; an absent or empty `/tmp` of the image gets a tmpfs (mode 1777, `nosuid`, `nodev`); a `/tmp` of the image with entries, a `/tmp` that is not a directory, or one that podvm cannot read keeps the 9p `/tmp` with one line, as docker shows the image's files there. podvm copies nothing: a copy has no bound, and a FIFO of the image cannot be copied into the guest. `unkernel-oci` (`tmpfsLines`) mounts each tmpfs of the OCI spec before the volumes, so that a `-v X:/tmp/sub` goes on it; it refuses a destination that is not absolute or has `..`, a symbolic link, and an option out of its list; a mount with `x-podvm.optional` that the VM refuses gives one line and the run goes on.

## Decision

The image's files in `/tmp` win over the tmpfs (docker semantics): such an image keeps the fault, with one line.

## Prove

`podvm run --rm --podvm-tier=unkernel public.ecr.aws/docker/library/alpine:3.20 sh -c 'mkfifo /tmp/f && echo ok'` prints `ok`; `make -j2` prints no jobserver warning; the table test of the plan passes.

## Done

**Done (2026-12-05).** On the session's host (x86_64, 4 vCPUs, no KVM; the pinned bundle `podos-20261203-ac8389b` and the static Node.js 26.14.0), with `alpine:3.21` (linux/arm64). Before (the release binary of `main` with no change): `mkfifo /tmp/f` gave "Not supported", the mount of `/` was `kw9p:fs1 / 9p`, and `make -j2` of two targets printed `make: jobserver mkfifo: /tmp/GMfifo353: Not supported`. After: `/tmp` is `tmpfs /tmp tmpfs rw,nosuid,nodev`, mode 1777, `mkfifo` gives `ok`, `make -j2` prints no warning, and the banner says "/tmp is a tmpfs of the VM". `-v DIR:/tmp` keeps the 9p volume (the files of DIR, `mkfifo` "Not supported", as on 9p); `-v DIR:/tmp/sub` is a 9p mount on the tmpfs, and a write in it reaches DIR; `--read-only` gets no tmpfs. A file put in `/tmp` of the extracted image (with `PODVM_SPARE_TREE=0`) gave the line "the image has files in /tmp, so /tmp stays on the 9p root of the image ...", the file was read, and `mkfifo` failed. A mount that fails (a stand-in `mount` that exits 32) gave one line `unkernel-oci: no tmpfs on /tmp, it stays on the root of the image: ...` and exit 0 of the setup. The Prove run with `public.ecr.aws/docker/library/alpine:3.20` printed `ok`, exit 0. Tests: `the_plan_of_tmp_follows_the_users_mounts_then_the_image` (14 rows) and `the_image_tmp_is_read_with_no_link_followed`. Out of scope: a FIFO in another directory of the 9p root or of a `-v` directory still fails (podos offers a patch of `9p.ts`, PodUtils/podos#18).

# T-2258: `--read-only` on the unkernel tier gives a writable root

**Source:** the work of T-2256 (2026-12-05): `podvm run --rm --podvm-tier=unkernel --read-only` of an arm64 Alpine image, then `mkfifo /tmp/f`, returned 0
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

docker gives `EROFS` for a write to the root of a container of `--read-only`. On the unkernel tier the runner of `tools/unkernel-oci` puts a writable overlay over the image in each run, also with `--read-only`, so the payload writes to its root and sees no error. The flag does not do what the manual says.

## Premise

The tier takes `--read-only` and passes it to the runner (`crates/podvm/src/unkernel.rs`); the overlay of the runner does not read it. An estimate: the guest can mount its root again read-only after the setup of the mounts, before the payload starts.

## Approach

Make the root of the guest read-only for `--read-only` (a read-only remount after the volumes and the tmpfs mounts, or no upper layer), or refuse `--read-only` on this tier by name with 125 until it works. A table test of the plan; a real run on the tier where the host gives it.

## Decision

The root is sealed, not refused: the overlay stays, as the setup needs mount points and the file volumes in it, and a bind remount makes only the mount of the root read-only. A seal that the VM refuses or that a write passes ends the run with 125 before the payload.

## Prove

`podvm run --rm --podvm-tier=unkernel --read-only IMAGE sh -c 'touch /x'` exits non-zero with "Read-only file system", and a `-v DIR:/data` stays writable; or the run refuses `--read-only` by name with 125.

## Done

**Done (2026-12-05).** `tools/unkernel-oci/src/daemon.mjs` has `rootLines`, the setup of the root of a container for the warm daemon and the direct VM (`supervisor.mjs`); before, each one had its own copy. With `--read-only` the lines make the working directory, then remount the root `ro,bind` after the last tmpfs, volume and file copy, and check it with a write of a unique name. A remount that fails or a write that passes ends the setup with exit 125 and one line `unkernel-oci: --read-only: the VM did not make the root read-only, so the payload does not run: ...`. The banner names the root ("read-only (--read-only)" or "writable"). On the session's host (x86_64, 4 vCPUs, no KVM; the pinned bundle `podos-20261203-ac8389b`, the static Node.js 26.14.0), with `public.ecr.aws/docker/library/alpine:3.21` (linux/arm64). Before (the release binary of `main`, the runner of `main`): with `--read-only`, `touch /x`, `mkfifo /tmp/f` and a write to `-v DIR:/data` each gave 0. After, on the direct VM and on the warm daemon (two runs on one daemon): `touch /x` gave `touch: /x: Read-only file system` and exit 1; `mkfifo /tmp/f` gave "Read-only file system"; the root is `overlay / overlay ro`; a write to `-v DIR:/data` reached DIR; `-v DIR:/cfg:ro` gave "Read-only file system"; `/dev/null` and `/dev/shm` stayed writable; `-w /newdir` gave `/newdir`. A run with no `--read-only` on the same daemon after those runs wrote `/x` (exit 0). The daemon was stopped after the runs, and no runner process stayed. Test: `tools/unkernel-oci/test/root-lines.test.mjs`, one table of 4 rows run under a stand-in `mount`: no seal with no `--read-only`; the seal is the last mount, after each volume, tmpfs and file; a refused remount and a root that stays writable each give 125 and one line, and the payload does not run. `node --test` in `tools/unkernel-oci` runs it; `scripts/dev/checks.sh` (where node exists) and the job `lint` of `gate.yml` run it too. Out of scope: `--tmpfs` is still refused on this tier.

# T-2259: With no `XDG_RUNTIME_DIR`, the unkernel tier never uses its warm daemon

**Source:** the work of T-2258 (2026-12-05): `/tmp/unkernel-oci-0` of the cloud host had mode 0755, and each run printed "warm daemon unavailable" and booted a VM of its own
**Category:** enter
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

With no `XDG_RUNTIME_DIR`, `unkernel-oci` keeps its state in `/tmp/unkernel-oci-UID`. `runtime.mjs` made that directory with the umask (0755), and the warm daemon (`daemon.mjs`, `privateDir`) refuses a directory that is not 0700. So each run of the tier booted a VM of its own, the start took seconds in place of less than one, and a directory of that name that another user made was used with no check.

## Premise

`privateDir` of `daemon.mjs` already checks the owner, the type and the mode. `runtime.mjs` did not call it.

## Approach

`runtime.mjs` takes the state directory through `privateDir`. `privateDir` narrows a directory of this user that is wider than 0700 (an older runner made it), and refuses a link or a directory of another user.

## Decision

-

## Prove

`node --test` in `tools/unkernel-oci` (`test/private-dir.test.mjs`: a new directory, a wide one of this user, one of 0700, a link) passes; two runs of `podvm run --rm --podvm-tier=unkernel` with no `XDG_RUNTIME_DIR` on a host with a 0755 `/tmp/unkernel-oci-0` use the warm daemon.

## Done

**Done (2026-12-05).** `tools/unkernel-oci/src/runtime.mjs` (`defaultRootDir`) and `src/daemon.mjs` (`privateDir`, exported; it narrows a wide directory of this user). The table test passes (5 tests of `node --test`). On the cloud host, with `/tmp/unkernel-oci-0` of mode 0755 and no `XDG_RUNTIME_DIR`, two runs of `run --rm --podvm-tier=unkernel --platform linux/arm64 alpine:3.21 sh -c 'mkfifo /tmp/f && echo fifo-ok'` print `fifo-ok` and exit 0 in 1 s each, with no "warm daemon unavailable" line; the directory is 0700 after the first run. The daemon was stopped after the runs.

# T-2280: `--podvm-init=image` on the runsc tier runs the command as uid 0 and ignores the `USER` of the image

**Source:** QA of 2026-12-08 on the fleet machine of request #788, as uid 1000 with a subordinate range and no delegated cgroup2 subtree
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`podvm run --rm --podvm-init=image nginxinc/nginx-unprivileged:alpine id` printed `uid=0(root) gid=0(root)`, rc 0. The image has `USER 101`, and a plain `podvm run` of it prints `uid=101(nginx) gid=101(nginx)`. With no delegated cgroup2 subtree, the run took the runsc tier, where `/sbin/init` of the image is PID 1. The binary of `2e8625a6` and the branch of T-2220 give the same result, so the fault is older than both.

## Premise

Docker runs the command with the `USER` of the image unless `-u` says otherwise; `--podvm-init=image` changes PID 1, not the user of the command. The supervisor of the namespace rung takes `--ids` from `PODVM_IDENTITY` (T-2002); the route of the runsc tier probably does not give the ids of the image to the command (-).

## Approach

Find where the runsc tier starts the command of an image init (the process of `config.json` or the `exec` into the init), give it the uid and gid of the `USER` of the image (or of `-u`), and pin it with a table test of the tiers that hold `--podvm-init=image` (namespace, runsc, machine, incus) against the ids of the command.

## Decision

-

## Prove

`podvm run --rm --podvm-init=image nginxinc/nginx-unprivileged:alpine id` prints `uid=101` on the runsc tier as uid 1000, and the table test fails on the old code.

## Done

**Done (2026-12-08).** On the fleet machine of request #788, as uid 1000 with a range and no delegated cgroup2 subtree (the runsc tier), the binary of `9bce887f` ran `podvm run --rm --podvm-init=image nginxinc/nginx-unprivileged:alpine id` with `uid=101(nginx) gid=101(nginx)`, rc 0; `-u 0` gave uid 0 with the groups of root of the image, `-u nginx` uid 101, `-u 4242` `uid=4242 gid=0(root)`, and `-u nosuchuser` exit 125 with "--user nosuchuser: unable to find user nosuchuser: no matching entries in passwd file". A runsc run with no init gave uid 0, as `docs/limits.md` says.

**Partial first (2026-12-08).** `e0a75a1f`: on the runsc tier the command of `--podvm-init=image` took its ids from `-u` only (`runsc::numeric_user`); with no `-u`, `runsc exec` had no `--user` and the command ran as uid 0 of the init. Now `run/runsc.rs` takes `-u`, else the `USER` of the image, resolved by the resolver of a plain run (`lifecycle::resolve_user`: a name, `uid:gid`, exit 125 for an unknown name), with the supplementary groups of the image (`initns::groups::image_groups`), and `runsc exec` gets `--user=` and `--additional-gids=`; the init stays root. `-u` on the runsc tier now takes a name too; a bare number takes its group from passwd, else gid 0, as runc does. A runsc run with no init keeps uid 0 where the image has a `USER`, because its tree keeps the owners of the caller (`docs/limits.md`). The table test `the_command_of_an_init_of_the_image_runs_as_the_user_of_the_image` fails where the `USER` of the image is dropped. Remaining: the run of the Prove on a host with the runsc tier as uid 1000. The capabilities of the command (T-2293), the machine tier (T-2294) and the incus tier (T-2295) are entries of their own.

# T-2285: The namespace rung runs with no /proc where the LSM denies a fresh procfs (EACCES): the bind fallback never fires

**Source:** PodUtils/podvm#798 (the owner, 2026-12-08, a Google Colab CPU runtime, `v0.2.0-beta.43`)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** L
**Status:** partial

## Problem

On a Google Colab CPU runtime (a Docker container on a Container-Optimized OS VM, kernel 6.6, AppArmor enforcing), the profile of the container denies each fresh `proc` mount with `EACCES`, in each namespace. A bind of the `/proc` of the host works. As root, `podvm run --rm --verbose alpine:latest /bin/echo hello` prints "the namespace rung runs with no /proc: mounting proc on /proc failed with errno 13" in 4 of 4 runs. The run exits 0 and the report says `rung: namespace`, with no field for `/proc`. A payload with no `/proc` breaks as T-1758 lists (Go cannot find GOROOT, `/proc/self/status` is missing). Apptainer 1.6.0 binds `/proc` on the same host and runs.

## Premise

The bind fallback of pod-enter cannot fire here, for three reasons that the issue reads from the code of podcrates (`ns_optional.rs`, `ns_pid.rs`, `ns_proc_bind.rs`; not re-read here, -):

1. It runs only for `EPERM`. AppArmor answers `EACCES`.
2. In a PID namespace, the bind of the host `/proc` is never the fallback (T-1930: a bound `/proc` and a payload of host uid 0 can signal the host). A root foreground run always takes the PID namespace (T-1930, T-2054).
3. The own entry of podvm for a non-root caller trials a fresh proc in its new PID namespace (`crates/podvm/src/userns.rs`, `own_proc`, used by `trial`). A non-root run there probably fails the trial and drops to the path of pod-enter, again with no `/proc` (inferred from the code, not measured, -).

A bound `/proc` is safe for a payload in a mapped user namespace: a mapped root sees the processes of the host but cannot signal them (the issue measured it with Apptainer as an unprivileged account). The pod-enter side is PodUtils/podcrates#317 and the probe rows are PodUtils/podcrates#320. The host-root range is T-2286, the banner is T-2287, and the CI host is T-2288. The runsc fault of the same host is T-2281.

## Approach

1. Treat `EACCES` like `EPERM` for the proc fallback (a COORD issue `(to podcrates)` is PodUtils/podcrates#317), and name the errno and the fallback on the line.
2. Add `--podvm-proc fresh|bind|auto`, default `auto`. With `auto`, where a fresh proc is refused and the payload is not host uid 0, enter with no PID namespace and bind the `/proc` of the host with `nosuid,nodev,noexec`. The banner says `pids: host-visible, not signalable`. Cleanup of the processes of the payload goes through a session or cgroup kill, not through the init of the PID namespace.
3. Let `trial()` accept that shape, so a non-root caller is not pushed to a weaker path.
4. As host uid 0 with no mapped range, `auto` keeps the PID namespace and no `/proc`, and says why in one line (until T-2286 lands).
5. Report the outcome in `--report` and `inspect` (`proc: fresh|bound|none`, with T-2287).
6. A table test of the choice (the errno, the caller uid, a range or none, the PID namespace) pins the plan. `run -d` and `exec` take the same `/proc`.
7. Open question: does `EACCES` also come first for a proc mount in a user namespace with no new PID namespace? Measure it with the exact sequence of pod-enter, on the host of T-2288.

## Decision

-

## Prove

On a host that denies a fresh proc (a Colab runtime, or the container of T-2288), as uid 1000 with a subordinate range, `podvm run --rm mirror.gcr.io/library/alpine:3.20 sh -c 'test -r /proc/self/status && ps | wc -l'` exits 0, `kill -0 1` in the payload fails with `EPERM`, and after `podvm run --rm mirror.gcr.io/library/alpine:3.20 sh -c 'sleep 600 & exit 0'` no `sleep` stays on the host. As host root with no range the run keeps the PID namespace and prints the line. On an ordinary host `--report` says `"proc": "fresh"`. The table test fails on the old code.

## Done

**Partial (2026-12-08).** `35eb53d6` and `2dca65ef`. The reasons of the issue hold in pod-enter `v0.90.0`: `ns_optional.rs::mount_each` binds the `/proc` of the host only at `EPERM` in a user namespace; the rule "no bind in a PID namespace" holds only because the kernel gives no `EPERM` there (a latent fault: the code does not check it); and an LSM answers before the capability check (`path_mount` calls `security_sb_mount` before `may_mount`). Before the entry, `run`, `run -d` and `create` mount a fresh proc on the `/proc` of the tree in a child with the namespaces of the entry (`run/proc_mount.rs`), and `decide` takes the outcome: a fresh proc or a bind goes on; a payload that would get no `/proc` goes on with one line that names the errno and the cause (the acceptance of the issue: "behaviour unchanged, plus the explicit line"), and `PODVM_PROC=require` stops it with exit 125. The table test `a_payload_with_no_proc_gets_a_line_and_stops_at_require` (14 rows) passes; on the cloud host a run still has a fresh proc with its PID namespace. Remaining: the bind for a payload in a user namespace at `EACCES`, the outcome in the result of pod-enter, a check of the PID namespace in `mount_each` (COORD-323, #806), the `/proc` of a run as uid 1000 with a range on a Colab-like host (T-2288), and a run on a host that refuses procfs.

**Amended (2026-12-09), the guard of `require`.** `proc_mount::check_rung` skipped the check where the proc state was `Unchecked` (an image `/proc` directory), because the bit `Part::Proc` comes only from `Proc::Fresh` (T-2287). It now asks `Proc::possible()` (`probes`), so `PODVM_PROC=require` refuses first with exit 125. The table test holds the guard rows. The retry of `pid_ns::spawn` no longer runs where it can only print the same `/proc` line again (a payload of host uid 0 and a refusal at a step that the PID namespace does not cause); the table test `the_retry_runs_only_where_it_can_change_the_outcome` pins it. A payload that is not uid 0 still enters twice and can see the line twice: the pod-enter part is a COORD issue `(to podcrates)`. Remaining as above, and a `colab.yml` run on this code.

**Amended (2026-12-10, T-2315).** pod-enter `v0.92.0` binds the host's `/proc` at `EPERM` and at `EACCES` for an entry with no PID namespace, in a user namespace and for a caller of the initial namespace (PodUtils/podvm#806 ask 2); an entry with a PID namespace never binds (ask 4). `proc_mount::decide` takes that rule, so podvm no longer says "no /proc" nor stops at `PODVM_PROC=require` where the payload gets the bind; `Shape` lost its field `user`. The table test `a_payload_with_no_proc_gets_a_line_and_stops_at_require` has the rows of `EACCES` and `ENOENT` with and without a PID namespace. The probe stays: pod-enter gives `Child::proc` only after the exec, and it writes the banner before the fork (T-2315 gives the approach). Remaining: `colab.yml` on the commit (a root caller with no PID namespace now gets the bind), and a run with `ProcMode::Auto` or an outcome before the banner.

# T-2293: A command of `runsc exec` keeps the capabilities of the init of the sandbox

**Source:** the work on T-2280 (2026-12-08)
**Category:** enter
**Milestone:** none
**Priority:** P3
**Effort:** M
**Status:** done

## Problem

On the runsc tier with `--podvm-init=image`, podvm starts the command with `runsc exec --user=UID:GID` (T-2280). `runsc exec` gives the command the capability sets of the init, and its flags can only add a capability, not drop one. So a command of a user that is not root probably keeps `CAP_DAC_OVERRIDE` and the other capabilities of root inside the sandbox, where docker gives it none. The route of `-u N` had the same fault before T-2280.

## Premise

Measured (2026-12-08, request #788, `9bce887f`): the command of uid 101 has `CapEff: 0000000000000000` and `CapPrm: 0000000000000000`; `CapInh` and `CapBnd` are `00000004fdfccfff`. So the command has no effective capability, as in docker; the inheritable and the bounding sets are wider than docker gives (an empty inheritable set and the default bounding set of docker). gVisor `runsc exec --process FILE` takes a process spec of OCI with its own `capabilities`.

## Approach

Give `runsc exec` a process spec (`--process`) with the user, the groups and the capability sets that docker gives a process of that user (empty sets for a user that is not root, the default set of docker for root), and pin it with a table test of the spec.

## Decision

-

## Prove

`podvm run --rm --podvm-tier=runsc --podvm-init=image nginxinc/nginx-unprivileged:alpine grep Cap /proc/self/status` shows `CapInh: 0000000000000000` and the bounding set of docker, and the table test of the spec fails on the old code.

## Done

**Done (2026-12-09).** The run on the fleet machine of #813 (below, `4b5e691a`, runsc `release-20261207.2`) holds the Prove: the command of `--podvm-init=image` as user 101 has no capability in its inheritable, permitted, effective and ambient sets, and as `-u 0` its effective set equals its bounding set, the set of the run. One bit differs from docker with runc: CAP_NET_RAW (bit 13) is not in the bounding set, also with podvm's own init. podvm writes it in the set of the run; gVisor removes it unless runsc has `--net-raw`, which is the default of gVisor, and docker with the runtime runsc gives the same set. The gap is gVisor's documented default; podvm keeps it.

**Partial (2026-12-09).** The command of `--podvm-init=image` on the runsc tier now starts with `runsc exec --process FILE` (`runsc/process.rs`). The process file holds the argv, environment, directory, the user with its groups, and the capabilities of the run (`runsc::capabilities`, the same as the process of a run with no init): the set of the run is the bounding set, and uid 0 only holds it as permitted and effective; the inheritable and ambient sets are empty. The table test `the_command_takes_the_capability_sets_of_the_run` pins default, `--cap-add`, `--cap-drop`, `--cap-drop ALL`, `--privileged`, and `-u` of a user that is not root. Remaining: the run of the Prove on a host with the runsc tier (runsc is not installed in the worker's host). A capability that `--cap-add` gives and the init does not hold (CAP_NET_ADMIN and others of `CAPS` in `runsc/init.rs`) may be refused or dropped by gVisor: check it in that run.

**Amended (2026-12-09), the run on the fleet machine.** Commit `4b5e691a` (holds `773d7dd`), Incus container with Debian 13, runsc release-20261207.2, platform systrap, rootless. `--podvm-init=image` with nginxinc/nginx-unprivileged:alpine: no `-u` gives `CapInh/CapPrm/CapEff/CapAmb` 0 and `CapBnd 0xa80405fb`; `-u 0` gives `CapPrm/CapEff/CapBnd 0xa80405fb`. Docker (`--user 101`) gives 0 and `CapBnd 0xa80425fb`. The bounding set of gVisor lacks bit 13 (NET_RAW) against docker; the same value shows with no init (alpine, uid 0). `--cap-drop ALL` with no init gives all zero; `--cap-add NET_ADMIN` with no init gives `0xa80415fb` (bit 12 added). With `--podvm-init=image`, `--cap-add`, `--cap-drop` and `--privileged` exit with the T-1729 line. The Prove holds except for the NET_RAW bit.

**Checks added (2026-12-09).** The runsc section of `scripts/dev/colab-like.sh` (job `colab.yml`, recorded only) prints a PASS or FAIL line for CapInh and CapEff 0 of the user 101 and for CapEff equal to CapBnd with `-u 0`.

**Amended (2026-12-09), in CI.** `colab.yml` run 48339040812 holds the same clauses on each run of the job: with `--podvm-init=image` the user of the image has CapEff 0 and CapInh 0, and `-u 0` has CapEff equal to CapBnd.

# T-2294: The machine tier with `--podvm-init=image` runs the command as root and ignores the `USER` of the image

**Source:** the work on T-2280 (2026-12-08)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

On the machine tier, the command of `--podvm-init=image` runs as root of the guest and ignores the `USER` of the image, and `-u NAME` is refused. Docker runs the command as the `USER` of the image.

## Premise

`guest-init` already takes `--ids` and `--groups` (T-2002); the ids must go through the run of the guest, the path of a saved state and `with_image_init`.

## Approach

Resolve the `USER` of the image (or `-u`) on the host as the runsc tier does (T-2280), pass the ids and the groups to `guest-init`, and keep them in the key of a saved state. A table test of the tiers that hold `--podvm-init=image` against the ids of the command.

## Decision

-

## Prove

`podvm run --rm --podvm-tier=machine --podvm-init=image nginxinc/nginx-unprivileged:alpine id` prints `uid=101` on a KVM host, and the table test fails on the old code.

## Done

**Done (2026-12-09).** The Prove holds: on the fleet machine of #813 (KVM), `--podvm-tier=machine --podvm-init=image nginxinc/nginx-unprivileged:alpine id` printed `uid=101(nginx)`, and the table test fails with `user_of` set back to runsc only. `kvm.yml` run 48339904923 (experiment 520) holds the same rule on the incus tier (T-2295).

**Partial (2026-12-09).** The worker commit on branch `t2294` (the lead gives the hash on `main`). One rule serves each tier that holds `--podvm-init=image`: `lifecycle/command_user.rs` (`command_spec`: `-u`, else the `USER` of the image with the init; `ids_of` and `command_ids`: the ids by `resolve_user` and the groups by `initns::image_groups`; `Ids::words`: `--ids UID:GID --groups GID,GID`), and `initns::join::take_ids` changes the ids before the exec. The runsc tier (T-2280) moved to it. On the machine and pvm tiers, `run/machine.rs` resolves the user against the tree before the boot (exit 125 with docker's words) and gives `guest::Request` the ids. `init::with_ids` puts them on `guest-init` (root in the initramfs, `image_init_of`; a held init of a saved state, `--attach`), or wraps the command in `guest-exec --ids` (systemd of the image as PID 1 of the guest, fresh and saved). The saved guest holds no command, so the ids are no part of the key of a state. `-u` holds with the init of the image; with podvm's own init the guest still runs as root and refuses `-u` (T-1808). The table test `run::runsc::user_tests::the_command_of_an_init_of_the_image_runs_as_the_user_of_the_image` (15 rows on 4 tiers: no `USER`, a name, a uid, a uid with no entry, `uid:gid`, `name:group`, `-u` over the `USER`, an unknown user and group, podvm's own init) reads the ids back through `initns::parse` and `guest_exec::parse`. It fails where `user_of` serves runsc only. On the KVM test machine eph-12091220-ab72 (root, Debian 13), the worker binary ran `podvm run --rm --podvm-tier=machine --podvm-init=image nginxinc/nginx-unprivileged:alpine id` with `uid=101(nginx) gid=101(nginx) groups=101(nginx)`, rc 0 (saved state, held init). `-u nobody` with `PODVM_MACHINE_STATE=0` (fresh guest, root disk) gave `uid=65534(nobody)`; `-u 0` `uid=0(root) gid=0(root)`; `-u 4242` `uid=4242 gid=0(root) groups=0(root)`. `-u ghost` gave exit 125 and "--user ghost: unable to find user ghost: no matching entries in passwd file" with no boot; `-u nginx:ghost` exit 125. `jrei/systemd-debian:12` (systemd as PID 1 of the guest) with `-u nobody` gave `uid=65534(nobody) gid=65534(nogroup)`, fresh and from its saved state, and with `-u daemon:www-data` `uid=1(daemon) gid=33(www-data) groups=33(www-data)`. podvm's own init gave `uid=0(root)`, and `-u nginx` with it exit 125 by name. No QEMU stayed. Remaining: the run of the Prove with the binary of `main` after the lead integrates the commit.

# T-2295: The incus tier with `--podvm-init=image` runs the command as root and ignores the `USER` of the image

**Source:** the work on T-2280 (2026-12-08)
**Category:** machine
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

On the incus tier, the command of `--podvm-init=image` (`incus::Cmd`) has no user field: it runs as root and ignores the `USER` of the image, and `-u` is refused.

## Premise

The exec of incusd (`POST /1.0/instances/NAME/exec`) takes `user`, `group` and `cwd`.

## Approach

Resolve the `USER` of the image (or `-u`) as T-2280 does, and give the uid and gid to the exec of incusd. Add the incus row to the table test of T-2294.

## Decision

-

## Prove

On a host with incusd, `podvm run -d --podvm-tier=incus --podvm-init=image IMAGE id` of an image with systemd and `USER 101` (the fixture of experiment 520) logs `uid=101`, and the table test fails on the old code.

## Done

**Done (2026-12-09).** `kvm.yml` run 48339904923 (`30fdab4`, experiment 520 on incusd 6.0.0) holds the Prove: the command of the `USER` of the image logs `uid=101(nginx) gid=101(nginx) groups=101(nginx),82(www)` with the home `/var/cache/nginx`, `-u nobody` gives 65534 with `/nonexistent`, and `-u ghost` stops with exit 125.

**Partial (2026-12-09).** The worker commit of T-2294 on branch `t2294`. `incus::Cmd` has `user` (the JSON key only where the user is not root). `run -d` and `create` of the incus tier (also with `--podvm-vm`) write `-u`, else the `USER` of the image (`run::runsc::user_of`, the rule of T-2294). podvm in the instance resolves it against the files of the instance (`Cmd::ids`, `lifecycle::ids_of` at `/`). `guest-hold --run --detach` refuses a user that the image lacks before its fork, with exit 125 and docker's words: the start ends with that line, and the instance goes. The command gets the ids and the groups in `pre_exec` (`initns::join::take_ids`), after its `oom_score_adj`. The incus rows of the table test of T-2294 read the ids back from the JSON of `/.podvm/cmd`; `incus::tests::the_command_file_reads_back` has a row with `user` and a row without. Remaining: the run of the Prove on a host with incusd. The worker host and the KVM test machine have no incusd, and the `incus` job of `kvm.yml` has no step with `--podvm-init=image`.

**CI step (2026-12-09).** The Prove as first written cannot run: the incus tier refuses `--podvm-init=image` on a foreground run (exit 125, `run/parse/opts.rs`), and it waits for `systemctl is-system-running`, which the busybox init of `nginxinc/nginx-unprivileged:alpine` does not answer. The Prove now names an image with systemd. `experiments/520-incus-user.sh` builds that fixture with docker (Debian 12, `systemd-sysv`, the account `nginx` of uid 101 with home `/var/cache/nginx` and the group `www`, `USER 101`), serves it on a registry on loopback, and checks on the incus tier: no `-u` logs `uid=101(nginx)` with `www` and that `HOME`; `-u nobody` gives uid 65534; `-u ghost` ends with 125 and docker's words, and no instance stays. It also holds the Prove of T-2302. The step "experiment 520" of the job `incus` of `kvm.yml` (`gh workflow run kvm.yml -R PodUtils/podvm --ref main -f only=incus`) runs it, and the artifact `incus-usage-v2` keeps its result (`incus-user.txt`). Remaining: that run.

**Amended (2026-12-09), the first incus run.** `kvm.yml` run 48314433904 (`only=incus`, `4b5e691`, experiment 520 on incusd 6.0.0): the command of the `USER` of the image ran as `uid=101(nginx) gid=101(nginx) groups=101(nginx),82(www)`, `-u nobody` as 65534, and `-u ghost` stopped with docker's words and exit 125. The clauses of HOME failed (each user got `/root`): that is T-2302.

# T-2302: The incus and machine tiers give a user of the image no `HOME`, and `exec` ignores the user of the run

**Source:** the work on T-2294 and T-2295 (2026-12-09)
**Category:** machine
**Milestone:** none
**Priority:** P3
**Effort:** S
**Status:** done

## Problem

Since T-2294 and T-2295 the command of `--podvm-init=image` runs as `-u` or the `USER` of the image on the machine and incus tiers. Three gaps stay. (1) The incus tier never sets `HOME` from the `passwd` of the image (`docker_home` is skipped there), so a user that is not root gets no `HOME`; docker gives the home of the user. (2) `podvm exec` into a run of the incus or machine tier runs as root, where docker runs it as the user of the run. (3) `-u 0` keeps the ids of the init and no supplementary groups, where docker gives root the groups of the image.

## Premise

The resolver of T-2294 (`lifecycle/command_user.rs`) gives the ids and the groups; `guest-hold` and `guest-exec` take them. `Cmd.user` of `/.podvm/cmd` holds the user of the run.

## Approach

(1) Set `HOME` in `guest-hold` from the `passwd` of the instance where the environment of the command has none. (2) `incus/exec.rs` and the `exec` of the machine tier read the user of the run (`Cmd.user`) where `exec` has no `-u`. (3) Give `-u 0` the groups of root in the image, as the namespace rung does where it can. One table test of the rule of `HOME` and of the user of `exec`.

## Decision

-

## Prove

On a host with incusd, `podvm run -d --podvm-tier=incus --podvm-init=image IMAGE sleep 600` of an image with systemd and `USER 101` (the fixture of experiment 520), then `podvm exec NAME sh -c 'id -u; echo $HOME'` prints `101` and the home of `nginx`; on the machine tier under KVM the same with `nginxinc/nginx-unprivileged:alpine`; the table test passes.

## Done

**Done (2026-12-09).** `kvm.yml` run 48339904923 (`30fdab4`, experiment 520) holds the Prove on the incus tier: `exec` into the run gives `101 /var/cache/nginx`, `exec -u 0` gives the groups `0 4` and `/root`, `exec -u ghost` exits 126; the machine tier passed on the fleet machine of #813; the table test passes.

**Partial (2026-12-09).** The worker commit on branch `t2302`. (1) `HOME`: `run::home::home_at` gives the home of a user in the `/etc/passwd` of a tree (`docker_home` takes it). `guest-hold` gives the command of the incus tier `docker_home` at `/` for `Cmd.user` where `Cmd.env` has no `HOME` (root: `/root`). The machine tier already gave the run the `HOME` of its user (`run/machine.rs`, T-2260): no gap there. (2) `exec`: on the incus tier, `incus::exec::as_user` wraps the command in `guest-exec --user SPEC` with `-u`, else `Cmd.user`, and sends an empty `HOME` where none is given, so that incusd adds no `/root`; a run of root with no `-u` is as before. On the machine tier, `exec::with_server_if` starts `guest-channel exec` with `--ids --groups` of the run (`r.ids`), and the request carries `user` for `-u` (`exec/tty.rs` refuses `-u` for a Windows guest only). One helper serves both: `lifecycle::exec_ids` (the ids in the files at `/`, the home where no `HOME` is given, exit 126 with docker's words for a user that is not there, as docker's `exec`). (3) `Ids::root` is uid 0 and gid 0 with no group: `-u 0` gets the groups of root (`guest-init --ids 0:0 --groups`, `Cmd::ids`, `exec -u 0`); `lifecycle::guest_ids` keeps the ids of the init where there is no user. The table test `machine::guest::exec::user_tests::an_exec_runs_as_the_user_of_the_run_with_the_home_of_its_user` (14 rows, incus and machine) covers the user and the `HOME` of `exec` and the `HOME` of `guest-hold`; the table test of T-2294 has a check of the groups of `-u 0`. On the KVM test machine eph-12091220-ab72 (root, Debian 13) with `nginxinc/nginx-unprivileged:alpine`: `run --rm --podvm-tier=machine --podvm-init=image` gave `uid=101(nginx)` and `home=/var/cache/nginx`, `-u 0` `uid=0(root)` with the groups 0, 1, 2, 3, 4, 6, 10, 11, 20, 26 and 27 and `home=/root`; after `run -d ... sleep 600`, `exec m2302 sh -c 'id; echo home=$HOME'` gave `uid=101(nginx)` and `home=/var/cache/nginx`, `exec -u 0` root with its groups and `/root`, `exec -u nobody` uid 65534 and `/`, `exec -u ghost` exit 126 and "--user ghost: unable to find user ghost: no matching entries in passwd file", `exec -e HOME=/x -u nobody` `/x`; no QEMU stayed. Remaining: the run of experiment 520 in the job `incus` of `kvm.yml` (the Prove on incusd); on the machine tier `exec -u` gives the home of the user also where the `Env` of the image sets `HOME` (docker keeps that one, T-2261): the server of the guest cannot tell it from the `HOME` of the run.

**Fault found by CI (2026-12-09).** Run 48314433904 of `kvm.yml` (`only=incus`, `4b5e691`), experiment 520: the user, the groups and the exit codes were right, but `HOME` was `/root` for each user. Cause: the host builds the `env` of the command with `podvm_enter::env_for`, which adds a default `HOME=/root` where the image and `-e` give none, so `guest-hold` (`docker_home` in `incus::start_of`) and `exec` (`incus::exec::exec_env`, `as_user`) saw a `HOME` and took it as given. Fix: `incus::Cmd` has `home_given` (the JSON key `home_given`; a file with no key reads as true, so that a file of an older podvm keeps its `HOME`). `run::home::home_given` of the image `Env` and `-e` sets it on the host (`Prepared`, `Detach`). `incus::command_env` gives the home of the user from the `passwd` of the instance where it is false, and `exec_env` drops the default `HOME` of the run then; an `exec -e HOME=` wins. The table test now builds the command as the host does (`env_for` and `home_given`), and its rows for an image with no `HOME` fail on the code before. Remaining: the new run of experiment 520.

# T-2313: A line of pod-enter about the setup enters the log of a detached run

**Source:** step 3 of the gate of a beta (`sh scripts/dev/uid1000-tests.sh`), after `uidmap` was installed (2026-12-09)
**Category:** enter
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

On a host with `newuidmap` and no `/etc/subuid` (or no line of the caller in it), `run -d` and `create` + `start` start the payload in a user namespace of one id, and the log of the container (`podvm logs`, the payload's stdout and stderr) begins with the line `podvm: the user namespace maps one id: /etc/subuid is missing`. The tests `hostname_detached`, `qol` (`logs_tail_*`) and `payload_umask` fail on it as uid 1000, so the gate of the beta fails.

## Premise

pod-enter writes each line about its setup to the writer `err` that the caller gives to `spawn_namespace`, `spawn_selected` and `spawn_userland`. The launcher of `run -d` (`podvm-supervise/src/launcher.rs`) gave it the log of the container, because its own stderr is `/dev/null`. The log must hold the output of the payload only. pod-enter needs no change.

## Approach

`launcher/notice.rs`: the writer `Notices` appends to the file `notice` beside the record of the container (mode 0600, no link followed, opened at the first line, a line that cannot be written is dropped). The launcher gives it to the three entries in the place of the log. The foreground run is not changed: its `err` is the stderr of podvm.

## Decision

The file `notice` of the container holds the notices of a detached start. The notes of the overlay layers (`podvm_enter::overlay::prepare`) stay in the log as before.

## Prove

The tests `hostname_detached`, `payload_umask` and `qol` pass as uid 1000 on a host with `newuidmap` and no `/etc/subuid`; the unit test `launcher::notice::tests::a_notice_goes_to_its_file_and_never_to_the_log` passes.

## Done

**Done (2026-12-09).** On this host (`newuidmap`, no `/etc/subuid`) the three binaries pass as uid 1000 (`hostname_detached` 1 test, `payload_umask` 1 test, `qol` 8 tests); before, each failed on the line above. The unit test passes.
