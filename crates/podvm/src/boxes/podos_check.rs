//! TODO/cli.md T-2308: the podos set of a box and its check.
//!
//! The set is the files of the pinned podos release that a box of this
//! architecture takes: `SHA256SUMS` of the release and the OCI archive of
//! the agent-box image. The pins are the service `podos-kernels` of
//! `pod-services` (each file by its SHA-256 and its length); podvm keeps
//! no second table. The kernel of a box on the machine tier is the kernel
//! of the machine tier (`machine/guest/kernel_podos.rs`), which fetches
//! and checks it itself.
//!
//! The check of a directory of the set (a bundle, or the fetch directory
//! of the store) reads no network: `SHA256SUMS` must be its pin, the line
//! of each other file in it must be the pin of that file, and each file
//! must have the pinned length and SHA-256. The first fault is one line
//! that names the file, the pinned value and the found value.

use std::path::{Path, PathBuf};

use crate::machine::guest::kernel_podos;

/// One file of the set, as the service pins it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Member {
    /// The name of the release asset, for example `SHA256SUMS`.
    pub asset: String,
    pub url: String,
    /// 64 lower-case hex digits.
    pub sha256: String,
    pub bytes: u64,
}

impl Member {
    fn of(p: &kernel_podos::Pin) -> Result<Member, String> {
        let asset = p
            .url
            .rsplit('/')
            .next()
            .filter(|a| !a.is_empty())
            .ok_or_else(|| format!("the endpoint {} has no file name", p.endpoint))?;
        Ok(Member {
            asset: asset.to_string(),
            url: p.url.clone(),
            sha256: p.sha256.to_string(),
            bytes: p.bytes,
        })
    }
}

/// The set of one release for one architecture.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Set {
    pub release: String,
    /// `SHA256SUMS` of the release.
    pub sums: Member,
    /// The OCI archive of the agent-box image.
    pub oci: Member,
}

impl Set {
    /// The pinned set of this architecture, or the line of why there is
    /// none.
    pub fn pinned() -> Result<Set, String> {
        let release = kernel_podos::release().to_string();
        let oci = match std::env::consts::ARCH {
            "x86_64" => "agent-box-amd64-oci-tar",
            "aarch64" => "agent-box-arm64-oci-tar",
            other => {
                return Err(format!(
                    "the podos release {release} has no agent-box image for {other}; give \
                     --image IMAGE"
                ))
            }
        };
        Ok(Set {
            sums: Member::of(&kernel_podos::pin("sha256sums")?)?,
            oci: Member::of(&kernel_podos::pin(oci)?)?,
            release,
        })
    }

    /// The digest of the image files of the set
    /// (`pod_release::manifest::set_digest`, the digest of a set of podos).
    pub fn digest(&self) -> String {
        pod_release::manifest::set_digest(&[pod_release::manifest::Entry {
            role: pod_release::manifest::Role::OciArchive,
            asset: self.oci.asset.clone(),
            size: self.oci.bytes,
            sha256: self.oci.sha256.clone(),
            members: None,
        }])
    }
}

/// The first fault of a directory of the set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Fault {
    /// The file is not in the directory.
    Missing(PathBuf),
    /// The path is not a regular file, or it cannot be read.
    Unreadable { file: PathBuf, why: String },
    Length {
        file: PathBuf,
        pinned: u64,
        found: u64,
    },
    Digest {
        file: PathBuf,
        pinned: String,
        found: String,
    },
    /// `SHA256SUMS` gives another SHA-256 for `asset` than its pin, or
    /// none.
    Sums {
        asset: String,
        pinned: String,
        found: String,
    },
}

impl Fault {
    /// The one line of the fault.
    pub fn line(&self) -> String {
        match self {
            Fault::Missing(f) => format!("the file {} of the podos set is missing", f.display()),
            Fault::Unreadable { file, why } => {
                format!("the file {} of the podos set: {why}", file.display())
            }
            Fault::Length {
                file,
                pinned,
                found,
            } => format!(
                "the file {} of the podos set has {found} bytes, and its pin has {pinned}",
                file.display()
            ),
            Fault::Digest {
                file,
                pinned,
                found,
            } => format!(
                "the file {} of the podos set is not its pin: the pinned SHA-256 is {pinned}, \
                 and the found SHA-256 is {found}",
                file.display()
            ),
            Fault::Sums {
                asset,
                pinned,
                found,
            } => format!(
                "SHA256SUMS of the podos set does not agree with the pin of {asset}: the \
                 pinned SHA-256 is {pinned}, and SHA256SUMS gives {found}"
            ),
        }
    }
}

/// Check the file `dir/ASSET` of `m`: a regular file of the pinned
/// length and SHA-256.
pub fn check_file(dir: &Path, m: &Member) -> Result<(), Fault> {
    let file = dir.join(&m.asset);
    let meta = match std::fs::metadata(&file) {
        Ok(meta) => meta,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Err(Fault::Missing(file)),
        Err(e) => {
            return Err(Fault::Unreadable {
                file,
                why: e.to_string(),
            })
        }
    };
    if !meta.is_file() {
        return Err(Fault::Unreadable {
            file,
            why: "it is not a regular file".to_string(),
        });
    }
    if meta.len() != m.bytes {
        return Err(Fault::Length {
            file,
            pinned: m.bytes,
            found: meta.len(),
        });
    }
    let found = crate::assets::sha256_file(&file).map_err(|why| Fault::Unreadable {
        file: file.clone(),
        why,
    })?;
    if found != m.sha256 {
        return Err(Fault::Digest {
            file,
            pinned: m.sha256.clone(),
            found,
        });
    }
    Ok(())
}

/// Check each file of `set` in `dir`. It dials nothing.
pub fn check(dir: &Path, set: &Set) -> Result<(), Fault> {
    check_file(dir, &set.sums)?;
    let file = dir.join(&set.sums.asset);
    let unreadable = |why: String| Fault::Unreadable {
        file: file.clone(),
        why,
    };
    let bytes = std::fs::read(&file).map_err(|e| unreadable(e.to_string()))?;
    let sums = pod_release::Sums::parse(&bytes).map_err(unreadable)?;
    let listed = match sums.get(&set.oci.asset) {
        Ok(d) => d.iter().map(|b| format!("{b:02x}")).collect(),
        Err(why) => why,
    };
    if listed != set.oci.sha256 {
        return Err(Fault::Sums {
            asset: set.oci.asset.clone(),
            pinned: set.oci.sha256.clone(),
            found: listed,
        });
    }
    check_file(dir, &set.oci)
}
