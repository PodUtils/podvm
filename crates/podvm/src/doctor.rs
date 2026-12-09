//! `podvm doctor`: the setup half beside `podvm probe`'s measurement half.
//!
//! [`TODO/cli.md`](../../../TODO/cli.md) T-1337 (issue 38). `probe` prints
//! legs, verdicts and refusals and never says how to fix one: a QEMU too
//! old for migration, firmware present or absent, helper tools present, an
//! image installed, disk free against the ceiling. Doctor reuses the
//! machine legs with the T-1301 checks and prints one fix line per
//! missing piece.
//!
//! ⭐ The shape is copied from `references/carlbomsdata__winquick`
//! `tree/src/facts.rs:125-180` (Status, Check, Doctor with the ordered
//! fix list, ok/note/fail builder) and none of its content: check lines
//! with fix lines, and the health agreeing with the problem list.
//!
//! ⛔ Deliberately no firmware check (the tier boots `-kernel` directly;
//! nothing consumes firmware), no helper-tool checks (cpio and busybox
//! are experiment tooling; the runtime consumes none) and no
//! image-presence check. Each would be a check whose subject the
//! runtime never reads.
//!
//! Exits: 0 every check holds, 1 a check fails with its fix, 2 a
//! required leg was never measured so the assessment is incomplete.

use podvm_probe::machine::{self, Assessment};
use podvm_probe::verdict::Verdict;

mod usage; // TODO/cli.md T-2291
pub use usage::DOCTOR_USAGE;

/// One check's answer. A note is measured and not a problem: kvm or
/// tun missing under TCG, no file-size ceiling, an unreadable limit
/// the legs already refuse. Only a fail carries a fix.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Ok,
    Note,
    Fail,
    /// The scope group (T-1667): absent, with a fix; a failure under
    /// `--strict` only.
    Missing,
    /// The scope group (T-1667): absent, and this host cannot get it.
    Cannot,
    /// The check did not run, and a run does what it needs (T-2291): the
    /// QEMU that a run fetches. It never moves the exit code.
    Skip,
}

impl Status {
    fn word(self) -> &'static str {
        match self {
            Status::Ok => "ok",
            Status::Note => "note",
            Status::Fail => "fail",
            Status::Missing => "MISSING",
            Status::Cannot => "cannot",
            Status::Skip => "skip",
        }
    }
}

/// One line of the report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    pub name: String,
    pub status: Status,
    pub detail: String,
}

/// The report: check lines in run order, fix lines in the same order,
/// and the legs that were never measured, if any.
#[derive(Debug, Default)]
pub struct Doctor {
    pub checks: Vec<Check>,
    pub fixes: Vec<String>,
    pub unrunnable: Vec<&'static str>,
    /// The rung group (T-2273): one row for each rung of [`rungs::RUNGS`].
    /// A row never moves the exit code: the checks above decide it.
    pub rungs: Vec<rungs::Row>,
    /// The assets that podvm reads with no fetch ([`rungs::ASSETS`]).
    pub assets: Vec<rungs::Row>,
    /// The rung that a default `podvm run` enters.
    pub selected: Option<rungs::Selected>,
    /// The standing of the machine tier (T-2291).
    pub machine: Option<machine_state::Standing>,
}

impl Doctor {
    pub fn ok(&mut self, name: &str, detail: String) {
        self.checks.push(Check {
            name: name.to_string(),
            status: Status::Ok,
            detail,
        });
    }

    pub fn note(&mut self, name: &str, detail: String) {
        self.checks.push(Check {
            name: name.to_string(),
            status: Status::Note,
            detail,
        });
    }

    pub fn fail(&mut self, name: &str, detail: String, fix: String) {
        self.checks.push(Check {
            name: name.to_string(),
            status: Status::Fail,
            detail,
        });
        self.fixes.push(fix);
    }

    /// A check that did not run because a run gets what it needs (T-2291).
    pub fn skip(&mut self, name: &str, detail: String) {
        self.checks.push(Check {
            name: name.to_string(),
            status: Status::Skip,
            detail,
        });
    }

    /// A capability of the scope group that is absent, with its fix.
    pub fn missing(&mut self, name: &str, detail: String, fix: String) {
        self.checks.push(Check {
            name: name.to_string(),
            status: Status::Missing,
            detail,
        });
        self.fixes.push(format!("{name}: {fix}"));
    }

    /// A capability of the scope group that this host cannot get.
    pub fn cannot(&mut self, name: &str, detail: String) {
        self.checks.push(Check {
            name: name.to_string(),
            status: Status::Cannot,
            detail: format!("cannot be fixed on this host: {detail}"),
        });
    }

