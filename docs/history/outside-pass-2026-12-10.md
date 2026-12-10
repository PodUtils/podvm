# Outside pass, podvm candidate of `9a072f9` (2026-12-10)

The eighteenth outside pass (T-2319), on the candidate of the beta after
0.2.0-beta.44. A fresh agent of the Housekeeper role (Sonnet 5.5) had the
bundle of `scripts/qa-bundle.sh` only and an SSH lane to a test machine of
the fleet (PodUtils/podvm#827), with no expected result and no prior
finding. The pass is blind by its brief and not by its tools: the tools of
the agent could still reach the host of the checkout. The lead wrote this
file from the report of the agent.

## Host and binary

- `sha256sum -c SHA256SUMS`: OK for `podvm` (SHA-256
  `625c367fef149c9521196ac011df6db1346c27d93a2875d9a6dd01d990727c4a`) and
  `podvm.man`; `podvm man --no-pager` is byte-identical to `podvm.man`. The
  candidate: commit `9a072f9`. `version` prints 0.2.0-beta.44: the bump
  comes at the release.
- A machine of the fleet: Debian 13, Linux 6.12, 4 CPUs, 12 GB, `/dev/kvm`
  of the group `kvm` only (uid 1000 was not in the group: the first runs
  took TCG; the tester then added the user to the group as root through
  the lane of the fleet), cgroup v2 with no delegated subtree, user
  namespaces open, no `newuidmap`, no `qemu`, `podman` or `incusd` on
  `PATH`. The tester ran as `user` (uid 1000) in its own `HOME`.

## Findings

The severity is the tester's. No P0 and no P1.

| Finding | Sev | Command and constraints | Expected | Actual | Disposition |
| --- | --- | --- | --- | --- | --- |
| QA-B45-01 | P2 | `version`, `--version`, the head of `podvm man`, `doctor` | beta.45 | 0.2.0-beta.44 | Not a fault: the bump of the version comes at the release. |
| QA-B45-02 | P2 | uid 1000 not in `kvm`; `box --image alpine -- true`; then `usermod -aG kvm user`; a new session; `box --trust untrusted -- true` | the box sees KVM, as `doctor`, `probe` and `run --podvm-tier=machine` do | exit 79, "machine/kvm (hardware_vm): not available: open(/dev/kvm, O_RDWR)=EACCES"; `probe.json` kept its old time after `podvm probe` | Fixed (T-2319): the cache of the probe opens `/dev/kvm` again and probes again where the answer changed; `podvm probe` writes its answer into the cache. |
| QA-B45-03 | P2 | a box on `machine/kvm`: `box cp f :/tmp/f2`, `box cp :/etc/hostname hn` | the copy works, as on the namespace rung | 125, "is a linux machine, which has no guest agent ..." | Refused by name (T-2319): one line says that `cp` has no route into a guest and that the guest shares the directory of the box at the same path; `box cp --help` says the same. A copy through the directory of the box stays open. |
| QA-B45-04 | P3 | `run --podvm-tier=machine alpine nosuchcmd` | the line of the namespace rung | `/podvm-init: exec: line 0: nosuchcmd: not found`, exit 127 | Recorded: the exit code is right; the line of the guest init differs. |
| QA-B45-05 | P3 | `pull nosuchimage.invalid/x:y` | one true line | `y: Pulling from x` on stdout before the line of the DNS failure, exit 125 | Fixed (T-2319): the line comes only after the registry gives the manifest. |
| QA-B45-06 | P3 | `run` with no image; `stop`, `rm`, `inspect`, `cp` with no operand | 125, as docker for a usage fault | exit 1, "an image is needed" | Not a fault: 1 is the documented code of a refusal after the flags parsed (`EXIT_CLI_ERROR`, the manual, T-2250); 125 is the code of a bad flag. |
| QA-B45-07 | P3 | `disk ls` | aligned columns | `NAME  SIZE  USED IN USE` runs together; the sizes are bytes | Fixed (T-2319): aligned columns and sizes in MiB, as `images` and `system df`. |

## What passed

The bad flags and values of each verb (one line each, 125 or 1);
`.podvm.toml` (a bad schema, text that is not UTF-8, a file too large, an
unknown key, `..`, absolute and linked mounts, `LD_PRELOAD`, a bad memory
value and a bad name: each 125 with no box); `run` with `-e`, `-w`, `-v`
(and `:ro`), `-u`, `--read-only`, `--tmpfs`, `-i`, `-t`, `--entrypoint`,
`--hostname` and `--timeout`; the exit codes 127, 126, 7, 137 and 143; the
detached lifecycle (`run -d`, `ps`, `logs` and `-f`, `exec`, `cp`,
`inspect`, `stop`, `start`, `restart`, `kill`, `wait`, `rm`); `pull`,
`tag`, `images`, `save`, `load`, `verify`, `rmi`, `image prune`, `system
df`; `--platform linux/arm64`; the `box` family on the namespace rung
(`box`, `up`, `new`, `ls`, `stat`, `exec`, `logs`, `cp`, `stop`, `start`,
`restart`, `rm`, `attach` with no terminal) and on `machine/kvm`, with the
default image of podos (580 MiB, loaded once, resumed after a cut);
`--trust untrusted` (79) and `--kernel own` (80); the machine tier under
TCG (about 24 s for the first run) and KVM (about 6 s); `disk create`,
`ls`, `rm` and `run --disk` (data kept across runs, `:ro` held, `rm`
refused while in use). No leftover process, container, image, box or disk.
No panic.

## Not tested

The supervise, userland, chroot, incus and runsc rungs; `-p`; `--network
broker`; cgroup limits with a delegation; a private registry; a real
terminal beyond `script`; the Windows guests.
