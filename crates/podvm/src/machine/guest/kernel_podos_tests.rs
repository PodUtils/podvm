use super::*;
use crate::machine::guest::arch::TABLE;

fn tmp(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "podvm-podos-{tag}-{}",
        crate::machine::guest::init::nonce().unwrap()
    ));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// One rule for each row of the table of architectures: its endpoint is a
/// file of the pinned podos release in `pod-services`, with a SHA-256 of
/// 64 lower-case hex digits and a length above zero, and no two rows share
/// a file.
#[test]
fn each_guest_kernel_is_a_pin_of_pod_services() {
    let rel = release();
    assert!(
        rel.starts_with("kernels-") || rel.starts_with("podos-"),
        "{rel}"
    );
    let mut seen = std::collections::BTreeSet::new();
    for s in TABLE {
        let p = pin(s.podos).unwrap_or_else(|e| panic!("{}: {e}", s.oci));
        assert!(
            p.url
                .starts_with("https://github.com/PodUtils/podos/releases/download/")
                && p.url.contains(rel),
            "{}: {}",
            s.oci,
            p.url
        );
        assert_eq!(p.sha256.len(), 64, "{}", s.oci);
        assert!(p.bytes > 1 << 20, "{}: {} bytes", s.oci, p.bytes);
        assert!(seen.insert(p.endpoint), "{} twice", p.endpoint);
        assert!(path(Path::new("/s"), &p)
            .display()
            .to_string()
            .ends_with(&format!("{}-{}", p.endpoint, &p.sha256[..16])));
    }
    assert!(pin("no-such-kernel")
        .unwrap_err()
        .contains("no-such-kernel"));
}

/// An origin that answers with one status and no body.
struct Status(u16);

impl Origin for Status {
    type Body = std::io::Empty;
    fn get(&mut self, _from: u64) -> std::io::Result<pod_guest::fetch::Reply<std::io::Empty>> {
        Ok(pod_guest::fetch::Reply {
            status: self.0,
            length: Some(0),
            range: None,
            body: std::io::empty(),
        })
    }
}

/// An origin that cannot be reached.
struct Down;

impl Origin for Down {
    type Body = std::io::Empty;
    fn get(&mut self, _from: u64) -> std::io::Result<pod_guest::fetch::Reply<std::io::Empty>> {
        Err(std::io::Error::other("connection refused by the proxy"))
    }
}

/// An origin of `bytes` as a server of ranges: `200` from zero, `206`
/// from inside, and past the end `416` with the size of the object, as
/// the HTTP origin of podvm gives it (TODO/machine.md T-2217).
struct Ranged(Vec<u8>);

impl Origin for Ranged {
    type Body = std::io::Cursor<Vec<u8>>;
    fn get(
        &mut self,
        from: u64,
    ) -> std::io::Result<pod_guest::fetch::Reply<std::io::Cursor<Vec<u8>>>> {
        let len = self.0.len() as u64;
        if from >= len {
            return Ok(pod_guest::fetch::Reply {
                status: 416,
                length: Some(0),
                range: Some(format!("bytes */{len}")),
                body: std::io::Cursor::new(Vec::new()),
            });
        }
        let rest = self.0[from as usize..].to_vec();
        Ok(pod_guest::fetch::Reply {
            status: if from == 0 { 200 } else { 206 },
            length: Some(rest.len() as u64),
            range: (from > 0).then(|| format!("bytes {from}-{}/{len}", len - 1)),
            body: std::io::Cursor::new(rest),
        })
    }
}

