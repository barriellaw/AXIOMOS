//! Draws AXIOM's letters from their pen strokes, at any size, for the kernel and for programs.
//!
//! Whole numbers only: the kernel has no floating point. The strokes come from `strokes.bin`, which `font.rs`
//! writes when AXIOM is built. Nothing in here panics, whatever the file holds.
use alloc::{vec, vec::Vec};

/// Lengths are in 1/4096 pixel.
const ONE: i64 = 4096;
/// How letters of one kind look: the picture's width (0: as wide as the letter needs) and height, the size of a unit upwards (capitals are 10 high)
/// and across, the pen, how far slanted letters lean in thousandths, and whether all are equally wide, and how wide then.
pub struct Face { pub w: i32, pub h: i32, pub unit: i64, pub across: i64, pub pen: i64, pub slant: i64, pub cell: i32, pub fixed: bool }
// The same numbers as in `write_all` in font.rs.
pub const MONO: Face = Face { w: 9, h: 18, unit: 4588, across: 4588, pen: 5530, slant: 0, cell: 9, fixed: true };
pub const UI: Face = Face { w: 15, h: 20, unit: 4669, across: 4669, pen: 5530, slant: 0, cell: 0, fixed: false };
pub const BOLD: Face = Face { w: 16, h: 20, unit: 4669, across: 4669, pen: 8192, slant: 0, cell: 0, fixed: false };
pub const BIG: Face = Face { w: 40, h: 48, unit: 12288, across: 12288, pen: 17203, slant: 0, cell: 0, fixed: false };
impl Face {
    /// Letters for lines `h` high, from 6 to 200. `wide`: how far to go on after an `x`, or 0 for what goes with the height.
    pub fn of(h: i32, wide: i32, bold: bool, slanted: bool, fixed: bool) -> Face {
        let h = h.clamp(6, 200);
        let k = h as i64;
        let (unit, pen) = if fixed { (4588 * k / 18, 5530 * k / 18) } else { (4669 * k / 20, 5530 * k / 20) };
        let mut f = Face { w: 0, h, unit, across: unit, pen: pen + if bold { 2662 * k / 20 } else { 0 }, slant: if slanted { 200 } else { 0 }, cell: if fixed { (h + 1) / 2 } else { 0 }, fixed };
        if wide != 0 {
            let wide = wide.unsigned_abs().min(2 * h as u32) as i32;
            if fixed { (f.across, f.cell) = (unit * wide as i64 / f.cell as i64, wide); } else { f.across = wide as i64 * ONE * 1000 / X; }
            // What is upright gets thinner with narrow letters, or they would run together.
            f.pen = f.pen * f.across.min(unit) / unit;
        }
        f.pen = f.pen.max(ONE * 9 / 10);
        f
    }
}
impl Face {
    /// How far below the line's top letters stand. Those of equal width stand a little lower.
    pub fn base(&self) -> i32 { if self.fixed { self.h * 47 / 60 } else { self.h * 3 / 4 } }
}
/// The room an `x` takes, in thousandths of a unit.
const X: i64 = 7240;

/// A drawn letter: `w` dots in each row, 0 to 255 for how much of each is covered. The first `left` of them lie before the letter's place.
pub struct Glyph { pub advance: i32, pub left: i32, pub w: i32, pub dots: Vec<u8> }
/// A letter's strokes: where the pen goes, five bytes each, and how much room the letter takes, in thousandths of a unit.
pub struct Letter<'a> { points: &'a [u8], room: i64 }

fn u32_at(b: &[u8], at: usize) -> Option<usize> { Some(u32::from_le_bytes(b.get(at..at.checked_add(4)?)?.try_into().ok()?) as usize) }
fn u16_at(b: &[u8], at: usize) -> Option<usize> { Some(u16::from_le_bytes(b.get(at..at.checked_add(2)?)?.try_into().ok()?) as usize) }
fn count(data: &[u8]) -> usize { if data.starts_with(b"AXPEN001") { u32_at(data, 8).unwrap_or(0).min(data.len() / 12) } else { 0 } }
fn index(data: &[u8], c: char) -> Option<usize> {
    let (mut a, mut z) = (0, count(data));
    while a < z {
        let m = (a + z) / 2;
        match u32_at(data, 12 + m * 12)?.cmp(&(c as usize)) { core::cmp::Ordering::Equal => return Some(m), core::cmp::Ordering::Less => a = m + 1, _ => z = m }
    }
    None
}
fn letter(data: &[u8], i: usize) -> Option<Letter<'_>> {
    if i >= count(data) { return None; }
    let (from, n, room) = (u32_at(data, 16 + i * 12)?, u16_at(data, 20 + i * 12)?, u16_at(data, 22 + i * 12)?);
    Some(Letter { points: data.get(from..from.checked_add(n * 5)?)?, room: room as i64 })
}
pub fn find(data: &[u8], c: char) -> Option<Letter<'_>> { letter(data, index(data, c)?) }

