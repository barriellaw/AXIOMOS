//! Internet sockets: what the calls in `sock.rs` do when a socket has the family 2. What arrives goes
//! into the queue every `Sock` has, so receiving is the same as between programs here.
use alloc::{collections::BTreeMap, rc::{Rc, Weak}, vec, vec::Vec};
use core::cell::{Cell, RefCell};
use crate::{arch::{self, Global}, fs::{self, OpenRef}, mem, rooms::Wires, sock::{self, Kind, Name, Sock}, sys::Res, task};
use super::{HERE, NOBODY, clear, is_inside, send, settle, source, tcp::{Conn, News}, wire::{self, ACK, ALL, Addr, ICMP, Ip, RST, SYN, Seg, TCP, UDP}};

/// An address and a port.
pub type Place = (Addr, u16);
/// How many Internet sockets there can be, and how many connections. A connection stays for a while after its socket is gone.
const SOCKETS: usize = 1024;
const LINES: usize = 2048;
/// The longest message for UDP, and the longest one that fits on a cable in one piece.
const LONGEST: usize = 65507;
const PIECE: usize = wire::MOST - 28;

/// What a socket has if it is an Internet one. `fixed`: the program chose the address itself. `bound`: it has its port from `bind`.
pub struct End {
    kind: u8, me: Cell<Place>, far: Cell<Option<Place>>, fixed: Cell<bool>, bound: Cell<bool>, reuse: Cell<bool>, wide: Cell<bool>, linger: Cell<[u32; 2]>,
    line: RefCell<Option<Rc<Line>>>,
    /// The program knows that it is connected, and the other side said that no more comes.
    pub told: Cell<bool>, pub ended: Cell<bool>,
    /// A message didn't fit on the card. `tick` says when there is room again.
    full: Cell<bool>,
    options: RefCell<BTreeMap<(u32, u32), u32>>,
}
/// A connection. It belongs to this list and not to its socket: it still has to say goodbye when the socket is gone.
struct Line { conn: RefCell<Conn>, me: Place, far: Place, reuse: bool, sock: RefCell<Weak<Sock>>, /** The socket that listens, until this one is accepted by it. */ from: Weak<Sock> }
static OPEN: Global<Vec<Rc<Line>>> = Global::new(Vec::new());
/// The millisecond in which `tick` last looked.
static LOOKED: Global<u64> = Global::new(0);
static SOCKS: Global<Vec<Weak<Sock>>> = Global::new(Vec::new());

fn open() -> impl Iterator<Item = Rc<Sock>> { SOCKS.get().iter().filter_map(|s| s.upgrade()).filter(|s| !s.closed.get()) }
/// Those that anything can reach, from here or from outside: only the outermost network has something in it.
fn all() -> Vec<Rc<Sock>> { open().filter(|s| s.wires.is_out()).collect() }
/// Those in the same network: a port is taken only for them.
fn beside(s: &Sock) -> Vec<Rc<Sock>> { open().filter(|o| o.wires.id == s.wires.id).collect() }
fn lines() -> Vec<Rc<Line>> { OPEN.get().clone() }
fn end(s: &Sock) -> &End { s.net.as_ref().unwrap() }
fn random() -> u32 { let mut b = [0; 4]; crate::random::fill(&mut b); u32::from_ne_bytes(b) }
fn largest(to: Addr) -> u16 { if is_inside(to) { 16384 } else { wire::MOST as u16 - 40 } }
fn stir(s: &Sock) { s.wrote.set(s.wrote.get() + 1); s.room.set(s.room.get() + 1); }

/// A socket of the family 2.
pub fn new(k: u64, protocol: u32) -> Result<Rc<Sock>, i32> {
    let (kind, what) = match (k & 15, protocol) { (1, 0 | 6) => (TCP, Kind::Stream), (2, 0 | 17) => (UDP, Kind::Datagram), (2, 1) => (ICMP, Kind::Datagram), (3, _) => return Err(1), (1 | 2, _) => return Err(93), _ => return Err(94) };
    make(kind, what, (NOBODY, 0), false, task::cur().wires())
}
fn make(kind: u8, what: Kind, me: Place, reuse: bool, wires: Rc<Wires>) -> Result<Rc<Sock>, i32> {
    let list = SOCKS.get();
    list.retain(|s| s.strong_count() > 0);
    if list.len() >= SOCKETS { return Err(23); }
    let e = End { kind, me: Cell::new(me), far: Cell::new(None), fixed: Cell::new(me.0 != NOBODY), bound: Cell::new(false), reuse: Cell::new(reuse), wide: Cell::new(false), linger: Cell::new([0; 2]), line: RefCell::new(None), told: Cell::new(false), ended: Cell::new(false), full: Cell::new(false), options: RefCell::new(BTreeMap::new()) };
    let s = Sock::with(what, wires, Some(e))?;
    list.push(Rc::downgrade(&s));
    Ok(s)
}

