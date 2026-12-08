use super::*;
use std::path::Path;

/// One state of the guest before the lines run, and what they must do.
struct Case {
    name: &'static str,
    /// A devpts is on `/dev/pts` (its `ptmx` is there).
    pts: bool,
    /// `/dev/ptmx` is there (devtmpfs makes it).
    ptmx: bool,
    /// `/proc/mounts` has a mount on `/tmp` (a `--tmpfs`, the image's init).
    tmp_mounted: bool,
    /// `/tmp` is a symbolic link of the image.
    tmp_link: bool,
    /// Each `mount` fails.
    refuse: bool,
    /// A volume of the run is on `/tmp` (`-v HOST:/tmp/`).
    vol_tmp: bool,
    /// The root of the run is on a disk (`--storage-opt size=`).
    disk: bool,
    /// The mounts that the lines make, by their type.
    want_mounts: &'static [&'static str],
    /// `/dev/ptmx` is there after the lines.
    want_ptmx: bool,
    /// The words of the lines of `pm`, one entry for each line.
    want_pm: &'static [&'static str],
}

const CASES: &[Case] = &[
    Case {
        name: "a bare guest: the devpts and the tmpfs",
        pts: false,
        ptmx: true,
        tmp_mounted: false,
        tmp_link: false,
        refuse: false,
        vol_tmp: false,
        disk: false,
        want_mounts: &["devpts", "tmpfs"],
        want_ptmx: true,
        want_pm: &[],
    },
    Case {
        name: "no /dev/ptmx: the link to the one of the devpts",
        pts: false,
        ptmx: false,
        tmp_mounted: false,
        tmp_link: false,
        refuse: false,
        vol_tmp: false,
        disk: false,
        want_mounts: &["devpts", "tmpfs"],
        want_ptmx: true,
        want_pm: &[],
    },
    Case {
        name: "a devpts and a /tmp are there: no mount",
        pts: true,
        ptmx: true,
        tmp_mounted: true,
        tmp_link: false,
        refuse: false,
        vol_tmp: false,
        disk: false,
        want_mounts: &[],
        want_ptmx: true,
        want_pm: &[],
    },
    Case {
        name: "a /tmp that is a link of the image stays",
        pts: true,
        ptmx: true,
        tmp_mounted: false,
        tmp_link: true,
        refuse: false,
        vol_tmp: false,
        disk: false,
        want_mounts: &[],
        want_ptmx: true,
        want_pm: &[],
    },
    Case {
        name: "each mount fails: one true line for each, and the run goes on",
        pts: false,
        ptmx: true,
        tmp_mounted: false,
        tmp_link: false,
        refuse: true,
        vol_tmp: false,
        disk: false,
        want_mounts: &["devpts", "tmpfs"],
        want_ptmx: true,
        want_pm: &[
            "/dev/pts: the mount of a devpts failed, so a pty does not open: mount: refused",
            "/tmp: the mount of a tmpfs failed, so /tmp is a directory of the root: mount: refused",
        ],
    },
    Case {
        name: "a volume on /tmp takes its place: no tmpfs under it",
        pts: false,
        ptmx: true,
        tmp_mounted: false,
        tmp_link: false,
        refuse: false,
        vol_tmp: true,
        disk: false,
        want_mounts: &["devpts"],
        want_ptmx: true,
        want_pm: &[],
    },
    Case {
        name: "a root on a disk keeps /tmp on the disk",
        pts: false,
        ptmx: true,
        tmp_mounted: false,
        tmp_link: false,
        refuse: false,
        vol_tmp: false,
        disk: true,
        want_mounts: &["devpts"],
        want_ptmx: true,
        want_pm: &[],
    },
];

fn vol(guest: &str) -> crate::machine::guest::vol::Vol {
    crate::machine::guest::vol::Vol {
        tag: "podvm0".into(),
        guest: guest.into(),
        ro: false,
        mapped: false,
    }
}

/// A stand-in for `mount`: it logs its type, makes the `ptmx` of a devpts
/// in its target, or fails with the text of the kernel's refusal.
const STUB: &str = "mount() { echo \"$2\" >>\"$LOG\"; \
    if [ -n \"$REFUSE\" ]; then echo 'mount: refused' >&2; return 32; fi; \
    [ \"$2\" = devpts ] && : >\"$6/ptmx\"; return 0; }\n";

