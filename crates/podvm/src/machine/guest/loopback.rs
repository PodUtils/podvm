//! TODO/machine.md T-2296 (PodUtils/podos#35): the loopback of the host
//! and the default NIC of the machine tier.
//!
//! A guest on user-mode networking reaches the services of the host on
//! `127.0.0.1` through the gateway 10.0.2.2 (T-2283). The QEMU of podos
//! (release `podos-20261208-22f8048` and later) has the option
//! `host-loopback` of `-netdev user`; `host-loopback=off` shuts that
//! route, and `hostfwd` and `guestfwd` still work. An older QEMU, or one on
//! PATH, has no such option and refuses it. QEMU 11.1 gives no help for
//! `-netdev user,help` ("Parameter 'id' is missing"), so podvm asks each
//! program once: a QEMU that accepts the option exits 0 on [`PROBE`], and
//! one that does not exits 1 with "Invalid parameter 'host-loopback'"
//! (measured on the QEMU of `podos-20261204-30d303b` and of
//! `podos-20261208-22f8048`, 2026-12-09).
//!
//! The loopback proxy of a payload used the gateway (TODO/net.md T-1665).
//! libslirp serves a `guestfwd` only on an address that is not the gateway
//! (`tcp_ctl` refuses `vhost_addr`), so the proxy has an address of its
//! own, [`PROXY_ADDR`], with a forward of its port to the loopback of the
//! host. The route is the same with each QEMU.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// The arguments that ask a QEMU for the option: a user netdev with
/// `host-loopback=off` and no machine. `-dump-vmstate` makes QEMU exit 0
/// after it made its backends, so a QEMU that knows the option ends at
/// once and one that does not refuses the netdev.
pub const PROBE: &[&str] = &[
    "-machine",
    "none",
    "-nodefaults",
    "-display",
    "none",
    "-netdev",
    "user,id=podvm-probe,host-loopback=off",
    "-dump-vmstate",
    "/dev/null",
];

/// TODO/enter.md T-2113 (PodUtils/podvm#714, requirement 2): the option
/// of a brokered NIC that shuts IPv6 of the user-mode network. The QEMU of
/// podos `podos-20261209-fdc1262` and the store QEMU 11.1.3 take it (exit 0
/// on [`probe_of`]), and refuse a bad value with "Parameter 'ipv6' expects
/// 'on' or 'off'" (measured 2026-12-10).
pub const IPV6_OFF: &str = "ipv6=off";

/// The arguments of [`PROBE`] with `option` in place of `host-loopback=off`.
fn probe_of(option: &str) -> Vec<String> {
    PROBE
        .iter()
        .map(|a| match *a {
            "user,id=podvm-probe,host-loopback=off" => format!("user,id=podvm-probe,{option}"),
            other => other.to_string(),
        })
        .collect()
}

/// The longest wait for the probe of the emulator.
const PROBE_WAIT: Duration = Duration::from_secs(10);

/// The address in the guest of a proxy of the host's loopback: inside the
/// network of the guest, not the gateway, not the broker
/// ([`crate::broker::GUEST_FORWARD`]).
pub const PROXY_ADDR: &str = "10.0.2.101";

