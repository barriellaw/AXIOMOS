//! Keyboard, mouse and what programs copy from each other, for the X11 server. The desktop says little: which of its
//! windows a key or a click went to, never where that window is or which one has the keyboard. The rest is worked out here.
use std::collections::{BTreeMap, HashMap, HashSet};
use crate::{keys, proto::*, tree::*, xi};

/// The kinds of event somebody wants: as bits of the protocol's own masks, or of XInput's, which has a bit for each kind.
#[derive(Clone, Copy)]
pub struct Wants { pub mask: u32, pub xi: bool }
impl Wants { fn has(self, bits: u32, kind: u8) -> bool { self.mask & if self.xi { 1 << kind } else { bits } != 0 } }
/// Who gets what the mouse or the keyboard does until they let go of it. Each program can only take what is its own.
#[derive(Clone)]
pub struct Grab { window: u32, wants: Wants, /** Its windows get what is theirs first. */ shared: bool, /** Ends when all buttons are up. */ held: bool, /** Ends when this key is up. */ key: u8, time: u32 }
/// A grab that begins with a button or a key. 0 stands for any, and `0x8000` for any shift keys.
pub struct Passive { window: u32, keys: bool, detail: u8, mods: u16, wants: Wants, shared: bool }
#[derive(Clone, Copy)]
pub struct Selection { pub who: u32, pub window: u32, pub time: u32 }
/// A window that another program may put a property on, because it asked for what that program has.
/// `open` until it says that the copy is there, `watch` when it wants to know when that has been read. Of the names, those
/// with `true` may still be written. `old`: the window or its program has gone, or it has asked for much since. Whoever was asked doesn't know that, so until it
/// has answered, and for a minute (`since`) after that, what it does there is no error and does nothing. `long`: names under which it said that a long text comes.
struct Lent { by: u32, to: u32, window: u32, what: (u32, u32), names: Vec<(u32, bool)>, long: Vec<u32>, watch: bool, open: bool, old: bool, since: u32 }
impl Lent { fn is(&self, to: u32, window: u32) -> bool { self.to == to && self.window == window && !self.old } }
/// How many questions of one program from the last minute may be open. How many to one program from the last minute, how many of one program whose windows are there, and how
/// many to one program whose windows went longer ago: some programs never answer, and that may not keep others from asking for ever. The minute, in milliseconds.
const OPEN: usize = 64;
const ASKED: usize = 256;
const MINUTE: u32 = 60_000;
#[derive(Default)]
pub struct Input {
    /// The desktop's front window as far as is known, and the X11 window that gets the keys: 0 for none.
    active: u32, focus: u32, back: u8, focus_time: u32,
    /// The window without a parent the pointer was last in, the place on the screen, and the innermost window there.
    top: u32, at: (i32, i32), over: u32,
    buttons: u16, mods: u16, lock: bool, /** The number of the keyboard layout. */ pub layout: u8,
    pub selections: BTreeMap<u32, Selection>, lent: Vec<Lent>,
}
impl Input {
    /// The window with a frame that is in front, or 0.
    pub fn front(&self) -> u32 { self.active }
    /// The shift keys that are held, and whether Caps Lock is on.
    pub fn shifts(&self) -> (u16, bool) { (self.mods, self.lock) }
    pub fn lent(&self, to: u32, window: u32) -> bool { self.lent.iter().any(|l| l.is(to, window)) }
    pub fn lent_name(&self, to: u32, window: u32, name: u32) -> bool { self.lent.iter().any(|l| l.is(to, window) && l.names.contains(&(name, true))) }
    pub fn old(&self, to: u32, window: u32) -> bool { self.lent.iter().any(|l| l.old && l.to == to && l.window == window) }
    pub fn old_name(&self, to: u32, window: u32, name: u32) -> bool { self.lent.iter().any(|l| l.old && l.to == to && l.window == window && l.names.iter().any(|n| n.0 == name)) }
    /// A window has gone (`by` is `None`), or a program that asked.
    fn ages(&mut self, by: Option<u32>, gone: impl Fn(u32) -> bool, now: u32) {
        let mut any = false;
        for l in &mut self.lent { if !l.old && (Some(l.by) == by || gone(l.window)) { (l.old, l.since, any) = (true, now, true); } }
        if any { self.tidy(now); }
    }
    pub fn tidy(&mut self, now: u32) {
        if self.lent.is_empty() { return; }
        self.lent.retain(|l| !l.old || l.open || now.wrapping_sub(l.since) < MINUTE);
        // Of those that were answered the last few are enough, and so are the last of those that never were. They are in the order in which they were asked.
        let spare = |l: &Lent| l.old && (!l.open || now.wrapping_sub(l.since) >= MINUTE);
        let mut many: HashMap<(u32, bool), usize> = HashMap::new();
        for l in self.lent.iter().filter(|l| spare(l)) { *many.entry((l.to, l.open)).or_default() += 1; }
        self.lent.retain(|l| { if !spare(l) { return true; } let n = many.entry((l.to, l.open)).or_default(); *n -= 1; *n < if l.open { ASKED } else { OPEN } });
    }
    pub fn watch(&mut self, to: u32, window: u32, on: bool) { for l in &mut self.lent { if l.is(to, window) { l.watch = on; } } }
    /// Programs that want to know when a property they put on this window changes. Once it has been read, that is all.
    pub fn watchers(&mut self, window: u32, name: u32, deleted: bool) -> Vec<u32> {
        let mut to = vec![];
        for l in &mut self.lent {
            if l.old || l.window != window || !l.names.iter().any(|n| n.0 == name) { continue; }
            if l.watch && !to.contains(&l.to) { to.push(l.to); }
            if deleted { l.names.retain(|n| n.1 || n.0 != name); }
        }
        to
    }
    /// A program begins a long text there, which comes in pieces.
    pub fn begins(&mut self, to: u32, window: u32, name: u32) { for l in &mut self.lent { if l.is(to, window) && l.open && l.names.contains(&(name, true)) && !l.long.contains(&name) { l.long.push(name); } } }
    /// An answer about a window that is gone, or whose program is.
    pub fn answered(&mut self, to: u32, window: u32, what: (u32, u32), now: u32) { if let Some(l) = self.lent.iter_mut().find(|l| l.old && l.open && l.to == to && l.window == window && l.what == what) { (l.open, l.since) = (false, now); } }
    /// The last piece of a text has been written.
    pub fn finished(&mut self, to: u32, window: u32, name: u32) { for l in &mut self.lent { if l.is(to, window) && !l.open { for n in &mut l.names { if n.0 == name { n.1 = false; } } } } }
    /// A program has ended. `left` are the things that are still there. Gives the selections it had.
    pub fn forget(&mut self, who: u32, left: &HashSet<u32>, now: u32) -> Vec<u32> {
        let had = self.selections.iter().filter(|(_, s)| s.who == who).map(|(n, _)| *n).collect();
        self.selections.retain(|_, s| s.who != who);
        self.lent.retain(|l| l.to != who);
        self.ages(Some(who), |w| !left.contains(&w), now);
        if !left.contains(&self.top) { (self.top, self.buttons) = (0, 0); }
        if !left.contains(&self.active) { self.mods = 0; }
        for w in [&mut self.active, &mut self.focus, &mut self.over] { if !left.contains(w) { *w = 0; } }
        had
    }
}
pub const ANY_MODS: u16 = 0x8000;
const PRESS: u32 = 1 << 2;
const FOCUS: u32 = 1 << 21;
/// For how long a program that was asked to close may say nothing, in milliseconds.
const PATIENCE: u32 = 5000;
pub fn later(a: u32, b: u32) -> bool { a.wrapping_sub(b) as i32 > 0 }

