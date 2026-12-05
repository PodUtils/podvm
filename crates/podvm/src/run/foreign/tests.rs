use super::*;

/// COORD-278 (podcrates `v0.88.0`): the table, the header match of the
/// host's registrations and the registration are `binfmt` of `pod-enter`.
/// podvm keeps the name of its registrations, and the row of each OCI name
/// selects the header of its own row and no row of another architecture
/// (ppc64 and ppc64le have one machine number).
#[test]
fn each_row_of_the_shared_table_selects_its_own_header_under_podvms_name() {
    let rows = [
        "amd64", "386", "arm64", "arm", "riscv64", "loong64", "ppc64le", "ppc64", "s390x",
    ];
    for name in rows {
        let row = binfmt::by_name(name).expect(name);
        let q = std::path::Path::new("/usr/bin/qemu-static");
        let p = binfmt::register::Prepared::new(row, q, BINFMT_PREFIX).expect(name);
        assert_eq!(p.name(), format!("podvm-qemu-{}", row.qemu), "{name}");
        for other in rows {
            let o = binfmt::by_name(other).expect(other);
            assert_eq!(
                row.selects(&o.magic),
                name == other,
                "{name} against {other}"
            );
        }
    }
}

/// TODO/enter.md T-2118: one table of the order of the steps. Each row is
/// the facts of a host and a run, and the steps that podvm tries, in
/// their order.
#[test]
fn the_steps_of_a_foreign_image_keep_their_order() {
    use Step::*;
    let f = Facts::default();
    let q = Facts { qemu: true, ..f };
    let rows: [(&str, Facts, &[Step]); 17] = [
        ("nothing", f, &[]),
        (
            "host F only",
            Facts {
                host: Some(true),
                ..f
            },
            &[HostFixed],
        ),
        (
            "host F before each other",
            Facts {
                host: Some(true),
                compat: true,
                ..q
            },
            &[HostFixed, Compat, Emulate],
        ),
        (
            "native 386 before qemu",
            Facts {
                compat: true,
                own_userns: true,
                ..q
            },
            &[Compat, OwnNow, Emulate],
        ),
        (
            "foreground in podvm's namespace",
            Facts {
                own_userns: true,
                rung: true,
                ..q
            },
            &[OwnNow, Emulate],
        ),
        (
            "foreground of root of the host",
            Facts { rung: true, ..q },
            &[OwnPlan, Emulate],
        ),
        (
            "run -d of a user",
            Facts {
                own_userns: false,
                rung: true,
                detached: true,
                ..q
            },
            &[OwnPlan],
        ),
        (
            "run -d inside podvm's namespace",
            Facts {
                own_userns: true,
                rung: true,
                detached: true,
                ..q
            },
            &[OwnPlan],
        ),
        (
            "no namespace rung",
            Facts {
                detached: true,
                ..q
            },
            &[],
        ),
        ("no namespace rung, foreground", q, &[Emulate]),
        (
            "host with no F after podvm's",
            Facts {
                host: Some(false),
                rung: true,
                ..q
            },
            &[OwnPlan, HostCopy, Emulate],
        ),
        (
            "host with no F and no qemu",
            Facts {
                host: Some(false),
                rung: true,
                ..f
            },
            &[HostCopy],
        ),
        (
            "no qemu, detached",
            Facts {
                rung: true,
                own_userns: true,
                detached: true,
                ..f
            },
            &[],
        ),
        (
            "no qemu, the kernel runs it",
            Facts {
                compat: true,
                detached: true,
                ..f
            },
            &[Compat],
        ),
        (
            "arm64emu-user after each qemu step (T-2126)",
            Facts {
                own_userns: true,
                own_root: true,
                ..q
            },
            &[OwnNow, Emulate, OwnRoot],
        ),
        (
            "arm64emu-user alone",
            Facts {
                own_root: true,
                ..f
            },
            &[OwnRoot],
        ),
        (
            "arm64emu-user serves no run -d",
            Facts {
                own_root: true,
                detached: true,
                ..f
            },
            &[],
        ),
    ];
    for (name, facts, want) in rows {
        assert_eq!(steps(&facts), want, "{name}");
    }
}
