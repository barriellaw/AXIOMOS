//! Rooms that programs make for themselves (46): what users are called in one, and which rights a thread has there. Nothing here knows which program is
//! running, and nothing is imported from the kernel: `tests/rooms.rs` uses it on this computer.
//!
//! There is one user in AXIOM, 0. A user room gives that user another name, and rights over what belongs to the room. It keeps nothing safe by itself.
use alloc::{format, rc::Rc, string::String};
use core::{cell::Cell, sync::atomic::{AtomicU64, Ordering::Relaxed}};

/// The right to change a room, and to make others in it.
pub const ADMIN: u32 = 21;
const DEEPEST: u32 = 32;
/// What a user without a name in a room is called there.
pub const NOBODY: u32 = 65534;
/// The files of a room that can be written.
pub const USER: u8 = 0;
pub const GROUP: u8 = 1;
pub const GROUPS: u8 = 2;

/// Rooms have numbers, by which programs tell them apart. The outermost ones have those of Linux.
static NEXT: AtomicU64 = AtomicU64::new(4_026_532_000);
fn number() -> u64 { NEXT.fetch_add(1, Relaxed) }

pub struct Users {
    pub id: u64, pub up: Option<Rc<Users>>, depth: u32,
    /// What AXIOM's user and group are called here, once that is said.
    user: Cell<Option<u32>>, group: Cell<Option<u32>>,
    /// The call that sets groups was given up, for good.
    denied: Cell<bool>,
}
impl Users {
    pub fn outermost() -> Rc<Users> { Rc::new(Users { id: 4_026_531_837, up: None, depth: 0, user: Cell::new(Some(0)), group: Cell::new(Some(0)), denied: Cell::new(false) }) }
    /// A new one. Whoever has no name can't make any.
    pub fn within(up: &Rc<Users>) -> Result<Rc<Users>, i32> {
        if up.depth >= DEEPEST { return Err(28); }
        if up.user.get().is_none() || up.group.get().is_none() { return Err(1); }
        Ok(Rc::new(Users { id: number(), up: Some(up.clone()), depth: up.depth + 1, user: Cell::new(None), group: Cell::new(None), denied: Cell::new(up.denied.get()) }))
    }
    pub fn user(&self) -> u32 { self.user.get().unwrap_or(NOBODY) }
    pub fn group(&self) -> u32 { self.group.get().unwrap_or(NOBODY) }
    /// Whether somebody in here may take this number, as all calls that set one ask. Outside nothing is held to it before 50.
    pub fn takes(&self, group: bool, n: u32) -> bool { self.up.is_none() || (if group { &self.group } else { &self.user }).get() == Some(n) }
    /// Whether the call that sets groups does anything here.
    pub fn sets_groups(&self) -> bool { !self.denied.get() && self.group.get().is_some() }
    pub fn text(self: &Rc<Users>, which: u8, reader: &Rc<Users>) -> String {
        if which == GROUPS { return if self.denied.get() { "deny\n" } else { "allow\n" }.into(); }
        let name = |u: &Users| if which == USER { u.user.get() } else { u.group.get() };
        let Some(inside) = name(self) else { return String::new() };
        let Some(up) = &self.up else { return format!("{:>10} {:>10} {:>10}\n", 0, 0, u32::MAX) };
        let outside = name(if Rc::ptr_eq(self, reader) { up } else { reader }).unwrap_or(u32::MAX);
        format!("{inside:>10} {outside:>10} {:>10}\n", 1)
    }
    /// Both are asked, who opened the file and who writes: an open one may have been handed to a stronger program.
    pub fn write(self: &Rc<Users>, which: u8, opener: &Who, writer: &Who, at: u64, text: &[u8]) -> Result<(), i32> {
        let near = |w: &Who| Rc::ptr_eq(&w.users, self) || self.up.as_ref().is_some_and(|u| Rc::ptr_eq(&w.users, u));
        let may = [opener, writer].iter().all(|w| near(w) && w.may(self, ADMIN));
        if which == GROUPS {
            if at != 0 || text.len() >= 8 { return Err(22); }
            let deny = match text.trim_ascii_end() { b"deny" => true, b"allow" => false, _ => return Err(22) };
            if !may || if deny { self.group.get().is_some() && !self.denied.get() } else { self.denied.get() } { return Err(1); }
            self.denied.set(deny);
            return Ok(());
        }
        let Some(up) = self.up.as_ref().filter(|_| may) else { return Err(1) };
        if at != 0 || text.len() >= 4096 { return Err(22); }
        let (mine, theirs) = if which == USER { (&self.user, &up.user) } else { (&self.group, &up.group) };
        if mine.get().is_some() { return Err(1); }
        let (inside, outside) = line(text).ok_or(22)?;
        if which == GROUP && !self.denied.get() || theirs.get() != Some(outside) { return Err(1); }
        mine.set(Some(inside));
        Ok(())
    }
}
/// The one line of a map: a number in the room, one outside, and how many. More than one of each, and more lines, wait until somebody needs them.
pub fn line(text: &[u8]) -> Option<(u32, u32)> {
    let text = text.split(|b| *b == 0).next()?;
    let text = text.strip_suffix(b"\n").unwrap_or(text);
    if text.contains(&b'\n') { return None; }
    let mut words = text.split(|b| b.is_ascii_whitespace()).filter(|w| !w.is_empty());
    let mut next = || {
        let w = words.next()?;
        w.iter().try_fold(0u32, |n, b| if b.is_ascii_digit() { n.checked_mul(10)?.checked_add((b - b'0') as u32) } else { None }).filter(|n| *n != u32::MAX)
    };
    let found = (next()?, next()?, next()?);
    (found.2 == 1 && words.next().is_none()).then_some((found.0, found.1))
}

/// Which of the 41 rights a thread has, which of them it uses now, and which it would hand on.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Rights { pub has: u64, pub now: u64, pub heirs: u64 }
pub const ALL: u64 = (1 << 41) - 1;
impl Rights {
    pub const NONE: Rights = Rights { has: 0, now: 0, heirs: 0 };
    pub const ALL: Rights = Rights { has: ALL, now: ALL, heirs: 0 };
    /// What `capset` makes of them: they only become fewer.
    pub fn set(self, new: Rights) -> Result<Rights, i32> {
        let new = Rights { has: new.has & ALL, now: new.now & ALL, heirs: new.heirs & ALL };
        if new.has & !self.has != 0 || new.now & !new.has != 0 || new.heirs & !(self.heirs | self.has) != 0 { return Err(1); }
        Ok(new)
    }
    /// Those with which another program starts. Only user 0 of a room has any then; outside, nobody has before 50. `bound`: never more than before.
    pub fn started(self, users: &Users, bound: bool) -> Rights {
        let has = if users.up.is_none() || users.user.get() != Some(0) { 0 } else if bound { self.has } else { ALL };
        Rights { has, now: has, heirs: self.heirs }
    }
}
/// Somebody who asks for something, with the rights used at that moment.
#[derive(Clone)]
pub struct Who { pub users: Rc<Users>, pub now: u64 }
impl Who {
    /// Whether they have this right over what belongs to that room: in it by the right itself, and in the one round it because it is their user's.
    pub fn may(&self, over: &Rc<Users>, right: u32) -> bool {
        let mut room = over;
        loop {
            if Rc::ptr_eq(room, &self.users) { return self.now >> right & 1 != 0; }
            let Some(up) = &room.up else { return false };
            if Rc::ptr_eq(up, &self.users) { return true; }
            room = up;
        }
    }
}
