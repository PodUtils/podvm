//! A layer blob that changed in the store refuses `run` with the line of a
//! damaged blob (TODO/cli.md T-2263, QA-B46-12), with the helpers of
//! `store_gates.rs`.

use super::{
    fresh_tmp, manifest_and_layer, run, text, write_ustar, DEADLINE, EXIT_RUNTIME_ERROR, SERIAL,
};

/// TODO/cli.md T-2263 (QA-B46-12): one table of the changes of a layer
/// blob. Whether the change stops the read of the layer (a header that does
/// not parse) or not (other bytes of a file), `run` exits 125 with one line
/// that names the image, the blob, the expected digest and the computed
/// one, and leaves no tree of the image in the store.
#[test]
fn run_refuses_a_damaged_layer_with_the_digests_and_leaves_no_tree() {
    let _lock = SERIAL.lock().unwrap_or_else(|e| e.into_inner());
    // (the change, the offset of the byte that changes)
    let rows = [
        ("the checksum of the tar header (the read stops)", 148usize),
        ("a byte of the file (the read goes on)", 512usize),
    ];
    let name = "damaged-layer:latest";
    for (change, offset) in rows {
        let work = fresh_tmp("damagedlayer");
        let store = work.join("store");
        std::fs::create_dir_all(&store).expect("create the store");
        let tar = work.join("rootfs.tar");
        write_ustar(&tar, "hello.txt", b"hi\n");
        let out = run(&["import", &tar.to_string_lossy(), name], &store, DEADLINE);
        assert_eq!(
            out.status.code(),
            Some(0),
            "{change}: import: {}",
            text(&out.stderr)
        );
        let (_, layer, _, digest) = manifest_and_layer(&store, name);
        let mut bytes = std::fs::read(&layer).expect("read the layer");
        bytes[offset] ^= 0x5a;
        // The blob files are read-only; replace the file.
        std::fs::remove_file(&layer).expect("remove the blob");
        std::fs::write(&layer, &bytes).expect("write the blob");
        let out = run(&["run", "--rm", name, "true"], &store, DEADLINE);
        let stderr = text(&out.stderr);
        assert_eq!(
            out.status.code(),
            Some(EXIT_RUNTIME_ERROR),
            "{change}: {stderr:?}"
        );
        let line = stderr
            .lines()
            .find(|l| l.starts_with("podvm run:"))
            .unwrap_or_else(|| panic!("{change}: no line of run: {stderr:?}"));
        assert!(
            line.contains(name)
                && line.contains(&format!("the blob {digest} in the store is damaged"))
                && line.contains("its bytes hash to sha256:"),
            "{change}: the line: {line:?}"
        );
        let trees = std::fs::read_dir(store.join("rootfs"))
            .map(|d| d.count())
            .unwrap_or(0);
        assert_eq!(trees, 0, "{change}: a tree of the image stays");
        let _ = std::fs::remove_dir_all(&work);
    }
}
