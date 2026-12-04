#!/bin/sh
# SPDX-License-Identifier: 0BSD
#
# The levers of T-2120 (TODO/machine.md), one A/B at a time: does a change
# of the unkernel kernel (a bundle built with a kwemu patch) or of its
# runtime (the npm package `unkernel` under unkernel-oci, or a variable of
# the runtime) make the workloads of experiment 504 faster in
# `podvm run --podvm-tier=unkernel`?
#
# Each arm is one argument, NAME or NAME:VAR=VALUE,VAR=VALUE. Each VAR goes
# into the environment of podvm (and so of the runner and its VM), for
# example UNKERNEL_KERNEL_WASM=/path/unkernel.wasm (a kernel of a patch),
# PODVM_UNKERNEL=/path/bin/unkernel-oci (a runner with another runtime) or
# KW_JIT_COST=1. An arm that names a kernel must also name
# UNKERNEL_OCI_DISTRO (podvm gives the Alpine image only with its pinned
# kernel). Each arm gets its own warm VM (UNKERNEL_OCI_DAEMON_SOCK in the
# work directory), so a variable that the runner does not put into the key
# of its daemon still gets a VM of its own. The arms run interleaved, in
# the order of the arguments, after one warm-up run of each.
#
#   flock /tmp/podvm-cargo.lock sh experiments/516-unkernel-levers.sh \
#       base kv:UNKERNEL_KERNEL_WASM=/k/unkernel.wasm,UNKERNEL_OCI_DISTRO=/k/alpine.erofs
#
# The image and the workloads are those of experiment 504: run 504 once
# first (its work directory holds the image, which `podvm load` stored).
#   build17  `make -j4` of the 17 files at -O2 and the test (./t);
#   storm    200 `sh -c` with a test and `uname`;
#   cc3      3 `gcc -O2 -c` of m1.c to m3.c, one after the other (the
#            speed of one cc1 process, with less spread than build17).
# Each figure is the difference of /proc/uptime inside the guest, and the
# wall time of the whole `podvm run` on the host.
#
# Inputs (environment):
#   PODVM_516_PODVM    the podvm binary (default
#                      target/x86_64-unknown-linux-musl/release/podvm)
#   PODVM_516_RUNNER   unkernel-oci (default tools/unkernel-oci/bin/unkernel-oci)
#   PODVM_516_ROUNDS   the interleaved rounds (default 3; 1 to 9)
#   PODVM_516_CPUS     the vCPUs of each VM (default 4, as experiment 504)
#   PODVM_516_LOADS    the workloads (default "build17 storm")
#   PODVM_516_WORK     the work directory (default .work/podvm-516)
#   PODVM_516_OUT      the result file (default experiments/results/unkernel-levers.txt)
#
# Exit 0: each run passed; 1: a run failed; 2: the measurement could not run.
# The verdict of a lever is the reader's, from the medians: this script
# states no threshold.
set -u

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
podvm=${PODVM_516_PODVM:-$root/target/x86_64-unknown-linux-musl/release/podvm}
runner=${PODVM_516_RUNNER:-$root/tools/unkernel-oci/bin/unkernel-oci}
rounds=${PODVM_516_ROUNDS:-3}
cpus=${PODVM_516_CPUS:-4}
loads=${PODVM_516_LOADS:-build17 storm}
work=${PODVM_516_WORK:-$root/.work/podvm-516}
out=${PODVM_516_OUT:-$root/experiments/results/unkernel-levers.txt}
image=podvm-504/build17:1
export LC_ALL=C

case $rounds in *[!0-9]* | '') echo "516: PODVM_516_ROUNDS must be a number" >&2 && exit 2 ;; esac
[ "$rounds" -ge 1 ] && [ "$rounds" -le 9 ] || { echo "516: PODVM_516_ROUNDS must be 1 to 9" >&2 && exit 2; }
case $cpus in *[!0-9]* | '') echo "516: PODVM_516_CPUS must be a number" >&2 && exit 2 ;; esac
[ $# -ge 1 ] || { echo "516: name at least one arm" >&2 && exit 2; }
[ -x "$podvm" ] || { echo "516: no podvm $podvm" >&2 && exit 2; }
[ -x "$runner" ] || { echo "516: no runner $runner" >&2 && exit 2; }
"$podvm" image inspect "$image" >/dev/null 2>&1 || { echo "516: no image $image: run experiment 504 first" >&2 && exit 2; }
for w in $loads; do
	case $w in build17 | storm | cc3) ;; *) echo "516: unknown workload $w" >&2 && exit 2 ;; esac
done
for a in "$@"; do
	case ${a%%:*} in '' | *[!A-Za-z0-9_-]*) echo "516: bad arm name in $a" >&2 && exit 2 ;; esac
	case $a in
	*:*)
		IFS=,
		for kv in ${a#*:}; do
			case $kv in [A-Z_]*=*) ;; *) unset IFS && echo "516: bad VAR=VALUE $kv in $a" >&2 && exit 2 ;; esac
			case $kv in UNKERNEL_KERNEL_WASM=* | UNKERNEL_OCI_DISTRO=*)
				[ -f "${kv#*=}" ] || { unset IFS && echo "516: no file ${kv#*=}" >&2 && exit 2; } ;;
			esac
		done
		unset IFS
		;;
	esac
done
mkdir -p "$work" "$(dirname -- "$out")" || exit 2
: >"$out" || exit 2
show() { printf '%s\n' "$*" | tee -a "$out"; }
result=0
fail() { show "FAIL: $*" && result=1; }

