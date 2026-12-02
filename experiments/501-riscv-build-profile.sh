#!/bin/sh
# SPDX-License-Identifier: 0BSD
#
# Where does the time of a real riscv64 package build go under qemu-user
# on an x86_64 host?
#
# The owner must decide between a native user-mode translator and a set of
# patches to the TCG of qemu-user. This measurement gives the split of the
# time of one autotools build in an Arch Linux RISC-V root under
# qemu-riscv64 (binfmt_misc with the flag F, and chroot, as
# `docker --platform` does on a GitHub-hosted runner), against the same
# build in a native Arch Linux x86_64 root on the same host.
#
# The buckets: translated guest code (the code buffer of TCG); in the qemu
# binary, translation (tb_gen_code and below), TB lookup and dispatch, the
# helpers that translated code calls, softfloat, the syscall layer, mmap
# and page emulation, exec and ELF load, and other; the start-up of qemu;
# the host kernel (system calls, page faults, exec). The inclusive share
# of tb_gen_code comes from the call chains.
#
# Method:
#   1. Fetch the pinned rootfs of archriscv and the pinned bootstrap of
#      Arch Linux x86_64, check each SHA-256, and install base-devel in
#      each root with pacman (the current packages of each port; the
#      script records the versions of the compiler and the tools).
#   2. Build qemu-riscv64 (user mode, static, -O2 with debug information
#      and frame pointers, not stripped) from the pinned release tarball,
#      or take qemu-riscv64-static of Ubuntu (PODVM_501_QEMU). Register it
#      with binfmt_misc (flag F, an own entry that the script removes at
#      the end). The script caches nothing between runs. Controls: a
#      static riscv64 ELF of 132 bytes exits 7 through binfmt, and
#      `uname -m` in each root prints riscv64 and x86_64.
#   3. Start-up: run a static empty ELF (exit at the first instruction),
#      /usr/bin/true (glibc, the dynamic loader), `bash -c :` and
#      `gcc --version` N times in each root.
#   4. Build the pinned package three times in each root, each time from
#      a fresh tree, with `make -j JOBS`: run 1 under `perf record -a -g`
#      (configure and make are apart), run 2 under `perf stat -a` (the
#      counts of exec, fork, system calls and page faults), run 3 plain.
#      Each phase has a wall time; run 3 has no observer.
#   5. Sort the samples of each recording with lib/perf-buckets.py.
#
# Inputs (environment):
#   PODVM_501_PKG        xz (default; configure and make) or zstd (make)
#   PODVM_501_SCALE      full (default) or smoke (the set-up, the
#                        start-up loops and one configure in each root)
#   PODVM_501_JOBS       the jobs of make (default: nproc)
#   PODVM_501_FREQ       the sampling frequency of perf record (249)
#   PODVM_501_QEMU       build:11.1.3 (default: build qemu-riscv64 from
#                        the pinned tarball, with its symbols) or ubuntu
#                        (qemu-riscv64-static of apt; stripped, and its
#                        debug file comes from debuginfod if it can)
#   PODVM_501_INSTALL    1: install with apt-get under sudo: strace, perf,
#                        and the build tools of qemu or qemu-user-static
#   PODVM_501_OUT        the result file
#                        (default experiments/results/riscv-build-profile.txt)
#   PODVM_501_ARTIFACTS  the directory of the logs and perf summaries
#                        (default .work/podvm-501-artifacts)
#   PODVM_501_CA_BUNDLE  a CA bundle that the roots must trust (a host
#                        behind a TLS proxy); unset on a hosted runner
#   PODVM_501_KEEP       1: keep the work directory (the roots)
#
# Exit 0: each phase ran and each build passed its check. 1: a build or
# its check failed (the result file has the phase). 2: the host cannot run
# the measurement (no sudo, no qemu-user, a fetch or a digest failed, no
# usable perf at the scale full). The timings that ran are kept in each
# case.
set -u

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
lib=$root/experiments/lib
pkg=${PODVM_501_PKG:-xz}
scale=${PODVM_501_SCALE:-full}
jobs=${PODVM_501_JOBS:-$(nproc)}
freq=${PODVM_501_FREQ:-249}
out=${PODVM_501_OUT:-$root/experiments/results/riscv-build-profile.txt}
art=${PODVM_501_ARTIFACTS:-$root/.work/podvm-501-artifacts}
ca=${PODVM_501_CA_BUNDLE:-}
qemu_mode=${PODVM_501_QEMU:-build:11.1.3}
export LC_ALL=C

