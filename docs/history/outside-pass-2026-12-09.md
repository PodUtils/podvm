# Outside pass, podvm candidate of `ec2fa04e` (2026-12-09)

The seventeenth outside pass (T-2314), on the candidate of the beta after
0.2.0-beta.43. A fresh agent of the Housekeeper role (Sonnet 5.5) had the
bundle of `scripts/qa-bundle.sh` only and an SSH lane to a test machine of
the fleet (PodUtils/podvm#816), with no expected result and no prior
finding. The pass is blind by its brief and not by its tools: the tools of
the agent could still reach the host of the checkout. The lead wrote this
file from the report of the agent.

## Host and binary

- `sha256sum -c SHA256SUMS`: OK for `podvm` (SHA-256
  `985daca2654d0b7034ef443fac8077e63f14abd3019429124e9051091265cf1c`) and
  `podvm.man`. The candidate: commit `ec2fa04e`. `version` prints
  0.2.0-beta.43: the bump comes at the release.
- Machine `eph-12091805-3d9b`: Debian 13, Linux 6.12, `/dev/kvm` open for
  writing, no sudo, no `newuidmap`, no cgroup2 delegation, no `qemu`, `man`
  or `col` on `PATH`. The tester ran as `user` (uid 1000). The probe
  selected the `namespace` rung.

## Findings

The severity is the tester's. No P0 and no P1.

| Finding | Sev | Command and constraints | Expected | Actual | Disposition |
| --- | --- | --- | --- | --- | --- |
| QA-B44-01 | P3 | `version`, `--version`, `--report` | beta.44 | 0.2.0-beta.43 | Not a fault: the bump of the version comes at the release. |
| QA-B44-02 | P2 | `run --network none IMG true`; `--network bridge` | docker: no network | 125, "--network takes broker or host" | Open. The namespace rung opens no network namespace of its own: T-2113 (#714). The gap is in [Limits](../limits.md). |
| QA-B44-03 | P2 | `run --memory 64m --cpus 1 --pids-limit 20 IMG` | the help says that the flags need cgroup2 | 125, "need a delegated cgroup2 subtree"; the help of `--pids-limit` had no word of cgroup2 | Fixed: the help says "(cgroup2)" and the rule of the flag, as `--memory` does. |
| QA-B44-04 | P3 | `run --read-only --tmpfs /t IMG sh -c 'touch /tmp/q'` | docker: EROFS | exit 0 | Documented, no change: `/tmp` is the tmpfs of the rung and stays writable under `--read-only` ([Limits](../limits.md), T-2108). |
| QA-B44-05 | P3 | `start -a c2` | docker attaches | 125, not implemented | Documented difference, no change. |
| QA-B44-06 | P3 | `rm -f nosuch` | docker: silent, exit 0 since 23.0 | one line "no such container", exit 0 | Fixed: exit 0, no line. `rm` with no `-f` keeps its error. |
| QA-B44-07 | P3 | `-u 1000:1000`, `-u nobody`; `logs`, `start` | one short note | a line of about 350 characters on each `-u` run, and the line of the missing `newuidmap` on `start` | Open, recorded: each line is true and prints once for each command that opens the namespace. A shorter text without the record id is a change of the notes of T-1911. |
| QA-B44-08 | P3 | many error lines | no internal ids | the lines cite `TODO/cli.md T-2070`, `T-1911` | By design: the lines cite the record; no change. |
| QA-B44-09 | P3 | `inspect CONTAINER` | docker's keys | dotted top-level keys (`Complete.Degraded`, `Interpose.Emulated.clone`) | Recorded: the inspect keys of podvm; no change. |
| QA-B44-10 | P3 | `man ./podvm.man` | a page | `man` and `col` missing | Not a fault of podvm: the host has no `man`. `podvm man --no-pager` works. |

## What passed

`pull`, `images` (table, `-q`, `--format`, `--digests`), `tag`, `rmi`,
`save` and `load`, `verify`; `run` with each of `--rm`, `-e`, `--env-file`,
`-w`, `--entrypoint`, `--tmpfs`, `--read-only` (root), `:ro`, `-i`, `-it`
under a pty, `--hostname`, `--timeout` (137), `--init`, `--privileged`,
`--cap-drop ALL`, `--strict`, `--pull never`, `--platform linux/arm64`,
`--report`; the exit codes (payload, 126, 127, 137, 125 for a bad
argument); the detached lifecycle (`run -d`, `ps`, `logs`, `exec`, `stop`,
`kill`, `restart`, `wait`, `rm`, `create`, `start`, `cp`); files of a volume
owned by uid 1000 on the namespace rung and on the machine tier; the
machine tier on KVM (first fetch of QEMU 11.1.3 and the kernel, a warm run
of 2.8 s, exit code 5 passed on, `-d`, `exec`, no emulator left); `probe`,
`doctor`, `system info`, `version` and the help of 31 verbs (exit 0, empty
stderr); every flag of `run --help` is in the manual. No leftover file or
process. No panic.

## Not tested

The supervise, userland, chroot, incus and runsc rungs; `-p`; `--network
broker`; cgroup limits with a delegation; login and a private registry;
volume `rm`; `update`; `-it` on a real terminal beyond `script`; `doctor
--fetch`.
