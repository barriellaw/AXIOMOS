//! Sockets: the calls for all of them, and how those between programs on this computer work. The ones for
//! the Internet also have an `End`, and `net::inet` does what differs. Each socket has one queue of messages, and a stream is
//! a queue whose messages are joined when they are read.
//!
//! Every call waits first, then checks the program's addresses, then uses a message up: while it
//! waits, another thread may give the memory back.
use alloc::{collections::{BTreeMap, VecDeque}, format, rc::{Rc, Weak}, vec::Vec};
use core::cell::{Cell, RefCell};
use crate::{arch::{self, Global}, fs::{self, Node, Open, OpenRef, What}, net::inet, mem::{self, get, put, user, user_mut}, rooms::Wires, sys::{self, Res}, task, wait};

#[derive(Clone, Copy, PartialEq)]
pub enum Kind { Stream = 1, Datagram = 2, Packet = 5 }
/// What a socket is called: a path, or bytes that start with a zero and are in no folder. For the Internet,
/// it is what follows the family in an address.
pub type Name = Vec<u8>;
struct Msg { data: VecDeque<u8>, from: Option<Name>, pid: i32, files: Cargo }
/// Open files on their way in a message. Sockets among them know that they are.
#[derive(Default)]
struct Cargo(Vec<OpenRef>);
/// How many files are on their way in all of AXIOM.
static AFLOAT: Global<usize> = Global::new(0);
impl Cargo {
    fn new(files: Vec<OpenRef>) -> Cargo {
        *AFLOAT.get() += files.len();
        for s in sockets(&files) { s.afloat.set(s.afloat.get() + 1); }
        Cargo(files)
    }
    fn unload(&mut self) -> Vec<OpenRef> {
        *AFLOAT.get() -= self.0.len();
        for s in sockets(&self.0) { s.afloat.set(s.afloat.get() - 1); }
        core::mem::take(&mut self.0)
    }
}
impl Drop for Cargo { fn drop(&mut self) { self.unload(); } }
fn sockets(files: &[OpenRef]) -> impl Iterator<Item = &Rc<Sock>> { files.iter().filter_map(|f| of(f).ok()) }
pub struct Sock {
    kind: Kind,
    /// The network it belongs to, wherever it is handed: that of whoever made it.
    pub wires: Rc<Wires>,
    /// Only for the Internet.
    pub net: Option<inet::End>,
    name: RefCell<Option<Name>>,
    /// The other end. It may be closed already; `linked` stays.
    peer: RefCell<Weak<Sock>>, pub linked: Cell<bool>, peer_name: RefCell<Option<Name>>, peer_pid: Cell<i32>,
    inbox: RefCell<VecDeque<Msg>>, held: Cell<usize>,
    /// Nothing more will come in, and nothing more can be sent.
    pub deaf: Cell<bool>, pub mute: Cell<bool>, pub closed: Cell<bool>, pub err: Cell<i32>,
    /// How many connections may wait to be accepted, for a socket that listens, and those that do.
    pub backlog: Cell<Option<usize>>, pub pending: RefCell<VecDeque<Rc<Sock>>>, pid: Cell<i32>,
    /// See `Open::arrivals`.
    pub wrote: Cell<u64>, pub room: Cell<u64>,
    /// How long receiving and sending wait, in nanoseconds. 0 is for ever.
    pub patience: [Cell<u64>; 2],
    /// Whether the sender's number comes with each message.
    who: Cell<bool>,
    /// How many times it is on its way in a message, and the listener it waits in to be accepted.
    afloat: Cell<u32>, pub home: RefCell<Weak<Sock>>,
}
pub const MOST: usize = 212_992;
/// What a message costs besides its bytes, so that many empty ones don't fill the memory.
const COST: usize = 256;
const PEEK: u32 = 2;
const CUT: u32 = 0x20;
const CONTROL_CUT: u32 = 8;
pub const NOW: u32 = 0x40;
const ALL: u32 = 0x100;
pub const QUIET: u32 = 0x4000;
/// Asks for what went wrong with messages sent earlier. AXIOM keeps no list of that.
const TROUBLE: u32 = 0x2000;
const PASS_CLOEXEC: u32 = 0x4000_0000;
const FILES_MOST: usize = 253;
const CLOEXEC: u64 = 0o2000000;
const LATER: u64 = 0o4000;

/// Names without a file, each in its network.
static HIDDEN: Global<BTreeMap<(u64, Name), Weak<Sock>>> = Global::new(BTreeMap::new());
/// Goes up whenever a datagram is taken out of any socket: it can have had many senders.
static DRAINED: Global<u64> = Global::new(0);

