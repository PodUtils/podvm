#!/bin/sh
# SPDX-License-Identifier: 0BSD
#
# Experiment 497: the machine tier on a /dev/kvm of kvm_pvm (PVM),
# TODO/machine.md T-2112, PodUtils/podvm#715 AC 3, #716 requirement 6.
#
# Question: on a host booted with a PVM host kernel and `kvm_pvm` loaded,
# does `podvm run --podvm-tier=machine` (1) report the guest as PVM (the
# notice, `probe --json` and the report say `pvm_vm`, never
# `hardware_vm`), (2) boot qboot and not SeaBIOS, (3) refuse the pinned
# kernel by name, and (4) give the exit code of the command, with no
# emulator left and no new host WARNING?
#
# Inputs (arguments): PODVM (the binary under test), KERNEL (a PVM guest
# kernel with the 8250 serial console, for example a podos pvm-guest kernel
# or the 7.3.6 kernel of the operator's comment on issue 715), IMAGE (an
# image in the store, for example `alpine:3.22`). The caller is in the group
# `kvm` and loaded `kvm_pvm` as root before the run (`modprobe kvm_pvm`).
#
# Exit: 0 each check holds, 1 a check fails, 2 the proof could not run
# (no PVM host, no input).
set -u
PODVM=${1:-}
KERNEL=${2:-}
IMAGE=${3:-mirror.gcr.io/library/alpine:3.22}
echo "experiment 497: the machine tier on PVM (T-2112)"
echo "time: $(date -u +%Y-%m-%dT%H:%M:%SZ) host: $(uname -srm)"
if [ -z "$PODVM" ] || [ ! -x "$PODVM" ] || [ -z "$KERNEL" ] || [ ! -f "$KERNEL" ]; then
	echo "usage: $0 PODVM PVM_GUEST_KERNEL [IMAGE]"
	exit 2
fi
if [ ! -d /sys/module/kvm_pvm ]; then
	echo "no /sys/module/kvm_pvm: this host is not a PVM host; the proof cannot run"
	exit 2
fi
"$PODVM" --version
qemu-system-x86_64 --version | head -1
fail=0
check() {
	if [ "$1" = ok ]; then
		echo "PASS $2"
	else
		echo "FAIL $2"
		fail=1
	fi
}
taint0=$(cat /proc/sys/kernel/tainted)
warn0=$(dmesg 2>/dev/null | grep -c 'WARNING:' || true)
dir=$(mktemp -d)

# (1) probe --json: the backend and the grade.
"$PODVM" probe --json >"$dir/probe.json" 2>/dev/null
if grep -q '"kvm_backend":"pvm"' "$dir/probe.json" && grep -q '"grade":"pvm_vm"' "$dir/probe.json" &&
	! grep -q '"grade":"hardware_vm"' "$dir/probe.json"; then r=ok; else r=no; fi
check "$r" "probe --json: kvm_backend pvm, grade pvm_vm"

# (3) the pinned kernel is refused by name.
timeout 120 "$PODVM" run --rm --podvm-tier=machine "$IMAGE" true >"$dir/pin.out" 2>"$dir/pin.err"
rc=$?
if [ "$rc" = 125 ] && grep -q 'PODVM_MACHINE_KERNEL' "$dir/pin.err"; then r=ok; else r=no; fi
check "$r" "the pinned kernel refuses by name (exit $rc)"

# (2), (4): a PVM guest kernel boots qboot and gives the exit code.
PODVM_MACHINE_KERNEL=$KERNEL PODVM_MACHINE_ACCEL=kvm timeout 300 "$PODVM" run --verbose --rm \
	--podvm-tier=machine --report "$dir/report.json" "$IMAGE" sh -c 'exit 3' \
	>"$dir/run.out" 2>"$dir/run.err" &
pid=$!
sleep 5
pgrep -af "qemu-system-x86_64 " >"$dir/argv.txt" 2>/dev/null
wait "$pid"
rc=$?
check "$([ "$rc" = 3 ] && echo ok)" "the command's exit code comes back (exit $rc)"
check "$(grep -q 'qboot.rom' "$dir/argv.txt" && echo ok)" "the emulator line has -bios qboot.rom"
check "$(grep -q 'PVM' "$dir/run.err" && ! grep -q 'grade hardware_vm' "$dir/run.err" && echo ok)" \
	"the notice says PVM"
check "$(grep -q '"grade": "pvm_vm"' "$dir/report.json" && echo ok)" "the report has grade pvm_vm"
sleep 1
check "$(pgrep -f "qemu-system-x86_64 " >/dev/null || echo ok)" "no emulator stays"
taint1=$(cat /proc/sys/kernel/tainted)
warn1=$(dmesg 2>/dev/null | grep -c 'WARNING:' || true)
check "$([ "$taint0" = "$taint1" ] && [ "$warn0" = "$warn1" ] && echo ok)" \
	"no new host taint or WARNING (taint $taint0 -> $taint1)"
for f in "$dir"/*; do
	echo "--- $(basename "$f")"
	head -c 4000 "$f"
	echo
done
rm -rf "$dir"
exit "$fail"
