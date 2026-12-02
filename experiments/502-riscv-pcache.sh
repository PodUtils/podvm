#!/bin/sh
# SPDX-License-Identifier: 0BSD
#
# How much faster does a riscv64 package build run under qemu-user with a
# persistent translation cache, on a hosted x86_64 runner?
#
# T-2127 patched qemu-riscv64 11.1.3 with a cache of translated blocks on
# disk (`QEMU_PCACHE=DIR`, the series patches/qemu-11.1.3/warm/ of the
# branch wip/qemu-patches). A test machine measured 1.72 times (an empty
# cache) and 1.96 times (a warm cache) on the xz build. This script repeats
# the measurement as a CI job does it: in an Arch Linux RISC-V root through
# binfmt_misc (flag F) and chroot, as experiment 501, with a cache that
# `actions/cache` restored from an earlier run of the same workflow.
#
# Method:
#   1. Step qemu: build qemu-riscv64 11.1.3 twice from the pinned tarball
#      with the flags of experiment 501 (user mode, static, -O2 -g, frame
#      pointers): stock, and with each patch of PODVM_502_PATCHES applied
#      in name order. A directory that holds both binaries with the same
#      stamp (tarball, flags, patches) is used again, so that the build id
#      of the patched qemu, a part of the cache key, stays the same between
#      runs. Write the key of the cache: the first 16 hex digits of the
#      SHA-256 of the patched binary and the host CPU model.
#   2. Step run: fetch the pinned rootfs of archriscv, check its SHA-256,
#      install base-devel with pacman under the stock qemu, and build the
#      pinned xz from a fresh tree in each of ROUNDS interleaved rounds,
#      three ways: stock qemu; patched with an empty cache; patched with a
#      warm cache. The warm cache is a copy of PODVM_502_CACHE_IN when that
#      holds a cache file (restored by actions/cache), else a copy of the
#      cache that round 1's empty-cache build left. Each build runs
#      configure, make -j JOBS and make -j JOBS check; each phase has a wall
#      time, each check its counts of PASS and FAIL, and each patched build
#      the counters of the cache (QEMU_PCACHE_STATS: hit, miss, stored,
#      full) summed over its processes.
#   3. The cache of round 1's empty-cache build goes to PODVM_502_CACHE_OUT
#      (when that is set and no cache was restored), for actions/cache.
#
# Controls: the static riscv64 ELF of 132 bytes exits 7 through binfmt;
# `uname -m` in the root prints riscv64; each patched build must print
# cache counters (a binary that ignores QEMU_PCACHE prints none) and the
# stock build must not.
#
# Inputs (environment):
#   PODVM_502_STEP       qemu, run, or all (default all)
#   PODVM_502_PATCHES    the directory of the series (*.patch, git format)
#   PODVM_502_QEMU_DIR   the directory of the two qemu binaries
#                        (default .work/podvm-502-qemu)
#   PODVM_502_CACHE_IN   a restored cache directory; empty or absent: none
#   PODVM_502_CACHE_OUT  where the cache of round 1's empty build goes
#   PODVM_502_SCALE      full (default: configure, make, check) or smoke
#                        (one round of configure)
#   PODVM_502_ROUNDS     the interleaved rounds (default 3)
#   PODVM_502_JOBS       the jobs of make (default: nproc)
#   PODVM_502_INSTALL    1: install the build tools of qemu with apt-get
#   PODVM_502_OUT        the result file
#                        (default experiments/results/riscv-pcache.txt)
#   PODVM_502_ARTIFACTS  the logs (default .work/podvm-502-artifacts)
#   PODVM_502_CA_BUNDLE  a CA bundle that the root must trust (a host
#                        behind a TLS proxy); unset on a hosted runner
#
# Exit 0: each build ran and each check had no FAIL and the same PASS
# count. 1: a build or a check failed, the counts differ, or a control of
# the cache failed. 2: the host cannot run the measurement (no sudo, a
# fetch or a digest failed, no binfmt_misc). The timings that ran are kept.
set -u

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
step=${PODVM_502_STEP:-all}
patches=${PODVM_502_PATCHES:-}
qdir=${PODVM_502_QEMU_DIR:-$root/.work/podvm-502-qemu}
cache_in=${PODVM_502_CACHE_IN:-}
cache_out=${PODVM_502_CACHE_OUT:-}
scale=${PODVM_502_SCALE:-full}
rounds=${PODVM_502_ROUNDS:-3}
jobs=${PODVM_502_JOBS:-$(nproc)}
out=${PODVM_502_OUT:-$root/experiments/results/riscv-pcache.txt}
art=${PODVM_502_ARTIFACTS:-$root/.work/podvm-502-artifacts}
ca=${PODVM_502_CA_BUNDLE:-}
export LC_ALL=C

