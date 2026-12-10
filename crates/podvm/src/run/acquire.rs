use super::*;

/// The entry banner of `prepare`: the rung podvm enters with, and the notes
/// that ride beside it (the alias, the interposer, each device mapping and
/// the userland account). It answers the banner and the entered rung, which
/// the caller reuses for `--strict` and the container record.
#[allow(clippy::too_many_arguments)]
pub(super) fn entry_banner(
    findings: &podvm_probe::Findings,
    facts: podvm_probe::isolation::Facts,
    userland: Option<&crate::lifecycle::Userland>,
    interpose_note: &str,
    devices: &[podvm_enter::device::Mapping],
    dropped_preload: Option<&str>,
    userland_note: &str,
) -> (
    String,
    podvm_probe::select::Rung,
    podvm_probe::isolation::Opened,
) {
    let selection = podvm_probe::select::Selection::choose(findings);
    // ⭐ T-0804 rule 4. The banner is built from the rung podvm ENTERS with,
    // not the one the machine would permit: the namespace rung where
    // selected (T-1339), the chroot sequence, or, where chroot is denied
    // and a no-chroot family runs, the userland one. One value, so the
    // banner, the container record and `--strict` cannot disagree.
    let entered = userland
        .map(|_| podvm_probe::select::Rung::Userland)
        .unwrap_or_else(|| podvm_enter::entered_rung(selection.rung));
    // T-1953 (#547): the image no longer sends the namespace rung to chroot
    // (podcrates `v0.87.0`, TODO/deps.md T-2128; `super::fallback`).
    // TODO/cli.md T-2053 (OQ-07): what the entry opens, from its facts.
    let opened = podvm_probe::isolation::of_entry(entered, facts)
        .with_ownership(crate::userns::range::ownership()); // TODO/probe.md T-2286, T-2220
    let mut banner = podvm_probe::report::entry_banner_of(findings, &selection, entered, opened);
    // ⭐ TODO/cli.md T-0803. Where podvm was reached under somebody else's
    // name, the banner says which name was used and that this is podvm.
    // Taking the name is the product requirement; taking it silently is what
    // TOOL.md section 4.1 forbids.
    if let Some(note) = crate::names::alias_note() {
        banner.push_str(&note);
    }
    banner.push_str(&crate::userns::shown_line().unwrap_or_default()); // T-2054
    let mapped = crate::userns::range::root_mapped().is_some(); // TODO/probe.md T-2286
    banner.push_str(&crate::userns::range::moved_root_line(findings, mapped).unwrap_or_default());
    banner.push_str(interpose_note);
    // ⭐ TODO/enter.md T-0501. Every mapping is named before anything of
    // the payload's runs: what the guest spelling serves (a duplicate of a
    // host descriptor opened before the chroot, never a node), where it
    // serves (where the interposer holds), and what `m` does (nothing).
    for m in devices {
        banner.push_str(&podvm_enter::device::banner_line(m));
    }
    // ⭐ TODO/enter.md T-1317. The family account joins the banner beside
    // the mode: what runs the payload and what it does not isolate.
    if let Some(u) = userland {
        banner.push_str(&u.banner);
        banner.push('\n');
        if let Some(d) = dropped_preload {
            banner.push_str(&format!(
                "podvm: userland: caller LD_PRELOAD {d:?} dropped: it names guest \
                 paths, which resolve on the host without a chroot\n"
            ));
        }
        // ⭐ T-1407 and T-1409: the anchoring (or the opt-out) and the
        // exe substitution, named once beside the rung account above.
        banner.push_str(userland_note);
    }
    (banner, entered, opened)
}

