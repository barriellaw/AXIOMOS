//! The network: this computer's address, which way a packet goes, and what happens to one that arrives.
//!
//! `dev::poll` runs this from the main loop, where there is no current task: nothing here may ask for one.
//! Packets from one program here to another wait in `inside` and are handled one after the other, never by
//! calling back in, because a kernel stack is small.
use alloc::{collections::VecDeque, format, vec::Vec};
use crate::{arch::{self, Global}, fs, log, log_passing};
use wire::{ALL, Addr, Ip, Mac, Seen};

mod card;
pub mod inet;
pub mod tcp;
pub mod wire;

const NOBODY: Addr = [0; 4];
pub const HERE: Addr = [127, 0, 0, 1];
/// How long start-up waits for the network in all.
const PATIENCE: u64 = 1_000_000_000;
const NEIGHBOURS: usize = 16;

/// How long a neighbour is taken to be where it was, and how long an answer to asking again counts.
const FRESH: u64 = 60_000_000_000;
const ANSWER: u64 = 1_000_000_000;

/// A computer on the same cable. Without `mac` it hasn't answered yet. `asked` is when it was last asked, 0 once it answered.
struct Neighbour { addr: Addr, mac: Option<Mac>, asked: u64, seen: u64 }
impl Neighbour {
    fn new(addr: Addr) -> Neighbour { Neighbour { addr, mac: None, asked: arch::now_ns(), seen: 0 } }
    /// Whether an answer is expected. Any other may come from someone who wants to be taken for this neighbour.
    fn expected(&self) -> bool { self.asked != 0 && arch::now_ns() - self.asked < ANSWER }
}
struct Net { card: Option<card::Card>, addr: Addr, mask: Addr, router: Addr, near: Vec<Neighbour>, held: VecDeque<(Addr, Vec<u8>)>, inside: VecDeque<Vec<u8>>, bytes: (u64, u64) }
static NET: Global<Net> = Global::new(Net { card: None, addr: NOBODY, mask: NOBODY, router: NOBODY, near: Vec::new(), held: VecDeque::new(), inside: VecDeque::new(), bytes: (0, 0) });

/// The address, if there is a network, and the bytes received and sent.
pub fn state() -> (Option<Addr>, u64, u64) { let n = NET.get(); ((n.addr != NOBODY).then_some(n.addr), n.bytes.0, n.bytes.1) }
pub fn is_inside(a: Addr) -> bool { a[0] == 127 || a == NET.get().addr && a != NOBODY }
pub fn dotted(a: Addr) -> alloc::string::String { format!("{}.{}.{}.{}", a[0], a[1], a[2], a[3]) }
/// The address to send from. None: there is no way there.
pub fn source(to: Addr) -> Option<Addr> { let n = NET.get(); if to[0] == 127 { Some(HERE) } else { (n.addr != NOBODY && (is_inside(to) || to == ALL || next(to) != NOBODY)).then_some(n.addr) } }
/// Who gets a packet for there first: the computer itself if it is on this cable, or else the gateway, if there is one.
fn next(to: Addr) -> Addr { let n = NET.get(); if (0..4).all(|i| to[i] & n.mask[i] == n.addr[i] & n.mask[i]) { to } else { n.router } }
/// Whether a packet to there can go out now.
pub fn clear(to: Addr) -> bool { is_inside(to) || NET.get().card.as_mut().is_none_or(|c| c.free()) }

