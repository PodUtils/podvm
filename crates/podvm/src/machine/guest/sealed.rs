//! `--podvm-sealed`: the run of a guest whose data never touch a host file
//! or the argv of a host process, TODO/machine.md T-1751 (ask V-7 of
//! podswarm, its shield `guest`).
//!
//! ⭐ The caller gives the run as a tar stream on podvm's stdin, the
//! bundle: the member [`RUN_JSON`] names the command, the environment and
//! the working directory, and each other member is a file of the guest.
//! podvm keeps the bundle in its memory. The initrd on the host holds the
//! image and a generic init only; the guest has no NIC, no 9p volume and
//! no stdin file. In the guest, `podvm guest-channel --sealed` opens the
//! first stream of `pod-link` over the port `podvm.ch`, the host answers
//! it with the bundle, and the guest unpacks it into its root, which is
//! RAM.
//!
//! ⛔ An error names no member and no value of the bundle: each can hold a
//! value of the run.

use std::io::Read;
use std::path::Path;

/// The member of the bundle that names the run.
pub const RUN_JSON: &str = ".podvm-run.json";
/// The shell fragment of the run in the guest, which the init sources.
pub const FRAGMENT: &str = "/podvm-sealed.sh";

/// The run that [`RUN_JSON`] names. An empty `argv` keeps the image's
/// command, and no `workdir` keeps the image's.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Run {
    pub argv: Vec<String>,
    pub env: Vec<String>,
    pub workdir: Option<String>,
}

fn strings(v: &serde_json::Value, key: &str) -> Result<Vec<String>, String> {
    match v.get(key) {
        None | Some(serde_json::Value::Null) => Ok(Vec::new()),
        Some(serde_json::Value::Array(a)) => a
            .iter()
            .map(|s| {
                s.as_str().map(str::to_string).ok_or(format!(
                    "{RUN_JSON}: {key} holds a value that is not a string"
                ))
            })
            .collect(),
        Some(_) => Err(format!("{RUN_JSON}: {key} is not a list of strings")),
    }
}

/// Read [`RUN_JSON`].
pub fn parse_run(bytes: &[u8]) -> Result<Run, String> {
    let v: serde_json::Value =
        serde_json::from_slice(bytes).map_err(|_| format!("{RUN_JSON} is not JSON"))?;
    if !v.is_object() {
        return Err(format!("{RUN_JSON} is not a JSON object"));
    }
    let env = strings(&v, "env")?;
    if env.iter().any(|e| !e.contains('=')) {
        return Err(format!("{RUN_JSON}: each entry of env is NAME=VALUE"));
    }
    let workdir = match v.get("workdir") {
        None | Some(serde_json::Value::Null) => None,
        Some(serde_json::Value::String(w)) if w.starts_with('/') => Some(w.clone()),
        Some(_) => return Err(format!("{RUN_JSON}: workdir is an absolute path")),
    };
    Ok(Run {
        argv: strings(&v, "argv")?,
        env,
        workdir,
    })
}

/// What one member of the bundle is.
#[derive(Debug, PartialEq, Eq)]
enum Member {
    /// The entry of the root itself (`./`), which `tar -C DIR -cf X .`
    /// writes first (PodUtils/podvm#516). It lands nowhere: its mode and
    /// owner are the ones of DIR on the host, and the guest's `/` keeps its
    /// own.
    Root,
    /// [`RUN_JSON`], at the top, with or without `./` before it.
    Run,
    /// A file, a directory or a link of the guest.
    Plain,
}

/// The kind of the member of `path`, or why it is refused. TODO/machine.md
/// T-1810: a member lands in the guest root or the run is refused, so `..`
/// and a leading `/` are refused on the host, before the boot, each with
/// its own cause. `.` components are the ones that `tar ... .` writes
/// (T-1954). ⛔ The cause names no member.
fn member(path: &Path, dir: bool) -> Result<Member, &'static str> {
    use std::path::Component;
    let mut names = Vec::new();
    for c in path.components() {
        match c {
            Component::Normal(n) => names.push(n),
            Component::CurDir => {}
            Component::ParentDir => {
                return Err("a member of the bundle has a `..` component, which would \
                            leave the guest root")
            }
            Component::RootDir | Component::Prefix(_) => {
                return Err(
                    "a member of the bundle has a leading `/`, which would leave \
                            the guest root",
                )
            }
        }
    }
    match names.as_slice() {
        [] if path.as_os_str().is_empty() => Err("a member of the bundle has an empty path"),
        [] if dir => Ok(Member::Root),
        [] => Err("a member of the bundle that is not a directory has the path `.`"),
        [n] if *n == RUN_JSON => Ok(Member::Run),
        _ => Ok(Member::Plain),
    }
}