/// TODO/cli.md T-2053 (OQ-07): the facts of the entry of `o`, for each
/// statement of what it opens (`podvm_probe::isolation`). `pid_init`: the
/// entry takes pod-enter's PID namespace (`run -d`, `create`, and since
/// TODO/enter.md T-2054 each foreground entry but a forced launch rung).
pub(super) fn facts(o: &Opts, pid_init: bool, rootfs: &str) -> podvm_probe::isolation::Facts {
    podvm_probe::isolation::Facts {
        userns_active: crate::userns::active(),
        // TODO/probe.md T-2286: with its range, pod-enter makes a user namespace.
        host_root: crate::userns::host_root() && crate::userns::range::root_mapped().is_none(),
        pid_init,
        hostname: o.hostname.is_some(),
        // pod-enter mounts a procfs on a directory of the image, not on a
        // link and not where the image has none. The directory is the
        // attempt, not the outcome (T-2287): podvm cannot see the mount.
        proc: if std::fs::symlink_metadata(std::path::Path::new(rootfs).join("proc"))
            .is_ok_and(|m| m.is_dir())
        {
            podvm_probe::isolation::Proc::Unchecked
        } else {
            podvm_probe::isolation::Proc::NoDir
        },
    }
}

/// The hardening of the record of `o`, with the parts that its entry
/// opened (TODO/cli.md T-2053): `inspect` reads them.
pub(super) fn with_opened(
    o: &Opts,
    opened: podvm_probe::isolation::Opened,
    command: podvm_supervise::table::RunCommand,
    image_user: &str,
) -> podvm_supervise::table::Hardening {
    // TODO/cli.md T-2261 (QA-B45-13): docker's `Config.User` (the `-u` as
    // given, else the image's `User`) and `Config.Tty`.
    let user = o.user.clone();
    let user = user.or_else(|| (!image_user.is_empty()).then(|| image_user.to_string()));
    let command = podvm_supervise::table::RunCommand {
        user,
        tty: o.tty,
        ..command
    };
    podvm_supervise::table::Hardening {
        opened: opened.words(),
        ownership: opened.ownership().map(|o| o.words()), // TODO/probe.md T-2220
        command: Some(command),                           // TODO/cli.md T-2260 (QA-B44-10)
        // T-2075: `exec` writes the `/etc/hosts` of the run.
        hosts: Some(podvm_supervise::table::Hosts {
            name: o.name.clone(),
            added: o.ask.add_hosts.clone(),
        }),
        mounts: Some(o.hardening.mounts.clone().unwrap_or_default()), // T-2108: empty too
        ..super::report::with_detached_path(o.hardening.clone(), o.detach)
    }
}

/// The argv of a run and docker's `Config.Entrypoint` and `Config.Cmd` of
/// it (TODO/cli.md T-2260, QA-B44-10). `image` and `entry` are what
/// [`super::entrypoints`] gives: `--entrypoint` drops the image's `Cmd`, and
/// the words of the caller replace it. An empty list is docker's null.
pub(super) fn argv_of(
    image: Option<&[String]>,
    cmd: Option<&[String]>,
    caller: &[String],
    entry: Option<&str>,
) -> (Vec<String>, podvm_supervise::table::RunCommand) {
    let argv = podvm_enter::argv_for(image, cmd, caller, entry);
    let some = |v: Vec<String>| (!v.is_empty()).then_some(v);
    let entrypoint = match entry {
        Some(e) => some(vec![e.to_string()]),
        None => image.map(<[String]>::to_vec).and_then(some),
    };
    let cmd = match (caller.is_empty(), entry) {
        (false, _) => some(caller.to_vec()),
        (true, Some(_)) => None,
        (true, None) => cmd.map(<[String]>::to_vec).and_then(some),
    };
    let command = podvm_supervise::table::RunCommand {
        entrypoint,
        cmd,
        ..Default::default()
    };
    (argv, command)
}

