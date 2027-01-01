//! Drawing: pixels, smooth rounded shapes and text.
use alloc::{boxed::Box, vec, vec::Vec};
use crate::{arch::Global, draw::{self, Glyph}, mem};

/// `data` holds ASCII, ready made. Every other letter is drawn from its strokes when it is first needed, and kept: one place
/// for each letter there is. All letters that aren't there share one, so no program can make this grow.
pub struct Font { data: &'static [u8], pub w: i32, pub h: i32, face: &'static draw::Face, kept: Global<Vec<Option<Box<Glyph>>>> }
static STROKES: &[u8] = include_bytes!(concat!(env!("AXIOM_FONTS"), "/strokes.bin"));
macro_rules! font { ($n:ident, $f:literal) => { pub static $n: Font = { let d: &[u8] = include_bytes!(concat!(env!("AXIOM_FONTS"), "/", $f)); Font { data: d, w: d[0] as i32, h: d[1] as i32, face: &draw::$n, kept: Global::new(Vec::new()) } }; } }
font!(MONO, "mono.bin");
font!(UI, "ui.bin");
font!(BOLD, "bold.bin");
font!(BIG, "big.bin");
impl Font {
    /// Hands a letter over: how far to go on after it, how wide its picture is, and the picture.
    fn with<R>(&self, c: char, f: impl FnOnce(i32, i32, &[u8]) -> R) -> R {
        if let ' '..='~' = c {
            let n = (self.w * self.h) as usize;
            let o = 2 + (c as usize - 32) * (n + 1);
            return f(self.data[o] as i32, self.w, &self.data[o + 1..o + 1 + n]);
        }
        let (i, kept) = (draw::place(STROKES, c), self.kept.get());
        if let Some(Some(g)) = kept.get(i) { return f(g.advance, g.w, &g.dots); }
        let (g, n) = (draw::paint(STROKES, i, self.face), draw::places(STROKES));
        if mem::tight(n * 8 + g.dots.len()) { return f(g.advance, g.w, &g.dots); }
        if kept.is_empty() { kept.resize_with(n, || None); }
        let g = kept[i].insert(Box::new(g));
        f(g.advance, g.w, &g.dots)
    }
    pub fn advance(&self, c: char) -> i32 { self.with(c, |a, _, _| a) }
    pub fn width(&self, s: &str) -> i32 { s.chars().map(|c| self.advance(c)).sum() }
}