/// One table for the edges of the fetch: the pinned bytes land; bytes of
/// another SHA-256 (the planted bad hash), more bytes than the pin and a
/// short body refuse the run with one line and leave no file; an origin
/// that cannot be reached and a status are the second path. Each line
/// names the URL. A partial file of other bytes that the resume completes
/// is the planted bad hash of the store. A whole partial file gets 416 at
/// its resume: the pinned bytes land with no transfer, and other bytes are
/// the planted bad hash (T-2217).
#[test]
fn a_planted_bad_hash_refuses_and_an_unreachable_release_takes_the_second_path() {
    let good = b"podos kernel bytes".to_vec();
    let p = Pin {
        endpoint: "test-kernel",
        url: "https://example.invalid/test-kernel".to_string(),
        sha256: Box::leak(super::super::kernel::sha256_hex(&good).into_boxed_str()),
        bytes: good.len() as u64,
    };
    let bad = b"podos kernel bytez".to_vec();
    let long = b"podos kernel bytes and more".to_vec();
    type Want = Result<(), (bool, &'static str)>;
    let stream = |b: &[u8]| {
        let len = b.len() as u64;
        pod_guest::fetch::Stream::new(std::io::Cursor::new(b.to_vec()), Some(len))
    };
    type Run<'a> = Box<dyn Fn(&Path) -> Result<PathBuf, Fetch> + 'a>;
    let cases: Vec<(&str, Run, Want)> = vec![
        (
            "pinned bytes",
            Box::new(|d| fetch_from(&mut stream(&good), d, &p, u64::MAX)),
            Ok(()),
        ),
        (
            "planted bad hash",
            Box::new(|d| fetch_from(&mut stream(&bad), d, &p, u64::MAX)),
            Err((true, "sha256 mismatch")),
        ),
        (
            "too many bytes",
            Box::new(|d| fetch_from(&mut stream(&long), d, &p, u64::MAX)),
            Err((true, "ceiling")),
        ),
        (
            "planted partial file",
            Box::new(|d| {
                std::fs::write(pod_guest::fetch::partial(&path(d, &p)), [0u8; 6]).unwrap();
                fetch_from(&mut Ranged(good.clone()), d, &p, u64::MAX)
            }),
            Err((true, "sha256 mismatch")),
        ),
        (
            "whole partial file of the pinned bytes",
            Box::new(|d| {
                std::fs::write(pod_guest::fetch::partial(&path(d, &p)), &good).unwrap();
                fetch_from(&mut Ranged(good.clone()), d, &p, u64::MAX)
            }),
            Ok(()),
        ),
        (
            "whole partial file of other bytes",
            Box::new(|d| {
                std::fs::write(
                    pod_guest::fetch::partial(&path(d, &p)),
                    vec![0u8; good.len()],
                )
                .unwrap();
                fetch_from(&mut Ranged(good.clone()), d, &p, u64::MAX)
            }),
            Err((true, "sha256 mismatch")),
        ),
        (
            "partial file over the pin",
            Box::new(|d| {
                std::fs::write(pod_guest::fetch::partial(&path(d, &p)), &long).unwrap();
                fetch_from(&mut Ranged(good.clone()), d, &p, u64::MAX)
            }),
            Ok(()),
        ),
        (
            "unreachable",
            Box::new(|d| fetch_from(&mut Down, d, &p, u64::MAX)),
            Err((false, "connection refused")),
        ),
        (
            "not found",
            Box::new(|d| fetch_from(&mut Status(404), d, &p, u64::MAX)),
            Err((false, "404")),
        ),
    ];
    for (what, run, want) in cases {
        let d = tmp("fetch");
        let got = run(&d);
        match (want, got) {
            (Ok(()), Ok(f)) => {
                assert_eq!(std::fs::read(&f).unwrap(), good, "{what}");
                assert_eq!(held(&f, &p), Held::Good, "{what}");
            }
            (Err((refused, word)), Err(e)) => {
                assert_eq!(matches!(e, Fetch::Refused(_)), refused, "{what}: {e:?}");
                let line = e.line();
                assert!(
                    line.contains(word) && line.contains(&p.url) && !line.contains('\n'),
                    "{what}: {line}"
                );
                assert_eq!(held(&path(&d, &p), &p), Held::Absent, "{what}");
                if refused {
                    let part = pod_guest::fetch::partial(&path(&d, &p));
                    assert!(!part.exists(), "{what}: {}", part.display());
                }
            }
            (w, g) => panic!("{what}: want {w:?}, got {g:?}"),
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}

/// A file of the store is good only with the pinned length and SHA-256:
/// a cut file and a file of the same length with other bytes are damaged.
#[test]
fn a_damaged_kernel_of_the_store_is_not_held() {
    let d = tmp("held");
    let good = b"abcdef".to_vec();
    let p = Pin {
        endpoint: "k",
        url: "https://example.invalid/k".to_string(),
        sha256: Box::leak(super::super::kernel::sha256_hex(&good).into_boxed_str()),
        bytes: 6,
    };
    let f = path(&d, &p);
    assert_eq!(held(&f, &p), Held::Absent);
    for (bytes, good_file) in [(&b"abcdef"[..], true), (b"abc", false), (b"abcdeg", false)] {
        std::fs::write(&f, bytes).unwrap();
        let h = held(&f, &p);
        assert_eq!(h == Held::Good, good_file, "{bytes:?}: {h:?}");
    }
    let _ = std::fs::remove_dir_all(&d);
}