// ---- keys ----
/// Keys the kernel marks with the top bit: its number, X11's number, and what X11 calls it.
const EXTRA: [(u8, u8, u32); 18] = [
    (0x9C, 104, 0xFF8D), (0x9D, 105, 0xFFE4), (0xB5, 106, 0xFFAF), (0xB7, 107, 0xFF61), (0xB8, 108, 0xFFEA), (0xC7, 110, 0xFF50), (0xC8, 111, 0xFF52), (0xC9, 112, 0xFF55), (0xCB, 113, 0xFF51),
    (0xCD, 114, 0xFF53), (0xCF, 115, 0xFF57), (0xD0, 116, 0xFF54), (0xD1, 117, 0xFF56), (0xD2, 118, 0xFF63), (0xD3, 119, 0xFFFF), (0xDB, 133, 0xFFEB), (0xDC, 134, 0xFFEC), (0xDD, 135, 0xFF67),
];
/// The kernel's number for a key as X11's.
fn code(scan: u32) -> Option<u8> { match scan { 1..=0x58 => Some(scan as u8 + 8), _ => EXTRA.iter().find(|k| k.0 as u32 == scan).map(|k| k.1) } }
/// What a key means without and with Shift, and both again on the third level: nothing, if it has none there. Then programs take the first two.
pub fn meaning(layout: u8, code: u8) -> [u32; 4] {
    let same = |k: u32| [k, k, 0, 0];
    // Without XKEYBOARD this is what the libraries of GTK and Qt look for.
    if code == 108 && keys::has_third(layout) { return same(0xFF7E); }
    if let Some(k) = EXTRA.iter().find(|k| k.1 == code) { return same(k.2); }
    let scan = code.wrapping_sub(8);
    match scan {
        1 => same(0xFF1B), 14 => same(0xFF08), 15 => [0xFF09, 0xFE20, 0, 0], 28 => same(0xFF0D), 29 => same(0xFFE3), 42 => same(0xFFE1), 54 => same(0xFFE2), 56 => same(0xFFE9), 58 => same(0xFFE5),
        55 | 71..=83 => same(match keys::sign(layout, scan, false, false) { c @ '0'..='9' => 0xFFB0 + c as u32 - 48, c => 0xFF80 + c as u32 }),
        59..=68 => same(0xFFBE + scan as u32 - 59), 69 => same(0xFF7F), 70 => same(0xFF14), 87 | 88 => same(0xFFC8 + scan as u32 - 87),
        0..=0x7F => [(false, false), (true, false), (false, true), (true, true)].map(|(shift, third)| match keys::sign(layout, scan, shift, third) as u32 { c @ (0..=0xFF | 0x20AC) => c, c => 0x0100_0000 | c }),
        _ => [0; 4],
    }
}
/// The keys for Shift, Lock, Control and Alt, in the order of their bits, and for the third level the last one. The other three have none.
pub fn shift_keys(layout: u8) -> [[u8; 2]; 8] {
    let (alt, third) = if keys::has_third(layout) { (0, 108) } else { (108, 0) };
    [[50, 62], [66, 0], [37, 105], [64, alt], [0; 2], [0; 2], [0; 2], [third, 0]]
}

