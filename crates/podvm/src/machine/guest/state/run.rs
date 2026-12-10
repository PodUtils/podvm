//! TODO/machine.md T-2008: one run from a saved state of a guest, or with
//! the save of one.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::time::{Instant, SystemTime};

use podvm_windows::plan::Accel;

use super::super::job::Job;
use super::super::{channel, init, vol, Request};
use super::line::{line, Paths, RootLine};
use super::save::Saved;
use super::store::{files, mark_bad, plan, touch, Files, Plan};
use super::{fingerprint, refusal, wanted, Asks, Shape, Transport, SLOTS, VAR};

/// The job of a run for a guest of a state; `held` is where its command
/// runs (the PID namespace of a held init, or systemd as PID 1).
pub fn job(
    r: &Request,
    nonce: &str,
    vols: &[vol::Vol],
    held: init::Held,
) -> Result<Vec<u8>, String> {
    use std::io::Read;
    let mut seed = [0u8; 32];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut seed))
        .map_err(|e| format!("/dev/urandom: {e}"))?;
    let time_ns = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .map_err(|e| format!("the clock of the host: {e}"))?
        .as_nanos();
    let script = init::job(
        nonce,
        &r.argv,
        &if held == init::Held::Pid1 {
            super::super::pid1::image_env(&r.env)
        } else {
            r.env.clone()
        },
        &r.workdir,
        vols,
        r.channel.as_ref().map(|(_, port)| *port),
        r.pids.as_deref(),
        held,
    );
    Job {
        // TODO/enter.md T-2294: the ids of the command; the saved guest
        // holds no command, so they are no part of the key of a state.
        script: init::with_ids(script, &r.ids, held == init::Held::Ns)?,
        stdin: r.stdin.clone(),
        seed,
        time_ns: u64::try_from(time_ns).map_err(|_| "the clock of the host".to_string())?,
    }
    .frame()
}

/// What the drive of the emulator does for a guest of a state.
pub enum Mode<'a> {
    /// The guest booted now: save its state at the marker of the held
    /// guest, then give the job.
    Save {
        qmp: PathBuf,
        files: &'a Files,
        fingerprint: &'a str,
        mem_mib: u64,
        transport: Transport,
        unique: &'a str,
    },
    /// The guest comes from the state: give the job when the load is
    /// complete and the guest runs.
    Load { qmp: PathBuf },
}

pub struct Warm<'a> {
    pub mode: Mode<'a>,
    /// The nonce of the markers before the job ([`Files::nonce`]).
    pub nonce: &'a str,
    /// The frame of the job, taken when it is sent.
    pub frame: Option<Vec<u8>>,
    /// The save, where the drive made one.
    pub saved: Option<Result<Saved, String>>,
}

/// How the drive of the emulator ended.
pub enum Driven {
    /// The run ended with this exit code.
    Code(i32),
    /// The guest of a state did not reach the command, for this reason:
    /// the caller boots a guest with no state.
    Cold(String),
    /// TODO/machine.md T-2016: the emulator ended on a signal of a crash
    /// before the guest reached the command (QEMU 8.2 under TCG with more
    /// than one vCPU): the caller boots once more.
    Again(String),
}

/// What [`run`] gives the boot of a guest.
pub enum Outcome {
    /// The run ended with this exit code.
    Done(i32),
    /// Boot as a run with no state.
    Boot,
}

/// What the boot of a guest has when it asks for a state.
pub struct Ctx<'a> {
    pub accel: Accel,
    pub qemu: &'a Path,
    pub kernel: &'a Path,
    /// The base archive of the image, for a root in the initramfs.
    pub base: Option<&'a Path>,
    /// The root disk with systemd as PID 1 (TODO/machine.md T-1994): its
    /// line, with the nonce of the state set by [`run`].
    pub root: Option<RootLine<'a>>,
    /// The modules of the network and of the volumes (and of the root
    /// disk), for the guest.
    pub modules: &'a [(String, PathBuf)],
    /// True where the guest has podvm and the 9p modules ([`Asks::pinned_kernel`]).
    pub pinned_kernel: bool,
    /// The release of the kernel of the image (TODO/machine.md T-1994), or
    /// none for the pin: its archive has the mark of the release, and
    /// `guest-root` loads each module of [`RootLine::load`].
    pub image_kernel: Option<&'a str>,
    /// podvm goes into the guest with no module file (TODO/machine.md
    /// T-2197, T-2269: a kernel that builds its drivers in).
    pub podvm: bool,
    /// The SHA-256 of a kernel of a variable (TODO/machine.md T-2269).
    pub kernel_sha256: Option<&'a str>,
    /// The stderr of the guest goes over a virtio port (T-2121).
    pub virtio_err: bool,
    /// The guest has the virtio balloon (TODO/machine.md T-2123).
    pub balloon: bool,
    /// The modules of the list of the archive: the balloon driver of the
    /// Alpine kernel (T-2123; a state takes no `--podvm-engine`).
    pub engine: &'a [String],
    /// The notice of the tier: said here once the guest is about to start,
    /// so that `--verbose` names the root and the kernel on this route too
    /// (TODO/machine.md T-1994).
    pub notice: &'a super::super::line::Notice,
}

