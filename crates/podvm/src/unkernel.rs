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
//! The kernel is the pinned bundle of a podos release ([`bundle`]), which
//! podvm fetches into its store at the first run, unless
//! `UNKERNEL_KERNEL_WASM` names a kernel. The runner runs on the static
//! Node.js of a release of static-pkgs ([`node`]), which podvm fetches the
//! same way, unless `UNKERNEL_NODE` names a node. The VM boots with
//! `kw.cache=build` ([`kwcache`]).
//!
//! A signal to podvm (SIGTERM, SIGHUP, SIGINT and SIGQUIT of `kill`, the
//! user signals) goes to the runner, which sends it to the payload in the
//! VM; the exit code is the payload's, or 128 and its signal.
//!
//! The tier is never a fallback: the ladder does not select it, and a host
//! with no `unkernel-oci` refuses by name with exit 125.

use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

use podvm_image::error::EXIT_RUNTIME_ERROR;

pub mod bundle;
pub mod node;
pub mod tmp;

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

/// The variable that sets the cache sizes of kwemu, the JIT of the guest;
/// with no value, the VM boots with `kw.cache=build`.
pub const KWCACHE_VAR: &str = "PODVM_UNKERNEL_KWCACHE";

/// The variable of the runner that names the kernel; where it is set, podvm
/// fetches no bundle and gives the runner none.
pub const KERNEL_VAR: &str = "UNKERNEL_KERNEL_WASM";