impl<D: Desktop> Server<D> {
    /// What the desktop says happened, as `WIN_EVENT` gives it.
    pub fn event(&mut self, [win, kind, a, b, c, d]: [u32; 6], now_ms: u32) {
        self.tick(now_ms);
        // Only a key says which keyboard it is. Programs hear of a new one before they look the key up.
        if matches!(kind, 1 | 6) && d != self.input.layout as u32 { self.other_keys(d); }
        let Some(top) = self.window(ROOT).and_then(|r| r.kids.iter().copied().find(|k| self.window(*k).and_then(|w| w.top.as_ref()).is_some_and(|t| t.desk == win as u64))) else { return };
        let who = self.owner(top);
        let menu = self.window(top).is_some_and(|w| w.menu);
        // A click also gives the keyboard back to a window that had let go of it.
        if matches!(kind, 1 | 3) && !menu && (self.input.active != top || kind == 3 && self.input.focus == 0) { self.focus_on(top); }
        match kind {
            1 | 6 => self.key(who, kind == 1, a, c),
            2 | 3 | 4 | 8 => {
                let o = self.on_screen(top);
                self.moved(who, top, (o.0.saturating_add(a as i32), o.1.saturating_add(b as i32)));
                match kind {
                    3 => self.press(who, if c == 2 { 3 } else { 1 }),
                    // Only told once both buttons are up.
                    4 => for n in [1, 3] { if self.input.buttons >> (n - 1) & 1 == 1 { self.release(who, n); } },
                    8 => { self.press(who, 1); self.release(who, 1); }
                    _ => {}
                }
            }
            7 => {
                if self.input.top != top { let (o, w) = (self.on_screen(top), self.window(top).map_or((0, 0), |w| (w.w / 2, w.h / 2))); self.moved(who, top, (o.0 + w.0, o.1 + w.1)); }
                let n = if (a as i32) < 0 { 4 } else { 5 };
                for _ in 0..(a as i32).unsigned_abs().min(20) { self.press(who, n); self.release(who, n); }
            }
            5 => self.close_asked(who, top),
            _ => {}
        }
    }
    fn close_asked(&mut self, who: u32, top: u32) {
        let (kind, delete, now) = (self.atom(b"WM_PROTOCOLS"), self.atom(b"WM_DELETE_WINDOW"), self.now);
        let knows = self.list(top, "WM_PROTOCOLS").contains(&delete);
        let Some(c) = self.client(who) else { return };
        // One that was asked before and has said nothing since hangs. So does one that can't be asked, as good as.
        if !knows || !c.heard && c.asked.is_some_and(|t| now.wrapping_sub(t) >= PATIENCE) { c.over = true; return; }
        if c.heard || c.asked.is_none() { c.asked = Some(now); }
        c.heard = false;
        self.tell(who, event(33, 32, W::default().w(top).w(kind).w(delete).w(now)));
    }

