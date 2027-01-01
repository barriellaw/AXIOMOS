//! What an app is made of. An app is a function that is handed a `Ui` and says what is there; it is called again after each event, and nothing else is kept but which control has the
//! keys, how far a list was scrolled and where the caret is. This file makes no system calls: `mod.rs` hands it events and shows what it drew.
//!
//! The function runs up to three times for an event. First it **hears** it: only then does a button say yes, and places are those that the person saw. Then everything is **measured**, by then with what
//! the event has changed. Then it is **drawn**. So whatever an app does without having been asked to is done several times.
use super::{canvas::{self, Canvas, Rect}, look::*};
use crate::{picture::{Picture, show::{self, View}}, text::{self, Which}};
use std::{collections::{HashMap, HashSet, hash_map::DefaultHasher}, hash::{Hash, Hasher}};

/// `Char` is what was typed. `Ctrl` goes by the letter on the key. `Place` is the key's number, for what has to work on every keyboard.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Key { Char(char), Ctrl(char), Place(u8), Enter, Escape, Tab, Back, Delete, Left, Right, Up, Down, Home, End, PageUp, PageDown }
/// A key that went down. `again`: it was down already.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Press { pub code: u8, pub c: char, pub shift: bool, pub ctrl: bool, pub alt: bool, pub again: bool }
impl Press {
    pub fn key(&self) -> Option<Key> {
        Some(match self.code {
            0x01 => Key::Escape, 0x0E => Key::Back, 0x0F => Key::Tab, 0x1C | 0x9C => Key::Enter, 0xC7 => Key::Home, 0xC8 => Key::Up, 0xC9 => Key::PageUp, 0xCB => Key::Left, 0xCD => Key::Right,
            0xCF => Key::End, 0xD0 => Key::Down, 0xD1 => Key::PageDown, 0xD3 => Key::Delete,
            _ if self.alt => return None,
            _ if self.ctrl => match self.c { c @ '\x01'..='\x1A' => Key::Ctrl((c as u8 | 0x60) as char), _ => return None },
            _ if !self.c.is_control() => Key::Char(self.c),
            _ => return None,
        })
    }
}
#[derive(Clone, PartialEq, Debug)]
pub enum Event { Nothing, Key(Press), Paste(String), Down { x: i32, y: i32, double: bool }, Move { x: i32, y: i32 }, Up { x: i32, y: i32 }, Wheel(i32), Size(i32, i32), Close }

/// How a picture is shown: all of it, never above its own size, or as the person has moved it.
pub enum Fit<'a> { Whole, Seen(&'a mut Seen) }
/// How far a person has come with one picture: the wheel makes it larger and the mouse drags it. Another picture needs a new one of these.
#[derive(Default)]
pub struct Seen { view: Option<View>, px: Vec<u32>, by: (i32, i32), all: bool }
impl Seen {
    fn change(&mut self, f: impl FnOnce(&mut View)) { if let Some(v) = &mut self.view { f(v); self.all = true; } }
    pub fn fit(&mut self) { self.change(|v| v.fit()) }
    pub fn own_size(&mut self) { self.change(|v| v.to(1.0)) }
    pub fn zoom(&mut self, by: f64) { self.change(|v| v.zoom(by)) }
    /// What the person saw last, as large as it was: to stay there while another one is read. It takes no more memory than the window.
    pub fn last(self) -> Option<Picture> { self.view.map(|v| Picture { w: v.w as u32, h: v.h as u32, px: self.px.into_iter().map(|c| c | 0xFF00_0000).collect(), whole: true }) }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Kind { Button, Check, Choose, Text, List, Picture }
#[derive(Clone, Copy, PartialEq, Debug)]
enum What { Row, Column, Gap, Spring, Words, Bar, Control(Kind) }
/// `end`: the first one that isn't in it. `grow`: whether it takes what is left, across and down.
struct Node { id: u64, what: What, w: i32, h: i32, grow: (bool, bool), end: usize, at: Rect }
impl Node { fn loose(&self) -> bool { matches!(self.what, What::Gap | What::Spring) } }
#[derive(Clone, Copy, PartialEq)]
enum Pass { Hear, Measure, Draw }
#[derive(Clone, Copy, Default)]
struct Edit { caret: usize, other: usize, left: i32 }
struct Open { id: u64, at: usize, top: usize }

/// The most letters that a text box takes.
const MOST: usize = 4096;
/// How wide the bar beside a list is.
const BAR: i32 = 12;

pub struct Ui {
    pub canvas: Canvas,
    /// Something is there to be drawn; the app has ended; what the window is called from now on; and in how many milliseconds the app wants to be called at the latest.
    pub stale: bool, pub ended: bool, pub title: Option<String>, pub wake: Option<u64>,
    /// Puts a text on the clipboard and says whether it is there.
    copy: fn(&str) -> bool,
    pass: Pass, event: Event, margin: i32,
    nodes: Vec<Node>, inside: Vec<usize>, next: usize, wrong: bool, seen: HashMap<u64, u32>,
    /// The controls aren't where they were when the window was drawn. Which one the app wants to have the keys. When it wants to be called, said while it heard something.
    moved: bool, wish: Option<String>, soon: Option<u64>,
    /// Which control has the keys, and which the mouse went down in.
    focus: u64, held: u64, mouse: (i32, i32), /** The kernel doesn't say where a wheel was turned, and a window can open under a mouse that rests. */ known: bool, went: (i32, i32), down: Vec<u8>, taken: bool, asked: bool,
    edits: HashMap<u64, Edit>, tops: HashMap<u64, (usize, usize)>, open: Option<Open>, /** Whose list lay open when the event came. Closing it is all that a click beside it does. */ above: Option<u64>, over: Option<(Rect, Vec<String>, usize)>,
}
type Frame<'a> = &'a mut dyn FnMut(&mut Ui);
impl Ui {
    pub fn new(w: i32, h: i32, copy: fn(&str) -> bool) -> Ui {
        Ui { canvas: Canvas::new(w, h), stale: true, ended: false, title: None, wake: None, copy, pass: Pass::Measure, event: Event::Nothing, margin: MARGIN, nodes: vec![], inside: vec![], next: 0, wrong: false, seen: HashMap::new(), moved: false, wish: None, soon: None,
            focus: 0, held: 0, mouse: (0, 0), known: false, went: (0, 0), down: vec![], taken: false, asked: false, edits: HashMap::new(), tops: HashMap::new(), open: None, above: None, over: None }
    }

