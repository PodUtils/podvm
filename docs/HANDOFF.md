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
* `wip/machine-state` (T-1994 steps a to d, the saved state of the kernel
  of the image) is merged on `main` (2026-12-04). Experiment 491 (8 of 8)
  and experiment 486 (7 of 7) passed under TCG as uid 1000. The KVM
  proof is the jobs `disk` and `init` of `kvm.yml`.
* The session of 2026-12-04 (account `AvalynSouvlaki`) cannot dispatch a
  workflow: the probe answered "Actions has been disabled for this user"
  (HTTP 422), and its pushes start no workflow. Each run goes through an
  issue `[gh action] requested` (`AGENTS.md`, section 9, item 5).
* The thirteenth outside pass (T-2250, candidate `4ff3c018`,
  [the report](history/outside-pass-2026-12-04.md)) found a P0
  (T-2251, done) and 13 more; each is fixed or documented on `main`
  but QA-B43-02 and QA-B43-12 (podcrates) and QA-B43-03 (not reproduced).
* `sh scripts/dev/uid1000-tests.sh` runs the test binaries as uid 1000
  (step 3 of the gate of a beta). Its first run found the socket path of
  a machine over 107 bytes under a deep `TMPDIR` (T-2257, done).
* The lane `cross-arch` is merged (T-2123: `--podvm-balloon` in place of
  `PODVM_MACHINE_BALLOON`, refused by name on each other tier; a program
  under a volume of a machine run is not checked in the image; T-2121
  reviewed; T-2140 recon in its Premise). Experiment 510 and the
  `kvm.yml` job `touch` give the first-touch clause of T-2123 under KVM.

## Next steps, in order

0. The fourteenth outside pass (T-2260, candidate `405cd95c`,
   [the report](history/outside-pass-2026-12-05.md)) found no P0 and no
   P1. Four worker branches of 2026-12-05 hold its fixes and the default
   of r64m on arm64 hosts (T-2126; experiment 511 in `arm.yml` run
   47461084560: 2.42 times as fast as qemu-x86_64): `work/qa-b44-id`
   (QA-B44-01, 05, 11), `work/qa-b44-docs` (02, 03, 04, 06, 07),
   `work/qa-b44-image` (08, 09, 10) and `work/r64m-default`. Merge each
   behind `sh scripts/dev/checks.sh`, and write the dispositions in
   T-2260.
1. The gate of the next beta (`docs/maintenance.md`, "Releases"): the
   gate of the head, `workloads.yml`, `nightly.yml` with `trial=true` and
   `arm.yml` (one request; `kvm.yml` has one concurrency group, so one
   `kvm.yml` dispatch for each request), `sh scripts/dev/uid1000-tests.sh`,
   the "Known gaps" of the CHANGELOG, the bump, then `release.yml`. Request
   #770 gave a green gate and both Windows install rows on `405cd95c`
   (T-2264 done).
2. Post the podrunner replies of the hosted snapshot
   (PodUtils/podrunner#277, #189, #296, #313, #316): T-1994, T-1996 and
   T-1999 are done.
3. Cross-architecture: T-2120 waits on Q14 of the decisions (no tuning
   lever closes the build clause; experiments 516 to 518). T-2124,
   T-2117, then T-2125 (call C32: T-2140 first). The repin to `podos-20261203-ac8389b` waits on COORD-295 (#742);
   #739 waits on podos `qemu-pcache` and `qemu-pcid`. The translation-cache
   test builds of static-pkgs expire on 2026-12-16 and 2026-12-17.
4. Probe the dispatch right (`AGENTS.md`, section 9, item 5). Where the
   probe fails, each run goes through a `[gh action] requested` issue on
   the branch `claude/elegant-wozniak-oif1dh` set to the head of `main`.
5. Sweep the open issues (`AGENTS.md`, section 8, item 7). Open asks:
   COORD-309 (#760, the take of `v0.89.0`), COORD-310 (#762, the census
   nodes of QA-B43-02), COORD-312 (#764, the PATH search of QA-B43-12,
   T-2255), COORD-313 (#767) and COORD-314 (#768, the pins of the
   emulators) wait on podcrates. T-2203 (the catalog of `pod-services`,
   569 344 bytes) waits on COORD-298 (#745).
6. The rest of the work order of `TODO/PROGRESS.md`: T-2070 (OR-B38-15
   and three podcrates items), T-2108 (a ruling of the owner), the
   Windows guest plan (T-1873 part b, T-1874, T-1898, T-1900), T-2220.
