# Handoff

The state of unfinished work, for a session with no memory of the last one.
Read `AGENTS.md` first, then this file, `TODO/PROGRESS.md` and
`docs/decisions.md`. Remove a line when its work is done. Remove the file
when no line is left. Git and the record keep finished work.
Pitfalls that outlast a session are in [development](development.md#pitfalls).

## State

* `v0.2.0-beta.43` is the newest release (2026-12-05, request #781 on
  `92d6e589`; the version commit is `ff609e5a`). Each change after it is in
  the `## Unreleased` sections of `CHANGELOG.md`. COORD-200 (#596) and
  COORD-203 (#599) tell podrunner that T-1994 is in it.
* T-2017 Prove: experiment 465 clause 12 needs a host whose user has a
  subordinate id range. Clauses 2 and 3 (cgroup2 limits, the runsc and
  machine tiers) are open.
* podvm takes podcrates `v0.89.0` (T-2236, partial: `hybrid_first` of
  `pod-tls` and the repin of `podos-kernels` to `podos-20261204-36fdae2`
  with `native-arm64` stay). The machine tier now boots the guest kernels
  of `podos-20261203-ac8389b`. The release `podvm` was about 24 KB under
  the size ceiling (estimate). T-2235 (the `v0.87.0` items) is done and in
  `v0.2.0-beta.43`; #683 and #684 are closed.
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

* `main` is green at `92d6e589` (gate 47507296834, 2026-12-05), the head
  of the release of `v0.2.0-beta.43`. Read the gate of the head of `main`
  first.
* Branches on 2026-12-05: keep `main`, `archive/podbox-worktree` (never
  delete it), `claude/elegant-wozniak-oif1dh` (the ref of each
  `[gh action] requested` block) and `wip/qemu-patches` (5 commits of
  patches that are not on `main`). Each other `wip/*` branch has no commit
  that `main` needs, and the owner removes them.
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

0. The release run of `v0.2.0-beta.43` passed (47508551686: the binaries,
   their signatures and the image). Next: T-2262 (the mailbox of
   ValidationOS misses its agent at times) and T-2265 (an install that
   stops in "copying files" waits 2 h), both of `kvm.yml`.
1. The sixteenth outside pass (T-2263) and its fixes are in the beta; the
   suite as uid 1000 found T-2267 and the gate of the version commit found
   T-2268, both fixed. A seventeenth blind pass takes the next candidate.
2. podrunner takes T-1994 (#596, #599); close each when podrunner lists
   the take.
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
