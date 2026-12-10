//! TODO/cli.md T-2292 (PodUtils/podvm#805): the flags of `run` and the
//! tiers that take each one, as DATA.
//!
//! ⭐ One source. `run --help` prints one line of each record, `run --help
//! --long` (and the manual) prints its whole text, and `system info --format
//! '{{json .Flags}}'` prints its tiers. Before, the help was 355 lines of
//! prose in which the tier of a flag stood in the middle of a sentence, and
//! the prose and the code disagreed.
//!
//! ⛔ Each record names a flag row of `run` in [`super::TABLE`] (its `flag`
//! field, as is), and each such row that podvm serves has a record: the unit
//! test `run::flags_tests` holds both directions. The same test parses an
//! example of each record on each tier and runs the refusal checks of that
//! tier: a cell `r` must be a refusal of the code, and a cell that is not
//! `r` must not be one.
//!
//! The text is one string, not an array of structures: a position-independent
//! binary carries a relocation for each pointer of a static table, and the
//! binary has a size ceiling (`docs/decisions.md`, C37).
//!
//! One record is one line: `FLAG \t VALUE \t TIERS \t SUMMARY \t TEXT`.
//! TIERS has one letter for each name of [`TIERS`], in that order: `n` the
//! tier serves the flag, `d` it takes the flag and serves less of it (TEXT
//! says what), `r` a run on the tier with the flag ends with a refusal by
//! name (exit 125). SUMMARY is the line of `run --help`; TEXT is the rest of
//! `run --help --long`.

/// The tiers of a record, in the order of its letters. The first three are
/// the rungs that the ladder selects; `pvm` is the machine tier on another
/// kernel, and `emulate` the userland rung under qemu-user.
pub const TIERS: [&str; 8] = [
    "namespace",
    "chroot",
    "userland",
    "syscall",
    "machine",
    "runsc",
    "incus",
    "unkernel",
];

/// What a tier does with a flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Support {
    Native,
    Degraded,
    Refused,
}

impl Support {
    fn of(c: u8) -> Support {
        match c {
            b'n' => Support::Native,
            b'd' => Support::Degraded,
            _ => Support::Refused,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Support::Native => "native",
            Support::Degraded => "degraded",
            Support::Refused => "refused",
        }
    }
}

/// One record of [`FLAGS`].
#[derive(Debug, Clone, Copy)]
pub struct Flag<'a> {
    /// The `flag` of the row of `run` in the parity table.
    pub flag: &'a str,
    /// The value of the flag in the help (`K=V`), or empty.
    pub value: &'a str,
    tiers: &'a [u8],
    pub summary: &'a str,
    pub text: &'a str,
}

impl Flag<'_> {
    /// What the tier of index `i` of [`TIERS`] does with the flag.
    pub fn tier(&self, i: usize) -> Support {
        Support::of(self.tiers.get(i).copied().unwrap_or(b'r'))
    }

    /// The head of the line of the help: the flag and its value.
    pub fn head(&self) -> String {
        let sep = match self.value.as_bytes().first() {
            None | Some(b'=') => "",
            Some(_) => " ",
        };
        [self.flag, sep, self.value].concat()
    }
}

/// Each record of [`FLAGS`], in its order. A malformed line (the unit test
/// holds that there is none) is left out, not shown wrong.
pub fn flags() -> Vec<Flag<'static>> {
    let mut out = Vec::new();
    for l in FLAGS.lines() {
        let f: Vec<&str> = l.split('\t').collect();
        if let [flag, value, tiers, summary, text] = f[..]
            && tiers.len() == TIERS.len()
        {
            let tiers = tiers.as_bytes();
            out.push(Flag {
                flag,
                value,
                tiers,
                summary,
                text,
            });
        }
    }
    out
}

/// The refusal of `f`: the tiers that refuse it, or `None`.
pub fn refusal(f: &Flag) -> Option<String> {
    let mut no = String::from("refused by name (exit 125) on ");
    let start = no.len();
    for (i, t) in TIERS.iter().enumerate() {
        if f.tier(i) == Support::Refused {
            no.push_str(if no.len() > start { ", " } else { "" });
            no.push_str(t);
        }
    }
    (no.len() > start).then_some(no)
}

