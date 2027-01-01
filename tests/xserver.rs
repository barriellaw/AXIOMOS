//! Talks to the X11 display server's core the way programs do, byte by byte. No virtual computer is needed: the server
//! and this test use the same files, and the desktop here only writes down what it is told.
#[path = "../system/userland/src/bin/xserver/clip.rs"]
#[allow(dead_code)]
mod clip;
#[path = "../system/userland/src/bin/xserver/draw.rs"]
#[allow(dead_code)]
mod draw;
#[path = "../system/userland/src/bin/xserver/input.rs"]
#[allow(dead_code)]
mod input;
#[path = "../system/keys.rs"]
#[allow(dead_code)]
mod keys;
#[path = "../system/userland/src/bin/xserver/proto.rs"]
#[allow(dead_code)]
mod proto;
#[path = "../system/userland/src/bin/xserver/present.rs"]
#[allow(dead_code)]
mod present;
#[path = "../system/userland/src/bin/xserver/randr.rs"]
#[allow(dead_code)]
mod randr;
#[path = "../system/userland/src/bin/xserver/tree.rs"]
#[allow(dead_code)]
mod tree;
#[path = "../system/userland/src/bin/xserver/xi.rs"]
#[allow(dead_code)]
mod xi;
#[path = "../system/userland/src/bin/xserver/xkb.rs"]
#[allow(dead_code)]
mod xkb;
use std::collections::BTreeMap;
use proto::{PRESENT, RANDR, XKB};
use tree::{Desktop, MAKERS, Server};

