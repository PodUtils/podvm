//! TODO/cli.md T-2087 (OR-B40-09) and T-2108 (OR-B42-04): an argument of
//! podvm that is not UTF-8.
//!
//! docker passes each argument of the payload and each `-e` value as
//! bytes. podvm reads its arguments as text, so [`carry`] keeps the bytes
//! of an argument that is not UTF-8 in a text: byte B (0x80 to 0xFF) of an
//! invalid sequence becomes the character U+10FF00 + B, and [`decode`]
//! gives the bytes back. A UTF-8 argument that holds one of these 128
//! characters is refused at the start, so a carried character always
//! names a byte.
//!
//! A word of the payload (the command, an argument of it, an `-e` value)
//! passes as its bytes: podcrates `v0.88.0` (COORD-271,
//! PodUtils/podvm#701) gives `pod_enter::Plan::argv`, `Plan::env` and the
//! record of pod-supervise as bytes, and `podvm_enter::envvar::os` gives
//! a carried word its bytes back there. A tier that hands the payload on
//! as text (a JSON request to a guest or to a daemon) refuses it by name
//! ([`tier_takes_text`]). [`word`] refuses a carried flag, value or image
//! name of podvm where the parser reads it, with one line that names its
//! position. Exit 125, never a panic.

use std::sync::OnceLock;

pub use podvm_enter::envvar::{carries, carry, decode};

/// The arguments as podvm read them, for the position of a line.
static ARGV: OnceLock<Vec<String>> = OnceLock::new();

/// `bytes` in quotes, as a line shows them: UTF-8 as text, each other
/// byte as `\xNN`.
pub fn shown_bytes(bytes: &[u8]) -> String {
    let mut out = String::from("\"");
    for chunk in bytes.utf8_chunks() {
        out.extend(chunk.valid().chars().flat_map(char::escape_debug));
        for b in chunk.invalid() {
            out.push_str(&format!("\\x{b:02x}"));
        }
    }
    out.push('"');
    out
}

/// A text of [`carry`] as a line shows it.
pub fn shown(s: &str) -> String {
    shown_bytes(&decode(s))
}

/// Keep the arguments for [`position`].
pub fn record(argv: &[String]) {
    let _ = ARGV.set(argv.to_vec());
}

/// The position of `word` in the arguments of podvm (0 is podvm), or the
/// first that holds it (`--env=K=V` gives `K=V`).
fn position(word: &str) -> Option<usize> {
    let argv = ARGV.get()?;
    argv.iter()
        .position(|a| a == word)
        .or_else(|| argv.iter().position(|a| a.contains(word)))
}

fn at(word: &str) -> String {
    position(word).map_or_else(|| "an argument".to_string(), |n| format!("argument {n}"))
}

/// What a word of a parser is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    /// A flag, its value or the image name: podvm's own, UTF-8.
    Podvm,
    /// The command, an argument of it, or an `-e` value: bytes.
    Payload,
}

impl Class {
    /// [`Class::Payload`] where `payload` holds, else [`Class::Podvm`].
    pub fn of(payload: bool) -> Class {
        if payload {
            Class::Payload
        } else {
            Class::Podvm
        }
    }
}

/// The line that refuses the carried word `a` of `verb`, a flag, a value or
/// the image name of podvm.
pub fn line(verb: &str, a: &str) -> String {
    let (at, shown) = (at(a), shown(a));
    let verb = if verb.is_empty() {
        String::new()
    } else {
        format!(" {verb}")
    };
    format!(
        "podvm{verb}: {at} ({shown}) is not UTF-8: podvm takes its flags, their values \
         and the image name as UTF-8 (TODO/cli.md T-2087)"
    )
}

/// `Err(125)` with the line where `a` carries a byte and is podvm's own; a
/// parser calls it for each word it reads. A word of the payload passes.
pub fn word(verb: &str, a: &str, class: Class) -> Result<(), i32> {
    if class == Class::Payload || !carries(a) {
        return Ok(());
    }
    eprintln!("{}", line(verb, a));
    Err(podvm_image::error::EXIT_RUNTIME_ERROR)
}

