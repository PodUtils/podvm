//! TODO/cli.md T-2180 (QA-B42-19 of the twelfth outside pass): a run with
//! `--rm` whose podvm (or launcher) a SIGKILL ends leaves no record. podvm
//! runs no code after a SIGKILL, so the next command that reads the table
//! removes the record and its tree: the owner of a record is a lock that its
//! process holds for its whole life (pod-supervise), not a pid, and the
//! reconcile calls a record whose lock is free `Dead`. Before, `ps -a`
//! listed such a record `Dead` for ever, and its name stayed in use.
//!
//! One table: the shape of the run, the process that the SIGKILL ends, and
//! whether the record stays. A run with no `--rm` keeps its `Dead` record,
//! as before. The image is the one of the host's programs (`host_image`);
//! the test skips where the host lacks them.

mod host_image;
use host_image::{podvm, text};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const IMAGE: &str = "localhost/qab4219:1";

/// The state of the record named `name` in the table, or `None`.
fn record(store: &std::path::Path, name: &str) -> Option<serde_json::Value> {
    let t: serde_json::Value =
        serde_json::from_slice(&std::fs::read(store.join("containers.json")).ok()?).ok()?;
    t["containers"]
        .as_array()?
        .iter()
        .find(|c| c["name"] == name)
        .cloned()
}

/// Wait up to 20 s for `ok`.
fn until(mut ok: impl FnMut() -> bool) -> bool {
    let end = Instant::now() + Duration::from_secs(20);
    while Instant::now() < end {
        if ok() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    false
}

#[test]
fn a_record_of_rm_whose_owner_a_sigkill_ended_is_removed_by_the_next_command() {
    let Some(tar) = host_image::layout(IMAGE, &["sleep"]) else {
        eprintln!("QA-B42-19: this host has no glibc or dash at the x86_64 paths; skipped");
        return;
    };
    let (dir, store) = host_image::store_with("qab4219", tar);
    let trees = || {
        std::fs::read_dir(store.join("trees"))
            .map(|d| {
                d.filter_map(|e| e.ok())
                    .filter(|e| !e.file_name().to_string_lossy().starts_with('.'))
                    .count()
            })
            .unwrap_or(0)
    };
    let warm = podvm(&store, &["run", "--rm", IMAGE, "sh", "-c", "exit 0"]);
    assert!(warm.status.success(), "{}", text(&warm.stderr));
    let before = trees();
    // (the run, its name, the SIGKILL ends the launcher (not podvm), the
    // record stays)
    let rows: [(&[&str], &str, bool, bool); 3] = [
        (&["run", "--rm"], "k-fg-rm", false, false),
        (&["run"], "k-fg-kept", false, true),
        (&["run", "-d", "--rm"], "k-bg-rm", true, false),
    ];
    let mut bad = Vec::new();
    for (run, name, launcher, stays) in rows {
        let mut args: Vec<&str> = run.to_vec();
        args.extend(["--name", name, IMAGE, "sleep", "300"]);
        let mut child = Command::new(env!("CARGO_BIN_EXE_podvm"))
            .env("PODVM_SPARE_TREE", "0")
            .env("PODVM_STORE", &store)
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let running = until(|| record(&store, name).is_some_and(|c| c["state"] == "running"));
        if !running {
            let _ = child.kill();
            let out = child.wait_with_output().unwrap();
            bad.push(format!("{name}: never running: {}", text(&out.stderr)));
            continue;
        }
        if launcher {
            let _ = child.wait();
            let pid = record(&store, name).and_then(|c| c["launcher_pid"].as_i64());
            match pid {
                Some(p) => {
                    let _ = Command::new("kill").args(["-9", &p.to_string()]).status();
                }
                None => {
                    bad.push(format!("{name}: no launcher_pid"));
                    continue;
                }
            }
        } else {
            let _ = child.kill();
            let _ = child.wait();
        }
        // The next command: `ps -a`, until the owner is gone.
        let gone = until(|| {
            let ps = text(&podvm(&store, &["ps", "-a"]).stdout);
            if stays {
                ps.contains(name) && ps.contains("Dead")
            } else {
                !ps.contains(name)
            }
        });
        let left = record(&store, name);
        if !gone || left.is_some() != stays {
            bad.push(format!("{name}: after the SIGKILL the record is {left:?}"));
        }
        if !stays && trees() != before {
            bad.push(format!("{name}: {} trees, want {before}", trees()));
        }
        if !stays {
            // The name is free again.
            let again = podvm(
                &store,
                &["run", "--rm", "--name", name, IMAGE, "sh", "-c", "exit 0"],
            );
            if !again.status.success() {
                bad.push(format!(
                    "{name}: the name stays in use: {}",
                    text(&again.stderr)
                ));
            }
        } else {
            let _ = podvm(&store, &["rm", "-f", name]);
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
