# Outside pass, podvm candidate of `4230e6a8` (2026-12-05)

The sixteenth outside pass (T-2263), on the candidate of the beta after
0.2.0-beta.42, with the fixes of the fifteenth pass (T-2261) and of
T-2195. A fresh agent of the Housekeeper role (Sonnet 5.5) had the bundle
of `scripts/qa-bundle.sh` only, on a test machine of the fleet
(PodUtils/podvm#777) that holds no checkout, for about 75 minutes. Its
brief named the areas to cover first (`save` and `load` with outputs that
fail, the user of a command with and without a subordinate range, two
platforms of one tag, `inspect` against docker, `timeout` on each tier),
with no expected result, no source and no prior finding. Its only tool for
the work was an SSH command to that machine. The lead wrote this file from
the report of the agent.

## Host and binary

- `sha256sum -c SHA256SUMS`: OK. The candidate: commit `4230e6a8`
  (`version` prints 0.2.0-beta.42: the bump comes at the release).
- Debian 13 in an incus container (its own map gives the ids 0 to
  65535), Linux 6.12.118, 4 CPUs, 12 GiB, Docker 26, no `/dev/kvm`. The
  tester ran podvm as `qa` (uid 1000) with no range and then with
  `qa:20000:10000` and the package `uidmap` (a range of 65536 ids fails in
  `newuidmap` on this host), as root, as uid 4242 with no entry, on the
  rungs `namespace`, `userland` (`PODVM_USERNS=0` with `-v`), `syscall`
  and `emulate`, and in Docker containers with `--cap-drop ALL`,
  `--user 1000` or `4242:4242`, no-new-privileges, `--read-only`, a
  seccomp that denies the namespace and mount calls, and `--pids-limit 50`.

## Findings

The severity is the tester's. No P0.

| Finding | Sev | Command and constraints | Expected | Actual |
| --- | --- | --- | --- | --- |
| QA-B46-01 | P1 | `save IMG >&-` (stdout closed); `save IMG 1</etc/hostname` (stdout read-only) | The manual: exit 1 where stdout cannot be written | 0 and "saved ... as 3 blobs"; no tarball: podvm puts `/dev/null` on a closed fd 1, and ignores EBADF of a read-only fd 1 |
| QA-B46-02 | P1 | SIGTERM, SIGHUP or SIGKILL of `save -o x.tar IMG` while it writes | No part of a tarball at F | F stays whole (right); a hidden `.podvm-save-HEX.partial` stays beside it each time |
| QA-B46-03 | P1 | `qa:20000:10000` in `/etc/subuid` and `/etc/subgid`, `newuidmap` that works; `run --rm alpine cat /proc/self/uid_map`, also with `PODVM_USERNS_RANGE=1` | The manual: a run maps the range by default | A map of one id; no `newuidmap`; no line that says why |
| QA-B46-04 | P2 | `tag alpine:3.20 z:1` with two platforms in the store | docker tags the index | One platform, with no line (QA-B45-11) |
| QA-B46-05 | P2 | `load -i` of `save --platform linux/arm64` of an image that the store holds | No new record | Two arm64 rows, `linux/arm64/v8` and `linux/arm64`, with one ID |
| QA-B46-06 | P2 | `exec -u nosuch C true`; `run -u :5`; `run -u 5:` | docker: 126 for a user that the image does not have; `:5` and `5:` run | 125; `:5` and `5:` refused |
| QA-B46-07 | P2 | `create -t`; `run -d -t` | docker takes `-t` there | 125, with the reason (documented) |
| QA-B46-08 | P2 | `{{printf "%q" .Config.User}}`; `.Config.ExposedPorts`, `.Config.StopSignal`, `.Config.OpenStdin` of a container | docker's templates and fields | `printf` refused by name (COORD-315); no such keys on a container |
| QA-B46-09 | P3 | `inspect -f '{{.Name}}' nosuch` | docker: "No such object" | "no such image"; the order of a mixed list differs |
| QA-B46-10 | P3 | `save -o F` where F exists (mode 0444, a hard link, a link) | docker writes F | F is replaced by a rename: mode 0600, the hard link is broken, a link becomes a file |
| QA-B46-11 | P3 | `save -o - IMG` | stdout | Refused as an unknown option |
| QA-B46-12 | P3 | `run` with a layer blob damaged in the store | The digest of the blob is named | "the extraction: corrupt deflate stream"; a change that still inflates is not named |
| QA-B46-13 | P3 | `kill -s BOGUS`; `logs -t`; `version --format` | docker: 1 for a bad signal | 125, refused by name |

## What passed

Each error path of `save -o` but the two above (a missing directory, a
directory, `/dev/full`, a full tmpfs that keeps the old file, a read-only
directory, a long name, an empty name, a FIFO); `save` to stdout and to a
file give the same bytes; a damaged or missing blob in `save`, `verify`,
`inspect`, `run`, `create`; each refused tarball of `load` leaves no blob
and no staging; two platforms in `images`, `verify`, `rmi` by ID (one
platform and its blobs), by tag and by digest (each blob), `save
--platform`; `run -u` and `exec -u` against docker (uid, gid, `HOME`,
`TERM`), `exec` with no `-u` into a container of an image `USER`; each
caller (root, uid 4242, the Docker containers); `inspect` of `.Name`,
`.Path`, `.Args`, `.Config.User`, `.Config.Tty`, `.Config.Hostname`,
`.Config.Entrypoint`, `.Config.Cmd` against docker; `timeout`, `kill` and
`alarm` on the rungs `namespace`, `userland`, `syscall` and `emulate`
(GNU `timeout 2 sleep 10` gives 124 on each); exit codes, names, `ps`,
`logs`, `wait`, `rm`, volumes, `--read-only`, `--init`, `-i`, and each
documented refusal. No panic and no crash.

## Gaps

No `/dev/kvm` or qemu-system (the machine tier), no incus, runsc or
unkernel, no chroot rung, no `-u` drop with a range (QA-B46-03), no real
terminal, one registry only.
