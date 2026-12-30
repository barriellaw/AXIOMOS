//! Reads TrueType files, for programs: which letters are in one, how wide they are, and their outlines as dots.
//!
//! A font file is a stranger's bytes. Nothing in here panics, loops for ever or takes much memory, whatever it says: every place is
//! checked against the file's end when something is read there, and a letter has a budget. Never compiled into the kernel.
//! Imports nothing else of AXIOM's. Whole numbers only. `docs/specs/30-text.md` says what is believed, and why.
use alloc::{string::String, vec, vec::Vec};

/// Lengths of what is drawn are in 1/4096 dot.
const ONE: i64 = 4096;
const POINTS: usize = 8192;
const OUTLINES: usize = 512;
const PARTS: usize = 256;
const LEVELS: usize = 8;
/// How far from a letter's place its outline may go, in 1/4096 dot. Products of two such numbers must fit.
const FAR: i64 = 1 << 26;

fn u8_at(b: &[u8], i: usize) -> Option<usize> { b.get(i).map(|v| *v as usize) }
fn u16_at(b: &[u8], i: usize) -> Option<usize> { Some(u16::from_be_bytes(b.get(i..i.checked_add(2)?)?.try_into().ok()?) as usize) }
fn i16_at(b: &[u8], i: usize) -> Option<i64> { u16_at(b, i).map(|v| v as u16 as i16 as i64) }
fn u32_at(b: &[u8], i: usize) -> Option<usize> { Some(u32::from_be_bytes(b.get(i..i.checked_add(4)?)?.try_into().ok()?) as usize) }

const NEEDED: [&[u8; 4]; 10] = [b"head", b"hhea", b"maxp", b"hmtx", b"loca", b"glyf", b"cmap", b"name", b"OS/2", b"post"];
const HMTX: usize = 3; const LOCA: usize = 4; const GLYF: usize = 5; const CMAP: usize = 6;

/// What a file says about one of its fonts. `head`, `hhea`, `os2` and `post` are the beginnings of those tables; what isn't there counts as 0.
#[derive(Clone, PartialEq, Debug)]
pub struct About {
    start: usize, tables: [(usize, usize); 10],
    /// Where in `cmap` the letters are listed, whether in 32 bits, and whether it is a font of symbols.
    map: usize, long_map: bool, pub symbols: bool,
    long_places: bool, pub count: usize, wide: usize,
    /// How many units the letters' height has.
    pub unit: i64,
    pub weight: i32, pub slanted: bool, pub fixed: bool,
    /// The names as they are shown: the family's, the style's, the full one. And, in small letters and at most 31 units long, those by which it is found.
    pub family: String, pub style: String, pub full: String, pub families: Vec<String>, pub fulls: Vec<String>,
    head: Vec<u8>, hhea: Vec<u8>, os2: Vec<u8>, post: Vec<u8>,
}
/// Gives some of a file's bytes, all that were asked for or none.
pub type Read<'a> = &'a dyn Fn(usize, usize) -> Option<Vec<u8>>;
type No = &'static str;

