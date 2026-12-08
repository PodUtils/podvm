use super::*;

/// The serial log of the two runs of `kvm.yml` run 47475067942 that
/// waited to their bound: the escapes of the console of OVMF, then the
/// two lines of the start of the root disk.
const MISS: &str = "\x1b[2J\x1b[001;001H\x1b[=3h\x1b[2J\x1b[001;001H\x1b[8;056;240t\x1b[2J\x1b[001;001H\
    BdsDxe: loading Boot0002 \"UEFI QEMU NVMe Ctrl wqroot 1\" from PciRoot(0x0)/Pci(0x2,0x0)/NVMe(0x1,00-00-00-00-00-00-00-00)\r\n\
    BdsDxe: starting Boot0002 \"UEFI QEMU NVMe Ctrl wqroot 1\" from PciRoot(0x0)/Pci(0x2,0x0)/NVMe(0x1,00-00-00-00-00-00-00-00)\r\n";

/// TODO/machine.md T-2262: one rule for each series of samples (the
/// seconds since the start of the run, the serial log, the mailbox
/// written): the run goes on, or it ends at sample N with the boot option,
/// the time of its start and the time with no sign.
#[test]
fn run_silence_ends_a_run_whose_agent_gives_no_sign_after_the_firmware() {
    let b = SILENCE_KVM.as_secs();
    let root = "UEFI QEMU NVMe Ctrl wqroot 1";
    let good = format!("{MISS}12:00:01.50 wqagent start\r\n");
    let found = format!("{good}12:00:02.10 wqagent found E: after 1 tries\r\n");
    let lost = format!("{good}12:10:01.00 wqagent no mailbox after 600 tries\r\n");
    let dvd = "BdsDxe: starting Boot0001 \"UEFI QEMU DVD-ROM QM00001 \" from PciRoot(0x0)\r\n";
    let each = |from: u64, to: u64, serial: &str, mbox: bool| {
        (from..=to)
            .map(|t| (t, serial.to_string(), mbox))
            .collect::<Vec<_>>()
    };
    type Row = (
        &'static str,
        Vec<(u64, String, bool)>,
        Option<(usize, &'static str, u64, u64)>,
    );
    let rows: Vec<Row> = vec![
        (
            "run 47475067942: the firmware starts the root disk at 2 s, then nothing",
            [each(0, 1, "", false), each(2, 600, MISS, false)].concat(),
            Some((2 + b as usize, root, 2, b)),
        ),
        (
            "a good run: the agent writes on COM1 at 4 s",
            [each(0, 1, "", false), each(2, 3, MISS, false), each(4, 600, &found, false)].concat(),
            None,
        ),
        (
            "the agent starts and does not find the mailbox: it lives",
            [each(2, 3, MISS, false), each(4, 600, &good, false)].concat(),
            None,
        ),
        (
            "the agent gives up: the run waits to its bound",
            [each(2, 3, MISS, false), each(4, 600, &lost, false)].concat(),
            None,
        ),
        (
            "no line on COM1, but the mailbox changes at 6 s",
            [each(2, 5, MISS, false), each(6, 600, MISS, true)].concat(),
            None,
        ),
        (
            "once alive, a mailbox that reads as the first does not end the run",
            [each(2, 5, MISS, true), each(6, 600, MISS, false)].concat(),
            None,
        ),
        (
            "the agent writes one second before the bound",
            [each(2, 1 + b, MISS, false), each(2 + b, 600, &good, false)].concat(),
            None,
        ),
        (
            "the bound itself ends",
            vec![(2, MISS.to_string(), false), (2 + b, MISS.to_string(), false)],
            Some((1, root, 2, b)),
        ),
        (
            "the firmware starts nothing: not this rule's",
            each(0, 600, "\x1b[2J\x1b[001;001H", false),
            None,
        ),
        (
            "the DVD first, then the root disk: the clock starts at the DVD, the line names the root",
            [each(1, 4, dvd, false), each(5, 600, &format!("{dvd}{MISS}"), false)].concat(),
            Some((b as usize, root, 1, b)),
        ),
        (
            "the time goes back",
            vec![
                (100, MISS.to_string(), false),
                (5, MISS.to_string(), false),
                (99 + b, MISS.to_string(), false),
                (100 + b, MISS.to_string(), false),
            ],
            Some((3, root, 100, b)),
        ),
        (
            "the largest time",
            vec![(0, MISS.to_string(), false), (u64::MAX, MISS.to_string(), false)],
            Some((1, root, 0, u64::MAX)),
        ),
        (
            "bytes that are not UTF-8",
            each(0, 600, "\u{fffd}\x00\x01", false),
            None,
        ),
    ];
    for (what, samples, want) in rows {
        let mut watch = Watch::Firmware;
        let mut got = None;
        for (n, (t, serial, mbox)) in samples.into_iter().enumerate() {
            match silence_step(
                watch.clone(),
                Duration::from_secs(t),
                serial.as_bytes(),
                mbox,
                SILENCE_KVM,
            ) {
                Ok(w) => watch = w,
                Err(s) => {
                    got = Some((n, s.boot, s.started.as_secs(), s.idle.as_secs()));
                    break;
                }
            }
        }
        let want = want.map(|(n, boot, at, idle)| (n, boot.to_string(), at, idle));
        assert_eq!(got, want, "{what}");
    }
    assert_eq!(
        silence_step(
            Watch::Firmware,
            Duration::ZERO,
            b"\xff\xfe",
            false,
            SILENCE_KVM
        ),
        Ok(Watch::Firmware)
    );
    assert_eq!(silence_after(Accel::Kvm), SILENCE_KVM);
    assert!(silence_after(Accel::Tcg) > SILENCE_KVM);
    // T-2262 asks that a run that misses ends within 60 s; the firmware
    // starts the root disk some seconds after the spawn.
    assert!(SILENCE_KVM.as_secs() + 10 <= 60);
    // The rule reads the line that the agent of the pinned pod-guest writes
    // before its probe for the mailbox.
    let agent = crate::agent::AGENT_CMD;
    let start = agent
        .find(">>COM1 echo %TIME% wqagent start")
        .expect("the agent writes its start on COM1");
    assert!(
        start < agent.find(":probe").expect("the agent probes"),
        "{agent}"
    );
    assert!(agent_wrote(b"12:00:01.50 wqagent start\r\n"));
    // The line.
    let s = Silence {
        boot: root.to_string(),
        started: Duration::from_secs(2),
        idle: SILENCE_KVM,
    };
    let l = silence_line(&s, 3 << 19);
    assert_eq!(
        l,
        "the firmware started \"UEFI QEMU NVMe Ctrl wqroot 1\" at 2s, and the agent gave no sign \
         within 45s (no line \"wqagent\" on COM1, no write to the mailbox); the root disk grew by \
         1.5 MiB in the run; the emulator is stopped"
    );
    let odd = Silence {
        boot: "a\r\nb\x1b".to_string(),
        ..s.clone()
    };
    assert!(!silence_line(&odd, 0).contains(['\n', '\r', '\x1b']));
    assert!(silence_line(
        &Silence {
            boot: String::new(),
            ..s
        },
        0
    )
    .contains("started a boot option at"));
}

/// TODO/machine.md T-2262, T-2265: the names of the boot options that the
/// firmware started, as the install and the run read them.
#[test]
fn serial_firmware_starts_names_each_boot_option() {
    let rows: &[(&str, &str, &[&str])] = &[
        ("run 47475067942", MISS, &["UEFI QEMU NVMe Ctrl wqroot 1"]),
        (
            "an escape inside the name",
            "BdsDxe: starting Boot0005 \"Windows \x1b[0mBoot Manager\" from HD(1)\r\n",
            &["Windows Boot Manager"],
        ),
        (
            "the loading line is no start",
            "BdsDxe: loading Boot0002 \"x\" from y\r\n",
            &[],
        ),
        ("no quotes", "BdsDxe: starting Boot0003\r\n", &[""]),
        ("one quote", "BdsDxe: starting Boot0003 \"half\r\n", &[""]),
        (
            "two starts",
            "BdsDxe: starting Boot0001 \"A\"\r\nBdsDxe: starting Boot0002 \"B\"\r\n",
            &["A", "B"],
        ),
        (
            "not UTF-8",
            "BdsDxe: starting Boot0001 \"\u{fffd}\"\r\n",
            &["\u{fffd}"],
        ),
        ("empty", "", &[]),
    ];
    for (what, serial, want) in rows {
        assert_eq!(firmware_starts(serial.as_bytes()), *want, "{what}");
    }
    assert_eq!(
        firmware_starts(b"BdsDxe: starting Boot0001 \"\xff\"\n"),
        ["\u{fffd}"]
    );
}
