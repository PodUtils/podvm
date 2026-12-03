//! TODO/enter.md T-1652: the native-static rung on a root of its own. The
//! payload is `podvm-dispatch-probe`, a static program; the host is
//! `podvm-dispatch-run`. The host has no `/etc/podvm-marker`, so a payload
//! that reads it read the root's.

#![cfg(target_arch = "x86_64")]

use std::process::Command;

mod common;
use common::{root, Root};

/// Run `/bin/probe VERB ARGS` in the root: its stdout and exit code.
fn probe(r: &Root, args: &[&str]) -> (String, i32) {
    probe_with(r, args, None)
}

/// As [`probe`], on the syscall tier where `tier` is `Some(CAP)` (T-1657).
fn probe_with(r: &Root, args: &[&str], tier: Option<&str>) -> (String, i32) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_podvm-dispatch-run"));
    match tier {
        Some(t) => cmd.env(podvm_dispatch::TIER_VAR, t),
        None => cmd.env_remove(podvm_dispatch::TIER_VAR),
    };
    let out = cmd
        .arg(&r.0)
        .arg("/bin/probe")
        .arg("probe")
        .args(args)
        .current_dir(&r.0)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&out.stdout).trim_end().to_string();
    eprintln!(
        "{args:?} -> {text:?} {:?} {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    (text, out.status.code().unwrap_or(-1))
}

#[test]
fn a_path_resolves_in_the_root_and_dotdot_stays_there() {
    let Some(r) = root("open") else { return };
    assert!(
        !std::path::Path::new("/etc/podvm-marker").exists(),
        "the host has no marker"
    );
    assert_eq!(
        probe(&r, &["cat", "/etc/podvm-marker"]),
        ("inroot".into(), 0)
    );
    assert_eq!(
        probe(&r, &["cat", "/../../../../etc/podvm-marker"]).0,
        "inroot"
    );
    assert_eq!(
        probe(&r, &["cat", "/tmp/abs"]).0,
        "inroot",
        "an absolute link resolves in the root"
    );
    assert_eq!(probe(&r, &["ls", "/"]).0, "bin dev etc proc tmp");
    assert_eq!(probe(&r, &["cd", "/etc", "podvm-marker"]).0, "/etc inroot");
    assert_eq!(probe(&r, &["cwd"]).0, "/");
    assert_eq!(
        probe(&r, &["write", "/tmp/a", "hello", "/tmp/b"]).0,
        "hello"
    );
    assert!(r.0.join("tmp/b").exists(), "the write landed in the root");
}

#[test]
fn each_call_traps_proc_self_exe_names_the_guest_program() {
    let Some(r) = root("trap") else { return };
    assert_eq!(probe(&r, &["exe"]).0, "/bin/probe");
    assert_eq!(
        probe(&r, &["signal"]).0,
        "usr1 true",
        "a handler of the payload runs"
    );
    assert_eq!(
        probe(&r, &["alloc"]).0,
        "alloc 469762048",
        "the break grows"
    );
}

#[test]
fn dispatch_is_armed_again_in_each_child_and_thread() {
    let Some(r) = root("child") else { return };
    assert_eq!(
        probe(&r, &["fork-cat", "/etc/podvm-marker"]).0,
        "child inroot\nparent status 7"
    );
    assert_eq!(
        probe(&r, &["thread-cat", "/etc/podvm-marker"]).0,
        "thread inroot"
    );
    assert_eq!(
        probe(&r, &["spawn", "/bin/probe", "cat", "/etc/podvm-marker"]).0,
        "spawn 0 inroot"
    );
    assert_eq!(
        probe(&r, &["spawn", "/bin/probe", "exe"]).0,
        "spawn 0 /bin/probe"
    );
}

#[test]
fn exec_loads_the_next_program_in_the_root() {
    let Some(r) = root("exec") else { return };
    assert_eq!(
        probe(&r, &["exec", "/bin/probe", "cat", "/etc/podvm-marker"]),
        ("inroot".into(), 0)
    );
    assert_eq!(
        probe(&r, &["spawn", "/bin/script"]).0,
        "spawn 0 #!/bin/probe cat"
    );
    assert_eq!(
        probe(&r, &["spawn", "/bin/nothere"]).0,
        "ERR No such file or directory (os error 2)"
    );
    assert_eq!(
        probe(&r, &["spawn", "/etc/podvm-marker"]).0,
        "ERR Permission denied (os error 13)"
    );
}

