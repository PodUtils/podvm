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
* The lane `cross-arch` is merged (T-2123: `--podvm-balloon` in place of
  `PODVM_MACHINE_BALLOON`, refused by name on each other tier; a program
  under a volume of a machine run is not checked in the image; T-2121
  reviewed; T-2140 recon in its Premise). Experiment 510 and the
  `kvm.yml` job `touch` give the first-touch clause of T-2123 under KVM.

## Next steps, in order

0. Request #765 runs `gate.yml` and `kvm.yml` (`only=init`, `hosted`,
   `disk`) on the branch `claude/elegant-wozniak-oif1dh` at `91a99fe0`.
   Read the runs with authenticated `gh` (the forge answers 403 to
   `runs.py`). They prove T-2222 (experiment 469, the podos kernel),
   T-1994 (experiment 507) and the stricter experiment 491. Close #765
   with the results. Request #759 (2026-12-04, `bd401725`) is closed: its
   comment lists each job.
1. The worker branches of 2026-12-04 that were not merged at the end of
   the session: `work/emulators` (T-2126: r64m and arm64emu-user, ids
   T-2260 to T-2263), `work/win-install` (the Windows install leg
   `ubuntu-qemu-8g` of run 47392222352: WinPE setup ran at minute 4,
   then the guest rebooted to "No bootable option" with no image applied,
   and podvm waited the whole 2 h; ids from T-2264) and `work/uk-fifo`
   (T-2256: a tmpfs on `/tmp` for the 9p root of the unkernel tier, the
   answer of PodUtils/podos#18; close COORD-311 #763 when it is on
   `main`). Merge each behind `sh scripts/dev/checks.sh`, then a new
   candidate, `kvm.yml -f only=install -f windows=2025`, and the
   fourteenth outside pass (`scripts/qa-bundle.sh`).
2. Post the podrunner replies of the hosted snapshot
   (PodUtils/podrunner#277, #189, #296, #313, #316) when T-1994 is done
   (T-1996 and T-1999 are done).
3. Cross-architecture: T-2120 waits on Q14 of the decisions (no tuning
   lever closes the build clause; experiments 516 to 518). T-2124,
   T-2117, then T-2125 (call C32: T-2140 first). The repin to `podos-20261203-ac8389b` waits on COORD-295 (#742);
   #739 waits on podos `qemu-pcache` and `qemu-pcid`. The translation-cache
   test builds of static-pkgs expire on 2026-12-16 and 2026-12-17.
4. Probe the dispatch right (`AGENTS.md`, section 9, item 5). Where the
   probe fails, each run goes through a `[gh action] requested` issue on
   the branch `claude/elegant-wozniak-oif1dh` set to the head of `main`.
5. Sweep the open issues (`AGENTS.md`, section 8, item 7). Open asks:
   COORD-297 to COORD-312 (#744 to #764): COORD-309 (#760, the take of
   `v0.89.0`), COORD-310 (#762, the census nodes of QA-B43-02) and
   COORD-312 (#764, the PATH search of QA-B43-12, T-2255) wait on
   podcrates. T-2203 (the catalog of
   `pod-services`, 569 344 bytes) waits on COORD-298 (#745).
6. The rest of the work order of `TODO/PROGRESS.md`: T-2070 (OR-B38-15
   and three podcrates items), T-2108 (a ruling of the owner), the
   Windows guest plan (T-1873 part b, T-1874, T-1898, T-1900), T-2220.