/// How a name is compared: small letters, and no more than has room in what a Windows program hands over.
pub fn key(name: &str) -> String {
    let mut units = 0;
    name.chars().take_while(|c| { units += c.len_utf16(); units <= 31 }).collect::<String>().to_lowercase()
}
/// How many fonts a file has.
pub fn fonts(read: Read) -> Result<usize, No> {
    let b = read(0, 12).ok_or("it is too short")?;
    match &b[..4] {
        b"ttcf" => u32_at(&b, 8).filter(|n| (1..=64).contains(n)).ok_or("it says that it holds no fonts, or too many"),
        [0, 1, 0, 0] | b"true" => Ok(1),
        b"OTTO" => Err("its letters are PostScript outlines, which AXIOM can't read yet"),
        _ => Err("it isn't a TrueType font"),
    }
}
/// What a file of `size` bytes says about its font number `n`. Reads little of it, and no outlines.
pub fn describe(read: Read, size: usize, n: usize) -> Result<About, No> {
    const SHORT: No = "it is damaged: something lies outside of the file";
    if n >= fonts(read)? { return Err(SHORT); }
    let at = if read(0, 4).ok_or(SHORT)? == b"ttcf" { u32_at(&read(12 + n * 4, 4).ok_or(SHORT)?, 0).ok_or(SHORT)? } else { 0 };
    let b = read(at, 12).ok_or(SHORT)?;
    if b[..4] == *b"OTTO" { return Err("its letters are PostScript outlines, which AXIOM can't read yet"); }
    if !matches!(&b[..4], [0, 1, 0, 0] | b"true") { return Err("it isn't a TrueType font"); }
    let count = u16_at(&b, 4).filter(|n| (1..=128).contains(n)).ok_or("it says that it has no parts, or too many")?;
    let list = read(at + 12, count * 16).ok_or(SHORT)?;
    let mut tables = [(0, 0); 10];
    for r in list.as_chunks::<16>().0 {
        let Some(i) = NEEDED.iter().position(|t| **t == r[..4]) else { continue };
        let (from, len) = (u32_at(r, 8).ok_or(SHORT)?, u32_at(r, 12).ok_or(SHORT)?);
        if from.checked_add(len).is_none_or(|e| e > size) { return Err(SHORT); }
        tables[i] = (from, len);
    }
    if tables[..8].iter().any(|t| t.1 == 0) { return Err("a part that every font needs is missing"); }
    let begin = |i: usize, most: usize| -> Result<Vec<u8>, No> { let (from, len) = tables[i]; if len == 0 { Ok(vec![]) } else { read(from, len.min(most)).ok_or(SHORT) } };
    let (head, hhea, maxp, os2, post) = (begin(0, 54)?, begin(1, 36)?, begin(2, 6)?, begin(8, 96)?, begin(9, 16)?);
    let unit = i16_at(&head, 18).filter(|u| (16..=16384).contains(u)).ok_or("the size of its letters makes no sense")?;
    let long_places = match i16_at(&head, 50) { Some(0) => false, Some(1) => true, _ => return Err(SHORT) };
    let count = u16_at(&maxp, 4).filter(|n| *n > 0).ok_or("it has no letters")?;
    let wide = u16_at(&hhea, 34).filter(|n| *n > 0).ok_or("it doesn't say how wide its letters are")?.min(count);
    let (map, long_map, symbols) = letters(&|a, n| if a.checked_add(n)? > tables[CMAP].1 { None } else { read(tables[CMAP].0 + a, n) }).ok_or("its list of letters is missing, or of a kind that AXIOM can't read")?;
    let (style, bits) = (u16_at(&head, 44).unwrap_or(0), u16_at(&os2, 62).unwrap_or(0));
    let weight = match u16_at(&os2, 4) { Some(w @ 1..=9) => w * 100, Some(w @ 10..) => w.min(1000), _ => if style & 1 != 0 { 700 } else { 400 } } as i32;
    let mut a = About {
        start: at, tables, map, long_map, symbols, long_places, count, wide, unit, weight, slanted: style & 2 != 0 || bits & 0x201 != 0, fixed: u32_at(&post, 12).unwrap_or(0) != 0,
        family: String::new(), style: String::new(), full: String::new(), families: vec![], fulls: vec![], head, hhea, os2, post,
    };
    names(&begin(7, 64 << 10)?, &mut a);
    if a.family.is_empty() { return Err("it has no name"); }
    Ok(a)
}
/// Which of the lists of letters to go by.
fn letters(read: Read) -> Option<(usize, bool, bool)> {
    let n = u16_at(&read(0, 4)?, 2)?.min(64);
    let list = read(4, n * 8)?;
    let mut best: Option<(usize, (usize, bool, bool))> = None;
    for r in list.as_chunks::<8>().0 {
        let (who, kind, at) = (u16_at(r, 0)?, u16_at(r, 2)?, u32_at(r, 4)?);
        let Some(format) = read(at, 2).and_then(|b| u16_at(&b, 0)) else { continue };
        let rank = match (who, kind, format) { (3, 10, 12) => 0, (0, 4 | 6, 12) => 1, (3, 1, 4) => 2, (0, 0..=4, 4) => 3, (3, 0, 4) => 4, _ => continue };
        if best.is_none_or(|b| rank < b.0) { best = Some((rank, (at, format == 12, rank == 4))); }
    }
    best.map(|b| b.1)
}
/// Takes the names out of the table for them. English ones are shown, if there are any.
fn names(t: &[u8], a: &mut About) {
    let (n, texts) = (u16_at(t, 2).unwrap_or(0).min(t.len() / 12), u16_at(t, 4).unwrap_or(0));
    let mut shown = [0; 3];
    for i in 0..n {
        let f = |k: usize| u16_at(t, 6 + i * 12 + k * 2).unwrap_or(0);
        let (who, language, what, len, at) = (f(0), f(2), f(3), f(4).min(256), f(5));
        let Some(to) = [1, 2, 4].iter().position(|w| *w == what) else { continue };
        let Some(b) = t.get(texts + at..texts + at + len) else { continue };
        let text: String = match who {
            0 | 3 => char::decode_utf16(b.as_chunks::<2>().0.iter().map(|c| u16::from_be_bytes(*c))).map(|c| c.unwrap_or('\u{fffd}')).collect(),
            1 if b.is_ascii() => b.iter().map(|c| *c as char).collect(),
            _ => continue,
        };
        // Nothing that could be taken for the end of a name, or for another line.
        let text: String = text.chars().filter(|c| !c.is_control()).collect();
        if text.trim().is_empty() { continue; }
        let rank = match (who, language) { (3, 0x409) => 4, (3, _) => 3, (0, _) => 2, _ => 1 };
        let (list, show) = match to { 0 => (Some(&mut a.families), &mut a.family), 1 => (None, &mut a.style), _ => (Some(&mut a.fulls), &mut a.full) };
        if let Some(l) = list { let k = key(&text); if l.len() < 32 && !l.contains(&k) { l.push(k); } }
        if rank > shown[to] { (*show, shown[to]) = (text, rank); }
    }
}

