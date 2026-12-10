#!/bin/sh
# TODO/gate.md T-2288 (PodUtils/podvm#801): the checks that run INSIDE the
# Colab-like container of .github/workflows/colab.yml.
#
# The container is root with CAP_SYS_ADMIN and no NET_ADMIN, under an
# AppArmor profile that denies a fresh proc mount. Usage:
#   colab-like.sh PODVM_BINARY OUTDIR [pivot-refused]
# Without a mode, the container has a seccomp profile that allows pivot_root
# (as the Colab runtime does) and every check below gates the job. In the
# mode `pivot-refused` the container has Docker's default seccomp profile,
# which refuses pivot_root even with CAP_SYS_ADMIN: the checks are that a
# uid-0 run exits 125 with the line of the refusal, and a run with the range
# of root enters by the moved root (T-2318); both gate the job.
# Each check writes its stderr to OUTDIR. The script exits 1 where a check
# that must hold fails, and 2 where the profile does not hold (the host is
# then not Colab-like, and the other checks mean nothing).
# The pivot probe (pivot-probe.sh, next to this script) is recorded only.
# The runsc check (T-2281) is recorded only: it never fails the script.
set -u
podvm=${1:?usage: colab-like.sh PODVM_BINARY OUTDIR [pivot-refused]}
out=${2:?usage: colab-like.sh PODVM_BINARY OUTDIR [pivot-refused]}
mode=${3:-main}
case $mode in main | pivot-refused) ;; *) echo "colab-like.sh: unknown mode $mode" >&2; exit 2 ;; esac
image=mirror.gcr.io/library/alpine:3.20
mkdir -p "$out" /mnt/probe || exit 2
fail=0
say() { printf '%s\n' "$*"; }
bad() { say "FAIL: $*"; fail=1; }

if [ "$mode" = main ]; then
say "== pivot probe (recorded only: which layer refuses pivot_root)"
if [ -r "$(dirname "$0")/pivot-probe.sh" ]; then
  timeout 120 sh "$(dirname "$0")/pivot-probe.sh" || say "pivot-probe: stopped (rc $?)"
else
  say "pivot-probe: script not mounted next to $0"
fi
fi

say "== profile holds: fresh proc denied, bind of /proc allowed"
sed 's/^/profile: /' /proc/self/attr/current 2>/dev/null || true
if unshare -m mount -t proc proc /mnt/probe 2>"$out/probe-fresh.err"; then
  say "PROFILE DOES NOT HOLD: a fresh proc mounted"
  exit 2
fi
say "fresh proc refused: $(cat "$out/probe-fresh.err")"
# util-linux mount(8) tries again read-only after EACCES (or EROFS) and then
# prints "cannot mount ... read-only" with no errno text (colab run 48260404466).
grep -qiE 'permission denied|cannot mount proc read-only' "$out/probe-fresh.err" ||
  { say "PROFILE DOES NOT HOLD: the refusal is not EACCES"; exit 2; }
if ! unshare -m mount --bind /proc /mnt/probe 2>"$out/probe-bind.err"; then
  say "PROFILE DOES NOT HOLD: the bind of /proc failed: $(cat "$out/probe-bind.err")"
  exit 2
fi
for dev in /dev/kvm /dev/net/tun; do
  [ -e "$dev" ] && { say "PROFILE DOES NOT HOLD: $dev exists"; exit 2; }
done
say "profile: ok"

if [ "$mode" = pivot-refused ]; then
  say "== run, default seccomp: a uid-0 payload exits 125 at pivot_root"
  "$podvm" run --rm "$image" true 2>"$out/run-pivot-refused.err"
  rc=$?
  say "rc=$rc"
  [ "$rc" -eq 125 ] || bad "uid-0 run rc $rc, expected 125 under Docker's default seccomp"
  grep -q 'refused at pivot_root' "$out/run-pivot-refused.err" ||
    bad "stderr has no 'refused at pivot_root' line"
  grep -q 'does not run on the chroot rung' "$out/run-pivot-refused.err" ||
    bad "stderr has no 'does not run on the chroot rung' line"
  # T-2318 (PodUtils/podvm#809 ask 2), T-2286: with the subordinate range of
  # host root, pod-enter moves the root mount where pivot_root gives EPERM:
  # the payload runs as uid 0 of the range, and the banner names the moved
  # root. GATES the job. The payload has no /proc here (the profile refuses
  # a fresh proc), so the check reads `id -u` only (colab run 48516358371).
  say "== run with the range of root, default seccomp: the root moves"
  got=$(PODVM_USERNS_RANGE=1000000:65536 "$podvm" run --rm --verbose "$image" id -u \
    2>"$out/run-range-moved.err")
  rc=$?
  say "range rc=$rc stdout=$got"
  [ "$rc" -eq 0 ] || bad "range run rc $rc, expected 0 by the moved root"
  [ "$got" = 0 ] || bad "range run stdout '$got', expected 0 (uid 0 of the range)"
  grep -q 'moved root' "$out/run-range-moved.err" ||
    bad "stderr has no 'moved root' line"
  say "== stderr files"
  cat "$out/run-pivot-refused.err"
  cat "$out/run-range-moved.err"
  exit "$fail"
