//! TODO/machine.md T-2042 (OQ-03 of the sixth outside pass): a detached
//! guest of the machine tier (and a detached Windows or DOS machine) for
//! each verb that takes a container.
//!
//! The keeper of such a guest keeps a record of its own
//! (`podvm_windows::machines`), not a record of `podvm_supervise::table`.
//! Before, `ps` and `ps -q` listed it, `stop`, `rm -f`, `logs` and `exec`
//! found it, and `inspect` ("no such image"), `kill` and `wait` ("no such
//! container") and the filters and `--format` of `ps` did not.
//!
//! Now each verb finds a name in the records of both kinds through one
//! lookup, `crate::windows::machine::find` (by the name, or by the id or a
//! prefix of 12 hex digits of it, `machines::find_in`), and reads a machine
//! through one view, [`view`]: the record of the table that the machine
//! would have. `inspect` and `ps` render the view with the fields of a
//! container; `kill` gives the signal to the keeper, which forwards it to
//! the command in the guest (T-2041), or ends the emulator ([`route`]);
//! `wait` waits for the keeper and gives the code of the guest ([`code_of`]).

use std::time::{Duration, Instant};

use podvm_image::error::{EXIT_CLI_ERROR, EXIT_RUNTIME_ERROR};
use podvm_supervise::table::{Container, State};
use podvm_windows::machines::{self, Record};

/// The word of the end of a guest that `kill` ended with SIGKILL.
const KILLED: &str = "killed by podvm kill (SIGKILL), exit code 137";

/// The exit code in the end of a record (`ended`), where it has one: "the
/// guest ended, exit code N" of the keeper, or the line of [`KILLED`].
pub(crate) fn code_of(ended: &str) -> Option<i32> {
    ended
        .rsplit_once("exit code ")
        .and_then(|(_, n)| n.trim().parse::<i32>().ok())
}

/// The record of the container table that the machine `r` would have, for
/// the fields of `inspect` and `ps`. `running` is `r.running()`.
pub(crate) fn view(r: &Record, running: bool) -> Container {
    let at = |s: u64| podvm_image::clock::iso8601(std::time::UNIX_EPOCH + Duration::from_secs(s));
    let code = (!running).then(|| code_of(&r.ended)).flatten();
    Container {
        id: r.id_or_name().to_string(),
        name: r.name.clone(),
        // T-2100 (OR-B41-17): the command of the guest where the keeper
        // wrote it; a Windows or DOS machine has none.
        argv: if r.command.is_empty() {
            vec![format!("({} guest)", r.flavor).into()]
        } else {
            r.command.split(' ').map(Into::into).collect()
        },
        env: Vec::new(),
        working_dir: String::new(),
        created_at: at(r.created),
        started_at: Some(at(r.created)),
        finished_at: None,
        state: if running {
            State::Running
        } else {
            State::Exited
        },
        pid: running.then_some(i64::from(r.emulator_pid)),
        launcher_pid: running.then_some(i64::from(r.keeper_pid)),
        exit_code: code,
        noticed: None,
        wall_ms: Some(r.lifetime.saturating_mul(1000)),
        end: None,
        rm: false,
        of: podvm_supervise::table::Detail {
            image: r.image.clone(),
            rung: "machine".to_string(),
            hardening: podvm_supervise::table::Hardening {
                mounts: mounts_of(&r.volumes),
                ..Default::default()
            },
            ..Default::default()
        },
    }
}

/// TODO/machine.md T-2290: the mounts of a machine from the lines of its
/// record ([`crate::machine::detach::note_volumes`]); `None` for a record
/// with none, which keeps the empty `.Mounts`.
fn mounts_of(volumes: &str) -> Option<Vec<podvm_supervise::table::Mount>> {
    use podvm_supervise::table::{Mount, MountKind};
    let list: Vec<Mount> = volumes
        .lines()
        .filter_map(|l| {
            let mut f = l.splitn(3, '\t');
            let (mode, source, destination) = (f.next()?, f.next()?, f.next()?);
            let ro = mode.ends_with(",ro");
            let options = match mode {
                "9p-mapped,ro" => "mapped,ro",
                "9p-mapped" => "mapped",
                _ if ro => "ro",
                _ => "",
            };
            Some(Mount {
                kind: MountKind::Bind,
                source: source.to_string(),
                destination: destination.to_string(),
                options: options.to_string(),
                rw: !ro,
                tier_mode: Some(mode.to_string()),
            })
        })
        .collect();
    (!list.is_empty()).then_some(list)
}

/// The views of the machines for `ps`: each one with `all`, else the ones
/// that run.
pub(crate) fn views(all: bool) -> Vec<Container> {
    machines::list(&machines::root())
        .into_iter()
        .filter_map(|r| {
            let running = r.running();
            (all || running).then(|| view(&r, running))
        })
        .collect()
}

