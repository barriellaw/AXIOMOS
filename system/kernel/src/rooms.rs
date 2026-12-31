//! Rooms that programs make for themselves (46): what users and programs are called in one, and which rights a thread has there. Nothing here knows which program is
//! running, and nothing is imported from the kernel: `tests/rooms.rs` uses it on this computer.
//!
//! There is one user in AXIOM, 0. A user room gives that user another name, and rights over what belongs to the room. It keeps nothing safe by itself.
use alloc::{format, rc::Rc, string::String, vec::Vec};
use core::{cell::{Cell, RefCell}, sync::atomic::{AtomicU64, Ordering::Relaxed}};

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

/// A room with a network of its own. There is nothing in it: no card, and no address but that for all. The names that sockets have without a file belong to it too.
pub struct Wires { pub id: u64 }
impl Wires {
    pub fn outermost() -> Rc<Wires> { Rc::new(Wires { id: OUTSIDE }) }
    pub fn new() -> Rc<Wires> { Rc::new(Wires { id: number() }) }
    /// Whether this is the one with the card.
    pub fn is_out(&self) -> bool { self.id == OUTSIDE }
}
const OUTSIDE: u64 = 4_026_531_840;

/// This many of the newest numbers stay known in a room, also of those that ended: a signal that tells of one may still wait.
pub const RECENT: i32 = 1024;
/// Whether a list of numbers is to be tidied or made larger. Not only when it is full: one in which nearly all are in use would be gone through at every second number.
fn crowded(v: &Vec<(i32, i32)>) -> bool { v.len() * 4 >= v.capacity() * 3 }
/// A room in which programs and threads have numbers of their own, from 1. In the kernel a number is always the outermost one. It becomes another one only where a
/// program reads or names it, by the room of that program.
pub struct Numbers {
    pub id: u64, pub up: Option<Rc<Numbers>>, depth: u32,
    /// The outermost number and the one here. Both only ever grow, so it is in order by either.
    names: RefCell<Vec<(i32, i32)>>, last: Cell<i32>, first: Cell<i32>,
    /// How many programs are in here or deeper and haven't ended.
    pub living: Cell<u32>,
    /// Its number 1 has ended, and everything in here with it. Nobody comes in any more.
    pub over: Cell<bool>,
}
impl Numbers {
    fn new(id: u64, up: Option<Rc<Numbers>>, depth: u32) -> Rc<Numbers> { Rc::new(Numbers { id, up, depth, names: RefCell::default(), last: Cell::new(0), first: Cell::new(0), living: Cell::new(0), over: Cell::new(false) }) }
    pub fn outermost() -> Rc<Numbers> { Self::new(4_026_531_836, None, 0) }
    pub fn within(up: &Rc<Numbers>) -> Result<Rc<Numbers>, i32> { if up.depth >= DEEPEST { Err(28) } else { Ok(Self::new(number(), Some(up.clone()), up.depth + 1)) } }
    /// This room and those round it, but for the outermost, which needs no list.
    fn rooms(&self) -> impl Iterator<Item = &Numbers> { core::iter::successors(Some(self), |r| r.up.as_deref()).filter(|r| r.up.is_some()) }
    /// A program or a thread with this outermost number begins in here.
    pub fn enter(&self, n: i32) {
        for r in self.rooms() {
            r.last.set(r.last.get() + 1);
            if r.first.get() == 0 { r.first.set(n); }
            let mut v = r.names.borrow_mut();
            if crowded(&v) { let more = 2 * v.len().max(4) - v.len(); v.reserve_exact(more); }
            v.push((n, r.last.get()));
        }
    }
    /// How many bytes `enter` may ask for at once, in each list that has to grow.
    pub fn grows(&self) -> impl Iterator<Item = usize> { self.rooms().filter_map(|r| { let v = r.names.borrow(); crowded(&v).then(|| v.len().max(4) * 2 * size_of::<(i32, i32)>()) }) }
    /// What it is called in here. 0: it can't be seen from here.
    pub fn shown(&self, n: i32) -> i32 { if self.up.is_none() { return n; } let v = self.names.borrow(); v.binary_search_by_key(&n, |x| x.0).map_or(0, |i| v[i].1) }
    /// All its numbers, from the outermost in, each after a tab.
    pub fn all(&self, n: i32) -> String { let r: Vec<&Numbers> = self.rooms().collect(); r.iter().rev().fold(format!("\t{n}"), |s, r| format!("{s}\t{}", r.shown(n))) }
    /// Whom somebody in here means.
    pub fn meant(&self, n: i32) -> Option<i32> { if n <= 0 { return None; } if self.up.is_none() { return Some(n); } let v = self.names.borrow(); v.binary_search_by_key(&n, |x| x.1).ok().map(|i| v[i].0) }
    /// Number 1. The outermost room has none that is anything special.
    pub fn first(&self) -> Option<i32> { Some(self.first.get()).filter(|n| *n != 0) }
    /// Whether the other one is this one or lies in it.
    pub fn holds(&self, other: &Numbers) -> bool { core::iter::successors(Some(other), |r| r.up.as_deref()).any(|r| core::ptr::eq(r, self)) }
    /// Forgets the numbers of those that are gone, once half of the list may be that. `used` says whether anything still goes by a number.
    pub fn tidy(&self, used: &dyn Fn(i32) -> bool) {
        for r in self.rooms() {
            let mut v = r.names.borrow_mut();
            if !crowded(&v) || v.len() < 2 * RECENT as usize { continue; }
            let new = r.last.get() - RECENT;
            v.retain(|(n, own)| *own > new || used(*n));
            // Room for as many again, so that this isn't done at each one. That is less than there was, or the list is still crowded and `enter` makes it larger.
            let most = 2 * v.len();
            v.shrink_to(most);
        }
    }
    pub fn kept(&self) -> usize { self.names.borrow().len() }
}
