//! Letters for programs that draw their own windows: AXIOM's lettering at any size, bold, slanted, or all of one width, and those of font files.
use crate::{draw::{self, Face}, typefaces::File};
use std::{collections::HashMap, ops::Deref, sync::{Arc, LazyLock, Mutex}};

/// What letters look like. `line` is the height of a line, `wide` how far to go on after an `x`, or 0 for what goes with the height. `file` is a font file's number, or 0:
/// then `letters` is how high its letters are, and `bold` and `slanted` say what is made of them, not what they are.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Look { pub line: i32, pub letters: i32, pub wide: i32, pub bold: bool, pub slanted: bool, pub fixed: bool, pub file: u32 }
const PLAIN: Look = Look { line: 20, letters: 0, wide: 0, bold: false, slanted: false, fixed: false, file: 0 };

/// How far to go on after a letter, how wide its picture is, how much of that lies before the letter's place, how far below the line's top it begins, and the picture:
/// 0 to 255 for how much of each dot is covered.
pub struct Letter { pub advance: i32, pub left: i32, pub top: i32, pub w: i32, pub dots: Dots }
pub struct Drawn { advance: i32, left: i32, top: i32, w: i32, dots: Vec<u8> }
pub enum Dots { Ready(&'static [u8]), Kept(Arc<Drawn>) }
impl Deref for Dots { type Target = [u8]; fn deref(&self) -> &[u8] { match self { Dots::Ready(d) => d, Dots::Kept(g) => &g.dots } } }

static STROKES: &[u8] = include_bytes!(concat!(env!("AXIOM_FONTS"), "/strokes.bin"));
/// ASCII, ready made.
static UI: &[u8] = include_bytes!(concat!(env!("AXIOM_FONTS"), "/ui.bin"));
static BOLD: &[u8] = include_bytes!(concat!(env!("AXIOM_FONTS"), "/bold.bin"));
fn ready(l: &Look) -> Option<(&'static [u8], &'static Face)> { if *l == PLAIN { Some((UI, &draw::UI)) } else if *l == (Look { bold: true, ..PLAIN }) { Some((BOLD, &draw::BOLD)) } else { None } }
fn face(l: &Look) -> Face { Face::of(l.line, l.wide, l.bold, l.slanted, l.fixed) }

/// What was drawn, for each look: the letters, when one was last asked for, and how many bytes they take.
#[derive(Default)]
struct Kept { looks: HashMap<Look, (HashMap<usize, Arc<Drawn>>, u64, usize)>, clock: u64, bytes: usize }
static KEPT: LazyLock<Mutex<Kept>> = LazyLock::new(Default::default);
/// All sizes of all letters would take 1.5 GB.
const MOST: usize = 8 << 20;
/// What keeping a letter, or a look, takes besides its dots, roughly.
const ALSO: usize = 128;
impl Kept {
    fn get(&mut self, l: &Look, place: usize, paint: impl FnOnce() -> Drawn) -> Arc<Drawn> {
        self.clock += 1;
        if let Some((all, used, _)) = self.looks.get_mut(l) { *used = self.clock; if let Some(g) = all.get(&place) { return g.clone(); } }
        let g = Arc::new(paint());
        let more = g.dots.len() + ALSO;
        while self.bytes + more + ALSO > MOST && let Some(old) = self.looks.iter().min_by_key(|(_, v)| v.1).map(|(l, _)| *l) { self.bytes -= self.looks.remove(&old).map_or(0, |v| v.2); }
        if !self.looks.contains_key(l) { self.looks.insert(*l, (HashMap::new(), self.clock, ALSO)); self.bytes += ALSO; }
        if let Some((all, _, bytes)) = self.looks.get_mut(l) { all.insert(place, g.clone()); *bytes += more; self.bytes += more; }
        g
    }
}

/// A letter that is asked for by what it means, or by its number in a font file.
#[derive(Clone, Copy)] pub enum Which { Char(char), Number(usize) }
/// Where a letter comes from: a file, or AXIOM's own lettering if there is none or it lacks the letter. The only place that decides it: what is measured and what is drawn must agree.
pub fn source<'a>(f: Option<&'a File>, w: Which) -> Result<(&'a File, usize), char> {
    match (w, f) {
        (Which::Char(c), Some(f)) => match f.number(c) { 0 => Err(c), g => Ok((f, g)) },
        (Which::Number(g), Some(f)) if g > 0 && g < f.about.count => Ok((f, g)),
        (Which::Char(c), None) => Err(c),
        _ => Err('\u{ffff}'),
    }
}
/// AXIOM's letters as high as those of a file, and how much lower they begin to stand on the same baseline. They are never higher than 160.
fn lent(l: &Look, f: Option<&File>) -> (Look, i32) {
    let Some(f) = f else { return (*l, 0) };
    let mut own = Look { line: ((5 * l.letters + 2) / 4).clamp(6, 200), bold: l.bold || f.about.weight >= 600, slanted: l.slanted || f.about.slanted, fixed: f.about.fixed, ..PLAIN };
    if l.wide != 0 {
        let (s, x) = (f.size(l.letters, l.wide, false, false), draw::advance(STROKES, draw::place(STROKES, 'x'), &face(&own)) as i64);
        own.wide = ((x * s.across + s.up / 2) / s.up).clamp(1, 2 * own.line as i64) as i32;
    }
    (own, f.base(l.letters) - face(&own).base())
}
fn own(l: &Look, c: char) -> Letter {
    if let ' '..='~' = c && let Some((data, f)) = ready(l) {
        let n = (f.w * f.h) as usize;
        let o = 2 + (c as usize - 32) * (n + 1);
        return Letter { advance: data[o] as i32, left: 0, top: 0, w: f.w, dots: Dots::Ready(&data[o + 1..o + 1 + n]) };
    }
    let place = draw::place(STROKES, c);
    kept(l, place, || { let g = draw::paint(STROKES, place, &face(l)); Drawn { advance: g.advance, left: g.left, top: 0, w: g.w, dots: g.dots } })
}
fn kept(l: &Look, place: usize, paint: impl FnOnce() -> Drawn) -> Letter {
    let g = KEPT.lock().unwrap_or_else(|e| e.into_inner()).get(l, place, paint);
    Letter { advance: g.advance, left: g.left, top: g.top, w: g.w, dots: Dots::Kept(g) }
}
/// `f`: the file whose number is in `l`.
pub fn letter(l: &Look, f: Option<&File>, w: Which) -> Letter {
    match source(f, w) {
        Err(c) => { let (look, lower) = lent(l, f); let g = own(&look, c); Letter { top: lower, ..g } }
        Ok((f, g)) => {
            let advance = room(l, f, g);
            kept(l, g, || {
                let base = f.base(l.letters);
                match f.about.draw(f.data(), g, &f.size(l.letters, l.wide, l.bold, l.slanted), [l.line, 4 * l.line, base, l.line - base]) {
                    Some(i) => Drawn { advance, left: i.left, top: base - i.up, w: i.w, dots: i.dots },
                    // The file has the letter, but its outline makes no sense.
                    None => { let (look, top) = lent(l, Some(f)); let g = draw::missing(&face(&look), 1); Drawn { advance, left: g.left, top, w: g.w, dots: g.dots } }
                }
            })
        }
    }
}
fn room(l: &Look, f: &File, g: usize) -> i32 {
    let (wide, unit) = (f.about.room(f.data(), g).0, f.about.unit * 64);
    ((wide * f.size(l.letters, l.wide, false, false).across + unit / 2) / unit).min(4 * l.line as i64) as i32
}
/// How far to go on after a letter. Draws nothing.
pub fn advance(l: &Look, f: Option<&File>, w: Which) -> i32 {
    match source(f, w) { Ok((f, g)) => room(l, f, g), Err(c) => draw::advance(STROKES, draw::place(STROKES, c), &face(&lent(l, f).0)) }
}
pub fn width(l: &Look, f: Option<&File>, s: &str) -> i32 { s.chars().fold(0i32, |n, c| n.saturating_add(advance(l, f, Which::Char(c)))) }
/// Whether AXIOM's own lettering has a letter.
pub fn has(c: char) -> bool { draw::place(STROKES, c) > 2 }
pub fn base(l: &Look) -> i32 { face(l).base() }
pub fn widest(l: &Look) -> i32 { draw::widest(STROKES, &face(l)) }
