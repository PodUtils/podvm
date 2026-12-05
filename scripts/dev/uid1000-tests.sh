#!/bin/sh
# Step 3 of the gate of a beta (docs/maintenance.md, "Releases"): build the
# test binaries of podvm and podvm-supervise, then run each as uid 1000 with
# HOME and TMPDIR in a new directory of mode 777 under /var/tmp.
#
#   sh scripts/dev/uid1000-tests.sh [LOGDIR]
#
# Run it as root from the top of the checkout. It takes the cargo lock of
# the host (AGENTS.md, section 7) for the build only. Each binary writes
# LOGDIR/NAME.log; the last line is "uid1000: N of M binaries pass".
# Exit 0 when each binary passes, 1 when one fails, 2 on a usage or setup
# error.
set -eu

die() { printf 'uid1000: %s\n' "$*" >&2; exit 2; }
[ "$(id -u)" = 0 ] || die "run as root: setpriv needs it"
[ -f Cargo.toml ] && [ -d crates/podvm ] || die "run from the top of the checkout"
command -v setpriv >/dev/null || die "no setpriv on PATH"
command -v python3 >/dev/null || die "no python3 on PATH"

logs=${1:-$(mktemp -d /var/tmp/podvm-uid1000-logs.XXXXXX)}
mkdir -p "$logs"
list=$logs/binaries.txt

flock /tmp/podvm-cargo.lock cargo test --release -p podvm -p podvm-supervise \
    --no-run --message-format=json >"$logs/build.json" 2>"$logs/build.err" ||
    die "the build failed: $logs/build.err"
python3 -I -c '
import json, sys
seen = set()
for line in open(sys.argv[1]):
    try:
        m = json.loads(line)
    except ValueError:
        continue
    if m.get("reason") == "compiler-artifact" and m.get("profile", {}).get("test") and m.get("executable"):
        e = m["executable"]
        if e not in seen:
            seen.add(e)
            print(e)
' "$logs/build.json" >"$list"
[ -s "$list" ] || die "the build gave no test binary"

home=$(mktemp -d /var/tmp/podvm-uid1000.XXXXXX)
chmod 777 "$home"
mkdir -p "$home/tmp" && chmod 777 "$home/tmp"
trap 'rm -rf "$home"' EXIT INT TERM

total=0 pass=0
while IFS= read -r bin; do
    total=$((total + 1))
    name=$(basename "$bin")
    # The binaries are in the target of root: uid 1000 must read them.
    if env -i PATH=/usr/local/bin:/usr/bin:/bin HOME="$home" TMPDIR="$home/tmp" \
        CARGO_MANIFEST_DIR="$PWD/crates/podvm" \
        setpriv --reuid 1000 --regid 1000 --clear-groups "$bin" \
        >"$logs/$name.log" 2>&1; then
        pass=$((pass + 1))
    else
        printf 'uid1000: FAIL %s (%s)\n' "$name" "$logs/$name.log"
    fi
done <"$list"
printf 'uid1000: %s of %s binaries pass (logs: %s)\n' "$pass" "$total" "$logs"
[ "$pass" = "$total" ]
