//! JPEG (ITU-T T.81), baseline and progressive, with 8 bits. Every number is worked out as libjpeg does it, to the last bit, so that there is
//! something to compare with: other readers that are right too differ by up to 97.
use super::{Picture, DAMAGED, JPEG};
use std::num::Wrapping;

/// Where the numbers of a block lie, in the order they are written in.
const ZIGZAG: [u8; 64] = [0, 1, 8, 16, 9, 2, 3, 10, 17, 24, 32, 25, 18, 11, 4, 5, 12, 19, 26, 33, 40, 48, 41, 34, 27, 20, 13, 6, 7, 14, 21, 28,
    35, 42, 49, 56, 57, 50, 43, 36, 29, 22, 15, 23, 30, 37, 44, 51, 58, 59, 52, 45, 38, 31, 39, 46, 53, 60, 61, 54, 47, 55, 62, 63];
/// A picture is drawn in this many rounds at most, and with this many blocks looked at. Ten rounds are usual; a file of a few kilobytes could ask for thousands, each through all of it.
const ROUNDS: usize = 100;
const LOOKS: usize = 20_000_000;

/// Bits from the high end of each byte on, up to the next marker.
struct Bits<'a> { b: &'a [u8], at: usize, hold: u64, n: u32 }
impl Bits<'_> {
    fn fill(&mut self) {
        while self.n <= 56 && self.at < self.b.len() {
            let c = self.b[self.at];
            if c == 0xFF {
                if self.b.get(self.at + 1) != Some(&0) { return; }
                self.at += 1;
            }
            self.at += 1;
            self.hold = self.hold << 8 | c as u64;
            self.n += 8;
        }
    }
    /// The next 16. Beyond the end there are zeros; `skip` notices.
    fn look(&mut self) -> u16 { if self.n < 16 { self.fill(); } if self.n >= 16 { (self.hold >> (self.n - 16)) as u16 } else { (self.hold << (16 - self.n)) as u16 } }
    fn skip(&mut self, n: u32) -> Option<()> { self.n = self.n.checked_sub(n)?; Some(()) }
    /// At most 15.
    fn take(&mut self, n: u32) -> Option<i32> { let v = self.look() as u32 >> (16 - n); self.skip(n)?; Some(v as i32) }
    /// A number of so many bits, of which the smaller half stands for negative ones.
    fn number(&mut self, n: u32) -> Option<i32> { if n == 0 { return Some(0); } let v = self.take(n)?; Some(if v < 1 << (n - 1) { v - (1 << n) + 1 } else { v }) }
    /// Goes to the next marker of those that lie inside a scan, and says which of the 8 it is. None: another one, or the end.
    fn mark(&mut self) -> Option<u8> {
        (self.hold, self.n) = (0, 0);
        loop {
            self.at += self.b.get(self.at..)?.iter().position(|c| *c == 0xFF)?;
            match *self.b.get(self.at + 1)? { m @ 0xD0..=0xD7 => { self.at += 2; return Some(m & 7); } 0 => self.at += 2, 0xFF => self.at += 1, _ => return None }
        }
    }
}

const QUICK: u32 = 9;
/// Codes of up to 16 bits. `quick` answers the short ones: the length above the sign, 0 for "look the slow way".
struct Codes { quick: [u16; 1 << QUICK], ends: [u32; 17], from: [i32; 17], signs: [u8; 256] }
impl Codes {
    fn new(count: &[u8], signs: &[u8]) -> Option<Codes> {
        let mut c = Codes { quick: [0; 1 << QUICK], ends: [0; 17], from: [0; 17], signs: [0; 256] };
        c.signs[..signs.len()].copy_from_slice(signs);
        let (mut code, mut at) = (0u32, 0usize);
        for l in 1..17 {
            let n = count[l - 1] as u32;
            c.from[l] = at as i32 - code as i32;
            if code + n > 1 << l { return None; }
            if l as u32 <= QUICK { for i in 0..n { let s = (code + i) << (QUICK - l as u32); c.quick[s as usize..][..1 << (QUICK - l as u32)].fill((l as u16) << 8 | signs[at + i as usize] as u16); } }
            (code, at) = (code + n, at + n as usize);
            // The first code of 16 bits that is longer than this.
            c.ends[l] = code << (16 - l);
            code <<= 1;
        }
        Some(c)
    }
    fn next(&self, b: &mut Bits) -> Option<u8> {
        let v = b.look();
        let q = self.quick[(v >> (16 - QUICK)) as usize];
        if q != 0 { b.skip(q as u32 >> 8)?; return Some(q as u8); }
        let l = (QUICK as usize + 1..17).find(|l| (v as u32) < self.ends[*l])?;
        b.skip(l as u32)?;
        self.signs.get((self.from[l] + (v as u32 >> (16 - l)) as i32) as usize).copied()
    }
}

