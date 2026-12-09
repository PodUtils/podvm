//! The egress broker of `run --net broker` (TODO/net.md T-1665, issue 184).
//!
//! podvm hosts `pod-broker` for one run: one job, `run`, with a token of 32
//! random bytes, and a policy that allows the hosts of `--allow` on the
//! ports of `--ports` (443 where none is given). The broker listens on a
//! TCP port of the loopback and dials through the host's proxy where the
//! environment names one (the target's name goes to it), else direct. The
//! answers are the broker's: 407 without the token, 403 for a target off
//! the lists or a non-public address, 504 for a name that does not resolve,
//! 502 for a dial that fails.
//!
//! ⛔ The token never goes in argv or in a line that podvm prints: it is in
//! the payload's environment only (the password of the proxy URL).

use std::sync::Arc;
use std::time::Duration;

use pod_broker::policy::{Mode, Policy, Rule, SCHEMA};
use pod_broker::{Broker, Load, Settings, Token};

/// The job id of the run.
pub const JOB: &str = "run";
/// The address in the guest of the machine tier where the broker answers:
/// a forward of the restricted user-mode network.
pub const GUEST_FORWARD: (&str, u16) = ("10.0.2.100", 3128);
/// The hidden argument of podvm that relays one connection of a guest to
/// the broker: QEMU's `guestfwd ... cmd:` runs it for each connection, with
/// the connection on stdin and stdout.
pub const RELAY_ARG: &str = "--podvm-relay";

/// Relay stdin and stdout to the first of `addrs` that accepts, until
/// either side ends. The exit code: 1 where none accepts. The relay prints
/// nothing: its stderr is the connection of the guest.
pub fn relay(addrs: &[String]) -> i32 {
    let Some(stream) = addrs
        .iter()
        .find_map(|a| std::net::TcpStream::connect(a.as_str()).ok())
    else {
        return 1;
    };
    let Ok(mut up) = stream.try_clone() else {
        return 1;
    };
    std::thread::spawn(move || {
        let _ = std::io::copy(&mut std::io::stdin().lock(), &mut up);
        let _ = up.shutdown(std::net::Shutdown::Write);
    });
    let mut down = stream;
    let _ = std::io::copy(&mut down, &mut std::io::stdout().lock());
    0
}

/// The `cmd:` of a `guestfwd` that runs one relay of this program for each
/// connection of the guest, to the first of `targets` that accepts.
pub fn relay_cmd(targets: &[String]) -> String {
    let me = std::env::current_exe().unwrap_or_default();
    let mut cmd = format!("{} {RELAY_ARG}", quote_cmd_word(&me.to_string_lossy()));
    for t in targets {
        cmd.push(' ');
        cmd.push_str(&quote_cmd_word(t));
    }
    cmd
}

/// One word of the `cmd:` of a `guestfwd`. libslirp splits the command as
/// a shell does (`g_shell_parse_argv`), and QEMU ends an option at a `,`,
/// so a word with a space, a quote or another sign is quoted, and each `,`
/// is doubled (TODO/machine.md T-2296).
pub fn quote_cmd_word(w: &str) -> String {
    let plain = !w.is_empty()
        && w.chars()
            .all(|c| c.is_ascii_alphanumeric() || "/._+-:@%=,[]".contains(c));
    let w = if plain {
        w.to_string()
    } else {
        format!("'{}'", w.replace('\'', r"'\''"))
    };
    w.replace(',', ",,")
}

/// The ports where `--ports` gives none.
pub const DEFAULT_PORTS: &[u16] = &[443];

/// A broker that serves one run until the process ends.
pub struct Started {
    pub port: u16,
    token: String,
    /// The names of `--allow` that a fake address of `/etc/hosts` maps
    /// to: each exact name, at most 254 (TODO/net.md T-1665).
    names: Vec<String>,
}

impl Started {
    /// The proxy URL of the run at `host:port` (the loopback on a rootfs
    /// tier, the forward of the guest on the machine tier).
    pub fn url(&self, host: &str, port: u16) -> String {
        format!("http://{JOB}:{}@{host}:{port}", self.token)
    }