    /// True exactly where the assessment is incomplete: a required leg
    /// the findings never measured. The caller exits 2, because a fix
    /// list built on missing measurements is a guess.
    pub fn unrunnable(&mut self, name: &'static str) {
        self.unrunnable.push(name);
    }

    /// 2 the assessment is incomplete, 1 a check fails, 0 all hold.
    /// Health agrees with the problem list: a fail without a fix, or
    /// a fix without a fail, is a defect in the caller, asserted
    /// below.
    /// Under `strict`, a MISSING of the scope group fails too (T-1667).
    pub fn exit_code(&self, strict: bool) -> i32 {
        if !self.unrunnable.is_empty() {
            2
        } else if self
            .checks
            .iter()
            .any(|c| c.status == Status::Fail || (strict && c.status == Status::Missing))
        {
            1
        } else {
            0
        }
    }

    pub fn render(&self, profile: &str) -> String {
        let mut out = String::new();
        for c in &self.checks {
            out.push_str(&format!("{} {}: {}\n", c.status.word(), c.name, c.detail));
        }
        for r in &self.rungs {
            out.push_str(&format!("{}\n", r.line("rung")));
        }
        for r in &self.assets {
            out.push_str(&format!("{}\n", r.line("asset")));
        }
        if let Some(s) = &self.selected {
            out.push_str(&format!("selected: {} ({})\n", s.rung, s.why.join("; ")));
        }
        for f in &self.fixes {
            out.push_str(&format!("fix: {f}\n"));
        }
        if !self.unrunnable.is_empty() {
            out.push_str(&format!(
                "unmeasured: {} (the probe did not measure them; re-run)\n",
                self.unrunnable.join(", "),
            ));
        }
        out.push_str(&format!("machine profile: {profile}\n"));
        out
    }
}

/// `podvm doctor`.
pub fn doctor(verb: &str, args: &[String]) -> i32 {
    // ⭐ TODO/cli.md T-1330: bundled shorts expand before admission.
    let expanded: Vec<String> = match crate::parity::expand(verb, args) {
        Ok(a) => a,
        Err(member) => return crate::parity::refuse_member(verb, &member, DOCTOR_USAGE),
    };
    let args: &[String] = &expanded;
    if let Some(c) = crate::parity::admit_all(verb, args, DOCTOR_USAGE) {
        return c;
    }
    // ⭐ The `logout` shape (TODO/cli.md T-0209): flags collect and the
    // verb decides after the loop. One positional, `store_exec`, prints
    // the store-exec row alone (TODO/image.md T-1418); anything else is
    // refused as before.
    let mut help = false;
    let mut store_exec = false;
    let mut strict = false;
    let mut json = false;
    let mut fetch = false;
    for a in args {
        match a.as_str() {
            "-h" | "--help" => help = true,
            "--strict" => strict = true,
            "--json" => json = true,
            "--fetch" => fetch = true,
            "store_exec" if !store_exec => store_exec = true,
            other if other.starts_with('-') => {
                if let Err(c) = crate::parity::admit(verb, other, DOCTOR_USAGE) {
                    return c;
                }
                return crate::parity::no_arm(verb, other);
            }
            other => {
                eprintln!("podvm doctor: unknown option {other:?}");
                eprint!("{DOCTOR_USAGE}");
                return podvm_image::error::EXIT_FLAG_ERROR;
            }
        }
    }
    if help {
        print!("{DOCTOR_USAGE}");
        return 0;
    }
    if store_exec && json {
        eprintln!("podvm doctor: store_exec prints one text row, and --json does not apply to it");
        eprint!("{DOCTOR_USAGE}");
        return podvm_image::error::EXIT_FLAG_ERROR;
    }
    if store_exec && fetch {
        eprintln!("podvm doctor: store_exec prints one text row, and --fetch does not apply to it");
        eprint!("{DOCTOR_USAGE}");
        return podvm_image::error::EXIT_FLAG_ERROR;
    }
    if store_exec {
        return store_exec_row();
    }
    // T-2291: the fetch comes before the probe, so that the legs and the
    // standing read the store after it.
    let mut report = Doctor::default();
    let failed = if fetch {
        machine_state::fetch_store(&mut report)
    } else {
        None
    };
    let findings = podvm_probe::run();
    let assessed = machine::assess(&findings);
    // PodUtils/podvm#491, T-2291: the standing of the machine tier reads
    // the QEMU that a run takes (the store first), not PATH alone.
    let host = crate::qemu_choice::Host::here("PODVM_QEMU", "qemu-system-x86_64");
    let qemu = machine_state::qemu(&host, machine_state::pin_for_host(), failed.as_deref());
    let standing = machine_state::standing(&assessed, &qemu);
    let profile = standing.line();
    report.machine = Some(standing);
    examine_legs(&assessed, &qemu, &mut report);
    examine_memfd_exec(
        podvm_probe::probes::chroot_usable(&findings),
        podvm_enter::memfd::memfd_exec(),
        &mut report,
    );
    // T-2273: a doctor writes nothing into the store. It names the root
    // and reads it where it exists; only `--fetch` opens (creates) it.
    let store = podvm_image::default_root();
    match &store {
        Ok(root) => examine_store_mode(root, crate::store_reach::Reach::at(root), &mut report),
        Err(e) => report.note(
            "store_mode",
            format!("podvm cannot name its store to read the mode of its root: {e}"),
        ),
    }
    let store_root = store.as_deref().ok();
    examine_ceiling(store_root, &mut report);
    // T-1667: the scope group. T-2273: the rung group reads the same
    // findings and the scope rows.
    scope::examine(store_root, &qemu, &mut report);
    let selection = podvm_probe::select::Selection::choose(&findings);
    let selected = rungs::selected(&findings, &selection);
    let facts = rungs::measure(&findings, &assessed, store_root, &qemu, &host, &report);
    report.rungs = rungs::rows(&facts, &selection, selected.rung);
    report.assets = rungs::assets(&facts);
    report.selected = Some(selected);
    if json {
        use std::io::Write;
        let written = serde_json::to_string_pretty(&report.json(&profile, strict))
            .map_err(|e| e.to_string())
            .and_then(|text| {
                let mut out = std::io::stdout().lock();
                writeln!(out, "{text}")
                    .and_then(|()| out.flush())
                    .map_err(|e| e.to_string())
            });
        if let Err(e) = written {
            eprintln!("podvm doctor: the JSON document could not be written to stdout: {e}");
            return podvm_image::error::EXIT_RUNTIME_ERROR;
        }
    } else {
        print!("{}", report.render(&profile));
    }
    report.exit_code(strict)
}

