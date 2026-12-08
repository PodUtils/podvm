//! The pinned programs of the runtime profiles (TODO/cli.md T-1661).
//!
//! A runtime with no OCI image of its party comes as an archive of its
//! release. The URL, the version, the length and the sums are facts of
//! `pod-services` (`cloudflare-workerd-npm`, `wasmtime-release`; podcrates
//! `v0.28.0`, COORD-053 and COORD-054): podvm keeps no second copy of a
//! host of another party.
//!
//! The fetch is `pod_release::tool` (TODO/deps.md T-2210), as for runsc:
//! the archive streams into a partial file bounded by its pinned length
//! under a lock of the tool, a break resumes, the SHA-256 of the archive is
//! checked before a byte is unpacked, and the program gets mode 0755 only
//! after its own SHA-256 matched. The directory is
//! `<store>/tools/NAME/VERSION-DIGEST/`, with the program at its path in
//! the archive. A release on GitHub comes through `gh` first (T-1667) into
//! the same directory, under the same lock.
//!
//! The files of a profile (a config) stay out of the directory of the
//! crate: `<store>/tools/NAME-files-DIGEST/`. The run mounts both
//! read-only under the tool's guest directory: the program at `tool/`, the
//! files at `files/`.

use std::path::{Path, PathBuf};
use std::time::Duration;

use pod_release::tool::{Asset, Limits, Pack};

use crate::assets::pinned_present as present;

/// The architecture of each pin: the facts of both services name the
/// x86_64 archive.
const ARCH: &str = "x86_64";

/// The longest wait for another run that holds the lock of a tool.
const LOCK_WAIT: Duration = Duration::from_secs(900);

/// One pinned program: podvm's own facts of it, and the service of
/// `pod-services` that holds its pins.
#[derive(Debug)]
pub struct Tool {
    pub name: &'static str,
    /// The id of the service in `pod-services`.
    pub service: &'static str,
    pub pack: Pack,
    /// Where the run sees the program (under `tool/`) and the files (under
    /// `files/`).
    pub guest_dir: &'static str,
    /// Each file that podvm writes for the profile: (name, text).
    pub files: &'static [(&'static str, &'static str)],
    /// The repository of a release on GitHub, fetched through `gh` first
    /// (T-1667).
    pub gh_repo: Option<&'static str>,
}

/// workerd: the npm package `@cloudflare/workerd-linux-64`.
pub const WORKERD: Tool = Tool {
    name: "workerd",
    service: "cloudflare-workerd-npm",
    pack: Pack::TarGz,
    guest_dir: "/opt/podvm-workerd",
    files: &[("config.capnp", super::workerd::CONFIG)],
    gh_repo: None,
};

/// wasmtime: the release archive. Its party publishes no checksum (F25 of
/// issue 176), so the pin is podvm's own measurement.
pub const WASMTIME: Tool = Tool {
    name: "wasmtime",
    service: "wasmtime-release",
    pack: Pack::TarXz,
    guest_dir: "/opt/podvm-wasmtime",
    files: &[],
    gh_repo: Some("bytecodealliance/wasmtime"),
};

/// The pinned program of `runtime`, where podvm brings one.
pub fn of_runtime(runtime: &str) -> Option<&'static Tool> {
    match runtime {
        "workerd" => Some(&WORKERD),
        "wasmtime" => Some(&WASMTIME),
        _ => None,
    }
}

impl Tool {
    /// The program, as the run sees it.
    pub fn guest_program(&self) -> String {
        format!("{}/tool/{}", self.guest_dir, self.member())
    }

    /// The directory of the files of the profile, as the run sees it.
    pub fn guest_files(&self) -> String {
        format!("{}/files", self.guest_dir)
    }