// ---- addresses ----
/// An address as programs write it, without its first two bytes, which name the family.
fn pack(p: Place) -> Name { let mut n = p.1.to_be_bytes().to_vec(); n.extend(p.0); n.extend([0; 8]); n }
fn unpack(n: &Name) -> Place { ([n[2], n[3], n[4], n[5]], u16::from_be_bytes([n[0], n[1]])) }
/// Reads one. None: it has the family 0, which stands for no address.
pub fn address(a: u64, len: u64) -> Result<Option<Name>, i32> {
    let len = len as i32;
    if !(2..=128).contains(&len) { return Err(22); }
    match mem::get::<u16>(a)? { 0 => return Ok(None), _ if len < 16 => return Err(22), 2 => {}, _ => return Err(97) }
    Ok(Some(mem::user(a + 2, 14)?.to_vec()))
}
/// The address from which this socket reaches that one. A network room has no way to anywhere.
fn way(s: &Sock, to: Addr) -> Result<Addr, i32> { source(to).filter(|_| s.wires.is_out()).ok_or(101) }
/// The address 0 as a destination means this computer.
fn to(p: Place) -> Place { if p.0 == NOBODY { (HERE, p.1) } else { p } }
pub fn name(s: &Sock, other: bool) -> Result<Name, i32> {
    let e = end(s);
    if !other { return Ok(pack(e.me.get())); }
    if e.kind == TCP && !e.line.borrow().as_ref().is_some_and(|l| l.conn.borrow().is_open()) { return Err(107); }
    e.far.get().map(pack).ok_or(107)
}

/// Whether two sockets with these places can't both be there.
fn clash(a: Place, b: Place) -> bool { a.1 == b.1 && (a.0 == b.0 || a.0 == NOBODY || b.0 == NOBODY) }
fn taken(kind: u8, p: Place, reuse: bool, but: &Sock) -> bool {
    let sock = |s: &Rc<Sock>| { let e = end(s); e.kind == kind && !core::ptr::eq(&**s, but) && clash(e.me.get(), p) && !(reuse && e.reuse.get() && s.backlog.get().is_none()) };
    beside(but).iter().any(sock) || kind == TCP && but.wires.is_out() && OPEN.get().iter().any(|l| clash(l.me, p) && !(reuse && l.reuse))
}
/// A port nobody uses, by chance.
fn free_port(s: &Sock, not: u16) -> Result<u16, i32> {
    let (kind, mut used) = (end(s).kind, vec![0u64; 256]);
    let mut mark = |p: u16| if p >= 49152 { used[(p - 49152) as usize / 64] |= 1 << (p % 64); };
    for s in beside(s) { let e = end(&s); if e.kind == kind { mark(e.me.get().1); } }
    if s.wires.is_out() { for l in OPEN.get().iter() { mark(l.me.1); } }
    mark(not);
    let from = random();
    (0..16384u32).map(|i| 49152 + (from.wrapping_add(i) % 16384) as u16).find(|p| used[(p - 49152) as usize / 64] >> (p % 64) & 1 == 0).ok_or(98)
}
/// Gives the socket a port if it has none.
fn settled(s: &Sock) -> Result<(), i32> { settled_not(s, 0) }
/// The same, but not this one: whoever dials a port must not become the one who has it.
fn settled_not(s: &Sock, not: u16) -> Result<(), i32> { let e = end(s); let (a, p) = e.me.get(); if p == 0 { e.me.set((a, free_port(s, not)?)); } Ok(()) }

