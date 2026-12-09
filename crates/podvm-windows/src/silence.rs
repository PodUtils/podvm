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
//! that shows neither within [`SILENCE_KVM`] of the start of the root disk,
//! and no other sign of life ([`Life`]: a growth of the root disk, or vCPUs
//! that do not spin), does not come back, so the host stops it and keeps
//! the evidence. `kvm.yml` run 48141799487 showed slow boots of 45 to 60 s
//! that were alive; each real stall had one vCPU at 100 % and no growth of
//! the root disk.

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

/// The count of [`SILENCE_KVM`] (or of the bound of the caller) after
/// which a boot ends even where the guest shows signs of life
/// ([`Life`]): 4, so 180 s under KVM. An estimate: in `kvm.yml` run
/// 48141799487 a whole run of a slow boot took 50 s and 60 s under the
/// QEMU 11.1.3 of podos with nested KVM, and a boot that is alive three
/// times as long as that is no boot to wait for.
pub const HARD_FACTOR: u32 = 4;

/// The share of the time that one vCPU thread runs in a span of a
/// [`Life`] sample for the host to call it pinned: 80 %. Each stall of
/// T-2262 (runs 48018370879 and 48141799487) showed one vCPU at 100 %
/// (+200 ticks in 2 s) and the other idle; the margin is for a host that
/// takes a part of the time of a spinning vCPU.
pub const PINNED_PERCENT: u64 = 80;

/// The ticks of a second in `/proc/PID/task/TID/stat` (`USER_HZ`): 100 on
/// each architecture of podvm (x86_64, aarch64).
pub const USER_HZ: u64 = 100;

/// TODO/machine.md T-2262: what the host saw of the emulator at a sample,
/// besides COM1 and the mailbox. Each stall had one vCPU at 100 % and no
/// write to the root disk after the start of the boot option; a boot that
/// grows its root disk, or whose vCPUs do not spin, is alive and slow.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Life {
    /// The root disk grew since the sample before.
    pub disk_grew: bool,
    /// One vCPU thread ran [`PINNED_PERCENT`] or more of the last span
    /// (`Some(true)`), none did (`Some(false)`), or the host has no sample
    /// (`None`: no `/proc`, no thread `CPU N/...`, or a span too short).
    pub vcpu_pinned: Option<bool>,
}

impl Life {
    /// True when the sample is a sign of life: a growth of the root disk,
    /// or vCPUs that do not spin. No sample of the vCPUs is no sign: the
    /// watch then ends a boot at its bound, as before the sample.
    pub fn alive(&self) -> bool {
        self.disk_grew || self.vcpu_pinned == Some(false)
    }
}

/// The CPU ticks of a thread: its id, its name and its user and system
/// ticks.
pub type Ticks = (i64, String, u64);

/// TODO/machine.md T-2262: whether one vCPU thread (a name that starts
/// with `CPU `, as `CPU 0/KVM` and `CPU 1/TCG`) ran [`PINNED_PERCENT`] or
/// more of `span`, from the ticks `before` to the ticks `after`, at `hz`
/// ticks a second. `None` where no vCPU thread is in both samples, or
/// where `span` is shorter than a second (one tick is then a large part
/// of it). A count of ticks that goes back is no tick.
pub fn pinned(before: &[Ticks], after: &[Ticks], span: Duration, hz: u64) -> Option<bool> {
    if span < Duration::from_secs(1) || hz == 0 {
        return None;
    }
    let full = u128::from(hz).saturating_mul(span.as_millis()) / 1000;
    let mut seen = false;
    for (tid, name, t1) in after {
        if !name.starts_with("CPU ") {
            continue;
        }
        let Some((_, _, t0)) = before.iter().find(|b| b.0 == *tid && b.1 == *name) else {
            continue;
        };
        seen = true;
        let ran = u128::from(t1.saturating_sub(*t0));
        if ran.saturating_mul(100) >= full.saturating_mul(u128::from(PINNED_PERCENT)) {
            return Some(true);
        }
    }
    seen.then_some(false)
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
        /// The time of the last sign of life of the guest ([`Life`]), or
        /// `at`.
        life: Duration,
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
    /// The time with no sign of life of the guest ([`Life`]) at the end:
    /// shorter than the bound where the hard bound ([`HARD_FACTOR`])
    /// ended a boot that showed signs of life.
    pub quiet: Duration,
    /// The hard bound ([`HARD_FACTOR`]) ended a boot that showed a sign
    /// of life less than the bound before the end.
    pub hard: bool,
}

