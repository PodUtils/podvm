//! TODO/machine.md T-1872: `run -d -v HOST:/GUEST[:ro] windows:NAME` of a
//! desktop guest. The volume is a one-way copy: `run -d` waits for the
//! QEMU Guest Agent (T-1868), makes the directories with `mkdir` and
//! writes each file with `guest-file-write`. A write in the guest never
//! reaches the host, and the run says so. The guest path `/a/b` is
//! `C:\a\b`. A live share waits for the experiment of T-1872.
//!
//! ⛔ The plan is made before the boot and refuses what it cannot copy
//! truly: a symbolic link (it can point out of the volume), a device or a
//! socket, a `..` or `.` part, a name that cmd.exe cannot take through
//! the agent, more than [`MAX_ITEMS`] entries or [`MAX_BYTES`] bytes.

use std::path::{Path, PathBuf};
use std::time::Duration;

use podvm_windows::qga;

/// The most entries (files and directories) of all volumes of a run.
pub(crate) const MAX_ITEMS: usize = 10_000;
/// The most bytes of all files of a run: the copy goes through the agent
/// at about 10 MB/s (an estimate), so 4 GiB takes minutes.
pub(crate) const MAX_BYTES: u64 = 4 << 30;
/// The bound of one `mkdir` in the guest.
const MKDIR_LIMIT: Duration = Duration::from_secs(60);

/// One entry of the copy: a host path and its guest path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Item {
    pub(crate) host: PathBuf,
    pub(crate) guest: String,
    pub(crate) dir: bool,
    pub(crate) bytes: u64,
}

/// The guest path of one name: letters, digits and `_ . - + = , ~ @ # ( )
/// [ ] { }`. A space, a quote and `& | < > ^ % ! ;` change the line of
/// cmd.exe, and `: * ? \ /` are no part of a Windows name.
fn name_ok(n: &str) -> bool {
    !n.is_empty()
        && n != "."
        && n != ".."
        && n.len() <= 255
        && n.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"_.-+=,~@#()[]{}".contains(&b))
}

/// `C:\a\b` of the guest path `/a/b` of `-v`.
pub(crate) fn guest_path(linux: &str) -> Result<String, String> {
    let parts: Vec<&str> = linux.split('/').filter(|p| !p.is_empty()).collect();
    if !linux.starts_with('/') || parts.is_empty() {
        return Err(format!(
            "-v ...:{linux}: the guest path is an absolute path under / (/a/b is C:\\a\\b)"
        ));
    }
    if let Some(bad) = parts.iter().find(|p| !name_ok(p)) {
        return Err(format!(
            "-v ...:{linux}: the part {bad:?} escapes the path or holds a sign that cmd.exe \
             cannot take through the guest agent (letters, digits and _.-+=,~@#()[]{{}} only)"
        ));
    }
    Ok(format!("C:\\{}", parts.join("\\")))
}

/// The entries of the copy of `host` to `guest`, parents first. A
/// directory gives each entry under it.
pub(crate) fn walk(host: &Path, guest: &str, out: &mut Vec<Item>) -> Result<(), String> {
    let m = std::fs::symlink_metadata(host).map_err(|e| format!("{}: {e}", host.display()))?;
    let ft = m.file_type();
    if ft.is_symlink() {
        return Err(format!(
            "{} is a symbolic link, which can point out of the volume; podvm copies no link",
            host.display()
        ));
    }
    if !ft.is_file() && !ft.is_dir() {
        return Err(format!(
            "{} is no file and no directory; podvm copies files and directories only",
            host.display()
        ));
    }
    out.push(Item {
        host: host.to_path_buf(),
        guest: guest.to_string(),
        dir: ft.is_dir(),
        bytes: if ft.is_file() { m.len() } else { 0 },
    });
    if out.len() > MAX_ITEMS {
        return Err(format!("the volumes hold more than {MAX_ITEMS} entries"));
    }
    if ft.is_dir() {
        let mut names: Vec<_> = std::fs::read_dir(host)
            .map_err(|e| format!("{}: {e}", host.display()))?
            .map(|e| e.map(|e| e.file_name()))
            .collect::<Result<_, _>>()
            .map_err(|e| format!("{}: {e}", host.display()))?;
        names.sort();
        for n in names {
            let Some(s) = n.to_str().filter(|s| name_ok(s)) else {
                return Err(format!(
                    "{}: the name {n:?} is not UTF-8 or holds a sign that cmd.exe cannot take \
                     through the guest agent",
                    host.display()
                ));
            };
            walk(&host.join(s), &format!("{guest}\\{s}"), out)?;
        }
    }
    Ok(())
}

/// The plan of each volume of `vols`, before the boot.
pub(crate) fn plan(vols: &[podvm_enter::userland::Volume]) -> Result<Vec<Item>, String> {
    let mut out = Vec::new();
    for v in vols {
        let guest = guest_path(&v.guest)?;
        walk(Path::new(&v.host), &guest, &mut out)?;
    }
    let bytes: u64 = out.iter().map(|i| i.bytes).sum();
    if bytes > MAX_BYTES {
        return Err(format!(
            "the volumes hold {bytes} bytes; the copy through the guest agent takes at most \
             {MAX_BYTES}"
        ));
    }
    Ok(out)
}

