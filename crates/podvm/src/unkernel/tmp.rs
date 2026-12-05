//! `/tmp` of the unkernel tier (TODO/enter.md T-2256).
//!
//! The root of the container is a kw9p share of the JS host of unkernel,
//! and that 9p server answers each `Tmknod` with `EOPNOTSUPP` (PodUtils/podos#18):
//! `mkfifo` and the socket nodes of a program in `/tmp` fail on it
//! (`make: jobserver mkfifo: /tmp/GMfifo...: Not supported`). The standard
//! boot of unkernel mounts a tmpfs on `/tmp`; podvm does the same for the
//! container, with these rules:
//!
//! * a `-v X:/tmp` or a `--tmpfs /tmp` of the user owns `/tmp`: podvm
//!   mounts nothing over it;
//! * `--read-only`: no tmpfs, as docker keeps `/tmp` read-only with no
//!   `--tmpfs`;
//! * the image's `/tmp` is absent or an empty directory: a tmpfs, mode
//!   1777;
//! * the image has entries in `/tmp`, `/tmp` is not a directory, or podvm
//!   cannot read it: no tmpfs, and one line on stderr. docker shows the
//!   image's files under `/tmp`, so `/tmp` stays the image's own directory
//!   on 9p, where a FIFO or a socket node still fails. podvm copies
//!   nothing: a copy is unbounded, and a FIFO of the image cannot be
//!   copied into the guest either.
//!
//! The runner mounts the tmpfs before the volumes, so a `-v X:/tmp/sub`
//! goes on it. A tmpfs that the kernel of the VM refuses is not fatal: the
//! mount carries the option `x-podvm.optional`, and the runner then prints
//! one line and keeps the 9p `/tmp`.

use std::path::{Component, Path};

/// The state of `/tmp` in the container's tree.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ImageTmp {
    Absent,
    Empty,
    /// The directory has at least one entry.
    NotEmpty,
    /// `/tmp` is a symbolic link or a file, not a directory.
    NotDir,
    /// podvm could not read it: the error.
    Unreadable(String),
}

/// What the run does with `/tmp`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Plan {
    /// A tmpfs on `/tmp`.
    Tmpfs,
    /// No tmpfs: the user's own mount, or `--read-only`; no line.
    User,
    /// No tmpfs, and this line for stderr.
    Keep(String),
}

/// `guest` is `/tmp` or a directory above it ("/"): the user's mount then
/// covers `/tmp`. `.` and doubled slashes do not count.
pub fn covers_tmp(guest: &str) -> bool {
    let mut c = Path::new(guest)
        .components()
        .filter(|c| !matches!(c, Component::CurDir));
    match (c.next(), c.next(), c.next()) {
        (Some(Component::RootDir), None, _) => true,
        (Some(Component::RootDir), Some(Component::Normal(n)), None) => n == "tmp",
        _ => false,
    }
}

/// The state of `/tmp` under `rootfs`, read with no link followed.
pub fn image_tmp(rootfs: &Path) -> ImageTmp {
    let tmp = rootfs.join("tmp");
    match std::fs::symlink_metadata(&tmp) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => ImageTmp::Absent,
        Err(e) => ImageTmp::Unreadable(e.to_string()),
        Ok(m) if !m.is_dir() => ImageTmp::NotDir,
        Ok(_) => match std::fs::read_dir(&tmp) {
            Err(e) => ImageTmp::Unreadable(e.to_string()),
            Ok(mut d) => match d.next() {
                None => ImageTmp::Empty,
                Some(Ok(_)) => ImageTmp::NotEmpty,
                Some(Err(e)) => ImageTmp::Unreadable(e.to_string()),
            },
        },
    }
}