pub fn bind(s: &Rc<Sock>, a: u64, len: u64) -> Res {
    let (e, p) = (end(s), unpack(&address(a, len)?.ok_or(97)?));
    if e.me.get().1 != 0 { return Err(22); }
    if p.0 != NOBODY && (!s.wires.is_out() || p.0 != ALL && !is_inside(p.0)) { return Err(99); }
    if p.1 != 0 && taken(e.kind, p, e.reuse.get(), s) { return Err(98); }
    e.me.set((p.0, if p.1 == 0 { free_port(s, 0)? } else { p.1 }));
    e.fixed.set(p.0 != NOBODY);
    e.bound.set(true);
    Ok(0)
}
pub fn listen(s: &Rc<Sock>, backlog: usize) -> Res {
    let e = end(s);
    if e.kind != TCP { return Err(95); }
    if s.linked.get() { return Err(22); }
    settled(s)?;
    let me = e.me.get();
    if beside(s).iter().any(|o| end(o).kind == TCP && o.backlog.get().is_some() && !Rc::ptr_eq(o, s) && clash(end(o).me.get(), me)) { return Err(98); }
    s.backlog.set(Some(backlog));
    stir(s);
    Ok(0)
}
pub fn connect(o: &OpenRef, s: &Rc<Sock>, a: u64, len: u64) -> Res {
    let (e, far) = (end(s), address(a, len)?.map(|n| to(unpack(&n))));
    if e.kind != TCP {
        s.err.set(0);
        if !e.fixed.get() { e.me.set((NOBODY, e.me.get().1)); }
        let Some(far) = far else { e.far.set(None); s.linked.set(false); return Ok(0) };
        if far.0 == ALL && !e.wide.get() { return Err(13); }
        let from = way(s, far.0)?;
        settled(s)?;
        if !e.fixed.get() { e.me.set((from, e.me.get().1)); }
        e.far.set(Some(far));
        s.linked.set(true);
        s.room.set(s.room.get() + 1);
        return Ok(0);
    }
    if s.backlog.get().is_some() { return Err(106); }
    let now = o.flags.get() & fs::NONBLOCK != 0;
    if !s.linked.get() {
        let far = far.ok_or(97)?;
        if far.0[0] >= 224 { return Err(101); }
        let from = way(s, far.0)?;
        settled_not(s, far.1)?;
        let me = (if e.fixed.get() { e.me.get().0 } else { from }, e.me.get().1);
        // What only exists in here has no way out.
        if me.0[0] == 127 && !is_inside(far.0) { return Err(22); }
        if me == far { return Err(111); }
        if let Some(l) = find(me, far) { if l.conn.borrow().lingering() { drop_line(&l); } else { return Err(99); } }
        let l = line(me, far, e.reuse.get(), Weak::new(), Conn::open(random(), largest(far.0)))?;
        *l.sock.borrow_mut() = Rc::downgrade(s);
        e.me.set(me);
        e.far.set(Some(far));
        *e.line.borrow_mut() = Some(l.clone());
        s.linked.set(true);
        flush(&l);
        settle();
        if now { return Err(115); }
    } else if e.told.get() { return Err(106); }
    else if now && asking(s) { return Err(114); }
    match sock::hold(o, false, s.patience[1].get(), || !asking(s)) { Err(11) => return Err(115), r => r? }
    // Another thread waited for the same connection and was told that it failed, or gave it up.
    if !s.linked.get() { return Err(match s.err.take() { 0 => 103, n => n }); }
    if s.mute.get() && s.deaf.get() && !e.ended.get() && !e.line.borrow().as_ref().is_some_and(|l| l.conn.borrow().is_open()) {
        // It failed. The socket is as good as new.
        renew(s);
        return Err(match s.err.take() { 0 => 103, n => n });
    }
    e.told.set(true);
    Ok(0)
}
fn renew(s: &Sock) {
    let e = end(s);
    e.line.take();
    e.far.set(None);
    let (a, p) = e.me.get();
    e.me.set((if e.fixed.get() { a } else { NOBODY }, if e.bound.get() { p } else { 0 }));
    for c in [&s.linked, &s.mute, &s.deaf] { c.set(false); }
    stir(s);
}
fn asking(s: &Sock) -> bool { end(s).line.borrow().as_ref().is_some_and(|l| { let c = l.conn.borrow(); !c.is_open() && !c.gone() }) }
/// Where an accepted socket's other end is.
pub fn accepted(s: &Sock) -> Name { end(s).told.set(true); pack(end(s).far.get().unwrap_or((NOBODY, 0))) }

