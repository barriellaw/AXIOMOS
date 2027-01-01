//! AXIOM's lettering: the file of strokes, how it is drawn, and which letters are there. No virtual computer is needed: the
//! build, the kernel and this test use the same files.
extern crate alloc;
#[path = "../system/font/draw.rs"]
#[allow(dead_code)]
mod draw;
#[path = "../system/font/truetype.rs"]
#[allow(dead_code)]
mod truetype;
#[path = "common/made_font.rs"]
mod made_font;
#[path = "../system/font/font.rs"]
#[allow(dead_code)]
mod font;
#[path = "../system/kernel/src/gfx.rs"]
#[allow(dead_code)]
mod gfx;
#[path = "../system/kernel/src/term.rs"]
#[allow(dead_code)]
mod term;
// What those two need of the kernel.
#[allow(dead_code)]
mod arch {
    thread_local! { pub static TIGHT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) }; }
    /// The kernel has one processor. Here, tests that draw with its fonts take `ONE` first.
    pub static ONE: std::sync::Mutex<()> = std::sync::Mutex::new(());
    pub struct Global<T>(std::cell::UnsafeCell<T>);
    unsafe impl<T> Sync for Global<T> {}
    impl<T> Global<T> {
        pub const fn new(v: T) -> Self { Self(std::cell::UnsafeCell::new(v)) }
        #[allow(clippy::mut_from_ref)]
        pub fn get(&self) -> &mut T { unsafe { &mut *self.0.get() } }
    }
}
#[allow(dead_code)]
mod mem { pub fn tight(_: usize) -> bool { crate::arch::TIGHT.get() } }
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

