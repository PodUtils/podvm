Area: image.

Record semantics: [task rules](RULES.md#5-entry-closure).


`crates/podvm-image`. `TOOL.md` section 6.2, milestone M1.

[INDEX.md](INDEX.md) is the list and the counts. [PROGRESS.md](PROGRESS.md) is the work order.
[RULES.md](RULES.md) is how an entry closes. [reference-map.md](reference-map.md) is the corpus.

The registry plane is ordinary HTTPS and file I/O and works on this runtime.
⛔ **Do not gold-plate it.** Three things about this environment change it, and
one of them cost a prior session real time with an error message that named
neither the cause nor the directory.

# T-0201: Registry client, HTTPS only, with no plain-HTTP fallback

**Source:** `TOOL.md` section 6.2, section 11.1
**Category:** image
**Milestone:** none
**Priority:** P0
**Effort:** M
**Status:** done

## Problem

tcp/80 egress is broken on the studied runtime. Anything that falls
back to plain HTTP **hangs** rather than failing, so a fallback
that exists to improve reliability makes the failure untimed and
undiagnosable.

## Premise

Read, from a single-session observation of the target. It is
consistent with every distro fixup in section 6.4 being a protocol fixup
rather than a mirror fixup.

## Approach

Implement the OCI distribution endpoints actually used: token auth,
manifest by tag and by digest, manifest lists for
`linux/amd64`, and blob fetch. HTTPS only. A registry that offers
only `http://` is a named refusal, not a downgrade.
Every request carries a timeout and a bounded retry, per
[RULES.md](RULES.md) section 8.

## Decision

A blocking client. podvm has no reason to be async, and an async
runtime is a large dependency with nothing to do here. The crate
sweep for the client and its TLS is T-0905 and T-0906, and neither
lands without a measured size delta.

## Prove

`podvm pull public.ecr.aws/docker/library/alpine:3.20 && podvm images --format '{{.Digest}}' public.ecr.aws/docker/library/alpine:3.20 | grep -qx "$(docker image inspect public.ecr.aws/docker/library/alpine:3.20 --format '{{index .RepoDigests 0}}' | cut -d@ -f2)"`

## Done

**Done 2026-09-08.** `crates/podvm-image/src/registry.rs`, driven by
`experiments/150-image-acquisition.sh`, which exits 0. The `Prove` above is its
clause 1 and the two digests are equal:
`sha256:28bd5fe8b56d1bd048e5babf5b10710ebe0bae67db86916198a6eec434943f8b`.

Challenge-driven bearer auth rather than a table of hosts: the 401's
`WWW-Authenticate` names the realm, and the token is cached per
`<endpoint>|<scope>` rather than per host, because a token minted for one
repository does not authorise another and a host-keyed cache would send it
anyway and read the 403 as a permission problem.

⛔ **The refusal is driven, not asserted.** Clause 4 of the script runs
`podvm pull http://registry.invalid/...` under `timeout 30`: exit 124 would be
the hang this refusal exists to prevent, and podvm exits **2** with
`podvm speaks HTTPS only and will not downgrade`. A registry whose token realm
is `http://` is refused separately and is a runtime failure rather than a usage
one, because it is not the caller's input.

⚠ Two things in the entry's `Approach` are narrower in the code than the prose
suggests, and both are deliberate. Retry covers 429 and the five-hundreds only:
a 404 or a 403 retried three times is three wrong answers and a slower message.
And `Retry-After` is honoured in its seconds form; the HTTP-date form is legal
and falls back to the ordinary backoff, because a mis-parsed date is a wait of
unknown length and [RULES.md](RULES.md) section 8 forbids one.

⚠ The manifest read is bounded before it is taken, not after: `take(ceiling + 1)`
ahead of `read_to_end`, so a registry that streams forever cannot exhaust
memory.

⭐ **Three registries, not one.** The challenge-driven auth was driven against
`public.ecr.aws`, `ghcr.io` and `quay.io` as well as Docker Hub, and all four
answer. That is what a table of hosts would not have survived, and it is why
`experiments/140-space-precheck.sh` and `experiments/160-store-gc.sh` could be
moved off the Hub when its anonymous rate limit turned a check about disk space
into a check about somebody else's quota.

# T-0202: A content-addressed store, and digest parity with docker

**Source:** `TOOL.md` section 5 M1, section 6.2
**Category:** image
**Milestone:** none
**Priority:** P0
**Effort:** M
**Status:** done

## Problem

Without content addressing, `pull` twice costs twice and nothing
can be verified. Without digest parity with docker, an agent that
checks a digest against a published one gets a different answer and
cannot tell why.

## Premise

Read. M1's acceptance is exactly that parity.

## Approach

Store blobs under `sha256:<hex>`, verify every blob against its
descriptor digest **as it is written** rather than afterwards, and
key images by manifest digest. Reject a blob whose computed digest
differs, naming both.
⭐ Verify before use, not after download. The reasoning is in the
corpus at
`references/qaidvoid__onelf/tree/crates/onelf-rt/src/main.rs:149-157`,
which checks a payload's content hash before an in-memory exec "so
an in-memory exec never runs unverified bytes". The same holds for
a layer about to be extracted as root.

## Decision

One store shared by images and containers, with a lock, rather than
a store per container. The GC race that decides this is T-0204.

## Prove

`podvm pull public.ecr.aws/docker/library/alpine:3.20 && podvm pull public.ecr.aws/docker/library/alpine:3.20 2>&1 | grep -qi 'already' && sha256sum "$(podvm inspect --format '{{.Store}}' public.ecr.aws/docker/library/alpine:3.20)"/blobs/sha256/* >/dev/null`

## Done

**Done 2026-09-08.** `crates/podvm-image/src/store.rs` and
`src/digest.rs` of `pod-oci` (PodUtils/podcrates), driven by
`experiments/150-image-acquisition.sh` clauses 2 and 3, which is the `Prove`
above as a script: the second pull prints `55afa1ecc21d: Already exists` and
fetches nothing, and all 4 stored blobs hash to the name they are stored under.

⭐ **The digest recorded is the one computed over the bytes the registry
served for the reference that was asked for.** For a multi-platform tag that is
the **index** digest, not the per-platform manifest digest, and recording the
wrong one is exactly the parity this entry is about: `docker image inspect`
reports the first. The store carries both, as `digest` and `manifest_digest`.
The bytes are written to `blobs/` verbatim; re-serialising a parsed document
would produce a different digest.

⛔ **Verification is on the way in AND on the way out.**
`digest::Verifier` hashes what reached the sink rather than what was offered,
counts what actually arrived rather than trusting the descriptor's `size`, and
the staged file is renamed into `blobs/` only when both matched. `read_blob`
re-hashes on the way out, which fires when something outside podvm has edited
the store, and a test drives that by overwriting a stored blob.

⚠ **`{{.Size}}` is the compressed bytes podvm holds, and the column says
`SIZE (STORED)`.** M1 did not extract, so the uncompressed number had not been
measured here, and printing docker's heading over a different quantity would be
a number that was not measured.

⭐ **CORRECTED 2026-09-08 BY M2, AND THE PREMISE WAS WRONG.** This paragraph
said "docker's `SIZE` is the sum of the uncompressed layers". **Measured on
this host, against the same image by the same digest, it is not.**

| | bytes |
| --- | --- |
| `docker image inspect alpine:latest --format '{{.Size}}'` | 3,857,242 |
| every blob podvm holds for it, summed | **3,857,242** |
| podvm `{{.Size}}` (layers and config, no manifests) | 3,847,002 |
| the layer's real uncompressed length, from gzip `ISIZE` | 8,697,856 |
| `docker history` for the same layer | ~9.07 MB |

docker 29.3.1 here runs the **containerd** image store
(`io.containerd.snapshotter.v1`), and its `.Size` is the size of the content in
the content store, which is compressed. It matches podvm's blob total **to the
byte**; the 10,240 difference against podvm's own `{{.Size}}` is the manifest
and index blobs, which podvm does not count as image payload.

⛔ **So the divergence this entry documented does not exist on this docker, and
the open question that asked what to do about it was asking about a claim
rather than a reading.** ⚠ It is one host and one docker: the classic (non
containerd) image store reports the uncompressed total, and this is recorded as
a reading from this machine rather than as docker's definition.

⚠ **And "uncompressed size" is three different numbers**, which is why podvm
names which one it prints. The tar STREAM length (8,697,856 here, read exactly
from gzip's trailer) is what `podvm extract` reports and what the space
precheck needs; the APPLIED filesystem size is what `docker history` shows; and
`du` over the extracted tree is a third. Reporting any of them as "the"
uncompressed size without saying which would be the same defect this paragraph
was written to avoid.

⚠ **The store is one shared directory with a version discriminator**,
`store.json`'s `podvm_store: 1`. A store a later podvm wrote is refused by
name rather than parsed as though its fields meant what they mean here, and the
index is written to a staging name inside the store and renamed over the old
one, so a process killed mid-write leaves the previous index rather than a
truncated one.

# T-0203: Check `statvfs` for blocks and inodes, and name the destination

**Source:** `TOOL.md` section 6.2, section 8; `paper_final.md` section 8.2 and F7
**Category:** image
**Milestone:** none
**Priority:** P0
**Effort:** S
**Status:** done

## Problem

A payload that overshoots the default temporary directory produces
an error naming neither space nor the directory. On the studied
runtime `/tmp` is 64 MiB, which almost no image fits in.

## Premise

⭐ Read at file and line, and the reason the message is useless is
visible there.
`references/mhx__dwarfs/tree/src/utility/filesystem_extractor.cpp:544-552`
takes `rv` from `write_range_data`, which returns a libarchive
`la_ssize_t`, then formats it into `"short write: {} != {}"` as
though it were a byte count. `-20` is `ARCHIVE_WARN`, a status
code; the underlying `archive_errno` is `ENOSPC`. The message
mentions neither the errno nor the path.
⚠ dwarfs is a split licence, MIT for the read path and GPL-3.0 for
the write path ([reference-map.md](reference-map.md)), and is read
only here.

## Approach

Before any download and again before any extraction, `statvfs` the
destination and check **blocks and inodes both**. On failure, name
the destination, the free amount, the required amount and the unit.
Choose the destination by free space among the writable paths
T-0104 probed, rather than taking `TMPDIR`.
⚠ The same trap is in the corpus as a shipped default:
`references/VHSgunzo__memfd-exec/tree/src/executable.rs:580-584`
falls back to `env::temp_dir()`, then `/dev/shm`, then
`$HOME/.cache`, with no space check on any of them.

## Decision

Refuse up front rather than streaming until `ENOSPC`. A partial
extraction has to be cleaned up on a filesystem that is already
full, which is the state in which cleanup is least likely to work.

## Prove

`./experiments/140-space-precheck.sh` exits 0

## Done

**Done, 2026-09-08.** `crates/podvm-image/src/space.rs`, called before any
download from `crates/podvm-image/src/pull.rs` and before any extraction from
`src/lib.rs` of `pod-extract` (PodUtils/podcrates).
`experiments/140-space-precheck.sh` exits 0, on two real tmpfs mounts rather
than fixtures, and the two refusals it drove are:

```
not enough space at <dest> for alpine:latest: 1012.0 KiB free, 19.7 MiB needed
  (3.7 MiB of payload plus 16.0 MiB of headroom)
not enough inodes at <dest> for alpine:latest: 5 free, 9 needed. This filesystem
  has 256.0 MiB of free space and cannot create the files anyway
```

Destination, free amount, required amount and unit, in both. **0 blobs** were
written before either refusal, which is the whole point of a precheck: a
partial store has to be cleaned up on a filesystem that is already full.

⭐ **CLOSED, 2026-09-08, by M2.** The second call site exists:
`src/lib.rs` of `pod-extract` (PodUtils/podcrates) calls the same `space::require` before the
first layer is read. That was the only reason this was `partial`.

⛔ **It is before the layer LOOP, not inside it, and the placement is the
point.** An image with no layers, or one whose layers are all already present,
runs that loop zero times, and a guard inside it would never be reached by the
caller who has nothing. The same rule caught a real defect in M1's
`--format` validation, where a template checked inside the loop over records
was never checked at all against an empty store.

⚠ **What the precheck needs is the UNCOMPRESSED size, and the manifest carries
the compressed one.** gzip's trailer carries `ISIZE`, the uncompressed length
modulo 2^32, so a gzip layer's figure is **read rather than guessed**: measured
on 2026-09-08, alpine's single layer is 3,846,391 bytes compressed and
8,697,856 uncompressed. A zstd layer, or a gzip trailer that has plainly
wrapped, falls back to a multiplier, and `Extracted::uncompressed_estimated`
carries which of the two it was so a caller printing the number can label it.
⛔ The inode figure IS an estimate in every case, and says so: the real count
is the number of entries across every layer, which is not known until the
layers have been read, and reading them is what this check exists to happen
before.

⚠ **Two corrections to the entry, both found by writing it.**

1. The `Prove` named `90-space-precheck.sh`, and 90 is
   `experiments/90-nsswitch-contract.sh`. `experiments/README.md` rules that a
   number is never reused, because a citation of it has to keep meaning what it
   meant. The script is `experiments/140-space-precheck.sh` and the `Prove`
   above names it.
2. The `Approach` says `statvfs`. The code calls **`statfs(2)`**, which is the
   syscall behind `statvfs(3)` and is what
   `pod_hostprobe::writable` already calls, so free space has one
   read path in this tree rather than two.

⚠ **`f_files == 0` means inodes are not counted**, not that there are none.
tmpfs allocates them dynamically, and a check reading `f_ffree` as zero there
would refuse every write on a filesystem with room.

⚠ **"Before any download" means before any LAYER.** The manifest is fetched
first, because the manifest is what says how large the layers are, and it is a
few kilobytes against their megabytes. The consequence is visible in the script:
every clause needs the registry to answer once, so a registry that refuses is a
`SKIP` with exit 2 rather than a failed check.

⚠ **The inode clause had to be made deterministic.** Mounting straight into a
12-inode tmpfs may or may not leave room for the store's own five directories,
so the refusal came sometimes from this check and sometimes from `mkdir`. Both
are honest, and the record flipped between two values on re-runs. The store is
now built while inodes are plentiful and the remainder consumed afterwards, and
the free count at the moment of the pull is recorded beside the verdict.

# T-0204: `images`, `rmi`, `tag`, and a store GC that cannot delete a running container's rootfs

**Source:** `TOOL.md` section 5 M1, section 6.8
**Category:** image
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

A GC that runs while a container is using an extraction deletes the
tree out from under it, and the payload's failure names a missing
file rather than a concurrent deletion.

## Premise

Read at file and line. The mechanism that closes it is
`references/qaidvoid__onelf/tree/crates/onelf-rt/src/main.rs:275-278`:
the cache lock guard is held **through exec**, with its fd left
inheritable, "so a concurrent process's GC cannot delete the
package while it is still in use".
⚠ The opposite failure is also in the corpus. `ruri` tracker issue
#59 records that its `-U` unmount reached **outside** the container
when the container directory was under a FUSE mount. A cleanup verb
that resolves outside its own subtree is the same class of defect.

## Approach

Hold a lock fd on each in-use rootfs, inherited across the exec, and
have `prune` and `rmi` skip anything locked and say which. Refuse
any `rm` or `prune` whose resolved target is outside the store, and
resolve it with the same containment check as T-0304.

## Decision

An inheritable lock fd rather than a pid file. A pid file is stale
the moment a process dies unexpectedly, and the check that clears a
stale one is the race this is closing.

## Prove

`./experiments/435-store-gc-podvm-holder.sh` exits 0: with podvm's own detached payload as the holder and no record table, `image prune -a -f` prints `is in use by a running container` and `rmi` exits 125

## Correction

**Reopened 2026-10-02 under T-1612.** The `Prove` clause is still unproven and
this entry's status said it was not, which is the defect T-1612 names. It is
reopened rather than folded into [T-0211](#t-0211-an-image-lock-outlives-its-holder-whenever-anything-forks)
because the clause is about the caller that holds the lock across an exec, and
T-0211's subject is the opposite failure: a lock that outlives its holder by
reaching an unrelated fork. T-0211's two plants are that shed path; the clause
below exercises `Lock::hand_to_payload`, which T-0211 itself calls
immediately before the fork that leads to the exec. One mechanism, two
directions, two owners.

⛔ **The clause does not yet read the mechanism it proves, and that has to be
fixed before it can close.** `podvm image prune` names its two refusals from
two different sources. The line `is in use by a running container` comes from
`Store::delete` (`crates/podvm-image/src/store/records.rs:275`), which is the
`flock(2)` hold check, and the line `is referenced by container <names>` comes
from `podvm_supervise::referencing` (`crates/podvm/src/images/login_extract.rs:209`),
which is the container-record table. This `Prove` greps for
`is referenced by container gc-probe`, so it asserts the record path and never
touches the lock. A detached `podvm run` writes a foreground record before
`fg_end` flips it, and `Store::create` takes no hold
(`store.rs:808-816` names both), so the clause as written would go green with
the lock-inheritance mechanism removed. The clause to prove is the
`in use by a running container` skip; `experiments/160-store-gc.sh` already
drives that arm against an external `flock(1)` holder, and the remaining gap is
podvm holding it across its own exec.

What the script established:

| clause | reading |
| --- | --- |
| a shared blob under two tags | survives removing one of them |
| `rmi` under a holder | exit 125, "is in use by a running container" |
| `image prune -af` under a holder | exit 0, `skipped: alpine:latest is in use`, image kept |
| the holder released | `rmi` exits 0 and frees all 4 blobs |
| a blob path resolving outside the store | refused, and the canary survived |

⭐ **Reachability is computed over what SURVIVES, never over what was
deleted.** Computing it the other way deletes a shared layer with the first
image that goes, and clause 1 is that case.

⚠ **A defect in the harness, not in podvm, and it is worth recording because
it is the mechanism working exactly as intended.**
`flock FILE -c 'sleep N'` runs the sleep as a **child**, which inherits the
locked fd, so killing `flock` leaves the sleeper holding the lock. The first run
of clause 4 failed for that reason. The script now `exec`s the sleeper so one
process holds the fd. That inheritance is precisely what this entry buys.

⚠ **`prune -f` is accepted and does nothing**, and `--help` says so rather than
leaving it as a flag no code reads: docker's `-f` suppresses a confirmation
prompt, and podvm never prompts ([cli.md](cli.md) T-0806).

⭐ **The remaining half closed 2026-09-09 by M3.** The lock and its GC refusal
were driven at M1 without the exec they exist for; `podvm run` is that caller.
It takes the lock **before** checking whether the rootfs is extracted, so a
concurrent `rmi` cannot delete the tree between podvm deciding it is there and
entering it, and calls `Lock::hand_to_payload` immediately before the fork that
leads to the payload's `execve`.

⚠ `--rm` drops the lock **before** removing the rootfs. Holding it while
deleting would be podvm refusing its own request, which is the kind of deadlock
that only appears once the caller exists.

⛔ [T-0211](#t-0211-an-image-lock-outlives-its-holder-whenever-anything-forks) is
what this half cost: handing the fd to the payload the obvious way, by leaving
it inheritable from the moment it was opened, leaked it into every unrelated
fork in between.

## Done

**Done 2026-11-11.** `PODVM_435_MIRROR=1
./experiments/435-store-gc-podvm-holder.sh` exits 0
(`experiments/results/store-gc-podvm-holder.txt`), on the cloud host
(Linux 6.18).

| clause | reading |
| --- | --- |
| 1, the holder | `run -d ... sleep 120`: the payload `sleep` holds the image lock fd after its exec; the podvm launcher holds the same open file description |
| 2, with the record table | prune prints `is referenced by container gc-probe` and keeps the image |
| 3, with no record table | prune exits 0, prints `skipped: ... is in use by a running container`, and keeps the image |
| 4, with no record table | rmi exits 125, `is in use by a running container and was not removed` |
| 5, the release | `rm -f gc-probe`, then prune deletes the 4 blobs |

The old `Prove` read `is referenced by container gc-probe`, which is the
record path, and it stayed green with the lock removed. The record check
always answers first while a container runs, so the experiment moves the
record table aside while the detached container runs. Only the lock that
`Lock::hand_to_payload` gave to the payload can then stop the GC, and it
does. The old `Prove` is clause 2. An orphan of the payload is not a holder
to use: podvm ends the payload's descendants when the payload exits, and
prune then deleted the image (measured on 2026-11-11).

**Done 2026-09-09, in the two halves below.** `images`, `image ls`, `rmi`, `image rm`, `tag`,
`image prune` and `inspect` are implemented in `crates/podvm/src/images.rs`
over `crates/podvm-image/src/store.rs`, and the lock is
`pod_hostprobe::sys`'s `flock(2)` on an fd opened **without**
`O_CLOEXEC`, which is the inheritance the mechanism depends on.
`experiments/160-store-gc.sh` exits 0 and drives all five clauses.

⛔ **The half that is not done is the `Prove` above**, which holds the lock with
`podvm run -d`. `run` is M3, [milestones.md](milestones.md) T-1104. The holder
in the script is `flock(1)` taking the same advisory lock on the same file, so
the refusal path is driven for real; what is not yet driven is podvm holding it
across its own exec.

# T-0205: Re-test podman with `vfs` and `ignore_chown_errors` before repeating "no path exists"

**Source:** Found while reading `references/containers__storage` against `paper_final.md` section 6
**Category:** image
**Milestone:** none
**Priority:** P3
**Effort:** S
**Status:** done

## Problem

The corpus states that podman's layer application has no path on
this runtime. The code carries a configuration option that turns
exactly that failure into a warning, and nobody has run the
combination.

## Premise

⭐ **Read at file and line, and it disagrees with the claim.**
`references/containers__storage/tree/pkg/archive/archive.go:804-808`:

```go
if ignoreChownErrors {
        fmt.Fprintf(os.Stderr, "Chown error detected. Ignoring due to ignoreChownErrors flag: %v\n", err)
} else {
        return err
}
```

It is reachable by configuration, not only internally:
`references/containers__storage/tree/types/options.go:473-474`
builds `<driver>.ignore_chown_errors` from `storage.conf`, and both
drivers accept it:
`references/containers__storage/tree/drivers/vfs/driver.go:59-62`.
Beside that, `paper_final.md` F6 measured that
`--storage-driver vfs` **initializes** on podman 4.3.1.
⚠ Nothing here is a result. The combination has not been run.

## Approach

Run it in the reconstruction and record the outcome either way.
⛔ A negative result is a result and gets committed: if it still
fails, the reason is worth having, because "no path exists" would
then be a measured claim rather than an inherited one.

## Decision

This changes nothing about podvm's design and it changes a
comparative claim podvm's own documentation would otherwise
repeat. That is why it is P3 and not dropped.

## Prove

`./experiments/95-podman-vfs-ignorechown.sh` exits 0 or 1, never 2, and its output is committed to `experiments/results/`

## Done

**Done 2026-09-22.** The combination runs and the corpus claim is
answered: vfs with `ignore_chown_errors` opens the path the bare driver
refuses. Driven on host podman (client 6.1.2, machine 5.8.6) by
`experiments/95-podman-vfs-ignorechown.sh`, exit 0, with the run in
`experiments/results/podman-vfs-ignorechown.txt`. The chown wall is
staged rather than assumed: a seccomp filter
(`experiments/lib/chowndeny.py`) denies chown to any but the caller's
own uid for the unpack tree, which is the target runtime's shape
(mapped ids work, unmapped fail). Without the flag the load is refused
(`lchown /data/greeting: operation not permitted`, a fixture file owned
by uid 1234); with the flag the same load exits 0, and the loaded image
runs and prints hello. Two userns stagings were measured and refused
first: rootless maps every uid into the subuid range so nothing fails,
and a hand-mapped namespace breaks podman's own newuidmap call. One
observation is named rather than hidden: this podman prints no
`ignoreChownErrors` warning on stderr where the corpus
(`pkg/archive/archive.go`) prints one; the outcome is the flag's either
way, and a control with the flag explicitly false fails as without it.

# T-0206: A registry fixture, so the acceptance stops depending on somebody else's quota

**Source:** Found while re-running `experiments/150-image-acquisition.sh` against its own committed reading
**Category:** image
**Milestone:** none
**Priority:** P3
**Effort:** L
**Status:** done

## Problem

M1's acceptance pulls from Docker Hub, and Docker Hub answers
`HTTP 429: TOOMANYREQUESTS: You have reached your unauthenticated
pull rate limit` after enough anonymous pulls from one address.
⛔ A gate that a third party can turn red is not a gate. It is
worse than a missing one, because it teaches a session to read
`exit 2` as noise, and `exit 2` is the state this project uses for
"could not run".

## Premise

⭐ **Measured on 2026-09-08, in this repository.** The session that
implemented M1 exhausted the anonymous quota with its own runs.
`experiments/results/image-acquisition.txt` is a real reading and
the script that took it now exits 2 rather than 1 when the quota is
spent, which is correct and is also a gate nobody can run on demand.
⚠ Two of the four scripts were moved off the Hub as a stopgap:
`experiments/140-space-precheck.sh` and
`experiments/160-store-gc.sh` compare nothing against docker and
default to `public.ecr.aws`. `experiments/150-image-acquisition.sh`
cannot follow them, because its whole question is whether podvm's
digest equals the one `docker image inspect` reports for the same
tag.

## Approach

Serve the OCI distribution endpoints podvm uses from the store
podvm already has, on loopback, and point both podvm and docker
at it. The store is content-addressed and holds the manifest bytes
verbatim, which is exactly what `GET /v2/<name>/manifests/<ref>`
has to return, so the fixture is a reader over
`crates/podvm-image/src/store.rs` rather than a second store.
⚠ Four endpoints, no more: `GET /v2/`, manifests by tag and by
digest, and blobs. No push, no catalog, no pagination.
⛔ HTTPS, with a certificate the fixture generates and both clients
are pointed at. A fixture that speaks plain HTTP would be the one
thing `TODO/image.md` T-0201 refuses, wired into the acceptance.

## Decision

A fixture in this tree over the `zot` release binary, not over
`registry:2`. Pulling the registry image to escape the pull limit
is circular, and `zot` needs no image pull at all: one pinned
binary plus a config, a storage dir, a generated cert and an
htpasswd file, all staged host-side. The licence determination
[reference-map.md](reference-map.md) requires before a new tree
is used is recorded there (Apache-2.0, read 2026-09-22), and the
minimal binary carries no extensions past the four endpoints and
the auth this fixture needs. The htpasswd-required mode it serves
is the shape [T-0209](#t-0209-registry-authentication-without-a-credential-ever-entering-this-tree)
later drives with credentials.
⚠ The rejected alternative is authenticating to the Hub: it needs a
credential, and `docs/security/secrets.md` keeps credentials out of
this tree, so the acceptance would then run only where somebody has
one.

## Prove

`./experiments/180-registry-fixture.sh` exits 0 with ALL outbound network blocked

## Done

**Done 2026-09-22.** `experiments/180-registry-fixture.sh` exits 0 three
consecutive runs on host podman 6.1.2, with
`experiments/results/registry-fixture.txt` committed: 21 clauses green, no
FAIL, the test password absent from the report. Five answers:

1. What it is. One pinned binary (`zot-linux-amd64-minimal` v2.1.21,
   85,459,246 bytes, sha256 verified every run against the release
   checksums line) plus a config, a seeded storage dir, a generated cert
   and an htpasswd file, all staged host-side. The Prove runs inside one
   `--network=none` driver container where zot and a lane-built podvm meet
   on container loopback. Two configs: open (podvm pull by tag and by
   digest, both inspecting to the seeded digest) and htpasswd-required
   (401 anon with a Basic challenge, 200 authed, wrong password 401, the
   shape [T-0209](#t-0209-registry-authentication-without-a-credential-ever-entering-this-tree)
   later drives with credentials; podvm is anonymous-only until then and
   no podvm clause touches the required config).
2. What it costs. The binary is fixture-only: downloaded per run into
   trap-removed scratch, verified, never committed, never shipped. The
   driver image is stock Debian plus curl (`experiments/180-driver.Dockerfile`,
   base pin shared with `experiments/Dockerfile.target`).
3. Does it pull C. Nothing new enters the artefact: zot is a separate
   process, and the change to the tree is the script, the Dockerfile, one
   opt-in `ENG_NETWORK` knob in `experiments/lib/engine.sh` (`none` only,
   unset by default, anything else refused), and this record.
4. Licence. Apache-2.0, determined in [reference-map.md](reference-map.md)
   before use. The binary is executed, never vendored and never embedded.
5. Binary or image. The pinned binary: no image pull at all, which is what
   beats the entry's `registry:2` Decision (amended above in the same
   change).

⚠ Traps measured on the way, each carried in the script header where it
bites: two zot servers never share one storage dir (the second dies on
the first's `cache.db` lock); curl without `-f` exits 0 on an HTTP error
page, so the size gates the fetch loop's break; NTFS carries no exec bit,
so the binary check is `-f` off-lane; native openssl needs Windows
spellings for every file it touches. What the runs did NOT prove: the
Windows port-forward path (TLS through it aborts; the fixture never uses
it, everything meets on container loopback).

⛔ **CORRECTED 2026-09-09 BY MEASUREMENT, AND THE PREMISE ABOVE WAS WRONG.** The
`Premise` says `150-image-acquisition.sh` "cannot follow them, because its whole
question is whether podvm's digest equals the one `docker image inspect`
reports for the same tag". That reads as though the Hub were required. It is
not: **docker pulls from `ghcr.io` perfectly well**, checked on this host on
2026-09-09, and its `RepoDigests[0]` for
`ghcr.io/pkgforge-dev/archlinux:latest` is
`sha256:b2507f1964270cab3cc190aa8df858521f6a7e45e969146a012877891d5dfc9b`,
which is the value podvm records. The question needs a registry **both tools can
reach**, not the Hub.

⭐ **So the stated problem is gone, and it cost one line.** Every script the
acceptance runs now reaches a registry with no anonymous pull quota, or none at
all:

| script | registry |
| --- | --- |
| `110-`, `130-`, `170-`, `220-`, `260-` | none: no network at all |
| `140-`, `160-` | `public.ecr.aws` |
| `150-`, `270-` | `ghcr.io` |

⚠ **And the operator's note that M2 made this worse was inherited from this
entry rather than measured.** It said `extract` needs a pulled image so the
acceptance spends quota on two. 220-extract-path-safety.sh built its store
**by hand** from crafted layers and pulls nothing, so extraction never cost a
pull in the acceptance at all.

⚠ **What the fixture would still buy, which is why this stays open at P3 rather
than closing.** ghcr having no quota today is a policy, not a guarantee, and
`public.ecr.aws` is somebody else's too. A fixture on loopback is the only thing
that makes the acceptance runnable with the network **off**, which is a stronger
property than "no quota" and is the one an unattended agent on a broken network
actually needs. ⛔ It is not closed as "no longer needed": the `Problem` above is
mitigated, not answered, and the `Prove` now says all outbound network blocked
rather than one host.

# T-0207: Fetch layers with bounded concurrency, and measure what it buys

**Source:** `TOOL.md` section 6.2; `docs/conventions/forbidden-patterns.md`, the resources table
**Category:** image
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

`crates/podvm-image/src/pull.rs` fetches layers one after another.
`docs/conventions/forbidden-patterns.md` names "a sequential
awaited loop over independent IO" and what it caused: wall-time
blowups as the data grows. alpine has one layer and hides it; a
fifteen-layer image on a link with latency does not.

## Premise

⭐ **Read in this tree, at file and line.**
`crates/podvm-image/src/pull.rs` loops over
`manifest.layers.iter().chain(once(&manifest.config))` and calls
`client.blob` inside it, so every layer waits for its predecessor.
⚠ **Not yet measured.** The claim that this costs wall time here is
a reading of the code, not a number, and taking the number is part
of this entry rather than a prerequisite for it.

## Approach

A bounded pool of worker threads over the descriptor list, with the
bound a named constant and not a per-machine guess. ⛔ The bound
plus transient locks stays under sixteen concurrent `Lock`s in one
process: every lock registers a fork-shed slot
(`pod_hostprobe::sys`), and
[T-1310](#t-1310-the-store-suite-exhausts-the-sixteen-fork-shed-slots-and-the-victim-varies)
measured what exceeding it costs. Each worker
stages, verifies and commits through the existing store functions,
so there is one write path and not two.
⛔ The transcript stays in manifest order however the fetches
interleave. A progress display whose order depends on scheduling is
a display that reports the machine's mood.
⛔ A failure in one worker cancels the rest and removes every
staged file, rather than leaving a partial store behind.

## Decision

Threads over an async runtime. `TODO/deps.md` T-0906 ruled a
blocking client on a measured size delta, and adding an async
runtime to parallelise four downloads reopens a decision that was
closed against a number.
⚠ The genuine fork, with a recommendation: whether the bound is
fixed or scales with the CPU count. Recommend **fixed**, because
the constraint is the registry's willingness to serve, not this
machine's cores, and a CPU-scaled bound on a 96-core builder is how
a client earns a rate limit.

## Prove

`./experiments/190-parallel-layers.sh` exits 0 and records the wall time of both shapes against a multi-layer image

## Done

**Done 2026-09-22.** `crates/podvm-image/src/pull.rs` fetches through a
bounded pool of `FETCH_WORKERS = 4` threads over the descriptor list
(layers plus config), `std::thread::scope` only, no new dependency. The
bound is fixed per the Decision fork: the constraint is the registry, not
cores. The arithmetic: 4 workers hold one staging lock each, plus
`FETCH_LOCK_HEADROOM = 3` transients (the index lock at record time, a
sweep on another thread, one spare) is 7 against the sixteen fork-shed
slots (`pod_hostprobe::sys`), pinned by a `const` assert
that refuses the build rather than a test. Each worker builds its own
`Client::with_policy(policy.clone())`, because `Client::blob` takes
`&mut self`, and stages, verifies and commits through the same store
functions the loop used: one write path, not two. Each worker buffers its
lines and the transcript prints in manifest order; a failure sets the
cancellation, stops every worker starting another blob, and removes every
staged file. Committed blobs stay: content-addressed and verified,
harmless, reused by the next pull.

`experiments/190-parallel-layers.sh` exits 0, with the run in
`experiments/results/parallel-layers.txt`. The fixture is the T-0206
shape (pinned zot v2.1.21, loopback, all outbound network blocked), the
image is 8 random 6,291,456-byte layers (`multi:layers`, 50,341,652
stored bytes), and the sequential shape is pull.rs at HEAD lane-built
beside the worktree's pool. Cold store each leg, wall time in
nanoseconds:

| shape | run 1 | run 2 |
| --- | --- | --- |
| sequential | 5,539,108,423 | 5,079,339,904 |
| pooled (4 workers) | 2,503,633,646 | 3,474,055,205 |

Means 5.31 s against 2.99 s, a factor of 1.78 on container loopback,
where the link is bandwidth-bound; a latency-bound link is where the
pool buys more, and that number is not taken here. Both shapes exit 0
and inspect to the seeded manifest digest
`sha256:7d70123008878f90c66d7ac292666addacddc122a8c4fe0fb711b4c69c32bf62`.
The failure leg poisons layer index 3: the pull exits 125 naming the
digest mismatch, zero `*.partial` files remain, the lines it did print
are in manifest order, and no record is written. The pool binary is
2,814,904 bytes against 2,786,224 sequential (+28,680, no new crate).

Unit proof: `cargo test -p podvm-image` 117 passed, 0 failed, and
`cargo clippy -p podvm-image --all-targets -- -D warnings` clean. Each
guard was seen red first in the lane: the bound as a build refusal
(`error[E0080]`, 14 workers planted), the order test carrying job 5's
lines at slot 0 on a rotated merge, the cancel test listing the 4
surviving `*.partial` files with the cleanup pointed elsewhere.
Conditions: lane-built binaries in `rust:1.98.1-bookworm` through
host podman 6.1.2, network none, zot as pinned above.

**Partial, 2026-09-25.** Issue 51 reopens this entry on its own
title: the pool shipped, and the entry is "measure what it buys".
The one number on record is 1.78x on container loopback, a
bandwidth-bound link; a latency-bound link is where the pool buys
more, and that number is not taken here. Add a latency-bound shape
to `experiments/190-parallel-layers.sh` (small layers with an
injected delay or a shaped link) and record the ratio beside the
loopback one. Keep the fixed bound of 4 workers unless the new
number changes the Decision. Fix area is
`crates/podvm-image/src/pull.rs` with
`experiments/190-parallel-layers.sh`. Risk if wrong is a close
claiming a measurement the entry itself says it did not take.
Prove is `190` exiting 0 with both shapes and both ratios in
`experiments/results/parallel-layers.txt`.

**Done 2026-09-26.** The latency shape is an injected delay, not a
shaped link: `experiments/delay-proxy.c` (new, lane-built
warning-free) forwards each fetch exchange with a 2 s sleep,
forcing `Connection: close` so every fetch pays its own setup the
way it does across a high-RTT link. The shaped traffic runs plain
HTTP beside the TLS fixture (`--insecure-registry` via
`PODVM_INSECURE_REGISTRIES`), because a byte-forwarding proxy
cannot see inside TLS; the script header records the attempt that
proved it. The sequential shape is pull.rs at the pinned pre-pool
commit `a0953f1` (the pool shipped, so HEAD holds no sequential
loop), staged with a build-only `pull_all` shim the drive never
calls; both staging jobs refuse where the shape is not what was
asked. `190` exits 0, `experiments/results/parallel-layers.txt`
carries the run (podman 6.1.2, both binaries `0.1.0-beta.7`,
seed `sha256:b9530074...`):

| shape | run 1 | run 2 | mean | ratio |
| --- | --- | --- | --- | --- |
| loopback sequential | 3.75 s | 3.91 s | 3.83 s | 2.53x |
| loopback pooled (4) | 1.63 s | 1.40 s | 1.51 s | |
| latency sequential | 24.33 s | 24.90 s | 24.62 s | 2.13x |
| latency pooled (4) | 11.70 s | 11.40 s | 11.55 s | |

The totals ratio narrows under latency (2.53x to 2.13x), which is
Amdahl, not a slower pool: the manifest fetch is serial in both
shapes (`pull.rs` fetches it before the pool starts), so its two
seconds a side dilute the parallel gain. On the overlappable work
itself (nine exchanges over four workers) the pool pays three
waves against nine serial fetches. The Decision stands: the fixed
bound of 4 stays, the constraint is still the registry. Failure,
order and digest clauses all held beside the timings. Two drive
notes: the run before this one lost its `/w` mount mid-run (every
write failed from the first serve; the re-drive held throughout,
so an infra flake, recorded not hidden); the loopback ratio moves
run to run (1.78x on 2026-09-22, 2.53x here) and each report
carries its own conditions.

# T-0208: `--platform`, and a store that can hold two variants of one tag

**Source:** `TOOL.md` section 6.2; `docs/conventions/forbidden-patterns.md`, the correctness table
**Category:** image
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

podvm resolves an index to `linux/amd64` and records the platform
it stored, but nothing can ask for another one, and the store keys
an image by repository and tag with no variant in the key. Pulling
`linux/arm64` would therefore either be refused or would overwrite
the amd64 record under the same name.

## Premise

⭐ **Read at file and line, and the corpus names the failure.**
`src/spec.rs` of `pod-oci` (PodUtils/podcrates) hard-codes `OS` and `ARCH`, and
`crates/podvm-image/src/store.rs`'s `put_record` retains on
`repository` and `tag` alone. `docs/conventions/forbidden-patterns.md`
carries the incident: `podman run --platform linux/riscv64 alpine`
retags the shared local `alpine:latest` to the riscv64 image, so
the next plain `podman run alpine` fails with `Exec format error`
and reads as an unrelated breakage.
⚠ podvm records `platform` on every record today, so the
information needed to key by it is already stored and unused.

## Approach

`--platform <os>/<arch>[/<variant>]` on `pull`, defaulting to the
host's. The store key becomes repository, tag **and** platform.
`podvm images` gains the variant in its table only where more than
one is held, so the common output does not change.
⛔ A reference that resolves to two stored records and no
`--platform` is a named refusal listing both, never a pick.

## Decision

Key by platform rather than refusing a second variant. The refusal
is smaller and is the wrong shape: podvm's audience is automated,
and a multi-architecture builder is exactly the caller that needs
two variants at once.
⚠ Rejected: defaulting to `linux/amd64` on every host. It is what
the code does now and it is wrong the moment podvm runs on arm64,
which is most of the machines its audience rents.

## Prove

`podvm pull --platform linux/arm64 public.ecr.aws/docker/library/alpine:3.20 && podvm images --format '{{.Platform}} {{.Digest}}' public.ecr.aws/docker/library/alpine:3.20 | sort | uniq -c | grep -qx ' *1 linux/amd64 .*' `

## Done

**Done 2026-09-22.** The work this entry specifies shipped under
[T-0212](#t-0212-the-platform-is-decided-at-run-time-and-the-store-holds-more-than-one)
and this close verifies it rather than re-implementing it. Every
`Premise` claim is stale: `oci.rs` delegates to the `platform` module
instead of hard-coding OS and ARCH, `put_record` retains on repository,
tag **and** platform (`store.rs`), `find_for` resolves the ambiguity by
name and returns the hits unfiltered where no platform matches, and
`pull`, `images` and `extract` all take `--platform` defaulting through
flag, environment, then the build host. Driven green on host podman
6.1.2 with a lane-built musl binary (`podvm 0.1.0`):
`experiments/270-multiarch-image.sh` exits 0 on five clauses: no flag
pulls the build platform, `--platform` takes the arm64 manifest out of
the same index (2 records, 2 image IDs for one tag), the ELF machine
words read `x86-64` and `ARM aarch64` out of the extracted trees, the
unmatched ask names what the index offers (exit 125), and a malformed
platform is a cli error (exit 1), with the run in
`experiments/results/multiarch-image.txt`. One `Approach` sentence
landed differently and is named: the default `images` table carries no
Platform column; the per-variant display is `--format '{{.Platform}}'`
and `inspect`'s `.Platform`/`.Architecture`/`.Os`, while the common
output is unchanged, which was that sentence's own goal.

# T-0209: Registry authentication, without a credential ever entering this tree

**Source:** `TOOL.md` section 6.2, section 11.1
**Category:** image
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

Every request podvm makes is anonymous. A private registry answers
401 and podvm has nothing to answer with, so the whole class of
image an agent sandbox actually runs is unreachable.

## Premise

Read. `crates/podvm-image/src/registry.rs` answers a `Bearer`
challenge with no credential, which is what the anonymous flow
needs and is all it does. ⚠ The challenge parser, the realm
handling and the per-scope token cache are already there and are
the parts this entry does not have to write.

## Approach

Read `~/.docker/config.json` and `$XDG_RUNTIME_DIR/containers/auth.json`,
both of which the audience's machines already have, and send Basic
to the token realm named by the challenge. `podvm login` writes
the same file docker writes.
⛔ **No credential is logged, put in an error, or written into a
result file**, and `registry.rs`'s `redact` already covers URLs.
`docs/security/secrets.md` binds.
⛔ A credential helper (`credsStore`) is executed only when the
config names one, never guessed, and a helper that fails is a named
refusal rather than a silent fall back to anonymous. Falling back
turns a permission problem into a 404 about a repository that
exists.

## Decision

Read docker's and podman's files rather than inventing a third.
podvm answers to both names, and a runtime that needs its own
credential file has not replaced either.
⚠ The genuine fork, with a recommendation: whether `podvm login`
writes a credential at all, given it lands in a file. Recommend
**yes, and only through the credential helper where one is
configured**, because refusing to write is not the same as the
credential not existing: it just moves it to a shell history.

## Prove

`./experiments/200-registry-auth.sh` exits 0 against the fixture of T-0206 with a required credential

## Done

**Done 2026-09-22.** `crates/podvm-image/src/credentials.rs` (one read
path, one write path), the Basic answer in `registry.rs`, and `podvm
login` with its three parity rows. `experiments/200-registry-auth.sh`
exits 0 twice in a row on host podman 6.1.2 against the T-0206 fixture
in required-credential mode, all 15 driver clauses green with all
outbound network blocked (`experiments/results/registry-auth.txt`): the loopback
isolation pair, the required config verifying, the anonymous 401 with
its Basic challenge, login storing owner-only with the user reading
back, authed pulls by tag and by digest to the seeded digest, a
schemeful server naming the same host, a wrong password failing naming
401, an anonymous pull failing naming the missing login, a bogus helper
failing naming the helper, and the two usage shapes at 125 and 1. The
test password is absent from the report in both runs.

Unit proof: 17 credentials tests and 10 login parser tests green inside
a full `dev.sh check` at rc=0. The login tests were seen red first: a
plant job inverted the `--password-stdin` requirement and 4 of 10
failed, then green again on the restored tree. `base64` 0.22.1 adds
zero crates: it is already in `Cargo.lock` as `ureq`'s dependency at
exactly this version, and the lockfile is untouched by this change.

Five findings, each with what settles it:

1. The change first shipped with no login flag rows, so `admit_all`
   refused login's own flags before parsing. Three rows now name
   `-u, --username`, `--password-stdin` and `-h, --help`, the parser
   takes the `=` forms `pull` already takes, and an empty username is
   a flag refusal: the read path skips entries with no user, so
   storing one would write a login that never reads back.
2. The Windows-backed `/w` bind reports every mode as 777 whatever
   `chmod` says (measured: `chmod 600` exits 0, `stat` reads 777;
   tmpfs reads 600). The driver's homes live on tmpfs, so the 600
   proof reads a filesystem with a mode bit.
3. `experiments/lib/engine.sh` `_in_roots` matches drive spellings
   case-sensitively: `C:/...` against a `c:/...` root refuses as
   outside. Not fixed here; the engine conversions belong to
   [T-1212](gate.md).
4. `experiments/325-parity-drive.sh` re-driven green at 164 rows, 202
   driven, 0 mismatches, 2 unreachable here. That retires a
   one-row staleness: [T-1004](packaging.md) added `--verbose`
   without re-driving, so the committed 160-row reading was already
   stale. The 2 unreachable are `run -i` and `exec -i`: the banner
   names no `-i` in this container (rc=0, with and without a pty),
   while the committed lane reading says it does. That disagreement
   is filed under [T-0808](cli.md), not fixed here.
5. The `Decision` fork lands as recommended: `login` writes, and
   where the config names a helper for the host it writes and reads
   only through the helper, with nothing stored beside a failed one.

Residual, each with what would reopen it: a TTY stdin blocks in
`read_to_string` (no guard; reopen with an `IsTerminal` refusal and
its test); `image login` refuses where docker has no such path (the
exit code against docker's own is unmeasured); there is no `logout`
verb; `login` performs no network verification, so wrong credentials
surface as a named 401 at pull (decided: an offline machine cannot
verify, and a check that needs the network is a pull).

⚠ Lane substitution, stated once beside every number above. The
`wsl-toolkit-podvm` base is unusable: `getpwnam(root)` and
`getpwnam(toolkit)` both fail, and `base ensure --probe` changed
nothing. Every Linux step above ran instead in
`docker.io/library/rust:1.98.1-bookworm` through host podman 6.1.2,
the same image the lane uses, with the tree copied and modes
restored from the index. What this does not establish: the
project's own lane procedure. A re-drive from a repaired base
would clear it; `base recreate` touches shared infrastructure and
is not taken unasked.

**Partial, 2026-09-25.** Issue 54 reopens this entry on the
residual list: a TTY stdin blocks in `read_to_string` with no
guard, `login` performs no network verification, and there is no
`logout` verb. Measured on the lane 2026-09-25
(`experiments/results/triage-353.txt` clauses `54-logout` and
`54-login-help`): `logout` exits 125 on its `None` parity row,
and the login help documents stdin-only passwords with no
prompt. Add an `IsTerminal` refusal for stdin with its test, so
a pipe-less caller is told rather than hung. Implement `logout`
(removing the registry entry) or keep the `None` row and say why
here. Record the docker exit code for `image login` if that
comparison is kept. Fix area is
`crates/podvm-image/src/credentials.rs` with `crates/podvm`.
Risk if wrong is an agent with a TTY stdin hanging where docker
refuses or prompts. Prove is the TTY refusal through the shipped
binary with its test, the `logout` arm either way, and the exit
code note.

**Done 2026-09-26.** All three arms, the `logout` one implemented:

* TTY refusal: `login` refuses where stdin is a terminal (exit 1,
  naming the pipe; podvm never prompts), through a pure
  `read_password` helper so tests own both arms: the refusal
  precedes any read (a panicking reader proves it), a pipe reads
  to the trimmed password, an empty pipe refuses.
* `logout [SERVER]` (default Docker Hub): `remove_login` deletes
  the entry from the file holding it or erases it through the
  configured helper (`helper_erase`, docker-credential protocol);
  a failed erase keeps everything and is a named 125. Nothing
  stored is still logged out and says so (`Not logged in to`,
  exit 1, the typo-surfacing refusal beside `rmi`'s). New parity
  rows (verb plus `-h, --help`), dispatch, usage, README line,
  and the `man` verb picks it up from the table.
* Exit codes: assigned by the measured 125/1 discriminator
  (`exit.rs`, `330` against docker 29.3.1): flag-shape refusals
  125, post-parse refusals (TTY, empty password, unknown second
  server, nothing stored) 1, helper/store failures 125, success
  0. Docker's own `login` codes are unmeasured on the reachable
  machines (no docker binary answers here); `330` covers no login
  case, so this note is the record.

Prove is the lane drive (musl debug binary, isolated HOME/XDG):
eight unit tests green; pty stdin exits 1 naming the terminal;
piped login exits 0 and stores; logout exits 0 naming the
removal with the entry gone; second logout exits 1 naming the
absence; fake-helper erase exits 0; bogus helper exits 125
naming it with the file entry kept. `login` still performs no
network verification, decided and recorded above: an offline
machine cannot verify, and a check that needs the network is a
pull.

# T-0210: The store's concurrency contract, written down and driven

**Source:** Found while reviewing M1 adversarially; `docs/conventions/code.md`, "assume the worst case per feature"
**Category:** image
**Milestone:** none
**Priority:** P1
**Effort:** L
**Status:** done

## Problem

The store takes one exclusive lock around each index
read-modify-write and nothing else. What happens when two podvm processes
pull different images at once, or one prunes while another pulls,
is not written down anywhere, so every future change to the store
is a change to an unstated contract.

## Premise

⭐ **Partly measured, and the measurement is the reason this is P1
rather than P3.** Two concurrent `podvm pull` runs of the same
reference into one store were driven on 2026-09-08: both exited 0,
the index parsed, one image and four blobs resulted, and no staging
file was left. ⚠ That is one ordering of one case. The cases NOT
driven are the interesting ones: a `prune` between another
process's space precheck and its first blob write, and two pulls of
DIFFERENT images racing on the same index.
⚠ A second gap is read rather than measured:
`crates/podvm-image/src/store.rs` names a staging file after the
process id, so a process killed with SIGKILL mid-blob leaves a
`*.partial` file that nothing ever removes.

## Approach

Write the contract into the module header as invariants, then drive
each one: what a reader may assume while a writer runs, what a
`prune` may delete while a `pull` is in flight, and what a crashed
process may leave. Then close the gaps the driving finds. A sweep
of orphaned staging files on store open is one of them, and it is
the "sweep that heals drift the happy path let slip" that
`docs/conventions/code.md` asks for.
⛔ The sweep removes only files this store's own staging directory
holds, resolved through `crates/podvm-image/src/contain.rs`.

## Decision

A stress experiment rather than a unit test. The failure is a race,
and a race that only a mock can produce is a race the mock's author
imagined. ⚠ The suite keeps its deterministic tests for the pieces;
the contract is proved against real concurrent processes.

## Prove

`./experiments/210-store-concurrency.sh` exits 0 with 8 concurrent workers over 3 references, and the store verifies afterwards

## Done

**Done, 2026-09-09.** The contract is seven invariants in
`crates/podvm-image/src/store.rs`'s module header, ⛔ **in the code rather than
here**, because a contract nobody reads while changing the store is not one.
`experiments/210-store-concurrency.sh` drives it in four clauses, against real
concurrent processes rather than a mock.

| clause | what it drives | reading |
| --- | --- | --- |
| 1 | I1, I2: eight writers, three DIFFERENT references, one index | 8 exits of 0, 3 distinct records, 12 blobs, 0 bad, 0 missing, 0 partials |
| 2 | I4: `prune -af` against a live `run` | the payload exits 0, prune names what it skipped, nothing it needed was deleted |
| 3 | I5: a `SIGKILL` mid-pull, then any later command | 1 staging file left, 0 after the next command |
| 4 | I5 from the other side: a sweep against a pull in flight | the pull exits 0 and its blobs verify |

⛔ **THE DEFECT THE CONTRACT FOUND, and it was found by writing I4 down rather
than by running anything:** `rmi` and `prune` asked `Store::in_use` **outside**
the index lock and `delete` took the lock afterwards. A `run` taking its
`Store::hold` in between kept its image lock and lost its blobs, and had the
lock FILE unlinked underneath it, so the next holder would have created a fresh
lock that excluded nobody. The check now happens inside `delete`, under the
lock, and `Store::hold` takes the same lock while it acquires the image lock.
`Held::Refuse` and `Held::Skip` are what let one checked place serve `rmi`'s
refusal and `prune`'s named skip.

⭐ **The orphaned staging file is swept, and what decides "orphaned" is a lock
rather than a pid.** A writer holds an exclusive `flock` on its own staging file
for as long as it is writing, so a file `Store::open` can lock is a file nobody
is writing. ⛔ Never a pid: a pid is reused, and the check that clears a stale
pid file is the race this whole mechanism replaces. Clause 4 is the half that
matters, because a sweep that removes what it can SEE breaks every pull in
flight.

⛔ **A staging name is now unique per CALL.** It carried only the pid, which is
[T-0113](probe.md) one crate over: two threads of one process take one name and
overwrite each other. `cargo test` runs tests in threads and
[T-0207](image.md)'s bounded concurrency would make it reachable in production.
The index's own temporary file had the same shape and the same fix.

⚠ **A trap this experiment paid for, recorded in it:** `timeout 900 podvm pull &`
makes `$!` the pid of **`timeout`**, so `kill -9 "$!"` kills the wrapper and
leaves podvm running. Clause 3 then read the sweep correctly refusing to take a
live writer's file as a defect, and reported a FAIL that was the harness's.

Follow-up 2026-09-23 (issue 17, client beta testing): the harness
misclassifies two environmental outcomes. A registry HTTP 429
(`TOOMANYREQUESTS`) is an HTTP-level refusal, not a connection failure,
but check 1's network pattern (`connect|resolve|timed out|tls|
certificate` at `experiments/210-store-concurrency.sh:124` and `:279`)
does not match it, so a rate-limited worker reads as a contract
failure. And check 2 cannot tell "holder died because prune removed
its rootfs" from "holder died because it never started": on a
chroot-denied host the holder exits 125 before prune runs, identical to
a deleted rootfs. Fix in the script, not the product: add the 429 class
to the network pattern (SKIP as quota, like a connect failure), and
classify a holder dead with 125 whose banner predates prune as SKIP on
hosts that cannot launch. Prove: the issue reporter's three runs
re-driven green-or-SKIP with the work dir preserved showing the 429
classified as quota. Close issue 17 with a comment showing the
re-drive and the two classifications as the guard that stops
recurrence.

Implemented 2026-09-25, in the script. Both network patterns (checks
1 and 4) now match `429`, `toomanyrequests` and `too many requests`
beside the connect failure classes, and check 2 captures the
holder's output: a holder dead at 125 naming `chroot(2) is denied`
reads SKIP instead of FAIL. The patterns were proved against
synthetic transcripts (a 429 body fires the SKIP arm, the T-1317
refusal fires the holder arm, an unrelated mismatch fires neither).

Driven the same day in the lane (`rust:1.98.1-bookworm`, kernel
7.2.0-WSL2-STABLE, binary built from these sources): exit 0 with
all four clauses genuinely green, none skipped (8 exits of 0 with
12 blobs and 3 records; holder ran with 1 lock held and exited 0;
SIGKILL staging swept to 0; live-writer pull exited 0). The new
SKIP arms did not fire there: no quota hit and no chroot-denied
host, so the reporter's exact 429 run is classified by the pattern
proof above rather than reproduced. One reading differs from the
committed 2026-09-09 run: clause 3 verifies `blobs=0` where it read
`blobs=2`. That is racy progress, not a verdict: the SIGKILL landed
before any blob committed this time, and `bad=0` with `partials=0`
after the sweep both times.

# T-0211: An image lock outlives its holder whenever anything forks

**Source:** Found by `cargo test --workspace` failing intermittently at the close of M2, then reproduced deliberately
**Category:** image
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`Store::hold` opens the image lock **without** `O_CLOEXEC`, which
is [T-0204](image.md)'s mechanism and is right: the guard has to
survive the exec so a concurrent GC cannot delete a rootfs a
running payload is using. ⛔ The consequence nothing accounts for
is that the fd is inherited by **every** child forked while the
lock is held, not only by the payload it was opened for. Any such
child keeps the `flock` alive for its whole lifetime, so
`Store::in_use` reports an image as held after its holder has
released it, and `rmi` and `prune` refuse an image nothing is
using.

## Premise

⭐ **Measured on 2026-09-08, twice: once by accident and once on
purpose.**

It first appeared as an intermittent failure of
`store::tests::an_image_a_container_holds_is_refused_by_rmi_and_skipped_by_prune`
at `crates/podvm-image/src/store/records.rs:237`, the assertion
`!s.in_use(&r).unwrap()` immediately after `drop(held)`. It did not
reproduce in eleven consecutive runs of that test alone or of the
whole `podvm-image` suite, and it reproduces in the **full
workspace run at 2 of 6**. That difference is the diagnosis rather
than noise: running a suite in isolation removes the other test
threads, and the other test threads are what fork. They are named:
`probe_cache`'s tests call `resolve`, which calls `measure`, which
runs the probe, and the probe is one freshly forked child per
probe.
⚠ **M1's own tip, `106aa6d`, measured 8 of 8 green**, in a worktree
at that commit. Both the defect and the fork that triggers it are
in M1's code and M2 touched neither, so M2 shifted the timing of a
race it did not create. ⛔ Why the probability moved is recorded as
**not diagnosed** rather than guessed at: it is not needed to fix
the defect, and the fix is not a timing change.

⛔ **"Flake" is not a root cause**, so it was reproduced
deliberately: hold the lock, `clone_fork` a child that sleeps,
drop the lock, and ask.

| when | `in_use` |
| --- | --- |
| after `drop(held)`, forked child alive | **true** |
| after that child exits | **false** |

⚠ The forking thread in the test binary is the probe: M0's design
is one freshly forked child per probe, and `cargo test` runs tests
in parallel threads of one process.
⛔ **It is not confined to tests.** `probe_cache::measure` forks
the same way, so any future call that measures the probe while an
image lock is held leaks that lock into 50 short-lived children.
Today's `pull` takes the probe answer before it holds anything,
which is why this has never been seen outside the suite.

## Approach

⛔ **CORRECTED ON 2026-09-09 BY BUILDING IT: the approach written
here first could not have worked, and the test proved it.** It said
to open the lock `O_CLOEXEC` and clear `FD_CLOEXEC` before the one
exec that wants it. `O_CLOEXEC` is close-on-**exec**, and there is
no close-on-**fork**: a `fork` duplicates every descriptor
unconditionally, and `flock(2)` is held on the open file
description the duplicates share, so it lives until the last of
them closes. The child that reproduces this defect, `clone_accepted`
in `pod_hostprobe::child`, one per `clone` probe,
**never execs at all**, so no `FD_CLOEXEC` setting can reach it.
The first build of this entry was red with the entry's own fix
applied.

⭐ **Two defences, because they cover two different failures.**
1. **The fork.** A fixed-size registry of fds that a fork must
   shed, in `pod_hostprobe::sys`, drained inside
   `clone_fork` itself before it returns into the child.
   `Store::hold` registers its fd and `Lock::drop` deregisters it.
   ⚠ Inside `clone_fork` and not in each caller's `Ok(0)` arm, so a
   caller who knows nothing about image locks still passes through
   it. Exact rather than a blanket close of everything above
   stderr: podvm knows which descriptors these are, and a range
   close would also shut fds a caller handed podvm deliberately.
   ⚠ Fixed-size and atomic because the child drains it between
   `clone` and `execve`, where allocation is not permitted; a
   seventeenth lock is refused by name rather than held unshed.
2. **The exec.** `O_CLOEXEC` on the lock fd. `std::process::Command`
   forks inside libstd and never passes through `clone_fork`, so
   the shed list cannot reach it and the flag is the only thing
   that does.
`Lock::hand_to_payload` undoes both for the one descriptor
[enter.md](enter.md)'s M3 exec hands to the container, immediately
before the fork that leads to that exec.
⛔ The test that found this is the plant. Two tests, one per
defence, and each mutation turns exactly **one** of them red, which
is how it was confirmed they are independent rather than one
mechanism written twice.

## Decision

Fix the inheritance, not the test. Marking the test `#[serial]` or
giving it its own process would hide a defect that is real outside
the suite; the suite found something and the finding is the point.
⚠ `fcntl(2)` was not in `pod_hostprobe::sys` and is two
lines there.
⛔ **Neither test may wait on a duration.** Both were written with a
sleep first and both were then intermittent for a *third* reason:
the child sheds after `clone` returns to it, and a parent that
asserts before the child is scheduled reads the fd as still open.
That is the same shape of failure this entry exists for, so each
test waits on a **fact**, a byte through a pipe from the forked
child, a line of stdout from the spawned one, and not on a delay.

## Prove

`cargo test -p podvm-image a_fork_while_the_lock_is_held_does_not_extend_it` and `cargo test -p podvm-image a_spawned_process_does_not_inherit_the_lock` both pass; the mutation half is re-proven by the retargeted `./experiments/157-lock-inheritance-prove.sh` (see the 2026-10-01 note below), and neither mutation may fail both

## Correction

**Reopened 2026-10-01 under wave-0 record work.** T-R000 correction 8 re-anchored the clause-2
sed to `close_in_children(fd)` in `Lock::try_acquire`, and the lane proves the
mutation lands (diff present, rebuild, 1 test run). The corrected script still
exits 1: both mutations exit 0. The `LOCK_UN`-on-drop refactor immunized both
oracles, which assert `in_use` after `drop(held)`. Remainder: retarget clause
2 `must_red` to `the_seventeenth_concurrent_registration_is_refused_by_name`,
which the quota arm still reddens; give clause 3 a pre-drop or fd-presence
oracle; correct the independence claim at
`crates/podvm-image/src/store/tests/locks.rs:106-108`.

## Done

**Done 2026-11-11.** `PODVM_PROVE_RUNS=30
./experiments/157-lock-inheritance-prove.sh` exits 0
(`experiments/results/lock-inheritance-prove.txt`).

| what was run | result |
| --- | --- |
| `a_fork_while_the_lock_is_held_does_not_extend_it`, alone, 30 attempts | 30 of 30 |
| `a_spawned_process_does_not_inherit_the_lock`, alone, 30 attempts | 30 of 30 |
| clause 2: the fork defence removed from `Lock::try_acquire_noting` | the fork test exits 101, the exec test exits 0 |
| clause 3: `O_CLOEXEC` removed from `Lock::open` | the exec test exits 101, the fork test exits 0 |

The three remaining clauses of the note of 2026-10-01 are closed this way:

* The two defences are in `pod_supervise::lock` (podcrates podcrates@T-060), not in
  this tree. The proof copies the podcrates checkout that cargo builds,
  plants each mutation in the copy, and points each podcrates package of
  `Cargo.lock` at the copy with `--config patch`
  (`crates/podvm-release/src/prove_t0211/plant.rs`). Each package moves
  together, so that `pod-supervise` and `clone_fork` use one fork-close
  registry. The proof restores `Cargo.lock` after each mutation.
* Clause 2 does not move to
  `the_seventeenth_concurrent_registration_is_refused_by_name`: that test
  calls `sys::close_in_children` directly, and the mutation does not touch
  it. Each of the two tests gets an fd-presence oracle before the drop
  instead. The forked child reads the lock fd with `fcntl(F_GETFD)`, and
  the spawned shell reads `/proc/$$/fd/N` after its exec. The `LOCK_UN` of
  `Lock::drop` cannot hide either reading.
* The independence comment at
  `crates/podvm-image/src/store/tests/locks.rs` now cites this run.

**Done, 2026-09-12.** `./experiments/157-lock-inheritance-prove.sh` with
`PODVM_PROVE_RUNS=30`, recorded in
`experiments/results/lock-inheritance-prove.txt`. ⛔ **A pass count out of
stated attempts, because one green run is what this entry was reopened for.**

| what was run | result |
| --- | --- |
| `a_fork_while_the_lock_is_held_does_not_extend_it`, alone, 30 attempts | **30 of 30** |
| `a_spawned_process_does_not_inherit_the_lock`, alone, 30 attempts | **30 of 30** |
| the fork defence removed from `Store::hold` | the fork test exits 101, the exec test exits 0 |
| `O_CLOEXEC` removed from `Lock::open` | the exec test exits 101, the fork test exits 0 |

⭐ **Each mutation reddens exactly one test, which is what makes the two
defences independent rather than one mechanism written twice.** The script
asserts the mutation landed before it reads either test, so a pattern that
matched nothing cannot read as a defence that held, and it restores the file
from a copy rather than with `git checkout --`.

⚠ **Each test is run ALONE, in its own process, which is the shape the `Prove`
names.** [T-0215](image.md) measured that several threads in one process are a
necessary condition for the suite's intermittency, so running these two tests
one per process removes that condition by construction. ⛔ **This entry is
therefore closed and the suite is still red.** T-0215 owns that, and a green
`cargo test --workspace` is not evidence either entry rests on.

# T-0212: The platform is decided at run time, and the store holds more than one

**Source:** Found by the operator on 2026-09-09, reading `src/spec.rs` of `pod-oci` (PodUtils/podcrates)
**Category:** image
**Milestone:** none
**Priority:** P0
**Effort:** M
**Status:** done

## Problem

⛔ **`oci::ARCH` was the constant `"amd64"`.** Every pull asked for
`linux/amd64` whatever machine podvm was running on, so a podvm
built for aarch64, once [T-0911](deps.md) made that possible, would
have fetched an amd64 rootfs and handed the payload an
`Exec format error` with nothing to say about why.
⛔ **And the store's key was `(repository, tag)`**, so a second
platform of one tag **deleted the first**: the record went, its
blobs were collected by the next `prune`, and a caller who pulled
both had one.

## Premise

⭐ **Measured on 2026-09-09**, `experiments/results/multiarch-image.txt`,
against `ghcr.io/pkgforge-dev/archlinux:latest`, which publishes one
tag across eight platforms.

| | |
| --- | --- |
| records for one tag after pulling two platforms, before | 1 |
| after | **2**, with two distinct image IDs |
| `usr/bin/bash` in the `linux/amd64` tree | `x86-64` |
| the same path in the `linux/arm64` tree | `ARM aarch64` |

⚠ The **index digest is the same for both** and that is correct:
it is what the tag resolved to and is the value
[T-0202](#t-0202-a-content-addressed-store-and-digest-parity-with-docker)
is accepted on. What differs is the image ID, which is the config
digest under the platform-specific manifest.

## Approach

`crates/podvm-image/src/platform.rs`, and the platform travels as
a value from the flag to the record.
1. **`--platform os/arch[/variant]`**, then
   `$PODVM_DEFAULT_PLATFORM`, then `$DOCKER_DEFAULT_PLATFORM`,
   then the platform this binary was built for. ⚠ docker's variable
   is honoured deliberately: podvm answers to `docker` on PATH and
   takes the same flags ([T-0803](cli.md)), so a caller who set it
   for their toolchain meant it here.
2. ⛔ **A bare word is an ARCHITECTURE**, as docker reads it:
   `--platform arm64` is `linux/arm64`. Reading it as an OS asks a
   registry for `arm64/amd64`.
3. ⛔ **The rust name is never the OCI name.** rust says `x86_64`
   where a registry says `amd64`, `aarch64` where it says `arm64`,
   `x86` where it says `386`. Each is a 404, or worse a wrong
   manifest, if guessed.
4. ⛔ **`armv6` and `armv7` do not collapse.** Both normalise to
   `arm` and the variant is the whole difference; losing it runs a
   v7 image on a v6 machine, which is an illegal instruction rather
   than a message. `arm64` and `arm64/v8` **are** one platform
   written two ways, so an absent variant on either side matches
   and a present-and-different one does not.
5. **`select_platform` runs two passes**, exact variant first. An
   exact match must beat a loose one appearing **earlier** in the
   index, which is the case a single pass gets wrong.
6. **The platform joins the store's key**, so two architectures of
   one tag coexist as podman's do. `Store::find_for` resolves the
   ambiguity by name, preferring the host's; ⚠ where the store
   holds the image for **no** matching platform it returns the hits
   unfiltered, so the caller can say "held, for another platform"
   rather than "no such image".

## Decision

Keep both platforms rather than replacing, which is podman's
behaviour and containerd-era docker's, not the classic daemon's.
⚠ The classic behaviour is defensible and was rejected for one
reason: replacing is **silent**, and the thing it silently discards
took a download. A caller who wanted one can `rmi` the other.
⚠ **Pulling a platform this machine cannot execute is allowed and
is not even a warning at `pull`.** It is what a caller building for
another machine wants. The refusal belongs at `run`, and only where
nothing can execute it, which is [T-0506](enter.md).

## Prove

`./experiments/270-multiarch-image.sh` exits 0

## Done

**Done 2026-09-09.** Five clauses, all green. Clause 3 is the one that makes the
other four worth anything: a record can *say* `linux/arm64` and hold amd64
bytes, so it reads the ELF machine word out of a binary **inside the extracted
tree** rather than trusting the metadata that was just written.

⚠ Clause 4's refusal names what the index does offer, because a bare 404 leaves
a caller unable to tell a typo from an image that was never built for them. It
exits **125**, a runtime failure, while clause 5's malformed `--platform` exits
**2**, invalid input, which is [T-0110](probe.md)'s contract holding across a
new flag.

⛔ **CORRECTED 2026-09-22, AND THE CLAUSE-5 SENTENCE ABOVE WAS WRONG TWICE.**
[T-0802](cli.md) measured docker's discriminator after this entry closed:
125 is what a flag parser refuses, 1 is what the verb refuses afterwards.
podvm's `pull` parser takes any string as `--platform`'s value and the verb
refuses `a/b/c/d`, which is the `images --format '{{.Nope}}'` row, so clause
5 asserts the cli-error code 1. `experiments/270-multiarch-image.sh` carried
the 125 expectation from before that measurement and went red on it from the
2026-09-21 engine conversion; the run in
`experiments/results/multiarch-image.txt` is green again. If a future `330`
run with a daemon measures docker refusing a malformed `--platform` in its
own parser, this reopens as a code change.

⭐ **The registry is `ghcr.io` and that is part of the entry, not an accident.**
[T-0206](#t-0206-a-registry-fixture-so-the-acceptance-stops-depending-on-somebody-elses-quota)
is open because Docker Hub's anonymous quota can turn this project's acceptance
red; ghcr has none, and `ghcr.io/pkgforge-dev/archlinux` carries the eight
platforms this question needs.

---

⛔ **A SECOND DOOR, FOUND BY THE SESSION'S OWN DOOR SWEEP ON 2026-09-09 AND
FIXED.** `Store::find_for` was given the platform and `Store::find_one` was not,
and `extract` and `inspect` reach the store through the second. `find_one` took
`.next()`, which was harmless only while a store could not hold two records for
one tag; **this entry is what made it hold one per platform**, so the same line
then meant `podvm extract alpine` silently unpacked whichever platform was
pulled most recently. Selected **by position**, which
`docs/conventions/code.md` forbids and which `Store::find`'s own comment calls
out three functions above.

⭐ **`find_one_for` prefers the host's platform and refuses what survives that.**
Preferring rather than demanding, because a store holding exactly one foreign
platform and asked for nothing in particular is not ambiguous; ambiguity is two
or more surviving the preference, and then podvm names them and stops.
`extract` grew `--platform`; `inspect` did not, because docker's has none either
and the refusal is now the honest answer there.

| | |
| --- | --- |
| `podvm extract <img>` on a two-platform store | the host's, `linux/amd64` |
| `podvm extract --platform linux/arm64 <img>` | the other one |
| `podvm extract --platform linux/riscv64 <img>` | exit 125, `The store holds it for linux/amd64, linux/arm64` |

⚠ **The door sweep is the only lens that finds this.** Every test of `find_for`
passed throughout, because `find_for` was never the door that was open.

# T-0213: A registry with no certificate, or one nothing trusts, and the refusal kept

**Source:** Asked for by the operator on 2026-09-09
**Category:** image
**Milestone:** none
**Priority:** P0
**Effort:** M
**Status:** done

## Problem

⛔ **podvm could not reach a local registry at all.** A registry on
loopback speaks plain HTTP, or HTTPS with a self-signed
certificate, and [T-0201](#t-0201-registry-client-https-only-with-no-plain-http-fallback)
refused both with no way to say otherwise. That is most of the
registries a developer actually runs, and podvm answering "HTTPS
only" to `localhost:5000` is podvm being useless rather than
careful.

## Premise

⭐ **T-0201's finding is real and is kept.** It refused a plain-HTTP
**fallback** because tcp/80 egress is black-holed on the runtimes
podvm targets, so an automatic downgrade **hangs** rather than
failing. ⚠ What that never justified is refusing a registry the
caller has explicitly named. The distinction this entry draws is
between a **fallback** and an **instruction**.

⛔ **And the rule that forbade this did not exist.**
`crates/podvm-image/src/tls.rs` said "there is no skip
verification path here... `docs/security/remote-ops.md` and the
environment note in `AGENTS.md` both say never to disable
verification". Checked on 2026-09-09: `remote-ops.md` says nothing
about TLS at all, and `AGENTS.md`'s note is an instruction to
**the agent** about this development container's intercepting
proxy, not a rule about what podvm may offer. A rule was cited
where it was not written.

## Approach

`crates/podvm-image/src/transport.rs`, a policy resolved once and
then carried by value.
1. **`--insecure-registry HOST`**, repeatable, docker's flag and
   docker's meaning: for that host, do not verify, and fall back to
   plain HTTP if HTTPS cannot connect.
2. **`--tls-verify=false`**, podman's flag and podman's meaning:
   per **invocation**, not per host. ⛔ It does **not** permit plain
   HTTP: not verifying a certificate and not having one are
   different asks, and clause 5 asserts they stay different.
3. `$PODVM_INSECURE_REGISTRIES`, comma separated, and a config
   file at `$PODVM_CONFIG` else
   `$XDG_CONFIG_HOME/podvm/registries.conf`, one host per line.
   ⛔ A bad line is refused with its **line number**, never skipped:
   a silently ignored entry is a registry the caller believes is
   permitted and is not.
4. ⛔ **Every downgrade is announced on stderr**, naming the
   registry, and an ordinary pull says nothing. A disclosure
   printed on every run is a disclosure nobody reads.
5. The `http://` refusal moves from `Reference::parse` to `pull`,
   because only there is the policy in scope and only there can the
   message **name the flag that would permit it**.

## Decision

An instruction, never a discovery. podvm does not probe a registry
to learn that it speaks HTTP; it is told, and only then does one
failed HTTPS connect turn into one HTTP retry.
⚠ **Two agents, not one with a switch.** A `ureq::Agent` carries one
`ClientConfig`, one proxy setting and one connection pool, so
verifying for one registry and not another through the same pool is
how a verified connection gets reused for an unverified request.
They are keyed on `(verify, proxy)` and built lazily.

## Prove

`./experiments/280-insecure-registry.sh` exits 0

## Done

**Done 2026-09-09.** Seven clauses, all green, against two real `registry:2`
instances: one plain HTTP, one with a certificate generated by the script.

⭐ **A defect this found that no unit test could, and it is the reason clause 3
leaves the proxy set.** The first working build pulled the loopback registry
**through the environment's intercepting proxy** and came back `HTTP 405`, which
reads as a broken registry and is a proxy refusing a non-CONNECT request. ⛔ A
loopback registry is never reached through a proxy now, whatever the environment
says, because a proxy cannot reach the caller's own loopback; `NO_PROXY` is
honoured on top of that, both spellings, matching a bare host or any parent
domain. ⚠ `ureq` 2's `try_proxy_from_env` does not consult `NO_PROXY` at all, so
this had to be decided in podvm rather than delegated.

⚠ **A bare IPv6 address has colons and no port**, so splitting an endpoint at
its last colon turns `::1` into the host `::`. The first `is_loopback` did
exactly that and its own test caught it.

⚠ **The clause that keeps clause 3 honest is clause 4**: naming one registry
insecure must change nothing for a second one, and it is asserted rather than
assumed.

# T-0214: A blob body cut off mid-stream is not retried, and the bounded retry is around the wrong thing

**Source:** Measured by `experiments/240-distro-sweep.sh` on 2026-09-09
**Category:** image
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

⛔ **`Registry::get` retries the REQUEST and `Registry::blob`
streams the BODY, so a transfer that dies after the first byte is a
failed pull with no second attempt.** The M5 sweep lost a whole row
to it: `fedora` reported `no-pull`, and the reason was one
truncated body rather than anything about the image, the registry
or the row's own subject.

## Premise

⭐ **Measured, and it reproduces the same way twice: it fails, and
then the identical command succeeds.** From
`experiments/results/sweep/fedora.out`, 2026-09-09:

```
no-pull quay.io/fedora/fedora@sha256:e78cd1a6…ee95c
podvm: GET /v2/fedora/fedora/blobs/sha256:419b79a0…1d21:
  reading the blob body after 2097153 byte(s):
  response body closed before all bytes were read
```

⚠ 2,097,153 is 2 MiB and one byte, which is the shape of a proxy
cutting a transfer rather than a registry ending one. The same pull,
run again by hand with no other change, completed: `419b79a05f4b:
Pull complete`.
⚠ `src/registry.rs` of `pod-oci` (PodUtils/podcrates) is the loop that
gives up; `src/registry/http.rs` of `pod-oci` (PodUtils/podcrates) is the
bounded retry, and it is one level too high to see this.

## Approach

Put the retry around the whole of one blob rather than around the
request that starts it.
1. `blob` takes a sink it can RESTART. The staging file is the
   caller's, so the contract has to say who truncates it: either the
   caller hands a factory, or `blob` is told the staging path and
   owns the file. ⭐ Recommend the second, because the verifier
   already owns the "did every byte arrive" question and a caller
   that resets a sink it did not fill is a second place to get it
   wrong;
2. the same `ATTEMPTS` and the same `backoff`, from the same
   constants, so a blob is not retried on a schedule of its own;
3. ⛔ **A partial body is never committed and never counted.** The
   digest is computed over the bytes that arrived, so a restarted
   attempt starts a new verifier;
4. ⛔ **A Range request is NOT the mechanism.** Resuming at an offset
   means trusting that the prefix already written is the prefix of
   the blob podvm asked for, which is exactly what the digest exists
   to establish and cannot establish until the last byte.

## Decision

Retry the transfer, not the byte range. A truncated body is cheap to
refetch at these sizes and a resumed one cannot be verified until it
is whole anyway.
⚠ The genuine fork, with a recommendation: whether a retried blob is
announced in the transcript. Recommend **yes, one line**, naming the
attempt and the byte count that arrived: podvm's audience is
automated, and a pull that quietly took three tries is a link
degrading with nothing to show for it.

## Prove

`./experiments/240-distro-sweep.sh` reports `no_pull 0`, and `a_restarted_staging_file_holds_only_the_second_attempt` asserts the sink half

## Done

**Done 2026-09-09.** `crates/podvm-image/src/registry.rs`, and the retry moved
one level down rather than being added: `Client::blob` loops over the whole
transfer, `Client::drain` is one body, and `Registry::get`'s own bounded retry
still covers the request that starts each attempt.

⭐ **The sink is restarted rather than resumed**, through a `Restart` trait
implemented for `StagedFile`. ⛔ `set_len(0)` AND a rewind: truncating alone
leaves the offset where the cut-short attempt left it, so the retry lands two
megabytes in and the file is a hole followed by the second attempt --  which on
a sparse filesystem reads back as NUL bytes and fails the digest a long way from
the cause. `a_restarted_staging_file_holds_only_the_second_attempt` asserts it
by writing something SHORTER the second time, which is the only shape that
catches a missing rewind.

⛔ **Only a transport failure is retried.** A digest or size mismatch is a
registry serving different bytes than its descriptor declares, and asking it
again is the spiral `docs/conventions/forbidden-patterns.md` names.

⚠ **The `BufWriter` came out.** `blob` restarts the sink, and a `BufWriter` has
no way to discard what it is holding. The fetch already writes one 128 KiB chunk
at a time, so it was adding a copy rather than a saving.

⚠ **The retry is announced, one line**, naming the attempt: podvm's audience is
automated, and a pull that quietly took three tries is a link degrading with
nothing to show for it.

⛔ **THE RETRY HAS NOT BEEN OBSERVED FIRING, and that is written down rather
than implied.** What is established is the failure -- twice, at the same byte
count -- and the sink half, by
`a_restarted_staging_file_holds_only_the_second_attempt`. The sweep run after
this landed reported `no_pull 0` and an isolated cold pull of the same blob
completed with no retry line, so the truncation is intermittent and this run
does not say which of the two cleared it. ⚠ `240-distro-sweep.sh` now keeps the
pull transcript of EVERY row rather than only of a row that failed to pull,
because the retry fires inside a pull that then succeeds: a transcript kept only
on failure can never show it.

⛔ **The `Prove` was amended twice** and the second time for that reason. It
first asked for a fault injected into `150-image-acquisition.sh`, which would
assert the loop against a fault this project invented rather than the one it
met; and then for `no_pull 0`, which the sweep can reach without the retry ever
running. What it names now is the pair that is actually asserted: the acceptance
pulling every row, and the unit test for the restart.

# T-0215: Four lock tests fail in two runs of five, and the gate has never said so

**Source:** `crates/podvm-image/src/store.rs`; `pod_hostprobe::sys`
**Category:** image
**Milestone:** none
**Priority:** P0
**Effort:** M
**Status:** done

## Problem

⛔ **`cargo test --workspace` is not deterministic, and the tests
that are not deterministic are the lock tests.** Measured on
2026-09-11 inside `docker.io/library/rust:1.98.1-bookworm`:
**5 of 12 runs failed**, and four different tests were involved:

```text
run  2  a_fork_while_the_lock_is_held_does_not_extend_it
run  4  a_fork_while_the_lock_is_held_does_not_extend_it
run  5  an_image_a_container_holds_is_refused_by_rmi_and_skipped_by_prune
run  5  two_holders_of_one_image_both_have_to_go_before_it_is_free
run  7  a_spawned_process_does_not_inherit_the_lock
run  9  a_spawned_process_does_not_inherit_the_lock
run  9  two_holders_of_one_image_both_have_to_go_before_it_is_free
```

⛔ **What it costs if it is a product defect and not a test one**:
`in_use` is what `prune` asks before it deletes an image's blobs,
and the launcher's held lock is the only thing that answers. A
wrong `false` deletes the blobs a running container is about to
execute out of, which is the defect T-0211 and I4 were paid for.
⚠ **The count in the title is two short and the set is six, not
four.** `experiments/153-store-lock-race.sh` added two on
2026-09-12, both about the sweep rather than about `in_use`:
`opening_a_store_sweeps_what_a_killed_process_left` and
`the_sweep_takes_an_abandoned_partial_and_leaves_a_held_one`. The
title keeps its wording because it is how this entry is cited.
⭐ **AND EVERY FAILURE CAPTURED SO FAR IS IN THE SAFE DIRECTION.**
Every one of them read a lock as HELD when nothing held it: `rmi`
refuses an image nothing uses, and a sweep leaves an abandoned file
behind. ⛔ **A wrong `false` has never been observed**, and the
assertion that would catch one,
`two_holders_of_one_image_both_have_to_go_before_it_is_free`'s
middle line, has not failed once. ⚠ The clause table below carries
the run counts; the failing runs themselves were not counted across
all passes, so no total is quoted here. So the cost quoted above is
still the cost if the direction ever reverses, and it is not what
has been measured. The entry stays P0 because the gate is red.

## Premise

⭐ **Two conditions are necessary and both are measured.** Several
threads in ONE process: `experiments/153-store-lock-race.sh`
clause 2 reads 0 of 12 three times and 0 of 20 twice. A concurrent
fork: clause 6 reads 0 of 20 in each of four takings and 0 of 30 in
each of two more. ⚠ Neither is the cause, and the fork's role is
not the one it looks like: a fork makes a SECOND REFERENCE to the
open file description, which is what stops the holder's own `close`
from completing the release.
⛔ **The refusal has no holder at all.** Captured at the
`EWOULDBLOCK` itself rather than at the assertion: no row in
`/proc/locks`, no descriptor on the inode in any process on the
host, and the SAME descriptor succeeding on the next attempt a
microsecond later. The `Done` record below carries the captures and
the fix that follows from them.
⚠ **The filesystem is not the cause**, which cost a run to find
out. Clause 7 moved every lock from this container's `overlayfs`
`/tmp` to a `tmpfs` and changed nothing else: 6 and 10 of 20, then
9 and 7 of 20.
⛔ **FIVE MECHANISMS WERE CLOSED BEFORE THIS ONE AND NOT ONE OF
THEM MOVED THE RATE.** Every one asked which descriptor a forked
child holds, and the answer was that no child held anything. Two of
the five are KEPT in the tree, on [T-0211](image.md)'s invariant
and NOT on any measurement here: `Lock::try_acquire` registers every
lock it builds, and `sys::shed_after_fork` drains the shed table in
a child libstd forked. ⚠ A change kept on an invariant rather than
on a measurement is recorded as exactly that, so a later reader
cannot find it in the history and conclude it was the fix.
⭐ **The five, the figures they were closed on, the clause series
behind them and the three wrong readings of the fork control are
in**
[`../docs/history/2026-09-12-store-lock-race-dead-ends.md`](../docs/history/2026-09-12-store-lock-race-dead-ends.md),
moved there in their original words when this entry closed. They
are a dead end with what it cost, and a reader does not need them
to use the lock code correctly today.

## Approach

⛔ **Establish the blast radius before fixing anything.** The first
question is not how to fix it; it is whether a single-threaded
podvm process can reach it at all. A race that only a test harness
with many threads in one process can produce is a test defect and is
fixed in the test; one that a launcher and a `prune` can produce is
a P0 in the product, and the two fixes are different.
1. ✅ **Done on 2026-09-12.** Reproduced under a loop, with the
   failing assertion and the descriptor state captured.
   `experiments/153-store-lock-race.sh` and
   `experiments/results/store-lock-race.txt`.
2. ✅ **Done. Every candidate about which descriptors a CHILD holds
   was closed and none of them moved the rate.** The `Premise`
   carries the five, each with what it was worth. ⚠ It took FOUR
   readings of clause 6 to get the fork question right, three of
   them with a fork still in the run, and the entry keeps that so
   the next control is derived from the call graph rather than from
   the test names.
3. ✅ **The gate was the second finding and it is answered.** CI ran
   `cargo test --workspace` and reported green while the suite
   failed two runs in five, because a single run is not evidence
   for a racy suite.
   `releasing_a_lock_frees_it_even_while_a_duplicate_descriptor_lives`
   is deterministic, so one run is now enough.
4. ✅ **The holder is named, and there was never one.** Threads in
   one process are necessary, a fork is necessary, and the refusal
   itself is spurious. Four measurements were named and all four
   are taken:
   a. ✅ **Clause 7 ruled the filesystem out.** It moved every lock
      from this container's `overlayfs` `/tmp` to a `tmpfs` through
      `TMPDIR` and changed nothing else. The failure arrived at
      **6 and 10 of 20**, and at **9 and 7 of 20** on a second
      taking. ⭐ A negative result, and it costs the next session
      the run it would have made;
   b. ✅ **Registering the other eight `Lock` sites changed
      nothing**, and neither did shedding on libstd's fork, and
      neither did widening the pre-registration window, and neither
      did hooking the one spawn that was bare by design;
   c. ✅ **The instrument was moved to the moment of the refusal,
      and that is what answered it.** Everything before it ran from
      the assertion, microseconds too late: the shortest refusal it
      chased had already cleared, and the committed captures show
      the transient gone on the next attempt 1 to 4 us later;
   d. ✅ **The same descriptor, retried at once, is the reading
      that settled it.** Nothing else changes: the same fd, the
      same operation, microseconds later.

## Decision

⭐ **`Lock::drop` releases the lock EXPLICITLY, with
`flock(LOCK_UN)`, before it closes the descriptor.**
⛔ **Closing is not releasing while anything else holds a reference
to the same open file description**, and a `fork` makes exactly
that. `LOCK_UN` removes the record in the releasing thread, whatever
the reference count is, so the release is finished when the line
is.
⚠ **One lock is exempt and it is the one that is meant to be
inherited.** [`Lock::hand_to_payload`] sets a flag that turns the
explicit release off, because the payload holds a duplicate of that
same description and `LOCK_UN` would take the lock from it too.
⛔ **The close stays and is not replaced.** It is what makes the
lock correct across an unexpected death, where no `Drop` runs.
⛔ **No change to the eight registrations or to the shed hook**,
which are kept on [T-0211](image.md)'s invariant and not on this
measurement, and the `Premise` says so in those words.
⚠ The tempting fix was to serialise the lock tests, which makes the
suite green and answers nothing. ⛔ It stayed refused, and the
answer came from the instrument instead.

## Prove

`cargo test -p podvm-image releasing_a_lock_frees_it_even_while_a_duplicate_descriptor_lives` and `cargo test -p podvm-image a_lock_handed_to_the_payload_outlives_this_process_dropping_it` both pass, and `PODVM_RACE_CLAUSES="0 1 6 12 13 14" ./experiments/153-store-lock-race.sh` reports the subject at 0 of 30 in both passes, clause 12 red on the first guard and on the subject, and clause 14 red on the second, and the script itself exits 0. ⛔ Clauses 12 and 14 DELETE the release and the exemption in turn and assert the red, because a fix nobody has seen fail is worth as little as a check nobody has seen fail

## Done

**Done 2026-09-12, and the mechanism is named rather than guessed.**

⛔ **`close(2)` IS NOT A RELEASE WHILE ANYTHING ELSE REFERENCES THE SAME OPEN
FILE DESCRIPTION.** `Lock::drop` released by closing its descriptor. A `fork`
makes a second reference to the description, so after one the holder's own
`close` no longer completes the release: the record is taken away when the LAST
reference goes, and where that is the child, it happens asynchronously with
respect to this process's next `flock`. `in_use` read those windows as an image
still in use after its holder released it, and a sweep left an abandoned file
behind. ⭐ That is why a concurrent fork was a necessary condition all along,
and why nothing about WHICH descriptors a child holds ever moved the rate.

⭐ **The reading that settled it, taken at the `EWOULDBLOCK` itself rather than
at the assertion.** Every instrument before it ran while the assertion message
was being formatted, by which time the refusal was over: the committed captures
show it gone on the next attempt, 1 to 4 us later. ⛔ **Clause 13 takes it**: it
deletes the release, turns the capture on, and runs the subject thirty times.
All thirty fail, and the captures carry **two signatures, which are one
mechanism in two phases**.

⭐ **While the second reference is OPEN, the lock is genuinely held** and the
kernel says so. Thirty captures, one per run:

```text
AT THE REFUSAL, on inode 132694, probe fd 28:
  kernel: 4: FLOCK  ADVISORY  READ 101032 00:29:132694 0 EOF
  the same fd was still refused after 77792 retries and 20000 us, so a holder is real
```

⚠ That is the regression test's duplicate descriptor, holding the description
open across a drop that no longer releases. The retry counts run from 54,536 to
106,929 over the instrument's full 20 ms bound.

⛔ **While it is being TORN DOWN, the lock is refused with nothing holding it
anywhere.** Eleven captures in the same thirty runs:

```text
AT THE REFUSAL, on inode 132740, probe fd 25:
  kernel: NO FLOCK ROW ON THIS INODE, yet the flock was refused
  THE SAME FD SUCCEEDED on retry 1 after 2 us, so there was no holder
  no descriptor on this inode in ANY process, the probe's own apart
```

⚠ Most clear on the first retry, 1 to 3 us later. The slowest ran 344 us and
1372 retries, which is still three orders of magnitude short of a holder.

⭐ **That second signature is the race as it arrived for three sessions**, and
it is why every earlier instrument answered "nobody": there was nobody, by the
time anything looked. The refusal is the tail of a release that the holder's own
`close` did not finish.

⭐ **The fix is one syscall and it is in the releasing thread.**
`Lock::drop` calls `flock(fd, LOCK_UN)` before the close, so the record is
removed here rather than whenever the last reference happens to go.
`Lock::hand_to_payload` sets a flag that turns it off for the one lock that is
meant to be inherited, because the payload holds a duplicate of that same
description.

⭐ **Proved from both sides, and `experiments/results/store-lock-race.txt` is
the run:**

| the reading | before | after |
| --- | --- | --- |
| clause 1, the subject | 5 to 12 of 20 across twenty passes | ⭐ **0 of 30, twice** |
| clause 12, the release deleted, the subject | - | ⛔ **30 of 30** |
| clause 12, the release deleted, the regression test | - | ⛔ **red, exit 101** |
| clause 13, the captures with the release deleted | - | 30 with a real holder, 11 with none at all |
| clause 14, the exemption made unconditional | - | ⛔ **red, the payload guard** |
| clause 6, the fork control | 0, 0 | 0, 0 of 30 |

⭐ **`releasing_a_lock_frees_it_even_while_a_duplicate_descriptor_lives` is the
guard, and it is DETERMINISTIC where the defect was one run in two.**
`F_DUPFD_CLOEXEC` gives a second reference to one open file description, which
is exactly what a child gets, so the test needs no second process, no thread and
no timing. ⛔ Clause 12 deletes the `LOCK_UN` line and asserts the test goes
red, because a fix nobody has seen fail is worth as little as a check nobody has
seen fail.

⛔ **AND THE EXEMPTION HAS ITS OWN GUARD, BECAUSE IT IS THE HALF THAT WOULD
BREAK IN SILENCE.** `a_lock_handed_to_the_payload_outlives_this_process_dropping_it`
hands a lock to a payload, holds the payload's duplicate, drops this process's
`Lock`, and asserts the image still reads as in use. ⚠ Without the exemption a
running container's image would read as free the moment the launcher's `Lock`
went, and a concurrent `prune` could delete the rootfs it is executing out of,
which is what [T-0204](image.md) and invariant I4 were paid for. ⭐ Clause 14
makes the release unconditional and asserts the guard goes red.

⚠ **AND THE EXEMPTION KEEPS THE ASYNCHRONOUS RELEASE, WHICH IS THE ONE PLACE
THAT IS CORRECT.** A handed lock is released by the LAST reference and never by
this thread, because that is what handing it means. So the window this entry is
about survives for that one lock: after a container really ends, its image can
read as in use for a few hundred microseconds. ⛔ **That is the safe direction**,
it self-corrects on the next attempt, and the dangerous direction cannot happen
because the lock is genuinely held while the payload lives.
⭐ **The guard says so rather than asserting immediacy.** A first draft of it
asserted the image was free the instant the payload's descriptor closed, and it
failed **9 and 13 of 30** for exactly the reason this entry names. It waits for
the release to ARRIVE now, which is the property the design provides.

⚠ **What this does NOT claim.** The blast radius is unchanged: the product, as
measured, could not reach this. Several threads in one process are a necessary
condition, clause 2 at 0 of 12 three times and 0 of 20 twice, and the process
that holds an image lock for a container's life is measured single-threaded in
`experiments/results/lifecycle-loop.txt`. ⭐ The defect was real and the fix is
in the product, because a `prune` in a future threaded caller would have hit it
and the failure was only ever in the safe direction by luck.

# T-1310: The store suite exhausts the sixteen fork-shed slots, and the victim varies

**Source:** `TODO/PROGRESS.md` 2026-09-21 record (inherited figures, re-taken in task 1); `crates/podvm-image/src/store/files.rs:105`; `pod_hostprobe::sys`
**Category:** image
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

Full parallel runs of the `podvm-image` suite intermittently refuse
with `this process already holds 16 locks, which is every slot
podvm has ... (T-0211)`. The victim varies with scheduling
(`two_holders_of_one_image...`, `two_staging_calls...`,
`two_platforms...`). A serial run passes 97 of 97. The pool is
process-wide and fixed at `FORK_CLOSE_SLOTS`
(`pod_hostprobe::sys`), and every
`Lock::try_acquire` takes one slot
(`crates/podvm-image/src/store/files.rs:105-123`). Libtest runs the
suite in threads of one process, and each `two_*` test holds two or
more locks at once, so parallel neighbours exhaust the pool and the
test that asks last is refused.

## Premise

⭐ **The figures above are inherited, not measured here.** They come
from the 2026-09-21 record, written in this same continuous session:
three reds around one change, all with the 16-slot signature, then
97 of 97 with `--test-threads=1`, then a fully green fourth gate.
Task 1 re-takes them in this lane before any code changes, because a
rate from another lane is a reading from that lane.
⭐ **What was checked here, at file and line.**
`FORK_CLOSE_SLOTS` is 16
(`pod_hostprobe::sys`). Every lock registers
(`crates/podvm-image/src/store/files.rs:105-123`), including staging
locks: a `StagedFile` holds one for its life
(`crates/podvm-image/src/store/records.rs:312-316`). So do transient sweep
and `in_use` probes. Every store test reaches `Store::open` through
`scratch` or directly. A production process holds at most three at
once by inspection: one image lock plus transient index or staging
locks. The spawn path is asserted single-threaded
(`nothing_on_the_spawn_path_can_spawn_a_thread`,
`crates/podvm-supervise/src/launcher/tests.rs:15`). `pull` resolves the
probe before it stages anything
(`crates/podvm-image/src/pull.rs:93`, and [T-0211](image.md)'s
premise). So no production shape on record reaches sixteen. Only
the harness does, and its thread count scales with the machine's
cores.
⛔ **Two predecessors refused the test-only fix, and this entry is
distinguished from both.** [T-0211](image.md) refused `#[serial]`
because the fork leak was reachable in production. [T-0215](image.md)
refused serialising the lock tests because the late release was a
product defect. Here the exhausted pool is unreachable in production
by the inspection above, so the suite is the only holder that
exceeds the design, and the fix belongs in the suite. If task 1
refutes the inspection, the decision flips to candidate 2, and this
paragraph carries the flip.

## Approach

Three candidates, each with what refutes it. A fourth pass follows
for what the three miss.
1. Serialise every store test under one suite mutex (test-only).
   Each test takes it. `FORKING_TESTS` goes away, subsumed: fork
   tests must also exclude store tests, because a forked child
   inherits another thread's lock, which is T-0211's shape. A
   deterministic ceiling test fills all sixteen slots under the
   mutex and asserts the seventeenth is refused by name. That pins
   the ceiling and proves the mutex excludes. Refuted if any
   production path holds sixteen locks. Inspection says none does.
   T-0207's future pool is the risk, and the contract below bounds
   it.
2. A growable slot table in the product, with no ceiling. The parent
   allocates and never frees. The child only reads atomics and
   closes, so the fork path stays signal-safe. Plausible mechanism,
   **not recommended**. A bug in it leaks locks silently, which is
   the exact class this family fights, and it answers T-0207, a
   consumer that does not exist yet.
3. A larger fixed number. **Refuted.** The libtest thread count
   scales with machine cores, so demand scales with the machine, and
   any fixed number is the same wall moved. The ceiling row
   (`docs/conventions/forbidden-patterns.md`) names it.
4. Second pass. Transient sweep and `in_use` locks also consume
   slots, so the mutex covers every test that reaches the store, not
   only the holders. The probe crate's test binary owns a separate
   table (one process per test binary), so it stays out. The
   gate-rate question, one run is not evidence for a racy suite,
   stays with [T-1204](gate.md)'s neighbourhood. This entry's Prove
   uses repeats, which is evidence for that question without
   settling it.

## Decision

Implement candidate 1. One `STORE_TESTS` mutex in the `store.rs`
test module. Every test that reaches the store takes it, with the
`into_inner` poison precedent `FORKING_TESTS` already sets. The
ceiling test pins sixteen plus refusal. One contract line goes into
[T-0207](image.md) in the same implementation change: its pool bound
plus transient locks stays under sixteen, or that entry grows the
table with its own measurement. No gate-check change, so no plant is
owed. Recommend **P1, S**: the product is unaffected, and the work
is one mutex, one test, one script, and repeated runs.
In scope: a deterministic parallel suite; the ceiling pinned by
test; the T-0207 contract line.
Out of scope: gate rate reporting; any change to the sixteen-slot
mechanism; T-0207's bound value.
Tasks: (1) re-measure in this lane: parallel runs to first refusal
or N, serial control twice, all with conditions; (2) the mutex
conversion plus the ceiling test; (3)
`experiments/326-store-contention-prove.sh` (0 ran and matched, 1
ran and did not, 2 could not run) with committed results; (4) three
review passes, the gate, and the record.
Pitfalls: a test that forgets the mutex reintroduces the flake
silently, so the implementation review greps every test body for the
acquisition line. One mutex only, never nested, so no deadlock
shape. Poison uses `into_inner`, never a panic.
Acceptance gate: `docs/methodology/gate.md`, all three parts. Part
(a) runs in the Linux lane (`sh scripts/windows/run-in-base.sh`).
Part (b) is the 326 script green there. Part (c) asks the true,
consistent, and cold-usable questions over the entry, the test diff,
and the script.
No item here needs the operator. No credential, no remote system, no
ruling: the ruling this family needed arrived with the
authorisation, and the open gate-rate question is recorded where it
belongs rather than decided here.

## Prove

`./experiments/326-store-contention-prove.sh` exits 0

## Done

**Done 2026-09-21.** One `STORE_TESTS` mutex in the `store.rs` test module,
taken once by every test in it (29 of 29 by recount 2026-10-01; a `grep -c`
over the file reads 30 because the doc comment at `store.rs:2096` names
`#[test]` without being one). `FORKING_TESTS` is gone,
subsumed. The ceiling test fills all sixteen slots under the mutex and asserts
the seventeenth is refused. One contract line into T-0207 bounds its future
pool under sixteen.

| the reading | before | after |
| --- | --- | --- |
| parallel suite, default threads, 10 runs, nproc 20 | 8 refused with the 16-slot signature, victims across eight tests | 10 green, 0 with the signature |
| serial control | 2 green | green |
| ceiling test alone | - (new) | 3 green |
| mutex audit (test functions vs acquisitions) | - (new) | 29 vs 29, equal |
| `dev.sh check` (fmt, clippy, build, workspace tests, gate) | green on main (CI success at `a18cdda`) | green |

Task 1 ran on the unmodified tree at `f9aa0bb`
(`experiments/results/store-contention-prefix.txt`). The after column ran in
the same lane on the working tree of this change
(`experiments/results/store-contention-prove.txt`,
`experiments/326-store-contention-prove.sh`). No flip: task 1 confirmed the
production-hold inspection, so candidate 1 stands as decided.

# T-1320: Images move without a registry: save, load, import

**Source:** issue 16, client beta testing 2026-09-22 (registry-only
  ingress strands air-gapped hosts);
  `crates/podvm/src/parity.rs` (the `save`, `load` and
  `import` rows, each naming what is missing)
**Category:** image
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

`pull` is the only way into the store and nothing exports
it: a host with no registry reachability cannot receive an
image, and a podvm-built store cannot be handed to another
host. The parity rows say it plainly (`save`: nothing
exports the OCI blobs; `load`: only `pull` enters;
`import`: nothing builds a record from a rootfs tar).

## Premise

Read from the table and confirmed against the verbs: no
`save`/`load`/`import` surface exists. The store is already
content-addressed, so `save` is close to a tar of `blobs/`
plus index plus manifest.

## Approach

One direction first only if both prove heavy, else both:
an OCI-layout directory or tarball in and out, reusing the
pull-time verification on the way in and the digest names on
the way out. Out of scope: docker-archive compatibility
beyond what OCI layout covers (named if dropped, not
silently), registry protocol changes (none).

## Decision

OCI layout, the store's own shape, not a new format. The
audience is CI executors and air-gapped hosts; the unit
closes most of that with one direction each way.

## Prove

`podvm save` an image to a tarball on host A, `podvm
load` it on host B with no registry reachability, `run`
the payload there; `import` builds a runnable record from a
rootfs tar with the digest recorded. Close issue 16
(save/load/import thirds) with a comment showing the
air-gapped round trip and the layout reuse as the guard
that stops recurrence.

## Done

**Done 2026-09-23.** OCI layout, the store's own shape, as decided: one
interchange tarball (`oci-layout`, `index.json`,
`blobs/sha256/<hex>`), both directions, no new format and no new crate
(`tar` was already in the graph through `podvm-extract`; the lock gains
one edge). New module `podvm-image/src/layout.rs` beside the store it
reuses: `save` streams the record's blobs (verified on the way out
through `read_blob`) into the tarball on any writer; `load` streams each
entry to a staging file while hashing, commits only the blobs whose
computed digest a descriptor names, and registers the record under the
tarball's ref-name annotation; `import` refuses compressed files by
name, commits the plain tar as the only layer, and synthesizes the
config and manifest around its digest (unnamed imports become
`docker.io/library/imported:latest` through `Reference::parse`'s own
central default). Three refusals are structural: a tarball entry outside
the allowlist, more than one manifest, and blobs no descriptor names.
The CLI adds the three verbs with `-o`/`--output`, `-i`/`--input` and
usage lines, and the parity rows move to `Native`. `save` to stdout
keeps stdout binary-clean (T-0110); a failed save removes its partial
tarball rather than leaving a trap for the next load.

The tests failed first (three compile errors in the new code: a
`{:x}` format against `sha2` 0.11's array type, fixed by reusing the
crate's `hex_of`; the tests calling `save` with a path where it takes a
writer; a moved manifest buffer), then all five pass by exact name in
the lane (`rust:1.98.1-bookworm` through host podman 6.1.2): the
save-into-fresh-store round trip, the tampered-tarball refusal, both
import tests, and the CLI parse test. `cargo test --workspace` exits 0
beside them (cli 110, image 121, extract 47 and 47, supervise 10,
complete 50, probe 97) and clippy `-D warnings` is clean. Two
adjacent fixes landed with the change and were re-proven in the same
run: the `annotations` field `load` reads broke two `Descriptor`
literals in `podvm-extract`'s tests.

Driven on the shipped binary in the same lane (host A pulls
`public.ecr.aws/docker/library/alpine:3.20`; host B is a fresh store
that never pulls and touches no registry):

```
$ podvm save -o /tmp/alpine.tar IMAGE
podvm save: saved ... as 3 blobs (3.5 MiB bytes), digest sha256:c64c...
$ podvm load -i /tmp/alpine.tar        # fresh store
Loaded image: public.ecr.aws/docker/library/alpine:3.20
$ podvm run --rm IMAGE echo air-gap-ran
air-gap-ran
$ tar -cf /tmp/rootfs.tar -C $ROOTFS . && podvm import /tmp/rootfs.tar reborn:v1
Loaded image: docker.io/library/reborn:v1
$ podvm run --rm reborn:v1 echo reborn-ran
reborn-ran
```

An unnamed import records `docker.io/library/imported:latest`. (One job
along the way also re-confirmed T-1322's premise live: a `run --rm`
deleted the rootfs the retar needed, so the air-gap run keeps its
container until after the retar.) The guard that stops recurrence is the
layout reuse with per-blob verification: bytes enter the store only
under a hash that matches, from a registry or a tarball alike.

# T-1321: A store-health verb and a pull-provenance record

**Source:** issue 15, client beta testing 2026-09-22 (no `verify`, no
  provenance); `crates/podvm-image/src/store/blobs.rs:48`
  (`read_blob` re-verifies on read; nothing sweeps);
  `experiments/210-store-concurrency.sh` (`verify()` shell
  loop, the starting shape)
**Category:** image
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

Digests are enforced per read but nothing answers "is the
store healthy, and how did the bytes get there": no sweep
command hashes every blob against the index (corruption,
partial writes and bit-rot have no one-command check), and
pulls record no registry, tag, manifest digest, time or
podvm version beyond what the index implies.

## Premise

Audited against the tree: `images`, `inspect` and `system
info` report no health or provenance; the `verify()` loop
in 210 is shell, not product. Filenames being digests is a
property worth keeping, not a substitute for a verdict.

## Approach

`podvm verify [image|all]`: hash every blob (or one
image's), compare against index digests, one line per
mismatch plus a summary, non-zero exit on any mismatch.
Provenance as sidecar JSON beside the index (one line per
manifest pulled: registry, repository, tag, manifest
digest, pulled-at, podvm version), never inside image
metadata. Out of scope: repair (verify reports; it does not
refetch), trust policy (no new authority is introduced).

## Decision

Product verb plus sidecar, reusing 210's loop shape and the
existing per-read hash. No daemon, no background sweeping.

## Prove

`podvm verify` on a store with one flipped blob byte
reports exactly that blob and exits non-zero; a clean store
exits 0; a pulled image carries one provenance line with all
six fields. Close issue 15 with a comment showing both runs
and the sweep-plus-sidecar as the guard that stops
recurrence.

## Done

**Done 2026-09-23.** Product verb plus sidecar, as decided: no daemon, no
background sweeping, no repair, no new authority. New module
`podvm-image/src/health.rs` beside the store it extends (`impl Store`):
`verify_blobs` streams every named blob through SHA-256 and reports one
`{want, got}` mismatch per failure, silent where all hold; `note_pull`
appends one JSON line per pulled manifest to `provenance.jsonl` under
the store-wide lock; `read_provenance` reads them back, refusing a
corrupt line with its number rather than skipping it. `pull` notes
registry, repository, tag, manifest digest, pulled-at and the workspace
version at pull time; the version is `CARGO_PKG_VERSION` because no
build script carries the commit into this crate, and the sidecar says
exactly that. The CLI adds `podvm verify [image|all]`: bare or `all`
sweeps every record, one image prints its six provenance fields then its
blobs, one line per mismatch plus a summary, exit 125 on any mismatch.
The parity table gains the verb and help rows as `Native`.

Both store tests were watched fail first (the module hidden in-lane:
unresolved `crate::health`), then pass by exact name in the lane
(`rust:1.98.1-bookworm` through host podman 6.1.2), with the CLI parse
test, `cargo test --workspace` exiting 0 (cli 111, image 123, extract
47 and 47, supervise 10, complete 50, probe 97) and clippy `-D warnings`
clean.

Driven on the shipped binary in the same lane, against a pulled
`public.ecr.aws/docker/library/alpine:3.20`:

```
$ podvm verify; echo $?
OK public.ecr.aws/docker/library/alpine:3.20 (4 blobs)
verify: 4 blobs checked, 0 mismatched
0
$ # one layer byte flipped behind the store's back
$ podvm verify; echo $?
MISMATCH ... sha256:25f1d6b1...: computed sha256:40459f6e...
verify: 4 blobs checked, 1 mismatched
125
$ podvm verify IMAGE
registry: public.ecr.aws
repository: public.ecr.aws/docker/library/alpine
tag: 3.20
manifest: sha256:c64c687c...
pulled-at: 2026-09-23T04:28:09Z
podvm-version: 0.1.0
MISMATCH ... (as above)
```

Deleting the corrupt blob and re-pulling heals the store, and `verify`
exits 0 again: verify reports, the operator repairs. The guard that
stops recurrence is the sweep plus the sidecar: corruption gets a
one-command check, and every future pull carries its own provenance.

# T-1322: A container record gates every removal of the image it references

**Source:** issues 19 and 20, client beta testing 2026-09-22 (`run
  --rm` deletes the shared rootfs; `rmi`/`prune` orphan
  created containers); `crates/podvm/src/run.rs`
  (`--rm` drops the hold, then removes unconditionally);
  `crates/podvm/src/images.rs` (`rmi` consults running
  holds only)
**Category:** image
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

Two removals ignore container records. `run --rm` drops the
T-0204 hold deliberately and deletes the manifest-keyed rootfs
unconditionally, even when the run never started, breaking
every other container of that image. `rmi` and `image prune
-a` refuse only images a running container holds; a created
container's reference is invisible (`create` takes no hold),
so the image record and blobs go while the container record
stays `Created` forever with an orphaned, unreachable rootfs
nothing ever reclaims. Docker's rule in both cases keys on
any container, running or stopped.

## Premise

Measured by the reporter on the beta.3 asset: `--rm` after
a chroot-EPERM failure deletes the rootfs `keeper` needs;
`rmi` after `create` leaves `start` answering "no such
image". The code paths above confirm the mechanism: no
"does any record reference this digest" query exists.

## Approach

One query, three callers: does any container record
reference this manifest digest. `--rm` removes the rootfs
only where no record references it (a run's own ephemeral
record never counts); `rmi`/`prune` refuse (or require
`--force`) where one does, naming it, docker's rule. Out of
scope: changing what a hold is, garbage-collecting
pre-existing orphans (reported, not reclaimed).

## Decision

Reference query, not broader holds. `create` stays
hold-free; the query sees records, not locks.

## Prove

The issue-19 repro ends with `podvm run --rm` leaving
the rootfs present and `keeper` startable; the issue-20
repro ends with `rmi` naming `k2` and refusing, and `prune
-a` likewise; a truly unreferenced image still removes
cleanly. Close issues 19
and 20 with comments showing the runs and the reference
query as the guard that stops recurrence.

## Done

**Done 2026-09-23.** Reference query, as decided: `create` stays
hold-free and the query sees records, not locks. One new function,
`podvm_supervise::referencing` (reconciled records filtered by
manifest digest), three callers. `run --rm` keeps the rootfs where any
record references it, naming the containers, and removes where none
does (an ephemeral run writes no record, so it never counts itself; a
query error also keeps, with the error named, and the payload's code
still returned). `rmi` checks every record the name resolves to and
refuses naming all referrers, with `store.remove` staying the last word
on running holds. `prune` partitions the store's own candidate set (new
`prune_candidates`, the same filter `prune` uses, so the two cannot
disagree) and deletes only the unreferenced remainder through the newly
public `delete` with `Held::Skip`, whose I4 hold check under the index
lock is unchanged; hold-skips and record-skips print side by side,
each naming what held. `-f` still overrides nothing: deleting under a
record orphans it either way, so the Stub stays a Stub. Usage lines and
parity notes for `rmi`, `prune` and `run --rm` say the new rule.

The query test was watched fail first (function hidden in-lane), then
passes by exact name in the lane (`rust:1.98.1-bookworm` through host
podman 6.1.2), with `cargo test --workspace` exiting 0 (cli 111, image
123, extract 47 and 47, supervise 11, complete 50, probe 97) and clippy
`-D warnings` clean (after one `single_match` fixup, re-proven).

Driven on the shipped binary in the same lane:

```
$ podvm create --name keeper IMAGE true
$ podvm run --rm IMAGE false; echo rc=$?
podvm run: --rm keeps the rootfs: it is referenced by container keeper
rc=1
$ test -d $ROOTFS && podvm start keeper && echo KEEPER-STARTABLE
KEEPER-STARTABLE
$ podvm create --name k2 IMAGE true
$ podvm rmi IMAGE; echo rc=$?
podvm rmi: ... is referenced by container k2, keeper and was not removed
rc=125
$ podvm image prune -a
skipped: ... is referenced by container k2, keeper
Total reclaimed space: 0 B
$ podvm inspect IMAGE && echo IMAGE-STILL-HERE
IMAGE-STILL-HERE
$ podvm rm keeper; podvm rm k2; podvm rmi IMAGE; echo rc=$?
Untagged: ...
Deleted: sha256:... (blobs)
rc=0
```

The guard that stops recurrence is the reference query on all three
removal paths: no record may reference a digest that is deleted, and
the check names the containers that say so.

----

# T-1342: A pull refuses past the ceiling instead of dying past it

**Source:** Issue 65 (streaming and chunked acquisition): the
  `windows fetch` half shipped with the T-1112 landing
  (`fetch.rs` ceilings, `371` green); the image pull path
  never took its three bounds
**Category:** image
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

A blob that declares under the free space but over
`RLIMIT_FSIZE` pulls until SIGXFSZ kills the process
mid-transfer, and a lying origin that streams past its
declared size writes until the disk fills: the digest
check at the end names the lie after the bytes landed.
`space::require` pre-flights the declared total against
free space only.

## Premise

Read 2026-09-27, not measured: `Client::drain` in
`crates/podvm-image/src/registry.rs` reads to EOF with
no running cap; `pull` in
`crates/podvm-image/src/pull.rs` never reads the fsize
ceiling (`podvm_probe::sys::prlimit` precedent in
`crates/podvm/src/windows/plan.rs:88`).

## Approach

Cap `drain` at the declared size with reads clamped so
the staged file never passes the cap, refusing the
lying origin mid-stream; pre-flight each missing blob
against `min(fsize, free)` up front, refusing with the
object bytes, the ceiling and the room; unit-pin both
(an infinite reader for the cap, pure cases for the
pre-flight); drive it live as `372-pull-ceiling.sh`
(a sub-blob `ulimit -f` refuses a real pull naming the
three numbers with no partial left, an adequate ceiling
pulls clean).

## Decision

The refusal reuses `NoSpace` (exit 125, three numbers)
and the mid-stream stop reuses the `Http` size shape
`Verifier::finish` already reports; no new error
variant, no new dependency.
Out of scope: resuming an interrupted pull with `Range`, partial
OCI blobs, unifying the two clients into one.

## Prove

`372` exits 0 on the lane; `cargo test -p
podvm-image` green; the full gate green.

## Done

**Done 2026-09-27.** `372` exits 0 on the lane: a 10 MiB soft
ceiling refuses the debian blob (28232655 bytes) up front at
125 naming the object, the ceiling and the room, with no
partial left; the same bytes pull clean with no ceiling
(`experiments/results/pull-ceiling-372.txt`). `cargo test -p
podvm-image` is 136 passed 0 failed on the lane, including
the infinite-body refusal, the exact-body pass and the
pre-flight cases. The full lane check is 10 passed 0 failed.
The gate caught three defects in the work itself: stale
counts, one fmt hunk, and clippy `never_loop` (the
pre-flight is now `find`) plus `unnecessary_map_or` (now
`is_some_and` / `is_none_or`, the tree idiom).

# T-1418: A noexec store refuses before the pull

**Source:** issue 71; `crates/podvm-image/src/store.rs:218`;
  `pod_hostprobe::space`;
  `crates/podvm/src/lifecycle/entry.rs:140`;
  [T-0203](image.md)
**Category:** image
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

A default store on a noexec filesystem pulls and extracts
fully, then dies at `execve` with raw `EACCES` and rc 126.
Nothing names the fix before the wasted work.

## Premise

Store selection checks writability and space
(`store.rs:218`, `space.rs:155`) and names `$PODVM_STORE`
as the remedy (`store.rs:243`). The pre-fetch entry gate
admits on chroot, memfd, or embedded objects
(`lifecycle.rs:1700`), never on store exec. `is_executable`
exists (`memfd.rs:49`) but no caller applies it to the
store directory.

## Approach

Probe exec on the store before the fetch: write a tiny
file, `chmod +x`, execute, refuse before pulling with the
path and the remedy named. Add a `doctor store_exec` row
that exits non-zero on `no`.

## Decision

The refusal happens before any byte is fetched. A failed
probe never reads as a broken image.

## Prove

`cargo test -p podvm-image` exits 0. A tracked drive on a
noexec fixture refuses the first run before pulling with
the one-line fix, and `doctor` reports `store_exec=no`.

## Correction

**Open 2026-09-30 (history).** Filed from issue 71. Read the current source
before implementation.

## Done

**Done 2026-09-30.** The store is probed for exec before the fetch
(`probe_store_exec`: write a tiny file, `chmod +x`, attempt the exec,
so mount-level noexec is caught, not just missing bits); a failing
store refuses before any byte is fetched, naming the path and the
`$PODVM_STORE` remedy, and `doctor store_exec` reports `no` with a
non-zero exit. `cargo test -p podvm-image` exits 0 with the probe
tests. `sh experiments/373-store-gates.sh` exits 0 with verdict
`STORE GATES HOLD` ([the drive](../experiments/results/store-gates.txt)):
clause 3 refuses the first run on a noexec tmpfs before pulling and
the doctor row reports `no`.

# T-1419: Pull-missing verifies the blobs it trusts

**Source:** issue 83; `crates/podvm/src/run/prepare.rs:339`;
  `crates/podvm-image/src/health.rs:91`; [T-1321](image.md);
  [T-0805](cli.md)
**Category:** image
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

With `--pull missing` a record whose blobs are gone counts
as present. `run` dies on an internal blob path with bare
`os error 2` while `images` still advertises the image.
`--pull always` recovers, so only the presence decision is
wrong.

## Premise

The trust arm returns the record unchecked (`run.rs:1313`).
`verify_blobs` reports missing blobs as absent
(`health.rs:91`) but only the `verify` verb calls it
(`images.rs:1537`). The raw path and errno violate the
T-0805 diagnostics rule.

## Approach

`acquire` verifies `record.blobs` presence, or catches
`ENOENT`, and refuses by image name with the remedy.
`images` marks blob-less records. Keep `--pull always` as
the recovery path.

## Decision

Presence means blobs on disk, not a row in the store. A
missing blob is a named refusal, never a raw path.

## Prove

`cargo test -p podvm-image` exits 0. A tracked drive
deletes a layer blob, shows `run` refusing with the image
and store named, `images` and `verify` flagging it, and
`--pull always` re-fetching clean.

## Correction

**Open 2026-09-30 (history).** Filed from issue 83. Extends [T-1321](image.md).

## Done

**Done 2026-09-30.** Presence means blobs on disk, not a row in the
store: `acquire` verifies every blob the record names
(`verify_record_blobs`) and refuses by image name with the remedy
instead of dying on an internal path, and `images` marks blob-less
records; `--pull always` stays the recovery path.
`cargo test -p podvm-image` exits 0.
`sh experiments/373-store-gates.sh` exits 0 with verdict
`STORE GATES HOLD` ([the drive](../experiments/results/store-gates.txt)):
clause 4 deletes a layer blob and shows the `run` refusal naming the
recovery, the `images` mark, the `verify` failure, and the clean
re-fetch. This extends T-1321.

# T-1420: Transport errors name the host once

**Source:** issue 85; `src/registry/wire.rs` of `pod-oci` (PodUtils/podcrates);
  `crates/podvm-image/src/error.rs:104`; [T-0805](cli.md)
**Category:** image
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

A DNS failure renders `GET url: transport: url: Dns
Failed`: the URL twice, non-standard capitalisation, an
unparseable shape.

## Premise

The detail embeds the transport error that already contains
the URL (`registry.rs:808`, same shape at `registry.rs:549`),
and the `Http` renderer prefixes `GET url` (`error.rs:104`).
The `Dns Failed` capitalisation arrives inside ureq's text.

## Approach

Print host and cause once at default level. Keep the full
chain behind `-v` once T-1416 lands; until then keep it on
the same line after the cause.

## Decision

One host, one cause, plain words at default level. Detail
is opt-in, never dropped.

## Prove

`cargo test -p podvm-image` exits 0. A tracked drive
against a bad registry prints one host with a plain cause.

## Correction

**Open 2026-09-30 (history).** Filed from issue 85. Refines [T-0805](cli.md).

## Done

**Done 2026-09-30.** Transport failures render host and cause once
at default level (`GET /v2/...: host: dns failed: ...`): the detail
no longer embeds the URL the renderer already prefixes, and ureq's
capitalisation is lowered; the full chain stays on the same line
after the cause until `-v` exists. `cargo test -p podvm-image`
exits 0 with the transport-render tests (every kind pinned
lowercase, the host named once, the exhausted-retry arm).
`sh experiments/373-store-gates.sh` exits 0 with verdict
`STORE GATES HOLD` ([the drive](../experiments/results/store-gates.txt)):
clause 5 pulls a bad registry and shows one host with a plain cause,
no doubled URL, no ureq capitalisation. This refines T-0805.

# T-1602: The registry fixture fields are read by their consumer tests

**Source:** CI run 36894578988, job 110478235990, 2026-10-01;
  `crates/podvm-image/tests/common/registry.rs` `:30`;
  `refactor/INDEX.md` Batch 4 and `refactor/recon-c.md`
  rows 117, 118, 121, and 126
**Category:** image
**Milestone:** none
**Priority:** P0
**Effort:** M
**Status:** done

## Problem

`cargo clippy --workspace --all-targets -- -D warnings`
exits 101 on
`error: fields `manifest`, `config`, `config_digest`, and
`layer` are never read`. The four fields are the fixture's
published surface and its own header calls them the contract
(`registry.rs:24`, "one manifest GET, one config and one
layer blob GET"). The lint fires on the test target
`parallel_layers`.

## Premise

CORRECTED 2026-10-02. This entry first claimed the consumers
did not exist yet. They do. Measured on the tree:
`crates/podvm-image/tests/acquisition.rs` and
`store_digest.rs` both exist and both read all four fields,
`store_digest.rs` alone at six sites. The real cause is
narrower and was missed by the original reading: the lint
fires on the `parallel_layers` target alone, because
`parallel_layers.rs:28` declares `mod common`, so the whole
fixture module compiles into that target, and that file
reads only `manifest_digest` and `layer_digest` of the four.
The other fields are dead *there* while being read by three
sibling targets.

## Approach

Make the fields needed in the target that reports them dead,
per `TODO/RULES.md` section 11: dead code is a fault of the
reader until proven otherwise. Read what
`parallel_layers` is asserting and let it assert on the
manifest, config, and layer bytes the fixture already
serves, rather than only their digests. Do not add
`#[expect(dead_code)]`: it silences the signal and then
errors once the fields are read. Do not remove the fields:
three targets read them.

## Decision

The dead-code rule settles the general case and this entry is
the instance, but the instance is one test file, not a pair
of unwritten consumers. Do not port anything; it is already
written.

## Prove

`cargo clippy -p podvm-image --all-targets -- -D warnings`
exits 0 with no dead-code error; `cargo test -p podvm-image
--test parallel_layers` passes; that test asserts on
`manifest`, `config`, `config_digest`, and `layer` and not
only on digests; deleting one of those assertions reddens
clippy (the plant this task owes);
`./target/x86_64-pc-windows-msvc/debug/podvm-gate.exe` exits 0.

## Done

**Done 2026-10-02.** `cargo clippy --workspace --all-targets -- -D
warnings` exits 0 on the current tree under `rustc 1.99.0`
([the lane drive](../experiments/results/ci-lint-1.99.txt)), and
`cargo test --workspace` exits 0 there with 38 passing suites, among
them `concurrent_pulls_against_one_fixture_all_resolve_to_the_seeded_digest`,
`the_pooled_transcript_lists_layers_in_manifest_order_and_repull_reuses`,
and the new `a_row_holds_the_bytes_its_resolved_digest_names`.
`./target/x86_64-pc-windows-msvc/debug/podvm-gate.exe` exits 0. No
field was removed and no `#[allow]` or `#[expect]` was added.

The approach was right and the premise was too narrow. The lint did not
fire on one target: **every** `mod common;` target compiled the whole
fixture module and each read a different subset, so clippy reported
dead fields on four of the five and exited 101 on each. One consumer set
cannot satisfy five compilation units, because making every target read
all six fields would break the ones that legitimately read none. Each
target now carries the assertion it actually wants: `parallel_layers`
compares the stored bytes with the published bytes per concurrent pull
and on the ordered cold pull; `store_digest` compares stored config and
layer bytes and reads the manifest against the blob on disk;
`acquisition` turns digest strings into length plus byte-for-byte
comparisons; `across_distributions` gains the new row test above. Each
comparison is length plus bytes and deliberately never a re-hash,
because the digest crate is the same one production verification uses
and a re-hash would share the producer's defect.

The plant this task owes was driven by hand, because the harness that
owns plants writes defects into tracked files and other work was running
concurrently: deleting one new assertion turns clippy red with
`unused variable` on the now-unread field binding, and restoring it
turns clippy green again. The transcript is under the untracked scratch
tree, not in `experiments/results/`, because the session kept a KVM
proof and a lane job running at the time and staging a transcript is
cheap while racing those is not. The plant this repository ships, its
plant case for this file, does not exist and adding one is not part of
this entry's clause.

# T-1625: Record that `70-whiteout-contract.sh` check B needs a fixture, and where it goes

**Source:** `refactor/recon-c.md:172`;
  `refactor/06-entries/PLAN.md:121`
**Category:** image
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

Check B of this contract is a measurement over a real
`alpine` layer, and no Rust test reads one. The script is
not deletable and nothing says so, so the next session
reads the tree as half-converted.

## Premise

Four predicates are already in Rust, and the crate asserts
the OPPOSITE outcome on a crafted layer. A conversion that
trusted the crate's own test would record the contract
backwards.

## Approach

Record the gap, name the fixture check B needs, and say
why the existing crate assertion is not a substitute.
Read the current assertion before writing the record.

## Decision

Record, not convert. The fixture does not exist, and a
test written against it now would be written blind.

## Prove

`grep -n "whiteout" TODO/image.md` names the fixture the
check needs and the assertion that contradicts it.

## Done

**Done.** The entry records check B of
`experiments/70-whiteout-contract.sh` as a measurement over one real
pinned `alpine` layer, pulled with `docker pull` and unpacked from
`docker save` at `:61-67`, with the saved reading naming `etc/shadow` as
uid 0 and gid 42. It records that no Rust test reads such a layer:
two tests of `src/drive/records.rs` of `pod-extract` (PodUtils/podcrates) build their tar
in memory. The `Premise` that the crate asserts the opposite outcome is
refuted by the current source, and the record stands on that correction:
both tests agree with the contract, and what is missing is the real
image, not a contradicting assertion. The fixture it names is one real
pinned `alpine` layer read into the extractor, and it is not written here.
The proof is the entry's own `Prove` clause: `grep -n "whiteout"
TODO/image.md`, which now names the fixture and the reading on 6 lines.
The clause it states, "and the assertion that contradicts it", is not
met: no assertion in the crate contradicts check B, and the record says
so.

**The gap check B carries, and the fixture it needs.** Check B of
`experiments/70-whiteout-contract.sh` is a measurement over a real
pinned `alpine` layer. It pins
`alpine@sha256:d9e853e87e55526f6b2917df91a2115c36dd7c696a35be12163d44e6e2a4b6bc`
in `ALPINE` at `:35`, pulls it with `docker pull` and unpacks `docker
save` output at `:61-67`, reads one layer path per line out of
`manifest.json` at `:69-76`, and asserts the last matching line for
`etc/shadow` carries ` 0/42 ` (`:93-103`). The saved reading is
[`../experiments/results/whiteout-contract.txt`](../experiments/results/whiteout-contract.txt):
`-rw-r----- 0/42 260 2026-04-15 16:09 etc/shadow`, and `ok B: etc/shadow
is uid 0 gid 42, the section 9.1 wall`.

No Rust test reads a real pinned layer. The tests that cover the wall
build their tar in memory: `src/drive/records.rs` of `pod-extract` (PodUtils/podcrates)
`the_shadow_file_extracts_and_its_dropped_gid_is_recorded` calls
`layer(&[E::Dir("etc/", 0o755), E::Owned("etc/shadow", b"root:!::\n", 0,
42)])`, and `run` at `:131` writes that crafted layer into the store
under `sha256:layer0` (`:141`). `drive.rs:480`
`the_sidecar_does_not_claim_an_ownership_the_kernel_did_not_apply`
builds its layer the same way.

⚠ **The premise that the crate asserts the OPPOSITE outcome is not
supported by the current source.** `drive.rs:452` asserts the sidecar
row carries `"gid":42`, `"uid":0`, a `reason` field, and the text `gid
42 unmapped`, and `:480` asserts the on-disk gid is NOT 42 and equals
the extracting id. Both agree with the outcome check B measures. The
contract is not recorded backwards; what is missing is the REAL IMAGE
in the input, not a contradicting assertion. ⛔ A later session must not
convert this on the belief that the crate disagrees with the contract.

The fixture check B needs is one real pinned `alpine` layer read into
the extractor. It is not the shell script's digest list and not the
in-memory `layer` builder. `experiments/180-registry-fixture.sh` proves
the loopback OCI endpoint shape T-0206 built and serves manifest,
config, and blob GET over plain HTTP on loopback; a Rust fixture
reading a pinned `alpine` is its crate-side equivalent. ⛔ It is not
written here: a test written against a fixture that does not exist
would be written blind, which is what this entry's `Decision` says. The
script is not deletable until that fixture lands, because check B is
the only proof in this tree that a real layer carries the wall.

# T-1634: Record that `serve_once` is test-private and no fixture existed before T-1602

**Source:** `refactor/recon-c.md:181`;
  `refactor/06-entries/PLAN.md:154`; T-1602
**Category:** image
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

Registry-backed tests were written against a fixture that
did not exist and could not be reached. The record of why
is worth more than the fixture, because the next session
will otherwise read the test as having always had one.

## Premise

The serving function is a private function inside a test
module: one request, plain HTTP, unreachable from any
binary. An existing entry's proof names a shell fixture for
the same work.

## Approach

Record the state before the fixture and name the entry that
builds it, so the test's history and its owner are both
readable.

## Decision

Record it on the image category entry that owns the
fixture work, not on the registry entry, so one fixture has
one owner.

## Prove

`grep -n "serve_once" TODO/image.md` names the test-private
scope and the entry that made the fixture reachable.

## Done

**Done.** The entry records `serve_once` at
`src/registry/tests.rs` of `pod-oci` (PodUtils/podcrates) as a `fn` inside `mod tests`,
answering one request on a loopback listener and unreachable from any
binary, with its two callers at `:989` and `:1014`. The `Premise` that
T-1602 made the fixture reachable is refuted by the source history, and
the record stands on that correction: `crates/podvm-image/tests/common/registry.rs`
landed in commit `996cb98` on 2026-10-01 with its four consumers, and
T-1602 owns only the fixture fields clippy reported dead. The proof is
`grep -n "serve_once" TODO/image.md`, which names the test-private scope
and the fixture that superseded it on 5 lines.

**The state before the fixture, and where the fixture landed.**
`src/registry/tests.rs` of `pod-oci` (PodUtils/podcrates) `serve_once` is a `fn` inside
`mod tests` at `:949`, so it is `#[cfg(test)]` code: it answers one
request on a loopback `TcpListener` bound to `127.0.0.1:0`, writes one
`HTTP/1.0 200 OK` head with `Content-Length` and `Connection: close`,
sends `body`, and the thread ends at the first `accept` (`:957-971`).
Two callers exist, `registry.rs:989` and `:1014`. ⛔ Nothing outside
`mod tests` can name it and no binary can reach it, so the registry
those two tests exercise is a single reply and not a registry.

⛔ **The entry that made the fixture reachable is not T-1602 and not
the plan's row for the fixture at `refactor/recon-c.md:244`.**
`crates/podvm-image/tests/common/registry.rs` landed in
commit `996cb98`, "Land shell-retirement port, dev-lane runner, and
cleanup", 2026-10-01, which added the fixture and its four consumers in
one change: `tests/acquisition.rs`, `tests/across_distributions.rs`,
`tests/parallel_layers.rs`, and `tests/store_digest.rs`. That fixture
is the reachable one: it serves one manifest GET with
`Docker-Content-Digest` and `ETag`, one config and one layer blob GET,
and blob HEAD, over plain HTTP on loopback, and answers anything else
with 404 (`common/registry.rs:1-14`).

⚠ **The plan id for that row is not an id in this repository.** The
plan's row names the fixture, but this repository has no entry for it.
T-1602 came later and did not build the fixture: it made the fixture's
`manifest`, `config`, `config_digest`, and `layer` fields read by their
consumers, because clippy reported them dead on every `mod common;`
target. One owner, one fact: the fixture's existence is the commit's,
and T-1602 owns the fields.

# T-1620: The lock-race clause decision belongs to the store work it cites

**Source:** `refactor/recon-c.md:158`, the plan's row, read off disk
  2026-10-02; `refactor/DEFERRALS.md:54-55`
**Category:** image
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

One clause of a store measurement has no settled fate, and
the entry it depends on is the work that settles it. The
clause has a name in an untracked plan and no owner in the
record.

## Premise

The clause waits on store work that cites it, so the two
cannot be separated without one of them deciding for the
other. The lock-race entry is tracked and the clause is
named in it.

## Approach

This entry names the clause and its owner. The decision is
taken by the store entry, which is the work the clause
concerns. Record the outcome there and point here at it.

## Decision

Named here, owned there, for the same reason as the
three-way row above.

## Prove

`grep -n "153-store-lock-race" TODO/image.md` names this
entry as the owner of the clause question and the store
entry that settles it.

## Done

**Done 2026-10-02.** The entry names clause 7 of
`experiments/153-store-lock-race.sh` as the same suite with every lock on
a second filesystem, and records that the clause has already ruled its
own idea out: it prints `SKIP` and returns when the two paths do not
differ in filesystem type. It records that its fate is already settled by
[T-0215](image.md), which is `done` and whose `Prove` excludes clause 7.
The record therefore carries no new decision. What it carries is the
condition that would reopen the question: a host where the race is chased
again and the two paths differ. The proof is `grep -n
"153-store-lock-race" TODO/image.md`, which names this entry and the
store entry on 9 lines.

**The clause, named, and the store work that settles it.** Clause 7 of
`experiments/153-store-lock-race.sh` is the same suite with every lock
on a second filesystem and nothing else changed. It moves `TMPDIR` from
`${TMPDIR:-/tmp}` to `${PODVM_RACE_ALT_TMP:-/dev/shm}/podvm-race-$$`
and reads both paths with `stat -f -c %T`
(`experiments/153-store-lock-race.sh:262-295`). It resolves because
`scratch` in the store's tests goes through `std::env::temp_dir()`,
which `TMPDIR` moves (`:37-41`).

⛔ **It has already ruled its idea out, and it says so in the file.**
The clause refuses to report a comparison it did not make: where the
two paths are the same filesystem type, or the alternate path is not a
writable directory, it prints `SKIP` and returns (`:263-290`). Under
[T-0215](image.md) it moved every lock from this container's `overlayfs`
`/tmp` to a `tmpfs` and changed nothing else. The failure arrived at 6
and 10 of 20, then at 9 and 7 of 20 (`TODO/image.md:1821-1826`). The
script keeps it because a filesystem is worth re-varying on any host
where this race is chased again (`:42-43`).

**Why the decision cannot be taken here.** The clause is a negative
result already carried in the entry it concerns, and
[T-0215](image.md) is `done`. Its `Decision` names the fix, `Lock::drop`
releasing explicitly with `flock(LOCK_UN)` before it closes, with
`Lock::hand_to_payload` exempt because the payload holds a duplicate of
that same description, and its `Prove` runs the script with
`PODVM_RACE_CLAUSES="0 1 6 12 13 14"`, which excludes clause 7.
⛔ **So this entry has no fate left to decide**, and nothing here
settles the store work it cites. What it records is the condition that
would reopen the question: a host where the race is chased again, where
clause 7 does not skip because the two paths differ in filesystem
type.

# T-1709: Each container gets its own rootfs: a write in one container is not read by another

**Source:** issue 234; the podrunner design review (the owner's design
  review of PodUtils/podcrates#47), its correction C30, SPEC
  section 10.1, WP-V5 and conformance test 2, its measurement M2
  (`06-shared-rootfs.log`); T-1322 (the reference query);
  T-1421 (a foreground record); T-0204; T-0211;
  `crates/podvm/src/run/prepare.rs:159`;
  `crates/podvm/src/run/prepare.rs:402`
**Category:** image
**Milestone:** none
**Priority:** P1
**Effort:** L
**Status:** done

## Problem

All containers of one image run in one mutable tree,
`<store>/rootfs/<manifest digest>/`. A concurrent container
and later runs read a file that one container writes.
Completion rewrites `/etc/hosts` in that tree on each run, so
two concurrent runs with different `--add-host` values for one
name read one value. `--rm` deletes the tree only where no
record references it, and each foreground run leaves a record,
so a run with `--rm` is not a fresh start. docker gives each
container its own writable layer. `docs/limits.md` does not
say this.

## Premise

`crates/podvm/src/run/prepare.rs:159` takes the rootfs path
from the manifest digest, and completion runs there
(`crates/podvm/src/run/prepare.rs:402`). The `--rm` row
(`crates/podvm/src/parity.rs:209`) and T-1322 keep a
referenced tree. M2: a concurrent reader saw the write of
another container in three scenarios; a later run read it in
four sequential combinations while records existed (14 to 24
records); two concurrent `--add-host svc:` runs read one
value. M2 also saw a tree stay after `rmi` and a new pull
(whether that is the intended behaviour is Unverified). The
host has no mount and no `/dev/fuse`, so an overlay is not
available (T-1653 Decision).

## Approach

Key the tree of a container by its id, under the
container's directory, filled from the extracted image: by
`FICLONE` where the store's filesystem supports it, else by a
fresh extraction from the verified blobs. Never by hard links,
which share the inode. Run completion in the container's own
tree. `exec` enters it again. `rm` and `--rm` remove it. Keep
the extracted image as a source keyed by digest, under T-1322
and T-0204. Measure the time and the disk of each form for
alpine and for an image of more than 700 MiB, and print them.
State the model in `docs/limits.md`; move the old text to
history.

## Decision

A container's filesystem is its own. podvm pays the copy and
reports its cost; it does not share mutable state between
containers. No overlay, because the host has no mount. The
image source is read-only by convention: the interposer is
not a boundary.

## Prove

`cargo test -p podvm` exits 0 with tests
`two_containers_of_one_image_have_two_trees` and
`rm_removes_the_container_tree`.
`sh experiments/430-container-rootfs.sh` exits 0 on the
chroot-denying fixture: a concurrent reader does not see the
write of the other container, a later run does not see it,
two concurrent `--add-host svc:` runs each read their own
value, and the cost of each form is printed.

## Correction

**Filed 2026-11-10.** From issue 234 and the podrunner design review
(the ruling "podrunner", 2026-11-10), correction C30 and WP-V5: "one
rootfs per container". M2 confirmed finding 2 of the review's R1.
docker's per-container filesystem does not hold and the sharing is not
documented, so the entry is P1.

## Done

**Done 2026-11-11.** `cargo test -p podvm` exits 0, with
`two_containers_of_one_image_have_two_trees` and
`rm_removes_the_container_tree` (`crates/podvm/src/run/tree_tests.rs`).
`PODVM_430_MIRROR=1 sh experiments/430-container-rootfs.sh` exits 0 on
the chroot-denying fixture, on ext4 (`experiments/results/container-rootfs.txt`)
and with the store on an XFS loop mount with reflink
(`experiments/results/container-rootfs-xfs.txt`).

| clause | reading |
| --- | --- |
| 1, a concurrent reader | B, started after A wrote `/etc/marker`, reads `absent` |
| 2, a later run | reads `absent`; A's tree, `trees/<id>/rootfs`, keeps `from-a` |
| 3, two `--add-host svc:` runs | each reads its own value, 10.0.0.1 and 10.0.0.2 |
| 4, `rm` and `--rm` | no tree stays |
| 5, the cost, ext4 | alpine 7.4 MiB by copy in 12 to 114 ms; golang 814 MiB (29059 files) by copy in 2.3 to 7.9 s |
| 5, the cost, XFS | alpine by FICLONE in 5 ms; golang by FICLONE in 770 ms |

The mechanism: `prepare` copies the extracted image into
`<store>/trees/<id>/` (`crates/podvm-extract/src/tree.rs`) after the image
lock is held and before anything writes, so the interposer object, the
completion fixups and the payload write in the copy. A guard removes the
copy when `prepare` refuses after the fill. `podvm_supervise::remove`
removes the copy with the record, so `rm`, `--rm` and each failed record
take it. The image's own tree stays as the source, under T-1322 and
T-0204. `exec` of a container enters the container's tree (its record
names it).

A deviation from the Approach, recorded as a decision: the tree is keyed
by its own id under `<store>/trees/`, not under the container's
directory. `pod_supervise::create` (podcrates) makes the container id after
`prepare`, and the environment of the run already names the rootfs path,
so a rename after the record would leave stale paths. The record names the
tree. The fallback where FICLONE fails is a kernel copy of the bytes
(`copy_file_range` through `std::io::copy`), not a fresh extraction: the
source is verified and complete, and the copy decompresses nothing.
`docs/limits.md` names what the copy does not keep.

The copy makes a detached start slower: `run -d` of the archlinux image
of `crates/podvm/tests/detached_stdio.rs` (529 MiB, 23762 files) took
1.4 s, 4.4 s and 6.6 s for three copies in a row on ext4, slower each time
as the disk wrote back. The test's bound was 5 s for a start that only
forked; it is now 30 s with a payload of 60 s, so it still asks that
`run -d` returns before the payload ends (4 of 4 pass, 2026-11-11).

CI run 390 (a user that is not root) found that the copy refused an image
file of mode 0000: archlinux's `/etc/shadow` belongs to the user that
extracted it, who still cannot open it. The cloud host runs podvm as root,
which reads it anyway. The copy now adds the owner's read bit (and the
search bit of a directory) to the source for the moment of its copy, and
restores the image's mode on the source and on the copy; the test
`a_file_and_a_directory_of_mode_0000_are_copied_with_their_modes` holds it. The tree of `rmi` after a new
pull (M2, Unverified) is not changed by this entry.

# T-1741: A plain tar layer whose end padding is past the last read is refused as a digest mismatch

**Source:** issue 281 (COORD-060); T-1721 (experiment 356 on arm64);
  pod-extract v0.30.0 `layer::open_hashed` and `extract_layers`
**Category:** image
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`podvm extract` and `podvm run` refuse a correct uncompressed layer with
"digest mismatch". pod-extract hashes only the raw bytes that the tar
reader pulls, and the tar reader stops at the end-of-archive marker. GNU
tar pads an archive to 10 240 bytes. When the padding goes past the last
read of 64 KiB, the hash does not include it. `podvm import` of a GNU
tar then fails at random, on each architecture.

## Premise

Measured 2026-11-12 with podvm at podcrates v0.30.0 on x86_64: one file
of 60 000 bytes, `tar -cf` (71 680 bytes), `podvm import` and then
`podvm extract` gives the mismatch. An strace of a layer of 5 048 320
bytes shows 5 046 272 bytes read.

## Approach

pod-extract belongs to podcrates. podcrates reads each pass to the end of
the raw blob before it compares the digest (issue 281 has the
recommended fix). podvm takes that tag and adds the reproduction as a
test.

## Decision

The fix belongs to pod-extract (issue 281). podvm does not change the
bytes of an imported tar: the digest of the layer stays the digest of the
file.

## Prove

`cargo test -p podvm --test import_padded` exits 0: the test imports and
extracts a tar of one file of 60 000 bytes with the record of 10 240 bytes

## Correction

**Corrected 2026-11-12.** The Prove named `podvm-image`; the test drives
the binary's `import` and `extract`, so it lives in the `podvm` crate.

## Done

**Done 2026-11-12.** podvm takes podcrates `v0.31.0` (`45b145a`,
PodUtils/podcrates#90): `HashedStream::finish` of pod-extract reads the
rest of the raw blob into the hash before each check. `cargo test -p podvm
--test import_padded` exits 0 (`crates/podvm/tests/import_padded.rs`: the
tar of issue 281, 71 680 bytes, imports and extracts), and the
reproduction of issue 281 by hand extracts with exit 0.

# T-1762: The source fixup probes four HTTPS hosts on each run: about 2 s of each ubuntu run, uncached

**Source:** experiment 443 (`experiments/443-qa-surface.sh`, the QA pass of 2026-11-13, [the run](../experiments/results/qa-surface.txt))
**Category:** image
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

Each `run` of ubuntu sends four sequential HEAD requests (one host from a comment line of ubuntu.sources); `--no-source-fixup` cuts a `true` run from 3.5 s to 1.4 s. A firewalled host can pay up to about 16 s per run (estimate).

## Premise

`crates/podvm-complete/src/reach.rs` probes once per host per invocation, with no cache across runs, and reads hosts from comment lines.

## Approach

Read hosts from the active lines only; cache each verdict in the store with an age bound; run the probes in parallel.

## Decision

The fix in the image layer is podvm's; a cause in a crate of podcrates goes there as a COORD issue.

## Prove

`sh experiments/443-qa-surface.sh` gives medians of the rows `perf.ubuntu:24.04` with and without `--no-source-fixup` within 300 ms of each other, and `cargo test -p podvm-complete a_verdict_is_cached_with_its_age_bound` passes

## Correction

**2026-11-13.** The first Prove named the row `run.true-py.ns`, which
fails on the 108 lines of `openssl rehash`: that is T-1763. The cost of
this entry shows in the medians of `perf.ubuntu:24.04` (3703 ms against
1427 ms with `--no-source-fixup` in the QA pass), and the Prove reads them.

## Done

**Done 2026-11-13.** `reach::cached` in `crates/podvm-complete/src/reach.rs`
keeps each verdict of the HTTPS probe in `$store/reach-cache`, one line for
each host: a yes holds a day, a no holds ten minutes. A fresh verdict
answers with no request; a new one replaces the line of its host, written
beside and renamed. `podvm` passes the file of the default store
(`REACH_CACHE` in `crates/podvm/src/complete.rs`). On the cloud host, an
ubuntu:24.04 `run --rm true` takes 3602 ms with no cache, 1397 ms and
1377 ms with it, and 1414 ms with `--no-source-fixup`. The read of the
hosts from comment lines and the order of the probes are of `pod-rootfs`;
with the cache they cost one probe for each host a day, so podvm asks
podcrates for no change. The rows of the Prove come with the rerun of
experiment 443 before the release.

# T-1763: The `openssl rehash` step prints 108 lines on each python run and costs about 0.5 s

**Source:** experiment 443 (`experiments/443-qa-surface.sh`, the QA pass of 2026-11-13, [the run](../experiments/results/qa-surface.txt))
**Category:** image
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

Each run of python or golang prints 108 lines `rehash: warning: skipping duplicate certificate` on stderr, in quiet mode.

## Premise

The CA step runs `openssl rehash` in each fresh copy and passes its stderr through; the bundle is appended twice.

## Approach

Capture the step's stderr into the banner, append the bundle once, and do the step once for each image, not for each run.

## Decision

The fix in the image layer is podvm's; a cause in a crate of podcrates goes there as a COORD issue.

## Prove

`sh experiments/443-qa-surface.sh` gives PASS for the rows `run.true-py.ns`, `imgs.python.ns`, and a test of the image layer holds the fix

## Done

**Done 2026-11-13.** Each step of the completion writes its stdout and
stderr to an unlinked file (`crates/podvm/src/complete/step_output.rs`),
not to podvm's stderr. A step that succeeds prints nothing of its own; a
step that fails prints its line and its last 10 lines, also in quiet mode.
A quiet `run --rm python:3.12-slim true` now prints 0 lines on stderr
(108 before), and the step takes 0.0 s on the cloud host. The bundle with
duplicate roots is of `pod-rootfs`; with the output captured it costs
nothing visible, so podvm asks podcrates for no change. The test
`the_tail_of_a_step_is_its_last_printable_lines` holds the tail. The rows
of the Prove come with the rerun of experiment 443 before the release.

# T-1767: Quiet runs print notes: a false chown EINVAL on extraction, the probe line of `pull -q`, the base archive of the machine tier

**Source:** experiment 443 (`experiments/443-qa-surface.sh`, the QA pass of 2026-11-13, [the run](../experiments/results/qa-surface.txt))
**Category:** image
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

As real root, `extract` prints "restore ownership with chown of etc/shadow ... EINVAL" although no chown happens; `pull -q` prints a probe line; a first run prints 6 lines; `restart` prints the name twice.

## Premise

`crates/podvm/src/diagnose.rs` writes the note from the ids, not from a call; the quiet mode does not cover these paths.

## Approach

Write the ownership note only from a failed call; keep each note under `--verbose`; print the name once.

## Decision

The fix in the image layer is podvm's; a cause in a crate of podcrates goes there as a COORD issue.

## Prove

`sh experiments/443-qa-surface.sh` gives PASS for the rows `img.extract-diag`, `img.pull.q-stdout`, `life.restart.ns`, `life.restart.ul`, and a test of the image layer holds the fix

## Done

**Done 2026-11-13.** Three causes, each fixed in podvm:

- `extract`: `pod-extract` never restores ownership, and its sidecar names
  each id that differs "unmapped". `crates/podvm/src/diagnose.rs` turned
  that into an EINVAL of chown. The note now reads the maps of the
  namespace (`in_map`): where they hold the id, `extract` says that podvm
  restores no ownership, and `run` says nothing, as docker. The EINVAL note
  stays for an id that is outside the maps. The test
  `an_id_in_the_map_is_not_called_unmapped` holds the read.
- `pull -q`: the line of a measured probe prints only without `-q`.
- `restart`: `stop_one` printed the name, and `start_one` printed it again.
  The name is now printed by `stop` and `start`, once each.

By hand on the cloud host: `extract --force alpine:3.20` prints no EINVAL,
`pull -q` prints nothing, `restart NAME` prints the name once, and a first
`run` of busybox prints the lines of the pull and no note of ownership.
The rows of the Prove come with the rerun of experiment 443 before the
release.

# T-1768: `cp -r` of a container path copies each hard link as a file

**Source:** experiment 443 (`experiments/443-qa-surface.sh`, the QA pass of 2026-11-13, [the run](../experiments/results/qa-surface.txt))
**Category:** image
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

`cp -r busybox:/bin DIR` writes 480 MiB for 1 MiB: 406 hard links become copies.

## Premise

The copy walks files and does not keep the links.

## Approach

Keep each hard link as a link (by device and inode), as `cp -a` and docker do.

## Decision

The fix in the image layer is podvm's; a cause in a crate of podcrates goes there as a COORD issue.

## Prove

`sh experiments/443-qa-surface.sh` gives PASS for the rows `img.cp-r-hardlinks`, and a test of the image layer holds the fix

## Done

**Done 2026-11-13.** `copy_tree` in `crates/podvm/src/lifecycle/copy_tree.rs`
copies a file of several names once, keyed by its device and inode, and
makes each other name a hard link to that copy; a link that fails falls
back to a copy. Its line now counts the hard links. On the cloud host,
`cp -r` of `/bin` of a busybox:musl container writes 1.5 MiB (480 MiB
before): 2 files and 404 hard links, and `ls` and `sh` share one inode
with 405 names. The test `copy_tree_keeps_hard_links` holds it. Experiment
443 runs `img.cp-r-hardlinks` again before the release.

# T-1771: node does not trust the host's CA that podvm appends, so npm fails behind an intercepting proxy

**Source:** the check of T-1754 on the chroot-denied fixture (2026-11-13):
  `npm install is-number` in node:22-slim says "self-signed certificate in
  certificate chain"
**Category:** image
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

Behind a proxy that intercepts TLS, `npm install` fails in the node image,
although podvm appends the host's CA bundle to the image's trust store
(T-0407).

## Premise

node reads its own compiled-in list of CAs, not the trust store of the
system, unless `NODE_EXTRA_CA_CERTS` names a file (or `NODE_USE_SYSTEM_CA`
on a recent node).

## Approach

Where the CA step appends a host bundle, set `NODE_EXTRA_CA_CERTS` to the
appended bundle in the environment of the payload, unless the caller set
it; say so in the banner.

## Decision

The variable follows the CA step: `--no-host-cas` sets nothing.

## Prove

`sh experiments/443-qa-surface.sh` gives PASS for the row `tools.npm.ul`
behind the proxy of the cloud host, and a test of the CA step holds the
variable

## Correction

**2026-11-13.** The premise was wrong. `tools.npm.ns` passed behind the
proxy in the QA pass, so node reached the registry through the trust that
podvm gives the image. The row `tools.npm.ul` failed on `npm error
syscall scandir ... ENOENT '/tmp/p'`: the `scandir64` of T-1754, not TLS.
No variable is needed, and the test of the CA step that the Prove names
has no subject.

## Done

**Done 2026-11-13, with no change.** With the interposer of T-1754, `run
--rm -e https_proxy=... node:22-slim sh -c 'npm install is-number && node
-e ...'` prints `true` on the namespace rung and on the chroot-denied
fixture, behind the proxy of the cloud host. Experiment 443 runs
`tools.npm.ul` again before the release.

# T-1773: A step of the completion fails on each run of the userland rung

**Source:** experiment 443 (`experiments/443-qa-surface.sh`, the rerun of 2026-11-13, [the run](../experiments/results/qa-surface.txt))
**Category:** image
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

On the chroot-denied fixture, each run of python prints "podvm: complete:
step 1 of 1: `/usr/bin/openssl rehash /etc/ssl/certs` could not be
started: ... chroot into the rootfs failed with EPERM", also with `-q`.

## Premise

A step of the completion (T-0412) enters the rootfs by chroot. Where
chroot is denied, it always fails. Before T-1763, the line of a failed step
printed only without `-q`, so the failure was quiet.

## Approach

Where chroot is denied, skip each step with a row that names why, and
print one line only without `-q`.

## Decision

A skipped step is a degradation, so `--strict` still sees it.

## Prove

`sh experiments/443-qa-surface.sh` gives PASS for the row `run.true-py.ul`, and a test of the completion holds the fix

## Done

**Done 2026-11-13.** `skipped` in `crates/podvm/src/complete/step_output.rs`
asks the probe whether chroot works before the steps run (only where there
are steps): where it does not, each step is a skipped row, degraded, that
names chroot(2), and one line prints without `-q`. On the chroot-denied
fixture, `run --rm python:3.12-slim true` exits 0 with nothing on stderr.

# T-1774: busybox `head -c` of `/dev/urandom` stops at 1 MiB on the userland rung

**Source:** experiment 443 (`experiments/443-qa-surface.sh`, the rerun of 2026-11-13, [the run](../experiments/results/qa-surface.txt))
**Category:** image
**Milestone:** none
**Priority:** P3
**Effort:** S
**Status:** done

## Problem

On the chroot-denied fixture, `run --rm alpine sh -c 'head -c 2000000
/dev/urandom | wc -c'` prints 1048576. `head -c` of /dev/zero, `dd` of
/dev/urandom, `cat /dev/urandom | head -c`, and the `head` of debian give
the full size, as does the namespace rung.

## Premise

-

## Approach

Trace the reads of busybox `head` under the interposer and the loader.

## Decision

podvm fixes it where the cause is the interposer; a cause in a crate of podcrates goes to podcrates as a COORD issue.

## Prove

`sh experiments/443-qa-surface.sh` gives PASS for the row `run.urandom.ul`, and a test of the interposer holds the fix

## Correction

**2026-11-13.** The Premise was a dash. The cause is the dev shim of the
completion (T-0401): where mknod(2) is refused, as under the user
namespace of the fixture, the completion writes a regular file of 1 MiB
in place of `/dev/urandom`, and busybox `head` reads that file. A first
close of this entry said "no change": its probe ran with no user
namespace, where the tree held the real node. That close was wrong.

## Done

**Done 2026-11-13.** The path table of the userland rung maps
`/dev/null`, `/dev/zero`, `/dev/random` and `/dev/urandom` to the host's
character devices when the node of the run's tree is not a character
device and no volume of the caller holds the path
(`device_pairs` in `crates/podvm/src/lifecycle/volume.rs`). In the
fixture of experiment 443, `head -c 2000000 /dev/urandom | wc -c` prints
2000000. The test `a_shimmed_device_maps_to_the_hosts` holds the fix.

**Correction 2026-11-13.** The gate run 43437287427 on `11c0d410` (issue
310) failed in the test `a_run_through_the_api_gives_its_record`: the
native-static rung (T-1652) serves directory volumes only, and refused
the pair `/dev/null` with errno 20. `crates/podvm-dispatch/src/enter.rs`
now leaves out a pair `/dev/X` to the same host path that is not a
directory; on that rung the tree's node serves, as before T-1774. Under
`unshare -Urm` and the deny-chroot fixture of experiment 443, the test
fails without the change and passes with it.


# T-1781: A spare tree of each image, and the removal of a `--rm` tree after podvm's exit

**Source:** the open part of T-1749 (the copy of the rootfs on each run), PodUtils/podvm#322
**Category:** image
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

Each run copies the extracted image into its own tree (T-1709), and a
`--rm` run removes it before podvm exits. For golang 1.24 (811 MiB,
29 061 files) the fill and the removal are most of a run: 66 % by the
fill alone (experiment 442), and the removal of 37 405 entries took some
7 s under `strace`. The root with no copy of the namespace rung is
podcrates@T-486, which is in work; the loader family's copy-up through
the path table is a union file system in the interposer.

## Premise

A tree that no record names is a cache: it can be filled before a run
needs it, and a tree that a run no longer needs can be removed after.
A rename in one file system is atomic and costs no copy.

## Approach

After a run takes its tree, podvm notes the image; at podvm's exit (not
during the run, where a launcher kills each process of its tree) a
detached `podvm tree-prefill STORE DIGEST` holds the image's **fill
lock** (a lock of its own, which a removal ignores), fills the
spare (`<store>/rootfs/<digest>/spare/`), and renames it into place. The
next run takes the spare with one rename. A removed tree goes aside to
`<store>/trees/.trash-<id>` with one rename, and the same helper removes
it. `PODVM_SPARE_TREE=0` turns both off.

## Decision

The spare lives in the image's directory, so the removal of the image
removes it. The helper runs at the lowest CPU priority and in the idle
I/O class. It is not T-1749: each tree is still a full copy, and the
first run of an image still pays it.

## Prove

`sh experiments/448-spare-tree.sh` exits 0: with the spare, the median of 5 runs of `run --rm golang true` is lower than with `PODVM_SPARE_TREE=0` by at least half of the median fill, and each run names the spare; a write of one run is not in the next run's root; `rmi` of a second tag keeps the extraction and `rmi` of the last tag removes it with the spare; no helper and no trash stay

## Done

**Done 2026-11-14.** `take_spare`, `prefill`, `discard` and
`empty_trash` of `crates/podvm-extract/src/tree.rs`; `run/spare.rs`
notes the image and starts the helper from `exit()` of `main.rs`;
`drop_unrecorded` and `podvm_supervise::remove` discard. Experiment 448
on the cloud host: the median of 5 runs is 181 ms with the spare and
8493 ms without (the runs without slow from 1.9 s to 14.5 s as the
writeback of the host grows), the next run holds no write of the run
before, and no helper and no trash stay. The first run of 448 found two
defects. Its clause 1 compared one run: a loop variable that a helper
of the script also used. Its clause 3 found that `rmi` and `image prune`
deleted the blobs of an image and left its extracted root (8.2 MiB for
alpine, 811 MiB for golang); `images::drop_extractions` removes the
extraction of each manifest digest that no record names after a
removal. The tests `a_spare_is_taken_once_and_holds_no_write_of_a_run`
and `a_discarded_tree_goes_aside_and_the_trash_empties` hold the parts.

**Correction 2026-11-14.** The run of `arm.yml` of issue 328
(43557049704) failed in experiment 356: its steps fx-abslink and
fx-abslink-host write files into the image's own extracted tree, and the
run took a spare filled before the write. podvm never writes that tree
after the extraction, so the spare stays its copy for podvm's own verbs;
experiment 356 sets `PODVM_SPARE_TREE=0`, and `docs/limits.md` names the
rule for a tool that edits the tree in place.

**Correction 2026-11-14 10:12 UTC.** The helper took the payload hold
(T-0204) for the copy, so a removal that landed in the copy's window was
refused. Measured on the shipped `v0.2.0-beta.16` and on a debug build of
`main` at `0f13267`: `podvm create` + `podvm rm`, then `podvm rmi` in the
same second, was refused 4 times in 8 with "in use by a running container"
while `podvm ps -a` was empty, `rmi --force` was refused the same way, and
`image prune -a` printed
`skipped: alpine:3.20 is in use by a running container`.
The fill now holds `locks/<digest>.fill.lock` (`Store::hold_fill`), which
`Store::in_use` does not ask about, so a removal goes ahead: the fill either
finishes and its spare goes with the extraction, or loses its source,
removes its partial tree and exits 1. The same sequence is then accepted 8
times in 8, and neither a partial tree, a spare nor a fill lock stays.
`a_fill_hold_does_not_refuse_a_removal` holds it.

# T-1782: `load` spools stdin to a predictable name of `$TMPDIR`

**Source:** PodUtils/podvm#336 (a report of Nemo-010 on `v0.2.0-beta.14`)
**Category:** image
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

`podvm load < image.tar` copied stdin to `$TMPDIR/podvm-load-in-<pid>`
with `File::create`. A link that another account plants at that name
makes podvm truncate and write a file that the user never named; the
spool was world-readable for the length of the load; and a `TMPDIR` that
does not exist, or a small tmpfs `/tmp`, refused a load on a store with
room.

## Premise

The store has a private staging area (`Store::stage`, invariant I6: a
name unique for each call, created under the index of the store and
locked against the sweep), which the blob staging of `load` already
uses since T-1338.

## Approach

The stdin spool is a staging file of the store, held until the load ends
and then removed.

## Decision

No path of `$TMPDIR` for the spool.

## Prove

`load` from stdin leaves a link planted at the old spool name untouched, works with `TMPDIR` pointing at a missing directory, and leaves no staging file

## Done

**Done 2026-11-14.** `crates/podvm/src/images/save_load.rs` takes the
spool from `store.stage("load-stdin")`. By hand on the cloud host with
`busybox:musl` (a tar of 892 416 bytes): with a link planted at
`/tmp/podvm-load-in-<pid>` by the shell that then execs `podvm load`,
the load succeeds and the target of the link still reads `PRECIOUS`;
with `TMPDIR=/nonexistent-x` the load succeeds; the staging directory is
empty after each load, and the store is mode 0700.

# T-1787: `system df` misses the trees and the extractions that no image names, and no verb removes the latter

**Source:** PodUtils/podvm#329 (a report of Nemo-010 on `v0.2.0-beta.14`)
**Category:** image
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

After `image prune -a`, `system df` said `Extracted rootfs: 0 B` while
8.5 MB of extracted root stayed under `<store>/rootfs/`; `rm` of a
container freed its tree while `df` printed the same lines before and
after; and no verb removed an extraction whose image was gone.

## Premise

`df` counted the extracted root of each image that has a record, and
nothing else. `rmi` and `prune` left each extraction before T-1781, so a
store of an older podvm holds extractions with no record. An extraction
starts from a record, and a removal skips an image that a run holds, so
an extraction with no record is left over, never in work.

## Approach

`df` prints the bytes of the container trees (with the trash of T-1781),
of the spare trees, and of the extractions that no image names, and
counts the last in the reclaimable bytes; `image prune` removes them.

## Decision

The four lines of the extracted bytes stay apart, so a reader sees what
each verb frees.

## Prove

`cargo test -p podvm` exits 0 with `an_extraction_that_no_record_names_is_an_orphan`; on a store with one container and an extraction that no image names, `system df` names each part, and after `rm` and `image prune -a` each line of `df` is 0 B

## Done

**Done 2026-11-14.** `images::orphan_extractions`, the cleanup in
`image prune` (`images/login_extract.rs`) and four lines of
`system/df_info.rs`. By hand on a scratch store with `busybox:musl`, one
container and a planted extraction of 300 000 bytes: `df` printed
`Extracted rootfs: 1.5 MiB`, `Container trees: 1.7 MiB`, `Spare trees:
1.5 MiB`, `Extractions no image names: 293.0 KiB` and `Reclaimable:
293.0 KiB`; after `rm` and `image prune -a`, each line read 0 B, and the
store held 21 548 bytes (its index and locks).


# T-1814: `system df` prints the manifest digest in its IMAGE ID column

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), F-15 (IMG-02, LIFE-10; verify item 12)
**Category:** image
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

`podvm system df` prints `d9e853e87e55` for `alpine:3.20`, which is the
manifest digest that `pull` shows; `images` and `inspect .Id` print
`bf8527eb54c3`, the config digest. Two platform records of one tag give
two rows that cannot be told apart. T-1787 changed `system df` on `main`
and kept this column.

## Premise

`crates/podvm/src/system/df_info.rs:131` passes `&r.digest` to `short_id`;
`inspect` builds `.Id` from `r.config_digest`. The test of `short_id`
checks the cut only, not the field.

## Approach

Pass the config digest. When one reference has more than one record, add
the platform to the row.

## Decision

IMAGE ID is the id of each other verb.

## Prove

`cargo test -p podvm --bin podvm df_image_id` exits 0, with a test that the IMAGE ID of a row equals `images --format '{{.ID}}'` for the same record

## Done

**Done 2026-11-14.** `system df` takes its IMAGE ID from
`crate::images::short_image_id`, the function behind the ID of `images`
and `inspect` (the config digest). Two records of one reference show
their platform after the tag, and the TAG column fits its longest value.
`cargo test -p podvm --bin podvm df_image_id` exits 0; the row
`sys.df-id` of experiment 443 passes (sys: 128 pass, 0 fail).


# T-1836: Six image messages name the wrong cause or repeat themselves

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), IMG-10, IMG-11, IMG-14, IMG-15, IMG-16, IMG-17
**Category:** image
**Milestone:** none
**Priority:** P3
**Effort:** S
**Status:** done

## Problem

A pull of a repository that does not exist reports "HTTP 401:
UNAUTHORIZED: authentication required". `pull -a hello-world` says "It
offers: windows/amd64, windows/amd64", and `--platform bogus` lists
`unknown/unknown` seven times (attestation manifests). `save` prints
"(3.2 MiB bytes)". A corrupted blob is refused with "computed absent".
The plain-HTTP refusal says its explanation twice. `image prune` prints a
blank line before "Total reclaimed space" also when it deleted nothing.

## Premise

`crates/podvm/src/images/save_load.rs:190` and `:212` print `{} bytes`
around `space::mib`. `crates/podvm-image/src/layout.rs:284` sets
`got: "absent"`. The specific plain-HTTP text
(`crates/podvm-image/src/pull/run.rs:27`) and the Display of
`PlainHttpRefused` both explain T-0201.
`crates/podvm/src/images/login_extract.rs:257` prints `\nTotal`. The
platform list is built at `crates/podvm-image/src/pull/run.rs:353` from
the index entries, with no `os.version` and no filter of attestations.

## Approach

On a 401 after an anonymous token, say "the repository does not exist,
or it is private: `podvm login`", then the text of the registry. Leave
attestation manifests out of the list, add `os.version` where two entries
share os and arch, and dedupe. Drop the word `bytes`. Name the entry and
its computed digest. Keep one of the two plain-HTTP explanations. Print
the blank line only after a list of deleted images.

## Decision

Text only; each exit code stays.

## Prove

`cargo test -p podvm-image messages` exits 0 and `cargo test -p podvm --bin podvm image_messages` exits 0, with a test for each of the six texts

## Done

**Done 2026-11-15.** A 401 of a registry adds "the repository does not
exist, or it is private (`podvm login` for a private one)"
(`podvm-image/src/error.rs`). The platforms of `NoPlatform` drop the
attestation manifests and show each platform once (`offered_list`);
`pod-oci` already names the `os.version` of a Windows entry. `save`
prints the size once (`saved_line`). A changed blob names its entry and
its computed digest (`layout.rs`, `commit_staged`). The plain-HTTP
refusal explains T-0201 once. `image prune` prints its blank line only
after a list (`prune_total`). `cargo test -p podvm-image messages` and
`cargo test -p podvm --bin podvm image_messages` exit 0. Live on the
cloud host: `pull nosuchrepo-t1836/none:1` and `pull --platform
bogus/bogus` of `hello-world` give the new texts.


# T-1839: `load` takes an index with `schemaVersion` 9 and names an image with no ref-name annotation `sha256`

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), IMG-03, IMG-04, `findings/img.md` coverage notes (import of escaping members, `install-names` with a missing directory)
**Category:** image
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

A `save` tarball whose `index.json` says `"schemaVersion":9` loads with
exit 0. Without the optional annotation `org.opencontainers.image.ref.name`
it loads as `docker.io/library/sha256:8e37848f...`: repository `sha256`,
tag the hex. Two notes of the same area: `import` stores members
`../escape` and `/abs-escape` that `extract` refuses later, and
`system install-names --dir missing` makes the directory with no line.

## Premise

`crates/podvm-image/src/layout.rs:170` parses the index and never reads
`schemaVersion` or `mediaType`. The name falls back to the digest at
`crates/podvm-image/src/layout.rs:217` and goes through `Reference::parse`.

## Approach

Refuse an index whose `schemaVersion` is not 2 or whose `mediaType` is
not an image index, by name. With no annotation, record the image with
no tag (`<none>`), named by its digest, as a `Record` permits. Refuse an
escaping member at `import`, with the reason that `extract` gives. Print
the directory that `install-names` made.

## Decision

The OCI image layout requires `schemaVersion` 2. A refusal at import
saves a store write that no run can use.

## Prove

`cargo test -p podvm-image layout_index` exits 0, with tests that `schemaVersion` 9 is refused, that an index with no annotation gives a record with no tag, and that `import` refuses `../escape`

## Done

**Done 2026-11-15.** `load` refuses an index whose `schemaVersion` is not
2, by name; an index entry with no `org.opencontainers.image.ref.name`
gives a record with the repository `<none>` and no tag, found by its
digest (`layout.rs`); `import` refuses a member with `..` in its path or
an absolute path, with the reason, before the store takes it
(`escaping_member`); `system install-names` names a directory that it
made. `cargo test -p podvm-image layout_index` exits 0 (schemaVersion 9
refused; an entry with no name gives no tag; `../escape` and
`/abs-escape` refused). By hand: a `save` tarball with its annotation
removed loads as `<none> <none>`, `images` lists it, and `rmi` of its
IMAGE ID removes it; `install-names --dir` of a missing directory prints
"made the directory".

# T-1840: The `images` table cannot tell two platform records apart, `images REPO` shows only `latest`, and `inspect` has no `.Config.Labels`

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), IMG-06, IMG-07, IMG-08
**Category:** image
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

After pulls of `alpine:3.20` for amd64, arm64 and arm64/v8, `images`
prints three rows `alpine 3.20` with no platform, two with the same ID;
`--digests` prints one index digest for each. `podvm images alpine`
prints only `alpine:latest` while 3.18, 3.19 and 3.20 are in the store;
docker reads the argument as a repository filter.
`inspect --format '{{.Config.Labels}}'` says "there is no field", and
`images --filter label=` reads the same labels.

## Premise

The table columns are built in `crates/podvm/src/images/list.rs` with no
`Platform`. The positional goes to `store.find(f)`
(`crates/podvm/src/images/list.rs:107`), and `Reference::parse` adds
`:latest`. `INSPECT_FIELDS` has no `.Config.Labels`, and `labels_of`
(`crates/podvm/src/images/list.rs:438`) already reads them.

## Approach

Add a PLATFORM column when a reference has more than one record. A
positional with no tag or digest filters by repository. Add
`.Config.Labels` (an object, `null` when absent) to `inspect` and its
JSON.

## Decision

docker's rule for the positional; the column is podvm's own, because
its store keeps a record for each platform.

## Prove

`cargo test -p podvm --bin podvm images_table` exits 0, with tests that two platform records give two rows that differ, that `images REPOSITORY` with no tag lists each tag of that repository, and that `{{json .Config.Labels}}` prints the labels

## Done

**Done 2026-11-15.** `images` adds a PLATFORM column when one reference
has more than one record; a positional with no tag and no digest lists
each record of that repository; `inspect` has `.Config.Labels`, an
object or `null`, in `--format` (a JSON document) and in its JSON
(`images/table_more.rs`). `cargo test -p podvm --bin podvm images_table`
exits 0. By hand: `images mirror.gcr.io/library/alpine` lists `3.20
linux/amd64 bf8527eb54c3` and `3.20 linux/arm64 ab3fe4defd29`;
`inspect --format '{{json .Config.Labels}}'` of a busybox with no labels
prints `null`.

# T-1841: `save` advises a `--platform` it does not have, and `pull -a` records the endpoint host, which makes a duplicate record

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), IMG-05, IMG-09
**Category:** image
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

`podvm save docker.io/library/alpine@sha256:d9e853...` with four records
refuses "name the platform with --platform", and `save --platform` is a
flag error. `podvm pull -a hello-world` records
`registry-1.docker.io/library/hello-world:{latest,linux}`; a later
`pull hello-world:latest` records `docker.io/library/hello-world:latest`
for the same manifest, and `rmi hello-world:latest` leaves the other two
names.

## Premise

The refusal text is generic (`crates/podvm-image/src/store/records.rs:157`)
and `save` has no platform option. `pull -a` builds
`format!("{endpoint}/{repository}:{tag}")`
(`crates/podvm-image/src/pull/run.rs:347`), and the endpoint stays in the
record.

## Approach

Add `--platform` to `save` (and to `find_one` for it). Build the
reference of `pull -a` from the canonical repository of the caller, not
from the endpoint.

## Decision

`docker.io/library/NAME` is the one name of a Docker Hub image in the
store.

## Prove

`cargo test -p podvm-image pull_all_names` exits 0, with a test that `pull -a` of a Docker Hub repository records the canonical name of the caller and not the endpoint host, and `cargo test -p podvm --bin podvm save_platform` exits 0 with a test that `save --platform linux/arm64` selects that record

## Done

**Done 2026-11-15.** `save` takes `--platform P` and saves the record of
that platform (`layout::save_for`, `find_one_for`), with a parity row;
`pull -a` names each tag with the name of the registry that a caller
writes, `docker.io/...` for Docker Hub, not the endpoint host
(`pull/run.rs`, `all_tag_ref`). `cargo test -p podvm-image
pull_all_names` and `cargo test -p podvm --bin podvm save_platform` exit
0. By hand: `save --platform linux/arm64` of
`mirror.gcr.io/library/alpine:3.20`, which has an amd64 and an arm64
record, writes the arm64 manifest (3.9 MiB, `45e09956...`); with no
flag, the amd64 one of the host.

# T-1842: `save` and `import` exit 125 for an input error that their error type maps to 1, and a bad insecure-registry host is taken

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), IMG-13, IMG-19
**Category:** image
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

`podvm save alpine:3.99` ("no such image") and `podvm import suid.tar Foo:Bar`
("invalid reference") exit 125; `rmi` and `pull` exit 1 for the same
classes, and `docker save` exits 1. `PODVM_INSECURE_REGISTRIES='bad host!'`
and `--insecure-registry 'bad host!'` are taken with no line, so the
caller believes a registry is configured.

## Premise

`Error::exit_code` (`crates/podvm-image/src/error.rs:101`) maps
`NoSuchImage`, `Reference` and `Usage` to 1, and the arms of
`crates/podvm/src/images/save_load.rs:184`, `:204`, `:222`, `:264`, `:277`
and `:313` return `EXIT_RUNTIME_ERROR`. The host check is `normalise_host` of
`pod-oci` (podcrates v0.42.0, `src/transport.rs`), which refuses only a
URL and a `/`.

## Approach

Return `e.exit_code()` in each arm, and keep 125 for I/O and hash
failures. Check each insecure-registry host against the host grammar
(letters, digits, `.`, `-`, a port, a bracketed IPv6 address) in podvm
before it reaches `pod-oci`, and ask podcrates for the same check
(proposed COORD issue).

## Decision

One exit code for one class across the image verbs.

## Prove

`cargo test -p podvm --bin podvm image_exit_codes` exits 0, with tests that `save` of a missing image and `import` of an invalid name exit 1, and that `--insecure-registry 'bad host!'` is refused with the value named

## Done

**Done 2026-11-14.** podcrates `v0.45.0` refuses a bad host
(`Refusal::Host`, podcrates@T-585), and `error.rs` keeps its class, so
`pull --insecure-registry 'bad host!'` exits 1 and names the value.
`cargo test -p podvm --bin podvm image_exit_codes` exits 0
(`images/exit_tests.rs`: a missing image and an invalid name exit 1, the
bad host exits 1 with the value named, a good host passes).

**Partial 2026-11-14.** The exit codes: each arm of `save`, `load` and
`import` (`images/save_load.rs`) returns `e.exit_code()` of the image
error, so a missing image and an invalid name exit 1 and an I/O or hash
failure stays 125; `exec` of an image that the store does not have exits
1 too (PodUtils/podvm#356). docker 29.9.2 exits 1 for `save` of a missing
image and `import` of an invalid name (measured on the cloud host,
2026-11-14), as podvm now does. `lifecycle_exit_of_a_missing_name_is_1_with_one_line`
runs `exec nosuch`, `save -o F nosuch` and `save nosuch` (exit 1, one
line, and no file F). The clause that remains: the check of an
insecure-registry host (`'bad host!'`), in podvm and in `pod-oci`
(COORD-100, issue 346, podcrates@T-585), and the test
`image_exit_codes` of the Prove, which comes with it.

# T-1843: `extract --force` removes the extracted root before it takes the lock of the store

**Source:** the external QA report of `v0.2.0-beta.14` (2026-11-14), CODE-11 (established by reading; not measured)
**Category:** image
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

`podvm extract --force IMG` removes the root of the image, and then takes
the hold that keeps a GC away. A `run` between its own hold and its copy
of the tree, or a foreground `exec IMG` that enters the shared root, can
see a root with files missing and run with exit 0.

## Premise

`crates/podvm/src/images/login_extract.rs:352` calls `remove_extracted`,
and `crates/podvm/src/images/login_extract.rs:378` takes `store.hold`
after it.

## Approach

Take `store.hold(&record)` before the removal, in the order that `run`
uses, and keep it across the removal and the extraction.

## Decision

The lock of T-0204 covers each change of an extracted root.

## Prove

`cargo test -p podvm --bin podvm extract_force_lock` exits 0, with a test that `extract --force` takes the hold before it removes the root (the hold is observed held when the removal starts)

## Correction

**2026-11-14.** The Prove names `cargo test -p podvm --bin podvm
extract_force_lock`. The test runs the binary against an exclusive
`flock` of the image lock, so it is an integration test:
`cargo test -p podvm --test extract_force_lock`.

## Done

**Done 2026-11-14.** `extract` takes the extraction lock, then the
hold of the image, and only then removes the root under `--force`
(`images/login_extract.rs`, from the patch of issue 358).
`cargo test -p podvm --test extract_force_lock` exits 0: while a
`flock -x` holds the image lock for 3 s, the file of the root stays, and
`extract --force` ends after the release. With the removal planted
before the hold, the test fails with "extract --force removed the root
while the image lock was held".

# T-1883: `create` and `run` do not report the entries that the extraction could not make

**Source:** PodUtils/podvm#353 (the tester Nemo-010, 2026-11-14)
**Category:** image
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

On an image whose layer holds a fifo, `podvm extract` prints "1 entries
were not materialised (Fifo)", and `podvm create` and `podvm run`, which
extract the same tree, print nothing. The sidecar has no row for the
entry either.

## Premise

`extract_now` (`crates/podvm/src/run/acquire.rs`) calls
`diagnose::report_dropped` and not the line of the skipped entries,
which only `images/login_extract.rs` writes.

## Approach

The reporter's patch: `diagnose::report_skipped` beside
`report_dropped`, called by `extract` and by `extract_now`, with a test
of the text and of the silence.

## Decision

Land it with or after T-1882, as the reporter asks, so that `create` and
`run` print no false ArchiveRoot line.

## Prove

`cargo test -p podvm --bin podvm diagnose::` exits 0 with the test of the text and the silence; `create` of an image with a fifo prints the line, and `create` of `public.ecr.aws/docker/library/alpine:3.20` prints none

## Done

**Done 2026-11-14.** `diagnose::report_skipped` writes the line of the
entries that the extraction could not make, for `extract` and for the
extraction of `create` and `run` (`run/acquire.rs`). `cargo test -p
podvm --bin podvm diagnose::` exits 0 with the test of the text and the
silence. By hand: `create` of an imported image with a fifo prints "1
entries were not materialised (Fifo)"; `create` of
`mirror.gcr.io/library/alpine:3.20`, pulled again, prints no such line.

# T-1886: Concurrent extractions of one image write one tree, and the first to fail removes it under the others

**Source:** PodUtils/podvm#358 (the tester Nemo-010, 2026-11-14)
**Category:** image
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

Eight `podvm create` at once of a pulled, never-extracted image lose
containers: on the tester's host 57 of 112 over 14 rounds, five rounds
with all eight lost, with messages that blame an entry of the image
("cannot create the symlink "bin/echo": EEXIST", "cannot create the
directory "lib": ENOENT", "/bin/true names no file in the image"). With
the image extracted first, eight of eight.

## Premise

`run`, `create`, `cp`, the machine tier and `extract` take the shared
payload hold (T-0204), read `is_extracted` and extract: a shared lock
excludes no other shared holder, so each writes the one tree and
sidecar of the manifest, and `pod-extract` removes the whole place when
one of them fails (`place.remove`).

## Approach

The tester's patch: `Store::hold_extract`, an exclusive lock for each
manifest digest with a bounded wait (`try_lock_at` each 100 ms for
600 s), taken by `extract_now` (which reads `is_extracted` again under
it) and by the `extract` verb (before its `--force` removal); `delete`
unlinks the lock with the image.

## Decision

One extraction of one manifest at a time; the others wait and then find
the tree.

## Prove

`cargo test -p podvm-image --lib an_extraction_lock` exits 0, and eight `podvm create` at once of a never-extracted `mirror.gcr.io/library/alpine:3.20` on the fixture of the userland rung create eight containers in each of three rounds

## Done

**Done 2026-11-14.** The tester's patch, applied as written, with its
test moved to `store/tests/extract_lock.rs` (the 500-line limit of
`locks.rs`). Measured on the cloud host, on the fixture of the userland
rung, three rounds of eight `create` at once of a never-extracted
`mirror.gcr.io/library/alpine:3.20`, each on a fresh store: the build
before it created 7, 3 and 5 (15 of 24, exits 125 and 126); with it, 8,
8 and 8 (24 of 24), one tree each. Eight `extract` at once: eight exit
0, and one `.extract.lock` beside the payload lock. The store tests
pass, 33 of 33. T-1843 (`extract --force` before the store lock) is not
closed by this: its order against a running container stays to test.


# T-1895: A reference by an index digest finds a tag record and a digest record of one manifest, and `save` calls them two images

**Source:** PodUtils/podrunner#104 (COORD-044, 2026-11-15); the answer is issue 375
**Category:** image
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

After `podvm pull busybox:1.37.0` and `podvm pull busybox@sha256:a7dbc319...`
(the index of that tag), `podvm save -o FILE busybox@sha256:a7dbc319...`
exits 1 with "names 2 images in this store, for linux/amd64". Both
records name the same manifest and platform, so `--platform` cannot
choose.

## Premise

`Store::find_one_for` (`crates/podvm-image/src/store/records.rs`) counts
records, not images. A tag record and a digest record of one manifest
are one image with two names.

## Approach

Keep one record for each manifest digest and platform before the count:
the record with no tag first (the record of the digest reference), then
the least tag.

## Decision

Two names of one manifest are one image. The choice between its records
is by content, never by position.

## Prove

`cargo test -p podvm-image one_manifest` exits 0, and on a store with a pull of `busybox:1.37.0` and of its index digest, `podvm save -o FILE` of the digest reference exits 0

## Done

**Done 2026-11-15.** `one_per_manifest` keeps one record for each
manifest and platform in `find_one_for`. `cargo test -p podvm-image
one_manifest` exits 0. On the cloud host, after a pull of
`mirror.gcr.io/library/busybox:1.37.0` and of
`mirror.gcr.io/library/busybox@sha256:a7dbc319b1438115a207e11930dc4bb3e643dcb3ec0bdd694bb36cd8fad289ec`
for `linux/amd64`, `podvm save -o a.tar` of the digest reference exited
1 before the change and exits 0 after it.

# T-1904: `podvm load` names a local image `docker.io/library/runner`

**Source:** PodUtils/podvm#398 (the live run of 2026-11-15)
**Category:** image
**Milestone:** none
**Priority:** P3
**Effort:** S
**Status:** done

## Problem

`podvm load -i` of an OCI layout whose ref name is `runner:2.338.2` prints `Loaded image: docker.io/library/runner:2.338.2`.

## Premise

docker prints the familiar name (`runner:2.338.2`) for an image of Docker Hub's library.

## Approach

Print the familiar name in the line of `load`: no `docker.io/library/` and no `docker.io/` prefix.

## Decision

The record keeps the full reference; only the text that a person reads changes.

## Prove

`podvm load -i` of a layout with the ref `runner:2.338.2` prints `Loaded image: runner:2.338.2`; a test holds it.

## Correction

2026-11-15. The Prove names a test of `load -i` of a layout; the name of
the line is one function of both verbs (`loaded_name`), so the unit test
`load_prints_the_familiar_name` holds the rule, and the round trip ran by
hand.

## Done

**Done 2026-11-15.** The line of `load` (and `import`) prints the familiar
name (`images/save_load.rs`, `familiar`): no `docker.io/library/` and no
`docker.io/`; another registry keeps its name. The record keeps the full
reference. On the cloud host, `save` of `runner:2.338.2` and `load -i`
into a fresh store printed `Loaded image: runner:2.338.2`, and `run --rm
runner:2.338.2 echo ran` found the record. `cargo test -p podvm --bin
podvm load_prints` exits 0.


# T-1940: The external QA of `0.2.0-beta.31`: `images --filter`, `load`, `verify` and `--add-host`

**Source:** the external QA of `0.2.0-beta.31` (2026-11-17), issues 476, 477, 480, 490
**Category:** image
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

- 476: `images --filter name=zzz` lists the record `windows:dos`; with `--format` the Windows rows go.
- 477: `load` refuses an OCI layout that `tar` packed again: its directory entries `blobs/`, `blobs/sha256/` and `./`.
- 480: `--add-host NAME:host-gateway` writes `host-gateway` into `/etc/hosts`, and `NAME:[::1]` keeps the brackets.
- 490: `verify` finds a blob that does not match, and `pull` says "Already exists" and keeps it.

## Premise

Measured as uid 1000 on `main` (`list.rs`, `layout.rs`, `complete/add_host.rs`, `pull/run.rs`).

## Approach

476: the filter and `--format` take the Windows rows too. 477: a directory entry of the layout's own directories passes. 480: `host-gateway` is the address that the rung reaches the host on (`127.0.0.1` where the payload shares the network of the host), and an IPv6 address loses its brackets. 490: `verify` names the repair, and `pull` checks the digest of a blob that it would keep.

## Decision

-

## Prove

The repro of each issue, as uid 1000: the filter lists no `windows:dos`; a packed-again layout loads; `/etc/hosts` holds `127.0.0.1 bar` and `::1 six`; after `pull`, `verify` finds no mismatch.

## Done

**Done (2026-12-04).** 476, the rest: the rows of Windows have the fields of `IMAGE_FIELDS` (`images::table_more::windows_rows`: `windows`, the catalog name, the pin as the ID and the digest, `-` for each time and the platform, the bytes, the directory of the catalog), and the table, `--format` and `-q` read the same rows. The operand takes them too: `images REPOSITORY` listed `windows:dos` for each repository; now only `windows`, `windows:NAME` or an alias of the name lists it. The table test `a_windows_row_takes_the_operand_and_each_filter` holds 16 rows of operand and filters. Measured as uid 1000 with `windows:dos` pulled and `mirror.gcr.io/library/alpine:3.20`: before, `images --format '{{.Repository}}:{{.Tag}}'` and `images -q` gave the alpine row only, and `images mirror.gcr.io/library/alpine` gave both rows; after, `--format` and `-q` give both rows, the operand of alpine gives its row only, `images windows:freedos` and `images -q windows` give the DOS row, `--filter name=dos --format ...` gives `windows:dos`, and `--filter name=zzz` and `--filter label=a=b` give none.

**Partial (2026-11-18).** 480: `--add-host NAME:host-gateway` writes 127.0.0.1 (each rung of a run shares the network of this machine), and an IPv6 address loses its brackets (`/etc/hosts` holds `127.0.0.1 bar` and `::1 six`). 477: `load` takes the directory entries of a layout that `tar` packed again (`.`, `blobs`, `blobs/sha256`); both re-packed tarballs load. `import` moved to `layout/import_tar.rs`, for the limit of 500 lines. 490: `pull` hashes a blob that is there, and fetches one that does not match its digest again, with a line that names it; after a corrupted layer, `verify` gave 1 mismatch, one `pull` repaired it, and `verify` gives 0. 476: the rows of Windows in the table of `images` take `--filter` (`name=` matches `windows` or the catalog name; `label=` drops them, as they have no labels); measured with `windows:dos` and four filters. Remaining: the rows of Windows in the `--format` path.

**Checked (2026-11-24, 0.2.0-beta.40), as uid 1000.** Each of 476, 477, 480 and 490 gives the documented result, and each issue is closed. 476: with `windows:dos` pulled, `--filter name=zzz` and `--filter label=zzz` list no row, and `--filter name=dos` lists it. `images --format` lists no Windows row; the issue does not ask for one.

# T-1952: The external QA of `0.2.0-beta.31`, third batch: images, `import`, `cp` and the store

**Source:** the external QA of `0.2.0-beta.31` (2026-11-17), issues 515, 523, 525, 526, 527, 528, 529, 544, 548, 551, 555, 563, verified by T-1950
**Category:** image
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

`import` of a small compressed file gives a raw tar error, and xz and bzip2 are not named (515); a hard link to a later member imports and fails at `extract` (525); `inspect NAME` takes the image before the container (523); `system df` counts a shared rootfs twice and `prune` counts no rootfs (526); blobs of no record are never counted or freed (527); `--platform linux/amd64/v3` or `arm64/v8` records the spelling asked, not the manifest's, so one manifest gets two records (528, 544); `rmi TAG` refuses an untag while a container uses the image (548); `cp` into an image writes the shared extraction (563, 498), and a trailing `/` of a missing destination is lost (555); `--tmpfs` is a bind of a store directory, named `-v` in its errors and listed as ext4 (529, 551).

## Premise

T-1950 verified each item of this entry as uid 1000 on the cloud host.

## Approach

One change for each item; the platform of a record comes from the manifest (and pod-oci's loose match of a variant is a COORD issue to podcrates).

## Decision

-

## Prove

`cargo test --release -p podvm-image` passes, and the repro of each issue of this entry gives the fix, as uid 1000.

## Done

**Done (2026-12-04).** 551: a `--tmpfs` with no `size=` (or `size=0`) is a tmpfs mount of pod-enter where the run enters the namespace rung, of half of `MemTotal` (the kernel's default of a tmpfs with no `size=`; `run::tmpfs::plan`, `whole_on_namespace`). The decision comes before the tree is entered, from the probe, the forced rung, the init, the tier, `--read-only` and the binds; where the entry that runs differs, the run refuses with one line and 125, and podvm never puts a directory in place of a planned mount. `ro`, a comma in the path, and a volume under or over the path keep the directory of T-1655 (docs/limits.md says so). 529: a `--tmpfs` at the guest path of a `-v`, a `.` or `..` part, and a path that is a file of the image are refused by the flag with 125 before the entry (`run::tmpfs::dirs::fault`), and each other line about a volume names a directory of a `--tmpfs` as `--tmpfs PATH` (`lifecycle::volume::named`: the refusal of a forced rung, the binds of pid 2, the banner of the userland rung). Found on the way, the same class as #501: the directories of a run were `STORE/tmpfs/PID`, and each foreground run is pid 2 in its own PID namespace, so two runs at once shared `STORE/tmpfs/2` and each removed the files of the other. Each run now has `STORE/tmpfs/run-RANDOM` (`pod_core::files::new_temp_dir`) with a lock that it holds; a run removes a directory whose lock is free and that is older than `STAGING_AGE`, and a run that `prepare` refuses removes its own at once. Tests: `a_tmpfs_with_no_limit_is_a_mount_of_the_namespace_rung` (10 spellings with and without the mount, the syscall tier, the size of 8 texts of `/proc/meminfo`, the banner and the refusal), `a_tmpfs_path_that_cannot_be_one_is_named_by_its_flag` (10 paths), `each_run_has_its_own_tmpfs_directory_and_the_sweep_keeps_a_live_one`. Measured as uid 1000 and as root with `mirror.gcr.io/library/alpine:3.20`: before, `--tmpfs /etc/passwd` gave "-v STORE/tmpfs/2/0:/etc/passwd: the host path is a directory ..." and `--tmpfs /m -v DIR:/m` gave "-v: the volume STORE/tmpfs/2/0:/m: a second volume ..."; after, "--tmpfs /etc/passwd: /etc/passwd of the image is not a directory, and a tmpfs is one" and "--tmpfs /m: -v DIR:/m has the same guest path, and a path takes one mount", each 125. Before, `/proc/mounts` named `/m` as `/dev/vda ... ext4` and `df /m` read the disk; after, `tmpfs /m tmpfs rw,nosuid,nodev,relatime,mode=700` and `df` gives 7.9 G of tmpfs (the machine has 15 GiB). Six parallel runs of `--tmpfs /w -v DIR:/w/sub` (the directory form), each writing one file: before, each saw 0 of its files; after, each saw 1. `PODVM_MODE=rundir` with `--tmpfs /m` still refuses with the line of the forced rung (the beta.42 build names it `-v STORE/tmpfs/...`; the build of this change names the volume `--tmpfs /m` through `named`).

**Partial (2026-11-17).** 563 and 498: `cp` into an image is refused by name with exit 1, and names `create` and `cp` into the container; a copy out of an image stays (the usage and the parity row say so). 523 (with T-1951): `inspect` takes a container before an image. 515: `import` reads the magic of a compressed file from what is there, also under 512 bytes, and names gzip, zstd, xz and bzip2. 525 and (T-1944) 503: `import` refuses a hard link whose target is absolute, holds `..`, or comes later in the tar; a hard link after its target imports. Measured as uid 1000 with four tars. 548: `rmi NAME` of a manifest that another record still names is an untag, also while a container uses the image; the last name of it stays refused (measured as uid 1000). 555: a `cp` destination that ends with `/` names a directory; where none is there, a file copy is refused by name on both sides (a directory copy with `-r` makes it, as the help says). 526: `system df` bills each extraction once, also for two records of one manifest (7.4 MiB, before 14.9), and `image prune` counts the extractions that it removes (10.9 MiB = 3.5 of blobs and 7.4 of rootfs). 528 and 544: a record takes the platform of the descriptor that the index gave, and a lookup takes an exact platform first, then one that `Platform::matches` takes; as uid 1000, pulls of `linux/arm64` and `linux/arm64/v8` gave one record (`linux/arm64/v8`), and `linux/amd64/v3` gave a record of `linux/amd64` that `extract` finds. 527: a pull, a `load` and an `import` hold a shared lock on `writers.lock` from the first blob to the record; `image prune` removes each blob that no record names where no writer holds it and the blob is 10 minutes old, and names the rest as kept; `system df` counts them (test `a_stray_goes_only_where_no_writer_is_alive_and_it_is_old`; the `.partial` files go by the sweep of T-0215 after 10 minutes). Remaining: 529, 551.

**Checked (2026-11-24, 0.2.0-beta.40), as uid 1000.** Each of 515, 523, 525, 526, 527, 528, 544, 548, 555 and 563 gives the documented result, and each issue is closed. Still open: 529 (`--tmpfs /etc/passwd` gives `-v STORE/tmpfs/2/0:/etc/passwd`, and a clash with a `-v` names the store path) and 551 (`--tmpfs /m` is listed in `/proc/mounts` as the ext4 row of the host, and `df /tmp` under `--tmpfs /tmp` reads it).

# T-1960: The donor study: images and store

**Source:** PodUtils/podvm#577, the donor study of 2026-11-17
**Category:** image
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** open

## Problem

`guest.rs` names the base archive temp file `partial-{pid}`, and a pid is not unique across PID namespaces; two units of one store can write one file, and no digest checks it. The machine image is a cpio, so guest RAM holds the whole rootfs. Layers pull whole.

## Premise

Re-verify the line of `runsc.rs` that builds a container id from the pid.

## Approach

1. FC-01: publish the base archive by `create_new`, random name, fsync, rename and digest.
2. FC-03: boot the machine tier from a read-only block image.
3. TH-46/FC-04: sidecar range index (podcrates: ask by COORD).
4. TH-47, FC-02, TH-21 and the P3 items of the issue.

## Decision

-

## Prove

`cargo test -p podvm-image` exits 0, with a test where two writers with the same pid build the base archive in one store; neither reads a truncated file, and the next use checks the digest.

# T-2065: A layer whose PAX record `SCHILY.acl.access` holds a newline is refused whole

**Source:** PodUtils/podrunner#339 (COORD-118 of podrunner); the ask to podcrates is #643 (COORD-227), the answer to podrunner #644 (COORD-228)
**Category:** image
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

podrunner's `hosted-boot.yml` run 44853306687 (podvm 0.2.0-beta.37): `run -d` of the hosted snapshot exits 125, "the PAX record "SCHILY.acl.access" has a newline byte, which the tar reader cuts. The layer is refused whole". GNU tar `--format=posix --acls` writes an ACL in its long text form, one entry on each line.

## Premise

`pod-extract` of podcrates (`src/pax.rs`, `split`) reads each PAX record by its length and keeps `SCHILY.xattr.*`, `path` and `linkpath`; each other key goes on to the `tar` reader, which cuts a value at a newline, so the crate refuses it. podvm has no copy of that code (AGENTS.md 2a).

## Approach

Take the tag; where the crate counts dropped ACLs, podvm says the count in one line of the pull or the run; answer #644 with the version.

## Decision

-

## Prove

A layer of GNU tar `--format=posix --xattrs --acls` with an extended ACL on a file extracts with the mode of each file, as uid 1000; the ACL is set, or the line names the count of dropped ACLs.

## Done

**Done (2026-11-23).** podcrates `v0.82.0` (`51c0939`, the answer to #643) cleared the blocker: `pod-extract` gives each `SCHILY.acl.*` record to the entry, with any byte in its value, converts the text form to `system.posix_acl_access` or `system.posix_acl_default`, and sets it, or names it as not set in the sidecar and in the count of the line of the layer (`N extended attributes set`). The take is [T-2066](deps.md), step 5. The integration test `a_layer_with_the_acls_of_gnu_tar_extracts_with_its_modes` (`crates/podvm/tests/extract_modes.rs`) imports and extracts a layer with a default ACL on a directory and an access ACL on a file, each a PAX record of the text of GNU tar `--acls --numeric-owner` with a newline byte between entries, as the caller and as uid 1000: each mode stays, and each ACL is on disk with the bytes that Linux gives for it, or the sidecar names it. On the cloud host as root, the same layer (made by Python's `tarfile` in PAX format): the release `podvm` of `4d8da41` (podcrates `v0.80.0`) exits 125 with "the PAX record "SCHILY.acl.default" has a newline byte, which the tar reader cuts. The layer is refused whole"; the build of the take exits 0 with "Extracted (2 entries, 0 whiteouts); 2 extended attributes set", and `system.posix_acl_access` of the file holds the ACL. The line of the count is the crate's; podvm adds no line of its own. The answer to podrunner (#644) is the lead's.

Known limit: the image that podvm makes for the incus tier (`crates/podvm/src/incus/xattrs.rs`) carries `security.capability` and `user.*` only, so an ACL of a layer does not reach an incus instance. Not measured.

# T-2068: `load` of an image of 14 layers or more is refused: the load holds one lock for each blob

**Source:** PodUtils/podrunner#344 (COORD-122 of podrunner; podrunner@T-606)
**Category:** image
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

podrunner: `podvm load` (0.2.0-beta.37) of the OCI-layout tar of `ghcr.io/podutils/podrunner-hosted` (amd64, 85 layers, about 16 GiB of blobs) exits 125 after 9 s, as a user with no root: "podvm load: store: this process already holds 16 locks, which is each slot for the descriptors that a fork must close. One more would leak into each child, so the lock is refused". An image of 6 layers loads.

## Premise

`layout::load` (`crates/podvm-image/src/layout.rs`) wrote each blob of the tarball to a staging file of the store and kept each `StagedFile` (with its exclusive lock) in a list until it had read `index.json`, the manifest and the config, and only then committed the blobs. The lock table of `pod-supervise` (podcrates, `lock.rs`, `Lock::try_acquire_noting`) registers each lock to be closed in each child of a fork and refuses a lock past `FORK_CLOSE_SLOTS` (16). With `writers.lock`, the 16th blob of a load (the 17th lock) was refused: an image of 14 layers or more (with its manifest and config), or of 13 from stdin (the spool holds one more lock). The table is right: a lock that it does not register leaks into each child. `pull` holds one staging lock for each of its 4 workers (`FETCH_WORKERS`, a `const` assert against the slots); `import` holds one; `save` and the extraction hold none for a layer. `load` is the one verb that held one lock for each layer.

## Approach

`load` commits each blob by its computed digest as soon as its bytes are written (flush, sync, rename under the staging lock, the commit of `pull`), and keeps only the digest and the name of the entry. After the index, the manifest, the config and each layer must be among the committed digests; the refusals stay the same (T-1836, an unnamed blob). The blobs before the record are safe as the blobs of a pull: the sweep of the strays removes none while `writers.lock` is held (PodUtils/podvm#527), and a crash leaves whole blobs (strays, which `image prune` removes) or a `*.partial` that the sweep removes. A writer (`pull`, `load`, `import`) writes its record with `Store::put_written`: under the index lock, each blob that the record names must be in the store. `rmi` or `image prune` of another image that shares a blob can remove it between its commit and the record; this check makes that a refusal that names the blob, not a record that names a missing blob.

## Decision

2026-11-23, the session's call. The fix is in podvm: the lock table of podcrates does not change (AGENTS.md 2a). One rule for each verb that walks layers: a verb holds one staging lock for each blob that it writes at that time, never one for each layer of the image. A blob that the manifest does not name stays a stray and is not removed at once: a concurrent writer can need the same digest, and the sweep of the strays is the one removal that knows that.

## Prove

`cargo test -p podvm-image`: a load of an image with `2 * FORK_CLOSE_SLOTS + 8` layers in three orders of the entries passes, and `save` gives it back; a fetch of as many blobs by the pull pool commits each one; a record of a writer whose manifest, config or layer is missing is refused by the name of the blob. By hand, as root and as uid 1000: `load` of 85 layers, then `run --rm`.

## Done

**Done (2026-11-23).** `layout.rs`: `load` commits each blob by its computed digest at once (`commit_entry`: the staging file, then `pod_oci::pull::Blobs::commit` of the store, the flush, the sync and the rename under the staging lock; the staging file goes on each failure), and keeps the digest and the name of the entry (`LoadedBlob`); `take_loaded` checks the manifest, the config and each layer against that list, with the texts of T-1836 and of a blob that the manifest does not name. `store/records.rs`: `Store::put_written` checks each blob of the record under the index lock and refuses with the digest; `load`, `import` and `pull` write their record with it. Tests (`cargo test -p podvm-image`, 89 passed): `an_image_with_more_layers_than_the_lock_slots_loads_and_saves` (40 layers, the index first, last, and the blobs in reverse; `save` and a second `load`; no `*.partial` stays; it fails on the code before, at the first order), `a_pull_of_more_blobs_than_the_lock_slots_commits_each_one` (40 blobs through the pull pool), `a_record_is_written_only_where_each_blob_that_it_names_is_there` (the manifest, the config, the layer). Measured on the cloud host with OCI-layout tars of Python's `tarfile` (one file in each layer, a static program in the first): the release before (0.2.0-beta.37) loads 13 layers from a file and exits 125 at 14 (at 13 from stdin), as root and as uid 1000; the release of the fix loads 40 and 85 layers from a file and from stdin, `run --rm` sees each layer ("layers seen: 85"), `save` gives 87 blobs and the tarball loads again, as root and as uid 1000 (`setpriv`, `HOME`, `TMPDIR` and `PODVM_STORE` in a new directory under `/var/tmp`), and no staging file stays. The load of a layer of 512 MiB took 1.41 s and 1.49 s before, 1.34 s and 1.49 s after: the sync adds no time that this host shows.

Known limit: the image of podrunner (85 layers, about 16 GiB) is not measured here.

# T-2069: The staging files of the store: a name that a pid alone makes unique, and a lock that `put_bytes` drops before its rename

**Source:** the work of T-2068 (2026-11-23)
**Category:** image
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

The work of T-2068 found two faults of the staging files of the store, outside its scope:

1. `Store::stage` names a staging file `{hint}.{pid}.{seq}.partial`. A pid is not unique across PID namespaces (AGENTS.md 2b): two writers in two PID namespaces can make the same name. The exclusive create refuses the second writer, so the store stays safe, but the refusal calls the clash a defect, which is not true.
2. `Store::put_bytes` drops the lock of its staging file before the rename. In that window the sweep of the strays can take the lock and remove the file, and the rename then fails.
3. OR-B38-05 of the seventh outside pass (T-2070, P2): a `pull` or a `load` that a SIGKILL ends leaves its `.partial` file in `store/staging` (40 to 71 MiB measured). No verb removes it or counts it: `system df` gives Reclaimable 0 B, and `system prune` and `image prune` leave it. Its name holds a pid (item 1).

## Premise

The other staging paths (`pod_oci::pull::Blobs::commit`, `load` of T-2068) rename under the lock.

## Approach

Name a staging file with an id that is unique across PID namespaces (for example `pod_core`'s unique id of a file, if one exists; ask podcrates first, AGENTS.md 2a). Keep the lock of `put_bytes` until the rename ends. Give a clash of names its own true line.

## Decision

-

## Prove

A table test: two writers with the same pid and sequence (a test seam) get two names, or a refusal that names the clash; `put_bytes` holds its lock through the rename (a test that runs the sweep in the window). A `.partial` that no process holds is removed by the sweep and counted by `system df` (a test that leaves one with no lock).

## Done

**Done (2026-11-24).** (1) `podvm_image::store::staging_name` names each staging file of `Store::stage` and `Store::write_index` `HINT.PID.SEQ.TOKEN.held.partial`, where TOKEN is 64 random bits of `pod_core::entropy::OsEntropy` (the time in nanoseconds where the system gives no random bytes): two writers with one pid in two PID namespaces get two names. A clash is refused with one true line, "another process holds the staging file PATH: this write stops, and the store is as it was", no longer "a defect". (2) `Store::put_bytes` drops the lock of its staging file after the rename. (3) The sweep of `Store::open` (each command) removes a `.held.partial` that nobody holds once it is older than 10 s (`HELD_AGE`; its writer locks it right after the create); another `.partial` (the table of containers of pod-supervise, written with no lock) keeps the age of 600 s. Table tests `a_staging_name_is_unique_across_pid_namespaces`, `the_sweep_takes_a_held_name_that_nobody_holds_after_its_short_age`, `put_bytes_leaves_no_staging_file` and `a_clash_of_names_is_refused_with_a_true_line` (`crates/podvm-image/src/store/tests/staging_names.rs`). Measured with the release binary as uid 1000: a SIGKILL of `pull` of `golang:1.24-bookworm` left four `.held.partial` files (72 MiB); `images` at once kept them (younger than 10 s), and `images` 11 s later removed each one. `system df` does not count a staging file: with the sweep of each command, a file of a dead writer stays for at most 10 s, an estimate that holds where a command runs after it.

# T-2098: An OCI archive can name the same verified layer more than once

**Source:** PodUtils/podrunner Actions run 45731427540 on `724365bf`
**Category:** image
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

Both runner-image builds stopped at `podvm load`. The importer expected
`sha256:4f4fb700ef54461cfa02571ae0db9a0dc1e0cdb5577484a6d75e68dc38e8acc1`
and reported that the tarball had no matching entry. This is the
canonical empty layer. The producer added a conditional build step that
can emit another empty layer.

## Premise

An OCI manifest may repeat a layer descriptor. The archive stores one
blob per digest. The importer consumes a matched archive entry, then
looks for another entry each time the manifest uses that digest.

## Approach

Allow a second reference to the same digest after the archive has
supplied and verified its contents. Keep the manifest order and reject
a missing, incorrect or unreferenced blob as before.

## Decision

Only reuse matches from the current archive. A cached blob by itself
cannot satisfy a descriptor that the archive omitted.

## Prove

`cargo test --locked -p podvm-image layout::tests`. Load a manifest with
two references to one empty layer and one archive entry for that layer.
Check that the record keeps both references and the usual missing and
incorrect digest refusals still hold.

## Done

**Done (2026-11-26).** The loader records which physical archive entries
it verified and matched. Another reference can reuse a verified match.
The source manifest still sets order and multiplicity. All nine release
layout tests passed, including the repeated empty layer and the existing
missing and incorrect digest tests. The failed two-architecture run did
not retain its input archive. Podrunner's rerun needs the fixed beta.

# T-2104: `inspect` gives the unpacked bytes of an image before its first run

**Source:** PodUtils/podrunner#372 (COORD-144 of podrunner, from a member of the team, 2026-11-26; podrunner tasks 698 and 706)
**Category:** image
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

podrunner must know the unpacked size of an image to refuse a `--mem` of
a microvm guest that cannot hold the image and the reserve of the job.
`inspect`, `images` and `.Size` give the stored bytes only; `system df -v`
gives a ROOTFS column in MiB text, and only after an extraction.

## Premise

podrunner asks for a field `UnpackedBytes` of `inspect --format` and of
its JSON for an image: the bytes of the unpacked root file system (the
sum of the sizes of the files of the layers after whiteouts, as the guest
root holds them), available before the first run (from the layer
metadata, or computed at pull and kept in the store), and `-` (JSON null)
where podvm cannot tell, with the reason on stderr under `--verbose`. The
incus tier already measures the need of an image from its layers
(`pod_extract::flatten_with`, T-2085).

## Approach

Compute the unpacked bytes once from the layers (the measure of the
incus tier, one count for each inode) at pull, load and import, keep the
value in the record, and give it in `inspect`. An older record gives the
value from its layers at the first `inspect`, or `-` with the reason.

## Decision

* The field is `UnpackedBytes` in `INSPECT_FIELDS` and in the JSON of
  `inspect`, a number or null (a dash in a template). The value counts the
  sizes of the regular files only, as the entry asks; directories, links
  and metadata count nothing, and podvm's own `/.podvm/podvm` of the incus
  tier is not in it.
* One walk of the layers: `podvm_image::unpacked` measures with
  `pod_extract::flatten` and the tar count that the incus tier uses
  (`count_tar`; `incus::image::need_from_tar` calls it too, so the two
  cannot differ). `podvm_extract::layers` delegates to the shared list of
  layers. `podvm-image` takes `pod-extract` for this (same tag; podvm-extract
  already took it).
* `Record.unpacked_bytes: Option<u64>`, `serde(default, skip_serializing_if)`:
  no store version change, and a record of an older podvm reads as `None`.
  `pull`, `load` and `import` call `unpacked::fill` before `put_written`;
  it takes the value of another record of the same manifest, else measures,
  and a failure leaves `None` (the pull does not fail, and prints nothing).
* `inspect` calls `unpacked::complete`: a record with no value is measured
  from its layers, and `Store::set_unpacked` keeps the value (a refusal of
  the write is ignored). The reason goes to stderr under `--verbose`, which
  is now accepted for an image (a container ignores it with one line).

## Prove

`cargo test -p podvm --bin podvm unpacked` passes with a table test of the
measure (whiteouts, hard links, a layer that replaces a file); as uid 1000, `pull` then `inspect --format '{{.UnpackedBytes}}'`
before any run gives the same number as the sum of the sizes in the
extracted tree after a run; `--format '{{json .}}'` or the JSON of
`inspect` carries it; an older record gives `-` and a reason under
`--verbose`.

## Done

**Done (2026-11-26).** `inspect` gives `.UnpackedBytes` from the record,
or from the layers for an older record. See the Decision. Proof: tests
`the_unpacked_bytes_follow_the_final_tree_of_the_layers` and
`an_unknown_unpacked_size_is_a_dash_with_its_reason` (podvm),
`the_unpacked_bytes_of_a_record_read_back_and_an_old_record_has_none` and
`import_records_the_unpacked_bytes_of_the_layer` (podvm-image).

Live check (uid 1000, private store, release build, 2026-11-26): `pull`,
then `inspect --format '{{.UnpackedBytes}}'` with `.Extracted` false, then
a `run`, then `find ROOTFS -type f -printf '%i %s\n' | sort -u | awk ...`:

| Image | `.Size` (stored) | `.UnpackedBytes` before the run | sum in the tree after the run |
| --- | --- | --- | --- |
| alpine:3.20 | 3630933 | 7802737 | 7802737 |
| busybox:1.36 | 2206861 | 4417150 | 4417150 |

The numbers are equal: the extracted tree holds no file that podvm adds
(the namespace rung and the chroot rung add none to the store tree; the
incus tier adds `/.podvm/podvm` to its own tarball only). A second store
shows the value in `store.json` right after `pull`, with no `inspect`.
An older record (key removed) gives the value at the first `inspect` and
keeps it; with the layer blob removed it gives `-` (JSON null), and
`--verbose` prints "the layer sha256:... is not in the store (...)".
