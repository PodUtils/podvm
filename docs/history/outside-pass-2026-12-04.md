# Outside pass, podvm candidate of `4ff3c018` (2026-12-04)

The thirteenth outside pass (T-2250). A fresh agent of the Housekeeper
role (Sonnet 5.5) had the bundle of `scripts/qa-bundle.sh` only, on a test
machine of the fleet (PodUtils/podvm#761) that holds no checkout. Its brief
gave the objective, the time (about 3 hours) and the way in, and no
source, history or prior findings. Its only tool for the work was an SSH
command to that machine. The pass is blind by the brief and by the
machine; the agent itself ran on the host of the checkout, and its brief
forbade a read there. The lead wrote this file from the report of the
agent.

## Host and binary

- `sha256sum -c SHA256SUMS`: OK. The candidate: commit `4ff3c018`; SHA-256
  of the binary `f2ce65950dfd79ec6d9df0c139c5ab86d3028aaa53462f88f51bc6adced8cc1c`
  (`version` prints 0.2.0-beta.42: the bump comes at the release).
- Debian 13 in an incus container, Linux 6.12.118, 4 vCPU, 12 GiB, Docker
  26. No `/dev/kvm`, no QEMU of the host, no `newuidmap`. The tester ran
  podvm as uid 1000 on the host (`mode=namespace`) and in Docker
  containers that it made: `--user 1000` with the default seccomp
  (userland); `--user 1000 --cap-drop ALL --read-only --security-opt
  no-new-privileges` with a seccomp that denies `unshare`, `mount`,
  `ptrace`, `chroot`, `setns`, `mknod`, `chown`, `fsopen` and
  `move_mount` and gives `ENOSYS` for `clone3` (userland); `--user 0
  --cap-drop ALL` (userland); seccomp and AppArmor unconfined
  (namespace); a seccomp that kills on `unshare`, `setns` and `clone3`
  (userland).

## Findings

The severity is the tester's: P0 a crash, data loss or an escape; P1 a
documented feature that does not work; P2 a wrong message, exit code or a
gap against the manual; P3 cosmetic.

| Finding | Sev | Command and constraints | Expected | Actual |
| --- | --- | --- | --- | --- |
| QA-B43-01 | P0 | `env -u HOME podvm images` (also `HOME=`, a relative `HOME`; also `run`, `ps`, `probe`, `doctor`, `system info`) as a uid with no entry in `/etc/passwd` (`docker run --user 4242`) | With `HOME` unset podvm takes the home of `/etc/passwd` (the manual, `PODVM_STORE`); with no entry, one line and 125 | `Segmentation fault`, exit 139, no line. Not seen with an entry, with `PODVM_STORE` or with `XDG_DATA_HOME` |
| QA-B43-02 | P2 | `run -d`, `start`, the first `probe` or `doctor`, as uid 1000 on the host | No file stays | Each leaves `/tmp/nodprobe-HEX16`, a character device `1,3` of mode 0600 (34 after the session). The host refused to remove them (EBUSY or EPERM), also for root |
| QA-B43-03 | P3 | `run --rm busybox sleep 30 &`, then `kill -9` of podvm | No file stays | One empty `staging/memo-2-N.tmp` of the store stays for each `kill -9`; a later run does not remove it |
| QA-B43-04 | P2 | `docker -H unix:///x ps`, `--debug`, `-D`, `--host=`, `-l debug`, `--context foo` (podvm called as `docker`) | A global flag of docker is taken or refused as a flag (125) | "podvm: -H: podvm has no such command, and neither does the parity table", exit 1 |
| QA-B43-05 | P2 | `run --env-file <(echo X=1)`, `--env-file /dev/null` | A readable path is taken, as by docker | "--env-file "/dev/fd/63" is not a file", 125 |
| QA-B43-06 | P2 | `run -P`, `--sig-proxy=false`, `--label-file F` | Each docker flag has a row in the parity table (the help says so) | "unknown option ... no row in the parity table", 125. The no-op values (`--restart no`) are refused too |
| QA-B43-07 | P3 | `images -q` with two tags on one image | Each ID once, as docker | The ID prints once for each tag |
| QA-B43-08 | P3 | `cp cc:/tmp/f.txt ''` | An empty destination is an error | The file lands in the working directory |
| QA-B43-09 | P3 | `pull localhost:5000/bb:1` against a registry of plain HTTP | A hint to `--insecure-registry` | "tls failed: received corrupt message of type InvalidContentType", 125; with `--insecure-registry` the line "did not answer over HTTPS ... use http://" prints twice |
| QA-B43-10 | P3 | `run --rm --read-only busybox ...` as uid 1000 | A quiet run | Two lines "the namespace rung keeps the image's /dev/full" and "/dev/tty" on stderr each time |
| QA-B43-11 | P3 | `script -qc "podvm run --rm -t busybox tty" /dev/null \| od -c` | `\r\n` once | `/dev/pts/0\r\r\n` |
| QA-B43-12 | P3 | `doctor` with a directory of `PATH` that the user cannot read | "no qemu on PATH" | "fail qemu-system-x86_64 --version=EACCES" |
| QA-B43-13 | P3 | `pull` or `rm` with no argument | One line | The whole usage on stderr, exit 1 |
| QA-B43-14 | P3 | `run --rm busybox env` | A clean environment | `LD_PRELOAD=/.podvm/interpose.so` and `PODVM_*` (the manual documents the interposer) |

## What passed

In each container and as uid 1000 on the host: `version`, `probe`,
`pull`, `run --rm`, the exit code, `-e`, `-w`, `-u`, a pipe on stdin,
`-v`, `run -d`, `ps`, `exec`, `logs`, `stop`, `rm`, and 127 for a missing
command. The flags of `run`: `--entrypoint` (also `''`), `-i`, `-t`, `-it`
over a pty, `--tmpfs`, `--read-only`, `--hostname`, `--add-host`,
`--ulimit`, `--env-file` of a regular file, `--pull`, `--platform arm64`
and `s390x` (qemu-user), and `--podvm-tier=machine` under TCG. The
lifecycle: `create`, `start`, `restart`, `kill`, `wait`, `inspect`,
`container prune`, a launcher killed shows `Dead`, and four parallel `run
-d --name same` give one winner. Images: `pull`, `images`, `rmi`, `tag`,
`save` and `load`, `import`, `verify`, `system df`, the refs of tags,
digests, five registries, a missing tag, a bad digest, `http://` with
`--insecure-registry`; a changed byte of a blob is found by `verify`,
`run` and `pull`. `cp`: `..`, links absolute and relative stay in the
root, a host link is refused, `-r`, `-`, a file of 100 MB. Failures: the
exit codes 125, 126, 127, 1, 143 and 139 match the table; a non-UTF-8
argument, a bad template, size, ulimit, hostname or volume is refused with
no panic; a full disk is refused before the write.

## Gaps

No `/dev/kvm`, incus, runsc, unkernel or Windows guest; no `newuidmap`,
so no subordinate range; no raw-mode terminal; no registry login.
