//! XKEYBOARD, the extension that newer programs learn the keyboard through: which sign is on which level of a key, which key shifts, and what is
//! held. All of it comes from the table that the core requests go by (`input::meaning`), or one key would type two letters. Nothing can be changed.
//! Written from "The X Keyboard Extension: Protocol Specification", version 1.0.
use crate::{input::{meaning, shift_keys}, keys, proto::*, tree::*, xi::KEYBOARD};

const FIRST: u8 = 8;
const KEYS: usize = 248;
const SHIFT: u8 = 1;
const LOCK: u8 = 2;
const THIRD: u8 = 0x80;
/// Names for shift keys, and the bits behind them. Nothing here is a Num Lock, but the fourth kind of key has to be there and speaks of it.
const NAMED: [(&[u8], u8); 3] = [(b"NumLock", 0), (b"Alt", 8), (b"LevelThree", THIRD)];
const ALT: u16 = 2;
const LEVEL_THREE: u16 = 4;
/// A kind of key: its name, the shift keys it goes by, how many levels it has, and which shift keys lead to which of them (from 0).
/// Libraries know the first four by their place. A shift key that a kind goes by and that leads nowhere has no effect: where Lock isn't
/// named at all, they make a capital of the letter themselves, and `2é` on a French keyboard has none here.
struct Kind { name: &'static [u8], by: u8, levels: u8, to: &'static [(u8, u8)] }
const fn kind(name: &'static [u8], by: u8, levels: u8, to: &'static [(u8, u8)]) -> Kind { Kind { name, by, levels, to } }
const S: u8 = SHIFT;
const L: u8 = LOCK;
const T: u8 = THIRD;
const KINDS: [Kind; 9] = [
    kind(b"ONE_LEVEL", 0, 1, &[]),
    kind(b"TWO_LEVEL", S, 2, &[(S, 1)]),
    kind(b"ALPHABETIC", S | L, 2, &[(S, 1), (L, 1)]),
    kind(b"KEYPAD", S, 2, &[(S, 1)]),
    kind(b"TWO_LEVEL_WITHOUT_LOCK", S | L, 2, &[(S, 1), (S | L, 1)]),
    kind(b"FOUR_LEVEL", S | L | T, 4, &[(S, 1), (S | L, 1), (T, 2), (T | L, 2), (T | S, 3), (T | S | L, 3)]),
    kind(b"FOUR_LEVEL_SEMIALPHABETIC", S | L | T, 4, &[(S, 1), (L, 1), (T, 2), (T | L, 2), (T | S, 3), (T | S | L, 3)]),
    kind(b"FOUR_LEVEL_LOCK_ABOVE", S | L | T, 4, &[(S, 1), (S | L, 1), (T, 2), (T | L, 3), (T | S, 3), (T | S | L, 2)]),
    kind(b"FOUR_LEVEL_ALPHABETIC", S | L | T, 4, &[(S, 1), (L, 1), (T, 2), (T | L, 3), (T | S, 3), (T | S | L, 2)]),
];
/// The one lamp, and when it is lit: while Lock is locked.
const LAMP: &[u8] = b"Caps Lock";
const LIT: [u8; 8] = [0x80, 0, 0, 4, LOCK, LOCK, 0, 0];
const LEVELS: [&[u8]; 4] = [b"Base", b"Shift", b"AltGr", b"Shift AltGr"];
/// The names of keys that toolkits know them by, from key 9 on. An empty one: no such key here.
const CALLED: &str = "ESC AE01 AE02 AE03 AE04 AE05 AE06 AE07 AE08 AE09 AE10 AE11 AE12 BKSP TAB AD01 AD02 AD03 AD04 AD05 AD06 AD07 AD08 AD09 AD10 AD11 AD12 RTRN LCTL AC01 AC02 AC03 AC04 AC05 AC06 AC07 AC08 AC09 AC10 AC11 TLDE LFSH BKSL \
AB01 AB02 AB03 AB04 AB05 AB06 AB07 AB08 AB09 AB10 RTSH KPMU LALT SPCE CAPS FK01 FK02 FK03 FK04 FK05 FK06 FK07 FK08 FK09 FK10 NMLK SCLK KP7 KP8 KP9 KPSU KP4 KP5 KP6 KPAD KP1 KP2 KP3 KP0 KPDL - - LSGT FK11 FK12 - - - - - - - \
KPEN RCTL KPDV PRSC RALT - HOME UP PGUP LEFT RGHT END DOWN PGDN INS DELE - - - - - - - - - - - - - LWIN RWIN COMP";

/// What a program wants to hear, a bit for each detail: a new keyboard, a new map, the shift keys. `told`: the shift keys it knows of.
#[derive(Clone, Copy, Default)]
pub struct Keys { pub there: bool, new: u16, map: u16, state: u16, told: (u16, bool) }

