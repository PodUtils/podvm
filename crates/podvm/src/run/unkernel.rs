//! `run --podvm-tier=unkernel`: the image in the store, a copy of it for
//! the container (TODO/image.md T-1709), and `unkernel-oci`
//! ([`crate::unkernel`]). The run makes no container record: the copy goes
//! at the end, as under `--rm`.

use super::*;

/// What the tier does not serve of `o`, or `None` (TODO/cli.md T-2292: the
/// table of the flags is checked against it).
pub(super) fn unserved(verb: &str, o: &Opts) -> Option<String> {
    if verb != "run" || o.detach {
        return Some("serves a foreground run only: the bundle goes at its end".into());
    }
    if o.tty {
        return Some("takes no -t: unkernel-oci gives the payload no terminal".into());
    }
    if !o.qemu_args.is_empty()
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
        || o.init_image
    {
        return Some(
            "takes no --podvm-qemu-arg, --podvm-net, --podvm-channel, --podvm-sealed, \
             --podvm-engine, --podvm-balloon, --disk, --network broker, --podvm-confine, \
             --timeout, --tmpfs, --init or --podvm-init yet"
                .into(),
        );
    }
    if o.hardening.caps_asked() {
        return Some(
            "takes no --cap-add, --cap-drop or --privileged: unkernel-oci does not change \
             the capability sets (PodUtils/podvm#751)"
                .into(),
        );
    }
    // TODO/cli.md T-2303: unkernel-oci reads the name of the bundle and no
    // limit, no no_new_privs and no label; it has no record to hold one.
    if !o.hardening.ulimits.is_empty() || o.hardening.no_new_privs {
        return Some(
            "takes no --ulimit or --security-opt: unkernel-oci does not set the limits or \
             no_new_privs of the payload"
                .into(),
        );
    }
    if !o.hardening.labels.is_empty() {
        return Some(
            "takes no --label or --label-file: the run makes no record to hold them".into(),
        );
    }
    if o.volume_base.is_some() {
        return Some(
            "takes no --podvm-volume-base: the 9p mount of a volume does not open its source \
             under a directory with no link"
                .into(),
        );
    }
    crate::runsc::numeric_user(o.user.as_deref())
        .err()
        .map(|e| e.replace("runsc tier", "unkernel tier"))
}

/// The unkernel tier: a foreground `run` of a linux/arm64 image; each flag
/// that the tier does not serve refuses by name.
pub(super) fn unkernel_tier(
    verb: &str,
    store: &podvm_image::Store,
    o: &Opts,
    platform: &Platform,
    policy: &Policy,
) -> i32 {
    let refuse = |what: &str| {
        eprintln!("podvm {verb}: --podvm-tier=unkernel {what}");
        EXIT_FLAG_ERROR
    };
    if let Some(what) = unserved(verb, o) {
        return refuse(&what);
    }
    let user = crate::runsc::numeric_user(o.user.as_deref()).unwrap_or_default();
    let mem = match crate::unkernel::mem_mib(o.mem) {
        Ok(m) => m,
        Err(e) => return refuse(&e),
    };
    // unkernel runs aarch64: with no --platform the image is linux/arm64,
    // and each other platform is refused by name, never run on another
    // machine than the one asked for.
    let arm64 = Platform {
        os: platform.os.clone(),
        arch: "arm64".into(),
        variant: None,
    };
    let platform = match o.platform.as_deref() {
        None => &arm64,
        Some(_) if platform.arch == "arm64" => platform,
        Some(p) => {
            return refuse(&format!(
                "runs linux/arm64 only, not {p}: podvm runs other machines with qemu-user \
                 (the ladder, or --podvm-tier=emulate)"
            ))
        }
    };
    // The check of the host comes before the pull.
    if let Err(e) = crate::unkernel::binary() {
        eprintln!("podvm {verb}: --podvm-tier=unkernel: {e}");
        return podvm_image::error::EXIT_RUNTIME_ERROR;
    }
    let p = match super::machine::prepare_image(verb, store, o, platform, policy, "unkernel") {
        Ok(p) => p,
        Err(c) => return c,
    };
    if p.record.architecture != "arm64" {
        eprintln!(
            "podvm {verb}: --podvm-tier=unkernel: the image is {}/{}, and unkernel runs \
             linux/arm64 only",
            p.record.os, p.record.architecture
        );
        return podvm_image::error::EXIT_RUNTIME_ERROR;
    }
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
        eprintln!("podvm {verb}: --podvm-tier=unkernel: {e}");
        return podvm_image::error::EXIT_RUNTIME_ERROR;
    }
    crate::unkernel::run(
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
            user,
            groups: Vec::new(),
            init: None,
            caps: podvm_enter::caps::CapSet::DOCKER, // unkernel-oci does not read it
            applied: crate::runsc::applied::Applied {
                hostname: o.hostname.clone(), // `spec.hostname`, set in the VM
                ..Default::default()
            },
        },
        &o.tmpfs,
        mem,
        o.cpus,
    )
}
