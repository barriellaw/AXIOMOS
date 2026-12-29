//! What a key gives on each keyboard layout. No virtual computer is needed: the kernel, the programs that translate and this
//! test use the same file.
extern crate alloc;
#[path = "../system/keys.rs"]
#[allow(dead_code)]
mod keys;
#[path = "../system/font/draw.rs"]
#[allow(dead_code)]
mod draw;
use keys::*;

const US: u8 = 0;
const UK: u8 = 1;
const DE: u8 = 2;
const FR: u8 = 3;
const ES: u8 = 4;
const PT: u8 = 5;
const IT: u8 = 6;
const SE: u8 = 7;
const DK: u8 = 8;
const NO: u8 = 9;
const NONE: Held = Held { shift: false, ctrl: false, alt: false, third: false, caps: false };
const SHIFT: Held = Held { shift: true, ..NONE };
const CTRL: Held = Held { ctrl: true, ..NONE };
const THIRD: Held = Held { third: true, ..NONE };
const CAPS: Held = Held { caps: true, ..NONE };
fn all() -> impl Iterator<Item = Held> { (0..32).map(|b| Held { shift: b & 1 != 0, ctrl: b & 2 != 0, alt: b & 4 != 0, third: b & 8 != 0, caps: b & 16 != 0 }) }
fn ch(layout: u8, code: u8, h: Held) -> char { gives(layout, code, h).0 }

// ---- what was there before there were layouts ----
const OLD_PLAIN: &[u8; 58] = b"\0\x1b1234567890-=\x7f\tqwertyuiop[]\r\0asdfghjkl;'`\0\\zxcvbnm,./\0*\0 ";
const OLD_SHIFT: &[u8; 58] = b"\0\x1b!@#$%^&*()_+\x7f\tQWERTYUIOP{}\r\0ASDFGHJKL:\"~\0|ZXCVBNM<>?\0*\0 ";
fn old(code: u8, h: Held) -> u8 {
    let (c, ext) = (code & 0x7F, code & 0x80 != 0);
    let mut ch = match c {
        0x1C if ext => b'\r', 0x35 if ext => b'/',
        _ if ext => 0,
        0..=57 => { let mut v = if h.shift { OLD_SHIFT } else { OLD_PLAIN }[c as usize]; if h.caps && v.is_ascii_alphabetic() { v ^= 32; } v }
        0x47..=0x53 => b"789-456+1230."[c as usize - 0x47],
        _ => 0,
    };
    if h.ctrl && matches!(ch, b'@'..=b'_' | b'a'..=b'z') { ch &= 31; }
    ch
}
fn old_windows(code: u8, ch: u8) -> u8 {
    match code { 0xC8 => 0x26, 0xD0 => 0x28, 0xCB => 0x25, 0xCD => 0x27, 0xC7 => 0x24, 0xCF => 0x23, 0xC9 => 0x21, 0xD1 => 0x22, 0xD3 => 0x2E, 0xD2 => 0x2D, 0x2A | 0x36 => 0x10, 0x1D | 0x9D => 0x11, 0x38 | 0xB8 => 0x12, 0x0E => 8, 0x0F => 9, 0x1C | 0x9C => 13, 1 => 27, 0x39 => 32, 0x3B..=0x44 => code - 0x3B + 0x70, 0x57 => 0x7A, 0x58 => 0x7B,
        2..=10 => b'0' + code - 1, 11 => b'0', 0x0C => 0xBD, 0x0D => 0xBB, 0x1A => 0xDB, 0x1B => 0xDD, 0x27 => 0xBA, 0x28 => 0xDE, 0x29 => 0xC0, 0x2B => 0xDC, 0x33 => 0xBC, 0x34 => 0xBE, 0x35 => 0xBF,
        _ => if ch.is_ascii_alphanumeric() { ch.to_ascii_uppercase() } else { 0 } }
}
#[test]
fn a_us_keyboard_is_what_it_was() {
    for code in 0..=255u8 {
        // This key had nothing before, and Control with a letter now gives the same with Shift, as it did.
        if code == 0x56 { continue; }
        for h in all().filter(|h| !h.third) { assert_eq!(ch(US, code, h), old(code, h) as char, "{code:#x} {h:?}"); }
        assert_eq!(windows(US, code), old_windows(code, old(code, NONE)), "{code:#x}");
    }
    assert_eq!((ch(US, 0x56, NONE), ch(US, 0x56, SHIFT)), ('<', '>'));
}