// ---- a desktop that remembers ----
#[derive(Default, Clone)]
struct Win { title: String, w: u16, h: u16, menu: Option<(u64, i32, i32)>, px: Vec<u32>, paints: usize }
impl Win { fn at(&self, x: usize, y: usize) -> u32 { self.px[y * self.w as usize + x] } }
#[derive(Default)]
struct Desk { wins: BTreeMap<u64, Win>, next: u64, full: bool, /** AXIOM's clipboard: how often it changed, and the text. */ clip: (u64, String), no_room: bool, /** Which windows were brought forward. */ raised: Vec<u64>, /** For which process each window is. */ whose: Vec<(u64, i32)>, /** Who started which process, and how often that was asked. */ family: BTreeMap<i32, i32>, asked: std::cell::Cell<u32> }
impl Desktop for Desk {
    fn create(&mut self, title: &str, w: u16, h: u16, menu: Option<(u64, i32, i32)>) -> Option<u64> {
        if self.full { return None; }
        self.next += 1;
        self.wins.insert(self.next, Win { title: title.into(), w, h, menu, ..Default::default() });
        Some(self.next)
    }
    fn is_for(&mut self, win: u64, process: i32) { self.whose.push((win, process)); }
    fn raise(&mut self, win: u64) { assert!(self.wins.contains_key(&win)); self.raised.push(win); }
    fn size(&mut self, win: u64, w: u16, h: u16) -> bool { let v = self.wins.get_mut(&win).unwrap(); (v.w, v.h) = (w, h); true }
    fn paint(&mut self, win: u64, px: &[u32]) { let v = self.wins.get_mut(&win).unwrap(); assert_eq!(px.len(), v.w as usize * v.h as usize); v.px = px.to_vec(); v.paints += 1; }
    fn title(&mut self, win: u64, t: &str) { self.wins.get_mut(&win).unwrap().title = t.into(); }
    fn close(&mut self, win: u64) { self.wins.remove(&win).unwrap(); }
    fn copied(&mut self) -> (u64, usize) { (self.clip.0, self.clip.1.len()) }
    fn text(&mut self) -> Option<String> { Some(self.clip.1.clone()) }
    fn makers(&self, process: i32) -> Vec<i32> { self.asked.set(self.asked.get() + 1); std::iter::successors(Some(process), |p| self.family.get(p).copied()).take(MAKERS).collect() }
    fn copy(&mut self, text: &str) -> Option<u64> { if self.no_room && !text.is_empty() { return None; } assert!(text.len() <= 1 << 20); self.clip = (self.clip.0 + 1, text.into()); Some(self.clip.0) }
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
        while at < b.len() { let n = 32 + if b[at] == 1 || b[at] & 127 == 35 { u32at(&b, at + 4) as usize * 4 } else { 0 }; out.push(b[at..at + n].to_vec()); at += n; }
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

// ---- windows, names and events ----
#[test]
fn windows_lie_inside_and_on_top_of_each_other() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let top = p.window(&mut s, ROOT, [0, 0, 100, 80], BACK, &[0x10]);
    let a = p.window(&mut s, top, [10, 10, 30, 30], BACK, &[0xA]);
    let b = p.window(&mut s, top, [20, 20, 30, 30], BACK, &[0xB]);
    // Sticks out of `a` on every side.
    let c = p.window(&mut s, a, [-5, -5, 100, 100], BACK, &[0xC]);
    p.fine(&mut s, q(9, 0).w(top));
    p.map(&mut s, top);
    s.flush();
    let see = |s: &S, l: &[(usize, usize)]| l.iter().map(|(x, y)| only(s).at(*x, *y)).collect::<Vec<_>>();
    // `c` isn't shown yet: only the children of `top` were.
    assert_eq!(see(&s, &[(9, 9), (10, 10), (19, 19), (20, 20), (49, 49), (50, 50)]), [0x10, 0xA, 0xA, 0xB, 0xB, 0x10]);
    p.map(&mut s, c);
    s.flush();
    assert_eq!(see(&s, &[(9, 9), (10, 10), (19, 39), (20, 20), (40, 15)]), [0x10, 0xC, 0xC, 0xB, 0x10]);
    // Drawing on the parent leaves its children alone, unless it asks for them.
    let g = p.gc(&mut s, top, 4, &[0xF]);
    p.fine(&mut s, q(70, 0).w(top).w(g).hs(&[0, 0, 100, 80]));
    s.flush();
    assert_eq!(see(&s, &[(9, 9), (10, 10), (20, 20), (60, 60)]), [0xF, 0xC, 0xB, 0xF]);
    let g = p.gc(&mut s, top, 4 | 1 << 15, &[0xE, 1]);
    p.fine(&mut s, q(70, 0).w(top).w(g).hs(&[0, 0, 100, 80]));
    s.flush();
    assert_eq!(see(&s, &[(9, 9), (10, 10), (20, 20)]), [0xE; 3]);
    // On top, away, and back: what comes into sight gets its background.
    p.fine(&mut s, q(12, 0).w(a).h(64).h(0).w(0));
    s.flush();
    assert_eq!(see(&s, &[(20, 20), (39, 39), (40, 40)]), [0xC, 0xC, 0xE]);
    p.fine(&mut s, q(10, 0).w(a));
    s.flush();
    assert_eq!(see(&s, &[(10, 10), (20, 20), (39, 39), (40, 40)]), [0x10, 0xB, 0xB, 0xE]);
    // The order, from the lowest, and only its own windows.
    let mut other = P::new(&mut s);
    other.window(&mut s, ROOT, [0, 0, 5, 5], 0, &[]);
    let tree = |s: &mut S, p: &P, w: u32| { let r = p.ask(s, q(15, 0).w(w)); (u32at(&r, 8), u32at(&r, 12), (0..u16at(&r, 16) as usize).map(|i| u32at(&r, 32 + 4 * i)).collect::<Vec<_>>()) };
    assert_eq!(tree(&mut s, &p, top), (ROOT, ROOT, vec![b, a]));
    assert_eq!(tree(&mut s, &p, ROOT), (ROOT, 0, vec![top]));
}
#[test]
fn borders_and_backgrounds() {
    let mut s = server();
    let mut p = P::new(&mut s);
    // A tile of two colours, for the background, that a child takes over with where it begins.
    let tile = p.id();
    p.fine(&mut s, q(53, 24).w(tile).w(ROOT).h(2).h(1));
    let g = p.gc(&mut s, tile, 4, &[1]);
    p.fine(&mut s, q(70, 0).w(tile).w(g).hs(&[0, 0, 1, 1]));
    let top = p.window(&mut s, ROOT, [0, 0, 60, 60], 1, &[tile]);
    let kid = p.id();
    p.fine(&mut s, q(1, 0).w(kid).w(top).hs(&[5, 5, 10, 10]).h(3).h(1).w(0).w(1 | 8).ws(&[1, 0xBB]));
    p.fine(&mut s, q(54, 0).w(tile));
    p.map(&mut s, kid);
    p.map(&mut s, top);
    s.flush();
    let v = only(&s);
    assert_eq!([0, 1, 2, 3].map(|x| v.at(x, 0)), [1, 0, 1, 0]);
    // The border is outside the window's own place and size.
    assert_eq!([(4, 5), (5, 5), (7, 7), (8, 8), (9, 8), (17, 17), (18, 18), (20, 20), (21, 21)].map(|(x, y)| v.at(x, y)), [1, 0xBB, 0xBB, 1, 0, 0, 0xBB, 0xBB, 0]);
    // A border doesn't reach beyond the parent either.
    let out = p.id();
    p.fine(&mut s, q(1, 0).w(out).w(kid).hs(&[6, 6, 10, 10]).h(3).h(1).w(0).w(2 | 8).ws(&[0xD, 0xCC]));
    p.map(&mut s, out);
    s.flush();
    assert_eq!([(14, 14), (17, 17), (18, 17), (21, 17), (17, 21)].map(|(x, y)| only(&s).at(x, y)), [0xCC, 0xD, 0xBB, 0, 0]);
    p.fine(&mut s, q(4, 0).w(out));
    s.flush();
    // ClearArea gives the background back, and 0 means as far as it goes.
    let g = p.gc(&mut s, kid, 4, &[9]);
    p.fine(&mut s, q(70, 0).w(kid).w(g).hs(&[0, 0, 10, 10]));
    p.fine(&mut s, q(61, 0).w(kid).hs(&[5, 5, 0, 0]));
    s.flush();
    assert_eq!([(8, 8), (12, 12), (13, 13), (14, 13), (17, 17)].map(|(x, y)| only(&s).at(x, y)), [9, 9, 0, 1, 0]);
}
#[test]
fn programs_hear_about_their_windows() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let top = p.window(&mut s, ROOT, [0, 0, 100, 80], EVENTS, &[STRUCTURE | SUBSTRUCTURE | EXPOSE]);
    p.hear(&mut s);
    let a = p.id();
    p.say(&mut s, q(1, 0).w(a).w(top).hs(&[1, 2, 30, 40]).h(5).h(1).w(0).w(EVENTS).w(STRUCTURE | EXPOSE));
    let e = p.hear(&mut s);
    let b = p.window(&mut s, a, [0, 0, 5, 5], EVENTS, &[STRUCTURE]);
    assert_eq!((e[0][0], u32at(&e[0], 4), u32at(&e[0], 8), i16at(&e[0], 12), i16at(&e[0], 14), u16at(&e[0], 16), u16at(&e[0], 18), u16at(&e[0], 20)), (16, top, a, 1, 2, 30, 40, 5));
    for w in [b, a, top] { p.map(&mut s, w); }
    s.flush();
    let e: Vec<_> = p.hear(&mut s).into_iter().filter(|e| e[0] != 22 || u32at(e, 8) != top).collect();
    // b hears of itself; a of itself, and top of a; top of itself. Then what can be seen, each before what is in it.
    assert_eq!(e.iter().map(|e| (e[0], u32at(e, 4))).collect::<Vec<_>>(), [(19, b), (19, a), (19, top), (19, top), (12, top), (12, a)]);
    // Another size for a window with a parent: ConfigureNotify, and all of it is to be drawn again.
    p.say(&mut s, q(12, 0).w(a).h(4 | 8).h(0).ws(&[50, 40]));
    s.flush();
    let e = p.hear(&mut s);
    assert_eq!(e.iter().map(|e| (e[0], u32at(e, 4))).collect::<Vec<_>>(), [(22, a), (22, top), (12, a)]);
    assert_eq!((u32at(&e[0], 8), i16at(&e[0], 16), i16at(&e[0], 18), u16at(&e[0], 20), u16at(&e[0], 22), u16at(&e[0], 24)), (a, 1, 2, 50, 40, 5));
    assert_eq!([8, 10, 12, 14].map(|i| u16at(&e[2], i)), [0, 0, 50, 40]);
    // The same again changes nothing.
    p.say(&mut s, q(12, 0).w(a).h(4 | 8).h(0).ws(&[50, 40]));
    s.flush();
    assert!(p.hear(&mut s).is_empty());
    // One without a parent gets another size from the desktop, and is all bare.
    p.say(&mut s, q(12, 0).w(top).h(4 | 8).h(0).ws(&[200, 90]));
    s.flush();
    assert_eq!((only(&s).w, only(&s).h), (200, 90));
    let e = p.hear(&mut s);
    assert_eq!(e.iter().map(|e| (e[0], u32at(e, 4))).collect::<Vec<_>>(), [(22, top), (12, top), (12, a)]);
    // Those inside go first.
    p.say(&mut s, q(4, 0).w(top));
    let e = p.hear(&mut s);
    assert_eq!(e.iter().map(|e| (e[0], u32at(e, 4), u32at(e, 8))).collect::<Vec<_>>(), [(18, top, top), (17, b, b), (17, a, a), (17, top, a), (17, top, top)]);
    assert!(s.desk.wins.is_empty());
    assert_eq!(p.error(&mut s, q(14, 0).w(a)), 9);
}
#[test]
fn windows_move_to_another_parent() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let top = p.window(&mut s, ROOT, [0, 0, 100, 80], BACK, &[1]);
    let a = p.window(&mut s, top, [10, 20, 30, 30], BACK | EVENTS, &[2, STRUCTURE]);
    let b = p.window(&mut s, top, [50, 0, 40, 40], BACK, &[3]);
    for w in [a, b, top] { p.map(&mut s, w); }
    s.flush();
    p.hear(&mut s);
    let to = |s: &mut S, p: &P, from: u32, to: u32, x: i16, y: i16| { let r = p.ask(s, q(40, 0).w(from).w(to).i(x).i(y)); (r[1], u32at(&r, 8), i16at(&r, 12), i16at(&r, 14)) };
    assert_eq!(to(&mut s, &p, a, top, 1, 2), (1, a, 11, 22));
    assert_eq!(to(&mut s, &p, top, b, 51, 2), (1, 0, 1, 2));
    p.say(&mut s, q(7, 0).w(a).w(b).i(5).i(6));
    let e = p.hear(&mut s);
    assert_eq!(kinds(&e), [18, 21, 19]);
    assert_eq!((u32at(&e[1], 4), u32at(&e[1], 8), u32at(&e[1], 12), i16at(&e[1], 16), i16at(&e[1], 18)), (a, a, b, 5, 6));
    s.flush();
    assert_eq!([(10, 20), (54, 6), (55, 6), (84, 35), (89, 39), (90, 39)].map(|(x, y)| only(&s).at(x, y)), [1, 3, 2, 2, 3, 1]);
    // Not into itself or into what it holds.
    assert_eq!((p.error(&mut s, q(7, 0).w(b).w(a).w(0)), p.error(&mut s, q(7, 0).w(b).w(b).w(0)), p.error(&mut s, q(7, 0).w(b).w(99).w(0))), (8, 8, 3));
    // Out of the window, onto the desktop.
    p.fine(&mut s, q(7, 0).w(a).w(ROOT).i(0).i(0));
    s.flush();
    assert_eq!(s.desk.wins.len(), 2);
    assert_eq!(s.desk.wins.values().last().unwrap().at(0, 0), 2);
    assert_eq!(p.error(&mut s, q(4, 0).w(ROOT)), 3);
}
#[test]
fn names_and_properties() {
    let mut s = server();
    let mut p = P::new(&mut s);
    // PRIMARY is 1 and WM_NAME 39 for everybody. New names count on.
    assert_eq!((p.atom(&mut s, "PRIMARY"), p.atom(&mut s, "WM_NAME"), p.atom(&mut s, "WM_TRANSIENT_FOR")), (1, 39, 68));
    let mine = p.atom(&mut s, "MINE");
    assert_eq!((mine > 68, p.atom(&mut s, "MINE")), (true, mine));
    assert_eq!(u32at(&p.ask(&mut s, q(16, 1).h(4).h(0).b(b"NONE")), 8), 0);
    let r = p.ask(&mut s, q(17, 0).w(mine));
    assert_eq!((u16at(&r, 8), &r[32..36]), (4, &b"MINE"[..]));
    assert_eq!(p.error(&mut s, q(17, 0).w(999_999)), 5);
    let w = p.window(&mut s, ROOT, [0, 0, 10, 10], EVENTS, &[PROPERTY]);
    p.hear(&mut s);
    p.set(&mut s, 0, w, mine, 31, 8, b"middle");
    p.set(&mut s, 1, w, mine, 31, 8, b"in the ");
    p.set(&mut s, 2, w, mine, 31, 8, b"!");
    let e = p.hear(&mut s);
    assert!(e.is_empty(), "`set` reads them");
    let get = |s: &mut S, del: u8, kind: u32, from: u32, n: u32| { let r = p.ask(s, q(20, del).w(w).ws(&[mine, kind, from, n])); (r[1], u32at(&r, 8), u32at(&r, 12), String::from_utf8(r[32..32 + (u32at(&r, 16) as usize * r[1] as usize / 8)].to_vec()).unwrap()) };
    assert_eq!(get(&mut s, 0, 0, 0, 100), (8, 31, 0, "in the middle!".into()));
    assert_eq!(get(&mut s, 0, 31, 1, 2), (8, 31, 2, "he middl".into()));
    // Another kind: only what it is and how long. It stays, even if it was to be deleted.
    assert_eq!(get(&mut s, 1, 4, 0, 100), (8, 31, 14, "".into()));
    assert_eq!(p.error(&mut s, q(18, 2).w(w).ws(&[mine, 4, 8, 1]).b(b"x")), 8);
    assert_eq!(p.error(&mut s, q(20, 0).w(w).ws(&[mine, 0, 4, 1])), 2);
    // Deleted once it is read to its end.
    get(&mut s, 1, 0, 0, 1);
    p.say(&mut s, q(20, 1).w(w).ws(&[mine, 0, 0, 100]));
    let e = p.hear(&mut s);
    assert_eq!((kinds(&e), u32at(&e[1], 4), u32at(&e[1], 8), e[1][16]), (vec![1, 28], w, mine, 1));
    assert_eq!(get(&mut s, 0, 0, 0, 100), (0, 0, 0, "".into()));
    // Numbers count as numbers, not bytes.
    p.set(&mut s, 0, w, mine, 6, 32, &[7; 8]);
    let r = p.ask(&mut s, q(20, 0).w(w).ws(&[mine, 0, 0, 100]));
    assert_eq!((r[1], u32at(&r, 16), r.len()), (32, 2, 40));
    let r = p.ask(&mut s, q(21, 0).w(w));
    assert_eq!((u16at(&r, 8), u32at(&r, 32)), (1, mine));
    p.say(&mut s, q(19, 0).w(w).w(mine));
    assert_eq!(p.hear(&mut s).last().unwrap()[16], 1);
}
#[test]
fn titles_and_the_window_manager() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let w = p.window(&mut s, ROOT, [0, 0, 10, 10], 0, &[]);
    p.set(&mut s, 0, w, 39, 31, 8, b"Caf\xE9");
    p.map(&mut s, w);
    assert_eq!(only(&s).title, "Café");
    let (name, text) = (p.atom(&mut s, "_NET_WM_NAME"), p.atom(&mut s, "UTF8_STRING"));
    p.set(&mut s, 0, w, name, text, 8, "Ünicode\n".as_bytes());
    assert_eq!(only(&s).title, "Ünicode");
    p.set(&mut s, 0, w, 39, 31, 8, b"ignored now");
    assert_eq!(only(&s).title, "Ünicode");
    // There seems to be a window manager, and shown windows have a state.
    let (all, check) = (p.atom(&mut s, "_NET_SUPPORTED"), p.atom(&mut s, "_NET_SUPPORTING_WM_CHECK"));
    let r = p.ask(&mut s, q(20, 0).w(ROOT).ws(&[all, 4, 0, 100]));
    assert!((0..u32at(&r, 16) as usize).any(|i| u32at(&r, 32 + 4 * i) == name));
    assert_eq!(u32at(&p.ask(&mut s, q(20, 0).w(ROOT).ws(&[check, 33, 0, 1])), 16), 1);
    let state = p.atom(&mut s, "WM_STATE");
    assert_eq!(u32at(&p.ask(&mut s, q(20, 0).w(w).ws(&[state, 0, 0, 2])), 32), 1);
    // Being it is refused.
    assert_eq!(p.error(&mut s, q(2, 0).w(ROOT).w(EVENTS).w(1 << 20)), 10);
    // What one program writes on the root is only there for itself.
    let other = P::new(&mut s);
    p.set(&mut s, 0, ROOT, 23, 31, 8, b"mine");
    assert_eq!((p.ask(&mut s, q(20, 0).w(ROOT).ws(&[23, 0, 0, 9]))[1], other.ask(&mut s, q(20, 0).w(ROOT).ws(&[23, 0, 0, 9]))[1]), (8, 0));
}
/// What a program says about its window's size: the least it needs, or else the size it starts from.
fn hints(p: &P, s: &mut S, w: u32, flags: u32, least: (i32, i32), base: (i32, i32)) {
    let mut v = [0i32; 18];
    (v[0], v[5], v[6], v[15], v[16]) = (flags as i32, least.0, least.1, base.0, base.1);
    p.set(s, 0, w, 40, 41, 32, &v.iter().flat_map(|v| v.to_le_bytes()).collect::<Vec<_>>());
}
/// The size a program gets as an answer, and all sizes it was told of since it was last heard.
fn sizes(p: &P, s: &mut S, w: u32) -> ((u16, u16), Vec<(u16, u16)>) {
    let told = p.hear(s).iter().filter(|e| e[0] & 127 == 22 && u32at(e, 8) == w).map(|e| (u16at(e, 20), u16at(e, 22))).collect();
    let g = p.ask(s, q(14, 0).w(w));
    ((u16at(&g, 16), u16at(&g, 18)), told)
}
fn resize(p: &P, s: &mut S, w: u32, to: (u32, u32)) { p.say(s, q(12, 0).w(w).h(12).h(0).ws(&[to.0, to.1])); }
#[test]
fn a_window_gets_no_larger_than_the_screen() {
    let mut s = server();
    s.space = (1280, 712);
    let mut p = P::new(&mut s);
    let w = p.window(&mut s, ROOT, [0, 0, 1124, 879], EVENTS, &[STRUCTURE]);
    // One that keeps to the lower right corner of it, as a button would.
    let k = p.window(&mut s, w, [1000, 800, 50, 20], 1 << 5, &[9]);
    // As long as nobody sees it, it is what the program made.
    assert_eq!(sizes(&p, &mut s, w), ((1124, 879), vec![]));
    p.map(&mut s, w);
    let (now, told) = sizes(&p, &mut s, w);
    assert_eq!((now, told.last()), ((1124, 712), Some(&(1124, 712))));
    assert_eq!((only(&s).w, only(&s).h), (1124, 712));
    let g = p.ask(&mut s, q(14, 0).w(k));
    assert_eq!((i16at(&g, 12), i16at(&g, 14)), (1000, 633));
    // It asks again, and nothing changes. GTK 3 draws nothing until it hears what became of it.
    s.flush();
    let before = only(&s).paints;
    for _ in 0..3 { resize(&p, &mut s, w, (1124, 879)); s.flush(); assert_eq!(sizes(&p, &mut s, w), ((1124, 712), vec![(1124, 712)])); }
    assert_eq!(only(&s).paints, before, "nothing changed, and it was painted again");
    // Nor is anything worked out again: a real change costs many times as much.
    let mut costs = |sizes: [(u32, u32); 2]| { let t = worked(); for i in 0..400 { resize(&p, &mut s, w, sizes[i % 2]); s.flush(); s.output(p.who).clear(); } worked() - t };
    let (refused, changed) = (costs([(1124, 879), (1124, 880)]), costs([(1124, 711), (1124, 712)]));
    assert!(refused * 5 < changed, "{refused} ms for what changes nothing, {changed} ms for what does");
    // Each direction for itself, and what fits is left alone.
    for (asked, got) in [((2000, 300), (1280, 300)), ((300, 2000), (300, 712)), ((1280, 712), (1280, 712)), ((640, 480), (640, 480)), ((16384, 16384), (1280, 712))] {
        resize(&p, &mut s, w, asked);
        assert_eq!(sizes(&p, &mut s, w), (got, vec![got]), "{asked:?}");
        assert_eq!((only(&s).w, only(&s).h), got);
    }
    // What it already is, is no change, and says nothing.
    resize(&p, &mut s, w, (1280, 712));
    assert_eq!(sizes(&p, &mut s, w), ((1280, 712), vec![]));
}
/// A program without a wish gets a place from the server. It keeps its menus away from the screen's edges, so the window mustn't seem to hang over one.
#[test]
fn a_made_up_place_is_on_the_screen() {
    let mut s = server();
    s.space = (1280, 712);
    let mut p = P::new(&mut s);
    for (i, (asked, at)) in [((1280, 712), (0, 0)), ((1200, 600), (80, 112)), ((300, 200), (152, 152)), ((2000, 2000), (0, 0)), ((300, 700), (204, 12))].into_iter().enumerate() {
        let w = p.window(&mut s, ROOT, [0, 0, asked.0, asked.1], 0, &[]);
        p.map(&mut s, w);
        let g = p.ask(&mut s, q(14, 0).w(w));
        assert_eq!((i16at(&g, 12), i16at(&g, 14)), at, "{i}");
    }
    // One with a wish keeps it, and hears what it got.
    let w = p.window(&mut s, ROOT, [1000, 500, 900, 900], EVENTS, &[STRUCTURE]);
    p.map(&mut s, w);
    assert_eq!(sizes(&p, &mut s, w).1, [(900, 712)]);
    let g = p.ask(&mut s, q(14, 0).w(w));
    assert_eq!((i16at(&g, 12), i16at(&g, 14), u16at(&g, 16), u16at(&g, 18)), (1000, 500, 900, 712));
}
#[test]
fn a_window_stays_as_large_as_it_must_be() {
    // What it says, what it asks for, what it gets.
    let all = [
        (16, (1124, 750), (0, 0), (1124, 879), (1124, 750)), (16, (1300, 100), (0, 0), (2000, 879), (1300, 712)),
        // Nothing gets larger than it was asked for.
        (16, (800, 900), (0, 0), (600, 400), (600, 400)), (16, (800, 900), (0, 0), (600, 800), (600, 800)),
        // Without a least size the one it starts from counts, and with one it doesn't.
        (256, (0, 0), (1124, 760), (1124, 879), (1124, 760)), (16 | 256, (10, 10), (1124, 760), (1124, 879), (1124, 712)),
        // Without its bit a number says nothing.
        (0, (1124, 750), (1124, 760), (1124, 879), (1124, 712)), (8, (1124, 750), (0, 0), (1124, 879), (1124, 712)),
        // Nonsense.
        (16, (-5, i32::MIN), (0, 0), (1500, 879), (1280, 712)), (16, (i32::MAX, i32::MAX), (0, 0), (1500, 879), (1500, 879)), (!0, (0, -1), (i32::MAX, 0), (1500, 879), (1280, 712)),
    ];
    for (i, (flags, least, base, asked, got)) in all.into_iter().enumerate() {
        for later in [false, true] {
            let mut s = server();
            s.space = (1280, 712);
            let mut p = P::new(&mut s);
            let first = if later { (300, 200) } else { asked };
            let w = p.window(&mut s, ROOT, [0, 0, first.0, first.1], EVENTS, &[STRUCTURE]);
            hints(&p, &mut s, w, flags, least, base);
            p.map(&mut s, w);
            if later { resize(&p, &mut s, w, (asked.0 as u32, asked.1 as u32)); }
            assert_eq!(sizes(&p, &mut s, w).0, got, "{i} {later}");
            assert_eq!((only(&s).w, only(&s).h), got, "{i} {later}");
        }
    }
    // Properties that are too short, or no list of numbers of 32 bits.
    for (format, long) in [(32, 0), (32, 4), (32, 24), (8, 72), (16, 72)] {
        let mut s = server();
        s.space = (1280, 712);
        let mut p = P::new(&mut s);
        let w = p.window(&mut s, ROOT, [0, 0, 1124, 879], 0, &[]);
        p.set(&mut s, 0, w, 40, 41, format, &vec![0x11u8; long]);
        p.map(&mut s, w);
        assert_eq!((only(&s).w, only(&s).h), (1124, 712), "{format} {long}");
    }
}
#[test]
fn only_windows_with_a_frame_are_made_to_fit() {
    let mut s = server();
    s.space = (1280, 712);
    let mut p = P::new(&mut s);
    // One without a frame says itself where it is: a menu, or a program over the whole screen.
    let m = p.window(&mut s, ROOT, [0, 0, 1280, 800], OVERRIDE | EVENTS, &[1, STRUCTURE]);
    p.map(&mut s, m);
    assert_eq!(sizes(&p, &mut s, m).0, (1280, 800));
    resize(&p, &mut s, m, (1300, 900));
    assert_eq!(sizes(&p, &mut s, m).0, (1300, 900));
    // Those inside others can be of any size.
    let w = shown(&mut s, &mut p, 0);
    let k = p.window(&mut s, w, [0, 0, 3000, 3000], 0, &[]);
    p.map(&mut s, k);
    resize(&p, &mut s, k, (4000, 4000));
    assert_eq!(sizes(&p, &mut s, k).0, (4000, 4000));
    // Hidden, it keeps what it is given, and is cut when it is shown again.
    p.say(&mut s, q(10, 0).w(w));
    resize(&p, &mut s, w, (900, 900));
    assert_eq!(sizes(&p, &mut s, w).0, (900, 900));
    p.map(&mut s, w);
    assert_eq!(sizes(&p, &mut s, w).0, (900, 712));
    // Who says nothing about a screen gets no limit.
    let mut s = server();
    let mut p = P::new(&mut s);
    let w = p.window(&mut s, ROOT, [0, 0, 3000, 2000], 0, &[]);
    p.map(&mut s, w);
    assert_eq!((only(&s).w, only(&s).h), (3000, 2000));
}
#[test]
fn menus_belong_to_the_newest_window() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let _other = P::new(&mut s);
    let make = |s: &mut S, p: &mut P, r: [i16; 4]| { let w = p.window(s, ROOT, r, OVERRIDE, &[1]); p.map(s, w); w };
    // Without one it is an ordinary window.
    make(&mut s, &mut p, [5, 5, 20, 10]);
    assert_eq!(only(&s).menu, None);
    let top = p.window(&mut s, ROOT, [0, 0, 300, 200], 0, &[]);
    p.map(&mut s, top);
    // Programs find out where their window is and put the menu there.
    let r = p.ask(&mut s, q(40, 0).w(top).w(ROOT).i(30).i(40));
    let (x, y) = (i16at(&r, 12), i16at(&r, 14));
    make(&mut s, &mut p, [x, y, 50, 60]);
    let w: Vec<_> = s.desk.wins.iter().collect();
    assert_eq!(w[2].1.menu, Some((*w[1].0, 30, 40)));
    // One that can't be drawn on isn't a window of the desktop's.
    let only_input = p.id();
    p.fine(&mut s, q(1, 0).w(only_input).w(ROOT).hs(&[0, 0, 5, 5]).h(0).h(2).w(0).w(0));
    p.map(&mut s, only_input);
    assert_eq!(s.desk.wins.len(), 3);
}
#[test]
fn menus_belong_to_the_window_they_were_opened_from() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let mut o = P::new(&mut s);
    let [a, b] = [[400, 300], [200, 100]].map(|[w, h]| { let id = p.window(&mut s, ROOT, [0, 0, w, h], EVENTS, &[CLICKS]); p.map(&mut s, id); id });
    let mut open = |s: &mut S, from: u32, transient: Option<u32>| {
        let r = p.ask(s, q(40, 0).w(from).w(ROOT).i(10).i(20));
        let m = p.window(s, ROOT, [i16at(&r, 12), i16at(&r, 14), 50, 60], OVERRIDE | EVENTS, &[1, CLICKS]);
        if let Some(t) = transient { p.set(s, 0, m, 68, 33, 32, &t.to_le_bytes()); }
        p.map(s, m);
        (m, s.desk.wins.values().last().unwrap().menu)
    };
    // The newest is in front, until the person clicks the other.
    assert_eq!(open(&mut s, b, None).1, Some((2, 10, 20)));
    happens(&mut s, 1, 3, &[10, 20, 2, 0]);
    happens(&mut s, 1, 4, &[10, 20, 2]);
    let (m, of) = open(&mut s, a, None);
    assert_eq!(of, Some((1, 10, 20)));
    // A menu of a menu, and one that says itself where it belongs.
    assert_eq!(open(&mut s, a, Some(m)).1, Some((1, 10, 20)));
    assert_eq!(open(&mut s, b, Some(b)).1, Some((2, 10, 20)));
    // Not to a window of somebody else, or to none.
    let ow = shown(&mut s, &mut o, 0);
    for t in [ow, 0, ROOT, 12345] { assert_eq!(open(&mut s, b, Some(t)).1, Some((2, 10, 20))); }
}
#[test]
fn programs_cannot_touch_each_other() {
    let mut s = server();
    let (mut a, mut b) = (P::new(&mut s), P::new(&mut s));
    let (w, own) = (a.window(&mut s, ROOT, [0, 0, 50, 50], BACK, &[5]), b.window(&mut s, ROOT, [0, 0, 50, 50], 0, &[]));
    a.map(&mut s, w);
    let (g, og) = (a.gc(&mut s, w, 0, &[]), b.gc(&mut s, own, 0, &[]));
    let got = [q(4, 0).w(w), q(8, 0).w(w), q(12, 0).w(w).h(4).h(0).w(9), q(73, 2).w(w).hs(&[0, 0, 5, 5]).w(!0), q(20, 0).w(w).ws(&[39, 0, 0, 9]), q(18, 0).w(w).ws(&[39, 31, 8, 1]).b(b"x"),
        q(2, 0).w(w).w(EVENTS).w(1), q(25, 0).w(w).w(0).b(&[2; 32]), q(26, 0).w(w).h(4).b(&[1, 1]).ws(&[0, 0, 0]), q(70, 0).w(w).w(og).hs(&[0, 0, 5, 5]), q(70, 0).w(own).w(g).hs(&[0, 0, 5, 5]), q(60, 0).w(g), q(1, 0).w(a.base + 77).w(ROOT).hs(&[0, 0, 5, 5]).h(0).h(1).w(0).w(0), q(1, 0).w(b.base + 77).w(w).hs(&[0, 0, 5, 5]).h(0).h(1).w(0).w(0)]
        .map(|r| b.error(&mut s, r));
    assert_eq!(got, [3, 3, 3, 9, 3, 3, 3, 3, 3, 9, 13, 13, 14, 3]);
    // Numbers are used again once the program is gone, and nothing is left behind.
    s.gone(b.who);
    let mut c = P::new(&mut s);
    assert_eq!(c.base, b.base);
    let again = c.window(&mut s, ROOT, [0, 0, 5, 5], 0, &[]);
    assert_eq!((again, c.error(&mut s, q(60, 0).w(og))), (own, 13));
    assert_eq!(c.error(&mut s, q(1, 0).w(again).w(ROOT).hs(&[0, 0, 5, 5]).h(0).h(1).w(0).w(0)), 14);
}
/// Every request that names a window, for a window of another connection: `on` is an own picture of 24 bits, `g` and `one` are for it and for one of one bit.
/// First those that look at its size or draw on it, then all others.
fn about(b: &mut P, w: u32, own: u32, on: u32, one: u32, g: u32) -> [Vec<(&'static str, Q)>; 2] {
    let id = b.id();
    let (at, area) = ([0, 0, 5, 5], [0, 0, 1, 1, 3, 3]);
    [vec![
        ("attributes", q(3, 0).w(w)), ("size", q(14, 0).w(w)), ("tree", q(15, 0).w(w)), ("hear of its size", q(2, 0).w(w).w(EVENTS).w(STRUCTURE)), ("hear nothing", q(2, 0).w(w).w(EVENTS).w(0)), ("gc", q(55, 0).w(id).w(w).w(0)),
        ("copy to", q(62, 0).w(on).w(w).w(g).hs(&area)), ("plane to", q(63, 0).w(one).w(w).w(g).hs(&area).w(1)), ("point", q(64, 0).w(w).w(g).hs(&[1, 1])), ("line", q(65, 0).w(w).w(g).hs(&at)), ("segment", q(66, 0).w(w).w(g).hs(&at)),
        ("rectangle", q(67, 0).w(w).w(g).hs(&at)), ("arc", q(68, 0).w(w).w(g).hs(&at).hs(&[0, 90])), ("polygon", q(69, 0).w(w).w(g).b(&[0; 4]).hs(&[0, 0, 5, 0, 5, 5])), ("fill", q(70, 0).w(w).w(g).hs(&at)), ("fill arc", q(71, 0).w(w).w(g).hs(&at).hs(&[0, 90])),
        ("put", q(72, 2).w(w).w(g).hs(&[1, 1, 0, 0]).b(&[0, 24, 0, 0]).w(7)), ("text", q(74, 0).w(w).w(g).hs(&[1, 9]).b(&[1, 0, b'a', 0])), ("text 16", q(75, 0).w(w).w(g).hs(&[1, 9]).b(&[1, 0, 0, b'a'])), ("image text", q(76, 1).w(w).w(g).hs(&[1, 9]).b(b"a")), ("image text 16", q(77, 1).w(w).w(g).hs(&[1, 9]).b(&[0, b'a'])),
    ], vec![
        ("inside", q(1, 0).w(id + 1000).w(w).hs(&at).h(0).h(1).w(0).w(0)), ("background", q(2, 0).w(w).w(BACK).w(1)), ("keys", q(2, 0).w(w).w(EVENTS).w(KEYS)), ("size and keys", q(2, 0).w(w).w(EVENTS).w(STRUCTURE | KEYS)), ("size and more", q(2, 0).w(w).w(BACK | EVENTS).w(1).w(STRUCTURE)),
        ("properties change", q(2, 0).w(w).w(EVENTS).w(PROPERTY)), ("what lies in it", q(2, 0).w(w).w(EVENTS).w(SUBSTRUCTURE)), ("end", q(4, 0).w(w)), ("end those in it", q(5, 0).w(w)), ("move away", q(7, 0).w(w).w(own).hs(&[0, 0])), ("move into", q(7, 0).w(own).w(w).hs(&[0, 0])),
        ("map", q(8, 0).w(w)), ("map those in it", q(9, 0).w(w)), ("unmap", q(10, 0).w(w)), ("unmap those in it", q(11, 0).w(w)), ("configure", q(12, 0).w(w).h(4).h(0).w(9)), ("circulate", q(13, 0).w(w)),
        ("set", q(18, 0).w(w).ws(&[39, 31, 8, 1]).b(b"x")), ("delete", q(19, 0).w(w).w(39)), ("get", q(20, 0).w(w).ws(&[39, 0, 0, 9])), ("list", q(21, 0).w(w)), ("own what is copied", q(22, 0).w(w).ws(&[1, 0])), ("ask for it", q(24, 0).w(w).ws(&[1, 31, 39, 0])),
        ("send", q(25, 0).w(w).w(0).b(&[2; 32])), ("grab", q(26, 0).w(w).h(4).b(&[1, 1]).ws(&[0, 0, 0])), ("grab a button", q(28, 0).w(w).h(4).b(&[1, 1]).ws(&[0, 0]).b(&[1, 0]).h(0)), ("grab the keyboard", q(31, 0).w(w).w(0).b(&[1, 1, 0, 0])),
        ("grab a key", q(33, 0).w(w).h(0).b(&[38, 1, 1, 0, 0, 0])), ("moves", q(39, 0).w(w).ws(&[0, 0])), ("give it the keyboard", q(42, 0).w(w).w(0)), ("a picture for it", q(53, 24).w(id + 1001).w(w).h(5).h(5)), ("clear", q(61, 0).w(w).hs(&at)),
        ("copy from", q(62, 0).w(w).w(on).w(g).hs(&area)), ("copy inside", q(62, 0).w(w).w(w).w(g).hs(&area)), ("plane from", q(63, 0).w(w).w(on).w(g).hs(&area).w(1)), ("read", q(73, 2).w(w).hs(&at).w(!0)), ("choose", choose(w, 2, 1 << 6)), ("rotate", q(114, 0).w(w).h(1).h(0).w(39)),
    ]]
}
/// The desktop is told whose each window is, menus too, and nothing about one that nobody knows. The menu that a helper opens is the helper's.
#[test]
fn the_desktop_hears_whose_a_window_is() {
    let mut s = server();
    let mut new = |process: i32| { let p = P::new(&mut s); s.client(p.who).unwrap().process = process; p };
    let (mut a, mut b, mut nobody) = (new(10), new(11), new(0));
    for p in [&mut a, &mut nobody, &mut b] { let w = p.window(&mut s, ROOT, [0, 0, 50, 40], BACK, &[5]); p.map(&mut s, w); }
    // One that asks for no frame, as menus do.
    let m = a.window(&mut s, ROOT, [5, 5, 20, 20], BACK | 1 << 9, &[6, 1]);
    a.map(&mut s, m);
    assert_eq!(s.desk.whose, [(1, 10), (3, 11), (4, 10)]);
}
/// Browsers draw from a process of their own. It may look at the size of its program's window and draw in it, and nothing else; and nobody else may that.
#[test]
fn a_program_can_be_several_processes() {
    let mut s = server();
    s.desk.family = [(12, 10), (11, 12), (13, 11), (14, 10), (10, 2), (20, 2)].into();
    let mut new = |process: i32| { let p = P::new(&mut s); s.client(p.who).unwrap().process = process; p };
    let (mut a, mut others) = (new(10), [11, 12, 10, 14, 20, 2, 13, 0].map(|n| (n, new(n))));
    let w = a.window(&mut s, ROOT, [0, 0, 50, 40], BACK, &[5]);
    let inside = a.window(&mut s, w, [30, 30, 5, 5], BACK, &[6]);
    a.map(&mut s, inside);
    a.map(&mut s, w);
    a.set(&mut s, 0, w, 39, 31, 8, b"mine");
    a.hear(&mut s);
    let everything = |s: &mut S, b: &mut P, w: u32| {
        let own = b.window(s, ROOT, [0, 0, 50, 40], 0, &[]);
        let [on, one] = [24, 1].map(|depth| { let id = b.id(); b.fine(s, q(53, depth).w(id).w(own).h(20).h(20)); id });
        let g = b.gc(s, on, 0, &[]);
        about(b, w, own, on, one, g).map(|l| l.into_iter().partition::<Vec<_>, _>(|(_, r)| b.error(s, Q(r.0.clone())) == 0)).map(|l| [l.0, l.1].map(|l| l.into_iter().map(|r| r.0).collect::<Vec<_>>()))
    };
    assert_eq!(s.desk.asked.get(), 0);
    for (n, b) in &mut others {
        let [[can, cannot], [others_can, _]] = everything(&mut s, b, w);
        let none: &[&str] = &[];
        assert_eq!(if matches!(n, 10..=14) { cannot } else { can }, none, "process {n}");
        assert_eq!(others_can, none, "process {n}");
    }
    // Each connection asked once, but not the one whose process nobody knows.
    assert_eq!(s.desk.asked.get(), 7);
    // The other way round nothing is allowed: not in the window of a process it started, nor in one that another started beside it.
    let theirs = others[0].1.window(&mut s, ROOT, [0, 0, 50, 40], 0, &[]);
    assert!(everything(&mut s, &mut a, theirs).iter().all(|l| l[0].is_empty()));
    assert!(everything(&mut s, &mut others[3].1, theirs).iter().all(|l| l[0].is_empty()));
    // The root isn't anybody's.
    assert!([q(70, 0).w(ROOT).w(theirs + 3).hs(&[0, 0, 5, 5]), q(73, 2).w(ROOT).hs(&[0, 0, 5, 5]).w(!0)].into_iter().all(|r| others[0].1.error(&mut s, r) != 0));
    // What it is told, and where what it draws ends up: in the window, and not over the one inside.
    let b = &mut others[0].1;
    a.hear(&mut s);
    let r = b.ask(&mut s, q(14, 0).w(w));
    assert_eq!((r[1], u16at(&r, 16), u16at(&r, 18)), (24, 50, 40));
    let r = b.ask(&mut s, q(15, 0).w(w));
    assert_eq!((u32at(&r, 12), u16at(&r, 16)), (ROOT, 0));
    let r = b.ask(&mut s, q(3, 0).w(w));
    assert_eq!((r[26], u32at(&r, 36)), (2, 0));
    let g = b.gc(&mut s, w, 4, &[0x123456]);
    b.fine(&mut s, q(70, 0).w(w).w(g).hs(&[0, 0, 50, 40]));
    s.flush();
    let shown = s.desk.wins[&1].clone();
    assert_eq!([shown.at(1, 1), shown.at(49, 39), shown.at(32, 32)].map(|p| p & 0xFFFFFF), [0x123456, 0x123456, 6]);
    // It hears of nothing that happens there, whatever it asked for.
    a.fine(&mut s, q(2, 0).w(w).w(EVENTS).w(STRUCTURE | EXPOSE));
    b.fine(&mut s, q(2, 0).w(w).w(EVENTS).w(STRUCTURE));
    // `set` throws away what `a` hears, so that comes first.
    a.set(&mut s, 0, w, 39, 31, 8, b"other");
    a.say(&mut s, q(12, 0).w(w).h(4).h(0).w(60));
    assert_eq!((b.hear(&mut s).len(), kinds(&a.hear(&mut s)).contains(&22)), (0, true));
    // The next program with the same numbers is somebody else.
    s.gone(a.who);
    let mut c = P::new(&mut s);
    s.client(c.who).unwrap().process = 30;
    assert_eq!((c.base, c.window(&mut s, ROOT, [0, 0, 5, 5], 0, &[])), (a.base, w));
    assert_eq!(others[0].1.error(&mut s, q(70, 0).w(w).w(g).hs(&[0, 0, 5, 5])), 9);
}

// ---- keyboard, mouse and copying ----
const KEYS: u32 = 1 | 2;
const CLICKS: u32 = 4 | 8;
const CROSSINGS: u32 = 16 | 32;
const MOVES: u32 = 1 << 6;
const FOCUS: u32 = 1 << 21;
/// What the desktop calls the window. The first one of a server is 1.
fn happens(s: &mut S, desk: u32, kind: u32, v: &[u32]) { let mut e = [desk, kind, 0, 0, 0, 0]; e[2..2 + v.len()].copy_from_slice(v); s.event(e, 5000); }
/// Kind, detail, event window, child, place in it, and state of an input event.
fn input(e: &[u8]) -> (u8, u8, u32, u32, i16, i16, u16) { (e[0], e[1], u32at(e, 12), u32at(e, 16), i16at(e, 24), i16at(e, 26), u16at(e, 28)) }
fn shown(s: &mut S, p: &mut P, mask: u32) -> u32 { let w = p.window(s, ROOT, [0, 0, 100, 80], EVENTS, &[mask]); p.map(s, w); p.hear(s); w }
#[test]
fn keys_are_the_right_ones() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let w = shown(&mut s, &mut p, KEYS);
    let r = p.ask(&mut s, q(101, 0).b(&[8, 248, 0, 0]));
    let per = r[1] as usize;
    assert_eq!(r.len(), 32 + 248 * per * 4);
    let sym = |code: u8, shift: usize| u32at(&r, 32 + ((code as usize - 8) * per + shift) * 4);
    // Every row of the kernel's table, by the numbers its keyboard gives.
    let rows = [(1u32, "\x1b1234567890-=\x7f\tqwertyuiop[]\r", "\x1b!@#$%^&*()_+\x7f\tQWERTYUIOP{}\r"), (30, "asdfghjkl;'`", "ASDFGHJKL:\"~"), (43, "\\zxcvbnm,./", "|ZXCVBNM<>?"), (57, " ", " ")];
    let named = |c: u8| match c { 0x1b => 0xFF1B, 0x7f => 0xFF08, b'\t' => 0xFF09, b'\r' => 0xFF0D, c => c as u32 };
    for (first, plain, shift) in rows {
        for (i, (a, b)) in plain.bytes().zip(shift.bytes()).enumerate() {
            let scan = first + i as u32;
            happens(&mut s, 1, 1, &[scan, a as u32, 0]);
            let e = p.hear(&mut s);
            assert_eq!((e.len(), e[0][0], e[0][1] as u32, u32at(&e[0], 12)), (1, 2, scan + 8, w), "{scan}");
            assert_eq!(sym(e[0][1], 0), named(a), "{scan}");
            if b > b' ' && b < 127 { assert_eq!(sym(e[0][1], 1), named(b), "{scan}"); }
        }
    }
    // Those the kernel marks: Home, Up, Page Up, Left, Right, End, Down, Page Down, Insert, Delete, right Ctrl and Alt, and Enter.
    for (scan, code, name) in [(0xC7, 110, 0xFF50), (0xC8, 111, 0xFF52), (0xC9, 112, 0xFF55), (0xCB, 113, 0xFF51), (0xCD, 114, 0xFF53), (0xCF, 115, 0xFF57), (0xD0, 116, 0xFF54), (0xD1, 117, 0xFF56), (0xD2, 118, 0xFF63), (0xD3, 119, 0xFFFF), (0x9D, 105, 0xFFE4), (0xB8, 108, 0xFFEA), (0x9C, 104, 0xFF8D)] {
        happens(&mut s, 1, 6, &[scan, 0, 0]);
        assert_eq!((p.hear(&mut s)[0][..2].to_vec(), sym(code, 0)), (vec![3, code], name));
    }
    // F1, F10, F11, F12 and the number pad's 7 and dot.
    assert_eq!([67, 76, 95, 96, 79, 91].map(|c| sym(c, 0)), [0xFFBE, 0xFFC7, 0xFFC8, 0xFFC9, 0xFFB7, 0xFFAE]);
    // Qt reads four meanings of each key whatever the answer says, and took what lay behind it in memory for two of them.
    assert_eq!((per, sym(38, 2), sym(38, 3)), (4, 0, 0));
    // The keys that shift are the ones the keyboard's list has.
    let m = p.ask(&mut s, q(119, 0));
    let list: Vec<Vec<u32>> = m[32..].chunks(m[1] as usize).map(|k| k.iter().filter(|k| **k != 0).map(|k| sym(*k, 0)).collect()).collect();
    assert_eq!(list, [vec![0xFFE1, 0xFFE2], vec![0xFFE5], vec![0xFFE3, 0xFFE4], vec![0xFFE9, 0xFFEA], vec![], vec![], vec![], vec![]]);
    // Numbers that are no key do no harm.
    for scan in [0, 0x59, 0x80, 0xFF, 0x1FF, !0] { happens(&mut s, 1, 1, &[scan, 0, 0]); }
    assert!(p.hear(&mut s).is_empty());
    assert_eq!(p.error(&mut s, q(101, 0).b(&[200, 100, 0, 0])), 2);
}
#[test]
fn shift_keys_and_caps_lock() {
    let mut s = server();
    let mut p = P::new(&mut s);
    shown(&mut s, &mut p, KEYS);
    let state = |s: &mut S, scan: u32, ch: u8, mods: u32| { happens(s, 1, 1, &[scan, ch as u32, mods]); u16at(&p.hear(s)[0], 28) };
    // Shift itself comes before it counts.
    assert_eq!(state(&mut s, 42, 0, 1), 0);
    assert_eq!([state(&mut s, 30, b'A', 1), state(&mut s, 30, 1, 2), state(&mut s, 30, b'a', 4), state(&mut s, 30, b'a', 0)], [1, 4, 8, 0]);
    // So does Caps Lock. The desktop says whether it is on, with every key.
    assert_eq!([state(&mut s, 58, 0, 16), state(&mut s, 30, b'A', 16), state(&mut s, 2, b'1', 16), state(&mut s, 30, b'a', 17), state(&mut s, 58, 0, 0), state(&mut s, 30, b'a', 0)], [0, 2, 2, 3, 3, 0]);
}
/// The four signs of a key, and the keys that shift.
fn table(s: &mut S, p: &mut P) -> (Vec<[u32; 4]>, Vec<Vec<u8>>) {
    let (r, m) = (p.ask(s, q(101, 0).b(&[8, 248, 0, 0])), p.ask(s, q(119, 0)));
    assert_eq!(r[1], 4);
    ([[0; 4]; 8].into_iter().chain(r[32..].chunks(16).map(|k| [0, 4, 8, 12].map(|i| u32at(k, i)))).collect(), m[32..].chunks(m[1] as usize).map(|k| k.iter().copied().filter(|k| *k != 0).collect()).collect())
}
#[test]
fn a_german_keyboard_is_a_german_one_for_programs() {
    let mut s = server();
    s.input.layout = 2;
    let mut p = P::new(&mut s);
    let w = shown(&mut s, &mut p, KEYS);
    let (keys, shifts) = table(&mut s, &mut p);
    let of = |scan: usize| keys[scan + 8];
    let c = |c: char| c as u32;
    assert_eq!([of(0x15), of(0x27), of(0x10)], [[c('z'), c('Z'), 0, 0], [0xF6, 0xD6, 0, 0], [c('q'), c('Q'), c('@'), c('@')]]);
    // The euro has a number of its own, and the capital of the sharp s only that of its character. The pad has a comma.
    assert_eq!([of(0x12), of(0x0C), of(0x56), of(0x53)], [[c('e'), c('E'), 0x20AC, 0x20AC], [0xDF, c('?'), 0x5C, 0x0100_1E9E], [c('<'), c('>'), c('|'), c('|')], [0xFFAC, 0xFFAC, 0, 0]]);
    // Without a third level there is none: Space and Enter are the same with right Alt. That key is Mode_switch, and alone.
    assert_eq!((of(0x39), keys[36], keys[108], &shifts[3], &shifts[7]), ([32, 32, 0, 0], [0xFF0D, 0xFF0D, 0, 0], [0xFF7E, 0xFF7E, 0, 0], &vec![64], &vec![108]));
    let state = |s: &mut S, p: &mut P, kind: u32, scan: u32, mods: u32| { happens(s, 1, kind, &[scan, 0, mods, 2]); let e = p.hear(s); assert_eq!((e.len(), u32at(&e[0], 12)), (1, w)); (e[0][1], u16at(&e[0], 28)) };
    assert_eq!([state(&mut s, &mut p, 1, 0xB8, 8), state(&mut s, &mut p, 1, 0x10, 8), state(&mut s, &mut p, 6, 0xB8, 0), state(&mut s, &mut p, 1, 0x10, 0)], [(108, 0), (24, 0x80), (108, 0x80), (24, 0)]);
}
/// GTK 4 goes by a field that only XInput's events have.
#[test]
fn xinput_tells_the_third_level() {
    let mut s = server();
    s.input.layout = 2;
    let mut p = P::new(&mut s);
    let w = shown(&mut s, &mut p, KEYS);
    p.fine(&mut s, choose(w, 1, 0b1100));
    let mut told = |mods: u32| { happens(&mut s, 1, 1, &[0x10, 0, mods, 2]); let e = p.hear(&mut s); assert_eq!((e.len(), e[0][0]), (1, 35)); (u32at(&e[0], 72), e[0][76..80].to_vec()) };
    assert_eq!([told(0), told(8), told(9), told(1)], [(0, vec![0; 4]), (0x80, vec![1, 0, 0, 1]), (0x81, vec![1, 0, 0, 1]), (1, vec![0; 4])]);
}
/// A person chooses another keyboard while programs run. All are told, once and before the first key, and ask again.
#[test]
fn programs_hear_of_a_new_keyboard() {
    let mut s = server();
    let (mut p, o) = (P::new(&mut s), P::new(&mut s));
    shown(&mut s, &mut p, KEYS | MOVES);
    happens(&mut s, 1, 1, &[0x15, 121, 0, 0]);
    assert_eq!(p.hear(&mut s).iter().map(|e| e[0]).collect::<Vec<_>>(), [2]);
    assert!(o.hear(&mut s).is_empty());
    happens(&mut s, 1, 1, &[0x15, 122, 0, 2]);
    let e = p.hear(&mut s);
    assert_eq!(e.iter().map(|e| (e[0], if e[0] == 34 { e[4..7].to_vec() } else { vec![] })).collect::<Vec<_>>(), [(34, vec![1, 8, 248]), (34, vec![0, 0, 0]), (2, vec![])]);
    assert_eq!(o.hear(&mut s).iter().map(|e| e[0]).collect::<Vec<_>>(), [34, 34]);
    assert_eq!(table(&mut s, &mut p).0[0x15 + 8][0], 'z' as u32);
    // The mouse says nothing about it, and neither does the next key.
    happens(&mut s, 1, 2, &[5, 5]);
    happens(&mut s, 1, 6, &[0x15, 122, 0, 2]);
    assert!(p.hear(&mut s).iter().all(|e| e[0] != 34) && o.hear(&mut s).is_empty());
    assert_eq!(table(&mut s, &mut p).0[0x15 + 8][0], 'z' as u32);
    // A number that is no layout is the first one, and stops nothing.
    happens(&mut s, 1, 1, &[0x15, 121, !0, !0]);
    p.hear(&mut s);
    assert_eq!(table(&mut s, &mut p).0[0x15 + 8][0], 'y' as u32);
}
#[test]
fn keys_go_where_the_keyboard_is() {
    let mut s = server();
    let (mut p, mut o) = (P::new(&mut s), P::new(&mut s));
    let w = p.window(&mut s, ROOT, [0, 0, 100, 80], EVENTS, &[KEYS | FOCUS]);
    let kid = p.window(&mut s, w, [0, 0, 20, 20], EVENTS, &[KEYS | FOCUS]);
    p.map(&mut s, kid);
    p.map(&mut s, w);
    let e = p.hear(&mut s);
    assert_eq!((kinds(&e), u32at(&e[0], 4)), (vec![9], w));
    let focus = |s: &mut S, p: &P| { let r = p.ask(s, q(43, 0)); u32at(&r, 8) };
    assert_eq!(focus(&mut s, &p), w);
    // Into the child: the parent hears it went inwards, the child that it came from outside.
    p.say(&mut s, q(42, 1).w(kid).w(0));
    let e = p.hear(&mut s);
    assert_eq!(e.iter().map(|e| (e[0], e[1], u32at(e, 4))).collect::<Vec<_>>(), [(10, 2, w), (9, 0, kid)]);
    happens(&mut s, 1, 1, &[30, 97, 0]);
    let e = p.hear(&mut s);
    assert_eq!((e.len(), u32at(&e[0], 12)), (1, kid));
    // Another program's window comes to the front and has the keyboard. Taking it back isn't possible.
    let ow = shown(&mut s, &mut o, KEYS);
    assert_eq!((kinds(&p.hear(&mut s)), focus(&mut s, &o), focus(&mut s, &p)), (vec![10, 10], ow, 1));
    p.fine(&mut s, q(42, 1).w(kid).w(0));
    assert_eq!(focus(&mut s, &o), ow);
    happens(&mut s, 2, 1, &[30, 97, 0]);
    assert_eq!((o.hear(&mut s).len(), p.hear(&mut s).len()), (1, 0));
    // The person clicks the first one: nobody says so but the click.
    happens(&mut s, 1, 3, &[50, 50, 1, 0]);
    assert_eq!((focus(&mut s, &p), focus(&mut s, &o)), (w, 1));
    // Keys that arrive at a menu are for the window with the keyboard.
    let menu = p.window(&mut s, ROOT, [0, 0, 9, 9], OVERRIDE | EVENTS, &[1, KEYS]);
    p.map(&mut s, menu);
    p.hear(&mut s);
    happens(&mut s, 3, 1, &[30, 97, 0]);
    assert_eq!(u32at(&p.hear(&mut s)[0], 12), w);
    // A window that isn't shown can't have it, and when it goes, it goes to the one around it.
    p.fine(&mut s, q(42, 2).w(kid).w(0));
    p.fine(&mut s, q(10, 0).w(kid));
    assert_eq!((focus(&mut s, &p), p.error(&mut s, q(42, 2).w(kid).w(0))), (w, 8));
}
/// A program that wants to lie above all others is put there by the desktop: a browser does that when it is given another page.
#[test]
fn a_program_brings_its_window_forward() {
    let mut s = server();
    let (mut a, mut b) = (P::new(&mut s), P::new(&mut s));
    let w = shown(&mut s, &mut a, EVENTS);
    let other = shown(&mut s, &mut b, EVENTS);
    let desk = |s: &S| s.desk.wins.keys().copied().collect::<Vec<_>>();
    let (first, second) = (desk(&s)[0], desk(&s)[1]);
    let above = |w: u32, how: u32| q(12, 0).w(w).h(1 << 6).h(0).w(how);
    a.fine(&mut s, above(w, 0));
    assert_eq!(s.desk.raised, [first]);
    b.fine(&mut s, above(other, 0));
    // Also when the server itself had it on top already.
    b.fine(&mut s, above(other, 0));
    assert_eq!(s.desk.raised, [first, second, second]);
    // Not by going down, above one certain other, with a window inside, one that isn't shown, or a menu.
    let kid = a.window(&mut s, w, [0, 0, 20, 20], EVENTS, &[EVENTS]);
    a.map(&mut s, kid);
    let hidden = a.window(&mut s, ROOT, [0, 0, 20, 20], EVENTS, &[EVENTS]);
    let menu = a.window(&mut s, ROOT, [0, 0, 20, 20], EVENTS | 1 << 9, &[1, EVENTS]);
    a.map(&mut s, menu);
    for r in [above(w, 1), above(w, 3), above(kid, 0), above(hidden, 0), above(menu, 0), q(12, 0).w(w).h(3 << 5).h(0).w(menu).w(0)] { a.fine(&mut s, r); }
    assert_eq!(s.desk.raised.len(), 3);
    // Nor another program's.
    assert_ne!(b.error(&mut s, above(w, 0)), 0);
    assert_eq!(s.desk.raised.len(), 3);
}
#[test]
fn a_click_brings_the_keyboard_back() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let w = shown(&mut s, &mut p, KEYS);
    let kid = p.window(&mut s, w, [0, 0, 20, 20], EVENTS, &[KEYS]);
    let types = |s: &mut S| { p.hear(s); happens(s, 1, 1, &[30, 97, 0]); happens(s, 1, 6, &[30, 97, 0]); p.hear(s).iter().filter(|e| e[0] == 2).map(|e| u32at(e, 12)).collect::<Vec<_>>() };
    // The one with the keyboard goes, and it is to follow the pointer: that is the window in front.
    p.map(&mut s, kid);
    p.fine(&mut s, q(42, 1).w(kid).w(0));
    assert_eq!(types(&mut s), [kid]);
    p.fine(&mut s, q(10, 0).w(kid));
    assert_eq!(types(&mut s), [w]);
    for to in [1, ROOT] { p.fine(&mut s, q(42, 0).w(to).w(0)); assert_eq!(types(&mut s), [w], "{to}"); }
    // Given to nobody, it stays there until the person clicks.
    p.fine(&mut s, q(42, 0).w(0).w(0));
    assert_eq!(types(&mut s), []);
    happens(&mut s, 1, 3, &[50, 50, 1, 0]);
    happens(&mut s, 1, 4, &[50, 50, 1]);
    assert_eq!(types(&mut s), [w]);
}
/// A browser gives the keyboard to a bubble without a frame, to go back to the one around it. Around it is only the screen, and that means the window in front.
#[test]
fn a_bubble_that_goes_gives_the_keyboard_back() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let w = shown(&mut s, &mut p, KEYS);
    let types = |s: &mut S, p: &P| { p.hear(s); happens(s, 1, 1, &[30, 97, 0]); happens(s, 1, 6, &[30, 97, 0]); p.hear(s).iter().filter(|e| e[0] == 2).map(|e| u32at(e, 12)).collect::<Vec<_>>() };
    // Hidden, and gone for good.
    for end in [10, 4] {
        let bubble = p.window(&mut s, ROOT, [0, 0, 9, 9], OVERRIDE | EVENTS, &[1, KEYS]);
        p.map(&mut s, bubble);
        p.fine(&mut s, q(42, 2).w(bubble).w(0));
        assert_eq!(types(&mut s, &p), [bubble]);
        p.fine(&mut s, q(end, 0).w(bubble));
        assert_eq!(types(&mut s, &p), [w], "{end}");
    }
    // One that wants nobody to have it then is obeyed.
    let bubble = p.window(&mut s, ROOT, [0, 0, 9, 9], OVERRIDE | EVENTS, &[1, KEYS]);
    p.map(&mut s, bubble);
    p.fine(&mut s, q(42, 0).w(bubble).w(0));
    p.fine(&mut s, q(10, 0).w(bubble));
    assert_eq!(types(&mut s, &p), []);
}
#[test]
fn a_window_that_closes_holds_no_shift_key() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let (_w, last) = (shown(&mut s, &mut p, CLICKS), shown(&mut s, &mut p, CLICKS));
    // Alt goes down for the last one, which closes. Whoever is in front then hears that Alt is up, and that may be nobody here.
    happens(&mut s, 2, 1, &[56, 0, 4]);
    p.fine(&mut s, q(4, 0).w(last));
    p.hear(&mut s);
    happens(&mut s, 1, 3, &[5, 5, 1, 0]);
    assert_eq!(input(&p.hear(&mut s)[0]).6, 0);
}
#[test]
fn held_keys_are_told_only_to_whom_they_were_typed() {
    let mut s = server();
    let (mut p, mut o) = (P::new(&mut s), P::new(&mut s));
    let held = |s: &mut S, p: &P| { let r = p.ask(s, q(44, 0)); (0..256).filter(|k| r[8 + k / 8] >> (k % 8) & 1 == 1).collect::<Vec<_>>() };
    shown(&mut s, &mut p, KEYS);
    happens(&mut s, 1, 1, &[30, 97, 0]);
    assert_eq!((held(&mut s, &p), held(&mut s, &o)), (vec![38], vec![]));
    happens(&mut s, 1, 6, &[30, 97, 0]);
    assert_eq!(held(&mut s, &p), []);
    // A menu of the first is open when the other one shows a window. What is typed into the menu stays the first one's.
    let menu = p.window(&mut s, ROOT, [0, 0, 9, 9], OVERRIDE | EVENTS, &[1, KEYS]);
    p.map(&mut s, menu);
    shown(&mut s, &mut o, KEYS);
    happens(&mut s, 2, 1, &[31, 115, 0]);
    assert_eq!((held(&mut s, &p), held(&mut s, &o)), (vec![39], vec![]));
    // Where a key is let go after the keyboard went elsewhere isn't known, so nothing stays held.
    happens(&mut s, 1, 1, &[30, 97, 0]);
    happens(&mut s, 3, 1, &[32, 100, 0]);
    assert_eq!((held(&mut s, &p), held(&mut s, &o)), (vec![], vec![40]));
}
#[test]
fn programs_that_take_the_keyboard_themselves() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let (protocols, take, hints) = (p.atom(&mut s, "WM_PROTOCOLS"), p.atom(&mut s, "WM_TAKE_FOCUS"), 35);
    let w = p.window(&mut s, ROOT, [0, 0, 100, 80], EVENTS, &[FOCUS]);
    p.set(&mut s, 0, w, protocols, 4, 32, &take.to_le_bytes());
    p.set(&mut s, 0, w, hints, 35, 32, &[1, 0, 0, 0, 0, 0, 0, 0]);
    p.map(&mut s, w);
    let e = p.hear(&mut s);
    assert_eq!((kinds(&e), u32at(&e[0], 8), u32at(&e[0], 12), u32at(&e[0], 16) > 0), (vec![33], protocols, take, true));
}
#[test]
fn clicks_find_the_innermost_window_that_wants_them() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let w = p.window(&mut s, ROOT, [0, 0, 100, 80], EVENTS, &[CLICKS]);
    let a = p.window(&mut s, w, [10, 10, 50, 50], EVENTS, &[0]);
    let b = p.window(&mut s, a, [10, 10, 20, 20], EVENTS, &[CLICKS]);
    let c = p.window(&mut s, a, [40, 40, 10, 10], 1 << 12, &[4]);
    for x in [b, c, a, w] { p.map(&mut s, x); }
    p.hear(&mut s);
    let click = |s: &mut S, x: u32, y: u32, n: u32| { happens(s, 1, 3, &[x, y, n, 0]); happens(s, 1, 4, &[x, y, n]); p.hear(s).iter().map(|e| input(e)).collect::<Vec<_>>() };
    assert_eq!(click(&mut s, 25, 26, 1), [(4, 1, b, 0, 5, 6, 0), (5, 1, b, 0, 5, 6, 0x100)]);
    // `a` doesn't care, so its parent hears which child it was in. The right button is X11's third.
    assert_eq!(click(&mut s, 15, 16, 2), [(4, 3, w, a, 15, 16, 0), (5, 3, w, a, 15, 16, 0x400)]);
    // `c` keeps presses from its parents.
    assert_eq!(click(&mut s, 55, 55, 1), [(5, 1, w, a, 55, 55, 0x100)]);
}
#[test]
fn a_held_button_keeps_the_mouse() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let w = p.window(&mut s, ROOT, [0, 0, 100, 80], EVENTS, &[CLICKS | MOVES]);
    let a = p.window(&mut s, w, [10, 10, 20, 20], EVENTS, &[CLICKS | 1 << 13]);
    p.map(&mut s, a);
    p.map(&mut s, w);
    p.hear(&mut s);
    let hear = |s: &mut S| p.hear(s).iter().map(|e| input(e)).collect::<Vec<_>>();
    // Moving with a button is something else than moving.
    happens(&mut s, 1, 2, &[12, 12, 0]);
    assert_eq!(hear(&mut s), [(6, 0, w, a, 12, 12, 0)]);
    happens(&mut s, 1, 3, &[12, 12, 1, 0]);
    happens(&mut s, 1, 2, &[90, 70, 1]);
    happens(&mut s, 1, 2, &[-5i32 as u32, 200, 1]);
    // Both buttons, and only one release from the desktop.
    happens(&mut s, 1, 3, &[90, 70, 2, 0]);
    happens(&mut s, 1, 4, &[90, 70, 2]);
    happens(&mut s, 1, 2, &[91, 70, 0]);
    assert_eq!(hear(&mut s), [(4, 1, a, 0, 2, 2, 0), (6, 0, a, 0, 80, 60, 0x100), (6, 0, a, 0, -15, 190, 0x100), (6, 0, a, 0, 80, 60, 0x100), (4, 3, a, 0, 80, 60, 0x100), (5, 1, a, 0, 80, 60, 0x500), (5, 3, a, 0, 80, 60, 0x400), (6, 0, w, 0, 91, 70, 0)]);
}
#[test]
fn a_menu_opened_by_a_held_button() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let w = shown(&mut s, &mut p, CLICKS | CROSSINGS | MOVES);
    let r = p.ask(&mut s, q(40, 0).w(w).w(ROOT).i(10).i(20));
    let m = p.window(&mut s, ROOT, [i16at(&r, 12), i16at(&r, 14), 50, 50], OVERRIDE | EVENTS, &[1, CLICKS | CROSSINGS | MOVES]);
    happens(&mut s, 1, 3, &[10, 10, 1, 0]);
    // It opens while the button is down, and takes the mouse. The desktop still tells the window where the press was.
    p.map(&mut s, m);
    assert_eq!(p.ask(&mut s, q(26, 1).w(m).h((CLICKS | CROSSINGS) as u16).b(&[1, 1]).ws(&[0, 0, 0]))[1], 0);
    p.hear(&mut s);
    happens(&mut s, 1, 2, &[20, 40, 1]);
    happens(&mut s, 1, 4, &[20, 40, 1]);
    let e: Vec<_> = p.hear(&mut s).iter().map(|e| input(e)).filter(|e| matches!(e.0, 5 | 6 | 7)).map(|e| (e.0, e.2, e.4, e.5)).collect();
    assert_eq!(e, [(7, m, 10, 20), (6, m, 10, 20), (5, m, 10, 20)]);
}
// ---- XInput 2 ----
const XI: u8 = 129;
/// Chooses what a window is told: a bit for each kind of event, for one device or 0 for all and 1 for both main ones.
fn choose(w: u32, device: u16, mask: u32) -> Q { q(XI, 46).w(w).h(1).h(0).h(device).h(1).w(mask) }
/// An event as its kind, the device, what it is about, the window, the child, the place in the window, the buttons and the keys that shift.
type Xi = (u16, u16, u32, u32, u32, i32, i32, u32, u32);
fn xi(e: &[u8]) -> Xi {
    assert_eq!((e[0], e[1], u32at(e, 20), e.len()), (35, XI, ROOT, 84), "{e:?}");
    // One group of buttons, no other values, and the device it comes from. The keys that shift are those held and those that lock.
    assert_eq!((u16at(e, 48), u16at(e, 50), u16at(e, 52)), (1, 0, if u16at(e, 10) == 2 { 4 } else { 3 }));
    assert_eq!(u32at(e, 72), u32at(e, 60) | u32at(e, 64) | u32at(e, 68));
    (u16at(e, 8), u16at(e, 10), u32at(e, 16), u32at(e, 24), u32at(e, 28), u32at(e, 40) as i32 >> 16, u32at(e, 44) as i32 >> 16, u32at(e, 80), u32at(e, 72))
}
#[test]
fn xinput_says_what_there_is() {
    let mut s = server();
    let p = P::new(&mut s);
    let r = p.ask(&mut s, q(98, 0).h(15).h(0).b(b"XInputExtension"));
    assert_eq!(r[8..12], [1, XI, 64, 128]);
    let r = p.ask(&mut s, q(99, 0));
    assert_eq!((r[1], &r[32..60]), (6, &b"\x0cBIG-REQUESTS\x0fXInputExtension"[..28]));
    // The older version's question comes first. Then the lower of what is asked for and what there is.
    let r = p.ask(&mut s, q(XI, 1).h(15).h(0).b(b"XInputExtension"));
    assert_eq!((r[1], u16at(&r, 8), r[12]), (1, 2, 1));
    let mut version = |a, b| { let r = p.ask(&mut s, q(XI, 47).h(a).h(b)); (r[0], u16at(&r, 8), u16at(&r, 10)) };
    assert_eq!([version(2, 4), version(2, 0), version(3, 1), version(2, 1), version(2, 2), version(9, 0)], [(1, 2, 2), (1, 2, 0), (1, 2, 2), (1, 2, 1), (1, 2, 2), (1, 2, 2)]);
    assert_eq!(p.error(&mut s, q(XI, 47).h(1).h(9)), 2);
    // The first version's list has the same two and says nothing of what they can do: no classes, no kinds with a name. Brave ends when it is empty.
    let r = p.ask(&mut s, q(XI, 2));
    assert_eq!((r[1], u32at(&r, 4), &r[8..32]), (2, 12, &[&[2][..], &[0; 23]].concat()[..]));
    assert_eq!(r[32..], [&[0, 0, 0, 0, 2, 0, 0, 0, 0, 0, 0, 0, 3, 0, 1, 0, 13][..], b"AXIOM pointer\x0eAXIOM keyboard", &[0; 3]].concat());
    // One pointer and one keyboard, which belong together, and the mouse that moves the pointer.
    let mut list = |d: u16| { let r = p.ask(&mut s, q(XI, 48).h(d).h(0)); let mut at = 32; (0..u16at(&r, 8)).map(|_| {
        let (id, kind, with, classes, name, on) = (u16at(&r, at), u16at(&r, at + 2), u16at(&r, at + 4), u16at(&r, at + 6), u16at(&r, at + 8) as usize, r[at + 10]);
        at += 12 + name.next_multiple_of(4);
        let mut have = vec![];
        for _ in 0..classes { have.push(u16at(&r, at)); assert_eq!(u16at(&r, at + 4), id); at += u16at(&r, at + 2) as usize * 4; }
        assert_eq!(on, 1);
        (id, kind, with, have)
    }).collect::<Vec<_>>() };
    let (pointer, keys, mouse) = ((2, 1, 3, vec![1, 2, 2]), (3, 2, 2, vec![0]), (4, 3, 2, vec![1, 2, 2]));
    assert_eq!([list(0), list(1), list(2), list(3), list(4)], [vec![pointer.clone(), keys.clone(), mouse.clone()], vec![pointer.clone(), keys.clone()], vec![pointer], vec![keys], vec![mouse]]);
    assert_eq!([5, 0xFFFF].map(|d| p.error(&mut s, q(XI, 48).h(d).h(0))), [128; 2]);
    let r = p.ask(&mut s, q(XI, 45).w(0));
    assert_eq!((r[8], u16at(&r, 10)), (1, 2));
    // What a device is called and so on: nothing.
    let r = p.ask(&mut s, q(XI, 59).h(2).b(&[0, 0]).ws(&[1, 0, 0, 100]));
    assert_eq!((r[0], u32at(&r, 8), u32at(&r, 16)), (1, 0, 0));
    assert_eq!(u16at(&p.ask(&mut s, q(XI, 56).h(3).h(0)), 8), 0);
    assert_eq!([0, 39, 61, 62, 255].map(|n| p.error(&mut s, q(XI, n))), [1; 5]);
}
#[test]
fn xinput_events_come_instead_of_the_others() {
    let mut s = server();
    let mut p = P::new(&mut s);
    // Both kinds are wanted, on both windows.
    let w = p.window(&mut s, ROOT, [0, 0, 100, 80], EVENTS, &[KEYS | CLICKS | MOVES]);
    let a = p.window(&mut s, w, [10, 10, 20, 20], EVENTS, &[CLICKS]);
    p.fine(&mut s, choose(w, 1, 0b1111100));
    p.map(&mut s, a);
    p.map(&mut s, w);
    p.hear(&mut s);
    let hear = |s: &mut S| p.hear(s).iter().map(|e| xi(e)).collect::<Vec<_>>();
    happens(&mut s, 1, 2, &[50, 60, 0]);
    happens(&mut s, 1, 3, &[50, 60, 1, 0]);
    happens(&mut s, 1, 2, &[-7i32 as u32, 61, 1]);
    happens(&mut s, 1, 4, &[-7i32 as u32, 61, 1]);
    assert_eq!(hear(&mut s), [(6, 2, 0, w, 0, 50, 60, 0, 0), (4, 2, 1, w, 0, 50, 60, 0, 0), (6, 2, 0, w, 0, -7, 61, 2, 0), (5, 2, 1, w, 0, -7, 61, 2, 0)]);
    happens(&mut s, 1, 1, &[42, 0, 1]);
    happens(&mut s, 1, 1, &[30, b'A' as u32, 1]);
    happens(&mut s, 1, 6, &[30, 0, 1]);
    assert_eq!(hear(&mut s).iter().map(|e| (e.0, e.1, e.2, e.3, e.8)).collect::<Vec<_>>(), [(2, 3, 50, w, 0), (2, 3, 38, w, 1), (3, 3, 38, w, 1)]);
    // The wheel, with the pointer back inside.
    happens(&mut s, 1, 2, &[50, 60, 0]);
    happens(&mut s, 1, 7, &[1, 0, 0]);
    assert_eq!(hear(&mut s).iter().map(|e| (e.0, e.2)).collect::<Vec<_>>(), [(6, 0), (4, 5), (5, 5)]);
    happens(&mut s, 1, 6, &[42, 0, 0]);
    p.hear(&mut s);
    // The innermost window that wants to know comes first, in whichever way it does.
    happens(&mut s, 1, 3, &[15, 16, 1, 0]);
    happens(&mut s, 1, 4, &[15, 16, 1]);
    let e: Vec<_> = p.hear(&mut s).iter().filter(|e| e[0] != 35).map(|e| input(e)).collect();
    assert_eq!(e, [(4, 1, a, 0, 5, 6, 0), (5, 1, a, 0, 5, 6, 0x100)]);
    // And moves, which it didn't ask for, go to the one around it.
    happens(&mut s, 1, 2, &[16, 16, 0]);
    assert_eq!(hear(&mut s), [(6, 2, 0, w, a, 16, 16, 0, 0)]);
    // Chosen again, less. Then the others come back.
    let r = p.ask(&mut s, q(XI, 60).w(w));
    assert_eq!((u16at(&r, 8), u16at(&r, 32), u16at(&r, 34), u32at(&r, 36)), (1, 1, 1, 0b1111100));
    p.fine(&mut s, choose(w, 1, 0));
    assert_eq!(u16at(&p.ask(&mut s, q(XI, 60).w(w)), 8), 0);
    happens(&mut s, 1, 2, &[50, 61, 0]);
    assert_eq!(kinds(&p.hear(&mut s)), [6]);
    // Where the pointer is.
    let r = p.ask(&mut s, q(XI, 40).w(a).h(2).h(0));
    assert_eq!((u32at(&r, 8), u32at(&r, 12), u32at(&r, 24) as i32 >> 16, u32at(&r, 28) as i32 >> 16, r[32], u16at(&r, 34), r.len()), (ROOT, 0, 40, 51, 1, 1, 60));
}
#[test]
fn xinput_tells_what_is_entered_and_who_has_the_keyboard() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let w = p.window(&mut s, ROOT, [0, 0, 100, 80], EVENTS, &[CROSSINGS | FOCUS]);
    p.fine(&mut s, choose(w, 2, 0b11 << 7));
    p.fine(&mut s, choose(w, 3, 0b11 << 9));
    p.map(&mut s, w);
    // Kind, device, mode and way, window, place, and the window with the keyboard.
    let look = |e: &Vec<u8>| { assert_eq!((e[0], e[1], u32at(e, 20), e.len(), u16at(e, 50)), (35, XI, ROOT, 76, 1)); (u16at(e, 8), u16at(e, 10), e[18], e[19], u32at(e, 24), u32at(e, 40) as i32 >> 16, u32at(e, 44) as i32 >> 16, e[48], e[49]) };
    let e = p.hear(&mut s);
    assert_eq!(e.iter().map(look).map(|e| (e.0, e.1, e.2, e.4)).collect::<Vec<_>>(), [(9, 3, 0, w)]);
    happens(&mut s, 1, 2, &[5, 6, 0]);
    happens(&mut s, 1, 2, &[-5i32 as u32, 6, 0]);
    let e = p.hear(&mut s);
    assert_eq!(e.iter().map(look).map(|e| (e.0, e.1, e.2, e.4, e.5, e.6, e.7, e.8)).collect::<Vec<_>>(), [(7, 2, 0, w, 5, 6, 1, 1), (8, 2, 0, w, -5, 6, 1, 1)]);
    let mut o = P::new(&mut s);
    shown(&mut s, &mut o, 0);
    assert_eq!(p.hear(&mut s).iter().map(look).map(|e| (e.0, e.1, e.4)).collect::<Vec<_>>(), [(10, 3, w)]);
    assert_eq!(u32at(&p.ask(&mut s, q(XI, 50).h(3).h(0)), 8), 1);
    happens(&mut s, 1, 3, &[5, 6, 1, 0]);
    assert_eq!(u32at(&p.ask(&mut s, q(XI, 50).h(3).h(0)), 8), w);
    p.fine(&mut s, q(XI, 49).w(0).w(0).h(3).h(0));
    assert_eq!(u32at(&p.ask(&mut s, q(XI, 50).h(3).h(0)), 8), 0);
}
#[test]
fn xinput_grabs() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let w = p.window(&mut s, ROOT, [0, 0, 100, 80], EVENTS, &[KEYS | CLICKS | MOVES]);
    let a = p.window(&mut s, w, [10, 10, 20, 20], EVENTS, &[CLICKS | MOVES]);
    for x in [a, w] { p.map(&mut s, x); }
    p.fine(&mut s, choose(a, 2, 0b1110000));
    p.hear(&mut s);
    let hear = |s: &mut S| p.hear(s).iter().map(|e| if e[0] == 35 { let e = xi(e); (e.0 + 100, e.3, e.5, e.6) } else { let e = input(e); (e.0 as u16, e.2, e.4 as i32, e.5 as i32) }).collect::<Vec<_>>();
    // A held button keeps the mouse where it was pressed, in the same way.
    happens(&mut s, 1, 3, &[12, 12, 1, 0]);
    happens(&mut s, 1, 2, &[60, 60, 1]);
    happens(&mut s, 1, 4, &[60, 60, 1]);
    happens(&mut s, 1, 2, &[61, 60, 0]);
    assert_eq!(hear(&mut s), [(106, a, 2, 2), (104, a, 2, 2), (106, a, 50, 50), (105, a, 50, 50), (6, w, 61, 60)]);
    // A program that takes the mouse and the keyboard gets them this way, wherever they go.
    let grab = |w: u32, device: u16, mask: u32| q(XI, 51).w(w).w(0).w(0).h(device).b(&[1, 1, 0, 0]).h(1).w(mask);
    assert_eq!((p.ask(&mut s, grab(w, 2, 0b1110000))[8], p.ask(&mut s, grab(w, 3, 0b1100))[8]), (0, 0));
    p.hear(&mut s);
    happens(&mut s, 1, 2, &[15, 15, 0]);
    happens(&mut s, 1, 1, &[30, 97, 0]);
    assert_eq!(hear(&mut s).iter().map(|e| (e.0, e.1)).collect::<Vec<_>>(), [(106, w), (102, w)]);
    // The old way to change what a grab hears doesn't fit this one.
    p.fine(&mut s, q(30, 0).w(0).w(0).h(0).h(0));
    happens(&mut s, 1, 2, &[15, 16, 0]);
    assert_eq!(hear(&mut s), [(106, w, 15, 16)]);
    // The old way of letting go doesn't matter to which way it was taken.
    p.fine(&mut s, q(XI, 52).w(0).h(2).h(0));
    p.fine(&mut s, q(32, 0).w(0));
    p.hear(&mut s);
    happens(&mut s, 1, 6, &[30, 97, 0]);
    happens(&mut s, 1, 2, &[60, 15, 0]);
    assert_eq!(hear(&mut s), [(3, w, 15, 16), (6, w, 60, 15)]);
    // Taken the old way, it isn't told the new way.
    assert_eq!(p.ask(&mut s, q(26, 0).w(w).h(MOVES as u16).b(&[1, 1]).ws(&[0, 0, 0]))[1], 0);
    p.hear(&mut s);
    happens(&mut s, 1, 2, &[15, 15, 0]);
    assert_eq!(hear(&mut s), [(6, w, 15, 15)]);
    p.fine(&mut s, q(27, 0).w(0));
    // From a key on: Ctrl+A, which is 38, until it is let go. The answer names those that couldn't be had: none.
    let from = |n: u8, detail: u32, kind: u8, mods: &[u32]| q(XI, n).ws(&if n == 54 { vec![0, w, 0, detail] } else { vec![w, detail] }).h(if kind == 0 { 2 } else { 3 }).h(mods.len() as u16);
    let r = p.ask(&mut s, from(54, 38, 1, &[4]).h(1).b(&[1, 1, 1, 0, 0, 0]).w(0b1100).w(4));
    assert_eq!((r[0], u16at(&r, 8)), (1, 0));
    p.hear(&mut s);
    for (kind, k) in [(1, 30), (6, 30)] { happens(&mut s, 1, kind, &[k, 0, 2]); }
    happens(&mut s, 1, 1, &[31, 0, 2]);
    assert_eq!(hear(&mut s).iter().map(|e| e.0).collect::<Vec<_>>(), [102, 103, 2]);
    p.fine(&mut s, from(55, 38, 1, &[4]).b(&[1, 0, 0, 0]).w(4));
    happens(&mut s, 1, 1, &[30, 0, 2]);
    assert_eq!(hear(&mut s).iter().map(|e| e.0).collect::<Vec<_>>(), [2]);
    // Devices and windows that aren't there.
    let mut o = P::new(&mut s);
    let ow = o.window(&mut s, ROOT, [0, 0, 9, 9], 0, &[]);
    assert_eq!([grab(w, 9, 0), grab(ow, 2, 0), choose(ow, 0, 4), choose(w, 9, 4), q(XI, 52).w(0).h(1).h(0)].map(|r| p.error(&mut s, r)), [128, 3, 3, 128, 128]);
    // One that ends while it has the mouse and the keyboard has them no more.
    assert_eq!((p.ask(&mut s, grab(w, 2, !0))[8], p.ask(&mut s, grab(w, 3, !0))[8]), (0, 0));
    s.gone(p.who);
    let ow = shown(&mut s, &mut o, CLICKS | KEYS);
    happens(&mut s, 2, 3, &[5, 5, 1, 0]);
    happens(&mut s, 2, 4, &[5, 5, 1]);
    happens(&mut s, 2, 1, &[30, 97, 0]);
    assert_eq!(o.hear(&mut s).iter().map(|e| (e[0], u32at(e, 12))).collect::<Vec<_>>(), [(4, ow), (5, ow), (2, ow)]);
}
/// Asking to be told everything, from the outermost window, tells a program only what is its own.
#[test]
fn xinput_doesnt_listen_in() {
    let mut s = server();
    let (mut p, mut o) = (P::new(&mut s), P::new(&mut s));
    p.fine(&mut s, choose(ROOT, 0, !0));
    p.fine(&mut s, choose(ROOT, 1, !0));
    let ow = shown(&mut s, &mut o, KEYS | CLICKS | MOVES);
    let does = |s: &mut S, win: u32| {
        for (kind, v) in [(2, [20, 20, 0, 0]), (2, [23, 18, 0, 0]), (3, [23, 18, 1, 0]), (4, [23, 18, 1, 0]), (7, [1, 0, 0, 0]), (1, [30, 97, 0, 0]), (6, [30, 97, 0, 0])] { happens(s, win, kind, &v); }
    };
    does(&mut s, 1);
    assert_eq!((o.hear(&mut s).iter().filter(|e| u32at(e, 12) == ow).count(), p.hear(&mut s).len()), (8, 0));
    // Its own it gets, besides what windows are told: how far the mouse went, buttons and keys.
    let w = p.window(&mut s, ROOT, [0, 0, 100, 80], EVENTS, &[KEYS | CLICKS | MOVES]);
    p.map(&mut s, w);
    p.hear(&mut s);
    does(&mut s, 2);
    let raw: Vec<_> = p.hear(&mut s).iter().filter(|e| e[0] == 35 && u16at(e, 8) >= 13).map(|e| (u16at(e, 8), u16at(e, 10), u32at(e, 16), if u16at(e, 22) > 0 { (u32at(e, 32), u32at(e, 36) as i32, u32at(e, 44) as i32, e.len()) } else { (0, 0, 0, e.len()) })).collect();
    let none = (0, 0, 0, 32);
    assert_eq!(raw[1..], [(17, 2, 0, (3, 3, -2, 68)), (15, 2, 1, none), (16, 2, 1, none), (15, 2, 5, none), (16, 2, 5, none), (13, 3, 38, none), (14, 3, 38, none)]);
    assert_eq!(raw[0].0, 17);
    assert_eq!(o.hear(&mut s).iter().filter(|e| matches!(e[0], 2..=6 | 35)).count(), 0);
}
#[test]
fn xinput_keeps_to_a_programs_own_windows() {
    let mut s = server();
    let (p, mut o) = (P::new(&mut s), P::new(&mut s));
    let ow = shown(&mut s, &mut o, KEYS | CLICKS);
    let grab = |w: u32| q(XI, 54).ws(&[0, w, 0, 38]).h(3).h(1).h(1).b(&[1, 1, 1, 0, 0, 0]).w(0b1100).w(0);
    let give = |w: u32| q(XI, 49).w(w).w(0).h(3).h(0);
    let all = [choose(ow, 0, 4), q(XI, 60).w(ow), q(XI, 40).w(ow).h(2).h(0), grab(ow), give(ow), q(42, 1).w(ow).w(0), q(XI, 51).w(ow).w(0).w(0).h(2).b(&[1, 1, 0, 0]).h(1).w(4)];
    assert_eq!(all.map(|r| p.error(&mut s, r)), [3; 7]);
    // What is held down while the pointer is in the other one's window.
    happens(&mut s, 1, 3, &[5, 5, 1, 0]);
    happens(&mut s, 1, 1, &[42, 0, 1]);
    let state = |s: &mut S, p: &P| { let (a, b) = (p.ask(s, q(XI, 40).w(ROOT).h(2).h(0)), p.ask(s, q(38, 0).w(ROOT))); (u32at(&a, 56), u32at(&a, 48), u16at(&b, 24)) };
    assert_eq!((state(&mut s, &o), state(&mut s, &p)), ((2, 1, 0x101), (0, 0, 0)));
}
/// The pointer is over another program's window. The one with the keyboard knows where it was over its own, and no more.
#[test]
fn where_the_pointer_is_in_anothers_window_is_not_told() {
    for new in [false, true] {
        let mut s = server();
        let (mut o, mut p) = (P::new(&mut s), P::new(&mut s));
        shown(&mut s, &mut o, 0);
        let w = shown(&mut s, &mut p, KEYS | CROSSINGS | FOCUS);
        if new { p.fine(&mut s, choose(w, 0, 0b11110001100)); }
        happens(&mut s, 2, 2, &[7, 8, 0]);
        let r = p.ask(&mut s, q(38, 0).w(ROOT));
        let last = (i16at(&r, 16) as i32, i16at(&r, 18) as i32);
        p.hear(&mut s);
        happens(&mut s, 1, 2, &[31, 42, 0]);
        // A key, a button held over there, and the keyboard going to nobody.
        happens(&mut s, 2, 1, &[30, 97, 0]);
        let device = |s: &mut S| { let r = p.ask(s, q(XI, 48).h(2).h(0)); (u32at(&r, 68), u32at(&r, 120) as i32, u32at(&r, 164) as i32) };
        p.say(&mut s, q(42, 0).w(0).w(0));
        let e = p.hear(&mut s);
        let place = |e: &Vec<u8>| if e[0] == 35 { (u32at(e, 32) as i32 >> 16, u32at(e, 36) as i32 >> 16) } else { (i16at(e, 20) as i32, i16at(e, 22) as i32) };
        assert_eq!(e.iter().filter(|e| new || e[0] != 10).map(|e| place(e)).collect::<Vec<_>>(), vec![last; if new { 3 } else { 2 }], "{new}");
        assert_eq!(device(&mut s), (0, last.0, last.1));
        happens(&mut s, 1, 3, &[31, 42, 1, 0]);
        assert_eq!(device(&mut s), (0, last.0, last.1));
    }
}
/// Whoever is entered hears where the pointer is now, not where it was when last seen there.
#[test]
fn an_entered_window_hears_the_new_place() {
    for new in [false, true] {
        let mut s = server();
        let (mut o, mut p) = (P::new(&mut s), P::new(&mut s));
        shown(&mut s, &mut o, 0);
        let w = shown(&mut s, &mut p, CROSSINGS);
        if new { p.fine(&mut s, choose(w, 2, 0b110000000)); }
        happens(&mut s, 2, 2, &[7, 8, 0]);
        happens(&mut s, 1, 2, &[31, 42, 0]);
        p.hear(&mut s);
        happens(&mut s, 2, 2, &[50, 60, 0]);
        let r = p.ask(&mut s, q(38, 0).w(ROOT));
        let now = (i16at(&r, 16) as i32, i16at(&r, 18) as i32);
        assert_eq!((i16at(&r, 20), i16at(&r, 22)), (now.0 as i16, now.1 as i16));
        // Asking took the event away, so it happens once more.
        happens(&mut s, 1, 2, &[31, 42, 0]);
        happens(&mut s, 2, 2, &[7, 8, 0]);
        happens(&mut s, 1, 2, &[31, 42, 0]);
        p.hear(&mut s);
        happens(&mut s, 2, 2, &[50, 60, 0]);
        let e = p.hear(&mut s);
        let e = e.iter().find(|e| if new { e[0] == 35 && e[8] == 7 } else { e[0] == 7 }).expect("it is told");
        let at = if new { [32, 36, 40, 44].map(|i| u32at(e, i) as i32 >> 16) } else { [20, 22, 24, 26].map(|i| i16at(e, i) as i32) };
        assert_eq!(at, [now.0, now.1, 50, 60], "{new}");
    }
}
/// What a window keeps from those around it, it keeps from them in both ways.
#[test]
fn a_window_keeps_clicks_from_xinput_too() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let w = shown(&mut s, &mut p, 0);
    let kid = p.window(&mut s, w, [10, 10, 30, 30], 1 << 12, &[CLICKS]);
    p.map(&mut s, kid);
    p.fine(&mut s, choose(w, 2, 0b110000));
    let mut click = |x: u32| { p.hear(&mut s); happens(&mut s, 1, 3, &[x, 20, 1, 0]); happens(&mut s, 1, 4, &[x, 20, 1]); p.hear(&mut s).len() };
    assert_eq!((click(20), click(60)), (0, 2));
}
/// Four thousand windows, each in the one before, that all want to hear of the keyboard. Telling them isn't much more work in the new way.
#[test]
fn the_keyboard_goes_deep_in_one_walk() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let top = shown(&mut s, &mut p, FOCUS);
    let (mut at, mut all) = (top, vec![top]);
    for _ in 0..4000 { let id = p.id(); p.say(&mut s, q(1, 0).w(id).w(at).hs(&[0, 0, 50, 50]).h(0).h(1).w(0).w(EVENTS).w(FOCUS)); p.map(&mut s, id); at = id; all.push(id); s.output(p.who).clear(); while s.busy(p.who).0 { s.feed(p.who, &[]); } }
    let best = |s: &mut S| (0..7).map(|_| { let t = std::time::Instant::now(); for w in [at, top] { p.say(s, q(42, 2).w(w).w(0)); } let t = t.elapsed(); assert!(p.hear(s).len() > 7000); t }).min().unwrap();
    let old = best(&mut s);
    for w in all { p.fine(&mut s, choose(w, 3, 0b11 << 9)); }
    let new = best(&mut s);
    println!("{old:?} in the old way, {new:?} in the new");
    assert!(new < old * 30, "{old:?} in the old way, {new:?} in the new");
}
#[test]
fn xinput_has_limits() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let w = p.window(&mut s, ROOT, [0, 0, 9, 9], 0, &[]);
    // Lengths that lie: of a mask, of how many there are, and of the names of shift keys.
    assert_eq!(p.error(&mut s, q(XI, 46).w(w).h(1).h(0).h(2).h(0xFFFF).w(4)), 16);
    assert_eq!(p.error(&mut s, q(XI, 46).w(w).h(0xFFFF).h(0).h(2).h(1).w(4)), 16);
    assert_eq!(p.error(&mut s, q(XI, 51).w(w).w(0).w(0).h(2).b(&[1, 1, 0, 0]).h(0xFFFF).w(4)), 16);
    let mods = |n: u16, k: u32| (0..k).fold(q(XI, 54).ws(&[0, w, 0, 38]).h(3).h(n).h(1).b(&[1, 1, 1, 0, 0, 0]).w(12), |q, m| q.w(m % 256));
    assert_eq!(p.error(&mut s, mods(0xFFFF, 3)), 16);
    big(&mut s, &p);
    assert_eq!(p.error(&mut s, mods(5000, 5000)), 11);
    // For a touch: taken, though none ever comes. There is no kind after it.
    assert_eq!([4, 5, 9, 255].map(|kind| p.error(&mut s, q(XI, 55).ws(&[w, 0]).h(2).h(0).b(&[kind, 0, 0, 0]))), [0, 2, 2, 2]);
    assert_eq!(p.error(&mut s, q(XI, 54).ws(&[0, w, 0, 256]).h(3).h(0).h(0).b(&[1, 1, 1, 0, 0, 0])), 2);
    // A long mask is fine, and what it asks for that there isn't is left out.
    p.fine(&mut s, q(XI, 46).w(w).h(1).h(0).h(0).h(3).ws(&[!0, !0, !0]));
    // More choices than anybody makes, and what a window chose goes with it.
    let kids: Vec<u32> = (0..2000).map(|_| p.window(&mut s, w, [0, 0, 1, 1], 0, &[])).collect();
    let mut codes = vec![];
    for _ in 0..2 {
        codes.push(kids.iter().flat_map(|k| (0..4).map(|d| (*k, d)).collect::<Vec<_>>()).map(|(k, d)| p.error(&mut s, choose(k, d, 4))).fold([0; 12], |mut n, e| { n[e as usize] += 1; n }));
        for k in &kids { p.fine(&mut s, choose(*k, 0, 0)); }
        for d in 1..4 { for k in &kids { p.fine(&mut s, choose(*k, d, 0)); } }
    }
    assert!(codes[0] == codes[1] && codes[0][0] > 4000 && codes[0][11] > 1000, "{codes:?}");
    for k in &kids { p.error(&mut s, choose(*k, 0, 4)); }
    p.fine(&mut s, q(5, 0).w(w));
    let w = p.window(&mut s, ROOT, [0, 0, 9, 9], 0, &[]);
    let kids: Vec<u32> = (0..2000).map(|_| p.window(&mut s, w, [0, 0, 1, 1], 0, &[])).collect();
    assert!(kids.iter().flat_map(|k| [(*k, 1), (*k, 2)]).all(|(k, d)| p.error(&mut s, choose(k, d, 4)) == 0));
    // An event as long as it says can't be made up, or the program would read what comes after it as part of it.
    for kind in [0, 1, 35] { let mut e = [0; 32]; (e[0], e[4]) = (kind, 200); assert_eq!(p.error(&mut s, q(25, 0).w(w).w(0).b(&e)), 2, "{kind}"); }
}
#[test]
fn the_wheel_has_two_directions() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let w = shown(&mut s, &mut p, CLICKS);
    happens(&mut s, 1, 2, &[7, 8, 0]);
    happens(&mut s, 1, 7, &[2]);
    happens(&mut s, 1, 7, &[-1i32 as u32]);
    assert_eq!(p.hear(&mut s).iter().map(|e| input(e)).collect::<Vec<_>>(), [(4, 5, w, 0, 7, 8, 0), (5, 5, w, 0, 7, 8, 0x1000), (4, 5, w, 0, 7, 8, 0), (5, 5, w, 0, 7, 8, 0x1000), (4, 4, w, 0, 7, 8, 0), (5, 4, w, 0, 7, 8, 0x800)]);
}
#[test]
fn the_pointer_enters_and_leaves() {
    let mut s = server();
    let (mut p, mut o) = (P::new(&mut s), P::new(&mut s));
    let w = p.window(&mut s, ROOT, [0, 0, 100, 80], EVENTS, &[CROSSINGS]);
    let a = p.window(&mut s, w, [10, 10, 50, 50], EVENTS, &[CROSSINGS]);
    let b = p.window(&mut s, a, [10, 10, 20, 20], EVENTS, &[CROSSINGS]);
    let c = p.window(&mut s, w, [70, 10, 20, 20], EVENTS, &[CROSSINGS]);
    for x in [b, a, c, w] { p.map(&mut s, x); }
    let ow = shown(&mut s, &mut o, CROSSINGS);
    p.hear(&mut s);
    let to = |s: &mut S, x: u32, y: u32| { happens(s, 1, 2, &[x, y, 0]); p.hear(s).iter().map(|e| (e[0], e[1], u32at(e, 12))).collect::<Vec<_>>() };
    assert_eq!(to(&mut s, 1, 1), [(7, 3, w)]);
    assert_eq!(to(&mut s, 25, 25), [(8, 2, w), (7, 1, a), (7, 0, b)]);
    assert_eq!(to(&mut s, 75, 15), [(8, 3, b), (8, 4, a), (7, 3, c)]);
    assert_eq!(to(&mut s, 1, 1), [(8, 0, c), (7, 2, w)]);
    // Into another program's window. What it does there is not for the first one to know.
    happens(&mut s, 2, 2, &[3, 4, 0]);
    assert_eq!((kinds(&p.hear(&mut s)), kinds(&o.hear(&mut s))), (vec![8], vec![7]));
    let at = |s: &mut S, p: &P, w: u32| { let r = p.ask(s, q(38, 0).w(w)); (i16at(&r, 20), i16at(&r, 22)) };
    assert_eq!((at(&mut s, &p, w), at(&mut s, &o, ow)), ((1, 1), (3, 4)));
}
#[test]
fn grabs() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let w = p.window(&mut s, ROOT, [0, 0, 100, 80], EVENTS, &[CLICKS | KEYS]);
    let a = p.window(&mut s, w, [10, 10, 20, 20], EVENTS, &[CLICKS]);
    p.map(&mut s, w);
    let grab = |a: u32, shared: u8, mask: u16| q(26, shared).w(a).h(mask).b(&[1, 1]).ws(&[0, 0, 0]);
    // One that can't be seen can't have it.
    assert_eq!(p.ask(&mut s, grab(a, 0, 4))[1], 3);
    p.map(&mut s, a);
    assert_eq!(p.ask(&mut s, grab(a, 0, 4))[1], 0);
    p.hear(&mut s);
    let hear = |s: &mut S, p: &P| p.hear(s).iter().map(|e| (e[0], u32at(e, 12))).collect::<Vec<_>>();
    // Everything goes to it, if it asked for that kind.
    happens(&mut s, 1, 3, &[90, 70, 1, 0]);
    happens(&mut s, 1, 4, &[90, 70, 1]);
    assert_eq!(hear(&mut s, &p), [(4, a)]);
    // Shared: the program's other windows still get theirs.
    p.ask(&mut s, grab(a, 1, 4));
    happens(&mut s, 1, 3, &[90, 70, 1, 0]);
    happens(&mut s, 1, 4, &[90, 70, 1]);
    assert_eq!(hear(&mut s, &p), [(4, w), (5, w)]);
    p.say(&mut s, q(27, 0).w(0));
    // One that begins with Ctrl and a click, on the way to the child.
    p.fine(&mut s, q(28, 0).w(w).h(12).b(&[1, 1]).ws(&[0, 0]).b(&[1, 0]).h(4));
    happens(&mut s, 1, 1, &[29, 0, 2]);
    p.hear(&mut s);
    happens(&mut s, 1, 3, &[15, 15, 1, 0]);
    happens(&mut s, 1, 4, &[15, 15, 1]);
    happens(&mut s, 1, 6, &[29, 0, 0]);
    happens(&mut s, 1, 3, &[15, 15, 1, 0]);
    happens(&mut s, 1, 4, &[15, 15, 1]);
    assert_eq!(hear(&mut s, &p), [(4, w), (5, w), (3, w), (4, a), (5, a)]);
    // The keyboard: `a` never asked for keys, but it has them all now.
    assert_eq!(p.ask(&mut s, q(31, 0).w(a).w(0).b(&[1, 1, 0, 0]))[1], 0);
    happens(&mut s, 1, 1, &[30, 97, 0]);
    p.say(&mut s, q(32, 0).w(0));
    happens(&mut s, 1, 6, &[30, 97, 0]);
    assert_eq!(hear(&mut s, &p), [(2, a), (3, w)]);
    // A key that begins one, whatever is held with it.
    p.fine(&mut s, q(33, 0).w(w).h(0x8000).b(&[38, 1, 1, 0, 0, 0]));
    p.fine(&mut s, q(42, 0).w(a).w(0));
    happens(&mut s, 1, 1, &[30, 97, 0]);
    happens(&mut s, 1, 6, &[30, 97, 0]);
    happens(&mut s, 1, 1, &[31, 97, 0]);
    assert_eq!(hear(&mut s, &p), [(2, w), (3, w)]);
    // It ends when the window goes, and with the program.
    p.ask(&mut s, grab(a, 0, 4));
    p.fine(&mut s, q(10, 0).w(a));
    happens(&mut s, 1, 3, &[90, 70, 1, 0]);
    assert_eq!(hear(&mut s, &p), [(4, w)]);
}
#[test]
fn a_program_that_ends_lets_go_of_everything() {
    let mut s = server();
    let (mut p, mut o) = (P::new(&mut s), P::new(&mut s));
    let (w, ow) = (shown(&mut s, &mut p, CLICKS), shown(&mut s, &mut o, CLICKS | KEYS));
    for r in [q(26, 0).w(ROOT).h(12).b(&[1, 1]).ws(&[0, 0, 0]), q(31, 0).w(w).w(0).b(&[1, 1, 0, 0])] { assert_eq!(p.ask(&mut s, r)[1], 0); }
    p.fine(&mut s, q(22, 0).ws(&[w, 1, 0]));
    // Even while it is there, others work.
    let works = |s: &mut S| { happens(s, 2, 3, &[1, 1, 1, 0]); happens(s, 2, 4, &[1, 1, 1]); happens(s, 2, 1, &[30, 97, 0]); let e = o.hear(s); assert_eq!((kinds(&e), u16at(&e[2], 28)), (vec![4, 5, 2], 0)); u32at(&o.ask(s, q(23, 0).w(1)), 8) };
    assert_eq!(works(&mut s), w);
    // It is killed with a button down.
    happens(&mut s, 1, 3, &[1, 1, 1, 0]);
    s.gone(p.who);
    happens(&mut s, 2, 3, &[1, 1, 1, 0]);
    let e = o.hear(&mut s);
    assert_eq!(u16at(&e[0], 28), 0);
    happens(&mut s, 2, 4, &[1, 1, 1]);
    o.hear(&mut s);
    assert_eq!(works(&mut s), 0);
    assert_eq!(s.desk.wins.len(), 1);
    let _ = ow;
}
#[test]
fn a_click_beside_a_menu_closes_it() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let w = shown(&mut s, &mut p, CLICKS);
    let r = p.ask(&mut s, q(40, 0).w(w).w(ROOT).i(10).i(10));
    let menu = p.window(&mut s, ROOT, [i16at(&r, 12), i16at(&r, 14), 20, 60], OVERRIDE | EVENTS, &[1, CLICKS]);
    p.map(&mut s, menu);
    p.hear(&mut s);
    let hear = |s: &mut S| p.hear(s).iter().map(|e| input(e)).map(|e| (e.0, e.1, e.2, e.4, e.5)).collect::<Vec<_>>();
    // On the program's own window beside it. No release follows from the desktop, so one is made up.
    happens(&mut s, 2, 8, &[30, 5]);
    assert_eq!(hear(&mut s), [(4, 1, w, 40, 15), (5, 1, w, 40, 15)]);
    // Somewhere else entirely, with the menu holding on to the mouse, as menus do.
    assert_eq!(p.ask(&mut s, q(26, 1).w(menu).h(12).b(&[1, 1]).ws(&[0, 0, 0]))[1], 0);
    happens(&mut s, 2, 8, &[500, 5]);
    assert_eq!(hear(&mut s), [(4, 1, menu, 500, 5), (5, 1, menu, 500, 5)]);
    // Nothing is held after that.
    assert_eq!(u16at(&p.ask(&mut s, q(38, 0).w(w)), 24), 0);
}
#[test]
fn copying_between_programs() {
    let mut s = server();
    let (mut a, mut b) = (P::new(&mut s), P::new(&mut s));
    let (from, to) = (shown(&mut s, &mut a, PROPERTY), shown(&mut s, &mut b, PROPERTY));
    let (clip, text, here, private) = (a.atom(&mut s, "CLIPBOARD"), a.atom(&mut s, "UTF8_STRING"), b.atom(&mut s, "HERE"), b.atom(&mut s, "PRIVATE"));
    b.set(&mut s, 0, to, private, text, 8, b"secret");
    b.hear(&mut s);
    // Nobody has it yet.
    b.say(&mut s, q(24, 0).ws(&[to, clip, text, here, 0]));
    let e = b.hear(&mut s);
    assert_eq!((e[0][0], u32at(&e[0], 8), u32at(&e[0], 20)), (31, to, 0));
    a.fine(&mut s, q(22, 0).ws(&[from, clip, 0]));
    assert_eq!(u32at(&b.ask(&mut s, q(23, 0).w(clip)), 8), from);
    // Before it is asked, the one that has it can't write there.
    assert_eq!(a.error(&mut s, q(18, 0).w(to).ws(&[here, text, 8, 2]).b(b"no")), 3);
    b.say(&mut s, q(24, 0).ws(&[to, clip, text, here, 0]));
    let e = a.hear(&mut s);
    assert_eq!((e[0][0], [8, 12, 16, 20, 24].map(|i| u32at(&e[0], i))), (30, [from, to, clip, text, here]));
    a.fine(&mut s, q(18, 0).w(to).ws(&[here, text, 8, 5]).b(b"hello"));
    // It may only touch the property it was given.
    assert_eq!([q(20, 0).w(to).ws(&[private, 0, 0, 9]), q(18, 0).w(to).ws(&[private, text, 8, 1]).b(b"x"), q(21, 0).w(to), q(18, 0).w(to).ws(&[39, 31, 8, 1]).b(b"x")].map(|r| a.error(&mut s, r)), [3; 4]);
    let done = |kind: u8| { let mut e = [0u8; 32]; e[0] = kind; for (i, v) in [0, to, clip, text, here].iter().enumerate() { e[4 + 4 * i..8 + 4 * i].copy_from_slice(&v.to_le_bytes()); } e };
    a.fine(&mut s, q(25, 0).w(to).w(0).b(&done(31)));
    // No other event can be made up for somebody else.
    assert_eq!(a.error(&mut s, q(25, 0).w(to).w(0).b(&done(2))), 3);
    let e = b.hear(&mut s);
    assert_eq!((kinds(&e), e[1][0], u32at(&e[1], 8), u32at(&e[1], 20)), (vec![28, 31], 31 | 128, to, here));
    // That was all it may write. It can still see when it has been read.
    assert_eq!(a.error(&mut s, q(18, 0).w(to).ws(&[here, text, 8, 5]).b(b"again")), 3);
    a.fine(&mut s, q(2, 0).w(to).w(EVENTS).w(PROPERTY));
    a.hear(&mut s);
    let r = b.ask(&mut s, q(20, 1).w(to).ws(&[here, 0, 0, 100]));
    assert_eq!(&r[32..37], b"hello");
    let e = a.hear(&mut s);
    assert_eq!((e[0][0], u32at(&e[0], 4), u32at(&e[0], 8), e[0][16]), (28, to, here, 1));
    b.set(&mut s, 0, to, private, text, 8, b"more");
    assert!(a.hear(&mut s).is_empty());
    // Large texts go in pieces: the next is written when the last one has been read, until an empty one.
    let incr = a.atom(&mut s, "INCR");
    b.say(&mut s, q(24, 0).ws(&[to, clip, text, here, 0]));
    a.fine(&mut s, q(18, 0).w(to).ws(&[here, incr, 32, 1, 9]));
    a.fine(&mut s, q(25, 0).w(to).w(0).b(&done(31)));
    for piece in [&b"one"[..], b"two", b""] { b.ask(&mut s, q(20, 1).w(to).ws(&[here, 0, 0, 100])); assert_eq!(kinds(&a.hear(&mut s)), [28]); a.set(&mut s, 0, to, here, text, 8, piece); a.hear(&mut s); }
    b.ask(&mut s, q(20, 1).w(to).ws(&[here, 0, 0, 100]));
    assert_eq!(a.error(&mut s, q(18, 0).w(to).ws(&[here, text, 8, 1]).b(b"x")), 3);
    // Several at once, by a list of pairs. A list the other one wrote counts for nothing.
    let multiple = b.atom(&mut s, "MULTIPLE");
    let pairs: Vec<u8> = [text, here, text, private].iter().flat_map(|v| v.to_le_bytes()).collect();
    let list = b.atom(&mut s, "LIST");
    b.set(&mut s, 0, to, list, 4, 32, &pairs[..8]);
    b.say(&mut s, q(24, 0).ws(&[to, clip, multiple, list, 0]));
    a.set(&mut s, 0, to, here, text, 8, b"fine");
    assert_eq!(a.error(&mut s, q(18, 0).w(to).ws(&[private, text, 8, 1]).b(b"x")), 3);
    a.set(&mut s, 0, to, list, 4, 32, &pairs);
    b.say(&mut s, q(24, 0).ws(&[to, clip, multiple, list, 0]));
    assert_eq!(a.error(&mut s, q(18, 0).w(to).ws(&[private, text, 8, 1]).b(b"x")), 3);
    a.hear(&mut s);
    // Another one has something newer.
    b.fine(&mut s, q(22, 0).ws(&[to, clip, 0]));
    let e = a.hear(&mut s);
    assert_eq!((e[0][0], u32at(&e[0], 8), u32at(&e[0], 12)), (29, from, clip));
    // Its window goes, and so does what it had.
    b.fine(&mut s, q(4, 0).w(to));
    assert_eq!(u32at(&a.ask(&mut s, q(23, 0).w(clip)), 8), 0);
}
#[test]
fn closing_asks_first() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let (protocols, delete) = (p.atom(&mut s, "WM_PROTOCOLS"), p.atom(&mut s, "WM_DELETE_WINDOW"));
    let w = shown(&mut s, &mut p, 0);
    p.set(&mut s, 0, w, protocols, 4, 32, &delete.to_le_bytes());
    let close = |s: &mut S, ms: u32| { s.event([1, 5, 0, 0, 0, 0], ms); (p.hear(s).iter().map(|e| (e[0], e[1], u32at(e, 8), u32at(e, 12))).collect::<Vec<_>>(), s.dropped()) };
    let asked = vec![(33, 32, protocols, delete)];
    assert_eq!(close(&mut s, 10_000), (asked.clone(), vec![]));
    assert_eq!(close(&mut s, 14_000), (asked.clone(), vec![]));
    // It says something, such as "save first?", so it is alive.
    assert!(s.feed(0, &q(43, 0).done()));
    assert_eq!((close(&mut s, 16_000).1, close(&mut s, 20_999).1), (vec![], vec![]));
    // Five seconds of silence: it hangs, and is let go.
    assert_eq!(close(&mut s, 21_000).1, [0]);
    s.gone(0);
    assert!(s.desk.wins.is_empty());
    // One that can't be asked is just closed.
    let mut p = P::new(&mut s);
    shown(&mut s, &mut p, 0);
    s.event([2, 5, 0, 0, 0, 0], 30_000);
    assert_eq!(s.dropped(), [0]);
}

