//! The architectures of a foreign image: one table for the OCI name, the
//! name of qemu-user, the ELF machine and the `binfmt_misc` magic and mask
//! (TODO/enter.md T-1651 has the emulate tier that reads it too).
//!
//! The magic and the mask are the values of the script `qemu-binfmt-conf.sh`
//! of qemu 8.2.2, word for word. A registration selects a file where
//! `file[i] & mask[i] == magic[i]` for each byte. The table gives each
//! byte of a header of that machine, so a test can check each row against
//! its own class, byte order and machine number.
//!
//! The parts of this module have no other dependency on podvm: they can
//! move to `pod-enter` (podcrates) as one module.

pub mod host;
pub mod register;

/// One architecture of an image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Arch {
    /// The OCI name (`GOARCH`).
    pub oci: &'static str,
    /// Other names of the same architecture (`uname -m`, qemu).
    pub aliases: &'static [&'static str],
    /// The name of qemu-user: `qemu-NAME-static`.
    pub qemu: &'static str,
    /// The ELF `e_machine`.
    pub machine: u16,
    /// `ELFCLASS64` (else `ELFCLASS32`).
    pub class64: bool,
    /// `ELFDATA2MSB` (else `ELFDATA2LSB`).
    pub big_endian: bool,
    /// The magic of the registration: the first 20 bytes of an ELF header.
    pub magic: [u8; 20],
    /// The mask of the registration.
    pub mask: [u8; 20],
}

const fn le(class: u8, m: [u8; 2]) -> [u8; 20] {
    [
        0x7f, b'E', b'L', b'F', class, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 0, m[0], m[1],
    ]
}

const fn be(class: u8, m: [u8; 2]) -> [u8; 20] {
    [
        0x7f, b'E', b'L', b'F', class, 2, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, m[0], m[1],
    ]
}

/// The mask of most rows: the OS ABI byte is free, and `e_type` takes
/// `ET_EXEC` (2) and `ET_DYN` (3).
const MASK_LE: [u8; 20] = [
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0xfe, 0xff, 0xff, 0xff,
];
const MASK_BE: [u8; 20] = [
    0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0xff, 0xfe, 0xff, 0xff,
];
/// x86: the class and the byte order bytes take one bit less (qemu's own).
const MASK_X86: [u8; 20] = [
    0xff, 0xff, 0xff, 0xff, 0xff, 0xfe, 0xfe, 0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
    0xfe, 0xff, 0xff, 0xff,
];

/// Each architecture that podvm can give to qemu-user.
pub const ARCHES: [Arch; 9] = [
    Arch {
        oci: "amd64",
        aliases: &["x86_64"],
        qemu: "x86_64",
        machine: 62,
        class64: true,
        big_endian: false,
        magic: le(2, [0x3e, 0]),
        mask: MASK_X86,
    },
    Arch {
        oci: "386",
        aliases: &["i386", "i686"],
        qemu: "i386",
        machine: 3,
        class64: false,
        big_endian: false,
        magic: le(1, [3, 0]),
        mask: MASK_X86,
    },
    Arch {
        oci: "arm64",
        aliases: &["aarch64"],
        qemu: "aarch64",
        machine: 183,
        class64: true,
        big_endian: false,
        magic: le(2, [0xb7, 0]),
        mask: MASK_LE,
    },
    Arch {
        oci: "arm",
        aliases: &["armv7l", "armhf"],
        qemu: "arm",
        machine: 40,
        class64: false,
        big_endian: false,
        magic: le(1, [0x28, 0]),
        mask: MASK_LE,
    },
    Arch {
        oci: "riscv64",
        aliases: &[],
        qemu: "riscv64",
        machine: 243,
        class64: true,
        big_endian: false,
        magic: le(2, [0xf3, 0]),
        mask: MASK_LE,
    },
    Arch {
        oci: "loong64",
        aliases: &["loongarch64"],
        qemu: "loongarch64",
        machine: 258,
        class64: true,
        big_endian: false,
        magic: le(2, [0x02, 0x01]),
        // qemu's own: the OS ABI takes 0 to 3, and the ABI version is free.
        mask: [
            0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xfc, 0x00, 0xff, 0xff, 0xff, 0xff, 0xff,
            0xff, 0xff, 0xfe, 0xff, 0xff, 0xff,
        ],
    },
    Arch {
        oci: "ppc64le",
        aliases: &["ppc64el"],
        qemu: "ppc64le",
        machine: 21,
        class64: true,
        big_endian: false,
        magic: le(2, [0x15, 0]),
        // qemu's own: the high byte of the machine is free.
        mask: [
            0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x00, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff,
            0xff, 0xff, 0xfe, 0xff, 0xff, 0x00,
        ],
    },
    Arch {
        oci: "ppc64",
        aliases: &[],
        qemu: "ppc64",
        machine: 21,
        class64: true,
        big_endian: true,
        magic: be(2, [0, 0x15]),
        mask: MASK_BE,
    },
    Arch {
        oci: "s390x",
        aliases: &[],
        qemu: "s390x",
        machine: 22,
        class64: true,
        big_endian: true,
        magic: be(2, [0, 0x16]),
        mask: MASK_BE,
    },
];

/// The row of an OCI name or of an alias.
pub fn by_name(arch: &str) -> Option<&'static Arch> {
    ARCHES
        .iter()
        .find(|a| a.oci == arch || a.aliases.contains(&arch))
}

impl Arch {
    /// Does the header `head` (the first bytes of a file) select this row?
    #[cfg(test)]
    pub fn selects(&self, head: &[u8]) -> bool {
        head.len() >= self.magic.len()
            && self
                .magic
                .iter()
                .zip(&self.mask)
                .zip(head)
                .all(|((m, k), h)| h & k == m & k)
    }

    /// The line for `register` of `binfmt_misc`: each byte of the magic and
    /// the mask as `\xHH`, so that no byte is a `:` of the format. Err where
    /// the name or the interpreter cannot go in the line.
    pub fn register_line(
        &self,
        name: &str,
        interpreter: &str,
        flags: &str,
    ) -> Result<String, String> {
        let bad = |s: &str| s.is_empty() || s.contains([':', '\n', '\0', '/']);
        if bad(name) {
            return Err(format!(
                "the registration name {name:?} cannot go in a binfmt_misc line"
            ));
        }
        if !interpreter.starts_with('/') || interpreter.contains([':', '\n', '\0']) {
            return Err(format!(
                "the interpreter path {interpreter:?} cannot go in a binfmt_misc line (it must be absolute, with no ':')"
            ));
        }
        let hex = |b: &[u8; 20]| b.iter().map(|x| format!("\\x{x:02x}")).collect::<String>();
        let line = format!(
            ":{name}:M:0:{}:{}:{interpreter}:{flags}",
            hex(&self.magic),
            hex(&self.mask)
        );
        // The kernel's `MAX_REGISTER_LENGTH`.
        if line.len() > 1920 {
            return Err(format!(
                "the binfmt_misc line for {interpreter:?} is longer than 1920 bytes"
            ));
        }
        Ok(line)
    }
}

#[cfg(test)]
mod tests;
