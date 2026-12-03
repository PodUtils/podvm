#!/bin/sh
# SPDX-License-Identifier: 0BSD
#
# Does kw.cache=build make a build in the unkernel VM faster with the kernel
# bundle of podos that podvm pins (TODO/machine.md T-2120)?
#
# The unkernel tier of podvm boots its VM with kw.cache=build by default
# (PODVM_UNKERNEL_KWCACHE). This measurement boots the pinned bundle of the
# release podos-20261203-ac8389b through the runner unkernel-oci, a fresh
# VM for each run (UNKERNEL_OCI_NO_DAEMON=1, 1 vCPU, 2048 MiB, guest ASLR
# off), and runs two workloads in an Alpine 3.21 arm64 root with
# build-base, interleaved, kw.cache=build against the default caches:
#   empty10  ten `gcc -c` of an empty file;
#   xz       configure and `make -j1` of xz 5.8.4 (the workload of the A/B
#            of phase 2 of T-2120, there in a Debian root: 650 s to 511 s).
# The time of each workload is the difference of /proc/uptime in the
# guest. The control: the guest's /proc/cmdline holds kw.cache=build in
# the arm "build" and no kw.cache in the arm "0".
#
# Inputs (environment):
#   PODVM_503_NODE     Node.js 24 or later with JSPI (required)
#   PODVM_503_RUNNER   unkernel-oci (default tools/unkernel-oci/bin/
#                      unkernel-oci, with its node_modules)
#   PODVM_503_BUNDLE   a directory with unkernel.wasm and alpine.erofs of
#                      the release (default: fetched into the work
#                      directory, each SHA-256 checked)
#   PODVM_503_ROUNDS   the interleaved rounds (default 3; 1 to 9)
#   PODVM_503_WORK     the work directory (default .work/podvm-503)
#   PODVM_503_OUT      the result file
#                      (default experiments/results/unkernel-kwcache.txt)
#
# The root gets build-base from the guest itself (apk over http, through
# the network of the VM), so the host runs no foreign program.
#
# Exit 0: each run passed its control and the median of xz with
# kw.cache=build is at most the median with the default caches. 1: a run
# failed, a control failed, or kw.cache=build is slower. 2: the host
# cannot run the measurement (no node, a fetch or a digest failed).
set -u

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
node=${PODVM_503_NODE:-}
runner=${PODVM_503_RUNNER:-$root/tools/unkernel-oci/bin/unkernel-oci}
bundle=${PODVM_503_BUNDLE:-}
rounds=${PODVM_503_ROUNDS:-3}
work=${PODVM_503_WORK:-$root/.work/podvm-503}
out=${PODVM_503_OUT:-$root/experiments/results/unkernel-kwcache.txt}
export LC_ALL=C

rel=https://github.com/PodUtils/podos/releases/download/podos-20261203-ac8389b
wasm_sha=fd5d8756e24d4cefb052221e18088bb0837e98b0b85929e56ada6c9e2647ce75
alpine_sha=fe5516e83204405bf87678927429c4dfc59160fc7433bbe3ad23c7addcccc5a1
mini_url=https://dl-cdn.alpinelinux.org/alpine/v3.21/releases/aarch64/alpine-minirootfs-3.21.3-aarch64.tar.gz
mini_sha=ead8a4b37867bd19e7417dd078748e2312c0aea364403d96758d63ea8ff261ea
xz_url=https://github.com/tukaani-project/xz/releases/download/v5.8.4/xz-5.8.4.tar.gz
xz_sha=0014c7886930454fe8bd4228665b51af55eeae560ea135c9c4cd33f55b2591d9

