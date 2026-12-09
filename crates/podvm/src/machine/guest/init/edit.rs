//! The edits of the init after its first lines, TODO/machine.md T-1823,
//! T-1967, TODO/enter.md T-2002.

use super::*;

/// TODO/machine.md T-1823: an end of the init before the command, as one
/// shell group: the reason on the second port (stderr; else on the console
/// with [`ERR_MARK`], T-2221), then the exit marker with 125, so that the
/// host names the reason and not a missing marker.
pub(super) fn early_exit(nonce: &str, why: &str) -> String {
    early_exit_with(nonce, why, None)
}

/// [`early_exit`], and after the reason the text of the guest file
/// `file`, where a step of the guest wrote its own error there
/// (TODO/machine.md T-2112: the loader of the PVM modules).
pub fn early_exit_with(nonce: &str, why: &str, file: Option<&str>) -> String {
    let line = sh_quote(&format!(
        "podvm: machine tier: {why} (TODO/machine.md T-1823)"
    ));
    let src = match file.map(sh_quote) {
        Some(f) => format!("{{ echo {line}; cat {f} 2>/dev/null; }}"),
        None => format!("echo {line}"),
    };
    end_lines(nonce, &src)
}

/// TODO/machine.md T-2221: an end of the init with 125, as one shell
/// group: the ready marker (again, where the init gave it: the host reads
/// no output from it), the lines that the shell command `src` writes on
/// its stdout, then the exit marker. The lines go to the second port
/// (stderr) where it is there, else on the console with the marker
/// [`ERR_MARK`] of the run, which the host gives its stderr. `src` is one
/// command or one `{ ...; }` group.
pub(super) fn end_lines(nonce: &str, src: &str) -> String {
    format!(
        "{{ echo PODVM-READY-{nonce}; {ERR_PORT}; if [ -c \"$E\" ]; then {src} >\"$E\"; \
         else {}; fi; echo PODVM-EXIT-{nonce} 125; sync; reboot -f; \
         echo b > /proc/sysrq-trigger; }}",
        sh_err_lines(nonce, src)
    )
}

/// TODO/machine.md T-1968: the init where the root did not reach its
/// sized disk: the reason of `podvm guest-disk` on the second port (else
/// on the console with [`ERR_MARK`], T-2221), then the exit marker with
/// 125, as [`early_exit`] does; the command does not run on the RAM of the
/// guest in place of its disk.
pub fn disk_fail(nonce: &str) -> String {
    let err = super::super::disk::ERR;
    format!(
        "#!/bin/sh\nl=\"podvm: machine tier: --storage-opt size=: the root of the guest is not \
         on its disk: $(cat {err} 2>/dev/null) (TODO/machine.md T-1968)\"\n{}\n",
        end_lines(nonce, "printf '%s\\n' \"$l\"")
    )
}

/// TODO/enter.md T-2002: `--podvm-init=image` in the guest. The command
/// runs through `podvm guest-init`, which boots the init of the image as
/// PID 1 of a PID namespace of the guest and runs the command in it.
/// podvm's own init stays PID 1 of the guest, with the markers, the
/// volumes and the exit code as before. An internal variable of podvm
/// does not reach the command (`initns::join`).
fn with_image_init(script: String, init_image: bool) -> String {
    if !init_image {
        return script;
    }
    let run = format!(
        "/podvm/podvm {} --cgroup auto --cwd \"$PWD\" -- \"$@\"",
        crate::initns::VERB
    );
    // The last `"$@"` is the one of the script. An argument or a variable
    // of the run can hold the same four bytes (`sh -c 'exec "$@"'`), and
    // it must stay as it is.
    match script.rfind("\"$@\"") {
        Some(at) => {
            let mut s = script;
            s.replace_range(at..at + 4, &run);
            s
        }
        None => script,
    }
}

/// TODO/enter.md T-2294: the ids of the command of `--podvm-init=image` in
/// the guest ([`crate::lifecycle::Ids::words`]). `in_init`: the command
/// runs through `guest-init` (a fresh guest with its root in the
/// initramfs, [`with_image_init`]; the job of a held init, `--attach`),
/// which takes `--ids` and `--groups` after its verb. Else systemd of the
/// image is PID 1 of the guest and the init script, root in the unit of the
/// run, starts the command: `podvm guest-exec` changes the ids before the
/// exec. Root keeps the script. A script with no place for the ids is an
/// error: the command does not run as root in place of its user.
pub fn with_ids(
    script: String,
    ids: &crate::lifecycle::Ids,
    in_init: bool,
) -> Result<String, String> {
    let words = ids.words();
    if words.is_empty() {
        return Ok(script);
    }
    let verb = format!("/podvm/podvm {}", crate::initns::VERB);
    let (at, len, with) = match in_init {
        true => script
            .rfind(&verb)
            .map(|at| (at, verb.len(), format!("{verb}{words}"))),
        false => script.rfind("\"$@\"").map(|at| {
            let exec = crate::incus::guest_exec::VERB;
            (at, 4, format!("/podvm/podvm {exec}{words} -- \"$@\""))
        }),
    }
    .ok_or("the init script of the guest has no command to give the ids of its user")?;
    let mut s = script;
    s.replace_range(at..at + len, &with);
    Ok(s)
}

/// The command of a fresh guest: [`with_image_init`] with `in_init`, then
/// [`with_ids`] (TODO/enter.md T-2002, T-2294).
pub fn image_init_of(
    script: String,
    in_init: bool,
    ids: &crate::lifecycle::Ids,
) -> std::io::Result<String> {
    with_ids(with_image_init(script, in_init), ids, in_init).map_err(std::io::Error::other)
}

/// PodUtils/podrunner#296 ask 4 (TODO/machine.md T-1967): `--pids-limit N`
/// in the guest. Before the ready marker, the init enables the `pids`
/// controller, makes the cgroup `podvm-payload` with `pids.max`, and moves
/// itself into it, so the command and each of its children count. A guest
/// that cannot hold it ends the run with 125 and the reason; the command
/// does not run without its limit.
pub fn with_pids(script: String, pids: Option<&str>, nonce: &str) -> String {
    let Some(n) = pids.filter(|n| !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit())) else {
        return script;
    };
    let c = "/sys/fs/cgroup";
    let block = format!(
        "{{ echo +pids > {c}/cgroup.subtree_control && mkdir -p {c}/podvm-payload && \
         echo {n} > {c}/podvm-payload/pids.max && echo $$ > {c}/podvm-payload/cgroup.procs; \
         }} 2>/dev/null || {{ {}; exit 125; }}\n",
        early_exit(
            nonce,
            "--pids-limit: the guest has no cgroup2 pids controller to hold it"
        )
    );
    // Before the ready marker: the early exit prints the marker itself.
    match script.find(&format!("\necho PODVM-READY-{nonce}\n")) {
        Some(at) => {
            let mut s = script;
            s.insert_str(at + 1, &block);
            s
        }
        None => script,
    }
}
