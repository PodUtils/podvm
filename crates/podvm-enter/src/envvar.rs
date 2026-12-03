//! The variables of podvm in an environment of bytes.
//!
//! podcrates `v0.88.0` (T-1674, PodUtils/podvm#701): `pod_enter::Plan::env`
//! and the record of `pod-supervise` hold each entry as bytes
//! (`OsString`). podvm writes each of its own variables as UTF-8, and reads
//! them here from an environment of `String` or of `OsString` entries. A
//! name matches by its bytes and the `=` that follows it; a value that is
//! not UTF-8 is no value of podvm.

use std::ffi::{OsStr, OsString};
use std::os::unix::ffi::OsStrExt;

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

/// Each word of `words` as an `OsString`, for `pod_enter::Plan`.
pub fn os<I, W>(words: I) -> Vec<OsString>
where
    I: IntoIterator<Item = W>,
    W: Into<OsString>,
{
    words.into_iter().map(Into::into).collect()
}

/// A word of an environment or of an argv: `OsString` (the bytes of
/// `pod-enter`) or `String` (podvm's text).
pub trait Word: AsRef<OsStr> + From<String> {
    /// The word of `w`. A `String` takes the text of `w`; podvm gives a
    /// `String` word only to a call whose words are all text, so the call
    /// gives text back, and `U+FFFD` does not occur.
    fn from_os(w: OsString) -> Self;
}

impl Word for OsString {
    fn from_os(w: OsString) -> Self {
        w
    }
}

impl Word for String {
    fn from_os(w: OsString) -> Self {
        w.into_string()
            .unwrap_or_else(|w| w.to_string_lossy().into_owned())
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
        .map(|w| w.as_ref().to_os_string())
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
}
