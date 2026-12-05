#!/bin/sh
# SPDX-License-Identifier: 0BSD
#
# Does r64m build a C package faster than qemu-x86_64 for an amd64 image
# on an arm64 host, with the same output? (TODO/machine.md T-2126, Prove)
#
# Method: `podvm run --rm --platform linux/amd64 IMAGE` with
# PODVM_EMULATOR=r64m (r64m registered as `r64m-binfmt` in podvm's own
# binfmt_misc instance) and with PODVM_EMULATOR=qemu (podvm's static
# qemu-x86_64), ROUNDS times each, interleaved. Each run installs
# build-base, then writes FILES C files, compiles each with `gcc -O2`, links
# them and runs the program. The guest times the compile and the link
# alone (`/proc/uptime` before and after: busybox `date` of Alpine gives
# no `%N`, and run 47456332546 measured 0 ms with it), so the install and
# the start of podvm are out of the figure. The output of the program must be the same
# both ways. Each run has a bound of 20 minutes, and no emulator may stay
# after a run.
#
# Input: PODVM_511_BIN (an aarch64 podvm), PODVM_511_R64M (a directory
# that holds a static r64m), PODVM_511_IMAGE (default
# mirror.gcr.io/library/alpine:3.22), PODVM_511_ROUNDS (default 3),
# PODVM_511_FILES (default 24).
# Last, one run with no PODVM_EMULATOR must go through r64m (the default
# of T-2126 on an arm64 host).
# Exit: 0 measured, the same output, r64m faster (medians) and the default;
# 1 an output differs, a run failed, r64m is not faster or not the default; 2 COULD NOT RUN (an input is
# missing, the host is not arm64).
set -u
BIN=${PODVM_511_BIN:-}
R64M_DIR=${PODVM_511_R64M:-}
IMAGE=${PODVM_511_IMAGE:-mirror.gcr.io/library/alpine:3.22}
ROUNDS=${PODVM_511_ROUNDS:-3}
FILES=${PODVM_511_FILES:-24}

skip() { echo "COULD NOT RUN: $1"; exit 2; }
[ "$(uname -m)" = aarch64 ] || skip "the host is $(uname -m), not aarch64"
[ -n "$BIN" ] && [ -x "$BIN" ] || skip "PODVM_511_BIN names no podvm"
[ -n "$R64M_DIR" ] && [ -x "$R64M_DIR/r64m" ] || skip "PODVM_511_R64M names no directory with r64m"
case $ROUNDS$FILES in *[!0-9]*) skip "PODVM_511_ROUNDS and PODVM_511_FILES are numbers" ;; esac

echo "question: r64m against qemu-x86_64 for an amd64 C build on arm64 (T-2126)"
echo "utc: $(date -u +%Y-%m-%dT%H:%M:%SZ)"
echo "host: $(uname -srm); cpus: $(nproc); load: $(cut -d' ' -f1-3 /proc/loadavg)"
echo "podvm: $("$BIN" version 2>/dev/null | head -1); r64m: $(sha256sum "$R64M_DIR/r64m" | cut -c1-16)"
echo "image: $IMAGE; rounds: $ROUNDS; files: $FILES"

WORK=$(mktemp -d "${RUNNER_TEMP:-/var/tmp}/podvm-511.XXXXXX") || skip "no work directory"
# The guest script: FILES functions, one main, a timed build, the output.
GUEST='set -e
apk add -q --no-cache build-base >/dev/null
mkdir -p /b && cd /b
n=$1
i=0
while [ $i -lt $n ]; do
  cat >f$i.c <<EOF
unsigned long f$i(unsigned long x) {
  unsigned long s = x;
  for (int k = 0; k < 64; k++) s = s * 6364136223846793005UL + (s >> 7) + $i;
  return s;
}
EOF
  i=$((i+1))
