#!/bin/sh
# SPDX-License-Identifier: 0BSD
# Question: does the core slice of the GitHub-hosted snapshot of podrunner
# boot on the machine tier with its own kernel and systemd as PID 1 of the
# guest, and do the file capabilities of the image hold there?
#
# TODO/machine.md T-1994 (PodUtils/podrunner#313 ask 2, #316 ask 2) and
# T-1999 (#316 ask 4). Run as a user that is not root, on an x86_64 host
# with about 20 GB free under WORK: the tree of the slice (7.7 GB) and its
# root disk (8.2 GB). TCG is enough; with a usable /dev/kvm, clause 3
# also asks for nested KVM.
#
# Inputs:
#   PODVM_507_BIN    the podvm binary (required)
#   PODVM_507_WORK   an empty scratch directory of the user (default: a new
#                    one under /var/tmp)
#   PODVM_507_SLICE  a tar of the OCI layout of the slice (as hosted-boot.yml
#                    of podrunner makes it); else the script runs slice.py of
#                    podrunner at the pinned commit, checked by its SHA-256.
#
# Pinned inputs:
#   snapshot  ghcr.io/podutils/podrunner-hosted@sha256:d00306d8... (ubuntu24
#             20261116.376.1, amd64, kernel 7.0.0-1017-azure)
#   slice.py  PodUtils/podrunner cd97e9fb, SHA-256 d7175603...
#
# Clauses:
#   1. PODVM_MACHINE_IMAGE_KERNEL=1, `run --rm --verbose --podvm-tier=machine
#      --podvm-init=image --podvm-net none --podvm-mem 4g` of the slice
#      exits 7 (the code of the command): the notice names the kernel of the
#      image and a root disk built now; `uname -r` is the kernel of the
#      label of the snapshot; PID 1 is systemd and PID 2 kthreadd;
#      `systemctl is-system-running` gives running or degraded; `getcap`
#      gives cap_net_raw=ep for /usr/bin/ping and /usr/bin/mtr-packet; as
#      runner, `ping -4 -n -e 0 -c 1 -W 1 127.0.0.1` (a raw socket) gets a
#      reply; an identical 0755 copy with no capability fails as runner.
#   2. A second run takes the root disk from the cache and exits 7; the
#      guest loads the vsock modules of the image (`modprobe
#      vmw_vsock_virtio_transport`).
#   3. Under KVM only: in the guest, after `modprobe kvm_intel` or
#      `kvm_amd`, KVM_CREATE_VM on /dev/kvm gives a VM (nested KVM). Under
#      TCG the line is recorded, not a clause (-cpu max of TCG has SVM).
#   4. No emulator, run directory or partial file stays.
#
# Exit 0 is a match, 1 is a failed clause, and 2 means that the proof
# could not run.
set -u

SNAPSHOT=sha256:d00306d81d0eee8b5fbba72fc353924df84bb074fd0dcadc60baf3b55fe66f0e
KERNEL=7.0.0-1017-azure
SLICE_URL=https://raw.githubusercontent.com/PodUtils/podrunner/cd97e9fb1d6f130091cd8f01285aec43c0baa912/scripts/hosted/slice.py
SLICE_SHA=d7175603c11855d1b981d285230512a90ff7d3d9733229bd39da450edab75dfa
REF=hosted:core
BOUND=2400
REPORT=$(cd "$(dirname "$0")" && pwd)/results/machine-hosted-slice.txt

skip() { echo "COULD NOT RUN: $*" | tee -a "$REPORT" >&2; exit 2; }
note() { echo "$*" >>"$REPORT"; }
fail=0
bad() { note "  FAIL $1: $2"; fail=1; }

: >"$REPORT"
note "Does the core slice of the hosted snapshot boot on the machine tier with its kernel and systemd, and do its file capabilities hold?"
[ "$(id -u)" -ne 0 ] || skip "run as a user that is not root"
BIN=${PODVM_507_BIN:-}
[ -x "$BIN" ] || skip "PODVM_507_BIN is not an executable podvm"
WORK=${PODVM_507_WORK:-$(mktemp -d /var/tmp/podvm-507.XXXXXXXX)} || skip "no scratch directory"
mkdir -p "$WORK/home" || skip "cannot make $WORK/home"
if [ -r /dev/kvm ] && [ -w /dev/kvm ]; then ACCEL=kvm; else ACCEL=tcg; fi
note "$(date -u +%Y-%m-%dT%H:%M:%SZ) $(uname -sr), uid $(id -u), accel $ACCEL"
note "podvm $("$BIN" --version 2>&1) SHA-256 $(sha256sum "$BIN" | cut -d' ' -f1)"
note "snapshot $SNAPSHOT, kernel $KERNEL"

