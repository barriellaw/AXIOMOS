//! PNG (W3C, third edition): all kinds of colour and depths, also interlaced.
use super::{super::squeeze, Picture, BLACK, DAMAGED};

#[derive(Clone, Copy)]
struct Head { w: usize, h: usize, depth: usize, kind: u8, lines: bool }
fn head(b: &[u8]) -> Option<Head> {
    let c = b.get(8..33)?;
    if c[..8] != *b"\0\0\0\x0DIHDR" || squeeze::crc32(&c[4..21]).to_be_bytes() != c[21..] { return None; }
    let four = |at: usize| u32::from_be_bytes([c[at], c[at + 1], c[at + 2], c[at + 3]]) as usize;
    let h = Head { w: four(8), h: four(12), depth: c[16] as usize, kind: c[17], lines: c[20] == 1 };
    let ok = match h.kind { 0 => matches!(h.depth, 1 | 2 | 4 | 8 | 16), 3 => matches!(h.depth, 1 | 2 | 4 | 8), 2 | 4 | 6 => matches!(h.depth, 8 | 16), _ => false };
    (ok && c[18] == 0 && c[19] == 0 && c[20] < 2).then_some(h)
}
pub fn size(b: &[u8]) -> Option<(usize, usize)> { head(b).map(|h| (h.w, h.h)) }

/// The seven rounds of an interlaced picture: where each begins, and how far apart its dots are.
const ROUNDS: [[usize; 4]; 7] = [[0, 0, 8, 8], [4, 0, 8, 8], [0, 4, 4, 8], [2, 0, 4, 4], [0, 2, 2, 4], [1, 0, 2, 2], [0, 1, 1, 2]];

/// Takes the bytes of the rows as they come.
struct Rows { f: Head, p: Picture, colours: Vec<u32>, clear: Option<[u16; 3]>, round: usize, y: usize, /** The row being filled, after the one before it, each with its first byte. */ line: Vec<u8>, before: Vec<u8>, have: usize }
impl Rows {
    fn round(&self) -> [usize; 4] { if self.f.lines { ROUNDS[self.round] } else { [0, 0, 1, 1] } }
    /// How many dots a row of this round has, and how many rows there are.
    fn dots(&self) -> (usize, usize) { let [x, y, dx, dy] = self.round(); (self.f.w.saturating_sub(x).div_ceil(dx), self.f.h.saturating_sub(y).div_ceil(dy)) }
    fn bits(&self) -> usize { self.f.depth * match self.f.kind { 2 => 3, 4 => 2, 6 => 4, _ => 1 } }
    fn begin(&mut self) { let n = 1 + (self.dots().0 * self.bits()).div_ceil(8); self.line.resize(n, 0); self.before.clear(); self.before.resize(n, 0); (self.have, self.y) = (0, 0); }
    /// Says whether more is needed.
    fn take(&mut self, mut b: &[u8]) -> bool {
        loop {
            // Small pictures have rounds with nothing in them.
            while { let (w, h) = self.dots(); w == 0 || self.y >= h } { if !self.f.lines || self.round == 6 { self.p.whole = true; return false; } self.round += 1; self.begin(); }
            let n = b.len().min(self.line.len() - self.have);
            self.line[self.have..][..n].copy_from_slice(&b[..n]);
            (self.have, b) = (self.have + n, &b[n..]);
            if self.have < self.line.len() { return true; }
            if !self.unfilter() { return false; }
            self.draw();
            std::mem::swap(&mut self.line, &mut self.before);
            (self.have, self.y) = (0, self.y + 1);
        }
    }
    fn unfilter(&mut self) -> bool {
        let k = self.bits().div_ceil(8);
        let (Some((how, l)), up) = (self.line.split_first_mut(), &self.before[1..]) else { return false };
        match *how {
            0 => {}
            1 => for i in k..l.len() { l[i] = l[i].wrapping_add(l[i - k]); },
            2 => for (o, u) in l.iter_mut().zip(up) { *o = o.wrapping_add(*u); },
            3 => for i in 0..l.len() { let a = if i < k { 0 } else { l[i - k] }; l[i] = l[i].wrapping_add(((a as u16 + up[i] as u16) / 2) as u8); },
            4 => for i in 0..l.len() {
                let (a, b, c) = if i < k { (0, up[i] as i16, 0) } else { (l[i - k] as i16, up[i] as i16, up[i - k] as i16) };
                let (pa, pb, pc) = ((b - c).abs(), (a - c).abs(), (a + b - 2 * c).abs());
                l[i] = l[i].wrapping_add(if pa <= pb && pa <= pc { a } else if pb <= pc { b } else { c } as u8);
            },
            _ => return false,
        }
        true
    }
    /// Fills an interlaced picture that isn't whole with the dots of the rounds that were there.
    fn coarse(&mut self) {
        // How far apart the dots are after each round.
        const NOW: [[usize; 2]; 7] = [[8, 8], [4, 8], [4, 4], [2, 4], [2, 2], [1, 2], [1, 1]];
        let (w, [_, y0, _, dy]) = (self.f.w, self.round());
        for y in 0..self.f.h {
            let from = |k: usize| y - y % NOW[k][1];
            // This round may not have come so far down.
            let missing = |r: usize| r >= y0 && (r - y0) % dy == 0 && (r - y0) / dy >= self.y;
            let k = if !missing(from(self.round)) { self.round } else if self.round > 0 { self.round - 1 } else { continue };
            for x in 0..w { self.p.px[y * w + x] = self.p.px[from(k) * w + x - x % NOW[k][0]]; }
        }
    }
    fn draw(&mut self) {
        let ([x0, y0, dx, dy], (n, _), d) = (self.round(), self.dots(), self.f.depth);
        let l = &self.line[1..];
        let row = &mut self.p.px[(y0 + self.y * dy) * self.f.w..][..self.f.w];
        let to = row[x0..].iter_mut().step_by(dx).take(n);
        let (colours, clear) = (&self.colours, self.clear);
        let rgb = |a: u8, r: u8, g: u8, b: u8| u32::from_be_bytes([a, r, g, b]);
        let two = |c: &[u8], i: usize| u16::from_be_bytes([c[2 * i], c[2 * i + 1]]);
        let byte = |v: u16| ((v as u32 * 255 + 32895) >> 16) as u8;
        let seen = |is: bool| if is { 0 } else { 255 };
        match (self.f.kind, d) {
            (0 | 3, 1..=8) => for (x, o) in to.enumerate() {
                let v = (l[x * d / 8] >> (8 - d - x * d % 8)) as usize & ((1 << d) - 1);
                *o = if self.f.kind == 3 { colours.get(v).copied().unwrap_or(BLACK) } else { let g = (v * 255 / ((1 << d) - 1)) as u8; rgb(seen(clear.is_some_and(|c| c[0] as usize == v)), g, g, g) };
            },
            (0, _) => for (o, c) in to.zip(l.chunks_exact(2)) { let v = two(c, 0); rgb_grey(o, seen(clear.is_some_and(|t| t[0] == v)), byte(v)); },
            (2, 8) => for (o, c) in to.zip(l.chunks_exact(3)) { *o = rgb(seen(clear == Some([c[0] as u16, c[1] as u16, c[2] as u16])), c[0], c[1], c[2]); },
            (2, _) => for (o, c) in to.zip(l.chunks_exact(6)) { let v = [two(c, 0), two(c, 1), two(c, 2)]; *o = rgb(seen(clear == Some(v)), byte(v[0]), byte(v[1]), byte(v[2])); },
            (4, 8) => for (o, c) in to.zip(l.chunks_exact(2)) { rgb_grey(o, c[1], c[0]); },
            (4, _) => for (o, c) in to.zip(l.chunks_exact(4)) { rgb_grey(o, byte(two(c, 1)), byte(two(c, 0))); },
            (_, 8) => for (o, c) in to.zip(l.chunks_exact(4)) { *o = rgb(c[3], c[0], c[1], c[2]); },
            _ => for (o, c) in to.zip(l.chunks_exact(8)) { *o = rgb(byte(two(c, 3)), byte(two(c, 0)), byte(two(c, 1)), byte(two(c, 2))); },
        }
    }
}
fn rgb_grey(o: &mut u32, a: u8, g: u8) { *o = u32::from_be_bytes([a, g, g, g]); }

