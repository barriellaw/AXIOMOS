//! One clipboard for X11 programs and everybody else, and XFIXES, which says when it changes. AXIOM's clipboard is one text and a count. X11 only knows
//! who *has* something, and asks them. So the server asks whoever copies, at once, and answers for everybody who isn't an X11 program. Written from the
//! "Inter-Client Communication Conventions Manual" and "The XFIXES Extension", version 2.0. Nothing here ever says what was copied.
use std::collections::BTreeMap;
use crate::{input::later, proto::*, tree::*};

/// The longest text that AXIOM's clipboard takes.
const MOST: usize = 1 << 20;
/// In milliseconds: for how long a program that was asked may say nothing, how long it may take in all, and how close together
/// "I have nothing any more" and the end of a window have to be to belong together.
const PATIENCE: u32 = 5000;
const ALTOGETHER: u32 = 30_000;
const GRACE: u32 = 1000;
/// How many pairs of window and selection a program may listen for.
const LISTENS: usize = 32;
/// A program with more unread than this isn't told more for now.
pub const BEHIND: usize = 1 << 20;
/// How a program says that something is a password.
const SECRET: &[u8] = b"x-kde-passwordManagerHint";
const MIME: &[u8] = b"text/plain;charset=utf-8";

/// What a program that copied was asked for, and what it has written so far. `late`: it isn't waited for any more. `again`: it has copied once more since.
/// `list`: whether it said which forms it has. `over`: what comes is thrown away. `window` and `time` are those of the question. `twice`: it copied again before it
/// said anything, so it may take the question for an old one. `before`: when it was asked questions that count no more.
struct Ask { window: u32, time: u32, twice: bool, before: Vec<u32>, target: u32, name: u32, start: u32, heard: u32, late: bool, again: bool, list: bool, secret: bool, pieces: bool, over: bool, kind: u32, format: u8, text: Vec<u8> }
impl Ask {
    /// It is still waited for, or will be asked again.
    fn open(&self) -> bool { !self.late || self.again }
    /// When something has to be done about it, if it stays silent.
    fn due(&self, now: u32) -> Option<u32> {
        let left = |t: u32, most: u32| (most + 1).saturating_sub(now.wrapping_sub(t));
        if !self.late { Some(left(self.heard, PATIENCE).min(left(self.start, ALTOGETHER))) } else if self.again { Some(left(self.heard, PATIENCE)) } else { None }
    }
}
/// What a program wants to hear about a selection, as bits, and what it hasn't been told yet.
struct Listens { mask: u32, missed: Option<u8> }
/// `count` and `there`: AXIOM's clipboard as it was last seen, `since` when.
#[derive(Default)]
pub struct Copied {
    count: u64, there: bool, since: u32, asks: BTreeMap<u32, Ask>, /** Who said that it has nothing any more, and when. */ gave_up: Option<(u32, u32)>, /** The text is a password of this program. */ secret: Option<u32>,
    /// By program, window and selection.
    listens: BTreeMap<(u32, u32, u32), Listens>, /** Somebody hasn't been told something. */ behind: bool,
}

