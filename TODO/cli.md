Area: cli.

Record semantics: [task rules](RULES.md#5-entry-closure).


`crates/podvm`. `TOOL.md` section 6.8 and section 6.9.

[INDEX.md](INDEX.md) is the list and the counts. [PROGRESS.md](PROGRESS.md) is the work order.
[RULES.md](RULES.md) is how an entry closes. [reference-map.md](reference-map.md) is the corpus.

⛔ **An agent that knows docker must need zero new knowledge.** That is the
product requirement the whole specification exists for. Same verbs, same flags,
same exit codes; where a flag cannot be honoured it is accepted and reported in
the banner, and where a flag **requests isolation** it fails loudly with a
named reason.

# T-0801: The verb and flag parity table

**Source:** `TOOL.md` section 6.8
**Category:** cli
**Milestone:** none
**Priority:** P0
**Effort:** L
**Status:** done

## Problem

A tool that needs its user to learn its differences has not
replaced anything. Thousands of agents reach for `docker` because
it is the only container language they know.

## Premise

Read. `TOOL.md` section 6.8 is the table, in full, with a status per verb
and per flag. Four statuses: **Native** (real semantics),
**Degraded** (works, documented difference, stated in the banner),
**Stub** (accepted, no-op, listed in the banner), **None** (fails
with a named reason).

## Approach

Implement the table as data, not as a match arm per flag, so that
`podvm system info` can print it and a test can assert every row
is reachable. A flag with no row is a bug in the table, and the
parser says so rather than ignoring it.
⭐ The posture to copy is `dockless`'s, at
`references/ylang-ylang__dockless/tree/dockless/run.py:129-160`.
`guard_run` refuses `run --name` up front because the engine
beneath it cannot honour it, and warns hard when `--rm` names an
existing container, citing the incident that produced the guard.
⛔ dockless has **no licence statement of any kind**
([reference-map.md](reference-map.md)), so the posture is described
and adopted as a design and no line is copied.
⚠ Its degradation is worth noting from the other side: when it
cannot determine the target it prints that the guardrail itself is
degraded and continues. Naming the degradation of the guard is the
part to keep.

## Decision

A table plus a generated parser, over a hand-written one. The table
is what section 6.8 already is, and generating from it makes "the flag
exists and is unlisted" impossible.

## Prove

`./experiments/320-cli-contract.sh` clauses 1 to 3, whose first clause is `podvm system info --format '{{json .Parity}}' | jq -e 'length >= 60 and all(.status | IN("Native","Degraded","Stub","None"))'`

## Correction

**Amended, 2026-09-10, by the door sweep after T-0412.** ⛔ **One verb was
served by another verb's parser and nothing said so, in either direction.**
`create` is parsed by `run::parse`, which called `admit("run", …)` with the verb
written in rather than passed. Two consequences, and each is the class this
entry exists to make impossible:

- ⛔ `podvm create --no-steps` was **accepted and acted on** while
  `podvm system info` listed `--no-steps` under `run` and `exec` only. The
  table under-described the binary, which is "the flag exists and is unlisted"
  arriving through the door the entry did not enumerate.
- ⛔ `podvm create --no-such-flag` answered **`podvm run: unknown option`**
  and printed `usage: podvm run`, naming a verb the caller had not typed, and
  then sent them to "every flag this verb takes" -- a row set that does not
  exist.

`parity::rows_of` is the one place that says where a verb's rows live, so the
28 rows stay a single copy; `run::usage(verb)` builds the first line from the
verb the caller typed; and the `create` row and the refusal message both name
the borrowing out loud. ⚠ Threading the verb was not cosmetic: `admit` looks the
flag up, so naming the caller's verb without `rows_of` would have made `create`
refuse every flag it accepts. Six functions in `run.rs` took the verb --
`parse`, `prepare`, `acquire`, `extract_now` and `config_of` among them --
because each wrote `podvm run:` into a message `create` and `exec` can reach.

Prove: `a_verb_served_by_another_parser_resolves_that_verbs_rows_and_says_so`
asserts both halves, and driven: `podvm create --no-such-flag` now names
`create`, `podvm create --no-steps` is still accepted, and the table is 141
rows as before, because the fix added none.

## Done

**Done, 2026-09-09.** `crates/podvm/src/parity.rs` is the table,
`crates/podvm/src/system.rs` is `podvm system info`, and
`experiments/320-cli-contract.sh` drives all three of the contracts below
against the shipped binary.

| | |
| --- | --- |
| rows | 287 on 2026-11-11 (`awk '/^pub const TABLE/,/^\];/' crates/podvm/src/parity.rs \| grep -c '^\s*Row {'`). ⚠ 131 when this closed and 265 on 2026-10-01: the table grows with the flags, so a count here is a reading with its date |
| of which verbs | **69** |
| statuses used | Native, Degraded, Stub, None, and no fifth |
| rows with no reason | **0** |

⭐ **THE TABLE DECIDES, and that is the whole difference from a table that
merely describes.** Every argument beginning with `-` goes through
`parity::admit` before any match arm, so the two failures a hand-written parser
has are both structural rather than discouraged: a flag with no row cannot be
quietly accepted, because it never reaches an arm; and an arm for a flag with no
row is unreachable, because `admit` refused it first. A unit test walks the
table and asserts every row the table admits reaches an arm, ⚠ **by the exit
code rather than by a shape parsing**: `--pull` takes a closed set of values and
rejects anything a test could invent, so what the test asserts is that no shape
returns the fallback arm's own `EXIT_RUNTIME_ERROR`.

⚠ Written as universal on 2026-09-09 and measured as partial on 2026-09-21:
only `run`, `exec` (and `create` through `run`'s parser) admitted first;
`images`, `system`, `lifecycle`, `probe`, `version` and the `image` group
refused from hand-written arms. T-0808 threaded `parity::admit_all` through
every one of those parsers, so the sentence above holds since 2026-09-21 and
`experiments/325-parity-drive.sh` asserts it per row, starting from the flag.

⭐ **The refusal carries the row's own reason**, so a caller that reads the
table and then runs the verb gets the same sentence back from the same place:
`podvm run --name c1` exits 2 with "`--name` is in the parity table with status
None: a name identifies a container, and podvm has none until M4", and
`podvm ps` exits 125 with that verb's row. Clause 3 asserts the message a verb
prints is byte-for-byte the note the table published.

⛔ **`--format` grew exactly one function, `json`.** `{{json .Parity}}` is
docker's own spelling and it is T-0801's `Prove`, so refusing it would have made
the acceptance unwritable. It is not a general function call: a verb declares
which of its fields are already documents, `{{json .X}}` on a plain string
quotes and escapes it, and every other function is still refused by name. ⚠ The
alternative, guessing from the value's first byte, makes a string that happens
to begin with `[` come out unquoted, which is a wrong answer that parses.

⚠ **A `None` row is not a placeholder.** It is the sentence a caller gets
instead of a flag being ignored, so deleting one makes podvm quieter and less
honest rather than smaller. A test asserts every one of them carries a reason
longer than a milestone number, which caught eleven rows whose whole note was
"the lifecycle is M4".

**Partial, 2026-09-25.** Issue 60 reopens this entry on its own
invariant: a flag with no row is a bug in the table, and 46 `run`
flags (`--read-only`, `--mount`, `--env-file`, `--label`,
`--init` among them) plus 10 verbs (`manifest`, `service`,
`secret`, `trust`, `config`, `node`, `plugin`, `stack`,
`checkpoint`, `scan`) have no row at all. Measured on the lane
2026-09-25 (`experiments/results/triage-353.txt` clauses
`60-read-only`, `60-mount`, `60-env-file`, `60-manifest`,
`60-service`): each flag answers `unknown option` with no reason
at 125, each verb exits 1 on the neither-podvm-nor-docker arm
with the usage text claiming every other docker verb is named in
the table, which is not true while these are missing. Add a
`None` row with the fitting reason for each refused flag (the
peers already name the reasons: no mount, no namespace, no
cgroup), a `Native` row with a parser arm for any flag promoted
to real behavior (`--env-file`, `--label`, `--init`,
`--read-only`), and rows for the ten verbs on the existing
no-daemon and out-of-shape reasons. Correct the usage sentence
beside the rows. Keep the parser answering `unknown option` only
as the backstop, never as the documented answer. The `--device`
and `--log-driver` rows ride here too (issues 55 and 56, filed
apart because entries name them). Fix area is
`crates/podvm/src/parity.rs` with the `run` and `exec`
parsers for promoted flags. Risk if wrong is an operator
trusting an enumerable table that omits the docker surface they
script against. Prove is the curated flag list from the issue
driven row by row through the shipped binary with every refusal
naming its reason, beside the T-1325 check extension below.

**Done, 2026-09-25.** Every one of the issue's 46 flags and 10
verbs has a row, in `crates/podvm/src/parity.rs` (220 rows,
69 verbs). `--env-file` is Native with a parser arm and a reader
(`run.rs read_env_file`: `KEY=VALUE` lines loaded at the flag's
position, `#` comments and blanks ignored, one matching quote pair
stripped, 1 MiB ceiling, UTF-8, a line without `=` refused naming
its number). `--label`, `--attach` and `--expose` are Stub.
`--log-driver` is Stub for `json-file`, accepted and changing
nothing (one raw interleaved file either way), with any other
driver refused naming it: the shape T-0605 prescribes. The
remaining 41 flags are None with the fitting reason, and the 10
verbs are None on the existing no-daemon and out-of-shape
reasons. The usage sentence in `main.rs` stands unchanged: with
the rows added it is true again, and check 27 holds it.
Prove: `experiments/355-parity-curated.sh` exit 0 on the lane
(kernel 7.2.0-WSL2-STABLE, lane-built musl debug binary
0.1.0-beta.7, pinned alpine:3.20 digest `d9e853e8`):
clause-1 40/40 refused with status None at 125, clause-2 10/10
verbs refused at 125 with their notes, `--env-file` end to end
(`from-file` on payload stdout, a later `-e` winning, the `=`
form equal, a bad line and a missing file at 125), the stub
trio admitted at 0 with `--strict` refusing at 125 naming Stub,
`--log-driver=json-file` accepted in both forms with `syslog`
refused at 125 naming the value, `create` inheriting all of it.
Report in `experiments/results/parity-curated.txt`. In-suite:
`issue_60_curated_surface_stays_covered`,
`env_file_loads_and_stubs_parse`,
`log_driver_takes_json_file_and_nothing_else`, podvm 139
passed, 0 failed. Guards are check 27's curated arm and the
in-suite test beside it.

# T-0802: docker's exit codes, unaltered

**Source:** `TOOL.md` section 6.8
**Category:** cli
**Milestone:** none
**Priority:** P0
**Effort:** S
**Status:** done

## Problem

An automated caller reads the exit code first. A runtime that
returns its own codes breaks every script that branches on
docker's, and a runtime that improves a payload's code lies in the
field read first.

## Premise

Read. docker's convention: the payload's own status for `run`, 125
when the runtime itself could not run the command, 126 when the
command was found and could not be invoked, 127 when it was not
found.

## Approach

Return the payload's status verbatim from `run`, `start` in the
attached case, and `wait`. Use 125, 126 and 127 for the three
runtime-side cases and nothing else.
⛔ Never translate a payload's non-zero status into zero because a
fixup succeeded, and never into non-zero because a fixup warned.
That rule is what T-0409 depends on.

## Decision

Match docker rather than define a clearer scheme. Parity is the
product.

## Prove

`podvm run --rm public.ecr.aws/docker/library/alpine:3.20 sh -c 'exit 42'; test $? -eq 42 && podvm run --rm public.ecr.aws/docker/library/alpine:3.20 /nonexistent; test $? -eq 127`

## Done

**Done 2026-09-09, and the entry's own description of docker's convention was
incomplete.** `experiments/330-exit-codes.sh` runs the same case through both
binaries on one host and compares the numbers, which is the only way this can be
asserted: docker's contract is not written anywhere podvm can read, it is what
the binary does.

⭐ **THE DISCRIMINATOR IS NOT THE ONE THE ENTRY DESCRIBES, AND IT IS THE
FINDING.** docker exits **125** for anything its FLAG PARSER refuses and **1**
for anything the verb refuses afterwards. Measured on docker 29.3.1:

| case | docker | what podvm did before |
| --- | --- | --- |
| `run --badflag`, `--pull=bogus`, `--memory=notasize` | **125** | 2 |
| `images --format '{{.Nope}}'`, `run` with no image | **1** | 2 |
| `rmi no-such-image` | **1** | 125 |
| a verb neither tool has | **1** | 125 |
| the bare name, no arguments | **0**, help on stdout | 125 |
| the command found and not invocable | **126** | **127** |
| the command not found | 127 | 127 |
| the payload's own status, `128+N` for a signal | as docker | as docker |

Four of those eight were wrong. ⛔ The 126/127 one is the one that costs a
caller most: every `execve` failure was folded into "not found", so
`podvm run alpine /etc/passwd` said 127 where docker says 126, and a script
branching on 127 retries with another path. The split is on the **errno**:
`EPERM`, `ENOEXEC`, `EACCES`, `EISDIR` and `ETXTBSY` are 126; `ENOENT` and
anything about resolving the path are 127.

**Prune and rmi on a held image, decided 2026-10-01.** No source defect:
`store.delete` with `Held::Skip` returns `Ok` with the image in `skipped`,
which `prune` reports as exit 0 naming `skipped:`; `store.remove`
(`Held::Refuse`) errors `in use`, which `rmi` reports as 125. The script
(`experiments/160-store-gc.sh:138-139`), the source
(`crates/podvm/src/images/login_extract.rs:222-247`), and
`experiments/results/store-gc.txt` (one `skipped:` line) agree. Pinned by
`rmi_refuses_a_held_image` and `prune_skips_a_held_image` in
`crates/podvm/src/images.rs`.

⭐ **The codes now live in ONE file**, `crates/podvm-probe/src/exit.rs`, and
are served as data by `podvm system info --format '{{json .ExitCodes}}'`.
⛔ They had been written out in **three**: `podvm-image::error`,
`podvm::main` and `podvm-enter`, and two of the copies had already
diverged -- `main.rs` still carried the old usage code while `error.rs` carried
the corrected one, so two verbs of one binary disagreed about what a flag error
is. `scripts/common/exit-codes.sh` is how a shell script reads the table, and
six clauses across four experiments read it there instead of carrying a `2`.

⛔ **A fixup never moves the payload's code**, which is what
[T-0409](complete.md) depends on: clause 5 of the measurement runs the same
payload with and without the completion layer's source rewrite and asserts both
report the payload's own 7.

Prove, run 2026-09-09:

```
$ ./experiments/330-exit-codes.sh
  15 cases, podvm and docker agree on every one
  exit 0
```

# T-0803: Answer to `docker` and `podman` on PATH

**Source:** `TOOL.md` section 2.0, section 6.8
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

An agent runs `docker`. If podvm is only reachable as `podvm`,
it has replaced nothing on the machines it is for.

## Premise

Read. On the studied runtime `docker` on PATH is already a podman
alias with no daemon, so the name is available and currently
resolves to something that does not work.

## Approach

Multicall on `argv[0]`: `docker`, `podman` and `podvm` all enter
the same parser, and the banner names which. Install the two extra
names as symlinks, never as copies, so one binary is one artefact.
⚠ Check what is already on PATH before replacing it, and refuse to
overwrite a real docker client without an explicit flag. A machine
with a working daemon is a machine where podvm is the wrong tool.

## Decision

Symlinks over a wrapper script. A shell wrapper is a second
artefact, it breaks the memfd rung (T-1001), and it is the exact
thing `references/qaidvoid__onelf` records as skipping that rung.
⭐ **RULED by the operator on 2026-09-08, and no longer open:**
podvm **refuses** to take the `docker` name where a working
docker daemon is reachable, unless an explicit flag says otherwise,
and says why in one line. A machine with a working daemon is a
machine where podvm is the wrong tool.
The alternative considered and rejected is deferring to the real
daemon transparently by exec'ing it: it costs an exec on every
call and it hides which tool ran, which is the class of thing
`TOOL.md` section 4.1 exists to forbid.
⚠ The check is on a **reachable daemon**, not on a `docker` binary
being present: on the target runtime `docker` on PATH is a podman
alias with no daemon behind it, so a binary check would refuse on
exactly the machines podvm is for.

## Prove

`./experiments/320-cli-contract.sh` clauses 4 and 5: both names run the payload and say which tool ran, and the `docker` name is refused where a daemon answers unless `--force`

## Done

**Done, 2026-09-09.** `crates/podvm/src/names.rs`, the banner line in `run`
and `exec`, `podvm system install-names`, and clauses 4 and 5 of
`experiments/320-cli-contract.sh`.

⭐ **Multicall on `argv[0]`, and the banner names which name was used.** Taking
the name is the product requirement; taking it silently is what `TOOL.md`
section 4.1 forbids, so every `run` and `exec` reached as `docker` or `podman`
carries one extra line saying this is podvm and where the differences are
listed.

⛔ **The daemon check is on a REACHABLE DAEMON and it is a real request.** The
socket named by `$DOCKER_HOST`, or `/var/run/docker.sock`, is connected to and
asked `/_ping` under a two-second timeout, so a stale socket file with nothing
behind it reads as absent, which is the state the machines podvm is for are
actually in. ⚠ A `$DOCKER_HOST` that is not a `unix://` socket is a THIRD state:
podvm says the guard itself is degraded and continues, which is the half of
`dockless`'s posture worth keeping.

⭐ **The ruling is about the `docker` name only.** On this machine, where a
daemon answers, `podvm system install-names` installs `podman`, refuses
`docker` with the reason, and exits 125; `--force` installs it. ⚠ Clause 5 reads
which state the machine is in first and asserts the other half where it can, so
a machine with no daemon reports the refusal half as unmeasured rather than as a
pass.

⛔ **Symlinks, never copies and never a wrapper script**, and the clause asserts
it on the filesystem rather than on an exit code. A file that is already a link
to this binary is left alone; anything else needs `--force`.

# T-0804: The honesty rules, and one switch that makes every degradation fatal

**Source:** `TOOL.md` section 4.1, section 6.8; `paper_final.md` section 10.1
**Category:** cli
**Milestone:** none
**Priority:** P0
**Effort:** M
**Status:** done

## Problem

The audience is automated. An agent cannot notice that its
"container" was a `chroot` the way a human skimming a log might, so
the reporting is the product and not a disclaimer.

## Premise

Read, and both halves are in the corpus.
`references/RuriOSS__ruri/tree/src/include/ruri.h:237-248` is the
degradation macro that becomes fatal under one flag.
`references/multikernel__sandlock` is the counter-example: a
`--dry-run` that reports no changes while changing files, traced in
T-0606.

## Approach

Four rules, enforced in the output path rather than in review:

1. the banner prints on every `run` and `exec`, suppressible by
   config and never by default;
2. a request that **requires** isolation fails with a named reason
   instead of silently using the host;
3. `inspect` reports the true mode per container;
4. no output may imply namespaces, cgroups or devices exist when
   they do not.

⭐ Add `--strict`, which turns every Degraded and every Stub into a
refusal, so a caller that needs real semantics can demand them in
one flag rather than checking the banner.

## Decision

Suppressible by config, never by default. `ruri` allows
`--disable-warnings` to silence its degradation notices, which is
the `sandlock` failure mode with a flag in front of it; podvm's
equivalent is a config file a machine's operator sets once, and it
cannot be set from the command line of a single run.

## Prove

`! podvm run --rm --network=none public.ecr.aws/docker/library/alpine:3.20 true && ! podvm run --rm --memory=1g public.ecr.aws/docker/library/alpine:3.20 true && ! podvm run --strict --rm --memory=1g public.ecr.aws/docker/library/alpine:3.20 true`

## Done

**Done 2026-09-09.** All four rules, and the third and fourth needed a defect
fixed rather than a switch added.

1. **The banner prints on every `run` and `exec`**, suppressible by
   `<store>/config` with `banner = quiet` and never from the command line. ⭐ A
   file a machine's operator sets once is the Decision: `ruri`'s
   `--disable-warnings` is the `sandlock` failure with a flag in front of it.
   ⚠ Whether a machine has suppressed it is itself reported, by
   `podvm system info --format '{{.Banner}}'`, because a silent banner nobody
   can tell from an absent one is the same shape again. ⛔ A `--strict` refusal
   prints whether or not the banner is quiet: the switch silences a notice,
   never a refusal.
2. **A request that requires isolation fails with a named reason.** Every
   isolation flag -- `--network`, `--privileged`, `--cap-add`, `-m`, `--cpus`,
   `--hostname`, `-v`, `-p`, `-u` -- is a `None` row and
   [T-0801](#t-0801-the-verb-and-flag-parity-table-as-data)'s `parity::admit`
   refuses it up front with the row's own reason.
3. **`inspect` reports the true mode per container**, and the container record
   now carries `Complete.Fixups` and `Complete.Degraded` beside `Rung`. A
   `/dev/null` that is a regular file is part of the mode, and a report that
   left it out would say devices exist when they do not.
4. ⛔ **THE FOURTH RULE WAS BEING BROKEN, AND BY THE BANNER ITSELF.** The banner
   printed `mode=` **the rung the PROBE selected**, and `podvm_enter` performs
   a plain `chroot` on every machine. On this host, where the probe selects
   `namespace`, every `podvm run` printed

   ```
   podvm 0.1.0: mode=namespace (namespaces: as configured; mounts: full; ...)
   ```

   for a payload that had no namespace and no mounts at all. It now reads the
   rung the entry sequence IMPLEMENTS, from one constant
   (`podvm_enter::ENTERED_RUNG`), and prints the machine's own answer beside
   it rather than dropping it:

   ```
   podvm 0.1.0: mode=chroot (namespaces: uts-only; mounts: none; devices: real;
   ownership: real; network: host-shared; pids: host-shared)
   this mode does NOT provide: process, network, IPC or mount isolation
   ⚠ this machine would permit `namespace`; podvm's entry sequence is `chroot`
     and creates no namespace and mounts nothing
   ```

⭐ **`--strict` reads three inputs and names every reason at once**, rather than
the first one it finds:

- **the flags this invocation passed**, against the parity table's own status.
  A `Degraded` or `Stub` row is a difference this run actually incurs;
- **the rung podvm entered with**, against `Selection::STRICT_FLOOR` -- the same
  constant `podvm probe --strict` gates on, not a second spelling of it;
- **the completion layer's report**, one row per fixup marked degraded.

⛔ A `None` row was already fatal without `--strict`, and has been since T-0801
made the table binding, so the switch is about the two statuses that otherwise
let a run proceed.

⚠ **THE `Prove` ABOVE CANNOT PASS AND ITS SECOND CLAUSE IS THE REASON.** It
expects `podvm run --rm --memory=1g ... true` to exit **0** and the same run
under `--strict` to fail. T-0801 landed after this entry was written and made
every `None` flag a refusal in the parser, so `--memory=1g` exits 125 with or
without `--strict` -- the entry's own rule 2, enforced earlier than it expected.
The rewrite, run 2026-09-09:

```
$ podvm run --rm public.ecr.aws/docker/library/alpine:3.20 true; echo $?
  0, and the banner carries `mode=chroot` and the two lines above
$ podvm run --strict --rm public.ecr.aws/docker/library/alpine:3.20 true; echo $?
  podvm run: --strict, and this run is degraded in 2 way(s). podvm refuses
  rather than running and letting the payload discover them:
    - the selected rung is `chroot` and not `namespace`, so the payload shares
      this machine's process table, network, IPC and mount namespaces
    - rewrote etc/mtab (T-0405): ...
  125
$ podvm run --rm --memory=1g public.ecr.aws/docker/library/alpine:3.20 true; echo $?
  podvm run: -m, --memory is in the parity table with status None: resource
  limits need a cgroup this runtime does not grant
  125
```

# T-0805: Diagnostics that name the operation, the errno, the mechanism and the remedy

**Source:** `TOOL.md` section 6.9; `paper_final.md` section 10.8
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

In this environment the errno alone actively misleads. `EINVAL`
from `chown` reads as a bad argument and means an id that does not
exist. `fork/exec <path>: operation not permitted` reads as a
missing binary and is a denied `setgroups`.

## Premise

Read, and `TOOL.md` section 8 is a whole table of them. The target shape:

```
cannot restore ownership of etc/shadow (uid 0, gid 42): EINVAL
  gid 42 is not mapped in this user namespace (/proc/self/gid_map: 0 1000 1)
  extracting without ownership; intended metadata recorded in .meta.jsonl
```

## Approach

Every failure carries four parts: the operation, the errno, the
mechanism that produced it, and the remedy. The mechanism comes
from T-0102's discriminator and the maps from T-0105, so the
diagnostic quotes measured state rather than a guess.
Encode `TOOL.md` section 8's table as the mapping from a raw failure to
those four parts, so a new failure mode is a table row.

## Decision

Quote the actual `uid_map` contents rather than saying "an unmapped
id". The map is one read (T-0105) and it is what turns a confusing
errno into an explanation a reader can act on.

## Prove

`podvm pull public.ecr.aws/docker/library/alpine:3.20 && podvm extract public.ecr.aws/docker/library/alpine:3.20 2>&1 | grep -A2 'gid 42' | grep -q 'gid_map'`

## Done

**Done 2026-09-21.** `crates/podvm/src/diagnose.rs` carries TOOL.md
section 8 as data: 22 rows from observation to operation, errno, mechanism
and remedy. `ownership_note` renders the chown row with live measurements:
the first dropped entry from the sidecar, the map contents T-0105 reads,
and the sidecar path as the remedy. `report_dropped` prints the counts line
and the note. Both `extract` and `run` call it, so one extraction reads one
way on both verbs. The sidecar remembers the first dropped entry and
`Extracted` carries it (`src/sidecar.rs` and `src/lib.rs` of `pod-extract` (PodUtils/podcrates)).

The entry first named `pull` alone in Prove. Pull performs no extraction
(`crates/podvm-image/src/pull.rs:17`), so no pull output can name a dropped
id. Three routes were checked: a pull path that extracts somewhere unseen
(refuted by the pull handler, which prints the probe source and returns), a
predictive diagnostic inside pull (refuted, since pull cannot know dropped
ownership without extracting), and the pull-then-extract flow (adopted).

Run 2026-09-21 in a disposable container on host podman 6.1.2 with guest
maps `0 1000 1; 1 100000 65536`: pull exits 0, extract exits 0 over 517
entries with 1 dropped, and the note names etc/shadow (uid 0, gid 42) with
EINVAL beside the `/proc/self/gid_map` contents. The unit job exits 0: 71
passed in podvm with 5 new diagnose tests, 46 passed in
podvm-extract. Clippy passes with `-D warnings`. The spawn row in the table
stays unwired until T-0809.

# T-0806: Never prompt, never wait unbounded, and check space before every large write

**Source:** `TOOL.md` section 11.3; [RULES.md](RULES.md) section 8
**Category:** cli
**Milestone:** none
**Priority:** P0
**Effort:** S
**Status:** done

## Problem

A prompt with no terminal behind it is a hang, and a hang is total.
The three ways a long autonomous run dies are the three ways podvm
can make its caller die.

## Premise

Read, and one instance is in the corpus at file and line.
`references/89luca89__lilipod/tree/pkg/utils/utils.go:194-214`
checks `getsubids`, `newuidmap` and `newgidmap` with `exec.LookPath`
and returns an unrecoverable error when any is missing, and it runs
before **every** subcommand including `pull`. A dependency check
ahead of every syscall wall is the same class of problem as a
prompt: the tool refuses before it has done anything the user can
use.

## Approach

Three properties, tested rather than reviewed:

1. no code path reads stdin unless the user asked for it with `-i`;
2. every wait has an upper bound and a distinct outcome for reaching
   it (T-0602);
3. `statvfs` for blocks and inodes before every large write, with
   the destination named in the error (T-0203).

⚠ Where podvm needs a tool it does not have, it says so **at the
point of use** and not at startup, so every verb that does not need
it still works.

## Decision

Check at the point of use rather than up front. lilipod's shape
makes `pull` fail on a machine where `pull` would have worked, and
`pull` is the verb an agent reaches for first.

## Prove

`podvm run --rm public.ecr.aws/docker/library/alpine:3.20 true </dev/null && timeout 30 podvm pull public.ecr.aws/docker/library/alpine:3.20 </dev/null; test $? -ne 124`

## Done

**Done 2026-09-09.** All three properties, and each is asserted rather than
reviewed.

1. **No code path reads stdin.** podvm never opens or reads fd 0: the payload
   inherits the caller's, which is what makes `-i` a `Stub` rather than a
   feature. ⚠ `experiments/330-exit-codes.sh` runs every case with stdin
   redirected from `/dev/null` under a `timeout`, so a read that blocked would
   arrive as exit 124 rather than as a hang nobody attributed.
2. **Every wait has an upper bound and a distinct outcome for reaching it.**
   The launcher's are [T-0602](supervise.md)'s. M5 added one more and it is
   bounded too: the HTTPS reachability probe [T-0411](complete.md) makes before
   rewriting a package source gets two seconds to connect and two to read, and
   a host that does not answer keeps its `http://` and is named on the banner.
3. **`statvfs` for blocks and inodes before every large write.** [T-0203](image.md)
   covers the download and the extraction; M5 added the third caller, and it is
   the one a caller with NOTHING can reach: the `/dev` shims are three megabytes
   into a rootfs that may be on a small tmpfs, so `space::require` runs before
   the first of them with the destination named in the error.

⚠ **Where podvm needs a tool it does not have, it says so at the point of use.**
The keyring half of [T-0406](complete.md) is the instance: podvm cannot run
`pacman-key` from outside the chroot, so the fixup reports the state and names
the two commands, rather than refusing the run. That is the Decision's own
shape, against `lilipod`'s at
`references/89luca89__lilipod/tree/pkg/utils/utils.go:194-214`, which refuses
before every subcommand including `pull`.

Prove, run 2026-09-09:

```
$ podvm run --rm public.ecr.aws/docker/library/alpine:3.20 true </dev/null; echo $?
  0
$ timeout 30 podvm pull public.ecr.aws/docker/library/alpine:3.20 </dev/null; echo $?
  0, and never 124
```

# T-0807: `podvm images --format` refuses a template no verb can answer, before it looks at the store

**Source:** Found by driving the CLI cold against an empty store
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

A `--format` template was validated inside the loop over records.
An empty store means zero iterations, so an invalid template was
never seen: `podvm images --format '{{.Nope}}'` printed nothing
and exited 0, and a caller's typo read as an empty result set.

## Premise

⭐ **Measured by running it**, not by reading it, on 2026-09-08.
Three templates exited 0 against an empty store where all three are
refusals: an unknown field, an unterminated opening delimiter,
and docker's
`table` prefix, which rendered the word `table` beside the values.

## Approach

One walk over the template, shared by a `check` that has no record
in hand and a `render` that does, in
`crates/podvm/src/format.rs`. Both verbs call `check` before
the store is opened, against a named list of their own fields.
⛔ The field-name list and the field builder are two places holding
one value, so a test asserts they agree, which is the remedy
`docs/conventions/forbidden-patterns.md` names for exactly that row.

## Decision

Refuse `table` rather than rendering it as literal text. It selects
a column layout in docker and podvm does not have one, so printing
it is output shaped like something podvm does not do.

## Prove

`podvm images --format '{{.Nope}}' >/dev/null 2>&1; test $? -eq 2`

## Done

**Done 2026-09-08.** Driven against an empty store: the unknown field, the
unterminated brace, the `table` prefix and a pipeline all exit 2 and name what
is wrong; `{{.Digest}}` exits 0. `inspect` reports a bad template before it
reports a missing image, because the template is the caller's own input.

# T-0808: Drive every row of the parity table through the shipped binary

**Source:** T-0801; the door sweep of 2026-09-10
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** L
**Status:** done

## Problem

⛔ **The table is 141 rows and nothing asserts the binary agrees
with all of them.** `experiments/320-cli-contract.sh` drives a
handful: the JSON parses, one `None` flag refuses with its own
note, one unlisted flag is refused. The other rows are checked by
a unit test that walks the table and calls the PARSER, which is
the same code that reads the table, so the two cannot disagree
even when the binary is wrong.

## Premise

Found by hand on 2026-09-10 and not by any check: `podvm create
--no-steps` was accepted and acted on while `podvm system info`
listed `--no-steps` under `run` and `exec` only. ⚠ The unit test
could not have caught it, because it asks the table which flags a
verb has and then asks the parser about those; a flag the parser
accepts and the table does not mention is invisible from that
direction. ⛔ **The check has to run the BINARY and start from the
flag, not from the row.**

## Approach

One driver, over the table read out of the binary itself:
1. for every row with a flag, invoke the verb with it and assert
   the outcome its status predicts -- `None` refuses with the
   row's own note and the flag-error code, `Native` and
   `Degraded` do not refuse for the flag's own sake, `Stub` is
   accepted and named in the banner;
2. for every verb, invoke it with a flag no row names and assert
   the refusal names **the verb the caller typed**;
3. the direction the unit test cannot go: for every flag the
   parser has an arm for, assert a row exists. ⚠ This one needs
   the arms enumerated from the source rather than from the
   table, which is the only way the two lists can be compared at
   all.
⚠ Rows that need an image or a container are driven against a
store that has neither, so the assertion is about the FLAG's
refusal and not the verb's; a row whose flag cannot be reached
without state reports the third state rather than passing.

## Decision

Admit-first everywhere, in the same change as the driver. Every
dash-arg passes `parity::admit_all` before any match arm runs, so
an arm for a flag with no row is unreachable and a row with no arm
ends at `parity::no_arm`, which the driver reports as a mismatch.
Group subverbs carry the path the caller typed (`image prune`,
`system abi`) and resolve their rows through `parity::rows_of`.
Approach clause 3 closed structurally rather than by enumeration:
with the pre-pass there is no second list to compare.

## Prove

`./experiments/325-parity-drive.sh`, which exits 0 only when every
row of `podvm system info --format '{{json .Parity}}'` was driven
or reported as unreachable here, and prints the count of each.

## Done

**Done, 2026-09-21.** The driver is green against the shipped binary: 160
rows, 199 driven, 0 mismatches, 0 unreachable here
(`experiments/results/parity-drive.txt`, with the conditions at its head).
Both figures are historical readings; the table holds 265 rows
(`crates/podvm/src/parity.rs:119`).
The 153-row figure this record carried went stale at T-1302, which added
5 rows (the two tier rows, the two qemu-arg rows and `podvm`) without
re-driving, and T-1305 added 2 more (the two `--podvm-mem` rows) with the
re-drive above: 153 plus 5 plus 2 is the 160 the binary publishes.
`run -i` and `exec -i` both ran a self-pulled `alpine:3.20` payload with the
banner naming `-i`. Release build, `clippy --workspace --all-targets` with
`-D warnings`, and `cargo test -p podvm -p podvm-probe -p podvm-extract`
(73, 65 and 46 passed) were all green in the same run. The first drive found
4 mismatches and all 4 were the driver's: group subverbs probed as top-level
verbs, and `exec` driven with the run-only `--pull`. Both fixed in the
script; the second run was green, and a third stayed green after the
`admit_all` pre-pass landed.

**Re-driven 2026-09-22 under [T-0209](image.md), which added the 3 login
flag rows.** 164 rows, 202 driven, 0 mismatches, 2 unreachable here.
The committed 160-row reading had gone stale by one row meanwhile:
[T-1004](packaging.md) added `version --verbose` without re-driving
(160 plus 1 is the 161 the tree carried; plus 3 is the 164 the binary
publishes). The 2 unreachable are `run -i` and `exec -i`, and they
disagree with the sentence above: in the re-drive container both exit
0 and the banner names no `-i`, with and without a pty, so the driver
reports them unreachable here rather than passed. No line of the
`run`/`exec` parsers prints `-i` on a plain run; the TTY theory was
probed and refuted (0 mentions both ways). Whether the 2026-09-21
reading matched a lane-only line or an older banner is unestablished,
and neither the driver criterion nor the banner moves in the T-0209
change that exposed it.

# T-0809: The spawn that fails with the wrong reason, and the one field that fixes it

**Source:** `https://github.com/talaria0101/sandbox-insights`, its walls document, wall 2; T-0805 above
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

A payload inside podvm spawns a child, the spawn fails, and the
message says the operation is not permitted. ⛔ **That one string
covers at least two different refused calls**, and reading it as the
wrong one has cost whole architectures.

## Premise

⭐ **Measured, with the matrix committed, by somebody else.** Go's
`os/exec` issues `setgroups` in the child whenever a credential is
set, and one guard meant to suppress it does not take when its
enabling field is set with no mappings beside it. On a runtime that
denies `setgroups`, the spawn fails.
⚠ **The ambiguity is what makes it expensive.** A spawn that asks
for namespace clone flags AND a credential fails with the identical
string whichever call was refused: the clone runs first, the
`setgroups` runs in the child before the `execve`, and both surface
the same way. Reading it as "namespaces are denied" is the recorded
mistake.
⭐ The remedy is one field and it changes nothing else. Dropping the
credential entirely is not required and has other effects.

## Approach

podvm does not spawn this way: it is Rust and it declares its own
syscalls. ⛔ **The payload does, and podvm is what the payload's
operator reads.** So this is a diagnostic row and not a code change:
T-0805's four-part message gains an entry mapping the observed
string plus a denied `setgroups` leg to the mechanism and the
one-field remedy.
⚠ The discriminator is already probed: [probe.md](probe.md)
separates a refused clone from a refused `setgroups`, so podvm can
say which wall the payload met rather than repeating the payload's
own ambiguous string.

## Decision

Diagnose, never patch. ⛔ podvm does not rewrite a payload's
process attributes: that is a behaviour change inside somebody
else's program, which is a larger thing than
[complete.md](complete.md) T-0407's trust change, and it is not this
tool's to make. It names the wall and the remedy.

## Prove

`./experiments/151-spawn-ambiguity.sh` asserts podvm distinguishes a refused clone from a refused `setgroups` behind one identical payload message, and that the diagnostic names the field

## Done

**Done 2026-09-21.** The probe evidence names the wall per context
(`crates/podvm-probe/src/report.rs`): both legs with what this machine
measured, the payload shape that tells them apart, and
`Credential{NoSetGroups: true}` where setgroups met the denial. It prints
only where a leg is denied. Five unit tests pin the leg matrix, including
the unmeasured leg, which no spawn is attributed to.

No generic string matcher ships. The mapping keys on the probe legs, not
on substrings of payload output, so a matcher that guesses from text has
no caller. The table row from T-0805 stays as the static mapping.

Run 2026-09-21 in a disposable container (go 1.19.8, host podman 6.1.2):
`./experiments/151-spawn-ambiguity.sh` exits 0. Both payloads fail with
the byte-identical `fork/exec /bin/true: operation not permitted`, the
clone half attributed in the plain context and the setgroups half under
`unshare -Ur`, and the control payload exits 0 where setgroups is
allowed. `experiments/results/spawn-ambiguity.txt` carries the run.

# T-0810: `create` fails storing the memo: the container directory is never made

**Source:** T-0708's drive, host podman 6.1.2
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`podvm create --name e1 <image> ...` fails with `the ownership
memo could not be stored: No such file or directory`, so no
container with a record can be created and `inspect` has nothing
to read. `run --detach` shares the rename and fails the same way.

## Premise

Read at file and line. `crates/podvm/src/lifecycle.rs`
`create` renames the ephemeral memo into
`supervise::table::memo_path` beside the new record, and
`crates/podvm/src/run.rs` (detach) does the same. Neither
the rename's parent (`table::dir`, a pure join) nor
`supervise::create` (a table-JSON write only) makes the
directory. Foreground `run` never renames, which is why every
drive to date stayed green past it.

## Approach

Make the directory where the container is created, not where
the memo is renamed: `supervise::create` owns the container's
directories (`lock_path`, `log_path` and `control_path` all
live under `dir`), so it ensures `dir` after the table write.
Both rename call sites ride it with no change.

## Decision

A failed directory fails the creation loudly, beside the
rename's own failure. A container with a record and no memo
answers `stat` with the real uid and contradicts every
foreground run, which is the inconsistency T-0710 refuses.

## Prove

`podvm create --name e1 public.ecr.aws/docker/library/alpine:3.20 true && podvm rm e1`

## Done

**Done 2026-09-22.** `supervise::create` ensures `containers/<id>/` after the
table write (`crates/podvm-supervise/src/lib.rs`). Both memo renames ride it
with no change (`lifecycle.rs` `create`, `run.rs` detach). A directory the
kernel refuses fails the creation loudly. `creating_a_container_makes_its_directory`
creates a container, asserts the directory, and renames a file beside the
record. The entry Prove ran verbatim on host podman 6.1.2 with the shipped
binary (`create --name e1 ... true` then `rm e1`, both green). Row E1 of
the T-0708 drive covers the same create with a payload that writes the
memo: the `mknod` reads back through `inspect` at 1, and `rm -f` removes
the container.
A read-only audit over every other beside-the-record write site (log, lock,
control socket, memo opens in launcher and exec) names an independent
guarantee for each (the launcher's own directory creation, the lock's parent
creation, the memo helper's parent creation). No site writes beside a record
without a directory behind it.

# T-1319: `inspect` prints exactly one document for any reference

**Source:** issue 21, client beta testing 2026-09-22 (container
  inspect emits the record plus a spurious `[]`);
  `crates/podvm/src/images.rs` (the `find_one`, then
  `inspect_container`, then unconditional array print)
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`podvm inspect <container>` prints two JSON documents: the
container record (printed inside `inspect_container`) and a
trailing `[]` (the empty image `records` vec, printed
unconditionally after). An automated caller parsing stdout
fails; `jq` cannot consume it. Image references print one
array correctly, and `--format` is unaffected, so only the
container path is broken.

## Premise

Measured by the reporter (`json.load` fails with "Extra
data", `raw_decode` finds two documents) and confirmed
against the loop above: the container branch prints inside
the call and returns `Some(0)`, leaving `records` empty for
the final print.

## Approach

Do not print the trailing image array where the reference
resolved to a container (or collect the rendered container
document into `records`, one path, one print). Out of
scope: changing either document's fields, touching image
inspect.

## Decision

Skip the second print on the container path: the smaller
diff, and the image path keeps its exact bytes.

## Prove

`podvm inspect <container>` piped to `python3 -c
'json.load(sys.stdin)'` and to `jq` both succeed with one
document; image inspect output is byte-identical before and
after. Close issue 21 with a comment showing the parse and
the single-print path as the guard that stops recurrence.

## Done

**Done 2026-09-23.** Skip the second print on the container path, as
decided. `inspect` (`crates/podvm/src/images.rs`) tracks whether any
reference resolved to a container; where the image `records` vec is empty
and a container document is already on stdout, the trailing array print is
skipped and the verb returns the container's code. The image path is byte
for byte what it was: the array prints wherever a record resolved,
including the empty store (`[]` with no container involved).

Driven on the shipped binary in the lane (`rust:1.98.1-bookworm` through
host podman 6.1.2), against `public.ecr.aws/docker/library/alpine:3.20`:

```
$ podvm create --name green1 ... true && podvm inspect green1
[{"Command":"true",...,"Name":"green1",...}]
$ podvm inspect green1 | python3 -c 'json.load(sys.stdin)' && echo PARSES
ONE-DOCUMENT len=1
$ podvm inspect public.ecr.aws/docker/library/alpine:3.20
[{"Architecture":"amd64",...}]      # one array, 14 keys, as before
```

Before the fix the same container printed the record plus a trailing
`[]`, and `json.load` failed with `Extra data: line 2 column 1`. The
guard that stops recurrence is the single-print path: there is now one
place that decides what `inspect` prints without `--format`, and a second
document cannot be added without passing it. `--format` is untouched: it
returns before the array either way.

The `jq` half ran beside it on a clean store in the same lane
(`rust:1.98.1-bookworm` through host podman 6.1.2):
`create --name jq1`, then `inspect jq1 | jq .` (JQ-CONTAINER-OK) and
`inspect <image> | jq .` (JQ-IMAGE-OK), one line each, both rc=0.
(The first attempt reused the T-1315 job's store after its byte flip,
so `create` failed there for the tampered-store reason; the rerun used a
fresh store.)

# T-1323: `cp` reaches an image's extracted rootfs, and copies directories with the same checks

**Source:** issues 14 and 16, client beta testing 2026-09-22 (`cp`
  gated on container records; no recursive copy);
  `crates/podvm/src/parity.rs` (the `cp` row: one file
  at a time, gated through the containment check)
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

`cp` only addresses `container:path`, and `run` leaves no
record, so on a host where the payload cannot launch there
is no checked way to stage or retrieve files: the only
interface with containment checks is gated on a started
container, which restricted hosts cannot always provide.
Separately, `cp` copies one file at a time; a recursive
option with the same checks has no entry.

## Premise

Measured by the reporter: `cp alpine:latest:/etc/os-release`
refuses ("no such container"), `create`+`cp` works only
where `start` works, and raw store writes omit every
check. The containment machinery (`podvm-extract` safety
module) and the extract walker already exist to make both
halves safe.

## Approach

Accept `image:path` (the extracted rootfs in the store) as
well as `container:path`, reusing the containment-checked
path unchanged; add a recursive option over the same walker
with the same checks. Out of scope: a new stage/unstage
verb pair (rejected: `image:path` covers the workflow with
no new verb and no parity debt), documenting raw store
surgery (never an answer).

## Decision

Extend `cp`, do not add verbs. One verb, one checker, two
new addressings.

## Prove

`podvm cp image:/etc/os-release` on a host where
payloads cannot launch retrieves bytes, and `podvm cp` of
a directory tree round-trips with containment intact (a
hostile symlink inside the tree refuses rather than
escapes); `podvm cp --help` documents both. Close issues 14
and 16 (cp half) with comments showing the commands and the
shared containment check as the guard that stops recurrence.

## Done

**Done, 2026-09-23.** `cp` addresses `container:path` first and
`image:path` second (last-colon split, so a tag survives), extracting
on demand under the image hold; `-r` copies a tree over the same
`contain::within` gate in both directions. One deliberate deviation
from the Prove letter: a symlink inside the tree replicates verbatim,
it does not refuse. The first lane run proved the letter unworkable:
`cp -r alpine:3.20:/etc` refused on `/etc/mtab -> /proc/mounts`, and
every real rootfs carries such absolute links (TODO/extract.md
T-0305 settled this for extraction: absolute targets replicate, never
resolve). What refuses instead is a destination through a
pre-existing symlink, which would land where the link points.
Lane prove [`pb-w23c-prove`](../docs/history/lane-proofs-2026-09-23/pb-w23c-prove.txt), verdict `fail=0`:
`cp IMAGE:/etc/os-release` retrieves Alpine bytes with pull only (no
extract, no container); `cp -r IMAGE:/etc` lands 45 files plus 4
symlinks with `mtab` a link to `/proc/mounts` verbatim against the
rootfs; an imported absolute link replicates with its target intact
and stays a link; a planted destination link refuses naming the
symlink with nothing through it; the tree round-trips into a created
container byte-identical (`cmp` clean); a directory without `-r`
names `-r`; `--help` documents both addressings. Six unit tests by
exact name, `cargo clippy --workspace --all-targets -- -D warnings`
clean, `cargo test --workspace` exit 0. The guards that stop
recurrence are the shared `within` gate on every rootfs-side path,
the no-follow walk with verbatim link replication, and the
write-through-symlink refusal on every destination.

# T-1330: Bundled short flags parse as docker reads them

**Source:** issue 27, client beta testing 2026-09-22 (`ps -aq`,
  `run -it` refused); `crates/podvm/src/parity.rs`
  (the `-a`/`-q` and `-i`/`-t` rows, never mentioning
  bundling)
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

Combined short flags are refused: `ps -aq` and `run -it`
answer `unknown option` with 125. Docker callers write
clusters constantly; the parity table lists the member flags
separately and never mentions bundling, so the refusal reads
as a missing flag rather than a missing spelling.

## Premise

Measured by the reporter on the beta.3 asset, both forms,
both 125. The parser has no cluster path (each flag is
matched whole).

## Approach

Parse a cluster of value-less short flags by docker's own
rule (a cluster containing a flag that takes a value
consumes the rest as its value; an unknown member refuses
naming the member). One parser change, every verb inherits
it. Out of scope: new flags, changing any refusal code.

## Decision

Docker's cluster rule exactly, not a subset. A subset would
move the surprise rather than remove it.

## Prove

`ps -aq`, `run -it` (and a cluster with an unknown member,
refusing by name) behave as docker's rule says across three
verbs; the existing flag tests still pass unchanged. Close
issue 27 (bundling third) with a comment showing the runs
and the single parser path as the guard that stops
recurrence.

## Done

**Done, 2026-09-23.** One rule, `parity::expand`, called at the top of
every flag-taking verb before admission: value-less shorts split
(`ps -aq`, `run -it`), a value-taking member consumes the rest
(`stop -t5`, `-eFOO=bar`, `-f{{.Id}}`), an unknown member refuses
naming the member. The value-taking shorts live once in
`CLUSTER_VALUES`, held to the table by unit test; verbs that stop at
the image (`run`, `exec`, in `CLUSTER_BOUNDARY`) expand only before
it, so `run IMG -la` still reaches the payload. The first lane run
caught the boundary missing (payload clusters refused) and the
opaque value rest (`-eFOO=bar` passed through); both fixed and
pinned by unit test. Prune's local `a`/`f` splitter is gone, replaced
by the shared rule, and check 26 expands the same way from the same
lists, with its own plant case. The work also found one dead arm:
`system info` accepted `-f` with no table row; the row carries both
spellings now. Lane prove [`pb-w30-prove`](../docs/history/lane-proofs-2026-09-23/pb-w30-prove.txt), verdict `fail=0`:
cluster units by exact name, the pre-existing flag tests unchanged,
clippy clean, `ps -aq`, `run -it`, `inspect -f` and `ls -la` through
a payload green, `-aZ` refusing 125 naming `-Z`. The guard is the
single expansion path plus check 26's mirror.

# T-1331: `--filter`, `restart` and `pull -a/-q` answer the docker idiom

**Source:** issue 27, client beta testing 2026-09-22 (three refused
  idioms with no entry);
  `crates/podvm/src/parity.rs` (the `None` rows for
  `--filter`, `restart`, `pull -a`)
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

Three docker idioms break with 125 and have no work-order
entry: `--filter` on `images` and `ps` (every `docker ps
--filter name=x` one-liner), `restart` ("`stop` then `start`
is the same thing" is not the same verb), `pull
-a/--all-tags` and `pull -q`. The table is honest; the work
order does not know these are missing.

## Premise

Measured by the reporter on the beta.3 asset, each form
with its refusal text. Bundled flags are the sibling entry;
these are per-verb gaps, not parser gaps.

## Approach

Implement the three behind the table rows that already name
them: `--filter` as a caller-side predicate over listed
records (no new query language), `restart` as stop-then-
start in one verb reporting which half failed, `pull -a` as
all offered tags and `-q` as quiet output. Out of scope:
server-side filter syntax beyond `name=` and label
equality (named if dropped), restart policies (a different
gap).

## Decision

Caller-side filter, composite restart, per-tag pull. Each
reuses a path that already exists rather than forking one. A
tag with no manifest for this platform is named and skipped
(typed `NoPlatform`, not a string match); any other failing
tag stops the run, and an offer with nothing for this
platform at all is an error.

## Prove

`ps --filter name=x` selects, `restart` stops and starts
with both halves named, `pull -a` fetches every offered tag
and `-q` stays quiet; the three parity rows move status with
the behavior. Close issue 27 (idiom thirds) with a comment
showing the runs and the row-status moves as the guard that
stops recurrence.

## Done

**Done, 2026-09-23.** `--filter` is a caller-side predicate over listed
records (`name=` substring, `label=` equality, any other key refused
naming `name=` and `label=`), `restart` is stop-then-start in one verb
naming which half failed, `pull -a` pulls every offered tag of a bare
repository (a tag on it is refused) and `-q` sinks progress output. The
first lane run caught the real case the entry had not named:
`hello-world` offers windows-only `nanoserver` tags, so stop-on-first-
failure made `pull -a` unusable against any multi-OS repository. A tag
with no manifest for this platform is now named and skipped on a typed
`NoPlatform` variant (not a string match), any other failing tag still
stops the run, and an offer with nothing for this platform is an error
rather than an empty success. A single-tag pull of such a tag still
fails with the same text and code. Lane prove [`pb-w31-prove`](../docs/history/lane-proofs-2026-09-23/pb-w31-prove.txt),
verdict `fail=0`: filter units by exact name, suites, clippy clean,
`ps --filter` selects/empty/refused-key, `images --filter` selects,
`restart` composites with the stop half named, `pull -a` rc 0 with four
`nanoserver` skip lines and `hello-world:latest` plus `:linux` in the
store, explicit-tag `-a` refused, `-q` byte-quiet, the three parity rows
moved. The guard is the three moved table rows plus the prove script.

# T-1332: `podvm man` generates the manual from the binary, pager-aware

**Source:** operator order 2026-09-23 (drift-free human/AI manual;
  docs need not carry help text); `crates/podvm/src`
  (per-verb usage strings, the parity table as data)
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

Help text lives in docs or not at all, so every new flag is
a chance for drift: the manual says what the binary said on
the day somebody copied it. Nothing generates a readable
manual from the binary for humans (`less`) and agents
(plain text) alike.

## Premise

Audited: no `man` surface exists in `crates/podvm/src`
(only shell completion in `complete.rs`); per-verb usage
strings and the parity table already carry the content a
generator needs.

## Approach

A `man` verb rendering every verb, flag and parity note
from the binary's own data (usage strings plus
`parity::TABLE`), plain text to stdout, shaped like
`wsl-toolkit man --no-pager`: version header, command list
with one-line summaries, a Global section, then a COMMAND
REFERENCE with one section per command carrying its
synopsis and flags. `podvm man [verb]` pages through
`$PAGER` (`less` where present), `--no-pager` (and non-tty
stdout) prints without paging. Progress and diagnostics
stay on stderr; stdout carries the answer alone. New verbs
and flags appear by construction, never by edit. The
generated output carries no emoji and no markers (the
binary-wide scrub is the sibling entry below). Out of
scope: troff/`man(1)` integration (no new dependency, no
roff to drift either), shell completions (unchanged),
`--json` (verbs that have structured answers keep it; the
manual is text).

## Decision

Generated plain text, pager-aware, no troff. The audience
is a tired reader and an agent: both read text, neither
needs typesetting.

## Prove

A script diffs `podvm man` output against every `--help`
output plus the parity rows and fails on any verb or flag
the manual lacks; `podvm man --no-pager` and piped `podvm
man` print identical bytes with no pager spawned. The
completeness script is the drift guard that stops
recurrence.

## Done

**Done, 2026-09-23.** New `man` verb in `crates/podvm/src/man.rs`:
version header, command list with one-line summaries (the first
sentence of each implemented verb row's note), a Global section whose
exit-code numbers render from the exit-code constants, then a command
reference with one section per implemented verb carrying that verb's
`--help` bytes captured by re-executing the binary, so a changed usage
string arrives with no edit here. The verb set is the table's own
implemented rows minus the argv0 aliases; group subverbs (`prune`,
`install-names`, `abi`) render through their group path, pinned
against `rows_of` by unit test. `man [verb]` renders one section;
`--no-pager` and a non-terminal stdout print the same bytes with no
pager spawned, and an unstartable pager falls back to stdout. Lane
prove [`pb-w32-prove`](../docs/history/lane-proofs-2026-09-23/pb-w32-prove.txt), verdict `fail=0`: seven man units by
exact name, suites, clippy, every implemented verb's `--help` exiting
0 with non-empty bytes contained in the manual, one-verb rendering,
byte-identity between `--no-pager` and piped runs, the refusal codes,
the moved `man` rows. One isolation gap is recorded, not hidden: the
bogus-PAGER run asserts identical bytes and rc 0, which the stdout
fallback also produces, so a follow-up prove should capture that run's
stderr separately and assert it empty to isolate non-spawning. The
prove caught two defects on the way: `restart --help` exited 125
because T-1331's verb lacked its `-h, --help` row (added here), and a
first pass of this change forgot the `--no-pager` row the same way
(caught in review before the green run). The manual carries the usage
strings verbatim, glyphs included: the ASCII scrub is the sibling
entry T-1336, whose guard covers this output. The guard is the
completeness script plus the pinned verb set.

**Partial, 2026-09-25.** Issue 50 reopens this entry on the
recorded isolation gap: the bogus-PAGER run asserts identical
bytes and rc 0, which the stdout fallback also produces, so the
test cannot tell non-spawning from a silent fallback. Capture the
bogus-PAGER run's stderr separately and assert it empty, keeping
the byte-identity assertion beside it. Fix area is the T-1332
prove script with `crates/podvm/src/man.rs`. Risk if wrong
is a regression that silently falls back to stdout and still
passes. Prove is the extended bogus-PAGER run with stderr
asserted empty.

**Done 2026-09-26.** No product change: the behavior was already
right, the isolation was what was missing. Lane drive
(`rust:1.98.1-bookworm` job, musl debug binary) with
`PAGER=/bogus-that-does-not-exist`: piped stdout exits 0 with
empty stderr (`PIPED-STDERR-EMPTY`, so no spawn was attempted)
beside byte-identical stdout to `--no-pager` (both 39,238 bytes,
`BYTES-IDENTICAL`); under a pty (`script`) the same bogus pager
is loud on the terminal (`podvm man:
/bogus-that-does-not-exist could not start (No such file or
directory (os error 2)), printing without a pager`,
`TTY-FALLBACK-LOUD`), which is what makes the empty stderr above
meaningful rather than vacuous. A regression that spawns where it
should not now fails the stderr assertion; a regression that
silences the fallback now fails the pty assertion.

# T-1336: CLI output is plain ASCII: no emoji, no markers, on every path

**Source:** operator order 2026-09-23 (no place for either in a CLI
  tool, let alone without a terminal or pty);
  `crates/podvm/src` (usage strings, error messages and
  parity notes carry marker glyphs on dozens of paths:
  `complete.rs:103`, `exec.rs:252`, `main.rs:372`,
  `names.rs:259`, `parity.rs:103`, `run.rs:26`, and the
  per-verb usage blocks behind every `--help`)
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

The binary's user-facing text carries ⛔/⚠/⭐ glyphs on
dozens of paths: per-verb usage blocks (printed by every
`--help`), error messages (`complete`, `exec`, `probe`
cache, `install-names`), and parity notes (the
machine-readable contract). On a constrained host with no
terminal or pty these are unrenderable bytes in an
automated caller's stream, and they force every downstream
parser to handle codepoints that carry no meaning.

## Premise

Measured on this tree: non-ASCII bytes outside comments
across `crates/podvm/src` (usage blocks, emitted
errors, table notes); comments and doc-comments that are
never printed are not in scope and stay.

## Approach

Scrub every printed string to ASCII, replacing each glyph
with the word it stands for (`refused:`, `note:`), usage
blocks, errors, banner lines and parity notes alike; keep
source comments as they are. Add the guard that stops
recurrence: a test (or gate check) failing any non-ASCII
byte in `--help` output per verb, the `man` output, and the
error/catalog paths. Out of scope: docs and comments (the
markers check owns those), changing any message's meaning
(glyphs become words, nothing is reworded).

## Decision

Words, not glyphs, everywhere printed. The manual entry
(T-1332) inherits ASCII output from this one.

## Prove

`./experiments/352-ascii-output.sh` exits 0, with the
existing suite green; the guard runs in the gate so a new
glyph fails before it ships.

## Done

**Done 2026-09-23.** Words, not glyphs, as decided: every printed
string across `crates/podvm/src`, `crates/podvm-probe/src`,
`crates/podvm-image/src/tls.rs`, `src/abi.rs` of `pod-enter` (PodUtils/podcrates)
and `crates/podvm-complete/src` carries bytes `0x00`-`0x7F` only.
U+26D4 reads `refused:`, U+26A0 reads `note:`, U+2B50 is deleted;
source comments stay as they are. Twenty-two files, 84 insertions
and 82 deletions, nothing reworded.

`experiments/352-ascii-output.sh` drives the binary rather than
grepping the source: every implemented verb's `--help` (verbs read
out of the binary's own parity table, never listed), `man` under
both pagings with stdout and stderr separated, and a catalog of
five error paths. `experiments/results/ascii-output.txt` carries
the run: 69 `ASCII-OK` lines, zero failures, verdict `fail=0`.

Ten unit tests hold the constants the script drives (usage per
module, every parity note, the whole manual through the stub):
`cargo test -p podvm ascii`, 10 passed. Clippy `-D warnings`
clean in the same lane run. The gate guard is check 28 in
`crates/podvm-gate/src/main.rs` (any non-ASCII byte in a printed string
fails, comments exempt) with its plant case in `podvm-plant`:
a glyph planted in `run.rs` goes red naming `U+26D4` and T-1336.
The guard is the check plus the 352 experiment: a new glyph fails
the gate before it ships and fails the binary drive beside it.

# T-1337: Doctor, disk usage, and log tail for operators

**Source:** issue 38, beta.7 drive 2026-09-25 (no `doctor`, no `df`,
  `logs` without `--tail`); `references/carlbomsdata__winquick`
  `tree/src/main.rs:50` with `tree/src/facts.rs:125-180` (the shape
  to copy, not the content)
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

Three operator gaps found while driving beta.7. `podvm
probe` prints the measurement half (legs, verdicts,
refusals) and never the setup half: a QEMU too old for
migration, firmware present or absent, helper tools
present, image installed, disk free against the ceiling.
No `system df` sums stored, extracted and reclaimable
bytes, which operators on small stores need beside the
prune path. `logs -f` replays from the start on every
reconnect, because there is no `--tail N` (and later no
`--since`).

## Premise

Read on the lane-built binary 2026-09-25
(`experiments/results/triage-353.txt` clauses
`38-system-help` and `38-logs-help`): `system --help`
lists no doctor and no df, `logs --help` lists only
`-f|--follow`, and `probe --json` already carries every
leg a doctor would consume. `TODO/supervise.md`
already documents that `logs` has no `--tail`.

## Approach

Three small parity additions, each with its row and its
Prove through the shipped binary, and no spec change
beyond one row each. `podvm doctor` (or `probe --fix`)
reuses the machine legs with the T-1301 checks and prints
one fix line per missing piece, with the third-state
exits (0 ok, 1 problem, 2 could not run). `podvm system
df` (with image du rows) reports stored, extracted and
reclaimable bytes with the container gate applied, and
never exits non-zero for accounting alone. `logs --tail
N` (with `--since` as a second step) reads the same
captured file T-0605 owns, bounded like `-f`, with
byte-identical default output unchanged.

## Decision

One entry, three verbs in order doctor, df, tail, each
shippable alone. The doctor copies the reference's shape
(check lines with fix lines) and none of its content.
Out of scope: a log stream split (T-0605), a network check needing
a registry, any new exit-code meaning.

## Prove

`podvm doctor` on a kvm-less host exits 1 naming the
missing legs with one fix line each; `podvm system df`
sums to the store's own accounting; `podvm logs --tail 5`
prints the last five lines and `podvm logs` prints all
lines byte-identical to before.

## Done

**Done, 2026-09-26.** Three verbs in commit order tail, df,
doctor. Tail landed first: `logs --tail N`
(`--tail=N`, both in any position) prints the last N lines of the
same captured file, byte-identical default untouched, and `-f
--tail N` prints the tail then follows from the chained offset
instead of replaying the file. `podvm-supervise::tail_offset`
(pure, unit-pinned) with `follow_from` chaining the read length
past the printed slice, so no line is lost or repeated. A
non-count is a flag error at 125 naming the value. Prove through
the shipped binary (`experiments/364-qol.sh` tail clauses, exit
0, `experiments/results/qol.txt`): last five of ten exact,
plain logs byte-identical to a wide tail, `--tail 0` empty at
exit 0, non-count refused, `-f --tail 3` following to the end.
Doctor and df stay open below.

**Df, 2026-09-26.** The second verb landed: `podvm system df`
prints one row per image (repository, tag with `<none>` where
none, twelve-digit IMAGE ID, stored blob bytes beside extracted
rootfs bytes), the image and container counts, stored and
extracted totals with each blob billed once, and Reclaimable:
what `image prune` would free. The number is prune's own gate
chain read-only (`prune_candidates(false)`, the `referencing`
record gate, the `in_use` hold check) with
`Store::reclaimable_bytes` standing in for `delete`, so on a
quiet store it is the exact string prune prints. Accounting
never fails the verb: `Store::blob_bytes` counts a missing blob
as 0, `space::dir_bytes` walks without following symlinks,
dedupes hardlinked inodes and counts an unreadable entry as 0.
Only a gate failure (unopenable store, unanswerable lock, failed
listing) exits non-zero. Parity: `df` Native row with its `-h`
row, the `system` note no longer claims df missing (check 27
would refuse the stale claim), `rows_of` maps `system df`, the
`podvm-gate` mirror maps it too, `man` routes its help.
Prove through the shipped binary (`experiments/364-qol.sh`
df clauses, exit 0, `experiments/results/qol.txt`): debian rows
26.9 MiB stored beside 74.6 MiB rootfs, totals present with the
image count identical before and after, a digest-pulled alpine
dangling (`<none>`) reclaimable at 3.7 MiB with prune freeing
the exact same string and df reading 0 B after, `--bogus` at
125, `--help` at 0. Unit-pinned: `reclaimable_bytes` counts an
unshared blob once and only where no survivor needs it,
`dir_bytes` counts once and never follows, df help and bad
flags need no store, short IDs are twelve hex digits.
Two findings ride with it. First, the drive refuted this
entry's own assumption that an unnamed `import` dangles: it
records `imported:latest` through `Reference::parse`'s central
default (`layout.rs:378-384`, T-1320 Done), so the IMPORT_USAGE
sentence claiming "no tag" was corrected in place; the honest
dangling path is a digest pull (`reference.rs`: a digest with
no tag keeps tag None). Second, lane notes: bootstrap's docker
daemon does not come up in job containers (364 needs no
docker, so the job proceeds past it with zig present), one
release build failed after printing Finished with no error
captured, and `build-interpose.sh` failed its musl half once
with no error captured; each went green on the identical tree
on retry, and all three are recorded here rather than
explained away. CI went red on the df commit itself (plant
27b MISS: the shipped note moved out from under its sed) and
green on the plant retarget one commit later; the MISS line is
what T-1202 exists for. Doctor stays open
below.

⚠ Citation correction, read at file and line 2026-09-26: the
doctor shape lives at `tree/src/main.rs` (help text naming
`winquick doctor`) and `tree/src/facts.rs:125-180` (`Status`,
`Check`, `Doctor` with the ordered fix list, builder with
ok/note/fail, health agreeing with the problem list) - there is
no `tree/src/bin/` directory. The tree was read at one pass
([history/2026-09-11-reference-sweep.md](../docs/history/2026-09-11-reference-sweep.md)),
so only the shape travels, none of the content.

**Doctor, 2026-09-26.** The first verb landed last:
`podvm doctor` prints every machine leg as a check line, one
fix line per failed required leg, and the profile. Required
legs fail with fixes (install QEMU where the emulator or its
accelerator list does not answer; the failing call named with
its errno for the fsize and space legs); kvm and tun missing
alone are notes (TCG without hardware acceleration,
user-mode networking); a required leg never measured is
unmeasured and exits 2 rather than guessing a fix. A final
check compares the disk free at the store (or `.` with no
store) against the RLIMIT_FSIZE ceiling read by syscall:
below it fails with room-freeing fixes, infinity notes, an
unreadable limit or room notes where the legs already refuse.
Exits 0, 1, 2 in that precedence. No firmware, helper-tool or
image-presence checks: the tier boots `-kernel` directly and
the runtime consumes no helpers, so each would check what
nothing reads. The leg names and the leg renderer are public
from `podvm-probe::machine` rather than copied, so the
wording cannot drift. Top-level parity row with its `-h` row.
Prove through the shipped binary (`experiments/364-qol.sh`
doctor clauses, exit 0, `experiments/results/qol.txt`): exit
0 with profile tcg on the kvm-less lane, the kvm line and the
ceiling line present with no fix; PATH stripped of the
emulator exits 1 naming the emulator leg with its install-QEMU
fix; `--bogus` at 125, `--help` at 0. Unit-pinned: health
agrees with the problem list (fail carries exactly one fix,
unmeasured outranks failed), help and bad flags need no probe.
With all three verbs driven and 364 fully green, issue 38
closes below.

# T-1414: The no-chroot path returns 127 and 126

**Source:** issue 75; `crates/podvm/src/lifecycle/entry.rs:186`;
  `crates/podvm-probe/src/exit.rs:86`;
  `experiments/330-exit-codes.sh`
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

A missing command returns 125 on the userland rung. The
contract reserves 125 for podvm failing and 127 for not
found. Scripts branching on 127 misread the result.

## Premise

`decide_entry` (`lifecycle.rs:1746`) returns 125
unconditionally, including the unresolvable-payload arms
(`lifecycle.rs:1774`, `lifecycle.rs:1831`). `EXIT_NOT_FOUND`
exists with its case row (`exit.rs:86`) and the chroot path
emits it from the child. Nothing in
`crates/podvm/src` references `EXIT_NOT_FOUND` or
`EXIT_CANNOT_INVOKE` (measured by grep: zero hits), so the
userland path cannot produce 127 or 126 by construction.
`330` covers not-found only through the absolute-path
chroot case.

## Approach

Map `ResolveKind::Absent` to 127 and found-but-not-invocable
to 126 in the `no_chroot` arms. Add the bare-name trio to
`330` per rung.

## Decision

The exit code follows the payload status on every rung. The
rung never changes the code's meaning.

## Prove

`cargo test -p podvm` exits 0.
`sh experiments/330-exit-codes.sh` exits 0 with the userland
missing, not-invocable, and podvm-failure clauses.

## Correction

**Open 2026-09-30 (history).** Filed from issue 75. Extends [T-0802](cli.md),
whose proof ran on the chroot rung only.

## Done

**Done 2026-09-30.** The `no_chroot` arms map `ResolveKind::Absent`
to 127 and found-but-not-invocable to 126 (the T-0802 errno split);
genuine podvm failures stay 125. `cargo test -p podvm` exits 0
with the remapped arms pinned. The trio is driven two ways: the new
330 section 7 runs the bare-name userland missing, not-invocable, and
podvm-failure clauses (shape-probed green in-lane), and 356 clauses
7, 10, and 13 witness 127, 126, and 125 through the same exit-code
table on the fixture ([the drive](../experiments/results/no-chroot-rung.txt)).
Amendment in writing: full `330` exits 2 SKIP in this lane (no engine;
the drive gates on one at its head), so the userland trio is proven
through 356 plus unit until an engine lane re-drives section 7 whole.
The 330 drive itself gained a portability fix beside this entry: its
`set -o pipefail` line killed dash outright, so the option is now
gated on the shell name and `sh 330-exit-codes.sh` reaches the engine
check ([the SKIP run](../experiments/results/exit-codes-2026-09-30.txt)).

# T-1415: Strict classifies degradations on the userland rung

**Source:** issue 76; `crates/podvm/src/complete.rs:122`;
  [T-0804](cli.md)
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

`--strict` refuses every run where chroot is denied. The
five unavoidable dev-shim substitutions each count as a
degradation. The callers who want the gate most get
nothing.

## Premise

`strict_refusal` (`complete.rs:122`) pushes every
completion degradation and every step as a refusal reason
and refuses on the count. That is exactly what T-0804
specified before the userland rung existed. Its proof never
exercised `--strict` there.

## Approach

Classify degradations. Safety-relevant ones (no path
virtualization, host and libc mixing, escape) still refuse.
Substitution ones (dev shims) warn. Add `--strict=all`
preserving the current behavior. The refusal line names the
class.

## Decision

Kind decides, count no longer does. The current behavior
stays available under `--strict=all`.

## Prove

`cargo test -p podvm` exits 0. A tracked drive runs
`--strict public.ecr.aws/docker/library/alpine:3.20 echo hi`
clean on a chroot-denying fixture, still refuses a
path-virtualization defect, and `--strict=all` still refuses
the dev-shim run.

## Correction

**Open 2026-09-30 (history).** Filed from issue 76. Extends [T-0804](cli.md).

## Done

**Done 2026-09-30.** Strict refusal classifies by kind, not by count:
safety-relevant degradations (no path virtualization, host and libc
mixing, escape) still refuse, dev-shim substitutions warn, and
`--strict=all` preserves the old count-based behavior with the class
named on the refusal line. `cargo test -p podvm` exits 0 with
the class-aware tests. `sh experiments/356-no-chroot-rung.sh` exits 0
([the drive](../experiments/results/no-chroot-rung.txt)): `--strict`
runs the alpine payload clean on the fixture, refuses the
path-virtualization defect, and `--strict=all` refuses the dev-shim
run. This extends T-0804, whose proof never exercised `--strict` on
the userland rung.

# T-1416: Quiet runs and a verbose banner

**Source:** issues 77 and 79;
  `crates/podvm/src/complete.rs:57`;
  `crates/podvm/src/run/prepare.rs:213`; [T-0804](cli.md)
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

Every successful run prints the rung narration to stderr
with no per-run opt-out. Harnesses running hundreds of
commands cannot silence it. Issue 79 asks for the stronger
shape: quiet by default, full narration under `-v`, `-q` as
force-off.

## Premise

`banner_quiet` reads only the store config, never argv or
env (`complete.rs:57`). `run` and `exec` parse no `-q`,
`--quiet`, `-v`, or `--verbose` flag (measured by grep:
zero hits). The never-quiet-by-default test pins the
current shape (`complete.rs:515`). T-0804 decided the banner
cannot be set from a single run's command line.

## Approach

Implement the issue 79 shape: empty stderr on success at
default level, banner under `-v`, `-q` forces off, refusals
and payload stderr untouched. Record the reversed T-0804
decision in writing.

## Decision

Ruled 2026-09-30 by the operator: the issue 79 shape.
Quiet by default, banner under `-v`, `-q` forces off. The
default output change touches every user; refusals and
payload stderr stay untouched, so no safety information is
lost. Issues 77 and 79 both close here. This reverses the
T-0804 command-line rule in writing.

## Prove

`cargo test -p podvm` exits 0. A tracked drive shows
empty stderr on success, the banner under `-v`, silence
under `-q`, and a refused run printing at default level.

## Correction

**Open 2026-09-30 (history).** Filed from issues 77 and 79. Read the current
source before implementation.

## Done

**Done 2026-09-30.** The operator-ruled issue-79 shape: runs are
quiet by default (empty stderr on success), the banner prints under
`-v`/`--verbose`, `-q`/`--quiet` forces it off, and refusals and
payload stderr are untouched. `--verbose` is long-only: `-v` stays
docker's `--volume` refusal, and reclaiming it would turn a volume
refusal into a banner switch, so the parity rows say so in writing.
`cargo test -p podvm` exits 0 with the rewritten banner tests.
`sh experiments/356-no-chroot-rung.sh` exits 0
([the drive](../experiments/results/no-chroot-rung.txt)): clause 14
shows empty payload stdout with no banner line on either stream at
default, the banner under `--verbose`, silence under `-q`, and a
refused run printing at default. Limit stated beside the proof:
extraction progress still rides stderr through the extract side, so
the clause asserts banner-silence per stream, not total silence.
This reverses the T-0804 command-line rule in writing; issues 77 and
79 both close here.

# T-1417: Inspect carries the OCI config

**Source:** issue 82; `crates/podvm/src/images/inspect.rs:145`;
  `src/spec.rs` of `pod-oci` (PodUtils/podcrates);
  `crates/podvm-image/src/store.rs:127`; [T-1319](cli.md)
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

`inspect` returns only podvm's record. Image defaults
already applied at runtime, such as `Env`, are unreadable.
The docker `inspect` contract breaks for `Config.Env`,
`Cmd`, `Entrypoint`, `WorkingDir`, and `User`.

## Premise

`INSPECT_FIELDS` is a closed enum with no `Config` branch
(`images.rs:1728`). `inspect_fields` and `inspect_json`
have no `Config` arm (`images.rs:1789`, `images.rs:1824`).
The config is parsed as `RunConfig` (`oci.rs:141`), its
digest is stored on the record (`store.rs:127`), and the
blob is re-readable (`store.rs:479`).

## Approach

Read the config blob through the stored digest. Emit
`Config` with docker key names, null-safe where the image
omits a field. Keep the one-document contract from T-1319.

## Decision

`inspect` reports what the image declares and what podvm
applied, side by side. It never merges the two silently.

## Prove

`cargo test -p podvm` exits 0. A tracked drive matches
`.Config.Env` against the manifest and shows `Cmd`,
`Entrypoint`, `WorkingDir`, and `User` present.

## Correction

**Open 2026-09-30 (history).** Filed from issue 82. Read the current source
before implementation.

## Done

**Done 2026-09-30.** `inspect` reads the config blob through the
stored digest and emits a `Config` object with docker key names,
null-safe where the image omits a field, in both `--format` and the
JSON document, keeping the T-1319 one-document contract: declared and
applied side by side, never merged silently. `cargo test -p podvm`
exits 0 with the field-agreement and template tests.
`sh experiments/373-store-gates.sh` exits 0 with verdict
`STORE GATES HOLD` ([the drive](../experiments/results/store-gates.txt)):
clause 2 matches `.Config.Env` (PATH=) and `.Config.Cmd` (/bin/sh)
against the manifest and shows the `Config` object in the document.

# T-1630: The symlink-escape script is converted, and its deletion has a condition

**Source:** `refactor/recon-c.md:177`, the plan's row, read off disk
  2026-10-02
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

The experiment 85-completion-symlink-escape.sh (retired by T-1735) is converted
and its deletion is blocked on another task, so the tree
reads as an unfinished port with no owner and no
condition.

## Premise

The conversion is the two library tests the plan names in
the completion write module. The deletion condition is the
entry that writes those tests, named in the plan's row and
not yet a tracked entry, so it is recorded here rather than
cited as an id a reader cannot follow.

## Approach

Record the converted state and the deletion condition, and
name what clears it. Do not delete the script here: this
row is a record, and deleting it widens the unit past the
record.

## Decision

Record, not delete. The condition is another task's and a
deletion taken from under it loses its plant.

## Prove

`grep -n "85-completion-symlink-escape" TODO/cli.md` names
the converted tests and the work whose landing clears the
deletion.

## Correction

**Recorded 2026-10-02.** The experiment 85-completion-symlink-escape.sh (retired by T-1735)
stays on disk and is converted in the library. The script plants six
doors, five out of the rootfs and one legitimate internal link
(`85-completion-symlink-escape.sh:23`, `:105`): A `/etc/mtab` (`:25`), B
`/etc/resolv.conf` (`:26`), C `/etc/hosts` (`:27`), E `/etc/passwd`
(`:28`), D `/etc/ssl/certs` (`:29`), F `/etc/apt -> /var/aptreal` (`:30`).

The converted tests are the two in
`src/write.rs` of `pod-rootfs` (PodUtils/podcrates) `mod tests` that name the script's
clauses. `a_write_replaces_an_out_link_with_a_regular_file`
(`write.rs:752`) carries clauses A through E: the out-link is replaced by
a regular file inside the rootfs, so a later reader does not follow it
out, and the outside canary stays byte-identical (`write.rs:748`,
`:754`, `:766`). `a_write_follows_a_directory_link_that_stays_inside`
(`write.rs:779`) carries clause F, openSUSE's own shape: a directory link
that stays inside is followed and the drop-in lands at its target
(`write.rs:775`, `:781`, `:787`).

**The deletion condition, and what clears it.** The script is deletable
when the plan's library-test row lands. That row sits at
`refactor/recon-c.md:110`, and it reads
`Write the two library tests into src/write.rs of pod-rootfs (PodUtils/podcrates) mod
tests (:640)`. Its id is a plan id, not a tracked entry: no `TODO/*.md`
carries a heading for it. The only place that id appears in the tracked
tree is the two doc comments in `write.rs` (`:748`, `:775`) that name the
tests it owns. The plan's own row for this record is
`refactor/recon-c.md:177`, and it makes that row the clearing condition.

⛔ **The condition has not landed, and the tree disagrees with the plan's
wording.** The two tests are present and committed, so the library half of
the plan's row is done. The plan's conversion for this script is wider.
`refactor/01-audit/group-4.md:290` asks for a reachability
integration test in `crates/podvm/tests/`, to drive the four doors
through the shipped binary. The plan names a target file for it at
`group-4.md:294`. That file was never written: the directory git tracks
holds `curated_refusals.rs`, `detached_stdio.rs`, `qol.rs`, and
`store_gates.rs`, and no file of that name exists under `crates/`.
Two further library tests the plan names at `group-4.md:286` and `:288`,
`the_link_is_replaced_and_the_file_outside_is_untouched` and
`a_dangling_directory_link_is_refused_and_reported`, are also absent.

So the script is **partly converted**, and the deletion is blocked by
more than the plan's row states. The library doors are answered at
`write.rs`; the shipped-binary reach that the script's own header at
`:10-15` calls necessary is not, and that header's reason is that a
containment check right in the library and unreached by `podvm run` is
a check nobody has (`group-4.md:272-278`). Deleting the script now drops
the only drive of the reach path. The deletion clears when the plan's
library-test row and its reachability half land as tracked entries. Until
then this row is the record, and no entry deletes the script.

**Retired 2026-11-11.** T-1735 met the deletion condition: the reachability test `crates/podvm/tests/completion_reach.rs` drives the six doors through the shipped binary, and `pod-rootfs` at `v0.22.0` holds the dangling directory link (`a_write_through_a_symlinked_directory_is_refused`, `reach_tells_absent_from_a_link_inside_from_a_link_out`). The script is deleted.

## Done

**Done 2026-10-02.** Recorded the converted state of
the experiment 85-completion-symlink-escape.sh (retired by T-1735) and the condition that
clears its deletion. The six doors the script plants are carried by two
tests in `src/write.rs` of `pod-rootfs` (PodUtils/podcrates):
`a_write_replaces_an_out_link_with_a_regular_file` (`write.rs:752`) for
clauses A to E, and
`a_write_follows_a_directory_link_that_stays_inside` (`write.rs:779`)
for clause F. The premise that the plan's row at
`refactor/recon-c.md:110` is the whole conversion does not hold: the two
library tests named at `refactor/01-audit/group-4.md:286` and line 288 at `c36e0db672d2` are
absent, and the reachability integration test asked for at
`group-4.md:290` was never written. The record stands on that correction.
The script is only partly converted, and the deletion stays blocked
until the plan's library-test row and its reachability half land as
tracked entries. `grep -n "85-completion-symlink-escape" TODO/cli.md`
exits 0 and reports 6 matches.

# T-1649: A `#!` entrypoint needs an undocumented `--entrypoint`, and the refusal must name the way out

**Source:** issue 92; issue 114 section 3.3 and section 6 item 7;
  `crates/podvm/src/lifecycle/script.rs:105`;
  `src/memfd.rs` of `pod-enter` (PodUtils/podcrates);
  `crates/podvm/src/run/prepare.rs:240`;
  A-V-04 of PodUtils/podcrates#39
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

On a chroot-denied host this run exits 126:
`run node:alpine node -e 'console.log(1)'`. The entrypoint
`docker-entrypoint.sh` is a `#!` script, and its interpreter
resolves on the host root. The caller gave a command. The
way out, `--entrypoint node`, exists, and the refusal does
not name it, so a docker user cannot find it.

## Premise

`run.rs:1236` builds argv from the image Entrypoint and Cmd,
the caller's command and `--entrypoint`, by docker's rule.
The image script stays the program and the caller's words
become its arguments. `decide_entry` refuses a script at
`lifecycle.rs:1879`. The message (`memfd.rs:199`, T-1413)
names the path and the `#!` line but no remedy.

## Approach

Where the refused script is the image's own Entrypoint and
the caller gave a command, the refusal adds: retry with
`--entrypoint` followed by the caller's first word. For a
top-level `#!` payload, resolve the interpreter inside the
rootfs and run it on the loader family with the script path
as its argument. T-1646 does the same for a child.

## Decision

docker's argv rule stays: podvm does not drop the image
Entrypoint on its own. The refusal names the remedy. Where
the interpreter resolves inside the rootfs, the script runs
and no refusal prints.

## Prove

`cargo test -p podvm` exits 0 with a test: the script
refusal for an image Entrypoint plus a caller command
contains `--entrypoint` and the caller's first word.
`sh experiments/356-no-chroot-rung.sh` exits 0 with clause 13
changed: a `#!/bin/sh` script whose interpreter is in the
image runs at 0, and the node image run with a caller
command either reaches the payload or refuses naming
`--entrypoint`.

## Correction

**Filed 2026-11-06.** Quoted from issue 92 and its comments, measured on
release 0.1.0-beta.12 on the errand host:

```text
$ podvm run node:alpine node -e 'console.log(1)'
podvm run: ... the payload .../rootfs/usr/local/bin/docker-entrypoint.sh
is a #! script (#!/bin/sh), whose interpreter path resolves on the host
root without a chroot (TODO/enter.md T-1413)                  [exit 126]
$ podvm run --entrypoint node node:alpine -e 'console.log(1)'
... node is 149234536 bytes, over the 134217728-byte ceiling  [exit 125]
on a noexec mount, a #! script run from a memfd fd:
$ /state/home/noexec-test/t.sh
bash: /state/home/noexec-test/t.sh: /bin/sh: bad interpreter: Permission denied
$ /tmp/sandhome-memexec /state/home/noexec-test/t.sh
HI
```

**Amended 2026-11-09.** For T-1649, the ask A-V-04 of PodUtils/podcrates#39 (COORD-015,
a message from a peer session) wants a Node CI job to run from an OCI image
with no root. This entry is one step of that chain: the entrypoint of the
node image is a `#!` script (T-1661). Its clauses do not change. T-1646
holds the end-to-end clause.

## Done

**Done 2026-11-10.** For T-1649, the last clause of the partial record below is run. Experiment 356 exits 0 in full on 2026-11-10 ([the run](../experiments/results/no-chroot-rung.txt); T-1648 in `TODO/enter.md` records its inputs).

**Partial, 2026-11-10.** On the no-chroot path `decide_entry` follows
a `#!` payload through `script::follow` (`lifecycle/script.rs`): it reads
the `#!` line as the kernel does, resolves the interpreter inside the
rootfs (four levels), and runs the kernel's argv `interp [arg] script
args` on the family of the interpreter. An interpreter outside the image
refuses at 126, never on the host. Where the image Entrypoint is the
refused script and the caller gave a command, the refusal adds "retry
with `--entrypoint <first word>`". Both `exec` paths apply the
interposer after the decision and run the same argv. `cargo test
--workspace` exits 0 (989 passed) with
`an_entrypoint_script_refusal_names_the_entrypoint_flag`. [The drive](../experiments/results/script-entry-1649.txt):
`run node:22-alpine node -e 'console.log(1)'` prints 1 at 0 on the
chroot-denying fixture; an image without `/bin/sh` refuses at 126 with
the retry line. Clause 13 of experiment 356 holds it. Remaining: one full run of the committed `sh experiments/356-no-chroot-rung.sh` (its pulls from `public.ecr.aws` answered HTTP 429 on 2026-11-09 and 2026-11-10; a copy with `mirror.gcr.io` images passed each step of the clause).

# T-1650: `--strict` does not refuse the userland grandchild limit, while `--strict=all` refuses every run

**Source:** issue 93; issue 114 section 3.7 and section 6 item 8;
  `crates/podvm/src/complete/strict.rs:129`;
  `crates/podvm/src/complete/strict.rs:174`;
  `crates/podvm/src/lifecycle/entry.rs:451`; [T-1415](cli.md)
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

No strictness level means "refuse a rung that cannot run
this command". `run --strict` of `sh -c '/bin/ls /'` warns,
then the shell fails `not found` at 127. `run --strict=all`
of `/bin/echo hi` refuses at 125 over five substitutions: the
namespace share and `dev/null`, `zero`, `random`, `urandom`.

## Premise

`classify_strict` (`complete.rs:251`) has two kinds, safety
and substitution. Where chroot is denied the userland rung
is a substitution (`complete.rs:296`), by T-1415's decision.
No reason names a capability gap of the selected family. The
exec gap appears only in the banner (`lifecycle.rs:1984`).

## Approach

Add a third kind, capability, for the gaps of the selected
family: a dynamic grandchild cannot exec (T-1646), a guest
object cannot load (T-1645), a relative path cannot resolve
(T-1643), a static payload cannot be reached (T-1648). A gap
leaves the list in the change that fixes it. `--strict`
refuses on a capability gap the payload will hit: a shell
given `-c` or a script runs children. Where podvm cannot
tell, it warns. The refusal names the gap and a rung that
runs the command, once T-1651 or T-1652 provides one.
`--strict=all` keeps its rule for substitutions.

## Decision

T-1415 stays: the userland rung alone is a warning where no
better rung exists. A gap that decides whether the command
can run at all is safety-relevant, and `--strict` refuses
it.

## Prove

`cargo test -p podvm` exits 0 with `classify_strict`
tests for the capability kind. `sh experiments/356-no-chroot-rung.sh`
exits 0 with a strict clause on the fixture: `run --strict`
of `sh -c '/bin/ls /'` exits 125 naming the exec gap, or 0
with the listing once T-1646 is done, and `run --strict` of
`/bin/echo hi` exits 0.

## Correction

**Filed 2026-11-06.** Quoted from issue 93, measured on release
0.1.0-beta.12 on the errand host with the exit codes read unpiped:

```text
$ podvm run --strict alpine:3.20 /bin/sh -c '/bin/ls /'
podvm run: --strict warning [substitution]: unchanged dev/random ...
sh: /bin/ls: not found
[exit 127]                       # strict did not refuse the run
$ podvm run --strict=all alpine:3.20 /bin/echo hi
... --strict=all refused ... [substitution] unchanged dev/zero ...
[exit 125]                       # refuses a run that would have worked
```

## Done

**Done 2026-11-10.** For T-1650, the last clause of the partial record below is run. Experiment 356 exits 0 in full on 2026-11-10 ([the run](../experiments/results/no-chroot-rung.txt); T-1648 in `TODO/enter.md` records its inputs).

**Partial, 2026-11-10.** `--strict` knows a third kind, a capability gap
of the loader family (`complete/capability.rs`). The list holds what is
true now, each gap with its entry: the routes T-1646 does not take
(`fexecve`, `execveat` with flags, `system()` and `popen()`, a foreign
child ELF; podvm cannot tell, so a warning), a static child on the host
root (T-1652; refused where a shell `-c` string or an entrypoint
argument names a static ELF of the image), and the raw `statx` of
libuv (T-1697; refused for npm, npx, yarn, pnpm, corepack and node given
a script). A test fails while a listed entry is `done`. `--strict=all`
keeps its rule. `cargo test --workspace` exits 0 with
`strict_refuses_a_capability_gap_that_the_payload_hits`. [The drive](../experiments/results/strict-capability-1650.txt):
issue 93's `--strict sh -c '/bin/ls /'` now runs at 0 (T-1646 routes the
grandchild), `--strict npm --version` refuses at 125 naming T-1697, and
`--strict=all /bin/echo hi` refuses at 125. Clause 24 of experiment 356
holds it. Remaining: one full run of the committed `sh experiments/356-no-chroot-rung.sh` (its pulls from `public.ecr.aws` answered HTTP 429 on 2026-11-09 and 2026-11-10; a copy with `mirror.gcr.io` images passed each step of the clause).

# T-1654: Profiles: strict TOML recipes with `extends` and `-s` overrides

**Source:** issue 166; #193; the owner's ruling of 2026-11-06
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

podvm has the docker and podman command line and a tier flag,
but no recipe layer. A caller cannot name a sandbox shape once
and run it again. sand-net ran 43 shapes from TOML recipes, and
each command line ran unchanged in every shape.

## Premise

The parity table is the only description of what `run`
accepts (`crates/podvm/src/parity.rs:209-277`). `--podvm-tier`
takes `machine` or `chroot` (`crates/podvm/src/tier.rs:22`).
Resource flags refuse by name (`parity.rs:341`, T-0804). The
identity calls are virtualised (T-0711, `parity.rs:338`). No
source reads a profile file, and no verb lists one.

## Approach

Add `podvm profile list` and `podvm profile show NAME`, and
`--profile NAME` on `run`. A profile is TOML with the tables
`fs`, `limits`, `net` and `env.set`. `extends` merges the
child's tables over the parent's. `-s key=value` sets one leaf
and repeats; the value parses as TOML and falls back to a
string. Built-in profiles live in the binary; user profiles
live under the XDG config directory. Map `fs.backend` to the
tier, `fs.user` to the identity of T-0711, `fs.wrap` to an
entrypoint prefix, and `limits.file_max` to `RLIMIT_FSIZE`.
`limits.memory` and `limits.cpus` keep the T-0804 refusal on a
rootfs tier and become guest RAM and vCPUs on the machine tier.

## Decision

An unknown key and a wrong type are errors that name the key:
"a misspelt key that is silently ignored leaves a cage looser
than the recipe says" (issue 166). A profile that names a
mechanism the probe reports absent refuses with the probe's
reason, at load time where the host is known, else at run
time. `--strict` keeps its meaning. On a host with no mount,
`/workspace` and `/state` are path-map entries (T-1653,
T-1652), not bind mounts.

## Prove

`cargo test -p podvm` exits 0 with tests: an unknown key and a
wrong type each refuse and name the key, a planted misspelt
key is refused, and `extends` plus `-s` give the expected
effective profile. `sh experiments/410-profiles.sh` exits 0:
`podvm profile show NAME -s k=v` prints the effective profile,
a profile that asks for an absent tier refuses with the
probe's reason, `sh -c 'pwd; ls /workspace'` answers the same
in every built-in profile that places `/workspace`, and
`limits.memory` refuses by name on a rootfs tier.

## Correction

**Filed 2026-11-06.** The facts below are quoted from issue 166, so the
entry stands if GitHub hides the issue. sand-net is the 0BSD tool that
issue 193 describes; its source is deleted.

```text
tables:   fs (backend, profile, read, write, execute, path_extra, disk_tmp,
          as_root, image, runtime, user, wrap, persist, rw_root),
          limits (file_max, tmp_size, shm_size, memory, cpus, pids),
          net (mode, ports, allow, auth, resolv, netns), env.set
defaults: backend bailey, net.mode broker, ports [443], tmp 256m, shm 250m,
          file_max 1g
-s 'net.ports=[80,443]'   -> a list (parsed as TOML)
-s net.mode=open          -> a string (TOML parse failed)
validation: broker and proxy-net need bailey; gvisor, bwrap, landrun take
          none, open, netns; microvm none and netns; ports 1 to 65535
F30: landrun has no mount namespace, so /workspace did not exist and
          `sand run landrun-none -- sh /workspace/probe.sh` failed
F24: a 0700 project made a rootless keep-id container fail to stat it
```

## Done

**Done 2026-11-11.** `cargo test -p podvm` exits 0 with the tests of
`crates/podvm/src/profile/tests.rs`: `an_unknown_key_refuses_and_names_the_key`,
`a_wrong_type_refuses_and_names_the_key`, `a_planted_misspelt_key_is_refused`
and `extends_and_s_give_the_effective_profile`, beside the cycle of
`extends`, each built-in profile, and `limits.memory` and `limits.cpus` on a
rootfs tier. `PODVM_410_MIRROR=1 sh experiments/410-profiles.sh` exits 0
(`experiments/results/profiles.txt`), each of its eight clauses:

| clause | reading |
| --- | --- |
| `profile list` | exit 0, the five built-in profiles |
| `profile show workspace -s fs.user=1000 -s limits.file_max="1g"` | `user = 1000`, `file_max = "1g"`, and the flags `--user=1000` and `--ulimit=fsize=1073741824` |
| an absent tier | `--profile incus`: exit 125, "no incusd answers"; `--profile machine` with `PODVM_MACHINE_ACCEL=kvm`: exit 125, "/dev/kvm does not open" |
| `sh -c 'pwd; ls /workspace'` | `/workspace` and `probe.txt` in workspace, readonly (on the chroot-denying fixture) and machine (a TCG guest) |
| `limits.memory` on a rootfs tier | exit 125, "`limits.memory` needs fs.backend = \"machine\"" |
| a misspelt key of a user profile | exit 125, "unknown key `fs.read_onyl`", before the pull |
| a user profile that extends `workspace` | its `env.set` reaches the command; `-s env.set.GREETING=...` overrides it |
| `-s` without `--profile` | exit 125 |

What podvm takes of issue 166, and what it leaves:

* The tables are podvm's own: `fs` (`backend`, `user`, `wrap`,
  `read_only`, `workspace`, `workdir`, `volumes`, `tmpfs`), `limits`
  (`file_max`, `memory`, `cpus`, `timeout`), `net` (`mode`) and
  `env.set`. A key of sand-net that has no mechanism in podvm is not
  accepted: it is an unknown key that names the keys of its table, which
  is the rule of the Decision. `net.mode` takes `host` only until the
  network entries T-1662 to T-1665 add the other modes.
* A profile becomes `run` flags that the one parser of `run` reads
  (`podvm profile show` prints them), so a profile can do nothing that a
  flag cannot, and a flag of the command line wins over the profile.
  `fs.backend` is `--podvm-tier`; `fs.workspace` is `-v HOST:/workspace`,
  a path-map entry of the loader family (T-1653) and a copy on the machine
  tier; `limits.file_max` is `--ulimit=fsize`; `limits.memory` and
  `limits.cpus` are `--podvm-mem` and the new `--podvm-cpus` on the
  machine tier and refuse on a rootfs tier.
* `--podvm-cpus` gives `-smp`; a guest of more than one CPU keeps ACPI,
  because with `acpi=off` the kernel saw one CPU (measured: `nproc` 1,
  then 2).
* User profiles are `$XDG_CONFIG_HOME/podvm/profiles/NAME.toml` (else
  `~/.config/podvm/profiles`); a user file takes the place of a built-in
  profile of the same name. A name takes letters, digits, `-`, `_` and
  `.` only.
* T-1728 came from clause 4: the machine tier gave the command a terminal,
  and `ls` coloured its output.

# T-1655: The sandbox hardening line: each `run` flag works on the tier or refuses by name

**Source:** issue 167; #193; the owner's ruling of 2026-11-06;
  A-V-07, G-12, G-06 of PodUtils/podcrates#39
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

sand-net ran podman and docker with one fixed hardening line.
podvm refuses most of that line with status None, so the same
command cannot run under podvm. Some of the refused flags have
an unprivileged equivalent that podvm does not use.

## Premise

The parity table refuses `--read-only`
(`crates/podvm/src/parity.rs:257`), `--tmpfs`
(`crates/podvm/src/parity.rs:259`), `--ulimit`
(`crates/podvm/src/parity.rs:274`), `--cap-add, --cap-drop`
(`crates/podvm/src/parity.rs:227`), `--security-opt`
(`crates/podvm/src/parity.rs:278`), `--runtime`
(`crates/podvm/src/parity.rs:277`) and `--userns`
(`crates/podvm/src/parity.rs:275`). `-u, --user` is Degraded
through the interposer identity
(`crates/podvm/src/parity.rs:225`). `setrlimit`,
`PR_SET_NO_NEW_PRIVS` and a seccomp filter need no privilege;
the probe already sets `PR_SET_NO_NEW_PRIVS` in a child
(`pod_hostprobe::probes`).

## Approach

Write an experiment that runs the sand-net line through
`podvm run` and records each flag as passed or refused by
name. Then implement the unprivileged equivalents. `--ulimit
fsize` calls `setrlimit` before the exec. `--read-only` makes
a write outside the named writable paths fail with `EROFS` in
the interposer and in the T-1652 path layer. `--cap-drop ALL`
and `--security-opt no-new-privileges` set
`PR_SET_NO_NEW_PRIVS`. `--tmpfs` with a size becomes a store
directory under a size check. `--memory`, `--cpus` and
`--pids-limit` keep the T-0804 refusal on a rootfs tier and
set guest resources on the machine tier. Each parity row moves
with its change.

## Decision

A flag works on the selected tier or refuses with a reason;
nothing in between. A flag that a path layer enforces is
Degraded, and its note says which layer, because the
interposer is not a boundary. `--userns keep-id` stays None:
there is no user namespace, and identity is virtualised, not
mapped. An image record carries its input digest, not a
timestamp (F33).

## Prove

`cargo test -p podvm` exits 0 with parity tests for each
changed row. `sh experiments/411-hardening-line.sh` exits 0 on
a chroot-denied fixture: every flag of the line passes or
refuses by name, `--read-only` gives `EROFS` for a write to `/`
while `/workspace` and `/tmp` stay writable, `--user 993:990`
reports 993 from `id -u` and writes the project, a write past
`--ulimit fsize` fails with `EFBIG`, and `--memory 128m`
refuses by name on a rootfs tier, `--ulimit nofile=64` shows in
`ulimit -n` in the payload, and `--timeout 2` on `sh -c 'sleep 100 &
wait'` ends the whole tree, with each child gone, within 60 s.

## Correction

**Filed 2026-11-06.** Quoted from issue 167. The host was Debian 13 in an
unprivileged Incus container, podman 5.4.2, docker 26.1.5, with egress
only through a loopback HTTP proxy:

```text
run --rm --cap-drop ALL --security-opt no-new-privileges --read-only
  --tmpfs /tmp:rw,nosuid,nodev,size=N --tmpfs /dev/shm:rw,nosuid,nodev,size=N
  --ulimit fsize=N -v PROJECT:/workspace -v STATE:/state
  -v RESOLV:/etc/resolv.conf:ro -w /workspace --network none|host|pasta|slirp4netns
  --http-proxy=false --userns keep-id[:uid=U,gid=G] --entrypoint CMD IMAGE ARGS
F13: rootless podman refused every cgroup limit ("rootless needs no limits +
     no cgrouppath when no permission is granted for cgroups")
F28: --user U:G without a mapping made the project read-only for 993, 1000, 0
F26: pasta printed --version and then failed "Couldn't set IPv4 route(s) in
     guest: Invalid argument" beside a linkdown route
F33: a cache-hit rebuild keeps Created, so a stale image looked current
probe matrix vs the bailey baseline: podman-none 307 same / 92 differ,
     docker-none 305 / 86, most in fs (54)
```

**Amended 2026-11-09.** The asks A-V-07, G-12 and G-06 of
PodUtils/podcrates#39 (COORD-015, a message from a peer session) add four
clauses. First, `--ulimit` takes `nofile`, `nproc`, `cpu`, `as`, `core` and
`fsize`, each set with `setrlimit` before the exec. A name that the host
denies refuses by name. Second, `--timeout SECONDS` (podman's spelling) ends
the whole process tree of the payload, with SIGTERM and then SIGKILL, and it
reaches a child that left the process group. Third, the run measures the
peak resident set and the CPU time of the tree from `wait4` and gives them
to the report of T-1695. Fourth, a run that ended by timeout or by `stop` is
gone within 60 s: its record and its store directory are removed (G-12). The
limits come from one source, the profile of T-1654, and the flags amend it.
The row of `--ulimit` in the parity table moves with the change.

**Amended 2026-11-10, for podrunner.** The podrunner design review (the
owner's design review of PodUtils/podcrates#47; the ruling "podrunner",
2026-11-10; SPEC section 10.4, its measurements M1 and M2) adds four clauses.
First, the mechanism of the `--timeout` clause and of the 60 s clause is
T-1708 (the launcher as a subreaper); this entry takes the flags. Second,
`--ulimit fsize` below 2 TiB kills a .NET payload that runs with the
default `DOTNET_EnableWriteXorExecute`: the runtime calls `ftruncate` on a
memfd with 2 TiB, then gets SIGXFSZ and exits 153 (M1: under 20 GiB, 1
GiB, 128 MiB and 1 MiB). The parity note of `--ulimit` and the profiles of
T-1654 say so, and the experiment adds a .NET case (T-1706). Third, the
read-only layer serves a `:ro` volume beside `:rw` volumes and `:rw`
volumes nested in a `:rw` volume, as the runner's job-container table
needs (`/__e` read-only beside `/__w` and `/__w/_temp`, T-1711); the Prove
adds that table. Fourth, the Premise cited parity lines that moved; they
are corrected in place.

**Amended 2026-11-11.** `Plan` of `pod-enter` has no field for a resource
limit or for `no_new_privs` at `v0.15.0`, and podvm cannot set either in
its own process before the fork (an `fsize` limit would bind podvm's own
writes, and `PR_SET_NO_NEW_PRIVS` cannot be undone). The child-side part
(`Plan::limits`, `Plan::no_new_privs`, set after the `chdir` and before
the exec in each entry, a refused call named by its step) is asked of
podcrates by COORD-027 (issue 245). The `--timeout` clause waits for
T-1708 (podcrates podcrates@T-162). The parts in podvm alone: experiment 411, the
parse and the parity rows of each flag, the `--read-only` layer of the
interposer with the `:ro` volumes, and `--tmpfs` as a store directory
under a size check.

## Done

**Done 2026-11-11.** Each flag of the line works on the rung that podvm
enters or refuses by name; the partial records below give each part:
`--timeout` (the wall bound), `--ulimit` and `--security-opt
no-new-privileges` (podcrates `v0.17.0`), `--cap-drop ALL`, the read-only
layer of `--read-only` and `:ro`, and `--tmpfs` (a directory of a
foreground run; a detached run refuses it by name). `--network`,
`--userns`, `--memory`, `--cpus` and `--pids-limit` refuse by name. The
Prove, on the cloud host, 2026-11-11: `cargo test --workspace` exits 0
with the parse and parity tests of each changed row, and the interposer
tests (75) with the read-only layer and the job-container table of the
runner (`/__e` read-only beside `/__w` and `/__w/_temp`).
`PODVM_411_MIRROR=1 sh experiments/411-hardening-line.sh` exits 0 on the
chroot-denied fixture ([the run](../experiments/results/hardening-line.txt)):
each flag alone works or refuses by name; the line gives `EROFS` for a
write to `/` while `/workspace` and `/tmp` take writes, `EFBIG` past
`--ulimit fsize`, and `NoNewPrivs: 1` in the payload; `--user 993:990`
prints 993 and writes the project; `--memory 128m` refuses by name;
`--ulimit nofile=64` shows in `ulimit -n`; `--timeout 2` ends `sh -c
'sleep N & wait'` in 2 s with no child left. Two clauses of the
amendments ride with their own entries: the .NET case with SIGXFSZ under
a small `fsize` is part of T-1706 (the help and the row of `--ulimit`
name it), and the container-hook table of the runner is T-1711. The
measures of the end (peak resident set, CPU) are in `.End` (T-1708) for
the report of T-1695.

**Partial, 2026-11-11.** `--timeout SECONDS` works (podman's spelling,
whole seconds over 0): a detached run sets the wall bound of its launcher
(`set_wall` of `pod-supervise` v0.16.0), and a foreground run arms a timer
thread that kills each descendant of podvm with SIGKILL at the bound
(`crates/podvm/src/run/wall.rs`); the end reads `wall`, and the parity row
is Native. Drive on the cloud host, 2026-11-11, the pinned alpine digest:
a foreground `run --rm --timeout 2` of `sh -c 'sleep N & sleep M & wait'`
ends at 2 s with 137 and leaves no process; the same under `run -d` reads
`exited wall 2001 0` in `inspect --format '{{.State}} {{.End.Reason}}
{{.End.RunMs}} {{.End.Residual}}'`; `--timeout 0` exits 125.
`cargo test -p podvm` exits 0 with `the_timeout_takes_whole_seconds_over_zero`.
`--ulimit` and `--security-opt no-new-privileges` work since podvm takes
podcrates `v0.17.0` (`4da8fb3`, its podcrates@T-176, PodUtils/podcrates#58):
`podvm_enter::ulimit` reads docker's `NAME=SOFT[:HARD]` (`-1` for no
limit), the run puts the limits and the bit in `Plan::limits` and
`Plan::no_new_privs`, and a detached run keeps them in its record
(`Detail::hardening`) for the launcher. Each other `--security-opt` is
refused by name. Drive on the cloud host, 2026-11-11, the pinned alpine
digest: `--ulimit nofile=64` reads 64 from `ulimit -n` in a foreground run
on the namespace rung and on the chroot-denied fixture (userland), and 77
in a detached run; with `--ulimit fsize=1024` and SIGXFSZ ignored, `dd` of
4096 bytes fails with "File too large" on both rungs; the payload of a
detached run with `--security-opt no-new-privileges` has `NoNewPrivs: 1`
and 0 without it (namespace rung; the fixture sets the bit for its own
filter); `--ulimit nofile=99999999:99999999` refuses with
`setrlimit(RLIMIT_NOFILE): EPERM`. `cargo test -p podvm -p podvm-enter`
exits 0 with `a_ulimit_reads_as_docker_writes_it` and
`the_limits_of_the_hardening_line_parse`; experiment 355 and
`curated_refusals` refuse 38 flags now. `--cap-drop ALL` sets the same
bit (row Degraded: podvm does not change the capability sets), a named
capability and `--cap-add` are refused by name (`cap_drop` in
`crates/podvm/src/run/parse/values.rs`). `--memory`, `--cpus` and
`--pids-limit` stay refused by name on a rootfs tier. The read-only layer
works: `PODVM_RO` (`ro:PREFIX`/`rw:PREFIX`, the longest prefix decides)
makes the interposer answer `EROFS` for a write-class call, an `open` that
writes and an `fopen` mode that writes under a read-only guest path
(`crates/podvm-interpose/src/map/readonly.rs`); `--read-only` gives
`ro:/` with `rw:/dev` and an `rw:` entry for each writable volume, and a
`-v HOST:GUEST:ro` volume gives `ro:GUEST` (`read_only_env` in
`crates/podvm/src/lifecycle/volume.rs`). Each entry with no interposer
table refuses both by name; the rows are Degraded, because a raw system
call passes. Interposer tests: 75 passed, with
`a_write_under_a_read_only_prefix_answers_erofs`; experiment 356 clauses
26 and 30 drive both. Remaining:
`--tmpfs`, the guest resources of the machine tier (T-1656), the report of
T-1695, and experiment 411.

# T-1659: Provider shapes and bare userlands as built-in profiles

**Source:** issue 172; #193; the owner's ruling of 2026-11-06
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

A caller cannot run a tool in the shape of its production
host: the provider's user, limits and variables. sand-net had
seven such shapes. podvm pulls each image, and has no profile
to put the shape around it.

## Premise

Profiles arrive with T-1654. The identity calls are virtualised
(T-0711), so `id -u` can answer 993 while the real owner of the
project stays the caller. Resource flags refuse by name on a
rootfs tier (`crates/podvm/src/parity.rs:228`, T-0804). The
Lambda and Vercel images are glibc, which the rootfs tier
declines today (T-1644).

## Approach

Ship built-in profiles: `lambda-al2023`, `cloudflare-sandbox`,
`vercel-sandbox`, `busybox-bare`, `distroless-static` and
`node-shell`, each with the user, environment and limits of
issue 172. Memory and pids limits run on the machine tier or
refuse by name. A read-only root and a sized `/tmp` use the
T-1655 path layer. Each profile prints what it does not
model. A profile that needs a missing tool, curl for example,
detects it and says so.

## Decision

A shape is a profile, not a tier. podvm never infers success
from a zero exit of a pipeline: `curl ... | sh` with no curl
exits 0 and installs nothing. `RLIMIT_NPROC` and
`RLIMIT_FSIZE` are partial stand-ins and the profile labels
them so. The Alpine and busybox shapes come first; the glibc
shapes follow T-1644.

## Prove

`cargo test -p podvm` exits 0 with a test that every built-in
profile loads and lists what it leaves out.
`sh experiments/415-provider-shapes.sh` exits 0: the
`lambda-al2023` profile prints 993 for `id -u`, prints
`AWS_LAMBDA_FUNCTION_NAME`, gives a read-only error for
`touch /x` and leaves the project writable; `busybox-bare`
runs `wget`; `distroless-static` runs a static binary and
refuses `sh -c true` by name; the memory limit refuses by name
on a rootfs tier.

## Correction

**Filed 2026-11-06.** Quoted from issue 172:

```text
lambda-al2023  public.ecr.aws/lambda/provided:al2023  user 993:990, memory 128m,
               /tmp 512m, pids 1024, read-only root, AWS_LAMBDA_FUNCTION_NAME,
               AWS_REGION=us-east-1, LAMBDA_TASK_ROOT=/var/task, TZ=:UTC
vercel-sandbox amazonlinux:2023, user 1000:1000, USER=LOGNAME=vercel-sandbox
busybox-bare   busybox:musl; wget prints "TLS certificate validation not
               implemented", and expired, self-signed and wrong-host
               certificates all exit 0
distroless     gcr.io/distroless/static-debian12; `sh -c true` fails to start,
               a static binary placed in the project runs
install by `curl -fsSL URL | sh`: node-shell, cloudflare-sandbox and
               busybox-bare had no curl, and the pipeline exited 0 with
               nothing installed
```

## Done

**Done 2026-11-11.** The last clause, `lambda-al2023`, runs. podcrates
`v0.24.0` applies a layer whose root entry has an empty name (`pod-extract`,
`safety::is_root_entry`, the answer to COORD-042, issue 261), and podvm
takes the tag (T-1679). The run then met the image's entrypoint,
`/lambda-entrypoint.sh`, which wants a handler name: that script is
Lambda's invocation protocol, which the profile leaves out. A new key
`fs.entrypoint` gives `run --entrypoint=VALUE`, and `lambda-al2023` sets it
to `""`, so the command runs as the program
(`crates/podvm/src/profile/model.rs`). `PODVM_415_MIRROR=1 sh
experiments/415-provider-shapes.sh` exits 0 on the cloud host: clause 1
prints 993 for `id -u` and `fn=podvm`, `touch /x` fails with "Read-only
file system", and the project is writable; clauses 2 to 7 hold.
`cargo test -p podvm` exits 0 with
`a_provider_shape_names_its_image_and_its_identity`, which now asserts the
cleared entrypoint.

**Partial 2026-11-11.** `cargo test -p podvm` exits 0 with
`each_built_in_profile_checks_and_gives_its_flags` (each built-in profile
loads and lists what it leaves out), `a_provider_shape_names_its_image_and_its_identity`
and `a_profile_with_an_image_takes_the_words_as_the_command`.
`PODVM_415_MIRROR=1 sh experiments/415-provider-shapes.sh` exits 0 on the
chroot-denying fixture (`experiments/results/provider-shapes.txt`):
`busybox-bare` has `wget`; `distroless-static` refuses `sh -c true` by
name (exit 127) and runs a static program of the project; `vercel-sandbox`
(the glibc amazonlinux:2023) prints 1000 and `USER=vercel-sandbox`;
`cloudflare-sandbox` answers `touch /x` with "Read-only file system" and
leaves the project writable; `-s limits.memory=128m` and `-s
'needs=["curl"]'` refuse by name (exit 125); each of the eleven built-in
profiles lists what it leaves out.

The parts of the build: a profile names its image (`fs.image`), and each
positional word of the command line is then the command; `--` ends
podvm's flags; `leaves_out` and `needs` are top-level keys; `needs`
refuses a run whose image lacks a program on its PATH, so `curl ... | sh`
is never trusted to an exit code. A static program in a volume now takes
the native-static rung (its guest path maps back through the volume).

Remaining clause: `lambda-al2023`. `pod-extract` refuses a layer of
`public.ecr.aws/lambda/provided:al2023` whose root directory entry has an
empty name; COORD-042 (issue 261) asks podcrates for the fix of that
frozen code. The clause runs again with the tag that has it.

# T-1660: `podvm notebook`: Jupyter and marimo cycles that keep one directory

**Source:** issue 174; #193; the owner's ruling of 2026-11-06
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

The owner names notebooks in the scope. podvm has no verb that
runs a notebook, and no model of a hosted session that wipes
its root on restart and keeps one directory.

## Premise

`run --rm` starts from the stored rootfs, so a fresh root for
each cycle costs nothing. A kept directory needs a volume,
which a host with no mount cannot give (T-1653); `cp` copies
in and out (T-1323, `crates/podvm/src/parity.rs:155`). The
supervisor holds one pidfd for the direct child
(`pod_supervise::launcher` of PodUtils/podcrates, T-0601) and
starts a session (`setsid` in the same launcher). A Jupyter kernel is a
grandchild, which T-1646 must reach. python:3.13-slim is
glibc (T-1644).

## Approach

Add `podvm notebook NB --persist DIR [--cycles N] [--kill-after
S] [--restart-kernel-after CELL]`. Each cycle is a new
container with a read-only root, a `/workspace` that holds
only the notebook, a new kernel and `DIR` at `/persist`. Print
each output line as `[N] text` and exit 1 when a cell raised.
`--kill-after` ends the cycle with 143 and kills the whole
process tree through the session. A `.py` notebook runs
through `marimo export html`. Use an Alpine Python image
until T-1644 admits glibc.

## Decision

The kept directory is the only state that crosses a cycle.
Two concurrent notebooks share the host network on a rootfs
tier, so each picks its own loopback ports; the banner says
the ports are not private. A failed `!` line does not raise,
so the verb does not report it as a failure.

## Prove

`cargo test -p podvm` exits 0 with tests for the argument
parse and the `[N]` line format.
`sh experiments/416-notebook-cycles.sh` exits 0: three cycles
keep only the `--persist` content, `--restart-kernel-after 1`
loses variables and keeps `/persist`, `--kill-after 5` on a
sleeping cell exits 143 and leaves no process, and a marimo
file exports to HTML.

## Correction

**Filed 2026-11-06.** Quoted from issue 174:

```text
jupyter cage:  jupyter nbconvert --to notebook --execute --stdout --log-level=ERROR NB
marimo cage:   marimo export html --no-include-code NB.py
sand notebook NB --persist DIR [--cycles N] [--lab LAB] [--kill-after S]
               [--restart-kernel-after CELL]... [--cage C]
NotebookCycles: only /persist survives a cycle and a kernel restart;
               variables do not survive the restart; /tmp does not survive
               the cycle; /workspace holds only the notebook
killing the client left the container running; leftover containers were
               found by their project volume and killed; exit 143
`curl -fsSL URL | sh` without curl: "curl: not found", exit 0, nothing installed
```

## Done

**Done 2026-11-11.** `cargo test -p podvm` exits 0 with
`the_arguments_parse_and_a_wrong_one_is_named`,
`each_output_is_a_line_of_its_cycle_and_an_error_raises` (the `[N]` line
format, and a failed `!` line that does not raise),
`a_restart_cuts_the_notebook_after_its_cell` and
`each_kernel_runs_with_a_read_only_root_and_only_persist_kept`. `sh
experiments/416-notebook-cycles.sh` exits 0 on the chroot-denying fixture
(`experiments/results/notebook-cycles.txt`): `--cycles 3
--restart-kernel-after 1` prints `[N] persist N tmp 1` and `[N] workspace
['c.ipynb']` for each cycle, `x kept False` after the restart with
`/persist` kept, and exits 1 for the raise; the control with no restart
keeps `x`; `--kill-after 5` on a sleeping cell exits 143 with no process
and no container tree left; `--kill-after 45` exits 143 after a kernel ran;
a marimo file exports to HTML that holds the output of its cell.

The verb: each cycle, and each part after a restart, is a new `podvm run
--rm` of the same binary with a read-only root, `--tmpfs /tmp`, a
`/workspace` with only the notebook and `--persist` at `/persist`; a
`.ipynb` runs through `jupyter nbconvert --execute --allow-errors
--stdout` of quay.io/jupyter/base-notebook, a `.py` through `marimo export
html` of ghcr.io/marimo-team/marimo. The images are glibc: the userland
rung runs them since T-1644, so no Alpine image is needed.

Two defects were found and fixed. The first exec of the loader family gave
the payload the host path of the loader's file as `argv[0]`, so the
`#!/opt/venv/bin/python3` of the marimo script lost its virtual
environment; the loader now gets `--argv0` with the invoked name, as the
interposer's exec route gives a child (`crates/podvm/src/lifecycle/argv0.rs`).
A run killed during the copy of its container tree left the partial tree;
a tree is now filled under `trees/.fill-PID-ID` and renamed when whole,
and each fill removes a partial tree whose process is gone.

# T-1661: Language runtime profiles: Node, Deno and Bun permissions, wasmtime and workerd

**Source:** issue 176; #193; the owner's ruling of 2026-11-06;
  A-V-05 of PodUtils/podcrates#39
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

For a language runtime with its own permission model, the
runtime is the boundary. podvm cannot start such a runtime
with its flags from one statement of the paths, and cannot say
which part the runtime enforces and which part podvm enforces.

## Premise

None of these runtimes needs a privilege. Today they hit filed
limits: the Debian images are glibc (T-1644), `node` in
node:alpine is over the read ceiling (T-1647), its entrypoint
is a `#!` script (T-1649), and `npm` spawns children (T-1646).
An `fs.wrap` prefix arrives with T-1654.

## Approach

Ship built-in profiles `node-permission`, `deno-permissions`,
`bun-runtime`, `wasmtime-wasi` and `workerd-test`. Generate the
runtime's flags (`--allow-fs-read`, `--allow-write`, `--dir`)
from the profile's `fs.read` and `fs.write`, so a profile
states each path once. Check the linkage of a host-style
binary before the rung is chosen. `profile show` prints the
runtime flags and podvm's path map side by side.

## Decision

The WASI profile needs no interposer and no tier: the module
sees only its preopened directories. Bun has no permission
model, and its profile says so. A runtime check never stands
in for podvm's own path map.

## Prove

`cargo test -p podvm` exits 0 with a test that one profile's
paths produce both the runtime flags and the path map.
`sh experiments/417-runtime-profiles.sh` exits 0 with the
fixtures of issue 176: `node-permission` prints `permission
on`, DENY for `/etc/hostname` and `/tmp`, ALLOW for
`/workspace`; `deno-permissions` prints `NotCapable` for the
outside read and for `Deno.env`; `wasmtime-wasi` prints `hello
from wasi`; `workerd-test` reports `typeof process =
undefined` and makes no connection: a `fetch` of a public URL from the
worker fails.

## Correction

**Filed 2026-11-06.** Quoted from issue 176:

```text
node-permission (Node 26): permission on; read /etc/hostname ERR_ACCESS_DENIED;
                 write /workspace/out.txt allowed; write /tmp/out.txt
                 ERR_ACCESS_DENIED
deno-permissions (Deno 2.9): NotCapable for reads outside /workspace, for
                 /tmp writes and for Deno.env (HOME)
bun-runtime (Bun 1.4): no permission model
wasmtime-wasi (wasmtime 50): "hello from wasi" with only /workspace
                 preopened and no sockets
workerd-test: typeof process = undefined; node:fs and node:child_process
                 cannot be imported; [ PASS ] main
F25: wasmtime and workerd publish no checksum; recorded by hash on first use
```

**Amended 2026-11-09.** The ask A-V-05 of PodUtils/podcrates#39 (COORD-015,
a message from a peer session) wants a workerd profile with no network.
`workerd-test` gets no outbound service in its generated workerd config, and
`net.ports = []` for the confine layer of T-1658. Where Landlock is absent,
the profile refuses by name, as T-1658 says. The Chromium half of the ask is
T-1694.

## Done

**Done 2026-11-12.** `wasmtime-wasi` is a built-in profile: `podvm run
--profile wasmtime-wasi -- MODULE` runs `wasmtime run --dir=/workspace`
of a module of `/workspace`. wasmtime publishes no checksum (F25), so
podvm pins its own measurement of the release v50.0.1: the SHA-256 of
`wasmtime-v50.0.1-x86_64-linux.tar.xz` and of the program in it. The
pinned programs of workerd and wasmtime share one table and one fetch
(`crates/podvm/src/profile/tools.rs`, a `.tar.gz` and a `.tar.xz`), and
each goes to `<store>/tools/` once. COORD-053 (issue 274) and COORD-054
(issue 275) ask podcrates to hold the pins in `pod-services`.

`cargo test -p podvm` exits 0 with
`each_pin_names_its_version_and_its_guest_directory`. `PODVM_417_MIRROR=1
sh experiments/417-runtime-profiles.sh` exits 0 with each of its six
clauses: clause 6 prints `hello from wasi`, and `/workspace` is the only
preopened directory of the module.

Since podcrates `v0.28.0` the URL, the version and the sums of both pins
are facts of `pod-services` (`cloudflare-workerd-npm`, `wasmtime-release`;
COORD-053 and COORD-054), and `crates/podvm/src/profile/tools.rs` reads
them there; `WAITING` of `crates/podvm/src/hosts_tests.rs` is empty.

**Partial 2026-11-11.** `cargo test -p podvm` exits 0 with
`one_profile_gives_the_runtime_flags_and_the_path_map` (the paths of
`node-permission` give both `node --permission --allow-fs-read=/workspace
--allow-fs-write=/workspace` and the `-v` of the path map),
`each_runtime_gets_its_flags_from_the_paths` and
`a_repeated_program_is_not_given_twice`. `PODVM_417_MIRROR=1 sh
experiments/417-runtime-profiles.sh` exits 0
(`experiments/results/runtime-profiles.txt`): on the chroot-denying
fixture, `node-permission` prints `permission on`, ERR_ACCESS_DENIED for a
read of `/etc/hostname` and a write of `/tmp/out.txt`, allows a write of
`/workspace/out.txt`, and `lstat` of `/workspace` answers a directory;
`deno-permissions` prints `NotCapable` for the read of `/etc/hostname`, the
write of `/tmp/out.txt` and `Deno.env`, and reads `/workspace`;
`bun-runtime` runs a script of `/workspace` in a TCG guest, and no emulator
stays; `profile show` prints the runtime's flags beside the run flags.

The parts of the build: the top-level key `runtime` (node, deno, bun,
wasmtime) and the keys `fs.read` and `fs.write`; the runtime and its flags
prefix the command, and a command that repeats the program (`node a.js`)
does not give it twice; a runtime profile clears the image's entrypoint
(`--entrypoint=`, which `run` now takes as docker does). Two defects were
found and fixed: the interposer answered `lstat("/workspace")` from the
rootfs, not from the volume (a mount point is never a link, so a call that
does not follow takes the volume's host path); and the guest's base archive
copied each hard link in full (busybox:musl took 500 MB).

Measured: on the userland rung, Bun read `/workspace/b.js` of the host's
own `/workspace`. Bun makes its own system calls, past the interposer, so
`bun-runtime` runs on the machine tier with 1 GiB.

**Partial 2026-11-12.** `workerd-test` is a built-in profile: `podvm run
--profile workerd-test` in a directory with `worker.js` runs `workerd test`
of that worker. workerd has no OCI image of its party, so podvm pins the
npm package `@cloudflare/workerd-linux-64` 1.20261029.1: the SHA-256 of
the archive and of `package/bin/workerd` (the registry's sha512 of the
archive agrees), fetched once into `<store>/tools/` and mounted read-only
at `/opt/podvm-workerd` (`crates/podvm/src/profile/workerd.rs`). The
config that podvm writes beside it has one worker, `globalOutbound =
"none"` and a network service that allows nothing, and the compatibility
date 2025-09-15, where `process` is undefined. The image is
`gcr.io/distroless/cc-debian12`, pinned by digest: glibc and a CA store
(workerd stops where it loads no CA certificate, also with no network).
The profile sets `confine = true` and `net.ports = []`: an empty list now
holds each TCP connect (`connect=` with no port), and no key leaves TCP
free. A profile that names its image now runs with no command; the
runtime workerd gives its own. `registry.npmjs.org` is in `WAITING` of
`crates/podvm/src/hosts_tests.rs` until `pod-services` lists it (COORD-053,
issue 274).

`cargo test -p podvm` exits 0 with `workerd_profile_holds_each_tcp_connect`
and `the_config_has_no_outbound_service`. `PODVM_417_MIRROR=1 sh
experiments/417-runtime-profiles.sh` exits 0 (clause 5, a fresh store):
the test of the worker passes, `typeof process = undefined`, `node:fs`
and `node:child_process` do not import, and a `fetch` to a host listener
fails with no connection.


# T-1694: Headless Chromium of Playwright runs as a proven payload with its flags in one profile

**Source:** A-V-05 of PodUtils/podcrates#39 (COORD-015); T-1661 (the
  runtime profiles); T-1655 (the hardening line);
  T-1658 (the confine layer)
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

A browser test job needs headless Chromium, as Playwright
starts it. podvm has no profile that says how to start it on
a host that denies namespaces, and no proof that it runs.
Chromium starts many children, wants a shared-memory
directory, and is a large glibc binary. The table refuses a
`--tmpfs` and a `--shm-size`, so the usual answer to the
shared-memory need does not work.

## Premise

Chromium's own sandbox needs user namespaces, which the
target host denies. Playwright turns it off with
`--no-sandbox`. Then the boundary is the confine layer of
T-1658 and not the browser. The parity table refuses
`--tmpfs` (`crates/podvm/src/parity.rs:259`) and
`--shm-size` (`crates/podvm/src/parity.rs:266`). The chain
of entries for a large dynamic payload is T-1643 to T-1646,
T-1647 and T-1649. No run of Chromium under podvm was
measured when this entry was filed.

## Approach

Add the built-in profile `playwright-chromium` to the T-1654
profile table. It sets `--headless`, `--no-sandbox` and
`--disable-dev-shm-usage`, which moves the shared memory to
a store directory under a size check. It sets `fs.read` and
`fs.write` to the paths that the browser needs, and
`net.ports = []` unless the profile asks for a proxy. Pick
one image with Playwright's Chromium and record its digest
after the first run. Measure the first run, name each
failure by its filed entry, and refuse by name until the
chain works.

## Decision

`--no-sandbox` is explicit in the profile and in the banner.
The profile refuses where the T-1658 layer is absent: it
never runs Chromium unconfined. Chromium under podvm is not
a boundary against a hostile page. The profile says so.

## Prove

`cargo test -p podvm` exits 0 with tests
`chromium_profile_flags` and `chromium_profile_refuses_without_confine`.
`sh experiments/425-chromium.sh` exits 0 on a chroot-denied
fixture with the chain of entries done: headless Chromium
from the pinned image prints the DOM of a page in
`/workspace` with `--dump-dom`, writes a screenshot of more
than zero bytes, makes no network connection, and the run
leaves no child process.

## Correction

**Filed 2026-11-09.** From the ask A-V-05 of PodUtils/podcrates#39
(COORD-015), a message from a peer session, priority P2: "headless
Chromium of Playwright; a workerd profile with no network". The workerd
half is in T-1661. The ask is a new capability and nothing documented is
broken, so the priority is P2.

## Done

**Done 2026-11-12.** The built-in profile `playwright-chromium` runs
`chrome-headless-shell` of `mcr.microsoft.com/playwright:v1.65.0-noble`,
pinned by digest (`sha256:9beb5460...`), with `--headless`,
`--no-sandbox`, `--no-zygote`, `--single-process`,
`--disable-dev-shm-usage` and `--disable-gpu` in `fs.wrap`, so the
arguments after `--` go to the browser. It sets `confine = true` with
read of the font, CA and identity files, write of `/workspace` and
`/tmp`, and execute of `/ms-playwright`, through the new key `fs.exec`
(Landlock gives a library mapped executable only with the EXECUTE right).
`--no-sandbox` is in the profile and its `leaves_out` says that the
browser is no boundary against a hostile page.

The chain of the first run: the namespace rung mounts no `/proc`, and
Chromium finds its ICU data through `/proc/self/exe`, so the profile runs
on the loader family (named in `leaves_out`); there, Chromium aborted with
"free(): invalid pointer" because the interposer gave back libc's
`malloc` buffers to a program with its own allocator (T-1738, fixed); the
children of the default mode did not start (T-1739), so the profile used
`--single-process` until T-1739 was done; it now runs the default mode,
with a zygote and a GPU process.

`cargo test -p podvm` exits 0 with `chromium_profile_flags` and
`chromium_profile_refuses_without_confine`. `sh
experiments/425-chromium.sh` exits 0 on the chroot-denying fixture: the
DOM of a page of `/workspace` is printed (12 s), a screenshot of 3252
bytes is written, a page that loads an image from a host listener makes
no connection under `-s net.ports=[9]` (the control with no port rule
connects once), and no process of the browser stays. The host
`mcr.microsoft.com` waits in the reported list of
`crates/podvm/src/hosts_tests.rs` for `pod-services` (COORD-050).


# T-1695: One JSON report for each run, and real labels on records

**Source:** A-V-09, A-V-07 and G-06 of PodUtils/podcrates#39 (COORD-015);
  T-1655 (the peak resident set and the CPU time);
  T-1319 (one `inspect` document);
  `crates/podvm/src/parity.rs` line 278 at `9962ba77`
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** L
**Status:** done

## Problem

A caller that runs a job under podvm has no machine-readable
record of the run. The mechanism that podvm entered is a
banner on stderr. The caller cannot read the exit status,
the times and the peak memory from one place. `--label` also
does nothing: the container record carries no labels, so
`ps --filter label=` matches nothing, and a runner cannot
find its own jobs.

## Premise

The `--label` flag is accepted and dropped
(`crates/podvm/src/run/parse.rs` line 106 at `9962ba77`). The parity table
marks it Stub (`crates/podvm/src/parity.rs` line 278 at `9962ba77`). The help
of `ps` says that a label filter matches nothing
(`crates/podvm/src/lifecycle.rs` line 41 at `9962ba77`), and so does the help of
`images` (`crates/podvm/src/images.rs` line 106 at `9962ba77`). The only JSON
that podvm writes for a caller today is `probe --json`
(`crates/podvm/src/main.rs:361`). The foreground run knows
the exit code at its end (`crates/podvm/src/run/foreground.rs:204`)
and its start is `crates/podvm/src/run/foreground.rs:233`.
The record that `run` prepares is
`crates/podvm/src/lifecycle/entry.rs:24`.

## Approach

Keep each `--label KEY=VALUE` in the container record. Make
`ps --filter label=KEY[=VALUE]` and `inspect` use it. Take
the labels of an image from its OCI config for `images
--filter label=`. Add `run --report PATH`. The run writes
exactly one JSON document to PATH, with a rename, also when
it refuses before the start. The document holds: a schema
version, the podvm version, the image digest, the rung or
tier that the run entered and how it was measured, the
argument vector, the exit status or the signal, the start
and end times, the wall time, the CPU time and the peak
resident set of the tree (T-1655), whether a timeout ended
the run, the limits applied, the labels, and each
degradation. An unknown value is `null`.

## Decision

The report goes to a file, never to standard output: that
belongs to the payload. The report holds no value of an
environment variable and no secret. One run writes one
report, and a runner that wants one report for each job
gives each job its own path (G-06). The `--strict` rule that
refuses a Stub no longer applies to `--label`, because the
flag works. The parity row moves from Stub to Native.

## Prove

`cargo test -p podvm` exits 0 with tests
`label_reaches_ps_filter`, `label_reaches_inspect`,
`report_has_every_field` and `report_written_on_refusal`.
`sh experiments/426-run-report.sh` exits 0: a run with
`--label job=7 --report R.json` leaves one valid JSON file
that names the tier, exit 3 for `sh -c 'exit 3'`, a peak
resident set above zero, and the label; `ps -a --filter
label=job=7` lists the run.

## Correction

**Filed 2026-11-09.** From the asks A-V-09 (priority P1), A-V-07 and G-06
of PodUtils/podcrates#39 (COORD-015), a message from a peer session: "a
JSON report of each run, and real labels", with peak RSS and CPU in the
report, and one JSON report for each job. The priority is P1 because
`--label` is a flag that does nothing (the priority rules of
`TODO/INDEX.md`). The report half alone would be P2.

**Amended 2026-11-10, for podrunner.** The podrunner design review (the
owner's design review of PodUtils/podcrates#47; the ruling "podrunner",
2026-11-10; SPEC section 11.4 and the `wait` answer of its unit contract) reads
this report as the podvm half of its run report. Four clauses are new.
First, a detached run (`run -d`, `start`) writes its report too: the
launcher writes it with a rename when it reaps the payload, and `podvm
wait` returns after the rename. Second, the report names the entered rung
with the word of `.EnteredRung` (T-1713) and lists the volume table with
the mode of each pair. Third, the report gives the count of processes of
the tree that the end killed (T-1708, the subreaper), or `null` where
podvm cannot count. Fourth, an end by a signal names the signal (for
example `SIGXFSZ`) beside the number. Bytes in and out are not podvm's to
measure; the report does not carry them.

## Done

**Done 2026-11-11.** `run --report PATH` writes one JSON document of the
run with a rename, also when podvm refuses before the start
(`crates/podvm/src/run/report.rs`): the schema, the podvm version, the
image and its digest, the rung and how podvm knows it, argv, the
container, the exit code and the signal (128 + N), the refusal, the start,
the end and the wall time, the CPU time and the peak resident set of the
reaped children of the run (`getrusage(RUSAGE_CHILDREN)`), the timeout,
the limits, no_new_privs, the confine SPEC, the labels and the fixups. An
unknown value is null; no value of an environment variable is in it.
`--report` is a flag of `run` only: `create` refuses it by name. `images
--filter label=KEY[=VALUE]` reads the `config.Labels` of the image's OCI
config blob; by hand, `public.ecr.aws/lambda/provided:al2023` matches
`label=com.amazonaws.lambda.platform.kernel=k510ga` and not another value.
`cargo test -p podvm` exits 0 with `report_has_every_field`,
`report_written_on_refusal` and the image-label test.
`sh experiments/426-run-report.sh` exits 0 on the cloud host: a run with
`--label job=7 --report R.json` of `sh -c 'exit 3'` exits 3 and leaves one
valid document with rung `namespace`, exit_code 3, signal null,
max_rss_kib 26972 and the label; `ps -a --filter label=job=7` lists the
run and `label=job=8` does not; a refused run leaves its report (refused
125, exit_code null, no temporary file); the value of `-e SECRET=` is not
in the report.

**Partial 2026-11-11.** Labels are real for containers: each `--label
KEY[=VALUE]` of `run` and `create` joins the record (`Hardening.labels` of
`crates/podvm-supervise/src/table.rs`; the foreground record now stores
the options of its run, as `run -d` does), `ps --filter label=KEY` and
`label=KEY=VALUE` match them with docker's rule, and `inspect` prints
`.Labels` (`KEY=VALUE`, a comma between two). A label with no key is a
flag error (125). The parity row of `--label` moves from Stub to Native.
`cargo test -p podvm --test labels` exits 0 with `label_reaches_ps_filter`
and `label_reaches_inspect`, on an image that `podvm import` records (a
static program) and the record of a foreground run, with no registry. The
first form used `create` of a `#!` script: CI denies chroot, and there
`create` found no entry for it (gate run 43135351382); the test was
corrected on 2026-11-12.



# T-1696: `--secret` places a file with no argv and no env, and a read-once mode

**Source:** A-V-11 and G-03 of PodUtils/podcrates#39 (COORD-015);
  T-1653 (the volume path map); the ruling of 2026-11-09 on
  test accounts; `crates/podvm/src/run/parse.rs:108`
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

A job needs a credential. Today a caller passes it with `-e`,
which puts the value in the environment of the payload and
of each child, or in a file that a `-v` volume would place.
podvm has no flag that places one file, with a mode, for
the first process only.

## Premise

`--env-file` reads a file at parse time
(`crates/podvm/src/run/parse.rs:108`, used at
`crates/podvm/src/run/parse.rs:224`) and the values go into
the environment (`crates/podvm/src/run/prepare.rs:245`). The
userland path map is one pair for the root
(`src/userland.rs` of `pod-enter` (PodUtils/podcrates)); T-1653 adds pairs.
A foreground run removes its files at the end
(`crates/podvm/src/run/foreground.rs:204`). The parity table
has no `--secret` row. The interposer is not a boundary, so
a claim about "only the runner process" has a limit that the
banner must state.

## Approach

Add `run --secret src=PATH,target=GUEST,mode=0400[,once]`.
podvm reads `src` itself. The value never enters argv or the
environment. It stages the bytes under the run directory
(mode 0700 for the directory, the given mode for the file)
and adds one path-map pair from `target` (T-1653). Refuse a
`src` that group or other can read, and name its mode. With
`once`, the interposer serves the first `open` of `target`
from the first process of the payload (the runner) and
removes the staged file at once. A child, and any later
`open`, gets `ENOENT`. At the end of the run, also after a
failure, podvm removes the staged file. `inspect`, `ps`, the
banner, the logs and the report (T-1695) show the target and
the mode, never the value. The machine tier refuses
`--secret` by name until T-1656 carries a per-run file into
the guest.

## Decision

The credential reaches the runner process through a file and
nothing else (G-03). A payload that bypasses the libc
interposer with raw system calls can read the staged file if
it learns its host path. The host path is in no variable, and
the banner names this limit. podvm stores no credential
between runs. No test account is a CI secret now (the ruling
of 2026-11-09), so a live step that needs one waits.

## Prove

`cargo test -p podvm` exits 0 with tests
`secret_spec_parses`, `secret_refuses_group_readable_src`,
`secret_value_absent_from_argv_and_env` and
`secret_once_second_open_fails`.
`sh experiments/427-secret-flag.sh` exits 0 on a
chroot-denied fixture: the runner reads the target with mode
0400, `/proc/PID/cmdline` and `/proc/PID/environ` of the
payload hold no byte of the value, with `once` a second read
and a read from a child fail, and the staged file is gone
after the run, also after a payload that exits 1.

## Correction

**Filed 2026-11-09.** From the asks A-V-11 (priority P2) and G-03 of
PodUtils/podcrates#39 (COORD-015), a message from a peer session:
"--secret src=,target=,mode=0400 with no argv and no env", with a
read-once mode, and "the one-job runner credential reaches only the
runner process". The peer asks for P0 for G-03. The priority stays P2: no
behaviour of podvm is wrong today, and the flag is new.

**Amended 2026-11-10, for podrunner.** The podrunner design review (the
owner's design review of PodUtils/podcrates#47; the ruling "podrunner",
2026-11-10; SPEC section 8.2, its measurement M1 with runner v2.338.2) measured
the official runner: its credential is three files (`.runner`,
`.credentials`, `.credentials_rsaparams`) in its root; it keeps them for
its life and does not write them again; its Worker child reads `.runner`
from disk again. Four clauses are new. First, `--secret` is repeatable,
and several targets can be in one guest directory that the payload also
writes. Second, `once` breaks a payload whose child reads the file again;
the help of `once` says so, and the experiment adds a child that reads a
target a second time without `once`. Third, `--secret` works with `run -d`
and `start`: the staged files stay until the launcher reaps the payload,
and `rm` removes them also when the launcher is gone. Fourth, the staging
directory is mode 0700 whatever the umask (T-1715, the store modes), and
the tests use mode 0600 as well as 0400.

## Done

**Done 2026-11-11 by withdrawal: the owner dropped this entry (the ruling
"T-1696 dropped", the answer to Q5).** No code was built and the Prove did
not run. podvm has no `--secret` flag and no read-once mode. podrunner
stages the three credential files of the official runner itself, at mode
0600, with no argv and no environment, and removes them at `destroy` (G-03
as DR-6 restates it, PodUtils/podrunner#6). The clauses of other entries
that named `--secret` are corrected in place: T-1695 (the report),
T-1715 (the store modes) and T-1656 (the guest's tmpfs).

# T-1667: Doctor and installers: one check per scope capability, verified downloads, a space floor

**Source:** issue 188; #193; the owner's ruling of 2026-11-06
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** partial

## Problem

`podvm doctor` reports the rootfs and machine legs. It does
not cover the widened scope: Landlock, Syscall User Dispatch,
`openat2(RESOLVE_IN_ROOT)`, user-mode networking, labs in a
guest, proxy reach. Assets that the new scope downloads
(guest kernels, runtimes) have no stated verification rule.

## Premise

The doctor is `crates/podvm/src/doctor.rs:149`, and it reads
the machine assessment (`doctor.rs:190`). The probe already
has a Landlock leg (`pod_hostprobe::probes`).
Space is checked before large writes
(`pod_hostprobe::space`, T-0806). Release
verification uses cosign and the workflow identity (T-1328).

## Approach

Add one doctor group for each scope capability. Each check
prints `ok`, `MISSING` with a `fix:` line, or "cannot be fixed
on this host" with the reason. `--strict` exits 1 on a
MISSING. Each check proves the thing runs: a guest boots, a
payload enters. For each downloaded asset, verify a checksum
and a signature where upstream publishes them, else record a
first-use hash in the store and refuse a change. Fetch a
release through `gh`, and fall back to the public API when
the call fails, not when `gh auth status` fails.

## Decision

A present file is not a working one (T-1301). An auth check is
not a working credential: a suspended token passes `gh auth
status` and then gets 403 (F34). A checksum proves integrity,
not who built the file, and the doctor says which of the two
it has.

## Prove

`cargo test -p podvm` exits 0 with tests: a planted changed
asset is refused, a planted rejected `gh` token falls back to
the API, and a run below the space floor refuses and names the
path. `sh experiments/423-doctor-scope.sh` exits 0 on a
chroot-denied fixture: `podvm doctor` lists every scope
capability with one of the three answers, and `podvm doctor
--strict` exits 1 where one is MISSING.

## Correction

**Filed 2026-11-06.** Quoted from issue 188:

```text
F34: `gh auth status` exits 0 for a suspended token while every
     `gh release` call returns 403; the unauthenticated API allows 60
     requests an hour per address, and an install script hit the limit
F25: landrun, wasmtime and workerd publish no checksum, and
     `gh release view --json assets` gives no digest for them
F12: `apt-get install tayga` pulled apparmor; its pasta profile in enforce
     mode made `pasta --version` exit 139
F26: `pasta --version` succeeding does not mean pasta works
F31: a run failed with "no space left on device" at 188 MiB free; the
     disk guard warns below 1 GiB and refuses below 64 MiB
```

## Done

**Partial 2026-11-12.** The `gh` clause: the pin of wasmtime (T-1661) is
the first GitHub release that podvm fetches. `crates/podvm/src/profile/gh.rs`
runs `gh release download TAG -R REPO -p ASSET -O -` first, and takes the
public URL where that call fails (no `gh`, a rejected token, an answer over
the limit), with the reason on stderr; it asks no `gh auth status`. The pin's
SHA-256 checks the bytes of each path. `cargo test -p podvm` exits 0 with
`a_rejected_gh_token_falls_back_to_the_public_url` (a planted `gh` that
answers "HTTP 401: Bad credentials"), `gh_gives_the_bytes_where_its_call_works`
and `no_gh_falls_back_to_the_public_url`. Measured on the cloud host: its
`gh` exits 1 (the proxy refuses GraphQL), podvm names that and fetches the
public URL, and `wasmtime-wasi` runs.

**Partial 2026-11-11.** Done: `cargo test -p podvm` exits 0 with
`a_planted_changed_asset_is_refused` and
`a_run_below_the_space_floor_refuses_and_names_the_path`
(`crates/podvm/src/assets.rs`), and
`a_missing_scope_capability_fails_only_under_strict`.
`sh experiments/423-doctor-scope.sh` exits 0 on the chroot-denying
fixture (`experiments/results/doctor-scope.txt`): each of the ten scope
capabilities (`native-static`, `syscall-tier`, `openat2`, `landlock`,
`user-net`, `emulate`, `incus`, `proxy`, `space`, `assets`) has one
line with ok, MISSING or cannot; `scope.incus` is MISSING with its fix;
`doctor` exits 0 and `doctor --strict` exits 1; with
`--deny-dispatch`, the native-static rung and the syscall tier read
"cannot be fixed on this host". The native-static check proves the rung by
a run: podvm enters itself in a root of its own and prints its version.

Downloads: `crates/podvm/src/assets.rs` checks an asset against podvm's
pin, or records its SHA-256 at the first use in `<store>/assets/` and
refuses a change, naming the record to remove. `PODVM_MACHINE_KERNEL`, a
kernel of the caller with no pin, takes the first-use rule; the pinned
guest kernel keeps its pin. The fetch of the guest kernel checks a space
floor of 64 MiB first and names the path. `scope.assets` says what each
check proves: integrity, not who built the file.

Remaining clauses:
* "Labs in a guest": a check for it comes with the network entries
  T-1662 to T-1665.

# T-1690: The doctor disk-free row judges the soft `RLIMIT_FSIZE`

**Source:** issue 214; T-1301 leg 3; T-1305
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

`podvm doctor` reads the hard `RLIMIT_FSIZE` in the row "disk
free against the file-size ceiling". The kernel raises SIGXFSZ
at the soft limit, and each other reader of the limit reads
the soft one. With a soft limit of 1 GB and a hard limit of
infinity, doctor prints a note and exits 0, and a machine-tier
run refuses on the same host.

## Premise

`crates/podvm/src/doctor.rs:317` keeps the hard limit. The
infinity test is at `crates/podvm/src/doctor.rs:329` and the
comparison at `crates/podvm/src/doctor.rs:343`. The soft
readers are `crates/podvm/src/tier.rs:121`,
`crates/podvm/src/machine/ssh/qemu.rs:260`,
`crates/podvm/src/windows/plan.rs:88`,
`crates/podvm-probe/src/nongoals.rs:190` and
`pod_hostprobe::space`. The function reads `prlimit` itself, so
a test cannot drive it.

## Approach

Keep the soft limit and use it for the infinity test and the
comparison. Print the hard limit as well when it differs. Move
the judgement into a pure function over the soft limit, the
hard limit and the free bytes.

## Decision

The enforced bound is the soft limit. Doctor and the machine
tier print the same number on one machine.

## Prove

`cargo test -p podvm` exits 0 with tests: a soft 1 GB and a
hard infinity give the 1 GB ceiling; the same limits with less
free space fail with a fix line; both infinite stay a note.

## Correction

**Filed 2026-11-09.** From issue 214 (an outside account). The triage of
2026-11-09 confirmed each claim at `2be31b2`.

## Done

**Done 2026-11-09.** `examine_ceiling` keeps the soft limit and judges
it; the comparison is the pure function `judge_ceiling`, which names the
hard limit when it differs. `cargo test -p podvm` exits 0 with
`the_ceiling_is_the_soft_limit` (a soft 1 GiB and a hard infinity give
the 1 GiB ceiling; less free space fails; equal limits print no hard
limit). [The drive](../experiments/results/doctor-soft-fsize.txt): with
`ulimit -S -f` at 2 GiB and the hard limit at infinity, `podvm doctor`
judges the 2 GiB ceiling, where it printed "no file-size ceiling"
before; at 64 GiB, above the free space, the row fails with its fix line.

# T-1706: The unmodified official `actions/runner` starts on the userland rung

**Source:** issue 231; the podrunner design review (the owner's design
  review of PodUtils/podcrates#47), SPEC sections 10.4, 10.5, WP-V1
  and milestone M-B, its measurements M1 and M2; A-V-04 of
  PodUtils/podcrates#39; T-1704 (`realpath` of
  `/proc/self/exe`); T-1705 (the doubled prefix); T-1707 (a
  first program relative to `-w`); T-1655 (`--ulimit`);
  `crates/podvm/src/tier.rs:121`
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

The official runner (linux-x64, glibc, .NET) does not start
under podvm on a chroot-denied host: exit 154, then 137 after
a workaround. It runs only under `--unsafe-host-paths` with
the runner at its real host path, which is not isolation. A
.NET payload also dies at start with SIGXFSZ (exit 153) under
each soft `RLIMIT_FSIZE` below 2 TiB, and podvm says only "the
payload died on signal 25".

## Premise

M2 at `36b15ec`, one host, runner v2.338.2, 3 runs for each
case. Blocker 1 is the `realpath` answer (T-1704), blocker 2
the doubled prefix (T-1705). A third layer after `--help` is
possible: no job ran. M1: the runtime calls `ftruncate` on a
memfd with 2199023255552 bytes; under a smaller limit that
is `EFBIG` and SIGXFSZ, in the listener, in `config.sh` and in
the Worker; with `DOTNET_EnableWriteXorExecute=0` it starts.
M2: a `prlimit` on the podvm process reaches the payload. M1:
the runner needs ICU or
`DOTNET_SYSTEM_GLOBALIZATION_INVARIANT=1`, `libssl.so.3`, and
a glibc loader with symbols up to `GLIBC_2.28`. podvm reads
the soft limit for guests (`crates/podvm/src/tier.rs:121`)
and not for a payload. No podvm record names .NET.

## Approach

Build a test image:
`public.ecr.aws/debian/debian:bookworm-slim`, the runner's
libraries, and the runner tarball checked against a pinned
SHA-256; build it where chroot is permitted and `podvm
import` it. Close T-1704, T-1705 and T-1707. Then drive, on
the chroot-denying fixture: `Runner.Listener --version`,
`config.sh --help`, and `run.sh` with the three credential
files of a synthetic blob pre-staged at mode 0600 against a
loopback stand-in that serves `POST /oauth/token`, `POST
/session` and `GET /message` (the shape of M1). File each new
blocker as an entry. When a payload dies on SIGXFSZ, print
the soft `RLIMIT_FSIZE`; for a payload with a `.dll` beside
it or a `DOTNET_` variable, also name
`DOTNET_EnableWriteXorExecute=0`.

## Decision

The runner is a payload, not a special case: podvm adds no
runner flag and ships no runner. `--unsafe-host-paths` is not
a pass. podvm does not raise or drop the caller's
`RLIMIT_FSIZE`; it names it. The stand-in server is test code.

## Prove

`sh experiments/428-actions-runner.sh` exits 0 on the
chroot-denying fixture with no `--unsafe-host-paths`:
`--version` prints the pinned version, `config.sh --help`
exits 0, `run.sh` with the pre-staged files reaches the long
poll of the stand-in and ends within 30 s of SIGTERM, and
under `prlimit --fsize=1073741824` a run with W^X on exits
153 with a message that names `RLIMIT_FSIZE`, while the same
run with `-e DOTNET_EnableWriteXorExecute=0` exits 0.

## Correction

**Filed 2026-11-10.** From issue 231 and the podrunner design review
(the ruling "podrunner", 2026-11-10), WP-V1: "Official runner starts on
the userland rung without `--unsafe-host-paths` (exit 154, then 137)".
The entry is a new proven payload, so it is P2; its defects T-1704,
T-1705 and T-1707 are P1 and are podvm's own.

## Done

**Done 2026-11-11.** `experiments/428-actions-runner.sh` builds the test
image on the capable rung (debian bookworm-slim, `ca-certificates`,
`libicu72`, `libssl3`, `libkrb5-3`, `zlib1g`, `liblttng-ust1`, and the
runner v2.338.2 in `/opt/runner`, checked against SHA-256 `baebf204…`,
with the three credential files of a synthetic blob at mode 0600), and
`PODVM_428_MIRROR=1 sh experiments/428-actions-runner.sh` exits 0 on the
chroot-denying fixture with no `--unsafe-host-paths`
([the run](../experiments/results/actions-runner.txt)):

* `-w /opt/runner ./bin/Runner.Listener --version` prints `2.338.2`;
* `./config.sh --help` exits 0;
* under `prlimit --fsize=1073741824` the same run exits 153, and podvm
  names the soft `RLIMIT_FSIZE` of 1073741824 bytes and
  `DOTNET_EnableWriteXorExecute=0`; with that variable it exits 0;
* `./run.sh` against `experiments/runner-standin.py` (the shape of
  podrunner's `podrunner-broker-fake`, PodUtils/podrunner#50) takes a
  token, makes a session, prints "Listening for Jobs" at the long poll,
  and ends 1 s after SIGTERM to podvm (143), with no `Runner.Listener`
  left.

The SIGXFSZ lines are `crates/podvm/src/run/exit_note.rs` (a foreground
run; a .NET payload is a `DOTNET_` variable or a `.dll` beside the
program). Found on the way: with a relative first program the interposer
was not loaded (fixed under T-1707); and the runtime asks `realpath("")`
and `access("")` at each start, which printed "podvm cannot resolve the
path": an empty path now passes to the kernel, which answers `ENOENT`
(`prepare_mode` in `crates/podvm-interpose/src/map/rewrite.rs`, the test
`an_empty_path_passes_unchanged`). The runner sent no `DELETE /session`
before it ended on SIGTERM; an ephemeral runner needs none.

# T-1711: The calls of the four container-hook commands run through podvm verbs on the userland rung

**Source:** issue 236; the podrunner design review (the owner's design
  review of PodUtils/podcrates#47), SPEC sections 7.2, 10.1, its
  unknown U19 and its hook contract; its R4:2.6 (the official
  docker hook); G-09 of PodUtils/podcrates#39; T-1653
  (volumes); T-1655 (`:ro`); T-1707; T-1709; T-1710;
  `crates/podvm/src/parity.rs:222`;
  `crates/podvm/src/exec/enter.rs:203`
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

A container job of the official runner calls its container
hook. podrunner's hook asks the host to start a job container,
run each step in it, run a container action, read logs and
exit codes, and remove the containers. On a podvm unit those
are podvm verbs. No test drives that sequence, so nobody knows
which call fails first.

## Premise

`run -d`, `--entrypoint`, `-e`, `-w`, `--name` and
`--add-host` are Native (`crates/podvm/src/parity.rs:210` to
`crates/podvm/src/parity.rs:235`); `-v` is Degraded and
refuses `:ro` (`crates/podvm/src/parity.rs:222`); `exec -e`
and `-w` are Native, `exec -d` is None
(`crates/podvm/src/parity.rs:291` to
`crates/podvm/src/parity.rs:297`); `logs` is one interleaved
file (`crates/podvm/src/parity.rs:153`); `network` and `-p`
are None. `exec` checks its workdir through the container's
volume table (`crates/podvm/src/exec/enter.rs:203`), not yet
driven. The official docker hook calls `network create`,
`port` and `exec -i`, so it cannot run over podvm (Inferred).
Each `exec` runs the probe and completion again; the cost is
not measured.

## Approach

Write an experiment that replays the podvm calls of the
hook for a job with `container:` and one container action:
a job container with `run -d --entrypoint tail` and the seven
mounts of the job-container table (`/__w`, `/__w/_temp`,
`/__w/_actions`, `/__w/_tool`, `/__e` read-only,
`/github/home`, `/github/workflow`) from directories under a
runner root; a step with `exec -e K=V -w /__w/repo J sh -e
/__w/_temp/step.sh`; a container action with `run --rm`, the
five mounts of the container-action table and `-w
/github/workspace`; `logs`; `wait`; `rm -f`. Use a job image
that differs from the runner's image. Record each call as
passed or refused by name, and file each defect. Measure the
time of 20 `exec` steps.

## Decision

podvm stays a command line. It adds no hook, no socket
server and no word of podrunner (the ruling "New projects",
2026-11-09). The hook and its control socket belong to
podrunner.

## Prove

`sh experiments/431-hook-verbs.sh` exits 0 on the
chroot-denying fixture: each call of the sequence exits as
the experiment records, a step sees its `-e` value and its
workdir, a write to `/__e` fails with `EROFS`, a write to
`/__w` lands in the runner root, the container action reads
`/github/workspace`, `rm -f` leaves no process, and the time
of 20 steps is printed.

## Correction

**Filed 2026-11-10.** From issue 236 and the podrunner design review
(the ruling "podrunner", 2026-11-10), section 7.2: the hook relays to a host
socket, and the host-side server calls podvm. A new use with nothing
wrong without it is P2.

## Done

**Done 2026-11-11.** `sh experiments/431-hook-verbs.sh` exits 0 on the
chroot-denying fixture (the userland rung, alpine 3.20 as the job image):
`run -d --name job` with the seven mounts of the job-container table,
`/__w/_temp` nested in `/__w`, exits 0; a step `exec -e K=V -w /__w/repo
job sh -e /__w/_temp/step.sh` prints `K=V` and `pwd=/__w/repo`, and its
write lands in the runner root; a write to `/__e` (`:ro`) fails with "Read-only
file system" and leaves no file; the container action `run --rm` with the
five mounts of the container-action table and `-w /github/workspace`
reads the checkout and exits 7; `logs job` holds the output of the
entrypoint; `wait` of a detached `sh -c 'exit 5'` prints 5; 20 `exec`
steps take 1812 ms (about 90 ms each, the probe and the completion of each
`exec` included); `rm -f job` exits 0 and leaves no process of the job.
No defect was found: T-1653, T-1655, T-1707, T-1709, T-1710, T-1725 and
T-1726 carry the sequence. The official docker hook also calls `network
create`, `port` and `exec -i`, which podvm does not serve; podrunner's own
hook makes only the calls above.


# T-1712: `--podvm-tier=chroot` does nothing: it runs the ladder

**Source:** issue 237; the podrunner design review (the owner's design
  review of PodUtils/podcrates#47), SPEC section 10.1, its measurement
  M2 (`01-probe-rung.log`); T-1302; call C2 of
  `docs/decisions.md`; `crates/podvm/src/tier.rs:90`;
  `crates/podvm/src/parity.rs:245`
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

The parity row says that `--podvm-tier=chroot` selects the
chroot tier. It runs the ladder. On a chroot-denied host it
enters the userland rung with exit 0; where the probe selects
the namespace rung it enters that. A caller that asks for one
mechanism gets another, and only the banner says so.

## Premise

`resolve` maps the value to `Tier::Chroot`
(`crates/podvm/src/tier.rs:90`). Each caller compares the tier
with `Tier::Machine` only
(`crates/podvm/src/run/prepare.rs:28`,
`crates/podvm/src/exec/command.rs:42`). T-1302 made `chroot`
the override of the argv0 default `podvm` = machine. Call C2
(2026-11-06) removed that default, so the value has no effect
now. M2 observed exit 0 and `mode=userland`.

## Approach

Take one of two forms and record it. (a) Remove the value
`chroot`; `--podvm-tier` takes `machine` only, and the ladder
is the default. (b) Make `chroot` enter the chroot sequence
and nothing else: where chroot is denied, refuse at 125 with
the T-1317 text; where the probe selects the namespace rung,
enter chroot without the namespace. The recommendation is
(a): a caller reads the entered rung from the report
(T-1695) and from `.EnteredRung` (T-1713), and needs no force.
Correct the parity row in the same change.

## Decision

A flag that names a tier selects it or refuses by name. No
compatibility is kept (the ruling "Compatibility",
2026-11-05).

## Prove

`cargo test -p podvm` exits 0 with a test of the chosen form.
`PODVM_356_MIRROR=1 sh experiments/356-no-chroot-rung.sh`
exits 0 with a new clause: on the fixture,
`--podvm-tier=chroot public.ecr.aws/docker/library/alpine:3.20
true` is refused by name (form a: an unknown value; form b:
chroot denied).

## Correction

**Filed 2026-11-10.** From issue 237 and the podrunner design review
(the ruling "podrunner", 2026-11-10), M2 surprise 7: "`--podvm-tier=chroot`
on a chroot-denied host silently enters userland". The cause is wider:
the value has no effect on any host. A flag that does nothing is P1.

## Done

**Done 2026-11-11, form (a)** (call C14 of `docs/decisions.md`).
`--podvm-tier` takes `machine` only: `tier::want` knows no `chroot`, and
`Want::Chroot` and `Tier::Chroot` are gone (`crates/podvm/src/tier.rs`).
`tier::refusal` gives the one flag error of `run`, `create` and `exec`:
`--podvm-tier takes machine, not "chroot": with no flag the ladder selects
the rung, and podvm system info --format '{{.EnteredRung}}' names the rung
that a run enters`. The parity rows of `run` and `exec`, both help texts,
`docs/architecture.md` and call C2 say the same. The Prove, on the cloud
host, 2026-11-11: `cargo test -p podvm -p podvm-measure` exits 0 (306
tests), with `the_flag_spells_machine_and_nothing_else` and
`the_tier_flag_takes_machine_only_and_qemu_args_collect_whole` of `run`
and of `exec` (both spellings of `chroot` exit 125).
`PODVM_356_MIRROR=1 sh experiments/356-no-chroot-rung.sh` exits 0 with
the new clause 27 ([the run](../experiments/results/no-chroot-rung.txt)):
on the chroot-denied fixture `run --rm --podvm-tier=chroot` of the pinned
alpine digest exits 125 with that message. `cargo clippy --workspace
--all-targets -- -D warnings` exits 0.

# T-1713: `.EnteredRung` reads `chroot` where the probe selects `supervise` and chroot is denied

**Source:** issue 238; the podrunner design review (the owner's design
  review of PodUtils/podcrates#47), SPEC section 10.1, its measurement
  M2 (`01-probe-rung.log`); T-0804 rule 4; T-1317;
  `crates/podvm/src/system/df_info.rs:307`;
  `crates/podvm/src/run/acquire.rs:23`
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

On a host where the probe selects `supervise` (the listener,
the argument channel and ptrace work) and chroot is denied,
`system info` gives `.EnteredRung` = `chroot`. `run` enters
the userland rung there. A caller that reads the field before
a run reads the wrong mechanism.

## Premise

`crates/podvm/src/system/df_info.rs:307` takes the word from
`entered_word` of `pod-enter`, which maps each selection but
`interpose` and `namespace` to `chroot` (`src/lib.rs` of
`pod-enter` v0.12.0). `run` adds its own userland decision
(`crates/podvm/src/run/acquire.rs:23`). The help of `system
info` says that the field reads `userland` where chroot is
denied. The tests cover the `interpose` and `namespace`
selections only. M2 observed `.Rung`=`supervise`,
`.EnteredRung`=`chroot` and the banner `mode=userland`. The
errand host denies ptrace, so it selects `interpose` and reads
correctly.

## Approach

Derive `.EnteredRung` from the same facts that `run` uses:
where the `chroot(/tmp)` finding is denied, the word is
`userland`, whatever the selection. If the rule belongs in
`pod-enter`, send it to podcrates as a COORD issue
(`AGENTS.md`, section 9, item 4); else keep it in
`df_info.rs`.

## Decision

The field names what `run` enters, never what the probe
selected (T-0804 rule 4).

## Prove

`cargo test -p podvm` exits 0 with a test that a `supervise`
selection with a denied chroot reads `userland`.

## Correction

**Filed 2026-11-10.** From issue 238 and the podrunner design review
(the ruling "podrunner", 2026-11-10), M2 question Q1: "`system info`
gives `.Rung`=`supervise`, `.EnteredRung`=`chroot`; the first `run`
banner says `mode=userland`". A wrong answer is P1.

## Done

**Done 2026-11-11.** The rule stays in podvm (`df_info.rs`), because the
decision that it mirrors is podvm's: `decide_entry` asks `chroot_usable`
before the selection, and `pod-enter`'s `entered_rung` knows only the
selection. `system::df_info::entered_rung(selection, chroot_usable)` gives
`userland` wherever chroot is denied, else `pod_enter::entered_rung`;
`collect` gives it `chroot_usable` of the same findings. The help of
`system info` says so. The premise was wider than written: under the
chroot-denied fixture of experiment 356 the cloud host selects
`namespace` (user namespaces work), and the field read `namespace` while
`run` entered the userland rung. The Prove, on the cloud host,
2026-11-11: `cargo test -p podvm` exits 0 with
`a_denied_chroot_reads_userland_whatever_the_selection` (`supervise`,
`namespace`, `chroot` and `interpose` with a denied chroot read
`userland`; `supervise` with a usable chroot reads `chroot`). Clause 27
of experiment 356 exits 0 ([the run](../experiments/results/no-chroot-rung.txt)):
`system info --format '{{.Rung}} {{.EnteredRung}}'` under the fixture
prints `namespace userland`.

# T-1726: `exec` into a container ignores its `:ro` volumes and `--read-only`

**Source:** PodUtils/podrunner#62 (COORD-008 of podrunner, a message from
  a peer session); measured on the cloud host, 2026-11-11
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

On the loader family, `podvm run --rm -v DIR:/e:ro IMAGE sh -c
'echo x > /e/r.txt'` fails the write (EROFS), but after `podvm
run -d --name c -v DIR:/e:ro IMAGE sleep 30`, `podvm exec c sh
-c 'echo x > /e/w.txt'` exits 0 and `DIR/w.txt` exists
(measured, 2026-11-11). podrunner mounts the externals of the
runner as `/__e:ro`, so one step can change the code of the
next.

## Premise

`run` sets the read-only table `PODVM_RO` of the interposer
(`lifecycle::volume::read_only_env`, T-1655). An `exec` enters
the container's rootfs with the container's table of volumes.

## Approach

Keep the read-only part of the run in the container record and
set `PODVM_RO` for each `exec` of the container as `run` does;
an entry that cannot serve it refuses by name, as `run` does.

## Decision

No entry of a container serves a write under a `:ro` volume or
under `--read-only`.

## Prove

`cargo test -p podvm` exits 0 with a test of the exec
environment of a container with a `:ro` volume, and
`PODVM_356_MIRROR=1 sh experiments/356-no-chroot-rung.sh`
exits 0 with a clause where `exec` into a container with a
`:ro` volume fails a write there with EROFS and leaves no file
in the host directory.

## Correction

**Filed 2026-11-11.** From PodUtils/podrunner#62, reproduced the same day.

## Done

**Done 2026-11-11.** `cargo test -p podvm` exits 0 with
`an_exec_takes_the_read_only_table_of_its_container`, and
`PODVM_356_MIRROR=1 sh experiments/356-no-chroot-rung.sh` exits 0 ([the run](../experiments/results/no-chroot-rung.txt)): in clause 35 `exec` into a container with
`-v DIR:/e:ro` fails its write with exit 1, and DIR has no file.

**Partial, 2026-11-11.** The record of a detached run keeps `PODVM_RO` in its
environment; `exec` now takes it (`lifecycle::volume::container_read_only`,
called in `crates/podvm/src/exec/enter.rs`), drops a caller's own value, and
refuses by name on an entry with no read-only layer. `cargo test -p podvm`
exits 0 with `an_exec_takes_the_read_only_table_of_its_container`. On the
fixture, `exec` of a container with `-v DIR:/e:ro` answers "Read-only file
system" and DIR stays empty. Remaining: the run of experiment 356 with
clause 35.

# T-1745: A Rust call for `run` with a typed request that returns the record of `--report`

**Source:** PodUtils/podcrates#124 (the asks of podswarm to podvm, a message from a
  peer session; PodUtils/podcrates#107 is its tracker), ask V-1
**Category:** cli
**Milestone:** none
**Priority:** P3
**Effort:** L
**Status:** done

## Problem

A podswarm worker runs podvm as a program and parses its CLI. The flags
change at each beta (the ruling "Compatibility", 2026-11-05), so a worker
that parses them can break at each beta.

## Premise

`run --report PATH` writes one JSON record for each run (T-1695). The
steps of `run` are functions of the crate `podvm`, but no public call
takes a typed request and gives that record.

## Approach

A public module of the crate `podvm` with a request type (image, argv,
environment, mounts, limits, boundary) and a call that runs it and gives
the record of `--report`. The CLI of `run` becomes a caller of the same
call.

## Decision

The call is a library call of podvm, not a crate of podcrates: it holds
the ladder and the rungs of podvm. podswarm takes it by git tag.

## Prove

`cargo test -p podvm` exits 0, with a test that starts `true` through the
call and reads its record (exit code 0, the entered rung)

## Correction

**Amended 2026-11-13.** The call is the crate `podvm-api`, not a public
module of the crate `podvm`, and it spawns the podvm binary of the same
version (`docs/decisions.md`, call C20): a run in the caller's process
would make the caller the subreaper of the payload's tree, arm
`PR_SET_PDEATHSIG` on its thread and give the payload its streams. The
CLI of `run` stays the one path of a run; the crate holds the map of a
typed request to its argv, and podvm's parity test holds the map.

## Done

**Done 2026-11-13.** `crates/podvm-api` (one dependency, `serde_json`):
`Run` (image, command, environment, volumes, workdir, labels, ulimits,
timeout, tier, confine, pull) with `check`, `argv`, `job` and `run`; `Job`
(a private directory of mode 0700, the env file of mode 0600, the
`Command` that the caller can change) and `Report` (the record of layout
1; another version is refused). `cargo test -p podvm-api` passes (4
tests). `cargo test -p podvm` passes with
`a_run_through_the_api_gives_its_record` (`tests/api.rs`: an imported
one-file image runs through the call, the record names the rung, the
labels and exit code 0 and holds no value of the environment; a missing
image gives a record with `refused`) and
`each_flag_of_podvm_api_has_a_served_run_row`, which fails with
`--workdir` renamed in the crate.


# T-1747: `--memory`, `--cpus` and `--pids-limit` by cgroup2 where a subtree is delegated

**Source:** PodUtils/podcrates#124 (the asks of podswarm to podvm, a message from a
  peer session; PodUtils/podcrates#107 is its tracker), ask V-3
**Category:** cli
**Milestone:** none
**Priority:** P3
**Effort:** M
**Status:** done

## Problem

`run` refuses the cgroup flags by name. podswarm wants `memory.max` for
its boundaries `sandbox` and `vm`, so that a limit is enforced by the
kernel and not only polled by its keeper. The same limits serve G-12 of
PodUtils/podcrates#36 (podrunner).

## Premise

A user with no root can write a cgroup2 subtree only where systemd or the
host delegated it (`cgroup.subtree_control` and write access to the
directory). The probe of podvm does not report that today.

## Approach

The probe reports a delegated subtree. `run` makes one child cgroup for
each run there, writes `memory.max`, `cpu.max` and `pids.max`, and moves
the payload into it before the exec. With no delegation, each flag stays
refused by name. A run over its memory limit ends with a named reason
(`memory.events`, `oom_kill`).

## Decision

podvm writes no cgroup outside a delegated subtree, and a flag never
becomes a silent no-op.

## Prove

`cargo test -p podvm` exits 0, with a test that a run over `--memory` ends
with the named reason where a subtree is delegated, and a test that each
flag is refused by name where none is

## Correction

**Amended 2026-11-13.** The cloud host cannot prove this entry: its
`/sys/fs/cgroup` is cgroup v1, and its cgroup2 mount
(`/sys/fs/cgroup/unified`) has only the controller `hugetlb`. The Prove
needs a host with a delegated cgroup2 subtree with `memory`, `cpu` and
`pids`, for example a hosted runner of GitHub (cgroup2 with each
controller) in a workflow of this repository.

**Amended 2026-11-13, later.** A second lane: since T-1780 each guest of
the machine tier mounts cgroup2 at `/sys/fs/cgroup` with `cpuset`, `cpu`,
`io`, `memory`, `hugetlb` and `pids` (experiment 447, clause 1), so a
podvm in a guest on the cloud host can hold the Prove as root. The
report of a delegated subtree belongs to the probe of `pod-hostprobe`
(PodUtils/podcrates); ask it there first.

**Amended 2026-11-15.** The ask is COORD-125 (issue 390): a leg of
`pod-hostprobe` that reports a delegated cgroup2 subtree, its path and its
controllers, or the reason for none. podvm keeps the child cgroup of each
run and the read of `memory.events`.

## Done

**Done (2026-11-16).** Run 43767666467 (`kvm.yml`, request 434, `7a6c1edb`), job `cgroup`, experiment 459 in a delegated subtree on a runner with a swap file: clause 1 PASS (`run -d --memory 64m --cpus 0.5 --pids-limit 32` made the leaf `podvm-ci/podvm-eccc2908b1b8` beside the cgroup of the shell, with `memory.max` 67108864, `cpu.max` "50000 100000", `pids.max` 32 and 3 processes); clause 2 PASS (`run --rm --pids-limit 16` of 40 children exits 2 with the line of the failed fork); clause 3 PASS (`run --rm --memory 32m` of a shell that holds 200 MB exits 137 and names "oom_kill 1", now that `memory.swap.max` holds the value of `--memory`); no leaf stayed. PASS.

**Partial (2026-11-15).** podvm takes podcrates `v0.51.0`, whose `pod-hostprobe::cgroup` reports a delegated cgroup2 subtree (COORD-125). `crates/podvm/src/run/cgroup.rs`: early in `prepare` (before any pull), a native `run` or `run -d` with `--memory`, `--cpus` or `--pids-limit` finds the delegated directory, needs only the controllers of the flags given (systemd delegates memory and pids by default), and makes them reach a child of the directory or, where the directory holds a process (the scope of a shell), of its parent; else it refuses by name with exit 125 (no delegation, a cgroup v1 host, `create`, the guest tiers). Right before the payload or its launcher is forked, podvm makes the leaf `podvm-ID`, writes `memory.max`, `cpu.max` and `pids.max`, and moves itself in (`0` to `cgroup.procs`), so the run inherits it; at its exit (`atexit`, only in that process) it names an OOM kill from `memory.events`, moves back, and removes the leaf; each later use removes the empty `podvm-*` leaves of ended detached runs. On the cloud host (cgroup v1 hybrid) `run --memory 64m` refuses: "none: /sys/fs/cgroup is not cgroup2". The test `the_limits_become_the_files_of_the_leaf` holds the values. Remaining: the Prove on a host with a delegated subtree: experiment 459 in the job `cgroup` of `kvm.yml` (dispatch with `only=cgroup`), which makes the layout of a systemd user session on a runner.

**Partial (2026-11-15, later).** Run 43716914244 (`kvm.yml`, `only=cgroup`, request 415) on a runner with a delegated subtree: clause 1 PASS (`run -d --memory 64m --cpus 0.5 --pids-limit 32` made the leaf `podvm-ci/podvm-8b5218a140da` beside the cgroup of the shell, with `memory.max` 67108864, `cpu.max` "50000 100000", `pids.max` 32 and 2 processes in it); clauses 2 to 4 FAIL: a foreground run kept podvm itself in the leaf, so its threads counted against `pids.max` (podvm exited 125) and its memory against `memory.max`, and a leaf stayed. podvm now leaves the leaf right after the payload is spawned (`run::cgroup::leave`, from `take_hold`), so the leaf holds the payload and its children only. Experiment 459 prints the stderr of a failed clause and the processes of a leaf that stayed. Remaining: the rerun of the job.

**Partial (2026-11-15, rerun).** Run 43726504386 (`kvm.yml`, `only=cgroup`, request 418, beta.23): clause 1 PASS again; clause 3 PASS (`--memory 16m` with a payload over it: exit 137, "oom_kill 2" named); no leaf stayed. Clause 2 FAIL: a foreground `run --pids-limit 32` made its leaf under the cgroup of the shell (`podvm-ci/shell/podvm-*`) and the move into it gave EOPNOTSUPP. `pids` and `cpu` enable on a cgroup that holds a process, so the step "the directory, else its parent" took the directory of the shell. `limits` now skips a directory that holds a process: podvm's own cgroup, or one whose `cgroup.procs` names a process. Remaining: the rerun of the job.

**Partial (2026-11-15, second rerun).** Run 43740331439 (`kvm.yml`, request 432, `283e3492`): clause 1 PASS; clause 2 PASS now (`--pids-limit 16`: exit 2 with the line of the failed fork); clause 3 FAIL: `run --rm --memory 32m` of a shell that holds 200 MB exited 0 with nothing on stderr, where run 43726504386 gave 137 and named the OOM kill. The cause is not known yet: the change of the parent does not touch a `--memory` run (its leaf goes to the parent in both runs). Experiment 459 now makes the payload name its cgroup and its size on stderr, and prints `/proc/swaps` on a failure. Remaining: the next run of the job.

**Partial (2026-11-15, swap).** Run 43754060132 (request 433): clauses 1 and 2 PASS; clause 3 FAIL, now with the cause: the payload ran in the leaf (`0::/podvm-ci/podvm-2fb8e72367f2`) and held all 200 000 000 bytes under `memory.max` 32 MiB, as the runner has a swap file of 3 GiB (`/swapfile`) and podvm left `memory.swap.max` unbounded. Run 43726504386 passed it by chance of the runner. podvm now writes `memory.swap.max` with the value of `--memory`, as docker's default (`--memory-swap` twice `--memory`, so swap as large as the memory), where the kernel has the file. Remaining: the next run of the job.

# T-1752: A versioned JSON Schema for the record of `run --report`, published in each release

**Source:** PodUtils/podcrates#124 (the asks of podswarm to podvm, a message from a
  peer session; PodUtils/podcrates#107 is its tracker), ask V-8
**Category:** cli
**Milestone:** none
**Priority:** P3
**Effort:** M
**Status:** done

## Problem

podswarm reads the record of `run --report` and the JSON of `probe
--json`, and must refuse a version that it does not know. Neither record
names a schema version, and no schema is in the release.

## Premise

T-1714 holds the half of `probe --json`: it waits for the schema of
`pod-hostprobe` (podcrates@T-107). The record of `--report` is podvm's own
(T-1695).

## Approach

A schema file of the record of `--report` in the tree, a field
`schema_version` in each record, and the schema file as an asset of
`release.yml`. A test validates a record against the schema.

## Decision

The half of `probe --json` stays T-1714.

## Prove

`cargo test -p podvm` exits 0, with a test that each record of `run
--report` names its schema version and validates against the schema file
of the tree

## Done

**Done 2026-11-13.** The record of `run --report` named its layout
version already (`schema`, `SCHEMA` = 1, T-1695).
`crates/podvm/schemas/run-report.v1.schema.json` is the JSON Schema
(draft 2020-12) of version 1: each key required, no other key, the type
of each value, and `schema` the constant 1. `cargo test -p podvm` exits 0
with
`each_record_validates_against_the_schema_of_its_version`: the records of
a run, a refusal and a detached run have the keys of the schema and the
type of each property; with a key removed from the schema the test fails.
The x86_64 leg of `nightly.yml` stages the file as the asset
`podvm-run-report.v1.schema.json` with its `.sha256`, and the publish job
signs it with the binaries; the first release after this commit carries
it. The half of `probe --json` stays T-1714.


# T-1757: `-u` is dropped on the namespace rung when the image has an ENTRYPOINT: the payload runs as root

**Source:** experiment 443 (`experiments/443-qa-surface.sh`, the QA pass of 2026-11-13, [the run](../experiments/results/qa-surface.txt))
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`run -u 1000 node:22-slim id -u` gives 0 on the namespace rung, with no message. With `--entrypoint id` it gives 1000.

## Premise

The path of the image's ENTRYPOINT (`docker-entrypoint.sh`) loses the user of `-u`.

## Approach

Apply `-u` to the argv that the ENTRYPOINT makes, on each rung; a test of the plan with an ENTRYPOINT and `-u`.

## Decision

The fix in the CLI is podvm's; a cause in a crate of podcrates goes there as a COORD issue.

## Prove

`sh experiments/443-qa-surface.sh` gives PASS for the rows `run.user-entrypoint.ns`, `run.user-node.ns`, and a test of the CLI holds the fix

## Done

**Done 2026-11-13.** `classify` of `crates/podvm/src/interpose.rs` follows
the `#!` line of the first program (`interpose/shebang.rs`), so `-u` reaches
a payload whose ENTRYPOINT is a script; where `-u` cannot reach the
payload, the run refuses at 125. The rerun of experiment 443 ([the run](../experiments/results/qa-surface.txt))
gives PASS for `run.user-entrypoint.ns` and `run.user-node.ns`.

# T-1760: `-t` gives no terminal on the namespace rung, and says nothing

**Source:** experiment 443 (`experiments/443-qa-surface.sh`, the QA pass of 2026-11-13, [the run](../experiments/results/qa-surface.txt))
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

`script -qc 'podvm run --rm -t alpine tty'` prints `not a tty` with exit 0 on the namespace rung; with no terminal `-t` exits 1 with no message on both rungs.

## Premise

The namespace rung does not allocate a pty for `-t`.

## Approach

Allocate the pty on each rung that runs `-t`, and refuse by name where stdin is not a terminal, as docker does.

## Decision

The fix in the CLI is podvm's; a cause in a crate of podcrates goes there as a COORD issue.

## Prove

`sh experiments/443-qa-surface.sh` gives PASS for the rows `run.tty.ns`, `run.tty-term.ns`, `run.tty.ul`, and a test of the CLI holds the fix

## Done

**Done 2026-11-13.** podcrates `v0.38.0` (PodUtils/podcrates#136, its
podcrates@T-504) binds the host's `/dev/pts` on the `/dev/pts` of the image
in the namespace rung, where that directory exists, and podvm's completion
now makes `dev/pts` (mode 755, the row `dev-pts` of
`crates/podvm-complete/src/shm.rs`). On the namespace rung of the cloud
host, `script -qc "podvm run --rm -t alpine tty"` prints `/dev/pts/1`; the
test `dev_shm_is_made_once_and_never_through_a_link` holds the directory.

**Partial 2026-11-13; the rest waited for podcrates.** A foreground `run
-t` opens a pty of the host's `/dev/ptmx` (`crates/podvm/src/run/pty.rs`),
hands its slave to the payload as descriptors 0, 1 and 2, and relays the
master to podvm's stdout and podvm's stdin to the master. Where podvm's
stdin is a terminal, the pty takes its window size and that terminal is
raw for the run (the `Raw` guard of the machine tier). The relay drains
for at most 2 s after the payload exits. By hand on the cloud host, with
no terminal: `run --rm -t alpine sh -c 'test -t 1 && echo tty; test -t 0
&& echo in'` prints `tty` and `in` on both rungs, and under `script` the
userland rung's `tty` prints `/dev/pts/1`. The test
`a_pty_gives_a_terminal_to_its_slave` holds the pty.

Open: `run.tty-term.ns`. On the namespace rung `ttyname` finds no name:
the root has no /proc and no /dev/pts, which are mounts of `pod-enter`.
COORD-073 (issue 296) asks for both. The slave is not the controlling
terminal: `pod-enter` makes no session, so job control of an interactive
shell does not work; `exec -t` keeps the terminal of the caller.

# T-1761: `-v`, `--tmpfs` and `--read-only` are refused on the namespace rung with a message that names the chroot rung

**Source:** experiment 443 (`experiments/443-qa-surface.sh`, the QA pass of 2026-11-13, [the run](../experiments/results/qa-surface.txt))
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

On the namespace rung, which can mount, `run -v HOST:GUEST`, `:ro`, `--tmpfs` and `--read-only` exit 125: "this host permits chroot(2), so podvm enters the chroot rung ... podvm cannot mount(2)". `--tmpfs` names its internal path of the store in the error.

## Premise

`crates/podvm/src/lifecycle/volume.rs` decides on chroot and not on the entered rung.

## Approach

Bind-mount volumes (read-only for `:ro`), mount the tmpfs and remount the root read-only in the namespace rung; decide the refusal on the entered rung.

## Decision

The fix in the CLI is podvm's; a cause in a crate of podcrates goes there as a COORD issue.

## Prove

`sh experiments/443-qa-surface.sh` gives PASS for the rows `run.vol.ns`, `run.vol-ro-read.ns`, `run.vol-ro-write.ns`, `run.vol-file.ns`, `run.vol-ls.ns`, `run.vol-wd.ns`, `run.vol-deb.ns`, `run.vol-ro-write-deb.ns`, `run.tmpfs.ns`, `run.tmpfs-tmp.ns`, `run.readonly.ns`, `run.readonly-tmpfs.ns`, `run.readonly-deb.ns`, `run.confine-vol.ns`, and a test of the CLI holds the fix

## Done

**Done 2026-11-13.** A run with `-v`, `--tmpfs` or `--read-only` asks
for the userland loader family also where chroot(2) works
(`decide_entry_prefer` in `crates/podvm/src/lifecycle/entry.rs`, called
from `crates/podvm/src/run/prepare.rs`): its path table serves each
volume and the read-only layer with no mount(2). A payload that the loader
family cannot take enters the chroot rung as before; podvm then prints the
reason of the loader family and the refusal of the volume, which no longer
says that chroot is denied. `PODVM_443_ONLY=run sh
experiments/443-qa-surface.sh` gives PASS for each of the 14 rows of the
Prove on the namespace rung; the full capture comes with the rerun of
experiment 443 before the release. `cargo test --release -p podvm --test
volumes_default_rung` passes: the test imports an image of the host's
`cat`, `tee` and glibc, and runs `-v`, `:ro`, `--tmpfs` and `--read-only`
on the default rung, with no network.

# T-1765: `-e NAME` with no value does not pass the host's variable, and `exec` does not take the environment of `run`

**Source:** experiment 443 (`experiments/443-qa-surface.sh`, the QA pass of 2026-11-13, [the run](../experiments/results/qa-surface.txt))
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`FOO=x podvm run -e FOO alpine sh -c 'echo $FOO'` prints nothing; `exec` in a container of `run -d -e RV=v` does not see RV; on the namespace rung `exec` does not see the container's /tmp.

## Premise

The parse keeps `-e NAME` with no value as nothing; `exec` builds its environment from the image only and enters a new tmpfs.

## Approach

Pass `-e NAME` from the host's environment; give `exec` the environment of the record; enter the container's /tmp.

## Decision

The fix in the CLI is podvm's; a cause in a crate of podcrates goes there as a COORD issue.

## Prove

`sh experiments/443-qa-surface.sh` gives PASS for the rows `run.env-pass.ns`, `run.env-pass.ul`, `life.exec-env-run.ns`, `life.exec-env-run.ul`, `life.exec-sees-run-fs.ns`, and a test of the CLI holds the fix

## Done

**Done 2026-11-13.** The last clause came with podcrates `v0.37.0`
(PodUtils/podcrates#134, its podcrates@T-492): `exec` of a running container of the
namespace rung opens a pidfd of the payload and enters through
`spawn_joined`, which joins the payload's mount namespace
(`crates/podvm/src/exec/enter.rs`). A refused join is named by `pod-enter`,
which enters a namespace of its own. On the cloud host, `exec` in a
container of `run -d ... sh -c 'echo fromrun > /tmp/r; sleep 60'` prints
`fromrun`, and /proc is there.

**Partial 2026-11-13.** Done: `-e NAME`
and `--env=NAME` of `run` and `exec` take the caller's value, and an unset
NAME names nothing (`from_host` in `crates/podvm/src/run/parse/values.rs`;
the test `e_name_takes_the_value_of_the_caller`). `exec` of a container
takes the environment of its record without podvm's own variables
(`PODVM_*`, `LD_PRELOAD`), then its own `-e`
(`crates/podvm/src/exec/enter.rs`). On both rungs `FOO=hostval podvm run
-e FOO` prints `hostval`, and `exec -e XV=x` in a container of `run -d -e
RV=v` sees `RV=v XV=x`. `--env-file` keeps its rule of T-0801: a line
without `=` is refused.

Then open: `life.exec-sees-run-fs.ns`. The run's /tmp is a tmpfs in the
run's own mount namespace; COORD-074 (issue 297) asked podcrates for the
joined entry.

# T-1766: `--strict` and `probe` disagree with the rung that a run enters on the userland fixture

**Source:** experiment 443 (`experiments/443-qa-surface.sh`, the QA pass of 2026-11-13, [the run](../experiments/results/qa-surface.txt))
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

On the chroot-denied fixture `run --strict` exits 0 with warnings (experiment 356, clause 6, wants 125), and `probe` names `namespace` (or `supervise`) while each run enters `userland`.

## Premise

The probe's selection and the entered rung of T-1713 are two answers; `--strict` reads the selection.

## Approach

Make `--strict` and the probe's rung line read the entered rung; keep the selection as its own field.

## Decision

The fix in the CLI is podvm's; a cause in a crate of podcrates goes there as a COORD issue.

## Prove

`sh experiments/443-qa-surface.sh` gives PASS for the rows `run.strict.ul`, `run.strict-all.ul`, `sys.probe.ul`, `sys.probe-strict.ul`, `sys.info-consistent`, and a test of the CLI holds the fix

## Correction

**2026-11-13.** Half of the Problem was a stale expectation. Experiment
356, clause 6 (T-1415) says that `--strict` warns on the userland rung
where chroot is denied, because that rung is the best of the machine, and
that `--strict=all` refuses. The row `run.strict.ul` of experiment 443
wanted 125 from `--strict`; it now wants exit 0 with a warning of the
substitution class, and the new row `run.strict-all.ul` wants 125 from
`--strict=all`. `sys.info-consistent` fails no more: the parity text of
`run` that it read was corrected before this entry.

## Done

**Done 2026-11-13.** `probe` names the rung that `run` enters
(`to_entered` in `crates/podvm/src/system/df_info.rs`, beside
`entered_rung` of T-1713): where the probes select `namespace` or
`supervise` and chroot is denied, stdout, `--json` and `--strict` read
`userland`, and stderr names the selection. On the chroot-denied fixture,
`probe` prints `userland` and `probe --strict` exits 1; on the namespace
rung of the cloud host, `probe` prints `namespace` and `probe --strict`
exits 0. `run --strict` on the fixture exits 0 with 4 warnings of the
substitution class, and `run --strict=all` exits 125. The test
`probe_names_the_entered_rung` holds the rung. The selection of the probes
stays in `pod-hostprobe`, and the namespace rung there does not ask
for chroot; podvm reads it through T-1713, so it asks podcrates for no
change. Experiment 443 runs the five rows again before the release.

# T-1769: An unknown verb or flag prints the whole usage

**Source:** experiment 443 (`experiments/443-qa-surface.sh`, the QA pass of 2026-11-13, [the run](../experiments/results/qa-surface.txt))
**Category:** cli
**Milestone:** none
**Priority:** P3
**Effort:** S
**Status:** done

## Problem

`podvm frobnicate` and `run --foo` print more than 40 and 150 lines; each error ends with "podvm: invoked as ./podvm"; `profile list` breaks its columns on long names.

## Premise

The refusal prints the usage of the verb in full.

## Approach

Print one line that names the flag or the verb and the help command, and size the columns of `profile list` to the names.

## Decision

The fix in the CLI is podvm's; a cause in a crate of podcrates goes there as a COORD issue.

## Prove

`sh experiments/443-qa-surface.sh` gives PASS for the rows `sys.unknown-verb-out`, `sys.unknown-flag-short`, `sys.profile-cols`, and a test of the CLI holds the fix

## Done

**Done 2026-11-13.** Three parts:

- An unknown verb prints one line that names `podvm --help` (48 lines
  before), and an unknown flag prints its refusal, the synopsis of the
  verb and `podvm VERB --help` (163 lines for `run` before):
  `short_usage` in `crates/podvm/src/parity/lookup.rs`, used by `admit`
  and `refuse_member`. The line "podvm: invoked as ..." prints only where
  argv0 does not end in `podvm`, its use under another name (T-0803).
- `profile list` sizes its name column to the longest name.
- `names::start` (`crates/podvm/src/names.rs`) puts SIGPIPE back to its
  default at the start: `podvm profile list | head` panicked on the closed
  pipe, and now ends quietly with the status of SIGPIPE, as each Unix tool
  does.

The test `tests/short_refusals.rs` holds the short refusals. Experiment 443
runs the three rows again before the release.

# T-1772: `-w` with a directory that the image lacks is refused; docker creates it

**Source:** experiment 443 (`experiments/443-qa-surface.sh`, the rerun of 2026-11-13, [the run](../experiments/results/qa-surface.txt))
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

`podvm run --rm -w /newdir alpine pwd` exits 125: "the working directory
"/newdir" ... is not a directory in the image: docker creates it, and the
entry refuses it instead". docker prints `/newdir`.

## Premise

T-1412 chose to refuse a missing working directory, so that a payload
never starts in the wrong directory. Each run has a private rootfs, so
podvm can make the directory there before the check, as docker does.

## Approach

Before `check_workdir`, make each missing component of an absolute working
directory in the rootfs, following no link; leave a path in a volume to
the volume. A file or a link of the image on the way still refuses.

## Decision

The refusal of T-1412 stays for a path that escapes, loops, or is a file.

## Prove

`sh experiments/443-qa-surface.sh` gives PASS for the rows `run.workdir-new.ns` and `run.workdir-new.ul`, and a test of the CLI holds the fix

## Done

**Done 2026-11-13.** `make_workdir` in `crates/podvm/src/lifecycle/volume.rs`
runs before `check_workdir` in `crates/podvm/src/run/prepare.rs`: it makes
each missing component of an absolute working directory in the rootfs,
follows no link, refuses a `.` or `..` component before it makes anything,
and leaves a path in a volume to the volume. `run --rm -w /newdir alpine
pwd` prints `/newdir` on the namespace rung and on the chroot-denied
fixture. The test `a_missing_workdir_is_made_and_never_through_a_link`
holds it; its first form found that `/a/../b` made `a`, and the walk now
reads each component first.

# T-1775: `cp` into a running container of the namespace rung writes under the run's tmpfs

**Source:** experiment 443 (`experiments/443-qa-surface.sh`, the second rerun of 2026-11-13, [the run](../experiments/results/qa-surface.txt))
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

After T-1765, `podvm cp FILE NAME:/tmp/F && podvm exec NAME cat /tmp/F`
fails on the namespace rung: `exec` joins the payload's mount namespace,
where /tmp is the run's tmpfs, and `cp` wrote into the /tmp of the rootfs
under it. The row `life.cp-in.ns` passed before T-1765.

## Premise

The namespace rung mounts its tmpfs on the host path of the rootfs's /tmp,
inside the payload's mount namespace, so a process that joins that
namespace sees the tmpfs at the same host path.

## Approach

`cp` joins the payload's mount namespace before the copy, as `exec` does;
the local path is made absolute first, because `setns` moves the working
directory.

## Decision

A refused join copies into the rootfs, as before T-1765.

## Prove

`sh experiments/443-qa-surface.sh` gives PASS for the row `life.cp-in.ns`, and a test of the CLI holds the fix

## Done

**Done 2026-11-13.** `copy_named` in `crates/podvm/src/lifecycle/wait_rm_cp.rs`
calls `join_mounts` (`crates/podvm/src/exec/enter.rs`: a pidfd and
`setns(CLONE_NEWNS)`) for a running container of the namespace rung, after
it makes the local path absolute. On the cloud host, `cp cpin.txt
qa-c:/tmp/cpin.txt` (a relative local path) then `exec qa-c cat
/tmp/cpin.txt` prints `cpin`, and `cp qa-c:/tmp/r` copies the file that the
run wrote to its /tmp. `PODVM_443_ONLY=life sh
experiments/443-qa-surface.sh` on this binary gives PASS for each of its 76
rows, `life.cp-in.ns` and `life.exec-sees-run-fs.ns` among them.


# T-1783: Nine verbs print a usage error to stdout

**Source:** PodUtils/podvm#334 (a report of Nemo-010 on `v0.2.0-beta.14`)
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

`save`, `import`, `start`, `logs`, `stop`, `kill`, `restart`, `wait` and
`rm` printed their usage to stdout when an argument was missing, while
sixteen other verbs used stderr. `podvm save > image.tar` with no image
wrote 415 bytes of usage into the file, which `file` named ASCII text.

## Premise

The `--help` branch and the missing-argument branch of each verb were
two prints of the same text.

## Approach

A usage error goes to stderr with its exit code; `--help` stays on
stdout with exit 0.

## Decision

One rule for each verb, as the sixteen others already do.

## Prove

`cargo test -p podvm --test usage_stream` exits 0: each of the nine verbs with no argument leaves stdout empty and names the usage on stderr, and `--help` writes it to stdout with exit 0

## Done

**Done 2026-11-14.** `save_load.rs`, `lifecycle.rs`, `logs_stop.rs` and
`wait_rm_cp.rs` print the missing-argument usage with `eprint!`; `wait`
now splits its empty case from its `--help`. The test
`a_usage_error_leaves_stdout_empty_and_help_writes_it` passes; by hand,
each of the nine prints 0 bytes to stdout with no argument and the same
usage to stdout with `--help`.


# T-1801: `--report` after the image is read as podvm's, so a payload argument overwrites a host file

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), F-02 (CODE-02; verify item 4a)
**Category:** cli
**Milestone:** none
**Priority:** P0
**Effort:** S
**Status:** done

## Problem

`podvm run alpine:3.20 true --report $PWD/important.txt` exits 0 and
replaces `important.txt` with the JSON report; the payload also gets
`--report`. `podvm run --name --report alpine:3.20 cmd` writes a report
to a file named `alpine:3.20` and names the container `--report`. The
help of `run` says that parsing stops at the image name.

## Premise

`path_in` (`crates/podvm/src/run/report.rs:178`) scans each argument up to
`--`, the payload's included, before the parser, and does not know which
flags take a value. `run` calls it first
(`crates/podvm/src/run/foreground.rs:119`). `Report::write` renames over
the target.

## Approach

Delete the scan. The parser of `run` returns the report path in `Opts`,
also for a refusal after the parse (a `Result` that carries the path).
A refusal before the parser knows the path writes no report.

## Decision

One parser decides which words are podvm's. The QA patch 0002 stops the
scan at the image instead; that keeps two parsers, so this entry does
not take it as is.

## Prove

`cargo test -p podvm --bin podvm report_path` exits 0, with tests that `run IMG true --report F` and `run --name --report IMG cmd` write no file F and no file named after the image, and that `run --report F IMG true` writes F

## Done

**Done 2026-11-14.** `run/report.rs` has no scan before the parse now:
the parser of `run` notes the path when it reads `--report` or
`--report=` (`note_path`), and `run` takes it at the end (`take_path`).
The test `report_path_is_the_parsers` gives no path for
`IMG true --report F`, for `--name --report IMG cmd` and after `--`,
and the path for `--report F IMG` and for a refusal after the flag. By
hand with the built binary: the payload got `--report PATH` as its
argument and `important.txt` kept its text; `--name --report IMG true`
named the container and wrote no file; `--report F IMG true` wrote F;
`--report F --timeout abc IMG true` exited 125 and F held
`"refused": 125`. Experiment 426 passes its 4 clauses. Experiment 443
has the row `run.report-payload` on both rungs.


# T-1802: A run refused before `prepare` writes the `-e` values into its report

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), F-03 (CODE-03, RUNS-03 first half; verify item 4b)
**Category:** cli
**Milestone:** none
**Priority:** P0
**Effort:** S
**Status:** done

## Problem

`podvm run --report leak3.json --pull never -e API_TOKEN=s3cr3t nosuchimage:1 true`
exits 125 and the report holds
`"argv": ["--report", "leak3.json", "--pull", "never", "-e", "API_TOKEN=s3cr3t", ...]`.
The same podvm argv lands in the report of a flag error, an unpulled
image and a payload the entry cannot run. The schema says `argv` is the
command of the payload, and the help and `run/report.rs` say the report
holds no value of an environment variable.

## Premise

`Report::begin` (`crates/podvm/src/run/report.rs:60`) keeps the raw argv
of podvm; only `prepared` (`crates/podvm/src/run/report.rs:93`, called at
`crates/podvm/src/run/foreground.rs:145`) replaces it, and a refusal
never reaches it.

## Approach

`begin` keeps no argv. `argv` is the payload command from the parse when
the parse reached the image, and `null` before that. No field of the
report holds a value of `-e`, `--env` or `--env-file`.

## Decision

The schema already allows `null` (`podvm-run-report.v1.schema.json`).
Redaction as `NAME=<redacted>` (the QA patch) keeps podvm's flags in a
field that the schema defines as the payload's; this entry does not do
that.

## Prove

`cargo test -p podvm --bin podvm report_refusal` exits 0, with a test that a refused run with `-e K=canary-value` writes a report in which the bytes `canary-value` do not occur and `argv` is the payload command or `null`

## Done

**Done 2026-11-14.** `Report::begin` keeps no argv now. The parse of
`run` notes the image and the command of the payload (`note_parsed`),
and `run` puts them into the report of a run that a later step refused
(`Report::parsed`); `prepared` still gives them for each run that
prepared. A correction of the Premise: the schema
`podvm-run-report.v1.schema.json` declares `argv` an array with no
`null`, so a report written before the parse reached the image has
`"argv": []`, which keeps layout 1. The test
`report_refusal_holds_no_value_of_e` writes the report of a refused run
with `-e API_TOKEN=canary-value`, before and after the parse reached the
image: no `canary-value` in either, and `argv` is `["true"]` and `[]`.
By hand, the command of the report: exit 125, no `s3cr3t` in the file,
`argv` `["true"]`, the image named and `refused` 125. Experiment 426
passes; experiment 443 has the row `run.report-refused-env`.


# T-1811: `--podvm-net=V` and `--podvm-channel=V` are refused as "a bug in podvm", and so is `--podvm-tier` on `start`, `ps` and `rm`

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), F-12 (MACH-06; verify item 9)
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`podvm run --podvm-tier=machine --podvm-net=none alpine:3.20 true` exits
125 with "\"--podvm-net=none\" is in the parity table and this parser has
no arm for it. That is a bug in podvm (TODO/cli.md T-0801)". The same for
`--podvm-channel=...`, and for `podvm start --podvm-tier=machine nosuch`,
`ps --podvm-tier=machine` and `rm --podvm-tier=machine`. The forms with a
space work, and `--podvm-mem=128M` works.

## Premise

`crates/podvm/src/run/parse.rs:140` and `:147` match `--podvm-net` and
`--podvm-channel` only as a separate word; the `=` arms exist for tier,
mem, cpus, qemu-arg and confine (`crates/podvm/src/run/parse.rs:396`).
The lifecycle verbs admit the parity row of `--podvm-tier` and have no
arm for it.

## Approach

Split `--flag=value` once, at admission, for each flag that takes a value,
so that no arm needs its own `=` form. Give `start`, `ps` and `rm` an arm
for `--podvm-tier` that serves the tiers of T-1722 and refuses the others
by name, as a usage error.

## Decision

The message "a bug in podvm" stays only for a row that no parser admits.
T-1853 adds the check that each row takes both forms.

## Prove

`cargo test -p podvm --bin podvm eq_form` exits 0, with a test that `--podvm-net=none` and `--podvm-channel=P:H:N` parse as their space forms, and that `start --podvm-tier=machine X` gives a named usage refusal and not the T-0801 text

## Done

**Done 2026-11-14.** `run/parse.rs` takes `--podvm-net=none`,
`--podvm-net=V` (refused by name) and `--podvm-channel=V` as the space
forms, and `incus::intercept` refuses another tier than `incus` on `ps`,
`start`, `stop`, `rm`, `logs` and `inspect` by name with 125
(`other_tier`). Tests: `eq_form_of_the_machine_flags_parses_as_the_space_form`
and `eq_form_of_another_tier_on_a_lifecycle_verb_is_refused_by_name`. By
hand: `run --podvm-tier=machine --podvm-net=none` goes past the flag;
`start`, `ps` and `rm` with `--podvm-tier=machine` print "takes
--podvm-tier=incus only" and no T-0801 text. The general split of each
`--flag=value` at admission is T-1853.


# T-1815: `run -d -t` and `create -t` accept `-t` and never allocate a terminal

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), F-16 (CODE-07; verify item 16)
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`podvm run -d -t --name ttyd alpine:3.20 sh -c 'test -t 1 && echo TTY || echo NOTTY'`
exits 0, and `logs ttyd` prints `NOTTY`. No line says that `-t` was
dropped, and `inspect` records nothing. Where `/dev/ptmx` is unusable,
the same command is refused for a terminal that it would not use.

## Premise

The detached branch (`crates/podvm/src/run/foreground.rs:151`) never reads
`p.tty`; only the foreground branch does (`crates/podvm/src/run/foreground.rs:263`).
`create` takes the option set of `run`.

## Approach

Refuse `-t` with `-d` and on `create` by name, before the check of
`/dev/ptmx`, as `--tmpfs` is refused for a detached run.

## Decision

A detached terminal needs the launcher to hold the master; that is a
separate feature with its own entry if a user asks. An accepted flag
never does nothing (T-1421).

## Prove

`cargo test -p podvm --bin podvm detach_tty` exits 0, with tests that `run -d -t` and `create -t` exit 125 and name `-t`

## Done

**Done 2026-11-14.** `detached_tty` (`run/parse/values.rs`), called
by `parse` after each parse, refuses `-t` with `-d` and on `create` by
name with 125, before any check of `/dev/ptmx`. The test
`detach_tty_is_refused_by_name` refuses `run -d -t`, `run -dt` and
`create -t`, and keeps `run -t` a terminal. No experiment uses the pair.


# T-1816: A failed write to stdout aborts with SIGABRT, `images` exits 0 with its table lost, and `logs` exits 0 having written nothing

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), F-17 (CODE-09), CODE-08, MISC-07
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

`podvm version >/dev/full`, `probe`, `doctor`, `inspect IMG` and `ps` to
`/dev/full` exit 134 with "failed printing to stdout: No space left on
device" (measured again on `main` for `version`, 2026-11-14).
`podvm images >/dev/full` and `podvm logs NAME >/dev/full` exit 0 with no
byte written and no message (`images` measured on `main`). A refusal on a
full disk with an unwritable stderr also aborts.

## Premise

The print macros panic on a write error, and the release profile aborts
(`Cargo.toml`, `panic = "abort"`). `logs` discards the error
(`crates/podvm/src/lifecycle/logs_stop.rs:170`, `let _ = out.write_all`);
`images` discards the error of its writer.

## Approach

Each verb writes its answer through one checked writer at the verb
boundary. A write or flush error prints `podvm VERB: stdout: ERRNO` on
stderr (when stderr can take it) and exits 125. A failed write to stderr
does not change the exit code of the verb. T-1855 adds the scan for
`println!` in a verb and for a discarded write result.

## Decision

`panic = "abort"` stays: a panic is a defect, and a full disk is not a
panic.

## Prove

`cargo test -p podvm --test stdout_full` exits 0, with a test for `version`, `ps`, `images`, `inspect`, `probe` and `logs` with stdout on `/dev/full` (exit 125, the errno named, no SIGABRT)

## Done

**Done 2026-11-14.** `names/stdout.rs`: a panic hook, which `names::start`
installs, turns the panic of a print macro on stdout into exit 125 and
the line `podvm VERB: stdout: ERROR` before the abort runs; `exit` of
`main.rs` flushes stdout and gives 125 where the flush fails; `logs` and
`images` check their writes and their flush. A failed write is reported
once. The test `stdout_full_is_125_with_the_errno_named` runs `version`,
`ps -a`, `images` and `probe` with stdout on `/dev/full`: exit 125 and
one line with the errno each. By hand with the built binary, also
`inspect IMG`, `doctor`, `images --format` and `logs NAME`: 125 and one
line each; beta.15 aborted with 134 or exited 0. A deviation from the
Approach: a print macro that fails on stderr exits 125 with no line,
because the hook cannot return to the verb and stderr takes no line;
the code of the verb is lost there. T-1855 adds the scan of the source.


# T-1817: `run -t` never delivers end of input, so a payload that reads to the end blocks

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), F-18 (RUNS-27), RUNS-11 (disputed), MACH-13 item 5
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`timeout 5 podvm run -t alpine:3.20 cat </dev/null` ends at the outer
timeout (124), and so does `printf 'input\n' | podvm run -t alpine:3.20 cat`
after it prints `input`. A single `read` returns. The machine relay has
the same shape (not measured). RUNS-11 reports a NUL byte before the
first byte of a `-t` payload under `script -qec`, with a control that
shows no NUL for `script -qec "echo hi"`; the report refutes it as a
narration of `script`, and MACH-13 sees the same `^@` on the machine
console. The claim is disputed and not settled.

## Premise

The stdin thread of the relay (`crates/podvm/src/run/pty.rs`, the loop
after the master is cloned) drops its write clone on EOF, and the read
thread keeps another clone of the same master, so the slave never reads
0. The machine relay drops `w` and keeps `conn`
(`crates/podvm/src/machine/guest/tty.rs`).

## Approach

On EOF of stdin, write the VEOF character of the terminal (read from
termios, `0x04` by default) to the master, as the QA patch 0006 does; do
the same in the machine relay. Add a byte-exact test of the output of
`-t` with stdin from `/dev/null`, which settles the NUL claim.

## Decision

A pty has no half-close; VEOF is the terminal's own end of input.

## Prove

`cargo test -p podvm --test pty_eof` exits 0, with a test that `run -t IMG cat` ends with stdin from `/dev/null` and from a closed pipe, and that the output of `run -t IMG echo hi` is exactly `hi` and CR LF

## Correction

**Amended, 2026-11-14.** The test target `pty_eof` of the Prove was not
made: the test is the unit test `veof_ends_the_input_of_the_slave` of
`run/pty.rs`, on a real pty.

## Done

**Done 2026-11-14.** At the end of podvm's stdin, the relay of `-t`
(`run/pty.rs`) writes VEOF to the master, and one more after a partial
line; the relay of the machine tier (`machine/guest/tty.rs`) does the
same on its socket. The test `veof_ends_the_input_of_the_slave` checks
both cases on a real pty. By hand on the namespace rung: `run -t cat
</dev/null` ends at once with exit 0 (beta.17: the outer timeout, 124),
`printf 'input\n' | run -t cat` prints the line and ends, and a partial
line ends after `cat` prints it. The NUL claim: `run -t cat </dev/null`
writes 0 bytes, and `run -t echo hi` writes exactly `h i \r \n`; no NUL
on this rung. On the machine tier, `-t` with piped input ends in 3 s
(beta.17: 400 s, the outer timeout); the line itself does not come
back, which beta.17 did not do either: T-1885.


# T-1824: The machine notice ignores `-q`, and the banner is said to print "on every run" where runs are quiet by default

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), RUNS-14, MISC-10, benchmark P1 (`benchmarks/compare.md`, part C)
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

`podvm run --podvm-tier=machine -q alpine:3.20 echo qtest` still prints
"podvm run: machine tier: a guest under KVM ..." on stderr; `-q` is
documented as forcing silence. `system info --format '{{.Banner}}'` says
"printed on every run and exec", and the parity note of `run` says "The
banner names what the selected rung does not provide, on every run",
while a default run prints 0 bytes on stderr and the help of `-q` says
"Runs are already quiet by default". The benchmark report asks for one
line on the default path that names the rung and that it gives no
isolation.

## Premise

`crates/podvm/src/machine/guest.rs:347` prints the notice with no test of
the banner switch. The texts are `crates/podvm/src/system.rs:114` and
`crates/podvm/src/parity.rs:121`.

## Approach

Gate the machine notice on the same switch as the entry banner. Make the
two texts say "with `--verbose`". Write the question of a default line
for the owner in `docs/decisions.md`, with the recommendation: one line
on stderr only where the entered rung gives no isolation and stdout or
stderr is a terminal.

## Decision

Quiet by default stays until the owner answers; the texts must say what
the binary does now.

## Prove

`cargo test -p podvm --bin podvm banner_quiet` exits 0, with a test that the machine notice is not printed under `-q`, and `podvm system info --format '{{.Banner}}'` names `--verbose`

## Done

**Done 2026-11-15.** `machine/guest.rs` prints the notice of the machine
tier through `notice`, which returns nothing where the banner switch is
off (`complete::banner_loud`: `-q`, the store config, or no `--verbose`).
The texts of `system info` (`.Banner`), of the parity row of `run`, of
the help of `run` and of `exec.rs` say "with `--verbose`". The question
of a default line is Q8 of `docs/decisions.md`. `cargo test -p podvm
--bin podvm banner_quiet` exits 0, and `podvm system info --format
'{{.Banner}}'` prints "printed on a run and an exec with --verbose; -q
forces it off".


# T-1825: A `--report` that cannot be written exits 0, and the report of a detached run is never finished

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), RUNS-15, RUNS-16
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

`podvm run --report /no/such/dir/rep.json alpine:3.20 true` prints "the
report could not be written" and exits 0, so a caller that reads the exit
code believes it has a report. `podvm run -d --name rptto --timeout 1 --report r.json alpine:3.20 sleep 30`
ends `Exited (137)`, and the report keeps `exit_code: null`,
`signal: null`, `timed_out: false` and `ended` equal to `started`.

## Premise

`crates/podvm/src/run/foreground.rs:126` prints the write error as a
notice. The report is written once, before the launcher returns; the
launcher of a detached run never rewrites it.

## Approach

Check that the directory of the report path is writable before the run,
and refuse with 125 by name if not; a write that fails after the run
exits 125 with the payload code named on stderr. The launcher of a
detached run rewrites the report at the end of the payload with the
fields of the end, by the same atomic rename.

## Decision

The report is one document of the run (T-1695), so a detached run gets
its end; a start record is not a report.

## Prove

`cargo test -p podvm --test report_paths` exits 0, with a test that an unwritable report directory exits 125 before the payload runs, and a test that a detached run with `--timeout 1` leaves a report with `timed_out: true` and `signal: 9` after `wait`

## Correction

**2026-11-15.** The Prove names one test target, `report_paths`, for
both clauses. The clause of the detached run needs the launcher of
`podvm-supervise` to write the report, so its test comes with that
change.

## Done

**Done 2026-11-15.** The record of a detached run keeps the absolute
path of its report (`Hardening::report`). `pod_supervise` drops
`Payload::keep` after it wrote the end into the record, so a guard in it
(`launcher.rs`, `Finish`) writes the end into the report:
`podvm_supervise::report::finish` sets `exit_code`, `signal`,
`timed_out`, `ended` and the times, by an atomic rename. `run -d` calls
it again after its own write of the start, so a payload that ended first
gets its end too. `cargo test -p podvm --test report_paths` exits 0: the
unwritable directory (125, before the run), and `run -d --timeout 1`,
after `wait`, gives `timed_out: true`, `signal: 9` and `exit_code: 137`.
By hand on the cloud host: five `run -d ... sh -c 'exit N'` reports hold
N and an end time.

**Partial 2026-11-15.** The foreground half: `--report PATH` is refused
with 125 at the parse when the directory of a new PATH takes no file, or
an existing PATH does not open for append (`run/parse/values.rs`,
`report_path`), before an image is fetched and before the payload runs;
a write that fails after the run exits 125 and names the code of the
payload (`run/foreground.rs`). `cargo test -p podvm --test report_paths`
exits 0 (`/nonexistent/podvm/r.json`: 125, the image never reached). By
hand: `run --report /no/such/dir/rep.json alpine:3.20 sh -c 'echo ran'`
exits 125 and prints no `ran`; a report into a writable directory or an
existing file is written. The clause that remains: the launcher of a
detached run rewrites the report at the end of the payload, with
`timed_out` and `signal`.

# T-1827: A repeated `--ulimit` that raises a hard limit, `--ulimit nofile=-1` and a hard value over podvm's own all fail with a bare EPERM

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), RUNS-06, RUNS-07, RUNS-26
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

`--ulimit nofile=64 --ulimit nofile=128` exits 125 with
"setrlimit(RLIMIT_NOFILE): EPERM (1)"; the reverse order prints 64, and
podman takes the last value (128). `--ulimit nofile=-1` gives the same
EPERM as uid 1000 and as root on the namespace rung, although the help
says `-1` means no limit. `--ulimit nofile=64:1048577` over a hard limit
of 1048576 gives the bare EPERM; the parity note says such a value "is
refused by name".

## Premise

`pod-enter` applies each limit in order in the child (podcrates
v0.42.0, `src/launch.rs`), so the first call lowers the hard limit and
the second cannot raise it. `RLIM_INFINITY` over a finite hard limit
needs `CAP_SYS_RESOURCE`. podvm parses the values in
`crates/podvm/src/run/parse/values.rs:19` and checks no ceiling.

## Approach

In podvm: keep one value for each resource, the last one, before the
plan reaches `pod-enter`. Read the hard limit of podvm (`prlimit`) and
refuse a hard value over it by name with both numbers. Take `-1` as "the
hard limit that podvm has" when podvm cannot raise it, and say so on
stderr under `--verbose`. podvm asks podcrates to refuse a list with two
entries for one resource (proposed COORD issue).

## Decision

Docker and podman keep the last value for a resource. `-1` that cannot
be infinite takes the inherited hard limit, which is the largest value
the payload can have.

## Prove

`cargo test -p podvm --bin podvm ulimit_plan` exits 0, with tests that two `nofile` values leave the last, that `-1` resolves to the inherited hard limit, and that a hard value over it is refused with both numbers

## Done

**Done 2026-11-14.** `run/parse/values.rs` (`ulimit_plan`, `ulimits_of`)
keeps the last value of each resource before the plan (podcrates
`v0.45.0` refuses two limits of one resource), gives `-1` the hard limit
that podvm has where it is finite, and refuses a hard value over it as a
flag error with both numbers. `cargo test -p podvm --bin podvm
ulimit_plan` exits 0. By hand with `ulimit -Hn` 20000:
`--ulimit nofile=64 --ulimit nofile=128` gives 128 and the reverse 64;
`nofile=-1` gives 20000; `nofile=64:99999999` exits 125 with "the hard
value 99999999 is over the hard limit 20000 of RLIMIT_NOFILE".

# T-1828: `--add-host` takes a non-address, `-e =V` is dropped, `--env-file` removes quotes, and a repeated `--label` key keeps both values

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), RUNS-08, RUNS-09, RUNS-10, RUNS-19, `findings/code.md` "Not covered" (an `--add-host` with a newline)
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

`podvm run --add-host foo:notanip alpine:3.20 cat /etc/hosts` writes
`notanip foo`; podman refuses "invalid IP address in add-host". An
`--add-host` value with a newline or a space makes the whole hosts fixup
fail, so the name of the container is missing from `/etc/hosts`, exit 0,
visible only under `--verbose`. `-e =V` exits 0 and sets nothing; docker
and podman refuse it. `--env-file` with `B="two words"` gives
`B=[two words]`; docker and podman keep the quotes. `--label a=b --label a=c`
keeps both; podman keeps `a=c`.

## Premise

`add_host` (`crates/podvm/src/complete/strict.rs` then; `complete/add_host.rs` now) checks only for a
`:`. `from_host` (`crates/podvm/src/run/parse/values.rs:113`) takes each
string with a `=`, an empty name too. The quote removal is at
`crates/podvm/src/run/parse/values.rs:171`. `label`
(`crates/podvm/src/run/parse/values.rs:196`) keeps each value.

## Approach

Parse the address of `--add-host` as IPv4 or IPv6 and the name as a host
name; refuse anything else with exit 125, naming the value. Refuse an
empty name in `-e` as `--env-file` already does. Keep the value of an
`--env-file` line byte for byte after the trim of the line. Keep the last
value of a repeated label key in the record and the report.

## Decision

docker's behaviour for each of the four, measured by the QA on docker
26.1.5 and podman 5.4.2. The help of `--env-file` names the rule.

## Prove

`cargo test -p podvm --bin podvm run_values` exits 0, with tests for `foo:notanip` and a value with a newline (refused, value named), `-e =V` (refused), `B="two words"` (quotes kept) and `a=b a=c` (one label, `a=c`)

## Done

**Done 2026-11-15.** `--add-host` takes a host name and an IPv4 or IPv6
address (or `host-gateway`), and refuses anything else with exit 125
naming the value (`complete/strict.rs`, `check_add_host`); `-e` and
`--env` refuse an empty name (`env_arg`, `run` and `exec`); `--env-file`
keeps the value of a line byte for byte, quotes too; a repeated
`--label` key keeps its last value (`push_label`). The help of `run` and
the parity note of `--env-file` name the rule. `cargo test -p podvm
--bin podvm run_values` exits 0; the test of `--env-file` of T-0801 now
expects the quotes. By hand with `mirror.gcr.io/library/alpine:3.20`:
`--add-host foo:notanip` and `-e =V` exit 125 with the value named;
`--add-host foo:10.1.2.3` writes `10.1.2.3 foo` into `/etc/hosts`.

# T-1829: Refusals of `run` lead with the wrong cause or name the wrong spelling

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), RUNS-21, RUNS-22, RUNS-24, RUNS-25, MACH-13 item 1, `findings/life.md` coverage row `logs --tail -1`, verify V-1 (the `,` separator)
**Category:** cli
**Milestone:** none
**Priority:** P3
**Effort:** S
**Status:** done

## Problem

`podvm run` with no image prints the whole help, 11 521 bytes, to stderr
with exit 1; an unknown flag prints one line with exit 125. `podvm run --env`
says "-e needs a value"; docker says `--env`. A missing `--entrypoint`
program on the userland rung leads with "chroot(2) is denied on this
machine" before "names no file in the image". `--security-opt
no-new-privileges=bogus` is refused as if the option had no backend.
`--podvm-confine read=/definitely-not-in-image` names the host path of
the tree. `logs --tail -1` says "unknown option \"-1\"". A confine spec
with `,` in place of `;` is refused as "the path \"exec=/bin\" of read is
not absolute", which does not name the separator.

## Premise

`crates/podvm/src/run/parse.rs:431` prints the flag as the parser stored
it. The texts of the entrypoint, security-opt and confine refusals are in
`crates/podvm/src/run/parse/values.rs` and `crates/podvm/src/lifecycle/confine.rs`.

## Approach

With no image: print the usage line and "an image is needed", exit 1.
Name the spelling that the caller used. Put the image check before the
chroot sentence. For `no-new-privileges=X`, say that X is not `true` or
`false`. Name the guest path in a confine refusal. Name `;` as the
separator when a rule value holds `=`. Say that `--tail` takes a count of
zero or more.

## Decision

Text only; no exit code changes. The exit 1 for no image
matches docker 26.1.5.

## Prove

`cargo test -p podvm --bin podvm refusal_text` exits 0, with a test for each of the seven texts above

## Correction

**Corrected 2026-11-15.** Six of the seven texts come from the binary,
so their test is the integration test `tests/refusal_text.rs`; the text
of the entrypoint on the userland rung needs chroot denied, so its test
is the unit test `lifecycle::tests::script::refusal_text_leads_with_the_missing_program`.

## Done

**Done 2026-11-15.** `run` with no image prints the usage line and "an
image is needed" with exit 1 (`run/parse.rs`, `no_image`). A flag with no
value names the spelling of the caller (`--env needs a value`). A missing
program of the userland rung leads its refusal, before the chroot
sentence (`lifecycle/script.rs`). `no-new-privileges=X` says that X is not
true or false. A confine rule with `=` in its value names `;` as the
separator (`podvm-enter/src/confine.rs`), and a path that the image lacks
is named by its guest path (T-1888). `logs --tail -1` says that `--tail`
takes a non-negative count: `parity::expand` and `admit_all` take the word
after a valued long flag as its value. `cargo test -p podvm --bin podvm
refusal_text` and `cargo test -p podvm --test refusal_text` exit 0.


# T-1830: A `--tmpfs` run leaves its map in the record, so a later `exec` cannot see the path

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), RUNS-05 (tester-reported, not re-run by the report owner)
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

`podvm run --name tmptmp --tmpfs /tmp alpine:3.20 sh -c 'echo hi > /tmp/x'`
works, and then `podvm exec tmptmp ls -la /tmp` prints
"ls: /tmp: No such file or directory". The same for `--tmpfs /etc`. The
record keeps `PODVM_MAPS=...,/tmp:/.../tmpfs/25983/0`, and the run removed
that directory at its end. A control with `--tmpfs /mnt/x` keeps `/etc`
and `/tmp`.

## Premise

`add_tmpfs` (`crates/podvm/src/run/acquire.rs:172`) adds the map to the
environment that the record keeps, and `exec` into a container reuses
that environment.

## Approach

Keep the tmpfs maps out of the environment in the record, or rebuild the
maps of an `exec` from the record without the tmpfs entries.

## Decision

A tmpfs ends with its run, as the help says; `exec` after it sees the
tree of the image.

## Prove

`cargo test -p podvm --test tmpfs_exec` exits 0, with a test that `exec` after a named `run --tmpfs /tmp` lists `/tmp` of the tree

## Done

**Done 2026-11-14.** `exec` drops from the volumes of the record each
`--tmpfs` directory of the store that no longer exists (it ended with
its run) and each device pair of T-1774, which `maps` adds again
(`exec/enter.rs`, `lifecycle/volume.rs` `is_device_pair`). During a
foreground run, which `exec` reaches since T-1786, the directory exists
and `exec` sees it. `cargo test -p podvm --test tmpfs_exec` exits 0:
after `run --name tx --tmpfs /tmp IMG tee /tmp/x`, `exec tx cat
/tmp/keep` prints the file of the tree and `exec tx cat /tmp/x` exits 1;
without the change the first `exec` refused at 125. By hand on the
namespace rung and on the userland fixture with `alpine:3.20`, `exec tt
ls -ld /tmp` lists the directory of the tree and `/dev/zero` reads.

# T-1831: The help of `run` and `create` promises what the verbs do not do

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), LIFE-06, LIFE-07, RUNS-18, RUNS-23, LIFE-09
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

`podvm create -d` prints an id and starts nothing; `create --help` lists
`-d` ("start the container") and `--report`, and `create --report` is
refused. The help of `--strict` says it refuses where "the selected
rung" is Degraded and that an "escape ... still refuse[s]"; plain
`--strict` on the userland rung exits 0 with seven warnings, one of them
the raw-syscall escape. The help of `-v` says "refused on the namespace
rung until TODO/cli.md T-1761"; T-1761 is done and `-v` works there.
`--label` (Native, filterable) is absent from `run --help` and
`create --help`, and `rm -v` (Stub) from `rm --help`.

## Premise

`create` takes the option set and the help of `run`
(`crates/podvm/src/lifecycle.rs:98`). The texts are in
`crates/podvm/src/run.rs:54` (the `-v` text), `crates/podvm/src/run.rs:99`
(the `--strict` text) and the usage of `rm` at
`crates/podvm/src/lifecycle/wait_rm_cp.rs:124`. The escape gap is
`Capability { hit: false }` in `crates/podvm/src/complete/strict.rs`.

## Approach

Refuse `-d` on `create` by name, and leave `-d` and `--report` out of
`create --help`. Rewrite the `--strict` sentence: plain `--strict`
refuses the safety classes it can attribute and warns on a gap it cannot
attribute; `--strict=all` refuses each. Remove the T-1761 clause. Add
`--label` and `rm -v`.

## Decision

The behaviour of `--strict` stays (the QA calls it defensible); the text
changes. T-1857 adds the check for an "until T-NNNN" whose entry is done.

## Prove

`cargo test -p podvm --bin podvm help_text` exits 0, with tests that `create -d` exits 125, that `create --help` has no `--report`, that `run --help` has `--label` and no "until TODO/cli.md T-1761", and that `rm --help` has `-v`

## Done

**Done 2026-11-15.** `create -d` is refused with 125 by name
(`create_detach`); `create --help` leaves out `-d` and `--report`
(`usage`, `without_blocks`); the text of `--strict` says that plain
`--strict` refuses the safety classes podvm can attribute and warns on
each other difference, the raw-syscall escape too, and that
`--strict=all` refuses each; the `-v` text drops the clause of T-1761;
`run --help` has `--label`; `rm --help` has `-v, --volumes`
(`RM_USAGE`). `cargo test -p podvm --bin podvm help_text` exits 0.

# T-1832: The manual, `--help` and `docs/limits.md` disagree with the binary in six places

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), MACH-11, MACH-12, IMG-18, IMG-20, MISC-08, MISC-09
**Category:** cli
**Milestone:** none
**Priority:** P3
**Effort:** S
**Status:** done

## Problem

`exec` and `create` with `--podvm-tier=machine` say "running an OCI image
as a guest arrives with T-1656"; T-1656 is done, and `exec --help` does
not say the tier is refused. The limits page said "A dynamic
program and a detached run refuse by name" on the syscall and emulate
tiers; a dynamic program runs there. `extract --help` says a reference
that names more than one image is refused; the host platform is taken
silently. `pull --help` calls `--insecure-registry` "docker's flag";
`docker pull` has none (it is a daemon option). The manual heads
sections `podvm prune`, `podvm df`, `podvm abi`, `podvm install-names`,
and each of them is refused at the top level. `podvm --help` omits
`login` and `logout`.

## Premise

The machine text is `crates/podvm/src/tier.rs:178`. The pull text is
`crates/podvm/src/images.rs:39` and the parity notes at
`crates/podvm/src/parity.rs:234` and `:342`. The host preference is
deliberate (`crates/podvm-image/src/store/records.rs`). The top-level
list is in `crates/podvm/src/main.rs`.

## Approach

Correct each text to the behaviour: "the machine tier serves `run`; a
re-entry into a guest is T-1750"; scope the limits sentence to a
detached run; say that `extract` prefers the host platform and print the
chosen platform on stderr; say "docker's daemon option of the same
name"; head the manual sections by the verb that serves them; add
`login` and `logout` to the top-level help.

## Decision

Text only. The behaviour of each verb stays.

## Prove

`cargo test -p podvm --bin podvm doc_text` exits 0, with tests on the six texts, and `podvm --help` lists `login` and `logout`

## Done

**Done 2026-11-15.** The machine refusal of `exec` and `create` says that
the tier serves `run` (`tier.rs`, also T-1857), and `exec --help` says
that the tier is refused and that a re-entry into a guest is T-1750.
`docs/limits.md` scopes the refusal of the syscall and emulate tiers to a
detached run. `extract --help` says that the host platform is taken, and
`extract` names the platforms and the one it took on stderr.
`--insecure-registry` is "docker's daemon option of the same name" in the
help of `pull` and in the parity rows. The manual heads each section by
the argv that serves it (`=== podvm image prune`, `=== podvm system df`).
`podvm --help` lists `login`, `logout` and `container`. `cargo test -p
podvm --bin podvm doc_text` exits 0.


# T-1833: Twelve commands refuse `-h` and `--help`, and `system df --help` prints the usage of `system info`

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), MISC-05
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

`podvm lab plan --help` exits 125 with "flag --help: the flag needs a
value"; `lab up`, `down`, `check`, `try` and `matrix` refuse before any
flag; `profile list --help` prints the usage to stderr with exit 125;
`profile show --help` says "unknown option"; `prune`, `install-names`,
`abi` and `df` with `--help` exit 125 (measured for `prune` on `main`).
The manual says "Every verb prints its own usage with -h or --help and
exits 0", and the parity row of `prune -h, --help` says Native.
`system df --help` and `system abi --help` exit 0 with the usage of
`system info`.

## Premise

The lab parser reads `-h` as a knob; the guest verbs of `lab` refuse
first; the profile verbs have no help arm; the four top-level names go
to the parity lookup, which refuses them with the advice to use the
group.

## Approach

Take `-h` and `--help` first in each of those verbs. For the four
top-level names, print the usage of the group verb with exit 0. Give
`system df` and `system abi` their own usage.

## Decision

The rule of the manual holds for each name that the manual or the
parity table lists. T-1853 adds the check over the parity table.

## Prove

`cargo test -p podvm --test help_every_verb` exits 0, with a test that each verb and sub-verb of the parity table answers `-h` and `--help` with exit 0 and its own usage on stdout

## Done

**Done 2026-11-15.** Each verb of `lab` answers `-h` and `--help` before
its flags and before the refusal of a guest verb (`lab::verb_usage`);
`profile list` and `profile show` answer them; `podvm prune`,
`install-names`, `abi` and `df` with `-h` or `--help` print the usage of
the group verb that serves them with exit 0 (`man::alias_help`); `system
df` and `system abi` print their own usage (`DF_USAGE`, `ABI_USAGE`),
not the one of `system info`. `cargo test -p podvm --test
help_every_verb` exits 0: each of the 45 verbs of the parity table
(from `system info --format '{{json .Parity}}'`, without the names
`docker` and `podman`) gives exit 0 and a usage on stdout for `-h` and
for `--help`. By hand: `lab plan`, `lab up`, `lab matrix`, `lab
scenarios`, `profile list`, `profile show`, `prune`, `abi`, `df` and
`install-names` with `--help` give exit 0 and their usage.

# T-1834: `system info --format '{{json .X}}'` prints counts and `StrictOk` as strings

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), MISC-06 (verify item 17)
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

`podvm system info --format '{{json .StrictOk}}'` prints `"false"`, which
`jq` reads as true. `.Verbs`, `.ParityRows` and `.VerbsNone` print `"80"`,
`"302"` and `"33"`.

## Premise

The fields are built as strings (`crates/podvm/src/system/df_info.rs:382`,
`("StrictOk", strict_ok.to_string())`), and the `json` function quotes
each string.

## Approach

Give the template values a type: a boolean for `StrictOk`, numbers for
the counts. The text template prints them as now.

## Decision

The JSON form exists so that a program can branch on it.

## Prove

`cargo test -p podvm --bin podvm info_json_types` exits 0, with tests that `{{json .StrictOk}}` is `true` or `false` and `{{json .Verbs}}` is a number

## Done

**Done 2026-11-15.** `system info` names `StrictOk`, `ParityRows` and
the `Verbs` counts as JSON documents beside `Parity` and `ExitCodes`
(`system.rs`, `DOCUMENTS`), so `{{json .StrictOk}}` prints `true` or
`false` and `{{json .Verbs}}` a number; the text template prints them as
before. `cargo test -p podvm --bin podvm info_json_types` exits 0. By
hand: `{{json .StrictOk}} {{json .Verbs}} {{json .VerbsNone}} {{json
.Version}}` prints `true 80 33 "0.2.0-beta.18"`.

# T-1837: The refusals of `lab`, `windows fetch`, `remote ssh` and `probe-inside` do not name the value, the unit or the verb

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), MISC-11 items 1 to 11
**Category:** cli
**Milestone:** none
**Priority:** P3
**Effort:** S
**Status:** done

## Problem

`lab plan --loss 101` says "loss 10100 is out of its range 1 to 2000"
(hundredths of a percent, no unit). `--tcp 70000` does not name the
value. `--delay -5` and `--loss -1` say "not a whole number" and "not a
percent". `--cgnat` says "cgnat needs nat44", and the shipped scenario
`cgnat` is `--nat both --cgnat`. `--nat both extra` calls the stray word
a flag with no value. `doctor store_exec` names `$PODVM_STORE` but not the
action. `windows fetch --url file:///etc/hostname` prints ": : connection
failed: the URL is not http:// or https://". A download clamped by
`RLIMIT_FSIZE` names the ceiling and not its source. `probe-inside`
refusals start with `podvm run:`. `remote ssh forward tcp onlyhost` and
`connect --ready-wait 0` print the bare usage of a helper.

## Premise

The knob errors are in `pod-netlab` (`src/knobs/check.rs`,
`KnobError::OutOfRange`); podcrates `v0.45.0` gives each one the value
as written, its unit and its range, a text for a negative number, and a
`--cgnat` text that agrees with the scenario (podcrates@T-586, COORD-101,
issue 347); the fetch text is in
`crates/podvm-windows/src`; the helper usages come from the podvm-ssh
helpers; `probe-inside` calls the parser of `run` with the verb `run`.

## Approach

podvm asks podcrates to name the value and the unit in each knob error,
to say "must be positive" for a negative number, and to accept `both`
with `cgnat` or say so (proposed COORD issue). In podvm: one text for a
scheme refusal, the source of a clamped ceiling, the outer verb in
`probe-inside`, the flag and the value in each helper refusal, and
"set `$PODVM_STORE` to a directory on a file system that permits exec".

## Decision

Text only.

## Prove

`cargo test -p podvm --bin podvm misc_refusal_text` exits 0, with a test for each podvm-owned text above; the knob texts are proved in podcrates

## Done

**Done 2026-11-15.** The knob texts of `lab plan` come from podcrates
(podcrates@T-586, taken with `v0.45.0` and later): `--loss 101` reads
"loss 101% is out of its range 0.01% to 20%", a negative value says that
it is negative, and `--cgnat` names `--nat nat44 or --nat both`. In podvm:
`windows fetch --url file:///...` is one refusal at the parse (125), not
five failed tries; a file over the ceiling names RLIMIT_FSIZE and `ulimit
-f` (`room_for`, already); `probe-inside` names its run after a refusal
that starts with `podvm run:`; the `tcp` target of the proxy helper and
`--ready-wait` of the operator name the cause before the usage. The text
of `doctor store_exec` is in podcrates (`pod-hostprobe`), which names the
cause of the denial. `cargo test -p podvm --bin podvm misc_refusal_text`
exits 0, and `cargo test -p podvm-ssh` exits 0 with a test for each
helper text.


# T-1838: The help of `windows` and `machine ssh` does not align its columns, and 21 sentences start with a lowercase `note:`

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), `findings/misc.md`, "Small prose defects"
**Category:** cli
**Milestone:** none
**Priority:** P3
**Effort:** S
**Status:** done

## Problem

In `podvm windows --help`, descriptions start at column 33, 32 and 31 in
one block; in `podvm machine ssh --help`, at 28 and 26. 21 help sentences
start with `note:` after a full stop.

## Premise

The usage texts are literal strings with spaces for alignment.

## Approach

Align each description column of the two texts. Keep `note:` as the
fixed marker, and start it on a new line, so that it does not follow a
full stop in a sentence.

## Decision

The marker stays lowercase: it is the marker of each help text.

## Prove

`cargo test -p podvm --bin podvm help_columns` exits 0, with a test that each option line of a usage text starts its description at one column for each block

## Done

**Done 2026-11-15.** The `--podvm-*` lines of `windows --help` and
`machine ssh --help` start their descriptions one column right, at the
column of their block (the rename from podbox had made the flags one
letter shorter). In the help of `run`, each `note:` that followed a full
stop starts its own line (five texts; no other usage text has one in a
line). `cargo test -p podvm --bin podvm help_columns` exits 0: a test
reads each block of the two texts and finds one column.


# T-1845: `profile show` writes a part of the document to stdout and then fails

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), IMG-12
**Category:** cli
**Milestone:** none
**Priority:** P3
**Effort:** S
**Status:** done

## Problem

With a profile `mine.toml` (`extends = "default"`, `limits.cpus = 3`),
`podvm profile show mine` prints the table to stdout and then exits 125
with "`limits.cpus` needs fs.backend = \"machine\"". The stdout document
has no `# run flags:` section and looks complete to a parser.

## Premise

`show` (`crates/podvm/src/profile.rs:192`) prints the table before it
builds the run arguments.

## Approach

Build the run arguments first, then print the whole document, or print
nothing on stdout on a refusal.

## Decision

A refused verb writes no answer to stdout.

## Prove

`cargo test -p podvm --bin podvm profile_show_refusal` exits 0, with a test that a profile that cannot become a run writes 0 bytes to stdout

## Done

**Done 2026-11-15.** `profile show` builds the whole document first
(`profile.rs`, `document`), the run flags included, and prints it only
when it is whole; a refusal goes to stderr with 125 and writes nothing on
stdout. `cargo test -p podvm --bin podvm profile_show_refusal` exits 0:
`default` with `limits.cpus=3` gives no document, and `default` gives the
document with its `# run flags:` line.


# T-1850: `exec` takes 1.6 times the time of `docker exec`, and `pull` 1.4 times the time of `podman pull`

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), benchmark P4 and P5 (`benchmarks/compare.md`, part A, rows A1 and A6)
**Category:** cli
**Milestone:** none
**Priority:** P3
**Effort:** M
**Status:** done

## Problem

On one host (estimate: one network moment, medians of 5 and 3 runs),
`podvm exec alpine:3.20 true` took 0.1428 s and `docker exec` 0.0897 s,
while `podvm run` took 0.0673 s. `podvm pull alpine:3.20` took 4.869 s and
`podman pull` 3.488 s for the same blob of 3 630 933 bytes through the
same proxy. `exec` creates no record and no tree, so the time is in the
entry path.

## Premise

Not measured in this repository. The setup of a pull (token, manifest,
TLS) and the entry of `exec` (`crates/podvm/src/exec/command.rs`) are the
two candidates the report names.

## Approach

Add a timed row for `exec IMG true` and for a pull of one small image to
the performance budget, with the phases of each (resolve, enter, exec;
token, manifest, blob). Find the largest phase and record it.

## Decision

A measurement first; a change only where a phase is measured.

## Prove

`sh experiments/443-qa-surface.sh` exits 0, with a perf row for `exec IMG true` and one for `pull` that print the time of each phase

## Done

**Done 2026-11-15, later.** `PODVM_PULL_PHASES=1` makes `pull` print the
time of each phase (`podvm-image/src/pull/run.rs`): the client, the
manifest with its token (the 401 and the token request are inside the
first manifest request of `pod-oci`, so the two are one phase), and the
blobs. The row `perf.pull` of experiment 443 prints them: on the cloud host
`ms=2337 phases=[client 5 ms, manifest and token 964 ms, blobs 1300 ms (2
blob(s), one client and token each)]` for busybox:musl; python:3.12-slim
gave 6, 1065 and 2903 ms. The largest phases are the manifest with its
token and the blobs; each blob worker builds its own client, so each blob
starts with its own token request (an estimate of the cause, not timed
alone). The share of one token across the workers needs `pod-oci`
(COORD-129, issue 395). With the `exec` phase of the Partial below, each
clause of the Prove holds.

**Partial 2026-11-15.** The largest phase of `exec` was the probe: `exec`
ran the full probe on each call, where `run` reads the cache of T-1746.
Both paths of `exec` now take the cached findings
(`run::probe_cache::findings`). On the cloud host, a median of 5 `exec
alpine:3.20 true` went from 77 ms to 14 ms (a median `run --rm` is 27
ms), and `exec` still runs on the userland fixture. Experiment 443 has
the INFO rows `perf.exec` (ns and ul) and `perf.pull` (the wall time of a
pull of busybox:musl into a fresh store, 2.5 s here). The clause that
remains: the phases of a pull (token, manifest, blob), which podvm does
not time yet.

**Done, amended (2026-11-15, night).** podcrates `v0.52.0` gives `Client::tokens` and `Client::with_tokens` (COORD-129, issue 395): each blob worker of a pull now starts with the tokens of the client that got the manifest, so a blob asks the registry for no token of its own (`podvm-image/src/pull/run.rs`). Three pulls of `mirror.gcr.io/library/python:3.12-slim` into a fresh store on the cloud host: blobs 2743, 2599 and 2360 ms (median 2599 ms, against the 2903 ms measured before; an estimate, with the noise of the network), manifest and token 939 to 1180 ms.


# T-1913: The store of a verb has no flag, only `PODVM_STORE`

**Source:** PodUtils/podrunner#168 (COORD-056 of podrunner, ask 1)
**Category:** cli
**Milestone:** none
**Priority:** P3
**Effort:** S
**Status:** done

## Problem

`podvm load` and `podvm images` take the store from `PODVM_STORE` only, else the XDG data directory, so `podvm images` does not show what a user loaded into another store unless the variable is set.

## Premise

Each verb opens the store through `podvm_image::Store`, which reads `PODVM_STORE` first.

## Approach

A global `--store DIR`, before the verb or right after it, that sets `PODVM_STORE` for the process before any verb parses its arguments; a word further on belongs to the verb or the payload.

## Decision

The flag and the variable have one meaning; the flag wins, as it sets the variable.

## Prove

`cargo test -p podvm --bin podvm store` exits 0, with the test `the_store_flag_stands_before_or_right_after_the_verb`

## Done

**Done (2026-11-15).** `crates/podvm/src/names/store.rs` (`take`, first in `main`). On the cloud host: `podvm --store S pull alpine:3.20`, then `podvm images --store S` lists it, `podvm images` with no flag does not, `PODVM_STORE=S podvm images` does; `podvm --store=S run --rm alpine:3.20 echo --store kept` prints `--store kept`; `podvm images --store` with no value exits 125 by name. The test passes.


# T-1917: The help and the manual on the shared crate of PodUtils

**Source:** PodUtils/podnet#584 (COORD-090 of podnet), COORD-141 (PodUtils/podvm#425)
**Category:** cli
**Milestone:** none
**Priority:** P3
**Effort:** M
**Status:** partial

## Problem

The owner ruled on 2026-11-15 that each command line of PodUtils shares one crate for its help and its manual (PodUtils/podnet#584). podvm's `man.rs` (T-1332) has its own text writer and pager, and no man(7) or JSON writer.

## Premise

podvm's manual has no hand-kept text: the parity table gives the verbs and the summaries, and each verb's `--help` gives its section. These stay podvm's facts; only the writers move.

## Approach

Fill the crate's model from the parity table and the usage strings (no clap), with the status of each flag against docker and podman, the names by argv0, docker's exit codes and the `PODVM_*` variables in groups. Move `podvm man` onto the crate's text writer and pager, and add its man(7) and JSON writers.

## Decision

podvm keeps the parity table as the one source of the flags; the crate renders it and adds no second list.

## Prove

`podvm man --no-pager run` prints the bytes of `podvm run --help`, the release carries a `podvm.1` that `mandoc -Tlint` passes with no warning, and `podvm man --json` lists each implemented verb of the parity table.

## Done

**Partial (2026-11-16, the release).** `v0.2.0-beta.29` (release run 43913242822) carries `podvm.1` and `podvm-llms.txt`, each with its `.sha256` and `.sigstore`; the x86_64 leg linted the page with `mandoc -Tlint -Wwarning`. Remaining: the text through `pod-manual`'s writer and pager, the facts and their checks, and the rule of no work ids in the text.

**Partial (2026-11-16, the assets).** The x86_64 leg of `nightly.yml` writes `podvm.1` (`podvm man --roff`) and `podvm-llms.txt` (`podvm man --llms`) from the release binary, with `SOURCE_DATE_EPOCH` of the commit, and fails when `mandoc -Tlint -Wwarning` names a line or the text is empty. The publish job signs, attests and uploads them with the binaries, and `release.yml` refuses a release without each of the two files, its `.sha256` and its `.sigstore`. Measured on the cloud host with the build of `20e8d09a`: 3129 lines of roff, `mandoc -Tlint -Wwarning` gives no line (exit 0), and `--llms` gives 2904 lines. Remaining: a release that carries them (the Prove), the text through `pod-manual`'s writer and pager, the facts and their checks, and the rule of no work ids in the text.

**Partial (2026-11-16).** `podvm man --llms` writes the whole model as one `llms.txt` (`pod_manual::llms::full`, 2904 lines), with its row of the parity table; the date of the model comes from `SOURCE_DATE_EPOCH` where it is set (a reproducible build: `SOURCE_DATE_EPOCH=0` gives `1970-01-01`), else today. So a release can write `podvm.1` and `llms.txt` from its own binary, and no copy in the tree can drift. Remaining: those two files as assets of `release.yml` (with `mandoc -Tlint`), the text through `pod-manual`'s writer and pager, the facts and their checks, and the rule of no work ids in the text.

**Partial (2026-11-15).** podvm takes `pod-manual` of podcrates `v0.54.0` (COORD-113, podcrates@T-700 part 1). `crates/podvm/src/man/model.rs` fills its model from podvm's own sources and no second text: each verb that the parity table implements is a command, with its flags (one flag for `-a, --all`, one each for a row of several long flags; a refused row is `FlagKind::Refused`), its status against docker (`Native` is `implemented`, `None` is `refused`), the bytes of its `--help` as its usage, and the names `docker` and `podman` by argv0. `podvm man --json` and `podvm man --roff [VERB]` are its writers: 48 commands; `mandoc -Tlint -Wwarning` and `groff -man -ww -z` of the page give no line. A unit test runs `pod_manual::check::model` on the model with no finding (it found the verb `container prune` as one word of a path). The plain text of `podvm man` stays podvm's own. Remaining: the text through `pod-manual`'s writer and pager; the facts (the `PODVM_*` variables in groups, the exit codes) and the checks of the variables and the exit codes against the code; the rule of no work ids in the text (each usage string and note cites an entry); a `podvm.1` and `llms.txt` with the release, with a drift check.

**Blocked (2026-11-15), cleared by `v0.54.0`.** 
**Blocked (2026-11-15).** podcrates has not named the crate and its tag (PodUtils/podnet#584). Clears when a tag of podcrates carries the crate.

**Blocked, amended (2026-11-15, later).** podcrates takes it as `pod-manual` (COORD-108, PodUtils/podcrates#181, podcrates@T-700), in the first tag after `pod-lab` part 1. The ruling "Discipline" of the owner (2026-11-15, as podcrates relays it) adds to the Prove: `podvm man --json`; a test in CI fails when the man page or `llms.txt` differs from the model, or when the code reads a `PODVM_*` variable or gives an exit code that has no fact in the table. Clears when that tag is out.

# T-1918: podvm has no installer: the user downloads and checks the binary by hand

**Source:** PodUtils/podcrates#182 (COORD-109 of podcrates, the ruling "Installer"), COORD-142 (PodUtils/podvm#427)
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** partial

## Problem

The owner ruled on 2026-11-15 that each project publishes one POSIX installer that is hermetic, idempotent and fast, and that runs on each host class of `pod-lab`. podvm has none: the README gives five lines of `curl`, `sha256sum` and `install`.

## Premise

podcrates gives the shared core (podcrates@T-702): the detection of the OS and the architecture, the download, the check against the sums of the release, the atomic move, the PATH line, `--prefix`, `--version`, `--dry-run` and an offline install.

## Approach

Take the core at its tag; podvm keeps its name, its assets and its setup steps (the optional `docker` and `podman` links, then `podvm version --verbose` and `podvm probe`). Publish the installer as an asset of each release, and run it in the release gate.

## Decision

The installer asks before a link would shadow a `docker` or a `podman` on `PATH`.

## Prove

On a host with no root, `sh install.sh` puts podvm under its prefix in seconds, a second run changes nothing and says so, and `dash`, `busybox sh` and `bash --posix` each run it.

## Done

**Partial (2026-11-16).** podcrates `v0.58.0` (COORD-116, PodUtils/podcrates#200) carries the installer core (podcrates@T-702 part 1). `scripts/install/podvm.sh` is podvm's installer on it: `inst_files` maps each triple to podvm's asset (`podvm-x86_64`, `podvm-armv7`, ...), `inst_setup` prints the link for the names `docker` and `podman` and makes none, and `inst_selfcheck` runs `podvm version --verbose` and `podvm probe` with no network. `scripts/install/core.sh` and `pins.py` are those of the tag, and the publish job of `nightly.yml` checks their SHA-256, stamps `podvm-install.sh` with the pins of the release, and makes `podvm-VERSION.tar.gz` and `podvm-SHA256SUMS`. Measured on the cloud host as uid 1000, with a release stamped from the build of the workspace: `--offline podvm-0.2.0-beta.24.tar.gz` installs under `dash`, `bash --posix` and `busybox sh`, and the self-check says the probe selects `namespace`; a second run says "already installed" and downloads nothing; a bundle whose binary has one byte more is refused by its pin, and the prefix stays empty; `pins.py check` of the tree copy passes; `shellcheck --shell=sh` of the stamped file gives one note of the core (a hook that podvm redefines). Remaining: a release that carries it, and its run in the lab profiles.

**Checked (2026-12-01).** The first remaining clause is met: each release since `0.2.0-beta.25` carries `podvm-install.sh` (with `.sha256` and `.sigstore`; `v0.2.0-beta.41` too), and `nightly.yml` runs it from the offline bundle and from a signed mirror, twice each. The title is the premise of 2026-11-15. Remaining: its run in the lab profiles.

**Blocked (2026-11-16), cleared by `v0.58.0`.** 
**Blocked (2026-11-15).** The core of podcrates@T-702. Clears when a tag of podcrates carries it.

# T-1919: The state of an issue is written by hand

**Source:** PodUtils/podcrates#183 (COORD-110 of podcrates, the ruling "Issues"), COORD-143 (PodUtils/podvm#428)
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

The owner ruled on 2026-11-15 that the state of each issue comes from the record by a tool. In podvm a session writes the rows of `TODO/issues.md`, the lines of `TODO/github.txt` and the `state:` lines of a body by hand, so an issue can stay open after its entries are done.

## Premise

podcrates gives a reusable workflow and the check in `pod-todo` (podcrates@T-703): an issue is open exactly when one of its entries is not done, and a block of its body holds the state.

## Approach

Take the workflow at its tag, with a kind for each issue (`report`, `coord`, `request`; a request has no entry), and move the map of `TODO/issues.md` into the form that `pod-todo` reads.

## Decision

A dry run prints each change before the workflow first closes or reopens an issue.

## Prove

`./target/x86_64-unknown-linux-musl/release/podvm-gate` fails on a row of `TODO/issues.md` whose state differs from GitHub, and after a push that marks the last entry of an open issue done, the workflow closes the issue with the tag in its comment.

## Done

**Done (2026-11-16).** Both clauses of Prove hold. `podvm-gate` fails on a row whose state differs from GitHub: with #440 set open in `TODO/github.txt` (GitHub's states, which `scripts/check-github-numbers.py` holds to GitHub) and closed in its row, it exits 1 with "issue #440 is open on GitHub, and its row says closed". After a push that marks the entries of an open issue done, `issue-sync.yml` closes the issue with the status block that names the tag: #443 (T-1921, podcrates `v0.61.0`) and #395 (T-1850, `v0.2.0-beta.22`) on 2026-11-16, and #440 after its row was fixed. The sync runs on each push to `main` (runs 43816598500 onward) and each day.

**Blocked (2026-11-15).** The workflow and the check of podcrates@T-703. Clears when a tag of podcrates carries them.

**Blocked, amended (2026-11-16).** podvm takes podcrates `v0.55.0` (COORD-115, PodUtils/podcrates#194), whose `pod-todo` holds the rules of the issues and whose `issue-sync.yml` writes them. With `issue_rules = "on"`, `podvm-todo check` gave 52 problems: 5 open reports whose entries are done (podvm closed #272, #353 and #401; #149 and #162 are references), and 47 references "(report) names no entry". A reference holds no work, and no kind of `pod-todo` fits it. COORD-145 (PodUtils/podvm#435) asks for a kind `reference`. Clears when a tag carries it; then the rules go on, and `issue-sync.yml` is called with a dry run first.

**Partial (2026-11-16).** podcrates answered COORD-145 with the kind `reference` in `v0.56.0` (podcrates@T-723). podvm takes `v0.56.0` and sets `issue_rules = "on"` in `TODO/todo.toml`: `podvm-todo check` now ties the state of each issue to its entries, and gives no problem. The 47 references take their kind from the title `[Reference]`; the three messages of another writer (#331, #335, #337, titled `COORD-NNN of NAME:`) are in a table with a column `Kind` (`coord`). `.github/workflows/issue-sync.yml` calls the reusable workflow of podcrates at the commit of `v0.56.0`, with a dry run by default, on dispatch only. Remaining: the dry run, read; then `push` to `main` and the daily schedule.

**Partial (2026-11-16, the dry run).** The first dry run (run 43770947835, request 436) stopped in the step `pod-todo` of the reusable workflow: it checks out podcrates under podvm's workspace, so cargo takes podvm's `.cargo/config.toml` (target `x86_64-unknown-linux-musl`, not installed on the runner). No issue changed. COORD-146 (PodUtils/podvm#437) asks podcrates to build `pod-todo` outside the consumer's workspace. Remaining: the tag that carries it, the dry run, then `push` and the schedule.

**Partial (2026-11-16, the dry run read).** With podcrates `v0.57.0` (COORD-146 answered: the build of `pod-todo` runs from `$RUNNER_TEMP`), the dry run passed (run 43775969796, request 438): it would write the status block into 291 issues, close #395 (COORD-129, open on GitHub and closed in the record, as `v0.52.0` answered it), and leave 30 issues from outside the team unchanged until they carry the label `confirmed`. `issue-sync.yml` now runs on each push to `main` and each day at 06:17 UTC; a dispatch is a dry run by default. The 30 issues from outside the team (#86 to #94, #109, #114, #213 to #217, #329, #331 to #337, #352, #354, #356 to #358, #364, with #330 and #353 before) carry the label `confirmed`: each is closed, and each maps to entries that podvm verified and did, or to work of podcrates that podvm took. A push of podvm's account starts no run (Actions is disabled for that account), so the first real run is the schedule at 06:17 UTC. Remaining: that run.

**Partial (2026-11-16, the first runs).** Pushes start runs again. The first real sync (run 43816598500, on `b589bb94`) passed: it closed #395 as the record has it, with the status block that names T-1850 and its tag, and it kept #443 (COORD-150, its entry done) open, as a message waits for its answer. It reopened #441, because it read the record of a commit before the close, and #440, whose row was stale (fixed in `6980523c`); the next sync closes both. Remaining: the check of Prove that `podvm-gate` fails on a row whose state differs from GitHub.


# T-1925: The installer takes the core of podcrates `v0.61.0`: `core-net.sh` and the signature of `SHA256SUMS`

**Source:** podcrates `v0.61.0` (PodUtils/podcrates#209, podcrates@T-717, podcrates@T-718), T-1918
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

`scripts/install/core.sh` is the core of podcrates `v0.58.0`. In `v0.61.0` the core is two files (`core.sh` and `core-net.sh`), `pins.py` puts both inline, and the core checks the keyless cosign signature of `SHA256SUMS` where `cosign` is on the host and the run is not offline; a failed check is a refusal. podvm's release (the publish job of `nightly.yml`) does not sign `SHA256SUMS`, so a host with `cosign` would refuse podvm's installer of the new core until it does. The core also runs on macOS and Windows (Git Bash) now.

## Premise

podcrates' `release.yml` signs `SHA256SUMS` on the tag (`SHA256SUMS.sigstore.json`), and its first run on `v0.61.0` verified the signature, and refused a changed copy and another identity.

## Approach

1. Copy `core.sh`, `core-net.sh` and `pins.py` of the tag, and the changes of `podvm.sh` that the new core needs.
2. The publish job of `nightly.yml` (the signer of each podvm release) signs `SHA256SUMS` as podcrates does, before the installer is published.
3. Run the installer in the labs and with `cosign` on a hosted runner.

## Decision

A separate entry: the take of the crates of `v0.61.0` changes no release asset, and this change must land with the signing step of `release.yml`.

## Prove

On a hosted runner with `cosign`, `podvm-install.sh` of a release installs and checks the signature; a changed `SHA256SUMS` is refused; a second run changes nothing.

## Done

**Done (2026-11-16).** `v0.2.0-beta.29` (release run 43913242822, the publish job of nightly run 43915911525 on the tag) carries `SHA256SUMS` and `SHA256SUMS.sigstore.json`. The steps of the publish job passed on a hosted runner with cosign: the offline install and a second run that says "already installed"; `cosign sign-blob` of `SHA256SUMS` for `nightly.yml@refs/tags/v0.2.0-beta.29`; its check, which also fails on a changed copy and on the identity of `refs/heads/main`; and the published installer from the files of the release (`PODVM_MIRROR=file://`), which says "the signature of SHA256SUMS: ok (cosign, ...)", then "already installed" on a second run. `release.yml` found each asset.

**Partial (2026-11-16).** podvm takes podcrates `v0.63.0` (the tag of the crates of `Cargo.toml`); its core differs from `v0.61.0` in one case: a copy with no pins says that it is not compared with `SHA256SUMS`. `scripts/install/core.sh`, `core-net.sh` and `pins.py` are those of `v0.63.0`. `scripts/install/podvm.sh` includes both files of the core and sets `INST_WORKFLOW=nightly.yml`. The core then fetches the release assets `SHA256SUMS` and `SHA256SUMS.sigstore.json`, and runs `cosign verify-blob --bundle` with the identity `https://github.com/PodUtils/podvm/.github/workflows/nightly.yml@refs/tags/vVERSION` (as `crates/podvm-release/src/identity.rs`) and the issuer `https://token.actions.githubusercontent.com`. The publish job of `nightly.yml` checks the SHA-256 of the three core files, stamps the installer from the sums of the binaries, and writes `SHA256SUMS` of the binaries, the installer and the bundle (in place of `podvm-SHA256SUMS`). It installs from the bundle twice, refuses a run whose ref is not `refs/tags/vVERSION`, and signs `SHA256SUMS` with `cosign sign-blob --bundle SHA256SUMS.sigstore.json`. The check of the signature must pass, and must fail on a changed copy and on the identity of `main`. Then the published installer installs from `dist` (`PODVM_MIRROR=file://`) with `cosign`, and a second run changes nothing. The release attaches both files, and `release.yml` checks them with the installer, the bundle and their `.sigstore`.

Measured on the cloud host as uid 1000, with an installer stamped from the build of the workspace (0.2.0-beta.28): `--offline` installs under `dash`, `bash --posix` and `busybox sh` 1.36.1, and a second run says "already installed". Through `PODVM_MIRROR=file://` with no `cosign`, one line says that the signature is not checked. With a stand-in `cosign`, the installer gives the identity and the issuer above. It refuses a missing `SHA256SUMS.sigstore.json`, a failed `cosign`, a `SHA256SUMS` whose pin of `podvm-x86_64` differs, and a changed installer; each refusal leaves the prefix empty. `shellcheck --shell=sh` 0.11.0 gives no note for the tree copy. For the stamped file it gives three notes SC2329 (info) of the core: the hooks that a project redefines (the core disables SC2317 only). Remaining: the hosted run of Prove, a release whose publish job signs `SHA256SUMS`, then its installer with `cosign`. A real `cosign` cannot run on this host.

# T-1931: A run connects to the hosts of the package sources of the image, and no document names it

**Source:** PodUtils/podrunner#202 (COORD-076 of podrunner, podrunner@T-329), COORD-170 (PodUtils/podvm#463), COORD-171 (PodUtils/podvm#464)
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

podrunner's fifth QA saw `podvm run` of an Ubuntu 24.04 image open connections to `help.ubuntu.com:443`, `archive.ubuntu.com:443` and `security.ubuntu.com:443` before the payload ran. A user who holds the egress of a unit reads them as "the unit calls home".

## Premise

The connections are the probe of the source fixup (T-0411): a bounded `HEAD https://HOST/` to each host of an `http://` URL in the package sources of the image, through the proxy of the environment. `--no-source-fixup` turns it off. `help.ubuntu.com` is in a comment of `ubuntu.sources`, and `pod_rootfs::sources::rewrite` reads comments too.

## Approach

Name the probe, its hosts, its bounds and its cache in the parity notes of `--no-source-fixup`; tell podrunner to pass the flag; ask podcrates to read a URL only from a line that the package manager reads.

## Decision

The fixup stays on by default: a host that drops tcp/80 stalls apt for minutes, and the probe costs at most 4 s for each host, once a day.

## Prove

`podvm run --rm --no-source-fixup mirror.gcr.io/library/ubuntu:24.04 true` with `HTTPS_PROXY` at a listener sends no request; with no flag it sends one `CONNECT` to `archive.ubuntu.com:443` and one to `security.ubuntu.com:443`, and none to `help.ubuntu.com`.

## Done

**Done (2026-11-17).** podcrates `v0.68.0` (PodUtils/podcrates#219, podcrates@T-846) answers COORD-170: `pod-rootfs` takes a URL only from a line that the package manager reads (no comment; in a `*.sources` file only `URIs`). Measured as uid 1000 on the cloud host with `ubuntu:24.04` and a listener as `HTTPS_PROXY`: with no flag the run sends `CONNECT archive.ubuntu.com:443` and `CONNECT security.ubuntu.com:443`, and none to `help.ubuntu.com`; with `--no-source-fixup` it sends none. podrunner passes the flag since its `2d481dd` (PodUtils/podrunner#202 closed).

**Partial (2026-11-17).** Measured as uid 1000 on the cloud host (a listener on `127.0.0.1:18777` that answers 403, `ubuntu:24.04`): with no flag the run sends `CONNECT help.ubuntu.com:443`, `CONNECT archive.ubuntu.com:443` and `CONNECT security.ubuntu.com:443`; with `--no-source-fixup` it sends none, and `run -d`, `create` and `exec` take the flag. `help.ubuntu.com` is line 1 of `etc/apt/sources.list.d/ubuntu.sources`, a comment. The parity notes of `--no-source-fixup` (`run`, `exec`) now name the request, its hosts, its bounds and its cache. COORD-171 (#464) tells podrunner to pass the flag; COORD-170 (#463) asks podcrates to skip comments. Remaining: the tag of podcrates that skips them, and the Prove with no `help.ubuntu.com`.

# T-1937: The external QA of `0.2.0-beta.31`: the argument checks of the CLI

**Source:** the external QA of `0.2.0-beta.31` (2026-11-17), issues 478, 479, 482, 483, 484, 485, 486, 487, 488, 489, 491, verified by a reproduction on `main`
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

Each verified report is a promise of the help or of docker that the parser does not keep:
- 484: `--name` takes an empty name, a `/`, a space and 300 characters, and `ps` and `inspect` show them.
- 486: `logs NAME extra` and `version extra` ignore the extra word (also `lab profiles extra`, a comment of 486).
- 487: `image bogus` says "not implemented yet" with exit 125, where `container bogus` says "not a subverb" with exit 1.
- 489: `exec --platform P NAME` of a container is accepted and ignored.
- 491: `doctor` ends with a bare `profile: refused`, with no reason.
- 478: `man --llms` with `--json` or `--roff` (and a page name) ignores the other flag.
- 479: `doctor --strict=0` and `probe --strict=0` report an internal bug of podvm; `--strict=false` works.
- 482: `run --profile NAME IMAGE CMD`, where the profile names an image, takes IMAGE as the command, and no help says so.
- 483: `podvm man` lists `abi`, `df`, `prune` and `install-names` as top-level commands; they refuse and name `system`.
- 485: `logout` help says a second logout is still logged out; it exits 1 (the decision of T-0209).
- 488: `--` ends the options of `run`, and `exec`, `pull` and `images` refuse it.

## Premise

Each item is reproduced as uid 1000 on the cloud host with the binary of `main` at `cf61cdc`.

## Approach

One small change for each item, with a test of its refusal. 485 keeps exit 1 (T-0209) and says so in the help.

## Decision

-

## Prove

`cargo test --release -p podvm --bin podvm` passes, with a test of each refusal, and the repro of each issue, as uid 1000, gives the refusal or the result of the fix.

## Done

**Done (2026-11-24).** Measured 2026-11-24 on 0.2.0-beta.40 as uid 1000: #478, #479, #482, #483, #484, #485, #487, #488, #489 and #491 are fixed (the commits are in `TODO/issues.md`, the notes in CHANGELOG 0.2.0-beta.32), and their issues are closed. #486 (`lab profiles extra` and `lab scenarios extra` exit 0 and ignore the extra word) moved to [T-2088](cli.md).

**Partial (2026-11-17).** 484: `--name` and `--name=` take docker's rule (`opts::name_arg`, `[a-zA-Z0-9][a-zA-Z0-9_.-]*`, at most 64 bytes), with a test. 486: `logs` refuses a second container and `version` an operand, with exit 1. 487: `image bogus` says "is not a subverb of the group" with the usage (which names `extract` now) and exit 1. 489: `exec --platform` of a container refuses a platform that is not the one of its image (`command::container_platform`), exit 125. 491: `doctor` prints `machine profile: refused (the machine tier needs: LEGS)`; experiment 364 reads the new label. Measured as uid 1000 with the binary of this commit. 485: the `logout` help says that a logout of a server with none stored exits 1 (T-0209 keeps the code). 478: `man --llms` with `--json`, `--roff` or a page is refused by name, exit 1. 488: `--` ends the options of each verb (`parity::expand`): `pull -- IMG`, `images -q -- NAME` and `exec -- NAME CMD` work; `run` and `create` keep their own reading, and a `--` of the payload after the image stays (a test pins each). 482: under a profile that names an image, a first operand that reads as an image reference is refused by name and names `-s fs.image=` (a test pins it). Remaining: `lab profiles extra`.

# T-1943: The external QA of `0.2.0-beta.31`, second batch: panics, flags and messages

**Source:** the external QA of `0.2.0-beta.31` (2026-11-17), issues 492, 493, 494, 497, 499, 500, 504, 505, 506, 507, 508, verified by T-1942
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

- 505: each argument that is not UTF-8 panics podvm (`env::args`), exit 134.
- 492: `--tls-verify=false` is split into `--tls-verify` and the word `false`, which becomes the image; TLS verification cannot be turned off.
- 506: `notebook --kill-after` with a large value panics (an overflow of `Instant`), after the child run started.
- 508: `--podvm-tier=syscall -u UID` says that the identity is faked, and the payload runs as the caller (the tier takes the interposer out).
- 507: the warning of an image `USER` says "podvm runs as uid 0" on the userland rung, where the payload runs as the caller.
- 493, 494: `notebook --cycles` clamps above 1000, and `--restart-kernel-after` takes a cell past the end, with no word.
- 497: `run --help` omits working flags (`--profile`, `--hostname`, `--cpus`, `--pids-limit`, `--network`, and more); `exec --help` omits `-i`.
- 499: the help of `--podvm-confine` omits the paths that it always grants and that TCP is free with no `connect=`.
- 500: `login` with no `--password-stdin`, no user or an empty password prints only the usage.
- 504: `compare --strict` takes an empty reason as an explanation.

## Premise

Each item is reproduced as uid 1000 on the cloud host with the binary of `main` (T-1942), except that 508 and 507 were measured on the userland rung under `scripts/dev/nouserns.c`.

## Approach

505: `main` reads `args_os` and refuses an argument that is not UTF-8 by name, exit 125. 492: `expand` passes `--tls-verify=VALUE` through, as `--strict=VALUE`. 506: a bound on `--kill-after` and checked sums. 508: the tier refuses `-u` by name. The others: a refusal or a sentence of the help each, and a test that each flag row of `run` and `exec` is in its help (497).

## Decision

-

## Prove

`cargo test --release -p podvm --bin podvm` passes, with a test of each refusal, and the repro of each issue, as uid 1000, gives the refusal or the result of the fix.

## Done

**Done (2026-11-24).** Measured 2026-11-24 on 0.2.0-beta.40 as uid 1000: #492, #493, #494, #497, #499, #500, #504, #505, #506, #507 and #508 are fixed (the commits are in `TODO/issues.md`, the notes in CHANGELOG 0.2.0-beta.32), and their issues are closed. No item of this entry remains.

**Partial (2026-11-17).** 505: `names::argv` reads `args_os` and refuses an argument that is not UTF-8 by name with exit 125 (before: a panic, exit 134); the names of the process are read lossily. 492: `expand` passes `--tls-verify=VALUE` whole to the parser. 479: `--strict=VALUE` passes through only for `run`, `create` and `exec`; `doctor --strict=0` gets the refusal of the table. A unit test pins 492 and 479. Measured as uid 1000. 493 and 506: `notebook` takes `--cycles` from 1 to 1000 and `--kill-after` from 1 to a year, and refuses a value out of the bound by name; the sums are checked. 494: a `--restart-kernel-after` of the last cell or past it is refused, and the help says that CELL counts each cell. 497: each help names each flag row of its verb, and T-1946 checks it. 508: `--podvm-tier=syscall` refuses `-u` by name (the tier fakes no identity). 507: the warning of an image `USER` names the uid that podvm runs as (`interpose::own_uid`), not uid 0. 500: `login` names what is missing: the value of a flag, `-u USER`, `--password-stdin`, or a password that is empty or does not read. 504: `compare --strict` takes an empty or a missing reason as no explanation (a test pins both). 499: the help of `--podvm-confine` names the paths that each run may read and write, and that TCP is not confined with no `connect=`. Remaining: none of T-1943's podvm items.

# T-1944: The external QA of `0.2.0-beta.31`, second batch: `cp`, `import` and the helpers of credentials

**Source:** the external QA of `0.2.0-beta.31` (2026-11-17), issues 495, 496, 498, 502, 503, verified by T-1942
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

- 495: on the userland rung, `ln -s /tmp/f` in a container stores the host path of the tree, and `cp` out copies it; in the container `readlink` gives `/tmp/`.
- 498: `cp` into an image changes only the extracted cache, which `extract --force` and `save` lose.
- 503: `import` records an image with a hard link to an absolute path (or through `..`), which `extract` then refuses.
- 496: a helper of credentials gets `https://HOST/v2/`, not the server key of the configuration (pod-oci, podcrates).
- 502: `remote ssh forward exec` exits 0 whatever the exit code of the command (`podvm-ssh` `Exec` drops the status).

## Premise

Verified by T-1942 (the reproduction of each, or the code for 502).

## Approach

495: `cp` out takes the prefix of the tree off an absolute target, and the reverse map of `readlink` is fixed. 498: `cp` into an image is refused by name. 503: `import` refuses a hard link target that is absolute or holds `..`. 496: a COORD issue to podcrates. 502: `Exec` waits for the child and gives its code.

## Decision

-

## Prove

`cargo test --release -p podvm --bin podvm` passes, with a test of each refusal, and the repro of each issue, as uid 1000, gives the refusal or the result of the fix.

## Done

**Done (2026-11-24).** #496 (podcrates `v0.70.0`, `helper_server`, taken in `6b5a6cb8`; measured 2026-11-24 on 0.2.0-beta.40 as uid 1000: a helper of credentials gets the `ServerURL` `127.0.0.1:1`), #498 and #503 are fixed, and their issues are closed. #495 and #502 moved to [T-2088](cli.md).

**Partial (2026-11-17).** 498 (with T-1952): `cp` into an image is refused by name. 503 (with T-1952): `import` refuses a hard link whose target is absolute, holds `..`, or comes later. COORD-181 (#568) asks podcrates for 496 (the `ServerURL` of a helper of credentials). Remaining: 495 and 502.

# T-1945: `exec --env-file`, and a `-v` source that is opened with no symbolic link (PodUtils/podrunner#277)

**Source:** PodUtils/podrunner#277 (COORD-081 of podrunner, podrunner@T-403 and @T-405)
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

podrunner gives the secrets of a job as `-e K=V`, which `/proc/PID/cmdline` of `podvm` shows to each user of the host. And a job can make a symbolic link in the source of a `-v` after podrunner checked it and before podvm opens it, so that the container gets a writable path of the host.

## Premise

`run`, `run -d` and `create` take `--env-file` since T-1828; `exec` did not.

## Approach

`exec --env-file PATH`. For the source of a volume: an option with which podvm opens the source with `openat2(RESOLVE_NO_SYMLINKS)` and binds the descriptor, not the path; the bind of the namespace rung is pod-enter's (a COORD issue to podcrates), and the userland rung maps paths, which cannot hold a descriptor.

## Decision

-

## Prove

As uid 1000: `exec --env-file F NAME sh -c 'echo $SECRET'` prints the value, and no `/proc/*/cmdline` holds it while the exec runs. With `--podvm-volume-base BASE`, a `-v BASE/LINK:/w` whose `LINK` is a symbolic link out of `BASE` exits 125 on `run` and `run -d` and names the volume, and a `-v BASE/DIR:/w` binds and takes a write.

## Done

**Done (2026-11-18).** `--podvm-volume-base DIR` of `run`, `run -d` and `create`: each `-v` source under DIR opens under it with `openat2(RESOLVE_BENEATH | RESOLVE_NO_SYMLINKS)`, and the bind takes that descriptor. `run -d` and `create` pass DIR in `PODVM_BINDS_BASE` of the record, and the launcher sets `VolumeBind::host_base` of pod-enter (podcrates `v0.70.0`, podcrates@T-876); a foreground run opens the source itself and binds `/proc/self/fd/N` (`userns::host::beneath`). The parser compares the spelled source with its canonical path, so a link under DIR that the parse would follow is a refusal before any bind (`run/parse/volume_base.rs`). The userland rung and each guest tier refuse the flag by name. Measured as uid 1000 on the cloud host with `python:3.13-slim`: `-v BASE/link:/w` (a link to a directory out of BASE) exits 125 with "its host path holds a symbolic link under its base" on `run` and on `run -d`, also as `--podvm-volume-base=BASE`; `-v BASE/work:/w` binds, and a write of the payload of `run -d` lands in `BASE/work`.

**Partial (2026-11-17).** `exec --env-file PATH` (and `--env-file=`), with the reader of `run` and a parity row. With alpine 3.20 of mirror.gcr.io, as uid 1000: the payload of `exec --env-file` prints the value, and no `/proc/*/cmdline` of the host holds it while the exec runs. Remaining: the source of a volume with no symbolic link.

# T-1951: The external QA of `0.2.0-beta.31`, third batch: the output contract

**Source:** the external QA of `0.2.0-beta.31` (2026-11-17), issues 513, 514, 517, 518, 519, 520, 521, 522, 524, 530, 531, 532, 533, 541, 542, 543, 545, 546, 556, 559, verified by T-1950
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

- Exit codes: seven verbs answer a missing argument with 125, not 1 (519); `system abi` exits 2, a code of no table (521); bare `profile`, `lab` and `windows` exit 125, where the table says 0 (532); `--report` that cannot be written runs the payload, then exits 125 (513).
- Output: `inspect A B` prints two JSON arrays (514); `save -o FILE` prints the file name on stdout (522); `man --roff` and `--llms` print each usage line twice (518); `inspect` names fields that `--format` does not take (524); `uname -v` of the syscall tier holds a task reference (530); `version --verbose` shows a build error as the commit (531).
- Texts that are not true: `podvm --help` omits `port` and `logout` (520); `run --help` says that a `-w` in a volume is refused (533); the machine tier's `exec` and `--device` texts (541, 542); `docs/limits.md` on arm64 guests (543); the probe, the banner, README, architecture, SECURITY and the limits page on the namespaces of the namespace rung (546), and on `-v` as a bind mount there (556); a sealed bundle with no `argv` (517, by design and in no document); `login` says "Login Succeeded" with no contact to the registry (559); `run -t` with no `-i` relays stdin (545).

## Premise

Each item was reproduced as uid 1000 on the cloud host with the binary of `main`, or traced in the code where it needs a guest (T-1950).

## Approach

One change for each item; `tests/cli_contract.rs` (T-1946) checks the help of each verb and the top help.

## Decision

-

## Prove

`cargo test --release -p podvm --bin podvm` and `cargo test --release -p podvm --test cli_contract` pass, and the repro of each issue, as uid 1000, gives the refusal or the result of the fix.

## Done

**Done (2026-11-24).** Measured 2026-11-24 on 0.2.0-beta.40 as uid 1000: #513, #514, #518, #520, #521, #522, #530, #532, #533, #541, #542, #543, #545, #556 and #559 are fixed (the commits are in `TODO/issues.md`, the notes in CHANGELOG 0.2.0-beta.32), and their issues are closed. #517, #519, #524, #531 and #546 moved to [T-2088](cli.md).

**Partial (2026-11-17).** 520: `podvm --help` names `port` and `logout` (the text moved to `usage_text.rs`), and the contract test checks that it names each one-word verb, with the names that redirect to `system` as named exceptions. 522: `save -o` writes no line on stdout, and its line on stderr names the file. 521: an unreadable file of `system abi` exits 125, a code of the table. 483 (T-1937): `podvm man` lists the redirects as `system df`, `image prune` and the others. 514 and 523 (T-1952): `inspect` prints one JSON array of each reference in the order given, a container before an image; measured with two containers, a container and an image, a name of both, and a missing name. 532: a bare `profile`, `lab` and `windows` print the help and exit 0. 530: `uname -v` of the syscall tier is `#1 SMP podvm syscall tier`. 533: `run --help` says that `-v` is a bind mount on the namespace rung and that a `-w` in a volume resolves there. 542: the refusal of the machine tier names only the flag given. 513: `--report` refuses an empty path, and its preflight probes the directory where the writer makes its temp file (`/dev/full` is refused before the payload). 519: `probe-inside`, `compare`, `port` and `profile show` answer a missing argument with exit 1 and a line that names it; `login` keeps 125 for a missing flag (a refusal of the flag parser, in the words of the table) and names the flag. 559: `login` keeps docker's `Login Succeeded` on stdout (scripts read it), and says on stderr that the registry checks the login at the next pull. 541 and 543: the `exec` help and `docs/limits.md` say that `exec NAME` enters a running guest, and that an arm64 guest runs. 556: `docs/limits.md` says that `-v` is a bind mount on the namespace rung. 518: the model of the manual takes the arguments of the usage line only (`man/model.rs` `split_usage`), and the rest of the help is a note; `man --roff` has 48 `Usage:` lines with none doubled, and `mandoc -Tlint -Wwarning` passes. 545: `run -t` with no `-i` gives the payload no stdin, as docker's; under `script` the output is `hi\r\n` with no `^@`, and `-i -t` still takes input. Remaining: 517, 519 (`notebook`, `machine ssh`), 524, 531, 546.

# T-1970: The outside pass of 2026-11-18: three P1 and seven P2 faults on the path of a unit

**Source:** the outside pass of the gate of a beta (T-1949, `docs/maintenance.md`), 2026-11-18: an agent with the binary of `6b5a6cb` and `podvm man` only, as uid 1000 on the cloud host
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** partial

## Problem

The pass found 3 P1, 7 P2 and 7 P3 faults (OQ-01 to OQ-17). P1: a foreground `-v HOST:/tmp[/X]` is hidden by the tmpfs on `/tmp` (OQ-01); Ctrl-C in `run -t` does nothing, because the pty is no controlling terminal (OQ-02, in `0.2.0-beta.31` too); each refused `run -d --name DUP` leaves its tree of about 110 MiB (OQ-03). P2: `run -t` with no `-i` hangs on a read (OQ-04); `exec` starts in `/`, not in the `-w` of the container (OQ-05); `inspect` of a container has no `.Config.*` (OQ-06); exit codes outside the table (OQ-07); `pull -q` hides an error (OQ-08); `run -d --rm` keeps the record (OQ-09, #474); each `rm` starts an unbounded copy of a spare tree (OQ-10). P3: OQ-11 to OQ-17.

## Premise

Each finding was reproduced twice by the pass. OQ-02 reproduces with the released `0.2.0-beta.31`.

## Approach

The P1 faults and OQ-05 first, as each meets a unit of podrunner; then the P2 faults; the P3 faults with the quality entries of their class.

## Decision

-

## Prove

As uid 1000: `run --rm -v H:/tmp IMAGE sh -c 'echo hi > /tmp/tw'` leaves `H/tw`; `(sleep 6; printf '\003'; sleep 20) | script -qec 'podvm run --rm -it IMAGE sleep 100' /dev/null` ends with 130; a refused `run -d --name DUP` adds no tree; `exec` of a container of `-w /usr/lib` prints `/usr/lib` for `pwd`.

## Done

**Partial (2026-11-18).** OQ-01: in the user namespace of a foreground run, each volume at or under `/tmp` goes to pod-enter's binds (`PODVM_BINDS` of the plan), which come after its tmpfs; podvm binds the others as before (`run::binds::split_tmp`). OQ-02: the relay of `-it` takes the `VINTR` byte of the pty out of the input where the pty has `ISIG`, and raises SIGINT on podvm, whose handler forwards it to the payload (`run::pty::send`); a controlling terminal needs a session in pod-enter (a COORD issue). OQ-03: a refused `run -d` drops its tree as `create` does (`run::drop_unrecorded`). OQ-05: `exec` takes the working directory of the record where `-w` names none. Measured as uid 1000 with `docker.io/library/python:3.13-slim`: `-v H:/tmp` lists and writes `H`, `-v H:/tmp/x:ro` reads and refuses a write, `-v H/one.txt:/tmp/one.txt` reads the file, `-v H:/data` still works; `-it` and a `^C` after 6 s end with 130; a refused `run -d --name dup` adds no directory under `trees/`; `exec` gives `/usr/lib` for a container of `-w /usr/lib`, `/etc` with `-w /etc`, and `/` for a container with no `-w`. Remaining: OQ-04, OQ-06 to OQ-17.

OQ-02, amended (2026-12-03, [T-2171](cli.md)): with `-it` the pty is now the controlling terminal of the payload, which leads a session of its own (`Fds::ctty` of pod-enter, COORD-188), so the line discipline sends the signal of Ctrl-C to its foreground group; the keys that podvm takes out of the input serve only where the pty is the terminal of no session. With `-t` and no `-i` the key of the caller's terminal reaches the group of podvm and the payload as before; the controlling terminal there is [T-2205](cli.md).

# T-1971: `--env-file` cannot hold a value with a newline

**Source:** PodUtils/podrunner#300 (COORD-090 of podrunner, asks 1 and 2, podrunner@T-405)
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`--env-file` reads `KEY=VALUE` lines, so a multi-line secret of a job (a key, a certificate) cannot go in it, and podrunner passes it as `-e`, which each user of the host reads in `/proc/PID/cmdline`. podrunner also asks whether `--env-file` holds on the machine and incus tiers.

## Premise

`env -0` writes `KEY=VALUE` entries with a NUL after each; a NUL cannot be part of a value of the environment.

## Approach

`--env-file0 PATH` of `run`, `run -d`, `create` and `exec` (also `--env-file0=PATH`): the checks of `--env-file` (a file, readable, at most 1 MiB), entries split at each NUL, each `KEY=VALUE` with a name and kept byte for byte; the order rule of `--env-file`.

## Decision

-

## Prove

As uid 1000: `printf 'KEY=line1\nline2\0' > F; podvm run --rm --env-file0 F IMAGE python3 -c 'import os; print(repr(os.environ["KEY"]))'` prints `'line1\nline2'`, and no `/proc/*/cmdline` of the host holds the value while a unit and a machine guest run.

## Done

**Done (2026-11-18).** `run::parse::values::read_env_file0`, wired in `run` and `exec`, with parity rows and the help. Measured as uid 1000 on the cloud host with `docker.io/library/python:3.13-slim`: a value `line1\nline2-SEKRET` and a value `two words` reach the payload of a foreground run as written; `run -d --env-file0=F` and `exec --env-file0 F` give the same value; an entry with no `=` exits 125 with one line. While a unit ran, no `/proc/*/cmdline` of the host held the value. The machine tier under TCG (`docker.io/library/alpine:3.20`): the guest prints both lines, and no process of the host, QEMU included, holds the value in its argv (the values go into the init script of the initrd; the keeper of `run -d` takes the path of the file, not the values). The incus tier: by reading of the code, the values of `run -d` go into `/.podvm/cmd` of the instance (a file of root, mode 0600) and those of a foreground run and of `exec` into the request of the incus API; podvm starts no `incus` program.

# T-1974: The outside pass of 2026-11-18, the second: a P0 and four P1 faults of the new surface

**Source:** the outside pass of the gate of `0.2.0-beta.33` (T-1949, `docs/maintenance.md`), 2026-11-18: an agent with the binary of `9f714c7`, `podvm man` and a filter that denies user namespaces, as uid 1000 on the cloud host
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** partial

## Problem

The pass found 1 P0, 4 P1, 7 P2 and 5 P3 faults (OR-01 to OR-17). P0 (OR-01): on the syscall tier, `exec` followed a symbolic link that replaced a volume source after the start, and read and wrote out of `--podvm-volume-base`. P1: Ctrl-C of `run -it` ended podvm and not the payload (OR-02); Ctrl-C of `run -t` did nothing (OR-03); `exec` with no `-w` refused where the `-w` of the unit is in a volume (OR-04); a foreground syscall-tier `-v H:/tmp` was refused as a second volume at `/tmp` (OR-05). P2: an absolute link in a volume of the syscall tier did not resolve, so `python -m venv` there broke (OR-06, T-1975); `getsockname` names `/proc/self/fd/N/...` (OR-07); a source out of the base is accepted with no word (OR-08); exit 127 for a refused volume, a file as a volume source, a directory as the command and an environment over the kernel's limit on the syscall tier (OR-09 to OR-12). P3: OR-13 to OR-17.

## Premise

Each finding was reproduced twice by the pass.

## Approach

The P0 and the P1 faults, and OR-06 (a venv in a work directory of a unit), before the beta; the others with the quality entries of their class.

## Decision

-

## Prove

As uid 1000: the repro of OR-01 to OR-06 of the pass gives the result of the fix (`scratchpad` scripts `or05.sh`, `or06.sh` and the commands of the Done record).

## Done

**Partial (2026-11-18).** OR-01: the handler of `exec` on the syscall tier takes `PODVM_VOLUME_BASE` of the record (`lifecycle::syscall::exec_entry`), so a link that replaced a source is a refusal; a refused volume of the handler exits 125, not 127 (also OR-09). Measured: after `mv B/u B/u.old; ln -s OUT B/u`, `exec` exits 125 with "its host path holds a symbolic link under its base", reads nothing out of B and writes nothing there. OR-02: the relay of `-it` sends SIGINT to the payload (`run::pty::set_payload`); OR-03: with no `-i` the terminal stays cooked, and the relay threads block the signals that the waiter forwards. Measured with a payload whose handler logs SIGINT and exits 5: `-it` and `-t` each give the log line and exit 5. OR-04: `exec` passes the binds of the record to the plan of the joined entry and to its own check (`exec::in_bind`): `exec` of a unit of `-w /vol/sub -v V:/vol` prints `/vol/sub`, and a write lands in V. OR-05: a volume or `--tmpfs` at `/tmp` replaces the `/tmp` of the syscall tier (`run::binds::tmp_is_given`): `-v H:/tmp` writes into H. OR-06: T-1975. Remaining: OR-07, OR-08, OR-10 to OR-17. A fault of the OR-04 fix (found by the uid-1000 tests of the beta.34 gate, `tests/tmpfs_exec.rs`): the binds that `exec` gives the entry held the `--tmpfs` directory of an ended foreground run, and `exec` refused it with 125; the binds now leave out a `--tmpfs` directory that is gone, as the table of T-1830 does (`exec/enter.rs`). The 29 uid-1000 test binaries pass.

# T-1980: The faults of the third outside pass (2026-11-18, the gate of beta.34)

**Source:** the outside pass of the gate of `0.2.0-beta.34` (TODO/gate.md T-1949): an agent with the binary and `podvm man` only, as uid 1000
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** open

## Problem

The pass found 0 P0, 2 P1, 5 P2 and 10 P3 faults (OS-01 to OS-17). The P1 faults are T-1978 (OS-01, `posix_spawn` of a link in a volume on the syscall tier) and T-1979 (OS-02, a link in a volume on the loader family), both done. Open: OS-03 (P2, on the loader family with alpine, `ls -l` of a link that the payload makes in the tree shows `-> /`), OS-04 (P2, a file as `-v` source on the syscall tier: "native-static rung: the volume ...: errno 20"), OS-05 (P2, a refused run of the syscall tier leaves `tmpfs/PID/0` in the store), OS-06 (P2, `--podvm-volume-base` takes a source with `..` that leaves the base, and a source out of the base), OS-07 (P2, a command that is not runnable: 125 or 127 where the manual gives 126, and "names no file in the image" for a directory), OS-08 (P3, SIGQUIT to `run --rm` leaves a Dead record), OS-09 (P3, the removal of the tree goes on after podvm exits), OS-10 (P3, `-t` sets no `TERM`), OS-11 (P3, the line of a forwarded signal), OS-12 (P3, the last line of `-it` Ctrl-C on the syscall tier has no CR), OS-13 (P3, `--env-file` names are not checked), OS-14 (P3, the message of `--podvm-tier` names `runsc`), OS-15 (P3, the report: the syscall tier, `oom_kills` and `degradations` are not in the manual), OS-16 (P3, `cp` through a guest-absolute link), OS-17 (P3, `exec` into an exited container runs the command).

## Premise

Each finding was reproduced twice by the pass, on the binary of `65287500` (before T-1976 was done).

## Approach

Work each by its class with T-1947 (fail safe at the edges) and T-1948 (messages from the entered mechanism); OS-04 and OS-07 with OR-10 and OR-11 of T-1974, OS-06 with OR-08, OS-14 with OR-14.

## Decision

-

## Prove

As uid 1000 under `scripts/dev/nouserns.c`: `podvm run --rm --podvm-tier=syscall -v FILE:/f quay.io/almalinuxorg/almalinux:9 true` refuses with 125 and a line that names the cause (OS-04), and leaves no `tmpfs/PID` directory in the store (OS-05); `podvm run --rm --podvm-volume-base B -v B/../x:/v quay.io/almalinuxorg/almalinux:9 true` refuses with 125 (OS-06); `podvm run --rm --podvm-tier=syscall quay.io/almalinuxorg/almalinux:9 /etc` exits 126 (OS-07); each other finding has a test of its class.

# T-1989: The faults of the fourth outside pass (2026-11-18, the gate of beta.35)

**Source:** the outside pass of the gate of `0.2.0-beta.35` (TODO/gate.md T-1949): an agent with the binary and `podvm man` only, as uid 1000
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** open

## Problem

The pass found 0 P0, 6 P1, 3 P2 and 7 P3 faults (OT-01 to OT-16). The P1 faults are T-1983 to T-1988. Open here: OT-07 (P2, on the userland rung `..` after a link folds by its text), OT-08 (P2, on the syscall tier `..` at the root of a volume stays in the volume; OR-15 of T-1974), OT-09 (P2, `system abi`, `load`, `import`, `profile show` and `cp` of a directory without `-r` exit 125 where the manual gives 1 or 2), and OT-10 to OT-16 (P3: a refused start of the tier leaves `tmpfs/PID/0`, as OS-05 of T-1980; a banner of the namespace rung that says two things; and five more in the report of the pass).

## Premise

Each finding was reproduced twice by the pass, on the binary of `87f31bf`.

## Approach

Work each by its class with T-1980 and T-1974.

## Decision

-

## Prove

As uid 1000: `podvm system abi --bogus` exits 2 (OT-09); each other finding has a test of its class.

# T-1992: Each release publishes its binaries on ghcr.io

**Source:** the owner's ruling "ghcr.io" (2026-11-19, `docs/decisions.md`), relayed by PodUtils/podrunner#312
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

podvm publishes its release binaries as GitHub release assets only. podrunner pins each project by an OCI digest beside the SHA-256 of the asset, from one registry (`images/podvm.toml`), and its images are on ghcr.io.

## Premise

`release.yml` builds, signs and publishes the static binaries for x86_64, aarch64 and the other targets of the release, and has `GITHUB_TOKEN`.

## Approach

The form of call C789 of podcrates (PodUtils/podcrates#236, COORD-142), which podnet took first: `.github/workflows/image.yml` builds one image `FROM scratch` for each arch of the matrix of `nightly.yml` (`images/podvm/Dockerfile`: the static binary at `/usr/local/bin/podvm`, `ENTRYPOINT`, the labels `org.opencontainers.image.source`, `.version` and `.revision`) from the assets of the release (no second build; each asset is checked against its `.sha256`), pushes them with the tags `TAG-ARCH`, and joins them in one index `ghcr.io/podutils/podvm:TAG` (and `beta` or `latest`). After the push it pulls each platform of the index by digest and compares the binary with its asset (SHA-256), attests the provenance of the index in the registry (`actions/attest`, `push-to-registry`), checks it with `gh attestation verify`, and adds the digests to the release notes beside the SHA-256 of each binary. `release.yml` calls it with `push: true` after its check of the assets; a dispatch with `push: false` is the dry run. The GitHub assets stay.

## Decision

-

## Prove

`podvm pull ghcr.io/podutils/podvm:0.2.0-beta.N` and `docker pull --platform linux/arm64` of it give the binary of the asset of that release, byte for byte (`sha256sum` equal), and the notes name the digest.

## Done

**Done (2026-11-19).** `image.yml`, `images/podvm/Dockerfile` and the job `image` of `release.yml` are on `main`. The dry run passed (run 44446041112). Two faults of the push were fixed: the check after the push takes the manifest of each platform from the index (`7d895ec`), and the login to ghcr.io stays for `actions/attest` (`930b37e`). Run 44452103325 pushed `ghcr.io/podutils/podvm:v0.2.0-beta.35` (index `sha256:e11a9a7054c4077c24add7ab9f078fd57b82977965a62c42d02c45894fd2cc3a`), compared each of the 7 platforms with its asset, attested the index in the registry, checked the attestation, and wrote the digests into the notes. From the cloud host with no login: the binary of the layer of `linux/amd64` and of `linux/arm64` is the asset byte for byte (SHA-256 `b39df0b1...` and `41377e93...`), and `podvm pull ghcr.io/podutils/podvm:v0.2.0-beta.35` gives that digest. The job of `release.yml` runs first at the next beta, under its gate.

# T-2001: The faults of the fifth outside pass (2026-11-19, the gate of beta.36)

**Source:** the outside pass of the gate of `0.2.0-beta.36` (TODO/gate.md T-1949): an agent with the binary and `podvm man` only, as uid 1000
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

The pass found 0 P0, 1 P1 (OP-04, T-2000, fixed) and these: OP-01 (P2) `PODVM_USERNS=0` gives the userland rung only with a volume, else the namespace rung, and the banner says "namespaces: user+mount" beside `clone(NEWNS)=EPERM`; OP-02 (P2) the syscall tier refuses a `-v` of one file with "errno 20" and no line that names the limit; OP-03 (P2) `npm -v` and `npx` of `node:22-slim` end with SIGSEGV (139) on the syscall tier, while `node` runs; OP-05 (P3) a SIGUSR1 or SIGHUP to a foreground `podvm run --rm` ends podvm and leaves a record `Dead`; OP-06 (P3) `inspect` of a container has no `.State.ExitCode`; OP-07 (P3) the cap of `/tmp` of the syscall tier is not stated.

## Premise

Each finding was reproduced twice by the pass, on the binary of `23562a2`.

## Approach

Work each by its class with T-1989: OP-02 and OP-03 with the volumes and the exec of the syscall tier (T-1652), OP-05 with the signals of the waiter (T-1970), OP-01 with the ladder.

## Decision

-

## Prove

As uid 1000: `podvm run --rm --podvm-tier=syscall -v FILE:/f IMAGE cat /f` prints the file or one line that names the limit (OP-02); `podvm run --rm --podvm-tier=syscall node:22-slim npm -v` prints the version (OP-03); each other finding has a test of its class.

## Done

**Done (2026-11-20).** Each finding of the fifth outside pass is fixed: OP-01, OP-02, OP-03, OP-05, OP-06, OP-07 and the P3 finding, as the paragraph below names each with its test; OP-04 was T-2000.

Partial (2026-11-19): OP-02 is fixed. On the syscall tier a `-v` of one file is a volume of one file (`vols.rs` opens it with no `O_DIRECTORY` and marks it `file`): its path reopens the file through `/proc/self/fd/N` (`path::in_file_volume`), a call on its parent reaches the host file in its host directory (`path::parent`), a path under it is ENOTDIR, and an unlink or a rename of it is EBUSY, as of a bound file. The dispatch test `a_volume_of_one_file_is_the_file` passes. As uid 1000 on the tier with `alpine:3.20`: `cat`, `stat`, `chmod`, `touch` and `>>` of the file work, `rm` and `mv` give "Resource busy", `:ro` refuses a write, and a CA bundle of 121 certificates reads through `-v ca.crt:/ca.crt:ro`. OP-03 is fixed too: the entry of the tier laid the strings of argv and of the environment in falling order, and libuv, which takes `argv[0]` to the end of the last argument as the room of the process title, wrote past the stack at `process.title = "npm"`; they now lie in one block in rising order, as the kernel lays them (`enter::stack`). The dispatch test `the_strings_of_argv_lie_in_rising_order_below_the_environment` fails without the change and passes with it; on the tier, `npm -v` and `npx --version` of `node:22-slim` print 10.9.9 (before: SIGSEGV, 139). OP-06 is fixed (2026-11-20): `inspect` of a container gives docker's `.State.Status`, `.State.Running`, `.State.ExitCode`, `.State.Pid`, `.State.StartedAt` and `.State.FinishedAt` through `--format`, and its JSON gives `State` as docker's object with typed values (`ExitCode` is null, not 0, before an end); `--format '{{.State}}'` stays the word. An instance of the incus tier gives the first three too. The unit test `the_declared_container_fields_are_the_built_ones` holds the names, the render and the JSON. OP-07 is fixed: the help of `--podvm-tier` states the cap of `/tmp` of the syscall tier (256 MiB, set by `--tmpfs /tmp:size=N`, ENOSPC past it), and the unit test `the_help_states_the_default_cap_of_tmp` reads it from `TMP_CAP`. OP-05, measured on `163c231` as uid 1000: a SIGHUP is forwarded (exit 129, no record stays); a SIGUSR1 ends podvm with 138 and leaves the payload and a record `Dead`, as pod-enter's `wait_forwarding` forwards SIGHUP, SIGINT and SIGTERM only; COORD-211 (#608) asks podcrates for the set of call C769 of podcrates, and the parity row of `run` names the limit until then. OP-01 is fixed (2026-11-20): `podvm man` has an ENVIRONMENT section, and the facts of `man --json`, `--roff` and `--llms`, from one table (`crates/podvm/src/environ.rs`) of each variable that a user sets, with its values and its effect. The table says what `PODVM_USERNS=0` does: a foreground run with a volume gets the userland loader family, and a run with no volume gets the namespace rung of pod-enter. The other `PODVM_*` names are sorted as internal or as dev in the same module. The unit test `each_variable_of_the_sources_has_one_home_and_a_user_variable_is_in_the_manual` scans the sources of each crate, so a new name with no home fails it. The `probes` line of the banner now reads `probes (host, outside any user namespace):`, so `mode=namespace` beside `clone(NEWNS)=EPERM` is no contradiction (`podvm_probe::report::PROBES_LABEL`, unit test `the_probe_rows_say_that_they_are_of_the_host_outside_a_user_namespace`). The P3 finding is fixed (2026-11-20): the run makes the mount point of each volume in its own tree, as docker makes it in the layer of a container (`lifecycle::volume::make_mount_points`: a directory, or an empty file for a volume of one file; no link of the image is followed; `/dev`, `/proc` and `/sys` stay the completion's), so a listing of `/` names a volume whose guest path the image lacks. The unit test `the_mount_point_of_a_volume_is_made_in_the_tree` holds the table. As uid 1000 with `alpine:3.20` and `-v DIR:/data`: `ls /` names `data` on the syscall tier and on the loader family of the userland rung (`PODVM_USERNS=0`). OP-05 is fixed (2026-11-20): podcrates `v0.79.0` (podcrates@T-995, the answer to COORD-211) forwards SIGHUP, SIGINT, SIGQUIT, SIGUSR1, SIGUSR2, SIGTERM, SIGALRM and SIGPWR in `wait_forwarding` (`pod_enter::WAIT_FORWARDED`). podvm's part: the outer process of the user namespace relays SIGALRM and SIGPWR too (`userns::sigrelay`), and each thread of a foreground run (the pump of `tee`, the bound of `wall`, the relay of the pty, the start of the hold) blocks the whole set, as a thread that left one unblocked took it with the default action and ended podvm with the payload still running (measured: pid 2 had threads, and SIGUSR1 ended podvm with 138 and left the payload under the reaper). The unit test `the_outer_process_relays_each_signal_that_the_waiter_forwards` holds the set of pod-enter, the relay and the parity row of `run` to one table. As uid 1000 on the cloud host, `run --rm alpine:3.20 sh -c 'sleep 20'`: SIGUSR1, SIGALRM and SIGPWR to podvm print "forwarded SIG... to the payload", podvm exits 138, 142 and 158, and no record and no process stays; SIGHUP gives 129 as before.

# T-2043: `exec -t` gives the command no terminal and does not refuse

**Source:** the sixth outside pass (T-2044), OQ-04 (P1)
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`exec -t NAME tty` (also `-it`, also from a real pty) prints `not a tty` and exits 1, where `run -t` gets `/dev/pts/0` on the same host; the manual says that `-t` is refused by name only where `/dev/ptmx` is unusable.

## Premise

`run -t` opens a pty for the payload (`run::pty`); `exec` takes `-t` and opens none.

## Approach

`exec -t` opens a pty as `run -t` does, on each rung where `run -t` does, and refuses by name elsewhere.

## Decision

-

## Prove

As uid 1000: `exec -t NAME tty` prints a `/dev/pts/N` path and exits 0 on the namespace rung and the loader family; `exec -it` of a shell takes input; a table test holds the refusal where no pty opens.

## Done

**Done (2026-11-20).** `exec -t` opens a pty of the host's `/dev/ptmx` as `run -t` does, and gives its slave to the command as descriptors 0, 1 and 2 on each entry of `exec`: the chroot, the namespace rung, the join of a running container of the namespace rung, and the userland families (`crates/podvm/src/exec/tty.rs`, with the relay of `crates/podvm/src/run/pty.rs`). The pty takes stdin only with `-i`, as in `run`, and its interrupt key goes to the command. A running container of the namespace rung mounts a devpts of its own on `/dev/pts`, so the join takes a pty of that devpts (`/proc/PID/root/dev/pts/ptmx`, `run::pty::Pty::open_in`), and `tty` names it in the container; where that does not open, a pty of the host still gives a terminal (measured: with a pty of the host, `tty` said `not a tty` and `test -t 1` passed). `exec -t` refuses by name, with 125, where `/dev/ptmx` is unusable (T-0503), and into a guest of the machine tier or an instance of the incus tier, whose exec channel carries no terminal. A container with the init of the image keeps the pty of its init (T-2002). The unit test `exec_t_gives_a_pty_or_refuses_by_name` holds the rule for each target. As uid 1000 with `alpine:3.20`, before (`d9b152f`) and after: `exec -t tt tty` of a container of the namespace rung, in a pty and with stdin `/dev/null`, gave `not a tty` and 1, and now gives `/dev/pts/1` and `/dev/pts/0` and 0; `exec -it tt sh` takes input (`echo hi-from-input` prints, `exit 3` gives 3); on the loader family (the fixture of experiment 356, `deny-chroot` with `/dev/ptmx` usable) `exec -t cl tty` and `exec -t IMAGE tty` gave `not a tty` and 1, and now give `/dev/pts/0` and 0; with `/dev/pts` hidden, `exec -t` refuses with the line of T-0503 and 125. On the chroot rung `test -t 0` passes and `tty` finds no name, as `run -t` on that rung (no `/proc`, T-1758).

Amended (2026-12-04, T-1994). `exec -t` and `exec -i` into a Linux guest
of `run -d --podvm-tier=machine` now hold; before, `-t` exited 125 and
`-i` gave the command `/dev/null`. The request of the exec port carries
`tty`, `stdin` and the window of the host terminal. With `-t`, `podvm
guest-channel exec` mounts a devpts where the guest has none, opens a pty,
and gives its slave to the command as its controlling terminal in a
session of its own; the bytes of the master come back as stdout frames.
With `-i`, the host sends its stdin in frames (`0`), the end of a pipe
(`E`) or VEOF of a pty, and `Z` after the exit code, so that the port
takes the next command only after the last frame. A host that leaves
first gives a pipe its end and the session of a pty SIGHUP. The answer
of a command closes with its exit code, so that a process that the
command left behind writes nothing into the next stream; the output of a
pty is drained 1 s after the end of the command
(`crates/podvm/src/machine/guest/exec.rs`, `exec/serve.rs`). With `-it`
and a terminal on stdin, the host terminal is raw to the end. A Windows
guest keeps the refusal of `-t`. Not served: a change of the window
after the start. The table test
`the_exec_port_serves_each_mode_with_one_exit_code` (pipes and a pty,
with and without stdin, the end of stdin, a host that leaves, a command
that does not start, no command: one exit code each, after the output)
and `exec_t_gives_a_pty_or_refuses_by_name` pin the rules. As uid 1000
under TCG, experiment 487 clause 5 with systemd as PID 1: `exec -t` gave
`/dev/pts/0`, a terminal on stdin and 5, and `exec -i` gave the two piped
lines and 6; eleven of eleven clauses PASS
([transcript](../experiments/results/machine-init-lifecycle.txt)). A
check by hand with `alpine:3.22` and podvm's init: `exec -t` gave
`/dev/pts/0` and 5, `exec -i` the piped lines and 6, `exec -it tt sh`
under `script` ran `echo got-$((6*7))` and `exit 3` and gave 3, and
`exec` with no `-t` had no terminal; no emulator stayed.

# T-2044: The faults of the sixth outside pass (2026-11-20, the gate of the next beta)

**Source:** the sixth outside pass (2026-11-20, the gate of the next beta; [the report](../docs/history/outside-pass-2026-11-20.md)): an agent with the binary of `2fc28af` and `podvm man` only, as uid 1000
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

The pass found 1 P0 (OQ-01: T-2040), 3 P1 (OQ-02: T-2041, OQ-03: T-2042, OQ-04: T-2043) and these: OQ-05 (P2) `run -it`: a Ctrl-C does not stop the child of the payload; OQ-06 (P2) `inspect --format` gives lists and maps as flat strings, and the JSON of a container gives `Labels`, `ExitCode` and `Pid` as strings and `Config` as null; OQ-07 (P2) the banner of the namespace rung says no /proc and no PID isolation beside the PID namespace and the /proc that it opens, and `.Exec.Shares` says `filesystem` only; OQ-08 (P2) on the namespace rung, podvm's process is PID 1 of the payload with its argv (the values of `-e`), the environment shows host paths, and the payload inherits descriptors of the lock and the memo; OQ-09 (P2) docker differences that the manual does not name (`TERM` of `-t`, `HOSTNAME`, `exec` into an exited container, `logs --tail all`, `start -a`, `cp CONTAINER:path -`, the text of `-v ...:z` on the namespace rung); OQ-10 (P2) exit codes: E2BIG at `execve` gives 127, and refusals after the parse of `rmi`, `load`, `import` and `cp` give 125 where the manual says 1; OQ-12 (P3) `store/staging/memo-*.tmp` stays after a SIGKILL of podvm; OQ-13 (P3) texts of the manual and of messages.

## Premise

Each finding was reproduced at least twice by the pass, on the binary of `2fc28af` (`docs/history/outside-pass-2026-11-20.md`).

## Approach

Work each by its class: OQ-06 with the fields of `inspect` (T-2001 OP-06), OQ-07 and OQ-13 with the help and the banner, OQ-08 with the entry of the namespace rung, OQ-10 with the table of exit codes, OQ-05 with the pty relay (T-1974).

## Decision

-

## Prove

`sh scripts/dev/checks.sh` passes with a test of the class of each fixed finding; each other finding is a line in "Known gaps" of the release.

## Done

**Done (2026-12-04; partial since 2026-11-23).** The state of OQ-05 to OQ-13, with the merge of the branch `wip/oq-run` on `main`:

| Finding | Entry | State |
| --- | --- | --- |
| OQ-05, Ctrl-C of `run -it` | [T-2052](cli.md) | done: the interrupt and quit keys go to each process of the payload's tree in its process group |
| OQ-06, `inspect --format` | [T-2060](cli.md) | done |
| OQ-07, the banner and `.Exec.Shares` | [T-2053](cli.md) | done: one table `podvm_probe::isolation` |
| OQ-08, podvm's argv, environment and descriptors in the payload | [T-2054](enter.md) | done (2026-12-04): titles and an empty environment, no lock and no host path of the loader family, a PID namespace for each entry of the rung, and no memo and no variable of the interposer in a payload that does not load it; the memo, `LD_PRELOAD` and the variables of a payload that loads the interposer, and the log of `run -d`, stay by design (T-2054) |
| OQ-09, docker differences | [T-2061](cli.md) | done |
| OQ-10, exit codes | [T-2062](cli.md) | done |
| OQ-11, `--podvm-volume-base` on the loader family | [T-2055](enter.md) | done: the manual held the rule; a test holds it |
| OQ-12, `memo-*.tmp` after a SIGKILL | [T-2063](cli.md) | done |
| OQ-13, texts | [T-2064](cli.md) | done |

Left: the remainder of OQ-08 is a line in "Known gaps" of the next release, then this entry is done.

Amended (2026-12-04): done. The "Known gaps" of 0.2.0-beta.42 has the line ("podvm's descriptor of the memo of the interposer, and `/.podvm/interpose.so`, reach the payload (T-2054, QA-B42-11)"), and T-2054 is done: its last two items are fixed where the interposer does not load and by design where it loads. Each finding of the table is done.

# T-2046: `logs` loads the whole log into memory and has no bound of bytes

**Source:** PodUtils/podrunner#333 (COORD-115 of podrunner)
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

podrunner reads the log of a unit at the end of each job with `podvm logs CONTAINER` and `podvm logs --podvm-tier=incus NAME`, and a job sets the size of that log. `logs` reads the whole log into memory before it writes (`pod_supervise::logs` gives one `Vec`; `--tail` and `-f --tail` read the whole log too), so a log of 200 MB costs 200 MB of the host's memory before podrunner can stop the read. `logs` has no flag that stops after N bytes.

## Premise

The log of a container is one file (`$store/containers/ID/log`); a read with a seek and one buffer gives each byte in order. The API of incus gives a file whole (`GET /1.0/instances/NAME/files?path=`), and `pod-incus` reads that answer whole, 64 MiB at most (`Settings::max_body`).

## Approach

`logs` streams the log from its start to stdout through one buffer of 64 KiB, finds the start of `--tail N` from the end in pieces of the same size, and takes `--limit-bytes N`: stop after the first N bytes and exit 0. One parser of a whole number with a range reads `--tail` and `--limit-bytes`. The incus path takes `--limit-bytes` and `-f` with it; its memory bound is the one of `pod-incus`, and the help names it. Ask podcrates for the stream in `pod-supervise` and for a ranged read of a file in `pod-incus`.

## Decision

`--limit-bytes` composes with `--tail` (the first N bytes of the tail) and with `-f` (the follow ends at N bytes, or at the end of the container). `--since`, `--until`, `-t` and `--details` have no row in the parity table, so `logs` refuses them by name with 125. N is from 1 to 9223372036854775807 (the largest `off_t`); 0, a sign, a letter and a larger N are refused by name with 125.

## Prove

As uid 1000: a container whose log is 200 MB; the peak RSS of `podvm logs` under `/usr/bin/time -v` before and after; `--limit-bytes 1000` gives exactly 1000 bytes and exit 0. A table-driven test of the parse and of the combinations. Clause 25 of experiment 434 on the incus tier.

## Done

**Done (2026-11-20).** `logs` streams the log from its start to stdout through one buffer of 64 KiB (the module `stream` of `podvm-supervise`, now `pod_supervise::stream` of podcrates `v0.81.0`: `copy_range`, and `tail_start`, which finds the start of the last N lines from the end in pieces of the same size), on each path: a container, `-f` (the first read, then `pod_supervise::follow_from` from its end), `--tail` and `-f --tail`, and the serial log of a detached machine, which ignored `--tail` before. `--limit-bytes N` stops after the first N bytes with exit 0; with `--tail` it gives the first N bytes of the tail, and with `-f` the follow ends at N bytes (a writer that refuses each write past the bound ends `follow_from` at once) or at the end of the container. `--since`, `--until`, `-t` and `--details` have no row in the parity table and are refused by name with 125. One parser of a whole number with a range (`lifecycle::logs::whole`) reads `--tail` (0 to 2^64-1) and `--limit-bytes` (1 to 9223372036854775807); 0, a sign, a letter, an empty value and a larger N are refused by name with 125. On `--podvm-tier=incus` the verb takes the same parser, `-f` and `--limit-bytes` (`crates/podvm/src/incus/logs.rs`) and refuses `--tail` as before; the API of incus gives the file whole and `pod-incus` reads it whole, 64 MiB at most, so podvm holds the log in memory and refuses a larger one, and the help, the parity row, `docs/limits.md` and `docs/incus.md` say so. A write to a closed stdout ends with SIGPIPE (T-1769), and where SIGPIPE is ignored with exit 125 and one line (T-1816), never a panic. The unit tests `the_values_of_logs_are_parsed_by_one_rule`, `limit_bytes_composes_with_each_flag_of_logs`, `the_copy_of_a_log_is_the_slice_of_the_whole_read` and `the_help_states_the_bounds` hold the parse, the combinations and the copy; `the_tail_from_the_end_is_the_tail_of_the_whole_read` holds `tail_start` to `pod_supervise::tail_offset` for each text, count and size of piece; `the_log_of_an_instance_stops_at_the_limit` holds the incus path against a stand-in of the API. As uid 1000 with `mirror.gcr.io/library/alpine:3.20`, a container whose log is 200,000,000 bytes: `podvm logs` of `bf0608c` has a peak RSS of 200,160 KiB, and now 4,952 KiB with the same 200,000,000 bytes on stdout; `--tail 1` of the same log (no line end) 4,952 KiB; `--limit-bytes 1000` gives 1000 bytes and exit 0; `-f --limit-bytes 20` of a container that runs 30 s more ends after 0.3 s with 20 bytes and 0. Clause 25 of experiment 434 (`PODVM_434_MIRROR=1`) passes: `--limit-bytes 4` of a running instance gives `star` and 0, `-f --limit-bytes 3` ends with `sta` and 0, and `--limit-bytes 0` is refused by name with 125. The ask to podcrates: the stream of `stream.rs` in `pod-supervise` (`logs`, `follow_tail` and `append_from` read whole), and a ranged or streamed read of a file in `pod-incus`; the lead writes it as a COORD issue.

Amended (2026-11-21, [T-2066](deps.md), podcrates `v0.81.0`, the answer to #631). podvm takes `pod_supervise::stream` (`open`, `open_log`, `tail_start`, `copy_range`, `Capped`) and `follow_from_limit`, and its own module `stream` and its tests are gone: the tests of the stream are the crate's. `pod_supervise::logs` and `follow_tail` now open the log with `O_NOFOLLOW` too, so each read of a log of podvm refuses a symbolic link at the place of the log (podvm's `logs` did so before). `logs -f --limit-bytes N` is `podvm_supervise::follow_from_limit`. On `--podvm-tier=incus` each read is `Client::get_file_to(name, LOG, Some(ByteRange::from(seen)), left, out)`: the bytes from the offset that podvm wrote last, in pieces of 64 KiB, and no bound of 64 MiB; the help, the parity row, `docs/limits.md` and `docs/incus.md` say so. The unit test `the_log_of_an_instance_stops_at_the_limit` has rows for a log of 200,000 bytes through a client whose `max_body` is 4,096 (whole, to 70,000 bytes, and with `-f` to 65,537 bytes), and `the_help_states_the_bounds` holds that the help names no bound of MiB. Clause 25 of experiment 434 on route A is not run again for this take.

# T-2060: The sixth outside pass, OQ-06: `inspect --format` gives lists and maps as flat strings

**Source:** the sixth outside pass (T-2044), OQ-06 (P2)
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

`inspect --format '{{json .Config.Env}}'` gives one string of the variables, space-joined; `{{.Config.Cmd}}` gives `python3`, where docker gives `[python3]`; and `{{json .Labels}}` of a container gives `"team=ci"`. The JSON of a container gives `Labels`, `ExitCode`, `Pid` and the counts of `End` as strings, and has no `Config`. docker gives lists, maps and numbers, and the manual says that `--format` reads the same fields as `inspect`.

## Premise

The engine of `--format` (`crates/podvm/src/format.rs`) took each field as text. An image built its fields as flat text (`config_flat`) and its document as JSON by a second path. A container built its fields as text, and the document wrapped each of them as a JSON string (`json_of`).

## Approach

One model of the fields, typed as docker types them. The engine takes a JSON value for each field: `{{json .X}}` prints it as JSON, and `{{.X}}` prints it as Go does (`[a b]` for a list, `map[k:v]` for a map in key order, a dash for null). An image reads its fields from the one document that plain `inspect` prints (`inspect_doc`). A container types its text fields in one place (`lifecycle/typed.rs`), and plain `inspect` and `--format` both read that. A container has docker's `Config` (`Env`, `Cmd`, `Image`, `WorkingDir`, `Labels`); `Env` leaves out the `PODVM_*` variables and `LD_PRELOAD` of the entry, as `exec` does.

## Decision

-

## Prove

Two table tests hold each field type against docker's: `the_fields_of_an_image_have_dockers_types` and `the_fields_of_a_container_have_dockers_types`. As uid 1000: `inspect --format '{{json .Config.Env}}|{{.Config.Cmd}}'` of an image gives `["PATH=..."]|[/bin/sh]`; a container made with `--label team=ci` gives `{"team":"ci"}` for `{{json .Labels}}`, and a number for `{{json .Pid}}`.

## Done

**Done (2026-11-21).** The engine takes typed values (`format::render_typed`, `Typed`, `go_text`), and `render` and `render_with_documents` keep their text interface through it. `inspect` of an image builds one document, and `--format` reads its parts by their dotted names (`images/inspect.rs`: `inspect_doc`, `inspect_fields`); `config_flat` is gone. `inspect` of a container types its fields in `lifecycle/typed.rs`: `Pid`, `LauncherPid`, `ExitCode` and `End.*` are numbers (null where the record has none), `State.Running` is a boolean, `Labels` and `Config.Labels` are maps, `Config.Env` and `Config.Cmd` are lists, and `State` is docker's object in JSON and the word in text. `Config` and `Config.*` are new fields of both kinds. A dash in text is a null in JSON. Before (the binary of `3fa36a6`): `{{json .Labels}}` gave `"team=ci"`, `{{json .Pid}}` gave `"27332"`. After: `{"team":"ci"}`, `16763`, `{{.Labels}}` gives `map[team:ci]`, `{{.Config.Cmd}}` gives `[sleep 300]`, and an image of Alpine 3.20 gives `["PATH=..."]|[/bin/sh]`. The two table tests hold the types.

# T-2061: The sixth outside pass, OQ-09: docker differences of `-t`, `exec`, `logs`, `-v` and the manual

**Source:** the sixth outside pass (T-2044), OQ-09 (P2)
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

Six differences from docker: `run -t` sets no `TERM` (docker: `xterm`); `HOSTNAME` is not set to the short id of the container, and the host name is the host's; `exec` into an exited container runs, and docker refuses it; `logs --tail all` is refused; `-v H:G:rw,z` is refused with a text that is false on the namespace rung; `start -a` and `cp NAME:PATH -` are refused as unknown.

## Premise

Each is a difference that the manual does not name. The refusal of `z` is checked at the parse, where the rung is not known.

## Approach

Fix the clear ones: `TERM=xterm` for `-t` where neither the image nor `-e` sets `TERM`; `exec` refuses a container that exited or died with `container NAME is not running (STATE)` and exit 1, the code of a refusal after the parse in `podvm-probe::exit`; `--tail all` is the whole log; `z` and `Z` are accepted and do nothing (podvm labels nothing for SELinux, and docker does nothing where SELinux is off). Name the rest in the parity table as known differences: `start -a`, `cp NAME:PATH -`, and `HOSTNAME`.

## Decision

-

## Prove

A table test for each rule: `a_tty_gets_term_xterm_unless_the_caller_set_one`, `exec_into_a_container_that_ended_is_refused`, `tail_all_is_the_whole_log`, and the table of `a_volume_spelling_podvm_cannot_serve_is_refused`. As uid 1000: `run -t` prints `TERM=xterm`; `exec` into an exited container exits 1 with one line.

## Done

**Done (2026-11-21).** `TERM=xterm` (`run/home.rs`: `tty_term`), the refusal of `exec` into an exited or dead container (`exec/ns.rs`: `not_running`, exit 1; a created container keeps the entry of T-0505), `--tail all` (`lifecycle/logs.rs`), and `:z`, `:Z` as no-ops (`lifecycle/volume.rs`). Left, and named as known differences in the parity table (so in `podvm man`): `start -a` and `cp NAME:PATH -`, which need an attach (the follow of `logs`, `wait` and the signals) and a tar writer that are not small; and the host name of a run with no `--hostname`, which is the host's, with no `HOSTNAME`, because a foreground run has no container id at the entry. Before (`3fa36a6`): `exec c1 echo into-exited` gave `into-exited` and 0; `--tail all` gave 125; `-v ...:rw,z` gave 125. After: 1 with the line "podvm exec: container c1 is not running (exited)" and the way to start it; the whole log; 0.

# T-2062: The sixth outside pass, OQ-10: exit codes are not the documented ones

**Source:** the sixth outside pass (T-2044), OQ-10 (P2)
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

An E2BIG of `execve` (a 1 MB value of `--env-file`) exits 127, and the manual says that 126 is the command found and not invocable. The manual says that a refusal after the flags parsed exits 1, and `rmi` of a referenced image, `load` of a tampered or unreadable archive, `import` of a `.gz` and `cp CONTAINER:/../../etc/shadow` exit 125.

## Premise

`pod-enter` reads E2BIG as "not found" (`invocable_but_refused` names five errnos). Each refusal that exits 125 set `EXIT_RUNTIME_ERROR` by hand, beside the table of `podvm-probe::exit`.

## Approach

One table: `podvm-probe/src/exit.rs` (`CASES`, and the code of the manual's `GLOBAL`). `cannot-invoke` holds E2BIG, and `cli-error` names the refusals above. The code follows the table: `podvm_enter::ExitCode` gives 126 for an E2BIG; `rmi`, `cp` and the archive verbs give 1. A failure of the store stays 125. The ask for podcrates (#639, COORD-225): `invocable_but_refused` takes E2BIG, and podvm then drops its read of the text.

## Decision

-

## Prove

`errors_map_to_dockers_codes` (E2BIG gives 126) and `a_refused_archive_exits_with_the_code_of_the_table`. As uid 1000: `run --env-file` with a value of 1 MB exits 126; `rmi` of a referenced image, `load -i /etc/shadow`, `import a.gz` and `cp c:/../../etc/shadow x` exit 1.

## Done

**Done (2026-11-21).** The refusals after the parse exit 1: `rmi` of an image that a container uses, the gate of `cp` (`the copy is refused`, and a link in the path), and `load` and `import` through one function (`images/save_load.rs`: `archive_exit`, a refused archive or a file of the caller that does not read gives 1, a failure of the store 125). `podvm_enter::ExitCode::exit_code` gives 126 where `pod-enter` reports "not found" with E2BIG in its text (a stand-in until podcrates takes E2BIG; the lead writes the COORD issue). `CASES` names both. As uid 1000 with `alpine:3.20`, before (`3fa36a6`) and after: `run --env-file` with a value of 1 MB gave 127, and now gives 126; `rmi` of an image that a container uses, `load -i /etc/shadow`, `import` of a `.gz` and `cp c:/../../etc/shadow x` gave 125, and now give 1.

Amended (2026-11-23, [T-2066](deps.md)): podcrates `v0.82.0` (`pod-enter`, the answer to #639) gives `Error::CannotInvoke` for an E2BIG of `execve`, and for `EINVAL` and `ELIBBAD`, and keeps a refused errno across the search of `PATH`. `podvm_enter::ExitCode::exit_code` no longer reads the text `E2BIG (7)`, and `errors_map_to_dockers_codes` no longer holds that text; the row `cannot-invoke` of `CASES` names each errno of `invocable_but_refused` of the crate. On the cloud host, the build of the take with a value of 200,000 bytes in `--env-file` and an image whose `/bin/prog` is a script: `run p:1 prog` and `run p:1 /bin/prog` exit 126 with "execve of every candidate path failed with E2BIG (7)", as root and as uid 1000 (the namespace rung, with and without `PODVM_USERNS=0`). The test of each rung is podcrates' `exec_refused.rs`: the loader family does not take a script payload, so a podvm test of the run would prove a different rung on each host.

# T-2063: The sixth outside pass, OQ-12: a SIGKILL of podvm leaves `staging/memo-*.tmp`

**Source:** the sixth outside pass (T-2044), OQ-12 (P3)
**Category:** cli
**Milestone:** none
**Priority:** P3
**Effort:** S
**Status:** done

## Problem

A SIGKILL of podvm leaves `store/staging/memo-<pid>-<n>.tmp`, and `rm -f` and `container prune` do not remove it.

## Premise

The memo of a foreground run is a file of `staging/` that the run removes when it ends. The sweep of `staging/` took only `*.partial`. A pid is not a proof of an owner across PID namespaces, so the pid in the name cannot decide.

## Approach

A run takes an exclusive `flock` on its memo when it makes the name (`interpose::ephemeral_memo_path`), close-on-exec, until the process ends, however it ends. `Store::sweep_staging` removes a `memo-*.tmp` that it can lock, and that is 10 s old (a file between its creation and its lock is young); `container prune` removes one that no lock holds at once.

## Decision

-

## Prove

`the_sweep_removes_the_memo_of_a_dead_run_and_only_that`: one table of lock, age and name. As uid 1000: `kill -9` of a foreground `run`, then `container prune`: no `memo-*.tmp` stays.

## Done

**Done (2026-11-21).** `Store::sweep_staging` and `sweep_staging_aged` (`podvm-image/src/store/blobs.rs`) take `memo-*.tmp` by the lock, and each `podvm` command that opens the store sweeps with an age of 10 s; `container prune` sweeps with none. A live run holds the lock (`interpose::hold_memo`), a payload does not (close-on-exec). The table test holds the rule for a locked file, a young file, a name that is not a memo, and a `.partial`.

# T-2064: The sixth outside pass, OQ-13: texts of the manual and of messages

**Source:** the sixth outside pass (T-2044), OQ-13 (P3)
**Category:** cli
**Milestone:** none
**Priority:** P3
**Effort:** S
**Status:** done

## Problem

The section of `container prune` in the manual says that it is no command; it is one. The manual says that `--read-only` is refused outside the loader family, and it works on the namespace rung. `--timeout 99999999999999999999` says "takes whole seconds over 0". `--report tmp/nodir/r.json` says that the directory "takes no file of the caller". The lines for a forwarded signal and for a signal exit of the payload have no `podvm` prefix. `--env-file` with bytes that are not UTF-8 names no file and no line. (The version of the candidate was a build before the bump, and is not a fault.)

## Premise

Each text was written for the first case that the author saw. `pod-enter` writes the two lines of the wait to a writer that the caller gives, with no name of the program.

## Approach

Each text says what is true. A table test holds the refusals of a value (`a_refused_value_says_what_is_wrong_with_it`). A writer that starts each line with `podvm: ` wraps the writer of each wait (`podvm_enter::wait_forwarding`).

## Decision

-

## Prove

`a_refused_value_says_what_is_wrong_with_it`, `the_lines_of_the_wait_start_with_the_name`; `podvm man container prune` shows the usage; the help and the parity row of `--read-only` name the namespace rung.

## Done

**Done (2026-11-21).** `--timeout` names the bound (`run/parse/bound.rs`: from 1 to 18446744073709551 seconds, and a number of digits over it is too large); the directory of `--report` that is not there says `does not exist`; `--env-file` names the file, the line and the byte; the lines `forwarded SIGINT to the payload (pid N)` and `the payload died on SIGINT: exit 130` start with `podvm: `; the section of `container prune` shows its usage (`man.rs`); `--read-only` is documented for the namespace rung.

# T-2052: `run -it`: the interrupt key does not stop the foreground child of the payload

**Source:** the sixth outside pass ([T-2044](cli.md)), OQ-05 (P2)
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

In a pty, `run --rm -it IMAGE sh -c 'echo ready; sleep 6'` and a `^C` after 3 s: the run ends after the `sleep` (about 6 s), and a trap of `sh` runs only then. With `-t` and no `-i` the same key ends the run at once. The manual: "a SIGINT or SIGQUIT of the terminal reaches the payload once".

## Premise

The slave of the pty is not the controlling terminal of the payload (pod-enter makes no session; COORD-188 asks for one), so the line discipline signals no process. With `-i` the terminal of the caller is raw, and podvm takes the `VINTR` byte out of the input and sends SIGINT to the pid of the payload alone (`run/pty.rs`, T-1970). A shell runs its trap after its foreground command ends, and `sleep` got no signal. With no `-i` the terminal of the caller stays cooked: its key goes to the whole process group of podvm, which holds the payload and its children.

## Approach

Send the signal of a key as a terminal does: to each process of the tree of the payload that is in the process group of the payload. Read the tree in the procfs whose pids are the pids of the payload.

## Decision

2026-11-21, the session's call. The keys are `VINTR` (SIGINT) and `VQUIT` (SIGQUIT), read from the pty where its `ISIG` is on; `VSUSP` stays a byte of the input, as no job control can continue a stopped payload. A process of podvm in the tree (the relay of `exec` that stays in a PID namespace) gets no signal: it forwards one, and the payload would take it twice. A process that left the group (`setsid`) gets none, as from a terminal. Where no procfs gives the tree, the payload alone gets the signal, as before.

## Prove

In a pty, as root and as uid 1000 with a subordinate range, on the namespace rung: `run --rm -it` and `exec -it` into a `run -d` container of `sh -c 'trap "echo got-INT; exit 9" INT; echo ready; sleep 6'`, `^C` after 3 s: the trap runs at once and the exit is 9. A table-driven test of the targets of a key.

## Done

**Done (2026-11-21).** `crates/podvm/src/run/pty/keys.rs` (new) gives the targets of a key: the payload and its descendants (`pod_supervise::launcher::tree::descendants`) in the process group of the payload, less each process whose program is podvm's (`/proc/PID/exe` against `/proc/self/exe`), else the payload alone; `run/pty.rs` reads `VINTR` and `VQUIT` of the pty (`keys_of`) and sends their signals to those targets. The procfs is `/proc`, and for `exec` that joined the PID namespace of a run (T-1910) the `/proc` of the run through the root of its payload (`exec::tty::proc_of`, `userns::joined_root`, `/proc/PID/root/proc` with the host pid of the join): there the `/proc` of podvm names the pids of the host, and the pid of the payload is a pid of the run. Measured on the cloud host with `mirror.gcr.io/library/alpine:3.20` and a `^C` (0x03) 3 s after the start, in a pty (`script` of Python): before (the binary of `main` at `3fa36a6`), `run -it` gave `got-INT` after 6.2 s (uid 1000) and 6.0 s (root), and `exec -it` into a `run -d` container after 5.2 s and 5.0 s; after, 3.4 s, 3.1 s, 2.0 s and 2.0 s, each with exit 9, and with no trap `the payload died on SIGINT: exit 130` after 3.2 s; `-t` with no `-i` gave the trap at once before and after. The unit tests `a_key_signals_the_group_of_the_payload_in_its_tree` (six shapes of a tree), `the_group_is_read_after_the_last_parenthesis`, `the_tree_of_a_live_process_names_its_child` and `the_keys_of_a_fresh_pty_are_intr_and_quit` hold the rule. The parity row of `run -t` names the keys, and no longer says that `tty` finds no name on the namespace rung: the rung mounts a `/proc`, and `tty` prints `/dev/pts/N` as root and as uid 1000.

At the merge of `wip/oq-run` (2026-11-23, call C29), the cuts of its size commit (2026-11-21, call C24) in the key relay: `keys_of` gives a fixed pair, where byte 0 is no key, and `tree_of` adds the payload once after its descendants. Both stay: the code is simpler and the behaviour is the same. The cut also put the choice of the second procfs on `userns::joined` in place of a test of `self` in each procfs (`own_proc`). Measured at the merge as uid 1000, with `exec -it` into a `run -d` container: both forms gave the trap after 6.1 s, not 3 s. The process of the join is a member of the PID namespace of the run but not of its mount namespace: `self` of the `/proc` of the run is `ENOENT` for it, and that `/proc` is mounted only in the mount namespace of the run, so the path of the root in the store shows an empty directory and the key went to the payload alone. The fix: the join keeps the host pid of the payload of the run (`join::JOIN_PID`), and the key reads `/proc/PID/root/proc`. After, on the cloud host with `mirror.gcr.io/library/alpine:3.20` and a `^C` 3 s after the start, twice each: `run -it` and `exec -it`, as root and as uid 1000, each gave `got-INT` after 3.0 s with exit 9.

# T-2053: The banner, `--strict` and `inspect` of the namespace rung deny the PID namespace and the `/proc` that the run has

**Source:** the sixth outside pass ([T-2044](cli.md)), OQ-07 (P2); PodUtils/podvm#557 (the mtab of `--strict`, T-1953)
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

On the namespace rung, `run --verbose` says "this mode does NOT provide: user, pid or network isolation, or a /proc filesystem" and "no /proc is mounted in the payload root", and then "podvm opened a user, a PID and a UTS namespace for this run ... and the payload has its own /proc". `--strict` warns "/proc is not mounted in the root" (the mtab fixup). In the payload, `mount` lists `proc on /proc` and `ps` shows a private PID table. `inspect --format '{{.Exec.Mode}} | {{.Exec.Shares}}'` of a container gives `fresh-chroot | filesystem`, and `exec c1 ps` lists the processes of the container.

## Premise

Each text came from the name of the rung (`Rung::must_never_claim`, `Provides::of` of `pod-hostprobe`, the `/proc` sentence of `podvm_probe::report`, the constants `EXEC_MODE` and `EXEC_SHARES`), not from the run. What a run of the rung opens depends on the caller and the verb: podvm's user, PID and UTS namespace for a foreground run of uid 1000 (T-1909), pod-enter's user namespace and the PID namespace of `Plan::pid_namespace` for `run -d` (T-1930), a mount namespace only for uid 0; pod-enter mounts a `/proc` where the image has the directory. podvm never set `entry_mounts_proc` of the completion (`pod-rootfs`, #557).

## Approach

One table of the parts of an entry (user, pid, uts, net, mount, proc), and the facts of one entry, from which the banner, `--strict`, `inspect`, the line of `exec` and the manual read.

## Decision

2026-11-21, the session's call. The table is `podvm_probe::isolation` (`ROWS`, `Opened`, `of_entry`). The "does NOT provide" words of the namespace rung stay those of `pod_hostprobe::select::Rung::must_never_claim_with` (rule 2a): the table gives it the parts. The record keeps the words of the parts (`Hardening::opened`, optional, so an older record parses); a record of the rung with none reads as its mount namespace. `.Exec.Mode` of a container of the namespace rung is `join`, and `.Exec.Shares` is `filesystem` and each namespace that `exec` into the running container joins (the UTS namespace only with the user namespace: podvm's join of T-1910 takes it, pod-enter's does not). The other rungs keep `fresh-chroot | filesystem`.

## Prove

As root and as uid 1000 with `public.ecr.aws/docker/library/alpine:3.20`: `run --verbose` names the parts that the run opens and denies none of them; `run --strict` gives no mtab warning; `inspect` of a `run -d` container gives `join` and its namespaces; `podvm man` has the table. A table-driven test of each shape of an entry.

## Done

**Done (2026-11-21).** `crates/podvm-probe/src/isolation.rs` (new) holds the table and `of_entry` (the facts: podvm's user namespace, uid 0 of the host, `run -d` or `create`, `--hostname`, a `/proc` directory in the image); `podvm_probe::report::entry_banner_of` takes the `namespaces:` and `pids:` cells, the "does NOT provide" line, the `/proc` sentence, and a line where the `/proc` of the payload lists the processes of the host, from it; `run/acquire.rs` gives the facts of the run, sets `entry_mounts_proc` of the completion, and keeps the words in the record; `lifecycle/copy_tree.rs` gives `.Exec.Mode` and `.Exec.Shares`; `exec` into a running container of the rung says that it joins (`exec::joined_line`); `podvm man` has an ISOLATION section from the table; the parity row of `exec` no longer says "never an entry into a running container's namespaces". Measured on the cloud host with `mirror.gcr.io/library/alpine:3.20`. Before (`main` at `3fa36a6`), as uid 1000 and as root: `namespaces: mount-only`, `pids: host-shared`, "does NOT provide: user, pid or network isolation, or a /proc filesystem", "no /proc is mounted", the mtab warning of `--strict`, and `fresh-chroot | filesystem`. After, as uid 1000: `namespaces: user+pid+uts+mount`, `pids: private`, "does NOT provide: network isolation", no `/proc` sentence, no warning of `--strict`, and `join | filesystem+user+pid+mount` for a `run -d` container; as root: `namespaces: mount-only`, `pids: host-shared`, "does NOT provide: network isolation, or user isolation, or pid isolation", a line that the `/proc` of the payload lists the processes of the host, no mtab warning, and `join | filesystem+pid+mount`. The unit tests `each_statement_of_an_entry_reads_its_facts` (eight shapes: each cell, the words, the record, `.Exec.*` and the line), `the_manual_names_each_row_and_each_shape`, `an_unknown_word_of_a_record_is_left_out` and `the_namespace_banner_reads_what_the_entry_opened` hold the rule. Not changed: the reason of the built-in profile of Chromium (`profile/builtin.rs`) still says that the namespace rung mounts no `/proc`; the profile keeps the loader family for its other reasons.

The cuts of the size commit of `wip/oq-run` in the table (reviewed at the merge, 2026-11-23). Kept: the banner has no line "this run opens: ..." that repeats the `namespaces:` cell in long words; its one added line says that the `/proc` of the payload lists the processes of the host where the run has no PID namespace (`Opened::line`). Reverted: the rows as a `match` and the shapes as a function (the cut was for the relocations only; a static table `ROWS` and `SHAPES` is the table that the manual reads), the words of the record as one string (`Hardening::opened` stays a list of words, as JSON gives a list), and the shorter texts of the manual, of `exec`, and of the parity rows of `exec` and `run -t`.

# T-2070: The faults of the seventh outside pass (2026-11-23, the gate of the next beta)

**Source:** the seventh outside pass (2026-11-23, the gate of the next beta): an agent with the release binary of `4887fb72` and `podvm man` only, as uid 1000 through `setpriv`, with a store root that root owns with mode 777, for about one hour
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** partial

## Problem

The pass found 18 faults, OR-B38-01 to OR-B38-18. The tester gave OR-B38-01 P1, OR-B38-02 to OR-B38-10 P2 and OR-B38-11 to OR-B38-18 P3; the lead made OR-B38-06 P1 and OR-B38-09 P3. The rule of the gate: no P0 or P1 finding stays open.

## Premise

Each finding was reproduced at least twice by the pass, on the binary of `4887fb72` (`--version` 0.2.0-beta.37).

## Approach

Fix the two P1 findings and the P2 findings that the lead marked "fix"; give OR-B38-05 to T-2069; keep each other finding in the table below, as a line of "Known gaps" of the release.

## Decision

-

## Prove

`sh scripts/dev/checks.sh` passes with a test of the class of each fixed finding; the reproducer of each fixed finding, run again on the new release binary as uid 1000, gives the docker result; each other finding is a line in "Known gaps" of the release.

## Done

**Partial (2026-11-23; measured again 2026-12-03 and 2026-12-04).** No P0 or P1 finding is open. The state of each finding:

**Amended (2026-12-09), #751 ask 3.** `2c45aaa7` takes `Plan::caps` of podcrates `v0.90.0`: `--cap-add`, `--cap-drop` and `--privileged` give the capability sets of docker (`podvm_enter::caps::of_flags`: `--privileged` gives all; `--cap-add ALL` minus each drop; `--cap-drop ALL` only the adds; else the default of docker minus the drops plus the adds; a name with or without `CAP_`, in any case; an unknown name exits 125 with "unknown capability: \"CAP_FOO\""). The foreground run, the launcher of `run -d`, `create` and `start`, and `exec` carry the set; with no `CAP_SETPCAP` the plan keeps the sets of the caller where no flag is given, and adds `no_new_privs` where one is. The runsc tier writes `process.capabilities`; the machine, pvm, incus and unkernel tiers and `--podvm-init=image` refuse the three flags by name. On the cloud host with `alpine:3.20`: the default gives `00000000a80425fb` (the set of docker); `--cap-drop ALL` gives CapPrm, CapEff and CapBnd 0, as root and as uid 1000 in a user namespace; `--cap-add NET_ADMIN` gives `00000000a80435fb`; with `--cap-drop ALL --cap-add CHOWN`, `chown` works and `mknod` fails with EPERM; `-u 1000` gives CapEff 0 and the bounding set of docker. The table test `the_flags_give_docker_s_capability_set` (22 cases) and `each_plan_of_a_payload_carries_the_capability_set` pass. A plain run now gets the default set of docker in place of each capability of its namespace.

| Finding | Sev | Triage | Entry | State |
| --- | --- | --- | --- | --- |
| OR-B38-01, `exec -it CTR sh` takes no input after the first chunk | P1 | fix | [T-2071](cli.md) | done |
| OR-B38-02, a foreground `run` reports the owner of the store for a name collision or a corrupt `containers.json` | P2 | fix | [T-2073](cli.md) | done |
| OR-B38-03, each `exec` rewrites `/etc/hosts` and drops `--add-host`; `run -d --hostname hx` maps 127.0.0.1 to the name of the container | P2 | fix | [T-2075](cli.md) | done |
| OR-B38-04, `run -d --rm` keeps the container after its end | P2 | fix | [T-2074](cli.md) | done |
| OR-B38-05, a killed `pull` or `load` leaves a `.partial` in `store/staging` that no verb removes or counts | P2 | T-2069 | [T-2069](image.md) | done: the next command after 10 s removes it (T-2069) |
| OR-B38-06, `-v DIR:/etc` and `-v DIR:/dev` write podvm's fixups into DIR | P1 (lead) | fix | [T-2072](cli.md) | done |
| OR-B38-07, `cp -r` onto an existing copy of a tree with symbolic links fails half way ("is a symlink; writing through one is refused") | P2 | fix | [T-2070](cli.md) | done: a copy of a tree onto an earlier copy replaces a link of the destination by the link or the file of the source, and writes through none; a link on the way, or for a directory of the source, still refuses by name. Proof: the unit test `a_copy_of_a_tree_replaces_a_link_of_the_destination`, and `cp -r` twice as uid 1000 |
| OR-B38-08, `login` prints "Login Succeeded" for a registry that it did not contact | P2 | known gap | - | done (2026-12-03): `login` sends the login to `GET /v2/` of the registry before it stores it (`podvm_image::registry::check_login`, `Client::ping` of podcrates `v0.88.0`, COORD-266 ask 1). A login that the registry refuses, and a registry that does not answer, store nothing and exit 1 with one line, as docker's; a registry that asks for no login stores it with a line on stderr. The login goes to the registry and to the token realm that its challenge names, as docker sends it. Proof: the table tests `login_stores_only_a_login_that_the_registry_took` and `login_checks_the_endpoint_of_its_server`; measured 2026-12-03 with the debug binary of the commit, as root: `login -u nobody --password-stdin no.such.host.invalid` gives "the login was not checked, and podvm stored nothing: ... upstream dial failed", exit 1, and no `config.json`; a wrong password for Docker Hub gives "https://index.docker.io/v1/ refused the login, and podvm stored nothing: GET https://auth.docker.io/token: HTTP 401: incorrect username or password", exit 1 |
| OR-B38-09, `run -h hx IMAGE CMD` prints the usage (docker's `-h` is `--hostname`) | P3 | fix (call C34 of the lead, 2026-12-04) | [T-2070](cli.md) | done (2026-12-04, `832caac1`): `run` and `create` take `-h VALUE` as `--hostname`, as docker: alone, in a cluster (`-qh hx`) and as `-h=hx`; `--help` prints the usage, and `-h` with no value exits 125 with "-h needs a value". Each other verb keeps `-h` as help. The parity table holds the rule (the rows `-h, --hostname` and `--help` of `run`, `parity::help_spellings`), and the help text, the GLOBAL text of the manual and the model of `pod-manual` read it. Measured as uid 1000 with `mirror.gcr.io/library/alpine:3.20`: `run --rm -h hx IMAGE hostname` prints `hx` (before: the usage, exit 0); `create -h hy` and `start` give `hy` in `logs`; `run -h` exits 125; `exec -h` and `ps -h` print the usage. Proof: the table test `short_h_is_hostname_for_run_and_create_and_help_elsewhere` (the parser, the help, the manual and the model against one table of docker's verbs), and `help_every_verb.rs`, which takes the spellings of the help from the row of `--help` of each verb |
| OR-B38-10, `probe` says mount only, no user or PID isolation and no `/proc`, where `run` enters user+pid+uts+mount with `/proc` | P2 | fix | [T-2070](cli.md) | done (2026-11-27): the banner of `probe` read no facts of an entry (`Opened::NONE`), so it named the rung only. It now gives the parts of a foreground `run` of its caller (`isolation::of_entry` with the facts of the user namespace that `probe` took, as `run` does, T-1713), of an image with a `/proc`, and a line that says so. As uid 1000 on the host of the checkout, `probe` and `run --verbose` give the same `namespaces: user+pid+uts+mount`, `pids: private` and "does NOT provide: network isolation". Proof: the table test `each_statement_of_an_entry_reads_its_facts` checks the banner of `probe` for each shape |
| OR-B38-11, `--env-file`: a line with no `=` refuses the run (docker passes the host value); a UTF-8 BOM on line 1 stays | P3 | fix | [T-2070](cli.md) | done: a line with a name and no `=` takes the value of the name from the environment of the caller, and gives nothing where the caller has none, as docker and `-e NAME` do; a UTF-8 byte order mark on line 1 is not part of the first name; white space in a bare name is refused with its line number. Proof: the unit test `an_env_file_is_read_as_docker_reads_it`, and `run --env-file` as uid 1000 |
| OR-B38-12, `run -d IMAGE /nonexistent` exits 125, a foreground run 127 (docker: 127) | P3 | fix | [T-2070](cli.md) | done: `run -d IMAGE /nonexistent` ends with 127, and with 126 for a command that is not invocable, as the foreground run and docker do; the line is the same as the foreground line. Since 2026-12-03 the code crosses the ready pipe of `pod-supervise` as a value (`launcher::EntryFailure`, podcrates `v0.88.0`, COORD-266 ask 3), and the mark of podvm in the text is gone. Proof: the unit test `a_failed_spawn_keeps_the_exit_code_of_a_foreground_run`, and `run -d` as uid 1000 |
| OR-B38-13, `run` with no `-i` passes stdin; `run -it` with a stdin that is no terminal is accepted with no line (docker refuses) | P3 | fix (call C35 of the lead, 2026-12-04) | [T-2070](cli.md) | done (2026-12-04, `832caac1`): `run -it` and `exec -it` (`-i` with `-t`, in each spelling) refuse a stdin that is no terminal with "podvm VERB: the input device is not a TTY: ..." and exit 1, as docker, after the parse and before the route of the init, the tier, any pull or any start (`names::stdin::need_terminal`). `-t` with no `-i` and `-i` with no `-t` run as before. Measured as uid 1000 with `mirror.gcr.io/library/alpine:3.20`: `echo x \| run --rm -it IMAGE sh -c 'cat; exit 3'` exits 1 with the line (before: 3); `echo x \| run --rm -t IMAGE sh -c 'exit 3'` exits 3; `echo x \| run --rm -it nosuch.invalid/x:1 true` exits 1 and fetches nothing. Proof: the unit table `only_i_with_t_and_no_terminal_refuses`; the table test `i_with_t_refuses_a_stdin_that_is_no_terminal` (`tests/it_pipe_stdin.rs`: `run` and `exec` with `-it`, `-i -t`, `--interactive --tty`, `-i` and `-t` on a pipe, and `-it` on a pty, as root and as uid 1000); the row `-i -t` of `stdin_reaches_the_payload_only_with_i` (a file on stdin: exit 1, nothing read). Experiment 443 (rows `life.tty-eof`, `life.it-no-tty`) and 465 (clause 11: `script -qec` gives `-it` a pty; a pipe is refused) follow. podrunner passes `exec -i -t` only for the shell of a paused job, which needs a terminal (`run_local/pause.rs` of PodUtils/podrunner at `cd97e9f`). Before (2026-12-03): a fault of the class fixed: `echo x \| run --rm -it IMAGE sh -c 'cat; echo done'` printed `done`, then podvm ended with 129 and the record of `run --rm` stayed `Dead` (3 of 3, as uid 1000, also with `setsid`). podvm leads the session of the pty, the relay of the input closed its master at the end of the pipe, and the reader of the output closed the last master after the payload: the hangup sent SIGHUP to podvm before its record. The relay of the input now keeps its master until podvm exits, as while a terminal gives keys (`run/pty.rs`). After: exit 3 for `cat; exit 3`, no record, as uid 1000 and as root, for `run --rm -it` and `exec -it`. The test `run_it_and_exec_it_give_the_code_of_the_payload_after_a_pipe_on_stdin` (`tests/it_pipe_stdin.rs`). Then remaining (closed by C35 above): `-it` on a stdin that is no terminal is accepted, where docker refuses with "the input device is not a TTY" (measured again 2026-12-04 on `969fcc22` as uid 1000: `echo x | run --rm -it IMAGE sh -c 'cat; exit 3'` runs and exits 3); experiment 465 clause 11 uses `-it` with a pipe on purpose, so the refusal needs a call of the lead. **Amended (2026-12-03, QA-B42-07 of [T-2180](cli.md), commit `555db9a1`).** Stdin reaches the payload only with `-i`, as docker's: with no `-i`, foreground `run` on each tier and `exec` give descriptor 0 of podvm `/dev/null` after the parse and before the tier dispatch (`names::stdin::detach`; a pipe with no writer where `/dev/null` does not open; `--podvm-sealed` and `run -d` keep their own rules). With `-t` and a terminal on stdin, descriptor 0 stays for the window size, and each relay of a pty takes no input with no `-i`: the relay of the rootfs rungs did so before (#545); the pump of the machine tier (`machine/guest/tty.rs`) and the relay of `exec -t` into an init of the image (`initns/pty.rs`) now do. Migration: a caller that pipes data into `run` or `exec` adds `-i`. Proof: the table test `stdin_reaches_the_payload_only_with_i` (`tests/stdin_without_i.rs`) runs (verb, `-i`, `-t`) on each tier that the host enters, with stdin a file that the test shares with podvm: the data reaches the payload and the file is read to its end only with `-i`. It passes as root (the namespace rung of root, `PODVM_USERNS=0`, the syscall tier) and as uid 1000 (podvm's user namespace, the userland rung of a host with no user namespace, the syscall tier); it fails with the binary of `44f55065` on each row with no `-i` and no `-t`. The machine tier (no `/dev/kvm` on the host of the checkout), incus, runsc and unkernel were not measured: they read stdin through `read_stdin` after the detach, so they get none |
| OR-B38-14, `cp` prints paths of the store; `cp FILE CTR:/missing/dir/file` makes the parents (docker: an error) | P3 | fix | [T-2070](cli.md) | done: the parent of the destination was refused already (OR-B39-14, T-2079); the lines of `cp` now name the path of the container (`/tmp/tree`), never a path of the store. Proof: the unit test `a_line_of_cp_names_the_path_of_the_container`, and `cp` as uid 1000 |
| OR-B38-15, gaps of docker's `--format`, `--filter` and flags, each refused with a true line | P3 | documented | - | open (2026-12-03; 2026-12-04 on `969fcc22`: `ps --format '{{printf "%s" .ID}}'` exits 1 with the line that names the parts that `--format` reads): the `--format` part is smaller: `if`, `with`, `else`, `true` and `false` hold through `pod-gotmpl` (T-2087, COORD-272, #703); a variable, `printf`, `eq`, `and`, `not` and each other function of Go stay refused by name with one line and exit 1. The gaps of `--filter` and of the flags (QA-B42-14 of T-2180) do not change |
| OR-B38-16, `--tmpfs P:mode=1777` drops the mode with no line | P3 | fix | [T-2070](cli.md) | done: `--tmpfs P:mode=M` gives M to the directory of the run; a mode that is not octal up to 7777 is refused by name (125); since 2026-12-03 a mount with a limit gives M to its root (`TmpfsMount::mode` of podcrates `v0.87.0`, COORD-266 ask 2), and the record keeps it (`GUEST:size=N:mode=M`); the cap of `/tmp` on the syscall tier refuses each mode but 1777 by name. Proof: the unit tests `a_tmpfs_mode_is_given_or_refused_never_dropped` and `the_record_reads_back_each_tmpfs_or_names_the_bad_part`, and `run --tmpfs` as uid 1000; measured 2026-12-03 as uid 1000 (`setpriv`) and as root: `run --rm --tmpfs /w:size=1m,mode=755` gives `stat -c %a /w` 755, `mode=0700` 700, `mode=750,size=4096` 750, no mode 1777, each exit 0; `run -d --tmpfs /w:size=1m,mode=710` gives 710, and `inspect` gives `{"/w":"size=1m,mode=710"}` for `.HostConfig.Tmpfs` |
| OR-B38-17, `run -it sh` and `exec -it CTR sh`: "can't access tty; job control turned off" (the pty is no controlling terminal) | P3 | fix | [T-2070](cli.md) | done (2026-12-03, [T-2171](cli.md)): the payload leads a session of its own with the pty as its controlling terminal on each rung, as in docker (`Fds::ctty` of pod-enter, podcrates `v0.88.0`, COORD-188); podvm no longer makes a session for the pty or forks first in `main`. The table test `the_pty_of_run_it_and_exec_it_is_the_controlling_terminal` (`tests/tty_ctty.rs`) checks on each row that the shell leads its session, has the pty, is the foreground group, keeps job control, that Ctrl-C ends the foreground job and the shell goes on, and that Ctrl-Z stops it: it passes as root (the namespace rung of root, the gap before) and as uid 1000 (both rows). Before (2026-11-27 to 2026-12-03) podvm led the session, and on the namespace rung of root the payload got no terminal. With `-t` and no `-i` the pty is still the terminal of no process: [T-2205](cli.md) |
| OR-B38-18, texts: 14 spaces in the note of an exec into a created container; `/proc/mounts` of `--read-only`; `--cap-drop ALL`; `pull http://x/y` names registry-1.docker.io; `system df --verbose`; `podvm help run`; `system df` after a refused extraction; the text of a refused hard link; `ps -a` on a store with no write; `rmi -f`; `pull -a` and schema 1; `HOSTNAME` and `hostname` with no `--hostname` | P3 | known gap | [T-2070](cli.md) | partial (2026-12-03), as uid 1000 on `11bbdbaa`: done: `podvm help run` printed the usage of podvm, and now gives the usage of `run`, as docker's `help VERB` (`names::help_verb`, the table test `help_of_a_verb_is_the_help_flag_of_the_verb`); `system df --verbose` refused with the usage of `system info`, and now with that of `system df`; the 14 spaces and `system df` after a refused extraction (OR-B41-17 and OR-B41-14 of T-2100); `rmi -f` by design (OR-B41-17); `ps -a` on a store with no write (2026-12-03, podcrates `v0.88.0`, COORD-275 of T-2200): `reconcile` of `pod-supervise` reads the table with no lock where the lock does not open for a write; as uid 1000 on a store of mode 555 with a created and an ended container, `ps -a` and `ps -a -q` gave both rows with exit 0, and the build of podcrates `v0.87.0` gave exit 125 ("opening the lock ...: EACCES"). Measured again 2026-12-04 as uid 1000 on `969fcc22` (podcrates `v0.88.0`): `pull http://x/y` still names registry-1.docker.io: `pod_oci::Reference::parse` reads `x/y` after the scheme by the rule of a bare name, so `x` is a path on the hub; an ask to podcrates (the lead writes the COORD issue: the component after a scheme is the host). `pull -a` and schema 1: a schema 1 tag gives a false "digest mismatch" (`pull docker.io/library/busybox:ubuntu-14.04` and `debian:6.0.10`: the registry answers `application/vnd.docker.distribution.manifest.v1+prettyjws`, and the client of `pod-oci` checks the digest of the signed bytes before the parse that names schema 1), so `pull -a` stops at such a tag with that line; an ask to podcrates (the same COORD issue). `--cap-drop ALL`: `CapPrm`, `CapEff` and `CapBnd` are `000001ffffffffff` in the user namespace, as the help and the parity row say (`no_new_privs` only, "does not change the capability sets"); a drop needs a field of `pod_enter::Plan`, an ask to podcrates (the same COORD issue). By design, each with its line: `$HOSTNAME` and `hostname` with no `--hostname` give the name of the host, a known difference that the parity row of `--hostname` names (T-2061); `/proc/mounts` of `--read-only` names the device of the host for `/`, as the kernel prints the source of the bind of the root (the class of `upperdir=` of OR-B42-08, T-2108). Not reproduced: the text of a refused hard link (the report of the pass gives no command; `cp -r` of a tree with a hard link, `cp -` of a tar with one and `cp NAME:PATH -` keep the link, and `ln` in the payload gives the error of the kernel) Done (2026-12-04, podcrates `v0.89.0`, [T-2236](deps.md), COORD-304 asks 1 and 2): with the release build of the take, `pull http://x/y` names `x` ("x is not configured as an insecure registry", exit 1), `pull http://x` and `pull http:///y` are refused by name (exit 1), and `pull docker.io/library/busybox:ubuntu-14.04` gives "this is a schema 1 manifest, which the client does not read" (exit 125), not a digest mismatch. `--cap-drop ALL` (ask 3) still waits for podcrates. |

Remaining (2026-12-04, after `832caac1`), each P3: OR-B38-15 (documented gaps, each refused by name) and one item of OR-B38-18 that waits for podcrates (`--cap-drop ALL`, COORD-304 ask 3; `pull http://x/y` and schema 1 are done by the take of `v0.89.0`, T-2236). OR-B38-09 and OR-B38-13 are done by calls C34 and C35. T-2070 does not have only podcrates items left: OR-B38-15 keeps the gaps of `--filter` and of the flags of podvm (QA-B42-14 of T-2180), beside the functions of `--format` that `pod-gotmpl` of podcrates holds.

Proof of the fixes (2026-11-23, on `160c5567`): `sh scripts/dev/checks.sh` passes; `cargo check --target aarch64-unknown-linux-musl --workspace` passes; `cargo test --workspace --no-fail-fast` gives 1136 passed, 0 failed, 1 ignored. The release binary is 9 050 328 bytes (the ceiling is 9 500 000). The reproducers of the pass, as uid 1000 through `setpriv` with a store root of root with mode 777 under `/var/tmp`, on the binary of the pass and on the new one: OR-B38-01, `exec -it ex1 sh` through a pty: no input after the prompt, now `echo one` to `exit 0` run and exit 0, and `sh -c 'set -m; cat'` gives each line; OR-B38-02, the second `run --name dup`: the line of the owner, now "the name \"dup\" is already used", and a cut `containers.json` gives "does not parse ... move it aside"; OR-B38-03: the `/etc/hosts` after an `exec` had no `1.1.1.1 a` and no `127.0.0.1 hx`, now both; OR-B38-04: `ps -a` listed the container of `run --rm -d` after its end, now not; OR-B38-06: `-v DIR:/etc` left six entries of podvm in DIR and `-v DIR:/dev` ten, now DIR holds its own file alone. Left: the findings of the table that are open.

# T-2071: `exec -it CTR sh`: a job-control shell takes the caller's terminal, and the relay gets no more input

**Source:** the seventh outside pass (T-2070), OR-B38-01 (P1)
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

As uid 1000, `exec -it CTR sh` into a `run -d` container shows the prompt and then takes no input: `echo one` is not echoed and does not run. `exec -it CTR sh -i` is the same; `exec -it CTR sh -c 'set -m; cat'` gives the first line and no second; `exec -it CTR sh +m`, `exec -it CTR cat` and `run -it IMAGE sh` work.

## Premise

-

## Approach

Find what stops the relay of the pty when a job-control shell starts, and give the payload no way to the caller's terminal.

## Decision

-

## Prove

A test that types three lines into a job-control shell (`sh`, `sh -i`, `sh -c 'set -m; cat'`) through the pty of `exec -it` and `run -it`, from a terminal of its own, and gets each answer in order, as root and as uid 1000; the reproducer of the pass on the new release binary.

## Done

**Done (2026-11-23).** The cause: the payload of `exec` was a member of podvm's session, whose controlling terminal is the caller's terminal, and a `run -d` of a user namespace binds the host's `/dev/tty` in its tree (the device binds of T-1909). A job-control shell opened `/dev/tty`, which is the controlling terminal of its session, so the caller's terminal, and made its own process group the foreground group of that terminal (measured on the binary of the pass: the shell's `tpgid` is its own pgrp, its session is podvm's, its descriptor 10 is `/dev/tty`). podvm's relay thread, then in a background group, got no more input from the caller's terminal. The fault is not a regression of T-2052: the release binary of `v0.2.0-beta.37` has it too (measured). The fix (`crates/podvm/src/run/pty.rs`, `leave_the_session`): where podvm relays stdin to the pty (`-i` with `-t`), the process that spawns the payload leaves the caller's session (`setsid`) before the spawn, so the payload has no controlling terminal: `/dev/tty` gives `ENXIO` and the shell turns job control off, as on each other rung ("can't access tty; job control turned off", OR-B38-17). The caller's terminal is raw then and sends no signal, so the move changes no signal; with `-t` and no `-i` the session stays, as the interrupt key of the cooked terminal must reach podvm's group (OR-03). `setsid` fails where podvm leads its process group (a foreground run of root from a shell); no rung of such a run binds `/dev/tty`. The integration test `a_job_control_shell_on_the_pty_of_exec_it_and_run_it_gets_each_line` (`crates/podvm/tests/tty_job_control.rs`, an image of the host's `dash`, `cat` and `sleep`) is the caller's terminal: it opens a pty, makes it the controlling terminal of podvm's session, and types three lines into `exec -it CTR sh -i`, `exec -it CTR sh`, `exec -it CTR sh -c 'set -m; cat'`, `run --rm -it IMAGE sh -i` and `run --rm -it IMAGE sh -c 'set -m; cat'`; each answer must come in order, and the exit code of the end. It passes as root and as uid 1000; as uid 1000 with the `setsid` taken out it fails on each `exec` case after the first line. As uid 1000 with `alpine:3.20`, `exec -it ex1 sh` through a pty: the binary of the pass and of `v0.2.0-beta.37` show the prompt and take no input; the new binary runs `echo one`, `echo two`, `echo three` and `exit 0`, and a Ctrl-C ends `sleep 30` and the shell goes on.

# T-2072: `-v DIR:/etc` and `-v DIR:/dev` write podvm's fixups into DIR

**Source:** the seventh outside pass (T-2070), OR-B38-06 (P2; P1 by the lead)
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

As uid 1000, `run --rm -v $PWD/vol:/etc alpine true` leaves `group`, `hosts`, `mtab`, `passwd`, `resolv.conf` and `ssl/certs/ca-certificates.crt` in `vol`, made by podvm (216 KiB). `-v DIR:/dev` leaves `null`, `zero`, `random` and `urandom` as regular files (1 MiB each for three), the links `stdin`, `stdout`, `stderr` and `fd`, and `pts/` and `shm/`. Docker writes no such file into a bound host directory.

## Premise

-

## Approach

podvm never writes a file of its own through a volume into a host directory. Find each rung where a fixup goes through a volume, and keep the fixups in the tree there.

## Decision

The payload sees the directory of the volume as the caller left it: a volume over `/etc` hides podvm's `hosts`, `hostname` and `resolv.conf`, and a volume over `/dev` hides the device nodes. Docker binds its own `hosts`, `hostname` and `resolv.conf` over a volume of `/etc`; podvm has no mount on each rung (the userland families, the syscall tier), so it writes none of them and names the difference. podvm does not refuse `-v DIR:/dev`: docker takes it. `--verbose` names each fixup that a volume covers in one line.

## Prove

A table-driven test over the fixup targets and a volume over `/etc`, `/etc/ssl`, `/etc/ssl/certs`, `/dev` and `/dev/pts`: the host directory gets no file that podvm wrote, as root and as uid 1000; the reproducer of the pass on the new release binary.

## Done

**Done (2026-11-23).** The cause: on the namespace rung of a foreground run in podvm's own user namespace (a caller with no root), `run::acquire::hostname_env` bound the volumes into the tree (`userns::bind_volumes`) before `complete::prepare` and before `/etc/hostname`, so each write of the completion went through the bind into the host directory. A detached run (pod-enter binds at the launch), an `exec` (measured: no file), the userland families (a path table, no bind) and the rungs of root (pod-enter binds at the entry) wrote into the tree. The fix: the bind is `run::binds::bind`, called after the completion (`crates/podvm/src/run/prepare.rs`); the volumes at or under `/tmp` stay pod-enter's (OQ-01). A working directory in a volume is the volume's, as before (`make_workdir`). `run::binds::covered` gives one line of the banner for each volume that covers a fixup ("podvm: -v DIR:/etc covers etc/resolv.conf, etc/hosts ... of the tree: the payload sees the directory of the volume there, and podvm writes no file into it"); the unit test `a_volume_names_each_fixup_that_it_covers` holds the rule for each target and volume. The integration test `a_volume_over_a_fixup_target_gets_no_file_of_podvm` (`crates/podvm/tests/volume_fixups.rs`) seeds a directory with one file for each case (`/etc`, `/etc` with `--hostname` and `--add-host`, `/etc/ssl`, `/etc/ssl/certs`, `/dev`, `/dev/pts`) and checks that it holds that file alone after the run. It passes as root and as uid 1000; as uid 1000 with the bind before the completion it fails on five of the six cases. As uid 1000 with `alpine:3.20`: on the binary of the pass, `-v DIR:/etc` left six files and `-v DIR:/dev` eleven entries in DIR; on the new binary DIR holds its own file alone, and the payload runs (exit 0 for `/dev` and `/etc/ssl`; with `/etc`, `cat /etc/hostname` finds no file).

# T-2073: A foreground `run` reports the owner of the store for each failure of its record

**Source:** the seventh outside pass (T-2070), OR-B38-02 (P2)
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

As uid 1000 with a store root that root owns with mode 777, `run --name dup IMAGE true` twice gives "the run could not be recorded: STORE is owned by uid 65534, and this process runs as uid 0; use a store of your own ($PODVM_STORE)" and 125. `run --rm --name dup` while `dup` runs, and a foreground run with an empty or cut `containers.json`, give the same line. `ps -a`, `run -d` and `create` give the true lines. The refusal of a `containers.json` that does not parse has no remedy, where the one of `store.json` says "move it aside".

## Premise

-

## Approach

Each failure gives one true line (`AGENTS.md`, 2b): the line of the owner only where the owner is the cause.

## Decision

-

## Prove

`cargo test -p podvm --test record_failure`: a table test over the causes (a name in use, a table that is empty, cut or not JSON) with a store root of another uid and mode 777: each gives its cause, with 125, and never the line of the owner; the reproducer of the pass on the new release binary.

## Done

**Done (2026-11-23).** The cause: `run::foreground::record::owner_refusal` (T-1851) gave its line for each failure of `podvm_supervise::create` where `containers.json` or the store root belonged to another uid, and did not look at the failure. Under a store root of root with mode 777, the user namespace of a foreground run shows root as uid 65534 and podvm as uid 0, so each failure named the owner. The fix: the line of the owner comes only where that file denies this process the access that the record needs (`access(2)`: read of `containers.json`, write and search of the root, as the table is replaced by a rename there); else the caller prints the failure of the record. `podvm_supervise::Error` from a failure of `pod-supervise` adds the remedy to the refusal of a table that does not parse: "; move it aside to start an empty table (podvm then knows no container of it)" (`TABLE_REMEDY`). The unit test `the_owner_is_the_cause_only_where_it_denies_the_access` holds the rule for each uid and each refused access; `a_table_that_does_not_parse_names_the_remedy` (`podvm-supervise`) holds the remedy for an empty, a cut, a non-JSON table and one with no version; the integration test `a_failed_record_of_a_foreground_run_names_its_cause` (`crates/podvm/tests/record_failure.rs`) gives the store root to uid 65534 with mode 777 as root and checks the line of a name in use and of three bad tables (125, one line, no owner). As root with a store root of uid 65534 and mode 777, the binary of the pass gives the line of the owner for a name in use, and the new binary "--name \"dupy\": the run could not be recorded: the name \"dupy\" is already used by a container".

# T-2074: `run -d --rm` keeps the container after its end

**Source:** the seventh outside pass (T-2070), OR-B38-04 (P2)
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

`id=$(podvm run --rm -d IMAGE sh -c 'sleep 2; echo bye'); sleep 4; podvm ps -a` lists the container `Exited (0)`; `logs` works; the run exits 0 with no line. Docker removes the container at its end.

## Premise

`pod-supervise` removes the record and the directory of a container after the end of its run where the record has `rm` (`pod_supervise::auto_remove`, PodUtils/podvm#568); podvm did not set it.

## Approach

Set `rm` of the record for `--rm` of `run -d` and `create`, and put the tree of the container aside after the removal.

## Decision

-

## Prove

`cargo test -p podvm --test detached_rm`: `run -d --rm` (with and without `wait`) and `create --rm` with `start` leave no record and no tree of the container after the end, as root and as uid 1000; the reproducer of the pass on the new release binary.

## Done

**Done (2026-11-23).** The cause: `run -d` (`crates/podvm/src/run/foreground.rs`) and `create` (`crates/podvm/src/lifecycle.rs`) parsed `--rm` and did not give it to the record. The fix: both call `lifecycle::rm_at_end`, which sets `rm` of the record (`podvm_supervise::auto_remove`, over `pod_supervise::auto_remove`) before the start. The launcher of `pod-supervise` removes the record and the directory of the container after it writes the end and answers each waiter (so `wait` gets the code), and podvm's part of the launcher puts the tree of the container aside when it drops what it kept (`launcher::Discard`, last of `Kept`), as `podvm rm` does. The parity row of `--rm` says so. The integration test `rm_of_a_detached_run_removes_the_container_at_its_end` (`crates/podvm/tests/detached_rm.rs`) holds the rule for `run -d --rm`, `run -d --rm` with `wait` (the code 3) and `create --rm` with `start`: `ps -a` does not list the container after its end, and the store holds no more trees than before. It passes as root and as uid 1000. As uid 1000 with `alpine:3.20`: on the binary of the pass the container stays `Exited (0)`; on the new binary `ps -a` does not list it 4 s after, its directory and its tree are gone, `wait` of `run -d --rm --name rmw ... exit 3` prints 3, and `create --rm` with `start` leaves no record.

# T-2075: Each `exec` rewrites `/etc/hosts` and drops the lines of `--add-host` and `--hostname`

**Source:** the seventh outside pass (T-2070), OR-B38-03 (P2)
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

`run -d --name ah --add-host a:1.1.1.1 IMAGE sh -c 'cat /etc/hosts; sleep 3; cat /etc/hosts; ...'` with an `exec ah true` in between: the first `cat` shows `1.1.1.1 a`, the second only the lines of localhost and `127.0.0.1 localhost ah`. `exec ah cat /etc/hosts` never shows it. With `run -d --hostname hx`, `exec` shows 127.0.0.1 mapped to the name of the container and not to `hx`.

## Premise

The completion of `exec` rewrites `/etc/hosts` from its own inputs: the name that the caller typed and the `--add-host` of `exec`.

## Approach

`exec` writes the content of the run: the record keeps the parts of `/etc/hosts` of the run.

## Decision

-

## Prove

`cargo test -p podvm --test exec_hosts`: three `exec` into a `run -d --hostname hx --add-host a.example:192.0.2.1` container each read both lines, as root and as uid 1000; a table test of the parts that `exec` gives the completion; the reproducer of the pass on the new release binary.

## Done

**Done (2026-11-23).** The cause: `exec::enter` gave the completion the name that the caller typed (`ask.container_name = target`) and the `--add-host` of `exec`, and `pod_rootfs` rewrites `/etc/hosts` from them, so the lines of the run went, for each process of the container. The run writes them right: `run -d --hostname hx` has `127.0.0.1 hx`; the pass saw the file after an `exec`. The fix: the record of a run keeps the parts of its `/etc/hosts` (`Hardening::hosts`: the name on the line of 127.0.0.1 and each `NAME:ADDRESS` of `--add-host` and `--hostname`), and `exec::ns::hosts_of` gives them to the completion of `exec`, with the `--add-host` of `exec` after them; a record of an older podvm keeps the old rule. The unit test `exec_writes_the_hosts_of_the_run` holds the rule for a record with and without the parts and an `exec` with and without `--add-host`; the integration test `exec_keeps_the_hosts_of_the_run` (`crates/podvm/tests/exec_hosts.rs`) passes as root and as uid 1000. As uid 1000 with `alpine:3.20`, `run -d --hostname hx --add-host a:1.1.1.1` and an `exec ah2 true`: the payload's second `cat` and `exec ah2 cat /etc/hosts` show `1.1.1.1 a` and `127.0.0.1 hx` (before: neither).

# T-2079: The faults of the eighth outside pass (2026-11-24, the gate of 0.2.0-beta.39)

**Source:** the eighth outside pass (2026-11-24, the gate of 0.2.0-beta.39): an agent with the release binary of `b6a198f3` (`--version` 0.2.0-beta.38) and `podvm man` only; the native surface as uid 1000, the incus tier as root against a private incusd 6.0.0 that the tester started (a pool `dir`; a second incusd with a pool of 40 MiB for the full pool)
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

The pass found 19 findings, OR-B39-01 to OR-B39-19: four P1 (three of the
incus tier, one of the native `cp -r`), twelve P2 and three P3. podrunner
uses the incus tier, so its P1 findings come first. The rule of the gate: no
P0 or P1 finding stays open (`docs/maintenance.md`, "Releases", step 4).

## Premise

Each P1 finding of the incus tier was reproduced on the release binary of
beta.38 against a private incusd 6.0.0 on the cloud host (2026-11-24):
OR-B39-01 (`sh -c 'echo before; exit 127'`: "incus refused the call (400,
error_code 400): Command not found", exit 125, no `before`), OR-B39-02 (six
parallel first runs of `busybox:1.36`: one passed, five "Image with same
fingerprint already exists", exit 125), OR-B39-10 (`ps --podvm-tier incus`
on a socket that takes the connection and never answers: still waiting at
45 s). Each fault is old: the code of beta.38 has it since the entry that
made the path (T-1718, T-1722).

## Approach

Fix the three P1 findings of the incus tier and the P2 findings of the
incus tier that are small and safe in the same change (T-2080, T-2081);
give OR-B39-04 (native `cp -r`) to a second agent after this one; give
OR-B39-13 to T-2078; keep each other finding in the table below, as a line
of "Known gaps" of the release.

## Decision

-

## Prove

`sh scripts/dev/checks.sh` passes with a test of the class of each fixed
finding; the reproducer of each fixed P1 finding on a real incusd gives the
docker result on the new release binary and the fault on beta.38;
experiment 434 with clauses 28 to 30; each other finding is a line in
"Known gaps" of the release.

## Done

**Done (2026-11-27).** Each finding of the table is done; OR-B39-19 with
the items that the record knows, as its findings file is not in the tree.
The asks to podcrates of OR-B39-10 (a bound of each call, #653) and
OR-B39-15 (an `/etc/hosts` that pod-rootfs keeps, COORD-266, #692) stay
with those issues; podcrates answered the second (T-2128, 2026-12-02). The state of each finding (the table of 2026-11-24):

| Finding | Sev | Triage | Entry | State |
| --- | --- | --- | --- | --- |
| OR-B39-01, incus: a command that ends with 126 or 127 gives "incus refused the call (400): Command not found / Command not executable", exit 125, and its output is lost (`run`, `exec`) | P1 | fix | [T-2080](machine.md) | done |
| OR-B39-02, incus: parallel first runs of one image race on the import ("Image with same fingerprint already exists", a 409 of the alias) | P1 | fix | [T-2081](machine.md) | done |
| OR-B39-03, incus: SIGINT, SIGTERM or SIGHUP to a foreground `run --rm` leaves the instance running | P1 | fix | [T-2080](machine.md) | done |
| OR-B39-04, native: `cp -r SRC EXISTING_DIR` merges the contents of SRC into DEST (docker: DEST/basename(SRC)) | P1 | fix, a second agent | - | done: docker's rule of the destination is one function (`lifecycle/cp_rule.rs`), for each direction and an image as the source; `cp_tree.rs` pins it |
| OR-B39-05, incus: `exec` drops stdin and lacks the environment of the run | P2 | fix if cheap | [T-2080](machine.md) | done |
| OR-B39-06, incus: a foreground `run` gives its output at the end, stderr after stdout | P2 | gap | [T-2080](machine.md) | done |
| OR-B39-07, incus: `run -d --rm` keeps the stopped instance; a foreground `--name` is ignored | P2 | fix if cheap | [T-2080](machine.md) | done (a foreground run still keeps no record: the instance goes at its end, as under `--rm`) |
| OR-B39-08, incus: the import expands hard links (busybox: 2.1 MiB stored, 420 MiB for each instance) | P2 | fix | [T-2079](cli.md) | done: the stream of the layers (T-2085) kept the links; the tree of the extraction path (an image that the stream refuses) wrote each name of a file with its data. Now the tree path writes each other name as a hard link entry to the first name, and the space check counts the inode once; a name with other owner, mode or attributes gets a full copy. On incusd 6.0.0, busybox:1.36 with a layer that needs the tree: before, `/bin/sh` has 1 link, `/bin` takes 401,800 KiB, the root of the instance 413,888 KiB and the upload 423,067,648 bytes; after, 405 links, 1,032 KiB, 13,124 KiB and 13,512,192 bytes, as the stream path; the test `each_path_of_the_import_writes_one_inode_for_the_names_of_a_file` |
| OR-B39-09, incus: `run -w /nonexistent` runs in `/` with exit 0 | P2 | fix | [T-2079](cli.md) | done: a foreground `run` (T-2080), `run -d` and `create` make the directory, as docker does; `exec -w` refuses a directory that is not there, or a file, with exit 126, as docker's `exec` (podvm reads the kind of the path by the files API and follows each link); the test `a_path_is_found_after_its_links_and_each_refusal_names_it` |
| OR-B39-10, incus: a daemon that takes the connection and never answers holds podvm with no bound | P2 | fix if cheap | [T-2080](machine.md) | done for the first call of each verb (30 s); a bound of each call is asked of podcrates |
| OR-B39-11, incus: `rm -rf /.podvm` in the payload deletes its log; `logs` gives a raw 404 | P2 | fix | [T-2079](cli.md) | done: `logs` says that the payload removed the log (or `/.podvm`), with exit 1 and the command that gives the exit code; the init makes `/.podvm` again for the exit code, so `wait` and `inspect` give it; the log itself stays lost |
| OR-B39-12, incus: after a failed create, "the instance stays" although the delete answered 404; `incus tier;` | P2 | fix | [T-2080](machine.md) | done |
| OR-B39-13, incus: no check of the pool for an image that incus has; the line of the check names a host path | P2 | T-2078 | [T-2078](machine.md) | done: the import records the need of the tree in the store, and a run of an image that incus has checks the pool with it (T-2078); the path of the pool stays in the line |
| OR-B39-14, native: `cp HOST ctr:/nonexistdir/f` makes the directory | P2 | known (OR-B38-14) | - | done: a missing parent of DEST refuses the copy (exit 1) in each direction, as docker; the same rule as OR-B39-04 |
| OR-B39-15, native: the edits of a payload to `/etc/hosts` are lost at the next `exec` | P2 | fix | [T-2079](cli.md) | done: the completion of an `exec` wrote `/etc/hosts` again; an `exec` of a run that wrote the file, with no `--add-host` of its own, now puts back the bytes that the payload left (the row of the completion says "kept"). An `exec --add-host` writes the file as before. Since T-2128 (2026-12-02) `pod_rootfs::Settings::keep_existing_hosts` (podcrates `v0.87.0`, COORD-266 ask 4) leaves the file alone, so it never holds the generated lines, and `keep.rs` is gone. Proof: the unit test `a_kept_hosts_file_survives_the_completion`, and two `exec` as uid 1000 |
| OR-B39-16, incus: `--platform linux/arm64` on amd64 gives "Command not executable" with no word of the architecture | P2 | with OR-B39-01 | [T-2080](machine.md) | done for a foreground `run`; `run -d` writes the error of the start to the log |
| OR-B39-17, incus: `--podvm-init=image` of an image with no init: a raw error of forkstart, the instance stays RUNNING | P3 | fix | [T-2079](cli.md) | done: before the start, podvm reads `/sbin/init` of the new instance (after its links); where the image has none, one line names it, exit 125, and podvm removes the instance. On this host (cgroup v1) the binary before the fix also removed the instance; a RUNNING instance after a failed start is the case of T-2100 (OR-B41-07) |
| OR-B39-18, `container ls --podvm-tier incus` gives "a bug in podvm (T-0801)" | P3 | fix | [T-2080](machine.md) | done |
| OR-B39-19, many small items (the list of the findings file) | P3 | fix | [T-2079](cli.md) | done (2026-11-27) as far as the record knows the items: the findings file of the eighth pass is not in the tree, and the notes of 0.2.0-beta.39 name its items with those of the seventh pass. Done: `rm -f` of a container that is not there names it on stderr and exits 0, as the CLI of docker (the usage of `rm` says it; a row of `lifecycle_exit_of_a_missing_name_is_dockers_code_with_one_line`; as uid 1000, `rm -f nosuch r1` gave the line and `r1` with exit 0, and `rm nosuch` exit 1). The other items of that line are OR-B38 findings of T-2070: `login` (OR-B38-08, COORD-266 ask 1), `probe` (OR-B38-10, done), `--env-file` (OR-B38-11, done), `run -d IMAGE /nonexistent` (OR-B38-12, done), `--tmpfs P:mode=` (OR-B38-16, done) |

Proof of the fixes (2026-11-24, the tree of the commit of T-2080 and
T-2081): `sh scripts/dev/checks.sh` passes; `cargo check --target
aarch64-unknown-linux-musl --workspace` passes; `cargo test --workspace
--no-fail-fast` gives 1154 passed, 0 failed, 1 ignored (96 test binaries).
The release `podvm` is 9 148 632 bytes (the ceiling is 9 500 000).
Experiment 434 (`PODVM_434_MIRROR=1`): "THE INCUS TIER RUNS", each clause,
with the new clauses 28 (OR-B39-01), 29 (OR-B39-02) and 30 (OR-B39-03).
The reproducers of the pass on a private incusd: T-2080 and T-2081.
PodUtils/podrunner#347 ask 2, which came during this work, is T-2082.

Proof of OR-B39-04 and OR-B39-14 (2026-11-24): the cause was `copy_one`
of `crates/podvm/src/lifecycle/wait_rm_cp.rs`, which gave each directory
source to `copy_tree` with DEST as the top (so the contents of SRC always
merged into DEST) and made each missing parent of a file
(`create_dir_all`). docker's rule of the destination is now one function,
`target` of `crates/podvm/src/lifecycle/cp_rule.rs`, with one table-driven
test of each row; `copy_one` uses it in each direction and for an image as
the source. `crates/podvm/tests/cp_tree.rs` pins the three cases of the
pass, `SRC/.`, an image source and five refusals; it passes as root and as
uid 1000. `sh scripts/dev/checks.sh` passes; `cargo check --target
aarch64-unknown-linux-musl --workspace` passes; `cargo test --workspace
--no-fail-fast` gives 1156 passed, 0 failed, 1 ignored (96 test
binaries). The release `podvm` is 9 148 632 bytes. The reproducers of the
pass as uid 1000 with a new store under `/var/tmp`: beta.38 gives
`/opt/exist/{a,lnk,sub,old}`, `a lnk sub` in `/opt`, `dst/{inner,y}` and a
new `/nonexistdir/f` with exit 0; the new binary gives
`/opt/exist/{dir,old}`, `/opt/dir`, `dst/srcd/{inner,y}`, and "the parent
directory of /nonexistdir/f does not exist" with exit 1.
Left: the findings of the table that are open.

Proof of OR-B39-09, OR-B39-11 and OR-B39-17 (2026-11-26): a private
incusd 6.0.0 as root on the cloud host (cgroup v1, no AppArmor), the image
`mirror.gcr.io/library/alpine:3.20`, the release binary of beta.41 before
and the release binary of the fix after. OR-B39-09: before, `exec -w
/nonexistent` printed `/` with exit 0, and `run -d -w /newdir ... pwd`
logged "podvm guest-hold: pwd: No such file or directory" with exit 127;
after, `exec -w` gives exit 126 with the line for `/nonexistent`, a file
and a dangling link, runs in a link to a directory and in a directory of
a `-v` volume, and refuses a missing directory in the volume; `run -d -w
/newdir` logs `/newdir` with exit 0. OR-B39-11: before, `logs` after `rm
-rf /.podvm` gave the raw 404 of incusd; after, it says that the payload
removed the log, with exit 1, and `wait` and `inspect` give the exit code 3.
OR-B39-17: with `busybox:1.36` (no `/sbin/init`), before, the raw error of
`forkstart` with exit 125; after, "the image has no /sbin/init ...; podvm
removed the instance" with exit 125, and `incus list` has no instance.
The tests are in `crates/podvm/src/incus/waitkill_tests.rs`. A host with
cgroup v2 or AppArmor is not measured here.

# T-2087: The faults of the ninth outside pass (2026-11-24, the gate of 0.2.0-beta.40)

**Source:** the ninth outside pass (2026-11-24, the gate of 0.2.0-beta.40): an agent with the release binary of `bfb3822` (`--version` 0.2.0-beta.39) and `podvm man` only; the native surface as uid 1000, the incus tier as root against a private incusd 6.0.0 that the tester started ([the report](../docs/history/outside-pass-2026-11-24.md))
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

The pass found 28 findings, OR-B40-01 to OR-B40-28: no P0, three P1, 15
P2 and ten P3. The rule of the gate: no P0 or P1 finding stays open
(`docs/maintenance.md`, "Releases", step 4). The changes of the beta held:
systemd of `--podvm-init=image` on the incus tier, the usage of an ended
instance, the import of a large image, the joins and the signals.

## Premise

Each P1 finding was reproduced on a release binary of the tree before its
fix, as uid 1000: OR-B40-01 (`rmi local/alp:v2` with a running container
of the image: exit 125), OR-B40-02 (`inspect` of a created container:
`created join filesystem+user+pid+mount`), OR-B40-03 (`PODVM_MODE=tmpfs`
with a fresh store: "dev/random: the file could not be copied", exit 125).

## Approach

Fix the three P1 findings; keep each other finding in the table below, as
a line of "Known gaps" of the release.

## Decision

-

## Prove

`sh scripts/dev/checks.sh` passes with a test of the class of each fixed
finding; the reproducer of each P1 finding on the new release binary as
uid 1000 gives the docker result; each other finding is a line in "Known
gaps" of the release.

## Done

**Done (2026-12-04; partial since 2026-11-24).** No finding is open: items 20 and 28 of OR-B40-19 to OR-B40-28, the last two, are done (2026-12-04). The state of each finding:

| Finding | Sev | Triage | Entry | State |
| --- | --- | --- | --- | --- |
| OR-B40-01, `rmi` of a second tag of an image that a running container uses is refused with exit 125 | P1 | fix | [T-2087](cli.md) | done: the name goes as docker untags it, where another record keeps the image; the last name is refused with exit 1, the `cli-error` of the exit table |
| OR-B40-02, `inspect` gives `.Exec.Mode join` and pid sharing for a created container, where `exec` is a fresh chroot | P1 | fix | [T-2087](cli.md) | done: `.Exec.Mode` and `.Exec.Shares` say `join` only for a running run (`lifecycle::exec_opened`) |
| OR-B40-03, `PODVM_MODE=tmpfs`, `rundir` and `cache` fail for uid 1000 with a copy error of `dev/random` | P1 | fix | [T-2087](cli.md) | done: the binds of the devices go off the source tree before the copy and are made again on the staged root |
| OR-B40-04, incus: `wait` and `kill` have no path of the tier | P2 | fix | [T-2087](cli.md) | done: `wait --podvm-tier incus` prints the exit code of the command when the instance stops, also for `run -d --rm`; `kill [-s SIG] --podvm-tier incus` signals the command by podvm in the instance (`guest-kill`, the pid file of the init); `tier = incus` routes both; after "no such container" a second line names an instance of podvm in incus of that name (`wait`, `kill`, `rm`, `logs`); the tests `wait_gives_the_exit_code_of_each_end_or_says_why_there_is_none` and `kill_signals_the_command_by_podvm_in_the_instance` |
| OR-B40-05, a foreground run on the namespace rung does not reap orphans until it ends | P2 | fix | [T-2087](cli.md) | done (2026-11-26): pid 2 of podvm's own PID namespace is no child subreaper, so PID 1 (`podvm-init`) reaps each orphan of the payload at once; at the end of the payload and at the bound of `--timeout`, pid 2 kills each other process of the namespace and waits until none is left (`userns::end_tree`, `userns::kill_others`), so no process of the payload stays (T-1708). As uid 1000 with `mirror.gcr.io/library/alpine:3.20`, the payload `for i in 1 2 3 4 5; do (sleep 0.2 &); done; sleep 2` showed five `sleep` in state `Z` under pid 2 with the binary before the fix (`4afcb38`), and none after it; an orphan `sleep` that stays ends with the run, also at `--timeout 2` and at a SIGTERM of podvm. The test `crates/podvm/tests/orphan_reap.rs` counts the zombies in the run and the processes of the payload after it, as root and as uid 1000; with the binary before the fix it fails as uid 1000 with 3 zombies |
| OR-B40-06, `--init` and `top` are refused with a reason that is false on the namespace rung | P2 | fix | [T-2087](cli.md) | done (2026-11-26): `--init` holds where the run has a PID namespace (the namespace rung), whose PID 1 is podvm's init; a rung with no PID namespace refuses it by name with 125 (`initns::stays::check_init`, the table test `init_holds_where_the_run_has_a_pid_namespace`), each guest tier refuses it, and `--init` with `--podvm-init=image` is a flag error. The note of `top` names each rung truly and names `podvm exec NAME ps`. As uid 1000 the binary before the fix (`main`, 0.2.0-beta.41) refused `run --rm --init alpine:3.20 true` with 125 and "no PID namespace"; the fix ran it with `podvm-init` as PID 1 (exit 0), in the foreground and in `run -d`, and refused it on the userland rung (`scripts/dev/nouserns.c`) with 125 and the rung named. The reap of an orphan in a foreground run is OR-B40-05 |
| OR-B40-07, `doctor` and `probe` say the machine tier is refused where `run` fetches its own QEMU | P2 | gap | - | done (2026-12-03): as OR-B41-01 of T-2100 |
| OR-B40-08, `login` checks no password (known: OR-B38-08) | P2 | known | - | done (2026-12-03): as OR-B38-08 of T-2070 |
| OR-B40-09, a payload argument that is not UTF-8 is refused | P2 | gap | [T-2087](cli.md) | done (2026-12-03): a word of the payload (the command, an argument of it, an `-e` value) reaches the payload as its bytes. podcrates `v0.88.0` (COORD-271, #701) gives `pod_enter::Plan::argv`, `Plan::env` and the record of pod-supervise as bytes; podvm keeps a word that is not UTF-8 as carried text (`podvm_enter::envvar::carry`), and `envvar::os` gives it its bytes back at each `Plan`, record and start of podvm by itself (`exec` again in the id range, the supervisor of `--podvm-init=image`). A tier that hands the payload on as JSON text refuses it by name with 125: machine and pvm (the agent of the guest), incus (the REST API), runsc (config.json), unkernel, and a Windows guest. A program name that is not UTF-8 is refused on the entry with no chroot (126) and on a forced rung (125), which resolve it as a UTF-8 path; its arguments pass. A flag, a value or the image name of podvm stays refused by design (one line with its position, 125). As root and as uid 1000 with `mirror.gcr.io/library/alpine:3.20`, `sh -c 'printf %s "$1" | od -An -tx1' sh $'a\xffb'` and `-e K=$'caf\xe9'` printed `61 ff 62` and `63 61 66 e9` on the namespace rung, `PODVM_MODE=rundir`, `--podvm-tier=syscall`, `--init`, `run -d` with `logs`, `exec` into a running and a created container, and `create` with `start` and `logs`; the emulate tier: - (no qemu-user on the host). Proof: the table test `an_argument_that_is_not_utf8_reaches_the_payload_or_is_refused_by_its_position` (`tests/cli_contract.rs`), the unit tests `a_word_goes_from_text_to_bytes_and_back_with_no_loss` (`podvm-enter`) and `a_word_of_the_command_that_is_not_utf8_reaches_the_supervisor_as_bytes` (`initns`) |
| OR-B40-10, a name conflict exits 1 from `create` and 125 from `run` | P2 | fix | [T-2100](cli.md) | done: OR-B41-10 of T-2100; each verb that makes a record exits 1, the cli-error of the published table |
| OR-B40-11, `run --rm` keeps the extracted tree of the image (the store keeps trees by design) | P2 | gap | [T-2087](cli.md) | done (2026-12-03): the text was false, the behaviour is the design. As uid 1000 on `11bbdbaa`, `PODVM_SPARE_TREE=0 run --rm alpine:3.20 true` left no record and no tree under `trees/`, and the extracted rootfs of the image stayed, as docker keeps an image after `run --rm`. The usage of `--rm` said "remove the extracted rootfs when the payload exits"; it now says that `--rm` removes the record and the tree of the container, and that the rootfs of the image stays until `rmi` or `image prune` |
| OR-B40-12, `--env-file` refuses a bare NAME (known: OR-B38) | P2 | fix | [T-2087](cli.md) | done: as OR-B38-11 |
| OR-B40-13, `run -it` and `exec -it`: the pty is not the controlling terminal (known: OR-B38-17) | P2 | fix | [T-2087](cli.md) | done (2026-12-03): as OR-B38-17 of T-2070 ([T-2171](cli.md)): the pty of `-it` is the controlling terminal of the payload, which leads its session, on the namespace rung of root and of a user and on the userland rung (`tests/tty_ctty.rs`). `-t` with no `-i`: [T-2205](cli.md) |
| OR-B40-14, `--network host` is refused, though the payload shares the host network | P2 | fix | [T-2087](cli.md) | done (2026-11-26): `--network` takes `host` or `broker`, one of them (the table test `network_takes_host_or_broker_one_of_them`); `host` holds where the entry opens no network namespace, each rootfs rung and the runsc tier (`--network=host` of runsc); the machine and incus tiers refuse it by name, and a rung that opens a network namespace would refuse it (`initns::stays::check_net`, the table test `network_host_holds_where_no_network_namespace_opens`). As uid 1000 the binary before the fix (`main`, 0.2.0-beta.41) refused `run --rm --network host alpine:3.20 true` with 125; the fix ran it on the namespace rung and the userland rung with the network namespace of the host (`net:[4026531833]` inside and outside), exit 0, and in `run -d` |
| OR-B40-15, `--format '{{json .}}'`, `table` and `index` are refused | P2 | fix | [T-2087](cli.md) | done (2026-11-27): `--format` reads a bounded part of Go's templates (`crates/podvm/src/format/`): fields with dots, `.` (the document of plain `inspect`, or the fields of a row), `json`, `range` ... `end`, `index`, `join`, `upper`, `lower`, `len`, `println`, `|` and `( )`. `ps` and `images` take `table` (a header from the names of the fields, docker's names for `ID` and `CreatedSince`, the columns of docker's tabwriter; `table` alone is the default table) and `json` alone. `if`, `with`, `else`, a variable and each other function are refused by name with one line and exit 1 (a template is a cli-error of the exit table). `inspect` names the field that fails for an image and for a container. Bounds: 64 KiB of template, 16 levels of `range` and `( )`, 16 MiB of output, 1,000,000 steps. No crate of podcrates `v0.86.0` has a Go template engine (`pod-actions-expr` is the language of GitHub Actions). The table tests `each_template_gives_its_text_or_one_true_refusal`, `a_table_has_a_header_and_aligned_columns` and `each_verb_reads_dockers_templates_or_refuses_with_one_line` (`crates/podvm/tests/format_templates.rs`: `ps`, `images`, `inspect` of a container and of an image, `system info`), also as uid 1000. `if`, `with` and `else` done (2026-12-03, COORD-272, #703): podvm takes the crate `pod-gotmpl` of podcrates `v0.88.0` (T-1675, T-1912), and its own parser (`crates/podvm/src/format/` of `parse`, `eval` and `table`) is gone; `crate::format` re-exports the crate, and each verb keeps its fields and its names of columns. `if` ... `else if` ... `else` ... `end`, `with` ... `else` ... `end`, `range` ... `else` ... `end`, `true` and `false` hold, a value is empty as in Go; a variable, `printf`, `eq`, `and`, `not` and each other function stay refused by name with one line and exit 1, and a letter that is not ASCII in an action is refused (podvm's lexer filled the memory on it). The table tests `each_template_over_podvm_fields_gives_its_text_or_one_true_refusal` (`crates/podvm/src/format/tests.rs`) and `each_verb_reads_dockers_templates_or_refuses_with_one_line` (rows of `if`, `with` and `else` through `ps` and `inspect`) pass. The `.Mounts` field of a container is done in T-2108 (OR-B42-08) |
| OR-B40-16, `cp` refuses a container path with `..` or an absolute link that docker resolves in the root | P2 | fix | [T-2087](cli.md) | done (2026-11-26): `lifecycle::cp_root::in_root` resolves the container path in the root of the container with the walk of the payload (`resolve_dir_in` of `pod-enter`), in both directions: a link with an absolute target starts again at that root, and a `..` that stays in it works. A `..` or a relative link above the root, a loop and a link to a path that the container does not have are refused by name; no host path is read or written. The table test `a_container_path_resolves_in_the_root_of_the_container`; as uid 1000 the binary before the fix (`main`, 0.2.0-beta.41) refused `cp f c:/var/run/f`, `cp c:/root/hostroot/etc/hostname out` and `cp c:/etc/../etc/hostname out` (exit 1), and the fix copied each one into the root of the container (exit 0) |
| OR-B40-17, `run -u` does not drop privileges and says nothing (`exec -u` says it) | P2 | fix | [T-2087](cli.md) | done (2026-11-26): `run -u` and `create -u` say one line where the run keeps the caller's access (`run::user_ns::kept_line`, the table test `a_user_that_keeps_the_callers_access_is_named`): on the namespace rung, a user namespace that maps one id; on a rung with no interposer, the caller's uid. The interposer of the userland rung says its own line of T-0711 already, and a foreground run with a subordinate range drops for real (T-1911) and says nothing. As uid 1000, `run --rm -u 1000:1000 alpine:3.20 sh -c 'touch /x'`: the binary before the fix (`main`, 0.2.0-beta.41) said nothing; the fix says the line. The drop itself needs a subordinate range |
| OR-B40-18, incus: a created instance reads `Stopped`, and `inspect --verbose` gives a false reason for the dashes | P2 | fix | [T-2087](cli.md) | done: an instance whose `last_used_at` is the zero time of incusd reads `Created` in `ps`, `inspect` and `kill`; `--verbose` says that it never started; `logs` prints nothing and `wait` refuses with exit 125, as for a created container of the other tiers; the test `an_instance_that_never_started_is_created` |
| OR-B40-19 to OR-B40-28, ten P3 items (the list of the findings file) | P3 | gap | [T-2087](cli.md) | partial (2026-12-03), each item measured as uid 1000 on `11bbdbaa`, then on the fix: 19 done (OR-B41-02 of T-2100); 20 done (2026-12-04): where podvm's stdout and stderr are one destination (a terminal, `2>&1`: one open file description by `kcmp`, or one inode of a terminal, a device, a pipe or a socket), one pipe and one pump carry both streams of a foreground run with a record, so the log keeps the order of the writes, as the log of `run -d` does (`run/foreground/tee.rs`: `one_destination`, `alias_fd`); where they are two destinations (`>o 2>e`), each stream keeps its own pipe, and the order between the two streams is the order of the reads, as with docker's two pipes; the parity row of `logs` says so, and the comment of the tee no longer says that two pumps keep the order. As uid 1000 with `mirror.gcr.io/library/alpine:3.20` and `sh -c 'echo out1; echo err1 >&2; echo out2; echo err2 >&2'`, three runs each: the binary of `main` at `969fcc22` gave `err1 err2 out1 out2`, `out1 out2 err1 err2` and `err1 err2 out1 out2` with both streams on `/dev/null`, `out1 out2 err1 err2` three times on a terminal (`script`), and with `>f 2>&1` the file of the caller itself held `out1 out2 err1 err2`; the fix gave `out1 err1 out2 err2` in each of these runs, in the log and in the file; `>o 2>e` gives each file its own lines, before and after. The table tests `two_descriptors_are_one_destination_only_where_they_write_to_one_place` and `one_destination_keeps_the_order_of_the_writes_in_the_log` (200 writes that alternate, microseconds apart); 21 done (OR-B41-16); 22 done: each message of `podvm_image::error::Error` shows a control character of its text as its escape (`Printable`), so `load` of 1000 random bytes gives one printable line (the table test `each_message_shows_a_control_character_as_its_escape`); 23 done (OR-B42-08 of T-2108); 24 done: `-w` and `--workdir` of `run` and `create` refuse a relative path with 125, as docker, and an empty value is no `-w` (`opts::workdir_arg`, the table test `workdir_takes_an_absolute_path`); 25 done: `-e=A=1` is `-e A=1`, as pflag reads a `=` after each short flag that takes a value (`parity::expand`, the table test `a_short_flag_takes_its_value_after_an_equals_sign` over `CLUSTER_VALUES`); 26 not a fault by the source of docker (not measured with docker): docker sets the terminal raw only with `-i`, and `SetRawTerminalOutput` of moby/term does nothing on Linux, so `-t` with no `-i` gives `\r\r\n` there too; 27 a step of the release: the artefact of a beta names its own version and a clean commit, checked at the release; 28: the names of `verify`, the file as a store root and the spaces of the note of `exec` are done (OR-B41-17 of T-2100), the usage of `exec --podvm-tier` now names incus and each refused tier, and the raw 409 of incus for a name in use is done (2026-12-04, by the code of T-2080 and T-2202): `run`, `run -d` and `create` with `--name` ask incusd for the instance first (`incus::run::name_free`), and a name in use gives "the name ... is in use by an instance of incus" with 125 for `run` and 1 for `create`, as docker's verbs; the 409 of incusd stays only for a race between that read and the create. Proof: the table test `a_name_in_use_on_the_incus_tier_exits_as_the_verb_of_docker` against a stand-in of the API (an instance that is there, one that is not, an incusd that fails the read); no incusd runs on this host, so the line of a real incusd was not measured |

Proof of the P1 fixes (2026-11-24): OR-B40-01: `Store::delete` lets a
name go where another record keeps the same image, and refuses the last
name with `Error::Usage` (exit 1); the test
`an_image_a_container_holds_is_refused_by_rmi_and_skipped_by_prune` has the
second tag, and `rmi_refuses_a_held_image` pins exit 1. OR-B40-02:
`lifecycle::exec_opened`; the table test
`the_exec_fields_say_what_exec_does_in_each_state` (created, running,
exited, another rung). OR-B40-03: `podvm_extract::live::unbind_devices_at`
(the four devices and `dev/ptmx`) before the copy of the rundir, cache and
tmpfs rungs, `userns::bind_devices` on the staged root after it, and the
binds off before the removal of a rundir tree. The reproducers as uid 1000
on the release binary of the fix: `rmi local/alp:v2` gives "Untagged:
local/alp:v2" and exit 0, `rmi` of the last name exit 1; `inspect` gives
`created fresh-chroot filesystem` and `running join
filesystem+user+pid+mount`; `PODVM_MODE=tmpfs`, `rundir` and `cache` (twice)
run with `/dev/urandom` and a character device at `/dev/null`, exit 0, and
no tree of `runs/` stays. The test of OR-B40-01 found a second fault, as old
as the locks: `Store::delete` removed the payload, fill and extraction
lock files of each removed name, and they are keyed by the image, so the
removal of one of two names of an image removed the lock that a container
held, and the image then read as not in use. The files now stay where a
surviving record names the same image. `cargo test --workspace
--no-fail-fast`: 97 test binaries, each passed.

Proof of OR-B40-04 and OR-B40-18 (2026-11-26), on the private incusd of
the proof of T-2079 (cgroup v1, no AppArmor): before, `wait` and `kill`
with `--podvm-tier=incus` gave "unknown option" with exit 125, and a
created instance gave `Stopped -` with the false reason of an older podvm.
After: `run -d ... sh -c 'sleep 2; exit 7'`, then `wait` prints 7 after
2.7 s; `kill` of `sleep 300` prints the name, and `wait` prints 137; `kill
-s SIGTERM` of a shell with a trap of TERM prints the name, `wait` prints
42, and the log holds "got TERM"; `kill` of a stopped instance exits 1;
three `run -d --rm` with exit 5, each followed by `wait`, print 5; `kill`
and `wait` with `tier = incus` in the configuration and no flag work;
`wait i1` with no flag adds the line that `i1` is an instance of podvm in
incus. A created instance gives `Created created -` and "the instance is
Created and never started"; `ps -a` gives `Created`; `logs` prints nothing
with exit 0; `wait` exits 125 with "it is Created". An instance of an
older podvm has no `guest-kill`: `kill` exits 125 with the line of podvm in
the instance.

The follow-up of OR-B40-05 (2026-11-26), from experiment 485: after a verb,
processes of podvm in state `Z` had the init of the host as parent. On the
cloud host that init (`process_api`) reaps an orphan about 2 s after it
ends, so a count 0.5 s after a verb finds it. The cause is older than the
fix of OR-B40-05: the binary of `afc4404` (before the merge of that fix)
and the binary of `74c3b46` gave the same counts. In a foreground run of a
user with no root, and in `system info` and `probe`, which take the same
entry, the outer process exited on the code of pid 2, and pid 1 of the
namespace then exec'd the reaper and ended after its parent. Now the
sweep at the exit of pid 2 waits until each process that it killed has
ended, and pid 1 ends at once where no process of the namespace is left;
the outer process gets no code on its pipe and reaps pid 1. Only a helper
that outlives the verb by design keeps pid 1 as its reaper. The session's
call: podvm waits for each process that it starts, except the processes
that outlive the verb by design (the launcher of `run -d` and `start`, the
fill of the spare tree of T-1781, and pid 1 while that fill runs). The
subreaper or the init of the caller reaps these, as with the shim of
docker; a podvm that waits for them would hold the verb until they end.
Measured as uid 1000 with `mirror.gcr.io/library/alpine:3.20`, three runs
of each verb, the zombies of the binary 0.5 s after the verb. Before
(`74c3b46`), with `PODVM_SPARE_TREE=0`: `run` 3, `run --rm` 3, `system
info` 3, `run -d` 0, `exec` 0, `rm -f` 1. After: 0, 0, 0, 0, 0 and 1 (the
launcher). With the spare tree on, `run` and `run -d` still give one each
(the fill) before and after. Experiment 485 passes its 9 clauses with both
binaries; at its end 2 zombies of podvm before and 1 after (the launcher
of its last `rm -f`). The test `crates/podvm/tests/podvm_zombies.rs` makes
itself the child subreaper, so that it sees each orphan of podvm at once,
and counts the zombies of podvm after `system info`, a foreground run,
`run -d`, `exec` and `rm -f`; with the binary before it fails as uid 1000
(one zombie after `system info` and one after the run), and it passes as
root and as uid 1000 after.


# T-2088: The faults of the external QA of `0.2.0-beta.31` that stay open on `0.2.0-beta.40`

**Source:** the external QA of `0.2.0-beta.31` (2026-11-17), issues 486, 495, 502, 510, 517, 519 and 524 (531 moved to [T-2091](cli.md) and 546 to [T-2092](cli.md) on 2026-11-25), measured again on 2026-11-24 as uid 1000 with the release binary of `0.2.0-beta.40`, or read in the code where it is noted
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

- 486: `lab profiles extra` and `lab scenarios extra` exit 0 and ignore the extra word, as `lab profiles --bogus` does.
- 495: on the userland rung, `cp` out of a container copies a symbolic link that holds the host path of the tree. Under `scripts/dev/nouserns.c`: `ln -s /tmp/f /ln2` in the container, then `readlink` of the copy gives the path of the tree followed by `/tmp/f`. In the container, `readlink` gives `/tmp/f`.
- 502: `remote ssh forward exec PROG` exits 0 whatever the status of PROG. In the code, `run_inner` of `crates/podvm-ssh/src/bin/proxy.rs` returns `Ok` after `pump`, and nothing waits for the child.
- 510: the image form `exec IMAGE CMD` says in its banner and its help that it shares "not the process table, not /proc, not signals". It runs in the process table of the caller, and `kill -0` of the payload of a container gives 0. The container form is fixed (T-2053).
- 517: a sealed bundle with an empty, a missing or a null `argv` runs the command of the image (a shell with no input) and exits 0. No document says so.
- 519: `notebook` and `machine ssh` exit 125 for a missing argument, where the exit table gives 1 for a missing argument. `profile show` with no name prints the usage of `profile list`.
- 524: the `.Digest` that `inspect` prints is no reference for `inspect`, `rmi`, `tag` or `cp` ("no such image"). `.ManifestDigest` and `.PulledAt` are in the JSON, and `--format` refuses them.

## Premise

Each item is measured on 2026-11-24 as uid 1000 with `/var/tmp/podvm-current/podvm` (0.2.0-beta.40), except 502, which is read in the code (the helper `proxy` is not beside the binary there).

## Approach

486: refuse an operand of each list verb of `lab`. 495: take the prefix of the tree off the target of a symbolic link on a copy out. 502: wait for the child and give its code (128 plus the signal). 510: write the banner and the help of the image form from the entered rung. 517: refuse an empty `argv` by name, or say in `docs/limits.md` that it keeps the command of the image. 519: exit 1 for the two verbs, and give `profile show` its own usage. 524: take a bare digest as a reference, and add the two fields to `--format`.

## Decision

-

## Prove

`cargo test --release -p podvm --bin podvm` passes with a test of each item, and the repro of each issue, as uid 1000, gives the refusal or the result of the fix.

## Done

**Done (2026-12-03).** Measured on `11bbdbaa` (0.2.0-beta.41) as uid 1000 through `setpriv`, with a fresh store under `/var/tmp`, then on the release binary of the fix:

| Item | State |
| --- | --- |
| 486 | fixed: `lab profiles` and `lab scenarios` refuse a word after them, an operand with 1 ("takes no operand") and an option with 125 ("unknown option"), each with the usage of the verb (`lab::extra_word`). Before: exit 0 for `extra` and `--bogus`. The table test `a_list_verb_refuses_a_word_after_it` |
| 495 | fixed: under `scripts/dev/nouserns.c`, `cp u1:/ln2 OUT` of a link that `ln -s /tmp/f /ln2` made gave the target `STORE/trees/ID/rootfs/tmp/f` and a line with that path; now `/tmp/f`, and `cp u1:/ -` writes `ln2 -> /tmp/f`. A target under the root of the container goes as the path of the container (`copy_tree::guest_of`, also in the tar stream). The table test `a_link_target_under_the_root_goes_as_the_path_of_the_container` |
| 502 | fixed: `proxy exec PROG` exits with the code of PROG, 128 plus its signal, after the pump; a program that does not end within 10 s after its stdout closed is killed (`Stream::exit_code`, `EXEC_EXIT_BOUND`). The table test `exec_gives_the_code_of_its_program` (0, 3, 255, SIGTERM 143, SIGKILL 137, 5 after its stdin ended) |
| 510 | fixed: the line of a fresh entry (the image form, and a container that `exec` does not join) said "not the process table, not /proc, not signals"; the entry takes the chroot or the userland rung, and `sh -c 'echo $$'` gave a host pid. The line and the usage now say that it opens no namespace and is in the process table of this machine. The test `the_banner_says_what_inspect_reports` checks both texts |
| 517 | documented: an empty, missing or null `argv` of the bundle runs the command of the image, as a run with no command does (`docs/limits.md`, the usage of `--podvm-sealed`) |
| 519 | found fixed: `notebook` with no NB exits 1 (OR-B41-13 of T-2100); `machine ssh` with no `--kernel` exits 125, the flag-error of the published table for a missing required flag; `profile show` with no name names the missing NAME and prints the usage of `profile list` and `profile show`, exit 1 |
| 524 | fixed: `inspect --format` takes `.ManifestDigest` and `.PulledAt`, as the JSON has them. A bare digest stays no reference, as in docker, which reads `sha256:HEX` as an image id; `NAME@DIGEST` works for `inspect` and `tag` (measured). The test `the_fields_of_an_image_have_dockers_types` now checks that each key of the JSON of `inspect` is a name of `--format` |

# T-2091: `podvm-dev build` takes the error of a failed `build-state.py commit` as the commit

**Source:** PodUtils/podvm#531 (the external QA of `0.2.0-beta.31`), read in the code on 2026-11-24
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

`build_commit` of `crates/podvm-gate/src/dev/steps.rs` takes the text of a failed `scripts/build-state.py commit` (the build record is not built) as the commit, so `version --verbose` of a source build shows a build error as `commit:`.

## Premise

The issue is part of the external QA of `0.2.0-beta.31`, kept open on `0.2.0-beta.40` in [T-2088](cli.md).

## Approach

Take the commit only where the script exits 0 and prints a commit; else pass no `PODVM_BUILD_COMMIT`, so that `crates/podvm/build.rs` reads git, and give one line.

## Decision

-

## Prove

`cargo test -p podvm-gate steps::tests` passes, and with `podvm-buildstate` not built, `podvm-dev build` then `podvm version --verbose` gives a commit of git.

## Done

**Done (2026-11-25).** `build_commit` of `crates/podvm-gate/src/dev/steps.rs` takes the
  first line of `scripts/build-state.py commit` only where it exits 0 and
  the line is a hex commit of 7 to 64 digits (with `-dirty` or not) or
  `unknown` (`commit_of`); else the build gets no `PODVM_BUILD_COMMIT`, one
  line says so, and `crates/podvm/build.rs` reads the commit from git. Before,
  the background build also set the variable to an empty string where the
  script failed. Table test `steps::tests::only_a_commit_word_with_exit_0_is_the_commit`
  (14 cases). Repro on 2026-11-25 with `podvm-buildstate` not built (the
  shim exits 2): `podvm-dev build` gives the line, and `podvm version
  --verbose` gives `commit: fe3f2bf19a5061c224b997bceeb5da4524195ade-dirty`.

# T-2092: The documents, the probe field and the refusal of `--pid` say that the namespace rung opens no user, PID or UTS namespace

**Source:** PodUtils/podvm#546 (the external QA of `0.2.0-beta.31`), measured on 2026-11-24 as uid 1000 on `0.2.0-beta.40`
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

`README.md`, `docs/architecture.md`, `SECURITY.md` and `docs/limits.md` say that the namespace rung makes no user, PID or UTS namespace. The probe field `rung_must_never_claim` says it too, and the refusal of `--pid` says that there is no PID, IPC, UTS or user namespace to select. The run opens a user, a PID and a UTS namespace (the banner says so).

## Premise

The issue is part of the external QA of `0.2.0-beta.31`, kept open on `0.2.0-beta.40` in [T-2088](cli.md).

## Approach

Write each text from what an entry opens (`podvm_probe::isolation::of_entry`, T-2053): the rung makes no network namespace in any entry, and the other parts depend on the caller and the verb.

## Decision

-

## Prove

As uid 1000, `podvm probe --json` gives the words of the fix, the refusal of the flag `--pid` gives its words with exit 125, and `run --verbose` names the same namespaces.

## Done

**Done (2026-11-25).** `README.md`, `docs/architecture.md`, `SECURITY.md` and
  `docs/limits.md` say that the user, PID and UTS namespaces of the
  namespace rung depend on the caller and the verb, that the banner names
  them, and that the rung makes no network namespace; `docs/limits.md` also
  gives the PID namespace of `run -d` and `create` (T-1930). The probe field
  `rung_must_never_claim` of the namespace rung is "network isolation; user,
  pid or /proc isolation where the entry does not open it (the banner of the
  run names each part; `podvm man`, ISOLATION)" (`report::never_claim`).
  The refusal of `--pid, --ipc, --uts, --userns` says that a foreground run
  of a caller that is not root opens its own user, PID and UTS namespace,
  and that each run shares the network and IPC namespaces of the host; the
  note of `--domainname` no longer says that the runtime grants no UTS
  namespace. Repro on 2026-11-25 as uid 1000 with the release `podvm`: the
  probe field and the refusal (exit 125) give these words, and `run
  --verbose` gives `namespaces: user+pid+uts+mount` and `pids: private`.

# T-2100: The faults of the tenth outside pass (2026-11-26, the gate of the beta after 0.2.0-beta.40)

**Source:** the tenth outside pass (2026-11-26): an agent with the release binary of `7c2b161` (`--version` 0.2.0-beta.40) and `podvm man` only; the native surface as uid 1000, the incus tier as root against a private incusd 6.0.0, the machine tier under TCG ([the report](../docs/history/outside-pass-2026-11-26.md))
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** partial

## Problem

The pass found 17 findings, OR-B41-01 to OR-B41-17: no P0, no P1, eight
P2 and nine P3. The rule of the gate: no P0 or P1 finding stays open
(`docs/maintenance.md`, "Releases", step 4), so the beta can go out with
each finding as a line of "Known gaps". Four findings are faults of the
ninth pass that stay open (OR-B40-07, OR-B40-08, OR-B40-10, OR-B40-16),
and one is the class of #473 (T-1939). The changes of the candidate held:
`update` on the incus tier, `load` of an archive that names one layer more
than once, and the machine tier under TCG.

## Premise

The lead did not reproduce the findings before the record; each has the
command and the count of the tester. The pass is not blind by a tool: the
tester ran as root on the host of the checkout (the report says what it
saw).

## Approach

Keep each finding in the table below, as a line of "Known gaps" of the
beta. Fix the P2 findings by their class after the beta, each with a test
of the class.

## Decision

-

## Prove

`sh scripts/dev/checks.sh` passes with a test of the class of each fixed
finding; the reproducer of each fixed finding on a release binary as uid
1000 gives the documented result.

## Done

**Partial (2026-11-26; measured again 2026-12-03).** No P0 or P1 finding is open. Remaining: the `.Size` half of OR-B41-09 (a fix of `pod-oci`, not yet asked). The answers of COORD-256 (#675), COORD-258 (#677), COORD-259 (#678) and COORD-266 (#692) are wired (2026-12-03). The item `exec -w` of OR-B41-17 (COORD-259, part 2): `exec` calls `check_workdir_as` with `WorkdirMade::NotMade` (podcrates `v0.87.0`, COORD-259 part 2), so the refusal of a missing working directory no longer says "docker creates it"; proof: the table test `exec_refuses_a_missing_working_directory_with_no_docker_creates_clause` (`crates/podvm/tests/exec_workdir.rs`); measured 2026-12-03 as root: `exec -w /nonexistent IMAGE stat /` gives "the working directory "/nonexistent" for image "asks:1" is not a directory in the image", exit 125, and `run -w /made` still makes the directory (exit 0) The state of each finding (2026-11-26):

| Finding | Sev | Triage | Entry | State |
| --- | --- | --- | --- | --- |
| OR-B41-01, `doctor` refuses the machine tier where podvm fetched its QEMU | P2 | known | [T-2087](cli.md), OR-B40-07 | done (2026-12-03): the machine legs run the QEMU that the machine tier runs: the one on PATH, else the store copy (`Settings::emulator` of podcrates `v0.87.0`, COORD-256; `podvm_probe::STORE_QEMU`, which the binary sets at its start). The text of a leg names the path that it ran. With no QEMU on PATH and no store copy the legs refuse as before; the exit of `doctor` there waits for a ruling of the owner (OR-B42-08 of T-2108). Proof: the table test `the_machine_legs_run_the_qemu_that_the_machine_tier_runs`; measured 2026-12-03 as root with `PATH=/usr/bin:/bin` (no QEMU) and a script as the store copy (`PODVM_TOOLS_DIR`): `doctor` gave the legs `--version` and `-accel help` "ok" and "machine profile: tcg"; with no store copy, both legs "no qemu-system-x86_64 on PATH" as before |
| OR-B41-02, the fetched QEMU and the records of a detached guest go under `$HOME`, not `PODVM_STORE` | P2 | fix | [T-2100](cli.md) | done (2026-11-27): first `podvm_windows::tools::root_of` put the copy of QEMU in `PODVM_STORE/tools/qemu-VERSION` where `PODVM_STORE` is set (`PODVM_TOOLS_DIR` first); as uid 1000 with a home of mode 555 and a private store, `run --rm --podvm-tier=machine` fetched QEMU into the store and printed `hi`, exit 0. Then each file of the machine tier and of a Windows guest went to the store or to the directory of its own variable, one module `podvm_windows::places`: the copy of QEMU `tools/qemu-VERSION` (`PODVM_TOOLS_DIR` first), the records, serial logs and pid files of each machine `windows/machines` (`PODVM_MACHINES_DIR` first), the base caches `windows/base.vhdx` and `windows/freedos-base.img` (`PODVM_WINDOWS_BASE`, `PODVM_DOS_BASE` first) with the catalog beside them; the saved states were in `machine/` of the store already. The store is the one rule of podvm-image, `Store::configured_root`: `PODVM_STORE`, else `XDG_DATA_HOME/podvm`, else `HOME/.local/share/podvm`; no file goes directly under `$HOME`. By design, the sockets of a machine stay in `XDG_RUNTIME_DIR` (else the temporary directory), with a hash of the directory of the machines in the name: a socket under a deep store can pass the 108 bytes of `sun_path`. The table test `each_file_of_the_machine_tier_goes_where_the_variables_say` (it replaces the test of the copy of QEMU); as uid 1000 with a home of mode 555 and a private store, `doctor` and `ps -a` gave no error of the home; experiments 452, 453 and 454 read the new places |
| OR-B41-03, `system abi` exits 125 for a file that cannot be read; the manual says 2 | P2 | fix | [T-2100](cli.md) | done: the usage says 125, the code of the published table for a file that podvm cannot read (#521) |
| OR-B41-04, `cp` refuses a path through an absolute link in the container | P2 | fix | [T-2087](cli.md), OR-B40-16 | done (2026-11-26): OR-B40-16 of T-2087; `cp f c:/var/run/f` of stock alpine lands in `/run/f` of the container, and `cp c:/tmp/abs/x out` reads the file of the container |
| OR-B41-05, `--format json` prints `json` and exits 0 | P2 | fix | [T-2100](cli.md) | done: `format::walk` refuses `json` by name, as `table`; a row of the test of the image fields |
| OR-B41-06, a foreground `run --rm` that SIGPIPE ends keeps a `Created` record | P2 | fix | [T-2100](cli.md) | done: from the start of the record to its end, podvm catches SIGPIPE with a handler that does nothing (`names::stdout::catch_pipe`), so a write of podvm to a closed pipe gives EPIPE; `execve` sets the signal back to its default, and the payload gets SIGPIPE as with no podvm. The cause: the payload died of SIGPIPE, the pump of stderr closed its pipe, and the note of the exit ended podvm. As uid 1000, `run --rm alpine:3.20 sh -c 'yes x >&2' 2>&1 \| head -1`: the binary of `d0753a0` kept a record in 3 of 3 runs (`Dead`), the fix in 0 of 3, exit 141 each time; the test `a_run_rm_whose_reader_left_removes_its_record` (`tests/rm_closed_pipe.rs`, a stream on stdout and one on stderr) fails without the handler |
| OR-B41-07, incus: a `--rm` run that the OOM killer ends can keep its instance | P2 | fix | [T-2100](cli.md) | done: `incus::verbs::discard` takes a new stop and delete after a 400 of the delete, up to 4 tries, 1 s apart, and names the error of the last stop; a stand-in row (`flip1`); live as root against a private incusd 6.0.0 on the cloud host: the binary of `7c2b161` kept the instance in 1 of 4 runs ("Instance is running"), the fix in 0 of 8 |
| OR-B41-08, `--device HOST:GUEST` with another guest path is visible only in part | P2 | fix | [T-1939](enter.md) | done (2026-11-26): a device that reads goes as a volume of one file (`run::devices::fold`): a bind on the namespace rung, the path table on the userland rung; T-1939 has the proof |
| OR-B41-09, a repeated layer counts in `.Size` each time; a manifest with more layers than `diff_ids` loads | P3 | gap | - | partial (2026-12-03): `load` and `pull` call `spec::check_layers` (podcrates `v0.87.0`, COORD-258) after the parse of the config, and refuse a count of `diff_ids` that is not the count of the layers, or a `rootfs.type` that is not `layers`, with a line that names both counts (`load` exits 1, `pull` 125 as its other refusals of content); a config with no `rootfs` loads. Proof: the table test `load_refuses_a_config_whose_diff_ids_do_not_match_the_layers`. Open: `.Size` is `Manifest::stored_bytes` of `pod-oci`, which counts a repeated layer each time; the fix belongs to podcrates (a COORD issue of the lead) |
| OR-B41-10, a name conflict exits 1 from `create` and 125 from `run` | P3 | fix | [T-2100](cli.md) | done: by the published table a name in use is a refusal after the parse, cli-error (1), and the table names it now; `create`, `run -d` and a foreground `run` take one rule, `lifecycle::code_of`. As uid 1000 the binary of `d0753a0` gave 1, 125 and 125, the fix 1, 1 and 1; rows of `a_failed_record_of_a_foreground_run_names_its_cause` (`tests/record_failure.rs`). The incus tier stays 125 for its own check of a name (T-2080) |
| OR-B41-11, no bound of the length of a reference | P3 | gap | - | done (2026-12-03): `Reference::parse` of podcrates `v0.87.0` (COORD-259) refuses a name of more than 255 characters, a tag of more than 128, a tag that starts with `.` or `-`, and a path component outside docker's grammar, each with exit 1 and a line that names the bound or the part. Proof: the table test `tag_takes_the_bounds_of_a_reference_of_docker` (a name of 255 and 256, a repository of 5000, a tag of 128 and 129, `.t`, `-t`, `-a`, `a..b`) |
| OR-B41-12, `login` checks no password | P3 | known | [T-2087](cli.md), OR-B40-08 | done (2026-12-03): as OR-B38-08 of T-2070 |
| OR-B41-13, a missing argument exits 1 or 125 by verb | P3 | fix | [T-2100](cli.md) | done: by the published table a missing argument is a cli-error (1) and a missing required flag a flag-error (125); `notebook` with no NB was the one argument that gave 125, now 1 (rows of `the_arguments_parse_and_a_wrong_one_is_named`). `login` (no `-u`), `machine ssh` (no `--kernel`) and `update` (no `--podvm-tier=incus`) miss a flag, and `windows run` with no disk is a runtime-error: each 125 is the table's |
| OR-B41-14, `system df` counts an extraction that failed | P3 | fix | [T-2100](cli.md) | done: `system df` takes `podvm_extract::is_extracted`, the check of `inspect .Extracted`; with an empty tree in place of an extraction, the binary of `7c2b161` gave `Images: 1 (1 extracted)` and the fix `Images: 1 (0 extracted)` with `.Extracted` false |
| OR-B41-15, the machine tier with too little memory names no minimum | P3 | fix | [T-2100](cli.md) | done (2026-11-27): the rule `PODVM_MEM` takes 256 MiB or more (a guest of 256M booted, T-1849; one of 64M did not; 128M is not measured), and a smaller value is refused before the boot with exit 125: `--podvm-mem takes a size in bytes, with k, m, g or t from 268435456 to 9223372036854775807, not "64M": the machine tier needs at least 256 MiB`. The keys of a profile keep sizes from 1 byte (`number::size`). Proof: the table test `each_number_flag_has_one_bounded_parser` checks the minimum in the line |
| OR-B41-16, `update --memory` of a value too large says "at least 6m" | P3 | fix | [T-2100](cli.md) | done: an overflow says "larger than 16 EiB"; a row of the update test |
| OR-B41-17, words and looks (the list of the report) | P3 | fix | [T-2100](cli.md) | done (2026-11-27), each item with its reason: the note of `exec` on a created container and two more messages had the indentation of a continuation line in them, and the gate counts the pattern now (`joined_literal`, plant 27g); the usage of `exec` says `<container\|image>`, and `exec nosuch` says "no such container or image" (`the_words_of_exec_name_a_container_in_one_spacing`); `load` of stdin names "the archive on stdin", not the spool (a row of `refusal_text_names_the_cause`); the refusal of `cp -` names both directions; `save` to a full stdout gives one line (a row of `stdout_full_is_125_with_the_errno_named`); the usages of `stop`, `ps` and `rm` name the flags that the incus tier refuses (`a_usage_with_the_incus_tier_names_the_flags_it_refuses`); a file on the path of the store root gives "PATH cannot be the store root: FILE is a file" (`a_file_on_the_path_of_the_store_root_is_named`). `ps` gives the time of the state (`Up 5 minutes`, `Exited (3) 2 hours ago`), one rule with OR-B42-08 of T-2108; a detached Linux guest shows its command in `ps` (the keeper writes it into the record before the boot), not `(linux guest)`; a Windows or DOS machine keeps `(FLAVOR guest)`; `verify` names an image as `images` does (`dup:1`, not `docker.io/library/dup:1`). Not reproduced: `images` on a read-only store: as uid 1000 on a store of mode 555 and on a read-only bind mount, `images` listed the image with exit 0; `ps -a` there exits 125 with a true line (EROFS on the lock of the table), the item `ps -a` on a store with no write of OR-B38-18 (T-2070), which needs a list with no lock in `pod-supervise`. By design: each of five concurrent pulls prints `Downloaded newer image`: each one fetched the bytes itself, so each line is true, and docker gives the same line to each client of one download; `rmi -f` keeps an image of a stopped container: a container runs in the tree of its image, so the removal would break its `start`; the usage of `rmi` now says that the image stays also with `-f`. The fixture paths of `probe` and `doctor`: done (2026-12-03, podcrates `v0.88.0`, COORD-274 of T-2200): the skip line of `p_write_squash` names no path; as root, `podvm probe` gives "no directory of an unmapped owner to write into", and no line of `probe` or `doctor` names `squash-probe`. `exec -w /nonexistent` says "docker creates it" from `pod-enter` (`refuse_workdir`, podcrates `v0.85.0`), COORD-259 (#678) |

# T-2108: The faults of the eleventh outside pass (2026-11-27, the gate of 0.2.0-beta.42)

**Source:** the eleventh outside pass (2026-11-27, the gate of 0.2.0-beta.42): an agent with the release binary of `40c5934` (`--version` 0.2.0-beta.41) and `podvm man` only; the native surface as uid 1000, the incus tier as root against a private incusd 6.0.0, the machine tier under TCG ([the report](../docs/history/outside-pass-2026-11-27.md))
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** partial

## Problem

The pass found eight findings, OR-B42-01 to OR-B42-08. The gate of a beta
holds no open P0 or P1 finding (`docs/maintenance.md`, "Releases", step
4). OR-B42-02 is P1: `--read-only` puts a foreground run of a user with no
root on the userland rung, where a raw system call reaches the host's
`/tmp`, although the namespace rung holds on that host.

## Premise

The lead reproduced none of the findings before the record; each has the
command and the count of the tester. OR-B42-01 is the known gap of
OR-B38-08, OR-B40-08 and OR-B41-12; its check waits for a ping of
`pod-oci` (COORD-266, #692).

## Approach

Fix OR-B42-02 before the beta. Keep each other finding as a line of "Known
gaps" or fix it by its class.

## Decision

OR-B42-01 is P2 for the gate, as each pass before it: the line before
"Login Succeeded" says that the registry checks the login at the next
pull, and the check waits for podcrates.

## Prove

`sh scripts/dev/checks.sh` passes with a test of the class of each fixed
finding; the reproducer of OR-B42-02 on the release binary as uid 1000
gives `mode=namespace` and a read-only root.

## Done

**Partial (2026-11-27; measured again 2026-12-03 and 2026-12-04).** No P0 or P1 finding is open (OR-B42-02 is done). Remaining, P3: the item `doctor` of the second row of OR-B42-08 (a ruling of the owner). The state of each finding:

| Finding | Sev | Triage | Entry | State |
| --- | --- | --- | --- | --- |
| OR-B42-01, `login` prints "Login Succeeded" for a registry that it did not contact | P2 | known | [T-2087](cli.md), OR-B40-08 | done (2026-12-03): as OR-B38-08 of T-2070 |
| OR-B42-02, `--read-only` puts a foreground run of uid 1000 on the userland rung, where a raw system call reaches the host's `/tmp` | P1 | fix | [T-2108](cli.md) | done: the cause was the entry decision of `run::prepare`, which sent each `--read-only` to the loader family. Where the probe selects the namespace rung and podvm owns the mount namespace of the entry, the root is now a bind of the tree remounted read-only (`podvm_enter::read_only`): pid 2 of a foreground run, a foreground run of uid 0 in a mount namespace of its own, and the launcher of `run -d`, `create` and `start` (`PODVM_RO_ROOT` in the record); `exec` refuses a fresh entry by name and seals its own namespace before a join. `/tmp`, `--tmpfs`, the volumes and `/dev` stay writable. Experiment 490 (`experiments/results/read-only-root.txt`), as root and as uid 1000: `mode=namespace`, `EROFS` also by a raw `syscall`, a remount of `/` fails with `EPERM` on the paths of T-2105 (open for root), the raw `openat` writes the run's `/tmp`, `--tmpfs /w:size=1m` gives ENOSPC, `.Rung` namespace for `run -d` and `create`; the binary of `f230db1` shows the fault. The table tests `read_only_points_of_each_mount` and `read_only_variable_of_the_record` |
| OR-B42-03, `--tmpfs P:size=N,mode=M` refuses each mode but 1777 | P2 | known | [T-2070](cli.md), OR-B38-16 | done (2026-12-03): as OR-B38-16 of T-2070, the mode goes to the root of the mount |
| OR-B42-04, an argument that is not UTF-8 is refused | P2 | known | [T-2087](cli.md), OR-B40-09 | done (2026-12-03): as OR-B40-09; a word of the payload passes as its bytes on each rung of this host, and a flag, a value or an image reference that is not UTF-8 stays refused by design (one line with its position, 125); as uid 1000 and as root, an argument `a\xffb` of the payload reached `od` in the container as `61 ff 62` |
| OR-B42-05, a copy-up of an `:overlay` lower file of an owner that the user namespace does not map fails with EOVERFLOW | P2 | fix | [T-2108](cli.md) | done: the limit is stated, not removed. The help of `-v` and `docs/limits.md` name the exact error (`EOVERFLOW`, "Value too large for data type", at the copy-up of a write, `chmod` or `rename`) and the cause, and the row of `-v` in the parity table holds it. podvm does not walk the lower tree at the start and does not refuse it, because a lower tree that the payload only reads (a copy of `/usr`) is a normal use, and a file of the caller maps and copies up. The proof is the text, read in `podvm run --help` and in the limits page; no test pins a limit of the kernel |
| OR-B42-06, `cp -`, `cp` of a directory with no `-r`, `cp` of a FIFO and `wait` of a created container exit 125 where the table says 1 | P2 | fix | [T-2108](cli.md) | done: `cp` of a directory with no `-r`, of a FIFO or another special file (also inside a tree) and between two named sides, and `wait` of a container that was never started, exit 1 with a true line (`wait` names `podvm start`); a flag that does not parse stays 125. `cp NAME:PATH -` writes a tar to stdout and `cp - NAME:PATH` unpacks a tar from stdin into a directory (`lifecycle/cp_tar.rs`), as docker does: the entries going out are named by the last name (`./` for `/.`) and owned by 0:0; the opens go through `pod-beneath`; a name above the destination, a link on the way, a special file, a cut, damaged or empty stream, and a destination that is no directory are refused with exit 1 and no file lands outside the root. The row `-` of the parity table is `Native`. As uid 1000 with the release binary: before, `cp c1:/etc/hostname -`, `cp c1:/etc out`, `cp ff c1:/tmp/ff` (a FIFO) and `wait c1` exit 125; after, the tar has `hostname` with 10 bytes and the others exit 1. The table tests `a_refusal_of_cp_and_wait_after_the_flags_exits_1`, `cp_to_dash_writes_the_tar_that_docker_writes` and `cp_from_dash_takes_a_clean_tar_and_refuses_each_hostile_one` (`tests/cp_stream.rs`) and `a_name_of_the_archive_stays_below_the_destination` |
| OR-B42-07, `cp` does not keep the modification time | P3 | fix | [T-2108](cli.md) | done: `cp` sets the modification time of each file, directory and link to that of the source, in both directions, with `utimensat` and `AT_SYMLINK_NOFOLLOW` (`lifecycle/cp_times.rs`): a link takes its own time and its target keeps its own. A directory takes its time after its last entry. The access time is the modification time, as docker sets it. As uid 1000: before, a tree of 2020 gives the time of the copy; after, `f`, `sub/g`, `sub` and `lnk` keep 2020-01-02 03:04:05 and 2019-05-06 07:08:09. A tar going in keeps the time of each entry too. The tests `cp_keeps_the_modification_time_both_ways` and `a_time_is_set_on_the_name_and_never_on_the_target_of_a_link` |
| OR-B42-08, the warning that other users can read the table of containers (the store root is 755, the files 0600 and 0700), `-q` and the `--user` line, `-v H:/a:ro,rw`, the lines of an env file (`export I=9`, `FOO BAR=2`, `1BAD=1`, a trailing space), `stop -t -1` | P3 | fix | [T-2108](cli.md) | done: (1) the warning names the real modes of the root, of the table and of `containers/`, and it appears only where the table or `containers/` is open to group or other (`store_reach.rs`; the banner and `podvm doctor`); a root of 755 with a table of 0600 gives no warning and `doctor` says `ok` with the modes. (2) `-q` silences the `--user` line (`kept_note`). (3) `ro,rw` is a conflict, as `overlay` with `ro` is. (4) An env-file line with white space in the name (`export I=9`, `FOO BAR=2`, `FOO =2`) or a digit at the start of the name is refused with the line number, and a value keeps its trailing space, as docker keeps it. (5) `stop -t -1` is refused with a line that says why: every wait of podvm has a bound (`TODO/RULES.md`, section 8). As uid 1000 with the release binary, each case before and after: the old warning on a 755 root and none after; the `--user` line is on stderr once and is not there with `-q`; `ro,rw` accepted and refused; the three env-file lines accepted and refused, each with its own line number (the second, the first and the second line of the three files); `T=x  ` read as `T=x` and kept; `stop -t -1` gave "unknown option" and gives the true line. The tests `the_warning_follows_the_modes_of_the_parts_and_not_the_root_alone`, `a_store_of_mode_755_with_private_parts_gives_no_warning`, `the_store_mode_row_names_an_exposed_table_by_its_modes`, `a_user_that_keeps_the_callers_access_is_named`, `the_options_of_a_volume_give_one_mode`, `an_env_file_is_read_as_docker_reads_it` and `the_stop_grace_is_checked_seconds_and_zero_is_valid`; a name that starts with a digit is refused, which is stricter than docker (a call of the lead, 2026-11-27: a shell cannot read such a name) |
| OR-B42-08, the other words and looks: the order and the columns of `ps`, `{{json .}}`, `range` and `table` templates, the names of `verify` and `images` for an import, `doctor` that fails a missing QEMU that the first run fetches, the variables `PODVM_*` and the descriptor 17 of the payload, `upperdir=` of the mount table of an overlay run | P3 | fix | [T-2108](cli.md) | done (2026-11-27), each item with its reason: `ps`: done: the newest container first (of two in one second, the later one), CREATED is the age (the new field `.RunningFor`), STATUS has the time of the state (`Up 5 minutes`, `Exited (3) About an hour ago`), and a PORTS column (always empty) stands before NAMES, as docker has them; one function gives the fields of the table and of `--format` (`lifecycle/ps_view.rs`), and the rows of the incus tier take the same columns; the words of a span are docker's `HumanDuration` (`podvm_image::clock::human`), also in CREATED of `images`. The table tests `the_rows_of_ps_have_the_order_columns_and_words_of_docker` and `an_age_is_worded_the_way_docker_words_it`; as uid 1000, `ps -a` of one created, two running and one ended container gave the four rows newest first with `Up 1 second`, `Created` and `Exited (3) 3 seconds ago`. Templates: done as OR-B40-15 of T-2087, where `{{json .}}`, `range` and `table` hold and `if`, `with` and a variable are refused by name (`docs/limits.md`). `{{range .Mounts}}`, the case that still failed, done (2026-11-27): the record keeps one list of the mounts of each run (`Hardening::mounts`, each `-v` and `--tmpfs` as the parse reads it, the same for each rung and tier), and `inspect` of a container gives docker's `.Mounts` (`Type` `bind`, `Source`, `Destination`, `Mode` the options of `-v`, `RW`, `Propagation` `rprivate`; `[]` where there is none), `.HostConfig.Binds` and `.HostConfig.Tmpfs` (each `--tmpfs`, which docker too leaves out of `.Mounts`); a record of an older podvm reads `PODVM_BINDS` and `PODVM_TMPFS`. As root and as uid 1000, `create` with `-v` (rw, `ro,z`, `rw`, `overlay`) and `--tmpfs /w:size=1m`, `run -d -v H:/data:ro` and a foreground `run -v H:/data --tmpfs /x` give the expected `{{json .Mounts}}`, `{{range .Mounts}}`, `{{json .HostConfig.Binds}}` and `{{json .HostConfig.Tmpfs}}`. The table tests `inspect_gives_dockers_mounts_for_each_kind_of_mount` (`crates/podvm/tests/inspect_mounts.rs`) and `each_record_gives_dockers_mounts`. podvm refuses `--mount` and a named volume (their rows of the parity table), so `.Mounts` has no `volume` object; the keys are in the order of their names. `verify` and `images`: done, `verify` takes the name of the `images` column (OR-B41-17 of T-2100). `doctor`: partial (2026-12-03): with a store copy of QEMU and none on PATH, the legs run the store copy (OR-B41-01 of T-2100); with neither, the exit of a missing QEMU that the first run fetches needs a ruling of the owner (a failure of the check, or a note); measured again 2026-12-04 as uid 1000 on `969fcc22` with no QEMU on PATH and none in the store: `doctor` exits 1 with `fail qemu-system-x86_64 --version`, `fail qemu-system-x86_64 -accel help` and `machine profile: refused`, and its `fix:` line of `scope.user-net` says that the first run of the machine tier fetches the static QEMU. The variables and the descriptor: by design for now, the interposer needs the memo and the preload, and a hiding needs a new channel (`TODO/interpose.md`). `upperdir=`: by design, the kernel prints the mount option, and a filter of the mount table of the payload is not built |

# T-2170: `cp` with a running container of the namespace rung, since `pivot_root` of podcrates `v0.87.0`

**Source:** the check of the open findings before 0.2.0-beta.42 (2026-12-03): `cp` into and out of a running container, as uid 1000 and as root, on `11bbdbaa`; the test `the_init_and_the_join_show_no_argument_of_podvm_and_a_join_still_works` (`crates/podvm/tests/pid_init_hidden.rs`) failed as root on `11bbdbaa`; QA-B42-03 of the twelfth outside pass ([T-2180](cli.md))
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

Since T-2128 (podcrates `v0.87.0`), `pod-enter` enters with `pivot_root` and a nested user and mount namespace. `cp` joined the mount namespace of a running payload of the namespace rung (T-1775) and then used the path of the tree on the host. As uid 1000 the join held, but the namespace held no path of the host: each `cp` with a running container failed with the false line "the root of the container is not a directory", exit 1. As root the kernel refused the join (`setns(CLONE_NEWNS)`: EPERM), and `cp` wrote into the tree under the mounts of the payload: `cp f r2:/tmp/x` exited 0, the file was in the `/tmp` of the tree, and `exec r2 ls /tmp` (a tmpfs of the run) did not show it.

## Premise

The root of the payload is a bind of the tree (`/proc/PID/mountinfo`: the first line mounts the tree at `/`), so a path that no mount of the payload hides is the same file in the tree and in the run.

## Approach

`cp` joins no mount namespace. It reads `/proc/PID/mountinfo` of the payload (`lifecycle::cp_mounts`) and goes through the tree, except where the path is on or above a mount of the payload (its `/tmp`, `/proc`, `/dev`, a volume) or the copy writes into a read-only root: those are refused by name with 125, and a mount table that does not read refuses each copy. Then docker's result for the refused cases: a copy through the mounts of the payload, for example a tar stream that a process in the run unpacks or writes (`cp_tar`), so that both sides are reachable.

## Decision

The join of the mounts of the run goes first through a descriptor of `/proc/PID/ns/mnt`, which podvm opens before it joins the user namespace of the run, and then through the pidfd, as before. A refused join keeps the refusal by name with 125.

## Prove

As uid 1000 and as root with a running `run -d`, `cp` into and out of `/etc` gives what `exec` sees, and `cp` onto `/tmp`, a volume and a `--read-only` root gives docker's result; the tests `pid_init_hidden` and `a_path_under_or_above_a_mount_of_the_run_is_refused` pass.

## Done

**Done (2026-12-03, root).** The cause of the EPERM, measured as root on kernel 6.18 with `run -d -v DIR:/vol` of `mirror.gcr.io/library/alpine:3.20`: the init of the run (pid 1 of its PID namespace) is in the user namespace of the run (an identity map of 0 to 4294967295), and that user namespace owns the mount namespace of the run (`NS_GET_USERNS`). `cp` starts again in the namespaces of the run (T-1910): `setns(pidfd, CLONE_NEWUSER | CLONE_NEWPID)` of the init works, and the later `setns(pidfd, CLONE_NEWNS)` of the same init gives EPERM (strace). `setns(2)` with a pidfd checks that the caller can trace the process (`PTRACE_MODE_READ_REALCREDS`). The init is not dumpable (podcrates `v0.82.1`, T-2054), so the check needs `CAP_SYS_PTRACE` in the user namespace of the memory of the init, the host's; after the join of the user namespace of the run, the caller has no capability there. A probe in the same order: after the join of the user namespace, `setns` of the pidfd of the init gives EPERM, `setns` of the pidfd of the payload works, and `setns` of a descriptor of `/proc/INIT/ns/mnt` that the probe opened before the join works (the open does the check of the trace, while the caller is still root of the host; `setns` of the descriptor checks only the capabilities in the owner of the mounts). The fix (`userns/join.rs`, `cp_join.rs`): the start again opens `/proc/PID/ns/mnt` of the process that it joins before the join, and reads the pid of its pidfd before and after the open (`/proc/self/fdinfo`), so that the open names no other process; `cp` joins the mounts through that descriptor first, and through the pidfd second. Where both are refused, the refusal by name with 125 stays. Measured on the release binary of the fix, as root and as uid 1000 (`setpriv`, a fresh store under `/var/tmp`): `cp f c:/tmp/x`, `cp g c:/vol/x`, `cp c:/tmp/x out`, `cp -r DIR c:/tmp/dd`, `cp -r c:/tmp/dd out`, `cp c:/tmp/x -` and `cp f c:/etc/x` exit 0, and `exec c cat /tmp/x /vol/x` and `exec c cat /etc/x` read each file; with `--read-only`, `cp f ro1:/tmp/x` exits 0 and `exec ro1 cat /tmp/x` reads it, and `cp f ro1:/etc/x` is refused with 125 (docker also refuses a copy into a read-only root). Before (the binary of `200988eb`), as root `cp f rc:/tmp/x` exited 125 with the line of the mount. Proof: `pid_init_hidden` now requires the copy onto the `/tmp` of the run and back out of it for each caller; it passes as root and as uid 1000, and fails as root with the `cp_join.rs` of `200988eb` (exit 125 for both copies). `a_path_under_or_above_a_mount_of_the_run_is_refused` passes.

**Partial (2026-12-03).** The fault-safe part: `cp` with a running container of the namespace rung goes through the tree where no mount of the payload is on the path or under it, and refuses each other path by name, with the mount (`podvm cp: m1: /tmp/x is on the mount /tmp of the running container; ...`, 125), and a write into a read-only root. Measured as uid 1000 and as root on the release binary of the fix: `cp f m1:/etc/x` gives a file that `exec m1 ls -la /etc/x` shows, `cp m1:/etc/hostname out` and `cp m1:/etc -` work, `cp f m1:/tmp/x` and `cp m1:/ out` are refused with the mount, and `cp f m2:/etc/x` of a `--read-only` run is refused while `cp m2:/etc/hostname out` works. The table test `a_path_under_or_above_a_mount_of_the_run_is_refused` (`lifecycle/cp_mounts.rs`); `pid_init_hidden` now copies into `/etc` and checks the refusal of `/tmp`, and passes as root and as uid 1000. Remaining: a copy onto a mount of the run (its `/tmp`, a volume) and of a tree that holds one, as docker gives it.

Amended (2026-12-03, QA-B42-03 of the twelfth outside pass, [T-2180](cli.md), commit `1da7a6e3`). A copy onto a mount of the run, or of a tree that holds one, goes through a join of the mounts of the payload (`lifecycle/cp_join.rs`): `cp_mounts::check` names such a refusal (`Refused::mount`), and `cp` then joins the mount namespace of the payload (after the start again in the user namespace of the run, T-1910). The join moves the root of `cp` to the root of the container, so the root of the copy is `/`, and the host side is a path relative to a descriptor of the host's root, which `cp` opens before the join and makes its working directory after it. Each link of the host path before its last name is resolved on the host before the join, so no link of the host resolves in the container. A line of `cp` names the host path as the caller knows it. Where the namespace still holds the tree at its path of the store (the same device and inode as before the join), the copy uses that path. Where the kernel refuses the join, or the host root is not reachable after it, the refusal of the fault-safe part stays. A write into a `--read-only` root is no such case and stays refused. Measured as uid 1000 on the host of the checkout with `mirror.gcr.io/library/alpine:3.20` and `run -d -v DIR:/vol`: before (the binary of `d0a2b6c7`), `cp f c:/tmp/x` gave "the root of the container is not a directory", exit 1; after, `cp f c:/tmp/x`, `cp f c:/vol/x`, `cp -r DIR c:/tmp/dd` and `cp c:/tmp/x out`, `cp -r c:/tmp/dd out`, `cp c:/proc/1/status out` exit 0, and `exec c cat` reads each file; with `--read-only`, `cp f ro1:/tmp/x` exits 0 and `cp f ro1:/etc/x` is refused with 125. As root the kernel refuses the join (`setns` gives EPERM; the likely cause: the process of the join is in the user namespace of the run, and the init of the run, whose pidfd it uses, is not dumpable), so `cp f rc:/tmp/x` keeps the refusal with 125. Proof: the table test `a_path_under_or_above_a_mount_of_the_run_is_refused` checks `on_a_mount` for each row; `pid_init_hidden` copies onto the `/tmp` of the run and reads it back as uid 1000, and accepts the refusal as root; it fails on the binary of `d0a2b6c7` as uid 1000. Remaining: the copy onto a mount of the run for root (a join through the payload, not the init, or a tar stream through a process of the run).

# T-2171: `exec -it CTR sh -i` as root loses the input after Ctrl-C on the namespace rung

**Source:** the check of the open findings before 0.2.0-beta.42 (2026-12-03): `cargo test --release -p podvm --test tty_ctty` as root on `11bbdbaa`, with no change of the tree
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

As root, the row `Host` of `the_pty_of_run_it_and_exec_it_is_the_controlling_terminal` (`crates/podvm/tests/tty_ctty.rs`) fails for `exec -it t2070-host sh -i`: after Ctrl-C of the foreground job `sleep 30`, the line `echo C$((40+3))` gives no `C43` (the output is `# sleep 30\r\necho C$((40+3))\r\n`). As uid 1000 the test passes. The test passed as root on 2026-11-27 (T-2070), before podcrates `v0.87.0` (T-2128), which enters root with `pivot_root` and a nested user and mount namespace.

## Premise

-

## Approach

Find where the input or the shell goes after the Ctrl-C (the key goes to the foreground group of the pty, `run/pty/keys.rs` `targets`; the payload of root is in a PID namespace of `pod-enter`, `session::ctty_holds`), and fix it or move the row to the gap of COORD-188 (#584).

## Decision

2026-12-03, the session's call. The cause is the gap of COORD-188, not a second fault: the payload of root had no terminal (`ctty_holds`), and podvm took the interrupt key out of the input and signalled the group of the payload. podvm takes `Fds::ctty` of pod-enter (podcrates `v0.88.0`, podcrates@T-927) with `-it`: the payload leads a session of its own with the slave as its terminal, as in docker, and podvm drops its own session of the pty (`leave_the_session`, the fork `split_if` in `main`, `ctty_holds`). With `-t` and no `-i` the payload stays in the caller's session: in a session of its own it would not get the interrupt key of the caller's cooked terminal, as the waiter of pod-enter forwards no SIGINT of a terminal ([T-2205](cli.md)).

## Prove

`cargo test --release -p podvm --test tty_ctty` passes as root and as uid 1000.

## Done

**Done (2026-12-03).** `run/pty/session.rs`: `ctty` gives `Fds::ctty` (descriptor 0, the slave) with `-i`, and not for the pty of an init of the image (T-2002); `run/foreground.rs`, `exec/enter.rs` and `exec/command.rs` give it to the plan. podvm no longer makes the slave its own terminal (the kernel would refuse the `TIOCSCTTY` of the payload) and no longer forks first in `main` (`split_if` is gone). `run/pty.rs` `send`: where the slave is the terminal of a session (`TIOCGSID` of the master succeeds), each byte goes to the pty, and the line discipline signals the foreground group; else the keys of T-2052 as before. Proof: `tests/tty_ctty.rs` (the rule of each row is now the docker rule: the shell leads its session, has the pty, its group is the foreground group, no "job control turned off", Ctrl-C ends the foreground job and the shell goes on, Ctrl-Z stops it) and `tests/tty_job_control.rs` pass as root and as uid 1000 (`setpriv --reuid 1000 --regid 1000 --clear-groups`, both rows: the namespace rung and the userland rung); `tty_ctty` three times as uid 1000 and two times as root. With `ctty` planted to `None` the root rows fail ("the shell does not lead its session, the shell turned job control off"). The steps of the keys now wait for a line of the job (`R61`): a key after the echo of the line alone came before the fork at times, and the shell took it (one failure of five as uid 1000). The unit tests `the_payload_takes_the_slave_with_i_alone` and `a_pty_has_a_session_once_a_child_takes_it`.

Measured again (2026-12-04) after the merge of `main` (`38f030c2`, argv as bytes): `sh scripts/dev/checks.sh` exits 0; `tty_ctty` and `tty_job_control` pass as root (`tty_ctty` two times) and as uid 1000 (each two times, both rows made); no process of podvm stays after the runs.

# T-2205: `run -t` and `exec -t` with no `-i`: the pty is the controlling terminal of no process

**Source:** the take of COORD-188 ([T-2171](cli.md), 2026-12-03)
**Category:** cli
**Milestone:** none
**Priority:** P3
**Effort:** S
**Status:** blocked

## Problem

docker's `-t` makes the pty the controlling terminal of the payload also with no `-i`. podvm gives `Fds::ctty` only with `-i`: with `-t` and no `-i` the payload stays in the caller's session, so its pty is the terminal of no process, `tcgetpgrp(0)` gives `ENOTTY`, and an interactive shell turns job control off.

## Premise

With no `-i` the caller's terminal stays cooked, and its interrupt key is a SIGINT of the caller's foreground group (OR-03 of the outside pass of 2026-11-18). A payload in a session of its own is not in that group. The waiter of pod-enter (`Child::wait_forwarding`) and the init of its PID namespace forward a SIGINT or SIGQUIT only from a process (`pod_hostprobe::sys::proxied_forwards`, `si_code` 0 or less), as a terminal sends it to the group of the payload too. So with `Fds::ctty` and no `-i`, Ctrl-C would reach no process of the payload (OQ-02 of T-1970 again).

## Approach

Ask podcrates (a COORD issue, the lead): where the plan has `Fds::ctty`, the waiter and the init give a SIGINT or SIGQUIT of a terminal (`si_code` above 0) to the foreground group of the terminal of the payload (`TIOCGPGRP` of the descriptor), or a hook of the caller takes it, so that podvm writes the key to the master of the pty. Then give `Fds::ctty` with `-t` alone.

## Decision

-

## Prove

As root and as uid 1000, in a pty: `run --rm -t IMAGE sh -c 'read s < /proc/self/stat; echo $s'` gives a `tty_nr` that is not 0 and a session that is the shell's; `run --rm -t IMAGE sh -c 'trap "echo got-INT; exit 9" INT; sleep 6'` and a Ctrl-C of the caller's terminal after 2 s gives `got-INT` and 9 in about 2 s.

## Blocker

Blocked (2026-12-03): pod-enter forwards no SIGINT of a terminal to a payload in a session of its own (the Premise). Clears when a tag of podcrates gives the waiter that forward or a hook, and podvm takes it. COORD-299 (PodUtils/podvm#746) asks podcrates for it.

# T-2180: The findings of the twelfth outside pass (2026-12-03, the candidate of 0.2.0-beta.42)

**Source:** the twelfth outside pass, [report](../docs/history/outside-pass-2026-12-03.md): a blind agent with the bundle only, as uid 1000 on a test machine of the fleet (PodUtils/podvm#734), on the candidate `b6f7ffea`
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** partial

## Problem

The pass gives 21 findings, QA-B42-01 to QA-B42-21, with no P0. Two P1 findings are regressions against the release binary of 0.2.0-beta.41, which the lead checked as uid 1000 on the host of the checkout: `run -t` under a real pty (QA-B42-01) and `cp` with a running container (QA-B42-03). Both came after podcrates `v0.87.0` (T-2128), which enters the tree with `pivot_root`.

## Premise

Each finding has a reproducer in the report. The severity is the tester's.

## Approach

Find the cause of each P1 finding, fix it with a table-driven test of its class, and give each other finding a disposition: a documented design (with the place of the manual), or open with its level.

## Decision

QA-B42-13: docker's `run` gives 125 for each failure before its payload starts, and its `create` and `pull` give 1 (the source of the docker CLI: `toStatusError` in `run.go`; `runCreate` and `runPull` return the error). podvm follows each verb, not one code for the class.

QA-B42-18: a relative `PODVM_STORE` is made absolute against the working directory at the start, not refused: a relative path names a place under the working directory for each tool, and docker's `--config` and `--data-root` take one so. With `HOME` unset the store is the one of the home of `/etc/passwd`, as Rust's `home_dir` and the C library find a home, so that the store does not move; a uid with no home gets the probe's choice and one line.

QA-B42-09: the umask is set in podvm's process for each verb that starts a payload, not at each spawn: the payload of each rung, of the launcher and of an init of the image inherits it, and docker's engine makes its own files with 0022 as well. A file that podvm makes on the host for such a verb takes 0022; the store root stays 0700, and the table and each log 0600.

## Prove

Each fixed finding: its reproducer before and after as uid 1000, and a test that fails on the candidate; `sh scripts/dev/checks.sh` passes.

## Done

**Partial (2026-12-03).** The three P1 findings that are faults are fixed in commit `1da7a6e3` (branch `wip/b42-qa`). The state of each finding:

| Finding | Sev | Triage | Entry | State |
| --- | --- | --- | --- | --- |
| QA-B42-01, `run -t` and `run -it` under a real pty: "not a tty", or "could not open a pty: No such file or directory", 125 | P1 | fix | [T-2181](cli.md) | done (`1da7a6e3`): before, `tty` in `run --rm -it` gave `not a tty` as uid 1000; after, `/dev/pts/0`, also with `-t`, `--read-only`, a volume, and as root (`/dev/pts/1`). Proof: the row rule "the name of the terminal resolves" of `the_pty_of_run_it_and_exec_it_is_the_controlling_terminal` (fails on `d0a2b6c7`), and `the_tree_of_run_t_gets_the_devpts_of_its_slave` |
| QA-B42-02, `run -dit` is refused | P1 | documented | [T-1815](cli.md) | by design: `-t` with `-d` or on `create` is refused by name, with the line "podvm gives a terminal to a foreground run only" (`run/parse/values.rs`) |
| QA-B42-03, `cp` to or from a running container: "the root of the container is not a directory", 1 | P1 | fix | [T-2170](cli.md) | done (`1da7a6e3` for a user, T-2170 for root): a path that no mount of the run covers goes through the tree (T-2170), a path on a mount through a join of the mounts of the run; as root the join goes through a descriptor of the mount namespace that podvm opens before the join of the user namespace of the run |
| QA-B42-04, `/tmp` is a tmpfs of each run; with `--read-only` it stays writable | P1 | documented | - | by design: [Limits](../docs/limits.md), "Host and payload" (`/tmp` is the tmpfs of the rung; "Docker differs at `/tmp`") |
| QA-B42-05, redis and postgres exit (no second uid in a map of one id); nginx cannot bind port 80 | P1 | documented | - | by design: [Limits](../docs/limits.md), "Host and payload": `-u UID` other than 0 is faked unless a subordinate range is mapped (T-1911); no entry makes a network namespace, so a port below `ip_unprivileged_port_start` stays the host's rule. Open (P2): `run -d` gives no line for either; left open by the work of 2026-12-03 (branch `work/qa-b42`): a line after the detach is not possible, and a note in `ps` or `logs` needs the cause of the exit, which podvm does not know (the payload's exit code only) |
| QA-B42-06, `rmi` of a tag that a created container uses untags; `start` then gives "no such image" | P1 | fix | [T-2183](cli.md) | done (`1da7a6e3`): `rmi bb:1` is refused with exit 1 and the name of the container; `start` works. Proof: `rmi_refuses_the_name_that_a_container_was_made_from` (fails on `d0a2b6c7`) |
| QA-B42-07, without `-i` the payload reads the caller's stdin | P1 | fix | [T-2070](cli.md) | done (`555db9a1`, OR-B38-13 of T-2070): with no `-i`, `run` (foreground, each tier) and `exec` give the payload `/dev/null` and read nothing of the caller's stdin (`names/stdin.rs`). As uid 1000 and as root with `mirror.gcr.io/library/alpine:3.20`, `(read l; podvm run --rm IMAGE cat; cat) < lines` printed the rest of the file in the payload before; after, the payload prints nothing and the last `cat` prints the rest. Proof: the table test `stdin_reaches_the_payload_only_with_i` (`tests/stdin_without_i.rs`) |
| QA-B42-08, refused docker flags and verbs, each with 125 and a reason | P1 | documented | - | by design: each refusal comes from the parity table with its reason (T-1330); `volume ls` answers with the line of `volume rm` (open, P3) |
| QA-B42-09, the payload takes the caller's umask | P2 | fix | T-2180 | done (`2be0b7ab`): podvm sets the umask 0022 of its own process for `run`, `exec`, `start` and `restart` (also after `container`) before the dispatch (`names::umask`), so each rung, the launcher of `run -d` and `start`, an init of the image and `exec` give it to the payload with no copy at each spawn; pod-enter's `Plan` has no umask field (podcrates `v0.88.0`). As uid 1000 with `mirror.gcr.io/library/alpine:3.20`, `sh -c umask` in the payload: before, 0002 and 0077 (the caller's); after, 0022 for `run --rm`, `run -d`, `create` and `start`, and `exec`, under a caller's 0002 and 0077, and as root. Proof: the table tests `the_verbs_of_a_payload_take_the_umask_of_docker` (`names/umask.rs`) and `the_payload_gets_the_umask_of_docker_on_each_verb` (`tests/payload_umask.rs`, fails on `200988eb` for each row); [Limits](../docs/limits.md), "Host and payload" |
| QA-B42-10, the host name of a run is the host's | P2 | known gap | [T-2070](cli.md) | open (P2), OR-B38-18 of T-2070 (no `--hostname`) |
| QA-B42-11, the payload has descriptor 17 open on `staging/memo-2-N.tmp`; `/.podvm/interpose.so` is visible; `/` has mode 775 | P2 | known gap | [T-2054](enter.md) | done (2026-12-04, T-2054): descriptor 17 is the memo of the interposer (T-0710, `MEMO_CHILD_FD`), passed on purpose, not a missing `O_CLOEXEC`; a payload that the interposer declines no longer gets it, and a payload that loads the interposer keeps it and `/.podvm/interpose.so` by design (the session's call in T-2054); `/` of mode 775 was not reproduced (755 as uid 1000 with a umask of 022 and of 002) |
| QA-B42-12, `exec -it` with stdin a pipe exits 129 | P2 | fix | [T-2070](cli.md) | done in T-2070 (`f0f8292a`): the code of the payload; and (`832caac1`, call C35, OR-B38-13) `run -it` and `exec -it` with stdin a pipe print "the input device is not a TTY" and exit 1, as docker |
| QA-B42-13, a malformed image reference exits 1 (docker 125) | P2 | fix | T-2180 | done (`f8726dd5`): `run` (foreground, `-d`, `container run`, each tier) gives an invalid reference, and each failure of its pull, 125 with one line, as docker's `run` (`toStatusError`); `create` and `pull` keep 1, as docker's. A name that the store does not hold is checked as a reference before `--pull never` called it "not in the store". Before, as uid 1000: `run --rm Bad:Ref true` 1, `run --pull=never Bad:Ref true` "is not in the store", 125; after: 125 and `invalid reference: "Bad:Ref": repository component "Bad" is not lowercase ...` for each `run` shape, 1 for `create` and `pull`; a short id still runs. Proof: the table test `an_invalid_reference_exits_as_the_verb_of_docker_does` (`tests/cli_contract.rs`, fails on `200988eb`); the table of exit codes (`podvm-probe/src/exit.rs`) and experiment 330 say it |
| QA-B42-14, missing `logs -t`, `--since`, `--until`, `ps` filters, `ps -n`, `restart -t`, `version --format`, `inspect --type`, inspect fields | P2 | - | - | open (P2); each flag is refused by name (OR-B38-15 of T-2070). 2026-12-03: `pod-gotmpl` (T-2087) gives the language of a template, not the fields of a verb: `version --format` is still refused with 125 ("unknown option"), as `version` has no table of fields; the other items are not about templates |
| QA-B42-15, `--tmpfs PATH` with no `size=` is a directory of the store | P2 | documented | - | by design: [Limits](../docs/limits.md), "Host and payload" (`--tmpfs` with no `size=` stays a directory of a foreground run) |
| QA-B42-16, lines that docker does not print (`cp: N bytes`, the `-u` note, "probed this machine", ...) | P2 | - | - | open (P3) |
| QA-B42-17, `-u` is virtual | P2 | documented | - | by design: [Limits](../docs/limits.md), "Host and payload" (`-u UID` other than 0 is faked by the interposer view, T-1911) |
| QA-B42-18, with `HOME` unset the store moves to `~/podvm` with no word; a relative `PODVM_STORE` fails in the middle of a pull | P2 | fix | T-2180 | done (`2375bfd5`): a relative `PODVM_STORE` or `--store` is made absolute against the working directory before each other step (`names::store::absolute`; a working directory that does not read is refused with 125 and one line); with no variable that gives a store, the home of the effective uid's entry in `/etc/passwd` gives `HOME/.local/share/podvm`, the store of a login; only a uid with no such home goes to the probe's choice, and one line names it (`Store::root_from`). As uid 1000, before: `PODVM_STORE=rel pull` exits 125 in its middle ("is not an absolute path"), and `env -i ... info` gives the store `/tmp/podvm` with no word; after: the pull and `run --rm` exit 0 with the store `./rel`, `info` gives `/home/ubuntu/.local/share/podvm`, and uid 4242 (no entry) gets the line "... uid 4242 has no home in /etc/passwd: the store is /tmp/podvm (set PODVM_STORE to choose it)". Proof: the table tests `a_relative_store_is_made_absolute_against_the_working_directory` (`names/store.rs`) and `the_store_root_without_home_is_the_home_of_the_passwd_entry_or_named` (`podvm-image/src/store/tests/refs.rs`) |
| QA-B42-19, `kill -9` of a foreground `run --rm` leaves a record `Dead` | P2 | fix | T-2180 | done (`89576a3c`): the record of a foreground `run --rm` keeps `rm` (`auto_remove`), as `run -d --rm` did; `list`, `get`, `referencing` and a `create` with a name of `podvm-supervise` remove a record with `rm` that the reconcile calls `Dead`, with its tree (`reaped`). The owner is the lock that the hold or the launcher holds for its whole life (pod-supervise, rule 2), not a pid, so a pid of another PID namespace cannot keep a record. As uid 1000 with `mirror.gcr.io/library/alpine:3.20`: before, `run --rm --name k9 IMAGE sleep 30`, then `kill -9` of podvm, gives a `Dead` row in `ps -a`; after, no row (3 of 3), no tree, no process. The same fault of `run -d --rm` whose launcher a SIGKILL ends is fixed. Proof: the table test `a_record_of_rm_whose_owner_a_sigkill_ended_is_removed_by_the_next_command` (`tests/rm_after_sigkill.rs`: foreground `--rm`, `run -d --rm`, and a run with no `--rm` that keeps its `Dead` record; fails on `200988eb` for both `--rm` rows) |
| QA-B42-20, `images -q` gives two ids for a tag of two platforms; `pull -a` stops at the first schema-1 tag | P2 | - | - | open (P2) |
| QA-B42-21, `apt-get update` over HTTPS in `debian:13` fails certificate checks | P2 | - | - | open (P2), not compared with docker |

Remaining: each finding that is open above.

**The lead's recheck (2026-12-03).** The binary of `62dfab51` on the machine of the pass (PodUtils/podvm#734: Debian 13 in an incus container, Linux 6.12, uid 1000): QA-B42-01 `run --rm -it alpine sh -c tty` prints `/dev/pts/0`; QA-B42-03 `cp FILE RUNNING:/tmp/` and `cp RUNNING:/etc/os-release OUT` exit 0, and `exec cat` reads the file; QA-B42-06 `rmi bb:1` exits 1 with "bb:1 is referenced by container hold1 and was not removed", and `start hold1` exits 0. No process stayed. The ask of the devpts to pod-enter is COORD-289 (#736).

# T-2181: `run -t`: the slave of the pty is in another devpts instance than the `/dev/pts` of the payload

**Source:** QA-B42-01 of the twelfth outside pass ([T-2180](cli.md))
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

As uid 1000, `script -q -e -c "podvm run --rm -it alpine sh -c tty" /dev/null` printed `not a tty` on the candidate `b6f7ffea`, and `/dev/pts/0` with 0.2.0-beta.41. On the QA machine (Linux 6.12, an incus container) the run failed with "podvm could not open a pty: No such file or directory (os error 2)", exit 125. `exec -it` worked.

## Premise

podvm's user namespace mounts a new devpts instance on its `/dev/pts` (T-2107, `podvm_enter::devices::new_pts`), and podcrates `v0.85.0` bound that `/dev/pts` on the tree. podcrates `v0.87.0` (`ns_optional::mount_each`, `NsMount::userns`) mounts one more new instance on the `/dev/pts` of the tree where the caller is in a user namespace. podvm opened the pty from `/dev/ptmx`: a real node takes the instance on `/dev/pts` beside it (podvm's), and the bind of incus takes the instance of the container. So the slave was in no instance of the payload (`ttyname` fails), or, on incus, in another instance than podvm's `/dev/pts`, where the open of `/dev/pts/N` by name failed.

## Approach

Open the pty from `/dev/pts/ptmx` first, then from `/dev/ptmx`, and take the slave from the master with `TIOCGPTPEER` (by name only where the kernel has no `TIOCGPTPEER`). For `-t` on the namespace rung in podvm's user namespace, give the tree podvm's `/dev/pts` and its `ptmx` as `Plan::volumes`, which pod-enter binds after its own mounts. Ask podcrates for a field of the plan that binds the caller's `/dev/pts` (the COORD draft is with the lead).

## Decision

-

## Prove

`tty` in `run -t` and `run -it` names `/dev/pts/N` as uid 1000 and as root; the test `tty_ctty` checks the name for each rung and fails on the candidate.

## Done

**Done (2026-12-03, podcrates `v0.88.0`, COORD-289).** pod-enter binds the caller's `/dev/pts` on the tree where the plan says `PtsSource::Caller`, and its `ptmx` on `/dev/ptmx`; `run/foreground.rs` sets it for `-t` and `New` with no `-t`. The two volumes of `pts_binds` and its table test go (`run/pty/binds.rs`). Measured with the build of this commit as uid 1000 under `script` with `mirror.gcr.io/library/alpine:3.20`: `run --rm -it` and `run --rm -t` give `/dev/pts/0`, also with `--read-only -v DIR:/vol` and with `-v DIR:/tmp/vol`; `ls /dev/pts` lists `0` and `ptmx`; with no `-t`, `not a tty` and pod-enter's own instance; `-v DIR:/dev/pts` wins as before (T-2196) and makes nothing in `DIR`; as root, `/dev/pts/1`. Proof: `sh scripts/dev/checks.sh` 0.

**Done (2026-12-03, commit `1da7a6e3`).** `run/pty.rs`: `Pty::open` takes the instance on `/dev/pts` first and `open_at` takes the slave with `TIOCGPTPEER`; `pts_binds` gives the two binds, and `run/foreground.rs` adds them to the plan of `-t`. No bind where the `/dev/pts` of the tree is no directory or a link; no `ptmx` bind where `/dev/ptmx` of the tree is a link or missing. Measured on the host of the checkout (Linux 6.18) with `mirror.gcr.io/library/alpine:3.20`: before, as uid 1000, `run --rm -it ... sh -c tty` and `run --rm -t` gave `not a tty`; after, `/dev/pts/0`, and `ls /dev/pts` lists `0` and `ptmx`; with `--read-only -v DIR:/vol` and with `-v DIR:/tmp/vol`, `/dev/pts/0`; a run with no `-t` keeps pod-enter's own instance; as root, `/dev/pts/1` (the host's instance). The QA machine was not measured again. Proof: the table test `the_tree_of_run_t_gets_the_devpts_of_its_slave` (eight shapes of the `/dev` of a tree); the rule "the name of the terminal resolves in the payload" of `the_pty_of_run_it_and_exec_it_is_the_controlling_terminal` (`tests/tty_ctty.rs`, the image now holds `tty`) passes as uid 1000 (both rows) and fails with the binary of `d0a2b6c7`; as root its `run -it` row passes, and its `exec -it` row fails as T-2171 records.

# T-2183: `rmi` untags the name that a created container was made from

**Source:** QA-B42-06 of the twelfth outside pass ([T-2180](cli.md))
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`podvm tag busybox:latest bb:1; podvm create --name hold1 bb:1 echo held; podvm rmi bb:1` printed "Untagged: bb:1" with exit 0, and `podvm start hold1` then failed with "no such image: bb:1", exit 125. The help of `rmi` says that an image that a container references stays.

## Premise

`start` finds the image of a container by the name that it was made from. `rmi` checked the references of a manifest only where no other name keeps it (PodUtils/podvm#548), so a second name made the removal an untag with no check.

## Approach

Where another name keeps the manifest, `rmi` still refuses a name that a container was made from, where that name resolves only to the names that `rmi` removes. An id, or a name that stays, needs no refusal.

## Decision

-

## Prove

The reproducer refuses with exit 1 and the name of the container, and `start` works; a table test.

## Done

**Done (2026-12-03, commit `1da7a6e3`).** `images/rmi_refs.rs` (split out of `images/list.rs`): `referrers` filters the containers of the manifest by their image name (`names_one_of`) where the manifest has another name. Measured as uid 1000 with `mirror.gcr.io/library/busybox:latest`: before, "Untagged: bb:2", exit 0, then `start hold2` "no such image", 125; after, "podvm rmi: bb:3 is referenced by container hold3 and was not removed", exit 1, and `start hold3` exits 0. Proof: the table test `rmi_refuses_the_name_that_a_container_was_made_from` (`tests/rmi_referenced.rs`: a name of the container with a second name, a name that the container does not need, a container made from an id, the last name) passes as uid 1000 and as root, and fails on the binary of `d0a2b6c7`.

# T-2202: `run` with a name in use exits 1; docker's `run` exits 125

**Source:** the worker of T-2180 (2026-12-03), from the source of the docker CLI (`toStatusError`)
**Category:** cli
**Milestone:** none
**Priority:** P3
**Effort:** S
**Status:** done

## Problem

The exit table gives 1 for `run --name N` where N is in use. docker's `run` maps each failure before the start to 125. Not measured with docker.

## Premise

T-2180 (QA-B42-13) made each failure of the reference and of the pull of `run` exit 125, and kept 1 for `create` and `pull`, as docker's verbs do.

## Approach

Give `run` (foreground, `-d`, `container run`) 125 for a name in use; keep 1 for `create`. Update the exit table of `podvm-probe/src/exit.rs` and experiment 330.

## Decision

-

## Prove

The table test of the exit codes has a row for a name in use for `run` (125) and for `create` (1), and experiment 330 passes.

## Done

**Done (2026-12-03).** One rule, `podvm_probe::exit::before_start(verb, code)`: for `run` each failure before the start is 125, for each other verb the code of the error. `run/acquire.rs` (`image_code`, T-2180), `lifecycle::record_code` (the record of a foreground `run` and of `run -d`), the check of a name of the machine tier and of a Windows guest, and the check of the incus tier (`incus::run::name_free`, now also before the create of `create` and `run -d`) use it. `podvm-probe/src/exit.rs` moves "a name in use" of `run` from cli-error to runtime-error. docker's `rename` gives 1 too, and podvm has no `rename` (parity table). Measured with the release binary and `public.ecr.aws/docker/library/alpine:3.20`: before, `create`, `run`, `run -d` with a name in use gave 1, 1, 1; after, as root `create` 1, `container create` 1, `run` 125, `run --rm` 125, `run -d` 125, `container run -d` 125, each with the one line "the name "dup" is already used by a container. ...", and as uid 1000 `create` 1, `run` 125, `run -d` 125. Proof: the table test `a_failed_record_of_a_foreground_run_names_its_cause` (`tests/record_failure.rs`, six verbs; it fails on `d5939f93` for the four `run` rows), and the table test `a_name_in_use_on_the_incus_tier_exits_as_the_verb_of_docker` (`incus/verbs_tests.rs`: in use, free, and an incusd that fails the read). Experiment 330 has three new rows (`create`, `run` and `run -d` with a name in use); not run here: this host has no docker or podman engine (the experiment exits 2, "no engine").

# T-2250: The findings of the thirteenth outside pass (2026-12-04, the candidate `4ff3c018`)

**Source:** the thirteenth outside pass, [report](../docs/history/outside-pass-2026-12-04.md): a blind agent with the bundle only, as uid 1000 and in constrained Docker containers on a test machine of the fleet (PodUtils/podvm#761), on the candidate `4ff3c018`
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** partial

## Problem

The pass gives 14 findings, QA-B43-01 to QA-B43-14. One is P0: with `HOME` unset and no entry of the uid in `/etc/passwd`, each verb that needs the store ends in a segmentation fault (QA-B43-01, [T-2251](cli.md)). Two P2 findings leave files: a character device `/tmp/nodprobe-HEX16` for each `run -d`, `start`, `probe` and `doctor` (QA-B43-02), and an empty memo file of the staging directory after a `kill -9` (QA-B43-03). The rest are gaps of the docker surface and of the messages.

## Premise

Each finding has a reproducer in the report. The severity is the tester's. The lead reproduced QA-B43-01 on the host of the checkout: `setpriv --reuid 4242 --regid 4242 --clear-groups env -i PATH=/usr/bin:/bin podvm images` exits 139, and the kernel names a fault at the guard page of the stack.

## Approach

Fix QA-B43-01 first (T-2251). Then find the cause of each P2 finding and fix it with a table-driven test of its class, and give each P3 finding a disposition: a fix, a documented design (with the place of the manual), or open with its level.

## Decision

QA-B43-04: docker's global flags have rows under `docker` in the parity table, and `names::global` reads them before the verb under each name of podvm: a flag with no effect here (`--debug`, `--log-level`) is Stub and changes nothing; a flag that names a daemon, a context, a client configuration or TLS is None and is refused by name with 125, as a flag error of docker is. docker's default context (`default`) and `--tls=false` are taken.

QA-B43-06: docker's default of a flag that podvm does not honour changes nothing, so the flag with that value is taken (`parity::DOCKER_DEFAULTS`); each other value is refused by name with the note of its row. The row keeps the status of the feature (None for `--restart`, Degraded for `--sig-proxy`, which a foreground run does), and its note names docker's default and each value; `parity::docker_tests` holds the two against each other and against the flags of `docker run --help` of docker 28.

QA-B43-11: with `-t` and no `-i`, podvm leaves the mode of the caller's terminal as it is, as docker does: the second `\r` comes from the ONLCR of the caller's terminal. The row `run -t, --tty` says it.

QA-B43-13: a verb with no operand prints its synopsis and one line, and exits 1, as docker's "requires at least 1 argument" (`parity::missing`).

QA-B43-14: podvm keeps `LD_PRELOAD` and the `PODVM_*` variables of the interposer in the environment of a payload that loads it: the interposer reads them in each process, and a child of the payload must keep them. The ENVIRONMENT section of `podvm man` and [Limits](../docs/limits.md) say it.

## Prove

Each fixed finding: its reproducer before and after as uid 1000, and a test that fails on the candidate; `sh scripts/dev/checks.sh` passes.

## Done

**Partial (2026-12-04).** The state of each finding:

| Finding | Sev | Triage | State |
| --- | --- | --- | --- |
| QA-B43-01, a uid with no `HOME` and no entry in `/etc/passwd`: exit 139 | P0 | fix | done ([T-2251](cli.md)): one line and 125; the recursion of the store root, the probe and the store copy of QEMU is gone |
| QA-B43-02, `/tmp/nodprobe-HEX16` stays after `run -d`, `start`, `probe`, `doctor` | P2 | fix | done in part: the census of `pod-hostprobe` (podcrates `v0.89.0`, `probes/census.rs`) makes the node in `/tmp` and drops the error of its unlink. podvm removes each census node of its own uid (`nodprobe-HEX16` 1:3, `wprobe-HEX16` 0:0, a character device) after each run of the probe, also a node of an earlier run (`podvm_probe::scratch`), and reports a node whose unlink fails, not tried again. `start` and the launcher of `run -d` take the cache of the probe (`probe_cache::findings_of`), as `run` does, so they make no node where the cache holds. Proof: the tables `only_a_census_node_of_the_caller_is_a_scratch_node`, `each_node_takes_one_unlink_and_a_failure_is_reported` and `the_listing_finds_only_device_nodes` (the module `scratch` of `podvm-probe`). Not reproduced on the host of the checkout: its kernel refuses the `mknod` (EPERM), so no node is made. **Amended (2026-12-10, T-2315).** podcrates `v0.92.0` (PodUtils/podvm#762) makes each node of the census in a private directory `pod-hostprobe-RANDOM` of `Settings::scratch`, names a node whose unlink failed in the row, and keeps the directory as `pod-hostprobe-stale-RANDOM` so the next probe of the user makes no new node; podvm removed its module `scratch` and its sweep. The base stays `/tmp` (`scratch: None`): the store can be absent at the first probe, or on a file system that gives another verdict for `mknod`, and a skip of the row would change the rung |
| QA-B43-03, `staging/memo-2-N.tmp` stays after `kill -9` of `run --rm` | P3 | - | not reproduced: as uid 1000 (user namespace) and as root, after `kill -9` of `run --rm busybox sleep 30`, the memo stays until the next command 10 s or more after it, which removes it (`Store::sweep_staging`, T-2063; the lock of the memo is the proof of an owner). Open (P3) for a reproducer of the tester's host |

**Partial (2026-12-04), QA-B43-04 to 14.** The work of branch `work/qa-b43-b` (commit `019c746e`), on the host of the checkout as root and as uid 1000 (`ubuntu`), with `busybox` and `alpine`, and a stand-in registry of plain HTTP in Python. The state of each finding:

| Finding | Sev | Disposition | Entry | State |
| --- | --- | --- | --- | --- |
| QA-B43-04, a global flag of docker before the verb gives "no such command", 1 | P2 | fix | T-2250 | done: rows of `docker` in the parity table (`-D, --debug` and `-l, --log-level` Stub; `-H, --host, -c, --context`, `--config` and `--tls*` None), which `names::global::strip` reads before the dispatch, under each name of podvm. Before: `docker -H unix:///x ps` and `docker --debug ps` give "podvm has no such command", 1. After: `--debug`, `-D`, `-l debug` and `--context default` are taken and `ps` runs (0); `-H`, `--host=`, `--context foo`, `--config`, `--tls` and `-l loud` each give one line with the name of the flag, and 125. Proof: the table tests `a_global_flag_of_docker_is_taken_or_refused_by_name` (`names/global.rs`) and `a_missing_operand_and_a_global_flag_get_one_short_answer` (`tests/short_refusals.rs`) |
| QA-B43-05, `--env-file <(...)` and `--env-file /dev/null`: "is not a file", 125 | P2 | fix | T-2250 | done: one reader for `--env-file`, `--env-file0` and `--label-file` (`run/parse/envfile.rs`, `read_bounded`): each path that opens and is not a directory, read up to one byte past 1048576 bytes, so a pipe or a device with no end is refused and never kept whole. Before: `run --env-file <(echo X=1) busybox true` gives "is not a file", 125. After: 0; `/dev/zero` gives "gives more than the 1048576-byte ceiling", 125. Proof: the table test `a_flag_file_is_each_readable_path_that_is_not_a_directory` (`run/flag_file_tests.rs`: a file, the ceiling, `/dev/null`, a pipe, a pipe and a device with no end, a directory, a missing path, an empty path) |
| QA-B43-06, `run -P`, `--sig-proxy=false` and `--label-file` give "no row in the parity table"; `--restart no` is refused | P2 | fix | T-2250 | done: each flag of `docker run --help` of docker 28 has a row under `run`, and so for `create`. New rows: `--label-file` and `--no-healthcheck` (Native), `--sig-proxy` (Degraded, true only), `-l` and `-a` as spellings of `--label` and `--attach`, and None rows with their reason for `-P, --publish-all`, `--ip`, `--ip6`, `--link-local-ip`, `--network-alias`, `--annotation`, `--oom-score-adj`, `--use-api-socket`, `--cgroupns`, `--dns-opt`, the `--health-*` flags and the flags of a cgroup (`-c`, `--memory-swap` and the others). The table `DOCKER_DEFAULTS` (`parity/defaults.rs`) holds docker's default of a flag that podvm does not honour (`--restart no`, `--stop-signal SIGTERM`, `--stop-timeout 10`, `--isolation default`, `--sig-proxy`, `--disable-content-trust`, `--privileged=false`, `--publish-all=false`, `--oom-kill-disable=false`, `--use-api-socket=false`): the parser of `run` takes it before `admit`, and it changes nothing; each other value is refused by name with the note of its row. Before: `run -P`, `--sig-proxy=false` and `--label-file F` give "unknown option", and `--restart no` is refused, 125. After: `--restart no` and `--sig-proxy=true` run (0), `--label-file F` gives its labels to `inspect`, and `-P` and `--sig-proxy=false` are refused with their reason, 125. Proof: the table tests `each_flag_of_docker_run_and_each_global_flag_has_a_row`, `docker_defaults_are_taken_and_named_by_their_rows` and `expand_keeps_the_value_of_a_boolean_default` (`parity/docker_tests.rs`); `tests/cli_contract.rs` and `tests/flag_equals.rs` walk the new rows |
| QA-B43-07, `images -q` prints an ID for each tag | P3 | fix | T-2250 | done: `-q` with no `--format` prints each ID once, in the order of the list (`images/list.rs`, `once_per_id`); `--format '{{.ID}}'` keeps a row for each tag. Before: two lines `aaef90e06523` after `tag busybox bb:1`; after: one. Proof: `images_quiet_gives_each_id_once` (`images/table_tests.rs`) |
| QA-B43-08, `cp cc:/tmp/f.txt ''` writes into the working directory | P3 | fix | T-2250 | done: an empty source or destination is refused with "the destination can not be empty" (docker's words) and 1, before the store opens (`lifecycle/cp_args.rs`). Proof: the rows of `cp_parses_recursive_and_two_paths` |
| QA-B43-09, a registry of plain HTTP gives "tls failed: received corrupt message of type InvalidContentType"; with `--insecure-registry` the line "did not answer over HTTPS" prints more than once | P3 | fix | T-2250 | done: the TLS failure of a plain HTTP answer adds "HOST seems to answer in plain HTTP: name it insecure (`--insecure-registry HOST`, $PODVM_INSECURE_REGISTRIES) to reach it over http://" (`podvm-image/src/error.rs`, `plain_http_hint`), and a line of the registry clients of one process prints once (`podvm-image/src/registry.rs`, `first_time`). Before, against the stand-in registry: the line printed three times (one client for each fetch worker); after: once. Proof: `a_plain_http_answer_gives_the_insecure_registry_hint` and `a_line_of_the_clients_prints_once`. Not changed: each client of a worker still tries HTTPS once before it goes to http://, as pod-oci keeps the choice in one client |
| QA-B43-10, `run --read-only` prints "the namespace rung keeps the image's /dev/full" and "/dev/tty" | P3 | fix | T-2250 | done: the lines were true. With `--read-only`, the bind of `/dev` onto itself (`podvm-enter/src/read_only.rs`) made `/dev` a mount of the caller, where pod-enter makes no mount point, so the payload of an image with no `/dev/full` and `/dev/tty` had neither. The seal now makes an empty file for each device of `pod_enter::DEVICES` that the host has and the tree does not have, before that bind; a name of the image stays as it is. Before, as uid 1000: two lines, and `ls /dev` shows no `full` and no `tty`; after: no line and both nodes. Proof: `read_only_dev_takes_a_point_for_each_missing_device` (`podvm-enter/src/read_only/tests.rs`) |
| QA-B43-11, `script -qc "podvm run --rm -t busybox tty"` gives `\r\r\n` | P3 | documented | T-2250 | by design, as docker: with `-t` and no `-i`, neither docker nor podvm changes the mode of the caller's terminal (docker makes it raw only for an attached stdin, `setupInput` of its CLI), so the ONLCR of the terminal of `script` adds a second `\r` to the `\r\n` of the pty of the payload. With `-it` the terminal is raw and the line ends in `\r\n` once (measured), and a pipe gets `\r\n`. The row `run -t, --tty` of the parity table, and so `podvm man`, says it |
| QA-B43-12, `doctor` with a directory of `PATH` that the user cannot read gives "fail qemu-system-x86_64 --version=EACCES" | P3 | open | [T-2255](cli.md) | open (P3), blocked by podcrates: the probe is pod-hostprobe's (`Emu::output`), which reads each errno of the search of `execvp` but `ENOENT` as an emulator that cannot run. Reproduced as uid 1000 with `PATH=DIR doctor`, DIR of mode 0700 of root. podvm keeps no copy of the probe (`AGENTS.md`, section 2a); T-2255 asks podcrates |
| QA-B43-13, `pull` or `rm` with no argument prints the whole usage, 1 | P3 | fix | T-2250 | done: `parity::missing` prints the synopsis and one line ("podvm pull: needs an image; `podvm pull --help` prints each option") with docker's 1, for `pull`, `rm`, `rmi`, `tag`, `save`, `import`, `exec` (no container, no command), `inspect`, `extract`, `logs`, `stop`, `start`, `restart`, `kill` and `wait`, and their group spellings (`image pull`, `container rm`). Before: `pull` 47 lines, `exec` 70, `inspect` 52; after: 2 lines each. Proof: the rows of `a_missing_operand_and_a_global_flag_get_one_short_answer` (`tests/short_refusals.rs`) |
| QA-B43-14, `LD_PRELOAD=/.podvm/interpose.so` and `PODVM_*` in the environment of the payload | P3 | documented | T-2250 | by design: the interposer reads them in each process of the payload, and a child that the payload starts must keep them. On the userland rung there are also `LD_LIBRARY_PATH`, `PODVM_MAPS`, `PODVM_LIB_PATH`, `PODVM_GUEST_EXE` and `PODVM_DISPATCH_SELF` (measured with `lab run userns-off`); a payload that the interposer declines gets none (T-2054). The ENVIRONMENT section of `podvm man` (`environ.rs`) and [Limits](../docs/limits.md) say it. A later step can hide them from `environ` in the interposer and give them back at each `execve`; no entry asks for it now |

Amended (2026-12-05): `tests/short_refusals.rs` of `019c746e` started podvm with no `PODVM_SPARE_TREE=0`, and `tests/spare_tree_off.rs` failed in the run of `scripts/dev/uid1000-tests.sh`; the test now sets it.

Remaining: QA-B43-02 in podcrates (COORD-310, #762), QA-B43-03 (not reproduced), and QA-B43-12 ([T-2255](cli.md), blocked on podcrates).

# T-2251: With `HOME` unset and no entry in `/etc/passwd`, podvm ends in a segmentation fault

**Source:** QA-B43-01 of the thirteenth outside pass ([T-2250](cli.md))
**Category:** cli
**Milestone:** none
**Priority:** P0
**Effort:** S
**Status:** done

## Problem

`env -u HOME podvm images` as a uid with no entry in `/etc/passwd` (each `docker run --user 1000` of an image with a bare `/etc/passwd`) exits 139 with no line. `HOME=` and a relative `HOME` do the same, and so do `run`, `ps`, `probe`, `doctor` and `system info`. `version` and `man` work.

## Premise

The kernel names a write at the guard page of the stack (`segfault at 7ffc2ef02ff8 ... sp 00007ffc2ef03000 error 6`): a recursion or a frame too large for the stack (-). QA-B42-18 (T-2180) changed the store with `HOME` unset to the home of `/etc/passwd`.

## Approach

Find the frame or the recursion. With no home, refuse once by name ("no HOME and no entry for uid N in /etc/passwd; set HOME or PODVM_STORE", 125), and pin each shape of `HOME` (unset, empty, relative, an entry, no entry) in one table test.

## Decision

-

## Prove

`setpriv --reuid 4242 --regid 4242 --clear-groups env -i PATH=/usr/bin:/bin podvm images` gives one line and 125 on the fixed binary, 139 on `4ff3c018`; the table test passes.

## Done

**Done (2026-12-04).** The cause is a recursion with no end. With no variable that names a store and no home of the uid in `/etc/passwd`, `Store::default_root` ran the probe to choose a root (T-2180). The settings of the probe (`podvm_probe::settings`) ask for the store copy of QEMU (`STORE_QEMU`, T-2100), and that path asks `podvm_image::default_root` again (`podvm_windows::places::store_root_in`). An strace of `images` as uid 4242 shows 3326 reads of `/etc/passwd` and then `SIGSEGV` at the guard page, with no probe child. The fix: `Store::default_root` and `Store::root_from` run no probe. A variable, then an absolute `HOME`, then the home of the entry give the root; with none, one error that names the uid and the cure, exit 125 ("store: HOME is unset, empty or relative, and uid 4242 has no home in /etc/passwd; set HOME to an absolute path, or PODVM_STORE (or --store) to the directory of the store"). The lookup takes the uid outside the user namespace of `run` and `probe` (`root::outer_uid` on `/proc/self/uid_map`): before, uid 1000 with `HOME` unset got the store `/root/.local/share/podvm` in `run` and exit 125 ("Permission denied"), a second fault of T-2180.

Before and after, as root with `setpriv --reuid 4242 --regid 4242 --clear-groups env -i PATH=/usr/bin:/bin`: `images` 139 with no line on `5385b19e`, 125 with the line; `ps`, `run --rm busybox true`, `probe --cached`, and `HOME=` or `HOME=rel` with `ps`: 125 with the line; `probe`, `doctor` (a note and two lines `MISSING scope.*` that name the cause), `system info` (`store unavailable: ...`), `version` and `man --no-pager`: 0. As uid 1000 with `HOME` unset, `run --rm busybox echo hi`: 125 before, 0 after (the store of `/home/ubuntu`).

Proof: the table tests `the_store_root_is_a_variable_a_home_or_one_error_that_names_the_uid` (36 rows: `HOME` unset, empty, relative, absolute, by an entry with an absolute home, with a relative home, none, by no variable, `PODVM_STORE`, `XDG_DATA_HOME`) and `the_home_is_the_one_of_the_uid_outside_the_user_namespace` (`podvm-image/src/store/tests/refs.rs`), and the integration test `a_uid_with_no_home_gets_one_line_and_125_never_a_crash` (`crates/podvm/tests/no_home.rs`, as root through `setpriv`: 12 rows of verbs, shapes of `HOME` and variables). The manual (`podvm man`, ENVIRONMENT, `PODVM_STORE`) says that a command that needs the store exits 125 with one line where neither gives one.

# T-2255: `doctor` reads a directory of `PATH` that the user cannot search as a failure of QEMU

**Source:** QA-B43-12 of the thirteenth outside pass ([T-2250](cli.md))
**Category:** cli
**Milestone:** none
**Priority:** P3
**Effort:** S
**Status:** done

## Problem

With a directory of `PATH` that the user cannot search and no `qemu-system-x86_64` on `PATH`, `doctor` prints `fail qemu-system-x86_64 --version: qemu-system-x86_64 --version=EACCES` and the same for `-accel help`. The row says that the emulator failed, but there is no emulator.

## Premise

`execvp` gives `EACCES` where one directory of `PATH` refused the search and no directory held the program. The probe of the emulator is in pod-hostprobe of podcrates (`probes/machine.rs`, `Emu::output`): it reads `ENOENT` as an absent emulator and each other errno as an emulator that cannot run (`Outcome::denied`). podvm takes the crate at `v0.89.0` and has no copy of the probe (`AGENTS.md`, section 2a).

## Approach

Ask podcrates, by a COORD issue `(to podcrates)`, that the probe search `PATH` itself before the spawn: no file of the name in a directory that the search reaches is an absent emulator ("no qemu-system-x86_64 on PATH; DIR of PATH refused the search"), and an `EACCES` of a found file is a denial. Take the tag that gives it. The entry is blocked by podcrates until a tag of podcrates gives that search; the lead writes the COORD issue.

## Decision

-

## Prove

As uid 1000, `PATH=DIR doctor` with a directory DIR of mode 0700 of another user gives "no qemu-system-x86_64 on PATH" and the name of DIR; a test of pod-hostprobe pins it.

## Done

**Done (2026-12-09).** podcrates `v0.91.0` gives the search of `PATH` in pod-hostprobe (COORD-312, #764), and podvm takes the tag in `61b597bc` (T-2297); podvm keeps no copy of the probe. As uid 1000, with `PATH=DIR` (DIR of mode 0700 of root) and an empty store, the release `podvm doctor` of the take prints `skip qemu-system-x86_64 --version: ... no qemu-system-x86_64 on PATH; DIR of PATH refused the search`, and the same for `-accel help`; the release binary of `main` before the take printed `qemu-system-x86_64 --version=EACCES`. The test of pod-hostprobe that pins it is in podcrates.

# T-2260: The findings of the fourteenth outside pass (2026-12-05, the candidate `405cd95c`)

**Source:** the fourteenth outside pass ([report](../docs/history/outside-pass-2026-12-05.md))
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

The pass found no P0 and no P1, two P2 findings and nine P3 findings (QA-B44-01 to QA-B44-11, the report).

## Premise

QA-B44-01 is the one finding that a user meets with no workaround but `HOME` or `PODVM_STORE`: on a host in a user namespace, the fallback to `/etc/passwd` reads a uid that is not the uid of the process. QA-B44-02 is a text of the manual that T-2235 made wrong.

## Approach

Fix QA-B44-01, 02, 04, 05, 08, 09, 10 and 11; document QA-B44-03 (save and load are OCI layout only), 06 (the next command of podvm takes what a killed run leaves) and 07 (the lines of `pull` go to stdout, as docker's do) in the manual and in [Limits](../docs/limits.md). Each fix has its before and after as uid 1000, and a table test where a family of cases has one rule.

## Decision

-

## Prove

Each finding has a disposition in this entry; each fixed one has its test; `sh scripts/dev/checks.sh` passes.

## Done

**Done (2026-12-05).** Each finding has a disposition; four worker branches did the work, and the lead merged them behind `sh scripts/dev/checks.sh`.

- QA-B44-01, fixed. `Store::default_root` mapped `geteuid()` through `/proc/self/uid_map` (`outer_uid` of T-2251), which inside an incus container gives the uid of the host. `main` now records `getuid()` before `userns::enter_if` (`podvm_image::store::pin_caller_uid`), and the lookup and its refusal use it. In a user namespace with the map `0 1065536 65536`: uid 1000 named uid 1066536 before and finds its entry after; uid 4242 named 1069778 before and 4242 after. The case of T-2251 holds: as uid 1000 with `HOME` unset, `run --rm busybox echo hi` exits 0 with the store of the entry, and `probe --cached` exits 0. Test: `the_home_of_the_callers_uid_gives_the_store_or_one_true_refusal`; `tests/no_home.rs` passes.
- QA-B44-05, fixed. `run/home.rs` (`run_env`, `docker_home`) gives docker's `HOME` on the namespace, chroot, userland and syscall tiers: `-u 1000` of busybox `/root` before, `/` after; `-u nobody` `/home`; `-e HOME=/x` wins. The machine tier uses the entry of root (the guest runs the payload as root). Test: `home_is_the_users_entry_else_slash_and_a_given_value_wins` (15 rows). Open: `exec -u` keeps the `HOME` of the run.
- QA-B44-11, fixed. `podvm_enter::check_container_workdir` names the container; the exit code stays 125. Test: `the_refusal_of_exec_w_names_the_container_and_keeps_the_cause`. The text of the frozen `pod-enter` is replaced by words; a context parameter of `check_workdir_as` in podcrates would remove that step (-).
- QA-B44-02, fixed in the help of `cp` (the source of the manual): a `..` stays at the root; a link resolves in the root; a loop and a dangling link are refused by name, exit 1.
- QA-B44-03, documented in the help of `save` and `load` and in [Limits](../docs/limits.md): one image in an OCI layout; `load` refuses `manifest.json` by name. A candidate (not done): `load` of the archive of docker 25 and later, which is already an OCI layout.
- QA-B44-04, fixed: a missing source of `cp` names the container, the image or the host, with no "(os error 2)", exit 1. podvm writes `/etc/hostname` only with `--hostname`; [Limits](../docs/limits.md) says so. Test: `a_source_that_does_not_stat_names_where_it_is_not`.
- QA-B44-06, documented in [Limits](../docs/limits.md): the next command of podvm removes the container, its record and its tree; the memo of the staging goes when it is 10 s old (T-2063).
- QA-B44-07, fixed in the manual: `pull` writes its progress to stdout, as docker; the pull of `run` writes it to stderr.
- QA-B44-08, fixed: `untagged_names` gives each name once. Test: `a_removal_untags_each_name_once`.
- QA-B44-09: `images` keeps the row with a missing blob and names it on stderr at this head (not reproduced). `verify` keeps 125 for a missing or damaged blob, as experiment 373 clause 4 pins it; the help now gives each code (the call of the lead: the contract of 125 stays). A missing blob prints `MISSING`. Test: `each_state_of_a_store_keeps_the_row_and_verify_names_the_blob`.
- QA-B44-10, fixed: `.Name` is `/NAME`, `.Config.Entrypoint` and `.Config.Cmd` follow docker's split (`argv_of`); `ps {{.Names}}` keeps no slash. Tests: `the_fields_of_a_container_have_dockers_types`, `each_verb_reads_dockers_templates_or_refuses_with_one_line`.

# T-2261: The findings of the fifteenth outside pass (2026-12-05, the candidate `b77fce73`)

**Source:** the fifteenth outside pass ([report](../docs/history/outside-pass-2026-12-05b.md))
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

The pass found no P0 and no P1, four P2 findings and thirteen P3 findings (QA-B45-01 to QA-B45-17, the report). None is a regression of the candidate: each P2 finding is also in 0.2.0-beta.42.

## Premise

QA-B45-01 and QA-B45-02 are the rest of the identity of docker's `-u`: T-2260 gave `run -u` docker's `HOME`, and `exec -u` keeps the `HOME` of the run; the primary group of the entry is not taken. QA-B45-03 removes more than the record that the caller named. QA-B45-04 gives 125 where the manual gives 1.

## Approach

The beta after 0.2.0-beta.42 ships with QA-B45-01 to QA-B45-04 in its "Known gaps" (the call of the lead: no finding is a regression, and the fixes of T-2260 reach the testers now). Then fix QA-B45-01 (the home of the entry of the user of `exec -u`; the record keeps whether the image or `-e` gave `HOME`), QA-B45-02 (the primary group of the entry, and gid 0 for a uid with no entry, as docker), QA-B45-03 (`rmi ID` removes the record of that ID only, and each blob that no image reaches), QA-B45-04 (the codes and the words of `save`), QA-B45-05 (`TERM` of `exec -t`), QA-B45-08 (`load` removes the blobs of a refused tarball), QA-B45-10 (one block for each image; the platform in the line) and QA-B45-13 (the fields of docker's container inspect). Document or decide QA-B45-06, 07, 09, 11, 12, 14, 15, 16 and 17. Also a fault that the worker of QA-B45-01 found (older than 0.2.0-beta.42): on the namespace rung with a subordinate range, `exec` with no `-u` into a container of `run -d -u 405` runs as `uid=0(root)`, where docker runs it as the user of the run; `exec/enter.rs` drops each `PODVM_*` variable of the record, so the ids of the run do not reach the exec.

## Decision

-

## Prove

Each finding has a disposition in this entry; each fixed one has its test and its before and after as uid 1000; `sh scripts/dev/checks.sh` passes.

## Done

**Done (2026-12-05).** Each finding has a disposition. Worker branches, merged behind `sh scripts/dev/checks.sh`, fix eleven findings and one more fault before the beta, because `save` had a fault of data loss (below); `printf` waits on podcrates (COORD-315).

- QA-B45-01, fixed: the record keeps whether the image or `-e` gave `HOME` (`Hardening.home_given`); `exec -u USER` then gives the home of the entry of USER (`run::home::exec_env`), `exec -e HOME=` wins, and a record of an older podvm keeps the `HOME` of the run. `exec -u 405` of alpine: `/root` before, `/dev/null` after; `-u daemon` `/sbin`; `-u 1000` `/`.
- QA-B45-02, fixed: `lifecycle::resolve_user` gives a uid with no group the primary group of its entry, else gid 0, as runc does, for `run`, `create`, `start` and `exec`: `-u 405` `gid=405` before, `gid=100(users)` after; `-u 1000` `gid=1000` before, `gid=0(root)` after. The files `passwd` and `group` are read with a cap of 16 MiB and bytes that are not UTF-8.
- QA-B45-05, fixed: `exec -t` sets `TERM=xterm` where the environment has none.
- QA-B45-03, fixed: a record matches on its platform and its manifest too (`same_record`); `rmi ID` removes the record of that ID only, the tag stays on the other platform, and each blob that no record reaches goes at once. `rmi TAG` and `rmi REPO@INDEX` remove each platform. The usage of `rmi` and [Limits](../docs/limits.md) give the shape (one record and one ID for each platform).
- QA-B45-04, fixed: `save` exits 1 where its output cannot be written or a blob or the image is missing, and 125 for a store that cannot be read or a flag, with no "(os error N)". `save -o F` writes a new file beside F and renames it at the end. Before, a failed `save -o F` removed F: a failed save over a tarball of the user deleted it, and as root `save -o /dev/full` deleted the device. Now only the new file of podvm goes.
- QA-B45-08, fixed: `load` removes each blob that it added when it refuses the tarball; a blob that was in the store before stays. A missing blob names the tarball and the digest.
- QA-B45-10, fixed: `verify TAG` checks each record of the reference with one block of provenance for each, and a line names the platform where the name has more than one.

Tests: `a_user_without_a_group_takes_the_primary_group_of_its_entry` (14 rows), `exec_gives_the_home_of_its_user_and_term_of_a_tty` (13 rows), `a_removal_untags_each_name_once` (3 rows more), `a_refused_load_leaves_the_blobs_of_the_store_as_they_were`, `each_failure_of_the_image_has_the_code_of_the_manual`, `each_output_path_has_its_kind`, `each_output_of_save_gives_the_code_of_the_manual_and_leaves_no_part` (8 rows through the binary), `a_line_names_the_platform_where_the_name_has_more_than_one`, `a_record_has_the_block_of_its_last_pull_once`. - QA-B45-13, fixed but `printf`: a container has `.Path`, `.Args`, `.Config.User` (the `-u` value, else the image's `User`, else ""), `.Config.Tty` and `.Config.Hostname` (the `--hostname`, else the host name that the payload sees, T-2061); an image has `.Config.ExposedPorts` and `.Config.StopSignal`. A field that an image omits prints `-` (null, T-1417), where docker prints ""; the help and [Limits](../docs/limits.md) say so. `printf` waits on `pod-gotmpl` (COORD-315, #775). Tests: `the_config_of_a_run_has_dockers_values`, `the_config_of_an_image_has_dockers_fields_and_its_digest`.
- QA-B45-09, fixed: `inspect IMG` checks the config blob against its digest, as `run` does, and refuses with 125; `images` marks such a blob on stderr and keeps the row. Test: `inspect_refuses_a_config_blob_that_does_not_match_and_images_marks_it`.
- QA-B45-06, documented: without `--hostname` the payload sees the host name (T-2061), and `/etc/hostname` is written only with `--hostname` ([Limits](../docs/limits.md), T-2260).
- QA-B45-07, documented in [Limits](../docs/limits.md): the userland rung keeps the caller's uid.
- QA-B45-11, no change: one record of `tag` points at one manifest, as the manual says; `save` without `--platform` takes the platform of the host.
- QA-B45-12, no change: each flag is refused by name with 125 (the parity table; T-2070, T-2100).
- QA-B45-14, no change: a value of `-e` is bytes, as docker passes it; a path, a name or a user must be UTF-8.
- QA-B45-15, no change: the manual documents the variables of podvm in the payload (ENVIRONMENT).
- QA-B45-16, documented in [Limits](../docs/limits.md): the payload is not PID 1 where `podvm-init` is.
- QA-B45-17, no change: a missing operand is docker's 1 (T-2250).

- The fault that the worker of QA-B45-01 found, fixed: `exec` with no `-u` runs as the user of the run (`lifecycle::exec_user`): the `-u` of the exec, else the ids of the record of the run (`PODVM_IDENTITY`, else `PODVM_USERNS_IDS`), which go on through `apply_user` with no other variable of the record (T-2054). As uid 1000 on the namespace rung with a range, `run -d -u 405` then `exec c1 id`: `uid=0(root)` before, `uid=405(guest) gid=100(users)` after, and a write to `/etc` is refused; the same on the userland rung (`uid=1000` before) and as root. Test: `an_exec_with_no_user_runs_as_the_user_of_the_run` (12 rows). `exec -u` into a guest of the machine tier, which the agent ran as root with no word, is now refused by name with 125. Open, not of this pass: as root, a run of an image with `USER` keeps uid 0 and only reports the `USER`.

# T-2263: The findings of the sixteenth outside pass (2026-12-05, the candidate `4230e6a8`)

**Source:** the sixteenth outside pass ([report](../docs/history/outside-pass-2026-12-05c.md))
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

The pass found no P0, three P1 findings, five P2 findings and five P3 findings (QA-B46-01 to QA-B46-13, the report). QA-B46-01 hides a lost output behind exit 0: `save` to a closed or read-only stdout writes no tarball and says that it saved it.

## Premise

QA-B46-01 and QA-B46-02 are in the code of `save` that T-2261 changed. QA-B46-03 is a range that podvm refuses with no word, on a host whose own map gives 65536 ids. QA-B46-05 is two forms of one platform. QA-B46-12 asks whether the extraction checks the digest of a layer.

## Approach

Three worker branches before the beta: `save` (QA-B46-01, 02, 10, 11), the records and the layers (QA-B46-05, 09, 12), the range and `-u` (QA-B46-03, 06). QA-B46-04 keeps the call of T-2261 (QA-B45-11); QA-B46-07 and QA-B46-13 are documented refusals; QA-B46-08 waits on COORD-315 for `printf`, and the fields of a container stay as T-2261 gave them.

## Decision

-

## Prove

Each finding has a disposition in this entry; each fixed one has its test and its before and after as uid 1000; the lead checks each P1 fix again on the test machine of the pass; `sh scripts/dev/checks.sh` passes.

## Done

**Done (2026-12-05).** Three worker branches are merged behind `sh scripts/dev/checks.sh` (the last at `c5fe8b01`), and the lead checked each P1 fix again as uid 1000 on the test machine of the pass (#777) with the release binary of `768ac227`:

- QA-B46-01: `save IMG >&-` gives exit 1 and `stdout is closed; give -o FILE`; `save IMG 1</etc/hostname` gives exit 1 and `stdout: Bad file descriptor`.
- QA-B46-02: `save -o x.tar` of a 390 MiB image, ended by SIGTERM, SIGHUP and SIGINT (with the default action) after 0.3 s, exits 143, 129 and by the signal; `x.tar` keeps its old bytes, and no `.podvm-save-HEX.partial` stays. SIGKILL leaves one, as documented.
- QA-B46-03: with `qa:20000:10000` in `/etc/subuid` and `/etc/subgid`, `run --rm alpine cat /proc/self/uid_map` gives `0 0 1` and `1 1 10000`, and `run -u 1000` cannot write `/etc`.

The dispositions:

- QA-B46-01, fixed: `std::io::stdout` of Rust reports EBADF as a success, and the runtime of Rust opens `/dev/null` on a closed fd 1 before `main`. `save` now writes fd 1 through `names::stdout::fd1()` and checks the last flush (a read-only stdout: exit 1, `stdout: Bad file descriptor`), and a constructor in `.init_array` records a closed fd 1 before the runtime starts (`closed_at_start`): `save` with no `-o` then refuses with exit 1, `stdout is closed; give -o FILE`. `cp CTR:PATH -` takes the same two rules. Before: exit 0 and "saved" for both. Test: `each_state_of_stdout_gives_the_code_and_the_line_of_the_manual` (7 rows).
- QA-B46-02, fixed for SIGTERM, SIGHUP and SIGINT: a handler of `save -o` (`save_load/interrupt.rs`) removes the temporary file, then ends by the signal (128 + the signal); a signal that the caller ignored stays ignored. SIGKILL leaves the file `.podvm-save-HEX.partial` (documented). Test: `a_signal_of_save_removes_its_temporary_file_and_keeps_the_output`.
- QA-B46-10, documented in the help of `save` and in [Limits](../docs/limits.md): the new F has mode 0600, as docker's; a hard link keeps the old bytes; a link at F becomes a file.
- QA-B46-11, fixed: `-o -` writes to stdout (docker writes a file named `-`: documented).
- QA-B46-03, fixed: `host_plan` refused the range in each user namespace but the initial one. A namespace now takes a range that lies inside its own maps, with uid 0 and gid 0 mapped (`userns/range/fits.rs`); a range of any size serves. Where a range is not used, the notice of `-u` and a line of `--verbose` give the reason. In a namespace with the map `0 1000000 65536` and `20000:10000`: `0 0 1` before, `0 0 1` and `1 1 10000` after, and `-u 1000` cannot write `/etc`. Test: `a_range_is_taken_where_the_map_of_the_namespace_holds_it` (11 rows).
- QA-B46-06, fixed: `--user` follows runc's `GetExecUser`: an empty user is uid 0, an empty group is the group of the entry, an id over 2147483647 is refused; a user or group that the image does not have gives runc's words, with 126 for `exec` and 125 for `run` and `create`, as docker. Test: `a_user_without_a_group_takes_the_primary_group_of_its_entry` (21 rows).
- QA-B46-05, fixed: the pull recorded `linux/arm64/v8` and the load `linux/arm64`, and the key of a record compared the two strings. Each writer (pull, load, import, tag, commit) now records the normal form of the platform (`normal_platform` in `store/record_keys.rs`: `aarch64` is `arm64`, `arm64` with no variant is `arm64/v8`, `arm` with no variant stays). A load that replaces the record of a pull keeps the digest of the index. An older store with two records shows one row, and `rmi` removes both. Before: 3 rows of `images` for 2 images; after: 2 rows. Test: `one_image_under_one_name_is_one_record` (6 rows).
- QA-B46-12, fixed: the extraction already checked the digest of each layer before a write, but a change that breaks the stream first stopped the read with `corrupt deflate stream` or a tar header error. After a failed extraction, `run`, `create` and `extract` now hash the layer blobs again and give the line of `save` and `inspect` with the two digests, exit 125, and remove the empty directory of the failed tree. A good extraction does no more work (a cold `extract` of 838 MiB: 19.0 to 19.7 s after, 19.8 to 20.8 s before). Test: `run_refuses_a_damaged_layer_with_the_digests_and_leaves_no_tree`.
- QA-B46-09, fixed: a name that is not an image and not a container gives `no such image or container: NAME`, and with `--format` each line goes out in the order of the operands. Test: `inspect_says_image_or_container_and_keeps_the_order_of_the_operands` (4 rows).
- QA-B46-04, no change: the call of T-2261 (QA-B45-11) stays.
- QA-B46-07 and QA-B46-13, no change: documented refusals with a reason.
- QA-B46-08: `printf` waits on COORD-315 (#775); the fields of a container stay as T-2261 gave them.

# T-2267: `cp CTR:PATH - >&-` as uid 1000 writes its stream to nothing with exit 0

**Source:** the integration tests as uid 1000 (step 3 of the gate of a beta) on `833435c6`, 2026-12-05: `cp_to_dash_writes_the_tar_that_docker_writes` of `crates/podvm/tests/cp_stream.rs`; the same test failed in `gate.yml` run 47501399785 on `43ef9b43` (the runner is not root)
**Category:** cli
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

As uid 1000 with a subordinate range, `podvm cp c1:/etc/os-release - >&-` exited 0 with "tar stream of /etc/os-release (1 files, 2 bytes) to stdout": the stream went to nothing. As root the same command exits 1 with "stdout is closed" (T-2263, QA-B46-01). The test passes as root and failed as uid 1000.

## Premise

`cp` of a container that does not run runs again in a user namespace with the range (`userns::range::again_in_range`, the internal verb `--podvm-range-again`). The child gets fd 1 of the parent, which is the `/dev/null` that the runtime of Rust opened on the closed fd 1, so the check of the child (`names::stdout::closed_at_start`) sees an open fd 1. The fix of T-2263 for QA-B46-03 takes the range on more hosts, so more callers take this path.

## Approach

Where fd 1 was closed at the start, the verb that runs again gets a closed fd 1 too (`close(1)` before its exec).

## Decision

-

## Prove

`cp_to_dash_writes_the_tar_that_docker_writes` passes as uid 1000 (`sh scripts/dev/uid1000-tests.sh`) and as root (`sh scripts/dev/checks.sh`).

## Done

**Done (2026-12-05).** `again_in_range` (`crates/podvm/src/userns/range.rs`) closes fd 1 of the child before its exec where `closed_at_start` is true. Before, as uid 1000: exit 0 and the line of a stream that reached nothing; after: the 4 tests of `cp_stream` pass as uid 1000 (`setpriv --reuid 1000`), and on `e6be4d51` the full suite as uid 1000 passes (57 of 57 binaries) and `sh scripts/dev/checks.sh` passes.


# T-2272: `podvm box`: a named box with no setup, on each rung

**Source:** PodUtils/podvm#783 (moved from PodUtils/podcrates#303, COORD-169), 2026-12-07
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** partial

## Problem

To run the checks of a repository in a podos guest, a session today does about 10 steps by hand (podcrates `docs/hosted-sessions.md`): find the podos release, get and check the kernel and the image, `podvm load`, set `PODVM_MACHINE_KERNEL` and the accelerator, select a tier, give `-v` for each sibling checkout, size the memory and the CPUs, and prepare `/tmp`, `/dev/pts` and `/run/systemd`. The issue asks for one command, `podvm box`, that creates, keeps and gives back a named box for the current directory, on each rung that the host allows, with verbs `up`, `new`, `attach`, `ssh`, `exec`, `stop`, `rm`, `ls`, `fork`, `expose` and `url`, and remote boxes over podssh.

## Premise

This is a large feature: split it before the work. It takes T-2269 and T-2270 (podos kernels that work), `.podvm.toml` (T-2274), `doctor --json` (T-2273), the persistent disk of PodUtils/podvm#712 (T-2110), and the channel of #713 (T-2111). The issue names `lilco-dev/lilbox` as a reference; read it as a reference (docs/methodology/references.md). The help and a bad flag must create no state (the zero-mutation rule of the issue). The comment of the owner of 2026-12-07 on the issue adds a profile with no reboot of the provider, `kernel_policy = own | shared` and `allow_emulation`: a faster shared-kernel rung must not replace a requested own kernel. Read it, and the comments of the same day on #712 to #715, before the plan.

## Approach

1. Write the plan as child entries in this file: the name of a box from the directory (`box-<slug>-<6 hex of sha256 of the path>`), the store of a box, the selection of the rung with its isolation grade, the fetch and check of a podos set, the sizing from the host, the verbs, the remote boxes. 2. Take the first child: `podvm box -- CMD` and `podvm box` (a shell) on the machine tier with a pinned podos set, the exit code of the command as the exit code of the run.

## Decision

-

## Prove

Each child entry has its own proof. The first: in a clean `HOME`, `podvm box -- sh -c 'exit 7'` exits 7 on a KVM host, `podvm box` a second time takes the same box, `podvm box --help` and a bad flag create no file.

## Done

**Partial (2026-12-09).** The plan is written as eight child entries in this file, each with its own proof: T-2305 (`podvm box -- CMD` and `podvm box`, the name from the directory), T-2306 (the store of a box: its spec, `stopped_reason`, its disks, a provision that removes each part on a signal), T-2307 (the rung and the isolation grade, `--trust`, exit 79, one selection with `doctor --json`), T-2308 (the fetch and check of a podos set, the offline bundle), T-2309 (the size from the host), T-2310 (the verbs), T-2311 (the remote boxes over podssh) and T-2312 (the profile of the comment of the owner: `kernel_policy`, `allow_emulation`, no degrade). The first child is taken: T-2305 is partial, with the host rungs proved on the cloud host and the machine tier left for a KVM host. Remaining: the eight children.


# T-2273: `podvm doctor --json`: each rung, the cause of each failure and its fix

**Source:** PodUtils/podvm#784 (moved from PodUtils/podcrates#304, COORD-170), 2026-12-07
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** partial

## Problem

`podvm doctor` has no JSON output. It checks the legs of the machine tier and some host facts, but not runsc, PVM (`podvm-probe/src/pvm_host.rs` is not in `doctor`), UML, or the namespace rung against the overlay-chroot rung, and it does not say which rung `podvm box` takes. It does not report the cached podos sets against their pins, the glibc interposer objects, or a `.podvm.toml` that this host cannot run.

## Premise

The issue asks podcrates to move the probes of KVM, PVM and the leaf into `pod-hostprobe` (PodUtils/podcrates#309). Take the shared diagnostics from podcrates where they are there (AGENTS.md section 2a). `podinfo` (PodUtils/podinfo#1) reports the host; `doctor` reports what podvm can do on it. The comment of 2026-12-07 on the issue asks to keep the probe, the admission at launch and the check at run time apart, with evidence of KVM in the exact context of the launch (`not_tested` where the probe cannot check that context).

## Approach

A stable schema (`schema: 1`): one object for each rung (`available`, `reason`, `fix`), the selected rung, the assets and the config. The text output and the JSON come from one table. Exit codes as the text mode, documented in the manual. One table test pins the schema against the help and the manual.

## Decision

-

## Prove

`podvm doctor --json | python3 -m json.tool` passes on the cloud host and on a KVM host; each rung that is refused has a reason and a fix; the table test passes.

## Done

**Partial (2026-12-08).** `da839f2d`: `podvm doctor --json` gives a document of `schema: 1` (`selected` with its rung and the lines of why, `rungs`, `assets`, `checks`, `fixes`, `unmeasured`, `machine_profile`, `exit`). Each row of a rung or an asset has `available` (true, false or "not_tested"), `reason`, `fix` and `evidence`. The rows come from the probes that podvm already has (`Selection::choose`, `supervise::assess`, `ladder::ns_reachable`, `runsc::user_namespaces` in a bound of 10 s, `machine::assess` with `arch::accel` and `kvm::backend`, `pvm_host::route`), and `selected` from `system::entered_rung`, as `system info` and `probe` give it. The text and the JSON come from the same fields; the exit codes do not change, and `--json` with `store_exec` is a flag error (125). On the cloud host the JSON is valid (`python3 -m json.tool`): namespace, supervise, chroot, native-static and machine-tcg are true, machine-kvm and incus are false with a fix, userland, runsc and pvm are not tested, and namespace is selected. The table test `the_json_document_and_the_text_come_from_one_table` (11 cases) pins the keys, the types and the agreement of the two outputs. 

**Partial (2026-12-09).** The assets of the machine tier: three more `assets` rows (`qemu`, `qemu-firmware`, `guest-kernel`) with `available`, `reason`, `fix` and `evidence`, read with no fetch. The QEMU follows `qemu_choice` and the state of T-2291 (`Qemu`: `PODVM_QEMU`, store or PATH is true; a fetchable QEMU is "not_tested" with the fix `podvm doctor --fetch`; none is false). The firmware pair is read in the data directory of that QEMU (`share_of`). The kernel is the pinned Alpine kernel (`guest/kernel.rs` `held`, a read of `cached`), or `PODVM_MACHINE_KERNEL`. A doctor with no side effect on the store: `open_store()` (it created the root and its directories and swept the staging area) is now `default_root()` plus a read (`Store::exposed_mode_of`, `Reach::at`); the space checks (`scope.space` and the file-size ceiling) read the nearest directory that exists. The only scratch of `doctor` is the temporary directory of the native-static probe, which it removes. The test `tests/doctor_readonly.rs` runs `doctor`, `--json` and `--strict --json` against a missing and an empty store and a private `TMPDIR` and asserts that the tree is the same after, and that `--fetch` (with a dead proxy) is the writer. `doctor store_exec` still writes by its nature (it probes a file under the store). Remaining: the podos kernel set against its pin (no read-only function yet), `.podvm.toml` (T-2274), the rung of `podvm box` and `isolation_grade` (T-2272, T-2113), the evidence of KVM in the context of the launch (a bounded `KVM_RUN`; today the row says admission only).

# T-2274: `.podvm.toml`: the configuration of a repository for `podvm box`

**Source:** PodUtils/podvm#785 (moved from PodUtils/podcrates#305, COORD-171), 2026-12-07
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** partial

## Problem

Each repository that runs its checks in a podos guest writes the image, the kernel pin, the sibling mounts, the memory, the environment and the setup commands into its own scripts. `podvm profile` (`crates/podvm/src/profile/model.rs`) reads `~/.config/podvm/profiles/NAME.toml` and the built-in profiles only, and finds no file of a repository.

## Premise

A file of a repository is input from a stranger. The issue gives the rules: no command on the host from the file; `[setup]` only with an explicit opt-in; `[caps]` of a repository is ignored; each path is checked with `pod-beneath` so that no mount leaves the repository or the parent of the siblings; no tailnet join from the file. The precedence is: flags, `.podvm.toml`, the `extends` chain, `~/.config/podvm/config.toml`, the defaults; `[caps]` of the user clamps each layer.

## Approach

Walk up from the current directory to the git root for `.podvm.toml`; parse it with the strict schema of the profiles (`schema = 1`, unknown keys refused) and the tables of the issue (`[os]`, siblings, caches, mounts, env, `[setup]`). A table test pins each refusal (a path out of the tree, a symlink out, `[caps]` in a repository, an unknown key, a file that is not UTF-8, a file too large).

## Decision

2026-12-10, the second part (the calls of the session, by the text of PodUtils/podvm#785):

- `extends = "NAME"` names a `[profile.NAME]` of the user's `config.toml`, not a file path and not a profile of `podvm profile`: a path would let a repository read a file outside it, and a profile of `podvm profile` holds the flags of `run` (`fs.backend`, `confine`, `net`), which a box does not take. A profile holds `os`, `box`, `env`, `limits` and its own `extends`; the chain is at most 8 deep, and a cycle and a missing profile are refused by name.
- The layers merge as `profile::model::merge` merges a profile: a table key by key (`env.set` by variable), each other value (a list too) replaces the value below it.
- `[caps]` clamps with one line, as the issue says ("global [caps] always clamping lower layers (with a clear stderr warning when clamped)"); it does not refuse. Where the box has no size, the cap is its limit. A guest takes whole vCPUs (the cap rounds down) and at least 256 MiB (the floor of `--podvm-mem`); a cap under either is refused with one line, exit 125. A rung with no delegated cgroup2 subtree holds no limit, and one line says that the caps do not hold there.
- The opt-in of `[setup]` is `--trust-repo` (the word of the issue) or `setup.trusted_repos` of the user's file. The record keeps the `[setup]` of the make, so `podvm box provision` runs what the caller let run, not a file that changed since.
- A `[setup]` that fails at the make undoes the make (the provision of T-2306: the container or guest, the new data and the record go), so no box stays half made; the log stays. A `provision` that fails leaves the box as it is. `setup.script` stays refused: the directory of the file is not always bound in the box.
- The user's file is refused where others can change it or another user owns it (`pod_core::files::closed`, `Others::Read`), not where others can read it: it holds no secret.

## Prove

The table test passes; `podvm box` in a checkout with a `.podvm.toml` takes its image and siblings; a `[setup]` does not run without the opt-in.

## Done

**Partial (2026-12-09).** `podvm box` reads `.podvm.toml` (`boxes/config.rs`: the text; `boxes/config_paths.rs`: the discovery and the paths). Discovery: the current directory, then each parent up to the first directory with `.git`; where no parent has `.git`, the current directory only. The schema of this part: `schema = 1`, `name`, `[os] image`, `[box] mounts` (paths under the directory of the file), `[box] siblings` (directories beside it; an absent one is left out with a line), `[env.set]`, `[limits] memory` and `cpus` (the rules of `run --memory` and `--cpus` of `crate::number`). The readers of `profile::values` read the values (`only_in` names the file). Refusals, each one line and exit 125 before the store opens: a key outside the schema; a key of the issue that this part does not take (`extends`, `[setup]`, `[remote]`, `os.podos` and the other keys of `[os]`, `box.ttl` and the other keys of `[box]`; `box.persist` and `box.persist_size` came with T-2306), so a `[setup]` never runs; bytes that are not UTF-8; more than 64 KiB; no `schema` or another one; a file that is a symbolic link or not a regular file (`O_NOFOLLOW | O_NONBLOCK`, `pod_core::files::read_up_to`); a mount with `..` or an absolute mount; a mount or a sibling that does not open under its base with `pod_beneath::open_under_base` (a symbolic link, `..`), or that covers a system directory of the image (`name::refusal`); siblings of a repository at `/`; an image or a name with `-` first; the variables `PODVM_*`, `LD_*`, `BASH_ENV` and `ENV`. `[caps]` is ignored with one line. Precedence: flags, the file, the defaults. A kept box keeps the spec of its make, with one line where the file asks for another. `make_argv` gives each value as one word after its flag and `--podvm-volume-base` of the base of the binds on the host route, so the bind opens the path under the same base again. The record of the box has schema 2 (the binds, `env`, `memory`, `cpus_milli`, `volume_base`, `config`); a record of schema 1 reads as a box of its image alone. Tests: `boxes::config_tests` (4 tables: 30 refusals of the text and 6 of the whole file, the accepted tables, the paths on the host, the discovery and the file through a link), `the_argv_of_each_step_is_a_verb_of_podvm` and the record table with the spec of a file. Evidence (the cloud host, root, no `/dev/kvm`, the release build of this change): a project with `.git`, a sibling `sib` and a `.podvm.toml` with the image `alpine:3.20`, `siblings = ["sib"]`, `X` and `[caps]`; `podvm box -- sh -c 'echo $X; cat SIB/f; pwd'` in `proj/sub` printed the `[caps]` line, `new box on the rung namespace`, the value of `X`, the file of the sibling and the directory, exit 0; the record held the two binds, `env`, `volume_base` and `config`; a second call printed `kept box`. In a second project, the mounts `../outside`, `/etc` and a link to a directory outside, a `[setup]`, `LD_PRELOAD`, an unknown key, a byte that is not UTF-8 and a file of 70000 bytes each exited 125 with one line and no stdout, and the list of records and of containers did not change. `podvm box rm` removed the box; no process of it stayed. Remaining: `extends` and the profile tables; `~/.config/podvm/config.toml` and the clamp of its `[caps]`; `[setup]` behind an opt-in and `podvm box provision`; `[os]` other than `image` (T-2308) and the other keys of `[box]`; `[remote]`; `podvm doctor --json` of the file; the one parser with `podinit box` (podcrates); a link planted between the check and the bind on the machine tier, which takes no `--podvm-volume-base`.

**Partial (2026-12-10), the user's file, `extends`, `[setup]` and `doctor`.** `boxes/user.rs` reads `$XDG_CONFIG_HOME/podvm/config.toml` (an absolute value), else `$HOME/.config/podvm/config.toml`, with the checks of `.podvm.toml` (`config::table`: UTF-8, 64 KiB, `schema = 1`, each unknown key by name) and no link, a regular file, `pod_core::files::closed`: `[caps] max_cpus, max_memory`, `[setup] trusted_repos`, `[profile.NAME]`, and the defaults `[os]`, `[box]`, `[env]`, `[limits]`. `boxes/layers.rs` merges the defaults, the `extends` chain and the file, with the source of each key; `config_paths::load` places the merged values. `boxes/caps.rs` clamps the size after `size::decide` (`size::sized`). `boxes/setup.rs` reads `[setup] run, needs, timeout` (1 to 86400 s, default 600), runs each command with `sh -c` and `podvm exec` in the box, before the commit of the make, with its output in `boxes/NAME.setup.log` (mode 0600, at most 16 MiB of each command), and ends the process group of a command at its timeout; `podvm box provision [NAME]` runs the `[setup]` of the record again. The record has schema 6 (`setup`). `podvm doctor` prints `box config:` and `--json` the key `config` (`user`, `project`, `extends`, `caps`, `values` with the source of each, `setup`, `error`). Rows: `box --trust-repo` (merged into the row of `--image, --bundle`), `box up` and `box new`, `box provision` (two rows; the three rows of `CLUSTER_VALUES` are one line now, so the table stays at 500 lines). Tests (release, exit 0): `the_users_config_toml_is_refused_by_one_rule_for_each_fault` (25 texts, 3 bytes, 5 files: a link, a directory, too large, mode 0666, an unknown key), `the_layers_go_flag_then_project_then_profile_then_user` (5 cases, the flag over the merge, the opt-in), `the_extends_chain_is_bounded_and_has_no_cycle` (7 cases), `the_caps_of_the_user_clamp_each_size` (12 cases), the `.podvm.toml` table with 9 rows of `[setup]` and `extends`, the record table with `setup`, the parse rows of `--trust-repo` and `provision`, `the_json_document_and_the_text_come_from_one_table` with the key `config`, and in `tests/box_verb.rs` 7 zero-mutation rows and `a_refused_config_toml_makes_no_file` (4 cases). Evidence (the cloud host, root, no `/dev/kvm`, the release build of this change, a new `HOME` with no `XDG_CONFIG_HOME`, `mirror.gcr.io/library/alpine:3.20`): a user's file with an unknown key and one of mode 0666 each exited 125 with one line, and the count of files under `HOME` stayed 39; `doctor --json` gave `extends` `["dev", "base"]`, the caps `1000` and `268435456`, `os.image` from `config.toml [profile.dev]`, `env.set.FROM_PROFILE` from `[profile.base]` and `env.set.X` from the `.podvm.toml`; `podvm box -- sh -c 'echo X=$X FROM_PROFILE=$FROM_PROFILE'` printed the line that `[setup]` does not run, the line that the caps do not hold on the namespace rung, and `X=project FROM_PROFILE=yes`; after `box rm`, `podvm box --trust-repo -- cat /root/setup-count` printed `[setup] of box-proj-c62be3: 2 command(s)` and `setup-ran` once (exit 0), `box provision` (exit 0) made it twice; a `[setup]` with `exit 7` exited 125 with `the command "exit 7" of setup.run ended with 7 (the log: ...); podvm box removes the box`, and `box ls` and `ps -a` were empty; `timeout = 2` with `sleep 30` exited 125 after 3 s with the line of the timeout, and no box stayed; a `provision` whose command failed (exit 1) exited 125 and the box stayed `running`. On the machine route (`--kernel own --allow-emulation`, TCG, the store QEMU 11.1.3 fetched in 7 s with the run): `caps.max_cpus ... clamps the CPUs of the box from 3 to 1`, `caps.max_memory ... from 11271 MiB to 256 MiB`, the banner `new box on the rung machine (grade emulated_vm); size 1 CPUs, 256 MiB`, and in the guest `nproc=1` and `MemTotal: 207100 kB`. `podvm box rm` removed each box; no emulator (`pgrep -a qemu`) and no process of a box stayed, and the `HOME` was removed. Remaining: `[remote]` (T-2311); `[os]` other than `image` (`podos`, `digest`, `kernel`, `format`, `init`: T-2308) and `box.ttl`, `box.idle_timeout`, `box.workspace_mode`, `box.ports`, `box.url_command` (T-2310); `setup.script`; an interactive confirmation of `[setup]`; the one parser with `podinit box` (podcrates has none: a COORD ask); whether the host meets `setup.needs` in `doctor` (the needs are read in the box only); a link planted between the check and the bind on the machine tier.


# T-2289: `ps`, `logs` and `stop` read one store in silence: an empty table when PODVM_STORE differs from the store of the run

**Source:** PodUtils/podvm#802 (the owner, 2026-12-08, a Google Colab CPU runtime, `v0.2.0-beta.43`)
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

The store is chosen for each process: `$PODVM_STORE`, else `$XDG_DATA_HOME/podvm`, else `$HOME/.local/share/podvm` (`configured_root` in `crates/podvm-image/src/store/root.rs`). `ps`, `logs`, `stop`, `inspect` and `rm` read only that store. `ps` lists `podvm_supervise::list` of it (`crates/podvm/src/lifecycle.rs`) and prints an empty table when it holds nothing. Nothing says which store it read. A container that a launcher started with `PODVM_STORE=/var/lib/podvm` is invisible to a shell without the variable: `ps` shows an empty table, and `logs` and `stop NAME` fail as if the container did not exist. Nothing ties a container to its store: `--report` has no store field, and `system info --format '{{.Store}}'` names only the store of the asking process. #511 (closed, T-2109) fixed machine-tier records that ignored `PODVM_STORE`. This entry is the other half, discoverability.

## Premise

The fault is easy to hit: a launcher of machine guests on a Colab runtime runs as root with a store under `/var/lib/podvm`, and a check from another root shell sees an empty table while the guest runs. The scripts of the owner now export `PODVM_STORE` on each call. The output on stdout must not change, so `ps -q` and `--format` consumers keep working.

## Approach

1. `ps`, with an empty list, prints one stderr line that names the store and its source: `podvm ps: store /root/.local/share/podvm (from $HOME): no containers`. With `--verbose` it always prints it.
2. The not-found error of `logs`, `stop`, `kill`, `inspect`, `rm`, `exec`, `wait` and `cp` names the store that it searched and its source.
3. A run records its store: a `store` field in `--report` and in `inspect` (`.Store`), and a per-user index of the stores that hold live containers (for example `$XDG_STATE_HOME/podvm/stores`, or a root-owned one under `/run/podvm` for root). The verbs then say "no container NAME in store A; one exists in store B (set PODVM_STORE=B)". Write the index with a lock and a unique name (AGENTS.md section 2b), and take a shared helper from podcrates where it has one (section 2a).
4. Optional: `ps --all-stores` over the index.
5. `system info --format '{{.StoreSource}}'` gives `env`, `xdg`, `home` or `--store`.
6. One table test pins the lines of the verbs against the case (the store found, empty, or in another store).

## Decision

-

## Prove

`PODVM_STORE=/tmp/a podvm run -d --name x mirror.gcr.io/library/alpine:3.20 sleep 60`, then, with no variable, `podvm ps` prints the empty table on stdout and one stderr line that names the default store and says that `/tmp/a` holds 1 running container, `podvm stop x` exits 1 and names both stores and the variable to set, and the `--report` of the run has `"store": "/tmp/a"`. The table test fails on the old code.

## Done

**Done (2026-12-09).** `1dc62c1d` to `acad59eb`: an empty table of `ps` (no filter) gives one line on stderr that names the store it read and the count of containers of another store of the caller ("podvm ps: no containers in store A; store B holds 1 container (set PODVM_STORE=B to read it)"), and `logs`, `stop`, `kill`, `wait`, `rm` and `inspect` of a NAME that only another store holds add "no container NAME in store A; one exists in store B (set PODVM_STORE=B)"; stdout and the exit codes do not change. The other stores are the roots of `PODVM_STORE`, XDG and HOME and an index of the stores that the verbs of the caller used (`$XDG_STATE_HOME/podvm/stores`, one file for each store, written by the verbs, not by `create` of the library). A store is read only where it is a real directory of the caller, with no lock and no write, and only a count or the one name asked for comes out. The table tests in `lifecycle/tests/other_store.rs` pass, and the `create` test of podvm-supervise checks that it writes nothing under the state dir of the caller. On the cloud host as root, `PODVM_STORE=B podvm run -d --name x ...` then `podvm ps` gave the line.

**Rest (2026-12-09).** `--report` has the optional property `store` (set at the end of each run; the schema id stays) and `inspect` has `.Store` (`CONTAINER_INSPECT_FIELDS`). `ps --all-stores` lists the stores of `Store::other_roots` (the one source of the lines of the verbs) in one table: the column STORE comes first and only with the flag (the order of `kubectl get --all-namespaces`; docker and podman have no flag of this kind), `{{.Store}}` is a `--format` field with or without it, each other store is read as `ps` reads its own, and a store that cannot be read gives one line and exit 125 while the other rows come out. The flag has a row of `parity::TABLE`, so the help and the manual take it from the one table. `system info '{{.StoreSource}}'` gives `--store`, `env`, `xdg` or `home` (`Store::source_from`; the flag sets a static, not a variable that children would inherit). `exec` and `cp` give the line of the other verbs. Tests: `the_source_of_the_root_follows_the_order_of_the_variables` (podvm-image), `a_verb_names_the_other_store_that_holds_what_it_looked_for` (now with `exec` and `cp`), `all_stores_lists_each_store_with_a_table_and_adds_the_column_only_with_the_flag`, `the_store_is_an_optional_field_of_the_same_layout` (report, schema). On the cloud host as root, `PODVM_STORE=A podvm run --report R -d --name x ...` gave `"store": "A"` in R; with no variable `podvm ps` printed the empty table and the line, `podvm ps --all-stores` listed x with its store, `podvm exec x true` and `podvm cp x:/etc/hostname -` exited 1 with the line, and `podvm inspect --format '{{.Store}}' x` gave A.

**A store of another user: not done, by decision.** A store is the caller's own directory (mode 0700 in the normal case). Reading the table of another user would need the right of that user, or a shared index that root or each user writes under `/run/podvm`; a shared writable index is a new trust surface (a user could name any path, and a hint would then read it or name its containers), and the line would tell one user that another user runs a container of that name. The verbs read only a real directory of the caller's uid, so a store of another user is never named. A caller that runs as root and wants the stores of the users reads them with `PODVM_STORE` of each; `sudo` and `su` keep the variables of the caller or not, and the line of the other store of the caller says which. Reopen as its own entry if the owner asks for a root-wide view.


# T-2291: `doctor` exits 1 with "machine profile: refused" when QEMU is only not fetched yet

**Source:** PodUtils/podvm#804 (the owner, 2026-12-08, a Google Colab CPU runtime, `v0.2.0-beta.43`)
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

On a host with no QEMU on `PATH` and an empty store, `podvm doctor` exits 1 and ends with `machine profile: refused`, although the first machine-tier run fetches a pinned QEMU and succeeds (QEMU 11.1.3, 25 MiB, and the podos guest kernel, 16 MiB, in 9 to 15 s on a Colab runtime, 4 of 4 runs). A program that reads the exit code or the last line cannot tell this from a real refusal. In the same output:

- a check whose own result is `skip` prints as `fail`;
- the `fix:` line of `scope.user-net` says that the first run fetches QEMU, while the profile line says refused;
- `MISSING scope.landlock`, `scope.emulate` and `scope.incus` are optional on that host, and no text says which lines set the exit code.

There is no verb to warm a host. The caller runs a throwaway machine-tier `run` to fetch QEMU, the kernel and an image.

## Premise

T-2273 (#784) gives `doctor --json` with `available` as true, false or "not_tested". The probe of the emulator is in pod-hostprobe of podcrates (T-2255 is a related case). The fetch of the pinned QEMU is T-1875. The warm start is asked on #576 (-: no entry known). The CI host of T-2288 reproduces the host.

## Approach

1. A state between available and refused: `fetchable` (the copy is not present, podvm fetches a pinned copy on first use, the network is reachable, the store has space). The profile line then reads `machine profile: available after a fetch (QEMU 11.1.3, 25 MiB; guest kernel, 16 MiB)`.
2. Exit 0 when each profile is available or fetchable. The manual documents which states give exit 1, or a distinct code for "fetch needed".
3. A skipped leg prints as `skip`, not `fail`.
4. `podvm doctor --fetch` (or `podvm system fetch machine`) fetches the pinned QEMU, kernel and firmware into the store, then checks again.
5. `doctor --json` gives the same state for each profile and each leg (an amendment of the schema of T-2273).
6. With no network and no store copy: refused, exit 1, and the line names the missing pieces. One table test pins the states, the lines and the exit codes against the manual.

## Decision

-

## Prove

With an empty store and a network, `podvm doctor; echo $?` prints 0, the machine profile says fetchable, and no line starts with `fail`. After `podvm doctor --fetch`, the profile says available and the next machine-tier run needs no network. With no network and no store copy, `podvm doctor` exits 1 and names the missing pieces. The table test fails on the old code.

## Done

**Done (2026-12-09).** `6c2128f0` and `669318d8`: the machine profile of `doctor` has the states `available` (a QEMU of the run is there), `fetchable` (no QEMU yet, and the store has a pin for this host: "available after a fetch (QEMU 11.1.3, N MiB with its firmware; the network is not tested)", exit 0) and `refused` (no pin and no QEMU on PATH, a failed fetch, or another leg; exit 1, with the missing parts named). A check that did not run prints `skip` and does not move the exit code. `doctor --json` has the key `machine_state`, and its machine rows read `not_tested` with the reason where the QEMU is fetchable. `doctor --fetch` fetches the pinned QEMU with its firmware and the default guest kernel, then checks again. The table test `the_machine_profile_has_four_states` (the store, PATH only, fetchable only, none) passes. On the cloud host, `PODVM_STORE=$(mktemp -d) PATH=/usr/bin:/bin podvm doctor` exits 0 with the line of a fetch and `machine_state` "fetchable". Documentation of the exit rule and of `--fetch` (a later run finds the fetched pieces in the store) is in `docs/limits.md` (machine tier) and in `podvm doctor --help` (2026-12-09).

# T-2292: `run --help` is 355 lines of prose and drifts from the code: one table of flags and tiers

**Source:** PodUtils/podvm#805 (the owner, 2026-12-08, `v0.2.0-beta.43`)
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

`podvm run --help` is hard to scan for a person and hard to parse for an agent. `RUN_OPTIONS` in `crates/podvm/src/run.rs` is 355 lines for 52 flags, and the `-v` entry alone is 27 lines. The descriptions are prose fragments with the key fact in the middle ("podvm's own, machine tier only and refused elsewhere: ..."). The wrapping is uneven: one line is 105 columns wide and ends in the middle of a clause, and 5 lines exceed 80 columns. The prose also drifts from the code:

- `exec --help` (`crates/podvm/src/exec.rs`) says `-t` is refused by name in a guest of the machine or incus tier, while `crates/podvm/src/exec/tty.rs` gives no refusal for `Target::Machine` and `machine/guest/exec.rs` serves a pty (T-2043);
- the `exec` row of `crates/podvm/src/parity.rs` says that a container of another rung gets "a fresh chroot re-entry sharing only the filesystem", and does not name `exec --podvm-tier=machine NAME` into a running guest (T-1750), which `exec --help` does.

The question of a caller is "which flags work on the tier that this host gives me". Nothing answers it in one place. The rows of `system info --format '{{json .Parity}}'` are `{verb, flag, status, note}`, where `status` is the parity with docker, and the support of each tier is only in the prose of `note`.

## Premise

#497 (closed, T-1943) made the help name each flag row. The test `tests/cli_contract.rs` already reads the parity table. One source for the table, the help and the manual is the rule of AGENTS.md section 2b (one table-driven test). Whether the claim on `exec -t` is a fault of the text or of the code is for the author to check first (the issue reads both files; this entry did not run it, -).

## Approach

1. Extend the parity table to tiers and flags: each row gains `tiers: {namespace, chroot, userland, syscall, machine, runsc, incus}` with `native`, `degraded` or `refused`, and a short `refusal` string. `system info --format '{{json .Flags}}'` (or `.ParityRows`) prints it.
2. Generate `run --help` from that table: one line for each flag, at most 80 columns, with a tier tag (`[machine]`, `[namespace]`, `[all]`). Move the long prose to `podvm help run --long` or the manual.
3. `podvm run --help --podvm-tier=machine` (or `--tier T`) lists only the flags that the tier takes.
4. Fix the two drifts above, in the text or in the code, as the check shows.
5. A test: each help line is at most 80 columns, and each flag of `RUN_OPTIONS` has a `tiers` entry.

## Decision

-

## Prove

`podvm run --help | wc -l` prints a number under 120, `podvm run --help | awk 'length > 80' | wc -l` prints 0, and `podvm system info --format '{{json .Flags}}' | jq '.[] | select(.flag=="--podvm-mem") | .tiers'` shows `machine: native` and each other tier `refused`. `cargo test -p podvm --test cli_contract` passes with the new test, and the test fails on the old code.

## Done

**Done (2026-12-09).** One table, `crates/podvm/src/parity/flags.rs`, holds each flag of `run`: its `flag` (the row of `run` in the parity table, as is), its value, one letter for each of the tiers `namespace`, `chroot`, `userland`, `syscall`, `machine`, `runsc`, `incus` and `unkernel` (`n` native, `d` degraded, `r` refused), a summary and the long text. The table is one string, not an array of structures, so that it adds no relocation to the binary.

- `run --help` (`crates/podvm/src/run/help.rs`) gives one line for each record with a tag of the tiers that take the flag: 90 lines, none over 80 columns (before: 374 lines, 5 over 80). `run --help --long`, `podvm help run --long` and `podvm man run` give the whole text (411 lines, none over 80). `run --help --podvm-tier T` gives the flags of T (T is a tier above, `pvm` or `emulate`; another value exits 125).
- `system info --format '{{json .Flags}}'` gives one object for each record: `flag`, `value`, `summary`, `tiers` and `refusal`. `.Parity` does not change. For `--podvm-mem` it gives `machine: native`, `unkernel: native` and `refused` on each other tier: the unkernel tier takes `--podvm-mem` (`crate::unkernel::mem_mib`), which the Prove clause did not know.
- The drift test `run::flags_tests::each_tier_cell_agrees_with_the_refusal_checks_of_its_tier` parses an example of each record with the `--podvm-tier` of each column, in a foreground run and with `-d`, and runs the checks of `prepare` and of the tier: `cgroup::tier_rule`, `overlay::refuse_tier`, `machine::host_paths_unserved`, `windows::machine::publish_refused`, `machine::unhonoured_flags` and `sealed_unserved`, `incus_unserved` and `incus_unhonoured`, `runsc::unserved`, `unkernel::unserved`, `Opts::guest_flag_on_a_rung`, the broker rule, `initns::stays::check_rung` and `check_init`, and `lifecycle::volume::refuse_unserved` for the chroot rung. A cell `r` must be a refusal of the code in both runs; another cell must not. The inline checks of `prepare`, `machine_tier_of`, `incus_tier` and `unkernel_tier` moved into these functions with the same words and exit codes. A check that needs the host (a delegated cgroup2 subtree, a usable `/dev/ptmx`, Landlock) is no refusal of the tier. The first run of the test found 16 cells of the draft table that the code did not hold.
- `each_served_row_of_run_has_a_record_and_each_record_a_row` holds the table against the parity table; `each_help_line_fits_in_80_columns` holds each help of `run` and `create`, short, long and for each tier; `crates/podvm/tests/cli_contract.rs` `run_help_is_one_line_of_each_flag_with_its_tiers` runs the binary. On the old code that test fails with "374 lines".
- The two drifts: `exec --help` said that `exec -t` is refused in a guest of the machine tier; `exec/tty.rs` gives a Linux guest a pty and refuses a Windows guest and an incus instance. The text was wrong: it now says so. The `exec` row of the parity table now names `exec --podvm-tier=machine NAME` into a running guest (T-1750) and `exec --podvm-tier=incus NAME`. The test `exec::tty::tests::the_help_of_exec_t_agrees_with_its_refusals` holds the help against `refusal` for each target, and the row against the help.
- Found by the table, not fixed here: the runsc and unkernel tiers take `--hostname`, `--add-host`, `--ulimit`, `--security-opt`, `--label`, `--label-file` and `--podvm-volume-base` with no refusal and do not apply them (the class of T-1808); the table marks them `d`, and the long text says so. `--unsafe-host-paths` changes nothing off the userland rung (`d`). `-p` is refused on each of the eight tiers (a detached Windows guest takes it): its tag is `[none]`.
- Size (local build, no interposers, the same target directory): the stripped binary is 8,192 bytes larger (9,861,880 to 9,870,072, in steps of a page). `.text` is 6,144 bytes larger and `.eh_frame` 1,232; the text of the flags is 1,664 bytes smaller, and an alignment gap of `.rodata` takes it in this layout. With the CI figure of about 10,095,000 bytes, the release binary can pass the ceiling of 10,100,000 (C37): the lead decides a raise of 8 KiB, or a cut.
- Checks: `cargo fmt --all --check` 0; `cargo clippy --workspace --all-targets -- -D warnings` 0; `cargo test --release -p podvm --bin podvm` 844 passed, 0 failed; `cargo test --release -p podvm --test cli_contract` 5 passed.

# T-2303: The runsc and unkernel tiers take seven flags of `run` and do not apply them

**Source:** the work on T-2292 (2026-12-09), the drift test of the table of the flags
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

The runsc and unkernel tiers accept `--hostname`, `--add-host`, `--ulimit`, `--security-opt`, `--label`, `--label-file` and `--podvm-volume-base` with no refusal, and do not apply them. A user then believes that the flag holds. The table of T-2292 marks these cells `d` (degraded) and says so in the long text; this is the class of T-1808 (a flag taken in silence).

## Premise

Each tier has a function of its refusals since T-2292 (`runsc::unserved`, `unkernel::unserved`); the drift test `each_tier_cell_agrees_with_the_refusal_checks_of_its_tier` checks each cell against them.

## Approach

For each of the seven flags on each of the two tiers: apply it where the tier can (for example `--hostname` and `--add-host` in the process spec of runsc, `--label` in the record), else refuse it by name with exit 125 and one line. Change each cell to `n` or `r`, and the drift test holds it.

## Decision

-

## Prove

`podvm run --rm --podvm-tier=runsc --hostname h mirror.gcr.io/library/alpine:3.20 hostname` prints `h` or exits 125 with the line, for each flag and tier; the table has no `d` cell for these flags on runsc and unkernel; the drift test passes.

## Done

**Done (2026-12-10).** Each clause of the Prove holds on both tiers. runsc: `colab.yml` run 48339040812 (the Amended paragraph below). unkernel, on the cloud host (root, no `/dev/kvm`; `unkernel-oci` from `tools/unkernel-oci` with its npm modules in a temporary copy, `PODVM_UNKERNEL` set; podvm fetched the podos kernel and the static Node.js itself), release `podvm` 0.2.0-beta.44 of `main`: `--hostname h` prints `h` (and `/etc/hosts` has `127.0.0.1 h`), `--add-host foo:10.9.8.7` gives the line `10.9.8.7 foo` in `/etc/hosts`; `--ulimit nofile=512:512` and `--security-opt no-new-privileges` exit 125 with "--podvm-tier=unkernel takes no --ulimit or --security-opt: unkernel-oci does not set the limits or no_new_privs of the payload"; `--label a=b` and `--label-file` exit 125 with "--podvm-tier=unkernel takes no --label or --label-file: the run makes no record to hold them"; `--podvm-volume-base` exits 125 with its line. No flag is dropped. The drift test of the table passes in `cargo test`.

**Partial (2026-12-09).** Each of the 14 pairs is applied or refused by name (exit 125).
Applied on runsc: `--hostname` (`hostname` of the bundle, `/etc/hostname`
and `/etc/hosts` of the tree, `HOSTNAME`), `--add-host` (`/etc/hosts` of the
tree), `--ulimit` (`process.rlimits`), `--security-opt no-new-privileges`
(`process.noNewPrivileges`); with `--podvm-init=image` the last two are
refused, as `runsc exec` sets neither. Applied on unkernel: `--hostname`
(`spec.hostname`, which unkernel-oci sets in the VM; and the files of the
tree) and `--add-host`. Refused on runsc: `--label`, `--label-file` (no
record), `--podvm-volume-base`. Refused on unkernel: `--ulimit`,
`--security-opt` (unkernel-oci reads neither), `--label`, `--label-file`,
`--podvm-volume-base`. Code: `crates/podvm/src/runsc/applied.rs`,
`run::runsc::unserved`, `run::unkernel::unserved`. The table has `n` or `r`
in these cells; the drift test and the unit tests of the bundle hold them.
Checks: `cargo fmt --all --check` 0; `cargo clippy --workspace --all-targets -- -D warnings` 0; `cargo test --release -p podvm --bin podvm` 850 passed, 0 failed; `cargo test --release -p podvm --test cli_contract` 5 passed. A run of runsc and of unkernel-oci did not happen: this host has neither. Remaining: a run on a host with runsc and one with the unkernel runner (the Prove); this host has neither.
Checks added (2026-12-09): the runsc section of `scripts/dev/colab-like.sh` prints a PASS or FAIL line for `--hostname`, `--add-host`, `--ulimit`, `--security-opt no-new-privileges` and the refusal of `--label` (recorded only, in `colab.yml`).

**Amended (2026-12-09), the runsc half.** `colab.yml` run 48339040812 (`069eb06`, runsc in the confined container of the job): `--hostname h`, `--add-host foo:10.9.8.7`, `--ulimit nofile=512:512` and `--security-opt no-new-privileges` hold in the payload, and `--label a=b` exits 125 with its line (`runsc PASS` for each). Remaining: a run of the unkernel tier.

**Amended (2026-12-09), one writer.** The files `/etc/hostname` and `/etc/hosts` of a tree have one writer in podvm: `write_tree` in `crates/podvm/src/runsc/applied.rs`, which writes through `Root` of `pod-rootfs` (a link is replaced and never followed; no path leaves the tree) and keeps only the text of the lines. The own `unlink` and `create_new` code is gone. The namespace rung writes `/etc/hosts` in the completion of `pod-rootfs` (`net::hosts`), which `pod-rootfs` does not offer as a light entry: see the COORD `(to podcrates)` for it.

# T-2314: The findings of the seventeenth outside pass (2026-12-09, the candidate `ec2fa04e`)

**Source:** the seventeenth outside pass ([report](../docs/history/outside-pass-2026-12-09.md)); PodUtils/podvm#816
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

The pass found no P0 and no P1: two P2 findings and eight P3 findings (QA-B44-01 to QA-B44-10, the report). The help of `--pids-limit` does not say that it needs a delegated cgroup2 subtree (QA-B44-03), and `rm -f` of a container that is not there prints a line that docker does not print (QA-B44-06).

## Premise

The tester was a fresh agent with the bundle and an SSH lane to a machine of the fleet. Its other tools could still reach the host of the checkout, so the pass is blind by its brief and not by its tools. Most findings are known differences with a reason in the record.

## Approach

Fix the two faults with a row in an existing table. Record the rest with a reason. QA-B44-02 (no network namespace on the namespace rung) belongs to T-2113 (#714).

## Decision

QA-B44-04: `/tmp` is the tmpfs of the rung, so it stays writable under `--read-only`; the gap is in `docs/limits.md` (T-2108). QA-B44-07 stays open: the notes are true; their text belongs to T-1911.

## Prove

Each finding has a disposition in this entry; each fixed one has its test; `sh scripts/dev/checks.sh` passes.

## Done

**Done (2026-12-09).** The dispositions:

- QA-B44-01, not a fault: the bump of the version comes at the release.
- QA-B44-02, open under T-2113 (#714): the namespace rung opens no network namespace, so `--network none` is refused by name. The gap is now in [Limits](../docs/limits.md).
- QA-B44-03, fixed: the help of `--pids-limit` says "(cgroup2)" and that the run is refused by name where the host has no delegated subtree (`parity/flags.rs`; the drift test of the help and the manual passes).
- QA-B44-04, documented, no change (see Decision).
- QA-B44-05, documented difference: `start -a` is refused.
- QA-B44-06, fixed: `rm -f NAME` of a container that is not there exits 0 and prints nothing (docker, since 23.0); `rm` with no `-f` keeps exit 1 and its line. Test: `lifecycle_exit_of_a_missing_name_is_dockers_code_with_one_line` (two rows for `rm -f`).
- QA-B44-07, recorded (see Decision).
- QA-B44-08, by design: the lines cite the record.
- QA-B44-09, recorded: the inspect keys of podvm stay.
- QA-B44-10, not a fault of podvm: the host has no `man`; `podvm man --no-pager` works.

# T-2305: `podvm box -- CMD` and `podvm box`: a box that stays, named from the directory

**Source:** T-2272 (PodUtils/podvm#783), the first child of its plan, 2026-12-09
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

No command of podvm runs a command in a box that stays and that the directory names. A session makes a container with `podvm run -d`, gives it a name, and runs `podvm exec` in it by hand. A second worktree with the same last part of the path needs a second name.

## Premise

`podvm run -d`, `start` and `exec` keep and enter a container on each host rung and on the machine tier (T-1750: `exec` finds a guest of `run -d --podvm-tier=machine` by its name). `pod-hostprobe` of podcrates `v0.91.0` has the ladder of the rungs of a box with their grades (`pod_hostprobe::ladder`, GitHub #309, the call C1734 of podcrates). The issue names `lilco-dev/lilbox` as a reference: `contrib/hc/bin/lilbox-hc-agent` at `d93fe3c` (MIT), lines 25 to 35, makes the name `hd-SLUG-HASH` of a directory, and lines 47 to 85 make, start or take a box by its state. The issue asks that the help and a bad flag make no state.

## Approach

`crates/podvm/src/boxes.rs` and `boxes/`. The name is `box-SLUG-HASH` (`boxes/name.rs`): SLUG from the last part of the canonical path (lower case, `a-z0-9` and `-`, at most 16 bytes, `root` for none), HASH the first 6 hex digits of the SHA-256 of the path. The parse returns before podvm opens the store. The box is a container of the store: `podvm run -d --name NAME -v DIR:DIR -w DIR IMAGE sleep 2147483647`, with `--podvm-tier=machine` where the ladder of `pod-hostprobe` gives `machine/kvm` available, else with no tier flag. A box that stopped gets `podvm start`. The last step replaces the process with `podvm exec -i [-t] -w DIR NAME CMD` (or `/bin/sh`). Each step is podvm again from `/proc/self/exe`. One line on stderr names the box, `new` or `kept`, the rung of its record and its isolation grade, and the reason of `machine/kvm` where the box is on a host rung.

## Decision

podvm adds no second runtime and no second selection: the steps are the verbs `run -d`, `start` and `exec`, and the route reads `Ladder::of`. A box is the container of that name that binds DIR at DIR: the machine tier refuses `--label`, and the mounts of the record are on both kinds. A container of the name that does not bind DIR is refused with exit 125. A second `podvm box` that loses the race of `run -d` takes the box that the first made. The route never takes TCG or PVM: emulation is an opt-in of T-2312. The image is `mirror.gcr.io/library/debian:trixie-slim` until T-2308 gives the agent-box image of the pinned podos release. A directory with a `:`, a path that is not UTF-8, and `/` or a directory under `/usr`, `/etc`, `/bin`, `/sbin`, `/lib`, `/lib64`, `/proc`, `/sys` or `/dev` are refused: the bind would cover the image.

## Prove

In a clean `HOME`: `podvm box -- sh -c 'exit 7'` exits 7, a second `podvm box -- true` names the same box as `kept`, and `podvm box --help` and `podvm box` with an unknown option leave `HOME` empty. On a KVM host with QEMU ready (`podvm doctor --fetch`), the first box is on the rung `machine` with the grade `hardware_vm`. The tests `boxes::tests` and `tests/box_verb.rs` pass.

## Done

**Done (2026-12-10).** `kvm.yml` run 48432525394 (`only=init`, `4f3bd9c`, experiment 521 on a hosted runner with KVM) holds the Prove: in a new `HOME`, `podvm box -- sh -c 'exit 7'` exits 7 on the rung machine with the grade `hardware_vm`, a second `podvm box -- true` takes the kept box, and the verbs of T-2310 (`ls`, `stop`, the refusal of `exec` on a box that its user stopped, `start` with a new guest, `exec` with exit 4, `rm`) each hold, with no emulator left. `tests/box_verb.rs` holds the zero mutation of `--help` and a bad flag.

**Partial (2026-12-09).** The host rungs. The cloud host (root, no `/dev/kvm`, no QEMU), the binary of this change, `HOME` a new directory, no `PODVM_STORE`, the directory `.../work/demo repo`: `podvm box -- sh -c 'exit 7'` pulled the default image, printed `podvm box: box-demo-repo-fecdc9: new box on the rung namespace (grade cooperative_only); machine/kvm: ...no qemu-system-x86_64 on PATH...; open(/dev/kvm, O_RDWR)=ENOENT; ...` and exited 7. `podvm box -- sh -c 'pwd; cat /etc/debian_version'` printed `kept box`, the directory and `13.8`, exit 0; `podvm ps -a` listed one container, `box-demo-repo-fecdc9`, and `fecdc9` is the first 6 hex digits of `sha256sum` of the path. After `podvm stop`, `podvm box -- true` started the box again (exit 0). `podvm box` with the script `echo in-shell $(pwd); exit 3` on stdin exited 3. In a second clean `HOME`, `podvm box --help` (0), `--bogus` (125) and `--name` with no value (125) left the directory empty (`find`). After `podvm rm -f` no process of the box stayed. `boxes::tests` (6 tables) and `tests/box_verb.rs` (the zero-mutation table of 9 cases and the kept box on an image of the host's programs) pass. Remaining: the machine tier on a KVM host (the KVM run of the Prove). The KVM run is `experiments/521-box-kvm.sh`, the job `init` of `kvm.yml` (`only=init`).

**Partial (2026-12-09), the run of experiment 521.** `kvm.yml` run 48419480357 (`only=init`, on `fba6bb33`, a hosted runner with KVM) passed clauses 1 to 5 and 7: the first box is on the rung `machine` with the grade `hardware_vm`, and the second is `kept`. Two faults. (1) The kept box said `grade -`: `rung::banner` took the grade of a machine box from the ladder of a new box only, as the word `machine` of the record names no accelerator. Fix: the keeper of a guest writes the isolation grade of its accelerator into the record of the machine (`grade` of `podvm_windows::machines::Record`, from `machine::detach::note_vm`, before the boot), and `rung::grade` gives the grade of a new box and of a kept box from the record (the table of `the_route_and_the_line_come_from_the_ladder`, with the row of the kept box of clause 3). (2) Clause 6: `podvm box start` exited 125, because `podvm start` refuses a stopped Linux guest (`windows/machine/life.rs`, `start_if`: "whose disk is the image", T-1750). The decision: a restart of a guest of `run -d` keeps nothing but the spec, as its root is the image under a layer that ended with the guest, and the record of the machine does not hold the whole spec (the environment, the user, the flags); the record of the box does (the directory and the image). So `keep::ready` removes a stopped machine box with `podvm rm -f` and makes a new guest with `run -d` (`keep::again`), with one line that says so, under the lock of the box; `podvm start` keeps its refusal. Local evidence (the cloud host, no `/dev/kvm`, TCG, the release build of this change, a clean `HOME`): a guest of `run -d --podvm-tier=machine` with the name and the bind of the box of a directory; `podvm box -- sh -c 'cat /etc/debian_version; exit 3'` printed `kept box on the rung machine (grade emulated_vm)`, `13.8` and exited 3; after `podvm box stop`, `podvm start NAME` exited 125 with the line of T-1750 (the fault of clause 6), `podvm box start` printed the line of the new guest and exited 0 (the route of this host, no KVM, gave the rung `namespace`), and `podvm box exec -- sh -c 'exit 4'` exited 4; after `podvm box rm`, `podvm ps -a` had no row and no emulator stayed. Remaining: experiment 521 under KVM (`kvm.yml`, `only=init`).

# T-2306: The store of a box: the record of its spec, its state and its data

**Source:** T-2272 (PodUtils/podvm#783, requirement 4), 2026-12-09
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** partial

## Problem

A box of T-2305 is only a container of the store. podvm keeps no record of what the box is: its rung, its image or podos set, its CPUs, its memory, its mounts, its ports and its setup. A box that a user stopped and a box that a timer stopped look the same, and a rebuild cannot keep the resources. A signal during the first `podvm box` can leave a part of a box.

## Premise

The issue asks for a record of the resolved spec (`cpus`, `memory`, `rung`, `set_digest`, `mounts`, `ports`, `setup`), a `stopped_reason` (`user`, `idle`, `ttl`), persistent ext4 disks for `~/.cargo`, `target/` and the home (PodUtils/podvm#712, T-2110), and a provision that removes each part on an abort. podcrates `v0.91.0` has `pod_core::provision::Provision` (`start`, `make`, `commit`; the call C1663 of podcrates): it removes each resource on an error, a drop, a panic, SIGINT, SIGTERM and SIGHUP. The comment of 2026-12-07 on #712 asks for named errors on a second writer, a wrong owner, and a full disk, and for keep and drop decisions that are explicit.

## Approach

One versioned record for each box under the store (`boxes/NAME.json`, schema 1), written under a lock with a rename. The record holds the spec of the box and `stopped_reason`. The make of a box runs in a `Provision`: the container or guest, the disks and the record are its resources, and the record is the commit. `rm --keep-data` keeps the disks; `volumes` lists a disk with no box. Take `Provision` from podcrates; ask podcrates for an extension before a second copy.

## Decision

The record holds what a box has now: `schema`, `name`, `dir`, `image`, `rung` (the rung of the container record after the last entry), `mounts` (the one bind `DIR:DIR`), `created` and `stopped_reason`. `cpus`, `memory`, `set_digest`, `ports` and `setup` come with the work that gives them a value (T-2309, T-2308, T-2310), not as an empty field. podvm reads a record only where it is a regular file of this user that others cannot read (`pod_core::files::read_private_up_to`, at most 64 KiB); each other schema, a field of the wrong kind and a name that is not the name of the file are refused by name. The lock of a box (`locks/box-NAME.lock`, `pod_core::lock::FileLock`, a wait of at most 600 s with one line) is held across each read, change and write of the box and its record, so a second `podvm box` in the same directory waits and then takes the box that the first made; the race branch of T-2305 is gone. Under that lock the store has no container of the name before `run -d`, so the undo step of the provision (`podvm rm -f NAME`) removes only the box that this make made. A box of T-2305 with no record gets one at its next entry. A `podvm stop NAME` outside `podvm box` leaves `stopped_reason` null, and the box starts again at the next entry.

The data of a box (2026-12-10, from PodUtils/podvm#783 and the comment of 2026-12-07 on #712; `boxes/data.rs`). `box.persist` of `.podvm.toml` names the paths that stay apart from the container or the guest; the default is `["~"]`, the home `/root` (`podvm box exec` takes no `--user`, so each command runs as root). Each path under `~` is one part with a key from its path (`~` is `home`, `~/.cargo` is `home_.cargo`); `~/.cargo` is inside the default part, so a box needs no second disk for it. A path under the directory of the box (`target`) gets no part, with one line: the directory is on the host and stays, and on the machine tier the 9p mount of the directory comes after the data disks and would cover a disk under it (the bind-submounts of #712 are a gap of T-2110). A part of the home under the directory (a directory at `/root`) gets no part for the same reason. One disk for each part, not one disk with subdirectories: `--disk` of T-2110 mounts a disk at one path and has no bind-submount yet. The parts are in the store under `box-data/NAME/`, from the name of the box, so `rm --keep-data` needs no index and the next make of the name takes them: on the machine route a data disk `KEY.img` of `disks::create` (no `mkfs`, no mount on the host), attached with `--disk FILE:PATH`; on a host route a directory `KEY` (mode 0700), bound with `-v`. The words of the data come before the bind of the directory in `run -d`, so the directory goes over a part. The size of a new disk is `box.persist_size` (the rule of `disk create --size`), else 8 GiB and at most a quarter of the free space of the host for all the new disks (at least 64 MiB); a disk is sparse. A new part starts empty and hides what the image has at its path (no copy-up). The record has schema 5: `persist`, `persist_size` and `data` (`dir`, `disk` or null); a record of schema 1 to 4 has no data. Each new part is a resource of the provision, so an error or a signal of the make removes it, and a part that is there stays. The named errors, each one line and exit 125: a full disk (`no space left for the data of the box NAME in DIR: N new disk(s) of SIZE bytes need NEED bytes, and the host has FREE bytes free`), a wrong owner (`its owner is the uid U, and the caller is the uid E; podvm takes no data of another user`), a mode that lets others write, a link, and data of the other kind (`the store keeps the data KEY of the box NAME as a dir ..., and this make takes the machine route, which needs a disk`). podvm never mounts a disk on the host. On a host route with `box.mounts` (`--podvm-volume-base`), the binds of the store are not under the base, so the box gets no data, with one line.

## Prove

`podvm box rebuild` keeps `cpus`, `memory`, the mounts and the disks; a SIGINT during the first `podvm box` leaves no container, guest, disk or record (`podvm ps -a` and the store); a record of an unknown schema is refused by name; a table test pins the record.

## Done

**Partial (2026-12-09).** The record and the provision. `crates/podvm/src/boxes/record.rs` keeps `boxes/NAME.json` under the root of the store (schema 1, mode 0600, one atomic replace of `pod_core::files::replace`); `boxes/keep.rs` makes a new box in a `pod_core::provision::Provision`: the container or guest of `run -d` and the record are its resources, and the record is written last, before the commit. A box that is in the store with a record and no container is made again from the record (`podvm box start`). The cloud host (root, no `/dev/kvm`), a clean `HOME`: `podvm box --image mirror.gcr.io/library/python:3.12-slim -- true` with SIGINT to its process group 2 s into the pull: `run -d` ended with 130, the process ended by SIGINT, and `podvm ps -a` and `boxes/` had no part of the box. After `podvm rm -f` of a box, `podvm box ls` showed it as `missing`, and `podvm box start NAME` made it again from its record (the image `busybox:1.36` of the record, the directory of the record). The table test `the_record_of_a_box_reads_back_and_refuses_what_it_does_not_know` (each `stopped_reason`, and 9 changes of a good record: schema 2, a schema that is text, an unknown reason, a reason that is no text, no image, a relative directory, another mount, another name, no JSON) passes. Remaining: the disks of `~/.cargo`, `target/` and the home (T-2110) and `rm --keep-data`, `volumes`, `rebuild` (T-2310), the fields `cpus`, `memory`, `set_digest`, `ports` and `setup`, and the named errors of a full disk and a wrong owner of #712.

**Partial (2026-12-10), the data of a box.** `crates/podvm/src/boxes/data.rs` (the parts, the size, the owner, the make in the provision), `boxes/verbs_data.rs` (`rm [--keep-data]`, `volumes`, `rebuild`, T-2310), `record.rs` (schema 5), `config.rs` (`box.persist`, `box.persist_size`); the Decision has each choice. Evidence (the cloud host, root, no `/dev/kvm`, the release build of this change, a temporary `HOME`, `mirror.gcr.io/library/alpine:3.20`): on the namespace rung, `podvm box -- sh -c 'echo kept > /root/f; ...'` printed `the data of box-demo-b081d2 (dir): home at /root (new)` and `kept` (exit 0, 2.7 s with the pull); `box volumes` listed `home  /root  dir  -  5 B` with its source; `box rm --keep-data` (0), then `box ls` had no row and `box volumes` gave the path `-`; a new `podvm box -- cat /root/f` printed `home at /root (kept)` and `kept` (0); `box stat` gave `"schema": 5` and `"data": "dir"`; `box rebuild --image mirror.gcr.io/library/alpine:3.19` (0, 2.7 s), then `cat /etc/alpine-release; cat /root/f` printed `3.19.9`, `kept`, `two`; with the owner of the part set to uid 1234, `box rebuild` exited 125 with `its owner is the uid 1234, and the caller is the uid 0; podvm takes no data of another user`, with mode 0777 125 with `its mode 777 lets other users write it`, and after `chmod 0700` 0; `box rm` (0) removed `box-data/box-demo-b081d2`, and `box volumes` printed the header only; `box rm` of a name with data and no record (after `rm --keep-data`) removed the data. SIGINT to the process group of the first `podvm box` 2 s into a pull of `python:3.12-slim`: exit 130, no record, no container, and `box-data/` empty. The machine route (`--kernel own --allow-emulation`, TCG, the store QEMU 11.1.3): with `box.persist_size = "100g"`, `podvm box` exited 125 in 2.8 s with `no space left for the data of the box box-full-ab6be3 in .../box-data/box-full-ab6be3: 1 new disk(s) of 107374182400 bytes need 107374182400 bytes, and the host has 43905130496 bytes free`, and made no box and no disk; `podvm box -- sh -c 'echo kept > /root/f; mount | grep " /root "; cat /root/f'` printed `the data of box-vm-36a816 (disk): home at /root (new)`, `/dev/vdb on /root type ext4 (rw,relatime)` and `kept` (7.8 s); `box rm --keep-data` (0.2 s); a new `podvm box -- cat /root/f` printed `(kept)` and `kept` (4.2 s); in a second run `box volumes` listed `home  /root  disk  8.00 GiB  600.0 KiB`, `box rebuild --image mirror.gcr.io/library/alpine:3.19` (2.8 s) kept the size line `3 CPUs, 11423 MiB` of the record, and `box exec` printed `3.19.9` and the line that the box before the rebuild wrote; `box rm` removed the disk. No emulator stayed (`pgrep -a qemu`). In that second run the first `podvm box` after the fetch of QEMU exited 125 with `podvm exec: the exec port of the guest (...): No such file or directory (TODO/machine.md T-1750)`, and its guest left `/tmp/podvm-guest-HASH.chd` and `.err` (removed by hand); the third run did not repeat it. Tests: `the_parts_of_the_data_of_a_box_follow_its_persist` (15 cases), `a_new_disk_takes_its_size_or_names_the_free_bytes` (11), `a_part_of_the_data_that_is_not_the_callers_is_refused` (10), `the_data_of_a_box_is_made_kept_listed_and_removed` (a scratch store: dirs and disks, a second make takes them, the other kind is refused, a guard with no commit removes only what it made), the record table with 7 more changes and a full spec with `persist`, the `.podvm.toml` table with 6 more refusals. Remaining: the fields `set_digest`, `ports` and `setup`; `rebuild` that keeps the mounts shown on a box with `box.mounts` (the record gives them; no run yet); a SIGINT during the make of a disk on the machine route (the same provision; no run); a copy-up of the files of the image into a new part; the exec race of the first guest after a fetch (T-1750; T-2320 fixed it).

# T-2307: The rung of a box and its isolation grade: each rung, `--trust` and exit 79

**Source:** T-2272 (PodUtils/podvm#783, requirement 2), 2026-12-09
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** partial

## Problem

A box of T-2305 takes `machine/kvm` or the rung that `podvm run` takes. It does not look for incus, runsc or User Mode Linux, and it does not refuse a weak rung for an untrusted repository. `podvm doctor --json` (T-2273) has its own table of the rungs and does not say which rung a box takes.

## Premise

`pod_hostprobe::ladder` (podcrates `v0.91.0`) assesses each rung with a grade (`hardware_vm` to `cooperative_only`), a reason and a fix, and `Ladder::select` takes the first available rung at or above a minimum grade. T-2305 reads it with incus, runsc and UML as not probed. The issue asks for exit 79 where `--trust untrusted` or `.podvm.toml` (T-2274) asks for a strong grade on a `cooperative_only` rung, unless `--allow-degraded`. The comment of 2026-12-07 says: keep the grade, the trust and the transport independent, and do not degrade the kernel, the ingress or the trust to find a rung.

## Approach

Fill `Found` for incus, runsc and UML from the probes that `doctor` already runs. Map each rung of the ladder to the flags of `run -d` that enter it. Give `doctor --json` and `podvm box` one selection: `doctor` names the rung of the box. Add `--trust` and `--allow-degraded` to the rows of `box`; a refusal names each rung with its grade and its reason, exit 79.

## Decision

`--trust` takes `trusted` (the default, the behaviour of T-2305) and `untrusted`; `box.trust` of `.podvm.toml` gives it too, and the flag goes over the file. `untrusted` asks for the grade `isolated_container` or stronger, so it never takes `cooperative_only`. A box takes the first rung in the order of the rank that is available, that it can drive, and whose grade meets the trust (`boxes/select.rs`, `choose`). It drives `machine/kvm` (`--podvm-tier=machine`) and the rungs of `run` (namespace, chroot, userland: no tier flag). It does not take TCG or PVM (T-2312 admits TCG with `--allow-emulation`; PVM has no route of a box yet), runsc (`run -d` refuses `--podvm-tier=runsc`: a foreground run only, T-1729), incus (the verbs of a box do not reach an instance of incus yet) or UML (podvm has no launcher); each has its reason in a refusal. podvm never takes a weaker kernel, an emulated guest or a weaker trust to find a rung. Where no rung meets the trust, the box exits 79 (`EXIT_BELOW_TRUST` of `podvm_probe::exit`, the case `below-trust`) with one line for each rung at or above the minimum, its grade and its reason, before the store opens, so no file is made; `--allow-degraded` takes the strongest rung that a box drives, with one line that names the gap. A kept box whose grade is below the trust of the call exits 79 too, before a start. The record has schema 3 (`trust`, `allow_degraded`); a record of schema 1 or 2 is trusted. The facts of incus and runsc for the ladder are the rows of `doctor` (`rungs::incus_row`, `rungs::runsc_row`, `Row::found`: a row that is not tested is not available), so `doctor` and `box` read one ladder (`boxes/rung.rs`, `ladder`, `Outside`).

## Prove

A table test of the selection (the facts, the minimum, the rung or the refusal); on the cloud host `podvm box --trust untrusted -- true` exits 79 with the reason of each stronger rung; `podvm doctor --json` and the line of `podvm box` name the same rung.

## Done

**Partial (2026-12-10).** The selection, the trust and exit 79. `podvm doctor` gives one line for each trust (`box trusted:`, `box untrusted:`) and the key `box` of `--json` (trust, rung, grade, flags, refusal), from `select::answers` on the ladder of its own rows; `podvm box` takes its rung from `select::choose` on the same ladder. The parse takes `--trust` and `--allow-degraded` (a row of `parity::TABLE`, the usage and the manual), and `.podvm.toml` takes `box.trust`. Exit 79 is in the exit table (`system info --format '{{json .ExitCodes}}'`), in the manual (GLOBAL) and in the codes of `tests/cli_contract.rs`. Tests: `the_rung_of_a_box_meets_its_trust_or_the_box_is_refused` (11 cases: the facts, the trust, `--allow-degraded`, the rung or the refusal with its lines, and the lines of `doctor`), `a_kept_box_below_the_trust_of_the_call_is_refused` (7 cases), the parse table with the new flags, the record table with `trust` and `allow_degraded`, the `.podvm.toml` table with `box.trust`, `the_json_document_and_the_text_come_from_one_table` with the key `box`, the zero-mutation table of `tests/box_verb.rs` with 4 more cases, and a kept box of the grade `cooperative_only` that exits 79 under `--trust untrusted` and runs with `--allow-degraded`. Evidence (the cloud host, root, no `/dev/kvm`, no QEMU, the release build of this change, a new `HOME` and `TMPDIR`): `podvm box --trust untrusted -- true` exited 79 with one line for each of machine/kvm, machine/pvm, tcg, incus, runsc and uml, each with its grade and reason, and `HOME` and `TMPDIR` stayed empty; `podvm doctor --json` gave `box` trusted `namespace` (`cooperative_only`, no flags) and untrusted refused with the same six reasons, and the text gave the same two lines; `podvm box -- true` then printed `new box on the rung namespace (grade cooperative_only)`; `--trust untrusted` on that kept box exited 79, and `--trust untrusted --allow-degraded` exited 0 with the line of the gap; a `.podvm.toml` with `trust = "untrusted"` exited 79 and made no box, and `--allow-degraded` there made a box whose record has schema 3, `trust` untrusted and `allow_degraded` true; `podvm box rm` removed each box, and no process stayed. Remaining: incus as a route of a box (`run -d --podvm-tier=incus`, and `exec`, `stop`, `start`, `rm`, `logs` and `cp` of a box with `--podvm-tier incus`); runsc where `run -d` takes it; the run on a KVM host (both trusts take `machine/kvm`).

**Amended (2026-12-10), the KVM run.** On a fleet machine (Debian 13, kernel 6.12, AMD EPYC 7663, KVM; request #822) at `5c1cb4c`, as uid 1000 with a release `podvm`, a fresh `HOME` and `podvm doctor --fetch` first: the 8 `box` objects of `podvm doctor --json` (each trust, kernel policy and emulation) name `machine/kvm`, grade `hardware_vm`, flags `["--podvm-tier=machine"]`; `podvm box --trust untrusted -- true` exits 0 with "new box on the rung machine (grade hardware_vm)", and `--trust trusted` takes the same rung. Remaining: incus and runsc as routes of a box.

# T-2308: The podos set of a box: fetch, check and cache one pinned set

**Source:** T-2272 (PodUtils/podvm#783, requirement 3), 2026-12-09
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

A box of T-2305 runs a Debian image of a registry, not the agent-box image of podos. A session that wants the podos kernel and the agent-box image of one release fetches, checks and loads each file by hand (podcrates `docs/hosted-sessions.md`).

## Premise

The service `podos-kernels` of `pod-services` (podcrates `v0.91.0`, the call C1725 of podcrates) pins the native kernels and the agent-box images of one release (OCI archive, EROFS, zstd ext4; amd64 and arm64), each with `NAME-sha256` and `NAME-bytes`, and `SHA256SUMS` with a keyless signature. The machine tier fetches its kernel with `pod_guest::fetch::store` (`machine/guest/kernel_podos.rs`: a lock, a resume by `Range`, a bound of the length, the SHA-256 before the name). PodUtils/podos#22 adds one digest of a set, and PodUtils/podcrates#308 asks for `pod-release` sets and the overlay of `pod-oci`. The comment of 2026-12-07 asks for one immutable set and for a verified offline bundle with no dial.

## Approach

Resolve the set of the pinned release from `podos-kernels`. Fetch each file of the set for this architecture with `pod_guest::fetch::store`, check it against its pin and against `SHA256SUMS`, and load the OCI archive once (`podvm load`), keyed by the digest of the set. A directory of the files of a set (`--bundle DIR`) is the offline route: podvm checks each file and dials nothing. `DEFAULT_IMAGE` of `boxes.rs` becomes the agent-box image of the set.

## Decision

-

## Prove

In a clean `HOME` on the cloud host, `podvm box -- cat /etc/os-release` runs in the agent-box image of the pinned release; a file with one changed byte is refused by name; with a dead proxy and `--bundle DIR`, `podvm box -- true` exits 0.

## Done

**Done (2026-12-10).** The set of a box is `SHA256SUMS` and `agent-box-ARCH.oci.tar` of the release that `podos-kernels` of `pod-services` pins (`podos-20261208-22f8048`; amd64 and arm64), each by its SHA-256 and its length (`boxes/podos_check.rs`, `Set::pinned` over `kernel_podos::pin`; no second table). Its key is `pod_release::manifest::set_digest` of the archive. `DEFAULT_IMAGE` is `agent-box:debian13`, the `org.opencontainers.image.ref.name` of the pinned archive; a flag or `[os] image` of `.podvm.toml` still wins. Before `run -d` of a box of that image, `boxes/podos.rs` `ready` (under the lock `podos-set/.lock` of the store, at most 600 s): where the marker `podos-set/loaded-DIGEST` names the manifest that the store has under the name, nothing loads and nothing dials; else each file goes to `podos-set/RELEASE/` with `pod_guest::fetch::store` (a lock, a resume by `Range`, the pinned length as the ceiling, the SHA-256 before the name), the directory is checked (`podos_check::check`: `SHA256SUMS` against its pin, the line of the archive in it against the pin of the archive with `pod_release::Sums`, each file by length and SHA-256), the archive loads with `podvm_image::layout::load` (the code of `podvm load`), the store must have the name at the manifest of the load, the marker is written, and the fetched files go. `--bundle DIR` is the offline route: the same check of DIR, no dial, and a load only where the store does not have the set. Each failure is one line and exit 125 before the box is made: a missing file, a file that is not a regular file, a length or a SHA-256 that is not the pin (the file, the pinned and the found value), a `SHA256SUMS` that does not agree with the pin, a release that does not answer (with the fix `--bundle DIR` or `--image IMAGE`), and an archive that loads under another name. The parity row `box --image, --bundle`, the help and the parse table (`--bundle DIR`, `--bundle=`, `--bundle`) agree; experiment 521 gives `--image mirror.gcr.io/library/debian:trixie-slim`, so its KVM clauses keep their image. The table test `the_check_of_a_podos_set_refuses_each_fault_by_the_name_of_the_file` (9 cases: good, one changed byte, one more byte, a missing archive, a missing `SHA256SUMS`, a directory in place of the archive, a `SHA256SUMS` that disagrees with the pin, one that names no archive, a changed `SHA256SUMS`; fixture files, no download) and `the_pinned_set_has_sha256sums_and_the_archive_of_this_architecture` pass. Evidence (the cloud host, root, no `/dev/kvm`, the release build of this change, a new `HOME` for each step, `PODVM_STORE` unset): `podvm box -- cat /etc/os-release` fetched `SHA256SUMS` and the archive (580 MiB), loaded `agent-box:debian13` (`sha256:1a9d128ba648…`), printed `Debian GNU/Linux 13 (trixie)` and exited 0 on the rung namespace; a second box `--name b2` in that `HOME` with `HTTPS_PROXY=http://127.0.0.1:9` loaded nothing, dialed nothing, and printed `uid=1000(agent)` and `/usr/local/bin/rustc`; a copy of the set with one changed byte of the archive exited 125 with `the file …/agent-box-amd64.oci.tar of the podos set is not its pin: the pinned SHA-256 is b9673a19…, and the found SHA-256 is b52098b8…`, and made no box and no record; with the dead proxy and `--bundle DIR` of the good set, `podvm box -- true` loaded the set and exited 0; a bundle with no `SHA256SUMS` exited 125 with `… SHA256SUMS of the podos set is missing`; with the dead proxy and no bundle, the box exited 125 in 0.14 s with the line of the proxy and the fix. `podvm box rm` removed each box; no process and no `/tmp` directory of the runs stayed. The machine tier fetches its own kernel: `--bundle` gives the image, not that kernel. The `set_digest` field of the record is T-2306's; `[box] bundle` of `.podvm.toml` is not taken (`--bundle` only).

# T-2309: The size of a box from the host: CPUs, memory and the guards of the host

**Source:** T-2272 (PodUtils/podvm#783, requirement 4), 2026-12-09
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** partial

## Problem

A box of T-2305 on the machine tier takes the default memory and CPUs of `run`. A session sizes a guest by hand from `nproc` and the free memory, and a guest that is too large for the host can start the OOM killer of the host.

## Premise

The issue asks for the CPUs from `nproc` and 75% of the available memory, with a ceiling from `[caps]` of `~/.config/podvm/config.toml`, a check of the memory floor, the swap file, zswap and earlyoom (PodUtils/podvm#716), and one vCPU for a small utility box (the measure of `vps-setup`: a cross-vCPU IPI of 82.9 us against 10.7 us). podcrates `v0.91.0` has the parsers of a size with a fraction and of a span of time (`pod_core::number`, `Kind::Grained` and `Kind::Span`; the call C1663 of podcrates).

## Approach

One pure function from the facts of the host (CPUs, `MemAvailable`, swap, the caps of the user) to the size of a new box, with a table test. Give the size to `run -d` as `--cpus` and `-m` (or `--podvm-mem`), and write it in the record of T-2306. The line of the box names the size and its source.

## Decision

2026-12-10: `[caps]` of the user's `config.toml` clamps the size with one line and does not refuse it (PodUtils/podvm#785, requirement 2); the clamp comes after `decide` and goes over each flag and file. A cap under the least size of a guest (1 vCPU, 256 MiB) is refused with one line (T-2274, Decision).

## Prove

The table test of the size (each fact, the caps, a host below the floor); on a KVM host the line of a new box names the CPUs and the memory, and `podvm inspect` of the guest gives the same values.

## Done

**Partial (2026-12-10).** `crates/podvm/src/boxes/size.rs`: one pure function `decide` from the facts of the host to the size of a new box, and the readers `Facts::read`. CPUs are three quarters of the CPUs that the process may use (`available_parallelism`, which reads the affinity and the cgroup quota), at least one, at most 64 for a guest. Memory is three quarters of the least of `MemAvailable` and the room under `memory.max` less `memory.current` of the cgroup of the caller and of each parent, rounded down to MiB; a guest gets at least 512 MiB, a native tier at least 128 MiB, and where the host leaves less than the floor the box has no size and says so. A value from a flag or from `.podvm.toml` is kept; only a missing one is sized. A native rung without a delegated cgroup2 subtree passes no limit (`run` refuses one there) and prints one line. The size is written in the record (`memory`, `cpus_milli`), so `start` and `rebuild` of the box keep it, and the banner ends with `; size 3 CPUs, 1024 MiB`. The machine route now gives `--podvm-mem` and `--podvm-cpus` (whole vCPUs, rounded up); before, a limit of the spec became `--memory`, which the machine tier refuses. The table test `the_size_comes_from_the_host_and_its_guards` (15 cases and the native cases) pins the rule. On the cloud host (root, namespace rung, no delegated cgroup2 subtree, no KVM), `podvm box -- true` in a new directory printed `no size: this rung holds --memory and --cpus only in a delegated cgroup2 subtree ...` and exit 0, and the box was removed. Remaining: the check of swap, zswap and earlyoom (PodUtils/podvm#716), one vCPU for a utility box, and the run on a KVM host (`podvm inspect` of the guest).

**Amended (2026-12-10), the KVM run.** On a fleet machine (Debian 13, kernel 6.12, AMD EPYC 7663, KVM; request #822) at `5c1cb4c`, as uid 1000 with a release `podvm`, a fresh `HOME` and `podvm doctor --fetch` first (4 CPUs, 12 GiB): a new box on `machine/kvm` prints "size 3 CPUs, 8438 MiB", and in the guest `nproc` gives 3 and `MemTotal` 8 364 336 kB (8168 MiB: the guest kernel keeps about 270 MiB). `podvm inspect` of the box shows no CPU count and no memory (its `HostConfig` has only `Binds` and `Tmpfs`), so the clause of `inspect` does not hold yet. Remaining: `inspect` of the size of a guest, and the items above.

**Amended (2026-12-10), `inspect` of a guest.** The keeper of a guest writes the `-m` and the `-smp` of the emulator into the record of the machine before the boot (`machine::detach::note_size`, also on the path of a saved state); the record has `cpus` beside `memory_mib`, and a Windows or DOS machine writes its 2 vCPUs. `podvm inspect` of a guest gives docker's `HostConfig.Memory` (bytes) and `HostConfig.NanoCpus`, in the document and in `--format`; a container record keeps no size, so both are null there. The table `inspect_of_a_guest_gives_its_memory_and_cpus` pins it. On a fleet machine with KVM (request #824, under T-2317), a new box on `machine/kvm` printed "size 3 CPUs, 8436 MiB", the guest gave `nproc` 3, and `podvm inspect` gave `"Memory":8845787136,"NanoCpus":3000000000` (8436 MiB, 3 CPUs); `--format '{{.HostConfig.Memory}} {{.HostConfig.NanoCpus}}'` printed `8845787136 3000000000`. The clause of `inspect` holds. Remaining: the check of swap, zswap and earlyoom (PodUtils/podvm#716), and one vCPU for a utility box.

**Partial (2026-12-10), `[caps]`.** `boxes/caps.rs`: `clamp` takes the size of `decide` (or of a flag or a file) and the caps of the user's `config.toml` (T-2274, `boxes/user.rs`) and gives the clamped size and one line for each clamp; `size::sized` calls it, so the record and the banner hold the clamped size. The table test `the_caps_of_the_user_clamp_each_size` (12 cases: no caps, both above, both under, a cap of a guest rounded down to whole vCPUs, a cap under 1 vCPU and under 256 MiB refused, no size takes the cap, the default of a guest under a large cap, the fraction of a native cap, a native cap under 256 MiB, a rung with no delegated cgroup2 subtree) passes. Evidence (the cloud host, TCG with `--kernel own --allow-emulation`, a `config.toml` with `max_cpus = 1` and `max_memory = "256m"`): the two clamp lines and the banner `size 1 CPUs, 256 MiB`, and `nproc` 1 and `MemTotal` 207100 kB in the guest (T-2274). Remaining: the check of swap, zswap and earlyoom (PodUtils/podvm#716), one vCPU for a utility box, and the run on a KVM host (`podvm inspect` of the guest).


# T-2310: The verbs of a box: up, new, attach, exec, ls, stop, start, rm and the rest

**Source:** T-2272 (PodUtils/podvm#783, requirements 1, 4 and 5), 2026-12-09
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** partial

## Problem

`podvm box` of T-2305 has no verbs. A user stops or removes a box with `podvm stop` and `podvm rm -f`, and lists boxes with `podvm ps`, among the other containers. The issue asks for `up`, `new`, `attach`, `ssh`, `exec`, `ls`, `stat`, `logs`, `url`, `stop`, `start`, `restart`, `rm [--keep-data]`, `cp`, `expose`, `fork`, `rebuild`, `provision`, `volumes` and `gc`, with a positional NAME or `--name`.

## Premise

T-2305 refuses a word before `--` with exit 1, so a verb can come with no change of meaning. The issue asks: `exec`, `attach` and `cp` start a box that an idle timer stopped, and refuse a box that the user stopped, with the line `start it with: podvm box start NAME`; `fork` removes the network, SSH and tailnet identity in the copy and never logs out the parent; `expose` and `url` use `--podvm-expose` of PodUtils/podvm#713 and the rewrite of a loopback URL of `pod-core` (the call C1663 of podcrates). The comment of 2026-12-07 asks to keep a reboot of the guest (PodUtils/podvm#786) apart from stop and start.

## Approach

Each verb is a row of the parity table under `box` and an arm of the parse; each one is a call of the verbs of podvm, as in T-2305. The record of T-2306 gives `stopped_reason`. The zero-mutation test of T-2305 takes each verb with `--help` and a bad flag. `ls` reads the records of the boxes, not the table of containers.

## Decision

A verb is the first word after `box`; each verb takes NAME as an operand or as `--name NAME`, and NAME is the box of the current directory where none is given. `exec` takes the command after `--` only, so a NAME and a command cannot be read as each other. `podvm box -- COMMAND` is `exec` of the box of the directory: it also refuses a box that `podvm box stop` stopped (exit 125, the line of the issue). `rm` removes a box that runs, with no `-f`: a box is removed by name, and its directory stays. `rm --keep-data` waits for the disks of T-2306: with no disk, the flag would change nothing.

## Prove

`tests/cli_contract.rs` and `tests/box_verb.rs` cover each verb of the box; `podvm box stop NAME` then `podvm box exec NAME -- true` exits non-zero with the line `start it with: podvm box start NAME`; `podvm box ls` lists only boxes.

## Done

**Partial (2026-12-09).** The verbs `ls`, `exec`, `stop`, `start` and `rm` (`crates/podvm/src/boxes/verbs.rs`): a row of each under `box ls`, `box exec`, `box stop`, `box start` and `box rm`, and a usage of each that the help and the manual print (`man.rs` reaches a subverb by its words). Each one reads the record of T-2306 and calls the verbs of podvm (`stop`, `start`, `exec`, `rm -f`) from `/proc/self/exe`; `ls` reads the records, not the table of containers. The cloud host (root, no `/dev/kvm`), a clean `HOME`, the directory `.../work/demo`: `podvm box -- true` made `box-demo-4c2c8b` (exit 0); `podvm box ls` listed it as `running` on the rung `namespace`; `podvm box stop` printed the name (exit 0) and `ls` gave `stopped (user)`; `podvm box exec -- true` and `podvm box -- true` each exited 125 with `podvm box: the box box-demo-4c2c8b was stopped with podvm box stop; start it with: podvm box start box-demo-4c2c8b`; `podvm box start` exited 0; `podvm box exec -- sh -c 'exit 4'` exited 4; after `podvm stop` outside the box, `podvm box exec -- cat /etc/debian_version` started it and printed `13.8`; `podvm box rm` of each box exited 0, `podvm box ls` printed the header only and `podvm ps -a` no row, and no process of podvm stayed. In a second clean `HOME`, `--help` (0) and `--bogus` (125) of each verb left the directory as it was (`find`). The tables `the_parse_of_each_verb_takes_its_rows_and_refuses_the_rest` (31 cases), `the_verbs_of_the_parse_are_the_rows_of_box`, `the_table_of_ls_aligns_each_column`, the zero-mutation table of `tests/box_verb.rs` (21 cases) and `the_verbs_of_a_box_follow_its_record` pass. Remaining: `up`, `new`, `attach`, `ssh`, `stat`, `logs`, `url`, `restart`, `rm --keep-data`, `cp`, `expose`, `fork`, `rebuild`, `provision`, `volumes`, `gc`, and the idle and TTL timers that write `stopped_reason` `idle` and `ttl`.

**Partial (2026-12-10), `logs`, `restart` and `cp`.** `crates/podvm/src/boxes/verbs_more.rs`: `podvm box logs [NAME] [-f] [--tail N]` hands over to `podvm logs NAME` (the terminal and signals are its own; a stopped box has its log), `podvm box restart [NAME]` stops a box that runs (`podvm stop`) and starts it with the path of `box start` (the reason of the stop is cleared), and `podvm box cp [--name NAME] [-r] SRC DST` takes one side as `NAME:PATH` or `:PATH` (a word with a slash before its first colon is a host path), makes the box ready as `exec` does (a box that its user stopped is refused with exit 125 and `start it with: podvm box start NAME`; a box that stopped by itself starts), then hands over to `podvm cp`. A row of each and of its flags is in the parity table under `box`; the help and the manual come from the same usage strings. The cloud host (root, namespace rung, clean `HOME`): `podvm box -- sh -c 'echo hi'` (0), `box logs` (0), `box logs --tail 1` (0), `box cp :/etc/os-release ./x` and `box cp ./x :/tmp/y` (0; `/etc/os-release` is a symbolic link in the image, and `podvm cp` copies a link as a link), `box restart` (0) then `box exec -- true` (0), `box stop` then `box cp :/etc/hostname ./h` (125 with the line of the issue), `box restart` (0) then `box exec -- true` (0), `box rm` (0), and no box or process stayed. The table `the_parse_of_each_verb_takes_its_rows_and_refuses_the_rest` has the new cases, and the zero-mutation table of `tests/box_verb.rs` has 9 more. Remaining: `up`, `new`, `attach`, `ssh`, `stat`, `url`, `rm --keep-data`, `expose`, `fork`, `rebuild`, `provision`, `volumes`, `gc`, and the idle and TTL timers.

**Partial (2026-12-09), a start that fails.** A failed `podvm box start` left `stopped_reason: user` in the record, so the next `box exec` said "start it with: podvm box start", which had just failed (experiment 521, clause 6, `kvm.yml` run 48419480357). Fix: `keep::ready` clears the reason of the stop before the start runs, so the record says `stopped` and the next exec names the failure of the start. `the_verbs_of_a_box_follow_its_record` moves the directory of the box away, and holds that `box start` exits 125, `box ls` says `stopped`, and the next `box exec` names `podvm start NAME ended with` and not "start it with". A box on the machine tier that stopped gets a new guest (T-2305, `keep::again`); the usage of `box start` says so.

**Partial (2026-12-10), `up`, `new`, `attach` and `stat`.** `podvm box up [NAME]` and `podvm box new [NAME]` are a make of `podvm box` with its flags (`boxes.rs`, `Mode`): no command runs, and NAME is printed on stdout. `up` makes the box of the directory or starts it, also where `podvm box stop` stopped it (an explicit start). `new` makes a box with a name that the store does not hold: under the lock of the box, `keep::ready` (`Want::Make`) refuses a record, a container or a machine of the name with exit 125 and makes no change; with no NAME, the name is the first free one of `NAME-2` to `NAME-99` (`verbs_up::first_free`), with NAME the name of the directory or of `.podvm.toml`. `podvm box attach [NAME]` is `box exec` of `/bin/sh` with `-i -t`: with no terminal on stdin and stdout it exits 125 before the store opens. `podvm box stat [NAME]` prints the record as one JSON document with `state` and `isolation_grade`; a state that podvm cannot read gives null, a line and exit 125. The usage of each verb is in `boxes/verbs_usage.rs`, and a row of each is under `box up`, `box new`, `box attach` and `box stat` in the parity table. The cloud host (root, no `/dev/kvm`, the namespace rung), a temporary `HOME`, the image `mirror.gcr.io/library/alpine:3.20`: `box up --image IMAGE` made `box-demo-4ac0ca` and printed its name (exit 0); `box up` took it (0); `box stat` gave `"state": "running"` and `"isolation_grade": "cooperative_only"` (0); after `box stop`, `box exec -- true` exited 125 with the line of the issue, and `box up` started the box (0); `box new --image IMAGE` made `box-demo-4ac0ca-2` (0); `box new box-demo-4ac0ca-2` exited 125 with `the store holds a box, a container or a machine with the name box-demo-4ac0ca-2`; `box new` with no `--image` made `box-demo-4ac0ca-3` of the default image, after the fetch of the podos set (580 MiB); `box attach < /dev/null` exited 125 with `stdin or stdout is not a terminal`; under `script -qec`, `box attach box-demo-4ac0ca-2` with the input `echo hi; exit` printed `hi` and exited 0, and `box attach` with `exit 3` exited 3; `box rm` of each box exited 0, and `box ls` and `podvm ps -a` printed the header only; no process of a box stayed, and the `HOME` was removed. The table `the_parse_of_each_verb_takes_its_rows_and_refuses_the_rest` has 21 more cases, `a_new_box_takes_the_first_free_name` (5 cases) is new, the zero-mutation table of `tests/box_verb.rs` has 13 more cases, and `the_verbs_of_a_box_follow_its_record` holds `stat`, `up` after `stop`, `new` and the refusal of a second `new` of a name. Remaining: `ssh` (the private SSH of PodUtils/podvm#713 and T-2311: `attach` gives the shell now), `url` and `expose` (`--podvm-expose` of #713), `fork`, `rebuild`, `volumes` and `rm --keep-data` (the disks of T-2306 and T-2110), `provision` (`[setup]` of T-2274), `gc`, and the idle and TTL timers.

**Partial (2026-12-10), `rm --keep-data`, `volumes` and `rebuild`.** `crates/podvm/src/boxes/verbs_data.rs`, on the data of T-2306: `podvm box rm [NAME] [--keep-data]` removes the container or the guest, then the data (each part under the exclusive lock of a disk; a part that is not the caller's is refused with one line, and the record stays), then the record; with `--keep-data` the data stays, and the next make of the name takes it; `rm NAME` of data with no record removes the data. `podvm box volumes [NAME]` lists NAME, KEY, PATH (`-` with no record), KIND, SIZE, USED and SOURCE of each box, or of NAME (a NAME with no record and no data exits 1). `podvm box rebuild [NAME] [--image IMAGE]` is `keep::ready` with `Want::Rebuild`: under the lock of the box, `podvm rm -f` of the container or the guest, then the make from the spec of the record (`--image` replaces the image, and the record keeps it), with the data. A row of each under `box rm`, `box volumes` and `box rebuild` in the parity table; the usage of each is in `verbs_data.rs`, and the help and the manual print it. The evidence is in T-2306 (the same runs). Tests: `the_parse_of_each_verb_takes_its_rows_and_refuses_the_rest` with 19 more cases, and the zero-mutation table of `tests/box_verb.rs` with 8 more. Remaining: `ssh`, `url`, `expose`, `fork`, `provision`, `gc`, and the idle and TTL timers.

**Partial (2026-12-10), `provision`.** `podvm box provision [NAME]` (`boxes/setup.rs`, T-2274) runs the `[setup]` of the record of the box again in the box that runs: each name of `setup.needs` on its PATH, then each command of `setup.run` with `sh -c`, with its timeout, the output to `boxes/NAME.setup.log`. A box with no `[setup]` in its record (no `--trust-repo` at the make) and a box that does not run are refused with one line; a command that fails gives one line with the command, its exit code and the log, exit 125, and the box stays. Rows `box provision` (two), the usage `PROVISION_USAGE`, 4 rows of the parse table and 4 zero-mutation rows. Evidence (the cloud host, the namespace rung): `box provision` after `box --trust-repo` exited 0 and the file of the command held two lines; a provision whose command `test ! -e /root/once` ended with 1 exited 125 with its line, and `box ls` gave the box `running`. Remaining: `ssh`, `url`, `expose`, `fork`, `gc`, and the idle and TTL timers.


# T-2311: Remote boxes: `--remote TARGET` and `PODVM_BOX_HOST` over podssh

**Source:** T-2272 (PodUtils/podvm#783, requirement 5), 2026-12-09
**Category:** cli
**Milestone:** none
**Priority:** P3
**Effort:** M
**Status:** open

## Problem

A host with no KVM or with too little memory cannot run a strong box. The issue asks that `podvm box` send its verbs to another host where the local host lacks KVM or memory.

## Premise

podvm has `podvm remote ssh` over the relay legs of `pod-relay` (`crates/podvm-ssh`), and `pod-term` gives a line discipline with no PTY. The issue asks for an allowlist of the subcommands, a split of the words and the parse of podvm on the remote side, never a shell. The comment of 2026-12-07 asks: a caller with only the command channel of the provider runs `box exec` through it; private SSH goes over the mode-0600 PodLink sockets (PodUtils/podvm#713); a relay is a separate opt-in, and no public listener opens by default.

## Approach

`--remote TARGET` and `PODVM_BOX_HOST` select a remote podvm. podvm sends the verb and its words as one framed list of words over the transport of `podvm remote ssh`, and the remote podvm parses them with the parse of `box`. The allowlist is the rows of `box` in the parity table. The exit code of the remote command is the exit code.

## Decision

-

## Prove

Against a podssh fixture, `podvm box --remote TARGET -- sh -c 'exit 7'` exits 7; a word with `;` or `$(...)` reaches the remote command as one word; a verb that is not in the allowlist is refused on the local side.

# T-2312: The profile of a box with no reboot of the provider: `kernel_policy` and `allow_emulation`

**Source:** T-2272 (the comment of the owner of 2026-12-07 on PodUtils/podvm#783), 2026-12-09
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

The order of the rungs does not say whether a faster rung that shares the host kernel can replace a requested own kernel, whether slow emulation is acceptable, or whether an isolated provider can open a new listener. A selection that degrades to find a rung that runs gives a weaker box than the caller asked for, with no error.

## Premise

The comment of the owner of 2026-12-07 on #783 asks for one named profile that gives the kernel contract: `kernel_policy = own | shared` and `allow_emulation = false | true` (illustrative). `--trust`, the isolation grade and the transport policy stay independent. podvm must not degrade the kernel, the ingress or the trust to find a rung; a backend that fails at the image, the boot or the auth returns that error and tries no weaker profile. Clean-room is the default of the profile: no bind of `$PWD` and no secret unless the caller asks. The answer names the box, its epoch, the requested and the effective rung, the isolation and resource grades, the methods of access, a safe hint to attach again, and what stays after a reset, a stop and the loss of the provider. The comment lists the fixtures: healthy KVM, KVM denied to the launcher, forced TCG, a runner with no KVM and no root, no user namespaces, an offline bundle, a repeated and an incompatible name, and a missing method of access.

## Approach

The profile is a filter on the ladder of T-2307, before the selection: `own` admits the rungs with a kernel of their own (`machine/kvm`, and with `allow_emulation` also `tcg`, `machine/pvm` and `uml`); `shared` admits each rung. A failure after the selection returns its error. The answer is one JSON document on request and one line by default. The default machine behavior of `run` stays as it is and documented apart.

## Decision

The profile is `boxes/profile.rs`: `kernel_policy` (`shared`, the default, or `own`) and `allow_emulation` (false by default). It filters the ladder in `select::choose` before the trust. `own` admits only a rung with a kernel of its own (`machine/kvm`, `tcg`, `machine/pvm`, `uml`); `allow_emulation = false` admits no `tcg`, `machine/pvm` or `uml`, whose kernel runs with no hardware virtualization. `machine/kvm` on a `kvm_pvm` module (the grade `pvm_vm`) is KVM, not emulation, and stays admitted. `select::route_of` now maps `tcg` to `--podvm-tier=machine` (the machine tier takes TCG where `/dev/kvm` does not open), so `--allow-emulation` takes TCG where it is the first admitted rung; `machine/pvm`, incus, runsc and UML keep no route, and the line of each names why. Where the profile has no emulation, `run -d` of a machine box gets `PODVM_MACHINE_ACCEL=kvm`, so a guest that cannot open `/dev/kvm` fails with its own error and does not fall back to TCG; a failure after the selection (the image, the boot) tries no other rung. Flags: `--kernel shared|own` and `--allow-emulation` (the parity row of `--trust`, as `parity.rs` has 500 lines); `.podvm.toml`: `[box] kernel_policy` and `allow_emulation`. `--kernel` goes over the file; `--allow-emulation` can only turn emulation on, as `--allow-degraded` does. The exit code is a new one, 80 (`EXIT_OUTSIDE_PROFILE`, the case `outside-profile`), not 79: 79 says that the trust asks for a grade that no rung gives, and `--allow-degraded` is its way out; no flag crosses a profile, so one code for both would tell a caller to try a flag that cannot help. Where `own` has no admitted rung that is available and that a box takes, the box exits 80 before the store opens (`select::precheck`), with one head line and one line for each admitted rung and its reason; under `shared` with no rung, `run -d` decides as before. The profile comes before the trust: `--allow-degraded` picks only among admitted rungs. A kept box: the profile of the call (the flag, else the file, else the record) is checked against the rung of the box (`profile::check_kept`; a guest by the grade of its accelerator, `emulated_vm` as TCG); a box outside it exits 80 with one line and runs nothing, and podvm makes it on no other rung (`podvm box rm` lets the next box be made under the profile). A guest whose record names no grade is refused where emulation is not allowed, as podvm cannot show that it is not emulated. The record has schema 4 (`kernel_policy`, `allow_emulation`); a record of schema 1 to 3 is `shared` with no emulation. `podvm doctor` gives one `box` line for each of the four profiles and each trust (`box TRUST, kernel KERNEL, [no] emulation:`), and the JSON key `box` has `kernel_policy`, `allow_emulation` and `exit` in each object. The other parts of the comment (the answer as one JSON document, the epoch, the methods of access, the fixtures) are not in this entry's Approach and stay with T-2272.

## Prove

A table test of the profile against the ladder (`own` never takes `namespace`; `allow_emulation = false` never takes `tcg`); on the cloud host (no KVM) a box with `kernel_policy = own` and no emulation exits non-zero with the reason of each own-kernel rung; on a KVM host it takes `machine/kvm`; a failed boot gives its error, not a weaker rung.

## Done

**Done (2026-12-10).** Each clause of the Prove holds. The table test and the refusal on the cloud host are in the Partial paragraph below. On a fleet machine (Debian 13, kernel 6.12, AMD EPYC 7663, KVM; request #822) at `5c1cb4c`, as uid 1000 with a release `podvm`, a fresh `HOME` and `podvm doctor --fetch` first: `podvm box --kernel own -- uname -r` exits 0 on "the rung machine (grade hardware_vm)" and prints the guest kernel `7.3.6`; with `PODVM_MACHINE_KERNEL=/nonexistent` the same call exits 125 with "the keeper ended before the guest started: podvm run: machine tier: the guest kernel: PODVM_MACHINE_KERNEL names /nonexistent, which is not a file" and "podvm run -d of the box ... ended with 125", takes no weaker rung, and `podvm ps -a` is empty. `--allow-emulation` with a TCG boot was not run.

**Partial (2026-12-10).** The profile, its flags and keys, exit 80, the record of schema 4 and the `doctor` rows. Tests (release, exit 0): `the_profile_of_a_box_filters_the_ladder_before_the_trust` (9 cases, and the rule over each ladder of one rung, each profile and each trust: `own` never takes `namespace`, `chroot` or `userland`; no emulation never takes `tcg`, `machine/pvm` or `uml`; `--allow-degraded` never crosses the profile), `a_kept_box_outside_the_profile_of_the_call_is_refused` (11 cases), the rows of the parse (`--kernel`, `--kernel=`, a bad word, no value, `--allow-emulation=yes`), of `.podvm.toml` (`kernel_policy`, `allow_emulation`, three refusals), of the record (schema 4, three refusals, a record of schema 3 read as `shared`), `the_json_document_and_the_text_come_from_one_table` with 8 `box` objects, the zero-mutation table of `tests/box_verb.rs` with 4 more cases, and a kept box of the rung `namespace` that exits 80 under `--kernel own --allow-degraded`; `cargo test --release -p podvm --bin podvm` (879 passed), `--test cli_contract --test box_verb` and the exit table of `podvm-probe`. Evidence (the cloud host, root, no `/dev/kvm`, no QEMU on PATH, the release build of this change, a new `HOME`, `PODVM_STORE` unset): `podvm box --kernel own --image mirror.gcr.io/library/alpine:3.20 -- true` exited 80 with the head line and `machine/kvm (pvm_vm): not available: ... open(/dev/kvm, O_RDWR)=ENOENT ...`, and `HOME` held only the directory of the project; `--trust untrusted --allow-degraded` with it exited 80 too; `--kernel shared` made `box-proj-ca5334` on the rung namespace (`sh -c 'exit 3'`, exit 3), and its record has schema 4, `kernel_policy` shared, `allow_emulation` false; `--kernel own` on that kept box exited 80 with one line, also with `--allow-degraded`; a `.podvm.toml` with `kernel_policy = "own"` and `allow_emulation = true` exited 80 with one line for each of machine/kvm, machine/pvm, tcg and uml, and made no file (290 files before and after); `--kernel shared` over that file made a box (exit 0); `podvm doctor` printed the 8 `box` lines and `--json` the same 8 objects. `podvm box rm` removed each box; no process, no emulator and no directory of the runs stayed. No guest ran. Remaining: the Prove on a KVM host (`--kernel own` takes `machine/kvm`, and a guest that cannot boot gives its error and no weaker rung, with `PODVM_MACHINE_ACCEL=kvm`); `--allow-emulation` on a host with TCG (a guest of the machine tier).

# T-2316: `-u` refuses a static payload where the range holds the ids and pod-enter drops to them

**Source:** the worker of T-2279 (2026-12-10, a fleet machine as uid 1000 with a range, request #820)
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

`podvm run --rm -u 1234 IMAGE /static-program` exits 125 with "--user 1234 cannot reach ...: ... is statically linked (no PT_INTERP), so no loader reads LD_PRELOAD for it. podvm refuses rather than run it as another user (TODO/cli.md T-1757)" (`crates/podvm/src/interpose.rs`, `Reach::Declined` with an identity). The rule of T-1757 holds where only the interposer can act on `--user`. On the namespace rung with a subordinate range that holds the ids, pod-enter changes the payload to them itself under its nested lock (T-2279), so the refusal is no longer necessary there. The same static payload under the `USER` of its image already runs as that user with the range (T-2279: `uid=65532 euid=65532`).

## Premise

The refusal fires before podvm enters the range (`interpose.rs`, while it places the interposer). Where the plan of pod-enter takes the ids (`PODVM_USERNS_IDS`, `run/user_ns.rs`) and the range holds them (`holds`), the drop does not need the interposer. Where the range does not hold the ids (one id, no range, another rung), the refusal of T-1757 stays.

## Approach

1. Decide the refusal from the route: refuse only where no step of the run changes to the ids (no range that holds them, or a rung where pod-enter does not drop).
2. A table test of the decision (rung, range holds the ids or not, static or dynamic payload, `-u` or the image's `USER`): the refusal for each row where nothing drops, a run for each row where pod-enter drops.
3. Keep the line of T-1757 word for word where it stays.

## Decision

The detached form decides at `create` from the route that the launcher takes (`launcher_takes`), and the launcher proves it again at each `start`: a record of such a payload carries a mark, and a `start` whose range does not hold the ids refuses with exit 125. The worker of T-2316 made this call (2026-12-10). `exec` keeps the rule of T-1757.

## Prove

As uid 1000 with a range on a fleet machine, `podvm run --rm -u 1234 IMAGE /static-probe` prints `uid=1234 euid=1234` (a static program that prints its ids), and with no range (`PODVM_USERNS_RANGE=0`, or a host with no `/etc/subuid` line) the same run exits 125 with the line of T-1757. The table test fails on the old code.

## Done

**Done (2026-12-10).** A payload that loads no interposer under `-u` is refused by T-1757 only where no step of the run changes it to the ids. `run/user_ns.rs::user_drop` decides it before podvm places the interposer, from the route of pod-enter: the namespace rung with no userland drive, no forced rung, no init of the image and no host root, and a range that holds the ids (`holds`). The range is podvm's own namespace of a foreground run (`crate::userns::active()`, `owners::TOP`), or the range that the launcher of `run -d` and `create` enters (`launcher_takes`). There the tier is declined with a note (`interpose/user_drop.rs`), and pod-enter changes the payload to the ids under its nested lock (T-2279). A detached record gets the mark `PODVM_USER_RANGE`. The launcher removes the mark from the environment of the payload and refuses each `start` whose range does not hold the ids, with exit 125 and one line (`launcher/range.rs::check_user`). Each other run keeps the line of T-1757 word for word. The table test `a_user_without_an_interposer_runs_only_where_pod_enter_drops` (the rung, the range, a static or a dynamic payload, `-u` or the image's `USER`, foreground or detached) fails on the old rule (the first row, a foreground run on the namespace rung with a range, was refused) and passes; `a_marked_start_needs_a_range_that_holds_the_ids` pins the start. The dynamic rows need an embedded glibc object and skip where none is; they passed on the fleet machine below after `scripts/build-interpose.sh`. Measured on a fleet machine (Debian 13 VM, kernel 6.12.118) as uid 1000 with `user:100000:65536` in `/etc/subuid` and `/etc/subgid` and the tools of `uidmap`, `debian:stable-slim`, a static-pie probe at `-v DIR:/p:ro`, and a binary of this change with no embedded interposer (the static payload loads none): `run --rm -u 1234 IMAGE /p/static-probe` printed `uid=1234 euid=1234`; with `PODVM_USERNS_RANGE=0` it exited 125 with the line of T-1757. `run -d` and `logs` printed `uid=1234 euid=1234` (exit code 0 in `inspect`); `run -d` with `PODVM_USERNS_RANGE=0` exited 125 with the line of T-1757. `create` with the range and then `start` with `PODVM_USERNS_RANGE=0` exited 125 with "podvm start: --user 1234:0 cannot reach /p/static-probe: no interposer loads for it, and this start entered no user namespace with the subordinate range of the caller. podvm refuses rather than run it as another user (TODO/cli.md T-1757, T-2316)"; a `start` again with the range printed `uid=1234 euid=1234`. `inspect` shows no `PODVM_` variable in `Config.Env`. Not changed: `exec -u` of a static payload keeps the refusal of T-1757.

# T-2317: A box in a fresh `HOME` on a KVM host takes the namespace rung: the ladder counts no QEMU that `run` would fetch

**Source:** the KVM run of T-2307, T-2309 and T-2312 (2026-12-10, a fleet machine with KVM, request #822)
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

On a host where `/dev/kvm` opens and no QEMU is on PATH, `podvm box -- true` in a fresh `HOME` prints "new box on the rung namespace (grade cooperative_only); machine/kvm: qemu-system-x86_64 --version=skip: no qemu-system-x86_64 on PATH" and takes the namespace rung. `podvm run --podvm-tier=machine` on the same host fetches the static QEMU of the store (T-1875) and boots under KVM. After `podvm doctor --fetch`, the box takes `machine/kvm`. So the box takes a weaker rung than the host gives, with no error; with `--trust untrusted` it exits 79, and with `--kernel own` it exits 80, although the host can give `machine/kvm`. `doctor`'s `selected:` line says `namespace` for the same reason.

## Premise

The ladder of `pod-hostprobe` reads the QEMU of PATH and of the store; it does not know that `run` fetches the store QEMU on demand. The fetch is pinned and checked (`pod_services`, `pod_guest::fetch::store`).

## Approach

Count the store QEMU as available where `/dev/kvm` opens and the fetch is possible (the pin exists for this architecture), and fetch it before the guest starts, with the same lines as `run`. Or make `podvm box` fetch it before the selection where KVM opens. A host that cannot fetch (no network, a refused pin) keeps today's result, with the reason in the line. One table test of the decision (KVM opens or not; QEMU on PATH, in the store, fetchable, not fetchable).

## Decision

The second form of the Approach: the ladder of a box counts the pinned store QEMU where the legs found no emulator (a skip with `ENOENT`), and `podvm box` fetches it before the make, not in `run -d`, so that a failed fetch changes the selection and not the make. A QEMU that the legs ran and that failed stays a failure; `PODVM_QEMU` is not counted, as podvm does not know its accelerators. `doctor` predicts the same rung and fetches nothing (the network is not tested, as for `machine_state`). The `selected:` line of `doctor` stays: it is the prediction of `podvm run` with no tier flag, and that run never takes the machine tier (`Selection::choose` of `pod-hostprobe` has no machine rung; the machine tier needs `--podvm-tier=machine`). The fix is podvm's own: `pod-hostprobe` measures what the host has, and the fetch is podvm's (T-1875), so no ask to podcrates.

## Prove

On a KVM host with no QEMU on PATH, in a fresh `HOME`, `podvm box -- true` takes `machine/kvm` with no `doctor --fetch` first, and `podvm doctor --json` names `machine/kvm` for the box; with a dead proxy the box line names the failed fetch. The table test fails on the old code.

## Done

**Done (2026-12-10).** `crates/podvm/src/boxes/qemu.rs`: `lift` puts the QEMU of a run (`doctor::machine_state::qemu`: the store copy, or a fetch to come where the release pins one for this architecture) in place of the two emulator legs that found no emulator, with the accelerators of the pinned build (`kvm tcg`; the store copy lists `tcg mshv nitro kvm`); a fetch that failed or a host with no pin adds its cause to the reason of the emulator leg. `select::route_for` takes the lift; where the choice is a guest and the store has no QEMU, `podvm box` fetches it with `windows::tools::fetched` (the code and the lines of `run`), and where the fetch fails, the selection runs again on the measured legs. `doctor` lifts the same rows for its `box` lines. The table `a_box_counts_the_store_qemu_that_it_fetches` (14 rows: `/dev/kvm` opens or not; QEMU on PATH, in the store as measured or from a cache before the fetch, fetchable, no pin, a failed fetch, a QEMU that ran and failed; trusted and untrusted) passes, and fails on the old code at row 2 (`Namespace` for a store copy that the cached legs did not see). On a fleet machine (Debian 13, kernel 6.12, 4 CPUs, 12 GiB, KVM; request #824, released) as uid 1000 with a release `podvm` of this tree, no QEMU on PATH and a fresh `HOME`: `podvm doctor --json` gave `machine/kvm` (grade `hardware_vm`, `--podvm-tier=machine`) for each of the eight `box` answers, and `selected` `namespace`; `podvm box --image mirror.gcr.io/library/alpine:3.20 -- sh -c 'nproc; grep MemTotal /proc/meminfo'` with no `doctor --fetch` printed "the store has no QEMU; podvm fetches the static QEMU 11.1.3 ...", then "new box on the rung machine (grade hardware_vm); size 3 CPUs, 8436 MiB", `3` and `MemTotal: 8362296 kB`, exit 0. In a second fresh `HOME` with the image pulled first and `HTTPS_PROXY=http://127.0.0.1:9`: the box printed "the store copy of QEMU: ... could not reach the proxy 127.0.0.1:9 ...", and "new box on the rung namespace (grade cooperative_only); machine/kvm: ... the fetch of the store QEMU failed: ..." (exit 0); `--trust untrusted` exited 79 and `--kernel own` exited 80, each with the failed fetch in the line of `machine/kvm`. Each box was removed with `podvm box rm` (exit 0), and `pgrep -a qemu` was empty after each guest. On the cloud host (root, no `/dev/kvm`): a box keeps the namespace rung with "machine/kvm: open(/dev/kvm, O_RDWR)=ENOENT".

# T-2319: The findings of the eighteenth outside pass (2026-12-10, the candidate `9a072f9`)

**Source:** the eighteenth outside pass ([report](../docs/history/outside-pass-2026-12-10.md)); PodUtils/podvm#827
**Category:** cli
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

The pass found no P0 and no P1: two P2 findings and five P3 findings (QA-B45-01 to QA-B45-07, the report). After `usermod -aG kvm` of the caller, `podvm doctor` and `podvm probe` said that `/dev/kvm` opens, but `podvm box --trust untrusted` read `EACCES` from the probe cache and exited 79 (QA-B45-02). `podvm pull` of a name that does not resolve printed `y: Pulling from x` before its error (QA-B45-05). The header of `podvm disk ls` ran together, with sizes in bytes (QA-B45-07).

## Premise

The key of the probe cache (`pod_hostprobe::identity::ConfinementKey`, a crate of podcrates) has no part for the supplementary groups of the caller or the mode of `/dev/kvm`. A new group changes no part of the key, so the cache stayed. `podvm probe` without `--cached` measured and did not write the cache.

## Approach

Add a check of the KVM leg to the cache, in podvm: one `open(2)` of `/dev/kvm`. Where its answer is not the answer of the cache, the probe runs again. Make `podvm probe` write its answer to the cache. Fix QA-B45-05 and QA-B45-07 with a row in an existing test. Record the rest with a reason.

## Decision

The check of the KVM leg is one `open(2)` and not a part of the key: the key is a type of podcrates, and the groups and the mode of the node are two facts where the open is the one answer that the leg reads. A denial of the cache with a reason came after the open (`KVM_CREATE_VM failed`), so it counts as "opened". QA-B45-03: `podvm cp` has no route into a guest of the machine tier; `box cp` refuses such a box with one line that names the directory that the guest shares with the host. A copy through that directory on the host side is a gap (it needs a copy of a tree and of a tar stream on the host). QA-B45-04: the exit code 127 is correct; only the line differs. The fix belongs to the init script of the guest (`machine/guest/init.rs`, at the limit of 500 lines), and it stays open here.

## Prove

Each finding has a disposition in this entry; each fixed one has its test; `sh scripts/dev/checks.sh` passes.

## Done

**Done (2026-12-10).** The dispositions:

- QA-B45-01, not a fault: the bump of the version comes at the release.
- QA-B45-02, fixed: `probe_cache::resolve` compares the open of `/dev/kvm` now with the row `open(/dev/kvm, O_RDWR)` of the cache, and measures again where they differ, with the reason `the KVM leg changed: ...` (`crates/podvm-image/src/probe_cache/fresh.rs`). `podvm probe` writes its answer to the cache file of its entry. Test: `the_kvm_leg_of_the_cache_holds_only_where_the_open_gives_the_same_answer` (8 rows: `EACCES` then opened, `ENOENT` then opened, opened then `EACCES`, a denial after the open, a skip). Evidence (the cloud host, root, no `/dev/kvm`, a temporary `HOME`): `podvm probe` changed the mtime of `probe.json`; with the row of the cache set to `ok`, `podvm probe --cached` printed `measured now, because the KVM leg changed: open(/dev/kvm, O_RDWR) now gives ENOENT and the cached answer gives ok`, and the next one was served from the cache.
- QA-B45-03, refused by name, gap recorded (see Decision): `podvm box cp` of a box of the machine tier exits 125 with `the box NAME runs on the machine tier, where podvm cp has no route into the guest; the guest shares DIR with this host at the same path: copy the file into it`. `podvm box cp --help` says so.
- QA-B45-04, recorded (see Decision).
- QA-B45-05, fixed: `pull` prints `TAG: Pulling from REPO` after the registry gave the manifest, as docker does. Test: `pull_the_fixture_then_pull_it_again_for_up_to_date` pulls a repository that the fixture does not serve first, and the pull writes no line.
- QA-B45-06, not a fault: a missing operand is a refusal after the flags parsed, which is exit 1 by the published table (`podvm man`, GLOBAL; `EXIT_CLI_ERROR`) and docker's code for "requires at least 1 argument" (T-2250). 125 is the code of a bad flag. The table `a_missing_operand_and_a_global_flag_get_one_short_answer` holds each verb.
- QA-B45-07, fixed: `podvm disk ls` prints docker's aligned columns with the sizes of `images` and `system df` (`64.0 MiB`); `-q` prints the names only. Test: `a_disk_of_the_store_goes_from_create_to_rm` checks the columns and `-q`.

**Amended (2026-12-10), a test of the pass.** The worker of this entry saw that the tests of T-1644 leave `/tmp/podvm-t1644-admit-PID` and `podvm-t1644-hostonly-PID` on each run where the binary carries no glibc object: the tree was made before the test checked for the object, and the skip returned before its removal. `interpose/tests.rs` now holds the tree in a guard that removes it on drop (a skip or a panic too, T-1859); a run of `interpose::tests` leaves none.
