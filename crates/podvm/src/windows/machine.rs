//! TODO/machine.md T-1870: a detached Windows or DOS guest. `run -d
//! windows:NAME` makes a machine (`podvm_windows::machines`), and `ps`,
//! `stop`, `rm` and `logs` know machines beside containers.
//!
//! ⛔ The emulator never runs without an owner. `run -d` starts a keeper
//! (`podvm windows keeper NAME ACCEL`, its own process group) and returns
//! when the keeper wrote the pid of the emulator into the record. The
//! keeper waits for the emulator, stops it at the end of its lifetime
//! (`--timeout`, else 24 h), and writes how it ended. `stop` and `rm -f`
//! end the emulator and wait for the keeper to finish.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use podvm_image::error::{EXIT_CLI_ERROR, EXIT_FLAG_ERROR, EXIT_RUNTIME_ERROR};
use podvm_windows::catalog::Kind;
use podvm_windows::machines::{self, Record};
use podvm_windows::{Accel, Plan};

/// The time that `run -d` waits for the keeper to start the emulator.
const START_WAIT: Duration = Duration::from_secs(20);
/// The time that `stop` gives the guest to power off after ACPI, before
/// QMP `quit` (docker gives 10 s).
const STOP_GRACE: Duration = Duration::from_secs(10);

/// The vCPUs of a Windows or DOS guest.
const CPUS: u32 = 2;

/// The plan of the machine in `dir`: each per-machine file is in it.
fn plan_of(r: &Record, dir: &Path, accel: Accel) -> Plan {
    let (code, _) = super::plan::firmware();
    let options = match r.flavor.as_str() {
        "desktop" => {
            let forwards = r.forwards.split(',');
            let mut o = podvm_windows::options::desktop(
                accel,
                forwards
                    .filter_map(crate::run::publish::forward_of)
                    .collect(),
            );
            // TODO/machine.md T-1869: `--podvm-net none` keeps the NIC for
            // the forwards of `-p`, and the guest reaches no address.
            if let podvm_windows::plan::Nic::User(u) = &mut o.nic {
                u.restrict = r.net == "none";
            }
            // TODO/machine.md T-1877: the B leg of the measurement.
            if std::env::var("PODVM_WINDOWS_HYPERV").as_deref() == Ok("0") {
                o.hyperv = false;
            }
            // TODO/machine.md T-1868: the channel of the QEMU Guest Agent.
            let qga = machines::qga_socket(&machines::root(), &r.name);
            o.channels.push(podvm_windows::qga::channel(&qga));
            o
        }
        _ => podvm_windows::options::mailbox(),
    };
    Plan {
        emulator: super::plan::emulator(),
        accel,
        share: super::plan::share(),
        firmware_code: code,
        firmware_vars: dir.join("vars.fd"),
        root: dir.join("disk.qcow2"),
        mailbox: dir.join("mailbox.img"),
        serial: dir.join("serial.log"),
        monitor: machines::socket(&machines::root(), &r.name),
        memory_mib: r.memory_mib,
        cpus: CPUS,
        emu_args: Vec::new(),
        options,
    }
}

/// The base image of a catalog name, and the flavor of its boot line.
fn base_of(verb: &str, image: &str) -> Result<(PathBuf, &'static str), i32> {
    let Some(name) = podvm_windows::catalog::name_of(image) else {
        eprintln!(
            "podvm {verb}: run -d of a Windows guest takes a name of the catalog \
             (windows:dos, windows:validationos, windows:2025); {image} is none"
        );
        return Err(EXIT_FLAG_ERROR);
    };
    let e = podvm_windows::catalog::resolve(name).map_err(|why| {
        eprintln!("podvm {verb}: {why}");
        EXIT_CLI_ERROR
    })?;
    match e.kind {
        Kind::DosZip => Ok((super::pull::dos_base(verb)?, "dos")),
        Kind::ValidationOs => Ok((super::named::vos_image(verb, e)?, "mailbox")),
        Kind::Iso => Ok((super::named::golden_image(verb, e)?, "desktop")),
        Kind::Drivers => Err(super::named::no_guest(verb, e)),
    }
}

/// A free name: `win-` and six hex digits of the nonce.
fn fresh_name(root: &Path) -> Result<String, i32> {
    for _ in 0..8 {
        let n = podvm_windows::agent::nonce().map_err(|_| EXIT_RUNTIME_ERROR)?;
        let name = format!("win-{}", &n[..6.min(n.len())]);
        if !root.join(&name).exists() {
            return Ok(name);
        }
    }
    Err(EXIT_RUNTIME_ERROR)
}