    /// The `/etc/hosts` lines of the fake addresses, as `--add-host`
    /// values: `NAME:198.18.0.N` with N from 1. A payload that ignores the
    /// proxy variables resolves an allowed name to one, and the handler of
    /// the syscall tier turns its `connect` into a tunnel of the broker.
    pub fn fake_hosts(&self) -> Vec<String> {
        let [a, b, c] = podvm_dispatch::FAKE_NET;
        self.names
            .iter()
            .enumerate()
            .map(|(i, n)| format!("{n}:{a}.{b}.{c}.{}", i + 1))
            .collect()
    }

    /// The variable that gives the handler the credential and the names.
    pub fn dispatch_env(&self) -> String {
        format!(
            "{}={}:{}",
            podvm_dispatch::BROKER_VAR,
            self.token,
            self.names.join(",")
        )
    }

    /// The proxy variables of the payload: each names the broker.
    pub fn env(&self, host: &str, port: u16) -> Vec<String> {
        let url = self.url(host, port);
        ["HTTP_PROXY", "HTTPS_PROXY", "http_proxy", "https_proxy"]
            .iter()
            .map(|k| format!("{k}={url}"))
            .collect()
    }
}

/// The proxy variables of `env` replaced by `with`.
pub fn replace_proxy_env(env: &mut Vec<String>, with: Vec<String>) {
    env.retain(|e| {
        let k = e.split('=').next().unwrap_or("");
        !crate::machine::proxy::VARS.contains(&k) && k != "NO_PROXY" && k != "no_proxy"
    });
    env.extend(with);
}

/// The broker of a run on a rootfs tier, or None without `--network
/// broker`. Only the syscall tier holds the payload to it there: each other
/// rung refuses, because a payload that ignores the variables would reach
/// the network directly (TODO/net.md T-1665).
pub fn for_run(
    verb: &str,
    broker: bool,
    syscall: bool,
    allow: &[String],
    ports: &[u16],
) -> Result<Option<Started>, i32> {
    if !broker {
        return Ok(None);
    }
    if !syscall {
        eprintln!(
            "podvm {verb}: --network broker needs a mechanism that holds the payload to the \
             broker: --podvm-tier=syscall (a static program; its handler refuses each other \
             connect) or --podvm-tier=machine (a guest network with only the broker). On \
             this rung a payload that ignores the proxy variables reaches the network \
             directly, so podvm refuses (TODO/net.md T-1665)"
        );
        return Err(podvm_image::error::EXIT_RUNTIME_ERROR);
    }
    start(allow, ports).map(Some).map_err(|e| {
        eprintln!("podvm {verb}: --network broker: {e} (TODO/net.md T-1665)");
        podvm_image::error::EXIT_RUNTIME_ERROR
    })
}

/// The policy of `--allow` and `--ports`.
pub fn policy(allow: &[String], ports: &[u16]) -> Policy {
    let ports = if ports.is_empty() {
        DEFAULT_PORTS.to_vec()
    } else {
        ports.to_vec()
    };
    Policy {
        schema: SCHEMA,
        mode: Mode::Allow,
        allow: allow
            .iter()
            .map(|h| Rule {
                host: h.clone(),
                path: None,
                ports: ports.clone(),
            })
            .collect(),
        deny: Vec::new(),
        // podvm gives no placeholder credential (pod-broker's TLS end,
        // podcrates `v0.78.0`, is not wired for `--net broker` yet).
        credentials: Vec::new(),
    }
}

/// The names of `allow` that a fake address can stand for: exact host
/// names (no pattern, no address), at most 254.
pub fn fake_names(allow: &[String]) -> Vec<String> {
    allow
        .iter()
        .filter(|h| {
            !h.is_empty()
                && h.contains(|c: char| c.is_ascii_alphabetic())
                && h.chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '.' || c == '-')
        })
        .take(254)
        .cloned()
        .collect()
}

fn token() -> Result<String, String> {
    let mut b = [0u8; 32];
    std::io::Read::read_exact(
        &mut std::fs::File::open("/dev/urandom").map_err(|e| format!("/dev/urandom: {e}"))?,
        &mut b,
    )
    .map_err(|e| format!("/dev/urandom: {e}"))?;
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}

