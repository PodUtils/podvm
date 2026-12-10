//! TODO/cli.md T-2310: the verbs of the data of a box (T-2306,
//! `data.rs`): `rm [--keep-data]`, `volumes [NAME]` and `rebuild [NAME]
//! [--image IMAGE]`.

use std::os::unix::fs::MetadataExt;
use std::path::Path;

use super::data::{self, Is, Kind};
use super::keep::{self, Want};
use super::record;
use super::verbs::{no_box, Fail};

pub(crate) const RM_USAGE: &str = "\
usage: podvm box rm [NAME | --name NAME] [--keep-data]

Removes the box NAME: podvm rm -f of its container or machine, also
where it runs, then its data (box-data/NAME in the store: the
directories or the data disks of box.persist), then its record. The
directory of the box stays. With --keep-data the data stays, and the
next podvm box, podvm box up or podvm box new with the name NAME takes
it again. Where the store has data of NAME and no record (an earlier
--keep-data), podvm box rm NAME removes the data. NAME is the box of
the current directory where none is given. Prints NAME.

  --name NAME  the box NAME
  --keep-data  keep the data of the box
  -h, --help   print this usage and exit 0
";

pub(crate) const VOLUMES_USAGE: &str = "\
usage: podvm box volumes [NAME | --name NAME]

Lists the data of each box of the store, or of the box NAME: NAME, KEY
(home for ~, home_.cargo for ~/.cargo), PATH (the path in the box; -
where the store has no record of the box, as after podvm box rm
--keep-data), KIND (dir: a directory that run -v binds; disk: a data
disk that run --disk attaches), SIZE (of a disk), USED (the bytes on
the host) and SOURCE (the path on the host). A box NAME with no record
and no data exits 1.

  --name NAME  the box NAME
  -h, --help   print this usage and exit 0
";

pub(crate) const REBUILD_USAGE: &str = "\
usage: podvm box rebuild [NAME | --name NAME] [--image IMAGE]

Removes the container or the machine of the box NAME (podvm rm -f) and
makes it again with podvm run -d from the spec of its record: the
directory, the binds, the environment, the CPUs, the memory, the trust
and the profile. The data of the box stays and is attached again. With
--image the new box takes IMAGE, and the record keeps it. NAME is the
box of the current directory where none is given. Prints NAME.

  --name NAME    the box NAME
  --image IMAGE  the image of the new container or machine
  -h, --help     print this usage and exit 0
";

/// `podvm box rm NAME [--keep-data]`: the container or the machine, the
/// data, then the record, under the lock of the box.
pub(super) fn rm(store: &podvm_image::Store, name: &str, keep_data: bool) -> Result<(), Fail> {
    let root = store.root();
    let _lock = record::lock(root, name)?;
    let rec = record::read(root, name)?;
    let has_data = std::fs::symlink_metadata(data::root_of(root, name)).is_ok();
    let Some(r) = rec else {
        if keep_data || !has_data {
            return Err(Fail::Code(no_box("rm", name)));
        }
        remove(root, name)?;
        println!("{name}");
        return Ok(());
    };
    if keep::find(store, name, &r.dir)?.is_some() {
        let code = keep::step(
            &["rm".to_string(), "-f".to_string(), name.to_string()],
            false,
        )?;
        if code != 0 {
            return Err(format!(
                "podvm rm -f {name} ended with {code}; the record of the box stays"
            )
            .into());
        }
    }
    if !keep_data && has_data {
        remove(root, name).map_err(|e| format!("{e}; the record of the box stays"))?;
    }
    record::remove(root, name)?;
    super::setup::forget(root, name);
    println!("{name}");
    Ok(())
}

/// Remove the data of the box `name`: each part, then its directory. A
/// part that is not the caller's, and a disk that a run holds, are
/// refused with one line.
pub fn remove(store_root: &Path, name: &str) -> Result<(), String> {
    let top = data::root_of(store_root, name);
    if !data::there(&top, Is::Dir)? {
        return Ok(());
    }
    let rd = std::fs::read_dir(&top).map_err(|e| format!("{}: {e}", top.display()))?;
    for e in rd.take(data::MOST_ENTRIES) {
        let p = e.map_err(|e| format!("{}: {e}", top.display()))?.path();
        let md = std::fs::symlink_metadata(&p).map_err(|e| format!("{}: {e}", p.display()))?;
        if Is::of(&md) == Is::Dir {
            data::there(&p, Is::Dir)?;
            std::fs::remove_dir_all(&p).map_err(|e| format!("{}: {e}", p.display()))?;
            continue;
        }
        data::there(&p, Is::File)?;
        let lock = crate::machine::guest::data::lock(&p, false)?;
        let Some(_held) = lock else {
            return Err(format!(
                "the data disk {} is in use: a run holds it",
                p.display()
            ));
        };
        std::fs::remove_file(&p).map_err(|e| format!("{}: {e}", p.display()))?;
    }
    std::fs::remove_dir(&top).map_err(|e| format!("{}: {e}", top.display()))
}

