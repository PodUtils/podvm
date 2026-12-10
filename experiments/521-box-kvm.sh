#!/bin/sh
# Question: on a host with /dev/kvm, does `podvm box` make a box on the
# rung machine, keep it, and do the verbs of T-2310 (ls, stop, exec, start,
# rm) act on it from a new project directory in a new HOME?
#
# TODO/cli.md T-2305 (the box) and T-2310 (the verbs): the KVM proof that
# the cloud host could not give. The box is a guest of the machine tier.
#
# Pinned inputs:
#   podvm   PODVM_521_BIN (default the release build of the workspace)
#   KVM     /dev/kvm that this user can open; qemu-system-x86_64 on PATH
#           (the job `init` of .github/workflows/kvm.yml gives both)
#   image   mirror.gcr.io/library/debian:trixie-slim with --image (the
#           default image of `podvm box` before TODO/cli.md T-2308)
#   HOME    a new directory; PODVM_STORE is unset, so the store is in HOME
#
# Clauses:
#   1. `doctor --fetch` (bounded) exits 0 or 1 and leaves the machine
#      profile ready: the next clause is the proof of that.
#   2. `box -- sh -c 'exit 7'` exits 7 and stderr names "new box on the
#      rung machine" with the grade hardware_vm.
#   3. `box -- true` exits 0 and stderr names "kept box".
#   4. `box ls -q` lists one box, and `box ls` shows it.
#   5. `box stop` exits 0, and `box exec -- true` is refused (exit 125) with
#      "start it with: podvm box start".
#   6. `box start` exits 0, and `box exec -- sh -c 'exit 4'` exits 4.
#   7. `box rm` exits 0, `box ls -q` is empty and no qemu-system process
#      of this run stays.
#
# Exit: 0 each clause matched, 1 a clause disagreed, 2 the experiment
# could not run.

# `end` runs from the trap.
# shellcheck disable=SC2317
set -u
ROOT=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
BIN="${PODVM_521_BIN:-$ROOT/target/x86_64-unknown-linux-musl/release/podvm}"
OUT="${PODVM_521_OUT:-$ROOT/experiments/results/box-kvm.txt}"
export LC_ALL=C

mkdir -p "$(dirname -- "$OUT")"
: >"$OUT"
say() { printf '%s\n' "$*" | tee -a "$OUT"; }
skip() { say "SKIP: $*: COULD NOT RUN"; exit 2; }
fail=0
bad() { say "FAIL: $*"; fail=1; }
ok() { say "PASS: $*"; }

[ -x "$BIN" ] || skip "no podvm at $BIN"
{ [ -r /dev/kvm ] && [ -w /dev/kvm ]; } || skip "no /dev/kvm that this user can open"
for c in qemu-system-x86_64 timeout pgrep; do
	command -v "$c" >/dev/null 2>&1 || skip "no $c"
done
WORK=$(mktemp -d "${TMPDIR:-/var/tmp}/podvm-521.XXXXXX") || skip "no scratch directory"
mkdir -p "$WORK/home" "$WORK/project"
unset PODVM_STORE
HOME="$WORK/home"
export HOME
# The proof sees the guests of this run only: the emulators that stood
# before the start are not its subject.
BEFORE=$(pgrep -f qemu-system 2>/dev/null | sort | tr '\n' ' ')
end() {
	rc=$?
	trap - EXIT HUP INT TERM
	(cd "$WORK/project" && timeout -k 10 120 "$BIN" box rm </dev/null >/dev/null 2>&1)
	rm -rf -- "$WORK"
	exit "$rc"
}
trap end EXIT
trap 'exit 1' HUP INT TERM

# P T ARGS: podvm from the project directory, stdin closed.
P() {
	t=$1
	shift
	(cd "$WORK/project" && timeout -k 10 "$t" "$BIN" "$@" </dev/null)
}
show() { sed 's/^/  | /' "$WORK/err" | tee -a "$OUT"; }

say "== conditions"
say "question  does podvm box keep a guest of the machine tier, and do the verbs act on it?"
say "date      $(date -u +%Y-%m-%dT%H:%M:%SZ)"
say "arch      $(uname -m)"
say "kernel    $(uname -sr)"
say "revision  $(git -C "$ROOT" rev-parse HEAD 2>/dev/null || echo -)"
say "qemu      $(qemu-system-x86_64 --version | head -1)"
say "podvm     $("$BIN" --version 2>/dev/null | head -1)"
say "HOME      new directory (substituted: \$WORK/home)"
say "== clauses"