# Pinned inputs. Each digest is of the file that this script's author read
# on 2026-12-02; archriscv publishes no sum file.
rv_url=https://archriscv.felixc.at/images/archriscv-2026-08-27.tar.zst
rv_sha=a2045c8b62232db2f60d8e4db610dbb5d9e12856dab0ba08634ad3d7cb7ad498
x86_url=https://archive.archlinux.org/iso/2026.11.01/archlinux-bootstrap-2026.11.01-x86_64.tar.zst
x86_sha=655bc99849b80859173fa39338a6c910185e952173f6a1a61526cfa34ab8339c
x86_mirror='https://geo.mirror.pkgbuild.com/$repo/os/$arch'
# The tarball of qemu that PodUtils/static-pkgs pins (pkgs/qemu/pkg.toml).
case $qemu_mode in
build:11.1.3)
	qemu_url=https://download.qemu.org/qemu-11.1.3.tar.xz
	qemu_sha=5a8289c7940dc77d3873c81a6c29ba3afe1446fc9d36e77fa1658cdbecb84b22
	qemu_dir='qemu-11.1.3'
	;;
ubuntu) ;;
*)
	echo "501: unknown PODVM_501_QEMU '$qemu_mode' (build:11.1.3 or ubuntu)" >&2
	exit 2
	;;
esac
case $pkg in
xz)
	src_url=https://github.com/tukaani-project/xz/releases/download/v5.8.4/xz-5.8.4.tar.gz
	src_sha=0014c7886930454fe8bd4228665b51af55eeae560ea135c9c4cd33f55b2591d9
	src_dir=xz-5.8.4
	phases="configure make"
	check_cmd='./src/xz/xz --version'
	;;
zstd)
	src_url=https://github.com/facebook/zstd/releases/download/v1.5.7/zstd-1.5.7.tar.gz
	src_sha=eb33e51f49a15e023950cd7825ca74a4a2b43db8354825ac24fc1b7ee09e6fa3
	src_dir=zstd-1.5.7
	phases="make"
	check_cmd='./programs/zstd --version'
	;;
*)
	echo "501: unknown package '$pkg' (xz or zstd)" >&2
	exit 2
	;;
esac
case $scale in
full)
	n_static=200 n_true=100 n_bash=50 n_gcc=20 runs="1 2 3"
	t_setup=3600 t_phase=3600
	;;
smoke)
	n_static=10 n_true=10 n_bash=5 n_gcc=3 runs="1"
	t_setup=3600 t_phase=1800
	;;
*)
	echo "501: unknown scale '$scale' (full or smoke)" >&2
	exit 2
	;;
esac
case $jobs$freq in
*[!0-9]*)
	echo "501: PODVM_501_JOBS and PODVM_501_FREQ must be numbers" >&2
	exit 2
	;;
esac

umask 022
mkdir -p "$(dirname -- "$out")" "$art/logs" "$art/perf" || exit 2
: >"$out" || exit 2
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
secs() { awk -v a="$1" -v b="$2" 'BEGIN { printf "%.3f", (b - a) / 1e9 }'; }

if [ "$(id -u)" -eq 0 ]; then
	SUDO=
else
	SUDO=sudo
	sudo -n true 2>/dev/null || {
		show "SKIP: no sudo without a password"
		exit 2
	}
fi

show "question  where does the time of a riscv64 package build go under qemu-user?"
show "date      $(date -u +%Y-%m-%dT%H:%M:%SZ)"
show "revision  $(git -C "$root" rev-parse HEAD 2>/dev/null || echo -)"
show "host      $(uname -srm)"
show "cpu       $(awk -F': ' '/^model name/ { print $2; exit }' /proc/cpuinfo)"
show "cpus      $(nproc), memory $(awk '/^MemTotal/ { print $2 " kB" }' /proc/meminfo)"
show "os        $(. /etc/os-release && echo "$PRETTY_NAME")"
show "scale     $scale (package $pkg, make -j$jobs)"
show "package   $src_url sha256 $src_sha"
show "rootfs    riscv64 $rv_url sha256 $rv_sha"
show "rootfs    x86_64 $x86_url sha256 $x86_sha"

# Tools. ---------------------------------------------------------------
if [ "${PODVM_501_INSTALL:-0}" = 1 ]; then
	if [ "$qemu_mode" = ubuntu ]; then
		pkgs="qemu-user-static"
	else
		pkgs="build-essential ninja-build pkg-config libglib2.0-dev python3-venv flex bison xz-utils"
	fi
	show "install   $pkgs strace perf (apt-get)"
	# shellcheck disable=SC2086
	{
		$SUDO apt-get -qq update &&
			$SUDO env DEBIAN_FRONTEND=noninteractive apt-get install -y -qq \
				$pkgs strace zstd curl python3 binutils
	} >>"$art/logs/install.log" 2>&1 || skip "apt-get install of $pkgs"
	$SUDO env DEBIAN_FRONTEND=noninteractive apt-get install -y -qq \
		"linux-tools-$(uname -r)" >>"$art/logs/install.log" 2>&1 ||
		$SUDO env DEBIAN_FRONTEND=noninteractive apt-get install -y -qq \
			linux-tools-common linux-tools-generic >>"$art/logs/install.log" 2>&1 ||
		show "NOTE: apt-get gave no package of perf"
fi
for cmd in curl sha256sum tar zstd timeout chroot python3 awk readelf nm; do
	command -v "$cmd" >/dev/null 2>&1 || skip "no $cmd"
done
if [ "$qemu_mode" = ubuntu ]; then
	qemu=$(command -v qemu-riscv64-static 2>/dev/null) || skip "no qemu-riscv64-static"
	qemu=$(readlink -f "$qemu")
