//! `run --podvm-tier=runsc`: gVisor's `runsc` runs the payload where the
//! host grants user namespaces (TODO/enter.md T-1729).
//!
//! gVisor's Sentry answers each system call of the payload in its own
//! kernel, so `uname -r` names gVisor. podvm writes an OCI bundle around
//! the container's own tree (TODO/image.md T-1709) and starts
//! `runsc --rootless run`. A `-v HOST:GUEST` volume is a bind mount of the
//! bundle, so a write lands on the host. The files are under
//! `<store>/runsc/`: one state root for the store (`runsc` keeps its own
//! files there, a mounted `null-netns` among them), and a bundle for each
//! run, which podvm removes at the end with the container's state
//! (`runsc delete --force`), as under `--rm`.
//!
//! The tier is optional and never a fallback: a caller asks for it by name,
//! and where the host denies user namespaces, the tier refuses by name with
//! exit 125. Where the host has no `runsc`, the tier fetches the pinned
//! gVisor into the store ([`pinned`], TODO/enter.md T-2009); a fetch that
//! fails refuses by name with exit 125.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use podvm_image::error::EXIT_RUNTIME_ERROR;

pub mod applied; // TODO/cli.md T-2303
pub mod init; // TODO/enter.md T-2007
pub mod pinned; // TODO/enter.md T-2009
pub mod process; // TODO/enter.md T-2293

/// The variable that names the `runsc` program; else `runsc` on `PATH`.
pub const VAR: &str = "PODVM_RUNSC";

/// The platform of the Sentry: `systrap` needs no ptrace and no KVM.
pub const PLATFORM: &str = "systrap";

/// The variable with more flags of `runsc`, in words with spaces between
/// them, for a measure or a host that needs one (TODO/enter.md T-2010).
/// They go after the flags of the tier and before the verb, so a flag of
/// the same name wins over the one of the tier.
pub const ARGS_VAR: &str = "PODVM_RUNSC_ARGS";

/// The words of [`ARGS_VAR`]: each must be a flag (`-name` or `--name`,
/// with `=value` or not), so that no word becomes the verb or the id.
pub fn extra_args(var: Option<&str>) -> Result<Vec<String>, String> {
    let words: Vec<String> = var
        .unwrap_or_default()
        .split_whitespace()
        .map(str::to_string)
        .collect();
    match words.iter().find(|w| !w.starts_with('-') || w.len() < 2) {
        Some(bad) => Err(format!("{ARGS_VAR} takes flags of runsc, not {bad:?}")),
        None => Ok(words),
    }
}

/// [`extra_args`] of the environment, put before the verb of `args`.
pub fn with_extra(mut args: Vec<String>, verb: &str) -> Result<Vec<String>, String> {
    let extra = extra_args(std::env::var(ARGS_VAR).ok().as_deref())?;
    let at = args.iter().position(|x| x == verb).unwrap_or(args.len());
    for (i, flag) in extra.into_iter().enumerate() {
        args.insert(at + i, flag);
    }
    Ok(args)
}

/// One run of the tier.
pub struct Job<'a> {
    pub verb: &'a str,
    pub store_root: &'a Path,
    /// The container's own tree: podvm removes it at the end.
    pub rootfs: &'a Path,
    pub argv: Vec<String>,
    pub env: Vec<String>,
    pub workdir: String,
    pub stdin: Option<Vec<u8>>,
    /// `-v HOST:GUEST`, and the guest paths of the `:ro` ones.
    pub volumes: &'a [podvm_enter::userland::Volume],
    pub ro: &'a [String],
    /// `--read-only`: the root of the bundle is read-only.
    pub read_only: bool,
    /// The ids of the command: `--user`, or with the init of the image its
    /// `USER`, resolved against the tree (TODO/enter.md T-2280).
    pub user: (u32, u32),
    /// The supplementary groups of the command: those that the image gives
    /// the user of `user` (`initns::groups::image_groups`, T-2280).
    pub groups: Vec<u32>,
    /// `--podvm-init=image`: the sidecar of the image; the init of the
    /// image is then PID 1 of the sandbox (TODO/enter.md T-2007).
    pub init: Option<PathBuf>,
    /// The capability set of the command (PodUtils/podvm#751 ask 3): that
    /// of `--cap-add`, `--cap-drop` and `--privileged`, else docker's
    /// default. With an init the init keeps its own set.
    pub caps: podvm_enter::caps::CapSet,
    /// `--hostname`, `--ulimit` and `--security-opt` (TODO/cli.md T-2303).
    pub applied: applied::Applied,
}