/// The fields of `inspect` of the machine `r`: those of a container, with
/// the log of the guest and no tree of its own.
pub(crate) fn fields(
    s: &podvm_image::Store,
    r: &Record,
) -> (Container, Vec<(&'static str, String)>) {
    let c = view(r, r.running());
    let log = machines::dir_in(&machines::root(), &r.name).join("serial.log");
    let link = podlink_fields(r);
    let mut f = super::container_fields(s, &c);
    for (k, v) in f.iter_mut() {
        if let Some((_, l)) = link.iter().find(|(n, _)| *n == *k) {
            v.clone_from(l);
        }
        match *k {
            "LogPath" => *v = log.display().to_string(),
            "RootfsPath" => *v = "-".to_string(),
            // TODO/enter.md T-2113: the grade of the accelerator where the
            // NIC is none or the broker, else cooperative_only.
            "IsolationGrade" => *v = guest_grade(r),
            // TODO/cli.md T-2309: the `-m` and `-smp` of the guest.
            "HostConfig.Memory" => *v = size_word(r.memory_mib.checked_mul(1 << 20)),
            "HostConfig.NanoCpus" => {
                *v = size_word(u64::from(r.cpus).checked_mul(1_000_000_000));
            }
            "Contains" => {
                *v = "a guest of its own kernel: its keeper ends the emulator".to_string()
            }
            _ => {}
        }
    }
    (c, f)
}

/// TODO/enter.md T-2113: the `isolation_grade` of the guest of `r`, from
/// the grade and the NIC that its keeper wrote; a dash where the record
/// names no grade (a Windows or DOS machine, or an older record).
fn guest_grade(r: &Record) -> String {
    use podvm_probe::grade::{of_guest, Nic};
    of_guest(&r.grade, Nic::of_word(&r.net))
        .map_or_else(|| "-".to_string(), |g| g.word().to_string())
}

/// The text of a size of a guest: the number, or a dash where the record
/// has none (0) or the product does not fit.
fn size_word(n: Option<u64>) -> String {
    n.filter(|n| *n > 0 && i64::try_from(*n).is_ok())
        .map_or_else(|| "-".to_string(), |n| n.to_string())
}

/// TODO/net.md T-2198: the stream sockets of a running Linux box, where its
/// keeper bound them; dashes for each other machine.
fn podlink_fields(r: &Record) -> Vec<(&'static str, String)> {
    use std::os::unix::fs::FileTypeExt;
    let p = crate::machine::guest::link::paths(&machines::root(), &r.name);
    let live = |f: &std::path::Path| {
        (r.flavor == "linux"
            && r.running()
            && std::fs::symlink_metadata(f).is_ok_and(|m| m.file_type().is_socket()))
        .then(|| f.display().to_string())
    };
    match (live(&p.socket), live(&p.port_socket)) {
        (None, None) => Vec::new(),
        (a, b) => vec![
            ("PodLink.Socket", a.unwrap_or_else(|| "-".into())),
            (
                "PodLink.Port",
                crate::machine::guest::link::DEFAULT_PORT.to_string(),
            ),
            ("PodLink.PortSocket", b.unwrap_or_else(|| "-".into())),
        ],
    }
}

/// What `kill` does with a machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Route {
    /// The keeper takes the signal and gives it to the command in the
    /// guest (a Linux guest, a signal of `signals::SET`).
    Forward,
    /// SIGKILL: the emulator ends, and the record says so.
    KillEmulator,
    /// The machine does not run.
    NotRunning,
    /// No route for this signal to this guest.
    Refuse,
}

/// The route of `sig` to a machine of `flavor`.
pub(crate) fn route(flavor: &str, running: bool, sig: i32) -> Route {
    let forwarded = crate::machine::guest::signals::SET
        .iter()
        .any(|(s, _)| *s == sig);
    match (running, sig) {
        (false, _) => Route::NotRunning,
        (true, 9) => Route::KillEmulator,
        (true, _) if flavor == "linux" && forwarded => Route::Forward,
        _ => Route::Refuse,
    }
}

