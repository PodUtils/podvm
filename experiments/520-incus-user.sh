#!/bin/sh
# Question: on a host with the system incusd of apt (a hosted GitHub
# runner, ubuntu-24.04, cgroup v2, AppArmor on, no KVM), does the command
# of `run -d --podvm-tier=incus --podvm-init=image` run as the `USER` of
# the image, else as `-u`, with the home of that user, and does `exec`
# into that instance run as the user of the run?
#
# TODO/enter.md T-2295 (the user of the command) and T-2302 (the `HOME`
# and the user of `exec`). The incus tier holds `--podvm-init=image` on
# `run -d` and `create` only (a foreground run refuses the flag, exit
# 125), and the init of the image must be systemd: podvm waits for
# `systemctl is-system-running`. So the image is a fixture, not
# nginxinc/nginx-unprivileged:alpine (busybox init): Debian 12 with
# systemd-sysv and its accounts as that image has them, built with docker
# and served by a registry on loopback:
#   nginx  uid 101, gid 101, home /var/cache/nginx, also in www (82)
#   root   also in adm (4), for the groups of `-u 0`
#   USER 101
#
# Pinned inputs:
#   podvm   PODVM_520_BIN (default the release build of the workspace)
#   incusd  the system daemon at PODVM_INCUS_SOCKET (default
#           /var/lib/incus/unix.socket), which the caller can open; the
#           job `incus` of .github/workflows/kvm.yml installs incus of apt
#   base    mirror.gcr.io/library/debian:12, registry:2 of mirror.gcr.io
#   docker  the daemon of the runner builds the fixture
#
# Clauses:
#   1. With no `-u`, the command runs as the `USER` of the image: `id`
#      gives uid=101(nginx) with the group www, and HOME is
#      /var/cache/nginx (T-2295, T-2302).
#   2. `-u nobody`: uid=65534 and HOME /nonexistent.
#   3. `-u ghost`: exit 125 with "unable to find user ghost", and the
#      instance goes.
#   4. In an instance of `run -d IMAGE sleep 600`: `exec NAME sh -c 'id -u;
#      echo $HOME'` gives 101 and /var/cache/nginx (the Prove of T-2302).
#      An observer that is not podvm (`incus exec`, /proc of the
#      instance) gives uid 101 for the `sleep` of the run.
#   5. `exec -u 0 NAME id -G` gives 0 4 (root with its groups of the
#      image); `exec -u 0 NAME sh -c 'echo $HOME'` gives /root (positive
#      control of -u).
#   6. `exec -u ghost NAME true`: exit 126 with "unable to find user
#      ghost".
#   7. No instance of the experiment stays.
#
# Exit: 0 each clause matched, 1 a clause disagreed, 2 the experiment
# could not run.

# The commands of the instance expand their own variables; `end` runs from
# the trap.
# shellcheck disable=SC2016,SC2317
set -u
ROOT=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
BIN="${PODVM_520_BIN:-$ROOT/target/x86_64-unknown-linux-musl/release/podvm}"
OUT="${PODVM_520_OUT:-$ROOT/experiments/results/incus-user.txt}"
PORT=${PODVM_520_PORT:-5520}
IMAGE=localhost:$PORT/podvm520:1
BASE=mirror.gcr.io/library/debian:12
REGISTRY=mirror.gcr.io/library/registry:2
export PODVM_INCUS_SOCKET="${PODVM_INCUS_SOCKET:-/var/lib/incus/unix.socket}"
export LC_ALL=C

mkdir -p "$(dirname -- "$OUT")"
: >"$OUT"
say() { printf '%s\n' "$*" | tee -a "$OUT"; }
skip() { say "SKIP: $*: COULD NOT RUN"; exit 2; }
fail=0
bad() { say "FAIL: $*"; fail=1; }

