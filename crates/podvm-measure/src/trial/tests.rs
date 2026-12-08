//! The negative table of PodUtils/podvm#730 from podvm's call: real
//! evidence of a run, then each forged copy of it. A forged summary exits
//! 1 with its own kind of refusal, the control exits 0, and a step that
//! cannot run exits 2.

use super::*;
use pod_trial::evidence::{self, Files};
use pod_trial::record::{Command, Trial, COMMANDS, TRIALS};
use std::path::PathBuf;

/// A new root directory under the temporary directory. `create_dir` fails
/// on a name that is there, so two tests (or two hosts with one PID) never
/// share one: the loop takes the next name.
fn temp_root(tag: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    loop {
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "podvm-trial-{tag}-{}-{nanos}-{n}",
            std::process::id()
        ));
        match std::fs::create_dir(&dir) {
            Ok(()) => return dir,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => panic!("{}: {e}", dir.display()),
        }
    }
}

/// The manifest of the tests: a native case and a rung case of one oracle
/// group, and a case that the test does not run. `rung` is the trial
/// command of the rung case.
fn manifest(name: &str, rung: &str) -> Vec<u8> {
    let work = "echo metric ops 10; echo checksum 45";
    serde_json::to_vec_pretty(&serde_json::json!({
        "schema": "pod-trial.manifest.v1",
        "name": name,
        "runs": 2,
        "timeout_ms": 10000,
        "work": "ops",
        "failure_markers": ["FAIL"],
        "cases": [
            {"id": "native", "argv": ["/bin/sh", "-c", work], "oracle": "sum"},
            {"id": "rung", "argv": ["/bin/sh", "-c", rung], "oracle": "sum"},
            {"id": "machine", "status": "unavailable", "reason": "the test starts no guest"}
        ]
    }))
    .unwrap()
}

fn write(path: &Path, bytes: &[u8]) {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(path, bytes).unwrap();
}

