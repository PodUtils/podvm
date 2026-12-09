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
/// neither the option nor a proxy forward; a proxy forward on the default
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
                        assert!(nic.contains(",restrict=on,guestfwd=tcp:10.0.2.100:3128"), "{what}: {nic}");
                        assert!(!off && !nic.contains(PROXY_ADDR), "{what}: {nic}");
                    }
                    _ => {
                        assert!(nic.starts_with("user,model=virtio"), "{what}: {nic}");
                        assert_eq!(off, knows, "{what}: {nic}");
                        assert_eq!(nic.contains(&fwd), proxy == "localhost", "{what}: {nic}");
                        assert!(!nic.contains("restrict=on"), "{what}: {nic}");
                        if proxy == "localhost" {
                            assert!(nic.ends_with("127.0.0.1:3128"), "{what}: {nic}");
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn the_help_of_the_user_netdev_is_read_for_the_option_word() {
    for (help, want) in [
        ("user options:\n  host-loopback=<bool>\n  hostfwd=<str>\n", true),
        ("  host-loopback=on|off\n", true),
        ("user options:\n  hostfwd=<str>\n  restrict=<bool>\n", false),
        ("  no-host-loopback=<bool>\n  host-loopbackx=<bool>\n", false),
        ("", false),
    ] {
        assert_eq!(lists_option(help), want, "{help:?}");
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

/// The program is run for its help, once, and a program that does not
/// run, or that fails, has no option.
#[test]
fn a_program_is_asked_once_and_a_failure_says_no() {
    let n = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let dir = Scratch(std::env::temp_dir().join(format!("podvm-t2296-{n}-{:p}", &n)));
    std::fs::create_dir_all(&dir.0).unwrap();
    let count = dir.0.join("count");
    let yes = fake(
        &dir,
        "yes",
        &format!("echo x >> {}\necho 'host-loopback=<bool>'", count.display()),
    );
    let no = fake(&dir, "no", "echo 'hostfwd=<str>'");
    let bad = fake(&dir, "bad", "echo 'host-loopback=<bool>'; exit 1");
    assert!(knows(&yes) && knows(&yes) && knows(&yes));
    assert_eq!(std::fs::read_to_string(&count).unwrap().lines().count(), 1);
    assert!(!knows(&no));
    assert!(!knows(&bad));
    assert!(!knows(&dir.0.join("missing")));
}