    // ---- the keyboard ----
    /// A number that is no layout counts as the first one, but is remembered, or every key would be told again.
    fn other_keys(&mut self, layout: u32) {
        let layout = layout.min(255) as u8;
        if std::mem::replace(&mut self.input.layout, layout) == layout { return; }
        for who in 0..self.clients.len() as u32 { if self.client(who).is_some_and(|c| c.up) { self.tell_keyboard(who); for (what, first, n) in [(1, 8, 248), (0, 0, 0)] { self.tell(who, event(34, 0, W::default().u8(what).u8(first).u8(n))); } } }
    }
    fn key(&mut self, who: u32, down: bool, scan: u32, mods: u32) {
        let Some(k) = code(scan) else { return };
        let (new, lock) = ((mods & 1 | (mods & 2) << 1 | (mods & 4) << 1 | (mods & 8) << 4) as u16, mods & 16 != 0);
        // The shift keys count from the event after their own.
        if !shift_keys(self.input.layout).iter().flatten().any(|s| *s == k) { (self.input.mods, self.input.lock) = (new, lock); self.tell_shifts(who, k, down); }
        let state = self.state();
        self.raw(who, if down { 2 } else { 3 }, k, None);
        // Each program knows only of keys that were pressed for it.
        if let Some(b) = self.client(who).and_then(|c| c.down.get_mut(k as usize / 8)) { if down { *b |= 1 << (k % 8); } else { *b &= !(1 << (k % 8)); } }
        (self.input.mods, self.input.lock) = (new, lock);
        let (kind, bit, pos) = (if down { 2 } else { 3 }, if down { 1 } else { 2 }, self.known_at(who));
        let focus = if self.input.focus != 0 && self.owner(self.input.focus) == who { self.input.focus } else { 0 };
        // Keys go to the window the pointer is in, if that is inside the one with the keyboard.
        let from = if focus != 0 && self.within(self.input.over, focus) { self.input.over } else { focus };
        if down && self.client(who).is_some_and(|c| c.keys.is_none()) && let Some(g) = self.waiting(who, from, true, k, state) { if let Some(c) = self.client(who) { c.keys = Some(Grab { key: k, ..g }); } }
        match self.client(who).and_then(|c| c.keys.clone()) {
            Some(g) => {
                if (!g.shared || from == 0 || self.spread(who, from, focus, bit, kind, k, pos, state).is_none()) && (!g.wants.xi || g.wants.has(bit, kind)) { self.report(who, g.wants, kind, k, g.window, g.window, pos, state); }
                if !down && g.key == k && let Some(c) = self.client(who) { c.keys = None; }
            }
            None => if from != 0 { self.spread(who, from, focus, bit, kind, k, pos, state); }
        }
        // What a shift key did itself: after it.
        self.tell_shifts(who, k, down);
    }
    /// The state of shift keys and buttons, as events carry it.
    fn state(&self) -> u16 { self.input.mods | (self.input.lock as u16) << 1 | self.input.buttons << 8 }
    /// Gives the keyboard to a window the person or the program brought to the front, the way window managers do.
    pub fn focus_on(&mut self, id: u32) {
        self.input.active = id;
        for c in self.clients.iter_mut().flatten() { c.down = [0; 32]; }
        let who = self.owner(id);
        let hints = self.window(id).and_then(|w| w.props.get(&WM_HINTS)).map(|p| p.data.iter().take(8).copied().collect::<Vec<_>>()).unwrap_or_default();
        let wants = hints.len() < 8 || hints[0] & 1 == 0 || hints[4..8] != [0; 4];
        let (kind, take, now) = (self.atom(b"WM_PROTOCOLS"), self.atom(b"WM_TAKE_FOCUS"), self.now);
        // One that already has it inside keeps it there.
        if wants && !self.within(self.input.focus, id) { self.focus_to(id, 2); }
        self.tell_shifts(who, 0, false);
        if self.list(id, "WM_PROTOCOLS").contains(&take) { self.tell(who, event(33, 32, W::default().w(id).w(kind).w(take).w(now))); }
    }
    fn focus_to(&mut self, to: u32, back: u8) {
        let from = std::mem::replace(&mut self.input.focus, to);
        (self.input.back, self.input.focus_time) = (back, self.now);
        let list = self.crossing(from, to);
        let places = if list.is_empty() { HashMap::new() } else { self.places([from, to]) };
        for (enters, id, how) in list {
            let (who, kind, now) = (self.owner(id), if enters { 9 } else { 10 }, self.now);
            if self.chosen(who, id, xi::KEYBOARD) >> kind & 1 == 1 { let (at, o) = (self.known_at(who), places.get(&id).copied().unwrap_or_default().0); let _ = self.answer(who, xi::comes(kind, 0, how, now, id, at, o, enters, (0, false))); }
            else if self.mask(who, id) & FOCUS != 0 { self.tell(who, event(kind, how, W::default().w(id).u8(0))); }
        }
    }
    /// Where two windows and all around them begin on the screen, and whether the keyboard is in them or around them. One walk for each.
    fn places(&self, ends: [u32; 2]) -> HashMap<u32, ((i32, i32), bool)> {
        let mut places = HashMap::new();
        for id in ends {
            let (mut line, mut id) = (vec![], id);
            while id > ROOT && let Some(w) = self.window(id) { line.push((id, w.x + w.border, w.y + w.border)); id = w.parent; }
            let (mut o, mut focus) = ((0, 0), false);
            for (id, x, y) in line.into_iter().rev() { o = (o.0 + x, o.1 + y); focus |= id == self.input.focus; places.insert(id, (o, focus)); }
        }
        places
    }
    /// Where the pointer was when a program last heard of it.
    fn known_at(&mut self, who: u32) -> (i32, i32) { self.client(who).map_or((0, 0), |c| c.pointer) }
    /// Which windows are left and entered on the way from one to another, and how: 0 upwards, 1 on the way, 2 downwards, 3 and 4 the same between branches.
    fn crossing(&self, from: u32, to: u32) -> Vec<(bool, u32, u8)> {
        if from == to { return vec![]; }
        let up = |id: u32| { let (mut l, mut id) = (vec![], id); while id > ROOT && let Some(w) = self.window(id) { l.push(id); id = w.parent; } l };
        let (a, b) = (up(from), up(to));
        let common: HashSet<u32> = a.iter().copied().collect::<HashSet<_>>().intersection(&b.iter().copied().collect()).copied().collect();
        let (down, rise) = (common.contains(&from), common.contains(&to));
        let (end, way) = if down || rise { (if down { 2 } else { 0 }, 1) } else { (3, 4) };
        let mut out = vec![];
        if let Some(f) = a.first() { out.push((false, *f, end)); }
        out.extend(a.iter().skip(1).filter(|i| !common.contains(i)).map(|i| (false, *i, way)));
        out.extend(b.iter().skip(1).rev().filter(|i| !common.contains(i)).map(|i| (true, *i, way)));
        if let Some(t) = b.first() { out.push((true, *t, if down { 0 } else if rise { 2 } else { 3 })); }
        out
    }