/// True for a directory member: its type, or a name that ends with `/` in
/// an old header.
fn is_dir(h: &tar::Header) -> bool {
    h.entry_type().is_dir() || h.path_bytes().ends_with(b"/")
}

/// Check the bundle on the host: a tar stream with one [`RUN_JSON`].
pub fn check(bundle: &[u8]) -> Result<Run, String> {
    if bundle.is_empty() {
        return Err("the bundle is empty: stdin gave no bytes".to_string());
    }
    let mut run = None;
    let mut a = tar::Archive::new(bundle);
    for e in a
        .entries()
        .map_err(|_| "the bundle is not a tar stream".to_string())?
    {
        let mut e = e.map_err(|_| "the bundle is not a tar stream".to_string())?;
        let dir = is_dir(e.header());
        let path = e
            .path()
            .map_err(|_| "a member of the bundle has no path".to_string())?;
        if member(&path, dir)? == Member::Run {
            if run.is_some() {
                return Err(format!("the bundle holds {RUN_JSON} two times"));
            }
            let mut b = Vec::new();
            e.read_to_end(&mut b)
                .map_err(|_| format!("{RUN_JSON} does not read"))?;
            run = Some(parse_run(&b)?);
        }
    }
    run.ok_or(format!("the bundle holds no {RUN_JSON}"))
}

/// Unpack the bundle into `root`, the guest's root, and give the run.
/// [`check`] refuses each member that would leave `root`, and a member that
/// `tar` does not land is an error, never a member left out (T-1810). A
/// member keeps the mtime of its header. A member
/// belongs to the uid and gid of its header; a header with no number in
/// the field (a `tar::Builder` that set none) gives root's. A directory
/// member over a directory of the image, or over a link of the image to a
/// directory (`/bin` of a merged `/usr`), keeps the one of the image, and
/// its members land through it (T-1954).
pub fn unpack(bundle: &[u8], root: &Path) -> Result<Run, String> {
    let run = check(bundle)?;
    let mut a = tar::Archive::new(bundle);
    a.set_preserve_permissions(true);
    a.set_overwrite(true);
    for e in a.entries().map_err(|e| e.to_string())? {
        let mut e = e.map_err(|e| e.to_string())?;
        let dir = is_dir(e.header());
        let Ok(path) = e.path().map(|p| p.into_owned()) else {
            return Err("a member of the bundle has no path".to_string());
        };
        if member(&path, dir)? != Member::Plain {
            continue;
        }
        let at = root.join(&path);
        if dir && at.is_dir() {
            continue;
        }
        let owner = (e.header().uid().unwrap_or(0), e.header().gid().unwrap_or(0));
        // ⛔ The text of the error of `tar` names the member: the kind only.
        let landed = e.unpack_in(root).map_err(|e| {
            format!(
                "a member of the bundle does not unpack: {}",
                std::io::Error::from(e.kind())
            )
        })?;
        if !landed {
            return Err("a member of the bundle would leave the guest root".to_string());
        }
        if owner != (0, 0) {
            std::os::unix::fs::lchown(&at, Some(owner.0 as u32), Some(owner.1 as u32))
                .map_err(|_| "a member of the bundle takes no owner".to_string())?;
        }
    }
    Ok(run)
}

/// The shell fragment of the run: the exports, the `cd` and the `set --`.
pub fn fragment(run: &Run) -> String {
    let q = super::init::sh_quote;
    let mut s = String::new();
    for e in &run.env {
        if let Some((k, v)) = e.split_once('=')
            && !k.is_empty()
            && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        {
            s.push_str(&format!("export {k}={}\n", q(v)));
        }
    }
    if let Some(w) = &run.workdir {
        // TODO/gate.md T-1855: the fragment is sourced, so `exit` would end
        // the init with no exit marker; `return 1` lets the init give the
        // marker and the reason (T-1823). A missing directory is made.
        s.push_str(&format!(
            "mkdir -p {0} 2>/dev/null; cd {0} || return 1\n",
            q(w)
        ));
    }
    if !run.argv.is_empty() {
        let words: Vec<String> = run.argv.iter().map(|a| q(a)).collect();
        s.push_str(&format!("set -- {}\n", words.join(" ")));
    }
    s
}

