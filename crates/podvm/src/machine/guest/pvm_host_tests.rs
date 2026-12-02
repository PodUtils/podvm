//! TODO/machine.md T-2112: the pvm tier on the host side, and its gated
//! boot.

use std::path::{Path, PathBuf};

use podvm_windows::plan::Accel;

use super::*;

/// A new directory with a part of the clock in its name.
fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "podvm-pvm-host-{name}-{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0)
    ));
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A file with the magic of a bzImage at 0x202.
fn bzimage(p: &Path) {
    let mut b = vec![0u8; 0x210];
    b[0x202..0x206].copy_from_slice(b"HdrS");
    std::fs::write(p, b).unwrap();
}

/// The modules tree of a release as the podos package has it: `deps` is
/// the text of `modules.dep`, each path of it a file.
fn tree(dir: &Path, deps: &str) {
    std::fs::create_dir_all(dir).unwrap();
    std::fs::write(dir.join("modules.dep"), deps).unwrap();
    std::fs::write(dir.join("modules.builtin"), "").unwrap();
    for line in deps.lines() {
        if let Some((p, _)) = line.split_once(':') {
            std::fs::create_dir_all(dir.join(p).parent().unwrap()).unwrap();
            std::fs::write(dir.join(p), p).unwrap();
        }
    }
}

/// The `modules.dep` of `linux-image-7.3.6-podos-pvm` (PodUtils/podos
/// release kernels-20261202-656c3b3), the lines of KVM.
const PODOS_DEP: &str = "kernel/arch/x86/kvm/kvm.ko: kernel/virt/lib/irqbypass.ko\n\
    kernel/arch/x86/kvm/kvm-intel.ko: kernel/arch/x86/kvm/kvm.ko kernel/virt/lib/irqbypass.ko\n\
    kernel/arch/x86/kvm/kvm-amd.ko: kernel/arch/x86/kvm/kvm.ko kernel/virt/lib/irqbypass.ko\n\
    kernel/arch/x86/kvm/kvm-pvm.ko: kernel/arch/x86/kvm/kvm.ko kernel/virt/lib/irqbypass.ko\n\
    kernel/virt/lib/irqbypass.ko:\n";

fn value<'a>(argv: &'a [String], flag: &str) -> &'a str {
    &argv[argv.iter().position(|a| a == flag).unwrap() + 1]
}

/// ⛔ The emulator line: the standard machine, TCG, `-cpu max`, and each
/// word of the command line once; a line with no such flag is an error.
#[test]
fn the_emulator_line_is_tcg_max_with_the_words_of_the_rung() {
    let mut argv = super::super::qemu_argv(
        Accel::Tcg,
        2048 << 20,
        Path::new("/vmlinuz"),
        Path::new("/initrd"),
        &[],
    );
    for _ in 0..2 {
        adjust_argv(&mut argv).unwrap();
        assert_eq!(value(&argv, "-M"), "pc");
        assert!(value(&argv, "-accel").starts_with("tcg,"), "{argv:?}");
        assert_eq!(value(&argv, "-cpu"), "max");
        for w in CMDLINE {
            let n = value(&argv, "-append")
                .split_whitespace()
                .filter(|x| *x == w)
                .count();
            assert_eq!(n, 1, "{w}: {argv:?}");
        }
    }
    for flag in ["-M", "-accel", "-cpu", "-append"] {
        let mut short: Vec<String> = argv.clone();
        let at = short.iter().position(|a| a == flag).unwrap();
        short.truncate(at + 1);
        assert!(
            adjust_argv(&mut short).unwrap_err().contains(flag),
            "{flag}"
        );
    }
}

/// The loader goes before the ready marker, keeps the order of the names,
/// and its failure ends the init with 125 and the loader's own error.
#[test]
fn the_loader_runs_before_the_ready_marker_or_refuses() {
    let script = "#!/bin/sh\nmount\necho PODVM-READY-N\nexec \"$@\"\n".to_string();
    let s = with_loader(script, &["irqbypass", "kvm", "kvm_pvm"], "N").unwrap();
    let load = s.find(VERB).unwrap();
    assert!(load < s.find("\necho PODVM-READY-N\n").unwrap(), "{s}");
    let line = s.lines().find(|l| l.contains(VERB)).unwrap();
    assert!(
        line.contains("/podvm/podvm guest-pvm N 'irqbypass' 'kvm' 'kvm_pvm' 2>"),
        "{line}"
    );
    assert!(
        line.contains("PODVM-EXIT-N 125") && line.contains(ERR),
        "{line}"
    );
    assert!(!line.contains("|| exit 125"), "{line}");
    let none = with_loader("#!/bin/sh\nexec \"$@\"\n".to_string(), &["kvm"], "N");
    assert!(none.unwrap_err().contains("no ready marker"));
}

