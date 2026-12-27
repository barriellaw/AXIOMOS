//! Drawing for the X11 server: pictures and what they may cost, drawing contexts, lines, shapes, text and colours.
//! Every shape becomes rows of pixels, and one function puts a row where the clipping lets it.
use std::{cell::{Cell, RefCell}, collections::HashSet, rc::Rc};
use crate::proto::*;

// ---- what memory a program may use ----
/// Counts bytes for one program and for all of them together.
#[derive(Clone)]
pub struct Meter { own: Rc<Cell<usize>>, all: Rc<Cell<usize>>, most: usize, most_all: usize }
/// Bytes that count until this is dropped.
pub struct Charge { n: usize, own: Rc<Cell<usize>>, all: Rc<Cell<usize>> }
impl Meter {
    pub fn new(most: usize, most_all: usize) -> Meter { Meter { own: Rc::default(), all: Rc::default(), most, most_all } }
    /// For another program, sharing what all of them may use.
    pub fn another(&self) -> Meter { Meter { own: Rc::default(), ..self.clone() } }
    pub fn take(&self, n: usize) -> Res<Charge> {
        let (own, all) = (self.own.get().saturating_add(n), self.all.get().saturating_add(n));
        if own > self.most || all > self.most_all { return Err((ALLOC, 0)); }
        (self.own.set(own), self.all.set(all));
        Ok(Charge { n, own: self.own.clone(), all: self.all.clone() })
    }
    /// More of the same, to be given back together.
    pub fn more(&self, c: &mut Charge, n: usize) -> Res { let mut e = self.take(n)?; c.n += std::mem::take(&mut e.n); Ok(()) }
    pub fn used(&self) -> (usize, usize) { (self.own.get(), self.all.get()) }
}
impl Drop for Charge { fn drop(&mut self) { self.own.set(self.own.get() - self.n); self.all.set(self.all.get() - self.n); } }
/// Memory for `n` things, or the error for having none.
pub fn room<T: Clone>(n: usize, v: T) -> Res<Vec<T>> { let mut b = Vec::new(); b.try_reserve_exact(n).map_err(|_| (ALLOC, 0))?; b.resize(n, v); Ok(b) }

/// Pixels, one number each whatever the depth.
pub struct Picture { pub w: i32, pub h: i32, pub depth: u8, pub px: Vec<u32>, _cost: Charge }
pub type Pix = Rc<RefCell<Picture>>;
impl Picture {
    pub fn new(m: &Meter, w: i32, h: i32, depth: u8) -> Res<Picture> {
        let n = w as usize * h as usize;
        let cost = m.take(n * 4)?;
        Ok(Picture { w, h, depth, px: room(n, 0)?, _cost: cost })
    }
    pub fn at(&self, x: i32, y: i32) -> Option<u32> { if x < 0 || y < 0 || x >= self.w || y >= self.h { None } else { self.px.get((y * self.w + x) as usize).copied() } }
    /// The pixel when the picture is repeated in every direction.
    fn tiled(&self, x: i32, y: i32) -> u32 { self.at(x.rem_euclid(self.w), y.rem_euclid(self.h)).unwrap_or(0) }
}
pub fn bits(depth: u8) -> u32 { match depth { 1 => 1, 24 => 0xFF_FFFF, _ => !0 } }

// ---- drawing contexts ----
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Rect { pub x: i32, pub y: i32, pub w: i32, pub h: i32 }
impl Rect {
    pub fn new(x: i32, y: i32, w: i32, h: i32) -> Rect { Rect { x, y, w, h } }
    pub fn and(self, o: Rect) -> Rect { let (x, y) = (self.x.max(o.x), self.y.max(o.y)); Rect { x, y, w: (self.x + self.w).min(o.x + o.w) - x, h: (self.y + self.h).min(o.y + o.h) - y } }
    pub fn empty(self) -> bool { self.w <= 0 || self.h <= 0 }
    pub fn has(self, x: i32, y: i32) -> bool { x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h }
    /// The smallest one around both.
    pub fn with(self, o: Rect) -> Rect {
        if self.empty() { return o; }
        if o.empty() { return self; }
        let (x, y) = (self.x.min(o.x), self.y.min(o.y));
        Rect { x, y, w: (self.x + self.w).max(o.x + o.w) - x, h: (self.y + self.h).max(o.y + o.h) - y }
    }
}
#[derive(Clone)]
pub enum Clip { None, Rects(Rc<(Vec<Rect>, Charge)>), Mask(Pix) }
#[derive(Clone)]
pub struct Gc {
    pub depth: u8, pub how: u8, pub planes: u32, pub fg: u32, pub bg: u32, pub width: i32, pub line: u8, pub cap: u8, pub join: u8, pub fill: u8, pub winding: bool,
    pub tile: Option<Pix>, pub stipple: Option<Pix>, pub from: (i32, i32), pub inside: bool, pub tells: bool, pub clip_at: (i32, i32), pub clip: Clip, pub dash_at: i32, pub dashes: Rc<[u8]>, pub pie: bool,
}
impl Gc {
    pub fn new(depth: u8) -> Gc {
        Gc { depth, how: 3, planes: !0, fg: 0, bg: 1, width: 0, line: 0, cap: 1, join: 0, fill: 0, winding: false, tile: None, stipple: None, from: (0, 0), inside: false, tells: true, clip_at: (0, 0), clip: Clip::None, dash_at: 0, dashes: Rc::new([4]), pie: true }
    }
    /// The same with a plain colour, which is how pictures and backgrounds are put.
    pub fn plain(&self, fg: u32) -> Gc { Gc { fg, fill: 0, ..self.clone() } }
}
/// The sixteen ways of putting a pixel on another.
fn rule(how: u8, s: u32, d: u32) -> u32 {
    match how { 0 => 0, 1 => s & d, 2 => s & !d, 3 => s, 4 => !s & d, 5 => d, 6 => s ^ d, 7 => s | d, 8 => !(s | d), 9 => !(s ^ d), 10 => !d, 11 => s | !d, 12 => !s, 13 => !s | d, 14 => !(s & d), _ => !0 }
}