/// TODO/enter.md T-1651: the emulator serves each ELF (machine 0) where
/// `qemu-x86_64-static` is on the host; the program, an exec and a spawn
/// run under it, in the root.
#[test]
fn the_emulator_runs_the_program_and_its_children_in_the_root() {
    let Some(r) = root("emu") else { return };
    let Some(qemu) = [
        "/usr/bin/qemu-x86_64-static",
        "/usr/local/bin/qemu-x86_64-static",
    ]
    .into_iter()
    .find(|p| std::path::Path::new(p).exists()) else {
        eprintln!("SKIP: no qemu-x86_64-static on this host");
        return;
    };
    let run = |args: &[&str]| {
        let out = Command::new(env!("CARGO_BIN_EXE_podvm-dispatch-run"))
            .arg(&r.0)
            .arg("/bin/probe")
            .arg("probe")
            .args(args)
            .env("PODVM_DISPATCH_EMU", format!("0:{qemu}"))
            .current_dir(&r.0)
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).trim_end().to_string()
    };
    assert_eq!(run(&["cat", "/etc/podvm-marker"]), "inroot");
    assert_eq!(
        run(&["exec", "/bin/probe", "cat", "/etc/podvm-marker"]),
        "inroot"
    );
    assert_eq!(
        run(&["spawn", "/bin/probe", "cat", "/etc/podvm-marker"]),
        "spawn 0 inroot"
    );
}

/// T-1657: on the syscall tier, `uname` names the tier; off it, the host's
/// release.
#[test]
fn the_syscall_tier_answers_uname_with_its_release() {
    let Some(r) = root("uname") else { return };
    let (on, code) = probe_with(&r, &["uname"], Some("1048576"));
    assert_eq!(code, 0);
    assert_eq!(on, "0 6.1.0-podvm-syscall");
    let (off, _) = probe(&r, &["uname"]);
    assert!(off.starts_with("0 ") && !off.contains("podvm"), "{off}");
}

/// T-1657: the cap of `/tmp` holds across a fork, an unlink gives the
/// space back, and a write over the cap fails with ENOSPC (28).
#[test]
fn the_syscall_tier_caps_tmp_across_a_fork() {
    let Some(r) = root("tmpcap") else { return };
    let (got, code) = probe_with(&r, &["tmpcap", "800", "400"], Some("1000"));
    assert_eq!(code, 0);
    assert_eq!(got, "a=ok b=28 rm=true b2=ok");
    // With no tier, no cap.
    let (got, _) = probe(&r, &["tmpcap", "800", "400"]);
    assert_eq!(got, "a=ok b=0 rm=true b2=ok");
}

/// T-1657: resolution fails closed: a missing file of the root is ENOENT
/// even where the host has one.
#[test]
fn a_missing_file_of_the_root_is_enoent_and_not_the_hosts() {
    let Some(r) = root("missing") else { return };
    assert!(
        std::path::Path::new("/etc/passwd").exists(),
        "the host has one"
    );
    let (got, _) = probe_with(&r, &["cat", "/etc/passwd"], Some("1048576"));
    assert!(got.starts_with("ERR No such file"), "{got}");
    let (got, _) = probe(&r, &["cat", "/bin/../../etc/passwd"]);
    assert!(got.starts_with("ERR No such file"), "{got}");
}

/// T-1652, found by T-1666: a detached thread unmaps its own stack and
/// exits (musl's `__unmapself`); the handler runs on that stack, so it
/// makes the unmap and the exit in one step, and the process goes on.
#[test]
fn a_detached_thread_ends_and_the_process_goes_on() {
    let Some(r) = root("detached") else { return };
    assert_eq!(probe(&r, &["detached"]), ("detached ok".into(), 0));
}

/// T-1665: with the hold of the syscall tier, the payload reaches the
/// broker's port on the loopback and nothing else (EACCES, 13); with no
/// hold, the other port answers as the kernel does (ECONNREFUSED, 111).
#[test]
fn the_hold_lets_the_payload_reach_the_broker_only() {
    let Some(r) = root("hold") else { return };
    let broker = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let port = broker.local_addr().unwrap().port();
    let other = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    let other_port = other.local_addr().unwrap().port();
    drop(other);
    let spec = format!("1048576:-:{port}");
    let to = |p: u16| format!("127.0.0.1:{p}");
    assert_eq!(
        probe_with(&r, &["connect", &to(port)], Some(&spec)).0,
        "connect ok"
    );
    assert_eq!(
        probe_with(&r, &["connect", &to(other_port)], Some(&spec)).0,
        "connect 13"
    );
    assert_eq!(
        probe_with(&r, &["connect", "1.1.1.1:443"], Some(&spec)).0,
        "connect 13"
    );
    assert_eq!(probe(&r, &["connect", &to(other_port)]).0, "connect 111");
}

