//! Internet sockets on one computer, in every way that programs use them. Nothing in it knows about AXIOM.
//! A test runs it on this computer too and compares, so it prints facts, and none that depend on time, on
//! which port the system chose, or on how much a queue holds.
use std::{io::{Read, Write}, net::{TcpListener, TcpStream, UdpSocket}, os::fd::AsRawFd, sync::atomic::{AtomicU32, Ordering::SeqCst}, thread, time::{Duration, Instant}};

unsafe extern "C" { fn syscall(n: i64, ...) -> i64; fn signal(n: i32, h: usize) -> usize; fn __errno_location() -> *mut i32; }
/// The answer, or the error's number below 0.
macro_rules! call { ($n:expr $(, $a:expr)*) => {{ let r = unsafe { syscall($n $(, $a as u64)*) }; if r < 0 { -unsafe { *__errno_location() } as i64 } else { r } }} }

const STREAM: u64 = 1;
const DATAGRAM: u64 = 2;
const LATER: u64 = 0o4000;
const QUIET: u64 = 0x4000;
const HERE: [u8; 4] = [127, 0, 0, 1];
static PIPES: AtomicU32 = AtomicU32::new(0);
extern "C" fn broken(_: i32) { PIPES.fetch_add(1, SeqCst); }

type Place = ([u8; 4], u16);
fn address(p: Place) -> [u8; 16] { let mut a = [0; 16]; a[0] = 2; a[2..4].copy_from_slice(&p.1.to_be_bytes()); a[4..8].copy_from_slice(&p.0); a }
fn place(a: &[u8; 16]) -> Place { ([a[4], a[5], a[6], a[7]], u16::from_be_bytes([a[2], a[3]])) }
fn socket(kind: u64) -> i64 { call!(41, 2, kind, 0) }
fn bind(s: i64, p: Place) -> i64 { call!(49, s, address(p).as_ptr(), 16) }
fn listen(s: i64, n: i64) -> i64 { call!(50, s, n) }
fn connect(s: i64, p: Place) -> i64 { call!(42, s, address(p).as_ptr(), 16) }
fn accept(s: i64) -> i64 { call!(43, s, 0, 0) }
fn close(s: i64) { call!(3, s); }
fn shut(s: i64, how: u64) -> i64 { call!(48, s, how) }
fn send(s: i64, b: &str) -> i64 { call!(44, s, b.as_ptr(), b.len(), QUIET, 0, 0) }
fn send_to(s: i64, b: &[u8], p: Place) -> i64 { call!(44, s, b.as_ptr(), b.len(), QUIET, address(p).as_ptr(), 16) }
fn recv(s: i64, n: usize, flags: u64) -> String { let mut b = vec![0u8; n]; let r = call!(45, s, b.as_mut_ptr(), n, flags, 0, 0); if r < 0 { format!("error {}", -r) } else { format!("{r} {:?}", String::from_utf8_lossy(&b[..(r as usize).min(n)])) } }
fn name(s: i64, other: bool) -> Result<Place, i64> { let (mut a, mut n) = ([0u8; 16], 16u32); let r = call!(if other { 52 } else { 51 }, s, a.as_mut_ptr(), &raw mut n); if r < 0 { Err(r) } else { assert_eq!((n, a[0]), (16, 2)); Ok(place(&a)) } }
/// A place without its port, which nobody can foresee: only whether there is one.
fn shown(p: Result<Place, i64>) -> String { match p { Ok((a, p)) => format!("{a:?} {}", if p == 0 { "no port" } else { "a port" }), Err(e) => format!("error {}", -e) } }
fn port(s: i64) -> u16 { name(s, false).unwrap().1 }
fn later(s: i64) { call!(72, s, 4, 2 | LATER); }
fn poll(s: i64) -> String { let mut p = [s as u32, 0x2017]; call!(7, p.as_mut_ptr(), 1, 0); format!("{:x}", p[1] >> 16) }
/// The same once something is as expected, which may take a moment.
fn poll_until(s: i64, want: u32) -> String { for _ in 0..2000 { if u32::from_str_radix(&poll(s), 16).unwrap() & want == want { break; } thread::sleep(Duration::from_millis(1)); } poll(s) }
fn set(s: i64, level: u64, what: u64, v: u32) -> i64 { call!(54, s, level, what, &raw const v, 4) }
fn option(s: i64, level: u64, what: u64) -> i64 { let (mut v, mut n) = (0u32, 4u32); let r = call!(55, s, level, what, &raw mut v, &raw mut n); if r < 0 { r } else { v as i64 } }
fn linger(s: i64) { let v = [1u32, 0]; call!(54, s, 1, 13, v.as_ptr(), 8); }
fn soon() { thread::sleep(Duration::from_millis(40)); }
fn server(backlog: i64) -> (i64, Place) { let s = socket(STREAM); assert_eq!((bind(s, (HERE, 0)), listen(s, backlog)), (0, 0)); (s, (HERE, port(s))) }
fn pair() -> (i64, i64) { let (l, p) = server(4); let c = socket(STREAM); assert_eq!(connect(c, p), 0); let a = accept(l); close(l); (c, a) }
/// A port of this computer where nobody listens. The socket keeps others away from it.
fn nobody() -> (i64, Place) { let s = socket(STREAM); bind(s, (HERE, 0)); (s, (HERE, port(s))) }

