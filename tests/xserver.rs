//! Talks to the X11 display server's core the way programs do, byte by byte. No virtual computer is needed: the server
//! and this test use the same files, and the desktop here only writes down what it is told.
#[path = "../system/userland/src/bin/xserver/draw.rs"]
#[allow(dead_code)]
mod draw;
#[path = "../system/userland/src/bin/xserver/input.rs"]
#[allow(dead_code)]
mod input;
#[path = "../system/userland/src/bin/xserver/proto.rs"]
#[allow(dead_code)]
mod proto;
#[path = "../system/userland/src/bin/xserver/tree.rs"]
#[allow(dead_code)]
mod tree;
use std::collections::BTreeMap;
use tree::{Desktop, Server};

// ---- a desktop that remembers ----
#[derive(Default, Clone)]
struct Win { title: String, w: u16, h: u16, menu: Option<(u64, i32, i32)>, px: Vec<u32>, paints: usize }
impl Win { fn at(&self, x: usize, y: usize) -> u32 { self.px[y * self.w as usize + x] } }
#[derive(Default)]
struct Desk { wins: BTreeMap<u64, Win>, next: u64, full: bool }
impl Desktop for Desk {
    fn create(&mut self, title: &str, w: u16, h: u16, menu: Option<(u64, i32, i32)>) -> Option<u64> {
        if self.full { return None; }
        self.next += 1;
        self.wins.insert(self.next, Win { title: title.into(), w, h, menu, ..Default::default() });
        Some(self.next)
    }
    fn size(&mut self, win: u64, w: u16, h: u16) -> bool { let v = self.wins.get_mut(&win).unwrap(); (v.w, v.h) = (w, h); true }
    fn paint(&mut self, win: u64, px: &[u32]) { let v = self.wins.get_mut(&win).unwrap(); assert_eq!(px.len(), v.w as usize * v.h as usize); v.px = px.to_vec(); v.paints += 1; }
    fn title(&mut self, win: u64, t: &str) { self.wins.get_mut(&win).unwrap().title = t.into(); }
    fn close(&mut self, win: u64) { self.wins.remove(&win).unwrap(); }
}
type S = Server<Desk>;
fn font() -> &'static [u8] {
    static F: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    F.get_or_init(|| std::fs::read(axiom_host::MONO).unwrap())
}
fn server() -> S { Server::new(Desk::default(), (1280, 800), font()) }

// ---- a program ----
/// Builds a request: its number, the byte after that, and what follows.
struct Q(Vec<u8>);
fn q(op: u8, d: u8) -> Q { Q(vec![op, d, 0, 0]) }
impl Q {
    fn b(mut self, v: &[u8]) -> Q { self.0.extend(v); self }
    fn h(self, v: u16) -> Q { self.b(&v.to_le_bytes()) }
    fn i(self, v: i16) -> Q { self.b(&v.to_le_bytes()) }
    fn w(self, v: u32) -> Q { self.b(&v.to_le_bytes()) }
    fn hs(self, v: &[i16]) -> Q { v.iter().fold(self, |q, v| q.i(*v)) }
    fn ws(self, v: &[u32]) -> Q { v.iter().fold(self, |q, v| q.w(*v)) }
    fn done(mut self) -> Vec<u8> {
        while self.0.len() % 4 != 0 { self.0.push(0); }
        let n = (self.0.len() / 4) as u16;
        self.0[2..4].copy_from_slice(&n.to_le_bytes());
        self.0
    }
}
const HELLO: [u8; 12] = [b'l', 0, 11, 0, 0, 0, 0, 0, 0, 0, 0, 0];
const ROOT: u32 = 0x10;
fn u16at(b: &[u8], i: usize) -> u16 { u16::from_le_bytes([b[i], b[i + 1]]) }
fn u32at(b: &[u8], i: usize) -> u32 { u32::from_le_bytes(b[i..i + 4].try_into().unwrap()) }
fn i16at(b: &[u8], i: usize) -> i16 { u16at(b, i) as i16 }
struct P { who: u32, base: u32, next: u32 }
impl P {
    fn new(s: &mut S) -> P {
        let who = s.connect().unwrap();
        assert!(s.feed(who, &HELLO));
        let r: Vec<u8> = s.output(who).drain(..).collect();
        assert_eq!(r[0], 1);
        P { who, base: u32at(&r, 12), next: 0 }
    }
    fn id(&mut self) -> u32 { self.next += 1; self.base + self.next }
    fn say(&self, s: &mut S, q: Q) { assert!(s.feed(self.who, &q.done())); }
    /// Everything waiting for this program: replies, events and errors, one by one.
    fn hear(&self, s: &mut S) -> Vec<Vec<u8>> {
        let b: Vec<u8> = s.output(self.who).drain(..).collect();
        let (mut out, mut at) = (vec![], 0);
        while at < b.len() { let n = 32 + if b[at] == 1 { u32at(&b, at + 4) as usize * 4 } else { 0 }; out.push(b[at..at + n].to_vec()); at += n; }
        out
    }
    fn ask(&self, s: &mut S, q: Q) -> Vec<u8> { self.say(s, q); let r = self.hear(s); r.into_iter().find(|r| r[0] <= 1).expect("no answer") }
    /// The error number a request gets, or 0. A question follows it, so that silence is told from slowness.
    fn error(&self, s: &mut S, q: Q) -> u8 { self.hear(s); self.say(s, q); self.say(s, self::q(43, 0)); let r = self.hear(s); let e = r.iter().find(|r| r[0] == 0).map_or(0, |r| r[1]); e }
    fn fine(&self, s: &mut S, q: Q) { let op = q.0[0]; assert_eq!(self.error(s, q), 0, "request {op}"); }
    fn window(&mut self, s: &mut S, parent: u32, r: [i16; 4], mask: u32, values: &[u32]) -> u32 {
        let id = self.id();
        self.fine(s, q(1, 0).w(id).w(parent).hs(&r).h(0).h(1).w(0).w(mask).ws(values));
        id
    }
    fn map(&self, s: &mut S, w: u32) { self.say(s, q(8, 0).w(w)); }
    fn gc(&mut self, s: &mut S, on: u32, mask: u32, values: &[u32]) -> u32 { let id = self.id(); self.fine(s, q(55, 0).w(id).w(on).w(mask).ws(values)); id }
    fn atom(&self, s: &mut S, name: &str) -> u32 { u32at(&self.ask(s, q(16, 0).h(name.len() as u16).h(0).b(name.as_bytes())), 8) }
    fn set(&self, s: &mut S, how: u8, w: u32, name: u32, kind: u32, format: u8, v: &[u8]) { self.fine(s, q(18, how).w(w).w(name).w(kind).b(&[format, 0, 0, 0]).w((v.len() / (format as usize / 8)) as u32).b(v)); }
}
fn only(s: &S) -> &Win { assert_eq!(s.desk.wins.len(), 1); s.desk.wins.values().next().unwrap() }
fn kinds(e: &[Vec<u8>]) -> Vec<u8> { e.iter().map(|e| e[0] & 127).collect() }
/// What a window is told: its own changes, exposes and keys, and so on.
const EXPOSE: u32 = 1 << 15;
const STRUCTURE: u32 = 1 << 17;
const SUBSTRUCTURE: u32 = 1 << 19;
const PROPERTY: u32 = 1 << 22;
const BACK: u32 = 2;
const EVENTS: u32 = 1 << 11;
const OVERRIDE: u32 = 1 << 9;