else
	for cmd in cc ninja pkg-config xz; do
		command -v "$cmd" >/dev/null 2>&1 || skip "no $cmd to build qemu"
	done
fi

PERF=
for cand in perf "/usr/lib/linux-tools/$(uname -r)/perf" $(ls -d /usr/lib/linux-tools/*/perf /usr/lib/linux-tools-*/perf 2>/dev/null | sort -r); do
	if "$cand" --version >/dev/null 2>&1; then
		PERF=$(command -v "$cand")
		break
	fi
done
case "$PERF$art$root" in
*[[:space:]]*) skip "a path holds a space: $PERF $art $root" ;;
esac
old_paranoid=$(cat /proc/sys/kernel/perf_event_paranoid 2>/dev/null || echo -)
old_kptr=$(cat /proc/sys/kernel/kptr_restrict 2>/dev/null || echo -)
events=
sample_event=
if [ -n "$PERF" ]; then
	show "perf      $PERF: $("$PERF" --version)"
	$SUDO sysctl -qw kernel.perf_event_paranoid=-1 kernel.kptr_restrict=0 >/dev/null 2>&1 ||
		show "NOTE: sysctl of perf_event_paranoid and kptr_restrict failed"
	show "paranoid  $(cat /proc/sys/kernel/perf_event_paranoid) (was $old_paranoid), kptr_restrict $(cat /proc/sys/kernel/kptr_restrict) (was $old_kptr)"
	# Keep each event that this host counts; a refused event would stop
	# the whole `perf stat`.
	for ev in cpu-clock context-switches cpu-migrations page-faults minor-faults \
		major-faults cycles instructions sched:sched_process_exec \
		sched:sched_process_fork syscalls:sys_enter_execve raw_syscalls:sys_enter \
		syscalls:sys_enter_mmap syscalls:sys_enter_munmap syscalls:sys_enter_mprotect; do
		probe=$art/perf/probe.csv
		if $SUDO "$PERF" stat -a -x, -o "$probe" -e "$ev" -- true >/dev/null 2>&1 &&
			! grep -q '<not' "$probe"; then
			events=${events:+$events,}$ev
		fi
	done
	rm -f "$art/perf/probe.csv"
	case ",$events," in
	*,cycles,*) sample_event=cycles ;;
	*,cpu-clock,*) sample_event=cpu-clock ;;
	esac
	show "events    ${events:--}"
	show "sampling  ${sample_event:--} at $freq Hz, all CPUs, call chains by frame pointer"
else
	show "perf      - (no usable perf on this host)"
fi
[ -n "$sample_event" ] || PERF=
if [ -z "$PERF" ] && [ "$scale" = full ]; then
	show "NOTE: no usable perf: the timings run, the profile does not (exit 2 at the end)"
fi
exec_tp=no
case ",$events," in
*,sched:sched_process_exec,*) exec_tp=yes ;;
esac