/// The root, or the nearest directory above it that exists: a place whose
/// free space a doctor can read with no write (T-2273).
fn nearest_existing(root: &std::path::Path) -> &std::path::Path {
    root.ancestors()
        .find(|p| p.exists())
        .unwrap_or(std::path::Path::new("/"))
}

/// TODO/supervise.md T-1715. The store root keeps the container table, and
/// the table keeps each `-e` value: a root that group or other can reach
/// gives them to each local user. A note, not a failure: podvm runs, and
/// the fix is one `chmod` of a directory that podvm did not create.
fn examine_store_mode(
    root: &std::path::Path,
    reach: Option<crate::store_reach::Reach>,
    report: &mut Doctor,
) {
    let Some(r) = reach else {
        let owner = if root.exists() {
            format!("{} is reachable by its owner only", root.display())
        } else {
            format!(
                "{} does not exist yet; podvm creates it for its owner only at its first write",
                root.display()
            )
        };
        return report.ok("store_mode", owner);
    };
    // TODO/cli.md T-2108 (OR-B42-08): the modes of the parts decide.
    match r.row(root) {
        (true, text) => report.note("store_mode", text),
        (false, text) => report.ok("store_mode", text),
    }
}

/// TODO/image.md T-1418. The `store_exec` row alone: whether files
/// created under the store execute.
///
/// `yes` (0) runs the entry on; `no` (1) carries the probe's detail,
/// which names the directory and the `$PODVM_STORE` remedy; a probe
/// that cannot run (2) names its path and never reads as "no".
fn store_exec_row() -> i32 {
    let store = match podvm_image::open_store() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("podvm doctor: {e}");
            return 2;
        }
    };
    store_exec_row_at(store.root())
}

