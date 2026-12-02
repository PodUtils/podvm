# Patches of unkernel

These patches change unkernel (GPL-2.0, as its `LICENSE` says), so they
are under its terms, not under the 0BSD terms of podvm. They apply with
`git am` to unkernel at `f06079e`. podos builds and publishes the bundle
(COORD-276); this branch keeps them until podos carries them.

| Patch | Entry | What it does | Measured (2026-12-02) |
| --- | --- | --- | --- |
| 0001, 0003 | T-2120 | a Debian development image; `kernel/build.sh variant NAME` for A/B bundles | - |
| 0002 | T-2120 | the cache sizes of kwemu as build options, with the defaults unchanged | - |
| 0004 | T-2120 | the cache sizes chosen at boot (`kw.cache=`, ABI 5), with its kernel patch | `kw.cache=build`: xz 5.8.4 configure and make 650 s to 511 s |
| 0005 | T-2120 | an experiment: a heat ledger keyed by host address, off by default | slower (+6 to +254%); a record, not for merge |
