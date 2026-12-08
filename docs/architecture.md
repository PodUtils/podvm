# Architecture

podvm has a rootfs execution path and a machine execution path.
The CLI selects the path from arguments and runtime probes.
[The generated state](runtime-state.md) lists the source-defined mechanisms.
[The code map](code-map.md) names the crate that owns each part.

## Shared crates

Most mechanisms are crates of PodUtils/podcrates (prefix `pod-`).
podvm takes them by git tag; [the code map](code-map.md) names the tag.
Each local `podvm-*` crate gives podvm's names, paths and settings to its
`pod-*` crate and keeps the parts that only podvm needs.
A change to the mechanism of a `pod-*` crate goes to podcrates as a COORD
issue (`AGENTS.md`, section 9).

## Rootfs execution

1. The probe runs operations in disposable children (`pod-hostprobe`). `run` takes the findings from the probe cache, and probes again only where the cache holds none for its key (T-1746); `PODVM_DEBUG=1` names the source.
2. The image client selects a platform and verifies registry content (`pod-oci`).
3. The extractor applies ordered layers and whiteouts (`pod-extract`).
4. The completion layer prepares devices, account files, resolver data, and package configuration (`pod-rootfs`).
5. The entry layer resolves the payload in the selected execution context (`pod-enter`).
6. The supervisor manages process state, logs, signals, and exit status (`pod-supervise`).

Extraction stores intended ownership in a sidecar.
It restores mapped ownership only where the selected path permits it.
The sidecar does not change the kernel's ownership checks.

## Selection and entry

`pod_hostprobe::select` defines the runtime rungs.
`crates/podvm-probe/src/select.rs` re-exports it and keeps podvm's banner cells.
Selection reports available mechanisms. Entry reports the mechanism it actually enters.

| Path | Behavior |
| --- | --- |
| namespace | A mount namespace and private temporary filesystem, followed by rootfs entry |
| supervise | Notification mediation where the required argument-reading and descriptor mechanisms hold |
| chroot | Root change with host kernel and shared process and network resources |
| userland | Image loader plus interposition for dynamic payloads |
| native-static | A static x86_64 payload in a podvm process: Syscall User Dispatch sends each system call to podvm, which resolves each path with `openat2(RESOLVE_IN_ROOT)` (T-1652); a staged memfd only under `--unsafe-host-paths`, and a refusal at 125 where the `prctl` is refused (T-1648) |
| interpose | Library-call compatibility for payloads that the object reaches |
| unsupported | Refusal with the missing operation |

The namespace path does not create a network namespace. The user, PID and
UTS namespaces and the `/proc` of a run there depend on the caller and the
verb (`podvm_probe::isolation::of_entry`, T-2053): a foreground run of a
caller that is not root opens each of them. The banner of the run,
`inspect` (`.Exec.Mode`, `.Exec.Shares`) and the ISOLATION section of
`podvm man` read one table.
A stronger request cannot silently receive a weaker result.
[Limits](limits.md) gives host and payload restrictions.

## Launch modes

`PODVM_MODE` requests a foreground rootfs launch mode.
The launch code validates the request before staging or acquisition.
Detached run, create, exec, and machine entry reject modes they do not drive.
`crates/podvm/src/ladder.rs` owns this validation.

The modes can stage an executable in memfd, use a temporary rootfs,
reuse a cache, or enter by path. These modes describe storage and launch.
They do not add an isolation claim.

The vendored userland loader is not linked into the runtime.
The current userland entry lives in `src/userland.rs` of `pod-enter`.
[THIRD_PARTY](../THIRD_PARTY.md) records the carried loader's actual patch state.

## Interposer

The interposer is a separate crate outside the Cargo workspace.
`podvm-interpose-build` produces one object for glibc and one for musl.
The CLI build script embeds the produced objects.
An absent object becomes an empty placeholder, and the runtime then refuses the payload by name.

It supplies path, ownership, identity, device, and proc compatibility.
It cannot cover every syscall or static payload.
The pair targets x86_64 and aarch64. Each of those two binaries embeds the objects of its own machine (T-1721);
a binary of another architecture embeds none and refuses a dynamic payload by name.
The build packs each object with gzip, and the runtime decodes the selected object when it first needs it (T-2097).
The placed ELF and its reported hash are the bytes and the hash of the original object.
The runtime checks payload and object architecture before use.

## Machine execution

