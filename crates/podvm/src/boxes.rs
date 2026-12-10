//! `podvm box`: a box that stays, named from the directory (TODO/cli.md
//! T-2272, PodUtils/podvm#783; this first part is T-2305).
//!
//! `podvm box -- COMMAND` runs COMMAND in the box of the current
//! directory, and `podvm box` gives a shell there. The box is a container
//! of podvm that stays: the first call makes it with `podvm run -d`, a
//! later call takes it (and starts it again where it stopped), and each
//! call ends with `podvm exec` in it, so the exit code is the exit code of
//! the command. podvm adds no second runtime: each step is a verb of
//! podvm, run again from `/proc/self/exe`, with its own entry, its own
//! checks and its own messages.
//!
//! ⛔ The zero-mutation rule of the issue: `--help`, a bad flag and a bad
//! operand return before podvm opens the store, so they make no file and
//! no directory (`tests/box_verb.rs`).

mod caps; // TODO/cli.md T-2274
mod config; // TODO/cli.md T-2274
mod config_paths;
#[cfg(test)]
mod config_tests;
mod data; // TODO/cli.md T-2306
#[cfg(test)]
mod data_tests;
mod keep;
pub(crate) mod layers; // TODO/cli.md T-2274
mod name;
mod podos; // TODO/cli.md T-2308
mod podos_check;
#[cfg(test)]
mod podos_tests;
pub(crate) mod profile; // TODO/cli.md T-2312
pub(crate) mod qemu; // TODO/cli.md T-2317
mod record; // TODO/cli.md T-2306
pub(crate) mod rung;
pub(crate) mod select; // TODO/cli.md T-2307
#[cfg(test)]
mod select_tests;
mod setup; // TODO/cli.md T-2274
mod size; // TODO/cli.md T-2309
#[cfg(test)]
mod tests;
mod usage;
mod user; // TODO/cli.md T-2274, T-2309
#[cfg(test)]
mod user_tests;
mod verbs; // TODO/cli.md T-2310
mod verbs_data;
mod verbs_more;
#[cfg(test)]
mod verbs_tests;
mod verbs_up;
mod verbs_usage;

use std::path::PathBuf;

use podvm_image::error::{EXIT_CLI_ERROR, EXIT_FLAG_ERROR, EXIT_RUNTIME_ERROR};

/// The image of a new box where `--image` and `.podvm.toml` give none:
/// the agent-box image of the pinned podos release (TODO/cli.md T-2308).
pub const DEFAULT_IMAGE: &str = podos::IMAGE;

pub(crate) use usage::USAGE;

/// The arguments of `podvm box`.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Args {
    pub name: Option<String>,
    pub image: Option<String>,
    /// The command; empty for a shell.
    pub cmd: Vec<String>,
    /// `--trust` (TODO/cli.md T-2307).
    pub trust: Option<select::Trust>,
    pub allow_degraded: bool,
    /// `--kernel` (TODO/cli.md T-2312).
    pub kernel: Option<profile::Kernel>,
    /// `--allow-emulation` (TODO/cli.md T-2312).
    pub allow_emulation: bool,
    /// `--bundle DIR` (TODO/cli.md T-2308).
    pub bundle: Option<String>,
    /// `--trust-repo` (TODO/cli.md T-2274): run `[setup]` of the file.
    pub trust_repo: bool,
}