/// Every picture there can be has a number, so whoever keeps pictures knows how many places it needs: the box for a letter
/// that isn't there, the box for one that takes two cells, nothing for a mark that joins the letter before it, the lines
/// and blocks, then the letters in the file.
pub fn place(data: &[u8], c: char) -> usize {
    if let Some(i) = RULED.iter().position(|r| *r == c) { return LINES + 160 + i; }
    match c { '─'..='▟' => LINES + c as usize - 0x2500, _ => index(data, c).map_or([2, 0, 1][cells(c)], |i| LETTERS + i) }
}
const LINES: usize = 3;
const LETTERS: usize = LINES + 160 + RULED.len();
pub fn places(data: &[u8]) -> usize { LETTERS + count(data) }
pub fn paint(data: &[u8], place: usize, f: &Face) -> Glyph {
    match place {
        0 | 1 => missing(f, place + 1),
        2 => Glyph { advance: if f.fixed { f.w } else { 0 }, left: 0, w: f.w, dots: vec![0; (f.w * f.h) as usize] },
        LINES..LETTERS => rule(RULED.get(place.wrapping_sub(LINES + 160)).copied().unwrap_or(char::from_u32(0x2500 + (place - LINES) as u32).unwrap_or('█')), f),
        _ => letter(data, place - LETTERS).map_or_else(|| missing(f, 1), |l| draw(&l, f)),
    }
}

/// How far to go on after a picture, without drawing it.
pub fn advance(data: &[u8], place: usize, f: &Face) -> i32 {
    match place {
        0 | 1 => step(BOXES[place] as i64 + 2240, &Face { cell: f.cell * (place as i32 + 1), ..*f }),
        2 => if f.fixed { f.w } else { 0 },
        LINES..LETTERS => ruled(f),
        _ => letter(data, place - LETTERS).map_or_else(|| advance(data, 0, f), |l| step(l.room, f)),
    }
}
/// The same for the widest letter.
pub fn widest(data: &[u8], f: &Face) -> i32 { (LETTERS..places(data)).chain([0, LINES]).map(|i| advance(data, i, f)).max().unwrap_or(0) }
fn step(room: i64, f: &Face) -> i32 { if f.fixed { f.cell } else { (((room * f.across / 1000 + ONE / 2) / ONE) as i32).max((f.w == 0) as i32) } }

/// How wide the box for a missing letter is that takes one cell, or two.
const BOXES: [i16; 2] = [6000, 12000];
/// An empty box, as wide as one or two cells.
pub fn missing(f: &Face, cells: usize) -> Glyph {
    let (w, mut b) = (BOXES[(cells == 2) as usize], Vec::new());
    for (kind, x, y) in [(0, 0, 0), (1, w, 0), (1, w, 10000), (1, 0, 10000), (1, 0, 0)] { b.push(kind); b.extend(i16::to_le_bytes(x)); b.extend(i16::to_le_bytes(y)); }
    draw(&Letter { points: &b, room: w as i64 + 2240 }, &Face { w: f.w * cells as i32, cell: f.cell * cells as i32, slant: 0, ..*f })
}