fn guest(case: &Case, dir: &Path) {
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir.join("dev/pts")).unwrap();
    std::fs::create_dir_all(dir.join("proc")).unwrap();
    if case.pts {
        std::fs::write(dir.join("dev/pts/ptmx"), "").unwrap();
    }
    if case.ptmx {
        std::fs::write(dir.join("dev/ptmx"), "").unwrap();
    }
    let mut mounts = String::from("rootfs / rootfs rw 0 0\nproc /proc proc rw 0 0\n");
    if case.tmp_mounted {
        mounts.push_str("tmpfs /tmp tmpfs rw 0 0\n");
        std::fs::create_dir_all(dir.join("tmp")).unwrap();
    }
    std::fs::write(dir.join("proc/mounts"), mounts).unwrap();
    if case.tmp_link {
        std::fs::create_dir_all(dir.join("var/tmp")).unwrap();
        std::os::unix::fs::symlink("var/tmp", dir.join("tmp")).unwrap();
    }
}

/// The lines against each state of [`CASES`]: which mounts they make,
/// the `/dev/ptmx` after them and the lines of `pm`. The init before
/// T-2270 made no devpts and no tmpfs.
#[test]
fn the_mounts_of_the_init_keep_what_is_there_and_report_each_failure() {
    let base = std::env::temp_dir().join(format!(
        "podvm-t2270-{}-{}",
        std::process::id(),
        super::super::nonce().unwrap()
    ));
    for (i, case) in CASES.iter().enumerate() {
        let dir = base.join(i.to_string());
        guest(case, &dir);
        let log = base.join(format!("{i}.log"));
        let vols = if case.vol_tmp {
            vec![vol("/data"), vol("/tmp/")]
        } else {
            vec![vol("/data"), vol("/tmp/x")]
        };
        let snippet = on_disk(lines(dir.to_str().unwrap(), tmp_wanted(&vols)), case.disk);
        let script = format!("{STUB}{snippet}printf '%s' \"$pm\"\n");
        let out = std::process::Command::new("sh")
            .arg("-c")
            .arg(&script)
            .env("LOG", &log)
            .env("REFUSE", if case.refuse { "1" } else { "" })
            .output()
            .unwrap();
        assert!(out.status.success(), "{}: {out:?}", case.name);
        let logged = std::fs::read_to_string(&log).unwrap_or_default();
        let made: Vec<&str> = logged.lines().collect();
        assert_eq!(made, case.want_mounts, "{}: the mounts", case.name);
        assert_eq!(
            dir.join("dev/ptmx").symlink_metadata().is_ok(),
            case.want_ptmx,
            "{}: /dev/ptmx",
            case.name
        );
        let pm = String::from_utf8(out.stdout).unwrap();
        let got: Vec<&str> = pm.lines().collect();
        assert_eq!(got.len(), case.want_pm.len(), "{}: {pm}", case.name);
        for (line, want) in got.iter().zip(case.want_pm) {
            assert_eq!(
                *line,
                format!("podvm: machine tier: {want} (TODO/machine.md T-2270)"),
                "{}",
                case.name
            );
        }
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// The init of a run with no held init mounts them before the volumes and
/// before the ready marker, and reports `pm` after it; the template of a
/// held init mounts them before that init starts (its mount namespace is
/// a copy), and its job reports. systemd as PID 1 mounts its own.
#[test]
fn each_init_of_podvm_mounts_the_devpts_and_the_tmpfs() {
    let data = vol("/data");
    let argv = vec!["true".to_string()];
    let run = super::super::script("N1", &argv, &[], "/", false, &[data], None, None);
    let at = |s: &str, w: &str| s.find(w).unwrap_or_else(|| panic!("{w} is not in {s}"));
    let mount = at(&run, "mount -t devpts");
    assert!(mount < at(&run, "mount -t tmpfs"));
    assert!(
        at(&run, "mount -t tmpfs") < at(&run, "guest-9p"),
        "the volume on /tmp wins"
    );
    assert!(at(&run, "guest-9p") < at(&run, "PODVM-READY-N1"));
    assert!(at(&run, "PODVM-READY-N1") < at(&run, "[ -n \"$pm\" ]"));
    let held = super::super::template("N1", false);
    assert!(at(&held, "mount -t tmpfs") < at(&held, "--hold"));
    let job = super::super::job(
        "N1",
        &argv,
        &[],
        "/",
        &[],
        None,
        None,
        super::super::Held::Ns,
    );
    assert!(!job.contains("mount -t devpts") && job.contains("[ -n \"$pm\" ]"));
    let pid1 = super::super::template_pid1("N1", false);
    assert!(!pid1.contains("mount -t devpts"));
}
