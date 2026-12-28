//! File names that aren't text. A name in the kernel is a `String`, but programs may use any bytes. Each byte that isn't part of a
//! letter is kept as a sign of its own, U+10FE00 and the byte, and is that byte again wherever a name leaves the kernel. Imports
//! nothing from it, so `tests/names.rs` can use it too.
use alloc::{string::String, vec::Vec};

/// The longest part of a path, in bytes as programs see them.
pub const LONGEST: usize = 255;
const SIGNS: core::ops::RangeInclusive<char> = '\u{10FE80}'..='\u{10FEFF}';
fn sign(b: u8) -> char { char::from_u32(0x10FE00 + b as u32).unwrap_or(char::REPLACEMENT_CHARACTER) }

/// A name from a program, as the kernel keeps it. No two become one.
pub fn kept(b: &[u8]) -> String {
    let mut s = String::with_capacity(b.len());
    for part in b.utf8_chunks() {
        for c in part.valid().chars() {
            // A name with one of the signs in it isn't the name with the byte. Its own bytes are kept like wrong ones.
            if SIGNS.contains(&c) { s.extend(c.encode_utf8(&mut [0; 4]).bytes().map(sign)); } else { s.push(c); }
        }
        s.extend(part.invalid().iter().map(|b| sign(*b)));
    }
    s
}
/// The bytes that a program knows it by.
pub fn raw(s: &str) -> Vec<u8> {
    let mut v = Vec::with_capacity(s.len());
    for c in s.chars() { if SIGNS.contains(&c) { v.push(c as u8); } else { v.extend_from_slice(c.encode_utf8(&mut [0; 4]).as_bytes()); } }
    v
}
/// How many bytes `raw` gives.
pub fn len(s: &str) -> usize { s.chars().map(|c| if SIGNS.contains(&c) { 1 } else { c.len_utf8() }).sum() }
/// For a person to read.
pub fn shown(s: &str) -> String { s.chars().map(|c| if SIGNS.contains(&c) { char::REPLACEMENT_CHARACTER } else { c }).collect() }
/// Whether `..` takes back a part that is too long, so that nobody would see it afterwards.
pub fn folds_long(path: &str) -> bool {
    let mut parts = Vec::new();
    path.split('/').any(|p| match p { "" | "." => false, ".." => parts.pop().is_some_and(|p| len(p) > LONGEST), p => { parts.push(p); false } })
}