/// Make sure the store holds the image, honouring `--pull`.
///
/// ⛔ A trust arm still verifies: presence means blobs on disk, not a row
/// in the store (TODO/image.md T-1419). A record whose blobs are gone
/// refuses by image name with the remedy, never a raw blob path, and
/// `--pull always` stays the recovery path.
fn trust_record(
    verb: &str,
    store: &podvm_image::Store,
    image: &str,
    r: podvm_image::Record,
) -> std::result::Result<podvm_image::Record, i32> {
    // A presence check, not a hash (T-1604): the extraction hashes each
    // layer before it reads one, and `podvm verify` hashes them all.
    match store.absent_record_blobs(&r) {
        Ok(mismatches) if mismatches.is_empty() => Ok(r),
        Ok(mismatches) => {
            let digest_list = mismatches
                .iter()
                .map(|m| format!("{} (got {})", m.want, m.got))
                .collect::<Vec<_>>()
                .join(", ");
            eprintln!(
                "podvm {verb}: {image} is in the store but {} of its blob(s) \
                 are missing: {digest_list}. The store is at {}. \
                 Re-fetch it with --pull always (TODO/image.md T-1419)",
                mismatches.len(),
                store.root().display()
            );
            Err(podvm_image::error::EXIT_RUNTIME_ERROR)
        }
        Err(e) => {
            eprintln!("podvm {verb}: {image}: the store's blobs could not be verified: {e}");
            Err(e.exit_code())
        }
    }
}

/// The banner line of a store whose container table or `containers/` other
/// users can read, or nothing. ⛔ TODO/supervise.md T-1715: the record keeps
/// each `-e` value. TODO/cli.md T-2108 (OR-B42-08): the real modes decide,
/// not the mode of the root alone (`store_reach`).
pub(super) fn store_note(store: &podvm_image::Store) -> String {
    match crate::store_reach::Reach::of(store).and_then(|r| r.warning()) {
        None => String::new(),
        Some(words) => format!(
            "podvm: the store root {} is {words}; chmod 700 the root \
             (TODO/supervise.md T-1715)\n",
            store.root().display()
        ),
    }
}

/// ⛔ TODO/supervise.md T-1708: kill each process of the payload's tree that
/// stayed after the payload, and name a count that is not 0.
/// In podvm's own PID namespace the tree is each process of the namespace
/// but pid 1 (`userns::end_tree`, OR-B40-05).
pub(super) fn end_tree(reaper: bool, err: &mut dyn std::io::Write) {
    let bound = std::time::Duration::from_millis(podvm_supervise::tree::TREE_KILL_MS);
    let end = crate::userns::end_tree(bound).unwrap_or_else(podvm_supervise::tree::end_own_tree);
    match end {
        podvm_supervise::Residual::Count(0) => {}
        podvm_supervise::Residual::Count(n) => {
            let _ = writeln!(
                err,
                "podvm run: {n} process(es) of the payload's tree stayed after SIGKILL \
                 (TODO/supervise.md T-1708)"
            );
        }
        podvm_supervise::Residual::Unknown => {
            let why = if reaper || crate::userns::active() {
                "/proc cannot list them"
            } else {
                "the kernel refused PR_SET_CHILD_SUBREAPER"
            };
            let _ = writeln!(
                err,
                "podvm run: podvm cannot count the processes of the payload's tree that \
                 stayed: {why} (TODO/supervise.md T-1708)"
            );
        }
    }
}

/// The read-only table of the run in `env`, or a refusal by name where the
/// entry has no read-only layer (TODO/cli.md T-1655); then the host name of
/// the run (TODO/enter.md T-1908, T-1926).
pub(super) fn ro_env(
    verb: &str,
    o: &mut Opts,
    rootfs: &std::path::Path,
    userland: Option<&crate::lifecycle::Userland>,
    findings: &podvm_probe::Findings,
    env: &mut Vec<String>,
) -> Result<(), i32> {
    crate::lifecycle::volume::read_only_env(
        verb,
        o.read_only,
        &o.ro_volumes,
        &o.volumes,
        userland,
        env,
    )?;
    hostname_env(verb, o, rootfs, userland, findings, env)?;
    super::cgroup::apply(verb) // TODO/cli.md T-1747
}

