#!/bin/sh
# SPDX-License-Identifier: 0BSD
# Question: under KVM, is the first touch of a page in a guest of the
# machine tier within 2 times the first touch on the host?
#
# TODO/machine.md T-2123 (PodUtils/podvm#716, its first comment): under
# nested KVM, a first touch in a guest whose RAM THP does not back (a
# shared memfd) cost 37 to 55 us, against 4.5 to 5.0 us with anonymous RAM.
# The machine tier backs guest RAM with `memory-backend-ram,share=off`
# (T-2110). This script measures it on a host with /dev/kvm.
#
# Inputs:
#   PODVM_508_BIN    the podvm binary (required)
#   PODVM_508_IMAGE  an image with /bin/sh (default
#                    mirror.gcr.io/library/alpine:3.22)
#   PODVM_508_TCG=1  run on a host with no usable /dev/kvm: the numbers
#                    are recorded, and clause 2 is not judged
#   CC               a C compiler that links statically (default cc)
#
# The program experiments/src/first-touch.c maps 1024 MiB that no one
# touched and writes one byte in each 4 KiB page. Its first round is the
# first touch; later rounds of one run take a new mapping again. In a guest
# some guest pages were touched at boot (the initramfs), so a guest figure
# is a lower bound by a few percent.
#
# Clauses:
#   1. Three runs on the host and three guests for each of
#      `--podvm-balloon on` and `off` (`--podvm-mem 3G`, the program on a
#      read-only volume: a program under a volume runs, as in
#      docker) each print a median; each guest exits 0, and with
#      /dev/kvm its notice names KVM.
#   2. Under KVM only: the median of the first rounds of the guests with
#      the balloon is at most 2 times the median of the first rounds on the
#      host.
#   3. No emulator stays.
#
# Exit 0 is a match, 1 is a failed clause, and 2 means that the proof
# could not run.
set -u

MIB=1024
REPORT=$(cd "$(dirname "$0")" && pwd)/results/machine-first-touch.txt
SRC=$(cd "$(dirname "$0")" && pwd)/src/first-touch.c
BIN=${PODVM_508_BIN:-}
IMAGE=${PODVM_508_IMAGE:-mirror.gcr.io/library/alpine:3.22}
CC=${CC:-cc}

: >"$REPORT"
note() { echo "$*" | tee -a "$REPORT"; }
skip() { note "COULD NOT RUN: $*"; exit 2; }
fail=0
bad() { note "  FAIL $1: $2"; fail=1; }

[ -n "$BIN" ] && [ -x "$BIN" ] || skip "PODVM_508_BIN is not an executable"
kvm=0
if [ -r /dev/kvm ] && [ -w /dev/kvm ]; then
	kvm=1
elif [ "${PODVM_508_TCG:-0}" != 1 ]; then
	skip "no usable /dev/kvm (PODVM_508_TCG=1 records the numbers under TCG)"
fi
W=$(mktemp -d "${TMPDIR:-/tmp}/podvm-508.XXXXXX") || skip "no scratch directory"
trap 'rm -rf "$W"' EXIT
"$CC" -O2 -static -o "$W/first-touch" "$SRC" || skip "$CC -static failed"

note "experiment 508: the first touch of a page, host and guest (T-2123)"
note "time: $(date -u +%Y-%m-%dT%H:%M:%SZ) host: $(uname -srm) kvm: $kvm"
note "thp: $(cat /sys/kernel/mm/transparent_hugepage/enabled 2>/dev/null || echo -)"
note "podvm: $("$BIN" --version 2>&1 | head -1)"

# The median of the numbers on stdin, one on a line; a dash for none.
median() { sort -n | awk '{v[NR]=$1} END {if (NR) print v[int((NR+1)/2)]; else print "-"}'; }

first=$W/host.first
: >"$first"
for i in 1 2 3; do
	out=$("$W/first-touch" "$MIB" 3) || bad 1 "host run $i: exit $?"
	note "host run $i: $(echo "$out" | tr '\n' ' ')"
	echo "$out" | awk '$1 == "round" && $2 == 1 {print $4}' >>"$first"
done
host=$(median <"$first")
note "host: median of first rounds $host ns per page"

for b in on off; do
	first=$W/guest-$b.first
	: >"$first"
	for i in 1 2 3; do
		rc=0
		timeout 600 "$BIN" run --rm --verbose --podvm-tier=machine --podvm-mem 3G \
			--podvm-balloon "$b" -v "$W:/t:ro" "$IMAGE" /t/first-touch "$MIB" 3 \
			>"$W/out" 2>"$W/err" || rc=$?
		note "guest balloon=$b run $i: exit $rc: $(tr '\n' ' ' <"$W/out")"
		[ "$rc" = 0 ] || {
			bad 1 "guest balloon=$b run $i: exit $rc: $(tail -3 "$W/err" | tr '\n' ' ')"
			continue
		}
		if [ "$kvm" = 1 ] && ! grep -q KVM "$W/err"; then
			bad 1 "guest balloon=$b run $i: no notice names KVM: $(grep -m1 tier "$W/err")"
		fi
		awk '$1 == "round" && $2 == 1 {print $4}' "$W/out" >>"$first"
	done
	note "guest balloon=$b: median of first rounds $(median <"$first") ns per page"
done

guest=$(median <"$W/guest-on.first")
if [ "$kvm" = 1 ]; then
	if [ "$host" = - ] || [ "$guest" = - ]; then
		bad 2 "no figure (host $host, guest $guest)"
	elif [ "$guest" -gt $((host * 2)) ]; then
		bad 2 "guest $guest ns per page is more than 2 times host $host"
	else
		note "clause 2: guest $guest ns per page, host $host: within 2 times"
	fi
else
	note "clause 2 not judged: TCG (guest $guest, host $host ns per page)"
fi

if pgrep -u "$(id -u)" -a -f qemu-system >/dev/null; then
	bad 3 "an emulator stayed: $(pgrep -u "$(id -u)" -a -f qemu-system | head -1)"
fi
[ "$fail" = 0 ] && note "result: match" || note "result: FAIL"
exit "$fail"