# Work directory and clean-up. ------------------------------------------
mkdir -p "$root/.work" || skip "no .work directory"
work=$(mktemp -d "$root/.work/podvm-501.XXXXXXXX") || skip "no work directory"
mounts=
binfmt_entry=
debug_installed=
cleanup() {
	rc=$?
	trap - 0 HUP INT TERM
	[ "$rc" -eq 0 ] || [ "$result" -ne 0 ] || result=$rc
	# No process of a root stays: a gpg-agent, a build that a timeout left.
	for p in /proc/[0-9]*; do
		case $($SUDO readlink "$p/root" 2>/dev/null) in
		"$work"/*) $SUDO kill -9 "${p#/proc/}" 2>/dev/null && show "NOTE: killed ${p#/proc/}, a process of a root" ;;
		esac
	done
	for m in $mounts; do
		$SUDO umount "$m" 2>/dev/null || $SUDO umount -l "$m" 2>/dev/null ||
			show "FAIL: cannot unmount $m"
	done
	if [ -n "$binfmt_entry" ] && [ -e "/proc/sys/fs/binfmt_misc/$binfmt_entry" ]; then
		echo -1 | $SUDO tee "/proc/sys/fs/binfmt_misc/$binfmt_entry" >/dev/null ||
			show "FAIL: cannot remove the binfmt entry $binfmt_entry"
	fi
	if [ -n "$PERF" ] && [ "$old_paranoid" != - ]; then
		$SUDO sysctl -qw "kernel.perf_event_paranoid=$old_paranoid" \
			"kernel.kptr_restrict=$old_kptr" >/dev/null 2>&1 || true
	fi
	[ -z "$debug_installed" ] || $SUDO rm -f "$debug_installed"
	# Never remove a tree that still holds a mount: /dev is bound in it.
	if awk -v w="$work/" 'index($5 "/", w) == 1 { found = 1 } END { exit !found }' /proc/self/mountinfo; then
		show "FAIL: a mount stays under $work; the work directory stays"
		[ "$result" -ne 0 ] || result=1
	elif [ "${PODVM_501_KEEP:-0}" = 1 ]; then
		show "kept      $work"
	else
		$SUDO rm -rf -- "$work" || show "NOTE: cannot remove $work"
	fi
	show "exit      $result"
	exit "$result"
}
trap cleanup 0
trap 'exit 1' HUP INT TERM

# Fetch. -----------------------------------------------------------------
fetch() { # URL SHA DEST
	mkdir -p "$(dirname -- "$3")"
	curl -qfsSL --retry 3 --retry-delay 5 -o "$3.part" "$1" >>"$art/logs/fetch.log" 2>&1 ||
		skip "fetch of $1"
	got=$(sha256sum "$3.part" | awk '{ print $1 }')
	[ "$got" = "$2" ] || skip "digest of $1: $got, pinned $2"
	mv "$3.part" "$3"
}
t0=$(now)
fetch "$rv_url" "$rv_sha" "$work/dl/rv/rootfs.tar.zst"
fetch "$x86_url" "$x86_sha" "$work/dl/x86/bootstrap.tar.zst"
fetch "$src_url" "$src_sha" "$work/dl/src/src.tar.gz"
show "fetch     $(secs "$t0" "$(now)") s"

# qemu-riscv64 from source: user mode only, static, -O2 -g, frame
# pointers for the call chains of perf, not stripped.
if [ "$qemu_mode" != ubuntu ]; then
	show "qemu src  $qemu_url sha256 $qemu_sha"
	fetch "$qemu_url" "$qemu_sha" "$work/dl/qemu/qemu.tar.xz"
	qbld=$work/qemu-build
	mkdir -p "$work/qemu-src" "$qbld"
	tar -xJf "$work/dl/qemu/qemu.tar.xz" -C "$work/qemu-src" >>"$art/logs/qemu-build.log" 2>&1 ||
		skip "extraction of the qemu tarball"
	set -- --target-list=riscv64-linux-user --static --disable-system --disable-tools \
		--enable-linux-user --enable-debug-info --disable-docs --disable-werror \
		--disable-plugins --extra-cflags=-fno-omit-frame-pointer
	show "qemu conf $*"
	t0=$(now)
	(cd "$qbld" && "$work/qemu-src/$qemu_dir/configure" "$@") >>"$art/logs/qemu-build.log" 2>&1 ||
		skip "configure of qemu (logs/qemu-build.log)"
	t1=$(now)
	(cd "$qbld" && ninja -j"$(nproc)" qemu-riscv64) >>"$art/logs/qemu-build.log" 2>&1 ||
		skip "build of qemu (logs/qemu-build.log)"
	show "qemu bld  configure $(secs "$t0" "$t1") s, ninja -j$(nproc) $(secs "$t1" "$(now)") s"
	show "qemu bld  $(grep -m 1 -E '^ +CFLAGS +:' "$art/logs/qemu-build.log" | sed 's/^ *//')"
	qemu=$qbld/qemu-riscv64
	[ -x "$qemu" ] || skip "no qemu-riscv64 after the build"
	show "qemu bin  $(file -b "$qemu" 2>/dev/null || echo -)"
	set --
fi
show "qemu      $qemu: $("$qemu" --version | head -n 1)"
qemu_id=$(readelf -n "$qemu" 2>/dev/null | awk '/Build ID/ { print $3; exit }')
show "qemu id   ${qemu_id:--}"

# Debug symbols of qemu, by build id, so that perf names its functions.
qemu_syms=no
if [ -n "$PERF" ] && [ -n "$qemu_id" ]; then
	if nm "$qemu" 2>/dev/null | grep -q ' tb_gen_code'; then
		qemu_syms="yes (in the binary)"
	else
		dbg=$work/dl/debug/qemu.debug
		mkdir -p "$work/dl/debug"
		for host in debuginfod.ubuntu.com debuginfod.elfutils.org; do
			if curl -qfsSL --retry 3 --retry-delay 5 --max-time 600 -o "$dbg" \
				"https://$host/buildid/$qemu_id/debuginfo" >>"$art/logs/fetch.log" 2>&1 &&
				nm "$dbg" 2>/dev/null | grep -q ' tb_gen_code'; then
				dest=/usr/lib/debug/.build-id/$(echo "$qemu_id" | cut -c1-2)/$(echo "$qemu_id" | cut -c3-).debug
				if [ -e "$dest" ] || $SUDO install -D -m 0644 "$dbg" "$dest"; then
					[ -e "$dest" ] && qemu_syms="yes ($host)"
					debug_installed=$dest
				fi
				break
			fi
		done
		# A file that was there before this run stays.
		[ "$qemu_syms" != no ] || debug_installed=
	fi
fi
show "qemu syms $qemu_syms"
if [ "$qemu_mode" != ubuntu ] && [ "$qemu_syms" = no ] && [ -n "$PERF" ]; then
	fail "the qemu of the build has no symbol tb_gen_code"
fi

# Roots. -----------------------------------------------------------------
rv=$work/rv/root
x86=$work/x86/root.x86_64
$SUDO mkdir -p "$rv" "$work/x86" || skip "mkdir of the roots"
t0=$(now)
$SUDO tar --zstd --numeric-owner -xpf "$work/dl/rv/rootfs.tar.zst" -C "$rv" >>"$art/logs/extract.log" 2>&1 ||
	skip "extraction of the riscv64 rootfs"
$SUDO tar --zstd --numeric-owner -xpf "$work/dl/x86/bootstrap.tar.zst" -C "$work/x86" >>"$art/logs/extract.log" 2>&1 ||
	skip "extraction of the x86_64 bootstrap"
[ -x "$x86/usr/bin/pacman" ] && [ -x "$rv/usr/bin/pacman" ] || skip "no pacman in a root"
show "extract   $(secs "$t0" "$(now)") s"

# The static empty programs: exit at the first instruction, no loader.
hexbytes() { for h in "$@"; do printf "\\$(printf %03o "0x$h")"; done; }
elf_head() { # MACHINE FILESZ
	hexbytes 7f 45 4c 46 02 01 01 00 00 00 00 00 00 00 00 00 \
		02 00 "$1" 00 01 00 00 00 78 00 01 00 00 00 00 00 \
		40 00 00 00 00 00 00 00 00 00 00 00 00 00 00 00 \
		00 00 00 00 40 00 38 00 01 00 00 00 00 00 00 00 \
		01 00 00 00 05 00 00 00 00 00 00 00 00 00 00 00 \
		00 00 01 00 00 00 00 00 00 00 01 00 00 00 00 00 \
		"$2" 00 00 00 00 00 00 00 "$2" 00 00 00 00 00 00 00 \
		00 10 00 00 00 00 00 00
}
stage=$work/stage
mkdir -p "$stage"
# riscv64: li a0,CODE; li a7,93 (exit); ecall.
{ elf_head f3 84 && hexbytes 13 05 00 00 93 08 d0 05 73 00 00 00; } >"$stage/empty-rv"
{ elf_head f3 84 && hexbytes 13 05 70 00 93 08 d0 05 73 00 00 00; } >"$stage/exit7-rv"
# x86_64: mov eax,60 (exit); xor edi,edi; syscall.
{ elf_head 3e 81 && hexbytes b8 3c 00 00 00 31 ff 0f 05; } >"$stage/empty-x86"
chmod 0755 "$stage/empty-rv" "$stage/exit7-rv" "$stage/empty-x86"

# The scripts that run in a root.
cat >"$stage/setup.sh" <<'EOF'
set -eu
[ ! -f /podvm501/env ] || . /podvm501/env
conf=/etc/pacman.conf
sed -i -e 's/^CheckSpace/#CheckSpace/' -e 's/^DownloadUser/#DownloadUser/' "$conf"
grep -q '^DisableSandbox' "$conf" || sed -i 's/^\[options\]/[options]\nDisableSandbox/' "$conf"
if [ -f /podvm501/ca.crt ]; then
	mkdir -p /etc/ca-certificates/trust-source/anchors
	cp /podvm501/ca.crt /etc/ca-certificates/trust-source/anchors/podvm501.crt
	cat /podvm501/ca.crt >>/etc/ssl/certs/ca-certificates.crt
fi
pacman-key --init
pacman-key --populate archlinux
pacman -Syu --noconfirm --needed base-devel
gpgconf --homedir /etc/pacman.d/gnupg --kill all || true
EOF
cat >"$stage/versions.sh" <<'EOF'
uname -m
gcc --version | head -n 1
ld --version | head -n 1
make --version | head -n 1
pacman -Q gcc binutils glibc make bash
EOF
cat >"$stage/build.sh" <<'EOF'
set -eu
cd "$2"
case $1 in
configure) ./configure --prefix=/usr ;;
make) make -j"$3" ;;
check) eval "$CHECK" ;;
*) exit 64 ;;
esac
EOF
printf "CHECK='%s'\n" "$check_cmd" >"$stage/check"
sed -i "2r $stage/check" "$stage/build.sh"
# loop.sh N COMMAND...: run COMMAND once to warm the page cache, then N
# times; print the nanoseconds of the N runs.
cat >"$stage/loop.sh" <<'EOF'
n=$1
shift
"$@" >/dev/null 2>&1 || exit 3
i=0
t0=$(date +%s%N)
while [ "$i" -lt "$n" ]; do
	"$@" >/dev/null 2>&1 || exit 3
	i=$((i + 1))