/// TODO/enter.md T-1908 (PodUtils/podvm#402): `--hostname NAME`. The
/// handler of the native-static rung and the interposer of the loader
/// family answer `uname` and `gethostname` with the name of
/// `PODVM_HOSTNAME`; `/etc/hostname` of the tree holds it, `HOSTNAME`
/// names it, and `/etc/hosts` resolves it to 127.0.0.1, as docker does. An
/// entry with neither refuses by name: it has no UTS namespace.
pub(super) fn hostname_env(
    verb: &str,
    o: &mut Opts,
    rootfs: &std::path::Path,
    userland: Option<&crate::lifecycle::Userland>,
    findings: &podvm_probe::Findings,
    env: &mut Vec<String>,
) -> Result<(), i32> {
    env.retain(|e| !e.starts_with("PODVM_HOSTNAME="));
    crate::userns::bind_devices(rootfs); // TODO/probe.md T-1909
    crate::userns::owners::apply(rootfs); // TODO/probe.md T-1911
                                          // OQ-01 of the outside pass (T-1970): pod-enter mounts a tmpfs on
                                          // `/tmp`, and its devices on `/dev` (TODO/enter.md T-2196), after
                                          // podvm's binds, so a volume at or under either goes to pod-enter's
                                          // own binds, which come after them.
                                          // The other volumes are bound after the completion (`binds::bind`).
    let (at_tmp, _) = super::binds::split_tmp(&o.volumes, o.init_image);
    super::binds::push_env(
        &o.volumes,
        (&o.ro_volumes, &o.overlay_volumes),
        userland.is_none(),
        o.volume_base.as_deref(),
        env,
    ); // T-1920
    if userland.is_none() && crate::userns::active() {
        super::binds::push_foreground(&at_tmp, &o.ro_volumes, o.volume_base.as_deref(), env);
    }
    super::binds::push_volume_base(userland, o.volume_base.as_deref(), env); // T-1972
    let Some(name) = o.hostname.clone() else {
        return Ok(());
    };
    let held = userland.is_some_and(|u| {
        u.dispatch_exe.is_some() || u.family == podvm_enter::userland::Family::Loader
    });
    // TODO/probe.md T-1909: the run owns a UTS namespace.
    if crate::userns::owns_uts()
        && let Err(e) = crate::userns::set_hostname(&name)
    {
        eprintln!("podvm {verb}: sethostname in the UTS namespace of the run: {e}");
        return Err(podvm_image::error::EXIT_RUNTIME_ERROR);
    }
    // TODO/enter.md T-1926 (PodUtils/podrunner#196): `run -d` and `create`
    // of the namespace rung enter through pod-enter, whose plan opens a UTS
    // namespace and sets the name before the exec (`Plan::hostname`, the
    // launcher of `podvm-supervise`); where pod-enter falls back to the
    // chroot sequence, it refuses a plan with a name by itself.
    let by_enter = (o.detach || verb == "create")
        && userland.is_none()
        && podvm_enter::entered_rung(podvm_probe::select::Selection::choose(findings).rung)
            == podvm_probe::select::Rung::Namespace;
    let held = held || crate::userns::owns_uts() || by_enter;
    if !held {
        eprintln!(
            "podvm {verb}: --hostname needs the handler of the native-static rung or the \
             interposer of the loader family, and this entry has neither and no UTS \
             namespace: the payload would see the name of the host (TODO/enter.md T-1908)"
        );
        return Err(podvm_image::error::EXIT_RUNTIME_ERROR);
    }
    if let Err(e) = write_hostname(rootfs, &name) {
        eprintln!("podvm {verb}: /etc/hostname of the tree: {e}");
        return Err(podvm_image::error::EXIT_RUNTIME_ERROR);
    }
    if !o
        .env
        .iter()
        .any(|e| e == "HOSTNAME" || e.starts_with("HOSTNAME="))
    {
        env.retain(|e| !e.starts_with("HOSTNAME="));
        env.push(format!("HOSTNAME={name}"));
    }
    env.push(format!("PODVM_HOSTNAME={name}"));
    o.ask.add_hosts.push(format!("{name}:127.0.0.1"));
    Ok(())
}