P() { env HOME="$WORK/home" PODVM_STORE="$WORK/store" PODVM_SPARE_TREE=0 "$BIN" "$@"; }

# ---- the slice ------------------------------------------------------------
slice=${PODVM_507_SLICE:-}
if [ -z "$slice" ]; then
	curl -qfsSL --retry 4 -o "$WORK/slice.py" "$SLICE_URL" || skip "cannot fetch slice.py"
	echo "$SLICE_SHA  $WORK/slice.py" | sha256sum -c --quiet || skip "slice.py is not the pinned SHA-256"
	python3 -I "$WORK/slice.py" --digest "$SNAPSHOT" --ref "$REF" --out "$WORK/slice" \
		--layers "$WORK/layers" >"$WORK/slice.digest" 2>"$WORK/slice.err" || skip "slice.py failed: $(tail -1 "$WORK/slice.err")"
	(cd "$WORK/slice" && find . -type f | sed 's#^\./##' | sort | tar -cf "$WORK/slice.tar" --no-recursion -T -) ||
		skip "cannot tar the slice"
	rm -rf "$WORK/slice"
	slice=$WORK/slice.tar
	note "slice $(cat "$WORK/slice.digest"), layers $(tr '\n' ' ' <"$WORK/layers")"
fi
P load -i "$slice" >"$WORK/load.log" 2>&1 || skip "podvm load failed: $(tail -1 "$WORK/load.log")"
[ -z "${PODVM_507_SLICE:-}" ] && rm -f "$slice"
# T-1999: the first run extracts the slice. On the default rung of a host
# with user namespaces the extraction sets security.capability on the tree
# as v3 with the user's uid as its root id (the fault of the root disk that
# FORMAT 2 fixes); with no namespace the kernel refuses it and the sidecar
# keeps the image's value. The note records which one the guest gets.
P run --rm --entrypoint /bin/true "$REF" >"$WORK/extract.log" 2>&1 ||
	note "the run on the default rung: $(tail -1 "$WORK/extract.log")"
tree=$(ls -d "$WORK"/store/rootfs/sha256_*/rootfs 2>/dev/null | head -1)
note "tree capability of /usr/bin/ping: $(python3 -I -c '
import os, sys
try:
    v = os.getxattr(sys.argv[1] + "/usr/bin/ping", "security.capability", follow_symlinks=False)
except OSError as e:
    print("none on the tree (%s); the sidecar holds it" % e.strerror)
else:
    print("v%d, %d bytes, root id %s" % (v[3], len(v), int.from_bytes(v[20:24], "little") if len(v) == 24 else "-"))
' "$tree" 2>&1)"

# ---- the payload ------------------------------------------------------------
cat >"$WORK/payload.sh" <<'EOF'
echo KERNEL=$(uname -r)
echo PID1=$(cat /proc/1/comm) PID2=$(cat /proc/2/comm)
echo STATE=$(systemctl is-system-running)
systemctl --failed --no-legend --plain | sed 's/^/FAILED /'
getcap /usr/bin/ping /usr/bin/mtr-packet | sed 's/^/GETCAP /'
u=$(id -u runner); g=$(id -g runner); echo RUNNER=$u:$g
cp /usr/bin/ping /tmp/ping-nocap; chmod 0755 /tmp/ping-nocap
ip link set lo up 2>/dev/null
as() { setpriv --reuid=$u --regid=$g --clear-groups --inh-caps=-all "$@"; }
as /usr/bin/ping -4 -n -e 0 -c 1 -W 1 127.0.0.1 >/tmp/p1 2>&1; echo PING-CAP=$?; sed 's/^/  | /' /tmp/p1
as /tmp/ping-nocap -4 -n -e 0 -c 1 -W 1 127.0.0.1 >/tmp/p2 2>&1; echo PING-NOCAP=$?; sed 's/^/  | /' /tmp/p2
if [ "${1:-}" = second ]; then
  modprobe vmw_vsock_virtio_transport 2>&1 | sed 's/^/MODPROBE /'
  echo VSOCK=$(grep -E '^(vsock|vmw_vsock_virtio_transport) ' /proc/modules | cut -d' ' -f1 | sort | tr '\n' ,)
  { modprobe kvm_intel || modprobe kvm_amd; } 2>&1 | sed 's/^/MODPROBE /'
  # /dev/kvm alone is not enough (TCG gives -cpu max SVM): make a VM.
  python3 -I -c 'import fcntl, os
