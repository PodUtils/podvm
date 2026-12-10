//! TODO/machine.md T-2269: the drivers of a kernel of a variable, on the
//! host and in the guest.

use std::path::{Path, PathBuf};

use super::*;
use crate::machine::guest::{arch::Arch, kernel::Assets, Request};

/// The lines of `native-x86_64-config` of podos-20261205-1ba8863 (SHA-256
/// 6ced784c...) that the groups of a guest read, as the release has them,
/// the modules of netfilter (`=m`) and the absent symbols included. The
/// symbol of the architecture comes from [`native`].
const NATIVE: &str = "\
CONFIG_MODULES=y
CONFIG_BRIDGE_NETFILTER=y
CONFIG_NF_TABLES=y
CONFIG_NFT_MASQ=y
CONFIG_NFT_NAT=y
# CONFIG_NFT_REJECT is not set
CONFIG_NFT_COMPAT=y
CONFIG_NETFILTER_XTABLES=y
CONFIG_NETFILTER_XT_MARK=m
CONFIG_NETFILTER_XT_NAT=m
CONFIG_NETFILTER_XT_TARGET_MASQUERADE=y
CONFIG_NETFILTER_XT_MATCH_ADDRTYPE=y
# CONFIG_NETFILTER_XT_MATCH_COMMENT is not set
CONFIG_NETFILTER_XT_MATCH_CONNTRACK=y
CONFIG_NF_REJECT_IPV4=m
CONFIG_IP_NF_IPTABLES=m
CONFIG_IP_NF_FILTER=m
CONFIG_IP_NF_NAT=m
CONFIG_IP6_NF_IPTABLES=y
CONFIG_IP6_NF_FILTER=m
# CONFIG_IP6_NF_NAT is not set
CONFIG_BRIDGE=y
CONFIG_NET_9P=y
CONFIG_NET_9P_VIRTIO=y
CONFIG_VIRTIO_BLK=y
CONFIG_VETH=y
CONFIG_VIRTIO_NET=y
CONFIG_VIRTIO_CONSOLE=y
CONFIG_VIRTIO_PCI=y
CONFIG_EXT4_FS=y
CONFIG_OVERLAY_FS=y
CONFIG_9P_FS=y
# CONFIG_CRYPTO_CRC32C is not set
";

/// The netfilter lines of [`NATIVE`] that are not `=y`, each set to `y`:
/// a kernel that serves an engine.
const ENGINE_Y: [(&str, &str); 10] = [
    ("# CONFIG_NFT_REJECT is not set", "CONFIG_NFT_REJECT=y"),
    ("CONFIG_NETFILTER_XT_MARK=m", "CONFIG_NETFILTER_XT_MARK=y"),
    ("CONFIG_NETFILTER_XT_NAT=m", "CONFIG_NETFILTER_XT_NAT=y"),
    (
        "# CONFIG_NETFILTER_XT_MATCH_COMMENT is not set",
        "CONFIG_NETFILTER_XT_MATCH_COMMENT=y",
    ),
    ("CONFIG_NF_REJECT_IPV4=m", "CONFIG_NF_REJECT_IPV4=y"),
    ("CONFIG_IP_NF_IPTABLES=m", "CONFIG_IP_NF_IPTABLES=y"),
    ("CONFIG_IP_NF_FILTER=m", "CONFIG_IP_NF_FILTER=y"),
    ("CONFIG_IP_NF_NAT=m", "CONFIG_IP_NF_NAT=y"),
    ("CONFIG_IP6_NF_FILTER=m", "CONFIG_IP6_NF_FILTER=y"),
    ("# CONFIG_IP6_NF_NAT is not set", "CONFIG_IP6_NF_NAT=y"),
];

/// [`NATIVE`] for a guest of the architecture of this host.
fn native() -> String {
    format!("{NATIVE}CONFIG_{}=y\n", arch_symbol(Arch::host()))
}

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "podvm-t2269-{name}-{}",
        crate::machine::guest::init::nonce().unwrap()
    ));
    std::fs::create_dir(&d).unwrap();
    d
}

fn sha(bytes: &[u8]) -> String {
    super::super::kernel::sha256_hex(bytes)
}