    // ---- for whoever runs the app ----

    /// What the kernel's six numbers mean.
    pub fn read(&mut self, e: [u32; 6]) -> Option<Event> {
        let (x, y) = (e[2] as i32, e[3] as i32);
        Some(match e[1] {
            1 => {
                let code = e[2] as u8;
                let again = self.down.contains(&code);
                if !again { self.down.push(code); }
                Event::Key(Press { code, c: char::from_u32(e[3]).unwrap_or('\0'), shift: e[4] & 1 != 0, ctrl: e[4] & 2 != 0, alt: e[4] & 4 != 0, again })
            }
            2 => Event::Move { x, y },
            3 if e[4] == 1 => Event::Down { x, y, double: e[5] != 0 },
            // Told once, when the last button is up, and with the number of the right one if that was down too.
            4 => Event::Up { x, y },
            5 => Event::Close,
            6 => { self.down.retain(|k| *k != e[2] as u8); return None; }
            7 => Event::Wheel(x),
            9 => Event::Size(x, y),
            _ => return None,
        })
    }
    /// Whether this means that the text on the clipboard should come with `Paste` instead.
    pub fn pastes(&self, e: &Event) -> bool { matches!(e, Event::Key(p) if p.key() == Some(Key::Ctrl('v'))) && self.has_keys() == Some(Kind::Text) && self.open.is_none() }
    /// All that waits, or a mouse that never rests would keep the window from changing. But when something is in another place now, or is something else, the person has to see that before more is heard:
    /// they pressed Enter for what they saw.
    pub fn hear_all(&mut self, next: &mut dyn FnMut() -> Option<[u32; 6]>, clip: &mut dyn FnMut() -> Option<String>, frame: Frame) {
        for _ in 0..256 {
            if self.ended || self.moved { return; }
            let Some(e) = next() else { return };
            let Some(mut e) = self.read(e) else { continue };
            if self.pastes(&e) { e = match clip() { Some(s) => Event::Paste(s), None => continue } }
            self.hear(e, frame);
        }
    }
    /// One event, with everything in its place afterwards.
    pub fn hear(&mut self, e: Event, frame: Frame) {
        match e {
            Event::Move { x, y } => { self.went = (x - self.mouse.0, y - self.mouse.1); (self.mouse, self.known) = ((x, y), true); if self.held == 0 { return; } }
            Event::Down { x, y, .. } | Event::Up { x, y } => (self.mouse, self.known) = ((x, y), true),
            Event::Size(w, h) => self.canvas = Canvas::new(w.clamp(1, 4096), h.clamp(1, 4096)),
            _ => {}
        }
        self.stale = true;
        if let Event::Key(p) = &e && p.key() == Some(Key::Tab) && !p.ctrl && !p.alt {
            let all: Vec<u64> = self.with_keys().map(|n| n.0).collect();
            // Where nothing can have the keys it is a key like any other.
            if self.open.is_none() && !all.is_empty() {
                let i = all.iter().position(|id| *id == self.focus).unwrap_or(0) + if p.shift { all.len() - 1 } else { 1 };
                self.focus = all[i % all.len()];
                self.select_all();
                return;
            }
        }
        self.taken = matches!(&e, Event::Key(p) if self.open.is_some() || self.has_keys().is_some_and(|k| takes(k, p)));
        (self.asked, self.above) = (false, self.open.as_ref().map(|o| o.id));
        let (up, close) = (matches!(e, Event::Up { .. }), e == Event::Close);
        self.event = e;
        self.run(Pass::Hear, frame);
        self.event = Event::Nothing;
        if up { self.held = 0; }
        if close && !self.asked { self.ended = true; }
        if !self.ended { self.measure(frame); }
    }
    fn run(&mut self, pass: Pass, frame: Frame) {
        (self.pass, self.margin, self.next, self.wrong) = (pass, MARGIN, 0, false);
        self.seen.clear();
        self.inside.clear();
        if pass == Pass::Measure { self.nodes.clear(); }
        self.begin(What::Column);
        frame(self);
        self.end();
        self.wrong |= pass == Pass::Draw && self.next != self.nodes.len();
    }
    fn measure(&mut self, frame: Frame) {
        let before: Vec<u64> = self.with_keys().map(|n| n.0).collect();
        let places = |ui: &Ui| ui.nodes.iter().filter(|n| n.id != 0).map(|n| (n.id, n.at)).collect::<Vec<_>>();
        let were = places(self);
        self.run(Pass::Measure, frame);
        let all = Rect { x: 0, y: 0, w: self.canvas.w, h: self.canvas.h }.less(self.margin);
        self.lay(0, all);
        self.moved |= were != places(self);
        let now: Vec<u64> = self.with_keys().map(|n| n.0).collect();
        // A button that says something else now is another one. What stands in its place gets the keys.
        if !now.contains(&self.focus) { let i = before.iter().position(|id| *id == self.focus).unwrap_or(0); self.focus = now.get(i.min(now.len().max(1) - 1)).copied().unwrap_or(0); }
        if let Some(id) = self.wish.take() && let Some(id) = [Kind::Text, Kind::List, Kind::Button, Kind::Check, Kind::Choose].iter().map(|k| Self::name(*k, &id, 0)).find(|id| now.contains(id)) { self.focus = id; }
        if self.open.as_ref().is_some_and(|o| !now.contains(&o.id)) { self.open = None; }
        let here: HashSet<u64> = self.nodes.iter().map(|n| n.id).collect();
        self.edits.retain(|id, _| here.contains(id));
        self.tops.retain(|id, _| here.contains(id));
        if !here.contains(&self.held) { self.held = 0; }
    }
    /// Draws everything into `canvas`.
    pub fn draw(&mut self, frame: Frame) {
        if self.nodes.is_empty() { self.measure(frame); }
        // An app that says something else each time it is asked gets three tries, and then what there is.
        for _ in 0..3 {
            (self.wake, self.over) = (None, None);
            let all = Rect { x: 0, y: 0, w: self.canvas.w, h: self.canvas.h };
            self.canvas.fill(all, PANEL);
            self.run(Pass::Draw, frame);
            if !self.wrong { break; }
            self.measure(frame);
        }
        if let Some((r, lines, at)) = self.over.take() {
            self.canvas.framed(r, 8, ACCENT, RAISED);
            for (i, l) in lines.iter().enumerate() {
                let line = Rect { x: r.x + 4, y: r.y + 4 + i as i32 * LINE, w: r.w - 8, h: LINE };
                if i == at { self.canvas.round(line, 6, ACCENT); }
                self.canvas.text_in(&PLAIN, line.x + 8, line.y + 3, line.w - 16, l, if i == at { 0xFFFFFF } else { TEXT });
            }
        }
        self.wake = [self.wake, self.soon.take()].into_iter().flatten().min();
        (self.stale, self.moved) = (false, false);
    }
    /// The controls and where they are.
    pub fn places(&self) -> Vec<(Kind, Rect)> { self.nodes.iter().filter_map(|n| match n.what { What::Control(k) => Some((k, n.at)), _ => None }).collect() }

