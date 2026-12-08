//! TODO/machine.md T-2265: the stall rule of an install: an install whose
//! root disk does not grow for a long time in a phase that writes ends.
//! A part of `install.rs` (TODO/gate.md T-1674: each source file has at
//! most 500 lines).

use std::time::Duration;

use super::{deadline, elapsed, holds, without_escapes, Phase};
use crate::Accel;

/// TODO/machine.md T-2265: the time with no growth of the root disk after
/// which an install under KVM in a phase that writes ([`Phase::writes`])
/// ends. An estimate: a good install under KVM writes some GiB in 10
/// minutes, and a whole install took 10 to 30 minutes on the fleet
/// (T-2264). Run 47475067942 showed 15.73 GiB from 10m32s to its deadline
/// of 2 h.
pub const STALL_KVM: Duration = Duration::from_secs(20 * 60);

/// The growth of the root disk that counts as progress for the stall rule.
/// A guest that is stopped writes nothing, but a guest that loops can
/// still write a log or the metadata of the file system: some KiB to a few
/// MiB (estimate). Setup writes GiB in the same time.
pub const GROWTH_BYTES: u64 = 16 << 20;

/// The time with no growth that ends an install in a phase that writes:
/// [`STALL_KVM`] under KVM, and the same share of the deadline under TCG
/// (8 times as long: 2h40m, an estimate).
pub fn stall_after(accel: Accel) -> Duration {
    let share = deadline(accel).as_secs() / deadline(Accel::Kvm).as_secs().max(1);
    STALL_KVM.saturating_mul(u32::try_from(share.max(1)).unwrap_or(u32::MAX))
}

impl Phase {
    /// True for a phase in which the guest must grow the root disk. The
    /// label [`Phase::CopyingFiles`] holds from the first write of Setup to
    /// the marker of the specialize pass: the copy of the image, the end of
    /// WinPE, the reboot, and the first boot of the root disk. Under KVM
    /// this span took some minutes in each good install (T-2264). In run
    /// 47475067942 WinPE asked for a reboot, and then the firmware started
    /// the Windows Boot Manager of the root disk again and again with no
    /// write for 110 minutes. The other phases can stay with no growth for
    /// a long time: the boot of WinPE writes little, and the specialize
    /// pass and the first logon rewrite blocks that exist.
    pub fn writes(self) -> bool {
        matches!(self, Phase::CopyingFiles)
    }
}

/// The number of times that the serial log shows a start of the Windows
/// Boot Manager of the root disk by the firmware (OVMF writes
/// `BdsDxe: starting Boot0005 "Windows Boot Manager" from ...`). The setup
/// ISO starts as a DVD-ROM, so a start of this name tells that WinPE ended
/// and the guest booted from the root disk.
pub fn boot_manager_starts(serial: &[u8]) -> usize {
    let text = without_escapes(serial);
    text.split(|b| *b == b'\n')
        .filter(|l| holds(l, "BdsDxe: starting Boot") && holds(l, "\"Windows Boot Manager\""))
        .count()
}

/// The last growth of the root disk that the stall rule saw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mark {
    /// The phase of the sample.
    pub phase: Phase,
    /// The time of the sample since the start of the install.
    pub at: Duration,
    /// The bytes on the root disk at that time.
    pub bytes: u64,
}

/// A stall: the phase, the bytes on the disk, the time of the last growth
/// since the start, and the time with no growth.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stall {
    /// The phase in which the disk stopped.
    pub phase: Phase,
    /// The bytes on the disk at the last growth.
    pub bytes: u64,
    /// The time of the last growth since the start of the install.
    pub since: Duration,
    /// The time with no growth.
    pub idle: Duration,
}

