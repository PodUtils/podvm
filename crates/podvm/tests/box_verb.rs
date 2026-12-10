//! TODO/cli.md T-2305 (PodUtils/podvm#783): `podvm box`.
//!
//! 1. The zero-mutation rule of the issue: the help and each refusal of
//!    the parse make no file in a clean `HOME` with no `PODVM_STORE`.
//! 2. The kept box: `podvm box -- sh -c 'exit 7'` exits 7, a second
//!    `podvm box` takes the same box (one container, the name from the
//!    directory), and the box sees the directory at the same path.
//! 3. TODO/cli.md T-2306 and T-2310: the verbs `ls`, `stat`, `stop`,
//!    `exec`, `start`, `up`, `new` and `rm` read the record of the box
//!    (`logs`, `restart`, `cp` and `attach` have a proof by hand on the
//!    cloud host, TODO/cli.md T-2310), `exec` refuses a box
//!    that `podvm box stop` stopped, and a start that fails leaves a
//!    record whose next line is true.
//! 4. TODO/cli.md T-2307: `--trust untrusted` on a kept box of the grade
//!    `cooperative_only` exits 79, and `--allow-degraded` runs it.
//! 5. TODO/cli.md T-2312: `--kernel own` on a kept box of a host rung
//!    exits 80, and `--allow-degraded` does not cross the profile.

mod host_image;
use host_image::text;
use std::path::Path;
use std::process::{Command, Output, Stdio};

/// podvm `args` in `cwd`, with `HOME` at `home` and the store from `store`
/// (`None`: no `PODVM_STORE`, so the store is under `HOME`).
fn podvm(cwd: &Path, home: &Path, store: Option<&Path>, args: &[&str]) -> Output {
    let mut c = Command::new(env!("CARGO_BIN_EXE_podvm"));
    c.args(args)
        .current_dir(cwd)
        .env("HOME", home)
        .env("PODVM_SPARE_TREE", "0")
        .env_remove("PODVM_STORE")
        .env_remove("XDG_DATA_HOME")
        .env_remove("XDG_STATE_HOME")
        .env_remove("XDG_CACHE_HOME")
        .env_remove("XDG_CONFIG_HOME")
        .stdin(Stdio::null());
    if let Some(s) = store {
        c.env("PODVM_STORE", s);
    }
    c.output().unwrap()
}

/// Each path under `dir`, sorted.
fn tree(dir: &Path) -> Vec<String> {
    let mut out = Vec::new();
    let mut todo = vec![dir.to_path_buf()];
    while let Some(d) = todo.pop() {
        for e in std::fs::read_dir(&d).unwrap().flatten() {
            out.push(e.path().display().to_string());
            if e.file_type().is_ok_and(|t| t.is_dir()) {
                todo.push(e.path());
            }
        }
    }
    out.sort();
    out
}

