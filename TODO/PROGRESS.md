# Progress

This page gives the state of the record and the only work order
(`AGENTS.md`, section 11). [INDEX](INDEX.md) lists the entries.
[RULES](RULES.md) gives the procedure. [RESUME](RESUME.md) gives the cold
start.

## State

804 entries: 33 open, 60 partial, 8 blocked, 703 done.

* The newest release is `v0.2.0-beta.44` (2026-12-09). [CHANGELOG](../CHANGELOG.md)
  holds what each release ships, with its known gaps. COORD-291 (#738) tells
  podrunner what it delivers.
* podvm takes the crates of PodUtils/podcrates at `v0.92.0` (T-2315). A change of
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
* Kernels, images and hypervisors come from podos releases only (the
  owner's ruling "Ownership of the distribution", 2026-12-03; COORD-292,
  #739).

Each partial entry names its remaining clauses. Each blocked entry names
its blocker and the condition that clears it.

## Work order

The goal is a complete release for the beta testers (the owner's ruling
"Complete release first", 2026-11-13). A tool that the cloud host lacks
is installed, not a blocker ("Missing tools", the same day). Take the
first entry that is not done. Read its Prove before you start. Check
each claim that an entry waits against the code and the crates. Set its
status with `podvm-count` in the same commit as the work.

1. First [T-2318](deps.md), the take of podcrates `v0.93.0` (#809 ask 2, #814,
   #815, #817; `hostfacts`), with the rest of [T-2315](deps.md) (#806 ask 1,
   COORD-333). Then the rest of PodUtils/podvm#782 (2026-12-07): [T-2269](machine.md) (the
   built-in drivers of a kernel of `PODVM_MACHINE_KERNEL`: the KVM rows on the head
   and a PVM host), then the work that podcrates `v0.90.0` opens (the batches of
   the takes and the removal of second copies; COORD-316, #789). The features of
   #783 to #786 ([T-2272](cli.md), [T-2273](cli.md), [T-2274](cli.md),
   [T-2275](machine.md), [T-2271](machine.md)) come after item 4 of this list, in
   that order.
   Then the fault of `kvm.yml` that `v0.2.0-beta.44` keeps,
   [T-2265](machine.md); then the rest of the thirteenth outside
   pass, [T-2250](cli.md) (QA-B43-02 waits on podcrates; QA-B43-12 is done with
   podcrates `v0.91.0`; QA-B43-03 not reproduced). Then the rungs for a
   Colab-like host with no KVM (the owner's measurements of 2026-12-09, #715,
   #716, #793, #812): [T-2131](machine.md) (the UML launcher) and
   [T-2301](machine.md) (the gvx rung). Then the cross-architecture plan (the owner's direction of 2026-12-02;
   [Foreign architectures](../docs/cross-arch.md)): [T-2120](machine.md)
   (blocked on Q14 of the decisions: no tuning lever closes the build clause)
   and [T-2119](enter.md) (unkernel: speed from inside the instance, the
   tier), [T-2219](enter.md) (podvm's two steps for the qemu of pod-enter;
   `create`, `start` and a file of uid 33 remain),
   [T-2122](machine.md), [T-2121](machine.md),
   [T-2124](machine.md), [T-2125](machine.md), [T-2126](machine.md), then [T-2117](machine.md). podos and static-pkgs
   take COORD-276 (#717) and COORD-277 (#718).
2. The open asks of peer sessions (the watcher of `AGENTS.md`, section
   9). podvm follows its own order; no project goes first by rule
   (`docs/decisions.md`, 2026-12-01, "Work order"). They stay first here
   on their merit: each is a fault or a gap of podvm that a consumer meets
   now. The open COORD issues `(to podvm)` of podrunner,
   among them PodUtils/podrunner#277, #189, #296, #313 and #316 (the hosted
   snapshot: the replies wait to be posted), and the
   asks of githome and cfb for their CI. PodUtils/podrunner#363 and #364
   are done; COORD-294 (#741) answers both.
3. The open findings of the outside passes: [T-2070](cli.md) (three
   items of OR-B38-18 wait for podcrates; OR-B38-15 keeps documented
   gaps) and [T-2108](cli.md) (the item `doctor` waits
   for a ruling of the owner).
4. Quality first (the owner's ruling, 2026-11-17;
   `docs/methodology/quality.md`): each beta passes the gate of
   `docs/maintenance.md`, "Releases". The entries of the external QA of
   `0.2.0-beta.31` are done (2026-12-04). The harness of the CLI (`tests/cli_contract.rs`) and the
   table of the number flags (`number::tests`) guard the surface.
5. [T-2220](probe.md): the subordinate range for a static payload, an
   overlay volume and `--read-only`, and pod-enter's own map with the
   range (a COORD ask to podcrates); the range is the default now.
6. The Windows guest plan (`podvm run windows:NAME`; the owner accepts the
   vendor terms, `docs/decisions.md`, "Windows media"). Take the open
   P2 entries [T-1869](machine.md), T-1870,
   T-1872, T-1873 and T-1874, then T-1898 and T-1900 (P3). No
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