/// Every face a program can ask for, in all sizes: (line, across, bold, slanted, equally wide).
fn faces() -> impl Iterator<Item = (Face, String)> {
    (6..=200).flat_map(|h| (0..8).map(move |k| (Face::of(h, 0, k & 1 != 0, k & 2 != 0, k & 4 != 0), format!("{h} {k:03b}"))))
}
#[test]
fn the_sizes_there_were_are_among_those_there_are() {
    for (f, (h, bold, fixed)) in [(&UI, (20, false, false)), (&BOLD, (20, true, false)), (&MONO, (18, false, true))] {
        let g = Face::of(h, 0, bold, false, fixed);
        assert_eq!((g.h, g.unit, g.across, g.pen, g.cell, g.slant, g.fixed), (f.h, f.unit, f.across, f.pen, if fixed { 9 } else { 0 }, 0, f.fixed));
        for i in (0..places(STROKES)).filter(|i| *i != 2) {
            let (a, b) = (paint(STROKES, i, f), paint(STROKES, i, &g));
            assert_eq!((a.advance, a.left), (b.advance, 0), "{i}");
            // The same dots, only in a picture with room at its sides.
            for y in 0..h { for x in 0..a.advance.min(a.w) { assert_eq!(a.dots[(y * a.w + x) as usize], b.dots[(y * b.w + x + b.left) as usize], "{i} {x} {y}"); } }
        }
    }
}
#[test]
fn letters_of_every_size_are_whole() {
    let all: Vec<usize> = (0..places(STROKES)).collect();
    // The widest, the narrowest, those with tails, with marks and with none, and the boxes; and all of them at some sizes.
    let some: Vec<usize> = "WMmijlgpqyQJf.,'|@%ÅŁţģŹЩЖѢΏΪ—…‰ ŉďľ".chars().map(|c| place(STROKES, c)).chain([0, 1]).collect();
    std::thread::scope(|s| for part in 0..8 {
        let (all, some) = (&all, &some);
        s.spawn(move || for (f, name) in faces().skip(part).step_by(8) {
            for i in if [6, 7, 11, 14, 15, 20, 31, 48, 60, 200].contains(&f.h) { all } else { some } {
                let g = paint(STROKES, *i, &f);
                assert_eq!(g.dots.len(), (g.w * f.h) as usize, "{name} {i}");
                assert_eq!(g.advance, advance(STROKES, *i, &f), "{name} {i}");
                if *i == 2 { assert_eq!(g.advance, 0); continue; }
                assert!(g.advance > 0, "{name} {i} takes no room");
                // Lines and blocks have to reach the next letter.
                if (3..170).contains(i) { continue; }
                for y in 0..f.h { assert_eq!((g.dots[(y * g.w) as usize], g.dots[((y + 1) * g.w - 1) as usize]), (0, 0), "{name} {i} is cut at a side, row {y}"); }
            }
        });
    });
}
/// Sizes that programs ask for often, to look at.
#[test]
fn a_sheet_of_sizes() {
    let looks: Vec<(i32, bool, bool, bool)> = [11, 13, 14, 15, 16, 18, 20, 25, 34, 60].iter().flat_map(|h| [(*h, false, false, false), (*h, true, false, false), (*h, false, true, false), (*h, false, false, true)]).collect();
    let (w, h) = (1500, looks.iter().map(|l| l.0 + 4).sum::<i32>());
    let (mut p, mut y) = (vec![255u8; (w * h * 3) as usize], 2);
    for (line, bold, slanted, fixed) in looks {
        let f = Face::of(line, 0, bold, slanted, fixed);
        let mut x = 8;
        for c in "Größe 0123 quick brown fox jumps, WAVE ЖукΩ ┌─┐ (ģŹ) {@#%&}".chars() {
            let g = paint(STROKES, place(STROKES, c), &f);
            for (i, d) in g.dots.iter().enumerate().filter(|d| *d.1 > 0) { let (px, py) = (x - g.left + i as i32 % g.w, y + i as i32 / g.w); if px < w { let o = ((py * w + px) * 3) as usize; for k in 0..3 { p[o + k] = p[o + k].saturating_sub(*d); } } }
            x += g.advance;
        }
        y += line + 4;
    }
    std::fs::write("target/sizes.ppm", [format!("P6 {w} {h} 255\n").as_bytes(), &p].concat()).unwrap();
}
#[test]
fn letters_are_as_they_were_asked_for() {
    let one = |c: char, f: &Face| paint(STROKES, place(STROKES, c), f);
    let ink = |g: &Glyph, h: i32| -> (i32, i32, i32, i32) { let mut b = (i32::MAX, i32::MAX, i32::MIN, i32::MIN); for y in 0..h { for x in 0..g.w { if g.dots[(y * g.w + x) as usize] > 127 { b = (b.0.min(x - g.left), b.1.min(y), b.2.max(x - g.left), b.3.max(y)); } } } b };
    let much = |g: &Glyph| g.dots.iter().map(|d| *d as u32).sum::<u32>();
    for h in [14, 20, 33, 60, 200] {
        let (plain, bold, slanted) = (Face::of(h, 0, false, false, false), Face::of(h, 0, true, false, false), Face::of(h, 0, false, true, false));
        // A capital is as high as the unit says, stands on the baseline, and that is inside the ascent of 3h/4.
        let b = ink(&one('H', &plain), h);
        assert!((b.3 - b.1 - h * 584 / 1000).abs() <= 1 + h / 12, "{h}: {b:?}");
        assert!(b.3 <= h * 3 / 4 && b.3 >= h * 3 / 4 - 2 - h / 40, "{h}: {b:?}");
        assert!(much(&one('H', &bold)) > much(&one('H', &plain)) * 11 / 10);
        assert_eq!(one('H', &bold).advance, one('H', &plain).advance);
        // Slanted: the foot stays, the head goes to the right.
        let (l, s) = (ink(&one('H', &plain), h), ink(&one('H', &slanted), h));
        assert!((l.0 - s.0).abs() <= 1 && s.2 - l.2 >= h / 12 && s.2 - l.2 <= h / 7 + 1, "{h}: {l:?} {s:?}");
        for c in ['─', '█', '\u{e000}'] { assert!(one(c, &plain).dots == one(c, &slanted).dots, "{c}"); }
        // Wider and narrower by what is asked for the x, equally high.
        for w in [1, h / 4, h, 2 * h] {
            for fixed in [false, true] { let f = Face::of(h, w, false, false, fixed); assert!((one('x', &f).advance - w).abs() <= 1, "{h} {w}: {}", one('x', &f).advance); }
            if w >= h / 4 { let f = Face::of(h, w, false, false, false); let c = ink(&one('H', &f), h); assert!((c.3 - b.3).abs() <= 1 + h / 40 && (c.1 - b.1).abs() <= 1 + h / 40, "{h} {w}: {b:?} {c:?}"); }
        }
        let mono = Face::of(h, 0, false, false, true);
        for c in ['i', 'W', '─', '█', '\u{e000}'] { assert_eq!(one(c, &mono).advance, (h + 1) / 2); }
    }
    // Where programs are told that letters stand is where they stand, in both kinds.
    for h in 12..=200 { for fixed in [false, true] { let f = Face::of(h, 0, false, false, fixed); let foot = ink(&one('x', &f), h).3; assert!((foot - f.base()).abs() <= 1 + h / 100, "{h} {fixed}: {foot} {}", f.base()); } }
    // However narrow, no letter lies on the one before it.
    for h in [6, 20, 200] { for fixed in [false, true] { let f = Face::of(h, 1, false, false, fixed); assert!((0..places(STROKES)).filter(|i| *i != 2).all(|i| advance(STROKES, i, &f) > 0)); } }
    // Whatever a program says, there is a face. The widest letter is one there is.
    for h in [i32::MIN, -1, 0, 5, 201, i32::MAX] { for w in [i32::MIN, -7, 0, 9999, i32::MAX] { let f = Face::of(h, w, true, true, h % 2 == 0); assert!((6..=200).contains(&f.h)); one('W', &f); } }
    let f = Face::of(20, 0, false, false, false);
    assert_eq!(widest(STROKES, &f), (0..places(STROKES)).filter(|i| *i != 1).map(|i| advance(STROKES, i, &f)).max().unwrap());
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
    // The sign for one function after another stands at half height, a degree at the top.
    assert_ne!(paint(STROKES, place(STROKES, '∘'), &MONO).dots, paint(STROKES, place(STROKES, '°'), &MONO).dots);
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

/// A terminal of five by three after a program has written this.
fn after(s: &[u8]) -> term::Term { let mut t = term::Term::new(5, 3); t.write(s); t }
/// Its lines. The second half of a wide letter counts as a space.
fn lines(t: &term::Term) -> Vec<String> { t.cells.chunks(t.cols).map(|r| r.iter().map(|c| c.c).collect::<String>().trim_end().to_string()).collect() }

#[test]
fn wide_letters_take_two_cells() {
    let is = |s: &str, want: [&str; 3], at: (usize, usize)| { let t = after(s.as_bytes()); assert_eq!((lines(&t), (t.x, t.y)), (want.map(String::from).to_vec(), at), "{s:?}"); };
    is("世a", ["世 a", "", ""], (3, 0));
    // One cell is left: the letter goes down whole.
    is("abcd世x", ["abcd", "世 x", ""], (3, 1));
    is("abc世", ["abc世", "", ""], (4, 0));
    is("abc世x", ["abc世", "x", ""], (1, 1));
    // The very last cell of the screen.
    is("\x1b[3;5H世", ["", "", "世"], (2, 2));
    // Half of one is written over, from either side.
    is("世b\x1b[1Gx", ["x b", "", ""], (1, 0));
    is("世b\x1b[2Gx", [" xb", "", ""], (2, 0));
    is("a世界\x1b[3G国", ["a 国", "", ""], (4, 0));
    // Taking out, putting in and clearing in the middle of one.
    is("世bcd\x1b[2G\x1b[P", [" bcd", "", ""], (1, 0));
    is("世bcd\x1b[2G\x1b[@", ["   bc", "", ""], (1, 0));
    is("abc世\x1b[1G\x1b[@", [" abc", "", ""], (0, 0));
    is("世bcd\x1b[2G\x1b[K", ["", "", ""], (1, 0));
    is("世bcd\x1b[1G\x1b[X", ["  bcd", "", ""], (0, 0));
    is("世bcd\x1b[1G\x1b[1K", ["  bcd", "", ""], (0, 0));
    // Marks that belong to the letter before take no room, not even at the edge.
    is("e\u{301}a\u{200d}b", ["eab", "", ""], (3, 0));
    is("abcde\u{301}f", ["abcde", "f", ""], (1, 1));
    // A narrower window.
    let mut t = after("abc世".as_bytes()); t.resize(4, 3); assert_eq!(lines(&t), ["abc", "", ""]);
    let mut t = term::Term::new(1, 2); t.write("世世".as_bytes()); assert_eq!(t.cells.len(), 2);
}

#[test]
fn bytes_that_are_not_text_show_the_box() {
    for (b, want) in [(&b"a\xffb"[..], "a\u{fffd}b"), (b"a\xe4\xb8b", "a\u{fffd}b"), (b"\xc3\xc3\xa9", "\u{fffd}é"), (b"\xed\xa0\x80", "\u{fffd}"), (b"\xf7\xbf\xbf\xbf.", "\u{fffd}."), (b"\x80", "\u{fffd}"), (b"\xe4\n?", "\u{fffd}")] {
        assert_eq!(lines(&after(b))[0], want, "{b:x?}");
    }
}

#[test]
fn a_terminal_never_keeps_half_a_letter() {
    let mut x = 0x2545F4914F6CDD1D;
    let bits = ["a", "é", "世", "界", "\u{301}", "ｗ", "\r", "\n", "\t", "\x08", "\x1b[P", "\x1b[2P", "\x1b[@", "\x1b[3@", "\x1b[X", "\x1b[2X", "\x1b[K", "\x1b[1K", "\x1b[J", "\x1b[1J", "\x1b[2C", "\x1b[D", "\x1b[A", "\x1b[2;3H", "\x1b[L", "\x1b[M", "\x1bM", "\x1b[?1049h", "\x1b[?1049l", "\x1b[2;3r", "\x1b7", "\x1b8", "\u{0}", "\x1b[7m"];
    for _ in 0..3000 {
        let mut t = term::Term::new(1 + chance(&mut x) % 9, 1 + chance(&mut x) % 4);
        for _ in 0..60 {
            if chance(&mut x) % 15 == 0 { t.resize(1 + chance(&mut x) % 9, 1 + chance(&mut x) % 4); }
            t.write(bits[chance(&mut x) % bits.len()].as_bytes());
            for r in t.cells.chunks(t.cols) { for (i, k) in r.iter().enumerate() {
                assert_eq!(cells(k.c) == 2, r.get(i + 1).is_some_and(|k| k.half), "{:?}", lines(&t));
                assert!(!k.half || i > 0 && cells(r[i - 1].c) == 2 && k.c == ' ');
            } }
            assert!(t.x < t.cols && t.y < t.rows);
        }
    }
}

/// The shell reckons where its cursor is with `walk`. It has to agree with what the terminal does.
#[test]
fn the_shell_reckons_as_the_terminal_does() {
    let mut x = 0x2545F4914F6CDD1D;
    for _ in 0..5000 {
        let w = 2 + chance(&mut x) % 9;
        let s: String = (0..chance(&mut x) % 40).map(|_| ['a', 'é', '世', '\u{301}'][chance(&mut x) % 4]).collect();
        let mut t = term::Term::new(w, 60);
        t.write(s.as_bytes());
        let (r, c) = walk((0, 0), s.chars(), w);
        assert_eq!((t.y, t.x), (r, c.min(w - 1)), "{s:?} in {w}");
    }
    for (b, want) in [(&b""[..], (0, 0)), (b"a", (1, 1)), ("a世".as_bytes(), (2, 3)), ("e\u{301}".as_bytes(), (0, 2)), (b"a\xff", (1, 1)), (b"\x80\x80\x80\x80\x80\x80", (1, 1)), (b"a\xe4\xb8", (1, 2))] { assert_eq!(last(b), want, "{b:x?}"); }
}

#[test]
fn letters_are_drawn_once_and_without_memory_too() {
    let _one = arch::ONE.lock();
    let show = |c: char| { let mut g = gfx::Canvas::new(40, 20); let a = g.glyph(&gfx::UI, 3, 0, c, 0xFFFFFF); (a, g.px) };
    arch::TIGHT.set(true);
    let without: Vec<_> = "éЖ世\u{e000}—".chars().map(show).collect();
    arch::TIGHT.set(false);
    for _ in 0..2 { assert!(without == "éЖ世\u{e000}—".chars().map(show).collect::<Vec<_>>()); }
    assert!(show('\u{e000}') == show('\u{e001}') && show('\u{e000}') != show('?'));
    // On the kernel's screen a letter has the same place whatever drew it.
    let mut g = gfx::Canvas::new(200, 20);
    assert_eq!(g.text(&gfx::UI, 0, 0, "Żółć", 0), gfx::UI.width("Żółć"));
}

#[test]
fn a_wide_letter_is_drawn_whole_on_any_ground() {
    let _one = arch::ONE.lock();
    let show = |s: &str| { let mut t = after(s.as_bytes()); t.cursor = false; let mut g = gfx::Canvas::new(60, 60); t.draw(&mut g, 0, true); g.px };
    // The box around a letter AXIOM doesn't have reaches into the second cell, on a coloured ground too.
    let (plain, red) = (show("世"), show("\x1b[41m世"));
    let right = |px: &[u32], ground: u32| (0..18).any(|y| (15..24).any(|x| px[(y + 4) * 60 + x] != ground));
    assert!(right(&plain, term::BG) && right(&red, 0xF2667A));
    // The cursor covers both cells.
    let mut t = after("世\r".as_bytes());
    let mut g = gfx::Canvas::new(60, 60);
    t.draw(&mut g, 0, true);
    assert_eq!([g.px[4 * 60 + 7], g.px[4 * 60 + 23]], [0x7FA6FF; 2]);
    // History from before the window was narrower may end in half a letter.
    t.write("\n\n\nabc世\n\n\n\n".as_bytes());
    t.resize(4, 3);
    for scroll in 0..9 { t.draw(&mut g, scroll, true); }
}

/// Programs count cells with the C library's table. This computer's is as good as any.
#[test]
fn cells_are_counted_as_programs_count_them() {
    unsafe extern "C" { fn setlocale(c: i32, l: *const std::ffi::c_char) -> *const std::ffi::c_char; fn wcwidth(c: i32) -> i32; }
    if unsafe { setlocale(0, c"C.UTF-8".as_ptr()) }.is_null() { return; }
    let mut other: Vec<(u32, usize, i32)> = Vec::new();
    for c in (0xA0..0x40000).filter_map(char::from_u32) { let w = unsafe { wcwidth(c as i32) }; if w >= 0 && w as usize != cells(c)
        // Changed in Unicode 16 and 17. This computer's library may be older.
        && !matches!(c, '\u{2630}'..='\u{2637}' | '\u{268a}'..='\u{268f}' | '\u{1171e}' | '\u{1d300}'..='\u{1d376}') { other.push((c as u32, cells(c), w)); } }
    let show: Vec<String> = other.iter().take(60).map(|o| format!("{:x}:{}/{}", o.0, o.1, o.2)).collect();
    assert!(other.is_empty(), "{} differ: {show:?}", other.len());
}

/// Everything from the first line there is to the end of the screen.
fn whole(t: &term::Term) -> String { t.text((0, 0), (u64::MAX, usize::MAX)) }

#[test]
fn a_line_that_went_on_is_copied_as_one() {
    let is = |s: &str, want: &str| assert_eq!(whole(&after(s.as_bytes())).trim_end_matches('\n'), want, "{s:?}");
    is("rm -r /a b", "rm -r /a b");
    is("ab   cd", "ab   cd");
    is("abcde\r\nf", "abcde\nf");
    is("ab  \r\ncd", "ab\ncd");
    // The cell that a wide letter left empty is no space, but one that was typed there is.
    is("abcd世x", "abcd世x");
    is("abcd 世x", "abcd 世x");
    is("世界世界", "世界世界");
    // The end of the first row was cleared, or written again, so the second begins a line.
    is("abcdefg\x1b[1;4H\x1b[K\x1b[3;1H", "abc\nfg");
    // It moved up out of sight, and is still one.
    is("abcdefg\r\n1\r\n2\r\n3\r\n4", "abcdefg\n1\n2\n3\n4");
}
#[test]
fn what_is_selected_stays_on_its_text() {
    let mut t = after(b"one\r\ntwo\r\nsix");
    let at = |t: &term::Term, x: i32, y: i32| t.place(6 + x * 9, 4 + y * 18 + 9, 0);
    t.sel = Some((at(&t, 0, 1), at(&t, 3, 1)));
    assert_eq!(t.selected().as_deref(), Some("two"));
    // From the right to the left is the same, and nothing is nothing.
    t.sel = Some((at(&t, 3, 1), at(&t, 0, 1)));
    assert_eq!(t.selected().as_deref(), Some("two"));
    for i in 0..1000 { t.write(format!("\r\n{i}").as_bytes()); assert_eq!(t.selected().as_deref(), Some("two"), "{i}"); }
    // Then it goes, a part at a time, and nobody looks where it was.
    for i in 0..100 { t.write(format!("\r\n{i}").as_bytes()); assert!(matches!(t.selected().as_deref(), None | Some("two"))); }
    assert_eq!(t.selected(), None);
    t.sel = Some((at(&t, 1, 1), at(&t, 1, 1)));
    assert_eq!(t.selected(), None);
    // Whatever changes the text ends it. What changes beside it doesn't.
    for (s, stays) in [("\x1b[1;1Hx", true), ("\x1b[2;1Hx", false), ("\x1b[2;5H\x1b[K", false), ("\x1b[3;1H\x1b[2K", true), ("\x1b[2J", false), ("\x1b[3J", false), ("\x1b[?1049h", false), ("\x1b[1;1H\x1b[L", false), ("\x1b[2;1H\x1b[P", false),
        ("\x1b[2;1H\x1b[@", false), ("\x1b[1;1H\x1bM", false), ("\x1b[1;2r\x1b[2;1H\n", true), ("\x1b[1;2r\x1b[1;1H\x1b[T", false), ("\x1bc", false), ("\x1b[1mhello", true)] {
        let mut t = after(b"one\r\ntwo\r\nsix\r");
        t.sel = Some((at(&t, 0, 1), at(&t, 3, 1)));
        t.write(s.as_bytes());
        assert_eq!(t.selected().as_deref(), stays.then_some("two"), "{s:?}");
    }
    // Rows under the part that scrolls stay where they are, and what is selected there would be another line.
    let mut t = after(b"one\r\ntwo\r\nsix");
    t.sel = Some((at(&t, 0, 2), at(&t, 3, 2)));
    t.write(b"\x1b[1;2r\x1b[2;1H\n");
    assert_eq!(t.selected(), None);
    let mut t = after(b"one\r\ntwo");
    t.sel = Some((at(&t, 0, 1), at(&t, 3, 1)));
    t.resize(9, 9);
    assert_eq!(t.selected(), None);
}
#[test]
fn a_wide_letter_is_selected_whole() {
    let mut t = after("a世b".as_bytes());
    for (from, to, want) in [(0, 2, "a世"), (2, 4, "世b"), (1, 2, "世"), (2, 3, "世"), (3, 4, "b")] { t.sel = Some(((0, from), (0, to))); assert_eq!(t.selected().as_deref(), Some(want), "{from} to {to}"); }
    let mut t = term::Term::new(40, 2);
    t.write("see ~/a-b_c.txt, (世界) ok".as_bytes());
    for (x, want) in [(0, "see"), (6, "~/a-b_c.txt"), (15, ","), (17, "("), (19, "世界"), (3, " "), (39, " ")] {
        let (a, b) = t.word((0, x)).unwrap();
        assert_eq!(t.text(a, b).trim_end(), want.trim_end(), "{x}");
    }
}
/// Whatever a program prints, and wherever somebody points.
#[test]
fn selecting_never_goes_wrong() {
    let mut x = 0x2545F4914F6CDD1D;
    let bits = ["a", " ", "世", "\r\n", "\n", "\x1b[P", "\x1b[2@", "\x1b[K", "\x1b[J", "\x1b[3J", "\x1b[A", "\x1b[2;3H", "\x1b[L", "\x1b[M", "\x1b[S", "\x1b[T", "\x1bM", "\x1b[1;2r", "\x1b[r", "\x1b[?1049h", "\x1b[?1049l", "\x1bc", "abcdefghijkl"];
    let mut c = gfx::Canvas::new(80, 80);
    let _one = arch::ONE.lock().unwrap_or_else(|e| e.into_inner());
    for _ in 0..2000 {
        let mut t = term::Term::new(1 + chance(&mut x) % 9, 1 + chance(&mut x) % 4);
        for _ in 0..60 {
            if chance(&mut x) % 15 == 0 { t.resize(1 + chance(&mut x) % 9, 1 + chance(&mut x) % 4); }
            t.write(bits[chance(&mut x) % bits.len()].as_bytes());
            let mut p = || t.place(chance(&mut x) as i32 % 200 - 60, chance(&mut x) as i32 % 200 - 60, chance(&mut x) % 9);
            let (a, b) = (p(), p());
            assert_eq!(t.text(a, b), t.text(b, a));
            assert!(!t.text(a, b).contains('\0'));
            if let Some((a, b)) = t.word(a) { assert!(a.0 == b.0 && a.1 < b.1); }
            if chance(&mut x) % 3 == 0 { t.sel = Some((a, b)); }
            let _ = t.selected();
        }
        t.draw(&mut c, 2, true);
    }
}
#[test]
fn a_paste_is_only_text() {
    for (from, to) in [("a\r\nb\nc", "a\rb\rc"), ("\tx\u{1b}[201~\u{3}\u{7f}\u{9b}é世", "\tx[201~é世"), ("\0", ""), ("\n", "\r")] { assert_eq!(term::pasted(from), to); }
}

// ---- font files ----
use made_font::{Made, Shape, SAME};
use truetype::{About, Ink, Size};
fn read(b: &[u8]) -> impl Fn(usize, usize) -> Option<Vec<u8>> { move |at, n| b.get(at..at.checked_add(n)?).map(|b| b.to_vec()) }
fn about(b: &[u8], n: usize) -> Result<About, &'static str> { truetype::describe(&read(b), b.len(), n) }
fn plain(dots: i64) -> Size { Size { up: dots * 64, across: dots * 64, lean: false, bold: 0 } }
const WHOLE: [i32; 4] = [4096; 4];
fn ink(b: &[u8], a: &About, c: char, s: &Size) -> Ink { a.draw(b, a.number(b, c), s, WHOLE).unwrap_or_else(|| panic!("{c:?} can't be drawn")) }
/// How much of the dot at this place is covered: across from the letter's place, up from the baseline.
fn dot(i: &Ink, x: i32, y: i32) -> u8 { let (x, y) = (x + i.left, i.up - 1 - y); if (0..i.w).contains(&x) && (0..i.h).contains(&y) { i.dots[(y * i.w + x) as usize] } else { 0 } }

#[test]
fn a_font_file_says_what_is_in_it() {
    let b = Made::default().file();
    let a = about(&b, 0).unwrap();
    assert_eq!((a.family.as_str(), a.style.as_str(), a.full.as_str(), a.weight, a.slanted, a.fixed, a.unit, a.reach(), a.symbols), ("Made Up", "Regular", "Made Up Regular", 400, false, false, 1000, (800, 200), false));
    assert_eq!((&a.families[..], &a.fulls[..]), (&["made up".to_string()][..], &["made up regular".to_string()][..]));
    assert_eq!("ABCDEF x😀é\u{1F601}\u{FFFF}".chars().map(|c| a.number(&b, c)).collect::<Vec<_>>(), [1, 2, 3, 4, 5, 6, 7, 8, 9, 0, 0, 0]);
    assert_eq!((a.room(&b, 1), a.room(&b, 5), a.room(&b, 6), a.room(&b, 60000)), ((600, 50), (500, 100), (500, -1800), (1000, 0)));
    assert_eq!((a.part(&b, None).map(|p| p.len()), a.part(&b, Some(*b"head")).map(|p| p.len()), a.part(&b, Some(*b"GSUB"))), (Some(b.len()), Some(54), None));
    // Some fonts say how far they reach down with a sign before it.
    let b = Made { high: [905, -212], ..Default::default() }.file();
    assert_eq!(about(&b, 0).unwrap().reach(), (905, 212));
    // In a file with several, a font begins at its own list of tables, and `ttcf` means all of the file.
    let b = made_font::together(&[Made::default(), Made::default()]);
    let a = about(&b, 1).unwrap();
    assert!(a.part(&b, None).is_some_and(|p| p[..4] == [0, 1, 0, 0] && p.len() < b.len() / 2 + 20));
    assert_eq!(a.part(&b, Some(*b"ttcf")).map(|p| p.len()), Some(b.len()));
    // A font of symbols has its letters at F000 and up. They are found by either.
    let b = Made { symbols: true, ..Default::default() }.file();
    let a = about(&b, 0).unwrap();
    assert_eq!((a.symbols, a.number(&b, 'B'), a.number(&b, '\u{F042}'), a.number(&b, '\u{142}')), (true, 2, 2, 0));
    // Two in one file. Names of 40 letters are found by their first 31.
    let b = made_font::together(&[Made::default(), Made { family: "The Family With Quite A Long Name Indeed", weight: 700, slanted: true, ..Default::default() }]);
    assert_eq!(truetype::fonts(&read(&b)), Ok(2));
    let (a, z) = (about(&b, 0).unwrap(), about(&b, 1).unwrap());
    assert_eq!((a.family.as_str(), z.families[0].as_str(), z.weight, z.slanted), ("Made Up", "the family with quite a long na", 700, true));
    assert_eq!(z.number(&b, 'C'), 3);
    assert!(about(&b, 2).is_err());
}

#[test]
fn outlines_become_dots() {
    let b = Made::default().file();
    let a = about(&b, 0).unwrap();
    // 100 dots for 1,000 units: every edge lies between two dots, so each is covered or not.
    let s = plain(100);
    let i = ink(&b, &a, 'A', &s);
    assert_eq!((i.left, i.up, i.w, i.h), (-5, 70, 50, 70));
    for y in -5..80 { for x in -5..70 { let on = (5..55).contains(&x) && (0..70).contains(&y) && !((15..45).contains(&x) && (10..60).contains(&y)); assert_eq!(dot(&i, x, y), if on { 255 } else { 0 }, "A {x} {y}"); } }
    // Where two overlap there is no hole.
    let i = ink(&b, &a, 'C', &s);
    for y in -5..80 { for x in -5..70 { let on = (5..35).contains(&x) && (0..70).contains(&y) || (20..60).contains(&x) && (20..50).contains(&y); assert_eq!(dot(&i, x, y), if on { 255 } else { 0 }, "C {x} {y}"); } }
    // A at half its size 40 up; C at half, upside down, 40 across and 35 up.
    let i = ink(&b, &a, 'D', &plain(200));
    for (x, y, on) in [(6, 81, true), (54, 149, true), (30, 115, false), (54, 150, false), (85, 1, true), (85, 69, true), (85, 70, false), (120, 35, true), (120, 19, false), (120, 50, false), (110, 19, true), (141, 35, false)] { assert_eq!(dot(&i, x, y) == 255, on, "D {x} {y}"); }
    // The table for widths says where the ink begins.
    let i = ink(&b, &a, 'E', &s);
    assert_eq!((i.left, i.w), (-10, 30));
    // Half a dot is half covered: 50 units are 0.5 dots with 10.
    let i = ink(&b, &a, 'A', &plain(10));
    assert_eq!((dot(&i, 0, 0), dot(&i, 5, 0), dot(&i, 1, 0), dot(&i, 1, 3), dot(&i, 2, 3)), (128, 128, 255, 128, 0));
    assert_eq!(ink(&b, &a, ' ', &s).dots.len(), 0);
    // What lies left of the frame still counts for what is right of it, and nothing goes wrong above or below.
    let i = a.draw(&b, 6, &s, [20, 30, 25, 0]).unwrap();
    assert_eq!((i.left, i.up, i.w, i.h), (20, 25, 50, 15));
    assert!(i.dots.iter().all(|d| *d == 255));
    // Wider and leaning. The baseline stays.
    let i = ink(&b, &a, 'x', &Size { bold: 3, ..s });
    assert_eq!((i.left, i.w, dot(&i, 42, 5), dot(&i, 43, 5)), (-10, 33, 255, 0));
    let i = ink(&b, &a, 'x', &Size { lean: true, ..s });
    assert_eq!((dot(&i, 10, 0) > 200, dot(&i, 10, 39), dot(&i, 18, 39) > 200, dot(&i, 46, 39) > 200, dot(&i, 42, 0)), (true, 0, true, true, 0));
    // Twice as wide as high.
    let i = ink(&b, &a, 'x', &Size { across: 200 * 64, ..s });
    assert_eq!((i.left, i.w, i.h), (-20, 60, 40));
}

/// What `ffmpeg` makes of these letters with FreeType and no hinting: for each its ink, without the rows and columns around it that have only a trace.
fn others(font: &std::path::Path, letters: &[char], size: i64) -> Option<Vec<(usize, usize, Vec<u8>)>> {
    let (w, h) = (size as usize * 4, size as usize * 4);
    let dir = font.parent()?;
    // One picture below the other.
    let filters: Vec<String> = letters.iter().enumerate().map(|(i, c)| { let f = dir.join(format!("{size}-{i}.txt")); std::fs::write(&f, c.to_string()).unwrap(); format!("drawtext=fontfile={}:textfile={}:expansion=none:fontsize={size}:fontcolor=white:x={}:y={}:y_align=baseline:ft_load_flags=no_hinting", font.display(), f.display(), w / 4, i * h + h / 2) }).collect();
    let o = std::process::Command::new("ffmpeg").args(["-v", "error", "-f", "lavfi", "-i", &format!("color=black:s={w}x{}", h * letters.len()), "-frames:v", "1", "-vf", &format!("format=rgb24,{}", filters.join(",")), "-pix_fmt", "rgb24", "-f", "rawvideo", "-"]).output().ok()?;
    assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
    // In colours, because the greys of films go from 16 to 235 only.
    let grey: Vec<u8> = o.stdout.chunks(3).map(|c| c[0]).collect();
    assert_eq!(grey.len(), w * h * letters.len());
    Some(grey.chunks(w * h).map(|p| trimmed(p, w)).collect())
}
fn trimmed(p: &[u8], w: usize) -> (usize, usize, Vec<u8>) {
    let on: Vec<(usize, usize)> = p.iter().enumerate().filter(|(_, d)| **d > 8).map(|(i, _)| (i % w, i / w)).collect();
    let Some(x0) = on.iter().map(|p| p.0).min() else { return (0, 0, vec![]) };
    let (x1, y0, y1) = (on.iter().map(|p| p.0).max().unwrap(), on[0].1, on[on.len() - 1].1);
    (x1 + 1 - x0, y1 + 1 - y0, (y0..=y1).flat_map(|y| p[y * w + x0..=y * w + x1].iter().copied()).collect())
}
#[test]
fn letters_look_as_others_draw_them() {
    let dir = std::env::temp_dir().join(format!("axiom-letters-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (made, real) = (dir.join("made.ttf"), dir.join("real.ttf"));
    std::fs::write(&made, Made::default().file()).unwrap();
    let there = std::fs::copy("/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf", &real).is_ok();
    for (font, text, far) in [(&made, "ABCDE", 20), (&real, "aegSß8@Åж€", 20)] {
        if font == &real && !there { assert!(std::env::var_os("AXIOM_NO_SKIP").is_none(), "no DejaVu Sans here"); println!("SKIPPED: no DejaVu Sans"); continue; }
        let b = std::fs::read(font).unwrap();
        let a = about(&b, 0).unwrap();
        let letters: Vec<char> = text.chars().collect();
        for size in [9, 12, 20, 36, 60, 160] {
            let Some(theirs) = others(font, &letters, size) else { assert!(std::env::var_os("AXIOM_NO_SKIP").is_none(), "no ffmpeg here"); println!("SKIPPED: no ffmpeg"); return };
            for (c, (w, h, p)) in letters.iter().zip(theirs) {
                let i = ink(&b, &a, *c, &plain(size));
                let ours = trimmed(&i.dots, i.w as usize);
                // At an edge there may be just enough ink for one and not for the other.
                let mut best = (255, u64::MAX);
                for dy in -1i32..=1 { for dx in -1i32..=1 {
                    let at = |p: &[u8], w: usize, h: usize, x: i32, y: i32| if x >= 0 && y >= 0 && x < w as i32 && y < h as i32 { p[y as usize * w + x as usize] } else { 0 };
                    let d = (-1..=h as i32).flat_map(|y| (-1..=w as i32).map(move |x| (x, y))).map(|(x, y)| at(&p, w, h, x, y).abs_diff(at(&ours.2, ours.0, ours.1, x + dx, y + dy)) as u64);
                    let all: Vec<u64> = d.collect();
                    best = best.min((*all.iter().max().unwrap(), all.iter().sum()));
                } }
                assert!(w.abs_diff(ours.0) <= 1 && h.abs_diff(ours.1) <= 1 && best.0 <= far, "{c} at {size}: {w}x{h} there, {}x{} here, off by {best:?}", ours.0, ours.1);
            }
        }
    }
    let _ = std::fs::remove_dir_all(dir);
}

/// Asks a file for everything there is, whatever it says.
fn use_all(b: &[u8]) { use_at(b, &[plain(20), Size { lean: true, bold: 9, up: 200 * 64, across: 800 * 64 }]) }
fn use_at(b: &[u8], sizes: &[Size]) {
    for n in 0..truetype::fonts(&read(b)).unwrap_or(0).min(3) {
        let Ok(a) = about(b, n) else { continue };
        for c in "ABCDEFx 😀é\u{F041}\u{FFFF}".chars() {
            let g = a.number(b, c);
            assert!(g < a.count);
            a.room(b, g);
            for s in sizes {
                if let Some(i) = a.draw(b, g, s, [200, 800, 200, 100]) { assert!(i.w <= 1000 && i.h <= 300 && i.dots.len() == (i.w * i.h) as usize); }
            }
        }
        a.draw(b, usize::MAX, &plain(20), WHOLE);
        a.room(b, usize::MAX);
        a.reach();
        for tag in [*b"glyf", *b"head", *b"none"] { a.part(b, Some(tag)); }
    }
}
#[test]
fn a_damaged_font_file_does_no_harm() {
    let few = [Size { lean: true, bold: 2, ..plain(12) }];
    let use_few = |b: &[u8]| use_at(b, &few);
    let begin = std::time::Instant::now();
    let good = Made::default().file();
    for n in 0..good.len() { use_few(&good[..n]); }
    // Every byte, and every two of them, says something else.
    for i in 0..good.len() { for v in [0, 1, 0x7F, 0x80, 0xFF] { let mut b = good.clone(); b[i] = v; use_few(&b); if i % 2 == 0 && i + 1 < b.len() { b[i + 1] = v; use_few(&b); } } }
    let two = made_font::together(&[Made::default(), Made { symbols: true, ..Default::default() }]);
    let mut x = 88172645463325252;
    for round in 0..100000 { let mut b = if round % 4 == 0 { two.clone() } else { good.clone() }; for _ in 0..1 + chance(&mut x) % 12 { let i = chance(&mut x) % b.len(); b[i] = chance(&mut x) as u8; } use_few(&b); }
    println!("{:?}", begin.elapsed());
    assert!(begin.elapsed().as_secs() < 60, "{:?}", begin.elapsed());
}
/// Changes a number in one of the tables.
fn lie(tag: &[u8; 4], at: usize, v: &[u8]) -> Vec<u8> {
    let mut t = Made::default().tables();
    let b = &mut t.iter_mut().find(|t| t.0 == tag).unwrap().1;
    b[at..at + v.len()].copy_from_slice(v);
    made_font::file(&t, 0)
}
#[test]
fn lies_in_a_font_file_are_refused() {
    let no = |b: Vec<u8>, why: &str| { let a = about(&b, 0); use_all(&b); assert!(a.as_ref().is_err_and(|e| e.contains(why)), "{:?} {why}", a.err()) };
    no(vec![], "too short");
    no(b"OTTO12345678".to_vec(), "PostScript");
    no(b"MZ\x90\0\0\0\0\0\0\0\0\0".to_vec(), "isn't a TrueType");
    for unit in [0u16, 15, 16385, 0xFFFF] { no(lie(b"head", 18, &unit.to_be_bytes()), "makes no sense"); }
    no(lie(b"head", 50, &[0, 2]), "damaged");
    no(lie(b"maxp", 4, &[0, 0]), "no letters");
    no(lie(b"hhea", 34, &[0, 0]), "how wide");
    no(lie(b"cmap", 2, &[0, 0]), "list of letters");
    no(lie(b"cmap", 2, &[0xFF, 0xFF]), "list of letters");
    no(lie(b"name", 2, &[0, 0]), "no name");
    for (i, tag) in [b"head", b"hhea", b"maxp", b"hmtx", b"loca", b"glyf", b"cmap", b"name"].iter().enumerate() { let mut t = Made::default().tables(); t.retain(|t| t.0 != *tag); no(made_font::file(&t, 0), "missing"); assert!(i < 8); }
    // Without the two that only say more, all goes by the others.
    let mut t = Made::default().tables();
    t.retain(|t| t.0 != b"OS/2" && t.0 != b"post");
    let b = made_font::file(&t, 0);
    let a = about(&b, 0).unwrap();
    assert_eq!((a.reach(), a.weight, a.fixed, a.of_os2(2)), ((800, 200), 400, false, 0));
    // A font in a file of several that is that file itself.
    let mut two = made_font::together(&[Made::default()]);
    two[12..16].copy_from_slice(&[0; 4]);
    no(two, "isn't a TrueType");
    for n in [0u32, 65, u32::MAX] { let mut two = made_font::together(&[Made::default()]); two[8..12].copy_from_slice(&n.to_be_bytes()); no(two, "no fonts, or too many"); }

    // Lies that only take a letter away.
    let gone = |b: Vec<u8>, c: char, there: char| { let a = about(&b, 0).unwrap(); assert!(a.draw(&b, a.number(&b, c), &plain(20), WHOLE).is_none(), "{c} is drawn"); assert!(a.draw(&b, a.number(&b, there), &plain(20), WHOLE).is_some_and(|i| i.w > 0), "{there} isn't"); };
    let made = Made::default().tables();
    let glyf = |i: usize| { let l = &made.iter().find(|t| t.0 == b"loca").unwrap().1; u32::from_be_bytes(l[i * 4..i * 4 + 4].try_into().unwrap()) as usize };
    // Its place goes backwards, or past the end.
    gone(lie(b"loca", 4, &u32::MAX.to_be_bytes()), 'A', 'C');
    gone(lie(b"loca", 8, &[0; 4]), 'A', 'C');
    // Ends of outlines that go down, too many points, too many outlines, instructions without end.
    gone(lie(b"glyf", glyf(1) + 10, &[0, 9]), 'A', 'C');
    gone(lie(b"glyf", glyf(1) + 12, &[0xFF, 0xFE]), 'A', 'C');
    gone(lie(b"glyf", glyf(1), &[0x7F, 0xFF]), 'A', 'C');
    gone(lie(b"glyf", glyf(1) + 14, &[0xFF, 0xFF]), 'A', 'C');
    // Parts that aren't there, that are the letter itself, or that are joined by the numbers of points.
    gone(lie(b"glyf", glyf(4) + 12, &[0xFF, 0xFF]), 'D', 'A');
    gone(lie(b"glyf", glyf(4) + 12, &[0, 4]), 'D', 'A');
    gone(lie(b"glyf", glyf(4) + 10, &[0, 0xA1]), 'D', 'A');
    // An outline further away than numbers go.
    let far = |m| { let mut l = made_font::letters(); for i in 0..7 { l.push(made_font::Letter { code: 0x100 + i, advance: 500, begins: None, shape: Shape::Joined(vec![(if i == 0 { 1 } else { 9 + i as u16 }, m, 30000, 30000)]) }); } Made { letters: l, ..Default::default() }.file() };
    use_all(&far([32767; 4]));
    let b = far(SAME);
    let a = about(&b, 0).unwrap();
    assert!(a.draw(&b, a.number(&b, '\u{101}'), &Size { across: 800 * 64, ..plain(200) }, [200, 800, 200, 100]).is_none());
}
#[test]
fn a_letter_has_a_budget() {
    // Each level asks for the one below 40 times.
    let mut l = made_font::letters();
    for i in 0..8u16 { l.push(made_font::Letter { code: 0x100 + i as u32, advance: 500, begins: Some(0), shape: Shape::Joined(vec![(if i == 0 { 1 } else { 9 + i }, SAME, 0, 0); 40]) }); }
    // As many points as there may be, up and down over the whole height; and one more than that.
    for n in [8192, 8193] { l.push(made_font::Letter { code: 0x110 + n - 8192, advance: 500, begins: None, shape: Shape::Outlines(vec![(0..n).map(|i| ((i % 977) as i16, if i % 2 == 0 { -200 } else { 800 }, i % 3 == 0)).collect()]) }); }
    // Blanks, which have no points or outlines: only their number can be too much. 7 is the space.
    let blanks = l.len() as u16;
    for (i, part) in [7, blanks].into_iter().enumerate() { l.push(made_font::Letter { code: 0x120 + i as u32, advance: 500, begins: Some(0), shape: Shape::Joined(vec![(part, SAME, 0, 0); 40]) }); }
    let b = Made { letters: l, ..Default::default() }.file();
    let a = about(&b, 0).unwrap();
    let begin = std::time::Instant::now();
    let huge = |c| a.draw(&b, a.number(&b, c), &Size { lean: true, bold: 8, ..plain(200) }, [600, 2400, 600, 600]);
    assert!(huge('\u{100}').is_some_and(|i| i.w > 0));
    for i in 1..8 { assert!(huge(char::from_u32(0x100 + i).unwrap()).is_none()); }
    assert!(huge('\u{110}').is_some());
    assert!(huge('\u{111}').is_none());
    assert!(huge('\u{120}').is_some());
    assert!(huge('\u{121}').is_none());
    println!("{:?}", begin.elapsed());
    assert!(begin.elapsed().as_millis() < 2000, "{:?}", begin.elapsed());
}

/// A shadow is drawn in layers, and a window lies over most of them. What it will cover isn't drawn: with a few large windows that took longer than all the rest of the screen.
#[test]
fn a_shadow_is_only_drawn_where_it_is_seen() {
    let window = |g: &mut gfx::Canvas, [x, y, w, h]: [i32; 4]| g.round(x, y, w, h, 10, 0x1C2640, 255);
    let noise = |w: i32, h: i32| { let mut g = gfx::Canvas::new(w, h); for (i, p) in g.px.iter_mut().enumerate() { *p = (i as u32).wrapping_mul(0x9E37_79B1) >> 8; } g };
    // In the middle, over each edge, as large as the screen, and too small to have a middle.
    for at in [[40, 30, 120, 90], [-30, 20, 100, 60], [150, 100, 120, 90], [60, -20, 80, 50], [0, 0, 200, 150], [-20, -20, 260, 200], [50, 50, 20, 20], [50, 50, 6, 4]] {
        let [x, y, w, h] = at;
        let (mut all, mut seen) = (noise(200, 150), noise(200, 150));
        let before = noise(200, 150);
        for i in 0..8 { all.round(x - 7 + i, y - 4 + i, w + 14 - 2 * i, h + 15 - 2 * i, 16 - i, 0, 16); }
        let under = [x, y + 10, w, h - 20];
        for i in 0..8 { seen.round_but(x - 7 + i, y - 4 + i, w + 14 - 2 * i, h + 15 - 2 * i, 16 - i, 0, 16, under); }
        for yy in under[1].max(0)..(under[1] + under[3]).min(150) { for xx in x.max(0)..(x + w).min(200) { let n = (yy * 200 + xx) as usize; assert_eq!(seen.px[n], before.px[n], "{at:?}: drawn at {xx}, {yy}, where the window comes"); } }
        window(&mut all, at);
        window(&mut seen, at);
        assert!(all.px == seen.px, "{at:?}: it looks different");
    }
}