// ---- where to draw ----
/// Which window each pixel of a top-level window belongs to, and the windows that count as this one.
pub struct Seen<'a> { owner: &'a [u32], id: u32, more: Option<Family> }
impl<'a> Seen<'a> {
    pub fn new(owner: &'a [u32], id: u32, more: Option<Family>) -> Self { Seen { owner, id, more } }
    /// What asking cost since this was last called.
    pub fn cost(&self) -> usize { self.more.as_ref().map_or(0, |m| m.2.take() * 12) }
    pub fn is(&self, i: usize) -> bool { self.owner.get(i).is_some_and(|o| *o == self.id || self.more.as_ref().is_some_and(|m| m.has(*o))) }
}
/// Windows, asked for once a pixel. The next pixel is nearly always the same one's, so the last answer is kept.
pub struct Family(HashSet<u32>, Cell<(u32, bool)>, /** How often it wasn't. */ Cell<usize>);
impl Family {
    pub fn new(ids: impl Iterator<Item = u32>) -> Family { Family(ids.collect(), Cell::new((0, false)), Cell::new(0)) }
    pub fn len(&self) -> usize { self.0.len() }
    pub fn has(&self, id: u32) -> bool { let last = self.1.get(); if last.0 == id { return last.1; } let is = self.0.contains(&id); self.1.set((id, is)); self.2.set(self.2.get() + 1); is }
}
/// The pixels being drawn on. `at` is where the drawable begins in them, `size` how large it is, and `work` counts what this costs.
pub struct Target<'a> { pub px: &'a mut [u32], pub stride: i32, pub at: (i32, i32), pub size: (i32, i32), pub depth: u8, pub seen: Option<Seen<'a>>, pub work: &'a mut u64 }
/// One request may cost this much before the program that sent it is let go.
pub const TOO_MUCH: u64 = 1 << 28;
/// More corners in one request aren't believed.
pub const CORNERS: usize = 1 << 18;
/// A longer pattern of dashes isn't either.
pub const DASHES: usize = 256;
/// Points that are counted from one another go no further than this, so that sums of them always fit.
pub const FAR: i32 = 1 << 24;
pub fn step(at: (i32, i32), x: i32, y: i32) -> (i32, i32) { (at.0.saturating_add(x).clamp(-FAR, FAR), at.1.saturating_add(y).clamp(-FAR, FAR)) }
fn spend(work: &mut u64, n: usize) -> Res { *work += n as u64 + 1; if *work > TOO_MUCH { Err(TIRED) } else { Ok(()) } }
/// The error for that. It never goes to the program.
pub const TIRED: No = (0, 0);
impl Target<'_> {
    pub fn costs(&mut self, n: usize) -> Res { spend(self.work, n) }
    /// The part of the drawable that is really there.
    pub fn bounds(&self) -> Rect { Rect::new(0, 0, self.size.0, self.size.1).and(Rect::new(-self.at.0, -self.at.1, self.stride, if self.stride > 0 { (self.px.len() / self.stride as usize) as i32 } else { 0 })) }
    /// Puts pixels from `x0` up to `x1` in a row. `colour` gives each one's colour, or none where nothing is drawn.
    fn row(&mut self, g: &Gc, y: i32, x0: i32, x1: i32, colour: &mut dyn FnMut(i32) -> Option<u32>) -> Res {
        let b = self.bounds();
        if y < b.y || y >= b.y + b.h { return self.costs(0); }
        let (x0, x1) = (x0.max(b.x), x1.min(b.x + b.w));
        let one = [Rect::new(x0 - g.clip_at.0, y - g.clip_at.1, x1 - x0, 1)];
        let list = match &g.clip { Clip::Rects(r) => &r.0[..], _ => &one[..] };
        self.costs(list.len())?;
        let (all, mask) = (bits(self.depth), g.planes & bits(self.depth));
        let hole = if let Clip::Mask(p) = &g.clip { Some(p.borrow()) } else { None };
        for r in list {
            let cy = y - g.clip_at.1;
            if cy < r.y || cy >= r.y + r.h { continue; }
            let (a, z) = (x0.max(r.x + g.clip_at.0), x1.min(r.x + r.w + g.clip_at.0));
            if a >= z { continue; }
            self.costs((z - a) as usize)?;
            let start = (y + self.at.1) as usize * self.stride as usize + (a + self.at.0) as usize;
            for x in a..z {
                let i = start + (x - a) as usize;
                if self.seen.as_ref().is_some_and(|s| !s.is(i)) || hole.as_ref().is_some_and(|h| h.at(x - g.clip_at.0, cy) != Some(1)) { continue; }
                let (Some(s), Some(d)) = (colour(x), self.px.get_mut(i)) else { continue };
                *d = (rule(g.how, s, *d) & mask | *d & !mask) & all;
            }
            let more = self.seen.as_ref().map_or(0, |s| s.cost());
            self.costs(more)?;
        }
        Ok(())
    }
    /// A row in the context's colour, tile or stipple.
    pub fn span(&mut self, g: &Gc, y: i32, x0: i32, x1: i32) -> Res {
        if x0 >= x1 { return self.costs(0); }
        let (ox, oy) = g.from;
        // Finding the place in a pattern takes longer than the pixel does.
        if g.fill != 0 { let b = self.bounds(); self.costs((x1.min(b.x + b.w) - x0.max(b.x)).max(0) as usize * 2)?; }
        match (g.fill, &g.tile, &g.stipple) {
            (1, Some(t), _) => { let t = t.borrow(); self.row(g, y, x0, x1, &mut |x| Some(t.tiled(x - ox, y - oy))) }
            (2 | 3, _, Some(t)) => { let t = t.borrow(); self.row(g, y, x0, x1, &mut |x| if t.tiled(x - ox, y - oy) & 1 == 1 { Some(g.fg) } else if g.fill == 3 { Some(g.bg) } else { None }) }
            _ => self.row(g, y, x0, x1, &mut |_| Some(g.fg)),
        }
    }
    pub fn rect(&mut self, g: &Gc, r: Rect) -> Res {
        let c = r.and(self.bounds());
        self.costs(0)?;
        for y in c.y..c.y + c.h.max(0) { self.span(g, y, c.x, c.x + c.w)?; }
        Ok(())
    }
    /// Pixels from elsewhere, `from(x, y)` with 0, 0 at the corner of `r`. None leaves what is there.
    pub fn picture(&mut self, g: &Gc, r: Rect, mut from: impl FnMut(i32, i32) -> Option<u32>) -> Res {
        let c = r.and(self.bounds());
        self.costs(0)?;
        for y in c.y..c.y + c.h.max(0) { self.row(g, y, c.x, c.x + c.w, &mut |x| from(x - r.x, y - r.y))?; }
        Ok(())
    }
    /// Pixels collected in a mask, each drawn once.
    fn stamp(&mut self, g: &Gc, m: &Stamp) -> Res {
        for y in 0..m.r.h {
            let mut x = 0;
            while x < m.r.w {
                // Most of it is empty as a rule, so that goes 64 at a time.
                let i = m.i(x, y);
                if m.bits.get(i / 64).is_none_or(|b| *b == 0) { x += 64 - (i % 64) as i32; continue; }
                if !m.get(x, y) { x += 1; continue; }
                let a = x;
                while x < m.r.w && m.get(x, y) { x += 1; }
                self.span(g, y + m.r.y, a + m.r.x, x + m.r.x)?;
            }
        }
        Ok(())
    }
    /// The pixels inside a shape, whose corners may lie between pixels. A pixel on a left or upper edge is inside.
    pub fn polygon(&mut self, g: &Gc, p: &[(f64, f64)]) -> Res {
        let b = self.bounds();
        inside(p, g.winding, b, self, Target::costs, &mut |t, y, a, z| t.span(g, y, a, z))
    }

    // ---- lines ----
    /// Lines from point to point. Pixels where they meet are drawn once.
    pub fn lines(&mut self, g: &Gc, p: &[(i32, i32)]) -> Res {
        let (Some(first), Some(last)) = (p.first(), p.last()) else { return Ok(()) };
        // Joins of nearly parallel lines stick out as far as the miter limit lets them, about eleven times half the width.
        let out = if g.width > 0 { g.width * 6 + 2 } else { 1 };
        let around = p.iter().fold(Rect::new(first.0, first.1, 1, 1), |r, q| r.with(Rect::new(q.0, q.1, 1, 1)));
        self.costs(64)?;
        let r = Rect::new(around.x - out, around.y - out, around.w + 2 * out, around.h + 2 * out).and(self.bounds());
        if r.empty() { return self.costs(p.len()); }
        let closed = p.len() > 2 && first == last;
        let parts = if g.line == 0 { vec![(true, p.iter().map(|q| (q.0 as f64, q.1 as f64)).collect(), closed)] } else { dashes(g, p, self.work)? };
        for on in [false, true] {
            if !on && g.line != 2 { continue; }
            self.costs(r.w as usize * r.h as usize / 8)?;
            let mut m = Stamp::new(r)?;
            for (_, q, closed) in parts.iter().filter(|d| d.0 == on) {
                if g.width == 0 { for (i, s) in q.windows(2).enumerate() { thin(&mut m, s[0], s[1], g.cap != 0 || i + 2 < q.len() || *closed, self.work)?; } if let [a] = q[..] { m.dot(a.0.round() as i32, a.1.round() as i32); } }
                else { wide(&mut m, g, q, *closed, self.work)?; }
            }
            if on { self.stamp(g, &m)?; } else { self.stamp(&Gc { fg: g.bg, ..g.clone() }, &m)?; }
        }
        Ok(())
    }

    // ---- arcs ----
    /// `v` is x, y, width, height, and the angles where it begins and how far it goes, in 64ths of a degree.
    pub fn arc(&mut self, g: &Gc, v: [i32; 6], filled: bool) -> Res {
        let [x, y, w, h, from, far] = v;
        let (w, h) = (w & 0xFFFF, h & 0xFFFF);
        let half = if filled { 0.0 } else { g.width as f64 / 2.0 };
        let (cx, cy, rx, ry) = (x as f64 + w as f64 / 2.0, y as f64 + h as f64 / 2.0, w as f64 / 2.0, h as f64 / 2.0);
        let out = half.ceil() as i32 + 1;
        let r = Rect::new(x - out, y - out, w + 2 * out + 1, h + 2 * out + 1).and(self.bounds());
        if r.empty() || far == 0 { return self.costs(0); }
        self.costs(r.w as usize * r.h as usize / 8)?;
        let (from, far) = if far < 0 { (from as f64 + far as f64, -far as f64) } else { (from as f64, far as f64) };
        let (from, far) = ((from / 64.0).to_radians(), (far / 64.0).to_radians());
        let whole = far >= std::f64::consts::TAU - 1e-9;
        let point = |t: f64| (cx + rx * t.cos(), cy - ry * t.sin());
        let mut m = Stamp::new(r)?;
        if !filled && g.width == 0 {
            // Dots so close together that no pixel is missed.
            let n = (((w + h) as f64 * 2.0 * far / std::f64::consts::TAU.min(far.max(0.1))).ceil() as usize).clamp(8, 1 << 19);
            self.costs(n)?;
            for i in 0..=n { let (px, py) = point(from + far.min(std::f64::consts::TAU) * i as f64 / n as f64); m.dot((px + 1e-9).round() as i32, (py + 1e-9).round() as i32); }
            return self.stamp(g, &m);
        }
        let within = |t: f64| whole || (t - from).rem_euclid(std::f64::consts::TAU) <= far + 1e-9;
        let (a, b) = (point(from), point(from + far));
        // How far an ellipse reaches to both sides of its middle in a row.
        let reach = |rx: f64, ry: f64, dy: f64| if rx <= 0.0 || ry <= 0.0 || dy.abs() > ry { None } else { Some(rx * (1.0 - (dy / ry).powi(2)).max(0.0).sqrt()) };
        for py in r.y..r.y + r.h {
            // Only pixels near the shape are looked at closely, with one to spare: not those outside it or in its hole.
            let dy = py as f64 - cy;
            let Some(o) = reach(rx + half, ry + half, dy) else { self.costs(8)?; continue };
            let (a0, z0) = (r.x.max((cx - o).floor() as i32 - 1), (r.x + r.w).min((cx + o).ceil() as i32 + 2));
            let hole = if filled { None } else { reach(rx - half, ry - half, dy) }.map_or((z0, z0), |i| ((cx - i).ceil() as i32 + 1, (cx + i).floor() as i32 - 1));
            let (a1, z1) = if hole.0 < hole.1 { (hole.0.clamp(a0, z0.max(a0)), hole.1.clamp(a0, z0.max(a0))) } else { (z0, z0) };
            self.costs(8 + ((a1 - a0).max(0) + (z0 - z1).max(0)) as usize * if whole { 6 } else { 16 })?;
            for px in (a0..a1).chain(z1..z0) {
                let (dx, dy) = (px as f64 - cx, py as f64 - cy);
                let far_out = |rx: f64, ry: f64| if rx <= 0.0 || ry <= 0.0 { f64::MAX } else { (dx / rx).powi(2) + (dy / ry).powi(2) };
                let o = far_out(rx + half, ry + half);
                // On the very edge, the right and lower sides are outside, as for rectangles.
                if o > 1.0 || o == 1.0 && (dx > 0.0 || dx == 0.0 && dy > 0.0) { continue; }
                if !filled && far_out(rx - half, ry - half) < 1.0 { continue; }
                let turned = (-dy / ry.max(1e-9)).atan2(dx / rx.max(1e-9));
                let yes = if whole { true } else if !filled || g.pie { within(turned) } else {
                    // Cut off by a straight line from one end to the other: on the arc's side of it.
                    let side = (b.0 - a.0) * (py as f64 - a.1) - (b.1 - a.1) * (px as f64 - a.0);
                    side >= 0.0
                };
                if yes { m.dot(px, py); }
            }
        }
        self.stamp(g, &m)
    }

    // ---- text ----
    /// Letters of one width with their base line at `y`. With `solid`, their cells are filled first.
    pub fn text(&mut self, f: &Font, g: &Gc, x: i32, y: i32, s: &[u8], solid: bool) -> Res {
        if solid { self.rect(&Gc { how: 3, ..g.plain(g.bg) }, Rect::new(x, y - f.up, s.len() as i32 * f.w, f.h))?; }
        let g = if solid { &Gc { how: 3, ..g.plain(g.fg) } } else { g };
        let b = self.bounds();
        for (i, c) in s.iter().enumerate() {
            let at = Rect::new(x + i as i32 * f.w, y - f.up, f.w, f.h);
            self.costs(0)?;
            if at.and(b).empty() { continue; }
            for r in 0..f.h {
                let mut c0 = 0;
                while c0 < f.w {
                    let a = c0;
                    while c0 < f.w && f.ink(*c, c0, r) { c0 += 1; }
                    if c0 > a { self.span(g, at.y + r, at.x + a, at.x + c0)?; } else { c0 += 1; }
                }
            }
        }
        Ok(())
    }
}