type Block = [i16; 64];
/// One of the colours that the picture is made of.
struct Part {
    id: u8, h: usize, v: usize, table: usize,
    /// Its size in dots, and in blocks: with those that only fill up.
    w: usize, tall: usize, across: usize, down: usize,
    before: i32,
    /// The rows of dots of the groups being drawn: the last row of them and this one.
    rows: Vec<u8>,
    /// All of its blocks, when they come in rounds.
    all: Vec<Block>,
    /// How its blocks count, once it began: a later table is for others.
    scale: Option<[u16; 64]>,
}
/// What a scan says about itself.
struct Scan { parts: Vec<(usize, usize, usize)>, from: usize, to: usize, high: u32, low: u32 }

/// Turns a block into dots.
fn dots(b: &Block, scale: &[u16; 64], out: &mut [u8], wide: usize) {
    type N = Wrapping<i32>;
    const fn n(v: i32) -> N { Wrapping(v) }
    fn turn(i: [N; 8], round: i32, by: usize) -> [N; 8] {
        let z = (i[2] + i[6]) * n(4433);
        let (c, d) = (z - i[6] * n(15137), z + i[2] * n(6270));
        let (a, b) = ((i[0] + i[4]) << 13, (i[0] - i[4]) << 13);
        let even = [a + d, b + c, b - c, a - d];
        let (p, q, r, s) = (i[7], i[5], i[3], i[1]);
        let z5 = (p + r + q + s) * n(9633);
        let (z1, z2, z3, z4) = ((p + s) * n(-7373), (q + r) * n(-20995), (p + r) * n(-16069) + z5, (q + s) * n(-3196) + z5);
        let odd = [s * n(12299) + z1 + z4, r * n(25172) + z2 + z3, q * n(16819) + z2 + z4, p * n(2446) + z1 + z3];
        std::array::from_fn(|k| (if k < 4 { even[k] + odd[k] } else { even[7 - k] - odd[7 - k] } + n(round)) >> by)
    }
    if b[1..].iter().all(|c| *c == 0) {
        let v = (((n(b[0] as i32) * n(scale[0] as i32)) + n(4)) >> 3).0.saturating_add(128).clamp(0, 255) as u8;
        for r in 0..8 { out[r * wide..][..8].fill(v); }
        return;
    }
    let mut half = [[n(0); 8]; 8];
    for x in 0..8 {
        let c = turn(std::array::from_fn(|y| n(b[y * 8 + x] as i32) * n(scale[y * 8 + x] as i32)), 1 << 10, 11);
        for y in 0..8 { half[y][x] = c[y]; }
    }
    for y in 0..8 { let r = turn(half[y], 1 << 17, 18); for x in 0..8 { out[y * wide + x] = r[x].0.saturating_add(128).clamp(0, 255) as u8; } }
}

