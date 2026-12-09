//! The [`USER`](super::USER) group of the Windows guest (TODO/gate.md
//! T-1674: each source file has at most 500 lines).

use super::{v, Group};

/// The variables of a Windows guest and its install.
pub(super) const GROUP: Group = Group {
    name: "Windows guest",
    vars: &[
        v(
            "PODVM_WINDOWS_BASE",
            "a directory",
            "Names the cache of the base image of a Windows guest. With no value, it is \
             windows/base.vhdx in the store.",
        ),
        v(
            "PODVM_DOS_BASE",
            "a directory",
            "Names the cache of the base image of a DOS guest, apart from the Windows cache.",
        ),
        v(
            "PODVM_MACHINES_DIR",
            "a directory",
            "Names the directory of all machines. With no value, it is windows/machines in the \
             store.",
        ),
        v(
            "PODVM_TOOLS_DIR",
            "a directory",
            "Names the directory of the copy of the emulator. With no value, it is \
             tools/qemu-VERSION in the store.",
        ),
        v(
            "PODVM_WINDOWS_KEEP",
            "any value",
            "Keeps the per-run directory of a Windows run or install, which podvm removes \
             otherwise.",
        ),
        v(
            "PODVM_WINDOWS_KEEP_FAILED",
            "a directory",
            "Copies the logs of WinPE, the serial log and the root disk to this directory \
             when an install fails. When a run fails by its bound, it keeps the screen, the \
             serial log, the error stream of the emulator and the mailbox in timeout-TOKEN in \
             this directory. When PODVM_WINDOWS_RUN_SILENCE ends a boot of a run, it keeps \
             the same files, qemu-sample.txt (the CPU ticks of the emulator), vars.fd (the \
             UEFI variable store) and root.qcow2 (the overlay of the root disk, up to 64 MiB) \
             in timeout-TOKEN-bootN, one directory for each boot. When a signal ends a run, \
             it keeps the files of the boot in signal-TOKEN-bootN.",
        ),
        v(
            "PODVM_WINDOWS_SHOTS",
            "a directory",
            "Writes a screen dump of the guest to this directory during an install.",
        ),
        v(
            "PODVM_WINDOWS_HYPERV",
            "0",
            "0 drops the Hyper-V flags of an install and of a desktop machine of run -d \
             (the B leg of experiment 509).",
        ),
        v(
            "PODVM_WINDOWS_INSTALL_DEADLINE",
            "1 to 18446744073709551",
            "Bounds the time of an install, in seconds. Another value is an error with exit 125.",
        ),
        v(
            "PODVM_WINDOWS_INSTALL_STALL",
            "1 to 18446744073709551",
            "Ends an install whose root disk does not grow for this many seconds in the \
             phase \"copying files\" (default 1200 under KVM). Another value is an error with \
             exit 125.",
        ),
        v(
            "PODVM_WINDOWS_RUN_SILENCE",
            "0 to 18446744073709551",
            "Ends a run whose guest agent writes no line on COM1 and does not write the \
             mailbox for this many seconds after the firmware starts the root disk, after it \
             fails to load the root disk, or after the start of the emulator when the firmware \
             prints no boot line (default 45 under KVM). podvm then boots the guest a second time, as the command did \
             not run (PODVM_WINDOWS_RUN_RETRY). 0 turns this off. Another value is an error \
             with exit 125.",
        ),
        v(
            "PODVM_WINDOWS_RUN_RETRY",
            "0 to 1",
            "Sets the count of boots after the first of a run that PODVM_WINDOWS_RUN_SILENCE \
             ended (default 1). 0 turns the second boot off. Another value is an error with \
             exit 125.",
        ),
        v(
            "PODVM_WINDOWS_INSTALL_MEM",
            "a size, such as 8G, up to 9223372036854775807 bytes",
            "Sets the memory of the guest of an install. Another value is an error with exit 125.",
        ),
        v(
            "PODVM_WINDOWS_INSTALL_CPUS",
            "1 to 64",
            "Sets the CPU count of the guest of an install. Another value is an error with exit 125.",
        ),
        v(
            "PODVM_WINDOWS_ISO_BUS",
            "usb",
            "usb puts the install ISO on a USB bus. It is a diagnosis only.",
        ),
        v(
            "PODVM_WINDOWS_ROOT_BUS",
            "sata",
            "sata puts the root disk of an install on SATA. It is a diagnosis only: Windows \
             installed on SATA does not boot from NVMe.",
        ),
        v(
            "PODVM_WINDOWS_MAILBOX",
            "any value",
            "Sends the command of a named Windows machine through the mailbox, not through \
             the guest agent.",
        ),
    ],
};