# Pinned inputs: the same files as experiment 501.
rv_url=https://archriscv.felixc.at/images/archriscv-2026-08-27.tar.zst
rv_sha=a2045c8b62232db2f60d8e4db610dbb5d9e12856dab0ba08634ad3d7cb7ad498
qemu_url=https://download.qemu.org/qemu-11.1.3.tar.xz
qemu_sha=5a8289c7940dc77d3873c81a6c29ba3afe1446fc9d36e77fa1658cdbecb84b22
qemu_dir=qemu-11.1.3
src_url=https://github.com/tukaani-project/xz/releases/download/v5.8.4/xz-5.8.4.tar.gz
src_sha=0014c7886930454fe8bd4228665b51af55eeae560ea135c9c4cd33f55b2591d9
src_dir=xz-5.8.4
qemu_flags="--target-list=riscv64-linux-user --static --disable-system --disable-tools \
--enable-linux-user --enable-debug-info --disable-docs --disable-werror \
--disable-plugins --extra-cflags=-fno-omit-frame-pointer"

case $step in qemu | run | all) ;; *)
	echo "502: unknown PODVM_502_STEP '$step' (qemu, run or all)" >&2
	exit 2
	;;
esac
case $scale in
full) phases="configure make check" t_phase=3600 ;;
smoke) phases="configure" t_phase=1800 rounds=1 ;;
*)
	echo "502: unknown scale '$scale' (full or smoke)" >&2
	exit 2
	;;
esac
case $jobs$rounds in
*[!0-9]* | '')
	echo "502: PODVM_502_JOBS and PODVM_502_ROUNDS must be numbers" >&2
	exit 2
	;;
esac
[ "$rounds" -ge 1 ] && [ "$rounds" -le 9 ] || {
	echo "502: PODVM_502_ROUNDS must be 1 to 9" >&2
	exit 2
}
case "$root$art$qdir$cache_in$cache_out$patches" in
*[[:space:]]*)
	echo "502: a path holds a space" >&2
	exit 2
	;;
esac

umask 022
mkdir -p "$(dirname -- "$out")" "$art/logs" "$qdir" || exit 2
case $step in qemu | all) : >"$out" || exit 2 ;; esac
show() { printf '%s\n' "$*" | tee -a "$out"; }
result=0
fail() {
	show "FAIL: $*"
	result=1
}
skip() {
	show "SKIP: $*"
	[ "$result" -ne 0 ] || result=2
	exit "$result"
}
now() { date +%s%N; }
secs() { awk -v a="$1" -v b="$2" 'BEGIN { printf "%.1f", (b - a) / 1e9 }'; }

if [ "$(id -u)" -eq 0 ]; then
	SUDO=
else
	SUDO=sudo
	sudo -n true 2>/dev/null || skip "no sudo without a password"
fi

fetch() { # URL SHA DEST
	mkdir -p "$(dirname -- "$3")"
	curl -qfsSL --retry 3 --retry-delay 5 -o "$3.part" "$1" >>"$art/logs/fetch.log" 2>&1 ||
		skip "fetch of $1"
	got=$(sha256sum "$3.part" | awk '{ print $1 }')
	[ "$got" = "$2" ] || skip "digest of $1: $got, pinned $2"
	mv "$3.part" "$3"
}
cpu_model=$(awk -F': ' '/^model name/ { print $2; exit }' /proc/cpuinfo)

