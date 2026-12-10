//! TODO/machine.md T-1870: the record of a detached Windows or DOS guest.
//!
//! A machine lives in `machines/NAME/` beside the Windows catalog:
//! `machine.json` (this record), `disk.qcow2` (an overlay on the base or
//! golden image), `mailbox.img`, `vars.fd`, `serial.log` and
//! `keeper.log`. A keeper process owns the emulator: it starts it, writes
//! the pids into the record, bounds its lifetime and writes the end.
//!
//! ⛔ A pid alone names no process: the kernel gives a free pid again. The
//! record keeps the start time of each process (field 22 of
//! `/proc/PID/stat`), and a process is the one of the record only when
//! both match ([`alive`]).

use std::path::{Path, PathBuf};

/// The file of the record in the directory of a machine.
pub const RECORD: &str = "machine.json";

/// The default lifetime of a detached machine: 24 h (an estimate of a work
/// day and a night; `--timeout` changes it).
pub const DEFAULT_LIFETIME_SECS: u64 = 24 * 3600;

/// One machine.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Record {
    pub name: String,
    /// 64 hex digits, as docker's container id (TODO/machine.md T-2042);
    /// empty in a record written before it.
    pub id: String,
    /// The image as the caller wrote it, for example `windows:dos`.
    pub image: String,
    /// The base or golden image under the overlay.
    pub base: String,
    /// The kind of the boot line: `dos`, `mailbox` or `desktop`.
    pub flavor: String,
    /// Seconds since the epoch.
    pub created: u64,
    pub lifetime: u64,
    /// The memory of the guest in MiB: the `-m` of the emulator, which the
    /// keeper of a Linux guest writes before the boot (TODO/cli.md
    /// T-2309); 0 where unknown.
    pub memory_mib: u64,
    /// The vCPUs of the guest, the `-smp` of the emulator (TODO/cli.md
    /// T-2309); 0 where unknown.
    pub cpus: u32,
    pub keeper_pid: u32,
    pub keeper_start: u64,
    pub emulator_pid: u32,
    pub emulator_start: u64,
    /// Empty while the machine runs; else how it ended.
    pub ended: String,
    /// The forwards of `-p`, as `PROTO:IP:HOST:GUEST`, separated by `,`.
    pub forwards: String,
    /// The command of a Linux guest, words separated by a space, for `ps`.
    pub command: String,
    /// `none` where `--podvm-net none` isolates the NIC of a desktop guest
    /// (TODO/machine.md T-1869); else empty.
    pub net: String,
    /// The `-v` of a Linux guest, one line each: `MODE`, the host path and
    /// the guest path, separated by a tab (TODO/machine.md T-2290); empty
    /// for none. `inspect` lists them in `.Mounts`.
    pub volumes: String,
    /// The isolation grade of a Linux guest from its accelerator
    /// (`hardware_vm`, `pvm_vm`, `unknown_vm` or `emulated_vm`), which the
    /// keeper writes before the boot (TODO/cli.md T-2305); empty where
    /// unknown.
    pub grade: String,
}

/// The directory of all machines: `PODVM_MACHINES_DIR` where it is set,
/// else `windows/machines` in the store ([`crate::places`]).
pub fn root() -> PathBuf {
    crate::places::machines_in(&crate::places::process)
}

/// A name of a machine: a letter or digit, then letters, digits, `_`, `.`
/// and `-`, at most 64 bytes (the rule of a docker name).
pub fn valid_name(name: &str) -> bool {
    let b = name.as_bytes();
    !b.is_empty()
        && b.len() <= 64
        && b[0].is_ascii_alphanumeric()
        && b.iter()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'.' | b'-'))
}

/// The start time of a process in clock ticks after the boot, from the
/// text of `/proc/PID/stat`: field 22, counted after the `)` that ends the
/// name (a name can hold spaces and parentheses).
pub fn parse_start(stat: &str) -> Option<u64> {
    let rest = &stat[stat.rfind(')')? + 1..];
    // After `)`: field 3 (state) is the first; field 22 is the 20th.
    rest.split_whitespace().nth(19)?.parse().ok()
}

/// The state of a process (field 3 of `/proc/PID/stat`): `Z` is a zombie.
pub fn parse_state(stat: &str) -> Option<char> {
    stat[stat.rfind(')')? + 1..]
        .split_whitespace()
        .next()?
        .chars()
        .next()
}

/// The start time of `pid`, or `None` where no such process runs: a
/// zombie has ended, though its entry stays until its parent reaps it.
pub fn start_of(pid: u32) -> Option<u64> {
    if pid == 0 {
        return None;
    }
    let stat = std::fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
    if parse_state(&stat)? == 'Z' {
        return None;
    }
    parse_start(&stat)
}

/// The QMP socket of the machine `name` whose records are under `root`:
/// in the runtime directory (`XDG_RUNTIME_DIR`, else the temporary
/// directory), as a socket path holds at most 107 bytes and the directory
/// of a machine can be longer. A digest of `root` keeps two stores apart.
pub fn socket(root: &Path, name: &str) -> PathBuf {
    runtime_path(root, name, "qmp")
}

