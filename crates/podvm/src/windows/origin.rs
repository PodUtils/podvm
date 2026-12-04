//! The origin of a Windows download: podvm's HTTP client for
//! `pod_guest::fetch::store` (podcrates `v0.45.0`, podcrates@T-590).
//!
//! TODO/machine.md T-1862: each GET after the first carries
//! `Range: bytes=N-`, so a download of gigabytes that breaks resumes where
//! it broke. `store` decides the tries, checks the `206`, and keeps the
//! partial file beside the destination. The body prints one progress line
//! on stderr for each twentieth of the object.

use std::io::Read;

use podvm_image::net::{Body, Refusal};
use podvm_windows::fetch::{Origin, Reply};

/// The tries of one download: the first GET and each resume.
pub(crate) const TRIES: u32 = 5;

/// One URL, through the proxy of the environment, with the redirects
/// followed (`super::setup::FETCH_LIMITS`).
pub(crate) struct Http {
    pub(crate) url: String,
}

impl Origin for Http {
    type Body = Progress<Body>;

    fn get(&mut self, from: u64) -> std::io::Result<Reply<Progress<Body>>> {
        let range = [("Range", format!("bytes={from}-"))];
        let headers: &[(&str, String)] = if from > 0 { &range } else { &[] };
        // TODO/machine.md T-2217: a status of 400 or more is a reply, not a
        // break. `store` reads it: a `416` to a resume with the whole
        // object in the partial file ends the transfer, a `416` with
        // another size starts again from zero, a `404` refuses, a `503` is
        // one more try. Only a request with no answer is a break.
        let body = match super::setup::send(&self.url, headers, super::setup::FETCH_LIMITS) {
            Ok(body) => body,
            Err(Refusal::Status(body)) => *body,
            Err(e) => return Err(std::io::Error::other(e.to_string())),
        };
        let length = body
            .header("Content-Length")
            .and_then(|v| v.trim().parse::<u64>().ok());
        let range = body.header("Content-Range").map(str::to_string);
        let status = body.status();
        // The size of the object: the part of a `206` starts at `from`.
        // Another status carries no part of the object.
        let total = match status {
            206 => length.map(|l| from + l),
            200 => length,
            _ => None,
        };
        Ok(Reply {
            status,
            length,
            range,
            body: Progress::new(body, if status == 206 { from } else { 0 }, total),
        })
    }
}

/// A body that counts the bytes of the whole object and prints a line at
/// each step.
pub(crate) struct Progress<R> {
    inner: R,
    seen: u64,
    total: Option<u64>,
    next: u64,
    step: u64,
}

impl<R> Progress<R> {
    pub(crate) fn new(inner: R, seen: u64, total: Option<u64>) -> Progress<R> {
        let step = total.map(|t| t / 20).unwrap_or(0).max(8 << 20);
        Progress {
            inner,
            seen,
            total,
            next: seen + step,
            step,
        }
    }
}

/// The line of a step, in MiB.
pub(crate) fn line(seen: u64, total: Option<u64>) -> String {
    let mib = |b: u64| b / (1 << 20);
    match total {
        Some(t) => format!("podvm: {} MiB of {} MiB", mib(seen), mib(t)),
        None => format!("podvm: {} MiB", mib(seen)),
    }
}

impl<R: Read> Read for Progress<R> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        let n = self.inner.read(buf)?;
        self.seen += n as u64;
        if self.seen >= self.next {
            eprintln!("{}", line(self.seen, self.total));
            self.next = self.seen + self.step;
        }
        Ok(n)
    }
}

/// TODO/machine.md T-1863: a `ReadAt` over HTTP Range requests, for the
/// UDF directory of an ISO. Each read is one GET of the bytes it needs.
pub(crate) struct RangeRead {
    pub(crate) url: String,
}

impl podvm_windows::udf::ReadAt for RangeRead {
    fn read_at(&mut self, offset: u64, buf: &mut [u8]) -> std::io::Result<()> {
        if buf.is_empty() {
            return Ok(());
        }
        let last = offset + buf.len() as u64 - 1;
        let headers = [("Range", format!("bytes={offset}-{last}"))];
        let mut body = super::setup::get(&self.url, &headers, super::setup::FETCH_LIMITS)
            .map_err(std::io::Error::other)?;
        if body.status() != 206 {
            return Err(std::io::Error::other(format!(
                "{}: the origin answered {} to a range request",
                self.url,
                body.status()
            )));
        }
        body.read_exact(buf)
    }
}

