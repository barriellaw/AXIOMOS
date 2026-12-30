//! What Windows programs do with font files: adding and removing them, letters by their numbers, outlines. And text whose letters stand where the program says.
//! `docs/specs/30-text.md` says what is answered, and what isn't.
use super::*;
use fonts::{Font, copy, of, units_a, units_w};
use userland::{text::Which, truetype::Ink, typefaces::{self, File, How}};

const NO: u32 = u32::MAX;
/// A path as a program gives it. One with `|` names two files for one PostScript font.
fn single(p: std::io::Result<String>) -> Option<String> { named(p, None, |p| (!p.is_empty() && !p.contains('|')).then_some(p)) }
// By its whole path: the program may be in another folder later.
fn add(p: std::io::Result<String>, flags: u32) -> i32 { single(p).map_or(0, |p| typefaces::add(&absolute(&p), flags) as i32) }
fn remove(p: std::io::Result<String>, flags: u32) -> i32 { single(p).is_some_and(|p| typefaces::remove(&How::Path(absolute(&p), flags))) as i32 }

/// The number of a letter as programs know it. AXIOM's own lettering has none, so there it is what the letter itself is in UTF-16.
fn number(f: &Font, c: char) -> usize { match &f.file { Some(f) => f.number(c), None => if (c as u32) < 0x10000 && text::has(c) { c as usize } else { 0 } } }
fn numbered(f: &Font, n: usize) -> Which { if f.file.is_some() { Which::Number(n) } else { Which::Char(char::from_u32(n as u32).filter(|c| *c != '\0').unwrap_or('\u{ffff}')) } }
/// Two units that make one letter have no number, as in Windows.
unsafe fn numbers(d: H, t: Option<Vec<(char, usize)>>, to: *mut u16, flags: u32) -> u32 {
    let Some(t) = t else { return NO };
    let (f, mut n) = (of(d), 0);
    for (c, units) in t { for i in 0..units { let g = if units == 1 { number(&f, c) } else { 0 }; if !to.is_null() { unsafe { to.add(n).write_unaligned(if g == 0 && flags & 1 != 0 { 0xFFFF } else { g as u16 }) }; } n += 1; } }
    n as u32
}
/// All letters a font has below 65536, in runs: the first, and how many.
fn runs(f: &Font) -> Vec<(u16, u16)> {
    let mut v: Vec<(u16, u16)> = vec![];
    for c in (0x20..0xFFFF).filter_map(char::from_u32).filter(|c| number(f, *c) != 0) {
        let c = c as u16;
        match v.last_mut() { Some((a, n)) if *a as u32 + *n as u32 == c as u32 => *n += 1, _ => v.push((c, 1)) }
    }
    v
}

/// A letter's ink alone, without anything empty around it. Where the file lacks the letter it is that of AXIOM's own, which is what gets drawn. None: its outline makes no sense.
fn inked(f: &Font, file: &File, which: Which) -> Option<Ink> {
    let h = f.line();
    let i = match text::source(Some(file), which) {
        Ok((_, g)) => file.about.draw(file.data(), g, &file.size(f.look.letters, f.look.wide, f.look.bold, f.look.slanted), [2 * h, 5 * h, 2 * h, 2 * h])?,
        Err(_) => { let l = f.letter(which); Ink { left: l.left, up: f.base() - l.top, w: l.w, h: l.dots.len() as i32 / l.w.max(1), dots: l.dots.to_vec() } }
    };
    let w = i.w.max(1) as usize;
    let on = |x: usize, y: usize| i.dots[y * w + x] != 0;
    let rows: Vec<usize> = (0..i.h as usize).filter(|y| (0..w).any(|x| on(x, *y))).collect();
    let columns: Vec<usize> = (0..i.w as usize).filter(|x| rows.iter().any(|y| on(*x, *y))).collect();
    let (Some(x0), Some(x1), Some(y0), Some(y1)) = (columns.first(), columns.last(), rows.first(), rows.last()) else { return Some(Ink::default()) };
    Some(Ink { left: i.left - *x0 as i32, up: i.up - *y0 as i32, w: (x1 + 1 - x0) as i32, h: (y1 + 1 - y0) as i32, dots: (*y0..=*y1).flat_map(|y| i.dots[y * w + x0..=y * w + x1].iter().copied()).collect() })
}
/// What is free before the ink, the ink, and what is free after it.
fn parts(f: &Font, file: &File, which: Which) -> [i32; 3] {
    let i = inked(f, file, which).unwrap_or_default();
    let all = f.room(which);
    if i.w == 0 { [0, 1, all - 1] } else { [-i.left, i.w, all + i.left - i.w] }
}
unsafe fn abc(d: H, a: u32, z: u32, to: *mut [i32; 3], long: bool) -> i32 {
    let f = of(d);
    let Some(file) = &f.file else { return 0 };
    if z < a || z > if long { 0xFFFF } else { 0xFF } || to.is_null() { return 0; }
    for c in a..=z { let which = Which::Char(if !long && c > 127 { '\u{fffd}' } else { char::from_u32(c).unwrap_or('\u{fffd}') }); unsafe { to.add((c - a) as usize).write_unaligned(parts(&f, file, which)) }; }
    1
}

