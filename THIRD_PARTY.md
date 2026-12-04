# Third-party material

Project-owned work is [0BSD](LICENSE).
Copied material retains its own licence and notices.
[reference-map](TODO/reference-map.md) records each captured source decision.

## Imported documents and scripts

| Material | Source revision | Licence | Adaptation |
| --- | --- | --- | --- |
| Initial conventions, methodology, and security pages | TEMPLATE `6206166`, through container-research `0f155e3` | 0BSD | Project router and work model |
| Tooling, container, public-document pages, common checks, doctor scripts, hook, and repository settings | TEMPLATE commit `ea26c7d91a087a7132f56034fb77f8d40d7766cb` | 0BSD | Rust paths, corpus exclusions, Windows lane |
| Initial experiments 10 through 50 and target reconstruction | container-research `0f155e3` | 0BSD | Project measurements and proof |

The template notice is retained in
[a copy of its LICENSE](docs/notices/Azathothas__TEMPLATE-LICENSE.txt),
taken from the capture at TEMPLATE commit `ea26c7d`. The capture itself left
the tree with the corpus on 2026-11-06 (T-1606). The revision and the licence
are recorded in [reference-map](TODO/reference-map.md), and the imported
pages themselves carry the 0BSD terms, so the notice survives the corpus.
The live runbooks were revised on 2026-09-30 for the actual project workflow.
They are adapted documents, not unchanged template copies.

## Reference corpus

Reference source is not compiled into the runtime.
Each capture has provenance, retained notices, and an explicit scope.
The complete licence table has one home in
[reference-map](TODO/reference-map.md).
Selected captures state their omissions. They are not complete source trees.

Project prose checks exclude immutable reference text.
Saved project results remain in scope.
Private path substitutions in a published result must be stated explicitly.

## Vendored source

| Path | Captured source | Licence | Current state |
| --- | --- | --- | --- |
| `tools/unkernel-oci` | unkernel-cross v0.2.0 (`src/oci/{runtime,supervisor,daemon}.mjs`, `src/{vm,config,proxy-net}.mjs`, parts of `src/foreign.mjs`, `bin/unkernel-oci`), on the unkernel package `0.3.0-261202-b033dc7` of pithings/unkernel | MIT; `LICENSE-MIT` retained | Changed for `--podvm-tier=unkernel`: aarch64 payloads only (the host route of riscv64 and loong64 removed), one daemon for each shape, a private socket directory, exit 125 for an error of the runtime, a refusal for a volume that it cannot carry, no paths of the author's host. Not compiled into podvm; `node_modules` is not in the tree. |
| `vendor/userland-execve` | io12/userland-execve-rust `02ef0e0` | MIT; LICENSE retained | Source retained. Its manifest has removed dependencies. It is not a workspace member or a dependency of `podvm-enter` or `pod-enter`, and is not linked. |
| `crates/podvm-ssh/shims/fakepwd.c` | sandssh `4fc7f8c` | MIT; adjacent LICENSE retained | Source retained. `experiments/382-restricted-sshd.sh` compiles it on a glibc-dynamic lane for the restricted-server proof of T-1401 (done). No workspace or release build compiles or links it. |

Do not describe retained source as the active userland loader.
The native loader is in `src/userland.rs` of `pod-enter` (PodUtils/podcrates).

## Licence texts kept for a package

[vendor/licence-texts](vendor/licence-texts/README.md) holds the upstream
licence texts of a package of crates.io that ships none of its own
(`asn1-rs-impl` 0.2.0), with the source of each.

## Fetched at run time

podvm does not carry these files. A host with no QEMU fetches them on the
first Windows or DOS run (noVNC: on the first `podvm windows view`), and podvm checks each size and sha256
(`crates/podvm-windows/src/tools.rs`, TODO/machine.md T-1875).

| Material | Source | Licence |
| --- | --- | --- |
| `qemu-system-x86_64`, `qemu-img` 11.0.0, static musl builds | github.com/hermeticbuild/qemu-prebuilt, release `11.0.0.1` (the service `hermeticbuild-qemu` of `pod-services`) | GPL-2.0 (QEMU); the build scripts MIT |
| noVNC 1.7.0 (`core/`, and `vendor/pako`), fetched by `podvm windows view` (T-1899) | registry.npmjs.org, package `@novnc/novnc` | MPL-2.0 (noVNC); MIT (pako) |
| `share/qemu/` firmware and option ROMs of QEMU 11.0.0 (SeaBIOS, the VGA BIOS, iPXE EFI ROMs, edk2), from the data archive of the same release | github.com/hermeticbuild/qemu-prebuilt, release `11.0.0.1` | SeaBIOS and the VGA BIOS LGPL-3.0; iPXE GPL-2.0; edk2 BSD-2-Clause-Patent; qboot GPL-2.0 |

## Build dependencies

Cargo resolves registry source through `Cargo.lock`.
[Source state](docs/runtime-state.md) lists enabled direct dependencies.
[deps](TODO/deps.md) retains the selection measurements.
[release-licenses.py](scripts/release-licenses.py) retains the locked package
licence texts in each SSH helper archive.
Rebuild that inventory for a release whose dependency set changed.
