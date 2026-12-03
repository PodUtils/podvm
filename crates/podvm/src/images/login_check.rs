//! TODO/cli.md T-2070 (OR-B38-08): what `podvm login` does with the
//! answer of the registry to the check of the login.

use super::*;

/// What `login` does with the answer of the registry: store the login or
/// not, and the exit code where it does not. It prints the line of each
/// answer on stderr. docker stores no login that the registry refused or
/// did not check, and exits 1 for both; a registry that asks for no login
/// takes it, as docker's.
pub(super) fn login_verdict(
    server: &str,
    checked: &podvm_image::Result<podvm_image::registry::Ping>,
) -> (bool, i32) {
    use podvm_image::registry::Ping;
    match checked {
        Ok(Ping::Authenticated) => (true, 0),
        Ok(Ping::Anonymous) => {
            eprintln!(
                "podvm login: {server} asks for no login, so it checked no password; the login \
                 is stored"
            );
            (true, 0)
        }
        Err(podvm_image::Error::Image(f)) if f.class == pod_core::Class::Refused => {
            eprintln!("podvm login: {server} refused the login, and podvm stored nothing: {f}");
            (false, EXIT_CLI_ERROR)
        }
        Err(e) => {
            eprintln!("podvm login: the login was not checked, and podvm stored nothing: {e}");
            (false, EXIT_CLI_ERROR)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    /// TODO/cli.md T-2070 (OR-B38-08): `login` stores a login only where the
    /// registry took it (`Client::ping` of podcrates `v0.88.0`, T-1580,
    /// PodUtils/podvm#692 ask 1). One table of the answers of `GET /v2/`: a
    /// refusal and a registry that did not answer store nothing and exit 1, as
    /// docker's; an open registry stores it.
    #[test]
    fn login_stores_only_a_login_that_the_registry_took() {
        use pod_core::{Class, Failure, Stage};
        use podvm_image::registry::Ping;
        let fail = |stage, class, text: &str| {
            Err(podvm_image::Error::Image(Failure::new(
                stage,
                class,
                text.to_string(),
            )))
        };
        let rows: Vec<(&str, podvm_image::Result<Ping>, (bool, i32))> = vec![
            ("taken", Ok(Ping::Authenticated), (true, 0)),
            ("open", Ok(Ping::Anonymous), (true, 0)),
            (
                "refused",
                fail(Stage::Registry, Class::Refused, "HTTP 401: UNAUTHORIZED"),
                (false, EXIT_CLI_ERROR),
            ),
            (
                "unreached",
                fail(
                    Stage::Dns,
                    Class::Unavailable,
                    "no.such.host.invalid has no address",
                ),
                (false, EXIT_CLI_ERROR),
            ),
            (
                "transport",
                Err(podvm_image::Error::Oci("the transport failed".into())),
                (false, EXIT_CLI_ERROR),
            ),
        ];
        for (name, checked, want) in rows {
            assert_eq!(login_verdict("reg.example", &checked), want, "{name}");
        }
    }

    /// The endpoint of the check of `login`: each name of Docker Hub is its
    /// endpoint, and each other SERVER is its host with no scheme or path.
    #[test]
    fn login_checks_the_endpoint_of_its_server() {
        use podvm_image::registry::login_endpoint;
        for (server, want) in [
            ("https://index.docker.io/v1/", "registry-1.docker.io"),
            ("index.docker.io", "registry-1.docker.io"),
            ("docker.io", "registry-1.docker.io"),
            ("registry-1.docker.io", "registry-1.docker.io"),
            ("ghcr.io", "ghcr.io"),
            ("https://localhost:5000/v2/", "localhost:5000"),
            ("reg.example:443", "reg.example:443"),
        ] {
            assert_eq!(login_endpoint(server), want, "{server}");
        }
    }
}