/// `kill -s SIG NAME` of the machine `r`.
pub(crate) fn kill(r: &Record, sig: i32) -> Result<(), i32> {
    let keeper = machines::alive(r.keeper_pid, r.keeper_start);
    match route(&r.flavor, r.running(), sig) {
        Route::Forward if keeper => {
            podvm_probe::sys::kill(i64::from(r.keeper_pid), i64::from(sig)).map_err(|e| {
                eprintln!(
                    "podvm kill: {}: the keeper refused signal {sig}: {}",
                    r.name,
                    e.name()
                );
                EXIT_RUNTIME_ERROR
            })?;
            Ok(())
        }
        Route::KillEmulator | Route::Forward => {
            let root = machines::root();
            if let Some(mut now) = machines::read(&root, &r.name) {
                now.ended = KILLED.to_string();
                if let Err(e) = machines::write(&root, &now) {
                    eprintln!("podvm kill: {}: the record: {e}", r.name);
                }
            }
            // The keeper started the emulator in a process group of its own.
            let _ = podvm_probe::sys::kill(-i64::from(r.emulator_pid), 9);
            Ok(())
        }
        Route::NotRunning => {
            eprintln!("podvm kill: {} is not running: {}", r.name, r.status());
            Err(EXIT_CLI_ERROR)
        }
        Route::Refuse => {
            eprintln!(
                "podvm kill: signal {sig} has no route to {} ({} guest): a Linux guest of the \
                 machine tier takes SIGHUP, SIGINT, SIGQUIT, SIGUSR1, SIGUSR2, SIGTERM, SIGALRM \
                 and SIGPWR, and SIGKILL ends each guest (TODO/machine.md T-2042)",
                r.name, r.flavor
            );
            Err(EXIT_CLI_ERROR)
        }
    }
}