// ---- the charts, key by key ----
#[test]
fn the_charts_are_right() {
    // Number of the key, then plain, Shift, third level, and that with Shift. A dot is nothing.
    let uk = "03 2\"  04 3£  05 4$€€  28 '@  29 `¬¦¦  2b #~  56 \\|  12 eEéÉ  16 uUúÚ  17 iIíÍ  18 oOóÓ  1e aAáÁ";
    let de = "02 1!  03 2\"²²  04 3§³³  05 4$  06 5%  07 6&  08 7/{{  09 8([[  0a 9)]]  0b 0=}}  0c ß?\\ẞ  0d ´`  10 qQ@@  12 eE€€  15 zZ  1a üÜ  1b +*~~  27 öÖ  28 äÄ  29 ^°  2b #'  2c yY  32 mMµµ  33 ,;  34 .:  35 -_  53 ,,  56 <>||";
    // From Microsoft's files, by a program. Italian has a backtick and a ~ that aren't there, or it couldn't type all of ASCII.
    let fr = "02 &1  03 é2~~  04 \"3##  05 '4{{  06 (5[[  07 -6||  08 è7``  09 _8\\\\  0a ç9^^  0b à0@@  0c )°]]  0d =+}}  10 aA  11 zZ  12 eE€€  1a ^¨  1b $£¤¤  1e qQ  27 mM  28 ù%  29 ²\0  2b *µ  2c wW  32 ,?  33 ;.  34 :/  35 !§";
    let es = "02 1!||  03 2\"@@  04 3·##  05 4$~~  06 5%€€  07 6&¬¬  08 7/  09 8(  0a 9)  0b 0=  0c '?  0d ¡¿  12 eE€€  1a `^[[  1b +*]]  27 ñÑ  28 ´¨{{  29 ºª\\\\  2b çÇ}}  33 ,;  34 .:  35 -_";
    let pt = "03 2\"@@  04 3#££  05 4$§§  06 5%€€  07 6&  08 7/{{  09 8([[  0a 9)]]  0b 0=}}  0c '?  0d «»  12 eE€€  1a +*¨¨  1b ´`]]  27 çÇ  28 ºª  29 \\|  2b ~^  33 ,;  34 .:  35 -_";
    let it = "03 2\"  04 3£  06 5%€€  07 6&  08 7/  09 8(  0a 9)  0b 0=  0c '?``  0d ì^~~  12 eE€€  1a èé[{  1b +*]}  27 òç@@  28 à°##  29 \\|  2b ù§  33 ,;  34 .:  35 -_";
    let north = "03 2\"@@  04 3#££  05 4¤$$  06 5%€€  07 6&  08 7/{{  09 8([[  0a 9)]]  0b 0=}}  12 eE€€  1a åÅ  1b ¨^~~  2b '*  32 mMµµ  33 ,;  34 .:  35 -_  53 ,,  ";
    let se = &format!("{north}0c +?\\\\  0d ´`  27 öÖ  28 äÄ  29 §½  56 <>||")[..];
    let dk = &format!("{north}0c +?  0d ´`||  27 æÆ  28 øØ  29 ½§  56 <>\\\\")[..];
    let no = &format!("{north}0c +?  0d \\`´´  27 øØ  28 æÆ  29 |§")[..];
    for (layout, chart) in [(UK, uk), (DE, de), (FR, fr), (ES, es), (PT, pt), (IT, it), (SE, se), (DK, dk), (NO, no)] {
        let mut told = std::collections::BTreeMap::new();
        for entry in chart.split("  ") { let (code, signs) = entry.split_once(' ').unwrap(); told.insert(u8::from_str_radix(code, 16).unwrap(), signs.chars().collect::<Vec<_>>()); }
        for code in 0..0x80u8 {
            let mut want = told.get(&code).cloned().unwrap_or_else(|| vec![ch(US, code, NONE), ch(US, code, SHIFT)]);
            let has = want.len() == 4;
            want.resize(4, '\0');
            for (i, w) in want.iter().enumerate() {
                assert_eq!(sign(layout, code, i & 1 == 1, i & 2 == 2), *w, "{layout} {code:#x} {i}");
                let h = Held { shift: i & 1 == 1, third: i & 2 == 2, ..NONE };
                // Without a sign there, the keys that don't heed right Alt give what they always do, and the others nothing.
                let heeds = !matches!(code, 1 | 0x0E | 0x0F | 0x1C | 0x39 | 0x37 | 0x47..=0x53);
                assert_eq!(gives(layout, code, h), if i < 2 || has { (*w, i >= 2) } else if heeds { ('\0', false) } else { (want[i & 1], false) }, "{layout} {code:#x} {i}");
            }
        }
    }
}
/// X11 has its own tables, made by others.
#[test]
fn x11_says_the_same() {
    for (layout, args) in [(US, &["-layout", "us"][..]), (UK, &["-layout", "gb"]), (DE, &["-layout", "de", "-variant", "nodeadkeys"]), (FR, &["-layout", "fr", "-variant", "nodeadkeys"]), (ES, &["-layout", "es", "-variant", "nodeadkeys"]), (PT, &["-layout", "pt", "-variant", "nodeadkeys"]),
        (IT, &["-layout", "it"]), (SE, &["-layout", "se", "-variant", "nodeadkeys"]), (DK, &["-layout", "dk", "-variant", "nodeadkeys"]), (NO, &["-layout", "no", "-variant", "nodeadkeys"])] {
        let Ok(o) = std::process::Command::new("ckbcomp").args(args).output() else { assert!(std::env::var_os("AXIOM_NO_SKIP").is_none(), "ckbcomp is missing (package console-setup)"); return println!("SKIPPED: ckbcomp is missing") };
        let text = String::from_utf8(o.stdout).unwrap();
        let mut n = 0;
        for l in text.lines().filter(|l| l.starts_with("keycode ")) {
            let (code, signs) = l[8..].split_once('=').unwrap();
            let code: u8 = code.trim().parse().unwrap();
            // The rows with signs. It writes ' for an accent that is dead on the chart, `fr` has a sign more there with Shift, and on `us` its 0x56 is another keyboard's.
            if !matches!(code, 2..=13 | 16..=27 | 30..=41 | 43..=53 | 86) || matches!((layout, code), (DE | SE | DK, 13) | (ES, 40) | (PT, 27) | (FR, 41) | (US, 86)) { continue; }
            let of = |s: &str| char::from_u32(u32::from_str_radix(s.trim_start_matches('+').strip_prefix("U+")?, 16).ok()?);
            let two: Vec<_> = signs.split_whitespace().take(2).map(|s| of(s).unwrap_or_else(|| panic!("{l}"))).collect();
            assert_eq!(two, [sign(layout, code, false, false), sign(layout, code, true, false)], "{layout} {code:#x}");
            n += 1;
        }
        assert!(n >= 46, "{layout}: {n}");
    }
}

