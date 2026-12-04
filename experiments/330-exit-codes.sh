#!/usr/bin/env bash
# Question: does podvm return DOCKER's exit code, case by case, on this host?
#
# TODO/cli.md T-0802. An automated caller reads the exit code before it reads
# anything else, so a runtime that returns its own codes breaks every script
# that branches on docker's.
#
# ⭐ WHY THIS IS A MEASUREMENT AND NOT A UNIT TEST. docker's contract is not
# written down anywhere podvm can read: it is what the binary does. Every row
# below runs the SAME case through both binaries on the SAME host and compares
# the two numbers, so the assertion is against docker rather than against a
# number somebody remembered.
#
# ⛔ THE DISCRIMINATOR IS NOT OBVIOUS AND IT IS THE FINDING. docker exits 125
# for anything its FLAG PARSER refuses and 1 for anything the verb refuses
# afterwards: `run --badflag`, `--pull=bogus` and `--memory=notasize` are 125,
# while `images --format '{{.Nope}}'`, `rmi no-such-image` and `run` with no
# image are 1. Both are "the caller wrote something wrong" and they are
# different numbers.
#
# ⛔ AN EXIT CODE IS READ FROM THE PROCESS THAT PRODUCED IT, UNPIPED.
# AGENTS.md absolute 8. Every case below redirects to /dev/null and reads
# `$?` from the command itself.
#
# ⚠ podvm's own side of the table is DATA, not a number written here:
# `podvm system info --format '{{json .ExitCodes}}'` is `podvm_probe::exit`,
# and the clause that asserts it agrees with what the binary does is what stops
# the table from being a description of the code rather than the code's source.
#
# ⚠ ghcr.io and public.ecr.aws only. Docker Hub's rate limit is attributed to a
# shared address here and a run that trips it reads as a broken registry.
#
#   ./330-exit-codes.sh
#
# Exit: 0 every case agreed, 1 one of them did not, 2 could not run.
set -u
# pipefail where the shell has it (bash/ksh/zsh, including the shebang
# above); plain sh keeps set -u only, so `sh 330-exit-codes.sh` reaches the
# engine check instead of dying on this line. The option is gated on the
# shell name because probing it with `set -o` kills dash outright.
if [ -n "${BASH_VERSION:-}${KSH_VERSION:-}${ZSH_VERSION:-}" ]; then
  set -o pipefail
fi

HERE="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
REPO="$(CDPATH= cd -- "$HERE/.." && pwd)"
BIN="${PODVM_BIN:-$REPO/target/x86_64-unknown-linux-musl/release/podvm}"
OUT="$REPO/experiments/results/exit-codes.txt"
# ⭐ Native execution on a Linux lane; staged inside the driver elsewhere,
# because an ELF built here does not execute there. The lane's scratch
# lives under the checkout on a non-native lane: mount sources must be
# Windows paths there (245's rule), and /tmp/... names nothing.
case "$(uname -s)" in
Linux) NATIVE=1; WORK="$(mktemp -d)"; PSTORE="$WORK/store" ;;
*)     NATIVE=0; WORK="$REPO/experiments/.sweep330-work"; rm -rf "$WORK"; mkdir -p "$WORK/w" || exit 2; PSTORE="/v/store" ;;
esac
trap 'eng_cleanup; rm -rf "$WORK"' EXIT INT TERM

# ⚠ The same tag for both binaries, fully qualified, so a difference between
# them is a difference between the binaries and not between two images.
IMAGE="${PODVM_EXIT_IMAGE:-public.ecr.aws/docker/library/alpine:3.20}"

# The engine is `experiments/lib/engine.sh`: a docker daemon where one
# answers, else host podman. What each case asserts is unchanged.
# shellcheck source=lib/engine.sh
. "$HERE/lib/engine.sh"
export ENGINE_REPO ENGINE_WORK
ENGINE_REPO="$REPO"
ENGINE_WORK="$WORK"
if engine_pick; then HAVE_ENGINE=1; else HAVE_ENGINE=0; fi
[ "$HAVE_ENGINE" -eq 1 ] || { echo "SKIP: no engine (a docker daemon or host podman)" >&2; exit 2; }