/// How large letters are drawn: how many 1/64 dots their height has upwards and across, whether they are made to lean, and how many dots wider they are made.
#[derive(Clone, Copy)]
pub struct Size { pub up: i64, pub across: i64, pub lean: bool, pub bold: i32 }
/// A letter's picture: `w` dots in each row. The first `left` of them lie before the letter's place, and its first row lies `up` rows above the baseline.
#[derive(Default)]
pub struct Ink { pub left: i32, pub up: i32, pub w: i32, pub h: i32, pub dots: Vec<u8> }

impl About {
    fn table<'a>(&self, data: &'a [u8], i: usize) -> &'a [u8] { let (at, n) = self.tables[i]; data.get(at..at + n).unwrap_or(&[]) }
    /// Numbers of the tables that say something about the font as a whole.
    pub fn of_head(&self, at: usize) -> i64 { i16_at(&self.head, at).unwrap_or(0) }
    pub fn of_hhea(&self, at: usize) -> i64 { i16_at(&self.hhea, at).unwrap_or(0) }
    pub fn of_os2(&self, at: usize) -> i64 { i16_at(&self.os2, at).unwrap_or(0) }
    pub fn of_post(&self, at: usize) -> i64 { i16_at(&self.post, at).unwrap_or(0) }
    /// How far letters reach above the baseline and below it, as Windows sees it, in units.
    pub fn reach(&self) -> (i64, i64) {
        // Some fonts write the second with a sign, though it has none.
        let (a, d) = (self.of_os2(74) as u16 as i64, self.of_os2(76).abs());
        if a + d > 0 { return (a, d); }
        let (a, d) = (self.of_hhea(4).max(0), (-self.of_hhea(6)).max(0));
        if a + d > 0 { (a, d) } else { (self.unit - self.unit / 4, self.unit / 4) }
    }
    /// Some whole table, by its name, or the whole file.
    pub fn part<'a>(&self, data: &'a [u8], tag: Option<[u8; 4]>) -> Option<&'a [u8]> {
        // One font of several goes from its own list of tables to the file's end; `ttcf` is all of such a file.
        let Some(tag) = tag else { return data.get(self.start..) };
        if tag == *b"ttcf" { return data.starts_with(b"ttcf").then_some(data); }
        let n = u16_at(data, self.start + 4)?.min(128);
        let r = data.get(self.start + 12..)?.as_chunks::<16>().0.iter().take(n).find(|r| r[..4] == tag)?;
        let from = u32_at(r, 8)?;
        data.get(from..from.checked_add(u32_at(r, 12)?)?)
    }
    /// The number of a letter in the file. 0: it isn't there.
    pub fn number(&self, data: &[u8], c: char) -> usize {
        let c = c as usize;
        let mut g = self.look_up(data, c).unwrap_or(0);
        if g == 0 && self.symbols && c < 256 { g = self.look_up(data, 0xF000 + c).unwrap_or(0); }
        if g < self.count { g } else { 0 }
    }
    fn look_up(&self, data: &[u8], c: usize) -> Option<usize> {
        let t = self.table(data, CMAP).get(self.map..)?;
        if self.long_map {
            let list = t.get(16..)?.as_chunks::<12>().0;
            let list = &list[..u32_at(t, 12)?.min(list.len())];
            let r = list.get(list.partition_point(|r| u32_at(r, 4).is_some_and(|end| end < c)))?;
            return c.checked_sub(u32_at(r, 0)?).map(|i| i + u32_at(r, 8).unwrap_or(0));
        }
        if c > 0xFFFF { return None; }
        let n = u16_at(t, 6)? / 2;
        let ends = t.get(14..14 + n * 2)?.as_chunks::<2>().0;
        let i = ends.partition_point(|e| (u16::from_be_bytes(*e) as usize) < c);
        if i >= n { return None; }
        let at = |k: usize| 16 + (k * n + i) * 2;
        let (start, delta, skip) = (u16_at(t, at(1))?, u16_at(t, at(2))?, u16_at(t, at(3))?);
        let i = c.checked_sub(start)?;
        let g = if skip == 0 { c } else { match u16_at(t, at(3) + skip + i * 2)? { 0 => return None, g => g } };
        Some((g + delta) & 0xFFFF)
    }
    /// How far to go on after a letter, and where its ink begins, in units.
    pub fn room(&self, data: &[u8], g: usize) -> (i64, i64) {
        let t = self.table(data, HMTX);
        let (last, g) = (self.wide - 1, g.min(self.count));
        (u16_at(t, g.min(last) * 4).unwrap_or(0) as i64, if g <= last { i16_at(t, g * 4 + 2) } else { i16_at(t, self.wide * 4 + (g - self.wide) * 2) }.unwrap_or(0))
    }
    /// The letter's own bytes. Empty: nothing to draw, such as a space.
    fn glyph<'a>(&self, data: &'a [u8], g: usize) -> Option<&'a [u8]> {
        if g >= self.count { return None; }
        let t = self.table(data, LOCA);
        let at = |i: usize| if self.long_places { u32_at(t, i * 4) } else { u16_at(t, i * 2).map(|v| v * 2) };
        self.table(data, GLYF).get(at(g)?..at(g + 1)?)
    }
    /// Draws a letter, as far as it lies in `frame`: how many dots there are before its place, after it, above the baseline and below it.
    pub fn draw(&self, data: &[u8], g: usize, s: &Size, frame: [i32; 4]) -> Option<Ink> {
        let first = self.glyph(data, g)?;
        if first.is_empty() { return Some(Ink::default()); }
        let mut lines = Walk { about: self, data, points: 0, outlines: 0, parts: 0 }.outlines(g, 0)?;
        // The ink begins where the table for that says, not where the outline does.
        let shift = (self.room(data, g).1 - i16_at(first, 2)?) * 64;
        for p in lines.iter_mut().flatten() {
            let y = p.1 * s.up / self.unit;
            let x = (p.0 + shift) * s.across / self.unit + if s.lean { y / 5 } else { 0 };
            if x.abs() > FAR || y.abs() > FAR { return None; }
            (p.0, p.1) = (x, y);
        }
        let all = || lines.iter().flatten();
        let Some(x0) = all().map(|p| p.0).min() else { return Some(Ink::default()) };
        let (x1, y0, y1) = (all().map(|p| p.0).max()?, all().map(|p| p.1).min()?, all().map(|p| p.1).max()?);
        let (floor, ceil) = (|v: i64| v.div_euclid(ONE) as i32, |v: i64| (v + ONE - 1).div_euclid(ONE) as i32);
        let [before, after, above, below] = frame.map(|v| v.clamp(0, 4096));
        let (left, right) = (floor(x0).clamp(-before, after), (ceil(x1).saturating_add(s.bold)).clamp(-before, after));
        let (up, down) = (ceil(y1).clamp(-below, above), floor(y0).clamp(-below, above));
        let (w, h) = ((right - left).max(0), (up - down).max(0));
        if w == 0 || h == 0 { return Some(Ink::default()); }
        let mut c = Cover::new(w, h);
        for l in &lines { trace(l, &mut |a, z| { let to = |p: (i64, i64)| (p.0 - left as i64 * ONE, up as i64 * ONE - p.1); c.line(to(a), to(z)); }); }
        let mut dots = c.dots();
        if s.bold > 0 { for row in dots.chunks_mut(w as usize) { widen(row, s.bold as usize); } }
        Some(Ink { left: -left, up, w, h, dots })
    }
}