pub fn draw(l: &Letter, f: &Face) -> Glyph {
    let at = |p: &[u8]| (i16::from_le_bytes([p[1], p[2]]) as i64, i16::from_le_bytes([p[3], p[4]]) as i64);
    let points = l.points.as_chunks::<5>().0;
    let (lo, hi) = points.iter().fold((i64::MAX, i64::MIN), |(a, z), p| (a.min(at(p).0), z.max(at(p).0)));
    let wide = (hi - lo.min(hi)).max(0);
    // The widest letters are squeezed a little to fit a fixed-width cell.
    let advance = step(l.room, f);
    let room = advance as i64 * ONE;
    let across = if f.fixed { f.across.min((room - f.pen - ONE * 6 / 10) * 1000 / wide.max(100)).max(0) } else { f.across };
    // Slanted and bold letters reach over their sides.
    let (before, w) = if f.w == 0 { let b = 2 + f.h / 16; (b, b + advance + 2 + f.h / 6) } else { (0, f.w) };
    let left = (room - wide * across / 1000) / 2 + before as i64 * ONE;
    let top = f.h as i64 * ONE / 2 - f.unit * 61 / 10;
    let mut b = Brush::new(w, f.h, f.pen);
    let mut pen = None;
    for p in points {
        let (x, y) = at(p);
        let to = ((x - lo) * across / 1000 + left + (10000 - y) * f.slant / 1000 * f.unit / 1000, y * f.unit / 1000 + top);
        if p[0] != 0 && let Some(from) = pen { b.stroke(from, to); }
        pen = Some(to);
    }
    Glyph { advance, left: before, w, dots: b.dots() }
}

/// For each dot, the square of how far the nearest stroke is.
struct Brush { w: i32, h: i32, reach: i64, far: Vec<i64> }
impl Brush {
    fn new(w: i32, h: i32, pen: i64) -> Brush { let (w, h) = (w.max(0), h.max(0)); Brush { w, h, reach: pen / 2 + ONE / 2, far: vec![i64::MAX; (w * h) as usize] } }
    fn stroke(&mut self, a: (i64, i64), z: (i64, i64)) {
        let (dx, dy) = (z.0 - a.0, z.1 - a.1);
        let len = dx * dx + dy * dy;
        // Only dots that the pen can reach.
        let span = |p: i64, q: i64, n: i32| (((p.min(q) - self.reach) / ONE).clamp(0, n as i64), ((p.max(q) + self.reach) / ONE + 1).clamp(0, n as i64));
        let ((x0, x1), (y0, y1)) = (span(a.0, z.0, self.w), span(a.1, z.1, self.h));
        for y in y0..y1 { for x in x0..x1 {
            let (cx, cy) = (x * ONE + ONE / 2 - a.0, y * ONE + ONE / 2 - a.1);
            let t = if len == 0 { 0 } else { ((cx * dx + cy * dy) * ONE / len).clamp(0, ONE) };
            let (ex, ey) = (cx - t * dx / ONE, cy - t * dy / ONE);
            let far = &mut self.far[(y * self.w as i64 + x) as usize];
            *far = (*far).min(ex * ex + ey * ey);
        } }
    }
    fn dots(&self) -> Vec<u8> { self.far.iter().map(|d| if *d > self.reach * self.reach { 0 } else { ((self.reach - d.isqrt()).clamp(0, ONE) * 255 / ONE) as u8 }).collect() }
}

