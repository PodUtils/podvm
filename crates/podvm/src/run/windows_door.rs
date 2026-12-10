//! TODO/machine.md T-1870: the door of the Windows driver honours a few
//! flags of `run` and refuses each other one by name. Before this, `run -d
//! -v DIR:C:/x windows:2025` and `run -e A=1 windows:dos ver` took the flag
//! and dropped it: a setting that the caller believed was honoured.
//!
//! The door honours: the image and the command, `--rm` (each foreground
//! run is disposable), `--podvm-mem`, `--platform` (a refusal of another
//! architecture) and `--podvm-tier` (the disk door). With `-d`: `--name`,
//! `--timeout` (the lifetime), `-p`, `--podvm-net none` and `-v` (a copy,
//! TODO/machine.md T-1872). With no `-d`:
//! `--podvm-qemu-arg`.

use super::Opts;

/// The flags of `o` that the door of the Windows driver does not honour,
/// in the order of the help. An entry with a note says when it holds.
pub(crate) fn unhonoured(o: &Opts) -> Vec<&'static str> {
    let mut u = super::machine::unhonoured_flags(o);
    let d = o.detach;
    for (given, flag) in [
        (!o.env.is_empty(), "-e"),
        (o.workdir.is_some(), "-w"),
        (o.entrypoint.is_some(), "--entrypoint"),
        (o.tty, "-t"),
        (o.interactive, "-i"),
        (
            !o.overlay_volumes.is_empty() || !o.mapped_volumes.is_empty(),
            "-v with :overlay or :mapped",
        ),
        (!o.devices.is_empty(), "--device"),
        (o.pull != "missing", "--pull"),
        (
            !o.insecure.is_empty() || o.tls_verify.is_some(),
            "--insecure-registry or --tls-verify",
        ),
        (
            !o.limits.is_empty(),
            "--memory, --cpus, --pids-limit or --storage-opt",
        ),
        (o.cpus.is_some(), "--podvm-cpus"),
        (o.channel.is_some(), "--podvm-channel"),
        (o.sealed, "--podvm-sealed"),
        (o.engine, "--podvm-engine"),
        (o.balloon.is_some(), "--podvm-balloon"), // TODO/machine.md T-2123
        (!o.disks.is_empty(), "--disk"),          // TODO/machine.md T-2110
        (o.init_image, "--podvm-init=image"),
        (o.vm, "--podvm-vm"),
        (o.profile.is_some(), "--profile"),
        (o.broker, "--network broker"),
        (o.unsafe_host_paths, "--unsafe-host-paths"),
        (o.hardening.report.is_some(), "--report"),
        (d && o.rm, "--rm with -d"),
        (d && !o.qemu_args.is_empty(), "--podvm-qemu-arg with -d"),
        (!d && o.name.is_some(), "--name with no -d"),
        (!d && o.timeout.is_some(), "--timeout with no -d"),
        (!d && o.net_none, "--podvm-net with no -d"),
        (!d && !o.volumes.is_empty(), "-v with no -d"),
    ] {
        if given {
            u.push(flag);
        }
    }
    u
}