/// Sends a frame that `wire` built. False: the card has no room now.
pub fn send(mut frame: Vec<u8>, to: Addr) -> bool {
    let (inside, next) = (is_inside(to), next(to));
    let n = NET.get();
    if inside { n.inside.push_back(frame); return true; }
    if next == NOBODY && to != ALL { return true; }
    let Some(card) = &mut n.card else { return true };
    let mac = if to == ALL { Some(wire::EVERYONE) } else { n.near.iter().find(|m| m.addr == next).and_then(|m| m.mac) };
    let Some(mac) = mac else {
        if let Some(m) = n.near.iter_mut().find(|m| m.addr == next) { m.asked = arch::now_ns(); } else {
            // Anyone can make up neighbours, and AXIOM would forget the real ones for them. So those who never answered go first, and the router never.
            if n.near.len() == NEIGHBOURS {
                let i = n.near.iter().position(|m| m.mac.is_none() && m.addr != n.router).or_else(|| n.near.iter().position(|m| m.addr != n.router)).unwrap_or(0);
                let old = n.near.remove(i);
                n.held.retain(|h| h.0 != old.addr);
            }
            n.near.push(Neighbour::new(next));
        }
        if n.held.len() == NEIGHBOURS { n.held.pop_front(); }
        n.held.push_back((next, frame));
        return card.send(&wire::arp(true, card.mac, n.addr, [0; 6], next));
    };
    // It may have a new card by now. Until it says so, the old place is good enough.
    let now = arch::now_ns();
    if let Some(m) = n.near.iter_mut().find(|m| m.addr == next && now - m.seen >= FRESH && now - m.asked >= ANSWER) { m.asked = now; card.send(&wire::arp(true, card.mac, n.addr, [0; 6], next)); }
    wire::label(&mut frame, mac, card.mac);
    let ok = card.send(&frame);
    if ok { n.bytes.1 += frame.len() as u64; }
    ok
}

/// Handles what arrived, and everything that follows from it here. True: there is more to do at once.
pub fn poll() -> bool {
    let mut busy = false;
    for _ in 0..256 {
        let Some(f) = NET.get().card.as_mut().and_then(|c| c.receive()) else { break };
        busy = true;
        arrived(&f);
    }
    settle();
    inet::tick();
    settle();
    busy || !NET.get().inside.is_empty()
}
/// Handles the packets that programs here sent each other. It stops after many, so that two ends that
/// never agree can't keep the kernel here; `poll` goes on with the rest.
pub fn settle() { for _ in 0..4096 { let Some(f) = NET.get().inside.pop_front() else { return }; packet(&f[wire::HEAD..], wire::read_ip(&f[wire::HEAD..])); } }

fn arrived(f: &[u8]) {
    let n = NET.get();
    n.bytes.0 += f.len() as u64;
    let Some(card) = &mut n.card else { return };
    if f.len() < wire::HEAD || f[..6] != card.mac && f[..6] != wire::EVERYONE { return; }
    match wire::read(f) {
        Seen::Arp(a) => {
            if a.ask && a.to == n.addr && n.addr != NOBODY { card.send(&wire::arp(false, card.mac, n.addr, a.mac, a.from)); }
            // Only who was asked is believed.
            if let Some(m) = n.near.iter_mut().find(|m| m.addr == a.from && !a.ask && m.expected()) {
                (m.mac, m.asked, m.seen) = (Some(a.mac), 0, arch::now_ns());
                let (now, later) = core::mem::take(&mut n.held).into_iter().partition(|h| h.0 == a.from);
                n.held = later;
                let now: VecDeque<(Addr, Vec<u8>)> = now;
                for (_, mut f) in now { wire::label(&mut f, a.mac, card.mac); if card.send(&f) { n.bytes.1 += f.len() as u64; } }
            }
        }
        Seen::Other => {}
        s @ (Seen::Icmp(ip, _) | Seen::Udp(ip, ..) | Seen::Tcp(ip, _)) => {
            // Nobody outside can be this computer, or everybody.
            if ip.to != n.addr || is_inside(ip.from) || ip.from == NOBODY || ip.from[0] >= 224 { return; }
            packet(&f[wire::HEAD..], s);
        }
    }
}
/// A packet for this computer, from outside or inside.
fn packet(whole: &[u8], s: Seen) {
    match s {
        Seen::Icmp(ip, b) => match b[0] {
            8 if b[1] == 0 => { send(wire::icmp(&Ip { from: ip.to, to: ip.from }, 0, 0, b[4..8].try_into().unwrap(), &b[8..]), ip.from); }
            0 => inet::echoed(&ip, b),
            // Only who sent something can be told that it was lost, and nobody outside knows what is lost in here.
            _ => if let Some((why, kind, from, to, seq)) = wire::undelivered(b).filter(|l| l.2.0 == ip.to && (is_inside(ip.from) || !is_inside(l.3.0))) { inet::undelivered(why, kind, from, to, seq); }
        },
        Seen::Udp(ip, from, to, data) => if !inet::datagram(&ip, from, to, data) { send(wire::icmp(&Ip { from: ip.to, to: ip.from }, 3, 3, [0; 4], &whole[..whole.len().min(28)]), ip.from); },
        Seen::Tcp(ip, seg) => inet::segment(&ip, &seg),
        Seen::Arp(_) | Seen::Other => {}
    }
}

