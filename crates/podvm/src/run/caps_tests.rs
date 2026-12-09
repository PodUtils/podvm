//! PodUtils/podvm#751 ask 3: `--cap-add`, `--cap-drop` and `--privileged`
//! give the capability set of the payload, as docker's
//! `TweakCapabilities`, and each `Plan` of a payload carries it.

use super::*;
use podvm_enter::caps::CapSet;

fn v(xs: &[&str]) -> Vec<String> {
    xs.iter().map(|s| s.to_string()).collect()
}

const DOCKER: u64 = CapSet::DOCKER.bits();
const ALL: u64 = CapSet::ALL.bits();
const NET_ADMIN: u64 = 1 << 12;
const CHOWN: u64 = 1;
const SYS_ADMIN: u64 = 1 << 21;

/// A row: the flags, and the set or the exit code of the refusal.
type Row = (&'static [&'static str], Result<Option<u64>, i32>);

/// The flags of a run and the set that they give: `Ok(None)` is no ask
/// (the entry gives docker's default where it can), `Err` the exit code
/// of the refusal.
#[test]
fn the_flags_give_docker_s_capability_set() {
    #[rustfmt::skip]
    let table: &[Row] = &[
        (&[], Ok(None)),
        (&["--cap-drop", "ALL"], Ok(Some(0))),
        (&["--cap-drop=all"], Ok(Some(0))),
        (&["--cap-drop", "ALL", "--cap-add", "NET_ADMIN"], Ok(Some(NET_ADMIN))),
        (&["--cap-add", "NET_ADMIN", "--cap-drop", "ALL"], Ok(Some(NET_ADMIN))),
        (&["--cap-add", "NET_ADMIN"], Ok(Some(DOCKER | NET_ADMIN))),
        (&["--cap-add", "cap_net_admin"], Ok(Some(DOCKER | NET_ADMIN))),
        (&["--cap-add=CAP_NET_ADMIN"], Ok(Some(DOCKER | NET_ADMIN))),
        (&["--cap-add", "Net_Admin"], Ok(Some(DOCKER | NET_ADMIN))),
        (&["--cap-drop", "CHOWN"], Ok(Some(DOCKER & !CHOWN))),
        (&["--cap-drop", "chown", "--cap-add", "CAP_CHOWN"], Ok(Some(DOCKER))),
        (&["--cap-add", "ALL"], Ok(Some(ALL))),
        (&["--cap-add", "all", "--cap-drop", "SYS_ADMIN"], Ok(Some(ALL & !SYS_ADMIN))),
        (&["--privileged"], Ok(Some(ALL))),
        (&["--privileged=true"], Ok(Some(ALL))),
        (&["--privileged=false"], Ok(None)),
        (&["--privileged", "--cap-drop", "ALL"], Ok(Some(ALL))),
        (&["--cap-add", "FOO"], Err(EXIT_FLAG_ERROR)),
        (&["--cap-drop", "CAP_FOO"], Err(EXIT_FLAG_ERROR)),
        (&["--cap-add", "CAP_ALL"], Err(EXIT_FLAG_ERROR)),
        (&["--cap-add", ""], Err(EXIT_FLAG_ERROR)),
        (&["--privileged", "--cap-add", "FOO"], Err(EXIT_FLAG_ERROR)),
    ];
    for (flags, want) in table {
        let mut a = flags.to_vec();
        a.extend_from_slice(&["img", "true"]);
        let got = parse::parse("run", &v(&a)).map(|o| {
            let set = o
                .hardening
                .caps()
                .unwrap_or_else(|e| panic!("{flags:?}: {e}"));
            set.map(CapSet::bits)
        });
        assert_eq!(&got, want, "{flags:?}");
        // `create` takes the flags of `run`, and the record keeps them.
        let got =
            parse::parse("create", &v(&a)).map(|o| o.hardening.caps().unwrap().map(CapSet::bits));
        assert_eq!(&got, want, "create {flags:?}");
    }
}

/// The files of a `Plan` of a payload, and the `caps` of each other one
/// with its reason. A `Plan` literal of a file of the workspace that is
/// not a test holds a `caps` of the run (`caps.caps`), or it is here.
const KEEPS_THE_SETS: &[(&str, &str)] = &[(
    "crates/podvm/src/complete/strict.rs",
    "a step of the completion is podvm's, not the payload",
)];

/// Each `Plan` of a payload carries the set of its run: no literal of the
/// workspace gives `caps: None` but those of [`KEEPS_THE_SETS`].
#[test]
fn each_plan_of_a_payload_carries_the_capability_set() {
    let crates = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    let mut dirs = vec![crates.clone()];
    while let Some(d) = dirs.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            let p = e.path();
            let name = e.file_name().to_string_lossy().into_owned();
            if p.is_dir() && name != "tests" && name != "target" {
                dirs.push(p);
            } else if name.ends_with(".rs") && !name.ends_with("tests.rs") {
                files.push(p);
            }
        }
    }
    let mut seen = 0;
    for f in files {
        let text = std::fs::read_to_string(&f).unwrap();
        // The part of the file before its unit tests.
        let text = text.split("#[cfg(test)]\nmod tests {").next().unwrap_or("");
        let rel = f
            .strip_prefix(&crates)
            .unwrap()
            .to_string_lossy()
            .into_owned();
        let rel = format!("crates/{rel}");
        for (at, _) in text.match_indices("Plan {\n") {
            let body = &text[at..];
            let body = &body[..body
                .find("\n    };")
                .or(body.find("\n        };"))
                .unwrap_or(body.len())];
            let Some(line) = body.lines().find(|l| l.trim_start().starts_with("caps:")) else {
                continue;
            };
            seen += 1;
            let keeps = line.trim_start().starts_with("caps: None");
            let allowed = KEEPS_THE_SETS.iter().any(|(p, _)| *p == rel);
            assert_eq!(keeps, allowed, "{rel}: {}", line.trim());
        }
    }
    // foreground, the launcher, exec of a run, exec of an image, strict.
    assert!(seen >= 5, "{seen} plans");
}
