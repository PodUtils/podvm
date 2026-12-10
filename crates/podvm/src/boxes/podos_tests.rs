//! TODO/cli.md T-2308: the check of a directory of the podos set. One
//! table: each fault of a file has one rule and one line that names the
//! file and the pinned and the found values. No test downloads.

use std::path::{Path, PathBuf};

use super::podos_check::{check, Fault, Member, Set};

fn hex(bytes: &[u8]) -> String {
    use sha2::Digest;
    sha2::Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// A new directory that no other test and no other run takes.
fn scratch() -> PathBuf {
    use std::sync::atomic::{AtomicU64, Ordering};
    static N: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos())
        .unwrap_or(0);
    let n = N.fetch_add(1, Ordering::Relaxed);
    let d = std::env::temp_dir().join(format!("podvm-t2308-{}-{nanos:x}-{n}", std::process::id()));
    std::fs::create_dir(&d).unwrap();
    d
}

fn member(asset: &str, body: &[u8]) -> Member {
    Member {
        asset: asset.to_string(),
        url: format!("https://example.invalid/{asset}"),
        sha256: hex(body),
        bytes: body.len() as u64,
    }
}

/// A set of two fixture files and its pins; `sums` is the text of
/// SHA256SUMS.
fn fixture(dir: &Path, image: &[u8], sums: &[u8]) -> Set {
    std::fs::write(dir.join("box.oci.tar"), image).unwrap();
    std::fs::write(dir.join("SHA256SUMS"), sums).unwrap();
    Set {
        release: "podos-test".to_string(),
        sums: member("SHA256SUMS", sums),
        oci: member("box.oci.tar", image),
    }
}

#[test]
fn the_check_of_a_podos_set_refuses_each_fault_by_the_name_of_the_file() {
    let image: &[u8] = b"the bytes of an OCI archive";
    let good_sums = format!("{}  box.oci.tar\n", hex(image));
    let other = hex(b"another archive");
    // (case, a change of the directory or of the pins, the fault)
    type Change = fn(&Path, &mut Set);
    let cases: &[(&str, Change, &str)] = &[
        ("good", |_, _| {}, ""),
        (
            "one changed byte",
            |d, _| {
                let mut b = std::fs::read(d.join("box.oci.tar")).unwrap();
                b[3] ^= 1;
                std::fs::write(d.join("box.oci.tar"), b).unwrap();
            },
            "digest",
        ),
        (
            "wrong length",
            |d, _| {
                let mut b = std::fs::read(d.join("box.oci.tar")).unwrap();
                b.push(b'x');
                std::fs::write(d.join("box.oci.tar"), b).unwrap();
            },
            "length",
        ),
        (
            "missing file",
            |d, _| std::fs::remove_file(d.join("box.oci.tar")).unwrap(),
            "missing",
        ),
        (
            "missing SHA256SUMS",
            |d, _| std::fs::remove_file(d.join("SHA256SUMS")).unwrap(),
            "missing",
        ),
        (
            "a directory in place of the file",
            |d, _| {
                std::fs::remove_file(d.join("box.oci.tar")).unwrap();
                std::fs::create_dir(d.join("box.oci.tar")).unwrap();
            },
            "unreadable",
        ),
        (
            "SHA256SUMS disagrees with the pin",
            |d, set| {
                let text = format!("{}  box.oci.tar\n", hex(b"another archive"));
                std::fs::write(d.join("SHA256SUMS"), &text).unwrap();
                set.sums = member("SHA256SUMS", text.as_bytes());
            },
            "sums",
        ),
        (
            "SHA256SUMS names no archive",
            |d, set| {
                let text = format!("{}  other.tar\n", hex(b"x"));
                std::fs::write(d.join("SHA256SUMS"), &text).unwrap();
                set.sums = member("SHA256SUMS", text.as_bytes());
            },
            "sums",
        ),
        (
            "SHA256SUMS is not its pin",
            |d, _| std::fs::write(d.join("SHA256SUMS"), b"changed").unwrap(),
            "length",
        ),
    ];
    for (case, change, want) in cases {
        let d = scratch();
        let mut set = fixture(&d, image, good_sums.as_bytes());
        change(&d, &mut set);
        let got = check(&d, &set);
        let kind = match &got {
            Ok(()) => "",
            Err(Fault::Missing(_)) => "missing",
            Err(Fault::Unreadable { .. }) => "unreadable",
            Err(Fault::Length { .. }) => "length",
            Err(Fault::Digest { .. }) => "digest",
            Err(Fault::Sums { .. }) => "sums",
        };
        assert_eq!(kind, *want, "{case}: {got:?}");
        if let Err(f) = &got {
            let line = f.line();
            assert!(!line.contains('\n'), "{case}: {line}");
            let named = ["box.oci.tar", "SHA256SUMS"]
                .iter()
                .any(|n| line.contains(n));
            assert!(named, "{case}: the line names no file: {line}");
        }
        match &got {
            Err(Fault::Digest { pinned, found, .. }) => {
                let line = got.as_ref().unwrap_err().line();
                assert_eq!(pinned, &set.oci.sha256, "{case}");
                assert!(
                    line.contains(pinned) && line.contains(found),
                    "{case}: {line}"
                );
            }
            Err(Fault::Sums { pinned, found, .. })
                if *case == "SHA256SUMS disagrees with the pin" =>
            {
                assert_eq!((pinned, found), (&set.oci.sha256, &other), "{case}");
            }
            _ => {}
        }
        std::fs::remove_dir_all(&d).unwrap();
    }
}

#[test]
fn the_pinned_set_has_sha256sums_and_the_archive_of_this_architecture() {
    let set = Set::pinned().unwrap();
    assert_eq!(set.sums.asset, "SHA256SUMS");
    let arch = match std::env::consts::ARCH {
        "aarch64" => "arm64",
        _ => "amd64",
    };
    assert_eq!(set.oci.asset, format!("agent-box-{arch}.oci.tar"));
    assert!(set.oci.url.contains(&set.release), "{}", set.oci.url);
    // The digest of the set is the digest of podos for its files.
    assert_eq!(set.digest().len(), 64);
    assert_eq!(set.digest(), Set::pinned().unwrap().digest());
}