    // ---- the mouse ----
    /// The innermost window at a place on the screen, in this one.
    fn innermost(&self, top: u32, (x, y): (i32, i32)) -> u32 {
        let (mut at, (mut ox, mut oy)) = (top, self.on_screen(top));
        while let Some(w) = self.window(at) {
            let Some((k, w)) = w.kids.iter().rev().filter_map(|k| Some((*k, self.window(*k)?))).find(|(_, w)| w.mapped && x >= ox + w.x && y >= oy + w.y && x < ox + w.x + w.w + 2 * w.border && y < oy + w.y + w.h + 2 * w.border) else { break };
            (at, ox, oy) = (k, ox + w.x + w.border, oy + w.y + w.border);
        }
        at
    }
    fn moved(&mut self, who: u32, top: u32, at: (i32, i32)) {
        let size = |s: &Self, t: u32| { let o = s.on_screen(t); s.window(t).is_some_and(|w| at.0 >= o.0 && at.1 >= o.1 && at.0 < o.0 + w.w && at.1 < o.1 + w.h) };
        // Beside this window there may be another one of the same program: under a menu, or while a button is held.
        // While a button is held, the desktop tells the window it was pressed in, also when the pointer is on a menu of that window.
        let base = self.framed(who, top);
        let menu = self.window(ROOT).map(|r| r.kids.clone()).unwrap_or_default().into_iter().filter(|k| *k != top && size(self, *k)).filter_map(|k| { let t = self.window(k)?.top.as_ref()?; (t.of.is_some() && t.of == base).then_some((t.desk, k)) }).max();
        let hit = if let Some((_, m)) = menu.filter(|m| self.window(top).and_then(|w| w.top.as_ref()).is_none_or(|t| t.of.is_none() || t.desk < m.0 || !size(self, top))) { m } else if size(self, top) { top } else { self.window(ROOT).and_then(|r| r.kids.iter().rev().copied().find(|k| self.owner(*k) == who && self.window(*k).is_some_and(|w| w.mapped && w.top.is_some()) && size(self, *k))).unwrap_or(0) };
        let over = if hit == 0 { 0 } else { self.innermost(hit, at) };
        let still = self.input.at == at && self.input.top == top;
        (self.input.top, self.input.at) = (top, at);
        let before = self.client(who).map_or(at, |c| std::mem::replace(&mut c.pointer, at));
        self.cross(over, 0);
        if still { return; }
        // As far as this program knew where it was.
        self.raw(who, 6, 0, Some((at.0.saturating_sub(before.0), at.1.saturating_sub(before.1))));
        let (held, state) = (self.input.buttons, self.state());
        // Moving at all, moving with any button, or with a certain one.
        let bits = 1 << 6 | if held != 0 { 1 << 13 | (held as u32 & 31) << 8 } else { 0 };
        self.pointer(who, bits, 6, 0, state);
    }
    /// The pointer is in another window now. `mode` is 1 and 2 when only a grab begins or ends.
    fn cross(&mut self, to: u32, mode: u8) {
        let from = std::mem::replace(&mut self.input.over, to);
        self.crossed(from, to, mode);
    }
    fn crossed(&mut self, from: u32, to: u32, mode: u8) {
        let (state, now) = (self.state(), self.now);
        let list = self.crossing(from, to);
        if list.is_empty() { return; }
        let places = self.places([from, to]);
        for (enters, id, how) in list {
            let who = self.owner(id);
            let g = self.client(who).and_then(|c| c.grab.clone());
            let (kind, bit) = if enters { (7, 1 << 4) } else { (8, 1 << 5) };
            let wants = match g { Some(g) if mode == 0 && !g.shared => if g.window == id { g.wants } else { continue }, _ => self.wants(who, id, kind) };
            if !wants.has(bit, kind) { continue; }
            // It may be in another program's window by now, and where in that is not for this one to know.
            let at = self.known_at(who);
            let (o, focus) = places.get(&id).copied().unwrap_or_default();
            if wants.xi { let g = self.grouped(who); let _ = self.answer(who, xi::comes(kind, mode, how, now, id, at, o, focus, (state, g))); continue; }
            self.tell(who, event(kind, how, W::default().w(now).w(ROOT).w(id).w(0).h(at.0).h(at.1).h(at.0 - o.0).h(at.1 - o.1).h(state as i32).u8(mode).u8(2 | focus as u8)));
        }
    }
    fn press(&mut self, who: u32, n: u8) {
        self.raw(who, 4, n, None);
        let state = self.state();
        let source = if self.input.over == 0 { ROOT } else { self.input.over };
        if self.client(who).is_some_and(|c| c.grab.is_none()) {
            if let Some(g) = self.waiting(who, source, false, n, state) {
                self.crossed(source, g.window, 1);
                if let Some(c) = self.client(who) { c.grab = Some(g); }
                self.pointer(who, PRESS, 4, n, state);
            } else if let Some((window, wants)) = self.spread(who, source, ROOT, PRESS, 4, n, self.input.at, state) {
                // Until the button is up, everything goes there.
                let time = self.now;
                if let Some(c) = self.client(who) { c.grab = Some(Grab { window, wants, shared: !wants.xi && wants.mask >> 24 & 1 == 1, held: true, key: 0, time }); }
            }
        } else { self.pointer(who, PRESS, 4, n, state); }
        self.input.buttons |= 1 << (n - 1);
    }
    fn release(&mut self, who: u32, n: u8) {
        self.raw(who, 5, n, None);
        let state = self.state();
        self.pointer(who, 1 << 3, 5, n, state);
        self.input.buttons &= !(1 << (n - 1));
        if self.input.buttons == 0 && let Some(c) = self.client(who) && c.grab.as_ref().is_some_and(|g| g.held) { c.grab = None; }
    }
    /// Something the mouse did, for the windows of the program it happened in.
    fn pointer(&mut self, who: u32, bits: u32, kind: u8, n: u8, state: u16) {
        let (at, source) = (self.input.at, if self.input.over == 0 { ROOT } else { self.input.over });
        match self.client(who).and_then(|c| c.grab.clone()) {
            Some(g) => if (!g.shared || self.spread(who, source, ROOT, bits, kind, n, at, state).is_none()) && g.wants.has(bits, kind) { self.report(who, g.wants, kind, n, g.window, source, at, state); },
            None => { self.spread(who, source, ROOT, bits, kind, n, at, state); }
        }
    }
    /// What a program wants to hear of one kind of event in a window. If it chose it through XInput, it hears it only that way.
    fn wants(&mut self, who: u32, id: u32, kind: u8) -> Wants {
        let mask = self.chosen(who, id, if matches!(kind, 2 | 3 | 9 | 10) { xi::KEYBOARD } else { xi::POINTER });
        if mask >> kind & 1 == 1 { Wants { mask, xi: true } } else { Wants { mask: self.mask(who, id), xi: false } }
    }
    /// Tells the first window that wants to know, from `source` outwards to `last`. Gives that window and what it listens for.
    #[allow(clippy::too_many_arguments)]
    fn spread(&mut self, who: u32, source: u32, last: u32, bits: u32, kind: u8, n: u8, at: (i32, i32), state: u16) -> Option<(u32, Wants)> {
        let mut id = source;
        loop {
            let wants = self.wants(who, id, kind);
            if wants.has(bits, kind) { self.report(who, wants, kind, n, id, source, at, state); return Some((id, wants)); }
            let w = self.window(id)?;
            if id == last || id == ROOT || w.stops & bits != 0 { return None; }
            id = w.parent;
        }
    }
    #[allow(clippy::too_many_arguments)]
    fn report(&mut self, who: u32, wants: Wants, kind: u8, n: u8, on: u32, source: u32, at: (i32, i32), state: u16) {
        // Which child of the window it happened in.
        let mut child = source;
        while child != on && let Some(w) = self.window(child) && w.parent != on { child = w.parent; }
        if child == on || self.window(child).is_none() { child = 0; }
        let (o, now) = (self.on_screen(on), self.now);
        if wants.xi { let g = self.grouped(who); let _ = self.answer(who, xi::does(kind, n, now, on, child, at, o, (state, g))); return; }
        self.tell(who, event(kind, n, W::default().w(self.now).w(ROOT).w(on).w(child).h(at.0).h(at.1).h(at.0 - o.0).h(at.1 - o.1).h(state as i32).u8(1)));
    }
    /// A grab that begins with this button or key, from the outermost window inwards.
    fn waiting(&mut self, who: u32, source: u32, keys: bool, n: u8, state: u16) -> Option<Grab> {
        let (mut line, mut id) = (vec![], source);
        while let Some(w) = self.window(id) { line.push(id); id = w.parent; }
        let c = self.client(who)?;
        if c.waits.is_empty() { return None; }
        let p = line.iter().rev().find_map(|id| c.waits.iter().find(|p| p.window == *id && p.keys == keys && (p.detail == 0 || p.detail == n) && (p.mods & ANY_MODS != 0 || p.mods == state & 0xFF)))?;
        let (window, wants, shared) = (p.window, p.wants, p.shared);
        Some(Grab { window, wants, shared, held: true, key: 0, time: self.now })
    }

