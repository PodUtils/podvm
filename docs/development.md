# Development

The rules for code, tests and the shell in podvm, in the form of the page
of the same name in PodUtils/podcrates (TODO/gate.md T-1685). Commits,
releases and dependencies are in [maintenance](maintenance.md).

## Checks before a push

`AGENTS.md`, section 12, lists the four checks; each must exit 0. The
[gate](methodology/gate.md) explains what each one proves.

## Toolchain and file size

The workspace builds `x86_64-unknown-linux-musl` (`.cargo/config.toml`),
and each released binary is static (`AGENTS.md`, section 2). A Rust file
has at most 500 lines; the gate refuses a longer one (TODO/gate.md T-1674).

## Code

Use one parser, reader, writer, and permission check for each shared action.
A fix must reach every caller of that action.
Keep the interface small and typed. Convert errors at the process boundary.

Validate shape, length, version, and integrity before use.
Count bytes received instead of trusting a declared length.
Reject a mismatch. Do not pad or silently truncate data.
Persisted formats need an explicit version.

Keep the changing mechanism behind an existing interface.
Do not add unused frameworks, duplicate implementations, or dead code.
A compatibility path needs a current caller and a stated condition.

Bound buffers, retries, network operations, and child waits.
Check free blocks and inodes before large writes.
Use a cryptographic source for tokens.
Do not print credential values in errors or logs.

Comments state a constraint or invariant.
Use UTC for stored timestamps and correct units for measurements.
Structured output is read by field name.

### Verification

Use pure tests for deterministic logic.
Use fault tests for conditions a real service cannot produce on demand.
Use integration and deployment proof for the actual default path.
State what each kind proves.

A test must reject the defect it claims to detect.
A mock does not prove a live service or deployment.
A skipped test proves nothing about its subject.
Add a regression check for a material defect.
Repeat a check only when a change or unresolved fault justifies it.

## Shell

Use the shell that owns the operation.
Do not pass a path found in PowerShell to another shell for removal.
Set the working directory explicitly for each command.
On Windows, use wsl-toolkit with instance podvm. Do not call the WSL executable.

### Arguments and files

Prefer an argument array to a command string.
Keep a prose payload in a file. Use a patch or a file-writing tool.
Do not place backticks or command substitutions inside shell-bound prose.
A quoted heredoc protects its body only in the shell that reads it.
Another shell can expand it first.

Write LF for shell, Python, Rust, and document files.
Follow .gitattributes for PowerShell files.
Use UTF-8 explicitly when Python reads subprocess output on Windows.
Keep literal control bytes out of tracked text. Write their escapes.

Resolve shims before using a native process API.
A .ps1 or .cmd path is not a native executable.
Do not use automatic PowerShell variable names for task variables.

### Exit status

Read a native command's status immediately from LASTEXITCODE in PowerShell.
Read a shell command's status immediately from $?.
Do not read a check's status through a pipeline.
If output must be captured, redirect it to a file and then read that file.

Under pipefail, a producer can fail when head closes its pipe.
Use a full consumer or a file when the producer's status matters.
grep -c returns 1 for zero matches. A zero count is not a command failure
unless the check defines it that way.
A printed failure word does not replace the process status.

### PowerShell

-match is case-insensitive. Use -cmatch when case carries meaning.
An integer cast rounds a floating-point value. Use Floor when required.
Read both child streams before waiting for its exit.
Use ConvertTo-Json with an explicit depth for nested records.
PowerShell aliases can differ from external tools with the same name.
Resolve the actual command type.

Use LiteralPath for file moves and removals.
Before a recursive operation, resolve the target and check that it stays
inside the owned workspace or explicitly named directory.
Do not construct a removal command from unchecked text.

### Windows path conversion

Git Bash can convert POSIX arguments before a Windows process sees them.
For engine payloads, use the shared engine helper.
Do not disable conversion for the toolkit wrapper's Windows script path.
The wrapper and engine have different argument contracts.

A native tool and Git Bash can use different temporary directories.
Use an explicit shared path when one writes a file that the other reads.
Avoid Windows device names as file names.

### Bounds and waits

Bound network, process, and tool-version calls.
Use non-interactive options and closed input where the command needs none.
A timeout means the command did not answer; it does not mean it is absent.
Wait on a job's output or status with a finite limit.
Keep progress updates separate from the process status.
Use a scheduler only when the operator requests later or recurring work.

## Pitfalls

Each item is a fault that cost a gate run or a session. Each one holds
until the cause is gone.

### Tests and checks

* `scripts/dev/checks.sh` runs the unit tests as the user of the session
  (root on a cloud host), and the gate runs them as a user with no root.
  `checks.sh` runs neither the integration tests of `crates/podvm/tests/`
  nor `cargo fmt` of `crates/podvm-interpose` (it is outside the
  workspace). Before a push that changes a behavior, build the interposer
  objects, run `cargo fmt --manifest-path crates/podvm-interpose/Cargo.toml
  --all`, and run `cargo test --workspace --no-fail-fast`. Run the whole
  integration suite as uid 1000 (`docs/maintenance.md`, "Releases", step 3)
  after each merge, and not only the tests that a worker names.
* A hosted runner gives no unprivileged user namespace, so `run -it` there
  takes the userland rung. A test of the terminal is a table over the
  rungs that CI gives.
* A test that creates a container or imports an image sets
  `PODVM_SPARE_TREE=0`. Else a detached fill of the spare tree writes into
  its directory after the test removed it. `crates/podvm/tests/spare_tree_off.rs`
  guards the class.
* A test that passes on a cloud host and fails on CI can depend on the CPU:
  AMX makes `AT_MINSIGSTKSZ`, and so each alternate signal stack of a Rust
  thread, larger. Measure with the probe verb `exec-alt SIZE` of
  `podvm-dispatch`.