pub fn writable(s: &Sock) -> bool {
    let e = end(s);
    if e.kind != TCP { return !e.full.get(); }
    let l = e.line.borrow();
    let Some(l) = &*l else { return true };
    let c = l.conn.borrow();
    c.gone() || s.mute.get() || c.is_open() && c.free() >= 4096
}
pub fn shutdown(s: &Rc<Sock>, hear: bool, speak: bool) -> Res {
    let e = end(s);
    if asking(s) {
        // It is given up, and whoever waits for it hears so.
        if let Some(l) = e.line.borrow().clone() { l.conn.borrow_mut().abort(); flush(&l); }
        s.err.set(104);
        renew(s);
        return Ok(0);
    }
    let nobody = !s.linked.get() && s.backlog.get().is_none();
    if nobody && e.kind == TCP { return Err(107); }
    if hear { s.deaf.set(true); }
    if speak { s.mute.set(true); }
    stir(s);
    if speak && let Some(l) = e.line.borrow().clone() { l.conn.borrow_mut().finish(); flush(&l); }
    settle();
    // A socket for messages is shut all the same.
    if nobody { Err(107) } else { Ok(0) }
}
/// The socket is gone. Its connection says what is left to say.
pub fn close(s: &Sock, unread: bool) {
    let e = end(s);
    SOCKS.get().retain(|o| !core::ptr::eq(o.as_ptr(), s));
    for l in lines() { if core::ptr::eq(l.from.as_ptr(), s) && l.sock.borrow().strong_count() == 0 && !l.conn.borrow().is_open() { l.conn.borrow_mut().abort(); flush(&l); } }
    if let Some(l) = e.line.take() {
        *l.sock.borrow_mut() = Weak::new();
        { let mut c = l.conn.borrow_mut(); if unread || e.linger.get() == [1, 0] { c.abort(); } else { c.leave(arch::now_ns()); } }
        flush(&l);
    }
    settle();
}
/// A connection that was never accepted ends at once.
pub fn unwanted(s: &Sock) { end(s).linger.set([1, 0]); }

// ---- sending ----
pub fn write(o: &OpenRef, s: &Rc<Sock>, v: &sock::Source, dest: Option<Name>, flags: u32) -> Result<usize, i32> {
    let (e, len, now, patience) = (end(s), v.len(), flags & sock::NOW != 0, s.patience[1].get());
    if e.kind == TCP {
        let mut done = 0;
        let r = (|| loop {
            // What went wrong because of these very bytes is for the next call to say.
            if done > 0 && (done == len || s.err.get() != 0) { return Ok(()); }
            if s.err.get() != 0 { return Err(s.err.take()); }
            let l = e.line.borrow().clone().filter(|l| !s.mute.get() && !l.conn.borrow().gone()).ok_or(32)?;
            if done == len { return Ok(()); }
            let ready = || s.err.get() != 0 || s.mute.get() || { let c = l.conn.borrow(); c.gone() || c.is_open() && c.free() >= (len - done).min(4096) };
            if !ready() { sock::hold(o, now, patience, ready)?; continue; }
            let n = (len - done).min(l.conn.borrow().free()).min(65536);
            if mem::tight(n * 4) { return Err(105); }
            let b = v.copy(done, n)?;
            done += l.conn.borrow_mut().write(&b);
            flush(&l);
            settle();
        })();
        return match r {
            Err(_) if done > 0 => Ok(done),
            Err(32) => { if flags & sock::QUIET == 0 { task::cur().raise_own(13); } Err(32) }
            r => r.map(|_| done),
        };
    }
    if s.err.get() != 0 { return Err(s.err.take()); }
    settled(s)?;
    let far = match dest { Some(n) => to(unpack(&n)), None => e.far.get().ok_or(89)? };
    if s.mute.get() { return Err(32); }
    if far.0 == ALL && !e.wide.get() { return Err(13); }
    if far.1 == 0 && e.kind == UDP { return Err(22); }
    let from = if e.me.get().0 != NOBODY { e.me.get().0 } else { way(s, far.0)? };
    if from[0] == 127 && !is_inside(far.0) { return Err(22); }
    if len > LONGEST || !is_inside(far.0) && len > PIECE + if e.kind == ICMP { 8 } else { 0 } { return Err(90); }
    if mem::tight(len * 4) { return Err(105); }
    if !clear(far.0) { e.full.set(true); sock::hold(o, now, patience, || clear(far.0))?; }
    let (b, ip, port) = (v.copy(0, len)?, Ip { from, to: far.0 }, e.me.get().1);
    let f = if e.kind == UDP { wire::udp(&ip, port, far.1, &b) } else {
        // Only questions, and the number that finds the way back is the socket's.
        if b.len() < 8 || b[..2] != [8, 0] { return Err(22); }
        let [h, l] = port.to_be_bytes();
        wire::icmp(&ip, 8, 0, [h, l, b[6], b[7]], &b[8..])
    };
    send(f, far.0);
    settle();
    Ok(len)
}

