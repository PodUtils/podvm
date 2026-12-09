//! TODO/enter.md T-1729. `run --podvm-tier=runsc`: the image in the
//! store, a copy of it for the container (T-1709), and gVisor's runsc
//! ([`crate::runsc`]). The run makes no container record: the copy goes at
//! the end, as under `--rm`.

use super::*;

/// What the tier does not serve of `o`, or `None`: the refusal of the
/// tier, and the reason for which a run that selects its tier by itself
/// (`--podvm-init=image`, TODO/enter.md T-2007) goes past it.
pub(crate) fn unserved(verb: &str, o: &Opts) -> Option<&'static str> {
    if verb != "run" || o.detach {
        return Some("serves a foreground run only: the bundle goes at its end");
    }
    if o.tty {
        return Some("takes no -t: the bundle has no terminal");
    }
    if o.init_image && o.hardening.caps_asked() {
        // PodUtils/podvm#751 ask 3: the init keeps the set that systemd needs.
        return Some(
            "takes no --cap-add, --cap-drop or --privileged with --podvm-init=image: the \
             init of the image keeps its own capability set",
        );
    }
    if o.mem.is_some()
        || o.cpus.is_some()
        || !o.qemu_args.is_empty()
        || o.broker
        || o.confine.is_some()
        || o.timeout.is_some()
        || !o.tmpfs.is_empty()
        || o.net_none
        || o.channel.is_some()
        || o.sealed
        || o.engine
        || o.balloon.is_some()
        || o.init
    {
        return Some(
            "takes no --podvm-mem, --podvm-cpus, --podvm-qemu-arg, --podvm-net, \
             --podvm-channel, --podvm-sealed, --podvm-engine, --podvm-balloon, --network broker, \
             --podvm-confine, --timeout, --tmpfs or --init yet",
        );
    }
    None
}

/// TODO/enter.md T-2280: the `--user` of the command on the runsc tier.
/// `-u` wins, as in docker. Else, with `--podvm-init=image`, the `USER` of
/// the image: the init is PID 1 and root of the sandbox, and the command
/// runs as the image says (`--pid1` gave the files the owners of the
/// image). A run with no init keeps uid 0 for the `USER` of the image: its
/// tree keeps the owners of the extraction (each file belongs to root of
/// the sandbox), so another uid could not write the files that the image
/// gives it. `None` is uid 0.
pub(crate) fn user_spec(given: Option<&str>, image_user: &str, init: bool) -> Option<String> {
    given
        .map(str::to_string)
        .or_else(|| (init && !image_user.is_empty()).then(|| image_user.to_string()))
}

/// The `--user` of the command of a run on `tier`: [`user_spec`] on the
/// runsc tier (its `HOME` is the home of that user), `None` (root) on the
/// guest tiers.
pub(super) fn user_of(tier: &str, o: &Opts, image_user: &str) -> Option<String> {
    (tier == "runsc")
        .then(|| user_spec(o.user.as_deref(), image_user, o.init_image))
        .flatten()
}

/// The ids of `spec` in the tree `rootfs` (a name or a number, with an
/// optional group, as runc's `GetExecUser`); uid 0 where there is none. A
/// name that the image lacks refuses with docker's words and 125.
pub(crate) fn command_ids(verb: &str, spec: Option<&str>, rootfs: &str) -> Result<(u32, u32), i32> {
    match spec {
        None => Ok((0, 0)),
        Some(s) => crate::lifecycle::resolve_user(verb, rootfs, s),
    }
}

/// The runsc tier: `run` only; each flag that the tier does not serve
/// refuses by name.
pub(super) fn runsc_tier(
    verb: &str,
    store: &podvm_image::Store,
    o: &Opts,
    platform: &Platform,
    policy: &Policy,
) -> i32 {
    let refuse = |what: &str| {
        eprintln!("podvm {verb}: --podvm-tier=runsc {what} (TODO/enter.md T-1729)");
        EXIT_FLAG_ERROR
    };
    if let Some(what) = unserved(verb, o) {
        return refuse(what);
    }
    // PodUtils/podvm#751 ask 3: the set of the flags, else docker's.
    let caps = match o.hardening.caps() {
        Ok(c) => c.unwrap_or(podvm_enter::caps::CapSet::DOCKER),
        Err(e) => {
            eprintln!("podvm {verb}: {e}");
            return EXIT_FLAG_ERROR;
        }
    };
    // The checks of the host come before the pull: a host with no user
    // namespaces fetches nothing, and a host with no runsc takes the pinned
    // gVisor of the store (TODO/enter.md T-2009).
    let runsc = match crate::runsc::user_namespaces()
        .and_then(|()| crate::runsc::binary(verb, store.root()))
    {
        Ok(p) => p,
        Err(e) => {
            eprintln!("podvm {verb}: --podvm-tier=runsc: {e} (TODO/enter.md T-1729)");
            return podvm_image::error::EXIT_RUNTIME_ERROR;
        }
    };
    let p = match super::machine::prepare_image(verb, store, o, platform, policy, "runsc") {
        Ok(p) => p,
        Err(c) => return c,
    };
    // TODO/enter.md T-2007: the command of an init starts after the boot,
    // by `runsc exec`, whose error for a missing program has no code of
    // its own: a program that the image lacks refuses here with 127.
    if o.init_image {
        let maps = podvm_enter::userland::Maps::of_root(&p.rootfs.to_string_lossy());
        let program = p.argv.first().cloned().unwrap_or_default();
        let dirs = podvm_enter::path_from(&p.env);
        if podvm_enter::ladder::guest_exe(&maps, &program, &dirs).is_none() {
            eprintln!("podvm {verb}: runsc tier: exec: {program:?}: no such program in the image");
            return 127;
        }
    }
    // TODO/enter.md T-2280: the ids of the command, as runc resolves them
    // against the files of the image.
    let user = match command_ids(verb, p.user.as_deref(), &p.rootfs.to_string_lossy()) {
        Ok(ids) => ids,
        Err(code) => return code,
    };
    let groups = crate::initns::groups::image_groups(&p.rootfs.to_string_lossy(), user);
    let tree = match super::tree::Tree::fill(verb, store, &p.digest) {
        Ok(t) => t,
        Err(c) => return c,
    };
    let rootfs = std::path::PathBuf::from(tree.rootfs());
    crate::runsc::run(
        &crate::runsc::Job {
            verb,
            store_root: store.root(),
            rootfs: &rootfs,
            argv: p.argv,
            env: p.env,
            workdir: p.workdir,
            stdin: p.stdin,
            volumes: &o.volumes,
            ro: &o.ro_volumes,
            read_only: o.read_only,
            user,
            groups,
            init: o
                .init_image
                .then(|| podvm_extract::paths(store, &p.digest).1), // T-2007
            caps,
        },
        &runsc,
    )
}

#[cfg(test)]
#[path = "runsc_user_tests.rs"]
mod user_tests;