/// The mailbox of a machine: empty for DOS; for Windows the marker and
/// `KEEP`, so that the agent of the image polls it for a command.
fn mailbox(flavor: &str) -> podvm_windows::Result<podvm_windows::Fat16> {
    use podvm_windows::agent;
    let s = podvm_windows::settings();
    let mut m = podvm_windows::Fat16::with_oem(&s.oem)?;
    if flavor != "dos" {
        m.put(agent::MARKER, &s.marker)?;
        m.put(agent::KEEP, b"")?;
    }
    Ok(m)
}

/// What a new machine asks for: the flags of `run` that the door of the
/// Windows driver honours (`super::door`).
#[derive(Default)]
pub(crate) struct Want<'a> {
    pub(crate) name: Option<&'a str>,
    pub(crate) mem: Option<u64>,
    /// `--timeout`: the lifetime in seconds.
    pub(crate) lifetime: Option<u64>,
    /// `-p`: the forwards to the NIC of a desktop guest.
    pub(crate) publish: &'a [String],
    /// `--podvm-net none` (TODO/machine.md T-1869).
    pub(crate) net_none: bool,
    /// `-v`: a copy into the guest (TODO/machine.md T-1872).
    pub(crate) volumes: &'a [podvm_enter::userland::Volume],
}

/// `run -d windows:NAME`: make the machine, start its keeper, print its
/// id, as docker prints the id of a container (TODO/machine.md T-2042).
pub(crate) fn run_detached(verb: &str, image: &str, want: &Want) -> i32 {
    match create(verb, image, want) {
        Ok(name) => {
            hint(&name);
            println!(
                "{}",
                find(&name).map_or(name, |r| r.id_or_name().to_string())
            );
            0
        }
        Err(c) => c,
    }
}

/// Make the machine and start its keeper; give its name. Each refusal is
/// on stderr (TODO/machine.md T-1933: a foreground run uses it too, and its
/// stdout is the output of the command only).
fn create(verb: &str, image: &str, want: &Want) -> Result<String, i32> {
    let (mem, lifetime, publish) = (want.mem, want.lifetime, want.publish);
    let root = machines::root();
    let name = match want.name {
        Some(n) if !machines::valid_name(n) => {
            eprintln!("podvm {verb}: {n:?} is no valid name ([a-zA-Z0-9][a-zA-Z0-9_.-]*)");
            return Err(EXIT_FLAG_ERROR);
        }
        Some(n) => n.to_string(),
        None => fresh_name(&root)?,
    };
    let dir = machines::dir_in(&root, &name);
    if dir.exists() {
        eprintln!(
            "podvm {verb}: the name {name:?} is in use; `podvm rm {name}` removes the old one"
        );
        // TODO/cli.md T-2202: one rule with the record of `create` and `run`.
        return Err(podvm_probe::exit::before_start(verb, EXIT_CLI_ERROR));
    }
    // The kind of the name decides the network, before any fetch.
    let desktop = podvm_windows::catalog::name_of(image)
        .and_then(|n| podvm_windows::catalog::resolve(n).ok())
        .is_some_and(|e| e.kind == Kind::Iso);
    if !publish.is_empty() && !desktop {
        eprintln!(
            "podvm {verb}: -p needs a guest with a network: {image} has none; a setup ISO \
             of the catalog (windows:2025, 11, 10) has one (TODO/machine.md T-1869)"
        );
        return Err(EXIT_FLAG_ERROR);
    }
    // TODO/machine.md T-1872: the plan of the copy, before any fetch.
    if !want.volumes.is_empty() && !desktop {
        eprintln!(
            "podvm {verb}: -v needs a guest with an agent: {image} has none; a setup ISO of \
             the catalog (windows:2025, 11, 10) takes a copy (TODO/machine.md T-1872)"
        );
        return Err(EXIT_FLAG_ERROR);
    }
    let items = volume::plan(want.volumes).map_err(|why| {
        eprintln!("podvm {verb}: {why}");
        EXIT_FLAG_ERROR
    })?;
    let (base, flavor) = base_of(verb, image)?;
    super::plan::provide(verb, flavor != "dos")?;
    let accel = super::plan::accelerator()?;
    let r = Record {
        name: name.clone(),
        image: image.to_string(),
        base: base.display().to_string(),
        flavor: flavor.to_string(),
        created: std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0),
        lifetime: lifetime.unwrap_or(machines::DEFAULT_LIFETIME_SECS),
        memory_mib: mem
            .map(|m| m / (1 << 20))
            .unwrap_or(if flavor == "dos" { 512 } else { 4096 }),
        cpus: CPUS,
        forwards: publish.join(","),
        // A DOS or ValidationOS guest has no NIC: `none` is its state.
        net: if want.net_none && flavor == "desktop" {
            "none".to_string()
        } else {
            String::new()
        },
        id: machines::new_id(&name),
        ..Default::default()
    };
    if let Err(why) = make(&r, &dir, accel) {
        let _ = std::fs::remove_dir_all(&dir);
        eprintln!("podvm {verb}: {name}: {why}");
        return Err(EXIT_RUNTIME_ERROR);
    }
    match start_keeper(&name, accel, &dir) {
        Ok(()) if items.is_empty() => Ok(name),
        Ok(()) => copy_volumes(verb, &name, &items),
        Err(why) => {
            eprintln!("podvm {verb}: {name}: {why}");
            let _ = stop_record(&root, &name, STOP_GRACE);
            let _ = std::fs::remove_dir_all(&dir);
            Err(EXIT_RUNTIME_ERROR)
        }
    }
}

