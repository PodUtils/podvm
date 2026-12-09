//! The values of the flags of the hardening line (TODO/cli.md T-1655),
//! `--podvm-cpus` (T-1654) and the file of `--env-file` (T-0801).

use super::*;

pub(super) use super::bound::timeout;

/// One `--ulimit`, checked now so that a bad spec is a flag error before
/// anything is fetched. TODO/cli.md T-1655.
pub(super) fn ulimit(verb: &str, a: &str) -> Result<String, i32> {
    match podvm_enter::ulimit(a) {
        Ok(_) => Ok(a.to_string()),
        Err(why) => {
            eprintln!("podvm {verb}: --ulimit {why}");
            Err(EXIT_FLAG_ERROR)
        }
    }
}

/// TODO/cli.md T-1827: the `--ulimit` values of a run as the plan takes
/// them. The last value of each resource wins, as docker and podman keep
/// it (podcrates `v0.45.0` refuses two limits of one resource). `own`
/// gives the hard limit that podvm has for a resource number: `-1` takes
/// it where it is finite, and a hard value over it is refused with both
/// numbers, before anything runs.
pub(crate) fn ulimit_plan(
    specs: &[String],
    own: &dyn Fn(u64) -> Option<u64>,
) -> Result<Vec<String>, String> {
    let mut last: Vec<podvm_enter::Limit> = Vec::new();
    for spec in specs {
        let l = podvm_enter::ulimit(spec)?;
        last.retain(|e| e.resource != l.resource);
        last.push(l);
    }
    let inf = pod_enter_infinity();
    let mut out = Vec::new();
    for mut l in last {
        if let Some(h) = own(l.resource.number()).filter(|h| *h != inf) {
            if l.soft == inf {
                l.soft = h;
            }
            if l.hard == inf {
                l.hard = h;
            }
            if l.hard > h {
                return Err(format!(
                    "{}: the hard value {} is over the hard limit {h} of {} that podvm \
                     has, and podvm cannot raise it",
                    l.resource.word(),
                    l.hard,
                    l.resource.name()
                ));
            }
        }
        out.push(if l.soft == l.hard {
            format!("{}={}", l.resource.word(), render(l.soft))
        } else {
            format!(
                "{}={}:{}",
                l.resource.word(),
                render(l.soft),
                render(l.hard)
            )
        });
    }
    Ok(out)
}

fn pod_enter_infinity() -> u64 {
    podvm_enter::ulimit("nofile=-1")
        .map(|l| l.hard)
        .unwrap_or(u64::MAX)
}

fn render(v: u64) -> String {
    if v == pod_enter_infinity() {
        "-1".to_string()
    } else {
        v.to_string()
    }
}

/// [`ulimit_plan`] with the hard limits of this process, refused as a
/// flag error.
pub(super) fn ulimits_of(verb: &str, specs: &[String]) -> Result<Vec<String>, i32> {
    if specs.is_empty() {
        return Ok(Vec::new());
    }
    let own = |n: u64| podvm_probe::sys::prlimit(n).ok().map(|(_, hard)| hard);
    ulimit_plan(specs, &own).map_err(|why| {
        eprintln!("podvm {verb}: --ulimit {why} (TODO/cli.md T-1827)");
        EXIT_FLAG_ERROR
    })
}

/// One `--security-opt`: `no-new-privileges` (also `:true`, `=true`) sets
/// the bit in the child; each other option is refused by name, because no
/// security backend of podvm takes it. TODO/cli.md T-1655.
pub(super) fn security_opt(verb: &str, a: &str) -> Result<bool, i32> {
    match a {
        "no-new-privileges" | "no-new-privileges:true" | "no-new-privileges=true" => Ok(true),
        "no-new-privileges:false" | "no-new-privileges=false" => Ok(false),
        // TODO/cli.md T-1829: the option is known; its value is not.
        other
            if other.starts_with("no-new-privileges=")
                || other.starts_with("no-new-privileges:") =>
        {
            eprintln!(
                "podvm {verb}: --security-opt {other:?}: no-new-privileges takes true or \
                 false, and {:?} is neither (TODO/cli.md T-1829)",
                &other["no-new-privileges=".len()..]
            );
            Err(EXIT_FLAG_ERROR)
        }
        other => {
            eprintln!(
                "podvm {verb}: --security-opt {other:?} is refused: podvm takes \
                 no-new-privileges only; seccomp, apparmor, label and the rest have \
                 no backend here (TODO/cli.md T-1655)"
            );
            Err(EXIT_FLAG_ERROR)
        }
    }
}