// ---- connections ----
fn find(me: Place, far: Place) -> Option<Rc<Line>> { OPEN.get().iter().find(|l| l.me == me && l.far == far).cloned() }
fn drop_line(l: &Rc<Line>) { OPEN.get().retain(|o| !Rc::ptr_eq(o, l)); }
/// A new connection. When there are too many, one that only lingers makes room, or else one without a program.
fn line(me: Place, far: Place, reuse: bool, from: Weak<Sock>, conn: Conn) -> Result<Rc<Line>, i32> {
    if mem::tight(65536) { return Err(105); }
    let list = OPEN.get();
    if list.len() >= LINES { let old = list.iter().position(|l| l.conn.borrow().lingering()).or_else(|| list.iter().position(|l| l.conn.borrow().left())).ok_or(105)?; list.remove(old); }
    let l = Rc::new(Line { conn: RefCell::new(conn), me, far, reuse, sock: RefCell::new(Weak::new()), from });
    list.push(l.clone());
    Ok(l)
}
/// Sends all that the connection has to say now. What doesn't fit on the card stays in the connection.
fn flush(l: &Rc<Line>) {
    let room = match l.sock.borrow().upgrade() { Some(s) => s.free(), None => sock::MOST };
    while clear(l.far.0) {
        let Some(o) = l.conn.borrow_mut().out(room, arch::now_ns()) else { break };
        let seg = Seg { from: l.me.1, to: l.far.1, seq: o.seq, ack: o.ack, flags: o.flags, window: o.window, most: o.most, data: &o.data };
        send(wire::tcp(&Ip { from: l.me.0, to: l.far.0 }, &seg), l.far.0);
    }
    if l.conn.borrow().gone() { drop_line(l); }
}
/// The program read something, so there is room for more.
pub fn took(s: &Sock) { let l = end(s).line.borrow().clone(); if let Some(l) = l { flush(&l); settle(); } }
/// Runs from the main loop: sends again what was lost, and what didn't fit before.
pub fn tick() {
    let now = arch::now_ns();
    if core::mem::replace(LOOKED.get(), now / 1_000_000) == now / 1_000_000 { return; }
    if clear(ALL) { for s in SOCKS.get().iter().filter_map(|s| s.upgrade()) { if end(&s).full.take() { s.room.set(s.room.get() + 1); } } }
    for l in lines() { let n = l.conn.borrow_mut().tick(now); heard(&l, n, Vec::new()); flush(&l); }
}
/// Tells the socket what happened to its connection.
fn heard(l: &Rc<Line>, n: News, got: Vec<u8>) {
    if n.opened && l.from.strong_count() > 0 && let Err(()) = arrive(l) { l.conn.borrow_mut().abort(); return; }
    let Some(s) = l.sock.borrow().upgrade() else {
        // Nobody will ever read it, and the other side has to know.
        if !got.is_empty() { l.conn.borrow_mut().abort(); }
        return;
    };
    if !got.is_empty() { s.push(got, Vec::new(), None, 0); }
    if n.ended { end(&s).ended.set(true); s.deaf.set(true); }
    if let Some(e) = n.failed { s.err.set(e); s.deaf.set(true); s.mute.set(true); }
    if n.ended || n.opened || n.failed.is_some() { stir(&s); } else if n.room { s.room.set(s.room.get() + 1); }
}
/// Puts a new connection where the socket that listens can accept it.
fn arrive(l: &Rc<Line>) -> Result<(), ()> {
    let from = l.from.upgrade().filter(|s| !s.closed.get() && s.backlog.get().is_some()).ok_or(())?;
    let s = make(TCP, Kind::Stream, l.me, l.reuse, from.wires.clone()).map_err(|_| ())?;
    let e = end(&s);
    (e.wide.set(end(&from).wide.get()), e.linger.set(end(&from).linger.get()), e.far.set(Some(l.far)));
    *e.options.borrow_mut() = end(&from).options.borrow().clone();
    *e.line.borrow_mut() = Some(l.clone());
    s.linked.set(true);
    *s.home.borrow_mut() = Rc::downgrade(&from);
    *l.sock.borrow_mut() = Rc::downgrade(&s);
    from.pending.borrow_mut().push_back(s);
    from.wrote.set(from.wrote.get() + 1);
    Ok(())
}
pub fn segment(ip: &Ip, seg: &Seg) {
    let (me, far) = ((ip.to, seg.to), (ip.from, seg.from));
    let hello = seg.flags & (SYN | ACK | RST) == SYN;
    // Not taken, so it will be sent again when there may be more memory.
    if mem::tight(seg.data.len() * 2 + 4096) { return; }
    if let Some(l) = find(me, far) {
        if hello && l.conn.borrow().lingering() { drop_line(&l); } else {
            let mut got = Vec::new();
            let n = l.conn.borrow_mut().input(seg, arch::now_ns(), &mut got);
            if n.stray { refuse(ip, seg); }
            heard(&l, n, got);
            return flush(&l);
        }
    }
    let listens = |s: &Rc<Sock>| { let e = end(s); e.kind == TCP && s.backlog.get().is_some() && !s.deaf.get() && clash(e.me.get(), me) };
    if hello && let Some(s) = all().into_iter().filter(listens).max_by_key(|s| end(s).fixed.get()) {
        let half: Vec<Rc<Line>> = OPEN.get().iter().filter(|l| core::ptr::eq(l.from.as_ptr(), Rc::as_ptr(&s)) && !l.conn.borrow().is_open()).cloned().collect();
        // Too many wait already. The other side will try again.
        let (ready, most) = (s.pending.borrow().len(), s.backlog.get().unwrap_or(0));
        if ready > most { return; }
        // The one that has been silent longest makes room, or a few made-up callers would keep everyone else out.
        if ready + half.len() > most && let Some(l) = half.first() { drop_line(l); }
        if let Ok(l) = line(me, far, end(&s).reuse.get(), Rc::downgrade(&s), Conn::answer(random(), largest(far.0), seg)) { flush(&l); }
        return;
    }
    refuse(ip, seg);
}
/// Answers a segment that belongs to no connection.
fn refuse(ip: &Ip, s: &Seg) {
    if s.flags & RST != 0 { return; }
    let len = s.data.len() as u32 + (s.flags & SYN != 0) as u32 + (s.flags & wire::FIN != 0) as u32;
    let (seq, ack, flags) = if s.flags & ACK != 0 { (s.ack, 0, RST) } else { (0, s.seq.wrapping_add(len), RST | ACK) };
    send(wire::tcp(&Ip { from: ip.to, to: ip.from }, &Seg { from: s.to, to: s.from, seq, ack, flags, ..Default::default() }), ip.from);
}