/// Signs that are drawn by rule although they don't lie beside the lines and blocks.
const RULED: [char; 7] = ['■', '►', '▶', '◄', '◀', '▲', '▼'];
/// The arms of every line from U+2500 on: left, right, up, down; 1 light, 2 heavy, 3 double.
const ARMS: &[u8; 512] = b"\
1100220000110022110022000011002211002200001100220101020101020202100120011002200201100210012002201010201010202020011102110121011201220221021202221011201110211012\
1022202120122022110121011201220111022102120222021110211012102210112021201220222011112111121122111121111211222121122121121212222122122122122222221100220000110022\
3300003303010103030330011003300303100130033030101030303003110133033330111033303333011103330333101130333033111133333301011001101001100000000000001000001001000001\
20000020020000021200001221000021";
/// How wide a cell for lines and blocks is.
fn ruled(f: &Face) -> i32 { if f.fixed { f.cell } else if f.w == 0 { ((f.h as i64 * 9 * f.across / (20 * f.unit.max(1))) as i32).max(1) } else { (9 * (f.h / 18).max(1)).min(f.w) } }
/// Lines and blocks that must meet those in the next cell, so they are drawn to the edges and not with a pen.
pub fn rule(c: char, f: &Face) -> Glyph {
    let u = (f.h / 18).max(1);
    let w = ruled(f);
    let all = if f.w == 0 { w } else { f.w };
    let (h, mid, low) = (f.h, w / 2, f.h / 2);
    let mut dots = vec![0u8; (all.max(0) * h.max(0)) as usize];
    let mut fill = |x0: i32, y0: i32, x1: i32, y1: i32, v: u8| for y in y0.max(0)..y1.min(h) { for x in x0.max(0)..x1.min(w) { dots[(y * all + x) as usize] = v; } };
    let n = c as i32 & 15;
    match c {
        '╱' | '╲' | '╳' => {
            let mut b = Brush::new(all, h, u as i64 * ONE);
            let (r, d) = (w as i64 * ONE, h as i64 * ONE);
            if c != '╲' { b.stroke((r, 0), (0, d)); }
            if c != '╱' { b.stroke((0, 0), (r, d)); }
            dots = b.dots();
            for (i, v) in dots.iter_mut().enumerate() { if i as i32 % all >= w { *v = 0; } }
        }
        '─'..='╿' => {
            let i = (c as usize - 0x2500) * 4;
            let [l, r, up, down] = [ARMS[i], ARMS[i + 1], ARMS[i + 2], ARMS[i + 3]].map(|a| a - b'0');
            // Where the strokes of an arm lie beside its middle, and how far an arm that meets it must go on.
            let lines = |k: u8| match k { 0 => &[][..], 1 => &[(0, 1)][..], 2 => &[(-1, 2)][..], _ => &[(-2, -1), (2, 3)][..] };
            let on = |a: u8, b: u8| match a.max(b) { 3 => 2 * u, 2 => u, _ => 0 };
            let (ox, oy) = (on(up, down), on(l, r));
            for (a, b) in lines(l) { fill(0, low + a * u, mid + u + ox, low + b * u, 255); }
            for (a, b) in lines(r) { fill(mid - ox, low + a * u, w, low + b * u, 255); }
            for (a, b) in lines(up) { fill(mid + a * u, 0, mid + b * u, low + u + oy, 255); }
            for (a, b) in lines(down) { fill(mid + a * u, low - oy, mid + b * u, h, 255); }
            let gaps = match c { '┄'..='┇' => 3, '┈'..='┋' => 4, '╌'..='╏' => 2, _ => 0 };
            for i in 1..=gaps { if l > 0 { let x = w * i / gaps; fill(x - u, 0, x, h, 0); } else { let y = h * i / gaps; fill(0, y - 2 * u, w, y, 0); } }
        }
        '▀' => fill(0, 0, w, low, 255),
        '▁'..='█' => fill(0, h - h * n / 8, w, h, 255),
        '▉'..='▏' => fill(0, 0, (w * (16 - n) + 7) / 8, h, 255),
        '▐' => fill((w + 1) / 2, 0, w, h, 255),
        '░' => fill(0, 0, w, h, 64), '▒' => fill(0, 0, w, h, 128), '▓' => fill(0, 0, w, h, 190),
        '▔' => fill(0, 0, w, h / 8, 255), '▕' => fill(w - (w + 7) / 8, 0, w, h, 255),
        '▖'..='▟' => {
            // Upper left, upper right, lower left, lower right.
            let q = [0b0010, 0b0001, 0b1000, 0b1011, 0b1001, 0b1110, 0b1101, 0b0100, 0b0110, 0b0111][(c as usize - 0x2596).min(9)];
            let half = (w + 1) / 2;
            for (bit, x0, y0, x1, y1) in [(8, 0, 0, half, low), (4, half, 0, w, low), (2, 0, low, half, h), (1, half, low, w, h)] { if q & bit != 0 { fill(x0, y0, x1, y1, 255); } }
        }
        '■' => fill(u, h / 3, w - u, h / 3 + 7 * u, 255),
        '►' | '▶' => for i in 0..5 * u { fill(2 * u + i, low - 5 * u + i, 2 * u + i + 1, low + 5 * u - i, 255); },
        '◄' | '◀' => for i in 0..5 * u { fill(w - 2 * u - i - 1, low - 5 * u + i, w - 2 * u - i, low + 5 * u - i, 255); },
        '▲' => for i in 0..4 * u { fill(mid - i, low - 2 * u + i, mid + u + i, low - 2 * u + i + 1, 255); },
        '▼' => for i in 0..4 * u { fill(mid - i, low + 2 * u - i, mid + u + i, low + 2 * u - i + 1, 255); },
        _ => {}
    }
    Glyph { advance: w, left: 0, w: all, dots }
}