// ---- the rules ----
#[test]
fn everybody_can_type_what_a_repair_needs() {
    static STROKES: &[u8] = include_bytes!(concat!(env!("AXIOM_FONTS"), "/strokes.bin"));
    for (layout, name) in NAMES.iter().enumerate() {
        let layout = layout as u8;
        assert_eq!(number(name), Some(layout));
        let typed: std::collections::BTreeSet<char> = (0..=255).flat_map(|c| all().map(move |h| ch(layout, c, h))).collect();
        for c in 1..=0x7Eu8 { assert!(typed.contains(&(c as char)), "{name} can't type {c:#x}"); }
        assert!(typed.contains(&'\x7f'));
        for c in typed.iter().filter(|c| !c.is_control()) { assert!(draw::place(STROKES, *c) >= 2, "{name}: no letter for {c}"); }
    }
    for no in ["", "US", "de ", "nordic", "us\0", "deutsch", "../de"] { assert_eq!(number(no), None, "{no}"); }
}
#[test]
fn control_goes_by_the_letter_on_the_key() {
    let shifted = Held { shift: true, ..CTRL };
    // C, V, X, S and A are where they were, and Z where it is printed.
    for layout in [US, UK, DE] { for (code, c) in [(0x2E, 3), (0x2F, 22), (0x2D, 24), (0x1F, 19), (0x1E, 1)] { for h in [CTRL, shifted, Held { caps: true, ..CTRL }] { assert_eq!(ch(layout, code, h) as u32, c); } } }
    assert_eq!([(US, 0x2C), (UK, 0x2C), (DE, 0x15)].map(|(l, c)| ch(l, c, CTRL) as u32), [26; 3]);
    assert_eq!([(US, 0x15), (UK, 0x15), (DE, 0x2C)].map(|(l, c)| ch(l, c, CTRL) as u32), [25; 3]);
    // 27, 28 and 29, and 30 and 31 with Shift.
    for (layout, code, c) in [(US, 0x1A, 27), (US, 0x2B, 28), (US, 0x1B, 29), (UK, 0x1A, 27), (UK, 0x2B, 28), (UK, 0x56, 28), (UK, 0x1B, 29), (DE, 0x1A, 27), (DE, 0x2B, 28), (DE, 0x1B, 29), (DE, 0x29, 30)] { assert_eq!(ch(layout, code, CTRL) as u32, c, "{layout} {code:#x}"); }
    for (layout, code, c) in [(US, 7, 30), (UK, 7, 30), (DE, 7, 30), (US, 0x0C, 31), (UK, 0x0C, 31), (DE, 0x35, 31), (US, 3, 0)] { assert_eq!(ch(layout, code, shifted) as u32, c, "{layout} {code:#x}"); }
}
/// The comma of a French keyboard is where M is on a US one. Control with it isn't Enter.
#[test]
fn control_never_gives_a_letter_that_is_not_there() {
    assert_eq!([(FR, 0x32), (FR, 0x33), (FR, 0x28)].map(|(l, c)| ch(l, c, CTRL)), [',', ';', 'ù']);
    assert_eq!([(FR, 0x27, 13), (FR, 0x11, 26), (FR, 0x1E, 17), (FR, 0x10, 1), (FR, 0x2C, 23)].map(|(l, c, n)| (ch(l, c, CTRL) as u32, n)).map(|(a, b)| a == b), [true; 5]);
    for layout in 0..NAMES.len() as u8 { for code in (2..=13).chain(16..=27).chain(30..=41).chain(43..=53).chain([86]) { for h in [CTRL, Held { shift: true, ..CTRL }, Held { caps: true, ..CTRL }] {
        let c = ch(layout, code, h) as u8;
        if (1..=26).contains(&(ch(layout, code, h) as u32)) { assert_eq!(sign(layout, code, false, false), (c + 96) as char, "{layout} {code:#x} {h:?}"); }
    } } }
    // 28 and 29 where they are on a US keyboard, or 28 on the key with that sign; 31 with Shift beside the 0.
    for l in 3..=9 { assert_eq!([(0x2B, CTRL), (0x1B, CTRL)].map(|(c, h)| ch(l, c, h) as u32), [28, 29], "{l}"); }
    assert_eq!([(ES, 0x1A, 27), (PT, 0x1A, 27), (IT, 0x1A, 27), (SE, 0x1A, 27), (FR, 0x1A, 30), (FR, 9, 31), (NO, 0x0D, 28)].map(|(l, c, n)| (ch(l, c, CTRL) as u32) == n), [true; 7]);
}
/// What a person reads, and what the bar shows.
#[test]
fn every_layout_has_its_words() {
    assert_eq!(NAMES, ["us", "uk", "de", "fr", "es", "pt", "it", "se", "dk", "no"]);
    for (i, n) in NAMES.iter().enumerate() { assert_eq!(BAR[i], if i == 0 { String::new() } else { n.to_uppercase() }); assert!(!TITLES[i].is_empty() && TITLES.iter().filter(|t| *t == &TITLES[i]).count() == 1); }
    // These wait for a second key on other systems.
    assert_eq!([US, UK, DE, FR, ES, PT, IT, SE, DK, NO, 10, 255].map(has_dead), [false, false, true, true, true, true, false, true, true, true, false, false]);
}
#[test]
fn right_alt_is_text_or_nothing() {
    assert!(!has_third(US) && (1..=9).all(has_third) && !has_third(10));
    // Also with a Control that some remote desktops send along, and with an Alt.
    for h in all().filter(|h| h.third && !h.shift && !h.caps) { assert_eq!((gives(DE, 0x10, h), gives(DE, 9, h), gives(DE, 0x56, h), gives(UK, 5, h)), (('@', true), ('[', true), ('|', true), ('€', true)), "{h:?}"); }
    // `| ` typed quickly, and a line sent with right Alt still down.
    assert_eq!([0x39, 0x1C, 0x9C, 0x0E, 0x0F, 1, 0x4F, 0xB5].map(|c| gives(DE, c, THIRD)), [' ', '\r', '\r', '\x7f', '\t', '\x1b', '1', '/'].map(|c| (c, false)));
    assert_eq!([0x11, 0x1E, 0x2C, 2].map(|c| gives(DE, c, THIRD)), [('\0', false); 4]);
}
#[test]
fn capitals() {
    let both = Held { shift: true, ..CAPS };
    for (layout, code, small, big) in [(DE, 0x28, 'ä', 'Ä'), (DE, 0x15, 'z', 'Z'), (UK, 0x1E, 'a', 'A')] { assert_eq!([NONE, SHIFT, CAPS, both].map(|h| ch(layout, code, h)), [small, big, big, small]); }
    // Neither of these has a capital that is only its own, and digits aren't letters.
    assert_eq!([NONE, SHIFT, CAPS, both].map(|h| ch(DE, 0x0C, h)), ['ß', '?', 'ß', '?']);
    assert_eq!([NONE, SHIFT, CAPS, both].map(|h| ch(DE, 2, h)), ['1', '!', '1', '!']);
    let third = |h: Held| Held { third: true, ..h };
    assert_eq!([NONE, SHIFT, CAPS, both].map(|h| ch(UK, 0x12, third(h))), ['é', 'É', 'É', 'é']);
    assert_eq!([NONE, SHIFT, CAPS, both].map(|h| ch(DE, 0x32, third(h))), ['µ'; 4]);
    assert_eq!([NONE, SHIFT, CAPS, both].map(|h| ch(DE, 0x0C, third(h))), ['\\', 'ẞ', '\\', 'ẞ']);
    // The one keyboard with a sign of its own there, and a key where the small letter's capital is on no key.
    assert_eq!([NONE, SHIFT, CAPS, both].map(|h| ch(IT, 0x1A, third(h))), ['[', '{', '[', '{']);
    assert_eq!([NONE, SHIFT, CAPS, both].map(|h| ch(FR, 3, h)), ['é', '2', 'é', '2']);
    assert_eq!([NONE, SHIFT, CAPS, both].map(|h| ch(DK, 0x28, h)), ['ø', 'Ø', 'Ø', 'ø']);
}
const SOUTH: [(u8, u8); 10] = [(0x0C, 0xDB), (0x0D, 0xDD), (0x1A, 0xBA), (0x1B, 0xBB), (0x27, 0xC0), (0x28, 0xDE), (0x29, 0xDC), (0x2B, 0xBF), (0x35, 0xBD), (0x56, 0xE2)];
const NORTH: [(u8, u8); 10] = [(0x0C, 0xBB), (0x0D, 0xDB), (0x1A, 0xDD), (0x1B, 0xBA), (0x27, 0xC0), (0x28, 0xDE), (0x29, 0xDC), (0x2B, 0xBF), (0x35, 0xBD), (0x56, 0xE2)];
#[test]
fn windows_numbers_come_from_the_key() {
    for (layout, list) in [(UK, &[(0x0C, 0xBD), (0x0D, 0xBB), (0x1A, 0xDB), (0x1B, 0xDD), (0x27, 0xBA), (0x28, 0xC0), (0x29, 0xDF), (0x2B, 0xDE), (0x33, 0xBC), (0x34, 0xBE), (0x35, 0xBF), (0x56, 0xDC), (0x15, 0x59), (0x2C, 0x5A)][..]),
        (DE, &[(0x0C, 0xDB), (0x0D, 0xDD), (0x1A, 0xBA), (0x1B, 0xBB), (0x27, 0xC0), (0x28, 0xDE), (0x29, 0xDC), (0x2B, 0xBF), (0x33, 0xBC), (0x34, 0xBE), (0x35, 0xBD), (0x56, 0xE2), (0x15, 0x5A), (0x2C, 0x59), (0x10, 0x51), (0x08, 0x37)]),
        (FR, &[(0x0C, 0xDB), (0x0D, 0xBB), (0x10, 0x41), (0x11, 0x5A), (0x1A, 0xDD), (0x1B, 0xBA), (0x1E, 0x51), (0x27, 0x4D), (0x28, 0xC0), (0x29, 0xDE), (0x2B, 0xDC), (0x2C, 0x57), (0x32, 0xBC), (0x33, 0xBE), (0x34, 0xBF), (0x35, 0xDF), (0x56, 0xE2), (0x03, 0x32)]),
        (ES, &SOUTH), (IT, &SOUTH), (PT, &[(0x0C, 0xDB), (0x0D, 0xDD), (0x1A, 0xBB), (0x1B, 0xBA), (0x27, 0xC0), (0x28, 0xDE), (0x29, 0xDC), (0x2B, 0xBF), (0x35, 0xBD), (0x56, 0xE2)]), (SE, &NORTH), (DK, &NORTH), (NO, &NORTH)] {
        for (code, vk) in list { assert_eq!(windows(layout, *code), *vk, "{layout} {code:#x}"); }
        // Every key on it has one, and no two have the same.
        let mut seen = std::collections::BTreeMap::new();
        for code in (2..=13).chain(16..=27).chain(30..=41).chain(43..=53).chain([86]) { let vk = windows(layout, code); assert!(vk != 0 && seen.insert(vk, code).is_none(), "{layout} {code:#x} {vk:#x}"); }
    }
}
/// Numbers of keys and layouts come from outside: nothing may stop at one that doesn't exist.
#[test]
fn numbers_that_are_nothing_do_no_harm() {
    for layout in 0..=255 { for code in 0..=255 {
        for h in all() { let (c, text) = gives(layout, code, h); assert!(!text || h.third && !c.is_control()); if layout as usize >= NAMES.len() { assert_eq!((c, text), gives(US, code, h)); } }
        let _ = (windows(layout, code), has_third(layout), sign(layout, code, true, true), has_dead(layout));
    } }
}
