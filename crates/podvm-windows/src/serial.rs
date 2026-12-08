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

/// The names of the boot options that the firmware started, in the order
/// of the serial log `serial` (the text between the first two quotes of
/// each line of [`FIRMWARE_START`]; an empty name where the line has no
/// quotes). The escapes of the terminal are removed first: OVMF can draw
/// one inside a name. A byte that is not UTF-8 shows as U+FFFD.
pub fn firmware_starts(serial: &[u8]) -> Vec<String> {
    let text = without_escapes(serial);
    text.split(|b| *b == b'\n')
        .filter_map(|l| {
            let at = l
                .windows(FIRMWARE_START.len())
                .position(|w| w == FIRMWARE_START.as_bytes())?;
            let rest = &l[at + FIRMWARE_START.len()..];
            let mut parts = rest.splitn(3, |b| *b == b'"');
            let name = match (parts.next(), parts.next(), parts.next()) {
                (Some(_), Some(name), Some(_)) => String::from_utf8_lossy(name).trim().to_string(),
                _ => String::new(),
            };
            Some(name)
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