/// The numbers of one block that come in this scan. `run`: how many blocks from here on have none.
fn block(b: &mut Bits, k: &mut Block, s: &Scan, whole: bool, dc: Option<&Codes>, ac: Option<&Codes>, before: &mut i32, run: &mut u32) -> Option<()> {
    if whole || s.from == 0 {
        if s.high > 0 { if b.take(1)? == 1 { k[0] |= 1 << s.low; } }
        else {
            let n = dc?.next(b)? as u32;
            if n > 15 { return None; }
            *before = before.wrapping_add(b.number(n)?);
            k[0] = (*before << s.low) as i16;
        }
        if !whole { return Some(()); }
    }
    let (mut i, to) = (s.from.max(1), s.to);
    if s.high > 0 { return again(b, k, s, ac?, run); }
    if *run > 0 { *run -= 1; return Some(()); }
    let ac = ac?;
    while i <= to {
        let c = ac.next(b)?;
        let (zeros, n) = (c as usize >> 4, c as u32 & 15);
        if n > 0 {
            i += zeros;
            if i > to { return None; }
            k[ZIGZAG[i] as usize] = (b.number(n)? << s.low) as i16;
            i += 1;
        } else if zeros == 15 { i += 16; }
        else { if !whole { *run = (1 << zeros) - 1 + if zeros > 0 { b.take(zeros as u32)? as u32 } else { 0 }; } break; }
    }
    Some(())
}
/// One more bit for numbers that came before, and those that begin with this bit.
fn again(b: &mut Bits, k: &mut Block, s: &Scan, ac: &Codes, run: &mut u32) -> Option<()> {
    let one = 1i16 << s.low;
    let more = |b: &mut Bits, c: &mut i16| -> Option<()> { if b.take(1)? == 1 && *c & one == 0 { *c = c.wrapping_add(if *c > 0 { one } else { -one }); } Some(()) };
    let mut i = s.from;
    if *run == 0 {
        while i <= s.to {
            let c = ac.next(b)?;
            let (mut zeros, mut new) = (c >> 4, 0);
            match c & 15 {
                0 if zeros < 15 => { *run = (1 << zeros) + if zeros > 0 { b.take(zeros as u32)? as u32 } else { 0 }; break; }
                0 => {}
                1 => new = if b.take(1)? == 1 { one } else { -one },
                _ => return None,
            }
            while i <= s.to {
                let c = &mut k[ZIGZAG[i] as usize];
                if *c != 0 { more(b, c)?; } else if zeros == 0 { *c = new; break; } else { zeros -= 1; }
                i += 1;
            }
            i += 1;
        }
    }
    if *run > 0 {
        for i in i..=s.to { let c = &mut k[ZIGZAG[i] as usize]; if *c != 0 { more(b, c)?; } }
        *run -= 1;
    }
    Some(())
}

pub struct Head { pub w: usize, pub h: usize, /** As Exif counts: 1 is upright. */ pub turn: u8 }
struct File<'a> { b: &'a [u8], at: usize, head: Head, parts: Vec<Part>, rounds: bool, tables: [Option<[u16; 64]>; 4], codes: [[Option<Codes>; 4]; 2], every: usize, colour: Option<bool>, jfif: bool, /** Its last marker came. */ ended: bool }
fn two(b: &[u8], at: usize) -> Option<usize> { Some(u16::from_be_bytes(*b.get(at..)?.first_chunk()?) as usize) }

/// How a camera was held, as Exif says.
fn turned(b: &[u8]) -> Option<u8> {
    let b = b.strip_prefix(b"Exif\0\0")?;
    let big = match b.get(..4)? { b"MM\0*" => true, b"II*\0" => false, _ => return None };
    let short = |at: usize| b.get(at..)?.first_chunk().map(|c| if big { u16::from_be_bytes(*c) } else { u16::from_le_bytes(*c) });
    let at = b.get(4..)?.first_chunk().map(|c| if big { u32::from_be_bytes(*c) } else { u32::from_le_bytes(*c) })? as usize;
    let n = short(at)? as usize;
    let e = (0..n).map(|i| at + 2 + i * 12).take_while(|e| *e < b.len()).find(|e| short(*e) == Some(0x112))?;
    (short(e + 2)? == 3).then(|| short(e + 8))?.filter(|t| (1..=8).contains(t)).map(|t| t as u8)
}

