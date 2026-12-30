//! Drawing into a window's dots. The kernel's `gfx.rs` does the same for the desktop; it lives on the kernel's types.
use super::look::PLAIN;
use crate::text::{self, Look, Which};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub struct Rect { pub x: i32, pub y: i32, pub w: i32, pub h: i32 }
impl Rect {
    pub fn has(&self, x: i32, y: i32) -> bool { x >= self.x && y >= self.y && x < self.x + self.w && y < self.y + self.h }
    pub fn less(&self, n: i32) -> Rect { Rect { x: self.x + n, y: self.y + n, w: (self.w - 2 * n).max(0), h: (self.h - 2 * n).max(0) } }
}
/// `0x00RRGGBB`, from the top left on. Nothing is drawn outside `clip`, which never reaches beyond the window.
pub struct Canvas { pub w: i32, pub h: i32, pub px: Vec<u32>, clip: Rect }
fn mix(a: u32, b: u32, t: u32) -> u32 { if t >= 255 { b } else { [16, 8, 0].iter().fold(0, |c, s| c | ((a >> s & 255) * (255 - t) + (b >> s & 255) * t + 127) / 255 << s) } }
impl Canvas {
    pub fn new(w: i32, h: i32) -> Canvas { Canvas { w, h, px: vec![0; (w * h) as usize], clip: Rect { x: 0, y: 0, w, h } } }
    /// Draws only inside this.
    pub fn within(&mut self, r: Rect, f: impl FnOnce(&mut Canvas)) {
        let old = self.clip;
        let (x, y) = (r.x.max(old.x), r.y.max(old.y));
        self.clip = Rect { x, y, w: ((r.x + r.w).min(old.x + old.w) - x).max(0), h: ((r.y + r.h).min(old.y + old.h) - y).max(0) };
        f(self);
        self.clip = old;
    }
    pub fn dot(&mut self, x: i32, y: i32, c: u32, a: u32) { if self.clip.has(x, y) { let p = &mut self.px[(y * self.w + x) as usize]; *p = mix(*p, c, a); } }
    pub fn fill(&mut self, r: Rect, c: u32) { self.tint(r, c, 255) }
    pub fn tint(&mut self, r: Rect, c: u32, a: u32) {
        let k = self.clip;
        let (x0, x1) = (r.x.max(k.x), (r.x + r.w).min(k.x + k.w));
        if x0 >= x1 { return; }
        for y in r.y.max(k.y)..(r.y + r.h).min(k.y + k.h) {
            let row = &mut self.px[(y * self.w + x0) as usize..(y * self.w + x1) as usize];
            if a >= 255 { row.fill(c) } else { for p in row { *p = mix(*p, c, a); } }
        }
    }
    /// How much of a dot a rounded corner covers.
    fn corner(dx: i32, dy: i32, r: i32) -> u32 { let (a, b) = ((2 * dx + 1) as u64, (2 * dy + 1) as u64); (r * 256 + 128 - ((a * a + b * b) << 14).isqrt() as i32).clamp(0, 255) as u32 }
    pub fn round(&mut self, r: Rect, by: i32, c: u32) {
        let by = by.min(r.w / 2).min(r.h / 2).max(0);
        self.fill(Rect { y: r.y + by, h: r.h - 2 * by, ..r }, c);
        for i in 0..by { for y in [r.y + by - 1 - i, r.y + r.h - by + i] {
            self.fill(Rect { x: r.x + by, y, w: r.w - 2 * by, h: 1 }, c);
            for j in 0..by { let a = Self::corner(j, i, by); self.dot(r.x + by - 1 - j, y, c, a); self.dot(r.x + r.w - by + j, y, c, a); }
        } }
    }
    /// A round shape with a border one dot wide.
    pub fn framed(&mut self, r: Rect, by: i32, border: u32, c: u32) { self.round(r, by, border); self.round(r.less(1), by - 1, c); }
    pub fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: u32) {
        let n = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
        for i in 0..=n { let (x, y) = (x0 + (x1 - x0) * i / n, y0 + (y1 - y0) * i / n); self.dot(x, y, c, 255); self.dot(x + 1, y, c, 110); }
    }
    /// Says where the next letter would go.
    pub fn text(&mut self, look: &Look, mut x: i32, y: i32, s: &str, c: u32) -> i32 {
        for l in s.chars() {
            // A long text goes on far beyond the window.
            if x >= self.clip.x + self.clip.w { break; }
            let g = text::letter(look, None, Which::Char(l));
            if x + g.left + g.w > self.clip.x { for (i, a) in g.dots.iter().enumerate() { if *a > 0 { self.dot(x + g.left + i as i32 % g.w, y + g.top + i as i32 / g.w, c, *a as u32); } } }
            x += g.advance;
        }
        x
    }
    /// With three dots at the end where it is too long.
    pub fn text_in(&mut self, look: &Look, x: i32, y: i32, wide: i32, s: &str, c: u32) { let s = fitting(look, wide, s); self.text(look, x, y, &s, c); }
    /// Dots that were made ready, a whole rectangle of them.
    pub fn place(&mut self, r: Rect, px: &[u32]) {
        let k = self.clip;
        let (x0, x1) = (r.x.max(k.x), (r.x + r.w).min(k.x + k.w));
        if x0 >= x1 || px.len() < (r.w * r.h) as usize { return; }
        for y in r.y.max(k.y)..(r.y + r.h).min(k.y + k.h) { let from = ((y - r.y) * r.w + x0 - r.x) as usize; self.px[(y * self.w + x0) as usize..(y * self.w + x1) as usize].copy_from_slice(&px[from..from + (x1 - x0) as usize]); }
    }
}
pub fn width(look: &Look, s: &str) -> i32 { text::width(look, None, s) }
pub fn fitting(look: &Look, wide: i32, s: &str) -> String {
    let (mut x, mut keep, dots) = (0, 0, width(look, "..."));
    for (i, l) in s.char_indices() {
        if x + dots <= wide { keep = i; }
        x += text::advance(look, None, Which::Char(l));
        // Not even the dots go in.
        if x > wide && dots > wide { return String::new(); }
        if x > wide { return format!("{}...", &s[..keep]); }
    }
    s.into()
}
/// Lines no wider than this, broken between words. A word that is wider has a line of its own.
pub fn lines(s: &str, wide: i32) -> Vec<String> {
    let mut out = vec![];
    for part in s.split('\n') {
        let mut line = String::new();
        for word in part.split(' ') {
            if line.is_empty() { line = word.into(); continue; }
            if width(&PLAIN, &line) + width(&PLAIN, " ") + width(&PLAIN, word) > wide { out.push(std::mem::replace(&mut line, word.into())); } else { line.push(' '); line.push_str(word); }
        }
        out.push(line);
    }
    out
}
