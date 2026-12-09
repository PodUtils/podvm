//! TODO/machine.md T-2296 (PodUtils/podos#35): the loopback of the host
//! and the default NIC of the machine tier.
//!
//! A guest on user-mode networking reaches the services of the host on
//! `127.0.0.1` through the gateway 10.0.2.2 (T-2283). The QEMU of podos
//! (release `podos-20261208-22f8048` and later) has the option
//! `host-loopback` of `-netdev user`; `host-loopback=off` shuts that
//! route, and `hostfwd` and `guestfwd` still work. An older QEMU, or one on
//! PATH, has no such option and rejects it, so podvm reads
//! `-netdev user,help` once for each program and adds the option only
//! where the QEMU lists it.
//!
//! The loopback proxy of a payload used the gateway (TODO/net.md T-1665).
//! libslirp serves a `guestfwd` only on an address that is not the gateway
//! (`tcp_ctl` refuses `vhost_addr`), so the proxy has an address of its
//! own, [`PROXY_ADDR`], with a forward of its port to the loopback of the
//! host. The route is the same with each QEMU.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// The word that `-netdev user,help` lists where the QEMU has the option.
pub const OPTION: &str = "host-loopback";

/// The longest wait for the help of the emulator.
const HELP_WAIT: Duration = Duration::from_secs(10);

/// The most bytes read from the help.
const HELP_MAX: u64 = 1 << 20;

/// The address in the guest of a proxy of the host's loopback: inside the
/// network of the guest, not the gateway, not the broker
/// ([`crate::broker::GUEST_FORWARD`]).
pub const PROXY_ADDR: &str = "10.0.2.101";

/// Does the text of `-netdev user,help` list the option? One word of a
/// line, as `host-loopback=on|off`; a longer word (`host-loopbackx`) is
/// another option.
pub fn lists_option(help: &str) -> bool {
    help.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-' || c == '_'))
        .any(|w| w == OPTION)
}

/// The help of `program` for the user netdev, or none where it does not
/// run, does not end in time, or exits with an error.
fn help_of(program: &Path) -> Option<String> {
    let mut child = Command::new(program)
        .args(["-netdev", "user,help"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    let read = |s: Option<Box<dyn Read + Send>>| {
        std::thread::spawn(move || {
            let mut text = String::new();
            if let Some(s) = s {
                let mut buf = Vec::new();
                let _ = s.take(HELP_MAX).read_to_end(&mut buf);
                text = String::from_utf8_lossy(&buf).into_owned();
            }
            text
        })
    };
    let out = read(child.stdout.take().map(|s| Box::new(s) as _));
    let err = read(child.stderr.take().map(|s| Box::new(s) as _));
    let start = Instant::now();
    let done = loop {
        match child.try_wait() {
            Ok(Some(status)) => break status.success(),
            Ok(None) if start.elapsed() < HELP_WAIT => {
                std::thread::sleep(Duration::from_millis(10))
            }
            _ => break false,
        }
    };
    if child.try_wait().ok().flatten().is_none() {
        let _ = child.kill();
        let _ = child.wait();
    }
    let (o, e) = (out.join().unwrap_or_default(), err.join().unwrap_or_default());
    done.then(|| format!("{o}\n{e}"))
}

/// Does the QEMU at `program` know `host-loopback`? One run of the help
/// for each program in a process; a failed run says no.
pub fn knows(program: &Path) -> bool {
    static CACHE: OnceLock<Mutex<HashMap<PathBuf, bool>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(known) = cache.lock().ok().and_then(|c| c.get(program).copied()) {
        return known;
    }
    let known = help_of(program).is_some_and(|h| lists_option(&h));
    if let Ok(mut c) = cache.lock() {
        c.insert(program.to_path_buf(), known);
    }
    known
}

/// The line under `--verbose` where the QEMU lacks the option.
pub fn missing_line(verb: &str, program: &Path) -> String {
    format!(
        "podvm {verb}: machine tier: {} has no host-loopback option of -netdev user, so the guest \
         still reaches the loopback of the host at 10.0.2.2; the QEMU of podos \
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
        if let Some(p) = super::super::proxy::port_at(v, PROXY_ADDR) {
            if !ports.contains(&p) {
                ports.push(p);
            }
        }
    }
    ports
}

/// A forward of each proxy port to the same port of the loopback of the
/// host, one relay of podvm for each connection (as the broker has).
/// Where the NIC is `none` or has `restrict=on`, there is none.
pub(super) fn with_proxy_forwards(argv: &mut [String], ports: &[u16]) {
    let me = std::env::current_exe().unwrap_or_default();
    if let Some(n) = nic(argv).filter(|n| !n.contains("restrict=on")) {
        for p in ports {
            n.push_str(&format!(
                ",guestfwd=tcp:{PROXY_ADDR}:{p}-cmd:{} {} 127.0.0.1:{p}",
                me.display(),
                crate::broker::RELAY_ARG
            ));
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
    /// help of the program is read once ([`knows`]).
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

#[cfg(test)]
#[path = "loopback_tests.rs"]
mod tests;
