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

/// Every letter that has to be there, alphabet by alphabet.
fn alphabets() -> Vec<(&'static str, Vec<char>)> {
    let span = |r: &[(u32, u32)]| r.iter().flat_map(|r| r.0..=r.1).filter_map(char::from_u32).collect::<Vec<_>>();
    vec![
        ("ascii", span(&[(0x20, 0x7E)])), ("european", span(&[(0xA0, 0x17F), (0x218, 0x21B), (0x1E9E, 0x1E9E)])),
        ("greek", span(&[(0x37E, 0x37F), (0x384, 0x38A), (0x38C, 0x38C), (0x38E, 0x3A1), (0x3A3, 0x3CE), (0x3F3, 0x3F3)])), ("cyrillic", span(&[(0x400, 0x45F), (0x490, 0x491)])),
        ("signs", "‐‑‒–—―‗‘’‚‛“”„‟†‡•…‰′″‹›⁄€™←↑→↓∀∂∃∅∆∈∉∏∑−∓∘∙√∞∧∨∩∪∫∴≈≠≡≤≥ˆˇ˘˙˚˛˜˝\u{2002}\u{2003}\u{2007}\u{2009}\u{202f}".chars().collect()), ("lines", span(&[(0x2500, 0x259F)])),
    ]
}

#[test]
fn every_alphabet_is_complete() {
    for (name, all) in alphabets() { let gone: String = all.iter().filter(|c| place(STROKES, **c) < 2).collect(); assert_eq!(gone, "", "{name}"); }
    // What a keyboard can type: spec 14's list.
    let spec = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/docs/specs/14-settings.md")).unwrap();
    let gone: String = spec.chars().filter(|c| place(STROKES, *c) < 2 && *c != '\n').collect();
    assert_eq!(gone, "");
    // What a DOS program can show.
    let dos = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/system/userland/src/bin/dosrun/main.rs")).unwrap();
    let high = dos.lines().find(|l| l.contains("HIGH: ")).unwrap();
    let gone: String = high.chars().filter(|c| place(STROKES, *c) < 2).collect();
    assert_eq!(gone, "");
}

#[test]
fn every_stroke_stays_in_its_cell() {
    let mut out = String::new();
    for (c, segs, _) in font::letters() { for (name, _, f, _) in READY {
        let top = f.h as f64 / 2.0 - 6.1 * f.unit as f64 / 4096.0;
        for y in segs.iter().flat_map(|s| [s.1, s.3]) {
            let (y, pen) = (top + y * f.unit as f64 / 4096.0, f.pen as f64 / 8192.0);
            if y - pen < -0.05 || y + pen > f.h as f64 + 0.05 { out += &format!("{name} {c} {y:.1}\n"); break; }
        }
        if draw(&find(STROKES, c).unwrap(), f).advance > f.w { out += &format!("{name} {c} is too wide\n"); }
    } }
    assert!(out.is_empty(), "{out}");
}

#[test]
fn letters_can_be_told_apart() {
    // Signs that are meant to look the same.
    const TWINS: [&str; 10] = ["Đ\u{d0}", "‐‑\u{ad}", "—―‒", "−–‒", "┌╭", "┐╮", "┘╯", "└╰", "·•∙", "ĸк"];
    let mut out = String::new();
    for (name, all) in alphabets() { for (size, f) in [("mono", &MONO), ("ui", &UI)] {
        if name == "lines" && size == "ui" { continue; }
        let drawn: Vec<(char, Vec<u8>)> = all.iter().filter(|c| cells(**c) == 1).map(|c| (*c, paint(STROKES, place(STROKES, *c), f).dots)).filter(|d| d.1.iter().any(|v| *v > 0)).collect();
        for (i, (a, x)) in drawn.iter().enumerate() { for (b, y) in &drawn[..i] {
            let far: u32 = x.iter().zip(y).map(|(a, b)| a.abs_diff(*b) as u32).sum();
            // About one and a half dark dots.
            if far < 400 && !TWINS.iter().any(|t| t.contains(*a) && t.contains(*b)) { out += &format!("{name} {size} {b}{a} {far}\n"); }
        } }
    } }
    assert!(out.is_empty(), "{out}");
}

/// Not a check: a picture of every letter to look at, in target/letters.ppm.
#[test]
fn a_sheet_to_look_at() {
    let (w, faces) = (1300usize, [&MONO, &UI, &BIG]);
    let mut rows: Vec<Vec<u8>> = Vec::new();
    for (_, all) in alphabets() { for f in faces { for line in all.chunks(if f.h == 48 { 32 } else { 64 }) {
        let (top, mut x) = (rows.len(), 6);
        rows.resize(top + f.h as usize + 4, vec![255; w]);
        for c in line {
            let g = paint(STROKES, place(STROKES, *c), f);
            for (i, d) in g.dots.iter().enumerate() { let (px, py) = (x + i % g.w as usize, top + i / g.w as usize); if px < w { rows[py][px] = rows[py][px].min(255 - d); } }
            x += if f.fixed { 18 } else { g.advance as usize + 2 };
        }
    } } }
    let mut out = format!("P5 {w} {} 255\n", rows.len()).into_bytes();
    out.extend(rows.concat());
    std::fs::write(concat!(env!("CARGO_MANIFEST_DIR"), "/target/letters.ppm"), out).unwrap();
}
/// The terminal drew these before the rest of AXIOM could, and frames made of them must stay as they were.
#[test]
fn frames_look_as_they_did() {
    let sum = "─│┌╭┐╮└╰┘╯├┤┬┴┼═║╔╗╚╝╠╣╦╩╬█▀▄▌▐░▒▓■►▶".chars().flat_map(|c| paint(STROKES, place(STROKES, c), &MONO).dots).fold(0xcbf29ce484222325u64, |h, c| (h ^ c as u64).wrapping_mul(0x100000001b3));
    assert_eq!(sum, 0x242943450e7334b8);
}
