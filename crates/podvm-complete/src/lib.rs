//! `TOOL.md` section 6.4: environment completion. Milestone M5,
//! [`TODO/milestones.md`](../../../TODO/milestones.md) T-1106 and
//! [`TODO/complete.md`](../../../TODO/complete.md) T-0401 to T-0415.
//!
//! ⭐ The completion itself is `pod-rootfs` of PodUtils/podcrates: the writes
//! held in the root, the device shims, the resolver, hosts and mtab, passwd,
//! group and nsswitch, the walls of pacman, apt and zypper, the CA bundle and
//! the CA directory, and the `http://` package sources. This crate gives it
//! podvm's values and keeps podvm's own parts:
//!
//! - [`Options`], from podvm's flags;
//! - [`names`]: each name that podvm writes into a root. ⛔ A second run finds
//!   the files of the first by these names, so they keep podvm's values;
//! - the CA bundle of this machine, from `$SSL_CERT_FILE`, `$CURL_CA_BUNDLE`,
//!   `$REQUESTS_CA_BUNDLE` and the paths ([`podvm_image::tls`]);
//! - the probe of a mirror over podvm's transport ([`reach`]);
//! - the record ids of podvm ([`entry`]), the banner and the JSON of
//!   [`Report`], which `--strict`, `inspect` and the container record read.
//!
//! The three rules of the completion hold: each write goes through the
//! containment of the crate, each fixup is a row, and a fixup never changes
//! the exit code of the payload (T-0409 and T-0802).

#![forbid(unsafe_op_in_unsafe_fn)]

#[cfg(test)]
mod keep_tests; // TODO/cli.md T-2079, TODO/deps.md T-2128
pub mod reach;
pub mod shm;

use std::fmt;
use std::path::Path;

/// `/etc/hosts` and `/etc/hostname` of a root with no completion
/// (`write_hosts`, `write_hostname`; podcrates `v0.93.0`, PodUtils/podvm#815).
pub use pod_rootfs::net;
pub use pod_rootfs::write::{Kind, Root};
pub use pod_rootfs::{Action, Libc};

/// Where the originals of the package sources live while a fixup is
/// applied: beside the rootfs, never inside it (T-0411).
pub const BACKUP_DIR: &str = ".complete-orig";

/// ⚠ One error type, and it carries a sentence rather than a code.
#[derive(Debug)]
pub enum Error {
    Complete(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Complete(s) => write!(f, "{s}"),
        }
    }
}

impl std::error::Error for Error {}

pub type Result<T> = std::result::Result<T, Error>;

/// What the caller asked for. ⛔ Defaults are the conservative ones.
#[derive(Debug, Clone)]
pub struct Options {
    /// The container's name, for `/etc/hosts`. T-0403.
    pub container_name: Option<String>,
    /// `--add-host name:ip`, repeatable. T-0403.
    pub add_hosts: Vec<String>,
    /// T-0411. `--no-source-fixup` clears it, and then any rewrite a previous
    /// run made is **undone**.
    pub source_fixup: bool,
    /// T-0407. `--no-host-cas` clears it.
    pub host_cas: bool,
    /// Where the host's resolver is read from.
    pub host_resolv_conf: String,
    /// T-0412. `--no-steps` clears it.
    pub steps: bool,
    /// T-1762. The file of the store that caches the verdicts of the HTTPS
    /// probe across runs; `None` probes each host.
    pub reach_cache: Option<std::path::PathBuf>,
    /// PodUtils/podvm#557: the entry mounts a `/proc` in the root (the
    /// namespace rung), so a link of `etc/mtab` into `/proc` stays.
    pub entry_mounts_proc: bool,
    /// TODO/cli.md T-2079 (OR-B39-15): the file `/etc/hosts` of the root
    /// stays as the run and its payload left it (an `exec` of a run that
    /// wrote it at its start).
    pub keep_hosts: bool,
}

impl Default for Options {
    fn default() -> Options {
        Options {
            container_name: None,
            add_hosts: Vec::new(),
            source_fixup: true,
            host_cas: true,
            host_resolv_conf: "/etc/resolv.conf".to_string(),
            steps: true,
            reach_cache: None,
            entry_mounts_proc: false,
            keep_hosts: false,
        }
    }
}