`--podvm-tier=machine` selects the machine tier.
`--podvm-tier=pvm` boots the machine tier under TCG on a PVM host kernel, so that the payload has a `/dev/kvm` of `kvm_pvm` ([limits](limits.md#guests), T-2112).
`--podvm-tier=incus` runs the image in an incusd ([incus](incus.md), T-1718).
`--podvm-tier=emulate` runs the image under a static qemu-user on the native-static rung (T-1651).
`--podvm-tier=syscall` runs a static program on the native-static rung, with a fixed `uname` release and a capped `/tmp` (T-1657).
`--podvm-tier=runsc` runs the image under gVisor's `runsc` where the host grants user namespaces (T-1729); where the host has no `runsc`, podvm fetches the pinned gVisor into its store (`crates/podvm/src/runsc/pinned.rs`, T-2009).
`--podvm-tier=unkernel` runs a linux/arm64 image in a warm unkernel VM (Linux in WebAssembly) through `unkernel-oci` (`crates/podvm/src/unkernel.rs`, `tools/unkernel-oci/`).
Each other value is a flag error (T-1712).
With no flag the ladder selects, under every name the binary answers to.
`podvm system info --format '{{.EnteredRung}}'` names the rung that a run enters (T-1713).
`crates/podvm/src/tier.rs` owns the flag.
[Foreign architectures](cross-arch.md) compares each rung for an image of another architecture, and gives the plan.

For an OCI image, `run` with the machine tier boots a guest
(`crates/podvm/src/machine/guest.rs`, T-1656): the image's rootfs is a
cached `newc` base archive, a run archive adds `/podvm-init`, QEMU boots
the pinned kernel, and the exit code comes back through console markers
with a per-run nonce. The guest is linux/amd64, or linux/arm64 under TCG (T-1890); an image of
another architecture is refused before the boot (T-1889). `create` assesses
the profile and exits 125. `exec NAME` enters a guest of `run -d` (T-1750).
The init mounts cgroup2, a devpts on `/dev/pts` and a tmpfs on `/tmp`
(T-2270; each where nothing is mounted there; no tmpfs under a `-v` on
`/tmp` or on a root on a disk), and brings `lo` up. `--podvm-net none`,
`--podvm-channel`, `--podvm-sealed`, `--podvm-engine` and `--podvm-balloon`
change the guest (T-1751, T-1780, T-2123); [the limits](limits.md#guests) state each one.

`run --podvm-init=image` boots `/sbin/init` of the image as PID 1 of a
PID namespace and runs the command in its namespaces
(`crates/podvm/src/initns/`, the internal verb `guest-init`, T-2002). The
same supervisor runs in the user namespace of a foreground run on the
namespace rung, as the payload of the launcher of `run -d` and `create`
(`initns/detach.rs`: a user namespace with the range and a PID
namespace of its own; `exec` joins the init, `initns/enter.rs`; the
refusals of the caller are in `initns/stays.rs`), and as the command of
`/podvm-init`
in a guest of the machine tier. `initns::decide` selects the place before the user
namespace opens: the namespace rung needs the subordinate id range and a
delegated cgroup2 subtree, which the user manager of systemd can give
(`initns/scope.rs`, T-2004). On the runsc tier the init is PID 1 of a
gVisor sandbox (`crates/podvm/src/runsc/init.rs`, T-2007): the bundle
starts `guest-init --pid1`, which gives the files their owners and
becomes the init, and the command runs by `runsc exec`. `initns::route`
takes the namespace rung, then the runsc tier, then the machine tier
(call C26). On the machine tier podvm saves the state of the guest
after the boot of the init (`crates/podvm/src/machine/guest/state.rs`,
T-2008): the guest of a state boots the init with `guest-init --hold`,
waits for the job of a run on its serial line (`guest-job`,
`machine/guest/job.rs`), and runs the command with `guest-init --attach`
(`initns/hold.rs`). A later run of the same image and guest shape starts
QEMU with `-incoming` and that state; a state that is missing, stale or
does not load gives a boot. On the incus tier, `run -d` and `create` with the flag leave
`lxc.init.cmd` out, so that `/sbin/init` of the image is PID 1 of the
instance; podvm waits for `systemctl is-system-running` and runs the
command by the exec API (`crates/podvm/src/incus/systemd.rs`, T-1993). The
userland rung has no route of its own: T-2005 (blocked) waits for a UML kernel
from podcrates. [The limits](limits.md#the-init-of-an-image)
state what each place gives.

Three commands boot a guest:

| Command | Guest |
| --- | --- |
| `podvm machine ssh` | A Linux guest from a named kernel and initramfs, with a serial transport and a real SSH client |
| `podvm windows run`, or foreground `run --podvm-tier=machine --platform windows/amd64` | A Windows disk with a per-run overlay, a FAT mailbox, a guest agent, and QMP (`pod-guest`) |
| `podvm windows run --guest dos` | FreeDOS from its base cache, with its own guest preparation and command protocol (`pod-guest`) |

The machine probe selects KVM, TCG, or a named refusal from measured host operations.
Under TCG the emulator process is the boundary, not hardware isolation.
Each guest run has bounded waits.

## SSH

The `podvm-ssh` crate owns transport, server supervision, and the
interactive session without a pty. The relay legs (TLS, WebSocket frames,
multiplexing, the redial) are the blocking client of `pod-relay`
(PodUtils/podcrates); `podvm-ssh` gives it the TLS roots, the proxy of the
environment and the server of each session.
Remote dispatch calls the helper executables beside podvm, or on PATH as `podvm-ssh-NAME`.
The remote relay path uses the multiplexed protocol.
Local forwarding uses the transport appropriate to its fixed endpoint.

Machine SSH boots the named guest with a serial socket and runs a real SSH client.
The SSH handshake checks the far-end endpoint.
[The SSH decision](decisions/ssh-server-in-a-cage.md) records server restrictions.
[The remote decision](decisions/remote-verb.md) records command placement.

## Store and lifecycle

The image store contains verified blobs, platform-specific image records,
extracted rootfs trees, the own tree of each container (`trees/ID/`, T-1709),
lifecycle records, configuration, and probe data.
The store opens paths relative to trusted roots where name containment is required.
A mutation commits complete data or preserves the prior usable state.

The launcher holds a pidfd for each direct child.
It does not claim that one pidfd contains descendants.
The launcher is the child subreaper of the payload's tree, and it kills each
descendant at the end of the payload (`pod-supervise`, T-1708).
`exec` enters a fresh context over the stored rootfs.
It does not join all namespaces of the original payload.

An advisory lock needs an explicit unlock when a child can inherit its descriptor.
A descriptor close alone can leave the inherited lock held.
T-0215 in [the image tasks](../TODO/image.md) owns that rule.

## Verification authority

Source and repeatable runs settle behavior.
An architecture statement that conflicts with either is a document defect.
The captured research specification defines product requirements.
It does not establish the current host's capabilities.

[SECURITY](../SECURITY.md) names trust boundaries.
[PROGRESS](../TODO/PROGRESS.md) gives the work order.