/// Refuse the run where the door does not honour a flag of `o`: one line
/// that names each flag, and exit 125.
pub(crate) fn refuse(verb: &str, o: &Opts) -> Result<(), i32> {
    let u = unhonoured(o);
    if u.is_empty() {
        return Ok(());
    }
    eprintln!(
        "podvm {verb}: the Windows guest does not honour {}; podvm refuses each by name \
         and does not drop it (TODO/machine.md T-1870)",
        u.join(", ")
    );
    Err(podvm_image::error::EXIT_FLAG_ERROR)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(xs: &[&str]) -> Vec<String> {
        xs.iter().map(|s| s.to_string()).collect()
    }

    /// Each flag of `run`: whether the door refuses it on a foreground run
    /// and on a run with `-d`.
    const TABLE: &[(&[&str], bool, bool)] = &[
        (&["--rm"], false, true),
        (&["--name", "w1"], true, false),
        (&["--timeout", "60"], true, false),
        (&["-p", "3389:3389"], false, false),
        (&["--podvm-net", "none"], true, false),
        (&["--podvm-mem", "4G"], false, false),
        (&["--podvm-qemu-arg", "-S"], false, true),
        (&["--platform", "windows/amd64"], false, false),
        (&["-e", "A=1"], true, true),
        (&["-w", "/tmp"], true, true),
        (&["--entrypoint", "cmd"], true, true),
        (&["-t"], true, true),
        (&["-i"], true, true),
        (&["-v", "/tmp:/data"], true, false),
        (&["-v", "/tmp:/data:ro"], true, false),
        (&["--pull", "always"], true, true),
        (&["--tls-verify=false"], true, true),
        (&["--podvm-cpus", "2"], true, true),
        (&["--podvm-balloon", "off"], true, true),
        (&["--user", "1000"], true, true),
        (&["--hostname", "w"], true, true),
        (&["--read-only"], true, true),
        (&["--tmpfs", "/mnt/x"], true, true),
        (&["--label", "a=b"], true, true),
        (&["--cap-drop", "ALL"], true, true),
    ];

    #[test]
    fn windows_door_honours_or_refuses_each_flag_by_name() {
        for (flags, fore, detached) in TABLE {
            for (d, want) in [(false, fore), (true, detached)] {
                let mut a = flags.to_vec();
                if d {
                    a.push("-d");
                }
                a.push("windows:dos");
                // The parse refuses some pairs itself (`-t` with `-d`).
                let Ok(o) = super::super::parse::parse("run", &v(&a)) else {
                    assert!(*want, "{a:?}: the parse refuses a flag the door honours");
                    continue;
                };
                let u = unhonoured(&o);
                let name = flags[0].split('=').next().unwrap_or_default();
                // A whole word of an entry: `-t` is no part of `--timeout`.
                let named = |f: &&str| f.split([' ', ',']).any(|w| w == name);
                assert_eq!(u.iter().any(named), *want, "{a:?}: {u:?}");
            }
        }
    }

    /// ⛔ Each field of `Opts`, named with no `..`: a new field fails the
    /// build of this test until the door says what it does with it.
    #[allow(dead_code)]
    fn every_field_of_opts_has_a_rule_at_the_windows_door(o: Opts) {
        let Opts {
            rm: _,                // foreground: honoured; -d: refused
            detach: _,            // a machine
            name: _,              // -d only
            env: _,               // refused
            workdir: _,           // refused
            entrypoint: _,        // refused
            platform: _,          // the architecture check of the driver
            pull: _,              // refused where given
            insecure: _,          // refused
            tls_verify: _,        // refused
            tty: _,               // refused
            image: _,             // the name of the catalog or a disk
            command: _,           // the command
            user: _,              // refused (unhonoured_flags)
            hostname: _,          // refused (unhonoured_flags)
            tier: _,              // the disk door
            qemu_args: _,         // foreground only
            mem: _,               // honoured
            cpus: _,              // refused
            limits: _,            // refused
            net_none: _,          // -d only
            interactive: _,       // refused
            channel: _,           // refused
            sealed: _,            // refused
            engine: _,            // refused
            balloon: _,           // refused (T-2123)
            disks: _,             // refused (T-2110)
            init_image: _,        // refused
            vm: _,                // refused
            init: _,              // refused (unhonoured_flags)
            volume_base: _,       // refused (unhonoured_flags)
            volume_given: _,      // with -v
            volume_base_given: _, // with --podvm-volume-base
            profile: _,           // refused
            sets: _,              // with --profile
            wrap: _,              // with --profile
            drops: _,             // with --profile
            needs: _,             // with --profile
            broker: _,            // refused
            net_host: _,          // refused (unhonoured_flags)
            confine: _,           // refused (unhonoured_flags)
            ports: _,             // with --network broker
            allow: _,             // with --network broker
            publish: _,           // -d only; detach_if refuses it elsewhere
            devices: _,           // refused
            device_guests: _,     // with --device
            unsafe_host_paths: _, // refused
            volumes: _,           // -d only: a copy (TODO/machine.md T-1872)
            timeout: _,           // -d only: the lifetime
            read_only: _,         // refused (unhonoured_flags)
            ro_volumes: _,        // with -v: a copy is never written back
            overlay_volumes: _,   // refused
            mapped_volumes: _,    // refused
            tmpfs: _,             // refused (unhonoured_flags)
            tmp_size: _,          // with --tmpfs
            tmpfs_sizes: _,       // with --tmpfs
            tmpfs_modes: _,       // with --tmpfs
            hardening: _,         // refused (unhonoured_flags, --report)
            ask: _,               // --add-host refused (unhonoured_flags)
        } = o;
    }
}