/// A podos manifest of `target` with the kernel `kernel` and the config
/// `config` of the SHA-256 `config_sha`.
fn manifest(target: &str, kernel: &[u8], config: &str, config_sha: &str) -> String {
    format!(
        r#"{{"arch":"x86","description":"","files":[
{{"asset":"{target}-bzImage","role":"kernel","sha256":"{}","size":{}}},
{{"asset":"{target}-config","role":"kconfig","sha256":"{config_sha}","size":{}}}],
"linking":"none","release":"7.3.7-podos","schema":"podos-artifact-1","target":"{target}",
"tuning":{{"hz":1000,"tcp_cc":"bbr","zswap_compressor":"zstd","zswap_default_on":true}},
"vcpus_max":64}}"#,
        sha(kernel),
        kernel.len(),
        config.len()
    )
}

/// A directory with a kernel file, and, where `config` is given, its
/// config and a manifest; `trusted`: the manifest has the SHA-256 of the
/// config.
fn kernel_dir(name: &str, config: Option<&str>, trusted: bool) -> PathBuf {
    let d = scratch(name);
    let kernel = format!("kernel bytes of {name}").into_bytes();
    std::fs::write(d.join("native-x86_64-bzImage"), &kernel).unwrap();
    // A manifest of another kernel and one that does not parse come first.
    std::fs::write(d.join("a-artifact.json"), "{not json").unwrap();
    let other = manifest("b", b"another kernel", NATIVE, &sha(NATIVE.as_bytes()));
    std::fs::write(d.join("b-artifact.json"), other).unwrap();
    if let Some(c) = config {
        std::fs::write(d.join("native-x86_64-config"), c).unwrap();
        let s = if trusted {
            sha(c.as_bytes())
        } else {
            "0".repeat(64)
        };
        let m = manifest("native-x86_64", &kernel, c, &s);
        std::fs::write(d.join("native-x86_64-artifact.json"), m).unwrap();
    }
    d
}

/// What podvm knows of the kernel of `d`, with the config `c`.
fn known(d: &Path, c: Option<&Path>) -> Known {
    let k = d.join("native-x86_64-bzImage");
    let s = sha(&std::fs::read(&k).unwrap());
    of_kernel_with(&k, &s, "PODVM_MACHINE_KERNEL", Arch::host(), c).unwrap()
}

fn assets(known: Known) -> Assets {
    Assets {
        kernel: PathBuf::from("/k"),
        modules: Vec::new(),
        volume_modules: Vec::new(),
        known,
    }
}

fn request() -> Request<'static> {
    Request {
        verb: "run",
        pvm: false,
        keeper: None,
        pids: None,
        disk: None,
        data: Vec::new(),
        arch: Arch::Amd64,
        loud: false,
        store_root: Path::new("/store"),
        rootfs: Path::new("/rootfs"),
        digest: "sha256:aa",
        argv: vec!["true".into()],
        env: Vec::new(),
        workdir: "/".into(),
        ids: Default::default(),
        mem: None,
        cpus: None,
        broker: None,
        timeout: None,
        qemu_args: Vec::new(),
        copies: Vec::new(),
        volumes: Vec::new(),
        mapped: Vec::new(),
        stdin: None,
        tty: false,
        interactive: false,
        net_none: true,
        channel: None,
        sealed: None,
        engine: false,
        balloon: true,
    }
}

