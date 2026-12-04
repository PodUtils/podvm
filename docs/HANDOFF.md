# Handoff

The state of unfinished work, for a session with no memory of the last one.
Read `AGENTS.md` first, then this file, `TODO/PROGRESS.md` and
`docs/decisions.md`. Remove a line when its work is done. Remove the file
when no line is left. Git and the record keep finished work.
Pitfalls that outlast a session are in [development](development.md#pitfalls).

## State

* `v0.2.0-beta.42` is the newest release (2026-12-03, release run
  47110210670 on `88c0222`). Each change after it is in the
  `## Unreleased` sections of `CHANGELOG.md`. COORD-291 (#738) tells
  podrunner what it delivers.
* T-2017 Prove: experiment 465 clause 12 needs a host whose user has a
  subordinate id range. Clauses 2 and 3 (cgroup2 limits, the runsc and
  machine tiers) are open.
* podvm takes podcrates `v0.89.0` (T-2236, partial: `hybrid_first` of
  `pod-tls` and the repin of `podos-kernels` to `podos-20261204-36fdae2`
  with `native-arm64` stay). The machine tier now boots the guest kernels
  of `podos-20261203-ac8389b`. The release `podvm` was about 24 KB under
  the size ceiling (estimate). T-2235 (the `v0.87.0` items: the xattr
  reader, `cp` with `..`) is done: #683 and #684 can close when the
  next beta ships it.
* Open asks to podcrates and podrunner are the open issues `COORD-NNN` of
  this repository; `TODO/issues.md` maps each one to its entries.
* The cross-architecture program of 2026-12-02 ([cross-arch](cross-arch.md)):
  qemu-user with a persistent translation cache (T-2127, 1.96 times as fast
  on a riscv64 xz build) is in podvm `main` (`run/pcache.rs`, `PODVM_PCACHE`);
  its QEMU patches, the PCID patch of TCG (T-2129) and the kwemu patches
  (T-2120) are on the branch `wip/qemu-patches`, `patches/`. static-pkgs
  builds them on COORD-281 (#726) and COORD-282 (#727); podos takes 0004
  on COORD-276 (#717); podcrates adds the download pins on COORD-279 (#720).
* A test machine of the fleet serves work that this host cannot do
  ([hosted sessions](hosted-sessions.md#test-machines-of-the-fleet)). Read
  <https://eph.ajam.dev/llms.txt> before each request: a VM is at most `m`.

* `main` was green at `1ebd5694` (gate 47308699744, 2026-12-04), with
  T-1911 (the subordinate range is the default). After it, `main` took
  the lanes `machine-kvm` (`234685d6`: `exec -t` and `exec -i` of a Linux
  guest, T-2043; the `kvm.yml` job `disk`; the root disk of a native
  arm64 guest) and `windows` (T-1861 done; T-1869, T-1870, T-1872 and
  T-1877 partial; call C36), and the fix of `arm.yml` (`69a3e74c`:
  install `qemu-system-arm`). Read the gate of the head of `main` first.
* `kvm.yml` run 47349668712 (`only=disk`, on `234685d6`): experiments
  482, 486, 487 and 491 pass under KVM; experiment 483 failed clauses 4
  and 8. Clause 8 was a stale match (fixed in the experiment). Clause 4
  is a defect, T-2221: the line of the boot bound reaches stdout.
* `wip/machine-state` (T-1994 steps a to d, the saved state of the kernel
  of the image) is merged on `main` (2026-12-04). Experiment 491 (8 of 8)
  and experiment 486 (7 of 7) passed under TCG as uid 1000. The KVM
  proof is the jobs `disk` and `init` of `kvm.yml`.
* The session of 2026-12-04 (account `AvalynSouvlaki`) cannot dispatch a
  workflow: the probe answered "Actions has been disabled for this user"
  (HTTP 422), and its pushes start no workflow. Each run goes through an
  issue `[gh action] requested` (`AGENTS.md`, section 9, item 5).
* The lane `cross-arch` is merged (T-2123: `--podvm-balloon` in place of
  `PODVM_MACHINE_BALLOON`, refused by name on each other tier; a program
  under a volume of a machine run is not checked in the image; T-2121
  reviewed; T-2140 recon in its Premise). Experiment 510 and the
  `kvm.yml` job `touch` give the first-touch clause of T-2123 under KVM.

## Next steps, in order

0. Request #759 ran `gate.yml`, `kvm.yml` (each job, `windows=2025`) and
   `arm.yml` on the branch `claude/elegant-wozniak-oif1dh` at `bd401725`:
   gate 47392215966, kvm 47392222352, arm 47392229407 (passed). Under
   KVM the jobs `disk`, `touch`, `incusvm`, `guest`, `cgroup`, `incus`,
   `mem`, `nonroot` and `arch` passed (T-2221 and T-2123 are done). The
   job `init` passed 465 and 468, and its step of 469 found no kernel
   (fixed: it takes the podos kernel). The job `hosted` failed experiment
   507 clauses 1 and 2 (T-1994: no notice of the root disk on the route
   of a saved state). Read the jobs `windows` and `install` (experiments
   508 and 509: the KVM clauses of T-1869, T-1870, T-1872, T-1877) and
   the gate when they end. The next request: `kvm.yml -f only=init` and
   `-f only=hosted`, after the fix of 507.
1. T-2222 (P1) is fixed on `main` (partial: the hosted proof `kvm.yml
   -f only=init`). The cause was T-2105, not the range: `exec` stayed in
   the caller's user namespace, because the record of `run -d` names the
   outer process, whose mount namespace is the caller's. `exec` now joins
   the user namespace that owns the init's PID namespace first. T-2221
   (P2) is fixed on `main` (partial: `kvm.yml -f only=disk`, experiment
   483 clause 4): the guest's end line found no port with the podos
   `pvm-guest` kernel (the virtio port `podvm.err`), and its fallback wrote
   on the console; a marked console line now goes to podvm's stderr. Two
   findings stay open: experiment 483 clause 8 failed in CI and passes
   under TCG (cause not known), and the 9p failure of the init
   (`init.rs`) still writes on the console with no marker.
2. Post the podrunner replies of the hosted snapshot
   (PodUtils/podrunner#277, #189, #296, #313, #316) when T-1994 is done
   (T-1996 and T-1999 are done).
3. Cross-architecture: T-2120 (the podos bundle `kw.cache=build` into the
   unkernel runner), T-2124, T-2117, then T-2125 (call C32: T-2140
   first). The repin to `podos-20261203-ac8389b` waits on COORD-295 (#742);
   #739 waits on podos `qemu-pcache` and `qemu-pcid`. The translation-cache
   test builds of static-pkgs expire on 2026-12-16 and 2026-12-17.
4. Probe the dispatch right (`AGENTS.md`, section 9, item 5). Dispatch
   the gate after each merge to `main`. Push less often while a gate runs:
   each push cancels the gate of the push before it.
5. Sweep the open issues (`AGENTS.md`, section 8, item 7). Open asks:
   COORD-297 to COORD-308 (#744 to #755): COORD-307 (#754, pod-enter's
   subordinate range, T-2220) and COORD-308 (#755, the RDP check and the
   TCG lines of a Windows guest) are new. T-2203 (the catalog of
   `pod-services`, 569 344 bytes) waits on COORD-298 (#745).
6. The rest of the work order of `TODO/PROGRESS.md`: T-2070 (OR-B38-15
   and three podcrates items), T-2108 (a ruling of the owner), the
   Windows guest plan (T-1873 part b, T-1874, T-1898, T-1900), T-2220.
