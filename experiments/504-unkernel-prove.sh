#!/bin/sh
# SPDX-License-Identifier: 0BSD
#
# The Prove of T-2120 (TODO/machine.md): is `podvm run --podvm-tier=unkernel`
# of a 17-file C build at least as fast as qemu-user on the same host, and
# is its fork storm at least 10 times faster?
#
# Two arms run the same arm64 image through podvm, interleaved:
#   unkernel  --podvm-tier=unkernel (the pinned podos bundle, kw.cache=build,
#             guest ASLR off: the defaults), a warm VM of 4 vCPUs, 2048 MiB;
#   qemu      --podvm-tier=emulate --platform linux/arm64: the static
#             qemu-aarch64 11.1.3 of static-pkgs (the pin of pod-services
#             static-pkgs-qemu-user) on the native-static rung.
# The image: Alpine 3.21.3 arm64 with build-base, zlib-dev and openssl-dev,
# and /src: 17 C files (15 modules, main.c and test.c; each module uses
# zlib and OpenSSL, as the PoC unkernel-cross v0.2.0 describes its build)
# and a Makefile. The workloads:
#   build17  `make -j4` of the 17 files at -O2 and the test (./t);
#   storm    200 `sh -c` with a test and `uname`.
# Each figure is the difference of /proc/uptime inside the payload (the
# guest's in unkernel, the host's under qemu-user), and the wall time of
# the whole `podvm run` on the host. A warm-up run of each arm comes first
# and does not count.
#
# Run it with no other build on the host, under the lock of the builds:
#   flock /tmp/podvm-cargo.lock sh experiments/504-unkernel-prove.sh
#
# Inputs (environment):
#   PODVM_504_PODVM    the podvm binary (default
#                      target/x86_64-unknown-linux-musl/release/podvm)
#   PODVM_504_RUNNER   unkernel-oci (default tools/unkernel-oci/bin/
#                      unkernel-oci, with its node_modules)
#   PODVM_504_ROUNDS   the interleaved rounds (default 3; 1 to 9)
#   PODVM_504_WORK     the work directory (default .work/podvm-504)
#   PODVM_504_OUT      the result file
#                      (default experiments/results/unkernel-prove.txt)
#
# podvm fetches the static Node.js and the kernel bundle itself. The root
# of the image gets its packages from the guest (apk over http, through
# the network of the VM) in a first boot of the runner.
#
# Exit 0: each run passed and both clauses hold (build17: the unkernel
# median at most the qemu median; storm: the qemu median at least 10 times
# the unkernel median, both by the time inside the payload). 1: a run
# failed or a clause does not hold. 2: the host cannot run the
# measurement.
set -u

root=$(CDPATH='' cd -- "$(dirname -- "$0")/.." && pwd)
podvm=${PODVM_504_PODVM:-$root/target/x86_64-unknown-linux-musl/release/podvm}
runner=${PODVM_504_RUNNER:-$root/tools/unkernel-oci/bin/unkernel-oci}
rounds=${PODVM_504_ROUNDS:-3}
work=${PODVM_504_WORK:-$root/.work/podvm-504}
out=${PODVM_504_OUT:-$root/experiments/results/unkernel-prove.txt}
export LC_ALL=C

mini_url=https://dl-cdn.alpinelinux.org/alpine/v3.21/releases/aarch64/alpine-minirootfs-3.21.3-aarch64.tar.gz
mini_sha=ead8a4b37867bd19e7417dd078748e2312c0aea364403d96758d63ea8ff261ea
qemu_url=https://github.com/PodUtils/static-pkgs/releases/download/qemu-11.1.3.1/qemu-aarch64-11.1.3.1-linux-amd64.tar.gz
qemu_sha=61c01215d929df85dc56c881025373c7014ff40933202be645b43aaf2201d561
qemu_bin_sha=7ea3e97e882705c5865d30ff86354a3933abbec458b10206fe5764f17a469684
image=podvm-504/build17:1

