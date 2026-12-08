//! TODO/machine.md T-2269: the drivers of a kernel of a variable, on the
//! host and in the guest.

use std::path::{Path, PathBuf};

use super::*;
use crate::machine::guest::{arch::Arch, Request};

/// The lines of `native-x86_64-config` of podos-20261205-1ba8863 (SHA-256
/// 6ced784c…) that the groups of a guest read, as the release has them.
const NATIVE: &str = "\
CONFIG_MODULES=y
CONFIG_BRIDGE_NETFILTER=y
CONFIG_NF_TABLES=y
CONFIG_NFT_MASQ=y
CONFIG_NFT_NAT=y
CONFIG_NFT_COMPAT=y
CONFIG_NETFILTER_XT_TARGET_MASQUERADE=y
CONFIG_NETFILTER_XT_MATCH_ADDRTYPE=y
CONFIG_NETFILTER_XT_MATCH_CONNTRACK=y
CONFIG_IP_NF_IPTABLES=m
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
        arch: Arch::Amd64,
        loud: false,
        store_root: Path::new("/store"),
        rootfs: Path::new("/rootfs"),
        digest: "sha256:aa",
        argv: vec!["true".into()],
        env: Vec::new(),
        workdir: "/".into(),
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

/// What the host does with each ask of a run on an x86_64 guest of an
/// x86_64 host: `Ok(())` where it serves the ask, else the line of the
/// refusal (or of the copy, for `-v`).
fn ask(s: &Serves, what: &str) -> Result<(), String> {
    use super::super::{archive, disk, state, vol};
    let vol = vec![(PathBuf::from("/h"), "/g".to_string(), false)];
    let copy = vol::copy_cause(&vol, true, s.no_9p.as_deref(), "amd64");
    let native = disk::Guest {
        arch: Arch::Amd64,
        host: Arch::Amd64,
    };
    match what {
        "-v" => copy.map_or(Ok(()), Err),
        ":mapped" => match copy {
            // The xattrs of the host directory are a fact of the host.
            None => Ok(()),
            Some(c) => vol::check_mapped(&vol, &["/g".to_string()], Some(&c)),
        },
        "-t" | "--podvm-init=image" => {
            let mut r = request();
            r.tty = what == "-t";
            let why = "the kernel of this guest brings no module set of podvm";
            match s.podvm {
                true => Ok(()),
                false => archive::needs_tools(&r, !r.tty, why).map_or(Ok(()), Err),
            }
        }
        "size=" => disk::refusal(true, s.no_disk.as_deref(), 64 << 20).map_or(Ok(()), Err),
        "ROOT=disk" => {
            disk::root_choice(Some("disk"), native, s.no_disk.as_deref(), false).map(drop)
        }
        "--podvm-engine" => s.engine.clone().map(drop),
        "state" => {
            let a = state::Asks::of(&request(), true, s.holds_state());
            state::refusal(&a).map_or(Ok(()), Err)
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

/// One table: the kernel (the podos pin; a kernel of the variable with a
/// podos manifest beside it; with `PODVM_MACHINE_KERNEL_CONFIG` of a config
/// with no 9p; with a manifest whose config has other bytes; with nothing)
/// and each ask, allowed or refused with words of a true line. Before
/// T-2269 each kernel of the variable was `built_in: false` with no
/// module: each of its rows refused as the last row does, with lines that
/// named the variable and no cause.
#[test]
fn each_ask_of_a_kernel_of_the_variable_follows_its_config() {
    if Arch::host() != Arch::Amd64 {
        return; // the state row needs an x86_64 host
    }
    let var = "PODVM_MACHINE_KERNEL";
    let native = kernel_dir("native", Some(NATIVE), true);
    let no9p = NATIVE.replace("CONFIG_9P_FS=y", "# CONFIG_9P_FS is not set");
    let cfg = native.join("no9p.config");
    std::fs::write(&cfg, &no9p).unwrap();
    let wrong = kernel_dir("wrong", Some(NATIVE), false);
    let bare = kernel_dir("bare", None, true);
    let k = |d: &Path| d.join("native-x86_64-bzImage");
    let known = |d: &Path, c: Option<&Path>| of_kernel_with(&k(d), var, c).unwrap();
    const OK: &str = "";
    let no_9p_line = "does not build in 9p (CONFIG_9P_FS is not set) for a -v volume";
    let unknown = "no podos manifest (*-artifact.json) beside it names its SHA-256";
    let untrusted = "podvm does not trust the config";
    // (the kernel, its known drivers, then the words of each ask of ASKS;
    // "" is allowed)
    let rows: Vec<(&str, Known, [&str; 8])> = vec![
        (
            "pin",
            Known::Pin,
            [OK, OK, OK, OK, OK, OK, "only the podos kernel", OK],
        ),
        (
            "manifest",
            known(&native, None),
            [OK, OK, OK, OK, OK, OK, OK, OK],
        ),
        (
            "config without 9p",
            known(&native, Some(&cfg)),
            [
                no_9p_line,
                no_9p_line,
                OK,
                OK,
                OK,
                OK,
                OK,
                "no podvm or no 9p in it",
            ],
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
        let s = serves(&assets(known), false, Arch::Amd64);
        for (what, w) in ASKS.iter().zip(want) {
            match (ask(&s, what), w) {
                (Ok(()), OK) => {}
                (Err(line), w) if w != OK => assert!(
                    line.contains(w) && !line.contains("names another kernel"),
                    "{name} {what}: {w:?} is not in {line:?}"
                ),
                (got, w) => panic!("{name} {what}: want {w:?}, got {got:?}"),
            }
        }
    }
    for d in [native, wrong, bare] {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// The config of `PODVM_MACHINE_KERNEL_CONFIG` that does not serve is one
/// line that names the variable; a config that the run did not name never
/// stops a run.
#[test]
fn a_config_that_does_not_serve_is_one_line() {
    let d = kernel_dir("bad", None, true);
    let k = d.join("native-x86_64-bzImage");
    std::fs::write(d.join("latin1"), b"CONFIG_9P_FS=y\n\xe9\n").unwrap();
    std::fs::write(d.join("prose"), "no config here\n").unwrap();
    let big = vec![b'#'; (MAX_CONFIG + 1) as usize];
    std::fs::write(d.join("big"), big).unwrap();
    // (the file, the words of the line)
    for (f, w) in [
        ("latin1", "is not UTF-8 text"),
        ("prose", "has no CONFIG_ line"),
        ("big", "over 4194304"),
        ("absent", "absent"),
        (".", "is not a regular file"),
    ] {
        let e = of_kernel_with(&k, "PODVM_MACHINE_KERNEL", Some(&d.join(f))).unwrap_err();
        assert!(e.starts_with(CONFIG_VAR) && e.contains(w), "{f}: {e}");
    }
    let gone = of_kernel_with(&d.join("absent"), "PODVM_MACHINE_KERNEL", None).unwrap();
    assert!(matches!(gone, Known::Unknown(ref w) if w.contains("cannot read the kernel")));
    let _ = std::fs::remove_dir_all(d);
}

/// The real manifest of the release parses with the reader of podcrates,
/// and a group of `=m` is not built in.
#[test]
fn a_set_reads_each_group_of_a_config() {
    let s = Set::parse(NATIVE, "/c", "ab").unwrap();
    for g in GROUPS {
        assert_eq!(s.lack(g), None, "{g:?}");
    }
    let m = NATIVE.replace("CONFIG_VIRTIO_NET=y", "CONFIG_VIRTIO_NET=m");
    let s = Set::parse(&m, "/c", "ab").unwrap();
    let line = s.lack(Group::Net).unwrap();
    assert!(line.contains("virtio_net (CONFIG_VIRTIO_NET=m)"), "{line}");
    let e = Set::parse(&NATIVE.replace("CONFIG_VETH=y\n", ""), "/c", "ab").unwrap();
    assert!(e
        .lack(Group::Engine)
        .unwrap()
        .contains("veth (CONFIG_VETH is not set)"));
    assert!(e.lack(Group::Nine).is_none());
}

/// TODO/machine.md T-2269: a step of the guest loads only the drivers
/// that the kernel does not have; a probed driver with no driver and no
/// module file is one line.
#[test]
fn a_step_of_the_guest_loads_only_what_is_not_there() {
    let fs_9p = "nodev\tsysfs\nnodev\t9p\n";
    let fs_none = "nodev\tsysfs\n";
    let v = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    let all = |_: &str| true;
    let none = |_: &str| false;
    let only_9p = |n: &str| n == "9p";
    type Row<'a> = (
        &'a str,
        &'a [(&'static str, Probe)],
        &'a str,
        Vec<String>,
        &'a dyn Fn(&str) -> bool,
        Result<Vec<&'static str>, &'a str>,
    );
    let rows: Vec<Row> = vec![
        // A kernel that builds each driver in: no file, no load.
        (
            "built in",
            &NINE_STEP,
            fs_9p,
            v(&["9pnet_virtio"]),
            &none,
            Ok(vec![]),
        ),
        (
            "net built in",
            &NET_STEP,
            "",
            v(&["virtio_net"]),
            &none,
            Ok(vec![]),
        ),
        // The Alpine pin: each driver is a module file.
        (
            "modules",
            &NINE_STEP,
            fs_none,
            v(&[]),
            &all,
            Ok(vec!["netfs", "9pnet", "9pnet_virtio", "9p"]),
        ),
        (
            "net modules",
            &NET_STEP,
            "",
            v(&["virtio_blk"]),
            &all,
            Ok(vec!["failover", "net_failover", "virtio_net"]),
        ),
        // One driver built in, the other a file.
        (
            "partial",
            &NINE_STEP,
            fs_none,
            v(&["9pnet_virtio"]),
            &only_9p,
            Ok(vec!["9p"]),
        ),
        (
            "absent",
            &NINE_STEP,
            fs_none,
            v(&["9pnet_virtio"]),
            &none,
            Err("9p is not in /proc/filesystems and /podvm/modules/9p.ko is absent"),
        ),
        (
            "net absent",
            &NET_STEP,
            "",
            v(&[]),
            &none,
            Err("virtio_net is not in /sys/bus/virtio/drivers and /podvm/modules/virtio_net.ko"),
        ),
    ];
    for (name, step, fs, virtio, ko, want) in rows {
        match (missing(step, fs, &virtio, ko), want) {
            (Ok(got), Ok(w)) => assert_eq!(got, w, "{name}"),
            (Err(got), Err(w)) => {
                assert!(got.contains(w) && got.contains("T-2269"), "{name}: {got}")
            }
            (got, w) => panic!("{name}: want {w:?}, got {got:?}"),
        }
    }
    // The steps name the modules that the host packs, in their order.
    fn names(s: &[(&'static str, Probe)]) -> Vec<&'static str> {
        s.iter().map(|(n, _)| *n).collect()
    }
    assert_eq!(names(&NINE_STEP), super::super::vol::MODULES);
    let pin: Vec<&str> = super::super::kernel::modules()
        .iter()
        .map(|(n, _)| *n)
        .collect();
    assert_eq!(names(&NET_STEP), pin);
}