// ---- messages ----
/// Gives a message to the socket it is for. False: there is none.
pub fn datagram(ip: &Ip, from: u16, to: u16, data: &[u8]) -> bool {
    // A socket that has no port yet has the port 0.
    if to == 0 { return false; }
    let far = (ip.from, from);
    let fits = |s: &Rc<Sock>| { let e = end(s); e.kind == UDP && clash(e.me.get(), (ip.to, to)) && e.far.get().is_none_or(|f| f == far) };
    let Some(s) = all().into_iter().filter(fits).max_by_key(|s| { let e = end(s); (e.far.get().is_some(), e.me.get().0 != NOBODY) }) else { return false };
    give(&s, data, far);
    true
}
fn give(s: &Sock, data: &[u8], far: Place) { if !s.deaf.get() && s.takes(data.len()) && !mem::tight(data.len() * 2) { s.push(data.to_vec(), Vec::new(), Some(pack(far)), 0); } }
/// The answer to a question from an echo socket.
pub fn echoed(ip: &Ip, b: &[u8]) {
    let id = u16::from_be_bytes([b[4], b[5]]);
    if let Some(s) = all().iter().find(|s| { let e = end(s); e.kind == ICMP && id != 0 && e.me.get().1 == id && e.far.get().is_none_or(|f| f.0 == ip.from) }) { give(s, b, (ip.from, 0)); }
}
/// Something this computer sent couldn't be delivered.
pub fn undelivered(why: u8, kind: u8, me: Place, far: Place, seq: u32) {
    let e = match why { 0 | 6 => 101, 3 => 111, 4 => return, _ => 113 };
    if kind == TCP {
        // Only for a connection that hasn't begun: later, the other side is known to be there. Whoever says so has seen its number.
        if let Some(l) = find(me, far).filter(|l| l.from.strong_count() == 0 && l.conn.borrow().asked(seq)) { l.conn.borrow_mut().abort(); heard(&l, News { failed: Some(e), ..Default::default() }, Vec::new()); flush(&l); }
    } else if kind == UDP && let Some(s) = all().iter().find(|s| { let e = end(s); e.kind == UDP && e.me.get() == me && e.far.get() == Some(far) }) { s.err.set(e); stir(s); }
}