/// `-overcommit mem-lock=on` where `RLIMIT_MEMLOCK` holds the guest's
/// memory, else `None` and the reason.
pub fn mem_lock(mem: u64) -> Result<Vec<String>, String> {
    let limits = std::fs::read_to_string("/proc/self/limits").map_err(|e| e.to_string())?;
    let line = limits
        .lines()
        .find(|l| l.starts_with("Max locked memory"))
        .ok_or("no line of the locked memory in /proc/self/limits")?;
    let soft = line.split_whitespace().nth(3).unwrap_or("");
    let fits = soft == "unlimited" || soft.parse::<u64>().is_ok_and(|n| n >= mem + (64 << 20));
    if fits {
        Ok(vec!["-overcommit".into(), "mem-lock=on".into()])
    } else {
        Err(format!(
            "RLIMIT_MEMLOCK is {soft} bytes, less than the guest's memory and 64 MiB"
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bundle(run: &str, files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut b = tar::Builder::new(Vec::new());
        let mut add = |p: &str, d: &[u8]| {
            let mut h = tar::Header::new_gnu();
            h.set_size(d.len() as u64);
            h.set_mode(0o600);
            h.set_cksum();
            b.append_data(&mut h, p, d).unwrap();
        };
        add(RUN_JSON, run.as_bytes());
        for (p, d) in files {
            add(p, d);
        }
        b.into_inner().unwrap()
    }

    #[test]
    fn the_bundle_names_the_run_and_its_files() {
        let b = bundle(
            r#"{"argv":["sh","-c","echo $X"],"env":["X=can'ary"],"workdir":"/w"}"#,
            &[("w/canary-name", b"canary-body")],
        );
        let run = check(&b).unwrap();
        assert_eq!(run.argv, ["sh", "-c", "echo $X"]);
        let f = fragment(&run);
        assert!(f.contains("export X='can'\\''ary'\n"), "{f}");
        assert!(f.contains("cd '/w' || return 1\n"), "{f}");
        assert!(f.ends_with("set -- 'sh' '-c' 'echo $X'\n"));
        let root = std::env::temp_dir().join(format!("podvm-sealed-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        unpack(&b, &root).unwrap();
        assert_eq!(
            std::fs::read(root.join("w/canary-name")).unwrap(),
            b"canary-body"
        );
        assert!(!root.join(RUN_JSON).exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// ⛔ An error of the bundle holds no value of the run.
    #[test]
    fn a_bad_bundle_refuses_and_names_no_value() {
        assert!(check(b"canary-not-a-tar").unwrap_err().contains("tar"));
        let b = bundle(r#"{"env":["canary-no-equals"]}"#, &[]);
        let e = check(&b).unwrap_err();
        assert!(!e.contains("canary"), "{e}");
        let b = bundle(r#"{"workdir":"canary-relative"}"#, &[]);
        assert!(!check(&b).unwrap_err().contains("canary"));
        let mut t = tar::Builder::new(Vec::new());
        let mut h = tar::Header::new_gnu();
        h.set_size(1);
        h.set_cksum();
        t.append_data(&mut h, "canary-file", &b"x"[..]).unwrap();
        let e = check(&t.into_inner().unwrap()).unwrap_err();
        assert!(e.contains("holds no") && !e.contains("canary"), "{e}");
    }

    /// The kind of a member of a raw bundle; a link names its target.
    #[derive(Clone, Copy)]
    enum K {
        File,
        Dir,
        Sym(&'static str),
        Hard(&'static str),
    }

    /// A bundle of [`RUN_JSON`] and `members`, each name written into the
    /// raw field of its header: `tar::Builder` itself refuses `..`.
    fn raw(members: &[(&str, K)]) -> Vec<u8> {
        let mut t = tar::Builder::new(Vec::new());
        let run = br#"{"argv":["true"]}"#;
        let mut h = tar::Header::new_gnu();
        h.set_size(run.len() as u64);
        h.set_mode(0o600);
        h.set_cksum();
        t.append_data(&mut h, RUN_JSON, &run[..]).unwrap();
        for &(name, kind) in members {
            let mut h = tar::Header::new_gnu();
            h.as_gnu_mut().unwrap().name[..name.len()].copy_from_slice(name.as_bytes());
            let (ty, link) = match kind {
                K::File => (tar::EntryType::Regular, None),
                K::Dir => (tar::EntryType::Directory, None),
                K::Sym(l) => (tar::EntryType::Symlink, Some(l)),
                K::Hard(l) => (tar::EntryType::Link, Some(l)),
            };
            if let Some(l) = link {
                h.as_gnu_mut().unwrap().linkname[..l.len()].copy_from_slice(l.as_bytes());
            }
            let data: &[u8] = if ty == tar::EntryType::Regular {
                b"x"
            } else {
                b""
            };
            h.set_entry_type(ty);
            h.set_size(data.len() as u64);
            h.set_mode(if ty == tar::EntryType::Directory {
                0o755
            } else {
                0o600
            });
            h.set_mtime(1_700_000_000);
            h.set_cksum();
            t.append(&h, data).unwrap();
        }
        t.into_inner().unwrap()
    }

    /// A new empty directory for one case.
    fn fresh(tag: &str) -> std::path::PathBuf {
        let root = std::env::temp_dir().join(format!("podvm-t1954-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        root
    }

    /// TODO/machine.md T-1810 and T-1954 (PodUtils/podvm#516, #538): one
    /// rule for each form of a member name. The `./` forms that `tar -C DIR
    /// -cf X .` writes, the root entry `./` among them, land; `..` and a
    /// leading `/` refuse the bundle on the host with their own cause and
    /// name no member; a link lands as a link.
    #[test]
    fn each_form_of_a_member_name_lands_or_refuses_by_one_rule() {
        type Members = &'static [(&'static str, K)];
        type Case = (Members, Result<&'static [&'static str], &'static str>);
        let cases: &[Case] = &[
            (
                &[("./", K::Dir), ("./d/", K::Dir), ("./d/f", K::File)],
                Ok(&["d/f"]),
            ),
            (
                &[(".", K::Dir), ("d/", K::Dir), ("d/f", K::File)],
                Ok(&["d/f"]),
            ),
            (&[("././d/./f", K::File)], Ok(&["d/f"])),
            (&[("e/f", K::File)], Ok(&["e/f"])),
            (&[("./d/", K::Dir), ("./d/", K::Dir)], Ok(&["d"])),
            (&[("./d/f", K::File), ("./l", K::Sym("d/f"))], Ok(&["l"])),
            (&[("./d/f", K::File), ("./h", K::Hard("./d/f"))], Ok(&["h"])),
            (
                &[(".", K::File)],
                Err("that is not a directory has the path `.`"),
            ),
            (&[("../canary-escape", K::File)], Err("`..` component")),
            (&[("d/../../canary-deep", K::File)], Err("`..` component")),
            (&[("..", K::Dir)], Err("`..` component")),
            (&[("/canary-abs", K::File)], Err("leading `/`")),
            (&[("/", K::Dir)], Err("leading `/`")),
        ];
        for (i, (members, want)) in cases.iter().enumerate() {
            let b = raw(members);
            let root = fresh(&i.to_string());
            match want {
                Ok(paths) => {
                    check(&b).unwrap_or_else(|e| panic!("{i}: {e}"));
                    unpack(&b, &root).unwrap_or_else(|e| panic!("{i}: {e}"));
                    for p in *paths {
                        assert!(root.join(p).symlink_metadata().is_ok(), "{i}: {p}");
                    }
                    assert!(!root.join(RUN_JSON).exists(), "{i}");
                }
                Err(cause) => {
                    let e = check(&b).expect_err(&i.to_string());
                    assert!(e.contains(cause), "{i}: {e}");
                    assert!(!e.contains("canary"), "{i}: {e}");
                    assert!(unpack(&b, &root).is_err(), "{i}");
                }
            }
            let _ = std::fs::remove_dir_all(&root);
        }
        // A member keeps the mtime of its header; the root entry leaves the
        // mode of the root as it was.
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let root = fresh("mtime");
        std::fs::set_permissions(&root, std::fs::Permissions::from_mode(0o751)).unwrap();
        unpack(&raw(&[("./", K::Dir), ("d/plain", K::File)]), &root).unwrap();
        let m = std::fs::metadata(root.join("d/plain")).unwrap();
        assert_eq!(m.mtime(), 1_700_000_000);
        assert_eq!(std::fs::metadata(&root).unwrap().mode() & 0o777, 0o751);
        let _ = std::fs::remove_dir_all(&root);
        // A directory member over a link of the image to a directory (`/bin`
        // of a merged `/usr`) keeps the link; its member lands through it.
        let root = fresh("usr");
        std::fs::create_dir_all(root.join("usr/bin")).unwrap();
        std::os::unix::fs::symlink("usr/bin", root.join("bin")).unwrap();
        unpack(&raw(&[("./bin/", K::Dir), ("./bin/x", K::File)]), &root).unwrap();
        assert!(root.join("bin").symlink_metadata().unwrap().is_symlink());
        assert!(root.join("usr/bin/x").exists());
        let _ = std::fs::remove_dir_all(&root);
        assert_eq!(
            check(b"").unwrap_err(),
            "the bundle is empty: stdin gave no bytes"
        );
        // Two of RUN_JSON, in two spellings, refuse: one run only.
        let mut two = tar::Builder::new(Vec::new());
        for p in [RUN_JSON, "./.podvm-run.json"] {
            let mut h = tar::Header::new_gnu();
            h.set_size(2);
            h.set_cksum();
            two.append_data(&mut h, p, &b"{}"[..]).unwrap();
        }
        let e = check(&two.into_inner().unwrap()).unwrap_err();
        assert!(e.contains("two times"), "{e}");
    }
}