done
t1=$(date +%s%N)
echo $((t1 - t0))
EOF
: >"$stage/env"
for v in HTTPS_PROXY https_proxy NO_PROXY no_proxy; do
	eval "val=\${$v:-}"
	[ -z "$val" ] || printf "export %s='%s'\n" "$v" "$val" >>"$stage/env"
done

prepare_root() { # ROOT EMPTY
	r=$1
	$SUDO mkdir -p "$r/podvm501" || return 1
	for f in setup.sh versions.sh build.sh env; do
		$SUDO install -m 0644 "$stage/$f" "$r/podvm501/$f" || return 1
	done
	$SUDO install -m 0755 "$stage/$2" "$r/podvm501/empty" || return 1
	[ -z "$ca" ] || $SUDO install -m 0644 "$ca" "$r/podvm501/ca.crt" || return 1
	# A symbolic link in the root can point at a file of the host: remove
	# it before the copy.
	$SUDO rm -f "$r/etc/resolv.conf" && $SUDO cp -L /etc/resolv.conf "$r/etc/resolv.conf" || return 1
	$SUDO mount -t proc proc "$r/proc" || return 1
	mounts="$r/proc $mounts"
	$SUDO mount --bind /dev "$r/dev" || return 1
	mounts="$r/dev $mounts"
}
[ ! -L "$x86/etc/pacman.d/mirrorlist" ] || skip "the mirror list of the x86_64 root is a link"
echo "Server = $x86_mirror" | $SUDO tee "$x86/etc/pacman.d/mirrorlist" >/dev/null || skip "mirror list"
prepare_root "$rv" empty-rv || skip "preparation of the riscv64 root"
prepare_root "$x86" empty-x86 || skip "preparation of the x86_64 root"

