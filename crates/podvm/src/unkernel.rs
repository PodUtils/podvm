//! `run --podvm-tier=unkernel`: a linux/arm64 image in unkernel, a Linux
//! kernel compiled to WebAssembly that runs aarch64 code by its JIT, through
//! the OCI runtime `unkernel-oci` (`tools/unkernel-oci/`, MIT, from
//! unkernel-cross v0.2.0).
//!
//! `unkernel-oci` keeps one warm VM for each shape (memory, vCPUs) as a
//! daemon of the user, so a run after the first starts in less than one
//! second. podvm writes an OCI bundle around the container's own tree
//! (TODO/image.md T-1709) and starts `unkernel-oci run`. The VM needs no
//! KVM, no user namespace, no root and no `binfmt_misc`. Each `-v` of a
//! directory is a 9p mount of the VM; a `-v` of a file is a copy of at most
//! 2 MiB. The boundary is the WebAssembly VM in node, not hardware.
//!
//! The tier is never a fallback: the ladder does not select it, and a host
//! with no `unkernel-oci` refuses by name with exit 125.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use podvm_image::error::EXIT_RUNTIME_ERROR;

/// The variable that names the runner; else `unkernel-oci` on `PATH`.
pub const VAR: &str = "PODVM_UNKERNEL";

/// The smallest memory of a VM, in MiB: the kernel and the Alpine root of
/// the VM need it.
pub const MEM_MIN_MIB: u64 = 256;

/// The shape of a VM with no `--podvm-mem` and no `--podvm-cpus`.
pub const MEM_DEFAULT_MIB: u64 = 2048;
pub const CPUS_DEFAULT: u32 = 2;

/// The variable that keeps guest ASLR on; with no value, the VM boots with
/// it off (`norandmaps`).
pub const ASLR_VAR: &str = "PODVM_UNKERNEL_ASLR";

/// Guest ASLR of the VM for the value of [`ASLR_VAR`]: off with no value,
/// `0` or `off`; on with `1` or `on`; Err for each other value, never a
/// silent default.
///
/// Off is the default because the tier serves builds: with fixed guest
/// addresses, the shell, make, as, ld, ld.so and the shared libraries map
/// at the same addresses in each process, and the JIT of unkernel reuses
/// their translations (a C build: 6 to 40 % less time, measured, T-2120).
/// Off changes guest-virtual addresses only. The boundary (WebAssembly in
/// node) and the host's ASLR stay; the payload is root in the VM already.
pub fn aslr(value: Option<&str>) -> Result<bool, String> {
    match value {
        None | Some("" | "0" | "off") => Ok(false),
        Some("1" | "on") => Ok(true),
        Some(v) => Err(format!("{ASLR_VAR}={v:?} is not 0, off, 1 or on")),
    }
}

/// The runner: [`VAR`], else `unkernel-oci` on `PATH`.
pub fn binary() -> Result<PathBuf, String> {
    if let Some(p) = std::env::var_os(VAR) {
        let p = PathBuf::from(p);
        return if p.is_file() {
            Ok(p)
        } else {
            Err(format!("{VAR}={} names no file", p.display()))
        };
    }
    crate::tier::which_qemu("unkernel-oci").ok_or_else(|| {
        format!(
            "no unkernel-oci on PATH: put tools/unkernel-oci/bin on PATH (with its node_modules \
             and Node 24), or set {VAR} to its path"
        )
    })
}

/// The memory of the VM in MiB for `--podvm-mem` in bytes: Err below
/// [`MEM_MIN_MIB`], never a silent raise of the limit that the caller set.
pub fn mem_mib(bytes: Option<u64>) -> Result<Option<u64>, String> {
    match bytes {
        None => Ok(None),
        Some(b) if b / (1024 * 1024) < MEM_MIN_MIB => Err(format!(
            "--podvm-mem {b} bytes is below the {MEM_MIN_MIB} MiB that the unkernel VM needs"
        )),
        Some(b) => Ok(Some(b / (1024 * 1024))),
    }
}

/// A name of the run that no other run takes: the pid alone is not unique
/// across PID namespaces, so 8 random bytes go with it.
pub fn run_id() -> String {
    let mut b = [0u8; 8];
    let random = std::fs::File::open("/dev/urandom")
        .and_then(|mut f| std::io::Read::read_exact(&mut f, &mut b))
        .is_ok();
    if !random {
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default();
        b = (t as u64).to_le_bytes();
    }
    let hex: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("podvm-uk-{}-{hex}", std::process::id())
}

/// The exit code of the runner: its code, or 128 and the signal.
pub fn code_of(st: std::process::ExitStatus) -> i32 {
    use std::os::unix::process::ExitStatusExt;
    st.code()
        .or_else(|| st.signal().map(|s| 128 + s))
        .unwrap_or(EXIT_RUNTIME_ERROR)
}