# The driver: the M5 debian row, pinned. It hosts the staged podvm binary
# for every `$BIN` call on a non-native lane.
DRIVER='public.ecr.aws/debian/debian:bookworm-slim@sha256:833d7afe7d42e2fc552740ebdb947218770eb6f0a533927ed2a04b4d453e4f0a'
STAGE="$WORK/stage"
if [ "$NATIVE" -eq 0 ]; then
	[ -r "$BIN" ] || {
		echo "SKIP: $BIN is not readable (set PODVM_BIN to a guest build artifact)" >&2
		exit 2
	}
	eng_pull "$DRIVER" || exit 2
	mkdir -p "$STAGE" || exit 2
	cp "$BIN" "$STAGE/podvm"
	eng_mount "$STAGE/podvm" /pb \
		&& eng_mount "$WORK/w" /w rw \
		&& eng_volmount "x330-$$" /v rw \
		|| { echo "SKIP: the driver inputs could not be staged" >&2; exit 2; }
fi

# pb TIMEOUT ARGS... - podvm with the sweep's store: directly where it
# executes, staged in the driver elsewhere. Timeouts stay per call site,
# as before.
pb() {
	_t="$1"; shift
	if [ "$NATIVE" -eq 1 ]; then
		timeout "$_t" "$BIN" "$@"
	else
		eng_pbrun "$_t" "$DRIVER" "$PSTORE" -- "$@"
	fi
}

if [ "$NATIVE" -eq 1 ]; then
	[ -x "$BIN" ] || {
		echo "SKIP: $BIN is not an executable. podvm-dev build" >&2
		exit 2
	}
fi
command -v jq >/dev/null 2>&1 || {
	echo "SKIP: jq is not on PATH. ./scripts/common/bootstrap-env.sh tools" >&2
	exit 2
}

export PODVM_STORE="$WORK/store"
fail=0
skipped=0
say() { printf '%s\n' "$*" >>"$WORK/report"; }

# ⭐ The docker half runs only where the picked engine IS a daemon. There
# is no docker CLI on a podman lane, so every `docker` column reads `-`
# there and the comparison half is recorded as skipped rather than as a
# pass. Ruling 2026-09-21: have_docker follows ENGINE_NAME, because the
# daemon probe and the engine pick ask the same question.
have_docker=0
[ "$ENGINE_NAME" = docker ] && have_docker=1

{
	echo "== conditions"
	printf 'date              %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)"
	printf 'host kernel       %s\n' "$(uname -r)"
	printf 'podvm            %s\n' "$(pb 60 version)"
	printf 'engine            %s\n' "$(engine_describe)"
	if [ "$have_docker" -eq 1 ]; then
		printf 'docker            %s\n' "$(docker version --format '{{.Server.Version}}' 2>/dev/null)"
	else
		printf 'docker            ABSENT. The comparison half cannot run\n'
	fi
	printf 'image             %s\n' "$IMAGE"
	echo
} >"$WORK/report"

# --------------------------------------------------------------------- 0
say "== 0. podvm's table, as data"
pb 60 system info --format '{{json .ExitCodes}}' >"$WORK/codes.json" 2>"$WORK/e0"
rc=$?
if [ "$rc" -ne 0 ]; then
	say "  FAIL: podvm system info --format '{{json .ExitCodes}}' exited $rc"
	sed 's/^/    /' "$WORK/e0" >>"$WORK/report"
	fail=1
	cat "$WORK/report"
	exit 1
fi
# ⛔ The `tr` strips this lane's carriage returns: its jq ends every
# raw-output line with CRLF, and those bytes would otherwise land in the
# committed evidence. Measured 2026-09-21 in 320's clause 3, where the
# same bytes reached podvm as part of a verb and read as "no such
# command". Single-value `jq` reads need none of it: the shell's command
# substitution strips the one trailing line ending.
jq -r '.[] | "  \(.case)  \(.code)"' "$WORK/codes.json" | tr -d '\r' >>"$WORK/report"
code_for() { jq -r --arg c "$1" '.[] | select(.case == $c) | .code' "$WORK/codes.json"; }

