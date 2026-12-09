//! TODO/machine.md T-2262, T-2265: the parts of COM1 of a Windows guest
//! that the host reads: the lines of the firmware (OVMF) and of the
//! mailbox agent. An install ([`crate::install`]) and a run through the
//! mailbox ([`crate::silence`]) read the same lines.

/// True when `hay` holds `needle`.
pub(crate) fn holds(hay: &[u8], needle: &str) -> bool {
    let n = needle.as_bytes();
    !n.is_empty() && hay.windows(n.len()).any(|w| w == n)
}

/// `bytes` with each CSI sequence of a terminal (`ESC [`, parameters, one
/// final byte) removed: OVMF draws its console on COM1 with them.
pub(crate) fn without_escapes(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == 0x1b && bytes.get(i + 1) == Some(&b'[') {
            i += 2;
            while i < bytes.len() && !(0x40..=0x7e).contains(&bytes[i]) {
                i += 1;
            }
            i += 1;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    out
}

/// The line of OVMF when it starts a boot option:
/// `BdsDxe: starting Boot0002 "UEFI QEMU NVMe Ctrl wqroot 1" from ...`.
pub const FIRMWARE_START: &str = "BdsDxe: starting Boot";

/// TODO/machine.md T-2262: the line of OVMF when it did not load a boot
/// option, with its status after the last `: `:
/// `BdsDxe: failed to load Boot0002 "UEFI QEMU NVMe Ctrl wqroot 1" from
/// PciRoot(0x0)/Pci(0x2,0x0)/NVMe(...): Not Found` (`kvm.yml` run
/// 48262945939). With no `loading` line before it, the firmware read no
/// boot loader from the device: OVMF prints the same line for a blank
/// disk (T-2264).
pub const FIRMWARE_FAIL: &str = "BdsDxe: failed to load Boot";

/// The serial number of the root disk of a guest of `pod-guest`
/// (`-device nvme,drive=root,serial=wqroot`): OVMF puts it in the name of
/// the boot option of the disk (`UEFI QEMU NVMe Ctrl wqroot 1`).
pub const ROOT_SERIAL: &str = "wqroot";

/// One line of the firmware about a boot option.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Boot {
    /// [`FIRMWARE_START`]: the name of the boot option.
    Start(String),
    /// [`FIRMWARE_FAIL`]: the name of the boot option, and the status that
    /// the firmware printed (at most 40 characters, no control character;
    /// empty where the line has none).
    Fail(String, String),
}

/// The lines of the firmware about a boot option ([`Boot`]), in the order
/// of the serial log `serial`. The name of a boot option is the text
/// between the first two quotes after the word of the line (empty where
/// the line has no two quotes). The escapes of the terminal are removed
/// first: OVMF can draw one inside a name. A byte that is not UTF-8 shows
/// as U+FFFD.
pub fn firmware_lines(serial: &[u8]) -> Vec<Boot> {
    let text = without_escapes(serial);
    let after = |l: &[u8], word: &str| -> Option<Vec<u8>> {
        let at = l.windows(word.len()).position(|w| w == word.as_bytes())?;
        Some(l[at + word.len()..].to_vec())
    };
    let name = |rest: &[u8]| -> String {
        let mut parts = rest.splitn(3, |b| *b == b'"');
        match (parts.next(), parts.next(), parts.next()) {
            (Some(_), Some(n), Some(_)) => String::from_utf8_lossy(n).trim().to_string(),
            _ => String::new(),
        }
    };
    text.split(|b| *b == b'\n')
        .filter_map(|l| {
            if let Some(rest) = after(l, FIRMWARE_START) {
                return Some(Boot::Start(name(&rest)));
            }
            let rest = after(l, FIRMWARE_FAIL)?;
            let line = String::from_utf8_lossy(&rest);
            let status = match line.rfind(": ") {
                Some(at) => line[at + 2..]
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(40)
                    .collect::<String>()
                    .trim()
                    .to_string(),
                None => String::new(),
            };
            Some(Boot::Fail(name(&rest), status))
        })
        .collect()
}

/// The names of the boot options that the firmware started
/// ([`Boot::Start`]), in the order of the serial log `serial`.
pub fn firmware_starts(serial: &[u8]) -> Vec<String> {
    firmware_lines(serial)
        .into_iter()
        .filter_map(|b| match b {
            Boot::Start(n) => Some(n),
            Boot::Fail(..) => None,
        })
        .collect()
}

/// The word that each line of the mailbox agent on COM1 holds
/// (`pod_guest::agent::AGENT_CMD`: `%TIME% wqagent start`, `wqagent found
/// D: after N tries`, `wqagent no mailbox after N tries`). The agent
/// writes `wqagent start` before it probes for the mailbox.
pub const AGENT_WORD: &str = "wqagent ";

/// True when the serial log `serial` holds a line of the mailbox agent
/// ([`AGENT_WORD`]).
pub fn agent_wrote(serial: &[u8]) -> bool {
    holds(&without_escapes(serial), AGENT_WORD)
}
