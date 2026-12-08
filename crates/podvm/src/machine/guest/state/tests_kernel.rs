//! TODO/machine.md T-1994: the saved state of a guest that boots the kernel
//! of its image. Its fingerprint names the release of that kernel, so a
//! second kernel of the same image (a file of the same length) is a second
//! state, and a state of the pin is never a state of a kernel of the image.

use super::tests::{emulator, scratch};
use super::*;

/// One table of kernels: each row is another state, by its text and by
/// its files; the same row gives the same text.
#[test]
fn the_release_of_the_kernel_of_the_image_changes_the_state() {
    let d = scratch("release");
    let qemu = emulator(&d, "9.9.9 (test)");
    let kernel = d.join("vmlinuz-image");
    let line = vec!["-m".to_string(), "0M".to_string()];
    let print = |(release, variable): (Option<&str>, Option<&str>)| {
        fingerprint(&Shape {
            digest: "sha256:aa",
            accel: Accel::Tcg,
            qemu: &qemu,
            kernel: &kernel,
            release,
            variable,
            mem: None,
            line: &line,
            script: "s",
            root: Some("11"),
        })
        .unwrap()
    };
    // TODO/machine.md T-2269: two kernels of a variable of one length at
    // one path are two states, by their SHA-256.
    let (a, b) = (Some("aa11"), Some("bb22"));
    // (the release and the SHA-256 of a kernel of a variable, the bytes of
    // the kernel file, the line of the text)
    type Row<'a> = ((Option<&'a str>, Option<&'a str>), &'a [u8], &'a str);
    let rows: [Row; 6] = [
        ((None, None), b"kernel", "kernel-of \"the pin\"\n"),
        ((None, a), b"kernel", "kernel-of \"variable aa11\"\n"),
        ((None, b), b"kernel", "kernel-of \"variable bb22\"\n"),
        (
            (Some("6.12.117+deb13-amd64"), None),
            b"kernel",
            "kernel-of \"the image, release 6.12.117+deb13-amd64\"\n",
        ),
        (
            (Some("6.12.117+deb13-cloud-amd64"), None),
            b"kernel",
            "kernel-of \"the image, release 6.12.117+deb13-cloud-amd64\"\n",
        ),
        (
            (Some("6.12.117+deb13-amd64"), None),
            b"kernel 2",
            "kernel-of \"the image, release 6.12.117+deb13-amd64\"\n",
        ),
    ];
    let mut seen = Vec::new();
    for (release, bytes, want) in rows {
        std::fs::write(&kernel, bytes).unwrap();
        let text = print(release);
        assert_eq!(text, print(release), "{release:?}: one shape, one text");
        assert!(text.contains(want), "{want:?} is not in {text}");
        let f = files(&d, "sha256:aa", &text);
        for (other, g) in &seen {
            assert_ne!(&text, other, "{release:?}: the text of another kernel");
            assert_ne!(f.state, *g, "{release:?}: the state file of another kernel");
        }
        seen.push((text, f.state));
    }
    let _ = std::fs::remove_dir_all(&d);
}
