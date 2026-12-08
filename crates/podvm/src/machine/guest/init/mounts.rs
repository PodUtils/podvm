//! TODO/machine.md T-2270 (PodUtils/podvm#782, part 2): the devpts on
//! `/dev/pts` and the tmpfs on `/tmp` of a guest whose PID 1 is podvm's
//! `/podvm-init`.
//!
//! Before, the init mounted `/proc`, `/sys`, `/dev` and `/sys/fs/cgroup`
//! only. A payload then had no `/dev/pts`, so `/dev/ptmx` and `openpty`
//! failed, and its `/tmp` was a directory of the root (the initramfs or
//! the overlay of the image), not a tmpfs. docker gives a devpts on
//! `/dev/pts` to each container.
//!
//! The lines run in the shell of the init after the root of the run is in
//! place (after `podvm guest-disk` moves it to its sized disk, T-1968) and
//! before the volumes (T-1723). The host decides on the tmpfs: none where
//! a volume is on `/tmp` ([`tmp_wanted`]: the volume takes its place, as a
//! `-v HOST:/tmp` does in docker) and none where the root is on a disk
//! ([`on_disk`]: `/tmp` stays on the disk, as docker keeps it on the file
//! system of the container). A held init (T-2008) gets the tmpfs from its
//! template, before the volumes of a job are known; a volume on `/tmp`
//! then stacks on top of it. Each mount keeps what is there: a `/dev/pts/ptmx` (systemd or a step before mounted a devpts),
//! a mount on `/tmp`, or a `/tmp` that is a symbolic link of the image.
//! A mount that fails does not stop the run (the payload can need none of
//! them): the shell variable `pm` keeps one line for it, with the error of
//! `mount`, and [`report`] gives the lines to the stderr of the host after
//! the ready marker. Shell builtins only, and `mkdir`, `mount` and `ln`,
//! which the init uses already.

/// The options of the devpts: those of each new instance of podcrates'
/// `pod_enter` (a `ptmx` that each user opens), with no set-user-ID and
/// no program (`DEVPTS_FLAGS`).
fn devpts_options() -> String {
    format!("nosuid,noexec,{}", podvm_enter::DEVPTS_OPTIONS)
}

/// The options of the tmpfs on `/tmp`: each user writes and the sticky
/// bit, as the `/tmp` of an image; at most half the memory of the guest
/// (the default of the kernel, given here so that it does not change).
pub(super) const TMP_OPTIONS: &str = "nosuid,nodev,mode=1777,size=50%";

/// The first line of [`lines`] where the run wants the tmpfs on `/tmp`,
/// and the one where it does not ([`on_disk`]).
const TMP_ON: &str = "pm=; tm=1\n";
const TMP_OFF: &str = "pm=; tm=\n";

/// Whether the run wants the tmpfs on `/tmp` by its volumes: not where a
/// volume is on `/tmp` itself (it takes the place, as in docker).
pub(super) fn tmp_wanted(vols: &[super::super::vol::Vol]) -> bool {
    let tmp = std::path::Path::new("/tmp");
    !vols.iter().any(|v| {
        std::path::Path::new(&v.guest)
            .components()
            .eq(tmp.components())
    })
}

/// The script `script` of a run whose root is on a disk (`disk`:
/// `--storage-opt size=`, T-1968, T-1994): no tmpfs on `/tmp`, which stays
/// on the disk as docker keeps it on the file system of the container, so
/// a large build does not fill the memory of the guest.
pub fn on_disk(script: String, disk: bool) -> String {
    match script.find(TMP_ON) {
        Some(at) if disk => {
            let mut s = script;
            s.replace_range(at..at + TMP_ON.len(), TMP_OFF);
            s
        }
        _ => script,
    }
}

/// The lines that mount the devpts and the tmpfs under `root` (empty: the
/// root of the guest; a directory in the tests). They set `pm`. `tmp`
/// false ([`tmp_wanted`]) mounts no tmpfs.
pub(super) fn lines(root: &str, tmp: bool) -> String {
    let r = if root.is_empty() {
        String::new()
    } else {
        super::sh_quote(root)
    };
    let fail = |what: &str| {
        format!("pm=\"${{pm}}podvm: machine tier: {what}: $e (TODO/machine.md T-2270)\n\"",)
    };
    let mut s = String::from(if tmp { TMP_ON } else { TMP_OFF });
    // The devpts. A kernel from 4.7 gives each instance its own `ptmx`,
    // and the `/dev/ptmx` of devtmpfs opens the one of `/dev/pts`.
    s.push_str(&format!(
        "if [ ! -e {r}/dev/pts/ptmx ]; then mkdir -p {r}/dev/pts 2>/dev/null; \
         e=$(mount -t devpts -o {o} devpts {r}/dev/pts 2>&1) || {f}; fi\n",
        o = devpts_options(),
        f = fail("/dev/pts: the mount of a devpts failed, so a pty does not open")
    ));
    // A `/dev` with no `ptmx` node: the link of docker to the one of the
    // devpts.
    s.push_str(&format!(
        "if [ ! -e {r}/dev/ptmx ] && [ -e {r}/dev/pts/ptmx ]; then \
         e=$(ln -sf pts/ptmx {r}/dev/ptmx 2>&1) || {f}; fi\n",
        f = fail("/dev/ptmx: the link to pts/ptmx failed")
    ));
    // The tmpfs, where the run wants it (`tm`) and nothing is mounted on
    // `/tmp` yet.
    s.push_str(&format!(
        "t=; while read -r _ m _; do [ \"$m\" = /tmp ] && t=1; done <{r}/proc/mounts 2>/dev/null\n\
         if [ -n \"$tm\" ] && [ -z \"$t\" ] && [ ! -L {r}/tmp ]; then mkdir -p {r}/tmp 2>/dev/null; \
         e=$(mount -t tmpfs -o {TMP_OPTIONS} tmpfs {r}/tmp 2>&1) || {f}; fi\n",
        f = fail("/tmp: the mount of a tmpfs failed, so /tmp is a directory of the root")
    ));
    s
}

/// The lines that give `pm` to the stderr of the host, after the ready
/// marker of `nonce`: on the second port where it is there, else on the
/// console with the marker of stderr (T-2221).
pub(super) fn report(nonce: &str) -> String {
    let src = "printf '%s' \"$pm\"";
    format!(
        "if [ -n \"$pm\" ]; then {ERR_PORT}; if [ -c \"$E\" ]; then {src} >\"$E\"; else {}; fi; fi\n",
        super::sh_err_lines(nonce, src),
        ERR_PORT = super::ERR_PORT,
    )
}

#[cfg(test)]
mod tests;