// ---- programs that mean harm ----
/// Counts what a test has allocated, for each test on its own.
struct Counting;
thread_local! { static NOW: std::cell::Cell<(usize, usize)> = const { std::cell::Cell::new((0, 0)) }; }
unsafe impl std::alloc::GlobalAlloc for Counting {
    unsafe fn alloc(&self, l: std::alloc::Layout) -> *mut u8 { let _ = NOW.try_with(|n| { let (a, m) = n.get(); let a = a + l.size(); n.set((a, m.max(a))); }); unsafe { std::alloc::System.alloc(l) } }
    unsafe fn dealloc(&self, p: *mut u8, l: std::alloc::Layout) { let _ = NOW.try_with(|n| { let (a, m) = n.get(); n.set((a.saturating_sub(l.size()), m)); }); unsafe { std::alloc::System.dealloc(p, l) } }
}
#[global_allocator]
static COUNTING: Counting = Counting;
/// The most memory in use while `f` runs, beyond what was there.
fn most(f: impl FnOnce()) -> usize { let before = NOW.get().0; NOW.set((before, before)); f(); NOW.get().1 - before }
fn big(s: &mut S, p: &P) { let r = p.ask(s, q(98, 0).h(12).h(0).b(b"BIG-REQUESTS")); p.ask(s, q(r[9], 0)); }
/// Sends a request in the long form. False: the program was let go.
fn long(s: &mut S, p: &P, q: Q) -> bool { let mut v = q.0; v[2..4].fill(0); let n = v.len() as u32 / 4 + 1; v.splice(4..4, n.to_le_bytes()); s.feed(p.who, &v) }
#[test]
fn costly_drawing_does_not_stop_others() {
    let mut s = server();
    let zigzag = |n: usize, h: i16| (0..n).flat_map(|i| [(i % 3000) as i16, if i % 2 == 0 { 0 } else { h }]).collect::<Vec<_>>();
    // A shape with a hundred thousand sides, a wide line with as many corners, thin and wide dashed ones, and points with a long pattern.
    let kinds: [(&str, u8, u32, Vec<u32>, usize); 6] = [("sides", 69, 0, vec![], 100_000), ("wide", 65, 1 << 4, vec![4000], 100_000), ("dashes", 65, 1 << 5 | 1 << 21, vec![1, 1], 100_000), ("wide dashes", 65, 1 << 4 | 1 << 5 | 1 << 21, vec![9, 2, 1], 100_000), ("points", 64, 0, vec![], 3_000_000), ("too many", 65, 0, vec![], 4_000_000)];
    for (what, op, mask, v, n) in kinds {
        let mut p = P::new(&mut s);
        big(&mut s, &p);
        let pm = p.id();
        p.fine(&mut s, q(53, 24).w(pm).w(ROOT).h(3000).h(5000));
        let g = p.gc(&mut s, pm, mask, &v);
        p.say(&mut s, q(58, 0).w(g).h(0).h(200).b(&[1; 200]));
        let r = q(op, 0).w(pm).w(g);
        let r = if op == 69 { r.w(0) } else { r }.hs(&zigzag(n, 4999));
        let start = std::time::Instant::now();
        let used = most(|| { long(&mut s, &p, r); });
        assert!(used < 100 << 20, "{what}: {} MB", used >> 20);
        assert!(start.elapsed().as_secs() < 10, "{what}: {:?}", start.elapsed());
        s.gone(p.who);
    }
    // Steps that lead further away than numbers go, and round corners on lines that are nowhere to be seen.
    for (op, d, mask, v, n, step) in [(65u8, 1u8, 0u32, vec![], 200_000usize, [32767i16, 32767]), (64, 1, 0, vec![], 3_000_000, [32767, -32768]), (69, 0, 0, vec![], 200_000, [32767, 32767]), (65, 0, 1 << 4 | 1 << 6 | 1 << 7, vec![9000, 2, 1], 200_000, [20000, 20001]), (66, 0, 1 << 4 | 1 << 6 | 1 << 7, vec![9000, 2, 1], 4_000_000, [20000, 20001])] {
        let mut p = P::new(&mut s);
        big(&mut s, &p);
        let pm = p.id();
        p.fine(&mut s, q(53, 24).w(pm).w(ROOT).h(3000).h(5000));
        let g = p.gc(&mut s, pm, mask, &v);
        let r = q(op, d).w(pm).w(g);
        let r = if op == 69 { r.w(1 << 8) } else { r }.hs(&(0..n).flat_map(|i| if d == 0 && matches!(op, 65 | 66) { [step[0] + (i % 2) as i16, step[1]] } else { step }).collect::<Vec<_>>());
        let start = std::time::Instant::now();
        let used = most(|| { long(&mut s, &p, r); });
        assert!(used < 100 << 20 && start.elapsed().as_secs() < 5, "{op} {step:?}: {} MB, {:?}", used >> 20, start.elapsed());
        s.gone(p.who);
    }
    // A pattern of dashes that is longer than any sense.
    let mut p = P::new(&mut s);
    let g = p.gc(&mut s, ROOT, 0, &[]);
    assert_eq!(p.error(&mut s, q(58, 0).w(g).h(0).h(5000).b(&[1; 5000])), 11);
}
/// How long this test has kept the processor, in milliseconds. What else runs on this computer doesn't count.
fn worked() -> u64 { std::fs::read_to_string("/proc/thread-self/schedstat").unwrap().split(' ').next().unwrap().parse::<u64>().unwrap() / 1_000_000 }
/// Sends all this and gives the longest that others had to wait for their turn.
fn longest(s: &mut S, p: &P, b: &[u8]) -> u64 {
    let turn = |s: &mut S, b: &[u8]| { let t = worked(); let on = s.feed(p.who, b); s.flush(); let t = worked() - t; s.output(p.who).clear(); (on, t) };
    let (mut on, mut worst) = turn(s, b);
    for _ in 0..4 { if on && s.busy(p.who).0 { let t = turn(s, &[]); (on, worst) = (t.0, worst.max(t.1)); } }
    worst
}
#[test]
fn nobody_waits_long_for_another() {
    let mut s = server();
    let good = P::new(&mut s);
    let mut waits = vec![];
    // Little to say, and much to do each time: as much of it as is read from a program at once.
    let fill = |r: Vec<u8>| r.repeat((256 << 10) / r.len());
    let mut p = P::new(&mut s);
    let id = p.id();
    waits.push(("pictures", longest(&mut s, &p, &fill([q(53, 24).w(id).w(ROOT).h(4096).h(4095).done(), q(54, 0).w(id).done()].concat()))));
    let top = p.window(&mut s, ROOT, [0, 0, 2800, 2800], 0, &[]);
    waits.push(("showing", longest(&mut s, &p, &fill([q(8, 0).w(top).done(), q(10, 0).w(top).done()].concat()))));
    p.map(&mut s, top);
    waits.push(("sizes", longest(&mut s, &p, &fill([2800, 2799].map(|w| q(12, 0).w(top).h(4).h(0).w(w).done()).concat()))));
    s.gone(p.who);
    // Four thousand beside each other. Whoever is told of a change hears which one is below, and somebody has to look for it.
    s.space = (1280, 712);
    let mut p = P::new(&mut s);
    for _ in 0..4000 { p.window(&mut s, ROOT, [5, 5, 9, 9], 0, &[]); }
    let last = p.window(&mut s, ROOT, [0, 0, 1280, 712], 0, &[]);
    p.map(&mut s, last);
    s.flush();
    waits.push(("sizes that are cut", longest(&mut s, &p, &fill(q(12, 0).w(last).h(8).h(0).w(2000).done()))));
    waits.push(("moves", longest(&mut s, &p, &fill([1, 2].map(|x| q(12, 0).w(last).h(1).h(0).w(x).done()).concat()))));
    // That look counts as work: without it both took sixteen times as long as a large window's new size, and with it half.
    let n = waits.len();
    assert!(waits[n - 2..].iter().all(|w| w.1 < waits[n - 3].1 * 4), "{waits:?}");
    s.space = (16384, 16384);
    s.gone(p.who);
    // Four thousand windows, each in the one before, that take their looks from one another.
    let mut p = P::new(&mut s);
    let top = p.window(&mut s, ROOT, [0, 0, 50, 50], 0, &[]);
    let mut at = top;
    for _ in 0..4000 { let id = p.id(); p.say(&mut s, q(1, 0).w(id).w(at).hs(&[0, 0, 50, 50]).h(0).h(1).w(0).w(1 | EVENTS).w(1).w(CROSSINGS | FOCUS)); p.map(&mut s, id); at = id; s.output(p.who).clear(); while s.busy(p.who).0 { s.feed(p.who, &[]); } }
    p.map(&mut s, top);
    s.flush();
    let desk = *s.desk.wins.keys().last().unwrap() as u32;
    let t = worked();
    happens(&mut s, desk, 2, &[5, 5, 0]);
    waits.push(("the mouse", worked() - t));
    let g = p.gc(&mut s, at, 0, &[]);
    waits.push(("grabs", longest(&mut s, &p, &fill([q(26, 0).w(top).h(0).b(&[1, 1]).ws(&[0, 0, 0]).done(), q(27, 0).w(0).done()].concat()))));
    waits.push(("places", longest(&mut s, &p, &fill(q(40, 0).w(at).w(at).i(0).i(0).done()))));
    waits.push(("focus", longest(&mut s, &p, &fill([q(42, 2).w(at).w(0).done(), q(10, 0).w(top).done(), q(8, 0).w(top).done()].concat()))));
    waits.push(("looks", longest(&mut s, &p, &fill([q(10, 0).w(at).done(), q(8, 0).w(at).done(), q(64, 0).w(at).w(g).hs(&[1, 1]).done()].concat()))));
    s.gone(p.who);
    // One request each, over and over the same large picture.
    let mut p = P::new(&mut s);
    let big = pixmap(&mut s, &mut p, 3000, 3000, 24);
    let (tile, dots) = (pixmap(&mut s, &mut p, 7, 7, 24), pixmap(&mut s, &mut p, 7, 7, 1));
    let kinds: [(&str, u8, u32, Vec<u32>, Vec<i16>); 9] = [
        ("discs", 71, 0, vec![], vec![0, 0, 3000, 3000, 0, 360 * 64]), ("slices", 71, 0, vec![], vec![0, 0, 3000, 3000, 0, 200 * 64]), ("rings", 68, 1 << 4, vec![900], vec![0, 0, 3000, 3000, 0, 360 * 64]), ("bows", 68, 1 << 4, vec![900], vec![0, 0, 3000, 3000, 0, 200 * 64]), ("thin rings", 68, 0, vec![], vec![0, 0, 3000, 3000, 0, 360 * 64]),
        ("plain", 70, 0, vec![], vec![0, 0, 3000, 3000]), ("tiles", 70, 1 << 8 | 1 << 10, vec![1, tile], vec![0, 0, 3000, 3000]), ("stipples", 70, 1 << 8 | 1 << 11, vec![2, dots], vec![0, 0, 3000, 3000]), ("lines", 66, 1 << 4, vec![300], vec![0, 0, 3000, 3000]),
    ];
    for (what, op, mask, v, shape) in kinds {
        let g = p.gc(&mut s, big, mask, &v);
        let r = q(op, 0).w(big).w(g).hs(&shape.repeat(1000)).done();
        waits.push((what, longest(&mut s, &p, &r)));
        // It asked for too much, so it is another one that asks for the next.
        if let Some(c) = &mut s.clients[p.who as usize] { c.over = false; }
    }
    s.gone(p.who);
    // Pixels that belong to a different window each time.
    let mut p = P::new(&mut s);
    let top = p.window(&mut s, ROOT, [0, 0, 2000, 2000], 0, &[]);
    for x in 0..2000 { let id = p.id(); p.say(&mut s, q(1, 0).w(id).w(top).hs(&[x, 0, 1, 2000]).h(0).h(1).w(0).w(0)); p.map(&mut s, id); }
    while s.busy(p.who).0 { s.feed(p.who, &[]); }
    p.map(&mut s, top);
    let g = p.gc(&mut s, top, 1 << 15, &[1]);
    waits.push(("stripes", longest(&mut s, &p, &q(70, 0).w(top).w(g).hs(&[0i16, 0, 2000, 2000].repeat(200)).done())));
    println!("milliseconds others wait: {waits:?}");
    assert!(waits.iter().all(|w| w.1 < 2000), "{:?}", waits.iter().filter(|w| w.1 >= 2000).collect::<Vec<_>>());
    assert_eq!(good.ask(&mut s, q(43, 0))[0], 1);
}
#[test]
fn children_stay_where_numbers_reach() {
    // A child that keeps to the right edge while its parent grows, and to the left one while it shrinks, moves on and on.
    let mut s = server();
    let mut p = P::new(&mut s);
    let top = p.window(&mut s, ROOT, [0, 0, 1, 50], 0, &[]);
    let kid = p.window(&mut s, top, [0, 0, 100, 20], 0, &[]);
    let side = |v: u32| q(2, 0).w(kid).w(1 << 5).w(v).done();
    let size = |v: u32| q(12, 0).w(top).h(4).h(0).w(v).done();
    let round = [side(3), size(16384), side(1), size(1)].concat().repeat(1000);
    for _ in 0..140 { assert!(s.feed(p.who, &round)); while s.busy(p.who).0 { assert!(s.feed(p.who, &[])); } }
    assert_eq!(i16at(&p.ask(&mut s, q(14, 0).w(kid)), 12), i16::MAX);
    p.map(&mut s, kid);
    p.map(&mut s, top);
    s.flush();
    assert_eq!(p.ask(&mut s, q(43, 0))[0], 1);
}
#[test]
fn text_in_many_pieces_takes_no_memory() {
    let mut s = server();
    let mut p = P::new(&mut s);
    big(&mut s, &p);
    let d = pixmap(&mut s, &mut p, 10, 10, 24);
    let g = p.gc(&mut s, d, 0, &[]);
    let r = q(74, 0).w(d).w(g).hs(&[0, 0]).b(&[1, 0, b'a', 0].repeat(3 << 20));
    let used = most(|| { long(&mut s, &p, r); });
    assert!(used < 40 << 20, "{} MB", used >> 20);
}
#[test]
fn names_do_not_run_out() {
    let mut s = server();
    let mut n = 0u32;
    let (mut keeps, other) = (P::new(&mut s), P::new(&mut s));
    let kept = keeps.atom(&mut s, "KEPT");
    assert_eq!(other.atom(&mut s, "KEPT"), kept);
    s.gone(keeps.who);
    // Forty programs, one after the other, each with as many names as it gets.
    for _ in 0..40 {
        let p = P::new(&mut s);
        let mut got = 0;
        loop { n += 1; let name = format!("{n:0>1000}"); p.say(&mut s, q(16, 0).h(1000).h(0).b(name.as_bytes())); if p.hear(&mut s)[0][0] == 0 { break; } got += 1; assert!(got < 5000); }
        assert!(got > 100, "{got}");
        s.gone(p.who);
    }
    keeps = P::new(&mut s);
    assert_eq!((keeps.atom(&mut s, "KEPT"), keeps.atom(&mut s, "AFTER") > 0), (kept, true));
    let r = other.ask(&mut s, q(17, 0).w(kept));
    assert_eq!(&r[32..36], b"KEPT");
    // The numbers of names that are gone are used again.
    assert!(keeps.atom(&mut s, "LATER") < 2000);
    // One program can't use up what another may have, by getting it to look at names of its own.
    let bad: Vec<P> = (0..8).map(|_| P::new(&mut s)).collect();
    for (i, b) in bad.iter().enumerate() { for j in 0..200 { let a = b.atom(&mut s, &format!("{i}-{j:0>990}")); assert_eq!(other.ask(&mut s, q(17, 0).w(a))[0], 1); } }
    assert!(other.atom(&mut s, "ITS OWN") > 0);
    // Nor can two of them pile names up, one making them and ending, the other looking at them.
    let mut most_seen = 0;
    for i in 0..40 { let a = P::new(&mut s); for j in 0..200 { let n = a.atom(&mut s, &format!("p{i}-{j:0>990}")); bad[0].ask(&mut s, q(17, 0).w(n)); most_seen = most_seen.max(n); } s.gone(a.who); }
    assert!(most_seen < 6000, "{most_seen}");
    // No name is a page long.
    assert_eq!(other.error(&mut s, q(16, 0).h(5000).h(0).b(&[b'x'; 5000])), 11);
}
#[test]
fn a_program_that_hoards_goes_before_others() {
    let mut s = server();
    let good = P::new(&mut s);
    // Each says that a long request comes, and sends most of it.
    let bad: Vec<P> = (0..20).map(|_| { let p = P::new(&mut s); big(&mut s, &p); p }).collect();
    let piece = vec![0u8; 1 << 20];
    let used = most(|| for p in &bad { s.feed(p.who, &[127, 0, 0, 0, 0, 0, 0x40, 0]); for _ in 0..15 { s.feed(p.who, &piece); } });
    assert!(used < 300 << 20, "{} MB", used >> 20);
    let gone = s.dropped();
    assert!(!gone.is_empty() && !gone.contains(&good.who));
    assert_eq!(good.ask(&mut s, q(43, 0))[0], 1);
}
#[test]
fn small_requests_with_much_behind_them_wait_their_turn() {
    // A byte in front of a long property, or a window that moves by one: little to say, and much to do.
    let mut s = server();
    let mut p = P::new(&mut s);
    big(&mut s, &p);
    let w = p.window(&mut s, ROOT, [0, 0, 2000, 2000], 0, &[]);
    let kid = p.window(&mut s, w, [0, 0, 10, 10], 0, &[]);
    p.map(&mut s, w);
    p.map(&mut s, kid);
    s.flush();
    assert!(long(&mut s, &p, q(18, 0).w(w).ws(&[23, 31, 8, 3 << 20]).b(&vec![65; 3 << 20])));
    for r in [q(18, 1).w(w).ws(&[23, 31, 8, 1]).b(b"x").done(), [q(12, 0).w(kid).h(1).h(0).w(1).done(), q(12, 0).w(kid).h(1).h(0).w(2).done()].concat()] {
        let start = std::time::Instant::now();
        s.feed(p.who, &r.repeat(300));
        assert!(start.elapsed().as_millis() < 5000 && s.busy(p.who).0, "{:?}", start.elapsed());
        while s.busy(p.who).0 { s.feed(p.who, &[]); }
    }
    // Many windows, all gone at once.
    let mut q2 = P::new(&mut s);
    for x in [&mut p, &mut q2] { let top = x.window(&mut s, ROOT, [0, 0, 9, 9], 0, &[]); for _ in 0..3500 { let id = x.id(); x.say(&mut s, q(1, 0).w(id).w(top).hs(&[0, 0, 5, 5]).h(0).h(1).w(0).w(0)); } while s.busy(x.who).0 { s.feed(x.who, &[]); } let start = std::time::Instant::now(); x.fine(&mut s, q(5, 0).w(top)); assert!(start.elapsed().as_millis() < 3000, "{:?}", start.elapsed()); }
}
#[test]
fn everything_has_an_end() {
    let mut s = server();
    let mut p = P::new(&mut s);
    // Things: 4096 and no more, and what is freed can be used again.
    let mut n = 0;
    let code = loop { let id = p.id(); let e = p.error(&mut s, q(93, 0).w(id).w(1)); if e != 4 { break e; } n += 1; if n > 3 { break 0; } };
    assert_eq!(code, 0, "a cursor needs a picture");
    let pm = pixmap(&mut s, &mut p, 1, 1, 1);
    let mut last = 0;
    for i in 0..4095 { last = p.id(); assert_eq!(p.error(&mut s, q(93, 0).w(last).w(pm)), 0, "{i}"); }
    let more = p.id();
    assert_eq!(p.error(&mut s, q(93, 0).w(more).w(pm)), 11);
    p.fine(&mut s, q(95, 0).w(last));
    p.fine(&mut s, q(93, 0).w(more).w(pm));
    s.gone(p.who);
    // Pictures: 64 MB for one program, 256 for all, and all of it comes back.
    let all: Vec<(P, usize)> = (0..6).map(|_| { let mut p = P::new(&mut s); let n = (0..100).filter(|_| { let id = p.id(); let e = p.error(&mut s, q(53, 24).w(id).w(ROOT).h(1024).h(1024)); assert!(e == 0 || e == 11, "{e}"); e == 0 }).count(); (p, n) }).collect();
    assert_eq!(all.iter().map(|a| a.1).collect::<Vec<_>>(), [16, 16, 16, 16, 0, 0]);
    assert_eq!(s.used()[0], (64 << 20, 256 << 20));
    for (p, _) in all { s.gone(p.who); }
    assert_eq!(s.used(), [(0, 0); 2]);
    // Reading beyond the end of a property, and keys that no keyboard has.
    let mut p = P::new(&mut s);
    let w = p.window(&mut s, ROOT, [0, 0, 9, 9], 0, &[]);
    p.set(&mut s, 0, w, 23, 31, 8, b"12345678");
    assert_eq!([1, 2].map(|from| u32at(&p.ask(&mut s, q(20, 0).w(w).ws(&[23, 0, from, 9])), 16)), [4, 0]);
    assert_eq!([q(20, 0).w(w).ws(&[23, 0, 3, 9]), q(20, 0).w(w).ws(&[23, 0, u32::MAX, 9]), q(101, 0).b(&[7, 1, 0, 0]), q(101, 0).b(&[250, 7, 0, 0])].map(|r| p.error(&mut s, r)), [2; 4]);
    s.gone(p.who);
    // Freed ones make room for others.
    let mut p = P::new(&mut s);
    for i in 0..100 { let id = pixmap(&mut s, &mut p, 1024, 1024, 24); assert_eq!(p.error(&mut s, q(54, 0).w(id)), 0, "{i}"); }
    // Nothing has no size at all.
    let w = p.window(&mut s, ROOT, [0, 0, 9, 9], 0, &[]);
    assert_eq!([q(12, 0).w(w).h(4).h(0).w(0), q(12, 0).w(w).h(8).h(0).w(0x10000), q(1, 0).w(p.base + 99).w(w).hs(&[0, 0, 0, 5]).h(0).h(1).w(0).w(0)].map(|r| p.error(&mut s, r)), [2; 3]);
    // Properties: 4 MB.
    let n = (0..100).filter(|_| p.error(&mut s, q(18, 2).w(w).ws(&[23, 31, 8, 100_000]).b(&vec![1; 100_000])) == 0).count();
    assert_eq!(n, 41);
    // Windows as large as they may be cost the program, not the computer.
    let e: Vec<u8> = (0..3).map(|_| { let id = p.id(); p.fine(&mut s, q(1, 0).w(id).w(ROOT).hs(&[0, 0, 16384, 16384]).h(0).h(1).w(0).w(0)); p.error(&mut s, q(8, 0).w(id)) }).collect();
    assert_eq!(e, [11; 3]);
    s.gone(p.who);
    // Programs: 64.
    let all: Vec<P> = (0..64).map(|_| P::new(&mut s)).collect();
    assert!(s.connect().is_none());
    s.gone(all[9].who);
    assert_eq!(s.connect(), Some(9));
}
#[test]
fn a_program_that_never_reads() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let other = P::new(&mut s);
    let w = p.window(&mut s, ROOT, [0, 0, 1000, 1000], EVENTS, &[MOVES]);
    p.map(&mut s, w);
    p.hear(&mut s);
    // Questions wait while the answers do.
    for _ in 0..50 { s.feed(p.who, &q(73, 2).w(w).hs(&[0, 0, 1000, 1000]).w(!0).done()); }
    assert!(s.output(p.who).len() < 6 << 20 && s.busy(p.who) == (false, false), "{}", s.output(p.who).len());
    // What it is told can't wait, and then it goes.
    for i in 0..1_000_000u32 { if s.clients[p.who as usize].as_ref().unwrap().over { break; } happens(&mut s, 1, 2, &[i % 900, 5, 0]); }
    assert_eq!(s.dropped(), [p.who]);
    s.gone(p.who);
    assert_eq!(other.ask(&mut s, q(43, 0))[0], 1);
}
#[test]
fn windows_two_thousand_deep() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let top = p.window(&mut s, ROOT, [0, 0, 50, 50], EVENTS, &[KEYS]);
    let mut in_it = top;
    for _ in 0..2000 { let id = p.id(); p.say(&mut s, q(1, 0).w(id).w(in_it).hs(&[0, 0, 50, 50]).h(0).h(1).w(0).w(2).w(7)); p.map(&mut s, id); in_it = id; }
    p.map(&mut s, top);
    s.flush();
    assert_eq!(only(&s).at(9, 9), 7);
    p.fine(&mut s, q(42, 0).w(in_it).w(0));
    p.hear(&mut s);
    happens(&mut s, 1, 3, &[5, 5, 1, 0]);
    happens(&mut s, 1, 1, &[30, 97, 0]);
    assert_eq!(kinds(&p.hear(&mut s)), [] as [u8; 0]);
    assert_eq!(p.error(&mut s, q(7, 0).w(top).w(in_it).w(0)), 8);
    p.fine(&mut s, q(4, 0).w(top));
    assert!(s.desk.wins.is_empty());
}

