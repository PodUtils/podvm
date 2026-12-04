//! TODO/cli.md T-2250 (QA-B43-04, QA-B43-06): docker's default value of a
//! flag that podvm does not honour.
//!
//! A script that writes docker's default out (`--restart no`,
//! `--sig-proxy=true`, `--privileged=false`) asks for nothing that podvm
//! does not do already, so the flag with that value is accepted and
//! changes nothing. Each other value is refused by name, with the note of
//! its row. The note of each row here says "docker's default" and names
//! each value (`docker_tests.rs` holds the two against each other).

use super::*;

/// How a flag takes its value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Takes {
    /// A boolean: bare is `true`, and a value comes only after `=`.
    Bool,
    /// A value: the next word, or the text after `=`.
    Value,
}

/// One flag and the values of it that are docker's default.
#[derive(Debug, Clone, Copy)]
pub struct DockerDefault {
    /// The rows-key of the row (`run`, `docker` for a global flag).
    pub verb: &'static str,
    /// Each spelling, as the row gives them.
    pub flag: &'static str,
    pub takes: Takes,
    /// The values that change nothing.
    pub values: &'static [&'static str],
}

/// ⛔ The table. A flag here never reaches `admit`: its parser asks
/// [`docker_default`] first.
pub const DOCKER_DEFAULTS: &[DockerDefault] = &[
    DockerDefault {
        verb: "run",
        flag: "--restart",
        takes: Takes::Value,
        values: &["no"],
    },
    DockerDefault {
        verb: "run",
        flag: "--stop-signal",
        takes: Takes::Value,
        values: &["SIGTERM", "TERM", "15"],
    },
    DockerDefault {
        verb: "run",
        flag: "--stop-timeout",
        takes: Takes::Value,
        values: &["10"],
    },
    DockerDefault {
        verb: "run",
        flag: "--isolation",
        takes: Takes::Value,
        values: &["default"],
    },
    DockerDefault {
        verb: "run",
        flag: "--sig-proxy",
        takes: Takes::Bool,
        values: &["true"],
    },
    DockerDefault {
        verb: "run",
        flag: "--disable-content-trust",
        takes: Takes::Bool,
        values: &["true"],
    },
    DockerDefault {
        verb: "run",
        flag: "-P, --publish-all",
        takes: Takes::Bool,
        values: &["false"],
    },
    DockerDefault {
        verb: "run",
        flag: "--privileged",
        takes: Takes::Bool,
        values: &["false"],
    },
    DockerDefault {
        verb: "run",
        flag: "--oom-kill-disable",
        takes: Takes::Bool,
        values: &["false"],
    },
    DockerDefault {
        verb: "run",
        flag: "--use-api-socket",
        takes: Takes::Bool,
        values: &["false"],
    },
    DockerDefault {
        verb: "docker",
        flag: "-c, --context",
        takes: Takes::Value,
        values: &["default"],
    },
    DockerDefault {
        verb: "docker",
        flag: "--tls",
        takes: Takes::Bool,
        values: &["false"],
    },
    DockerDefault {
        verb: "docker",
        flag: "--tlsverify",
        takes: Takes::Bool,
        values: &["false"],
    },
];

/// The entry of `name` (any spelling, with no value) under the rows of `verb`.
pub fn default_of(verb: &str, name: &str) -> Option<&'static DockerDefault> {
    let under = rows_of(verb);
    DOCKER_DEFAULTS
        .iter()
        .find(|d| d.verb == under && d.flag.split(',').any(|s| s.trim() == name))
}

/// The name and the inline value of a word: `--flag=v` gives
/// (`--flag`, `v`); a short flag gives no inline value.
fn split(word: &str) -> (&str, Option<&str>) {
    match word.strip_prefix("--").and_then(|_| word.split_once('=')) {
        Some((n, v)) => (n, Some(v)),
        None => (word, None),
    }
}

/// For a parser at `args[0]`: `None` where the word is no flag of
/// [`DOCKER_DEFAULTS`]; `Some(Ok(n))` where the flag has docker's default
/// (skip `n` words); `Some(Err(code))` where podvm refused it, with one line.
pub fn docker_default(verb: &str, args: &[String]) -> Option<Result<usize, i32>> {
    let word = args.first()?;
    let (name, inline) = split(word);
    let d = default_of(verb, name)?;
    let (value, used) = match (d.takes, inline) {
        (_, Some(v)) => (v, 1),
        (Takes::Bool, None) => ("true", 1),
        (Takes::Value, None) => match args.get(1) {
            Some(v) => (v.as_str(), 2),
            None => {
                eprintln!("{}: {name} needs a value", who(verb));
                return Some(Err(podvm_image::error::EXIT_FLAG_ERROR));
            }
        },
    };
    if d.values.contains(&value) {
        return Some(Ok(used));
    }
    let row = flag(verb, name);
    let note = row.map_or("", |r| r.note);
    let status = row.map_or("-", |r| r.status.word());
    eprintln!(
        "{}: {name} takes only docker's default ({}) here, not {value:?}; it is in the \
         parity table with status {status}: {note}",
        who(verb),
        d.values.join(", ")
    );
    Some(Err(podvm_image::error::EXIT_FLAG_ERROR))
}

/// The start of a line: `podvm run`, or `podvm` for a global flag.
fn who(verb: &str) -> String {
    if verb == "docker" {
        "podvm".into()
    } else {
        format!("podvm {verb}")
    }
}