    // ---- windows that go ----
    /// A window isn't shown any more, and so neither is what is in it.
    pub fn hidden(&mut self, id: u32) {
        let who = self.owner(id);
        let seen = |s: &Self, w: u32| w == ROOT || s.place(w).is_some_and(|p| p.3);
        for pick in [|c: &mut Client| &mut c.grab, |c: &mut Client| &mut c.keys] as [fn(&mut Client) -> &mut Option<Grab>; 2] {
            let Some(w) = self.client(who).and_then(|c| pick(c).as_ref().map(|g| g.window)) else { continue };
            if !seen(self, w) && let Some(c) = self.client(who) { *pick(c) = None; }
        }
        if self.within(self.input.top, id) { (self.input.top, self.input.buttons) = (0, 0); }
        if self.within(self.input.active, id) { (self.input.active, self.input.mods) = (0, 0); }
        // The nearest one around it that is still shown.
        let next = |s: &Self, w: u32| { let mut line = vec![]; let mut w = w; while w > ROOT && let Some(v) = s.window(w) { line.push((w, v.mapped)); w = v.parent; } line.iter().rev().take_while(|l| l.1).last().map_or(0, |l| l.0) };
        if self.within(self.input.over, id) { let to = next(self, id); self.cross(to, 0); }
        if self.within(self.input.focus, id) { let to = match self.input.back { 2 => match next(self, id) { 0 => self.input.active, w => w }, 1 => self.input.active, _ => 0 }; self.focus_to(to, self.input.back); }
    }
    /// A window is about to be gone for good.
    pub fn lost(&mut self, id: u32) {
        let who = self.owner(id);
        let had: Vec<u32> = self.input.selections.iter().filter(|(_, s)| s.window == id).map(|(n, _)| *n).collect();
        self.input.selections.retain(|_, s| s.window != id);
        self.input.ages(None, |w| w == id, self.now);
        self.deaf(id);
        self.left(who, had, 1);
        if let Some(c) = self.client(who) { c.waits.retain(|p| p.window != id); c.chosen.retain(|k, _| k.0 != id); c.shows.retain(|_, w| *w != id); }
    }

    // ---- what both kinds of request do ----
    /// A program takes the mouse or the keyboard. 0: it has it.
    pub fn take(&mut self, who: u32, keys: bool, window: u32, time: u32, wants: Wants, shared: bool) -> Res<u8> {
        self.mine(who, window)?;
        let now = self.now;
        let time = if time == 0 { now } else { time };
        let seen = window == ROOT || self.place(window).is_some_and(|p| p.3);
        let c = self.client(who).ok_or((WINDOW, window))?;
        let slot = if keys { &mut c.keys } else { &mut c.grab };
        let status = if !seen { 3 } else if later(time, now) || slot.as_ref().is_some_and(|g| !g.held && later(g.time, time)) { 2 } else { 0 };
        if status == 0 {
            *slot = Some(Grab { window, wants, shared, held: false, key: 0, time });
            if !keys { let over = self.input.over; if self.owner(over) == who { self.crossed(over, window, 1); } }
        }
        Ok(status)
    }
    pub fn let_go(&mut self, who: u32, keys: bool, time: u32) {
        let now = self.now;
        let time = if time == 0 { now } else { time };
        let Some(c) = self.client(who) else { return };
        let slot = if keys { &mut c.keys } else { &mut c.grab };
        if let Some(g) = slot && !later(time, now) && !later(g.time, time) { let w = g.window; *slot = None; if !keys { let over = self.input.over; if self.owner(over) == who { self.crossed(w, over, 2); } } }
    }
    /// From now on a button or a key begins a grab. The window is the program's own.
    #[allow(clippy::too_many_arguments)]
    pub fn wait_for(&mut self, who: u32, window: u32, keys: bool, detail: u8, mods: u16, wants: Wants, shared: bool) -> Res {
        let c = self.client(who).ok_or((WINDOW, window))?;
        let n = c.waits.len() as u64 / 16;
        c.waits.retain(|p| (p.window, p.keys, p.detail, p.mods, p.wants.xi) != (window, keys, detail, mods, wants.xi));
        if c.waits.len() >= 1024 { return Err((ALLOC, window)); }
        c.waits.push(Passive { window, keys, detail, mods, wants, shared });
        self.costs(n);
        Ok(())
    }
    pub fn wait_no_more(&mut self, who: u32, window: u32, keys: bool, detail: u8, mods: u16, xi: bool) {
        let Some(c) = self.client(who) else { return };
        let n = c.waits.len() as u64 / 16;
        c.waits.retain(|p| !(p.window == window && p.keys == keys && p.wants.xi == xi && (detail == 0 || p.detail == detail) && (mods & ANY_MODS != 0 || p.mods == mods)));
        self.costs(n);
    }
    /// The keys that shift and the buttons, for a program that has the pointer. Others learn nothing of them.
    pub fn held_by(&self, who: u32) -> u16 { if self.owner(self.input.top) == who { self.state() } else { 0 } }
    /// The child of a window the pointer is in, where it was when this program last heard of it, where the window begins, and
    /// what is held. Where it is in others' windows is theirs.
    pub fn where_is(&mut self, who: u32, id: u32) -> (u32, (i32, i32), (i32, i32), u16) {
        let (at, o) = (self.client(who).map_or((0, 0), |c| c.pointer), self.on_screen(id));
        let mut child = if self.owner(self.input.top) == who { self.input.over } else { 0 };
        while child != id && let Some(w) = self.window(child) && w.parent != id { child = w.parent; }
        if child == id || self.window(child).is_none() { child = 0; }
        (child, at, o, self.held_by(who))
    }
    /// A program gives the keyboard to one of its windows, or to none.
    pub fn give(&mut self, who: u32, id: u32, time: u32, back: u8) -> Res {
        let now = self.now;
        let time = if time == 0 { now } else { time };
        if id > 1 { self.mine(who, id)?; if id != ROOT && !self.place(id).is_some_and(|p| p.3) { return Err((MATCH, id)); } }
        // Only the program in front has the keyboard to give.
        if self.input.active != 0 && self.owner(self.input.active) != who || later(time, now) || later(self.input.focus_time, time) { return Ok(()); }
        // Where the pointer is, and everywhere, both mean the window in front: only that has the keyboard here.
        self.focus_to(if id == 1 || id == ROOT { self.input.active } else { id }, back);
        Ok(())
    }
    /// Which of a program's windows has the keyboard. 1: that is another program's business.
    pub fn has(&self, who: u32) -> (u32, u8) {
        let (f, a) = (self.input.focus, self.input.active);
        if f != 0 && self.owner(f) == who || f == 0 && a != 0 && self.owner(a) == who { (f, self.input.back) } else { (1, 0) }
    }