fn up(c: &Cell<u64>) { c.set(c.get() + 1); }
fn of(o: &Open) -> Result<&Rc<Sock>, i32> { if let What::Sock(s) = &o.what { Ok(s) } else { Err(88) } }
/// What the program that asks calls the user and the group of all programs.
fn users() -> [[u8; 4]; 2] { let u = task::cur().proc.users.borrow(); [u.user(), u.group()].map(|n| n.to_le_bytes()) }
fn me() -> i32 { task::cur().proc.pid }

impl Sock {
    /// A connection that waits to be accepted belongs to no program's list of files, so memory is the limit.
    fn new(kind: Kind, wires: Rc<Wires>) -> Result<Rc<Sock>, i32> { Sock::with(kind, wires, None) }
    pub fn with(kind: Kind, wires: Rc<Wires>, net: Option<inet::End>) -> Result<Rc<Sock>, i32> {
        if mem::tight(4096) { return Err(105); }
        Ok(Rc::new(Sock { kind, wires, net, name: RefCell::new(None), peer: RefCell::new(Weak::new()), linked: Cell::new(false), peer_name: RefCell::new(None), peer_pid: Cell::new(0),
            inbox: RefCell::new(VecDeque::new()), held: Cell::new(0), deaf: Cell::new(false), mute: Cell::new(false), closed: Cell::new(false), err: Cell::new(0),
            backlog: Cell::new(None), pending: RefCell::new(VecDeque::new()), pid: Cell::new(0), wrote: Cell::new(0), room: Cell::new(0),
            patience: [Cell::new(0), Cell::new(0)], who: Cell::new(false), afloat: Cell::new(0), home: RefCell::new(Weak::new()) }))
    }
    fn peer(&self) -> Option<Rc<Sock>> { self.peer.borrow().upgrade().filter(|p| !p.closed.get()) }
    fn stirred(&self) { up(&self.wrote); up(&self.room); }
    pub fn free(&self) -> usize { MOST.saturating_sub(self.held.get()) }
    /// Whether a whole message of this length can go in. An empty queue takes any that is allowed at all.
    pub fn takes(&self, len: usize) -> bool { self.held.get() == 0 || self.held.get() + len + COST <= MOST }
    fn news(&self) -> bool { !self.inbox.borrow().is_empty() || self.deaf.get() || self.err.get() != 0 }
    /// Whether a socket is in this one's queue, or in that of a connection it hasn't accepted.
    fn carries(&self) -> bool { self.inbox.borrow().iter().any(|m| sockets(&m.files.0).next().is_some()) || self.pending.borrow().iter().any(|p| p.carries()) }
    /// Two sockets inside each other would never go away, and a long row of them would need more stack than the
    /// kernel has when it does. So a socket that has sockets in it can't be sent, nor one to a socket that is on its way.
    fn may_take(self: &Rc<Sock>, files: &[OpenRef]) -> Result<(), i32> {
        let home = self.home.borrow().upgrade().unwrap_or_else(|| self.clone());
        let bad = |s: &Rc<Sock>| home.afloat.get() > 0 || self.afloat.get() > 0 || Rc::ptr_eq(s, &home) || Rc::ptr_eq(s, self) || s.carries();
        if !files.is_empty() && *AFLOAT.get() + files.len() > 1024 || sockets(files).any(bad) { Err(109) } else { Ok(()) }
    }
    /// `pid` is who sent it, 0 for someone outside.
    pub fn push(&self, data: Vec<u8>, files: Vec<OpenRef>, from: Option<Name>, pid: i32) {
        let mut q = self.inbox.borrow_mut();
        self.held.set(self.held.get() + data.len());
        match q.back_mut() {
            Some(m) if self.kind == Kind::Stream && m.pid == pid && m.data.len() < 65536 && files.is_empty() && m.files.0.is_empty() => m.data.extend(data),
            _ => { self.held.set(self.held.get() + COST); q.push_back(Msg { data: data.into(), from, pid, files: Cargo::new(files) }); }
        }
        up(&self.wrote);
    }
    /// Uses up `n` bytes of the first message, and the message itself when it is `done` or empty.
    fn used(&self, n: usize, done: bool) {
        let mut q = self.inbox.borrow_mut();
        let Some(m) = q.front_mut() else { return };
        m.data.drain(..n);
        self.held.set(self.held.get() - n);
        let gone = if done || m.data.is_empty() { q.pop_front() } else { None };
        drop(q);
        if let Some(m) = gone { self.held.set(self.held.get() - COST - m.data.len()); }
        if self.net.is_some() { inet::took(self); }
        else if self.kind == Kind::Datagram { *DRAINED.get() += 1; } else if let Some(p) = self.peer() { up(&p.room); }
    }
    /// The last number for this socket is gone.
    pub fn close(&self) {
        self.closed.set(true);
        let lost = !self.inbox.borrow().is_empty();
        if self.kind != Kind::Datagram && let Some(p) = self.peer.borrow().upgrade() {
            (p.deaf.set(true), p.mute.set(true));
            if lost { p.err.set(104); }
            p.stirred();
        }
        let left = core::mem::take(&mut *self.pending.borrow_mut());
        for s in left { if s.net.is_some() { inet::unwanted(&s); } s.close(); if let Some(p) = s.peer.borrow().upgrade() { p.err.set(104); } }
        if self.name.borrow().as_ref().is_some_and(|n| n[0] == 0) { HIDDEN.get().retain(|_, s| s.upgrade().is_some_and(|s| !s.closed.get())); }
        let left = core::mem::take(&mut *self.inbox.borrow_mut());
        drop(left);
        if self.net.is_some() { return inet::close(self, lost); }
        *DRAINED.get() += 1;
    }
    fn writable(&self) -> bool {
        if self.net.is_some() { return self.backlog.get().is_none() && inet::writable(self); }
        self.backlog.get().is_none() && self.peer().is_none_or(|p| if self.kind == Kind::Datagram { p.held.get() <= MOST / 2 } else { p.free() >= 4096 })
    }
    pub fn ready(&self) -> u32 {
        let on = |b, bits| if b { bits } else { 0 };
        let alone = self.kind != Kind::Datagram && !self.linked.get() && self.backlog.get().is_none();
        on(!self.inbox.borrow().is_empty() || !self.pending.borrow().is_empty() || self.deaf.get(), wait::IN) | on(self.deaf.get(), wait::NO_MORE)
            | on(self.writable(), wait::OUT) | on(self.err.get() != 0, wait::ERROR) | on(self.deaf.get() && self.mute.get() || alone, wait::HUNG_UP)
    }
    pub fn arrivals(&self) -> (u64, u64) { (self.wrote.get(), self.room.get() + if self.kind == Kind::Datagram { *DRAINED.get() } else { 0 }) }
    /// Bytes that can be read now; of datagrams, only the next.
    pub fn waiting(&self) -> usize { let q = self.inbox.borrow(); if self.kind != Kind::Datagram { q.iter().map(|m| m.data.len()).sum() } else { q.front().map_or(0, |m| m.data.len()) } }
}

