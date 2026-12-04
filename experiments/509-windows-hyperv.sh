#!/bin/sh
# Question: do the Hyper-V enlightenments of the boot line of a desktop
# guest (`-cpu host,hv_relaxed,hv_vapic,hv_spinlocks=0x1fff,hv_time` and
# the rest of pod-guest's set) cut the time from `run -d` to the RDP
# confirm, and to the first answer of the guest agent, under KVM?
#
# TODO/machine.md T-1877. An A/B run on one golden image: leg A has the
# flags (the default under KVM), leg B has none (PODVM_WINDOWS_HYPERV=0,
# which the keeper of the machine reads). The legs alternate, ROUNDS times
# each, so a slow start of the runner does not fall on one leg. The golden
# image must be in the store: `kvm.yml` runs this after experiment 452 with
# PODVM_452_KEEP=1. One guest runs at a time.
#
# Pinned inputs:
#   podvm   PODVM_509_BIN (default the release build of the workspace)
#   name    PODVM_509_NAME (default 2025)
#   rounds  PODVM_509_ROUNDS (default 3)
#
# Output: each round with its two times, then the median of each leg and
# the difference. Judged only: each round reached the RDP confirm and the
# agent, and no emulator stays. The decision (keep the flags where the
# median of A is lower) goes into TODO/machine.md T-1877.

set -u
ROOT=$(cd "$(dirname "$0")/.." && pwd)
BIN="${PODVM_509_BIN:-$ROOT/target/x86_64-unknown-linux-musl/release/podvm}"
NAME="${PODVM_509_NAME:-2025}"
ROUNDS="${PODVM_509_ROUNDS:-3}"
OUT="$ROOT/experiments/results/windows-hyperv.txt"
ERR="$ROOT/experiments/results/windows-hyperv.err"
fail=0
: >"$OUT"
: >"$ERR"
say() { printf '%s\n' "$*" | tee -a "$OUT"; }
bad() { say "FAIL: $*"; fail=1; }
median() { sort -n | awk '{a[NR]=$1} END {if (NR == 0) print "-"; else if (NR % 2) print a[(NR+1)/2]; else print int((a[NR/2]+a[NR/2+1])/2)}'; }

say "date      $(date -u +%Y-%m-%dT%H:%M:%SZ)"
say "podvm     $("$BIN" version 2>/dev/null)"
say "qemu      $(qemu-system-x86_64 --version 2>/dev/null | head -1)"
say "cpu       $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2 | sed 's/^ //'), $(nproc) CPUs"
trap '"$BIN" rm -f pv509 >/dev/null 2>&1' EXIT

: >"$ROOT/experiments/results/windows-hyperv.A"
: >"$ROOT/experiments/results/windows-hyperv.B"
i=1
while [ "$i" -le "$ROUNDS" ]; do
	for leg in A B; do
		hv=1
		[ "$leg" = B ] && hv=0
		t0=$(date +%s)
		if ! PODVM_WINDOWS_HYPERV=$hv timeout 15m "$BIN" run -d --name pv509 -p 127.0.0.1:33895:3389 "windows:$NAME" >/dev/null 2>>"$ERR"; then
			bad "round $i leg $leg: run -d"
			"$BIN" rm -f pv509 >/dev/null 2>&1
			continue
		fi
		line=$(tr '\0' ' ' </proc/"$(pgrep -n qemu-system)"/cmdline 2>/dev/null)
		case "$line" in *hv_*) flags=yes ;; *) flags=no ;; esac
		timeout 12m "$BIN" windows rdp pv509 --podvm-timeout 600 >/dev/null 2>>"$ERR"
		rrc=$?
		t_rdp=$(($(date +%s) - t0))
		timeout 10m "$BIN" exec pv509 ver >/dev/null 2>>"$ERR"
		erc=$?
		t_agent=$(($(date +%s) - t0))
		say "round $i leg $leg (hv flags on the line: $flags): RDP confirm rc $rrc at $t_rdp s; exec ver rc $erc at $t_agent s"
		if [ "$rrc" -eq 0 ] && [ "$erc" -eq 0 ]; then
			echo "$t_rdp $t_agent" >>"$ROOT/experiments/results/windows-hyperv.$leg"
		else
			bad "round $i leg $leg"
		fi
		{ [ "$leg" = A ] && [ "$flags" = yes ]; } || { [ "$leg" = B ] && [ "$flags" = no ]; } || bad "round $i leg $leg: the flags on the line are $flags"
		timeout 5m "$BIN" rm -f pv509 >/dev/null 2>>"$ERR"
		if pgrep -a qemu-system >/dev/null; then
			bad "round $i leg $leg: an emulator stayed"
			pkill -9 qemu-system
		fi
	done
	i=$((i + 1))
done
for leg in A B; do
	f="$ROOT/experiments/results/windows-hyperv.$leg"
	say "median leg $leg: RDP confirm $(cut -d' ' -f1 "$f" | median) s, agent $(cut -d' ' -f2 "$f" | median) s ($(wc -l <"$f") rounds)"
done
[ "$fail" -eq 0 ] && say "PASS" || say "FAIL"
exit "$fail"