type Outline = Vec<(i64, i64, bool)>;
/// Reads one letter with all its parts. Lengths are in 1/64 unit.
struct Walk<'a> { about: &'a About, data: &'a [u8], points: usize, outlines: usize, parts: usize }
impl Walk<'_> {
    fn outlines(&mut self, g: usize, level: usize) -> Option<Vec<Outline>> {
        self.parts += 1;
        if self.parts > PARTS || level >= LEVELS { return None; }
        let b = self.about.glyph(self.data, g)?;
        if b.is_empty() { return Some(vec![]); }
        let n = i16_at(b, 0)?;
        if n < 0 { return self.joined(b, level); }
        let n = n as usize;
        let count = if n == 0 { return Some(vec![]) } else { u16_at(b, 10 + (n - 1) * 2)? + 1 };
        (self.points, self.outlines) = (self.points + count, self.outlines + n);
        if self.points > POINTS || self.outlines > OUTLINES { return None; }
        let mut at = 10 + n * 2;
        at += 2 + u16_at(b, at)?;
        let mut flags = Vec::with_capacity(count);
        while flags.len() < count {
            let f = u8_at(b, at)?;
            at += 1;
            let again = if f & 8 != 0 { at += 1; u8_at(b, at - 1)? } else { 0 };
            for _ in 0..=again { if flags.len() < count { flags.push(f); } }
        }
        let mut along = |short: usize, same: usize| -> Option<Vec<i64>> {
            let mut v = 0;
            flags.iter().map(|f| {
                if f & short != 0 { let d = u8_at(b, at)? as i64; at += 1; v += if f & same != 0 { d } else { -d }; } else if f & same == 0 { v += i16_at(b, at)?; at += 2; }
                Some(v * 64)
            }).collect()
        };
        let (xs, ys) = (along(2, 16)?, along(4, 32)?);
        let mut from = 0;
        (0..n).map(|i| {
            let to = u16_at(b, 10 + i * 2)? + 1;
            if to < from || to > count { return None; }
            let o = (from..to).map(|k| (xs[k], ys[k], flags[k] & 1 != 0)).collect();
            from = to;
            Some(o)
        }).collect()
    }
    /// A letter that is put together from others.
    fn joined(&mut self, b: &[u8], level: usize) -> Option<Vec<Outline>> {
        let (mut all, mut at) = (vec![], 10);
        loop {
            let (f, g) = (u16_at(b, at)?, u16_at(b, at + 2)?);
            at += 4;
            // Joined by the numbers of points: not read.
            if f & 2 == 0 { return None; }
            let (dx, dy) = if f & 1 != 0 { at += 4; (i16_at(b, at - 4)?, i16_at(b, at - 2)?) } else { at += 2; (u8_at(b, at - 2)? as u8 as i8 as i64, u8_at(b, at - 1)? as u8 as i8 as i64) };
            // In 1/16384: x to x, x to y, y to x, y to y.
            let mut m = [1 << 14, 0, 0, 1 << 14];
            let mut next = || { at += 2; i16_at(b, at - 2) };
            if f & 8 != 0 { m[0] = next()?; m[3] = m[0]; } else if f & 0x40 != 0 { m[0] = next()?; m[3] = next()?; } else if f & 0x80 != 0 { for v in &mut m { *v = next()?; } }
            let (mut dx, mut dy) = (dx * 64, dy * 64);
            if f & 0x1800 == 0x800 { let long = |a: i64, b: i64| (a * a + b * b).isqrt(); dx = dx * long(m[0], m[1]) >> 14; dy = dy * long(m[2], m[3]) >> 14; }
            for mut o in self.outlines(g, level + 1)? {
                for p in &mut o {
                    let (x, y) = (((p.0 * m[0] + p.1 * m[2]) >> 14) + dx, ((p.0 * m[1] + p.1 * m[3]) >> 14) + dy);
                    if x.abs() > 1 << 30 || y.abs() > 1 << 30 { return None; }
                    (p.0, p.1) = (x, y);
                }
                all.push(o);
            }
            if f & 0x20 == 0 { return Some(all); }
        }
    }
}

