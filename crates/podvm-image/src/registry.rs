//! `TODO/image.md` T-0201: the registry client is `pod_oci::registry`;
//! podvm gives it its transport ([`crate::net`]), its trust
//! ([`crate::tls`]), its logins ([`crate::credentials`]), its policy and the
//! file-size ceiling of the process.

use std::sync::Arc;

pub use pod_oci::registry::*;

use crate::error::{Error, Result};
use crate::transport::Policy;

/// The client of one pull, or of one fetch worker, over the proxy of the
/// process environment.
///
/// ⛔ Each request verifies with podvm's own configuration
/// ([`crate::tls::client_config`]); the one that does not is reached only
/// for a registry that the caller named insecure ([`Policy`]). A move to
/// plain HTTP is a line on stderr, `podvm: ...`.
pub fn client(policy: Policy) -> Result<Client> {
    let (config, _roots) = crate::tls::client_config();
    let (unverified, _) = crate::tls::client_config_unverified();
    let refused = |e: String| Error::Http {
        what: "the transport".into(),
        detail: e,
    };
    let env = crate::net::environment(&|n| std::env::var_os(n));
    let dialer = crate::net::dialer(env)
        .map_err(|e| refused(format!("the runtime of the HTTP client: {e}")))?;
    let context = Arc::new(pod_tls::Context::new(
        Arc::new(rustls::crypto::ring::default_provider()),
        pod_tls::Settings::new(pod_tls::Words::new("podvm")),
    ));
    let http =
        pod_proxy::blocking::Client::new(context, &dialer).with_user_agent(crate::net::USER_AGENT);
    let verified = pod_tls::Trust::caller(config).map_err(|e| refused(e.to_string()))?;
    let unverified = pod_tls::Trust::caller(unverified).map_err(|e| refused(e.to_string()))?;
    Ok(Client::new(http, verified)
        .with_policy(policy)
        .with_insecure(unverified)
        .with_logins(Arc::new(crate::credentials::files()))
        .with_events(Arc::new(|e: pod_core::Event| {
            use std::io::Write;
            let line = format!("podvm: {e}");
            if first_time(&line) {
                let _ = writeln!(std::io::stderr(), "{line}");
            }
        }))
        .with_file_ceiling(crate::space::file_ceiling()))
}

/// TODO/cli.md T-2250 (QA-B43-09): a line of the clients of a process
/// prints once. A pull makes one client for each fetch worker, and each
/// finds the plain HTTP of an insecure registry for itself: the same line
/// printed three times. Past 256 lines each line prints (a bound, not a
/// cache of a long process).
fn first_time(line: &str) -> bool {
    static SEEN: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());
    let Ok(mut seen) = SEEN.lock() else {
        return true;
    };
    if seen.iter().any(|l| l == line) {
        return false;
    }
    if seen.len() < 256 {
        seen.push(line.to_string());
    }
    true
}

#[cfg(test)]
#[test]
fn a_line_of_the_clients_prints_once() {
    let line = format!("podvm: t2250 {}", std::process::id());
    assert!(first_time(&line));
    assert!(!first_time(&line));
    assert!(first_time(&format!("{line} other")));
}

/// The host of the `/v2/` requests for the SERVER of `podvm login`: the
/// host of SERVER with no scheme and no path, and the endpoint of Docker
/// Hub for each of its names (`https://index.docker.io/v1/`, `docker.io`).
pub fn login_endpoint(server: &str) -> String {
    use pod_oci::reference::{DEFAULT_DOMAIN, DEFAULT_ENDPOINT, HUB_ALIASES};
    let host = crate::credentials::server_host(server);
    if host == DEFAULT_DOMAIN || host == DEFAULT_ENDPOINT || HUB_ALIASES.contains(&host) {
        DEFAULT_ENDPOINT.to_string()
    } else {
        host.to_string()
    }
}

/// The login that `podvm login` checks, for each host that the check asks:
/// the registry and the token realm that its challenge names, as docker
/// sends it to both.
struct Checked(crate::credentials::Credential);

impl crate::credentials::Logins for Checked {
    fn lookup(&self, _host: &str) -> pod_oci::Result<Option<crate::credentials::Credential>> {
        Ok(Some(self.0.clone()))
    }
}

/// `podvm login`: `GET /v2/` of the registry of `server` with this login,
/// before podvm stores it (TODO/cli.md T-2070, OR-B38-08; podcrates
/// `v0.88.0`, `Client::ping`, T-1580, PodUtils/podvm#692 ask 1). `Err` of
/// class `Refused` is a login that the registry refused; each other `Err`
/// is a registry that did not answer.
pub fn check_login(server: &str, username: &str, password: &str) -> Result<Ping> {
    let policy = crate::transport::resolve(&[], None)?;
    let login = crate::credentials::Credential {
        username: username.to_string(),
        password: password.to_string(),
    };
    let mut client = client(policy)?.with_logins(Arc::new(Checked(login)));
    Ok(client.ping(&login_endpoint(server))?)
}
