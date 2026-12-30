//! Fonts as Windows programs ask for them, in AXIOM's own lettering or from a file: what a program hears about them, and the box to choose one.
//! `docs/specs/30-text.md` says which numbers and names, and why.
use super::*;
use userland::{text::{self, Look, Which}, truetype::{self, About}, typefaces::{self, File}};
use std::sync::Arc;

/// Windows' LOGFONTW: height, width, two angles, weight; slanted, underlined, crossed out, alphabet, three wishes, pitch and family; name.
#[derive(Clone, Copy)] #[repr(C)] pub struct Asked { n: [i32; 5], b: [u8; 8], name: [u16; 32] }
/// `letters`: the height of the letters as Windows counts it, which leaves out some of the line. It keeps its file, whoever removes that meanwhile.
#[derive(Clone)] pub struct Font { pub look: Look, pub file: Option<Arc<File>>, pub under: bool, pub struck: bool, letters: i32, asked: Asked }
/// What AXIOM's own letters are called. Never a name that isn't there, such as Arial.
const NAMES: [&str; 2] = ["AXIOM", "AXIOM Mono"];
const EQUAL: [&str; 7] = ["axiom mono", "courier", "courier new", "consolas", "lucida console", "fixedsys", "terminal"];

fn named(s: &str) -> [u16; 32] { let mut n = [0; 32]; for (to, c) in n.iter_mut().zip(s.encode_utf16().take(31)) { *to = c; } n }
fn text_of(name: &[u16]) -> String { String::from_utf16_lossy(&name[..name.iter().position(|c| *c == 0).unwrap_or(name.len())]) }
impl Asked {
    fn own(height: i32, fixed: bool) -> Asked { Asked { n: [height, 0, 0, 0, 400], b: [0, 0, 0, 1, 0, 0, 0, if fixed { 0x31 } else { 0x22 }], name: named(NAMES[fixed as usize]) } }
    /// `long`: the name is UTF-16. It may go on without an end.
    pub unsafe fn read(p: usize, long: bool) -> Asked {
        unsafe { Asked { n: rd(p), b: rd(p + 20), name: if long { name_at(p + 28) } else { short_name_at(p + 28) } } }
    }
    /// As the program would have it in memory: 92 bytes, or 60.
    fn bytes(&self, long: bool) -> Vec<u8> {
        let mut v: Vec<u8> = self.n.iter().flat_map(|n| n.to_le_bytes()).chain(self.b).collect();
        if long { v.extend(self.name.iter().flat_map(|c| c.to_le_bytes())); } else { let mut t = text_of(&self.name); while t.len() > 31 { t.pop(); } v.extend(t.bytes()); v.resize(60, 0); }
        v
    }
}
/// At most 31 letters, so that there is always an end.
unsafe fn name_at(p: usize) -> [u16; 32] { let mut n = [0; 32]; if p != 0 { for (i, to) in n.iter_mut().enumerate().take(31) { *to = unsafe { rd(p + i * 2) }; if *to == 0 { break; } } } n }
unsafe fn short_name_at(p: usize) -> [u16; 32] { let mut b = Vec::new(); if p != 0 { for i in 0..31 { match unsafe { rd::<u8>(p + i) } { 0 => break, c => b.push(c) } } } named(&String::from_utf8_lossy(&b)) }
impl Font {
    /// The font that is meant. Reads files: nothing may be locked meanwhile.
    pub fn find(asked: Asked) -> Font {
        let name = text_of(&asked.name);
        let key = truetype::key(&name);
        if key.is_empty() || NAMES.iter().any(|n| n.to_lowercase() == key) { return Font::own(asked); }
        match typefaces::find(&name, if asked.n[4] == 0 { 400 } else { asked.n[4] }, asked.b[0] != 0) { Some(f) => Font::from(f, asked), None => Font::own(asked) }
    }
    /// Bold and slanted are made where the file hasn't them.
    fn from(f: Arc<File>, asked: Asked) -> Font {
        let (line, letters) = f.heights(asked.n[0]);
        let look = Look { line, letters, wide: asked.n[1].unsigned_abs().min(2 * line as u32) as i32, bold: asked.n[4] >= 600 && f.about.weight < 600, slanted: asked.b[0] != 0 && !f.about.slanted, fixed: f.about.fixed, file: f.id };
        Font { look, file: Some(f), under: asked.b[1] != 0, struck: asked.b[2] != 0, letters, asked }
    }
    /// The same in AXIOM's own lettering, whatever the name.
    pub fn own(asked: Asked) -> Font {
        let [height, wide, .., weight] = asked.n;
        // Below 0 it is the letters' height that is asked for, above 0 the line's.
        let (line, letters) = if height < 0 { let l = height.unsigned_abs().clamp(5, 160) as i32; ((5 * l + 2) / 4, l) } else { let h = if height == 0 { 20 } else { height.clamp(6, 200) }; (h, (h * 4 + 2) / 5) };
        let fixed = asked.b[7] & 3 == 1 || EQUAL.contains(&text_of(&asked.name).to_lowercase().as_str());
        Font { look: Look { line, letters: 0, wide: wide.unsigned_abs().min(2 * line as u32) as i32, bold: weight >= 600, slanted: asked.b[0] != 0, fixed, file: 0 }, file: None, under: asked.b[1] != 0, struck: asked.b[2] != 0, letters, asked }
    }
    pub fn plain() -> Font { Font::own(Asked::own(-16, false)) }
    /// The ready-made ones have numbers.
    pub fn stock(i: usize) -> Option<Font> { match i { 10 | 11 | 16 => Some(Font::own(Asked::own(18, true))), 12..=14 | 17 => Some(Font::plain()), _ => None } }
    pub fn line(&self) -> i32 { self.look.line }
    /// How far below the line's top the letters stand, as programs are told.
    pub fn base(&self) -> i32 { match &self.file { Some(f) => f.base(self.letters), None => text::base(&self.look) } }
    pub fn width(&self, s: &str) -> i32 { text::width(&self.look, self.file.as_deref(), s) }
    pub fn advance(&self, c: char) -> i32 { self.room(Which::Char(c)) }
    pub fn room(&self, w: Which) -> i32 { text::advance(&self.look, self.file.as_deref(), w) }
    pub fn letter(&self, w: Which) -> text::Letter { text::letter(&self.look, self.file.as_deref(), w) }
    /// Where the lines go that are drawn under a text and through it: how far below its top, and how thick.
    pub fn rules(&self) -> impl Iterator<Item = (i32, i32)> { let h = if self.file.is_some() { 5 * self.letters / 4 } else { self.look.line }; [(self.under, self.base() + h / 12), (self.struck, self.base() - h * 28 / 100)].into_iter().filter(|r| r.0).map(move |r| (r.1, (h / 16).max(1))) }
    /// Windows' bit for "fixed" says the opposite. 2 and 4: a font of outlines, and TrueType.
    pub fn name(&self) -> &str { self.file.as_ref().map_or(NAMES[self.look.fixed as usize], |f| &f.about.family) }
    fn pitch(&self) -> u8 { (if self.look.fixed { 0x32 } else { 0x23 }) | if self.file.is_some() { 6 } else { 0 } }
    /// Units of the file in dots, across and up.
    pub fn across(&self, units: i64) -> i32 { self.file.as_ref().map_or(0, |f| scaled(units, f.size(self.letters, self.look.wide, false, false).across, f.about.unit)) }
    pub fn up(&self, units: i64) -> i32 { self.file.as_ref().map_or(0, |f| scaled(units, self.letters as i64 * 64, f.about.unit)) }
    pub fn weight(&self) -> i32 { match &self.file { Some(f) if !self.look.bold => f.about.weight, _ => if self.look.bold { 700 } else { 400 } } }
    pub fn slanted(&self) -> bool { self.look.slanted || self.file.as_ref().is_some_and(|f| f.about.slanted) }
    /// Windows' TEXTMETRIC: 60 bytes, or 56.
    pub fn metrics(&self, long: bool) -> Vec<u8> {
        let h = self.line();
        let (more, average, widest, [first, last, other, gap]) = match &self.file {
            None => (0, self.advance('x'), text::widest(&self.look), [0x20u16, 0xFFFC, 0xFFFD, 0x20]),
            Some(f) => {
                let (a, d) = f.about.reach();
                let n = |at| f.about.of_os2(at) as u16;
                (self.up(f.about.of_hhea(8) - (a + d - f.about.of_hhea(4) + f.about.of_hhea(6))).max(0), self.across(f.average()).max(1), self.across(f.about.of_hhea(10) as u16 as i64).clamp(1, 4 * h), if n(66) == 0 { [0x20, 0xFFFF, 0, 0x20] } else { [n(64), n(66), n(90), if n(92) == 0 { 0x20 } else { n(92) }] })
            }
        };
        let mut v: Vec<u8> = [h, self.base(), h - self.base(), (h - self.letters).max(0), more, average, widest, self.weight(), 0, 96, 96].iter().flat_map(|n| n.to_le_bytes()).collect();
        if long { v.extend([first, last, other, gap].iter().flat_map(|c| c.to_le_bytes())); } else if self.file.is_none() { v.extend([0x20, 0xFF, 0x1F, 0x20]); } else { v.extend([first, last, other, gap].map(|c| c.min(255) as u8)); }
        v.extend([if self.slanted() { 255 } else { 0 }, self.under as u8, self.struck as u8, self.pitch(), if self.file.as_ref().is_some_and(|f| f.about.symbols) { 2 } else { 0 }]);
        v.resize(if long { 60 } else { 56 }, 0);
        v
    }
}
fn scaled(units: i64, size: i64, unit: i64) -> i32 { (units * size + unit * 32).div_euclid(unit * 64).clamp(-0xFFFF, 0xFFFF) as i32 }
pub unsafe fn copy(v: &[u8], to: usize) { unsafe { std::ptr::copy_nonoverlapping(v.as_ptr(), to as *mut u8, v.len()) } }
/// What `GetObject` says about a font.
pub unsafe fn object(f: &Font, n: i32, to: usize, long: bool) -> i32 { let v = f.asked.bytes(long); if to == 0 { return v.len() as i32; } let k = v.len().min(n.max(0) as usize); unsafe { copy(&v[..k], to) }; k as i32 }
pub fn of(dc: H) -> Font { st().dcs.get(&dc).map_or_else(Font::plain, |d| d.font.clone()) }
fn made(a: Asked) -> H { let f = Font::find(a); let mut s = st(); let i = s.id(); s.tools.insert(i, Tool::Font(f)); i }