case $rounds in *[!0-9]* | '') echo "504: PODVM_504_ROUNDS must be a number" >&2 && exit 2 ;; esac
[ "$rounds" -ge 1 ] && [ "$rounds" -le 9 ] || { echo "504: PODVM_504_ROUNDS must be 1 to 9" >&2 && exit 2; }
[ -x "$podvm" ] || { echo "504: no podvm $podvm" >&2 && exit 2; }
[ -x "$runner" ] || { echo "504: no runner $runner" >&2 && exit 2; }
[ "$(uname -m)" = x86_64 ] || { echo "504: the pins are for an x86_64 host" >&2 && exit 2; }
mkdir -p "$work/bin" "$(dirname -- "$out")" || exit 2
: >"$out" || exit 2
show() { printf '%s\n' "$*" | tee -a "$out"; }
result=0
fail() { show "FAIL: $*" && result=1; }
sha() { sha256sum <"$1" | cut -d' ' -f1; }

# fetch URL SHA DEST: a pinned file, kept where its digest matches.
fetch() {
	if [ -f "$3" ] && [ "$(sha "$3")" = "$2" ]; then return 0; fi
	timeout 600 curl -fsSL -o "$3.part" "$1" || { echo "504: fetch $1 failed" >&2 && exit 2; }
	got=$(sha "$3.part")
	[ "$got" = "$2" ] || { rm -f "$3.part" && echo "504: $1 has SHA-256 $got, not $2" >&2 && exit 2; }
	mv "$3.part" "$3"
}
fetch "$mini_url" "$mini_sha" "$work/minirootfs.tar.gz"
fetch "$qemu_url" "$qemu_sha" "$work/qemu.tar.gz"
if [ ! -x "$work/bin/qemu-aarch64-static" ] || [ "$(sha "$work/bin/qemu-aarch64-static")" != "$qemu_bin_sha" ]; then
	tar xzf "$work/qemu.tar.gz" -C "$work" ./bin/qemu-aarch64 || exit 2
	mv "$work/bin/qemu-aarch64" "$work/bin/qemu-aarch64-static" || exit 2
	[ "$(sha "$work/bin/qemu-aarch64-static")" = "$qemu_bin_sha" ] || { echo "504: qemu-aarch64 is not the pin" >&2 && exit 2; }
fi

# The sources: 15 modules, main.c and test.c.
src=$work/src
gen() {
	rm -rf "$src" && mkdir -p "$src" || exit 2
	cat >"$src/common.h" <<'EOF'
#ifndef COMMON_H
#define COMMON_H
#include <stddef.h>
#define NMOD 15
typedef unsigned long (*run_fn)(unsigned seed);
EOF
	i=1
	while [ "$i" -le 15 ]; do
		echo "unsigned long mod${i}_run(unsigned seed);" >>"$src/common.h"
		sed "s/@I@/$i/g" >"$src/m$i.c" <<'EOF'
#include "common.h"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <zlib.h>
#include <openssl/evp.h>
#include <openssl/sha.h>

typedef struct { unsigned k; double v; char name[24]; } rec;

static unsigned mix(unsigned x) {
	x ^= x >> 16; x *= 0x7feb352du + @I@u; x ^= x >> 15; x *= 0x846ca68bu; x ^= x >> 16;
	return x;
}
#define F(n) static unsigned f##n(unsigned x) { \
	for (int j = 0; j < (n) + 3; j++) { x = mix(x + (unsigned)j * (n)); if (x & 1) x ^= 0x9e3779b9u; else x = (x << 3) | (x >> 29); } \
	return x; }
F(1) F(2) F(3) F(4) F(5) F(6) F(7) F(8) F(9) F(10) F(11) F(12)
F(13) F(14) F(15) F(16) F(17) F(18) F(19) F(20) F(21) F(22) F(23) F(24)
static unsigned (*const fs[])(unsigned) = { f1, f2, f3, f4, f5, f6, f7, f8, f9, f10, f11, f12,
	f13, f14, f15, f16, f17, f18, f19, f20, f21, f22, f23, f24 };

