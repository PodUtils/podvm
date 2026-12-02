//! One rule for each row of the table: its magic is an ELF header of its
//! own class, byte order and machine; it selects itself and no other row;
//! the registration line is the format of the kernel; and the host's
//! registrations match by the kernel's rule.

use super::*;

/// The values of the script `qemu-binfmt-conf.sh` of qemu 8.2.2, as text.
const QEMU: [(&str, &str, &str); 9] = [
    (
        "x86_64",
        r"\x7fELF\x02\x01\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x02\x00\x3e\x00",
        r"\xff\xff\xff\xff\xff\xfe\xfe\x00\xff\xff\xff\xff\xff\xff\xff\xff\xfe\xff\xff\xff",
    ),
    (
        "i386",
        r"\x7fELF\x01\x01\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x02\x00\x03\x00",
        r"\xff\xff\xff\xff\xff\xfe\xfe\x00\xff\xff\xff\xff\xff\xff\xff\xff\xfe\xff\xff\xff",
    ),
    (
        "aarch64",
        r"\x7fELF\x02\x01\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x02\x00\xb7\x00",
        r"\xff\xff\xff\xff\xff\xff\xff\x00\xff\xff\xff\xff\xff\xff\xff\xff\xfe\xff\xff\xff",
    ),
    (
        "arm",
        r"\x7fELF\x01\x01\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x02\x00\x28\x00",
        r"\xff\xff\xff\xff\xff\xff\xff\x00\xff\xff\xff\xff\xff\xff\xff\xff\xfe\xff\xff\xff",
    ),
    (
        "riscv64",
        r"\x7fELF\x02\x01\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x02\x00\xf3\x00",
        r"\xff\xff\xff\xff\xff\xff\xff\x00\xff\xff\xff\xff\xff\xff\xff\xff\xfe\xff\xff\xff",
    ),
    (
        "loongarch64",
        r"\x7fELF\x02\x01\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x02\x00\x02\x01",
        r"\xff\xff\xff\xff\xff\xff\xff\xfc\x00\xff\xff\xff\xff\xff\xff\xff\xfe\xff\xff\xff",
    ),
    (
        "ppc64le",
        r"\x7fELF\x02\x01\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x02\x00\x15\x00",
        r"\xff\xff\xff\xff\xff\xff\xff\x00\xff\xff\xff\xff\xff\xff\xff\xff\xfe\xff\xff\x00",
    ),
    (
        "ppc64",
        r"\x7fELF\x02\x02\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x02\x00\x15",
        r"\xff\xff\xff\xff\xff\xff\xff\x00\xff\xff\xff\xff\xff\xff\xff\xff\xff\xfe\xff\xff",
    ),
    (
        "s390x",
        r"\x7fELF\x02\x02\x01\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x02\x00\x16",
        r"\xff\xff\xff\xff\xff\xff\xff\x00\xff\xff\xff\xff\xff\xff\xff\xff\xff\xfe\xff\xff",
    ),
];

/// `\xHH` and plain characters to bytes, as the kernel reads a line.
fn unescape(s: &str) -> Vec<u8> {
    let b = s.as_bytes();
    let (mut out, mut i) = (Vec::new(), 0);
    while i < b.len() {
        if b[i] == b'\\' && b.get(i + 1) == Some(&b'x') {
            out.push(u8::from_str_radix(&s[i + 2..i + 4], 16).unwrap());
            i += 4;
        } else {
            out.push(b[i]);
            i += 1;
        }
    }
    out
}

#[test]
fn each_row_is_qemus_registration_and_its_own_elf_header() {
    assert_eq!(ARCHES.len(), QEMU.len());
    for a in &ARCHES {
        let (_, magic, mask) = QEMU.iter().find(|q| q.0 == a.qemu).expect(a.qemu);
        assert_eq!(a.magic.to_vec(), unescape(magic), "magic of {}", a.oci);
        assert_eq!(a.mask.to_vec(), unescape(mask), "mask of {}", a.oci);
        assert_eq!(
            a.magic[4],
            if a.class64 { 2 } else { 1 },
            "class of {}",
            a.oci
        );
        assert_eq!(
            a.magic[5],
            if a.big_endian { 2 } else { 1 },
            "byte order of {}",
            a.oci
        );
        let m = [a.magic[18], a.magic[19]];
        let machine = if a.big_endian {
            u16::from_be_bytes(m)
        } else {
            u16::from_le_bytes(m)
        };
        assert_eq!(machine, a.machine, "e_machine of {}", a.oci);
        // pod-hostprobe's reader of the host agrees on the number.
        assert_eq!(
            podvm_enter::binfmt::machine_for(a.oci),
            Some(a.machine),
            "{}",
            a.oci
        );
        assert_eq!(by_name(a.oci), Some(a));
        for alias in a.aliases {
            assert_eq!(by_name(alias), Some(a), "alias {alias}");
        }
        // A header of the row selects it and no other row: ppc64 and
        // ppc64le share the machine number and differ by the byte order.
        for b in &ARCHES {
            assert_eq!(b.selects(&a.magic), a == b, "{} against {}", a.oci, b.oci);
        }
        // ET_DYN (a PIE) and an OS ABI of GNU/Linux select it too.
        let mut pie = a.magic;
        let at = if a.big_endian { 17 } else { 16 };
        pie[at] = 3;
        assert!(a.selects(&pie), "a PIE of {}", a.oci);
        if a.mask[7] == 0 {
            pie[7] = 3;
            assert!(a.selects(&pie), "OS ABI 3 of {}", a.oci);
        }
    }
    assert_eq!(by_name("mips64le"), None);
}

