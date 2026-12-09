//! TODO/machine.md T-2126. The emulators that `PODVM_EMULATOR` names, the
//! line of each, and the entry of arm64emu-user and of the emulate tier.

use super::emulator::{self, Emulator};
use super::{Opts, Support};

/// The entry of a run that an emulator of podvm serves as a host program:
/// arm64emu-user ([`own_root_entry`]) or the emulate tier (T-1651).
pub(in crate::run) fn emulated_entry(
    verb: &str,
    s: &Support,
    (o, maps): (&Opts, &podvm_enter::userland::Maps),
    run: (&[String], &str, &[String]),
    (record, store): (&podvm_image::Record, &podvm_image::Store),
) -> Result<crate::lifecycle::Userland, i32> {
    let (arch, store_root) = (record.architecture.as_str(), store.root());
    if let Some(emu) = &s.own_root {
        return own_root_entry(verb, emu, o, maps, run);
    }
    let (argv, working_dir, env) = run;
    crate::lifecycle::emulate::decide(verb, maps, argv, working_dir, env, (arch, store_root))
}

/// The support of arm64emu-user at `emu`, with the line that names it.
pub(super) fn own_root(head: &str, emu: std::path::PathBuf, why: &str) -> Support {
    eprintln!(
        "{head}: running it through arm64emu-user ({}), which runs the image's root itself \
         with no namespace and no chroot, because {why} (TODO/machine.md T-2126)",
        emu.display()
    );
    Support {
        native: true,
        own_root: Some(emu),
        ..Support::default()
    }
}

/// The entry of arm64emu-user for the run (TODO/machine.md T-2126): its
/// volumes go to `-b`, and a flag that it does not serve refuses by name.
fn own_root_entry(
    verb: &str,
    emu: &std::path::Path,
    o: &Opts,
    maps: &podvm_enter::userland::Maps,
    (argv, working_dir, env): (&[String], &str, &[String]),
) -> Result<crate::lifecycle::Userland, i32> {
    let flags = [
        (o.read_only, "--read-only"),
        (!o.overlay_volumes.is_empty(), "a volume with :overlay"),
        (!o.mapped_volumes.is_empty(), "a volume with :mapped"),
        (o.volume_base.is_some(), "--podvm-volume-base"),
        (
            !o.devices.is_empty() || !o.device_guests.is_empty(),
            "--device",
        ),
    ];
    let not: Vec<&str> = flags
        .iter()
        .filter(|(on, _)| *on)
        .map(|(_, f)| *f)
        .collect();
    if !not.is_empty() {
        return refuse_line(
            verb,
            format!(
                "arm64emu-user runs this image, and it does not serve {}: run with no such flag",
                not.join(", ")
            ),
        );
    }
    let binds: Vec<_> = (o.volumes.iter())
        .map(|v| {
            (
                v.host.as_str(),
                v.guest.as_str(),
                o.ro_volumes.contains(&v.guest),
            )
        })
        .collect();
    crate::lifecycle::arm64emu::decide(verb, maps, (argv, working_dir, env), emu, &binds)
}

/// The value of [`emulator::VAR`], or one line on stderr and exit 125.
pub(super) fn want_of(verb: &str) -> Result<Option<Emulator>, i32> {
    let want = match std::env::var_os(emulator::VAR).map(|v| v.into_string()) {
        None => emulator::want(None),
        Some(Ok(v)) => emulator::want(Some(&v)),
        Some(Err(_)) => Err(format!("{} is not UTF-8", emulator::VAR)),
    };
    want.or_else(|why| refuse_line(verb, why))
}

/// `PODVM_EMULATOR=arm64emu-user`: the support of the `arm64chroot` that
/// `found` gives, or a refusal that names the cause.
pub(super) fn named_own_root(
    verb: &str,
    head: &str,
    arch: &str,
    found: Option<Result<std::path::PathBuf, String>>,
) -> Result<Support, i32> {
    let have = emulator::Have {
        arm64emu: matches!(found, Some(Ok(_))),
        ..emulator::Have::default()
    };
    let pair = (std::env::consts::ARCH, arch);
    let want = Some(Emulator::Arm64emu);
    match (
        emulator::choose(pair, emulator::Host::default(), have, want),
        found,
    ) {
        (Ok(_), Some(Ok(p))) => Ok(own_root(head, p, "PODVM_EMULATOR=arm64emu-user names it")),
        // The detail of `find` where it passed over a file.
        (Err(why), Some(Err(more))) if more.starts_with('/') => {
            refuse_line(verb, format!("{head}: {why} ({more})"))
        }
        (Err(why), _) | (Ok(_), Some(Err(why))) => refuse_line(verb, format!("{head}: {why}")),
        (Ok(_), None) => refuse_line(verb, format!("{head}: arm64emu-user does not serve {arch}")),
    }
}

/// One line on stderr and exit 125.
pub(super) fn refuse_line<T>(verb: &str, why: String) -> Result<T, i32> {
    let why = why
        .strip_prefix(&format!("podvm {verb}: "))
        .unwrap_or(&why)
        .to_string();
    eprintln!("podvm {verb}: {why} (TODO/machine.md T-2126)");
    Err(podvm_enter::EXIT_RUNTIME_ERROR)
}

/// r64m in the place of qemu-user: the link `r64m-binfmt` to the static
/// r64m on `path`, else to the pinned one of `podos-emulators` in the store
/// (TODO/machine.md T-2126, PodUtils/podvm#767). A named r64m is fetched
/// where it is not there; the default is fetched only where no qemu-user of
/// `arch` is on `path`, so a program on `path` that serves the run sends no
/// request. Err is `-` where r64m does not serve `arch`, or where the
/// default is not there, else the cause: the file that `find` passed
/// over, the fetch, or the step of the link that failed.
pub(super) fn r64m_for(
    arch: &str,
    path: &str,
    store_root: &std::path::Path,
    (verb, named): (&str, bool),
) -> Result<std::path::PathBuf, String> {
    if !Emulator::R64m.serves(std::env::consts::ARCH, arch) {
        return Err("-".into());
    }
    let fetch = named || crate::lifecycle::emulate::find_qemu(arch, path).is_err();
    let r =
        emulator::program_for(Emulator::R64m, path, store_root, (verb, fetch)).map_err(|why| {
            if named || why.starts_with('/') {
                why
            } else {
                "-".into()
            }
        })?;
    emulator::r64m_link(store_root, &r).map_err(|why| format!("the link r64m-binfmt: {why}"))
}

/// The word of the emulator of a registration in the line of the run.
pub(super) fn emulator_word(r64m: bool) -> &'static str {
    if r64m {
        Emulator::R64m.word()
    } else {
        "qemu-user"
    }
}

/// Why r64m serves the run, for the line of the run (TODO/machine.md
/// T-2126); empty for qemu-user.
pub(super) fn r64m_why(r64m: bool, named: bool) -> String {
    match (r64m, named) {
        (false, _) => String::new(),
        (true, true) => format!(", because {}=r64m names it", emulator::VAR),
        (true, false) => format!(
            ", because r64m is the default for an amd64 image on an arm64 host where podvm has \
             it, on PATH or pinned by podos (it built an x86_64 workload 2.42 times as fast as \
             qemu-x86_64, experiment 511; {}=qemu selects qemu-user)",
            emulator::VAR
        ),
    }
}