/// What the arguments ask for.
#[derive(Debug, PartialEq, Eq)]
pub enum Parsed {
    /// Print this usage.
    Help(&'static str),
    Run(Args),
    Verb(verbs::Verb),
}

/// Parse the arguments. `Err` is the exit code; the line is on stderr.
/// Each word after `--` is the command's.
pub fn parse(args: &[String]) -> Result<Parsed, i32> {
    if let Some(word) = args.first()
        && let Some(usage) = verbs::usage_of(word)
    {
        return Ok(match verbs::parse(word, &args[1..])? {
            Some(v) => Parsed::Verb(v),
            None => Parsed::Help(usage),
        });
    }
    Ok(match args_of("box", USAGE, args)? {
        Some(a) => Parsed::Run(a),
        None => Parsed::Help(USAGE),
    })
}

/// The flags of a make of a box, after `podvm box` (`verb` is `box`: the
/// words after `--` are the command) or after `podvm box up` and `podvm
/// box new` (TODO/cli.md T-2310: one NAME, and no command). `Ok(None)` is
/// the help.
pub(super) fn args_of(verb: &str, usage: &str, args: &[String]) -> Result<Option<Args>, i32> {
    let mut a = Args::default();
    let mut it = args.iter();
    let two = |verb: &str| {
        eprintln!("podvm {verb}: two names of the box; give NAME or --name NAME");
        EXIT_CLI_ERROR
    };
    while let Some(arg) = it.next() {
        if arg == "--" && verb == "box" {
            a.cmd = it.cloned().collect();
            break;
        }
        if arg == "--" {
            eprintln!("podvm {verb}: takes no COMMAND; podvm box exec runs one");
            crate::parity::short_usage(verb, usage);
            return Err(EXIT_CLI_ERROR);
        }
        if (!arg.starts_with('-') || arg == "-") && verb == "box" {
            eprintln!(
                "podvm box: {arg:?} is no verb of box: the verbs are {}, and `podvm box -- \
                 COMMAND` runs COMMAND in the box of this directory",
                verbs_usage::words()
            );
            crate::parity::short_usage("box", usage);
            return Err(EXIT_CLI_ERROR);
        }
        if !arg.starts_with('-') || arg == "-" {
            if a.name.is_some() {
                return Err(two(verb));
            }
            a.name = Some(crate::run::name_arg(verb, arg)?);
            continue;
        }
        crate::parity::admit(verb, arg, usage)?;
        let (flag, inline) = match arg.split_once('=') {
            Some((f, v)) => (f, Some(v.to_string())),
            None => (arg.as_str(), None),
        };
        let mut value = || -> Result<String, i32> {
            inline
                .clone()
                .or_else(|| it.next().cloned())
                .ok_or_else(|| {
                    eprintln!("podvm {verb}: {flag} needs a value");
                    crate::parity::short_usage(verb, usage);
                    EXIT_FLAG_ERROR
                })
        };
        match flag {
            "-h" | "--help" => return Ok(None),
            "--name" => {
                let v = crate::run::name_arg(verb, &value()?)?;
                if a.name.is_some() {
                    return Err(two(verb));
                }
                a.name = Some(v);
            }
            "--image" => {
                let v = value()?;
                if v.is_empty() {
                    eprintln!("podvm {verb}: --image needs a reference, not an empty word");
                    return Err(EXIT_FLAG_ERROR);
                }
                a.image = Some(v);
            }
            "--bundle" => {
                let v = value()?;
                if v.is_empty() {
                    eprintln!("podvm {verb}: --bundle needs a directory, not an empty word");
                    return Err(EXIT_FLAG_ERROR);
                }
                a.bundle = Some(v);
            }
            "--trust" => {
                let v = value()?;
                a.trust = Some(select::Trust::of_word(&v).ok_or_else(|| {
                    eprintln!("podvm {verb}: --trust takes trusted or untrusted, not {v:?}");
                    EXIT_FLAG_ERROR
                })?);
            }
            "--kernel" => {
                let v = value()?;
                a.kernel = Some(profile::Kernel::of_word(&v).ok_or_else(|| {
                    eprintln!("podvm {verb}: --kernel takes shared or own, not {v:?}");
                    EXIT_FLAG_ERROR
                })?);
            }
            "--allow-degraded" | "--allow-emulation" | "--trust-repo" => {
                if inline.is_some() {
                    eprintln!("podvm {verb}: {flag} takes no value");
                    return Err(EXIT_FLAG_ERROR);
                }
                match flag {
                    "--allow-degraded" => a.allow_degraded = true,
                    "--trust-repo" => a.trust_repo = true,
                    _ => a.allow_emulation = true,
                }
            }
            other => return Err(crate::parity::no_arm(verb, other)),
        }
    }
    Ok(Some(a))
}

/// The canonical current directory, or the line of why there is none.
fn here() -> Result<PathBuf, String> {
    let cwd = std::env::current_dir().map_err(|e| format!("the current directory: {e}"))?;
    std::fs::canonicalize(&cwd).map_err(|e| format!("{}: {e}", cwd.display()))
}

/// The canonical current directory as text and the name of its box, or
/// the line of why it cannot be the directory of a box.
fn here_name() -> Result<(String, String), String> {
    let dir = here()?;
    if let Some(why) = name::refusal(&dir) {
        return Err(why);
    }
    let Some(text) = dir.to_str() else {
        return Err(format!(
            "the path {} is not UTF-8, and the verbs of podvm take UTF-8 words",
            dir.display()
        ));
    };
    Ok((text.to_string(), name::of_dir(&dir)))
}

/// `podvm box ...`.
pub fn main(args: &[String]) -> i32 {
    let a = match parse(args) {
        Ok(Parsed::Help(usage)) => {
            print!("{usage}");
            return 0;
        }
        Ok(Parsed::Verb(v)) => return verbs::run(v),
        Ok(Parsed::Run(a)) => a,
        Err(code) => return code,
    };
    take(a, Mode::Enter)
}

/// What a make of a box does at its end (TODO/cli.md T-2310).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode {
    /// `podvm box [-- COMMAND]`: make or take the box, run the command.
    Enter,
    /// `podvm box up`: make or start the box, print its name.
    Up,
    /// `podvm box new`: make a box that the store does not hold, print
    /// its name.
    New,
}

