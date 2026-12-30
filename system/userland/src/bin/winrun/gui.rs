//! Windows' windows: enough of user32 and gdi32 for simple apps, drawn on AXIOM's desktop.
use crate::{api, base::*, kernel};
use std::{collections::{HashMap, VecDeque}, sync::{LazyLock, Mutex}, time::{Duration, Instant}};
use userland::*;

type H = usize;
#[path = "res.rs"]
pub mod res;
#[path = "clip.rs"]
pub mod clip;
#[path = "fonts.rs"]
pub mod fonts;
#[path = "outlines.rs"]
pub mod outlines;
use fonts::Font;
#[derive(Clone)] struct Class { name: String, proc: usize, extra: usize, brush: H, menu: usize }
#[derive(Clone, Copy, PartialEq)] enum Kind { Top, Button, Label, Edit, Plain }
/// `caret` and `mark`: in a text box, what lies between them is selected. `font` stays when the program deletes the one it gave, whose number is `given`.
struct Win { ax: u64, parent: H, class: Class, kind: Kind, text: String, x: i32, y: i32, w: i32, h: i32, id: usize, user: usize, extra: HashMap<i32, usize>, bar: i32, menu: H, caret: usize, mark: usize, row: usize, changed: bool, style: u32, dirty: bool, erase: bool, px: Vec<u32>, down: bool, shown: bool, enabled: bool, check: usize, font: Font, given: H }
#[derive(Clone)] enum Tool { Pen(u32, i32), Brush(Option<u32>), Font(Font), Bitmap { w: i32, h: i32, px: Vec<u32> } }
#[derive(Clone)] struct Dc { win: H, bitmap: H, ox: i32, oy: i32, pen: H, brush: H, /** What was selected, and its number. */ font: Font, chosen: H, text: u32, back: u32, opaque: bool, x: i32, y: i32, cw: i32, ch: i32, align: u32 }
#[derive(Clone, Copy, Default)] #[repr(C)] pub struct Msg { hwnd: usize, message: u32, _p: u32, w: usize, l: isize, time: u32, x: i32, y: i32, _q: u32 }
#[derive(Default)]
pub struct State { menus: HashMap<H, Vec<res::Entry>>, ended: HashMap<H, isize>, names: Vec<String>, front: HashMap<H, Vec<(usize, usize, usize)>>, classes: HashMap<String, Class>, wins: HashMap<H, Win>, tools: HashMap<H, Tool>, dcs: HashMap<H, Dc>, /** What `SaveDC` put away. */ saved: HashMap<H, Vec<Dc>>, next: H, queue: VecDeque<Msg>, timers: Vec<(H, usize, u32, Instant, usize)>, focus: H, capture: H, keys: HashMap<u8, bool>, held: HashMap<u8, bool>, /** For each key that is down, by the kernel's number, what the program was told. */ told: HashMap<u8, [u8; 2]>, mouse: (i32, i32), quit: Option<usize>, clip: clip::Clip, click: Option<(H, usize, Instant)> }
static STATE: LazyLock<Mutex<State>> = LazyLock::new(|| Mutex::new(State { next: 0x10000, ..Default::default() }));
fn st() -> std::sync::MutexGuard<'static, State> { STATE.lock().unwrap_or_else(|e| e.into_inner()) }
impl State { fn id(&mut self) -> H { self.next += 8; self.next } }
// Ready-made pens, brushes and fonts have small fixed numbers.
const STOCK: H = 0x100;
/// None: there is nothing with that number, or no longer.
fn tool(s: &State, h: H) -> Option<Tool> {
    if let Some(t) = s.tools.get(&h) { return Some(t.clone()); }
    if (1..=31).contains(&h) { return Some(Tool::Brush(Some(system_colour(h as i32 - 1)))); }
    Some(match h.wrapping_sub(STOCK) { 0 => Tool::Brush(Some(0xFFFFFF)), 1 => Tool::Brush(Some(0xC0C0C0)), 2 => Tool::Brush(Some(0x808080)), 3 => Tool::Brush(Some(0x404040)), 4 => Tool::Brush(Some(0)), 5 => Tool::Brush(None), 6 => Tool::Pen(0xFFFFFF, 1), 7 => Tool::Pen(0, 1), 8 => Tool::Pen(0, 0), 18 => Tool::Brush(Some(0xFFFFFF)), 19 => Tool::Pen(0, 1), i => Tool::Font(Font::stock(i)?) })
}
fn system_colour(i: i32) -> u32 { match i { 5 | 9 | 14 | 20 => 0xFFFFFF, 6 | 7 | 8 | 18 => 0x000000, 13 => 0xD77800, 16 => 0xA0A0A0, 1 => 0x402A1C, 17 => 0x6D6D6D, 21 => 0x404040, _ => 0xF0F0F0 } }
/// Windows stores colours as blue-green-red; the screen wants the reverse.
fn swap(c: u32) -> u32 { (c & 0xFF) << 16 | c & 0xFF00 | c >> 16 & 0xFF }

use userland::text::Which;

/// Somewhere to draw: a window's picture or a bitmap, with an offset and limits.
struct Area<'a> { px: &'a mut [u32], stride: i32, ox: i32, oy: i32, w: i32, h: i32 }
impl Area<'_> {
    fn dot(&mut self, x: i32, y: i32, c: u32) { if x >= 0 && y >= 0 && x < self.w && y < self.h && let Some(p) = self.px.get_mut(((y + self.oy) * self.stride + x + self.ox) as usize) { *p = c; } }
    fn get(&self, x: i32, y: i32) -> u32 { if x >= 0 && y >= 0 && x < self.w && y < self.h { self.px.get(((y + self.oy) * self.stride + x + self.ox) as usize).copied().unwrap_or(0) } else { 0 } }
    fn fill(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: u32) { for y in y0.max(0)..y1.min(self.h) { for x in x0.max(0)..x1.min(self.w) { self.dot(x, y, c); } } }
    fn line(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: u32, w: i32) { let n = (x1 - x0).abs().max((y1 - y0).abs()); let r = (w.max(1) - 1) / 2; for i in 0..n.max(1) { let (x, y) = (x0 + (x1 - x0) * i / n.max(1), y0 + (y1 - y0) * i / n.max(1)); if w <= 1 { self.dot(x, y, c) } else { self.fill(x - r, y - r, x - r + w, y - r + w, c) } } }
    /// The part of it inside a rectangle, and where that begins.
    fn within(&mut self, r: [i32; 4]) -> (Area<'_>, i32, i32) {
        let (x, y) = (r[0].clamp(0, self.w.max(0)), r[1].clamp(0, self.h.max(0)));
        (Area { stride: self.stride, ox: self.ox + x, oy: self.oy + y, w: r[2].min(self.w) - x, h: r[3].min(self.h) - y, px: self.px }, x, y)
    }
    fn text(&mut self, f: &Font, x: i32, y: i32, s: &str, c: u32) { self.letters(f, x, y, s.chars().map(|c| (Which::Char(c), None)), c) }
    /// Letters, and how far to go on after each, if somebody else says so.
    fn letters(&mut self, f: &Font, mut x: i32, y: i32, s: impl Iterator<Item = (Which, Option<i32>)>, c: u32) {
        let from = x;
        for (which, room) in s {
            let l = f.letter(which);
            // Nothing of it can be seen.
            if x.saturating_sub(l.left) < self.w && x.saturating_add(l.w) > 0 {
                for (i, a) in l.dots.iter().enumerate() { if *a > 0 { let (px, py) = (x - l.left + i as i32 % l.w, y.saturating_add(l.top + i as i32 / l.w)); let o = self.get(px, py); let a = *a as u32; let m = |k: u32| ((o >> k & 255) * (255 - a) + (c >> k & 255) * a) / 255 << k; self.dot(px, py, m(0) | m(8) | m(16)); } }
            }
            x = x.saturating_add(room.unwrap_or(l.advance));
        }
        for (at, thick) in f.rules() { let y = y.saturating_add(at); self.fill(from, y, x, y.saturating_add(thick), c); }
    }
}
fn draw<T>(s: &mut State, dc: H, f: impl FnOnce(&mut Area, &Dc, &dyn Fn(H) -> Tool) -> T) -> Option<T> {
    let d = s.dcs.get(&dc)?.clone();
    let tools: HashMap<H, Tool> = [d.pen, d.brush].iter().map(|h| (*h, tool(s, *h).unwrap_or(Tool::Brush(None)))).collect();
    let look = |h: H| tools[&h].clone();
    if d.win != 0 {
        let (mut top, mut ox, mut oy) = (d.win, d.ox, d.oy);
        while let Some(w) = s.wins.get(&top) && w.parent != 0 && w.kind != Kind::Top { ox += w.x; oy += w.y; top = w.parent; }
        let w = s.wins.get_mut(&top)?;
        oy += w.bar;
        let mut a = Area { stride: w.w, ox, oy, w: d.cw.min(w.w - ox), h: d.ch.min(w.h + w.bar - oy), px: &mut w.px };
        return Some(f(&mut a, &d, &look));
    }
    let Some(Tool::Bitmap { w, h, px }) = s.tools.get_mut(&d.bitmap) else { return None };
    let mut a = Area { stride: *w, ox: 0, oy: 0, w: *w, h: *h, px };
    Some(f(&mut a, &d, &look))
}
fn new_dc(s: &mut State, win: H) -> H { let (cw, ch) = s.wins.get(&win).map_or((0, 0), |w| (w.w, w.h)); let id = s.id(); s.dcs.insert(id, Dc { win, bitmap: 0, ox: 0, oy: 0, pen: STOCK + 7, brush: STOCK, font: Font::plain(), chosen: STOCK + 17, text: 0, back: 0xFFFFFF, opaque: true, x: 0, y: 0, cw, ch, align: 0 }); id }
/// The choices of which only one holds, with this one among them: those next to each other in the order they were made. One with 0x2_0000 begins a new group.
fn choices(s: &State, h: H) -> Vec<H> {
    let Some(parent) = s.wins.get(&h).map(|w| w.parent) else { return vec![] };
    let mut v: Vec<H> = s.wins.iter().filter(|(_, w)| w.parent == parent).map(|(k, _)| *k).collect();
    v.sort();
    let is = |k: &H| s.wins.get(k).is_some_and(|w| w.kind == Kind::Button && matches!(w.style & 15, 4 | 9));
    let begins = |k: &H| s.wins.get(k).is_some_and(|w| w.style & 0x2_0000 != 0);
    let at = v.iter().position(|k| *k == h).unwrap_or(0);
    let (mut a, mut b) = (at, at + 1);
    while a > 0 && !begins(&v[a]) && is(&v[a - 1]) { a -= 1; }
    while b < v.len() && !begins(&v[b]) && is(&v[b]) { b += 1; }
    v[a..b].to_vec()
}
/// What a button changes by itself when it is pressed, with the mouse or a key: its tick, and those of the other choices beside it.
fn press(s: &mut State, h: H) {
    let Some(b) = s.wins.get_mut(&h) else { return };
    let style = b.style & 15;
    match style { 3 | 6 => b.check ^= 1, 9 => b.check = 1, _ => {} }
    b.dirty = true;
    if style == 9 { for k in choices(s, h) { if k != h && let Some(o) = s.wins.get_mut(&k) && o.style & 15 == 9 { o.check = 0; o.dirty = true; } } }
}
fn drop_dc(s: &mut State, d: H) { s.dcs.remove(&d); s.saved.remove(&d); }
fn top_of(s: &State, mut h: H) -> H { while let Some(w) = s.wins.get(&h) && w.kind != Kind::Top && w.parent != 0 { h = w.parent; } h }
/// Shows a window's picture on the desktop.
fn present(h: H) { let s = st(); let t = top_of(&s, h); if let Some(w) = s.wins.get(&t) && w.ax != 0 && w.shown { syscall(WIN_PAINT, [w.ax, w.px.as_ptr() as u64, 0, 0, 0, 0]); } }
fn post(s: &mut State, h: H, m: u32, w: usize, l: isize) { let (x, y) = s.mouse; s.queue.push_back(Msg { hwnd: h, message: m, w, l, x, y, ..Default::default() }); }
fn send(h: H, m: u32, w: usize, l: isize) -> isize {
    let p = { let s = st(); match s.wins.get(&h) { Some(x) => x.class.proc, None => return 0 } };
    let f: extern "win64" fn(H, u32, usize, isize) -> isize = unsafe { std::mem::transmute(p) };
    f(h, m, w, l)
}
fn invalidate(s: &mut State, h: H, erase: bool) { let kids: Vec<H> = s.wins.iter().filter(|(_, w)| w.parent == h && w.kind != Kind::Top).map(|(k, _)| *k).collect(); if let Some(w) = s.wins.get_mut(&h) { w.dirty = true; w.erase |= erase; } for k in kids { invalidate(s, k, erase); } }