pub fn hold(o: &Open, now: bool, patience: u64, ready: impl Fn() -> bool) -> Result<(), i32> {
    let until = if patience == 0 { u64::MAX } else { arch::now_ns().saturating_add(patience) };
    while !ready() {
        if now || o.flags.get() & fs::NONBLOCK != 0 || arch::now_ns() >= until { return Err(11); }
        task::block()?;
    }
    Ok(())
}

// ---- the program's memory, in pieces ----
pub type Parts = [(u64, usize)];
pub fn total(v: &Parts) -> usize { v.iter().fold(0usize, |n, p| n.saturating_add(p.1)).min(1 << 30) }
/// Calls `f` for the pieces that hold `n` bytes from `skip` on.
fn pieces(v: &Parts, mut skip: usize, mut n: usize, mut f: impl FnMut(u64, usize) -> Result<(), i32>) -> Result<(), i32> {
    for (a, l) in v {
        if skip >= *l { skip -= *l; continue; }
        let k = (l - skip).min(n);
        if k == 0 { break; }
        f(a.wrapping_add(skip as u64), k)?;
        (skip, n) = (0, n - k);
    }
    Ok(())
}
/// What is sent: a program's memory, which is checked at every look, or bytes that `sys` read from a file into the kernel's own.
pub enum Source<'a> { Program(&'a Parts), Kernel(&'a [u8]) }
impl Source<'_> {
    pub fn len(&self) -> usize { match self { Source::Program(v) => total(v), Source::Kernel(b) => b.len() } }
    pub fn copy(&self, skip: usize, n: usize) -> Result<Vec<u8>, i32> {
        let v = match self { Source::Program(v) => v, Source::Kernel(b) => return Ok(b[skip..skip + n].to_vec()) };
        let mut out = Vec::with_capacity(n);
        pieces(v, skip, n, |a, k| { out.extend_from_slice(user(a, k)?); Ok(()) })?;
        Ok(out)
    }
}
fn copy_out(v: &Parts, skip: usize, data: &[u8]) -> Result<(), i32> {
    let mut at = 0;
    pieces(v, skip, data.len(), |a, k| { user_mut(a, k)?.copy_from_slice(&data[at..at + k]); at += k; Ok(()) })
}

