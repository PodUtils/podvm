//! TODO/cli.md T-2305: the name of a box from its directory.
//!
//! The name is `box-SLUG-HASH`. SLUG is the last part of the canonical
//! path: lower case, each byte that is not `a-z` or `0-9` becomes `-`, a
//! run of `-` becomes one, no `-` at the two ends, at most 16 bytes; `root`
//! where nothing stays. HASH is the first 6 hex digits of the SHA-256 of
//! the bytes of the canonical path. Two worktrees with the same last part
//! get two names, and a second `podvm box` in one directory gets the same
//! name. The rule is the idea of `contrib/hc/bin/lilbox-hc-agent` of
//! lilco-dev/lilbox at `d93fe3c` (MIT), lines 25 to 35; podvm copies no
//! line of it.
//!
//! The name is a container name of docker (`[a-zA-Z0-9][a-zA-Z0-9_.-]*`,
//! at most 64 bytes): at most 28 bytes.

use std::os::unix::ffi::OsStrExt;
use std::path::Path;

use sha2::{Digest, Sha256};

/// The longest slug, in bytes.
pub const SLUG_MAX: usize = 16;

/// The slug of the last part of `dir`.
pub fn slug(dir: &Path) -> String {
    let last = dir.file_name().map(|n| n.as_bytes()).unwrap_or_default();
    let mut s = String::with_capacity(last.len());
    for b in last.iter().map(u8::to_ascii_lowercase) {
        let c = if b.is_ascii_lowercase() || b.is_ascii_digit() {
            char::from(b)
        } else {
            '-'
        };
        if !(c == '-' && (s.is_empty() || s.ends_with('-'))) {
            s.push(c);
        }
    }
    // Each char is ASCII, so a cut at a byte is a cut at a char.
    s.truncate(SLUG_MAX);
    let s = s.trim_end_matches('-');
    if s.is_empty() {
        "root".to_string()
    } else {
        s.to_string()
    }
}

/// The name of the box of the canonical directory `dir`.
pub fn of_dir(dir: &Path) -> String {
    let digest = Sha256::digest(dir.as_os_str().as_bytes());
    let hash: String = digest.iter().take(3).map(|b| format!("{b:02x}")).collect();
    format!("box-{}-{hash}", slug(dir))
}

/// The top directories of an image that a bind of the directory of a box
/// must not cover: a box of `/usr/src` would put the host's tree over the
/// image's `/usr`. `/` is the first of them.
const SYSTEM: [&str; 10] = [
    "/", "/bin", "/sbin", "/lib", "/lib64", "/usr", "/etc", "/proc", "/sys", "/dev",
];

/// Why the canonical directory `dir` cannot be the directory of a box, or
/// `None`. `-v` takes `HOST:GUEST`, so a `:` in the path cannot pass.
pub fn refusal(dir: &Path) -> Option<String> {
    let bytes = dir.as_os_str().as_bytes();
    if bytes.contains(&b':') {
        return Some(format!(
            "the directory {} has a ':', and the bind of a box (-v DIR:DIR) cannot carry one",
            dir.display()
        ));
    }
    let under = |top: &str| {
        if top == "/" {
            bytes == b"/"
        } else {
            dir.starts_with(top)
        }
    };
    SYSTEM.iter().find(|t| under(t)).map(|t| {
        let at = if dir == Path::new(t) {
            "is"
        } else {
            "is under"
        };
        format!(
            "the directory {} {at} the system directory {t} of the image, and the bind of a \
             box would cover it; run podvm box in the directory of a project",
            dir.display(),
        )
    })
}