/// Try the run from a saved state, or with the save of one.
pub fn run(r: &Request, c: &Ctx) -> Outcome {
    let say = |what: &str| {
        if r.loud {
            eprintln!(
                "podvm {}: machine tier: {what} (TODO/machine.md T-2008)",
                r.verb
            );
        }
    };
    let init_image = r.env.iter().any(|e| e == crate::initns::MARK);
    if !init_image {
        return Outcome::Boot;
    }
    let first = match wanted(std::env::var(VAR).ok().as_deref()) {
        Ok(Some(t)) => t,
        Ok(None) => return Outcome::Boot,
        Err(e) => {
            eprintln!("podvm {}: machine tier: {e}", r.verb);
            return Outcome::Done(podvm_image::error::EXIT_FLAG_ERROR);
        }
    };
    if let Some(why) = refusal(&Asks::of(r, init_image, c.pinned_kernel)) {
        say(&format!("the guest boots: {why}"));
        return Outcome::Boot;
    }
    // Only `guest-root` loads the modules of a kernel of the image.
    if c.image_kernel.is_some() && c.root.is_none() {
        say("the guest boots: a state of the kernel of the image needs the root disk");
        return Outcome::Boot;
    }
    // The fingerprint: the script and the line with fixed names; on the
    // root disk (T-1994) also the SHA-256 of the disk, from its trailer.
    let held = match c.root {
        Some(_) => init::Held::Pid1,
        None => init::Held::Ns,
    };
    let template = |n: &str| match held {
        init::Held::Pid1 => init::template_pid1(n, !r.net_none),
        _ => init::template(n, !r.net_none),
    };
    let sha = match c
        .root
        .as_ref()
        .map(|l| super::super::disk::root::read_trailer(l.disk))
    {
        None => None,
        Some(Ok((_, sha))) => Some(sha),
        Some(Err(e)) => {
            say(&format!("the guest boots: the root disk: {e}"));
            return Outcome::Boot;
        }
    };
    let fixed = Paths {
        virtio_err: c.virtio_err,
        balloon: c.balloon,
        ..Paths::fixed(c.root.as_ref())
    };
    let shape = Shape {
        digest: r.digest,
        accel: c.accel,
        qemu: c.qemu,
        kernel: c.kernel,
        release: c.image_kernel,
        variable: c.kernel_sha256,
        mem: r.mem,
        line: &line(r, c.accel, 0, Path::new("KERNEL"), &fixed),
        script: &template("NONCE"),
        root: sha.as_deref(),
    };
    let print = match fingerprint(&shape) {
        Ok(p) => p,
        Err(e) => {
            say(&format!("the guest boots: no fingerprint of a state: {e}"));
            return Outcome::Boot;
        }
    };
    let files = files(r.store_root, r.digest, &print);
    let nonce = match init::nonce() {
        Ok(n) => n,
        Err(e) => {
            say(&format!("the guest boots: {e}"));
            return Outcome::Boot;
        }
    };
    let vols = vol::of_run(&r.volumes, &r.mapped);
    let frame = match job(r, &nonce, &vols, held) {
        Ok(f) => f,
        Err(e) => {
            say(&format!("the guest boots: {e}"));
            return Outcome::Boot;
        }
    };
    // The memory of the guest of a state: the base archive, and the run
    // archive with podvm and the modules.
    let base_bytes = c
        .base
        .and_then(|b| std::fs::metadata(b).ok())
        .map_or(0, |m| m.len());
    let most = r
        .mem
        .unwrap_or_else(|| super::super::mem::estimate(base_bytes + (64 << 20)));
    let plan = plan(&files, &print, most);
    if let Plan::Boot(why) = &plan {
        say(&format!("the guest boots: {why}"));
        return Outcome::Boot;
    }
    super::super::rundir::sweep(&r.store_root.join("machine"));
    let dir = r.store_root.join("machine").join(format!(
        "run-{}-{}",
        std::process::id(),
        nonce.chars().take(8).collect::<String>()
    ));
    let empty = dir.join("slot");
    if let Err(e) = std::fs::create_dir_all(&empty) {
        say(&format!("the guest boots: {}: {e}", empty.display()));
        return Outcome::Boot;
    }
    let sock = super::super::stderr::socket_path(&nonce);
    let qmp = sock.with_extension("qmp");
    let _ = std::fs::remove_file(&sock);
    let _ = std::fs::remove_file(&qmp);
    let initrd = dir.join("initrd.cpio");
    let mut slots: Vec<(PathBuf, bool)> = r
        .volumes
        .iter()
        .map(|(host, _, ro)| (host.clone(), *ro))
        .collect();
    slots.resize(SLOTS, (empty.clone(), true));
    let root_line = c.root.as_ref().map(|l| RootLine {
        nonce: &files.nonce,
        ..l.clone()
    });
    let started = Instant::now();
    let (argv, mut warm) = match &plan {
        Plan::Load(meta) => {
            // The guest of the state has its root in its memory: the
            // emulator needs a file for `-initrd`, and no byte of it.
            if let Err(e) = std::fs::write(&initrd, [0u8; 512]) {
                let _ = std::fs::remove_dir_all(&dir);
                say(&format!("the guest boots: {}: {e}", initrd.display()));
                return Outcome::Boot;
            }
            // `plan` refused a path that is not UTF-8 or that has a comma.
            let incoming = match meta.transport.load_uri(&files.state) {
                Ok(uri) => uri,
                Err(e) => {
                    let _ = std::fs::remove_dir_all(&dir);
                    say(&format!("the guest boots: {e}"));
                    return Outcome::Boot;
                }
            };
            let paths = Paths {
                initrd: &initrd,
                err: &sock,
                qmp: Some(&qmp),
                slots,
                incoming: Some(incoming),
                root: root_line.clone(),
                virtio_err: c.virtio_err,
                balloon: c.balloon,
                net: super::super::loopback::Net::of(c.qemu, &r.env),
            };
            crate::machine::detach::note_size(meta.mem_mib << 20, r.cpus.unwrap_or(1).max(1)); // T-2309
            let argv = line(r, c.accel, meta.mem_mib << 20, c.kernel, &paths);
            let warm = Warm {
                mode: Mode::Load { qmp: qmp.clone() },
                nonce: &files.nonce,
                frame: Some(frame),
                saved: None,
            };
            (argv, warm)
        }
        Plan::Save { .. } => {
            let script = template(&files.nonce);
            let own = c.image_kernel.map(str::to_string); // T-1994
            let made = super::super::archive::tools(c.modules, c.engine.to_vec(), own, c.podvm)
                .and_then(|tools| {
                    // The root disk holds the image: the initrd has podvm's
                    // files only (T-1994).
                    match c.base {
                        Some(b) => std::fs::copy(b, &initrd).map(drop),
                        None => std::fs::write(&initrd, b""),
                    }
                    .map_err(|e| format!("{}: {e}", initrd.display()))?;
                    super::super::run_archive(&script, tools.as_ref(), &[], None)
                        .map_err(|e| format!("the archive of the guest: {e}"))
                })
                .and_then(|extra| {
                    use std::io::Write;
                    std::fs::OpenOptions::new()
                        .append(true)
                        .open(&initrd)
                        .and_then(|mut f| f.write_all(&extra))
                        .map_err(|e| format!("{}: {e}", initrd.display()))
                });
            if let Err(e) = made {
                let _ = std::fs::remove_dir_all(&dir);
                say(&format!("the guest boots: {e}"));
                return Outcome::Boot;
            }
            let mem = super::super::mem::size(r.verb, r.mem, &initrd, true);
            let paths = Paths {
                initrd: &initrd,
                err: &sock,
                qmp: Some(&qmp),
                slots,
                incoming: None,
                root: root_line.clone(),
                virtio_err: c.virtio_err,
                balloon: c.balloon,
                net: super::super::loopback::Net::of(c.qemu, &r.env),
            };
            crate::machine::detach::note_size(mem, r.cpus.unwrap_or(1).max(1)); // T-2309
            let argv = line(r, c.accel, mem, c.kernel, &paths);
            let warm = Warm {
                mode: Mode::Save {
                    qmp: qmp.clone(),
                    files: &files,
                    fingerprint: &print,
                    mem_mib: mem.div_ceil(1 << 20),
                    transport: first,
                    unique: &nonce,
                },
                nonce: &files.nonce,
                frame: Some(frame),
                saved: None,
            };
            (argv, warm)
        }
        Plan::Boot(_) => unreachable!("the plan to boot returned before"),
    };
    let chardev = r.channel.as_ref().map(|_| channel::socket_path(&sock));
    if let Some(ch) = &chardev
        && let Err(e) = channel::make_dir(ch)
    {
        let _ = std::fs::remove_dir_all(&dir);
        say(&format!(
            "the guest boots: the directory of the channel socket: {e}"
        ));
        return Outcome::Boot;
    }
    c.notice.say();
    say(match &plan {
        Plan::Load(_) => {
            "the guest starts from the saved state of this image and guest shape; its clock \
             and its random pool are the ones of this run, and its machine-id, its boot id and \
             its service processes are the ones of the save"
        }
        _ => "the guest boots, and podvm saves its state for the next run of this image",
    });
    let driven = super::super::drive::drive(r, c.qemu, &argv, &nonce, &dir, &sock, Some(&mut warm));
    let _ = std::fs::remove_file(&sock);
    let _ = std::fs::remove_file(&qmp);
    if let Some(dir) = chardev.as_deref().and_then(Path::parent) {
        let _ = std::fs::remove_dir_all(dir);
    }
    let _ = std::fs::remove_dir_all(&dir);
    let loaded = matches!(plan, Plan::Load(_));
    match (&warm.saved, loaded) {
        (Some(Ok(s)), _) => say(&format!(
            "the state of the guest is saved: {} MiB in {:.1} s through {}, {}",
            s.bytes.div_ceil(1 << 20),
            s.took.as_secs_f64(),
            s.transport.word(),
            files.state.display()
        )),
        // A save that failed is a fault of the store or of the emulator:
        // one line, also with no --verbose, and one count in the marker.
        (Some(Err(e)), _) => {
            eprintln!(
                "podvm {}: machine tier: the state of the guest is not saved, and the next run \
                 boots: {e} (TODO/machine.md T-2008)",
                r.verb
            );
            mark_bad(&files, e);
        }
        (None, true) => touch(&files),
        (None, false) => {}
    }
    match driven {
        Driven::Code(code) => Outcome::Done(code),
        Driven::Cold(why) | Driven::Again(why) => {
            eprintln!(
                "podvm {}: machine tier: the guest that podvm {} did not reach the command \
                 after {:.1} s ({why}); podvm boots a guest with no state (TODO/machine.md T-2008)",
                r.verb,
                if loaded {
                    "started from a saved state"
                } else {
                    "booted to save its state"
                },
                started.elapsed().as_secs_f64()
            );
            mark_bad(&files, &why);
            Outcome::Boot
        }
    }
}