/// Marks the last message as a person's doing. A program can post the same, but no key goes down by that.
fn came(s: &mut State) { if let Some(m) = s.queue.back_mut() { m._q = 1; } }
/// Says that a key went down or came up, with every number it has for the program.
fn told_of(s: &mut State, to: H, vks: [u8; 2], down: bool) {
    for vk in &vks[..if vks[1] == 0 { 1 } else { 2 }] {
        // Of two Shifts one may still be down.
        let still = down || s.told.values().any(|t| t.contains(vk));
        s.held.insert(*vk, still);
        post(s, to, if down { 0x100 } else { 0x101 }, *vk as usize, if down { 1 } else { 0xC000_0001u32 as i32 as isize });
        if still == down { came(s); }
    }
}
/// A key, from the event about it. An open menu hands on what is let go of behind it.
fn typed(s: &mut State, top: H, e: &[u32; 6]) {
    let (down, code, mods) = (e[1] == 1, e[2] as u8, e[4]);
    let to = if s.wins.contains_key(&s.focus) { s.focus } else { top };
    // Right Alt is Control and Alt where it is for the third level. Programs know by both that an @ is no shortcut.
    let now = if code == 0xB8 && mods & 8 != 0 { [0x11, 0x12] } else { [keys::windows(e[5] as u8, code), 0] };
    // Some keys came up without a word: too many events, or right Alt means something else by now. The event says what is really down,
    // but with the third level not whether Control and Alt are.
    let gone = |c: u8, vks: &[u8; 2]| match c { 0x2A | 0x36 => mods & 1 == 0, 0x1D | 0x9D => mods & 10 == 0, 0x38 | 0xB8 => mods & 12 == 0 || vks[1] != 0 && mods & 8 == 0, _ => false };
    let mut old: Vec<u8> = s.told.iter().filter(|(c, vks)| (down || **c != code) && gone(**c, vks)).map(|(c, _)| *c).collect();
    old.sort();
    for c in old { if let Some(vks) = s.told.remove(&c) { told_of(s, to, vks, false); } }
    // What went down comes up, whatever that key would mean by now.
    let vks = if down { s.told.insert(code, now); now } else { s.told.remove(&code).unwrap_or(now) };
    told_of(s, to, vks, down);
    // With Alt it is no text.
    if down && e[3] != 0 { let c = if e[3] == 0x7F { 8 } else { e[3] }; post(s, to, if mods & 4 != 0 { 0x106 } else { 0x102 }, c as usize, 1); if let Some(m) = s.queue.back_mut() { m._q = 2; } }
}
/// Turns AXIOM's events into Windows messages.
fn pump(wait: Duration) {
    let mut e = [0u32; 6];
    let mut wait = wait.as_millis() as u64;
    while syscall(WIN_EVENT, [e.as_mut_ptr() as u64, wait, 0, 0, 0, 0]) == 1 {
        wait = 0;
        let mut s = st();
        let Some(top) = s.wins.iter().find(|(_, w)| w.ax == e[0] as u64 && w.ax != 0).map(|(h, _)| *h) else { continue };
        match e[1] {
            1 | 6 => {
                typed(&mut s, top, &e);
            }
            k @ (2..=4) => {
                let (x, y) = (e[2] as i32, e[3] as i32 - s.wins[&top].bar);
                if y < 0 && s.capture == 0 { if k == 3 { drop(s); res::bar_click(top, x); } continue; }
                s.mouse = (x, y);
                let mut to = top;
                let (mut lx, mut ly) = (x, y);
                if s.capture != 0 && s.wins.contains_key(&s.capture) { to = s.capture; let mut c = to; while let Some(w) = s.wins.get(&c) && w.kind != Kind::Top { lx -= w.x; ly -= w.y; c = w.parent; } }
                else { while let Some((h, cx, cy)) = s.wins.iter().find(|(_, w)| w.parent == to && w.kind != Kind::Top && w.shown && w.enabled && lx >= w.x && ly >= w.y && lx < w.x + w.w && ly < w.y + w.h).map(|(h, w)| (*h, w.x, w.y)) { to = h; lx -= cx; ly -= cy; } }
                let m = match (k, e[4]) { (2, _) => 0x200, (3, 2) => 0x204, (4, 2) => 0x205, (3, _) => 0x201, _ => 0x202 };
                let held = if k == 2 { (e[4] & 1) as usize } else { (k == 3) as usize };
                s.held.insert(1, held != 0);
                post(&mut s, to, m, held, ((ly as u16 as u32) << 16 | lx as u16 as u32) as isize);
                came(&mut s);
            }
            5 => post(&mut s, top, 0x10, 0, 0),
            7 => { let (x, y) = s.mouse; let to = if s.wins.contains_key(&s.focus) { s.focus } else { top }; post(&mut s, to, 0x20A, ((-(e[2] as i32) * 120) as usize & 0xFFFF) << 16, ((y as u32) << 16 | x as u32) as isize) }
            _ => {}
        }
    }
}
/// The first key that waits goes to what has the focus now, not to what had it when the key was pressed: a Tab before it may have been handled since.
/// Its letter goes where the key went.
fn aim(s: &mut State) {
    let Some(i) = s.queue.iter().position(|m| m._q != 0 && (0x100..=0x106).contains(&m.message)) else { return };
    let to = s.focus;
    if s.queue[i]._q != 1 || !s.wins.contains_key(&to) || top_of(s, to) != top_of(s, s.queue[i].hwnd) { return; }
    s.queue[i].hwnd = to;
    for m in s.queue.iter_mut().skip(i + 1).take_while(|m| m._q == 2) { m.hwnd = to; }
}
/// The next message, if any: posted ones first, then quit, repaints and timers.
fn next(filter: H, remove: bool) -> Option<Msg> {
    let mut s = st();
    aim(&mut s);
    if let Some(i) = s.queue.iter().position(|m| filter == 0 || m.hwnd == filter) {
        let m = s.queue[i];
        if remove {
            s.queue.remove(i);
            // A key counts as down from the message that says so, not from when it was pressed: a slow program would find Control up again when it comes to the V.
            if m._q == 1 { match m.message { 0x100 | 0x101 => { s.keys.insert(m.w as u8, m.message == 0x100); } _ => { s.keys.insert(1, m.w & 1 != 0); } } }
        }
        return Some(m);
    }
    // None of a person's messages is left, so what is down now counts. Some may have gone with their window.
    if s.queue.iter().all(|m| m._q != 1) && s.keys != s.held { s.keys = s.held.clone(); }
    if let Some(c) = s.quit { if remove { s.quit = None; } return Some(Msg { message: 0x12, w: c, ..Default::default() }); }
    // Parents paint before the controls that sit on top of them.
    if let Some(h) = s.wins.iter().filter(|(_, w)| w.dirty && w.shown).map(|(h, _)| *h).min() { return Some(Msg { hwnd: h, message: 0xF, ..Default::default() }); }
    let now = Instant::now();
    if let Some(t) = s.timers.iter_mut().find(|t| t.3 <= now) { if remove { t.3 = now + Duration::from_millis(t.2 as u64); } return Some(Msg { hwnd: t.0, message: 0x113, w: t.1, l: t.4 as isize, ..Default::default() }); }
    None
}
fn dispatch(m: &Msg) -> isize {
    if m.message == 0x113 && m.l != 0 { let f: extern "win64" fn(H, u32, usize, u32) = unsafe { std::mem::transmute(m.l) }; f(m.hwnd, 0x113, m.w, 0); return 0; }
    let r = send(m.hwnd, m.message, m.w, m.l);
    // A program that ignores a repaint request would otherwise get it forever.
    if m.message == 0xF { let mut s = st(); if let Some(w) = s.wins.get_mut(&m.hwnd) { w.dirty = false; } drop(s); present(m.hwnd); }
    r
}

