//! `inspect` of a name that is neither an image nor a container
//! (TODO/cli.md T-2263, QA-B46-09), with the helpers of `store_gates.rs`.

use super::{bin, fresh_tmp, run, text, write_ustar, DEADLINE, SERIAL};

/// TODO/cli.md T-2263 (QA-B46-09): one table of the operands of
/// `inspect --format`. A name that is neither an image nor a container
/// gives `no such image or container: NAME` and exit 1, and the lines of
/// stdout and stderr keep the order of the operands. One stream takes
/// both, so the test reads the order that a terminal shows.
#[test]
fn inspect_says_image_or_container_and_keeps_the_order_of_the_operands() {
    let _lock = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    let work = fresh_tmp("inspectmissing");
    let store = work.join("store");
    std::fs::create_dir_all(&store).expect("create the store");
    let tar = work.join("rootfs.tar");
    write_ustar(&tar, "hello.txt", b"hi\n");
    let name = "inspect-missing:latest";
    let out = run(&["import", &tar.to_string_lossy(), name], &store, DEADLINE);
    assert_eq!(out.status.code(), Some(0), "import: {}", text(&out.stderr));
    const MISS: &str = "podvm inspect: no such image or container: ";
    // (the operands, the code, the lines: "ID" is the line of the image)
    let rows: [(&[&str], i32, &[&str]); 4] = [
        (&["nosuch"], 1, &["nosuch"]),
        (&[name], 0, &["ID"]),
        (
            &["nosuch", name, "nosuch2"],
            1,
            &["nosuch", "ID", "nosuch2"],
        ),
        (&[name, "nosuch"], 1, &["ID", "nosuch"]),
    ];
    for (operands, code, lines) in rows {
        let log = work.join("both.log");
        let both = std::fs::File::create(&log).expect("create the log");
        let mut args = vec!["inspect", "-f", "{{.Id}}"];
        args.extend_from_slice(operands);
        let status = std::process::Command::new(bin())
            .args(&args)
            .env("PODVM_SPARE_TREE", "0")
            .env("PODVM_STORE", &store)
            .stdin(std::process::Stdio::null())
            .stdout(both.try_clone().expect("clone the log"))
            .stderr(both)
            .status()
            .expect("run podvm inspect");
        let got = std::fs::read_to_string(&log).expect("read the log");
        assert_eq!(status.code(), Some(code), "{operands:?}: {got:?}");
        let got: Vec<&str> = got.lines().collect();
        assert_eq!(got.len(), lines.len(), "{operands:?}: {got:?}");
        for (line, want) in got.iter().zip(lines.iter()) {
            if *want == "ID" {
                assert!(line.starts_with("sha256:"), "{operands:?}: {got:?}");
            } else {
                assert_eq!(*line, format!("{MISS}{want}"), "{operands:?}: {got:?}");
            }
        }
    }
    let _ = std::fs::remove_dir_all(&work);
}