# Step qemu. --------------------------------------------------------------
build_qemu() {
	[ -n "$patches" ] && [ -d "$patches" ] || skip "PODVM_502_PATCHES is not a directory: '$patches'"
	set -- "$patches"/*.patch
	[ -f "$1" ] || skip "no *.patch in $patches"
	show "question  how much faster does a riscv64 build run under qemu-user with a persistent translation cache?"
	show "date      $(date -u +%Y-%m-%dT%H:%M:%SZ)"
	show "revision  $(git -C "$root" rev-parse HEAD 2>/dev/null || echo -)"
	show "host      $(uname -srm)"
	show "cpu       $cpu_model"
	show "cpus      $(nproc), memory $(awk '/^MemTotal/ { print $2 " kB" }' /proc/meminfo)"
	show "os        $(. /etc/os-release && echo "$PRETTY_NAME")"
	show "patches   $patches: $# files, head $(git -C "$patches" rev-parse HEAD 2>/dev/null || echo -)"
	for p in "$@"; do show "patch     $(basename -- "$p") sha256 $(sha256sum "$p" | cut -c1-16)"; done
	stamp=$({
		echo "$qemu_sha $qemu_flags"
		cat "$@"
	} | sha256sum | cut -c1-64)
	if [ -x "$qdir/qemu-riscv64-stock" ] && [ -x "$qdir/qemu-riscv64-pcache" ] &&
		[ "$(cat "$qdir/stamp" 2>/dev/null)" = "$stamp" ]; then
		show "qemu bld  kept from $qdir (stamp ${stamp%"${stamp#????????????????}"})"
	else
		if [ "${PODVM_502_INSTALL:-0}" = 1 ]; then
			# shellcheck disable=SC2086
			{
				$SUDO apt-get -qq update &&
					$SUDO env DEBIAN_FRONTEND=noninteractive apt-get install -y -qq \
						build-essential ninja-build pkg-config libglib2.0-dev python3-venv \
						flex bison xz-utils patch zstd curl
			} >>"$art/logs/install.log" 2>&1 || skip "apt-get install of the build tools of qemu"
		fi
		for cmd in cc ninja pkg-config xz patch curl sha256sum; do
			command -v "$cmd" >/dev/null 2>&1 || skip "no $cmd to build qemu"
		done
		qw=$(mktemp -d "$root/.work/podvm-502-qb.XXXXXXXX") || skip "no build directory"
		fetch "$qemu_url" "$qemu_sha" "$qw/qemu.tar.xz"
		show "qemu src  $qemu_url sha256 $qemu_sha"
		show "qemu conf $qemu_flags"
		for v in stock pcache; do
			mkdir -p "$qw/$v/src" "$qw/$v/build"
			tar -xJf "$qw/qemu.tar.xz" -C "$qw/$v/src" >>"$art/logs/qemu-$v.log" 2>&1 ||
				skip "extraction of the qemu tarball"
			if [ "$v" = pcache ]; then
				for p in "$@"; do
					patch -d "$qw/$v/src/$qemu_dir" -p1 --batch --forward <"$p" >>"$art/logs/qemu-$v.log" 2>&1 ||
						skip "patch $(basename -- "$p") does not apply (logs/qemu-$v.log)"
				done
			fi
			t0=$(now)
			# shellcheck disable=SC2086
			(cd "$qw/$v/build" && "$qw/$v/src/$qemu_dir/configure" $qemu_flags &&
				ninja -j"$(nproc)" qemu-riscv64) >>"$art/logs/qemu-$v.log" 2>&1 ||
				skip "build of qemu $v (logs/qemu-$v.log)"
			cp "$qw/$v/build/qemu-riscv64" "$qdir/qemu-riscv64-$v" || skip "copy of qemu $v"
			show "qemu bld  $v: $(secs "$t0" "$(now)") s"
		done
		echo "$stamp" >"$qdir/stamp"
		rm -rf -- "$qw"
	fi
	for v in stock pcache; do
		show "qemu      $v: $("$qdir/qemu-riscv64-$v" --version | head -n 1), build id $(readelf -n "$qdir/qemu-riscv64-$v" 2>/dev/null | awk '/Build ID/ { print $3; exit }')"
	done
	# The cache file is valid on each host with the same TCG host features
	# (QEMU's util/cpuinfo-i386.c: the CPUID bits below, and the vendor for
	# the atomic vector loads); the qemu rejects a file of other features.
	# So the key names those features, not the CPU model: hosted runners
	# come with more than one model.
	feats=$(awk -F': ' '
		/^vendor_id/ && !v { v = $2 }
		/^flags/ && !f { f = " " $2 " " }
		END {
			n = split("sse2 ssse3 osxsave movbe popcnt pclmulqdq aes bmi1 bmi2 abm avx avx2 gfni avx512f avx512vl avx512bw avx512dq avx512_vbmi2", w, " ")
			out = v
			for (i = 1; i <= n; i++) if (index(f, " " w[i] " ")) out = out "," w[i]
			print out
		}' /proc/cpuinfo)
	vendor=${feats%%,*}
	slug=$(printf '%s' "$vendor" | tr -c 'A-Za-z0-9' '-' | tr -s '-' | sed 's/-$//')-$(printf '%s' "$feats" | sha256sum | cut -c1-12)
	key=$(sha256sum "$qdir/qemu-riscv64-pcache" | cut -c1-16)-$slug
	show "tcg host  $feats"
	echo "$key" >"$qdir/pcache-key"
	show "cache key $key"
}

# Step run. ---------------------------------------------------------------
work=
mounts=
binfmt_entry=
cleanup() {
	rc=$?
	trap - 0 HUP INT TERM
	[ "$rc" -eq 0 ] || [ "$result" -ne 0 ] || result=$rc
	if [ -n "$work" ]; then
		for p in /proc/[0-9]*; do
			case $($SUDO readlink "$p/root" 2>/dev/null) in
			"$work"/*) $SUDO kill -9 "${p#/proc/}" 2>/dev/null && show "NOTE: killed ${p#/proc/}, a process of the root" ;;
			esac
		done
	fi
	for m in $mounts; do
		$SUDO umount "$m" 2>/dev/null || $SUDO umount -l "$m" 2>/dev/null ||
			show "FAIL: cannot unmount $m"
	done
	if [ -n "$binfmt_entry" ] && [ -e "/proc/sys/fs/binfmt_misc/$binfmt_entry" ]; then
		echo -1 | $SUDO tee "/proc/sys/fs/binfmt_misc/$binfmt_entry" >/dev/null ||
			show "FAIL: cannot remove the binfmt entry $binfmt_entry"
	fi
	if [ -n "$work" ]; then
		if awk -v w="$work/" 'index($5 "/", w) == 1 { found = 1 } END { exit !found }' /proc/self/mountinfo; then
			show "FAIL: a mount stays under $work; the work directory stays"
			[ "$result" -ne 0 ] || result=1
		else
			$SUDO rm -rf -- "$work" || show "NOTE: cannot remove $work"
		fi
	fi
	show "exit      $result"
	exit "$result"
}

bf=/proc/sys/fs/binfmt_misc
use_qemu() { # VARIANT: register its qemu with binfmt_misc (flag F)
	if [ -n "$binfmt_entry" ] && [ -e "$bf/$binfmt_entry" ]; then
		echo -1 | $SUDO tee "$bf/$binfmt_entry" >/dev/null || return 1
	fi
	binfmt_entry=podvm502-$$
	printf '%s' ":$binfmt_entry:M::"'\x7fELF\x02\x01\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x02\x00\xf3\x00:\xff\xff\xff\xff\xff\xff\xff\x00\xff\xff\xff\xff\xff\xff\xff\xff\xfe\xff\xff\xff'":$qdir/qemu-riscv64-$1:F" |
		$SUDO tee "$bf/register" >/dev/null || {
		binfmt_entry=
		return 1
	}
}

in_root() { # LOG TIMEOUT SCRIPT ARGS...; $penv: QEMU_PCACHE variables
	_log=$1 _t=$2 _s=$3
	shift 3
	# shellcheck disable=SC2086
	$SUDO timeout -k 30 "$_t" chroot "$rv" /usr/bin/env -i \
		PATH=/usr/local/sbin:/usr/local/bin:/usr/bin HOME=/root LC_ALL=C TERM=dumb $penv \
		/usr/bin/bash "/podvm502/$_s" "$@" >>"$_log" 2>&1
}
penv=

median() { # VALUES...: the median, or -
	printf '%s\n' "$@" | awk '$1 != "-" { v[n++] = $1 } END {
		if (n == 0) { print "-"; exit }
		for (i = 0; i < n; i++) for (j = i + 1; j < n; j++) if (v[j] < v[i]) { t = v[i]; v[i] = v[j]; v[j] = t }
		if (n % 2) print v[int(n / 2)]; else printf "%.1f\n", (v[n / 2 - 1] + v[n / 2]) / 2 }'
}

build() { # VARIANT ROUND
	_v=$1 _n=$2
	use_qemu "$([ "$_v" = stock ] && echo stock || echo pcache)" || {
		fail "binfmt registration for $_v"
		return 1
	}
	d=/podvm502/b
	$SUDO rm -rf -- "$rv$d" && $SUDO mkdir -p "$rv$d" &&
		$SUDO tar -xzf "$work/src.tar.gz" -C "$rv$d" || {
		fail "$_v round $_n: extraction of the source"
		return 1
	}
	stats=/podvm502/stats-$_v-$_n.txt
	$SUDO rm -rf -- "$rv/podvm502/pc" "$rv$stats"
	penv=
	case $_v in
	empty) $SUDO mkdir -m 0700 "$rv/podvm502/pc" ;;
	warm) $SUDO cp -a "$warm_src" "$rv/podvm502/pc" && $SUDO chown -R 0:0 "$rv/podvm502/pc" &&
		$SUDO chmod 0700 "$rv/podvm502/pc" ;;
	esac || {
		fail "$_v round $_n: the cache directory"
		return 1
	}
	[ "$_v" = stock ] || penv="QEMU_PCACHE=/podvm502/pc QEMU_PCACHE_STATS=$stats"
	for phase in $phases; do
		tag=$_v-$_n-$phase
		t0=$(now)
		in_root "$art/logs/$tag.log" "$t_phase" build.sh "$phase" "$d/$src_dir" "$jobs"
		rc=$?
		t=$(secs "$t0" "$(now)")
		show "build     $_v round $_n $phase: $t s, exit $rc"
		eval "t_${_v}_${_n}_$phase=$t"
		if [ "$phase" = check ]; then
			counts=$(awk '/^# (TOTAL|PASS|FAIL|XFAIL|XPASS|SKIP|ERROR):/ { gsub(/[#:]/, ""); printf "%s%s=%s", s, $1, $2; s = " " }' "$art/logs/$tag.log")
			show "check     $_v round $_n: ${counts:-no summary}"
			eval "c_${_v}_${_n}='$counts'"
		fi
		if [ "$rc" -ne 0 ]; then
			fail "$_v round $_n $phase exited $rc (logs/$tag.log)"
			break
		fi
	done
	if [ "$_v" = stock ]; then
		$SUDO test -e "$rv$stats" && fail "stock round $_n wrote cache counters"
	elif $SUDO test -s "$rv$stats"; then
		$SUDO cat "$rv$stats" >"$art/logs/stats-$_v-$_n.txt"
		sum=$(awk '/^pcache / { n++; for (i = 2; i <= NF; i++) { split($i, kv, "="); s[kv[1]] += kv[2] } }
			END { h = s["hit"]; m = s["miss"]; printf "processes %d, hit %d, miss %d, hit share %.2f%%, stored %d, full %d, unmovable %d, err %d, vbad %d",
				n, h, m, (h + m) ? 100 * h / (h + m) : 0, s["stored"], s["full"], s["unmovable"], s["err"], s["vbad"] }' "$art/logs/stats-$_v-$_n.txt")
		show "cache     $_v round $_n: $sum"
		show "cache     $_v round $_n: size after $($SUDO du -sk "$rv/podvm502/pc" | awk '{ print $1 }') kB"
		hs=$(printf '%s' "$sum" | sed -n 's/.*hit share \([0-9.]*\)%.*/\1/p')
		[ -n "$hs" ] || hs=-
		eval "h_${_v}_${_n}=$hs"
	else
		fail "$_v round $_n: no cache counters (the patched qemu did not take QEMU_PCACHE)"
	fi
	if [ "$_v" = empty ] && [ "$_n" = 1 ]; then
		$SUDO cp -a "$rv/podvm502/pc" "$work/pc-round1" || fail "copy of the cache of round 1"
	fi
	$SUDO rm -rf -- "$rv$d"
}

