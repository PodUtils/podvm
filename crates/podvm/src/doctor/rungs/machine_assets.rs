//! The assets of the machine tier in `podvm doctor` (TODO/cli.md T-2273,
//! PodUtils/podvm#784): the QEMU of a run, its firmware pair and the pinned
//! guest kernel of the store.
//!
//! ⭐ A read with no fetch and no write. The QEMU follows the rule of a run
//! ([`crate::qemu_choice`]) and the state of T-2291
//! ([`machine_state::Qemu`]): an asset that a run fetches is `not_tested`
//! with the fix `podvm doctor --fetch`, not a refusal.

use std::path::PathBuf;

use super::super::machine_state::Qemu;
use super::{Avail, Row};
use crate::qemu_choice::{share_of, Host, Source};

/// The facts of the three rows, measured once.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MachineAssets {
    pub qemu: Qemu,
    /// The program that a run takes, where a source gives one.
    pub program: Option<PathBuf>,
    /// The data directory and whether each file of the UEFI pair is there.
    pub share: PathBuf,
    pub firmware: [(&'static str, bool); 2],
    /// `PODVM_MACHINE_KERNEL` and whether it names a file.
    pub kernel_var: Option<(PathBuf, bool)>,
    /// The pinned kernel of the store, where it and its modules are there.
    pub kernel_held: Option<PathBuf>,
    /// The kernel row applies to this host architecture.
    pub kernel_pinned: bool,
}

/// Measure the rows: no fetch, no write.
pub fn measure(qemu: &Qemu, host: &Host, store_root: Option<&std::path::Path>) -> MachineAssets {
    let program = crate::qemu_choice::look(host, "qemu-system-x86_64").map(|c| c.program);
    let share = program
        .as_deref()
        .map_or_else(|| podvm_windows::tools::share(&host.root), share_of);
    let (code, vars) = podvm_windows::tools::firmware(&host.root);
    let name = |p: &PathBuf| -> &'static str {
        if p == &code {
            "edk2-x86_64-code.fd"
        } else {
            "edk2-i386-vars.fd"
        }
    };
    let firmware = [&code, &vars].map(|p| (name(p), share.join(p.file_name().unwrap()).is_file()));
    let amd64 =
        crate::machine::guest::arch::Arch::host() == crate::machine::guest::arch::Arch::Amd64;
    MachineAssets {
        qemu: qemu.clone(),
        program,
        share,
        firmware,
        kernel_var: std::env::var_os("PODVM_MACHINE_KERNEL").map(|p| {
            let p = PathBuf::from(p);
            let file = p.is_file();
            (p, file)
        }),
        kernel_held: store_root
            .filter(|_| amd64)
            .and_then(crate::machine::guest::kernel::held),
        kernel_pinned: amd64,
    }
}

const FETCH: &str =
    "run `podvm doctor --fetch` (it fetches the QEMU with its firmware into the store)";

/// The rows `qemu`, `qemu-firmware` and `guest-kernel`.
pub fn rows(m: &MachineAssets) -> Vec<Row> {
    vec![qemu(m), firmware(m), kernel(m)]
}

fn qemu(m: &MachineAssets) -> Row {
    let shown = |p: &Option<PathBuf>| {
        p.as_ref()
            .map_or_else(|| "-".to_string(), |p| p.display().to_string())
    };
    let row = match &m.qemu {
        Qemu::Chosen(Source::Variable) => match &m.program {
            Some(p) if p.is_file() => Row::yes("qemu").with("source", "PODVM_QEMU"),
            _ => Row::no(
                "qemu",
                format!(
                    "PODVM_QEMU names {}, which is not a file",
                    shown(&m.program)
                ),
                Some("set PODVM_QEMU to a QEMU file, or unset it".into()),
            )
            .with("source", "PODVM_QEMU"),
        },
        Qemu::Chosen(_) => Row::yes("qemu").with("source", "store"),
        Qemu::OnPath => Row::yes("qemu").with("source", "PATH"),
        Qemu::Fetchable { bytes } => Row::untested(
            "qemu",
            format!(
                "no QEMU in PODVM_QEMU, the store or PATH; the first run of the machine tier \
                 fetches QEMU {} ({} MiB); doctor fetches nothing without --fetch",
                podvm_windows::tools::QEMU_VERSION,
                bytes.div_ceil(1 << 20)
            ),
        )
        .with("source", "fetch"),
        Qemu::Absent(why) => Row::no("qemu", why.clone(), Some(super::tiers::FETCH_FIX.into()))
            .with("source", "none"),
    };
    let row = if row.available == Avail::NotTested {
        Row {
            fix: Some(FETCH.into()),
            ..row
        }
    } else {
        row
    };
    row.with("program", shown(&m.program))
        .with("pinned", podvm_windows::tools::QEMU_VERSION)
}

fn firmware(m: &MachineAssets) -> Row {
    let missing: Vec<&str> = m.firmware.iter().filter(|f| !f.1).map(|f| f.0).collect();
    let row = if missing.is_empty() {
        Row::yes("qemu-firmware")
    } else if matches!(m.qemu, Qemu::Fetchable { .. }) {
        Row::untested(
            "qemu-firmware",
            format!(
                "{} is not in {} yet; the fetch of the QEMU brings the pair",
                missing.join(", "),
                m.share.display()
            ),
        )
        .fixed(FETCH)
    } else {
        Row::no(
            "qemu-firmware",
            format!(
                "{} is not in {}; a UEFI boot needs it, and the -kernel boot of the Linux guest \
                 needs none",
                missing.join(", "),
                m.share.display()
            ),
            Some(
                "set PODVM_QEMU_SHARE to a directory that holds the pair, or run `podvm doctor \
                 --fetch` where the store pins a QEMU for this host"
                    .into(),
            ),
        )
    };
    row.with("share", m.share.display().to_string())
}

fn kernel(m: &MachineAssets) -> Row {
    let name = "guest-kernel";
    let second = "the Alpine kernel, the second path and the kernel of --podvm-engine; the \
                  default run boots the podos kernel (row podos-kernel)";
    match (&m.kernel_var, &m.kernel_held) {
        (Some((_, true)), _) => Row::yes(name).with("source", "PODVM_MACHINE_KERNEL"),
        (Some((p, false)), _) => Row::no(
            name,
            format!(
                "PODVM_MACHINE_KERNEL names {}, which is not a file",
                p.display()
            ),
            Some("set PODVM_MACHINE_KERNEL to a kernel file, or unset it".into()),
        )
        .with("source", "PODVM_MACHINE_KERNEL"),
        (None, _) if !m.kernel_pinned => Row::untested(
            name,
            "this host architecture has no Alpine kernel pin of this row".into(),
        ),
        (None, Some(k)) => Row::yes(name)
            .with("source", "store")
            .with("file", k.display().to_string()),
        (None, None) => Row::untested(
            name,
            format!("{second}: it is not in the store, and a run that needs it fetches it"),
        )
        .with("source", "fetch"),
    }
    .with("kind", second)
}
