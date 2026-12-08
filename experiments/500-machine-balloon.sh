#!/bin/sh
# SPDX-License-Identifier: 0BSD
#
# Experiment 500: the balloon with free-page reporting of a guest of the
# machine tier, TODO/machine.md T-2110 (PodUtils/podvm#712 AC 4), and the
# transparent huge pages of its RAM (#716 comment 1).
#
# Question: after a guest of 2 GiB fills 1000 MiB of a tmpfs and frees it,
# does the resident set of QEMU drop with --podvm-balloon on and stay with
# off (the flag replaced PODVM_MACHINE_BALLOON, T-2123)? Is the RAM of the guest backed by AnonHugePages?
#
# Inputs (arguments): PODVM, IMAGE (with /bin/sh, dd and mount).
# Exit: 0 the RSS drops by more than half with on and not with off, 1 not,
# 2 no input.
set -u
PODVM=${1:-}
IMAGE=${2:-}
[ -x "$PODVM" ] && [ -n "$IMAGE" ] || {
	echo "usage: $0 PODVM IMAGE"
	exit 2
}
echo "experiment 500: balloon and THP (T-2110)"
echo "time: $(date -u +%Y-%m-%dT%H:%M:%SZ) host: $(uname -srm)"
echo "thp: $(cat /sys/kernel/mm/transparent_hugepage/enabled)"
qemu-system-x86_64 --version | head -1
fail=0
for b in on off; do
	samples=$(mktemp)
	(
		for i in $(seq 1 25); do
			sleep 2
			p=$(pgrep -f "qemu-system-x86_64 .*pod-guest.ram" | head -1)
			[ -n "$p" ] && echo "t=$((i * 2)) $(awk '/^(Rss|AnonHugePages)/{printf "%s%s ", $1, $2}' "/proc/$p/smaps_rollup" 2>/dev/null)"
		done
	) >"$samples" &
	sampler=$!
	timeout 300 nice -n 10 "$PODVM" run --rm --podvm-tier=machine --podvm-mem 2G --podvm-balloon "$b" \
		"$IMAGE" sh -c 'mkdir -p /m; mount -t tmpfs -o size=1200m tmpfs /m;
			dd if=/dev/zero of=/m/x bs=1M count=1000 2>/dev/null; echo filled;
			sleep 10; : >/m/x; echo freed; sleep 20'
	echo "balloon=$b exit $?"
	wait "$sampler"
	cat "$samples"
	peak=$(sed -n 's/.*Rss:\([0-9]*\).*/\1/p' "$samples" | sort -n | tail -1)
	last=$(sed -n 's/.*Rss:\([0-9]*\).*/\1/p' "$samples" | tail -1)
	rm -f "$samples"
	echo "balloon=$b peak ${peak:--} KiB, last ${last:--} KiB"
	[ -n "$peak" ] && [ -n "$last" ] || {
		fail=1
		continue
	}
	if [ "$b" = on ] && [ "$last" -gt $((peak / 2)) ]; then fail=1; fi
	if [ "$b" = off ] && [ "$last" -lt $((peak / 2)) ]; then fail=1; fi
done
pgrep -f "qemu-system-x86_64 .*pod-guest.ram" >/dev/null && echo "an emulator stayed" && fail=1
exit "$fail"
