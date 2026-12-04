//! TODO/cli.md T-2180 (QA-B42-07) and T-2070 (OR-B38-13): stdin reaches
//! the payload only with `-i`, as docker's. With no `-i` the payload reads
//! the end of input at once, and podvm reads nothing of the caller's
//! stdin, so the `while read` loop of a script that calls `podvm run` keeps
//! its lines. With `-t` and no `-i` the pty takes no input.
//!
//! One table: (verb, `-i`, `-t`) on each tier that this host enters. The
//! caller's stdin is a regular file that the test shares with podvm (one
//! open file, one offset), so the bytes that are left after the run are
//! the bytes that nobody read. The payload is `cat; echo end`; with `-t`
//! it is a `cat` in the background that the shell kills after 3 s, as a
//! `cat` of a pty with no input never ends. (`timeout`, a timer, does not
//! end its command on the syscall tier: a defect of that tier.)
//!
//! The tiers: the rung that podvm takes here (root: the namespace rung of
//! root; a user: podvm's own user namespace), with `PODVM_USERNS=0` for
//! root (the namespace of pod-enter), the rung of a host that refuses each
//! user namespace for a user (the userland rung, `tty_session::Prep`), the
//! syscall tier, and the machine tier where `/dev/kvm` opens. A tier that
//! does not enter here gives one SKIP line.
//!
//! TODO/cli.md T-2070 (decision C35): `-i` with `-t` and a file on stdin
//! refuses with "the input device is not a TTY" and 1, as docker's, and
//! reads nothing of the file (`it_pipe_stdin.rs` has the rows of a pipe
//! and of a terminal).

mod host_image;
mod tty_session;
use host_image::text;
use tty_session::{can_prep_no_userns, podvm_on, pty, Prep};

use std::io::Read;
use std::path::Path;
use std::process::{Output, Stdio};
use std::time::Duration;

const IMAGE: &str = "localhost/t2180:1";
const DATA: &[u8] = b"line-one-t2180\nline-two-t2180\n";
const MARK: &str = "line-one-t2180";
const BOUND: Duration = Duration::from_secs(120);

/// One tier of the table: its name, how podvm runs, the flags before the
/// image, and whether it keeps a container for `exec`.
struct Tier {
    name: &'static str,
    prep: Prep,
    env: Option<(&'static str, &'static str)>,
    flags: &'static [&'static str],
    exec: bool,
}

/// podvm with `args`, stdin the file `input`, bounded by [`BOUND`].
fn bounded(store: &Path, t: &Tier, args: &[&str], input: Stdio) -> Result<Output, String> {
    let mut c = podvm_on(store, t.prep);
    if let Some((k, v)) = t.env {
        c.env(k, v);
    }
    let child = c
        .args(args)
        .stdin(input)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|e| format!("spawn: {e}"))?;
    let pid = child.id();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        let _ = tx.send(child.wait_with_output());
    });
    match rx.recv_timeout(BOUND) {
        Ok(Ok(out)) => Ok(out),
        _ => {
            let _ = std::process::Command::new("kill")
                .args(["-9", &pid.to_string()])
                .status();
            Err(format!("podvm did not end in {} s", BOUND.as_secs()))
        }
    }
}

/// The outcome of one row.
#[derive(Clone, Copy, PartialEq)]
enum Want {
    /// `-i`: the payload reads the file to its end.
    Reads,
    /// No `-i`: the payload reads nothing.
    NoInput,
    /// `-it` on a file: podvm refuses with 1 and reads nothing (C35).
    Refused,
}

/// The rule of one row: the output holds the data only with `-i`, the
/// caller's file keeps each byte only with no `-i`, and the payload ends;
/// a refusal exits 1 with the line and reads nothing.
fn check(store: &Path, dir: &Path, t: &Tier, args: &[&str], want: Want) -> Result<(), String> {
    let stdin = want == Want::Reads;
    let path = dir.join("input");
    std::fs::write(&path, DATA).map_err(|e| e.to_string())?;
    let mut ours = std::fs::File::open(&path).map_err(|e| e.to_string())?;
    let theirs = ours.try_clone().map_err(|e| e.to_string())?;
    let out = bounded(store, t, args, Stdio::from(theirs))?;
    let mut rest = Vec::new();
    ours.read_to_end(&mut rest).map_err(|e| e.to_string())?;
    let stdout = text(&out.stdout);
    let mut why = Vec::new();
    if want == Want::Refused {
        if out.status.code() != Some(1)
            || !text(&out.stderr).contains("the input device is not a TTY")
        {
            why.push("-it on a file: no exit 1 with the line of docker");
        }
    } else if out.status.code() != Some(0) || !stdout.contains("end") {
        why.push("the payload did not end with 0 and `end`");
    }
    if stdin != stdout.contains(MARK) {
        why.push(if stdin {
            "-i: the data did not reach the payload"
        } else {
            "no -i: the data reached the payload"
        });
    }
    if stdin == (rest == DATA) {
        why.push(if stdin {
            "-i: the caller's stdin was not read to its end"
        } else {
            "no -i: podvm read the caller's stdin"
        });
    }
    if why.is_empty() {
        return Ok(());
    }
    Err(format!(
        "{}: {:?}, stdout {stdout:?}, left {:?}, stderr {:?}",
        why.join("; "),
        out.status,
        text(&rest),
        text(&out.stderr)
    ))
}

