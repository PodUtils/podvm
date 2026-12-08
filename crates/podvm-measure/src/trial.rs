//! podvm-trial: run a trial manifest of a rung, and check its evidence.
//!
//! podvm takes the trial record, the runner and the validator of
//! `pod-trial` (PodUtils/podcrates, T-2064; PodUtils/podvm#730, T-2162).
//! This binary gives them the exit contract of an experiment
//! (docs/methodology/experiments.md). A cost of a rung that podvm shows
//! names the SHA-256 of a summary that this check holds.
//!
//! Usage:
//!   podvm-trial run MANIFEST DIR     run each case, write the evidence, check it
//!   podvm-trial check MANIFEST DIR   check the evidence against the manifest
//!
//! Output: one line for each cell (`cell CASE STATUS N_OK/N ...`), then
//! `summary sha256 HEX`. On a refusal: one line for each refusal.
//!
//! Exit: 0 the evidence holds and each measured cell is measured; 1 the
//! evidence does not hold (a refusal), or a cell failed; 2 the step could
//! not run (a usage error, a manifest that cannot be used, a file that is
//! not there or that cannot be read or written, a host with no runner).

use std::path::Path;

use pod_trial::record::{Cell, Status, SUMMARY};
use pod_trial::{Error, Manifest};

/// The evidence holds, and no cell failed.
const EXIT_OK: u8 = 0;
/// The evidence does not hold, or a cell failed.
const EXIT_MISMATCH: u8 = 1;
/// The step could not run.
const EXIT_CANNOT_RUN: u8 = 2;

const USAGE: &str = "usage: podvm-trial run MANIFEST DIR | podvm-trial check MANIFEST DIR";

/// The exit code of a failure of `pod-trial`: a refusal is a tested
/// mismatch; each other class means that the step could not run.
fn code(e: &Error) -> u8 {
    match e {
        Error::Refused(_) => EXIT_MISMATCH,
        _ => EXIT_CANNOT_RUN,
    }
}

/// The lines of a failure: one for each refusal, else one.
fn failure_lines(e: &Error) -> Vec<String> {
    match e {
        Error::Refused(all) => all
            .iter()
            .map(|r| format!("podvm-trial: refused: {:?}: {}", r.kind, one_line(&r.text)))
            .collect(),
        _ => vec![format!(
            "podvm-trial: {}: {}",
            e.class().name(),
            one_line(&e.why())
        )],
    }
}

fn one_line(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The line of a cell: the case, the status, the ok trials of the runs,
/// the median of the work metric and of the wall time, or the reason.
fn cell_line(cell: &Cell, work: &str) -> String {
    let mut line = format!(
        "cell {} {} {}/{}",
        cell.case,
        cell.status.name(),
        cell.n_ok,
        cell.n
    );
    if let Some(s) = cell.metrics.get(work) {
        line.push_str(&format!(" {work}={}", s.median));
    }
    if let Some(s) = &cell.wall_ns {
        line.push_str(&format!(
            " wall_ms_median={:.3} wall_ms_p95={:.3}",
            s.median / 1e6,
            s.p95 / 1e6
        ));
    }
    if let Some(why) = &cell.reason {
        line.push_str(&format!(": {}", one_line(why)));
    }
    line
}

/// Read the manifest. A file that is not there or cannot be read is a
/// step that could not run.
fn read_manifest(path: &Path) -> Result<Vec<u8>, Error> {
    std::fs::read(path).map_err(|e| match e.kind() {
        std::io::ErrorKind::NotFound => Error::NotFound(format!("{}: {e}", path.display())),
        _ => Error::Unavailable(format!("{}: {e}", path.display())),
    })
}

/// Check the evidence in `dir` against the manifest at `manifest`. Each
/// line to print, and the exit code.
pub fn check_dir(manifest: &Path, dir: &Path) -> (Vec<String>, u8) {
    let checked = read_manifest(manifest).and_then(|bytes| {
        let m = Manifest::parse(&bytes)?;
        let files = pod_trial::evidence::load(dir)?;
        let cells = pod_trial::check(&bytes, &files)?;
        let seal = files
            .get(SUMMARY)
            .map(|b| pod_trial::sha256_hex(b))
            .unwrap_or_default();
        Ok((m, cells, seal))
    });
    match checked {
        Err(e) => (failure_lines(&e), code(&e)),
        Ok((m, cells, seal)) => {
            let mut lines: Vec<String> = cells.iter().map(|c| cell_line(c, &m.work)).collect();
            lines.push(format!("summary sha256 {seal}"));
            let failed = cells.iter().any(|c| c.status == Status::Failed);
            (lines, if failed { EXIT_MISMATCH } else { EXIT_OK })
        }
    }
}

/// Run the manifest at `manifest` into the new or empty `dir`, then check
/// the evidence again from the files: the check reads the disk, not the
/// summary that the runner returned.
pub fn run_dir(manifest: &Path, dir: &Path) -> (Vec<String>, u8) {
    let ran = read_manifest(manifest).and_then(|bytes| pod_trial::run::run(&bytes, dir));
    match ran {
        Err(e) => (failure_lines(&e), code(&e)),
        Ok(_) => check_dir(manifest, dir),
    }
}

fn main() -> std::process::ExitCode {
    let args: Vec<std::ffi::OsString> = std::env::args_os().skip(1).collect();
    let (lines, rc) = match args.as_slice() {
        [verb, manifest, dir] if verb == "run" => run_dir(Path::new(manifest), Path::new(dir)),
        [verb, manifest, dir] if verb == "check" => check_dir(Path::new(manifest), Path::new(dir)),
        [verb] if verb == "--help" || verb == "-h" => (vec![USAGE.to_string()], EXIT_OK),
        _ => (
            vec![format!("podvm-trial: usage: {USAGE}")],
            EXIT_CANNOT_RUN,
        ),
    };
    // A failure line goes to stderr, a cell line to stdout. A closed pipe
    // ends the output; it does not change the exit code.
    use std::io::Write;
    let (mut out, mut err) = (std::io::stdout().lock(), std::io::stderr().lock());
    for line in &lines {
        let _ = if line.starts_with("podvm-trial:") {
            writeln!(err, "{line}")
        } else {
            writeln!(out, "{line}")
        };
    }
    std::process::ExitCode::from(rc)
}

#[cfg(test)]
#[path = "trial/tests.rs"]
mod tests;
