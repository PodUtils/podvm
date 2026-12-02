# Patches of QEMU 11.1.3

These patches change QEMU, so they are under QEMU's terms
(GPL-2.0-or-later), not under the 0BSD terms of podvm. They apply to the
source `qemu-11.1.3.tar.xz` of the release `qemu-11.1.3.1` of
PodUtils/static-pkgs. This branch keeps them until static-pkgs carries them.

| Directory | Entry | What it does | Measured (2026-12-02) |
| --- | --- | --- | --- |
| `warm/` (10 patches, `git am`) | T-2127 | qemu-user: a persistent translation cache (`QEMU_PCACHE`), checked against the guest bytes, relocated at load; a 64K jump cache; no `can_do_io` stores in user mode | riscv64 xz 5.8.4 build, configure + make + make check: 724.9 s stock, 421.0 s with an empty cache, 370.2 s with a warm cache (3 interleaved runs, 2 CPUs of an AMD EPYC-Milan); `make check` 22 of 22 in each run |
| `pcid/` (1 patch) | T-2129 | qemu-system-x86_64 under TCG: PCID, 16 saved TLB contexts, CR3 NOFLUSH | `getppid` in a PVM guest in a TCG instance: 35.7 us stock, 1.5 to 2.2 us patched; `-smp 4` not tested |

Both are prototypes. The `warm/` cache is for x86_64 hosts only, and it
keys a block by guest address, the host CPU features and the guest bytes.