// ---- one clipboard with everybody else ----
const COPIER: u32 = 0x14;
const FIXES: u8 = 130;
const FORMS: [&str; 4] = ["CLIPBOARD", "TARGETS", "UTF8_STRING", "INCR"];
/// Somebody who isn't an X11 program copies. The server sees it the next time it wakes.
fn elsewhere(s: &mut S, text: &str) { s.desk.clip = (s.desk.clip.0 + 1, text.into()); }
fn wakes(s: &mut S, after: u32) { let now = s.now + after; s.tick(now); }
/// A program that can copy: its window, and the numbers of the names above.
struct Copies { p: P, w: u32, n: [u32; 4] }
impl Copies {
    fn new(s: &mut S) -> Copies { let mut p = P::new(s); let w = shown(s, &mut p, PROPERTY); let n = FORMS.map(|n| p.atom(s, n)); p.hear(s); Copies { p, w, n } }
    fn takes(&self, s: &mut S) { self.p.say(s, q(22, 0).ws(&[self.w, self.n[0], 0])); }
    /// The questions it got from the server: the form, where to put it, and the time.
    fn asked(&self, s: &mut S) -> Vec<[u32; 3]> { self.p.hear(s).iter().filter(|e| e[0] == 30).map(|e| { assert_eq!([4, 8, 12, 16].map(|i| u32at(e, i))[1..], [self.w, COPIER, self.n[0]]); [20, 24, 4].map(|i| u32at(e, i)) }).collect() }
    fn one(&self, s: &mut S, form: u32) -> [u32; 3] { let a = self.asked(s); assert_eq!((a.len(), a.first().map(|a| a[0])), (1, Some(form))); assert!(a[0][2] != 0); a[0] }
    fn writes(&self, s: &mut S, a: [u32; 3], kind: u32, format: u8, v: &[u8]) { assert_eq!(self.p.error(s, q(18, 0).w(COPIER).w(a[1]).w(kind).b(&[format, 0, 0, 0]).w((v.len() / (format as usize / 8)) as u32).b(v)), 0); }
    /// "It is there", or with nothing that it can't be had.
    fn says(&self, s: &mut S, a: [u32; 3], there: bool) { let mut e = [0u8; 32]; e[0] = 31; for (i, v) in [a[2], COPIER, self.n[0], a[0], if there { a[1] } else { 0 }].iter().enumerate() { e[4 + 4 * i..8 + 4 * i].copy_from_slice(&v.to_le_bytes()); } self.p.say(s, q(25, 0).w(COPIER).w(0).b(&e)); }
    fn lists(&self, s: &mut S, forms: &[&str]) { let a = self.one(s, self.n[1]); let l: Vec<u8> = forms.iter().flat_map(|f| self.p.atom(s, f).to_le_bytes()).collect(); self.writes(s, a, 4, 32, &l); self.says(s, a, true); }
    fn copies(&self, s: &mut S, text: &str) { self.takes(s); self.lists(s, &["TARGETS", "UTF8_STRING"]); let a = self.one(s, self.n[2]); self.writes(s, a, self.n[2], 8, text.as_bytes()); self.says(s, a, true); assert_eq!(s.desk.clip.1, text); }
    /// Asks for a form of what is copied. Its type, how wide its numbers are, and the bytes.
    fn pastes(&self, s: &mut S, name: u32, form: &str) -> Option<(u32, u8, Vec<u8>)> {
        let (f, to) = (self.p.atom(s, form), self.p.atom(s, "PASTED"));
        self.p.hear(s);
        self.p.say(s, q(24, 0).ws(&[self.w, name, f, to, 0]));
        let e = self.p.hear(s);
        let e = e.iter().find(|e| e[0] == 31).expect("no answer");
        assert_eq!([8, 12, 16].map(|i| u32at(e, i)), [self.w, name, f]);
        if u32at(e, 20) == 0 { return None; }
        let r = self.p.ask(s, q(20, 1).w(self.w).ws(&[to, 0, 0, 1 << 20]));
        Some((u32at(&r, 8), r[1], r[32..32 + u32at(&r, 16) as usize * (r[1] as usize / 8).max(1)].to_vec()))
    }
    fn holder(&self, s: &mut S, name: u32) -> u32 { u32at(&self.p.ask(s, q(23, 0).w(name)), 8) }
}
fn words(b: &[u8]) -> Vec<u32> { b.chunks(4).map(|b| u32at(b, 0)).collect() }
#[test]
fn what_an_x11_program_copies_is_everybodys() {
    let mut s = server();
    let a = Copies::new(&mut s);
    a.copies(&mut s, "Grüße");
    // It still has it for other X11 programs, and hears nothing of the server's own change.
    wakes(&mut s, 1);
    assert_eq!((a.holder(&mut s, a.n[0]), a.p.hear(&mut s).len()), (a.w, 0));
    // Line ends as AXIOM has them, and no zeros at the end.
    let gives = |s: &mut S, forms: &[&str], kind: &str, format: u8, v: &[u8]| { a.takes(s); a.lists(s, forms); let q = a.asked(s); if let Some(q) = q.first() { let k = a.p.atom(s, kind); a.writes(s, *q, k, format, v); a.says(s, *q, true); } (q.first().map(|q| q[0]), s.desk.clip.1.clone()) };
    let [mime, html] = ["text/plain;charset=utf-8", "text/html"].map(|n| a.p.atom(&mut s, n));
    let utf8 = a.n[2];
    assert_eq!(gives(&mut s, &["STRING", "UTF8_STRING", "text/plain;charset=utf-8"], "UTF8_STRING", 8, b"a\r\nb\n\0\0"), (Some(utf8), "a\nb\n".into()));
    assert_eq!(gives(&mut s, &["text/html", "text/plain;charset=utf-8", "STRING"], "text/plain;charset=utf-8", 8, "ä".as_bytes()), (Some(mime), "ä".into()));
    // The type that comes decides, not the one that was asked for.
    assert_eq!(gives(&mut s, &["STRING"], "STRING", 8, b"\xE4\xF6"), (Some(31), "äö".into()));
    assert_eq!(gives(&mut s, &["UTF8_STRING"], "STRING", 8, b"\xE4"), (Some(utf8), "ä".into()));
    // What isn't text empties the clipboard: what was there before isn't what was copied.
    for (forms, kind, format, v) in [(&["UTF8_STRING"][..], "text/html", 8, &b"<b>"[..]), (&["UTF8_STRING"], "UTF8_STRING", 8, b"\xFF\xFE"), (&["UTF8_STRING"], "UTF8_STRING", 32, b"abcd"), (&["image/png"], "image/png", 8, b"PNG"), (&[], "STRING", 8, b"x")] {
        a.copies(&mut s, "before");
        assert_eq!(gives(&mut s, forms, kind, format, v).1, "", "{forms:?} {kind}");
    }
    assert_ne!(html, 0);
    // One that has no list is asked for the two oldest forms.
    a.takes(&mut s);
    let q0 = a.one(&mut s, a.n[1]);
    a.says(&mut s, q0, false);
    let q1 = a.one(&mut s, utf8);
    a.says(&mut s, q1, false);
    let q2 = a.one(&mut s, 31);
    a.writes(&mut s, q2, 31, 8, b"old");
    a.says(&mut s, q2, true);
    assert_eq!(s.desk.clip.1, "old");
    a.takes(&mut s);
    for form in [a.n[1], utf8, 31] { let q = a.one(&mut s, form); a.says(&mut s, q, false); }
    assert_eq!((a.asked(&mut s).len(), s.desk.clip.1.as_str()), (0, ""));
    // No memory for it: nothing is better than something else.
    a.copies(&mut s, "before");
    s.desk.no_room = true;
    assert_eq!(gives(&mut s, &["UTF8_STRING"], "UTF8_STRING", 8, b"new").1, "");
}
#[test]
fn a_long_copy_comes_in_pieces() {
    let mut s = server();
    let a = Copies::new(&mut s);
    let long = |s: &mut S, text: &[u8], piece: usize| {
        a.takes(s);
        a.lists(s, &["UTF8_STRING"]);
        let q0 = a.one(s, a.n[2]);
        a.writes(s, q0, a.n[3], 32, &9u32.to_le_bytes());
        // Only now does it look at the window, so nothing may have been taken before.
        a.p.fine(s, q(2, 0).w(COPIER).w(EVENTS).w(PROPERTY));
        assert!(a.p.hear(s).is_empty());
        a.says(s, q0, true);
        let read = |s: &mut S| { let e = a.p.hear(s); assert_eq!(e.iter().filter(|e| e[0] == 28 && e[16] == 1).map(|e| (u32at(e, 4), u32at(e, 8))).collect::<Vec<_>>(), [(COPIER, q0[1])]); };
        read(s);
        for piece in text.chunks(piece) { wakes(s, 1); a.p.say(s, q(18, 0).w(COPIER).ws(&[q0[1], a.n[2], 8, piece.len() as u32]).b(piece)); read(s); }
        a.p.say(s, q(18, 0).w(COPIER).ws(&[q0[1], a.n[2], 8, 0]));
        read(s);
    };
    // A letter may be cut in two.
    long(&mut s, "äx".repeat(1000).as_bytes(), 5);
    assert_eq!(s.desk.clip.1, "äx".repeat(1000));
    // Exactly 1 MB is still shared. More is taken to its end and thrown away, and takes no memory.
    long(&mut s, &vec![b'y'; 1 << 20], 1 << 16);
    assert_eq!(s.desk.clip.1.len(), 1 << 20);
    let much = vec![b'z'; 100 << 16];
    let used = most(|| long(&mut s, &much, 1 << 16));
    assert_eq!(s.desk.clip.1, "");
    assert!(used < 8 << 20, "{used}");
    a.copies(&mut s, "after");
    // The same in one go.
    big(&mut s, &a.p);
    a.takes(&mut s);
    a.lists(&mut s, &["UTF8_STRING"]);
    let q0 = a.one(&mut s, a.n[2]);
    assert!(self::long(&mut s, &a.p, q(18, 0).w(COPIER).ws(&[q0[1], a.n[2], 8, 5 << 20]).b(&vec![b'a'; 5 << 20])));
    assert_eq!(a.p.hear(&mut s).len(), 0);
    a.says(&mut s, q0, true);
    assert_eq!(s.desk.clip.1, "");
    // Only what the server says about its window counts for it.
    assert!(s.used()[1].0 < 100 && s.window(COPIER).unwrap().props.is_empty());
}
#[test]
fn a_program_that_says_nothing_is_not_waited_for() {
    let mut s = server();
    let a = Copies::new(&mut s);
    a.copies(&mut s, "before");
    assert_eq!(s.next(), None);
    a.takes(&mut s);
    // The server says when it has to wake although nothing happens.
    let wait = s.next().unwrap() as u32;
    assert!((4900..5100).contains(&wait), "{wait}");
    wakes(&mut s, wait - 1);
    assert_eq!(s.desk.clip.1, "before");
    wakes(&mut s, 1);
    assert_eq!((s.next(), s.desk.clip.1.as_str()), (None, ""));
    // Late is better than never.
    a.lists(&mut s, &["UTF8_STRING"]);
    let q0 = a.one(&mut s, a.n[2]);
    a.writes(&mut s, q0, a.n[2], 8, b"late");
    a.says(&mut s, q0, true);
    assert_eq!(s.desk.clip.1, "late");
    // But not over something newer, and that is no error either.
    a.takes(&mut s);
    a.lists(&mut s, &["UTF8_STRING"]);
    let q0 = a.one(&mut s, a.n[2]);
    elsewhere(&mut s, "newer");
    a.writes(&mut s, q0, a.n[2], 8, b"older");
    a.says(&mut s, q0, true);
    assert_eq!(s.desk.clip.1, "newer");
    wakes(&mut s, 6000);
    assert_eq!(s.desk.clip.1, "newer");
    a.p.hear(&mut s);
    // One word every four seconds doesn't hold up everybody for ever.
    a.copies(&mut s, "before");
    a.takes(&mut s);
    a.lists(&mut s, &["UTF8_STRING"]);
    let q0 = a.one(&mut s, a.n[2]);
    a.writes(&mut s, q0, a.n[3], 32, &[0; 4]);
    a.says(&mut s, q0, true);
    for i in 0..9 { assert_eq!(s.desk.clip.1.is_empty(), i > 7, "{i}"); wakes(&mut s, 4000); a.writes(&mut s, q0, a.n[2], 8, b"."); }
}
#[test]
fn two_that_copy_at_once() {
    let mut s = server();
    let (a, b) = (Copies::new(&mut s), Copies::new(&mut s));
    // One question at a time, and the last word counts.
    for _ in 0..50 { a.takes(&mut s); }
    a.lists(&mut s, &["UTF8_STRING"]);
    let q0 = a.one(&mut s, a.n[2]);
    a.takes(&mut s);
    a.writes(&mut s, q0, a.n[2], 8, b"first");
    a.says(&mut s, q0, true);
    a.lists(&mut s, &["UTF8_STRING"]);
    let q0 = a.one(&mut s, a.n[2]);
    // Another one copies, and what this one still says counts for nothing. It isn't its fault.
    b.takes(&mut s);
    a.writes(&mut s, q0, a.n[2], 8, b"late");
    b.lists(&mut s, &["UTF8_STRING"]);
    let q1 = b.one(&mut s, b.n[2]);
    assert_ne!(q0[1], q1[1]);
    b.writes(&mut s, q1, b.n[2], 8, b"second");
    assert_eq!(a.p.error(&mut s, q(19, 0).ws(&[COPIER, q0[1]])), 0);
    b.says(&mut s, q1, true);
    a.says(&mut s, q0, true);
    assert_eq!(s.desk.clip.1, "second");
    // Nobody can read there, look at it unasked, or say anything else there.
    a.takes(&mut s);
    let q2 = a.one(&mut s, a.n[1]);
    a.writes(&mut s, q2, 31, 8, b"secret");
    for p in [&a, &b] { for name in [q1[1], q2[1]] { let r = p.p.ask(&mut s, q(20, 0).w(COPIER).ws(&[name, 0, 0, 9])); assert_eq!((r[0], r[1], u32at(&r, 8), u32at(&r, 12), r.len()), (1, 0, 0, 0, 32)); } }
    let r = b.p.ask(&mut s, q(21, 0).w(COPIER));
    assert_eq!((r[0], u16at(&r, 8)), (1, 0));
    let c = Copies::new(&mut s);
    assert_eq!([q(20, 0).w(COPIER).ws(&[q2[1], 0, 0, 9]), q(21, 0).w(COPIER)].map(|r| c.p.error(&mut s, r)), [3; 2]);
    assert_eq!([q(18, 0).w(COPIER).ws(&[39, 31, 8, 1]).b(b"x"), q(2, 0).w(COPIER).w(EVENTS).w(PROPERTY), q(25, 0).w(COPIER).w(0).b(&[31; 32]), q(3, 0).w(COPIER), q(15, 0).w(COPIER)].map(|r| c.p.error(&mut s, r)), [3; 5]);
    assert_eq!(c.p.error(&mut s, q(14, 0).w(COPIER)), 9);
    // GTK 3 says nothing if it can't look at the window that asks.
    assert_eq!([3, 14, 15].map(|op| b.p.ask(&mut s, q(op, 0).w(COPIER))[0]), [1; 3]);
    assert_eq!(b.p.error(&mut s, q(25, 0).w(COPIER).w(0).b(&{ let mut e = [0; 32]; e[0] = 2; e })), 3);
}
#[test]
fn an_asked_program_may_look_at_the_window() {
    let mut s = server();
    let (a, b) = (Copies::new(&mut s), Copies::new(&mut s));
    a.copies(&mut s, "x");
    let here = b.p.atom(&mut s, "HERE");
    assert_eq!([3, 14, 15].map(|op| a.p.error(&mut s, q(op, 0).w(b.w))), [3, 9, 3]);
    b.p.say(&mut s, q(24, 0).ws(&[b.w, b.n[0], b.n[2], here, 0]));
    a.p.hear(&mut s);
    let tree = a.p.ask(&mut s, q(15, 0).w(b.w));
    assert_eq!((tree[0], u32at(&tree, 8), u16at(&tree, 16)), (1, ROOT, 0));
    assert_eq!([3, 14].map(|op| a.p.ask(&mut s, q(op, 0).w(b.w))[0]), [1; 2]);
}
/// What an asked program is told to do must not end it, whatever the one that asked does meanwhile.
#[test]
fn asking_does_not_end_a_program() {
    let mut s = server();
    let (a, mut b) = (Copies::new(&mut s), Copies::new(&mut s));
    a.copies(&mut s, "x");
    let answer = |s: &mut S, a: &Copies, w: u32, prop: u32| { let mut e = [0u8; 32]; e[0] = 31; for (i, v) in [0, w, a.n[0], a.n[2], prop].iter().enumerate() { e[4 + 4 * i..8 + 4 * i].copy_from_slice(&v.to_le_bytes()); } [a.p.error(s, q(18, 0).w(w).ws(&[prop, a.n[2], 8, 5]).b(b"hello")), a.p.error(s, q(25, 0).w(w).w(0).b(&e))] };
    // More questions than are kept: the first is still answered.
    let names: Vec<u32> = (0..80).map(|i| b.p.atom(&mut s, &format!("P{i}"))).collect();
    for n in &names { b.p.say(&mut s, q(24, 0).ws(&[b.w, b.n[0], b.n[2], *n, 0])); }
    assert_eq!(kinds(&b.p.hear(&mut s)), vec![31; 16]);
    assert_eq!(a.p.hear(&mut s).len(), 64);
    for n in &names[..64] { assert_eq!(answer(&mut s, &a, b.w, *n), [0; 2]); }
    // The one that asks has no room.
    big(&mut s, &b.p);
    b.p.say(&mut s, q(24, 0).ws(&[b.w, b.n[0], b.n[2], names[70], 0]));
    let full = b.p.atom(&mut s, "FULL");
    assert!(long(&mut s, &b.p, q(18, 0).w(b.w).ws(&[full, 31, 8, (4 << 20) - 9000]).b(&vec![0; (4 << 20) - 9000])));
    assert!(b.p.hear(&mut s).iter().all(|e| e[0] != 0));
    assert_eq!(a.p.error(&mut s, q(18, 0).w(b.w).ws(&[names[70], a.n[2], 8, 9000]).b(&[1; 9000])), 0);
    assert_eq!(answer(&mut s, &a, b.w, names[70])[1], 0);
    // Its window goes, and then the program itself.
    let w = shown(&mut s, &mut b.p, 0);
    b.p.say(&mut s, q(24, 0).ws(&[w, b.n[0], b.n[2], names[0], 0]));
    b.p.say(&mut s, q(4, 0).w(w));
    assert_eq!(answer(&mut s, &a, w, names[0]), [0; 2]);
    b.p.say(&mut s, q(24, 0).ws(&[b.w, b.n[0], b.n[2], names[0], 0]));
    let only_its = b.p.atom(&mut s, "ONLY ITS");
    b.p.say(&mut s, q(24, 0).ws(&[b.w, b.n[0], b.n[2], only_its, 0]));
    s.gone(b.p.who);
    // What a name means can still be asked, too.
    assert_eq!(a.p.error(&mut s, q(17, 0).w(only_its)), 0);
    assert_eq!(answer(&mut s, &a, b.w, names[0]), [0; 2]);
    // Once all is answered, it is an error again later on.
    assert_eq!(answer(&mut s, &a, b.w, only_its), [0; 2]);
    wakes(&mut s, 61_000);
    assert_eq!(answer(&mut s, &a, b.w, names[0]), [3; 2]);
}
/// The same with one that is stopped for some minutes, with one that asks for much and goes, and with one that takes away what it is given.
#[test]
fn an_answer_may_take_its_time() {
    let mut s = server();
    let (a, mut b, c) = (Copies::new(&mut s), Copies::new(&mut s), Copies::new(&mut s));
    a.copies(&mut s, "x");
    let answer = |s: &mut S, w: u32, prop: u32, there: bool| { let mut e = [0u8; 32]; e[0] = 31; for (i, v) in [0, w, a.n[0], a.n[2], if there { prop } else { 0 }].iter().enumerate() { e[4 + 4 * i..8 + 4 * i].copy_from_slice(&v.to_le_bytes()); } a.p.error(s, q(25, 0).w(w).w(0).b(&e)) };
    let writes = |s: &mut S, w: u32, prop: u32, kind: u32, v: &[u8]| a.p.error(s, q(18, 0).w(w).ws(&[prop, kind, 8, v.len() as u32]).b(v));
    let here = b.p.atom(&mut s, "HERE");
    let asks = |s: &mut S, p: &Copies, w: u32| p.p.say(s, q(24, 0).ws(&[w, p.n[0], p.n[2], here, 0]));
    // One stays and one goes.
    let gone = shown(&mut s, &mut b.p, 0);
    for w in [b.w, gone] { asks(&mut s, &b, w); }
    b.p.fine(&mut s, q(4, 0).w(gone));
    for _ in 0..5 { wakes(&mut s, 61_000); }
    for w in [b.w, gone] { assert_eq!((writes(&mut s, w, here, a.n[2], b"hello"), answer(&mut s, w, here, true)), (0, 0)); }
    assert_eq!(&b.p.ask(&mut s, q(20, 0).w(b.w).ws(&[here, 0, 0, 9]))[32..37], b"hello");
    // What it still does in the window that went is no error for another minute.
    wakes(&mut s, 50_000);
    assert_eq!(writes(&mut s, gone, here, a.n[2], b"more"), 0);
    wakes(&mut s, 11_000);
    assert_eq!(writes(&mut s, gone, here, a.n[2], b"more"), 3);
    // Questions without an answer don't keep the one who asks from asking for ever.
    let d = Copies::new(&mut s);
    for _ in 0..65 { asks(&mut s, &d, d.w); }
    assert_eq!((kinds(&a.p.hear(&mut s)), kinds(&d.p.hear(&mut s))), (vec![30; 64], vec![31]));
    wakes(&mut s, 61_000);
    asks(&mut s, &d, d.w);
    assert_eq!((kinds(&a.p.hear(&mut s)), kinds(&d.p.hear(&mut s))), (vec![30], vec![]));
    for _ in 0..65 { assert_eq!(answer(&mut s, d.w, 0, false), 0); }
    // Many questions, all answered, whose window has gone. The next one is asked.
    for _ in 0..4 {
        let w = shown(&mut s, &mut b.p, 0);
        for _ in 0..64 { asks(&mut s, &b, w); }
        b.p.fine(&mut s, q(4, 0).w(w));
        assert_eq!(kinds(&a.p.hear(&mut s)), [30; 64]);
        for _ in 0..64 { assert_eq!(answer(&mut s, w, 0, false), 0); }
    }
    asks(&mut s, &c, c.w);
    assert_eq!((kinds(&a.p.hear(&mut s)), kinds(&c.p.hear(&mut s))), (vec![30], vec![]));
    // The same, but it never answers: some say nothing when they can't look at the window. A minute later others can ask, and so can the same one, also when its windows are still there.
    assert_eq!(answer(&mut s, c.w, here, false), 0);
    c.p.hear(&mut s);
    for stays in [false, true] {
        let mut e = Copies::new(&mut s);
        for _ in 0..4 {
            let w = shown(&mut s, &mut e.p, 0);
            for _ in 0..64 { asks(&mut s, &e, w); }
            if !stays { e.p.fine(&mut s, q(4, 0).w(w)); }
            assert_eq!(kinds(&a.p.hear(&mut s)), [30; 64]);
            if stays { wakes(&mut s, 61_000); }
        }
        if !stays {
            asks(&mut s, &c, c.w);
            assert_eq!((kinds(&a.p.hear(&mut s)), kinds(&c.p.hear(&mut s))), (vec![], vec![31]));
            wakes(&mut s, 61_000);
            e.p.hear(&mut s);
            asks(&mut s, &e, e.w);
            assert_eq!((kinds(&a.p.hear(&mut s)), kinds(&e.p.hear(&mut s))), (vec![30], vec![]));
        }
        asks(&mut s, &c, c.w);
        assert_eq!((kinds(&a.p.hear(&mut s)), kinds(&c.p.hear(&mut s))), (vec![30], vec![]), "{stays}");
        // Who has that many without an answer has enough of them.
        if stays { e.p.hear(&mut s); asks(&mut s, &e, e.w); assert_eq!((kinds(&a.p.hear(&mut s)), kinds(&e.p.hear(&mut s))), (vec![], vec![31])); }
        s.gone(e.p.who);
        wakes(&mut s, 61_000);
        asks(&mut s, &c, c.w);
        assert_eq!((kinds(&a.p.hear(&mut s)), kinds(&c.p.hear(&mut s))), (vec![30], vec![]), "{stays}");
        for _ in 0..2 { assert_eq!(answer(&mut s, c.w, here, false), 0); }
        c.p.hear(&mut s);
    }
    // Two that have many without an answer, and whose windows are there or went just now: none is dropped.
    let mut two = [Copies::new(&mut s), Copies::new(&mut s)];
    let mut first = 0;
    for _ in 0..4 {
        for e in &mut two {
            let w = shown(&mut s, &mut e.p, 0);
            if first == 0 { first = w; }
            for _ in 0..64 { asks(&mut s, e, w); }
        }
        wakes(&mut s, 61_000);
    }
    assert_eq!(kinds(&a.p.hear(&mut s)), [30; 512]);
    assert_eq!(writes(&mut s, first, here, a.n[2], b"late"), 0);
    for e in two { s.gone(e.p.who); }
    wakes(&mut s, 59_000);
    assert_eq!(writes(&mut s, first, here, a.n[2], b"late"), 0);
    wakes(&mut s, 2_000);
    assert_eq!(writes(&mut s, first, here, a.n[2], b"late"), 3);
    // Only so many are kept of those that are never answered, the last ones.
    let mut e = Copies::new(&mut s);
    let old: Vec<u32> = (0..3 * 4).map(|i| {
        let w = shown(&mut s, &mut e.p, 0);
        for _ in 0..64 { asks(&mut s, &e, w); }
        e.p.fine(&mut s, q(4, 0).w(w));
        if i % 4 == 3 { wakes(&mut s, 61_000); }
        w
    }).collect();
    assert_eq!(kinds(&a.p.hear(&mut s)), [30; 3 * 256]);
    assert_eq!([old[0], old[7], old[8], old[11]].map(|w| writes(&mut s, w, here, a.n[2], b"late")), [3, 3, 0, 0]);
    // The first word about a long text is taken away before the notice comes.
    asks(&mut s, &b, b.w);
    assert_eq!(a.p.error(&mut s, q(18, 0).w(b.w).ws(&[here, a.n[3], 32, 1, 9])), 0);
    b.p.fine(&mut s, q(19, 0).w(b.w).w(here));
    assert_eq!((answer(&mut s, b.w, here, true), writes(&mut s, b.w, here, a.n[2], b"piece"), writes(&mut s, b.w, here, a.n[2], b"")), (0, 0, 0));
    assert_eq!(writes(&mut s, b.w, here, a.n[2], b"more"), 3);
}
/// What a program that copies more than once, or late, leaves on the clipboard.
#[test]
fn copying_again_counts() {
    // The window that copied is replaced before the program has read the question about it.
    let mut s = server();
    let mut a = Copies::new(&mut s);
    a.takes(&mut s);
    a.p.say(&mut s, q(4, 0).w(a.w));
    wakes(&mut s, 5);
    let old: Vec<_> = s.output(a.p.who).drain(..).collect();
    let old = old.chunks(32).find(|e| e[0] == 30).map(|e| [20, 24, 4].map(|i| u32at(e, i))).unwrap();
    a.w = shown(&mut s, &mut a.p, PROPERTY);
    a.takes(&mut s);
    let new = a.one(&mut s, a.n[1]);
    assert_ne!(old[2], new[2]);
    // No to the old question is none to the new one.
    a.says(&mut s, old, false);
    a.writes(&mut s, new, 4, 32, &a.n[2].to_le_bytes());
    a.says(&mut s, new, true);
    let q0 = a.one(&mut s, a.n[2]);
    a.writes(&mut s, q0, a.n[2], 8, b"new window");
    a.says(&mut s, q0, true);
    assert_eq!(s.desk.clip.1, "new window");
    // Twice before it has read the first question. Programs made with Xt say no to a question from before the second time. What they have may be a password.
    a.takes(&mut s);
    wakes(&mut s, 5);
    a.takes(&mut s);
    let q0 = a.one(&mut s, a.n[1]);
    a.says(&mut s, q0, false);
    a.lists(&mut s, &["UTF8_STRING", "x-kde-passwordManagerHint"]);
    let q0 = a.one(&mut s, a.n[2]);
    a.writes(&mut s, q0, a.n[2], 8, b"hunter2");
    a.says(&mut s, q0, true);
    assert_eq!(s.desk.clip.1, "hunter2");
    s.gone(a.p.who);
    assert_eq!(s.desk.clip.1, "");
    // One that was too slow, says something after all, copies again, and ends or gives up before it is asked: nothing, and not what somebody else copied before that.
    for ends in [true, false] {
        let a = Copies::new(&mut s);
        a.takes(&mut s);
        let q0 = a.one(&mut s, a.n[1]);
        wakes(&mut s, 5001);
        a.writes(&mut s, q0, 4, 32, &a.n[2].to_le_bytes());
        elsewhere(&mut s, "old");
        wakes(&mut s, 1);
        a.takes(&mut s);
        if ends { s.gone(a.p.who); } else { a.p.say(&mut s, q(22, 0).ws(&[0, a.n[0], 0])); }
        assert_eq!(s.desk.clip.1, "", "{ends}");
    }
}
/// Bytes put before a long text move all of it.
#[test]
fn writing_an_answer_waits_its_turn() {
    let mut s = server();
    let a = Copies::new(&mut s);
    big(&mut s, &a.p);
    a.takes(&mut s);
    a.lists(&mut s, &["UTF8_STRING"]);
    let q0 = a.one(&mut s, a.n[2]);
    assert!(long(&mut s, &a.p, q(18, 0).w(COPIER).ws(&[q0[1], a.n[2], 8, 900_000]).b(&vec![b'a'; 900_000])));
    let all: Vec<u8> = (0..30_000).flat_map(|_| q(18, 1).w(COPIER).ws(&[q0[1], a.n[2], 8, 4]).b(b"abcd").done()).collect();
    let worst = longest(&mut s, &a.p, &all);
    assert!(worst < 200, "{worst} ms");
}
#[test]
fn what_was_copied_outlives_its_program() {
    let copied = |s: &mut S| { let a = Copies::new(s); a.copies(s, "kept"); a };
    let gives_up = |s: &mut S, a: &Copies| a.p.say(s, q(22, 0).ws(&[0, a.n[0], 0]));
    // It ends, or its window goes: the server has it.
    let mut s = server();
    let (a, b) = (copied(&mut s), Copies::new(&mut s));
    s.gone(a.p.who);
    assert_eq!((b.holder(&mut s, b.n[0]), b.pastes(&mut s, b.n[0], "UTF8_STRING")), (COPIER, Some((b.n[2], 8, b"kept".to_vec()))));
    let a = copied(&mut s);
    a.p.fine(&mut s, q(4, 0).w(a.w));
    wakes(&mut s, 5000);
    assert_eq!((b.holder(&mut s, b.n[0]), s.desk.clip.1.as_str()), (COPIER, "kept"));
    // It says that it has nothing any more, and means it.
    let a = copied(&mut s);
    gives_up(&mut s, &a);
    assert!((900..1100).contains(&s.next().unwrap()));
    wakes(&mut s, 900);
    assert_eq!(s.desk.clip.1, "kept");
    wakes(&mut s, 200);
    assert_eq!((b.holder(&mut s, b.n[0]), s.next(), s.desk.clip.1.as_str()), (0, None, ""));
    // It says so because it ends, or because a window closes, before or after.
    let a = copied(&mut s);
    gives_up(&mut s, &a);
    s.gone(a.p.who);
    wakes(&mut s, 2000);
    assert_eq!(s.desk.clip.1, "kept");
    for first in [true, false] {
        let mut a = copied(&mut s);
        let w = shown(&mut s, &mut a.p, 0);
        wakes(&mut s, 3000);
        if first { gives_up(&mut s, &a); }
        wakes(&mut s, 500);
        a.p.fine(&mut s, q(4, 0).w(w));
        if !first { wakes(&mut s, 400); gives_up(&mut s, &a); }
        wakes(&mut s, 2000);
        assert_eq!((b.holder(&mut s, b.n[0]), s.desk.clip.1.as_str()), (COPIER, "kept"), "{first}");
    }
    // Somebody else copies in that second.
    let a = copied(&mut s);
    gives_up(&mut s, &a);
    elsewhere(&mut s, "newer");
    wakes(&mut s, 2000);
    assert_eq!(s.desk.clip.1, "newer");
    // A password goes with its program, and at once.
    for ends in [true, false] {
        let a = Copies::new(&mut s);
        a.takes(&mut s);
        a.lists(&mut s, &["UTF8_STRING", "x-kde-passwordManagerHint"]);
        let q0 = a.one(&mut s, a.n[2]);
        a.writes(&mut s, q0, a.n[2], 8, b"hunter2");
        a.says(&mut s, q0, true);
        assert_eq!(s.desk.clip.1, "hunter2");
        if ends { s.gone(a.p.who); } else { gives_up(&mut s, &a); }
        assert_eq!(s.desk.clip.1, "", "{ends}");
    }
    // And nothing newer goes with it.
    elsewhere(&mut s, "mine");
    wakes(&mut s, 1);
    // One that ends before it answered leaves nothing, not what was there before.
    let a = Copies::new(&mut s);
    a.takes(&mut s);
    s.gone(a.p.who);
    assert_eq!(s.desk.clip.1, "");
    // The next one gets its number, and not its questions.
    let next = Copies::new(&mut s);
    assert_eq!(next.p.who, a.p.who);
    next.copies(&mut s, "next");
    // What is only selected is nobody else's, and nothing goes with it.
    b.p.fine(&mut s, q(22, 0).ws(&[b.w, 1, 0]));
    assert!(b.asked(&mut s).is_empty());
    b.p.fine(&mut s, q(22, 0).ws(&[0, 1, 0]));
    wakes(&mut s, 2000);
    assert_eq!(s.desk.clip.1, "next");
    assert!(s.window(COPIER).unwrap().props.is_empty());
}
#[test]
fn what_others_copy_reaches_x11_programs() {
    let mut s = server();
    let (a, b) = (Copies::new(&mut s), Copies::new(&mut s));
    assert_eq!((a.holder(&mut s, a.n[0]), a.pastes(&mut s, a.n[0], "UTF8_STRING")), (0, None));
    a.copies(&mut s, "old");
    // Before it hears of the key that pastes, it hears that its text isn't the newest.
    elsewhere(&mut s, "über €\n");
    let (now, win) = (s.now, *s.desk.wins.keys().next().unwrap() as u32);
    a.p.fine(&mut s, q(2, 0).w(a.w).w(EVENTS).w(PROPERTY | 1));
    s.event([win, 1, 47, 118, 2, 0], now);
    let e = a.p.hear(&mut s);
    let (lost, key) = (e.iter().position(|e| e[0] == 29).unwrap(), e.iter().position(|e| e[0] == 2).unwrap());
    assert!(lost < key);
    assert_eq!([8, 12].map(|i| u32at(&e[lost], i)), [a.w, a.n[0]]);
    assert_eq!(a.holder(&mut s, a.n[0]), COPIER);
    let utf8 = "über €\n".as_bytes().to_vec();
    let [mime, plain] = ["text/plain;charset=utf-8", "text/plain"].map(|n| a.p.atom(&mut s, n));
    // PRIMARY gives the same for as long as nobody has selected something.
    for name in [a.n[0], 1] {
        for (form, kind) in [("UTF8_STRING", a.n[2]), ("TEXT", a.n[2]), ("text/plain;charset=utf-8", mime), ("text/plain", plain)] { assert_eq!(a.pastes(&mut s, name, form), Some((kind, 8, utf8.clone())), "{form}"); }
        assert_eq!(a.pastes(&mut s, name, "STRING"), Some((31, 8, b"\xFCber ?\n".to_vec())));
        assert_eq!(a.pastes(&mut s, name, "image/png"), None);
    }
    let (kind, format, l) = a.pastes(&mut s, a.n[0], "TARGETS").unwrap();
    let all: Vec<u32> = ["TARGETS", "MULTIPLE", "TIMESTAMP", "UTF8_STRING", "STRING", "TEXT", "text/plain", "text/plain;charset=utf-8"].iter().map(|n| a.p.atom(&mut s, n)).collect();
    assert_eq!((kind, format, l.len()), (4, 32, 32));
    assert!(all.iter().all(|a| words(&l).contains(a)));
    let (kind, format, t) = a.pastes(&mut s, a.n[0], "TIMESTAMP").unwrap();
    assert!((kind, format) == (19, 32) && words(&t)[0] != 0);
    b.p.fine(&mut s, q(22, 0).ws(&[b.w, 1, 0]));
    assert_eq!((a.holder(&mut s, 1), a.holder(&mut s, a.n[0]), s.desk.clip.1.as_str()), (b.w, COPIER, "über €\n"));
    assert!(b.asked(&mut s).is_empty());
    // Without a place to put it, it goes where the form's name says.
    a.p.say(&mut s, q(24, 0).ws(&[a.w, a.n[0], a.n[2], 0, 0]));
    assert_eq!(&a.p.ask(&mut s, q(20, 0).w(a.w).ws(&[a.n[2], 0, 0, 100]))[32..34], "ü".as_bytes());
    // Several at once. What can't be had loses its place in the list.
    let names = ["M1", "M2", "M3", "M4", "LIST"].map(|n| a.p.atom(&mut s, n));
    let [png, multiple] = ["image/png", "MULTIPLE"].map(|n| a.p.atom(&mut s, n));
    let pairs: Vec<u8> = [a.n[2], names[0], png, names[1], 31, names[2], multiple, names[3], 31, 0, 31, 0xFFFFFF].iter().flat_map(|v| v.to_le_bytes()).collect();
    a.p.set(&mut s, 0, a.w, names[4], 4, 32, &pairs);
    a.p.hear(&mut s);
    a.p.say(&mut s, q(24, 0).ws(&[a.w, a.n[0], multiple, names[4], 0]));
    assert_eq!(a.p.hear(&mut s).last().map(|e| (e[0], u32at(e, 20))), Some((31, names[4])));
    let mut get = |n: u32| a.p.ask(&mut s, q(20, 0).w(a.w).ws(&[n, 0, 0, 100]))[32..].to_vec();
    assert_eq!(words(&get(names[4])), [a.n[2], names[0], png, 0, 31, names[2], multiple, 0, 31, 0, 31, 0]);
    assert_eq!((get(names[0])[..2].to_vec(), get(names[1]).len(), get(names[2])[0]), ("ü".as_bytes().to_vec(), 0, 0xFC));
    // 1 MB comes whole. Without room for it there is none, and no error.
    elsewhere(&mut s, &"x".repeat(1 << 20));
    wakes(&mut s, 1);
    assert_eq!(a.pastes(&mut s, a.n[0], "UTF8_STRING").unwrap().2.len(), 1 << 20);
    for i in 0..4 { let n = a.p.atom(&mut s, &format!("BIG{i}")); a.p.say(&mut s, q(24, 0).ws(&[a.w, a.n[0], a.n[2], n, 0])); let e = a.p.hear(&mut s); assert_eq!((e.last().map(|e| (e[0], u32at(e, 20))), e.iter().all(|e| e[0] != 0)), (Some((31, if i < 3 { n } else { 0 })), true)); }
    // Nothing at all.
    elsewhere(&mut s, "");
    wakes(&mut s, 1);
    assert_eq!((a.holder(&mut s, a.n[0]), a.pastes(&mut s, a.n[0], "TARGETS")), (0, None));
    // Nothing of all this is in what the server says.
    assert!(s.log.iter().all(|l| !l.contains("ber") && !l.contains("xx")), "{:?}", s.log);
}
/// Asking for a long text again and again is work, and others get their turn.
#[test]
fn pasting_waits_its_turn() {
    let mut s = server();
    let a = Copies::new(&mut s);
    elsewhere(&mut s, &"x".repeat(1 << 20));
    wakes(&mut s, 1);
    let all: Vec<u8> = (0..5000).flat_map(|_| q(24, 0).ws(&[a.w, a.n[0], a.n[2], a.n[2], 0]).done()).collect();
    let start = worked();
    assert!(s.feed(a.p.who, &all));
    assert!(s.busy(a.p.who).0, "it did all of them at once");
    let took = worked() - start;
    assert!(took < 400, "{took} ms");
}
#[test]
fn xfixes_tells_who_has_what() {
    let mut s = server();
    let (a, b) = (Copies::new(&mut s), Copies::new(&mut s));
    let r = b.p.ask(&mut s, q(98, 0).h(6).h(0).b(b"XFIXES"));
    assert_eq!(r[8..12], [1, FIXES, 81, 133]);
    let list = b.p.ask(&mut s, q(99, 0));
    assert!(list[1] == 6 && list.windows(7).any(|w| w == b"\x06XFIXES"));
    let mut version = |a, c| { let r = b.p.ask(&mut s, q(FIXES, 0).ws(&[a, c])); (u32at(&r, 8), u32at(&r, 12)) };
    assert_eq!([version(6, 0), version(2, 0), version(1, 3), version(0, 0)], [(2, 0), (2, 0), (1, 3), (0, 0)]);
    let listen = |w: u32, name: u32, mask: u32| q(FIXES, 2).ws(&[w, name, mask]);
    b.p.fine(&mut s, listen(ROOT, b.n[0], 7));
    b.p.fine(&mut s, listen(b.w, 1, 1));
    assert_eq!([listen(a.w, 1, 1), listen(b.w, 0xFFFFFF, 1), listen(b.w, 1, 8), q(FIXES, 2)].map(|r| b.p.error(&mut s, r)), [3, 5, 2, 16]);
    // Which kind of news, the window that listens, who has it now, and what.
    let news = |s: &mut S| b.p.hear(s).iter().filter(|e| e[0] == 81).map(|e| (e[1], u32at(e, 4), u32at(e, 8), u32at(e, 12))).collect::<Vec<_>>();
    let (clip, had) = (b.n[0], |s: &mut S| { let e = b.p.hear(s); e.iter().filter(|e| e[0] == 81 && u32at(e, 12) == b.n[0]).map(|e| u32at(e, 20)).last().unwrap() });
    elsewhere(&mut s, "one");
    wakes(&mut s, 1);
    assert_eq!(news(&mut s), [(0, ROOT, COPIER, clip), (0, b.w, COPIER, 1)]);
    a.takes(&mut s);
    assert_eq!(news(&mut s), [(0, ROOT, a.w, clip)]);
    a.lists(&mut s, &["UTF8_STRING"]);
    let q0 = a.one(&mut s, a.n[2]);
    a.writes(&mut s, q0, a.n[2], 8, b"two");
    a.says(&mut s, q0, true);
    assert_eq!(news(&mut s), [(0, b.w, COPIER, 1)]);
    // Qt believes only what is later than what it knows.
    wakes(&mut s, 10);
    a.takes(&mut s);
    let first = had(&mut s);
    elsewhere(&mut s, "three");
    wakes(&mut s, 0);
    assert!(had(&mut s) > first);
    a.copies(&mut s, "four");
    news(&mut s);
    s.gone(a.p.who);
    assert_eq!(news(&mut s), [(2, ROOT, COPIER, clip)]);
    // The rest of version 2 is there, does nothing, and answers only where the protocol has an answer.
    for op in [1u8, 3, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 20, 21, 22, 23, 26, 27] { b.p.hear(&mut s); b.p.say(&mut s, q(FIXES, op).ws(&[b.w; 5])); assert!(b.p.hear(&mut s).is_empty(), "{op}"); }
    for op in [4, 19, 24, 25] { let r = b.p.ask(&mut s, q(FIXES, op).ws(&[b.w; 2])); assert_eq!((r[0], r.len() >= 32), (1, true), "{op}"); }
    assert_eq!(b.p.error(&mut s, q(FIXES, 28)), 1);
    // Limits, and no more news after the window or the wish has gone.
    b.p.fine(&mut s, listen(ROOT, clip, 0));
    elsewhere(&mut s, "five");
    wakes(&mut s, 1);
    assert_eq!(news(&mut s), [(0, b.w, COPIER, 1)]);
    let many: Vec<u8> = (0..40).map(|i| { let n = b.p.atom(&mut s, &format!("S{i}")); b.p.error(&mut s, listen(b.w, n, 1)) }).collect();
    assert_eq!((many.iter().filter(|e| **e == 0).count(), many[39]), (31, 11));
    b.p.fine(&mut s, q(4, 0).w(b.w));
    elsewhere(&mut s, "six");
    wakes(&mut s, 1);
    assert!(news(&mut s).is_empty());
}
/// Somebody who copies without end doesn't fill up a program that listens and has no time just now. Afterwards it knows how things are.
#[test]
fn news_does_not_pile_up() {
    let mut s = server();
    let (a, b) = (Copies::new(&mut s), Copies::new(&mut s));
    b.p.fine(&mut s, q(FIXES, 2).ws(&[b.w, b.n[0], 7]));
    let two: Vec<u8> = (0..600).flat_map(|_| [q(22, 0).ws(&[a.w, a.n[0], 0]).done(), q(22, 0).ws(&[0, a.n[0], 0]).done()].concat()).collect();
    for _ in 0..200 { let mut more: &[u8] = &two; while s.feed(a.p.who, more) && s.busy(a.p.who).0 { more = &[]; } s.output(a.p.who).clear(); wakes(&mut s, 0); }
    assert!(s.output(b.p.who).len() < 2 << 20, "{}", s.output(b.p.who).len());
    a.takes(&mut s);
    b.p.hear(&mut s);
    wakes(&mut s, 0);
    let e = b.p.hear(&mut s);
    assert_eq!(e.iter().map(|e| (e[0], u32at(e, 8))).collect::<Vec<_>>(), [(81, a.w)]);
}
#[test]
fn a_hostile_program_does_no_harm() {
    let mut s = server();
    let mut good = P::new(&mut s);
    let w = good.window(&mut s, ROOT, [0, 0, 60, 60], BACK, &[0xABCDEF]);
    good.map(&mut s, w);
    let secret = good.atom(&mut s, "SECRET");
    good.set(&mut s, 0, w, secret, 31, 8, b"mine");
    let (mut d, mut times, mut heard, mut asked, start) = (Dice(0xDEAD_BEEF_0BAD_F00D), 0, 0, 0, std::time::Instant::now());
    let odd = [0u32, 1, 2, 3, 7, 255, 0x7FFF, 0x8000, 0xFFFF, 0x7FFF_FFFF, 0x8000_0000, 0xFFFF_FFFF, 0x4000_4000, ROOT, 0x11, 0x12, 0x13, COPIER];
    // What it takes to copy: the forms, and the name for the answers of the only other program there is.
    let forms = ["TARGETS", "UTF8_STRING", "INCR", "STRING", "MULTIPLE", "image/png", "_AXIOM_COPY1"].map(|n| good.atom(&mut s, n));
    let clip = good.atom(&mut s, "CLIPBOARD");
    good.hear(&mut s);
    let mem = most(|| for round in 0..150 {
        let p = P::new(&mut s);
        if round % 2 == 0 { big(&mut s, &p); }
        // Something to get hold of, with numbers that are guessed below.
        for r in [q(1, 0).w(p.base + 1).w(ROOT).hs(&[0, 0, 200, 100]).h(1).h(1).w(0).w(EVENTS).w(!0 & !(1 << 20 | 1 << 18)), q(1, 0).w(p.base + 2).w(p.base + 1).hs(&[5, 5, 50, 50]).h(1).h(1).w(0).w(0), q(53, 24).w(p.base + 3).w(ROOT).hs(&[30, 30]), q(53, 1).w(p.base + 4).w(ROOT).hs(&[8, 8]), q(55, 0).w(p.base + 5).w(p.base + 3).w(0), q(45, 0).w(p.base + 6).h(1).h(0).b(b"*"), q(8, 0).w(p.base + 1), q(8, 0).w(p.base + 2)] { p.say(&mut s, r); }
        for _ in 0..400 {
            // Every third request is one that a program sends when it copies, with something wrong in it more often than not.
            if d.n(0, 3) == 0 {
                let (f, g, w) = (forms[d.n(0, 7) as usize], forms[d.n(0, 7) as usize], p.base + d.n(1, 3) as u32);
                let r = match d.n(0, 8) {
                    0 | 1 => q(22, 0).ws(&[if d.n(0, 4) == 0 { 0 } else { w }, clip, 0]),
                    2 | 3 => { let n = d.n(0, 40) as usize; q(18, d.n(0, 3) as u8).w(COPIER).ws(&[if d.n(0, 5) == 0 { g } else { forms[6] }, f, [8, 32][d.n(0, 2) as usize], n as u32]).b(&forms.iter().flat_map(|f| f.to_le_bytes()).cycle().take(n * 4).collect::<Vec<_>>()) }
                    4 | 5 => q(25, 0).w(COPIER).w(0).ws(&[31, 0, COPIER, clip, f, if d.n(0, 4) == 0 { 0 } else { forms[6] }, 0, 0]),
                    6 => q(24, 0).ws(&[w, clip, f, g, 0]),
                    _ => q(2, 0).w(COPIER).w(EVENTS).w(PROPERTY),
                };
                if !s.feed(p.who, &r.done()) { break; }
                asked += p.hear(&mut s).iter().filter(|e| e[0] == 30 && u32at(e, 12) == COPIER).count();
                if d.n(0, 10) == 0 { let now = s.now + d.n(0, 7000) as u32; s.tick(now); if d.n(0, 3) == 0 { elsewhere(&mut s, "x"); } }
            }
            let op = d.n(0, 256) as u8;
            let op = if op > 240 { [FIXES, RANDR, XKB, PRESENT][op as usize % 4] } else if op > 200 { XI } else if op > 135 { d.n(1, 78) as u8 } else { op };
            let mut r = q(op, if op == XI { d.n(38, 64) } else if d.n(0, 2) == 0 { d.n(0, 4) } else { d.n(0, 256) } as u8);
            for _ in 0..d.n(0, 14) { r = r.w(match d.n(0, 10) { 0..=4 => p.base + d.n(0, 9) as u32, 5 => good.base + d.n(0, 4) as u32, 6 | 7 => odd[d.n(0, odd.len() as i32) as usize], 8 => (d.n(0, 300) | d.n(0, 300) << 16) as u32, _ => d.n(0, i32::MAX) as u32 }); }
            let mut b = r.done();
            // Sometimes the length is a lie. Not often: what comes after a long one is taken for more of it.
            if d.n(0, 150) == 0 { let n = d.n(0, 40) as u16; b[2..4].copy_from_slice(&n.to_le_bytes()); }
            if !s.feed(p.who, &b) { break; }
            if d.n(0, 20) == 0 { let v: Vec<u32> = (0..4).map(|_| if d.n(0, 2) == 0 { d.n(-50, 300) as u32 } else { odd[d.n(0, 12) as usize] }).collect(); let (win, kind) = (d.n(0, 400) as u32, d.n(0, 10) as u32); /* The person doesn't close the other one's window. */ if (win, kind) != (1, 5) { happens(&mut s, win, kind, &v); } }
            if d.n(0, 9) == 0 { s.flush(); s.output(p.who).clear(); }
        }
        (times, heard) = (times + 1, heard + s.clients[p.who as usize].as_ref().map_or(0, |c| c.seq as usize));
        let [(pics, pics_all), (props, props_all)] = s.used();
        assert!(pics <= 64 << 20 && pics_all <= 256 << 20 && props <= 4 << 20 && props_all <= 64 << 20);
        s.dropped();
        if s.clients[p.who as usize].is_some() { s.gone(p.who); }
        assert_eq!(s.desk.wins.len(), 1, "round {round}");
    });
    println!("{times} programs, {heard} requests, {} MB at most, {asked} questions about what they copied, {:?}", mem >> 20, start.elapsed());
    assert!(asked > 500 && heard > 20_000, "{asked} {heard}");
    assert!(mem < 600 << 20, "{} MB", mem >> 20);
    // The other one lost nothing and noticed nothing, but for the new keyboards that the desktop spoke of.
    assert!(good.hear(&mut s).iter().all(|e| matches!(e[0] & 127, 9 | 10 | 22 | 34)), "it heard something");
    s.flush();
    assert_eq!((only(&s).at(5, 5), only(&s).w), (0xABCDEF, 60));
    let r = good.ask(&mut s, q(20, 0).w(w).ws(&[secret, 0, 0, 9]));
    assert_eq!(&r[32..36], b"mine");
    assert_eq!(s.used(), [(60 * 60 * 8, 60 * 60 * 8), (s.used()[1].0, s.used()[1].0)]);
}

