//! The qemu-user of a foreign image in the record (TODO/enter.md T-2118):
//! `Plan::qemu` of pod-enter (podcrates `v0.88.0`), which registers it in
//! the `binfmt_misc` instance of the user namespace of the namespace rung.
//!
//! `run` decides the step (`run/foreign.rs` of podvm) and puts
//! `PODVM_QEMU=OCI:PATH` in the env of the record, as `PODVM_BINDS`
//! carries the volumes. The launcher of `run -d` and `start`, and a
//! foreground run of a caller that is not in podvm's own user namespace,
//! read it into `Plan::qemu` and drop it from the env of the payload.
//! `exec` drops it: a join of the run registers nothing, as the instance
//! of the run holds the registration.
//!
//! Two steps of [`fit`] keep the registration until podcrates fixes the
//! rung (TODO/enter.md T-2219):
//!
//! * The kernel removes each entry of a `binfmt_misc` instance when its
//!   last mount goes. pod-enter mounts the instance on the host's
//!   `/proc/sys/fs/binfmt_misc` before the pivot, and the detach of the old
//!   root then ends it: each exec of the payload gave `ENOEXEC`. A
//!   read-only bind of the instance at [`KEEP`] in the tree holds it.
//! * For a host root, pod-enter maps the identity in the user namespace of
//!   the rung, and a fork of its child writes the nested maps; that fork
//!   closes the descriptors of `pod-hostprobe`'s shed list again, which the
//!   child reused, and the payload did not run (`EBADF`, `EIO`). The ids
//!   `0:0` give the map of one id, with no fork: a file of another owner of
//!   the image shows as 65534.

use std::path::{Path, PathBuf};

use podvm_enter::{binfmt, Plan, Qemu, VolumeBind};

/// The variable of the record.
pub const VAR: &str = "PODVM_QEMU";

/// The entry of [`VAR`] for `interpreter` of the architecture `oci`, or
/// `None` where the path is not absolute UTF-8 with no NUL.
pub fn entry(oci: &str, interpreter: &Path) -> Option<String> {
    let p = interpreter.to_str()?;
    (interpreter.is_absolute() && !p.contains('\0')).then(|| format!("{VAR}={oci}:{p}"))
}

/// The guest path of the read-only bind of the `binfmt_misc` instance of
/// the run.
pub const KEEP: &str = "/.podvm-binfmt";

unsafe extern "C" {
    fn geteuid() -> u32;
}

/// The steps of a plan with a qemu (see the head of this file): the bind
/// at [`KEEP`], and the ids `0:0` for a host root ([`host_root`]) with no
/// ids of the plan. A plan with no qemu stays as it is.
pub fn fit(plan: &mut Plan) {
    if plan.qemu.is_none() {
        return;
    }
    if !plan.volumes.iter().any(|v| v.guest == KEEP) {
        plan.volumes.push(VolumeBind {
            host: binfmt::BINFMT_DIR.to_string(),
            guest: KEEP.to_string(),
            read_only: true,
            host_base: None,
            overlay: None,
        });
    }
    if plan.userns_ids.is_none() && host_root() {
        plan.userns_ids = Some((0, 0));
    }
}

/// True for uid 0 of the initial user namespace. TODO/probe.md T-1911: the
/// launcher in a user namespace with the subordinate range is uid 0 too,
/// and pod-enter writes the identity of each line of its maps through the
/// parent there, with no fork: such a launcher keeps the plan's ids.
fn host_root() -> bool {
    let map = std::fs::read_to_string("/proc/self/uid_map").ok();
    // SAFETY: geteuid cannot fail.
    is_host_root(unsafe { geteuid() }, map.as_deref())
}

/// [`host_root`] of the effective uid `euid` and the text of `uid_map`. A
/// map that cannot be read is no host root: the fit then leaves the ids.
fn is_host_root(euid: u32, uid_map: Option<&str>) -> bool {
    euid == 0 && uid_map.is_some_and(pod_hostprobe::userns::is_initial_map)
}