/// Make or take the box of `a`, then do what `mode` asks.
pub(super) fn take(a: Args, mode: Mode) -> i32 {
    let verb = match mode {
        Mode::Enter => "box",
        Mode::Up => "box up",
        Mode::New => "box new",
    };
    if let Some(b) = &a.bundle {
        match std::fs::canonicalize(b) {
            Ok(p) => podos::set_bundle(p),
            Err(e) => {
                eprintln!("podvm {verb}: the bundle {b}: {e}");
                return EXIT_RUNTIME_ERROR;
            }
        }
    }
    let (dir, from_dir) = match here_name() {
        Ok(d) => d,
        Err(e) => {
            eprintln!("podvm {verb}: {e}");
            return EXIT_RUNTIME_ERROR;
        }
    };
    // T-2274: the files are read and checked before the store opens, so a
    // refusal makes no file and no box.
    let user = match user::load() {
        Ok(u) => u.as_ref(),
        Err(e) => {
            eprintln!("podvm {verb}: {e}");
            return EXIT_RUNTIME_ERROR;
        }
    };
    let loaded = match config_paths::load(std::path::Path::new(&dir), user) {
        Ok(l) => l,
        Err(e) => {
            eprintln!("podvm {verb}: {e}");
            return EXIT_RUNTIME_ERROR;
        }
    };
    if let Some(l) = &loaded {
        for note in &l.repo.notes {
            eprintln!("podvm {verb}: {}: {note}", l.file);
        }
        if l.repo.setup.is_some() && !(a.trust_repo || l.trusted) {
            eprintln!("podvm {verb}: {}", setup::not_asked(&l.file));
        }
    }
    let named = a
        .name
        .clone()
        .or_else(|| loaded.as_ref().and_then(|l| l.repo.name.clone()));
    // T-2310: `box new` with no NAME takes the first free name after the
    // name of the directory (or of the file).
    let name = match (named, mode) {
        (Some(n), _) => n,
        (None, Mode::New) => match verbs_up::free_name(&from_dir) {
            Ok(n) => n,
            Err(code) => return code,
        },
        (None, _) => from_dir,
    };
    let want = spec_of(&a, loaded.as_ref());
    // T-2307, T-2312: a refusal of the trust or the profile makes no
    // file: it comes before the store opens, where the store has no
    // record of the box.
    if let Err(code) = select::precheck(&name, &want) {
        return code;
    }
    let store = match podvm_image::open_store() {
        Ok(s) => s,
        Err(e) => {
            eprintln!("podvm {verb}: {e}");
            return e.exit_code();
        }
    };
    // A kept box keeps its spec: the record names it. --image still
    // names the image of a box that the store makes again. `box new`
    // takes no kept box: `keep::ready` refuses it.
    let kept = match mode {
        Mode::New => Ok(None),
        _ => record::read(store.root(), &name),
    };
    let spec = match kept {
        Ok(Some(r)) => {
            let kept = record::Spec {
                image: a.image.clone().unwrap_or(r.spec.image),
                // T-2307: the trust of this call, else the trust of the make.
                trust: a
                    .trust
                    .or(loaded.as_ref().and_then(|l| l.repo.trust))
                    .unwrap_or(r.spec.trust),
                allow_degraded: a.allow_degraded || r.spec.allow_degraded,
                // T-2312: the profile of this call, else the profile of
                // the make; `keep::ready` checks the rung against it.
                profile: profile_of(&a, loaded.as_ref(), r.spec.profile),
                ..r.spec
            };
            let same = record::Spec {
                trust: want.trust,
                allow_degraded: want.allow_degraded,
                profile: want.profile,
                // T-2274: a call with no opt-in asks for no `[setup]`.
                setup: kept.setup.clone().filter(|_| want.setup.is_some()),
                ..kept.clone()
            };
            if let Some(l) = &loaded
                && same != want
            {
                eprintln!(
                    "podvm box: the box {name} keeps the spec of its make, and {} now asks \
                     for another; `podvm box rm {name}` lets the next podvm box make it from \
                     the file",
                    l.file
                );
            }
            kept
        }
        _ => want,
    };
    let goal = match mode {
        Mode::Enter => keep::Want::Enter,
        Mode::Up => keep::Want::Start,
        Mode::New => keep::Want::Make,
    };
    match keep::ready(&store, &name, &dir, &spec, goal) {
        Ok(()) if mode == Mode::Enter => keep::enter(&name, &dir, &a.cmd),
        Ok(()) => {
            println!("{name}");
            0
        }
        Err(code) => code,
    }
}

