//! TODO/machine.md T-2262: the signs of life of a boot ([`Life`]).

use super::tests::{MISS, NOT_FOUND};
use super::*;

/// TODO/machine.md T-2262: the rule of a stall and a slow boot. `kvm.yml`
/// run 48141799487 (QEMU 11.1.3 of podos, nested KVM) ended boots that
/// were alive and slow at 45 s; each real stall had one vCPU at 100 % and
/// no growth of the root disk. Each row: the signs of life at each second
/// from the start of the root disk at 2 s (the serial log of the row on
/// COM1 from 2 s, no mailbox), the time of a line of the agent (or none),
/// and the end: the sample, the start of the clock, the quiet time and the
/// hard bound. On `bf59da54` (no sign of life) each row with a slow boot
/// ends at 47 s; on `993ec989` the rows of run 48262945939 and of no line
/// never end.
#[test]
fn run_silence_tells_a_stall_from_a_slow_boot() {
    let b = SILENCE_KVM.as_secs();
    let hard = b * u64::from(HARD_FACTOR);
    const SPIN: Life = Life {
        disk_grew: false,
        vcpu_pinned: Some(true),
    };
    const GREW: Life = Life {
        disk_grew: true,
        vcpu_pinned: Some(true),
    };
    const RESTS: Life = Life {
        disk_grew: false,
        vcpu_pinned: Some(false),
    };
    const BLIND: Life = Life {
        disk_grew: false,
        vcpu_pinned: None,
    };
    type Row = (
        &'static str,
        &'static str,
        fn(u64) -> Life,
        Option<u64>,
        Option<(u64, u64, u64, bool)>,
    );
    let rows: &[Row] = &[
        (
            "the stall of run 48141799487: a vCPU at 100 %, no growth",
            MISS,
            |_| SPIN,
            None,
            Some((2 + b, 2, b, false)),
        ),
        (
            "a slow boot that grows its root disk each 5 s, the agent at 58 s",
            MISS,
            |t| if t % 5 == 0 { GREW } else { SPIN },
            Some(58),
            None,
        ),
        (
            "a slow boot whose vCPUs do not spin, the agent at 60 s",
            MISS,
            |_| RESTS,
            Some(60),
            None,
        ),
        (
            "alive to 30 s, then a vCPU at 100 % and no growth",
            MISS,
            |t| if t <= 30 { GREW } else { SPIN },
            None,
            Some((30 + b, 2, b, false)),
        ),
        (
            "alive all the time with no agent: the hard bound ends it",
            MISS,
            |_| RESTS,
            None,
            Some((2 + hard, 2, 0, true)),
        ),
        (
            "one sign of life a second before the bound gives one more bound",
            MISS,
            |t| {
                if t == 1 + SILENCE_KVM.as_secs() {
                    GREW
                } else {
                    SPIN
                }
            },
            None,
            Some((1 + 2 * b, 2, b, false)),
        ),
        (
            "no sample of the vCPUs: the bound, as before the sample",
            MISS,
            |_| BLIND,
            None,
            Some((2 + b, 2, b, false)),
        ),
        (
            "signs of life in the firmware, before the start of the boot option, are no sign",
            MISS,
            |t| if t < 2 { RESTS } else { SPIN },
            None,
            Some((2 + b, 2, b, false)),
        ),
        (
            "run 48262945939, vCPUs that rest: no sign of life counts",
            NOT_FOUND,
            |_| RESTS,
            None,
            Some((2 + b, 2, b, false)),
        ),
        (
            "run 48262945939, a root disk that grows: no sign of life counts",
            NOT_FOUND,
            |_| GREW,
            None,
            Some((2 + b, 2, b, false)),
        ),
        (
            "no line of the firmware, vCPUs that rest: the hard bound from the spawn",
            "",
            |_| RESTS,
            None,
            Some((hard, 0, 0, true)),
        ),
        (
            "no line of the firmware, a vCPU at 100 %: the bound from the spawn",
            "",
            |_| SPIN,
            None,
            Some((b, 0, b, false)),
        ),
    ];
    for (what, from_2, life, agent, want) in rows {
        let good = format!("{from_2}12:00:01.50 wqagent start\r\n");
        let mut watch = Watch::Firmware;
        let mut got = None;
        for t in 0..=hard + 10 {
            let serial = match (t, agent) {
                (0..=1, _) => "",
                (_, Some(a)) if t >= *a => good.as_str(),
                _ => *from_2,
            };
            match silence_step(
                watch.clone(),
                Duration::from_secs(t),
                serial.as_bytes(),
                false,
                life(t),
                SILENCE_KVM,
            ) {
                Ok(w) => watch = w,
                Err(s) => {
                    got = Some((t, s.started.as_secs(), s.quiet.as_secs(), s.hard));
                    break;
                }
            }
        }
        assert_eq!(got, *want, "{what}");
    }
    assert!(!Life::default().alive());
    assert!(!BLIND.alive() && !SPIN.alive() && GREW.alive() && RESTS.alive());
}

