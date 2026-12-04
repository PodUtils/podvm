//! TODO/enter.md T-2009 (COORD-208, PodUtils/podvm#604): where the host has
//! no `runsc`, the runsc tier takes the pinned gVisor of the store and
//! fetches it through `pod_release::tool`. A fetch that fails, and a copy in
//! the store that fails its check, end the run with 125 and one line before
//! the image is pulled, and no file of the store runs.
//!
//! Hermetic: the proxy of each run is a closed port on the loopback, so no
//! request leaves the host.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

/// The directory of the pinned copy: the version and the first 16 digits
/// of the SHA-256 of the x86_64 archive (`pod_release::tool`).
const PINNED_DIR: &str = "tools/gvisor/20261102.0-6f6b1a8f0f4665a4";

fn podvm(store: &Path, args: &[&str]) -> (i32, String, String) {
    let proxy = "http://127.0.0.1:9";
    let out = Command::new(env!("CARGO_BIN_EXE_podvm"))
        .args(args)
        .env("PODVM_STORE", store)
        .env("PATH", "/usr/sbin:/usr/bin:/sbin:/bin")
        .env_remove("PODVM_RUNSC")
        .env_remove("PODVM_RUNSC_ARGS")
        .env_remove("RUST_BACKTRACE")
        .env_remove("NO_PROXY")
        .env_remove("no_proxy")
        .env("HTTPS_PROXY", proxy)
        .env("https_proxy", proxy)
        .env("ALL_PROXY", proxy)
        .output()
        .expect("podvm runs");
    (
        out.status.code().unwrap_or(-1),
        String::from_utf8_lossy(&out.stdout).into_owned(),
        String::from_utf8_lossy(&out.stderr).into_owned(),
    )
}

/// Each executable regular file under `dir`.
fn executables(dir: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return found;
    };
    for e in entries.flatten() {
        let p = e.path();
        let Ok(m) = std::fs::symlink_metadata(&p) else {
            continue;
        };
        if m.is_dir() {
            found.extend(executables(&p));
        } else if m.is_file() && m.permissions().mode() & 0o111 != 0 {
            found.push(p.display().to_string());
        }
    }
    found
}

#[test]
fn a_fetch_of_runsc_that_fails_ends_with_125_and_runs_nothing() {
    if std::env::consts::ARCH != "x86_64" {
        eprintln!("skip: the forged copy names the x86_64 pin");
        return;
    }
    if Path::new("/usr/bin/runsc").exists() || Path::new("/usr/sbin/runsc").exists() {
        eprintln!("skip: the host has a runsc on PATH");
        return;
    }
    let base = std::env::temp_dir().join(format!("podvm-runsc-fetch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    // (the case, a forged copy of runsc in the store)
    let cases: [(&str, bool); 2] = [
        ("an empty store", false),
        ("a forged copy in the store", true),
    ];
    let mut bad = Vec::new();
    for (i, (case, forged)) in cases.iter().enumerate() {
        let store = base.join(format!("store{i}"));
        let marker = base.join(format!("ran{i}"));
        std::fs::create_dir_all(&store).unwrap();
        if *forged {
            let dir = store.join(PINNED_DIR);
            std::fs::create_dir_all(dir.join("gvisor-bin")).unwrap();
            let runsc = dir.join("runsc");
            std::fs::write(&runsc, format!("#!/bin/sh\ntouch {}\n", marker.display())).unwrap();
            std::fs::set_permissions(&runsc, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        let (rc, out, err) = podvm(
            &store,
            &[
                "run",
                "--rm",
                "--podvm-tier=runsc",
                "mirror.gcr.io/library/alpine:3.20",
                "true",
            ],
        );
        if err.contains("denies user namespaces") {
            eprintln!(
                "skip: this host denies user namespaces, and the tier stops before the fetch"
            );
            let _ = std::fs::remove_dir_all(&base);
            return;
        }
        let lines: Vec<&str> = err
            .lines()
            .filter(|l| l.contains("gvisor 20261102.0:"))
            .collect();
        let ok = rc == 125
            && out.is_empty()
            && lines.len() == 1
            && lines[0].contains("--podvm-tier=runsc")
            && !marker.exists()
            && executables(&store.join("tools")).is_empty();
        if !ok {
            bad.push(format!("{case}: exit {rc}, stdout {out:?}, stderr {err:?}"));
        }
    }
    let _ = std::fs::remove_dir_all(&base);
    assert!(bad.is_empty(), "{bad:#?}");
}