/// Where a terminal this wide goes on writing after these letters: row and column. A column as great as the width means that
/// the row is full, and that the next letter goes down.
pub fn walk((mut row, mut col): (usize, usize), text: impl Iterator<Item = char>, w: usize) -> (usize, usize) {
    for c in text { let n = cells(c).min(w); if n > 0 && col + n > w { row += 1; col = 0; } col += n; }
    (row, col)
}
/// How many cells the last letter in these bytes takes, and how many bytes.
pub fn last(b: &[u8]) -> (usize, usize) {
    let n = b.iter().rev().take(4).position(|c| c & 0xC0 != 0x80).map_or(b.len().min(1), |i| i + 1);
    (core::str::from_utf8(&b[b.len() - n..]).map_or(1, |s| s.chars().map(cells).sum()), n)
}
/// How many cells of a terminal a letter takes. Programs that draw whole screens count the same way.
pub fn cells(c: char) -> usize {
    let c = c as u32;
    let is_in = |t: &[(u32, u32)]| t.get(t.partition_point(|r| r.1 < c)).is_some_and(|r| r.0 <= c);
    if c < 0x300 { 1 } else if is_in(NONE) { 0 } else if is_in(TWO) { 2 } else { 1 }
}
/// Marks that belong to the letter before them, and signs nobody sees (Unicode 17.0.0: Mn, Me and most of Cf).
const NONE: &[(u32, u32)] = &[
    (0x300, 0x36f), (0x483, 0x489), (0x591, 0x5bd), (0x5bf, 0x5bf), (0x5c1, 0x5c2), (0x5c4, 0x5c5), (0x5c7, 0x5c7), (0x610, 0x61a), (0x61c, 0x61c), (0x64b, 0x65f),
    (0x670, 0x670), (0x6d6, 0x6dc), (0x6df, 0x6e4), (0x6e7, 0x6e8), (0x6ea, 0x6ed), (0x711, 0x711), (0x730, 0x74a), (0x7a6, 0x7b0), (0x7eb, 0x7f3), (0x7fd, 0x7fd),
    (0x816, 0x819), (0x81b, 0x823), (0x825, 0x827), (0x829, 0x82d), (0x859, 0x85b), (0x897, 0x89f), (0x8ca, 0x8e1), (0x8e3, 0x902), (0x93a, 0x93a), (0x93c, 0x93c),
    (0x941, 0x948), (0x94d, 0x94d), (0x951, 0x957), (0x962, 0x963), (0x981, 0x981), (0x9bc, 0x9bc), (0x9c1, 0x9c4), (0x9cd, 0x9cd), (0x9e2, 0x9e3), (0x9fe, 0xa02),
    (0xa3c, 0xa3c), (0xa41, 0xa51), (0xa70, 0xa71), (0xa75, 0xa75), (0xa81, 0xa82), (0xabc, 0xabc), (0xac1, 0xac8), (0xacd, 0xacd), (0xae2, 0xae3), (0xafa, 0xb01),
    (0xb3c, 0xb3c), (0xb3f, 0xb3f), (0xb41, 0xb44), (0xb4d, 0xb56), (0xb62, 0xb63), (0xb82, 0xb82), (0xbc0, 0xbc0), (0xbcd, 0xbcd), (0xc00, 0xc00), (0xc04, 0xc04),
    (0xc3c, 0xc3c), (0xc3e, 0xc40), (0xc46, 0xc56), (0xc62, 0xc63), (0xc81, 0xc81), (0xcbc, 0xcbc), (0xcbf, 0xcbf), (0xcc6, 0xcc6), (0xccc, 0xccd), (0xce2, 0xce3),
    (0xd00, 0xd01), (0xd3b, 0xd3c), (0xd41, 0xd44), (0xd4d, 0xd4d), (0xd62, 0xd63), (0xd81, 0xd81), (0xdca, 0xdca), (0xdd2, 0xdd6), (0xe31, 0xe31), (0xe34, 0xe3a),
    (0xe47, 0xe4e), (0xeb1, 0xeb1), (0xeb4, 0xebc), (0xec8, 0xece), (0xf18, 0xf19), (0xf35, 0xf35), (0xf37, 0xf37), (0xf39, 0xf39), (0xf71, 0xf7e), (0xf80, 0xf84),
    (0xf86, 0xf87), (0xf8d, 0xfbc), (0xfc6, 0xfc6), (0x102d, 0x1030), (0x1032, 0x1037), (0x1039, 0x103a), (0x103d, 0x103e), (0x1058, 0x1059), (0x105e, 0x1060),
    (0x1071, 0x1074), (0x1082, 0x1082), (0x1085, 0x1086), (0x108d, 0x108d), (0x109d, 0x109d), (0x1160, 0x11ff), (0x135d, 0x135f), (0x1712, 0x1714), (0x1732, 0x1733),
    (0x1752, 0x1753), (0x1772, 0x1773), (0x17b4, 0x17b5), (0x17b7, 0x17bd), (0x17c6, 0x17c6), (0x17c9, 0x17d3), (0x17dd, 0x17dd), (0x180b, 0x180f), (0x1885, 0x1886),
    (0x18a9, 0x18a9), (0x1920, 0x1922), (0x1927, 0x1928), (0x1932, 0x1932), (0x1939, 0x193b), (0x1a17, 0x1a18), (0x1a1b, 0x1a1b), (0x1a56, 0x1a56), (0x1a58, 0x1a60),
    (0x1a62, 0x1a62), (0x1a65, 0x1a6c), (0x1a73, 0x1a7f), (0x1ab0, 0x1b03), (0x1b34, 0x1b34), (0x1b36, 0x1b3a), (0x1b3c, 0x1b3c), (0x1b42, 0x1b42), (0x1b6b, 0x1b73),
    (0x1b80, 0x1b81), (0x1ba2, 0x1ba5), (0x1ba8, 0x1ba9), (0x1bab, 0x1bad), (0x1be6, 0x1be6), (0x1be8, 0x1be9), (0x1bed, 0x1bed), (0x1bef, 0x1bf1), (0x1c2c, 0x1c33),
    (0x1c36, 0x1c37), (0x1cd0, 0x1cd2), (0x1cd4, 0x1ce0), (0x1ce2, 0x1ce8), (0x1ced, 0x1ced), (0x1cf4, 0x1cf4), (0x1cf8, 0x1cf9), (0x1dc0, 0x1dff), (0x200b, 0x200f),
    (0x202a, 0x202e), (0x2060, 0x206f), (0x20d0, 0x20f0), (0x2cef, 0x2cf1), (0x2d7f, 0x2d7f), (0x2de0, 0x2dff), (0x302a, 0x302d), (0x3099, 0x309a), (0xa66f, 0xa672),
    (0xa674, 0xa67d), (0xa69e, 0xa69f), (0xa6f0, 0xa6f1), (0xa802, 0xa802), (0xa806, 0xa806), (0xa80b, 0xa80b), (0xa825, 0xa826), (0xa82c, 0xa82c), (0xa8c4, 0xa8c5),
    (0xa8e0, 0xa8f1), (0xa8ff, 0xa8ff), (0xa926, 0xa92d), (0xa947, 0xa951), (0xa980, 0xa982), (0xa9b3, 0xa9b3), (0xa9b6, 0xa9b9), (0xa9bc, 0xa9bd), (0xa9e5, 0xa9e5),
    (0xaa29, 0xaa2e), (0xaa31, 0xaa32), (0xaa35, 0xaa36), (0xaa43, 0xaa43), (0xaa4c, 0xaa4c), (0xaa7c, 0xaa7c), (0xaab0, 0xaab0), (0xaab2, 0xaab4), (0xaab7, 0xaab8),
    (0xaabe, 0xaabf), (0xaac1, 0xaac1), (0xaaec, 0xaaed), (0xaaf6, 0xaaf6), (0xabe5, 0xabe5), (0xabe8, 0xabe8), (0xabed, 0xabed), (0xd7b0, 0xd7c6), (0xd7cb, 0xd7fb),
    (0xfb1e, 0xfb1e), (0xfe00, 0xfe0f), (0xfe20, 0xfe2f), (0xfeff, 0xfeff), (0xfff9, 0xfffb), (0x101fd, 0x101fd), (0x102e0, 0x102e0), (0x10376, 0x1037a),
    (0x10a01, 0x10a0f), (0x10a38, 0x10a3f), (0x10ae5, 0x10ae6), (0x10d24, 0x10d27), (0x10d69, 0x10d6d), (0x10eab, 0x10eac), (0x10efa, 0x10eff), (0x10f46, 0x10f50),
    (0x10f82, 0x10f85), (0x11001, 0x11001), (0x11038, 0x11046), (0x11070, 0x11070), (0x11073, 0x11074), (0x1107f, 0x11081), (0x110b3, 0x110b6), (0x110b9, 0x110ba),
    (0x110c2, 0x110c2), (0x11100, 0x11102), (0x11127, 0x1112b), (0x1112d, 0x11134), (0x11173, 0x11173), (0x11180, 0x11181), (0x111b6, 0x111be), (0x111c9, 0x111cc),
    (0x111cf, 0x111cf), (0x1122f, 0x11231), (0x11234, 0x11234), (0x11236, 0x11237), (0x1123e, 0x1123e), (0x11241, 0x11241), (0x112df, 0x112df), (0x112e3, 0x112ea),
    (0x11300, 0x11301), (0x1133b, 0x1133c), (0x11340, 0x11340), (0x11366, 0x11374), (0x113bb, 0x113c0), (0x113ce, 0x113ce), (0x113d0, 0x113d0), (0x113d2, 0x113d2),
    (0x113e1, 0x113e2), (0x11438, 0x1143f), (0x11442, 0x11444), (0x11446, 0x11446), (0x1145e, 0x1145e), (0x114b3, 0x114b8), (0x114ba, 0x114ba), (0x114bf, 0x114c0),
    (0x114c2, 0x114c3), (0x115b2, 0x115b5), (0x115bc, 0x115bd), (0x115bf, 0x115c0), (0x115dc, 0x115dd), (0x11633, 0x1163a), (0x1163d, 0x1163d), (0x1163f, 0x11640),
    (0x116ab, 0x116ab), (0x116ad, 0x116ad), (0x116b0, 0x116b5), (0x116b7, 0x116b7), (0x1171d, 0x1171d), (0x1171f, 0x1171f), (0x11722, 0x11725), (0x11727, 0x1172b),
    (0x1182f, 0x11837), (0x11839, 0x1183a), (0x1193b, 0x1193c), (0x1193e, 0x1193e), (0x11943, 0x11943), (0x119d4, 0x119db), (0x119e0, 0x119e0), (0x11a01, 0x11a0a),
    (0x11a33, 0x11a38), (0x11a3b, 0x11a3e), (0x11a47, 0x11a47), (0x11a51, 0x11a56), (0x11a59, 0x11a5b), (0x11a8a, 0x11a96), (0x11a98, 0x11a99), (0x11b60, 0x11b60),
    (0x11b62, 0x11b64), (0x11b66, 0x11b66), (0x11c30, 0x11c3d), (0x11c3f, 0x11c3f), (0x11c92, 0x11ca7), (0x11caa, 0x11cb0), (0x11cb2, 0x11cb3), (0x11cb5, 0x11cb6),
    (0x11d31, 0x11d45), (0x11d47, 0x11d47), (0x11d90, 0x11d91), (0x11d95, 0x11d95), (0x11d97, 0x11d97), (0x11ef3, 0x11ef4), (0x11f00, 0x11f01), (0x11f36, 0x11f3a),
    (0x11f40, 0x11f40), (0x11f42, 0x11f42), (0x11f5a, 0x11f5a), (0x13430, 0x13440), (0x13447, 0x13455), (0x1611e, 0x16129), (0x1612d, 0x1612f), (0x16af0, 0x16af4),
    (0x16b30, 0x16b36), (0x16f4f, 0x16f4f), (0x16f8f, 0x16f92), (0x16fe4, 0x16fe4), (0x1bc9d, 0x1bc9e), (0x1bca0, 0x1bca3), (0x1cf00, 0x1cf46), (0x1d167, 0x1d169),
    (0x1d173, 0x1d182), (0x1d185, 0x1d18b), (0x1d1aa, 0x1d1ad), (0x1d242, 0x1d244), (0x1da00, 0x1da36), (0x1da3b, 0x1da6c), (0x1da75, 0x1da75), (0x1da84, 0x1da84),
    (0x1da9b, 0x1daaf), (0x1e000, 0x1e02a), (0x1e08f, 0x1e08f), (0x1e130, 0x1e136), (0x1e2ae, 0x1e2ae), (0x1e2ec, 0x1e2ef), (0x1e4ec, 0x1e4ef), (0x1e5ee, 0x1e5ef),
    (0x1e6e3, 0x1e6e3), (0x1e6e6, 0x1e6e6), (0x1e6ee, 0x1e6ef), (0x1e6f5, 0x1e6f5), (0x1e8d0, 0x1e8d6), (0x1e944, 0x1e94a), (0xe0001, 0xe01ef),
];
/// Wide and full-width in Unicode 17.0.0's EastAsianWidth.txt, and U+3248 to U+324F, which C libraries count as wide too.
const TWO: &[(u32, u32)] = &[
    (0x1100, 0x115f), (0x231a, 0x231b), (0x2329, 0x232a), (0x23e9, 0x23ec), (0x23f0, 0x23f0), (0x23f3, 0x23f3), (0x25fd, 0x25fe), (0x2614, 0x2615), (0x2630, 0x2637),
    (0x2648, 0x2653), (0x267f, 0x267f), (0x268a, 0x268f), (0x2693, 0x2693), (0x26a1, 0x26a1), (0x26aa, 0x26ab), (0x26bd, 0x26be), (0x26c4, 0x26c5), (0x26ce, 0x26ce),
    (0x26d4, 0x26d4), (0x26ea, 0x26ea), (0x26f2, 0x26f3), (0x26f5, 0x26f5), (0x26fa, 0x26fa), (0x26fd, 0x26fd), (0x2705, 0x2705), (0x270a, 0x270b), (0x2728, 0x2728),
    (0x274c, 0x274c), (0x274e, 0x274e), (0x2753, 0x2755), (0x2757, 0x2757), (0x2795, 0x2797), (0x27b0, 0x27b0), (0x27bf, 0x27bf), (0x2b1b, 0x2b1c), (0x2b50, 0x2b50),
    (0x2b55, 0x2b55), (0x2e80, 0x3029), (0x302e, 0x303e), (0x3041, 0x3096), (0x309b, 0xa4c6), (0xa960, 0xa97c), (0xac00, 0xd7a3), (0xf900, 0xfad9), (0xfe10, 0xfe19),
    (0xfe30, 0xfe6b), (0xff01, 0xff60), (0xffe0, 0xffe6), (0x16fe0, 0x16fe3), (0x16ff0, 0x1b2fb), (0x1d300, 0x1d376), (0x1f004, 0x1f004), (0x1f0cf, 0x1f0cf),
    (0x1f18e, 0x1f18e), (0x1f191, 0x1f19a), (0x1f200, 0x1f320), (0x1f32d, 0x1f335), (0x1f337, 0x1f37c), (0x1f37e, 0x1f393), (0x1f3a0, 0x1f3ca), (0x1f3cf, 0x1f3d3),
    (0x1f3e0, 0x1f3f0), (0x1f3f4, 0x1f3f4), (0x1f3f8, 0x1f43e), (0x1f440, 0x1f440), (0x1f442, 0x1f4fc), (0x1f4ff, 0x1f53d), (0x1f54b, 0x1f54e), (0x1f550, 0x1f567),
    (0x1f57a, 0x1f57a), (0x1f595, 0x1f596), (0x1f5a4, 0x1f5a4), (0x1f5fb, 0x1f64f), (0x1f680, 0x1f6c5), (0x1f6cc, 0x1f6cc), (0x1f6d0, 0x1f6d2), (0x1f6d5, 0x1f6df),
    (0x1f6eb, 0x1f6ec), (0x1f6f4, 0x1f6fc), (0x1f7e0, 0x1f7f0), (0x1f90c, 0x1f93a), (0x1f93c, 0x1f945), (0x1f947, 0x1f9ff), (0x1fa70, 0x1faf8), (0x20000, 0x3fffd),
];