/// Goes along an outline in straight lines. Between two points that only pull at it lies one that it goes through.
fn trace(o: &Outline, line: &mut dyn FnMut((i64, i64), (i64, i64))) {
    let (Some(first), Some(last)) = (o.first(), o.last()) else { return };
    let mid = |a: (i64, i64), b: (i64, i64)| ((a.0 + b.0) / 2, (a.1 + b.1) / 2);
    let on = o.iter().position(|p| p.2);
    let start = on.map_or_else(|| mid((first.0, first.1), (last.0, last.1)), |i| (o[i].0, o[i].1));
    let (mut at, mut pull) = (start, None);
    let mut go = |to: (i64, i64), pull: Option<(i64, i64)>| { match pull { None => line(at, to), Some(m) => bend(at, m, to, line) } at = to; };
    let skip = on.map_or(0, |i| i + 1);
    for p in o[skip..].iter().chain(&o[..skip.saturating_sub(1)]) {
        let here = (p.0, p.1);
        if p.2 { go(here, pull.take()); } else { if let Some(m) = pull { go(mid(m, here), pull); } pull = Some(here); }
    }
    go(start, pull);
}
fn bend(a: (i64, i64), m: (i64, i64), z: (i64, i64), line: &mut dyn FnMut((i64, i64), (i64, i64))) {
    // As many pieces as keep it within 1/16 dot.
    let off = (a.0 - 2 * m.0 + z.0).abs() + (a.1 - 2 * m.1 + z.1).abs();
    let n = ((off / (ONE / 4)).isqrt() + 1).min(64);
    let mut from = a;
    for i in 1..=n {
        let k = n - i;
        let at = |a: i64, m: i64, z: i64| (a * k * k + 2 * m * i * k + z * i * i) / (n * n);
        let to = if i == n { z } else { (at(a.0, m.0, z.0), at(a.1, m.1, z.1)) };
        line(from, to);
        from = to;
    }
}

