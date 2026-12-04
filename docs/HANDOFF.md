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

* `main` is green at `7d44b27b` (gate 47272270102, 2026-12-04): the
  release `podvm` is 9 509 432 bytes, 290 568 under the ceiling (one xz
  stream of the three interposers, T-0910). The `guest` job of `kvm.yml`
  passed (run 47270478310), with the podos kernel under KVM (T-2197).
  The hosted arm64 runner has no `/dev/kvm`: the arm64 KVM boot needs the
  fleet.
* Three lanes were running at the end of the session of 2026-12-04, each
  in `.claude/worktrees/NAME` on `work/NAME`, with a backup on
  `wip/NAME` or `wip/NAME-snap`: `hosted-snap` (T-1994, T-1996, T-1999),
  `qa-beta31` (T-1938, T-1940, T-1941, T-1952) and `userns-uid`
  (T-1911). Where a worktree is gone, start again from its `wip/` branch.

## Next steps, in order

0. Merge the three lanes above when each proves its entries; post the
   podrunner replies of the hosted snapshot (PodUtils/podrunner#277,
   #189, #296, #313, #316) when T-1994, T-1996 and T-1999 are done.
1. Cross-architecture: T-2120 (the podos bundle `kw.cache=build` into the
   unkernel runner), T-2124, T-2117, then T-2125 (call C32: T-2140
   first). The repin to `podos-20261203-ac8389b` waits on COORD-295 (#742);
   #739 waits on podos `qemu-pcache` and `qemu-pcid`. The translation-cache
   test builds of static-pkgs expire on 2026-12-16 and 2026-12-17.
2. Probe the dispatch right (`AGENTS.md`, section 9, item 5). Dispatch
   the gate after each merge to `main`. Push less often while a gate runs:
   each push cancels the gate of the push before it.
3. Sweep the open issues (`AGENTS.md`, section 8, item 7). Open asks:
   COORD-297 to COORD-305 (#744 to #752). T-2203 (the catalog of
   `pod-services`, 569 344 bytes) waits on COORD-298 (#745).
4. The rest of the work order of `TODO/PROGRESS.md`: T-2070 (OR-B38-15
   and three podcrates items), T-2108 (a ruling of the owner), the
   Windows guest plan (T-1861 first).