/// The pure-addressable half of [`store_exec_row`], over a directory
/// rather than the process store, so tests drive it without touching
/// process-global state.
fn store_exec_row_at(dir: &std::path::Path) -> i32 {
    match podvm_image::exec_probe::probe_store_exec(dir) {
        Ok(probe) => {
            println!(
                "store_exec: {}: {}",
                if probe.ok { "yes" } else { "no" },
                probe.detail
            );
            if probe.ok {
                0
            } else {
                1
            }
        }
        Err(e) => {
            eprintln!("podvm doctor: the store exec probe could not run: {e}");
            2
        }
    }
}
///
/// Every machine leg as a check line: required legs fail with one fix
/// each, kvm and tun note their absence under TCG, the rest report.
///
/// ⛔ kvm or tun missing alone never fails: that is the TCG profile
/// (TODO/machine.md T-1301), and failing it would refuse a machine the
/// tier runs on. A required leg the findings never measured is
/// unrunnable rather than failed: a fix for an unmeasured leg is a
/// guess (TODO/cli.md T-1337).
fn examine_legs(assessed: &Assessment, qemu: &machine_state::Qemu, report: &mut Doctor) {
    use machine_state::Qemu;
    for leg in &assessed.legs {
        let Some(outcome) = &leg.outcome else {
            if assessed.tcg_blocked_by.contains(&leg.name) {
                report.unrunnable(leg.name);
            } else {
                report.note(leg.name, "not probed".to_string());
            }
            continue;
        };
        let emulator_leg = leg.name == machine::EMU_LEG || leg.name == machine::ACCEL_LEG;
        match outcome.verdict {
            Verdict::Ok => report.ok(leg.name, leg.detail()),
            // T-2291: the legs run the QEMU of PATH. Where a run takes
            // another (the store, or a fetch to come), they did not
            // measure it, and a leg that did not run is not a failure.
            _ if emulator_leg && matches!(qemu, Qemu::Chosen(_) | Qemu::Fetchable { .. }) => report
                .skip(
                    leg.name,
                    format!(
                        "{}; a run takes the QEMU of the store, not PATH",
                        leg.detail()
                    ),
                ),
            _ if leg.name == machine::KVM_LEG => report.note(
                leg.name,
                format!(
                    "{}: guests run under TCG without hardware acceleration",
                    leg.detail()
                ),
            ),
            _ if leg.name == machine::TUN_LEG => report.note(
                leg.name,
                format!("{}: guests use user-mode networking", leg.detail()),
            ),
            _ => report.fail(leg.name, leg.detail(), fix_for(leg.name, leg.detail())),
        }
    }
}

/// The remedy for one failed required leg. Each names the command that
/// must answer and what it must say: a fix that names a package
/// manager would be wrong on half the machines this runs on, and a
/// fix that restates the failure is not a fix.
fn fix_for(name: &str, detail: String) -> String {
    if name == machine::EMU_LEG {
        return "install QEMU so that `qemu-system-x86_64 --version` prints a version".to_string();
    }
    if name == machine::ACCEL_LEG {
        return "install QEMU so that `qemu-system-x86_64 -accel help` lists an accelerator"
            .to_string();
    }
    if name == machine::FSIZE_LEG {
        return format!("prlimit(RLIMIT_FSIZE) must be readable: {detail}");
    }
    if name == machine::SPACE_LEG {
        return format!("statfs must answer for the working directory: {detail}");
    }
    format!("{name} must hold: {detail}")
}

/// TODO/enter.md T-1688. The row `memfd_exec`: whether a memfd executes
/// through `execveat(AT_EMPTY_PATH)`, read from the one probe that the
/// ladder and the entry check read, so the row and a refusal cannot
/// disagree.
///
/// ⚠ A denial fails only where chroot(2) is denied too: there the static
/// no-chroot family needs the memfd. Where chroot holds, only a forced
/// `PODVM_MODE=memfd` needs it, so the denial is a note with its fix in
/// the detail, as kvm missing is a note under TCG. An unmeasured probe is
/// a note: it never reads as "no".
fn examine_memfd_exec(chroot_ok: bool, probe: &podvm_enter::memfd::MemfdExec, report: &mut Doctor) {
    use podvm_enter::memfd::probe::{answer, Standing};
    const NAME: &str = "memfd_exec";
    let a = answer(probe);
    match (a.standing, a.fix) {
        (Standing::Holds, _) => report.ok(NAME, a.detail),
        (Standing::Denied, Some(fix)) if !chroot_ok => report.fail(NAME, a.detail, fix),
        (Standing::Denied, Some(fix)) => report.note(
            NAME,
            format!(
                "{}; chroot(2) holds, so only PODVM_MODE=memfd needs it; fix: {fix}",
                a.detail
            ),
        ),
        _ => report.note(NAME, a.detail),
    }
}

mod ceiling;
mod machine_state; // TODO/cli.md T-2291
use ceiling::*;
mod json; // TODO/cli.md T-2273
mod rungs; // TODO/cli.md T-2273
mod scope;

#[cfg(test)]
mod tests;