/// One part of the data of a box, for `volumes`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub name: String,
    pub key: String,
    /// The path in the box, from the record; `None` with no record.
    pub path: Option<String>,
    pub kind: Kind,
    /// The size of a disk.
    pub size: Option<u64>,
    pub used: u64,
    pub source: String,
}

/// The parts of the data of each box (or of `only`), by name and key. A
/// file that is no part is passed over.
pub fn entries(store_root: &Path, only: Option<&str>) -> Result<Vec<Entry>, String> {
    let top = store_root.join(data::DIR);
    let names: Vec<String> = match only {
        Some(n) => vec![n.to_string()],
        None => match std::fs::read_dir(&top) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
            Err(e) => return Err(format!("{}: {e}", top.display())),
            Ok(rd) => rd
                .take(data::MOST_ENTRIES)
                .flatten()
                .filter_map(|e| e.file_name().to_str().map(str::to_string))
                .filter(|n| podvm_windows::machines::valid_name(n))
                .collect(),
        },
    };
    let mut out = Vec::new();
    for name in names {
        let dir = data::root_of(store_root, &name);
        if !data::there(&dir, Is::Dir)? {
            continue;
        }
        let paths: Vec<data::Part> = match record::read(store_root, &name) {
            Ok(Some(r)) => data::parts(&r.spec.persist)
                .map(|p| p.0)
                .unwrap_or_default(),
            _ => Vec::new(),
        };
        let rd = std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        for e in rd.take(data::MOST_ENTRIES).flatten() {
            let file = e.file_name().to_string_lossy().into_owned();
            let Ok(md) = std::fs::symlink_metadata(e.path()) else {
                continue;
            };
            let (key, kind, size, used) = match (Is::of(&md), file.strip_suffix(".img")) {
                (Is::Dir, None) => {
                    let used = podvm_image::space::dir_bytes(&e.path());
                    (file.clone(), Kind::Dir, None, used)
                }
                (Is::File, Some(k)) => {
                    (k.to_string(), Kind::Disk, Some(md.len()), md.blocks() * 512)
                }
                _ => continue,
            };
            out.push(Entry {
                path: paths.iter().find(|p| p.key == key).map(|p| p.path.clone()),
                name: name.clone(),
                key,
                kind,
                size,
                used,
                source: e.path().display().to_string(),
            });
        }
    }
    out.sort_by(|a, b| (&a.name, &a.key).cmp(&(&b.name, &b.key)));
    Ok(out)
}

/// The text of `volumes`: a header and a row for each part.
pub fn listing(list: &[Entry]) -> String {
    let mut rows = vec![["NAME", "KEY", "PATH", "KIND", "SIZE", "USED", "SOURCE"]
        .map(String::from)
        .to_vec()];
    for e in list {
        rows.push(vec![
            e.name.clone(),
            e.key.clone(),
            e.path.clone().unwrap_or_else(|| "-".into()),
            e.kind.word().to_string(),
            e.size.map_or_else(|| "-".into(), podvm_image::space::mib),
            podvm_image::space::mib(e.used),
            e.source.clone(),
        ]);
    }
    crate::images::table(&rows)
}

/// `podvm box volumes [NAME]`.
pub(super) fn volumes(store: &podvm_image::Store, name: Option<&str>) -> Result<(), Fail> {
    use std::io::Write;
    let list = entries(store.root(), name)?;
    if let Some(n) = name
        && list.is_empty()
        && record::read(store.root(), n)?.is_none()
    {
        return Err(Fail::Code(no_box("volumes", n)));
    }
    std::io::stdout()
        .lock()
        .write_all(listing(&list).as_bytes())
        .map_err(|e| Fail::Line(format!("stdout: {e}")))
}

/// `podvm box rebuild NAME [--image IMAGE]`: a new container or machine
/// from the record, with the data of the box.
pub(super) fn rebuild(
    store: &podvm_image::Store,
    name: &str,
    image: Option<&str>,
) -> Result<(), Fail> {
    let Some(r) = record::read(store.root(), name)? else {
        return Err(Fail::Code(no_box("rebuild", name)));
    };
    let spec = record::Spec {
        image: image.map_or(r.spec.image.clone(), str::to_string),
        ..r.spec
    };
    keep::ready(store, name, &r.dir, &spec, Want::Rebuild).map_err(Fail::Code)?;
    println!("{name}");
    Ok(())
}