/// Windows' OUTLINETEXTMETRIC. In the form with single bytes everything behind the first part lies 4 bytes earlier, but not the four places of the names.
unsafe fn outline(d: H, room: u32, to: usize, long: bool) -> u32 {
    let f = of(d);
    let Some(file) = &f.file else { return 0 };
    let a = &file.about;
    let unit = a.unit as i32;
    let mut v = vec![0u8; 4];
    v.extend(f.metrics(long));
    let begin = v.len();
    // A byte that says nothing, then what kind of letters they are.
    v.push(0);
    for i in 0..5 { v.extend((a.of_os2(32 + i * 2) as u16).to_be_bytes()); }
    v.resize(begin + 12, 0);
    let (x, y) = (|n: i64| f.across(n), |n: i64| f.up(n));
    let angle = if f.look.slanted { -113 } else { a.of_post(4) as i32 * 10 };
    let high = |at: usize, part: i64| if a.of_os2(at) > 0 { y(a.of_os2(at)) } else { y(a.unit * part / 10) };
    let (over, under, gap) = if a.of_os2(68) != 0 { (y(a.of_os2(68)), y(a.of_os2(70)), y(a.of_os2(72))) } else { (y(a.of_hhea(4)), y(a.of_hhea(6)), y(a.of_hhea(8))) };
    let numbers = [
        a.of_os2(62) as u16 as i32, a.of_os2(8) as u16 as i32, a.of_hhea(18) as i32, a.of_hhea(20) as i32, angle, unit, over, under, gap.max(0), high(88, 7), high(86, 5),
        x(a.of_head(36)), y(a.of_head(42)), x(a.of_head(40)), y(a.of_head(38)), y(a.of_hhea(4)), y(a.of_hhea(6)), y(a.of_hhea(8)).max(0), a.of_head(46) as i32,
        x(a.of_os2(10)), y(a.of_os2(12)), x(a.of_os2(14)), y(a.of_os2(16)), x(a.of_os2(18)), y(a.of_os2(20)), x(a.of_os2(22)), y(a.of_os2(24)),
        y(a.of_os2(26)), y(a.of_os2(28)), y(a.of_post(10)), y(a.of_post(8)),
    ];
    v.extend(numbers.iter().flat_map(|n| n.to_le_bytes()));
    v.resize(200, 0);
    // Where the names begin, counted from here.
    let mut at = 232;
    let mut names = vec![];
    for n in [&a.family, &a.family, &a.style, &a.full] {
        v.extend((at as u64).to_le_bytes());
        let b: Vec<u8> = if long { n.encode_utf16().chain([0]).flat_map(u16::to_le_bytes).collect() } else { n.bytes().chain([0]).collect() };
        at += b.len();
        names.extend(b);
    }
    v.extend(names);
    // Whoever has no room for the names, such as a program that asks for the numbers alone, gets what fits and no places of names.
    let size = if to == 0 { v.len() } else { v.len().min(room as usize) };
    if size < v.len() { v[200..232].fill(0); }
    v[..4].copy_from_slice(&(size as u32).to_le_bytes());
    if to != 0 { unsafe { copy(&v[..size], to) }; }
    size as u32
}
/// `to`: null asks for the size. `turn`: four numbers in 1/65536, which have to be there; only letters that aren't turned are drawn.
unsafe fn glyph(d: H, c: u32, how: u32, metrics: *mut [i32; 5], room: u32, to: usize, turn: *const [i32; 4]) -> u32 {
    let f = of(d);
    let Some(file) = &f.file else { return NO };
    if metrics.is_null() || turn.is_null() || unsafe { turn.read_unaligned() } != [65536, 0, 0, 65536] { return NO; }
    let which = if how & 0x80 != 0 { Which::Number((c & 0xFFFF) as usize) } else { Which::Char(char::from_u32(c & 0xFFFF).unwrap_or('\u{fffd}')) };
    let levels = match how & !0x180 { 0 | 1 => 1, 4 => 4, 5 => 16, 6 => 64, _ => return NO };
    let Some(i) = inked(&f, file, which) else { return NO };
    // The two last ones are how far to go on, in 16 bits each.
    unsafe { metrics.write_unaligned([i.w.max(1), i.h.max(1), -i.left, i.up, f.room(which) & 0xFFFF]) };
    if how & !0x180 == 0 { return 0; }
    let (w, bits) = (i.w as usize, levels == 1);
    let row = if bits { w.div_ceil(32) * 4 } else { w.next_multiple_of(4) };
    let mut v = vec![0u8; row * i.h as usize];
    for (k, d) in i.dots.iter().enumerate() {
        let (x, y) = (k % w, k / w);
        if bits { if *d >= 128 { v[y * row + x / 8] |= 0x80 >> (x % 8); } } else { v[y * row + x] = ((*d as u32 * levels + 127) / 255) as u8; }
    }
    if to == 0 || room == 0 { return v.len() as u32; }
    if (room as usize) < v.len() { return NO; }
    unsafe { copy(&v, to) };
    v.len() as u32
}
unsafe fn data(d: H, tag: u32, from: u32, to: usize, n: u32) -> u32 {
    let f = of(d);
    let Some(b) = f.file.as_ref().and_then(|f| f.about.part(f.data(), (tag != 0).then_some(tag.to_le_bytes()))).and_then(|b| b.get(from as usize..)).filter(|b| !b.is_empty()) else { return NO };
    if to == 0 || n == 0 { return b.len() as u32; }
    let k = b.len().min(n as usize);
    unsafe { copy(&b[..k], to) };
    k as u32
}
/// `rooms`: how far to go on after each unit, or null. With 0x2000 every second number goes upwards, which isn't done.
unsafe fn placed(d: H, x: i32, y: i32, how: u32, r: *const [i32; 4], t: Option<Vec<(Which, usize)>>, rooms: *const i32) -> i32 {
    let Some(t) = t else { return 0 };
    let r = if r.is_null() { None } else { Some(unsafe { r.read_unaligned() }) };
    let mut at = 0;
    let letters: Vec<(Which, Option<i32>)> = t.into_iter().map(|(c, units)| {
        let room = (!rooms.is_null()).then(|| (at..at + units).fold(0i32, |n, i| n.saturating_add(unsafe { rooms.add(if how & 0x2000 != 0 { i * 2 } else { i }).read_unaligned() })));
        at += units;
        (c, room)
    }).collect();
    if let (Some(r), true) = (r, how & 2 != 0) { draw(&mut st(), d, |a, d, _| a.fill(r[0], r[1], r[2], r[3], swap(d.back))); }
    if letters.is_empty() { return 1; }
    text_at(d, x, y, &letters, r.filter(|_| how & 4 != 0))
}
unsafe fn by_number(d: H, t: W, n: u32) -> Option<Vec<(Which, usize)>> { let f = of(d); if t.is_null() && n > 0 { return None; } Some((0..n as usize).map(|i| (numbered(&f, unsafe { t.add(i).read_unaligned() } as usize), 1)).collect()) }
fn by_letter(t: Option<Vec<(char, usize)>>) -> Option<Vec<(Which, usize)>> { t.map(|t| t.into_iter().map(|(c, n)| (Which::Char(c), n)).collect()) }