    fn svc(&self) -> &'static pod_services::Service {
        pod_services::get(self.service)
            .unwrap_or_else(|| panic!("pod-services holds {} (TODO/cli.md T-1661)", self.service))
    }

    fn fact(&self, name: &str) -> &'static str {
        self.svc()
            .text(name)
            .unwrap_or_else(|| panic!("{} has the fact {name}", self.service))
    }

    fn length(&self, name: &str) -> u64 {
        self.svc()
            .int(name)
            .and_then(|n| u64::try_from(n).ok())
            .unwrap_or_else(|| panic!("{} has the length {name}", self.service))
    }

    /// The URL of the archive.
    pub fn url(&self) -> String {
        self.svc()
            .endpoint("archive")
            .unwrap_or_else(|| panic!("{} has the endpoint archive", self.service))
            .url()
    }

    pub fn version(&self) -> &'static str {
        self.fact("version")
    }

    pub fn archive_sha256(&self) -> &'static str {
        self.fact("archive-sha256")
    }

    pub fn archive_bytes(&self) -> u64 {
        self.length("archive-bytes")
    }

    pub fn member(&self) -> &'static str {
        self.fact("bin-member")
    }

    pub fn bin_sha256(&self) -> &'static str {
        self.fact("bin-sha256")
    }

    pub fn bin_bytes(&self) -> u64 {
        self.length("bin-bytes")
    }

    /// The asset of the release on GitHub: the tag `v` and the version,
    /// and the last part of the URL.
    pub fn release(&self) -> Option<super::gh::Release> {
        let url = self.url();
        self.gh_repo.map(|repo| super::gh::Release {
            repo,
            tag: format!("v{}", self.version()),
            asset: url.rsplit('/').next().unwrap_or_default().to_string(),
        })
    }

    /// The pins as a tool of `pod_release`.
    pub fn pinned(&self) -> Result<pod_release::tool::Tool, String> {
        let asset = Asset::archive(
            ARCH,
            &self.url(),
            self.archive_sha256(),
            self.archive_bytes(),
            self.pack,
        )
        .member(self.member(), self.bin_sha256());
        let t = pod_release::tool::Tool::new(self.name, self.version()).asset(asset);
        t.check().map_err(|e| e.to_string())?;
        Ok(t)
    }

    /// The directory of the program in `tools` (`<store>/tools`): the
    /// directory of `pod_release::tool`, the version and the first 16
    /// digits of the SHA-256 of the archive.
    fn dir(&self, tools: &Path) -> PathBuf {
        tools.join(self.name).join(format!(
            "{}-{}",
            self.version(),
            &self.archive_sha256()[..16]
        ))
    }

    /// The directory of the files of the profile in `tools`, named by the
    /// SHA-256 of their names and texts.
    fn files_dir(&self, tools: &Path) -> PathBuf {
        let mut all = Vec::new();
        for (n, text) in self.files {
            all.extend_from_slice(n.as_bytes());
            all.push(0);
            all.extend_from_slice(text.as_bytes());
            all.push(0);
        }
        let digest: String = crate::machine::guest::kernel::sha256_hex(&all)
            .chars()
            .take(16)
            .collect();
        tools.join(format!("{}-files-{digest}", self.name))
    }
}

/// The mounts of the program and of its files in `store_root`, fetched
/// where they are not there yet: (host directory, guest directory).
pub fn ensure(store_root: &Path, t: &Tool) -> Result<Vec<(PathBuf, String)>, String> {
    if std::env::consts::ARCH != ARCH {
        return Err(format!(
            "{} {} has a pin for {ARCH} only, not for {}",
            t.name,
            t.version(),
            std::env::consts::ARCH
        ));
    }
    let tools = store_root.join("tools");
    // The layout before T-2210: `tools/NAME-DIGEST/NAME`. No run reads it.
    let _ = std::fs::remove_dir_all(tools.join(format!("{}-{}", t.name, &t.bin_sha256()[..16])));
    let dir = t.dir(&tools);
    if !present(&dir.join(t.member()), t.bin_bytes()) {
        std::fs::create_dir_all(&tools).map_err(|e| format!("{}: {e}", tools.display()))?;
        crate::assets::space_floor(&tools, t.name, t.archive_bytes() + 2 * t.bin_bytes())?;
        let pinned = t.pinned()?;
        let by_gh = match t.release() {
            Some(r) => from_gh(t, &r, &tools)?,
            None => false,
        };
        if !by_gh {
            crate::assets::pinned_tool(&pinned, &tools, &Limits::default())?;
        }
        if !present(&dir.join(t.member()), t.bin_bytes()) {
            return Err(format!(
                "{}: not an executable file of the pinned {} bytes after the fetch",
                dir.join(t.member()).display(),
                t.bin_bytes()
            ));
        }
    }
    let mut mounts = vec![(dir, format!("{}/tool", t.guest_dir))];
    if !t.files.is_empty() {
        let files = t.files_dir(&tools);
        write_files(&files, t.files)?;
        mounts.push((files, t.guest_files()));
    }
    Ok(mounts)
}

/// Each file of `files` in `dir`, written to a unique name and renamed, so
/// that a run that reads the directory sees a whole file.
fn write_files(dir: &Path, files: &[(&str, &str)]) -> Result<(), String> {
    std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for (n, text) in files {
        let p = dir.join(n);
        if std::fs::read(&p).is_ok_and(|c| c == text.as_bytes()) {
            continue;
        }
        let tmp = dir.join(format!(".{n}.{}", crate::unkernel::run_id()));
        std::fs::write(&tmp, text)
            .and_then(|()| std::fs::rename(&tmp, &p))
            .map_err(|e| {
                let _ = std::fs::remove_file(&tmp);
                format!("{}: {e}", p.display())
            })?;
    }
    Ok(())
}

