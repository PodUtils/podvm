//! TODO/machine.md T-2269: the probes of the drivers in the guest.

use super::*;

/// TODO/machine.md T-2269: a step of the guest loads only the drivers
/// that the kernel does not have; a probed driver with no driver and no
/// module file is one line.
#[test]
fn a_step_of_the_guest_loads_only_what_is_not_there() {
    let fs_9p = "nodev\tsysfs\nnodev\t9p\n";
    let fs_none = "nodev\tsysfs\n";
    let v = |names: &[&str]| names.iter().map(|n| n.to_string()).collect::<Vec<_>>();
    let all = |_: &str| true;
    let none = |_: &str| false;
    let only_9p = |n: &str| n == "9p";
    type Row<'a> = (
        &'a str,
        &'a [(&'static str, Probe)],
        &'a str,
        Vec<String>,
        &'a dyn Fn(&str) -> bool,
        Result<Vec<&'static str>, &'a str>,
    );
    let rows: Vec<Row> = vec![
        // A kernel that builds each driver in: no file, no load.
        (
            "built in",
            &NINE_STEP,
            fs_9p,
            v(&["9pnet_virtio"]),
            &none,
            Ok(vec![]),
        ),
        (
            "net built in",
            &NET_STEP,
            "",
            v(&["virtio_net"]),
            &none,
            Ok(vec![]),
        ),
        // The Alpine pin: each driver is a module file.
        (
            "modules",
            &NINE_STEP,
            fs_none,
            v(&[]),
            &all,
            Ok(vec!["netfs", "9pnet", "9pnet_virtio", "9p"]),
        ),
        (
            "net modules",
            &NET_STEP,
            "",
            v(&["virtio_blk"]),
            &all,
            Ok(vec!["failover", "net_failover", "virtio_net"]),
        ),
        // One driver built in, the other a file.
        (
            "partial",
            &NINE_STEP,
            fs_none,
            v(&["9pnet_virtio"]),
            &only_9p,
            Ok(vec!["9p"]),
        ),
        (
            "absent",
            &NINE_STEP,
            fs_none,
            v(&["9pnet_virtio"]),
            &none,
            Err("9p is not in /proc/filesystems and /podvm/modules/9p.ko is absent"),
        ),
        (
            "net absent",
            &NET_STEP,
            "",
            v(&[]),
            &none,
            Err("virtio_net is not in /sys/bus/virtio/drivers and /podvm/modules/virtio_net.ko"),
        ),
    ];
    for (name, step, fs, virtio, ko, want) in rows {
        match (missing(step, fs, &virtio, ko), want) {
            (Ok(got), Ok(w)) => assert_eq!(got, w, "{name}"),
            (Err(got), Err(w)) => {
                assert!(got.contains(w) && got.contains("T-2269"), "{name}: {got}")
            }
            (got, w) => panic!("{name}: want {w:?}, got {got:?}"),
        }
    }
    // The steps name the modules that the host packs, in their order.
    fn names(s: &[(&'static str, Probe)]) -> Vec<&'static str> {
        s.iter().map(|(n, _)| *n).collect()
    }
    assert_eq!(names(&NINE_STEP), super::super::super::vol::MODULES);
    let pin: Vec<&str> = super::super::super::kernel::modules()
        .iter()
        .map(|(n, _)| *n)
        .collect();
    assert_eq!(names(&NET_STEP), pin);
}

/// TODO/machine.md T-2269: `guest-disk` and `guest-root` name each file
/// system of the root that the kernel does not have, before the mount.
#[test]
fn the_root_of_a_disk_needs_its_file_systems() {
    let all = "nodev\toverlay\n\text4\n";
    assert_eq!(fs_absent(all, &["ext4", "overlay"]), Ok(()));
    let e = fs_absent("nodev\tsysfs\n\text4\n", &["ext4", "overlay"]).unwrap_err();
    assert!(
        e.starts_with("overlay is not in /proc/filesystems") && e.contains("T-2269"),
        "{e}"
    );
    let e = fs_absent("", &["ext4", "overlay"]).unwrap_err();
    assert!(e.starts_with("ext4 and overlay are not in"), "{e}");
}