/// Run the job; the exit code of the payload, or 125.
pub fn run(job: &crate::runsc::Job<'_>, mem: Option<u64>, cpus: Option<u32>) -> i32 {
    let (mem, cpus) = (mem.unwrap_or(MEM_DEFAULT_MIB), cpus.unwrap_or(CPUS_DEFAULT));
    let fail = |e: String| {
        eprintln!("podvm {}: --podvm-tier=unkernel: {e}", job.verb);
        EXIT_RUNTIME_ERROR
    };
    let bin = match binary() {
        Ok(p) => p,
        Err(e) => return fail(e),
    };
    let aslr_on = match aslr(std::env::var(ASLR_VAR).ok().as_deref()) {
        Ok(a) => a,
        Err(e) => return fail(e),
    };
    let id = run_id();
    let state = job.store_root.join("unkernel").join("state");
    let bundle = job.store_root.join("unkernel").join(&id);
    let code = (|| {
        std::fs::create_dir_all(&state).map_err(|e| format!("{}: {e}", state.display()))?;
        std::fs::create_dir_all(&bundle).map_err(|e| format!("{}: {e}", bundle.display()))?;
        let cfg = bundle.join("config.json");
        let text =
            serde_json::to_vec_pretty(&crate::runsc::spec(job)).map_err(|e| e.to_string())?;
        std::fs::write(&cfg, text).map_err(|e| format!("{}: {e}", cfg.display()))?;
        eprintln!(
            "podvm {}: entering on the unkernel tier: {} runs the linux/arm64 payload in \
             unkernel, a Linux kernel in WebAssembly in node that runs aarch64 code by its JIT, \
             in a warm VM of {} MiB and {} vCPUs that stays for the next run; no KVM, no user namespace and \
             no binfmt_misc. Each -v directory is a 9p mount and each -v file a copy; the network \
             of the VM goes out through this host; guest ASLR is {}; the boundary is the \
             WebAssembly VM, not hardware",
            job.verb,
            bin.display(),
            mem,
            cpus,
            if aslr_on {
                "on"
            } else {
                "off (PODVM_UNKERNEL_ASLR=1 keeps it on)"
            },
        );
        let mut cmd = Command::new(&bin);
        cmd.arg(format!("--root={}", state.display()))
            .arg("run")
            .arg(format!("--bundle={}", bundle.display()))
            .arg(&id);
        // The shape goes to the runner always, so the banner names the VM
        // that runs: the default of the runner depends on the host.
        // The setting of guest ASLR too: a VM of the other setting is a
        // second daemon, and the banner names the one that runs.
        cmd.env("UNKERNEL_OCI_MEM", mem.to_string())
            .env("UNKERNEL_OCI_CPUS", cpus.to_string())
            .env("UNKERNEL_OCI_ASLR", if aslr_on { "1" } else { "0" });
        if job.stdin.is_some() {
            cmd.stdin(Stdio::piped());
        }
        let mut child = cmd.spawn().map_err(|e| format!("{}: {e}", bin.display()))?;
        // A payload that ends before it reads its input closes the pipe:
        // that is no error of the run, each other failure of the write is.
        let fed = match (&job.stdin, child.stdin.take()) {
            (Some(b), Some(mut w)) => w.write_all(b).or_else(|e| match e.kind() {
                std::io::ErrorKind::BrokenPipe => Ok(()),
                _ => Err(e),
            }),
            _ => Ok(()),
        };
        let st = child.wait().map_err(|e| e.to_string())?;
        fed.map_err(|e| format!("the input of the payload: {e}"))?;
        Ok::<i32, String>(code_of(st))
    })();
    // As under --rm: the state of the container and the bundle go. The
    // runner has ended, so its state is a directory with no process: podvm
    // removes it, with no second start of node (`delete` costs 0.2 s).
    let _ = std::fs::remove_dir_all(state.join(&id));
    let _ = std::fs::remove_dir_all(&bundle);
    match code {
        Ok(c) => c,
        Err(e) => fail(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_memory_is_mib_with_a_floor_and_the_id_is_unique() {
        assert_eq!(mem_mib(None), Ok(None));
        assert_eq!(mem_mib(Some(2 << 30)), Ok(Some(2048)));
        assert!(mem_mib(Some(100 << 20)).unwrap_err().contains("256 MiB"));
        let (a, b) = (run_id(), run_id());
        assert_ne!(a, b);
        assert!(a.starts_with(&format!("podvm-uk-{}-", std::process::id())));
        let st = |raw: i32| std::os::unix::process::ExitStatusExt::from_raw(raw);
        assert_eq!(code_of(st(7 << 8)), 7);
        assert_eq!(code_of(st(9)), 137);
    }

    #[test]
    fn guest_aslr_is_off_by_default_and_a_bad_value_is_refused() {
        for (value, want) in [
            (None, Ok(false)),
            (Some(""), Ok(false)),
            (Some("0"), Ok(false)),
            (Some("off"), Ok(false)),
            (Some("1"), Ok(true)),
            (Some("on"), Ok(true)),
        ] {
            assert_eq!(aslr(value), want, "{value:?}");
        }
        for bad in ["yes", "2", "ON", " 1"] {
            let e = aslr(Some(bad)).unwrap_err();
            assert!(
                e.contains(ASLR_VAR) && e.contains("not 0, off, 1 or on"),
                "{e}"
            );
        }
    }
}