// ---- names ----
/// The name in an address, or nothing if it has only a family.
fn address(s: &Sock, a: u64, len: u64) -> Result<Option<Name>, i32> {
    if s.net.is_some() { return inet::address(a, len); }
    let len = len as i32;
    if !(2..=110).contains(&len) { return Err(22); }
    let b = user(a, len as usize)?;
    if b[..2] != [1, 0] { return Err(22); }
    let b = &b[2..];
    Ok(match b.first() { None => None, Some(0) => Some(b.to_vec()), _ => Some(b.split(|c| *c == 0).next().unwrap_or(b).to_vec()) })
}
/// Room for an address: checked before anything is used up, so that giving it can't fail afterwards.
fn address_room(a: u64, lenp: u64) -> Result<(), i32> {
    if a == 0 { return Ok(()); }
    let n: i32 = get(lenp)?;
    if n < 0 { return Err(22); }
    (user_mut(lenp, 4)?, user_mut(a, n.min(110) as usize)?);
    Ok(())
}
/// Writes as much of an address as there is room for, and says how long it is.
fn give(s: &Sock, a: u64, room: usize, name: Option<&Name>) -> Result<u32, i32> {
    let mut b = Vec::from([if s.net.is_some() { 2 } else { 1 }, 0]);
    if let Some(n) = name { b.extend(n); if s.net.is_none() && n[0] != 0 { b.push(0); } }
    let k = room.min(b.len());
    user_mut(a, k)?.copy_from_slice(&b[..k]);
    Ok(b.len() as u32)
}
fn give_address(s: &Sock, a: u64, lenp: u64, name: Option<&Name>) -> Result<(), i32> { address_room(a, lenp)?; let n = give(s, a, get::<u32>(lenp)? as usize, name)?; put(lenp, n) }
fn full_path(n: &Name) -> Result<fs::Way, i32> { sys::path_at(sys::AT_CWD as u64, &crate::name::kept(n)) }
/// Whom this one means by a name. One with a file is found from every network, as on Linux.
fn find(from: &Sock, n: &Name, kind: Kind) -> Result<Rc<Sock>, i32> {
    let s = if n[0] == 0 { HIDDEN.get().get(&(from.wires.id, n.clone())).and_then(|s| s.upgrade()) } else {
        match &*full_path(n)?.lookup()?.kind.borrow() { fs::Kind::Sock(s) => s.upgrade(), _ => None }
    }.filter(|s| !s.closed.get()).ok_or(111)?;
    if s.kind == kind { Ok(s) } else { Err(91) }
}