/// A new directory under `root`.
fn new_dir(root: &Path, tag: &str) -> PathBuf {
    use std::sync::atomic::{AtomicU32, Ordering};
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = root.join(format!("{tag}-{}", NEXT.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir(&dir).unwrap();
    dir
}

/// Write `files` into a new directory under `root`.
fn put_dir(root: &Path, files: &Files) -> PathBuf {
    let dir = new_dir(root, "forged");
    for (name, bytes) in files {
        write(&dir.join(name), bytes);
    }
    dir
}

fn put_lines<T: serde::Serialize>(files: &mut Files, name: &str, records: &[T]) {
    let mut out = Vec::new();
    for r in records {
        out.extend(serde_json::to_vec(r).unwrap());
        out.push(b'\n');
    }
    files.insert(name.into(), out);
}

fn trials(files: &Files) -> Vec<Trial> {
    evidence::lines(&files[TRIALS]).unwrap()
}

fn commands(files: &Files) -> Vec<Command> {
    evidence::lines(&files[COMMANDS]).unwrap()
}

fn summary(files: &Files) -> pod_trial::Summary {
    serde_json::from_slice(&files[SUMMARY]).unwrap()
}

/// A forger's seal: the summary names the SHA-256 of each file again.
fn reseal(files: &mut Files, s: &mut pod_trial::Summary) {
    s.files = files
        .iter()
        .filter(|(n, _)| n.as_str() != SUMMARY)
        .map(|(n, b)| (n.clone(), pod_trial::sha256_hex(b)))
        .collect();
    files.insert(SUMMARY.into(), evidence::summary_bytes(s));
}

/// A forger's summary: the cells of the forged trials, then the seal.
fn recount(manifest: &[u8], files: &mut Files) {
    let m = Manifest::parse(manifest).unwrap();
    let mut s = summary(files);
    s.cells = pod_trial::summary::cells(&m, &trials(files));
    reseal(files, &mut s);
}

/// Run `manifest` with podvm's call, and read the evidence back.
fn ran(root: &Path, manifest: &[u8], tag: &str) -> (PathBuf, Files) {
    let at = new_dir(root, tag);
    let path = at.join("manifest.json");
    write(&path, manifest);
    let out = at.join("evidence");
    let (lines, rc) = run_dir(&path, &out);
    assert!(rc <= EXIT_MISMATCH, "the run did not run: {lines:?}");
    (path, evidence::load(&out).unwrap())
}

/// One row: the name, the manifest file and the evidence directory of the
/// check, the exit code, and a text of a line of the output.
struct Row {
    name: &'static str,
    manifest: PathBuf,
    dir: PathBuf,
    exit: u8,
    word: String,
}

#[test]
fn each_forged_summary_exits_1_and_the_control_exits_0() {
    let root = temp_root("table");
    let m = manifest("the cost of a rung", "echo metric ops 10; echo checksum 45");
    let (m_path, good) = ran(&root, &m, "control");

    // The rung case fails in its second run only: a marker file marks the
    // first run.
    let flag = new_dir(&root, "flag").join("once");
    let flaky = format!(
        "if [ -e '{0}' ]; then exit 3; fi; : > '{0}'; echo metric ops 10; echo checksum 45",
        flag.display()
    );
    let fm = manifest("the cost of a flaky rung", &flaky);
    let (fm_path, failed) = ran(&root, &fm, "flaky");

    let refused = |kind: &str| format!("refused: {kind}:");
    let mut rows = Vec::new();
    let mut row = |name, manifest: &Path, dir, exit, word: String| {
        rows.push(Row {
            name,
            manifest: manifest.to_path_buf(),
            dir,
            exit,
            word,
        });
    };

    row(
        "the control",
        &m_path,
        put_dir(&root, &good),
        EXIT_OK,
        "summary sha256 ".into(),
    );
    row(
        "an honest failed trial",
        &fm_path,
        put_dir(&root, &failed),
        EXIT_MISMATCH,
        "cell rung failed 1/2".into(),
    );

    // H1: a failed trial hidden by a lower n and n_ok.
    let mut f = failed.clone();
    let mut s = summary(&f);
    let cell = s.cells.iter_mut().find(|c| c.case == "rung").unwrap();
    (cell.status, cell.reason, cell.n, cell.n_ok) = (Status::Measured, None, 1, 1);
    reseal(&mut f, &mut s);
    row(
        "H1 a failed trial hidden by n_ok",
        &fm_path,
        put_dir(&root, &f),
        EXIT_MISMATCH,
        refused("Cell"),
    );

    // H2: a metric changed in the raw record and in the summary together.
    let mut f = good.clone();
    let mut t = trials(&f);
    t[0].metrics.insert("ops".into(), 5000.0);
    put_lines(&mut f, TRIALS, &t);
    recount(&m, &mut f);
    row(
        "H2 a metric changed in the record and the summary",
        &m_path,
        put_dir(&root, &f),
        EXIT_MISMATCH,
        refused("Metrics"),
    );

    // H3: a recorded argv that is not the argv of the manifest.
    let mut f = good.clone();
    let (mut t, mut c) = (trials(&f), commands(&f));
    for t in t.iter_mut().filter(|t| t.case == "rung") {
        t.argv.push("--fast".into());
        if let Some(step) = t.trial.as_mut() {
            step.argv.push("--fast".into());
        }
    }
    c.iter_mut()
        .filter(|c| c.case == "rung")
        .for_each(|c| c.argv.push("--fast".into()));
    put_lines(&mut f, TRIALS, &t);
    put_lines(&mut f, COMMANDS, &c);
    let mut s = summary(&f);
    reseal(&mut f, &mut s);
    row(
        "H3 a recorded argv of another command",
        &m_path,
        put_dir(&root, &f),
        EXIT_MISMATCH,
        refused("Argv"),
    );

    // H4: the same evidence against another manifest.
    let other = new_dir(&root, "other").join("manifest.json");
    write(
        &other,
        &manifest(
            "another measurement",
            "echo metric ops 10; echo checksum 45",
        ),
    );
    row(
        "H4 the evidence of another manifest",
        &other,
        put_dir(&root, &good),
        EXIT_MISMATCH,
        refused("ManifestDigest"),
    );

    // A stored output changed after the run, and the digests sealed again.
    let mut f = good.clone();
    let out = f
        .keys()
        .find(|k| k.starts_with("out/") && k.ends_with(".stdout"))
        .unwrap()
        .clone();
    f.insert(out, b"metric ops 999\nchecksum 45\n".to_vec());
    let mut s = summary(&f);
    reseal(&mut f, &mut s);
    row(
        "a stored output changed",
        &m_path,
        put_dir(&root, &f),
        EXIT_MISMATCH,
        refused("Output"),
    );

    // A failure marker in a stored output, each trial marked ok again.
    let mut f = good.clone();
    let mut t = trials(&f);
    let file = t[1].stdout.file.clone();
    let text = b"FAIL: no result\nmetric ops 10\nchecksum 45\n".to_vec();
    (t[1].stdout.sha256, t[1].stdout.bytes) = (pod_trial::sha256_hex(&text), text.len() as u64);
    f.insert(file, text);
    put_lines(&mut f, TRIALS, &t);
    recount(&m, &mut f);
    row(
        "a failure marker with exit 0",
        &m_path,
        put_dir(&root, &f),
        EXIT_MISMATCH,
        refused("Judgement"),
    );

    // The binding of the files.
    let mut f = good.clone();
    f.insert("out/extra".into(), b"x".to_vec());
    row(
        "a file that the summary does not name",
        &m_path,
        put_dir(&root, &f),
        EXIT_MISMATCH,
        refused("ExtraFile"),
    );
    let mut f = good.clone();
    let mut t = trials(&f);
    t[1].metrics.insert("ops".into(), 1.0);
    put_lines(&mut f, TRIALS, &t);
    row(
        "a raw file changed with no new seal",
        &m_path,
        put_dir(&root, &f),
        EXIT_MISMATCH,
        refused("FileDigest"),
    );

    // A step that cannot run is not a refusal.
    let gone = new_dir(&root, "gone");
    row(
        "no manifest",
        &gone.join("manifest.json"),
        put_dir(&root, &good),
        EXIT_CANNOT_RUN,
        "podvm-trial: ".into(),
    );
    row(
        "no evidence",
        &m_path,
        gone.join("evidence"),
        EXIT_CANNOT_RUN,
        "podvm-trial: ".into(),
    );
    let bad = gone.join("bad.json");
    write(&bad, b"{\"schema\": 1");
    row(
        "a manifest that is not JSON",
        &bad,
        put_dir(&root, &good),
        EXIT_CANNOT_RUN,
        "podvm-trial: ".into(),
    );

    assert_eq!(rows.len(), 13);
    let mut wrong = Vec::new();
    for row in &rows {
        let (lines, rc) = check_dir(&row.manifest, &row.dir);
        if rc != row.exit || !lines.iter().any(|l| l.contains(&row.word)) {
            wrong.push(format!(
                "{}: exit {rc} (want {}), no {:?} in {lines:#?}",
                row.name, row.exit, row.word
            ));
        }
    }
    let _ = std::fs::remove_dir_all(&root);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn a_run_into_a_directory_that_is_not_empty_cannot_run() {
    let at = temp_root("full");
    let path = at.join("manifest.json");
    write(&path, &manifest("full", "echo metric ops 1"));
    write(&at.join("evidence/left"), b"x");
    let (lines, rc) = run_dir(&path, &at.join("evidence"));
    let _ = std::fs::remove_dir_all(&at);
    assert_eq!(rc, EXIT_CANNOT_RUN, "{lines:?}");
}