/// A key's kind and its signs, of which there are as many as the kind has levels.
fn signs(layout: u8, code: u8) -> (usize, [u32; 4]) {
    let m = meaning(layout, code);
    if m[0] == 0xFF7E { return (0, [0xFE03, 0, 0, 0]); }
    if m[2..] == [0, 0] && (m[1] == m[0] || m[1] == 0) { return (0, m); }
    let (low, high) = keys::by_caps(layout, code.wrapping_sub(8));
    (match (m[2..] != [0, 0], low, high) {
        (false, true, _) => 2, (false, false, _) => if keys::has_capital(layout, code.wrapping_sub(8)) { 4 } else { 1 },
        (true, false, false) => 5, (true, true, false) => 6, (true, false, true) => 7, (true, true, true) => 8,
    }, m)
}
/// Shift keys as this extension has them: all, held, waiting, locked; then the groups, of which there is one.
fn held((mods, lock): (u16, bool)) -> [u8; 4] { let m = mods as u8; [m | (lock as u8) << 1, m, 0, (lock as u8) << 1] }
/// 0x100 stands for the keyboard, whichever it is.
fn device(d: u16) -> Res { if matches!(d, KEYBOARD | 0x100) { Ok(()) } else { Err((NO_KEYBOARD, 0xFF00_0000 | d as u32)) } }

