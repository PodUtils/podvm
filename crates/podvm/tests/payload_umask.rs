//! TODO/cli.md T-2180 (QA-B42-09 of the twelfth outside pass): the payload
//! gets the umask 0022 of docker, whatever the caller's umask is, on each
//! verb that starts one. Before, it took the caller's (0002 on the machine
//! of the pass). The caller here has 0077, so that the old fault shows.
//! The image is the one of the host's programs (`host_image`); the test
//! skips where the host lacks them.

mod host_image;
use host_image::text;
use std::process::Command;

const IMAGE: &str = "localhost/qab4209:1";

#[test]
fn the_payload_gets_the_umask_of_docker_on_each_verb() {
    let Some(tar) = host_image::layout(IMAGE, &["sleep"]) else {
        eprintln!("QA-B42-09: this host has no glibc or dash at the x86_64 paths; skipped");
        return;
    };
    let (dir, store) = host_image::store_with("qab4209", tar);
    let bin = env!("CARGO_BIN_EXE_podvm");
    // (the shape, the script after `umask 077`: $P is podvm)
    let rows: [(&str, &str); 4] = [
        ("run", r#"$P run --rm "$I" sh -c umask"#),
        (
            "run -d",
            r#"$P run -d --name um-d "$I" sh -c umask >/dev/null && $P wait um-d >/dev/null && $P logs um-d; $P rm -f um-d >/dev/null"#,
        ),
        (
            "create, start",
            r#"$P create --name um-c "$I" sh -c umask >/dev/null && $P start um-c >/dev/null && $P wait um-c >/dev/null && $P logs um-c; $P rm -f um-c >/dev/null"#,
        ),
        (
            "exec",
            r#"$P run -d --name um-e "$I" sleep 30 >/dev/null && $P exec um-e sh -c umask; $P rm -f um-e >/dev/null"#,
        ),
    ];
    let mut bad = Vec::new();
    for (shape, script) in rows {
        let o = Command::new("sh")
            .args(["-c", &format!("umask 077; {script}")])
            .env("P", bin)
            .env("I", IMAGE)
            .env("PODVM_STORE", &store)
            .env("PODVM_SPARE_TREE", "0")
            .output()
            .unwrap();
        let out = text(&o.stdout);
        if out.trim() != "0022" {
            bad.push(format!(
                "{shape}: the payload printed {out:?}, want 0022; err {}",
                text(&o.stderr)
            ));
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(bad.is_empty(), "{}", bad.join("\n"));
}