impl<'a> File<'a> {
    fn new(b: &'a [u8]) -> File<'a> { File { b, at: 2, head: Head { w: 0, h: 0, turn: 1 }, parts: vec![], rounds: false, tables: [None; 4], codes: Default::default(), every: 0, colour: None, jfif: false, ended: false } }
    /// Reads up to the next scan, whose bits begin at `at`. None: there is no further one.
    fn next(&mut self) -> Result<Option<Scan>, &'static str> {
        loop {
            // Whatever lies between two pieces is passed over, as everybody does.
            let Some(i) = self.b.get(self.at..).and_then(|b| b.iter().position(|c| *c == 0xFF)) else { return Ok(None) };
            self.at += i + 1;
            let Some(kind) = self.b.get(self.at).copied() else { return Ok(None) };
            if kind == 0xFF { continue; }
            self.at += 1;
            if matches!(kind, 0 | 1 | 0xD0..=0xD8) { continue; }
            if kind == 0xD9 { self.ended = true; return Ok(None); }
            let Some(n) = two(self.b, self.at) else { return Ok(None) };
            let Some(p) = self.b.get(self.at + 2..self.at + n) else { return Ok(None) };
            self.at += n;
            match kind {
                0xC0..=0xC2 => self.frame(p, kind == 0xC2)?,
                0xC3 | 0xC5..=0xC7 | 0xC9..=0xCB | 0xCD..=0xCF => return Err(JPEG),
                0xC4 => self.codes(p).ok_or(DAMAGED)?,
                0xDB => self.scales(p).ok_or(DAMAGED)?,
                0xDD => self.every = two(p, 0).ok_or(DAMAGED)?,
                0xE0 if p.starts_with(b"JFIF\0") => self.jfif = true,
                0xE1 if self.head.turn == 1 => self.head.turn = turned(p).unwrap_or(1),
                0xEE if p.starts_with(b"Adobe") => self.colour = p.get(11).map(|t| *t != 0),
                0xDA => return self.scan(p).ok_or(DAMAGED).map(Some),
                _ => {}
            }
        }
    }
    fn frame(&mut self, p: &[u8], rounds: bool) -> Result<(), &'static str> {
        if !self.parts.is_empty() || p.len() < 6 { return Err(DAMAGED); }
        let (h, w, n) = (two(p, 1).ok_or(DAMAGED)?, two(p, 3).ok_or(DAMAGED)?, p[5] as usize);
        if p[0] != 8 || !matches!(n, 1 | 3) || h == 0 { return Err(JPEG); }
        super::fits(w, h)?;
        if p.len() < 6 + 3 * n { return Err(DAMAGED); }
        let mut all: Vec<(u8, usize, usize, usize)> = p[6..6 + 3 * n].chunks(3).map(|c| (c[0], c[1] as usize >> 4, c[1] as usize & 15, c[2] as usize)).collect();
        if all.iter().any(|(_, h, v, t)| !(1..=4).contains(h) || !(1..=4).contains(v) || *t > 3) { return Err(DAMAGED); }
        // How often one alone is taken compares it with nothing.
        if n == 1 { (all[0].1, all[0].2) = (1, 1); }
        let (mh, mv) = self.most(all.iter().map(|a| (a.1, a.2)));
        // Nothing says what lies between two dots then, and nobody else shows these.
        if all.iter().any(|(_, h, v, _)| mh % h != 0 || mv % v != 0) { return Err(JPEG); }
        let (mx, my) = (w.div_ceil(8 * mh), h.div_ceil(8 * mv));
        self.parts = all.into_iter().map(|(id, ph, pv, table)| Part { id, h: ph, v: pv, table, w: (w * ph).div_ceil(mh), tall: (h * pv).div_ceil(mv), across: mx * ph, down: my * pv,
            before: 0, rows: vec![], all: vec![], scale: None }).collect();
        (self.head.w, self.head.h, self.rounds) = (w, h, rounds);
        Ok(())
    }
    fn blocks(&self) -> usize { self.parts.iter().map(|p| p.across * p.down).sum() }
    fn most(&self, all: impl Iterator<Item = (usize, usize)>) -> (usize, usize) { all.fold((1, 1), |a, b| (a.0.max(b.0), a.1.max(b.1))) }
    fn codes(&mut self, mut p: &[u8]) -> Option<()> {
        while !p.is_empty() {
            let (which, count) = (p[0], p.get(1..17)?);
            let n = count.iter().map(|c| *c as usize).sum::<usize>();
            if which & 0xEC != 0 || n > 256 { return None; }
            self.codes[which as usize >> 4][which as usize & 3] = Some(Codes::new(count, p.get(17..17 + n)?)?);
            p = &p[17 + n..];
        }
        Some(())
    }
    fn scales(&mut self, mut p: &[u8]) -> Option<()> {
        while !p.is_empty() {
            let (wide, which) = (p[0] >> 4, p[0] as usize & 15);
            if wide > 1 || which > 3 { return None; }
            let n = 64 << wide;
            let v = p.get(1..1 + n)?;
            let mut t = [0; 64];
            for (i, z) in ZIGZAG.iter().enumerate() { t[*z as usize] = if wide == 1 { two(v, i * 2)? as u16 } else { v[i] as u16 }; }
            self.tables[which] = Some(t);
            p = &p[1 + n..];
        }
        Some(())
    }
    fn scan(&mut self, p: &[u8]) -> Option<Scan> {
        let n = *p.first()? as usize;
        if !(1..=4).contains(&n) || p.len() < 4 + 2 * n { return None; }
        let mut parts = vec![];
        for c in p[1..1 + 2 * n].chunks(2) {
            let i = self.parts.iter().position(|p| p.id == c[0])?;
            if parts.iter().any(|p: &(usize, usize, usize)| p.0 == i) || c[1] & 0xCC != 0 { return None; }
            parts.push((i, c[1] as usize >> 4, c[1] as usize & 3));
        }
        // Ten blocks go together at most.
        if n > 1 && parts.iter().map(|p| self.parts[p.0].h * self.parts[p.0].v).sum::<usize>() > 10 { return None; }
        let q = &p[1 + 2 * n..];
        let s = if self.rounds { Scan { parts, from: q[0] as usize, to: q[1] as usize, high: q[2] as u32 >> 4, low: q[2] as u32 & 15 } } else { Scan { parts, from: 0, to: 63, high: 0, low: 0 } };
        if s.to > 63 || s.from > s.to || s.low > 13 || self.rounds && (s.from == 0) != (s.to == 0) || s.from > 0 && n > 1 { return None; }
        for (i, ..) in &s.parts { let p = &mut self.parts[*i]; if p.scale.is_none() { p.scale = Some(self.tables[p.table]?); } }
        Some(s)
    }
}

