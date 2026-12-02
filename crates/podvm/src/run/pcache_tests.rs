//! TODO/machine.md T-2127: the names, the switch and the private check of
//! the translation cache, each family against one table.

use super::*;
use std::os::unix::fs::PermissionsExt;

#[test]
fn names_of_the_cache_directory() {
    let sha = "0123456789ABCDEFfedcba";
    let digest = "sha256:aabbccddeeff00112233445566778899";
    // (cpu model, the first component)
    let rows: &[(&str, &str)] = &[
        (
            "AMD EPYC 9V74 80-Core Processor",
            "0123456789abcdef-AMD-EPYC-9V74-80-Core-Processor",
        ),
        (
            "Intel(R) Xeon(R) Processor @ 2.10GHz",
            "0123456789abcdef-Intel-R-Xeon-R-Processor-2-10GHz",
        ),
        ("", "0123456789abcdef-cpu"),
        ("../../etc", "0123456789abcdef-etc"),
        ("a/b\0c", "0123456789abcdef-a-b-c"),
    ];
    for (cpu, want) in rows {
        let [first, image] = components(sha, cpu, digest);
        assert_eq!(&first, want, "cpu {cpu:?}");
        assert_eq!(image, "aabbccddeeff0011");
        assert!(!first.contains('/') && !first.contains(".."), "{first}");
    }
    // A digest with no hex digit still names a directory.
    assert_eq!(components(sha, "x", "sha256:")[1], "image");
    assert_eq!(components(sha, "x", "../..")[1], "image");
}

#[test]
fn cpu_model_of_each_cpuinfo() {
    let rows: &[(&str, &str)] = &[
        (
            "processor\t: 0\nmodel name\t: AMD EPYC-Milan Processor\n",
            "AMD EPYC-Milan Processor",
        ),
        (
            "processor\t: 0\nCPU implementer\t: 0x41\nCPU part\t: 0xd0c\n",
            "arm 0x41 0xd0c",
        ),
        (
            "processor\t: 0\nuarch\t\t: sifive,u74-mc\n",
            "sifive,u74-mc",
        ),
        ("", ""),
    ];
    for (info, want) in rows {
        assert_eq!(cpu_model(info), *want, "{info:?}");
    }
}

#[test]
fn the_switch_of_the_cache() {
    let none: &[String] = &[];
    let own = ["QEMU_PCACHE=/mine".to_string()];
    let other = ["QEMU_PCACHE_RO=1".to_string(), "PATH=/bin".to_string()];
    // (PODVM_PCACHE, payload environment, on)
    let rows: &[(Option<&str>, &[String], bool)] = &[
        (None, none, true),
        (Some("1"), none, true),
        (Some(""), none, true),
        (Some("0"), none, false),
        (None, &own, false),
        (None, &other, true),
    ];
    for (var, env, on) in rows {
        assert_eq!(wanted(*var, env), *on, "{var:?} {env:?}");
    }
}

#[test]
fn the_directory_is_private_or_refused() {
    let tmp = std::env::temp_dir().join(format!(
        "podvm-pcache-test-{}-{:x}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    ));
    std::fs::create_dir_all(&tmp).unwrap();
    let parts = ["q-cpu".to_string(), "img".to_string()];
    // A new tree: each component 0700.
    let base = tmp.join("pcache");
    let leaf = private(&base, &parts).unwrap();
    assert_eq!(leaf, base.join("q-cpu").join("img"));
    for d in [&base, &base.join("q-cpu"), &leaf] {
        let mode = std::fs::metadata(d).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700, "{}", d.display());
    }
    // Again: the same leaf.
    assert_eq!(private(&base, &parts).unwrap(), leaf);
    // A component that others can enter is refused.
    std::fs::set_permissions(base.join("q-cpu"), std::fs::Permissions::from_mode(0o755)).unwrap();
    let why = private(&base, &parts).unwrap_err();
    assert!(why.contains("0700"), "{why}");
    std::fs::set_permissions(base.join("q-cpu"), std::fs::Permissions::from_mode(0o700)).unwrap();
    // A symbolic link in place of a component is refused.
    let other = tmp.join("elsewhere");
    std::fs::create_dir(&other).unwrap();
    std::fs::set_permissions(&other, std::fs::Permissions::from_mode(0o700)).unwrap();
    std::os::unix::fs::symlink(&other, base.join("q-link")).unwrap();
    let why = private(&base, &["q-link".to_string(), "img".to_string()]).unwrap_err();
    assert!(why.contains("not a directory"), "{why}");
    // A file in place of a component is refused.
    std::fs::write(base.join("q-file"), b"").unwrap();
    assert!(private(&base, &["q-file".to_string()]).is_err());
    std::fs::remove_dir_all(&tmp).unwrap();
}

#[test]
fn the_volume_and_the_variable() {
    let pc = Pcache {
        host: PathBuf::from("/store/pcache/q-cpu/img"),
    };
    let mut vols = Vec::new();
    let mut env = vec!["PATH=/bin".to_string()];
    apply(&pc, &mut vols, &mut env);
    assert_eq!(vols.len(), 1);
    assert_eq!(vols[0].guest, GUEST);
    assert_eq!(vols[0].host, "/store/pcache/q-cpu/img");
    assert_eq!(
        env,
        ["PATH=/bin".to_string(), format!("QEMU_PCACHE={GUEST}")]
    );
    // The payload's own QEMU_PCACHE turns podvm's off.
    assert!(!wanted(None, &env));
}
