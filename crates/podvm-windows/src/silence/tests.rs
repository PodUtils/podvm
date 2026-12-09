use super::*;

/// The serial log of the two runs of `kvm.yml` run 47475067942 that
/// waited to their bound: the escapes of the console of OVMF, then the
/// two lines of the start of the root disk.
pub(super) const MISS: &str = "\x1b[2J\x1b[001;001H\x1b[=3h\x1b[2J\x1b[001;001H\x1b[8;056;240t\x1b[2J\x1b[001;001H\
    BdsDxe: loading Boot0002 \"UEFI QEMU NVMe Ctrl wqroot 1\" from PciRoot(0x0)/Pci(0x2,0x0)/NVMe(0x1,00-00-00-00-00-00-00-00)\r\n\
    BdsDxe: starting Boot0002 \"UEFI QEMU NVMe Ctrl wqroot 1\" from PciRoot(0x0)/Pci(0x2,0x0)/NVMe(0x1,00-00-00-00-00-00-00-00)\r\n";

/// The serial log of the seam of `kvm.yml` run 48262945939, which waited
/// 600 s: the firmware did not find a boot loader on the root disk, nor on
/// the mailbox, and printed no start.
pub(super) const NOT_FOUND: &str = "\x1b[2J\x1b[001;001H\x1b[=3h\x1b[2J\x1b[001;001H\x1b[2J\x1b[001;001H\x1b[8;042;160t\
    \x1b[2J\x1b[001;001H\x1b[2J\x1b[001;001H\x1b[8;056;240t\x1b[2J\x1b[001;001H\
    BdsDxe: failed to load Boot0002 \"UEFI QEMU NVMe Ctrl wqroot 1\" from PciRoot(0x0)/Pci(0x2,0x0)/NVMe(0x1,00-00-00-00-00-00-00-00): Not Found\r\n\
    BdsDxe: failed to load Boot0003 \"UEFI QEMU NVMe Ctrl wqmbox 1\" from PciRoot(0x0)/Pci(0x3,0x0)/NVMe(0x1,00-00-00-00-00-00-00-00): Not Found\r\n";