/// The parent directory of a guest path (`C:\a\b` gives `C:\a`), or
/// `None` at the root of the drive.
fn parent(guest: &str) -> Option<&str> {
    let (p, _) = guest.rsplit_once('\\')?;
    (p.len() > 2).then_some(p)
}

/// Make each directory and copy each file of `items` through the agent of
/// the machine on `sock`. Gives the files and the bytes.
pub(crate) fn copy(sock: &Path, items: &[Item]) -> Result<(u64, u64), String> {
    let mut c = qga::ready(sock, qga::READY_WAIT).map_err(|e| {
        format!(
            "the guest agent gave no answer within {} s: {e}",
            qga::READY_WAIT.as_secs()
        )
    })?;
    let mut mkdir = |dir: &str| -> Result<(), String> {
        let argv: Vec<String> = ["if", "not", "exist", dir, "mkdir", dir]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let e = qga::command(&argv, None)?;
        let s = qga::run(&mut c, &e, MKDIR_LIMIT).map_err(|e| e.to_string())?;
        match s.exit_code {
            Some(0) => Ok(()),
            code => Err(format!(
                "mkdir {dir} in the guest ended with {code:?}: {}",
                String::from_utf8_lossy(&s.stderr).trim()
            )),
        }
    };
    let mut made: Vec<String> = Vec::new();
    for i in items {
        let d = if i.dir {
            Some(i.guest.as_str())
        } else {
            parent(&i.guest)
        };
        if let Some(d) = d.filter(|d| !made.iter().any(|m| m == d)) {
            mkdir(d)?;
            made.push(d.to_string());
        }
    }
    let (mut files, mut bytes) = (0u64, 0u64);
    for i in items.iter().filter(|i| !i.dir) {
        let mut f =
            std::fs::File::open(&i.host).map_err(|e| format!("{}: {e}", i.host.display()))?;
        bytes += qga::copy_in(&mut c, &mut f, &i.guest)
            .map_err(|e| format!("{} to {}: {e}", i.host.display(), i.guest))?;
        files += 1;
    }
    Ok((files, bytes))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The guest path of `-v`: each path and what it gives.
    #[test]
    fn windows_volume_guest_path_maps_or_refuses() {
        let cases: [(&str, Result<&str, &str>); 9] = [
            ("/data", Ok("C:\\data")),
            ("/Users/Public/in", Ok("C:\\Users\\Public\\in")),
            ("/a//b/", Ok("C:\\a\\b")),
            ("/", Err("absolute path under /")),
            ("data", Err("absolute path under /")),
            ("/a/../Windows", Err("\"..\"")),
            ("/a/./b", Err("\".\"")),
            ("/a b", Err("cmd.exe")),
            ("/a&calc", Err("cmd.exe")),
        ];
        for (p, want) in cases {
            match (guest_path(p), want) {
                (Ok(g), Ok(w)) => assert_eq!(g, w, "{p}"),
                (Err(e), Err(w)) => assert!(e.contains(w), "{p}: {e}"),
                (got, w) => panic!("{p}: {got:?}, want {w:?}"),
            }
        }
    }

    /// The walk takes files and directories, parents first, and refuses a
    /// symbolic link (it escapes the volume) and a name that cmd.exe cannot
    /// take.
    #[test]
    fn windows_volume_walk_refuses_a_link_that_escapes() {
        let d = std::env::temp_dir().join(format!("podvm-vol-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("in/sub")).unwrap();
        std::fs::write(d.join("in/a.txt"), b"abc").unwrap();
        std::fs::write(d.join("in/sub/b.txt"), b"de").unwrap();
        let mut out = Vec::new();
        walk(&d.join("in"), "C:\\x", &mut out).unwrap();
        let got: Vec<(&str, bool, u64)> = out
            .iter()
            .map(|i| (i.guest.as_str(), i.dir, i.bytes))
            .collect();
        assert_eq!(
            got,
            [
                ("C:\\x", true, 0),
                ("C:\\x\\a.txt", false, 3),
                ("C:\\x\\sub", true, 0),
                ("C:\\x\\sub\\b.txt", false, 2),
            ]
        );
        std::os::unix::fs::symlink("/etc", d.join("in/sub/out")).unwrap();
        let e = walk(&d.join("in"), "C:\\x", &mut Vec::new()).unwrap_err();
        assert!(e.contains("symbolic link"), "{e}");
        std::fs::remove_file(d.join("in/sub/out")).unwrap();
        std::fs::write(d.join("in/a b.txt"), b"").unwrap();
        let e = walk(&d.join("in"), "C:\\x", &mut Vec::new()).unwrap_err();
        assert!(e.contains("cmd.exe"), "{e}");
        let e = walk(&d.join("none"), "C:\\x", &mut Vec::new()).unwrap_err();
        assert!(e.contains("none"), "{e}");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn windows_volume_parent_stops_at_the_drive() {
        assert_eq!(parent("C:\\a\\b.txt"), Some("C:\\a"));
        assert_eq!(parent("C:\\b.txt"), None);
    }
}
