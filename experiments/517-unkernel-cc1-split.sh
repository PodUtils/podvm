#!/bin/sh
# SPDX-License-Identifier: 0BSD
#
# Where does the time of experiment 504's build17 go in unkernel, against
# qemu-user (T-2120, TODO/machine.md)? The same image and the same tiers
# as experiment 504; in each arm, one payload measures:
#   E15  `gcc -O2 -E` of the 15 modules (the preprocessor: the headers of
#        zlib and OpenSSL, read from the root of the container);
#   C3   `gcc -O2 -c` of 3 preprocessed files (cc1 and as only, no headers);
#   F3   `gcc -O2 -c` of 3 C files, one after the other (one CPU);
#   B17  build17 (`make -j4` and ./t) in a copy of /src in /dev/shm, then
#        in /src (the root of the container: 9p in unkernel).
# The arms run in the order unkernel, qemu-user, unkernel. Each figure is
# the difference of /proc/uptime inside the payload. The mount line of /
# names the file system of the root.
#
# Run it after experiment 504 (its work directory holds the image, which
# `podvm load` stored), with no other build on the host.
#
# Inputs (environment):
#   PODVM_517_PODVM   the podvm binary (default
#                     target/x86_64-unknown-linux-musl/release/podvm)
#   PODVM_517_RUNNER  unkernel-oci (default tools/unkernel-oci/bin/unkernel-oci)
#   PODVM_517_QEMU    the directory of qemu-aarch64-static (default
#                     .work/podvm-504/bin, as experiment 504 leaves it)
#   PODVM_517_OUT     the result file (default experiments/results/unkernel-cc1-split.txt)
#
# Exit 0: each arm ran; 1: an arm failed; 2: the measurement could not run.
set -u

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
podvm=${PODVM_517_PODVM:-$root/target/x86_64-unknown-linux-musl/release/podvm}
runner=${PODVM_517_RUNNER:-$root/tools/unkernel-oci/bin/unkernel-oci}
qemu=${PODVM_517_QEMU:-$root/.work/podvm-504/bin}
out=${PODVM_517_OUT:-$root/experiments/results/unkernel-cc1-split.txt}
image=podvm-504/build17:1
export LC_ALL=C

[ -x "$podvm" ] || { echo "517: no podvm $podvm" >&2 && exit 2; }
[ -x "$runner" ] || { echo "517: no runner $runner" >&2 && exit 2; }
[ -x "$qemu/qemu-aarch64-static" ] || { echo "517: no $qemu/qemu-aarch64-static: run experiment 504 first" >&2 && exit 2; }
"$podvm" image inspect "$image" >/dev/null 2>&1 || { echo "517: no image $image: run experiment 504 first" >&2 && exit 2; }
mkdir -p "$(dirname -- "$out")" || exit 2
: >"$out" || exit 2
show() { printf '%s\n' "$*" | tee -a "$out"; }

payload='up() { cut -d" " -f1 /proc/uptime; }
d() { awk "BEGIN{print $2-$1}"; }
cd /src && make -s clean
a=$(up); for i in 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15; do gcc -O2 -E m$i.c -o /dev/shm/m$i.i || exit 9; done; b=$(up); echo "E15 preprocess of 15 files: $(d $a $b)"
a=$(up); for i in 1 2 3; do gcc -O2 -c -x cpp-output /dev/shm/m$i.i -o /dev/shm/m$i.o || exit 9; done; b=$(up); echo "C3 compile of 3 preprocessed files: $(d $a $b)"
a=$(up); for i in 1 2 3; do gcc -O2 -c m$i.c -o /dev/shm/x$i.o || exit 9; done; b=$(up); echo "F3 compile of 3 C files: $(d $a $b)"
mkdir -p /dev/shm/s && cp -a /src/. /dev/shm/s/ && cd /dev/shm/s && make -s clean
a=$(up); make -s -j4 >/dev/null || exit 9; b=$(up); echo "B17 build17 in /dev/shm: $(d $a $b)"
cd /src && make -s clean; a=$(up); make -s -j4 >/dev/null || exit 9; b=$(up); echo "B17 build17 in /src: $(d $a $b)"
mount | grep " / " | head -1'

show "517: where the time of build17 goes, unkernel against qemu-user through podvm"
show "UTC $(date -u +%Y-%m-%dT%H:%M:%SZ); host $(uname -m) $(nproc) CPUs; $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2- | sed 's/^ //')"
show "podvm $("$podvm" version 2>/dev/null | head -1); tree $(cd "$root" && git describe --always --dirty 2>/dev/null || echo -); runner $runner"
result=0
for arm in unkernel qemu unkernel; do
	show "== $arm"
	case $arm in
	unkernel) set -- --podvm-tier=unkernel --podvm-cpus 4 ;;
	qemu) set -- --podvm-tier=emulate --platform linux/arm64 ;;
	esac
	PATH=$qemu:$(dirname -- "$runner"):$PATH timeout 1800 "$podvm" run --rm "$@" "$image" sh -c "$payload" >"$out.log" 2>&1 || {
		show "FAIL: $arm: $(tail -2 "$out.log" | tr '\n' ' ')" && result=1
	}
	grep -a '^E15 \|^C3 \|^F3 \|^B17 \| on / ' "$out.log" | tee -a "$out"
done
rm -f "$out.log"
show "result $result"
exit "$result"
