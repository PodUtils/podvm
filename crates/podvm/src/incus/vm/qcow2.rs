//! A qcow2 file of a raw disk of parts, with no tool of the host
//! (TODO/machine.md T-1998). incusd takes the disk of a VM image as qcow2
//! only: it reads the image with `qemu-img info -f qcow2` and refuses each
//! other format.
//!
//! The format and the writer are `pod_guest::qcow2` (PodUtils/podvm#705
//! ask 2, #743): qcow2 version 3 with 64 KiB clusters and 16-bit reference
//! counts, a cluster of zeros left out, and the holes of a sparse file
//! passed over. The GPT of the root disk of an incus VM is bytes before
//! and after the file of its file system, so the raw disk is a [`Disk`] of
//! parts ([`Part`]), which [`write_disk`] writes.

pub use pod_guest::qcow2::{write_disk, Disk, Part, CLUSTER};
#[cfg(test)]
pub use pod_guest::qcow2::{COPIED, L2_ENTRIES, REFS_PER_BLOCK};