// ---- drawing ----
/// A picture to draw on, and what is in it afterwards.
fn pixmap(s: &mut S, p: &mut P, w: i16, h: i16, depth: u8) -> u32 { let id = p.id(); p.fine(s, q(53, depth).w(id).w(ROOT).hs(&[w, h])); id }
fn image(s: &mut S, p: &P, d: u32, w: i16, h: i16) -> Vec<u32> { let r = p.ask(s, q(73, 2).w(d).hs(&[0, 0, w, h]).w(!0)); assert_eq!(r[0], 1, "error {}", r[1]); r[32..].chunks(4).map(|b| u32at(b, 0)).collect() }
/// A picture as text: one letter for each pixel.
fn drawn(s: &mut S, p: &P, d: u32, w: i16, h: i16) -> String { image(s, p, d, w, h).chunks(w as usize).map(|r| r.iter().map(|v| match v { 0 => '.', 1 => '#', 2 => 'o', 3 => '+', _ => '?' }).collect::<String>()).collect::<Vec<_>>().join("\n") }
fn looks(s: &mut S, p: &P, d: u32, w: i16, want: &[&str]) { let got = drawn(s, p, d, w, want.len() as i16); assert_eq!(got, want.join("\n"), "\n{got}\n"); }
#[test]
fn sixteen_ways_to_put_a_pixel() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let d = pixmap(&mut s, &mut p, 4, 1, 24);
    // From the protocol's table, for what is put and what is there: 0 0, 0 1, 1 0, 1 1.
    let table = [[0, 0, 0, 0], [0, 0, 0, 1], [0, 0, 1, 0], [0, 0, 1, 1], [0, 1, 0, 0], [0, 1, 0, 1], [0, 1, 1, 0], [0, 1, 1, 1], [1, 0, 0, 0], [1, 0, 0, 1], [1, 0, 1, 0], [1, 0, 1, 1], [1, 1, 0, 0], [1, 1, 0, 1], [1, 1, 1, 0], [1, 1, 1, 1]];
    for (how, want) in table.iter().enumerate() {
        let g = p.gc(&mut s, d, 4, &[0xFF_FFFF]);
        p.fine(&mut s, q(70, 0).w(d).w(g).hs(&[1, 0, 1, 1, 3, 0, 1, 1]));
        p.fine(&mut s, q(56, 0).w(g).w(4).w(0));
        p.fine(&mut s, q(70, 0).w(d).w(g).hs(&[0, 0, 1, 1, 2, 0, 1, 1]));
        for (fg, x) in [(0, 0), (0xFF_FFFF, 2)] { p.fine(&mut s, q(56, 0).w(g).w(1 | 4).ws(&[how as u32, fg])); p.fine(&mut s, q(70, 0).w(d).w(g).hs(&[x, 0, 2, 1])); }
        assert_eq!(image(&mut s, &p, d, 4, 1), want.map(|b| b * 0xFF_FFFF), "{how}");
    }
    // Only some planes.
    let g = p.gc(&mut s, d, 2 | 4, &[0xFF00, 0x12_3456]);
    p.fine(&mut s, q(70, 0).w(d).w(g).hs(&[0, 0, 4, 1]));
    assert_eq!(image(&mut s, &p, d, 4, 1), [0xFF_34FF; 4]);
    assert_eq!(p.error(&mut s, q(56, 0).w(g).w(1).w(16)), 2);
}
#[test]
fn clipping_tiles_and_stipples() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let d = pixmap(&mut s, &mut p, 8, 4, 24);
    let all = |g: u32| q(70, 0).w(d).w(g).hs(&[0, 0, 8, 4]);
    let g = p.gc(&mut s, d, 4 | 8, &[1, 2]);
    // Rectangles, moved by where the clipping begins.
    p.fine(&mut s, q(59, 0).w(g).hs(&[1, 1, 0, 0, 2, 1, 4, 1, 9, 9]));
    p.fine(&mut s, all(g));
    looks(&mut s, &p, d, 8, &["........", ".##.....", ".....###", ".....###"]);
    // None at all lets nothing through.
    p.fine(&mut s, q(59, 0).w(g).hs(&[0, 0]));
    p.fine(&mut s, q(56, 0).w(g).w(4).w(2));
    p.fine(&mut s, all(g));
    looks(&mut s, &p, d, 8, &["........", ".##.....", ".....###", ".....###"]);
    // A picture of bits as the mask, and then as a stipple: two by two, with one corner set.
    let bit = pixmap(&mut s, &mut p, 2, 2, 1);
    let one = p.gc(&mut s, bit, 4, &[1]);
    p.fine(&mut s, q(70, 0).w(bit).w(one).hs(&[1, 0, 1, 1]));
    p.fine(&mut s, q(56, 0).w(g).w(1 << 17 | 1 << 18 | 1 << 19).ws(&[2, 1, bit]));
    p.fine(&mut s, all(g));
    looks(&mut s, &p, d, 8, &["........", ".##o....", ".....###", ".....###"]);
    p.fine(&mut s, q(56, 0).w(g).w(1 << 8 | 1 << 11 | 1 << 19).ws(&[2, bit, 0]));
    p.fine(&mut s, all(g));
    looks(&mut s, &p, d, 8, &[".o.o.o.o", ".##o....", ".o.o.o#o", ".....###"]);
    p.fine(&mut s, q(56, 0).w(g).w(4 | 8 | 1 << 8 | 1 << 12).ws(&[1, 3, 3, 1]));
    p.fine(&mut s, all(g));
    looks(&mut s, &p, d, 8, &["#+#+#+#+", "++++++++", "#+#+#+#+", "++++++++"]);
    // A tile, which goes on as it was even after its picture is freed.
    let tile = pixmap(&mut s, &mut p, 3, 1, 24);
    let t = p.gc(&mut s, tile, 4, &[2]);
    p.fine(&mut s, q(64, 0).w(tile).w(t).hs(&[1, 0]));
    p.fine(&mut s, q(56, 0).w(g).w(1 << 8 | 1 << 10 | 1 << 12).ws(&[1, tile, -1i32 as u32]));
    p.fine(&mut s, q(54, 0).w(tile));
    p.fine(&mut s, all(g));
    looks(&mut s, &p, d, 8, &["o..o..o."; 4]);
    // The wrong depth for either.
    assert_eq!((p.error(&mut s, q(56, 0).w(g).w(1 << 10).w(bit)), p.error(&mut s, q(56, 0).w(g).w(1 << 11).w(d)), p.error(&mut s, q(70, 0).w(bit).w(g).hs(&[0, 0, 1, 1]))), (8, 8, 8));
}
#[test]
fn pictures_in_every_form() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let d = pixmap(&mut s, &mut p, 5, 2, 24);
    let g = p.gc(&mut s, d, 4 | 8, &[1, 2]);
    // Bits: the lowest comes first, rows end at 32, and some at the start may be left out.
    p.fine(&mut s, q(72, 0).w(d).w(g).hs(&[5, 2, 0, 0]).b(&[0, 1, 0, 0]).ws(&[0b01101, 0b10000]));
    looks(&mut s, &p, d, 5, &["#o##o", "oooo#"]);
    p.fine(&mut s, q(72, 0).w(d).w(g).hs(&[3, 1, 1, 1]).b(&[2, 1, 0, 0]).w(0b10100));
    looks(&mut s, &p, d, 5, &["#o##o", "o#o##"]);
    // Planes, the highest first, there and back.
    let r = p.ask(&mut s, q(73, 1).w(d).hs(&[0, 0, 5, 2]).w(3));
    assert_eq!((r[1], r[32..].chunks(4).map(|b| u32at(b, 0)).collect::<Vec<_>>()), (24, vec![0b10010, 0b00101, 0b01101, 0b11010]));
    let mut planes = vec![0u32; 44];
    planes.extend([0b10010, 0b00101, 0b01101, 0b11010]);
    p.fine(&mut s, q(70, 0).w(d).w(g).hs(&[0, 0, 5, 2]));
    p.fine(&mut s, q(72, 1).w(d).w(g).hs(&[5, 2, 0, 0]).b(&[0, 24, 0, 0]).ws(&planes));
    looks(&mut s, &p, d, 5, &["#o##o", "o#o##"]);
    // Depth 1 and 32.
    let bit = pixmap(&mut s, &mut p, 33, 1, 1);
    let one = p.gc(&mut s, bit, 4, &[1]);
    p.fine(&mut s, q(72, 2).w(bit).w(one).hs(&[33, 1, 0, 0]).b(&[0, 1, 0, 0]).ws(&[5, 1]));
    let r = p.ask(&mut s, q(73, 2).w(bit).hs(&[0, 0, 33, 1]).w(!0));
    assert_eq!((r[1], r.len(), u32at(&r, 32), u32at(&r, 36)), (1, 40, 5, 1));
    let deep = pixmap(&mut s, &mut p, 1, 1, 32);
    let full = p.gc(&mut s, deep, 0, &[]);
    p.fine(&mut s, q(72, 2).w(deep).w(full).hs(&[1, 1, 0, 0]).b(&[0, 32, 0, 0]).w(0x8012_3456));
    assert_eq!(image(&mut s, &p, deep, 1, 1), [0x8012_3456]);
    // One plane as two colours.
    p.fine(&mut s, q(63, 0).w(bit).w(d).w(g).hs(&[0, 0, 1, 0, 3, 1]).w(1));
    looks(&mut s, &p, d, 5, &["##o#o"]);
    // Too few bytes, the wrong depth, outside.
    assert_eq!([q(72, 2).w(d).w(g).hs(&[5, 2, 0, 0]).b(&[0, 24, 0, 0]).ws(&[0; 9]), q(72, 2).w(d).w(g).hs(&[1, 1, 0, 0]).b(&[0, 32, 0, 0]).w(0), q(73, 2).w(d).hs(&[1, 0, 5, 2]).w(!0), q(62, 0).w(bit).w(d).w(g).hs(&[0, 0, 0, 0, 1, 1]), q(53, 24).w(p.base + 900).w(ROOT).hs(&[0, 5]), q(53, 8).w(p.base + 900).w(ROOT).hs(&[5, 5]), q(53, 24).w(p.base + 900).w(ROOT).h(16385).h(1)].map(|r| p.error(&mut s, r)), [16, 8, 8, 8, 2, 2, 11]);
}
#[test]
fn copying_says_what_was_missing() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let w = p.window(&mut s, ROOT, [0, 0, 8, 2], BACK, &[3]);
    p.map(&mut s, w);
    let g = p.gc(&mut s, w, 4, &[1]);
    p.fine(&mut s, q(70, 0).w(w).w(g).hs(&[0, 0, 4, 2]));
    // Onto itself, one to the right.
    p.say(&mut s, q(62, 0).w(w).w(w).w(g).hs(&[0, 0, 1, 0, 6, 1]));
    let e = p.hear(&mut s);
    assert_eq!((kinds(&e).last(), u32at(e.last().unwrap(), 4), e.last().unwrap()[10]), (Some(&14), w, 62));
    looks(&mut s, &p, w, 8, &["#####+++", "####++++"]);
    // From beyond the edge: the background, and the program hears which part.
    p.say(&mut s, q(62, 0).w(w).w(w).w(g).hs(&[4, 0, 0, 0, 6, 2]));
    let e = p.hear(&mut s);
    assert_eq!((e[0][0], [8, 10, 12, 14, 16].map(|i| u16at(&e[0], i)), e[0][20]), (13, [4, 0, 2, 2, 0], 62));
    looks(&mut s, &p, w, 8, &["#+++++++", "++++++++"]);
    // Not if it doesn't want to know.
    p.fine(&mut s, q(56, 0).w(g).w(1 << 16).w(0));
    p.say(&mut s, q(62, 0).w(w).w(w).w(g).hs(&[4, 0, 0, 0, 6, 2]));
    assert!(p.hear(&mut s).is_empty());
}
#[test]
fn lines_and_shapes() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let fresh = |s: &mut S, p: &mut P, mask: u32, v: &[u32]| { let d = pixmap(s, p, 9, 7, 24); (d, p.gc(s, d, 4 | 8 | mask, &[&[1, 2], v].concat())) };
    // Points, counted from the one before.
    let (d, g) = fresh(&mut s, &mut p, 0, &[]);
    p.fine(&mut s, q(64, 1).w(d).w(g).hs(&[1, 1, 2, 0, 0, 2]));
    looks(&mut s, &p, d, 9, &[".........", ".#.#.....", ".........", "...#....."]);
    // Lines that meet, segments that don't, and a rectangle, which is one larger than it says.
    let (d, g) = fresh(&mut s, &mut p, 0, &[]);
    p.fine(&mut s, q(65, 0).w(d).w(g).hs(&[0, 0, 4, 0, 4, 3]));
    p.fine(&mut s, q(66, 0).w(d).w(g).hs(&[6, 0, 8, 2, 0, 5, 0, 6]));
    p.fine(&mut s, q(67, 0).w(d).w(g).hs(&[5, 4, 3, 2]));
    looks(&mut s, &p, d, 9, &["#####.#..", "....#..#.", "....#...#", "....#....", ".....####", "#....#..#", "#....####"]);
    // Where lines meet, a pixel is drawn once, so inverting works.
    let (d, g) = fresh(&mut s, &mut p, 0, &[]);
    p.fine(&mut s, q(56, 0).w(g).w(1).w(6));
    p.fine(&mut s, q(65, 0).w(d).w(g).hs(&[0, 0, 3, 0, 3, 3, 0, 3, 0, 0]));
    looks(&mut s, &p, d, 9, &["####.....", "#..#.....", "#..#.....", "####....."]);
    // Dashes: three and one, from the second on, and with the other colour between them.
    let (d, g) = fresh(&mut s, &mut p, 1 << 5, &[1]);
    p.fine(&mut s, q(58, 0).w(g).h(1).h(2).b(&[3, 1]));
    p.fine(&mut s, q(65, 0).w(d).w(g).hs(&[0, 0, 8, 0]));
    p.fine(&mut s, q(56, 0).w(g).w(1 << 5).w(2));
    p.fine(&mut s, q(65, 0).w(d).w(g).hs(&[0, 1, 8, 1]));
    looks(&mut s, &p, d, 9, &["##.###.##", "##o###o##"]);
    // Wide ones: three high, ends cut off or sticking out.
    let (d, g) = fresh(&mut s, &mut p, 1 << 4, &[3]);
    p.fine(&mut s, q(65, 0).w(d).w(g).hs(&[2, 1, 6, 1]));
    p.fine(&mut s, q(56, 0).w(g).w(1 << 6).w(3));
    p.fine(&mut s, q(65, 0).w(d).w(g).hs(&[2, 5, 6, 5]));
    looks(&mut s, &p, d, 9, &["..####...", "..####...", "..####...", ".........", ".#######.", ".#######.", ".#######."]);
    // A shape that crosses itself is hollow by one rule and full by the other.
    let star = |d: u32, g: u32| q(69, 0).w(d).w(g).b(&[0; 4]).hs(&[0, 0, 6, 0, 6, 6, 0, 6, 0, 0, 2, 2, 4, 2, 4, 4, 2, 4, 2, 2]);
    let (d, g) = fresh(&mut s, &mut p, 0, &[]);
    p.fine(&mut s, star(d, g));
    looks(&mut s, &p, d, 9, &["######...", "######...", "##..##...", "##..##...", "######...", "######...", "........."]);
    p.fine(&mut s, q(56, 0).w(g).w(1 << 9).w(1));
    p.fine(&mut s, star(d, g));
    looks(&mut s, &p, d, 9, &["######...", "######...", "######...", "######...", "######...", "######...", "........."]);
    // Circles, whole and in part: from the right, upwards.
    let (d, g) = fresh(&mut s, &mut p, 0, &[]);
    p.fine(&mut s, q(71, 0).w(d).w(g).hs(&[0, 0, 6, 6, 0, 360 * 64]));
    let full = drawn(&mut s, &p, d, 9, 7);
    assert_eq!(full.lines().map(|l| l.matches('#').count()).collect::<Vec<_>>(), [1, 5, 5, 6, 5, 5, 0], "\n{full}");
}
#[test]
fn text_and_its_measures() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let font = p.id();
    p.fine(&mut s, q(45, 0).w(font).h(5).h(0).b(b"fixed"));
    // What it says of the font in every way it can be asked.
    let r = p.ask(&mut s, q(47, 0).w(font));
    let (wide, up, down) = (i16at(&r, 12), i16at(&r, 52), i16at(&r, 54));
    assert_eq!((i16at(&r, 28), wide, up + down, u16at(&r, 40), u16at(&r, 42), r.len()), (wide, 9, 18, 32, 126, 60));
    let r = p.ask(&mut s, q(48, 1).w(font).b(&[0, b'a', 0, b'b', 0, b'c', 0, 0]));
    assert_eq!((i16at(&r, 8), i16at(&r, 10), u32at(&r, 16)), (up, down, 27));
    let names = |s: &mut S, pat: &[u8]| { let r = p.ask(s, q(49, 0).h(10).h(pat.len() as u16).b(pat)); let n = r[32.min(r.len() - 1)] as usize; if u16at(&r, 8) == 0 { String::new() } else { String::from_utf8(r[33..33 + n].to_vec()).unwrap() } };
    assert_eq!((names(&mut s, b"fixed"), names(&mut s, b"-*-*-*-R-*-*-*-120-*-*-*-*-ISO8859-1").ends_with("iso8859-1")), ("fixed".into(), true));
    p.say(&mut s, q(50, 0).h(10).h(1).b(b"*"));
    let e = p.hear(&mut s);
    assert_eq!((e.len(), i16at(&e[0], 52), i16at(&e[0], 54), e[0][1] as usize, e[1][1], e[1].len()), (2, up, down, names(&mut s, b"*").len(), 0, 60));
    // Text with and without its background. The letters stand on the line.
    let d = pixmap(&mut s, &mut p, 40, 20, 24);
    let g = p.gc(&mut s, d, 4 | 8 | 1 << 14, &[1, 2, font]);
    p.fine(&mut s, q(76, 2).w(d).w(g).hs(&[1, up]).b(b"A_"));
    let t = drawn(&mut s, &p, d, 40, 20);
    let rows: Vec<&str> = t.lines().collect();
    assert_eq!((&rows[0][0..1], &rows[0][1..19], rows[17].contains('.') && !rows[17].contains('#'), &rows[18][..]), (".", "o".repeat(18).as_str(), true, ".".repeat(40).as_str()), "\n{t}");
    assert!(rows[up as usize - 1][1..10].contains('#') && !rows[up as usize][1..10].contains('#') && rows[up as usize..].iter().any(|r| r[10..19].contains('#')), "\n{t}");
    let e = pixmap(&mut s, &mut p, 40, 20, 24);
    // Pieces, with a gap of three in the second, and a change of font between them.
    p.fine(&mut s, q(74, 0).w(e).w(g).hs(&[1, up]).b(&[1, 0, b'A', 255, 0, 0, 0, 1, 1, 3, b'A']));
    let u = drawn(&mut s, &p, e, 40, 20);
    let rows: Vec<&str> = u.lines().collect();
    assert!(!u.contains('o') && rows.iter().all(|r| r[1..10] == r[13..22]) && rows.iter().zip(t.lines()).all(|(a, b)| a[1..10] == b[1..10].replace('o', ".")), "\n{u}");
}
#[test]
fn colours() {
    let mut s = server();
    let p = P::new(&mut s);
    let named = |s: &mut S, n: &str| { let r = p.ask(s, q(85, 0).w(0x11).h(n.len() as u16).h(0).b(n.as_bytes())); if r[0] == 0 { 0xE000_0000 | r[1] as u32 } else { u32at(&r, 8) } };
    let some = [("red", 0xFF0000), ("Light Steel Blue", 0xB0C4DE), ("gray50", 0x7F7F7F), ("grey", 0xBEBEBE), ("SteelBlue4", 0x36648B), ("DarkSlateGray", 0x2F4F4F), ("#12f", 0x1020F0), ("#123456", 0x123456), ("#1234567890ab", 0x125690), ("nonsense", 0xE000_000F)];
    for (n, v) in some { assert_eq!(named(&mut s, n), v, "{n}"); }
    let r = p.ask(&mut s, q(84, 0).w(0x11).h(0xFFFF).h(0x8080).h(0x1234).h(0));
    assert_eq!((u16at(&r, 8), u16at(&r, 10), u16at(&r, 12), u32at(&r, 16)), (0xFFFF, 0x8080, 0x1212, 0xFF8012));
    let r = p.ask(&mut s, q(91, 0).w(0x11).ws(&[0xFF8012, 0]));
    assert_eq!((u16at(&r, 8), u16at(&r, 32), u16at(&r, 34), u16at(&r, 36), u16at(&r, 40)), (2, 0xFFFF, 0x8080, 0x1212, 0));
    // The usual list, where this computer has it. Shades may be off by one.
    let list = std::fs::read_to_string("/etc/X11/rgb.txt").unwrap_or_default();
    let wrong: Vec<String> = list.lines().filter_map(|l| { let mut w = l.split_whitespace(); let c: Vec<i32> = (0..3).filter_map(|_| w.next()?.parse().ok()).collect(); (c.len() == 3).then(|| (c, w.collect::<Vec<_>>().join(" "))) })
        .filter(|(c, n)| { let v = named(&mut s, n); (0..3).any(|i| (c[i] - (v >> (16 - 8 * i) & 255) as i32).abs() > 1) || v >> 24 != 0 }).filter(|(_, n)| n != "DebianRed").map(|(c, n)| format!("{n} is {c:?}")).collect();
    assert!(wrong.is_empty(), "{wrong:?}");
}

