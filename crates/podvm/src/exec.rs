//! `podvm exec`: [`TODO/enter.md`](../../../TODO/enter.md) T-0505.
//!
//! ⛔ **`docker exec` enters the container's namespaces. podvm has none to
//! enter.** Its `exec` re-runs the `TOOL.md` section 6.5 sequence against the
//! same rootfs, so it shares the filesystem tree with whatever else is in that
//! rootfs, and it opens no namespace: a fresh entry takes the chroot or the
//! userland rung, so it is in the process table of this machine and can see
//! and signal each process that its caller can (TODO/cli.md T-2088, #510).
//! It takes the environment that the container started with, from the
//! record, as docker's `exec` does (TODO/cli.md T-1765).
//!
//! ⭐ That difference is said in three places a caller can reach, and the three
//! agree because they read one pair of constants: the banner of a `--verbose` run
//! ([`degradation`]), `podvm inspect --format '{{.Exec.Shares}}'`
//! ([`crate::images::EXEC_SHARES`]), and the `Degraded` row for the verb in the
//! parity table.
//!
//! ⚠ **The target is an image reference today, and a container name at M4.**
//! podvm has no containers yet ([`TODO/supervise.md`](../../../TODO/supervise.md)
//! T-1105), and the mechanism does not change when it does: a container name
//! resolves to the same rootfs and enters it the same way.

use std::io::Write;

use podvm_enter::{Fds, Plan, RootDir};
use podvm_image::error::EXIT_FLAG_ERROR;
use podvm_image::platform::Platform;

pub const EXEC_USAGE: &str = "\
usage: podvm exec [options] <container|image> <command> [arg...]

  -i, --interactive
                   pass stdin to the command, as docker does. With no -i
                   the command reads the end of input (/dev/null), and
                   podvm reads nothing of its own stdin; with -t and no -i
                   the pty takes no input (TODO/cli.md T-2180). -i with -t
                   needs a terminal on stdin: with a pipe or a file there
                   podvm prints \"the input device is not a TTY\" and exits
                   1, as docker (TODO/cli.md T-2070)
  -e, --env K=V    set an environment variable. Repeatable; a later one wins
  --env-file PATH  read KEY=VALUE lines from PATH, as in run: a secret then
                   stays out of the argv of podvm. Repeatable
  --env-file0 PATH as --env-file, with a NUL after each KEY=VALUE entry, so
                   a value can hold a newline (TODO/cli.md T-1971)
  -w, --workdir D  working directory inside the container
  -u, --user U:G   as in run: fake the identity through the interposer memo
                   (TODO/interpose.md T-0711). HOME is the home of the
                   user's entry, as in run, unless the image, -e of the
                   run or -e of exec sets HOME; a container of an older
                   podvm keeps the HOME of the run (TODO/cli.md T-2261).
                   With no -u, the command runs as the user that the run
                   gave its payload (the -u of the run, or the image's
                   USER where the run applied it), as docker. A name
                   that the image does not have, or an id above
                   2147483647, exits 126, as docker's exec (TODO/cli.md
                   T-2263)
  --platform P     which platform of a multi-platform image to enter
  --add-host N:IP  add a name to the container's /etc/hosts. Repeatable
  --no-source-fixup
                   leave the image's package sources exactly as extracted, and
                   undo a rewrite an earlier run made (TODO/complete.md T-0411)
  --no-host-cas    as in run: leave the image's trust store alone
  --no-steps       as in run: run no COMMAND inside the rootfs before the
                   command asked for (TODO/complete.md T-0412)
  --unsafe-host-paths
                   as in run: userland rung only, opt into the pass-through
                   with no PODVM_MAPS anchoring, and admit a static payload
                   to the memfd family where chroot is denied
                   (TODO/enter.md T-1407, T-1648)
  --strict         refused: refuse to re-enter at all where anything about this
                   invocation is Degraded or Stub (TODO/cli.md T-0804).
                   Kind decides (TODO/cli.md T-1415): safety-relevant
                   differences still refuse, dev-shim substitutions warn,
                   and --strict=all keeps refusing every one
  -q, --quiet      as in run: force the banner off (TODO/cli.md T-1416)
  --verbose        as in run: print the banner; long-only, because -v is
                   docker's --volume (TODO/cli.md T-1416)
  -t, --tty        give the command a pty as its 0, 1 and 2, as run -t does
                   (TODO/cli.md T-2043), and TERM=xterm where the
                   environment has no TERM (TODO/cli.md T-2261). A Linux
                   guest of the machine tier opens a pty of its own.
                   REFUSED BY NAME where /dev/ptmx is unusable, for a
                   Windows guest and for an instance of the incus tier,
                   rather than silently degraded (TODO/enter.md T-0503,
                   TODO/cli.md T-2292)
  --podvm-tier T  `exec NAME` enters a running guest of `run -d
                   --podvm-tier=machine` (TODO/machine.md T-1750), and
                   `--podvm-tier=incus` an instance of podvm in incus;
                   machine with no such guest, emulate, syscall, runsc
                   and unkernel are refused; an unknown value is a flag
                   error; with no flag the ladder selects (TODO/machine.md
                   T-1302, TODO/cli.md T-1712, T-2087)
  --podvm-qemu-arg A
                   as in run: machine tier only and refused elsewhere, one
                   emulator token per occurrence, repeatable, never split
  --podvm-mem S   as in run: machine tier only and refused elsewhere, the
                   guest memory in bytes with an optional K/M/G/T suffix,
                   from 268435456 (256M) to 9223372036854775807 bytes
                   (TODO/machine.md T-1305)

  A detached full Windows machine (run -d windows:2025) takes the
    command through its QEMU Guest Agent as cmd.exe /d /c COMMAND, with
    the exit code in 0-124; -e is refused (TODO/machine.md T-1868).

  refused: This is a FRESH CHROOT re-entry, not an entry into a running container.
    It shares the filesystem tree, and it is in the process table of this
    machine, not in a PID namespace of the container. `podvm inspect --format
    '{{.Exec.Mode}}'` says the same thing to a program.

  refused: The image must already be extracted. `podvm exec` never pulls and never
    extracts: there would be nothing to re-enter, and a verb that creates what
    it claims to attach to is the lie TOOL.md section 4.1 forbids.