/// The handler runs on the payload's alternate signal stack: 8 KiB from
/// Rust's std on a CPU without AMX. A deep call ran out of it in a debug
/// build (gate 44312445769: an exec; gate 44345876471: a rename), so each
/// call runs on a stack of the handler (T-1976). Each row runs on 8 KiB.
#[test]
fn each_call_runs_on_a_small_alternate_signal_stack() {
    let Some(r) = root("alt") else { return };
    for (args, want) in [
        (
            &["exec-alt", "8192", "/bin/probe", "cat", "/etc/podvm-marker"][..],
            "inroot",
        ),
        (&["write", "/tmp/a", "hello", "/tmp/b"][..], "hello"),
        (&["cat", "/tmp/abs"][..], "inroot"),
        (&["cat-zx", "tmp/abs"][..], "inroot"),
        (
            &["exec", "/bin/probe", "cat", "/etc/podvm-marker"][..],
            "inroot",
        ),
        (
            &["spawn", "/bin/probe", "cat", "/etc/podvm-marker"][..],
            "spawn 0 inroot",
        ),
        (
            &["fork-cat", "/etc/podvm-marker"][..],
            "child inroot\nparent status 7",
        ),
        (&["thread-cat", "/etc/podvm-marker"][..], "thread inroot"),
    ] {
        for tier in [None, Some("1048576")] {
            let mut cmd = Command::new(env!("CARGO_BIN_EXE_podvm-dispatch-run"));
            match tier {
                Some(t) => cmd.env(podvm_dispatch::TIER_VAR, t),
                None => cmd.env_remove(podvm_dispatch::TIER_VAR),
            };
            let out = cmd
                .env("PODVM_PROBE_ALT", "8192")
                .arg(&r.0)
                .arg("/bin/probe")
                .arg("probe")
                .args(args)
                .current_dir(&r.0)
                .output()
                .unwrap();
            let text = String::from_utf8_lossy(&out.stdout).trim_end().to_string();
            assert_eq!(text, want, "{args:?} {tier:?} {:?}", out.status);
        }
    }
}

/// PodUtils/podrunner#303: a relative path through an absolute link
/// resolves in the root, as the absolute path does.
#[test]
fn a_relative_path_through_an_absolute_link_resolves_in_the_root() {
    let Some(r) = root("rel") else { return };
    for tier in [None, Some("1048576")] {
        assert_eq!(
            probe_with(&r, &["cat", "/tmp/abs"], tier).0,
            "inroot",
            "{tier:?}"
        );
        assert_eq!(
            probe_with(&r, &["cat", "tmp/abs"], tier).0,
            "inroot",
            "{tier:?}"
        );
        // glibc's form: AT_FDCWD with no sign above its 32 bits.
        assert_eq!(
            probe_with(&r, &["cat-zx", "tmp/abs"], tier).0,
            "inroot",
            "{tier:?}"
        );
    }
}

/// OT-06 (TODO/enter.md T-1988): a volume whose guest path the root does
/// not have is a directory to stat(2), as to open(2).
#[test]
fn a_volume_whose_guest_path_is_not_in_the_root_stats_as_a_directory() {
    let Some(r) = root("volstat") else { return };
    let host = r.0.with_extension("vol");
    let _ = std::fs::remove_dir_all(&host);
    std::fs::create_dir_all(host.join("sub")).unwrap();
    for (path, want) in [("/pkg", "dir"), ("/pkg/sub", "dir"), ("/pkg/none", "ERR")] {
        let out = Command::new(env!("CARGO_BIN_EXE_podvm-dispatch-run"))
            .env("PODVM_MAPS", format!("/pkg:{}", host.display()))
            .env_remove(podvm_dispatch::TIER_VAR)
            .arg(&r.0)
            .arg("/bin/probe")
            .arg("probe")
            .args(["kind", path])
            .current_dir(&r.0)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout).trim_end().to_string();
        assert!(text.starts_with(want), "{path}: {text:?} {:?}", out.status);
    }
    let _ = std::fs::remove_dir_all(&host);
}

/// OT-01 (TODO/enter.md T-1983): the exec table of the confine layer holds
/// on the handler's exec: a program out of the table gets EACCES, one in it
/// runs, and the table goes on across an exec whatever the payload sets.
#[test]
fn the_exec_table_of_the_confine_layer_holds_on_each_exec() {
    let Some(r) = root("exectable") else { return };
    std::fs::copy(r.0.join("bin/probe"), r.0.join("tmp/probe2")).unwrap();
    let bin = format!("{}/bin", r.0.display());
    let run = |table: Option<&str>, args: &[&str]| {
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_podvm-dispatch-run"));
        match table {
            Some(t) => cmd.env("PODVM_EXEC_HOST", t),
            None => cmd.env_remove("PODVM_EXEC_HOST"),
        };
        let out = cmd
            .env_remove(podvm_dispatch::TIER_VAR)
            .arg(&r.0)
            .arg("/bin/probe")
            .arg("probe")
            .args(args)
            .current_dir(&r.0)
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).trim_end().to_string()
    };
    for (table, prog, want) in [
        (Some(bin.as_str()), "/bin/probe", "spawn 0 inroot"),
        (Some(bin.as_str()), "/tmp/probe2", "ERR Permission denied"),
        (Some(""), "/bin/probe", "ERR Permission denied"),
        (None, "/tmp/probe2", "spawn 0 inroot"),
    ] {
        let got = run(table, &["spawn", prog, "cat", "/etc/podvm-marker"]);
        assert!(got.starts_with(want), "{table:?} {prog}: {got:?}");
    }
}