/// What the host does with each ask of a run on a guest of the
/// architecture of this host, by the calls of `guest::boot`: `Ok(())`
/// where it serves the ask, else the line of the refusal (or of the copy,
/// for `-v`).
fn ask(a: &Assets, what: &str) -> Result<(), String> {
    use super::super::{archive, disk, state, vol};
    let arch = Arch::host();
    let s = serves(a, false, arch);
    let vol = vec![(PathBuf::from("/h"), "/g".to_string(), false)];
    let copy = vol::copy_cause(&vol, arch == Arch::host(), s.no_9p.as_deref(), arch.oci());
    let guest = disk::Guest { arch, host: arch };
    let mut r = request();
    r.arch = arch;
    match what {
        "-v" => copy.map_or(Ok(()), Err),
        ":mapped" => match copy {
            // The xattrs of the host directory are a fact of the host.
            None => Ok(()),
            Some(c) => vol::check_mapped(&vol, &["/g".to_string()], Some(&c)),
        },
        "-t" | "--podvm-init=image" => {
            r.tty = what == "-t";
            s.check(&r, &a.known)?;
            // `archive::tools` gives podvm with no module file where
            // `podvm_in` says so; the module lists of these rows are empty.
            match s.podvm_in(arch) || !a.modules.is_empty() {
                true => Ok(()),
                false => archive::needs_tools(&r, !r.tty).map_or(Ok(()), Err),
            }
        }
        "size=" => disk::refusal(true, s.no_disk.as_deref(), 64 << 20).map_or(Ok(()), Err),
        "ROOT=disk" => {
            disk::root_choice(Some("disk"), guest, s.no_disk.as_deref(), false).map(drop)
        }
        "--podvm-engine" => {
            r.engine = true;
            s.check(&r, &a.known)
        }
        "state" => {
            let pinned = s.holds_state(a, arch, false);
            state::refusal(&state::Asks::of(&r, true, pinned)).map_or(Ok(()), Err)
        }
        _ => panic!("no ask {what}"),
    }
}

const ASKS: [&str; 8] = [
    "-v",
    ":mapped",
    "-t",
    "--podvm-init=image",
    "size=",
    "ROOT=disk",
    "--podvm-engine",
    "state",
];

