//! TODO/machine.md T-1870: the keeper of a machine. `run -d` starts it
//! in its own process group; it starts the emulator, writes both pids with
//! their start times, stops the emulator at the end of its lifetime, and
//! writes how it ended.

use std::path::Path;
use std::process::Stdio;
use std::time::{Duration, Instant};

use podvm_image::error::{EXIT_FLAG_ERROR, EXIT_RUNTIME_ERROR};
use podvm_windows::machines;
use podvm_windows::Accel;

use super::{plan_of, START_WAIT};

/// Start the keeper in its own process group, and wait until it wrote the
/// pid of the emulator.
pub(super) fn start_keeper(name: &str, accel: Accel, dir: &Path) -> Result<(), String> {
    use std::os::unix::process::CommandExt;
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let log = std::fs::File::create(dir.join("keeper.log")).map_err(|e| e.to_string())?;
    let err = log.try_clone().map_err(|e| e.to_string())?;
    std::process::Command::new(exe)
        .args(["windows", "keeper", name, accel.word()])
        .stdin(Stdio::null())
        .stdout(log)
        .stderr(err)
        .process_group(0)
        .spawn()
        .map_err(|e| e.to_string())?;
    let t0 = Instant::now();
    let root = machines::root();
    while t0.elapsed() < START_WAIT {
        if let Some(r) = machines::read(&root, name) {
            if r.running() {
                return Ok(());
            }
            if !r.ended.is_empty() {
                return Err(format!("the emulator ended at once: {}", r.ended));
            }
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    let tail = std::fs::read_to_string(dir.join("keeper.log")).unwrap_or_default();
    Err(format!(
        "the keeper started no emulator within {} s: {}",
        START_WAIT.as_secs(),
        tail.lines().last().unwrap_or("no line")
    ))
}

/// `podvm windows keeper NAME ACCEL`: own the emulator of the machine.
pub(crate) fn keeper(args: &[String]) -> i32 {
    let (Some(name), Some(word)) = (args.first(), args.get(1)) else {
        eprintln!("podvm windows keeper: NAME and ACCEL are needed");
        return EXIT_FLAG_ERROR;
    };
    let accel = if word == "kvm" {
        Accel::Kvm
    } else {
        Accel::Tcg
    };
    let root = machines::root();
    let Some(mut r) = machines::read(&root, name) else {
        eprintln!("podvm windows keeper: no machine {name:?}");
        return EXIT_RUNTIME_ERROR;
    };
    let dir = machines::dir_in(&root, name);
    let mut plan = plan_of(&r, &dir, accel);
    // TODO/machine.md T-1899: the screen on a VNC socket, for `windows view`.
    let vnc = machines::vnc_socket(&root, name);
    let _ = std::fs::remove_file(&vnc);
    let qga = machines::qga_socket(&root, name); // TODO/machine.md T-1868
    let _ = std::fs::remove_file(&qga);
    // An emulator with no VNC boots with no screen socket
    // (`pod_guest::plan::Plan::fit_vnc`, PodUtils/podvm#755); the keeper
    // log names the cause, and `windows view` names it too.
    plan.options.vnc = Some(vnc.clone());
    if let Some(why) = plan.fit_vnc() {
        eprintln!("podvm windows keeper: {why}");
    }
    let screen = plan.options.vnc.is_some();
    let argv = if r.flavor == "dos" {
        let extra: Vec<String> = if screen {
            vec![
                "-vnc".to_string(),
                format!("unix:{}", pod_guest::plan::options::escape(&vnc)),
            ]
        } else {
            Vec::new()
        };
        podvm_windows::dos::argv(
            accel,
            &plan.root,
            &plan.mailbox,
            &plan.serial,
            &plan.monitor,
            plan.memory_mib,
            &extra,
        )
    } else {
        podvm_windows::argv(&plan)
    };
    let log = std::fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join("emulator.log"))
        .map(Stdio::from)
        .unwrap_or_else(|_| Stdio::null());
    let mut child = match podvm_windows::emulator::spawn_emulator(&plan, &argv, log) {
        Ok(c) => c,
        Err(e) => {
            r.ended = format!("the emulator did not start: {e}");
            let _ = machines::write(&root, &r);
            return EXIT_RUNTIME_ERROR;
        }
    };
    r.keeper_pid = std::process::id();
    r.keeper_start = machines::start_of(r.keeper_pid).unwrap_or(0);
    r.emulator_pid = child.id();
    r.emulator_start = machines::start_of(child.id()).unwrap_or(0);
    let _ = machines::write(&root, &r);
    let t0 = Instant::now();
    let lifetime = Duration::from_secs(r.lifetime);
    let ended = loop {
        match child.try_wait() {
            Ok(Some(s)) => break format!("the emulator ended, {s}"),
            Ok(None) => {}
            Err(e) => break format!("the wait for the emulator failed: {e}"),
        }
        if t0.elapsed() >= lifetime {
            let stop = podvm_windows::emulator::stop_emulator(&plan, &mut child);
            break format!("its lifetime of {} s ended; {stop}", r.lifetime);
        }
        std::thread::sleep(Duration::from_millis(500));
    };
    // A `stop` may have written its own end first: that one stays.
    let mut now = machines::read(&root, name).unwrap_or(r);
    if now.ended.is_empty() {
        now.ended = ended;
    }
    let _ = machines::write(&root, &now);
    let _ = std::fs::remove_file(&plan.monitor);
    let _ = std::fs::remove_file(&vnc);
    let _ = std::fs::remove_file(&qga);
    0
}
