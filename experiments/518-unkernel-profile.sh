#!/bin/sh
# SPDX-License-Identifier: 0BSD
#
# Where does the host time of the unkernel tier go on a compile workload
# (T-2120, TODO/machine.md)? The V8 sampling profiler of node
# (`--cpu-prof`, one profile for each thread: the main thread of the VM
# and one worker for each further vCPU) runs in the warm VM of
# `podvm run --podvm-tier=unkernel --podvm-cpus 4` while the image of
# experiment 504 compiles m1.c to m3.c one after the other and then runs
# `make -j4` of its 17 files. The VM stops after the run, and node writes
# the profiles. The result is the share of the self samples of each
# function, for each thread of the VM and in total:
#   wasm:user_mode_loop    the run loop of the kernel, into which the
#                          interpreter of kwemu (the decoded-op tier) is inlined;
#   wasm:wasm-function[0]  the function `f` of the modules that the JIT of
#                          kwemu compiled (guest code);
#   (program)              time in V8 that the profiler cannot attribute to
#                          a function (the samples include the compiles
#                          of V8 and frames that it cannot walk);
#   (idle)                 the thread waits.
# The profiler itself costs time; the shares are of a profiled run.
#
# Run it after experiment 504 (its image), with no other build on the host.
#
# Inputs (environment):
#   PODVM_518_PODVM   the podvm binary (default
#                     target/x86_64-unknown-linux-musl/release/podvm)
#   PODVM_518_RUNNER  unkernel-oci (default tools/unkernel-oci/bin/unkernel-oci)
#   PODVM_518_WORK    the work directory (default .work/podvm-518)
#   PODVM_518_OUT     the result file (default experiments/results/unkernel-profile.txt)
#
# Exit 0: the run passed and each profile was read; 1: the run failed or
# node wrote no profile of the VM; 2: the measurement could not run.
set -u

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
podvm=${PODVM_518_PODVM:-$root/target/x86_64-unknown-linux-musl/release/podvm}
runner=${PODVM_518_RUNNER:-$root/tools/unkernel-oci/bin/unkernel-oci}
work=${PODVM_518_WORK:-$root/.work/podvm-518}
out=${PODVM_518_OUT:-$root/experiments/results/unkernel-profile.txt}
image=podvm-504/build17:1
export LC_ALL=C

[ -x "$podvm" ] || { echo "518: no podvm $podvm" >&2 && exit 2; }
[ -x "$runner" ] || { echo "518: no runner $runner" >&2 && exit 2; }
"$podvm" image inspect "$image" >/dev/null 2>&1 || { echo "518: no image $image: run experiment 504 first" >&2 && exit 2; }
node=$(ls -d "$HOME"/.local/share/podvm/tools/node/*/bin/node 2>/dev/null | head -1)
node=${UNKERNEL_NODE:-$node}
[ -x "$node" ] || { echo "518: no node: run one podvm run --podvm-tier=unkernel first" >&2 && exit 2; }
rm -rf "$work" && mkdir -p "$work/prof" "$(dirname -- "$out")" || exit 2
: >"$out" || exit 2
show() { printf '%s\n' "$*" | tee -a "$out"; }
printf '#!/bin/sh\nexec "%s" --cpu-prof --cpu-prof-dir="%s" --cpu-prof-interval=500 "$@"\n' "$node" "$work/prof" >"$work/node" &&
	chmod +x "$work/node" || exit 2

show "518: the host profile of the unkernel tier on a compile workload"
show "UTC $(date -u +%Y-%m-%dT%H:%M:%SZ); host $(uname -m) $(nproc) CPUs; $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2- | sed 's/^ //')"
show "podvm $("$podvm" version 2>/dev/null | head -1); tree $(cd "$root" && git describe --always --dirty 2>/dev/null || echo -); node $("$node" --version); sampling interval 500 us"
show "workload: gcc -O2 -c of m1.c to m3.c one after the other, then make -j4 of the 17 files; a new VM of 4 vCPUs"
sock=$work/daemon.sock
UNKERNEL_NODE=$work/node UNKERNEL_OCI_DAEMON_SOCK=$sock PATH=$(dirname -- "$runner"):$PATH \
	timeout 1800 "$podvm" run --rm --podvm-tier=unkernel --podvm-cpus 4 "$image" sh -c \
	'cd /src && make -s clean && for i in 1 2 3; do gcc -O2 -c m$i.c -o /tmp/p$i.o || exit 9; done && make -s clean && make -s -j4 >/dev/null && ./t' \
	>"$work/run.log" 2>&1
rc=$?
UNKERNEL_NODE=$work/node UNKERNEL_OCI_DAEMON_SOCK=$sock "$runner" daemon stop >>"$work/run.log" 2>&1
# The VM writes its profiles when its threads end: wait for the profile
# of a worker (a thread number above 0 in the name), then for the files to
# stop growing.
i=0
while [ "$i" -lt 60 ] && ! ls "$work/prof"/CPU.*.*.*.[1-9]*.cpuprofile >/dev/null 2>&1; do sleep 1 && i=$((i + 1)); done
sleep 5
[ "$rc" -eq 0 ] && grep -aqx 'test ok' "$work/run.log" || { show "FAIL: the run exited $rc: $(tail -2 "$work/run.log" | tr '\n' ' ')" && show "result 1" && exit 1; }
python3 -I - "$work/prof" >"$work/shares.txt" <<'EOF'
import collections, glob, json, os, re, sys
prof = sys.argv[1]
files = sorted(glob.glob(os.path.join(prof, "CPU.*.cpuprofile")))
# The VM is the process with the most threads (the client node of the run has one).
by_pid = collections.defaultdict(list)
for f in files:
    by_pid[os.path.basename(f).split(".")[3]].append(f)
if not by_pid:
    print("FAIL: no profile"); sys.exit(1)
vm = max(by_pid.values(), key=len)
def key(cf):
    name = cf["functionName"] or "(anonymous)"
    if name in ("(idle)", "(program)", "(garbage collector)", "(root)"):
        return name
    return ("wasm:" if "wasm" in cf["url"] or "wasm" in name else "js:") + name
total = collections.Counter()
for f in vm:
    p = json.load(open(f))
    nodes = {n["id"]: n["callFrame"] for n in p["nodes"]}
    per = collections.Counter()
    for nid, k in collections.Counter(p["samples"]).items():
        per[key(nodes[nid])] += k
    s = sum(per.values())
    busy = s - per["(idle)"]
    print(f"thread {os.path.basename(f).split('.')[4]}: {s} samples, busy {100 * busy / s:.1f}%")
    for k, v in per.most_common(6):
        print(f"  {100 * v / s:5.1f}% {k[:90]}")
    total.update(per)
s = sum(total.values())
busy = s - total["(idle)"]
print(f"all {len(vm)} threads of the VM: {s} samples; shares of the busy samples:")
for k, v in total.most_common(16):
    if k != "(idle)":
        print(f"  {100 * v / busy:5.1f}% {k[:90]}")
EOF
prc=$?
tee -a "$out" <"$work/shares.txt"
[ "$prc" -eq 0 ] || { show "result 1" && exit 1; }
show "result 0"