// ---- connecting ----
#[test]
fn a_program_is_let_in() {
    let mut s = server();
    let who = s.connect().unwrap();
    // One byte at a time, with something to prove who it is, which isn't looked at.
    let mut hello = HELLO.to_vec();
    (hello[6], hello[8]) = (5, 2);
    hello.extend(b"MAGIC\0\0\0ab\0\0");
    for (i, b) in hello.iter().enumerate() { assert!(s.output(who).is_empty(), "{i}"); assert!(s.feed(who, &[*b])); }
    let r: Vec<u8> = s.output(who).drain(..).collect();
    assert_eq!((r[0], u16at(&r, 2), u16at(&r, 4), u16at(&r, 6) as usize * 4 + 8), (1, 11, 0, r.len()));
    assert_eq!((u32at(&r, 16), u16at(&r, 26)), (0x1F_FFFF, 65535));
    assert_eq!(u32at(&r, 12) & 0x1F_FFFF, 0);
    let (vendor, formats) = (u16at(&r, 24) as usize, r[29] as usize);
    assert_eq!((vendor, r[28], &r[30..36], &r[40..45]), (5, 1, &[0, 0, 32, 32, 8, 255][..], &b"AXIOM"[..]));
    let f: Vec<_> = r[48..48 + formats * 8].chunks(8).map(|f| (f[0], f[1], f[2])).collect();
    assert_eq!(f, [(1, 1, 32), (24, 32, 32), (32, 32, 32)]);
    let c = &r[48 + formats * 8..];
    assert_eq!((u32at(c, 0), u16at(c, 20), u16at(c, 22), c[38], c[39]), (ROOT, 1280, 800, 24, 3));
    // The first depth has the only visual: true colour.
    assert_eq!((c[40], u16at(c, 42)), (24, 1));
    let v = &c[48..];
    assert_eq!((u32at(v, 0), v[4], v[5], u32at(v, 8), u32at(v, 12), u32at(v, 16)), (u32at(c, 32), 4, 8, 0xFF0000, 0xFF00, 0xFF));
    // Numbers for its own things don't overlap with another's.
    let (a, b) = (P::new(&mut s), P::new(&mut s));
    assert!(a.base != b.base && a.base >= 0x20_0000);
}
#[test]
fn other_byte_orders_and_versions_are_refused() {
    for (at, v, why) in [(0, b'B', "big-endian programs are not supported"), (2, 12, "only version 11 is spoken here")] {
        let mut s = server();
        let who = s.connect().unwrap();
        let mut h = HELLO;
        h[at] = v;
        if v == b'B' { h[2..4].copy_from_slice(&[0, 11]); }
        assert!(!s.feed(who, &h));
        let r: Vec<u8> = s.output(who).drain(..).collect();
        assert_eq!((r[0], r[1] as usize, &r[8..8 + why.len()]), (0, why.len(), why.as_bytes()));
        // The numbers in it are in the order the program reads.
        assert_eq!(if v == b'B' { u16::from_be_bytes([r[6], r[7]]) } else { u16at(&r, 6) } as usize * 4 + 8, r.len());
    }
}