/// Column and line of a place in a text, and back.
fn place(t: &str, at: usize) -> (usize, usize) { let (mut x, mut y) = (0, 0); for c in t.chars().take(at) { if c == '\n' { y += 1; x = 0; } else { x += 1; } } (x, y) }
fn index(t: &str, x: usize, y: usize) -> usize { let n = t.matches('\n').count(); let mut at = 0; for (i, l) in t.split('\n').enumerate() { let k = l.chars().count(); if i == y.min(n) { return at + x.min(k); } at += k + 1; } at }
/// A text box's text the way Windows gives it out, with both line-end characters.
fn given(w: &Win) -> String { if w.kind == Kind::Edit { w.text.replace('\n', "\r\n") } else { w.text.clone() } }
/// A place in a text box's text as Windows counts it, and back: in UTF-16, a line's end as two.
fn units(c: char) -> usize { if c == '\n' { 2 } else { c.len_utf16() } }
fn told(t: &str, at: usize) -> usize { t.chars().take(at).map(units).sum() }
fn meant(t: &str, at: usize) -> usize { let mut n = 0; t.chars().take_while(|c| { n += units(*c); n <= at }).count() }
const PASSWORD: u32 = 0x20; const FIXED: u32 = 0x800; const LINES: u32 = 4;
impl Win {
    /// What is selected, from where to where.
    fn chosen(&self) -> (usize, usize) { (self.caret.min(self.mark), self.caret.max(self.mark)) }
    fn part(&self) -> String { let (a, b) = self.chosen(); self.text.chars().skip(a).take(b - a).collect() }
    /// Puts a text in place of what is selected.
    fn replace(&mut self, t: &str) {
        let t = t.replace("\r\n", "\n").replace('\r', "\n");
        let t = if self.style & LINES != 0 { &t[..] } else { t.split('\n').next().unwrap_or("") };
        let (a, b) = self.chosen();
        let at = |k: usize| self.text.char_indices().nth(k).map_or(self.text.len(), |x| x.0);
        let (from, to) = (at(a), at(b));
        self.text.replace_range(from..to, t);
        self.caret = a + t.chars().count();
        self.mark = self.caret;
        (self.changed, self.dirty) = (true, true);
    }
    /// What the box shows: a password only as dots.
    fn face(&self) -> String { if self.kind == Kind::Edit && self.style & PASSWORD != 0 { self.text.chars().map(|c| if c == '\n' { c } else { '•' }).collect() } else { self.text.clone() } }
    /// How far a long line is slid sideways to keep the caret in view.
    fn slide(&self) -> i32 { let (x, y) = place(&self.text, self.caret); let here: String = self.face().split('\n').nth(y).unwrap_or("").chars().take(x).collect(); (self.font.width(&here) - self.w + 16).max(0) }
    /// The place under the mouse.
    fn under(&self, l: isize) -> usize {
        let (x, y) = (l as i16 as i32 - 6 + self.slide(), ((l >> 16) as i16 as i32 - 3).div_euclid(self.font.line()));
        let y = (self.row as i32 + y).clamp(0, self.text.matches('\n').count() as i32) as usize;
        let mut run = 0;
        let n = self.face().split('\n').nth(y).unwrap_or("").chars().take_while(|k| { let a = self.font.advance(*k); run += a; run - a / 2 <= x }).count();
        index(&self.text, n, y)
    }
    /// Selects the word at a place, or the one letter there that belongs to none.
    fn word(&mut self, at: usize) {
        let t: Vec<char> = self.text.chars().collect();
        let of = |i: usize| t.get(i).is_some_and(|c| c.is_alphanumeric() || *c == '_');
        let (mut a, mut b) = (at, at);
        while a > 0 && of(a - 1) { a -= 1; }
        while of(b) { b += 1; }
        if a == b && t.get(b).is_some_and(|c| *c != '\n') { b += 1; }
        // Dots don't say where a word ends.
        (self.mark, self.caret) = if self.style & PASSWORD != 0 { (0, t.len()) } else { (a, b) };
    }
}
/// Buttons, labels and text boxes behave the same in every program, so they live here.
unsafe extern "win64" fn control(h: H, m: u32, w: usize, l: isize) -> isize {
    let mut s = st();
    let down = |k: u8| s.keys.get(&k).copied().unwrap_or(false);
    let (shift, ctrl, drags) = (down(0x10), down(0x11) && !down(0x12), s.capture == h);
    let Some(c) = s.wins.get_mut(&h) else { return 0 };
    let (kind, parent, id, style) = (c.kind, c.parent, c.id, c.style & 15);
    let free = c.enabled && c.style & FIXED == 0;
    let (font, high) = (c.font.clone(), c.font.line());
    let mut tell = None;
    let mut not = None;
    // The keys for cutting, copying and pasting do what the messages do.
    let m = match (m, w) { (0x100, 0x58) if ctrl && kind == Kind::Edit => 0x300, (0x100, 0x2E) if shift && kind == Kind::Edit => 0x300, (0x100, 0x43 | 0x2D) if ctrl && kind == Kind::Edit => 0x301, (0x100, 0x56) if ctrl && kind == Kind::Edit => 0x302, (0x100, 0x2D) if shift && kind == Kind::Edit => 0x302, _ => m };
    match (m, kind) {
        (0xF, _) => {
            let (text, down, on, focus) = (c.face(), c.down, c.enabled, h);
            let (slide, (from, to), kept) = (if kind == Kind::Edit { c.slide() } else { 0 }, c.chosen(), c.style & 0x100 != 0);
            let (cw, ch, check) = (c.w, c.h, c.check);
            if kind == Kind::Edit { let (rows, y) = (((ch - 6) / high).max(1) as usize, place(&c.text, c.caret).1); if y < c.row { c.row = y; } if y >= c.row + rows { c.row = y + 1 - rows; } }
            let (caret, row) = (c.caret, c.row);
            c.dirty = false;
            let focus = s.focus == focus;
            let dc = new_dc(&mut s, h);
            let ink = if on { 0x101828 } else { 0x98A2B3 };
            draw(&mut s, dc, |a, _, _| match kind {
                Kind::Button if matches!(style, 2 | 3 | 4 | 9) => { a.fill(0, 0, cw, ch, 0xF0F0F0); let y = ch / 2 - 7; if focus { a.fill(0, 0, cw, ch, 0x2F6BFF); a.fill(1, 1, cw - 1, ch - 1, 0xF0F0F0); } a.fill(0, y, 15, y + 15, 0x667085); a.fill(1, y + 1, 14, y + 14, 0xFFFFFF); if check != 0 { a.fill(3, y + 3, 12, y + 12, 0x2F6BFF); } a.text(&font, 21, (ch - high) / 2, &text, ink); }
                Kind::Button => { a.fill(0, 0, cw, ch, if focus { 0x2F6BFF } else { 0xAEB7C6 }); a.fill(1, 1, cw - 1, ch - 1, if down { 0xD3DCEC } else { 0xFBFCFE }); if !down { a.fill(1, ch - 3, cw - 1, ch - 1, 0xDDE3EE); } a.text(&font, (cw - font.width(&text)) / 2, (ch - high) / 2, &text.replace('&', ""), ink); }
                Kind::Label => { a.fill(0, 0, cw, ch, 0xF0F0F0); for (i, t) in text.lines().enumerate() { let x = match style { 1 => (cw - font.width(t)) / 2, 2 => cw - font.width(t), _ => 0 }; a.text(&font, x, i as i32 * high, t, ink); } }
                _ => {
                    a.fill(0, 0, cw, ch, if focus { 0x2F6BFF } else { 0xAEB7C6 });
                    a.fill(1, 1, cw - 1, ch - 1, 0xFFFFFF);
                    let (rows, (cx, cy)) = (((ch - 6) / high).max(1) as usize, place(&text, caret));
                    let upto = |t: &str, k: usize| font.width(&t.chars().take(k).collect::<String>());
                    let here = upto(text.split('\n').nth(cy).unwrap_or(""), cx);
                    let mut first = 0;
                    for (i, t) in text.split('\n').enumerate().take(row + rows) {
                        let (n, y) = (t.chars().count(), 3 + (i as i32 - row as i32) * high);
                        if i >= row {
                            // A line whose end is selected as well is marked a little further.
                            if from < to && (focus || kept) && from <= first + n && to > first { let (l, r) = (upto(t, from.saturating_sub(first)), upto(t, to - first) + if to > first + n { 5 } else { 0 }); a.fill((6 - slide + l).max(1), y, (6 - slide + r).min(cw - 1), y + high, 0xB5CCFF); }
                            a.text(&font, 6 - slide, y, t, ink);
                        }
                        first += n + 1;
                    }
                    if focus && cy >= row && cy < row + rows { let x = 6 - slide + here; a.fill(x, 4 + (cy - row) as i32 * high, x + 1, 1 + (cy - row + 1) as i32 * high, 0x2F6BFF); }
                }
            });
            drop_dc(&mut s, dc);
        }
        // 0, or what is no font, is the default one.
        (0x30, _) => { let f = match tool(&s, w) { Some(Tool::Font(f)) => Some(f), _ => None }; if let Some(c) = s.wins.get_mut(&h) { (c.given, c.font, c.dirty) = (if f.is_some() { w } else { 0 }, f.unwrap_or_else(Font::plain), true); } }
        (0x31, _) => return c.given as isize,
        (0x201, Kind::Button) => { c.down = true; c.dirty = true; s.capture = h; let old = std::mem::replace(&mut s.focus, h); if let Some(o) = s.wins.get_mut(&old) { o.dirty = true; } }
        (0x202, Kind::Button) => { let hit = c.down && (l as i16 as i32) >= 0 && (l as i16 as i32) < c.w && ((l >> 16) as i16 as i32) >= 0 && ((l >> 16) as i16 as i32) < c.h; c.down = false; c.dirty = true; s.capture = 0; if hit { press(&mut s, h); tell = Some(0); } }
        (0x102, Kind::Button) if w == 13 => tell = Some(0),
        (0x102, Kind::Button) if w == 32 => { press(&mut s, h); tell = Some(0); }
        (0xF5, Kind::Button) => { press(&mut s, h); tell = Some(0); }
        (0xF0, _) => return c.check as isize,
        (0xF1, _) => { c.check = w; c.dirty = true; }
        (0x201, Kind::Edit) => {
            c.caret = c.under(l);
            if !shift { c.mark = c.caret; }
            c.dirty = true;
            let at = c.caret;
            let again = s.click.take().is_some_and(|(o, a, t)| (o, a) == (h, at) && t.elapsed() < Duration::from_millis(500));
            if again { if let Some(c) = s.wins.get_mut(&h) { c.word(at); } } else { s.click = Some((h, at, Instant::now())); s.capture = h; }
            let old = std::mem::replace(&mut s.focus, h);
            if let Some(o) = s.wins.get_mut(&old) { o.dirty = true; }
        }
        (0x200, Kind::Edit) if w & 1 != 0 && drags => { let at = c.under(l); if at != c.caret { c.caret = at; c.dirty = true; } }
        (0x202, Kind::Edit) => if s.capture == h { s.capture = 0; },
        // The characters that Control and a letter make do nothing here: a program with Control+V in its own menu would paste twice.
        (0x102, Kind::Edit) if free => {
            let many = c.style & LINES != 0;
            let new = match w as u32 { 8 => { if c.caret == c.mark { c.mark = c.caret.saturating_sub(1); } if c.caret == c.mark { None } else { Some(String::new()) } } 13 | 10 if many => Some("\n".into()), 9 if many => Some("    ".into()), k if k >= 32 => char::from_u32(k).map(String::from), _ => None };
            if let Some(t) = new { c.replace(&t); tell = Some(0x300); }
        }
        (0x300 | 0x301, Kind::Edit) => {
            let t = c.part();
            if t.is_empty() || c.style & PASSWORD != 0 { return 0; }
            not = clip::alone(&mut s.clip, h, &t).err();
            if m == 0x300 && free && not.is_none() { s.wins.get_mut(&h).unwrap().replace(""); tell = Some(0x300); }
        }
        (0x302, Kind::Edit) => if free && let Ok((t, _)) = clip_get() && !t.is_empty() { c.replace(&t); tell = Some(0x300); },
        (0x303, Kind::Edit) => if free && c.caret != c.mark { c.replace(""); tell = Some(0x300); },
        (0xC2, Kind::Edit) => { let t = unsafe { astr(l as A) }; c.replace(&t); tell = Some(0x300); }
        (0x100, Kind::Edit) if ctrl && w == 0x41 => { (c.mark, c.caret, c.dirty) = (0, c.text.chars().count(), true); }
        (0x100, Kind::Edit) => {
            let (x, y) = place(&c.text, c.caret);
            let page = ((c.h - 6) / high).max(1) as usize;
            let n = c.text.chars().count();
            let (a, b) = c.chosen();
            match w { 0x25 => c.caret = if a < b && !shift { a } else { c.caret.saturating_sub(1) }, 0x27 => c.caret = if a < b && !shift { b } else { (c.caret + 1).min(n) }, 0x24 if ctrl => c.caret = 0, 0x23 if ctrl => c.caret = n, 0x26 => c.caret = index(&c.text, x, y.saturating_sub(1)), 0x28 => c.caret = index(&c.text, x, y + 1), 0x21 => c.caret = index(&c.text, x, y.saturating_sub(page)), 0x22 => c.caret = index(&c.text, x, y + page), 0x24 => c.caret = index(&c.text, 0, y), 0x23 => c.caret = index(&c.text, usize::MAX, y),
                0x2E if free && (a < b || b < n) => { if a == b { c.mark = b + 1; } c.replace(""); tell = Some(0x300); }
                _ => return 0 }
            if !shift { c.mark = c.caret; }
            c.dirty = true;
        }
        (0xB0, Kind::Edit) => { let (a, b) = c.chosen(); let (a, b) = (told(&c.text, a) as u32, told(&c.text, b) as u32); unsafe { if w != 0 { wr(w, a); } if l != 0 { wr(l as usize, b); } } return if b > 0xFFFF { -1 } else { (a | b << 16) as isize }; }
        (0xB1, Kind::Edit) => { if w as i32 == -1 { c.mark = c.caret; } else { let n = c.text.chars().count(); let at = |k: i32| if k < 0 { n } else { meant(&c.text, k as usize) }; (c.mark, c.caret) = (at(w as i32), at(l as i32)); } c.dirty = true; }
        (0xB8, Kind::Edit) => return c.changed as isize,
        (0xB9, Kind::Edit) => c.changed = w != 0,
        (0xBA, Kind::Edit) => return c.text.matches('\n').count() as isize + 1,
        (0xBB, Kind::Edit) => { let y = if w as i32 == -1 { place(&c.text, c.caret).1 } else { w }; return if y > c.text.matches('\n').count() { -1 } else { told(&c.text, index(&c.text, 0, y)) as isize }; }
        (0xC9 | 0x436, Kind::Edit) => { let k = if w as i32 == -1 { c.chosen().0 } else { meant(&c.text, w) }; return place(&c.text, k).1 as isize; }
        (0xC | 0xD | 0xE, _) => { drop(s); return unsafe { DefWindowProcA(h, m, w, l) }; }
        _ => {}
    }
    drop(s);
    if m == 0xF { present(h); }
    if let Some(e) = not { message("Not copied", if e.raw_os_error() == Some(12) { "There isn't enough free memory to copy this." } else { "This is too much to copy at once." }); }
    if let Some(code) = tell { send(parent, 0x111, (code as usize) << 16 | id & 0xFFFF, h as isize); }
    0
}
fn create(class: &str, title: &str, style: u32, mut x: i32, mut y: i32, mut w: i32, mut h: i32, parent: H, id: usize, param: usize, wide_text: bool) -> H {
    let mut s = st();
    let built_in = match class.to_lowercase().as_str() { "button" => Some(Kind::Button), "static" => Some(Kind::Label), "edit" | "richedit20w" | "richedit20a" => Some(Kind::Edit), _ => None };
    let child = style & 0x4000_0000 != 0 && parent != 0;
    let (kind, c) = match (built_in, s.classes.get(&class.to_lowercase())) { (Some(k), _) => (k, Class { name: class.into(), proc: control as *const () as usize, extra: 0, brush: 16, menu: 0 }), (None, Some(c)) => (if child { Kind::Plain } else { Kind::Top }, c.clone()), _ => { drop(s); set_error(1407); return 0 } };
    let screen = syscall(SCREEN, [0; 6]);
    let (sw, sh) = if screen > 0 { ((screen >> 32) as i32, screen as i32) } else { (1280, 800) };
    if x == i32::MIN { (x, y) = (0, 0); }
    if w == i32::MIN { (w, h) = (640, 480); }
    // A top window's size includes its frame; what the program draws in is smaller.
    let menu = if kind != Kind::Top { 0 } else if id != 0 { id } else if c.menu != 0 { drop(s); let m = unsafe { res::load_menu(0, c.menu) }; s = st(); m } else { 0 };
    let bar = if menu != 0 { res::BAR } else { 0 };
    if kind == Kind::Top && style & 0xC0_0000 == 0xC0_0000 { w -= 16; h -= 39 + bar; }
    if kind == Kind::Top { w = w.min(sw - 20); h = h.min(sh - 100); }
    let (w, h) = (w.max(1), h.max(1));
    let ax = if kind == Kind::Top { let t = cstr(title); let r = syscall(WIN_CREATE, [t.as_ptr() as u64, w as u64, (h + bar) as u64, 0, 0, 0]); if r < 0 { drop(s); set_error(8); return 0; } r as u64 } else { 0 };
    let hwnd = s.id();
    let extra = c.extra;
    s.wins.insert(hwnd, Win { ax, parent, kind, text: if kind == Kind::Edit { title.replace("\r\n", "\n") } else { title.into() }, x, y, w, h, id, user: 0, extra: HashMap::new(), bar, menu, caret: 0, mark: 0, row: 0, changed: false, style, dirty: true, erase: true, px: if ax != 0 { vec![0xFFFFFF; (w * (h + bar)) as usize] } else { vec![] }, font: Font::plain(), given: 0, down: false, shown: style & 0x1000_0000 != 0, enabled: style & 0x0800_0000 == 0, check: 0, class: c });
    let _ = extra;
    res::draw_bar(&mut s, hwnd);
    drop(s);
    if built_in.is_none() {
        let (cn, tn) = if wide_text { (wide(class).iter().flat_map(|c| c.to_le_bytes()).collect::<Vec<u8>>(), wide(title).iter().flat_map(|c| c.to_le_bytes()).collect::<Vec<u8>>()) } else { (cstr(class), cstr(title)) };
        let cs: [usize; 10] = [param, kernel::image(), id, parent, (h as u32 as usize) | (w as u32 as usize) << 32, (y as u32 as usize) | (x as u32 as usize) << 32, style as usize, tn.as_ptr() as usize, cn.as_ptr() as usize, 0];
        send(hwnd, 0x24, 0, [0u8; 64].as_ptr() as isize);
        if send(hwnd, 0x81, 0, cs.as_ptr() as isize) == 0 || send(hwnd, 1, 0, cs.as_ptr() as isize) == -1 { destroy(hwnd); return 0; }
        send(hwnd, 5, 0, ((h as isize) << 16) | w as isize);
    }
    hwnd
}
/// Gives a window a new size inside its frame.
fn resize(h: H, w: i32, t: i32) {
    let mut s = st();
    let Some(v) = s.wins.get_mut(&h) else { return };
    let (w, t) = (w.clamp(1, 4000), t.clamp(1, 4000));
    let same = (v.w, v.h) == (w, t);
    (v.w, v.h) = (w, t);
    if v.kind == Kind::Top {
        let n = (w * (t + v.bar)) as usize;
        if v.px.len() != n || !same { v.px = vec![0xFFFFFF; n]; syscall(WIN_SIZE, [v.ax, w as u64, (t + v.bar) as u64, 0, 0, 0]); }
        res::draw_bar(&mut s, h);
    }
    invalidate(&mut s, h, true);
    drop(s);
    if !same { send(h, 5, 0, ((t as isize) << 16) | w as isize); }
}
fn destroy(h: H) {
    let kids: Vec<H> = st().wins.iter().filter(|(_, w)| w.parent == h).map(|(k, _)| *k).collect();
    send(h, 2, 0, 0);
    for k in kids { destroy(k); }
    send(h, 0x82, 0, 0);
    let mut s = st();
    if let Some(w) = s.wins.remove(&h) && w.ax != 0 { syscall(WIN_CLOSE, [w.ax, 0, 0, 0, 0, 0]); }
    s.timers.retain(|t| t.0 != h);
    s.queue.retain(|m| m.hwnd != h);
}
/// Both forms of the class description keep the parts used here in the same places.
unsafe fn register(p: usize, wide_text: bool) -> u16 {
    unsafe {
        let (proc, extra, brush, name) = (rd::<usize>(p + 8), rd::<u32>(p + 20) as usize, rd::<usize>(p + 48), rd::<usize>(p + 64));
        let n = if name < 65536 { format!("#{name}") } else if wide_text { wstr(name as W) } else { astr(name as A) };
        let mut s = st();
        s.classes.insert(n.to_lowercase(), Class { name: n, proc, extra, brush, menu: rd(p + 56) });
        0xC000 + s.classes.len() as u16
    }
}
fn class_name(p: usize, w: bool) -> String { if p < 65536 { let s = st(); let i = p.wrapping_sub(0xC001); s.classes.values().nth(i).map(|c| c.name.clone()).unwrap_or_default() } else { unsafe { if w { wstr(p as W) } else { astr(p as A) } } } }
unsafe fn write_text(dc: H, s: &str, r: *mut [i32; 4], f: u32) -> i32 {
    let mut g = st();
    let Some(font) = g.dcs.get(&dc).map(|d| d.font.clone()) else { return 0 };
    let high = font.line();
    let rc = unsafe { *r };
    let text = if f & 0x800 != 0 { s.to_string() } else { s.replace("&", "") };
    let mut lines: Vec<String> = Vec::new();
    for l in if f & 0x20 != 0 { vec![text.replace(['\r', '\n'], " ")] } else { text.replace('\r', "").split('\n').map(String::from).collect() } {
        if f & 0x10 == 0 { lines.push(l); continue; }
        let mut cur = String::new();
        for w in l.split(' ') { let t = if cur.is_empty() { w.to_string() } else { format!("{cur} {w}") }; if font.width(&t) > rc[2] - rc[0] && !cur.is_empty() { lines.push(std::mem::replace(&mut cur, w.into())); } else { cur = t; } }
        lines.push(cur);
    }
    let h = lines.len() as i32 * high;
    if f & 0x400 != 0 { let w = lines.iter().map(|l| font.width(l)).max().unwrap_or(0); unsafe { *r = [rc[0], rc[1], rc[0] + w, rc[1] + h] }; return h; }
    let y = if f & 4 != 0 { rc[1] + (rc[3] - rc[1] - h) / 2 } else if f & 8 != 0 { rc[3] - h } else { rc[1] };
    draw(&mut g, dc, |a, d, _| for (i, l) in lines.iter().enumerate() { let w = font.width(l); let x = if f & 1 != 0 { rc[0] + (rc[2] - rc[0] - w) / 2 } else if f & 2 != 0 { rc[2] - w } else { rc[0] }; let y = y + i as i32 * high; if d.opaque { a.fill(x, y, x + w, y + high, swap(d.back)); } a.text(&font, x, y, l, swap(d.text)); });
    h
}
fn text_out(dc: H, x: i32, y: i32, s: &str) -> i32 { text_at(dc, x, y, &s.chars().map(|c| (Which::Char(c), None)).collect::<Vec<_>>(), None) }
/// Letters, and how far to go on after each, if the program says so. Nothing is drawn outside of `only`.
fn text_at(dc: H, x: i32, y: i32, s: &[(Which, Option<i32>)], only: Option<[i32; 4]>) -> i32 {
    let mut g = st();
    draw(&mut g, dc, |a, d, _| {
        let (w, h) = (s.iter().fold(0i32, |n, (c, room)| n.saturating_add(room.unwrap_or_else(|| d.font.room(*c)))), d.font.line());
        let x = match d.align & 6 { 6 => x.saturating_sub(w / 2), 2 => x.saturating_sub(w), _ => x };
        // The place given is the baseline's, the bottom's or the top's.
        let y = y.saturating_sub(match d.align & 24 { 24 => d.font.base(), 8 => h, _ => 0 });
        let (mut a, left, up) = a.within(only.unwrap_or([0, 0, i32::MAX, i32::MAX]));
        let (x, y) = (x.saturating_sub(left), y.saturating_sub(up));
        if d.opaque { a.fill(x, y, x.saturating_add(w), y.saturating_add(h), swap(d.back)); }
        a.letters(&d.font, x, y, s.iter().copied(), swap(d.text));
        1
    }).unwrap_or(0)
}
fn shape(dc: H, x0: i32, y0: i32, x1: i32, y1: i32, inside: impl Fn(f64, f64) -> bool) -> i32 {
    let mut g = st();
    draw(&mut g, dc, |a, d, t| {
        let brush = match t(d.brush) { Tool::Brush(Some(c)) => Some(swap(c)), _ => None };
        let pen = match t(d.pen) { Tool::Pen(c, w) if w > 0 => Some((swap(c), w)), _ => None };
        for y in y0.max(0)..y1.min(a.h) { for x in x0.max(0)..x1.min(a.w) {
            let (fx, fy) = (x as f64 + 0.5, y as f64 + 0.5);
            if !inside(fx, fy) { continue; }
            let edge = pen.filter(|(_, w)| { let w = *w as f64; !(inside(fx - w, fy) && inside(fx + w, fy) && inside(fx, fy - w) && inside(fx, fy + w)) });
            if let Some((c, _)) = edge { a.dot(x, y, c); } else if let Some(c) = brush { a.dot(x, y, c); }
        } }
        1
    }).unwrap_or(0)
}
fn stretch(dst: H, x: i32, y: i32, w: i32, h: i32, src: H, sx: i32, sy: i32, sw: i32, sh: i32, rop: u32) -> i32 {
    let mut g = st();
    if rop == 0x42 || rop == 0xFF0062 { return draw(&mut g, dst, |a, _, _| { a.fill(x, y, x + w, y + h, if rop == 0x42 { 0 } else { 0xFFFFFF }); 1 }).unwrap_or(0); }
    let Some(px) = draw(&mut g, src, |a, _, _| (0..h * w).map(|i| a.get(sx + i % w * sw / w.max(1), sy + i / w * sh / h.max(1))).collect::<Vec<u32>>()) else { return 0 };
    draw(&mut g, dst, |a, _, _| { for (i, c) in px.iter().enumerate() { let (dx, dy) = (x + i as i32 % w, y + i as i32 / w); let o = a.get(dx, dy); a.dot(dx, dy, match rop { 0x8800C6 => o & c, 0xEE0086 => o | c, 0x660046 => o ^ c, _ => *c }); } 1 }).unwrap_or(0)
}
/// Pixels a program hands over in Windows' bitmap layout (24 or 32 bits per dot).
unsafe fn dib(p: usize, info: usize, x: i32, y: i32) -> u32 {
    unsafe {
        let (w, h, bits) = (rd::<i32>(info + 4), rd::<i32>(info + 8), rd::<u16>(info + 14) as usize);
        if x < 0 || y < 0 || x >= w || y >= h.abs() { return 0; }
        let row = if h > 0 { h - 1 - y } else { y } as usize;
        let stride = (w as usize * bits).div_ceil(32) * 4;
        match bits { 32 => rd::<u32>(p + row * stride + x as usize * 4) & 0xFFFFFF, 24 => rd::<[u8; 3]>(p + row * stride + x as usize * 3).iter().rev().fold(0, |v, c| v << 8 | *c as u32), 1 | 4 | 8 => { let b = rd::<u8>(p + row * stride + x as usize * bits / 8) as usize; let i = b >> (8 - bits - x as usize * bits % 8) & ((1 << bits) - 1); rd::<u32>(info + rd::<u32>(info) as usize + i * 4) & 0xFFFFFF } _ => 0 }
    }
}
fn boxed(title: &str, text: &str, kind: u32) -> i32 {
    // On AXIOM's desktop this is a real message window; elsewhere it's printed.
    if !message(title, text) { eprintln!("{title}: {text}"); }
    match kind & 15 { 3 | 4 => 6, _ => 1 }
}