impl<D: Desktop> Server<D> {
    /// Looks whether somebody else has copied, and whether time is up. It comes before everything else, or a program would paste its own old text.
    pub fn check(&mut self) {
        let (count, n) = self.desk.copied();
        if count != self.clip.count {
            self.clip.gave_up = None;
            let clip = self.atom(b"CLIPBOARD");
            if let Some(s) = self.input.selections.remove(&clip) {
                if !later(self.now, s.time) || !later(self.clip.since, s.time) { self.clip.since = s.time; }
                self.tell(s.who, event(29, 0, W::default().w(self.now).w(s.window).w(clip)));
            }
            self.changed_to(count, n > 0);
        }
        let due: Vec<u32> = self.clip.asks.iter().filter(|(_, a)| a.due(self.now) == Some(0)).map(|(w, _)| *w).collect();
        for who in due { self.too_late(who); }
        if self.clip.gave_up.is_some_and(|g| self.now.wrapping_sub(g.1) > GRACE) { self.clip.gave_up = None; self.share(""); }
        if self.clip.behind { self.catch_up(); }
        self.input.tidy(self.now);
    }
    /// In how many milliseconds `check` has something to do although nothing happens.
    pub fn next(&mut self) -> Option<u64> {
        let now = self.now;
        if self.clip.behind && self.clip.listens.iter().any(|(k, l)| l.missed.is_some() && self.clients.get(k.0 as usize).is_some_and(|c| c.as_ref().is_some_and(|c| c.out.len() < BEHIND))) { return Some(0); }
        let up = self.clip.gave_up.map(|g| (GRACE + 1).saturating_sub(now.wrapping_sub(g.1)));
        self.clip.asks.values().filter_map(|a| a.due(now)).chain(up).min().map(|t| t as u64)
    }
    /// AXIOM's clipboard is another one now. The time always grows: Qt believes only what is later than what it knows.
    fn changed_to(&mut self, count: u64, there: bool) {
        let since = if later(self.now, self.clip.since) { self.now } else { self.clip.since.wrapping_add(1).max(1) };
        (self.clip.count, self.clip.there, self.clip.since, self.clip.secret) = (count, there, since, None);
        for name in [self.atom(b"CLIPBOARD"), PRIMARY] { if !self.input.selections.contains_key(&name) { self.announce(name, 0); } }
    }
    /// Puts a text on AXIOM's clipboard, but never over something newer. Without room for it there is nothing: what was there before isn't what was copied.
    fn share(&mut self, text: &str) {
        if self.desk.copied().0 != self.clip.count { return self.check(); }
        if text.is_empty() && !self.clip.there { return; }
        self.costs(text.len() as u64 / 16);
        if let Some(count) = self.desk.copy(text) { return self.changed_to(count, !text.is_empty()); }
        if let Some(count) = self.desk.copy("") { self.changed_to(count, false); }
    }
    /// The window that has a selection, or 0. The server has what no program has, if there is a text.
    pub fn holder(&mut self, name: u32) -> u32 { if self.serves(name) { COPIER } else { self.input.selections.get(&name).map_or(0, |s| s.window) } }
    pub fn serves(&mut self, name: u32) -> bool { self.clip.there && (name == PRIMARY || name == self.atom(b"CLIPBOARD")) && !self.input.selections.contains_key(&name) }
    /// Whether this program is the one that copied last.
    fn copied_last(&mut self, who: u32) -> bool { let clip = self.atom(b"CLIPBOARD"); self.input.selections.get(&clip).is_some_and(|s| s.who == who) }

