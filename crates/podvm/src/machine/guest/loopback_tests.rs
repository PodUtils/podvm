use super::*;
use crate::machine::guest::{no_nic, with_broker};
use podvm_windows::plan::Accel;
use std::os::unix::fs::PermissionsExt;

/// The NIC of the line, as a run builds it for a network mode and a QEMU.
fn nic_of(knows: bool, mode: &str, env: &[&str]) -> String {
    let mut argv = crate::machine::guest::qemu_argv(
        Accel::Tcg,
        512 << 20,
        Path::new("/k"),
        Path::new("/i"),
        &[],
    );
    if mode == "none" {
        no_nic(&mut argv);
    }
    with_broker(&mut argv, (mode == "broker").then_some(9999));
    with_ipv6_off(&mut argv, knows);
    let env: Vec<String> = env.iter().map(|e| e.to_string()).collect();
    let env = crate::machine::proxy::rewrite_env(&env).unwrap();
    Net {
        loopback_off: knows,
        proxy_ports: proxy_ports(&env),
    }
    .apply(&mut argv);
    let i = argv.iter().position(|a| a == "-nic").unwrap();
    argv[i + 1].clone()
}

/// One rule for each (QEMU knows the option) x (network mode) x (proxy on
/// localhost): `host-loopback=off` on the default NIC where the QEMU
/// lists it; no NIC for `none`; `restrict=on` with the broker alone, with
/// `ipv6=off` where the QEMU takes it (T-2113) and with neither
/// `host-loopback` nor a proxy forward; a proxy forward on the default
/// NIC with each QEMU, never on the gateway.
#[test]
fn the_default_nic_takes_host_loopback_off_where_the_qemu_knows_it() {
    let local = ["HTTP_PROXY=http://localhost:3128"];
    let far = ["HTTP_PROXY=http://proxy.example:3128"];
    for knows in [true, false] {
        for mode in ["default", "none", "broker"] {
            for (proxy, env) in [("localhost", &local[..]), ("remote", &far[..])] {
                let what = format!("knows={knows} mode={mode} proxy={proxy}");
                let nic = nic_of(knows, mode, env);
                let off = nic.contains(",host-loopback=off");
                let fwd = format!("guestfwd=tcp:{PROXY_ADDR}:3128-cmd:");
                match mode {
                    "none" => assert_eq!(nic, "none", "{what}"),
                    "broker" => {
                        let want = if knows {
                            ",restrict=on,ipv6=off,guestfwd=tcp:10.0.2.100:3128"
                        } else {
                            ",restrict=on,guestfwd=tcp:10.0.2.100:3128"
                        };
                        assert!(nic.contains(want), "{what}: {nic}");
                        assert!(!off && !nic.contains(PROXY_ADDR), "{what}: {nic}");
                    }
                    _ => {
                        assert!(nic.starts_with("user,model=virtio"), "{what}: {nic}");
                        assert_eq!(off, knows, "{what}: {nic}");
                        assert_eq!(nic.contains(&fwd), proxy == "localhost", "{what}: {nic}");
                        assert!(!nic.contains("restrict=on"), "{what}: {nic}");
                        assert!(!nic.contains(IPV6_OFF), "{what}: {nic}");
                        if proxy == "localhost" {
                            assert!(nic.ends_with(" 127.0.0.1:3128 [::1]:3128"), "{what}: {nic}");
                        }
                    }
                }
            }
        }
    }
}

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn fake(dir: &Scratch, name: &str, body: &str) -> PathBuf {
    let p = dir.0.join(name);
    std::fs::write(&p, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(&p, std::fs::Permissions::from_mode(0o755)).unwrap();
    p
}

/// The program is probed once, with the option on a user netdev; a program
/// that refuses it, fails, does not run, or does not end in time has no
/// option, and a program that hangs is killed at the bound.
#[test]
fn a_program_is_probed_once_and_each_failure_says_no() {
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = Scratch(std::env::temp_dir().join(format!("podvm-t2296-{n}-{:p}", &n)));
    std::fs::create_dir_all(&dir.0).unwrap();
    let count = dir.0.join("count");
    // The QEMU of podos: 0 where the netdev has the option.
    let yes = fake(
        &dir,
        "yes",
        &format!(
            "echo x >> {}\ncase \"$*\" in *'-netdev user,id=podvm-probe,host-loopback=off'*) exit 0;; esac\nexit 1",
            count.display()
        ),
    );
    // An older QEMU: it refuses the option.
    let no = fake(
        &dir,
        "no",
        "echo \"Invalid parameter 'host-loopback'\" >&2; exit 1",
    );
    let hang = fake(&dir, "hang", "exec sleep 30");
    // A QEMU that takes `ipv6=off` and no `host-loopback` (T-2113).
    let v6 = fake(
        &dir,
        "v6",
        "case \"$*\" in *'-netdev user,id=podvm-probe,ipv6=off'*) exit 0;; esac\nexit 1",
    );
    let wait = Duration::from_secs(10);
    assert!(knows_within(&yes, wait) && knows_within(&yes, wait) && knows(&yes));
    assert_eq!(std::fs::read_to_string(&count).unwrap().lines().count(), 1);
    assert!(takes_within(&v6, IPV6_OFF, wait) && !knows_within(&v6, wait));
    assert!(!takes_within(&yes, IPV6_OFF, wait) && !takes(&no, IPV6_OFF));
    assert!(!knows_within(&no, wait));
    assert!(!knows_within(&dir.0.join("missing"), wait));
    let start = Instant::now();
    assert!(!knows_within(&hang, Duration::from_millis(300)));
    assert!(
        start.elapsed() < Duration::from_secs(5),
        "{:?}",
        start.elapsed()
    );
}

/// The command of a forward: libslirp splits it as a shell does, and QEMU
/// ends an option at a `,`. A path of the program with a space, a quote or
/// a `,` stays one word, and the targets follow in order.
#[test]
fn the_relay_command_keeps_the_path_one_word() {
    let cmd = crate::broker::relay_cmd(&["127.0.0.1:1".into(), "[::1]:1".into()]);
    assert!(cmd.ends_with(" --podvm-relay 127.0.0.1:1 [::1]:1"), "{cmd}");
    for (path, want) in [
        ("/usr/bin/podvm", "/usr/bin/podvm"),
        ("/opt/my tools/podvm", "'/opt/my tools/podvm'"),
        ("/opt/it's/podvm", r"'/opt/it'\''s/podvm'"),
        ("/opt/a,b/podvm", "/opt/a,,b/podvm"),
        ("/opt/a b,c/podvm", "'/opt/a b,,c/podvm'"),
    ] {
        assert_eq!(crate::broker::quote_cmd_word(path), want, "{path}");
    }
}