#[test]
fn the_registration_line_is_the_kernels_format() {
    let rv = by_name("riscv64").unwrap();
    let line = rv
        .register_line("podvm-qemu-riscv64", "/usr/bin/qemu-riscv64-static", "POF")
        .unwrap();
    let fields: Vec<&str> = line.split(':').collect();
    assert_eq!(fields.len(), 8, "{line}");
    assert_eq!(&fields[..4], ["", "podvm-qemu-riscv64", "M", "0"]);
    assert_eq!(unescape(fields[4]), rv.magic.to_vec());
    assert_eq!(unescape(fields[5]), rv.mask.to_vec());
    assert_eq!(&fields[6..], ["/usr/bin/qemu-riscv64-static", "POF"]);
    // Each refusal names the field.
    for (name, interp) in [
        ("a:b", "/q"),
        ("a/b", "/q"),
        ("", "/q"),
        ("n", "q"),
        ("n", "/q:r"),
        ("n", "/q\n"),
    ] {
        assert!(
            rv.register_line(name, interp, "F").is_err(),
            "{name:?} {interp:?}"
        );
    }
    let long = format!("/{}", "q".repeat(2000));
    assert!(rv.register_line("n", &long, "F").is_err());
}

#[test]
fn a_host_registration_matches_by_the_kernels_rule() {
    // The text of `/proc/sys/fs/binfmt_misc/NAME` for qemu's ppc64le line.
    let ppc64le = "enabled\ninterpreter /usr/bin/qemu-ppc64le-static\nflags: POCF\noffset 0\n\
                   magic 7f454c4602010100000000000000000002001500\n\
                   mask ffffffffffffff00fffffffffffffffffeffff00\n";
    let le = by_name("ppc64le").unwrap();
    let be = by_name("ppc64").unwrap();
    assert!(host::parse_for_test(ppc64le, le));
    assert!(!host::parse_for_test(ppc64le, be));
    // No mask: the magic alone, byte for byte.
    let bare = "enabled\ninterpreter /q\nflags: F\noffset 0\nmagic 7f454c460201010000000000000000000200f300\n";
    assert!(host::parse_for_test(bare, by_name("riscv64").unwrap()));
    assert!(!host::parse_for_test(bare, by_name("arm64").unwrap()));
    // An extension registration and a broken magic select nothing.
    for text in [
        "enabled\ninterpreter /q\nflags: \nextension .jar\n",
        "enabled\nmagic 7f4\n",
    ] {
        assert!(!host::parse_for_test(text, le), "{text}");
    }
    // A directory of files, in the order of the names.
    let d = std::env::temp_dir().join(format!("podvm-crossarch-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::write(d.join("status"), "enabled\n").unwrap();
    std::fs::write(d.join("qemu-ppc64le"), ppc64le).unwrap();
    std::fs::write(d.join("off"), ppc64le.replace("enabled", "disabled")).unwrap();
    let (found, enabled) = host::find_in(&d, le);
    assert_eq!(enabled, 1);
    let r = found.unwrap();
    assert_eq!((r.name.as_str(), r.fix_binary), ("qemu-ppc64le", true));
    assert!(host::find_in(&d, be).0.is_none());
    assert_eq!(host::find_in(&d.join("absent"), le).1, 0);
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn only_the_initial_map_reads_as_initial() {
    assert!(register::initial_map("         0          0 4294967295\n"));
    assert!(!register::initial_map("         0      30033          1\n"));
    assert!(!register::initial_map("0 0 1\n1 100000 65536\n"));
}