/// The marker needs its nonce and each of its three words.
#[test]
fn the_marker_needs_its_nonce_the_node_the_vm_and_the_module() {
    let cases = [
        ("PODVM-PVM-N kvm=/dev/kvm vm=made module=kvm_pvm", true),
        ("PODVM-PVM-N kvm=/dev/kvm vm=made module=kvm_pvm\r", true),
        ("PODVM-PVM-M kvm=/dev/kvm vm=made module=kvm_pvm", false),
        ("PODVM-PVM-NN kvm=/dev/kvm vm=made module=kvm_pvm", false),
        ("PODVM-PVM-N kvm=/dev/kvm vm=made module=kvm_amd", false),
        ("PODVM-PVM-N kvm=/dev/kvm module=kvm_pvm", false),
        (
            "PODVM-PVM-N kvm=/dev/kvm vm=made module=kvm_pvm extra",
            false,
        ),
        ("a line of the boot", false),
    ];
    for (line, want) in cases {
        assert_eq!(is_marker("N", line), want, "{line}");
    }
}

/// The accelerator of the rung is TCG, and a request for KVM refuses.
#[test]
fn the_rung_runs_tcg_only() {
    assert!(matches!(accel(None), Ok(Accel::Tcg)));
    assert!(matches!(accel(Some("tcg")), Ok(Accel::Tcg)));
    assert!(accel(Some("kvm")).unwrap_err().contains("TCG only"));
    assert!(accel(Some("hvf")).unwrap_err().contains("kvm and tcg"));
}

/// The route of the variables on the tree of the podos package: the plan
/// of `modules.dep` in its order, each file recorded at its first use; a
/// plan with a module that the rung does not know refuses by name.
#[test]
fn the_caller_route_takes_the_plan_of_the_podos_tree() {
    let d = scratch("caller");
    let store = d.join("store");
    let kernel = d.join("boot/vmlinuz-7.3.6-podos-pvm");
    std::fs::create_dir_all(kernel.parent().unwrap()).unwrap();
    bzimage(&kernel);
    let rel = d.join("lib/modules/7.3.6-podos-pvm");
    tree(&rel, PODOS_DEP);
    let (k, load) = caller(&store, &kernel, &rel).unwrap();
    assert_eq!(k, kernel);
    let names: Vec<_> = known(load).unwrap().into_iter().map(|(n, _)| n).collect();
    assert_eq!(names, ["irqbypass", "kvm", "kvm_pvm"]);
    let records = std::fs::read_dir(store.join("assets")).unwrap().count();
    assert_eq!(records, 4, "the kernel and three modules");
    // Not a bzImage.
    let bad = d.join("not-a-kernel");
    std::fs::write(&bad, b"text").unwrap();
    assert!(caller(&store, &bad, &rel)
        .unwrap_err()
        .starts_with(KERNEL_VAR));
    // A module of the plan that the rung does not load.
    let other = d.join("other");
    tree(
        &other,
        "kernel/arch/x86/kvm/kvm.ko: kernel/lib/x.ko\n\
         kernel/arch/x86/kvm/kvm-pvm.ko: kernel/arch/x86/kvm/kvm.ko kernel/lib/x.ko\n\
         kernel/lib/x.ko:\n",
    );
    let (_, load) = caller(&store, &kernel, &other).unwrap();
    assert!(known(load).unwrap_err().contains("makes x a module"));
    // A tree with no kvm_pvm.
    let plain = d.join("plain");
    tree(&plain, "kernel/arch/x86/kvm/kvm.ko:\n");
    assert!(caller(&store, &kernel, &plain)
        .unwrap_err()
        .contains("kvm_pvm"));
    let _ = std::fs::remove_dir_all(&d);
}

/// The route of the image: the one kernel with `kvm_pvm`; an image with
/// none names the variables and podos.
#[test]
fn the_image_route_takes_the_kernel_with_kvm_pvm() {
    let d = scratch("image");
    let release = "7.3.6-podos-pvm";
    std::fs::create_dir_all(d.join("boot")).unwrap();
    bzimage(&d.join(format!("boot/vmlinuz-{release}")));
    tree(&d.join(format!("lib/modules/{release}")), PODOS_DEP);
    // A second kernel without kvm_pvm does not make the choice ambiguous.
    bzimage(&d.join("boot/vmlinuz-6.1.0-plain"));
    tree(
        &d.join("lib/modules/6.1.0-plain"),
        "kernel/arch/x86/kvm/kvm.ko:\n",
    );
    let (k, load) = image_with(&d, None).unwrap();
    assert!(k.ends_with(format!("vmlinuz-{release}")), "{k:?}");
    let names: Vec<_> = known(load).unwrap().into_iter().map(|(n, _)| n).collect();
    assert_eq!(names, ["irqbypass", "kvm", "kvm_pvm"]);
    let none = scratch("image-none");
    let e = image_with(&none, None).unwrap_err();
    assert!(e.contains(REFUSAL), "{e}");
    let _ = std::fs::remove_dir_all(&d);
    let _ = std::fs::remove_dir_all(&none);
}