/// The letters in what a program hands over, and how many of its units each one takes. None: nothing sensible was handed over.
pub unsafe fn units_w(t: W, n: i32) -> Option<Vec<(char, usize)>> {
    if n < 0 || t.is_null() && n > 0 { return None; }
    if n == 0 { return Some(vec![]); }
    Some(char::decode_utf16(unsafe { std::slice::from_raw_parts(t, n as usize) }.iter().copied()).map(|c| c.map_or(('\u{fffd}', 1), |c| (c, c.len_utf16()))).collect())
}
pub unsafe fn units_a(t: A, n: i32) -> Option<Vec<(char, usize)>> {
    if n < 0 || t.is_null() && n > 0 { return None; }
    if n == 0 { return Some(vec![]); }
    Some(unsafe { std::slice::from_raw_parts(t, n as usize) }.utf8_chunks().flat_map(|k| k.valid().chars().map(|c| (c, c.len_utf8())).chain((!k.invalid().is_empty()).then(|| ('\u{fffd}', k.invalid().len()))).collect::<Vec<_>>()).collect())
}
/// How wide a text is, and how much of it has room in `most`. `fit` gets how many units that are, `places` where each of them ends.
unsafe fn extent(dc: H, t: Option<Vec<(char, usize)>>, most: i32, fit: *mut i32, places: *mut i32, size: *mut [i32; 2]) -> i32 {
    let (Some(t), false) = (t, size.is_null()) else { return 0 };
    let f = of(dc);
    let (mut x, mut units, mut fits) = (0i32, 0, 0);
    for (c, n) in t {
        x = x.saturating_add(f.advance(c));
        if fits == units && (fit.is_null() || x <= most) { if !places.is_null() { for i in units..units + n { unsafe { places.add(i).write_unaligned(x) }; } } fits += n; }
        units += n;
    }
    unsafe { give(fit, fits as i32); size.write_unaligned([x, f.line()]); }
    1
}
unsafe fn widths(dc: H, a: u32, b: u32, to: *mut i32, long: bool) -> i32 {
    if b < a || b > if long { 0xFFFF } else { 0xFF } || to.is_null() { return 0; }
    let f = of(dc);
    for c in a..=b { unsafe { to.add((c - a) as usize).write_unaligned(f.advance(if !long && c > 127 { '\u{fffd}' } else { char::from_u32(c).unwrap_or('\u{fffd}') })) }; }
    1
}
unsafe fn face(dc: H, n: i32, to: usize, long: bool) -> i32 {
    let f = of(dc);
    let name = text_of(&named(f.name()));
    let v: Vec<u16> = if long { name.encode_utf16().chain([0]).collect() } else { name.bytes().map(u16::from).chain([0]).collect() };
    if to == 0 { return v.len() as i32; }
    if n <= 0 { return 0; }
    let k = v.len().min(n as usize);
    for (i, c) in v[..k].iter().enumerate() { let c = if i + 1 == k { 0 } else { *c }; unsafe { if long { wr(to + i * 2, c) } else { wr(to + i, c as u8) } } }
    k as i32
}
/// A font as it stands in a list, without its letters.
fn listed(a: Arc<About>) -> Font {
    let mut asked = Asked::own(20, a.fixed);
    (asked.n[4], asked.b[0], asked.name) = (a.weight, a.slanted as u8, named(&a.family));
    if a.symbols { asked.b[3] = 2; }
    Font::from(File::unread(a), asked)
}
/// Tells a program's function about each family, or about all fonts of the one it names. Nothing is locked meanwhile: the function may draw.
unsafe fn list(name: &[u16], letters: u8, proc: usize, l: isize, long: bool) -> i32 {
    if proc == 0 { return 0; }
    let (name, mut last, mut seen) = (truetype::key(&text_of(name)), 1, std::collections::HashSet::new());
    let own = NAMES.iter().enumerate().filter(|(_, n)| name.is_empty() || n.to_lowercase() == name).map(|(i, _)| Font::own(Asked::own(if i == 1 { 18 } else { 20 }, i == 1)));
    let files = typefaces::list().into_iter().filter(|a| if name.is_empty() { seen.insert(truetype::key(&a.family)) } else { a.families.contains(&name) }).map(listed);
    // Windows' numbers for alphabets, and the bit that says a font has one. 1 is any. AXIOM's own letters are European ones.
    let bit = match letters { 238 => 1, 204 => 2, 161 => 3, 162 => 4, 177 => 5, 178 => 6, 186 => 7, 163 => 8, 222 => 16, 128 => 17, 134 => 18, 129 => 19, 136 => 20, _ => 0 };
    for mut f in own.chain(files).collect::<Vec<_>>() {
        let symbols = f.file.as_ref().is_some_and(|f| f.about.symbols);
        // What the file says it has: four numbers for parts of Unicode, two for the alphabets. One that says nothing has western letters.
        let mut has = f.file.as_ref().map_or([1 | 2 | 4 | 1 << 7 | 1 << 9, 0, 0, 0, 0x9F, 0], |f| [42, 46, 50, 54, 78, 82].map(|at| (f.about.of_os2(at) as u16 as u32) << 16 | f.about.of_os2(at + 2) as u16 as u32));
        if has[4] == 0 && has[5] == 0 { has[4] = if symbols { 1 << 31 } else { 1 }; }
        if letters != 1 && if letters == 2 { !symbols } else { symbols || has[4] >> bit & 1 == 0 } { continue; }
        f.asked.b[3] = if symbols { 2 } else if letters == 1 { 0 } else { letters };
        // Behind the usual parts come the full name and the style, and room for all that newer forms have.
        let mut v = f.asked.bytes(long);
        let (full, style, script) = f.file.as_ref().map_or((f.name(), "Regular", ""), |f| (&f.about.full, &f.about.style, if f.about.symbols { "Symbol" } else { "Western" }));
        // Always with an end, and never cut within a letter.
        for (t, room) in [(full, 64), (style, 32), (script, 32)] {
            let (end, mut left) = (v.len() + room * if long { 2 } else { 1 }, room - 1);
            for c in t.chars() { let n = if long { c.len_utf16() } else { c.len_utf8() }; if n > left { break; } left -= n; if long { v.extend(c.encode_utf16(&mut [0; 2]).iter().flat_map(|u| u.to_le_bytes())); } else { v.extend(c.encode_utf8(&mut [0; 4]).bytes()); } }
            v.resize(end, 0);
        }
        let mut m = f.metrics(long);
        if let Some(f) = &f.file { let (a, d) = f.about.reach(); m.extend([f.about.slanted as u32 | if f.about.weight >= 600 { 0x20 } else if f.about.slanted { 0 } else { 0x40 }, f.about.unit as u32, (a + d) as u32, f.average() as u32].iter().flat_map(|n| n.to_le_bytes())); }
        m.resize(if long { 76 } else { 72 }, 0);
        m.extend(has.iter().flat_map(|n| n.to_le_bytes()));
        let (mut a, mut b) = ([0u64; 64], [0u64; 32]);
        unsafe { copy(&v, a.as_mut_ptr() as usize); copy(&m, b.as_mut_ptr() as usize); }
        let told: extern "win64" fn(usize, usize, u32, isize) -> i32 = unsafe { std::mem::transmute(proc) };
        last = told(a.as_ptr() as usize, b.as_ptr() as usize, if f.file.is_some() { 4 } else { 0 }, l);
        if last == 0 { break; }
    }
    last
}

