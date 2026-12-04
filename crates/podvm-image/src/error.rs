//! One typed error for the crate, converted at the boundary.
//!
//! `docs/conventions/code.md`: typed errors, never a bare string, and never an
//! error swallowed silently. Every variant here carries enough to name the
//! thing that failed without the caller re-deriving it.

use std::fmt;

// ⛔ **THE CODES ARE `podvm_probe::exit`'S AND ARE NOT DECLARED HERE.**
// [`TODO/cli.md`](../../../TODO/cli.md) T-0802: they were written out in three
// files and two of them had already diverged. That module carries the table, the
// measurement that produced it and the reason 125 and 1 are different answers.
pub use podvm_probe::exit::{
    EXIT_CANNOT_INVOKE, EXIT_CLI_ERROR, EXIT_FLAG_ERROR, EXIT_NOT_FOUND, EXIT_RUNTIME_ERROR,
};

#[derive(Debug)]
pub enum Error {
    /// The caller wrote something this crate cannot act on.
    Usage(String),
    /// A reference that does not parse, with what was wrong.
    Reference(String),
    /// ⛔ `TODO/image.md` T-0201: a registry offering only `http://` is a named
    /// refusal, not a downgrade. tcp/80 egress hangs on the studied runtime, so
    /// a fallback that exists to improve reliability makes the failure untimed.
    PlainHttpRefused(String),
    /// Transport, DNS, TLS, or a status this client will not act on.
    /// ⭐ TODO/image.md T-1420. A transport failure names its host once, in
    /// `detail` as `<host>: <lowercase cause>: <chain>`, with `what` carrying
    /// only the path. The renderer below keeps both on one line until `-v`
    /// exists to hold the chain (T-1416); nothing is dropped to get there.
    Http { what: String, detail: String },
    /// ⛔ `TODO/image.md` T-0202: computed and declared digests differ. Both are
    /// named, because "digest mismatch" alone cannot be acted on.
    DigestMismatch {
        what: String,
        want: String,
        got: String,
    },
    /// ⛔ `TODO/image.md` T-0203: the destination, the free amount, the required
    /// amount and the unit, so the message can be acted on without a second
    /// command. The mistake this exists to avoid is in the corpus at
    /// `references/mhx__dwarfs/tree/src/utility/filesystem_extractor.cpp:544-552`.
    NoSpace(String),
    /// A malformed or unsupported OCI document, naming the media type.
    Oci(String),
    /// An index with no manifest for the wanted platform: the want and the
    /// offered platform words, comma-joined. Typed (not an `Oci` string)
    /// so `pull -a` can skip the tag deliberately while a single-tag pull
    /// still fails on it (TODO/cli.md T-1331).
    NoPlatform { want: String, offered: String },
    /// The store, its layout, or a lock.
    Store(String),
    /// Anything the filesystem refused, with the path.
    Io {
        path: String,
        source: std::io::Error,
    },
    /// A reference that named nothing this store holds.
    NoSuchImage(String),
    /// A failure of `pod-oci` (PodUtils/podcrates): a reference, a digest,
    /// a platform, a host, a registry or a document, with its stage and its
    /// class. ⚠ A value the caller wrote (`Class::Usage`) is docker's 1, as
    /// `Reference` and `Usage` are; anything else is a runtime error.
    Image(pod_core::Failure),
}

/// The typed causes of `pod-oci` keep their variants here: `pull -a` skips
/// a tag on `NoPlatform`, and a digest mismatch names both digests.
impl From<pod_core::Failure> for Error {
    fn from(f: pod_core::Failure) -> Error {
        match pod_oci::refusal(&f) {
            Some(pod_oci::Refusal::NoPlatform { want, offered }) => Error::NoPlatform {
                want: want.clone(),
                offered: offered_list(offered),
            },
            Some(pod_oci::Refusal::Digest { what, want, got }) => Error::DigestMismatch {
                what: what.clone(),
                want: want.clone(),
                got: got.clone(),
            },
            // TODO/image.md T-1842: a bad host of the caller (podcrates
            // `v0.45.0`) keeps its class, so a usage error exits 1.
            Some(pod_oci::Refusal::Host { .. }) | None => Error::Image(f),
        }
    }
}