/// Pixels that are to be drawn, one bit each, for the part `r` of a drawable.
struct Stamp { r: Rect, bits: Vec<u64> }
impl Stamp {
    fn new(r: Rect) -> Res<Stamp> { Ok(Stamp { r, bits: room((r.w as usize * r.h as usize).div_ceil(64), 0)? }) }
    fn i(&self, x: i32, y: i32) -> usize { y as usize * self.r.w as usize + x as usize }
    fn get(&self, x: i32, y: i32) -> bool { let i = self.i(x, y); self.bits.get(i / 64).is_some_and(|b| b >> (i % 64) & 1 == 1) }
    fn dot(&mut self, x: i32, y: i32) { if self.r.has(x, y) { let i = self.i(x - self.r.x, y - self.r.y); if let Some(b) = self.bits.get_mut(i / 64) { *b |= 1 << (i % 64); } } }
    fn row(&mut self, y: i32, a: i32, z: i32) { for x in a.max(self.r.x)..z.min(self.r.x + self.r.w) { self.dot(x, y); } }
}
/// Calls `f` with each row of pixels inside a shape, one by one: there may be more of them than fit in memory.
fn inside<T>(p: &[(f64, f64)], winding: bool, b: Rect, to: &mut T, costs: fn(&mut T, usize) -> Res, f: &mut dyn FnMut(&mut T, i32, i32, i32) -> Res) -> Res {
    let Some(last) = p.last() else { return Ok(()) };
    costs(to, p.len())?;
    let (lo, hi) = p.iter().fold((f64::MAX, f64::MIN), |(a, z), q| (a.min(q.1), z.max(q.1)));
    let mut cuts: Vec<(f64, i32)> = vec![];
    for y in (lo.ceil() as i32).max(b.y)..(hi.ceil() as i32).min(b.y + b.h) {
        costs(to, p.len())?;
        cuts.clear();
        let fy = y as f64;
        let mut from = last;
        for q in p {
            // Multiplied before it is divided, so that a crossing right on a pixel comes out exact.
            if (from.1 <= fy) != (q.1 <= fy) { cuts.push((from.0 + (fy - from.1) * (q.0 - from.0) / (q.1 - from.1), if q.1 > from.1 { 1 } else { -1 })); }
            from = q;
        }
        // Putting them in order is most of the work when there are many.
        costs(to, cuts.len() * 40)?;
        cuts.sort_unstable_by(|a, b| a.0.total_cmp(&b.0));
        let mut turns = 0;
        for c in cuts.windows(2) {
            turns += if winding { c[0].1 } else { 1 };
            if winding && turns != 0 || !winding && turns % 2 == 1 { let (a, z) = ((c[0].0.ceil() as i32).max(b.x), (c[1].0.ceil() as i32).min(b.x + b.w)); if a < z { f(to, y, a, z)?; } }
        }
    }
    Ok(())
}
/// A line one pixel wide. `end`: whether the last pixel is drawn too.
fn thin(m: &mut Stamp, a: (f64, f64), z: (f64, f64), end: bool, work: &mut u64) -> Res {
    let (x0, y0, x1, y1) = (a.0.round() as i64, a.1.round() as i64, z.0.round() as i64, z.1.round() as i64);
    let (dx, dy) = ((x1 - x0).abs(), (y1 - y0).abs());
    let n = dx.max(dy);
    spend(work, n as usize)?;
    let (sx, sy) = ((x1 - x0).signum(), (y1 - y0).signum());
    let (long, short) = (n.max(1), dx.min(dy));
    // A tie goes to the side a line drawn the other way would take, so that both draw the same pixels.
    let mut e = 2 * short - long - if dx >= dy { (sy > 0) as i64 } else { (sx > 0) as i64 };
    let (mut x, mut y) = (x0, y0);
    for i in 0..=n {
        if i < n || end || n == 0 { m.dot(x as i32, y as i32); }
        let side = e >= 0;
        if side { e -= 2 * long; }
        e += 2 * short;
        if dx >= dy { x += sx; if side { y += sy; } } else { y += sy; if side { x += sx; } }
    }
    Ok(())
}
fn wide(m: &mut Stamp, g: &Gc, p: &[(f64, f64)], closed: bool, work: &mut u64) -> Res {
    let half = g.width as f64 / 2.0;
    let b = m.r;
    let fill = |m: &mut Stamp, q: &[(f64, f64)], work: &mut u64| inside(q, true, b, work, |w, n| spend(w, n), &mut |w, y, a, z| { m.row(y, a, z); spend(w, (z - a) as usize) });
    // The circle for round ends and corners is worked out once, and only put where it can be seen.
    let n = if g.cap == 2 || g.join == 1 { (g.width as usize * 2).clamp(12, 256) } else { 0 };
    spend(work, n * 64)?;
    let ring: Vec<_> = (0..n).map(|i| { let t = i as f64 * std::f64::consts::TAU / n as f64; (half * t.cos(), half * t.sin()) }).collect();
    let round = |m: &mut Stamp, c: (f64, f64), work: &mut u64| {
        if c.0 + half < b.x as f64 || c.1 + half < b.y as f64 || c.0 - half > (b.x + b.w) as f64 || c.1 - half > (b.y + b.h) as f64 { return spend(work, 1); }
        fill(m, &ring.iter().map(|q| (c.0 + q.0, c.1 + q.1)).collect::<Vec<_>>(), work)
    };
    let p: Vec<_> = p.iter().enumerate().filter(|(i, q)| *i == 0 || p.get(i - 1) != Some(q)).map(|(_, q)| *q).collect();
    if let [c] = p[..] {
        // No length at all: only caps that stick out can be seen.
        return match g.cap { 2 => round(m, c, work), 3 => fill(m, &[(c.0 - half, c.1 - half), (c.0 + half, c.1 - half), (c.0 + half, c.1 + half), (c.0 - half, c.1 + half)], work), _ => Ok(()) };
    }
    let along = |a: (f64, f64), z: (f64, f64)| { let l = (z.0 - a.0).hypot(z.1 - a.1); ((z.0 - a.0) / l, (z.1 - a.1) / l) };
    let last = p.len() - 1;
    for (i, s) in p.windows(2).enumerate() {
        let (mut a, mut z, d) = (s[0], s[1], along(s[0], s[1]));
        if g.cap == 3 && !closed { if i == 0 { a = (a.0 - d.0 * half, a.1 - d.1 * half); } if i + 1 == last { z = (z.0 + d.0 * half, z.1 + d.1 * half); } }
        let n = (-d.1 * half, d.0 * half);
        fill(m, &[(a.0 + n.0, a.1 + n.1), (z.0 + n.0, z.1 + n.1), (z.0 - n.0, z.1 - n.1), (a.0 - n.0, a.1 - n.1)], work)?;
    }
    if g.cap == 2 && !closed { round(m, p[0], work)?; round(m, p[last], work)?; }
    let corners = p.windows(3).map(|w| (w[0], w[1], w[2])).chain(if closed && last >= 2 { Some((p[last - 1], p[0], p[1])) } else { None });
    for (a, c, z) in corners {
        if g.join == 1 { round(m, c, work)?; continue; }
        let (d, e) = (along(a, c), along(c, z));
        let turn = d.0 * e.1 - d.1 * e.0;
        if turn == 0.0 { continue; }
        // The two outer corners of the lines that meet, and for a miter the point where their edges would.
        let s = if turn > 0.0 { half } else { -half };
        let (u, v) = ((c.0 + d.1 * s, c.1 - d.0 * s), (c.0 + e.1 * s, c.1 - e.0 * s));
        let cos = d.0 * e.0 + d.1 * e.1;
        // Sharper than 11 degrees, a miter becomes a bevel.
        if g.join == 0 && -cos < 11f64.to_radians().cos() { let t = ((v.0 - u.0) * e.1 - (v.1 - u.1) * e.0) / turn; fill(m, &[c, u, (u.0 + d.0 * t, u.1 + d.1 * t), v], work)?; }
        else { fill(m, &[c, u, v], work)?; }
    }
    Ok(())
}
type Dash = (bool, Vec<(f64, f64)>, bool);
/// Cuts lines into the parts a dash pattern shows and those between them.
fn dashes(g: &Gc, p: &[(i32, i32)], work: &mut u64) -> Res<Vec<Dash>> {
    spend(work, g.dashes.len() * 4)?;
    let list: Vec<f64> = if g.dashes.len() % 2 == 1 { g.dashes.iter().chain(g.dashes.iter()).map(|d| *d as f64).collect() } else { g.dashes.iter().map(|d| *d as f64).collect() };
    let sum: f64 = list.iter().sum();
    if sum <= 0.0 { return Ok(vec![]); }
    let (mut at, mut left) = (0, (g.dash_at as f64).rem_euclid(sum));
    while left >= list[at] { left -= list[at]; at = (at + 1) % list.len(); }
    let mut rest = list[at] - left;
    let mut out: Vec<Dash> = vec![];
    let mut now: Vec<(f64, f64)> = p.first().map(|q| (q.0 as f64, q.1 as f64)).into_iter().collect();
    for s in p.windows(2) {
        let (a, z) = ((s[0].0 as f64, s[0].1 as f64), (s[1].0 as f64, s[1].1 as f64));
        // Thin lines count pixels along the longer way.
        let len = if g.width == 0 { (z.0 - a.0).abs().max((z.1 - a.1).abs()) } else { (z.0 - a.0).hypot(z.1 - a.1) };
        let mut done = 0.0;
        while len - done > rest {
            done += rest;
            // Each is a piece of memory, too, so there can't be more than a hundred thousand.
            spend(work, TOO_MUCH as usize / 100_000)?;
            let q = (a.0 + (z.0 - a.0) * done / len, a.1 + (z.1 - a.1) * done / len);
            // The pixel where one ends is the first of the next.
            let before = (a.0 + (z.0 - a.0) * (done - 1.0) / len, a.1 + (z.1 - a.1) * (done - 1.0) / len);
            now.push(if g.width == 0 { before } else { q });
            out.push((at % 2 == 0, std::mem::replace(&mut now, vec![q]), false));
            at = (at + 1) % list.len();
            rest = list[at];
        }
        rest -= len - done;
        now.push(z);
    }
    out.push((at % 2 == 0, now, false));
    Ok(out)
}