// ---- the calls ----
fn kind(k: u64) -> Result<Kind, i32> { Ok(match k & 15 { 1 => Kind::Stream, 2 | 3 => Kind::Datagram, 5 => Kind::Packet, _ => return Err(94) }) }
fn open(s: Rc<Sock>, flags: u64) -> OpenRef {
    let path = format!("socket:[{}]", Rc::as_ptr(&s) as u64 >> 4 & 0xFFFF_FFFF);
    Open::new(What::Sock(s), path, 0, 2 | (flags & LATER) as u32)
}
fn made(family: u64, k: u64, protocol: u64) -> Result<Rc<Sock>, i32> {
    if !matches!(family as u32, 1 | 2) { return Err(97); }
    if k & !(15 | CLOEXEC | LATER) != 0 { return Err(22); }
    if family as u32 == 2 { return inet::new(k, protocol as u32); }
    if protocol as u32 > 1 { return Err(93); }
    Sock::new(kind(k)?, task::cur().wires())
}
pub fn socket(family: u64, k: u64, protocol: u64) -> Res { sys::add_fd(open(made(family, k, protocol)?, k), k & CLOEXEC != 0, 0) }
pub fn pair(family: u64, k: u64, protocol: u64, fds: u64) -> Res {
    if family as u32 == 2 { return Err(95); }
    let (a, b) = (made(family, k, protocol)?, made(family, k, protocol)?);
    user_mut(fds, 8)?;
    for (x, y) in [(&a, &b), (&b, &a)] { *x.peer.borrow_mut() = Rc::downgrade(y); x.linked.set(true); x.peer_pid.set(me()); }
    let first = sys::add_fd(open(a, k), k & CLOEXEC != 0, 0)?;
    let second = match sys::add_fd(open(b, k), k & CLOEXEC != 0, 0) { Ok(n) => n, Err(e) => { sys::close(first)?; return Err(e); } };
    put(fds, [first as u32, second as u32])?;
    Ok(0)
}
pub fn bind(o: &OpenRef, a: u64, len: u64) -> Res {
    if of(o)?.net.is_some() { return inet::bind(of(o)?, a, len); }
    let (s, name) = (of(o)?, address(of(o)?, a, len)?);
    if s.name.borrow().is_some() { return Err(22); }
    let name = name.map_or_else(|| (0..1 << 20).map(|i| { let mut n = Vec::from([0]); n.extend(format!("{i:05x}").bytes()); n }).find(|n| !HIDDEN.get().contains_key(&(s.wires.id, n.clone()))).ok_or(28), Ok)?;
    if name[0] == 0 {
        let key = (s.wires.id, name.clone());
        if HIDDEN.get().get(&key).is_some_and(|s| s.strong_count() > 0) { return Err(98); }
        HIDDEN.get().insert(key, Rc::downgrade(s));
    } else {
        let p = full_path(&name)?;
        if p.resolve(false).is_ok() { return Err(98); }
        p.create(Node::new(fs::Kind::Sock(Rc::downgrade(s)), 0o777 & !task::cur().base().umask.get()))?;
    }
    *s.name.borrow_mut() = Some(name);
    Ok(0)
}
pub fn listen(o: &OpenRef, backlog: u64) -> Res {
    let s = of(o)?;
    if s.net.is_some() { return inet::listen(s, (backlog as u32).min(128) as usize); }
    if s.kind == Kind::Datagram { return Err(95); }
    if s.name.borrow().is_none() || s.linked.get() { return Err(22); }
    s.backlog.set(Some((backlog as u32).min(128) as usize));
    s.pid.set(me());
    s.stirred();
    Ok(0)
}
pub fn connect(o: &OpenRef, a: u64, len: u64) -> Res {
    let s = of(o)?;
    if s.net.is_some() { return inet::connect(o, s, a, len); }
    if s.kind == Kind::Datagram && len as i32 >= 2 && get::<u16>(a)? == 0 {
        *s.peer.borrow_mut() = Weak::new();
        (s.linked.set(false), s.peer_name.replace(None));
        return Ok(0);
    }
    let l = find(s, &address(s, a, len)?.ok_or(22)?, s.kind)?;
    if s.kind == Kind::Datagram {
        if l.peer().is_some_and(|p| !Rc::ptr_eq(&p, s)) { return Err(1); }
        *s.peer.borrow_mut() = Rc::downgrade(&l);
        *s.peer_name.borrow_mut() = l.name.borrow().clone();
        s.linked.set(true);
        s.stirred();
        return Ok(0);
    }
    loop {
        if s.backlog.get().is_some() { return Err(22); }
        if s.linked.get() { return Err(106); }
        let most = l.backlog.get().filter(|_| !l.closed.get() && !l.deaf.get()).ok_or(111)?;
        if l.pending.borrow().len() <= most { break; }
        hold(o, false, s.patience[1].get(), || l.closed.get() || l.deaf.get() || l.pending.borrow().len() <= l.backlog.get().unwrap_or(0))?;
    }
    let e = Sock::new(s.kind, l.wires.clone())?;
    *e.name.borrow_mut() = l.name.borrow().clone();
    for (x, y, pid) in [(&e, s, me()), (s, &e, l.pid.get())] {
        *x.peer.borrow_mut() = Rc::downgrade(y);
        *x.peer_name.borrow_mut() = y.name.borrow().clone();
        (x.linked.set(true), x.peer_pid.set(pid));
    }
    e.who.set(l.who.get());
    *e.home.borrow_mut() = Rc::downgrade(&l);
    l.pending.borrow_mut().push_back(e);
    (up(&l.wrote), s.stirred());
    Ok(0)
}
pub fn accept(o: &OpenRef, a: u64, lenp: u64, flags: u64) -> Res {
    let s = of(o)?;
    if flags & !(CLOEXEC | LATER) != 0 { return Err(22); }
    if s.kind == Kind::Datagram { return Err(95); }
    // Asked first: whoever waits for an answer goes on waiting, and may get one later.
    sys::room_for(1)?;
    if s.backlog.get().is_none() { return Err(22); }
    hold(o, false, s.patience[0].get(), || !s.pending.borrow().is_empty() || s.deaf.get())?;
    address_room(a, lenp)?;
    sys::room_for(1)?;
    let e = s.pending.borrow_mut().pop_front().ok_or(22)?;
    *e.home.borrow_mut() = Weak::new();
    if e.net.is_some() { *e.peer_name.borrow_mut() = Some(inet::accepted(&e)); }
    let name = if e.net.is_some() { e.peer_name.take() } else { e.peer_name.borrow().clone() };
    if a != 0 { give_address(&e, a, lenp, name.as_ref())?; }
    sys::add_fd(open(e, flags), flags & CLOEXEC != 0, 0)
}
pub fn shutdown(o: &OpenRef, how: u64) -> Res {
    let s = of(o)?;
    let (hear, speak) = match how as u32 { 0 => (true, false), 1 => (false, true), 2 => (true, true), _ => return Err(22) };
    if s.net.is_some() { return inet::shutdown(s, hear, speak); }
    let end = |s: &Sock, hear: bool, speak: bool| { if hear { s.deaf.set(true); } if speak { s.mute.set(true); } s.stirred(); };
    end(s, hear, speak);
    if s.kind != Kind::Datagram && let Some(p) = s.peer() { end(&p, speak, hear); }
    Ok(0)
}
pub fn name(o: &OpenRef, a: u64, lenp: u64, other: bool) -> Res {
    let s = of(o)?;
    let own = if s.net.is_some() { Some(inet::name(s, other)?) } else { None };
    if other && !s.linked.get() { return Err(107); }
    if a == 0 { return Err(14); }
    if own.is_some() { give_address(s, a, lenp, own.as_ref())?; return Ok(0); }
    give_address(s, a, lenp, if other { &s.peer_name } else { &s.name }.borrow().as_ref())?;
    Ok(0)
}

