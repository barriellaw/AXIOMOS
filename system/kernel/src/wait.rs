//! Waiting for many things at once: the lists behind epoll, and timers that are read like files.
//! Nothing here waits. `sys::epoll_wait` asks again every turn, the way `sys::poll` does.
use alloc::{rc::{Rc, Weak}, vec::Vec};
use core::cell::{Cell, RefCell};
use crate::{arch, fs::{self, Dev, Open, OpenRef, What}};

pub const IN: u32 = 0x41; // with 0x40, the older name for the same thing
pub const OUT: u32 = 0x104;
pub const ERROR: u32 = 8;
pub const HUNG_UP: u32 = 0x10;
/// The other end of a socket won't send any more.
pub const NO_MORE: u32 = 0x2000;
const ONE_SHOT: u32 = 1 << 30;
const EDGE: u32 = 1 << 31;
const MOST: usize = 4096;

#[derive(Default)]
pub struct Epoll {
    items: RefCell<Vec<Item>>,
    /// How many other epolls watch this one.
    inside: Cell<u32>,
    /// Everything that ever happened to the files in it. It only grows: a file that closes takes nothing away.
    total: Cell<u64>,
}
/// One watched file. `seen` is what `Open::arrivals` said when it was last reported, and `counted` how much of it
/// is in the list's `total`.
struct Item { fd: i32, file: Weak<Open>, want: u32, data: u64, seen: Option<(u64, u64)>, off: bool, counted: Cell<u64> }
pub struct Hit { at: usize, seen: (u64, u64), pub bits: u32, pub data: u64 }

impl Item {
    fn is(&self, fd: i32, o: &OpenRef) -> bool { self.fd == fd && self.file.as_ptr() == Rc::as_ptr(o) }
    fn hit(&self, at: usize) -> Option<Hit> {
        if self.off { return None; }
        let o = self.file.upgrade()?;
        let bits = o.ready() & (self.want | ERROR | HUNG_UP);
        if bits == 0 { return None; }
        let seen = o.arrivals();
        // Comparing what is ready now with what was ready then would miss data that was read and followed by more.
        if self.want & EDGE != 0 && let Some(old) = self.seen {
            let (i, u) = (self.want & IN != 0, self.want & OUT != 0);
            if !((i || !u) && seen.0 != old.0 || (u || !i) && seen.1 != old.1) { return None; }
        }
        Some(Hit { at, seen, bits, data: self.data })
    }
}
impl Drop for Item {
    fn drop(&mut self) { if let Some(o) = self.file.upgrade() && let What::Epoll(e) = &o.what { e.inside.set(e.inside.get() - 1); } }
}
impl Epoll {
    /// Only looks; nothing is used up. It goes one level down, because `control` allows no more.
    pub fn any(&self) -> bool { self.items.borrow().iter().any(|i| i.hit(0).is_some()) }
    pub fn arrivals(&self) -> u64 {
        for i in self.items.borrow().iter() {
            let Some(o) = i.file.upgrade() else { continue };
            let (a, b) = o.arrivals();
            let now = a.wrapping_add(b);
            self.total.set(self.total.get().wrapping_add(now.wrapping_sub(i.counted.replace(now))));
        }
        self.total.get()
    }
    /// What is ready, up to `max`. Nothing is used up until `took`, which has to follow without waiting in between.
    pub fn look(&self, max: usize) -> Vec<Hit> {
        self.items.borrow_mut().retain(|i| i.file.strong_count() > 0);
        self.items.borrow().iter().enumerate().filter_map(|(n, i)| i.hit(n)).take(max).collect()
    }
    /// The program waits for all of these now. One epoll in another is as deep as it goes.
    pub fn waited_for(&self) { for i in self.items.borrow().iter().filter(|i| !i.off && i.want & IN != 0) { if let Some(o) = i.file.upgrade() { o.waited_for(); } } }
    /// Reported items go to the end, so that a program asking for a few at a time gets to all of them.
    pub fn took(&self, hits: &[Hit]) {
        let mut items = self.items.borrow_mut();
        for h in hits { let i = &mut items[h.at]; i.seen = Some(h.seen); i.off = i.want & ONE_SHOT != 0; }
        let (mut rest, mut last, mut h) = (Vec::with_capacity(items.len()), Vec::with_capacity(hits.len()), hits.iter().peekable());
        for (n, i) in items.drain(..).enumerate() { if h.next_if(|h| h.at == n).is_some() { last.push(i); } else { rest.push(i); } }
        rest.append(&mut last);
        *items = rest;
    }
    /// Adds (1), removes (2) or changes (3) a file. `me` is the open file this list belongs to.
    pub fn control(&self, me: &OpenRef, op: u64, fd: i32, o: &OpenRef, want: u32, data: u64) -> Result<(), i32> {
        if !o.waitable() { return Err(1); }
        if Rc::ptr_eq(me, o) { return Err(22); }
        let mut items = self.items.borrow_mut();
        items.retain(|i| i.file.strong_count() > 0);
        let at = items.iter().position(|i| i.is(fd, o));
        match (op, at) {
            (1, Some(_)) => return Err(17),
            (1, None) => {
                if items.len() >= MOST { return Err(28); }
                if items.len() == items.capacity() && crate::mem::scarce(crate::mem::heap_cost(2 * (items.len() + 4) * size_of::<Item>()) as usize) { return Err(12); }
                if let What::Epoll(e) = &o.what {
                    // Both ends are checked. With only one, adding an empty list to the innermost again and
                    // again would make a chain too long for the kernel's stack.
                    if self.inside.get() > 0 || e.items.borrow().iter().any(|i| i.file.upgrade().is_some_and(|o| matches!(o.what, What::Epoll(_)))) { return Err(40); }
                    e.inside.set(e.inside.get() + 1);
                }
                items.push(Item { fd, file: Rc::downgrade(o), want, data, seen: None, off: false, counted: Cell::new(0) });
            }
            (2 | 3, None) => return Err(2),
            (2, Some(n)) => { items.remove(n); }
            (3, Some(n)) => { let i = &mut items[n]; (i.want, i.data, i.seen, i.off) = (want, data, None, false); }
            _ => return Err(22),
        }
        self.total.set(self.total.get().wrapping_add(1));
        Ok(())
    }
}
impl Open {
    /// Everything that is true of this file now, as poll and epoll name it.
    pub fn ready(&self) -> u32 {
        let on = |b, bits| if b { bits } else { 0 };
        if let What::Sock(s) = &self.what { return s.ready(); }
        // A pipe whose writers are gone has hung up. Bytes that are left are another matter.
        if let What::PipeR(p) = &self.what { return on(!p.buf.borrow().is_empty(), IN) | on(self.hung_up(), HUNG_UP); }
        if let What::Master(t) = &self.what { return on(t.pty().is_some_and(|p| p.printed() > 0), IN) | on(self.writable(), OUT) | on(self.hung_up(), HUNG_UP); }
        on(matches!(&self.what, What::Tty(t) if t.closed.get() && t.pty().is_some()), ERROR) | on(self.readable(), IN) | on(self.writable(), OUT) | on(self.hung_up(), HUNG_UP) | on(matches!(&self.what, What::PipeW(p) if p.readers.get() == 0), ERROR)
    }
    /// Two counts, for what came in and for room that appeared. Reporting an edge depends on them, so whatever
    /// makes a file readable or writable has to raise one. Too often does no harm; too seldom hangs a program.
    pub fn arrivals(&self) -> (u64, u64) {
        match &self.what {
            What::Tty(t) => (t.arrived.get(), t.pty().map_or(0, |p| p.room.get())),
            What::Master(t) => t.pty().map_or((0, 0), |p| (p.wrote.get(), p.taken.get())),
            What::PipeR(p) => (p.wrote.get(), 0),
            What::PipeW(p) => (0, p.room.get()),
            What::PipeRW(p) => (p.wrote.get(), p.room.get()),
            What::Event(e) => (e.wrote.get(), e.room.get()),
            What::Epoll(e) => (e.arrivals(), 0),
            What::Timer(t) => (t.fired(arch::now_ns()), 0),
            What::Signals(_) => (crate::task::signals(), 0),
            What::Sock(s) => s.arrivals(),
            What::Windows(_) => (crate::desktop::events_seen(), 0),
            What::Voice(v) => (0, v.played.get()),
            What::Dev(Dev::Random) => (crate::random::ready() as u64, 0),
            What::Node(_) | What::Dev(_) | What::Map(..) => (0, 0),
        }
    }
    /// Files, folders and most devices never make anyone wait, and epoll refuses them, as on Linux.
    fn waitable(&self) -> bool { match &self.what { What::Node(_) | What::Map(..) => false, What::Dev(d) => *d == Dev::Random && self.path.text == "/dev/random", _ => true } }
}

