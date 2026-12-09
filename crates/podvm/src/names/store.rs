//! PodUtils/podrunner#168 (TODO/cli.md T-1913): `--store DIR`, the store
//! of each verb, with the meaning of `PODVM_STORE`. It stands before the
//! verb (`podvm --store DIR images`) or right after it (`podvm images
//! --store DIR`); a word further on belongs to the verb or the payload,
//! and stays.

/// TODO/cli.md T-2289: `--store` gave the store of this process (it sets
/// `PODVM_STORE`, so the variable alone cannot tell the two apart).
static FROM_FLAG: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// The word for `system info '{{.StoreSource}}'`: `--store`, `env`, `xdg`
/// or `home`.
pub fn source() -> &'static str {
    if FROM_FLAG.load(std::sync::atomic::Ordering::Relaxed) {
        "--store"
    } else {
        podvm_image::Store::source_from(&|k| std::env::var_os(k))
    }
}

/// Take `--store DIR` (or `--store=DIR`) out of `argv` and set
/// `PODVM_STORE` to DIR. A `--store` with no value is a flag error.
///
/// ⛔ Call it first in `main`, with one thread (it sets a variable of the
/// process).
pub fn take(mut argv: Vec<String>) -> Vec<String> {
    for at in [1usize, 2] {
        let Some(word) = argv.get(at).cloned() else {
            break;
        };
        let value = if word == "--store" {
            if argv.len() <= at + 1 || argv[at + 1].is_empty() {
                eprintln!("podvm: --store takes a directory (TODO/cli.md T-1913)");
                std::process::exit(podvm_image::error::EXIT_FLAG_ERROR);
            }
            let v = argv.remove(at + 1);
            argv.remove(at);
            v
        } else if let Some(v) = word.strip_prefix("--store=") {
            let v = v.to_string();
            argv.remove(at);
            v
        } else {
            continue;
        };
        if super::bytes::word("", &value, super::bytes::Class::Podvm).is_err() {
            std::process::exit(podvm_image::error::EXIT_FLAG_ERROR); // T-2087
        }
        // SAFETY: one thread (the contract of this function).
        unsafe { std::env::set_var("PODVM_STORE", &value) };
        FROM_FLAG.store(true, std::sync::atomic::Ordering::Relaxed);
        break;
    }
    argv
}

/// TODO/cli.md T-2180 (QA-B42-18): a relative `PODVM_STORE` (or `--store`)
/// names a directory under the working directory of this command, as a
/// relative path of each tool does: podvm makes it absolute here, before
/// each other step, so that each check of the store and each child of
/// podvm (which can work in another directory) read one root. Before, the
/// pull failed in its middle ("is not an absolute path"). A working
/// directory that cannot be read is refused with one line and 125.
///
/// ⛔ Call it right after [`take`], with one thread.
pub fn absolute() {
    let Some(value) = std::env::var_os("PODVM_STORE") else {
        return;
    };
    match absolute_of(std::path::Path::new(&value), &std::env::current_dir) {
        Ok(None) => {}
        // SAFETY: one thread (the contract of this function).
        Ok(Some(p)) => unsafe { std::env::set_var("PODVM_STORE", p) },
        Err(line) => {
            eprintln!("podvm: {line}");
            std::process::exit(podvm_image::error::EXIT_RUNTIME_ERROR);
        }
    }
}

/// The absolute store of `value`, or `None` where it is empty or absolute
/// already; a working directory that `cwd` cannot give is the line of the
/// refusal. The `.` parts go; a `..` stays, as the kernel reads it.
fn absolute_of(
    value: &std::path::Path,
    cwd: &dyn Fn() -> std::io::Result<std::path::PathBuf>,
) -> Result<Option<std::path::PathBuf>, String> {
    if value.as_os_str().is_empty() || value.is_absolute() {
        return Ok(None);
    }
    let dir = cwd().map_err(|e| {
        format!(
            "PODVM_STORE is the relative path {value:?}, and the working directory that \
             would make it absolute cannot be read: {e}. Give an absolute path"
        )
    })?;
    Ok(Some(dir.join(value).components().collect()))
}

#[cfg(test)]
mod tests {
    fn v(xs: &[&str]) -> Vec<String> {
        xs.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn the_store_flag_stands_before_or_right_after_the_verb() {
        assert_eq!(
            super::take(v(&["podvm", "--store", "/s", "images"])),
            v(&["podvm", "images"])
        );
        assert_eq!(
            super::take(v(&["podvm", "images", "--store=/s"])),
            v(&["podvm", "images"])
        );
        // A word of the payload stays.
        let run = v(&["podvm", "run", "img", "sh", "--store", "/x"]);
        assert_eq!(super::take(run.clone()), run);
    }

    /// TODO/cli.md T-2180 (QA-B42-18): each shape of a store path, against
    /// a working directory that reads and one that does not.
    #[test]
    fn a_relative_store_is_made_absolute_against_the_working_directory() {
        use std::path::{Path, PathBuf};
        let here = || Ok(PathBuf::from("/w/d"));
        let gone = || Err(std::io::Error::from_raw_os_error(2));
        // (the value, the store, or `Err` with the words of the line)
        let rows: [(&str, Result<Option<&str>, &str>); 7] = [
            ("/abs/store", Ok(None)),
            ("", Ok(None)),
            ("rel", Ok(Some("/w/d/rel"))),
            ("./rel/", Ok(Some("/w/d/rel"))),
            ("a/./b", Ok(Some("/w/d/a/b"))),
            ("../up", Ok(Some("/w/d/../up"))),
            ("rel", Err("PODVM_STORE is the relative path \"rel\"")),
        ];
        for (i, (value, want)) in rows.iter().enumerate() {
            let cwd: &dyn Fn() -> std::io::Result<PathBuf> = if i == 6 { &gone } else { &here };
            let got = super::absolute_of(Path::new(value), cwd);
            match (want, &got) {
                (Ok(w), Ok(g)) => assert_eq!(g.as_deref(), w.map(Path::new), "{value:?}"),
                (Err(words), Err(line)) => {
                    assert!(line.contains(words) && line.contains("absolute"), "{line}")
                }
                _ => panic!("{value:?}: {got:?}, want {want:?}"),
            }
        }
    }
}