/// Where a row of the file goes in a picture that is turned.
struct Turned { p: Picture, first: isize, right: isize, down: isize }
impl Turned {
    fn new(h: &Head, room: usize) -> Result<Turned, &'static str> {
        let (w, t) = (h.w as isize, h.h as isize);
        let p = if h.turn < 5 { Picture::new(h.w, h.h, room)? } else { Picture::new(h.h, h.w, room)? };
        let (first, right, down) = match h.turn { 2 => (w - 1, -1, w), 3 => (w * t - 1, -1, -w), 4 => (w * (t - 1), 1, -w), 5 => (0, t, 1), 6 => (t - 1, t, -1), 7 => (w * t - 1, -t, -1), 8 => (t * (w - 1), -t, 1), _ => (0, 1, w) };
        Ok(Turned { p, first, right, down })
    }
    fn row(&mut self, y: usize, dots: impl Iterator<Item = u32>) {
        let at = self.first + y as isize * self.down;
        if self.right == 1 { for (o, d) in self.p.px[at as usize..].iter_mut().zip(dots) { *o = d; } return; }
        for (x, d) in dots.enumerate() { self.p.px[(at + x as isize * self.right) as usize] = d; }
    }
}

/// One row of a part, as wide as the picture. `group`: the row of groups that was drawn last.
fn stretch(p: &Part, (mh, mv): (usize, usize), y: usize, group: usize, out: &mut [u8]) {
    let end = (group + 2) * 8 * p.v;
    let row = |r: usize| &p.rows[(r + 8 * p.v - group * 8 * p.v) * p.across * 8..][..p.w];
    let r = y * p.v / mv;
    let near = row(r);
    let (twice, beside) = (p.h * 2 == mh, p.v * 2 == mv);
    // Dots in between are mixed, three parts of the nearer one and one of the other. Very narrow pictures are left out, as in libjpeg.
    let far = || row(if y % 2 == 0 { r.saturating_sub(1) } else { (r + 1).min(p.tall - 1).min(end - 8 * p.v - 1) });
    let two = |out: &mut [u8], at: &dyn Fn(usize) -> i32, (a, b): (i32, i32), by: u32| {
        let n = p.w;
        for i in 0..n {
            let v = at(i);
            out[2 * i] = ((v * 3 + at(i.saturating_sub(1)) + a) >> by) as u8;
            if let Some(o) = out.get_mut(2 * i + 1) { *o = ((v * 3 + at((i + 1).min(n - 1)) + b) >> by) as u8; }
        }
    };
    if p.h == mh && p.v == mv { out.copy_from_slice(&near[..out.len()]); }
    else if twice && p.v == mv && p.w > 2 { two(out, &|i| near[i] as i32, (1, 2), 2); }
    else if twice && beside && p.w > 2 { let far = far(); two(out, &|i| near[i] as i32 * 3 + far[i] as i32, (8, 7), 4); }
    else if p.h == mh && beside { let round = 1 + y as i32 % 2; for ((o, a), b) in out.iter_mut().zip(near).zip(far()) { *o = ((*a as i32 * 3 + *b as i32 + round) >> 2) as u8; } }
    else { for (x, o) in out.iter_mut().enumerate() { *o = near[x * p.h / mh]; } }
}