FLAG_ERROR="$(code_for flag-error)"
CLI_ERROR="$(code_for cli-error)"
NOT_FOUND="$(code_for not-found)"
CANNOT_INVOKE="$(code_for cannot-invoke)"
RUNTIME_ERROR="$(code_for runtime-error)"
say "  read from the table: flag=$FLAG_ERROR cli=$CLI_ERROR notfound=$NOT_FOUND \
invoke=$CANNOT_INVOKE runtime=$RUNTIME_ERROR"

# Make sure the image is in both stores before the timing-sensitive cases, so a
# pull is not what is being measured.
pb 600 pull "$IMAGE" >/dev/null 2>&1
[ "$have_docker" -eq 1 ] && timeout 600 docker pull -q "$IMAGE" >/dev/null 2>&1

# ⛔ ONE PLACE runs a case, so the two binaries are driven identically and the
# report cannot show a comparison that was not made.
#   run_case <name> <expected-from-the-table> <podvm args...> -- <docker args...>
run_case() {
	local name="$1" want="$2"
	shift 2
	local pb=() dk=() seen=0
	for a in "$@"; do
		if [ "$a" = "--" ]; then
			seen=1
			continue
		fi
		if [ "$seen" -eq 0 ]; then pb+=("$a"); else dk+=("$a"); fi
	done
	local prc drc
	pb 300 "${pb[@]}" >/dev/null 2>&1
	prc=$?
	if [ "$have_docker" -eq 1 ]; then
		timeout 300 docker "${dk[@]}" >/dev/null 2>&1
		drc=$?
	else
		drc="-"
	fi
	local verdict="ok"
	[ "$prc" = "$want" ] || { verdict="PODVM DISAGREES WITH ITS OWN TABLE"; fail=1; }
	if [ "$drc" != "-" ] && [ "$prc" != "$drc" ]; then
		verdict="PODVM AND DOCKER DISAGREE"
		fail=1
	fi
	printf '  %-26s want %-4s podvm %-4s docker %-4s %s\n' \
		"$name" "$want" "$prc" "$drc" "$verdict" >>"$WORK/report"
}

say ""
say "== 1. the flag parser refused it: docker's 125"
run_case "run --badflag" "$FLAG_ERROR" \
	run --badflag "$IMAGE" true -- run --badflag "$IMAGE" true
run_case "run --pull=bogus" "$FLAG_ERROR" \
	run --pull=bogus "$IMAGE" true -- run --pull=bogus "$IMAGE" true
run_case "images --badflag" "$FLAG_ERROR" images --badflag -- images --badflag
run_case "pull --badflag" "$FLAG_ERROR" pull --badflag "$IMAGE" -- pull --badflag "$IMAGE"
# ⚠ A flag podvm lists as None has no docker equivalent -- docker HAS --memory  -- 
# so the two numbers agreeing is the point: a caller's script branches the same
# way either way.
run_case "run --memory=1g" "$FLAG_ERROR" \
	run --memory=1g "$IMAGE" true -- run --memory=notasize "$IMAGE" true

say ""
say "== 2. the verb refused it after the flags parsed: docker's 1"
run_case "run, no image" "$CLI_ERROR" run -- run
run_case "images --format bad" "$CLI_ERROR" \
	images --format '{{.Nope}}' -- images --format '{{.Nope}}'
run_case "rmi no-such-image" "$CLI_ERROR" \
	rmi no-such-image-xyz -- rmi no-such-image-xyz
run_case "a verb neither has" "$CLI_ERROR" nosuchverb -- nosuchverb
# TODO/cli.md T-2180 (QA-B42-13): docker's `pull` and `create` give an
# invalid reference 1; its `run` gives 125 (`toStatusError`), below.
run_case "pull, invalid reference" "$CLI_ERROR" pull UPPER -- pull UPPER
run_case "create, invalid reference" "$CLI_ERROR" create UPPER -- create UPPER
run_case "run, invalid reference" "$RUNTIME_ERROR" \
	run --rm UPPER true -- run --rm UPPER true