api! {
    AddFontResourceW(p: W) -> i32 { add(wpath(p), 0) }
    AddFontResourceA(p: A) -> i32 { add(apath(p), 0) }
    AddFontResourceExW(p: W, f: u32, r: usize) -> i32 { add(wpath(p), f) }
    AddFontResourceExA(p: A, f: u32, r: usize) -> i32 { add(apath(p), f) }
    RemoveFontResourceW(p: W) -> i32 { remove(wpath(p), 0) }
    RemoveFontResourceA(p: A) -> i32 { remove(apath(p), 0) }
    RemoveFontResourceExW(p: W, f: u32, r: usize) -> i32 { remove(wpath(p), f) }
    RemoveFontResourceExA(p: A, f: u32, r: usize) -> i32 { remove(apath(p), f) }
    AddFontMemResourceEx(p: usize, n: u32, r: usize, count: *mut u32) -> H {
        if p == 0 || n == 0 { return 0; }
        let h = st().id();
        let k = typefaces::add_bytes(std::slice::from_raw_parts(p as *const u8, n as usize), h);
        give(count, k as u32);
        if k == 0 { 0 } else { h }
    }
    RemoveFontMemResourceEx(h: H) -> i32 { typefaces::remove(&How::Memory(h)) as i32 }
    GetGlyphIndicesW(d: H, t: W, n: i32, to: *mut u16, f: u32) -> u32 { numbers(d, units_w(t, n), to, f) }
    GetGlyphIndicesA(d: H, t: A, n: i32, to: *mut u16, f: u32) -> u32 { numbers(d, units_a(t, n), to, f) }
    GetCharABCWidthsW(d: H, a: u32, z: u32, to: *mut [i32; 3]) -> i32 { abc(d, a, z, to, true) }
    GetCharABCWidthsA(d: H, a: u32, z: u32, to: *mut [i32; 3]) -> i32 { abc(d, a, z, to, false) }
    GetOutlineTextMetricsW(d: H, n: u32, to: usize) -> u32 { outline(d, n, to, true) }
    GetOutlineTextMetricsA(d: H, n: u32, to: usize) -> u32 { outline(d, n, to, false) }
    GetGlyphOutlineW(d: H, c: u32, how: u32, m: *mut [i32; 5], n: u32, to: usize, turn: *const [i32; 4]) -> u32 { glyph(d, c, how, m, n, to, turn) }
    GetGlyphOutlineA(d: H, c: u32, how: u32, m: *mut [i32; 5], n: u32, to: usize, turn: *const [i32; 4]) -> u32 { glyph(d, if how & 0x80 == 0 && c > 127 { 0xFFFD } else { c }, how, m, n, to, turn) }
    GetFontData(d: H, tag: u32, from: u32, to: usize, n: u32) -> u32 { data(d, tag, from, to, n) }
    GetKerningPairsW(d: H, n: u32, to: usize) -> u32 { 0 }
    GetKerningPairsA(d: H, n: u32, to: usize) -> u32 { 0 }
    GetFontUnicodeRanges(d: H, to: usize) -> u32 {
        let v = runs(&of(d));
        let size = 16 + 4 * v.len() as u32;
        if to != 0 { copy(&[size, 0, v.iter().map(|r| r.1 as u32).sum(), v.len() as u32].into_iter().chain(v.iter().map(|r| r.0 as u32 | (r.1 as u32) << 16)).flat_map(u32::to_le_bytes).collect::<Vec<_>>(), to); }
        size
    }
    ExtTextOutW(d: H, x: i32, y: i32, f: u32, r: *const [i32; 4], t: W, n: u32, g: *const i32) -> i32 { placed(d, x, y, f, r, if f & 0x10 != 0 { by_number(d, t, n) } else { by_letter(units_w(t, n as i32)) }, g) }
    ExtTextOutA(d: H, x: i32, y: i32, f: u32, r: *const [i32; 4], t: A, n: u32, g: *const i32) -> i32 { placed(d, x, y, f, r, if f & 0x10 != 0 { by_number(d, t as W, n) } else { by_letter(units_a(t, n as i32)) }, g) }
}
fn more() -> Vec<(&'static str, usize)> { vec![] }
