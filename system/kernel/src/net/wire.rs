//! Packets as they are on the wire: reading and building them. Nothing here knows the kernel, so that
//! `tests/packets.rs` can throw millions of damaged packets at it.
//!
//! Written from RFC 826 (ARP), 791 (IP), 792 (ICMP), 768 (UDP), 9293 (TCP), 2131 and 2132 (DHCP).
use alloc::{vec, vec::Vec};

pub type Mac = [u8; 6];
pub type Addr = [u8; 4];
pub const ALL: Addr = [255; 4];
pub const EVERYONE: Mac = [255; 6];
/// What comes before the IP packet in a frame, and how long an IP packet on a cable can be.
pub const HEAD: usize = 14;
pub const MOST: usize = 1500;
pub const ICMP: u8 = 1;
pub const TCP: u8 = 6;
pub const UDP: u8 = 17;

pub const FIN: u8 = 1;
pub const SYN: u8 = 2;
pub const RST: u8 = 4;
pub const PSH: u8 = 8;
pub const ACK: u8 = 16;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Arp { pub ask: bool, pub mac: Mac, pub from: Addr, pub to: Addr }
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ip { pub from: Addr, pub to: Addr }
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Seg<'a> { pub from: u16, pub to: u16, pub seq: u32, pub ack: u32, pub flags: u8, pub window: u16, pub most: Option<u16>, pub data: &'a [u8] }
#[derive(Debug, PartialEq)]
pub enum Seen<'a> { Arp(Arp), Icmp(Ip, &'a [u8]), Udp(Ip, u16, u16, &'a [u8]), Tcp(Ip, Seg<'a>), Other }

/// The Internet checksum of all the parts together. Only the last may have an odd length.
pub fn sum(parts: &[&[u8]]) -> u16 {
    let mut s = 0u64;
    for p in parts {
        let mut c = p.chunks_exact(4);
        for w in &mut c { s += u32::from_be_bytes([w[0], w[1], w[2], w[3]]) as u64; }
        let r = c.remainder();
        let mut last = [0; 4];
        last[..r.len()].copy_from_slice(r);
        s += u32::from_be_bytes(last) as u64;
    }
    while s >> 16 != 0 { s = (s & 0xFFFF) + (s >> 16); }
    !(s as u16)
}
/// What UDP and TCP checksums also cover: who it is from and to, the protocol and the length.
fn cover(ip: &Ip, kind: u8, len: usize) -> [u8; 12] {
    let ([a, b, c, d], [e, f, g, h], [i, j]) = (ip.from, ip.to, (len as u16).to_be_bytes());
    [a, b, c, d, e, f, g, h, 0, kind, i, j]
}
fn two(b: &[u8], at: usize) -> u16 { u16::from_be_bytes([b[at], b[at + 1]]) }
fn four(b: &[u8], at: usize) -> [u8; 4] { [b[at], b[at + 1], b[at + 2], b[at + 3]] }