fi

say "== run, default: rc 0 and the T-2285 line on stderr"
out_run=$("$podvm" run --rm "$image" sh -c 'test -r /proc/self/status; echo $?' \
  2>"$out/run-default.err")
rc=$?
say "rc=$rc stdout=$out_run"
[ "$rc" -eq 0 ] || bad "default run rc $rc, expected 0"
grep -q 'no /proc' "$out/run-default.err" ||
  bad "stderr has no 'no /proc' line (T-2285)"

say "== run, PODVM_PROC=require: rc 125"
PODVM_PROC=require "$podvm" run --rm "$image" true 2>"$out/run-require.err"
rc=$?
say "rc=$rc"
[ "$rc" -eq 125 ] || bad "require run rc $rc, expected 125 (T-2285)"

say "== banner: proc field (T-2287)"
"$podvm" run --verbose --rm "$image" true 2>"$out/run-verbose.err"
rc=$?
say "rc=$rc"
grep -q 'proc:' "$out/run-verbose.err" || bad "banner has no 'proc:' field (T-2287)"

say "== doctor --json: valid JSON (exit code recorded)"
"$podvm" doctor --json >"$out/doctor.json" 2>"$out/doctor.err"
say "doctor rc=$?"
if command -v python3 >/dev/null 2>&1; then
  python3 -c 'import json,sys; json.load(open(sys.argv[1]))' "$out/doctor.json" ||
    bad "doctor --json is not valid JSON"
else
  # The runner image holds no python3: the container is plain ubuntu.
  head -c1 "$out/doctor.json" | grep -q '[{[]' || bad "doctor --json is not JSON"
fi

say "== runsc tier (T-2281): recorded only"
"$podvm" run --rm --podvm-tier=runsc "$image" true \
  >"$out/runsc.out" 2>"$out/runsc.err"
say "runsc rc=$? (not a gate)"

# T-2303 and T-2293 on the runsc tier: recorded only. Each clause prints one
# PASS or FAIL line and never sets $fail. stdout and stderr go to $out.
unpriv=mirror.gcr.io/nginxinc/nginx-unprivileged:alpine
# rs NAME GREP-PATTERN ARG...: run podvm with ARG, PASS when stdout matches.
rs() {
  rs_name=$1 rs_pat=$2
  shift 2
  timeout 300 "$podvm" run --rm --podvm-tier=runsc "$@" \
    >"$out/runsc-$rs_name.out" 2>"$out/runsc-$rs_name.err"
  rs_rc=$?
  if [ "$rs_rc" -eq 0 ] && grep -Eq "$rs_pat" "$out/runsc-$rs_name.out"; then
    say "runsc PASS: $rs_name"
  else
    say "runsc FAIL: $rs_name (rc $rs_rc, expected match $rs_pat)"
  fi
}
rs hostname '^h$' --hostname h "$image" hostname
rs add-host '10\.9\.8\.7[[:space:]]+foo' --add-host foo:10.9.8.7 "$image" cat /etc/hosts
rs ulimit '^512$' --ulimit nofile=512:512 "$image" sh -c 'ulimit -n'
rs no-new-privs 'NoNewPrivs:[[:space:]]+1' --security-opt no-new-privileges "$image" grep NoNewPrivs /proc/self/status
timeout 300 "$podvm" run --rm --podvm-tier=runsc --label a=b "$image" true \
  >"$out/runsc-label.out" 2>"$out/runsc-label.err"
rc=$?
if [ "$rc" -eq 125 ] && grep -q -- '--label' "$out/runsc-label.err"; then
  say "runsc PASS: label refused"
else
  say "runsc FAIL: label refused (rc $rc, expected 125 and a line naming --label)"
fi
# T-2293: capability sets of the command of runsc exec.
rs cap-user 'CapInh:[[:space:]]+0+$' --podvm-init=image "$unpriv" grep Cap /proc/self/status
if grep -Eq 'CapEff:[[:space:]]+0+$' "$out/runsc-cap-user.out"; then
  say "runsc PASS: cap-user CapEff 0"
else
  say "runsc FAIL: cap-user CapEff is not 0"
fi
rs cap-root 'CapBnd:' --podvm-init=image -u 0 "$unpriv" grep Cap /proc/self/status
eff=$(sed -n 's/^CapEff:[[:space:]]*//p' "$out/runsc-cap-root.out")
bnd=$(sed -n 's/^CapBnd:[[:space:]]*//p' "$out/runsc-cap-root.out")
if [ -n "$eff" ] && [ "$eff" = "$bnd" ]; then
  say "runsc PASS: cap-root CapEff equals CapBnd"
else
  say "runsc FAIL: cap-root CapEff '$eff' differs from CapBnd '$bnd'"
fi

say "== stderr files"
for f in "$out"/*.err; do say "--- $f"; cat "$f"; done
exit "$fail"