/// TODO/machine.md T-2262: one rule for each series of samples (the
/// seconds since the start of the run, the serial log, the mailbox
/// written): the run goes on, or it ends at sample N with the boot option,
/// the form, the start of the clock and the time with no sign. On
/// `993ec989` the rows of run 48262945939 and of no line never end.
#[test]
fn run_silence_ends_a_run_whose_agent_gives_no_sign_after_the_firmware() {
    let b = SILENCE_KVM.as_secs();
    let root = "UEFI QEMU NVMe Ctrl wqroot 1";
    let good = format!("{MISS}12:00:01.50 wqagent start\r\n");
    let found = format!("{good}12:00:02.10 wqagent found E: after 1 tries\r\n");
    let lost = format!("{good}12:10:01.00 wqagent no mailbox after 600 tries\r\n");
    let dvd = "BdsDxe: starting Boot0001 \"UEFI QEMU DVD-ROM QM00001 \" from PciRoot(0x0)\r\n";
    let dvd_out = format!(
        "{dvd}BdsDxe: failed to load Boot0001 \"UEFI QEMU DVD-ROM QM00001 \": Time out\r\n"
    );
    let not_found = || Form::RootNotLoaded("Not Found".to_string());
    let each = |from: u64, to: u64, serial: &str, mbox: bool| {
        (from..=to)
            .map(|t| (t, serial.to_string(), mbox))
            .collect::<Vec<_>>()
    };
    type Row = (
        &'static str,
        Vec<(u64, String, bool)>,
        Option<(usize, &'static str, Form, u64, u64)>,
    );
    let rows: Vec<Row> = vec![
        (
            "run 47475067942: the firmware starts the root disk at 2 s, then nothing",
            [each(0, 1, "", false), each(2, 600, MISS, false)].concat(),
            Some((2 + b as usize, root, Form::Started, 2, b)),
        ),
        (
            "run 48262945939: the firmware does not find the root disk at 3 s",
            [each(0, 2, "", false), each(3, 600, NOT_FOUND, false)].concat(),
            Some((3 + b as usize, root, not_found(), 3, b)),
        ),
        (
            "the root disk fails at 3 s and starts at 5 s: the clock starts again",
            [
                each(3, 4, NOT_FOUND, false),
                each(5, 600, &format!("{NOT_FOUND}{MISS}"), false),
            ]
            .concat(),
            Some((2 + b as usize, root, Form::Started, 5, b)),
        ),
        (
            "the root disk fails, and the agent writes at 6 s (the firmware tried again)",
            [each(3, 5, NOT_FOUND, false), each(6, 600, &format!("{NOT_FOUND}{MISS}12:00:01.50 wqagent start\r\n"), false)].concat(),
            None,
        ),
        (
            "a DVD that fails to load is no failure of the root disk",
            each(1, 600, &dvd_out, false),
            Some((b as usize, "UEFI QEMU DVD-ROM QM00001", Form::Started, 1, b)),
        ),
        (
            "no line of the firmware, the agent writes at 30 s",
            [each(0, 29, "", false), each(30, 600, &good, false)].concat(),
            None,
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
            Some((1, root, Form::Started, 2, b)),
        ),
        (
            "no line of a boot option: the clock runs from the start of the emulator",
            each(0, 600, "\x1b[2J\x1b[001;001H", false),
            Some((b as usize, "", Form::NoLine, 0, b)),
        ),
        (
            "the DVD first, then the root disk: the clock starts at the DVD, the line names the root",
            [each(1, 4, dvd, false), each(5, 600, &format!("{dvd}{MISS}"), false)].concat(),
            Some((b as usize, root, Form::Started, 1, b)),
        ),
        (
            "the time goes back",
            vec![
                (100, MISS.to_string(), false),
                (5, MISS.to_string(), false),
                (99 + b, MISS.to_string(), false),
                (100 + b, MISS.to_string(), false),
            ],
            Some((3, root, Form::Started, 100, b)),
        ),
        (
            "the largest time",
            vec![(0, MISS.to_string(), false), (u64::MAX, MISS.to_string(), false)],
            // The hard bound of a time of 45 s * 4: the largest time ends.
            Some((1, root, Form::Started, 0, u64::MAX)),
        ),
        (
            "bytes that are not UTF-8: no line",
            each(0, 600, "\u{fffd}\x00\x01", false),
            Some((b as usize, "", Form::NoLine, 0, b)),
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
                Life::default(),
                SILENCE_KVM,
            ) {
                Ok(w) => watch = w,
                Err(s) => {
                    got = Some((n, s.boot, s.form, s.started.as_secs(), s.idle.as_secs()));
                    break;
                }
            }
        }
        let want = want.map(|(n, boot, form, at, idle)| (n, boot.to_string(), form, at, idle));
        assert_eq!(got, want, "{what}");
    }
    assert_eq!(
        silence_step(
            Watch::Firmware,
            Duration::ZERO,
            b"\xff\xfe",
            false,
            Life::default(),
            SILENCE_KVM
        ),
        Ok(Watch::Started {
            boot: String::new(),
            at: Duration::ZERO,
            life: Duration::ZERO,
            form: Form::NoLine
        })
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
        form: Form::Started,
        started: Duration::from_secs(2),
        idle: SILENCE_KVM,
        quiet: SILENCE_KVM,
        hard: false,
    };
    let l = silence_line(&s, 3 << 19, None);
    assert_eq!(
        l,
        "the firmware started \"UEFI QEMU NVMe Ctrl wqroot 1\" at 2s, and the agent gave no sign \
         within 45s (no line \"wqagent\" on COM1, no write to the mailbox; the guest gave no sign \
         of life for 45s (no growth of the root disk, and a vCPU at 100 % or no sample of the \
         vCPUs)); the root disk grew by 1.5 MiB in the run; the emulator is stopped"
    );
    let hard = Silence {
        idle: SILENCE_KVM * HARD_FACTOR,
        quiet: Duration::from_secs(3),
        hard: true,
        ..s.clone()
    };
    assert!(
        silence_line(&hard, 0, None).contains(
            "the guest gave a sign of life 3s before the stop (a growth of the root disk, or \
             vCPUs that do not spin), and the hard bound of 3m00s ended the wait"
        ),
        "{}",
        silence_line(&hard, 0, None)
    );
    // Run 48262945939, and a boot with no line: each line names the form.
    let lost = Silence {
        form: not_found(),
        started: Duration::from_secs(3),
        ..s.clone()
    };
    assert_eq!(
        silence_line(&lost, 0, None),
        "the firmware did not find the root disk at 3s (it failed to load \"UEFI QEMU NVMe Ctrl \
         wqroot 1\": Not Found), and the agent gave no sign within 45s (no line \"wqagent\" on \
         COM1, no write to the mailbox; Windows did not start, so a sign of life of the guest \
         does not extend the wait); the root disk grew by 0.0 MiB in the run; the emulator is \
         stopped"
    );
    let blank = Silence {
        boot: String::new(),
        form: Form::NoLine,
        started: Duration::ZERO,
        ..s.clone()
    };
    assert!(
        retry_line(&blank).starts_with(
            "the agent gave no sign 45s after the start of the emulator (the firmware printed no \
             line of a boot option) (no line"
        ),
        "{}",
        retry_line(&blank)
    );
    assert!(silence_line(&blank, 0, Some(&lost)).ends_with(
        "in the first boot, the agent gave no sign 45s after the firmware did not find the root \
         disk at 3s (it failed to load \"UEFI QEMU NVMe Ctrl wqroot 1\": Not Found)"
    ));
    let timed = Silence {
        form: Form::RootNotLoaded("Time out\r\n".to_string()),
        ..lost.clone()
    };
    assert!(silence_line(&timed, 0, None).starts_with("the firmware did not load the root disk"));
    let odd = Silence {
        boot: "a\r\nb\x1b".to_string(),
        ..s.clone()
    };
    for o in [
        odd.clone(),
        Silence {
            form: Form::RootNotLoaded("\r\n\x1b".to_string()),
            ..odd.clone()
        },
    ] {
        assert!(!silence_line(&o, 0, Some(&o)).contains(['\n', '\r', '\x1b']));
        assert!(!retry_line(&o).contains(['\n', '\r', '\x1b']));
    }
    assert!(silence_line(
        &Silence {
            boot: String::new(),
            ..s.clone()
        },
        0,
        None
    )
    .contains("started a boot option at"));
}

