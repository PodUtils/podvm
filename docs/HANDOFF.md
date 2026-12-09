# Handoff

The state of unfinished work, for a session with no memory of the last one.
Read `AGENTS.md` first, then this file, `TODO/PROGRESS.md` and
`docs/decisions.md`. Remove a line when its work is done. Remove the file
when no line is left. Git and the record keep finished work.
Pitfalls that outlast a session are in [development](development.md#pitfalls).

## State (2026-12-09, the end of the session)

* `v0.2.0-beta.43` is the newest release (2026-12-05). Each change after it
  is in the `## Unreleased` sections of `CHANGELOG.md`.
* The owner stopped the session of 2026-12-09. Two workers stopped in the
  middle of their work. Their trees are on the branches `wip/t2296` and
  `wip/t2297` (one commit each on `8723b96c`). Nobody built or reviewed
  them. Rebase each one onto `main`, finish it, run the checks and
  `cargo test --workspace`, and apply it to `main`. Leave the `wip/*`
  branches as they are (AGENTS.md section 3).
  * `wip/t2296` (T-2296, P1 through T-2283): the default user-mode NIC of
    the machine tier gets `host-loopback=off` where the QEMU has the option
    (a new module `loopback` of the guest reads `-netdev user,help`
    once for each QEMU). A proxy of the payload on `localhost` becomes
    `10.0.2.101:PORT` with a forward. The CHANGELOG text is written. Open:
    the build, the tests, experiment 444 on KVM, and the pin of the podos
    release (`podos-20261208-22f8048` or later). podcrates pins the podos
    release, so the store QEMU gets the option only through a podcrates
    release; if `v0.91.0` does not pin it, ask by a COORD `(to podcrates)`.
    Then close #795.
  * `wip/t2297` (T-2297): the take of podcrates `v0.91.0`
    (PodUtils/podcrates#321). Done: the bump of each `pod-*` dependency,
    both `Cargo.lock` files, `issue-sync.yml`, `docs/code-map.md` and
    `docs/hosted-sessions.md`. Open: the build, each breaking change of
    the release notes of podcrates `v0.91.0`, the size against the ceiling of
    10 100 000 bytes (experiment 110), the CHANGELOG section, and the
    COORD `(to podcrates)` of the take. The tag settles #744, #764, #767,
    #768, #797 and the asks 1 and 2 of #789; close each when its use is on
    `main`.
* Gate run 48260404488 (`8723b96c`) failed in "TODO index and citations":
  plant 26a missed, because `2c45aaa7` (T-2070) admits `--privileged`.
  The plant now names `--volumes-from`, which the parity table refuses. A
  run by hand of the planted edit gives the line of the check.
* T-2262 (the stall of a ValidationOS boot): the fix of the watch is on
  `main` (`993ec989`: a stall against a slow boot, by the growth of the root
  disk and the ticks of the vCPUs; a bounded stop; separate paths for the
  second boot). The seam of experiment 392 has the outer bound 650 s
  (`23aa6207`). `kvm.yml` `only=windows` run 48262945939 runs on
  `23aa6207`: read it. The proof needs three passes in a row. Remaining: a
  watch from the start of the emulator where the firmware prints no line,
  and the evidence of a run that SIGTERM ends.
* T-2288 (a Colab-like CI host, partial): `colab.yml` run 48260404466
  failed in its own probe of the profile, not in podvm (see the entry). The
  probe is fixed on `main`. Run 48264520563 then found three faults of
  podvm on that host (see the entry): a uid-0 run exits 125 (`pivot_root`
  EPERM, and no chroot rung for uid 0), the /proc line prints twice, and
  `PODVM_PROC=require` does not refuse first. These are P1 through T-2285.
* T-2299 (new): three pty tests fail on a host in an Incus container (the
  test machines are of this kind), on old bases too. Do not take such a
  failure as a regression until T-2299 is done.
* T-2285 (P1, #798) stays partial. Its first step is done: the run goes
  on with no `/proc` and one line. The bind at EACCES, `--podvm-proc`, the
  `proc:` field of `--report` and `inspect`, and the run of uid 1000 on the
  Colab-like host remain.
* This session released the test machines of requests #788 and #807.
* The issue catalogue is #787. Its comment of 2026-12-09 gives the state of
  each open COORD issue.

## Next steps, in order

1. Read the gate run of `main` after this handoff, `kvm.yml` run
   48262945939, and the faults of `colab.yml` run 48264520563 (T-2288). A red run that the record does
   not know is first.
2. T-2297 (`wip/t2297`), then T-2296 (`wip/t2296`).
3. T-2262: two more `kvm.yml` `only=windows` passes; the two remainders.
4. The COORD answers that wait on podvm after the take (#744, #764, #767,
   #768, #797, #789 asks 1 and 2; #790 through T-2269).
5. The rest of the work order of `TODO/PROGRESS.md` (T-2269 criterion 4,
   T-2219, T-2220, T-2272 to T-2275, T-2286, T-2289 to T-2295, T-2298,
   T-2299).