/// Finds the card and asks for an address. This waits on the spot, like the disks do: programs find the
/// network ready, and `/etc/resolv.conf` is there before `save` looks at what the files are like.
pub fn init() {
    let Some(card) = card::open() else { log!("[axiom] no network card"); return };
    let (end, mac) = (arch::now_ns() + PATIENCE, card.mac);
    NET.get().card = Some(card);
    let mut id = [0; 4];
    crate::random::fill(&mut id);
    let id = u32::from_ne_bytes(id);
    let ask = |offered: Option<(Addr, Addr)>, kind: u8| {
        let f = wire::udp(&Ip { from: NOBODY, to: ALL }, 68, 67, &wire::dhcp(mac, id, offered));
        wait(end - PATIENCE / 2, || { send(f.clone(), ALL); }, |f| match wire::read(f) { Seen::Udp(_, 67, 68, b) => wire::lease(b, mac, id).filter(|l| l.kind == kind), _ => None })
    };
    let given = ask(None, wire::OFFER).and_then(|l| ask(Some((l.addr, l.server)), wire::GIVEN)).filter(|l| l.addr != NOBODY && l.addr[0] != 127 && l.addr[0] < 224);
    // QEMU always gives these.
    let l = given.unwrap_or(wire::Lease { addr: [10, 0, 2, 15], mask: [255, 255, 255, 0], router: [10, 0, 2, 2], names: [10, 0, 2, 3], ..Default::default() });
    let n = NET.get();
    (n.addr, n.mask, n.router) = (l.addr, l.mask, l.router);
    if l.names != NOBODY { fs::put("/etc/resolv.conf", format!("nameserver {}\n", dotted(l.names)).into_bytes()); }
    let guess = if given.is_some() { "" } else { " (nobody gave an address, so this is a guess)" };
    if l.router == NOBODY { return log_passing!("[axiom] network: {}{guess}, no gateway", dotted(l.addr)); }
    // Asking where it is does for an answer. Not every network lets an echo through.
    n.near.push(Neighbour::new(l.router));
    let answers = wait(end, || { if let Some(c) = &mut NET.get().card { c.send(&wire::arp(true, mac, l.addr, [0; 6], l.router)); } }, |f| { arrived(f); NET.get().near.iter().any(|m| m.mac.is_some()).then_some(()) });
    log_passing!("[axiom] network: {}{guess}, gateway {}", dotted(l.addr), if answers.is_some() { "answers" } else { "doesn't answer" });
}
/// Says something again and again until `f` finds the answer in a frame.
fn wait<T>(end: u64, say: impl Fn(), f: impl Fn(&[u8]) -> Option<T>) -> Option<T> {
    let mut again = 0;
    loop {
        let now = arch::now_ns();
        if now >= end { return None; }
        if now >= again { say(); again = now + PATIENCE / 5; }
        while let Some(b) = NET.get().card.as_mut().and_then(|c| c.receive()) { if let Some(t) = f(&b) { return Some(t); } }
        core::hint::spin_loop();
    }
}