/// TODO/machine.md T-1863: one byte range of an object, served to
/// `fetch::store` as the whole object: the first GET answers 200 with the
/// length of the range, and each resume answers 206 inside it.
pub(crate) struct Extent {
    pub(crate) url: String,
    pub(crate) range: std::ops::Range<u64>,
}

impl Origin for Extent {
    type Body = Progress<Body>;

    fn get(&mut self, from: u64) -> std::io::Result<Reply<Progress<Body>>> {
        let len = self.range.end - self.range.start;
        let (start, last) = (self.range.start + from, self.range.end - 1);
        let headers = [("Range", format!("bytes={start}-{last}"))];
        let body = super::setup::get(&self.url, &headers, super::setup::FETCH_LIMITS)
            .map_err(std::io::Error::other)?;
        if body.status() != 206 {
            return Err(std::io::Error::other(format!(
                "{}: the origin answered {} to a range request",
                self.url,
                body.status()
            )));
        }
        let (status, range) = if from == 0 {
            (200, None)
        } else {
            (206, Some(format!("bytes {from}-{}/{len}", len - 1)))
        };
        Ok(Reply {
            status,
            length: Some(len - from),
            range,
            body: Progress::new(body, from, Some(len)),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{BufRead, BufReader, Write};

    /// TODO/machine.md T-1862: the second GET of the HTTP origin carries
    /// the range, against a server on the loopback.
    #[test]
    fn windows_origin_sends_a_range_on_a_resume() {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            for _ in 0..2 {
                let Ok((s, _)) = l.accept() else { return };
                let mut r = BufReader::new(s.try_clone().unwrap());
                let mut head = Vec::new();
                loop {
                    let mut h = String::new();
                    if r.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                        break;
                    }
                    head.push(h.trim_end().to_string());
                }
                let range = head
                    .iter()
                    .any(|h| h.to_ascii_lowercase().starts_with("range: bytes=4-"));
                let _ = tx.send(range);
                let mut s = s;
                let reply = if range {
                    "HTTP/1.1 206 Partial Content\r\nContent-Length: 4\r\nContent-Range: bytes 4-7/8\r\n\r\nefgh"
                } else {
                    "HTTP/1.1 200 OK\r\nContent-Length: 8\r\n\r\nabcdefgh"
                };
                let _ = s.write_all(reply.as_bytes());
            }
        });
        let mut o = Http {
            url: format!("http://127.0.0.1:{port}/medium.iso"),
        };
        let first = o.get(0).unwrap();
        assert_eq!(first.status, 200);
        assert!(!rx.recv().unwrap(), "the first GET carries a range");
        let mut second = o.get(4).unwrap();
        assert!(rx.recv().unwrap(), "the resume carries no range");
        assert_eq!(second.status, 206);
        let mut rest = String::new();
        second.body.read_to_string(&mut rest).unwrap();
        assert_eq!(rest, "efgh");
    }

    /// The log of a server: each range asked and the bytes sent.
    type Log = std::sync::Arc<std::sync::Mutex<Vec<(Option<String>, usize)>>>;

