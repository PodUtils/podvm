#!/bin/sh
# Question: does a detached machine of a full Windows golden image have the
# lifecycle of a container (`ps`, `stop`, `start`, `logs`, `rm`), a port
# of `-p` that answers RDP, a password only on request, and an isolated
# NIC with `--podvm-net none`, and does no emulator stay?
#
# TODO/machine.md T-1870 (the clause of a Windows machine under KVM) and
# T-1869 (the RDP confirm, `podvm port`, `creds`, `--podvm-net none`, the
# policy of 10.0.2.2 of call C36). The golden image must be in the store:
# `kvm.yml` runs this after experiment 452 with PODVM_452_KEEP=1. One
# guest runs at a time, each command with a bound of `timeout`.
#
# Pinned inputs:
#   podvm   PODVM_508_BIN (default the release build of the workspace)
#   name    PODVM_508_NAME (default 2025): windows:NAME is installed
#   store   HOME (the store of experiment 452)
#
# Clauses:
#   1. `run -d --name pv508 -p 127.0.0.1:33890:3389 windows:NAME` exits 0,
#      and no output of podvm holds the password;
#   2. `ps` lists pv508 as Up, and `port pv508 3389` prints
#      `3389/tcp -> 127.0.0.1:33890`;
#   3. `windows rdp pv508` exits 0 and prints 127.0.0.1:33890, and a probe
#      of this script gets the X.224 Connection Confirm (code 0xd0) there;
#      the time from `run -d` to the confirm is measured;
#   4. `windows creds pv508` prints `user: podvm` and the password of the
#      file of the golden image;
#   5. the guest reaches the internet (`curl.exe` of https://example.com)
#      and the loopback of the host at 10.0.2.2 (C36); `ping` of 1.1.1.1 is
#      measured, not judged;
#   6. `logs pv508` exits 0;
#   7. `stop pv508` exits 0, `ps -a` lists it as Exited, and no emulator
#      runs; `start pv508` makes it Up again and `exec pv508 ver` exits 0;
#   8. `rm pv508` of the running machine exits 125; `rm -f pv508` exits 0,
#      and `ps -a` lists it no more;
#   9. `run -d --podvm-net none -p 127.0.0.1:33891:3389`: RDP answers on
#      the forward, and `curl.exe` of the internet and of 10.0.2.2 fail;
#      TODO/machine.md T-1872: the same `run -d` has `-v DIR:/pv508/in`,
#      its stderr says that it is a copy, the files of DIR (with a
#      subdirectory) are in C:\pv508\in with their bytes, and a file that
#      the guest writes there does not appear in DIR;
#  10. `run -d --user 1000 windows:NAME` and `run -e A=1 windows:NAME ver`
#      exit 125, name the flag, and start no emulator;
#  11. no emulator stays.

set -u
ROOT=$(cd "$(dirname "$0")/.." && pwd)
BIN="${PODVM_508_BIN:-$ROOT/target/x86_64-unknown-linux-musl/release/podvm}"
NAME="${PODVM_508_NAME:-2025}"
OUT="$ROOT/experiments/results/windows-machine-kvm.txt"
ERR="$ROOT/experiments/results/windows-machine-kvm.err"
STORE="${PODVM_STORE:-${XDG_DATA_HOME:-$HOME/.local/share}/podvm}/windows/catalog"
PASSFILE="$STORE/windows-$NAME.golden.password"
fail=0
: >"$OUT"
: >"$ERR"
say() { printf '%s\n' "$*" | tee -a "$OUT"; }
bad() { say "FAIL: $*"; fail=1; }
emu() { pgrep -f qemu-system >/dev/null; }
pv() {
	t=$1
	shift
	timeout "$t" "$BIN" "$@" 2>>"$ERR"
}
# The probe of this script: an X.224 Connection Request, and the code byte
# of the reply (d0 for a confirm).
x224() {
	python3 -I -c '
import socket, sys
s = socket.create_connection(("127.0.0.1", int(sys.argv[1])), 10)
s.settimeout(10)
s.sendall(bytes.fromhex("030000130ee000000000000100080003000000"))
b = s.recv(64)
print(b[5:6].hex() if len(b) > 5 else "short")
' "$1" 2>/dev/null
}

