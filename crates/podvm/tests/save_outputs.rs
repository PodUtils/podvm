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

/// A store under `work` with the image `outs:1` of one file of 4096 bytes.
fn store_with_image(work: &Path) -> PathBuf {
    let _ = std::fs::remove_dir_all(work);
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
    store
}

/// A row of the table of the states of stdout.
type StdoutRow = (
    &'static str,
    String,
    &'static str,
    i32,
    &'static str,
    Option<u64>,
);

/// TODO/cli.md T-2263 (QA-B46-01, QA-B46-11): one table of the states of
/// stdout of `save` with no `-o` (and `-o -`). The manual: exit 1 where
/// stdout cannot take the tarball, with one line; a stdout that was closed
/// when podvm started is refused by name, as the runtime put `/dev/null`
/// there; a stdout that is open for reading only gives EBADF, which the
/// standard stream of Rust took as a success. A pipe and a file take the
/// whole tarball.
#[test]
fn each_state_of_stdout_gives_the_code_and_the_line_of_the_manual() {
    let work = std::env::temp_dir().join(format!("podvm-save-stdout-{}", std::process::id()));
    let store = store_with_image(&work);
    let bin = env!("CARGO_BIN_EXE_podvm");
    let file = work.join("s.tar");
    let ro = work.join("ro");
    std::fs::write(&ro, b"x").unwrap();
    // The size of the tarball, from `-o`.
    let good = work.join("good.tar");
    let o = podvm(
        &["save", "-o", good.to_str().unwrap(), "outs:1"],
        &store,
        Stdio::null(),
    );
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    let size = std::fs::metadata(&good).unwrap().len();
    // (the state, the redirection of sh, the arguments before the image,
    // the code, the words of the line, the bytes that reach `s.tar` or the
    // pipe; `None` where nothing is read)
    let rows: [StdoutRow; 7] = [
        (
            "closed",
            ">&-".into(),
            "",
            1,
            "stdout is closed; give -o FILE",
            None,
        ),
        (
            "read-only",
            format!("1<{}", ro.display()),
            "",
            1,
            "stdout: Bad file descriptor",
            None,
        ),
        (
            "/dev/full",
            ">/dev/full".into(),
            "",
            1,
            "stdout: No space left",
            None,
        ),
        (
            "a pipe",
            "| wc -c >\"$F\"".into(),
            "",
            0,
            "saved outs:1",
            Some(size),
        ),
        (
            "a file",
            ">\"$F\"".into(),
            "",
            0,
            "saved outs:1",
            Some(size),
        ),
        (
            "-o - to a file",
            ">\"$F\"".into(),
            "-o -",
            0,
            "saved outs:1",
            Some(size),
        ),
        (
            "-o - closed",
            ">&-".into(),
            "-o -",
            1,
            "stdout is closed",
            None,
        ),
    ];
    for (what, redir, flags, code, words, bytes) in rows {
        let _ = std::fs::remove_file(&file);
        let script =
            format!("set -o pipefail 2>/dev/null; \"$B\" save {flags} outs:1 {redir}; echo $? >&2");
        let o = Command::new("bash")
            .args(["-c", &script])
            .env("B", bin)
            .env("F", &file)
            .env("PODVM_SPARE_TREE", "0")
            .env("PODVM_STORE", &store)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output()
            .expect("bash runs");
        let err = String::from_utf8_lossy(&o.stderr);
        let mut lines: Vec<&str> = err.lines().collect();
        let got: i32 = lines
            .pop()
            .and_then(|l| l.trim().parse().ok())
            .unwrap_or(-1);
        assert_eq!(got, code, "{what}: {err}");
        assert_eq!(lines.len(), 1, "{what}: one line: {err}");
        assert!(lines[0].contains(words), "{what}: {err}");
        assert!(!err.contains("os error"), "{what}: {err}");
        if let Some(n) = bytes {
            let text = std::fs::read(&file).unwrap_or_default();
            let read = if redir.starts_with('|') {
                String::from_utf8_lossy(&text).trim().parse().unwrap_or(0)
            } else {
                text.len() as u64
            };
            assert_eq!(read, n, "{what}: the bytes of the tarball");
        }
    }
    let _ = std::fs::remove_dir_all(&work);
}

/// TODO/cli.md T-2263 (QA-B46-02): one table of the signals of `save -o F`
/// while it writes. SIGTERM, SIGHUP and SIGINT remove the temporary file
/// and end podvm by the signal; SIGKILL cannot be caught and leaves it, as
/// the manual says. F keeps its old bytes in each row. A FIFO in place of
/// the layer in the store holds the save in its read until the signal.
#[test]
fn a_signal_of_save_removes_its_temporary_file_and_keeps_the_output() {
    use std::os::unix::process::ExitStatusExt;
    let work = std::env::temp_dir().join(format!("podvm-save-signal-{}", std::process::id()));
    let store = store_with_image(&work);
    let layer = layer_file(&store);
    std::fs::remove_file(&layer).unwrap();
    let c = std::ffi::CString::new(layer.as_os_str().as_encoded_bytes()).unwrap();
    unsafe extern "C" {
        fn mkfifo(path: *const std::ffi::c_char, mode: u32) -> i32;
    }
    // SAFETY: a C string that lives for the call.
    assert_eq!(unsafe { mkfifo(c.as_ptr(), 0o644) }, 0, "mkfifo");
    // (the signal, its number, a temporary file stays)
    let rows: [(&str, i32, bool); 4] = [
        ("SIGTERM", 15, false),
        ("SIGHUP", 1, false),
        ("SIGINT", 2, false),
        ("SIGKILL", 9, true),
    ];
    for (what, sig, stays) in rows {
        let dir = work.join("o");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let out = dir.join("out.tar");
        std::fs::write(&out, b"old").unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_podvm"))
            .args(["save", "-o", out.to_str().unwrap(), "outs:1"])
            .env("PODVM_SPARE_TREE", "0")
            .env("PODVM_STORE", &store)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .expect("podvm runs");
        // The save waits in the open of the FIFO once its temporary file
        // is there.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
        while left_in(&dir).len() < 2 {
            assert!(
                std::time::Instant::now() < deadline,
                "{what}: no temporary file"
            );
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        unsafe extern "C" {
            fn kill(pid: i32, sig: i32) -> i32;
        }
        // SAFETY: the pid of our own child, which has not been reaped.
        assert_eq!(unsafe { kill(child.id() as i32, sig) }, 0, "{what}");
        let status = child.wait().unwrap();
        assert_eq!(status.signal(), Some(sig), "{what}: {status:?}");
        let temps = left_in(&dir)
            .into_iter()
            .filter(|n| n.starts_with(".podvm-save"))
            .count();
        assert_eq!(temps == 1, stays, "{what}: {:?}", left_in(&dir));
        assert_eq!(std::fs::read(&out).unwrap(), b"old", "{what}: F stays");
    }
    let _ = std::fs::remove_dir_all(&work);
}