/// TODO/machine.md T-1899: the VNC socket of the machine `name`, beside
/// its QMP socket.
pub fn vnc_socket(root: &Path, name: &str) -> PathBuf {
    runtime_path(root, name, "vnc")
}

/// TODO/machine.md T-1750: the exec port of a Linux guest of the machine
/// tier (`run -d --podvm-tier=machine`).
pub fn exec_socket(root: &Path, name: &str) -> PathBuf {
    runtime_path(root, name, "exec")
}

/// TODO/machine.md T-1868: the socket of the virtio-serial channel of the
/// QEMU Guest Agent of a full Windows machine, beside its QMP socket.
pub fn qga_socket(root: &Path, name: &str) -> PathBuf {
    runtime_path(root, name, "qga")
}

/// The longest path of a Unix socket: `sun_path` holds 108 bytes with
/// the NUL.
pub const SOCKET_PATH_MAX: usize = 107;

/// FNV-1a: short, stable, and no crate.
fn fnv(bytes: &[u8]) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for b in bytes {
        h = (h ^ u32::from(*b)).wrapping_mul(0x0100_0193);
    }
    h
}

/// A file of the machine `name` in the runtime directory, with the
/// extension `ext`: a short path for a Unix socket.
pub fn runtime_path(root: &Path, name: &str, ext: &str) -> PathBuf {
    let dir = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    runtime_path_in(&dir, root, name, ext)
}

/// [`runtime_path`] in `dir`. A long `dir` (a deep `TMPDIR`) or a long
/// `name` must not give a path that `bind` and `connect` refuse: the name
/// goes to its digest first, then the directory goes to `/tmp`. A digest
/// of `root` keeps two stores apart, and a digest of `name` two machines.
pub fn runtime_path_in(dir: &Path, root: &Path, name: &str, ext: &str) -> PathBuf {
    let h = fnv(root.as_os_str().as_encoded_bytes());
    let n = fnv(name.as_bytes());
    let full = dir.join(format!("podvm-m-{h:08x}-{name}.{ext}"));
    if full.as_os_str().len() <= SOCKET_PATH_MAX {
        return full;
    }
    let short = format!("podvm-m-{h:08x}-{n:08x}.{ext}");
    let p = dir.join(&short);
    if p.as_os_str().len() <= SOCKET_PATH_MAX {
        return p;
    }
    Path::new("/tmp").join(short)
}

/// True when `pid` runs and started at `start`: the process of the record.
pub fn alive(pid: u32, start: u64) -> bool {
    start != 0 && start_of(pid) == Some(start)
}

impl Record {
    /// True while the emulator of the record runs.
    pub fn running(&self) -> bool {
        alive(self.emulator_pid, self.emulator_start)
    }

    /// The JSON of the record: one object, each value a string.
    pub fn to_json(&self) -> String {
        let pairs: [(&str, String); 19] = [
            ("name", self.name.clone()),
            ("id", self.id.clone()),
            ("image", self.image.clone()),
            ("base", self.base.clone()),
            ("flavor", self.flavor.clone()),
            ("created", self.created.to_string()),
            ("lifetime", self.lifetime.to_string()),
            ("memory_mib", self.memory_mib.to_string()),
            ("cpus", self.cpus.to_string()),
            ("keeper_pid", self.keeper_pid.to_string()),
            ("keeper_start", self.keeper_start.to_string()),
            ("emulator_pid", self.emulator_pid.to_string()),
            ("emulator_start", self.emulator_start.to_string()),
            ("ended", self.ended.clone()),
            ("forwards", self.forwards.clone()),
            ("command", self.command.clone()),
            ("net", self.net.clone()),
            ("volumes", self.volumes.clone()),
            ("grade", self.grade.clone()),
        ];
        let body: Vec<String> = pairs
            .iter()
            .map(|(k, v)| format!("{}:{}", crate::qmp::json_text(k), crate::qmp::json_text(v)))
            .collect();
        format!("{{{}}}\n", body.join(","))
    }

    /// The record of a JSON text that [`Record::to_json`] wrote.
    pub fn from_json(text: &str) -> Option<Record> {
        let members = flat_members(text)?;
        let s = |k: &str| {
            members
                .iter()
                .find(|(n, _)| n == k)
                .map(|(_, v)| v.clone())
                .unwrap_or_default()
        };
        let n = |k: &str| s(k).parse::<u64>().unwrap_or(0);
        let name = s("name");
        valid_name(&name).then(|| Record {
            name,
            id: s("id"),
            image: s("image"),
            base: s("base"),
            flavor: s("flavor"),
            created: n("created"),
            lifetime: n("lifetime"),
            memory_mib: n("memory_mib"),
            cpus: u32::try_from(n("cpus")).unwrap_or(0),
            keeper_pid: n("keeper_pid") as u32,
            keeper_start: n("keeper_start"),
            emulator_pid: n("emulator_pid") as u32,
            emulator_start: n("emulator_start"),
            ended: s("ended"),
            forwards: s("forwards"),
            command: s("command"),
            net: s("net"),
            volumes: s("volumes"),
            grade: s("grade"),
        })
    }