/// Start the broker of a run. Err names what failed, never the token.
pub fn start(allow: &[String], ports: &[u16]) -> Result<Started, String> {
    let proxy = pod_proxy::env::proxy_from_vars("example.com", &|n| std::env::var_os(n))
        .map_err(|e| format!("the host's proxy variable: {e}"))?;
    start_with(allow, ports, proxy)
}

/// [`start`] with the upstream proxy given, not read from the
/// environment: a test gives a fixture (TODO/net.md T-1820).
pub(crate) fn start_with(
    allow: &[String],
    ports: &[u16],
    proxy: Option<pod_proxy::Proxy>,
) -> Result<Started, String> {
    let token = token()?;
    let settings = Settings {
        // The host's proxy resolves the name; an allowlist of a proxy-only
        // host takes names, not addresses (pod-broker, `names_upstream`).
        names_upstream: proxy.is_some(),
        ..Settings::default()
    };
    let resolve: Arc<dyn pod_core::Resolve> = Arc::new(pod_proxy::resolve::System::new());
    let dial = pod_broker::upstream("podvm", proxy, resolve.clone());
    let broker = Arc::new(Broker::new(settings, resolve, dial));
    broker
        .load(Load::new(
            JOB,
            Token::new(token.clone()),
            Duration::from_secs(24 * 3600),
            policy(allow, ports),
        ))
        .map_err(|e| format!("the policy of --allow and --ports: {}", e.chain()))?;
    let listener =
        std::net::TcpListener::bind("127.0.0.1:0").map_err(|e| format!("127.0.0.1: {e}"))?;
    let port = listener
        .local_addr()
        .map_err(|e| format!("127.0.0.1: {e}"))?
        .port();
    listener
        .set_nonblocking(true)
        .map_err(|e| format!("127.0.0.1:{port}: {e}"))?;
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| format!("the runtime of the broker: {e}"))?;
    std::thread::Builder::new()
        .name("podvm-broker".into())
        .spawn(move || {
            runtime.block_on(async move {
                if let Ok(l) = tokio::net::TcpListener::from_std(listener) {
                    let _ = broker.serve_tcp(l).await;
                }
            })
        })
        .map_err(|e| format!("the thread of the broker: {e}"))?;
    Ok(Started {
        port,
        token,
        names: fake_names(allow),
    })
}

#[cfg(test)]
#[path = "broker/upstream_tests.rs"]
mod upstream_tests; // TODO/net.md T-1820

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_exact_allowed_name_gets_a_fake_address() {
        let allow: Vec<String> = [
            "example.com",
            "*.example.org",
            "10.0.0.1",
            "api-1.example.net",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        assert_eq!(fake_names(&allow), ["example.com", "api-1.example.net"]);
        let s = Started {
            port: 1,
            token: "ab12".into(),
            names: fake_names(&allow),
        };
        assert_eq!(
            s.fake_hosts(),
            ["example.com:198.18.0.1", "api-1.example.net:198.18.0.2"]
        );
        assert_eq!(
            s.dispatch_env(),
            "PODVM_DISPATCH_BROKER=ab12:example.com,api-1.example.net"
        );
    }

    #[test]
    fn the_policy_allows_each_host_on_the_ports() {
        let p = policy(&["example.com".into(), "*.example.org".into()], &[]);
        assert_eq!(p.mode, Mode::Allow);
        assert_eq!(p.allow.len(), 2);
        assert_eq!(p.allow[0].ports, vec![443]);
        let p = policy(&["example.com".into()], &[80, 443]);
        assert_eq!(p.allow[0].ports, vec![80, 443]);
    }

    #[test]
    fn the_url_holds_the_token_only_as_the_password() {
        let s = Started {
            port: 1,
            token: "0123456789abcdef0123456789abcdef".into(),
            names: Vec::new(),
        };
        assert_eq!(
            s.url("10.0.2.100", 3128),
            "http://run:0123456789abcdef0123456789abcdef@10.0.2.100:3128"
        );
        assert_eq!(s.env("127.0.0.1", 9).len(), 4);
    }
}
