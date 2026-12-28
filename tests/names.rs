//! File names that aren't text, the way the kernel keeps them. No virtual computer is needed: the kernel and this test use
//! the same file.
extern crate alloc;
#[path = "../system/kernel/src/name.rs"]
#[allow(dead_code)]
mod name;
use name::*;
use std::collections::HashMap;

/// Kept and given back, it is the same, and nothing else was kept as this.
fn same(all: &mut HashMap<String, Vec<u8>>, b: &[u8]) {
    let k = kept(b);
    assert_eq!(raw(&k), b, "{b:x?} came back changed");
    assert_eq!(len(&k), b.len(), "{b:x?}");
    let first = all.entry(k).or_insert_with(|| b.to_vec());
    assert_eq!(first, b, "two names became one");
}

#[test]
fn every_name_comes_back_as_it_was() {
    let mut all = HashMap::new();
    same(&mut all, b"");
    for a in 0..=255u8 { same(&mut all, &[a]); for b in 0..=255 { same(&mut all, &[a, b]); } }
    // The signs themselves, whole and cut off, and their neighbours.
    for c in 0x10FE00..=0x10FFFFu32 { let c = char::from_u32(c).unwrap().to_string(); for n in 1..=4 { same(&mut all, &c.as_bytes()[..n]); } same(&mut all, format!("a{c}b").as_bytes()); }
    // Letters of two, three and four bytes, cut off anywhere, and what looks like a letter and isn't one.
    for s in ["é", "€", "😀", "aé€😀z"] { for i in 0..=s.len() { for j in i..=s.len() { same(&mut all, &s.as_bytes()[i..j]); } } }
    for b in [&b"\xc0\x80"[..], b"\xed\xa0\x80", b"\xf4\x90\x80\x80", b"\xf8\x88\x80\x80\x80"] { same(&mut all, b); }
    let mut x = 88172645463325252u64;
    let mut dice = || { x ^= x << 13; x ^= x >> 7; x ^= x << 17; x };
    let bits = [0x00, 0x2F, 0x41, 0x80, 0x8F, 0xBA, 0xBB, 0xBF, 0xC3, 0xE2, 0xF4, 0xFE, 0xFF];
    for _ in 0..100_000 { let b: Vec<u8> = (0..dice() % 12).map(|_| if dice() % 4 == 0 { dice() as u8 } else { bits[dice() as usize % bits.len()] }).collect(); same(&mut all, &b); }
}
#[test]
fn text_stays_as_it_is_and_the_rest_is_shown_as_unknown() {
    for s in ["a", "/home/Grüße €.txt", "\u{e000}\u{10ffff}"] { assert_eq!(kept(s.as_bytes()), s); assert_eq!(shown(s), s); }
    assert_eq!(shown(&kept(b"a\xffx\xfe")), "a\u{fffd}x\u{fffd}");
    // Folders stay apart whatever the bytes around them are.
    assert_eq!(kept(b"\xc3/\xa9").split('/').count(), 2);
}
#[test]
fn a_long_part_that_is_folded_away_is_seen() {
    let (fits, long) = ("é".repeat(127) + "x", "é".repeat(128));
    assert_eq!((len(&fits), len(&long)), (255, 256));
    let bad = kept(&[0xFF; 255]);
    for p in ["a/../b", "..", "../../x", "", "/", &format!("{fits}/../b"), &format!("{bad}/../b"), &format!("{long}/b"), &format!("../{long}"), &format!("a/{long}/b/..")] { assert!(!folds_long(p), "{p}"); }
    for p in [format!("{long}/.."), format!("/a//{long}/./../b"), format!("{long}/x/../.."), format!("../{long}/../b"), format!("{}/../b", kept(&[0xFF; 256]))] { assert!(folds_long(&p), "{p}"); }
}