// ---- letters ----
/// The one font: AXIOM's letters of one width.
pub struct Font { data: &'static [u8], pub w: i32, pub h: i32, pub up: i32 }
impl Font {
    pub fn new(data: &'static [u8]) -> Font { let b = |i: usize| data.get(i).copied().unwrap_or(1).max(1) as i32; Font { data, w: b(0), h: b(1), up: b(1) * 14 / 18 } }
    fn ink(&self, c: u8, x: i32, y: i32) -> bool {
        let i = match c { 32..=126 => c as usize - 32, 0xA0 => 0, _ => 31 };
        self.data.get(2 + i * ((self.w * self.h) as usize + 1) + 1 + (y * self.w + x) as usize).is_some_and(|v| *v >= 128)
    }
}

// ---- pictures as bytes ----
fn line(w: i32, bits: i32) -> usize { (w as usize * bits as usize).div_ceil(32) * 4 }
/// Bytes of a picture in a format: 0 and 1 are planes of bits, 2 whole pixels.
pub fn size(format: u8, w: i32, h: i32, depth: u8, planes: u32) -> usize { let one = h as usize * line(w, if format == 2 && depth != 1 { 32 } else { 1 }); if format == 2 { one } else { one * (planes & bits(depth)).count_ones() as usize } }
/// The pixel at a place in a picture a program sent. `left` bits begin every row and mean nothing.
pub fn pixel(b: &[u8], format: u8, w: i32, h: i32, depth: u8, left: i32, x: i32, y: i32) -> u32 {
    if format == 2 && depth != 1 { let i = y as usize * line(w, 32) + x as usize * 4; return b.get(i..i + 4).map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])); }
    let (l, x) = (line(w + left, 1), (x + left) as usize);
    let bit = |plane: usize| b.get(plane * h as usize * l + y as usize * l + x / 8).map_or(0, |b| (b >> (x % 8) & 1) as u32);
    // The highest plane comes first.
    if format == 1 { (0..depth as usize).fold(0, |v, p| v << 1 | bit(p)) } else { bit(0) }
}
/// The bytes for a picture that `at` gives the pixels of.
pub fn bytes(format: u8, w: i32, h: i32, depth: u8, planes: u32, at: impl Fn(i32, i32) -> u32) -> Res<Vec<u8>> {
    let mut out = room(size(format, w, h, depth, planes), 0u8)?;
    let planes = planes & bits(depth);
    if format == 2 && depth != 1 {
        for (y, row) in out.chunks_exact_mut(line(w, 32).max(1)).enumerate() { for (x, p) in row.chunks_exact_mut(4).enumerate() { p.copy_from_slice(&(at(x as i32, y as i32) & planes).to_le_bytes()); } }
        return Ok(out);
    }
    let l = line(w, 1);
    let list: Vec<u32> = if format == 2 { vec![1] } else { (0..32).rev().map(|b| 1 << b).filter(|b| planes & b != 0).collect() };
    for (n, p) in list.iter().enumerate() { for y in 0..h { for x in 0..w { if at(x, y) & planes & p != 0 && let Some(b) = out.get_mut((n * h as usize + y as usize) * l + x as usize / 8) { *b |= 1 << (x % 8); } } } }
    Ok(out)
}

