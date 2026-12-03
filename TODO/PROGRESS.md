# Progress

This page gives the state of the record and the only work order
(`AGENTS.md`, section 11). [INDEX](INDEX.md) lists the entries.
[RULES](RULES.md) gives the procedure. [RESUME](RESUME.md) gives the cold
start.

## State

723 entries: 36 open, 51 partial, 8 blocked, 628 done.

* The newest release is `v0.2.0-beta.41` (2026-11-26). [CHANGELOG](../CHANGELOG.md)
  holds what each release ships, with its known gaps. COORD-257 (#676) asks
  podrunner to take it.
* podvm takes the crates of PodUtils/podcrates at `v0.87.0`. A change of
  moved code goes to podcrates as a COORD issue.
* KVM is free (the owner, 2026-11-09). Probe `/dev/kvm` on the current host.
  `kvm.yml` (T-1682) gives a hosted runner with it, and `arm.yml` a hosted
  arm64 runner (T-1721).
* Whether a session can dispatch a workflow depends on the account that
  started it. Each session probes it first (`AGENTS.md`, section 9, item 5;
  `docs/decisions.md`, 2026-12-01, "Workflow dispatch"); only a session
  that cannot dispatch opens a NEW issue `[gh action] requested`. The
  scheduled `issue-sync` runs each day.
* The record stays whole until podcrates gives `todo archive`
  ([T-2116](gate.md); `docs/decisions.md`, 2026-12-01, "Record archive").
* `0.2.0-beta.42` waits for the podcrates tag that carries the fix of T-2105
  and T-2106 in pod-enter (COORD-268, #695; the owner's ruling "P1 before
  the beta"). The fix is on podcrates `main`, with no tag.

Each partial entry names its remaining clauses. Each blocked entry names
its blocker and the condition that clears it.

## Work order

The goal is a complete release for the beta testers (the owner's ruling
"Complete release first", 2026-11-13). A tool that the cloud host lacks
is installed, not a blocker ("Missing tools", the same day). Take the
first entry that is not done. Read its Prove before you start. Check
each claim that an entry waits against the code and the crates. Set its
status with `podvm-count` in the same commit as the work.

1. The cross-architecture plan (the owner's direction of 2026-12-02;
   [Foreign architectures](../docs/cross-arch.md)): [T-2120](machine.md)
   and [T-2119](enter.md) (unkernel: speed from inside the instance, the
   tier), [T-2118](enter.md) (binfmt_misc in podvm's own user namespace),
   [T-2122](machine.md), [T-2123](machine.md), [T-2121](machine.md),
   [T-2124](machine.md), [T-2125](machine.md), [T-2126](machine.md), then [T-2117](machine.md). podos and static-pkgs
   take COORD-276 (#717) and COORD-277 (#718).
2. The open asks of peer sessions (the watcher of `AGENTS.md`, section
   9). podvm follows its own order; no project goes first by rule
   (`docs/decisions.md`, 2026-12-01, "Work order"). They stay first here
   on their merit: each is a fault or a gap of podvm that a consumer meets
   now. The open COORD issues `(to podvm)` of podrunner,
   among them PodUtils/podrunner#277, #189, #296, #313 and #316 (the hosted
   snapshot: [T-1996](machine.md), T-1999, which needs the machine-tier
   xattr proof, and [T-1994](machine.md)), and the
   asks of githome and cfb for their CI. PodUtils/podrunner#363 is
   [T-2115](probe.md): its clause on a host that delegates waits for the
   job `cgroup` of `kvm.yml`. The change of #364 is done; the answer to
   podrunner waits.
3. The open findings of the outside passes: [T-2170](cli.md) (P1: `cp`
   onto a mount of a running container), [T-2171](cli.md),
   [T-2070](cli.md), [T-2054](enter.md), [T-2044](cli.md).
4. Quality first (the owner's ruling, 2026-11-17;
   `docs/methodology/quality.md`): each beta passes the gate of
   `docs/maintenance.md`, "Releases". Work the open entries of the external
   QA of `0.2.0-beta.31` (T-1938 to T-1941 and T-1952 to T-1954)
   by their class. The harness of the CLI (`tests/cli_contract.rs`) and the
   table of the number flags (`number::tests`) guard the surface.
5. [T-1911](probe.md): `-u UID` in the user namespace (the range is opt-in
   until each verb keeps the store rule).
6. The Windows guest plan (`podvm run windows:NAME`; the owner accepts the
   vendor terms, `docs/decisions.md`, "Windows media"). Take the P1 entry
   [T-1861](machine.md) first, then the open P2 entries T-1869, T-1870,
   T-1872, T-1873, T-1874 and T-1877, then T-1898 and T-1900 (P3). No
   entry waits for podcrates, except the warm start of T-1874
   (podcrates@T-596).
7. The scope entries that wait for a peer: [T-1662](net.md) (partial:
   `podvm lab scenarios` and `plan` run; the lab guest, its probes and the
   judge are podcrates@T-345 to podcrates@T-347), [T-1667](cli.md)
   (partial: its check of labs comes with T-1662), [T-1663](net.md) and
   [T-1664](net.md) (blocked: they run in the lab guest of T-1662).
8. [T-1740](enter.md) (partial: a cheaper syscall tier) and
   [T-1350](gate.md) (partial: the wrapper of the parked Windows lane).
9. Low priority: [T-1749](enter.md) (partial: podvm wires the overlay root
   of podcrates@T-486 with the completion of podcrates@T-567).
