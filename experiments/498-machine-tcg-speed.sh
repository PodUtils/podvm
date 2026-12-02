#!/bin/sh
# SPDX-License-Identifier: 0BSD
#
# Experiment 498: the speed of a guest of the machine tier under TCG,
# TODO/machine.md T-2121.
#
# Question: which `-cpu` of an arm64 guest, which `tb-size` and which
# kernel line make a guest under TCG faster, with the rest of the line of
# podvm's machine tier (`-M virt`, 1 vCPU, `memory-backend-ram`)?
#
# Inputs (arguments): ARCH (`aarch64` or `x86_64`), KERNEL (Alpine 3.22
# `linux-virt` 6.12.120-r0: aarch64 `boot/vmlinuz-virt` SHA-256
# 16231ede1baee17225fcb06cc620c0c10952e3619870ae440856b0853a28fd54 out of
# the apk 132433447d0470f36d56d4141abaddcae99abe8d21f198d06d416dcb6c795a4d),
# INITRD (an uncompressed newc archive of the Alpine 3.22.8 minirootfs of
# ARCH with `gcc musl-dev` added by apk.static with the keys of the
# minirootfs, `/root/bench.c` the benchmark of the first comment of
# PodUtils/podvm#715 with its loop counts divided by 10 (5 for fork and
# exec), and `/init` the script that this file prints with `--init`),
# ROUNDS, then VARIANTS as LABEL=CPU:TBSIZE:KERNEL_ARGS.
#
# Each variant runs once per round, interleaved, under `nice -n 10` and
# `timeout 900`. The script prints each BENCH line and the medians.
# Exit: 0 each run gave its lines, 1 a run gave none, 2 no input.
set -u
if [ "${1:-}" = --init ]; then
	cat <<'EOF'
#!/bin/sh
mount -t proc proc /proc; mount -t sysfs sys /sys; mount -t devtmpfs dev /dev 2>/dev/null
up() { cut -d' ' -f1 /proc/uptime; }
echo "BENCH boot $(up)"
cd /root; export PATH=/usr/bin:/bin:/usr/sbin:/sbin
t0=$(up); gcc -O2 -static -o /root/bench /root/bench.c; t1=$(up)
echo "BENCH compile $(echo "$t1 $t0" | awk '{printf "%.2f", $1-$2}')"
t0=$(up); i=0; while [ $i -lt 500 ]; do /bin/true; i=$((i+1)); done; t1=$(up)
echo "BENCH spawn500 $(echo "$t1 $t0" | awk '{printf "%.2f", $1-$2}')"
/root/bench /bin/true 64 | sed 's/^/BENCH /'
echo "BENCH end $(up)"
reboot -f
EOF
	exit 0
fi
ARCH=${1:-}
KERNEL=${2:-}
INITRD=${3:-}
ROUNDS=${4:-3}
[ $# -ge 5 ] && shift 4 || {
	echo "usage: $0 ARCH KERNEL INITRD ROUNDS LABEL=CPU:TBSIZE:ARGS..."
	exit 2
}
[ -f "$KERNEL" ] && [ -f "$INITRD" ] || {
	echo "no kernel or initrd"
	exit 2
}
case $ARCH in
aarch64) M=virt CON=ttyAMA0 ;;
x86_64) M=pc,acpi=off CON=ttyS0 ;;
*)
	echo "ARCH is aarch64 or x86_64"
	exit 2
	;;
esac
echo "experiment 498: TCG speed (T-2121)"
echo "time: $(date -u +%Y-%m-%dT%H:%M:%SZ) host: $(uname -srm) cpus: $(nproc)"
"qemu-system-$ARCH" --version | head -1
sha256sum "$KERNEL"
out=$(mktemp)
fail=0
r=1
while [ "$r" -le "$ROUNDS" ]; do
	for v in "$@"; do
		label=${v%%=*}
		rest=${v#*=}
		cpu=${rest%%:*}
		rest=${rest#*:}
		tb=${rest%%:*}
		args=${rest#*:}
		s=$(date +%s.%N)
		lines=$(timeout 900 nice -n 10 "qemu-system-$ARCH" -M "$M" -nodefaults -no-user-config \
			-display none -serial stdio -no-reboot -smp 1 -accel "tcg,thread=multi,tb-size=$tb" \
			-cpu "$cpu" -m 1024M \
			-object memory-backend-ram,id=podvm.ram,size=1024M,share=off \
			-machine memory-backend=podvm.ram -kernel "$KERNEL" -initrd "$INITRD" \
			-append "console=$CON quiet loglevel=0 panic=-1 rdinit=/init $args" 2>&1 |
			tr -d '\r' | grep BENCH)
		e=$(date +%s.%N)
		[ -n "$lines" ] || fail=1
		printf '%s\n' "$lines" | sed "s/^/r$r:$label /" | tee -a "$out"
		echo "r$r:$label wall $(echo "$e $s" | awk '{printf "%.2f", $1-$2}')" | tee -a "$out"
		echo "r$r:$label load $(cut -d' ' -f1 /proc/loadavg)" | tee -a "$out"
	done
	r=$((r + 1))
done
echo "medians:"
python3 -I - "$out" <<'EOF'
import sys, re, statistics, collections
d = collections.defaultdict(lambda: collections.defaultdict(list))
order = []
for line in open(sys.argv[1]):
    m = re.match(r"r\d+:(\S+) (?:BENCH )?(\S+) ([\d.]+)", line)
    if m:
        v, k, x = m.group(1), m.group(2), float(m.group(3))
        order += [v] if v not in order else []
        d[v][k].append(x)
keys = ["boot", "compile", "spawn500", "syscall_getppid", "fork_exec", "page_fault",
        "pipe_roundtrip", "cpu_xorshift", "wall", "load"]
print("| variant | n | " + " | ".join(keys) + " |")
for v in order:
    cells = ["%.2f" % statistics.median(d[v][k]) if d[v].get(k) else "-" for k in keys]
    print(f"| {v} | {len(d[v]['wall'])} | " + " | ".join(cells) + " |")
EOF
rm -f "$out"
pgrep -f "^qemu-system-$ARCH " >/dev/null && echo "an emulator stayed" && fail=1
exit "$fail"
