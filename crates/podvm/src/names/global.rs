//! TODO/cli.md T-2250 (QA-B43-04): docker's global flags before the verb
//! (`docker -H unix:///x ps`, `docker --debug ps`, `docker -l info ps`).
//!
//! The rows of `docker` in the parity table decide, as for each other
//! flag: a `Stub` row (`--debug`, `--log-level`) is taken and changes
//! nothing, docker's default of a flag (`--context default`) is taken, and
//! each `None` row is refused by name with its note and 125. A word that
//! is no global flag ends the walk: the verb, `--help`, `-v`.

use podvm_image::error::EXIT_FLAG_ERROR;

/// The global flags of docker that take a value.
const VALUED: &[&str] = &[
    "-H",
    "--host",
    "-c",
    "--context",
    "-l",
    "--log-level",
    "--config",
    "--tlscacert",
    "--tlscert",
    "--tlskey",
];

/// The values of `--log-level`, as docker's.
const LEVELS: &[&str] = &["debug", "info", "warn", "error", "fatal"];

/// `argv` with each leading global flag of docker taken out, or the code
/// of a refusal that printed its line.
pub fn strip(argv: Vec<String>) -> Result<Vec<String>, i32> {
    let mut i = 1;
    while let Some(word) = argv.get(i) {
        let Some(used) = one(&argv[i..], word)? else {
            break;
        };
        i += used;
    }
    if i == 1 {
        return Ok(argv);
    }
    let mut out = Vec::with_capacity(argv.len() - i + 1);
    out.extend(argv.first().cloned());
    out.extend(argv[i..].iter().cloned());
    Ok(out)
}

/// The words that one global flag at `args[0]` uses; `None` where `word`
/// is no global flag.
fn one(args: &[String], word: &str) -> Result<Option<usize>, i32> {
    if !word.starts_with('-') || word == "-" || word == "--" {
        return Ok(None);
    }
    // `--flag=v`, `-Xv` of a valued short (`-ldebug`), or the bare flag.
    let (name, inline) =
        if let Some((n, v)) = word.split_once('=').filter(|_| word.starts_with("--")) {
            (n, Some(v))
        } else if let Some(short) = word
            .get(..2)
            .filter(|s| word.len() > 2 && !word.starts_with("--") && VALUED.contains(s))
        {
            (short, word.get(2..))
        } else {
            (word, None)
        };
    let Some(row) = crate::parity::flag("docker", name) else {
        return Ok(None);
    };
    // docker's default of the flag (`--context default`, `--tls=false`).
    let words: Vec<String> = match inline {
        Some(v) => vec![format!("{name}={v}")],
        None => args.iter().take(2).cloned().collect(),
    };
    if let Some(r) = crate::parity::docker_default("docker", &words) {
        return r.map(|n| Some(if inline.is_some() { 1 } else { n }));
    }
    let valued = VALUED.contains(&name);
    let (value, used) = match (valued, inline) {
        (_, Some(v)) => (Some(v), 1),
        (true, None) => match args.get(1) {
            Some(v) => (Some(v.as_str()), 2),
            None => {
                eprintln!("podvm: {name} needs a value");
                return Err(EXIT_FLAG_ERROR);
            }
        },
        (false, None) => (None, 1),
    };
    if row.status == crate::parity::Status::None {
        eprintln!(
            "podvm: {name} is a global flag of docker with status None in the parity \
             table: {}",
            row.note
        );
        return Err(EXIT_FLAG_ERROR);
    }
    match (name, value) {
        ("-l" | "--log-level", Some(v)) if !LEVELS.contains(&v) => {
            eprintln!("podvm: {name} takes {}, not {v:?}", LEVELS.join(", "));
            Err(EXIT_FLAG_ERROR)
        }
        ("-D" | "--debug", Some(v)) if v != "true" && v != "false" => {
            eprintln!("podvm: {name} takes no value, or =true or =false, not {v:?}");
            Err(EXIT_FLAG_ERROR)
        }
        _ => Ok(Some(used)),
    }
}

#[cfg(test)]
mod tests {
    /// One table for the family: each global flag of docker is taken
    /// (the words left), or refused with 125, never "no such command".
    #[test]
    fn a_global_flag_of_docker_is_taken_or_refused_by_name() {
        type Row = (
            &'static [&'static str],
            Result<&'static [&'static str], i32>,
        );
        let rows: &[Row] = &[
            (&["ps"], Ok(&["ps"])),
            (&["--debug", "ps"], Ok(&["ps"])),
            (&["-D", "ps", "-a"], Ok(&["ps", "-a"])),
            (&["--debug=false", "ps"], Ok(&["ps"])),
            (&["-l", "debug", "ps"], Ok(&["ps"])),
            (&["-ldebug", "ps"], Ok(&["ps"])),
            (&["--log-level=info", "-D", "images"], Ok(&["images"])),
            (&["--context", "default", "ps"], Ok(&["ps"])),
            (&["-c", "default", "ps"], Ok(&["ps"])),
            (&["--tls=false", "ps"], Ok(&["ps"])),
            (&["--help"], Ok(&["--help"])),
            (&["-v"], Ok(&["-v"])),
            (&["--store", "/x", "ps"], Ok(&["--store", "/x", "ps"])),
            (&["-H", "unix:///x", "ps"], Err(125)),
            (&["--host=", "ps"], Err(125)),
            (&["--host"], Err(125)),
            (&["--context", "foo", "ps"], Err(125)),
            (&["--config", "/tmp", "ps"], Err(125)),
            (&["--tls", "ps"], Err(125)),
            (&["--tlsverify", "ps"], Err(125)),
            (&["--tlscert=/c", "ps"], Err(125)),
            (&["-l", "loud", "ps"], Err(125)),
            (&["-l"], Err(125)),
            (&["--debug=yes", "ps"], Err(125)),
        ];
        let mut bad = Vec::new();
        for (args, want) in rows {
            let mut argv = vec!["docker".to_string()];
            argv.extend(args.iter().map(|s| s.to_string()));
            let got = super::strip(argv);
            let want: Result<Vec<String>, i32> = want.map(|w| {
                std::iter::once("docker")
                    .chain(w.iter().copied())
                    .map(String::from)
                    .collect()
            });
            if got != want {
                bad.push(format!("{args:?}: {got:?}, not {want:?}"));
            }
        }
        assert!(bad.is_empty(), "{}", bad.join("\n"));
    }
}