pub fn send(o: &OpenRef, v: &Source, to: Option<Name>, mut files: Vec<OpenRef>, flags: u32) -> Result<usize, i32> {
    let (s, len, now, patience) = (of(o)?, v.len(), flags & NOW != 0, of(o)?.patience[1].get());
    if flags & 1 != 0 { return Err(95); } // urgent bytes
    if s.net.is_some() { return inet::write(o, s, v, to, flags); }
    if s.kind == Kind::Stream && to.is_some() { return Err(if s.linked.get() { 106 } else { 95 }); }
    if s.kind != Kind::Datagram && !s.linked.get() { return Err(107); }
    if s.kind == Kind::Stream {
        let mut done = 0;
        let r = (|| loop {
            let Some(p) = s.peer().filter(|_| !s.mute.get()) else { return Err(32) };
            if done == len { return Ok(()); }
            let want = (len - done).min(4096);
            if p.free() < want { hold(o, now, patience, || s.mute.get() || p.closed.get() || p.free() >= want)?; continue; }
            let n = (len - done).min(p.free());
            if mem::tight(n * 2) { return Err(105); }
            p.may_take(&files)?;
            p.push(v.copy(done, n)?, core::mem::take(&mut files), s.name.borrow().clone(), me());
            done += n;
        })();
        return match r {
            Err(_) if done > 0 => Ok(done),
            Err(32) => { if flags & QUIET == 0 { task::cur().raise_own(13); } Err(32) }
            r => r.map(|_| done),
        };
    }
    if len > MOST - 32 { return Err(90); }
    loop {
        let p = match &to {
            Some(n) if s.kind == Kind::Datagram => find(s, n, s.kind)?,
            _ if !s.linked.get() => return Err(107),
            _ => match s.peer() {
                Some(p) => p,
                None if s.kind == Kind::Packet => return Err(32),
                None => { s.linked.set(false); return Err(111); }
            }
        };
        if s.mute.get() || p.deaf.get() { return Err(32); }
        if s.kind == Kind::Datagram && p.peer().is_some_and(|q| !Rc::ptr_eq(&q, s)) { return Err(1); }
        if !p.takes(len) { hold(o, now, patience, || s.mute.get() || p.closed.get() || p.deaf.get() || p.takes(len))?; continue; }
        if mem::tight(len * 2) { return Err(105); }
        p.may_take(&files)?;
        p.push(v.copy(0, len)?, files, s.name.borrow().clone(), me());
        return Ok(len);
    }
}

