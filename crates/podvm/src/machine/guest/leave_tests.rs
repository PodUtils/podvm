//! TODO/machine.md T-2320 (T-1859): a signal that ends podvm before the
//! guest takes signals (the keeper of `run -d` that `stop` or `rm -f`
//! ends while its guest boots, before its exec port came) ends the
//! emulator and removes each file of the run: no `podvm-guest-*` stays.

use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The variable that makes [`a_keeper_that_a_signal_ends`] act: the
/// scratch directory of the run.
const CHILD: &str = "PODVM_T2320_CHILD";

/// The files of the run in the scratch directory `d`, as the boot makes
/// them: the stderr socket, the tty socket and the QMP socket beside it,
/// the channel directory with its socket, and the run directory.
fn files(d: &Path) -> (PathBuf, PathBuf, Vec<PathBuf>) {
    let sock = d.join("podvm-guest-0123456789abcdef.err");
    let dir = d.join("run-1-01234567");
    let each = vec![
        sock.clone(),
        super::super::tty::socket_path(&sock),
        sock.with_extension("qmp"),
        super::super::channel::socket_path(&sock),
        dir.join("initrd.cpio"),
    ];
    (sock, dir, each)
}

/// The child: a stand-in of the keeper. It starts a stand-in emulator in
/// its own process group, makes the files of the run, and gets SIGTERM
/// before the guest said that it takes signals.
#[test]
#[ignore = "the child of the_files_of_a_guest_go_when_a_signal_ends_podvm_before_its_port"]
fn a_keeper_that_a_signal_ends() {
    let Some(d) = std::env::var_os(CHILD).map(PathBuf::from) else {
        return;
    };
    let (sock, dir, each) = files(&d);
    for f in &each {
        std::fs::create_dir_all(f.parent().unwrap()).unwrap();
        std::fs::write(f, b"").unwrap();
    }
    // The forward ends it, and this process ends with it: no wait.
    #[allow(clippy::zombie_processes)]
    let emulator = std::process::Command::new("sleep")
        .arg("60")
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .process_group(0)
        .spawn()
        .unwrap();
    std::fs::write(d.join("emulator.pid"), emulator.id().to_string()).unwrap();
    let mut fwd = super::Forward::new("run", "n2320");
    fwd.own(&sock, &dir, emulator.id() as i32);
    unsafe extern "C" {
        fn pthread_self() -> usize;
        fn pthread_kill(t: usize, sig: i32) -> i32;
    }
    // SAFETY: a signal to this thread, which blocks it: the signalfd of
    // the forward reads it.
    assert_eq!(unsafe { pthread_kill(pthread_self(), 15) }, 0);
    fwd.poll(&mut None, &mut None);
    unreachable!("the poll ends podvm with the signal");
}

/// The guest ends before its exec port (a SIGTERM to the keeper during the
/// boot): podvm ends with the signal after one line that says so, the
/// emulator ends, and no file of the run stays.
#[test]
fn the_files_of_a_guest_go_when_a_signal_ends_podvm_before_its_port() {
    let d = std::env::temp_dir().join(format!(
        "podvm-t2320-{}",
        super::super::init::nonce().unwrap()
    ));
    std::fs::create_dir(&d).unwrap();
    let name = module_path!().split_once("::").unwrap().1;
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", &format!("{name}::a_keeper_that_a_signal_ends")])
        .args(["--ignored", "--nocapture", "--test-threads=1"])
        .env(CHILD, &d)
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.signal(), Some(15), "{err}");
    assert!(
        err.contains(
            "podvm run: SIGTERM came, and the guest takes no signal yet (its command did not \
             start, or it has no podvm): podvm ends with SIGTERM"
        ),
        "{err}"
    );
    let (_, dir, each) = files(&d);
    for f in each.iter().chain([&dir]) {
        assert!(!f.exists(), "{} stays", f.display());
    }
    let pid = std::fs::read_to_string(d.join("emulator.pid")).unwrap();
    let stat = Path::new("/proc").join(pid.trim()).join("stat");
    let t0 = Instant::now();
    // The emulator is gone, or a zombie that waits for its reaper.
    while std::fs::read_to_string(&stat).is_ok_and(|s| !s.contains(") Z ")) {
        assert!(t0.elapsed() < Duration::from_secs(10), "the emulator runs");
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = std::fs::remove_dir_all(&d);
}
