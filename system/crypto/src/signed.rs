//! Text that somebody signed with an OpenPGP key, as the lists of Linux package archives are (RFC 9580, "cleartext signature"). For programs only, as `web` is.
//!
//! Only what Brave's archive uses (46) is accepted: version 4, over text, RSA with SHA-256. Anything else counts as no signature. What comes back is the very
//! text that was signed, made from what was summed up, so that nobody reads a line that the signature doesn't cover.
use alloc::{string::String, vec::Vec};
use ring::signature::{RSA_PKCS1_2048_8192_SHA256, RsaPublicKeyComponents};

/// More keys, or signatures on one text, are nobody's.
const MANY: usize = 16;
/// Whose signature counts.
pub struct Keys(Vec<(Vec<u8>, Vec<u8>)>);
impl Keys {
    /// From public keys as `gpg --export` writes them, one after the other. `None`: there is none, or a part that can't be read. Keys that belong to another key aren't taken.
    pub fn read(b: &[u8]) -> Option<Keys> {
        let mut all = Vec::new();
        for p in packets(b)? {
            let (6, b) = p else { continue };
            // Version, when it was made, and the method.
            let (&[4, _, _, _, _, 1], b) = b.split_first_chunk()? else { return None };
            let (n, b) = number(b)?;
            let (e, b) = number(b)?;
            if !b.is_empty() || all.len() == MANY { return None; }
            all.push((n.to_vec(), e.to_vec()));
        }
        (!all.is_empty()).then_some(Keys(all))
    }
    pub fn count(&self) -> usize { self.0.len() }
}