/// The qemu of a value of [`VAR`]: an OCI name of the shared table, a
/// colon, and an absolute path.
fn parse(value: &str) -> Result<Qemu, String> {
    let bad = |why: &str| Err(format!("{VAR}={value:?} of the record: {why}"));
    let Some((oci, path)) = value.split_once(':') else {
        return bad("it has no colon between the architecture and the path");
    };
    let Some(arch) = binfmt::by_name(oci) else {
        return bad("podvm knows no qemu-user for this architecture");
    };
    let interpreter = PathBuf::from(path);
    if !interpreter.is_absolute() {
        return bad("the path is not absolute");
    }
    Ok(Qemu {
        arch: *arch,
        interpreter,
    })
}

/// The qemu of the first [`VAR`] of `env`, with each [`VAR`] removed, so
/// that the payload does not see it. Err names a value that does not
/// parse: the run does not start with no interpreter.
pub fn take<S: AsRef<std::ffi::OsStr>>(env: &mut Vec<S>) -> Result<Option<Qemu>, String> {
    let got = podvm_enter::envvar::first(env, VAR).map(parse).transpose();
    podvm_enter::envvar::remove(env, VAR);
    got
}

#[cfg(test)]
mod tests {
    use super::*;

    /// TODO/probe.md T-1911: one rule for each row: only uid 0 of the
    /// initial user namespace is a host root; uid 0 of a namespace with the
    /// subordinate range (the launcher of T-1911) and of one id is not, and
    /// a map that cannot be read is not.
    #[test]
    fn only_uid_0_of_the_initial_namespace_is_a_host_root() {
        let rows: [(u32, Option<&str>, bool); 6] = [
            (0, Some("         0          0 4294967295\n"), true),
            (0, Some("0 1000 1\n1 100000 65536\n"), false),
            (0, Some("0 1000 1\n"), false),
            (0, None, false),
            (1000, Some("0 0 4294967295\n"), false),
            (1000, None, false),
        ];
        for (euid, map, want) in rows {
            assert_eq!(is_host_root(euid, map), want, "{euid} {map:?}");
        }
    }

    /// One table: each value of the record gives its qemu or one line that
    /// names it, and each entry of `entry` reads back as its qemu.
    #[test]
    fn each_value_of_the_record_parses_or_is_refused_by_name() {
        for (value, want) in [
            (
                "riscv64:/s/tools/qemu-riscv64",
                Ok(("riscv64", "/s/tools/qemu-riscv64")),
            ),
            (
                "aarch64:/usr/bin/qemu-aarch64-static",
                Ok(("arm64", "/usr/bin/qemu-aarch64-static")),
            ),
            ("ppc64:/q:with:colons", Ok(("ppc64", "/q:with:colons"))),
            ("riscv64", Err("no colon")),
            ("mips:/q", Err("no qemu-user")),
            ("s390x:q", Err("not absolute")),
            (":/q", Err("no qemu-user")),
        ] {
            let mut env = vec![
                "A=1".to_string(),
                format!("{VAR}={value}"),
                format!("{VAR}=arm64:/x"),
            ];
            let got = take(&mut env);
            assert_eq!(env, vec!["A=1".to_string()], "{value}");
            match (got, want) {
                (Ok(Some(q)), Ok((oci, path))) => {
                    assert_eq!((q.arch.oci, q.interpreter.to_str().unwrap()), (oci, path));
                }
                (Err(e), Err(word)) => assert!(e.contains(word) && e.contains(VAR), "{e}"),
                (got, want) => panic!("{value}: {got:?} against {want:?}"),
            }
        }
        let mut none = vec!["A=1".to_string()];
        assert_eq!(take(&mut none), Ok(None));
        let e = entry("loong64", Path::new("/s/qemu-loongarch64")).unwrap();
        let mut env = vec![e];
        let q = take(&mut env).unwrap().unwrap();
        assert_eq!(q.arch.qemu, "loongarch64");
        assert_eq!(entry("riscv64", Path::new("rel/q")), None);
    }
}
