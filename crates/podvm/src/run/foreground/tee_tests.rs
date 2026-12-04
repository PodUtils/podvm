//! TODO/enter.md T-1700. The stdout tee of a foreground run delivers
//! each byte that the payload wrote before the restore.

use super::tee::*;

/// The bytes that the drain reads from the target pipe until EOF.
fn drain(reader: i64) -> usize {
    let mut buf = [0u8; 65536];
    let mut total = 0usize;
    loop {
        match podvm_probe::sys::read(reader, &mut buf) {
            Ok(0) => return total,
            Ok(n) => total += n as usize,
            Err(e) if e == podvm_probe::sys::EINTR => continue,
            Err(e) => panic!("read of the target pipe: {} ({})", e.name(), e.0),
        }
    }
}

/// The restore must not close the saved descriptor while the pump has
/// bytes to write to it.
///
/// The target is a pipe whose reader starts 200 ms late. The test writes
/// more than the target pipe and one read of the pump hold, so at the
/// restore the pump is blocked in a write and more bytes wait in the tee
/// pipe. A restore that closes the saved descriptor before the join makes
/// the next write of the pump fail with EBADF, and the drain counts fewer
/// bytes than the test wrote. This is the lost output of T-1700.
#[test]
fn untee_delivers_every_byte_before_the_saved_descriptor_closes() {
    let dir = std::env::temp_dir().join(format!("podvm-tee-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let log = dir.join("log");

    let mut target = [0i32; 2];
    podvm_probe::sys::pipe2(&mut target, podvm_probe::sys::O_CLOEXEC).unwrap();
    let (reader, writer) = (i64::from(target[0]), i64::from(target[1]));
    let drainer = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_millis(200));
        drain(reader)
    });

    let tee = tee_fd_to(writer, &log).unwrap();
    const LEN: usize = 160 * 1024;
    let bytes = vec![b'x'; LEN];
    let mut sent = 0usize;
    while sent < LEN {
        match podvm_probe::sys::write(writer, &bytes[sent..]) {
            Ok(n) => sent += n as usize,
            Err(e) if e == podvm_probe::sys::EINTR => continue,
            Err(e) => panic!("write into the tee: {} ({})", e.name(), e.0),
        }
    }
    untee(tee);
    // `writer` holds the target pipe again: its close is the EOF of the
    // drain.
    let _ = podvm_probe::sys::close(writer);
    let got = drainer.join().unwrap();
    let _ = podvm_probe::sys::close(reader);
    let logged = std::fs::metadata(&log).map(|m| m.len()).unwrap_or(0);
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(got, LEN, "the target got {got} of {LEN} bytes");
    assert_eq!(logged as usize, LEN, "the log got {logged} of {LEN} bytes");
}