    /// The STATUS column of `ps`.
    pub fn status(&self) -> String {
        if self.running() {
            "Up".to_string()
        } else if self.ended.is_empty() {
            "Exited (the emulator is gone)".to_string()
        } else {
            format!("Exited ({})", self.ended)
        }
    }
}

/// One JSON string at the start of `t` (after its `"`): the text and the
/// rest after the closing `"`.
fn string_at(t: &str) -> Option<(String, &str)> {
    let mut out = String::new();
    let mut it = t.char_indices();
    while let Some((i, c)) = it.next() {
        match c {
            '"' => return Some((out, &t[i + 1..])),
            '\\' => match it.next()?.1 {
                'u' => {
                    let hex: String = (0..4).filter_map(|_| it.next().map(|x| x.1)).collect();
                    out.push(char::from_u32(u32::from_str_radix(&hex, 16).ok()?)?);
                }
                'n' => out.push('\n'),
                't' => out.push('\t'),
                e => out.push(e),
            },
            c => out.push(c),
        }
    }
    None
}

/// The members of one flat JSON object whose values are strings, as
/// [`Record::to_json`] writes it; `None` for another shape.
fn flat_members(text: &str) -> Option<Vec<(String, String)>> {
    let mut rest = text.trim().strip_prefix('{')?.trim_start();
    let mut v = Vec::new();
    while let Some(r) = rest.strip_prefix('"') {
        let (k, r) = string_at(r)?;
        let r = r
            .trim_start()
            .strip_prefix(':')?
            .trim_start()
            .strip_prefix('"')?;
        let (val, r) = string_at(r)?;
        v.push((k, val));
        let r = r.trim_start();
        rest = r.strip_prefix(',').unwrap_or(r).trim_start();
    }
    rest.starts_with('}').then_some(v)
}

/// The directory of the machine `name` under `root`.
pub fn dir_in(root: &Path, name: &str) -> PathBuf {
    root.join(name)
}

/// Read the record of `name` under `root`.
pub fn read(root: &Path, name: &str) -> Option<Record> {
    Record::from_json(&std::fs::read_to_string(dir_in(root, name).join(RECORD)).ok()?)
}

/// Write the record under `root`, so that a reader never sees half a
/// record (`pod_core::files::replace`, TODO/deps.md T-2066).
pub fn write(root: &Path, r: &Record) -> std::io::Result<()> {
    use pod_core::files::{replace, Mode};
    let path = dir_in(root, &r.name).join(RECORD);
    replace(&path, r.to_json().as_bytes(), Mode::Exact(0o644)).map(drop)
}

/// Each machine under `root`, by name.
pub fn list(root: &Path) -> Vec<Record> {
    let mut v: Vec<Record> = std::fs::read_dir(root)
        .map(|d| {
            d.flatten()
                .filter_map(|e| read(root, &e.file_name().to_string_lossy()))
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| a.name.cmp(&b.name));
    v
}

impl Record {
    /// The id of the record, or its name where a record has none.
    pub fn id_or_name(&self) -> &str {
        if self.id.is_empty() {
            &self.name
        } else {
            &self.id
        }
    }
}

/// A new id of 64 hex digits from the random source of the kernel; where
/// it does not read, one from the clock, the pid and `name` (TODO/machine.md
/// T-2042: a run that cannot read the source still gets an id).
pub fn new_id(name: &str) -> String {
    use std::io::Read;
    let mut b = [0u8; 32];
    if std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut b))
        .is_err()
    {
        use std::hash::{Hash, Hasher};
        let t = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        for (i, chunk) in b.chunks_mut(8).enumerate() {
            let mut h = std::collections::hash_map::DefaultHasher::new();
            (t, std::process::id(), name, i).hash(&mut h);
            chunk.copy_from_slice(&h.finish().to_be_bytes());
        }
    }
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// The shortest prefix of an id that finds a machine: the 12 digits of the
/// CONTAINER ID column of `ps`.
pub const ID_PREFIX: usize = 12;

/// The machine of `want` under `root` (TODO/machine.md T-2042): the one
/// with that name, else the one whose id starts with `want`, where `want`
/// is [`ID_PREFIX`] hex digits or more and one id only starts so.
pub fn find_in(root: &Path, want: &str) -> Option<Record> {
    if valid_name(want)
        && let Some(r) = read(root, want)
    {
        return Some(r);
    }
    if want.len() < ID_PREFIX || !want.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let mut hits = list(root).into_iter().filter(|r| r.id.starts_with(want));
    let one = hits.next()?;
    hits.next().is_none().then_some(one)
}

#[cfg(test)]
mod tests;