fn beginning() {
    let s = socket(STREAM);
    println!("new: {} {} {} {} {}", poll(s), send(s, "x"), recv(s, 1, 0), shown(name(s, false)), shown(name(s, true)));
    println!("shut before it begins: {}, a new one for messages: {}", shut(s, 1), poll(socket(DATAGRAM)));
    let kinds = [(2, 1, 17), (2, 2, 6), (2, 3, 1), (2, 5, 0), (2, 1, 6), (2, 2, 17), (99, 1, 0)].map(|(f, k, p)| { let r = call!(41, f, k, p); if r > 0 { close(r); 0 } else { r } });
    println!("kinds: {kinds:?}, two at once: {}", call!(53, 2, 1, 0, [0u32; 2].as_mut_ptr()));
    let (_keep, dead) = nobody();
    println!("nobody listens: {}", connect(socket(STREAM), dead));
    let s = socket(STREAM);
    later(s);
    println!("later: {}, then {}", connect(s, dead), poll_until(s, 8));
    println!("the error, once: {} {}, again: {}", option(s, 1, 4), option(s, 1, 4), connect(s, dead));
    let own = [([0; 4], 0), (HERE, 0)].map(|a| { let s = socket(STREAM); bind(s, a); let p = port(s); connect(s, dead); port(s) == p });
    println!("its own port after a failure: {own:?}");
    let s = socket(DATAGRAM);
    bind(s, (HERE, 0));
    println!("messages, shut: {}, and nobody waits any more: {}", shut(s, 2), recv(s, 1, 0));
    println!("listening: {}, accept: {}, without a name: {}", poll(_keep), accept(_keep), { let s = socket(STREAM); let r = listen(s, 1); format!("{r} {}", shown(name(s, false))) });
    println!("addresses: {:?}", [[8, 8, 8, 8], [127, 0, 0, 5], [0, 0, 0, 0], [255, 255, 255, 255]].map(|a| bind(socket(STREAM), (a, 0))));
    let a = address((HERE, 0));
    println!("short: {}, wrong family: {}, nowhere: {}", call!(49, s, a.as_ptr(), 8), { let mut b = a; b[0] = 1; call!(49, socket(STREAM), b.as_ptr(), 16) }, connect(socket(STREAM), ([255; 4], 9)));
    let s = socket(STREAM);
    println!("twice: {} {}", bind(s, (HERE, 0)), bind(s, (HERE, 0)));
}
fn connecting() {
    // Whoever dials a port where nobody is must not be given that very port as its own. By chance alone, 6 of these would be.
    let (gone, p) = nobody();
    close(gone);
    println!("dialled {} times without waiting, and answered otherwise: {}", 100_000, (0..100_000).filter(|_| { let s = socket(STREAM | LATER); let r = connect(s, p); close(s); r != -115 }).count());
    let (l, p) = server(8);
    println!("the same place: {}, everywhere: {}, elsewhere: {}", bind(socket(STREAM), p), bind(socket(STREAM), ([0; 4], p.1)), bind(socket(STREAM), ([127, 0, 0, 9], p.1)));
    println!("the same port for messages: {}", bind(socket(DATAGRAM), p));
    let c = socket(STREAM);
    later(c);
    println!("later: {}, then {}, asked again: {} {}, no error: {}", connect(c, p), poll_until(c, 4), connect(c, p), connect(c, p), option(c, 1, 4));
    println!("someone waits: {}", poll_until(l, 1));
    let (mut from, mut n) = ([0u8; 16], 16u32);
    let a = call!(288, l, from.as_mut_ptr(), &raw mut n, LATER);
    println!("accepted: {} {} {} {}", n, Ok(place(&from)) == name(c, false), name(a, true) == name(c, false), name(a, false) == Ok(p) && name(c, true) == Ok(p));
    println!("nothing yet: {} {}, later is passed on: {}", poll(a), recv(a, 9, 0), call!(72, a, 3) as u64 & LATER != 0);
    println!("sent: {} {}, looked at: {}, read: {} {}", send(c, "hello "), send(c, "world"), { poll_until(a, 1); soon(); recv(a, 20, 2) }, recv(a, 5, 0), recv(a, 20, 0));
    let mut waiting = 0u32;
    send(c, "1234567");
    soon();
    call!(16, a, 0x541B, &raw mut waiting);
    println!("bytes that wait: {waiting}, thrown away: {}", { let r = call!(45, a, 0, 0, 0, 0, 0); r });
    println!("read: {}", recv(a, 20, 0));
    let r = std::sync::Arc::new(AtomicU32::new(0));
    let (t, r2) = (thread::spawn(move || { let mut b = [0u8; 10]; r2_wait(a, &mut b) }), r.clone());
    soon();
    r2.store(1, SeqCst);
    send(c, "01234");
    soon();
    send(c, "56789");
    println!("all of it: {}", t.join().unwrap());
    let o = socket(STREAM);
    println!("to no address: {} {:?}", connect(o, ([0; 4], p.1)), name(o, true).map(|p| p.0));
    let s = ["one", "two"].map(|t| (t.as_ptr() as u64, t.len() as u64));
    println!("in pieces: {}, a name is ignored: {}", call!(20, c, s.as_ptr(), 2), send_to(c, b"!", ([9; 4], 9)));
    soon();
    println!("together: {}", recv(a, 20, 0));
    println!("kind of file: {}, place: {}, by number: {}", { let mut st = [0u64; 18]; call!(5, a, st.as_mut_ptr()); (st[3] & 0o170000) == 0o140000 }, call!(8, a, 0, 0), call!(17, a, from.as_mut_ptr(), 4, 0));
}
fn r2_wait(a: i64, b: &mut [u8]) -> String { call!(72, a, 4, 2); let r = call!(45, a, b.as_mut_ptr(), b.len(), 0x100, 0, 0); format!("{r} {:?}", String::from_utf8_lossy(b)) }

