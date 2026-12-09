//! TODO/machine.md T-2126. The entry of arm64emu-user: `arm64chroot` runs
//! an arm64, arm or 386 image on an x86_64 host (its rows in `binfmt::arch`
//! of `pod-enter`) with no namespace, no chroot and no syscall user
//! dispatch.
//!
//! arm64chroot resolves each guest path in the root that it is given and
//! synthesizes `/proc` and `/dev`; an `execve` of the guest stays in the
//! emulator. podvm runs it as a host program of the loader family: the
//! argv holds the root, the working directory, the environment of the
//! guest (`-E`; arm64chroot gives the guest no variable of the host but
//! `TERM` and `COLORTERM`), the volumes (`-b`) and the identity (`-u`). The
//! emulator's process is the boundary, not a namespace.

use super::*;

/// One volume for `-b`: host path, guest path, read-only.
pub type Bind<'a> = (&'a str, &'a str, bool);

/// The argv of `arm64chroot` for the guest `argv` (its program by guest
/// path first), or the line of a value that cannot go in it.
pub fn argv_of(
    emu: &str,
    rootfs: &str,
    (guest, argv): (&str, &[String]),
    working_dir: &str,
    env: &[String],
    binds: &[Bind<'_>],
) -> Result<Vec<String>, String> {
    let mut out = vec![emu.to_string(), "-j".to_string()];
    let wd = if working_dir.is_empty() {
        "/"
    } else {
        working_dir
    };
    if !wd.starts_with('/') {
        return Err(format!(
            "the working directory {wd:?} is not an absolute guest path"
        ));
    }
    out.extend(["-w".to_string(), wd.to_string()]);
    let identity = env.iter().find_map(|e| {
        e.strip_prefix(crate::interpose::IDENTITY_VAR)
            .and_then(|v| v.strip_prefix('='))
            .filter(|v| !v.is_empty())
    });
    out.push(format!("--fake-id={}", identity.unwrap_or("0:0")));
    for e in env {
        let name = e.split('=').next().unwrap_or("");
        if name.is_empty() || !e.contains('=') || name.starts_with("PODVM_") {
            continue;
        }
        out.extend(["-E".to_string(), e.clone()]);
    }
    for (host, g, ro) in binds {
        if host.contains(':') || g.contains(':') {
            return Err(format!(
                "the volume {host}:{g} has a ':' in a path, and arm64chroot takes none"
            ));
        }
        let ro = if *ro { ":ro" } else { "" };
        out.extend(["-b".to_string(), format!("{host}:{g}{ro}")]);
    }
    if let Some(argv0) = argv.first() {
        out.extend(["-0".to_string(), argv0.clone()]);
    }
    out.extend(["--".to_string(), rootfs.to_string(), guest.to_string()]);
    out.extend(argv.iter().skip(1).cloned());
    Ok(out)
}

/// The entry of arm64emu-user, or a refusal by name (exit 125).
pub fn decide(
    verb: &str,
    maps: &podvm_enter::userland::Maps,
    (argv, working_dir, env): (&[String], &str, &[String]),
    emu: &std::path::Path,
    binds: &[Bind<'_>],
) -> Result<Userland, i32> {
    let refuse = |why: String| {
        eprintln!("podvm {verb}: arm64emu-user: {why} (TODO/machine.md T-2126)");
        Err(podvm_image::error::EXIT_RUNTIME_ERROR)
    };
    let Some(emu_s) = emu.to_str() else {
        return refuse(format!("the path {} is not UTF-8", emu.display()));
    };
    let path_dirs = podvm_enter::path_from(env);
    let f = match script::follow(maps, argv, &path_dirs, working_dir) {
        Ok(f) => f,
        Err((code, note, _)) => {
            eprintln!("podvm {verb}: arm64emu-user: {note} (TODO/machine.md T-2126)");
            return Err(code);
        }
    };
    let root = maps.rootfs().to_string();
    let Some(guest) = f
        .resolved
        .strip_prefix(&root)
        .filter(|g| g.starts_with('/'))
    else {
        return refuse(format!(
            "the program {} is not in the image's rootfs",
            f.resolved
        ));
    };
    let loader_argv = match argv_of(emu_s, &root, (guest, &f.argv), working_dir, env, binds) {
        Ok(a) => a,
        Err(why) => return refuse(why),
    };
    Ok(Userland {
        family: podvm_enter::userland::Family::Loader,
        loader_argv,
        lib_dirs: Vec::new(),
        banner: format!(
            "entering through arm64emu-user: {emu_s} runs the foreign payload with its JIT and \
             resolves each guest path in the image; it synthesizes /proc and /dev, and an exec \
             of the guest stays in the emulator. The host gave no user namespace and no \
             syscall user dispatch; the emulator's process is the boundary, not a namespace \
             (TODO/machine.md T-2126)"
        ),
        guest_argv: f.argv.clone(),
        gaps: Vec::new(),
        maps: maps.clone(),
        dispatch_exe: None,
        emulator: Some(format!("arm64emu-user:{emu_s}")),
        syscall: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The argv of arm64chroot: the root and the program by guest path,
    /// the guest's own variables and no variable of podvm, each volume
    /// with its `:ro`, and a refusal of a path with a `:`.
    #[test]
    fn the_argv_of_arm64chroot_holds_the_run_and_no_variable_of_podvm() {
        let env = [
            "PATH=/usr/bin:/bin".to_string(),
            format!("{}=1000:1000", crate::interpose::IDENTITY_VAR),
            "PODVM_MAPS=x".to_string(),
            "A=b=c".to_string(),
        ];
        let argv = ["uname".to_string(), "-m".to_string()];
        let got = argv_of(
            "/opt/arm64chroot",
            "/s/root",
            ("/bin/uname", &argv),
            "/w",
            &env,
            &[("/h/data", "/data", true), ("/h/rw", "/rw", false)],
        )
        .expect("argv");
        let want = [
            "/opt/arm64chroot",
            "-j",
            "-w",
            "/w",
            "--fake-id=1000:1000",
            "-E",
            "PATH=/usr/bin:/bin",
            "-E",
            "A=b=c",
            "-b",
            "/h/data:/data:ro",
            "-b",
            "/h/rw:/rw",
            "-0",
            "uname",
            "--",
            "/s/root",
            "/bin/uname",
            "-m",
        ];
        assert_eq!(got, want);
        let root = argv_of("/e", "/r", ("/bin/true", &argv[..1]), "", &[], &[]).expect("root");
        assert!(root.contains(&"--fake-id=0:0".to_string()), "{root:?}");
        assert!(root.windows(2).any(|w| w == ["-w", "/"]), "{root:?}");
        let colon = argv_of(
            "/e",
            "/r",
            ("/bin/true", &argv),
            "/",
            &[],
            &[("/h:x", "/d", false)],
        );
        assert!(colon.expect_err("colon").contains("':'"));
        let rel = argv_of("/e", "/r", ("/bin/true", &argv), "w", &[], &[]);
        assert!(rel.expect_err("relative").contains("not an absolute"));
    }
}
