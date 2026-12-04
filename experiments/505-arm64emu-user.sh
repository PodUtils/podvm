#!/bin/sh
# SPDX-License-Identifier: 0BSD
#
# Is arm64emu-user (arm64chroot, JIT mode) faster than qemu-aarch64 for an
# arm64 root on an x86_64 host? (TODO/machine.md T-2126)
#
# Method: one pinned Alpine 3.20 minirootfs for aarch64 (SHA-256 checked).
# Each workload runs ROUNDS times, interleaved, two ways:
#   qemu:  the static qemu-aarch64 of the second argument, registered with
#          flags POF in the binfmt_misc instance of a new user namespace
#          (`unshare -Urm`, as podvm's userns rung does; the host's
#          registrations do not change), then `chroot ROOT /bin/sh -c W`;
#   emu:   `ARM64CHROOT -j ROOT /bin/sh -c W` (its own path containment).
# Each time is the wall time of the whole command, start-up included; the
# median of each way is printed. The output of each workload must be the
# same both ways.
#
# Usage: 505-arm64emu-user.sh ARM64CHROOT QEMU_AARCH64 [ROUNDS] [WORKDIR]
# Exit: 0 measured (each output the same), 1 an output differs, 2 the
# measurement could not run.
set -u
EMU=${1:?usage: 505-arm64emu-user.sh ARM64CHROOT QEMU_AARCH64 [ROUNDS] [WORKDIR]}
QEMU=${2:?usage: 505-arm64emu-user.sh ARM64CHROOT QEMU_AARCH64 [ROUNDS] [WORKDIR]}
ROUNDS=${3:-5}
WORK=${4:-$(mktemp -d /var/tmp/podvm-505.XXXXXX)}
URL=https://dl-cdn.alpinelinux.org/alpine/v3.20/releases/aarch64/alpine-minirootfs-3.20.10-aarch64.tar.gz
SHA=61ac877fdbcee6914731bc22a4ed5668ea3470f201f97a7078931c48b71bbeec

echo "question: arm64chroot -j against qemu-aarch64 (userns binfmt), arm64 Alpine root"
echo "utc: $(date -u +%Y-%m-%dT%H:%M:%SZ)"
echo "host: $(uname -srm); cpu: $(grep -m1 'model name' /proc/cpuinfo | cut -d: -f2-); cpus: $(nproc)"
echo "load: $(cut -d' ' -f1-3 /proc/loadavg)"
echo "emu: $EMU ($(sha256sum "$EMU" | cut -c1-16)); qemu: $QEMU ($("$QEMU" --version | head -1))"
echo "rootfs: $URL ($SHA); rounds: $ROUNDS"

ROOT=$WORK/root
if [ ! -x "$ROOT/bin/busybox" ]; then
  mkdir -p "$ROOT" || exit 2
  curl -qfsS -o "$WORK/rootfs.tgz" "$URL" || { echo "fetch failed"; exit 2; }
  echo "$SHA  $WORK/rootfs.tgz" | sha256sum -c - >/dev/null || { echo "SHA-256 differs"; exit 2; }
  tar -C "$ROOT" -xzf "$WORK/rootfs.tgz" || exit 2
fi

MAGIC='\x7fELF\x02\x01\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x02\x00\xb7\x00'
MASK='\xff\xff\xff\xff\xff\xff\xff\x00\xff\xff\xff\xff\xff\xff\xff\xff\xfe\xff\xff\xff'

way_qemu() { # workload
  unshare -Urm sh -c '
    mount -t binfmt_misc binfmt_misc /proc/sys/fs/binfmt_misc || exit 2
    printf ":podvm505:M::%s:%s:%s:POF" "$1" "$2" "$3" > /proc/sys/fs/binfmt_misc/register || exit 2
    exec chroot "$4" /bin/sh -c "$5"' sh "$MAGIC" "$MASK" "$QEMU" "$ROOT" "$1"
}
way_emu() { "$EMU" -j "$ROOT" /bin/sh -c "$1"; }

# name|workload
W1='forks|i=0; while [ $i -lt 300 ]; do /bin/true; i=$((i+1)); done; echo $i'
W2='shell|i=0; s=0; while [ $i -lt 200000 ]; do s=$((s+i%7)); i=$((i+1)); done; echo $s'
W3='md5|seq 1 1500000 | md5sum'
W4='gzip|seq 1 800000 | gzip -6 | wc -c'

median() { sort -n | awk '{a[NR]=$1} END {print a[int((NR+1)/2)]}'; }
now() { date +%s%N; }
status=0
for w in "$W1" "$W2" "$W3" "$W4"; do
  name=${w%%|*}; body=${w#*|}
  : > "$WORK/$name.qemu"; : > "$WORK/$name.emu"
  r=1
  while [ $r -le "$ROUNDS" ]; do
    for way in qemu emu; do
      t0=$(now); out=$(way_$way "$body" 2>&1); code=$?; t1=$(now)
      echo $(( (t1 - t0) / 1000000 )) >> "$WORK/$name.$way"
      echo "$out" > "$WORK/$name.$way.out"
      [ $code -eq 0 ] || { echo "$name $way round $r: exit $code: $out"; status=2; }
    done
    r=$((r + 1))
  done
  cmp -s "$WORK/$name.qemu.out" "$WORK/$name.emu.out" || { echo "$name: the outputs differ"; [ $status -eq 0 ] && status=1; }
  q=$(median < "$WORK/$name.qemu"); e=$(median < "$WORK/$name.emu")
  echo "$name: qemu median ${q} ms, arm64chroot -j median ${e} ms, qemu/emu $(awk "BEGIN {printf \"%.2f\", $q/$e}") (each: qemu $(tr '\n' ' ' < "$WORK/$name.qemu"); emu $(tr '\n' ' ' < "$WORK/$name.emu"))"
done
echo "load at end: $(cut -d' ' -f1-3 /proc/loadavg)"
exit $status
