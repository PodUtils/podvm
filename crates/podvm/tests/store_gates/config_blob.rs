//! The config blob of an image in `inspect` and `images` (TODO/cli.md
//! T-2261, QA-B45-09), with the helpers of `store_gates.rs`.

use super::{fresh_tmp, run, text, write_ustar, DEADLINE, EXIT_RUNTIME_ERROR, SERIAL};

/// TODO/cli.md T-2261 (QA-B45-09): one table of the states of the config
/// blob of an image. `inspect` checks the blob against its digest as `run`
/// does: a good blob gives the document (0); a blob that is gone or that
/// holds other bytes (`{}`) gives one line that names the image and 125,
/// never a document with a null `Config`. `images` keeps the row and gives
/// one stderr mark for each damaged state.
#[test]
fn inspect_refuses_a_config_blob_that_does_not_match_and_images_marks_it() {
    let _lock = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    // (the state, the bytes that replace the blob (None: the file goes,
    // Some(None): no change), the exit code of inspect, the word of its
    // line, the word of the mark of images)
    #[allow(clippy::type_complexity)]
    let rows: [(&str, Option<Option<&[u8]>>, i32, &str, Option<&str>); 3] = [
        ("good", Some(None), 0, "", None),
        (
            "the config blob replaced by {}",
            Some(Some(b"{}")),
            EXIT_RUNTIME_ERROR,
            "digest mismatch",
            Some("does not match its digest"),
        ),
        (
            "the config blob gone",
            None,
            EXIT_RUNTIME_ERROR,
            "No such file",
            Some("missing from the"),
        ),
    ];
    let name = "cfg-test:latest";
    for (state, change, code, word, mark) in rows {
        let work = fresh_tmp("cfgblob");
        let store = work.join("store");
        std::fs::create_dir_all(&store).expect("create the store");
        let tar = work.join("rootfs.tar");
        write_ustar(&tar, "hello.txt", b"hi\n");
        let out = run(&["import", &tar.to_string_lossy(), name], &store, DEADLINE);
        assert_eq!(
            out.status.code(),
            Some(0),
            "{state}: import: {}",
            text(&out.stderr)
        );
        let index = std::fs::read(store.join("store.json")).expect("read store.json");
        let index: serde_json::Value = serde_json::from_slice(&index).expect("parse store.json");
        let config = index["images"][0]["config_digest"]
            .as_str()
            .expect("a config digest")
            .to_string();
        let (algo, hex) = config.split_once(':').expect("algo:hex");
        let path = store.join("blobs").join(algo).join(hex);
        match change {
            Some(None) => {}
            Some(Some(bytes)) => {
                // The blob files are read-only; replace the file.
                std::fs::remove_file(&path).expect("remove the blob");
                std::fs::write(&path, bytes).expect("write the blob");
            }
            None => std::fs::remove_file(&path).expect("remove the blob"),
        }
        let out = run(&["inspect", name], &store, DEADLINE);
        let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
        assert_eq!(
            out.status.code(),
            Some(code),
            "{state}: inspect: {stdout:?} {stderr:?}"
        );
        if code == 0 {
            assert!(
                stdout.contains("\"Config\""),
                "{state}: no document: {stdout:?}"
            );
        } else {
            assert_eq!(
                stdout.trim(),
                "[]",
                "{state}: inspect printed a document: {stdout:?}"
            );
            assert_eq!(
                stderr.lines().count(),
                1,
                "{state}: not one line: {stderr:?}"
            );
            assert!(
                stderr.contains(word) && stderr.contains(name),
                "{state}: the line of inspect: {stderr:?}"
            );
        }
        let out = run(&["images"], &store, DEADLINE);
        let (stdout, stderr) = (text(&out.stdout), text(&out.stderr));
        assert_eq!(out.status.code(), Some(0), "{state}: images: {stderr:?}");
        assert!(
            stdout.contains("cfg-test"),
            "{state}: images lost the row: {stdout:?}"
        );
        match mark {
            None => assert!(
                !stderr.contains("missing from the") && !stderr.contains("does not match"),
                "{state}: a mark: {stderr:?}"
            ),
            Some(m) => assert!(
                stderr.contains(m) && stderr.contains(name) && stderr.contains(&config),
                "{state}: the mark of images: {stderr:?}"
            ),
        }
        let _ = std::fs::remove_dir_all(&work);
    }
}
