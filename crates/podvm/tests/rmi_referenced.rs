//! TODO/cli.md T-2183 (QA-B42-06 of the twelfth outside pass): `rmi` of a
//! name that a container was made from is refused while the container
//! exists, also where another name keeps the image: `start` finds the image
//! of the container by that name. Before, `rmi bb:1` untagged (exit 0) when
//! the image had a second name, and `start` then failed with "no such
//! image". A name that no container needs is an untag, as docker's
//! (PodUtils/podvm#548).
//!
//! One table: the name each container is made from, the name that `rmi`
//! removes, the exit code of `rmi`, and whether `start` of the container
//! still finds its image after it. The image is the one of the host's
//! programs (`host_image`); the test skips where the host lacks them.

mod host_image;
use host_image::{podvm, text};

const IMAGE: &str = "localhost/t2183:1";

#[test]
fn rmi_refuses_the_name_that_a_container_was_made_from() {
    let Some(tar) = host_image::layout(IMAGE, &[]) else {
        eprintln!("T-2183: this host has no glibc or dash at the x86_64 paths; skipped");
        return;
    };
    let (dir, store) = host_image::store_with("t2183", tar);
    let run = |args: &[&str]| podvm(&store, args);
    let id = text(&run(&["images", "-q", IMAGE]).stdout)
        .trim()
        .to_string();
    assert!(!id.is_empty(), "images -q {IMAGE}");
    // (the name of the container's image, the name that rmi removes, the
    // exit code of rmi)
    let cases: [(&str, &str, i32); 4] = [
        // QA-B42-06: a second name keeps the image, the container needs
        // the name.
        ("localhost/bb:1", "localhost/bb:1", 1),
        // A name that the container does not need is an untag (#548).
        (IMAGE, "localhost/bb:2", 0),
        // An id resolves through the name that stays.
        (&id, "localhost/bb:3", 0),
        // The last name of an image that a container references.
        (IMAGE, IMAGE, 1),
    ];
    let mut failures = Vec::new();
    for (i, (made_from, removed, code)) in cases.into_iter().enumerate() {
        let name = format!("t2183-{i}");
        if removed != IMAGE {
            let t = run(&["tag", IMAGE, removed]);
            assert!(t.status.success(), "tag {removed}: {}", text(&t.stderr));
        }
        let c = run(&[
            "create", "--name", &name, made_from, "/bin/sh", "-c", "true",
        ]);
        assert!(
            c.status.success(),
            "create {made_from}: {}",
            text(&c.stderr)
        );
        let r = run(&["rmi", removed]);
        let start = run(&["start", &name]);
        if r.status.code() != Some(code) {
            failures.push(format!(
                "row {i}: rmi {removed}: exit {:?}, want {code}; err {:?}",
                r.status.code(),
                text(&r.stderr)
            ));
        }
        if code == 1 && !text(&r.stderr).contains(&name) {
            failures.push(format!(
                "row {i}: the refusal does not name {name}: {:?}",
                text(&r.stderr)
            ));
        }
        if text(&start.stderr).contains("no such image") {
            failures.push(format!(
                "row {i}: start after rmi {removed}: {:?}",
                text(&start.stderr)
            ));
        }
        let _ = run(&["rm", "-f", &name]);
    }
    let _ = std::fs::remove_dir_all(&dir);
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
