use super::*;
use podvm_enter::ExitCode as _;

mod init_image; // TODO/enter.md T-2002
mod pid_ns; // TODO/enter.md T-2054 item 1
mod tee;

mod record;
use record::*;

/// `run`. With `--report PATH`, one JSON document of the run goes to PATH
/// at its end, also where podvm refuses (TODO/cli.md T-1695).
pub fn run(args: &[String]) -> i32 {
    let _ = super::report::take_path();
    let _ = super::report::take_parsed();
    let _ = super::report::take_guest();
    let mut r = super::report::Report::begin();
    let code = run_inner(args, &mut r);
    // TODO/machine.md T-1803: a guest tier ran the payload; its code is the
    // payload's, not a refusal.
    if let Some(g) = super::report::take_guest() {
        r.guest(g, code);
    }
    // TODO/cli.md T-1802: a run refused after the parse and before
    // `prepare` gets the image and the command of the parse, never the
    // argv of podvm, which holds the values of `-e`.
    if let Some((image, command)) = super::report::take_parsed() {
        r.parsed(image, command);
    }
    // TODO/cli.md T-1801: the parser noted the path; a word of the payload
    // is never read as podvm's.
    if let Some(path) = super::report::take_path() {
        r.end(code);
        if let Err(e) = r.write(&path) {
            // TODO/cli.md T-1825: a caller that reads the code believes it
            // has a report; the code of the payload is named instead.
            eprintln!(
                "podvm run: --report: the report could not be written: {e}; the payload \
                 exited {code} (TODO/cli.md T-1695, T-1825)"
            );
            return podvm_image::error::EXIT_RUNTIME_ERROR;
        }
        // TODO/cli.md T-1825: a detached payload that ended before this
        // write left its end in the record; the launcher finishes the
        // report when the payload ends later.
        if let (true, Some(id)) = (r.detached, r.container.as_deref())
            && let Ok(s) = podvm_image::open_store()
            && let Ok(c) = podvm_supervise::get(&s, id)
        {
            let abs = std::path::absolute(&path).unwrap_or(path.clone());
            let _ = super::report::finish_detached(&abs, &c); // T-2201
        }
    }
    code
}