case $rounds in *[!0-9]* | '') echo "503: PODVM_503_ROUNDS must be a number" >&2 && exit 2 ;; esac
[ "$rounds" -ge 1 ] && [ "$rounds" -le 9 ] || { echo "503: PODVM_503_ROUNDS must be 1 to 9" >&2 && exit 2; }
[ -n "$node" ] && [ -x "$node" ] || { echo "503: set PODVM_503_NODE to a Node.js 24 binary" >&2 && exit 2; }
[ -x "$runner" ] || { echo "503: no runner $runner" >&2 && exit 2; }
mkdir -p "$work" "$(dirname -- "$out")" || exit 2
: >"$out" || exit 2
show() { printf '%s\n' "$*" | tee -a "$out"; }
result=0
fail() { show "FAIL: $*" && result=1; }

# fetch URL SHA DEST: a pinned file, kept where its digest matches.
fetch() {
	if [ -f "$3" ] && [ "$(sha256sum <"$3" | cut -d' ' -f1)" = "$2" ]; then return 0; fi
	timeout 600 curl -fsSL -o "$3.part" "$1" || { echo "503: fetch $1 failed" >&2 && exit 2; }
	got=$(sha256sum <"$3.part" | cut -d' ' -f1)
	[ "$got" = "$2" ] || { rm -f "$3.part" && echo "503: $1 has SHA-256 $got, not $2" >&2 && exit 2; }
	mv "$3.part" "$3"
}
if [ -z "$bundle" ]; then
	bundle=$work/bundle
	mkdir -p "$bundle" || exit 2
	fetch "$rel/unkernel.wasm" "$wasm_sha" "$bundle/unkernel.wasm"
	fetch "$rel/alpine.erofs" "$alpine_sha" "$bundle/alpine.erofs"
fi
for f in unkernel.wasm:$wasm_sha alpine.erofs:$alpine_sha; do
	got=$(sha256sum <"$bundle/${f%%:*}" | cut -d' ' -f1)
	[ "$got" = "${f#*:}" ] || { echo "503: $bundle/${f%%:*} is not the pin" >&2 && exit 2; }
done
fetch "$mini_url" "$mini_sha" "$work/minirootfs.tar.gz"
fetch "$xz_url" "$xz_sha" "$work/xz.tar.gz"

show "503: kw.cache=build against the default caches of kwemu, unkernel bundle podos-20261203-ac8389b"
show "UTC $(date -u +%Y-%m-%dT%H:%M:%SZ); host $(uname -m) $(nproc) CPUs, $(awk '/MemTotal/ {print int($2/1024) " MiB"}' /proc/meminfo); node $("$node" --version); rounds $rounds"
show "runner $(cd "$(dirname -- "$runner")/.." && git describe --always --dirty 2>/dev/null || echo -); VM: fresh boot per run, 1 vCPU, 2048 MiB, guest ASLR off"

oci=$work/oci
state=$work/state
mkdir -p "$state" || exit 2
# config SCRIPT: the OCI config of one run.
config() {
	"$node" -e 'process.stdout.write(JSON.stringify({ociVersion:"1.0.2",process:{terminal:false,user:{uid:0,gid:0},args:["/bin/sh","-c",process.argv[1]],env:["PATH=/usr/sbin:/usr/bin:/sbin:/bin","HOME=/root"],cwd:"/"},root:{path:"rootfs"},hostname:"t",mounts:[]}))' "$1" >"$oci/config.json"
}
# boot KWCACHE NAME SCRIPT: one fresh VM; the log is $work/NAME.log.
boot() {
	config "$3"
	UNKERNEL_NODE=$node XDG_CACHE_HOME=$work/cache UNKERNEL_OCI_NO_DAEMON=1 \
		UNKERNEL_KERNEL_WASM=$bundle/unkernel.wasm UNKERNEL_OCI_DISTRO=$bundle/alpine.erofs \
		UNKERNEL_OCI_KWCACHE=$1 UNKERNEL_OCI_CPUS=1 UNKERNEL_OCI_MEM=2048 UNKERNEL_OCI_ASLR=0 \
		timeout 3600 "$runner" --root="$state" run --bundle="$oci" "podvm-503-$2-$$" >"$work/$2.log" 2>&1
}

