//! Shared helpers of the tests of `podvm save` (T-2261, T-2263, T-2298).

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub fn podvm(args: &[&str], store: &Path, stdout: Stdio) -> std::process::Output {
    Command::new(env!("CARGO_BIN_EXE_podvm"))
        .args(args)
        .env("PODVM_SPARE_TREE", "0")
        .env("PODVM_STORE", store)
        .stdin(Stdio::null())
        .stdout(stdout)
        .stderr(Stdio::piped())
        .output()
        .expect("podvm runs")
}

/// The blob files of the store that are larger than the manifest and the
/// config: the layer of an image of one file of 4096 bytes.
pub fn layer_file(store: &Path) -> PathBuf {
    let dir = store.join("blobs").join("sha256");
    std::fs::read_dir(&dir)
        .expect("the blobs of the store")
        .filter_map(|e| e.ok())
        .map(|e| e.path())
        .max_by_key(|p| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0))
        .expect("a blob")
}

/// The names in `dir` that a save left: its output and its temporary files.
pub fn left_in(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = std::fs::read_dir(dir)
        .map(|d| {
            d.filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .filter(|n| n.starts_with("out") || n.starts_with(".podvm-save"))
                .collect()
        })
        .unwrap_or_default();
    v.sort();
    v
}

/// A store under `work` with the image `outs:1` of one file of 4096 bytes.
pub fn store_with_image(work: &Path) -> PathBuf {
    let _ = std::fs::remove_dir_all(work);
    let store = work.join("store");
    std::fs::create_dir_all(&store).unwrap();
    let mut b = tar::Builder::new(Vec::new());
    let mut h = tar::Header::new_gnu();
    h.set_size(4096);
    h.set_mode(0o644);
    h.set_cksum();
    b.append_data(&mut h, "f", &[7u8; 4096][..]).unwrap();
    let tar = work.join("f.tar");
    std::fs::write(&tar, b.into_inner().unwrap()).unwrap();
    let i = podvm(
        &["import", tar.to_str().unwrap(), "outs:1"],
        &store,
        Stdio::null(),
    );
    assert!(i.status.success(), "{}", String::from_utf8_lossy(&i.stderr));
    store
}