/// TODO/machine.md T-2262: the rule. It takes the last [`Watch`] and a
/// sample at `at` since the start of the run: the serial log `serial`,
/// `mailbox_written` (the mailbox changed since the host wrote it) and
/// `life`, the signs of life of the emulator. A line of the agent or a
/// write to the mailbox makes the run [`Watch::Alive`] for good. Else the
/// first start of a boot option by the firmware starts the clock. A time
/// of `bound` or more with no sign of life ([`Life::alive`]), at least
/// `bound` after the start, is a [`Silence`]; so is a time of
/// [`HARD_FACTOR`] times `bound` after the start, with signs of life or
/// not. A time that goes back gives no silence. A guest whose firmware
/// starts nothing is not this rule's: the run waits to its bound.
pub fn silence_step(
    watch: Watch,
    at: Duration,
    serial: &[u8],
    mailbox_written: bool,
    life: Life,
    bound: Duration,
) -> Result<Watch, Silence> {
    if watch == Watch::Alive || mailbox_written || agent_wrote(serial) {
        return Ok(Watch::Alive);
    }
    let last = firmware_starts(serial).pop();
    match watch {
        Watch::Firmware => Ok(match last {
            Some(boot) => Watch::Started { boot, at, life: at },
            None => Watch::Firmware,
        }),
        Watch::Started {
            boot,
            at: started,
            life: seen,
        } => {
            let boot = last.unwrap_or(boot);
            let seen = if life.alive() && at > seen { at } else { seen };
            let idle = at.saturating_sub(started);
            let quiet = at.saturating_sub(seen);
            // `seen` is never before `started`: a quiet time of `bound` is
            // also an idle time of `bound`.
            if quiet >= bound || idle >= bound.saturating_mul(HARD_FACTOR) {
                Err(Silence {
                    boot,
                    started,
                    idle,
                    quiet,
                    hard: quiet < bound,
                })
            } else {
                Ok(Watch::Started {
                    boot,
                    at: started,
                    life: seen,
                })
            }
        }
        Watch::Alive => Ok(Watch::Alive),
    }
}

/// The name of the boot option of `s` for a line: in quotes, with no
/// control character, at most 80 characters.
fn boot_of(s: &Silence) -> String {
    if s.boot.is_empty() {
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
    }
}

/// What the host saw of the life of the guest in a [`Silence`], for a
/// line.
fn life_of(s: &Silence) -> String {
    if s.hard {
        format!(
            "the guest gave a sign of life {} before the stop (a growth of the root disk, or \
             vCPUs that do not spin), and the hard bound of {} ended the wait",
            elapsed(s.quiet),
            elapsed(s.idle)
        )
    } else {
        format!(
            "the guest gave no sign of life for {} (no growth of the root disk, and a vCPU at \
             100 % or no sample of the vCPUs)",
            elapsed(s.quiet)
        )
    }
}

/// The line of a [`Silence`]: the boot option and the time of its start,
/// the time with no sign of the agent, and the growth of the root disk
/// in the boot (`root_growth` bytes; Windows writes it as it boots, the
/// firmware does not). `first` is the silence of the boot before, where
/// the run booted a second time ([`boot_again`]): the line names it too.
/// The line does not name a cause: the host sees only COM1 and the disks.
pub fn silence_line(s: &Silence, root_growth: u64, first: Option<&Silence>) -> String {
    let mib = root_growth as f64 / f64::from(1u32 << 20);
    let mut line = format!(
        "the firmware started {} at {}, and the agent gave no sign within {} (no line \
         \"{}\" on COM1, no write to the mailbox; {}); the root disk grew by {mib:.1} MiB in \
         the {}; the emulator is stopped",
        boot_of(s),
        elapsed(s.started),
        elapsed(s.idle),
        crate::serial::AGENT_WORD.trim_end(),
        life_of(s),
        if first.is_some() {
            "second boot"
        } else {
            "run"
        },
    );
    if let Some(f) = first {
        line.push_str(&format!(
            "; in the first boot, the agent gave no sign {} after the firmware started {} at {}",
            elapsed(f.idle),
            boot_of(f),
            elapsed(f.started),
        ));
    }
    line
}

/// TODO/machine.md T-2262: the count of boots after the first that a run
/// takes where the agent gave no sign ([`boot_again`]). One: a bisect
/// found the stall intermittent (a run of the same revision passed
/// minutes later), and a second stall is a fault to report, not to hide.
pub const RETRIES: u32 = 1;

/// How one boot of a run ended, as the host saw it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BootEnd {
    /// The watch ended the boot: the firmware started a boot option, and
    /// the agent gave no sign within the bound ([`silence_step`]).
    Silence,
    /// Each other end: the guest powered off, the run reached its own
    /// bound, the emulator failed, or a signal came.
    Other,
}

/// TODO/machine.md T-2262: the rule of a second boot. A boot that ended
/// by [`BootEnd::Silence`], with no sign of the agent (`sign`: a line of
/// the agent on COM1 or a write to the mailbox, also one seen after the
/// stop), did not run the command, so the run can boot again. `boots` is
/// the count of boots so far (1 after the first), and `retries` the
/// boots after the first that the run allows (0 turns the retry off;
/// [`RETRIES`] is the most). A sign of the agent gives no second boot:
/// the command runs at most once.
pub fn boot_again(end: BootEnd, sign: bool, boots: u32, retries: u32) -> bool {
    end == BootEnd::Silence && !sign && boots <= retries.min(RETRIES)
}

/// The line of a boot that the run takes again: the first stall, and that
/// podvm boots the guest a second time.
pub fn retry_line(s: &Silence) -> String {
    format!(
        "the agent gave no sign {} after the firmware started {} at {} (no line \"{}\" on \
         COM1, no write to the mailbox: the command did not run; {}); podvm boots the guest a \
         second time",
        elapsed(s.idle),
        boot_of(s),
        elapsed(s.started),
        crate::serial::AGENT_WORD.trim_end(),
        life_of(s),
    )
}

#[cfg(test)]
mod life_tests;
#[cfg(test)]
mod tests;
