#!/bin/sh
# SPDX-License-Identifier: 0BSD
#
# Experiment 499: a guest of each foreign architecture of the machine tier
# under TCG, TODO/machine.md T-2117.
#
# Question: does `podvm run --podvm-tier=machine --platform linux/ARCH`
# boot the guest of ARCH with the kernel of its variable, give `uname -m`,
# stderr and the exit code, refuse a missing kernel by the name of its
# variable, and leave no emulator?
#
# Inputs (arguments): PODVM, IMAGE, then ARCH=KERNEL pairs (for example
# riscv64=/k/Image ppc64le=/k/vmlinux s390x=/k/vmlinuz arm64=/k/vmlinuz).
# Exit: 0 each check holds, 1 a check fails, 2 no input.
set -u
PODVM=${1:-}
IMAGE=${2:-}
[ -x "$PODVM" ] && [ -n "$IMAGE" ] && [ $# -ge 3 ] || {
	echo "usage: $0 PODVM IMAGE ARCH=KERNEL..."
	exit 2
}
shift 2
echo "experiment 499: foreign guests under TCG (T-2117)"
echo "time: $(date -u +%Y-%m-%dT%H:%M:%SZ) host: $(uname -srm)"
fail=0
for pair in "$@"; do
	arch=${pair%%=*}
	kernel=${pair#*=}
	var=PODVM_MACHINE_KERNEL_$(echo "$arch" | tr 'a-z' 'A-Z')
	echo "== linux/$arch, $var=$kernel ($(sha256sum "$kernel" | cut -c1-16))"
	emu=$(case $arch in arm64) echo aarch64 ;; ppc64le) echo ppc64 ;; loong64) echo loongarch64 ;; *) echo "$arch" ;; esac)
	"qemu-system-$emu" --version | head -1
	s=$(date +%s)
	out=$(env "$var=$kernel" timeout 600 "$PODVM" run --rm --podvm-tier=machine --platform "linux/$arch" \
		"$IMAGE" sh -c 'uname -m; echo err >&2; exit 3' 2>/tmp/podvm-499-err.$$)
	rc=$?
	echo "exit $rc in $(($(date +%s) - s)) s; stdout: $(echo "$out" | tr '\n' ' '); stderr tail: $(tail -1 /tmp/podvm-499-err.$$)"
	want=$(case $arch in arm64) echo aarch64 ;; *) echo "$arch" ;; esac)
	if [ "$rc" = 3 ] && echo "$out" | grep -qx "$want"; then echo "PASS $arch"; else
		echo "FAIL $arch"
		fail=1
	fi
	# arm64 has a pin (T-1890), which a run with no variable fetches.
	[ "$arch" = arm64 ] && continue
	env -u "$var" timeout 120 "$PODVM" run --rm --podvm-tier=machine --platform "linux/$arch" "$IMAGE" true \
		2>/tmp/podvm-499-err.$$
	rc=$?
	if [ "$rc" = 125 ] && grep -q "$var" /tmp/podvm-499-err.$$; then
		echo "PASS $arch: no kernel refuses by name"
	else
		echo "FAIL $arch: no kernel gave exit $rc: $(tail -1 /tmp/podvm-499-err.$$)"
		fail=1
	fi
	rm -f /tmp/podvm-499-err.$$
done
if pgrep -f "qemu-system-(aarch64|riscv64|ppc64|s390x|loongarch64) " >/dev/null; then
	echo "FAIL an emulator stayed"
	fail=1
fi
exit "$fail"
