# Outside pass, podvm candidate of 0.2.0-beta.42 (2026-12-03)

The twelfth outside pass (T-2180). A fresh agent of the Housekeeper role
(Sonnet 5.5, high) had the bundle of `scripts/qa-bundle.sh` only, on a test
machine of the fleet (PodUtils/podvm#734) that holds no checkout, as uid
1000 with no root. Its brief gave the objective, the time (about 90
minutes) and the way in, and no source, history or prior findings. Its only
tool was an SSH command to that machine. The pass is blind by the brief and
by the machine; the agent itself ran on the host of the checkout, and its
brief forbade a read there. The lead wrote this file from the report of the
agent.

## Host and binary

- `sha256sum -c SHA256SUMS`: OK. `version --verbose`: commit
  `b6f7ffeadd0930a3ba3a6264bbbba721393b992e`; SHA-256 of the binary
  `4e36afd88c6a30e0806421240ef5aa2253bdbf09d48519199f63282ae97c8a42`
  (`--version` still prints 0.2.0-beta.41: the bump comes at the release).
- Debian 13 in an incus container, Linux 6.12.118, 4 vCPU, 6 GiB, uid 1000.
  cgroup v2 with no subtree delegated to the user; user namespaces on;
  `/etc/subuid` holds a range, but `newuidmap` is not installed, so the map
  is one id. No `/dev/kvm`, no QEMU, no incusd: the machine, emulate and
  incus tiers were not tested.
- `podvm probe`: `mode=namespace` (user, pid, uts, mount), the supervise
  tier refused (`seccomp(NEW_LISTENER)` EINVAL).

## Findings

The severity is the tester's: P0 data loss, escape or hang; P1 a wrong
result or a docker script that breaks; P2 a wrong message or a minor gap.
No P0. The disposition of each is in T-2180.

| ID | Sev | Finding | Reproduced |
| --- | --- | --- | --- |
| QA-B42-01 | P1 | `run -t` and `run -it` under a real pty: "podvm could not open a pty: No such file or directory", exit 125 (the slave is opened in another devpts than the master). `exec -it` works. | 8 of 8 |
| QA-B42-02 | P1 | `run -dit` is refused (T-1815, stated). | 3 of 3 |
| QA-B42-03 | P1 | `cp` to or from a running container: "the copy is refused: the root of the container is not a directory", exit 1. It works for a created or exited container and an image. | 12 of 12 |
| QA-B42-04 | P1 | `/tmp` is a tmpfs of each run: a file written there is gone after the run, after `start`, and after a `cp` into a created container. With `--read-only`, `/tmp` stays writable. Documented. | 4 of 4 |
| QA-B42-05 | P1 | redis and postgres exit at once: their entrypoint changes the uid, and a map of one id has no other uid (`newuidmap` absent). nginx cannot bind port 80 (host network, `ip_unprivileged_port_start=1024`). `run -d` warns of none. | 3 of 3 |
| QA-B42-06 | P1 | `rmi` of a tag that a created container uses: "Untagged", exit 0; `start` then gives "no such image", exit 125. The manual says `rmi` refuses it. | 2 of 2 |
| QA-B42-07 | P1 | Without `-i`, `run` passes the caller's stdin to the payload (docker gives none). | 3 of 3 |
| QA-B42-08 | P1 | Refused docker flags and verbs, each with exit 125 and a reason: `--mount`, `-p`, named volumes, `--network` other than host, `--restart`, `--privileged`, `--cap-add`, `start -a`, `exec -d`, `build`, `compose` and others. `volume ls` answers "volume rm: "ls" is not a subverb". | always |
| QA-B42-09 | P2 | The payload takes the caller's umask (0002), docker 0022. | 3 of 3 |
| QA-B42-10 | P2 | The host name of a run is the host's, not the container id. | 3 of 3 |
| QA-B42-11 | P2 | The payload has fd 17 open read and write on a file of the store (`staging/memo-2-N.tmp`); `/.podvm/interpose.so` is visible; `/` has mode 775. | 2 of 2 |
| QA-B42-12 | P2 | `exec -it` with stdin a pipe prints the output, then exits 129 (docker: "the input device is not a TTY", 1). | 3 of 3 |
| QA-B42-13 | P2 | A malformed image reference exits 1 (docker 125). | always |
| QA-B42-14 | P2 | Missing: `logs -t`, `--since`, `--until`; `ps --filter status=` and `ancestor=`; `ps -n`; `restart -t`; `version --format`; `inspect --type`; inspect fields `.NetworkSettings`, `.HostConfig.AutoRemove`, `.Config.Hostname`, `.Config.User`; `.State.ExitCode` prints `-` while running. | always |
| QA-B42-15 | P2 | `--tmpfs PATH` with no `size=` is a directory of the store, not a tmpfs (documented). | always |
| QA-B42-16 | P2 | Lines that docker does not print: `cp: N bytes`, the `-u` note, "probed this machine", SIGINT forwarded twice, a blank line of `container prune -f`, `rm -f nosuch` prints an error and exits 0, `exec` with no command prints 60 lines. | always |
| QA-B42-17 | P2 | `-u` is virtual, as documented: `-u 1000` can write `/root`, `chown` in a volume shows the new owner only inside. | always |
| QA-B42-18 | P2 | With `HOME` unset the store moves to `~/podvm` with no word; a relative `PODVM_STORE` fails in the middle of a pull. | always |
| QA-B42-19 | P2 | `kill -9` of a foreground `run --rm` leaves a record "Dead" in `ps -a`. | 3 of 3 |
| QA-B42-20 | P2 | `images -q` gives two ids for a tag held for two platforms; `pull -a` stops at the first schema-1 tag. | always |
| QA-B42-21 | P2 | In `debian:13`, `apt-get update` over HTTPS fails certificate checks: the image has no `/etc/ssl`, and apt does not find the bundle that podvm adds. Not compared with docker. | always |

## The lead's check

On the host of the checkout (Linux 6.18.44), as uid 1000, against the
release binary of `0.2.0-beta.41`: QA-B42-01 (`run --rm -it ... sh -c tty`
prints `not a tty` with the candidate, `/dev/pts/0` with beta.41) and
QA-B42-03 (`cp FILE RUNNING:/tmp/` fails with the candidate, copies with
beta.41) are regressions of the candidate. Both came after podcrates
`v0.87.0` (T-2128: pod-enter enters the tree with `pivot_root`).

## What worked

The exit codes of `run` (0, 7, 126, 127, 137, 139, 141, 143, 300 as 44),
`-e`, `--env-file`, `-w`, `--rm`, `--name`, `--entrypoint`, `-u`, `--init`,
`--label`, stdin with `-i`, 50 MB of output intact, volumes with `:ro`,
`:z` and `:Z`, the refusals of bad volume paths, `--read-only`,
`--tmpfs PATH:size=`, `create`, `start`, `stop`, `restart`, `kill`, `wait`,
`rm`, `logs -f` and `--tail`, `ps` and `inspect --format`, a race of one
name (one winner of three), `exec` with each flag, the forward of signals,
`pull` by tag and digest, `images`, `tag`, `save`, `load`, `verify`,
`image prune`, `system df`, the `docker` and `podman` names. 0.17 s for
`run --rm alpine true`; eight runs in parallel in 2 s. No process or tree
stayed after the pass.
