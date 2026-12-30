//! Makes small TrueType files, so that tests need nobody's font. 1,000 units are the letters' height, 800 above the baseline and 200 below.
#![allow(dead_code)]
/// What a letter looks like: outlines of points, each on the line or beside it; other letters, how they are scaled (1/16384: x to x, x to y, y to x, y to y) and where they go; or nothing.
#[derive(Clone)]
pub enum Shape { Outlines(Vec<Vec<(i16, i16, bool)>>), Joined(Vec<(u16, [i16; 4], i16, i16)>), Nothing }
/// `begins`: where the ink is said to begin, if that isn't where the outline does.
#[derive(Clone)]
pub struct Letter { pub code: u32, pub advance: u16, pub begins: Option<i16>, pub shape: Shape }
pub struct Made { pub family: &'static str, pub style: &'static str, pub weight: u16, pub slanted: bool, pub fixed: bool, pub symbols: bool, pub letters: Vec<Letter>, /** How far above and below the baseline a line reaches, as Windows is told. */ pub high: [i16; 2] }

pub fn block(x0: i16, y0: i16, x1: i16, y1: i16) -> Vec<(i16, i16, bool)> { vec![(x0, y0, true), (x0, y1, true), (x1, y1, true), (x1, y0, true)] }
fn hole(x0: i16, y0: i16, x1: i16, y1: i16) -> Vec<(i16, i16, bool)> { let mut b = block(x0, y0, x1, y1); b.reverse(); b }
pub const SAME: [i16; 4] = [16384, 0, 0, 16384];
/// Letter 0 is what a font shows for letters it lacks: here a block that no test expects to see.
pub fn letters() -> Vec<Letter> {
    let l = |c: char, advance, begins, shape| Letter { code: c as u32, advance, begins, shape };
    vec![
        l('\0', 1000, None, Shape::Outlines(vec![block(0, 0, 1000, 800)])),
        l('A', 600, None, Shape::Outlines(vec![block(50, 0, 550, 700), hole(150, 100, 450, 600)])),
        // A curve with points between points, which only begins on the line.
        l('B', 700, None, Shape::Outlines(vec![vec![(300, -200, true), (-20, 100, false), (300, 400, true), (700, 500, false), (500, 0, false)]])),
        // Two that go the same way and overlap.
        l('C', 660, None, Shape::Outlines(vec![block(50, 0, 350, 700), block(200, 200, 600, 500)])),
        // A at half its size, and C turned upside down.
        l('D', 900, None, Shape::Joined(vec![(1, [8192, 0, 0, 8192], 0, 400), (3, [8192, 0, 0, -8192], 400, 350)])),
        // The ink begins elsewhere than the outline says.
        l('E', 500, Some(100), Shape::Outlines(vec![block(300, 0, 600, 500)])),
        // Reaches more than a line to the left.
        l('F', 500, None, Shape::Outlines(vec![block(-1800, 100, 400, 300)])),
        l(' ', 300, None, Shape::Nothing),
        l('x', 500, None, Shape::Outlines(vec![block(100, 0, 400, 400)])),
        l('😀', 1000, None, Shape::Outlines(vec![block(100, 0, 900, 800)])),
    ]
}
impl Default for Made { fn default() -> Made { Made { family: "Made Up", style: "Regular", weight: 400, slanted: false, fixed: false, symbols: false, letters: letters(), high: [800, 200] } } }

