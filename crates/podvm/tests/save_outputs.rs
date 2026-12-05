//! TODO/cli.md T-2261 (QA-B45-04): the outputs of `podvm save` and the
//! code and the line of each failure, driven through the built binary.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// Where the tarball of a row goes.
enum Out {
    /// `-o` with this path, under the work directory where it is relative.
    File(&'static str),
    /// `-o /dev/full`.
    DevFull,
    /// No `-o`; stdout is `/dev/full`.
    StdoutFull,
}

fn podvm(args: &[&str], store: &Path, stdout: Stdio) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_podvm"))
        .args(args)
        .env("PODVM_SPARE_TREE", "0")
        .env("PODVM_STORE", store)
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(Stdio::piped())
        .output()
        .expect("podvm runs")
}

/// The blob files of the store that are larger than the manifest and the
/// config: the layer of an image of one file of 4096 bytes.
fn layer_file(store: &Path) -> PathBuf {
    let dir = store.join("blobs").join("sha256");
    std::fs::read_dir(&dir)
        .expect("the blobs of the store")
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .max_by_key(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0))
        .expect("a blob")
}

/// The names in `dir` that a save left: its output and its temporary files.
fn left_in(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map(|d| {
            d.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.starts_with("out") || n.starts_with(".podvm-save"))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// TODO/cli.md T-2261 (QA-B45-04): one table of the outputs and the states
/// of the store. The manual: a refusal after the flags parsed exits 1, so
/// an output that cannot be written, a missing image and a missing blob
/// give 1, as `load` does. Each failure gives one line on stderr with no
/// "(os error N)"; a failed `save -o` leaves no file and no temporary
/// file; `/dev/full` stays a device.
#[test]
fn each_output_of_save_gives_the_code_of_the_manual_and_leaves_no_part() {
    let work = std::env::temp_dir().join(format!("podvm-save-outputs-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&work);
    let store = work.join("store");
    std::fs::create_dir_all(&store).unwrap();
    let mut b = tar::Builder::new(Vec::new());
    let mut h = tar::Header::new_gnu();
    h.set_size(4096);
    h.set_mode(0o644);
    h.set_cksum();
    b.append_data(&mut h, "f", &[7u8; 4096][..]).unwrap();
    let tar = work.join("f.tar");
    std::fs::write(&tar, b.into_inner().unwrap()).unwrap();
    let i = podvm(
        &["import", tar.to_str().unwrap(), "outs:1"],
        &store,
        Stdio::null(),
    );
    assert!(i.status.success(), "{}", String::from_utf8_lossy(&i.stderr));
    let layer = layer_file(&store);
    let layer_bytes = std::fs::read(&layer).unwrap();
    // (the row, the image, the output, the layer is gone, the exit code,
    // the words of the line, the file of the output is there after)
    let rows: [(&str, &str, Out, bool, i32, &str, bool); 8] = [
        (
            "good",
            "outs:1",
            Out::File("out.tar"),
            false,
            0,
            "saved outs:1",
            true,
        ),
        (
            "over a file",
            "outs:1",
            Out::File("out.tar"),
            false,
            0,
            "saved outs:1",
            true,
        ),
        (
            "a missing directory",
            "outs:1",
            Out::File("no/out.tar"),
            false,
            1,
            "does not exist",
            false,
        ),
        (
            "a directory",
            "outs:1",
            Out::File("."),
            false,
            1,
            "is a directory",
            false,
        ),
        (
            "/dev/full",
            "outs:1",
            Out::DevFull,
            false,
            1,
            "No space left",
            false,
        ),
        (
            "stdout on /dev/full",
            "outs:1",
            Out::StdoutFull,
            false,
            1,
            "stdout: No space",
            false,
        ),
        (
            "a missing image",
            "nosuch:1",
            Out::File("out.tar"),
            false,
            1,
            "no such image",
            false,
        ),
        (
            "a missing layer",
            "outs:1",
            Out::File("out.tar"),
            true,
            1,
            "has no file for the blob",
            false,
        ),
    ];
    for (what, image, out, gone, code, words, there) in rows {
        let dir = work.join("o");
        if what != "over a file" {
            let _ = std::fs::remove_dir_all(&dir);
        }
        std::fs::create_dir_all(&dir).unwrap();
        if gone {
            std::fs::remove_file(&layer).unwrap();
        }
        let (args, stdout, file): (Vec<String>, Stdio, Option<PathBuf>) = match out {
            Out::File(name) => {
                let p = dir.join(name);
                let a = vec!["save".into(), "-o".into(), p.display().to_string()];
                (a, Stdio::null(), Some(p))
            }
            Out::DevFull => (
                vec!["save".into(), "-o".into(), "/dev/full".into()],
                Stdio::null(),
                None,
            ),
            Out::StdoutFull => {
                let f = std::fs::OpenOptions::new()
                    .write(true)
                    .open("/dev/full")
                    .unwrap();
                (vec!["save".into()], Stdio::from(f), None)
            }
        };
        let mut args: Vec<&str> = args.iter().map(String::as_str).collect();
        args.push(image);
        let o = podvm(&args, &store, stdout);
        let err = String::from_utf8_lossy(&o.stderr);
        assert_eq!(o.status.code(), Some(code), "{what}: {err}");
        assert_eq!(err.lines().count(), 1, "{what}: one line: {err}");
        assert!(err.contains(words), "{what}: {err}");
        assert!(!err.contains("os error"), "{what}: {err}");
        let is_file = file.as_ref().is_some_and(|f| f.is_file());
        assert_eq!(is_file, there, "{what}: the output file");
        let temps: Vec<String> = left_in(&dir)
            .into_iter()
            .filter(|n| n.starts_with(".podvm-save"))
            .collect();
        assert!(
            temps.is_empty(),
            "{what}: a temporary file stays: {temps:?}"
        );
        if gone {
            std::fs::write(&layer, &layer_bytes).unwrap();
        }
    }
    {
        use std::os::unix::fs::FileTypeExt;
        let meta = std::fs::metadata("/dev/full").expect("/dev/full is there");
        assert!(meta.file_type().is_char_device(), "/dev/full is a device");
    }
    let _ = std::fs::remove_dir_all(&work);
}
