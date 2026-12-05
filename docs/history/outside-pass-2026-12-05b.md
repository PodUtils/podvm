# Outside pass, podvm candidate of `b77fce73` (2026-12-05)

The fifteenth outside pass (T-2261), on the candidate of the beta after
0.2.0-beta.42, with the fixes of the fourteenth pass (T-2260). A fresh
agent of the Housekeeper role (Sonnet 5.5) had the bundle of
`scripts/qa-bundle.sh` only, on a test machine of the fleet
(PodUtils/podvm#773) that holds no checkout. Its brief gave the objective,
the time (about 90 minutes), the way in, and a list of areas to cover
first (the user and the home, `cp`, `save` and `load`, `image rm` and
`verify` of two platforms, `inspect`, `exec`, a SIGKILL of `run --rm`),
with no expected result, no source and no prior finding. Its only tool for
the work was an SSH command to that machine. The lead wrote this file from
the report of the agent.

## Host and binary

- `sha256sum -c SHA256SUMS`: OK. The candidate: commit `b77fce73`
  (`version` prints 0.2.0-beta.42: the bump comes at the release).
- Debian 13 in a container of the fleet, Linux 6.12.118, 4 CPUs, 12 GiB,
  Docker 26.1.5, no `/dev/kvm`, no `newuidmap` (`/etc/subuid` has a range
  for the user `qa`, uid 1000). The tester ran podvm as `qa` with `HOME`
  set, unset, empty and relative (`namespace`); as root; as uid 4242 with
  no entry in `/etc/passwd`; and in Docker containers as uid 1000 or 4242
  with `--cap-drop ALL`, no-new-privileges, a seccomp that denies the
  namespace and mount calls, and `--read-only` with a tmpfs (`userland`).

## Findings

The severity is the tester's. No P0 and no P1.

| Finding | Sev | Command and constraints | Expected | Actual |
| --- | --- | --- | --- | --- |
| QA-B45-01 | P2 | `exec -u 405 c1 sh -c 'echo $HOME'` (also `-u daemon`, `4242:4242`, `1000`), namespace and userland | The home of the entry, as `run -u` gives it and as docker gives it | `/root` each time; `run -u` is right |
| QA-B45-02 | P2 | `run --rm -u 405 alpine:3.20 id`; `-u 1000`; `exec -u 405` | docker: the primary group of the entry (`gid=100(users)`), `gid=0` for a uid with no entry | `gid=405`, `gid=1000`; `-u 405:100` is right |
| QA-B45-03 | P2 | `rmi ID` of the arm64 record of a tag pulled for amd64 and arm64 | The arm64 record goes; the manual: `rmi` removes each blob that no image reaches | The tag goes for both platforms; the blobs of amd64 stay until `image prune` after its grace of 10 minutes |
| QA-B45-04 | P2 | `save -o /nonexistent/x.tar IMG`, `-o DIR`, `-o /dev/full`, a missing blob | The manual: a refusal after the flags parsed exits 1 (`load` gives 1) | 125, with "(os error N)" in the line |
| QA-B45-05 | P3 | `exec -t c1 sh -c 'echo $TERM'` | `xterm`, as `run -t` and docker | empty |
| QA-B45-06 | P3 | `run --rm IMG sh -c 'hostname; cat /etc/hostname'` | The same value twice | The host name, then `localhost` |
| QA-B45-07 | P3 | `run --rm alpine id` in the userland rung | docker: `uid=0(root)` | `uid=1000 gid=0(root)`, with no note on stderr |
| QA-B45-08 | P3 | `load -i` of a tar with one changed byte | The manual: the bytes are discarded | The load fails (1), and the bytes stay in the store under their real digest |
| QA-B45-09 | P3 | `inspect IMG` and `images` with a config blob replaced by `{}` | The refusal of `run` or a warning | `Config` all null, exit 0, no warning |
| QA-B45-10 | P3 | `verify TAG` after three pulls of one tag | One block of provenance for each image | The same block three times; a `MISMATCH` line does not name the platform |
| QA-B45-11 | P3 | `tag busybox:1.36 my/t:v1` (two platforms); `save busybox:1.36` | docker's `tag` keeps each platform | One platform, with no line; the manual says that `tag` points at one manifest |
| QA-B45-12 | P3 | `restart -t 1`, `logs -t`, `logs --since`, `ps -n`, `ps -s`, `load -q`, `inspect --platform` | docker's flags | Refused by name, 125 |
| QA-B45-13 | P3 | `inspect --format '{{.Config.User}}' CTR` | An empty string | `.Config has no key "User"`; also `.Config.Tty`, `.Config.Hostname`, `.Path`, `.Args` |
| QA-B45-14 | P3 | `run -e "X=$(printf '\377\376')"` | The rule of the manual: values as UTF-8 | Taken; `-w`, `--name`, `-u`, `-v` and `--env-file` refuse such bytes |
| QA-B45-15 | P3 | `run --rm IMG env` | Only the environment of the image and of `-e` | `PODVM_MEMO_FD`, `LD_PRELOAD` and three more; the manual documents them |
| QA-B45-16 | P3 | `kill -s USR1` of a payload with no handler | docker: PID 1 ignores it | The payload is not PID 1, and the signal ends it (138) |
| QA-B45-17 | P3 | `run --rm` with no image | docker: 125 | 1 (`an image is needed`, T-2250) |

## What passed

`HOME` with each shape for `qa`, root and uid 4242 (one line and 125 where
no store can be found); `run -u` with each user against docker; `cp` in
both directions with missing sources, `..`, links and streams; the round
trip of `save` and `load`, and each refusal of a damaged tarball; two
platforms in `pull`, `images` and `image rm TAG`; `verify` with damaged,
empty and missing blobs (MISMATCH or MISSING, 125); corrupt state files and
a store that is a file or read-only; `inspect` of `.Name`,
`.Config.Entrypoint` and `.Config.Cmd` against docker; `exec -w`, `-e`,
`-i`, `--env-file` and its exit codes; a SIGKILL of `run --rm` on each rung
(the next command takes what stays); names, parallel pulls and runs;
volumes, `--read-only`, env files, `-h`, `--add-host`, `--ulimit`, `-i`
with 5 MB, `-t`, `ps`, `logs -f`, `stop -t`, `kill`, `wait`, `rm -f`,
`container prune`, `system df`; arm64, arm/v7, riscv64, s390x and ppc64le
through qemu-user, and 386 natively; argv that is not UTF-8. No panic and
no crash.

## Gaps

No `/dev/kvm` or qemu-system (the machine tier, Windows, incus, runsc,
unkernel), no `newuidmap` (no drop of `-u` to a subordinate id), no
delegated cgroup2 subtree, no registry login or plain-HTTP registry, no
real terminal.