done
{ i=0; while [ $i -lt $n ]; do echo "unsigned long f$i(unsigned long);"; i=$((i+1)); done
  echo "#include <stdio.h>"
  echo "int main(void) { unsigned long s = 1;"
  i=0; while [ $i -lt $n ]; do echo "  s = f$i(s);"; i=$((i+1)); done
  echo "  printf(\"%lu\\n\", s); return 0; }"; } >main.c
t0=$(cut -d" " -f1 /proc/uptime)
for c in *.c; do gcc -O2 -c "$c"; done
gcc -o prog *.o
t1=$(cut -d" " -f1 /proc/uptime)
echo "out $(./prog)"
echo "ms $(awk -v a="$t0" -v b="$t1" "BEGIN { printf \"%d\", (b - a) * 1000 }")"'

way() { # emulator round
  out=$WORK/$1-$2.txt
  rc=0
  PATH="$R64M_DIR:$PATH" PODVM_EMULATOR=$1 PODVM_STORE="$WORK/store" \
    timeout 20m "$BIN" run --rm --platform linux/amd64 "$IMAGE" sh -c "$GUEST" sh "$FILES" \
    >"$out" 2>"$WORK/$1-$2.err" || rc=$?
  if pgrep -a 'r64m|qemu-x86_64' >/dev/null; then
    echo "an emulator stayed after the run $1 $2"; pkill -9 -f 'r64m|qemu-x86_64'; rc=99
  fi
  echo "$1 round $2: exit $rc, build $(sed -n 's/^ms //p' "$out") ms"
  [ "$rc" = 0 ] || { tail -3 "$WORK/$1-$2.err"; return 1; }
}

fail=0
r=1
while [ "$r" -le "$ROUNDS" ]; do
  way qemu "$r" || fail=1
  way r64m "$r" || fail=1
  r=$((r + 1))
done
grep -h 'running it through' "$WORK"/qemu-1.err "$WORK"/r64m-1.err 2>/dev/null | cut -c1-240

# The default (T-2126): with no PODVM_EMULATOR and r64m on PATH, an amd64
# image on this host runs through r64m, and the line of the run says so.
rc=0
env -u PODVM_EMULATOR PATH="$R64M_DIR:$PATH" PODVM_STORE="$WORK/store" \
  timeout 5m "$BIN" run --rm --platform linux/amd64 "$IMAGE" uname -m \
  >"$WORK/default.out" 2>"$WORK/default.err" || rc=$?
if [ "$rc" = 0 ] && [ "$(cat "$WORK/default.out")" = x86_64 ] &&
  grep -q 'running it through r64m' "$WORK/default.err"; then
  echo "default: r64m serves an amd64 image with no PODVM_EMULATOR"
else
  echo "default: exit $rc, $(cat "$WORK/default.out"); r64m is not the default"
  grep -h 'running it through' "$WORK/default.err" | cut -c1-240
  fail=1
fi

median() { sed -n 's/^ms //p' "$WORK"/"$1"-*.txt | sort -n | awk '{a[NR]=$1} END {if (NR) print a[int((NR+1)/2)]}'; }
mq=$(median qemu)
mr=$(median r64m)
echo "median build: qemu-x86_64 ${mq:--} ms, r64m ${mr:--} ms"
# A figure of 0 or none is a fault of the measure, not a result.
case "$mq.$mr" in .* | *. | 0.* | *.0) rm -rf "$WORK"; skip "no build time was measured" ;; esac
outs=$(sed -n 's/^out //p' "$WORK"/*-*.txt | sort -u | wc -l)
[ "$outs" = 1 ] || { echo "the outputs differ ($outs values)"; fail=1; }
if [ -n "$mq" ] && [ -n "$mr" ] && [ "$mr" -lt "$mq" ]; then
  echo "r64m is faster: $(awk "BEGIN {printf \"%.2f\", $mq / $mr}") times qemu-x86_64"
else
  echo "r64m is not faster"; fail=1
fi
rm -rf "$WORK"
exit "$fail"
