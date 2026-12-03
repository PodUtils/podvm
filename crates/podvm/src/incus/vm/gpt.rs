//! The GUID partition table of the root disk of an incus VM
//! (TODO/machine.md T-1998).
//!
//! incusd grows the root volume of a VM to the size of its root device,
//! and after the grow it runs `sgdisk --move-second-header` on the volume.
//! On a disk with no partition table, sgdisk makes a new empty GPT and
//! writes it over sectors 0 to 33: the superblock of an ext4 file system
//! at the start of the disk goes, and the initramfs of the image does not
//! find `LABEL=...` (run 47029715614 of `kvm.yml`; on incus 6.0.4 the
//! volume had an empty GPT and the backup superblock at 128 MiB).
//!
//! So the disk has a GPT with one partition of the type "Linux file
//! system", and the file system is in that partition. sgdisk then moves the
//! backup header to the new end of the disk and changes nothing else. The
//! layout ([`Layout`]):
//!
//! * sector 0: a protective MBR; sector 1: the header; sectors 2 to 33:
//!   128 entries of 128 bytes;
//! * the partition from [`START`] (1 MiB), with the bytes of the file
//!   system; its name is the label of the file system;
//! * free space to the next MiB, then one MiB whose last 33 sectors hold
//!   the backup entries and the backup header.

/// The bytes of a sector.
pub const SECTOR: u64 = 512;
/// The first byte of the partition.
pub const START: u64 = 1 << 20;
/// The entries of each table, and the bytes of one entry.
pub const ENTRIES: u64 = 128;
pub const ENTRY: u64 = 128;
/// The sectors of the entries.
pub const ENTRY_SECTORS: u64 = ENTRIES * ENTRY / SECTOR;
/// The type "Linux file system data" (0FC63DAF-8483-4772-8E79-3D69D8477DE4),
/// in the byte order of a GPT.
pub const LINUX_FS: [u8; 16] = [
    0xaf, 0x3d, 0xc6, 0x0f, 0x83, 0x84, 0x72, 0x47, 0x8e, 0x79, 0x3d, 0x69, 0xd8, 0x47, 0x7d, 0xe4,
];
const MIB: u64 = 1 << 20;

/// The GPT of a disk that holds a file system of `fs_bytes`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    /// The bytes of the file system: a whole count of sectors.
    pub fs_bytes: u64,
    /// The bytes of the disk.
    pub size: u64,
}

/// The names of a disk: its GUID, the GUID of its partition, and the
/// name of the partition (at most 36 characters).
#[derive(Debug, Clone)]
pub struct Ids<'a> {
    pub disk: [u8; 16],
    pub part: [u8; 16],
    pub name: &'a str,
}

/// A GUID of version 4 from 16 bytes, in the byte order of a GPT.
pub fn guid(mut b: [u8; 16]) -> [u8; 16] {
    b[7] = (b[7] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    b
}

fn crc32(b: &[u8]) -> u32 {
    let mut c = flate2::Crc::new();
    c.update(b);
    c.sum()
}

impl Layout {
    /// The layout for a file system of `fs_bytes`.
    pub fn of(fs_bytes: u64) -> Result<Layout, String> {
        if fs_bytes == 0 || !fs_bytes.is_multiple_of(SECTOR) {
            return Err(format!(
                "a file system of {fs_bytes} bytes is not a whole count of sectors"
            ));
        }
        let size = START
            .checked_add(fs_bytes)
            .and_then(|e| e.checked_next_multiple_of(MIB))
            .and_then(|e| e.checked_add(MIB))
            .ok_or_else(|| format!("a file system of {fs_bytes} bytes is too large"))?;
        Ok(Layout { fs_bytes, size })
    }

    /// The last sector of the disk.
    pub fn last(&self) -> u64 {
        self.size / SECTOR - 1
    }

    /// The first and the last sector of the partition.
    pub fn part(&self) -> (u64, u64) {
        (START / SECTOR, (START + self.fs_bytes) / SECTOR - 1)
    }

    /// The 128 entries: the partition, then 127 empty ones.
    fn entries(&self, ids: &Ids) -> Vec<u8> {
        let mut e = vec![0u8; (ENTRIES * ENTRY) as usize];
        let (first, last) = self.part();
        e[..16].copy_from_slice(&LINUX_FS);
        e[16..32].copy_from_slice(&ids.part);
        e[32..40].copy_from_slice(&first.to_le_bytes());
        e[40..48].copy_from_slice(&last.to_le_bytes());
        for (k, u) in ids.name.encode_utf16().take(36).enumerate() {
            e[56 + 2 * k..58 + 2 * k].copy_from_slice(&u.to_le_bytes());
        }
        e
    }

    /// The header at `me`, with its other copy at `other` and its entries
    /// at `table`: one sector.
    fn header(&self, ids: &Ids, entries_crc: u32, me: u64, other: u64, table: u64) -> Vec<u8> {
        let mut h = vec![0u8; SECTOR as usize];
        let mut put = |at: usize, v: &[u8]| h[at..at + v.len()].copy_from_slice(v);
        put(0, b"EFI PART");
        put(8, &0x0001_0000u32.to_le_bytes());
        put(12, &92u32.to_le_bytes());
        put(24, &me.to_le_bytes());
        put(32, &other.to_le_bytes());
        put(40, &(2 + ENTRY_SECTORS).to_le_bytes());
        put(48, &(self.last() - 1 - ENTRY_SECTORS).to_le_bytes());
        put(56, &ids.disk);
        put(72, &table.to_le_bytes());
        put(80, &(ENTRIES as u32).to_le_bytes());
        put(84, &(ENTRY as u32).to_le_bytes());
        put(88, &entries_crc.to_le_bytes());
        let crc = crc32(h.split_at(92).0);
        h[16..20].copy_from_slice(&crc.to_le_bytes());
        h
    }

    /// The bytes from sector 0: the protective MBR, the header and the
    /// entries (34 sectors).
    pub fn head(&self, ids: &Ids) -> Vec<u8> {
        let entries = self.entries(ids);
        let crc = crc32(&entries);
        let mut b = vec![0u8; SECTOR as usize];
        // The one partition of the MBR: type 0xEE from sector 1 to the end.
        let sectors = u32::try_from(self.last()).unwrap_or(u32::MAX);
        b[446..462].copy_from_slice(&[
            0x00, 0x00, 0x02, 0x00, 0xee, 0xff, 0xff, 0xff, 1, 0, 0, 0, 0, 0, 0, 0,
        ]);
        b[458..462].copy_from_slice(&sectors.to_le_bytes());
        b[510] = 0x55;
        b[511] = 0xaa;
        b.extend(self.header(ids, crc, 1, self.last(), 2));
        b.extend(entries);
        b
    }

    /// The last `len` bytes of the disk (`len` a whole count of sectors of
    /// at least 33): zeros, the backup entries and the backup header.
    pub fn tail(&self, ids: &Ids, len: u64) -> Vec<u8> {
        let entries = self.entries(ids);
        let crc = crc32(&entries);
        let table = self.last() - ENTRY_SECTORS;
        let mut b = vec![0u8; (len - (ENTRY_SECTORS + 1) * SECTOR) as usize];
        b.extend(entries);
        b.extend(self.header(ids, crc, self.last(), 1, table));
        b
    }
}