say "date      $(date -u +%Y-%m-%dT%H:%M:%SZ)"
say "podvm     $("$BIN" version 2>/dev/null)"
[ -f "$STORE/windows-$NAME.golden.qcow2" ] || { say "FAIL: no golden image of windows:$NAME in $STORE"; say "FAIL"; exit 1; }
emu && { say "FAIL: an emulator runs before the experiment"; say "FAIL"; exit 1; }

# A service of the host on its loopback, for 10.0.2.2.
HOSTPORT=38508
mkdir -p "${TMPDIR:-/tmp}/pv508-www" && echo pv508-host >"${TMPDIR:-/tmp}/pv508-www/index.html"
python3 -I -m http.server "$HOSTPORT" --bind 127.0.0.1 --directory "${TMPDIR:-/tmp}/pv508-www" >/dev/null 2>&1 &
WWW=$!
trap 'kill "$WWW" 2>/dev/null; "$BIN" rm -f pv508 pv508n >/dev/null 2>&1' EXIT

m=pv508
t0=$(date +%s)
id=$(timeout 15m "$BIN" run -d --name "$m" -p 127.0.0.1:33890:3389 "windows:$NAME" 2>"$ROOT/experiments/results/windows-machine-kvm.run.err")
rc=$?
cat "$ROOT/experiments/results/windows-machine-kvm.run.err" >>"$ERR"
say "1  run -d rc $rc: $id"
leak=no
if [ -s "$PASSFILE" ]; then
	pw=$(cat "$PASSFILE")
	{ printf '%s\n' "$id"; cat "$ROOT/experiments/results/windows-machine-kvm.run.err"; } | grep -qF -- "$pw" && leak=yes
fi
say "   the password in the output of run -d: $leak"
[ "$rc" -eq 0 ] && [ "$leak" = no ] || bad "clause 1"

ps=$("$BIN" ps 2>>"$ERR" | grep " $m\$\| $m ")
port=$("$BIN" port "$m" 3389 2>>"$ERR")
say "2  ps: $ps"
say "   port: $port"
printf '%s' "$ps" | grep -q Up && [ "$port" = "3389/tcp -> 127.0.0.1:33890" ] || bad "clause 2"

addr=$(pv 12m windows rdp "$m" --podvm-timeout 600)
rrc=$?
t_rdp=$(($(date +%s) - t0))
code=$(x224 33890)
say "3  windows rdp rc $rrc: $addr; the probe of the script: code $code; run -d to the confirm: $t_rdp s"
[ "$rrc" -eq 0 ] && [ "$addr" = "127.0.0.1:33890" ] && [ "$code" = d0 ] || bad "clause 3"

creds=$(pv 1m windows creds "$m")
crc=$?
cu=$(printf '%s\n' "$creds" | sed -n 's/^user: //p')
cp=$(printf '%s\n' "$creds" | sed -n 's/^password: //p')
say "4  windows creds rc $crc: user $cu, the password is the file's: $([ -n "$cp" ] && [ "$cp" = "$(cat "$PASSFILE" 2>/dev/null)" ] && echo yes || echo no)"
[ "$crc" -eq 0 ] && [ "$cu" = podvm ] && [ -n "$cp" ] && [ "$cp" = "$(cat "$PASSFILE" 2>/dev/null)" ] || bad "clause 4"

pv 5m exec "$m" curl.exe -sS -m 30 -o NUL https://example.com >>"$ERR"
net=$?
host=$(pv 5m exec "$m" curl.exe -sS -m 30 "http://10.0.2.2:$HOSTPORT/" | tr -d '\r')
hrc=$?
pv 2m exec "$m" ping -n 1 -w 3000 1.1.1.1 >>"$ERR"
prc=$?
say "5  curl.exe of the internet rc $net; of 10.0.2.2 rc $hrc ($host); (measured) ping 1.1.1.1 rc $prc"
[ "$net" -eq 0 ] && [ "$hrc" -eq 0 ] && [ "$host" = pv508-host ] || bad "clause 5"

pv 1m logs "$m" >/dev/null
lrc=$?
say "6  logs rc $lrc"
[ "$lrc" -eq 0 ] || bad "clause 6"