/// ⭐ The gated boot (`PODVM_PVM_IT=1`, `--ignored`): the line of the rung
/// boots a small initramfs on the PVM host kernel of `PODVM_PVM_KERNEL`
/// and `PODVM_PVM_MODULES`, the loader loads the modules, and the guest
/// prints the marker. It needs a static busybox (`PODVM_PVM_BUSYBOX`), a
/// static podvm for the guest (`PODVM_PVM_PODVM`) and
/// `qemu-system-x86_64` on PATH; without one it says what and passes.
#[test]
#[ignore = "boots a guest: PODVM_PVM_IT=1 and the PVM files"]
fn the_pvm_boot_gives_the_guest_a_dev_kvm_of_kvm_pvm() {
    use super::super::cpio::{Newc, CHR, DIR, REG};
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    if std::env::var("PODVM_PVM_IT").as_deref() != Ok("1") {
        eprintln!("SKIP: PODVM_PVM_IT=1 boots the guest");
        return;
    }
    let file = |var: &str| {
        std::env::var_os(var)
            .map(PathBuf::from)
            .filter(|p| p.is_file())
    };
    let (Route::Ready { kernel, tree }, Some(bb), Some(podvm), Some(qemu)) = (
        podvm_probe::pvm_host::route(),
        file("PODVM_PVM_BUSYBOX"),
        file("PODVM_PVM_PODVM"),
        crate::tier::which_qemu("qemu-system-x86_64"),
    ) else {
        eprintln!(
            "SKIP: set {KERNEL_VAR}, {MODULES_VAR}, PODVM_PVM_BUSYBOX and PODVM_PVM_PODVM, \
             and put qemu-system-x86_64 on PATH"
        );
        return;
    };
    let d = scratch("boot");
    let (kernel, load) = caller(&d.join("store"), &kernel, &tree).unwrap();
    let mods = known(load).unwrap();
    let names: Vec<&str> = mods.iter().map(|(n, _)| *n).collect();
    let nonce = "0123456789abcdef";
    let init = format!(
        "#!/bin/busybox sh\n/bin/busybox --install -s /bin\nexport PATH=/bin\n\
         mount -t proc proc /proc\nmount -t sysfs sysfs /sys\nmount -t devtmpfs dev /dev\n\
         echo PODVM-READY-{nonce}\necho PODVM-PVM-TEST-OK\npoweroff -f\n"
    );
    let init = with_loader(init, &names, nonce).unwrap();
    let mut w = Newc::new(Vec::new());
    for dir in ["proc", "sys", "dev", "bin", "podvm", "podvm/modules"] {
        w.entry(dir, DIR | 0o755, &[], (0, 0)).unwrap();
    }
    w.entry("dev/console", CHR | 0o600, &[], (5, 1)).unwrap();
    w.entry("podvm-init", REG | 0o755, init.as_bytes(), (0, 0))
        .unwrap();
    w.entry(
        "bin/busybox",
        REG | 0o755,
        &std::fs::read(&bb).unwrap(),
        (0, 0),
    )
    .unwrap();
    w.entry("bin/sh", REG | 0o755, &std::fs::read(&bb).unwrap(), (0, 0))
        .unwrap();
    w.entry(
        "podvm/podvm",
        REG | 0o755,
        &std::fs::read(&podvm).unwrap(),
        (0, 0),
    )
    .unwrap();
    for (n, p) in &mods {
        let b = super::super::kernel_image::read_module(p).unwrap();
        w.entry(&format!("podvm/modules/{n}.ko"), REG | 0o644, &b, (0, 0))
            .unwrap();
    }
    let initrd = d.join("initrd.cpio");
    std::fs::write(&initrd, w.finish().unwrap()).unwrap();
    let mut argv = super::super::qemu_argv(Accel::Tcg, 2048 << 20, &kernel, &initrd, &[]);
    adjust_argv(&mut argv).unwrap();
    struct Guest(std::process::Child);
    impl Drop for Guest {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }
    let mut g = Guest(
        Command::new(&qemu)
            .args(&argv)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let out = g.0.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel::<String>();
    std::thread::spawn(move || {
        for l in BufReader::new(out).lines().map_while(Result::ok) {
            if tx.send(l).is_err() {
                break;
            }
        }
    });
    let deadline = Instant::now() + Duration::from_secs(600);
    let (mut seen, mut ok, mut tail) = (false, false, Vec::new());
    while Instant::now() < deadline && !ok {
        match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(l) => {
                seen |= is_marker(nonce, l.trim_end());
                ok |= l.contains("PODVM-PVM-TEST-OK");
                tail.push(l);
            }
            Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(_) => break,
        }
    }
    drop(g);
    let _ = std::fs::remove_dir_all(&d);
    let tail = &tail[tail.len().saturating_sub(15)..];
    assert!(
        seen && ok,
        "no marker or no end of the init; the console: {tail:#?}"
    );
}