/// podvm's names in a root. ⛔ The values of every release before the move
/// to `pod-rootfs`, so a second pass finds the files of the first.
pub fn names() -> pod_rootfs::Names {
    pod_rootfs::Names {
        tool: "podvm".to_string(),
        comment: "# podvm (T-0406): ".to_string(),
        apt_drop_in: "etc/apt/apt.conf.d/99podvm".to_string(),
        host_ca_marker: "# podvm (TODO/complete.md T-0407): this machine's own CA bundle"
            .to_string(),
        host_ca_prefix: "podvm-host-ca-".to_string(),
        scratch_prefix: ".podvm-mknod-".to_string(),
    }
}

/// The entry of podvm's record that owns a fixup id of `pod-rootfs`.
pub fn entry(id: &str) -> &'static str {
    match id {
        "dev-node" | "dev-shim" => "T-0401",
        "resolv.conf" => "T-0402",
        "hosts" => "T-0403",
        "hostname" => "T-2303", // `net::write_hostname` of `write_tree` (podcrates `v0.93.0`)
        "identity" => "T-0404",
        "mtab" => "T-0405",
        "pacman" | "pacman-keyring" => "T-0406",
        "apt" | "apt-sandbox" | "ca-bundle" => "T-0407",
        "zypper" | "zypper-index" => "T-0408",
        "nsswitch" => "T-0410",
        "source-scheme" | "source-reach" => "T-0411",
        "ca-hash-dir" => "T-0412",
        "dev-fd-link" => "T-0413",
        shm::ID => "T-1759",
        shm::PTS_ID => "T-1760",
        _ => "-",
    }
}

/// One line of the completion record.
#[derive(Debug, Clone)]
pub struct Fixup {
    /// The entry that owns it, so a reader can find the reasoning.
    pub entry: &'static str,
    /// A stable, greppable id.
    pub id: &'static str,
    /// Rootfs-relative, with no leading slash, or `-`.
    pub path: String,
    pub action: Action,
    pub detail: String,
    /// ⭐ T-0804: `--strict` refuses the run when any of these is set.
    pub degraded: bool,
}

/// A command podvm runs **inside** the rootfs before the payload (T-0412).
/// ⛔ An argv, never a shell line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    pub entry: &'static str,
    pub id: &'static str,
    pub argv: Vec<String>,
    pub why: String,
}

/// Everything the completion layer did to one rootfs.
#[derive(Debug, Clone, Default)]
pub struct Report {
    pub fixups: Vec<Fixup>,
    pub steps: Vec<Step>,
    pub libc: Libc,
}

impl From<pod_rootfs::Report> for Report {
    fn from(r: pod_rootfs::Report) -> Report {
        Report {
            fixups: r
                .fixups
                .into_iter()
                .map(|f| Fixup {
                    entry: entry(f.id),
                    id: f.id,
                    path: f.path,
                    action: f.action,
                    detail: f.detail,
                    degraded: f.degraded,
                })
                .collect(),
            steps: r
                .steps
                .into_iter()
                .map(|s| Step {
                    entry: entry(s.id),
                    id: s.id,
                    argv: s.argv,
                    why: s.why,
                })
                .collect(),
            libc: r.libc,
        }
    }
}

impl Report {
    /// The banner half. ⛔ One line per fixup that CHANGED something or
    /// failed, and one summary line, so the absence of edits is stated.
    pub fn banner(&self) -> String {
        let mut s = String::new();
        for f in &self.fixups {
            if !f.action.changed() && f.action != Action::Failed && !f.degraded {
                continue;
            }
            s.push_str(&format!(
                "podvm: complete: {} {} ({}, {}){}\n",
                f.action.word(),
                if f.path.is_empty() { "-" } else { &f.path },
                f.id,
                f.entry,
                if f.detail.is_empty() {
                    String::new()
                } else {
                    format!(": {}", f.detail)
                }
            ));
        }
        // ⭐ T-0412 rule 3: each step is NAMED HERE, before the caller runs it.
        for (i, st) in self.steps.iter().enumerate() {
            s.push_str(&format!(
                "podvm: complete: step {} of {}: `{}` ({}, {}): {}\n",
                i + 1,
                self.steps.len(),
                st.argv.join(" "),
                st.id,
                st.entry,
                st.why
            ));
        }
        let changed = self.fixups.iter().filter(|f| f.action.changed()).count();
        let failed = self
            .fixups
            .iter()
            .filter(|f| f.action == Action::Failed)
            .count();
        s.push_str(&format!(
            "podvm: complete: {} fixup(s) applied to this image's rootfs, {} \
             degraded, {} failed, {} step(s) to run inside it; libc={}. refused: These \
             are edits podvm made inside somebody else's image and the payload \
             can see them\n",
            changed,
            self.degradations().len(),
            failed,
            self.steps.len(),
            self.libc.word()
        ));
        s
    }