t1=$(date +%s)
pv 5m stop "$m" >/dev/null
src=$?
ps=$("$BIN" ps -a 2>>"$ERR" | grep " $m\$\| $m ")
emu && left=yes || left=no
say "7  stop rc $src in $(($(date +%s) - t1)) s; ps -a: $ps; an emulator runs: $left"
printf '%s' "$ps" | grep -q Exited && [ "$src" -eq 0 ] && [ "$left" = no ] || bad "clause 7 (stop)"
pv 5m start "$m" >/dev/null
strc=$?
ps=$("$BIN" ps 2>>"$ERR" | grep " $m\$\| $m ")
v=$(pv 10m exec "$m" ver | tr -d '\r' | grep -i version | head -1)
say "   start rc $strc; ps: $ps; exec ver after start: $v"
[ "$strc" -eq 0 ] && printf '%s' "$ps" | grep -q Up && [ -n "$v" ] || bad "clause 7 (start)"

"$BIN" rm "$m" >/dev/null 2>>"$ERR"
r1=$?
pv 5m rm -f "$m" >/dev/null
r2=$?
n=$("$BIN" ps -a 2>/dev/null | grep -c " $m\$\| $m ")
say "8  rm of the running machine rc $r1; rm -f rc $r2; rows of ps -a: $n"
[ "$r1" -eq 125 ] && [ "$r2" -eq 0 ] && [ "$n" -eq 0 ] || bad "clause 8"
emu && { bad "clause 8: an emulator stayed after rm -f"; pkill -9 qemu-system; }

m=pv508n
VOL="${TMPDIR:-/tmp}/pv508-vol"
rm -rf "$VOL" && mkdir -p "$VOL/sub" && echo pv508-a >"$VOL/a.txt" && echo pv508-b >"$VOL/sub/b.txt"
timeout 20m "$BIN" run -d --name "$m" --podvm-net none -v "$VOL:/pv508/in" -p 127.0.0.1:33891:3389 "windows:$NAME" >/dev/null 2>"$ROOT/experiments/results/windows-machine-kvm.vol.err"
nrc=$?
cat "$ROOT/experiments/results/windows-machine-kvm.vol.err" >>"$ERR"
pv 12m windows rdp "$m" --podvm-timeout 600 >/dev/null
nrdp=$?
pv 5m exec "$m" curl.exe -sS -m 20 -o NUL https://example.com >>"$ERR" 2>&1
nnet=$?
pv 5m exec "$m" curl.exe -sS -m 20 -o NUL "http://10.0.2.2:$HOSTPORT/" >>"$ERR" 2>&1
nhost=$?
say "9  --podvm-net none: run -d rc $nrc, rdp rc $nrdp, curl.exe of the internet rc $nnet, of 10.0.2.2 rc $nhost"
[ "$nrc" -eq 0 ] && [ "$nrdp" -eq 0 ] && [ "$nnet" -ne 0 ] && [ "$nhost" -ne 0 ] || bad "clause 9"
said=$(grep -c "it is a copy" "$ROOT/experiments/results/windows-machine-kvm.vol.err")
a=$(pv 2m exec "$m" type 'C:\pv508\in\a.txt' | tr -d '\r')
b=$(pv 2m exec "$m" type 'C:\pv508\in\sub\b.txt' | tr -d '\r')
pv 2m exec "$m" echo guest '>' 'C:\pv508\in\new.txt' >/dev/null
pv 2m exec "$m" type 'C:\pv508\in\new.txt' >/dev/null
wrc=$?
[ -e "$VOL/new.txt" ] && back=yes || back=no
say "   -v: the run says it is a copy: $said; a.txt: $a; sub/b.txt: $b; the guest wrote new.txt: rc $wrc; it is on the host: $back"
[ "$said" -ge 1 ] && [ "$a" = pv508-a ] && [ "$b" = pv508-b ] && [ "$wrc" -eq 0 ] && [ "$back" = no ] || bad "clause 9 (-v)"
pv 5m rm -f "$m" >/dev/null

e1=$("$BIN" run -d --user 1000 "windows:$NAME" 2>&1)
c1=$?
e2=$("$BIN" run -e A=1 "windows:$NAME" ver 2>&1)
c2=$?
emu && left=yes || left=no
say "10 run -d --user rc $c1; run -e rc $c2; an emulator runs: $left"
say "   $(printf '%s' "$e1" | head -1)"
[ "$c1" -eq 125 ] && [ "$c2" -eq 125 ] && [ "$left" = no ] &&
	printf '%s' "$e1" | grep -q -- "--user" && printf '%s' "$e2" | grep -q -- "-e" || bad "clause 10"

if emu; then
	bad "clause 11: an emulator stayed"
	pkill -9 qemu-system
fi
[ "$fail" -eq 0 ] && say "PASS" || say "FAIL"
exit "$fail"