impl File<'_> {
    /// Goes through a scan. Its blocks are kept, or drawn at once when all of the picture is in it. Says whether there were any, and whether none was missing.
    fn go(&mut self, s: &Scan, keep: bool, mut drawn: impl FnMut(&mut [Part], usize, bool)) -> (bool, bool) {
        let alone = s.parts.len() == 1;
        let (mh, mv) = self.most(self.parts.iter().map(|p| (p.h, p.v)));
        let first = &self.parts[s.parts[0].0];
        let (across, down) = if alone { (first.w.div_ceil(8), first.tall.div_ceil(8)) } else { (self.head.w.div_ceil(8 * mh), self.head.h.div_ceil(8 * mv)) };
        let mut b = Bits { b: self.b, at: self.at, hold: 0, n: 0 };
        let (every, whole) = (self.every, !self.rounds);
        // From `next` on there are groups to be read; the ones before were lost. `begun`: the marker before that one was seen.
        let (mut next, mut begun, mut run, mut over, mut any, mut whole_way) = (0, 0, 0, false, false, true);
        for p in &mut self.parts { p.before = 0; }
        // The marker that fits best, when interval `n` should come now.
        let find = |b: &mut Bits, n: usize| loop { let m = b.mark()?; let d = (m as usize).wrapping_sub(n - 1) & 7; if d < 4 { return Some((n + d) * every); } };
        for y in 0..down {
            if !keep { for p in &mut self.parts { let half = p.rows.len() / 2; p.rows.copy_within(half.., 0); p.rows[half..].fill(128); } }
            for x in 0..across {
                let i = y * across + x;
                if over { break; }
                if i < next { continue; }
                if every > 0 && i % every == 0 && i != begun {
                    match find(&mut b, i / every) { Some(n) => (next, begun, run) = (n, n, 0), None => over = true }
                    for p in &mut self.parts { p.before = 0; }
                    if over || i < next { whole_way = false; continue; }
                }
                let mut group = || {
                    for (n, dc, ac) in &s.parts {
                        let p = &mut self.parts[*n];
                        let (h, v) = if alone { (1, 1) } else { (p.h, p.v) };
                        let (dc, ac) = (self.codes[0][*dc].as_ref(), self.codes[1][*ac].as_ref());
                        for (r, c) in (0..v).flat_map(|r| (0..h).map(move |c| (r, c))) {
                            if keep { block(&mut b, &mut p.all[(y * v + r) * p.across + x * h + c], s, whole, dc, ac, &mut p.before, &mut run)?; continue; }
                            let mut k = [0; 64];
                            block(&mut b, &mut k, s, whole, dc, ac, &mut p.before, &mut run)?;
                            let wide = p.across * 8;
                            dots(&k, p.scale.as_ref()?, &mut p.rows[((v + r) * wide + x * h + c) * 8..], wide);
                        }
                    }
                    Some(())
                };
                if group().is_some() { any = true; } else {
                    whole_way = false;
                    // What is damaged ends at the next marker, if there are any.
                    match (every > 0).then(|| find(&mut b, i / every + 1)).flatten() { Some(n) => (next, begun, run) = (n, n, 0), None => over = true }
                    for p in &mut self.parts { p.before = 0; }
                }
            }
            if !keep { drawn(&mut self.parts, y, over || y + 1 == down); }
            if over { break; }
        }
        self.at = b.at;
        (any, whole_way)
    }
}

