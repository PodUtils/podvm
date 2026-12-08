//! TODO/machine.md T-2262: the early end of a run through the mailbox
//! whose agent gives no sign of life after the firmware started the root
//! disk.
//!
//! `kvm.yml` run 47475067942 kept two runs of the ValidationOS guest that
//! waited to their bound of 540 s and 600 s: COM1 held the two lines of
//! the firmware that start the root disk (`BdsDxe: loading Boot0002 "UEFI
//! QEMU NVMe Ctrl wqroot 1"`, then `starting`), and nothing after them.
//! The runs before and after them passed in about 8 s. The agent writes
//! `wqagent start` on COM1 before it probes for the mailbox
//! ([`crate::serial::AGENT_WORD`]), and then it writes the mailbox. A run
//! that shows neither within [`SILENCE_KVM`] of the start of the root disk
//! does not come back, so the host stops it and keeps the evidence.

use std::time::Duration;

use crate::install::{deadline, elapsed};
use crate::serial::{agent_wrote, firmware_starts};
use crate::Accel;

/// The time after the start of the root disk by the firmware in which the
/// agent must give a sign of life under KVM. An estimate: a whole run took
/// about 8 s on the ValidationOS guest (run 47475067942) and 16 s on a
/// golden image of Windows Server 2025 (experiment 452), and T-2262 asks
/// that a run that misses ends within 60 s.
pub const SILENCE_KVM: Duration = Duration::from_secs(45);

/// The time with no sign of the agent that ends a run: [`SILENCE_KVM`]
/// under KVM, and the same share of the deadline of an install under TCG
/// (8 times as long: 6 min, an estimate; a run under TCG took 28 s on a
/// warm overlay).
pub fn silence_after(accel: Accel) -> Duration {
    let share = deadline(accel).as_secs() / deadline(Accel::Kvm).as_secs().max(1);
    SILENCE_KVM.saturating_mul(u32::try_from(share.max(1)).unwrap_or(u32::MAX))
}

/// What the host saw of a run so far.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Watch {
    /// The firmware did not start a boot option yet.
    Firmware,
    /// The firmware started the boot option `boot` at `at` since the start
    /// of the run, and the agent gave no sign yet.
    Started {
        /// The name of the last boot option that the firmware started.
        boot: String,
        /// The time of the first sample that showed the start.
        at: Duration,
    },
    /// The agent wrote a line on COM1 or wrote the mailbox: the run waits
    /// to its own bound.
    Alive,
}

/// A run whose agent gave no sign: the boot option, the time of its
/// start, and the time with no sign after it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Silence {
    /// The name of the last boot option that the firmware started.
    pub boot: String,
    /// The time of the start since the start of the run.
    pub started: Duration,
    /// The time with no sign of the agent after the start.
    pub idle: Duration,
}

/// TODO/machine.md T-2262: the rule. It takes the last [`Watch`] and a
/// sample at `at` since the start of the run: the serial log `serial`,
/// and `mailbox_written` (the mailbox changed since the host wrote it).
/// A line of the agent or a write to the mailbox makes the run
/// [`Watch::Alive`] for good. Else the first start of a boot option by the
/// firmware starts the clock, and a time of `bound` or more after it is a
/// [`Silence`]. A time that goes back gives no silence. A guest whose
/// firmware starts nothing is not this rule's: the run waits to its bound.
pub fn silence_step(
    watch: Watch,
    at: Duration,
    serial: &[u8],
    mailbox_written: bool,
    bound: Duration,
) -> Result<Watch, Silence> {
    if watch == Watch::Alive || mailbox_written || agent_wrote(serial) {
        return Ok(Watch::Alive);
    }
    let last = firmware_starts(serial).pop();
    match watch {
        Watch::Firmware => Ok(match last {
            Some(boot) => Watch::Started { boot, at },
            None => Watch::Firmware,
        }),
        Watch::Started { boot, at: started } => {
            let boot = last.unwrap_or(boot);
            let idle = at.saturating_sub(started);
            if idle >= bound {
                Err(Silence {
                    boot,
                    started,
                    idle,
                })
            } else {
                Ok(Watch::Started { boot, at: started })
            }
        }
        Watch::Alive => Ok(Watch::Alive),
    }
}

/// The line of a [`Silence`]: the boot option and the time of its start,
/// the time with no sign of the agent, and the growth of the root disk
/// in the run (`root_growth` bytes; Windows writes it as it boots, the
/// firmware does not). The line does not name a cause: the host sees only
/// COM1 and the disks.
pub fn silence_line(s: &Silence, root_growth: u64) -> String {
    let boot = if s.boot.is_empty() {
        String::from("a boot option")
    } else {
        format!(
            "\"{}\"",
            s.boot
                .chars()
                .filter(|c| !c.is_control())
                .take(80)
                .collect::<String>()
        )
    };
    let mib = root_growth as f64 / f64::from(1u32 << 20);
    format!(
        "the firmware started {boot} at {}, and the agent gave no sign within {} (no line \
         \"{}\" on COM1, no write to the mailbox); the root disk grew by {mib:.1} MiB in the \
         run; the emulator is stopped",
        elapsed(s.started),
        elapsed(s.idle),
        crate::serial::AGENT_WORD.trim_end(),
    )
}

#[cfg(test)]
mod tests;