/// One `--cap-add` or `--cap-drop` (PodUtils/podvm#751 ask 3): `ALL` or
/// a capability of Linux, with or without `CAP_`, in each case, as docker
/// reads it. The record keeps the word; `Hardening::caps` gives the set,
/// which pod-enter applies before the exec. An unknown name is refused
/// with docker's words and 125.
pub(super) fn cap(verb: &str, flag: &str, a: &str, list: &mut Vec<String>) -> Result<(), i32> {
    if let Err(why) = podvm_enter::caps::name(flag, a) {
        eprintln!("podvm {verb}: {why}");
        return Err(EXIT_FLAG_ERROR);
    }
    list.push(a.to_string());
    Ok(())
}

/// One `--tmpfs PATH[:OPTIONS]`. TODO/cli.md T-1655. PATH is an absolute
/// guest path; `size=N` makes it a tmpfs with a limit (TODO/machine.md
/// T-1968, `run::tmpfs`); `ro` makes it read-only; `rw`, `nosuid`, `nodev`,
/// `exec` and `noexec` are read and change nothing; `mode=` gives the mode
/// of the directory (TODO/cli.md T-2070, OR-B38-16; `run::tmpfs::mode`);
/// each other option is refused by name.
pub(super) fn tmpfs(verb: &str, spec: &str, o: &mut Opts) -> Result<(), i32> {
    let (path, opts) = spec.split_once(':').unwrap_or((spec, ""));
    let refuse = |why: String| {
        eprintln!("podvm {verb}: --tmpfs {spec:?}: {why}");
        EXIT_FLAG_ERROR
    };
    if !path.starts_with('/') || path == "/" {
        return Err(refuse("the path must be absolute and not /".to_string()));
    }
    let path = path.trim_end_matches('/').to_string();
    for opt in opts.split(',').filter(|x| !x.is_empty()) {
        match opt.split_once('=').map_or(opt, |(k, _)| k) {
            "size" => super::super::tmpfs::sized(&path, opt.split_once('=').map_or("", |x| x.1), o)
                .map_err(refuse)?, // TODO/machine.md T-1968: a mount with a limit
            "mode" => super::super::tmpfs::mode(&path, opt.split_once('=').map_or("", |x| x.1), o)
                .map_err(refuse)?,
            "rw" | "nosuid" | "nodev" | "exec" | "noexec" => {}
            "ro" => o.ro_volumes.push(path.clone()),
            other => return Err(refuse(format!("the option {other:?} is not taken"))),
        }
    }
    // TODO/cli.md T-2108: the record keeps the last `--tmpfs` of a path,
    // as docker's map `HostConfig.Tmpfs` does.
    record_mount(
        o,
        podvm_supervise::table::Mount {
            kind: podvm_supervise::table::MountKind::Tmpfs,
            source: String::new(),
            destination: path.clone(),
            options: opts.to_string(),
            rw: !opts.split(',').any(|x| x == "ro"),
            tier_mode: None,
        },
    );
    o.tmpfs.push(path);
    Ok(())
}

/// TODO/cli.md T-2108: one mount of the record, in the order given; a later
/// mount of the same kind and destination takes the place of the first.
fn record_mount(o: &mut Opts, m: podvm_supervise::table::Mount) {
    let list = o.hardening.mounts.get_or_insert_with(Vec::new);
    list.retain(|x| x.kind != m.kind || x.destination != m.destination);
    list.push(m);
}

/// One `-v`: the pair, and its guest path in the read-only list where the
/// options hold `ro`. TODO/enter.md T-1653, TODO/cli.md T-1655.
pub(super) fn volume(verb: &str, spec: &str, o: &mut Opts) -> std::result::Result<(), i32> {
    let (mut v, mode) = crate::lifecycle::volume::parse(spec).map_err(|why| {
        eprintln!("podvm {verb}: -v {spec:?}: {why}");
        EXIT_FLAG_ERROR
    })?;
    // TODO/enter.md T-1804: one spelling of the guest path, here, for the
    // volume and for each table built from it. `/data/` and `/data` were
    // two entries, and the `rw:` one widened a `:ro` volume.
    v.guest = crate::lifecycle::volume::guest_spelling(&v.guest);
    o.volume_given
        .push(spec.split(':').next().unwrap_or_default().to_string());
    super::super::overlay::note_mode(mode, &v.guest, o); // :ro, :overlay (T-2101)
    use crate::lifecycle::volume::Mode;
    record_mount(
        o,
        podvm_supervise::table::Mount {
            kind: podvm_supervise::table::MountKind::Bind,
            source: v.host.clone(),
            destination: v.guest.clone(),
            options: spec.splitn(3, ':').nth(2).unwrap_or_default().to_string(),
            rw: !matches!(mode, Mode::Ro | Mode::Mapped { ro: true }),
            tier_mode: None,
        },
    );
    o.volumes.push(v);
    Ok(())
}