/// Does `program` exit 0 on [`PROBE`] with `option` ([`probe_of`]) within
/// `wait`? A program that does
/// not start, does not end in time (it is killed), or exits with an error
/// says no. Its output is not read.
fn accepts(program: &Path, option: &str, wait: Duration) -> bool {
    let Ok(mut child) = Command::new(program)
        .args(probe_of(option))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
    else {
        return false;
    };
    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if start.elapsed() < wait => std::thread::sleep(Duration::from_millis(10)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

/// Does the QEMU at `program` know `host-loopback`? One probe for each
/// program in a process ([`accepts`]).
pub fn knows(program: &Path) -> bool {
    knows_within(program, PROBE_WAIT)
}

fn knows_within(program: &Path, wait: Duration) -> bool {
    takes_within(program, "host-loopback=off", wait)
}

/// Does the QEMU at `program` take `option` on a user netdev? One probe
/// for each program and option in a process ([`accepts`]).
pub fn takes(program: &Path, option: &'static str) -> bool {
    takes_within(program, option, PROBE_WAIT)
}

fn takes_within(program: &Path, option: &'static str, wait: Duration) -> bool {
    type Cache = Mutex<HashMap<(PathBuf, &'static str), bool>>;
    static CACHE: OnceLock<Cache> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    let key = (program.to_path_buf(), option);
    if let Some(known) = cache.lock().ok().and_then(|c| c.get(&key).copied()) {
        return known;
    }
    let known = accepts(program, option, wait);
    if let Ok(mut c) = cache.lock() {
        c.insert(key, known);
    }
    known
}

/// The line under `--verbose` where the QEMU lacks the option.
pub fn missing_line(verb: &str, program: &Path) -> String {
    format!(
        "podvm {verb}: machine tier: {} did not accept host-loopback=off of -netdev user in a \
         probe, so the guest still reaches the loopback of the host at 10.0.2.2; the QEMU of podos \
         podos-20261208-22f8048 or later has it (TODO/machine.md T-2296)",
        program.display()
    )
}

/// The user-mode NIC of the line.
fn nic(argv: &mut [String]) -> Option<&mut String> {
    argv.iter_mut().find(|a| a.starts_with("user,model=virtio"))
}

/// The default NIC takes `host-loopback=off` where the QEMU knows it.
/// `--podvm-net none` has no NIC (the line is `none`), and the brokered
/// NIC has `restrict=on`: neither is changed.
pub(super) fn with_host_loopback(argv: &mut [String], knows: bool) {
    if let Some(n) = nic(argv).filter(|n| knows && !n.contains("restrict=on")) {
        n.push_str(",host-loopback=off");
    }
}

/// TODO/enter.md T-2113: the brokered NIC (`restrict=on`) takes
/// [`IPV6_OFF`] where the QEMU takes it (`takes`), right after
/// `restrict=on`; each other NIC stays as it is.
pub(super) fn with_ipv6_off(argv: &mut [String], takes: bool) {
    if let Some(n) = nic(argv).filter(|n| takes && n.contains(",restrict=on")) {
        *n = n.replacen(",restrict=on", &format!(",restrict=on,{IPV6_OFF}"), 1);
    }
}

/// The line where the QEMU does not take [`IPV6_OFF`] on a brokered NIC.
pub fn no_ipv6_off_line(verb: &str, program: &Path) -> String {
    format!(
        "podvm {verb}: machine tier: {} did not accept {IPV6_OFF} of -netdev user in a probe, so \
         the brokered NIC keeps the IPv6 of the user-mode network; restrict=on still holds the \
         guest to the broker (TODO/enter.md T-2113)",
        program.display()
    )
}

/// The ports of the proxy variables that name [`PROXY_ADDR`], once each.
pub fn proxy_ports(env: &[String]) -> Vec<u16> {
    let mut ports = Vec::new();
    for e in env {
        let Some((k, v)) = e.split_once('=') else {
            continue;
        };
        if !super::super::proxy::VARS.contains(&k) {
            continue;
        }
        if let Some(p) = super::super::proxy::port_at(v, PROXY_ADDR)
            && !ports.contains(&p)
        {
            ports.push(p);
        }
    }
    ports
}

/// A forward of each proxy port to the same port of the loopback of the
/// host, one relay of podvm for each connection (as the broker has). The
/// relay tries `127.0.0.1`, then `::1`: the variable named `127.0.0.1`,
/// `localhost` or `::1`, and the rewrite keeps no host. Where the NIC is
/// `none` or has `restrict=on`, there is none.
pub(super) fn with_proxy_forwards(argv: &mut [String], ports: &[u16]) {
    if let Some(n) = nic(argv).filter(|n| !n.contains("restrict=on")) {
        for p in ports {
            let cmd = crate::broker::relay_cmd(&[format!("127.0.0.1:{p}"), format!("[::1]:{p}")]);
            n.push_str(&format!(",guestfwd=tcp:{PROXY_ADDR}:{p}-cmd:{cmd}"));
        }
    }
}

/// What a run changes on the user-mode NIC: the option, and the forwards.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Net {
    /// The QEMU knows `host-loopback`.
    pub loopback_off: bool,
    /// The ports of the proxies of the host's loopback.
    pub proxy_ports: Vec<u16>,
}

impl Net {
    /// The change for a run of `program` with the environment `env`: the
    /// program is probed once ([`knows`]).
    pub fn of(program: &Path, env: &[String]) -> Self {
        Self {
            loopback_off: knows(program),
            proxy_ports: proxy_ports(env),
        }
    }

    /// Apply the change to the line: after `no_nic` and `with_broker`, so
    /// a line with no NIC or with `restrict=on` stays as it is.
    pub(super) fn apply(&self, argv: &mut [String]) {
        with_host_loopback(argv, self.loopback_off);
        with_proxy_forwards(argv, &self.proxy_ports);
    }
}

impl super::Request<'_> {
    /// TODO/enter.md T-2113: the NIC of the run, for its isolation grade.
    pub fn nic(&self) -> podvm_probe::grade::Nic {
        podvm_probe::grade::Nic::of(self.net_none, self.broker.is_some())
    }
}

/// The NIC of a boot: none for `--podvm-net none`, the broker (with
/// [`IPV6_OFF`], or one line where the QEMU does not take it), else the
/// default NIC with the change of [`Net`]. Under `--verbose`, one line
/// where the default NIC keeps the loopback of the host open.
pub(super) fn set_nic(argv: &mut [String], r: &super::Request, qemu: &Path) {
    if r.net_none {
        super::no_nic(argv);
    }
    super::with_broker(argv, r.broker);
    if r.broker.is_some() {
        let v6 = takes(qemu, IPV6_OFF);
        with_ipv6_off(argv, v6);
        if !v6 {
            eprintln!("{}", no_ipv6_off_line(r.verb, qemu));
        }
    }
    let net = Net::of(qemu, &r.env);
    if !net.loopback_off && !r.net_none && r.broker.is_none() && r.loud {
        eprintln!("{}", missing_line(r.verb, qemu));
    }
    net.apply(argv);
}

#[cfg(test)]
#[path = "loopback_tests.rs"]
mod tests;