/// TODO/supervise.md T-1806: two tees, as a run takes them for stdout and
/// stderr, write into one log in the order of the writes, and a stream
/// that only the second tee carries still reaches the log. A write of each
/// stream 5 ms after the one before stands for a payload's lines; writes of
/// two pipes that are microseconds apart have no order that two pumps can
/// keep, as in docker.
#[test]
fn foreground_log_keeps_both_streams_in_write_order() {
    let dir = std::env::temp_dir().join(format!("podvm-tee2-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let log = dir.join("log");
    let pipe = || {
        let mut p = [0i32; 2];
        podvm_probe::sys::pipe2(&mut p, podvm_probe::sys::O_CLOEXEC).unwrap();
        (i64::from(p[0]), i64::from(p[1]))
    };
    let ((out_r, out_w), (err_r, err_w)) = (pipe(), pipe());
    let drains = [out_r, err_r].map(|r| std::thread::spawn(move || drain(r)));
    let tees = [
        tee_fd_to(out_w, &log).unwrap(),
        tee_fd_to(err_w, &log).unwrap(),
    ];
    for (fd, line) in [
        (out_w, "O1\n"),
        (err_w, "E1\n"),
        (out_w, "O2\n"),
        (err_w, "E2\n"),
    ] {
        podvm_probe::sys::write(fd, line.as_bytes()).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    for tee in tees.into_iter().rev() {
        untee(tee);
    }
    for fd in [out_w, err_w] {
        let _ = podvm_probe::sys::close(fd);
    }
    let got: Vec<usize> = drains.into_iter().map(|d| d.join().unwrap()).collect();
    for fd in [out_r, err_r] {
        let _ = podvm_probe::sys::close(fd);
    }
    let text = std::fs::read_to_string(&log).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(
        text, "O1\nE1\nO2\nE2\n",
        "the log is not in the order of the writes"
    );
    assert_eq!(got, [6, 6], "each terminal stream keeps its own lines");
}

/// TODO/cli.md T-2087 (OR-B40-20): which two descriptors of podvm are one
/// destination, so that one pipe carries both streams. A row whose answer
/// needs `kcmp` is checked only where the kernel has it.
#[test]
fn two_descriptors_are_one_destination_only_where_they_write_to_one_place() {
    let dir = std::env::temp_dir().join(format!("podvm-dest-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let raw = |f: std::fs::File| std::os::fd::IntoRawFd::into_raw_fd(f) as i64;
    let pipe = || {
        let mut p = [0i32; 2];
        podvm_probe::sys::pipe2(&mut p, podvm_probe::sys::O_CLOEXEC).unwrap();
        (i64::from(p[0]), i64::from(p[1]))
    };
    let dup = |fd| podvm_probe::sys::dup_cloexec(fd).unwrap();
    let file = dir.join("f");
    let open = || raw(std::fs::File::create(&file).unwrap());
    let null = || {
        raw(std::fs::File::options()
            .write(true)
            .open("/dev/null")
            .unwrap())
    };
    let me = podvm_probe::sys::getpid() as u64;
    // SAFETY: kcmp of a descriptor with itself reads no memory.
    let kcmp = unsafe { podvm_probe::sys::sys(podvm_probe::sys::SYS_KCMP, [me, me, 0, 0, 0, 0]) };
    let has_kcmp = kcmp.is_ok();
    let ((_, p1), (_, p2), f1, f2, n1, n2) = (pipe(), pipe(), open(), open(), null(), null());
    #[rustfmt::skip]
    let rows: Vec<(&str, i64, i64, bool, bool)> = vec![
        ("a pipe and its copy (2>&1 into a pipe)", p1, dup(p1), true, false),
        ("two pipes", p1, p2, false, false),
        ("/dev/null opened twice (a device has no offset)", n1, n2, true, false),
        ("a file and its copy (>f 2>&1)", f1, dup(f1), true, true),
        ("one file opened twice (>f 2>f)", f1, f2, false, false),
        ("a file and a pipe", f1, p1, false, false),
        ("a descriptor that is not open", p1, 999_999, false, false),
    ];
    for (why, a, b, want, needs_kcmp) in rows {
        if needs_kcmp && !has_kcmp {
            continue;
        }
        assert_eq!(one_destination(a, b), want, "{why}");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// TODO/cli.md T-2087 (OR-B40-20): where stdout and stderr are one
/// destination, one pipe carries both, and the log keeps the order of
/// writes that are microseconds apart, which two pumps cannot keep.
#[test]
fn one_destination_keeps_the_order_of_the_writes_in_the_log() {
    let dir = std::env::temp_dir().join(format!("podvm-tee1-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let log = dir.join("log");
    let mut p = [0i32; 2];
    podvm_probe::sys::pipe2(&mut p, podvm_probe::sys::O_CLOEXEC).unwrap();
    let (r, out_w) = (i64::from(p[0]), i64::from(p[1]));
    let err_w = podvm_probe::sys::dup_cloexec(out_w).unwrap();
    assert!(one_destination(out_w, err_w));
    let drained = std::thread::spawn(move || drain(r));
    let tees = [
        tee_fd_to(out_w, &log).unwrap(),
        alias_fd(err_w, out_w).unwrap(),
    ];
    let mut want = String::new();
    for i in 0..200 {
        let (fd, line) = if i % 2 == 0 {
            (out_w, format!("O{i}\n"))
        } else {
            (err_w, format!("E{i}\n"))
        };
        podvm_probe::sys::write(fd, line.as_bytes()).unwrap();
        want.push_str(&line);
    }
    for tee in tees.into_iter().rev() {
        untee(tee);
    }
    for fd in [out_w, err_w] {
        let _ = podvm_probe::sys::close(fd);
    }
    let got = drained.join().unwrap();
    let _ = podvm_probe::sys::close(r);
    let text = std::fs::read_to_string(&log).unwrap();
    let _ = std::fs::remove_dir_all(&dir);
    assert_eq!(text, want, "the log is not in the order of the writes");
    assert_eq!(got, want.len(), "the destination got each byte once");
}
