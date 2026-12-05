//! The working directory of `exec` (TODO/cli.md T-2100, OR-B41-17).

use pod_enter::{abi, check_workdir_as, Result, WorkdirMade};

/// The check of the working directory of `exec`: `check_workdir_as` with
/// [`WorkdirMade::NotMade`]. docker's `exec -w` makes no directory, so the
/// refusal of a missing one does not say "docker creates it" (TODO/cli.md
/// T-2100, OR-B41-17; podcrates `v0.87.0`, PodUtils/podvm#678).
pub fn check_exec_workdir<G: abi::GuestRoot + ?Sized>(
    root: &G,
    workdir: &str,
    image: &str,
) -> Result<()> {
    check_workdir_as(root, workdir, image, WorkdirMade::NotMade)
}

/// [`check_exec_workdir`] for `exec CONTAINER`: the refusal names the
/// container, as docker's does, and keeps the image and the cause
/// (TODO/cli.md T-2260, QA-B44-11). Before, the line named the image only.
///
/// ⚠ pod-enter writes the context `for image "IMAGE"` and the cause "in
/// the image"; podvm puts `in container "NAME" (image "IMAGE")` and "in the
/// container" in their place, as the check reads the container's own tree
/// (T-1709). A refusal of a directory in a volume names the volume, and
/// stays.
pub fn check_container_workdir<G: abi::GuestRoot + ?Sized>(
    root: &G,
    workdir: &str,
    image: &str,
    container: &str,
) -> Result<()> {
    check_exec_workdir(root, workdir, image).map_err(|e| name_container(e, image, container))
}

fn name_container(e: pod_enter::Error, image: &str, container: &str) -> pod_enter::Error {
    let pod_enter::Error::Runtime(f) = &e else {
        return e;
    };
    let from = format!("for image {image:?}");
    let text = e.to_string();
    if !text.contains(&from) {
        return e;
    }
    let to = format!("in container {container:?} (image {image:?})");
    let text = text
        .replacen(&from, &to, 1)
        .replacen(
            "a directory in the image",
            "a directory in the container",
            1,
        )
        .replacen("escapes the image", "escapes the container", 1);
    pod_enter::Error::runtime(f.class, text)
}

#[cfg(test)]
mod tests {
    /// TODO/cli.md T-2260 (QA-B44-11): one table of the refusals of
    /// `exec -w` in a container: each names the container and the image,
    /// keeps the cause, and gives the code of the check.
    #[test]
    fn the_refusal_of_exec_w_names_the_container_and_keeps_the_cause() {
        use crate::ExitCode as _;
        let d = std::env::temp_dir().join(format!("podvm-t2260-wd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(d.join("data")).unwrap();
        std::fs::write(d.join("file"), "x").unwrap();
        let root = d.to_string_lossy().to_string();
        let rows: [(&str, &str); 4] = [
            ("/nonexist", "is not a directory in the container"),
            ("/data/none/deeper", "is not a directory in the container"),
            ("/file", "is not a directory in the container"),
            ("/../..", "escapes the container"),
        ];
        for (workdir, cause) in rows {
            let plain = super::check_exec_workdir(root.as_str(), workdir, "busybox").unwrap_err();
            let e = super::check_container_workdir(root.as_str(), workdir, "busybox", "e1")
                .unwrap_err();
            let line = e.to_string();
            assert!(
                line.contains(&format!(
                    "{workdir:?} in container \"e1\" (image \"busybox\")"
                )) && line.contains(cause)
                    && !line.contains("for image"),
                "{line}"
            );
            assert_eq!(e.exit_code(), plain.exit_code(), "{line}");
        }
        super::check_container_workdir(root.as_str(), "/data", "busybox", "e1").unwrap();
        let _ = std::fs::remove_dir_all(&d);
    }
}
