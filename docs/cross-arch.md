# Foreign architectures and own kernels

This page puts the research of 2026-11-27 to 2026-12-02 in one place: each
way podvm can run an image of another CPU architecture, or run a kernel of
PodUtils, what each costs as measured, what is proven, and the plan. The
sources are PodUtils/podvm#712 to #716, PodUtils/podinit#4, #5 and #7,
PodUtils/podos#1, Azathothas/ToolKit#46 and #47 (each with its comments),
and the research PoC `unkernel-cross` v0.2.0 (2026-12-02). Source and runs
take precedence over this page.

## The goal

podvm takes the commands of docker and podman. A user also runs an image of
another architecture with `--platform`, at a speed close to native, with no
root and no setup on the host. The case that sets the bar: a CI job on a
GitHub-hosted x86_64 runner that builds Arch Linux packages for riscv64,
loongarch64, ppc64le and ppc64. Today such a job (for example
`pkgforge-dev/archlinux-pkgs-debloated`) registers `qemu-user-static` in
the host's binfmt_misc with `sudo` and runs `docker run --platform`; each
emulated build takes hours, and a cross build needs too much upkeep for its
maintainers.

The owner's rulings of 2026-12-02 (`docs/decisions.md`):

* unkernel is the vehicle, and the speed must come from inside the
  instance: its kernel, its CPU emulator and JIT, and its guest
  configuration. A compiler call that the instance gives to a cross
  compiler of the host is out ("cheating").
* The runtime of the unkernel rung (Node.js and the kernel bundle) is not a
  podvm binary. PodUtils/podos publishes the patched kernel, and
  PodUtils/static-pkgs a static Node.js.

## The rungs for a foreign image

