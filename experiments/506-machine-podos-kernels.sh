#!/bin/sh
# SPDX-License-Identifier: 0BSD
#
# Experiment 506: the guest kernels of podos on the machine tier,
# TODO/machine.md T-2197 and T-2121.
#
# Question: does `podvm run --podvm-tier=machine --platform linux/ARCH`
# boot the podos kernel of ARCH (pinned by pod-services, no kernel
# variable), with the static emulator of the store where the host has
# none, give `uname -m`, stderr and the exit code, and leave no emulator?
# Does a planted bad hash refuse with one line and exit 125?
#
# Inputs (arguments): PODVM, IMAGE, then the architectures (default: each
# of amd64 arm64 riscv64 loong64 ppc64le s390x). PODVM_STORE names the store;
# a fresh store also measures the fetch. library/alpine has no loong64
# image: IMAGE_LOONG64 (default ghcr.io/loong64/alpine:3.22) names the image
# of linux/loong64. Each guest runs alone, under a
# timeout of 600 s. Set PODVM_MACHINE_ACCEL to pick the accelerator.
# Exit: 0 each check holds, 1 a check fails, 2 no input.
set -u
PODVM=${1:-}
IMAGE=${2:-}
[ -x "$PODVM" ] && [ -n "$IMAGE" ] || {
	echo "usage: $0 PODVM IMAGE [ARCH...]"
	exit 2
}
shift 2
[ $# -gt 0 ] || set -- amd64 arm64 riscv64 loong64 ppc64le s390x
store=${PODVM_STORE:-}
echo "experiment 506: podos guest kernels on the machine tier (T-2197, T-2121)"
echo "time: $(date -u +%Y-%m-%dT%H:%M:%SZ) host: $(uname -srm) accel: ${PODVM_MACHINE_ACCEL:-default} store: ${store:--}"
err=$(mktemp)
fail=0
left() { pgrep -a -f "qemu-system-" | grep -v pgrep; }
if left >/dev/null; then
	echo "STOP an emulator runs before the experiment"
	left
	exit 1
fi
for arch in "$@"; do
	want=$(case $arch in amd64) echo x86_64 ;; arm64) echo aarch64 ;; loong64) echo loongarch64 ;; *) echo "$arch" ;; esac)
	img=$IMAGE
	[ "$arch" = loong64 ] && img=${IMAGE_LOONG64:-ghcr.io/loong64/alpine:3.22}
	s=$(date +%s)
	out=$(timeout 600 "$PODVM" run --rm --podvm-tier=machine --platform "linux/$arch" \
		"$img" sh -c 'uname -m; uname -r; echo err >&2; exit 3' 2>"$err")
	rc=$?
	echo "== linux/$arch: exit $rc in $(($(date +%s) - s)) s; stdout: $(echo "$out" | tr '\n' ' ')"
	grep -E "fetches|second path|machine tier" "$err" | head -3 | sed 's/^/   stderr: /'
	if [ "$rc" = 3 ] && echo "$out" | head -1 | grep -qx "$want" && grep -qx err "$err"; then
		echo "PASS $arch"
	else
		echo "FAIL $arch: $(tail -2 "$err" | tr '\n' ' ')"
		fail=1
	fi
	if left >/dev/null; then
		echo "FAIL an emulator stayed after linux/$arch"
		left
		pkill -9 -f "qemu-system-" || true
		fail=1
	fi
done
# The planted bad hash: a partial file of half the pinned length with
# other bytes. The resume fetches the rest from the release, and the
# digest of the whole file is not the pin. (A partial file of the whole
# length starts again from zero: its resume gets 416.)
if [ -n "$store" ]; then
	dir=$store/machine/podos
	k=$(ls "$dir" 2>/dev/null | grep -E '^pvm-guest-bzimage-[0-9a-f]{16}$' | head -1)
	if [ -n "$k" ]; then
		mv "$dir/$k" "$dir/$k.good"
		head -c "$(($(stat -c %s "$dir/$k.good") / 2))" /dev/zero >"$dir/$k.part"
		timeout 300 "$PODVM" run --rm --podvm-tier=machine "$IMAGE" true 2>"$err"
		rc=$?
		lines=$(grep -c "sha256 mismatch" "$err")
		echo "== planted bad hash: exit $rc; $(grep "sha256 mismatch" "$err" | head -1)"
		if [ "$rc" = 125 ] && [ "$lines" = 1 ] && [ ! -e "$dir/$k" ] && [ ! -e "$dir/$k.part" ]; then
			echo "PASS a planted bad hash refuses with one line"
		else
			echo "FAIL the planted bad hash: exit $rc, $lines lines: $(tail -3 "$err" | tr '\n' ' ')"
			fail=1
		fi
		rm -f "$dir/$k.part" "$dir/$k"
		mv "$dir/$k.good" "$dir/$k"
	fi
fi
rm -f "$err"
exit "$fail"