// ---- options ----
/// Options that are kept and given back but change nothing here: a level, a number and the value at first.
const KEPT: &[(u32, u32, u32)] = &[(1, 9, 0), (0, 1, 0), (0, 2, 64), (0, 6, 0), (0, 7, 0), (0, 8, 0), (0, 10, 1), (0, 11, 0), (0, 12, 0), (0, 13, 0), (0, 15, 0), (0, 24, 0), (0, 33, 1), (0, 34, 1),
    (6, 1, 0), (6, 3, 0), (6, 4, 7200), (6, 5, 75), (6, 6, 9), (6, 7, 6), (6, 8, 60), (6, 9, 0), (6, 10, 0), (6, 12, 1), (6, 18, 0), (6, 25, 0)];
/// None: it is one of those every socket has.
pub fn set_option(s: &Sock, level: u32, what: u32, a: u64, len: u64) -> Option<Result<(), i32>> {
    let (e, len) = (end(s), len as u32 as usize);
    let v = || -> Result<u32, i32> { if len >= 4 { mem::get(a) } else if len > 0 && level == 0 { Ok(mem::user(a, 1)?[0] as u32) } else { Err(22) } };
    Some(match (level, what) {
        (1, 2) => v().map(|v| e.reuse.set(v != 0)),
        (1, 6) => v().map(|v| e.wide.set(v != 0)),
        (1, 13) => if len < 8 { Err(22) } else { mem::get::<[u32; 2]>(a).map(|[on, t]| e.linger.set([(on != 0) as u32, t])) },
        (1, 9) | (0, _) | (6, _) if (level != 6 || e.kind == TCP) && KEPT.iter().any(|k| (k.0, k.1) == (level, what)) => v().map(|v| {
            // The two lowest bits of the kind of service belong to the connection.
            let v = if (level, what, e.kind) == (0, 1, TCP) { v & !3 } else { v };
            e.options.borrow_mut().insert((level, what), v); }),
        (1, 9) => Ok(()),
        (1, _) => return None,
        _ => Err(92),
    })
}
pub fn option(s: &Sock, level: u32, what: u32) -> Option<Result<Vec<u8>, i32>> {
    let (e, one) = (end(s), |n: u32| Ok(n.to_le_bytes().to_vec()));
    Some(match (level, what) {
        (1, 2) => one(e.reuse.get() as u32),
        (1, 6) => one(e.wide.get() as u32),
        (1, 13) => Ok(e.linger.get().iter().flat_map(|n| n.to_le_bytes()).collect()),
        (1, 38) => one(e.kind as u32),
        (1, 39) => one(2),
        (6, _) if e.kind != TCP => Err(95),
        (6, 2) => one(e.line.borrow().as_ref().map_or(536, |l| l.conn.borrow().largest() as u32)),
        (0 | 1 | 6, _) if let Some(k) = KEPT.iter().find(|k| (k.0, k.1) == (level, what)) => one(e.options.borrow().get(&(level, what)).copied().unwrap_or(k.2)),
        (1, _) => return None,
        (0 | 6, _) => Err(92),
        _ => Err(95),
    })
}