/// TODO/machine.md T-1872: copy the volumes into the new machine `name`;
/// where the copy fails, remove the machine.
fn copy_volumes(verb: &str, name: &str, items: &[volume::Item]) -> Result<String, i32> {
    let sock = machines::qga_socket(&machines::root(), name);
    match volume::copy(&sock, items) {
        Ok((files, bytes)) => {
            eprintln!(
                "podvm {verb}: {name}: -v copied {files} files ({bytes} bytes) into the guest; \
                 it is a copy: a write in the guest does not reach the host"
            );
            Ok(name.to_string())
        }
        Err(why) => {
            eprintln!("podvm {verb}: {name}: -v: {why}; podvm removes the machine");
            let _ = life::remove(verb, name, true);
            Err(EXIT_RUNTIME_ERROR)
        }
    }
}

/// The directory of a new machine: the overlay, the mailbox, the UEFI
/// variables and the record.
fn make(r: &Record, dir: &Path, accel: Accel) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let plan = plan_of(r, dir, accel);
    let base = std::fs::canonicalize(&r.base).unwrap_or_else(|_| PathBuf::from(&r.base));
    podvm_windows::emulator::run_steps(&podvm_windows::overlay_argv(
        &super::plan::qemu_img(),
        &base,
        &plan.root,
    ))
    .map_err(|e| e.to_string())?;
    let m = mailbox(&r.flavor).map_err(|e| e.to_string())?;
    std::fs::write(&plan.mailbox, m.image()).map_err(|e| e.to_string())?;
    if r.flavor != "dos" {
        let (_, vars) = super::plan::firmware();
        std::fs::copy(&vars, &plan.firmware_vars)
            .map_err(|e| format!("{}: {e}", vars.display()))?;
    }
    machines::write(&machines::root(), r).map_err(|e| e.to_string())
}

/// The record of `name`, when a machine has that name.
pub(crate) fn find(name: &str) -> Option<Record> {
    machines::find_in(&machines::root(), name) // T-2042: or its id
}

/// End the emulator of `name`: `guest-shutdown` through the agent of a
/// full Windows guest (T-1868), then ACPI power-off, then QMP `quit`, then
/// SIGKILL to its process group; then wait for the keeper. Gives the end
/// that it wrote, or `None` where the machine did not run.
fn stop_record(root: &Path, name: &str, grace: Duration) -> Option<String> {
    let r = machines::read(root, name)?;
    if !r.running() {
        return None;
    }
    let sock = machines::socket(root, name);
    let mut how = "SIGKILL";
    if r.flavor == "desktop" && agent::graceful(root, &r) {
        how = "guest-shutdown";
    }
    // TODO/machine.md T-1994: a guest of `run -d` gets SIGTERM, as `docker
    // stop` gives one: the keeper forwards it to the command in the guest
    // (T-2041), and the exit code of the command ends the record.
    // TODO/machine.md T-1954 (PodUtils/podvm#539): the grace is the one of
    // `stop -t`, as docker's is.
    let termed = r.flavor == "linux" && machines::alive(r.keeper_pid, r.keeper_start);
    if termed && life::sigterm_keeper(&r, grace) {
        return machines::read(root, name).map(|now| now.ended);
    }
    let qmp = r
        .running()
        .then(|| podvm_windows::qmp::Monitor::connect(&sock, Duration::from_secs(2)));
    if let Some(Ok(mut m)) = qmp {
        let _ = m.call("system_powerdown");
        let t0 = Instant::now();
        // A Linux guest boots with `acpi=off` and takes no power button.
        let grace = if r.flavor == "linux" {
            Duration::ZERO
        } else {
            STOP_GRACE
        };
        while t0.elapsed() < grace && r.running() {
            std::thread::sleep(Duration::from_millis(250));
        }
        how = "ACPI power-off";
        if r.running() {
            m.quit();
            std::thread::sleep(Duration::from_millis(500));
            how = "QMP quit";
        }
    }
    if r.running() {
        let _ = podvm_probe::sys::kill(-i64::from(r.emulator_pid), 9);
        how = "SIGKILL";
    }
    let t0 = Instant::now();
    while t0.elapsed() < Duration::from_secs(10)
        && (r.running() || machines::alive(r.keeper_pid, r.keeper_start))
    {
        std::thread::sleep(Duration::from_millis(100));
    }
    let end = if termed {
        // As `docker stop` after its grace: the exit code of a SIGKILL.
        format!(
            "stopped by podvm stop ({how}) after {} s of SIGTERM, exit code 137",
            grace.as_secs()
        )
    } else if r.flavor == "linux" {
        // No keeper got the SIGTERM: say so, with the code of a SIGKILL.
        format!("stopped by podvm stop ({how}) with no keeper, exit code 137")
    } else {
        format!("stopped by podvm stop ({how})")
    };
    if let Some(mut now) = machines::read(root, name) {
        now.ended = end.clone();
        let _ = machines::write(root, &now);
    }
    Some(end)
}

