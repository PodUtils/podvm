//! TODO/machine.md T-2103: the mapped volumes of the machine tier.

/// TODO/machine.md T-2103: a `:mapped` volume, writable or read-only, is
/// an `-fsdev` with `security_model=mapped-xattr` (and a `,` of HOST
/// doubled, as QEMU reads it), mounted with
/// `access=client`; its argument goes to the guest and back whole. One
/// table: the guest paths, the modes, and what the emulator and the
/// subcommand get.
#[test]
fn a_mapped_volume_keeps_the_owners_in_attributes() {
    use super::{arg, argv, parse, vols, Vol};
    let g = |p: &str, ro| (p.to_string(), ro);
    let all = vols(
        &[g("/a", false), g("/b", true), g("/c", false), g("/d", true)],
        &["/a".to_string(), "/b".to_string()],
    );
    let model = "security_model=mapped-xattr,fmode=0644,dmode=0755";
    let fsdev = |t: &str, ro: &str| {
        vec![
            "-fsdev".to_string(),
            format!("local,id={t},path=/h,,x,{model}{ro}"),
            "-device".to_string(),
            format!("virtio-9p-pci,fsdev={t},mount_tag={t}"),
        ]
    };
    let virtfs = |t: &str, ro: &str| {
        vec![
            "-virtfs".to_string(),
            format!("local,path=/h,,x,mount_tag={t},security_model=none{ro}"),
        ]
    };
    let cases = [
        (fsdev("podvm0", ""), "/a:mapped"),
        (fsdev("podvm1", ",readonly=on"), "/b:mapped:ro"),
        (virtfs("podvm2", ""), "/c"),
        (virtfs("podvm3", ",readonly=on"), "/d:ro"),
    ];
    for (v, (want, word)) in all.iter().zip(cases) {
        assert_eq!(argv(std::path::Path::new("/h,x"), v), want, "{word}");
        assert_eq!(arg(v), format!("{}={word}", v.tag));
        assert_eq!(parse(&arg(v)).as_ref(), Some(v), "{word}");
    }
    let s = super::super::init::script("n", &["true".into()], &[], "/", true, &all, None, None);
    assert!(
        s.contains("'podvm0=/a:mapped' 'podvm1=/b:mapped:ro'"),
        "{s}"
    );
    // A guest path with `:` is no argument of the subcommand.
    assert_eq!(parse("podvm0=/x:y"), None);
    assert!(super::MAPPED_OPTIONS.ends_with(",access=client"));
    let none = Vol {
        mapped: false,
        ..all[0].clone()
    };
    assert!(!arg(&none).contains("mapped"));
}

/// TODO/machine.md T-2103: the probe of the attributes of HOST. A
/// writable volume sets and removes `user.podvm.probe`, and leaves no
/// attribute; a path that is not there is refused with its cause.
#[test]
fn the_probe_of_a_mapped_volume_leaves_no_attribute() {
    let d = std::env::temp_dir().join(format!(
        "podvm-mapped-{}",
        crate::machine::guest::init::nonce().unwrap()
    ));
    std::fs::create_dir(&d).unwrap();
    // A file system with no user attributes (an old tmpfs) is refused,
    // and a test on it proves nothing of the write: it ends here.
    if super::probe_xattrs(&d, false).is_ok() {
        assert!(super::probe_xattrs(&d, true).is_ok());
        let c = std::ffi::CString::new(d.to_str().unwrap()).unwrap();
        unsafe extern "C" {
            fn llistxattr(path: *const std::ffi::c_char, list: *mut u8, size: usize) -> isize;
        }
        // SAFETY: NUL-ended path; a size of 0 asks for the length.
        assert_eq!(
            unsafe { llistxattr(c.as_ptr(), std::ptr::null_mut(), 0) },
            0
        );
    }
    let gone = d.join("gone");
    assert!(super::probe_xattrs(&gone, false).is_err());
    let _ = std::fs::remove_dir_all(&d);
}

/// TODO/machine.md T-2103: a saved state does not serve a mapped volume:
/// its 9p devices use `security_model=none`.
#[test]
fn a_saved_state_refuses_a_mapped_volume() {
    use crate::machine::guest::state::{refusal, Asks};
    let base = Asks {
        init_image: true,
        native: true,
        pinned_kernel: true,
        ..Asks::default()
    };
    assert_eq!(refusal(&base), None);
    let why = refusal(&Asks {
        mapped: true,
        ..base
    })
    .unwrap();
    assert!(why.contains(":mapped"), "{why}");
}