| Rung | Mechanism | Needs | Isolation | State on 2026-12-02 |
| --- | --- | --- | --- | --- |
| native hardware | the image's CPU runs it | a host of that architecture (GitHub has arm64 runners) | the rung of the ladder | done |
| host binfmt | qemu-user, registered by the host with flag `F`, under the namespace rung | a host registration (root, once) | the namespace rung | done (`run/foreign.rs`) |
| userns binfmt | podvm mounts binfmt_misc in its own user namespace, or pod-enter in the user namespace of the run (`Plan::qemu`), and registers a static qemu-user with flags `POF` | Linux 6.7 or later, a user namespace | the namespace rung | foreground `run`, `run -d`, `create` and `start`, as root and as a user that is not root; arm64, arm/v7, riscv64, ppc64le, s390x, loong64 and ppc64 (big-endian) measured 2026-12-04 ([T-2118](../TODO/enter.md)); pod-enter mounts the instance read-only on `/proc/sys/fs/binfmt_misc` of the tree, so the tree needs a proc (podcrates `v0.90.0`, [T-2219](../TODO/enter.md)) |
| emulate | a static qemu-user under podvm's syscall user dispatch | Linux 5.11 or later; no namespace | the emulator's process | done (T-1651, T-1652) |
| arm64emu-user | `arm64chroot -j` runs the root of a linux/arm64, linux/arm or linux/386 image on an x86_64 host, with its own path containment and synthesized `/proc` and `/dev` | `arm64chroot` on PATH, else the pinned one of podos in the store (`podos-emulators`); no namespace, no chroot, no syscall user dispatch | the emulator's process | foreground `run` where no qemu-user step serves, or `PODVM_EMULATOR=arm64emu-user` ([T-2126](../TODO/machine.md)) |
| r64m | r64m (an x86-64 JIT for arm64 hosts) registered as `r64m-binfmt` with flags `POF` in place of qemu-user | an arm64 host, a user namespace, a static `r64m` of the host on PATH or the pinned one of podos in the store (`podos-emulators`) | the namespace rung | the default for a linux/amd64 image on an arm64 host where these are there; `PODVM_EMULATOR=qemu` keeps qemu-user. 2.42 times as fast as qemu-x86_64 ([r64m on arm64](#r64m-on-arm64-measured-2026-12-05)) |
| unkernel | Linux 7.3 compiled to wasm64; user code on kwemu, an AArch64 CPU with a JIT to wasm | Node.js 24 or later with JSPI | a wasm sandbox under V8 | `--podvm-tier=unkernel` for arm64 images; the kernel bundle of podos `podos-20261204-30d303b` with `kw.cache=build` (experiment 503: an xz build 5.2% faster on an Alpine root); Node.js of a release and the speed open ([T-2119](../TODO/enter.md), [T-2120](../TODO/machine.md)) |
| machine, TCG | qemu-system of the guest's architecture | the emulator and a guest kernel | hardware model, emulated | amd64, arm64, riscv64, loong64, ppc64le and s390x guests run ([T-2121](../TODO/machine.md)) |

KVM and PVM run only the architecture of the host. For a foreign image they
help only through a rung that emulates user code inside a guest.

### userns binfmt (measured 2026-12-02)

On the cloud host of this session (Linux 6.18, x86_64, 4 vCPU): the user
`nobody` ran `unshare -Urm`, mounted binfmt_misc on
`/proc/sys/fs/binfmt_misc` in the new namespaces, registered
`qemu-riscv64-static` (qemu 8.2.2) with flag `F`, and ran `chroot ROOTFS
/bin/sh` in an Alpine 3.22 riscv64 minirootfs. `uname -m` said `riscv64`,
and a nested `sh -c` ran. The host had no registration. Since Linux 6.7, a
binfmt_misc mount in a user namespace is a separate instance. So podvm can
give each foreign image the speed of host binfmt with no root, where the
host allows a user namespace. GitHub's Ubuntu runners restrict
unprivileged user namespaces through AppArmor, but a job there has `sudo`.

### r64m on arm64 (measured 2026-12-05)

Experiment 511 (`experiments/511-r64m-arm64.sh`, `arm.yml` run
47461084560) ran `podvm run --rm --platform linux/amd64` of Alpine 3.22 on
an arm64 runner (Linux 7.0, 4 CPUs), 3 interleaved rounds for each
emulator. Each run compiled and linked 24 C files with `gcc -O2`, and the
guest timed the build with `/proc/uptime`. Each of the 6 runs exited 0, and
the output of the program was the same both ways.

| Emulator | Rounds (ms) | Median (ms) |
| --- | --- | ---: |
| qemu-x86_64, podvm's registration | 14460, 14579, 14609 | 14579 |
| r64m, registered as `r64m-binfmt` | 5960, 6030, 6099 | 6030 |

r64m is 2.42 times as fast as qemu-x86_64. Thus podvm selects r64m for a
linux/amd64 image on an arm64 host with no `PODVM_EMULATOR` when all of
these are true ([T-2126](../TODO/machine.md), `run/foreign/emulator.rs`):

* no registration of the host with flag F selects the image (the host's
  registration stays first);
* a static `r64m` of the host is on PATH, else in the store: the pinned
  r64m of podos (the service `podos-emulators` of `pod-services`,
  podcrates `v0.91.0`). podvm fetches it only where no qemu-user of the
  image is on PATH. podvm can make the link
  `<store>/emulators/r64m-binfmt` to it;
* podvm can register binfmt_misc in a user namespace: its own namespace
  for a foreground run, or the namespace rung of pod-enter.

Else qemu-user serves the image, as before. The line of the run names
r64m and the reason. If podvm's own registration of r64m fails, podvm
registers qemu-user in its place, then tries the emulate tier with
qemu-user. `PODVM_EMULATOR=qemu` keeps qemu-user, and
`PODVM_EMULATOR=r64m` takes r64m only. An x86_64 host does not change.
r64m translates x86-64 code only, so an image of another architecture
(riscv64, s390x and the others) on an arm64 host keeps qemu-user. The
translation cache of T-2127 is of qemu-user and does not apply to r64m.

### unkernel (the PoC and the upstream numbers)

unkernel (`pithings/unkernel`, MIT and GPL-2.0-only, about three weeks old
on 2026-12-02, one main author) compiles Linux 7.3 to one wasm64 module.
kwemu, an AArch64 CPU written in Zig, is linked into the kernel and walks
the kernel's own page tables. A system call returns from kwemu to the
kernel as plain wasm, with no emulated trap. kwemu has a decoded-op tier
and a JIT that compiles hot regions to wasm modules. Upstream removed its
first front end, riscv64, in commit `a1acf31`; the core (`src/emu`) is
ISA-neutral.

Upstream's numbers (i7-10700K, Node 24):

| Operation | native | qemu-user | qemu-system | unkernel |
| --- | ---: | ---: | ---: | ---: |
| `getppid` | 110 ns | 320 ns | 1662 ns | 172 ns |
| `read` of 64 B | 161 ns | 481 ns | 2247 ns | 172 ns |
| fork, exit, wait | 73 us | 537 us | 1178 us | 57 us |
| 7-Zip LZMA rating | about 5800 MIPS | 1943 MIPS | - | 780 MIPS |

So the kernel path of unkernel costs almost as little as native, and its
compute costs about 2.5 times more than qemu-user's. Upstream's own
profile: a data-TLB check is about 22 wasm operations, compiled code is
about 2.4 times cheaper per guest instruction than the decoded tier, and a
block compiles only after 2^17 executions.

The PoC `unkernel-cross` v0.2.0 (another agent, 2026-12-02; a 12-vCPU
Skylake host with no KVM) measured:

| Workload | native x86_64 | qemu-aarch64 user | unkernel, in the guest | unkernel, host compiler |
| --- | ---: | ---: | ---: | ---: |
| 200 `sh -c` with a test and `uname` | 0.32 s | 21.57 s | 1.78 s (4 CPUs) | - |
| 17 C files with zlib and OpenSSL, `make -j4` and a test | 0.68 s (cross gcc) | 21.44 s | 23.35 s (4 CPUs), 65.88 s (1 CPU) | 1.41 s |
| `podvm run` of an arm64 image | - | - | 2.74 s cold, 0.94 s warm | - |

What the PoC proves:

* A process-heavy workload runs 12 times faster in unkernel than under
  qemu-user, because fork, exec and system calls stay cheap.
* A compute-heavy workload in the guest runs at about qemu-user's speed:
  the JIT does not win there on 2026-12-02 ([T-2120](../TODO/machine.md)).
* Its 12 to 15 times faster builds come from host compilers. That route is
  out by the ruling above.
* A warm daemon makes a launch 2.9 times faster.
* The 9p client of the guest kept a negative dentry for 1 s, so the guest
  did not see a file that the host had just made. `negtimeout=0` fixes it.
* riscv64 and loongarch64 programs ran through the guest's binfmt_misc
  and vsock on a qemu-user of the host: that is host emulation, not speed
  from the instance.

What is open: the speed of compiled code ([T-2120](../TODO/machine.md)),
the reuse of code across processes for PIE programs (Debian's `cc1`, `as`
and `ld` are PIE, and upstream notes that a PIE program at a new base
decodes again), and front ends for riscv64 and the other targets of the CI
case ([T-2124](../TODO/machine.md)).

## Measured in podvm on 2026-12-02

The cloud host of the session (x86_64, 4 vCPU, no KVM, Linux 6.18). Other
work ran at the same time (load 3 to 11), so each figure is a median of
interleaved runs and is rough.

| What | Result |
| --- | --- |
| userns binfmt against the emulate tier, riscv64 | 200 fork and exec: 8.9 s against 7.5 s; 5 gcc runs: 6.70 s against 6.49 s. Both pay qemu-user's translation and its start-up at each exec; the userns rung needs no syscall user dispatch |
| `--podvm-tier=unkernel`, `run --rm alpine:3.21 true` | 819 ms warm, 2743 ms cold, 920 ms for two in parallel |
| arm64 guest under TCG, CPU `max,pauth=off,sve=off,sme=off` against `max` | a compile, 500 spawns and a benchmark: 19.8 s against 93.7 s; boot to `/init`: 2.3 s against 19.5 s (experiment 498) |
| `tb-size` 256 to 2048 MiB, `mitigations=off` in the guest | no clear gain (experiment 498) |
| riscv64, ppc64le and s390x guests | `uname -m` right and the exit code back, in 2 s, 8 s and 3 s (experiment 499) |
| balloon with free-page reporting | QEMU's memory fell from 1,259 MiB to 291 MiB within 8 s after the guest freed 1000 MiB (experiment 500) |

So the CPU model of an arm64 guest under TCG matters more than any other
setting measured: architected pointer authentication, SVE and SME cost
under TCG and give a build nothing.

## unkernel phase 1 (measured 2026-12-02)

unkernel at upstream `f06079e`, built from source on the session's host, with a
Debian root that holds gcc. The build runs only in the guest. Medians of 3
interleaved boots, host load 0.6 to 5 ([T-2120](../TODO/machine.md)).

| Workload | unkernel, 1 CPU | unkernel, 4 CPUs | qemu-user, same host |
| --- | ---: | ---: | ---: |
| 17-file build, `make -j$(nproc)` | 54.9 s | 17.9 to 20.7 s | 48 to 54 s (`-j1`), 14.2 to 15.8 s (`-j4`) |
| 200 fork and exec | 1.11 s (0.72 s, ASLR off) | 1.41 s | 21.6 s (the PoC's figure) |
| one large `gcc -O2 -c` | 33.3 s | 32.0 s | 12.2 to 12.6 s (native 0.8 s) |
| 10 `gcc -c` of an empty file | 2.4 s | 2.5 s | 4.5 to 5.3 s |

cc1 is 95% of the busy time. Of one cc1 run, 53% of the instructions run in
kwemu's interpreter while their blocks count down to the compile threshold,
and the interpreter, its dispatch and the decoder take 73% of the host time;
compiled code takes 14%. Guest ASLR off (`norandmaps`) and block caches sized
for a compiler each measure faster (8 to 40% by workload); a lower compile
threshold measures slower. So unkernel starts processes about 3 times faster
than qemu-user and computes 2.5 times slower, and both engines lose most of
their time warming the same code again in each new process.

## The Prove of T-2120 (measured 2026-12-03)

Experiment 504 ran one arm64 image through `podvm run --rm` on the session's
host (x86_64, 4 vCPUs, no KVM, no other build): unkernel with the podos
bundle `podos-20261203-ac8389b` and the defaults of the tier (`kw.cache=build`,
guest ASLR off, 4 vCPUs), against the emulate tier with the static
qemu-aarch64 11.1.3. Medians of 3 interleaved rounds, the time inside the
payload ([T-2120](../TODO/machine.md)).

| Workload | unkernel | qemu-user (emulate tier) | Clause |
| --- | ---: | ---: | --- |
| 17 C files with zlib and OpenSSL, `make -j4` and a test | 48.66 s | 17.57 s | at most qemu-user: fails |
| 200 `sh -c` with a test and `uname` | 1.17 s | 5.88 s | 10 times faster: fails (5.0 times) |

So with the bundle of podos a C build in unkernel takes 2.8 times as long as
under podvm's qemu-user rung, and its fork storm is 5 times faster, not 10.
The kwemu levers of T-2120 are still to build.

## Own kernels (PVM, UML, gVisor, TCG)

These run a kernel of PodUtils on a host of the same architecture. The
operator measured them on five Debian 13 VPS guests of four providers
(PodUtils/podvm#715, three comments).

| Rung | fork and exec | page fault | build of zstd, `-j1` | Note |
| --- | ---: | ---: | ---: | --- |
| Docker (runc) | 1.0x | 1.0x | 0.99x to 1.05x | baseline: native |
| podvm, default selection | - | - | 0.97x | no KVM, Zen 3 |
| nested KVM, Cloud Hypervisor or QEMU | 2.7x | 2.6x | 1.12x | Ivy Bridge |
| PVM, Cloud Hypervisor, QEMU with qboot, or `podvm --podvm-tier=machine` | 2.4x to 3.3x | 4.4x to 6.5x | 1.11x to 1.15x | Skylake-SP, Zen 3, Zen 5 |
| gVisor 2026-11-23, systrap | 5.4x | 1.25x | 1.05x to 1.14x | system calls 16x to 40x |
| UML 6.12, ptrace, 1 CPU | 7.1x | 30x | - | system calls 102x |
| QEMU TCG | - | - | 23.9x | `thread=multi`, `-cpu max` |

What the measurements settle:

* PVM gives a `/dev/kvm` on a host with no VMX or SVM, and podvm's machine
  tier runs on it as an unprivileged user in group `kvm` with no PVM code.
  It needs a PVM guest kernel, and a firmware other than SeaBIOS (qboot or
  direct boot): a SeaBIOS guest resets, and on the cocoonstack 6.12.33 host
  kernel it left a host `WARNING`. podvm must report PVM apart from
  hardware KVM, from `/sys/module/kvm_pvm` ([T-2122](../TODO/machine.md)).
* PVM is not fit for hostile code on 2026-12-02 ([T-2122](../TODO/machine.md)): from a grep of the code, its guest
  entry clears no CPU buffers, and the cocoonstack host kernel has no TSA
  or VMSCAPE mitigation.
* Under nested KVM, guest RAM that THP does not back made a first touch of
  a page cost 40 to 60 us against 4.5 to 8 us with anonymous
  `memory-backend-ram` ([T-2123](../TODO/machine.md)). One vCPU is cheaper
  than two for a small guest: each wakeup across vCPUs exits to the outer
  hypervisor (pipe round trip 83 us against 10.7 us).
* `v0.2.0-beta.41` returns 125 with any `PODVM_MACHINE_KERNEL`; `main`
  returns the right code. The next beta carries the fix.

### PVM in a TCG instance (measured 2026-12-02)

An outside proof of concept booted a PVM host kernel as a QEMU TCG guest,
so that a host with no `/dev/kvm` and no root gives its payload a real
`/dev/kvm` of `kvm_pvm`. podvm took it as `--podvm-tier=pvm`
([T-2112](../TODO/machine.md)). The session's measurements, with static
QEMU 11.1.3 and one vCPU (medians of 3, a PVM guest against the TCG
instance itself):

| What | Stock QEMU 11.1.3 | QEMU with PCID ([T-2129](../TODO/machine.md)), `pku=off` |
| --- | ---: | ---: |
| `getppid` | 37 to 44 times | 3.2 times |
| pipe round trip | 19 to 28 times | 2.8 times |
| page fault | 14 to 18 times | 5.7 times |
| HTTP, one request at a time | 6.8 to 8.5 times slower | 4.2 times slower |
| a CPU loop | 1.2 to 1.4 times | - |

The test build of static-pkgs with the same patch (2026-12-03, `-cpu max`,
the line of `--podvm-tier=pvm`) gave `getppid` 2.2 times the instance
against 30 times for the stock build, and pipe 3.0 times against 20
times; the page fault stays at about 21 times without `pku=off`
([result](../experiments/results/tcg-pcid-static.txt)).

Each system call of a PVM guest writes CR3, and QEMU's TCG empties its
whole TLB at each CR3 write; the direct switch of `kvm_pvm` does not need
PCID. So PVM in a TCG instance gives the capability (`/dev/kvm` for Cloud
Hypervisor, Firecracker and the throwaway machines of #716), not speed: it
cannot be faster than the instance it runs in. Nested SVM of QEMU 11.1.3
finished 12 of 12 boots (the PoC's hangs were on QEMU 10.0.13; the
`WRMSR(0xc0010007)` line is harmless), at 1.8 to 4.7 times the instance
on system calls but 2.6 to 3.8 times on compute.

On a KVM cloud VM of the operator's fleet (Intel Ivy Bridge, nested KVM),
a PVM guest of an L1 with the PVM host kernel ran at 1.3 times L1 on a CPU
loop, 2.1 times on `getppid` and 1.7 times on pipe, but 35 times on fork
and 48 times on a page fault; nested VMX there was 16 to 150 times L1, and
PVM beat it on each metric. PCID was worth about 2 times on that hardware.
For a foreign build, PVM changes wall time only as the host of a
translator at about native cost ([T-2125](../TODO/machine.md)).

### The kernel of podos

The research for PodUtils/podos#1 found that compiler tuning of the kernel
gains little: published LTO gains are about 6% on few benchmarks, `-march`
is flat, and an x86-64-v3 build does not boot the fleet's Ivy Bridge host.
The measured costs come from elsewhere:

| Cause | `getppid` before | after |
| --- | ---: | ---: |
| SRSO and TSA mitigations forced in an AMD guest, plus 17 audit rules (Zen 5) | 768 ns | 62 to 68 ns |
| 17 audit rules alone (Intel) | 842 ns | 559 ns |

So the kernel of podos compiles each mitigation in and lets a host choose
on its command line, loads no audit rules, and builds zswap with zstd, BBR
and fq, THP `madvise` and MGLRU in. A trimmed config (177 modules) built in
13 minutes on 4 vCPUs. For a guest under TCG the emulator is the boundary,
so `mitigations=off` there costs no safety. COORD-276 (#717) asks podos for
the unkernel bundle, a `pvm-guest` kernel, TCG guest kernels and a
`pvm-host` package; COORD-277 (#718) asks static-pkgs for static qemu-user
for each target, more qemu-system guests, qboot and a static Node.js.

## Where qemu-user spends a foreign build (experiment 501)

`xarch-profile.yml` (run 46862494346, 2026-12-02) built xz 5.8.4 on a
GitHub `ubuntu-24.04` x86_64 runner twice: in an Arch Linux riscv64 root
under qemu-riscv64 11.1.3 built with symbols, and in an Arch x86_64 root
(`experiments/results/riscv-build-profile.txt`).

| Share of busy samples | make (21.7 to 22.1 times native) | configure (25.2 to 26.8 times native) |
| --- | ---: | ---: |
| qemu translates guest code (`tb_gen_code` and below) | 37.2% | 49.1% |
| qemu finds the next block and dispatches | 27.8% | 19.3% |
| the translated guest code runs | 13.9% | 5.0% |
| libc, locks, mmap emulation and other parts of qemu | 13.8% | 14.7% |
| the host kernel | 3.3% | 6.4% |
| qemu's start-up and syscall layer | 0.6% | 0.7% |

Each new process translates its code again: `/usr/bin/true` costs 11.7 ms
under qemu against 0.54 ms native, and `gcc --version` 65 ms against 0.8
ms, while qemu's own start-up is about 1.4 ms. So two thirds of the time is
work that a translation kept across processes and a cheaper lookup of the
next block remove; the guest's own code is 5 to 14% of it. That makes a
change of the translator, not of podvm's plumbing, the lever for foreign
builds ([T-2125](../TODO/machine.md)).

## qemu-user with translations kept on disk (measured 2026-12-02)

By the owner's criteria of 2026-12-02, podvm patched qemu-user first
([T-2127](../TODO/machine.md)). A cache file keeps the translated code of
each block; a process uses an entry only when the guest bytes match its
own memory. The riscv64 xz 5.8.4 build on 2 CPUs of a test machine (AMD
EPYC-Milan, 3 interleaved runs):

| Phase | stock qemu-riscv64 11.1.3 | empty cache | warm cache |
| --- | ---: | ---: | ---: |
| configure | 209.2 s | 109.0 s | 86.3 s |
| make | 351.2 s | 213.2 s | 198.6 s |
| make check | 164.7 s | 98.8 s | 85.8 s |
| total | 724.9 s | 421.0 s (1.72 times as fast) | 370.2 s (1.96 times) |

A build of long compiles gains less (30 files of zstd, `-O2`: 1.14 times),
as translation is a small share of a compile that runs for seconds. An
estimate for experiment 501's runner: `make` from about 22 times native to
about 12.5 with a cache that `actions/cache` restores. The cache is plain
data, so a podos image or a CI cache can carry it.

### On a hosted runner, and in podvm (experiment 502)

`xarch-pcache.yml` builds qemu-riscv64 11.1.3 stock and with the series
0001 to 0010, and builds xz 5.8.4 in the Arch riscv64 root of experiment
501 in 3 interleaved rounds (`make -j4`, GitHub `ubuntu-24.04`, AMD EPYC
9V74, 4 CPUs). Medians:

| Run | stock | empty cache | warm cache | `make` warm / stock |
| --- | ---: | ---: | ---: | ---: |
| 46941587733, the cache of its own first build (`experiments/results/riscv-pcache-first-run.txt`) | 534.6 s | 340.4 s (1.57 times) | 325.6 s (1.64 times) | 0.65 |
| 46941612488, the same (its restore missed the saved cache: the restore named another path, fixed since) (`experiments/results/riscv-pcache-second-run.txt`) | 687.3 s | 432.9 s (1.59 times) | 410.8 s (1.67 times) | 0.63 |
| 46972722660, the series 0001 to 0014 on an Intel Xeon 6975P runner (no restore: the new series gave a new key) (`experiments/results/riscv-pcache-third-run.txt`) | 487.7 s | 293.9 s (1.66 times) | 280.8 s (1.74 times) | 0.64 |
| 46984067524, the same series on an AMD EPYC 7763 runner (no restore: another CPU model) (`experiments/results/riscv-pcache-fourth-run.txt`) | 713.1 s | 451.6 s (1.58 times) | 429.5 s (1.66 times) | 0.65 |
| 46998556675, keyed by the host features of TCG, Intel Xeon 6975P (its key had no saved cache) (`experiments/results/riscv-pcache-fifth-run.txt`) | 487.1 s | 303.0 s (1.61 times) | 291.1 s (1.67 times) | 0.65 |
| 46998572891, the same, AMD EPYC 7763 (the saved cache had the features of the Intel runner) (`experiments/results/riscv-pcache-sixth-run.txt`) | 701.6 s | 436.8 s (1.61 times) | 419.1 s (1.67 times) | 0.64 |
| 47018751807, the same, AMD EPYC 9V74 (a third feature set: its key had no saved cache) (`experiments/results/riscv-pcache-seventh-run.txt`) | 543.0 s | 343.8 s (1.58 times) | 331.8 s (1.64 times) | - |
| 47032545840, Intel Xeon 6975P: `actions/cache` restored the cache of run 46998556675 (235 544 kB; 99.77% of blocks from it in the first warm build) (`experiments/results/riscv-pcache-restored-run.txt`) | 500.3 s | 305.4 s (1.64 times) | 291.0 s (1.72 times) | 0.64 |

`make check` passed 22 of 22 in each of the 72 builds. 98.9% of blocks
came from the cache in an empty-cache build and 99.8% warm. The two
runners differ by 29% in speed under the same CPU name, so only the
ratios inside a run compare. Run 47032545840 restored a saved cache
(the key below makes that possible); before it, the key held the CPU model, and four runs got
three models. Runs 46998556675 and 46998572891 then saved the caches of the Intel 6975P and AMD 7763 feature sets, and run 47018751807 that of the AMD 9V74. The cache file is valid on each host with the same host
features of TCG (the qemu checks them in the file's header), so the key
now names those features (the vendor and 17 CPUID flags), not the model. The runner gains less than
the test machine (1.96 times) as `make -j4` keeps 4 CPUs busy.

podvm sets `QEMU_PCACHE` for each run that its own qemu-user serves (the
userns binfmt rung and `--podvm-tier=emulate`, `run/pcache.rs`): the
directory `<store>/pcache/QEMU-CPU/IMAGE`, mode 0700, at `/.podvm-pcache`
in the image. One directory for each image: qemu-user runs in the
payload's process, so the payload can write the cache, and a shared
directory would let one image put code into the runs of another.
`PODVM_PCACHE=0` turns it off. With alpine:3.22 riscv64 and 40 runs of
`ls`, the patched qemu took 0.65 to 0.69 s against 1.24 to 1.41 s on both
rungs.

The patches 0011 to 0014 (branch `wip/qemu-patches`) take the variables
out of the guest's environment, cap the file (`QEMU_PCACHE_MAX`, 1 GiB),
put the guest bytes in each key, and offer position-independent blocks
(`QEMU_PCACHE_PCREL=1`). The position-independent mode took 99.95% of
blocks from a warm cache, but cost 3% of `make`, so it is off. A larger
index (2M entries) took 100.00%, but cost more page faults than it saved:
not taken.

## The breakthrough kit of 2026-12-02 (triage of 2026-12-03)

An outside kit (`podutils-breakthrough-2026-12-02.zip`, SHA-256
`77b2a06795ceecee726cc32e678a1db28fc813b1ec5cfe5afe5a97416f046851`)
proposes Cross-LKL, native thunks, `hybrid-build` and `cross-lkl-run`
for foreign images (its section 4), and parts for the tiers, the kernels
of podos, podinit and the measurements. The triage read each patch,
applied each to its base and to `main`, and recomputed each median from
the kit's raw trial files. It ran no binary of the kit. The host of each
kit number is one x86_64 VM (Skylake model, PTI and IBRS, 12 vCPUs, a
cgroup quota of 8 CPUs, no KVM), where a native `getpid` takes 1,020 ns.
Each cell has n=5 unless a row says otherwise
([T-2141](../TODO/machine.md)).

| Part (foreign architectures) | Verdict | Why |
| --- | --- | --- |
| Cross-LKL (`patches/qemu-11.1.4-cross-lkl.patch`: qemu-user boots LKL and gives it the id calls, `uname`, the files under `/lkl` and the IP sockets) | rejected | Its calls return other values: `getpid` gives LKL's 1 and `getppid` gives 0 in each process. Each exec boots LKL: +51 ms (Matrix C) and +526 ms to +542 ms (Matrix E) against qemu-user. It needs `dlopen`, so a static musl qemu-user cannot load LKL. A build spends 0.05% of its time in the syscall layer (experiment 501). |
| Native thunks (a TCG plugin that gives syscall 4097 to the host's zlib and SHA-256) | recorded only | QEMU's `configure` refuses plugins in a static build, and patch 0006 of the warm series turns the cache off when a plugin loads. Only a guest that is rebuilt to call syscall 4097 gains; an unchanged image makes no such call. The plugin runs the host's `libz` and `libcrypto` (work given to the host). Each guest thread can hold two buffers of up to 256 MiB that never shrink. |
| Plugin accessors with guest permissions (in the same QEMU patch) | recorded only | Correct and small, but of use only in a QEMU with plugins. podvm's QEMU is static and has none. |
| `hybrid-build` (the host's `zig cc` compiles for the guest) | rejected | The ruling "Speed from inside the instance" excludes it. |
| `cross-lkl-run --binfmt` | rejected | It duplicates the userns binfmt rung ([T-2118](../TODO/enter.md)). |

The numbers, recomputed from the raw trials:

| Measure | Kit result (medians) | Denominator | Reading |
| --- | --- | --- | --- |
| Cross-LKL `getpid`, aarch64 and riscv64, LKL at HZ=100 | 311.5 ns to 415.6 ns: 3.17 to 4.18 times | qemu-user `getpid`, 1,300.7 ns to 1,318.8 ns | The denominator is a host system call on a VM with PTI and IBRS, plus about 280 ns of TCG exit; the numerator returns a constant. Exceptions: aarch64 with stock LKL in Matrix E, 1,369.3 ns (0.96 times); LKL at HZ=1000, 4,446.6 ns and 6,647.9 ns (0.29 and 0.20 times). |
| Native thunks, zlib `compress2` of 8 MiB and SHA-256 of 64 MiB | 2.99 to 5.05 times | guest zlib and SHA-256 (`zig cc -O2 -static`) under stock qemu-user, 618.3 ms to 1,012.7 ms | The thunk time equals native zlib and SHA-256 on the host, so this is the most that a thunk of these functions can give. A SHA-256 of 64 bytes costs 1,209.5 ns for each call (1.72 to 1.98 times). |
| `hybrid-build`, aarch64 (n=3) | 2,373.56 ms warm (12.52 times); 37,645.93 ms for the first run, which fills zig's cache (0.79 times) | the emulated Alpine GCC, 29,726.85 ms | Out by the ruling. |

For a riscv64 package build, Cross-LKL adds one LKL boot to each of
1,686 to 2,382 execs, about 86 s to 121 s (an estimate) against a `make`
of 238 s stock or 154 s with a warm cache on the runner of experiment
501. An unchanged gcc calls no thunk, so the thunks give it 0. The
QEMU patch applies to stock QEMU 11.1.3 with no fuzz; on the warm series
0001 to 0014 one hunk of `linux-user/exit.c` needs a fuzz of 2. With
the warm series it builds a static riscv64-linux-user (the linker warns of
`dlopen`). Nothing of it goes to the static QEMU of static-pkgs (COORD-288,
#733). The next lever after the cache is the lookup of the next block
([T-2140](../TODO/machine.md)).

| Other part of the kit | Verdict | Where |
| --- | --- | --- |
| `podvm-core-tiers.patch` (`host`, `uml`, `lkl` and `pvm` tiers) | rejected as a unit: 10 files conflict with `main`, and it adds a second `pvm` tier | the UML launcher as donor code for `pod-microvm` ([T-2131](../TODO/machine.md)), LKL only as a static link ([T-2132](../TODO/machine.md)), the host rung on pod-enter ([T-2133](../TODO/machine.md)) |
| The kit's UML kernels and LKL library | dynamic (glibc); podos already ships static UML 7.3.7 kernels | [T-2131](../TODO/machine.md), [T-2153](../TODO/machine.md); COORD-283 (#728) |
| Kernel patches (BBRv3, a HZ prompt, a mode line), an LKL target, `pvm-artifacts`, a tuning profile | for podos, not as one patch | COORD-283 (#728), [T-2154](../TODO/machine.md) |
| The reader of `artifact.json` | shared code | [T-2134](../TODO/machine.md), [T-2135](../TODO/machine.md); COORD-284 (#729) |
| The podinit CLI patch | applies to podinit `main`; AC 1 of podinit#5 asks for 16 GiB of swap where its own formula gives 15.2 GiB for 3.8 GiB of RAM | COORD-287 (#732) |
| The benchmark harness | not applied: its validator passes four forged results (H1 to H4) | [T-2162](../TODO/gate.md); COORD-285 (#730) |
| Research: Syscall User Dispatch in a child, page 0, IBTpoline | a fault of podvm fixed; page 0 is out (`CAP_SYS_RAWIO` in the initial user namespace, `docs/limits.md`); IBTpoline needs no page 0 and waits for T-1740 | [T-2160](../TODO/enter.md), [T-2163](../TODO/enter.md), [T-2164](../TODO/enter.md); COORD-286 (#731) |

## Other projects studied

Read on 2026-12-02 (code and documents; none was run in this session).
The reports are outside the tree; each row names what transfers.

| Project | What it is | What transfers |
| --- | --- | --- |
| r64m (y6ui3i, Rust, MIT) | a user-mode translator of x86-64 code on arm64 hosts, in place of qemu-user; a make build 2.32 times and one `cc1 -O2` 2.51 times as fast as qemu-user (its R093, Graviton3) | a translation cache kept across processes, keyed by file and checked byte for byte (16% more on a build); an emulator for amd64 images on arm64 hosts ([T-2126](../TODO/machine.md)); the direction of [T-2125](../TODO/machine.md) |
| undroid (PycKamil, MIT) | Android 13 on unkernel; first boot about 11 min, about 2 min from a pre-booted `/data` | kwemu's top-byte-ignore and the kernel's efficient unaligned access (asked of podos, COORD-276); a pre-booted state is the same lever as a warm state |
| arm64emu-user (sylirre, C11, Apache-2.0) | a user-mode arm64 emulator for x86-64 and arm64 hosts, with its own rootfs containment | an emulator where syscall user dispatch and user namespaces are denied ([T-2126](../TODO/machine.md)); on an x86_64 host, qemu-aarch64 is 11 to 19% faster on processes and a shell loop, and equal on md5 and gzip (experiment 505), so it is not a default |
| Phoenix-Emu, Maarch64 | early arm64 translators (one cannot start a dynamic glibc shell; the other compiles about 15 opcodes) | nothing now |
| ElevatorII (arXiv 2611.19577) | a static x86-64 to AArch64 translator; SPECint at 2.48 times native against 12.70 for qemu-user | evidence of what a translator that maps guest registers to host registers can reach (its direction has more host registers than guest) |
| Partial cross-compilation (arXiv 2512.00487) | guest functions run as native host code inside qemu-user | not taken: it gives work to the host, which the ruling "Speed from inside the instance" excludes |
| freebsd-unkernel, unxnu | FreeBSD on wasm64 with kwemu unchanged; a small personality kernel with a kwemu patch for pointer authentication | a second kernel needs no kwemu change; no speed |

No project or demo found beats qemu-user on the compute of a C or C++
build from inside a wasm instance: each such claim measures system calls,
fork or a cold start. A native translator does beat qemu-user on compute
(r64m), but none exists for riscv64, loongarch64 or ppc64 code on x86-64
hosts.

## The plan

| Entry | Work | Who |
| --- | --- | --- |
| [T-2118](../TODO/enter.md) | foreign images through binfmt_misc in podvm's own user namespace | podvm |
| [T-2119](../TODO/enter.md) | `--podvm-tier=unkernel`, with a warm daemon | podvm |
| [T-2120](../TODO/machine.md) | the speed of unkernel from inside the instance: build, profile, then the levers of the JIT and the kernel | podvm, then podos publishes |
| [T-2121](../TODO/machine.md) | riscv64, loong64, ppc64le and s390x guests on the machine tier, and the TCG defaults that measure faster | podvm |
| [T-2122](../TODO/machine.md) | PVM: the probe, the grade and the firmware rule | podvm |
| [T-2123](../TODO/machine.md) | guest RAM backed for THP, and the balloon | podvm |
| [T-2124](../TODO/machine.md) | front ends for riscv64 and the other CI targets in kwemu, from the removed riscv64 CPU | podvm, then podos publishes |
| [T-2117](../TODO/machine.md) | throwaway test machines from a podos image, to replace Incus on the fleet (#716) | podvm |
| [T-2125](../TODO/machine.md) | the decision on a native translator (r64m's ideas with a PVM kernel): both measurements are in, and a new translator waits for the measured gain of T-2127 | the owner, on podvm's measurements |
| [T-2126](../TODO/machine.md) | r64m and arm64emu-user as emulators of the rungs | podvm |
| [T-2127](../TODO/machine.md) | qemu-user: translations kept warm across processes, by the owner's criteria of 2026-12-02 (the most gain for the least effort; a part that a kernel or OS takes anywhere) | podvm, then static-pkgs publishes |
| [T-2129](../TODO/machine.md) | QEMU TCG with PCID: a CR3 write keeps the TLB of the other address spaces (PVM in a TCG instance, and each guest that switches processes). Done 2026-12-03 on the test build of static-pkgs: `getppid` 2.2 times the instance on `--podvm-tier=pvm` (stock 30 times), and an amd64 guest with `-smp 4` passes ([result](../experiments/results/tcg-pcid-static.txt)) | static-pkgs publishes a release |
| [T-2131](../TODO/machine.md) | `--podvm-tier=uml` on the static UML kernels of podos, through the launcher of `pod-microvm` | podcrates, then podvm |
| [T-2140](../TODO/machine.md) | qemu-user: a cheaper lookup of the next block at indirect branches | podvm, then static-pkgs publishes |

Estimates, labelled as such: a JIT through wasm and V8 runs below native
speed for compute. qemu-user rates about one third of native on 7-Zip. A
target that the measurements support: unkernel's compiled code at or above
qemu-user's speed, with its system calls and fork at about native cost.
That would make a configure-heavy build faster than qemu-user and a
compute-heavy build about equal, before any front-end work.
