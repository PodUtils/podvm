//! TODO/cli.md T-2250 (QA-B43-04, QA-B43-06): each flag of docker's `run`
//! and each global flag of docker has a row, and each value that podvm
//! takes as docker's default is named by the note of its row.

use super::*;

/// The flags of `docker run --help` of docker 28 (and `create`'s, which
/// are the same less `-d`, `--detach-keys` and `--sig-proxy`), each
/// spelling. A flag that docker adds gets a row here and in the table.
const DOCKER_RUN: &[&str] = &[
    "--add-host",
    "--annotation",
    "-a",
    "--attach",
    "--blkio-weight",
    "--blkio-weight-device",
    "--cap-add",
    "--cap-drop",
    "--cgroup-parent",
    "--cgroupns",
    "--cidfile",
    "--cpu-count",
    "--cpu-percent",
    "--cpu-period",
    "--cpu-quota",
    "--cpu-rt-period",
    "--cpu-rt-runtime",
    "-c",
    "--cpu-shares",
    "--cpus",
    "--cpuset-cpus",
    "--cpuset-mems",
    "-d",
    "--detach",
    "--detach-keys",
    "--device",
    "--device-cgroup-rule",
    "--device-read-bps",
    "--device-read-iops",
    "--device-write-bps",
    "--device-write-iops",
    "--disable-content-trust",
    "--dns",
    "--dns-opt",
    "--dns-option",
    "--dns-search",
    "--domainname",
    "--entrypoint",
    "-e",
    "--env",
    "--env-file",
    "--expose",
    "--gpus",
    "--group-add",
    "--health-cmd",
    "--health-interval",
    "--health-retries",
    "--health-start-interval",
    "--health-start-period",
    "--health-timeout",
    "--help",
    "-h",
    "--hostname",
    "--init",
    "-i",
    "--interactive",
    "--io-maxbandwidth",
    "--io-maxiops",
    "--ip",
    "--ip6",
    "--ipc",
    "--isolation",
    "--kernel-memory",
    "-l",
    "--label",
    "--label-file",
    "--link",
    "--link-local-ip",
    "--log-driver",
    "--log-opt",
    "--mac-address",
    "-m",
    "--memory",
    "--memory-reservation",
    "--memory-swap",
    "--memory-swappiness",
    "--mount",
    "--name",
    "--network",
    "--net",
    "--network-alias",
    "--net-alias",
    "--no-healthcheck",
    "--oom-kill-disable",
    "--oom-score-adj",
    "--pid",
    "--pids-limit",
    "--platform",
    "--privileged",
    "-p",
    "--publish",
    "-P",
    "--publish-all",
    "--pull",
    "-q",
    "--quiet",
    "--read-only",
    "--restart",
    "--rm",
    "--runtime",
    "--security-opt",
    "--shm-size",
    "--sig-proxy",
    "--stop-signal",
    "--stop-timeout",
    "--storage-opt",
    "--sysctl",
    "--tmpfs",
    "-t",
    "--tty",
    "--ulimit",
    "--use-api-socket",
    "-u",
    "--user",
    "--userns",
    "--uts",
    "-v",
    "--volume",
    "--volume-driver",
    "--volumes-from",
    "-w",
    "--workdir",
];

/// The global flags of `docker --help`, less `-h` and `-v`, which podvm
/// reads as its own help and version.
const DOCKER_GLOBAL: &[&str] = &[
    "--config",
    "-c",
    "--context",
    "-D",
    "--debug",
    "-H",
    "--host",
    "-l",
    "--log-level",
    "--tls",
    "--tlscacert",
    "--tlscert",
    "--tlskey",
    "--tlsverify",
];

#[test]
fn each_flag_of_docker_run_and_each_global_flag_has_a_row() {
    let mut missing = Vec::new();
    for (verb, flags) in [
        ("run", DOCKER_RUN),
        ("create", DOCKER_RUN),
        ("docker", DOCKER_GLOBAL),
    ] {
        for f in flags {
            if flag(verb, f).is_none() {
                missing.push(format!("{verb} {f}"));
            }
        }
    }
    assert!(missing.is_empty(), "no row: {}", missing.join(", "));
}

/// The table of defaults, its rows and the parser agree: each entry has a
/// row whose note names docker's default and each value; each value is
/// taken and changes nothing; another value is refused.
#[test]
fn docker_defaults_are_taken_and_named_by_their_rows() {
    let mut bad = Vec::new();
    for d in DOCKER_DEFAULTS {
        let long = d.flag.split(',').map(str::trim).next_back().unwrap();
        let Some(row) = flag(d.verb, long) else {
            bad.push(format!("{} {long}: no row", d.verb));
            continue;
        };
        if !row.note.contains("docker's default") {
            bad.push(format!(
                "{} {long}: the note does not say docker's default",
                d.verb
            ));
        }
        for v in d.values {
            if !row.note.contains(v) {
                bad.push(format!("{} {long}: the note does not name {v}", d.verb));
            }
            let words: Vec<String> = match d.takes {
                Takes::Bool => vec![format!("{long}={v}")],
                Takes::Value => vec![long.to_string(), v.to_string(), "img".into()],
            };
            let want = if d.takes == Takes::Bool { 1 } else { 2 };
            if docker_default(d.verb, &words) != Some(Ok(want)) {
                bad.push(format!("{} {words:?}: not taken", d.verb));
            }
        }
        let other = vec![format!("{long}=no-such-value")];
        if docker_default(d.verb, &other) != Some(Err(podvm_image::error::EXIT_FLAG_ERROR)) {
            bad.push(format!("{} {other:?}: not refused", d.verb));
        }
    }
    assert!(docker_default("run", &["--rm".to_string()]).is_none());
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}

/// `expand` keeps the value of a boolean of the defaults (`=false` of a
/// flag whose default is true is refused, not dropped), and drops `=false`
/// of each other boolean, as docker's default.
#[test]
fn expand_keeps_the_value_of_a_boolean_default() {
    let v = |a: &[&str]| a.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let got = expand("run", &v(&["--sig-proxy=false", "img"])).unwrap();
    assert_eq!(got, v(&["--sig-proxy=false", "img"]));
    let got = expand("run", &v(&["--init=false", "--sig-proxy", "-it", "img"])).unwrap();
    assert_eq!(got, v(&["--sig-proxy", "-i", "-t", "img"]));
    let got = expand("run", &v(&["--restart=no", "img"])).unwrap();
    assert_eq!(got, v(&["--restart", "no", "img"]));
}