/// TODO/machine.md T-2262: the rule of a second boot, with the lines. A
/// stand-in run takes the ends of its boots from a row, and asks
/// [`boot_again`] after each: the count of boots, and the count of boots
/// that the agent saw (it ran the command at most once), are the answer.
/// On `ec5c9c98` (no second boot) the first row gives 1 boot, not 2.
#[test]
fn run_silence_boots_again_once_and_only_where_the_agent_gave_no_sign() {
    use BootEnd::{Other, Silence as Silent};
    // Each row: the ends of the boots in order (the end, a sign of the
    // agent), the retries that the run allows, the boots that the run
    // takes.
    type Row = (&'static str, &'static [(BootEnd, bool)], u32, u32);
    let rows: &[Row] = &[
        (
            "a silence: one more boot, which passes",
            &[(Silent, false), (Other, true)],
            RETRIES,
            2,
        ),
        (
            "a sign, then a timeout: no second boot",
            &[(Other, true), (Other, true)],
            RETRIES,
            1,
        ),
        (
            "a second silence ends the run",
            &[(Silent, false), (Silent, false), (Other, true)],
            RETRIES,
            2,
        ),
        (
            "the retry switched off",
            &[(Silent, false), (Other, true)],
            0,
            1,
        ),
        (
            "a sign at the stop of a silence: no second boot",
            &[(Silent, true), (Other, true)],
            RETRIES,
            1,
        ),
        (
            "the guest powers off with no sign: not this rule's",
            &[(Other, false), (Other, true)],
            RETRIES,
            1,
        ),
        (
            "a request for more retries takes RETRIES",
            &[
                (Silent, false),
                (Silent, false),
                (Silent, false),
                (Other, true),
            ],
            u32::MAX,
            1 + RETRIES,
        ),
        ("a good first boot", &[(Other, true)], RETRIES, 1),
    ];
    for (what, ends, retries, want) in rows {
        let mut boots = 0u32;
        let mut ran = 0u32;
        for (end, sign) in ends.iter() {
            boots += 1;
            ran += u32::from(*sign);
            if !boot_again(*end, *sign, boots, *retries) {
                break;
            }
        }
        assert_eq!(boots, *want, "{what}");
        assert!(ran <= 1, "{what}: the command ran {ran} times");
    }
    assert_eq!(RETRIES, 1);
    let first = Silence {
        boot: "UEFI QEMU NVMe Ctrl wqroot 1".to_string(),
        form: Form::Started,
        started: Duration::from_secs(3),
        idle: SILENCE_KVM,
        quiet: SILENCE_KVM,
        hard: false,
    };
    assert_eq!(
        retry_line(&first),
        "the agent gave no sign 45s after the firmware started \"UEFI QEMU NVMe Ctrl wqroot 1\" \
         at 3s (no line \"wqagent\" on COM1, no write to the mailbox: the command did not run; \
         the guest gave no sign of life for 45s (no growth of the root disk, and a vCPU at 100 % \
         or no sample of the vCPUs)); podvm boots the guest a second time"
    );
    let second = Silence {
        started: Duration::from_secs(4),
        ..first.clone()
    };
    assert_eq!(
        silence_line(&second, 0, Some(&first)),
        "the firmware started \"UEFI QEMU NVMe Ctrl wqroot 1\" at 4s, and the agent gave no sign \
         within 45s (no line \"wqagent\" on COM1, no write to the mailbox; the guest gave no sign \
         of life for 45s (no growth of the root disk, and a vCPU at 100 % or no sample of the \
         vCPUs)); the root disk grew by 0.0 MiB in the second boot; the emulator is stopped; in \
         the first boot, the agent gave no sign 45s after the firmware started \"UEFI QEMU NVMe \
         Ctrl wqroot 1\" at 3s"
    );
}

