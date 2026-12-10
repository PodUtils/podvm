# Handoff

The state of unfinished work, for a session with no memory of the last one.
Read `AGENTS.md` first, then this file, `TODO/PROGRESS.md` and
`docs/decisions.md`. Remove a line when its work is done. Remove the file
when no line is left. Git and the record keep finished work.
Pitfalls that outlast a session are in [development](development.md#pitfalls).

## State (2026-12-10, 15:30 UTC)

* `v0.2.0-beta.45` is the newest release (2026-12-10, release run
  48538777681, the tag on `1210219`; the nightly run on the tag 48540201143
  passed). Its gate: the candidate `9a072f9` passed the gate,
  `workloads.yml`, the nightly trial, `arm.yml`, the uid-1000 step (60
  binaries) and the eighteenth outside pass (T-2319: no P0, no P1). Each
  change after it is in the `## Unreleased` sections of `CHANGELOG.md`.
* In flight at this handoff: a worker on T-2017 and T-2002 (the init of
  the image with a range and a delegated cgroup2 subtree) on the fleet
  machine of request #831; its worktree `.claude/worktrees/t2017` had no
  change yet. If the session ended, release #831
  (`sh scripts/test-machine.sh release PodUtils/podvm#831`) and start the
  entries again. `kvm.yml` `only=init` run 48575077614 on `e342ecf` (the
  box after T-2274) was in progress: read it first.
* Backup: the local branches with commits that `git cherry` does not find
  on `main` are pushed as `wip/NAME` (boxverbs2, colab23, itest, ktest,
  notice, rtest, t2130, t2220, t2272, t2289, t2292, t2293, t2299, t2302).
  Most are the branches of workers whose work is on `main` with another
  patch (a resolved conflict); check before you take anything from them.
* T-2274 (`~/.config/podvm/config.toml`, `[caps]`, `extends`, `[setup]`
  behind `--trust-repo`, `box provision`) is on `main`; COORD-338 (#830)
  tells podcrates that `podvm box` is out and asks for its `.podvm.toml`
  and one parser.
* After the release: the data of a box (T-2306, T-2310: `box rm
  --keep-data`, `volumes`, `rebuild`), the exec port of a new guest
  (T-2320 done), the podvm part of the hardening of #714 (T-2113 partial:
  `isolation_grade` in `probe --json`, `--report` and `inspect`;
  `ipv6=off` on the brokered NIC; one escape of the commas of each QEMU
  value). COORD-336 (#828) asks pod-enter for a network namespace, an IPC
  namespace and a default seccomp filter; COORD-337 (#829) asks podcrates
  for the gvx rung (`gvx-0.37.10002026120700` of static-pkgs is out).
* podvm takes podcrates `v0.93.0` (T-2318 done) after `v0.92.0` (T-2315 partial, on `main` since
  2026-12-10): the handles of `pod-services` (#745), the scratch of the
  census (#762), the store QEMU with `host-loopback` (#811, T-2296 done:
  `kvm.yml` run 48449388667), and the nested lock (#794, T-2279 done: podvm's
  guards removed, proven as uid 1000 with a range on a fleet machine).
  Remaining: #806 ask 1 (the outcome of `/proc` in the banner; COORD-333,
  #823, asks pod-enter for it). COORD-331
  (#818) gives the take to podcrates; this session cannot write to
  PodUtils/podcrates, so no comment is on PodUtils/podcrates#328.
* T-2304 is done (five passes of experiment 479 in a row).
* The sweep of the COORD rows (2026-12-10) closed #739, #742, #743, #750,
  #751, #753 and #810; each other open row waits on a peer or a take.
* `podvm box` is on `main`: T-2307 partial (`--trust`, `--allow-degraded`,
  exit 79, and `doctor` names the rung of a box; the routes of incus and
  runsc remain), T-2312 done (`--kernel own|shared`, `--allow-emulation`,
  exit 80; proven on a KVM fleet machine, request #822), T-2317 done (a box
  counts and fetches the store QEMU on a KVM host; `inspect` of a guest
  gives its memory and CPUs), T-2308
  done (the agent-box image of the pinned podos set, about 580 MiB at the
  first box; `--bundle DIR` offline), T-2316 done, T-2309 partial (the size from the host;
  COORD-332, #819, asks podcrates for the reader of the memory), T-2305 done (experiment 521 on KVM), T-2306,
  T-2310 (now with `up`, `new`, `attach` and `stat`) and T-2274 (`.podvm.toml`) partial. A stopped box of the machine
  tier gets a new guest from its record: `podvm start` keeps its refusal of
  a stopped Linux guest (T-1750).
* The release binary is about 9 563 000 bytes in CI after the size cuts of
  T-0910 (DT_RELR for the x86_64 static PIE, a table of the dispatcher in
  `.bss`); the ceiling is 10 250 000 (call C38). COORD-330 (#817) asks
  podcrates for two more cuts.
* T-2288 (the Colab-like CI host) is green: Docker's default seccomp
  refuses `pivot_root`; the job uses that profile plus `pivot_root`, and the
  uid-0 refusal under the default profile is its own case. The nested user
  namespace for uid 0 of podcrates (#809, ask 2) comes in the tag after
  `v0.92.0`.
* T-2285 stays partial: the bind at EACCES, `--podvm-proc`, the `proc:`
  field and the run of uid 1000 remain; #806 in `v0.92.0` gives the outcome
  of the `/proc` step.
* T-2286 (a host root in its subordinate range) is partial: the range goes
  to pod-enter's plan range (`2206be4`); `run -d`, `create`, `start` and
  `restart` work, and under Docker's seccomp the root moves (the banner
  names the risk). `exec` into a running range run is refused until
  COORD-335 (#826).
* The owner filed #812 (a gVisor systrap rung, T-2301) and measured the UML
  rung on Colab (#715, #716, #729, #793, #801). The work order has T-2131
  and T-2301 after the current faults.
* A fleet machine with `--user user` and `--kvm required` gives
  `/dev/kvm` to the group `kvm` only, and the user is not in it: a worker
  runs `usermod -aG kvm user` as root there first (request #822).
* Each worker's own Cargo target directory takes 2 to 13 GB: remove it when
  its branch is on `main` (the disk filled once on 2026-12-09). A worker
  that changes `/etc/subuid` of this host for a proof must remove it again:
  its absence is the normal state here, and a stray file changed the
  uid-1000 step of the gate of the beta (T-2313).
* A background job that pushes must wait for a green gate, not only the
  local checks (a red gate was pushed over once on 2026-12-09).
* `runs.py` of the watchers gets HTTP 403 from the forge at times (the keyless
  limit); read the runs with authenticated `gh` then.

## Next steps, in order

1. Read the gate run of `main` after this handoff. A red run that the
   record does not know is first.
2. The result of the worker of T-2017 and T-2002 (above), or its restart.
   Then the answers of podcrates: COORD-333 (#823, the outcome of `/proc`),
   COORD-335 (#826, `exec` into a range run), COORD-336 (#828, the network
   namespace), COORD-337 (#829, gvx), COORD-338 (#830); the frame filter of
   #796 in the next tag closes T-2283. #814 waits for `boot_requirements`
   of podos.
3. The rest of the work order of `TODO/PROGRESS.md` (T-2265, T-2269
   criterion 4, T-2219, T-2272 and its children, T-2275, T-2285, T-2286,
   then T-2131 and T-2301).