# TODO/cli.md T-2202: a name in use: docker's `create` returns the error
# of the daemon (1); its `run` gives 125 (`toStatusError`).
pb 300 create --name x330dup "$IMAGE" true >/dev/null 2>&1
[ "$have_docker" -eq 1 ] && timeout 300 docker create --name x330dup "$IMAGE" true >/dev/null 2>&1
run_case "create, name in use" "$CLI_ERROR" \
	create --name x330dup "$IMAGE" true -- create --name x330dup "$IMAGE" true
run_case "run, name in use" "$RUNTIME_ERROR" \
	run --name x330dup "$IMAGE" true -- run --name x330dup "$IMAGE" true
run_case "run -d, name in use" "$RUNTIME_ERROR" \
	run -d --name x330dup "$IMAGE" true -- run -d --name x330dup "$IMAGE" true
pb 60 rm -f x330dup >/dev/null 2>&1
[ "$have_docker" -eq 1 ] && timeout 60 docker rm -f x330dup >/dev/null 2>&1

say ""
say "== 3. the payload's own answer"
run_case "payload exit 42" 42 \
	run --rm "$IMAGE" sh -c 'exit 42' -- run --rm "$IMAGE" sh -c 'exit 42'
run_case "command not found" "$NOT_FOUND" \
	run --rm "$IMAGE" /nonexistent -- run --rm "$IMAGE" /nonexistent
run_case "command not invocable" "$CANNOT_INVOKE" \
	run --rm "$IMAGE" /etc/passwd -- run --rm "$IMAGE" /etc/passwd
run_case "payload exit 0" 0 run --rm "$IMAGE" true -- run --rm "$IMAGE" true

say ""
say "== 4. the bare name, with NO arguments at all"
# ⭐ Measured: `docker` with no arguments prints its help and exits 0. A script
# that runs the bare name to see whether the tool is there reads that status.
#
# ⛔ NOT through `run_case`: passing it an empty string as the argument list runs
# `docker ""`, which is an EMPTY VERB and exits 1. On 2026-09-09 that harness
# mistake was reported as "podvm and docker disagree" when the two agree, which
# is a defect in this script and not a reading about either binary.
pb 60 >/dev/null 2>&1
prc=$?
if [ "$have_docker" -eq 1 ]; then
	timeout 60 docker >/dev/null 2>&1
	drc=$?
else
	drc="-"
fi
printf '  %-26s want %-4s podvm %-4s docker %-4s %s\n' \
	"no arguments at all" 0 "$prc" "$drc" \
	"$( { [ "$prc" = 0 ] && { [ "$drc" = "-" ] || [ "$drc" = "$prc" ]; }; } && echo ok || echo DISAGREE)" \
	>>"$WORK/report"
[ "$prc" = 0 ] || fail=1
[ "$drc" = "-" ] || [ "$drc" = "$prc" ] || fail=1

say ""
say "== 5. ⛔ a fixup NEVER changes the payload's exit code"
# T-0409 and T-0802. The completion layer edits files inside the image on every
# run; a payload that fails must still report its own failure, and one that
# succeeds must not be improved into a failure by a fixup that warned.
before=$(pb 300 run --rm "$IMAGE" sh -c 'exit 7' >/dev/null 2>&1; echo $?)
after=$(pb 300 run --rm --no-source-fixup "$IMAGE" sh -c 'exit 7' >/dev/null 2>&1; echo $?)
say "  with fixups        $before"
say "  --no-source-fixup  $after"
[ "$before" = 7 ] && [ "$after" = 7 ] || {
	say "  FAIL: the completion layer moved the payload's exit code"
	fail=1
}

say ""
say "== 6. --strict refuses rather than running, and with the runtime code"
pb 300 run --strict --rm "$IMAGE" true >/dev/null 2>&1
rc=$?
say "  run --strict       $rc (want $RUNTIME_ERROR on a machine below the namespace rung)"
strict_ok="$(pb 300 system info --format '{{.StrictOk}}')"
say "  StrictOk           $strict_ok"
if [ "$strict_ok" = "true" ]; then
	# ⚠ A machine at the namespace rung can still be refused by a completion
	# fixup, so the only thing asserted here is that the code is one of the two.
	[ "$rc" = 0 ] || [ "$rc" = "$RUNTIME_ERROR" ] || {
		say "  FAIL: --strict returned neither 0 nor $RUNTIME_ERROR"
		fail=1
	}