fn run_inner(args: &[String], r: &mut super::report::Report) -> i32 {
    let store = match podvm_image::open_store() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("podvm run: {e}");
            return e.exit_code();
        }
    };
    let p = match prepare(args, &store, "run") {
        Ok(p) => p,
        Err(code) => return super::tmpfs::dirs::removed(&store, code), // T-1952
    };
    r.prepared(&p);
    let mut err = std::io::stderr().lock();

    // ⭐ M4. `-d` hands the container to a detached launcher and returns as soon
    // as its payload is running, which is a condition rather than a duration:
    // TODO/supervise.md T-0602.
    if p.detach {
        // ⚠ The banner was printed by `prepare`, which had to print it before
        // running T-0412's steps inside the rootfs.
        drop(err);
        let c = match podvm_supervise::create(
            &store,
            p.name.as_deref(),
            &p.image,
            &p.record.manifest_digest,
            &p.rootfs,
            p.argv.clone(),
            p.env.clone(),
            p.working_dir.clone(),
            &p.rung,
            p.completion.clone(),
            p.completion_degraded,
            crate::lifecycle::detached_drive(p.userland.as_ref()),
        ) {
            Ok(c) => c,
            Err(e) => {
                eprintln!("podvm run: {e}");
                let _ = std::fs::remove_file(&p.memo_host_path);
                // OQ-03 of the outside pass (T-1970): a refused `run -d`
                // (a name in use) leaves no tree, as `create` (T-1709).
                super::drop_unrecorded(&store, &p.rootfs);
                return crate::lifecycle::record_code("run", &e); // T-2202
            }
        };
        let kept = podvm_supervise::set_wall(&store, &c.id, p.wall_ms)
            .and_then(|_| podvm_supervise::set_hardening(&store, &c.id, p.hardening.clone()))
            .and_then(|_| crate::lifecycle::rm_at_end(&store, &c.id, p.rm)); // T-2074
        if let Err(e) = kept {
            eprintln!("podvm run: {e}");
            let _ = podvm_supervise::remove(&store, &c.id, true);
            return podvm_image::error::EXIT_RUNTIME_ERROR;
        }
        // ⭐ T-0710: the ephemeral memo becomes the container's, beside its
        // record. The environment already carries the constant descriptor
        // number, so nothing in it moves with the file.
        let dest = podvm_supervise::table::memo_path(&store, &c.id);
        if let Err(e) = std::fs::rename(&p.memo_host_path, &dest) {
            eprintln!("podvm run: the ownership memo could not be stored: {e}");
            let _ = podvm_supervise::remove(&store, &c.id, true);
            return podvm_image::error::EXIT_RUNTIME_ERROR;
        }
        return match podvm_supervise::start_coded(&store, &c.id, &p.record) {
            Ok(c) => {
                super::cgroup::hand_over(); // TODO/supervise.md T-2201
                println!("{}", c.id);
                r.ran = true;
                r.container = Some(c.id.clone());
                0
            }
            Err((e, code)) => {
                eprintln!("podvm run: {e}");
                // ⚠ The record is removed again: a container that could not be
                // started is not one `ps` should list as created, and leaving
                // it would also hold its name against a retry.
                let _ = podvm_supervise::remove(&store, &c.id, true);
                // TODO/cli.md T-2070, OR-B38-12: the code of a foreground run
                // (127 not found, 126 not invocable).
                code.unwrap_or(podvm_image::error::EXIT_RUNTIME_ERROR)
            }
        };
    }

    // ---------------------------------------------------- the foreground entry
    let held = match store.hold(&p.record) {
        Ok(h) => h,
        Err(e) => {
            let _ = writeln!(err, "podvm run: {e}");
            let _ = std::fs::remove_file(&p.memo_host_path);
            return podvm_image::error::EXIT_RUNTIME_ERROR;
        }
    };
    // TODO/cli.md T-2108: the read-only root, before the open of the root.
    if let Err(e) = super::read_only::seal_foreground(&p) {
        eprintln!("podvm run: --read-only: {e} (TODO/cli.md T-2108)"); // reentrant
        let _ = std::fs::remove_file(&p.memo_host_path);
        return podvm_image::error::EXIT_RUNTIME_ERROR;
    }
    let root = match RootDir::open(&p.rootfs) {
        Ok(r) => r,
        Err(e) => {
            let _ = writeln!(err, "podvm run: {e}");
            let _ = std::fs::remove_file(&p.memo_host_path);
            return e.exit_code();
        }
    };
    // ⭐ T-0710: the host memo, handed as a descriptor that survives the
    // `chroot` and the `execve`. The file lives beside no container record
    // here, but still on the host under staging, where the payload cannot
    // reach it by path.
    let memo = match crate::interpose::open_memo(&p.memo_host_path) {
        Ok(f) => f,
        Err(e) => {
            let _ = writeln!(
                err,
                "podvm run: the ownership memo could not be opened: {e}"
            );
            let _ = std::fs::remove_file(&p.memo_host_path);
            return podvm_image::error::EXIT_RUNTIME_ERROR;
        }
    };
    use std::os::fd::AsRawFd;
    let memo_host = memo.as_raw_fd() as i64;
    // ⭐ TODO/enter.md T-0501. The host paths open HERE, before the fork
    // whose child chroots: a descriptor opened now keeps working after the
    // root changes, and it is the only thing that crosses the boundary.
    let mut pass = vec![(crate::interpose::MEMO_CHILD_FD, memo_host)];
    let mut env = p.env.clone();
    let volumes = podvm_supervise::launcher::binds_of(&env);
    env.retain(|e| !e.starts_with("PODVM_BINDS=") && !e.starts_with("PODVM_BINDS_BASE="));
    podvm_enter::read_only::take(&mut env); // TODO/cli.md T-2108: sealed above
                                            // TODO/machine.md T-1968: the tmpfs mounts with a limit, as the volumes.
    let tmpfs = podvm_supervise::launcher::tmpfs::of(&env);
    podvm_supervise::launcher::tmpfs::drop_var(&mut env);
    let qemu = podvm_supervise::launcher::qemu::take(&mut env); // TODO/enter.md T-2118
    let (tmpfs, qemu) = match tmpfs.and_then(|t| Ok((t, qemu?))) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("podvm run: {e}"); // stderr is reentrant on this thread
            let _ = std::fs::remove_file(&p.memo_host_path);
            return podvm_image::error::EXIT_RUNTIME_ERROR;
        }
    };
    if p.userland.is_none() {
        podvm_supervise::table::for_a_root(&mut env, &mut pass); // T-2054: a root
    }
    match podvm_enter::device::specs_of(&env).and_then(|s| podvm_enter::device::open_all(&s)) {
        Ok(opened) => {
            pass.extend(opened.pass.iter().copied());
            podvm_enter::device::push_serve(&mut env, &opened);
        }
        Err(e) => {
            let _ = writeln!(err, "podvm run: {e}");
            drop(memo);
            let _ = std::fs::remove_file(&p.memo_host_path);
            return e.exit_code();
        }
    }
    // TODO/cli.md T-1760: `-t` gives the payload a pty, as docker's does.
    let mut pty = None;
    if p.tty {
        match super::pty::Pty::open().and_then(|t| Ok((t.slaves()?, t))) {
            Ok((slaves, t)) => {
                if crate::initns::takes(&p.env) {
                    t.carry_only(); // T-2002: the init has the pty of the command
                }
                let fd = |i: usize| super::pty::raw(&slaves[i]);
                pass.extend([(0, fd(0)), (1, fd(1)), (2, fd(2))]);
                pty = Some((t, slaves));
            }
            Err(e) => {
                let _ = writeln!(
                    err,
                    "podvm run: -t: podvm could not open a pty: {e} (TODO/cli.md T-1760)"
                );
                drop(memo);
                let _ = std::fs::remove_file(&p.memo_host_path);
                return podvm_image::error::EXIT_RUNTIME_ERROR;
            }
        }
    }
    let pid_init = pid_ns::wanted(&p);
    let ctty = super::pty::session::ctty(p.tty && p.interactive, crate::initns::takes(&p.env));
    let mut plan = Plan {
        argv: podvm_enter::envvar::os(p.argv.clone()),
        env: podvm_enter::envvar::os(env),
        working_dir: p.working_dir.clone(),
        fds: Fds { pass, ctty }, // T-2171: with `-it` the payload's session
        // ⚠ Empty, as the launcher's: `prepare` printed it before T-0412's steps.
        banner: String::new(),
        path_dirs: podvm_enter::path_from(&p.env),
        names: podvm_enter::NAMES,
        limits: p.hardening.limits(),
        no_new_privs: p.hardening.no_new_privs,
        // TODO/supervise.md T-1748: the payload gets SIGKILL when this
        // podvm dies (a caller's SIGKILL on a timeout), as the payload of
        // `run -d` does with its launcher (T-1732). The fork below is on
        // this thread, which waits for the payload: PR_SET_PDEATHSIG
        // follows the creating thread (T-0603).
        die_with_parent: true,
        confine: p.confine.clone(),
        // TODO/enter.md T-1908: pod-enter names a UTS namespace of the
        // namespace rung (podcrates v0.52.0), unless podvm owns one already.
        hostname: (p.rung.as_str() == podvm_probe::select::Rung::Namespace.word()
            && !crate::userns::owns_uts())
        .then(|| {
            p.env
                .iter()
                .find_map(|e| e.strip_prefix("PODVM_HOSTNAME="))
                .map(str::to_string)
        })
        .flatten(),
        // TODO/enter.md T-1920: in the user namespace of a run, podvm
        // binds the volumes itself (`userns::bind_volumes`), except those
        // at or under `/tmp` and `/dev`, which pod-enter binds after its
        // tmpfs (OQ-01) and its devices (T-2196).
        volumes,
        // TODO/enter.md T-1927: the ids of `--user` or the image's `USER`;
        // T-2105: else 0:0 in a namespace of one id (`podvm_enter::lock`).
        userns_ids: podvm_enter::lock::payload_ids(podvm_supervise::table::userns_ids_of(&p.env)),
        // TODO/enter.md T-2054 item 1: pod-enter's PID namespace where podvm
        // opened none (uid 0, `PODVM_USERNS=0`), as `run -d` (T-1930).
        pid_namespace: pid_init,
        relay_title: pid_init.then(|| podvm_enter::TITLE_INIT.into()), // podcrates `v0.82.1`
        tmpfs,
        read_only_root: false, // T-2128: podvm's own seal (`read_only::seal_foreground`)
        qemu,                  // podcrates `v0.88.0`: pod-enter registers it (TODO/enter.md T-2118)
        // TODO/cli.md T-2181: `-t` takes the caller's `/dev/pts`; a volume there wins (T-2196).
        pts: match pty {
            Some(_) => podvm_enter::PtsSource::Caller,
            None => podvm_enter::PtsSource::New,
        },
        umask: Some(podvm_enter::umask::PAYLOAD), // podcrates `v0.89.0` (T-2236)
        caps: None,                               // podcrates `v0.90.0` (T-2276)
    };
    podvm_supervise::launcher::qemu::fit(&mut plan); // TODO/enter.md T-2118, T-2219
                                                     // ⭐ T-0204 and T-0211. The lock is handed to the payload immediately
                                                     // before the fork that leads to its exec, and to nothing else.
                                                     // ⭐ TODO/supervise.md T-1421. The foreground record is created
                                                     // before the entry, and the payload's stdout is teed to its log:
                                                     // every foreground run leaves a record `ps -a` lists as `Exited`.
                                                     // TODO/cli.md T-2100 (OR-B41-06): no SIGPIPE ends podvm while the
                                                     // record is there; the record ends, or `--rm` removes it.
    let _pipe = crate::names::stdout::catch_pipe();
    let mut fg = match fg_begin(&store, &p) {
        Ok(f) => f,
        Err(code) => {
            drop(memo);
            let _ = std::fs::remove_file(&p.memo_host_path);
            return code;
        }
    };
    // ⛔ TODO/supervise.md T-1708: podvm is the child subreaper of the
    // payload's tree, so an orphan of the payload is reached at the end.
    // In podvm's own PID namespace pid 1 takes each orphan and reaps it at
    // once, as docker's init does, and the end of the run ends each process
    // of the namespace (`userns::end_tree`; TODO/cli.md T-2087, OR-B40-05).
    let own_ns = crate::userns::active();
    let reaper = !own_ns && podvm_supervise::tree::become_subreaper();
    // TODO/enter.md T-2054 (OQ-08): in podvm's PID namespace, and in the
    // one of pod-enter, no process of the tree outlives podvm's end of it,
    // so podvm keeps the lock and the payload gets no descriptor of the
    // store; elsewhere the payload holds it (T-0204).
    if !own_ns
        && !plan.pid_namespace
        && let Err(e) = held.hand_to_payload()
    {
        let _ = writeln!(err, "podvm run: {e}");
        fg_end(&store, fg, podvm_image::error::EXIT_RUNTIME_ERROR);
        drop(memo);
        let _ = std::fs::remove_file(&p.memo_host_path);
        return podvm_image::error::EXIT_RUNTIME_ERROR;
    }
    // TODO/cli.md T-1655: `--timeout` ends the tree at the bound.
    let wall = p.wall_ms.map(super::wall::arm_wall);
    // ⭐ TODO/packaging.md T-1003. A forced launch rung drives through the
    // ladder; unset means the chroot by path below, untouched. The banner
    // names the entered rung, so a forced run says where it went.
    // From here the payload is entered: its code is its own (T-1695).
    r.ran = true;
    r.container = Some(fg.id.clone());
    let relay = pty.map(|(t, slaves)| (t.relay(p.interactive), slaves)); // #545
    let code = match p.ladder {
        Some(mode) => {
            let _ = writeln!(
                err,
                "podvm run: entering on the {} rung at PODVM_MODE's request \
                 (TODO/packaging.md T-1003)",
                mode.name()
            );
            // T-1707: a relative program resolves against the workdir.
            let argv0 = p.argv.first().cloned().unwrap_or_default();
            let argv0 = podvm_enter::program_in(&argv0, &plan.working_dir);
            // TODO/supervise.md T-1786: the hold, as on the other rungs.
            let hold = &mut fg.hold;
            let (st, id) = (&store, fg.id.clone());
            match crate::ladder::enter_forced(
                &root,
                &plan,
                mode,
                &p.rootfs,
                &argv0,
                &plan.path_dirs,
                &p.findings,
                store.root(),
                &p.record.manifest_digest,
                &mut |pid, err| take_hold(st, &id, pid, hold, err),
                &mut err,
            ) {
                Ok(c) => c,
                Err(e) => {
                    let _ = writeln!(err, "podvm run: {e}");
                    e.exit_code()
                }
            }
        }
        None => {
            // ⭐ TODO/enter.md T-1317 and T-1410. The no-chroot families
            // enter through the one shared drive beside the chroot
            // sequence below, so `run` and `exec` cannot diverge on it.
            if let Some(u) = &p.userland {
                let hold = &mut fg.hold;
                let (st, id) = (&store, fg.id.clone());
                let outcome = crate::lifecycle::enter_userland_with(
                    "run",
                    &root,
                    &plan,
                    u,
                    &mut err,
                    &mut |pid, err| take_hold(st, &id, pid, hold, err),
                );
                if !outcome.entered {
                    r.ran = false;
                    fg_end(&store, fg, outcome.code);
                    drop(memo);
                    let _ = std::fs::remove_file(&p.memo_host_path);
                    return outcome.code;
                }
                outcome.code
            } else if crate::initns::takes(&p.env) {
                init_image::run(&p, &plan, &store, &mut fg, &mut err)
            } else {
                // ⭐ TODO/enter.md T-1339. The namespace rung where
                // `prepare` selected it (`p.rung` is the entered word it
                // set beside the banner), with the chroot fallback named
                // on the banner; the chroot sequence everywhere else.
                let child = if p.rung.as_str() == podvm_probe::select::Rung::Namespace.word() {
                    pid_ns::spawn(&root, &mut plan, &held, &mut err)
                } else {
                    podvm_enter::spawn(&root, &plan, &mut err)
                };
                // TODO/supervise.md T-1786: the record reads `Running`
                // while the payload runs. A hold that cannot start leaves
                // the run as it was: the record lands at the end.
                let code = child.and_then(|c| {
                    note_entered(&store, &fg.id, &c, &p.rung, r); // #547
                    take_hold(&store, &fg.id, c.pid, &mut fg.hold, &mut err);
                    podvm_enter::wait_forwarding(&c, &mut err)
                });
                match code {
                    Ok(c) => c,
                    Err(e) => {
                        let _ = writeln!(err, "podvm run: {e}");
                        e.exit_code()
                    }
                }
            }
        }
    };
    if let Some((relay, slaves)) = relay {
        drop(slaves);
        match relay {
            Ok(r) => r.finish(),
            Err(e) => {
                let _ = writeln!(err, "podvm run: -t: the relay of the pty: {e}");
            }
        }
    }
    if wall.is_some_and(super::wall::Wall::disarm) {
        r.timed_out = true;
        let _ = writeln!(
            err,
            "podvm run: --timeout {} s came: the payload's tree was killed (TODO/cli.md T-1655)",
            p.wall_ms.unwrap_or(0) / 1000
        );
    }
    super::exit_note::note(code, &plan, &p.rootfs, &mut err);
    end_tree(reaper, &mut err);
    drop(err);
    // ⭐ TODO/supervise.md T-1421. The record lands `Exited` with the code
    // and the times (or is removed under `--rm`), after stdout is
    // restored so no logged byte is still in flight.
    fg_end(&store, fg, code);
    // ⭐ T-0710: the ephemeral memo goes with the run. The child holds its own
    // dup past the `execve`; this handle and the staging file are the parent's.
    drop(memo);
    let _ = std::fs::remove_file(&p.memo_host_path);

    // ⭐ TODO/image.md T-1709. `--rm` removed the record above, and its own
    // tree with it (`podvm_supervise::remove`). The image's tree stays: it
    // is the source of the next container, and `rmi` and `image prune`
    // remove it.
    drop(held);
    code
}