# binfmt_misc. -----------------------------------------------------------
bf=/proc/sys/fs/binfmt_misc
[ -e "$bf/register" ] || $SUDO mount -t binfmt_misc binfmt_misc "$bf" || skip "no binfmt_misc"
binfmt_entry=podvm501-$$
# The newest entry matches first, so this entry wins over a qemu-riscv64
# entry of the host; the interpreter is the qemu of this run.
printf '%s' ":$binfmt_entry:M::"'\x7fELF\x02\x01\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x02\x00\xf3\x00:\xff\xff\xff\xff\xff\xff\xff\x00\xff\xff\xff\xff\xff\xff\xff\xff\xfe\xff\xff\xff'":$qemu:F" |
	$SUDO tee "$bf/register" >/dev/null || {
	binfmt_entry=
	skip "registration of qemu-riscv64 with binfmt_misc"
}
show "binfmt    $binfmt_entry: $(tr '\n' ' ' <"$bf/$binfmt_entry")"
for e in "$bf"/*; do
	case $e in */register | */status | */$binfmt_entry) continue ;; esac
	if grep -q 'magic 7f454c460201010000000000000000000200f300' "$e" 2>/dev/null; then
		show "binfmt    other riscv64 entry: $(basename -- "$e"), $(head -n 1 "$e")"
	fi
done

in_root() { # LOG TIMEOUT ROOT SCRIPT ARGS...; $wrap is a prefix (no quotes)
	_log=$1 _t=$2 _r=$3 _s=$4
	shift 4
	# shellcheck disable=SC2086
	$SUDO timeout -k 30 "$_t" $wrap chroot "$_r" /usr/bin/env -i \
		PATH=/usr/local/sbin:/usr/local/bin:/usr/bin HOME=/root LC_ALL=C TERM=dumb \
		/usr/bin/bash "/podvm501/$_s" "$@" >>"$_log" 2>&1
}
wrap=

# Controls.
"$stage/exit7-rv"
rc=$?
[ "$rc" -eq 7 ] || skip "the riscv64 ELF through binfmt exited $rc, not 7"
show "control   static riscv64 ELF through binfmt: exit 7"
m_rv=$($SUDO chroot "$rv" /usr/bin/uname -m 2>&1)
m_x86=$($SUDO chroot "$x86" /usr/bin/uname -m 2>&1)
show "control   uname -m: riscv64 root '$m_rv', x86_64 root '$m_x86'"
[ "$m_rv" = riscv64 ] && [ "$m_x86" = x86_64 ] || skip "a root does not run its own architecture"

# Toolchains. -------------------------------------------------------------
for kind in x86 rv; do
	eval "r=\$$kind"
	t0=$(now)
	in_root "$art/logs/$kind-setup.log" "$t_setup" "$r" setup.sh
	rc=$?
	show "setup     $kind: pacman -Syu base-devel: $(secs "$t0" "$(now)") s, exit $rc"
	[ "$rc" -eq 0 ] || skip "the toolchain of the $kind root (logs/$kind-setup.log)"
	: >"$art/logs/$kind-versions.log"
	in_root "$art/logs/$kind-versions.log" 120 "$r" versions.sh
	while IFS= read -r l; do show "tools     $kind: $l"; done <"$art/logs/$kind-versions.log"
done

