//! XInput 2, the extension that newer programs hear about the mouse and the keyboard through: what there is, who wants to
//! be told what, and how that looks as bytes. Who gets something is decided in `input`, for both kinds of event at once.
//! Written from "The X Input Extension", version 2.x. Version 2.2 is what is spoken, but there is no touch, and the wheel is buttons 4 and 5.
use crate::{input::{ANY_MODS, Wants}, proto::*, tree::*};

/// The one pointer and the one keyboard. As the number of a device, 0 stands for all and 1 for all main ones.
pub const POINTER: u16 = 2;
pub const KEYBOARD: u16 = 3;
/// The mouse that moves the pointer. Events say that they come from it, and what happens is told as the pointer's alone. Since version 2.1, Qt turns the
/// wheel only for a device of this kind.
pub const MOUSE: u16 = 4;
/// How many windows and devices a program may choose events for, and how many shift keys it may name at once.
const CHOICES: usize = 4096;
const SHIFTS: usize = 1024;
/// Every kind of event that can happen here: those of version 2.0. The later ones are for touch.
const KINDS: u32 = (1 << 18) - 1;

/// A place in 65536ths, as events have it.
fn fine(w: W, (x, y): (i32, i32)) -> W { w.w((x as u32) << 16).w((y as u32) << 16) }
/// The keys that shift: those held, those that wait, those that lock, and all. Then the same for the group of signs, a byte for each: the second
/// one while the key for the third level is held, for programs that don't use XKEYBOARD (`grouped`): GTK 4 goes by that then. For the others there is one group, and the third level is one of its.
fn shifts(w: W, (state, grouped): (u16, bool)) -> W { let (s, g) = (state as u32 & 0xFF, (grouped && state >> 7 & 1 == 1) as u8); w.w(s & !2).w(0).w(s & 2).w(s).b(&[g, 0, 0, g]) }
/// The buttons held, the first of them as bit 1.
fn held(w: W, state: u16) -> W { w.w((state as u32 >> 8 & 31) << 1) }
/// An event of any length. Its place among the answers is filled in when it is sent.
fn long(body: W) -> Vec<u8> { let mut v = reply(XI, body); v[0] = 35; v }
const NAMES: [&[u8]; 3] = [b"AXIOM pointer", b"AXIOM keyboard", b"AXIOM mouse"];
/// Which device it really came from.
fn source(d: i32) -> i32 { if d == POINTER as i32 { MOUSE as i32 } else { d } }
fn device(d: u16, most: u16) -> Res { if d <= most { Ok(()) } else { Err((DEVICE, d as u32)) } }
/// A mask of any length: the first 32 kinds are all there are.
fn mask(r: &mut R, n: u16) -> Res<u32> { let b = r.take(n as usize * 4)?; Ok(b.first_chunk().map_or(0, |b| u32::from_le_bytes(*b)) & KINDS) }

/// A key, a button or a move, as it is told to a window. `at` is on the screen and `o` is where the window begins.
#[allow(clippy::too_many_arguments)]
pub fn does(kind: u8, n: u8, now: u32, on: u32, child: u32, at: (i32, i32), o: (i32, i32), state: (u16, bool)) -> Vec<u8> {
    let d = if kind < 4 { KEYBOARD } else { POINTER } as i32;
    let w = W::default().h(kind as i32).h(d).w(now).w(n as u32).w(ROOT).w(on).w(child);
    long(held(shifts(fine(fine(w, at), (at.0.wrapping_sub(o.0), at.1.wrapping_sub(o.1))).h(1).h(0).h(source(d)).h(0).w(0), state), state.0))
}
/// The pointer or the keyboard comes or goes.
#[allow(clippy::too_many_arguments)]
pub fn comes(kind: u8, mode: u8, how: u8, now: u32, on: u32, at: (i32, i32), o: (i32, i32), focus: bool, state: (u16, bool)) -> Vec<u8> {
    let d = if kind > 8 { KEYBOARD } else { POINTER } as i32;
    let w = W::default().h(kind as i32).h(d).w(now).h(source(d)).u8(mode).u8(how).w(ROOT).w(on).w(0);
    long(held(shifts(fine(fine(w, at), (at.0.wrapping_sub(o.0), at.1.wrapping_sub(o.1))).u8(1).u8(focus as u8).h(1), state), state.0))
}
/// The same without a window: only that it happened, and how far the pointer went.
fn raw(kind: u8, n: u8, now: u32, by: Option<(i32, i32)>) -> Vec<u8> {
    let d = if kind < 4 { KEYBOARD } else { POINTER } as i32;
    let w = W::default().h(kind as i32 + 11).h(d).w(now).w(n as u32).h(source(d)).h(by.is_some() as i32).w(0).w(0);
    // Twice: as the pointer went, and as the mouse did.
    long(match by { Some((x, y)) => [x, y, x, y].iter().fold(w.w(3), |w, v| w.w(*v as u32).w(0)), None => w })
}

