//! TODO/machine.md T-2114 (PodUtils/podrunner#364): `RootDiskBytes` and
//! `RootDiskLimitBytes` of `inspect` of the incus tier, against a stand-in
//! of the REST socket of incusd.

use std::io::Write;
use std::os::unix::net::UnixListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};

use super::inspect::{fields, usage_by_status};

/// (case, status of the instance, answer of `GET .../state` (status and
/// body), RootDiskBytes, RootDiskLimitBytes, a word of the reason)
type Row = (
    &'static str,
    &'static str,
    (u16, Value),
    &'static str,
    &'static str,
    Option<&'static str>,
);

fn state(disk: Value) -> (u16, Value) {
    (
        200,
        json!({"type": "sync", "metadata": {"status": "Running", "status_code": 103,
               "disk": disk, "memory": {"usage_peak": 1000}, "cpu": {"usage": 2000000000}}}),
    )
}

/// One rule for each answer: a value is the number that incusd gives in a
/// `root` entry of the state of a running instance; each other answer is a
/// dash with its reason, and a stopped instance asks incusd for no state.
#[test]
fn the_root_disk_of_a_running_instance_comes_from_its_state() {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    let rows: Vec<Row> = vec![
        (
            "running, a root entry with a quota",
            "Running",
            state(json!({"root": {"usage": 50319360, "total": 536870912}})),
            "50319360",
            "536870912",
            None,
        ),
        (
            "running, a root entry with no quota",
            "Running",
            state(json!({"root": {"usage": 151552, "total": 0}})),
            "151552",
            "-",
            Some("no quota"),
        ),
        (
            "running, a zero is a value",
            "Running",
            state(json!({"root": {"usage": 0, "total": 1048576}})),
            "0",
            "1048576",
            None,
        ),
        (
            "running, no root entry (a pool of the driver dir)",
            "Running",
            state(json!({})),
            "-",
            "-",
            Some("no disk `root`"),
        ),
        (
            "running, a null disk",
            "Running",
            state(Value::Null),
            "-",
            "-",
            Some("no disk `root`"),
        ),
        (
            "running, a root entry with no usage key",
            "Running",
            state(json!({"root": {"total": 0}})),
            "0",
            "-",
            Some("no quota"),
        ),
        (
            "running, a negative usage",
            "Running",
            state(json!({"root": {"usage": -1, "total": 0}})),
            "-",
            "-",
            Some("disk.root.usage -1"),
        ),
        (
            "running, an error answer",
            "Running",
            (
                500,
                json!({"type": "error", "error_code": 500, "error": "pool gone"}),
            ),
            "-",
            "-",
            Some("pool gone"),
        ),
        (
            "stopped",
            "Stopped",
            state(json!({"root": {"usage": 7, "total": 8}})),
            "-",
            "-",
            Some("not running"),
        ),
    ];
    for (case, status, answer, bytes, limit, word) in rows {
        let dir = crate::test_socket::SocketDir::new("t2114");
        let socket = dir.join("incus.sock");
        let listener = UnixListener::bind(&socket).unwrap();
        listener.set_nonblocking(true).unwrap();
        let stop = Arc::new(AtomicBool::new(false));
        let done = Arc::clone(&stop);
        let server = std::thread::spawn(move || {
            let mut paths = Vec::new();
            while !done.load(Ordering::Acquire) {
                let (mut s, _) = match listener.accept() {
                    Ok(conn) => conn,
                    Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                        std::thread::sleep(Duration::from_millis(2));
                        continue;
                    }
                    Err(e) => panic!("{case}: {e}"),
                };
                s.set_nonblocking(false).unwrap();
                s.set_read_timeout(Some(Duration::from_secs(1))).unwrap();
                let (_, method, path, _) = super::tests::read_request_head(&mut s);
                let (code, body) = match path.as_str() {
                    "/1.0/instances/worker/state" => answer.clone(),
                    // The OOM kills: an incusd with no metrics.
                    _ => (
                        404,
                        json!({"type": "error", "error_code": 404, "error": "not found"}),
                    ),
                };
                paths.push(format!("{method} {path}"));
                let body = body.to_string();
                write!(
                    s,
                    "HTTP/1.1 {code} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                )
                .unwrap();
            }
            paths
        });
        let mut settings = pod_incus::Settings::new(&socket);
        settings.answer_timeout = Some(Duration::from_secs(2));
        let c = pod_incus::Client::new(settings);
        let i: pod_incus::Instance = serde_json::from_value(json!({
            "name": "worker", "status": status, "created_at": "2026-12-03T00:00:00Z",
            "last_used_at": "2026-12-03T00:00:01Z", "config": {}
        }))
        .unwrap();
        let (u, why) = rt.block_on(usage_by_status(&c, &i));
        stop.store(true, Ordering::Release);
        let paths = server.join().unwrap();
        let f = fields(&i, "-", &[], &u);
        let get = |k: &str| f.iter().find(|(n, _)| *n == k).map(|(_, v)| v.clone());
        assert_eq!(get("RootDiskBytes").as_deref(), Some(bytes), "{case}");
        assert_eq!(get("RootDiskLimitBytes").as_deref(), Some(limit), "{case}");
        let doc = super::inspect::json(&i, "-", &[], &u);
        let null_or = |v: &str| -> Value { v.parse::<i64>().map_or(Value::Null, Value::from) };
        assert_eq!(doc["RootDiskBytes"], null_or(bytes), "{case}");
        assert_eq!(doc["RootDiskLimitBytes"], null_or(limit), "{case}");
        match word {
            Some(w) => assert!(why.iter().any(|l| l.contains(w)), "{case}: {why:?}"),
            None => assert!(why.is_empty(), "{case}: {why:?}"),
        }
        let asked_state = paths.iter().any(|p| p.ends_with("/state"));
        assert_eq!(asked_state, status == "Running", "{case}: {paths:?}");
    }
}