";

/// The one sentence that makes the degradation true rather than implied.
///
/// ⛔ Built from the same constants `inspect` reports, so the banner and the
/// machine-readable field cannot say different things.
pub fn degradation() -> String {
    format!(
        "podvm exec: this is a {} re-entry and not an entry into a running \
         container. It shares {} with anything else in this rootfs. It opens \
         no namespace: it is in the process table of this machine, as the \
         pids of the mode line say, and it can see and signal each process \
         that its caller can. It takes the environment that the container \
         started with (TODO/enter.md T-0505, TODO/cli.md T-1765, T-2088)\n",
        crate::images::EXEC_MODE,
        crate::images::EXEC_SHARES,
    )
}

/// The line of the banner of `exec` into `c`: [`joined_line`] where it
/// joins the running run (`joins`), else [`degradation`] (T-2053).
fn exec_line(joins: bool, c: &podvm_supervise::table::Container) -> String {
    if joins {
        joined_line(crate::lifecycle::opened_of(c))
    } else {
        degradation()
    }
}

/// `env` with no variable of a host path for the loader family where the
/// entry has a root (`rooted`): neither resolves there (TODO/enter.md
/// T-2054, OQ-08); and there, no variable of the interposer where the
/// entry preloads none, and then no memo in its descriptors `pass` (items
/// 2 and 3).
fn host_paths_out(mut env: Vec<String>, rooted: bool, pass: &mut Vec<(i64, i64)>) -> Vec<String> {
    if rooted {
        podvm_supervise::table::for_a_root(&mut env, pass);
    }
    env
}