if [ ! -x "$oci/rootfs/usr/bin/gcc" ]; then
	rm -rf "$oci" && mkdir -p "$oci/rootfs/src" || exit 2
	tar xzf "$work/minirootfs.tar.gz" -C "$oci/rootfs" || exit 2
	boot 0 setup "sed -i 's/https:/http:/' /etc/apk/repositories && apk add --no-progress build-base >/dev/null && gcc --version | head -1" ||
		{ echo "503: apk add build-base in the guest failed: $(tail -3 "$work/setup.log")" >&2 && exit 2; }
fi
cp "$work/xz.tar.gz" "$oci/rootfs/src/xz-5.8.4.tar.gz" || exit 2
show "root: Alpine 3.21.3 arm64, $(grep -a '^gcc' "$work/setup.log" 2>/dev/null || echo 'build-base of an earlier run')"

ctl='grep -o "kw.cache=[a-z]*" /proc/cmdline || echo kw.cache=none'
up='cut -d" " -f1 /proc/uptime'
empty="cd /tmp && : >e.c && a=\$($up) && for i in 1 2 3 4 5 6 7 8 9 10; do gcc -c e.c -o e.o || exit 9; done; b=\$($up); echo T empty10 \$(awk \"BEGIN{print \$b-\$a}\"); $ctl"
xz="rm -rf /tmp/xz && mkdir -p /tmp/xz && cd /tmp/xz && tar xzf /src/xz-5.8.4.tar.gz && cd xz-5.8.4 && a=\$($up) && { ./configure -q --disable-nls --disable-doc >/dev/null 2>&1 || exit 7; } && b=\$($up) && { make -j1 -s >/dev/null 2>&1 || exit 8; } && c=\$($up) && ./src/xz/xz --version | head -1 && echo T configure \$(awk \"BEGIN{print \$b-\$a}\") && echo T make \$(awk \"BEGIN{print \$c-\$b}\") && echo T total \$(awk \"BEGIN{print \$c-\$a}\") && $ctl; cd / && rm -rf /tmp/xz"

show "workload arm round load seconds"
i=1
while [ "$i" -le "$rounds" ]; do
	for w in empty xz; do
		for kc in 0 build; do
			eval "script=\$$w"
			boot "$kc" "$w-$kc-$i" "$script"
			rc=$?
			log=$work/$w-$kc-$i.log
			load=$(cut -d' ' -f1 /proc/loadavg)
			[ "$rc" -eq 0 ] || fail "$w kw.cache=$kc round $i exited $rc: $(tail -2 "$log" | tr '\n' ' ')"
			want=kw.cache=build
			[ "$kc" = build ] || want=kw.cache=none
			grep -aqx "$want" "$log" || fail "$w round $i: the control wants $want in /proc/cmdline"
			grep -a '^T ' "$log" | while read -r _ name secs; do show "$name $kc $i $load $secs"; done
		done
	done
	i=$((i + 1))
done

# median NAME ARM
median() { awk -v n="$1" -v k="$2" '$1 == n && $2 == k {print $5}' "$out" | sort -n | awk '{a[NR]=$1} END {if (NR) print (NR % 2 ? a[(NR+1)/2] : (a[NR/2]+a[NR/2+1])/2); else print "-"}'; }
for n in empty10 configure make total; do
	a=$(median "$n" 0) b=$(median "$n" build)
	show "median $n: default $a s, kw.cache=build $b s, change $(awk -v a="$a" -v b="$b" 'BEGIN { if (a > 0) printf "%+.1f%%", (b - a) * 100 / a; else print "-" }')"
done
a=$(median total 0) b=$(median total build)
[ "$a" != - ] && [ "$b" != - ] && awk -v a="$a" -v b="$b" 'BEGIN { exit !(b <= a) }' || fail "xz: kw.cache=build median $b s is not at most the default $a s"
show "result $result"
exit "$result"
