//! The variables of podvm in an environment of bytes.
//!
//! podcrates `v0.88.0` (T-1674, PodUtils/podvm#701): `pod_enter::Plan::env`
//! and the record of `pod-supervise` hold each entry as bytes
//! (`OsString`). podvm writes each of its own variables as UTF-8, and reads
//! them here from an environment of `String` or of `OsString` entries. A
//! name matches by its bytes and the `=` that follows it; a value that is
//! not UTF-8 is no value of podvm.
//!
//! TODO/cli.md T-2087 (COORD-271, PodUtils/podvm#701): podvm keeps a word
//! of the payload that is not UTF-8 in a `String` ([`carry`]): byte B
//! (0x80 to 0xFF) of an invalid sequence is the character U+10FF00 + B.
//! [`os`] gives each such word its bytes back for `pod_enter::Plan` and the
//! record, and [`Word::from_os`] carries the bytes of a word again, so a
//! word goes from text to bytes and back with no loss. The CLI refuses a
//! UTF-8 argument that holds a character of that range
//! (`names::argv` of podvm), so a carried character names a byte.

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::{OsStrExt, OsStringExt};

/// The character of byte 0: byte B is `BASE + B`.
const BASE: u32 = 0x10_FF00;

/// True for a character that carries a byte.
fn is_carried(c: char) -> bool {
    (BASE + 0x80..=BASE + 0xFF).contains(&(c as u32))
}

/// The text of `arg`: the text itself where it is UTF-8, else its valid
/// parts and a carried character for each other byte. `Err` names a
/// character of the carried range that the argument holds.
pub fn carry(arg: &[u8]) -> Result<String, char> {
    let mut out = String::with_capacity(arg.len());
    for chunk in arg.utf8_chunks() {
        if let Some(c) = chunk.valid().chars().find(|c| is_carried(*c)) {
            return Err(c);
        }
        out.push_str(chunk.valid());
        for b in chunk.invalid() {
            // An invalid byte is 0x80 or more: each ASCII byte is valid.
            out.push(char::from_u32(BASE + u32::from(*b)).unwrap_or('\u{FFFD}'));
        }
    }
    Ok(out)
}

/// The bytes of a text of [`carry`].
pub fn decode(s: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    let mut buf = [0u8; 4];
    for c in s.chars() {
        if is_carried(c) {
            out.push((c as u32 - BASE) as u8);
        } else {
            out.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
        }
    }
    out
}

/// True where `s` carries a byte that is not UTF-8.
pub fn carries(s: &str) -> bool {
    s.chars().any(is_carried)
}

/// The first word of `words` that carries a byte, with its index.
pub fn first_carried<S: AsRef<str>>(words: &[S]) -> Option<(usize, &str)> {
    words
        .iter()
        .map(AsRef::as_ref)
        .enumerate()
        .find(|(_, w)| carries(w))
}

/// The bytes of `w`: a word of [`carry`] gives its bytes back; each other
/// word stays as it is.
pub fn bytes_of(w: OsString) -> OsString {
    match w.to_str() {
        Some(s) if carries(s) => OsString::from_vec(decode(s)),
        _ => w,
    }
}

/// True where `entry` is `NAME=...`, compared as bytes.
pub fn is<S: AsRef<OsStr>>(entry: &S, name: &str) -> bool {
    entry
        .as_ref()
        .as_bytes()
        .strip_prefix(name.as_bytes())
        .is_some_and(|r| r.first() == Some(&b'='))
}

/// The value of `entry` where it is `NAME=VALUE` and the value is UTF-8.
pub fn value<'a, S: AsRef<OsStr>>(entry: &'a S, name: &str) -> Option<&'a str> {
    if !is(entry, name) {
        return None;
    }
    let rest = &entry.as_ref().as_bytes()[name.len() + 1..];
    std::str::from_utf8(rest).ok()
}

/// The value of the first entry `NAME=` in `env`. A value of that entry
/// that is not UTF-8 is `None`; a later entry does not stand in for it.
pub fn first<'a, S: AsRef<OsStr>>(env: &'a [S], name: &str) -> Option<&'a str> {
    env.iter()
        .find(|e| is(*e, name))
        .and_then(|e| value(e, name))
}

/// The value of the last entry `NAME=` in `env`, as [`first`].
pub fn last<'a, S: AsRef<OsStr>>(env: &'a [S], name: &str) -> Option<&'a str> {
    env.iter()
        .rev()
        .find(|e| is(*e, name))
        .and_then(|e| value(e, name))
}

/// The name and the value of `entry` at its first `=`, as bytes, for
/// `std::process::Command::env`. An entry with no `=` is `None`.
pub fn split<S: AsRef<OsStr> + ?Sized>(entry: &S) -> Option<(&OsStr, &OsStr)> {
    let b = entry.as_ref().as_bytes();
    let at = b.iter().position(|c| *c == b'=')?;
    Some((OsStr::from_bytes(&b[..at]), OsStr::from_bytes(&b[at + 1..])))
}

/// Remove each entry `NAME=` from `env`.
pub fn remove<S: AsRef<OsStr>>(env: &mut Vec<S>, name: &str) {
    env.retain(|e| !is(e, name));
}

/// Each word of `words` as an `OsString`, for `pod_enter::Plan` and the
/// record: a word of [`carry`] gives its bytes ([`bytes_of`]).
pub fn os<I, W>(words: I) -> Vec<OsString>
where
    I: IntoIterator<Item = W>,
    W: Into<OsString>,
{
    words.into_iter().map(|w| bytes_of(w.into())).collect()
}

