//! The argv of a run: the Entrypoint of the image with `--podvm-init=image`
//! (TODO/machine.md T-1993), and a program under a volume (T-2123).

use super::*;

fn v(xs: &[&str]) -> Vec<String> {
    xs.iter().map(|s| s.to_string()).collect()
}

#[test]
fn the_entrypoint_of_the_image_is_the_init_with_podvm_init_image() {
    let image = ["/sbin/init".to_string()];
    for (init_image, given, want_image, want_given) in [
        (false, None, true, None),
        (true, None, false, None),
        (false, Some(""), false, None),
        (true, Some(""), false, None),
        (true, Some("/bin/x"), true, Some("/bin/x")),
    ] {
        let mut o = Opts::new();
        o.init_image = init_image;
        o.entrypoint = given.map(str::to_string);
        let (img, g) = entrypoints(Some(&image), &o);
        assert_eq!(img.is_some(), want_image, "{init_image} {given:?}");
        assert_eq!(g, want_given, "{init_image} {given:?}");
    }
}

/// TODO/machine.md T-2123: a program under the guest path of a `-v` passes
/// the check of the image tree; a path that only shares bytes does not.
#[test]
fn a_program_under_a_volume_is_not_checked_in_the_image() {
    let o = parse::parse("run", &v(&["-v", "/tmp:/t:ro", "img"])).unwrap();
    for (prog, want) in [
        ("/t/first-touch", true),
        ("/t", true),
        ("/tx/prog", false),
        ("/bin/sh", false),
    ] {
        assert_eq!(machine::in_a_volume(prog, &o), want, "{prog}");
    }
}
