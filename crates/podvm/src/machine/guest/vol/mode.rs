//! How each `-v` of a machine run reaches the guest (TODO/machine.md T-2290).

/// How one `-v` of a run reaches the guest (TODO/machine.md T-2290): the
/// one decision behind the line of [`notices`], the `machine.volumes` of
/// `--report` and the `PodvmMode` of `inspect`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    /// A copy into the guest: a write does not return to the host.
    Copy { ro: bool },
    /// A 9p mount of the host directory.
    Nine { mapped: bool, ro: bool },
}

impl Mode {
    /// The word of the mode: `9p`, `9p-mapped` or `copy`, with `,ro`
    /// after it for a read-only volume.
    pub fn word(self) -> &'static str {
        match self {
            Mode::Copy { ro: false } => "copy",
            Mode::Copy { ro: true } => "copy,ro",
            Mode::Nine {
                mapped: false,
                ro: false,
            } => "9p",
            Mode::Nine {
                mapped: false,
                ro: true,
            } => "9p,ro",
            Mode::Nine {
                mapped: true,
                ro: false,
            } => "9p-mapped",
            Mode::Nine {
                mapped: true,
                ro: true,
            } => "9p-mapped,ro",
        }
    }
}

/// The mode of each `-v` of a run, in order. `copy` is the cause of a copy
/// ([`copy_cause`]), or `None` for 9p mounts.
pub fn modes(
    volumes: &[(std::path::PathBuf, String, bool)],
    mapped: &[String],
    copy: Option<&str>,
) -> Vec<Mode> {
    volumes
        .iter()
        .map(|(_, guest, ro)| match copy {
            Some(_) => Mode::Copy { ro: *ro },
            None => Mode::Nine {
                mapped: mapped.contains(guest),
                ro: *ro,
            },
        })
        .collect()
}

/// The mode of each `-v` to `--report` and to the record of a detached
/// machine, for `inspect`.
pub fn note_modes(
    volumes: &[(std::path::PathBuf, String, bool)],
    mapped: &[String],
    copy: Option<&str>,
) {
    let modes = modes(volumes, mapped, copy);
    crate::machine::detach::note_volumes(volumes, &modes);
    crate::run::report::note_volumes(
        volumes
            .iter()
            .zip(&modes)
            .map(|((_, g, _), m)| (g.clone(), m.word()))
            .collect(),
    );
}
