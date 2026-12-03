//! A qcow2 file of a raw disk of parts, with no tool of the host
//! (TODO/machine.md T-1998). incusd takes the disk of a VM image as qcow2
//! only: it reads the image with `qemu-img info -f qcow2` and refuses each
//! other format.
//!
//! The format is `pod_guest::qcow2` (PodUtils/podvm#705, ask 2): qcow2
//! version 3 with 64 KiB clusters and 16-bit reference counts, a cluster
//! of zeros left out, and the holes of a sparse file passed over. podvm
//! keeps only the disk of parts ([`Disk`]): the GPT of the root disk of an
//! incus VM is bytes before and after the file of its file system, so the
//! raw disk is never one file. `pod_guest::qcow2::write` takes one raw file
//! only; the parts are an ask to podcrates (TODO/machine.md T-1998).

use std::fs::File;
use std::os::unix::fs::FileExt;

pub use pod_guest::qcow2::{Layout, CLUSTER};
#[cfg(test)]
pub use pod_guest::qcow2::{COPIED, L2_ENTRIES, REFS_PER_BLOCK};

/// A part of a raw disk: bytes, or the first bytes of a file, at an
/// offset of the disk. Each part starts on a cluster, and no two parts
/// share a cluster.
#[derive(Debug)]
pub enum Part<'a> {
    Bytes(u64, Vec<u8>),
    File(u64, &'a File, u64),
}

impl Part<'_> {
    fn at(&self) -> u64 {
        match self {
            Part::Bytes(at, _) | Part::File(at, _, _) => *at,
        }
    }
    fn len(&self) -> u64 {
        match self {
            Part::Bytes(_, b) => b.len() as u64,
            Part::File(_, _, len) => *len,
        }
    }
    /// The first cluster of the disk past the part.
    fn end_cluster(&self) -> u64 {
        (self.at() + self.len()).div_ceil(CLUSTER)
    }
    /// Read the part's bytes from `off` (an offset in the part) into `buf`.
    fn read_at(&self, buf: &mut [u8], off: u64) -> std::io::Result<()> {
        match self {
            Part::Bytes(_, b) => {
                buf.copy_from_slice(&b[off as usize..off as usize + buf.len()]);
                Ok(())
            }
            Part::File(_, f, _) => f.read_exact_at(buf, off),
        }
    }
}

/// A raw disk of `size` bytes made of `parts`; zeros elsewhere.
pub struct Disk<'a> {
    pub size: u64,
    pub parts: Vec<Part<'a>>,
}

impl<'a> Disk<'a> {
    /// The disk of `parts`, in order: Err where a part does not start on
    /// a cluster, shares a cluster with the part before it, or ends past
    /// `size`.
    pub fn new(size: u64, parts: Vec<Part<'a>>) -> Result<Disk<'a>, String> {
        if size == 0 || !size.is_multiple_of(512) {
            return Err(format!(
                "the raw disk has {size} bytes, not a whole count of sectors"
            ));
        }
        let mut free = 0u64;
        for p in &parts {
            let end = p.at().checked_add(p.len()).filter(|e| *e <= size);
            if !p.at().is_multiple_of(CLUSTER) || p.at() / CLUSTER < free || end.is_none() {
                return Err(format!(
                    "a part of {} bytes at {} of a disk of {size} bytes does not fit its \
                     clusters",
                    p.len(),
                    p.at()
                ));
            }
            free = p.end_cluster();
        }
        Ok(Disk { size, parts })
    }

    /// The clusters that hold a byte that is not zero, sorted.
    pub fn used_clusters(&self) -> std::io::Result<Vec<u64>> {
        let mut out: Vec<u64> = Vec::new();
        let mut buf = vec![0u8; CLUSTER as usize];
        for p in &self.parts {
            let base = p.at() / CLUSTER;
            match p {
                // A file: its clusters with a byte that is not zero, with
                // its holes passed over (`SEEK_DATA`, `SEEK_HOLE`).
                Part::File(_, f, len) => {
                    for c in pod_guest::qcow2::used_clusters(f, *len)? {
                        if out.last() != Some(&(base + c)) {
                            out.push(base + c);
                        }
                    }
                }
                Part::Bytes(_, b) => {
                    for c in 0..(b.len() as u64).div_ceil(CLUSTER) {
                        if out.last() != Some(&(base + c)) {
                            let n = self.read_cluster(base + c, &mut buf)?;
                            if buf[..n].iter().any(|&b| b != 0) {
                                out.push(base + c);
                            }
                        }
                    }
                }
            }
        }
        Ok(out)
    }

    /// Read the cluster `c` into `buf`; the bytes of the disk in it (the
    /// last cluster can be short).
    fn read_cluster(&self, c: u64, buf: &mut [u8]) -> std::io::Result<usize> {
        let at = c * CLUSTER;
        let n = (self.size - at).min(CLUSTER) as usize;
        buf.fill(0);
        if let Some(p) = self
            .parts
            .iter()
            .find(|p| p.at() <= at && c < p.end_cluster())
        {
            let off = at - p.at();
            let k = (p.len() - off).min(n as u64) as usize;
            p.read_at(&mut buf[..k], off)?;
        }
        Ok(n)
    }
}

/// Write the qcow2 file of `disk` into `out`, a new empty file. The bytes
/// of the file.
pub fn write_disk(disk: &Disk, out: &File) -> Result<u64, String> {
    let io = |e: std::io::Error| format!("the qcow2 disk: {e}");
    let used = disk.used_clusters().map_err(io)?;
    let l = Layout::of(disk.size, used);
    out.write_all_at(&l.header(), 0).map_err(io)?;
    for (at, bytes) in l.tables() {
        out.write_all_at(&bytes, at).map_err(io)?;
    }
    let mut buf = vec![0u8; CLUSTER as usize];
    for (n, c) in l.data.iter().enumerate() {
        disk.read_cluster(*c, &mut buf).map_err(io)?;
        out.write_all_at(&buf, l.data_offset(n)).map_err(io)?;
    }
    let len = l.total() * CLUSTER;
    out.set_len(len).map_err(io)?;
    Ok(len)
}