    /// ⭐ T-0804's input. TODO/complete.md T-1826: a `Skipped` row that
    /// pod-rootfs marks degraded gave something up (`--no-steps` left no
    /// keyring, an image has no `pacman-key`), so it is one; a plain
    /// `Skipped` row did nothing and is not.
    pub fn degradations(&self) -> Vec<&Fixup> {
        self.fixups.iter().filter(|f| f.degraded).collect()
    }

    /// The record as JSON, for `inspect`. ⚠ The field order is the contract.
    pub fn json(&self) -> String {
        let rows: Vec<serde_json::Value> = self
            .fixups
            .iter()
            .map(|f| {
                serde_json::json!({
                    "entry": f.entry,
                    "id": f.id,
                    "path": f.path,
                    "action": f.action.word(),
                    "detail": f.detail,
                    "degraded": f.degraded,
                })
            })
            .collect();
        let steps: Vec<serde_json::Value> = self
            .steps
            .iter()
            .map(|s| {
                serde_json::json!({
                    "entry": s.entry,
                    "id": s.id,
                    "argv": s.argv,
                    "why": s.why,
                })
            })
            .collect();
        serde_json::json!({ "libc": self.libc.word(), "fixups": rows, "steps": steps }).to_string()
    }
}

/// The settings of `pod-rootfs` for one run of podvm.
pub fn settings(rootfs: &str, opts: &Options) -> pod_rootfs::Settings {
    pod_rootfs::Settings {
        entry_mounts_proc: opts.entry_mounts_proc,
        names: names(),
        host: podvm_probe::settings(),
        container_name: opts.container_name.clone(),
        add_hosts: opts.add_hosts.clone(),
        // podcrates `v0.87.0` (T-2128, call C997): the completion of an
        // `exec` leaves a regular `/etc/hosts` of the run as it is
        // (TODO/cli.md T-2079). Before, podvm read the file, the crate
        // replaced it and podvm wrote it back, so for a short time the file
        // held the generated lines. Each other completion writes the file.
        keep_existing_hosts: opts.keep_hosts,
        source_fixup: opts.source_fixup,
        host_cas: opts.host_cas,
        steps: opts.steps,
        // ⭐ T-0407: `announced_by` names the variable, and only an announced
        // bundle is appended to the image's own trust store.
        // ⛔ TODO/complete.md T-1818: `--no-host-cas` gives the crate no host
        // bundle at all. pod-rootfs v0.43.0 writes the host bundle into an
        // image with no bundle without reading `host_cas` (COORD-095).
        host_bundle: opts
            .host_cas
            .then(podvm_image::tls::host_bundle_bytes)
            .flatten()
            .map(|h| pod_rootfs::HostBundle {
                path: h.path,
                announced_by: h.announced_by,
                bytes: h.bytes,
            }),
        host_resolv_conf: opts.host_resolv_conf.clone().into(),
        mounts: "/proc/self/mounts".into(),
        originals: Some(
            Path::new(rootfs)
                .parent()
                .unwrap_or_else(|| Path::new("/"))
                .join(BACKUP_DIR),
        ),
        // One root: the tree of a run is a full copy (T-1749 takes the two
        // layers of podcrates@T-567 next).
        upper: None,
    }
}