/// The value of `kw.cache=` for the value of [`KWCACHE_VAR`]: `build` with
/// no value, `1`, `on` or `build`; `big` with `big`; none (the kernel's
/// default sizes) with `0` or `off`; Err for each other value, never a
/// silent default.
///
/// `build` is the default because the tier serves builds: 16 MiB of block
/// table and op arena for each vCPU keep a compiler's hot code compiled (an
/// xz 5.8.4 configure and make: 650 s to 511 s, measured, T-2120). A kernel
/// of ABI 4 or older ignores the parameter.
pub fn kwcache(value: Option<&str>) -> Result<Option<&'static str>, String> {
    match value {
        None | Some("" | "1" | "on" | "build") => Ok(Some("build")),
        Some("big") => Ok(Some("big")),
        Some("0" | "off") => Ok(None),
        Some(v) => Err(format!(
            "{KWCACHE_VAR}={v:?} is not 0, off, 1, on, build or big"
        )),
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
            "no unkernel-oci on PATH: put tools/unkernel-oci/bin on PATH (with its node_modules), \
             or set {VAR} to its path"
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

/// Run the job; the exit code of the payload, or 125. `tmpfs` holds the
/// guest paths of the user's `--tmpfs` ([`tmp::plan`]).
pub fn run(
    job: &crate::runsc::Job<'_>,
    tmpfs: &[String],
    mem: Option<u64>,
    cpus: Option<u32>,
) -> i32 {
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
    let kw = match kwcache(std::env::var(KWCACHE_VAR).ok().as_deref()) {
        Ok(k) => k,
        Err(e) => return fail(e),
    };
    // The kernel bundle of podos, unless the caller names a kernel.
    let kernel = if std::env::var_os(KERNEL_VAR).is_some() {
        None
    } else {
        match bundle::ensure(job.store_root, job.verb) {
            Ok(d) => Some(d),
            Err(e) => return fail(format!("the kernel bundle of podos: {e}")),
        }
    };
    // The static Node.js of static-pkgs, unless the caller names a node.
    let node = if std::env::var_os(node::VAR).is_some() {
        None
    } else {
        match node::ensure(job.store_root, job.verb) {
            Ok(p) => Some(p),
            Err(e) => return fail(format!("the static Node.js of static-pkgs: {e}")),
        }
    };
    // A tmpfs on /tmp where the user and the image leave it free: the 9p
    // root of the VM makes no FIFO and no socket node (T-2256).
    let tmp_plan = tmp::plan(
        job.volumes.iter().map(|v| v.guest.as_str()),
        tmpfs.iter().map(String::as_str),
        job.read_only,
        &tmp::image_tmp(job.rootfs),
    );
    if let tmp::Plan::Keep(line) = &tmp_plan {
        eprintln!("podvm {}: --podvm-tier=unkernel: {line}", job.verb);
    }
    let id = run_id();
    let state = job.store_root.join("unkernel").join("state");
    let bundle = job.store_root.join("unkernel").join(&id);
    let code = (|| {
        std::fs::create_dir_all(&state).map_err(|e| format!("{}: {e}", state.display()))?;
        std::fs::create_dir_all(&bundle).map_err(|e| format!("{}: {e}", bundle.display()))?;
        let cfg = bundle.join("config.json");
        let mut spec = crate::runsc::spec(job);
        if tmp_plan == tmp::Plan::Tmpfs {
            spec["mounts"]
                .as_array_mut()
                .ok_or("the OCI spec has no list of mounts")?
                .push(tmp::mount());
        }
        let text = serde_json::to_vec_pretty(&spec).map_err(|e| e.to_string())?;
        std::fs::write(&cfg, text).map_err(|e| format!("{}: {e}", cfg.display()))?;
        eprintln!(
            "podvm {}: entering on the unkernel tier: {} runs the linux/arm64 payload in \
             unkernel, a Linux kernel in WebAssembly in node that runs aarch64 code by its JIT, \
             in a warm VM of {} MiB and {} vCPUs that stays for the next run; no KVM, no user namespace and \
             no binfmt_misc. Each -v directory is a 9p mount and each -v file a copy; the root is {}; /tmp is {}; the network \
             of the VM goes out through this host; node is {}; the kernel is {}; guest ASLR is \
             {}; the JIT has {}; the boundary is the WebAssembly VM, not hardware",
            job.verb,
            bin.display(),
            mem,
            cpus,
            if job.read_only {
                "read-only (--read-only)"
            } else {
                "writable"
            },
            match &tmp_plan {
                tmp::Plan::Tmpfs => "a tmpfs of the VM",
                tmp::Plan::User => "the one of -v, --tmpfs or --read-only",
                tmp::Plan::Keep(_) => "the image's own on 9p",
            },
            match &node {
                Some(_) => format!(
                    "the static Node.js {} of static-pkgs",
                    node::version().unwrap_or("-")
                ),
                None => format!("the one of {}", node::VAR),
            },
            match kernel {
                Some(_) => format!(
                    "the pinned bundle of podos {} (ABI {})",
                    bundle::release(),
                    bundle::abi().map_or_else(|| "-".to_string(), |a| a.to_string())
                ),
                None => format!("the one of {KERNEL_VAR}"),
            },
            if aslr_on {
                "on"
            } else {
                "off (PODVM_UNKERNEL_ASLR=1 keeps it on)"
            },
            match kw {
                Some(k) => format!("kw.cache={k} ({KWCACHE_VAR}=0 keeps the default caches)"),
                None => "the default caches of the kernel".to_string(),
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
            .env("UNKERNEL_OCI_ASLR", if aslr_on { "1" } else { "0" })
            .env("UNKERNEL_OCI_KWCACHE", kw.unwrap_or("0"));
        if let Some(b) = &kernel {
            cmd.env(KERNEL_VAR, &b.kernel)
                .env("UNKERNEL_OCI_DISTRO", &b.alpine);
        }
        if let Some(n) = &node {
            cmd.env(node::VAR, n);
        }
        if job.stdin.is_some() {
            cmd.stdin(Stdio::piped());
        }
        let mut child = cmd.spawn().map_err(|e| format!("{}: {e}", bin.display()))?;
        // A thread feeds the input, so that the wait below relays each
        // signal from the start; a payload that ends before it reads its
        // input closes the pipe: that is no error of the run, each other
        // failure of the write is.
        let feeder = match (job.stdin.clone(), child.stdin.take()) {
            (Some(b), Some(mut w)) => Some(std::thread::spawn(move || {
                w.write_all(&b).or_else(|e| match e.kind() {
                    std::io::ErrorKind::BrokenPipe => Ok(()),
                    _ => Err(e),
                })
            })),
            _ => None,
        };
        // The runner's code, or 128 and its signal; each shutdown signal
        // to podvm goes to the runner, which sends it to the payload.
        let pid = i32::try_from(child.id()).map_err(|e| e.to_string())?;
        let code = crate::userns::sigrelay::wait_relaying(pid);
        if let Some(f) = feeder {
            f.join()
                .map_err(|_| "the input of the payload: the writer stopped".to_string())?
                .map_err(|e| format!("the input of the payload: {e}"))?;
        }
        Ok::<i32, String>(code)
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
    }

    #[test]
    fn kw_cache_is_build_by_default_and_a_bad_value_is_refused() {
        for (value, want) in [
            (None, Ok(Some("build"))),
            (Some(""), Ok(Some("build"))),
            (Some("1"), Ok(Some("build"))),
            (Some("on"), Ok(Some("build"))),
            (Some("build"), Ok(Some("build"))),
            (Some("big"), Ok(Some("big"))),
            (Some("0"), Ok(None)),
            (Some("off"), Ok(None)),
        ] {
            assert_eq!(kwcache(value), want, "{value:?}");
        }
        for bad in ["yes", "2", "BUILD", " build", "default", "15,896,256"] {
            let e = kwcache(Some(bad)).unwrap_err();
            assert!(e.contains(KWCACHE_VAR) && e.contains("not 0, off"), "{e}");
        }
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
