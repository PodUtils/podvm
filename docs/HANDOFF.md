# Handoff

The state of unfinished work, for a session with no memory of the last one.
Read `AGENTS.md` first, then this file, `TODO/PROGRESS.md` and
`docs/decisions.md`. Remove a line when its work is done. Remove the file
when no line is left. Git and the record keep finished work.
Pitfalls that outlast a session are in [development](development.md#pitfalls).

## State (2026-12-08)

* `v0.2.0-beta.43` is the newest release (2026-12-05). Each change after it
  is in the `## Unreleased` sections of `CHANGELOG.md`.
* The session of 2026-12-08 can dispatch workflows directly (the probe of
  `issue-sync.yml` started a run). A test machine still goes through an
  issue `[test machine] requested` (`scripts/test-machine.sh`).
* The test machine of request #788 (`eph-12080715-e206`, a container with
  8 vCPU, 15 GiB, `/dev/kvm`) lives until 2026-12-09 07:15 UTC. It holds a
  podos native kernel in `/root/podos`, `agent-box:debian13` loaded, and
  the ValidationOS stack. Release it (`sh scripts/test-machine.sh release
  PodUtils/podvm#788`) when its work is done.
* podvm takes podcrates `v0.90.0` (T-2276, done; COORD-316, #789). The size
  ceiling is 10 100 000 bytes (call C37); the gate measured 9 833 112.
* The issue catalogue of 2026-12-08 is #787: each open issue to podvm, with
  its state. Closed since: #718, #720, #727, #731, #737, #743, #749, #752,
  #753, #755, #760, #775.
* PodUtils/podvm#782 (the machine tier with a podos kernel): T-2270 is
  done; T-2269 is proved on KVM (request #788) but for criterion 4 (a PVM
  kernel with `qboot`, which needs a PVM host); T-2276 is done; T-2271 is
  open. COORD-317 (#790) asks podos for `CONFIG_DUMMY`.
* The work that podcrates `v0.90.0` opens is planned in batches B1 to B8
  (the table is in the record of T-2276 and its COORD issues). Done: B1
  (#743, #753), B2 (#755; #748 ask 1), B3 (#752), B4 (#742 asks 3 and 5,
  #731), B5 (#730, T-2162), B6 (#749, T-2219 partial). B8 (#754, T-2220 partial; two
  reviews and two QA rounds; the residual is COORD-319, #794). Open: B7 (#751
  ask 3, the capability sets of `Plan::caps`).
* T-2265 (a): the stall rule of a Windows install is on `main` and proved
  on KVM with a bound of 300 s. T-2262: the silence watch of a mailbox run
  is on `main` (`PODVM_WINDOWS_RUN_SILENCE`). The kept evidence of `kvm.yml`
  run 48018370879 shows that the stop of both entries is the same: the
  screen stays on the logo of the firmware after it starts the root disk,
  and one vCPU spins.
* `kvm.yml` run 48018370879 (`582b048c`): each job passed but two. The
  Incus job passed again on `a7740853` (run 48026007607) after experiment
  479 waits up to 30 s for the CPU count of Incus. The ValidationOS job
  failed: runs through the mailbox that took 8 s at `43ef9b43` take about
  50 s or hang. Suspects: the RAM object that `pod_guest::plan` adds to the
  Windows argv since `v0.90.0`, or the watch of T-2262. A bisect on the
  test machine runs.

* New issues of the owner of 2026-12-08: #792 (T-2282), #793 (T-2281),
  #798 to #805 (T-2285 to T-2292; P1: T-2285, the proc fallback where an LSM
  denies a fresh procfs, and T-2287, the banner that counts a /proc that
  failed). The comment of the owner on #714 is T-2283 (P1).

## Next steps, in order

1. The regression of the ValidationOS job (above): find the commit, fix it,
   and run `kvm.yml` `only=windows` until experiments 392 and 450 pass.
2. B7 of the takes of `v0.90.0` (#751). The security entries T-2279
   (COORD-319), T-2280 and T-2283 (COORD-320, COORD-321) come first.
3. COORD-318 (#791): close it when static-pkgs lists the take of zig 0.17.1.
4. The features of #783 to #786 (T-2272, T-2273, T-2274, T-2275), after the
   items of `TODO/PROGRESS.md` before them.
5. The rest of the work order of `TODO/PROGRESS.md`.
