//! A GitHub release through `gh`, with the public URL as the fallback
//! (TODO/cli.md T-1667, issue 188).
//!
//! The rule: podvm fetches a release asset with `gh release download`, so
//! a host with a `gh` login gets its own rate limit. Where that call fails
//! (no `gh`, a rejected token, an answer over the pinned length), podvm
//! takes the public URL. podvm does not ask `gh auth status` first: a host
//! can be logged in and still be refused, and a host with no login can
//! still download a public asset.
//!
//! [`Gh`] is a [`Source`] of `pod_release::tool` (podcrates T-2325,
//! PodUtils/podvm#752): `gh` writes into the new file of the crate, and the
//! crate checks the length and the SHA-256 of the pin and places the
//! members as for the bytes of a URL, under the lock of the tool. Other
//! bytes of `gh` end the fetch; no URL follows.

use std::io::{Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use pod_release::tool::{Asset, Source};

/// One asset of a release.
#[derive(Debug)]
pub struct Release {
    pub repo: &'static str,
    pub tag: String,
    pub asset: String,
}

/// The program `gh` (its name or path) as the source of the bytes of
/// `release`.
pub struct Gh<'a> {
    pub release: &'a Release,
    pub program: &'a str,
}

impl Source for Gh<'_> {
    /// No `gh` gives no bytes. Each other failure of `gh` is named on
    /// stderr before the URL, and is the `why` of the crate.
    fn give(&self, asset: &Asset, into: &Path) -> Result<bool, String> {
        let r = self.release;
        let why = match self.download(asset.bytes, into) {
            Ok(Some(())) => return Ok(true),
            Ok(None) => return Ok(false),
            Err(why) => why,
        };
        eprintln!(
            "podvm: {}: {why}; podvm takes the public URL (TODO/cli.md T-1667)",
            r.asset
        );
        Err(why)
    }
}

impl Gh<'_> {
    /// `gh release download` into the new file `into`, at most `max`
    /// bytes. `None` where `gh` is not there.
    fn download(&self, max: u64, into: &Path) -> Result<Option<()>, String> {
        let (gh, r) = (self.program, self.release);
        let child = Command::new(gh)
            .args(["release", "download", &r.tag, "-R", r.repo])
            .args(["-p", &r.asset, "-O", "-"])
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();
        let mut child = match child {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(format!("{gh} did not start: {e}")),
            Ok(c) => c,
        };
        // The first line of stderr, read beside stdout: a full pipe of
        // stderr does not stop `gh`.
        let err = child.stderr.take().map(|mut e| {
            std::thread::spawn(move || {
                let mut head = Vec::new();
                let _ = (&mut e).take(4096).read_to_end(&mut head);
                let _ = std::io::copy(&mut e, &mut std::io::sink());
                head
            })
        });
        let copied = (|| -> std::io::Result<u64> {
            use std::os::unix::fs::OpenOptionsExt;
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o600)
                .open(into)?;
            let out = child.stdout.take().ok_or(std::io::ErrorKind::BrokenPipe)?;
            let n = std::io::copy(&mut out.take(max + 1), &mut file)?;
            file.flush()?;
            Ok(n)
        })();
        let over = !matches!(copied, Ok(n) if n <= max);
        if over {
            let _ = child.kill();
        }
        let status = child.wait();
        let head = err.and_then(|t| t.join().ok()).unwrap_or_default();
        match (copied, status) {
            (Err(e), _) => Err(format!("{}: {e}", into.display())),
            (Ok(n), _) if n > max => Err(format!("{gh} gave more than the pinned {max} bytes")),
            (Ok(_), Err(e)) => Err(format!("{gh}: {e}")),
            (Ok(_), Ok(s)) if !s.success() => Err(format!(
                "{gh} release download exited {}: {}",
                s.code().unwrap_or(-1),
                String::from_utf8_lossy(&head)
                    .lines()
                    .next()
                    .unwrap_or("")
                    .trim()
                    .chars()
                    .take(160)
                    .collect::<String>()
            )),
            (Ok(_), Ok(_)) => Ok(Some(())),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One rule for each answer of `gh`: bytes within the pinned length
    /// are given; no `gh` gives nothing; a failure, a rejected token or an
    /// answer over the length is an error that names the cause, and the
    /// URL follows.
    #[test]
    fn gh_gives_the_bytes_or_hands_over_to_the_url() {
        use std::os::unix::fs::PermissionsExt;
        let r = Release {
            repo: "owner/repo",
            tag: "v1".into(),
            asset: "a.tar.xz".into(),
        };
        let d = std::env::temp_dir().join(format!("podvm-gh-{}", crate::unkernel::run_id()));
        std::fs::create_dir_all(&d).unwrap();
        let asset = |bytes| Asset::file("x86_64", "https://h/a", &"0".repeat(64), bytes);
        // The planted gh prints its arguments: the call names the tag, the
        // repository and the asset, and writes to standard output.
        let args = "release download v1 -R owner/repo -p a.tar.xz -O - ";
        for (case, body, max, want) in [
            ("works", "printf '%s ' \"$@\"", 1 << 20, Ok(Some(args))),
            (
                "rejected",
                "echo 'HTTP 401: Bad credentials' >&2; exit 1",
                1 << 20,
                Err("release download exited 1: HTTP 401: Bad credentials"),
            ),
            (
                "over",
                "printf '%s ' \"$@\"",
                4,
                Err("gave more than the pinned 4 bytes"),
            ),
            ("absent", "", 1, Ok(None)),
        ] {
            let gh = d.join(format!("gh-{case}"));
            if !body.is_empty() {
                std::fs::write(&gh, format!("#!/bin/sh\n{body}\n")).unwrap();
                std::fs::set_permissions(&gh, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
            let into = d.join(format!("{case}.given"));
            let src = Gh {
                release: &r,
                program: gh.to_str().unwrap(),
            };
            let got = src.give(&asset(max), &into);
            match want {
                Ok(Some(text)) => {
                    assert_eq!(got, Ok(true), "{case}");
                    assert_eq!(std::fs::read_to_string(&into).unwrap(), text, "{case}");
                }
                Ok(None) => assert_eq!(got, Ok(false), "{case}"),
                Err(says) => {
                    let e = got.unwrap_err();
                    assert!(e.contains(says) && !e.contains('\n'), "{case}: {e}");
                }
            }
        }
        let _ = std::fs::remove_dir_all(&d);
    }
}
