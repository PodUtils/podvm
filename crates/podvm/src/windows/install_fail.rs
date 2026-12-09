//! TODO/machine.md T-1867, T-2264: the end of a failed install: the line
//! of a dead end of the firmware, and the evidence that
//! `PODVM_WINDOWS_KEEP_FAILED` keeps.

use std::path::PathBuf;

use podvm_windows::install::Phase;
use podvm_windows::Plan;

/// TODO/machine.md T-1867: `PODVM_WINDOWS_KEEP_FAILED=DIR` keeps the root
/// disk of a failed install as `DIR/root.qcow2`, for the logs of Setup
/// (`$WINDOWS.~BT/Sources/Panther`), and the log stick as
/// `DIR/pelogs.img`, for the logs of WinPE (`podvm_windows::pelogs`), and
/// the serial log of the guest as `DIR/serial.log`.
/// The emulator stopped before this.
pub(super) fn keep_failed(plan: &Plan) {
    let Some(dir) = std::env::var_os("PODVM_WINDOWS_KEEP_FAILED").map(PathBuf::from) else {
        return;
    };
    let logs = podvm_windows::pelogs::path_beside(&plan.root);
    let to = dir.join(podvm_windows::pelogs::IMAGE);
    match std::fs::create_dir_all(&dir).and_then(|()| std::fs::copy(&logs, &to)) {
        Ok(_) => eprintln!(
            "podvm: the log stick of the failed install is {}",
            to.display()
        ),
        Err(e) => eprintln!("podvm: PODVM_WINDOWS_KEEP_FAILED: {}: {e}", to.display()),
    }
    // TODO/machine.md T-2264: COM1 of the guest: the lines of the firmware
    // and the markers of the answer file.
    let to = dir.join("serial.log");
    if let Err(e) = std::fs::copy(&plan.serial, &to) {
        eprintln!("podvm: PODVM_WINDOWS_KEEP_FAILED: {}: {e}", to.display());
    }
    let to = dir.join("root.qcow2");
    let kept = std::fs::create_dir_all(&dir).and_then(|()| {
        std::fs::rename(&plan.root, &to).or_else(|_| std::fs::copy(&plan.root, &to).map(|_| ()))
    });
    match kept {
        Ok(()) => eprintln!(
            "podvm: the root disk of the failed install is {}",
            to.display()
        ),
        Err(e) => eprintln!("podvm: PODVM_WINDOWS_KEEP_FAILED: {}: {e}", to.display()),
    }
}

/// TODO/machine.md T-2264: the line of an install that ends at a dead end
/// of the firmware: what the firmware did, the phase, and the bytes on the
/// root disk (with few bytes, Setup did not apply the image).
pub(super) fn dead_end_line(words: &str, phase: Phase, written: u64) -> String {
    let gib = written as f64 / f64::from(1u32 << 30);
    format!(
        "{words} (phase \"{}\", {gib:.2} GiB on the disk), and it waits for input; \
         the install cannot go on, and the emulator is stopped",
        phase.words()
    )
}

/// TODO/machine.md T-2262: how the emulator ended, as `; exit status N`,
/// `; killed by signal N` or nothing. A crash of the emulator, a kill and
/// a power-off of the guest give different words.
pub(super) fn exit_note(code: Option<i32>, signal: Option<i32>) -> String {
    match (code, signal) {
        (_, Some(s)) => format!("; killed by signal {s}"),
        (Some(c), None) => format!("; exit status {c}"),
        (None, None) => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// TODO/machine.md T-2262: the line of an early exit says how the
    /// emulator ended (run 48308776088 gave no word, so a crash and a
    /// planned power-off looked the same).
    #[test]
    fn install_exit_note_tells_a_status_from_a_signal() {
        for (code, signal, want) in [
            (Some(0), None, "; exit status 0"),
            (Some(1), None, "; exit status 1"),
            (None, Some(11), "; killed by signal 11"),
            (None, Some(9), "; killed by signal 9"),
            (None, None, ""),
        ] {
            assert_eq!(exit_note(code, signal), want);
        }
    }

    /// TODO/machine.md T-2264: the line of each dead end of the firmware is
    /// one line that names what the firmware did, the phase and the bytes
    /// on the root disk, as run 47392222352 had them.
    #[test]
    fn install_dead_end_line_names_the_firmware_the_phase_and_the_disk() {
        for (_, words) in podvm_windows::install::DEAD_ENDS {
            let l = dead_end_line(words, Phase::Booting, 92 << 20);
            assert!(l.starts_with(words), "{l}");
            assert!(
                l.contains("(phase \"booting the setup ISO\", 0.09 GiB on the disk)"),
                "{l}"
            );
            assert!(
                l.contains("the emulator is stopped") && !l.contains('\n'),
                "{l}"
            );
        }
    }
}