/// `Err(125)` with one line where a word of `words` (the command and the
/// environment of the payload) carries a byte and the tier `tier` hands
/// them on as text, to `to`.
pub fn tier_takes_text<S: AsRef<str>>(
    verb: &str,
    tier: &str,
    to: &str,
    words: &[S],
) -> Result<(), i32> {
    let Some((_, a)) = podvm_enter::envvar::first_carried(words) else {
        return Ok(());
    };
    eprintln!(
        "podvm {verb}: {} ({}) of the payload is not UTF-8: the {tier} tier hands the \
         command and the environment to {to} as UTF-8 text (TODO/cli.md T-2087)",
        at(a),
        shown(a)
    );
    Err(podvm_image::error::EXIT_RUNTIME_ERROR)
}

/// [`tier_takes_text`] for the command and the environment of a payload.
pub fn payload_text(
    verb: &str,
    tier: &str,
    to: &str,
    cmd: &[String],
    env: &[String],
) -> Result<(), i32> {
    let words: Vec<&str> = cmd.iter().chain(env).map(String::as_str).collect();
    tier_takes_text(verb, tier, to, &words)
}

/// TODO/cli.md T-2087 (COORD-271): `Err(125)` with one line where a word
/// of the payload is not UTF-8 and `tier` hands the payload on as text: a
/// guest or a daemon that reads a JSON request, whose strings are UTF-8.
/// Each rung of this host and the emulate and syscall tiers give the words
/// to `pod_enter::Plan` or to the kernel as bytes.
pub fn refuse_text_tier(
    verb: &str,
    tier: crate::tier::Tier,
    cmd: &[String],
    env: &[String],
) -> Result<(), i32> {
    use crate::tier::Tier;
    let (name, to) = match tier {
        Tier::Machine | Tier::Pvm => ("machine", "the agent of the guest in a JSON request"),
        Tier::Incus => ("incus", "the REST API of incusd in JSON"),
        Tier::Runsc => ("runsc", "the config.json of the OCI bundle"),
        Tier::Unkernel => ("unkernel", "the daemon of unkernel-oci in JSON"),
        _ => return Ok(()),
    };
    payload_text(verb, name, to, cmd, env)
}

/// TODO/cli.md T-2087: `Err` with the reason where the program name
/// `argv0` carries a byte and `who` resolves the program as a UTF-8 path.
/// The arguments of the payload pass as bytes all the same.
pub fn program_text(argv0: &str, who: &str) -> Result<(), String> {
    if !carries(argv0) {
        return Ok(());
    }
    Err(format!(
        "the program {} is not UTF-8: {who} resolves the program as a UTF-8 path \
         (TODO/cli.md T-2087)",
        shown(argv0)
    ))
}

/// The verbs whose parser reads each word with [`word`], and the internal
/// verbs that podvm starts with the words of a payload: `exec` again in
/// the id range (`userns::range::AGAIN_ARG`) and the init of the image
/// (`initns::VERB`), whose arguments after `--` are the command.
fn parses_words(argv: &[String]) -> bool {
    let at = |i: usize| argv.get(i).map(String::as_str);
    match at(1) {
        Some("run" | "create" | "exec") => true,
        Some("container") => matches!(at(2), Some("run" | "create" | "exec")),
        Some(crate::userns::range::AGAIN_ARG) => at(2) == Some("exec"),
        Some(crate::initns::VERB) => true,
        _ => false,
    }
}

/// The exit code where a verb that takes UTF-8 only has a carried word.
pub fn gate(argv: &[String]) -> Option<i32> {
    if parses_words(argv) {
        return None;
    }
    // Argument 0 is the path of podvm: no verb reads it as text.
    let (n, a) = argv.iter().enumerate().skip(1).find(|(_, a)| carries(a))?;
    let verb = argv.get(1).map_or("podvm", String::as_str);
    eprintln!(
        "podvm: argument {n} ({}) is not UTF-8: `{}` takes UTF-8 arguments only \
         (TODO/cli.md T-2087)",
        shown(a),
        if carries(verb) { "podvm" } else { verb }
    );
    Some(podvm_image::error::EXIT_RUNTIME_ERROR)
}
