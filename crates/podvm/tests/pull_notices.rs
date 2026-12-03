//! TODO/machine.md T-1998 (experiment 492): `run` pulls an image with the
//! threads of the pull, and those threads print their notices to stderr
//! (here the HTTPS fallback of an insecure registry). A stderr lock that the
//! main thread held across the pull blocked each notice for ever: the run
//! printed "Pulling from" and nothing more. Each verb that pulls before it
//! runs must end within the bound, with each notice and the digest.

use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

// The test reads only some of the fields of the shared fixture.
#[allow(dead_code)]
#[path = "../../podvm-image/tests/common/registry.rs"]
mod registry;

const BOUND: Duration = Duration::from_secs(60);

#[test]
fn a_verb_that_pulls_prints_the_notices_of_the_pull_threads_and_ends() {
    let fx = registry::Fixture::start();
    let image = fx.reference();
    // Each verb that takes the pull of `run/acquire.rs`.
    let verbs: [&[&str]; 2] = [&["run", "--rm"], &["create", "--name", "t1998"]];
    for verb in verbs {
        let store = std::env::temp_dir().join(format!(
            "podvm-t1998-notices-{}-{}",
            verb[0],
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&store);
        std::fs::create_dir_all(&store).unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_podvm"))
            .args(verb)
            .args(["--insecure-registry", &fx.endpoint, &image, "true"])
            .env("PODVM_STORE", &store)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let start = Instant::now();
        let status = loop {
            if let Some(s) = child.try_wait().unwrap() {
                break Some(s);
            }
            if start.elapsed() > BOUND {
                let _ = child.kill();
                let _ = child.wait();
                break None;
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        let mut err = String::new();
        std::io::Read::read_to_string(child.stderr.as_mut().unwrap(), &mut err).unwrap();
        let _ = std::fs::remove_dir_all(&store);
        assert!(status.is_some(), "{verb:?} did not end in {BOUND:?}: {err}");
        assert!(err.contains("did not answer over HTTPS"), "{verb:?}: {err}");
        assert!(err.contains("Digest: sha256:"), "{verb:?}: {err}");
    }
    fx.shutdown();
}
