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

## Next steps, in order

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