/// Connections that nobody answers, because too many wait already, and what ends the wait for one.
fn asking() {
    let (_l, p) = server(0);
    let _full = [0; 4].map(|_| { let s = socket(STREAM); later(s); connect(s, p); s });
    soon();
    let s = socket(STREAM);
    let t = thread::spawn(move || connect(s, p));
    soon();
    println!("shut while it asks: {}, the one who waits: {}, the error: {}", shut(s, 2), t.join().unwrap(), option(s, 1, 4));
    let s = socket(STREAM);
    later(s);
    println!("the same without waiting: {} {}, then {} error {}, again: {}", connect(s, p), shut(s, 0), poll(s), option(s, 1, 4), connect(s, p));
}
fn ending() {
    unsafe { signal(13, broken as *const () as usize); }
    let (c, a) = pair();
    close(a);
    println!("closed there: {} {} {}", poll_until(c, 0x2001), recv(c, 5, 0), send(c, "a"));
    println!("after sending: {}, again: {} {}", poll_until(c, 8), send(c, "a"), recv(c, 5, 0));
    println!("signals: {} {}", call!(1, c, "x".as_ptr(), 1), PIPES.load(SeqCst));
    let (c, a) = pair();
    send(c, "unread");
    poll_until(a, 1);
    close(a);
    println!("closed without reading: {} {} {}", poll_until(c, 8), recv(c, 5, 0), recv(c, 5, 0));
    let (c, a) = pair();
    send(a, "last");
    println!("half: {} {}", shut(a, 1), poll_until(c, 0x2001));
    println!("the rest is there: {} {}, and back: {} {}", recv(c, 9, 0), recv(c, 9, 0), send(c, "still"), { poll_until(a, 1); recv(a, 9, 0) });
    println!("no more from here: {} {}", send(a, "x"), poll(a));
    println!("both: {} {} {}", shut(c, 1), poll_until(a, 0x10), poll_until(c, 0x10));
    let (c, a) = pair();
    linger(a);
    close(a);
    println!("cut off: {} {} {}", poll_until(c, 8), recv(c, 5, 0), send(c, "x"));
    let (c, a) = pair();
    println!("deaf: {} {} {}, the other side doesn't know: {}", shut(c, 0), poll(c), recv(c, 5, 0), send(a, "x"));
    // Whoever waits hears about the end.
    let (c, a) = pair();
    let t = thread::spawn(move || recv(c, 5, 0));
    soon();
    let early = t.is_finished();
    close(a);
    println!("woken by the end: {early} {}", t.join().unwrap());
    let (l, p) = server(4);
    let c = socket(STREAM);
    connect(c, p);
    soon();
    close(l);
    println!("never accepted: {} {}", poll_until(c, 8), recv(c, 5, 0));
}
/// What binding to a place answers while someone listens there, while a connection of theirs is open, and after it ended.
fn again() {
    for (first, second) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
        let l = socket(STREAM);
        set(l, 1, 2, first);
        bind(l, (HERE, 0));
        listen(l, 1);
        let p = (HERE, port(l));
        let c = socket(STREAM);
        connect(c, p);
        let a = accept(l);
        let retry = || { let s = socket(STREAM); set(s, 1, 2, second); let r = (bind(s, p), listen(s, 1)); close(s); r };
        let mut seen = vec![retry()];
        close(l);
        seen.push(retry());
        close(a);
        soon();
        close(c);
        soon();
        seen.push(retry());
        println!("reuse {first} {second}: {seen:?}");
    }
    let (a, b, c) = (socket(DATAGRAM), socket(DATAGRAM), socket(DATAGRAM));
    (set(a, 1, 2, 1), set(b, 1, 2, 1));
    println!("for messages: {} {} {}", bind(a, (HERE, 0)), bind(b, (HERE, port(a))), bind(c, (HERE, port(a))));
}
fn messages() {
    let (a, b) = (socket(DATAGRAM), socket(DATAGRAM));
    println!("nowhere to: {}, no name yet: {}", send(a, "x"), shown(name(a, false)));
    bind(a, (HERE, 0));
    let to = (HERE, port(a));
    println!("sent: {} {} {}, now it has a name: {}", send_to(b, b"", to), send_to(b, b"hello", to), send_to(b, b"third", to), shown(name(b, false)));
    let mut waiting = 9u32;
    call!(16, a, 0x541B, &raw mut waiting);
    println!("empty: {} {waiting} {}, cut: {}, gone: {}", poll(a), recv(a, 9, 0), recv(a, 2, 0x20), recv(a, 9, 0));
    println!("too long: {}, longest: {}, to everybody: {}, to port 0: {}", send_to(b, &[7; 65508], to), send_to(b, &[7; 65507], to), send_to(b, b"x", ([255; 4], 9)), send_to(b, b"x", (HERE, 0)));
    let (mut buf, mut from, mut n) = (vec![0u8; 70000], [0u8; 16], 16u32);
    let r = call!(45, a, buf.as_mut_ptr(), buf.len(), 0, from.as_mut_ptr(), &raw mut n);
    println!("it came whole: {r} {} {n} {}", buf[..r as usize].iter().all(|b| *b == 7), place(&from).0 == HERE && place(&from).1 == port(b));
    println!("chosen: {} {} {:?}", connect(b, to), send(b, "hi"), name(b, true) == Ok(to));
    println!("came: {}, only from the chosen: {}", recv(a, 9, 0), { let o = socket(DATAGRAM); send_to(o, b"no", (HERE, port(b))); soon(); recv(b, 9, 0x40) });
    println!("to someone else: {}", send_to(b, b"x", (HERE, { let s = socket(DATAGRAM); bind(s, (HERE, 0)); port(s) })));
    println!("unchosen: {} {} {}", call!(42, b, [0u8; 16].as_ptr(), 16), send(b, "x"), shown(name(b, true)));
    let gone = { let s = socket(DATAGRAM); bind(s, (HERE, 0)); let p = (HERE, port(s)); close(s); p };
    println!("nobody there: {} {} {}", connect(b, gone), send(b, "x"), poll_until(b, 8));
    println!("heard about it: {} {}", send(b, "x"), { soon(); recv(b, 9, 0x40) });
    println!("shut: {} {}", { let s = socket(DATAGRAM); shut(s, 2) }, { connect(b, to); format!("{} {} {}", shut(b, 1), send(b, "x"), poll(b)) });
    // Port 0 is how the system's name lookup asks which address it would send from.
    let s = socket(DATAGRAM);
    println!("just asking: {} {}", connect(s, (HERE, 0)), shown(name(s, false)));
    println!("no address: {} {}", call!(42, s, [0u8; 16].as_ptr(), 16), name(s, false).unwrap().0 == [0; 4]);
    // Several in one call.
    let s = socket(DATAGRAM);
    connect(s, to);
    let parts = [("one".as_ptr() as u64, 3u64), ("three".as_ptr() as u64, 5)];
    let mut m = [[0u64; 8]; 2];
    for (m, p) in m.iter_mut().zip(&parts) { (m[2], m[3]) = (p as *const _ as u64, 1); }
    println!("two at once: {} {} {}, {} {}", call!(307, s, m.as_mut_ptr(), 2, QUIET), m[0][7] as u32, m[1][7] as u32, recv(a, 9, 0), recv(a, 9, 0));
    let mut room = [0u8; 16];
    let piece = (room.as_mut_ptr() as u64, 16u64);
    let mut who = [0u8; 40];
    let mut h = [who.as_mut_ptr() as u64, 40, &raw const piece as u64, 1, 0, 0, 0];
    send(s, "named");
    println!("with its name: {} {} {:?}", call!(47, a, h.as_mut_ptr(), 0), h[1] as u32, place(who[..16].try_into().unwrap()) == name(s, false).unwrap());
}
fn options() {
    let s = socket(STREAM);
    let list = [(6, 1), (6, 4), (6, 5), (6, 6), (6, 18), (0, 1), (0, 2), (0, 11), (1, 2), (1, 3), (1, 6), (1, 9), (1, 30), (1, 38), (1, 39), (1, 999), (6, 999), (0, 999)];
    println!("at first: {:?}", list.map(|(l, n)| option(s, l, n)));
    println!("set: {:?}", list.map(|(l, n)| set(s, l, n, 1)));
    println!("then: {:?}", list.map(|(l, n)| option(s, l, n)));
    println!("for messages: {} {} {}", option(socket(DATAGRAM), 6, 1), option(socket(DATAGRAM), 1, 38), set(s, 41, 26, 1));
    println!("too short: {} {}", call!(54, s, 6, 1, [1u8; 4].as_ptr(), 2), call!(54, s, 1, 13, [1u8; 8].as_ptr(), 4));
    let (c, _a) = pair();
    let t = [0u64, 60_000];
    call!(54, c, 1, 20, t.as_ptr(), 16);
    let from = Instant::now();
    println!("not for ever: {} {}", recv(c, 1, 0), (50..2000).contains(&from.elapsed().as_millis()));
}
/// How often edge-triggered epoll speaks up.
fn edges() {
    let (c, a) = pair();
    let e = call!(291, 0);
    let ev = [0x8000_2005u32, 7, 0];
    call!(233, e, 1, a, ev.as_ptr());
    let look = |ms: i64| { let mut out = [0u32; 3]; let n = call!(232, e, out.as_mut_ptr(), 1, ms); if n == 1 { format!("{:x}", out[0]) } else { format!("{n}") } };
    let mut seen = vec![look(0), look(0)];
    send(c, "abc");
    (seen.push(look(500)), seen.push(look(0)));
    recv(a, 1, 0);
    seen.push(look(0));
    send(c, "d");
    (seen.push(look(500)), seen.push(look(0)));
    shut(c, 1);
    (seen.push(look(500)), seen.push(look(0)));
    println!("edges: {seen:?}");
}
/// Large amounts, both ways at once, through ends that read slowly and in odd pieces.
fn plenty() {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let p = l.local_addr().unwrap();
    let byte = |i: usize| (i.wrapping_mul(2654435761) >> 13) as u8;
    let end = move |mut s: TcpStream, step: usize| {
        let mut w = s.try_clone().unwrap();
        let t = thread::spawn(move || { let b: Vec<u8> = (0..3_000_000).map(byte).collect(); for c in b.chunks(step) { w.write_all(c).unwrap(); } w.shutdown(std::net::Shutdown::Write).unwrap(); });
        let (mut b, mut n, mut right) = (vec![0; step * 3 + 1], 0, true);
        loop { let k = s.read(&mut b).unwrap(); if k == 0 { break; } right &= b[..k].iter().enumerate().all(|(i, b)| *b == byte(n + i)); n += k; if n / 500_000 != (n - k) / 500_000 { thread::sleep(Duration::from_millis(3)); } }
        t.join().unwrap();
        (n, right)
    };
    let t = thread::spawn(move || end(l.accept().unwrap().0, 777));
    println!("plenty: {:?} {:?}", end(TcpStream::connect(p).unwrap(), 65536), t.join().unwrap());
    // Many at once, more than may wait to be accepted.
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let p = l.local_addr().unwrap();
    let t = thread::spawn(move || (0..200).map(|_| { let (mut s, _) = l.accept().unwrap(); let mut b = [0]; s.read_exact(&mut b).unwrap(); s.write_all(&b).unwrap(); b[0] as u32 }).sum::<u32>());
    let ok = (0..200u32).filter(|i| { let mut s = TcpStream::connect(p).unwrap(); s.write_all(&[*i as u8]).unwrap(); let mut b = [0]; s.read_exact(&mut b).unwrap(); b[0] as u32 == *i }).count();
    println!("many: {ok} {}", t.join().unwrap());
    // A connection is handed to another program through a local socket, and lives on there.
    let (c, a) = pair();
    let mut two = [0u32; 2];
    call!(53, 1, 1, 0, two.as_mut_ptr());
    let (byte, mut control) = (("x".as_ptr() as u64, 1u64), [20u64, 1 | 1 << 32, a as u64]);
    let h = [0u64, 0, &raw const byte as u64, 1, control.as_mut_ptr() as u64, 24, 0];
    let sent = call!(46, two[0], h.as_ptr(), 0);
    close(a);
    let (mut room, mut back) = ([0u8; 1], [0u64; 3]);
    let piece = (room.as_mut_ptr() as u64, 1u64);
    let mut h = [0u64, 0, &raw const piece as u64, 1, back.as_mut_ptr() as u64, 24, 0];
    let got = call!(47, two[1], h.as_mut_ptr(), 0);
    println!("handed over: {sent} {got} {} {}", send(back[2] as u32 as i64, "moved"), { poll_until(c, 1); recv(c, 9, 0) });
    let u = UdpSocket::bind("127.0.0.1:0").unwrap();
    println!("the library agrees: {} {:?}", u.as_raw_fd() > 2, u.send_to(b"self", u.local_addr().unwrap()).and_then(|_| u.recv_from(&mut [0; 9])).map(|r| r.0).ok());
}
/// What a test asks for, one by one, instead of all of the above.
fn wanted(a: &[&str]) {
    match a {
        // Says something to this port of the computer AXIOM runs on, and prints the answer.
        ["say", port, what] => {
            let s = UdpSocket::bind("0.0.0.0:0").unwrap();
            s.set_read_timeout(Some(Duration::from_millis(500))).unwrap();
            s.connect(("10.0.2.2", port.parse().unwrap())).unwrap();
            let mut b = [0; 2000];
            // Nobody promises that a message arrives.
            for _ in 0..10 { s.send(what.as_bytes()).unwrap(); if let Ok(n) = s.recv(&mut b) { println!("answer: {}", String::from_utf8_lossy(&b[..n])); return; } }
            panic!("no answer");
        }
        // A name server that knows every name as this computer, and a web server, while another program runs.
        ["serve", program, rest @ ..] => {
            let s = UdpSocket::bind("127.0.0.1:53").unwrap();
            thread::spawn(move || { let mut b = [0; 512]; loop {
                let (n, from) = s.recv_from(&mut b).unwrap();
                let end = 12 + b[12..n].iter().position(|c| *c == 0).unwrap() + 5;
                let four = b[end - 4..end - 2] == [0, 1];
                let mut r = b[..end].to_vec();
                r[2..12].copy_from_slice(&[0x81, 0x80, 0, 1, 0, four as u8, 0, 0, 0, 0]);
                if four { r.extend([0xC0, 12, 0, 1, 0, 1, 0, 0, 0, 60, 0, 4, 127, 0, 0, 1]); }
                s.send_to(&r, from).unwrap();
            } });
            let l = TcpListener::bind("127.0.0.1:8080").unwrap();
            thread::spawn(move || for s in l.incoming() {
                let (mut s, mut b) = (s.unwrap(), vec![]);
                while !b.ends_with(b"\r\n\r\n") { let mut c = [0]; if s.read(&mut c).unwrap() == 0 { break; } b.push(c[0]); }
                let t = String::from_utf8_lossy(&b).lines().find(|l| l.starts_with("Host")).unwrap_or("nobody").to_string() + "\n";
                s.write_all(format!("HTTP/1.0 200 OK\r\nContent-Length: {}\r\n\r\n{t}", t.len()).as_bytes()).unwrap();
            });
            std::process::exit(std::process::Command::new(program).args(rest).status().unwrap().code().unwrap_or(99));
        }
        // Prints what arrives until it hears "stop".
        ["hear", port] => {
            let s = UdpSocket::bind(("0.0.0.0", port.parse().unwrap())).unwrap();
            let l = TcpListener::bind(("0.0.0.0", port.parse().unwrap())).unwrap();
            // Two without a port, three that are connected to somewhere, and one that is still asking to be.
            let me = [192, 168, 7, 5];
            let (none, echo) = (socket(DATAGRAM | LATER), call!(41, 2, DATAGRAM | LATER, 1));
            let to = |kind: u64, from: Place, far: Place| { let s = socket(kind | LATER); assert_eq!(bind(s, from), 0); connect(s, far); s };
            let far = [to(DATAGRAM, (HERE, 7001), (HERE, 7002)), to(DATAGRAM, (me, 7003), (me, 7004)), to(DATAGRAM, (me, 7005), ([192, 168, 7, 1], 9)), to(STREAM, (me, 7006), ([192, 168, 7, 1], 9))];
            println!("listening");
            loop {
                let mut b = [0; 2000];
                let (n, from) = s.recv_from(&mut b).unwrap();
                let t = String::from_utf8_lossy(&b[..n]).to_string();
                if t == "look" { println!("without a port: {}, {}, errors: {:?}", recv(none, 99, 0), recv(echo, 99, 0), far.map(|s| option(s, 1, 4))); continue; }
                println!("heard {t:?} from {from}");
                if t == "stop" { break; }
            }
            l.set_nonblocking(true).unwrap();
            println!("connections: {}", std::iter::from_fn(|| l.accept().ok()).count());
        }
        _ => panic!("{a:?}"),
    }
}
fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    if !a.is_empty() { return wanted(&a.iter().map(|a| &a[..]).collect::<Vec<_>>()); }
    beginning(); connecting(); asking(); ending(); again(); messages(); options(); edges(); plenty();
}