/// Hand the payload's resolved guest path to the interposer, T-0413.
///
/// [`podvm_enter::ladder::GUEST_EXE_VAR`] carries the path the guest kernel
/// would print for `/proc/self/exe`, resolved here because this side owns
/// the rootfs host path and the child's resolution happens past allocation
/// time. A caller-supplied value is scrubbed first: without that a nested
/// `podvm run` would inherit the outer payload's path. Nothing is pushed
/// where nothing resolves, and the interposer prefers a real answer where
/// one exists, so the variable can ride every entry including the no-chroot
/// ones without poisoning them. `root` is the rootfs, or the table of the
/// run, where a payload in a volume has its guest path in the volume
/// (TODO/enter.md T-1653).
pub(crate) fn push_guest_exe<G: podvm_enter::abi::GuestRoot + ?Sized>(
    env: &mut Vec<String>,
    root: &G,
    argv0: &str,
    path_dirs: &[std::ffi::OsString],
) {
    let ours = [podvm_enter::ladder::GUEST_EXE_VAR, podvm_dispatch::SELF_VAR];
    env.retain(|e| !ours.contains(&e.split('=').next().unwrap_or("")));
    // T-2200: a guest path that is not UTF-8 is not pushed (this env is text).
    if let Some(g) =
        podvm_enter::ladder::guest_exe(root, argv0, path_dirs).and_then(|g| g.into_string().ok())
    {
        env.push(format!("{}={g}", podvm_enter::ladder::GUEST_EXE_VAR));
    }
    // TODO/enter.md T-1724: a static child of the loader family enters the
    // native-static rung through podvm itself.
    if podvm_dispatch::available().is_ok()
        && let Ok(me) = std::fs::read_link("/proc/self/exe")
    {
        env.push(format!("{}={}", podvm_dispatch::SELF_VAR, me.display()));
    }
}

#[cfg(test)]
mod tee_tests;
