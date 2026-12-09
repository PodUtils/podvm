//! TODO/machine.md T-2284: which QEMU a tier runs. One rule for the Linux
//! machine tier, the Windows machine tier, the PVM firmware search and
//! `podvm doctor`, so that they cannot disagree.
//!
//! The order is `PODVM_QEMU`, then the store copy (the QEMU of podos, the
//! ruling "Ownership of the distribution", 2026-12-03), then PATH. PATH
//! wins only where the store cannot give a program (the fetch fails, or
//! the architecture has no pin); the caller then prints one line that
//! names the choice ([`Choice::notice`]).

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// Where a program came from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    Variable,
    Store,
    Path,
}

/// The program that a tier runs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Choice {
    pub program: PathBuf,
    pub source: Source,
}

impl Choice {
    /// One line that names a PATH choice, `None` for the other two.
    pub(crate) fn notice(&self, verb: &str, why: &str) -> Option<String> {
        (self.source == Source::Path).then(|| {
            format!(
                "podvm {verb}: the store copy of QEMU gives no program ({why}); podvm uses \
                 {} from PATH (TODO/machine.md T-2284)",
                self.program.display()
            )
        })
    }
}

/// What the host gives: the variable, the root of the store copy and the
/// program of that name on PATH.
pub(crate) struct Host {
    pub var: Option<OsString>,
    pub root: PathBuf,
    pub path: Option<PathBuf>,
}

impl Host {
    /// The host of this process, for the program `name` and its variable.
    pub(crate) fn here(var: &str, name: &str) -> Host {
        Host {
            var: std::env::var_os(var).filter(|v| !v.is_empty()),
            root: podvm_windows::tools::root(),
            path: crate::tier::which_qemu(name),
        }
    }
}

/// The choice by the order of the module. `store` runs only where the
/// variable is not set; it gives the store program or the cause. `Err`
/// is the cause where no source gives a program.
pub(crate) fn pick<E>(
    var: Option<OsString>,
    store: impl FnOnce() -> Result<PathBuf, E>,
    path: Option<PathBuf>,
) -> Result<Choice, E> {
    if let Some(v) = var {
        return Ok(Choice {
            program: PathBuf::from(v),
            source: Source::Variable,
        });
    }
    match store() {
        Ok(program) => Ok(Choice {
            program,
            source: Source::Store,
        }),
        Err(e) => path
            .map(|program| Choice {
                program,
                source: Source::Path,
            })
            .ok_or(e),
    }
}

/// The choice with no fetch: the store program where it is a file. `None`
/// where no source has one.
pub(crate) fn look(host: &Host, name: &str) -> Option<Choice> {
    pick(
        host.var.clone(),
        || {
            let p = podvm_windows::tools::bin(&host.root, name);
            if p.is_file() {
                Ok(p)
            } else {
                Err(())
            }
        },
        host.path.clone(),
    )
    .ok()
}

/// The data directory of the emulator `program`: `PODVM_QEMU_SHARE`, the
/// share of the store for a store program, the `../share/qemu` of the
/// program where it is there, else `/usr/share/qemu`.
pub(crate) fn share_of(program: &Path) -> PathBuf {
    share_in(
        std::env::var_os("PODVM_QEMU_SHARE").map(PathBuf::from),
        &podvm_windows::tools::root(),
        program,
    )
}

fn share_in(var: Option<PathBuf>, root: &Path, program: &Path) -> PathBuf {
    if let Some(v) = var {
        return v;
    }
    if program.starts_with(root) {
        return podvm_windows::tools::share(root);
    }
    if let Some(bin) = program.parent() {
        let own = bin.join("../share/qemu");
        if own.is_dir() {
            return own;
        }
    }
    PathBuf::from("/usr/share/qemu")
}

#[cfg(test)]
mod tests {
    use super::*;

    const X: &str = "qemu-system-x86_64";

    /// A new directory with a part of the clock in its name.
    /// A directory of a test that goes at the end of the test, also after a
    /// failure (TODO/gate.md T-1859: a test leaves no directory in the
    /// temporary directory).
    struct Scratch(PathBuf);