static int cmp(const void *a, const void *b) {
	const rec *x = a, *y = b;
	if (x->k != y->k) return x->k < y->k ? -1 : 1;
	return x->v < y->v ? -1 : x->v > y->v;
}

struct ent { unsigned key; unsigned val; struct ent *next; };
static unsigned table_sum(const rec *r, size_t n) {
	struct ent *slots[257] = { 0 }, *pool = calloc(n, sizeof *pool);
	unsigned s = 0;
	if (!pool) return 0;
	for (size_t i = 0; i < n; i++) {
		unsigned h = r[i].k % 257;
		pool[i] = (struct ent){ r[i].k, (unsigned)i, slots[h] };
		slots[h] = &pool[i];
	}
	for (size_t i = 0; i < n; i += 3)
		for (struct ent *e = slots[r[i].k % 257]; e; e = e->next)
			if (e->key == r[i].k) { s += e->val; break; }
	free(pool);
	return s;
}

unsigned long mod@I@_run(unsigned seed) {
	enum { N = 4000 };
	rec *r = malloc(N * sizeof *r);
	unsigned char buf[8192], packed[9000], back[8192], md[SHA256_DIGEST_LENGTH];
	unsigned long sum = 0;
	if (!r) return 0;
	for (int i = 0; i < N; i++) {
		unsigned x = fs[i % 24](seed + (unsigned)i);
		r[i].k = x % 1000; r[i].v = (double)(x >> 8) / 3.0;
		snprintf(r[i].name, sizeof r[i].name, "m@I@-%u", x % 99991);
	}
	qsort(r, N, sizeof *r, cmp);
	sum += table_sum(r, N);
	for (size_t i = 0; i < sizeof buf; i++) buf[i] = (unsigned char)(r[i % N].name[i % 8] ^ (i * @I@));
	uLongf plen = sizeof packed, blen = sizeof back;
	if (compress2(packed, &plen, buf, sizeof buf, 6) != Z_OK) { free(r); return 0; }
	if (uncompress(back, &blen, packed, plen) != Z_OK || blen != sizeof buf || memcmp(buf, back, blen)) { free(r); return 0; }
	sum += crc32(0L, packed, (uInt)plen);
	EVP_MD_CTX *ctx = EVP_MD_CTX_new();
	unsigned mdlen = 0;
	if (!ctx || !EVP_DigestInit_ex(ctx, EVP_sha256(), NULL) || !EVP_DigestUpdate(ctx, buf, sizeof buf) ||
	    !EVP_DigestFinal_ex(ctx, md, &mdlen)) { EVP_MD_CTX_free(ctx); free(r); return 0; }
	EVP_MD_CTX_free(ctx);
	for (unsigned i = 0; i < mdlen; i++) sum = sum * 31 + md[i];
	free(r);
	return sum ? sum : 1;
}
EOF
		i=$((i + 1))
	done
	echo "#endif" >>"$src/common.h"
	{
		echo '#include "common.h"'
		echo '#include <stdio.h>'
		printf 'static const run_fn runs[NMOD] = {'
		i=1
		while [ "$i" -le 15 ]; do printf ' mod%s_run,' "$i" && i=$((i + 1)); done
		echo ' };'
		cat <<'EOF'
int main(void) {
	unsigned long s = 0;
	for (int i = 0; i < NMOD; i++) s = s * 1000003u + runs[i](7u + (unsigned)i);
	printf("%lx\n", s);
	return 0;
}
EOF
	} >"$src/main.c"
	{
		echo '#include "common.h"'
		echo '#include <stdio.h>'
		printf 'static const run_fn runs[NMOD] = {'
		i=1
		while [ "$i" -le 15 ]; do printf ' mod%s_run,' "$i" && i=$((i + 1)); done
		echo ' };'
		cat <<'EOF'
int main(void) {
	for (int i = 0; i < NMOD; i++) {
		unsigned long a = runs[i](11u), b = runs[i](11u);
		if (!a || a != b) { printf("FAIL module %d\n", i + 1); return 1; }
	}
	puts("test ok");
	return 0;
}
EOF
	} >"$src/test.c"
	cat >"$src/Makefile" <<'EOF'