/// Prepare `rootfs` for a payload, and say what was done.
///
/// ⛔ **Never fails the run on a fixup that could not be applied.** The
/// failure is a `Failed` row, the banner names it, and `--strict` is how a
/// caller turns it into a refusal.
pub fn complete(rootfs: &str, opts: &Options) -> Result<Report> {
    let mut probe = reach::cached(opts.reach_cache.clone());
    let mut r = pod_rootfs::complete(Path::new(rootfs), &settings(rootfs, opts), &mut probe)
        .map(Report::from)
        .map_err(|e| Error::Complete(e.to_string()))?;
    r.fixups.push(shm::dev_shm(Path::new(rootfs)));
    r.fixups.push(shm::dev_pts(Path::new(rootfs)));
    Ok(r)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_that_changed_nothing_still_says_so() {
        let r = Report::default();
        let b = r.banner();
        assert!(b.contains("0 fixup(s) applied"), "{b}");
    }

    /// ⛔ Each id of the crate has an entry of podvm's record: a banner row
    /// with `-` in place of the entry is a row nobody can trace.
    #[test]
    fn each_id_of_the_crate_has_its_entry() {
        for id in pod_rootfs::IDS {
            assert_ne!(entry(id), "-", "{id}");
        }
    }

    /// ⛔ podvm's names pass the crate's own check, and a second pass finds
    /// the files of the first by them. The originals stay beside the rootfs.
    #[test]
    fn podvm_names_are_the_names_of_earlier_releases() {
        let n = names();
        assert_eq!(n.apt_drop_in, "etc/apt/apt.conf.d/99podvm");
        assert_eq!(n.host_ca_prefix, "podvm-host-ca-");
        let s = settings("/store/rootfs/x/rootfs", &Options::default());
        assert_eq!(
            s.originals.as_deref(),
            Some(Path::new("/store/rootfs/x/.complete-orig"))
        );
    }

    /// TODO/complete.md T-1818: `--no-host-cas` gives pod-rootfs no host
    /// bundle, so an image with no bundle gets none, and the row of the
    /// fixup is Skipped with its reason. With the flag on, a host bundle
    /// is passed as before.
    #[test]
    fn no_host_cas_puts_no_host_bundle_into_an_image_with_none() {
        let d = std::env::temp_dir().join(format!("podvm-t1818-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let root = d.join("rootfs");
        std::fs::create_dir_all(root.join("etc/ssl/certs")).unwrap();
        std::fs::write(root.join("etc/os-release"), "ID=debian\n").unwrap();
        let off = Options {
            host_cas: false,
            steps: false,
            ..Options::default()
        };
        let mut s = settings(root.to_str().unwrap(), &off);
        assert!(
            s.host_bundle.is_none(),
            "--no-host-cas passed a host bundle"
        );
        // The crate's own branch for an image with no bundle: a host bundle
        // that a caller passed by mistake would be written (COORD-095), so
        // podvm must pass none.
        s.host_bundle = None;
        let r = pod_rootfs::complete(&root, &s, &mut pod_rootfs::reach::Fixed(true)).unwrap();
        assert!(!root.join("etc/ssl/certs/ca-certificates.crt").exists());
        assert!(!root.join("etc/ssl/cert.pem").exists());
        let row = r
            .fixups
            .iter()
            .find(|f| f.id == "ca-bundle")
            .expect("a ca-bundle row");
        assert_eq!(row.action, pod_rootfs::Action::Skipped, "{row:?}");
        assert!(!row.detail.is_empty(), "{row:?}");
        let _ = std::fs::remove_dir_all(&d);
    }

    /// TODO/complete.md T-1826: `--no-steps` on an image with steps leaves
    /// a degraded `Skipped` row, and the report and the banner name it.
    #[test]
    fn skipped_by_choice_is_a_degradation() {
        let d = std::env::temp_dir().join(format!("podvm-t1826-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let root = d.join("rootfs");
        std::fs::create_dir_all(root.join("etc/pacman.d")).unwrap();
        std::fs::create_dir_all(root.join("usr/bin")).unwrap();
        std::fs::write(root.join("etc/os-release"), "ID=arch\n").unwrap();
        std::fs::write(root.join("etc/pacman.conf"), "[options]\n").unwrap();
        std::fs::write(root.join("usr/bin/pacman-key"), "#!/bin/sh\n").unwrap();
        let off = Options {
            steps: false,
            host_cas: false,
            ..Options::default()
        };
        let s = settings(root.to_str().unwrap(), &off);
        let r: Report = pod_rootfs::complete(&root, &s, &mut pod_rootfs::reach::Fixed(true))
            .unwrap()
            .into();
        let rows: Vec<&str> = r.degradations().iter().map(|f| f.id).collect();
        assert!(rows.contains(&"pacman-keyring"), "{rows:?}");
        assert!(r.steps.is_empty());
        let b = r.banner();
        assert!(
            b.contains("skipped etc/pacman.d/gnupg (pacman-keyring"),
            "{b}"
        );
        let _ = std::fs::remove_dir_all(&d);
    }
}
