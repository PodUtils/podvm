//! The size-limited tmpfs mounts of a run in its record (TODO/machine.md
//! T-1968, TODO/deps.md T-2102): `--tmpfs GUEST:size=N` on the namespace
//! rung, as `Plan::tmpfs` of pod-enter (podcrates `v0.86.0`).
//!
//! The record carries them in `PODVM_TMPFS` (`GUEST:size=BYTES`, or
//! `GUEST:size=BYTES:mode=OCTAL` for `--tmpfs GUEST:size=N,mode=M`, comma
//! separated), as `PODVM_BINDS` carries the volumes. The foreground run and
//! the launcher read them into `Plan::tmpfs` and drop the variable from the
//! env of the payload. `exec` joins the mount namespace of the run, which
//! holds each mount with its limit, and mounts nothing.

use std::num::NonZeroU64;

use podvm_enter::TmpfsMount;

/// The variable of the record.
pub const VAR: &str = "PODVM_TMPFS";

/// The value of [`VAR`] for `mounts`, or `None` where there is none. The
/// caller refused a guest path with a comma or a colon before. The mode
/// goes after the size with a colon, not a comma: the comma separates the
/// mounts (TODO/cli.md T-2070, OR-B38-16).
pub fn value(mounts: &[TmpfsMount]) -> Option<String> {
    (!mounts.is_empty()).then(|| {
        mounts
            .iter()
            .map(|m| match m.mode {
                None => format!("{}:size={}", m.guest, m.bytes),
                Some(mode) => format!("{}:size={}:mode={mode:o}", m.guest, m.bytes),
            })
            .collect::<Vec<_>>()
            .join(",")
    })
}

/// The mode of a part of [`VAR`]: octal, at most `0o7777`.
fn mode_of(text: &str) -> Option<u32> {
    let ok =
        !text.is_empty() && text.len() <= 5 && text.bytes().all(|b| (b'0'..=b'7').contains(&b));
    let m = if ok {
        u32::from_str_radix(text, 8).ok()?
    } else {
        return None;
    };
    (m <= 0o7777).then_some(m)
}

/// The tmpfs mounts of [`VAR`] in `env`. A part that does not read as
/// `GUEST:size=BYTES` with a limit over 0, and an optional `:mode=OCTAL` of
/// at most 7777, is an `Err` that names it: a record with a damaged limit
/// or mode never runs with no limit or with the wrong mode.
pub fn of<S: AsRef<std::ffi::OsStr>>(env: &[S]) -> Result<Vec<TmpfsMount>, String> {
    let Some(v) = podvm_enter::envvar::first(env, VAR) else {
        return Ok(Vec::new());
    };
    v.split(',')
        .map(|part| {
            let (sized, mode) = match part.rsplit_once(":mode=") {
                Some((head, m)) => (head, Some(mode_of(m))),
                None => (part, None),
            };
            sized
                .rsplit_once(":size=")
                .and_then(|(guest, n)| {
                    let bytes = NonZeroU64::new(n.parse().ok()?)?;
                    // TODO/cli.md T-2070 (OR-B38-16): pod-enter gives the
                    // mode to the root of the mount (podcrates `v0.87.0`,
                    // `TmpfsMount::mode`); no mode is the kernel's 1777.
                    let mode = match mode {
                        None => None,
                        Some(m) => Some(m?),
                    };
                    Some(TmpfsMount {
                        guest: guest.to_string(),
                        bytes,
                        mode,
                    })
                })
                .ok_or_else(|| {
                    format!(
                        "the record names the tmpfs {part:?}, which is not \
                         GUEST:size=BYTES[:mode=OCTAL] (TODO/machine.md T-1968)"
                    )
                })
        })
        .collect()
}

/// Drop [`VAR`] from the env of the payload.
pub fn drop_var<S: AsRef<std::ffi::OsStr>>(env: &mut Vec<S>) {
    podvm_enter::envvar::remove(env, VAR);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One rule for each value of the record: a value that `value` writes
    /// reads back the same, and each damaged part is an `Err` that names it.
    #[test]
    fn the_record_reads_back_each_tmpfs_or_names_the_bad_part() {
        let t = |g: &str, n: u64, mode: Option<u32>| TmpfsMount {
            guest: g.to_string(),
            bytes: NonZeroU64::new(n).unwrap(),
            mode,
        };
        // TODO/cli.md T-2070 (OR-B38-16): a mode reads back, also 0 and 7777.
        let list = vec![
            t("/w", 64 << 20, None),
            t("/var/cache", 4096, Some(0o755)),
            t("/a", 4096, Some(0)),
            t("/b", 4096, Some(0o7777)),
        ];
        let env = vec![
            "A=1".to_string(),
            format!("{VAR}={}", value(&list).unwrap()),
        ];
        assert_eq!(of(&env).unwrap(), list);
        assert_eq!(value(&[]), None);
        assert_eq!(of(&["A=1".to_string()]).unwrap(), Vec::new());
        for bad in [
            "/w",
            "/w:size=0",
            "/w:size=",
            "/w:size=1x",
            "/w:size=64m",
            "/w:size=4096:mode=",
            "/w:size=4096:mode=8",
            "/w:size=4096:mode=17777",
            "/w:size=4096:mode=-1",
            "/w:mode=755",
        ] {
            let e = of(&[format!("{VAR}={bad}")]).unwrap_err();
            assert!(e.contains(bad) && e.contains("T-1968"), "{bad}: {e}");
        }
        let mut env = env;
        drop_var(&mut env);
        assert_eq!(env, vec!["A=1".to_string()]);
    }
}