    /// A server on the loopback for an object of `whole`: a GET with no
    /// range gets `200` and the object; a GET with `Range: bytes=N-` past
    /// the end gets `416`, with `Content-Range: bytes */LEN` when `range`.
    /// Each request writes its range (or `None`) and the count of the
    /// bytes of the object that it sent to the log.
    fn serve_416(whole: &'static [u8], range: bool) -> (u16, Log) {
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        let log = std::sync::Arc::new(std::sync::Mutex::new(Vec::new()));
        let log2 = log.clone();
        std::thread::spawn(move || {
            while let Ok((s, _)) = l.accept() {
                let mut r = BufReader::new(s.try_clone().unwrap());
                let mut asked = None;
                loop {
                    let mut h = String::new();
                    if r.read_line(&mut h).unwrap_or(0) == 0 || h == "\r\n" {
                        break;
                    }
                    let h = h.trim_end();
                    if h.to_ascii_lowercase().starts_with("range:") {
                        asked = Some(h[6..].trim().to_string());
                    }
                }
                let mut s = s;
                let (head, body): (String, &[u8]) = match &asked {
                    None => (
                        format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\n", whole.len()),
                        whole,
                    ),
                    Some(_) if range => (
                        format!(
                            "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Range: bytes */{}\r\nContent-Length: 0\r\n",
                            whole.len()
                        ),
                        &[],
                    ),
                    Some(_) => (
                        "HTTP/1.1 416 Range Not Satisfiable\r\nContent-Length: 0\r\n".to_string(),
                        &[],
                    ),
                };
                log2.lock().unwrap().push((asked, body.len()));
                let _ = s.write_all(format!("{head}Connection: close\r\n\r\n").as_bytes());
                let _ = s.write_all(body);
            }
        });
        (port, log)
    }

    /// TODO/machine.md T-2217: the HTTP origin gives a `416` to `store` as
    /// a reply. A partial file of the whole length ends with no transfer
    /// when its bytes are the pin, refuses by the digest when they are
    /// not, and a `416` with no `Content-Range` starts again from zero.
    #[test]
    fn windows_origin_gives_a_416_to_the_store() {
        use podvm_windows::fetch::{partial, refusal, store, Refusal};
        const WHOLE: &[u8] = b"abcdefgh";
        let pin = crate::machine::guest::kernel::sha256_hex(WHOLE);
        type Requests = &'static [(Option<&'static str>, usize)];
        // (case, partial file, Content-Range on the 416, the store
        // succeeds, the requests with the bytes of the object they sent)
        let cases: [(&str, &[u8], bool, bool, Requests); 3] = [
            (
                "whole partial file of the pinned bytes",
                WHOLE,
                true,
                true,
                &[(Some("bytes=8-"), 0)],
            ),
            (
                "whole partial file of other bytes",
                b"abcdefgX",
                true,
                false,
                &[(Some("bytes=8-"), 0)],
            ),
            (
                "416 with no Content-Range",
                WHOLE,
                false,
                true,
                &[(Some("bytes=8-"), 0), (None, 8)],
            ),
        ];
        for (what, part, range, ok, want) in cases {
            let d = std::env::temp_dir().join(format!(
                "podvm-origin-416-{}-{}",
                std::process::id(),
                what.replace(' ', "-")
            ));
            let _ = std::fs::remove_dir_all(&d);
            std::fs::create_dir_all(&d).unwrap();
            let dest = d.join("object");
            std::fs::write(partial(&dest), part).unwrap();
            let (port, log) = serve_416(WHOLE, range);
            let mut o = Http {
                url: format!("http://127.0.0.1:{port}/object"),
            };
            let ceiling = podvm_windows::Ceiling {
                max_bytes: u64::MAX,
                fsize: u64::MAX,
            };
            let got = store(&mut o, &dest, Some(&pin), ceiling, TRIES);
            let log = log.lock().unwrap().clone();
            let seen: Vec<(Option<&str>, usize)> =
                log.iter().map(|(r, n)| (r.as_deref(), *n)).collect();
            assert_eq!(seen, want, "{what}");
            match got {
                Ok(digest) => {
                    assert!(ok, "{what}: the store succeeded");
                    assert_eq!(digest, pin, "{what}");
                    assert_eq!(std::fs::read(&dest).unwrap(), WHOLE, "{what}");
                }
                Err(f) => {
                    assert!(!ok, "{what}: {f}");
                    assert!(
                        matches!(refusal(&f), Some(Refusal::Digest { .. })),
                        "{what}: {f}"
                    );
                    assert!(!dest.exists(), "{what}");
                }
            }
            assert!(!partial(&dest).exists(), "{what}: the partial file stayed");
            let _ = std::fs::remove_dir_all(&d);
        }
    }

    #[test]
    fn windows_origin_progress_line_names_the_mib() {
        assert_eq!(line(3 << 20, Some(10 << 20)), "podvm: 3 MiB of 10 MiB");
        assert_eq!(line(3 << 20, None), "podvm: 3 MiB");
    }
}