/// The line of a new desktop machine on stderr: the user, and the verbs
/// that give the password and wait for RDP. It never holds the password
/// (TODO/machine.md T-1869).
fn hint(name: &str) {
    if find(name).is_some_and(|r| r.flavor == "desktop") {
        eprintln!(
            "podvm: {name}: the user is podvm; `podvm windows creds {name}` prints the \
             password, `podvm windows rdp {name}` waits for RDP on a port of -p"
        );
    }
}

/// `podvm stop [-t N] NAME` of a machine: `grace` is the time of `-t`.
pub(crate) fn stop(name: &str, grace: Duration) -> i32 {
    let _ = stop_record(&machines::root(), name, grace);
    println!("{name}");
    0
}

/// `rm` of `want` where a machine has that name; `None` for no machine.
pub(crate) fn rm_if(want: &str, force: bool) -> Option<i32> {
    find(want).map(|r| rm(&r.name, force))
}

/// True where `o` gives `-p` to a run that is not `run -d windows:NAME`
/// (TODO/machine.md T-1869, TODO/cli.md T-2292).
pub(crate) fn publish_refused(verb: &str, o: &crate::run::Opts) -> bool {
    let windows = verb == "run" && o.detach && super::named(o.image.as_deref());
    !windows && !o.publish.is_empty()
}

/// `run -d windows:NAME`, where the run is detached and names the catalog.
/// Each other run with `-p` is refused by name (TODO/machine.md T-1869).
pub(crate) fn detach_if(verb: &str, o: &crate::run::Opts) -> Option<i32> {
    if verb == "run" && o.detach && super::named(o.image.as_deref()) {
        if let Err(c) = crate::run::windows_door::refuse(verb, o) {
            return Some(c);
        }
        let want = Want {
            name: o.name.as_deref(),
            mem: o.mem,
            lifetime: o.timeout,
            publish: &o.publish,
            net_none: o.net_none,
            volumes: &o.volumes,
        };
        return Some(run_detached(
            verb,
            o.image.as_deref().unwrap_or_default(),
            &want,
        ));
    }
    publish_refused(verb, o).then(|| {
        eprintln!(
            "podvm {verb}: -p publishes a port of a detached Windows guest only (run -d -p \
             HOST:GUEST windows:NAME); this payload shares the network of this machine, so a \
             port it opens is already a port of this machine (TODO/machine.md T-1869)"
        );
        EXIT_FLAG_ERROR
    })
}

mod agent; // TODO/machine.md T-1868
pub(crate) use agent::{cp_if, exec};
mod keep; // TODO/machine.md T-1870: the keeper of the emulator
pub(crate) use keep::keeper;
use keep::start_keeper;
mod life; // TODO/machine.md T-1870
pub(crate) use life::{rm, start_if};
// TODO/machine.md T-1933: a foreground run of a golden image on the agent.
pub(crate) mod once;
// TODO/machine.md T-1869, T-1870: the verbs that read a machine.
mod view;
pub(crate) use view::{logs, port, screenshot};
mod rdp; // TODO/machine.md T-1869
mod volume; // TODO/machine.md T-1872
pub(crate) use rdp::{creds, rdp};
mod viewer; // TODO/machine.md T-1899
pub(crate) use viewer::view;