// ---- colours ----
/// The colour with a name, in the way X11 names them. Capital letters and spaces don't matter.
pub fn colour(name: &[u8]) -> Option<u32> {
    let n: String = name.iter().filter(|c| **c != b' ').map(|c| c.to_ascii_lowercase() as char).collect();
    if let Some(h) = n.strip_prefix('#') {
        let v = u64::from_str_radix(h, 16).ok()?;
        let d = match h.len() { 3 => 4, 6 => 8, 9 => 12, 12 => 16, _ => return None };
        let one = |i: u32| { let c = v >> (d * i) & ((1 << d) - 1); (if d == 4 { c << 4 } else { c >> (d - 8) }) as u32 };
        return Some(one(2) << 16 | one(1) << 8 | one(0));
    }
    let n = n.replace("grey", "gray");
    if let Some(p) = n.strip_prefix("gray").and_then(|p| p.parse::<u32>().ok()).filter(|p| *p <= 100) { return Some((p as f64 * 2.55).round() as u32 * 0x010101); }
    // The numbered shades: 1 is the colour at its brightest, 2 to 4 are darker.
    let (base, shade) = match n.as_bytes().last() { Some(c @ b'1'..=b'4') => (&n[..n.len() - 1], c - b'0'), _ => (&n[..], 0) };
    let find = |list: &'static str| list.split_ascii_whitespace().find_map(|e| e.split_once('=').filter(|e| e.0 == base));
    if let Some(v) = ODD.iter().find(|o| o.0 == n) { return Some(v.1); }
    let v = if shade > 0 { find(FIRST) } else { None }.or_else(|| find(NAMES)).and_then(|e| u32::from_str_radix(e.1, 16).ok())?;
    let by = match shade { 2 => 932, 3 => 804, 4 => 545, _ => 1000 };
    Some([16, 8, 0].iter().fold(0, |c, s| c << 8 | ((v >> s & 255) * by + 500) / 1000))
}
const NAMES: &str = "black=000000 white=ffffff red=ff0000 green=00ff00 blue=0000ff yellow=ffff00 cyan=00ffff magenta=ff00ff gray=bebebe
 snow=fffafa ghostwhite=f8f8ff whitesmoke=f5f5f5 gainsboro=dcdcdc floralwhite=fffaf0 oldlace=fdf5e6 linen=faf0e6 antiquewhite=faebd7 papayawhip=ffefd5 blanchedalmond=ffebcd
 bisque=ffe4c4 peachpuff=ffdab9 navajowhite=ffdead moccasin=ffe4b5 cornsilk=fff8dc ivory=fffff0 lemonchiffon=fffacd seashell=fff5ee honeydew=f0fff0 mintcream=f5fffa azure=f0ffff
 aliceblue=f0f8ff lavender=e6e6fa lavenderblush=fff0f5 mistyrose=ffe4e1 darkslategray=2f4f4f dimgray=696969 slategray=708090 lightslategray=778899 lightgray=d3d3d3 darkgray=a9a9a9
 midnightblue=191970 navy=000080 navyblue=000080 cornflowerblue=6495ed darkslateblue=483d8b slateblue=6a5acd mediumslateblue=7b68ee lightslateblue=8470ff mediumblue=0000cd
 royalblue=4169e1 dodgerblue=1e90ff deepskyblue=00bfff skyblue=87ceeb lightskyblue=87cefa steelblue=4682b4 lightsteelblue=b0c4de lightblue=add8e6 powderblue=b0e0e6 darkblue=00008b
 paleturquoise=afeeee darkturquoise=00ced1 mediumturquoise=48d1cc turquoise=40e0d0 lightcyan=e0ffff cadetblue=5f9ea0 darkcyan=008b8b mediumaquamarine=66cdaa aquamarine=7fffd4
 darkgreen=006400 darkolivegreen=556b2f darkseagreen=8fbc8f seagreen=2e8b57 mediumseagreen=3cb371 lightseagreen=20b2aa palegreen=98fb98 springgreen=00ff7f lawngreen=7cfc00
 chartreuse=7fff00 mediumspringgreen=00fa9a greenyellow=adff2f limegreen=32cd32 yellowgreen=9acd32 forestgreen=228b22 olivedrab=6b8e23 lightgreen=90ee90 darkkhaki=bdb76b khaki=f0e68c
 palegoldenrod=eee8aa lightgoldenrodyellow=fafad2 lightyellow=ffffe0 gold=ffd700 lightgoldenrod=eedd82 goldenrod=daa520 darkgoldenrod=b8860b rosybrown=bc8f8f indianred=cd5c5c
 saddlebrown=8b4513 sienna=a0522d peru=cd853f burlywood=deb887 beige=f5f5dc wheat=f5deb3 sandybrown=f4a460 tan=d2b48c chocolate=d2691e firebrick=b22222 brown=a52a2a darkred=8b0000
 darksalmon=e9967a salmon=fa8072 lightsalmon=ffa07a orange=ffa500 darkorange=ff8c00 coral=ff7f50 lightcoral=f08080 tomato=ff6347 orangered=ff4500 hotpink=ff69b4 deeppink=ff1493
 pink=ffc0cb lightpink=ffb6c1 palevioletred=db7093 maroon=b03060 mediumvioletred=c71585 violetred=d02090 violet=ee82ee plum=dda0dd orchid=da70d6 mediumorchid=ba55d3 darkorchid=9932cc
 darkviolet=9400d3 blueviolet=8a2be2 purple=a020f0 mediumpurple=9370db thistle=d8bfd8 darkmagenta=8b008b transparent=000000";