/// TODO/machine.md T-2265: the stall rule. It takes the last mark (`None`
/// at the start) and a sample (`phase`, `at` since the start, `bytes` on
/// the root disk), and gives the next mark, or the stall that ends the
/// install. A new phase, or a change of the size by [`GROWTH_BYTES`] or
/// more (up, or down where the guest frees blocks), sets a new mark. In a
/// phase that writes, a time of `bound` or more since the mark is a stall.
/// A time that goes back gives no stall (the idle time is 0).
pub fn stall_step(
    mark: Option<Mark>,
    phase: Phase,
    at: Duration,
    bytes: u64,
    bound: Duration,
) -> Result<Mark, Stall> {
    let new = Mark { phase, at, bytes };
    let Some(m) = mark else {
        return Ok(new);
    };
    if m.phase != phase || m.bytes.abs_diff(bytes) >= GROWTH_BYTES {
        return Ok(new);
    }
    let idle = at.saturating_sub(m.at);
    if phase.writes() && idle >= bound {
        return Err(Stall {
            phase,
            bytes: m.bytes,
            since: m.at,
            idle,
        });
    }
    Ok(m)
}

/// The line of a [`Stall`]: the time with no growth, the bytes on the
/// disk, the time of the last growth, the last phase that podvm saw, and
/// the starts of the Windows Boot Manager ([`boot_manager_starts`]). The
/// line does not name a cause: podvm sees only the disk and COM1.
pub fn stall_line(s: &Stall, starts: usize) -> String {
    let gib = s.bytes as f64 / f64::from(1u32 << 30);
    let boots = match starts {
        0 => String::from("the firmware did not start the Windows Boot Manager of the root disk"),
        1 => String::from("the firmware started the Windows Boot Manager of the root disk once"),
        n => format!("the firmware started the Windows Boot Manager of the root disk {n} times"),
    };
    format!(
        "the root disk did not grow for {} ({gib:.2} GiB on the disk since {}); the last phase \
         that podvm saw is \"{}\", and {boots}; the emulator is stopped",
        elapsed(s.idle),
        elapsed(s.since),
        s.phase.words(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// TODO/machine.md T-2265: one rule for each series of samples (the
    /// phase, the seconds since the start, the bytes on the root disk):
    /// the install goes on, or it ends at sample N with a stall. The first
    /// row is run 47475067942: 15.73 GiB in "copying files" from 10m32s.
    #[test]
    fn install_plan_stall_ends_a_phase_that_writes_and_no_other() {
        use Phase::{Booting as B, CopyingFiles as C, FirstLogon as L, Installing as I};
        const G: u64 = 1 << 30;
        const M: u64 = 1 << 20;
        let run = 1573 * G / 100;
        let bound = STALL_KVM.as_secs();
        type Row = (
            &'static str,
            Vec<(Phase, u64, u64)>,
            Option<(usize, u64, u64)>,
        );
        let each = |p: Phase, from: u64, to: u64, step: usize, bytes: &dyn Fn(u64) -> u64| {
            (from..=to)
                .step_by(step)
                .map(|t| (p, t, bytes(t)))
                .collect::<Vec<_>>()
        };
        let rows: Vec<Row> = vec![
            (
                "run 47475067942: no growth for 20 min in copying files",
                each(C, 632, 7632, 300, &|_| run),
                Some((4, 632, bound)),
            ),
            (
                "a growth sets the mark again",
                [vec![(C, 632, run)], each(C, 1532, 3632, 300, &|_| run + G)].concat(),
                Some((5, 1532, bound)),
            ),
            (
                "1 MiB of metadata each 5 min is no growth",
                each(C, 632, 7632, 300, &|t| run + (t - 632) / 300 * M),
                Some((4, 632, bound)),
            ),
            (
                "8 MiB each 5 min adds up to growth",
                each(C, 632, 7632, 300, &|t| run + (t - 632) / 300 * 8 * M),
                None,
            ),
            (
                "the guest frees 1 GiB: a change sets the mark",
                [vec![(C, 0, run)], each(C, 1100, 2000, 300, &|_| run - G)].concat(),
                None,
            ),
            (
                "a new phase sets the mark",
                [vec![(C, 0, run)], each(I, 1100, 2300, 300, &|_| run)].concat(),
                None,
            ),
            (
                "the boot of WinPE never ends by stall",
                each(B, 0, 7200, 300, &|_| 92 * M),
                None,
            ),
            (
                "installing and first logon never end by stall",
                [
                    each(I, 0, 7200, 600, &|_| run),
                    each(L, 7200, 14400, 600, &|_| run),
                ]
                .concat(),
                None,
            ),
            (
                "one second below the bound goes on",
                vec![(C, 0, run), (C, bound - 1, run)],
                None,
            ),
            (
                "the bound itself ends",
                vec![(C, 0, run), (C, bound, run)],
                Some((1, 0, bound)),
            ),
            ("equal times", vec![(C, 900, run); 50], None),
            (
                "the time goes back, then on from the mark",
                vec![
                    (C, 2000, run),
                    (C, 10, run),
                    (C, 1300, run),
                    (C, 2000 + bound, run),
                ],
                Some((3, 2000, bound)),
            ),
            (
                "the time goes back across a phase",
                vec![
                    (C, 5000, run),
                    (I, 10, run),
                    (C, 0, run),
                    (C, bound - 1, run),
                ],
                None,
            ),
            (
                "the largest time and size",
                vec![(C, 0, u64::MAX), (C, u64::MAX, u64::MAX)],
                Some((1, 0, u64::MAX)),
            ),
            ("one sample", vec![(C, 0, run)], None),
        ];
        for (what, samples, want) in rows {
            let mut mark = None;
            let mut got = None;
            for (n, (p, t, b)) in samples.into_iter().enumerate() {
                let at = Duration::from_secs(t);
                match stall_step(mark, p, at, b, STALL_KVM) {
                    Ok(m) => mark = Some(m),
                    Err(s) => {
                        assert_eq!(s.phase, p, "{what}");
                        got = Some((n, s.since.as_secs(), s.idle.as_secs()));
                        break;
                    }
                }
            }
            assert_eq!(got, want, "{what}");
        }
        assert_eq!(stall_after(Accel::Kvm), STALL_KVM);
        assert_eq!(stall_after(Accel::Tcg), STALL_KVM * 8);
        assert!(stall_after(Accel::Kvm) < deadline(Accel::Kvm));
        let stall = Stall {
            phase: C,
            bytes: run,
            since: Duration::from_secs(632),
            idle: STALL_KVM,
        };
        // The serial log of run 47475067942 after the reboot of WinPE: a
        // loop of the firmware, with the escapes of its console.
        let boot = "\x1b[2J\x1b[01;01HBdsDxe: failed to load Boot0001 \"UEFI QEMU DVD-ROM QM00001 \": Time out\r\n\
                    BdsDxe: loading Boot0005 \"Windows Boot Manager\" from HD(1,GPT,0)/\\EFI\\Microsoft\\Boot\\bootmgfw.efi\r\n\
                    BdsDxe: starting Boot0005 \"Windows \x1b[0mBoot Manager\" from HD(1,GPT,0)\r\n";
        let iso = "BdsDxe: starting Boot0001 \"UEFI QEMU DVD-ROM QM00001 \" from PciRoot(0x0)\r\n";
        let lines: &[(&str, String, &str)] = &[
            (
                "WinPE only",
                iso.to_string(),
                "did not start the Windows Boot Manager",
            ),
            (
                "one reboot",
                format!("{iso}{boot}"),
                "started the Windows Boot Manager of the root disk once",
            ),
            (
                "a loop",
                format!("{iso}{}", boot.repeat(3)),
                "the root disk 3 times",
            ),
        ];
        for (what, serial, want) in lines {
            let l = stall_line(&stall, boot_manager_starts(serial.as_bytes()));
            assert!(l.contains(want), "{what}: {l}");
            assert!(
                l.starts_with(
                    "the root disk did not grow for 20m00s (15.73 GiB on the disk since 10m32s); \
                     the last phase that podvm saw is \"copying files\", and the firmware "
                ) && l.ends_with("; the emulator is stopped")
                    && !l.contains('\n')
                    && !l.contains("stalled"),
                "{what}: {l}"
            );
        }
        assert_eq!(boot_manager_starts(b"\xff\xfe"), 0);
    }
}