fn n16(v: impl IntoIterator<Item = i32>) -> Vec<u8> { v.into_iter().flat_map(|v| (v as u16).to_be_bytes()).collect() }
fn n32(v: impl IntoIterator<Item = u32>) -> Vec<u8> { v.into_iter().flat_map(u32::to_be_bytes).collect() }
impl Made {
    /// How far each letter reaches: left, down, right, up. Parts come before what is made of them.
    fn frames(&self) -> Vec<[i16; 4]> { let mut v = vec![]; for i in 0..self.letters.len() { v.push(self.frame(i, &v)); } v }
    fn frame(&self, i: usize, done: &[[i16; 4]]) -> [i16; 4] {
        match &self.letters[i].shape {
            Shape::Outlines(o) => { let p = || o.iter().flatten(); [p().map(|p| p.0).min().unwrap_or(0), p().map(|p| p.1).min().unwrap_or(0), p().map(|p| p.0).max().unwrap_or(0), p().map(|p| p.1).max().unwrap_or(0)] }
            Shape::Joined(v) => v.iter().map(|(g, m, dx, dy)| { let b = done.get(*g as usize).copied().unwrap_or_default().map(|v| v as i32); let f = |v: i32, m: i16, d: i16| ((v * m as i32 / 16384) as i16).wrapping_add(d); let (x, y) = ([f(b[0], m[0], *dx), f(b[2], m[0], *dx)], [f(b[1], m[3], *dy), f(b[3], m[3], *dy)]); [x[0].min(x[1]), y[0].min(y[1]), x[0].max(x[1]), y[0].max(y[1])] }).reduce(|a, b| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])]).unwrap_or([0; 4]),
            Shape::Nothing => [0; 4],
        }
    }
    fn glyph(&self, i: usize, frame: [i16; 4]) -> Vec<u8> {
        let frame = frame.map(i32::from);
        let mut b = match &self.letters[i].shape {
            Shape::Nothing => return vec![],
            Shape::Outlines(o) => {
                let mut b = n16([o.len() as i32].into_iter().chain(frame));
                let mut end = -1;
                for l in o { end += l.len() as i32; b.extend(n16([end])); }
                b.extend([0, 0]);
                let p: Vec<_> = o.iter().flatten().collect();
                b.extend(p.iter().map(|p| p.2 as u8));
                for k in 0..2 { let mut at = 0; for p in &p { let v = if k == 0 { p.0 } else { p.1 } as i32; b.extend(n16([v - at])); at = v; } }
                b
            }
            Shape::Joined(v) => {
                let mut b = n16([-1].into_iter().chain(frame));
                for (i, (g, m, dx, dy)) in v.iter().enumerate() { b.extend(n16([0x83 | if i + 1 < v.len() { 0x20 } else { 0 }, *g as i32, *dx as i32, *dy as i32].into_iter().chain(m.map(i32::from)))); }
                b
            }
        };
        b.resize(b.len().next_multiple_of(4), 0);
        b
    }
    pub fn tables(&self) -> Vec<(&'static [u8; 4], Vec<u8>)> {
        let n = self.letters.len();
        let (mut glyf, mut loca) = (vec![], vec![0]);
        let frames = self.frames();
        for i in 0..n { glyf.extend(self.glyph(i, frames[i])); loca.push(glyf.len() as u32); }
        let mut codes: Vec<(u32, u32)> = self.letters.iter().enumerate().skip(1).map(|(i, l)| (l.code, i as u32)).collect();
        codes.sort();
        let short: Vec<(i32, i32)> = codes.iter().filter(|c| c.0 < 0xFFFF).map(|c| (c.0 as i32 + if self.symbols { 0xF000 } else { 0 }, c.1 as i32)).chain([(0xFFFF, 0)]).collect();
        let k = short.len() as i32;
        let mut four = n16([4, 16 + 8 * k, 0, 2 * k, 0, 0, 0]);
        four.extend(n16(short.iter().map(|c| c.0).chain([0]).chain(short.iter().map(|c| c.0)).chain(short.iter().map(|c| c.1 - c.0)).chain(short.iter().map(|_| 0))));
        let mut twelve = n16([12, 0]);
        twelve.extend(n32([16 + 12 * codes.len() as u32, 0, codes.len() as u32].into_iter().chain(codes.iter().flat_map(|c| [c.0, c.0, c.1]))));
        let mut cmap = n16([0, if self.symbols { 1 } else { 2 }, 3, if self.symbols { 0 } else { 1 }]);
        if self.symbols { cmap.extend(n32([12])); cmap.extend(four); } else { cmap.extend(n32([20])); cmap.extend(n16([3, 10])); cmap.extend(n32([20 + four.len() as u32])); cmap.extend(four); cmap.extend(twelve); }
        let (mut list, mut texts) = (vec![], vec![]);
        for (id, t) in [(1, self.family.to_string()), (2, self.style.to_string()), (4, format!("{} {}", self.family, self.style))] {
            let t: Vec<u8> = t.encode_utf16().flat_map(u16::to_be_bytes).collect();
            list.extend(n16([3, 1, 0x409, id, t.len() as i32, texts.len() as i32]));
            texts.extend(t);
        }
        let mut name = n16([0, 3, 42]);
        name.extend(list);
        name.extend(texts);
        let bold = self.weight >= 600;
        let mut os2 = n16([3, 500, self.weight as i32, 5, 0]);
        os2.extend(n16([650, 600, 0, 75, 650, 600, 0, 350, 50, 300, 0]));
        os2.resize(42, 0);
        os2.extend(n16([0, 0x201]));
        os2.resize(58, 0);
        os2.extend(b"AXIO");
        os2.extend(n16([self.slanted as i32 | (bold as i32) << 5 | if self.slanted || bold { 0 } else { 0x40 }, 0x20, 0xFFFF, 800, -200, 0, self.high[0] as i32, self.high[1] as i32]));
        // Letters for western Europe and Cyrillic.
        os2.extend(n16([0, 5, 0, 0]));
        os2.extend(n16([400, 700, 0, 32, 1]));
        let mut head = n32([0x10000, 0, 0, 0x5F0F3CF5]);
        head.extend(n16([3, 1000]));
        head.resize(36, 0);
        head.extend(n16([-1800, -200, 1000, 800, bold as i32 | (self.slanted as i32) << 1, 8, 2, 1, 0]));
        let mut hhea = n32([0x10000]);
        hhea.extend(n16([800, -200, 100, 1000, 0, 0, 1000, 1, 0, 0, 0, 0, 0, 0, 0, n as i32]));
        let hmtx = n16(self.letters.iter().enumerate().flat_map(|(i, l)| [l.advance as i32, l.begins.unwrap_or(frames[i][0]) as i32]));
        let mut maxp = n32([0x10000]);
        maxp.extend(n16([n as i32, 64, 8, 64, 8, 1, 0, 0, 0, 0, 0, 0, 2, 4]));
        let mut post = n32([0x30000, 0]);
        post.extend(n16([-100, 50]));
        post.extend(n32([self.fixed as u32, 0, 0, 0, 0]));
        vec![(b"OS/2", os2), (b"cmap", cmap), (b"glyf", glyf), (b"head", head), (b"hhea", hhea), (b"hmtx", hmtx), (b"loca", n32(loca)), (b"maxp", maxp), (b"name", name), (b"post", post)]
    }
    pub fn file(&self) -> Vec<u8> { file(&self.tables(), 0) }
}
/// Puts tables together. `at`: where in its file the font begins, if there are several.
pub fn file(tables: &[(&'static [u8; 4], Vec<u8>)], at: usize) -> Vec<u8> {
    let mut head = n32([0x10000]);
    head.extend(n16([tables.len() as i32, 128, 3, tables.len() as i32 * 16 - 128]));
    let (begin, mut body) = (at + 12 + 16 * tables.len(), vec![]);
    for (tag, b) in tables {
        head.extend(*tag);
        head.extend(n32([0, (begin + body.len()) as u32, b.len() as u32]));
        body.extend(b);
        body.resize(body.len().next_multiple_of(4), 0);
    }
    head.extend(body);
    head
}
/// Several fonts in one file.
pub fn together(all: &[Made]) -> Vec<u8> {
    let begin = 12 + 4 * all.len();
    let (mut places, mut body) = (vec![], vec![]);
    for m in all { places.push((begin + body.len()) as u32); body.extend(file(&m.tables(), begin + body.len())); }
    let mut b = b"ttcf".to_vec();
    b.extend(n32([0x10000, all.len() as u32].into_iter().chain(places)));
    b.extend(body);
    b
}
