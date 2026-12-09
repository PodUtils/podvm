# Handoff

The state of unfinished work, for a session with no memory of the last one.
Read `AGENTS.md` first, then this file, `TODO/PROGRESS.md` and
`docs/decisions.md`. Remove a line when its work is done. Remove the file
when no line is left. Git and the record keep finished work.
Pitfalls that outlast a session are in [development](development.md#pitfalls).

## State (2026-12-09, the second session of the day)

* `0.2.0-beta.44` is the version on `main` (2026-12-09): its gate passed on
  the candidate `4257b581` (gate, workloads, nightly trial, arm, the
  integration tests as uid 1000, the seventeenth outside pass T-2314).
  `release.yml` takes the version commit; if the tag `v0.2.0-beta.44` does
  not exist, read the run of `release.yml` first. Push nothing to `main`
  while it runs (call C22).
* The branch `t2272` (local in the session of 2026-12-09, not pushed) holds
  `podvm box` (T-2305, T-2306, T-2310 partial); it puts the binary 31 640
  bytes under the ceiling. Push it as a branch before the session ends, or
  apply it to `main` after the release with a call on the ceiling.
* podvm takes podcrates `v0.91.0` (T-2297 done; COORD-326, #810). podcrates
  cuts `v0.92.0` next (PodUtils/podcrates#323, COORD-179): it holds the asks
  of #745, #762, #794 and #806. Take it when its COORD `(to all)` comes.
* T-2296 (P1) is on `main`: the default NIC of the machine tier gets
  `host-loopback=off` where the QEMU accepts it (a probe of each QEMU, not
  the help, which QEMU 11.1 does not give). The store QEMU that podcrates
  pins (`podos-20261204-30d303b`) does not have the option. COORD-327 (#811)
  asks podcrates for a pin of `podos-20261208-22f8048` or later. After that
  take, run experiments 444, 412 and 421 on `kvm.yml` with the store QEMU.
* T-2288 (the Colab-like CI host) has its first green `colab.yml` run
  (48291199161). The cause of the `pivot_root` EPERM was Docker's default
  seccomp profile, not AppArmor (`scripts/dev/pivot-probe.sh`, run
  48283782347). The job now uses Docker's default seccomp plus
  `pivot_root`, and the refusal of a uid-0 payload under the default
  seccomp is its own gated case. COORD-325 (#809) gives podcrates the cause.
* T-2285 stays partial: the guard of `PODVM_PROC=require` and the single
  `/proc` line for uid 0 are done (`9fcb5706`); the bind at EACCES,
  `--podvm-proc`, the `proc:` field and the run of uid 1000 remain.
* The owner filed #812 (a gVisor systrap rung, T-2301) and measured the UML
  rung on Colab (#715, #716, #729, #793, #801). The work order has T-2131
  and T-2301 after the current faults.
* The size ceiling is 10 250 000 bytes (call C38, 2026-12-09); `main` was
  about 10 125 000 bytes in CI (an estimate). A raise is a call with its
  delta; the cut of `pod-services` comes with podcrates `v0.92.0` (#745).
* Each worker's own Cargo target directory takes 2 to 13 GB: remove it when
  its branch is on `main` (the disk filled once on 2026-12-09).
* T-2303 has its runsc half in CI (`colab.yml` run 48339040812); a run of
  the unkernel tier remains. T-2286 (a mapped user namespace for a host
  root) is partial on `main`: `PODVM_USERNS_RANGE=1` for a foreground run;
  `run -d`, `create` and `start` wait for podcrates#318 in `v0.92.0`.
* `runs.py` of the watchers gets HTTP 403 from the forge at times (the keyless
  limit); read the runs with authenticated `gh` then.

## Next steps, in order

1. Read the gate run of `main` after this handoff. A red run that the
   record does not know is first.
2. The take of podcrates `v0.92.0` when it comes; then close #745, #762,
   #794 and #806 where their use is on `main`; and the pin of #811.
3. The rest of the work order of `TODO/PROGRESS.md` (T-2265, T-2269
   criterion 4, T-2219, T-2220, T-2272 to T-2275, T-2286, T-2303, T-2304,
   then T-2131 and T-2301).
