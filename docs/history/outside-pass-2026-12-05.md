# Outside pass, podvm candidate of `405cd95c` (2026-12-05)

The fourteenth outside pass (T-2260). A fresh agent of the Housekeeper
role (Sonnet 5.5) had the bundle of `scripts/qa-bundle.sh` only, on a test
machine of the fleet (PodUtils/podvm#771, released) that holds no
checkout. Its brief gave the objective, the time (about 3 hours) and the
way in, and no source, history or prior findings. Its only tool for the
work was an SSH command to that machine. The lead wrote this file from the
report of the agent.

## Host and binary

- `sha256sum -c SHA256SUMS`: OK. The candidate: commit `405cd95c`; SHA-256
  of the binary `3531f49d2c9e21940be5c0c042639beda8224fd7141bc97f5bf8458971a76d62`
  (`version` prints 0.2.0-beta.42: the bump comes at the release).
- Debian 13 in an incus container (a uid map `0 1065536 65536`), Linux
  6.12.118, 4 vCPU, 12 GiB, Docker 26. No `/dev/kvm`. The tester ran
  podvm as uid 1000 and as root on the host (`namespace`), as uid 4242
  with no entry in `/etc/passwd`, and in Docker containers that it made:
  a seccomp that denies `unshare`, `mount`, `clone3`, `setns`, `chroot`,
  `ptrace`, `mknod`, `pivot_root` and `fsopen` with `--cap-drop ALL`,
  `--user 1000` and no-new-privileges (`userland`); the default seccomp
  as uid 1000 (`userland`); root with `--cap-drop ALL` (`userland`);
  `--read-only` with a `/tmp` tmpfs (`userland`); a seccomp that denies
  `clone3` only, or `ptrace` only (`namespace`); a seccomp that denies the
  namespace calls with `CAP_SYS_CHROOT` (`chroot`); a store on a small
  tmpfs.

## Findings

The severity is the tester's: P0 a crash, data loss or an escape; P1 a
documented feature that does not work; P2 a wrong message, exit code or a
gap against the manual; P3 cosmetic. No P0 and no P1.

| Finding | Sev | Command and constraints | Expected | Actual |
| --- | --- | --- | --- | --- |
| QA-B44-01 | P2 | `env -u HOME podvm images` as uid 1000 (an entry with a home), root and uid 4242, on a host in a user namespace | The home of the entry in `/etc/passwd` (the manual, `PODVM_STORE`) | 125: "HOME is unset, empty or relative, and uid 1066536 has no home in /etc/passwd"; the uid is not the uid that `id` shows |
| QA-B44-02 | P2 | `cp k:/../../../etc/passwd out`, `cp hf k:/../../../tmp/escape` | The manual: "a `..` above the root is refused" | 0: the path stays at the root (safe), against the text of the manual |
| QA-B44-03 | P3 | `podvm load -i` of a `docker save` tarball; `docker load` of a `podvm save` tarball | - | Each refuses the other's format; `save` takes one image |
| QA-B44-04 | P3 | `cp k:/etc/hostname out` | docker's words | 1: "/etc/hostname: No such file or directory (os error 2)" |
| QA-B44-05 | P3 | `run --rm -u 1000 busybox sh -c 'echo $HOME'` | `/`, as docker for a uid with no entry | `/root` |
| QA-B44-06 | P3 | `timeout -s KILL 2 podvm run --rm --name k3 busybox sleep 100` as uid 1000 | No file stays | The container directory, its tree and a memo of the staging stay until the next command of podvm |
| QA-B44-07 | P3 | `podvm pull alpine:3.17 2>/dev/null` | The manual: progress goes to stderr | The lines of the pull go to stdout, as docker does |
| QA-B44-08 | P3 | `image rm busybox:1.36 alpine:3.20` (two platforms of alpine) | One line for each tag | "Untagged: alpine:3.20" twice |
| QA-B44-09 | P3 | `images` with a blob removed from the store; `verify` of it | The image in the list with a note; `verify` exits 1 | The image is not in the list; `verify` exits 125 |
| QA-B44-10 | P3 | `inspect C --format '{{.Config.Entrypoint}}'`, `'{{.Name}}'` | docker's fields | `.Config` has no `Entrypoint`; `.Name` is `c1`, docker gives `/c1` |
| QA-B44-11 | P3 | `exec -w /nonexist e1 pwd` | A line that names the container | The line names the image |

## What passed

Each verb of the docker surface that the brief named, on the rungs
`namespace`, `userland` and `chroot`; the exit codes 7, 126, 127, 137 and
143 and 44 for `exit 300`; a pty of `-it` with its size, its exit code and
130 for Ctrl-C; 50 MB of stdin and 200 MB of output; `--env-file`
(CRLF, `export`, a line that is not UTF-8 refused with its number);
`--label`, `--read-only`, `--tmpfs size=`, `--ulimit`, `--hostname`,
`--add-host`, `--entrypoint ""`, `--pull`; `-v :ro` with a path that is
not ASCII; signals; the machine tier under TCG; arm64, arm/v7, s390x and
riscv64 images; registries of plain HTTP, digests, Quay and ghcr; `cp`
containment and links; corrupt state files, a full or read-only store, no
`HOME`; parallel pulls, runs and names; `--help` of each of 51 verbs
against the manual, and `podvm man` against `podvm.man`.

## Gaps

No `/dev/kvm`, incus, ssh transport, Windows guest, notebook, lab,
delegated cgroup2 subtree, registry login, `:overlay`, `--device` or
`--podvm-confine`. The supervise tier was not selected.