/// TODO/machine.md T-2121: the line of each `-v` tells the true cause of a
/// copy. A foreign guest has no podvm to mount a 9p share, also where its
/// kernel has the 9p driver; a guest of the host architecture is a copy
/// only with a kernel with no 9p, with that cause (T-2269). A `:mapped` volume that
/// would be a copy refuses with the same cause. Two tables: the facts of
/// the guest and the copy; the cause, the volume and the words of the
/// line.
#[test]
fn the_line_of_a_volume_tells_the_true_cause_of_a_copy() {
    use super::{check_mapped, copy_cause, notice_lines};
    let vol = |ro| vec![(std::path::PathBuf::from("/h"), "/g".to_string(), ro)];
    let no = Some("the kernel config /k/config does not build in 9p (CONFIG_9P_FS is not set)");
    // (podvm in the guest, why the kernel has no 9p, a copy)
    for (in_guest, no_9p, copy) in [(true, None, false), (true, no, true), (false, None, true)] {
        assert_eq!(
            copy_cause(&vol(false), in_guest, no_9p, "loong64").is_some(),
            copy
        );
        assert_eq!(copy_cause(&[], in_guest, no_9p, "loong64"), None);
    }
    let foreign = copy_cause(&vol(false), false, None, "loong64").unwrap();
    let kernel_var = copy_cause(&vol(false), true, no, "amd64").unwrap();
    let mapped = vec!["/g".to_string()];
    // (the cause of a copy, read-only, mapped, the words, the words it must not hold,
    // T-2290: the word of the mode for `--report` and `inspect`)
    type Row<'a> = (
        Option<&'a str>,
        bool,
        bool,
        &'a [&'a str],
        &'a [&'a str],
        &'a str,
    );
    let rows: &[Row] = &[
        (
            Some(&foreign),
            false,
            false,
            &["is a copy", "linux/loong64 guest has no podvm"],
            &["PODVM_MACHINE_KERNEL", "9p mount of"],
            "copy",
        ),
        (
            Some(&kernel_var),
            false,
            false,
            &[
                "is a copy",
                "does not build in 9p (CONFIG_9P_FS is not set)",
            ],
            &["linux/"],
            "copy",
        ),
        (
            None,
            false,
            false,
            &["is a 9p mount of the host"],
            &["copy"],
            "9p",
        ),
        (
            None,
            true,
            false,
            &[":ro is a read-only 9p mount"],
            &["copy"],
            "9p,ro",
        ),
        (
            None,
            false,
            true,
            &[":mapped is a 9p mount"],
            &["copy"],
            "9p-mapped",
        ),
        (
            None,
            true,
            true,
            &[":mapped,ro is a read-only 9p mount", "writes nothing"],
            &["copy", "host user owns", "lands"],
            "9p-mapped,ro",
        ),
    ];
    for (copy, ro, is_mapped, has, not, word) in rows {
        let m = if *is_mapped {
            mapped.clone()
        } else {
            Vec::new()
        };
        // T-2290: without --verbose only a copy prints, with no reference
        // to the record.
        // The mode of `--report` and `inspect` comes from the same decision.
        let got = super::modes(&vol(*ro), &m, *copy);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].word(), *word);
        let quiet = notice_lines("run", &vol(*ro), &m, *copy, false, false);
        assert_eq!(quiet.len(), usize::from(copy.is_some()), "{quiet:?}");
        assert!(quiet.iter().all(|l| !l.contains("TODO/")), "{quiet:?}");
        let lines = notice_lines("run", &vol(*ro), &m, *copy, false, true);
        assert_eq!(lines.len(), 1, "{lines:?}");
        for w in *has {
            assert!(lines[0].contains(w), "no {w}: {}", lines[0]);
        }
        for w in *not {
            assert!(!lines[0].contains(w), "{w}: {}", lines[0]);
        }
        if let Some(why) = copy {
            let e = check_mapped(&vol(*ro), &mapped, Some(why)).unwrap_err();
            assert!(e.contains(why) && e.contains(":mapped"), "{e}");
        }
    }
}