pub fn read(b: &[u8], room: usize) -> Result<Picture, &'static str> {
    let f = head(b).ok_or(DAMAGED)?;
    let mut r = Rows { f, p: Picture::new(f.w, f.h, room)?, colours: vec![], clear: None, round: 0, y: 0, line: vec![], before: vec![], have: 0 };
    let mut at = 33;
    while let Some(h) = b.get(at..at + 8) {
        let n = u32::from_be_bytes([h[0], h[1], h[2], h[3]]) as usize;
        let c = &b[at + 8..b.len().min(at + 8 + n)];
        let sum = b.get(at + 8 + n..at + 12 + n).map(|s| squeeze::crc32(&b[at + 4..at + 8 + n]).to_be_bytes() == *s);
        match &h[4..] {
            b"IDAT" if sum == Some(false) => break,
            b"PLTE" if sum != Some(true) => return Err(DAMAGED),
            b"IDAT" | b"PLTE" | b"IEND" => {}
            // Whoever doesn't know such a piece can't show the picture.
            k if k[0] & 32 == 0 => return Err(DAMAGED),
            _ if sum != Some(true) => { at += 12 + n; continue; }
            _ => {}
        }
        match &h[4..] {
            b"PLTE" => r.colours = c.chunks_exact(3).take(256).map(|c| u32::from_be_bytes([0xFF, c[0], c[1], c[2]])).collect(),
            b"tRNS" if f.kind == 3 => for (o, a) in r.colours.iter_mut().zip(c) { *o = *o & 0xFF_FFFF | (*a as u32) << 24; },
            b"tRNS" => { let v = |i: usize| c.get(2 * i..2 * i + 2).map_or(0, |c| u16::from_be_bytes([c[0], c[1]])); if c.len() >= 2 { r.clear = Some([v(0), v(1), v(2)]); } }
            b"IEND" => break,
            _ => {}
        }
        at += 12 + n;
    }
    if f.kind == 3 && r.colours.is_empty() { return Err(DAMAGED); }
    r.begin();
    // The data, up to where the look at the pieces above ended. They are looked for again and not kept in a list: there can be ten million in a file, of one byte each.
    let (end, mut next) = (at, 33);
    let mut data = std::iter::from_fn(|| loop {
        if next >= end { return None; }
        let (h, from) = (b.get(next..next + 8)?, next + 8);
        let n = u32::from_be_bytes([h[0], h[1], h[2], h[3]]) as usize;
        next = from + n + 4;
        if &h[4..] == b"IDAT" { return Some(&b[from..b.len().min(from + n)]); }
    });
    // What came before a mistake is drawn.
    let _ = squeeze::zlib_in_parts(&mut data, &mut |b| r.take(b));
    if r.round == 0 && r.y == 0 { return Err(DAMAGED); }
    if f.lines && !r.p.whole { r.coarse(); }
    Ok(r.p)
}
