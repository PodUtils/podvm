# Handoff

The state of unfinished work, for a session with no memory of the last one.
Read `AGENTS.md` first, then this file, `TODO/PROGRESS.md` and
`docs/decisions.md`. Remove a line when its work is done. Remove the file
when no line is left. Git and the record keep finished work.
Pitfalls that outlast a session are in [development](development.md#pitfalls).

## State

* `v0.2.0-beta.41` is the newest release. Each change after it is in the
  `## Unreleased` sections of `CHANGELOG.md`.
* A root payload on the namespace rung gets no controlling terminal for
  `run -it` (job control is off; Ctrl-C works). COORD-188 (#584) names the
  place in `launch::spawn_with`.
* The hosted proof of T-1998 (an OCI image with a kernel as an incus VM,
  `kvm.yml` with `-f only=incusvm`, experiment 492) does not pass. The first
  `run -d` prints no line until the bound of the experiment (1500 s), while
  the boot wait of podvm is 180 s: the time goes before the boot. The
  experiment runs with `--verbose` and lists the state of incusd when clause
  1 fails.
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

## Next steps, in order

0. Cross-architecture: runs 46941587733 and 46941612488 of
   `xarch-pcache.yml` measured 1.64 and 1.67 times on a hosted runner with
   the cache of the run's own first build (`docs/cross-arch.md`). Neither
   run restored the cache of the other: the save and the restore had two
   paths. Read the next dispatch of `xarch-pcache.yml` on `main`, which must
   restore the entry of run 46941587733, into T-2127. The QEMU patches
   0011 to 0014 (the variables hidden, a size cap, the guest bytes in each
   key) are on `wip/qemu-patches`; amend COORD-282 so that static-pkgs
   builds them. Then take the static-pkgs builds of COORD-281 and
   COORD-282, and the `kw.cache=build` bundle of podos into the unkernel
   runner. T-2125 (a new translator) waits for the restored-cache number.
1. Probe the dispatch right (`AGENTS.md`, section 9, item 5). Dispatch
   the gate after each merge to `main`, or request it where the probe
   fails.
2. T-1998: dispatch `kvm.yml` with `-f only=incusvm`, read the `--verbose`
   lines in the result file (the artifact `incus-vm`), find the stage that
   takes the time (the disk, the qcow2 write or the import), and give it a
   bound of its own with one line.
3. `0.2.0-beta.42`: take the podcrates tag, prove experiments 489 and 490
   with no OPEN row, run a blind QA of the candidate, and run the gate of
   the beta (`docs/maintenance.md`, "Releases"). Then answer each ask of
   podrunner that the beta delivers (T-1968, T-2101, T-2103, T-2104,
   T-1991, T-1994, T-1998, T-2105, T-2106).
4. Sweep the open issues (`AGENTS.md`, section 8, item 7), and take each
   podcrates tag that answers a COORD issue.
5. The open rows of T-2070, T-2087, T-2100 and T-2108, then T-1990, T-2088,
   T-2054 (items 2 and 3), and the work order of `TODO/PROGRESS.md`.