/// Send the frame of a job to the serial line of the guest (the stdin of
/// the emulator), from a thread: a frame can be larger than a pipe holds.
/// The thread gives the pipe back, so that it stays open until the end.
///
/// `after_load` is the monitor of an emulator that loads a state: the
/// frame goes when the guest runs. Bytes that come before the end of the
/// load go into the serial port of the emulator and are lost with it.
/// Without a channel, an error of the monitor still gives the frame, and
/// its lead of newlines takes the loss. With a channel, the monitor must
/// first confirm the load. Otherwise, send no job and let the drive boot
/// a fresh guest when the loaded guest does not reach its ready marker.
pub fn send_job(
    stdin: Option<std::process::ChildStdin>,
    frame: Option<Vec<u8>>,
    after_load: Option<std::path::PathBuf>,
    start_channel: Option<impl FnOnce() + Send + 'static>,
) -> Option<std::thread::JoinHandle<std::process::ChildStdin>> {
    let (mut stdin, frame) = (stdin?, frame?);
    Some(std::thread::spawn(move || {
        // An emulator that ended (a state that does not load) closed the
        // pipe: the write gives EPIPE to this thread, and the default
        // action of SIGPIPE must not end podvm before its boot of a guest
        // (measured: exit 141). Blocked in this thread only, as the tee of
        // stdout does (PodUtils/podvm#534).
        let mut old = 0u64;
        let _ = podvm_probe::sys::sigblock(1 << (13 - 1), &mut old);
        if let Some(qmp) = after_load
            && super::save::running(&qmp).is_err()
            && start_channel.is_some()
        {
            return stdin;
        }
        if let Some(start) = start_channel {
            start();
        }
        // A failed write is an emulator that ended: the console says so.
        stdin
            .write_all(&frame)
            .and_then(|()| stdin.flush())
            .unwrap_or(());
        stdin
    }))
}

#[cfg(test)]
#[path = "tests_run.rs"]
mod tests;