/// The plan for `/tmp`: `volumes` and `tmpfs` are the guest paths of the
/// user's `-v` and `--tmpfs`.
pub fn plan<'a>(
    volumes: impl IntoIterator<Item = &'a str>,
    tmpfs: impl IntoIterator<Item = &'a str>,
    read_only: bool,
    image: &ImageTmp,
) -> Plan {
    if read_only || volumes.into_iter().chain(tmpfs).any(covers_tmp) {
        return Plan::User;
    }
    let why = match image {
        ImageTmp::Absent | ImageTmp::Empty => return Plan::Tmpfs,
        ImageTmp::NotEmpty => "the image has files in /tmp".to_string(),
        ImageTmp::NotDir => "/tmp of the image is not a directory".to_string(),
        ImageTmp::Unreadable(e) => format!("/tmp of the image cannot be read: {e}"),
    };
    Plan::Keep(format!(
        "{why}, so /tmp stays on the 9p root of the image, where mkfifo and a socket node \
         fail (Not supported)"
    ))
}

/// The OCI mount of the tmpfs.
pub fn mount() -> serde_json::Value {
    serde_json::json!({
        "destination": "/tmp",
        "type": "tmpfs",
        "source": "tmpfs",
        "options": ["nosuid", "nodev", "mode=1777", "x-podvm.optional"],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_plan_of_tmp_follows_the_users_mounts_then_the_image() {
        use ImageTmp::*;
        let bad = Unreadable("Permission denied".into());
        // (volumes, tmpfs, read-only, image /tmp, want: None = User,
        // Some(true) = Tmpfs, Some(false) = Keep)
        type Row<'a> = (
            &'a [&'a str],
            &'a [&'a str],
            bool,
            &'a ImageTmp,
            Option<bool>,
        );
        let rows: &[Row] = &[
            (&[], &[], false, &Absent, Some(true)),
            (&[], &[], false, &Empty, Some(true)),
            (&[], &[], false, &NotEmpty, Some(false)),
            (&[], &[], false, &NotDir, Some(false)),
            (&[], &[], false, &bad, Some(false)),
            (&["/tmp"], &[], false, &NotEmpty, None),
            (&["/tmp/"], &[], false, &Empty, None),
            (&["//tmp/."], &[], false, &Empty, None),
            (&["/"], &[], false, &Empty, None),
            (&[], &["/tmp"], false, &Absent, None),
            (&[], &[], true, &Empty, None),
            (&["/tmp/sub"], &[], false, &Empty, Some(true)),
            (&["/tmpx", "/var/tmp"], &["/run"], false, &Empty, Some(true)),
            (&["tmp"], &[], false, &Empty, Some(true)),
        ];
        for (v, t, ro, image, want) in rows {
            let got = plan(v.iter().copied(), t.iter().copied(), *ro, image);
            let row = format!("{v:?} {t:?} ro={ro} {image:?}");
            match (want, &got) {
                (None, Plan::User) | (Some(true), Plan::Tmpfs) => {}
                (Some(false), Plan::Keep(line)) => {
                    assert!(line.contains("stays on the 9p root"), "{row}: {line}");
                    assert!(!line.contains('\n'), "{row}: one line");
                }
                _ => panic!("{row}: {got:?}"),
            }
        }
    }

    #[test]
    fn the_image_tmp_is_read_with_no_link_followed() {
        let d = std::env::temp_dir().join(format!("{}-tmp", crate::unkernel::run_id()));
        std::fs::create_dir_all(&d).unwrap();
        assert_eq!(image_tmp(&d), ImageTmp::Absent);
        std::fs::create_dir(d.join("tmp")).unwrap();
        assert_eq!(image_tmp(&d), ImageTmp::Empty);
        std::fs::write(d.join("tmp/x"), b"").unwrap();
        assert_eq!(image_tmp(&d), ImageTmp::NotEmpty);
        std::fs::remove_dir_all(d.join("tmp")).unwrap();
        std::os::unix::fs::symlink("/var/tmp", d.join("tmp")).unwrap();
        assert_eq!(image_tmp(&d), ImageTmp::NotDir);
        std::fs::remove_dir_all(&d).unwrap();
        let m = mount();
        assert_eq!(m["destination"], "/tmp");
        assert_eq!(m["type"], "tmpfs");
    }
}