/// `at` is when it fires next, in nanoseconds since the start, and stays there until the firing is read. 0 means off. `now` is always the
/// time on the clock it was set by: for some timers of `signal` that is the time a program used.
#[derive(Default)]
pub struct Timer { at: Cell<u64>, every: Cell<u64>, before: Cell<u64>, pub wall: bool }
impl Timer {
    pub fn new(wall: bool) -> Timer { Timer { wall, ..Default::default() } }
    /// How many times it fired since it was last read.
    pub fn due(&self, now: u64) -> u64 {
        let (at, every) = (self.at.get(), self.every.get());
        if at == 0 || now < at { 0 } else if every == 0 { 1 } else { (now - at) / every + 1 }
    }
    fn fired(&self, now: u64) -> u64 { self.before.get().wrapping_add(self.due(now)) }
    /// 0: off.
    pub fn at(&self) -> u64 { self.at.get() }
    pub fn take(&self, now: u64) -> u64 {
        let n = self.due(now);
        self.before.set(self.before.get().wrapping_add(n));
        if n > 0 { self.at.set(if self.every.get() == 0 { 0 } else { self.at.get().saturating_add(n.saturating_mul(self.every.get())) }); }
        n
    }
    /// The gap between firings, and how long until the next.
    pub fn left(&self, now: u64) -> (u64, u64) {
        let (at, every) = (self.at.get(), self.every.get());
        let next = at.saturating_add(self.due(now).saturating_mul(every));
        (every, if at == 0 { 0 } else { next.saturating_sub(now) })
    }
    /// `first` is a delay, or a time on this timer's clock. 0 turns it off.
    pub fn set(&self, first: u64, every: u64, time: bool, now: u64) {
        self.before.set(self.fired(now).wrapping_add(1));
        self.every.set(every);
        self.at.set(if first == 0 { 0 } else if !time { now.saturating_add(first) } else if self.wall { first.saturating_sub(fs::unix_ns() - now).max(1) } else { first });
    }
}