P 900 doctor --fetch >"$WORK/out" 2>"$WORK/err"
rc=$?
show
if [ "$rc" -eq 0 ] || [ "$rc" -eq 1 ]; then ok "1: doctor --fetch exit $rc"; else bad "1: doctor --fetch exit $rc"; fi

P 900 box --image mirror.gcr.io/library/debian:trixie-slim -- sh -c 'exit 7' >"$WORK/out" 2>&1
rc=$?
cp "$WORK/out" "$WORK/err"
show
if [ "$rc" -eq 7 ]; then ok "2: exit 7"; else bad "2: exit $rc, want 7"; fi
if grep -q 'new box on the rung machine' "$WORK/out"; then ok "2: new box on the rung machine"; else bad "2: no 'new box on the rung machine'"; fi
if grep -q 'new box on the rung machine (grade hardware_vm)' "$WORK/out"; then ok "2: grade hardware_vm"; else bad "2: no grade hardware_vm"; fi

P 300 box --image mirror.gcr.io/library/debian:trixie-slim -- true >"$WORK/out" 2>&1
rc=$?
cp "$WORK/out" "$WORK/err"
show
if [ "$rc" -eq 0 ]; then ok "3: exit 0"; else bad "3: exit $rc, want 0"; fi
if grep -q 'kept box' "$WORK/out"; then ok "3: kept box"; else bad "3: no 'kept box'"; fi

P 120 box ls -q >"$WORK/out" 2>>"$OUT"
rc=$?
NAME=$(head -1 "$WORK/out")
n=$(grep -c . "$WORK/out")
if [ "$rc" -eq 0 ] && [ "$n" -eq 1 ] && [ -n "$NAME" ]; then ok "4: ls -q lists one box ($NAME)"; else bad "4: ls -q exit $rc, $n lines"; fi
P 120 box ls >"$WORK/out" 2>>"$OUT"
cat "$WORK/out" >>"$OUT"
if [ -n "$NAME" ] && grep -Fq "$NAME" "$WORK/out"; then ok "4: ls shows the box"; else bad "4: ls does not show the box"; fi

P 300 box stop >/dev/null 2>"$WORK/err"
rc=$?
show
if [ "$rc" -eq 0 ]; then ok "5: stop exit 0"; else bad "5: stop exit $rc"; fi
P 300 box exec -- true >"$WORK/out" 2>&1
rc=$?
cp "$WORK/out" "$WORK/err"
show
if [ "$rc" -eq 125 ]; then ok "5: exec on a stopped box exit 125"; else bad "5: exec on a stopped box exit $rc, want 125"; fi
if grep -q 'start it with: podvm box start' "$WORK/out"; then ok "5: names podvm box start"; else bad "5: no 'start it with: podvm box start'"; fi

P 600 box start >/dev/null 2>"$WORK/err"
rc=$?
show
if [ "$rc" -eq 0 ]; then ok "6: start exit 0"; else bad "6: start exit $rc"; fi
P 300 box exec -- sh -c 'exit 4' >/dev/null 2>"$WORK/err"
rc=$?
show
if [ "$rc" -eq 4 ]; then ok "6: exec exit 4"; else bad "6: exec exit $rc, want 4"; fi

P 300 box rm >/dev/null 2>"$WORK/err"
rc=$?
show
if [ "$rc" -eq 0 ]; then ok "7: rm exit 0"; else bad "7: rm exit $rc"; fi
P 120 box ls -q >"$WORK/out" 2>>"$OUT"
if [ "$(grep -c . "$WORK/out")" -eq 0 ]; then ok "7: ls is empty"; else bad "7: ls is not empty"; fi
sleep 2
AFTER=$(pgrep -f qemu-system 2>/dev/null | sort | tr '\n' ' ')
if [ "$AFTER" = "$BEFORE" ]; then
	ok "7: no qemu-system process of this run"
else
	bad "7: qemu-system stays: $(pgrep -af qemu-system | head -3)"
fi

say "== result"
if [ "$fail" -eq 0 ]; then say "PASS: each clause matched"; else say "FAIL: a clause disagreed"; fi
exit "$fail"