// ---- the box to choose a font ----
/// A box that is open: the smallest and the largest size in tenths of a point, the families that files have and which of them is shown, and what was chosen in the end.
struct Open { h: H, small: i32, large: i32, families: Vec<Arc<About>>, at: usize, chosen: Option<(i32, Asked)> }
static BOXES: Mutex<Vec<Open>> = Mutex::new(Vec::new());
fn boxes() -> std::sync::MutexGuard<'static, Vec<Open>> { BOXES.lock().unwrap_or_else(|e| e.into_inner()) }
const SIZES: [i32; 18] = [80, 90, 100, 110, 120, 140, 160, 180, 200, 220, 240, 260, 280, 360, 480, 720, 960, 1200];
const SIZE: i32 = 10; const SMALLER: i32 = 11; const LARGER: i32 = 12; const BOLD: i32 = 13; const SLANTED: i32 = 14; const UNDER: i32 = 15; const STRUCK: i32 = 16; const ORDINARY: i32 = 17; const SAME: i32 = 18; const SAMPLE: i32 = 19; const FAMILY: i32 = 20; const BEFORE: i32 = 21; const AFTER: i32 = 22;
/// Tenths of a point, as a person writes them: `10`, `10.5` or `10,5`.
fn points(t: &str) -> Option<i32> {
    let t = t.trim().replace(',', ".");
    let (whole, part) = t.split_once('.').unwrap_or((&t, "0"));
    if whole.is_empty() || whole.len() > 3 || part.len() != 1 || !(whole.to_owned() + part).bytes().all(|c| c.is_ascii_digit()) { return None; }
    Some(whole.parse::<i32>().ok()? * 10 + part.parse::<i32>().ok()?)
}
fn written(p: i32) -> String { if p % 10 == 0 { (p / 10).to_string() } else { format!("{}.{}", p / 10, p % 10) } }
/// 72 points are an inch, which has 96 dots.
fn height(tenths: i32) -> i32 { (tenths * 2 + 7) / 15 }
fn child(h: H, id: i32) -> H { unsafe { GetDlgItem(h, id) } }
/// What the box says now. None: that is no size, or not one that is allowed.
fn now(h: H) -> Option<(i32, Asked)> {
    let (small, large, family) = boxes().iter().find(|b| b.h == h).map(|b| (b.small, b.large, b.families.get(b.at).cloned()))?;
    let text = { let i = child(h, SIZE); st().wins.get(&i).map(|w| w.text.clone())? };
    let on = |id: i32| send(child(h, id), 0xF0, 0, 0) != 0;
    let size = points(&text).filter(|p| (small..=large).contains(p))?;
    let mut a = Asked::own(-height(size), on(SAME));
    if let Some(f) = family && on(FAMILY) { (a.name, a.b[7]) = (named(&f.family), 0); if f.symbols { a.b[3] = 2; } }
    a.n[4] = if on(BOLD) { 700 } else { 400 };
    (a.b[0], a.b[1], a.b[2]) = (on(SLANTED) as u8, on(UNDER) as u8, on(STRUCK) as u8);
    Some((size, a))
}
/// Selects all of a text box, so that typing replaces it.
fn whole(h: H) { if let Some(w) = st().wins.get_mut(&h) { (w.mark, w.caret, w.dirty) = (0, w.text.chars().count(), true); } }
/// Shows the sample in the letters that are chosen. The label keeps the font itself, so its number can go at once.
fn show(h: H) { if let Some((_, a)) = now(h) { let (f, label) = (made(a), child(h, SAMPLE)); send(label, 0x30, f, 1); st().tools.remove(&f); } }
extern "win64" fn chooses(h: H, m: u32, w: usize, _l: isize) -> isize {
    if m != 0x111 { return 0; }
    let Some((small, large)) = boxes().iter().find(|b| b.h == h).map(|b| (b.small, b.large)) else { return 0 };
    match (w & 0xFFFF) as i32 {
        1 => match now(h) {
            Some(c) => { if let Some(b) = boxes().iter_mut().find(|b| b.h == h) { b.chosen = Some(c); } st().ended.insert(h, 1); }
            None => { message("Not a size", &format!("The size has to be a number from {} to {}.", written(small), written(large))); }
        },
        2 => { st().ended.insert(h, 0); }
        id @ (SMALLER | LARGER) => {
            let at = { let i = child(h, SIZE); st().wins.get(&i).and_then(|w| points(&w.text)) }.unwrap_or(120);
            let to = if id == LARGER { SIZES.into_iter().find(|s| *s > at).unwrap_or(large) } else { SIZES.into_iter().rev().find(|s| *s < at).unwrap_or(small) };
            unsafe { SetWindowTextA(child(h, SIZE), cstr(&written(to.clamp(small, large))).as_ptr()) };
            whole(child(h, SIZE));
            show(h);
        }
        id @ (BEFORE | AFTER) => {
            let name = boxes().iter_mut().find(|b| b.h == h && !b.families.is_empty()).map(|b| { let n = b.families.len(); b.at = (b.at + if id == AFTER { 1 } else { n - 1 }) % n; b.families[b.at].family.clone() });
            if let Some(name) = name {
                unsafe { SetWindowTextA(child(h, FAMILY), cstr(&name).as_ptr()) };
                for i in [ORDINARY, SAME, FAMILY] { send(child(h, i), 0xF1, (i == FAMILY) as usize, 0); }
                show(h);
            }
        }
        _ => show(h),
    }
    1
}
/// `p`: the program's CHOOSEFONT, which is the same in both forms but for the name in its LOGFONT.
unsafe fn choose(p: usize, long: bool) -> i32 {
    let why = |e: u32| { res::WHY.store(e, std::sync::atomic::Ordering::Relaxed); 0 };
    why(0);
    if p == 0 { return why(2); }
    let (size, owner, to, flags): (u32, H, usize, u32) = unsafe { (rd(p), rd(p + 8), rd(p + 24), rd(p + 36)) };
    if size != 104 { return why(1); }
    let (mut small, mut large) = (40, 1200);
    if flags & 0x2000 != 0 { let (a, b): (i32, i32) = unsafe { (rd(p + 92), rd(p + 96)) }; if a > b { return why(0x2002); } (small, large) = (a.clamp(4, 999) * 10, b.clamp(4, 999) * 10); }
    let was = (flags & 0x40 != 0 && to != 0).then(|| Font::find(unsafe { Asked::read(to, long) }));
    let first = was.clone().unwrap_or_else(|| Font::own(Asked::own(-13, false)));
    // Whole points, as on Windows. Whoever leaves the size alone gets the very height that was there.
    let begin = ((first.letters * 3 + 2) / 4 * 10).clamp(small, large);
    let (only, effects) = (flags & 0x4000 != 0, flags & 0x100 != 0);
    // The family that came in is there too when it isn't in any list, such as one from the program's memory.
    let (mut families, mut seen): (Vec<Arc<About>>, _) = (typefaces::list(), std::collections::HashSet::new());
    if let Some(f) = &first.file { families.insert(0, f.about.clone()); }
    families.retain(|f| (f.fixed || !only) && seen.insert(truetype::key(&f.family)));
    families.sort_by_key(|f| truetype::key(&f.family));
    let family = first.file.as_ref().and_then(|f| families.iter().position(|a| a.family == f.about.family));
    let (some, lower) = (!families.is_empty(), if families.is_empty() { 0 } else { 34 });
    let name = families.get(family.unwrap_or(0)).map(|f| f.family.clone()).unwrap_or_default();
    st().classes.insert("#dialog".into(), Class { name: "#dialog".into(), proc: res::dialog_proc as *const () as usize, extra: 0, brush: 16, menu: 0 });
    let mut h = 0;
    let ended = res::held(|| {
        h = create("#dialog", "Font", 0x90C0_0000, 0, 0, 440 + 16, 330 + lower + 39, 0, 0, 0, true);
        if h == 0 { return 0; }
        { let mut s = st(); if let Some(w) = s.wins.get_mut(&h) { w.parent = owner; w.extra.insert(8, chooses as *const () as usize); } }
        boxes().push(Open { h, small, large, families: std::mem::take(&mut families), at: family.unwrap_or(0), chosen: None });
        // Everything a person can go to with Tab has 0x1_0000.
        let put = |class: &str, text: &str, style: u32, x: i32, y: i32, w: i32, t: i32, id: i32| create(class, text, 0x5000_0000 | style, x, y, w, t, h, id as usize, 0, true);
        let tick = |id: i32, on: bool| { send(child(h, id), 0xF1, on as usize, 0); };
        put("static", "Size", 0, 20, 21, 50, 20, 30);
        let field = put("edit", &written(begin), 0x1_0000, 76, 16, 70, 28, SIZE);
        put("button", "Smaller", 0x1_0000, 156, 16, 90, 28, SMALLER);
        put("button", "Larger", 0x1_0000, 254, 16, 90, 28, LARGER);
        for (id, text, x, y, on) in [(BOLD, "Bold", 20, 60, first.weight() >= 600), (SLANTED, "Slanted", 220, 60, first.slanted())] { put("button", text, 0x1_0003, x, y, 190, 24, id); tick(id, on); }
        if effects { for (id, text, x, on) in [(UNDER, "Underlined", 20, first.under), (STRUCK, "Crossed out", 220, first.struck)] { put("button", text, 0x1_0003, x, 90, 190, 24, id); tick(id, on); } }
        for (id, text, x, on) in [(ORDINARY, "Ordinary letters", 20, family.is_none() && !first.look.fixed && !only), (SAME, "Equally wide letters", 220, family.is_none() && (first.look.fixed || only))] { put("button", text, 0x1_0009 | if id == ORDINARY && only { 0x0800_0000 } else { 0 }, x, 120, 200, 24, id); tick(id, on); }
        if some {
            put("button", &name, 0x1_0009, 20, 152, 210, 24, FAMILY);
            tick(FAMILY, family.is_some());
            put("button", "Previous", 0x1_0000, 240, 149, 86, 28, BEFORE);
            put("button", "Next", 0x1_0000, 334, 149, 86, 28, AFTER);
        }
        put("static", "Example Äö 123", 0, 20, 156 + lower, 400, 110, SAMPLE);
        put("button", "OK", 0x1_0001, 240, 284 + lower, 86, 30, 1);
        put("button", "Cancel", 0x1_0000, 334, 284 + lower, 86, 30, 2);
        whole(field);
        unsafe { SetFocus(field) };
        show(h);
        h
    });
    if h == 0 { return why(0xFFFF); }
    let chosen = { let mut b = boxes(); let i = b.iter().position(|b| b.h == h); i.and_then(|i| b.remove(i).chosen) };
    let (1, Some((size, mut a))) = (ended, chosen) else { return 0 };
    // The height of a line means other letters in another font.
    let same = |w: &Font| w.asked.n[0] < 0 || match &w.file { Some(f) => named(&f.about.family) == a.name, None => NAMES.contains(&&*text_of(&a.name)) };
    if let Some(w) = &was && size == begin && (w.letters * 3 + 2) / 4 * 10 == begin && same(w) { a.n[0] = w.asked.n[0]; }
    unsafe {
        if to != 0 { copy(&a.bytes(long), to); }
        let (bold, slanted) = (a.n[4] >= 600, a.b[0] != 0);
        wr(p + 32, size);
        wr(p + 88, 0x2000u16 | if bold { 0x100 } else { 0 } | if slanted { 0x200 } else { 0 } | if bold || slanted { 0 } else { 0x400 });
    }
    1
}