    // ---- requests ----
    pub fn asks(&mut self, who: u32, op: u8, d: u8, r: &mut R) -> Res {
        let now = self.now;
        let when = |t: u32| if t == 0 { now } else { t };
        match op {
            22 => {
                let (id, name, t) = (r.u32()?, r.u32()?, when(r.u32()?));
                if id != 0 { self.mine(who, id)?; }
                self.known(who, name)?;
                let old = self.input.selections.get(&name).copied();
                if later(t, now) || old.is_some_and(|s| later(s.time, t)) { return Ok(()); }
                // Nobody can say that somebody else has nothing.
                if id == 0 && old.is_none_or(|s| s.who != who) { return Ok(()); }
                if let Some(s) = old && s.who != who { let e = event(29, 0, W::default().w(t).w(s.window).w(name)); let to = s.who; self.tell(to, e); }
                // A few hundred kinds of thing to copy are more than anybody has.
                if id != 0 && old.is_none_or(|s| s.who != who) && self.input.selections.values().filter(|s| s.who == who).count() >= 256 { return Err((ALLOC, name)); }
                if id == 0 { self.input.selections.remove(&name); } else { self.input.selections.insert(name, Selection { who, window: id, time: t }); }
                self.took(who, name, id);
                Ok(())
            }
            23 => { let name = r.u32()?; self.known(who, name)?; let w = self.holder(name); self.answer(who, reply(0, W::default().w(w))) }
            24 => {
                let (id, name, target, prop, t) = (r.u32()?, r.u32()?, r.u32()?, r.u32()?, r.u32()?);
                if self.owner(id) != who { return Err((WINDOW, id)); }
                self.known(who, name)?;
                self.known(who, target)?;
                if prop != 0 { self.known(who, prop)?; }
                if self.serves(name) { self.serve(who, (id, name, target, prop, t)); return Ok(()); }
                // One that doesn't read what it is told isn't told more.
                let has = self.input.selections.get(&name).map(|s| (s.who, s.window)).filter(|s| self.client(s.0).is_some_and(|c| c.out.len() < 1 << 20));
                // Nothing that is still to be answered is forgotten to make room: whoever answers would get an error.
                let l = &self.input.lent;
                let has = has.filter(|h| h.0 == who || l.iter().filter(|l| l.open && !l.old && l.by == who && now.wrapping_sub(l.since) < MINUTE).count() < OPEN
                    && l.iter().filter(|l| l.open && !l.old && l.by == who).count() < ASKED && l.iter().filter(|l| l.open && l.to == h.0 && now.wrapping_sub(l.since) < MINUTE).count() < ASKED);
                let Some((to, window)) = has else { self.tell(who, event(31, 0, W::default().w(t).w(id).w(name).w(target).w(0))); return Ok(()) };
                let mut names = vec![(if prop == 0 { target } else { prop }, true)];
                // Several things at once: the property lists pairs of what and where. Only what the program itself wrote there counts.
                if self.atom(b"MULTIPLE") == target && let Some(p) = self.props(who, id, prop)?.get(&prop).filter(|p| p.by == who) { names.extend(p.data.chunks_exact(8).take(64).map(|b| (u32::from_le_bytes([b[4], b[5], b[6], b[7]]), true)).filter(|n| n.0 != 0)); }
                if to != who {
                    // The names stay for whoever was asked, also when the one that asks ends.
                    for n in names.iter().map(|n| n.0).chain([name, target]) { let _ = self.known(to, n); }
                    let l = &mut self.input.lent;
                    // Of those that are done the last few are enough, however often a program asks.
                    if l.iter().filter(|l| l.by == who && !l.old && !l.open).count() >= OPEN && let Some(l) = l.iter_mut().find(|l| l.by == who && !l.old && !l.open) { (l.old, l.since) = (true, now); }
                    let watch = l.iter().any(|l| l.to == to && l.window == id && l.watch);
                    l.push(Lent { by: who, to, window: id, what: (name, target), names, long: vec![], watch, open: true, old: false, since: now });
                }
                self.tell(to, event(30, 0, W::default().w(t).w(window).w(id).w(name).w(target).w(prop)));
                Ok(())
            }
            25 => {
                let (to, mask) = (r.u32()?, r.u32()?);
                let mut e: [u8; 32] = r.take(32)?.try_into().map_err(|_| (LENGTH, 0))?;
                // An answer, an error or a long event can't be made up: it would be read as longer than it is.
                if matches!(e[0] & 127, 0 | 1 | 35) { return Err((VALUE, e[0] as u32)); }
                e[0] |= 0x80;
                let to = match to { 0 => self.input.over, 1 => self.input.focus, w => w };
                // To the window manager, which is the desktop: it does what it does.
                if to == ROOT || to == 0 { return Ok(()); }
                let other = self.owner(to);
                if other != who {
                    // Another program only hears that what it asked for is there.
                    if e[0] & 127 == 31 && self.input.lent(who, to) {
                        let at = |i: usize| u32::from_le_bytes([e[i], e[i + 1], e[i + 2], e[i + 3]]);
                        let Some(i) = self.input.lent.iter().position(|l| l.open && l.to == who && l.window == to && l.what == (at(12), at(16))) else { return Ok(()) };
                        // What is there can be read now and not changed, unless it only says that a long text comes in pieces.
                        let l = &mut self.input.lent[i];
                        l.open = false;
                        for n in &mut l.names { n.1 = l.long.contains(&n.0); }
                        self.tell(other, e);
                        return Ok(());
                    }
                    return Err((WINDOW, to));
                }
                self.mine(who, to)?;
                if mask == 0 { self.tell(who, e); return Ok(()); }
                let mut id = to;
                while let Some(w) = self.window(id).filter(|_| id != ROOT) {
                    if w.mask & mask != 0 { self.tell(who, e); break; }
                    if d == 0 || w.stops & mask != 0 { break; }
                    id = w.parent;
                }
                Ok(())
            }
            26 | 31 => {
                let (window, mask) = (r.u32()?, if op == 26 { let m = r.u16()?; r.take(10)?; m as u32 } else { 0 });
                let status = self.take(who, op == 31, window, r.u32()?, Wants { mask, xi: false }, d != 0)?;
                self.answer(who, reply(status, W::default()))
            }
            27 | 32 => { let t = r.u32()?; self.let_go(who, op == 32, t); Ok(()) }
            28 | 33 => {
                let window = r.u32()?;
                let (mask, mods, detail) = if op == 28 { let m = r.u16()?; r.take(10)?; let b = r.u8()?; r.u8()?; (m as u32, r.u16()?, b) } else { let m = r.u16()?; (0, m, r.u8()?) };
                self.mine(who, window)?;
                if mods & !(ANY_MODS | 0xFF) != 0 { return Err((VALUE, mods as u32)); }
                self.wait_for(who, window, op == 33, detail, mods, Wants { mask, xi: false }, d != 0)
            }
            29 | 34 => {
                let (window, mods) = (r.u32()?, r.u16()?);
                self.mine(who, window)?;
                self.wait_no_more(who, window, op == 34, d, mods, false);
                Ok(())
            }
            30 => { let (_, time, mask) = (r.u32()?, when(r.u32()?), r.u16()?); if let Some(g) = self.client(who).and_then(|c| c.grab.as_mut()) && !later(time, now) && !later(g.time, time) && !g.wants.xi { g.wants.mask = mask as u32; } Ok(()) }
            // Nothing is ever held back, so there is nothing to let go.
            35 => { r.u32()?; if d > 7 { Err((VALUE, d as u32)) } else { Ok(()) } }
            36 | 37 => Ok(()),
            38 => {
                let id = r.u32()?;
                self.mine(who, id)?;
                let (child, at, o, state) = self.where_is(who, id);
                self.answer(who, reply(1, W::default().w(ROOT).w(child).h(at.0).h(at.1).h(at.0 - o.0).h(at.1 - o.1).h(state as i32)))
            }
            39 => { let id = r.u32()?; self.mine(who, id)?; self.answer(who, reply(0, W::default())) }
            41 => { self.say("a program would like to move the pointer, which it can't".into()); Ok(()) }
            42 => { let (id, t) = (r.u32()?, r.u32()?); if d > 2 { return Err((VALUE, d as u32)); } self.give(who, id, t, d) }
            43 => { let (f, b) = self.has(who); self.answer(who, reply(b, W::default().w(f))) }
            44 => { let k = self.client(who).map_or([0; 32], |c| c.down); self.answer(who, reply(0, W::default().b(&k))) }
            101 => {
                let (first, n) = (r.u8()?, r.u8()?);
                if first < 8 || first as usize + n as usize > 256 { return Err((VALUE, first as u32)); }
// Four for each key: Qt reads that many without looking.
                let layout = self.input.layout;
                self.answer(who, reply(4, (0..n).flat_map(|i| meaning(layout, first + i)).fold(W::default().zeros(24), |v, s| v.w(s))))
            }
            117 => self.answer(who, reply(5, W::default().zeros(24).b(&[1, 2, 3, 4, 5]))),
            _ => { let k = shift_keys(self.input.layout); self.answer(who, reply(2, W::default().zeros(24).b(k.as_flattened()))) }
        }
    }
}
