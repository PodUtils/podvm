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
    // TODO/cli.md T-2303: `runsc exec` sets no limit and no no_new_privs of
    // the command, so with the init of the image the two are refused.
    if o.init_image && (!o.hardening.ulimits.is_empty() || o.hardening.no_new_privs) {
        return Some(
            "takes no --ulimit or --security-opt with --podvm-init=image: `runsc exec` does \
             not set them for the command",
        );
    }
    if !o.hardening.labels.is_empty() {
        return Some("takes no --label or --label-file: the run makes no record to hold them");
    }
    if o.volume_base.is_some() {
        return Some(
            "takes no --podvm-volume-base: a bind mount of the bundle does not open its \
             source under a directory with no link",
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
        || !o.disks.is_empty()
        || o.init
    {
        return Some(
            "takes no --podvm-mem, --podvm-cpus, --podvm-qemu-arg, --podvm-net, \
             --podvm-channel, --podvm-sealed, --podvm-engine, --podvm-balloon, --disk, \
             --network broker, --podvm-confine, --timeout, --tmpfs or --init yet",
        );
    }
    None
}

/// TODO/enter.md T-2280, T-2294, T-2295: the `--user` of the command of a
/// run on `tier` ([`crate::lifecycle::command_spec`]). On the runsc tier a
/// run with no init keeps uid 0 for the `USER` of the image: its tree
/// keeps the owners of the extraction (each file belongs to root of the
/// sandbox), so another uid could not write the files that the image gives
/// it. The machine, pvm and incus tiers take the `USER` with the init of
/// the image only; their own init runs the command as root (T-2260) and
/// refuses `-u` (T-1808, T-1854). Each other tier: `None` (root). The
/// `HOME` of the run is the home of that user (`run/home.rs`).
pub(super) fn user_of(tier: &str, o: &Opts, image_user: &str) -> Option<String> {
    matches!(tier, "runsc" | "machine" | "pvm" | "incus")
        .then(|| crate::lifecycle::command_spec(o.user.as_deref(), image_user, o.init_image))
        .flatten()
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
    let image_tree = p.rootfs.to_string_lossy();
    let ids = match crate::lifecycle::command_ids(verb, p.user.as_deref(), &image_tree) {
        Ok(ids) => ids,
        Err(code) => return code,
    };
    let tree = match super::tree::Tree::fill(verb, store, &p.digest) {
        Ok(t) => t,
        Err(c) => return c,
    };
    let rootfs = std::path::PathBuf::from(tree.rootfs());
    // TODO/cli.md T-2303: `--hostname` and `--add-host` in the files of the tree.
    let mut env = p.env;
    if let Some(n) = &o.hostname {
        crate::runsc::applied::hostname_env(&mut env, n, &o.env);
    }
    if let Err(e) =
        crate::runsc::applied::write_tree(&rootfs, o.hostname.as_deref(), &o.ask.add_hosts)
    {
        eprintln!("podvm {verb}: --podvm-tier=runsc: {e} (TODO/cli.md T-2303)");
        return podvm_image::error::EXIT_RUNTIME_ERROR;
    }
    crate::runsc::run(
        &crate::runsc::Job {
            verb,
            store_root: store.root(),
            rootfs: &rootfs,
            argv: p.argv,
            env,
            workdir: p.workdir,
            stdin: p.stdin,
            volumes: &o.volumes,
            ro: &o.ro_volumes,
            read_only: o.read_only,
            user: (ids.uid, ids.gid),
            groups: ids.groups,
            init: o
                .init_image
                .then(|| podvm_extract::paths(store, &p.digest).1), // T-2007
            caps,
            applied: crate::runsc::applied::Applied {
                hostname: o.hostname.clone(),
                ulimits: o.hardening.limits(),
                no_new_privs: o.hardening.no_new_privs,
            },
        },
        &runsc,
    )
}

#[cfg(test)]
#[path = "command_user_tests.rs"]
mod user_tests;