    // ---- places ----

    fn with_keys(&self) -> impl Iterator<Item = (u64, Kind)> { self.nodes.iter().filter_map(|n| match n.what { What::Control(k) if k != Kind::Picture => Some((n.id, k)), _ => None }) }
    fn has_keys(&self) -> Option<Kind> { self.with_keys().find(|n| n.0 == self.focus).map(|n| n.1) }
    fn begin(&mut self, what: What) {
        match self.pass {
            Pass::Hear => return,
            Pass::Measure => { self.inside.push(self.nodes.len()); self.nodes.push(Node { id: 0, what, w: 0, h: 0, grow: (false, false), end: 0, at: Rect::default() }); }
            Pass::Draw => { self.wrong |= self.nodes.get(self.next).is_none_or(|n| n.what != what); self.next += 1; }
        }
    }
    /// The things directly in this one.
    fn kids(&self, i: usize) -> impl Iterator<Item = usize> { let (mut k, end) = (i + 1, self.nodes[i].end); std::iter::from_fn(move || (k < end).then(|| { let now = k; k = self.nodes[k].end; now })) }
    fn end(&mut self) {
        if self.pass != Pass::Measure { return; }
        let Some(i) = self.inside.pop() else { return };
        self.nodes[i].end = self.nodes.len();
        let row = self.nodes[i].what == What::Row;
        let (mut long, mut wide, mut grow, mut loose) = (0i32, 0, (false, false), true);
        for k in self.kids(i) {
            let n = &self.nodes[k];
            let (a, b) = if row { (n.w, n.h) } else { (n.h, n.w) };
            long = long.saturating_add(a).saturating_add(if loose || n.loose() { 0 } else { GAP });
            // Space beside things makes nothing higher.
            wide = wide.max(if n.loose() { 0 } else { b });
            grow = (grow.0 | n.grow.0, grow.1 | n.grow.1);
            loose = n.loose();
        }
        let n = &mut self.nodes[i];
        (n.w, n.h, n.grow) = (if row { long } else { wide }, if row { wide } else { long }, grow);
    }
    fn lay(&mut self, i: usize, at: Rect) {
        self.nodes[i].at = at;
        let row = match self.nodes[i].what { What::Row => true, What::Column => false, _ => return };
        let kids: Vec<usize> = self.kids(i).collect();
        let n = &self.nodes[i];
        let grows = |n: &Node| if row { n.grow.0 } else { n.grow.1 };
        // A row that is too long takes it from its words, which end in three dots then, or a long name would push the button behind it out of the window.
        let mut over = if row { (n.w - at.w).max(0) } else { 0 };
        let (left, share) = ((if row { at.w - n.w } else { at.h - n.h }).max(0), kids.iter().filter(|k| grows(&self.nodes[**k])).count() as i32);
        let (mut place, mut loose, mut given) = (if row { at.x } else { at.y }, true, 0);
        for k in kids {
            let n = &self.nodes[k];
            if !loose && !n.loose() { place += GAP; }
            loose = n.loose();
            let mut long = if row { n.w } else { n.h };
            if n.what == What::Words { let less = over.min(long); (long, over) = (long - less, over - less); }
            if grows(n) { long += left / share + (given < left % share) as i32; given += 1; }
            let whole = matches!(n.what, What::Row | What::Column);
            let r = if row { let h = if whole || n.grow.1 { at.h } else { n.h.min(at.h) }; Rect { x: place, y: at.y + (at.h - h) / 2, w: long, h } } else { Rect { x: at.x, y: place, w: if whole || n.grow.0 { at.w } else { n.w.min(at.w) }, h: long } };
            place = place.saturating_add(long);
            self.lay(k, r);
        }
    }
    /// A thing's place: the one that the person saw while it hears, and the new one while it is drawn.
    fn thing(&mut self, id: u64, what: What, w: i32, h: i32, grow: (bool, bool)) -> Rect {
        match self.pass {
            Pass::Hear => self.nodes.iter().find(|n| id != 0 && n.id == id).map_or(Rect::default(), |n| n.at),
            Pass::Measure => { let end = self.nodes.len() + 1; self.nodes.push(Node { id, what, w, h, grow, end, at: Rect::default() }); Rect::default() }
            Pass::Draw => {
                let n = self.nodes.get(self.next).filter(|n| n.id == id && n.what == what && (n.w, n.h) == (w, h));
                (self.next, self.wrong) = (self.next + 1, self.wrong | n.is_none());
                n.map_or(Rect::default(), |n| n.at)
            }
        }
    }
    /// The second button with the same words is another one.
    fn id(&mut self, kind: Kind, name: &str) -> u64 {
        let id = Self::name(kind, name, 0);
        let n = self.seen.entry(id).or_insert(0);
        *n += 1;
        if *n == 1 { id } else { Self::name(kind, name, *n) }
    }
    fn name(kind: Kind, name: &str, n: u32) -> u64 { let mut h = DefaultHasher::new(); (kind as u8, name, n).hash(&mut h); h.finish().max(1) }
    /// How wide words may be before they go on in the next line.
    fn wide(&self) -> i32 { (self.canvas.w - 2 * self.margin).max(1) }