api! {
    RegisterClassW(p: usize) -> u16 { register(p, true) }
    RegisterClassA(p: usize) -> u16 { register(p, false) }
    RegisterClassExW(p: usize) -> u16 { register(p, true) }
    RegisterClassExA(p: usize) -> u16 { register(p, false) }
    CreateWindowExW(e: u32, c: usize, t: W, s: u32, x: i32, y: i32, w: i32, h: i32, p: H, m: usize, i: H, l: usize) -> H { let n = class_name(c, true); create(&n, &wstr(t), s, x, y, w, h, p, m, l, true) }
    CreateWindowExA(e: u32, c: usize, t: A, s: u32, x: i32, y: i32, w: i32, h: i32, p: H, m: usize, i: H, l: usize) -> H { let n = class_name(c, false); create(&n, &astr(t), s, x, y, w, h, p, m, l, false) }
    DestroyWindow(h: H) -> i32 { if !st().wins.contains_key(&h) { return 0; } destroy(h); 1 }
    ShowWindow(h: H, c: i32) -> i32 { let mut s = st(); let Some(w) = s.wins.get_mut(&h) else { return 0 }; let was = w.shown; w.shown = c != 0; w.dirty = true; let p = w.parent; if c == 0 && p != 0 { invalidate(&mut s, p, true); } was as i32 }
    UpdateWindow(h: H) -> i32 { let d = st().wins.get(&h).is_some_and(|w| w.dirty && w.shown); if d { dispatch(&Msg { hwnd: h, message: 0xF, ..Default::default() }); } 1 }
    DefWindowProcW(h: H, m: u32, w: usize, l: isize) -> isize { if m == 0xD { let t = st().wins.get(&h).map_or(String::new(), given); return out_w(&t, l as _, w as u32) as isize; } if m == 0xC { let t = wstr(l as W); SetWindowTextA(h, cstr(&t).as_ptr()); return 1; } DefWindowProcA(h, m, w, l) }
    DefWindowProcA(h: H, m: u32, w: usize, l: isize) -> isize {
        match m {
            0x81 => 1,
            0x10 => { destroy(h); 0 }
            0xF => { let mut p = [0u8; 72]; BeginPaint(h, p.as_mut_ptr() as usize); EndPaint(h, p.as_ptr() as usize); 0 }
            0x14 => { let mut s = st(); let Some(b) = s.wins.get(&h).map(|x| x.class.brush) else { return 0 }; if b == 0 { return 0; } if let Some(Tool::Brush(Some(c))) = tool(&s, b) { draw(&mut s, w, |a, _, _| { let (w, h) = (a.w, a.h); a.fill(0, 0, w, h, swap(c)) }); } 1 }
            0xC => { let t = astr(l as A); SetWindowTextA(h, cstr(&t).as_ptr()); 1 }
            0xD => { let t = st().wins.get(&h).map_or(String::new(), given); out_a(&t, l as _, w as u32) as isize }
            0xE => st().wins.get(&h).map_or(0, |x| given(x).len() as isize),
            _ => 0,
        }
    }
    CallWindowProcW(f: usize, h: H, m: u32, w: usize, l: isize) -> isize { let f: extern "win64" fn(H, u32, usize, isize) -> isize = std::mem::transmute(f); f(h, m, w, l) }
    CallWindowProcA(f: usize, h: H, m: u32, w: usize, l: isize) -> isize { CallWindowProcW(f, h, m, w, l) }
    GetMessageW(p: *mut Msg, h: H, a: u32, b: u32) -> i32 {
        loop {
            pump(Duration::ZERO);
            if let Some(m) = next(h, true) { *p = m; return (m.message != 0x12) as i32; }
            let nap = st().timers.iter().map(|t| t.3.saturating_duration_since(Instant::now())).min().unwrap_or(Duration::from_millis(500));
            // A sound that ended is told by another thread, and nothing wakes this one for it.
            pump(nap.clamp(Duration::from_millis(1), Duration::from_millis(if crate::sound::telling() { 10 } else { 500 })));
        }
    }
    GetMessageA(p: *mut Msg, h: H, a: u32, b: u32) -> i32 { GetMessageW(p, h, a, b) }
    PeekMessageW(p: *mut Msg, h: H, a: u32, b: u32, r: u32) -> i32 { pump(Duration::ZERO); match next(h, r & 1 != 0) { Some(m) => { *p = m; 1 } None => 0 } }
    PeekMessageA(p: *mut Msg, h: H, a: u32, b: u32, r: u32) -> i32 { PeekMessageW(p, h, a, b, r) }
    DispatchMessageW(m: *const Msg) -> isize { dispatch(&*m) }
    DispatchMessageA(m: *const Msg) -> isize { dispatch(&*m) }
    TranslateMessage(m: *const Msg) -> i32 { ((*m).message == 0x100) as i32 }
    PostQuitMessage(c: i32) { st().quit = Some(c as usize) }
    PostMessageW(h: H, m: u32, w: usize, l: isize) -> i32 { post(&mut st(), h, m, w, l); 1 }
    PostMessageA(h: H, m: u32, w: usize, l: isize) -> i32 { post(&mut st(), h, m, w, l); 1 }
    SendMessageW(h: H, m: u32, w: usize, l: isize) -> isize { if matches!(m, 0xC | 0xD) { return DefWindowProcW(h, m, w, l); } if m == 0xC2 && st().wins.get(&h).is_some_and(|w| w.kind == Kind::Edit) { let t = cstr(&wstr(l as W)); return send(h, m, w, t.as_ptr() as isize); } send(h, m, w, l) }
    SendMessageA(h: H, m: u32, w: usize, l: isize) -> isize { send(h, m, w, l) }
    SendDlgItemMessageA(h: H, i: i32, m: u32, w: usize, l: isize) -> isize { send(GetDlgItem(h, i), m, w, l) }
    SendDlgItemMessageW(h: H, i: i32, m: u32, w: usize, l: isize) -> isize { SendMessageW(GetDlgItem(h, i), m, w, l) }
    BeginPaint(h: H, p: usize) -> H { let mut s = st(); let dc = new_dc(&mut s, h); let Some(w) = s.wins.get_mut(&h) else { return 0 }; let erase = std::mem::take(&mut w.erase); w.dirty = false; let r = [0, 0, w.w, w.h]; drop(s); std::ptr::write_bytes(p as *mut u8, 0, 72); if erase { let done = send(h, 0x14, dc, 0); wr(p + 8, (done == 0) as i32); } wr(p, dc); wr(p + 12, r); dc }
    EndPaint(h: H, p: usize) -> i32 { let d = rd::<usize>(p); drop_dc(&mut st(), d); present(h); 1 }
    GetDC(h: H) -> H { new_dc(&mut st(), h) }
    GetWindowDC(h: H) -> H { new_dc(&mut st(), h) }
    ReleaseDC(h: H, d: H) -> i32 { drop_dc(&mut st(), d); present(h); 1 }
    InvalidateRect(h: H, r: usize, e: i32) -> i32 { invalidate(&mut st(), h, e != 0); 1 }
    ValidateRect(h: H, r: usize) -> i32 { if let Some(w) = st().wins.get_mut(&h) { w.dirty = false; } 1 }
    RedrawWindow(h: H, r: usize, g: usize, f: u32) -> i32 { invalidate(&mut st(), h, f & 4 != 0); if f & 0x100 != 0 { UpdateWindow(h); } 1 }
    GetClientRect(h: H, r: *mut [i32; 4]) -> i32 { match st().wins.get(&h) { Some(w) => { *r = [0, 0, w.w, w.h]; 1 } None => 0 } }
    GetWindowRect(h: H, r: *mut [i32; 4]) -> i32 { match st().wins.get(&h) { Some(w) => { let f = if w.kind == Kind::Top { (16, 39 + w.bar) } else { (0, 0) }; *r = [w.x, w.y, w.x + w.w + f.0, w.y + w.h + f.1]; 1 } None => 0 } }
    AdjustWindowRect(r: *mut [i32; 4], s: u32, m: i32) -> i32 { if s & 0xC0_0000 != 0 { let v = *r; *r = [v[0] - 8, v[1] - 31 - if m != 0 { res::BAR } else { 0 }, v[2] + 8, v[3] + 8]; } 1 }
    AdjustWindowRectEx(r: *mut [i32; 4], s: u32, m: i32, e: u32) -> i32 { AdjustWindowRect(r, s, m) }
    MoveWindow(h: H, x: i32, y: i32, w: i32, t: i32, p: i32) -> i32 { let mut s = st(); let Some(v) = s.wins.get_mut(&h) else { return 0 }; let up = v.parent; (v.x, v.y) = (x, y); let (w, t) = if v.kind == Kind::Top && v.style & 0xC0_0000 == 0xC0_0000 { (w - 16, t - 39 - v.bar) } else { (w, t) }; let child = v.kind != Kind::Top; drop(s); resize(h, w, t); if up != 0 && child { invalidate(&mut st(), up, true); } 1 }
    SetWindowPos(h: H, a: H, x: i32, y: i32, w: i32, t: i32, f: u32) -> i32 { let Some((ox, oy, ow, oh)) = st().wins.get(&h).map(|v| if v.kind == Kind::Top && v.style & 0xC0_0000 == 0xC0_0000 { (v.x, v.y, v.w + 16, v.h + 39 + v.bar) } else { (v.x, v.y, v.w, v.h) }) else { return 0 }; let (x, y) = if f & 2 != 0 { (ox, oy) } else { (x, y) }; let (w, t) = if f & 1 != 0 { (ow, oh) } else { (w, t) }; MoveWindow(h, x, y, w, t, 1) }
    SetWindowTextA(h: H, t: A) -> i32 { let t = astr(t); let mut s = st(); let Some(w) = s.wins.get_mut(&h) else { return 0 }; w.text = t.replace("\r\n", "\n"); w.caret = 0; w.mark = 0; w.row = 0; if w.ax != 0 { syscall(WIN_TITLE, [w.ax, cstr(&t).as_ptr() as u64, 0, 0, 0, 0]); } else { w.dirty = true; } 1 }
    SetWindowTextW(h: H, t: W) -> i32 { SetWindowTextA(h, cstr(&wstr(t)).as_ptr()) }
    GetWindowTextA(h: H, b: *mut u8, n: i32) -> i32 { let t = st().wins.get(&h).map_or(String::new(), given); let k = t.len().min(n.max(1) as usize - 1); std::ptr::copy_nonoverlapping(t.as_ptr(), b, k); *b.add(k) = 0; k as i32 }
    GetWindowTextW(h: H, b: *mut u16, n: i32) -> i32 { let t: Vec<u16> = st().wins.get(&h).map_or(String::new(), given).encode_utf16().collect(); let k = t.len().min(n.max(1) as usize - 1); std::ptr::copy_nonoverlapping(t.as_ptr(), b, k); *b.add(k) = 0; k as i32 }
    GetWindowTextLengthA(h: H) -> i32 { st().wins.get(&h).map_or(0, |w| given(w).len() as i32) }
    GetWindowTextLengthW(h: H) -> i32 { st().wins.get(&h).map_or(0, |w| given(w).encode_utf16().count() as i32) }
    GetDlgItem(h: H, i: i32) -> H { st().wins.iter().find(|(_, w)| w.parent == h && w.id as i32 == i).map_or(0, |x| *x.0) }
    GetDlgCtrlID(h: H) -> i32 { st().wins.get(&h).map_or(0, |w| w.id as i32) }
    SetDlgItemTextA(h: H, i: i32, t: A) -> i32 { SetWindowTextA(GetDlgItem(h, i), t) }
    SetDlgItemTextW(h: H, i: i32, t: W) -> i32 { SetWindowTextW(GetDlgItem(h, i), t) }
    GetDlgItemTextA(h: H, i: i32, b: *mut u8, n: i32) -> i32 { GetWindowTextA(GetDlgItem(h, i), b, n) }
    GetDlgItemTextW(h: H, i: i32, b: *mut u16, n: i32) -> i32 { GetWindowTextW(GetDlgItem(h, i), b, n) }
    SetDlgItemInt(h: H, i: i32, v: u32, s: i32) -> i32 { let t = if s != 0 { (v as i32).to_string() } else { v.to_string() }; SetWindowTextA(GetDlgItem(h, i), cstr(&t).as_ptr()) }
    GetDlgItemInt(h: H, i: i32, o: *mut i32, s: i32) -> u32 { let t = st().wins.iter().find(|(_, w)| w.parent == h && w.id as i32 == i).map_or(String::new(), |x| x.1.text.clone()); let v = t.trim().parse::<i64>(); give(o, v.is_ok() as i32); v.unwrap_or(0) as u32 }
    IsDlgButtonChecked(h: H, i: i32) -> u32 { send(GetDlgItem(h, i), 0xF0, 0, 0) as u32 }
    CheckDlgButton(h: H, i: i32, c: u32) -> i32 { send(GetDlgItem(h, i), 0xF1, c as usize, 0); 1 }
    GetWindowLongPtrA(h: H, i: i32) -> usize { let s = st(); let Some(w) = s.wins.get(&h) else { return 0 }; match i { 0.. => w.extra.get(&i).copied().unwrap_or(0), -21 => w.user, -4 => w.class.proc, -16 => w.style as usize, -12 => w.id, -6 => kernel::image(), -8 => w.parent, _ => 0 } }
    GetWindowLongPtrW(h: H, i: i32) -> usize { GetWindowLongPtrA(h, i) }
    GetWindowLongA(h: H, i: i32) -> i32 { GetWindowLongPtrA(h, i) as i32 }
    GetWindowLongW(h: H, i: i32) -> i32 { GetWindowLongPtrA(h, i) as i32 }
    SetWindowLongPtrA(h: H, i: i32, v: usize) -> usize { let mut s = st(); let Some(w) = s.wins.get_mut(&h) else { return 0 }; match i { 0.. => w.extra.insert(i, v).unwrap_or(0), -21 => std::mem::replace(&mut w.user, v), -4 => std::mem::replace(&mut w.class.proc, v), -12 => std::mem::replace(&mut w.id, v), -16 => std::mem::replace(&mut w.style, v as u32) as usize, _ => 0 } }
    SetWindowLongPtrW(h: H, i: i32, v: usize) -> usize { SetWindowLongPtrA(h, i, v) }
    SetWindowLongA(h: H, i: i32, v: i32) -> i32 { SetWindowLongPtrA(h, i, v as usize) as i32 }
    SetWindowLongW(h: H, i: i32, v: i32) -> i32 { SetWindowLongPtrA(h, i, v as usize) as i32 }
    GetParent(h: H) -> H { st().wins.get(&h).map_or(0, |w| w.parent) }
    IsWindow(h: H) -> i32 { st().wins.contains_key(&h) as i32 }
    IsWindowVisible(h: H) -> i32 { st().wins.get(&h).is_some_and(|w| w.shown) as i32 }
    EnableWindow(h: H, e: i32) -> i32 { let mut s = st(); let Some(w) = s.wins.get_mut(&h) else { return 0 }; let was = !w.enabled; w.enabled = e != 0; w.dirty = true; was as i32 }
    IsWindowEnabled(h: H) -> i32 { st().wins.get(&h).is_some_and(|w| w.enabled) as i32 }
    SetFocus(h: H) -> H { let mut s = st(); let old = std::mem::replace(&mut s.focus, h); for k in [old, h] { if let Some(w) = s.wins.get_mut(&k) && w.kind != Kind::Top { w.dirty = true; } } old }
    GetFocus() -> H { st().focus }
    SetCapture(h: H) -> H { std::mem::replace(&mut st().capture, h) }
    ReleaseCapture() -> i32 { st().capture = 0; 1 }
    GetCapture() -> H { st().capture }
    GetKeyState(k: i32) -> i16 { if st().keys.get(&(k as u8)).copied().unwrap_or(false) { i16::MIN } else { 0 } }
    GetAsyncKeyState(k: i32) -> i16 { pump(Duration::ZERO); if st().held.get(&(k as u8)).copied().unwrap_or(false) { i16::MIN } else { 0 } }
    GetCursorPos(p: *mut [i32; 2]) -> i32 { let m = st().mouse; *p = [m.0, m.1]; 1 }
    SetTimer(h: H, i: usize, ms: u32, f: usize) -> usize { let mut s = st(); let i = if h == 0 { s.id() } else { i }; s.timers.retain(|t| (t.0, t.1) != (h, i)); let ms = ms.max(10); s.timers.push((h, i, ms, Instant::now() + Duration::from_millis(ms as u64), f)); i.max(1) }
    KillTimer(h: H, i: usize) -> i32 { let mut s = st(); let n = s.timers.len(); s.timers.retain(|t| (t.0, t.1) != (h, i)); (n != s.timers.len()) as i32 }
    MessageBoxA(h: H, t: A, c: A, k: u32) -> i32 { let c = astr(c); boxed(if c.is_empty() { "Error" } else { &c }, &astr(t), k) }
    MessageBoxW(h: H, t: W, c: W, k: u32) -> i32 { let c = wstr(c); boxed(if c.is_empty() { "Error" } else { &c }, &wstr(t), k) }
    GetSystemMetrics(i: i32) -> i32 { let s = syscall(SCREEN, [0; 6]).max(0); match i { 0 | 16 | 78 => if s == 0 { 1280 } else { (s >> 32) as i32 }, 1 | 17 | 79 => if s == 0 { 800 } else { s as i32 }, 4 => 23, 80 => 1, 5 | 6 => 1, 7 | 8 | 32 | 33 | 92 => 4, 15 => res::BAR, 11..=14 => 32, 19 => 1, _ => 0 } }
    GetSysColor(i: i32) -> u32 { system_colour(i) }
    GetSysColorBrush(i: i32) -> H { i as usize + 1 }
    SetRect(r: *mut [i32; 4], a: i32, b: i32, c: i32, d: i32) -> i32 { *r = [a, b, c, d]; 1 }
    InflateRect(r: *mut [i32; 4], x: i32, y: i32) -> i32 { let v = *r; *r = [v[0] - x, v[1] - y, v[2] + x, v[3] + y]; 1 }
    OffsetRect(r: *mut [i32; 4], x: i32, y: i32) -> i32 { let v = *r; *r = [v[0] + x, v[1] + y, v[2] + x, v[3] + y]; 1 }
    PtInRect(r: *const [i32; 4], p: u64) -> i32 { let r = *r; let (x, y) = (p as i32, (p >> 32) as i32); (x >= r[0] && x < r[2] && y >= r[1] && y < r[3]) as i32 }
    IsRectEmpty(r: *const [i32; 4]) -> i32 { let r = *r; (r[0] >= r[2] || r[1] >= r[3]) as i32 }
    FillRect(d: H, r: *const [i32; 4], b: H) -> i32 { let r = *r; let mut s = st(); let Some(Tool::Brush(Some(c))) = tool(&s, b) else { return 1 }; draw(&mut s, d, |a, _, _| a.fill(r[0], r[1], r[2], r[3], swap(c))); 1 }
    FrameRect(d: H, r: *const [i32; 4], b: H) -> i32 { let r = *r; let mut s = st(); let Some(Tool::Brush(Some(c))) = tool(&s, b) else { return 1 }; let c = swap(c); draw(&mut s, d, |a, _, _| { a.fill(r[0], r[1], r[2], r[1] + 1, c); a.fill(r[0], r[3] - 1, r[2], r[3], c); a.fill(r[0], r[1], r[0] + 1, r[3], c); a.fill(r[2] - 1, r[1], r[2], r[3], c); }); 1 }
    DrawTextA(d: H, t: A, n: i32, r: *mut [i32; 4], f: u32) -> i32 { let s = if n < 0 { astr(t) } else { String::from_utf8_lossy(std::slice::from_raw_parts(t, n as usize)).into_owned() }; write_text(d, &s, r, f) }
    DrawTextW(d: H, t: W, n: i32, r: *mut [i32; 4], f: u32) -> i32 { let s = if n < 0 { wstr(t) } else { String::from_utf16_lossy(std::slice::from_raw_parts(t, n as usize)) }; write_text(d, &s, r, f) }

    // Drawing tools
    CreateSolidBrush(c: u32) -> H { let mut s = st(); let i = s.id(); s.tools.insert(i, Tool::Brush(Some(c & 0xFFFFFF))); i }
    CreatePen(k: i32, w: i32, c: u32) -> H { let mut s = st(); let i = s.id(); s.tools.insert(i, Tool::Pen(c & 0xFFFFFF, if k == 5 { 0 } else { w.max(1) })); i }
    CreateCompatibleDC(d: H) -> H { let mut s = st(); let i = new_dc(&mut s, 0); s.dcs.get_mut(&i).unwrap().bitmap = 1; i }
    CreateCompatibleBitmap(d: H, w: i32, h: i32) -> H { if w <= 0 || h <= 0 || w > 16384 || h > 16384 { return 0; } let mut s = st(); let i = s.id(); s.tools.insert(i, Tool::Bitmap { w, h, px: vec![0; (w * h) as usize] }); i }
    DeleteDC(d: H) -> i32 { drop_dc(&mut st(), d); 1 }
    SaveDC(d: H) -> i32 { let mut s = st(); let Some(now) = s.dcs.get(&d).cloned() else { return 0 }; let v = s.saved.entry(d).or_default(); if v.len() >= 64 { return 0; } v.push(now); v.len() as i32 }
    RestoreDC(d: H, n: i32) -> i32 { let mut s = st(); let Some(v) = s.saved.get_mut(&d) else { return 0 }; let i = if n < 0 { v.len() as i64 + n as i64 } else { n as i64 - 1 }; if i < 0 || i >= v.len() as i64 { return 0; } let was = v[i as usize].clone(); v.truncate(i as usize); s.dcs.insert(d, was); 1 }
    DeleteObject(o: H) -> i32 { st().tools.remove(&o); 1 }
    GetStockObject(i: i32) -> H { STOCK + i as usize }
    SelectObject(d: H, o: H) -> H { let mut s = st(); let Some(t) = tool(&s, o) else { return 0 }; let Some(d) = s.dcs.get_mut(&d) else { return 0 }; std::mem::replace(match t { Tool::Pen(..) => &mut d.pen, Tool::Brush(_) => &mut d.brush, Tool::Font(f) => { d.font = f; &mut d.chosen }, Tool::Bitmap { .. } => &mut d.bitmap }, o) }
    SetTextColor(d: H, c: u32) -> u32 { st().dcs.get_mut(&d).map_or(0, |d| std::mem::replace(&mut d.text, c)) }
    SetBkColor(d: H, c: u32) -> u32 { st().dcs.get_mut(&d).map_or(0, |d| std::mem::replace(&mut d.back, c)) }
    SetBkMode(d: H, m: i32) -> i32 { st().dcs.get_mut(&d).map_or(0, |d| std::mem::replace(&mut d.opaque, m == 2) as i32 + 1) }
    SetTextAlign(d: H, a: u32) -> u32 { st().dcs.get_mut(&d).map_or(0, |d| std::mem::replace(&mut d.align, a)) }
    TextOutA(d: H, x: i32, y: i32, t: A, n: i32) -> i32 { text_out(d, x, y, &String::from_utf8_lossy(std::slice::from_raw_parts(t, n.max(0) as usize))) }
    TextOutW(d: H, x: i32, y: i32, t: W, n: i32) -> i32 { text_out(d, x, y, &String::from_utf16_lossy(std::slice::from_raw_parts(t, n.max(0) as usize))) }
    MoveToEx(d: H, x: i32, y: i32, o: *mut [i32; 2]) -> i32 { let mut s = st(); let Some(d) = s.dcs.get_mut(&d) else { return 0 }; give(o, [d.x, d.y]); (d.x, d.y) = (x, y); 1 }
    LineTo(d: H, x: i32, y: i32) -> i32 { let mut s = st(); draw(&mut s, d, |a, d, t| if let Tool::Pen(c, w) = t(d.pen) && w > 0 { a.line(d.x, d.y, x, y, swap(c), w) }); if let Some(d) = s.dcs.get_mut(&d) { (d.x, d.y) = (x, y); } 1 }
    Polyline(d: H, p: *const [i32; 2], n: i32) -> i32 { let v = std::slice::from_raw_parts(p, n as usize); let mut s = st(); draw(&mut s, d, |a, d, t| if let Tool::Pen(c, w) = t(d.pen) && w > 0 { for k in v.windows(2) { a.line(k[0][0], k[0][1], k[1][0], k[1][1], swap(c), w) } }); 1 }
    Polygon(d: H, p: *const [i32; 2], n: i32) -> i32 { let v = std::slice::from_raw_parts(p, n as usize); let (x0, x1) = (v.iter().map(|p| p[0]).min().unwrap_or(0), v.iter().map(|p| p[0]).max().unwrap_or(0)); let (y0, y1) = (v.iter().map(|p| p[1]).min().unwrap_or(0), v.iter().map(|p| p[1]).max().unwrap_or(0)); shape(d, x0, y0, x1 + 1, y1 + 1, |x, y| { let mut r = false; for i in 0..v.len() { let (a, b) = (v[i], v[(i + 1) % v.len()]); let (ax, ay, bx, by) = (a[0] as f64, a[1] as f64, b[0] as f64, b[1] as f64); if (ay > y) != (by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax { r = !r; } } r }) }
    Rectangle(d: H, x0: i32, y0: i32, x1: i32, y1: i32) -> i32 { shape(d, x0, y0, x1, y1, |x, y| x > x0 as f64 && y > y0 as f64 && x < x1 as f64 && y < y1 as f64) }
    Ellipse(d: H, x0: i32, y0: i32, x1: i32, y1: i32) -> i32 { let (cx, cy, rx, ry) = ((x0 + x1) as f64 / 2.0, (y0 + y1) as f64 / 2.0, (x1 - x0) as f64 / 2.0, (y1 - y0) as f64 / 2.0); shape(d, x0, y0, x1, y1, |x, y| ((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2) <= 1.0) }
    RoundRect(d: H, x0: i32, y0: i32, x1: i32, y1: i32, w: i32, h: i32) -> i32 { let (rx, ry) = ((w as f64 / 2.0).max(0.1), (h as f64 / 2.0).max(0.1)); shape(d, x0, y0, x1, y1, |x, y| { let dx = ((x0 as f64 + rx - x).max(x - (x1 as f64 - rx)) / rx).max(0.0); let dy = ((y0 as f64 + ry - y).max(y - (y1 as f64 - ry)) / ry).max(0.0); dx * dx + dy * dy <= 1.0 && x > x0 as f64 && x < x1 as f64 && y > y0 as f64 && y < y1 as f64 }) }
    SetPixel(d: H, x: i32, y: i32, c: u32) -> u32 { draw(&mut st(), d, |a, _, _| a.dot(x, y, swap(c))); c }
    GetPixel(d: H, x: i32, y: i32) -> u32 { draw(&mut st(), d, |a, _, _| swap(a.get(x, y))).unwrap_or(u32::MAX) }
    BitBlt(d: H, x: i32, y: i32, w: i32, h: i32, s: H, sx: i32, sy: i32, r: u32) -> i32 { stretch(d, x, y, w, h, s, sx, sy, w, h, r) }
    StretchBlt(d: H, x: i32, y: i32, w: i32, h: i32, s: H, sx: i32, sy: i32, sw: i32, sh: i32, r: u32) -> i32 { stretch(d, x, y, w, h, s, sx, sy, sw, sh, r) }
    PatBlt(d: H, x: i32, y: i32, w: i32, h: i32, r: u32) -> i32 { let mut s = st(); draw(&mut s, d, |a, d, t| { let c = match r { 0x42 => Some(0), 0xFF0062 => Some(0xFFFFFF), _ => match t(d.brush) { Tool::Brush(c) => c.map(swap), _ => None } }; if let Some(c) = c { a.fill(x, y, x + w, y + h, c); } }); 1 }
    StretchDIBits(d: H, x: i32, y: i32, w: i32, h: i32, sx: i32, sy: i32, sw: i32, sh: i32, p: usize, i: usize, u: u32, r: u32) -> i32 { draw(&mut st(), d, |a, _, _| for yy in 0..h { for xx in 0..w { a.dot(x + xx, y + yy, dib(p, i, sx + xx * sw / w, sy + yy * sh / h)); } }); sh }
    SetDIBitsToDevice(d: H, x: i32, y: i32, w: u32, h: u32, sx: i32, sy: i32, a: u32, n: u32, p: usize, i: usize, u: u32) -> i32 { draw(&mut st(), d, |g, _, _| for yy in 0..h as i32 { for xx in 0..w as i32 { g.dot(x + xx, y + yy, dib(p, i, sx + xx, sy + yy)); } }); n as i32 }
    GetDeviceCaps(d: H, i: i32) -> i32 { match i { 8 => GetSystemMetrics(0), 10 => GetSystemMetrics(1), 12 => 32, 14 => 1, 88 | 90 => 96, _ => 0 } }

}
extern "win64" fn yes() -> usize { 1 }
extern "win64" fn no() -> usize { 0 }
fn more() -> Vec<(&'static str, usize)> {
    let mut v = Vec::new();
    let own = res::table();
    for n in ["LoadCursorA", "LoadCursorW", "LoadIconA", "LoadIconW", "LoadImageA", "LoadImageW", "SetCursor", "ShowCursor", "GdiFlush", "SetForegroundWindow", "BringWindowToTop", "UnregisterClassA", "UnregisterClassW", "SetProcessDPIAware", "GetDesktopWindow", "GetSystemMenu", "SetStretchBltMode", "SetMapMode", "SetROP2", "SetProcessDpiAwarenessContext", "TrackMouseEvent", "SetClassLongPtrA", "SetClassLongPtrW", "SetMenu", "CreateMenu", "CreatePopupMenu", "AppendMenuA", "AppendMenuW", "DrawMenuBar", "DestroyIcon", "DestroyMenu", "ClipCursor", "SetCursorPos", "InitCommonControlsEx"] { v.push((n, yes as *const () as usize)); }
    for n in ["GetForegroundWindow", "GetActiveWindow", "SetActiveWindow", "TranslateAcceleratorA", "TranslateAcceleratorW", "IsDialogMessageA", "IsDialogMessageW", "LoadStringA", "LoadStringW", "LoadAcceleratorsA", "LoadAcceleratorsW", "LoadMenuA", "LoadMenuW", "FindWindowA", "FindWindowW", "IsIconic", "IsZoomed", "GetMenu", "SystemParametersInfoA", "SystemParametersInfoW"] { v.push((n, no as *const () as usize)); }
    v.extend(own);
    v.extend(clip::table());
    v.extend(fonts::table());
    v
}
