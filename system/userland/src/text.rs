//! Letters for programs that draw their own windows: AXIOM's lettering at any size, bold, slanted, or all of one width.
use crate::draw::{self, Face, Glyph};
use std::{collections::HashMap, ops::Deref, sync::{Arc, LazyLock, Mutex}};

/// What letters look like. `line` is the height of a line, `wide` how far to go on after an `x`, or 0 for what goes with the height.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Look { pub line: i32, pub wide: i32, pub bold: bool, pub slanted: bool, pub fixed: bool }
const PLAIN: Look = Look { line: 20, wide: 0, bold: false, slanted: false, fixed: false };

/// How far to go on after a letter, how wide its picture is, how much of that lies before the letter's place, and the picture:
/// 0 to 255 for how much of each dot is covered.
pub struct Letter { pub advance: i32, pub left: i32, pub w: i32, pub dots: Dots }
pub enum Dots { Ready(&'static [u8]), Kept(Arc<Glyph>) }
impl Deref for Dots { type Target = [u8]; fn deref(&self) -> &[u8] { match self { Dots::Ready(d) => d, Dots::Kept(g) => &g.dots } } }

static STROKES: &[u8] = include_bytes!(concat!(env!("AXIOM_FONTS"), "/strokes.bin"));
/// ASCII, ready made.
static UI: &[u8] = include_bytes!(concat!(env!("AXIOM_FONTS"), "/ui.bin"));
static BOLD: &[u8] = include_bytes!(concat!(env!("AXIOM_FONTS"), "/bold.bin"));
fn ready(l: &Look) -> Option<(&'static [u8], &'static Face)> { if *l == PLAIN { Some((UI, &draw::UI)) } else if *l == (Look { bold: true, ..PLAIN }) { Some((BOLD, &draw::BOLD)) } else { None } }
fn face(l: &Look) -> Face { Face::of(l.line, l.wide, l.bold, l.slanted, l.fixed) }

/// What was drawn, for each look: the letters, when one was last asked for, and how many bytes they take.
#[derive(Default)]
struct Kept { looks: HashMap<Look, (HashMap<usize, Arc<Glyph>>, u64, usize)>, clock: u64, bytes: usize }
static KEPT: LazyLock<Mutex<Kept>> = LazyLock::new(Default::default);
/// All sizes of all letters would take 1.5 GB.
const MOST: usize = 8 << 20;
/// What keeping a letter, or a look, takes besides its dots, roughly.
const ALSO: usize = 128;
impl Kept {
    fn get(&mut self, l: &Look, place: usize) -> Arc<Glyph> {
        self.clock += 1;
        if let Some((all, used, _)) = self.looks.get_mut(l) { *used = self.clock; if let Some(g) = all.get(&place) { return g.clone(); } }
        let g = Arc::new(draw::paint(STROKES, place, &face(l)));
        let more = g.dots.len() + ALSO;
        while self.bytes + more + ALSO > MOST && let Some(old) = self.looks.iter().min_by_key(|(_, v)| v.1).map(|(l, _)| *l) { self.bytes -= self.looks.remove(&old).map_or(0, |v| v.2); }
        if !self.looks.contains_key(l) { self.looks.insert(*l, (HashMap::new(), self.clock, ALSO)); self.bytes += ALSO; }
        if let Some((all, _, bytes)) = self.looks.get_mut(l) { all.insert(place, g.clone()); *bytes += more; self.bytes += more; }
        g
    }
}

pub fn letter(l: &Look, c: char) -> Letter {
    if let ' '..='~' = c && let Some((data, f)) = ready(l) {
        let n = (f.w * f.h) as usize;
        let o = 2 + (c as usize - 32) * (n + 1);
        return Letter { advance: data[o] as i32, left: 0, w: f.w, dots: Dots::Ready(&data[o + 1..o + 1 + n]) };
    }
    let g = KEPT.lock().unwrap_or_else(|e| e.into_inner()).get(l, draw::place(STROKES, c));
    Letter { advance: g.advance, left: g.left, w: g.w, dots: Dots::Kept(g) }
}
/// How far to go on after a letter. Draws nothing.
pub fn advance(l: &Look, c: char) -> i32 { draw::advance(STROKES, draw::place(STROKES, c), &face(l)) }
pub fn width(l: &Look, s: &str) -> i32 { let f = face(l); s.chars().fold(0i32, |n, c| n.saturating_add(draw::advance(STROKES, draw::place(STROKES, c), &f))) }
pub fn base(l: &Look) -> i32 { face(l).base() }
pub fn widest(l: &Look) -> i32 { draw::widest(STROKES, &face(l)) }