    // ---- what a person does ----

    /// The event, unless something lies over this control.
    fn heard(&self, id: u64) -> &Event { if self.pass == Pass::Hear && self.above.is_none_or(|a| a == id) { &self.event } else { &Event::Nothing } }
    fn typed(&self, id: u64) -> Option<Press> { match self.heard(id) { Event::Key(p) if self.focus == id && self.taken => Some(*p), _ => None } }
    /// Whether it was pressed: with the mouse, which has to be let go inside too, or with Space or Enter.
    fn pressed(&mut self, id: u64, at: Rect) -> bool {
        match *self.heard(id) {
            Event::Down { x, y, .. } if at.has(x, y) => { (self.focus, self.held) = (id, id); false }
            Event::Up { x, y } => self.held == id && at.has(x, y),
            _ => self.typed(id).is_some_and(|p| !p.again && matches!(p.key(), Some(Key::Enter | Key::Char(' ')))),
        }
    }
    /// Whether the wheel is turned over this. While nobody knows where the mouse is: `else_`.
    fn under(&self, r: Rect, else_: bool) -> bool { if self.known { r.has(self.mouse.0, self.mouse.1) } else { else_ } }
    fn border(&self, id: u64) -> u32 { if self.focus == id { ACCENT } else { EDGE } }

    // ---- what an app says ----