/// Reads one frame. Whatever the bytes are, the answer is a packet that makes sense, or `Other`.
pub fn read(frame: &[u8]) -> Seen<'_> {
    if frame.len() < HEAD { return Seen::Other; }
    let b = &frame[HEAD..];
    match two(frame, 12) {
        0x0800 => read_ip(b),
        0x0806 if b.len() >= 28 && b[..6] == [0, 1, 8, 0, 6, 4] && matches!(two(b, 6), 1 | 2) =>
            Seen::Arp(Arp { ask: b[7] == 1, mac: b[8..14].try_into().unwrap(), from: four(b, 14), to: four(b, 24) }),
        _ => Seen::Other,
    }
}
/// The same for a packet that never was in a frame.
pub fn read_ip(b: &[u8]) -> Seen<'_> {
    if b.len() < 20 || b[0] >> 4 != 4 { return Seen::Other; }
    let (head, len) = ((b[0] & 15) as usize * 4, two(b, 2) as usize);
    // A frame can have filling after the packet, so the packet's own length counts. Pieces of a larger packet are not put together.
    if head < 20 || len < head || len > b.len() || two(b, 6) & 0x3FFF != 0 || sum(&[&b[..head]]) != 0 { return Seen::Other; }
    let (ip, kind, b) = (Ip { from: four(b, 12), to: four(b, 16) }, b[9], &b[head..len]);
    let whole = || sum(&[&cover(&ip, kind, b.len()), b]) == 0;
    match kind {
        ICMP if b.len() >= 8 && sum(&[b]) == 0 => Seen::Icmp(ip, b),
        UDP if b.len() >= 8 => {
            let n = two(b, 4) as usize;
            // A checksum of 0 means the sender didn't make one.
            if n < 8 || n > b.len() || two(b, 6) != 0 && sum(&[&cover(&ip, kind, n), &b[..n]]) != 0 { return Seen::Other; }
            Seen::Udp(ip, two(b, 0), two(b, 2), &b[8..n])
        }
        TCP if b.len() >= 20 && whole() => {
            let head = (b[12] >> 4) as usize * 4;
            if head < 20 || head > b.len() { return Seen::Other; }
            let (mut o, mut most) = (&b[20..head], None);
            while o.len() >= 2 && o[0] != 0 {
                if o[0] == 1 { o = &o[1..]; continue; }
                let n = o[1] as usize;
                if n < 2 || n > o.len() { break; }
                if o[0] == 2 && n == 4 { most = Some(two(o, 2)); }
                o = &o[n..];
            }
            Seen::Tcp(ip, Seg { from: two(b, 0), to: two(b, 2), seq: u32::from_be_bytes(four(b, 4)), ack: u32::from_be_bytes(four(b, 8)), flags: b[13] & 31, window: two(b, 14), most, data: &b[head..] })
        }
        _ => Seen::Other,
    }
}

/// A frame around an IP packet. Whoever sends it fills in the cards' addresses with `label`.
fn ip(ip: &Ip, kind: u8, parts: &[&[u8]]) -> Vec<u8> {
    let len = 20 + parts.iter().map(|p| p.len()).sum::<usize>();
    let mut f = Vec::with_capacity(HEAD + len);
    f.extend([0; 12]);
    f.extend([8, 0]);
    f.extend([0x45, 0]);
    f.extend((len as u16).to_be_bytes());
    f.extend([0, 0, 0x40, 0, 64, kind, 0, 0]); // never to be split up; may pass 64 computers
    f.extend(ip.from);
    f.extend(ip.to);
    let s = sum(&[&f[HEAD..]]).to_be_bytes();
    f[HEAD + 10..HEAD + 12].copy_from_slice(&s);
    for p in parts { f.extend_from_slice(p); }
    f
}
pub fn label(frame: &mut [u8], to: Mac, from: Mac) { frame[..6].copy_from_slice(&to); frame[6..12].copy_from_slice(&from); }

pub fn arp(ask: bool, mac: Mac, from: Addr, to_mac: Mac, to: Addr) -> Vec<u8> {
    let mut f = vec![0; HEAD];
    label(&mut f, if ask { EVERYONE } else { to_mac }, mac);
    f[12..14].copy_from_slice(&[8, 6]);
    f.extend([0, 1, 8, 0, 6, 4, 0, if ask { 1 } else { 2 }]);
    f.extend(mac);
    f.extend(from);
    f.extend(if ask { [0; 6] } else { to_mac });
    f.extend(to);
    f
}
pub fn icmp(i: &Ip, kind: u8, code: u8, rest: [u8; 4], data: &[u8]) -> Vec<u8> {
    let mut h = [kind, code, 0, 0, rest[0], rest[1], rest[2], rest[3]];
    let s = sum(&[&h, data]).to_be_bytes();
    h[2..4].copy_from_slice(&s);
    ip(i, ICMP, &[&h, data])
}
pub fn udp(i: &Ip, from: u16, to: u16, data: &[u8]) -> Vec<u8> {
    let (n, [a, b], [c, d]) = (8 + data.len(), from.to_be_bytes(), to.to_be_bytes());
    let [e, f] = (n as u16).to_be_bytes();
    let mut h = [a, b, c, d, e, f, 0, 0];
    let s = sum(&[&cover(i, UDP, n), &h, data]);
    h[6..8].copy_from_slice(&if s == 0 { 0xFFFF } else { s }.to_be_bytes());
    ip(i, UDP, &[&h, data])
}
pub fn tcp(i: &Ip, s: &Seg) -> Vec<u8> {
    let mut h = Vec::with_capacity(24);
    h.extend(s.from.to_be_bytes());
    h.extend(s.to.to_be_bytes());
    h.extend(s.seq.to_be_bytes());
    h.extend(s.ack.to_be_bytes());
    h.extend([if s.most.is_some() { 6 << 4 } else { 5 << 4 }, s.flags]);
    h.extend(s.window.to_be_bytes());
    h.extend([0; 4]);
    if let Some(m) = s.most { h.extend([2, 4]); h.extend(m.to_be_bytes()); }
    let c = sum(&[&cover(i, TCP, h.len() + s.data.len()), &h, s.data]).to_be_bytes();
    h[16..18].copy_from_slice(&c);
    ip(i, TCP, &[&h, s.data])
}

