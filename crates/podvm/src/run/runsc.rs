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
    let user = match crate::runsc::numeric_user(o.user.as_deref()) {
        Ok(u) => u,
        Err(e) => return refuse(&e),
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
            init: o
                .init_image
                .then(|| podvm_extract::paths(store, &p.digest).1), // T-2007
        },
        &runsc,
    )
}
