//! Decode and validate an embedded interposer on its first use.
//!
//! TODO/deps.md T-0910: build.rs packs the present objects as one xz stream,
//! in the order GNU, GNU234, MUSL. An absent object has the size 0 and no
//! bytes in the stream. The first use decodes the whole stream once.

use std::sync::OnceLock;

/// The xz stream of build.rs, or no bytes where no object was built.
static PACK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/interpose.xz"));

/// The raw size of each object as build.rs measured it, in the order of the
/// stream.
const SIZES: [&str; 3] = [
    env!("PODVM_INTERPOSE_GNU_SIZE"),
    env!("PODVM_INTERPOSE_GNU234_SIZE"),
    env!("PODVM_INTERPOSE_MUSL_SIZE"),
];

static DECODED: OnceLock<Option<Box<[u8]>>> = OnceLock::new();

pub(super) struct Embedded {
    /// The position of the object in [`SIZES`] and in the stream.
    index: usize,
}

impl Embedded {
    const fn new(index: usize) -> Self {
        Self { index }
    }

    pub(super) fn present(&self) -> bool {
        sizes().is_some_and(|s| s[self.index] > 0)
    }

    pub(super) fn bytes(&self) -> Option<&'static [u8]> {
        let sizes = sizes()?;
        let size = sizes[self.index];
        if size == 0 {
            return None;
        }
        let total = sizes.iter().try_fold(0usize, |a, s| a.checked_add(*s))?;
        let all = DECODED
            .get_or_init(|| decode_pack(PACK, total))
            .as_deref()?;
        let offset: usize = sizes[..self.index].iter().sum();
        all.get(offset..offset.checked_add(size)?)
    }
}

/// The sizes of build.rs, or None where one does not parse.
fn sizes() -> Option<[usize; 3]> {
    let mut out = [0; 3];
    for (o, s) in out.iter_mut().zip(SIZES) {
        *o = s.parse().ok()?;
    }
    Some(out)
}

/// The largest dictionary the decoder takes. build.rs sets the dictionary
/// to the size of the run (about 2 MiB for three objects); a stream that asks
/// for more is not one of build.rs and gives None.
const DICT_MAX: usize = 16 << 20;

/// Decode exactly `total` bytes from the whole of `xz`. A stream that is
/// short, long, damaged (the xz check included), or that has bytes after
/// its end gives None.
///
/// ⚠ `xz4rust::XzReader` keeps the bytes of the last block in its buffer at
/// the end of the stream, so it cannot tell that the input ends there. The
/// decoder over the slice counts each byte that it takes.
fn decode_pack(xz: &[u8], total: usize) -> Option<Box<[u8]>> {
    if total == 0 {
        return None;
    }
    // One byte more than the run: a stream that fills it is too long.
    let room = total.checked_add(1)?;
    let mut bytes = Vec::new();
    bytes.try_reserve_exact(room).ok()?;
    bytes.resize(room, 0);
    let mut decoder = xz4rust::XzDecoder::with_alloc_dict_size(xz4rust::DICT_SIZE_MIN, DICT_MAX);
    let (mut taken, mut made) = (0usize, 0usize);
    loop {
        let step = decoder
            .decode(xz.get(taken..)?, bytes.get_mut(made..)?)
            .ok()?;
        let (inp, out) = (step.input_consumed(), step.output_produced());
        taken = taken.checked_add(inp)?;
        made = made.checked_add(out)?;
        match step {
            xz4rust::XzNextBlockResult::EndOfStream(..) => break,
            // No progress: the input ended early or the output is full.
            xz4rust::XzNextBlockResult::NeedMoreData(..) if inp == 0 && out == 0 => return None,
            xz4rust::XzNextBlockResult::NeedMoreData(..) => {}
        }
    }
    if made != total || taken != xz.len() {
        return None;
    }
    bytes.truncate(total);
    Some(bytes.into_boxed_slice())
}

pub(super) static GNU: Embedded = Embedded::new(0);
// TODO/interpose.md T-1880. This object needs no libdl.so.2.
pub(super) static GNU234: Embedded = Embedded::new(1);
pub(super) static MUSL: Embedded = Embedded::new(2);

#[cfg(test)]
mod tests {
    use super::*;

    /// One xz stream as build.rs writes it.
    fn xz(raw: &[u8]) -> Vec<u8> {
        use lzma_rust2::{CheckType, XzOptions, XzWriter};
        use std::io::Write;

        let mut options = XzOptions::with_preset(6);
        options.set_check_sum_type(CheckType::Crc64);
        let mut w = XzWriter::new(Vec::new(), options).unwrap();
        w.write_all(raw).unwrap();
        w.finish().unwrap()
    }

    #[test]
    fn xz_pack_requires_exact_size_and_complete_stream() {
        let raw = b"\x7fELF test bytes, and more test bytes";
        let good = xz(raw);
        let decode = |b: &Vec<u8>, n: usize| decode_pack(b, n);
        let mut bad_check = good.clone();
        // The CRC64 sits before the index and the footer of the stream.
        let at = good.len() - 12 - 12 - 8;
        bad_check[at] ^= 1;
        let mut trailing = good.clone();
        trailing.push(0);
        let cases: [(&str, Vec<u8>, usize, bool); 7] = [
            ("exact", good.clone(), raw.len(), true),
            ("one byte short", good.clone(), raw.len() - 1, false),
            ("one byte long", good.clone(), raw.len() + 1, false),
            ("size zero", good.clone(), 0, false),
            (
                "cut stream",
                good[..good.len() - 1].to_vec(),
                raw.len(),
                false,
            ),
            ("bad check", bad_check, raw.len(), false),
            ("trailing byte", trailing, raw.len(), false),
        ];
        for (name, bytes, n, ok) in cases {
            let got = decode(&bytes, n);
            assert_eq!(got.is_some(), ok, "{name}");
            if ok {
                assert_eq!(got.as_deref(), Some(raw.as_slice()), "{name}");
            }
        }
    }

    #[test]
    fn embedded_objects_match_reported_digests() {
        use crate::machine::guest::kernel::sha256_hex;

        for (embedded, digest) in [
            (&GNU, env!("PODVM_INTERPOSE_GNU")),
            (&GNU234, env!("PODVM_INTERPOSE_GNU234")),
            (&MUSL, env!("PODVM_INTERPOSE_MUSL")),
        ] {
            if digest == "absent" {
                assert!(!embedded.present());
                assert!(embedded.bytes().is_none());
            } else {
                let raw = embedded.bytes().expect("decoding embedded object");
                assert_eq!(sha256_hex(raw), digest);
            }
        }
    }
}
