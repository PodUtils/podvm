//! TODO/enter.md T-2293: the process of the command of a run whose PID 1 is
//! the init of the image. `runsc exec` gives a command the capability sets
//! of the init, and its flags can only add one. `runsc exec --process FILE`
//! takes an OCI process with its own `capabilities`, so the command gets
//! the sets that docker gives it: the set of the run in the bounding set,
//! and in the permitted and effective sets for uid 0 only.

use std::path::Path;

use super::Job;

/// The OCI process of the command of `job`: its argv, environment and
/// directory, the user with its groups, and the capabilities of the run.
pub fn command(job: &Job) -> serde_json::Value {
    let mut user = serde_json::json!({"uid": job.user.0, "gid": job.user.1});
    if !job.groups.is_empty() {
        user["additionalGids"] = serde_json::json!(job.groups);
    }
    serde_json::json!({
        "terminal": false,
        "user": user,
        "args": job.argv,
        "env": job.env,
        "cwd": if job.workdir.is_empty() { "/" } else { job.workdir.as_str() },
        "capabilities": super::capabilities(job),
    })
}

/// Write [`command`] to `file`. The refusal is one line.
pub fn write(job: &Job, file: &Path) -> Result<(), String> {
    let text = serde_json::to_vec(&command(job)).map_err(|e| e.to_string())?;
    std::fs::write(file, text).map_err(|e| {
        format!(
            "the process of the command could not be written to {}: {e}",
            file.display()
        )
    })
}

/// The arguments of `runsc exec` for the process in `file`.
pub fn exec_args(state: &Path, id: &str, file: &Path) -> Vec<String> {
    vec![
        "--rootless".to_string(),
        format!("--root={}", state.display()),
        "exec".to_string(),
        format!("--process={}", file.display()),
        id.to_string(),
    ]
}

#[cfg(test)]
#[path = "process_tests.rs"]
mod tests;