/// TODO/machine.md T-2262, T-2265: the names of the boot options that the
/// firmware started, as the install and the run read them, and the boot
/// options that it did not load, with their status.
#[test]
fn serial_firmware_starts_names_each_boot_option() {
    type Row = (
        &'static str,
        &'static str,
        &'static [&'static str],
        &'static [(&'static str, &'static str)],
    );
    let rows: &[Row] = &[
        ("run 47475067942", MISS, &["UEFI QEMU NVMe Ctrl wqroot 1"], &[]),
        (
            "run 48262945939: no start, two failures",
            NOT_FOUND,
            &[],
            &[
                ("UEFI QEMU NVMe Ctrl wqroot 1", "Not Found"),
                ("UEFI QEMU NVMe Ctrl wqmbox 1", "Not Found"),
            ],
        ),
        (
            "a DVD of an install that times out",
            "BdsDxe: starting Boot0001 \"UEFI QEMU DVD-ROM QM00001 \" from x\r\n\
             BdsDxe: failed to load Boot0001 \"UEFI QEMU DVD-ROM QM00001 \": Time out\r\n",
            &["UEFI QEMU DVD-ROM QM00001"],
            &[("UEFI QEMU DVD-ROM QM00001", "Time out")],
        ),
        (
            "a failure with no status",
            "BdsDxe: failed to load Boot0002 \"x\"\r\n",
            &[],
            &[("x", "")],
        ),
        (
            "a long status with an escape",
            "BdsDxe: failed to load Boot0002 \"x\": Not \x1b[0mFound 0123456789012345678901234567890123456789\r\n",
            &[],
            &[("x", "Not Found 012345678901234567890123456789")],
        ),
        (
            "an escape inside the name",
            "BdsDxe: starting Boot0005 \"Windows \x1b[0mBoot Manager\" from HD(1)\r\n",
            &["Windows Boot Manager"],
            &[],
        ),
        (
            "the loading line is no start",
            "BdsDxe: loading Boot0002 \"x\" from y\r\n",
            &[],
            &[],
        ),
        ("no quotes", "BdsDxe: starting Boot0003\r\n", &[""], &[]),
        ("one quote", "BdsDxe: starting Boot0003 \"half\r\n", &[""], &[]),
        (
            "two starts",
            "BdsDxe: starting Boot0001 \"A\"\r\nBdsDxe: starting Boot0002 \"B\"\r\n",
            &["A", "B"],
            &[],
        ),
        (
            "not UTF-8",
            "BdsDxe: starting Boot0001 \"\u{fffd}\"\r\n",
            &["\u{fffd}"],
            &[],
        ),
        ("empty", "", &[], &[]),
    ];
    for (what, serial, starts, fails) in rows {
        assert_eq!(
            crate::serial::firmware_starts(serial.as_bytes()),
            *starts,
            "{what}"
        );
        let got: Vec<(String, String)> = crate::serial::firmware_lines(serial.as_bytes())
            .into_iter()
            .filter_map(|b| match b {
                crate::serial::Boot::Fail(n, s) => Some((n, s)),
                crate::serial::Boot::Start(_) => None,
            })
            .collect();
        let want: Vec<(String, String)> = fails
            .iter()
            .map(|(n, s)| (n.to_string(), s.to_string()))
            .collect();
        assert_eq!(got, want, "{what}");
    }
    assert_eq!(
        crate::serial::firmware_starts(b"BdsDxe: starting Boot0001 \"\xff\"\n"),
        ["\u{fffd}"]
    );
}