impl Error {
    pub fn io(path: impl Into<String>, source: std::io::Error) -> Error {
        Error::Io {
            path: path.into(),
            source,
        }
    }

    /// The process exit code this error produces.
    ///
    /// ⚠ Every variant here is raised **after** the flags parsed, so the caller
    /// mistakes among them are docker's 1 rather than its 125. A flag error
    /// never reaches this type: it is refused in the parser, which returns
    /// [`EXIT_FLAG_ERROR`] directly.
    pub fn exit_code(&self) -> i32 {
        match self {
            // ⚠ `PlainHttpRefused` is here because it names something the
            // CALLER wrote: `podvm pull http://...`. A registry whose token
            // realm is `http://` is not caller input and is an `Http` error
            // with the same explanation, so the two do not share a code.
            // ⚠ `NoSuchImage` is here because it is a name that resolved to
            // nothing, which docker answers with 1: measured on 2026-09-09,
            // `docker rmi no-such-image` exits 1 where `docker run` on a
            // missing image exits 125. The difference is not the lookup, it is
            // whether the verb was going to RUN something.
            Error::Usage(_)
            | Error::Reference(_)
            | Error::PlainHttpRefused(_)
            | Error::NoSuchImage(_) => EXIT_CLI_ERROR,
            Error::Image(f) if f.class == pod_core::Class::Usage => EXIT_CLI_ERROR,
            _ => EXIT_RUNTIME_ERROR,
        }
    }
}

/// A writer of a line that a terminal shows: each control character of
/// the text but a new line and a tab goes as its escape (`\u{1b}`), so a
/// text of an outside file (the header of a tar, a name, an answer of a
/// registry) cannot move the cursor or hide a part of the line
/// (TODO/cli.md T-2087, OR-B40-22).
pub struct Printable<W>(pub W);

impl<W: fmt::Write> fmt::Write for Printable<W> {
    fn write_str(&mut self, s: &str) -> fmt::Result {
        for c in s.chars() {
            if c.is_control() && c != '\n' && c != '\t' {
                for e in c.escape_default() {
                    self.0.write_char(e)?;
                }
            } else {
                self.0.write_char(c)?;
            }
        }
        Ok(())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use fmt::Write;
        let mut f = Printable(f);
        match self {
            Error::Usage(m) => write!(f, "{m}"),
            Error::Reference(m) => write!(f, "invalid reference: {m}"),
            // TODO/image.md T-1836: the message of the refusal explains
            // T-0201 once; the Display adds nothing to it.
            Error::PlainHttpRefused(m) => write!(f, "{m}"),
            Error::Http { what, detail } => {
                write!(f, "{what}: {detail}")?;
                write!(f, "{}", plain_http_hint(detail).unwrap_or_default())
            }
            Error::DigestMismatch { what, want, got } => write!(
                f,
                "{what}: digest mismatch, expected {want} and computed {got}. \
                 The bytes were discarded"
            ),
            Error::NoSpace(m) => write!(f, "{m}"),
            Error::Oci(m) => write!(f, "{m}"),
            Error::NoPlatform { want, offered } => write!(
                f,
                "this index offers no {want} manifest. It offers: {offered}"
            ),
            Error::Store(m) => write!(f, "store: {m}"),
            Error::Io { path, source } => write!(f, "{path}: {source}"),
            Error::NoSuchImage(r) => write!(f, "no such image: {r}"),
            // TODO/image.md T-1836: a registry answers 401 for a repository
            // that does not exist as for a private one.
            Error::Image(failure) if failure.to_string().contains("HTTP 401") => write!(
                f,
                "{failure}: the repository does not exist, or it is private \
                 (`podvm login` for a private one)"
            ),
            Error::Image(failure) => {
                let text = failure.to_string();
                write!(f, "{text}{}", plain_http_hint(&text).unwrap_or_default())
            }
        }
    }
}

#[cfg(test)]
mod printable_tests {
    use super::*;