/// The `runsc` of the host: [`VAR`], else `runsc` on `PATH`; `None` where
/// neither names one.
pub fn local() -> Result<Option<PathBuf>, String> {
    if let Some(p) = std::env::var_os(VAR) {
        let p = PathBuf::from(p);
        return if p.is_file() {
            Ok(Some(p))
        } else {
            Err(format!("{VAR}={} names no file", p.display()))
        };
    }
    Ok(crate::tier::which_qemu("runsc"))
}

/// The `runsc` program of the tier: [`local`], else the pinned gVisor of
/// the store of `store_root`, fetched where the store does not hold it
/// (TODO/enter.md T-2009). The answer of a process is kept: a second call
/// fetches and checks nothing.
pub fn binary(verb: &str, store_root: &Path) -> Result<PathBuf, String> {
    static FOUND: std::sync::Mutex<Option<(PathBuf, PathBuf)>> = std::sync::Mutex::new(None);
    if let Some(p) = local()? {
        return Ok(p);
    }
    let mut found = FOUND.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((root, p)) = found.as_ref()
        && root == store_root
    {
        return Ok(p.clone());
    }
    let p = pinned::ensure(verb, store_root)?;
    *found = Some((store_root.to_path_buf(), p.clone()));
    Ok(p)
}

/// Ok where this process can make a user namespace: rootless `runsc`
/// needs one. The check runs `unshare(CLONE_NEWUSER)` in a child.
pub fn user_namespaces() -> Result<(), String> {
    let r = podvm_probe::inside::checks::escalation()
        .into_iter()
        .find(|r| r.target == "unshare-user");
    match r {
        Some(r) if r.verdict == podvm_probe::inside::Verdict::Allow => Ok(()),
        Some(r) => Err(format!(
            "this host denies user namespaces (unshare(CLONE_NEWUSER): {}), and rootless \
             runsc needs one",
            r.detail
        )),
        None => Err("the check of user namespaces gave no answer".into()),
    }
}

/// `--user` as the tier takes it: `UID` or `UID:GID`, numeric.
pub fn numeric_user(user: Option<&str>) -> Result<(u32, u32), String> {
    let Some(u) = user else {
        return Ok((0, 0));
    };
    let (a, b) = u.split_once(':').unwrap_or((u, u));
    match (a.parse::<u32>(), b.parse::<u32>()) {
        (Ok(uid), Ok(gid)) => Ok((uid, gid)),
        _ => Err(format!(
            "--user {u:?}: the runsc tier takes a numeric UID or UID:GID"
        )),
    }
}

/// The OCI configuration of the bundle.
pub fn spec(job: &Job) -> serde_json::Value {
    use serde_json::json;
    let mut mounts = vec![
        json!({"destination": "/proc", "type": "proc", "source": "proc"}),
        json!({"destination": "/dev", "type": "tmpfs", "source": "tmpfs"}),
        json!({"destination": "/sys", "type": "sysfs", "source": "sysfs",
               "options": ["nosuid", "noexec", "nodev", "ro"]}),
    ];
    for v in job.volumes {
        let mode = if job.ro.iter().any(|g| g == &v.guest) {
            "ro"
        } else {
            "rw"
        };
        mounts.push(
            json!({"destination": v.guest, "type": "bind", "source": v.host,
                           "options": ["rbind", mode]}),
        );
    }
    json!({
        "ociVersion": "1.0.0",
        "process": {
            "terminal": false,
            "user": user_of(job),
            "args": job.argv,
            "env": job.env,
            "cwd": job.workdir,
            "capabilities": capabilities(job),
            "rlimits": job.applied.rlimits(),
            "noNewPrivileges": job.applied.no_new_privs,
        },
        "root": {"path": job.rootfs, "readonly": job.read_only},
        "hostname": job.applied.name(),
        "mounts": mounts,
        "linux": {"namespaces": [{"type": "pid"}, {"type": "network"}, {"type": "ipc"},
                                 {"type": "uts"}, {"type": "mount"}]},
    })
}

/// The `capabilities` of the OCI process of `job`, as docker gives them
/// (PodUtils/podvm#751 ask 3): the set in the bounding set, and in the
/// permitted and the effective sets of uid 0 only; no inheritable and no
/// ambient capability.
pub(crate) fn capabilities(job: &Job) -> serde_json::Value {
    let names = podvm_enter::caps::names_of(job.caps);
    let held = if job.user.0 == 0 {
        names.clone()
    } else {
        Vec::new()
    };
    serde_json::json!({"bounding": names, "effective": held, "permitted": held,
                       "inheritable": [], "ambient": []})
}