/// PodUtils/podrunner#315 (TODO/enter.md T-1995): `tsc` of TypeScript 7, a
/// Go program, hung when Go's SIGURG of preemption stopped the SIGSYS
/// handler and Go's handler ran on the handler's stack. Each handler now
/// runs in the payload, on its alternate stack.
#[test]
fn a_signal_that_stops_a_call_runs_on_the_alternate_stack_of_the_payload() {
    let Some(r) = root("sigcall") else { return };
    assert_eq!(probe(&r, &["sig-in-call"]).0, "sig on-alt off 0");
}

/// OP-02 of the fifth outside pass (TODO/cli.md T-2001): a volume of one
/// file. Its path is the file to open(2) and stat(2); a path under it is
/// ENOTDIR, as under a file bound in a mount namespace.
#[test]
fn a_volume_of_one_file_is_the_file() {
    let Some(r) = root("volfile") else { return };
    let host = r.0.with_extension("txt");
    std::fs::write(&host, b"one file").unwrap();
    for (args, want) in [
        (&["cat", "/f.txt"][..], "one file"),
        (&["kind", "/f.txt"][..], "other"),
        (&["cat", "/f.txt/x"][..], "ERR Not a directory"),
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_podvm-dispatch-run"))
            .env("PODVM_MAPS", format!("/f.txt:{}", host.display()))
            .env_remove(podvm_dispatch::TIER_VAR)
            .arg(&r.0)
            .arg("/bin/probe")
            .arg("probe")
            .args(args)
            .current_dir(&r.0)
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&out.stdout).trim_end().to_string();
        assert!(
            text.starts_with(want),
            "{args:?}: {text:?} {:?}",
            out.status
        );
    }
    let _ = std::fs::remove_file(&host);
}

/// OP-03 of the fifth outside pass (TODO/cli.md T-2001): `npm -v` died
/// with SIGSEGV where `process.title` wrote over argv. The strings of argv
/// lie in one block in rising order, just below those of the environment.
#[test]
fn the_strings_of_argv_lie_in_rising_order_below_the_environment() {
    let Some(r) = root("layout") else { return };
    assert_eq!(probe(&r, &["layout", "a", "bb", "ccc"]).0, "layout ok");
}

/// PodUtils/podrunner#308 (TODO/enter.md T-1991): `cargo doc` of ripgrep
/// hung on the syscall tier: `cc1` of the vendored PCRE2 spun in a hash
/// table that `calloc` took from a break that grew again after a shrink.
/// The handler's break gives what the kernel gives: each step of the
/// probe's table (grow, shrink, grow again, the bytes of the kept page and
/// of the new pages, a break below the base and one past the end) prints
/// the same line on the handler, with and without the tier, as on the
/// kernel.
#[test]
fn the_break_of_the_handler_answers_as_the_kernel_does() {
    let Some(r) = root("brk") else { return };
    let kernel = Command::new(env!("CARGO_BIN_EXE_podvm-dispatch-probe"))
        .args(["brk"])
        .output()
        .unwrap();
    let kernel = String::from_utf8_lossy(&kernel.stdout)
        .trim_end()
        .to_string();
    assert!(kernel.contains("fresh=0"), "the kernel: {kernel}");
    assert_eq!(probe(&r, &["brk"]), (kernel.clone(), 0));
    assert_eq!(probe_with(&r, &["brk"], Some("1048576")), (kernel, 0));
}

/// TODO/enter.md T-2160: a child or a thread that cannot arm syscall user
/// dispatch (here a seccomp filter of the payload refuses the `prctl`) ends
/// the process with 125; it never reads the host's files unarmed.
#[test]
fn a_child_that_cannot_arm_dispatch_ends_with_125() {
    let Some(r) = root("denyarm") else { return };
    let (out, _) = probe(&r, &["deny-arm-fork", "/etc/podvm-marker"]);
    if out.starts_with("SKIP") {
        eprintln!("{out}");
        return;
    }
    assert_eq!(out, "parent status 125", "fork");
    let (out, code) = probe(&r, &["deny-arm-thread", "/etc/podvm-marker"]);
    assert!(!out.contains("unarmed"), "thread: {out}");
    assert_eq!(code, 125, "thread");
}