/// Shades that don't follow the rule for the others.
const ODD: [(&str, u32); 3] = [("hotpink2", 0xEE6AA7), ("hotpink3", 0xCD6090), ("hotpink4", 0x8B3A62)];
/// The first of the numbered shades, where it isn't the colour without a number.
const FIRST: &str = "antiquewhite=ffefdb slateblue=836fff royalblue=4876ff steelblue=63b8ff skyblue=87ceff lightskyblue=b0e2ff slategray=c6e2ff lightsteelblue=cae1ff lightblue=bfefff paleturquoise=bbffff
 cadetblue=98f5ff turquoise=00f5ff darkslategray=97ffff darkseagreen=c1ffc1 seagreen=54ff9f palegreen=9aff9a olivedrab=c0ff3e darkolivegreen=caff70 khaki=fff68f lightgoldenrod=ffec8b goldenrod=ffc125
 darkgoldenrod=ffb90f rosybrown=ffc1c1 indianred=ff6a6a sienna=ff8247 burlywood=ffd39b wheat=ffe7ba tan=ffa54f chocolate=ff7f24 firebrick=ff3030 brown=ff4040 salmon=ff8c69 darkorange=ff7f00 coral=ff7256
 hotpink=ff6eb4 pink=ffb5c5 lightpink=ffaeb9 palevioletred=ff82ab maroon=ff34b3 violetred=ff3e96 orchid=ff83fa plum=ffbbff mediumorchid=e066ff darkorchid=bf3eff purple=9b30ff mediumpurple=ab82ff thistle=ffe1ff";