/// TODO/machine.md T-2262: a vCPU that spins, from two samples of the
/// threads of the emulator (`qemu-sample.txt`).
#[test]
fn run_silence_pinned_reads_the_ticks_of_the_vcpus() {
    let t = |tid: i64, name: &str, ticks: u64| (tid, name.to_string(), ticks);
    let two = Duration::from_secs(2);
    type Row = (&'static str, Vec<Ticks>, Vec<Ticks>, Duration, Option<bool>);
    let rows: Vec<Row> = vec![
        (
            "run 48141799487: CPU 0/KVM +200 ticks in 2 s",
            vec![
                t(8570, "qemu-system-x86", 34),
                t(8574, "CPU 0/KVM", 4768),
                t(8575, "CPU 1/KVM", 2),
            ],
            vec![
                t(8570, "qemu-system-x86", 34),
                t(8574, "CPU 0/KVM", 4968),
                t(8575, "CPU 1/KVM", 2),
            ],
            two,
            Some(true),
        ),
        (
            "both vCPUs mostly idle",
            vec![t(1, "CPU 0/KVM", 10), t(2, "CPU 1/KVM", 10)],
            vec![t(1, "CPU 0/KVM", 60), t(2, "CPU 1/KVM", 13)],
            two,
            Some(false),
        ),
        (
            "79 % is no pin",
            vec![t(1, "CPU 0/KVM", 0)],
            vec![t(1, "CPU 0/KVM", 158)],
            two,
            Some(false),
        ),
        (
            "80 % is a pin",
            vec![t(1, "CPU 0/TCG", 0)],
            vec![t(1, "CPU 0/TCG", 160)],
            two,
            Some(true),
        ),
        (
            "the main loop at 100 % is no vCPU",
            vec![t(1, "qemu-system-x86", 0), t(2, "CPU 0/KVM", 0)],
            vec![t(1, "qemu-system-x86", 200), t(2, "CPU 0/KVM", 0)],
            two,
            Some(false),
        ),
        (
            "no vCPU thread",
            vec![t(1, "call_rcu", 0)],
            vec![t(1, "call_rcu", 200)],
            two,
            None,
        ),
        (
            "a vCPU in one sample only",
            vec![],
            vec![t(1, "CPU 0/KVM", 200)],
            two,
            None,
        ),
        (
            "a thread id that another name took",
            vec![t(1, "worker", 0)],
            vec![t(1, "CPU 0/KVM", 200)],
            two,
            None,
        ),
        (
            "a span shorter than a second",
            vec![t(1, "CPU 0/KVM", 0)],
            vec![t(1, "CPU 0/KVM", 50)],
            Duration::from_millis(500),
            None,
        ),
        (
            "ticks that go back",
            vec![t(1, "CPU 0/KVM", 500)],
            vec![t(1, "CPU 0/KVM", 10)],
            two,
            Some(false),
        ),
        (
            "the largest count",
            vec![t(1, "CPU 0/KVM", 0)],
            vec![t(1, "CPU 0/KVM", u64::MAX)],
            Duration::MAX,
            Some(false),
        ),
    ];
    for (what, before, after, span, want) in rows {
        assert_eq!(pinned(&before, &after, span, USER_HZ), want, "{what}");
    }
    assert_eq!(
        pinned(&[t(1, "CPU 0/KVM", 0)], &[t(1, "CPU 0/KVM", 9)], two, 0),
        None
    );
}
