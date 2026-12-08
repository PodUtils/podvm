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
//! pod-enter holds the instance after the pivot: it mounts the instance
//! read-only on `/proc/sys/fs/binfmt_misc` of the tree (`ns_binfmt::hold`,
//! podcrates `v0.90.0`), and a tree with no proc stops the payload with
//! one line. For a host root, a fork of the child writes the nested maps,
//! and that fork keeps the descriptors of the child (podcrates T-2321).
//! podvm adds no bind and no ids to the plan (TODO/enter.md T-2219).

use std::path::{Path, PathBuf};

use podvm_enter::{binfmt, Qemu};

/// The variable of the record.
pub const VAR: &str = "PODVM_QEMU";

/// The entry of [`VAR`] for `interpreter` of the architecture `oci`, or
/// `None` where the path is not absolute UTF-8 with no NUL.
pub fn entry(oci: &str, interpreter: &Path) -> Option<String> {
    let p = interpreter.to_str()?;
    (interpreter.is_absolute() && !p.contains('\0')).then(|| format!("{VAR}={oci}:{p}"))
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
