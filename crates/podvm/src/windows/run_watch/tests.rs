use super::*;
use std::sync::mpsc;

/// What a stand-in run does.
#[derive(Clone, Copy, Debug)]
enum Does {
    /// It ends by itself with an outcome, before the bound.
    Ends,
    /// It ends with an outcome at the first QMP `quit` (the agent answered
    /// in the time of the stop).
    AnswersAtQuit,
    /// It ends with a failure at the first QMP `quit`.
    FailsAtQuit,
    /// It ignores `quit`, and ends with a failure at the kill.
    FailsAtKill,
    /// It never ends while the host lives: a child that a SIGKILL did not
    /// end (the module note).
    Never,
}

/// A host that sends each `quit` and kill to the run, and counts them.
struct Stand {
    to_run: Option<mpsc::Sender<&'static str>>,
    looks: u32,
    quits: u32,
    kills: u32,
    before: u32,
}

impl Host for Stand {
    fn look(&mut self) -> (Vec<u8>, bool, Life) {
        self.looks += 1;
        let serial = b"BdsDxe: starting Boot0001 \"UEFI QEMU NVMe Ctrl wqroot 1\" from x\r\n";
        let spin = Life {
            disk_grew: false,
            vcpu_pinned: Some(true),
        };
        (serial.to_vec(), false, spin)
    }
    fn before_stop(&mut self) {
        self.before += 1;
    }
    fn quit(&mut self) {
        self.quits += 1;
        if let Some(t) = &self.to_run {
            let _ = t.send("quit");
        }
    }
    fn kill(&mut self) {
        self.kills += 1;
        if let Some(t) = &self.to_run {
            let _ = t.send("kill");
        }
    }
    fn stall(&mut self, silence: Silence, left: bool) -> Stall {
        Stall {
            silence,
            sign: false,
            growth: 0,
            more: String::new(),
            left,
        }
    }
}

fn outcome() -> Outcome {
    Outcome {
        code: 0,
        token: "t".to_string(),
        stdout: Vec::new(),
        stderr: Vec::new(),
    }
}

fn failure() -> Run {
    Err(podvm_windows::Timeout {
        after: Duration::from_secs(1),
        stop: podvm_windows::Stop::Confirmed { pid: 1 },
    }
    .failure())
}

/// TODO/machine.md T-2262: the end of a stopped boot, one row for each
/// way that the run ends. In the seam of `kvm.yml` run 48141799487 podvm
/// waited to the outer bound; on `bf59da54` the wait for the run after
/// the kill had no bound, and the row "never" hangs there (the old
/// `join` in a scope). Each row: what the run does, the end (`Run`,
/// `Late`, or `Silent` with `left`), and the count of kills.
#[test]
fn run_watch_ends_a_stopped_boot_within_its_bounds() {
    #[derive(Debug, PartialEq)]
    enum End {
        Run(bool),
        Late,
        Silent { left: bool },
    }
    let pace = Pace {
        every: Duration::from_millis(5),
        // Long enough for a loaded host to schedule a run that ends at
        // once; a row that waits for them takes about 2 s.
        quit_for: Duration::from_secs(1),
        join_for: Duration::from_secs(1),
    };
    let bound = Duration::from_millis(80);
    let rows: &[(&str, Does, End, u32)] = &[
        ("the run ends by itself", Does::Ends, End::Run(true), 0),
        (
            "the agent answers in the time of the stop",
            Does::AnswersAtQuit,
            End::Late,
            0,
        ),
        (
            "the emulator quits, the run fails",
            Does::FailsAtQuit,
            End::Silent { left: false },
            0,
        ),
        (
            "the emulator ignores quit and ends at the kill",
            Does::FailsAtKill,
            End::Silent { left: false },
            1,
        ),
        (
            "the run never ends: the watch goes on after the bound",
            Does::Never,
            End::Silent { left: true },
            1,
        ),
    ];
    for (what, does, want, kills) in rows {
        let (tx, rx) = mpsc::channel::<&'static str>();
        let does = *does;
        let run = std::thread::spawn(move || -> Run {
            if let Does::Ends = does {
                return Ok(outcome());
            }
            while let Ok(m) = rx.recv() {
                match (does, m) {
                    (Does::AnswersAtQuit, "quit") => return Ok(outcome()),
                    (Does::FailsAtQuit, "quit") | (Does::FailsAtKill, "kill") => return failure(),
                    _ => {}
                }
            }
            failure()
        });
        if let Does::Ends = does {
            while !run.is_finished() {
                std::thread::sleep(Duration::from_millis(1));
            }
        }
        let host = Stand {
            to_run: Some(tx),
            looks: 0,
            quits: 0,
            kills: 0,
            before: 0,
        };
        let t = Instant::now();
        // Not a scope: a watch that hangs (the old code) fails the row and
        // does not hang the test.
        let (tx_end, rx_end) = mpsc::channel();
        let what_ = what.to_string();
        std::thread::spawn(move || {
            let mut host = host;
            let end = match watch(&mut host, run, bound, pace) {
                Ended::Run(r) => End::Run(r.is_ok()),
                Ended::Late(_, _) => End::Late,
                Ended::Silent(s) => {
                    assert_eq!(s.silence.boot, "UEFI QEMU NVMe Ctrl wqroot 1", "{what_}");
                    End::Silent { left: s.left }
                }
            };
            let _ = tx_end.send((end, host));
        });
        let (got, mut host) = rx_end
            .recv_timeout(Duration::from_secs(20))
            .unwrap_or_else(|_| panic!("{what}: no end within 20 s"));
        assert_eq!(got, *want, "{what}");
        // The watch keeps to its bounds: the bound, the quits and the join.
        assert!(
            t.elapsed() < Duration::from_secs(5),
            "{what}: {:?}",
            t.elapsed()
        );
        assert_eq!(host.kills, *kills, "{what}");
        let stopped = !matches!(does, Does::Ends);
        assert_eq!(host.before, u32::from(stopped), "{what}");
        assert_eq!(host.quits > 0, stopped, "{what}");
        // The sender goes: a run that stays ends now.
        host.to_run = None;
    }
}