#[test]
fn stdin_reaches_the_payload_only_with_i() {
    let Some(tar) = host_image::layout(IMAGE, &["cat", "sleep"]) else {
        eprintln!("T-2180: this host has no glibc or dash at the x86_64 paths; skipped");
        return;
    };
    unsafe extern "C" {
        fn geteuid() -> u32;
    }
    // SAFETY: geteuid takes nothing and cannot fail.
    let root = unsafe { geteuid() } == 0;
    let tiers = [
        Tier {
            name: "the rung of this host",
            prep: Prep::Host,
            env: None,
            flags: &[],
            exec: true,
        },
        Tier {
            name: "PODVM_USERNS=0 (root)",
            prep: Prep::Host,
            env: Some(("PODVM_USERNS", "0")),
            flags: &[],
            exec: true,
        },
        Tier {
            name: "no user namespace (userland rung, a user)",
            prep: Prep::NoUserns,
            env: None,
            flags: &[],
            exec: true,
        },
        Tier {
            name: "syscall tier",
            prep: Prep::Host,
            env: None,
            flags: &["--podvm-tier=syscall"],
            exec: false,
        },
        Tier {
            name: "machine tier",
            prep: Prep::Host,
            env: None,
            flags: &["--podvm-tier=machine"],
            exec: false,
        },
    ];
    let ptys = pty().is_some();
    if !ptys {
        eprintln!("SKIP T-2180: /dev/ptmx does not open here: the rows of -t");
    }
    let (dir, store) = host_image::store_with("t2180", tar);
    let payload = ["sh", "-c", "cat; echo end"];
    // A job of a shell with no job control reads `/dev/null` unless it
    // names its stdin: descriptor 3 is the one of the shell.
    let payload_t = [
        "sh",
        "-c",
        "exec 3<&0; cat <&3 & sleep 3; kill $! 2>/dev/null; echo end",
    ];
    let mut failures = Vec::new();
    let mut entered = 0;
    for t in &tiers {
        let skip = match t.name {
            "PODVM_USERNS=0 (root)" if !root => Some("a user: podvm needs its own namespace"),
            "no user namespace (userland rung, a user)" if root => {
                Some("root: a user namespace of the test makes no caller that exists")
            }
            "no user namespace (userland rung, a user)" if !can_prep_no_userns() => {
                Some("this host refuses a user namespace to the test")
            }
            "machine tier" if std::fs::File::open("/dev/kvm").is_err() => {
                Some("no /dev/kvm: a guest under TCG outlasts the bound of the test")
            }
            _ => None,
        };
        if let Some(why) = skip {
            eprintln!("SKIP T-2180 {}: {why}", t.name);
            continue;
        }
        // The tier enters here, or the rows are skipped with its line.
        let mut probe = vec!["run", "--rm"];
        probe.extend(t.flags);
        probe.extend([IMAGE, "sh", "-c", "true"]);
        match bounded(&store, t, &probe, Stdio::null()) {
            Ok(o) if o.status.success() => {}
            Ok(o) => {
                let line = text(&o.stderr);
                let first = line.lines().next().unwrap_or("");
                eprintln!("SKIP T-2180 {}: it does not enter here: {first}", t.name);
                continue;
            }
            Err(e) => {
                eprintln!("SKIP T-2180 {}: {e}", t.name);
                continue;
            }
        }
        entered += 1;
        let name = format!("t2180-{entered}");
        if t.exec {
            let mut d = vec!["run", "-d", "--name", &name];
            d.extend(t.flags);
            d.extend([IMAGE, "sleep", "300"]);
            let o = bounded(&store, t, &d, Stdio::null()).unwrap_or_else(|e| panic!("{e}"));
            assert!(
                o.status.success(),
                "{}: run -d: {}",
                t.name,
                text(&o.stderr)
            );
        }
        // (the flags of the row, the outcome)
        let rows: [(&[&str], Want); 4] = [
            (&[], Want::NoInput),
            (&["-i"], Want::Reads),
            (&["-t"], Want::NoInput),
            (&["-i", "-t"], Want::Refused),
        ];
        for verb in ["run", "exec"] {
            if verb == "exec" && !t.exec {
                continue;
            }
            for (flags, want) in rows {
                if flags.contains(&"-t") && !ptys {
                    continue;
                }
                let mut args = vec![verb];
                if verb == "run" {
                    args.push("--rm");
                    args.extend(t.flags);
                }
                args.extend(flags);
                args.push(if verb == "run" { IMAGE } else { name.as_str() });
                args.extend(if flags.contains(&"-t") {
                    payload_t
                } else {
                    payload
                });
                if let Err(why) = check(&store, &dir, t, &args, want) {
                    failures.push(format!("{} {args:?}: {why}", t.name));
                }
            }
        }
        if t.exec {
            let _ = bounded(&store, t, &["rm", "-f", &name], Stdio::null());
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(entered > 0, "no tier entered on this host");
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