[ -x "$BIN" ] || skip "no podvm at $BIN"
if ! [ -S "$PODVM_INCUS_SOCKET" ] || ! [ -w "$PODVM_INCUS_SOCKET" ]; then
	skip "no incusd socket that this user can open at $PODVM_INCUS_SOCKET"
fi
for c in incus docker timeout; do
	command -v "$c" >/dev/null 2>&1 || skip "no $c"
done
WORK=$(mktemp -d "${TMPDIR:-/var/tmp}/podvm-520.XXXXXX") || skip "no scratch directory"
export PODVM_STORE="$WORK/store"
REG=podvm-520-registry-$$
NAMES="usr520a usr520b usr520c usr520d"
P() { t=$1; shift; timeout -k 10 "$t" "$BIN" "$@" </dev/null; }
RI() { INCUS_SOCKET="$PODVM_INCUS_SOCKET" timeout -k 5 120 incus "$@" </dev/null; }
listed() { RI list --format csv -c n 2>/dev/null | grep -Fx "$1"; }
end() {
	rc=$?
	trap - EXIT HUP INT TERM
	for n in $NAMES; do
		P 120 rm -f --podvm-tier=incus "$n" >/dev/null 2>&1
		if listed "$n" >/dev/null; then
			say "FAIL: 7: the instance $n stays"
			RI delete --force "$n" >/dev/null 2>&1
			rc=1
		fi
	done
	docker rm -f "$REG" >/dev/null 2>&1
	rm -rf -- "$WORK"
	exit "$rc"
}
trap end EXIT
trap 'exit 1' HUP INT TERM

say "== conditions"
say "question  does the command of --podvm-init=image on the incus tier, and exec into it, run as the user of the run with its HOME?"
say "date      $(date -u +%Y-%m-%dT%H:%M:%SZ)"
say "arch      $(uname -m)"
say "docker    $(docker version --format '{{.Server.Version}}' 2>/dev/null || echo -)"
say "kernel    $(uname -sr)"
say "cgroup    $(stat -fc %T /sys/fs/cgroup)"
say "revision  $(git -C "$ROOT" rev-parse HEAD 2>/dev/null || echo -)"
say "incus     $(RI version 2>/dev/null | tr '\n' ' ')"
say "podvm     $(P 60 version 2>/dev/null | head -1)"
say "image     $IMAGE from $BASE"