    /// Things beside each other.
    pub fn row(&mut self, f: impl FnOnce(&mut Ui)) { self.begin(What::Row); f(self); self.end(); }
    /// Things below each other, as they are without it.
    pub fn column(&mut self, f: impl FnOnce(&mut Ui)) { self.begin(What::Column); f(self); self.end(); }
    pub fn space(&mut self, px: i32) { self.thing(0, What::Gap, px.clamp(0, 4096), px.clamp(0, 4096), (false, false)); }
    /// Takes what is left, or shares it with others that do.
    pub fn fill(&mut self) {
        let row = match self.pass { Pass::Measure => self.inside.last().is_some_and(|i| self.nodes[*i].what == What::Row), _ => false };
        self.thing(0, What::Spring, 0, 0, (row, !row));
    }
    /// How much is left free at the window's sides. 0 for a picture that fills it.
    pub fn margin(&mut self, px: i32) { self.margin = px.clamp(0, 4096); }
    fn words(&mut self, s: &str, bold: bool) {
        if self.pass == Pass::Hear { return; }
        let look = if bold { BOLD } else { PLAIN };
        let lines = if bold { vec![canvas::fitting(&BOLD, self.wide(), s)] } else { canvas::lines(s, self.wide()) };
        let at = self.thing(0, What::Words, lines.iter().map(|l| canvas::width(&look, l)).max().unwrap_or(0), lines.len() as i32 * look.line, (false, false));
        if self.pass == Pass::Draw { self.canvas.within(at, |c| for (i, l) in lines.iter().enumerate() { c.text_in(&look, at.x, at.y + i as i32 * look.line, at.w, l, TEXT); }); }
    }
    pub fn label(&mut self, s: &str) { self.words(s, false) }
    pub fn heading(&mut self, s: &str) { self.words(s, true) }
    /// How much of something is done: `part` of `of`. It is as wide as there is room.
    pub fn bar(&mut self, part: u64, of: u64) {
        let at = self.thing(0, What::Bar, 60, 12, (true, false));
        if self.pass != Pass::Draw { return; }
        self.canvas.framed(at, 6, EDGE, DEEP);
        // Less than its round ends would look like a dot beside it.
        let wide = (at.w as u128 * part.min(of) as u128 / of.max(1) as u128) as i32;
        if wide >= 12 { self.canvas.round(Rect { w: wide, ..at }, 6, ACCENT); }
    }
    /// Yes when it was pressed.
    pub fn button(&mut self, s: &str) -> bool {
        let id = self.id(Kind::Button, s);
        let at = self.thing(id, What::Control(Kind::Button), (canvas::width(&PLAIN, s) + 28).max(72), HIGH, (false, false));
        if self.pass == Pass::Draw {
            let c = if self.held == id && at.has(self.mouse.0, self.mouse.1) { EDGE } else { RAISED };
            self.canvas.framed(at, 8, self.border(id), c);
            let wide = canvas::width(&PLAIN, s).min(at.w - 12);
            self.canvas.text_in(&PLAIN, at.x + (at.w - wide) / 2, at.y + 5, at.w - 12, s, TEXT);
        }
        self.pressed(id, at)
    }
    /// Yes when it was changed.
    pub fn check(&mut self, s: &str, on: &mut bool) -> bool {
        let id = self.id(Kind::Check, s);
        let at = self.thing(id, What::Control(Kind::Check), 28 + canvas::width(&PLAIN, s), HIGH, (false, false));
        let yes = self.pressed(id, at);
        *on ^= yes;
        if self.pass == Pass::Draw {
            let (r, c) = (Rect { x: at.x, y: at.y + 6, w: 18, h: 18 }, self.border(id));
            self.canvas.framed(r, 5, c, if *on { ACCENT } else { DEEP });
            if *on { for i in 0..2 { self.canvas.line(r.x + 4, r.y + 8 + i, r.x + 7, r.y + 11 + i, 0xFFFFFF); self.canvas.line(r.x + 7, r.y + 11 + i, r.x + 13, r.y + 5 + i, 0xFFFFFF); } }
            self.canvas.text_in(&PLAIN, at.x + 28, at.y + 5, at.w - 28, s, TEXT);
        }
        yes
    }
    /// One of several. Yes when another was chosen.
    pub fn choose(&mut self, s: &str, among: &[&str], at: &mut usize) -> bool {
        let id = self.id(Kind::Choose, s);
        let (words, widest) = (canvas::width(&PLAIN, s), among.iter().map(|a| canvas::width(&PLAIN, a)).max().unwrap_or(0));
        let before = if s.is_empty() { 0 } else { words + GAP };
        let all = self.thing(id, What::Control(Kind::Choose), before + (widest + 48).max(96), HIGH, (false, false));
        let field = Rect { x: all.x + before, w: all.w - before, ..all };
        let n = among.len();
        // The app may have emptied it while it lay open.
        if n == 0 { self.open.take_if(|o| o.id == id); }
        if n == 0 && self.pass == Pass::Draw { self.canvas.text(&PLAIN, all.x, all.y + 5, s, MUTED); self.canvas.framed(field, 8, self.border(id), PANEL); }
        if n == 0 { return false; }
        *at = (*at).min(n - 1);
        let old = *at;
        // The list lies below, or above where there is more room.
        let (above, below) = (field.y - 4, self.canvas.h - field.y - field.h - 4);
        let shown = n.min(((above.max(below) - 8) / LINE).max(1) as usize);
        let h = shown as i32 * LINE + 8;
        let list = Rect { x: field.x, y: if h <= below || below >= above { field.y + field.h + 2 } else { field.y - 2 - h }, w: field.w, h };
        let follow = |o: &mut Open| o.top = o.top.clamp((o.at + 1).saturating_sub(shown), o.at).min(n - shown);
        let (event, key) = (self.heard(id).clone(), self.typed(id).and_then(|p| p.key()));
        if let Some(mut o) = self.open.take_if(|o| o.id == id) {
            o.at = o.at.min(n - 1);
            let mut stays = true;
            match (event, key) {
                (Event::Down { x, y, .. }, _) => { stays = false; if list.has(x, y) { *at = (o.top + ((y - list.y - 4).max(0) / LINE) as usize).min(n - 1); } }
                (Event::Wheel(by), _) => { o.top = o.top.saturating_add_signed(by as isize).min(n - shown); }
                (_, Some(Key::Up)) => { o.at = o.at.saturating_sub(1); follow(&mut o); }
                (_, Some(Key::Down)) => { o.at = (o.at + 1).min(n - 1); follow(&mut o); }
                (_, Some(Key::Enter | Key::Char(' '))) => { stays = false; *at = o.at; }
                (_, Some(Key::Escape)) => stays = false,
                _ => {}
            }
            if self.pass == Pass::Draw { self.over = Some((list, among[o.top.min(n - shown)..][..shown].iter().map(|s| s.to_string()).collect(), o.at.wrapping_sub(o.top))); }
            if stays { self.open = Some(o); }
        } else {
            let mut opens = false;
            match (event, key) {
                (Event::Down { x, y, .. }, _) if field.has(x, y) => { self.focus = id; opens = true; }
                (_, Some(Key::Enter | Key::Char(' '))) => opens = true,
                (_, Some(Key::Up | Key::Left)) => *at = at.saturating_sub(1),
                (_, Some(Key::Down | Key::Right)) => *at = (*at + 1).min(n - 1),
                _ => {}
            }
            if opens { let mut o = Open { id, at: *at, top: 0 }; follow(&mut o); self.open = Some(o); }
        }
        if self.pass == Pass::Draw {
            self.canvas.text(&PLAIN, all.x, all.y + 5, s, TEXT);
            self.canvas.framed(field, 8, self.border(id), RAISED);
            self.canvas.text_in(&PLAIN, field.x + 12, field.y + 5, field.w - 40, among[*at], TEXT);
            for i in 0..2 { let (x, y) = (field.x + field.w - 22, field.y + 13 + i); self.canvas.line(x, y, x + 4, y + 4, MUTED); self.canvas.line(x + 4, y + 4, x + 8, y, MUTED); }
        }
        *at != old
    }
    fn select_all(&mut self) { let id = self.focus; if self.has_keys() == Some(Kind::Text) { self.edits.insert(id, Edit { caret: usize::MAX, ..Edit::default() }); } }
    /// One line to type in. `id`: its name, which nobody sees. Yes when the text was changed.
    pub fn text(&mut self, id: &str, t: &mut String) -> bool {
        let id = self.id(Kind::Text, id);
        let at = self.thing(id, What::Control(Kind::Text), 160, HIGH, (true, false));
        let inner = Rect { x: at.x + 10, w: (at.w - 20).max(1), ..at };
        let mut e = self.edits.get(&id).copied().unwrap_or(Edit { caret: usize::MAX, other: usize::MAX, left: 0 });
        // The app may have put another text there.
        (e.caret, e.other) = (t.floor_char_boundary(e.caret), t.floor_char_boundary(e.other));
        let before = |t: &str, i: usize| t[..i].char_indices().next_back().map_or(0, |c| c.0);
        let after = |t: &str, i: usize| t[i..].chars().next().map_or(i, |c| i + c.len_utf8());
        let mut changed = false;
        let (event, key) = (self.heard(id).clone(), self.typed(id));
        // Where a click goes: to the nearer side of a letter.
        let nearest = |x: i32| { let mut p = inner.x - e.left; for (i, c) in t.char_indices() { let w = text::advance(&PLAIN, None, Which::Char(c)); if x < p + w / 2 { return i; } p += w; } t.len() };
        match event {
            // Whoever clicks twice may move a little, and has all of it chosen nevertheless.
            Event::Down { x, y, double } if at.has(x, y) => { (self.focus, self.held) = (id, if double { 0 } else { id }); let i = nearest(x); (e.caret, e.other) = if double { (t.len(), 0) } else { (i, i) }; }
            Event::Move { x, .. } if self.held == id => e.caret = nearest(x),
            _ => {}
        }
        let mut put = |t: &mut String, e: &mut Edit, new: &str| {
            let (a, b) = (e.caret.min(e.other), e.caret.max(e.other));
            // The app may have put more there. As much as is taken away always goes in.
            let gone = t[a..b].chars().count();
            let room = MOST.saturating_sub(t.chars().count() - gone).max(gone);
            let new: String = new.trim_end_matches(['\n', '\r']).chars().map(|c| if c.is_control() { ' ' } else { c }).take(room).collect();
            changed |= t[a..b] != new;
            t.replace_range(a..b, &new);
            (e.caret, e.other) = (a + new.len(), a + new.len());
        };
        if let Event::Paste(s) = &event && self.focus == id { put(t, &mut e, s); }
        if let Some(p) = key {
            let picked = e.caret.min(e.other)..e.caret.max(e.other);
            let to = match p.key() {
                Some(Key::Left) if picked.is_empty() || p.shift => Some(before(t, e.caret)),
                Some(Key::Right) if picked.is_empty() || p.shift => Some(after(t, e.caret)),
                Some(Key::Left) => Some(picked.start),
                Some(Key::Right) => Some(picked.end),
                Some(Key::Home) => Some(0),
                Some(Key::End) => Some(t.len()),
                _ => None,
            };
            if let Some(to) = to { e.caret = to; if !p.shift { e.other = to; } }
            match p.key() {
                Some(Key::Char(c)) => put(t, &mut e, c.encode_utf8(&mut [0; 4])),
                Some(Key::Back) => { if picked.is_empty() { e.other = before(t, e.caret); } put(t, &mut e, ""); }
                Some(Key::Delete) => { if picked.is_empty() { e.other = after(t, e.caret); } put(t, &mut e, ""); }
                Some(Key::Ctrl('a')) => (e.caret, e.other) = (t.len(), 0),
                Some(Key::Ctrl('c')) if !picked.is_empty() => { (self.copy)(&t[picked]); }
                // Only what the clipboard has is taken away here.
                Some(Key::Ctrl('x')) if !picked.is_empty() && (self.copy)(&t[picked.clone()]) => put(t, &mut e, ""),
                _ => {}
            }
        }
        if self.pass == Pass::Draw {
            let (caret, whole) = (canvas::width(&PLAIN, &t[..e.caret]), canvas::width(&PLAIN, t));
            // As little moves as possible, and no room stays free on the right while letters are hidden on the left.
            e.left = e.left.clamp(caret - (inner.w - 2).max(0), caret).clamp(0, (whole - inner.w + 2).max(0));
            let (focus, border) = (self.focus == id, self.border(id));
            self.canvas.framed(at, 8, border, DEEP);
            self.canvas.within(inner, |c| {
                let x = inner.x - e.left;
                if focus && e.caret != e.other { let o = canvas::width(&PLAIN, &t[..e.other]); c.tint(Rect { x: x + caret.min(o), y: at.y + 5, w: (caret - o).abs(), h: 20 }, ACCENT, 110); }
                c.text(&PLAIN, x, at.y + 5, t, TEXT);
                if focus { c.fill(Rect { x: x + caret, y: at.y + 6, w: 2, h: 18 }, ACCENT); }
            });
        }
        self.edits.insert(id, e);
        changed
    }
    /// `n` lines, of which `at` is chosen. `line` is asked only for those that can be seen. Says which one was double-clicked, or had Enter.
    pub fn list(&mut self, id: &str, n: usize, at: &mut usize, line: impl Fn(usize) -> String) -> Option<usize> {
        let id = self.id(Kind::List, id);
        let place = self.thing(id, What::Control(Kind::List), 160, 3 * LINE + 8, (true, true));
        let (inner, last) = (place.less(4), n.saturating_sub(1));
        *at = (*at).min(last);
        let given = *at;
        let shown = ((inner.h / LINE).max(1) as usize).min(n);
        let (mut top, old) = self.tops.get(&id).copied().unwrap_or((0, usize::MAX));
        top = top.min(n - shown);
        let bar = Rect { x: inner.x + inner.w - BAR, w: if n > shown { BAR } else { 0 }, ..inner };
        let (mut went, mut shows, event) = (None, false, self.heard(id).clone());
        let dragged = |y: i32| ((y - bar.y).clamp(0, bar.h) as u128 * (n - shown) as u128 / bar.h.max(1) as u128) as usize;
        match event {
            Event::Down { x, y, .. } if bar.has(x, y) => { (self.focus, self.held) = (id, id); top = dragged(y); }
            Event::Down { x, y, double } if place.has(x, y) => {
                self.focus = id;
                let i = top + ((y - inner.y).max(0) / LINE) as usize;
                if i < n && i < top + shown { *at = i; if double { went = Some(i); } }
            }
            Event::Move { y, .. } if self.held == id => top = dragged(y),
            Event::Wheel(by) if self.under(place, self.focus == id) => top = top.saturating_add_signed(3 * by as isize).min(n - shown),
            _ => {}
        }
        if let Some(p) = self.typed(id) && n > 0 {
            match p.key() {
                Some(Key::Up) => *at = at.saturating_sub(1),
                Some(Key::Down) => *at = (*at + 1).min(last),
                Some(Key::PageUp) => *at = at.saturating_sub(shown),
                Some(Key::PageDown) => *at = (*at + shown).min(last),
                Some(Key::Home) => *at = 0,
                Some(Key::End) => *at = last,
                Some(Key::Enter) if !p.again => went = Some(*at),
                _ => {}
            }
            // Also when it was scrolled away and stays the one it was.
            shows = true;
        }
        // Whoever chooses another line, the person or the app, wants to see it. Whoever only scrolls doesn't.
        let follow = if self.pass == Pass::Draw { *at != old } else { *at != given || shows };
        if follow && n > 0 { top = top.clamp((*at + 1).saturating_sub(shown), *at); }
        if self.pass == Pass::Draw {
            let border = self.border(id);
            self.canvas.framed(place, 8, border, DEEP);
            self.canvas.within(inner, |c| {
                for i in top..top + shown {
                    let r = Rect { x: inner.x, y: inner.y + (i - top) as i32 * LINE, w: inner.w - bar.w, h: LINE };
                    if i == *at { c.round(r, 6, if border == ACCENT { ACCENT } else { EDGE }); }
                    c.text_in(&PLAIN, r.x + 8, r.y + 3, r.w - 16, &line(i), TEXT);
                }
                if n > shown {
                    let h = ((bar.h as u128 * shown as u128 / n as u128) as i32).max(16).min(bar.h);
                    c.round(Rect { x: bar.x + 4, y: bar.y + ((bar.h - h) as u128 * top as u128 / (n - shown) as u128) as i32, w: 6, h }, 3, EDGE);
                }
            });
        }
        self.tops.insert(id, (top, if follow { *at } else { old }));
        went
    }
    /// Takes what is left of the window.
    pub fn picture(&mut self, p: &Picture, how: Fit) {
        let id = self.id(Kind::Picture, "");
        let at = self.thing(id, What::Control(Kind::Picture), 16, 16, (true, true));
        let dots = |at: Rect| vec![PANEL; (at.w * at.h) as usize];
        match (self.pass, how) {
            (Pass::Hear, Fit::Seen(s)) => match *self.heard(id) {
                Event::Down { x, y, .. } if at.has(x, y) => self.held = id,
                Event::Move { .. } if self.held == id => if let Some(v) = &mut s.view { let by = v.drag(self.went.0, self.went.1); s.by = (s.by.0 + by.0, s.by.1 + by.1); },
                Event::Wheel(by) if self.under(at, true) => s.zoom(1.25f64.powi(-by.clamp(-20, 20))),
                _ => {}
            },
            (Pass::Draw, Fit::Whole) => { let mut px = dots(at); show::draw(p, &View::new(at.w, at.h, p), [0, 0, at.w, at.h], PANEL, &mut px); self.canvas.place(at, &px); }
            (Pass::Draw, Fit::Seen(s)) => {
                if s.view.is_none_or(|v| (v.w, v.h) != (at.w.max(1), at.h.max(1))) {
                    let v = match s.view { Some(mut v) => { v.window(at.w, at.h); v } None => View::new(at.w, at.h, p) };
                    (s.view, s.px, s.all) = (Some(v), dots(at), true);
                }
                let Some(v) = &s.view else { return };
                // Only what came into view is worked out anew: a large picture takes a tenth of a second.
                if std::mem::take(&mut s.all) { show::draw(p, v, [0, 0, at.w, at.h], PANEL, &mut s.px); } else if s.by != (0, 0) { show::moved(p, v, s.by, PANEL, &mut s.px); }
                s.by = (0, 0);
                self.canvas.place(at, &s.px);
            }
            _ => {}
        }
    }
    /// Whether this key was pressed, and no control took it: a text box takes letters, a button Space and Enter, a list its arrows.
    pub fn key(&mut self, k: Key) -> bool { matches!(&self.event, Event::Key(p) if self.pass == Pass::Hear && !self.taken && (p.key() == Some(k) || k == Key::Place(p.code))) }
    /// Whether that key is held down and was heard before.
    pub fn again(&self) -> bool { matches!(&self.event, Event::Key(p) if p.again) }
    /// Whether the person wants to close the window. An app that doesn't ask ends then; one that asks ends with `close`.
    pub fn on_close(&mut self) -> bool { self.asked = true; self.pass == Pass::Hear && self.event == Event::Close }
    pub fn close(&mut self) { self.ended = true; }
    /// Calls the app again after so many milliseconds, unless something else happens first. Once: a clock says it each time, not only in the answer that starts it.
    pub fn wake_in(&mut self, ms: u64) { match self.pass { Pass::Draw => self.wake = Some(self.wake.map_or(ms, |w| w.min(ms))), Pass::Hear => self.soon = Some(self.soon.map_or(ms, |w| w.min(ms))), Pass::Measure => {} } }
    /// Gives the keys to the control with this name or these words. Only in an answer, or nobody can take them away again.
    pub fn focus(&mut self, id: &str) { if self.pass == Pass::Hear { self.wish = Some(id.into()); } }
    /// What the window is called, once it shows what this frame says.
    pub fn title(&mut self, s: &str) { self.title = Some(s.into()); }
}
/// What a control does with a key when it has them. All others are for `Ui::key`.
fn takes(kind: Kind, p: &Press) -> bool {
    let Some(k) = p.key() else { return false };
    match kind {
        Kind::Button | Kind::Check => matches!(k, Key::Enter | Key::Char(' ')),
        Kind::Choose => matches!(k, Key::Enter | Key::Char(' ') | Key::Up | Key::Down | Key::Left | Key::Right),
        Kind::Text => matches!(k, Key::Char(_) | Key::Left | Key::Right | Key::Home | Key::End | Key::Back | Key::Delete | Key::Ctrl('a' | 'c' | 'x' | 'v')),
        Kind::List => matches!(k, Key::Up | Key::Down | Key::Home | Key::End | Key::PageUp | Key::PageDown | Key::Enter),
        Kind::Picture => false,
    }
}