impl<D: Desktop> Server<D> {
    /// A program that has the keyboard hears which shift keys are down, if it knows otherwise. `k` is the key that did it, or 0.
    pub fn tell_shifts(&mut self, who: u32, k: u8, down: bool) {
        let (now, is, buttons) = (self.now, self.input.shifts(), self.held_by(who) & 0xFF00);
        let Some(c) = self.client(who).filter(|c| c.keys_of.told != is) else { return };
        let (a, b) = (held(is), held(std::mem::replace(&mut c.keys_of.told, is)));
        // The parts that follow from the others are new when the first one is.
        let new = (0..4).fold(0, |n, i| n | ((a[i] != b[i]) as u16) << i) | if a[0] != b[0] { 0x1F00 } else { 0 };
        if c.keys_of.state & new == 0 { return; }
        let v = W::default().w(now).u8(KEYBOARD as u8).b(&a).u8(0).w(0).u8(0).b(&[a[0]; 5]).h(buttons as i32).h(new as i32).u8(k).u8(if k == 0 { 0 } else if down { 2 } else { 3 }).h(0);
        self.tell(who, event(KEYED, 2, v));
    }
    /// The keyboard is another one now: a program that asked hears it before it looks up a key.
    pub fn tell_keyboard(&mut self, who: u32) {
        let now = self.now;
        let Some(k) = self.client(who).map(|c| c.keys_of) else { return };
        let v = W::default().w(now).u8(KEYBOARD as u8);
        if k.new & 1 != 0 { self.tell(who, event(KEYED, 0, W(v.0.clone()).b(&[KEYBOARD as u8, 8, 255, 8, 255, 0, 0]).h(1))); }
        let n = KEYS as u8;
        if k.map & 0x87 != 0 { self.tell(who, event(KEYED, 1, v.u8(0).h(0x87).b(&[8, 255, 0, KINDS.len() as u8, 8, n, 0, 0, 0, 0, 0, 0, 8, n, 8, n]).h(0))); }
    }
    pub fn keyboard(&mut self, who: u32, op: u8, r: &mut R) -> Res {
        let layout = self.input.layout;
        if op == 0 {
            let yes = r.u16()? == 1;
            if let Some(c) = self.client(who) { c.keys_of.there |= yes; }
            return self.answer(who, reply(yes as u8, W::default().h(1).h(0)));
        }
        if matches!(op, 1 | 3..=21 | 23 | 24) { device(r.u16()?)?; }
        let v = W::default();
        let v = match op {
            1 => return self.choose_keys(who, r),
            3 => return Ok(()),
            // Taken without doing it, as the core's are: most programs end at any error.
            5 | 7 => { self.say("a program would like to press shift keys, or change how keys repeat, which it can't".into()); return Ok(()); }
            4 => {
                let b = self.held_by(who) & 0xFF00;
                let a = held(self.client(who).map_or((0, false), |c| c.keys_of.told));
                v.b(&a).zeros(6).b(&[a[0]; 5]).u8(0).h(b as i32)
            }
            6 => v.b(&[1, 1]).zeros(10).h(500).h(33).zeros(32).w(1).b(&[255; 32]),
            8 => self.key_map(layout, r)?,
            // One rule by which a sign does something, and what it does is nothing: the server sees to Caps Lock itself. libX11 fails without any.
            10 => {
                let (_, all, first, n) = (r.u8()?, r.u8()?, r.u16()?, r.u16()?);
                let one = all != 0 || first == 0 && n > 0;
                if all == 0 && first as u32 + n as u32 > 1 { return Err((VALUE, first as u32)); }
                let v = v.h(0).h(0).h(one as i32).h(1).zeros(16);
                if one { v.w(0xFFE5).b(&[0, 4, 0xFF, 0]).zeros(8) } else { v }
            }
            // There is no drawing of the keyboard.
            19 => v,
            12 => v.w(self.client(who).is_some_and(|c| c.keys_of.told.1) as u32),
            13 => {
                r.u16()?;
                let which = r.u32()?;
                (0..32).filter(|b| which >> b & 1 == 1).fold(v.w(which).w(1).u8(which.count_ones() as u8).zeros(15), |v, b| if b == 0 { v.b(&LIT).w(0) } else { v.zeros(12) })
            }
            15 => { r.take(6)?; let name = r.u32()?; let on = self.client(who).is_some_and(|c| c.keys_of.told.1); if name == self.atom(LAMP) { v.w(name).b(&[1, on as u8, 1, 0]).b(&LIT).w(0).b(&[1, 0, 0, 0]) } else { v.w(name) } }
            17 => { r.u16()?; let which = r.u32()?; self.key_names(layout, which) }
            21 => v.w(1).w(1),
            24 => { let name = b"AXIOM keyboard"; v.h(0).h(0).zeros(9).u8(1).h(0).h(0).h(0).w(0).h(name.len() as i32).b(name) }
            // Loading another keyboard: its answer has room for a no. Nothing was found, and nothing loaded.
            23 => { self.say("a program would like to load another keyboard, which it can't".into()); v.b(&[FIRST, 255, 0, 0]).h(0).h(0) }
            9 | 11 | 14 | 16 | 18 | 20 => { self.say("a program would like to change the keyboard, which it can't".into()); return Err((ACCESS, 0)); }
            _ => { self.say(format!("request {op} of XKEYBOARD isn't there yet")); return Err((REQUEST, 0)); }
        };
        self.answer(who, reply(KEYBOARD as u8, v))
    }
    /// What it wants to hear. Behind the masks come two numbers for each kind that is neither switched off nor on as a whole, as wide as the kind has details.
    fn choose_keys(&mut self, who: u32, r: &mut R) -> Res {
        let (which, clear, all, maps, map) = (r.u16()?, r.u16()?, r.u16()?, r.u16()?, r.u16()?);
        if (which | clear | all) >> 12 != 0 || (clear | all) & !which != 0 { return Err((MATCH, which as u32)); }
        let Some(mut k) = self.client(who).map(|c| c.keys_of) else { return Ok(()) };
        if which & 2 != 0 { k.map = k.map & !maps | map & maps; }
        for bit in (0..12).filter(|b| *b != 1 && which >> b & 1 == 1) {
            let (one, whole) = (1 << bit, !0u16);
            let (about, on) = if clear & one != 0 { (whole, 0) } else if all & one != 0 { (whole, whole) } else {
                match bit { 3..=5 => { r.u32()?; r.u32()?; (0, 0) } 7..=9 => { r.u8()?; r.u8()?; (0, 0) } _ => (r.u16()?, r.u16()?) }
            };
            match bit { 0 => k.new = k.new & !about | on & about, 2 => k.state = k.state & !about | on & about, _ => {} }
        }
        if let Some(c) = self.client(who) { c.keys_of = k; }
        Ok(())
    }
    /// Kinds, signs and shift keys: of each part all or some, and only those that were asked for.
    fn key_map(&self, layout: u8, r: &mut R) -> Res<W> {
        let (full, some) = (r.u16()?, r.u16()?);
        if (full | some) >> 8 != 0 { return Err((VALUE, (full | some) as u32)); }
        if full & some != 0 { return Err((MATCH, (full & some) as u32)); }
        let part = |bit: u16, first: usize, all: usize, r: &mut R| -> Res<(u8, u8)> {
            let (from, n) = (r.u8()?, r.u8()?);
            if full & bit != 0 { return Ok((first as u8, all as u8)); }
            if some & bit == 0 { return Ok((0, 0)); }
            if (from as usize) < first || from as usize + n as usize > first + all { return Err((VALUE, from as u32)); }
            Ok((from, n))
        };
        let kinds = part(1, 0, KINDS.len(), r)?;
        let of_keys = |bit: u16, r: &mut R| part(bit, FIRST as usize, KEYS, r);
        let (syms, acts, does) = (of_keys(2, r)?, of_keys(0x10, r)?, of_keys(0x20, r)?);
        let named = r.u16()?;
        let named = if full & 0x40 != 0 { 7 } else if some & 0x40 != 0 { named & 7 } else { 0 };
        let (own, mods, names) = (of_keys(8, r)?, of_keys(4, r)?, of_keys(0x80, r)?);
        let each = |(from, n): (u8, u8)| (0..n).map(move |i| from + i);
        let signs: Vec<_> = each(syms).map(|k| signs(layout, k)).map(|(k, s)| if s[0] == 0 { (0, s, 0) } else { (k, s, KINDS[k].levels) }).collect();
        let shifts = || shift_keys(layout).into_iter().enumerate().flat_map(|(b, k)| k.map(|k| (k, 1u8 << b))).filter(|k| k.0 != 0);
        let mut held: Vec<_> = shifts().filter(|k| each(mods).any(|m| m == k.0)).collect();
        held.sort_unstable();
        let mut alt: Vec<_> = shifts().filter_map(|(k, b)| match b { 8 => Some((k, ALT)), THIRD => Some((k, LEVEL_THREE)), _ => None }).filter(|k| each(names).any(|m| m == k.0)).collect();
        alt.sort_unstable();
        let v = W::default().h(0).b(&[FIRST, 255]).h((full | some) as i32).b(&[kinds.0, kinds.1, KINDS.len() as u8, syms.0]).h(signs.iter().map(|s| s.2 as i32).sum()).u8(syms.1);
        let v = v.u8(acts.0).h(0).u8(acts.1).b(&[does.0, does.1, 0, own.0, own.1, 0, mods.0, mods.1, held.len() as u8, names.0, names.1, alt.len() as u8, 0]).h(named as i32);
        let v = each(kinds).filter_map(|k| KINDS.get(k as usize)).fold(v, |v, k| {
            let third = |m: u8| if m & THIRD != 0 { LEVEL_THREE as i32 } else { 0 };
            let v = v.b(&[k.by, k.by & !THIRD]).h(third(k.by)).b(&[k.levels, k.to.len() as u8, 0, 0]);
            k.to.iter().fold(v, |v, (m, to)| v.b(&[1, *m, *to, m & !THIRD]).h(third(*m)).h(0))
        });
        let v = signs.iter().fold(v, |v, (k, s, n)| s[..*n as usize].iter().fold(v.b(&[*k as u8, 0, 0, 0, (*n != 0) as u8, *n]).h(*n as i32), |v, s| v.w(*s)));
        let v = v.zeros(acts.1 as usize).pad();
        let v = NAMED.iter().enumerate().filter(|(i, _)| named >> i & 1 == 1).fold(v, |v, (_, n)| v.u8(n.1)).pad();
        let v = held.iter().fold(v, |v, (k, m)| v.b(&[*k, *m])).pad();
        Ok(alt.iter().fold(v, |v, (k, m)| v.b(&[*k, 0]).h(*m as i32)))
    }
    fn key_names(&mut self, layout: u8, which: u32) -> W {
        let which = which & 0x3FFF;
        let has = |b: u32| which >> b & 1 == 1;
        let title = keys::TITLES.get(layout as usize).unwrap_or(&keys::TITLES[0]);
        let n = |b: u32, n: usize| if has(b) { n as u8 } else { 0 };
        let levels: usize = KINDS.iter().map(|k| k.levels as usize).sum();
        let v = W::default().w(which).b(&[FIRST, 255, KINDS.len() as u8, n(12, 1)]).h(if has(11) { 7 } else { 0 }).b(&[if has(9) { FIRST } else { 0 }, n(9, KEYS)]).w(has(8) as u32).b(&[0, 0]).h(if has(7) { levels as i32 } else { 0 }).w(0);
        let mut v = (0..6).filter(|b| has(*b)).fold(v, |v, b| v.w(self.atom([&b"evdev"[..], b"none", title.as_bytes(), title.as_bytes(), b"AXIOM", b"AXIOM"][b as usize])));
        if has(6) { for k in &KINDS { v = v.w(self.atom(k.name)); } }
        if has(7) {
            v = KINDS.iter().fold(v, |v, k| v.u8(k.levels)).pad();
            for k in &KINDS { for l in &LEVELS[..k.levels as usize] { v = v.w(self.atom(l)); } }
        }
        if has(8) { v = v.w(self.atom(LAMP)); }
        if has(11) { for n in NAMED { v = v.w(self.atom(n.0)); } }
        if has(12) { v = v.w(self.atom(title.as_bytes())); }
        if has(9) {
            let mut all = [[0; 4]; KEYS];
            for (to, name) in all[1..].iter_mut().zip(CALLED.split(' ')) { if name != "-" { for (t, c) in to.iter_mut().zip(name.bytes()) { *t = c; } } }
            v = v.b(all.as_flattened());
        }
        v
    }
}