    /// OR-B40-22 (TODO/cli.md T-2087): each variant that carries a text
    /// shows its control characters as escapes, and keeps each other
    /// character, a new line and a tab as they are.
    #[test]
    fn each_message_shows_a_control_character_as_its_escape() {
        let raw = "a\u{1b}[2Jb\u{0}c\u{7f}d\u{fffd}e\u{9b}f\ng\th";
        let errors = [
            Error::Usage(raw.into()),
            Error::Oci(raw.into()),
            Error::Store(raw.into()),
            Error::NoSpace(raw.into()),
            Error::Http {
                what: raw.into(),
                detail: raw.into(),
            },
            Error::Io {
                path: raw.into(),
                source: std::io::Error::other(raw),
            },
        ];
        for e in errors {
            let shown = e.to_string();
            assert!(
                !shown
                    .chars()
                    .any(|c| c.is_control() && c != '\n' && c != '\t'),
                "{shown:?}"
            );
            assert!(
                shown.contains("a\\u{1b}[2Jb\\u{0}c\\u{7f}d\u{fffd}e\\u{9b}f\ng\th"),
                "{shown:?}"
            );
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io { source, .. } => Some(source),
            Error::Image(failure) => Some(failure),
            _ => None,
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;

/// TODO/cli.md T-2250 (QA-B43-09): the TLS failure of a registry that
/// answered in plain HTTP (rustls reads the bytes of `HTTP/1.1` as a
/// record of a wrong type) gives the way to reach it. The host is the
/// text before `: tls failed`. `None` for each other text.
pub(crate) fn plain_http_hint(text: &str) -> Option<String> {
    let at = text.find(": tls failed: received corrupt message")?;
    let host = text[..at].rsplit(": ").next().unwrap_or("HOST");
    Some(format!(
        ". {host} seems to answer in plain HTTP: name it insecure \
         (`--insecure-registry {host}`, $PODVM_INSECURE_REGISTRIES) to reach it \
         over http://"
    ))
}

/// TODO/image.md T-1836: the platforms of an index as a caller reads them:
/// the attestation manifests (`unknown/unknown`) out, and each platform
/// once, in the order of the index.
fn offered_list(offered: &str) -> String {
    let mut seen: Vec<&str> = Vec::new();
    for p in offered.split(',').map(str::trim) {
        if !p.is_empty() && p != "unknown/unknown" && !seen.contains(&p) {
            seen.push(p);
        }
    }
    if seen.is_empty() {
        offered.to_string()
    } else {
        seen.join(", ")
    }
}

#[cfg(test)]
mod messages_tests {
    use super::*;

    /// TODO/image.md T-1836: the attestations go and each platform shows
    /// once; the plain-HTTP refusal explains T-0201 once.
    #[test]
    fn messages_list_each_platform_once_and_explain_once() {
        assert_eq!(
            offered_list("windows/amd64, windows/amd64, unknown/unknown, linux/arm64"),
            "windows/amd64, linux/arm64"
        );
        let e = Error::PlainHttpRefused("x names http:// (T-0201)".into()).to_string();
        assert_eq!(e.matches("T-0201").count(), 1, "{e}");
    }

    /// TODO/cli.md T-2250 (QA-B43-09): only the TLS failure of a plain
    /// HTTP answer gets the hint, with the host of the failure.
    #[test]
    fn a_plain_http_answer_gives_the_insecure_registry_hint() {
        let rows = [
            (
                "GET /v2/bb/manifests/1: localhost:5000: tls failed: received corrupt message of type InvalidContentType",
                Some("--insecure-registry localhost:5000"),
            ),
            ("GET /v2/: r.io: tls failed: invalid peer certificate: UnknownIssuer", None),
            ("GET /v2/: r.io: connection failed: refused", None),
            ("HTTP 404", None),
        ];
        for (text, want) in rows {
            let got = plain_http_hint(text);
            assert_eq!(got.is_some(), want.is_some(), "{text}");
            if let (Some(g), Some(w)) = (got, want) {
                assert!(g.contains(w), "{g}");
            }
            let e = Error::Http {
                what: "GET".into(),
                detail: text.into(),
            }
            .to_string();
            assert_eq!(e.contains("--insecure-registry"), want.is_some(), "{e}");
        }
    }
}