/// The line of `exec` into the running container of the namespace rung
/// whose entry opened `opened` (TODO/cli.md T-2053, OQ-07): it joins the
/// namespaces of the run, so [`degradation`] is not true of it.
pub fn joined_line(opened: podvm_probe::isolation::Opened) -> String {
    format!(
        "podvm exec: this exec joins the running container: it shares {} \
         (inspect gives it as .Exec.Shares). It takes the environment that the \
         container started with (TODO/cli.md T-1765, T-2053)\n",
        opened.exec_shares("namespace"),
    )
}

#[derive(Debug)]
struct Opts {
    env: Vec<String>,
    workdir: Option<String>,
    platform: Option<String>,
    tty: bool,
    /// `-i`: stdin goes to the command, or with `-t` to the pty (T-2043);
    /// with no `-i` none goes (TODO/cli.md T-2180), as in `run`.
    interactive: bool,
    image: Option<String>,
    command: Vec<String>,
    /// `--user`, resolved against the re-entered rootfs like `run` does.
    user: Option<String>,
    /// `--podvm-tier`, resolved against argv[0] after parse like `run` does.
    tier: Option<crate::tier::Want>,
    /// `--podvm-qemu-arg`, one emulator token per occurrence, refused
    /// outside the machine tier rather than silently dropped.
    qemu_args: Vec<String>,
    /// `--podvm-mem`, the validated guest memory in bytes, refused outside
    /// the machine tier rather than silently dropped. TODO/machine.md T-1305.
    mem: Option<u64>,
    /// `--unsafe-host-paths`, as in `run`: the userland opt-out.
    unsafe_host_paths: bool,
    ask: crate::complete::Ask,
}

/// The parser of `exec` for the table of [`crate::number`].
#[cfg(test)]
pub(crate) fn parse_probe(args: &[String]) -> std::result::Result<(), i32> {
    parse(args).map(drop)
}

/// TODO/cli.md T-2180 (QA-B42-07): with no `-i` the command gets the end
/// of input on each target, as docker's `exec` (`names::stdin`); `run`
/// has the same rule.
/// TODO/cli.md T-2070 (C35): `-it` with no terminal on stdin refuses first.
fn no_stdin_without_i(o: Opts) -> std::result::Result<Opts, i32> {
    crate::names::stdin::need_terminal("exec", o.interactive, o.tty)?;
    crate::names::stdin::detach("exec", false, o.interactive, o.tty).map(|()| o)
}