up='cut -d" " -f1 /proc/uptime'
build17="cd /src && make -s clean && a=\$($up) && make -s -j4 >/dev/null && ./t && b=\$($up) && echo T build17 \$(awk \"BEGIN{print \$b-\$a}\")"
cc3="cd /src && rm -f /tmp/c3-*.o && a=\$($up) && for i in 1 2 3; do gcc -O2 -c m\$i.c -o /tmp/c3-\$i.o || exit 9; done && b=\$($up) && echo T cc3 \$(awk \"BEGIN{print \$b-\$a}\")"
storm="a=\$($up); i=0; while [ \$i -lt 200 ]; do sh -c 'test -d / && uname >/dev/null' || exit 9; i=\$((i+1)); done; b=\$($up); echo T storm \$(awk \"BEGIN{print \$b-\$a}\")"

# arm SPEC SCRIPT LOG: one podvm run of the arm; prints the code and the wall seconds.
arm() {
	spec=$1 script=$2 log=$3 name=${1%%:*}
	set --
	case $spec in *:*)
		IFS=,
		for kv in ${spec#*:}; do set -- "$@" "$kv"; done
		unset IFS
		;;
	esac
	a=$(date +%s.%N)
	env PATH="$(dirname -- "$runner"):$PATH" UNKERNEL_OCI_DAEMON_SOCK="$work/daemon-$name.sock" "$@" \
		timeout 3600 "$podvm" run --rm --podvm-tier=unkernel --podvm-cpus "$cpus" "$image" sh -c "$script" >"$log" 2>&1
	rc=$?
	b=$(date +%s.%N)
	echo "$rc $(awk -v a="$a" -v b="$b" 'BEGIN{printf "%.2f", b-a}')"
}

show "516: the levers of T-2120, A/B of unkernel arms through podvm"
show "UTC $(date -u +%Y-%m-%dT%H:%M:%SZ); host $(uname -m) $(nproc) CPUs, $(awk '/MemTotal/ {print int($2/1024) " MiB"}' /proc/meminfo); $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2- | sed 's/^ //'); rounds $rounds"
show "podvm $("$podvm" version 2>/dev/null | head -1); tree $(cd "$root" && git describe --always --dirty 2>/dev/null || echo -)"
show "image: $image of experiment 504 (Alpine 3.21.3 arm64, gcc 14.2.0, 17 C files); VM: $cpus vCPUs, warm, the defaults of the tier"
for a in "$@"; do
	show "arm ${a%%:*}: $(case $a in *:*) echo "${a#*:}" ;; *) echo "the defaults" ;; esac)"
	case $a in *UNKERNEL_KERNEL_WASM=*)
		k=$(printf '%s\n' "$a" | tr ',:' '\n\n' | sed -n 's/^UNKERNEL_KERNEL_WASM=//p')
		show "arm ${a%%:*}: kernel sha256 $(sha256sum <"$k" | cut -d' ' -f1)"
		;;
	esac
done
show "workload arm round load inside_s wall_s"
for w in $loads; do
	eval "script=\$$w"
	for a in "$@"; do
		r=$(arm "$a" "$script" "$work/warm-$w-${a%%:*}.log")
		[ "${r%% *}" -eq 0 ] || fail "warm-up $w ${a%%:*} exited ${r%% *}: $(tail -2 "$work/warm-$w-${a%%:*}.log" | tr '\n' ' ')"
	done
done
i=1
while [ "$i" -le "$rounds" ]; do
	for w in $loads; do
		eval "script=\$$w"
		for a in "$@"; do
			n=${a%%:*}
			log=$work/$w-$n-$i.log
			r=$(arm "$a" "$script" "$log")
			load=$(cut -d' ' -f1 /proc/loadavg)
			[ "${r%% *}" -eq 0 ] || fail "$w $n round $i exited ${r%% *}: $(tail -2 "$log" | tr '\n' ' ')"
			[ "$w" != build17 ] || grep -aqx 'test ok' "$log" || fail "$w $n round $i: no 'test ok'"
			secs=$(grep -a "^T $w " "$log" | cut -d' ' -f3)
			show "$w $n $i $load ${secs:--} ${r#* }"
		done
	done
	i=$((i + 1))
done

# median WORKLOAD ARM COLUMN
median() { awk -v w="$1" -v a="$2" -v c="$3" '$1 == w && $2 == a {print $c}' "$out" | grep -v '^-$' | sort -n | awk '{v[NR]=$1} END {if (NR) print (NR % 2 ? v[(NR+1)/2] : (v[NR/2]+v[NR/2+1])/2); else print "-"}'; }
first=${1%%:*}
for w in $loads; do
	b=$(median "$w" "$first" 5)
	for a in "$@"; do
		n=${a%%:*} m=$(median "$w" "${a%%:*}" 5)
		rng=$(awk -v w="$w" -v a="$n" '$1 == w && $2 == a && $5 != "-" {print $5}' "$out" | sort -n | awk 'NR == 1 {lo = $1} {hi = $1} END {print lo " to " hi}')
		show "median $w $n: $m s ($rng); wall $(median "$w" "$n" 6) s; against $first: $(awk -v m="$m" -v b="$b" 'BEGIN { if (b > 0 && m != "-") printf "%+.1f%%", (m - b) * 100 / b; else print "-" }')"
	done
done
for a in "$@"; do
	env UNKERNEL_OCI_DAEMON_SOCK="$work/daemon-${a%%:*}.sock" "$runner" daemon stop >/dev/null 2>&1 || true
done
show "result $result"
exit "$result"