* A test of an age takes the clock as an input. A test that reads the clock
  twice fails on a loaded host.
* A test stand-in of the QEMU monitor acts as QEMU does: one client, a
  listen backlog of 1, and a late answer on the same connection.
* A thread of a foreground run that leaves a signal unblocked takes it with
  the default action: the run blocks `pod_enter::WAIT_FORWARDED` in each
  thread.
* After a merge, check `git ls-files crates/podvm-interpose` and that
  `podvm version --verbose` names three interposer digests. A `.gitignore`
  rule with no leading `/` matches a source directory of the same name;
  `git check-ignore -v` finds it.
* A probe verb or a test helper in `global_asm!`, and each new module of
  `podvm-dispatch`, carries `#[cfg(target_arch = "x86_64")]`. Run `cargo
  check --target aarch64-unknown-linux-musl --workspace` before a push.
* A subagent in a worktree under `.claude/worktrees/` cannot build
  `crates/podvm-interpose` there: cargo finds the workspace above it. Build
  the interposer in the main checkout, or from a copy.
* The gate runs from the repository root that it finds from its own path.
  Copy the prebuilt `podvm-gate` into the target directory of a worktree.

### Experiments and hosts

* An experiment prints each stage of a long run (`--verbose`) and the
  state at a failure. A step that only prints a bench line can pass while
  its run hangs: each experiment exits non-zero on a missing row.
* An experiment uses the release binary of the workspace. Do not build the
  release while it runs.
* Experiment results hold `...` where pod-incus cuts a long error with
  U+2026, or `check-markers` fails.
* `incus query` refuses `--project`. Put `?project=NAME` in the path.
* A cloud host can run a root incusd of apt (`/usr/libexec/incus/incusd
  --group root`) with a btrfs pool on a loop file; experiment 472 does
  this. Such a pool reports more free space than a write can use (74.5 MiB
  free while a write fails): refuse a need only above the reported number.
* The incusd of the Claude Code cloud host has no AppArmor, so a fault that
  AppArmor causes shows only on a hosted runner. The job `incus` of
  `kvm.yml` (`only: incus`) runs experiment 471 against the system incusd
  of apt there (T-2086).
* A `cargo` in a payload cannot pass the proxy of a cloud host (a
  self-signed certificate). Fetch the crates on the host into a
  `CARGO_HOME` in the volume, then run `cargo ... --offline` in the payload.
* `PODVM_USERNS=0` gives the userland rung only with a volume (`-v`). With
  no volume the run takes the namespace rung, where a host path is not
  there. Check the rung with `run --verbose` (`mode=`).
* In the PID namespace of a run, a host pid names nothing for
  `pidfd_open`. A join uses the pid and the pidfd that it kept (T-2084).
* A blind tester that runs as root can damage the bundle: `system
  install-names` makes links to the binary, and a write to a link writes
  the binary. Give the tester a copy of the bundle, and check `SHA256SUMS`
  after the pass.

### Workflows and the record

* Read an outside state (an issue reply, a test machine, a CI run) in the
  same turn as each report of it: the issue, the run, or
  `tail .work/watch.log`. A state from an earlier turn is not a fact. On
  2026-12-03 a session reported "no reply" for a test machine 28 minutes
  after the fleet answered `Ready:`: its `wait` had ended at its own bound
  (exit 143), and the session neither started it again nor read the log.
* A wait that ends with no answer (its bound, exit 143, a lost task) is
  not the end of the watch: start it again at once, or read the watcher
  log between steps until the answer comes.
* `kvm.yml` has the concurrency group `kvm`. GitHub keeps one pending run
  of a group, so a third dispatch cancels the second while the first runs.
  Dispatch one job, or run each job of one dispatch (`only` empty).
* A job can end at its time limit while its bootstrap waits for
  ziglang.org (6 to 15 minutes). A cancelled run is not a pass: read the
  step and run the failed jobs again.
* `release.yml` checks for a green gate run on its own commit. A request
  runs the gate, waits for it (`gh run watch --exit-status`), and then
  dispatches the release, in one block.
* Write the full SHA of a request block from `git rev-parse HEAD`. A head
  check with a wrong SHA never runs.
* While a request `[gh action] requested` pins the head of `main`, merge a
  worker's branch in its own worktree (merge `main` into it there) and keep
  record commits on a local branch in a worktree. Fast-forward `main` after
  the request ran. Push record commits with `git push origin HEAD:main`
  from such a worktree, and tell a running agent that `main` moved.
* The record gate reads each `T-NNNN` of four digits as a podvm entry, also
  after `podcrates@`. Write "podcrates task 1124" or name the issue.
* The record gate refuses a closed issue whose entry is not done. Where a
  fix closes one item of an umbrella entry (T-2088), give the item an entry
  of its own (T-2091, T-2092) and map the issue to it in the same commit.
* A new entry needs its row in `TODO/INDEX.md` by hand. `podvm-count --set`
  changes a status and writes the counts block; the totals line of
  `TODO/PROGRESS.md` is a copy by hand.
* The sync tool writes only the block `pod-todo:state` of an issue body and
  keeps each other byte (`with_block` in `issue-sync.py` of podcrates). The
  text of a body is the body on GitHub, not the record. The bot writes each
  body back with a new block at each push, so a body that a session writes
  during that run can be lost: write bodies when no run is in progress and
  read them back after the next one.
* The GitHub write tool of a cloud session removes the footer "Generated by
  Claude Code" from an issue body and keeps it on a comment.
* After a usage limit, a worker stops with its work saved. Continue it with
  SendMessage, not with a new worker.
* `.githooks/commit-msg` refuses the name of a tool or a model in a commit
  message, as well as an attribution line.