/// ⛔ Parsing stops at the image name, exactly as `run`'s does: everything
/// after it is the payload's, dashes and all.
fn parse(args: &[String]) -> std::result::Result<Opts, i32> {
    // ⭐ TODO/cli.md T-1330, as in `run`'s parser: bundled shorts expand
    // before admission sees them.
    let expanded;
    let args = match crate::parity::expand("exec", args) {
        Ok(a) => {
            expanded = a;
            &expanded
        }
        Err(member) => return Err(crate::parity::refuse_member("exec", &member, EXEC_USAGE)),
    };
    let mut o = Opts {
        env: Vec::new(),
        workdir: None,
        platform: None,
        tty: false,
        interactive: false,
        image: None,
        command: Vec::new(),
        user: None,
        tier: None,
        qemu_args: Vec::new(),
        mem: None,
        unsafe_host_paths: false,
        ask: crate::complete::Ask::default(),
    };
    let mut expecting: Option<&'static str> = None;
    for a in args {
        let payload = expecting == Some("-e") || o.image.is_some(); // T-2087
        crate::names::bytes::word("exec", a, crate::names::bytes::Class::of(payload))?;
        if let Some(flag) = expecting.take() {
            match flag {
                "-e" => o.env.extend(crate::run::env_arg("exec", a)?),
                // PodUtils/podrunner#277: a secret in a file, not in argv.
                "--env-file" => o.env.extend(crate::run::read_env_file("exec", a)?),
                "--env-file0" => o.env.extend(crate::run::read_env_file0("exec", a)?),
                "-w" => o.workdir = Some(a.clone()),
                "--add-host" => crate::complete::add_host(&mut o.ask, "exec", a)?,
                "--user" => o.user = Some(a.clone()),
                "--podvm-tier" => match crate::tier::want(a) {
                    Some(w) => o.tier = Some(w),
                    None => {
                        eprintln!("{}", crate::tier::refusal("exec", a));
                        return Err(EXIT_FLAG_ERROR);
                    }
                },
                "--podvm-qemu-arg" => o.qemu_args.push(a.clone()),
                "--podvm-mem" => {
                    o.mem = Some(crate::number::flag("exec", &crate::number::PODVM_MEM, a)?)
                }
                _ => o.platform = Some(a.clone()),
            }
            continue;
        }
        if o.image.is_some() {
            o.command.push(a.clone());
            continue;
        }
        // ⛔ TODO/cli.md T-0801. The table decides, exactly as it does for
        // `run`: an unlisted flag never reaches an arm, and a `None` row is
        // refused with its own reason.
        if a.starts_with('-') {
            crate::parity::admit("exec", a, EXEC_USAGE)?;
            o.ask
                .seen_flags
                .push(a.split('=').next().unwrap_or(a).to_string());
        }
        match a.as_str() {
            "-h" | "--help" => {
                print!("{EXEC_USAGE}");
                return Err(0);
            }
            "-t" | "--tty" => o.tty = true,
            "-q" | "--quiet" => o.ask.quiet = true,
            "--verbose" => o.ask.verbose = true,
            // TODO/cli.md T-2180 (QA-B42-07): with no `-i` the command
            // gets the end of input (`names::stdin`), as in `run`; with
            // `-t` the pty takes stdin only with `-i` (T-2043).
            "-i" | "--interactive" => o.interactive = true,
            "-e" | "--env" => expecting = Some("-e"),
            "--env-file" => expecting = Some("--env-file"),
            "--env-file0" => expecting = Some("--env-file0"),
            "-w" | "--workdir" => expecting = Some("-w"),
            "-u" | "--user" => expecting = Some("--user"),
            "--platform" => expecting = Some("--platform"),
            "--add-host" => expecting = Some("--add-host"),
            "--podvm-tier" => expecting = Some("--podvm-tier"),
            "--podvm-qemu-arg" => expecting = Some("--podvm-qemu-arg"),
            "--podvm-mem" => expecting = Some("--podvm-mem"),
            other if other.starts_with("--add-host=") => {
                crate::complete::add_host(&mut o.ask, "exec", &other[11..])?
            }
            "--no-source-fixup" => o.ask.no_source_fixup = true,
            "--no-host-cas" => o.ask.no_host_cas = true,
            "--no-steps" => o.ask.no_steps = true,
            "--strict" => o.ask.strict = true,
            "--unsafe-host-paths" => o.unsafe_host_paths = true,
            other if other.starts_with("--strict=") => match &other[9..] {
                // ⭐ T-1415, as in `run`: `--strict=all` keeps refusing
                // every Degraded and Stub difference.
                "all" => {
                    o.ask.strict = true;
                    o.ask.strict_all = true;
                }
                v => {
                    eprintln!("podvm exec: --strict takes all or nothing, not {v:?}");
                    return Err(EXIT_FLAG_ERROR);
                }
            },
            other if other.starts_with("--env=") => {
                o.env.extend(crate::run::env_arg("exec", &other[6..])?)
            }
            other if other.starts_with("--env-file=") => o
                .env
                .extend(crate::run::read_env_file("exec", &other[11..])?),
            other if other.starts_with("--env-file0=") => o
                .env
                .extend(crate::run::read_env_file0("exec", &other[12..])?),
            other if other.starts_with("--user=") => o.user = Some(other[7..].to_string()),
            other if other.starts_with("--workdir=") => o.workdir = Some(other[10..].to_string()),
            other if other.starts_with("--platform=") => o.platform = Some(other[11..].to_string()),
            other if other.starts_with("--podvm-tier=") => {
                match crate::tier::want(&other["--podvm-tier=".len()..]) {
                    Some(w) => o.tier = Some(w),
                    None => {
                        eprintln!(
                            "{}",
                            crate::tier::refusal("exec", &other["--podvm-tier=".len()..])
                        );
                        return Err(EXIT_FLAG_ERROR);
                    }
                }
            }
            other if other.starts_with("--podvm-qemu-arg=") => o
                .qemu_args
                .push(other["--podvm-qemu-arg=".len()..].to_string()),
            other if other.starts_with("--podvm-mem=") => {
                let v = &other["--podvm-mem=".len()..];
                o.mem = Some(crate::number::flag("exec", &crate::number::PODVM_MEM, v)?)
            }
            other if other.starts_with('-') => {
                // ⛔ Unreachable through the table above; an assertion, not a
                // fallback. See `run`'s own arm for why.
                return Err(crate::parity::no_arm("exec", other));
            }
            other => o.image = Some(other.to_string()),
        }
    }
    if let Some(flag) = expecting {
        eprintln!("podvm exec: {flag} needs a value");
        return Err(EXIT_FLAG_ERROR);
    }
    if o.image.is_none() {
        let what = "a container or an image, and a command";
        return Err(crate::parity::missing("exec", EXEC_USAGE, what)); // T-2250
    }
    // ⛔ docker's rule, and podvm's for the same reason: `exec` has no default
    // command. An image's Cmd is what `run` starts, not what a second entry
    // re-runs, and silently re-running it is a process the caller did not ask
    // for.
    if o.command.is_empty() {
        let what = "a command (`exec` never falls back to the Cmd of the image)";
        return Err(crate::parity::missing("exec", EXEC_USAGE, what)); // T-2250
    }
    Ok(o)
}