/// `-e NAME=VALUE` as given; `-e NAME` takes the value of the caller's
/// environment, and names nothing where the caller does not set NAME, as
/// docker does (TODO/cli.md T-1765).
pub(super) fn from_host(e: &str) -> Option<String> {
    if e.contains('=') {
        return Some(e.to_string());
    }
    std::env::var_os(e).map(|v| format!("{e}={}", v.to_string_lossy()))
}

/// TODO/cli.md T-1828: `-e` and `--env` with a name. `-e =V` set nothing
/// and exited 0; docker and podman refuse it.
pub(crate) fn env_arg(verb: &str, e: &str) -> std::result::Result<Option<String>, i32> {
    if e.is_empty() || e.starts_with('=') {
        eprintln!("podvm {verb}: -e takes NAME=VALUE or NAME, with a name, not {e:?}");
        return Err(EXIT_FLAG_ERROR);
    }
    Ok(from_host(e))
}

/// TODO/cli.md T-1828: a repeated `--label` key keeps its last value, as
/// podman does.
pub(crate) fn push_label(labels: &mut Vec<String>, kv: String) {
    let key = kv
        .split_once('=')
        .map(|(k, _)| k.to_string())
        .unwrap_or_default();
    labels.retain(|l| l.split_once('=').map(|(k, _)| k) != Some(key.as_str()));
    labels.push(kv);
}

/// `--report` is a flag of `run` only (TODO/cli.md T-1695).
pub(super) fn report(verb: &str) -> std::result::Result<(), i32> {
    if verb == "run" {
        return Ok(());
    }
    eprintln!(
        "podvm {verb}: --report is a flag of `run`: one report for each run (TODO/cli.md T-1695)"
    );
    Err(EXIT_FLAG_ERROR)
}

/// TODO/cli.md T-1831: `create -d` printed an id and started nothing.
pub(super) fn create_detach(verb: &str, o: &Opts) -> std::result::Result<(), i32> {
    if verb == "create" && o.detach {
        eprintln!(
            "podvm create: -d is refused: create starts nothing; `podvm start NAME` \
             starts the container (TODO/cli.md T-1831)"
        );
        return Err(EXIT_FLAG_ERROR);
    }
    Ok(())
}

/// `--label KEY[=VALUE]` as `KEY=VALUE` (TODO/cli.md T-1695).
pub(super) fn label(verb: &str, a: &str) -> std::result::Result<String, i32> {
    let (k, v) = a.split_once('=').unwrap_or((a, ""));
    if k.is_empty() || k.contains(char::is_whitespace) {
        eprintln!("podvm {verb}: --label takes KEY=VALUE with a key, not {a:?}");
        return Err(EXIT_FLAG_ERROR);
    }
    Ok(format!("{k}={v}"))
}

/// The SPEC of `--podvm-confine` (TODO/enter.md T-1658).
pub(super) fn confine(verb: &str, a: &str) -> std::result::Result<podvm_enter::confine::Ask, i32> {
    podvm_enter::confine::parse(a).map_err(|why| {
        eprintln!(
            "podvm {verb}: --podvm-confine takes read=P,...;write=P,...;exec=P,...;connect=PORT,...: {why}"
        );
        EXIT_FLAG_ERROR
    })
}

/// The vCPUs of `--podvm-cpus`: a whole number from 1 to 64.
/// TODO/cli.md T-1654.
pub(super) fn cpus(verb: &str, a: &str) -> std::result::Result<u32, i32> {
    crate::number::flag(verb, &crate::number::PODVM_CPUS, a).map(|n| n as u32)
}