/// The `user` of the OCI process of `job`, with its supplementary groups
/// where it has some.
fn user_of(job: &Job) -> serde_json::Value {
    let mut u = serde_json::json!({"uid": job.user.0, "gid": job.user.1});
    if !job.groups.is_empty() {
        u["additionalGids"] = serde_json::json!(job.groups);
    }
    u
}

/// The arguments of `runsc` for one run. The network is the host's, as on
/// the other rungs of podvm; the root writes go to the container's own
/// tree (no overlay), and the tree goes at the end.
pub fn args(state: &Path, bundle: &Path, id: &str) -> Vec<String> {
    vec![
        "--rootless".into(),
        "--network=host".into(),
        "--ignore-cgroups".into(),
        format!("--platform={PLATFORM}"),
        "--overlay2=none".into(),
        format!("--root={}", state.display()),
        "run".into(),
        format!("--bundle={}", bundle.display()),
        id.into(),
    ]
}

/// The first line of `runsc --version`.
fn version(runsc: &Path) -> String {
    Command::new(runsc)
        .arg("--version")
        .output()
        .ok()
        .and_then(|o| {
            String::from_utf8_lossy(&o.stdout)
                .lines()
                .next()
                .map(str::to_string)
        })
        .unwrap_or_else(|| "-".into())
}

/// Run the job with the program `runsc` ([`binary`]); the exit code of
/// the payload, or 125.
pub fn run(job: &Job, runsc: &Path) -> i32 {
    let fail = |e: String| {
        eprintln!(
            "podvm {}: --podvm-tier=runsc: {e} (TODO/enter.md T-1729)",
            job.verb
        );
        EXIT_RUNTIME_ERROR
    };
    if let Err(e) = user_namespaces() {
        return fail(e);
    }
    let id = format!("podvm-{}", std::process::id());
    let state = job.store_root.join("runsc").join("state");
    let bundle = job.store_root.join("runsc").join(&id);
    let code = (|| {
        std::fs::create_dir_all(&state).map_err(|e| format!("{}: {e}", state.display()))?;
        std::fs::create_dir_all(&bundle).map_err(|e| format!("{}: {e}", bundle.display()))?;
        let cfg = bundle.join("config.json");
        let value = match &job.init {
            Some(sidecar) => {
                let me = std::env::current_exe().map_err(|e| format!("the path of podvm: {e}"))?;
                init::spec(job, &me, sidecar)
            }
            None => spec(job),
        };
        let text = serde_json::to_vec_pretty(&value).map_err(|e| e.to_string())?;
        std::fs::write(&cfg, text).map_err(|e| format!("{}: {e}", cfg.display()))?;
        eprintln!(
            "podvm {}: entering on the runsc tier: {} ({}) answers each system call of the \
             payload in its own kernel, rootless with platform {PLATFORM}; the network is \
             the host's, and each -v is a bind mount (TODO/enter.md T-1729)",
            job.verb,
            version(runsc),
            runsc.display()
        );
        if job.init.is_some() {
            eprintln!(
                "podvm {}: --podvm-init=image: {} of the image is PID 1 of the sandbox, with \
                 the cgroup2 tree and each uid of gVisor's kernel; the writes of the root go \
                 to an overlay that ends with the run (TODO/enter.md T-2007)",
                job.verb,
                crate::initns::INIT
            );
            return init::drive(job, runsc, &state, &bundle, &id);
        }
        let mut cmd = Command::new(runsc);
        cmd.args(with_extra(args(&state, &bundle, &id), "run")?);
        if job.stdin.is_some() {
            cmd.stdin(Stdio::piped());
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("{}: {e}", runsc.display()))?;
        if let (Some(b), Some(mut w)) = (&job.stdin, child.stdin.take()) {
            let _ = w.write_all(b);
        }
        let st = child.wait().map_err(|e| e.to_string())?;
        Ok::<i32, String>(st.code().unwrap_or(EXIT_RUNTIME_ERROR))
    })();
    // As under --rm: the state of the container and the bundle go.
    let _ = Command::new(runsc)
        .args(["--rootless", &format!("--root={}", state.display())])
        .args(["delete", "--force", &id])
        .stderr(Stdio::null())
        .status();
    let _ = std::fs::remove_dir_all(&bundle);
    match code {
        Ok(c) => c,
        Err(e) => fail(e),
    }
}

#[cfg(test)]
#[path = "runsc_tests.rs"]
mod tests;