// ---- compared with another X11 server ----
use std::io::{Read, Write};
/// Xvfb on a display of its own, or nothing where there is none.
struct Other { c: std::process::Child, to: std::os::unix::net::UnixStream, base: u32, root: u32 }
impl Other {
    fn start() -> Option<Other> {
        let made = std::process::Command::new("Xvfb").args(["-displayfd", "1", "-screen", "0", "1280x800x24", "-nolisten", "tcp"]).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn();
        let Ok(mut c) = made else { assert!(std::env::var_os("AXIOM_NO_SKIP").is_none(), "Xvfb is missing"); println!("SKIPPED: Xvfb is missing"); return None };
        let (mut n, mut b) = (String::new(), [0]);
        while c.stdout.as_mut().unwrap().read(&mut b).unwrap() == 1 && b[0] != b'\n' { n.push(b[0] as char); }
        let mut to = std::os::unix::net::UnixStream::connect(format!("/tmp/.X11-unix/X{n}")).unwrap();
        to.write_all(&HELLO).unwrap();
        let mut h = [0; 8];
        to.read_exact(&mut h).unwrap();
        let mut rest = vec![0; u16at(&h, 6) as usize * 4];
        to.read_exact(&mut rest).unwrap();
        assert_eq!(h[0], 1);
        let (base, vendor) = (u32at(&rest, 4), (u16at(&rest, 16) as usize).next_multiple_of(4));
        let root = u32at(&rest, 32 + vendor + rest[21] as usize * 8);
        Some(Other { c, to, base, root })
    }
    fn answer(&mut self) -> Vec<u8> {
        loop {
            let mut h = vec![0; 32];
            self.to.read_exact(&mut h).unwrap();
            assert_ne!(h[0], 0, "Xvfb: error {} for request {}", h[1], h[10]);
            if h[0] == 1 { let mut v = vec![0; u32at(&h, 4) as usize * 4]; self.to.read_exact(&mut v).unwrap(); h.extend(v); return h; }
        }
    }
}
impl Drop for Other { fn drop(&mut self) { let _ = self.c.kill(); let _ = self.c.wait(); } }
const SIZE: usize = 64;
/// Draws the same on both, on a picture of 64 by 64, and gives both. `f` gets the first number of the program's own: +1 is
/// the picture, +2 the drawing context, +3 a tile, +4 a stipple.
fn both(o: &mut Other, f: &dyn Fn(u32) -> Vec<Q>) -> [Vec<u32>; 2] {
    let all = |b: u32| {
        let tile: Vec<u32> = (0..35).map(|i| i * 0x070503 & 0xFF_FFFF).collect();
        let mut v = vec![q(53, 24).w(b + 1).w(ROOT).hs(&[64, 64]), q(53, 24).w(b + 3).w(ROOT).hs(&[7, 5]), q(53, 1).w(b + 4).w(ROOT).hs(&[8, 3]), q(55, 0).w(b + 2).w(b + 1).w(1 << 16).w(0), q(55, 0).w(b + 5).w(b + 4).w(4).w(1),
            q(70, 0).w(b + 1).w(b + 2).hs(&[0, 0, 64, 64]), q(72, 2).w(b + 3).w(b + 2).hs(&[7, 5, 0, 0]).b(&[0, 24, 0, 0]).ws(&tile), q(72, 2).w(b + 4).w(b + 5).hs(&[8, 3, 0, 0]).b(&[0, 1, 0, 0]).ws(&[0x35, 0xC2, 0x0F])];
        v.extend(f(b));
        v.push(q(73, 2).w(b + 1).hs(&[0, 0, 64, 64]).w(0xFF_FFFF));
        v
    };
    let pixels = |r: &[u8]| r[32..].chunks(4).map(|b| u32at(b, 0) & 0xFF_FFFF).collect::<Vec<_>>();
    let mut s = server();
    let p = P::new(&mut s);
    for q in all(p.base) { p.say(&mut s, q); }
    let r = p.hear(&mut s);
    assert!(r[0][0] == 1, "error {} for request {}", r[0][1], r[0][10]);
    let own = pixels(&r[0]);
    for q in all(o.base) { let mut b = q; if b.0.len() >= 12 && b.0[0] == 53 { b.0[8..12].copy_from_slice(&o.root.to_le_bytes()); } o.to.write_all(&b.done()).unwrap(); }
    let r = o.answer();
    for n in [1, 3, 4] { o.to.write_all(&q(54, 0).w(o.base + n).done()).unwrap(); }
    for n in [2, 5] { o.to.write_all(&q(60, 0).w(o.base + n).done()).unwrap(); }
    [own, pixels(&r)]
}
fn show(a: &[u32], b: &[u32]) -> String { (0..SIZE).map(|y| (0..SIZE).map(|x| { let i = y * SIZE + x; match (a[i] != 0, b[i] != 0) { _ if a[i] == b[i] => if a[i] == 0 { '.' } else { '#' }, (true, false) => 'A', (false, true) => 'X', _ => '?' } }).collect::<String>() + "\n").collect() }
struct Dice(u64);
impl Dice { fn n(&mut self, from: i32, to: i32) -> i32 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; from + (self.0 >> 33) as i32 % (to - from) } fn i(&mut self, a: i32, b: i32) -> i16 { self.n(a, b) as i16 } }
#[test]
fn core_drawing_agrees_with_xvfb() {
    let Some(mut o) = Other::start() else { return };
    // Rectangles, pictures and copies, in every way of putting pixels, with tiles, stipples and clipping: exactly the same.
    let mut d = Dice(0x1234_5678_9ABC_DEF1);
    for round in 0..60 {
        let seed = d.n(1, 1 << 30) as u64 * 77 + 1;
        let f = move |b: u32| {
            let (mut d, mut v, pm, g) = (Dice(seed), vec![], b + 1, b + 2);
            for _ in 0..12 {
                v.push(q(56, 0).w(g).w(1 | 2 | 4 | 8 | 1 << 8 | 1 << 10 | 1 << 11 | 1 << 12 | 1 << 13 | 1 << 17 | 1 << 18).ws(&[d.n(0, 16) as u32, if d.n(0, 3) == 0 { d.n(0, 1 << 24) as u32 } else { !0 }, d.n(0, 1 << 24) as u32, d.n(0, 1 << 24) as u32, d.n(0, 4) as u32, b + 3, b + 4, d.n(-9, 9) as u32, d.n(-9, 9) as u32, d.n(-9, 9) as u32, d.n(-9, 9) as u32]));
                match d.n(0, 3) { 0 => v.push(q(56, 0).w(g).w(1 << 19).w(0)), 1 => { let r: Vec<i16> = (0..3).flat_map(|i| [d.i(0, 40), i * 20 + d.i(0, 5), d.i(1, 50), d.i(1, 14)]).collect(); v.push(q(59, 0).w(g).hs(&[d.i(-9, 9), d.i(-9, 9)]).hs(&r)); } _ => {} }
                let r = [d.i(-20, 60), d.i(-20, 60), d.i(1, 60), d.i(1, 60)];
                v.push(match d.n(0, 6) {
                    0 | 1 => q(70, 0).w(pm).w(g).hs(&r).hs(&[r[1], r[0], 9, 9]),
                    2 => q(62, 0).w(pm).w(pm).w(g).hs(&[r[0].max(0), r[1].max(0), d.i(0, 40), d.i(0, 40)]).hs(&[r[2].min(64 - r[0].max(0)), r[3].min(64 - r[1].max(0))]),
                    3 => q(72, 0).w(pm).w(g).hs(&[20, 4, r[0], r[1]]).b(&[3, 1, 0, 0]).ws(&[0x5A5A5A, 0x123456, 0xFFFF, 0xF0F0F0]),
                    4 => q(63, 0).w(pm).w(pm).w(g).hs(&[0, 0, r[0], r[1], 30, 30]).w(1 << d.n(0, 24)),
                    _ => q(64, 0).w(pm).w(g).hs(&[r[0], r[1], r[2], r[3], 5, 5]),
                });
            }
            v
        };
        let [a, x] = both(&mut o, &f);
        assert!(a == x, "round {round}\n{}", show(&a, &x));
    }
    // Lines, shapes and arcs may differ, but only along their edges.
    let mut worst = BTreeMap::new();
    for round in 0..600 {
        let kind = ["thin lines", "wide lines", "polygons", "filled arcs", "arcs", "wide arcs", "dashes"][round % 7];
        let c: Vec<i16> = (0..8).map(|_| d.i(4, 60)).collect();
        let (wide, join, cap, rule, from, far) = (d.n(3, 12) as u32, d.n(0, 3) as u32, d.n(1, 4) as u32, d.n(0, 2) as u32, d.i(0, 360 * 64), d.i(-360 * 64, 360 * 64));
        let f = |b: u32| {
            let (pm, g) = (b + 1, b + 2);
            let gc = |mask: u32, v: &[u32]| q(56, 0).w(g).w(4 | mask).w(0xFF_FFFF).ws(v);
            let arc = [c[0].min(30), c[1].min(30), 1 + c[2] / 2, 1 + c[3] / 2, from, if round % 3 == 0 { 360 * 64 } else { far }];
            match kind {
                "thin lines" => vec![gc(0, &[]), q(65, 0).w(pm).w(g).hs(&c)],
                "wide lines" => vec![gc(1 << 4 | 1 << 6 | 1 << 7, &[wide, cap, join]), q(65, 0).w(pm).w(g).hs(&c[..6])],
                "polygons" => vec![gc(1 << 9, &[rule]), q(69, 0).w(pm).w(g).b(&[0; 4]).hs(&c)],
                "filled arcs" => vec![gc(1 << 22, &[rule]), q(71, 0).w(pm).w(g).hs(&arc)],
                "arcs" => vec![gc(0, &[]), q(68, 0).w(pm).w(g).hs(&arc)],
                "wide arcs" => vec![gc(1 << 4, &[3]), q(68, 0).w(pm).w(g).hs(&arc)],
                _ => vec![gc(1 << 5, &[1]), q(58, 0).w(g).h(2).h(2).b(&[5, 3]), q(65, 0).w(pm).w(g).hs(&c[..6])],
            }
        };
        let [a, x] = both(&mut o, &f);
        // Not on an edge: everything around it is the same as it is, in the other's picture.
        let deep = (0..SIZE * SIZE).filter(|i| a[*i] != x[*i]).filter(|i| {
            let (x0, y0) = (*i as i32 % 64, *i as i32 / 64);
            (-1..=1).all(|dy| (-1..=1).all(|dx| { let (u, v) = (x0 + dx, y0 + dy); u < 0 || v < 0 || u > 63 || v > 63 || x[(v * 64 + u) as usize] == x[*i] }))
        }).count();
        let off = a.iter().zip(&x).filter(|(a, b)| a != b).count();
        let w: &mut (usize, usize) = worst.entry(kind).or_default();
        *w = ((*w).0.max(off), (*w).1.max(deep));
        // A dash may end one pixel earlier, and wide arcs that are nearly flat are a little thinner or thicker.
        let few = match kind { "dashes" => 2, "wide arcs" => 8, _ => 0 };
        assert!(deep <= few && off <= 40, "{kind}, round {round}: {off} pixels differ, {deep} not at an edge. {c:?} width {wide} cap {cap} join {join} rule {rule} from {from} far {far}\n{}", show(&a, &x));
    }
    println!("most pixels that differ, and not at an edge: {worst:?}");
}

