//! TODO/machine.md T-2298: the signals of `podvm save -o F` while it
//! writes, with the actions that the shell of the test gave (`nohup`, `&`).

mod save_common;
use save_common::{layer_file, left_in, store_with_image};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// A `podvm save -o OUT outs:1` that waits in the open of the FIFO layer.
/// `ignore` gives the child the action SIG_IGN for SIGHUP and SIGINT, and
/// otherwise SIG_DFL: the test must not inherit the action of the shell
/// that runs it (`nohup`, `&`), as an ignored action stays over `exec`.
fn start_waiting_save(store: &Path, out: &Path, ignore: bool) -> std::process::Child {
    use std::os::unix::process::CommandExt;
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_podvm"));
    cmd.args(["save", "-o", out.to_str().unwrap(), "outs:1"])
        .env("PODVM_SPARE_TREE", "0")
        .env("PODVM_STORE", store)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    unsafe extern "C" {
        fn signal(sig: i32, handler: usize) -> usize;
    }
    // SAFETY: `signal` is async-signal-safe; the closure runs in the child
    // before `exec` and makes two calls only.
    unsafe {
        cmd.pre_exec(move || {
            signal(1, usize::from(ignore));
            signal(2, usize::from(ignore));
            Ok(())
        });
    }
    let child = cmd.spawn().expect("podvm runs");
    let dir = out.parent().unwrap();
    // The save waits in the open of the FIFO once its temporary file is
    // there.
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    while left_in(dir).len() < 2 {
        assert!(std::time::Instant::now() < deadline, "no temporary file");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    std::thread::sleep(std::time::Duration::from_millis(100));
    child
}

fn send(child: &std::process::Child, sig: i32) {
    unsafe extern "C" {
        fn kill(pid: i32, sig: i32) -> i32;
    }
    // SAFETY: the pid of our own child, which has not been reaped.
    assert_eq!(unsafe { kill(child.id() as i32, sig) }, 0, "kill {sig}");
}

/// The end of the child within 20 s; else the child is killed and the
/// test fails, so that a signal that does not come never holds the run.
fn wait_bounded(child: &mut std::process::Child, what: &str) -> std::process::ExitStatus {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(20);
    loop {
        if let Some(st) = child.try_wait().unwrap() {
            return st;
        }
        if std::time::Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("{what}: podvm did not end within 20 s");
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
}

fn fifo_store(work: &Path) -> PathBuf {
    let store = store_with_image(work);
    let layer = layer_file(&store);
    std::fs::remove_file(&layer).unwrap();
    let c = std::ffi::CString::new(layer.as_os_str().as_encoded_bytes()).unwrap();
    unsafe extern "C" {
        fn mkfifo(path: *const std::ffi::c_char, mode: u32) -> i32;
    }
    // SAFETY: a C string that lives for the call.
    assert_eq!(unsafe { mkfifo(c.as_ptr(), 0o644) }, 0, "mkfifo");
    store
}

fn fresh_out(work: &Path) -> PathBuf {
    let dir = work.join("o");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("out.tar");
    std::fs::write(&out, b"old").unwrap();
    out
}

fn temps_in(dir: &Path) -> usize {
    left_in(dir)
        .into_iter()
        .filter(|n| n.starts_with(".podvm-save"))
        .count()
}

/// TODO/cli.md T-2263 (QA-B46-02): one table of the signals of `save -o F`
/// while it writes. SIGTERM, SIGHUP and SIGINT remove the temporary file
/// and end podvm by the signal; SIGKILL cannot be caught and leaves it, as
/// the manual says. F keeps its old bytes in each row. A FIFO in place of
/// the layer in the store holds the save in its read until the signal.
/// TODO/machine.md T-2298: the child has the default action of each
/// signal, whatever the shell of the test ignores.
#[test]
fn a_signal_of_save_removes_its_temporary_file_and_keeps_the_output() {
    use std::os::unix::process::ExitStatusExt;
    let work = std::env::temp_dir().join(format!("podvm-save-signal-{}", std::process::id()));
    let store = fifo_store(&work);
    // (the signal, its number, a temporary file stays)
    let rows: [(&str, i32, bool); 4] = [
        ("SIGTERM", 15, false),
        ("SIGHUP", 1, false),
        ("SIGINT", 2, false),
        ("SIGKILL", 9, true),
    ];
    for (what, sig, stays) in rows {
        let out = fresh_out(&work);
        let dir = out.parent().unwrap();
        let mut child = start_waiting_save(&store, &out, false);
        send(&child, sig);
        let status = wait_bounded(&mut child, what);
        assert_eq!(status.signal(), Some(sig), "{what}: {status:?}");
        assert_eq!(temps_in(dir) == 1, stays, "{what}: {:?}", left_in(dir));
        assert_eq!(std::fs::read(&out).unwrap(), b"old", "{what}: F stays");
    }
    let _ = std::fs::remove_dir_all(&work);
}

/// TODO/machine.md T-2298: a SIGHUP or a SIGINT that the caller ignored
/// (`nohup`, `&`) stays ignored in `save -o F`: the save goes on and
/// keeps its temporary file. A SIGTERM still ends it and removes the file.
#[test]
fn a_signal_that_the_caller_ignored_stays_ignored_in_save() {
    use std::os::unix::process::ExitStatusExt;
    let work = std::env::temp_dir().join(format!("podvm-save-ignored-{}", std::process::id()));
    let store = fifo_store(&work);
    let out = fresh_out(&work);
    let dir = out.parent().unwrap();
    let mut child = start_waiting_save(&store, &out, true);
    for sig in [1, 2] {
        send(&child, sig);
        std::thread::sleep(std::time::Duration::from_millis(200));
        assert!(child.try_wait().unwrap().is_none(), "signal {sig} ended it");
        assert_eq!(temps_in(dir), 1, "signal {sig}: the temporary file stays");
    }
    send(&child, 15);
    let status = wait_bounded(&mut child, "SIGTERM");
    assert_eq!(status.signal(), Some(15), "{status:?}");
    assert_eq!(temps_in(dir), 0, "{:?}", left_in(dir));
    assert_eq!(std::fs::read(&out).unwrap(), b"old");
    let _ = std::fs::remove_dir_all(&work);
}
