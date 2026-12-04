//! TODO/cli.md T-2180 (QA-B42-09 of the twelfth outside pass): the payload
//! gets the umask 0022, as docker's and podman's do (the engine's umask,
//! not the caller's). Before, the payload took the caller's (0002 on the
//! machine of the pass, 0077 for a strict caller), so a file that it made
//! had other modes than under docker.
//!
//! podvm sets the umask of its own process for each verb that starts a
//! payload, before the dispatch: each rung, the launcher of `run -d` and
//! `start`, an init of the image and `exec` inherit it, with no copy at
//! each spawn. The files of the store keep their own modes (the root is
//! 0700, the table and each log 0600, the tree has the modes of the image).

/// docker's umask of a payload.
pub const PAYLOAD: u32 = podvm_enter::umask::PAYLOAD;

/// Whether `argv` (with argv[0]) is a verb that starts a payload: `run`,
/// `exec`, `start`, `restart`, also after `container`.
fn starts_payload(argv: &[String]) -> bool {
    let verb = match argv.get(1).map(String::as_str) {
        Some("container") => argv.get(2).map(String::as_str),
        v => v,
    };
    matches!(verb, Some("run" | "exec" | "start" | "restart"))
}

/// Set [`PAYLOAD`] as the umask of this process where `argv` starts a
/// payload.
pub fn set(argv: &[String]) {
    if starts_payload(argv) {
        pod_hostprobe::sys::umask(PAYLOAD);
    }
}

#[cfg(test)]
mod tests {
    /// Each verb that starts a payload, under each of its spellings, and
    /// the verbs that make files of the caller (`cp`, `save`, `export`)
    /// keep the caller's umask.
    #[test]
    fn the_verbs_of_a_payload_take_the_umask_of_docker() {
        let rows: [(&[&str], bool); 12] = [
            (&["podvm", "run", "img"], true),
            (&["podvm", "exec", "c", "sh"], true),
            (&["podvm", "start", "c"], true),
            (&["podvm", "restart", "c"], true),
            (&["docker", "container", "run", "img"], true),
            (&["podvm", "container", "start", "c"], true),
            (&["podvm", "create", "img"], false),
            (&["podvm", "cp", "c:/f", "."], false),
            (&["podvm", "save", "-o", "f", "img"], false),
            (&["podvm", "container", "ls"], false),
            (&["podvm", "container"], false),
            (&["podvm"], false),
        ];
        for (argv, want) in rows {
            let argv: Vec<String> = argv.iter().map(|s| s.to_string()).collect();
            assert_eq!(super::starts_payload(&argv), want, "{argv:?}");
        }
    }
}