/// The spec of a new box: each flag over the `.podvm.toml`, and the file
/// over the defaults (TODO/cli.md T-2274).
fn spec_of(a: &Args, loaded: Option<&config_paths::Loaded>) -> record::Spec {
    let image = a
        .image
        .clone()
        .or_else(|| loaded.and_then(|l| l.repo.image.clone()))
        .unwrap_or_else(|| DEFAULT_IMAGE.to_string());
    let spec = match loaded {
        None => record::Spec::of_image(&image),
        Some(l) => record::Spec {
            image,
            mounts: l.mounts.clone(),
            env: l.repo.env.clone(),
            memory: l.repo.memory,
            cpus: l.repo.cpus,
            base: l.base.clone(),
            config: Some(l.file.clone()),
            // T-2274: `[setup]` only with the opt-in of the caller.
            setup: l.repo.setup.clone().filter(|_| a.trust_repo || l.trusted),
            ..record::Spec::default()
        },
    };
    record::Spec {
        trust: a
            .trust
            .or(loaded.and_then(|l| l.repo.trust))
            .unwrap_or_default(),
        allow_degraded: a.allow_degraded,
        profile: profile_of(a, loaded, profile::Profile::default()),
        // T-2306: the data of the box, `["~"]` where the file names none.
        persist: loaded
            .and_then(|l| l.repo.persist.clone())
            .unwrap_or_else(data::default_persist),
        persist_size: loaded.and_then(|l| l.repo.persist_size),
        ..spec
    }
}

/// The profile of a call (TODO/cli.md T-2312): each flag over the
/// `.podvm.toml`, and the file over `base` (the default, or the profile
/// of the record of a kept box).
fn profile_of(
    a: &Args,
    loaded: Option<&config_paths::Loaded>,
    base: profile::Profile,
) -> profile::Profile {
    let file = loaded.map(|l| &l.repo);
    profile::Profile {
        kernel: a
            .kernel
            .or(file.and_then(|r| r.kernel))
            .unwrap_or(base.kernel),
        allow_emulation: a.allow_emulation
            || file
                .and_then(|r| r.allow_emulation)
                .unwrap_or(base.allow_emulation),
    }
}