pub struct Canvas { pub w: i32, pub h: i32, pub px: Vec<u32> }
pub fn mix(a: u32, b: u32, t: u32) -> u32 {
    if t >= 255 { return b; }
    let rb = ((a & 0xFF00FF) * (255 - t) + (b & 0xFF00FF) * t + 0x800080) >> 8 & 0xFF00FF;
    let g = ((a & 0xFF00) * (255 - t) + (b & 0xFF00) * t + 0x8000) >> 8 & 0xFF00;
    rb | g
}
fn inside([x, y, w, h]: [i32; 4], px: i32, py: i32) -> bool { px >= x && px < x + w && py >= y && py < y + h }
impl Canvas {
    pub fn new(w: i32, h: i32) -> Canvas { Canvas { w, h, px: vec![0; (w * h) as usize] } }
    pub fn dot(&mut self, x: i32, y: i32, c: u32, a: u32) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h { let p = &mut self.px[(y * self.w + x) as usize]; *p = mix(*p, c, a); }
    }
    pub fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) { self.tint(x, y, w, h, c, 255) }
    pub fn tint(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32, a: u32) {
        let (x0, x1) = (x.max(0), (x + w).min(self.w));
        if x0 >= x1 { return; }
        for yy in y.max(0)..(y + h).min(self.h) {
            let row = &mut self.px[(yy * self.w + x0) as usize..(yy * self.w + x1) as usize];
            if a >= 255 { row.fill(c) } else { for p in row { *p = mix(*p, c, a); } }
        }
    }
    /// How much of a corner pixel a rounded corner covers, 0..=255.
    fn corner(dx: i32, dy: i32, r: i32) -> u32 {
        let (a, b) = ((2 * dx + 1) as u64, (2 * dy + 1) as u64);
        (r * 256 + 128 - ((a * a + b * b) << 14).isqrt() as i32).clamp(0, 255) as u32
    }
    pub fn round(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32, a: u32) { self.round_but(x, y, w, h, r, c, a, [0; 4]); }
    /// The same, but not inside `but`: something is going to lie there, and nobody would see it.
    pub fn round_but(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32, a: u32, but: [i32; 4]) {
        let r = r.min(w / 2).min(h / 2);
        self.tint_but(x, y + r, w, h - 2 * r, c, a, but);
        for i in 0..r {
            for (yy, k) in [(y + r - 1 - i, i), (y + h - r + i, i)] {
                self.tint_but(x + r, yy, w - 2 * r, 1, c, a, but);
                for j in 0..r {
                    let v = Self::corner(j, k, r) * a / 255;
                    if v > 0 { for px in [x + r - 1 - j, x + w - r + j] { if !inside(but, px, yy) { self.dot(px, yy, c, v); } } }
                }
            }
        }
    }
    fn tint_but(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32, a: u32, [bx, by, bw, bh]: [i32; 4]) {
        // The rows above it, beside it and below it.
        let (top, end) = (by.clamp(y, y + h.max(0)), (by + bh).clamp(y, y + h.max(0)));
        if bw <= 0 || top >= end { return self.tint(x, y, w, h, c, a); }
        let (left, right) = (bx.clamp(x, x + w.max(0)), (bx + bw).clamp(x, x + w.max(0)));
        self.tint(x, y, w, top - y, c, a);
        self.tint(x, top, left - x, end - top, c, a);
        self.tint(right, top, x + w - right, end - top, c, a);
        self.tint(x, end, w, y + h - end, c, a);
    }
    /// A one-pixel rounded outline.
    pub fn outline(&mut self, x: i32, y: i32, w: i32, h: i32, r: i32, c: u32, a: u32) {
        self.tint(x + r, y, w - 2 * r, 1, c, a);
        self.tint(x + r, y + h - 1, w - 2 * r, 1, c, a);
        self.tint(x, y + r, 1, h - 2 * r, c, a);
        self.tint(x + w - 1, y + r, 1, h - 2 * r, c, a);
        for i in 0..r { for j in 0..r {
            let v = Self::corner(j, i, r).saturating_sub(Self::corner(j, i, r - 1)) * a / 255;
            for (px, py) in [(x + r - 1 - j, y + r - 1 - i), (x + w - r + j, y + r - 1 - i), (x + r - 1 - j, y + h - r + i), (x + w - r + j, y + h - r + i)] { self.dot(px, py, c, v); }
        } }
    }
    pub fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: u32) {
        let n = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
        for i in 0..=n { let (x, y) = (x0 + (x1 - x0) * i / n, y0 + (y1 - y0) * i / n); self.dot(x, y, c, 255); self.dot(x + 1, y, c, 110); }
    }
    pub fn text(&mut self, f: &Font, x: i32, y: i32, s: &str, c: u32) -> i32 {
        let mut x = x;
        for ch in s.chars() { x += self.glyph(f, x, y, ch, c); }
        x
    }
    pub fn glyph(&mut self, f: &Font, x: i32, y: i32, ch: char, c: u32) -> i32 {
        f.with(ch, |adv, w, g| {
            if y + f.h > 0 && y < self.h && x + w > 0 && x < self.w {
                for yy in 0..f.h { for xx in 0..w { let a = g[(yy * w + xx) as usize] as u32; if a > 0 { self.dot(x + xx, y + yy, c, a); } } }
            }
            adv
        })
    }
    pub fn text_clip(&mut self, f: &Font, x: i32, y: i32, max: i32, s: &str, c: u32) {
        if f.width(s) <= max { self.text(f, x, y, s, c); return; }
        let mut x1 = x;
        for ch in s.chars() { let a = f.advance(ch); if x1 + a > x + max - f.width("...") { break; } self.glyph(f, x1, y, ch, c); x1 += a; }
        self.text(f, x1, y, "...", c);
    }
    pub fn centered(&mut self, f: &Font, x: i32, y: i32, w: i32, s: &str, c: u32) { self.text(f, x + (w - f.width(s)) / 2, y, s, c); }
    pub fn blit(&mut self, src: &Canvas, x: i32, y: i32) {
        let (x0, x1) = (x.max(0), (x + src.w).min(self.w));
        if x0 >= x1 { return; }
        for yy in y.max(0)..(y + src.h).min(self.h) {
            let s = ((yy - y) * src.w + x0 - x) as usize;
            let d = (yy * self.w + x0) as usize;
            let n = (x1 - x0) as usize;
            self.px[d..d + n].copy_from_slice(&src.px[s..s + n]);
        }
    }
    /// Like `blit`, but keeps what was behind the two bottom corners, so they look round.
    pub fn blit_rounded(&mut self, src: &Canvas, x: i32, y: i32, r: i32) {
        let mut keep = Vec::new();
        for i in 0..r { for j in 0..r {
            let v = 255 - Self::corner(j, i, r);
            if v == 0 { continue; }
            for (px, py) in [(x + r - 1 - j, y + src.h - r + i), (x + src.w - r + j, y + src.h - r + i)] {
                if px >= 0 && py >= 0 && px < self.w && py < self.h { keep.push((px, py, self.px[(py * self.w + px) as usize], v)); }
            }
        } }
        self.blit(src, x, y);
        for (px, py, c, v) in keep { self.dot(px, py, c, v); }
    }
}
/// Breaks text into lines no wider than `max`.
pub fn wrap(f: &Font, s: &str, max: i32) -> Vec<alloc::string::String> {
    let mut out = Vec::new();
    for para in s.split('\n') {
        let mut line = alloc::string::String::new();
        for w in para.split(' ') {
            let t = if line.is_empty() { w.into() } else { alloc::format!("{line} {w}") };
            if f.width(&t) > max && !line.is_empty() { out.push(core::mem::replace(&mut line, w.into())); } else { line = t; }
        }
        out.push(line);
    }
    out
}