# Start-up. ---------------------------------------------------------------
loop() { # KEY LABEL N COMMAND...: sets ms_KEY (- on a failure)
	_key=$1 _label=$2 _n=$3
	shift 3
	eval "ms_$_key=-"
	ns=$($SUDO sh "$stage/loop.sh" "$_n" "$@" 2>>"$art/logs/startup.log")
	rc=$?
	if [ "$rc" -ne 0 ] || [ -z "$ns" ]; then
		show "startup   $_key $_label: FAILED (exit $rc)"
		return 1
	fi
	ms=$(awk -v ns="$ns" -v n="$_n" 'BEGIN { printf "%.3f", ns / n / 1e6 }')
	show "startup   $_key $_label: $_n runs, $ms ms each"
	eval "ms_$_key=$ms"
}
loop A "host, static x86_64 ELF" "$n_static" "$stage/empty-x86"
loop B "host, qemu-riscv64-static ELF (no binfmt)" "$n_static" "$qemu" "$stage/empty-rv"
loop C "host, static riscv64 ELF through binfmt" "$n_static" "$stage/empty-rv"
loop D "chroot x86_64, static ELF" "$n_static" chroot "$x86" /podvm501/empty
loop E "chroot riscv64, static ELF" "$n_static" chroot "$rv" /podvm501/empty
loop F "chroot x86_64, /usr/bin/true" "$n_true" chroot "$x86" /usr/bin/true
loop G "chroot riscv64, /usr/bin/true" "$n_true" chroot "$rv" /usr/bin/true
loop H "chroot x86_64, bash -c :" "$n_bash" chroot "$x86" /usr/bin/bash -c :
loop I "chroot riscv64, bash -c :" "$n_bash" chroot "$rv" /usr/bin/bash -c :
loop J "chroot x86_64, gcc --version" "$n_gcc" chroot "$x86" /usr/bin/gcc --version
loop K "chroot riscv64, gcc --version" "$n_gcc" chroot "$rv" /usr/bin/gcc --version
derive() { # LABEL A B: A - B in ms
	a=- b=-
	eval "a=\${ms_$2:--} b=\${ms_$3:--}"
	if [ "$a" = - ] || [ "$b" = - ]; then
		show "derived   $1: -"
	else
		show "derived   $1: $(awk -v a="$a" -v b="$b" 'BEGIN { printf "%.3f", a - b }') ms (estimate)"
	fi
}
derive "start-up of qemu before the first guest instruction (E - D)" E D
derive "guest dynamic loader and libc start under qemu (G - E)" G E
derive "native dynamic loader and libc start (F - D)" F D
derive "bash start, riscv64 over x86_64 (I - H)" I H
derive "gcc driver start, riscv64 over x86_64 (K - J)" K J
startup_ms=${ms_E:--}
[ "${ms_D:--}" = - ] || [ "$startup_ms" = - ] ||
	startup_ms=$(awk -v a="$ms_E" -v b="$ms_D" 'BEGIN { printf "%.3f", a - b }')

# Reports of one recording. ------------------------------------------------
tab=$(printf '\t')
report() { # NAME DATA
	_n=$1 _d=$2 _p=$art/perf/$1
	rep() { $SUDO "$PERF" report -i "$_d" --stdio -n -t "$tab" -g none "$@" 2>>"$art/logs/report.log"; }
	rep --no-children --sort pid,dso >"$_p.pid-dso.tsv"
	qdso=$(python3 -I "$lib/perf-buckets.py" qemu-dso "$_p.pid-dso.tsv")
	set -- --pid-dso "$_p.pid-dso.tsv"
	if [ -n "$qdso" ]; then
		rep --no-children --sort sym --dsos "$qdso" >"$_p.qemu-sym.tsv"
		set -- "$@" --qemu-sym "$_p.qemu-sym.tsv"
	fi
	rep --no-children --sort sym --dsos '[kernel.kallsyms]' >"$_p.kernel-sym.tsv"
	rep --children --sort sym --percent-limit 0.3 >"$_p.children.tsv"
	$SUDO "$PERF" report -i "$_d" --stdio -n -g none --no-children --sort dso,sym \
		--percent-limit 0.1 >"$_p.dso-sym.txt" 2>>"$art/logs/report.log"
	show "profile   $_n (perf report: perf/$_n.*)"
	python3 -I "$lib/perf-buckets.py" buckets "$@" --kernel-sym "$_p.kernel-sym.tsv" \
		--children "$_p.children.tsv" >"$_p.buckets.txt" 2>>"$art/logs/report.log"
	rc=$?
	sed 's/^/  /' "$_p.buckets.txt" | tee -a "$out"
	[ "$rc" -eq 0 ] || show "NOTE: perf-buckets.py exited $rc for $_n"
}

# The start-up of qemu, as a profile: what does an exec cost inside qemu?
if [ -n "$PERF" ]; then
	data=$work/perf/startup.data
	mkdir -p "$work/perf"
	$SUDO "$PERF" record -q -a -g -F "$freq" -e "$sample_event" -o "$data" -- \
		sh "$stage/loop.sh" "$((n_static * 5))" chroot "$rv" /podvm501/empty \
		>>"$art/logs/startup.log" 2>&1
	rc=$?
	if [ "$rc" -eq 0 ]; then
		report startup-static-rv "$data"
	else
		show "NOTE: perf record of the start-up loop exited $rc"
	fi
	$SUDO rm -f "$data"
fi