#[derive(Default)]
pub struct Got { pub n: usize, full: usize, from: Option<Name>, pid: i32, files: Vec<OpenRef> }
/// `check` looks at the other places an answer goes to, after the waiting and before anything is used up.
pub fn recv(o: &OpenRef, v: &Parts, flags: u32, check: &dyn Fn() -> Result<(), i32>) -> Result<Got, i32> {
    let (s, want, peek, mut got) = (of(o)?, total(v), flags & PEEK != 0, Got::default());
    if flags & 1 != 0 { return Err(95); }
    if flags & TROUBLE != 0 { return Err(11); }
    let wait = || hold(o, flags & NOW != 0, s.patience[0].get(), || s.news());
    if s.kind == Kind::Stream && !s.linked.get() { return Err(if s.net.is_some() { 107 } else { 22 }); }
    if s.kind == Kind::Packet && !s.linked.get() { return Err(107); }
    let copy = |at: usize, most: usize| s.inbox.borrow().get(at).map(|m| (m.data.range(..most.min(m.data.len())).copied().collect::<Vec<u8>>(), m.data.len(), m.from.clone(), m.pid));
    // Looking at a message gives copies of its files. Whoever doesn't ask for them loses them.
    let files = |at: usize| s.inbox.borrow_mut().get_mut(at).map_or(Vec::new(), |m| if peek { m.files.0.clone() } else { m.files.unload() });
    if s.kind != Kind::Stream {
        loop {
            if s.err.get() != 0 { return Err(s.err.take()); }
            if let Some((b, full, from, pid)) = copy(0, want) {
                check()?;
                copy_out(v, 0, &b)?;
                let files = files(0);
                if !peek { s.used(b.len(), true); }
                return Ok(Got { n: b.len(), full, from, pid, files });
            }
            if s.deaf.get() { return Ok(got); }
            wait()?;
        }
    }
    let mut at = 0;
    loop {
        let Some((b, full, _, pid)) = copy(at, want - got.n) else {
            if got.n > 0 && (flags & ALL == 0 || peek) { break; }
            // Over the Internet, an end that was heard counts more than what went wrong after it.
            let ended = s.net.as_ref().is_some_and(|n| n.ended.get());
            if s.err.get() != 0 && got.n == 0 && !ended { return Err(s.err.take()); }
            if s.deaf.get() { break; }
            match wait() { Err(_) if got.n > 0 => break, r => r? }
            continue;
        };
        // What different programs sent stays apart if this one wants to know who it was.
        if s.who.get() && got.n > 0 && pid != got.pid { break; }
        match check().and_then(|_| copy_out(v, got.n, &b)) { Err(_) if got.n > 0 => break, r => r? }
        got.pid = pid;
        got.n += b.len();
        got.files = files(at);
        if peek { at += 1; } else { s.used(b.len(), false); }
        // Bytes after files belong to another message.
        if got.n == want || b.len() < full || !got.files.is_empty() { break; }
    }
    got.full = got.n;
    got.from = s.peer_name.borrow().clone();
    Ok(got)
}
pub fn sendto(o: &OpenRef, buf: u64, len: u64, flags: u64, a: u64, alen: u64) -> Res {
    let to = if a == 0 || alen as u32 == 0 { None } else { Some(address(of(o)?, a, alen)?.ok_or(22)?) };
    Ok(send(o, &Source::Program(&[(buf, len as usize)]), to, Vec::new(), flags as u32)? as u64)
}
pub fn recvfrom(o: &OpenRef, buf: u64, len: u64, flags: u64, a: u64, lenp: u64) -> Res {
    let g = recv(o, &[(buf, len as usize)], flags as u32, &|| address_room(a, lenp))?;
    if a != 0 { match &g.from { Some(n) => give_address(of(o)?, a, lenp, Some(n))?, None => put(lenp, 0u32)? } }
    Ok(if flags as u32 & CUT != 0 { g.full } else { g.n } as u64)
}
/// The header of `sendmsg` and `recvmsg`: name, its length, pieces, how many, control data, its length, flags.
fn header(a: u64) -> Result<([u64; 7], Vec<(u64, usize)>), i32> { let h: [u64; 7] = get(a)?; if h[3] > 1024 { return Err(90); } Ok((h, sys::iovec(h[2], h[3])?)) }
/// The files in a message's control data.
fn passed(a: u64, len: u64) -> Result<Vec<OpenRef>, i32> {
    if len > 65536 { return Err(105); }
    let (b, mut at, mut files) = (user(a, len as usize)?, 0, Vec::new());
    while b.len() - at >= 16 {
        let n = |o: usize| u32::from_le_bytes(b[at + o..][..4].try_into().unwrap());
        let (len, level, what) = (u64::from_le_bytes(b[at..][..8].try_into().unwrap()), n(8), n(12));
        if len < 16 || len > (b.len() - at) as u64 { return Err(22); }
        let len = len as usize;
        match (level, what) {
            (1, 1) => for i in 0..(len - 16) / 4 { if files.len() == FILES_MOST { return Err(22); } files.push(sys::file(n(16 + i * 4) as u64)?); },
            // Who sends it. The kernel says that by itself, and nobody may say anything else.
            (1, 2) if len == 28 => {
                let [user, group] = users().map(u32::from_le_bytes);
                if (n(20), n(24)) != (user, group) { return Err(if task::cur().proc.users.borrow().up.is_some() { 22 } else { 1 }); }
                if task::cur().meant(n(16) as i32) != Some(me()) { return Err(1); }
            }
            (1, _) => return Err(22),
            _ => {}
        }
        at = (at + len.next_multiple_of(8)).min(b.len());
    }
    Ok(files)
}
pub fn sendmsg(o: &OpenRef, m: u64, flags: u64) -> Res {
    let s = of(o)?;
    let (h, v) = header(m)?;
    let to = if h[0] == 0 || h[1] as u32 == 0 { None } else { Some(address(s, h[0], h[1])?.ok_or(22)?) };
    let files = if h[4] == 0 || h[5] == 0 || s.net.is_some() { Vec::new() } else { passed(h[4], h[5])? };
    Ok(send(o, &Source::Program(&v), to, files, flags as u32)? as u64)
}
pub fn recvmsg(o: &OpenRef, m: u64, flags: u64) -> Res {
    of(o)?;
    let (h, v) = header(m)?;
    let (name, name_room) = (h[0], if h[0] == 0 { 0 } else if (h[1] as i32) < 0 { return Err(22) } else { (h[1] as u32).min(110) as usize });
    // Never more than who sent it (32 bytes) and the most files there can be.
    let (control, room) = (h[4], if h[4] == 0 { 0 } else { h[5].min(1064) as usize });
    let g = recv(o, &v, flags as u32, &|| { user_mut(m, 56)?; user_mut(control, room)?; user_mut(name, name_room).map(|_| ()) })?;
    let named = match &g.from { Some(n) if name != 0 => give(of(o)?, name, name_room, Some(n))?, _ => 0 };
    put(m + 8, named)?;
    let [user, group] = users();
    let (out, mut at, mut short) = (user_mut(control, room)?, 0, 0);
    let mut item = |what: u32, data: &[u8], at: &mut usize| {
        let head = [&(16 + data.len() as u64).to_le_bytes()[..], &1u32.to_le_bytes(), &what.to_le_bytes(), data].concat();
        out[*at..*at + head.len()].copy_from_slice(&head);
        *at = (*at + head.len().next_multiple_of(8)).min(out.len());
    };
    if of(o)?.who.get() { if room >= 28 { item(2, &[task::cur().shown(g.pid).to_le_bytes(), user, group].concat(), &mut at) } else { short = CONTROL_CUT } }
    let fits = (room - at).saturating_sub(16) / 4;
    let mut fds = Vec::new();
    for f in &g.files {
        if fds.len() == fits * 4 { short = CONTROL_CUT; break; }
        match sys::add_fd(f.clone(), flags as u32 & PASS_CLOEXEC != 0, 0) { Ok(n) => fds.extend((n as u32).to_le_bytes()), Err(_) => { short = CONTROL_CUT; break } }
    }
    if !fds.is_empty() { item(1, &fds, &mut at); }
    put(m + 40, at as u64)?;
    put(m + 48, if g.full > g.n { CUT } else { 0 } | short)?;
    Ok(if flags as u32 & CUT != 0 { g.full } else { g.n } as u64)
}