// ---- one window ----
#[test]
fn a_window_is_shown_and_painted() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let w = p.window(&mut s, ROOT, [0, 0, 300, 200], BACK | EVENTS, &[0x112233, EXPOSE | STRUCTURE]);
    assert!(s.desk.wins.is_empty());
    p.map(&mut s, w);
    s.flush();
    assert_eq!((only(&s).w, only(&s).h, only(&s).at(0, 0), only(&s).at(299, 199)), (300, 200, 0x112233, 0x112233));
    let e = p.hear(&mut s);
    let e: Vec<_> = e.iter().filter(|e| e[0] != 22).collect();
    assert_eq!(e.iter().map(|e| e[0]).collect::<Vec<_>>(), [19, 12]);
    assert_eq!((u32at(e[1], 4), u16at(e[1], 8), u16at(e[1], 10), u16at(e[1], 12), u16at(e[1], 14), u16at(e[1], 16)), (w, 0, 0, 300, 200, 0));
    let g = p.gc(&mut s, w, 4, &[0x2060C0]);
    p.fine(&mut s, q(70, 0).w(w).w(g).hs(&[10, 20, 30, 40, 290, 190, 50, 50]));
    // A picture three wide and two high: 24 bits of colour, 32 bits of room.
    p.fine(&mut s, q(72, 2).w(w).w(g).h(3).h(2).hs(&[100, 100]).b(&[0, 24, 0, 0]).ws(&[1, 2, 3, 0xFF00_0004, 5, 6]));
    let before = only(&s).paints;
    s.flush();
    s.flush();
    let v = only(&s);
    assert_eq!((v.paints, v.at(9, 20), v.at(10, 20), v.at(39, 59), v.at(40, 59), v.at(299, 199)), (before + 1, 0x112233, 0x2060C0, 0x2060C0, 0x112233, 0x2060C0));
    assert_eq!([(99, 100), (100, 100), (102, 100), (100, 101), (102, 101), (103, 101)].map(|(x, y)| v.at(x, y)), [0x112233, 1, 3, 4, 6, 0x112233]);
    // Taking it off the screen closes it, and it can come back.
    p.fine(&mut s, q(10, 0).w(w));
    assert!(s.desk.wins.is_empty());
    p.map(&mut s, w);
    s.flush();
    assert_eq!(only(&s).at(10, 20), 0x112233);
    // The program ends.
    s.gone(p.who);
    assert!(s.desk.wins.is_empty());
}
#[test]
fn a_desktop_without_room_is_an_error() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let w = p.window(&mut s, ROOT, [0, 0, 30, 20], 0, &[]);
    s.desk.full = true;
    assert_eq!(p.error(&mut s, q(8, 0).w(w)), 11);
    s.desk.full = false;
    assert_eq!(p.error(&mut s, q(8, 0).w(w)), 0);
    assert_eq!(s.desk.wins.len(), 1);
}
#[test]
fn requests_arrive_in_pieces_and_may_be_long() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let w = p.window(&mut s, ROOT, [0, 0, 300, 200], 0, &[]);
    p.map(&mut s, w);
    let g = p.gc(&mut s, w, 4, &[0xAA]);
    let r = q(70, 0).w(w).w(g).hs(&[0, 0, 5, 5]).done();
    for b in r.chunks(3) { assert!(s.feed(p.who, b)); }
    s.flush();
    assert_eq!((only(&s).at(4, 4), only(&s).at(5, 5)), (0xAA, 0));
    // The long form, which has to be asked for. A length of 0 is otherwise wrong.
    let long = |q: Q| { let mut v = q.done(); let n = v.len() as u32 / 4 + 1; v[2..4].fill(0); v.splice(4..4, n.to_le_bytes()); v };
    p.hear(&mut s);
    assert!(s.feed(p.who, &[43, 0, 0, 0]));
    assert_eq!(p.hear(&mut s)[0][..2], [0, 16]);
    let r = p.ask(&mut s, q(98, 0).h(12).h(0).b(b"BIG-REQUESTS"));
    assert_eq!((r[8], r[9] >= 128), (1, true));
    let r = p.ask(&mut s, q(r[9], 0));
    assert_eq!(u32at(&r, 8), 4 << 20);
    assert!(s.feed(p.who, &long(q(70, 0).w(w).w(g).hs(&[0, 0, 9, 9]))));
    s.flush();
    assert_eq!(only(&s).at(8, 8), 0xAA);
    let r = p.ask(&mut s, q(98, 0).h(6).h(0).b(b"RENDER"));
    assert_eq!(r[8], 0);
    // More than 16 MB.
    assert!(!s.feed(p.who, &[70, 0, 0, 0, 1, 0, 0x40, 0]));
}