/// What was signed, if one of these keys did. Lines end with a line feed, and what was blank at their ends is gone: a signature doesn't cover that.
pub fn signed(text: &[u8], keys: &Keys) -> Option<String> {
    let mut lines = core::str::from_utf8(text).ok()?.lines();
    if lines.next()? != "-----BEGIN PGP SIGNED MESSAGE-----" { return None; }
    // Nothing that a person could take for a part of the text may stand here.
    while let Some(l) = lines.next().filter(|l| !l.is_empty()) { if !l.strip_prefix("Hash: ")?.bytes().all(|b| b.is_ascii_alphanumeric() || b == b',' || b == b' ') { return None; } }
    let (mut plain, mut summed) = (String::new(), String::new());
    loop {
        let l = lines.next()?;
        if l == "-----BEGIN PGP SIGNATURE-----" { break; }
        let l = match l.strip_prefix("- ") { Some(l) => l, None if l.starts_with('-') => return None, None => l }.trim_end_matches([' ', '\t', '\r']);
        if !plain.is_empty() { summed.push_str("\r\n"); }
        summed.push_str(l);
        plain.push_str(l);
        plain.push('\n');
    }
    // A note such as which program made it, up to an empty line.
    while !lines.next()?.is_empty() {}
    let (mut code, mut end) = (Vec::new(), false);
    for l in lines.by_ref() {
        if l == "-----END PGP SIGNATURE-----" { end = true; break; }
        // A sum against bad lines on a telephone: the signature itself says more.
        if !l.starts_with('=') { code.extend_from_slice(l.as_bytes()); }
    }
    if !end || lines.any(|l| !l.is_empty()) { return None; }
    let signatures = bytes(&code)?;
    packets(&signatures)?.into_iter().take(MANY).any(|(kind, b)| kind == 2 && counts(b, summed.as_bytes(), keys) == Some(true)).then_some(plain)
}
/// Whether one signature is by one of the keys, over this text.
fn counts(b: &[u8], text: &[u8], keys: &Keys) -> Option<bool> {
    // Version, over text, RSA, SHA-256, and how long the part is that it covers too.
    let (&[4, 1, 1, 8, h, l], rest) = b.split_first_chunk()? else { return None };
    let (covered, rest) = rest.split_at_checked(u16::from_be_bytes([h, l]) as usize)?;
    if !known(covered)? { return None; }
    let (n, rest) = rest.split_first_chunk::<2>()?;
    // What it doesn't cover says nothing. After it come two bytes of the sum.
    let (_, rest) = rest.split_at_checked(u16::from_be_bytes(*n) as usize)?;
    let (sign, rest) = number(rest.get(2..)?)?;
    if !rest.is_empty() { return None; }
    let (head, all) = (b.get(..6 + covered.len())?, [&[4, 255][..], &(6 + covered.len() as u32).to_be_bytes()].concat());
    let all = [text, head, &all].concat();
    Some(keys.0.iter().any(|(n, e)| {
        // Written without the zeros in front, and checked with them.
        let Some(zeros) = n.len().checked_sub(sign.len()) else { return false };
        let sign = [&alloc::vec![0; zeros][..], sign].concat();
        RsaPublicKeyComponents { n: &n[..], e: &e[..] }.verify(&RSA_PKCS1_2048_8192_SHA256, &all, &sign).is_ok()
    }))
}
/// Whether all is known that the signature says must be. When it was made and by whom may be there; a day on which it ends may not, because nothing here knows what day it is.
fn known(mut b: &[u8]) -> Option<bool> {
    while !b.is_empty() {
        let (long, rest) = length(b)?;
        let (part, rest) = rest.split_at_checked(long)?;
        let kind = *part.first()?;
        if kind & 127 == 3 || kind & 128 != 0 && !matches!(kind & 127, 2 | 16 | 33) { return Some(false); }
        b = rest;
    }
    Some(true)
}
/// How long something is, in one, two or five bytes, and what comes after that.
fn length(b: &[u8]) -> Option<(usize, &[u8])> {
    Some(match *b.first()? {
        n @ 0..192 => (n as usize, &b[1..]),
        n @ 192..255 => ((n as usize - 192 << 8) + *b.get(1)? as usize + 192, &b[2..]),
        255 => (u32::from_be_bytes(b.get(1..5)?.try_into().ok()?) as usize, &b[5..]),
    })
}
/// The parts of a file, each with its kind. Parts in pieces, or without a length, are refused.
fn packets(mut b: &[u8]) -> Option<Vec<(u8, &[u8])>> {
    let mut all = Vec::new();
    while let Some((&tag, rest)) = b.split_first() {
        let (kind, (long, rest)) = match tag {
            0..128 => return None,
            128..192 => (tag >> 2 & 15, match tag & 3 { 0 => (*rest.first()? as usize, &rest[1..]), 1 => (u16::from_be_bytes(rest.get(..2)?.try_into().ok()?) as usize, &rest[2..]), 2 => (u32::from_be_bytes(rest.get(..4)?.try_into().ok()?) as usize, &rest[4..]), _ => return None }),
            192.. => (tag & 63, match rest.first()? { 224..255 => return None, _ => length(rest)? }),
        };
        let (part, rest) = rest.split_at_checked(long)?;
        all.push((kind, part));
        b = rest;
    }
    Some(all)
}
/// A large number: how many bits, then its bytes, without zeros in front.
fn number(b: &[u8]) -> Option<(&[u8], &[u8])> {
    let (n, rest) = b.split_first_chunk::<2>()?;
    let (number, rest) = rest.split_at_checked((u16::from_be_bytes(*n) as usize).div_ceil(8))?;
    (*number.first()? != 0).then_some((number, rest))
}
/// From letters, four for three bytes.
fn bytes(code: &[u8]) -> Option<Vec<u8>> {
    let end = code.iter().position(|b| *b == b'=').unwrap_or(code.len());
    if code.len() % 4 != 0 || code.len() - end > 2 || code[end..].iter().any(|b| *b != b'=') { return None; }
    let (mut all, mut bits, mut n) = (Vec::with_capacity(code.len() / 4 * 3), 0u32, 0);
    for c in &code[..end] {
        let v = match c { b'A'..=b'Z' => c - b'A', b'a'..=b'z' => c - b'a' + 26, b'0'..=b'9' => c - b'0' + 52, b'+' => 62, b'/' => 63, _ => return None };
        bits = bits << 6 | v as u32;
        n += 6;
        if n >= 8 { n -= 8; all.push((bits >> n) as u8); }
    }
    Some(all)
}