// ---- real programs ----
/// Serves this computer's own programs on a display that nobody uses.
#[test]
fn real_programs_draw_their_windows() {
    let there: Vec<&str> = ["xeyes", "xclock", "xlogo"].into_iter().filter(|p| std::path::Path::new("/usr/bin").join(p).exists()).collect();
    if there.len() < 3 { assert!(std::env::var_os("AXIOM_NO_SKIP").is_none(), "x11-apps is missing"); println!("SKIPPED: some of xeyes, xclock and xlogo are missing"); }
    let _ = std::fs::create_dir_all("/tmp/.X11-unix");
    let Some((n, door)) = (90..200).find_map(|n| Some((n, std::os::unix::net::UnixListener::bind(format!("/tmp/.X11-unix/X{n}")).ok()?))) else { panic!("no free display") };
    door.set_nonblocking(true).unwrap();
    let mut s = server();
    let mut kids: Vec<_> = there.iter().map(|p| std::process::Command::new(p).env("DISPLAY", format!(":{n}")).env_remove("XAUTHORITY").stderr(std::process::Stdio::piped()).spawn().unwrap()).collect();
    let (mut lines, start) = (vec![], std::time::Instant::now());
    // How many colours each window has. All of them have at least two once they have drawn.
    let drawn = |s: &S| s.desk.wins.values().filter(|w| w.px.iter().collect::<std::collections::HashSet<_>>().len() > 1).count();
    while drawn(&s) < there.len() && start.elapsed().as_secs() < 20 {
        if let Ok((to, _)) = door.accept() { to.set_nonblocking(true).unwrap(); lines.push((s.connect().unwrap(), to)); }
        for (who, to) in &mut lines {
            let mut b = [0; 65536];
            if let Ok(n) = to.read(&mut b) && n > 0 { assert!(s.feed(*who, &b[..n])); }
            let out: Vec<u8> = s.output(*who).drain(..).collect();
            let _ = to.write_all(&out);
        }
        s.flush();
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    let ended: Vec<_> = kids.iter_mut().map(|k| k.try_wait().unwrap()).collect();
    for k in &mut kids { let _ = k.kill(); let _ = k.wait(); }
    let _ = std::fs::remove_file(format!("/tmp/.X11-unix/X{n}"));
    if let Ok(to) = std::env::var("AXIOM_PICTURES") { for (i, w) in s.desk.wins.values().enumerate() { let mut b = format!("P6 {} {} 255\n", w.w, w.h).into_bytes(); b.extend(w.px.iter().flat_map(|p| [(p >> 16) as u8, (p >> 8) as u8, *p as u8])); std::fs::write(format!("{to}/{i}-{}.ppm", w.title), b).unwrap(); } }
    assert_eq!(drawn(&s), there.len(), "{:?} {ended:?} {:?}", s.desk.wins.values().map(|w| (&w.title, w.w, w.h)).collect::<Vec<_>>(), s.log);
    let mut titles: Vec<&str> = s.desk.wins.values().map(|w| &w.title[..]).collect();
    titles.sort();
    assert_eq!(titles, { let mut t = there.clone(); t.sort(); t });
    println!("{:?}", s.log);
}

// ---- the keyboard and the screen, as newer programs ask for them ----
/// Lets a program made elsewhere talk to the server's core through a socket, and gives what it says.
fn stranger(s: &mut S, name: &str, args: &[&str]) -> Option<(String, String)> {
    use std::{io::{Read, Write}, os::unix::net::UnixListener, process::{Command, Stdio}, time::{Duration, Instant}};
    let _ = std::fs::create_dir_all("/tmp/.X11-unix");
    let (n, l) = (90..200).find_map(|n| Some((n, UnixListener::bind(format!("/tmp/.X11-unix/X{n}")).ok()?))).expect("no free display");
    let (at, screen) = (format!("/tmp/.X11-unix/X{n}"), format!(":{n}"));
    l.set_nonblocking(true).unwrap();
    let args: Vec<String> = args.iter().map(|a| a.replace("SCREEN", &screen)).collect();
    let Ok(mut c) = Command::new(name).args(args).env("DISPLAY", &screen).env_remove("XAUTHORITY").stdout(Stdio::piped()).stderr(Stdio::piped()).spawn() else { let _ = std::fs::remove_file(&at); return None };
    let end = Instant::now() + Duration::from_secs(20);
    let mut there: Vec<(u32, std::os::unix::net::UnixStream)> = vec![];
    while c.try_wait().unwrap().is_none() {
        if Instant::now() > end { let _ = c.kill(); break; }
        if let Ok((p, _)) = l.accept() { p.set_nonblocking(true).unwrap(); there.push((s.connect().unwrap(), p)); }
        for (who, p) in &mut there {
            let mut b = [0; 65536];
            if let Ok(n) = p.read(&mut b) && n > 0 { s.feed(*who, &b[..n]); }
            let out: Vec<u8> = s.output(*who).drain(..).collect();
            let _ = p.write_all(&out);
        }
        std::thread::sleep(Duration::from_micros(300));
    }
    let _ = std::fs::remove_file(&at);
    let (mut a, mut b) = (String::new(), String::new());
    c.stdout.take().unwrap().read_to_string(&mut a).unwrap();
    c.stderr.take().unwrap().read_to_string(&mut b).unwrap();
    Some((a, b))
}
/// What `XKEYBOARD` says of the keys, read as libX11 and libxkbcommon do.
struct Map { kinds: Vec<(u8, Vec<(u8, u8)>, u8)>, keys: BTreeMap<u8, (u8, Vec<u32>)>, held: BTreeMap<u8, u8>, named: Vec<u8>, behind: BTreeMap<u8, u16> }
fn ask_map(full: u16, some: u16, parts: [u8; 14]) -> Q { let p = parts; q(XKB, 8).h(0x100).h(full).h(some).b(&p[..8]).h(p[8] as u16).b(&p[9..13]).b(&[p[13], 0, 0, 0, 0, 0][..4]) }
fn map(r: &[u8]) -> Map {
    assert_eq!((r[0], r[1], u32at(r, 4) as usize * 4 + 32, r[10], r[11]), (1, 3, r.len(), 8, 255));
    let (kinds, syms, acts, does, own, mods, names) = ((r[14], r[15]), (r[17], r[20]), (r[21], r[24]), (r[25], r[26]), (r[28], r[29]), (r[31], r[32]), (r[34], r[35]));
    let mut at = 40;
    let mut take = |n: usize| { at += n; &r[at - n..at] };
    let mut m = Map { kinds: vec![], keys: BTreeMap::new(), held: BTreeMap::new(), named: vec![], behind: BTreeMap::new() };
    for _ in 0..kinds.1 {
        let k = take(8);
        let (by, plain, behind, levels, n) = (k[0], k[1], u16at(k, 2), k[4], k[5]);
        assert_eq!((by, k[6]), (plain | if behind & 4 != 0 { 0x80 } else { 0 }, 0));
        m.kinds.push((by, (0..n).map(|_| { let e = take(8); assert_eq!((e[0], e[1]), (1, e[3] | if u16at(e, 4) & 4 != 0 { 0x80 } else { 0 })); assert!(e[2] < levels && e[1] & !by == 0); (e[1], e[2]) }).collect(), levels));
    }
    let mut all = 0;
    for k in 0..syms.1 { let h = take(8); let n = u16at(h, 6); assert_eq!((h[4] as u16 * h[5] as u16, &h[1..4]), (n, &[0; 3][..])); all += n; let s = take(n as usize * 4).chunks(4).map(|s| u32at(s, 0)).collect(); m.keys.insert(syms.0 + k, (h[0], s)); }
    assert_eq!((all, u16at(r, 22), r[27], r[30]), (u16at(r, 18), 0, 0, 0));
    assert!(take((acts.1 as usize).div_ceil(4) * 4).iter().all(|b| *b == 0));
    let _ = (does, own);
    let named = u16at(r, 38).count_ones() as usize;
    m.named = take(named.div_ceil(4) * 4)[..named].to_vec();
    let n = r[33] as usize;
    for k in take((n * 2).div_ceil(4) * 4)[..n * 2].chunks(2) { assert!(k[0] >= mods.0 && k[0] - mods.0 < mods.1); m.held.insert(k[0], k[1]); }
    for k in take(r[36] as usize * 4).chunks(4) { assert!(k[0] >= names.0 && k[0] - names.0 < names.1); m.behind.insert(k[0], u16at(k, 2)); }
    assert_eq!(at, r.len());
    m
}
impl Map {
    /// The sign of a key with these shift keys held. Where a key doesn't go by Caps Lock, the library makes a capital itself.
    fn gives(&self, key: u8, mods: u8) -> Option<char> {
        let (kind, signs) = &self.keys[&key];
        let (by, to, levels) = &self.kinds[*kind as usize];
        assert!(signs.len() == *levels as usize || signs.is_empty());
        let c = *signs.get(to.iter().find(|t| t.0 == mods & by).map_or(0, |t| t.1) as usize)?;
        let c = char::from_u32(match c { 0x20..=0xFF | 0x20AC => c, 0x0100_0000.. => c & 0xFF_FFFF, 0xFFAA..=0xFFBF => c - 0xFF80, _ => return None })?;
        Some(if mods & 2 != 0 && by & 2 == 0 { let mut u = c.to_uppercase(); let b = u.next()?; if u.next().is_none() { b } else { '\u{1E9E}' } } else { c })
    }
}
/// A program that asks in the new way types what the kernel would, whatever is held, on all keyboards. One that asks in the old way finds the same signs.
#[test]
fn both_ways_say_the_same_of_every_key() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let mut seen = 0;
    for layout in 0..keys::NAMES.len() as u8 {
        s.input.layout = layout;
        let r = p.ask(&mut s, ask_map(0xFF, 0, [0; 14]));
        let m = map(&r);
        assert_eq!((m.keys.len(), m.named.as_slice()), (248, &[0, 8, 0x80][..]));
        // The first four kinds are known by their place.
        assert_eq!(m.kinds[..4].iter().map(|k| (k.0, k.2)).collect::<Vec<_>>(), [(0, 1), (1, 2), (3, 2), (1, 2)]);
        for scan in 1..=0x58u8 {
            for held in 0..8 {
                let (shift, caps, third) = (held & 1 != 0, held & 2 != 0, held & 4 != 0);
                if third && !keys::has_third(layout) { continue; }
                let (c, _) = keys::gives(layout, scan, keys::Held { shift, caps, third, ..Default::default() });
                // The number pad's signs have numbers of their own.
                if c < ' ' || c == '\x7f' { continue; }
                assert_eq!(m.gives(scan + 8, shift as u8 | (caps as u8) << 1 | (third as u8) << 7), Some(c), "{} key {scan:#x} shift {shift} caps {caps} third {third}: {:x?}", keys::NAMES[layout as usize], m.keys[&(scan + 8)]);
                seen += 1;
            }
        }
        // The old way: the same signs, and the same keys that shift. Only the key for the third level has another name.
        let (old, shifts) = table(&mut s, &mut p);
        for (k, (_, signs)) in &m.keys {
            let o = old[*k as usize];
            if o[0] == 0xFF7E { assert_eq!((*k, signs.as_slice()), (108, &[0xFE03][..])); continue; }
            for (i, sign) in o.iter().enumerate() { if *sign != 0 && !(i == 1 && o[1] == o[0]) { assert_eq!(signs.get(i), Some(sign), "{layout} {k} {o:x?} {signs:x?}"); } }
        }
        let flat: BTreeMap<u8, u8> = shifts.iter().enumerate().flat_map(|(b, k)| k.iter().map(move |k| (*k, 1 << b))).collect();
        assert_eq!(m.held, flat);
        assert_eq!(m.behind, flat.iter().filter(|k| *k.1 > 7).map(|(k, b)| (*k, if *b == 8 { 2 } else { 4 })).collect());
    }
    println!("{seen} signs");
    assert!(seen > 3000);
}
/// A program may ask for some parts, and for some keys.
#[test]
fn parts_of_the_keyboard() {
    let mut s = server();
    s.input.layout = 2;
    let p = P::new(&mut s);
    let only = |s: &mut S, some: u16, parts: [u8; 14]| map(&p.ask(s, ask_map(0, some, parts)));
    let m = only(&mut s, 2, [9, 9, 24, 2, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
    assert_eq!((m.kinds.len(), m.keys.keys().copied().collect::<Vec<_>>(), m.held.len(), m.named.len()), (0, vec![24, 25], 0, 0));
    let m = only(&mut s, 0x45, [2, 1, 0, 0, 0, 0, 0, 0, 2, 0, 0, 50, 13, 0]);
    assert_eq!((m.kinds.len(), m.keys.len(), m.held, m.named), (1, 0, BTreeMap::from([(50, 1), (62, 1)]), vec![8]));
    let mut no = |full, some, parts| p.error(&mut s, ask_map(full, some, parts));
    // More keys or kinds than there are, a part that is no part, and one both whole and not.
    assert_eq!([no(0, 2, [0, 0, 7, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]), no(0, 2, [0, 0, 200, 57, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]), no(0, 1, [9, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]), no(0x100, 0, [0; 14]), no(2, 2, [0; 14])], [2, 2, 2, 2, 8]);
    assert_eq!(no(0, 2, [0, 0, 200, 56, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]), 0);
}
/// Names, lamps, how it repeats, what is held: the rest of what libraries ask first.
#[test]
fn what_else_there_is_to_know_of_the_keyboard() {
    let mut s = server();
    s.input.layout = 2;
    let mut p = P::new(&mut s);
    let name = |s: &mut S, a: u32| { let r = p.ask(s, q(17, 0).w(a)); String::from_utf8(r[32..32 + u16at(&r, 8) as usize].to_vec()).unwrap() };
    assert_eq!(p.ask(&mut s, q(98, 0).h(9).h(0).b(b"XKEYBOARD"))[8..12], [1, XKB, 85, 137]);
    // Version 1 there is, version 2 there isn't.
    assert_eq!([1, 2].map(|v| p.ask(&mut s, q(XKB, 0).h(v).h(0))[1]), [1, 0]);
    let r = p.ask(&mut s, q(XKB, 17).h(0x100).h(0).w(!0));
    // All fourteen kinds of name but those of what there is none of.
    let which = u32at(&r, 8);
    assert_eq!((which, r[12], r[13], r[14], r[15], u16at(&r, 16), r[18], r[19], u32at(&r, 20)), (0x3FFF, 8, 255, 9, 1, 7, 8, 248, 1));
    assert_eq!(r.len(), 32 + u32at(&r, 4) as usize * 4);
    let levels: usize = u16at(&r, 26) as usize;
    let atoms = |from: usize, n: usize| (0..n).map(|i| u32at(&r, from + i * 4)).collect::<Vec<_>>();
    let first: Vec<_> = atoms(32, 15).into_iter().map(|a| name(&mut s, a)).collect();
    assert_eq!((&first[0][..], &first[2][..], &first[6..10]), ("evdev", "German", &["ONE_LEVEL", "TWO_LEVEL", "ALPHABETIC", "KEYPAD"].map(String::from)[..]));
    let counts = &r[32 + 60..32 + 60 + 9];
    assert_eq!(counts.iter().map(|n| *n as usize).sum::<usize>(), levels);
    let rest = 32 + 60 + 12 + levels * 4;
    let last: Vec<_> = atoms(rest, 5).into_iter().map(|a| name(&mut s, a)).collect();
    assert_eq!(last, ["Caps Lock", "NumLock", "Alt", "LevelThree", "German"]);
    let of = |key: usize| std::str::from_utf8(&r[rest + 20 + (key - 8) * 4..][..4]).unwrap().trim_end_matches('\0');
    assert_eq!([9, 24, 36, 38, 65, 66, 94, 108, 111, 118, 135].map(of), ["ESC", "AD01", "RTRN", "AC01", "SPCE", "CAPS", "LSGT", "RALT", "UP", "INS", "COMP"]);
    assert_eq!(rest + 20 + 248 * 4, r.len());
    // Repeating after 500 ms, every 33. One group. A lamp for Caps Lock. A held key comes as presses only.
    let c = p.ask(&mut s, q(XKB, 6).h(0x100).h(0));
    assert_eq!((c.len(), c[9], u16at(&c, 20), u16at(&c, 22)), (92, 1, 500, 33));
    let lamps = p.ask(&mut s, q(XKB, 13).h(0x100).h(0).w(3));
    assert_eq!((lamps.len(), u32at(&lamps, 8), lamps[16], lamps[36]), (56, 3, 2, 2));
    assert_eq!(p.ask(&mut s, q(XKB, 21).h(0x100).h(0).ws(&[1, 1, 0, 0, 0]))[8..16], [1, 0, 0, 0, 1, 0, 0, 0]);
    assert_eq!(p.ask(&mut s, q(XKB, 10).h(0x100).h(0x100).h(0).h(0)).len(), 48);
    assert_eq!(p.ask(&mut s, q(XKB, 24).h(0x100).h(0).b(&[0; 4]).h(0).h(0))[1], 3);
    // Another keyboard there isn't, and this one can't be changed.
    assert_eq!([2, 0, 0x200].map(|d| p.error(&mut s, q(XKB, 4).h(d).h(0))), [137; 3]);
    // 23 has room for a no in its answer: nothing found, nothing loaded.
    let no = p.ask(&mut s, q(XKB, 23).h(0x100).h(0).h(0).b(&[1, 0]).ws(&[0; 2]));
    assert_eq!((no.len(), no[1], &no[8..12], u32at(&no, 12)), (32, 3, &[8, 255, 0, 0][..], 0));
    assert_eq!([9, 11, 14, 16, 18, 20].map(|n| p.error(&mut s, q(XKB, n).h(0x100).h(0).ws(&[0; 24]))), [10; 6]);
    // What the core's requests take without doing it ends nobody here either: most programs end at any error.
    assert_eq!([5, 7].map(|n| p.error(&mut s, q(XKB, n).h(0x100).h(0).ws(&[0; 24]))), [0; 2]);
    assert_eq!([22, 25, 101].map(|n| p.error(&mut s, q(XKB, n).h(0x100).h(0).ws(&[0; 24]))), [1; 3]);
    // The lamp by its name, and one that isn't there.
    let lamp = |s: &mut S, name: u32| { let r = p.ask(s, q(XKB, 15).h(0x100).h(0).h(0).h(0).w(name)); assert_eq!((r.len(), u32at(&r, 8)), (32, name)); (r[12], r[14], r[20], r[28]) };
    let caps = u32at(&p.ask(&mut s, q(16, 0).h(9).h(0).b(b"Caps Lock")), 8);
    assert_eq!([caps, 1].map(|n| lamp(&mut s, n)), [(1, 1, 2, 1), (0, 0, 0, 0)]);
    assert_eq!([p.error(&mut s, q(XKB, 3).h(0x100).h(0).ws(&[0; 5])), p.error(&mut s, q(XKB, 99)), p.error(&mut s, q(XKB, 8).h(0x100))], [0, 1, 16]);
    p.next += 1;
}
/// The shift keys as events: to whoever asked, only with the keyboard, after the key that did it, and nobody learns of another's.
#[test]
fn shift_keys_are_told_to_the_one_with_the_keyboard() {
    let mut s = server();
    s.input.layout = 2;
    let (mut p, mut o) = (P::new(&mut s), P::new(&mut s));
    let state = |mask: u16| q(XKB, 1).h(0x100).h(4).h(0).h(0).h(0).h(0).h(mask).h(mask);
    p.fine(&mut s, state(0x3FFF));
    o.fine(&mut s, state(0x3FFF));
    let w = shown(&mut s, &mut p, KEYS);
    let short = |e: &Vec<u8>| if e[0] & 127 == 85 { (e[0], e[1], e[9], e[10], e[12], e[28], e[29]) } else { (e[0], e[1], u16at(e, 28) as u8, 0, 0, 0, 0) };
    let mut key = |s: &mut S, kind: u32, scan: u32, mods: u32| { happens(s, 1, kind, &[scan, 0, mods, 2]); p.hear(s).iter().map(short).collect::<Vec<_>>() };
    // Shift down: its own event, then the news, with the key and that it went down. Then a key, without news.
    assert_eq!(key(&mut s, 1, 42, 1), [(2, 50, 0, 0, 0, 0, 0), (85, 2, 1, 1, 0, 50, 2)]);
    assert_eq!(key(&mut s, 1, 30, 1), [(2, 38, 1, 0, 0, 0, 0)]);
    assert_eq!(key(&mut s, 6, 42, 0), [(3, 50, 1, 0, 0, 0, 0), (85, 2, 0, 0, 0, 50, 3)]);
    // Caps Lock is locked and not held, and right Alt is the fifth.
    assert_eq!(key(&mut s, 1, 58, 16)[1], (85, 2, 2, 0, 2, 66, 2));
    assert_eq!(key(&mut s, 6, 58, 16).len(), 1);
    assert_eq!(key(&mut s, 1, 0xB8, 24)[1], (85, 2, 0x82, 0x80, 2, 108, 2));
    // Nothing of all that was for the other one, nor does it learn by asking.
    assert!(o.hear(&mut s).is_empty());
    assert_eq!(o.ask(&mut s, q(XKB, 4).h(0x100).h(0))[8..12], [0; 4]);
    let caps = u32at(&o.ask(&mut s, q(16, 0).h(9).h(0).b(b"Caps Lock")), 8);
    let lamp = |s: &mut S, p: &P| (u32at(&p.ask(s, q(XKB, 12).h(0x100).h(0)), 8), p.ask(s, q(XKB, 15).h(0x100).h(0).h(0).h(0).w(caps))[13]);
    assert_eq!((lamp(&mut s, &p), lamp(&mut s, &o)), ((1, 1), (0, 0)));
    // It gets the keyboard, and hears what is down before its first key.
    let v = o.window(&mut s, ROOT, [0, 0, 50, 50], EVENTS, &[KEYS]);
    o.map(&mut s, v);
    let e = o.hear(&mut s);
    assert_eq!(e.iter().filter(|e| e[0] == 85).map(short).collect::<Vec<_>>(), [(85, 2, 0x82, 0x80, 2, 0, 0)]);
    assert_eq!(o.ask(&mut s, q(XKB, 4).h(0x100).h(0))[8..12], [0x82, 0x80, 0, 2]);
    // Both are let go there. The first one hears that when it has the keyboard again.
    p.hear(&mut s);
    happens(&mut s, 2, 6, &[0xB8, 0, 0, 2]);
    assert!(p.hear(&mut s).is_empty());
    happens(&mut s, 1, 1, &[30, 0, 0, 2]);
    let e: Vec<_> = p.hear(&mut s).iter().map(short).collect();
    assert_eq!(e, [(85, 2, 0, 0, 0, 0, 0), (2, 38, 0, 0, 0, 0, 0)]);
    let _ = w;
    // Who asked for a part of it only hears of that part, and who takes it back hears nothing.
    p.fine(&mut s, q(XKB, 1).h(0x100).h(4).h(0).h(0).h(0).h(0).h(0x3FFF).h(8));
    let mut n = |scan: u32, mods: u32| { happens(&mut s, 1, 1, &[scan, 0, mods, 2]); p.hear(&mut s).len() };
    assert_eq!([n(42, 1), n(58, 17)], [1, 2]);
    p.fine(&mut s, q(XKB, 1).h(0x100).h(4).h(4).h(0).h(0).h(0));
    happens(&mut s, 1, 6, &[58, 0, 0, 2]);
    assert_eq!(p.hear(&mut s).len(), 1);
}
/// Buttons too are told as the older question tells them: not those that are pressed in another program's window.
#[test]
fn a_button_elsewhere_is_not_told_with_the_shift_keys() {
    let mut s = server();
    let (mut p, mut o) = (P::new(&mut s), P::new(&mut s));
    let v = o.window(&mut s, ROOT, [0, 0, 50, 50], EVENTS, &[KEYS]);
    o.map(&mut s, v);
    shown(&mut s, &mut p, KEYS | CLICKS);
    let buttons = |s: &mut S, p: &P| { let (new, old) = (p.ask(s, q(XKB, 4).h(0x100).h(0)), p.ask(s, q(38, 0).w(ROOT))); (u16at(&new, 24) >> 8, u16at(&old, 24) >> 8) };
    happens(&mut s, 2, 3, &[5, 5, 0]);
    assert_eq!((buttons(&mut s, &p), buttons(&mut s, &o)), ((1, 1), (0, 0)));
    // Nor with a shift key's event: only the one that has the button hears of it.
    p.fine(&mut s, q(XKB, 1).h(0x100).h(4).h(0).h(4).h(0).h(0));
    p.hear(&mut s);
    happens(&mut s, 2, 1, &[42, 0, 1, 2]);
    assert_eq!(p.hear(&mut s).iter().filter(|e| e[0] == 85).map(|e| u16at(e, 24)).collect::<Vec<_>>(), [0x100]);
}
/// A name that the server gives in an answer is its own from then on, also when a program had made it first: it goes with nobody.
#[test]
fn names_in_answers_stay() {
    let mut s = server();
    let (a, b) = (P::new(&mut s), P::new(&mut s));
    let all: [&[u8]; 5] = [b"AXIOM", b"evdev", b"LevelThree", b"Caps Lock", b"US"];
    let make = |s: &mut S, p: &P, n: &[u8]| u32at(&p.ask(s, q(16, 0).h(n.len() as u16).h(0).b(n)), 8);
    let made = all.map(|n| make(&mut s, &a, n));
    b.ask(&mut s, q(RANDR, 42).w(ROOT).w(1));
    b.ask(&mut s, q(XKB, 17).h(0x100).h(0).w(0x3FFF));
    s.gone(a.who);
    let c = P::new(&mut s);
    for i in 0..40 { make(&mut s, &c, format!("evil{i}").as_bytes()); }
    for (n, id) in all.iter().zip(made) { let r = b.ask(&mut s, q(17, 0).w(id)); assert_eq!((r[0], &r[32..32 + n.len()]), (1, *n)); }
}
/// Another keyboard: told to those that asked, before the first key of it. What comes behind the masks is as wide as the kind has details.
#[test]
fn a_new_keyboard_in_the_new_way() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let w = shown(&mut s, &mut p, KEYS);
    // As GTK, Qt and winit ask: new keyboard, map and state, and as many others with them as there are.
    p.fine(&mut s, q(XKB, 1).h(0x100).h(0xFFF).h(0).h(0).h(0x87).h(0x87).h(1).h(1).h(0x3FFF).h(0x3FFF).ws(&[0; 6]).h(0).h(0).b(&[0; 6]).h(0).h(0).h(0).h(0));
    happens(&mut s, 1, 1, &[0x15, 0, 0, 2]);
    let e = p.hear(&mut s);
    assert_eq!(e.iter().map(|e| (e[0], e[1])).collect::<Vec<_>>(), [(85, 0), (85, 1), (34, 0), (34, 0), (2, 29)]);
    assert_eq!((&e[0][8..14], u16at(&e[0], 16)), (&[3, 3, 8, 255, 8, 255][..], 1));
    assert_eq!((e[1][8], u16at(&e[1], 10), e[1][12], e[1][13]), (3, 0x87, 8, 255));
    // Also whoever only asked about one part of the map: signs, or what the shift keys are.
    assert_eq!(e[1][14..].iter().copied().take(16).collect::<Vec<_>>(), [0, 9, 8, 248, 0, 0, 0, 0, 0, 0, 8, 248, 8, 248, 0, 0]);
    for (part, layout) in [(1, 3), (2, 2), (4, 3), (0x80, 2)] {
        p.fine(&mut s, q(XKB, 1).h(0x100).h(2).h(0).h(0).h(0xFF).h(part));
        happens(&mut s, 1, 1, &[0x15, 0, 0, layout]);
        assert_eq!(p.hear(&mut s).iter().filter(|e| e[..2] == [85, 1]).count(), 1, "{part}");
    }
    p.fine(&mut s, q(XKB, 1).h(0x100).h(2).h(0).h(0).h(0xFF).h(0x87));
    // A kind that isn't one, one switched off that wasn't named, and masks that are cut off.
    assert_eq!([p.error(&mut s, q(XKB, 1).h(0x100).h(0x1000).h(0).h(0).h(0).h(0)), p.error(&mut s, q(XKB, 1).h(0x100).h(0).h(4).h(0).h(0).h(0)), p.error(&mut s, q(XKB, 1).h(0x100).h(4).h(0).h(0).h(0).h(0))], [8, 8, 16]);
    // Bells, lamps and what they do have details of four bytes, the last ones of one or two. One that ends within them is cut off too.
    assert_eq!([(5, 0), (6, 8)].map(|(n, zeros)| p.error(&mut s, q(XKB, 1).h(0x100).h(0xF38).h(0).h(0).h(0).h(0).ws(&[0; 6][..n]).b(&[0; 12][..zeros]))), [16, 16]);
    p.fine(&mut s, q(XKB, 1).h(0x100).h(0xF38).h(0).h(0).h(0).h(0).ws(&[0; 6]).b(&[0; 12]));
    // XInput's group is for those that don't know of all this.
    p.fine(&mut s, choose(w, 1, 0b1100));
    let mut told = |s: &mut S| { happens(s, 1, 1, &[0x10, 0, 8, 2]); let e = p.hear(s); let e = e.iter().find(|e| e[0] == 35).unwrap(); (u32at(e, 72), e[76..80].to_vec()) };
    assert_eq!(told(&mut s), (0x80, vec![1, 0, 0, 1]));
    s.feed(p.who, &q(XKB, 0).h(1).h(0).done());
    assert_eq!(told(&mut s), (0x80, vec![0; 4]));
}
/// One screen, one place where it goes out, one size: what is asked first, and that all parts name each other.
#[test]
fn there_is_one_screen() {
    let mut s = server();
    let p = P::new(&mut s);
    assert_eq!(p.ask(&mut s, q(98, 0).h(5).h(0).b(b"RANDR"))[8..12], [1, RANDR, 89, 140]);
    assert_eq!([(1, 5), (1, 6), (1, 2), (2, 0), (0, 9)].map(|(a, b)| { let r = p.ask(&mut s, q(RANDR, 0).ws(&[a, b])); (u32at(&r, 8), u32at(&r, 12)) }), [(1, 5), (1, 5), (1, 2), (1, 5), (0, 9)]);
    for n in [8, 25] {
        let r = p.ask(&mut s, q(RANDR, n).w(ROOT));
        assert_eq!((r.len(), [16, 18, 20, 22].map(|i| u16at(&r, i))), (32 + 4 + 4 + 32 + 8, [1, 1, 1, 8]));
        assert_eq!((u32at(&r, 40), u16at(&r, 44), u16at(&r, 46), &r[72..80]), (0x23, 1280, 800, &b"1280x800"[..]));
        // The rate comes from the clock and the size of a whole picture.
        assert_eq!(u32at(&r, 48) as f64 / (u16at(&r, 56) as f64 * u16at(&r, 64) as f64), 60.0);
        let (crtc, output) = (u32at(&r, 32), u32at(&r, 36));
        let o = p.ask(&mut s, q(RANDR, 9).ws(&[output, 0]));
        assert_eq!((u32at(&o, 12), u32at(&o, 16), u32at(&o, 20), [26, 28, 30, 32, 34].map(|i| u16at(&o, i)), u32at(&o, 36), u32at(&o, 40), &o[44..49]), (crtc, 339, 212, [1, 1, 1, 0, 5], crtc, 0x23, &b"AXIOM"[..]));
        let c = p.ask(&mut s, q(RANDR, 20).ws(&[crtc, 0]));
        assert_eq!(([12, 14, 16, 18].map(|i| u16at(&c, i)), u32at(&c, 20), u32at(&c, 32), u32at(&c, 36), c.len()), ([0, 0, 1280, 800], 0x23, output, output, 40));
    }
    assert_eq!(u32at(&p.ask(&mut s, q(RANDR, 31).w(ROOT)), 8), 0x22);
    let mut o = P::new(&mut s);
    let other = o.window(&mut s, ROOT, [0, 0, 9, 9], 0, &[]);
    assert_eq!([4, 5, 6, 8, 25, 31, 32, 42].map(|n| p.error(&mut s, q(RANDR, n).ws(&[other, 0]))), [3; 8]);
    let m = p.ask(&mut s, q(RANDR, 42).w(ROOT).b(&[1, 0, 0, 0]));
    assert_eq!((m.len(), u32at(&m, 12), u32at(&m, 16), m[36], u16at(&m, 38), u16at(&m, 44), u16at(&m, 46), u32at(&m, 48), u32at(&m, 56)), (60, 1, 1, 1, 1, 1280, 800, 339, 0x22));
    let info = p.ask(&mut s, q(RANDR, 5).w(ROOT));
    assert_eq!((info.len(), u16at(&info, 32), u16at(&info, 34), u16at(&info, 42)), (32 + 8 + 4, 1280, 800, 60));
    assert_eq!((p.ask(&mut s, q(RANDR, 27).w(0x21)).len(), p.ask(&mut s, q(RANDR, 28).w(0x21)).len(), p.ask(&mut s, q(RANDR, 6).w(ROOT))[8..16].to_vec()), (96, 36, vec![0, 5, 32, 3, 0, 5, 32, 3]));
    p.fine(&mut s, q(RANDR, 4).w(ROOT).h(7).h(0));
    // What there isn't, what can't be changed, what doesn't exist, and too little.
    assert_eq!([p.error(&mut s, q(RANDR, 9).ws(&[1, 0])), p.error(&mut s, q(RANDR, 20).ws(&[1, 0])), p.error(&mut s, q(RANDR, 25).w(5)), p.error(&mut s, q(RANDR, 25))], [140, 141, 3, 16]);
    assert_eq!([7, 12, 13, 14, 16, 17, 18, 19, 26, 43, 44].map(|n| p.error(&mut s, q(RANDR, n).ws(&[ROOT, 0, 0, 0, 0, 0, 0]))), [10; 11]);
    assert_eq!([1, 3, 33, 45, 46].map(|n| p.error(&mut s, q(RANDR, n).w(ROOT))), [1; 5]);
    // Some have room for a no in their answer. Two are taken and do nothing: how bright the colours are, and which screen is the first.
    assert_eq!([2, 21, 29].map(|n| { let r = p.ask(&mut s, q(RANDR, n).ws(&[ROOT, 0, 0, 0, 0, 0, 0])); (r[1], r.len()) }), [(3, 32); 3]);
    assert_eq!([24, 30].map(|n| p.error(&mut s, q(RANDR, n).ws(&[0x21, 0]))), [0; 2]);
}
/// What Vulkan's library asks before it draws. It hears of its window's size, and nobody of another's.
#[test]
fn present_tells_a_windows_size() {
    let mut s = server();
    let (mut p, mut o) = (P::new(&mut s), P::new(&mut s));
    assert_eq!(p.ask(&mut s, q(98, 0).h(7).h(0).b(b"Present"))[8..12], [1, PRESENT, 0, 0]);
    assert_eq!([(1, 4), (1, 0), (0, 7)].map(|(a, b)| { let r = p.ask(&mut s, q(PRESENT, 0).ws(&[a, b])); (u32at(&r, 8), u32at(&r, 12)) }), [(1, 0), (1, 0), (0, 7)]);
    let w = shown(&mut s, &mut p, 0);
    assert_eq!(p.ask(&mut s, q(PRESENT, 4).w(w))[8..12], [0; 4]);
    let id = p.id();
    p.fine(&mut s, q(PRESENT, 3).ws(&[id, w, 7]));
    let size = |p: &P, s: &mut S, n: u32| { p.say(s, q(12, 0).w(w).h(12).h(0).ws(&[n, 90])); p.hear(s) };
    let e = size(&p, &mut s, 120);
    assert_eq!((e.len(), e[0].len(), e[0][0], e[0][1], u16at(&e[0], 8), u32at(&e[0], 12), u32at(&e[0], 16), u16at(&e[0], 24), u16at(&e[0], 26), u16at(&e[0], 32), u16at(&e[0], 34)), (1, 40, 35, PRESENT, 0, id, w, 120, 90, 120, 90));
    // Two windows, each with its own number and place.
    let (b, two) = (p.window(&mut s, w, [7, 8, 20, 20], 0, &[]), p.id());
    p.fine(&mut s, q(PRESENT, 3).ws(&[two, b, 1]));
    p.say(&mut s, q(12, 0).w(b).h(15).h(0).ws(&[11, 13, 21, 22]));
    let e = p.hear(&mut s);
    assert_eq!(e.iter().map(|e| (u32at(e, 12), u32at(e, 16), [20, 22, 24, 26].map(|i| u16at(e, i)))).collect::<Vec<_>>(), [(two, b, [11, 13, 21, 22])]);
    p.fine(&mut s, q(PRESENT, 3).ws(&[two, b, 0]));
    // The same number for another window, somebody else's window, news there is none of, and pictures shown this way.
    let v = p.window(&mut s, ROOT, [0, 0, 9, 9], 0, &[]);
    let other = o.id();
    assert_eq!([p.error(&mut s, q(PRESENT, 3).ws(&[id, v, 1])), o.error(&mut s, q(PRESENT, 3).ws(&[other, w, 1])), p.error(&mut s, q(PRESENT, 3).ws(&[id, w, 16])), p.error(&mut s, q(PRESENT, 1).ws(&[0; 17])), p.error(&mut s, q(PRESENT, 3).w(id))], [8, 3, 2, 1, 16]);
    p.fine(&mut s, q(PRESENT, 3).ws(&[id, w, 0]));
    assert!(size(&p, &mut s, 130).is_empty());
    // So many and no more. What was asked about a window goes with it.
    let ids: Vec<u32> = (0..65).map(|_| p.id()).collect();
    assert_eq!(ids.iter().map(|i| p.error(&mut s, q(PRESENT, 3).ws(&[*i, v, 1]))).filter(|e| *e != 0).collect::<Vec<_>>(), [11]);
    p.fine(&mut s, q(4, 0).w(v));
    assert!(s.client(p.who).unwrap().shows.is_empty());
}
/// Whatever is asked of the three, and however much is missing: an answer of the length it says, an error, or nothing.
#[test]
fn nonsense_about_keyboard_and_screen_does_no_harm() {
    let mut s = server();
    let mut p = P::new(&mut s);
    let w = shown(&mut s, &mut p, KEYS);
    let mut d = Dice(0x0BAD_CAFE_1234_5678);
    let mut kinds = [0usize; 3];
    for i in 0..60_000 {
        let (op, most) = [(XKB, 26), (RANDR, 47), (PRESENT, 6)][d.n(0, 3) as usize];
        let mut r = q(op, d.n(0, most) as u8);
        if op == XKB && d.n(0, 4) != 0 { r = r.h(0x100).h(if d.n(0, 2) == 0 { d.n(0, 0x100) } else { d.n(0, 0x10000) } as u16); }
        for _ in 0..d.n(0, 12) { r = match d.n(0, 6) { 0 => r.w(w), 1 => r.w(ROOT), 2 => r.w(d.n(0x20, 0x25) as u32), 3 => r.w(d.n(0, 0x4000) as u32), 4 => r.w(!0), _ => r.b(&[d.n(0, 256) as u8, d.n(0, 256) as u8, d.n(0, 256) as u8, d.n(0, 256) as u8]) }; }
        assert!(s.feed(p.who, &r.done()));
        for a in p.hear(&mut s) { kinds[match a[0] { 0 => 0, 1 => 1, _ => 2 }] += 1; assert!(a.len() < 8000); }
        if i % 50 == 0 { s.input.layout = d.n(0, 256) as u8; happens(&mut s, 1, [1, 6][d.n(0, 2) as usize], &[[42, 58, 30, 0xB8][d.n(0, 4) as usize], 0, d.n(0, 32) as u32, d.n(0, 12) as u32]); }
    }
    println!("{kinds:?}");
    assert!(kinds.iter().all(|k| *k > 500), "{kinds:?}");
}
/// The libraries of X11 itself read the keyboard and the screen. A keymap that they take as a whole, for every layout.
#[test]
fn real_programs_read_the_keyboard() {
    let mut s = server();
    let missing = |n: &str| { assert!(std::env::var_os("AXIOM_NO_SKIP").is_none(), "{n} is missing"); println!("SKIPPED: {n} is missing"); };
    let mut all = std::collections::HashSet::new();
    for (layout, sign) in ["key <AD06> {         [               y,", "key <AE03> {         [               3,        sterling", "key <AD06> {         [               z,", "key <AD01> {         [               a,", "ntilde", "ccedilla", "egrave", "aring", "oslash", "oslash"].iter().enumerate() {
        s.input.layout = layout as u8;
        let Some((said, bad)) = stranger(&mut s, "xkbcomp", &["-xkb", "SCREEN", "-"]) else { return missing("xkbcomp") };
        assert!(said.contains(sign) && said.contains("modifier_map Mod1 { <LALT>") && said.contains("key <RTRN> {         [          Return ] };") && !bad.contains("Error"), "{layout}\n{bad}\n{said}");
        assert_eq!(said.contains("ISO_Level3_Shift"), layout > 0);
        all.insert(said);
    }
    assert_eq!(all.len(), 10);
    // One that would load another keyboard is told that it didn't work, and ends by itself.
    if let Some((_, bad)) = stranger(&mut s, "setxkbmap", &["us"]) { assert!(bad.contains("Error loading new keyboard description"), "{bad}"); } else { println!("SKIPPED: setxkbmap is missing"); }
    // Not everywhere, and what it reads is looked at above.
    if let Some((said, _)) = stranger(&mut s, "xrandr", &[]) { assert!(said.contains("AXIOM connected primary 1280x800+0+0 339mm x 212mm\n   1280x800      60.00*+"), "{said}"); } else { println!("SKIPPED: xrandr is missing"); }
    println!("{:?}", s.log);
}