/// What an ICMP message says couldn't be delivered: the reason, the protocol, who sent it and to whom, and
/// the four bytes that follow the ports, which for TCP are the number of the first byte.
pub fn undelivered(b: &[u8]) -> Option<(u8, u8, (Addr, u16), (Addr, u16), u32)> {
    if b.len() < 8 + 20 || b[0] != 3 { return None; }
    let (code, b) = (b[1], &b[8..]);
    let head = (b[0] & 15) as usize * 4;
    if b[0] >> 4 != 4 || head < 20 || b.len() < head + 8 { return None; }
    Some((code, b[9], (four(b, 12), two(b, head)), (four(b, 16), two(b, head + 2)), u32::from_be_bytes(four(b, head + 4))))
}

// ---- being given an address ----
pub const OFFER: u8 = 2;
pub const GIVEN: u8 = 5;
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Lease { pub kind: u8, pub addr: Addr, pub mask: Addr, pub router: Addr, pub names: Addr, pub server: Addr }
/// Asks for any address, or for one that was offered and by whom.
pub fn dhcp(mac: Mac, number: u32, offered: Option<(Addr, Addr)>) -> Vec<u8> {
    let mut b = vec![0; 240];
    b[..4].copy_from_slice(&[1, 1, 6, 0]);
    b[4..8].copy_from_slice(&number.to_be_bytes());
    b[10] = 0x80; // answer to everyone: this computer has no address yet
    b[28..34].copy_from_slice(&mac);
    b[236..240].copy_from_slice(&[99, 130, 83, 99]);
    b.extend([53, 1, if offered.is_some() { 3 } else { 1 }]);
    if let Some((addr, server)) = offered { b.extend([50, 4]); b.extend(addr); b.extend([54, 4]); b.extend(server); }
    b.extend([55, 3, 1, 3, 6, 255]);
    b.resize(b.len().max(300), 0);
    b
}
/// The answer to the question with this number.
pub fn lease(b: &[u8], mac: Mac, number: u32) -> Option<Lease> {
    if b.len() < 240 || b[0] != 2 || b[4..8] != number.to_be_bytes() || b[28..34] != mac || b[236..240] != [99, 130, 83, 99] { return None; }
    let mut l = Lease { addr: four(b, 16), ..Default::default() };
    let mut o = &b[240..];
    while o.len() >= 2 && o[0] != 255 {
        if o[0] == 0 { o = &o[1..]; continue; }
        let n = o[1] as usize;
        if o.len() < 2 + n { break; }
        match o[0] {
            53 if n == 1 => l.kind = o[2],
            1 if n == 4 => l.mask = four(o, 2),
            3 if n >= 4 => l.router = four(o, 2),
            6 if n >= 4 => l.names = four(o, 2),
            54 if n == 4 => l.server = four(o, 2),
            _ => {}
        }
        o = &o[2 + n..];
    }
    Some(l)
}