    impl std::ops::Deref for Scratch {
        type Target = PathBuf;
        fn deref(&self) -> &PathBuf {
            &self.0
        }
    }

    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn scratch(name: &str) -> Scratch {
        let d = std::env::temp_dir().join(format!(
            "podvm-qemu-choice-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        std::fs::create_dir_all(&d).unwrap();
        Scratch(d)
    }

    fn host(var: Option<&str>, root: &Path, path: Option<&str>) -> Host {
        Host {
            var: var.map(OsString::from),
            root: root.to_path_buf(),
            path: path.map(PathBuf::from),
        }
    }

    /// T-2284: one rule for each caller. The variable wins, then the store,
    /// then PATH where the store gives nothing, then the refusal. A caller
    /// that reads PATH first fails the rows with a store.
    #[test]
    fn the_choice_follows_one_order_for_each_caller() {
        let d = scratch("order");
        let store_bin = podvm_windows::tools::bin(&d, X);
        std::fs::create_dir_all(store_bin.parent().unwrap()).unwrap();
        std::fs::write(&store_bin, b"").unwrap();
        let empty = scratch("empty");
        let on_path = Some("/usr/bin/qemu-system-x86_64");
        let on_path_text = "/usr/bin/qemu-system-x86_64";
        let var = Some("/opt/qemu/bin/qemu-system-x86_64");
        let src = |c: Option<Choice>| c.map(|c| (c.source, c.program));
        let var_text = "/opt/qemu/bin/qemu-system-x86_64";
        let variable = (Source::Variable, PathBuf::from(var_text));
        let store = (Source::Store, store_bin.clone());
        let path = (Source::Path, PathBuf::from(on_path_text));
        // (variable, store there, PATH there, the answer of each caller)
        let table = [
            (var, true, on_path, Some(variable.clone())),
            (None, true, on_path, Some(store.clone())),
            (None, false, on_path, Some(path.clone())),
            (None, false, None, None),
        ];
        for (v, has_store, p, want) in table {
            let root = if has_store { &d } else { &empty };
            let h = host(v, root, p);
            // The callers that do not fetch: doctor and the Windows plan.
            assert_eq!(src(look(&h, X)), want, "look {v:?} {has_store} {p:?}");
            // The callers that fetch: the Linux machine tier (Linux guest
            // and `machine ssh`) and `provide` of Windows. The fetch gives
            // the store program or its cause.
            let fetched = pick(
                h.var.clone(),
                || {
                    if has_store {
                        Ok(store_bin.clone())
                    } else {
                        Err("no network")
                    }
                },
                h.path.clone(),
            );
            let got = fetched.ok().map(|c| (c.source, c.program));
            assert_eq!(got, want, "pick {v:?} {has_store} {p:?}");
        }
        let _ = std::fs::remove_dir_all(&d);
        let _ = std::fs::remove_dir_all(&empty);
    }

    /// T-2284: the variable stops the fetch, and the PATH choice has a line.
    #[test]
    fn the_variable_skips_the_store_and_a_path_choice_has_a_line() {
        let c = pick::<()>(
            Some("/x/q".into()),
            || panic!("the store runs with the variable set"),
            None,
        )
        .unwrap();
        assert_eq!(c.source, Source::Variable);
        assert!(c.notice("run", "no network").is_none());
        let p = Choice {
            program: "/usr/bin/q".into(),
            source: Source::Path,
        };
        let line = p.notice("run", "no network").unwrap();
        assert!(
            line.contains("/usr/bin/q") && line.contains("no network"),
            "{line}"
        );
    }

    /// T-2284: the data directory follows the program.
    #[test]
    fn the_share_follows_the_program() {
        let root = Path::new("/store/qemu");
        let share = |v: Option<&str>, p: &str| share_in(v.map(PathBuf::from), root, Path::new(p));
        assert_eq!(share(Some("/s"), "/store/qemu/bin/q"), PathBuf::from("/s"));
        assert_eq!(
            share(None, "/store/qemu/bin/q"),
            podvm_windows::tools::share(root)
        );
        assert_eq!(
            share(None, "/nowhere/bin/q"),
            PathBuf::from("/usr/share/qemu")
        );
        let d = scratch("share");
        std::fs::create_dir_all(d.join("bin")).unwrap();
        std::fs::create_dir_all(d.join("share/qemu")).unwrap();
        let own = d.join("bin/q");
        assert_eq!(
            share(None, own.to_str().unwrap()),
            d.join("bin/../share/qemu")
        );
        let _ = std::fs::remove_dir_all(&d);
    }
}