run() {
	for cmd in curl sha256sum tar zstd timeout chroot awk; do
		command -v "$cmd" >/dev/null 2>&1 || skip "no $cmd"
	done
	for v in stock pcache; do
		[ -x "$qdir/qemu-riscv64-$v" ] || skip "no $qdir/qemu-riscv64-$v (run the step qemu)"
	done
	work=$(mktemp -d "$root/.work/podvm-502.XXXXXXXX") || skip "no work directory"
	trap cleanup 0
	trap 'exit 1' HUP INT TERM
	show "scale     $scale ($rounds rounds of stock, empty cache, warm cache; make -j$jobs)"
	show "package   $src_url sha256 $src_sha"
	show "rootfs    riscv64 $rv_url sha256 $rv_sha"
	t0=$(now)
	fetch "$rv_url" "$rv_sha" "$work/rootfs.tar.zst"
	fetch "$src_url" "$src_sha" "$work/src.tar.gz"
	show "fetch     $(secs "$t0" "$(now)") s"
	rv=$work/root
	$SUDO mkdir -p "$rv" && $SUDO tar --zstd --numeric-owner -xpf "$work/rootfs.tar.zst" -C "$rv" \
		>>"$art/logs/extract.log" 2>&1 || skip "extraction of the riscv64 rootfs"
	$SUDO mkdir -p "$rv/podvm502" || skip "mkdir in the root"
	st=$work/stage
	mkdir -p "$st"
	cat >"$st/setup.sh" <<'EOF'
set -eu
[ ! -f /podvm502/env ] || . /podvm502/env
conf=/etc/pacman.conf
sed -i -e 's/^CheckSpace/#CheckSpace/' -e 's/^DownloadUser/#DownloadUser/' "$conf"
grep -q '^DisableSandbox' "$conf" || sed -i 's/^\[options\]/[options]\nDisableSandbox/' "$conf"
if [ -f /podvm502/ca.crt ]; then
	mkdir -p /etc/ca-certificates/trust-source/anchors
	cp /podvm502/ca.crt /etc/ca-certificates/trust-source/anchors/podvm502.crt
	cat /podvm502/ca.crt >>/etc/ssl/certs/ca-certificates.crt
fi
pacman-key --init
pacman-key --populate archlinux
pacman -Syu --noconfirm --needed base-devel
gpgconf --homedir /etc/pacman.d/gnupg --kill all || true
uname -m
gcc --version | head -n 1
pacman -Q gcc binutils glibc make bash
EOF
	cat >"$st/build.sh" <<'EOF'
set -eu
cd "$2"
case $1 in
configure) ./configure --prefix=/usr ;;
make) make -j"$3" ;;
check) make -j"$3" check ;;
*) exit 64 ;;
esac
EOF
	: >"$st/env"
	for v in HTTPS_PROXY https_proxy NO_PROXY no_proxy; do
		eval "val=\${$v:-}"
		[ -z "$val" ] || printf "export %s='%s'\n" "$v" "$val" >>"$st/env"
	done
	hexbytes() { for h in "$@"; do printf "\\$(printf %03o "0x$h")"; done; }
	# A static riscv64 ELF: li a0,7; li a7,93 (exit); ecall.
	{
		hexbytes 7f 45 4c 46 02 01 01 00 00 00 00 00 00 00 00 00 02 00 f3 00 01 00 00 00 78 00 01 00 00 00 00 00 \
			40 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 40 00 38 00 01 00 00 00 00 00 00 00 \
			01 00 00 00 05 00 00 00 00 00 00 00 00 00 00 00 00 00 01 00 00 00 00 00 00 00 01 00 00 00 00 00 \
			84 00 00 00 00 00 00 00 84 00 00 00 00 00 00 00 00 10 00 00 00 00 00 00 \
			13 05 70 00 93 08 d0 05 73 00 00 00
	} >"$st/exit7"
	chmod 0755 "$st/exit7"
	for f in setup.sh build.sh env; do
		$SUDO install -m 0644 "$st/$f" "$rv/podvm502/$f" || skip "install of $f in the root"
	done
	[ -z "$ca" ] || $SUDO install -m 0644 "$ca" "$rv/podvm502/ca.crt" || skip "CA bundle"
	$SUDO rm -f "$rv/etc/resolv.conf" && $SUDO cp -L /etc/resolv.conf "$rv/etc/resolv.conf" || skip "resolv.conf"
	$SUDO mount -t proc proc "$rv/proc" || skip "mount of proc"
	mounts="$rv/proc"
	$SUDO mount --bind /dev "$rv/dev" || skip "bind mount of /dev"
	mounts="$rv/dev $mounts"
	[ -e "$bf/register" ] || $SUDO mount -t binfmt_misc binfmt_misc "$bf" || skip "no binfmt_misc"
	use_qemu stock || skip "registration of qemu-riscv64 with binfmt_misc"
	"$st/exit7"
	rc=$?
	[ "$rc" -eq 7 ] || skip "the riscv64 ELF through binfmt exited $rc, not 7"
	show "control   static riscv64 ELF through binfmt: exit 7"
	m=$($SUDO chroot "$rv" /usr/bin/uname -m 2>&1)
	[ "$m" = riscv64 ] || skip "uname -m in the root printed '$m'"
	show "control   uname -m in the root: $m"
	t0=$(now)
	in_root "$art/logs/setup.log" 3600 setup.sh || skip "pacman -Syu base-devel (logs/setup.log)"
	show "setup     pacman -Syu base-devel: $(secs "$t0" "$(now)") s"
	tail -n 7 "$art/logs/setup.log" | sed -n '/^riscv64$/,$p' | sed 's/^/tools     /' | tee -a "$out"

	warm_src=''
	warm_label="no restored cache: the warm builds take the cache that the empty-cache build of round 1 left"
	set -- "$cache_in"/qemu-tb-*.cache
	if [ -n "$cache_in" ] && [ -f "$1" ]; then
		warm_src=$cache_in
		warm_label="restored by actions/cache: $(du -sk "$cache_in" | awk '{ print $1 }') kB, $# files"
	fi
	show "warm      $warm_label"
	n=1
	while [ "$n" -le "$rounds" ]; do
		build stock "$n"
		build empty "$n"
		if [ "$n" = 1 ] && [ -z "$warm_src" ] && [ -d "$work/pc-round1" ]; then
			warm_src=$work/pc-round1
			if [ -n "$cache_out" ]; then
				mkdir -p "$cache_out" && $SUDO cp -a "$work/pc-round1/." "$cache_out/" &&
					$SUDO chown -R "$(id -u):$(id -g)" "$cache_out" &&
					show "saved     the cache of the empty-cache build of round 1 to $cache_out" ||
					fail "copy of the cache to $cache_out"
			fi
		fi
		if [ -n "$warm_src" ]; then
			build warm "$n"
		else
			fail "round $n: no cache for the warm build"
		fi
		n=$((n + 1))
	done

	show "summary   wall seconds, medians of $rounds rounds (each run: stock, empty, warm); speed = stock / variant"
	total() { # VARIANT ROUND
		_s=0
		for phase in $phases; do
			eval "_t=\${t_$1_$2_$phase:--}"
			[ "$_t" != - ] || {
				echo -
				return
			}
			_s=$(awk -v a="$_s" -v b="$_t" 'BEGIN { printf "%.1f", a + b }')
		done
		echo "$_s"
	}
	n=1
	while [ "$n" -le "$rounds" ]; do
		for v in stock empty warm; do eval "t_${v}_${n}_total=\$(total $v $n)"; done
		n=$((n + 1))
	done
	m_stock=- m_empty=- m_warm=-
	for phase in $phases total; do
		line=
		for v in stock empty warm; do
			vals=
			n=1
			while [ "$n" -le "$rounds" ]; do
				eval "vals=\"\$vals \${t_${v}_${n}_$phase:--}\""
				n=$((n + 1))
			done
			# shellcheck disable=SC2086
			eval "m_$v=\$(median $vals)"
			eval "line=\"\$line $v \$m_$v (${vals# })\""
		done
		sp() { [ "$m_stock" = - ] || [ "$1" = - ] && echo - || awk -v a="$m_stock" -v b="$1" 'BEGIN { printf "%.2f", a / b }'; }
		show "summary   $phase:$line; speed empty $(sp "$m_empty"), warm $(sp "$m_warm")"
	done
	for v in empty warm; do
		vals=
		n=1
		while [ "$n" -le "$rounds" ]; do
			eval "vals=\"\$vals \${h_${v}_$n:--}\""
			n=$((n + 1))
		done
		show "summary   hit share $v:${vals}"
	done
	if [ "$scale" = full ]; then
		ref=
		n=1
		while [ "$n" -le "$rounds" ]; do
			for v in stock empty warm; do
				c=
				eval "c=\${c_${v}_$n:-}"
				case " $c " in
				*" FAIL=0 "*) ;;
				*) fail "$v round $n: make check '$c'" ;;
				esac
				# " PASS=": not the XPASS of the same line.
				p=$(printf ' %s' "$c" | sed -n 's/.* PASS=\([0-9]*\).*/\1/p')
				[ -n "$ref" ] || ref=$p
				[ "$p" = "$ref" ] || fail "$v round $n: PASS=$p, the first build had PASS=$ref"
			done
			n=$((n + 1))
		done
		show "summary   make check: PASS=${ref:--} in each build, FAIL=0: $([ "$result" -eq 0 ] && echo yes || echo no)"
	fi
}

case $step in
qemu) build_qemu ;;
run) run ;;
all)
	build_qemu
	run
	;;
esac
exit "$result"