/// A word of an environment or of an argv: `OsString` (the bytes of
/// `pod-enter`) or `String` (podvm's text).
pub trait Word: AsRef<OsStr> + From<String> {
    /// The word of `w`. A `String` takes the text of `w`, and a byte that
    /// is not UTF-8 as a carried character ([`carry`]), so [`os`] gives the
    /// same bytes back.
    fn from_os(w: OsString) -> Self;
}

impl Word for OsString {
    fn from_os(w: OsString) -> Self {
        w
    }
}

impl Word for String {
    fn from_os(w: OsString) -> Self {
        // A word that is not UTF-8 and holds a carried character too (none
        // that podvm made) shows as text with U+FFFD.
        w.into_string().unwrap_or_else(|w| {
            carry(w.as_bytes()).unwrap_or_else(|_| w.to_string_lossy().into_owned())
        })
    }
}

/// Each word of `words` as a [`Word`].
pub fn words<W: Word>(words: Vec<OsString>) -> Vec<W> {
    words.into_iter().map(W::from_os).collect()
}

/// Call `f` with the words of `env` as `OsString`, and put the words that
/// `f` leaves back in `env`.
pub fn with_os<W: Word, T>(env: &mut Vec<W>, f: impl FnOnce(&mut Vec<OsString>) -> T) -> T {
    let mut os: Vec<OsString> = std::mem::take(env)
        .into_iter()
        .map(|w| bytes_of(w.as_ref().to_os_string()))
        .collect();
    let out = f(&mut os);
    *env = words(os);
    out
}

/// Each word of `words` as text for a line or a JSON string: a byte that
/// is not UTF-8 shows as `U+FFFD`. Never for a word that runs.
pub fn lossy<S: AsRef<OsStr>>(words: &[S]) -> Vec<String> {
    words
        .iter()
        .map(|w| w.as_ref().to_string_lossy().into_owned())
        .collect()
}

/// Each word of `words` as text, or the first word that is not UTF-8 with
/// its position. podvm's own record and plan hold text where podvm reads
/// them as text.
pub fn text(words: &[OsString]) -> Result<Vec<String>, String> {
    words
        .iter()
        .enumerate()
        .map(|(i, w)| {
            w.to_str()
                .map(str::to_string)
                .ok_or_else(|| format!("word {i} ({}) is not UTF-8", w.to_string_lossy()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::ffi::OsStringExt;

    /// One rule for each entry: the name matches by its bytes and a `=`,
    /// and only a UTF-8 value is a value of podvm.
    #[test]
    fn a_variable_matches_by_its_bytes_and_its_equals_sign() {
        let bad = OsString::from_vec(b"TEST_X=\xff".to_vec());
        let cases: [(OsString, Option<&str>, bool); 6] = [
            ("TEST_X=1".into(), Some("1"), true),
            ("TEST_X=".into(), Some(""), true),
            ("TEST_XY=1".into(), None, false),
            ("TEST_X".into(), None, false),
            ("podvm_x=1".into(), None, false),
            (bad.clone(), None, true),
        ];
        for (entry, want, matches) in &cases {
            assert_eq!(value(entry, "TEST_X"), *want, "{entry:?}");
            assert_eq!(is(entry, "TEST_X"), *matches, "{entry:?}");
        }
        let env = vec![bad, "TEST_X=2".into(), "TEST_X=3".into()];
        assert_eq!(first(&env, "TEST_X"), None);
        assert_eq!(last(&env, "TEST_X"), Some("3"));
        let mut env = env;
        env.push("OTHER=1".into());
        remove(&mut env, "TEST_X");
        assert_eq!(env, vec![OsString::from("OTHER=1")]);
        let strings = ["A=1".to_string()];
        assert_eq!(first(&strings, "A"), Some("1"));
        assert_eq!(text(&os(strings.clone())).unwrap(), strings);
        assert!(text(&[OsString::from_vec(vec![0xff])])
            .unwrap_err()
            .starts_with("word 0"));
        let pair = OsString::from_vec(b"K=v=\xff".to_vec());
        let (k, v) = split(&pair).unwrap();
        assert_eq!((k.as_bytes(), v.as_bytes()), (&b"K"[..], &b"v=\xff"[..]));
        assert_eq!(split("K"), None);
    }

    /// TODO/cli.md T-2087: one rule for each word, also the empty one and
    /// a cut sequence: carried text gives its bytes, and the bytes give the
    /// same text, through [`os`] and [`Word::from_os`].
    #[test]
    fn a_word_goes_from_text_to_bytes_and_back_with_no_loss() {
        let cases: [&[u8]; 7] = [
            b"",
            b"plain",
            b"caf\xe9",
            b"\xff\xfe",
            b"K=\xe2\x28\xa1",
            "caf\u{e9}".as_bytes(),
            b"\xf0\x9f\x98",
        ];
        for bytes in cases {
            let text = carry(bytes).unwrap();
            assert_eq!(
                carries(&text),
                std::str::from_utf8(bytes).is_err(),
                "{bytes:?}"
            );
            assert_eq!(decode(&text), bytes, "{bytes:?}");
            let os = os([text.clone()]);
            assert_eq!(os[0].as_bytes(), bytes, "{bytes:?}");
            assert_eq!(String::from_os(os[0].clone()), text, "{bytes:?}");
            assert_eq!(words::<String>(os), [text], "{bytes:?}");
        }
        // A UTF-8 word with a character of the carried range is no text of
        // carry.
        assert_eq!(carry("\u{10FFE9}".as_bytes()), Err('\u{10FFE9}'));
        assert_eq!(
            first_carried(&["a", "b\u{10FFFF}"]),
            Some((1, "b\u{10FFFF}"))
        );
        assert_eq!(first_carried(&["a"]), None);
    }
}