    // ---- from a program to AXIOM ----
    /// A program says that it has something, or with 0 as its window that it has nothing any more.
    pub fn took(&mut self, who: u32, name: u32, window: u32) {
        self.announce(name, 0);
        if name != self.atom(b"CLIPBOARD") { return; }
        if window != 0 {
            self.clip.gave_up = None;
            let now = self.now;
            match self.clip.asks.get_mut(&who) {
                // It hasn't said anything yet, so it will answer with what it has now.
                Some(a) if !a.late && a.heard == a.start && !a.again && !a.list && a.kind == 0 && a.window == window => a.twice = true,
                Some(a) if a.heard == a.start && a.window != window => self.ask_for(who),
                Some(a) if !a.late || now.wrapping_sub(a.heard) <= PATIENCE => a.again = true,
                _ => self.ask_for(who),
            }
            return;
        }
        if self.clip.secret == Some(who) || self.clip.asks.get(&who).is_some_and(|a| a.open()) { self.share(""); return; }
        // It may say so only because a window closes or because it ends.
        let now = self.now;
        if !self.client(who).is_some_and(|c| c.closed.is_some_and(|t| now.wrapping_sub(t) <= GRACE)) { self.clip.gave_up = Some((who, now)); }
    }
    /// A window with a frame has closed.
    pub fn closed(&mut self, who: u32) {
        let now = self.now;
        if let Some(c) = self.client(who) { c.closed = Some(now); }
        if self.clip.gave_up.is_some_and(|g| g.0 == who) { self.clip.gave_up = None; }
    }
    /// Asks a program for what it has just copied.
    fn ask_for(&mut self, who: u32) {
        let mut before = self.clip.asks.remove(&who).map_or(vec![], |mut a| { a.before.push(a.time); a.before });
        if before.len() > 8 { before.remove(0); }
        if !self.client(who).is_some_and(|c| c.out.len() < BEHIND) { return self.share(""); }
        let (target, name) = (self.atom(b"TARGETS"), self.atom(format!("_AXIOM_COPY{who}").as_bytes()));
        self.clip.asks.insert(who, Ask { window: 0, time: 0, twice: false, before, target, name, start: self.now, heard: self.now, late: false, again: false, list: false, secret: false, pieces: false, over: false, kind: 0, format: 8, text: vec![] });
        self.question(who, target);
    }
    fn question(&mut self, who: u32, target: u32) {
        let clip = self.atom(b"CLIPBOARD");
        let (Some(s), Some(a)) = (self.input.selections.get(&clip).copied(), self.clip.asks.get_mut(&who)) else { return };
        (a.window, a.time, a.target, a.kind, a.pieces, a.over, a.text) = (s.window, self.now, target, 0, false, false, vec![]);
        let e = event(30, 0, W::default().w(self.now).w(s.window).w(COPIER).w(clip).w(target).w(a.name));
        if let Some(c) = self.client(who) { c.copies.get_or_insert(false); }
        self.tell(who, e);
    }
    /// It has said nothing for too long. What it still says counts, if nobody copies until then.
    fn too_late(&mut self, who: u32) {
        let last = self.copied_last(who);
        let Some(a) = self.clip.asks.get_mut(&who) else { return };
        let (first, again) = (!std::mem::replace(&mut a.late, true), a.again && self.now.wrapping_sub(a.heard) > PATIENCE);
        if first && last { self.share(""); }
        if again { if last { self.ask_for(who); } else if let Some(a) = self.clip.asks.get_mut(&who) { a.again = false; } }
    }
    /// The program's text is all there, or can't be had.
    fn finish(&mut self, who: u32, text: Option<String>) {
        let Some(a) = self.clip.asks.remove(&who) else { return };
        if !self.copied_last(who) { return; }
        self.share(text.as_deref().unwrap_or(""));
        if a.secret && self.clip.there && self.copied_last(who) { self.clip.secret = Some(who); }
        if a.again && self.copied_last(who) { self.ask_for(who); }
    }
    /// A program has written into the server's window. Nothing that is wrong with it is an error: that would end most programs.
    fn wrote(&mut self, who: u32, name: u32, kind: u32, format: u8, how: u8, data: &[u8]) {
        let (last, now) = (self.copied_last(who), self.now);
        // Everything makes room for what is put before it.
        let moved = if how == 1 { self.clip.asks.get(&who).map_or(0, |a| a.text.len()) } else { 0 };
        self.costs((data.len() + moved) as u64 / 16);
        let Some(a) = self.clip.asks.get_mut(&who).filter(|a| a.name == name) else { return };
        a.heard = now;
        if a.pieces && data.is_empty() {
            let (text, all, kind) = (std::mem::take(&mut a.text), !a.over, a.kind);
            self.taken(who, name);
            let text = if all { self.read(kind, &text) } else { None };
            return self.finish(who, text);
        }
        if !a.pieces && how == 0 { (a.over, a.kind) = (false, 0); a.text.clear(); }
        if a.kind != 0 && (a.kind, a.format) != (kind, format) || a.pieces && format != 8 { a.over = true; }
        (a.kind, a.format) = (kind, format);
        if a.over || !last || a.text.len() + data.len() > MOST || a.text.try_reserve(data.len()).is_err() { (a.over, a.text) = (true, vec![]); }
        else if how == 1 && !a.pieces { a.text.splice(0..0, data.iter().copied()); } else { a.text.extend_from_slice(data); }
        if a.pieces { self.taken(who, name); }
    }
    /// Tells a program that what it wrote has been read, so that it goes on.
    fn taken(&mut self, who: u32, name: u32) {
        let e = event(28, 0, W::default().w(COPIER).w(name).w(self.now).u8(1));
        if self.client(who).is_some_and(|c| c.copies == Some(true)) { self.tell(who, e); }
    }
    /// A program says that its answer is there, or with 0 for `prop` that there is none.
    fn answered(&mut self, who: u32, time: u32, target: u32, prop: u32) {
        let (utf8, mime, incr, targets) = (self.atom(b"UTF8_STRING"), self.atom(MIME), self.atom(b"INCR"), self.atom(b"TARGETS"));
        let (last, now) = (self.copied_last(who), self.now);
        let Some(a) = self.clip.asks.get_mut(&who).filter(|a| a.target == target && !a.pieces) else { return };
        if time != a.time && let Some(i) = a.before.iter().position(|t| *t == time) { a.before.remove(i); (a.kind, a.text) = (0, vec![]); return; }
        a.heard = now;
        let there = prop != 0 && a.kind != 0;
        if there && a.kind == incr {
            (a.pieces, a.over, a.kind, a.text) = (true, false, 0, vec![]);
            let name = a.name;
            return self.taken(who, name);
        }
        let (kind, format, text, over) = (a.kind, a.format, std::mem::take(&mut a.text), a.over);
        if !last { return self.finish(who, None); }
        if target == targets {
            if !there && std::mem::take(&mut a.twice) { return self.question(who, targets); }
            if !(there && !over && format == 32 && (kind == ATOM_ATOM || kind == targets)) { return self.question(who, utf8); }
            let forms: Vec<u32> = text.chunks_exact(4).map(|b| u32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
            let secret = forms.contains(&self.atom(SECRET));
            if let Some(a) = self.clip.asks.get_mut(&who) { (a.list, a.secret) = (true, secret); }
            return match [utf8, mime, STRING].into_iter().find(|f| forms.contains(f)) { Some(f) => self.question(who, f), None => self.finish(who, None) };
        }
        if !there && target == utf8 && !a.list { return self.question(who, STRING); }
        let text = if there && !over && format == 8 { self.read(kind, &text) } else { None };
        self.finish(who, text);
    }
    /// A text as AXIOM has it. Its type decides what the bytes mean, whatever was asked for.
    fn read(&mut self, kind: u32, b: &[u8]) -> Option<String> {
        self.costs(b.len() as u64 / 16);
        let b = &b[..b.iter().rposition(|b| *b != 0).map_or(0, |i| i + 1)];
        let t = if kind == self.atom(b"UTF8_STRING") || kind == self.atom(MIME) { String::from_utf8(b.to_vec()).ok()? } else if kind == STRING { b.iter().map(|b| *b as char).collect() } else { return None };
        Some(t.replace("\r\n", "\n")).filter(|t| t.len() <= MOST)
    }
    /// A program has ended (2), or a window of it has gone (1), and with it these selections. Its text stays: the server has it from now on.
    pub fn left(&mut self, who: u32, names: Vec<u32>, how: u8) {
        let clip = names.contains(&self.atom(b"CLIPBOARD"));
        if clip && self.clip.asks.get(&who).is_some_and(|a| a.open()) || (clip || how == 2) && self.clip.secret == Some(who) { self.share(""); }
        if how == 2 {
            self.clip.asks.remove(&who);
            self.clip.listens.retain(|k, _| k.0 != who);
            if self.clip.gave_up.is_some_and(|g| g.0 == who) { self.clip.gave_up = None; }
        }
        for n in names { self.announce(n, how); }
    }
    pub fn deaf(&mut self, window: u32) { self.clip.listens.retain(|k, _| k.1 != window); }

    // ---- windows of others ----
    /// Requests about the server's own window, and about windows of programs that asked for something and are gone or have asked for much since. A program that was
    /// asked can't know, and most end at any error. None: this isn't about such a window.
    pub fn for_others(&mut self, who: u32, op: u8, d: u8, mut r: R) -> Option<Res> {
        if !matches!(op, 2 | 3 | 14 | 15 | 18..=21 | 25) { return None; }
        let id = R(r.0).u32().ok()?;
        if id == ROOT || self.owner(id) == who { return None; }
        let mine = id == COPIER && self.client(who).is_some_and(|c| c.copies.is_some());
        let (lent, name) = (self.input.lent(who, id), R(r.0.get(4..)?).u32().unwrap_or(0));
        let old = !mine && if matches!(op, 18..=20) { !self.input.lent_name(who, id, name) && self.input.old_name(who, id, name) } else { !lent && self.input.old(who, id) };
        if !mine && !old && !(lent && matches!(op, 14 | 15)) { return None; }
        let r = &mut r;
        let mut run = || -> Res<bool> {
            match op {
                2 => { let mask = { r.u32()?; r.u32()? }; for (bit, v) in values(r, mask)? { if mine && bit == 11 && let Some(c) = self.client(who) { c.copies = Some(v & ON_PROPERTY != 0); } } }
                3 => self.answer(who, reply(0, W::default().w(VISUAL).h(1).b(&[0, 1]).w(!0).w(0).b(&[0, 1, 0, 0]).w(COLOURS).w(0).w(0).h(0).h(0)))?,
                14 => { let (w, h) = self.window(id).map_or((1, 1), |w| (w.w, w.h)); self.answer(who, reply(24, W::default().w(ROOT).h(0).h(0).h(w).h(h).h(0)))? }
                15 => self.answer(who, reply(0, W::default().w(ROOT).w(ROOT).h(0).zeros(14)))?,
                18 => {
                    let (_, name, kind, format) = (r.u32()?, r.u32()?, r.u32()?, r.u8()?);
                    r.take(3)?;
                    let n = r.u32()? as usize;
                    if !matches!(format, 8 | 16 | 32) || d > 2 { return Err((VALUE, format as u32)); }
                    let data = r.take(n.saturating_mul(format as usize / 8))?;
                    if mine { self.wrote(who, name, kind, format, d, data); }
                }
                // Nobody can read what is written there.
                20 => self.answer(who, reply(0, W::default().w(0).w(0).w(0)))?,
                21 => self.answer(who, reply(0, W::default().zeros(24)))?,
                25 => {
                    let e = { r.take(8)?; r.take(32)? };
                    if e[0] & 127 != 31 { return Ok(false); }
                    let at = |i: usize| u32::from_le_bytes([e[i], e[i + 1], e[i + 2], e[i + 3]]);
                    if mine && at(12) == self.atom(b"CLIPBOARD") { self.answered(who, at(4), at(16), at(20)); }
                    if old { let now = self.now; self.input.answered(who, id, (at(12), at(16)), now); }
                }
                _ => {}
            }
            Ok(true)
        };
        match run() { Ok(true) => Some(Ok(())), Ok(false) => None, Err(e) => Some(Err(e)) }
    }

    // ---- from AXIOM to a program ----
    /// Answers for everybody who isn't an X11 program.
    pub fn serve(&mut self, who: u32, (id, name, target, prop, t): (u32, u32, u32, u32, u32)) {
        let to = if prop == 0 { target } else { prop };
        let mut text = None;
        let done = if target == self.atom(b"MULTIPLE") {
            let list = self.props(who, id, prop).ok().and_then(|p| p.get(&prop)).filter(|p| p.format == 32 && p.data.len() <= 64 * 8).map(|p| (p.kind, p.data.clone()));
            list.is_some_and(|(kind, mut l)| {
                // Pairs of what and where. What can't be had loses its where.
                for b in l.chunks_exact_mut(8) {
                    let [form, to] = [0, 4].map(|i| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]));
                    if to == 0 || self.known(who, to).is_err() || !self.write(who, id, form, to, &mut text) { b[4..].fill(0); }
                }
                self.change(who, id, prop, kind, 32, 0, &l).is_ok()
            })
        } else { self.write(who, id, target, to, &mut text) };
        self.tell(who, event(31, 0, W::default().w(t).w(id).w(name).w(target).w(if done { to } else { 0 })));
    }
    /// Writes the text in one of its forms into a program's own window. False: there is no such form, or no room.
    fn write(&mut self, who: u32, id: u32, form: u32, to: u32, text: &mut Option<String>) -> bool {
        let [targets, multiple, stamp, utf8, any, plain, mime] = [&b"TARGETS"[..], b"MULTIPLE", b"TIMESTAMP", b"UTF8_STRING", b"TEXT", b"text/plain", MIME].map(|n| self.atom(n));
        let words = |l: &[u32]| l.iter().flat_map(|w| w.to_le_bytes()).collect::<Vec<u8>>();
        if form == targets { return self.change(who, id, to, ATOM_ATOM, 32, 0, &words(&[targets, multiple, stamp, utf8, mime, any, STRING, plain])).is_ok(); }
        if form == stamp { let t = self.clip.since; return self.change(who, id, to, INTEGER, 32, 0, &words(&[t])).is_ok(); }
        if ![utf8, any, plain, mime, STRING].contains(&form) { return false; }
        if text.is_none() { *text = self.desk.text(); }
        let Some(t) = text else { return false };
        self.costs(t.len() as u64 / 16);
        if form == STRING { let l: Vec<u8> = t.chars().map(|c| u8::try_from(c).unwrap_or(b'?')).collect(); return self.change(who, id, to, STRING, 8, 0, &l).is_ok(); }
        self.change(who, id, to, if form == any { utf8 } else { form }, 8, 0, t.as_bytes()).is_ok()
    }

    // ---- XFIXES ----
    /// Tells those who listen who has a selection now. `how`: 0 it was taken or given up, 1 its window went, 2 its program.
    pub fn announce(&mut self, name: u32, how: u8) {
        self.costs(self.clip.listens.len() as u64);
        let mut any = false;
        for (k, l) in &mut self.clip.listens { if k.2 == name && l.mask >> how & 1 == 1 { l.missed = Some(how); any = true; } }
        if any { self.catch_up(); }
    }
    /// One that doesn't read what it is told hears only how things are once it has read, or somebody could fill its queue until it is let go.
    fn catch_up(&mut self) {
        self.clip.behind = false;
        let to: Vec<((u32, u32, u32), u8)> = self.clip.listens.iter().filter_map(|(k, l)| Some((*k, l.missed?))).collect();
        for (k, how) in to {
            if !self.client(k.0).is_some_and(|c| c.out.len() < BEHIND) { self.clip.behind = true; continue; }
            let (owner, since) = (self.holder(k.2), self.input.selections.get(&k.2).map_or(self.clip.since, |s| s.time));
            self.tell(k.0, event(FIXED, how, W::default().w(k.1).w(owner).w(k.2).w(self.now).w(since)));
            if let Some(l) = self.clip.listens.get_mut(&k) { l.missed = None; }
        }
    }
    pub fn fixes(&mut self, who: u32, op: u8, r: &mut R) -> Res {
        match op {
            0 => { let v = (r.u32()?, r.u32()?).min((2, 0)); self.answer(who, reply(0, W::default().w(v.0).w(v.1))) }
            2 => {
                let (id, name, mask) = (r.u32()?, r.u32()?, r.u32()?);
                self.mine(who, id)?;
                self.known(who, name)?;
                if mask > 7 { return Err((VALUE, mask)); }
                let (l, k) = (&mut self.clip.listens, (who, id, name));
                if mask == 0 { l.remove(&k); return Ok(()); }
                if !l.contains_key(&k) && l.range((who, 0, 0)..=(who, !0, !0)).count() >= LISTENS { return Err((ALLOC, id)); }
                l.insert(k, Listens { mask, missed: None });
                Ok(())
            }
            // The pointer's picture, without and with a name: one point that can be seen through.
            4 | 25 => { let (x, y) = self.client(who).map_or((0, 0), |c| c.pointer); self.answer(who, reply(0, W::default().h(x).h(y).h(1).h(1).h(0).h(0).w(1).zeros(8).w(0))) }
            19 | 24 => self.answer(who, reply(0, W::default().zeros(24))),
            // Regions, names of pointers and what outlives its program: nothing here shows any of it.
            1 | 3 | 5..=18 | 20..=23 | 26 | 27 => Ok(()),
            _ => { self.say(format!("request {op} of XFIXES isn't there yet")); Err((REQUEST, 0)) }
        }
    }
}