/// `wait NAME` of the machine `r`: the exit code of the guest, once its
/// keeper and its emulator ended, within `bound_ms`.
pub(crate) fn wait(r: &Record, bound_ms: u64) -> Result<i32, i32> {
    let root = machines::root();
    let t0 = Instant::now();
    let mut now = r.clone();
    while now.running() || machines::alive(now.keeper_pid, now.keeper_start) {
        if t0.elapsed() >= Duration::from_millis(bound_ms) {
            eprintln!(
                "podvm wait: {} still runs after {} s (TODO/supervise.md T-0604)",
                r.name,
                bound_ms / 1000
            );
            return Err(EXIT_RUNTIME_ERROR);
        }
        std::thread::sleep(Duration::from_millis(200));
        now = machines::read(&root, &r.name).unwrap_or(now);
    }
    code_of(&now.ended).ok_or_else(|| {
        eprintln!(
            "podvm wait: {} has no exit code podvm measured: {} (TODO/supervise.md T-0604)",
            r.name,
            now.status()
        );
        EXIT_RUNTIME_ERROR
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// T-2042: the route of `kill` for each class: a forwarded signal to a
    /// Linux guest, SIGKILL to each guest, a guest that does not run, and a
    /// signal with no route.
    #[test]
    fn kill_has_one_route_for_each_kind_of_guest_and_signal() {
        let cases = [
            ("linux", true, 15, Route::Forward),
            ("linux", true, 2, Route::Forward),
            ("linux", true, 1, Route::Forward),
            ("linux", true, 30, Route::Forward),
            ("linux", true, 9, Route::KillEmulator),
            ("linux", true, 19, Route::Refuse),
            ("linux", false, 15, Route::NotRunning),
            ("linux", false, 9, Route::NotRunning),
            ("desktop", true, 9, Route::KillEmulator),
            ("desktop", true, 15, Route::Refuse),
            ("dos", true, 2, Route::Refuse),
        ];
        for (flavor, running, sig, want) in cases {
            assert_eq!(
                route(flavor, running, sig),
                want,
                "{flavor} {running} {sig}"
            );
        }
    }

    /// T-2290: each volume of a machine reads in `.Mounts` with the mode
    /// that the keeper wrote (`PodvmMode`), and a record with none keeps
    /// `[]`.
    #[test]
    fn a_machine_lists_the_mode_of_each_volume() {
        assert!(mounts_of("").is_none());
        let list = mounts_of("9p-mapped,ro\t/h a\t/g\ncopy\t/x\t/y\nbad").unwrap();
        let j = super::super::mounts::mounts_json(&list);
        assert_eq!(j[0]["PodvmMode"], "9p-mapped,ro");
        assert_eq!(j[0]["Mode"], "mapped,ro");
        assert_eq!(j[0]["RW"], false);
        assert_eq!(j[0]["Source"], "/h a");
        assert_eq!(j[1]["PodvmMode"], "copy");
        assert_eq!(j[1]["RW"], true);
        assert_eq!(j.as_array().unwrap().len(), 2);
    }

    /// T-2042: the view of a machine is a record of the table: the id, the
    /// name, the state, the pids while it runs, and the code of its end
    /// only after it, never a guessed zero.
    #[test]
    fn a_machine_reads_as_a_container_of_the_table() {
        let r = Record {
            name: "m".into(),
            id: "ab".repeat(32),
            image: "alpine:3.20".into(),
            flavor: "linux".into(),
            keeper_pid: 10,
            emulator_pid: 11,
            ended: "the guest ended, exit code 4".into(),
            ..Default::default()
        };
        let up = view(&r, true);
        assert_eq!((up.id.len(), up.name.as_str()), (64, "m"));
        assert_eq!(
            (up.state, up.pid, up.launcher_pid),
            (State::Running, Some(11), Some(10))
        );
        assert_eq!((up.exit_code, up.status()), (None, "Up".to_string()));
        assert_eq!(
            (up.image.as_str(), up.rung.as_str()),
            ("alpine:3.20", "machine")
        );
        let down = view(&r, false);
        assert_eq!(
            (down.state, down.exit_code, down.pid),
            (State::Exited, Some(4), None)
        );
        for (ended, code) in [
            ("the guest ended, exit code 0", Some(0)),
            ("the guest ended, exit code 143", Some(143)),
            (KILLED, Some(137)),
            ("stopped by podvm stop (SIGKILL)", None),
            ("", None),
        ] {
            assert_eq!(code_of(ended), code, "{ended:?}");
        }
        let old = Record {
            name: "old".into(),
            ..Default::default()
        };
        assert_eq!(view(&old, false).id, "old");
    }

    /// TODO/cli.md T-2309: `inspect` of a guest gives the size of its
    /// record as docker's `HostConfig.Memory` (bytes) and
    /// `HostConfig.NanoCpus`, in the document and in `--format`; a record
    /// with no size gives null, and a container record gives null too.
    #[test]
    fn inspect_of_a_guest_gives_its_memory_and_cpus() {
        use serde_json::{json, Value};
        let d = std::env::temp_dir().join(format!("podvm-t2309-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let s = podvm_image::Store::open(&d).unwrap();
        let gib8 = 8438u64 << 20;
        // (memory_mib, cpus, Memory, NanoCpus)
        let table: [(u64, u32, Value, Value); 4] = [
            (8438, 3, json!(gib8), json!(3_000_000_000u64)),
            (512, 1, json!(512u64 << 20), json!(1_000_000_000u64)),
            (4096, 0, json!(4096u64 << 20), Value::Null),
            (0, 0, Value::Null, Value::Null),
        ];
        for (mib, cpus, memory, nano) in table {
            let r = Record {
                name: "b".into(),
                flavor: "linux".into(),
                memory_mib: mib,
                cpus,
                ..Default::default()
            };
            let (c, text) = fields(&s, &r);
            let typed = super::super::typed::fields(&text, &c);
            let doc = super::super::typed::document(&typed);
            let row = format!("{mib} MiB, {cpus} CPUs");
            assert_eq!(doc["HostConfig"]["Memory"], memory, "{row}");
            assert_eq!(doc["HostConfig"]["NanoCpus"], nano, "{row}");
            let plain = super::super::typed::plain(&c);
            for (field, want) in [("Memory", &memory), ("NanoCpus", &nano)] {
                let t = format!("{{{{json .HostConfig.{field}}}}}");
                let got = crate::format::render_typed(&t, &typed, &plain).unwrap();
                assert_eq!(got, want.to_string(), "{row}: {field}");
            }
        }
        // A container record keeps no size.
        let c = view(&Record::default(), false);
        let typed = super::super::typed::fields(&super::super::container_fields(&s, &c), &c);
        let doc = super::super::typed::document(&typed);
        assert!(doc["HostConfig"]["Memory"].is_null() && doc["HostConfig"]["NanoCpus"].is_null());
        let _ = std::fs::remove_dir_all(&d);
    }

    /// TODO/enter.md T-2113: `inspect` of a guest gives the grade of the
    /// record and its NIC: the accelerator's where the NIC is none or the
    /// broker, else `cooperative_only`; null where the record has none.
    #[test]
    fn inspect_of_a_guest_gives_its_isolation_grade() {
        use serde_json::{json, Value};
        let d = std::env::temp_dir().join(format!("podvm-t2113-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let s = podvm_image::Store::open(&d).unwrap();
        let table: [(&str, &str, Value); 6] = [
            ("hardware_vm", "none", json!("hardware_vm")),
            ("hardware_vm", "broker", json!("hardware_vm")),
            ("hardware_vm", "", json!("cooperative_only")),
            ("emulated_vm", "none", json!("emulated_vm")),
            ("emulated_vm", "", json!("cooperative_only")),
            ("", "none", Value::Null),
        ];
        for (grade, net, want) in table {
            let r = Record {
                name: "g".into(),
                flavor: "linux".into(),
                grade: grade.into(),
                net: net.into(),
                ..Default::default()
            };
            let (c, text) = fields(&s, &r);
            let typed = super::super::typed::fields(&text, &c);
            let doc = super::super::typed::document(&typed);
            assert_eq!(doc["IsolationGrade"], want, "{grade} {net:?}");
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}
