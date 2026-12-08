#!/bin/sh
# Question: what does one rung cost against the host, by a trial record
# that the validator of pod-trial holds?
#
# TODO/gate.md T-2162 (PodUtils/podvm#730). podvm takes the trial record,
# the runner and the validator of `pod-trial` (podcrates v0.90.0, T-2064)
# through the binary `podvm-trial` of crates/podvm-measure. This script
# writes one manifest: the same counted loop on the host (`native`), through
# the rung that the ladder selects (`ladder`), and through the forced
# `rundir` rung. The three cases are one oracle group: each must print the
# same checksum. The case `machine` is `unavailable`: this experiment starts
# no guest. `podvm-trial run` runs each case, writes the evidence, and
# checks it again from the files; the report names the SHA-256 of the
# summary that the check holds.
#
# The negative table (a forged summary exits 1, the control exits 0, a
# step that cannot run exits 2) is the unit test of podvm-trial:
# `cargo test -p podvm-measure --bin podvm-trial`.
#
# Usage: sh experiments/519-trial-rung.sh
#   PODVM_BIN    the podvm binary (default: the release build of the tree)
#   PODVM_TRIAL  the podvm-trial binary (default: the release build of the tree)
#   TRIAL_RUNS   the runs of each case (default 5)
#
# Exit: 0 the check holds and each measured cell is measured; 1 the check
# refused the evidence or a cell failed; 2 the experiment could not run (no
# binary, no image).
set -u

REPO="$(cd "$(dirname "$0")/.." && pwd)" || exit 2
cd "$REPO" || exit 2
REL="$REPO/target/x86_64-unknown-linux-musl/release"
BIN="${PODVM_BIN:-$REL/podvm}"
TRIAL="${PODVM_TRIAL:-$REL/podvm-trial}"
RUNS="${TRIAL_RUNS:-5}"
OUT="$REPO/experiments/results/trial-rung-519"
WORK="$REPO/experiments/.trial519-work"

# ⭐ The image is the guest-base pin of 154 and 360.
ALPINE='public.ecr.aws/docker/library/alpine@sha256:3e9b4b680bfc9fb5269227cffbd6d42be39fbf7c0b908123913864aa4447e764'
# The work of one trial: 20000 additions in the shell. The checksum is
# the sum, the same on each rung.
LOOP='i=0; s=0; while [ $i -lt 20000 ]; do s=$((s+i)); i=$((i+1)); done; echo metric ops $i; echo checksum $s'

case "$RUNS" in '' | *[!0-9]*) echo "519-trial-rung: TRIAL_RUNS is not a count: $RUNS" >&2; exit 2 ;; esac
[ -x "$BIN" ] || { echo "519-trial-rung: $BIN is not executable: COULD NOT RUN" >&2; exit 2; }
[ -x "$TRIAL" ] || { echo "519-trial-rung: $TRIAL is not built (cargo build --release -p podvm-measure --bin podvm-trial): COULD NOT RUN" >&2; exit 2; }

rm -rf "$WORK" "$OUT"
mkdir -p "$WORK/bin" "$OUT" || exit 2
# The manifest names `podvm`, not a path of this host: PATH finds it.
ln -s "$BIN" "$WORK/bin/podvm" || exit 2
PATH="$WORK/bin:$PATH"
export PATH

{
echo "== conditions"
echo "date      $(date -u +%Y-%m-%dT%H:%M:%SZ)"
echo "commit    $(git -C "$REPO" rev-parse --short HEAD 2>/dev/null || echo -)"
echo "host      $(uname -srm)"
echo "podvm     $(podvm version 2>/dev/null | head -1 || echo -)"
echo "image     $ALPINE"
echo "runs      $RUNS"
} >"$OUT/report.txt"

# The pull is not a part of a trial: a trial measures the run.
if ! timeout 600 podvm pull "$ALPINE" >"$WORK/pull.log" 2>&1; then
	echo "the pull of the image failed: COULD NOT RUN" >>"$OUT/report.txt"
	tail -5 "$WORK/pull.log" >>"$OUT/report.txt"
	cat "$OUT/report.txt"
	exit 2
fi

cat >"$OUT/manifest.json" <<EOF
{
  "schema": "pod-trial.manifest.v1",
  "name": "519: the cost of a rung against the host",
  "runs": $RUNS,
  "timeout_ms": 120000,
  "work": "ops",
  "failure_markers": ["podvm: error"],
  "cases": [
    {"id": "native", "argv": ["/bin/sh", "-c", "$LOOP"], "oracle": "sum"},
    {"id": "ladder", "argv": ["podvm", "run", "--rm", "$ALPINE", "/bin/sh", "-c", "$LOOP"], "oracle": "sum"},
    {"id": "rundir", "argv": ["env", "PODVM_MODE=rundir", "podvm", "run", "--rm", "$ALPINE", "/bin/sh", "-c", "$LOOP"], "oracle": "sum"},
    {"id": "machine", "status": "unavailable", "reason": "this experiment starts no guest"}
  ]
}
EOF

echo "== podvm-trial run" >>"$OUT/report.txt"
"$TRIAL" run "$OUT/manifest.json" "$OUT/evidence" >>"$OUT/report.txt" 2>&1
rc=$?
echo "rc $rc" >>"$OUT/report.txt"
case "$rc" in
	0) echo "verdict: the check holds; each measured cell is measured" >>"$OUT/report.txt" ;;
	1) echo "verdict: the check refused the evidence, or a cell failed" >>"$OUT/report.txt" ;;
	*) echo "verdict: COULD NOT RUN" >>"$OUT/report.txt"; rc=2 ;;
esac
rm -rf "$WORK"
cat "$OUT/report.txt"
exit "$rc"