pub(crate) mod enter;
mod init; // TODO/enter.md T-2002
pub(crate) mod ns;
pub(crate) mod tty;
use enter::*;

mod command;
pub use command::*;

#[cfg(test)]
mod tests;

/// The working directory of an `exec` with no `-w`: the one of the record
/// (OQ-05 of the outside pass, TODO/cli.md T-1970), else `/`.
pub(crate) fn workdir_of(recorded: &str) -> String {
    if recorded.starts_with('/') {
        recorded.to_string()
    } else {
        "/".to_string()
    }
}

/// True where `dir` is the guest path of a bind of the record (`run -d`
/// on the namespace rung, `PODVM_BINDS`) or under it: the unit's mount
/// namespace holds it, and the tree of the image does not (OR-04 of the
/// outside pass of 2026-11-18, TODO/cli.md T-1970).
pub(crate) fn in_bind(env: &[String], dir: &str) -> bool {
    // TODO/enter.md T-2101: an overlay volume of the record too.
    let layers = podvm_supervise::launcher::overlays_of(env);
    let binds = podvm_supervise::launcher::binds_of(env);
    let guests = binds
        .iter()
        .map(|b| &b.guest)
        .chain(layers.iter().map(|l| &l.guest));
    guests.into_iter().any(|g| {
        let g = g.trim_end_matches('/');
        dir == g || dir.strip_prefix(g).is_some_and(|r| r.starts_with('/'))
    })
}

/// PodUtils/podvm#489: `exec --platform P NAME` of a container refuses a
/// platform that is not the one of the container's image, as the image path
/// refuses one that the store does not hold. Before, the flag was accepted
/// and ignored.
pub(crate) fn container_platform(
    store: &podvm_image::Store,
    target: &str,
    want: &podvm_image::platform::Platform,
) -> Result<(), i32> {
    let Ok(c) = podvm_supervise::get(store, target) else {
        return Ok(());
    };
    let Ok(r) = crate::lifecycle::image_of::record_of(store, &c) else {
        return Ok(());
    };
    if r.os == want.os && r.architecture == want.arch {
        return Ok(());
    }
    eprintln!(
        "podvm exec: the container {target} runs {} for {}/{}, and {want} was asked for; \
         exec enters the container's own platform, so drop --platform or name an image",
        c.image, r.os, r.architecture
    );
    Err(podvm_image::error::EXIT_RUNTIME_ERROR)
}
