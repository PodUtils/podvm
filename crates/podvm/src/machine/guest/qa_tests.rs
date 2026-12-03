//! The tests of the external QA of `0.2.0-beta.31` on the machine tier
//! (TODO/machine.md T-1954): the bytes of the output, the end of the
//! command, and a sealed bundle that does not unpack.

use super::init::{Console, Line};
use super::*;

/// TODO/machine.md T-1954 (PodUtils/podvm#537): stdout and stderr of a
/// guest are the bytes of the command. One rule for each payload: the
/// console that the tty of the guest gives, raw (as `podvm guest-signals`
/// leaves it) or cooked (one `\r` before each `\n`), with the exit marker
/// right after the last byte, cut into lines as the reader of the
/// emulator cuts it, gives the payload back, byte for byte; so does the
/// cooked port of stderr, cut at each place.
#[test]
fn the_output_of_a_guest_is_the_bytes_of_the_command() {
    let tty = |b: &[u8]| -> Vec<u8> {
        b.iter()
            .flat_map(|&c| if c == b'\n' { vec![b'\r', c] } else { vec![c] })
            .collect()
    };
    let payloads: &[&[u8]] = &[
        b"",
        b"abc",
        b"abc\n",
        b"\n",
        b"\n\n",
        b"a\n\nb",
        b"\xff\xfe bin\x00ary\n",
        b"\xe2\x82",
        b"abc\r",
        b"x\r\ny\n",
        b"\r\r\n",
    ];
    for (p, cooked) in payloads.iter().flat_map(|&p| [(p, true), (p, false)]) {
        let how = if cooked { "cooked" } else { "raw" };
        let mode = |b: &[u8]| if cooked { tty(b) } else { b.to_vec() };
        let mut console = mode(b"PODVM-READY-n1\n");
        console.extend(mode(p));
        console.extend(mode(b"PODVM-EXIT-n1 0 \n"));
        let mut c = Console::new("n1");
        let mut got = Vec::new();
        for line in console.split(|&b| b == b'\n') {
            let seen = c.line(line);
            got.extend(init::stdout_bytes(&seen));
            match seen {
                Line::Out(_) => {}
                Line::Exit(0, _) => break,
                Line::Ready if got.is_empty() => {}
                other => panic!("{how} {p:?}: {other:?}"),
            }
        }
        assert_eq!(got, p, "stdout of {p:?}, {how}");
        let port = tty(p);
        for cut in 0..=port.len() {
            let mut crlf = stderr::Crlf::default();
            let mut got = crlf.feed(&port[..cut]);
            got.extend(crlf.feed(&port[cut..]));
            got.extend(crlf.end());
            assert_eq!(got, p, "stderr of {p:?}, cut at {cut}");
        }
    }
}

/// TODO/machine.md T-1954 (PodUtils/podvm#539): when the command ends, the
/// init ends each process that it left, but itself and the two `cat`,
/// before it waits for the `cat`: a process left by the command held the
/// FIFOs, and the guest gave no exit code. ⛔ The loop is not run here: on
/// the host it would end each process of the user.
#[test]
fn the_init_ends_what_the_command_left_before_it_waits_for_the_output() {
    let s = init::script("n", &["true".into()], &[], "/", false, &[], None, None);
    let rc = s.find("rc=$?\n").expect("the code of the command");
    let reap = s.find("for p in /proc/[0-9]*;").expect("the loop");
    let wait = s.find("wait $o $e").expect("the wait for the cat");
    assert!(rc < reap && reap < wait, "{s}");
    let line = &s[reap..wait];
    for spared in [
        "[ \"$p\" = $$ ]",
        "[ \"$p\" = \"$o\" ]",
        "[ \"$p\" = \"$e\" ]",
    ] {
        assert!(line.contains(spared), "{spared}: {line}");
    }
    assert!(line.contains("kill -9 \"$p\""), "{line}");
}

/// TODO/machine.md T-1954 (PodUtils/podvm#538): a sealed bundle that does
/// not unpack in the guest ends the wait for the channel at once, and the
/// run with 125 and the reason that the guest wrote; it does not wait 120 s
/// and blame the transport.
#[test]
fn a_sealed_bundle_that_does_not_unpack_ends_the_run_at_once() {
    use super::channel::{FAILED, READY};
    let chan = || init::Chan {
        port: None,
        sealed: true,
    };
    let s = init::script(
        "n",
        &["true".into()],
        &[],
        "/",
        false,
        &[],
        None,
        Some(chan()),
    );
    let wait = format!("while [ ! -e {READY} ] && [ ! -e {FAILED} ] &&");
    assert!(s.contains(&wait), "{s}");
    let failed = s
        .find(&format!("[ -e {FAILED} ] && "))
        .expect("the check of the failure");
    let missing = s
        .find(&format!("[ -e {READY} ] ||"))
        .expect("the check of the bound");
    assert!(failed < missing, "{s}");
    let line = &s[failed..s[failed..].find('\n').map_or(s.len(), |n| failed + n)];
    assert!(line.contains("did not unpack in the guest"), "{line}");
    assert!(line.contains(&format!("cat '{FAILED}'")), "{line}");
    assert!(line.contains("PODVM-EXIT-n 125"), "{line}");
    let plain = init::Chan {
        port: Some(80),
        sealed: false,
    };
    let s = init::script(
        "n",
        &["true".into()],
        &[],
        "/",
        false,
        &[],
        None,
        Some(plain),
    );
    assert!(!s.contains(&format!("[ -e {FAILED} ] && ")), "{s}");
}
