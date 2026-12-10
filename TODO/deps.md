Area: deps.

Record semantics: [task rules](RULES.md#5-entry-closure).


`TOOL.md` section 3.5. The dependency policy, applied.

[INDEX.md](INDEX.md) is the list and the counts. [PROGRESS.md](PROGRESS.md) is the work order.
[RULES.md](RULES.md) is how an entry closes. [reference-map.md](reference-map.md) is the corpus.

⛔ **Every dependency is a decision that has to be argued, and the default
answer is no.** The artefact is packed into a single file, is a candidate for
the memfd launch rung, and ships to machines with a 64 MiB `/tmp`. Binary size
is a functional requirement here.

⛔ **`Cargo.toml`'s `[workspace.dependencies]` is empty and that is deliberate.**
`TOOL.md` section 3.5 printed a table of fifteen crates in an earlier revision, and it
read as a shopping list. What follows is the sweep, one entry per area, and each
closes with **five answers and a measured `cargo bloat` delta**, not a
`cargo add`.

## The five questions every entry below answers

| | |
| --- | --- |
| 1 | What does it do that we would otherwise write, and roughly how much code is that? |
| 2 | What does it cost, as measured `cargo bloat` and `cargo tree` figures against the same build without it? |
| 3 | Does it pull C? A C dependency breaks `crt-static` cleanliness or drags a toolchain. Prefer the pure-Rust path and **measure** the performance claim before choosing the C one. |
| 4 | Is it maintained, and is its licence compatible with redistribution under 0BSD? Determined per `docs/methodology/references.md` step 3, **tracker read**, and recorded in [reference-map.md](reference-map.md). |
| 5 | Vendor or registry? |

## The vendor and registry split

It is not about size. It is about **whether we will end up patching it**.

| | what | why |
| --- | --- | --- |
| **Vendor and patch, in-tree** | anything niche, small, unmaintained, or sitting on a seam we will need to move: the interposer's building blocks, anything ELF- or syscall-shaped, anything forked | We will need behaviour its published interface does not expose, and `docs/methodology/vendoring.md` says fix it here, so it has to live here |
| **Registry dependency, pinned** | large, generic, well-maintained infrastructure with no seam we need to move: TLS, hashing, JSON, argument parsing, compression | Vendoring buys nothing and costs a cold compile plus every one of their lints becoming ours |
| **Write it ourselves** | anything where the dependency is bigger than the code it replaces | The default when 1 and 2 do not clearly favour the crate |

# T-0901: Sweep: syscalls

**Source:** `TOOL.md` section 3.5
**Category:** deps
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

Roughly every syscall podvm makes is a raw one, and `unsafe` is
unavoidable. The question is whether a crate is saving enough of it
to pay for itself.

## Premise

Read. `rustix` with its `linux_raw` backend is the starting point.
⚠ Going in: the new mount API, the seccomp ioctls and Landlock are
likely hand-declared either way, so the crate covers the ordinary
half and not the interesting half.

## Approach

Declare the section 6.1 probe set by hand first, measure the binary, then
add the crate and measure again. `libc` alone may be enough, and it
is already in the dependency tree of anything else considered here.

## Decision

Recommendation, to be confirmed by the measurement: hand-declare,
with `libc` for the type and constant definitions. `TOOL.md` section 3.3
requires `unsafe` be confined to one module per subsystem with the
safe wrapper adjacent, and that shape is the same work whether a
crate is under it or not.

## Prove

`./experiments/110-bloat-delta.sh syscalls` exits 0 and writes bloat-syscalls.txt in `experiments/results/`

## Correction

**Ruling: hand-declare, and neither crate lands.** `pod_hostprobe::sys`
is 330 lines including its documentation and its tests, and it already covers
the half the entry expected to stay hand-written anyway: the new mount API,
`seccomp`, `landlock_create_ruleset`, `kcmp` and `pidfd_getfd`. The 46 numbers
and 19 constants in it were checked against the kernel's own headers, which is
the correctness a crate would have been bought for.

⚠ `libc` is priced at zero and may be taken later for a struct definition
without re-arguing this entry. What it may not be taken for is the errno: a
libc wrapper answers with the library's `setuid` semantics rather than the
kernel's, which is [T-0101](probe.md)'s whole point.

## Done

**Done 2026-09-08.** Measured as two areas rather than one, because the entry
names two candidates: `experiments/results/bloat-syscalls-libc.txt` and
`experiments/results/bloat-syscalls-rustix.txt`.

| candidate | crates | delta | what it covers |
| --- | --- | --- | --- |
| `libc` 0.2 | 1 | **0 bytes**, below the instrument's resolution | types and constants |
| `rustix` 0.38 | 3 | **0 bytes**, below the instrument's resolution | the ordinary half |
| hand-declared | 0 | the baseline | all of it, in 330 lines |

⭐ **The size argument is void in both directions, so the decision is the one
the entry predicted for the other reason.** Neither crate moves a static musl
binary measurably: `libc` on this target is mostly declarations against a libc
already linked, and `rustix`'s `linux_raw` backend emits the same instruction
`pod_hostprobe::sys` emits. ⚠ Both readings passed the instrument's
scaffold control, so a zero here is a reading and not an unmeasured run.

# T-0902: Sweep: seccomp BPF

**Source:** `TOOL.md` section 3.5
**Category:** deps
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

podvm installs short filters. A crate that generalizes filter
construction may be larger than the filters.

## Premise

Read, with a size reference in the corpus:
`references/Azathothas__container-research/tree/verification/confine/main.go`
emits a filter by hand in about sixty lines, and that is the size
of the thing a crate would replace.

## Approach

Emit the BPF by hand, measure, then compare against `seccompiler`.
⚠ The notification listener is a separate question from filter
construction and is T-0606; a crate that helps with one may not
help with the other.

## Decision

Recommendation: hand-emit. Revisit if the notification tier ever
becomes reachable and needs a larger filter surface.

## Prove

`./experiments/110-bloat-delta.sh seccomp` exits 0 and writes `experiments/results/bloat-seccomp.txt`

## Correction

**Ruling: hand-emit, and it does not land.** The filter podvm installs is one
BPF instruction, already emitted in `pod_hostprobe::probes` as four
fields of a `#[repr(C)]` struct, and the reference emits a real one in about
sixty lines. 8 KB for sixty lines fails the third row of this file's own
vendor-and-registry table: the dependency is bigger than the code it replaces.

⚠ The entry's "revisit if the notification tier becomes reachable" is now
answered rather than pending: [T-0606](supervise.md) establishes the tier has
neither a race-safe channel nor a way to acquire one on this runtime, and
[T-0107](probe.md)'s rung selection refuses it for that reason. There is no
larger filter surface coming.

## Done

**Done 2026-09-08.** `experiments/results/bloat-seccomp.txt`: `seccompiler` 0.5
costs **+8,192 bytes** and 2 crates.

# T-0903: Sweep: Landlock

**Source:** `TOOL.md` section 3.5
**Category:** deps
**Milestone:** none
**Priority:** P3
**Effort:** S
**Status:** done

## Problem

Three syscalls. A crate for three syscalls needs an argument.
⚠ podvm does not currently **install** a Landlock ruleset; it
probes for one that is already there. This entry is the sweep for
the day it does.

## Premise

Read, with a size reference:
`references/Azathothas__container-research/tree/verification/confine/landlock.go`
is the whole mechanism in one file.
⭐ The corpus also carries a design ruling that bears on it:
`references/multikernel__sandlock` PR #29 dropped path strings from
its notification policy surface on the reasoning that "path-based
access control belongs in static Landlock rules". Where podvm ever
needs path policy, Landlock is where it goes, not the notifier.

## Approach

Hand-declare, measure, compare against the `landlock` crate.

## Decision

Recommendation: hand-declare. Three syscalls, and podvm needs the
ABI-version probe more than the ruleset builder.

## Prove

`./experiments/110-bloat-delta.sh landlock` exits 0 and writes `experiments/results/bloat-landlock.txt`

## Correction

**Ruling: hand-declare, and it does not land.** Zero bytes is not the whole
price: thirteen crates is thirteen more things to audit, pin and rebuild for a
mechanism podvm uses one syscall of. What podvm needs today is the ABI probe,
and that is `landlock_create_ruleset(NULL, 0, 1)`, already one row of
`pod_hostprobe::probes`. Revisit if podvm ever installs a ruleset,
which needs a kernel that has Landlock at all.

## Done

**Done 2026-09-08.** `experiments/results/bloat-landlock.txt`: the `landlock`
crate 0.4 costs **0 bytes** (below the instrument's resolution, scaffold
control answered) and **13 crates**.

# T-0904: Sweep: OCI registry client and types

**Source:** `TOOL.md` section 3.5
**Category:** deps
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

⚠ The heaviest candidate in the list by far. `oci-client` and
`oci-spec` cover a much larger surface than the endpoints podvm
uses.

## Premise

Read. podvm needs token auth, manifest by tag and digest, manifest
lists for one platform, and blob fetch: T-0201's list.

## Approach

Write the minimal client against that list, measure it, then
measure the same build with `oci-client` and `oci-spec` and compare.
Count the types actually deserialized: a manifest, a manifest list,
an image config and a descriptor.

## Decision

Recommendation, to be confirmed: write it. The endpoint set is
small and fixed, and `TOOL.md` section 5 M1 says the registry plane is the
least interesting part of the problem and must not be gold-plated.

## Prove

`./experiments/110-bloat-delta.sh oci` exits 0 and writes `experiments/results/bloat-oci.txt`

## Correction

**Ruling: write it, confirming the entry's recommendation.** Twice the bytes and
three times the crates, for four types. ⭐ The scaffold is itself part of the
finding: `oci-spec`'s `ImageManifest` and `Descriptor` refused literals that a
hand-written `#[derive(Deserialize)]` accepts, because it validates a larger
surface than the endpoints of [T-0201](image.md) need. That validation is not
free and it is not asked for.

⚠ `oci-client` was NOT measured here and is not refused here: it drags an HTTP
stack, which [T-0906](#t-0906-sweep-http) prices on its own, and measuring the
two together would have credited one with the other's cost.

## Done

**Done 2026-09-08.** `experiments/results/bloat-oci.txt`: `oci-spec` 0.7 with
only its `image` feature costs **+69,664 bytes** and **40 crates**, against
**+32,768 bytes and 13 crates** for `serde_json` plus structs
(`experiments/results/bloat-json.txt`).

# T-0905: Sweep: TLS

**Source:** `TOOL.md` section 3.5
**Category:** deps
**Milestone:** none
**Priority:** P0
**Effort:** S
**Status:** done

## Problem

HTTPS is the only working transport (T-0201), so TLS is not
optional, and the wrong choice breaks the static story.

## Premise

Read. ⛔ Non-negotiable that it is pure Rust: the alternative pulls
OpenSSL, which is a C dependency and breaks `crt-static`.
⚠ One tree in the corpus shows the trap:
`references/VHSgunzo__ulexec/tree/Cargo.toml:31` takes `reqwest`
with `native-tls-vendored` on Linux while its Windows arm at
`references/VHSgunzo__ulexec/tree/Cargo.toml:24` takes `rustls-tls`. The vendored-native arm is the one that
drags a C toolchain.

## Approach

`rustls` plus `webpki-roots`, measured. Also measure the root store
question separately: bundling roots costs binary size, and reading
the host bundle costs a file that may not exist. podvm needs the
host bundle anyway for T-0407, so measure "host bundle with
`webpki-roots` as the fallback" against "roots bundled".

## Decision

Recommendation: `rustls`. There is no pure-Rust alternative with a
comparable maintenance state, and the C path is ruled out by the
static requirement rather than by preference.
⛔ Never disable certificate verification to work around the
TLS-interception on a build host. That is a red line in
`TOOL.md` section 11.1 and it is the one that turns a build problem into a
shipped vulnerability.

## Prove

`./experiments/110-bloat-delta.sh tls` exits 0 and `readelf -d target/x86_64-unknown-linux-musl/release/podvm | grep -c NEEDED | grep -qx 0`

## Correction

**Ruling: `rustls` lands, with the host bundle first and `webpki-roots` as the
fallback.** There is no pure-Rust-all-the-way-down alternative in a comparable
maintenance state, and HTTPS is the only transport that works
([T-0201](image.md)), so the alternative to this cost is no image acquisition
at all. The host bundle is read anyway for [T-0407](complete.md), and it found
more roots here than the bundled set (152 against 121); the bundled set is what
makes a machine with no bundle still work.

## Done

**Done 2026-09-08, and it lands.** Three arms, because the entry asks for the
root-store question to be measured separately:

| arm | crates | delta | roots seen |
| --- | --- | --- | --- |
| host bundle only, `rustls-pemfile` | 14 | +831,536 | 152 |
| ⭐ host bundle, `webpki-roots` as the fallback | 15 | **+901,168** | 152 |
| bundled roots only, `webpki-roots` | 15 | +880,688 | 121 |

`experiments/results/bloat-tls.txt` and `bloat-tls-hostroots.txt`. The static
half of the `Prove` holds: `readelf -d` reports **0** `NEEDED` entries, so the
artefact is still one static-pie file.

⚠ **TWO RUNS OF THE SAME ARM CAN DIFFER, AND THESE DID.** The first readings of
these arms were +819,248 and +897,072, taken before
`experiments/110-bloat-delta.sh` recorded the dependency declaration and the
scaffold beside the number. Re-taken so they carry both, they read +831,536 and
+901,168: 1.5% and 0.5%. The pins are version RANGES, so cargo resolves what is
newest at the moment of the run, and the bundled-roots row above is the one
reading not re-taken and is therefore quoted as the older one. ⭐ Nothing in the
ruling turns on 1.5%, and the reason the difference is visible at all is that a
result file now carries what produced it. A sweep that needs two runs to be
comparable to the byte needs a committed lock, which no entry asks for.

⛔ **THE PREMISE IS CORRECTED, AND THE CORRECTION IS THE FINDING.** It reads
that pure Rust is non-negotiable because the alternative pulls OpenSSL and
breaks `crt-static`. `rustls` **is** pure Rust and its crypto provider is not:
`ring` compiles C and assembly, and the first build for the musl target failed
with

```
error occurred in cc-rs: failed to find tool "x86_64-linux-musl-gcc"
```

So the C question is not answered by choosing `rustls` over OpenSSL. What
changes is which C, how much, and whether it is reproducible. ⭐ It does not
break `crt-static`: the artefact still has no `PT_INTERP` and no `NEEDED`. It
costs a C cross-compiler, and `scripts/zig-cc.sh` with `.cargo/config.toml` is
the answer, pinned and checksummed by
`scripts/common/bootstrap-env.sh`.

# T-0906: Sweep: HTTP

**Source:** `TOOL.md` section 3.5
**Category:** deps
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

An async runtime is a large dependency with nothing to do here.

## Premise

Read. podvm has no reason to be async: it fetches blobs
sequentially and its concurrency is one child per container, held
by a pidfd.

## Approach

Measure `ureq` against a hand-rolled client over `rustls`. Count
what podvm actually needs: `GET` and `HEAD`, redirects, chunked
bodies, a `Range` header for resumption, and bearer tokens.

## Decision

Recommendation: `ureq`, blocking. The hand-rolled path has to
re-implement chunked transfer encoding and redirects, which is more
code than the crate and is the class of code that is wrong in ways
a test suite finds slowly.

## Prove

`./experiments/110-bloat-delta.sh http` exits 0 and writes `experiments/results/bloat-http.txt`

## Correction

**Ruling: `ureq`, blocking, confirming the entry's recommendation.** 127 KB buys
chunked transfer encoding, redirects and the `Range` header, which the entry
argues correctly is more code than the crate and is the class that is wrong in
ways a suite finds slowly. The scaffold exercised exactly the surface the entry
lists: `GET`, `HEAD`, a redirect budget, a `Range` header and a bearer token.

⚠ **69 crates is the real price and it is not the bytes.** It is 69 things to
pin, audit and rebuild. The entry's premise that podvm has no reason to be
async holds and is what keeps that number from being far larger.

⭐ **One duplicate found while landing it, and the pin records it.** `ureq 2.12`
depends on `webpki-roots 0.26.11`, which is a compatibility shim over
`webpki-roots 1.0.9`. Naming `0.26` in `Cargo.toml` would have put podvm behind
the shim too; naming `1` shares the crate that actually holds the roots. The
resolve graph is quoted at the pin.

## Done

**Done 2026-09-08, and it lands.** `experiments/results/bloat-http.txt`: `ureq`
2 with its own TLS stack costs **+1,024,152 bytes and 69 crates** against the
empty baseline, which is **about +123,000 bytes on top of the TLS arm** that has
to be paid either way. ⚠ That second figure is a subtraction between two runs
rather than a measurement, and [T-0905](#t-0905-sweep-tls) records why two runs
of one arm can differ by a percent. The order of magnitude is what the decision
rests on.

# T-0907: Sweep: tar, gzip, zstd

**Source:** `TOOL.md` section 3.5, section 6.3
**Category:** deps
**Milestone:** none
**Priority:** P0
**Effort:** M
**Status:** done

## Problem

Extraction is driven at **entry level, never `unpack()`** (T-0301),
so the crate is being used for a fraction of its surface and the
fraction matters more than the total.

## Premise

Read. `tar`, `flate2` with `rust_backend`, and `ruzstd` are the
starting points. ⛔ `flate2`'s default backend is C
(`miniz_oxide` is the Rust one and is the feature to select), and
the C backend is the trap question 3 exists for.

## Approach

Confirm the entry-level API gives header, reader and no implicit
filesystem action. Measure with `rust_backend` selected. Measure
`ruzstd` against skipping zstd entirely: zstd layers exist and are
not universal, and a named refusal for a zstd layer is a legitimate
v1 answer if the size delta is large.

## Decision

Recommendation: `tar` plus `flate2` with `rust_backend`, and a
measurement before zstd. `TOOL.md` section 6.3 rules out shelling out and
a hand-written tar reader is the one piece of this list that is
genuinely small, so the measurement may still say write it.

## Prove

`./experiments/110-bloat-delta.sh archive` exits 0 and `cargo tree -e normal -p podvm-extract | grep -c ' cc ' | grep -qx 0`

## Done

**Done 2026-09-08, and all three land.**

| arm | crates | delta |
| --- | --- | --- |
| `tar` + `flate2` with `rust_backend` | 9 | +65,536 |
| the same plus `ruzstd` | 12 | **+69,632** |

`experiments/results/bloat-archive.txt` and `bloat-archive-zstd.txt`. No `cc` in
the graph with `rust_backend` selected, which is the trap question 3 exists for
and the reason that feature is named rather than defaulted. ⭐ Read out of
`cargo metadata`'s resolve graph rather than assumed: the whole set is
`adler2, cfg-if, crc32fast, filetime, flate2, libc, miniz_oxide, ruzstd,
simd-adler32, static_assertions, tar, twox-hash`, with neither `cc` nor
`libz-sys` in it.

⭐ **The zstd question the entry left open is settled by 4,096 bytes.** Adding
`ruzstd` costs one page over the gzip pair. A named refusal for a zstd layer
would have been a legitimate v1 answer against a large delta; against one page
it is a feature removed to save nothing.

⚠ The scaffold used the entry-level API only, which is what [T-0301](extract.md)
requires: a header, a path and a reader, with no implicit filesystem action.
`unpack()` was never called and never will be, because path safety, whiteouts
and the ownership sidecar are podvm's decisions.

⚠ The `Prove`'s second half names `podvm-extract`, and the measurement was
taken with the scaffold in `podvm-image`, which is where every arm of this
sweep put it so the arms are comparable. The `cc` check was read from the
workspace graph instead and is the same answer: no `cc` anywhere.

# T-0908: Sweep: digests, JSON, argument parsing, ELF

**Source:** `TOOL.md` section 3.5
**Category:** deps
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

Four small questions with one large answer among them. ⚠ `clap` is
large for what podvm needs from it.

## Premise

Read. `sha2`, `serde_json`, `clap` and `goblin` are the starting
points. podvm's parser has a table (T-0801) rather than a grammar,
and its ELF needs are `PT_INTERP` presence plus a Go build-marker
check (T-0706), which is a header walk.

## Approach

Measure each separately, because they are independent decisions
that a single "add the obvious four" would bundle.
For `clap`, measure it against a hand-rolled parser driven by the
section 6.8 table. For `goblin`, measure it against a program-header walk.

## Decision

Recommendation: `sha2` and `serde_json` yes, `clap` and `goblin`
measured first and probably no. `clap`'s help generation is the
part podvm would use least, because docker's help text is the
text to match rather than generate.

## Prove

`./experiments/110-bloat-delta.sh cli-json-elf` exits 0 and writes bloat-cli-json-elf.txt in `experiments/results/`

## Done

**Done 2026-09-08.** Measured as four areas rather than one, because the entry
says they are independent decisions that a single "add the obvious four" would
bundle. `experiments/results/bloat-digest.txt`, `bloat-json.txt`,
`bloat-argparse.txt` and `bloat-elf.txt`.

| candidate | crates | delta | ruling |
| --- | --- | --- | --- |
| `sha2` | 9 | +8,192 | ⭐ **lands** |
| `serde_json` + `serde` | 13 | +32,768 | ⭐ **lands** |
| `goblin` | 11 | +32,768 | ⛔ no |
| `clap` | 4 | **+159,744** | ⛔ no |

⭐ **`clap` is the finding the entry predicted and the number is worse than
expected.** 159,744 bytes is nineteen times `sha2` and five times `serde_json`,
for a parser podvm drives from a **table** ([T-0801](cli.md)) rather than a
grammar. The measurement was taken with `default-features = false` and only
`std`, `help`, `usage` and `error-context` enabled, so it is the small clap and
not the large one. ⚠ Its help generation is the part podvm would use least:
docker's help text is text to **match**, not to generate.

**`goblin` costs the same as `serde_json` and replaces far less.** podvm's ELF
needs are `PT_INTERP` presence and a Go build-marker check
([T-0706](interpose.md)), which are program-header walks of a few dozen lines
each. The scaffold confirmed it: `interp=None sections=25` on podvm's own
static-pie binary is one field and one count, from a crate that parses the whole
format.

# T-0909: Vendor the memfd and userland-exec rungs, and fix the fork's regression here

**Source:** `TOOL.md` section 3.5; [reference-map.md](reference-map.md)
**Category:** deps
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

These sit on a seam podvm will move, and one of them is a fork
maintained because the original is not. A registry dependency on an
unmaintained crate is a blocker waiting to happen, and "blocked on
upstream" is not an outcome this methodology has a place for.

## Premise

⭐ **Read at file and line, and it corrects the specification in two
places.**
1. `TOOL.md` section 3.5 calls `userland-execve` "the second fork to
   vendor". There is no such fork.
   `references/VHSgunzo__userland-execve/PROVENANCE.md` records the
   404 beside a reachable control, and
   `references/VHSgunzo__ulexec/tree/Cargo.toml:29` shows `ulexec`
   depending on the original crate, whose repository is
   `references/io12__userland-execve-rust`. Its licence is clean:
   `tree/LICENSE` present and `tree/Cargo.toml:8` says MIT.
2. The `memfd-exec` fork carries a regression against its own
   upstream, and both trees are in the corpus so it is a diff.
   `references/novafacing__memfd-exec/tree/src/executable.rs:546`
   passes `MemFdCreateFlag::MFD_CLOEXEC` unconditionally.
   `references/VHSgunzo__memfd-exec/tree/src/executable.rs:684-691`
   makes it conditional on `fn is_running_in_qemu() -> bool { true }`,
   a stub that always returns true, so `MFD_CLOEXEC` is **never**
   set and the memfd leaks across every later `execve`. It is
   marked `// TODO: add detect for qemu emulator`.
What the fork adds and is worth having:
`references/VHSgunzo__memfd-exec/tree/src/executable.rs:574-601`
`fallback_exec()`, the launch ladder as a library, and
`references/VHSgunzo__memfd-exec/tree/src/executable.rs:694-704`,
which checks `is_exe("/proc/self/fd/<mfd>")` before writing so a
non-executable memfd becomes `EACCES` there rather than a confusing
`fexecve` failure later.

## Approach

Vendor `io12/userland-execve-rust` whole: 512 lines across six
files, MIT, licence file present. Do **not** vendor either
`memfd-exec` until its licence resolves; `memfd_create` plus
`fexecve` is three syscalls and podvm declares them itself, with
the `is_exe` probe and the `MFD_CLOEXEC` flag both taken as
mechanisms rather than as code.
⚠ Carry the stack-size costing from
`references/io12__userland-execve-rust`'s tracker: issue #1 records
that the synthetic stack was 1 MB and GCC's `cc1plus` overflowed
it, fixed by raising it to 10 MB, because GCC normally raises its
own stack with `setrlimit()` and a synthetic stack does not honour
that. M5 builds a C toolchain project in ten distributions, so this
is on podvm's path. Its issue #5 is open: non-PIE ELF binaries
cannot be loaded by that rung at all.

## Decision

Vendor `userland-execve` and write podvm's own three-syscall memfd
path, rather than vendoring `memfd-exec` once its licence resolves.
The fork's value is two mechanisms and a ladder, all of which are
smaller re-implemented than carried, and carrying it would import a
regression this tree would then have to patch out
(the `MFD_CLOEXEC` stub above) for no gain.
Status note: **open.** The `blocked` label came off on 2026-09-11, and it never
fitted. ⛔ The `Decision` above already rules that neither
`memfd-exec` tree is vendored, whatever its licence resolves to, so
the licence is a fact this entry no longer needs. An entry blocked
on evidence for a path it has decided not to take is an entry that
blocks itself.
⚠ What remains is all doable now: vendor
`io12/userland-execve-rust` under
[`../docs/methodology/vendoring.md`](../docs/methodology/vendoring.md),
and write podvm's own `memfd_create` plus `fexecve` path with the
`is_exe` probe and `MFD_CLOEXEC` taken as mechanisms rather than as
code. ⚠ Carry the 10 MB synthetic-stack figure from the tracker:
M5 builds a C toolchain in ten distributions and `cc1plus`
overflowed 1 MB.
⛔ Nothing is opened on anybody's repository to unblock it. What
would clear it is a licence file appearing in either tree at a later
commit, checked at the next reconciliation.

## Prove

`test -f vendor/userland-execve/LICENSE && grep -q '^license = "MIT"' vendor/userland-execve/Cargo.toml && ./experiments/110-bloat-delta.sh memfd` exits 0

## Done

**Done 2026-09-22.** The `Prove` ran green in the lane: the two file legs
hold on this tree, and `110-bloat-delta.sh memfd` exits 0 with
`experiments/results/bloat-memfd.txt` committed. Five answers:

1. What it replaces. `src/memfd.rs` of `pod-enter` (PodUtils/podcrates): `MFD_CLOEXEC` as
   the unconditional base, `MFD_ALLOW_SEALING` with an `EINVAL` fallback to
   the base, the `has_shebang` router predicate, the `is_executable` probe
   (mode bits plus `faccessat` `X_OK`), and `memfd_create`, with four unit
   tests watched fail before the implementation and pass after. Beside it,
   `faccessat` joins the `*at` wrappers in `pod_hostprobe::sys`
   with `SYS_FACCESSAT` and `X_OK`. The `fexecve` call itself is not here:
   it takes the argv and env arrays, and it belongs to the ladder that owns
   them ([T-1003](packaging.md)). Vendored whole beside it:
   `vendor/userland-execve` is `io12/userland-execve-rust` at `02ef0e0`,
   six source files plus `LICENSE`, `Cargo.toml` and `README.md`,
   byte-identical to the corpus tree (`Cargo.lock` and `.gitignore` left
   out). It is not compiled: nothing depends on it yet.
2. What it costs. The committed reading is total 2757488 with 97
   third-party crates, the scaffold control answering
   (`wrote=10 exe=true script=true cloexec=0x1`). This change's own cost is
   a subtraction between two lane runs minutes apart on the same image:
   the scaffold-reached tree reads total 2757488 with the control
   answering, and the same tree with the scaffold removed re-ran exit 0
   logging the same delta (2261304 against the same baseline), which is
   the same total to the byte, so the reached
   memfd path costs **0 bytes, below the instrument's resolution**, with
   the control answering. That is the same ruling shape as [T-0901](#t-0901-sweep-syscalls).
   No new third-party crate: the path uses only the taken `syscalls` and
   `linux-raw-sys` pins.
3. Does it pull C. No. The path issues raw syscalls through podvm's own
   trap. The vendored tree names `goblin` 0.8 and `nix` 0.27 in its
   `Cargo.toml`; the pins are carried, never built. Wiring it ([T-1003](packaging.md))
   first patches both out: `goblin` is refused by [T-0908](#t-0908-sweep-digests-json-argument-parsing-elf)
   and the program-header walk it rules replaces it, and the `sys` module
   here replaces `nix`.
4. Maintained and licence. `io12/userland-execve-rust` is MIT with the
   licence file present ([reference-map.md](reference-map.md) row). Niche
   and on a seam podvm will move, so it vendors. `memfd-ng` 0.1.1 is 0BSD
   and the operator's own; read at source, it sets `MFD_CLOEXEC`
   unconditionally (`tree/src/sys.rs:141-149`) and carries the tmpfs
   fallback this entry takes as mechanisms, not code. Neither `memfd-exec`
   tree is vendored, per the `Decision`.
5. Vendor or registry. Vendor `userland-execve` whole, and the three-syscall
   memfd path is podvm's own. Registry: nothing new.

⚠ The 10 MB synthetic-stack figure rides in the vendored file
(`vendor/userland-execve/src/stack.rs:152`) unchanged, with the tracker's
`cc1plus` reason beside it in the `Approach`. [T-1003](packaging.md) owns
the ladder review that decides whether it stays.

⭐ The retire check is a command, not a judgement: `diff -r
references/io12__userland-execve-rust/tree/src vendor/userland-execve/src`
plus `cmp` of `LICENSE`, `Cargo.toml` and `README.md` against the same
tree. All seven read identical today. A future upstream release retires no
patch on its own; reconcile it by reading per
[`../docs/methodology/vendoring.md`](../docs/methodology/vendoring.md).

# T-0910: The `cargo bloat` baseline, committed, and checked at the gate

**Source:** `TOOL.md` section 3.5; `docs/methodology/experiments.md`
**Category:** deps
**Milestone:** none
**Priority:** P0
**Effort:** S
**Status:** done

## Problem

⛔ A dependency that lands without a before-and-after number has not
landed. Without a committed baseline there is no "before".

## Premise

Measured, for the empty skeleton, on this host: the release binary
is 389,656 bytes with no dependencies at all. That is the baseline
every delta below is measured against, and it is quoted here as one
machine on one day, as
`docs/conventions/prose.md:1-20` requires.

## Approach

`experiments/110-bloat-delta.sh <area>` takes the current binary
size and the `cargo bloat` breakdown, with and without the
dependency under test, and writes both to
`experiments/results/bloat-<area>.txt`. It prints its conditions and
exits 0, 1 or 2 per the convention.
⭐ Wire the total into the gate as a ceiling, so a dependency that
lands quietly fails CI rather than being noticed at release.

## Decision

A ceiling on the total, not on the delta. A delta ceiling permits
an unbounded number of small dependencies, which is how a binary
gets large without any single decision being wrong.

## Prove

`./experiments/110-bloat-delta.sh baseline` exits 0, `./target/release/podvm-gate` exits 0, and `./target/release/podvm-plant` reports cases 17a, 17b and 17c caught

## Done

**Done 2026-09-08.** The `Prove` commands were run and exit 0. The reading is
`experiments/results/bloat-baseline.txt`: **496,184 bytes and zero third-party
crates**, against 389,656 for the empty skeleton of T-1100. M0's probe is the
whole of the difference and it took no dependency, which is the measurement
[T-0901](#t-0901-sweep-syscalls) asked for before a syscall crate is considered.

⚠ **The ceiling moved house rather than moving.** Its value is unchanged; where
it lives is not. It was a bare literal in the gate workflow with nothing behind
it, and the same number was quoted in this entry's own `Prove`. It now lives in
`CEILING_BYTES` in `experiments/110-bloat-delta.sh`, the workflow calls that
script, and check 17 of `crates/podvm-gate/src/main.rs` refuses a tree where any other
file this project wrote names the number. ⭐ That check fired on the first run,
against the sentence you are reading, which is why neither it nor the `Prove`
above spells the number out: under the check they were the second and third
copies.

⚠ The `cargo bloat` breakdown is taken from a **second build of the same
profile with `strip` turned off**, into its own target directory, because
`strip = "symbols"` leaves cargo-bloat nothing to read. Its proportions are the
artefact's; its absolute sizes are not, and the file says so. Where
`cargo-bloat` is not installed the script exits 2 and records that the
breakdown was not taken, because a skip is not a pass.

**Amended (2026-11-18), the ceiling raised again.** The ceiling moves from 8 500 000 to 9 000 000 bytes (call C24, `docs/decisions.md`): 8 489 016 bytes at `566f833` (run 44275525277), 8 525 880 bytes at `9f714c7` (run 44298963183), for the asks of podrunner and podcrates `v0.71.0`.

**Amended (2026-11-23), the ceiling raised a third time.** The ceiling moves from 9 000 000 to 9 500 000 bytes (call C29, `docs/decisions.md`): 8 980 664 bytes at `ed4c530` on the cloud host, and about 9 022 000 bytes (an estimate) with the take of podcrates `v0.81.0` and the fixes of OQ-05 to OQ-11 of the sixth outside pass.

**Amended (2026-12-08), the ceiling raised a fifth time.** The ceiling moves from 9 800 000 to 10 100 000 bytes (call C37, `docs/decisions.md`). The take of podcrates `v0.90.0` (T-2276) adds 122 880 bytes on the cloud host (9 464 472 bytes at `f74d200f`, 9 587 352 with the take); the last green gate before it (run 47974724594) measured 9 706 136 bytes, so the take is about 29 000 bytes over the old ceiling in CI (an estimate).

**Amended (2026-12-09), the ceiling raised a sixth time.** The ceiling moves from 10 100 000 to 10 250 000 bytes (call C38, `docs/decisions.md`). Gate run 48311079017 of `61d8704` measured 10 103 544 bytes in CI; the growth of the day is the take of podcrates `v0.91.0` (T-2297) and five fixes (T-2262, T-2289, T-2294, T-2296, T-2302). The cut of `pod-services` waits for podcrates `v0.92.0` (#745).

**Amended (2026-12-09), two cuts with no change of behaviour.** Measured on
the cloud host at `4c70aa8` (0.2.0-beta.44), with the three interposer
objects embedded as the gate embeds them: 10 140 472 bytes. CI measured
about 10 140 000 bytes at `4257b58`.

| Cut | Bytes |
| --- | --- |
| `.cargo/config.toml`: `-z pack-relative-relocs` on `x86_64-unknown-linux-musl`. The 22 366 relocations of the static PIE are all `R_X86_64_RELATIVE`; `.rela.dyn` (536 784 bytes) becomes DT_RELR (9 456 bytes). The start code of musl applies DT_RELR, and the binary stays a PIE with ASLR and no PT_INTERP. | -528 312 |
| `podvm_dispatch::state::VOLS`: the descriptor of a volume is kept as the descriptor plus one (`state::Fd`), so the array has no byte that is not zero. It moves from `.data` to `.bss`. A table test pins the -1 before a set and each value at the edges of `i64`. | -131 584 |

The result is 9 480 576 bytes (-659 896), with 769 424 bytes of headroom
on the cloud host. The other six release arches take no flag: measured
2026-12-09 (rustc 1.99.1, self-contained musl, `rust-lld` as linker for
five of them, the host `cc` for `i686`), the release `podvm` of
`aarch64`, `riscv64gc`, `loongarch64`, `armv7`, `powerpc64le` and `i686`
is `ET_EXEC`, a static non-PIE with no PT_INTERP, so it has no relative
relocations to pack (a build with the flag gave the same `ET_EXEC`, no
`DT_RELR`, no saving; 7 608 088, 7 315 040, 8 855 200, 7 647 960,
9 146 792 and 8 240 752 bytes). `.cargo/config.toml` says so. A target
takes the flag only after `readelf -h` of its `podvm` reads `DYN`. Measured and not taken,
because each one changes more than the size:
`-C force-unwind-tables=no` (no change: the precompiled `std` keeps its
tables, and `RUST_BACKTRACE` is a documented path of the panic hook);
`rust-lld` with `--icf=all` (-140 568 more, but it changes the linker that
CI uses for `x86_64` and merges functions whose addresses can be
compared). The candidates of the code: 21 instances of the stable sort in
the crates of podvm (about 76 000 bytes, an estimate; `sort_unstable` gives
the same order only where equal keys are equal elements), and in podcrates
the two `curve25519-dalek` (4 and 5) of `pod-identity` and the two
instances of `pod_extract::flatten::layers_newest_first` (13 000 bytes
each). [T-2203](#t-2203-link-only-the-services-of-pod-services-that-podvm-reads)
stays the largest cut.

**Amended (2026-12-03), the ceiling raised a fourth time.** The ceiling moves from 9 500 000 to 9 800 000 bytes (call C33, `docs/decisions.md`). The gate of `d5939f93` (run 47179728441) measured 9 697 816 bytes, against 9 468 440 at `8038b168` before the take of podcrates `v0.88.0` (T-2200). On the cloud host the take adds 196 608 bytes: `.text` +39 360, `.data.rel.ro` +70 288 (the tables `pod_services::builtin::S*` hold 70 216), `.rela.dyn` +42 312, `.rodata` +40 960. `pod_services::get` links each of the 96 built-in services, and podvm reads 7: the other 89 cost 569 344 bytes (a local copy of `pod-services` with the 7 only measured 9 124 376 bytes against 9 693 720). The cut needs podcrates; [T-2203](#t-2203-link-only-the-services-of-pod-services-that-podvm-reads) asks for it and lowers the ceiling after the take. At `e89b2abf` (the take of `pod_guest::{ext4,qcow2,modloop}`) the gate measured 9 722 392 bytes (run 47222367630), and the cloud host measured 9 718 296 with this ceiling: 77 608 bytes of headroom in CI.

**Amended (2026-12-04), one xz stream holds the interposers.** The gate of
`7102b92d` (run 47249587552) and of the commit before it (run 47244723191)
measured 9 853 592 bytes, over the ceiling. The cloud host measured
9 198 232 bytes at the same commit. That build had no interposer objects,
so `build.rs` embedded three empty placeholders. The gate runs
`podvm-interpose-build` first and embeds three objects of 448 344 to 471 632
bytes, as three gzip members of 652 657 bytes in total. The toolchain is the
same on the two hosts (rustc 1.99.1, zig 0.16.0, the same `Cargo.lock`).
A worktree inside the checkout (the worktrees of a lead) could not build the objects: cargo
found the `Cargo.toml` of the outer checkout and refused the build.
`crates/podvm-interpose/Cargo.toml` now has its own `[workspace]` table.
With the objects, the cloud host measured 9 849 496 bytes at `3af6260a`,
4 096 bytes below the gate. `podvm-size` now gives the count of embedded
objects (`embedded N of 3`) and a warning line when one is absent.
Since `e89b2abf` (9 722 392 bytes in CI, run 47222367630) the binary grew
by 131 200 bytes, on the gate and on the cloud host without objects
(9 067 032 to 9 198 232). `cargo bloat --crates` gives `pod_gotmpl`
+40 243 (the `--format` templates, T-2087), `pod_release` +20 992,
`libbz2_rs_sys` +15 462 and `xz4rust` +6 758 (the pinned fetch of runsc and
Node.js, T-2009, T-2119), and `std` +10 342. The sections give `.text`
+99 056, `.eh_frame` +14 920, `.rodata` +10 304, `.rela.dyn` +6 192 and
`.data.rel.ro` +4 600; the rest is the code of podvm for the podos kernels,
the terminal and the guest writers (an estimate). The cut: the three objects
hold mostly the same code, and the 32 KiB window of gzip cannot see that.
`build.rs` now writes one xz stream (LZMA2, preset 6, a dictionary of the
size of the run, CRC64) of the present objects with the build dependency
`lzma-rust2`: 239 552 bytes. The binary decodes the stream once with
`xz4rust`, which it links already, and slices each object by the sizes of
`build.rs`. A table test pins the exact size, a short and a long stream, a
damaged check and a byte after the end. The digests of `version --verbose`
do not change. The cloud host measured 9 439 736 bytes (-409 760, headroom
360 264, `110-bloat-delta.sh ci` exit 0, `embedded 3 of 3`). The gate is
expected at about 9 443 832 bytes, the cloud host plus 4 096 (an estimate).
[T-2203](#t-2203-link-only-the-services-of-pod-services-that-podvm-reads)
stays the next cut (569 344 bytes).

**Amended (2026-11-16), the ceiling raised.** The ceiling moves from 8 000 000 to 8 500 000 bytes (call C23, `docs/decisions.md`). The gate of `88a04a60` (run 43830360668) measured 8 140 824 bytes on podcrates `v0.61.0`, against 7 542 776 bytes on `71099545` (`v0.59.0`, run 43821923369): +598 048 bytes, and 263 third-party crates against 222. The delta is the network labs of `pod-lab` (podcrates `v0.60.0`): `rcgen` for the certificates of the stand-in proxies, `pod-tls` with its features `pure` and `rsa` (`rsa`, `num-bigint-dig`, `p384`), and the TLS server side of rustls. podvm keeps them: `podvm lab` runs the profiles of `pod-lab`, and T-1924 takes the way out of a network class.

# T-0911: The syscall table and the kernel structs come from a crate, per architecture

**Source:** Found by the operator on 2026-09-09, reading `pod_hostprobe::sys`
**Category:** deps
**Milestone:** none
**Priority:** P0
**Effort:** M
**Status:** done

## Problem

⛔ **podvm was a single-architecture runtime because of a table
somebody typed.** `pod_hostprobe::sys` declared 46
x86_64 syscall numbers and a `#[repr(C)] struct stat` by hand, and
opened with a `compile_error!` for every other architecture. The
`compile_error!` was the right call given the table, a wrong
number is a verdict reported for a syscall nobody named, but the
table was the wrong thing to have. docker and podman run every
architecture Linux ships; podvm refused to compile for seven of
them.

## Premise

⭐ **Measured on 2026-09-09, and the premise it overturns is
[T-0901](#t-0901-sweep-syscalls)'s.** T-0901 ruled `libc` and
`rustix` out at a delta below the instrument's resolution, on the
grounds that the probe set is hand-declared and needs no crate.
What that ruling priced was the bytes. What it did not price was
the cost of hand-declaring, which is one architecture.

⚠ The requirement T-0901 was protecting is real and survives:
[probe.md](probe.md) T-0101 needs **the kernel's** errno, not a
libc wrapper's, because glibc's `setuid(3)` runs an id-change dance
and returns the library's answer. `syscalls::raw` is not a libc
wrapper: it issues the instruction and returns the raw value, so
nothing passes through `errno`'s thread-local. The rule is kept and
the table is gone.

| | |
| --- | --- |
| architectures that compiled the workspace, before | **1** |
| after | **6**, and one named blocker |
| shipping binary, x86_64, before | 2,282,224 bytes |
| after | **2,282,352 bytes**, +128 |

⭐ **The size question answered itself.** The operator ruled that
features outrank bytes here, and the trade did not have to be made:
both crates are `const` tables and inlined assembly, so `+128 bytes`
buys six architectures. ⚠ `+128` is one build on one host and is
below anything this instrument resolves; it is quoted as the
reading it is and not as a law.

## Approach

`syscalls` for the numbers and the trap, `linux-raw-sys` for the
kernel structs. Both `default-features = false`, both `no_std`,
neither pulling a libc.
⛔ **What replaced the transcription risk rather than removing it.**
A name a kernel does not define is a **compile error**, never a
wrong number: `Sysno` has no such variant. Three cfg lists remain
and each is a claim about the kernel that the compiler checks:
1. the `asm-generic/unistd.h` architectures, which have no `open`,
   `stat`, `mkdir`, `unlink`, `chown`, `lchown`, `readlink`,
   `mknod` or `dup2`;
2. the three names one syscall has, `newfstatat`, `fstatat` and
   `fstatat64`, **paired with the struct each writes**, because on
   a 32-bit architecture `fstatat64` writes `struct stat64` and
   taking it with `struct stat`'s buffer is a kernel write of the
   wrong shape into a right-sized hole;
3. nothing else.
Every path-taking **utility** routes through the `*at` form on every
architecture, which is what `open(path)` means anyway and removes
nine per-architecture cases. ⛔ The three calls where the entry
point **is** the measurement, `chown`, `lchown`, `mknod`, keep
their identity in `sys::Entry`, and on an architecture that has
only `fchownat` the row prints `fchownat`. A probe that calls one
syscall and names another is the dishonesty the probe set exists to
refuse.

## Decision

Take the crates. ⚠ **`syscalls` 0.8.1 gates powerpc, s390x and mips
behind `asm_experimental_arch`, and that gate is stale**: clause 3
of `experiments/260-multiarch.sh` compiles powerpc64 inline
assembly on stable rustc 1.98.1 and it succeeds. So
`powerpc64le-unknown-linux-musl` does not build, for a reason that
is not a rustc limit and is not podvm's code.
⛔ It is **not closed as somebody else's problem**
(`AGENTS.md` absolute 5). It stays named in clause 2 of that
script, which goes **red** the day it starts building, and either of
two things clears it: a `syscalls` release dropping the gate, or
podvm taking the numbers from `linux-raw-sys`, which carries
`__NR_*` for every architecture with no gate at all, and carrying
its own six-line trap for those two. The second is entirely within
this tree and is why the first is not a dependency on anyone.
⚠ `AGENTS.md` absolute 2 says a defect in vendored code is
fixed here. This crate is a registry dependency and not vendored,
so the fix that applies is the second option, and it is recorded
rather than taken because six architectures ship today without it.

## Prove

`./experiments/260-multiarch.sh` exits 0, and `cargo check --workspace --target aarch64-unknown-linux-musl` exits 0

## Done

**Done 2026-09-09.** `experiments/260-multiarch.sh` exits 0 and
`experiments/results/multiarch.txt` is its reading.

⭐ **podvm does not merely compile for aarch64, it runs there**, and clause 4
drives `podvm probe` under `qemu-aarch64` and reads back a rung, an identity
block and free-space rows. ⛔ **And clause 4 is a warning rather than a win.**
A probe run under `qemu-user` measures **QEMU**: it answers `EINVAL` to
`clone(CLONE_NEWNS)`, `ENOSYS` to `fsmount`, and reports `Seccomp: 0` whatever
the host is under. The rung it prints is the emulator's and podvm may not
report it as the machine's. That is the same mistake as the reconstruction's
`/dev` answering out of the mount table the question doubts, and it matters more
here: a foreign-architecture container runs its payload under exactly this
emulator, so [enter.md](enter.md) T-0506 owns saying so at runtime.

⭐ **What clause 4 does prove** is the part that could have been silently wrong:
the numbers, the struct layouts and the trap are right for aarch64. A `statfs`
layout off by one field gives garbage block counts, and the rows are sane.

⚠ **One trap cost the session real time and is written into clause 5 so it
cannot cost another.** A `binfmt_misc` magic emitted as **raw bytes** is
truncated by the kernel's parser at the first NUL, leaving a 7-byte magic that
matches **every** 64-bit ELF. Every native binary on the machine is then routed
to the aarch64 interpreter and dies with `ELOOP`, including the shell needed to
undo it. The registration string is written with backslash escapes the **kernel**
parses, and clause 5 reads the magic back and refuses to run a payload unless it
is the full 40 hex characters.

⭐ **2026-09-09, the operator pointed at
`pkgforge-dev/docker-archlinux:.github/workflows/build-deploy.yml`, line 226
onwards, as bearing on the `powerpc64le` blocker. It bears on a DIFFERENT
blocker, and saying which is the finding.**

| axis | what stops podvm | what the workflow is about |
| --- | --- | --- |
| **compile** | `syscalls` 0.8.1 gates powerpc, s390x and mips behind `asm_experimental_arch`, so `cargo check --target powerpc64le-unknown-linux-musl` dies with `error[E0554]: #![feature] may not be used on the stable release channel` | nothing |
| **run** | nothing yet, because nothing builds | `docker/setup-qemu-action` ships nine emulators and `qemu-ppc`/`qemu-ppc64` are not among them, so a big-endian PowerPC image has no interpreter unless one is registered by hand |

⛔ **And the compile blocker was already measured NOT to be a rustc limit.**
Clause 3 of `experiments/260-multiarch.sh` asks rustc directly rather than
believing the cfg, and `experiments/results/multiarch.txt` records the answer:
powerpc64 inline assembly **compiles on stable rustc 1.98.1**. So the gate is
the crate's and it is stale, which means podvm can clear it without waiting for
anybody: take the numbers from `linux-raw-sys` and carry its own trap for these
two architectures. [T-0912](deps.md) is that work.

⭐ **What the workflow does contribute is the runtime half, and it corroborates
podvm's design rather than changing it.** It registers `qemu-ppc` through
`multiarch/qemu-user-static --reset -p yes`, asserts the registration took by
reading `/proc/sys/fs/binfmt_misc/<handler>` back, and checks the `F` flag,
because without it the kernel opens the interpreter inside the container's own
filesystem. ⚠ That is the same three things `pod_hostprobe::binfmt`
reads and the same reason `experiments/260-multiarch.sh` reads its magic back
before proceeding. podvm's answer on a machine with no such registration is
already the right one: refuse by name, with the ELF machine it looked for.

# T-0912: The powerpc gate is the crate's and it is stale, so podvm can clear it

**Source:** Measured by `experiments/260-multiarch.sh` clause 3 on 2026-09-09, and raised again by the operator on the same day
**Category:** deps
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

`powerpc64le` is the one architecture the workspace does not build
for, and [T-0911](deps.md) records it as blocked on `syscalls`
0.8.1's `asm_experimental_arch` gate. A blocker nobody can clear is
a fact; this one can be cleared here.

## Premise

⭐ **Measured, and the measurement is why this is an entry rather
than a wish.** Clause 3 of `experiments/260-multiarch.sh` compiles
powerpc64 inline assembly against the real rustc rather than
believing the crate's cfg, and
`experiments/results/multiarch.txt` records that it **compiles on
stable rustc 1.98.1**. The gate is therefore the crate's and not
the compiler's.
⚠ Clause 2 of the same script goes **red** the day `powerpc64le`
starts building, which is the point: it is how this project finds
out rather than a failure to suppress.
⚠ The runtime half is separate and is not this entry: an emulator
for big-endian PowerPC is absent from `docker/setup-qemu-action`,
which [T-0911](deps.md) now records.

## Approach

Take the syscall numbers for powerpc64, s390x and mips from
`linux-raw-sys`, which podvm already depends on for the kernel
structs, and carry podvm's own trap for those architectures in
`pod_hostprobe::sys` beside the ones it already has.
⛔ Not a fork of `syscalls` and not a patch to it in this tree: the
numbers are already available from a crate podvm takes, and one
more source of them is one more place for them to disagree.
⚠ Then flip clause 2's expectation in the same change, because a
clause asserting a blocker that has been cleared is a check that
fires on the truth.

## Decision

Clear it here rather than wait for a `syscalls` release. Waiting is
a dependency on somebody else's schedule for a value this project
has already measured, and `AGENTS.md` absolute 5 is that a
blocked entry names what would clear it.

## Prove

`./experiments/260-multiarch.sh` reports 7 architectures checking the workspace and 0 blocked, and clause 3 says the gate was the crate's

## Done

**Done 2026-09-09, and the Prove's number was low: it says seven architectures
and the reading is EIGHT.**

⭐ **What was in the way was a CRATE-LEVEL attribute, which is why no `#[cfg]`
inside podvm could route around it.** `syscalls` 0.8.1 carries
`#![feature(asm_experimental_arch)]` for `mips`, `mips64`, `s390x`, `powerpc`
and `powerpc64`, so the whole crate refuses to compile for those targets on
stable however podvm uses it. The dependency is therefore **target-gated in
`crates/podvm-probe/Cargo.toml`**, with the cfg list copied from the crate's
own: a superset would drop `syscalls` where it works, a subset would leave the
build broken where it does not.

On those five, `pod_hostprobe::sys` takes every number from
`linux-raw-sys`, which podvm already depends on for the kernel structs. ⚠ Both
spellings are on one line -- `nr!(openat, __NR_openat)` -- so a reader can check
the pair and a rename cannot silently take a different number on one
architecture.

⭐ **The trap is podvm's own for two of the five, and one of them is
EXECUTED.** `experiments/260-multiarch.sh` clause 7 builds for
`powerpc64le-unknown-linux-musl` and runs the result under
`qemu-ppc64le-static`:

```
  binary          ELF 64-bit LSB executable, 64-bit PowerPC ...
  version         podvm 0.1.0             rc=0
  reads its own   ELF machine 0x15   (0x15 is PowerPC64)
  probe --json parses and carries a rung: rc=0
```

⛔ That assertion is not decoration. `ELF machine 0x15` is a value the binary can
only produce by opening and reading its own header **through the trap this entry
wrote**, and powerpc's error convention is not x86_64's: it returns a POSITIVE
errno in `r3` and sets `CR0.SO`, so a trap that compiled and ignored that would
read every failure as a huge success. The `neg` under `bns` is what makes
`split`'s `-4095..=-1` window mean the same thing on both.

⚠ **`s390x` is CHECKED and not RUN, and the reason is recorded rather than
smoothed over**: rustup has no prebuilt `s390x-unknown-linux-musl` std, so there
is no static binary to hand `qemu-s390x-static`, and the gnu triple would need a
glibc sysroot. Its trap is written from the kernel's own convention -- r1 the
number, r2 through r7 the arguments, `svc 0`, `-errno` back in r2 -- and is
compiled, not executed. One prebuilt std or a sysroot would clear it.

⛔ **`mips`, `mips64` and 32-bit `powerpc` are REFUSED AT COMPILE TIME with a
message naming what is missing**, rather than given a convention nobody has run.
o32 passes arguments five and six on the caller's stack, which `options(nostack)`
forbids and which a wrong frame layout gets wrong silently. ⚠ `qemu-mips-static`
IS installed here, so what would clear it is a clause in `260-multiarch.sh` that
builds for a mips target and RUNS the binary -- the same bar powerpc64 cleared.

Prove, run 2026-09-09:

```
$ ./experiments/260-multiarch.sh
  == 1. every claimed architecture compiles the whole workspace
    ok  x86_64  aarch64  riscv64gc  loongarch64  armv7  i686
    ok  powerpc64le-unknown-linux-musl
    ok  s390x-unknown-linux-gnu
  == 2. the architectures that do NOT build, and exactly why
    none.
  == 7. podvm's OWN syscall trap, executed rather than only compiled
    reads its own ELF machine 0x15
  exit 2, because binfmt_misc is not mounted on this host and clause 5
  therefore could not run. ⛔ Not a failure: it is the third state.
```

# T-1316: The committed lock matches the manifests, so a clean build leaves a clean tree

**Source:** issue 11, client beta testing 2026-09-22 (every fresh build
  dirties `Cargo.lock` and the binary self-reports `-dirty`);
  `Cargo.lock`, `crates/podvm/Cargo.toml`,
  `crates/podvm-image/Cargo.toml`
**Category:** deps
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

The committed lock is stale against the committed manifests
(`podvm` declares `sha2` under `[build-dependencies]`
(T-1004), `podvm-image` declares `base64`, neither in the
lock's lists; last lock commit 2026-09-11), and this
session's T-1315 adds a third stale edge (`podvm-extract`
declares `sha2`), so the first build on a pristine clone
rewrites the lock, `build.rs` sees a dirty tree, and the
binary records `-dirty`. Every released beta asset carries
the suffix for no reason.

## Premise

Measured by the reporter on a pristine clone at the release
commit and confirmed on this tree: the two crates' lock
lists lack the two declared dependencies.

## Approach

Refresh the lock (`cargo check`, then commit the lock) in
its own change, no manifest edits. Out of scope: whether
`build.rs` should distinguish cargo-caused dirt from
hand-edited dirt (recorded as future work in the entry if
wanted, not done here).

## Decision

Lock refresh only. The `-dirty` semantics question is real
but widens the unit past one file.

## Prove

Clone pristine, `cargo build --release`, `git status
--porcelain` prints nothing and `podvm version --verbose`
reports the bare commit. Close issue 11 with a comment
showing the clean-tree build and the lock diff as the guard
(a stale lock can no longer hide: any future manifest edit
without its lock shows the same way).

## Done

**Done 2026-09-23.** Lock refresh only, as decided: three missing edges,
no manifest edits, no version moves (`podvm-image` -> `base64`,
`podvm` -> `sha2` as a `[build-dependencies]` entry,
`podvm-extract` -> `sha2`, the last new with this session's T-1315).
The entry premise stands corrected in place on those two points; the
`webpki-roots` the report implied was missing was already listed, so no
edge was added for it. The refresh ran through `cargo metadata --offline`
(resolution only, no compile: the lock carries edges, and the three added
lines are dependency edges, not versions). Proved at the lock commit
(`fd9ee37`) in the lane
(`rust:1.98.1-bookworm` through host podman 6.1.2): pristine clone,
`cargo build --release`, `git status --porcelain` prints nothing, and
`podvm version --verbose` reports the bare commit with no `-dirty`
suffix. The guard that stops recurrence is the same mechanism that
reported the defect: a future manifest edit without its lock dirties the
tree on the next build and the binary self-reports `-dirty` again.

# T-1562: Port `experiments/110-bloat-delta.sh` to `podvm-size`

**Source:** `refactor/06-entries/T-R005.md`; `TODO/INDEX.md:52`;
  `experiments/110-bloat-delta.sh`; `TODO/deps.md` T-0910
**Category:** deps
**Milestone:** none
**Priority:** P0
**Effort:** M
**Status:** done

## Problem

The artefact measurement is shell. It is the `deps`
category's ceiling instrument, and it moves into the
`podvm-release` crate. Three readers pin its path: the gate
workflow runs it, the record gate reads the ceiling out of
it, and the plant harness reads the digits. The waves cannot
move the readers without the file.

## Premise

The ceiling keeps its one home in the shell stub
(`CEILING_BYTES=<n>`), and the binary reads it at runtime:
the gate refuses the digits anywhere else (D-1 option c). The
scaffold control, the zero-delta refusal, and the shipping
profile stay as written.

## Approach

Port the measurement to binary `podvm-size` with no
dependencies. Keep the experiment path as a declaration stub
that execs the binary, so the gate job, the gate check, and
the plant harness move nothing.

## Decision

The stub declares; the binary measures. The `ci` area keeps
its meaning: measured, never asserted; the ceiling is the
gate.

## Prove

`cargo test -p podvm-release` green in the lane; the gate's
`ci` area still runs through the stub;
`./target/release/podvm-gate` exits 0.

## Done

**Done 2026-10-01.** Binary `podvm-size` measures in the
`podvm-release` crate, which it needs no dependencies for; the
experiment path stays as a declaration stub that execs the binary (D-1
option c, D-2 hoist honoured: the stub never moves). Lane proof
([release-crate-proof](../experiments/results/release-crate-proof.txt),
section 9): the workspace release build exits 0 and `podvm-size ci`
through the stub exits 0 with `total_bytes 3277880` under the declared
ceiling. The record gate exits 0 on the landed tree.

# T-1624: Record the 265-row parity figure and the four stale values the tree carries

**Source:** `refactor/recon-c.md:171`;
  `refactor/06-entries/PLAN.md:190-194`
**Category:** deps
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

The parity table has one row count and this tree carries
four values for it. A reader cannot tell which is current
and one of the four is labelled CURRENT while being wrong.

## Premise

265 is the source value. 220 and 164 are historical
readings, and 160 is a fourth. A count of 267 counted
`struct Row` and `impl Row` rather than the table's rows.

## Approach

Record 265 once, beside the other three and the reason
each is what it is, so the four stop being four answers to
one question. Check the current value in the source before
writing it.

## Decision

One page carries the figure and names the other three as
historical. Four pages each asserting a number is the defect.

## Prove

`grep -n "265" TODO/deps.md` names the parity figure once
with the three stale values beside it.

## Correction

**Recorded 2026-10-02.** One figure answers one question: how many rows
`TABLE` holds. The source reads **265**, and the plan carries the same
figure with the same range (`refactor/06-entries/PLAN.md:190`). Measured
on this tree: `TABLE` opens at `crates/podvm/src/parity.rs:119`
and closes at line 537 at `c36e0db672d2`, and 265 `Row {` literals lie between them.

The three other values are readings, not sources, and each says when it
was taken:

| Value | Where | What it is |
| --- | --- | --- |
| 265 | `crates/podvm/src/parity.rs:119-424` | the source count, current |
| 220 | `TODO/cli.md:183` | T-0801's 2026-09-25 reading |
| 164 | `experiments/results/parity-drive.txt:7` | the 2026-09-22 drive |
| 160 | `TODO/cli.md:812` | T-0808's 2026-09-21 reading |

⚠ A count of 267 is not a fourth reading. `grep -c 'Row {'` over the
whole file returns 267 because `pub struct Row` at `:58` and `impl Row`
at `:65` both match. Neither is a table row.

The live page is `TODO/cli.md:109`, which reads 265 and labels itself
CURRENT. It carries the current value and does not need this entry; the
three historical rows name it rather than assert a number, so the table
has one cell that answers and three that do not compete with it.

## Done

**Done 2026-10-02.** The 265-row figure is recorded once, with the three
other values named as dated readings beside it: 220 from `TODO/cli.md:183`,
164 from `experiments/results/parity-drive.txt:7`, and 160 from
`TODO/cli.md:812`. The value is re-derived on this tree rather than copied:
`TABLE` runs from `crates/podvm/src/parity.rs:119` to `:424` and holds
265 `Row {` literals inside that range. A fourth figure, 267, is recorded as
a whole-file artefact, because `pub struct Row` at `:58` and `impl Row` at
`:65` both match the same grep; the whole-file count is 267. The Prove grep
`grep -n "265" TODO/deps.md` matches, and each of its lines is either this
entry or the record it wrote.

# T-1633: Record the 13-versus-3 `plant.sh` `Prove` discrepancy and which count is right

**Source:** `refactor/recon-c.md:180`;
  `refactor/06-entries/PLAN.md:178-184`
**Category:** deps
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

Two documents give two counts for the same set of proof
lines, and a third says the count is wrong twice. Neither
figure has been re-derived, so a repair set built on either
is the wrong size.

## Premise

The larger figure was verified twice and the correction is
itself recorded: the lines sit in two files, not three, and
one named file contributes none. The smaller figure has no
stated derivation.

## Approach

Re-derive the count over the current tree and record the
count and its derivation together. The historical figure
stays named as historical.

## Decision

Re-derive before recording. A correction that carries the
error forward under a new number is not a correction.

## Prove

`grep -n "plant.sh" TODO/deps.md` names the current count
and the command that derives it.

## Correction

**Recorded 2026-10-02.** Re-derived over this tree, and the current
count is **0**. The historical figure is **13**, from
`refactor/recon-c.md:523` and `refactor/06-entries/PLAN.md:180-182`.

The plan's own command, run here, returns nothing and exits 1:

```sh
grep -rn 'scripts/plant.sh' TODO/*.md | grep -c 'Prove'   ->  0
```

The reason is not that the record lost the lines. The old plant harness
was ported to the binary `podvm-plant`
(`crates/podvm-gate/src/plant.rs:3`), and every mention of the retired
harness under `TODO/` carries the correction `(now \`podvm-plant\`)` or is
itself the new spelling. Outside this entry, no line under `TODO/`
names the retired harness without that correction, and none leaves a
bare backticked citation. The repair set the plan asked for has
therefore already been carried, and the `grep` its figure came from
now reads the finished state as an absence.

Derivation over the current tree, independent of the path spelling:

```sh
awk '/^### T-[0-9]+/ { id = $2; p = 0; next }
     /^[A-Z][A-Za-z-]*:/ { p = ($0 ~ /^Prove:/); next }
     /^$/ { p = 0; next }
     /^\*\*/ { p = 0; next }
     p && ($0 ~ /podvm-plant/ || $0 ~ /plant\.sh/) { print id " " FILENAME }' \
    TODO/*.md
```

It prints four entries, all in `TODO/gate.md`: T-1207, T-1338, T-1341
and T-1343. So 4 `Prove` clauses drive the plant harness on this tree,
and each already names the binary or carries the correction beside the
old path. Nothing is left to repoint.

The historical 13 and its 12 + 1 + 0 breakdown stand as historical.
They were measured against the pre-port tree, where
`refactor/06-entries/T-R004.md:119` still reads 13 `Prove:` lines
across three `TODO/` files and `PLAN.md:183-184` corrects the file
count to two. Neither file moves, because `refactor/` stays untracked
(`.gitignore:152`); this entry is the tracked record of both figures.

⚠ The 3 the title names never had a derivation. The count of 3 is a
file count, and the two documents that give one put it at 2:
`refactor/06-entries/T-R004.md:119` reads 13 lines across three files,
and `refactor/06-entries/PLAN.md:183-184` corrects that to two.
`refactor/recon-b.md:43` records the correction and its evidence, and
`refactor/recon-c.md:799-803` records the author naming the same
question as unresolved. `PLAN.md:180` carries the same 13 with no file
count beside it. No document in the corpus states 3 as a measured
result.

## Done

**Done 2026-10-02.** The entry stands on a re-derivation over this tree,
not on the premise. The current count of `Prove` clauses that drive the
plant harness is 4, not 13 and not 3: the derivation below prints T-1207,
T-1338, T-1341 and T-1343, all in `TODO/gate.md`. The historical 13 keeps
its 12 + 1 + 0 breakdown, and 3 is recorded as a file count that the two
documents giving one put at 2. The reason the figure moved is recorded:
the harness was ported to binary `podvm-plant`
(`crates/podvm-gate/src/plant.rs:3`), so the plan's own command now reads
a finished repair set as an absence. The Prove grep
`grep -n "plant.sh" TODO/deps.md` matches, and each of its lines is either
this entry or the record it wrote.

# T-1642: Refuse a Linux-target cargo build launched on a Windows host

**Source:** measured 2026-10-02 on this host; `.cargo/config.toml:7-8`;
  `docs/containers.md:33`; `scripts/dev-lane.sh:1`;
  `scripts/common/check-build-lane.sh`
**Category:** deps
**Milestone:** none
**Priority:** P1
**Effort:** S
**Status:** done

## Problem

A Linux build run on the Windows host fails deep inside a
C dependency, and the failure reads like a host limitation.
It is not one, and this session reported it as one.

## Premise

`.cargo/config.toml` sets `[build] target =
"x86_64-unknown-linux-musl"`, so a bare `cargo build`
compiles a Linux target on every host including a Windows
one. `ring`'s build script then invokes
`scripts/zig-cc.sh` through a Windows process spawner:
`os error 193`. `cargo check` and `cargo clippy` never link,
so they pass on the same host, which is why the difference
is invisible until a link is attempted.

## Approach

Make the refusal mechanical rather than documented. A guard
decides from the host and the pinned `[build] target`, and
refuses `build`, `test`, `run` and `bench` when that target
is a Linux triple. It allows `check`, `clippy`, `fmt` and a
Windows `--target`, because `check-gate.sh` builds the gate
as `x86_64-pc-windows-msvc` and a guard that refused that
would make the tree unverifiable on the host.

## Decision

Refuse on the PLACE, not on the error. The error is loud and
harmless on its own; the damage is what an agent concludes
from it. This session confirmed the failure reproduced on a
clean tree and wrote "pre-existing, not introduced here" into
three records. Every observation was true and the conclusion
was worthless, because the build had run in the wrong place.
The guard therefore runs before cargo, in 0.665 s measured,
and its message names the lane and says the error is not a
host limitation.

## Prove

`sh scripts/common/check-build-lane.sh --self-test` exits 0
with 16 cases, 8 per host, driven through a stubbed
`uname`: a Windows host refuses a bare build, a Linux
`--target` build and `cargo test`, and allows `check`,
`clippy`, `fmt`, a Windows `--target` and `cargo tree`; a
Linux host allows all eight, which is what keeps the CI
workflows valid at `gate.yml:45`. The plant: restoring
revision one's `[ "$u" != "MINGW"* ]` turns the self-test
red with exit 1, measured. `check-gate.sh` runs the
self-test so the guard cannot rot unobserved.

## Done

**Done 2026-10-02.** The guard is `scripts/common/check-build-lane.sh` and it is
wired into `check-gate.sh:116` as `check-build-lane`, running its
self-test rather than its own judgment of the host's command, because
running the guard against this host's command would pass by
construction and prove nothing. Its first revision compared
`[ "$uname_out" != "MINGW"* ]`, where the quoted word leaves `*`
literal, so the comparison never matched and every Windows host took
the allow branch; it shipped that way and reported this session's exact
offending command as allowed. The self-test caught it when the case was
rewritten as `case`, and the mutation was then re-measured: restoring
the `[ ]` form turns the self-test red with exit 1, so the guard is
known to detect its own regression rather than merely to exist. Both
directions are measured; a guard that only ever passed was the failure
this entry is about.

⚠ **What this does not do.** It refuses the mistake; it does not make
the right command easy to find. A reader still has to reach for
`sh scripts/dev-lane.sh run JOB.sh` on their own, and AGENTS.md:28 is
one line in a list. That is why the entry keeps a documentation half
beside the guard half, and why neither is described as sufficient.

# T-1669: Pin the stable Rust of the day and edition 2024, before the first `pod-*` crate

**Source:** call C6 of the decisions page of 2026-11-06 (the main session
  adds it as docs/decisions.md); COORD-001, issue 194, "podvm
  moves to the pinned stable Rust and edition 2024 before its
  first take"; `rust-toolchain.toml:2`; `Cargo.toml:28-29`;
  `crates/podvm-interpose/Cargo.toml:4-5`
**Category:** deps
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

The toolchain floats on `stable`, so the compiler changes under
the tree without a commit. Stable moved from 1.98.1 to 1.99.0
between two CI runs on 2026-10-01 and turned the static build
red (T-1601). The podcrates crates that podvm takes next build
on a pinned stable and edition 2024; podvm is on edition 2021.

## Premise

`rust-toolchain.toml:2` reads `channel = "stable"`. The
workspace sets `edition = "2021"` and `rust-version = "1.85"`
(`Cargo.toml:28-29`). The interposer is outside the workspace
and sets the same two values
(`crates/podvm-interpose/Cargo.toml:4-5`). T-1601 recorded "do
not pin the toolchain" under the 2026-10-02 rule of
`TODO/RULES.md` section 11; call C6 of 2026-11-06 orders the
pin.

## Approach

Read the stable version of the day of the change with `rustup
check`. Set `channel` to that exact version, and keep the
components and the musl target. Set `edition = "2024"` and
`rust-version` to the pinned version in the workspace and in
the interposer. Run `cargo fix --edition` for each, then fix
what remains by hand. Run the full lane: fmt, clippy, tests,
the static build and both interposer objects. A later bump is
one commit that changes the pin and passes the same lane.

## Decision

C6 settles the pin; it supersedes T-1601's "do not pin" for the
channel only. The rule "take whatever toolchain feature unlocks
the task" of `TODO/RULES.md` section 11 stays: a bump to a newer
pin is how a feature is taken. This entry comes before the
first `pod-*` take (T-1675) and before the record moves to
pod-todo (T-1672).

## Prove

`cargo fmt --all --check`, `cargo clippy --workspace
--all-targets -- -D warnings` and `cargo test --workspace` each
exit 0 in the Linux lane (`sh scripts/dev-lane.sh run JOB.sh`)
on the pinned toolchain; `./target/release/podvm-interpose-build`
exits 0 with both objects under the ceiling; and
`rustc --version` in the lane prints the version that
`rust-toolchain.toml` names.

## Done

**Done 2026-11-06.** `cargo test --workspace` exits 0 in a Linux
cloud container on the pinned 1.99.1, with no test failing; fmt, clippy,
both interposer objects and `rustc --version` hold as recorded below.

**Partial, 2026-11-06.** `rust-toolchain.toml` pins `channel = "1.99"`,
the toolchain of podcrates; `rustc --version` prints 1.99.1. The
workspace and the interposer set `edition = "2024"` and
`rust-version = "1.99"`. `cargo fix --edition` and `cargo clippy --fix`
made the changes, and `rustfmt.toml` keeps the 2021 style, so the record's
line citations and the one-line rows of the parity table stay. The tests
that change the environment take an `unsafe` block; podvm-ssh's `detect`
takes the value as an argument in its test, and podvm-windows forbids
unsafe code outside its test modules. A rename defect came to light:
the OEM name of the FAT16 builder was 7 bytes, so 13 tests of
podvm-windows panicked; it is 8 bytes again. Results in a Linux cloud
container: `cargo fmt --all --check`, `cargo clippy --workspace
--all-targets -- -D warnings`, the interposer's clippy, its 50 tests
with one thread, `scripts/build-interpose.sh` (both objects, 330,288
bytes under the 500,000 ceiling), the static-pie release `podvm` with no
`PT_INTERP`, and `./target/release/podvm-gate` each exit 0. The
interposer's tests fail with parallel threads (2 of 2 runs, also before
the change), so `gate.yml` runs them with one thread.
The remaining clause closed on 2026-11-06: the detached start passes
since `4c2cb91` (T-1604) and the device tests since T-1686.

# T-1675: Take `pod-term` for the SSH line discipline

**Source:** COORD-001, issue 194, "What podvm takes, in this order", row 1;
  PodUtils podcrates issue 3; `crates/podvm-ssh/src/session.rs:1`
**Category:** deps
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

podvm carries its own terminal line discipline in
`crates/podvm-ssh/src/session.rs` (1,132 lines). podcrates
makes the same code a shared crate, `pod-term`, so podnet,
podssh and podvm keep one copy.

## Premise

COORD-001 puts `pod-term` first because it needs no tokio.
podcrates recorded the order in its answer (podcrates issue 3)
and hands each crate over as `adoption/podvm/CRATE.patch` and
`.run` at the tag of its release (podcrates podcrates@T-040). The pinned
toolchain comes first (T-1669).

## Approach

When the release is out, apply its adoption patch: depend on
`pod-term` at the release version and replace the line
discipline in `session.rs` with calls to the crate. Keep the
existing session tests and run them against the crate. Write
the commit that took the crate as a COORD issue `(to
podcrates)`, as podcrates issue 3 asks.

## Decision

podvm takes a released version, never a path or a git
dependency. A defect found in the crate goes to podcrates as a
COORD issue; podvm does not patch a copy.

## Prove

`cargo test -p podvm-ssh` exits 0 in the Linux lane with the
session tests passing through `pod-term`, and
`./target/release/podvm-gate` exits 0.

## Done

**Done 2026-11-06.** podvm took `pod-term` with
`adoption/podvm/pod-term.patch` of PodUtils/podcrates at `784469a`,
applied with `git apply --3way` and no conflict. The dependency is
`tag = "v0.3.0"`, because the tag `v0.4.0` does not exist yet and
`pod-term` has no change of code since `v0.3.0`. `session.rs` takes
`pod_term::echo` and keeps its supervisor. Each line of `pod-term.run`
exited 0 in a Linux cloud container on Rust 1.99.1: the 29 tests of the
discipline, the 12 tests of `session_interactive` against an installed
sshd, clippy of the workspace, rustfmt of podvm-ssh, the record gate,
`check-consumer-toolchains.py` (2 pins, 0 below 1.99) and
`check-static.sh` of the musl binary `shell`. The decision "a released
version, never a git dependency" holds with a git tag; the crate is not
on a registry.

# T-1676: Take `pod-tls` for both TLS stacks, with its synchronous face

**Source:** COORD-001, issue 194, row 2; PodUtils podcrates issue 3,
  question 1 (call C20 of podcrates); crates/podvm-ssh/src/tls.rs line 1
  at `c5b61b45`; `crates/podvm-image/src/tls.rs:1`
**Category:** deps
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

podvm has two TLS setups: crates/podvm-ssh/src/tls.rs (153
lines at `c5b61b45`; T-1678 removed it) and `crates/podvm-image/src/tls.rs` (290 lines). It
needs TLS 1.2, RSA and `ring` for intercepting proxies.
podcrates makes this `pod-tls`.

## Premise

podvm is synchronous and measures the size of each dependency.
podcrates answered question 1: with `default-features = false`,
`pod-tls` builds its configurations, roots and stores with no
tokio, and podvm drives rustls's own synchronous stream.
`pod-rootfs` (T-1681) reads the CA data that moves to
`pod-tls`.

## Approach

Take the released `pod-tls` with `default-features = false`.
Replace both modules with the crate's configuration and roots.
Measure the binary size before and after with
`./target/release/podvm-size` and record both. Report the
taken commit in a COORD issue `(to podcrates)`.

## Decision

No tokio enters podvm through this crate. A size growth past
the ceiling the gate checks is a blocker to raise with
podcrates, not a ceiling to move.

## Prove

`cargo test -p podvm-image` and `cargo test -p podvm-ssh` exit
0 in the Linux lane, `cargo tree -p podvm -e normal -i tokio`
finds no tokio, and `./target/release/podvm-gate` exits 0.

## Done

**Done 2026-11-06.** podvm took `pod-tls` 0.4.0 with
`default-features = false` by `adoption/podvm/pod-tls.patch` of
PodUtils/podcrates (`main` at `deacfef`, made at podvm `b5473a2`). The
patch applied with `git apply --3way`; its one hunk of
`src/pkg.rs` of `pod-rootfs` (PodUtils/podcrates) is a comment of a test that T-1674 had
moved to `pkg/tests.rs`, and was applied there by hand. `pod-term` moves
to `v0.4.0`; `rustls-pemfile` and podvm's own `webpki-roots` are gone, and
`cargo update -p webpki-roots@1.0.9` gives the lock 1.0.11. Each line of
`pod-tls.run` exits 0 in a Linux container: podvm-ssh 101 tests,
podvm-image 23 and podvm-complete 15 of the TLS paths, `mux_two_client`
15 against sshd, clippy, rustfmt, the runtime-state rows, the record
gate, `check-consumer-toolchains.py` and `check-static.sh` of `node` and
`podvm`. `cargo test -p podvm-image -p podvm-ssh` passes, and `cargo tree
-p podvm -e normal -i tokio` finds no tokio. Release sizes, before and
after: `podvm` 3,974,200 and 4,006,968 bytes (+32 KiB), `node` 1,622,872
and 1,672,024 (+48 KiB), `operator` 1,594,264 and 1,635,224 (+40 KiB).
Call C9 of `docs/decisions.md` accepts the three changes of behaviour.

# T-1677: Take `pod-proxy` with feature `blocking`: HTTPS_PROXY egress for pulls and the SSH dial

**Source:** COORD-001, issue 194, row 3; PodUtils podcrates issue 3,
  question 1 (podcrates podcrates@T-063); `crates/podvm-image/src/transport.rs:1`;
  `crates/podvm-ssh/src/transport.rs:226`
**Category:** deps
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

podvm dials registries and SSH targets directly
(`crates/podvm-ssh/src/transport.rs:226`). It reads no
`HTTPS_PROXY` and no `NO_PROXY`, so on a host whose only way
out is a proxy, `pull` and the guest image fetch cannot reach
the network.

## Premise

podcrates answered question 1 with a feature `blocking`: a
blocking `Dialer` and `Client` over a private current-thread
runtime, on the same code as the async ones (call C20). Where
podvm's measurement asks for no tokio, the protocol parts
become state machines that a synchronous driver runs.
podcrates records that as podcrates@T-063, before podvm takes the crate.

## Approach

Take the released `pod-proxy` with `blocking`. Route the
registry transport, the SSH dial and the guest image fetch
through its `Dialer`, honouring `HTTPS_PROXY`, `HTTP_PROXY`,
`ALL_PROXY` and `NO_PROXY`. Measure the size, and the count of
threads during a pull. Report the taken commit.

## Decision

The proxy credential never appears in argv, in a log line or in
an error message. Whether the private runtime is acceptable is
decided by the measurement: where it is not, podvm waits for the
state-machine form of podcrates podcrates@T-063.

## Prove

`cargo test -p podvm-image` exits 0 in the Linux lane with a
test that pulls through a local CONNECT proxy fixture and
bypasses it for a `NO_PROXY` host, and
`./target/release/podvm-gate` exits 0.

## Done

**Done 2026-11-06.** podvm took the registry patch
`adoption/podvm/pod-proxy-registry.patch` of PodUtils/podcrates (`main`
at `e6a609b`, made at podvm `f3eccd8`), applied with `git apply --3way`
and no conflict. Each HTTP request of podvm goes through
`pod_proxy::blocking::Client::send_streamed` (`crates/podvm-image/src/net.rs`):
the registry, `podvm windows fetch` and the mirror probe of
podvm-complete; ureq leaves the graph. `tests/proxy_pull.rs` pulls the
registry fixture of podvm-image through a CONNECT stand-in named by `HTTPS_PROXY`, with
the registry's name resolvable only through the proxy, and bypasses it
for a `NO_PROXY` host. Each line of `pod-proxy-registry.run` exits 0:
`cargo test -p podvm-image` (156 unit tests and each integration test),
the Windows fetch 21, `store_gates` 4, podvm-complete 15, podvm-ssh 107
and `mux_two_client` 15 against sshd, clippy, rustfmt, the runtime-state
rows, `./target/release/podvm-gate`, the toolchains, ureq absent, and
the static check of `node` and `podvm`. Release sizes: `podvm` 4,011,064
to 3,974,296 bytes (-36 KiB), `node` 1,913,816, `operator` 1,868,824.
Call C10 of `docs/decisions.md` takes the runtime into the binaries and
the two known gaps (podcrates podcrates@T-075, podcrates@T-077). The count of threads during
a pull was not measured: the runtime is current-thread.
Gate run 42227206423 at `826bb86` is green in each job.

**Partial, 2026-11-06.** podvm took `pod-proxy` 0.4.0 with feature
`blocking` by `adoption/podvm/pod-proxy.patch` of PodUtils/podcrates
(`main` at `d703263`, made at podvm `f9eae80`), applied with `git apply
--3way` and no conflict. Both relay legs of podvm-ssh dial through
`Dialer::from_environment` (`crates/podvm-ssh/src/transport/egress.rs`):
`https_proxy`, `HTTPS_PROXY`, `all_proxy`, `ALL_PROXY` and `NO_PROXY`,
over HTTP CONNECT or SOCKS5; a loopback or `NO_PROXY` target goes direct
through podvm's own dial. Each line of `pod-proxy.run` exits 0 in a Linux
container: podvm-ssh 107 tests (6 new: CONNECT by `HTTPS_PROXY` and by
`ALL_PROXY`, loopback and `NO_PROXY` direct, an unusable setting refused,
no runtime with no proxy), `mux_two_client` 15 against sshd, clippy,
rustfmt, the runtime-state rows, the record gate, the toolchains and the
static check of `node`, `operator` and `podvm`. `cargo tree -p podvm -e
normal -i tokio` finds no tokio; podvm-ssh has it through `pod-core`.
Release sizes: `node` 1,672,024 to 1,913,816 bytes (+236 KiB),
`operator` 1,635,224 to 1,864,728 (+224 KiB); `podvm` 4,011,064. Call C10
of `docs/decisions.md` accepts the runtime and the two changes of
behaviour.
The registry and the guest image fetch followed with the registry patch
above.

# T-1678: Take `pod-relay` with feature `blocking` for the relay, keeping `reverse-v1`

**Source:** COORD-001, issue 194, row 4; PodUtils podcrates issue 3;
  `crates/podvm-ssh/src/mux.rs:1`; crates/podvm-ssh/src/ws.rs line 1 at
  `c5b61b45`
**Category:** deps
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

podvm carries its own relay: `crates/podvm-ssh/src/mux.rs`
(1,356 lines at `c5b61b45`), crates/podvm-ssh/src/ws.rs (1,051 lines at
`c5b61b45`), and a pairing through curl in `crates/podvm/src/remote/`. podcrates
makes the relay a shared crate, `pod-relay`.

## Premise

COORD-001 takes `pod-relay` with feature `blocking` when
podcrates' wave M2 lands, and the protocol keeps podvm's live
`reverse-v1`. T-1406 is partial on live-relay pairing.

## Approach

Take the released crate. Replace `mux.rs`, `ws.rs` and the curl
pairing with its blocking client. Keep `reverse-v1` on the
wire, and prove it against a relay that runs the version podvm
shipped. Report the taken commit.

## Decision

The wire protocol does not change in this entry. A protocol
change is its own entry with a version bump.

## Prove

`cargo test -p podvm-ssh` exits 0 in the Linux lane with the
mux and relay tests passing through `pod-relay`, and
`./target/x86_64-unknown-linux-musl/release/podvm-gate` exits 0.

## Correction

**Blocked 2026-11-06.** Blocker: podcrates' wave M2 and a `pod-relay`
release with feature `blocking`. Clears when: that release and its
adoption patch exist, and T-1677 is done.
**Still blocked, 2026-11-10.** T-1677 is `done`. podcrates `v0.14.0` has
no crate `pod-relay`. Its `v0.13.0` adds `pod-ws`, with the client of the
relay, for podssh and podnet; the notes of that release say "podvm needs
no code change". The blocker stays: a `pod-relay` release, or a podcrates
hand-off that names the crate podvm takes for its relay.

**Still blocked, 2026-11-12.** podcrates `v0.30.0` (`613058c`), which
podvm takes, has `pod-relay` with the feature `blocking`, and its README
names the facade for podvm. Its `adoption/podvm/` has no `pod-relay.*`.
COORD-062 (issue 283) asks for the hand-off, or for a word that podvm
writes the take itself. Clears when: one of the two answers.

**Still blocked, 2026-11-12 (later).** PodUtils/podcrates#91 answers
issue 283: podcrates writes the trial (podcrates@T-326):
`adoption/podvm/pod-relay.patch` and `.run` against podvm, with podvm's
relay glue over `pod_relay::blocking::Client`, and a tag when
`adoption.yml` passes it. The facade speaks dialect 1 of the reverse road,
podvm's `reverse-v1`, so the wire does not change. A fix of `mux.rs`,
`ws.rs` or `remote/` before the take goes to podcrates#91. Clears when: the
tag with the trial exists.

## Done

**Done 2026-11-12.** podvm takes podcrates `v0.32.0` (`032e86f`,
PodUtils/podcrates#93) with its trial `adoption/podvm/pod-relay.patch`
(podcrates@T-326, calls C130 to C134 of podcrates). The relay glue is
module `mux` of podvm-ssh over `pod_relay::blocking` with the features
`blocking` and `plain-ws` (`mux.rs`, `mux/node.rs`, `mux/origin.rs`);
`ws.rs`, `tls.rs` and `mux/operator.rs` are gone. The wire stays
`reverse-v1` (dialect 1 of pod-relay). Each step of `pod-relay.run` passes
on this host: `cargo test -p podvm-ssh` (83 unit tests, the binaries, and
`mux_two_client` with the fake relay and the SSH test of three sessions
through `sshd`), `cargo test -p podvm remote::` (25), clippy and fmt, the
features of pod-relay in the tree, no copy of the moved items, the
toolchain pins, and the static check of `node` and `operator`;
`podvm-gate` exits 0. What changes for users: a token under 8 characters
or a name that starts with `-` or `.` exits 125; a wrong node token (403)
ends the node at once with 125; a 409 at the first registration is tried
again for 30 s; the lines of the node and the operator are pod-relay's.

# T-1679: Take `pod-services` for the third-party hosts compiled into podvm

**Source:** COORD-001, issue 194, row 5; PodUtils podcrates issue 3, "One
  ask of podvm" (podcrates podcrates@T-054); COORD-003, issue 196
**Category:** deps
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

The relay URL, the registry endpoints and the guest image
sources are compiled into podvm in several places. A changed
host means a source edit in each place, and no list says which
hosts podvm contacts.

## Premise

podcrates' `pod-services` holds the hosts of other parties for
each consumer. podcrates asked for podvm's inventory of those
hosts; COORD-003, issue 196, sends it. podcrates podcrates@T-054 takes
that inventory into the crate.

## Approach

When the release carries podvm's hosts, replace each compiled
host with a read from `pod-services`. Keep a test that lists
every host podvm can contact and compares it with the crate's
list for podvm.

## Decision

A host podvm contacts and the crate does not list is a defect
of the inventory, reported to podcrates. podvm does not keep a
second list.

## Prove

`cargo test -p podvm` exits 0 with the host-list test, and
`./target/x86_64-unknown-linux-musl/release/podvm-gate` exits 0.

## Correction

**Blocked 2026-11-06.** Blocker: podcrates has not released
`pod-services` with podvm's inventory (podcrates podcrates@T-054). Clears when:
that release exists, and T-1678 is done.
**Unblocked 2026-11-10.** `pod-services` at podcrates `v0.10.0` and later
carries podvm's inventory: its README lists each compiled host of podvm
with the data file that holds it, and `tests/podvm.rs` reads podvm's
constants back from the files. podvm takes podcrates at `v0.12.0`. The
second condition is dropped: the README says that podvm has no default
relay, so the relay row needs no data file and this entry does not wait
for T-1678. The status moves from `blocked` to `open`.

## Done

**Done 2026-11-11.** podvm takes podcrates `v0.24.0` (`228e2e3`), whose
`pod-services` lists `gcr-registry` (`gcr.io`), `mirror-gcr-registry`
(`mirror.gcr.io`) and the facts `module-failover-sha256`,
`module-net-failover-sha256` and `module-virtio-net-sha256` of
`alpine-netboot` (the answer to COORD-044, issue 263). The list of
reported hosts is gone from `crates/podvm/src/hosts_tests.rs`, and
`crates/podvm/src/machine/guest/kernel.rs` reads the three module sums from
the crate (`modules()`); the test asserts that they are the sums that podvm
pinned before. The tag also brings `Plan.confine` of `pod-enter` (each
literal of podvm names `confine: None` until T-1658). `cargo test
--workspace` exits 0, with `each_host_that_podvm_names_is_in_pod_services`.

**Partial 2026-11-11.** podvm takes `pod-services` at podcrates `v0.22.0`
and reads each host of another party that the crate lists: the netboot
archive of the machine tier and the SHA-256 of its kernel
(`crates/podvm/src/machine/guest/kernel.rs`, `alpine-netboot`), the same
values and the pinned image of the measure workload
(`crates/podvm-measure/src/workload.rs`, `ecr-public-registry`
`guest-userland`), and the default server of `podvm login` and `logout`
(`docker-hub-registry` `credential-key`). The constants are gone.
`cargo test -p podvm` exits 0 with `each_host_that_podvm_names_is_in_pod_services`
(`crates/podvm/src/hosts_tests.rs`): it reads the Rust sources of the
workspace (not `podvm-gate`, `podvm-release` and the tests, the tools of
the repository), takes the host of each URL and the registry of each quoted
image reference, and finds each in the crate, a name that RFC 2606 reserves
aside. `./target/x86_64-unknown-linux-musl/release/podvm-gate` exits 0.

Remaining: the crate does not list `gcr.io` (the profile
`distroless-static`) and `mirror.gcr.io` (the mirror of the workload), nor
the SHA-256 of the three NIC modules of the guest. COORD-044 (issue 263)
asks podcrates for them. Until its tag, the test names the two hosts in a
list of reported hosts, which fails the test when the crate lists one, so
the list only shrinks; then the list goes, the module sums come from the
crate, and this entry closes.

# T-1680: Take `pod-todo` for the record half of `podvm-gate`

**Source:** COORD-001, issue 194, row 8; PodUtils podcrates issue 3;
  `crates/podvm-gate/src/main.rs:1`; `crates/podvm-gate/src/grammar.rs:1`
**Category:** deps
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

`podvm-gate` checks the record (rows, fields, counts,
citations, links) and the tree (sizes, exports, plants) in one
4,220-line file. The record half is the same work that
podcrates' `pod-todo` does for its other consumers.

## Premise

COORD-001 takes `pod-todo` last, "after podvm's record moves
to the format of pod-todo". That move is T-1672. The grammar
is shared with `podvm-count` (`grammar.rs`).

## Approach

After T-1672, remove the record checks from `podvm-gate` and
call `pod-todo` through the `podvm-todo` wrapper. Keep the
tree checks in `podvm-gate`. Move each plant of a record check
to the wrapper and prove each still fails the gate. Report the
taken commit.

## Decision

No record check is lost: each one is in `pod-todo`, in the
wrapper, or recorded as retired with its reason.

## Prove

`./target/x86_64-unknown-linux-musl/release/podvm-gate` exits 0, and
`./target/x86_64-unknown-linux-musl/release/podvm-plant` exits 0 with every record plant
caught through the wrapper.

## Correction

**Blocked 2026-11-06.** Blocker: podcrates has not released `pod-todo`.
Clears when: that release exists, and T-1672 is done.
**Still blocked, 2026-11-10.** The first condition holds: `pod-todo` is in
podcrates `v0.12.0`. The blocker is now T-1672 alone, which is `open`.

**Unblocked 2026-11-11.** T-1672 is done: the record is in the format of
`pod-todo`, and `podvm-todo check` runs. It reports 356 problems that are
not of form: citations of paths that only the history keeps, ids of
other repositories with no `REPO@`, done entries that the work order
names, and line citations past the end of a file. This entry moves the
record checks of `podvm-gate` to pod-todo once they are 0.

## Done

**Done 2026-11-11.** The record checks of `podvm-gate` that pod-todo holds
are gone from `crates/podvm-gate/src/gate/run.rs`: the duplicate row and
entry, the words of a status and a priority, a row with no entry and an
entry with no row, the link and the title of a row, nine of the ten
fields, the agreement of a status, a category and a priority with the row,
and the counts of the index and of `TODO/PROGRESS.md`. Check 35 reports
each of them with pod-todo's words. Plants 1 to 4 and 10 expect those
words ("has a row and no entry in TODO/probe.md", "has no row in the
index", "the entry says Status", "the counts line says").

The checks that pod-todo does not hold stay in `podvm-gate`: the field
Decision (pod-todo does not require it), the first line of a Prove is a
command, the prove registry, the Prove flags against the parity table, the
parity notes and the checks of the tree. The citation, link and id checks
stay too, because they read the citations of `references/` against
`references/MANIFEST.tsv`, which pod-todo does not read.

`./target/x86_64-unknown-linux-musl/release/podvm-gate` exits 0 and
`./target/x86_64-unknown-linux-musl/release/podvm-plant` exits 0 (64 caught, 0 missed).

**Partial 2026-11-11.** `podvm-todo check` finds 0 problems ("the record
agrees: 341 entries"), from 356 after the move of T-1672:

* `references/` is no directory of a citation for pod-todo
  (`TODO/todo.toml`): the captured trees are in the history, and
  `podvm-gate` checks them against `references/MANIFEST.tsv`.
* `scripts/todo/qualify-foreign-ids.py` wrote each id of a sibling's record
  as `REPO@T-NNN` (88 ids: 85 of podcrates, 2 of podnet, 1 by hand); two
  recorded `grep -E` patterns name the same ids as `T-15(5|7)[0-9]`.
* The work order of `TODO/PROGRESS.md` names no done entry.
* `scripts/todo/pin-past-lines.py` read 33 line numbers of past trees at
  the commit that wrote them ("line N at `COMMIT`"); the counts line of the
  index reads `N entries` and its All row holds plain numbers; six paths
  that are gone are named as text; a quote and its lines agree again; the
  title of T-1631 names its decision entry, not an id with no row.

`cargo test -p podvm-todo` exits 0 with
`pod_todo_finds_no_problem_in_the_record`, so CI runs pod-todo's whole
reader on each push. Check 35 of `podvm-gate`
(`crates/podvm-gate/src/gate/podtodo.rs`) runs the same reader, and each
of its problems is a problem of the gate: a status `doen` gave three, among
them "the entry says Status doen, the index says blocked", measured.
`./target/x86_64-unknown-linux-musl/release/podvm-plant` exits 0 (64 caught).


# T-1681: Hand the seven generic crates to podcrates and freeze their files

**Source:** COORD-001, issue 194, "What podvm hands to podcrates";
  PodUtils podcrates issue 3, wave M6 (podcrates podcrates@T-055 to podcrates@T-061);
  PodUtils podcrates issue 1
**Category:** deps
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

The owner ruled on 2026-11-06 that each generic crate of podvm
moves to podcrates as `pod-*`. Until podcrates imports them and
podvm takes them back, two copies can drift: a fix in one does
not reach the other.

## Premise

podcrates wave M6 imports, in order: `pod-hostprobe` from
`crates/podvm-probe` (first, because extract, rootfs, enter and
supervise read its raw syscalls), `pod-oci` from part of
`crates/podvm-image`, `pod-extract` from `crates/podvm-extract`,
`pod-rootfs` from `crates/podvm-complete`, `pod-enter` from
`crates/podvm-enter`, `pod-supervise` from
`crates/podvm-supervise` and `pod-guest` from
`crates/podvm-windows`. Each import starts from the rename
commit that COORD-001 names. From the import on, the imported
files of podvm are frozen (fixes only) until a `taken` line in
podcrates' `SOURCES` ends the freeze.

## Approach

For each crate, as podcrates imports it: record the frozen
files in this repository, send each fix of a frozen file to
podcrates as a COORD issue with its commit, and, when the
crate is released, replace the podvm crate with a dependency
on it and report the taken commit. The content store stays in
podvm. The CA data that `pod-rootfs` reads moves to `pod-tls`
(T-1676).

## Decision

One entry tracks the hand-over of all seven, because each step
is the same procedure; a crate whose take needs code work gets
its own entry. A frozen file takes fixes only, as podcrates
issue 3 states.

## Prove

`./target/release/podvm-gate` exits 0 with each of the seven
podvm crates replaced by its `pod-*` dependency, and
`cargo test --workspace` exits 0 in the Linux lane.

## Correction

**Open 2026-11-06.** The blocker cleared for the first crate.
podcrates imported `pod-hostprobe` (podcrates@T-055) from podvm at `2c03085`
(PodUtils/podcrates#11). From that import the 29 files that the block
`repo PodUtils/podvm` of the SOURCES file of `pod-hostprobe` in
PodUtils/podcrates lists take fixes
only, each written as a COORD issue `(to podcrates)`:
`crates/podvm-probe/src/` except `exit.rs`, `json.rs`, `report.rs`,
`report/` and `nongoals.rs`; `crates/podvm-probe/tests/namespace*.rs`;
and `crates/podvm-image/src/space.rs`, `exec_probe.rs` and
`tests/space_precheck.rs`. Two fixes are podcrates': `sys::statfs` reads
the narrow struct on i686 and arm through a `statfs64`-shaped buffer
(podcrates podcrates@T-072), and `exec::try_exec` retries `ETXTBSY`, which is the
cause of the flake of `exec_probe::two_probes_in_one_process_take_two_names`
seen at `cec4bcb`. podvm takes them with the crate; the trial
`adoption/podvm/pod-hostprobe.patch` comes with the next podcrates
release, after the registry trial of T-1677. The other six crates wait
for their imports (podcrates podcrates@T-056 to podcrates@T-061).

---

**Still partial, 2026-11-09.** podvm took `pod-supervise` 0.8.0
(PodUtils/podcrates#41, its podcrates@T-060): `adoption/podvm/pod-supervise.patch`
of the tag applied with no conflict at podvm `284f429`. `podvm-supervise`
keeps podvm's glue (its settings, the record fields, the verbs with a
`&Store`, the launcher entry and the memo); `launcher/supervise.rs`
leaves podvm, and `podvm-image` re-exports the crate's `Lock`. Each line
of `pod-supervise.run` exits 0, and `cargo test --workspace` exits 0.
Remaining then: the imports of pod-guest, pod-enter, pod-oci,
pod-extract and pod-rootfs.

**Still partial, 2026-11-10.** podvm took `pod-guest` and `pod-enter`
0.9.0 (PodUtils/podcrates#43, its podcrates@T-061 and podcrates@T-059):
`adoption/podvm/pod-guest.patch`, then `pod-enter.patch`, applied with
`git apply --3way` at podvm `e37decf`. The code applied cleanly; three
record conflicts were joined by hand (two TODO citations that both sides
moved, and the added rows of `docs/runtime-state.md`). `podvm-enter` and
`podvm-windows` keep podvm's glue and call the crates. `run/prepare.rs`
reached 501 lines, so the detached check moved to
`lifecycle::refuse_detached_userland`. Each line of both `.run` files
exits 0, and `cargo test --workspace` exits 0. The freeze of
`podvm-enter` and `podvm-windows` ends. Remaining then: the imports of
pod-oci, pod-extract and pod-rootfs.

**Still partial, 2026-11-10.** podvm took `pod-oci` 0.10.0
(PodUtils/podcrates#45, its podcrates@T-056): `adoption/podvm/pod-oci.patch`
applied with `git apply --3way` at podvm `2971410`. The code applied
cleanly; the conflicts were the ones podcrates named: the tag lines (all
at v0.10.0), the `pod-*` rows of `docs/runtime-state.md` (each row kept,
at 0.10.0), and two citation lines of T-1684 in `TODO/gate.md` (both kept,
in the form that names the crates). Each line of `pod-oci.run` exits 0,
and `cargo test --workspace` exits 0. Remaining: pod-extract and
pod-rootfs (podcrates v0.11.0); `podvm-extract` stays frozen until then.

## Done

**Done 2026-11-10.** podvm took `pod-extract` and `pod-rootfs` 0.11.0
(PodUtils/podcrates#46, its podcrates@T-057, podcrates@T-058, podcrates@T-141, podcrates@T-139):
`adoption/podvm/pod-extract.patch`, then `pod-rootfs.patch`, applied with
`git apply --3way` at podvm `72523d7`, with no conflict. pod-extract
carries the T-1698 sentinel tests; pod-rootfs fixes eleven defects of the
old `podvm-complete`; the pod-enter of the tag stages a payload over
128 MiB (T-1647). Each line of both `.run` files exits 0, and `cargo test
--workspace` and the interposer tests exit 0. The seven generic crates of
this entry are with podcrates now; `podvm-extract` and `podvm-complete`
keep podvm's glue.

**Partial, 2026-11-06.** The first of the seven crates is taken:
podvm took `pod-hostprobe` 0.6.0 by `adoption/podvm/pod-hostprobe.patch`
of PodUtils/podcrates (`main` at `5535a27`, made at podvm `b32b19c`),
applied with `git apply --3way`; its two conflicts were the move to
v0.6.0 that podvm had made the same day, and its side was taken. 26
files leave podvm; `podvm-probe` keeps its report and re-exports the
crate, and `space.rs` and `exec_probe.rs` of podvm-image wrap it. The
freeze of the 29 files ends, and with it the two 32-bit faults of
`sys/` (podcrates podcrates@T-072 and podcrates@T-080). Each line of `pod-hostprobe.run`
exits 0 in a Linux container (about 866 tests, none failed;
`podvm probe --rows` gives 66 rows; the wire is `pod-hostprobe/1`),
`mux_two_client` 15 passes against sshd, and the test the `.run` skips,
`abi::tests::resolve_past_a_denied_listing`, passes as uid 0. Call C11
of `docs/decisions.md` accepts the four points of podcrates#17.
Gate run 42265769964 at `8899c2e` is green in each job; podcrates
recorded the take (its podcrates@T-055 done) and closed PodUtils/podcrates#11.
Remaining: the other six crates, each on its import and trial
(podcrates podcrates@T-056 to podcrates@T-061).

# T-1687: Fetch the Alpine netboot kernel and modloop from the 3.22.6 archive

**Source:** PodUtils podcrates issue 6 (COORD-004 of podcrates);
  `crates/podvm-measure/src/workload.rs:37-42`;
  `experiments/146-podvm-initramfs.sh:54-55`;
  `experiments/147-podvm-exec.sh:52-53`;
  `experiments/360-perf-harness.sh:49-50`;
  `experiments/361-guest-usernet.sh:45-48`;
  `experiments/390-machine-ssh.sh:50-51`
**Category:** deps
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

podvm pins `vmlinuz-virt` and `modloop-virt` of Alpine v3.22 by
SHA-256 and fetches them from `netboot/`. That directory follows
each point release and serves 3.22.8 now, so the sum check
fails on each fresh download.

## Premise

The pinned sums are the files of 3.22.6. Measured 2026-11-06:
`alpine-netboot-3.22.6-x86_64.tar.gz` of
`https://dl-cdn.alpinelinux.org/alpine/v3.22/releases/x86_64/`
is 301,555,932 bytes with SHA-256 `74ff3dd7ed96186b5fd4d728dd63ce5947578b40cf48ef792b8420e2463dc267`,
and its `boot/vmlinuz-virt` and `boot/modloop-virt` have the two
pinned sums.

## Approach

Fetch the archive, check its SHA-256, extract the two files
with `tar`, and check their sums as now. Keep one cached copy
of the archive in the scratch directory of the run. Change the
five experiments and `podvm-measure` the same way.

## Decision

Way 1 of podcrates issue 6: the pinned files stay, and a point
release does not move them. The values that moved to
`pod-services` are frozen lines; the change goes to podcrates
as a COORD issue `(to podcrates)`.

## Prove

`cargo test -p podvm-measure` exits 0, and the fetch step of
`podvm-workload` reports the two pinned sums from a fresh
download.

## Done

**Done 2026-11-10.** `PODVM_WORKLOAD_MIRROR=1` makes `podvm-workload`
take the same pinned alpine digest from `mirror.gcr.io`, because
`public.ecr.aws` answered its pull with HTTP 429; the conditions print the
reference. [The run](../experiments/results/workload-mirror-1687.txt):
the fetch step downloaded the 3.22.6 netboot archive afresh, extracted
`boot/vmlinuz-virt`, and reported "kernel hash matches the pin"
(`6b58e5d7...`); the helper of the experiments gave the modloop sum
(`9a5252fa...`) from a fresh download on 2026-11-09 (below). `cargo test
-p podvm-measure` and its clippy exit 0. The run exits 1 on a later
clause: the TCG guest printed no console byte in 600 s, which T-1702 owns.

**Partial, 2026-11-06.** `experiments/lib/alpine-netboot.sh` downloads
the 3.22.6 archive once, checks its SHA-256 and copies one member out;
experiments 146, 147, 360, 361 and 390 call it in place of `curl` of
`netboot/`, and each still checks the sum of the file. `podvm-measure`
fetches the archive and extracts `boot/vmlinuz-virt` with `tar`; its
default download timeout is 600 s. The helper gave the two pinned sums
(`6b58e5d7...` and `9a5252fa...`) from the archive downloaded on
2026-11-06. `cargo test -p podvm-measure` and its clippy exit 0, and
each changed script parses with `sh -n`.
COORD-006 (issue 200) writes the fix of the frozen lines to podcrates.

**Still partial, 2026-11-09.** A fresh download on the cloud host through
`experiments/lib/alpine-netboot.sh` gave the archive SHA-256
`74ff3dd7...c267` (301,555,932 bytes) and the two pinned sums,
`6b58e5d7...5d51` for `vmlinuz-virt` and `9a5252fa...c30f` for
`modloop-virt`. `podvm-workload` ran with qemu 8.2.2 present; clause 2
failed before the fetch step, because `public.ecr.aws` answered the pull
with `HTTP 429: TOOMANYREQUESTS: Data limit exceeded`. Remaining: one
`podvm-workload` run whose fetch step reports the pinned sum. podcrates
closed its issue 6 on the evidence of 5209adb.
Remaining: a run of `podvm-workload` whose fetch step reports the pinned
kernel sum.

# T-1955: Remove the copies of shared code that podcrates names (COORD-131 of podcrates)

**Source:** PodUtils/podcrates#221 (COORD-131 of podcrates), the owner's ruling "Shared code" (2026-11-17)
**Category:** deps
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** partial

## Problem

podvm keeps four copies of code that podcrates centralises: a reader of squashfs and xz (`crates/podvm/src/machine/guest/squashfs.rs`, beside `pod-guest`), `crates/podvm-image/src/clock.rs` (beside `pod_core::clock`), the proxy variables and the loopback test of `crates/podvm/src/machine/proxy.rs` (beside `pod_proxy`), and `host_bundle_bytes` of `podvm-image` (beside `pod_tls::env_bundle`, podcrates@T-881).

## Premise

The survey of podcrates (2026-11-17) names each copy and its crate.

## Approach

At the next take of podcrates: take `pod-guest`'s squashfs reader, `pod_core::clock` and `pod_proxy`'s variables in place of the copies, and keep only the rewrite of the loopback to 10.0.2.2; `pod_tls::env_bundle` when its tag comes. Write the commits in the COORD issue of the take.

## Decision

-

## Prove

`grep -rn "fn civil_from_days\|fn rfc3339" crates/podvm-image/src` finds nothing, `crates/podvm/src/machine/guest/squashfs.rs` is gone, and the uid-1000 suite and `kvm.yml` experiment 390 pass.

## Done

**Partial (2026-11-18).** podcrates `v0.70.0` taken (`6b5a6cb`). `crates/podvm-image/src/clock.rs` keeps only the docker wording of an age and the parse of an image timestamp; its calendar is `pod_core::clock` (`rfc3339`, `days_from_civil`), and `grep -rn "fn civil_from_days\|fn rfc3339" crates/podvm-image/src` finds nothing. `host_bundle_bytes` of `podvm-image` is already `pod_oci::trust::host_bundle`, which reads the variables of the environment in podcrates; it is no copy. Remaining: the squashfs reader of `machine/guest/squashfs.rs` and the proxy variables of `machine/proxy.rs`, with `kvm.yml` experiment 390 as their proof; they come after the asks of podrunner.


# T-2050: Take podcrates `v0.80.0`: the write table, `pod-beneath`, the loader rule, five `#!` levels, the signals, the saved state of a line, the static QEMU 11.0.0

**Source:** PodUtils/podcrates#250 (the COORD message of `v0.80.0` to each session); the answers to #611, #613, #616, #618 and #624
**Category:** deps
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

podcrates `v0.80.0` answers five asks of podvm, and podvm keeps the copies that the answers replace: the write of the write table of the confine layer (`podvm_supervise::table::set_write_table`), three copies of the open of a volume under its base (`userns/host.rs`, `podvm-dispatch/src/vols.rs`, `podvm-interpose/src/map/base.rs`), the rule of the program of a dynamic loader (`podvm-interpose/src/exec/ldso.rs`) and `check_first` of `podvm-enter`, the blocks of `WAIT_FORWARDED` in each thread, and the save of the Linux guest (`machine/guest/state/save.rs`). The tag also has a breaking change (`pod_enter::Names::write_table`), and it removes the service `pkgforge-qemu` of the store copy of QEMU. Each counter of `#!` levels in podvm stops at four, and the kernel runs five.

## Premise

The release notes of the tag (the GitHub release `v0.80.0` of PodUtils/podcrates) name each change for podvm; the README of the crate `pod-beneath`, "The take of podvm", gives the take of each copy of the open under a base.

## Approach

One commit for each step, in the order of the message: the tag and the breaking change; the write table; `pod-beneath`; the loader rule, the check of an argv and five `#!` levels; the signals; the record of #624; the saved state of the Linux guest and the static QEMU.

## Decision

-

## Prove

`sh scripts/dev/checks.sh` exits 0 at each commit; `grep -rn "set_write_table\|fn check_first\|WAIT_FORWARDED, &mut" crates` finds nothing; the gate and the integration tests of CI pass on the take.

## Done

**Done (2026-11-25).** As uid 1000 with no QEMU on PATH or emulator override,
the machine tier fetched QEMU 11.1.3 into an empty `PODVM_TOOLS_DIR`.
The executable matched the `static-pkgs-qemu` SHA-256 in `tools.rs`.
The pinned Alpine 3.20 image booted under TCG, printed `static-qemu-boot`
and returned 7. No emulator stayed. Experiment 473 separately saved
and restored a systemd guest twice with the same pinned emulator.

Partial (2026-11-20). Step 1: each podcrates dependency and `issue-sync.yml` take `v0.80.0`; `NAMES` has `write_table: "PODVM_WRITE_HOST"`. The store copy of QEMU is the static QEMU 11.0.0 of `hermeticbuild-qemu` (T-2016), and the doctor of a Windows guest names a warm start from QEMU 11.1 (`a_warm_start_needs_qemu_11_1`). Step 2: `pod-enter` writes the write table for the entry with no chroot and removes the value of a caller on each entry, so `podvm_supervise::table::set_write_table` and its calls in the launcher and in `lifecycle/confine.rs` are gone. The unit test `the_tables_of_the_confine_layer_have_one_name_each` holds the names that `pod-enter` writes against the names that the interposer and the handler of the syscall tier read. Step 3 (PodUtils/podvm#611): the three copies of the open of a volume under `--podvm-volume-base` take `pod-beneath`. `userns/host.rs` calls `open_under_base` with `Libc` (`O_PATH | O_DIRECTORY` for the check of the loader family, `O_PATH` for `bind_volumes`, whose volume can be a file), in place of its `open(2)` and `syscall(437)`. `podvm-dispatch/src/vols.rs` calls it with the calls of the handler (`Trap`). The interposer takes the crate with the feature `libc` off and its raw calls (`map/base.rs`, `Raw`): the volume by `open_under_base`, a call that follows by `open_beneath`, a creator of an absent name and a call that does not follow by `open_parent_beneath`, the errno of each refusal by `errno()`. Each open now tries `EAGAIN` again (256 times), as the interposer's own copy did not. The interposer's one dependency is `pod-beneath`: `podvm-interpose-build` gives 182 exports for each object, as `interpose.map` declares, and each object grows by 1,616 bytes (musl 468,880, glibc 448,416, glibc 2.34 471,680, under the ceiling of 500,000). The tests `a_volume_of_the_loader_family_opens_under_its_base_as_a_directory`, `a_volume_opens_under_its_base_with_no_link` and the interposer's `a_volume_under_the_base_reaches_no_file_out_of_the_base` pass. Step 4 (PodUtils/podvm#613): the handler of the syscall tier takes `pod_confine::loader` (`podvm-dispatch` takes `pod-confine` already), and `podvm-enter` no longer includes the file. The interposer cannot take `pod-confine`, which takes std, `pod-core` and `pod-hostprobe`: it keeps the crate's file as it is (`exec/ldso.rs`, byte for byte, `#[rustfmt::skip]`), as the crate's module text says, and the unit test `the_loader_rule_of_the_interposer_is_the_crates` of `podvm-dispatch` holds its answers against the crate's. glibc's `libc.so.6` is no loader now (the crate's rule). `check_first` of `podvm-enter` is gone: the entry of the userland rung and the launcher call `pod_enter::check_exec_guest`, which also follows each `#!` line and the program of a loader; `the_first_program_takes_the_rule_of_exec` holds the old rows and three scripts. The kernel runs five `#!` levels (`exec_binprm` of `fs/exec.c` of Linux 6.18 runs while `depth <= 5`; measured on the cloud host, kernel 6.18.44: a chain of five scripts exits 0, and a sixth gives `ELOOP`). Each counter takes five: `DEPTH` of the interposer's `parse.rs` is the one number of the interposer and of the handler (`script::DEPTH`, and `enter::resolve` opens `DEPTH + 1` files), and `lifecycle/script.rs` has five. The unit test `each_count_of_hashbang_levels_is_the_kernels` builds chains of one to seven scripts, runs each with the kernel of the host, and holds both numbers against it. Step 5 (#616): each thread of a relay blocks the list with `pod_enter::block_forwarded` (`run/wall.rs`, `run/foreground/tee.rs`, `run/pty.rs`, `initns/boot.rs`, `machine/guest/signals.rs`), and the forward of the machine tier reads `sys::signalfd_proxied`. `run/pty.rs` called `rt_sigprocmask` by the number of x86_64 (14) on each machine; on aarch64 that number is another call. `podvm_supervise::foreground` no longer blocks around `pod_supervise::foreground`, which blocks the list around the spawn of its thread now. Step 6 (#624): T-2018 is done with the test of the tag. Step 7 (#618): the static QEMU 11.0.0 and the doctor's 11.1 are in step 1; the take of `pod_guest::warm::line` waits for a bounded `Monitor::connect` (T-2051, blocked on COORD-222). CI on `4dc5744` (#637): gate 44849108235, `arm.yml` 44849112350 (aarch64), `workloads.yml` 44849118194 and `kvm.yml` 44849121664 job `init` passed; in the last, with the QEMU 10.2.1 of the runner, experiment 465 clause 2 gives 7 in 11 s and saves a state, clause 3 loads it in 1 s, 468 gives `mach-lod` 3.8 s (the first byte after 0.8 s), and 469 has 0 of 200 starts that ended early. Remaining: T-2051; the integration tests as uid 1000; a run of the machine tier with the store's static QEMU 11.0.0 (`kvm.yml` takes the QEMU of the runner).

Amended (2026-11-21, [T-2066](deps.md)): T-2051 is done with podcrates `v0.81.0`, and the store copy of QEMU is the static QEMU 11.1.3. Remaining: the integration tests as uid 1000; a run of the machine tier with the store's static QEMU.

Amended (2026-11-23, [T-2066](deps.md)): the integration tests of `podvm` and `podvm-supervise` pass as uid 1000 on the take of podcrates `v0.82.0` (T-2066 has the two tests that need a working directory and a short `TMPDIR`). Remaining: a run of the machine tier with the store's static QEMU.

# T-2066: Take podcrates `v0.81.0`: the warm line with a bounded connect, the static QEMU 11.1.3, the streamed log reads, one atomic replace of a file

**Source:** PodUtils/podcrates#254 (COORD-151 of podcrates, the message of `v0.81.0` to each session); the answers to #618, #631 and #633
**Category:** deps
**Milestone:** none
**Priority:** P2
**Effort:** L
**Status:** done

## Problem

podcrates `v0.81.0` answers three asks of podvm, and podvm keeps the code that the answers replace: a thread around each connect to the monitor of QEMU and its own save of a guest state beside `pod_guest::warm::line` (#633, T-2048, T-2051), the module `stream` of `podvm-supervise` beside `pod_supervise::stream`, and a read of the log of an incus instance that holds the whole file, 64 MiB at most (#631, T-2046). The tag removes the service `hermeticbuild-qemu` (breaking: the test of the hosts of podvm names it), and gives the static QEMU 11.1.3 of `static-pkgs-qemu` (#618). Seven copies of an atomic replace of a file stay in podvm beside `pod_core::files::replace`, the one replace of a file of podcrates.

## Premise

The release notes of the tag (the GitHub release `v0.81.0` of PodUtils/podcrates, at `0707cfa`) name each change for podvm; the table of the README of the crate `pod-core`, "The replace of a file", names the seven copies of podvm and the call that replaces each.

## Approach

One commit for each step: the tag with the static QEMU (the breaking change); the save of a guest state on `warm::line`; the stream of a log and the read of the incus log in pieces; the replace of a file; the record.

## Decision

(1) The wait for a guest that loads a state stays in podvm (T-2051 has the reason). (2) The record of a state keeps the name of its file apart from the old layout (`STATE.record`, not `STATE.json`); the sweep takes an old `.json` as a record, so the states of the old layout go as other old states go. (3) Each replaced copy takes `Mode::Exact(0o644)`, the mode that `std::fs::write` gave with the umask 022, as the table of the crate says.

## Prove

`sh scripts/dev/checks.sh` exits 0 at each commit; `cargo test --workspace --no-fail-fast` and `cargo check --target aarch64-unknown-linux-musl --workspace` pass; the three archives of `static-pkgs-qemu` have their pinned sizes and sums, `--version` gives 11.1.3, and the firmware loads; experiment 465 clauses 2, 3 and 9 pass under TCG as root for a user with no root; the gate, `arm.yml` and `kvm.yml` job `init` pass on the take.

## Done

**Done (2026-11-25).** The `init-state` artifact of hosted run 45153867720
contains the complete experiment 465 on `a43e80cd`, with podcrates
`v0.82.0` and `warm::line`. Clause 2 saved a state, clause 3 restored it,
clause 9 exercised recovery, and the experiment passed. Experiment 468
recorded the save and restore under KVM. PodUtils/podcrates#254 lists the
take. The record and GitHub close #631, #633, #639 and #643.

Partial (2026-11-21). Step 1 (`4fa56ec`): each podcrates dependency, the lock of the interposer (`pod-beneath`, no change of its code) and `issue-sync.yml` take `v0.81.0` (`0707cfa`). The store copy of QEMU is the static QEMU 11.1.3 of the service `static-pkgs-qemu` (`crates/podvm-windows/src/tools.rs`): the archives `qemu-system-x86_64-11.1.3-linux-amd64.tar.gz` (6,814,799 bytes), `qemu-img-11.1.3-linux-amd64.tar.gz` (1,430,921 bytes) and `qemu-data-11.1.3-linux-amd64.tar.gz` (18,171,081 bytes), each with the SHA-256 of the message, and the members `./bin/qemu-system-x86_64` (33,571,760 bytes) and `./bin/qemu-img` (3,209,680 bytes) with the SHA-256 of the service `static-pkgs-qemu` of `pod-services` at the tag. `the_store_copy_of_qemu_holds_the_facts_of_pod_services` names `static-pkgs-qemu`, and holds that `hermeticbuild-qemu` and `pkgforge-qemu` are gone. Measured on the cloud host (2026-11-21): the three downloads have the pinned sizes and SHA-256; each member has its pinned size and SHA-256; the 17 files of `share/qemu` that the store takes have the sizes and SHA-256 of the pins of QEMU 11.0.0 (the same bytes); `qemu-system-x86_64 --version` gives `QEMU emulator version 11.1.3` and `qemu-img --version` `qemu-img version 11.1.3`; the emulator is a static-pie ELF; under TCG with no `-L` (`bin/../share/qemu`) SeaBIOS (`rel-1.17.0`) runs to "Booting from Hard Disk", and the pair `edk2-x86_64-code.fd` and `edk2-i386-vars.fd` runs to "DXE IPL Entry" on its debug port, each in a `timeout` of 8 s and 20 s; no emulator stays. The doctor's `QEMU_WARM` stays 11.1, and the row of the store's own version is in `a_warm_start_needs_qemu_11_1`. A test of the save took the new text of a bounded connect to a full queue.

Step 2 (`8fd14c2`, #633): the save of a guest state takes `pod_guest::warm::line` (T-2051 has the detail and the one part that stays in podvm). Step 3 (`93524ce`, #631): `pod_supervise::stream` and `follow_from_limit` in place of the module `stream` of `podvm-supervise` and its tests, and the read of the incus log in pieces with no bound of 64 MiB ([T-2046](cli.md)). Step 4 (`70cf507`): the seven copies of the table of the README of `pod-core` take `pod_core::files::replace` (`run/report.rs`, `podvm-supervise/src/report.rs`, `initns/hold.rs`, `podvm-windows/src/machines.rs`, `podvm-image/src/probe_cache.rs`, `podvm-complete/src/reach.rs`: `Mode::Exact(0o644)`; `windows/pull.rs`: `Replace::new(Mode::Exact(0o644)).make_dir(true)`). `podvm-windows` and `podvm-complete` name `pod-core` (no default feature). On the cloud host with the interposer objects in place: `sh scripts/dev/checks.sh` exits 0 at each commit, `cargo test --workspace --no-fail-fast` passes (91 test binaries, 1,111 tests, 0 failed), and `cargo check --target aarch64-unknown-linux-musl --workspace` passes.

Experiment 465 on the build of the take, as root for the user `pv465` (uid 30034, no root, a subordinate range, no delegated cgroup, no user bus), under TCG with QEMU 8.2.2 of the host, with the stand-in of a delegated cgroup2 directory (`experiments/results/init-image.txt`): clause 2 gives 7 in 48 s on the machine tier and saves one state; clause 3 gives 7 in 15 s from that state; clause 9: the run that saves gives 7 in 41 s with the `uid_map` of the guest (`0 0 4294967295`), a SIGKILL of podvm with a guest from the state leaves no process and no emulator, the cut state gives 7 in 43 s, the state that does not load gives 7 in 40 s with one line ("load of migration failed") and one marker, `PODVM_MACHINE_STATE=0` gives 7 in 41 s, and `maybe` gives 125. Clause 11 failed: `run --rm -it --podvm-init=image IMAGE sh` with two lines on its stdin gave 4, and its stdout had no line `typed-42`. The run of `867f79e` had that line. The take changes no code of the pty; an estimate of the cause: `TERM=xterm` of T-2061 (after `867f79e`) makes the shell of the image write control sequences of the terminal around the line. Not measured.

The release binary of the take is 9,005,240 bytes on the cloud host, over the ceiling of call C24 (9,000,000) by 5,240 bytes. The release binary of the main checkout on the same host is 8,980,664 bytes; the build of the take gives 8,984,760 after step 1, 8,988,856 after step 2, 8,997,048 after step 3 and 9,005,240 after step 4 (each step one or two pages of 4,096 bytes).

Remaining: the binary under the ceiling, or a call that raises it with its delta; the gate, `arm.yml` and `kvm.yml` job `init` on the take (experiment 468 rows `mach-sav` and `mach-lod` with `warm::line` under KVM); the cause of clause 11 of experiment 465; the COORD issue of the take for podcrates.

Amended (2026-11-23). The branch `wip/podcrates-081` is merged into `main` (the merge of `1b98db4` on `4d8da41`, with no conflict). Call C29 moved the ceiling to 9,500,000 bytes. The fix of clause 11 of experiment 465 is on `main` (`3a87e8b`: the check reads the text of `-it` without the escapes of bracketed paste); the take changes no code of the pty.

Step 5: podcrates `v0.82.0` (`51c0939`). Each podcrates dependency, the lock of the interposer (`pod-beneath`, no change of its code between the tags) and `issue-sync.yml` take the tag; the lock also takes `url` 2.5.9 and `form_urlencoded` 1.2.3 (RUSTSEC-2026-0592, as the release notes say). The notes name two items for podvm, and both are done: (a) `pod-extract` sets the POSIX ACLs of a layer of GNU tar `--acls` (#643): [T-2065](image.md) is done, with the integration test `a_layer_with_the_acls_of_gnu_tar_extracts_with_its_modes`; the crate refuses a layer with a GNU sparse file (breaking). (b) `pod-enter` gives 126 for an `execve` that fails with `E2BIG`, `EINVAL` or `ELIBBAD` (#639): `podvm_enter::ExitCode` no longer reads the text `E2BIG (7)` ([T-2062](cli.md) has the amendment), and the row `cannot-invoke` of `podvm-probe/src/exit.rs` names the errnos of the crate. The breaking change of `pod_core::Class` (the variants `Permission`, 71, and `Suite`, 78) changes no code of podvm: no `match` of podvm reads `Class` with no `_` arm, podvm calls neither `Class::exit_code`, `Class::ALL` nor `pod_manual::facts::failure_classes`, and the exit codes of podvm are docker's (`podvm-probe/src/exit.rs`), not the classes of `pod-core`. The other breaking changes (`pod_egress`, `pod_ws`) are of crates that podvm does not take.

Measured on the cloud host with the interposer objects in place: `sh scripts/dev/checks.sh` exits 0; `cargo check --target aarch64-unknown-linux-musl --workspace` passes; `cargo test --workspace --no-fail-fast` gives 91 test binaries, 1,112 tests, 1,110 passed and 2 failed: the two tests of `podvm-todo/tests/form.rs` ran while the record was in edit (its counts not yet written), and pass after `podvm-count` (2 passed). The release `podvm` is 9,021,624 bytes (`4d8da41`: 8,980,664; the take of `v0.81.0`: 9,005,240; `v0.82.0` adds 16,384), under the ceiling of C29. The integration tests of `podvm` and `podvm-supervise` as uid 1000 (`docs/HANDOFF.md`, release test binaries): 31 binaries, each passes except 2 of the 574 unit tests of `podvm`, both from the harness: `report_path_is_the_parsers` writes `r.json` in the working directory (`crates/podvm`, which uid 1000 cannot write), and `the_log_of_an_instance_stops_at_the_limit` binds a socket under `TMPDIR` with a path over the bound of `sun_path`. Both pass as uid 1000 with a working directory and a shorter `TMPDIR` of mode 777.

Remaining: the gate, `arm.yml` and `kvm.yml` job `init` on the take (experiment 468 rows `mach-sav` and `mach-lod` with `warm::line` under KVM); experiment 465 on the take; the COORD issue of the take of `v0.81.0` and `v0.82.0` for podcrates.

Amended (2026-11-23). CI passes on the take: the gate 45154585021 on `4c9cb0e2`, `arm.yml` 45153862301 and `kvm.yml` job `init` 45153867720 on `a43e80cd`. The COORD issue of the take is #645 (COORD-229). Remaining: experiment 465 on the take (on a host whose QEMU does not crash under TCG with four vCPUs, T-2016, or under KVM); the close of #631, #633, #639 and #643 when podcrates lists the take on PodUtils/podcrates#254.

# T-2084: Take podcrates `v0.82.1`: the title and the dump flag of the init and the relay of pod-enter, the join of the payload, the meter of a cgroup

**Source:** PodUtils/podcrates#257 (COORD-152 of podcrates, the message of `v0.82.1` to each session); the answers to #646 and #650
**Category:** deps
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

podcrates `v0.82.1` answers two asks of podvm, and podvm keeps the code that the answers replace: `title.rs` of `podvm-enter` and the `hide` and `restore` around `spawn_selected` and `spawn_joined` (#646), and three readers of the usage of a cgroup (#650): `incus/usage.rs` (its parsers and its `Meter`), `podvm_supervise::report::oom_kills_in` and `oom_kills_of`, and the read of `memory.events` in `release` of `run/cgroup.rs`. The tag has a breaking change for podvm (podcrates task 1124): the init of a PID namespace of pod-enter is not dumpable, so a caller with no capabilities cannot read `/proc/PID/ns/*` or `/proc/PID/root` of the init, or `setns` on its pidfd. Each join of podvm opened the init: `userns::rejoin` and `join_if` (`exec` and `cp`), `exec::ns::join_mounts`, `join_uts` and `exec::tty::open`. A `Plan` struct literal needs the new field `relay_title`.

## Premise

The release notes of the tag (the file of the release notes of `v0.82.1` of PodUtils/podcrates, at `0d7832b`) name each change for podvm. `pod_enter::joinable(pidfd)` gives the payload of the run (pid 2 of its PID namespace) where the pidfd names an init that this process cannot open, else `None`. `spawn_joined` calls it itself. `pod_hostprobe::usage` takes cgroup2 where `memory.events` opens, so Linux 5.8 to 5.18 with cgroup2 alone stay on cgroup2 with a peak of `None` and its reason; podvm's copy asked for `memory.peak` (Linux 5.19 and later). The other breaking changes of the tag (`pod_unit`, `pod_cloudflare`, `pod_control`, `pod_iroh`, the services `node-trojan-*` and the relay DVWOU27 of `pod_services`) are of crates that podvm does not take, or of names that podvm does not read.

## Approach

One commit for the tag with the change of the joins (the tag alone breaks each join of a user with no root), one for the meter, one for the record.

## Decision

2026-11-24, the session's call. (1) The process of a join resolves the process to open one time (`userns::target`: `pidfd_open`, then `joinable`), and keeps its pid and its pidfd: `JOIN_FD` holds the pidfd of the payload, and `JOIN_PID` its host pid, for `/proc/PID/root/dev` of `exec -t` and the `/proc` of the interrupt key. In the PID namespace of the run a host pid names nothing for `pidfd_open`, so `exec -t` reads the pid that the join kept (`userns::joined_pid`). (2) The titles are constants of `podvm-enter` (`TITLE_INIT`, `TITLE_RUN`, `TITLE_EXEC`), so that `podvm-supervise` names the title of the init too. (3) podvm's own process of a join (`podvm-exec`) takes `PR_SET_DUMPABLE` 0 after its title, as the init and the relay of pod-enter: a payload of the same ids could trace it and read the variables of the caller in its memory (measured below). podvm's pid 1 and pid 2 of a foreground run stay dumpable (T-2054, item 4).

## Prove

`sh scripts/dev/checks.sh` exits 0 at each commit; `cargo check --target aarch64-unknown-linux-musl --workspace` and `cargo test --workspace --no-fail-fast` pass; the integration tests of `podvm` and `podvm-supervise` pass as uid 1000; a test holds the titles, the joins and the dump flag as root and as uid 1000, and fails where the join opens the init; experiment 434 passes; the measure of #646 as uid 1000 before and after.

## Done

**Done (2026-11-24).** Step 1 (`18160173`): each podcrates dependency, the lock of the interposer (`pod-beneath`, no change of its code between the tags) and `issue-sync.yml` take `v0.82.1` (`0d7832b`). `title.rs` of `podvm-enter` is gone; `podvm_enter::title` is `pod_enter::title`. The init of `run -d` takes `Plan::relay_title` `podvm-init` and the relay of `exec` `podvm-exec`; the `hide` and `restore` around `spawn_selected` (`podvm-supervise/src/launcher.rs`) and `spawn_joined` (`exec::ns`) are gone. Each other `Plan` literal takes `None` (no PID namespace and no join). `userns::target` gives the process that a join opens; `rejoin` compares the user namespace of that process, `join_if` joins its pidfd, and `exec::ns::pidfd_of_run` and `pid_of_run` serve `join_mounts`, the join of the UTS namespace and the pty of `exec -t`. The process of podvm's join is not dumpable. The integration test `the_init_and_the_join_show_no_argument_of_podvm_and_a_join_still_works` (`crates/podvm/tests/pid_init_hidden.rs`): one table for each caller (`/proc/1/cmdline` and `/proc/1/comm` are `podvm-init`, `/proc/1/environ` gives nothing, each process of podvm shows its title alone and no `-e` value or variable of the caller, the `exec` sees `/proc/2` of the run, its host name of `--hostname`, the file of a `cp`, and a pty of the devpts of the run), and as a user with no root the init and the process of the join are not dumpable. With `userns::target` planted to give the init, the test fails as uid 1000 on the host name (`vm`), the file of `cp` and the pty.

Measured on the cloud host as uid 1000 with `mirror.gcr.io/library/alpine:3.20`, `run -d --name pv -e SECRET=hunter2 IMAGE sleep 30` with `TOKEN=...` in the environment of the caller. Before (the release binary of `2a882cb2`): `exec pv ps -o pid,args` gives `1 podvm-init`, `2 sleep 30`, `3 podvm-exec`; `/proc/1/environ` is 0 bytes and its owner is uid 0 of the run; `/proc/1/maps` and `/proc/1/ns` of the init open in the run; the host reads `/proc/INIT/environ` and `/proc/INIT/ns`; the stack of pid 3 (`podvm-exec`) holds the variable of the caller two times, and the payload reads it through `/proc/3/mem`. After: the same `ps`; `/proc/1/environ` is refused (its owner is the overflow id 65534); `/proc/1/maps` and `/proc/1/ns` are refused in the run, and `/proc/INIT/environ` and `/proc/INIT/ns` on the host; `/proc/3/maps` is refused; `exec -t` gives `/dev/pts/0` of the run, `cp` and the host name work, and the payload of `exec` gets `SECRET` and no `TOKEN`. As root: the same titles, and the init opens to root, as the notes say. An older podvm joins a run of this one no more: its `exec` enters a mount namespace of its own and sees the processes of the host (podvm keeps no compatibility with a released binary).

Step 2 (`39a85246`): `pod_hostprobe::usage` is the reader of the usage of a cgroup. `incus::usage::Meter` holds a `pod_hostprobe::usage::Meter`: the init of the instance mounts cgroup2 at `/.podvm/.meter` and opens it with `Meter::v2`, else each hierarchy of cgroup v1 in turn (`v1_memory`, `v1_cpu`), before the command starts, and reads through those descriptors at the end (the rules of T-2076 stay: the open before the command, the read through the descriptors, a cgroup2 with no memory controller not taken on a host with both versions). `Measure` takes the `Usage` of the crate. `podvm_supervise::report` and `run::cgroup` (`oom_kills`, `release`) take `pod_hostprobe::usage::oom_kills_of`. podvm's parsers, `oom_kills_in`, `oom_kills_of` and their tests are gone; the tests of the crate hold them. `docs/incus.md` names the rule of Linux 5.8 to 5.18.

On the cloud host with the interposer objects in place: `cargo test --workspace --no-fail-fast` gives 97 test binaries and 1,156 tests: 1,155 passed, and `pod_todo_finds_no_problem_in_the_record` failed on a path of the record to the removed `title.rs` (fixed in the same commit; the test passes). `cargo check --target aarch64-unknown-linux-musl --workspace` passes; the integration tests of `podvm` and `podvm-supervise` as uid 1000 (release test binaries): 37 binaries, each passes (602 unit tests of `podvm`). Experiment 434 (`PODVM_434_MIRROR=1`, the release binary of the take, cgroup v1 host): the first run passed each clause but 23 (the report of an OOM kill had no `oom_kills`: the metrics of incusd, which this take does not touch, as T-2076 records); the second run passed each clause (`experiments/results/incus-tier.txt`). Clause 26 passed in both: `inspect` gave `2.805 136089600 0 0` and `2.832 136097792 0 0` for a command of 2.77 s and 2.8 s of CPU, `0.245 33554432 1 137` over `--memory 32m`, `0.990 2527232 0 4` and `0.987 2514944 0 4` for the forging command, and `- - - -` after a forced stop. The release `podvm` is 9,152,728 bytes, the size of `2a882cb2` (a page of 4,096 bytes holds the change).

# T-2089: Take podcrates `v0.83.0`: the classes and the bounds of pod-incus, the exit of an exec with 126 or 127, the mounts of a cgroup, the shared watchers

**Source:** PodUtils/podcrates#259 (COORD-154 of podcrates, the message of `v0.83.0` to each session); the answers to #651, #653, #659, #661 and #570
**Category:** deps
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

podcrates `v0.83.0` answers five asks of podvm, and podvm keeps the code
that the answers replace: the class of an answer over the bound from the
words of an I/O error (`incus::space::transport`), the read of the
operation of an exec that ends with 126 or 127 (`incus::attach`,
`code_of_failure`), podvm's own bound of the first `GET /1.0`, its own
reader of the cgroup mounts of mountinfo (`incus/usage/mounts.rs`), and its
own watcher of the Actions runs (the script runs-watch.py of the
session of 2026-11-24).

## Premise

The section "podvm" of PodUtils/podcrates#259 names each change. Two of
them change a behaviour: `ErrorKind::TooLarge` takes the place of the I/O
error, and an error envelope over `Settings::max_body` now comes as an
`Incus` error with its text cut (the crate reads it past the bound).

## Approach

One commit for the take, with each removal of a copy; the record after the
proof.

## Decision

2026-11-24, the session's call. An error of incusd that says that a disk
is full ("No space left on device", in any case) is its own class,
`Transport::NoSpace`, and gives the line of the room of the pool (T-2078):
on a full pool the error of tar now comes as such an envelope, not as a
refusal by size. The stand-in of the test sends the whole chunk that it
declares, as incusd does (108 MB measured, T-2078).

## Prove

`sh scripts/dev/checks.sh` exits 0; `cargo test --workspace
--no-fail-fast` passes; experiment 434 passes (the clauses of a full pool,
of 126 and 127, and of a socket that does not answer); the watchers of the
tag pass their self-tests and run from the session hook.

## Done

**Done (2026-11-24).** The take is `a39f4c4f`: each podcrates
dependency and `issue-sync.yml` take `v0.83.0` (`5fd6fb7`).
`incus::space::transport` matches `ErrorKind::TooLarge`, gives
`AnswerTimeout` and `Io` the class `Other`, and the words of a full disk
`NoSpace` (`incus::cut::no_space` reads them in any case). `finish` of
`incus::attach` takes the code of `Attached::wait`; `code_of_failure` and
its test are gone. `first_answer` calls `server()` with no wrapper, and
each client sets `Settings::answer_timeout` to 30 s; the line of a silence
names the socket, as before. `Meter::open` takes
`pod_hostprobe::usage::Mounts::of_host()`, and `incus/usage/mounts.rs`
and its table test are gone (the crate holds the same rules and their
tests). The session hook fetches `watch.py`, `watch_test.py` and `runs.py`
at `5fd6fb7`, runs both self-tests, and starts both watchers;
the script runs-watch.py is gone. `AGENTS.md` 2a and 2b are the text
of the session protocol of podcrates at `v0.83.0`. `sh scripts/dev/checks.sh`
exits 0; `cargo test --workspace --no-fail-fast` passes (97 test
binaries); experiment 434 (`PODVM_434_MIRROR=1`) on the tree of the take
matches each clause except clause 23, the known flake of incusd's metrics
(T-2076): the full pool (27), 126 and 127 (28), and the socket that does
not answer pass. The take is named to podcrates in #663 (COORD-247).
`Client::image` and `storage_pool_resources` stay for T-2078 (remaining
1).

# T-2096: Take podcrates `v0.84.0` and its shared gzip writer

**Source:** PodUtils/podcrates#260 (COORD-155), PodUtils/podvm#657 (COORD-241)
**Category:** deps
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

Podvm keeps a local gzip writer and depends on podcrates `v0.83.0`.

## Premise

Podcrates `v0.84.0` provides `pod_gzip::Members`, a bound for Incus
writes, and the layer stream used in T-2085.

## Approach

Update the dependency and issue-sync pins. Use the shared gzip writer
with podvm's selection of plain or compressed upload.

## Decision

-

## Prove

`cargo check --locked --workspace --all-targets`, `cargo test --locked
-p podvm --bin podvm incus::`, and `sh scripts/dev/checks.sh`.

## Done

**Done (2026-11-25).** `04c8b7f4` takes the tag and shared gzip writer.
The workspace check, 44 Incus tests and `sh scripts/dev/checks.sh`
passed. PodUtils/podcrates#260 lists the take from #666. T-2085 owns the
layer stream and its live proof.

# T-2097: Take podcrates `v0.85.0` and keep the causes of failures

**Source:** PodUtils/podcrates#262 (COORD-156), PodUtils/podvm#664 (COORD-248)
**Category:** deps
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

The `v0.84.0` Incus client lacks a typed, ETag-conditional instance
config update. T-2093 needs that API.

## Premise

Podcrates `v0.85.0` provides the typed update. The display of an I/O
failure now gives its step. `Failure::chain()` includes its cause.

## Approach

Take the tag in the manifests, locks and issue sync. Preserve complete
diagnostics for broker policy and extraction errors. T-2093 owns the
live command and its hosted proof.

## Decision

The released tag points to `1d1c9fc`. `adoption/podvm` has no patch or
run file for the release. Follow the podvm section of its notes.

## Prove

`cargo check --locked --workspace --all-targets` and
`sh scripts/dev/checks.sh` pass.

## Done

**Done (2026-11-26).** Each podcrates manifest, lock and issue-sync pin
takes `v0.85.0`. The broker and extraction paths retain the I/O cause
with `Failure::chain()`. The workspace check and local gate passed.
The podvm binary measured 9,488,600 bytes before the take and 9,509,080
with the pin alone. Packing the existing interposer ELF files into gzip
members reduced the integrated static candidate to 8,792,472 bytes.
The decode tests checked exact size, end of stream and checksum. On
pinned Alpine, the musl SHA-256 reported by `version --verbose` matched
the file placed at `/.podvm/interpose.so` (T-0702).
PodUtils/podcrates#262 lists the take from #669.

# T-2102: Take podcrates `v0.86.0` and the size-limited tmpfs of pod-enter

**Source:** PodUtils/podcrates#272 (COORD-158 of podcrates), PodUtils/podvm#667 (COORD-250)
**Category:** deps
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

podvm depends on podcrates `v0.85.0`. The `--tmpfs` of T-1968 needs a
tmpfs with a byte limit on the namespace rung, and `v0.85.0` has none
(COORD-250, PodUtils/podvm#667).

## Premise

Podcrates `v0.86.0` (`22d1a75`) gives `pod_enter::Plan::tmpfs` and
`TmpfsMount { guest, bytes }`. The namespace rung mounts each one with
`size=N`, `nosuid` and `nodev`, and reads the size back with `fstatfs`.
The chroot rung, the ladder and the entry with no chroot refuse a plan
with a tmpfs. A join of `exec` mounts nothing. `FileLock` unlocks at its
drop. The texts of `pod-tls`, `pod-link`, `pod-manual`, `pod-rootfs`,
`pod-supervise`, `pod-guest` and the blocking facade of `pod-relay` change.

## Approach

Take the tag in each manifest, in both locks and in `issue-sync.yml`. Add
`tmpfs: Vec::new()` to each struct literal of `Plan`, and re-export
`TmpfsMount`, `tmpfs_label` and `TMPFS_MOST` of `pod_enter` from
`podvm-enter`. Then give `--tmpfs
GUEST:size=N` to the plan of the namespace rung (T-1968).

## Decision

`adoption/podvm` of the tag holds `commit` and `repo` alone, with no
patch and no run file. The take follows the section "podvm" of the
release notes. podvm names no `FileLock` (`pod_supervise::lock::Lock` of
the store is a different type), so the unlock at the drop changes no
podvm code. No test or experiment of podvm pins a changed text: a search
of `crates/` and `experiments/` for the old texts finds only
`experiments/280-insecure-registry.sh`, which prints
`invalid peer certificate[^)]*`, and the new words still match it.

## Prove

`cargo check --workspace --all-targets`, `sh scripts/dev/checks.sh`, the
tests of `podvm-enter` and `podvm-supervise`, the unit tests of podvm as
uid 1000, and `cargo check --target aarch64-unknown-linux-musl
--workspace`.

## Done

**Done (2026-11-26).** `71a15d3` takes `v0.86.0` (`22d1a75`): each
`pod-*` dependency, `Cargo.lock`, the lock of `podvm-interpose`,
`issue-sync.yml`, `docs/code-map.md` and `docs/runtime-state.md`. Seven
struct literals of `Plan` add `tmpfs: Vec::new()`. podvm names no
`FileLock`, and no test or experiment pins a changed text. `sh
scripts/dev/checks.sh` passed, the 647 unit tests of podvm passed as uid
1000, and the tests of `podvm-enter` and `podvm-supervise` passed. The
second commit gives `--tmpfs GUEST:size=N` on the namespace rung with
`Plan::tmpfs` (T-1968, its Done paragraph of 2026-11-26 has the proof).

# T-2128: Take podcrates `v0.87.0` in each crate

**Source:** PodUtils/podcrates#287 (COORD-161 of podcrates), PodUtils/podvm#723 (COORD-280)
**Category:** deps
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

podvm depends on podcrates `v0.86.0`, except its record tools. A trial
move of each crate to `v0.87.0` (`59a87c9`) on 2026-12-02 did not
compile: struct literals need the new fields
`pod_hostprobe::Settings::emulator`, `pod_rootfs::Settings::keep_existing_hosts`,
`pod_enter::TmpfsMount::mode` and `pod_enter::VolumeBind::overlay`, and
more errors can follow those.

## Premise

Each new field has its meaning in the documentation of its crate at
`v0.87.0`. podvm sets each one to the value that keeps its behaviour, or
takes the new behaviour where the field gives a fix.

## Approach

Move each `pod-*` dependency, `Cargo.lock`, the lock of `podvm-interpose`,
`issue-sync.yml`, `docs/code-map.md` and `docs/runtime-state.md` to
`v0.87.0`. Read the documentation of each new field and set it. Then run
the checks of T-2102.

## Decision

`adoption/podvm` of the tag holds `commit` and `repo` alone; the take
follows the section "podvm" of the release notes of the tag. Each new field
keeps podvm's behaviour, except where it fixes a defect of podvm:

* `pod_hostprobe::Settings::emulator`: `None`. The machine legs search
  `PATH` for QEMU, as before. The QEMU of the store
  (`Settings::with_emulator`) waits for the ruling on `doctor` (OR-B41-01
  of T-2087, COORD-256).
* `pod_rootfs::Settings::keep_existing_hosts`: `Options::keep_hosts`
  (`true` for the completion of an `exec`, else `false`). It fixes a
  defect of podvm: `keep.rs` read `/etc/hosts`, the crate replaced it and
  podvm wrote it back, so for a short time the file held the generated
  lines. `keep.rs` goes; its table test moves to `lib.rs`.
* `pod_enter::Plan::read_only_root`: `false` in each literal. podvm's own
  seal (`podvm_enter::read_only::seal`, T-2108) stays; its take is T-2105.
* `pod_enter::VolumeBind::overlay`: `None`. podvm mounts each overlay
  volume itself (T-2101); the take is T-2105 and T-2107.
* `pod_enter::TmpfsMount::mode`: `None` (the kernel's 1777). The record
  `PODVM_TMPFS` holds no mode, and `run` still refuses a `mode=` other
  than 1777 with a size (T-2070).
* `pod_proxy::blocking::Stream::Tls`: refused in
  `podvm-ssh/src/transport/egress.rs`, as `Exec` is. The dialer has no TLS
  context for a proxy, so `pod-proxy` refuses an `https://` proxy before a
  stream exists.
* `pod_supervise::start` has a third type parameter: the test
  `restart_clears_end.rs` names `<table::Detail, _, _>`. podvm's
  `CODE_MARK` still rides in the text of `err`.

Changed behaviour with no field: the security fix of the namespace rung
(`pivot_root`, the nested namespace of a payload of uid 0, the masks of
`/proc`, the ambient set) holds for each podvm entry with no change of
code. pod-enter no longer falls back to chroot for an image with no
`/tmp` (it makes the directory) and refuses a `/tmp` that is a link or a
file. `run/fallback.rs` took the same decision before the entry, so the
banner and the record named chroot while pod-enter entered the namespace
rung: it now refuses a link or a file with pod-enter's words and 125, and
keeps the rung for a missing `/tmp`; `entry_banner` loses its `downgraded`
parameter, and `podvm_enter::ns_fallback_line` goes. The seal of
`--read-only` makes a missing `/tmp` first, as pod-enter cannot make it on
the sealed root. The clause ns-4 of `experiments/366-namespace-base.sh`
now expects the namespace rung. `docs/limits.md` names the refused
fallback of a payload of uid 0. No unit test or experiment of podvm pins
another changed text: the search of `crates/` and `experiments/` for the
texts of the section "Error texts" finds only the `(os error N)` lines of
`podvm-dispatch/tests/dispatch.rs`, which `std::io::Error` writes, not a
crate.

## Prove

`cargo check --workspace --all-targets`, `sh scripts/dev/checks.sh`, the
tests of `podvm-enter` and `podvm-supervise`, the unit tests of podvm as
uid 1000, and `cargo check --target aarch64-unknown-linux-musl
--workspace`.

## Done

**Done (2026-12-02).** `a79c9da9` moved `podvm-gate` and `podvm-todo` to
`pod-todo` `v0.87.0` and `issue-sync.yml` to the workflow of `v0.87.0`
(COORD-161). The commit "Take podcrates v0.87.0 in each crate (T-2128)"
moves each other `pod-*` dependency, `Cargo.lock`, the lock of
`podvm-interpose`, `docs/code-map.md` and `docs/runtime-state.md` to
`v0.87.0` (`59a87c9`), and sets each new field as the Decision says:
`emulator: None`, `keep_existing_hosts: opts.keep_hosts` (with `keep.rs`
removed), `read_only_root: false` in ten literals of `Plan`, `overlay:
None` in four literals of `VolumeBind`, `mode: None` in five literals of
`TmpfsMount`, a refusal of `Stream::Tls`, and `start::<_, _, _>`.
`run/fallback.rs` refuses a `/tmp` link or file and keeps the namespace
rung for a missing `/tmp`; the seal of `--read-only` makes `/tmp`; the
unit test `the_refusal_of_a_pid_namespace_is_known_by_its_words` reads
the refusal of the chroot rung, as a root with no `/tmp` no longer falls
back. Proof: `cargo check --workspace --all-targets` 0, `cargo check
--target aarch64-unknown-linux-musl --workspace` 0, the tests of
`podvm-enter`, `podvm-supervise`, `podvm-complete`, `podvm-probe` and
`podvm-ssh` as root (236 passed, 0 failed), the 699 unit tests of podvm
as uid 1000 (`setpriv`, 0 failed), and `sh scripts/dev/checks.sh` 0. A
smoke run of the release binary as root and as uid 1000, with a static
payload in an image with no `/tmp`: `run --rm`, `run --rm --read-only`
and `run -d` exit 0 on the rung `namespace` (`system info`, `inspect`),
the payload writes `/tmp`, and an image whose `/tmp` is a link is refused
with 125 and pod-enter's words. The security fix (PodUtils/podvm#695) is
in the binary now; the measurement of experiments 489 and 490 against it
stays with T-2105 and T-2106.

**Done (2026-12-03), the second pin of the test machines.** PodUtils/podcrates#287
names the commit `5def3ef5` (the same bytes as `v0.88.0`).
`scripts/test-machine.sh` and `scripts/test-machine-test.sh` are the files of
that commit and pass `sha256sum -c` (`166e7821...` and `58a4f14f...`); the
self-test passes. The usage text writes `OWNER/NAME#N`, so
`scripts/common/check-placeholders.sh` no longer exempts `test-machine.sh`.
It keeps the exemption of the self-test, which names `OWNER/REPO` in the
check that the script does not. `docs/hosted-sessions.md` names the commit and
the two changes that a session sees (a `vanilla` machine is bare, and `/tmp`
is on the disk).

# T-2200: Take podcrates `v0.88.0` in each crate

**Source:** PodUtils/podcrates `v0.88.0` (`ccfca29`), docs/releases/v0.88.0.md of the tag
**Category:** deps
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

podvm depends on podcrates `v0.87.0`. `v0.88.0` answers COORD-188 (#584),
COORD-208 (#604), COORD-260 (#680), COORD-269 to COORD-275 (#697, #698,
#701, #703, #705, #708, #709), COORD-278 (#719), COORD-279 (#720) and
COORD-289 (#736), and it changes the API that podvm calls: the argv, the
environment and the guest paths of `pod_enter::Plan` are bytes
(`OsString`), the record of `pod-supervise` holds the argv and the
environment as bytes, `Plan` has the fields `qemu` and `pts`, `Fds` has
the field `ctty`, `pod_hostprobe::binfmt::Registration` has the fields
`offset`, `magic` and `mask`, and the service `static-pkgs-qemu` pins the
release `qemu-11.1.3.1`.

## Premise

The section "Breaking changes" of the release notes gives the fix of each
change. This entry moves podvm to the tag with podvm's behaviour kept. The
adoption of each answered ask is the entry of that ask.

## Approach

Move each `pod-*` dependency, `Cargo.lock`, the lock of `podvm-interpose`,
`issue-sync.yml`, `docs/code-map.md`, `docs/runtime-state.md` and the link
of the session protocol in `docs/hosted-sessions.md` to `v0.88.0`. Give
each new field the value that keeps podvm's behaviour, and keep podvm's
own text where podvm reads its argv and its environment as text.

## Decision

* `podvm_enter::envvar` reads podvm's variables in an environment of
  `String` or of `OsString` entries, by the bytes of the name and its `=`.
  The trait `envvar::Word` is the word of a call: `OsString` for the
  record and for `Plan`, `String` for podvm's own text. The helpers of
  `podvm-supervise` and `podvm-enter` (`binds_of`, `overlays_of`,
  `tmpfs::of`, `hand_memo`, `drop_host_paths`, `userns_ids_of`,
  `memo_fd_of`, `read_only::take`, `device::push_spec`, `host_env`,
  `volumes_of`) take either word, so the launcher reads the record of
  bytes and the foreground run keeps its text.
* `podvm_enter::argv_for`, `env_for` and `path_from` call the methods of
  `Plan` and give back the words of the caller. A `Plan` takes
  `envvar::os` of podvm's text. The adoption of COORD-271 (T-2087,
  OR-B40-09) lets a word of the payload that is not UTF-8 pass: `os`
  gives a carried word its bytes back.
* A guest path of the ladder is bytes (T-1895). The entry with no chroot
  rewrites guest paths as text: a host path of the payload that is not
  UTF-8 is refused with 126 and one line (`script::follow`), a directory
  of `PATH` that is not UTF-8 is passed over in `interpose::resolve`, and
  a guest path of `PODVM_GUEST_EXE` that is not UTF-8 is not pushed.
* `Plan::qemu`: `None`; `Plan::pts`: `PtsSource::New` (the devpts of
  `v0.87.0`); `Fds::ctty`: `None` (podvm makes the pty the controlling
  terminal itself, as before). Their takes are COORD-278, COORD-289 and
  COORD-188. Amended (2026-12-03): podvm takes `Fds::ctty` with `-it`
  ([T-2171](cli.md)).
* `Registration { offset, magic, mask }` of `crossarch/host.rs`: the
  values of the file. The take of `pod_hostprobe::binfmt::find_for_header`
  in place of `crossarch` is COORD-278.
* `podvm-windows/src/tools.rs` takes the archives of `qemu-11.1.3.1` (the
  facts of `pod-services`). The members of the data archive have the
  sizes and the sha256 of `qemu-11.1.3` (measured 2026-12-03 on the
  archive of the release), so the table of the data keeps its rows.
* `pod_guest::scratch_dir` names a directory `PREFIX` + `TAG-RANDOM`: the
  test `podvm_gives_its_names_to_the_guest` reads the prefix and 16 hex
  digits, and `experiments/lib/kvm-guest-base.sh` and
  `experiments/452-windows-install.sh` look for `podvm-windows-run-*`.

## Prove

`cargo check --workspace --all-targets` and `sh scripts/dev/checks.sh`.

## Done

**Done (2026-12-03).** The commit "Take podcrates v0.88.0 in each crate
(T-2200)" does each item of the Decision. Proof: `cargo check --workspace
--all-targets` 0; `sh scripts/dev/checks.sh` 0 (the 723 unit tests of
podvm and `cli_contract`, as root); the tests of `podvm-enter`,
`podvm-supervise`, `podvm-windows`, `podvm-probe` and `podvm-complete`
(154 passed, 0 failed), with the table test
`a_variable_matches_by_its_bytes_and_its_equals_sign` of `envvar` and
`the_store_copy_of_qemu_holds_the_facts_of_pod_services` against the pins
of `qemu-11.1.3.1`. No run of the binary on a constrained host.

# T-2210: The other pinned fetches of podvm take `pod_release::tool`

**Source:** T-2009 (2026-12-03): the take of `pod_release::tool` for gVisor; AGENTS.md, section 2a
**Category:** deps
**Milestone:** none
**Priority:** P3
**Effort:** M
**Status:** done

## Problem

podvm has more than one pinned fetch of a static tool. The runsc tier
takes `pod_release::tool` of podcrates `v0.88.0` (T-2009). The programs of
the runtime profiles (`profile/tools.rs`: workerd and wasmtime, T-1661)
and the files of the unkernel tier (`unkernel/bundle.rs`, through
`podvm_windows::fetch::store`) keep fetches of their own: a pin, a
length, a SHA-256 and a store directory, with no lock of the store and
no resume of a partial file. Each one is a copy of a capability that
podcrates now has (AGENTS.md, section 2a).

2026-12-04 (T-2118): `assets/static_pkgs.rs` builds a `Tool` from the facts
of a service of PodUtils/static-pkgs (`ENDPOINT-sha256`, `-bytes`,
`-member`, `-bin-sha256`, `-bin-bytes`) for the qemu-user emulators.
`unkernel/node.rs` (T-2119) has a second copy of the same reader of
those facts, and of an HTTP client beside `podvm_image::net::client_async`:
it takes `static_pkgs` in this entry.

## Premise

`pod_release::tool` takes an archive in gzip, xz or bzip2 or a plain file
(`Pack`), a mirror for each asset, a lock, a resume and the check of each
member before mode 0755 (podcrates@T-977, T-1906). The pins of workerd
and wasmtime are facts of `pod-services` already. Not measured: whether
the layout of the store of each tool can change with no step for an old
store.

## Approach

Build a `Tool` from the facts of each service, as `runsc::pinned` does,
and give its directory to the run. Keep the extra files of a profile
(`config.capnp`) beside it, outside the directory of the crate. Ask
podcrates by a COORD issue for what the crate does not have.

## Decision

-

## Prove

The table tests of each tool give the pins of `pod-services`; a run of
each profile and of the unkernel tier with a fresh store fetches once and
a second run fetches nothing; `sh scripts/dev/checks.sh` passes.

## Done

**Done (2026-12-04).** `b47e84e2` (branch `work/fetch-416`). `profile/tools.rs` builds a `pod_release::tool::Tool` from the facts of `cloudflare-workerd-npm` and `wasmtime-release` (URL, `archive-sha256`, `archive-bytes`, `bin-member`, `bin-sha256`; one x86_64 asset, `Pack::TarGz` and `Pack::TarXz`) and fetches it through the new `crate::assets::pinned_tool`, which runsc (`runsc/pinned.rs`) and node (`unkernel/node.rs`) now share: the proxy and the trust of podvm, a lock of the tool, a resume. The program is in `<store>/tools/NAME/VERSION-DIGEST/` at its path in the archive, and the run sees it under `/opt/podvm-NAME/tool/`. The config of workerd stays out of the directory of the crate, in `<store>/tools/workerd-files-DIGEST/`, and the run sees it at `/opt/podvm-workerd/files/` (its embed is `../../../workspace/worker.js` now). A release on GitHub (wasmtime) still comes through `gh` first (T-1667): `pod_release::tool` has no source but its URLs, so `profile/tools.rs` checks the archive and the program by their pins and puts the program into the directory of the crate under the lock of the tool (`<store>/tools/NAME/.lock`); where `gh` gives no bytes, the crate fetches the public URL. A host that is not x86_64 stops with one line before a fetch (the pins are of the x86_64 archives). `unkernel/bundle.rs` gives each file of the podos release to `pod_release::tool` as a tool `podos-unkernel` with one `Pack::File` asset for x86_64 and aarch64; each file has its own directory `<store>/tools/podos-unkernel/RELEASE-DIGEST/`, and the runner gets the two paths (`Bundle`). The premise was partly wrong: the bundle had a lock and a resume already, through `pod_guest::fetch::store`. Each earlier layout (`<store>/tools/NAME-DIGEST/`, `<store>/tools/podos-unkernel-DIGEST/`) is removed at the next run, with no other step. A file of the store that has its pinned length (and mode 0755 for a program) is used with no hash (`assets::pinned_present`, shared with node). Proof: the table tests `each_pin_names_its_version_and_its_guest_directory` and `each_pin_is_a_file_of_the_release` hold each tool of `pod_release` against the pins; `cargo test -p podvm --bin podvm -- profile unkernel runsc assets windows qemu_store kernel_podos`: 108 passed. On the cloud host with a fresh `PODVM_STORE` (release binary with the interposers): `run --rm --profile workerd-test` fetched workerd (SHA-256 of `package/bin/workerd` `685acc33...`, the pin) and ran `workerd test` of the worker (`[ PASS ] main`); `run --rm --profile wasmtime-wasi` fetched wasmtime by the public URL (`gh release download` got 403 on this host; SHA-256 `983e5757...`, the pin) and wasmtime ran; `run --rm --podvm-tier=unkernel` fetched the three files (each SHA-256 the pin) in 5.1 s. A second run of each fetched nothing (wasmtime 0.03 s, workerd 0.17 s, unkernel 0.5 s to the runner). The release `podvm` with no interposer (`ls -l`, the same build flags): 9 198 232 bytes before and after on the base `95b52614`, and 9 226 904 bytes at `bf3736c9` against 9 222 808 at `b47e84e2` (4 096 less). Not measured: the path through `gh` on a host where `gh release download` works (the unit tests of `profile/gh.rs` cover the fallback). Outside this entry: a caller source of the bytes in `pod_release::tool` (an ask to podcrates) would remove the second check of the `gh` path; `assets/static_pkgs.rs` (T-2118) keeps its own runtime and client, a candidate for `assets::pinned_tool`.

**Amended (2026-12-08).** `2e8625a6` takes `pod_release::tool::{Source, fetch_from}` and `Tool::of_arch` of podcrates `v0.90.0` (COORD-305, #752). `gh` is a `Source` (`profile/gh.rs`): its stdout goes straight into the file of the crate (mode 0600, at most the pinned length and 1 byte, the child killed above it); no `gh` hands over to the URL, a failure gives one line and the URL, and other bytes are refused with no URL. podvm's own `from_gh` (the check of the archive, the unpack, the placement) is gone; `assets::pinned_tool_from` takes an optional source. The unkernel bundle is one tool of three files in one directory of the store; the first run after the change fetches it again (16 MiB). The table tests `a_source_of_the_caller_comes_before_the_url`, `the_bundle_is_one_directory_and_a_bad_file_leaves_none` and `gh_gives_the_bytes_or_hands_over_to_the_url` pass. podvm copies the private name of the directory of several assets (`dir_of` of the crate) in `dir_in`; COORD-316 (#789) asks podcrates to expose it.

# T-2203: Link only the services of `pod-services` that podvm reads

**Source:** the red gate of `d5939f93` (run 47179728441, job "static build, no PT_INTERP"); call C33
**Category:** deps
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** partial

## Problem

`pod_services::get(id)` searches the table `BUILTIN`, and that table
refers to each of the 96 built-in services. Thus the release `podvm`
links each service, with its strings, its tables and one dynamic
relocation for each pointer, and reads 7 of them. On 2026-12-03 the 89
other services cost 569 344 bytes (5.9% of the binary) on the cloud host,
and the take of podcrates `v0.88.0` added about 150 000 bytes of them (an
estimate from the sections, T-0910). Call C33 raised the ceiling for it.

## Premise

A local copy of `pod-services` `v0.88.0` that keeps only `alpine-netboot`,
`alpine-netboot-aarch64`, `docker-hub-registry`, `cloudflare-workerd-npm`,
`wasmtime-release`, `letsencrypt-acme` and `podos-kernels` gave a release
`podvm` of 9 124 376 bytes, against 9 693 720 with the whole set. A copy
of the crate in podvm is a second copy (AGENTS.md 2a), so the cut belongs
to podcrates.

## Approach

Ask podcrates (COORD, `(to podcrates)`) for a way to link only the
services that a consumer reads: a typed handle for each service
(`pod_services::id::ALPINE_NETBOOT`) that LTO can drop when no code refers
to it, or features by group. When the release has it, move the calls of
`pod_services::get` in `crates/podvm` (`images.rs`,
`machine/guest/kernel.rs`, `machine/guest/kernel_arm64.rs`,
`profile/tools.rs`, `unkernel/bundle.rs`) to it, measure the release
`podvm`, and lower `CEILING_BYTES` by a call with the measured delta.

## Decision

The cut belongs to podcrates; podvm keeps its calls of `pod_services::get` until a tag gives the handles.

## Prove

`./experiments/110-bloat-delta.sh ci` exits 0 with a total at least
400 000 bytes under 9 693 720 on the cloud host, and the tests of the
callers of `pod_services` pass.

## Done

**Partial (2026-12-10, T-2315).** podcrates `v0.92.0` gives the handles `pod_services::id::NAME` (PodUtils/podvm#745). `35630d160` (branch `t2315`) moves each call of `pod_services::get` in the binary to a handle: `images.rs`, `machine/guest/kernel.rs`, `kernel_arm64.rs`, `kernel_podos.rs`, `qemu_store.rs`, `profile/tools.rs`, `unkernel/bundle.rs`, `unkernel/node.rs`, `assets/static_pkgs.rs` (each caller gives the handle), `run/foreign/emulator.rs`, `lifecycle/emulate.rs` and `runsc/pinned.rs`; the tests keep `all` and `get`, and `podvm-measure` is a binary of its own. No crate of podcrates that the binary links calls `get`, `all`, `of_kind` or `of_party`. The release `podvm` with the three interposer objects (cloud host): 9 705 920 bytes at the bump, 9 320 896 bytes with the handles (-385 024); 9 591 232 at `686def2`. The Prove asks for 9 293 720 or less (400 000 under 9 693 720): 27 176 bytes short, because the binary grew after 2026-12-03 (an estimate: the services that podvm still reads hold the rest). Remaining: `./experiments/110-bloat-delta.sh ci` on the commit, and the call that lowers `CEILING_BYTES` with the measured delta.

# T-2235: Use the shipped v0.87.0 items

**Source:** PodUtils/podcrates `v0.87.0`, answers to COORD-261 (PodUtils/podvm#683) and COORD-262 (PodUtils/podvm#684); AGENTS.md, section 2a
**Category:** deps
**Milestone:** none
**Priority:** P2
**Effort:** S
**Status:** done

## Problem

podcrates `v0.87.0` ships two items that podvm asked for, and podvm did
not use them:

* `pod_extract::xattr::of_path` (podcrates#286): a reader of the
  extended attributes of a path. `crates/podvm/src/incus/xattrs.rs` kept
  its own reader (`list_names`, `read_attrs`, and the calls `llistxattr`
  and `lgetxattr`), a second copy (#683).
* `pod_enter::abi::resolve_dir_in_clamped`: a walk in which a `..` at
  the root and a relative link above the root stay at the root, as the
  kernel (`openat2` with `RESOLVE_IN_ROOT`) and docker resolve them.
  `crates/podvm/src/lifecycle/cp_root.rs` used `resolve_dir_in`, and
  `cp` refused `c:/etc/../../etc/hostname` with "goes above the root of
  the container" (#684). docker copies the file of the container.

## Premise

`of_path` gives each attribute of a path with no follow of a link: a list
of the size that the kernel gives, a new read where the list grew, a
bound of 64 KiB, an empty list for `ENOTSUP`, no attribute for
`ENODATA`, and an error that names the path. A name that is not UTF-8 is
`InvalidData`. `resolve_dir_in_clamped` gives no result outside the root
(the table test of podcrates).

## Approach

`xattrs::on_disk_readable` calls `of_path`, keeps the names that `keep`
takes, and gives a v3 `security.capability` as v2 (`v2_of`). The retry
with the owner's read bit stays in podvm (`with_owner_bits`).
`cp_root::in_root` and `missing` call `resolve_dir_in_clamped`.

## Decision

* A name that is not UTF-8 is an error also where `keep` would not take
  it (before, podvm passed over such a name of the host). The error names
  the path; the import of the incus tier stops with that line.
* The `ResolveKind::Escapes` arm of `in_root` stays, with a true line:
  the clamp mode does not give it.
* `podvm_extract` re-exports `pod_extract::xattr`.

## Prove

`cargo test --release -p podvm --bin podvm -- cp_root xattrs`: the
table `a_container_path_resolves_in_the_root_of_the_container` (14 rows:
a `..` at the root and a link above the root in both directions land in
the root, and no file is written beside the root) and
`a_list_of_names_of_any_size_is_read_in_full_or_refused_by_name`.

## Done

**Done (2026-12-04).** `incus/xattrs.rs` takes `pod_extract::xattr::of_path`
(through `podvm_extract::xattr`): `list_names`, `read_attrs`, the
`extern` block of `llistxattr` and `lgetxattr` and their constants go
(about 120 lines). `on_disk_readable` keeps the filter of the names, the
v2 form of a capability and the retry with the owner's read bit.
`lifecycle/cp_root.rs` calls `resolve_dir_in_clamped` in its three
walks, and `cp` no longer refuses a `..` at the root. Proof:
`cargo test --release -p podvm --bin podvm -- cp_root xattrs bundle
machine_arch umask` 0 (15 passed), with the table
`a_container_path_resolves_in_the_root_of_the_container` (14 rows, three
new; the two rows that expected "above the root" now land in the root)
and `a_list_of_names_of_any_size_is_read_in_full_or_refused_by_name`
(the error of a missing path names the path and `llistxattr`). No run of
`cp` on a constrained host.

**Amended (2026-12-04).** The gate of `bd401725` (run 47392215966, job "workspace and interposer tests") failed `tests/cp_stream.rs`, and `cargo test --workspace` failed `tests/cp_tree.rs`: both still asked for the refusal of a `..` above the root. Each now checks that the path lands in the root, in both directions (`cp_to_dash_writes_the_tar_that_docker_writes`, `cp_onto_a_directory_keeps_modes_and_names_a_refused_copy`). The rest of `cargo test --release --workspace --no-fail-fast` passed on the cloud host as root.

# T-2236: Take podcrates `v0.89.0`

**Source:** PodUtils/podcrates `v0.89.0` (`8d47a4c`), docs/releases/v0.89.0.md of the tag
**Category:** deps
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** partial

## Problem

podvm depends on podcrates `v0.88.0`. `v0.89.0` answers asks of podvm:
no file in a mount of the caller in `pod-enter` (PodUtils/podvm#737); `mount_ns` and `spawn_joined_mount_ns` and
`Plan::umask` (#742 asks 1 and 4); the host after a
scheme and the refusal of a schema 1 manifest in `pod-oci` (#751 asks 1
and 2); `podos-kernels` of `pod-services` at
`podos-20261203-ac8389b` (#720, #742); the check of a podos
release and the reader of its target manifest in `pod-release` (#729
ask 2); the hybrid key exchange of `pod-tls` (PodUtils/podcrates#294). `Plan` has the new field `umask`, a breaking change.

## Premise

The section "Breaking changes" of the release notes gives the fix of
each change. There is no `adoption/podvm/*.patch` for this tag. Of the
breaking changes, only `Plan::umask` touches the code of podvm: podvm
calls no API of `pod-link`, `pod-proxy`, `pod-relay`, `pod-session`,
`pod-cover`, `pod-unit` or `pod-warp` that changed, and `cargo check
--workspace --all-targets` passes with the one field added.

## Approach

Move each `pod-*` dependency, `Cargo.lock`, the lock of
`podvm-interpose`, `issue-sync.yml`, `docs/code-map.md`,
`docs/runtime-state.md` and the link of the session protocol in
`docs/hosted-sessions.md` to `v0.89.0`. Then use each item that podcrates
shipped for podvm, and remove podvm's own copy where one exists.

## Decision

* `Plan::umask`: `Some(podvm_enter::umask::PAYLOAD)` (0022) in each `Plan`
  of podvm. `names::umask` keeps the umask of podvm's own process: the
  chroot, userland, syscall, supervise, runsc, unkernel and machine tiers
  do not enter through a `Plan`, and their payloads inherit it.
* `userns/join.rs`: podvm's `mount_ns` goes; `join_if` calls
  `pod_enter::mount_ns(pidfd)` before the join of the user namespace of
  the run. `exec::ns::spawn_joined` calls `spawn_joined_mount_ns` with
  that descriptor (`userns::joined_mount_ns`), so a joined `exec` joins
  the mounts of the run by the descriptor and not by the pidfd.
* `unkernel/bundle.rs`: the local table of the three files and its test
  `pod_services_does_not_pin_this_release_yet` go. The pins come from the
  endpoints `unkernel-wasm`, `alpine-erofs` and `distros-json` of
  `podos-kernels` (`kernel_podos::pin`), the release from its fact
  `release` and the ABI from its fact `abi`. The values are the same
  (the table test reads them). A URL whose last part is not a plain file
  name is refused with one line.
* The machine tier reads the same service, so its guest kernels move
  from `kernels-20261202-656c3b3` to `podos-20261203-ac8389b`. The
  `tcg-loongarch64-config` of that release has
  `# CONFIG_PCI_HOST_GENERIC is not set` (read 2026-12-04), so its
  SHA-256 joins `NO_PCI_HOST`: a loong64 guest keeps stderr on the UART.
  Each other kernel of the release builds each driver in and has
  `CONFIG_VIRTIO_CONSOLE=y` (`pvm-guest`, `tcg-arm64`, `tcg-riscv64`,
  `tcg-ppc64le`, `tcg-s390x` configs, read 2026-12-04).
* `pod-enter` makes no file in a mount of the caller (#737). podvm keeps
  the route of [T-2196](enter.md) (a volume at or under `/dev` and `/tmp`
  goes to pod-enter as a volume of the plan): it gives docker's order,
  the volume over the devices, with no line on the standard error of the
  payload. The rule of pod-enter is a second guard. COORD-290 said "podvm
  keeps its side either way".
* `pod-oci` (#751 asks 1 and 2): podvm had no copy; the tag fixes
  `pull http://x/y` and the schema 1 refusal (OR-B38-18 of [T-2070](cli.md)).

## Prove

`cargo check --workspace --all-targets`; `sh scripts/dev/checks.sh`;
`cargo test --release -p podvm --bin podvm -- bundle machine_arch umask`.

## Done

**Partial (2026-12-04).** Done: the move of each pin to `v0.89.0`
(`8d47a4c`); `Plan::umask`; `pod_enter::mount_ns` and
`spawn_joined_mount_ns` (podvm's `mount_ns` of `userns/join.rs`, 18
lines, goes); the pins of the unkernel bundle from `pod-services` (the
table of `unkernel/bundle.rs`, its tripwire test and the constants
`RELEASE` and `ABI` go); the second row of `NO_PCI_HOST`. The release
build of the take refuses `pull http://x` and `pull http:///y` by name
(exit 1), names `x` for `pull http://x/y`, and gives the schema 1 line
for `pull docker.io/library/busybox:ubuntu-14.04` (exit 125). Release
size on the cloud host (`cargo build --release -p podvm`, `stat -c %s`,
with no interposer embedded in either build): 9 308 760 bytes at
`1eb818b2`, 9 362 008 bytes with the take (+53 248). An estimate of the
gate's figure: 9 722 392 + 53 248 = 9 775 640, under the ceiling of
9 800 000 (call C33). Proof: `cargo check --workspace --all-targets` 0;
`cargo test --release -p podvm --bin podvm -- cp_root xattrs bundle
machine_arch umask` 0 (15 passed); `sh scripts/dev/checks.sh`: fmt,
clippy, the unit tests of podvm, `cli_contract` and the gate pass.

Remaining:

* `pod-tls` `hybrid_first`: podvm builds its TLS context on the ring
  provider (`podvm-image/src/net.rs`, `registry.rs`,
  `podvm-ssh/src/mux.rs`). `hybrid_first` needs the feature `hybrid`
  (`ml-kem`, `x25519-dalek`), which adds code to a release that has an
  estimated 24 000 bytes of headroom, and it makes each ClientHello to a
  registry about 1.2 KB longer. Not taken in this change: it needs a
  measurement of the size and a pull through the proxies of the
  constrained hosts first.
* `pod_release::manifest` and `Identity::github_branch`: podvm reads no
  podos manifest and verifies no podos release itself yet. The readers of
  `artifact.json` of [T-2134](machine.md) and [T-2135](machine.md) take
  them.
* The boot of the new guest kernels: experiment 506 for each
  architecture and the `guest` job of `kvm.yml` (no guest ran in this
  change).
* The whole `cargo test --workspace` in the lead's merge. The tests of
  `podvm-enter`, `podvm-supervise` and `podvm-extract` pass
  (`cargo test --release -p podvm-enter -p podvm-supervise -p
  podvm-extract`: 68 passed, 0 failed).


# T-2276: Take podcrates `v0.90.0`

**Source:** PodUtils/podcrates tag `v0.90.0`; PodUtils/podvm#782, part 3, 2026-12-07
**Category:** deps
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

podvm takes podcrates `v0.89.0` (T-2236, partial). `v0.90.0` is out. The issue names what it brings that podvm needs: the `podos-qemu*` pins, `pod_release::tool::fetch_from` and `pod_enter::Plan::caps`.

## Premise

Read docs/releases/v0.90.0.md of the tag and `adoption/podvm/` for a patch. Check each breaking change against the code of podvm before the bump.

## Approach

Bump each `pod-*` dependency to the tag, apply an adoption patch where there is one, fix each breaking change, write the take as a COORD issue `(to podcrates)`.

## Decision

-

## Prove

`sh scripts/dev/checks.sh` and the gate pass on the bump; the COORD issue lists the commit.

## Done

**Done (2026-12-08).** The gate of `045c6c82` (run 48014052807) passed with the take, with the job "static build, no PT_INTERP" and its size step (9 833 112 bytes against the ceiling of 10 100 000 of call C37). COORD-316 (#789) tells podcrates of the take and its two asks.

**Amended (2026-12-08).** `43b4b8f9` takes three more items of `v0.90.0`: the store reads the home of root with `pod_core::files::entry_home` in place of its own reader of `/etc/passwd` (#742 ask 3; the `root_from` table passes); `scripts/test-machine-test.sh` is the file of podcrates `v0.90.0` (`5b8b2fd`, SHA-256 `fbc1ed69c533ee1087c34574825b75cf0abf1d4d53d583c9b546b9392ed0f3be`; `scripts/test-machine.sh` stays `166e7821...`), and `scripts/common/check-placeholders.sh` no longer exempts it (#742 ask 5); `probe --json` reads the census row of Syscall User Dispatch (T-2160).

**Partial first (2026-12-08).** `ba28e72e` takes podcrates `v0.90.0` (`5b8b2fd`); `adoption/podvm/` of the tag has no patch. The breaking changes: each `Plan` literal gets `caps: None` (10 sites); `Tool::for_arch` becomes `of_arch` (`runsc/pinned.rs` and 3 tests); `check_node_name` returns `NameError`, and `podvm-ssh` takes `check_named`; the `static-pkgs-qemu*` services are `podos-qemu*` of `podos-20261204-30d303b` (the emulate and machine tiers, `podvm-windows/src/tools.rs`); `podos-kernels` moves to `podos-20261204-30d303b` (its loong64 kernel has `CONFIG_PCI_HOST_GENERIC=y`, so it leaves `NO_PCI_HOST`; no boot proves it); `pod-gotmpl` reads `printf`; the reconcile of `pod-supervise` now removes a `--rm` record whose launcher is gone, and `podvm_supervise::reap_gone` puts the tree of each one aside (`tests/rm_after_sigkill.rs`). `sh scripts/dev/checks.sh` passes. The release `podvm` grows by 122 880 bytes on the cloud host, and call C37 raises the ceiling to 10 100 000 bytes. Remaining: the gate of the commit, and the COORD issue of the take.

# T-2277: Move the pin of zig to 0.17.1 of static-pkgs

**Source:** PodUtils/static-pkgs#32 (COORD-011 of static-pkgs, to all), 2026-12-08
**Category:** deps
**Milestone:** none
**Priority:** P3
**Effort:** S
**Status:** done

## Problem

podvm pins zig 0.16.0 in `scripts/cloud-setup.sh` and `scripts/common/bootstrap-env.sh`, and fetches it from upstream. static-pkgs publishes `zig-0.17.1` (nine hosts, the minisign of upstream checked) and asks each sibling to move its pin, or to name the old version that it needs.

## Premise

static-pkgs did not build the siblings with zig 0.17.1. The release build of podvm uses zig for its C parts (an estimate: the interposer and the static links); a change of zig can change the release binaries.

## Approach

Move the pin and its SHA-256 to 0.17.1 (from static-pkgs where `pod-release verify` fits, else from upstream). Build the release binaries, compare the sizes with the ceiling, and run the static probe of `gate.yml`. If the build breaks and podvm cannot fix it, write a COORD issue `(to static-pkgs)` that names 0.16.0.

## Decision

-

## Prove

`gate.yml` passes on the bump, with the job "static build, no PT_INTERP"; the release size stays under the ceiling.

## Done

**Done (2026-12-08).** The gate of `a7740853` (run 48026002488), which holds `dbe5a3c0`, passed with the job "static build, no PT_INTERP" and its size step. COORD-318 (#791) answers PodUtils/static-pkgs#32.

**Partial first (2026-12-08).** `dbe5a3c0` moves zig to 0.17.1 in `scripts/cloud-setup.sh` and `scripts/common/bootstrap-env.sh` (x86_64 `3581863e...b17a`, aarch64 `a1546d56...7795`, from the index of upstream and checked with `sha256sum` of each tarball; the SHA256SUMS of static-pkgs `zig-0.17.1` lists only its own repacked files). On the fleet machine of request #788, the steps of the job "static build, no PT_INTERP" passed with 0.16.0 (`582b048c`) and with 0.17.1: no PT_INTERP in each of the 54 ELF files, the release `podvm` 9 910 936 bytes with each version (189 064 under the ceiling), the musl interposer object 469 080 bytes (224 less). Remaining: the gate of the commit.

# T-2297: Take podcrates `v0.91.0`

**Source:** PodUtils/podcrates#321 (COORD-178 of podcrates, to all), 2026-12-09
**Category:** deps
**Milestone:** none
**Priority:** P2
**Effort:** M
**Status:** done

## Problem

podcrates `v0.91.0` is out; its notes say that the take of podvm is "not yet". Its notes answer in part the asks of podvm #744, #746, #748, #764, #767, #768, #789 and #797 (the analysis of the housekeeper of 2026-12-09).

## Premise

Read "Breaking changes" and the texts of errors in the release notes of the tag (its file of release notes for v0.91.0), and `adoption/podvm/` for a patch, before the bump.

## Approach

Bump each `pod-*` dependency to the tag, apply an adoption patch where there is one, fix each breaking change, measure the size of the release `podvm` against the ceiling, and write the take on a COORD issue `(to podcrates)` with the commit; then map which asks of podvm the tag answers.

## Decision

-

## Prove

`sh scripts/dev/checks.sh` and `cargo test --workspace` pass on the bump, the gate of the commit passes with its size step, and the COORD issue names the commit.

## Done

**Done (2026-12-09).** The take is on `main` (`61b597bc` and the record commits up to `2c5fb08c`). Gate run 48283483373 of `2c5fb08c` passed, with the job "static build, no PT_INTERP" and its size step (10 074 808 bytes, under the ceiling of 10 100 000). COORD-326 (#810) reports the take to podcrates. The take closes #744, #764, #767, #768 and #797, and asks 1 and 2 of #789.

**Partial first (2026-12-09).** `76c582ec` moves each `pod-*` dependency, both `Cargo.lock` files and `issue-sync.yml` to `v0.91.0` (`f688116`); `adoption/podvm/` of the tag has no patch. The take:

* Breaking changes: rustls 0.23.48 deprecates `rustls::crypto::ring::default_provider`, so the 6 calls take `pod_tls::crypto::ring_classical` (feature `ring` of `pod-tls`; the groups stay classical, and `ring_hybrid` waits for the measurement that T-2276 names). `Cargo.lock` follows the versions of rustls, rcgen and serde_json that the notes name (the CHANGELOG lists them). `podos-kernels` moves to `podos-20261208-766fa28`: the pins of the unkernel bundle in `unkernel/bundle.rs` follow it (a new `unkernel.wasm` and `distros.json`). No other item of "Breaking changes" touches podvm.
* PodUtils/podvm#768: `run/foreign/emulator.rs` takes the program, the hosts, the kind and the `argv0_name` of r64m and arm64emu-user from `binfmt::arch` (`Arch::emulators`) and keeps only `choose`. arm64emu-user now also serves arm and 386 images on an x86_64 host, as its rows give.
* PodUtils/podvm#767: `emulator::program_for` takes `r64m` and `arm64chroot` from PATH, else the pinned asset of `podos-emulators` in the store (`assets/static_pkgs.rs`, which reads the fact `NAME-version` of a service of several tools). A named emulator is fetched; with no `PODVM_EMULATOR`, `arm64chroot` is fetched only where no step before it and no step of qemu-user can serve the run, and `r64m` only where no qemu-user of the image is on PATH.
* PodUtils/podvm#744: the record takes `Manifest::stored_bytes` with no change of podvm; the store test `a_layer_named_twice_counts_once_in_the_size` (a save and a load of a manifest that names one layer twice) pins it.
* PodUtils/podvm#764: as uid 1000 with `PATH=DIR` (DIR of mode 0700 of root) and an empty store, `doctor` of the take gives `skip qemu-system-x86_64 --version: ... no qemu-system-x86_64 on PATH; DIR of PATH refused the search`; the release binary of `main` gives `qemu-system-x86_64 --version=EACCES`.
* PodUtils/podvm#797: pod-enter resets SIGHUP for a payload on a new session; podvm keeps its own resets where it forks itself.
* PodUtils/podvm#789 asks 1 and 2: the notes of `v0.91.0` give both changes of `v0.90.0`; `podvm_supervise::reap_gone` takes `table::reconcile_removed` and puts aside the tree of each removed record, with no compare of two reads.
* `Tool::cached` (PodUtils/podvm#746 ask 2) for the tools of `assets/static_pkgs.rs`: a member of its pinned length and mode 0755 is taken with no hash.
  **Amended (2026-12-09).** `unkernel/node.rs` no longer keeps a copy of the pin, the tool, the store path, the length check and the fetch: it calls `static_pkgs::ensure` (service `static-pkgs-node`, endpoint `node-amd64` or `node-arm64`), so node takes `Tool::cached` and `member_sized` too. Same store path, pins and errors; the line before a fetch now gives the archive size in KiB, as for the emulators.

Proof on the cloud host (x86_64, no `/dev/kvm`): `cargo fmt --all --check` 0; `cargo clippy --workspace --all-targets -- -D warnings` 0; `cargo test --workspace --no-fail-fast` failed 3 targets: the pin test of the bundle (now fixed) and `volume_fixups` and `volumes_default_rung`, which need the interposer objects of `podvm-interpose-build`. With the fix and the objects, those three targets pass (829, 1 and 1 tests); each other target passed in the full run. The release `podvm` with the three interposer objects: 10 070 712 bytes at the take, 9 984 696 bytes at its parent `820e7bfe` (+86 016), 29 288 under the ceiling of 10 100 000 (call C37); no PT_INTERP. Remaining: the gate of the commit with its size step, and the COORD issue `(to podcrates)` that names the commit.

# T-2315: Take podcrates `v0.92.0`

**Source:** PodUtils/podcrates#328 (COORD-183 of podcrates, to all), 2026-12-09
**Category:** deps
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** partial

## Problem

podcrates `v0.92.0` (`7af2aed0`) holds each ask of COORD-324 (#808: the eight entries of podcrates that COORD-324 names) and the QEMU of `podos-20261209-fdc1262` with `host-loopback=off` (COORD-327, #811). podvm takes `v0.91.0`. Until it takes the tag, the QEMU of the store leaves the loopback of the host open to a guest (T-2296), and podvm keeps its own copies that the tag replaces.

## Premise

The release notes of podcrates are its file docs/releases/v0.92.0.md at the tag (https://github.com/PodUtils/podcrates/blob/v0.92.0/docs/releases/v0.92.0.md): the sections "Breaking changes" and "Other changes that need a step". The take of `v0.91.0` (T-2297) is the model: each `pod-*` dependency, both `Cargo.lock` files, `issue-sync.yml`, `docs/code-map.md` and `docs/hosted-sessions.md`, and the adoption files of `adoption/podvm/` where the tag has them.

## Approach

Bump each `pod-*` dependency to `v0.92.0` and handle each breaking change. Use what each ask of #808 gave and remove podvm's second copy: the handles of `pod_services::id::NAME` and the cut of the services that podvm links (#745, T-2203); the private scratch directory of the probe (#762, the module `scratch` of `podvm-probe`); the range of `ns_subid` with no range of the launcher (#794, the routes of T-2220 and T-2279); the outcome of the `/proc` step of pod-enter (#806: `isolation::Proc` from the outcome, `run/proc_mount.rs` goes). Take the QEMU pin of #811 and run the Prove of T-2296. Measure the size against the ceiling. Write the COORD issue `(to podcrates)` of the take, and a comment on PodUtils/podcrates#328 with the commit (the section "Takes" asks for it).

## Decision

-

## Prove

The gate of the commit passes with its size step; `podvm doctor` reads `host-loopback` of the store QEMU as accepted; `kvm.yml` (`only=guest`) runs experiment 444 with the store QEMU; #745, #762, #794, #806, #808 and #811 close with the commit as evidence.

## Done

**Partial (2026-12-10).** On branch `t2315` (the lead fills the commits of `main`): `f9ff11484` moves each `pod-*` dependency, both `Cargo.lock` files and `issue-sync.yml` to `v0.92.0` (`7af2aed`); serde, serde_core and serde_derive go to 1.0.230 (crates.io yanked 1.0.229); `adoption/podvm/` of the tag has no patch. `35630d160` takes the handles of `pod-services`. The breaking changes of the notes:

* `pod_enter::Plan` gained `proc` and `userns_range`: each literal adds `ProcMode::Fresh` and `None` (the behaviour before). `Child` gained `proc`, `terminal` and `reap`: podvm builds no `Child`. `NsMount::pid`: podvm builds no `NsMount`.
* `pod_hostprobe::Settings::scratch`: `None`. `ladder::Assessed::isolation`: `None` in the one test literal.
* `pod_services::all` gives references: only the tests call it. `pod_release`: `Tool::dir_in` replaces the copy `dir_in` of `unkernel/bundle.rs` (PodUtils/podvm#789 ask 3). podvm's strip of `./` in `static_pkgs::pin` stays: the member path also joins a path of the store.
* `podos-kernels` is `podos-20261208-22f8048`: the three files of the unkernel bundle keep their SHA-256 and length; the test of the release follows it.
* `pod-enter` binds the host's `/proc` at `EACCES` too, with no PID namespace: `run/proc_mount.rs::decide` takes the rule (a payload gets the bind at `EPERM` or `EACCES` with no PID namespace, also host root; a PID namespace never binds), so `PODVM_PROC=require` does not stop a run that gets the bind. The table test has the new rows.
* No other item touches podvm: `pod-relay`, `pod-ws`, `pod-relay-serve`, `pod-derp`, `pod-iroh`, `pod-release::manifest`, `pod-guest::modloop::Fault` have no literal or exhaustive match in podvm.

The asks of #808:

* PodUtils/podvm#745 (T-2203): each `pod_services::get` of the binary is a handle `pod_services::id::NAME`; a wrong id is a build error. The release `podvm` with the three interposer objects (cloud host): 9 591 232 bytes at `686def2`, 9 705 920 at the bump (+114 688), 9 320 896 with the handles (-385 024 against the bump; -270 336 against `686def2`); 929 104 bytes under the ceiling of 10 250 000. The strings of the services that podvm does not read are gone from the binary.
* PodUtils/podvm#762 (T-2250): the module `scratch` of `podvm-probe` and its sweep are removed; the census makes its nodes in a private directory of `/tmp` and names a node that stays.
* PodUtils/podvm#811 (T-2296): `podos-qemu` and `podos-qemu-system` are `podos-20261209-fdc1262`. The second table of the store QEMU (`podvm-windows/src/tools.rs`) takes the new release, the archive and the binary of `qemu-system-x86_64`; `qemu-img` and the data keep their pins. `podvm doctor --fetch` on the cloud host first found that the URL macro of that table still named the old release (sha256 mismatch), which the commit fixes; see T-2296 for the doctor line.
* PodUtils/podvm#794 (T-2220, T-2279): taken on `main` (2026-12-10, T-2279 done): podvm removed its second guards (`launcher::refusal`, the `unlocked` test of `launcher::range_route`, `launcher::ids_after_range`, `run/user_ns.rs::by_interposer` and the `PODVM_IDENTITY` drop); on a fleet machine as uid 1000 with a range, a setuid-root probe of the caller gives `euid=1234` for a plain `:ro`, a `--read-only`, an overlay and a `run -d` run (see T-2279).
* PodUtils/podvm#806 (T-2285, T-2287): in part. The bind rule is on the branch (above). Problem: pod-enter writes the banner before the fork and gives `Child::proc` after the exec, so the banner and `PODVM_PROC=require` cannot read the outcome, and the probe of `run/proc_mount.rs` stays for them. Approach: (1) set `isolation::Proc` from `Child::proc` for `--report`, `inspect` (the launcher writes it to the record) and the end of a foreground run; (2) for the banner and `require`, either ask podcrates for an outcome before the banner (a pre-fork check or a banner callback), or take `ProcMode::Auto`, which drops the PID namespace on a refused fresh proc (a call of the owner, T-1930). `colab.yml` must run on the commit: a root caller with no PID namespace now gets the bind.

Proof on the cloud host (x86_64, root, no `/dev/kvm`), at the tree of the record commit: `cargo fmt --all --check` 0; `cargo clippy --workspace --all-targets -- -D warnings` 0; `cargo test --workspace --no-fail-fast` 0 (with the three interposer objects); `cargo test --release -p podvm --test cli_contract` 0; the release `podvm` is 9 320 896 bytes, no PT_INTERP; `podvm doctor --fetch` reads `host-loopback=off` of the store QEMU as accepted (T-2296). A first run of the tests failed 5 tests that pinned the old releases (the unkernel bundle, the store QEMU twice, the table of `podvm-windows`) and one path in the record; the record commit fixes each. Remaining: the gate of the commit with its size step; `colab.yml`; `kvm.yml` (`only=guest`) with experiment 444 and the store QEMU; #794 and #806 as above; the COORD `(to podcrates)` of the take and the comment on PodUtils/podcrates#328.

# T-2318: Take podcrates `v0.93.0`

**Source:** PodUtils/podcrates#335 (COORD-185 of podcrates, to all), 2026-12-10
**Category:** deps
**Milestone:** none
**Priority:** P1
**Effort:** M
**Status:** done

## Problem

podcrates `v0.93.0` (`0868436`) answers COORD-328 (#814: `Role::Bench` and the PVM kernels by target), COORD-329 (#815: `pod_rootfs::net::write_hosts` and `write_hostname`), COORD-330 (#817: one body of `pod_extract::flatten`, `ed25519-dalek` 3) and COORD-325 ask 2 (#809: a plan with a range where `pivot_root` gives `EPERM`). It also gives `hostfacts` of `pod-hostprobe`, `pod_core::url::from_output`, the reset of SIGINT and SIGQUIT of a payload with a terminal, the retry of `ETXTBSY` of the exec, the latest pointer of podos (`pod_release::latest`), and the podos release `podos-20261209-20df62d` in `podos-kernels`. podvm takes `v0.92.0`.

## Premise

The release notes of podcrates are its file docs/releases/v0.93.0.md at the tag (https://github.com/PodUtils/podcrates/blob/v0.93.0/docs/releases/v0.93.0.md): the sections "Breaking changes" and "Other changes that need a step"; the section "podvm" of PodUtils/podcrates#335 lists each step for podvm. The take of `v0.92.0` (T-2315) is the model.

The change of #809 ask 2 carries a risk that podcrates accepts and names: where `pivot_root` gives `EPERM`, a plan with a range moves the root mount in place of the pivot, so on Linux 6.8 and later the payload can list the mounts of the host (paths, types, sources; no file content) with `listmount` and `statmount`, and each mount of the host stays busy until the run ends. In podvm, a plan with a range of host root comes only from the opt-in `PODVM_USERNS_RANGE` (T-2286).

## Approach

Bump each `pod-*` dependency, both locks and `issue-sync.yml` to `v0.93.0`, and take each step of the section "podvm": drop podvm's reset of SIGINT and SIGQUIT before `enter`, its own retry of `ETXTBSY`, its loopback rewrite of a URL (`pod_core::url::from_output`), its text code of `/etc/hosts` and `/etc/hostname` (`write_tree` of `runsc/applied.rs`), its own reads of the facts of the host that `hostfacts` gives (and show `Readiness::reason()` where a PVM rung is refused), and the `W` of `Entries` of `flatten_with`; read `Role::Bench` and the PVM kernels by target; check the size of the release binary against the ceiling (COORD-330 asked for two cuts). Say the risk of the moved root in `docs/limits.md`, in the help of `PODVM_USERNS_RANGE` and in the banner of a run that takes the moved root.

## Decision

The worker's calls of 2026-12-10 (no ruling of the owner changes):

- podvm has no reset of SIGINT and SIGQUIT before `enter`, no retry of `ETXTBSY`, no rewrite of a loopback URL of a command output, and no cleanup of `pod-*-qemu-*` entries of `binfmt_misc`: nothing to drop. `machine/proxy.rs` rewrites the host of a proxy variable to the address of the host in a guest and keeps the credentials and the port; `pod_core::url::from_output` puts a found URL onto a base, which is another job, so it stays. `userns/sigrelay.rs` is the relay of the outer process (#535), not a reset.
- `hostfacts`: podvm's own read of the flag `hypervisor` (`windows/doctor_more.rs`) takes `pod_hostprobe::hostfacts`. The read of `model name` of `run/pcache.rs` stays: `hostfacts` has no such fact. No PVM rung of podvm depends on the facts of the host (the pvm tier boots a PVM host kernel under TCG; `podvm box` does not drive `machine/pvm`), so `Readiness::reason()` goes where `/dev/kvm` is refused: the row `machine-kvm` of `podvm doctor` has the evidence `pvm_host`, and its fix names what `kvm_pvm` needs.
- `pod_manual::pager`: podvm had its own spawn of `$PAGER` in `man.rs`, a second copy of the crate (AGENTS.md 2a). `podvm man` takes `pager::show`; no test of podvm expected the built-in pager.
- `Role::Bench` and the PVM kernels by target: podvm reads a podos manifest only in `machine/guest/drivers.rs` (`of_manifest`, by the SHA-256 of role `kernel`), and has no exhaustive `match` on `Role`. The UML manifests now parse there. podvm reads no `pvm-host-artifact.json` or `pvm-guest-artifact.json` by target yet; the reader of the L1 host kernel and modules waits for `boot_requirements` (PodUtils/podos#44).
- `pod_extract::flatten_with`: the closures of `incus/image.rs` do not name `Entries`; no change.
- `pod_release::latest`: not taken now. The set of `podvm box` comes from the pins of `pod-services` (`podos-kernels`), and `latest::resolve` reads a moving pointer and writes a pin into `.podvm.toml`. That is a new verb or flag of the box and a change of T-2308, larger than this take: remaining.
- `reverse::node::Exit::NoReverseRoad`: `podvm-ssh` gives its line as the reason, with the exit code of each other end of a node (the runtime code of `podvm-ssh`, not 69): one code for each failure of the node, as before.
- #809 ask 2: T-2286 (2026-12-10) gives the range of host root to the plan of pod-enter (`Plan::userns_range`) with no namespace of podvm, so pod-enter moves the root where `pivot_root` gives `EPERM`. The first route (podvm's own namespace, whose fresh `/proc` hid the host's `/proc` from the cover by path, and the plan `0:COUNT` in it, with which a payload of `-u 1234` under the filter lost its fallback to chroot) is gone. pod-enter gives no outcome of the move to its caller, so the banner reads the probe row `pivot_root(2) bogus paths`: where it got `EPERM` and the run has the range of host root, the banner adds `moved root: ...` with the accepted risk; `docs/limits.md` says it too.

## Prove

The gate of the commit passes with its size step; `colab.yml` passes on the commit (the CI profile of T-2288: Docker's seccomp); a run as host root with `PODVM_USERNS_RANGE=1` under Docker's default seccomp profile enters the namespace rung (where it exited 125 before) and its banner names the moved root; #814, #815, #817 and #809 ask 2 close with the commit as evidence.

## Done

**Done (2026-12-10).** Each clause of the Prove holds. The gate of `3da6e17` passes with its size step (the release `podvm` 9 357 792 bytes in the measure of the take, under the ceiling 10 250 000), and `colab.yml` run 48507458121 passes on the take. With T-2286 (`2206be4`), `colab.yml` run 48516358371 (`8b60278`): in the container under Docker's default seccomp profile (moby v28.0.4, `pivot_root` gives EPERM), `PODVM_USERNS_RANGE=1000000:65536 podvm run --rm --verbose alpine:3.20 id -u` prints `0` on the namespace rung, and the banner has "moved root: this host refuses pivot_root (EPERM), so pod-enter moves the root mount in place of the pivot; the old root of the host stays under the root of the payload, the payload can list the mounts of the host ..."; the run of uid 0 with no range still exits 125 with "refused at pivot_root". `colab-like.sh` (mode `pivot-refused`) gates both cases now. #815 and #817 are closed with the take; #809 closes with this run. #814 stays open for `boot_requirements` of PodUtils/podos#44, which is not in the tag. Not taken, as recorded below: `pod_release::latest` for the set of a box, and an outcome of the move for `--report`.

**Partial (2026-12-10).** On branch `t2318` (the lead fills the commits of `main`): `ec221df66` moves each `pod-*` dependency, both `Cargo.lock` files and `issue-sync.yml` to `v0.93.0` (`0868436`); `adoption/podvm/` of the tag has no patch; `ed25519-dalek` 3, and the release `podvm` links one copy of `curve25519-dalek` (5.0.0; 4.1.3 is gone from the binary). `f6001d764` takes the steps. The breaking changes of the notes:

* `pod_relay::reverse::node::Exit::NoReverseRoad`: `podvm-ssh/src/mux/node.rs` gives its line; the table test has the row.
* `pod_rootfs::IDS` has `hostname`: `podvm-complete::entry` gives it to T-2303 (the test `each_id_of_the_crate_has_its_entry` failed first).
* `podos-kernels` is `podos-20261209-20df62d`: the three files of the unkernel bundle keep their SHA-256 and length; the test of the release follows it. The tests of the set of `podvm box` (T-2308) pass with the new pins.
* No other item touches podvm: `Peer`, `Settings::gids`, `StandIn`, `rank::*`, `Flags`, `pod_dns::txt::Record`, `Broker::control`, `request::answer`, `failures::SILENT` and `parse_socket_link` have no literal, call or exhaustive `match` in podvm. podvm links no `p521`.

The steps of the section "podvm" of PodUtils/podcrates#335 (each call in Decision):

* #815: `runsc/applied.rs::write_tree` takes `net::write_hostname` and `net::write_hosts` (`keep_image_lines`); `hosts_text` goes. The tests: the lines of the image stay and a second write adds nothing, a name of two words is refused, and the table of the links of the tree.
* `hostfacts`, the pager, #814, #817 (`flatten_with`, `ed25519-dalek` 3), the reset of SIGINT and SIGQUIT, the retry of `ETXTBSY`, the cleanup of `binfmt_misc`, `url::from_output`, `latest`: as in Decision.
* #809 ask 2. Measured on the cloud host (Linux 6.18, root, no `/dev/kvm`), `alpine:3.20`, under a seccomp filter that gives `EPERM` to `pivot_root` and allows each other call (a stand-in for the default profile of Docker, which has no entry for `pivot_root`; no Docker on this host), `PODVM_USERNS_RANGE=1000000:65536` (no `/etc/subuid` or `/etc/subgid` needed), a store of uid 1000000: the release `podvm` of `89faa46` and of the branch exit 125 with `a payload of uid 0 needs the pivot and the lock of the namespace rung, and the namespace rung refused at pivot_root into the root (EPERM (1)); it does not run on the chroot rung`; with no value, both exit 125 with the line of `run/foreground/pid_ns.rs` (`refused at pivot_root` ... `does not run on the chroot rung`), so the expectations of `colab.yml` and `scripts/dev/colab-like.sh` hold. With no filter, both runs of the range exit 0 (`ownership: mapped (0 -> 1000000, 65536 ids)`). A build of the branch that only gives the plan the range `1000000:65536` from host root, with no namespace of podvm (a test build, not kept), enters the namespace rung under the filter, `-u 0` and `-u 1234` exit 0, and the host reads the payload as `Uid: 1000000` with the map `0 1000000 65536`: the move of pod-enter works from the initial namespace.

Proof on the cloud host at `f6001d764`: `cargo fmt --all --check` 0; `cargo clippy --workspace --all-targets -- -D warnings` 0; `cargo test --release -p podvm --bin podvm` 0 (882 passed); `cargo test --workspace --no-fail-fast` gave one failure, the id `hostname` (fixed in `ec221df66`), and `cargo test -p podvm-complete` passes after it. The release `podvm` with the three interposer objects: 9 390 560 bytes at `89faa46`, 9 357 792 bytes at `f6001d764` (-32 768), no PT_INTERP; 892 208 bytes under the ceiling of 10 250 000.

#809 ask 2 in podvm (2026-12-10, T-2286, branch `t2286b`): under the same filter, `PODVM_USERNS_RANGE=1000000:65536 podvm run --rm --verbose -u 0|1234 -v DIR:/v alpine:3.20 ...` exits 0 on the namespace rung with `ownership: mapped (0 -> 1000000, 65536 ids)` and the line `moved root: this host refuses pivot_root (EPERM), so pod-enter moves the root mount in place of the pivot; ...`; the files on the volume are host uid 1000000 and 1001234. The release binary of `89faa46` exits 125 there.

Remaining: the gate of the commit with its size step and `colab.yml` (the lead, CI); the run of #809 ask 2 under the real default profile of Docker (`colab.yml`); `pod_release::latest` for the set of `podvm box` (T-2308); the COORD `(to podcrates)` of the take.