pub fn set_option(o: &OpenRef, level: u64, what: u64, a: u64, len: u64) -> Res {
    let s = of(o)?;
    if s.net.is_some() && let Some(r) = inet::set_option(s, level as u32, what as u32, a, len) { return r.map(|_| 0); }
    if level as u32 != 1 { return Err(95); }
    if (len as i32) < 4 { return Err(22); }
    let v: u32 = get(a)?;
    match what as u32 {
        16 => s.who.set(v != 0),
        n @ (20 | 21) => {
            if (len as i32) < 16 { return Err(22); }
            let [sec, us]: [u64; 2] = get(a)?;
            if us >= 1_000_000 { return Err(33); }
            // A time before now means not to wait at all; 0 is taken by "for ever".
            s.patience[n as usize - 20].set(if sec as i64 <= -1 { 1 } else { sec.saturating_mul(1_000_000_000).saturating_add(us * 1000) });
        }
        // They change nothing between programs on one computer.
        1 | 2 | 5..=10 | 12 | 13 | 15 | 18 | 29 | 32 | 33 | 35 | 37 => {}
        _ => return Err(92),
    }
    Ok(0)
}
pub fn option(o: &OpenRef, level: u64, what: u64, a: u64, lenp: u64) -> Res {
    let s = of(o)?;
    let room: i32 = get(lenp)?;
    if room < 0 { return Err(22); }
    let own = if s.net.is_some() { inet::option(s, level as u32, what as u32).transpose()? } else { None };
    if own.is_none() && level as u32 != 1 { return Err(95); }
    let one = |n: u32| n.to_le_bytes().to_vec();
    let v = if let Some(v) = own { v } else { match what as u32 {
        3 => one(s.kind as u32),
        4 => one(s.err.get() as u32),
        7 | 8 => one(MOST as u32),
        16 => one(s.who.get() as u32),
        17 => { let p = s.peer_pid.get(); let [user, group] = if p == 0 { [[255; 4]; 2] } else { users() }; [task::cur().shown(p).to_le_bytes(), user, group].concat() }
        n @ (20 | 21) => { let t = s.patience[n as usize - 20].get(); [t / 1_000_000_000, t % 1_000_000_000 / 1000].iter().flat_map(|n| n.to_le_bytes()).collect() }
        30 => one(s.backlog.get().is_some() as u32),
        39 => one(1),
        1 | 2 | 5 | 6 | 9 | 10 | 12 | 15 | 29 | 35 | 38 => one(0),
        _ => return Err(92),
    } };
    let k = v.len().min(room as usize);
    user_mut(lenp, 4)?;
    user_mut(a, k)?.copy_from_slice(&v[..k]);
    put(lenp, k as u32)?;
    if (level as u32, what as u32) == (1, 4) { s.err.set(0); }
    Ok(0)
}
/// Several messages in one call; how long each was goes behind its header. An error counts only for the first.
pub fn sendmmsg(o: &OpenRef, m: u64, n: u64, flags: u64) -> Res {
    let n = (n as u32 as u64).min(1024);
    for i in 0..n {
        let at = m.checked_add(i * 64).ok_or(14)?;
        match sendmsg(o, at, flags).and_then(|k| put(at + 56, k as u32)) { Err(_) if i > 0 => return Ok(i), r => r? };
    }
    Ok(n)
}
