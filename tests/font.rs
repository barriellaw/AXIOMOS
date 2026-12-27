//! AXIOM's lettering: the file of strokes, how it is drawn, and which letters are there. No virtual computer is needed: the
//! build, the kernel and this test use the same files.
extern crate alloc;
#[path = "../system/font/draw.rs"]
#[allow(dead_code)]
mod draw;
#[path = "../system/font/font.rs"]
#[allow(dead_code)]
mod font;
use draw::*;

static STROKES: &[u8] = include_bytes!(concat!(env!("AXIOM_FONTS"), "/strokes.bin"));
static READY: [(&str, &[u8], &Face, u64); 4] = [
    ("mono", include_bytes!(concat!(env!("AXIOM_FONTS"), "/mono.bin")), &MONO, 0xbc4bcc4d60a175b), ("ui", include_bytes!(concat!(env!("AXIOM_FONTS"), "/ui.bin")), &UI, 0x22f5ce257b5e81bd),
    ("bold", include_bytes!(concat!(env!("AXIOM_FONTS"), "/bold.bin")), &BOLD, 0x818e98c0dba4b829), ("big", include_bytes!(concat!(env!("AXIOM_FONTS"), "/big.bin")), &BIG, 0x93c5a5371ea3f8),
];
fn chance(x: &mut u64) -> usize { *x ^= *x << 13; *x ^= *x >> 7; *x ^= *x << 17; (*x >> 11) as usize }

#[test]
fn the_ready_made_letters_are_what_they_were() {
    for (name, b, _, sum) in READY { assert_eq!(b.iter().fold(0xcbf29ce484222325u64, |h, c| (h ^ *c as u64).wrapping_mul(0x100000001b3)), sum, "{name}"); }
}

#[test]
fn drawing_gives_what_the_build_gives() {
    for (name, b, f, _) in READY {
        let n = (f.w * f.h) as usize;
        assert_eq!((b[0] as i32, b[1] as i32), (f.w, f.h));
        for c in ' '..='~' {
            let at = 2 + (c as usize - 32) * (n + 1);
            let g = draw(&find(STROKES, c).unwrap_or_else(|| panic!("no {c:?}")), f);
            assert_eq!((g.advance, g.w, g.dots.len()), (b[at] as i32, f.w, n), "{name} {c:?}");
            let far = g.dots.iter().zip(&b[at + 1..]).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
            assert!(far <= 3, "{name} {c:?}: {far}");
        }
    }
}

#[test]
fn every_letter_is_found_and_no_other() {
    let n = u32::from_le_bytes(STROKES[8..12].try_into().unwrap()) as usize;
    let codes: Vec<u32> = (0..n).map(|i| u32::from_le_bytes(STROKES[12 + i * 12..][..4].try_into().unwrap())).collect();
    assert!(codes.is_sorted_by(|a, b| a < b));
    for c in (0..0x11000).filter_map(char::from_u32) { assert_eq!(find(STROKES, c).is_some(), codes.contains(&(c as u32)), "{c:?}"); }
    // What isn't there is a box, the same one for all, and a wide one where two cells are taken. Never a question mark.
    let mark = paint(STROKES, place(STROKES, '?'), &MONO).dots;
    for c in ['\u{fffd}', '\u{e000}', 'ع'] { assert_eq!(place(STROKES, c), place(STROKES, '\u{e001}')); assert_ne!(paint(STROKES, place(STROKES, c), &MONO).dots, mark); }
    assert_eq!(paint(STROKES, place(STROKES, '世'), &MONO).advance, 18);
    for f in [&MONO, &UI, &BOLD, &BIG] { for i in 0..places(STROKES) { let g = paint(STROKES, i, f); assert_eq!(g.dots.len(), (g.w * f.h) as usize); } }
}

#[test]
fn a_damaged_file_does_no_harm() {
    let mut x = 0x9E3779B97F4A7C15;
    let look = |b: &[u8]| for c in ['A', 'é', '\0', '\u{10ffff}', '─', '世'] { find(b, c).map(|l| draw(&l, &MONO)); paint(b, place(b, c), &MONO); paint(b, usize::MAX, &MONO); };
    for n in 0..200 { look(&STROKES[..n]); }
    look(&[]);
    for _ in 0..3000 {
        let mut b = STROKES[..chance(&mut x) % STROKES.len()].to_vec();
        for _ in 0..chance(&mut x) % 40 { if b.is_empty() { break; } let at = if chance(&mut x) % 2 == 0 { chance(&mut x) % b.len() } else { chance(&mut x) % b.len().min(1500) }; b[at] = [0, 1, 127, 128, 255, chance(&mut x) as u8][chance(&mut x) % 6]; }
        look(&b);
    }
    // One letter that says it is everywhere and endless.
    for (off, points) in [(u32::MAX, u16::MAX), (24, u16::MAX), (0, 1), (24, 1)] {
        let mut b = b"AXPEN001\x01\0\0\0A\0\0\0".to_vec();
        b.extend(off.to_le_bytes()); b.extend(points.to_le_bytes()); b.extend(u16::MAX.to_le_bytes());
        for _ in 0..3 { b.extend([1, 0, 128, 255, 127]); }
        look(&b);
    }
}
