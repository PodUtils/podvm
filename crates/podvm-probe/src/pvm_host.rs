//! TODO/machine.md T-2112: the route of the kernel of `--podvm-tier=pvm`
//! that the caller names.
//!
//! The pvm tier boots a PVM host kernel under QEMU TCG and loads `kvm` and
//! `kvm_pvm` (with `irqbypass` where `modules.dep` names it) in the guest.
//! The payload then has a `/dev/kvm` of `kvm_pvm` on a host with no
//! `/dev/kvm`. The caller names the kernel with [`KERNEL_VAR`] and the
//! modules with [`MODULES_VAR`]; an image can carry both instead. The probe
//! sees no image, so this module answers for the variables only.
//!
//! ⛔ The probe boots nothing. A run of the tier is a guest of TCG, so its
//! grade is `emulated_vm` (`crate::kvm::grade`); the `kvm_pvm` of the
//! guest is a fact of a boot, never of this route.
//!
//! Note: a probe of the host belongs in `pod-hostprobe` (AGENTS.md, 2a),
//! as `crate::kvm` says; this module waits for the same COORD issue.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The file of the PVM host kernel (a bzImage).
pub const KERNEL_VAR: &str = "PODVM_PVM_KERNEL";
/// The directory of its modules: the directory of one release (with
/// `modules.dep`), or a root that holds one `lib/modules/RELEASE`.
pub const MODULES_VAR: &str = "PODVM_PVM_MODULES";

/// The one line that names both variables and the kernels of podos.
pub const REFUSAL: &str = "the pvm tier needs a PVM host kernel and its kvm_pvm module: set \
     PODVM_PVM_KERNEL and PODVM_PVM_MODULES (the linux-image-*-podos-pvm package of a \
     PodUtils/podos kernels release has both), or use an image that carries them";

/// The route of the two variables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Route {
    /// The kernel file and the directory of one release of modules.
    Ready { kernel: PathBuf, tree: PathBuf },
    /// Neither variable is set: the image is the route.
    Unset,
    /// A variable is set, and the route is not complete: why.
    Incomplete(String),
}

/// The route of this process.
pub fn route() -> Route {
    route_of(std::env::var_os(KERNEL_VAR), std::env::var_os(MODULES_VAR))
}

/// The route of the two values (`None`: the variable is not set).
pub fn route_of(kernel: Option<OsString>, modules: Option<OsString>) -> Route {
    let (k, m) = match (kernel, modules) {
        (None, None) => return Route::Unset,
        (Some(_), None) => return Route::Incomplete(format!("{MODULES_VAR} is not set")),
        (None, Some(_)) => return Route::Incomplete(format!("{KERNEL_VAR} is not set")),
        (Some(k), Some(m)) => (PathBuf::from(k), PathBuf::from(m)),
    };
    if !k.is_file() {
        return Route::Incomplete(format!("{KERNEL_VAR} {} is not a file", k.display()));
    }
    match tree(&m) {
        Ok(tree) => Route::Ready { kernel: k, tree },
        Err(why) => Route::Incomplete(format!("{MODULES_VAR}: {why}")),
    }
}

/// The directory of one release under `dir`: `dir` itself where it holds
/// `modules.dep`, else the one `dir/RELEASE` or `dir/lib/modules/RELEASE`
/// that holds one. Two releases need a choice, and none is a refusal.
pub fn tree(dir: &Path) -> Result<PathBuf, String> {
    if !dir.is_dir() {
        return Err(format!("{} is not a directory", dir.display()));
    }
    if dir.join("modules.dep").is_file() {
        return Ok(dir.to_path_buf());
    }
    let mut found = Vec::new();
    for d in [dir.to_path_buf(), dir.join("lib/modules")] {
        let Ok(rd) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in rd.flatten() {
            let p = e.path();
            if e.file_type().is_ok_and(|t| t.is_dir()) && p.join("modules.dep").is_file() {
                found.push(p);
            }
        }
    }
    found.sort();
    match found.len() {
        1 => Ok(found.remove(0)),
        0 => Err(format!(
            "{} holds no modules.dep, in itself, in a release directory or in \
             lib/modules/RELEASE",
            dir.display()
        )),
        n => Err(format!(
            "{} holds {n} module trees ({}): name the directory of one release",
            dir.display(),
            found
                .iter()
                .map(|p| p.display().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        )),
    }
}

/// The line of `podvm probe` about the tier.
pub fn line(r: &Route) -> String {
    match r {
        Route::Ready { kernel, tree } => format!(
            "pvm: the kernel {} and the modules {} are named; a run is a guest of TCG (grade \
             emulated_vm), and only its boot shows a /dev/kvm of kvm_pvm",
            kernel.display(),
            tree.display()
        ),
        Route::Unset => format!("pvm: no route of the variables: {REFUSAL}"),
        Route::Incomplete(why) => format!("pvm: refused: {why}; {REFUSAL}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One table for the two variables: each shape of the modules
    /// directory, and the refusal of each incomplete route.
    #[test]
    fn the_route_takes_one_release_and_refuses_the_rest() {
        let base = std::env::temp_dir().join(format!(
            "podvm-pvm-host-{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&base).unwrap();
        let k = base.join("vmlinuz");
        std::fs::write(&k, b"k").unwrap();
        let rel = |root: &Path, r: &str| {
            let d = root.join(r);
            std::fs::create_dir_all(&d).unwrap();
            std::fs::write(d.join("modules.dep"), b"").unwrap();
            d
        };
        let direct = rel(&base, "direct");
        let deb = base.join("deb");
        let deb_rel = rel(&deb, "lib/modules/7.3.6-podos-pvm");
        let two = base.join("two");
        rel(&two, "a");
        rel(&two, "b");
        let empty = base.join("empty");
        std::fs::create_dir_all(&empty).unwrap();
        let s = |p: &Path| Some(p.as_os_str().to_os_string());
        type Case<'a> = (Option<OsString>, Option<OsString>, Result<PathBuf, &'a str>);
        let cases: Vec<Case> = vec![
            (None, None, Err("unset")),
            (s(&k), None, Err("PODVM_PVM_MODULES is not set")),
            (None, s(&direct), Err("PODVM_PVM_KERNEL is not set")),
            (s(&base.join("none")), s(&direct), Err("is not a file")),
            (s(&k), s(&direct), Ok(direct.clone())),
            (s(&k), s(&deb), Ok(deb_rel.clone())),
            (s(&k), s(&two), Err("2 module trees")),
            (s(&k), s(&empty), Err("no modules.dep")),
            (s(&k), s(&base.join("none")), Err("not a directory")),
        ];
        for (i, (kv, mv, want)) in cases.into_iter().enumerate() {
            let got = route_of(kv, mv);
            match (want, &got) {
                (Ok(t), Route::Ready { kernel, tree }) => {
                    assert_eq!((kernel, tree), (&k, &t), "case {i}");
                    assert!(line(&got).contains("emulated_vm"), "case {i}");
                }
                (Err("unset"), Route::Unset) => {
                    assert!(line(&got).contains(REFUSAL), "case {i}")
                }
                (Err(w), Route::Incomplete(why)) => {
                    assert!(why.contains(w), "case {i}: {why}");
                    assert!(line(&got).contains(REFUSAL), "case {i}");
                }
                (w, g) => panic!("case {i}: want {w:?}, got {g:?}"),
            }
        }
        let _ = std::fs::remove_dir_all(&base);
    }
}