/// `system info --format '{{json .Flags}}'`: one object for each record,
/// with `flag`, `value`, `summary`, `tiers` and `refusal`.
pub fn json() -> String {
    let q = |s: &str| serde_json::to_string(s).unwrap_or_default();
    let mut out = String::from("[");
    for f in flags() {
        out.push_str(if out.len() > 1 { "," } else { "" });
        for (k, v) in [
            ("{\"flag\":", f.flag),
            (",\"value\":", f.value),
            (",\"summary\":", f.summary),
        ] {
            out.push_str(k);
            out.push_str(&q(v));
        }
        out.push_str(",\"tiers\":{");
        for (i, t) in TIERS.iter().enumerate() {
            for p in [
                if i > 0 { ",\"" } else { "\"" },
                t,
                "\":\"",
                f.tier(i).word(),
                "\"",
            ] {
                out.push_str(p);
            }
        }
        out.push_str("},\"refusal\":");
        out.push_str(&refusal(&f).map_or_else(|| "null".to_string(), |r| q(&r)));
        out.push('}');
    }
    out.push(']');
    out
}

#[rustfmt::skip]
pub const FLAGS: &str = "\
--help\t\tnnnnnnnn\tprint this usage and exit 0\t`--help --long` prints the whole text of each \
flag, and `--help --podvm-tier T` only the flags that the tier T takes. -h is --hostname here, \
as in docker's run and create\n\
-d, --detach\t\tnndnnrnr\tprint the id, do not wait\tstart the container and print its id. The userland rung \
holds it on the loader family only; runsc and unkernel serve a foreground run only\n\
--name\tNAME\tnnnnndnd\ta name for the container\tRefused if one already has it. A foreground \
run leaves a record under it: `ps -a` lists it as Exited and `logs` reads its output \
(TODO/supervise.md T-1421). `container prune` removes each exited record and its tree (T-1848). \
The runsc and unkernel tiers make no record\n\
--rm\t\tnnnnnnnn\tremove the container when it exits\tThe record of the container and its \
tree go. The extracted rootfs of the image stays in the store for the next run of the image, as \
docker keeps an image; `rmi` or `image prune` removes it (TODO/image.md T-1322, TODO/cli.md \
T-2087)\n\
-e, --env\tK=V\tnnnnnnnn\tset an environment variable\tRepeatable; a later one wins. The \
container record keeps each value under the store root (mode 0700): pass a secret in a file, \
not here (TODO/supervise.md T-1715)\n\
--env-file\tF\tnnnnnnnn\tread KEY=VALUE lines from F\tRepeatable; entries load at the \
flag's position, so a later -e wins over the file; a value keeps its quotes and its trailing \
space; a name with white space (`export I=9`, `FOO BAR=2`) or a digit first is refused with the \
line number (TODO/cli.md T-0801, T-1828, T-2108). F is any readable path but a directory: \
`<(...)` too (T-2250)\n\
--env-file0\tF\tnnnnnnnn\tas --env-file, a NUL after each entry\tas `env -0` writes them, so \
a value can hold a newline; the same order rule as --env-file (TODO/cli.md T-1971)\n\
-w, --workdir\tD\tnnnnnnnn\tthe working directory in the container\t\n\
--device\tH[:G[:P]]\tnrnnrrrr\tmap a host device to G\ta device or a file, as a -v of one file: a bind on \
the namespace rung, the path table on the userland rung. Repeatable. P takes r, w and m; r \
alone is read-only, and the namespace rung refuses r alone for a device node (a read-only bind \
does not refuse its writes); w alone keeps the descriptor serve of the interposer; m parses and \
grants nothing (TODO/enter.md T-0501, T-1939)\n\
-v, --volume\tH:G[:ro]\tnrddnnnn\tshow the host path H at G\tRepeatable. A bind mount on the \
namespace rung, which /proc/mounts lists. A path rewrite through PODVM_MAPS on the userland \
loader family, not a mount: a write lands in H, and :ro refuses a write (TODO/cli.md T-1655). A \
9p mount on the machine tier. A -w or a first program inside G resolves in H (TODO/enter.md \
T-1653). The chroot rung has no path table and no mount, so podvm takes the loader family for a \
volume where it can, and refuses where it cannot. `create` refuses -v on each guest tier but \
incus\n\
-v, --volume\tH:G:overlay\tnrrrrrrr\tH is the lower layer of an overlay\tThe directory H is \
the read-only lower layer of an overlayfs mount on G (also -d, create and start), and each \
write, chmod, unlink or rename goes to an upper layer in the tree of the container, which rm (or \
the end of run --rm) removes; no other volume may be at, over or under G, nor G under /tmp, \
/dev, /proc or /sys. A file of H whose owner the user namespace does not map (a file of root on \
a host with no root for you, or of another user) can be read, and a write, chmod or rename of it \
fails with EOVERFLOW (\"Value too large for data type\") at the copy-up; podvm does not walk H \
at the start, as H is often read only. Each other rung and tier refuses it (125), never a \
writable fallback; `system info --format '{{json .VolumeOverlay}}'` names the rungs \
(TODO/enter.md T-2101)\n\
-v, --volume\tH:G:mapped\trrrrnrrr\ta 9p share that keeps owners\tmapped,ro too: a 9p share \
with security_model=mapped-xattr; a user of the image writes as its own uid, its owner and mode \
live in user.virtfs.* attributes, and the host user owns and removes each file (TODO/machine.md \
T-2103)\n\
--unsafe-host-paths\t\tddnndddd\tabsolute guest paths reach the host\tpodvm's own: opt into \
the pass-through with no PODVM_MAPS anchoring, so absolute guest paths resolve on the host and a \
write lands on the host tree. Where chroot is denied, a static payload runs on the memfd family \
only with this flag, and refuses at 125 without it (TODO/enter.md T-1648). The host-root line \
prints even under -q, and --strict refuses (TODO/enter.md T-1407). It changes nothing off the \
userland rung\n\
-u, --user\tU:G\tndddrnrd\trun as this identity\tnumeric uid and gid, or names from the \
image's own passwd and group files. Off the namespace rung the interposer identity memo answers \
the requested id for a reachable payload, which the banner names and --strict refuses \
(TODO/interpose.md T-0711). HOME, and the gid where U:G has no group, come from the user's entry \
in the image's passwd file, else / and 0, as in docker (TODO/cli.md T-2260, T-2261, T-2263); \
the image or -e can set HOME. -u :5 is 0:5 and -u 5: is -u 5, as runc. The machine and incus \
tiers take it with --podvm-init=image only; unkernel takes a numeric id only\n\
--entrypoint\tP\tnnnnnnnn\treplace the image's entrypoint\tAs docker: this also drops the \
image's Cmd, because those were that entrypoint's default arguments\n\
--add-host\tN:IP\tnnnnrnrn\tadd a name to /etc/hosts\tRepeatable. The runsc and unkernel \
tiers write it in /etc/hosts of the container's own tree (T-2303)\n\
--no-source-fixup\t\tnnnnnnnn\tleave the package sources as extracted\tpodvm rewrites \
http:// to https:// for a mirror that answers over HTTPS, because tcp/80 HANGS on the runtimes \
podvm targets. This turns that off, and UNDOES a rewrite an earlier container made in the same \
shared rootfs\n\
--no-host-cas\t\tnnnnnnnn\tadd no host CA to the image's trust\tthe CA bundle that this \
machine announces ($SSL_CERT_FILE, $CURL_CA_BUNDLE, $REQUESTS_CA_BUNDLE). Where this machine \
intercepts TLS, an https package source then fails to verify inside the container, exactly as \
it does under docker\n\
--no-steps\t\tnnnnnnnn\trun no fixup COMMAND in the rootfs\tTwo fixups cannot be made from \
outside the chroot: `pacman-key --init` for an empty keyring, and `openssl rehash` for a \
hash-indexed CA directory, which is the only trust store libzypp reads. podvm names each on the \
banner before it runs it. This refuses them all, and the fixup log then says what the caller \
gave up\n\
--strict\t\tnnnnnnnn\trefuse a run with a safety difference\twhere a difference of this run \
is one of the safety classes that podvm can attribute (no path virtualization, host and libc \
mixing), and warn on each other difference, a gap that podvm cannot attribute too (the \
raw-syscall escape of the userland rung): the warning names it. --strict=all refuses each one \
(TODO/cli.md T-1415, T-1831)\n\
-q, --quiet\t\tnnnnnnnn\tforce the banner off\tRuns are already quiet by default; this forces \
silence under --verbose too (TODO/cli.md T-1416)\n\
--verbose\t\tnnnnnnnn\tprint the banner\t-v is NOT this flag: -v is docker's --volume, so the \
verbose switch is long-only (TODO/cli.md T-1416)\n\
--platform\tP\tnnnnnnnd\tthe platform of a multi-platform image\tunkernel runs linux/arm64 \
only\n\
--pull\tWHEN\tnnnnnnnn\tnever | missing (default) | always\t\n\
--insecure-registry\tHOST\tnnnnnnnn\tas `podvm pull`\tused only when something must be \
fetched\n\
--tls-verify\t=B\tnnnnnnnn\tas `podvm pull`\tused only when something must be fetched\n\
-i, --interactive\t\tnnnnnnnn\tpass stdin to the payload\tas docker does. With no -i a \
foreground run gives the payload the end of input (/dev/null) on each tier, and podvm reads \
nothing of its own stdin: `... | podvm run IMAGE cat` needs -i. With -t and no -i the pty takes \
no input (TODO/cli.md T-2180). -i with -t needs a terminal on stdin: with a pipe or a file there \
podvm prints \"the input device is not a TTY\" and exits 1 before any pull, as docker \
(TODO/cli.md T-2070)\n\
-t, --tty\t\tnnnnnrrr\tgive the payload a pty\tREFUSED BY NAME where /dev/ptmx is unusable, \
rather than silently degraded (TODO/enter.md T-0503). A guest of the machine tier opens a pty \
of its own; the runsc bundle, the incus job and unkernel-oci carry no terminal\n\
--podvm-tier\tT\tnnnnnnnn\tselect a tier, not the ladder\tpodvm's own: machine selects the \
machine tier, which needs qemu-system-x86_64 on the host (`podvm doctor` checks it, \
TODO/machine.md T-1849); pvm the machine tier on a PVM host kernel under TCG, with no \
--podvm-engine and no --storage-opt (T-2112); incus runs the image in an incusd that answers on \
INCUS_DIR's socket (run and create, TODO/machine.md T-1718); emulate runs it under a static \
qemu-user of PATH, else the pinned one of static-pkgs, on the native-static rung (run only, \
TODO/enter.md T-1651); syscall runs a static program on that rung with a fixed uname, a /tmp \
of 256 MiB (--tmpfs /tmp:size=N sets the cap; a write past it is ENOSPC) and guest paths in \
/proc/self; run -d and create keep it, and exec in such a container enters it (TODO/enter.md \
T-1657, T-1935); runsc runs it under gVisor (T-1729); unkernel runs a linux/arm64 image in \
unkernel-oci. Each other value is a flag error. With no flag the ladder selects, under every \
name the binary answers to, and `system info` names the entered rung (TODO/machine.md T-1302, \
TODO/cli.md T-1712)\n\
--ulimit\tN=S[:H]\tnnnnrnrr\ta resource limit of the payload\tnofile, nproc, fsize, cpu, \
as, core, ...; -1 for none; repeatable (TODO/cli.md T-1655). The runsc tier sets it as `rlimits` of \
the bundle and refuses it with --podvm-init=image; the unkernel tier refuses it (T-2303)\n\
-h, --hostname\tNAME\tndddrnrn\tthe host name of the payload\tuname, gethostname, \
/etc/hostname: a UTS namespace on the namespace rung (TODO/enter.md T-1908); the interposer or \
the handler answers it on the other rungs. The runsc and unkernel tiers set `hostname` of the bundle, write /etc/hostname and /etc/hosts of the tree and set HOSTNAME (T-2303). -h \
is this flag, as in docker's run and create (TODO/cli.md T-2070)\n\
--profile\tNAME\tnnnnnnnn\ta TOML recipe of run flags\t`podvm profile list` names them. A \
profile that names an image takes each positional as the command (TODO/cli.md T-1654)\n\
-s, --set\tK=V\tnnnnnnnn\tset one key of the --profile\tthe value parses as TOML, else it is \
a string (TODO/cli.md T-1654)\n\
-m, --memory\tB\tnnnnrrnr\ta memory limit (cgroup2 or incus)\tmemory.max of a leaf of the \
run where the host delegates a cgroup2 subtree, else refused by name; limits.memory of an incus \
instance (TODO/cli.md T-1747, TODO/machine.md T-1897)\n\
--cpus\tN\tnnnnrrnr\ta CPU limit (cgroup2 or incus)\tas -m. N is from 0.01 to 1024 (a whole \
number is a count of CPUs, a part is a share of time); a value out of its range is a flag error \
(TODO/machine.md T-1747, TODO/gate.md T-1947)\n\
--pids-limit\tN\tnnnnnrnr\ta process limit (cgroup2)\tas -m: pids.max of a leaf of the run where \
the host delegates a cgroup2 subtree, else refused by name (QA-B44-03); the init of a \
machine guest holds it in a cgroup of the guest (T-1967). N is from 1 to 4194304\n\
--storage-opt\tsize=N\trrrrnrnr\tthe size of the root disk\tthe incus tier: a copy of the root \
device of the default profile; a pool that holds no size (the driver dir) refuses the run \
(TODO/machine.md T-1964). N is from 67108864 to 9223372036854775807 bytes. The machine tier: a \
disposable ext4 disk of N bytes (64m to 16T) holds the root and the working directory of the \
guest, and a write past it gets ENOSPC; it does not bound a -v volume, which is a 9p mount of \
the host. A guest that cannot mount it ends the run with 125 (T-1968)\n\
--network, --net\thost\tnnnnrnrd\tshare this machine's network\tas each rung that opens \
no network namespace gives it; the guest of the machine and incus tiers has its own network \
(TODO/cli.md T-2087)\n\
--network, --net\tbroker\trrrnnrrr\tan egress broker of the run\tpod-broker allows the hosts of \
--allow on the ports of --ports and dials through the host's proxy. It needs a mechanism that \
holds the payload to it (TODO/net.md T-1665)\n\
--allow\tHOST\trrrnnrrr\ta host that the broker allows\twith --network broker; repeatable\n\
--ports\tP\trrrnnrrr\tthe ports that the broker allows\twith --network broker; 443 by \
default\n\
-p, --publish\t[IP:]H:G\trrrrrrrr\ta port of a detached Windows guest\trun -d -p \
[IP:]HOST:GUEST windows:NAME: a forward of its user-mode NIC, on 127.0.0.1 where no address is \
written. Each other run refuses it: its payload shares this machine's network namespace \
(TODO/machine.md T-1869)\n\
-a, --attach\tS\tnnnnnnnn\taccepted, changes nothing\tdocker parity; --strict refuses it \
(TODO/supervise.md T-0605)\n\
--expose\tP\tnnnnnnnn\taccepted, changes nothing\tas -a\n\
--log-driver\tjson-file\tnnnnnnnn\taccepted, changes nothing\tas -a; each other value is \
refused by name\n\
--no-healthcheck\t\tnnnnnnnn\taccepted, changes nothing\tpodvm runs no health check\n\
--sig-proxy\t=true\tnnnnnnnn\taccepted, changes nothing\ta foreground run forwards each \
signal to the payload; false is refused (TODO/cli.md T-2250)\n\
--security-opt\tOPT\tnnnnrnrr\tno-new-privileges only\tPR_SET_NO_NEW_PRIVS in the payload; each \
other option is refused by name (TODO/cli.md T-1655). The runsc tier sets `noNewPrivileges` of the bundle and refuses it with --podvm-init=image; the unkernel tier refuses it (T-2303)\n\
--tmpfs\tP[:O]\tnddnrrrr\ta tmpfs at P\twith size=N: a tmpfs in memory of N bytes on the \
namespace rung, for run, run -d and create; a write past N gets ENOSPC, and each other rung \
refuses it with 125 (TODO/machine.md T-1968). With no size=: a tmpfs of half the memory on the \
namespace rung (TODO/image.md T-1952); elsewhere an empty writable directory at P for a \
foreground run, removed at its end (TODO/cli.md T-1655). The syscall tier caps /tmp by its \
handler\n\
--read-only\t\tnnnnrnrn\ta write outside a volume: EROFS\ton the namespace rung a \
read-only bind of the root (/tmp, each --tmpfs, each volume and /dev stay writable; T-2108); \
else through the interposer of the userland loader family, where a chroot rung goes for it; a \
payload that no rung of this host can hold so is refused by name (TODO/cli.md T-1655, T-2064)\n\
--cap-add\tCAP\tnnnnrnrr\tadd a capability\ta capability of Linux (NET_ADMIN, \
CAP_NET_ADMIN, in each case) or ALL, repeatable: added to docker's default set. pod-enter sets \
the bounding, permitted and effective sets before the exec; a user that is not root gets none \
in the last two, as in docker. An unknown name is refused with 125 (PodUtils/podvm#751). The \
runsc tier refuses the three flags with --podvm-init=image\n\
--cap-drop\tCAP\tnnnnrnrr\tremove a capability\tthe same names; ALL empties the set before \
each --cap-add\n\
--privileged\t\tnnnnrnrr\teach capability, as --cap-add ALL\tnot docker's devices. \
--podvm-init=image refuses it on the namespace rung\n\
--timeout\tS\tnnnnnrrr\tkill the payload after S seconds\tpodman's: the payload and its tree \
get SIGKILL; `.End.Reason` reads wall. S is from 1 to 18446744073709551 (TODO/cli.md T-1655)\n\
--podvm-qemu-arg\tA\trrrrnrrr\tone token for the emulator\tpodvm's own: one token for each \
occurrence. Repeatable, and never split on white space (TODO/machine.md T-1302)\n\
--podvm-mem\tS\trrrrnrrn\tthe memory of the virtual machine\tpodvm's own: bytes, with an \
optional K/M/G/T suffix, from 268435456 (256M, the least that a guest booted with) to \
9223372036854775807 bytes, as QEMU's -m; the guest kernel keeps a part of it (256M gives 85 % \
to MemTotal). A guest over the RLIMIT_FSIZE ceiling is refused before it starts, naming both \
numbers (TODO/machine.md T-1305)\n\
--podvm-cpus\tN\trrrrnrrn\tthe vCPUs of the guest, 1 to 64\tpodvm's own (TODO/cli.md \
T-1654)\n\
--podvm-volume-base\tDIR\tnrnnrrrr\topen each -v under DIR\tpodvm's own: each -v \
source under DIR opens under it with no symbolic link; the bind or the handler takes that \
descriptor, and the interposer of the loader family opens it so again at each path call. A link \
under DIR at the start is a refusal (exit 125). A link in a volume after the start resolves in \
guest names, as a link of the payload does, so it never reaches a host file out of DIR; a link \
that the host makes between that walk and the call gives ELOOP (PodUtils/podrunner#277, #300). \
The chroot rung and the runsc and unkernel tiers refuse it (T-2303)\n\
--podvm-net\tnone\trrrrnrnr\tthe guest has no NIC\tpodvm's own: `ip link` shows lo only \
(TODO/machine.md T-1751, T-1779)\n\
--podvm-channel\tH:127.0.0.1:P\trrrrnrnr\tguest port P reaches socket H\tpodvm's own: each \
TCP connection to P in the guest reaches the Unix socket H of the host, over one virtio-serial \
port, or the socket mounted in the instance (TODO/machine.md T-1751, T-1779)\n\
--podvm-engine\t\trrrrnrnr\tthe modules of a container engine\tpodvm's own: the guest loads \
bridge, veth, netfilter and overlayfs from the pinned modloop (TODO/machine.md T-1780); an \
incus instance gets security.nesting and the intercepts of mknod and setxattr (T-1966)\n\
--podvm-balloon\ton|off\trrrrnrrr\ta virtio balloon in the guest\tpodvm's own: on, the \
default, gives the guest a virtio balloon with free-page reporting, so the host gets back the \
memory that the guest frees; off boots the guest with no balloon (TODO/machine.md T-2123)\n\
--disk\tSRC:GUEST[:ro]\trrrrnrrr\ta persistent data disk at GUEST\tpodvm's own: SRC is a \
NAME of podvm disk create or a PATH of an ext4 disk file of the caller; the guest mounts it at \
GUEST before the init (also systemd as PID 1), and a write stays on the disk for the next run; \
:ro is read-only (EROFS) and leaves the file as it is. A disk that another run holds, a file \
that is no ext4 disk of the caller, or a guest with its root in the initramfs exits 125 with \
one line (TODO/machine.md T-2110)\n\
--podvm-init\timage|podvm\tndnrnnnr\tboot the image's init\tpodvm's own: image boots \
the init of the image (/sbin/init, systemd) as PID 1, waits for systemctl is-system-running \
(180 s, PODVM_INIT_BOOT_TIMEOUT), then runs the command, and ends the init when the command \
ends. On the incus tier with -d or create (TODO/machine.md T-1993). On a foreground run with no \
tier, the first place that the host gives, with one line that says why: a PID namespace of the \
namespace rung (a subordinate id range and a delegated cgroup2 subtree); a gVisor sandbox of \
the runsc tier (runsc and a user namespace); a guest of the machine tier (KVM or TCG) \
(TODO/enter.md T-2002, T-2007). With -d or create and no tier, the namespace rung only: exec \
joins the init, and stop ends the command, then the init; a host with a missing part refuses by \
name (125). -t gives the command a pty of the init. podvm, the default, keeps podvm's init\n\
--podvm-vm\t\trrrrrrnr\tthe incus instance is a VM\tpodvm's own, with run -d or create and \
--podvm-init=image: the VM boots the kernel and the initrd of the image on a root disk that \
podvm writes once for each digest; incusd without VM support refuses by name (TODO/machine.md \
T-1998)\n\
--podvm-sealed\t\trrrrnrrr\tthe run comes as a tar on stdin\tpodvm's own: a bundle with \
.podvm-run.json (argv, env and workdir) and the files of the guest; it reaches the guest \
through the channel only: no NIC, no host file of the run. An empty, missing or null argv runs \
the command of the image (TODO/machine.md T-1751)\n\
-l, --label\tK[=V]\tnnnnrrrr\ta label of the container\trepeatable; a repeated key keeps its \
last value. `ps --filter label=K[=V]` matches it and `inspect` prints .Labels (TODO/cli.md \
T-1695, T-2250). The runsc and unkernel tiers make no record to hold it and refuse it (T-2303)\n\
--label-file\tF\tnnnnrrrr\tread labels from F, a line each\tas --label\n\
--report\tPATH\tnnnnnnnn\tone JSON document of the run\tpodvm's own: written with a rename \
at its end, also when podvm refuses before the start: the image and its digest, the rung, argv, \
the exit code or the signal, the times, the CPU time and the peak resident set, the timeout, \
the limits, the labels and the fixups. Never stdout, which is the payload's, and no value of an \
environment variable (TODO/cli.md T-1695)\n\
--podvm-confine\tSPEC\tnnnnrrrr\tconfine the payload (Landlock)\tpodvm's own: \
read=P,...;write=P,...;exec=P,...;connect=PORT,... confines the payload with Landlock, the \
seccomp deny filter of pod-confine and no_new_privs. Each path that no rule names is denied; the \
system directories of the image are read and execute, /etc is not. Each run may also read \
/proc, /dev/zero, /dev/random, /dev/urandom and the files of the dynamic loader, and write \
/dev/null. With no connect=, TCP is not confined (PodUtils/podvm#499). Landlock checks the \
program that execve names, not one that the dynamic loader runs (ld.so PROGRAM), and it governs \
no change of mode, owner or times (chmod, chown, utimes): on a rung with a chroot only Landlock \
holds, so give a -v that must stay as it is :ro. On the userland rung the interposer (the loader \
family) and the handler (the native-static rung, the syscall tier) answer EACCES to both: an \
exec of the loader takes the exec= rule of its program (a program with no / is denied), and a \
change of mode, owner or times needs a write= path. A raw system call of a dynamic program \
passes the interposer (TODO/enter.md T-1984, T-1985). Each interpreter of a #! script takes the \
exec= rule on each rung (T-2015). Host paths go through the table on the userland rung, -v \
included; a rule on a path above a -v holds the -v too, as read=/ does (T-2014). The record \
keeps it, so -d and each exec take it. The supervise rung and a kernel with no Landlock refuse \
by name (TODO/enter.md T-1658)\n\
--init\t\tnrrrrrrr\tpodvm's init as PID 1 (reaps orphans)\tit needs a PID namespace: each \
rung with none and each guest tier refuse it by name (TODO/cli.md T-2087)\n\
";
