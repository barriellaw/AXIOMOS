//! Letters for programs that draw their own windows: AXIOM's lettering at the sizes it has ready.
use crate::draw::{self, Face, Glyph};
use std::sync::OnceLock;

/// How far to go on after a letter, how wide its picture is, and the picture: 0 to 255 for how much of each dot is covered.
pub struct Letter { pub advance: i32, pub w: i32, pub dots: &'static [u8] }
/// ASCII, ready made, how to draw the rest, and what was drawn: one place for each letter there is.
struct Font { data: &'static [u8], face: &'static Face, kept: OnceLock<Vec<OnceLock<Glyph>>> }
static STROKES: &[u8] = include_bytes!(concat!(env!("AXIOM_FONTS"), "/strokes.bin"));
static UI: Font = Font { data: include_bytes!(concat!(env!("AXIOM_FONTS"), "/ui.bin")), face: &draw::UI, kept: OnceLock::new() };
static BOLD: Font = Font { data: include_bytes!(concat!(env!("AXIOM_FONTS"), "/bold.bin")), face: &draw::BOLD, kept: OnceLock::new() };

pub fn letter(bold: bool, c: char) -> Letter {
    let f = if bold { &BOLD } else { &UI };
    if let ' '..='~' = c {
        let n = (f.face.w * f.face.h) as usize;
        let o = 2 + (c as usize - 32) * (n + 1);
        return Letter { advance: f.data[o] as i32, w: f.face.w, dots: &f.data[o + 1..o + 1 + n] };
    }
    let kept = f.kept.get_or_init(|| (0..draw::places(STROKES)).map(|_| OnceLock::new()).collect());
    let i = draw::place(STROKES, c);
    let g = kept[i].get_or_init(|| draw::paint(STROKES, i, f.face));
    Letter { advance: g.advance, w: g.w, dots: &g.dots }
}
pub fn width(bold: bool, s: &str) -> i32 { s.chars().map(|c| letter(bold, c).advance).sum() }