/// Reads up to the first scan, and says how much memory the blocks take that have to be kept: they come in rounds, or not all colours at once.
fn open(b: &[u8]) -> Result<(File<'_>, Scan, usize), &'static str> {
    let mut f = File::new(b);
    let first = f.next()?;
    if f.parts.is_empty() { return Err(DAMAGED); }
    let first = first.ok_or(DAMAGED)?;
    let keep = f.rounds || first.parts.len() < f.parts.len();
    let kept = if keep { f.blocks() * size_of::<Block>() } else { 0 };
    // The rows that are worked on, too.
    let rows: usize = f.parts.iter().map(|p| p.across * 8 * p.v * 8 * 2).sum();
    if kept + rows + f.head.w * f.head.h * 4 > super::MOST { return Err(super::BIG); }
    Ok((f, first, kept))
}
pub fn head(b: &[u8]) -> Result<Head, &'static str> { open(b).map(|f| f.0.head) }
pub fn read(b: &[u8], room: usize) -> Result<Picture, &'static str> {
    let (mut f, mut s, kept) = open(b)?;
    let keep = kept > 0;
    let mut out = Turned::new(&f.head, room.saturating_sub(kept))?;
    let most = f.most(f.parts.iter().map(|p| (p.h, p.v)));
    let mixed = f.parts.len() == 3 && (f.jfif || f.colour.unwrap_or(!f.parts.iter().map(|p| p.id).eq(*b"RGB")));
    let (w, h) = (f.head.w, f.head.h);
    if keep {
        for p in &mut f.parts { p.all = super::filled([0; 64], p.across * p.down)?; }
    }
    for p in &mut f.parts { p.rows = super::filled(128, p.across * 8 * p.v * 8 * 2)?; }
    let mut lines = vec![vec![0u8; w]; f.parts.len()];
    let mut draw = |parts: &mut [Part], y: usize, last: bool| {
        // The last rows wait for those below them.
        let from = if y == 0 { 0 } else { (y * 8 - 1) * most.1 };
        for y0 in from..if last { h.min((y + 1) * 8 * most.1) } else { ((y + 1) * 8 - 1) * most.1 } {
            for (p, l) in parts.iter().zip(&mut lines) { stretch(p, most, y0, y, l); }
            let l = &lines;
            let rgb = |r: i32, g: i32, b: i32| 0xFF00_0000 | (r.clamp(0, 255) << 16 | g.clamp(0, 255) << 8 | b.clamp(0, 255)) as u32;
            if l.len() < 3 { out.row(y0, l[0].iter().map(|v| 0xFF00_0000 | *v as u32 * 0x01_0101)); }
            else {
                let all = l[0].iter().zip(&l[1]).zip(&l[2]).map(|((a, b), c)| (*a as i32, *b as i32, *c as i32));
                if !mixed { out.row(y0, all.map(|(r, g, b)| rgb(r, g, b))); }
                else { out.row(y0, all.map(|(y, b, r)| { let (b, r) = (b - 128, r - 128); rgb(y + ((91881 * r + 32768) >> 16), y + ((-22554 * b - 46802 * r + 32768) >> 16), y + ((116130 * b + 32768) >> 16)) })); }
            }
        }
    };
    if !keep {
        let (any, whole) = f.go(&s, false, draw);
        out.p.whole = whole;
        return if any { Ok(out.p) } else { Err(DAMAGED) };
    }
    let (mut any, mut whole) = (false, true);
    for _ in 0..ROUNDS.min(LOOKS / f.blocks()) {
        let r = f.go(&s, true, |_, _, _| {});
        (any, whole) = (any | r.0, whole & r.1);
        match f.next() { Ok(Some(n)) => s = n, _ => break }
    }
    if !any { return Err(DAMAGED); }
    whole &= (f.ended || !f.rounds) && f.parts.iter().all(|p| p.scale.is_some());
    let down = h.div_ceil(8 * most.1);
    for y in 0..down {
        for p in &mut f.parts {
            let (half, wide) = (p.rows.len() / 2, p.across * 8);
            p.rows.copy_within(half.., 0);
            let Some(scale) = &p.scale else { continue };
            for (i, k) in p.all[y * p.v * p.across..][..p.v * p.across].iter().enumerate() { dots(k, scale, &mut p.rows[half + (i / p.across * wide + i % p.across) * 8..], wide); }
        }
        draw(&mut f.parts, y, y + 1 == down);
    }
    out.p.whole = whole;
    Ok(out.p)
}