#[test]
fn the_help_and_a_refusal_of_box_make_no_file() {
    let home = std::env::temp_dir().join(format!("podvm-t2305-home-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let work = home.join("work");
    std::fs::create_dir_all(&work).unwrap();
    // (the arguments, the exit code, the word of stderr)
    let cases: &[(&[&str], i32, &str)] = &[
        (&["box", "--help"], 0, ""),
        (&["box", "-h"], 0, ""),
        (&["help", "box"], 0, ""),
        (&["box", "--name", "b1", "--help"], 0, ""),
        (&["box", "--bogus"], 125, "--bogus"),
        (&["box", "--name"], 125, "needs a value"),
        (&["box", "--name", "bad/name"], 125, "--name takes"),
        (&["box", "--image="], 125, "--image"),
        (&["box", "upp"], 1, "no verb of box"),
        // TODO/cli.md T-2307: the trust.
        (&["box", "--trust", "untrusted", "--help"], 0, ""),
        (&["box", "--trust", "maybe"], 125, "--trust takes"),
        (&["box", "--trust"], 125, "needs a value"),
        (&["box", "--allow-degraded=1"], 125, "takes no value"),
        // TODO/cli.md T-2312: the profile.
        (&["box", "--kernel", "own", "--help"], 0, ""),
        (&["box", "--kernel", "mine"], 125, "--kernel takes"),
        (&["box", "--kernel"], 125, "needs a value"),
        (&["box", "--allow-emulation=1"], 125, "takes no value"),
        // TODO/cli.md T-2310: each verb of the box.
        (&["box", "ls", "--help"], 0, ""),
        (&["box", "ls", "--bogus"], 125, "--bogus"),
        (&["box", "ls", "b1"], 1, "one word too many"),
        (&["box", "exec", "--help"], 0, ""),
        (&["box", "exec", "b1", "--bogus"], 125, "--bogus"),
        (&["box", "exec", "b1"], 1, "a COMMAND after --"),
        (&["box", "stop", "-h"], 0, ""),
        (&["box", "stop", "--bogus"], 125, "--bogus"),
        (&["box", "start", "--help"], 0, ""),
        (&["box", "start", "--name"], 125, "needs a value"),
        (&["box", "rm", "--help"], 0, ""),
        (&["box", "rm", "-f"], 125, "-f"),
        (&["box", "logs", "--help"], 0, ""),
        (&["box", "logs", "--bogus"], 125, "--bogus"),
        (&["box", "logs", "--tail", "x"], 125, "--tail takes"),
        (&["box", "restart", "-h"], 0, ""),
        (&["box", "restart", "--bogus"], 125, "--bogus"),
        (&["box", "cp", "--help"], 0, ""),
        (&["box", "cp", "--bogus"], 125, "--bogus"),
        (&["box", "cp", "a", "b"], 1, "NAME:PATH"),
        (&["box", "cp", "b1:/a"], 1, "SRC and DST"),
        (&["box", "up", "--help"], 0, ""),
        (&["box", "up", "--bogus"], 125, "--bogus"),
        (&["box", "up", "--", "true"], 1, "takes no COMMAND"),
        (&["box", "up", "--trust", "maybe"], 125, "--trust takes"),
        (&["box", "new", "-h"], 0, ""),
        (&["box", "new", "--bogus"], 125, "--bogus"),
        (&["box", "new", "b1", "b2"], 1, "two names"),
        (&["box", "new", "bad/name"], 125, "--name takes"),
        (&["box", "attach", "--help"], 0, ""),
        (&["box", "attach", "--bogus"], 125, "--bogus"),
        (&["box", "attach", "b1"], 125, "not a terminal"),
        (&["box", "stat", "--help"], 0, ""),
        (&["box", "stat", "--bogus"], 125, "--bogus"),
        // TODO/cli.md T-2306: the data of a box.
        (&["box", "rm", "--keep-data", "--help"], 0, ""),
        (&["box", "rm", "--keep-data=1"], 125, "takes no value"),
        (&["box", "volumes", "--help"], 0, ""),
        (&["box", "volumes", "--bogus"], 125, "--bogus"),
        (&["box", "volumes", "b1", "b2"], 1, "one word too many"),
        (&["box", "rebuild", "-h"], 0, ""),
        (&["box", "rebuild", "--image"], 125, "needs a value"),
        (&["box", "rebuild", "--keep-data"], 125, "--keep-data"),
        // TODO/cli.md T-2274: the opt-in of `[setup]` and `provision`.
        (&["box", "--trust-repo", "--help"], 0, ""),
        (&["box", "--trust-repo=1"], 125, "takes no value"),
        (&["box", "up", "--trust-repo=yes"], 125, "takes no value"),
        (&["box", "provision", "--help"], 0, ""),
        (&["box", "provision", "--bogus"], 125, "--bogus"),
        (&["box", "provision", "--trust-repo"], 125, "--trust-repo"),
        (&["box", "provision", "b1", "b2"], 1, "one word too many"),
    ];
    for (args, code, word) in cases {
        let o = podvm(&work, &home, None, args);
        assert_eq!(
            o.status.code(),
            Some(*code),
            "{args:?}: {}",
            text(&o.stderr)
        );
        assert!(
            text(&o.stderr).contains(word),
            "{args:?}: {}",
            text(&o.stderr)
        );
        if *code == 0 {
            let usage = match args.get(1) {
                Some(w) if !w.starts_with('-') && args[0] == "box" => {
                    format!("usage: podvm box {w}")
                }
                _ => "usage: podvm box".to_string(),
            };
            assert!(text(&o.stdout).starts_with(&usage), "{args:?}");
        }
        assert_eq!(tree(&home), vec![work.display().to_string()], "{args:?}");
    }
    let _ = std::fs::remove_dir_all(&home);
}

/// TODO/cli.md T-2274: a user's `config.toml` that podvm refuses gives
/// one line and exit 125, and makes no file, as does a `.podvm.toml` whose
/// `extends` names no profile.
#[test]
fn a_refused_config_toml_makes_no_file() {
    use std::os::unix::fs::PermissionsExt;
    let home = std::env::temp_dir().join(format!("podvm-t2274-home-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    let work = home.join("work");
    let conf = home.join(".config/podvm");
    std::fs::create_dir_all(&work).unwrap();
    std::fs::create_dir_all(&conf).unwrap();
    let file = conf.join("config.toml");
    // (the user's file, its mode, the .podvm.toml, a word of the line)
    let cases: &[(&str, u32, &str, &str)] = &[
        ("schema = 1\nfoo = 1\n", 0o600, "", "unknown key `foo`"),
        (
            "schema = 1\n[caps]\nmax_cpus = 0\n",
            0o600,
            "",
            "`caps.max_cpus`",
        ),
        ("schema = 1\n", 0o666, "", "chmod go-w"),
        (
            "schema = 1\n",
            0o600,
            "schema = 1\nextends = \"gone\"\n",
            "[profile.gone]",
        ),
    ];
    for (user, mode, project, word) in cases {
        std::fs::write(&file, user).unwrap();
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(*mode)).unwrap();
        if !project.is_empty() {
            std::fs::write(work.join(".podvm.toml"), project).unwrap();
        }
        let before = tree(&home);
        let o = podvm(&work, &home, None, &["box", "--", "true"]);
        let err = text(&o.stderr);
        assert_eq!(o.status.code(), Some(125), "{user}: {err}");
        assert!(
            err.contains(word) && err.lines().count() == 1,
            "{user}: {err}"
        );
        assert!(o.stdout.is_empty(), "{user}");
        assert_eq!(tree(&home), before, "{user}");
        let _ = std::fs::remove_file(work.join(".podvm.toml"));
    }
    let _ = std::fs::remove_dir_all(&home);
}

const IMAGE: &str = "localhost/t2305:1";

#[test]
fn a_second_box_in_one_directory_takes_the_same_box() {
    let Some(tar) = host_image::layout(IMAGE, &["sleep", "pwd", "cat"]) else {
        eprintln!("T-2305: this host has no glibc or dash at the x86_64 paths; skipped");
        return;
    };
    let (dir, store) = host_image::store_with("t2305", tar);
    let _tidy = Tidy(dir.clone());
    let work = dir.join("My Project");
    std::fs::create_dir_all(&work).unwrap();
    let work = std::fs::canonicalize(&work).unwrap();
    std::fs::write(work.join("marker"), "seen\n").unwrap();
    let image = ["box", "--image", IMAGE, "--"];
    let run = |cmd: &[&str]| {
        let args: Vec<&str> = image.iter().chain(cmd).copied().collect();
        podvm(&work, &dir, Some(&store), &args)
    };
    let run_with = |flags: &[&str], cmd: &[&str]| {
        let mut args = vec!["box", "--image", IMAGE];
        args.extend(flags);
        args.push("--");
        args.extend(cmd);
        podvm(&work, &dir, Some(&store), &args)
    };
    let first = run(&["sh", "-c", "exit 7"]);
    let err = text(&first.stderr);
    if first.status.code() == Some(125) && err.contains("podvm run -d of the box") {
        eprintln!("T-2305: run -d does not hold on this host; skipped: {err}");
        return;
    }
    assert_eq!(first.status.code(), Some(7), "{err}");
    let line = err
        .lines()
        .find(|l| l.starts_with("podvm box: box-my-project-"))
        .unwrap_or_else(|| panic!("no line of the box: {err}"));
    assert!(line.contains(": new box on the rung "), "{line}");
    let name = line["podvm box: ".len()..]
        .split(':')
        .next()
        .unwrap()
        .to_string();
    // A failed assert below leaves no box behind (its process included).
    let _gone = Gone(store.clone(), name.clone());
    // The second box: the same name, a kept box, the directory at its path.
    let second = run(&["sh", "-c", "pwd; cat marker"]);
    let err2 = text(&second.stderr);
    assert_eq!(second.status.code(), Some(0), "{err2}");
    assert!(
        err2.contains(&format!("podvm box: {name}: kept box")),
        "{err2}"
    );
    assert_eq!(text(&second.stdout), format!("{}\nseen\n", work.display()));
    // TODO/cli.md T-2307: a kept box below the trust of the call runs no
    // command (exit 79), and --allow-degraded runs it with a line.
    if line.contains("(grade cooperative_only)") {
        let below = run_with(&["--trust", "untrusted"], &["sh", "-c", "exit 0"]);
        let e = text(&below.stderr);
        assert_eq!(below.status.code(), Some(79), "{e}");
        assert!(e.contains("asks for the grade isolated_container"), "{e}");
        let taken = run_with(
            &["--trust", "untrusted", "--allow-degraded"],
            &["sh", "-c", "exit 0"],
        );
        let e = text(&taken.stderr);
        assert_eq!(taken.status.code(), Some(0), "{e}");
        assert!(e.contains("--allow-degraded: the box"), "{e}");
        // T-2312: a kept box of the kernel of the host under --kernel own.
        let own = run_with(
            &["--kernel", "own", "--allow-degraded"],
            &["sh", "-c", "exit 0"],
        );
        let e = text(&own.stderr);
        assert_eq!(own.status.code(), Some(80), "{e}");
        assert!(e.contains("shares the kernel of the host"), "{e}");
    }
    let ps = host_image::podvm(&store, &["ps", "-a", "--format", "{{.Names}}"]);
    let names: Vec<String> = text(&ps.stdout).lines().map(str::to_string).collect();
    assert_eq!(names, vec![name.clone()], "{}", text(&ps.stderr));
    let rm = host_image::podvm(&store, &["rm", "-f", &name]);
    assert!(rm.status.success(), "{}", text(&rm.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The directory of a test, removed at the drop: on a skip, a failed
/// assert and the end alike (TODO/gate.md T-1859).
struct Tidy(std::path::PathBuf);

impl Drop for Tidy {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// `podvm rm -f NAME` in the store at the drop.
struct Gone(std::path::PathBuf, String);

impl Drop for Gone {
    fn drop(&mut self) {
        let _ = host_image::podvm(&self.0, &["rm", "-f", &self.1]);
    }
}

#[test]
fn the_verbs_of_a_box_follow_its_record() {
    let Some(tar) = host_image::layout(IMAGE, &["sleep", "pwd", "cat"]) else {
        eprintln!("T-2310: this host has no glibc or dash at the x86_64 paths; skipped");
        return;
    };
    let (dir, store) = host_image::store_with("t2310", tar);
    // Declared first, so it drops last: after `Gone` removed the box.
    let _tidy = Tidy(dir.clone());
    let work = dir.join("proj");
    std::fs::create_dir_all(&work).unwrap();
    let work = std::fs::canonicalize(&work).unwrap();
    let pv = |args: &[&str]| podvm(&work, &dir, Some(&store), args);
    // The image has sh, sleep, pwd and cat: `sh -c :` is the command that
    // does nothing.
    let first = pv(&["box", "--image", IMAGE, "--", "sh", "-c", ":"]);
    let err = text(&first.stderr);
    if first.status.code() == Some(125) && err.contains("podvm run -d of the box") {
        eprintln!("T-2310: run -d does not hold on this host; skipped: {err}");
        return;
    }
    assert_eq!(first.status.code(), Some(0), "{err}");
    let ls = pv(&["box", "ls", "-q"]);
    let name = text(&ls.stdout).trim().to_string();
    // A failed assert below leaves no box that runs.
    let _gone = Gone(store.clone(), name.clone());
    assert!(name.starts_with("box-proj-"), "{}", text(&ls.stderr));
    let ls = pv(&["box", "ls"]);
    let out = text(&ls.stdout);
    assert!(out.starts_with("NAME "), "{out}");
    assert!(out.contains(&format!("{name}   running")), "{out}");
    assert!(out.contains(&work.display().to_string()), "{out}");
    // `stat`: the record of the box, its state and its grade.
    let st = pv(&["box", "stat"]);
    let doc = text(&st.stdout);
    assert_eq!(st.status.code(), Some(0), "{}", text(&st.stderr));
    assert!(doc.contains("\"state\": \"running\""), "{doc}");
    assert!(doc.contains(&format!("\"name\": \"{name}\"")), "{doc}");
    let stop = pv(&["box", "stop"]);
    assert_eq!(stop.status.code(), Some(0), "{}", text(&stop.stderr));
    assert_eq!(text(&stop.stdout), format!("{name}\n"));
    assert!(text(&pv(&["box", "ls"]).stdout).contains("stopped (user)"));
    // The rule of the issue: a box that its user stopped is refused.
    for args in [&["box", "exec", "--", "true"][..], &["box", "--", "true"]] {
        let o = pv(args);
        assert_eq!(o.status.code(), Some(125), "{args:?}");
        let want = format!("start it with: podvm box start {name}");
        assert!(
            text(&o.stderr).contains(&want),
            "{args:?}: {}",
            text(&o.stderr)
        );
    }
    // A start that fails (the directory of the bind is gone) revokes the
    // stop of the user: the record says `stopped`, and the next exec names
    // the failure of the start, not "start it with: podvm box start".
    let moved = dir.join("proj.moved");
    std::fs::rename(&work, &moved).unwrap();
    let out = |args: &[&str]| podvm(&dir, &dir, Some(&store), args);
    let failed = out(&["box", "start", &name]);
    let ls = text(&out(&["box", "ls"]).stdout);
    let again = out(&["box", "exec", &name, "--", "true"]);
    std::fs::rename(&moved, &work).unwrap();
    assert_eq!(failed.status.code(), Some(125), "{}", text(&failed.stderr));
    assert!(ls.contains(&format!("{name}   stopped ")), "{ls}");
    let err = text(&again.stderr);
    assert_eq!(again.status.code(), Some(125), "{err}");
    assert!(
        err.contains(&format!("podvm start {name} ended with")),
        "{err}"
    );
    assert!(!err.contains("start it with"), "{err}");
    let start = pv(&["box", "start", &name]);
    assert_eq!(start.status.code(), Some(0), "{}", text(&start.stderr));
    let ex = pv(&["box", "exec", &name, "--", "sh", "-c", "pwd; exit 4"]);
    assert_eq!(ex.status.code(), Some(4), "{}", text(&ex.stderr));
    assert_eq!(text(&ex.stdout), format!("{}\n", work.display()));
    // `up` starts a box that its user stopped, runs nothing, prints NAME.
    let stop = pv(&["box", "stop"]);
    assert_eq!(stop.status.code(), Some(0), "{}", text(&stop.stderr));
    let up = pv(&["box", "up"]);
    assert_eq!(up.status.code(), Some(0), "{}", text(&up.stderr));
    assert_eq!(text(&up.stdout), format!("{name}\n"));
    assert!(text(&pv(&["box", "stat"]).stdout).contains("\"state\": \"running\""));
    // `new`: a second box of the directory, by the first free name; a
    // second `new` of that name is refused, and the store does not change.
    let second = format!("{name}-2");
    let new = pv(&["box", "new", "--image", IMAGE]);
    let _gone2 = Gone(store.clone(), second.clone());
    assert_eq!(new.status.code(), Some(0), "{}", text(&new.stderr));
    assert_eq!(text(&new.stdout), format!("{second}\n"));
    let again = pv(&["box", "new", &second, "--image", IMAGE]);
    let err = text(&again.stderr);
    assert_eq!(again.status.code(), Some(125), "{err}");
    assert!(err.contains("give another NAME"), "{err}");
    let ex = pv(&["box", "exec", &second, "--", "pwd"]);
    assert_eq!(text(&ex.stdout), format!("{}\n", work.display()));
    let rm = pv(&["box", "rm", &second]);
    assert_eq!(rm.status.code(), Some(0), "{}", text(&rm.stderr));
    let rm = pv(&["box", "rm", "--name", &name]);
    assert_eq!(rm.status.code(), Some(0), "{}", text(&rm.stderr));
    assert_eq!(text(&pv(&["box", "ls", "-q"]).stdout), "");
    let ps = host_image::podvm(&store, &["ps", "-a", "-q"]);
    assert_eq!(text(&ps.stdout), "", "{}", text(&ps.stderr));
    let gone = pv(&["box", "exec", &name, "--", "true"]);
    assert_eq!(gone.status.code(), Some(1), "{}", text(&gone.stderr));
    let _ = std::fs::remove_dir_all(&dir);
}
