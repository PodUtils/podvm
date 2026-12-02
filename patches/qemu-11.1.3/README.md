# Patches of QEMU 11.1.3

These patches change QEMU, so they are under QEMU's terms
(GPL-2.0-or-later), not under the 0BSD terms of podvm. They apply to the
source `qemu-11.1.3.tar.xz` of the release `qemu-11.1.3.1` of
PodUtils/static-pkgs. This branch keeps them until static-pkgs carries them.

| Directory | Entry | What it does | Measured (2026-12-02) |
| --- | --- | --- | --- |
| `warm/` (14 patches, `git am`) | T-2127 | qemu-user: a persistent translation cache (`QEMU_PCACHE`), checked against the guest bytes, relocated at load; a 64K jump cache; no `can_do_io` stores in user mode | riscv64 xz 5.8.4 build, configure + make + make check: 724.9 s stock, 421.0 s with an empty cache, 370.2 s with a warm cache (3 interleaved runs, 2 CPUs of an AMD EPYC-Milan); `make check` 22 of 22 in each run |
| `pcid/` (1 patch) | T-2129 | qemu-system-x86_64 under TCG: PCID, 16 saved TLB contexts, CR3 NOFLUSH | `getppid` in a PVM guest in a TCG instance: 35.7 us stock, 1.5 to 2.2 us patched; `-smp 4` not tested |

Both are prototypes. The `warm/` cache is for x86_64 hosts only.

The patches 0011 to 0014 of `warm/` (2026-12-02, worker pcache):

| Patch | What it does | Measured |
| --- | --- | --- |
| 0011 | linux-user takes each `QEMU_PCACHE*` variable out of the guest's environment and `/proc/self/environ`, and gives it again to the program of each `execve`, so `env -i` keeps the cache | `env`, `/proc/self/environ` and an `env -i` child show no `QEMU_PCACHE`; the child takes blocks from the cache |
| 0012 | `QEMU_PCACHE_MAX=MIB` (default 1024, 16 to 4096) caps the blobs; a writer that would pass it renames a new, empty file over the old one under the lock; a process keeps its old mapping | with a cap of 16 MiB, 4 compiles: 12 resets, the file stays at the 32 MiB index plus 16 MiB |
| 0013 | `QEMU_PCACHE_PCREL`: riscv64 translates in the `CF_PCREL` mode, and such a block is keyed by its page offset and its first 16 guest bytes, so a block serves the same bytes at any address | see 0014 |
| 0014 | the first 16 guest bytes go into the key of each block; `CF_PCREL` only with `QEMU_PCACHE_PCREL=1` | see below |

A/B on the xz build (configure, make -j2, make check; CPUs 0-1 of an AMD
EPYC-Milan test machine; 3 interleaved rounds, round 1 from an empty cache;
totals in seconds, medians): 0010 371.7 (403.9, 367.0, 371.7); 0012 382.0
(406.6, 382.0, 374.5), the same code on the hot path, so the difference is
noise of the host; 0013 with `CF_PCREL` 386.6 (399.6, 377.6, 386.6): blocks
from a warm cache 99.95% against 99.76%, blocks dropped for a full index
window 46 k against 227 k, but `make` 204.2 s against 198.9 s, as the code
writes the pc at each link. `make check` passed 22 of 22 in each run, and
`QEMU_PCACHE_VERIFY=1` found 0 differences (1.0 M blocks with `CF_PCREL`,
1.4 M with 0014).

Second A/B, 0010 against 0014 (same host and method): 385.2 s (403.3,
385.2, 369.9) against 377.9 s (405.7, 377.9, 377.7): the same within the
noise; 99.76% of blocks from a warm cache in both. An index of 2M entries
(a patch 0015, not taken; branch `pcache-index-2m` of the worker's tree)
took 100.00% of blocks from a warm cache and dropped 375 blocks instead
of 236 k, but took 390.7 s (418.1, 390.7, 386.2) against 0014's 383.7 s
(391.9, 383.7, 376.3): each process faults in more pages of the larger
index than the misses cost.
