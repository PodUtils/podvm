# Patches of unkernel

These patches change unkernel (GPL-2.0, as its `LICENSE` says), so they
are under its terms, not under the 0BSD terms of podvm. They apply with
`git am` to unkernel at `f06079e` (0001 to 0005), or to the branch
`podos` of podos' `kernels/unkernel/build.sh source` at
`podos-20261204-36fdae2` (0006 and 0007: `f06079e` and podos' series
0001 to 0010). podos builds and publishes the bundle
(COORD-276). podos carries 0002 and 0004 as its 0007 and 0008 (release
`podos-20261203-ac8389b`). The other patches are records of
measurements, and no podos patch takes them (COORD-311, PodUtils/podvm#763;
PodUtils/podos#18).

| Patch | Entry | What it does | Measured (2026-12-02) |
| --- | --- | --- | --- |
| 0001, 0003 | T-2120 | a Debian development image; `kernel/build.sh variant NAME` for A/B bundles | - |
| 0002 | T-2120 | the cache sizes of kwemu as build options, with the defaults unchanged | - |
| 0004 | T-2120 | the cache sizes chosen at boot (`kw.cache=`, ABI 5), with its kernel patch | `kw.cache=build`: xz 5.8.4 configure and make 650 s to 511 s |
| 0005 | T-2120 | an experiment: a heat ledger keyed by host address, off by default | slower (+6 to +254%); a record, not for merge |
| 0006, 0007 | T-2120 | the module pool of each CPU as a build option (`-Dkwemu-jit-pool`), and an A/B variant with a pool of 4096 (`KW_CPU_SIZE` + 448 KiB) | 2026-12-04: `make -j4` of 17 files +1.8% (no gain); a record, not for merge |