/// Write `/etc/hostname` of the tree. A link there is removed first, so
/// that the write cannot leave the tree.
fn write_hostname(rootfs: &std::path::Path, name: &str) -> std::io::Result<()> {
    let etc = rootfs.join("etc");
    if !std::fs::symlink_metadata(&etc).is_ok_and(|m| m.is_dir()) {
        return Err(std::io::Error::other("etc is no directory of the tree"));
    }
    let f = etc.join("hostname");
    match std::fs::remove_file(&f) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
        _ => {}
    }
    let mut out = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&f)?;
    std::io::Write::write_all(&mut out, format!("{name}\n").as_bytes())
}

// TODO/cli.md T-1655, TODO/image.md T-1952: the directory form of `--tmpfs`.
pub(super) use super::tmpfs::dirs::add as add_tmpfs;

/// Make sure the store holds the image, honouring `--pull`.
pub(super) fn acquire(
    verb: &str,
    store: &podvm_image::Store,
    image: &str,
    platform: &Platform,
    policy: &Policy,
    pull: &str,
) -> std::result::Result<podvm_image::Record, i32> {
    let found = store.find_for(image, Some(platform)).unwrap_or_default();
    let others = found.other_platforms.clone();
    let have = found.one();
    // TODO/cli.md T-2180 (QA-B42-13): a name that the store does not hold
    // and that is no reference is refused here by its own cause, before
    // `--pull never` calls it "not in the store" and before a pull.
    if have.is_none()
        && others.is_empty()
        && let Err(e) = podvm_image::reference::Reference::parse(image)
    {
        let e = podvm_image::Error::from(e);
        eprintln!("podvm {verb}: {e}");
        return Err(image_code(verb, &e));
    }
    match (pull, have) {
        ("never", Some(r)) => trust_record(verb, store, image, r),
        ("never", None) => {
            // ⛔ Two different sentences for two different situations. "held,
            // for another platform" sends the caller to --platform; "not held"
            // sends them to a pull. Collapsing them into "no such image" is the
            // message a caller cannot act on.
            if others.is_empty() {
                eprintln!(
                    "podvm {verb}: {image} is not in the store and --pull never was \
                     given, so podvm will not fetch it"
                );
            } else {
                eprintln!(
                    "podvm {verb}: the store holds {image} for {}, and {platform} was \
                     asked for. --pull never was given, so podvm will not fetch \
                     the one that was asked for",
                    others.join(", ")
                );
            }
            Err(podvm_image::error::EXIT_RUNTIME_ERROR)
        }
        ("missing", Some(r)) => trust_record(verb, store, image, r),
        _ => {
            // ⛔ The transcript goes to STDERR here, unlike `podvm pull` where
            // it is the output. The payload owns stdout.
            // ⛔ Not `stderr().lock()`: the threads of the pull print their
            // notices to stderr (the HTTPS fallback of an insecure
            // registry), and a lock held here across the pull blocked each
            // of them for ever (TODO/machine.md T-1998, experiment 492).
            let mut err = std::io::stderr();
            match podvm_image::pull::pull(store, image, platform, policy, &mut err) {
                Ok(done) => Ok(done.record),
                Err(e) => {
                    let _ = writeln!(err, "podvm {verb}: {e}");
                    Err(image_code(verb, &e))
                }
            }
        }
    }
}

/// The exit code of a failure of the image of `verb` (TODO/cli.md T-2180,
/// QA-B42-13). docker's `run` gives 125 for each failure before its payload
/// starts (`toStatusError` of docker's `run`): an invalid reference, a
/// repository that no registry gives, a refused `http://`. docker's
/// `create` and `pull` give such an error 1, as the error's own code does.
pub(crate) fn image_code(verb: &str, e: &podvm_image::Error) -> i32 {
    podvm_probe::exit::before_start(verb, e.exit_code())
}

// TODO/cli.md T-2180: the extraction and the config of a record, apart
// for the size of this file (TODO/gate.md T-1674).
mod extract;
pub(crate) use extract::*;