/// One table: the kernel (the podos pin; a kernel of the variable with the
/// podos manifest of the native kernel beside it; with
/// `PODVM_MACHINE_KERNEL_CONFIG` of a config that serves an engine, of one
/// with no 9p, of one with no virtio console; with a manifest whose config
/// has other bytes; with nothing) and each ask, allowed or refused with
/// words of a true line. Before T-2269 each kernel of the variable was
/// `built_in: false` with no module: each of its rows refused as the last
/// row does, with lines that named the variable and no cause. The column
/// of the saved state needs an x86_64 host; elsewhere it is not read.
#[test]
fn each_ask_of_a_kernel_of_the_variable_follows_its_config() {
    let text = native();
    let native_dir = kernel_dir("native", Some(&text), true);
    let config = |name: &str, body: String| {
        let p = native_dir.join(name);
        std::fs::write(&p, body).unwrap();
        p
    };
    let engine = config(
        "engine.config",
        ENGINE_Y
            .iter()
            .fold(text.clone(), |t, (a, b)| t.replace(a, b)),
    );
    let no9p = config(
        "no9p.config",
        text.replace("CONFIG_9P_FS=y", "# CONFIG_9P_FS is not set"),
    );
    let nocon = config(
        "nocon.config",
        text.replace("CONFIG_VIRTIO_CONSOLE=y", "CONFIG_VIRTIO_CONSOLE=m"),
    );
    let wrong = kernel_dir("wrong", Some(&text), false);
    let bare = kernel_dir("bare", None, true);
    const OK: &str = "";
    let no_9p_line = "does not build in 9p (CONFIG_9P_FS is not set) for a -v volume";
    let no_engine = "does not build in nft_reject (CONFIG_NFT_REJECT is not set) for \
                     --podvm-engine, nf_reject_ipv4 (CONFIG_NF_REJECT_IPV4=m)";
    let no_console = "-t needs a virtio console in the guest, and the kernel config";
    let unknown = "no podos manifest (*-artifact.json) beside it names its SHA-256";
    let untrusted = "podvm does not trust the config";
    let pin_engine = "only the podos kernel";
    // (the kernel, its known drivers, then the words of each ask of ASKS;
    // "" is allowed)
    let rows: Vec<(&str, Known, [&str; 8])> = vec![
        ("pin", Known::Pin, [OK, OK, OK, OK, OK, OK, pin_engine, OK]),
        (
            "manifest",
            known(&native_dir, None),
            [OK, OK, OK, OK, OK, OK, no_engine, OK],
        ),
        (
            "engine",
            known(&native_dir, Some(&engine)),
            [OK, OK, OK, OK, OK, OK, OK, OK],
        ),
        (
            "no 9p",
            known(&native_dir, Some(&no9p)),
            [
                no_9p_line,
                no_9p_line,
                OK,
                OK,
                OK,
                OK,
                no_engine,
                "no podvm or no 9p in it",
            ],
        ),
        (
            "no console",
            known(&native_dir, Some(&nocon)),
            [OK, OK, no_console, OK, OK, OK, no_engine, OK],
        ),
        (
            "config of other bytes",
            known(&wrong, None),
            [
                untrusted, untrusted, OK, OK, untrusted, untrusted, untrusted, "no 9p",
            ],
        ),
        (
            "no manifest",
            known(&bare, None),
            [unknown, unknown, OK, OK, unknown, unknown, unknown, "no 9p"],
        ),
    ];
    for (name, known, want) in rows {
        let a = assets(known);
        for (what, w) in ASKS.iter().zip(want) {
            if *what == "state" && Arch::host() != Arch::Amd64 {
                continue; // a saved state serves an x86_64 host only
            }
            match (ask(&a, what), w) {
                (Ok(()), OK) => {}
                (Err(line), w) if w != OK => assert!(
                    line.contains(w) && !line.contains("names another kernel"),
                    "{name} {what}: {w:?} is not in {line:?}"
                ),
                (got, w) => panic!("{name} {what}: want {w:?}, got {got:?}"),
            }
        }
    }
    for d in [native_dir, wrong, bare] {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// The config of `PODVM_MACHINE_KERNEL_CONFIG` that does not serve is one
/// line that names the variable.
#[test]
fn a_config_that_does_not_serve_is_one_line() {
    let d = kernel_dir("bad", None, true);
    let k = d.join("native-x86_64-bzImage");
    std::fs::write(d.join("latin1"), b"CONFIG_9P_FS=y\n\xe9\n").unwrap();
    std::fs::write(d.join("prose"), "no config here\n").unwrap();
    let big = vec![b'#'; (MAX_CONFIG + 1) as usize];
    std::fs::write(d.join("big"), big).unwrap();
    std::fs::write(d.join("other-arch"), NATIVE).unwrap();
    std::os::unix::fs::symlink(d.join("other-arch"), d.join("link")).unwrap();
    // (the file, the words of the line)
    for (f, w) in [
        ("latin1", "is not UTF-8 text"),
        ("prose", "has no CONFIG_ line"),
        ("big", "over 4194304"),
        ("absent", "No such file"),
        (".", "is not a regular file"),
        ("link", "is a symbolic link"),
        ("other-arch", "is not a config of a linux/"),
    ] {
        let e = of_kernel_with(
            &k,
            "ab",
            "PODVM_MACHINE_KERNEL",
            Arch::host(),
            Some(&d.join(f)),
        )
        .unwrap_err();
        assert!(e.starts_with(CONFIG_VAR) && e.contains(w), "{f}: {e}");
    }
    let _ = std::fs::remove_dir_all(d);
}

/// A group of `=m` is not built in, and each name of the module list of
/// the engine has its symbol.
#[test]
fn a_set_reads_each_group_of_a_config() {
    let host = Arch::host();
    let y = ENGINE_Y.iter().fold(native(), |t, (a, b)| t.replace(a, b));
    let s = Set::parse(&y, "/c", "ab", host).unwrap();
    for g in GROUPS {
        assert_eq!(s.lack(g), None, "{g:?}");
    }
    let m = y.replace("CONFIG_VIRTIO_NET=y", "CONFIG_VIRTIO_NET=m");
    let s = Set::parse(&m, "/c", "ab", host).unwrap();
    let line = s.lack(Group::Net).unwrap();
    assert!(line.contains("virtio_net (CONFIG_VIRTIO_NET=m)"), "{line}");
    let e = Set::parse(&y.replace("CONFIG_VETH=y\n", ""), "/c", "ab", host).unwrap();
    let line = e.lack(Group::Engine).unwrap();
    assert!(line.contains("veth (CONFIG_VETH is not set)"), "{line}");
    assert!(e.lack(Group::Nine).is_none());
    // The real native config: the engine lacks its modules of =m.
    let n = Set::parse(&native(), "/c", "ab", host).unwrap();
    let line = n.lack(Group::Engine).unwrap();
    for w in [
        "xt_nat (CONFIG_NETFILTER_XT_NAT=m)",
        "ip6table_nat (CONFIG_IP6_NF_NAT is not set)",
    ] {
        assert!(line.contains(w), "{w}: {line}");
    }
    assert!(!line.contains("crc32c"), "a soft dependency only: {line}");
}