api! {
    CreateFontW(h: i32, w: i32, e: i32, o: i32, b: i32, i: u32, u: u32, s: u32, c: u32, p: u32, q: u32, r: u32, f: u32, n: W) -> H { made(Asked { n: [h, w, e, o, b], b: [(i != 0) as u8, (u != 0) as u8, (s != 0) as u8, c as u8, p as u8, q as u8, r as u8, f as u8], name: name_at(n as usize) }) }
    CreateFontA(h: i32, w: i32, e: i32, o: i32, b: i32, i: u32, u: u32, s: u32, c: u32, p: u32, q: u32, r: u32, f: u32, n: A) -> H { made(Asked { n: [h, w, e, o, b], b: [(i != 0) as u8, (u != 0) as u8, (s != 0) as u8, c as u8, p as u8, q as u8, r as u8, f as u8], name: short_name_at(n as usize) }) }
    CreateFontIndirectW(p: usize) -> H { if p == 0 { return 0; } made(Asked::read(p, true)) }
    CreateFontIndirectA(p: usize) -> H { if p == 0 { return 0; } made(Asked::read(p, false)) }
    CreateFontIndirectExW(p: usize) -> H { CreateFontIndirectW(p) }
    CreateFontIndirectExA(p: usize) -> H { CreateFontIndirectA(p) }
    GetTextMetricsW(d: H, p: usize) -> i32 { if p == 0 { return 0; } copy(&of(d).metrics(true), p); 1 }
    GetTextMetricsA(d: H, p: usize) -> i32 { if p == 0 { return 0; } copy(&of(d).metrics(false), p); 1 }
    GetTextExtentPoint32W(d: H, t: W, n: i32, o: *mut [i32; 2]) -> i32 { extent(d, units_w(t, n), 0, std::ptr::null_mut(), std::ptr::null_mut(), o) }
    GetTextExtentPoint32A(d: H, t: A, n: i32, o: *mut [i32; 2]) -> i32 { extent(d, units_a(t, n), 0, std::ptr::null_mut(), std::ptr::null_mut(), o) }
    GetTextExtentPointW(d: H, t: W, n: i32, o: *mut [i32; 2]) -> i32 { GetTextExtentPoint32W(d, t, n, o) }
    GetTextExtentPointA(d: H, t: A, n: i32, o: *mut [i32; 2]) -> i32 { GetTextExtentPoint32A(d, t, n, o) }
    GetTextExtentExPointW(d: H, t: W, n: i32, most: i32, fit: *mut i32, places: *mut i32, o: *mut [i32; 2]) -> i32 { extent(d, units_w(t, n), most, fit, places, o) }
    GetTextExtentExPointA(d: H, t: A, n: i32, most: i32, fit: *mut i32, places: *mut i32, o: *mut [i32; 2]) -> i32 { extent(d, units_a(t, n), most, fit, places, o) }
    GetCharWidth32W(d: H, a: u32, b: u32, to: *mut i32) -> i32 { widths(d, a, b, to, true) }
    GetCharWidth32A(d: H, a: u32, b: u32, to: *mut i32) -> i32 { widths(d, a, b, to, false) }
    GetCharWidthW(d: H, a: u32, b: u32, to: *mut i32) -> i32 { widths(d, a, b, to, true) }
    GetCharWidthA(d: H, a: u32, b: u32, to: *mut i32) -> i32 { widths(d, a, b, to, false) }
    GetTextCharset(d: H) -> i32 { if of(d).file.is_some_and(|f| f.about.symbols) { 2 } else { 0 } }
    GetTextFaceW(d: H, n: i32, to: usize) -> i32 { face(d, n, to, true) }
    GetTextFaceA(d: H, n: i32, to: usize) -> i32 { face(d, n, to, false) }
    EnumFontFamiliesExW(d: H, p: usize, f: usize, l: isize, z: u32) -> i32 { list(&if p == 0 { [0; 32] } else { name_at(p + 28) }, if p == 0 { 1 } else { rd(p + 23) }, f, l, true) }
    EnumFontFamiliesExA(d: H, p: usize, f: usize, l: isize, z: u32) -> i32 { list(&if p == 0 { [0; 32] } else { short_name_at(p + 28) }, if p == 0 { 1 } else { rd(p + 23) }, f, l, false) }
    EnumFontFamiliesW(d: H, n: usize, f: usize, l: isize) -> i32 { list(&name_at(n), 1, f, l, true) }
    EnumFontFamiliesA(d: H, n: usize, f: usize, l: isize) -> i32 { list(&short_name_at(n), 1, f, l, false) }
    EnumFontsW(d: H, n: usize, f: usize, l: isize) -> i32 { list(&name_at(n), 1, f, l, true) }
    EnumFontsA(d: H, n: usize, f: usize, l: isize) -> i32 { list(&short_name_at(n), 1, f, l, false) }
    GetDialogBaseUnits() -> i32 { 20 << 16 | 8 }
    ChooseFontW(p: usize) -> i32 { choose(p, true) }
    ChooseFontA(p: usize) -> i32 { choose(p, false) }
}
fn more() -> Vec<(&'static str, usize)> { outlines::table() }
use super::outlines;