/// The archive of `r` through `gh` (T-1667), unpacked into the directory
/// of `pod_release::tool` under the lock of the tool. `false` where `gh`
/// gave no bytes: `pod_release::tool` then fetches the public URL. The
/// bytes of `gh` are checked as the crate checks its own: the SHA-256 of
/// the archive, then the SHA-256 of the program before mode 0755.
fn from_gh(t: &Tool, r: &super::gh::Release, tools: &Path) -> Result<bool, String> {
    use crate::machine::guest::kernel::{sha256_hex, tar_members};
    use std::os::unix::fs::PermissionsExt;
    let (archive, via) = super::gh::fetch(r, "gh", t.archive_bytes(), || Ok(Vec::new()))?;
    if via != super::gh::Via::Gh {
        return Ok(false);
    }
    let what = format!("{} {} through gh", t.name, t.version());
    let got = sha256_hex(&archive);
    if got != t.archive_sha256() {
        return Err(format!(
            "{what}: the archive has SHA-256 {got}, not the pin {}",
            t.archive_sha256()
        ));
    }
    // Each tool with a release on GitHub (wasmtime) is a tar in xz.
    if t.pack != Pack::TarXz {
        return Err(format!("{what}: podvm unpacks only a tar in xz from gh"));
    }
    let members = tar_members(
        xz4rust::XzReader::new(std::io::Cursor::new(archive)),
        &[t.member()],
    );
    let bin = members
        .map_err(|e| format!("{what}: {e}"))?
        .pop()
        .flatten()
        .ok_or(format!("{what}: no {}", t.member()))?;
    let got = sha256_hex(&bin);
    if got != t.bin_sha256() {
        return Err(format!(
            "{what}: {} has SHA-256 {got}, not the pin {}",
            t.member(),
            t.bin_sha256()
        ));
    }
    let home = tools.join(t.name);
    std::fs::create_dir_all(&home).map_err(|e| format!("{}: {e}", home.display()))?;
    let lock_path = home.join(".lock");
    let _lock = pod_core::lock::FileLock::lock_within(
        &lock_path,
        pod_core::lock::Mode::Exclusive,
        LOCK_WAIT,
    )
    .map_err(|e| format!("the lock {}: {e}", lock_path.display()))?;
    let dir = t.dir(tools);
    // Another run can have fetched the program while this one waited.
    if present(&dir.join(t.member()), t.bin_bytes()) {
        return Ok(true);
    }
    let new = home.join(format!(".gh.{}", crate::unkernel::run_id()));
    let bin_path = new.join(t.member());
    let placed = (|| -> std::io::Result<()> {
        if let Some(parent) = bin_path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::write(&bin_path, &bin)?;
        std::fs::set_permissions(&bin_path, std::fs::Permissions::from_mode(0o755))?;
        if dir.exists() {
            std::fs::remove_dir_all(&dir)?;
        }
        std::fs::rename(&new, &dir)
    })();
    let _ = std::fs::remove_dir_all(&new);
    placed.map_err(|e| format!("{what}: {}: {e}", dir.display()))?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// One rule for each pin: the facts of `pod-services` form a tool of
    /// `pod_release` whose one asset is the URL, the SHA-256 and the length
    /// of the service, with the program as its one member; the store
    /// directory is the crate's (`NAME/VERSION-DIGEST`).
    #[test]
    fn each_pin_names_its_version_and_its_guest_directory() {
        for t in [&WORKERD, &WASMTIME] {
            assert!(t.url().contains(t.version()), "{t:?}");
            assert_eq!(t.archive_sha256().len(), 64);
            assert_eq!(t.bin_sha256().len(), 64);
            assert!(t.archive_bytes() > 0 && t.bin_bytes() > t.archive_bytes());
            assert!(t.guest_dir.starts_with("/opt/podvm-"));
            assert!(t.member().ends_with(t.name));
            let p = t.pinned().unwrap();
            assert_eq!((p.name.as_str(), p.version.as_str()), (t.name, t.version()));
            let [a] = p.of_arch("x86_64")[..] else {
                panic!("one x86_64 asset: {p:?}")
            };
            assert_eq!(a.urls, vec![t.url()]);
            assert_eq!(
                (a.sha256.as_str(), a.bytes, a.pack),
                (t.archive_sha256(), t.archive_bytes(), t.pack)
            );
            assert_eq!(a.members.len(), 1);
            assert_eq!(
                (a.members[0].path.as_str(), a.members[0].sha256.as_str()),
                (t.member(), t.bin_sha256())
            );
            assert_eq!(
                t.dir(Path::new("/s/tools")),
                Path::new("/s/tools").join(t.name).join(format!(
                    "{}-{}",
                    t.version(),
                    &t.archive_sha256()[..16]
                ))
            );
            assert_eq!(
                t.guest_program(),
                format!("{}/tool/{}", t.guest_dir, t.member())
            );
        }
        assert_eq!((WORKERD.pack, WASMTIME.pack), (Pack::TarGz, Pack::TarXz));
        assert_eq!(WORKERD.guest_files(), "/opt/podvm-workerd/files");
        // The asset of the release names the version of the service.
        let r = WASMTIME.release().unwrap();
        assert_eq!(r.tag, "v50.0.1");
        assert_eq!(r.asset, "wasmtime-v50.0.1-x86_64-linux.tar.xz");
        assert!(WORKERD.release().is_none());
        assert_eq!(of_runtime("node").map(|t| t.name), None);
        assert_eq!(
            WASMTIME.guest_program(),
            "/opt/podvm-wasmtime/tool/wasmtime-v50.0.1-x86_64-linux/wasmtime"
        );
    }
}
