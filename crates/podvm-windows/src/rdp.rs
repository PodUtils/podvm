//! TODO/machine.md T-1869: the readiness check of RDP. podvm sends the
//! X.224 Connection Request of an RDP client itself (MS-RDPBCGR 2.2.1.1,
//! with an RDP Negotiation Request for TLS and CredSSP) and reads the
//! X.224 Connection Confirm (2.2.1.2). A confirm means that the RDP
//! service of the guest takes a client: a TCP accept alone comes from the
//! forward of QEMU, also while the guest still boots.
//!
//! ⛔ The reply is bounded: at most [`MAX_REPLY`] bytes and the timeout of
//! the caller for each read. podvm sends no credential.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
use std::time::Duration;

/// TPKT (version 3, length 19), the X.224 Connection Request (code 0xE0)
/// and an RDP Negotiation Request (type 1) for TLS and CredSSP (flags 3).
pub const REQUEST: [u8; 19] = [
    0x03, 0x00, 0x00, 0x13, // TPKT
    0x0e, 0xe0, 0x00, 0x00, 0x00, 0x00, 0x00, // X.224 CR
    0x01, 0x00, 0x08, 0x00, 0x03, 0x00, 0x00, 0x00, // RDP_NEG_REQ
];

/// The longest reply that the check reads. A confirm with its
/// negotiation response has 19 bytes.
pub const MAX_REPLY: usize = 64;

/// What a reply says: the X.224 Connection Confirm and the protocol that
/// the server selected, or why the reply is no confirm.
pub fn parse_confirm(b: &[u8]) -> Result<String, String> {
    if b.len() < 11 {
        return Err(format!(
            "the reply has {} bytes; an X.224 Connection Confirm has 11 or more",
            b.len()
        ));
    }
    if b[0] != 3 || b[1] != 0 {
        return Err(format!(
            "the reply is no TPKT (version byte 0x{:02x})",
            b[0]
        ));
    }
    let len = usize::from(u16::from_be_bytes([b[2], b[3]]));
    if len != b.len() {
        return Err(format!(
            "the TPKT length is {len}, and the reply has {} bytes",
            b.len()
        ));
    }
    if b[5] & 0xf0 != 0xd0 {
        return Err(format!(
            "the reply is no X.224 Connection Confirm (code 0x{:02x})",
            b[5]
        ));
    }
    if b.len() < 19 {
        return Ok("X.224 Connection Confirm, standard RDP security".to_string());
    }
    let value = u32::from_le_bytes([b[15], b[16], b[17], b[18]]);
    Ok(match (b[11], value) {
        (0x02, 0) => "X.224 Connection Confirm, standard RDP security".to_string(),
        (0x02, 1) => "X.224 Connection Confirm, TLS".to_string(),
        (0x02, 2) => "X.224 Connection Confirm, CredSSP".to_string(),
        (0x02, 8) => "X.224 Connection Confirm, RDSTLS".to_string(),
        (0x02, p) => format!("X.224 Connection Confirm, protocol 0x{p:x}"),
        (0x03, code) => format!("X.224 Connection Confirm, negotiation failure code {code}"),
        (t, _) => format!("X.224 Connection Confirm, negotiation type 0x{t:02x}"),
    })
}

/// Send [`REQUEST`] to `addr` and read the confirm, each step within
/// `timeout`.
pub fn confirm(addr: SocketAddr, timeout: Duration) -> Result<String, String> {
    let mut s =
        TcpStream::connect_timeout(&addr, timeout).map_err(|e| format!("connect {addr}: {e}"))?;
    s.set_read_timeout(Some(timeout))
        .and_then(|()| s.set_write_timeout(Some(timeout)))
        .map_err(|e| format!("{addr}: {e}"))?;
    s.write_all(&REQUEST)
        .map_err(|e| format!("send to {addr}: {e}"))?;
    let mut head = [0u8; 4];
    s.read_exact(&mut head).map_err(|e| {
        format!("read from {addr}: {e} (no reply: the service does not answer yet)")
    })?;
    let len = usize::from(u16::from_be_bytes([head[2], head[3]]));
    if head[0] != 3 || !(4..=MAX_REPLY).contains(&len) {
        return Err(format!(
            "{addr}: the reply is no TPKT of 4 to {MAX_REPLY} bytes (version 0x{:02x}, length {len})",
            head[0]
        ));
    }
    let mut b = head.to_vec();
    b.resize(len, 0);
    s.read_exact(&mut b[4..])
        .map_err(|e| format!("read from {addr}: {e}"))?;
    parse_confirm(&b)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cc(neg: Option<(u8, u32)>) -> Vec<u8> {
        let mut b = vec![0x03, 0x00, 0x00, 0x00, 0x06, 0xd0, 0, 0, 0x12, 0x34, 0];
        if let Some((t, v)) = neg {
            b.extend_from_slice(&[t, 0, 8, 0]);
            b.extend_from_slice(&v.to_le_bytes());
        }
        let n = b.len() as u16;
        b[2..4].copy_from_slice(&n.to_be_bytes());
        b
    }

    /// Each reply and what the check makes of it.
    #[test]
    fn windows_rdp_parse_confirm_reads_each_reply() {
        let mut wrong_code = cc(None);
        wrong_code[5] = 0xf0;
        let mut bad_len = cc(None);
        bad_len[3] = 40;
        let cases: [(Vec<u8>, Result<&str, &str>); 8] = [
            (cc(Some((2, 2))), Ok("CredSSP")),
            (cc(Some((2, 1))), Ok("TLS")),
            (cc(None), Ok("standard RDP")),
            (cc(Some((3, 5))), Ok("failure code 5")),
            (wrong_code, Err("code 0xf0")),
            (bad_len, Err("TPKT length")),
            (
                vec![0x16, 0x03, 0x01, 0, 0, 0, 0, 0, 0, 0, 0],
                Err("no TPKT"),
            ),
            (vec![3, 0, 0, 4], Err("4 bytes")),
        ];
        for (reply, want) in cases {
            match (parse_confirm(&reply), want) {
                (Ok(got), Ok(w)) => assert!(got.contains(w), "{got}"),
                (Err(got), Err(w)) => assert!(got.contains(w), "{got}"),
                (got, w) => panic!("{reply:02x?}: {got:?}, want {w:?}"),
            }
        }
    }

    /// A stand-in server: the check sends the request and reads its
    /// confirm; a server that closes at once gives an error, not a hang.
    #[test]
    fn windows_rdp_confirm_talks_to_a_stand_in_server() {
        for (reply, ok) in [(cc(Some((2, 2))), true), (Vec::new(), false)] {
            let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            let addr = l.local_addr().unwrap();
            let t = std::thread::spawn(move || {
                let (mut s, _) = l.accept().unwrap();
                let mut got = [0u8; 19];
                s.read_exact(&mut got).unwrap();
                assert_eq!(got, REQUEST);
                s.write_all(&reply).unwrap();
            });
            let r = confirm(addr, Duration::from_secs(5));
            assert_eq!(r.is_ok(), ok, "{r:?}");
            t.join().unwrap();
        }
    }
}