CFLAGS = -O2 -Wall
MODS = m1.o m2.o m3.o m4.o m5.o m6.o m7.o m8.o m9.o m10.o m11.o m12.o m13.o m14.o m15.o
all: app t
app: main.o $(MODS)
	$(CC) -o $@ main.o $(MODS) -lz -lcrypto
t: test.o $(MODS)
	$(CC) -o $@ test.o $(MODS) -lz -lcrypto
%.o: %.c common.h
	$(CC) $(CFLAGS) -c $<
clean:
	rm -f *.o app t
EOF
}
gen
[ "$(ls "$src"/*.c | wc -l)" -eq 17 ] || { echo "504: the generator did not give 17 C files" >&2 && exit 2; }

# The root of the image: the minirootfs, its packages from a first boot of
# the runner, and /src.
rootfs=$work/oci/rootfs
if [ ! -x "$rootfs/usr/bin/gcc" ] || [ ! -f "$rootfs/usr/include/openssl/evp.h" ] || [ ! -f "$rootfs/usr/include/zlib.h" ]; then
	rm -rf "$work/oci" && mkdir -p "$rootfs" "$work/state" || exit 2
	tar xzf "$work/minirootfs.tar.gz" -C "$rootfs" || exit 2
	node=$("$podvm" version >/dev/null 2>&1; ls -d "$HOME"/.local/share/podvm/tools/node/*/bin/node 2>/dev/null | head -1)
	[ -n "${UNKERNEL_NODE:-$node}" ] || { echo "504: no static node yet: run one podvm run --podvm-tier=unkernel first" >&2 && exit 2; }
	# The store keeps each file of the release in its own directory
	# (crates/podvm/src/unkernel/bundle.rs): tools/podos-unkernel/RELEASE-DIGEST/FILE.
	kwasm=$(ls "$HOME"/.local/share/podvm/tools/podos-unkernel/*/unkernel.wasm 2>/dev/null | head -1)
	kdistro=$(ls "$HOME"/.local/share/podvm/tools/podos-unkernel/*/alpine.erofs 2>/dev/null | head -1)
	[ -n "$kwasm" ] && [ -n "$kdistro" ] || { echo "504: no kernel bundle yet: run one podvm run --podvm-tier=unkernel first" >&2 && exit 2; }
	"${UNKERNEL_NODE:-$node}" -e 'process.stdout.write(JSON.stringify({ociVersion:"1.0.2",process:{terminal:false,user:{uid:0,gid:0},args:["/bin/sh","-c",process.argv[1]],env:["PATH=/usr/sbin:/usr/bin:/sbin:/bin","HOME=/root"],cwd:"/"},root:{path:"rootfs"},hostname:"t",mounts:[]}))' \
		"sed -i 's/https:/http:/' /etc/apk/repositories && apk add --no-progress build-base zlib-dev openssl-dev >/dev/null && gcc --version | head -1" >"$work/oci/config.json" || exit 2
	UNKERNEL_NODE=${UNKERNEL_NODE:-$node} UNKERNEL_OCI_NO_DAEMON=1 XDG_CACHE_HOME=$work/cache \
		UNKERNEL_KERNEL_WASM=$kwasm UNKERNEL_OCI_DISTRO=$kdistro \
		UNKERNEL_OCI_CPUS=2 UNKERNEL_OCI_MEM=2048 \
		timeout 3600 "$runner" --root="$work/state" run --bundle="$work/oci" "podvm-504-setup-$$" >"$work/setup.log" 2>&1 ||
		{ echo "504: apk add in the guest failed: $(tail -3 "$work/setup.log")" >&2 && exit 2; }
fi
rm -rf "$rootfs/src" && cp -r "$src" "$rootfs/src" || exit 2

# The image: an OCI layout tarball of one layer, linux/arm64, for `podvm load`.
python3 -I - "$rootfs" "$work/image.tar" "$image" <<'EOF' || { echo "504: the image tarball failed" >&2 && exit 2; }
import hashlib, io, json, os, sys, tarfile
rootfs, dest, ref = sys.argv[1:4]
def blob(t, data):
    d = hashlib.sha256(data).hexdigest()
    info = tarfile.TarInfo(f"blobs/sha256/{d}"); info.size = len(data); info.mode = 0o644
    t.addfile(info, io.BytesIO(data))
    return {"digest": f"sha256:{d}", "size": len(data)}
layer = io.BytesIO()
with tarfile.open(fileobj=layer, mode="w", format=tarfile.PAX_FORMAT) as lt:
    for dirpath, dirs, files in os.walk(rootfs):
        dirs.sort()
        for name in sorted(dirs) + sorted(files):
            p = os.path.join(dirpath, name)
            info = lt.gettarinfo(p, os.path.relpath(p, rootfs))
            info.uid = info.gid = 0; info.uname = info.gname = "root"
            if info.isreg():
                with open(p, "rb") as f: lt.addfile(info, f)
            else:
                lt.addfile(info)
layer = layer.getvalue()
with tarfile.open(dest, "w") as t:
    l = blob(t, layer)
    cfg = json.dumps({"architecture": "arm64", "os": "linux",
        "config": {"Env": ["PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin"], "Cmd": ["/bin/sh"], "WorkingDir": "/src"},
        "rootfs": {"type": "layers", "diff_ids": [l["digest"]]}, "history": [{"created_by": "experiments/504"}]}).encode()
    c = blob(t, cfg)
    man = json.dumps({"schemaVersion": 2, "mediaType": "application/vnd.oci.image.manifest.v1+json",
        "config": {"mediaType": "application/vnd.oci.image.config.v1+json", **c},
        "layers": [{"mediaType": "application/vnd.oci.image.layer.v1.tar", **l}]}).encode()
    m = blob(t, man)
    idx = json.dumps({"schemaVersion": 2, "manifests": [{"mediaType": "application/vnd.oci.image.manifest.v1+json", **m,
        "platform": {"architecture": "arm64", "os": "linux"},
        "annotations": {"org.opencontainers.image.ref.name": ref}}]}).encode()
    for name, data in (("oci-layout", b'{"imageLayoutVersion":"1.0.0"}'), ("index.json", idx)):
        info = tarfile.TarInfo(name); info.size = len(data); info.mode = 0o644
        t.addfile(info, io.BytesIO(data))
EOF
"$podvm" load -i "$work/image.tar" >"$work/load.log" 2>&1 || { echo "504: podvm load failed: $(tail -2 "$work/load.log")" >&2 && exit 2; }

up='cut -d" " -f1 /proc/uptime'
build17="cd /src && make -s clean && a=\$($up) && make -s -j4 >/dev/null && ./t && b=\$($up) && echo T build17 \$(awk \"BEGIN{print \$b-\$a}\")"
storm="a=\$($up); i=0; while [ \$i -lt 200 ]; do sh -c 'test -d / && uname >/dev/null' || exit 9; i=\$((i+1)); done; b=\$($up); echo T storm \$(awk \"BEGIN{print \$b-\$a}\")"

# arm NAME SCRIPT LOG: one podvm run of the arm; prints the wall seconds.
arm() {
	case $1 in
	unkernel) set -- "$1" "$2" "$3" --podvm-tier=unkernel --podvm-cpus 4 ;;
	qemu) set -- "$1" "$2" "$3" --podvm-tier=emulate --platform linux/arm64 ;;
	esac
	name=$1 script=$2 log=$3
	shift 3
	a=$(date +%s.%N)
	PATH=$work/bin:$(dirname -- "$runner"):$PATH timeout 3600 "$podvm" run --rm "$@" "$image" sh -c "$script" >"$log" 2>&1
	rc=$?
	b=$(date +%s.%N)
	echo "$rc $(awk -v a="$a" -v b="$b" 'BEGIN{printf "%.2f", b-a}')"
}

show "504: the Prove of T-2120, unkernel against qemu-user through podvm"
show "UTC $(date -u +%Y-%m-%dT%H:%M:%SZ); host $(uname -m) $(nproc) CPUs, $(awk '/MemTotal/ {print int($2/1024) " MiB"}' /proc/meminfo); rounds $rounds"
show "podvm $("$podvm" version 2>/dev/null | head -1); tree $(cd "$root" && git describe --always --dirty 2>/dev/null || echo -); qemu-aarch64 11.1.3 (static-pkgs qemu-11.1.3.1)"
show "image: Alpine 3.21.3 arm64, $(grep -a '^gcc' "$work/setup.log" 2>/dev/null || echo 'packages of an earlier run'), 17 C files with zlib and OpenSSL"
show "unkernel: warm VM, 4 vCPUs, 2048 MiB, kw.cache=build, guest ASLR off (the defaults of the tier)"
show "workload arm round load inside_s wall_s"
for w in build17 storm; do
	eval "script=\$$w"
	for a in unkernel qemu; do
		r=$(arm "$a" "$script" "$work/warm-$w-$a.log")
		[ "${r%% *}" -eq 0 ] || fail "warm-up $w $a exited ${r%% *}: $(tail -2 "$work/warm-$w-$a.log" | tr '\n' ' ')"
	done
done
i=1
while [ "$i" -le "$rounds" ]; do
	for w in build17 storm; do
		eval "script=\$$w"
		for a in unkernel qemu; do
			log=$work/$w-$a-$i.log
			r=$(arm "$a" "$script" "$log")
			load=$(cut -d' ' -f1 /proc/loadavg)
			[ "${r%% *}" -eq 0 ] || fail "$w $a round $i exited ${r%% *}: $(tail -2 "$log" | tr '\n' ' ')"
			[ "$w" = storm ] || grep -aqx 'test ok' "$log" || fail "$w $a round $i: no 'test ok'"
			secs=$(grep -a "^T $w " "$log" | cut -d' ' -f3)
			show "$w $a $i $load ${secs:--} ${r#* }"
		done
	done
	i=$((i + 1))
done

# median WORKLOAD ARM COLUMN
median() { awk -v w="$1" -v a="$2" -v c="$3" '$1 == w && $2 == a {print $c}' "$out" | grep -v '^-$' | sort -n | awk '{v[NR]=$1} END {if (NR) print (NR % 2 ? v[(NR+1)/2] : (v[NR/2]+v[NR/2+1])/2); else print "-"}'; }
for w in build17 storm; do
	u=$(median "$w" unkernel 5) q=$(median "$w" qemu 5) uw=$(median "$w" unkernel 6) qw=$(median "$w" qemu 6)
	show "median $w: unkernel $u s, qemu-user $q s, ratio qemu/unkernel $(awk -v u="$u" -v q="$q" 'BEGIN { if (u > 0) printf "%.2f", q / u; else print "-" }'); wall: unkernel $uw s, qemu-user $qw s"
done
u=$(median build17 unkernel 5) q=$(median build17 qemu 5)
[ "$u" != - ] && [ "$q" != - ] && awk -v u="$u" -v q="$q" 'BEGIN { exit !(u <= q) }' && show "clause build17: holds" || fail "clause build17: unkernel $u s is not at most qemu-user $q s"
u=$(median storm unkernel 5) q=$(median storm qemu 5)
[ "$u" != - ] && [ "$q" != - ] && awk -v u="$u" -v q="$q" 'BEGIN { exit !(q >= 10 * u) }' && show "clause storm: holds" || fail "clause storm: qemu-user $q s is not 10 times unkernel $u s"
show "result $result"
exit "$result"