else
	[ "$rc" = "$RUNTIME_ERROR" ] || { say "  FAIL: --strict did not refuse"; fail=1; }
fi

if [ "$have_docker" -eq 0 ]; then
	say ""
	say "  ⚠ docker is not running here, so every `docker` column reads `-`."
	say "    podvm was still checked against its own table, which is half the"
	say "    question and is recorded as half rather than as a pass."
	skipped=1
fi

say ""
say "== 7. the userland rung follows the payload status (T-1414, podvm-vs-table only)"
# Missing is 127, found-but-not-invocable is 126, a missing workdir is
# 125: the code follows the payload status on every rung, and docker
# has no userland rung to compare against, so there is no docker half.
# The unit guard `resolve_codes_follow_the_payload_status` carries the
# contract; this clause is its lane witness. Where no fixture can be
# built the clause is SKIPPED, never failed.
rung7="$(pb 60 system info --format '{{.EnteredRung}}' 2>/dev/null || echo unknown)"
ux7_kind=""
if [ "$rung7" != "chroot" ] && [ "$rung7" != "unknown" ]; then
	say "  this machine already enters $rung7: the trio runs directly"
	ux7_kind="direct"
elif [ "$NATIVE" -eq 1 ] && command -v cc >/dev/null 2>&1 \
	&& unshare -Urm true >/dev/null 2>&1 \
	&& [ -f "$REPO/experiments/deny-chroot.c" ]; then
	if cc -O2 -Wall -Werror -static -o "$WORK/deny-chroot" "$REPO/experiments/deny-chroot.c" 2>/dev/null \
	|| cc -O2 -Wall -Werror -o "$WORK/deny-chroot" "$REPO/experiments/deny-chroot.c" 2>/dev/null; then
		say "  fixture: chroot denied through experiments/deny-chroot.c"
		ux7_kind="fixture"
	else
		say "  SKIPPED: deny-chroot.c did not compile here"
	fi
else
	say "  SKIPPED: no chroot-denying fixture here (needs a native lane with cc, unshare and deny-chroot.c)"
fi
ux7() {
	if [ "$ux7_kind" = "fixture" ]; then
		unshare -Urm "$WORK/deny-chroot" "$BIN" "$@"
	else
		pb 300 "$@"
	fi
}
if [ -n "$ux7_kind" ]; then
	ux7_case() {
		local name="$1" want="$2"
		shift 2
		ux7 "$@" >/dev/null 2>&1
		local rc=$?
		local verdict="ok"
		[ "$rc" = "$want" ] || { verdict="PODVM DISAGREES WITH ITS OWN TABLE"; fail=1; }
		printf '  %-26s want %-4s podvm %-4s docker %-4s %s\n' \
			"$name" "$want" "$rc" "-" "$verdict" >>"$WORK/report"
	}
	ux7_case "userland missing payload" "$NOT_FOUND" \
		run --rm --pull never "$IMAGE" /nonexistent-330-trio
	ux7_case "userland not-invocable" "$CANNOT_INVOKE" \
		run --rm --pull never "$IMAGE" /etc/passwd
	ux7_case "userland missing workdir" "$RUNTIME_ERROR" \
		run --rm --pull never -w /no/such/dir-330 "$IMAGE" true
else
	skipped=1
fi

cat "$WORK/report"
mkdir -p "$(dirname "$OUT")"
cp "$WORK/report" "$OUT"
if [ -d /out ]; then cp "$WORK/report" /out/exit-codes-report.txt 2>/dev/null || true; fi
echo
echo "written to ${OUT#"$REPO"/}"
[ -x "$REPO/scripts/common/result-diff.sh" ] && "$REPO/scripts/common/result-diff.sh" "$OUT"

[ "$fail" -eq 0 ] || exit 1
[ "$skipped" -eq 0 ] || exit 2
exit 0
