//! How a picture lies in a window: how large, which part of it, and the dots for that.
use super::Picture;

/// A window of `w` x `h` with a picture of `pw` x `ph` in it, `scale` times its own size. `x` and `y`: where its corner is, below 0 when that is outside.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct View { pub w: i32, pub h: i32, pub x: i32, pub y: i32, pw: i64, ph: i64, scale: f64 }
/// How many times its own size a picture can have.
const MOST: f64 = 32.0;
impl View {
    /// The whole picture, never above its own size.
    pub fn new(w: i32, h: i32, p: &Picture) -> View {
        let mut v = View { w: w.max(1), h: h.max(1), x: 0, y: 0, pw: p.w.max(1) as i64, ph: p.h.max(1) as i64, scale: 1.0 };
        v.fit();
        v
    }
    fn least(&self) -> f64 { (self.w as f64 / self.pw as f64).min(self.h as f64 / self.ph as f64).min(1.0) }
    pub fn fit(&mut self) { self.to(self.least()) }
    /// `by` times as large as now.
    pub fn zoom(&mut self, by: f64) { self.to(self.scale * by) }
    /// So many times the picture's own size. What was in the window's middle stays there.
    pub fn to(&mut self, scale: f64) {
        let (tw, th) = self.size();
        self.scale = scale.clamp(self.least(), MOST);
        let (nw, nh) = self.size();
        let place = |window: i32, at: i32, old: i64, new: i64| (window as f64 / 2.0 - (window as f64 / 2.0 - at as f64) * new as f64 / old as f64).round() as i32;
        (self.x, self.y) = (place(self.w, self.x, tw, nw), place(self.h, self.y, th, nh));
        self.settle();
    }
    /// The window has another size. All of the picture stays all of it; otherwise its size and what is in the middle stay.
    pub fn window(&mut self, w: i32, h: i32) {
        let all = self.scale <= self.least();
        (self.x, self.y) = (self.x.saturating_add((w - self.w) / 2), self.y.saturating_add((h - self.h) / 2));
        (self.w, self.h) = (w.max(1), h.max(1));
        self.to(if all { self.least() } else { self.scale });
    }
    /// How large the picture is on the screen.
    pub fn size(&self) -> (i64, i64) { let of = |n: i64| ((n as f64 * self.scale).round() as i64).max(1); (of(self.pw), of(self.ph)) }
    /// In the middle where there is room, otherwise without a gap at a side.
    fn settle(&mut self) {
        let place = |window: i32, at: i32, size: i64| if size <= window as i64 { (window as i64 - size) as i32 / 2 } else { at.clamp((window as i64 - size) as i32, 0) };
        let (tw, th) = self.size();
        (self.x, self.y) = (place(self.w, self.x, tw), place(self.h, self.y, th));
    }
    /// Moves it, as far as it goes, and says how far that was.
    pub fn drag(&mut self, dx: i32, dy: i32) -> (i32, i32) {
        let (x, y) = (self.x, self.y);
        (self.x, self.y) = (x.saturating_add(dx), y.saturating_add(dy));
        self.settle();
        (self.x - x, self.y - y)
    }
}

/// The dots of a part of the window: from `x`, `y`, so many across and down. `out` is the whole window, and `ground` what lies beside the picture.
/// Smaller than it is, each dot is the average of those that fall together; larger, they are repeated. Behind what one can see through are squares.
pub fn draw(p: &Picture, v: &View, [x, y, w, h]: [i32; 4], ground: u32, out: &mut [u32]) {
    let ((tw, th), wide) = (v.size(), v.w as usize);
    if (p.w as i64, p.h as i64) != (v.pw, v.ph) || p.px.len() as i64 != v.pw * v.ph || out.len() < wide * v.h as usize { return; }
    let (x, y, right, below) = (x.max(0), y.max(0), x.saturating_add(w).min(v.w), y.saturating_add(h).min(v.h));
    if x >= right { return; }
    // Which dots of the picture fall on one of the window: from here to before there, at least one.
    let from = |at: i32, corner: i32, size: i64, dots: i64| {
        let d = at as i64 - corner as i64;
        (0..size).contains(&d).then(|| { let a = d * dots / size; (a as usize, ((d + 1) * dots / size).max(a + 1) as usize) })
    };
    let columns: Vec<Option<(usize, usize)>> = (x..right).map(|x| from(x, v.x, tw, v.pw)).collect();
    let mut sums = vec![[0u64; 4]; columns.len()];
    for y in y..below {
        let line = &mut out[y as usize * wide..][x as usize..right as usize];
        let Some((top, end)) = from(y, v.y, th, v.ph) else { line.fill(ground); continue };
        sums.fill([0; 4]);
        for row in p.px[top * p.w as usize..end * p.w as usize].chunks_exact(p.w as usize) {
            for (s, c) in sums.iter_mut().zip(&columns) {
                let Some((a, b)) = *c else { continue };
                for d in &row[a..b] {
                    let alpha = (d >> 24) as u64;
                    s[0] += alpha;
                    for (i, s) in s[1..].iter_mut().enumerate() { *s += alpha * (d >> (16 - 8 * i) & 255) as u64; }
                }
            }
        }
        for (i, ((o, s), c)) in line.iter_mut().zip(&sums).zip(&columns).enumerate() {
            let Some((a, b)) = c else { *o = ground; continue };
            let all = ((b - a) * (end - top)) as u64 * 255;
            // They go with the picture when it is moved.
            let square = if ((x as i64 + i as i64 - v.x as i64) / 8 + (y as i64 - v.y as i64) / 8) % 2 == 0 { 0xB0 } else { 0x80 };
            *o = s[1..].iter().fold(0, |o, s1| o << 8 | ((s1 + (all - s[0]) * square + all / 2) / all) as u32);
        }
    }
}
/// The window after the picture in it was moved by so much, from the window before.
pub fn moved(p: &Picture, v: &View, (dx, dy): (i32, i32), ground: u32, out: &mut [u32]) {
    let (w, h) = (v.w, v.h);
    if dx.unsigned_abs() >= w as u32 || dy.unsigned_abs() >= h as u32 || out.len() < (w * h) as usize { return draw(p, v, [0, 0, w, h], ground, out); }
    let (wide, n) = (w as usize, (w - dx.abs()) as usize);
    let one = |y: i32, out: &mut [u32]| { let (a, b) = ((y - dy) as usize * wide + (-dx).max(0) as usize, y as usize * wide + dx.max(0) as usize); out.copy_within(a..a + n, b); };
    if dy > 0 { for y in (dy..h).rev() { one(y, out); } } else { for y in 0..h + dy { one(y, out); } }
    draw(p, v, [0, if dy > 0 { 0 } else { h + dy }, w, dy.abs()], ground, out);
    draw(p, v, [if dx > 0 { 0 } else { w + dx }, 0, dx.abs(), h], ground, out);
}