/// For each dot, how much more or less of it and of all to its right is covered than of the one before it, in 1/8192 of a row's height times 1/4096.
struct Cover { w: usize, h: usize, more: Vec<i64> }
impl Cover {
    fn new(w: i32, h: i32) -> Cover { Cover { w: w as usize, h: h as usize, more: vec![0; (w as usize + 2) * h as usize] } }
    fn line(&mut self, a: (i64, i64), z: (i64, i64)) {
        if a.1 == z.1 { return; }
        let (sign, a, z) = if a.1 < z.1 { (1, a, z) } else { (-1, z, a) };
        let across = |y: i64| a.0 + (z.0 - a.0) * (y - a.1) / (z.1 - a.1);
        let (mut y, end) = (a.1.max(0), z.1.min(self.h as i64 * ONE));
        let most = self.w as i64 * ONE;
        while y < end {
            let row = y / ONE;
            let to = ((row + 1) * ONE).min(end);
            // What lies to the left covers the whole row, what lies to the right nothing of it.
            let (p, q) = (across(y).clamp(0, most), across(to).clamp(0, most));
            let (l, r, high) = (p.min(q), p.max(q), to - y);
            let cells = &mut self.more[row as usize * (self.w + 2)..][..self.w + 2];
            let (mut x, mut done) = (l, 0);
            loop {
                let i = x / ONE;
                let next = ((i + 1) * ONE).min(r);
                let all = if next >= r { high } else { high * (next - l) / (r - l) };
                let (part, twice) = ((all - done) * sign, x + next - 2 * i * ONE);
                cells[i as usize] += part * (2 * ONE - twice);
                cells[i as usize + 1] += part * twice;
                (x, done) = (next, all);
                if x >= r { break; }
            }
            y = to;
        }
    }
    fn dots(&self) -> Vec<u8> {
        let mut v = Vec::with_capacity(self.w * self.h);
        for row in self.more.chunks(self.w + 2) { let mut sum = 0i64; v.extend(row[..self.w].iter().map(|d| { sum += d; ((sum.abs() * 255 + ONE * ONE) / (2 * ONE * ONE)).min(255) as u8 })); }
        v
    }
}
/// Makes what is in a row `n` dots wider to the right.
fn widen(row: &mut [u8], n: usize) {
    let mut done = 0;
    while done < n { let k = (done + 1).min(n - done); for x in (k..row.len()).rev() { row[x] = row[x].max(row[x - k]); } done += k; }
}