try:
    fd = os.open("/dev/kvm", os.O_RDWR)
    vm = fcntl.ioctl(fd, 0xAE01, 0)
    print("NESTED=yes api %d" % fcntl.ioctl(fd, 0xAE00, 0))
except OSError as e:
    print("NESTED=no (%s)" % (e.strerror or e))' 2>&1
  echo KVMMOD=$(grep -E '^kvm_(intel|amd) ' /proc/modules | cut -d' ' -f1)
fi
exit 7
EOF

run() {
	tag=$1
	shift
	t0=$(date +%s)
	timeout -k 10 "$BOUND" env HOME="$WORK/home" PODVM_STORE="$WORK/store" PODVM_SPARE_TREE=0 \
		PODVM_MACHINE_IMAGE_KERNEL=1 PODVM_INIT_BOOT_TIMEOUT=1800 \
		"$BIN" run --rm --verbose --podvm-tier=machine --podvm-init=image --podvm-net none \
		--podvm-mem 4g --podvm-cpus 4 "$REF" sh -c "$(cat "$WORK/payload.sh")" sh "$@" \
		>"$WORK/$tag.out" 2>"$WORK/$tag.err"
	rc=$?
	note ""
	note "== $tag: exit $rc in $(($(date +%s) - t0)) s"
	sed 's/^/  | /' "$WORK/$tag.out" >>"$REPORT"
	grep 'machine tier:' "$WORK/$tag.err" | sed 's/^/  notice /' >>"$REPORT"
	return "$rc"
}
has() { grep -Eq "$2" "$WORK/$1.out"; }

# ---- clause 1 ------------------------------------------------------------------
run first first
rc=$?
[ "$rc" -eq 7 ] || bad 1 "exit $rc, not 7: $(tail -1 "$WORK/first.err")"
grep -q "root disk built now.*the kernel $KERNEL of the image" "$WORK/first.err" ||
	bad 1 "no notice of a root disk built now and the kernel of the image"
has first "^KERNEL=$KERNEL\$" || bad 1 "uname -r is not $KERNEL"
has first '^PID1=systemd PID2=kthreadd$' || bad 1 "PID 1 is not systemd of the guest"
has first '^STATE=(running|degraded)$' || bad 1 "systemd is not running or degraded"
has first '^GETCAP /usr/bin/ping cap_net_raw=ep$' || bad 1 "getcap of ping"
has first '^GETCAP /usr/bin/mtr-packet cap_net_raw=ep$' || bad 1 "getcap of mtr-packet"
has first '^PING-CAP=0$' || bad 1 "ping with its capability failed as runner"
has first '^PING-NOCAP=0$' && bad 1 "the copy with no capability got a raw socket (the control)"
has first '^PING-NOCAP=' || bad 1 "no result of the control"

# ---- clause 2 and 3 -------------------------------------------------------------
run second second
rc=$?
[ "$rc" -eq 7 ] || bad 2 "exit $rc, not 7: $(tail -1 "$WORK/second.err")"
grep -q "root disk from the cache" "$WORK/second.err" || bad 2 "the second run did not take the root disk from the cache"
has second '^VSOCK=.*vmw_vsock_virtio_transport,.*' && has second '^VSOCK=.*vsock,' ||
	bad 2 "the vsock modules of the image did not load"
if [ "$ACCEL" = kvm ]; then
	has second '^NESTED=yes' || bad 3 "the guest under KVM cannot make a VM of its own (nested KVM)"
else
	note "  3: not measured (TCG)"
fi

# ---- clause 4 ----------------------------------------------------------------------
if pgrep -f "qemu-system.*$WORK" >/dev/null; then
	bad 4 "an emulator stayed"
	pkill -9 -f "qemu-system.*$WORK"
fi
ls -d "$WORK"/store/machine/run-* "$WORK"/store/machine/*.partial-* >/dev/null 2>&1 &&
	bad 4 "a run directory or a partial file stayed"

note ""
if [ "$fail" -eq 0 ]; then
	note "PASS: THE HOSTED SLICE BOOTS ON THE MACHINE TIER"
else
	note "FAIL: see the clauses above"
fi
cat "$REPORT"
[ -z "${PODVM_507_WORK:-}" ] && chmod -R u+w "$WORK" 2>/dev/null && rm -rf "$WORK"
exit "$fail"