# Builds. ----------------------------------------------------------------
build() { # KIND RUN MODE
	_kind=$1 _run=$2 _mode=$3
	eval "r=\$$_kind"
	d=/podvm501/b$_run
	$SUDO rm -rf -- "$r$d" && $SUDO mkdir -p "$r$d" &&
		$SUDO tar -xzf "$work/dl/src/src.tar.gz" -C "$r$d" || {
		fail "$_kind run $_run: extraction of the source"
		return 1
	}
	for phase in $phases; do
		[ "$scale" = full ] || [ "$phase" != make ] || continue
		wrap=
		tag=$_kind-run$_run-$phase
		case $_mode in
		stat)
			if [ "$exec_tp" = no ] && command -v strace >/dev/null 2>&1; then
				wrap="strace -f -qq -c -e trace=execve,execveat -o $art/perf/$tag.strace"
			else
				wrap="$PERF stat -a -x, -o $art/perf/$tag.stat -e $events --"
			fi
			;;
		record)
			mkdir -p "$work/perf"
			wrap="$PERF record -q -a -g -F $freq -e $sample_event -o $work/perf/$tag.data --"
			;;
		esac
		t0=$(now)
		in_root "$art/logs/$tag.log" "$t_phase" "$r" build.sh "$phase" "$d/$src_dir" "$jobs"
		rc=$?
		t=$(secs "$t0" "$(now)")
		wrap=
		show "build     $_kind run $_run ($_mode) $phase: $t s, exit $rc"
		eval "t_${_kind}_${_run}_$phase=$t"
		if [ "$rc" -ne 0 ]; then
			fail "$_kind run $_run $phase exited $rc (logs/$tag.log)"
			return 1
		fi
		if [ "$_mode" = stat ] && [ -f "$art/perf/$tag.stat" ]; then
			awk -F, -v t="$tag" '!/^#/ && NF > 3 && $3 != "" { printf "counts    %s %s %s %s\n", t, $3, $1, $2 }' \
				"$art/perf/$tag.stat" | tee -a "$out"
			n=$(awk -F, '$3 == "sched:sched_process_exec" { print $1 }' "$art/perf/$tag.stat")
			eval "x_${_kind}_$phase=\${n:--}"
		elif [ "$_mode" = stat ] && [ -f "$art/perf/$tag.strace" ]; then
			n=$(awk '$NF == "execve" { e = ($5 ~ /^[0-9]+$/) ? $5 : 0; print $4 - e }' "$art/perf/$tag.strace")
			show "counts    $tag execve (strace, calls - errors) ${n:--}; the time ran under strace"
			eval "x_${_kind}_$phase=\${n:--}"
		fi
		if [ "$_mode" = record ]; then
			report "$tag" "$work/perf/$tag.data"
			$SUDO rm -f "$work/perf/$tag.data"
		fi
	done
	if [ "$scale" = full ]; then
		: >"$art/logs/$_kind-run$_run-check.log"
		if in_root "$art/logs/$_kind-run$_run-check.log" 300 "$r" build.sh check "$d/$src_dir"; then
			show "check     $_kind run $_run: $(head -n 1 "$art/logs/$_kind-run$_run-check.log")"
		else
			fail "$_kind run $_run: the built program did not run (logs/$_kind-run$_run-check.log)"
			return 1
		fi
	fi
	$SUDO rm -rf -- "$r$d"
}
# The profile runs first: a run that the time limit of the job ends loses
# the plain timing, not the profile.
for run in $runs; do
	mode=plain
	if [ "$scale" = full ]; then
		[ "$run" != 1 ] || [ -z "$PERF" ] || mode=record
		[ "$run" != 2 ] || [ -z "$PERF$(command -v strace)" ] || mode=stat
	fi
	build rv "$run" "$mode" || break
	build x86 "$run" "$mode" || break
done

# Summary. ----------------------------------------------------------------
show "summary   wall seconds by phase; ratio = riscv64 / x86_64 (run 1 perf record, run 2 perf stat, run 3 no observer)"
for phase in $phases; do
	[ "$scale" = full ] || [ "$phase" != make ] || continue
	for run in $runs; do
		a=- b=-
		eval "a=\${t_rv_${run}_$phase:--} b=\${t_x86_${run}_$phase:--}"
		ratio=-
		[ "$a" = - ] || [ "$b" = - ] || ratio=$(awk -v a="$a" -v b="$b" 'BEGIN { if (b > 0) printf "%.1f", a / b; else print "-" }')
		show "summary   $phase run $run: riscv64 $a s, x86_64 $b s, ratio $ratio"
	done
	xr=- xx=-
	eval "xr=\${x_rv_$phase:--} xx=\${x_x86_$phase:--}"
	show "summary   $phase execs (system-wide, run 2): riscv64 $xr, x86_64 $xx"
	if [ "$xr" != - ] && [ "$startup_ms" != - ]; then
		show "summary   $phase start-up of qemu: $xr execs x $startup_ms ms = $(awk -v n="$xr" -v m="$startup_ms" 'BEGIN { printf "%.1f", n * m / 1000 }') CPU s (estimate: the start-up of the static ELF only)"
	fi
done
if [ -z "$PERF" ] && [ "$scale" = full ] && [ "$result" -eq 0 ]; then
	show "SKIP: no usable perf: the profile did not run"
	result=2
fi
exit "$result"