# The fixture: systemd as /sbin/init and the accounts of the nginx image.
mkdir -p "$WORK/ctx"
cat >"$WORK/ctx/Dockerfile" <<EOF
FROM $BASE
RUN apt-get -qq update \\
 && DEBIAN_FRONTEND=noninteractive apt-get install -y -qq --no-install-recommends systemd-sysv >/dev/null \\
 && rm -rf /var/lib/apt/lists/* \\
 && groupadd -g 101 nginx && groupadd -g 82 www \\
 && useradd -u 101 -g 101 -G www -d /var/cache/nginx -M -s /sbin/nologin nginx \\
 && usermod -aG adm root
USER 101
EOF
timeout -k 10 900 docker build -q -t "$IMAGE" "$WORK/ctx" >>"$OUT" 2>&1 || skip "docker build of the fixture"
docker run -d --rm --name "$REG" -p "127.0.0.1:$PORT:5000" "$REGISTRY" >>"$OUT" 2>&1 || skip "no registry"
i=0
until timeout -k 5 60 docker push -q "$IMAGE" >>"$OUT" 2>&1; do
	i=$((i + 1))
	[ $i -lt 5 ] || skip "docker push of the fixture"
	sleep 2
done
RUN="run -d --podvm-tier=incus --podvm-init=image --podvm-net none --insecure-registry localhost:$PORT"

# The output of a command of `run -d` that ends by itself: its exit code
# by `wait` (bounded), then its log.
ran() {
	name=$1
	shift
	# shellcheck disable=SC2086 # $RUN holds words
	P 600 $RUN --name "$name" "$@" "$IMAGE" sh -c 'id; echo "home $HOME"' \
		>"$WORK/$name.out" 2>"$WORK/$name.err"
	rc=$?
	say "run       $name $*: rc $rc $(tr '\n' ' ' <"$WORK/$name.err" | tail -c 1500)"
	[ "$rc" = 0 ] || return 0
	say "wait      $name: $(P 300 wait --podvm-tier=incus "$name" 2>&1 | tr '\n' ' ')"
	say "logs      $name: $(P 120 logs --podvm-tier=incus "$name" 2>&1 | tr '\n' ' ')"
	P 120 rm -f --podvm-tier=incus "$name" >/dev/null 2>&1
}

say ""
say "== 1. the USER of the image"
ran usr520a
grep -q '^logs      usr520a: uid=101(nginx) gid=101(nginx) groups=101(nginx),82(www) home /var/cache/nginx $' "$OUT" ||
	bad "1: the command did not run as uid 101 with www and the home of nginx"

say ""
say "== 2. -u nobody"
ran usr520b -u nobody
grep -q '^logs      usr520b: uid=65534(nobody) .* home /nonexistent $' "$OUT" ||
	bad "2: -u nobody did not give uid 65534 and the home of nobody"

say ""
say "== 3. -u ghost"
ran usr520c -u ghost
grep -q '^run       usr520c -u ghost: rc 125 .*unable to find user ghost' "$OUT" ||
	bad "3: -u ghost did not end with 125 and docker's words"
if listed usr520c >/dev/null; then bad "3: the instance of -u ghost stays"; fi

say ""
say "== 4 to 6. exec into a run of the USER of the image"
# shellcheck disable=SC2086 # $RUN holds words
P 600 $RUN --name usr520d "$IMAGE" sleep 600 >"$WORK/d.out" 2>"$WORK/d.err"
rc=$?
say "run       usr520d sleep 600: rc $rc $(tr '\n' ' ' <"$WORK/d.err" | tail -c 1500)"
X() { P 120 exec --podvm-tier=incus "$@" 2>&1; }
x4=$(X usr520d sh -c 'id -u; echo $HOME' | tr '\n' ' ')
say "exec      id -u, HOME: $x4"
seen=$(RI exec usr520d -- sh -c 'for d in /proc/[0-9]*; do [ "$(cat $d/comm 2>/dev/null)" = sleep ] && stat -c %u $d; done' 2>&1 | tr '\n' ' ')
say "observer  uid of sleep (incus exec, /proc): $seen"
x5=$(X -u 0 usr520d id -G | tr '\n' ' ')
say "exec -u 0 id -G: $x5"
x5h=$(X -u 0 usr520d sh -c 'echo $HOME' | tr '\n' ' ')
say "exec -u 0 HOME: $x5h"
out6=$(X -u ghost usr520d true)
rc6=$?
say "exec -u ghost: rc $rc6 $(printf '%s' "$out6" | tr '\n' ' ')"
P 120 rm -f --podvm-tier=incus usr520d >/dev/null 2>&1

[ "$x4" = "101 /var/cache/nginx " ] || bad "4: exec did not run as the user of the run with its home: $x4"
[ "$seen" = "101 " ] || bad "4: the observer did not see the sleep of the run as uid 101: $seen"
[ "$x5" = "0 4 " ] || bad "5: exec -u 0 did not get the groups of root in the image: $x5"
[ "$x5h" = "/root " ] || bad "5: exec -u 0 did not get the home of root: $x5h"
case "$rc6 $out6" in
"126 "*"unable to find user ghost"*) ;;
*) bad "6: exec -u ghost did not end with 126 and docker's words" ;;
esac

for n in $NAMES; do
	if listed "$n" >/dev/null; then bad "7: the instance $n stays"; fi
done
if [ "$fail" = 0 ]; then
	say "PASS: THE COMMAND AND EXEC RUN AS THE USER OF THE RUN"
else
	say "A CLAUSE DISAGREED"
fi
exit "$fail"