/// `--network`: `broker` (TODO/net.md T-1665) or `host` (TODO/cli.md
/// T-2087: the network of this machine, which a rung with no network
/// namespace gives), one of them; podvm has no network namespace to select.
pub(super) fn network(verb: &str, a: &str, o: &mut Opts) -> Result<(), i32> {
    match a {
        "broker" if !o.net_host => o.broker = true,
        "host" if !o.broker => o.net_host = true,
        _ => {
            eprintln!(
                "podvm {verb}: --network takes broker or host, one of them, not {a:?}: podvm has \
                 no network namespace to select; `--network host` shares the network of this \
                 machine, and `--network broker` holds the payload to an egress broker \
                 (TODO/net.md T-1665)"
            );
            return Err(EXIT_FLAG_ERROR);
        }
    }
    Ok(())
}

/// `--ports`: a list of ports, 1 to 65535, for the broker.
pub(super) fn ports(verb: &str, a: &str) -> Result<Vec<u16>, i32> {
    a.split(',')
        .filter(|p| !p.is_empty())
        .map(|p| crate::number::flag(verb, &crate::number::PORTS, p).map(|n| n as u16))
        .collect()
}

/// TODO/cli.md T-1815: `-t` with `-d`, or on `create`, is refused by name.
/// A detached terminal needs a launcher that holds the master, which podvm
/// has not; the run took the flag and gave the payload no terminal.
/// The rules of stdin of `run` and `create` (`names::stdin`): `-i` with
/// `-t` needs a terminal on stdin (TODO/cli.md T-2070, decision C35); with
/// no `-i` a foreground run gives the payload the end of input (T-2180);
/// `run -d`, `create` and `--podvm-sealed` keep stdin.
pub(crate) fn stdin_of(verb: &str, o: &Opts) -> std::result::Result<(), i32> {
    crate::names::stdin::need_terminal(verb, o.interactive, o.tty)?;
    let keep = verb != "run" || o.detach || o.sealed;
    crate::names::stdin::detach(verb, keep, o.interactive, o.tty)
}

pub(super) fn detached_tty(verb: &str, o: &Opts) -> std::result::Result<(), i32> {
    if o.tty && (o.detach || verb == "create") {
        eprintln!(
            "podvm {verb}: -t is refused for a detached container: podvm gives a \
             terminal to a foreground run only, and a detached payload would get none \
             (TODO/cli.md T-1815)"
        );
        return Err(EXIT_FLAG_ERROR);
    }
    Ok(())
}

/// The usage text for whichever verb this parser is serving.
///
/// ⛔ `create` shares `run`'s parser, so before this existed `podvm create
/// --no-such-flag` answered `podvm run: unknown option` and printed
/// `usage: podvm run`, naming a verb the caller had not typed. A diagnostic
/// that names the wrong operation is the class TODO/cli.md T-0805 exists to
/// close, and T-0804 forbids outright.
pub fn usage(verb: &str) -> String {
    let mut s = format!("usage: podvm {verb} [options] <image> [command] [arg...]\n\n");
    if verb != "run" {
        // ⭐ Said rather than implied. The option set below is `run`'s, because
        // one parser serves both, and `podvm system info` says the same thing
        // about the same rows instead of holding a second copy of them.
        s.push_str(&format!(
            "  note: podvm {verb} takes podvm run's option set, listed below, because one\n    \
             parser serves both. `podvm system info` lists those rows under `run`.\n\n"
        ));
    }
    // TODO/cli.md T-1831: `create` starts nothing and writes no report, so
    // its help lists neither -d nor --report.
    if verb == "create" {
        s.push_str(&without_blocks(RUN_OPTIONS, &["-d, --detach", "--report"]));
    } else {
        s.push_str(RUN_OPTIONS);
    }
    s
}

/// The option text with each block whose first line starts with one of
/// `heads` left out. A block is its first line (`  -x` or `  --x`) and the
/// lines that continue it (indented deeper).
fn without_blocks(text: &str, heads: &[&str]) -> String {
    let mut out = String::new();
    let mut skip = false;
    for line in text.lines() {
        // The first line of the text has no indent: the string's `\`
        // continuation eats it. A block starts with an option either way.
        let t = line.trim_start();
        if t.starts_with('-') && line.len() - t.len() <= 2 {
            skip = heads.iter().any(|h| t.starts_with(h));
        }
        if !skip {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

/// TODO/cli.md T-1829: no image: the usage line and the cause on stderr,
/// not the whole help (11 kB), and docker's exit 1.
pub(super) fn no_image(verb: &str) -> i32 {
    let u = usage(verb);
    eprintln!("{}", u.lines().find(|l| !l.trim().is_empty()).unwrap_or(""));
    eprintln!("podvm {verb}: an image is needed; `podvm {verb} --help` prints each option");
    EXIT_CLI_ERROR
}