impl<D: Desktop> Server<D> {
    /// Whether a program takes the third level for a second group, as those do that don't know of XKEYBOARD.
    pub fn grouped(&mut self, who: u32) -> bool { self.client(who).is_some_and(|c| !c.keys_of.there) }
    /// The kinds of event a program chose for one of its windows, or for the root, from the pointer or the keyboard.
    pub fn chosen(&mut self, who: u32, id: u32, device: u16) -> u32 {
        let Some(c) = self.client(who).filter(|c| !c.chosen.is_empty()) else { return 0 };
        [0, 1, device].iter().filter_map(|d| c.chosen.get(&(id, *d))).fold(0, |a, m| a | m)
    }
    /// Tells a program about what happened in its own windows and nowhere else, if it asked at the root.
    pub fn raw(&mut self, who: u32, kind: u8, n: u8, by: Option<(i32, i32)>) {
        let now = self.now;
        if self.chosen(who, ROOT, if kind < 4 { KEYBOARD } else { POINTER }) >> (kind + 11) & 1 == 1 { let _ = self.answer(who, raw(kind, n, now, by)); }
    }
    fn describe(&mut self, who: u32, w: W, d: u16) -> W {
        // Which kind it is, and which one it goes with.
        let (name, kind, with) = match d { KEYBOARD => (NAMES[1], 2, POINTER), MOUSE => (NAMES[2], 3, POINTER), _ => (NAMES[0], 1, KEYBOARD) };
        let w = w.h(d as i32).h(kind).h(with as i32).h(if d == KEYBOARD { 1 } else { 3 }).h(name.len() as i32).u8(1).u8(0).b(name).pad();
        let d = d as i32;
        if d == KEYBOARD as i32 { return (8..=255).fold(w.h(0).h(2 + 248).h(d).h(248), |w, k| w.w(k)); }
        // Five buttons without names, then across and down.
        let (screen, at, buttons) = (self.screen, self.client(who).map_or((0, 0), |c| c.pointer), self.held_by(who));
        let w = held(w.h(1).h(8).h(d).h(5), buttons).zeros(20);
        [(0, screen.0, at.0), (1, screen.1, at.1)].iter().fold(w, |w, (n, size, at)| w.h(2).h(11).h(d).h(*n).w(0).w(0).w(0).w(*size as u32 - 1).w(0).w(*at as u32).w(0).w(0).u8(1).pad())
    }
    pub fn xinput(&mut self, who: u32, op: u8, r: &mut R) -> Res {
        match op {
            // The first version's questions: which version there is, and which devices. Brave ends when there are none. What they can do is said by 48.
            1 => self.answer(who, reply(1, W::default().h(2).h(0).u8(1))),
            2 => self.answer(who, reply(2, [(POINTER, 0), (KEYBOARD, 1)].iter().fold(W::default().u8(2).zeros(23), |w, (d, kind)| w.w(0).u8(*d as u8).u8(0).u8(*kind).u8(0)).u8(13).b(NAMES[0]).u8(14).b(NAMES[1]).pad())),
            40 => { let (id, d) = (r.u32()?, r.u16()?); if d != POINTER { return Err((DEVICE, d as u32)); } self.mine(who, id)?; let ((child, at, o, state), g) = (self.where_is(who, id), self.grouped(who)); self.answer(who, reply(0, held(shifts(fine(fine(W::default().w(ROOT).w(child), at), (at.0.wrapping_sub(o.0), at.1.wrapping_sub(o.1))).u8(1).u8(0).h(1), (state, g)), state))) }
            41 => { self.say("a program would like to move the pointer, which it can't".into()); Ok(()) }
            // Pointers of another shape don't show, nothing is ever held back, and there is nothing to delete.
            42 | 53 | 58 => Ok(()),
            // There is one pointer and one keyboard, with nothing to set.
            43 | 57 => Err((ACCESS, 0)),
            44 => { let (_, d) = (r.u32()?, r.u16()?); if d == POINTER { Ok(()) } else { Err((DEVICE, d as u32)) } }
            45 => self.answer(who, reply(0, W::default().u8(1).u8(0).h(POINTER as i32))),
            46 => {
                let (id, n) = (r.u32()?, r.u16()?);
                r.u16()?;
                self.mine(who, id)?;
                // All of it is right, or none of it counts.
                let mut new = vec![];
                for _ in 0..n { let (d, n) = (r.u16()?, r.u16()?); let m = mask(r, n)?; device(d, MOUSE)?; new.push((d, m)); }
                self.costs(new.len() as u64);
                let c = self.client(who).ok_or((WINDOW, id))?;
                for (d, m) in new {
                    if m == 0 { c.chosen.remove(&(id, d)); continue; }
                    if c.chosen.len() >= CHOICES && !c.chosen.contains_key(&(id, d)) { return Err((ALLOC, id)); }
                    c.chosen.insert((id, d), m);
                }
                Ok(())
            }
            47 => { let (a, b) = (r.u16()?, r.u16()?); if a < 2 { return Err((VALUE, a as u32)); } self.answer(who, reply(0, W::default().h(2).h(if a == 2 { b.min(2) } else { 2 } as i32))) }
            48 => {
                let d = r.u16()?;
                device(d, MOUSE)?;
                let list: &[u16] = match d { 0 => &[POINTER, KEYBOARD, MOUSE], 1 => &[POINTER, KEYBOARD], _ => &[d] };
                let mut w = W::default().h(list.len() as i32).zeros(22);
                for d in list { w = self.describe(who, w, *d); }
                self.answer(who, reply(0, w))
            }
            49 => { let (id, t, d) = (r.u32()?, r.u32()?, r.u16()?); if d != KEYBOARD { return Err((DEVICE, d as u32)); } self.give(who, id, t, 2) }
            50 => { let d = r.u16()?; if d != KEYBOARD { return Err((DEVICE, d as u32)); } let f = self.has(who).0; self.answer(who, reply(0, W::default().w(f))) }
            51 => {
                let (id, t, _, d) = (r.u32()?, r.u32()?, r.u32()?, r.u16()?);
                let (_, _, own, _, n) = (r.u8()?, r.u8()?, r.u8()?, r.u8()?, r.u16()?);
                let m = mask(r, n)?;
                if !matches!(d, POINTER | KEYBOARD) { return Err((DEVICE, d as u32)); }
                let status = self.take(who, d == KEYBOARD, id, t, Wants { mask: m, xi: true }, own != 0)?;
                self.answer(who, reply(0, W::default().u8(status)))
            }
            52 => { let (t, d) = (r.u32()?, r.u16()?); if !matches!(d, POINTER | KEYBOARD) { return Err((DEVICE, d as u32)); } self.let_go(who, d == KEYBOARD, t); Ok(()) }
            54 | 55 => {
                if op == 54 { r.u32()?; }
                let id = r.u32()?;
                if op == 54 { r.u32()?; }
                let (n, d, mods) = (r.u32()?, r.u16()?, r.u16()? as usize);
                let long = if op == 54 { r.u16()? } else { 0 };
                let kind = r.u8()?;
                let own = if op == 54 { let (_, _, own, _) = (r.u8()?, r.u8()?, r.u8()?, r.u16()?); own != 0 } else { r.take(3)?; false };
                let m = mask(r, long)?;
                let list = r.take(mods * 4)?;
                device(d, KEYBOARD)?;
                self.mine(who, id)?;
                if kind > 4 { return Err((VALUE, kind as u32)); }
                let n = u8::try_from(n).map_err(|_| (VALUE, n))?;
                if mods > SHIFTS { return Err((ALLOC, id)); }
                // One that begins when a window is entered, gets the keyboard or is touched is taken and never begins.
                if kind < 2 {
                    for b in list.chunks_exact(4) {
                        // The top bit stands for any.
                        let v = u32::from_le_bytes([b[0], b[1], b[2], b[3]]);
                        let mods = if v >> 31 == 1 { ANY_MODS } else if v < 256 { v as u16 } else { return Err((VALUE, v)) };
                        if op == 54 { self.wait_for(who, id, kind == 1, n, mods, Wants { mask: m, xi: true }, own)?; } else { self.wait_no_more(who, id, kind == 1, n, mods, true); }
                    }
                }
                // None that couldn't be had.
                if op == 54 { self.answer(who, reply(0, W::default())) } else { Ok(()) }
            }
            56 | 59 => { device(r.u16()?, MOUSE)?; self.answer(who, reply(0, W::default())) }
            60 => {
                let id = r.u32()?;
                self.mine(who, id)?;
                let c = self.client(who).ok_or((WINDOW, id))?;
                let list: Vec<(u16, u32)> = c.chosen.range((id, 0)..=(id, u16::MAX)).map(|(k, m)| (k.1, *m)).collect();
                self.answer(who, reply(0, list.iter().fold(W::default().h(list.len() as i32).zeros(22), |w, (d, m)| w.h(*d as i32).h(1).w(*m))))
            }
            _ => { self.say(format!("request {op} of XInput isn't there yet")); Err((REQUEST, 0)) }
        }
    }
}
