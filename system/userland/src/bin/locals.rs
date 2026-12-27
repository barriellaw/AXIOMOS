//! Programs on one computer talking to each other in every way Linux has: sockets, named pipes, shared
//! memory and files handed over. Nothing in it knows about AXIOM. A test runs it on this computer too
//! and compares, so it prints facts, and none that depend on time or on how much a queue holds.
use std::{sync::atomic::{AtomicU32, Ordering::SeqCst}, thread, time::Duration};

unsafe extern "C" { fn syscall(n: i64, ...) -> i64; fn signal(n: i32, h: usize) -> usize; fn __errno_location() -> *mut i32; }
/// The answer, or the error's number below 0.
macro_rules! call { ($n:expr $(, $a:expr)*) => {{ let r = unsafe { syscall($n $(, $a as u64)*) }; if r < 0 { -unsafe { *__errno_location() } as i64 } else { r } }} }

const STREAM: u64 = 1;
const DATAGRAM: u64 = 2;
const PACKET: u64 = 5;
const LATER: u64 = 0o4000;
const IN: u32 = 1;
const OUT: u32 = 4;
const EDGE: u32 = 1 << 31;
static PIPES: AtomicU32 = AtomicU32::new(0);
extern "C" fn broken(_: i32) { PIPES.fetch_add(1, SeqCst); }

extern "C" fn died(n: i32) { call!(231, n); }

/// An address and its length. A name that starts with `@` is one without a file.
fn address(name: &str) -> ([u8; 112], usize) {
    let mut a = [0u8; 112];
    a[0] = 1;
    a[2..2 + name.len()].copy_from_slice(name.as_bytes());
    if name.starts_with('@') { a[2] = 0; return (a, 2 + name.len()); }
    (a, 2 + name.len() + 1)
}
fn text(a: &[u8], len: u32) -> String {
    let b = &a[2..(len as usize).clamp(2, a.len())];
    format!("{len} {:?}", String::from_utf8_lossy(if b.first() == Some(&0) { b } else { b.split(|c| *c == 0).next().unwrap() }).replace(&number(), " (number)"))
}
fn number() -> String { format!("{:010}", std::process::id()) }
fn socket(kind: u64) -> i64 { call!(41, 1, kind, 0) }
fn pair(kind: u64) -> (i64, i64) { let mut p = [0i32; 2]; let r = call!(53, 1, kind, 0, p.as_mut_ptr()); assert_eq!(r, 0); (p[0] as i64, p[1] as i64) }
fn bind(s: i64, name: &str) -> i64 { let (a, n) = address(name); call!(49, s, a.as_ptr(), n) }
fn connect(s: i64, name: &str) -> i64 { let (a, n) = address(name); call!(42, s, a.as_ptr(), n) }
fn accept(s: i64) -> i64 { call!(43, s, 0, 0) }
fn server(kind: u64, name: &str, backlog: i64) -> i64 { let s = socket(kind); bind(s, name); if kind & 15 != DATAGRAM { call!(50, s, backlog); } s }
fn client(kind: u64, name: &str) -> i64 { let s = socket(kind); let r = connect(s, name); if r < 0 { r } else { s } }
fn close(fd: i64) { call!(3, fd); }
fn put(fd: i64, s: &str) -> i64 { call!(1, fd, s.as_ptr(), s.len()) }
fn send(fd: i64, s: &str, flags: u64) -> i64 { call!(44, fd, s.as_ptr(), s.len(), flags | 0x4000, 0, 0) }
fn shown(n: i64, b: &[u8]) -> String { if n < 0 { format!("error {}", -n) } else { format!("{:?}", String::from_utf8_lossy(&b[..(n as usize).min(b.len())])) } }
fn get(fd: i64, n: usize) -> String { let mut b = vec![0u8; n]; let r = call!(0, fd, b.as_mut_ptr(), n); shown(r, &b) }
fn recv(fd: i64, n: usize, flags: u64) -> String { let mut b = vec![0u8; n]; let r = call!(45, fd, b.as_mut_ptr(), n, flags, 0, 0); shown(r, &b) }
fn later(fd: i64) { call!(72, fd, 4, 2 | LATER); }
fn poll(fd: i64) -> String { let mut p = [fd as u32, 0x2017]; call!(7, p.as_mut_ptr(), 1, 0); format!("{:x}", p[1] >> 16) }
fn option(fd: i64, what: u64) -> i64 { let (mut v, mut n) = (0u32, 4u32); let r = call!(55, fd, 1, what, &raw mut v, &raw mut n); if r < 0 { r } else { v as i64 } }
fn name(fd: i64, other: bool) -> String { let (mut a, mut n) = ([0u8; 112], 112u32); let r = call!(if other { 52 } else { 51 }, fd, a.as_mut_ptr(), &raw mut n); if r < 0 { format!("error {}", -r) } else { text(&a, n) } }
/// Runs `f` in a new process and gives back how it ended.
fn child(f: impl FnOnce()) -> i32 { let p = call!(57); if p == 0 { unsafe { signal(7, died as *const () as usize); signal(11, died as *const () as usize); } f(); call!(231, 0); } let mut s = 0i32; call!(61, p, &raw mut s, 0, 0); s }
fn soon() { thread::sleep(Duration::from_millis(60)); }
/// What `f` answers, and whether it had to wait until `then` was done.
fn waits<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static, then: impl FnOnce()) -> (bool, T) {
    let t = thread::spawn(f);
    soon();
    let waited = !t.is_finished();
    then();
    (waited, t.join().unwrap())
}

fn streams() {
    let l = server(STREAM, "a", 1);
    println!("not there: {}, not a socket: {}, there already: {}", client(STREAM, "zz"), { std::fs::write("plain", "").unwrap(); client(STREAM, "plain") }, bind(socket(STREAM), "a"));
    let c = socket(STREAM);
    println!("alone: {} {} {} {}", poll(c), send(c, "x", 0), recv(c, 1, 0), name(c, true));
    println!("connected before it is accepted: {} {} {}", connect(c, "a"), name(c, true), put(c, "early"));
    println!("someone waits: {}, listens: {} {}", poll(l), option(l, 30), option(c, 30));
    let a = accept(l);
    println!("accepted: {} {} {} {}", get(a, 9), name(a, false), name(a, true), name(c, false));
    println!("connect again: {}, listen now: {}", connect(c, "a"), call!(50, c, 1));
    println!("both ways: {} {}", put(a, "back"), get(c, 9));
    println!("kind of file: {:o}, moved to: {}, read at a place: {}", mode(c), call!(8, c, 0, 0), call!(17, c, [0u8; 4].as_mut_ptr(), 4, 0));
    let (mut who, mut twelve) = ([0i32; 3], 12u32);
    println!("who is there: {} {}", call!(55, a, 1, 17, who.as_mut_ptr(), &raw mut twelve), who[0] == std::process::id() as i32);
    println!("open its name: {}, its kind: {:o}", call!(2, c"a".as_ptr(), 0), std::os::unix::fs::MetadataExt::mode(&std::fs::metadata("a").unwrap()) & 0o170000);
    let s = socket(STREAM);
    println!("listen without a name: {}, accept without listening: {}, two names: {} {}", call!(50, s, 1), accept(s), bind(s, "b1"), bind(s, "b2"));
    println!("a full queue: {:?}", (0..4).map(|_| client(STREAM | LATER, "a").min(0)).collect::<Vec<_>>());
    let (waited, r) = waits(|| client(STREAM, "a") > 0, move || { accept(l); });
    println!("waited for room: {waited} {r}");
    let last = client(STREAM | LATER, "a");
    println!("still full: {last}");
    let (waited, r) = waits(|| client(STREAM, "a"), move || close(l));
    println!("the listener closed: {waited} {r}, its name: {}, taken: {}", client(STREAM, "a"), bind(socket(STREAM), "a"));
    // The whole computer shares these names, and this program may be running more than once.
    let nowhere = format!("@without a file{}", number());
    let l = server(STREAM, &nowhere, 5);
    let c = client(STREAM, &nowhere);
    println!("a name without a file: {} {} {}, twice: {}", name(l, false), name(c, true), accept(l) > 0, bind(socket(STREAM), &nowhere));
    let c = client(STREAM, &nowhere);
    close(l);
    println!("closed before it was accepted: {} {} {}, gone: {}", poll(c), get(c, 1), get(c, 1), client(STREAM, &nowhere));
    let s = socket(STREAM);
    let short = [1u8, 0];
    println!("a name of its own: {} {}", call!(49, s, short.as_ptr(), 2), name(s, false).len());
    println!("wrong: {} {} {} {} {} {}", socket(4), socket(9), call!(41, 1, 1, 5), call!(41, 99, 1, 0), call!(41, 1, 1, 1) > 0, call!(49, s, short.as_ptr(), 1));
    println!("wrong kind: {}, not a socket: {}", { server(DATAGRAM, "d", 0); client(STREAM, "d") }, accept(call!(2, c"plain".as_ptr(), 0)));
    std::fs::rename("d", "moved").unwrap();
    println!("under a new name: {}", client(DATAGRAM, "moved") > 0);
    let (l, mut a, mut n) = (server(STREAM, "short", 5), [7u8; 8], 5u32);
    client(STREAM, "short");
    println!("little room for a name: {} {n} {a:?}", call!(51, l, a.as_mut_ptr(), &raw mut n));
}
static TWELVE: u32 = 12;
fn mode(fd: i64) -> u32 { let mut s = [0u64; 18]; call!(5, fd, s.as_mut_ptr()); s[3] as u32 & 0o170000 }

fn ends() {
    for (kind, n) in [(STREAM, "stream"), (PACKET, "packets"), (DATAGRAM, "datagrams")] {
        let (x, y) = pair(kind);
        println!("{n}: {} {}", poll(x), option(x, 3));
        (put(y, "hello"), put(y, "world"));
        let mut waiting = 0u32;
        call!(16, x, 0x541B, &raw mut waiting);
        println!("  waiting: {waiting}, look: {}, some: {}, more: {}", recv(x, 3, 2), get(x, 3), get(x, 20));
        println!("  length without room: {} {}", put(y, "hello"), { let r = call!(45, x, [0u8; 2].as_mut_ptr(), 2, 0x20, 0, 0); later(x); (r, get(x, 20)).0 });
        println!("  nothing sent: {} {}", put(y, ""), get(x, 5));
        println!("  no more to come: {} {} {} {}", call!(48, y, 1), poll(x), get(x, 5), send(y, "x", 0));
        println!("  the other way: {} {}", put(x, "still"), get(y, 9));
        println!("  won't listen: {} {} {}", call!(48, y, 0), send(x, "x", 0), poll(y));
        close(y);
        println!("  closed: {} {} {} {}", poll(x), send(x, "q", 0), send(x, "q", 0), get(x, 5));
        println!("  shut wrongly: {}", call!(48, x, 3));
    }
    println!("shut alone: {}", call!(48, socket(STREAM), 2));
    unsafe { signal(13, broken as *const () as usize) };
    for kind in [STREAM, PACKET, DATAGRAM] { let (x, y) = pair(kind); close(y); println!("signal for a closed end: {} {}", put(x, "x"), PIPES.swap(0, SeqCst)); }
    let (x, y) = pair(STREAM);
    (put(x, "unread"), put(y, "mine"));
    close(y);
    later(x);
    println!("closed with something unread: {} {} {} {}", poll(x), get(x, 9), get(x, 9), get(x, 9));
    let (x, y) = pair(STREAM);
    put(x, "unread");
    close(y);
    println!("the same as an option: {} {} {}", option(x, 4), option(x, 4), poll(x));
}
fn waiting() {
    for kind in [STREAM, PACKET, DATAGRAM] {
        let (x, y) = pair(kind | LATER);
        let block = "z".repeat(4000);
        let n = (0..).take_while(|_| put(x, &block) > 0).count();
        println!("full: {} {}", n > 10, poll(x));
        call!(72, x, 4, 2);
        let long = "y".repeat(8000);
        let (waited, r) = waits(move || put(x, &long), move || while get(y, 4000).len() > 100 {});
        println!("waited to send: {waited} {r}");
    }
    let (x, y) = pair(STREAM);
    let (waited, r) = waits(move || get(x, 9), move || { put(y, "now"); });
    println!("waited to receive: {waited} {r}");
    let (waited, r) = waits(move || get(x, 9), move || close(y));
    println!("waited for the end: {waited} {r}");
    let (x, y) = pair(STREAM);
    let (waited, r) = waits(move || recv(x, 6, 0x100), move || { put(y, "abc"); soon(); put(y, "defg"); });
    println!("waited for all of it: {waited} {r} {}", get(x, 9));
    println!("won't wait: {}", recv(x, 1, 0x40));
    let long = "l".repeat(1 << 20);
    let t = thread::spawn(move || { let r = put(y, &long); close(y); r });
    let (mut n, mut b) = (0, vec![0u8; 70_000]);
    loop { let r = call!(0, x, b.as_mut_ptr(), b.len()); if r <= 0 { break; } n += r; }
    println!("a long one: {} {n}", t.join().unwrap());
    let (x, _y) = pair(STREAM);
    let limit = [0u64, 30_000];
    println!("a limit: {} {}, wrong: {} {}", call!(54, x, 1, 20, limit.as_ptr(), 16), get(x, 1), call!(54, x, 1, 20, [0u64, 1_000_000].as_ptr(), 16), call!(54, x, 1, 20, limit.as_ptr(), 8));
    println!("options: {} {} {} {} {}", call!(54, x, 1, 999, limit.as_ptr(), 4), option(x, 999), call!(54, x, 1, 7, &raw const TWELVE, 4), call!(54, x, 6, 1, &raw const TWELVE, 4), option(x, 39));
}
fn edges() {
    let ep = call!(291, 0);
    let add = |fd: i64, want: u32| { let e = [want, fd as u32, 0]; call!(233, ep, 1, fd, e.as_ptr()) };
    let ready = || { let mut e = [[0u32; 3]; 4]; let n = call!(232, ep, e.as_mut_ptr(), 4, 0).max(0) as usize; e[..n].iter().map(|e| format!("{:x}", e[0])).collect::<Vec<_>>() };
    let (x, y) = pair(STREAM | LATER);
    add(x, IN | 0x2000 | EDGE);
    println!("edge: {:?} {} {:?} {:?}", ready(), put(y, "abcd"), ready(), ready());
    println!("half read: {} {:?}, more: {} {:?}", get(x, 2), ready(), put(y, "e"), ready());
    println!("all read, then more: {} {:?} {} {:?}", get(x, 9), ready(), put(y, "f"), ready());
    println!("no more to come: {} {:?} {:?}", call!(48, y, 1), ready(), ready());
    close(y);
    println!("closed: {:?} {:?}", ready(), ready());
    close(x);
    let (x, y) = pair(STREAM | LATER);
    add(x, OUT | EDGE);
    println!("room: {:?} {:?}", ready(), ready());
    while put(x, &"z".repeat(4096)) > 0 {}
    println!("full: {:?}", ready());
    while get(y, 4096).len() > 100 {}
    println!("emptied: {:?} {:?}", ready(), ready());
    close(x);
    let l = server(STREAM | LATER, "edge", 5);
    add(l, IN | EDGE);
    println!("nobody: {:?}, someone: {} {:?} {:?}, another: {} {:?}", ready(), client(STREAM, "edge") > 0, ready(), ready(), client(STREAM, "edge") > 0, ready());
}

/// The header of `sendmsg` and `recvmsg`, and what it points at.
fn message(fd: i64, parts: &mut [&mut [u8]], control: &mut [u8], flags: u64) -> (i64, u64, i32) {
    let v: Vec<[u64; 2]> = parts.iter_mut().map(|p| [p.as_mut_ptr() as u64, p.len() as u64]).collect();
    let mut m = [0, 0, v.as_ptr() as u64, v.len() as u64, control.as_mut_ptr() as u64, control.len() as u64, 0];
    (call!(47, fd, m.as_mut_ptr(), flags), m[5], m[6] as i32)
}
fn send_message(fd: i64, parts: &[&str], control: &[u8], to: Option<&str>) -> i64 {
    let v: Vec<[u64; 2]> = parts.iter().map(|p| [p.as_ptr() as u64, p.len() as u64]).collect();
    let (a, n) = address(to.unwrap_or(""));
    let m = [if to.is_some() { a.as_ptr() as u64 } else { 0 }, if to.is_some() { n as u64 } else { 0 }, v.as_ptr() as u64, v.len() as u64, control.as_ptr() as u64, control.len() as u64, 0];
    call!(46, fd, m.as_ptr(), 0x4000)
}
fn messages() {
    let (x, y) = pair(DATAGRAM);
    println!("in pieces: {} {}", send_message(x, &["one ", "", "message"], &[], None), get(y, 99));
    let v = [["wri", "te"].map(|s| [s.as_ptr() as u64, s.len() as u64])];
    println!("writev is one message: {} {}", call!(20, x, v.as_ptr(), 2), get(y, 99));
    put(x, "abcdefgh");
    let (mut a, mut b) = ([0u8; 3], [0u8; 2]);
    println!("cut short: {:?} {}", message(y, &mut [&mut a, &mut b], &mut [], 0), String::from_utf8_lossy(&[&a[..], &b[..]].concat()));
    (put(x, "abc"), put(x, "def"));
    let v = [[a.as_mut_ptr() as u64, 3], [b.as_mut_ptr() as u64, 2]];
    println!("readv takes one: {} {}", call!(19, y, v.as_ptr(), 2), get(y, 9));
    println!("too long: {}, too many pieces: {}", put(x, &"m".repeat(300_000)), call!(46, x, [0u64, 0, v.as_ptr() as u64, 2000, 0, 0, 0].as_ptr(), 0));
    let (d, e) = (server(DATAGRAM, "d1", 0), server(DATAGRAM, "d2", 0));
    let from = |fd: i64| { let (mut a, mut n, mut b) = ([0u8; 112], 112u32, [0u8; 9]); let r = call!(45, fd, b.as_mut_ptr(), 9, 0, a.as_mut_ptr(), &raw mut n); format!("{} from {}", shown(r, &b), text(&a, n)) };
    println!("to a name: {} {}", send_message(d, &["m"], &[], Some("d2")), from(e));
    println!("from no name: {} {}", send_message(socket(DATAGRAM), &["n"], &[], Some("d2")), from(e));
    println!("nobody: {} {} {}", send_message(d, &["m"], &[], Some("zz")), put(d, "x"), send_message(d, &["m"], &[], Some("plain")));
    println!("connected: {} {} {}", connect(d, "d2"), put(d, "hi"), from(e));
    println!("only from its own: {} {}", connect(e, "d1"), send_message(socket(DATAGRAM), &["n"], &[], Some("d2")));
    println!("let go: {} {}", call!(42, d, [0u8; 2].as_ptr(), 2), put(d, "x"));
    println!("a name on a stream: {} {}", send_message(pair(STREAM).0, &["a"], &[], Some("d1")), send_message(socket(STREAM), &["a"], &[], Some("d1")));
    let l = server(PACKET, "p", 3);
    let c = client(PACKET, "p");
    let a = accept(l);
    println!("packets by name: {} {} {} {}", put(c, "one"), put(c, "two"), get(a, 9), get(a, 9));
    println!("packets alone: {} {} {}", put(socket(PACKET), "x"), recv(socket(PACKET), 1, 0), poll(socket(PACKET)));
    println!("listen on datagrams: {} {}", call!(50, d, 1), accept(d));
}

fn named_pipes() {
    let (r, w, both) = (0u64, 1u64, 2u64);
    let name = c"pipe".as_ptr();
    let open = |how: u64| call!(2, name, how);
    println!("made: {} {}, again: {}", call!(133, name, 0o010666, 0), call!(259, -100i64, c"other".as_ptr(), 0o010640, 0), call!(133, name, 0o010666, 0));
    println!("others: {} {} {} {} {}", call!(133, c"file".as_ptr(), 0o644, 0), call!(133, c"dev".as_ptr(), 0o020666, 0x103), call!(133, c"dir".as_ptr(), 0o040777, 0), call!(133, c"sock".as_ptr(), 0o140666, 0), call!(133, c"what".as_ptr(), 0o030000, 0));
    println!("kinds: {:?}", ["pipe", "other", "file", "sock"].map(|f| format!("{:o}", std::os::unix::fs::MetadataExt::mode(&std::fs::metadata(f).unwrap()))));
    println!("nobody reads: {}, connect to a name without a socket: {}, cut: {}", open(w | LATER), client(STREAM, "sock"), call!(76, name, 0));
    let a = open(r | LATER);
    println!("nobody wrote yet: {} {}", get(a, 9), poll(a));
    let b = open(w | LATER);
    println!("a writer: {} {} {} {}", poll(a), get(a, 9), poll(b), put(b, "hello"));
    println!("wrong way: {} {}, moved to: {}", put(a, "x"), get(b, 1), call!(8, a, 0, 0));
    close(b);
    println!("left behind: {} {} {} {}", poll(a), get(a, 9), poll(a), get(a, 9));
    let b = open(w);
    println!("another writer: {} {}", poll(a), get(a, 9));
    close(a);
    println!("reader gone: {} {} {}", poll(b), put(b, "x"), PIPES.swap(0, SeqCst));
    close(b);
    let c = open(both);
    println!("both ways: {} {} {} {}", poll(c), put(c, "round"), poll(c), get(c, 3));
    close(c);
    let c = open(both | LATER);
    println!("what was left is gone: {}", get(c, 9));
    close(c);
    let (waited, got) = waits(move || { let f = call!(2, c"pipe".as_ptr(), r); let s = get(f, 9); close(f); s }, || { let f = open(w); put(f, "quick"); close(f); });
    println!("waited for a writer: {waited} {got}");
    let (waited, got) = waits(move || { let f = call!(2, c"pipe".as_ptr(), w); let n = put(f, "sent"); close(f); n }, || { let f = open(r); println!("  read: {}", get(f, 9)); close(f); });
    println!("waited for a reader: {waited} {got}");
    let p = call!(57);
    if p == 0 { open(r); call!(231, 0); }
    soon();
    call!(62, p, 9);
    call!(61, p, 0, 0, 0);
    println!("a reader that gave up: {}", open(w | LATER));
    let p = call!(57);
    if p == 0 { let f = open(w); for i in 0..30_000 { put(f, &format!("line {i}\n")); } call!(231, 0); }
    let (f, mut n, mut last) = (open(r), 0, Vec::<u8>::new());
    loop { let mut b = [0u8; 5000]; let k = call!(0, f, b.as_mut_ptr(), 5000); if k <= 0 { break; } n += k; last.extend(&b[..k as usize]); }
    call!(61, p, 0, 0, 0);
    println!("from another program: {n} {}", last == (0..30_000).map(|i| format!("line {i}\n")).collect::<String>().into_bytes());
}

const PAGE: usize = 4096;
const SHARED: u64 = 1;
const PRIVATE: u64 = 2;
/// Memory for a file, readable and writable unless `prot` says less.
fn map(fd: i64, pages: usize, prot: u64, how: u64, from: usize) -> i64 { call!(9, 0, pages * PAGE, prot, how, fd, from * PAGE) }
fn at(a: i64, off: usize) -> &'static AtomicU32 { unsafe { &*((a as usize + off) as *const AtomicU32) } }
fn see(a: i64, n: usize) -> String { String::from_utf8_lossy(unsafe { std::slice::from_raw_parts(a as *const u8, n) }).replace('\0', ".") }
fn say(a: i64, s: &str) { unsafe { std::ptr::copy_nonoverlapping(s.as_ptr(), a as *mut u8, s.len()) } }
fn memory(len: usize) -> i64 { let f = call!(319, c"m".as_ptr(), 0); call!(77, f, len); f }
fn read_at(f: i64, off: usize, n: usize) -> String { let mut b = vec![0u8; n]; let r = call!(17, f, b.as_mut_ptr(), n, off); shown(r, &b).replace("\\0", ".") }
fn write_at(f: i64, off: usize, s: &str) -> i64 { call!(18, f, s.as_ptr(), s.len(), off) }

fn shared_memory() {
    let f = memory(3 * PAGE);
    let (a, b) = (map(f, 3, 3, SHARED, 0), map(f, 1, 3, SHARED, 1));
    say(a, "through memory");
    write_at(f, PAGE - 4, "across two pages");
    println!("one file: {} {} {}", read_at(f, 0, 20), see(a + PAGE as i64 - 4, 16), see(b, 12));
    say(b, "HERE");
    println!("two places: {}", see(a + PAGE as i64 - 4, 16));
    println!("a child writes: {} {} {}", child(|| { say(a, "THROUGH"); say(a + 2 * PAGE as i64, "far"); }), see(a, 14), read_at(f, 2 * PAGE, 5));
    let (early, late) = (map(f, 1, 3, PRIVATE, 0), map(f, 1, 3, PRIVATE, 0));
    say(early, "private");
    say(a, "changed");
    println!("a private one: {} {} {}", see(early, 9), see(late, 9), see(a, 9));
    // Pieces of a mapping that nobody has touched yet have to find the right part of the file.
    let c = map(f, 3, 3, SHARED, 0);
    println!("the first page let go: {} {}", call!(11, c, PAGE), see(c + PAGE as i64, 4));
    let c = map(f, 3, 3, SHARED, 0);
    println!("another way to use the second: {} {} {}", call!(10, c + PAGE as i64, PAGE, 1), see(c + PAGE as i64, 4), see(c + 2 * PAGE as i64, 3));
    println!("and back: {} {}", call!(10, c, 3 * PAGE, 3), { say(c + PAGE as i64, "back"); see(b, 4) });
    println!("not at all, and back: {} {} {}", call!(10, c, PAGE, 0), call!(10, c, PAGE, 3), see(c, 7));
    println!("dropped, and there again: {} {}", call!(28, c, 3 * PAGE, 4), see(c, 7));
    println!("a file read into itself: {} {}", call!(17, f, a + 2 * PAGE as i64 - 3, 14, 0), read_at(f, 2 * PAGE - 3, 14));
    println!("and written from itself: {} {}", call!(18, f, a, 7, PAGE - 2), see(a + PAGE as i64 - 2, 7));

    let f = memory(100);
    let a = map(f, 2, 3, SHARED, 0);
    say(a + 200, "past");
    println!("after the end: {} {}, grown: {} {}", read_at(f, 0, 300).len(), size(f), call!(77, f, 300), read_at(f, 198, 8));
    println!("cut and grown: {} {} {}", call!(77, f, 202), call!(77, f, 2 * PAGE), read_at(f, 198, 8));
    say(a + PAGE as i64, "second");
    println!("a whole page cut: {} {} {:?}", call!(77, f, 10), call!(77, f, 2 * PAGE), see(a + PAGE as i64, 6));
    println!("no page there: {} {}", child(|| { let f = memory(PAGE); let a = map(f, 2, 3, SHARED, 0); say(a + PAGE as i64, "x"); }), child(|| { let f = memory(0); see(map(f, 1, 1, SHARED, 0), 1); }));
    println!("nor for the system: {}", { let f = memory(0); call!(1, pair(STREAM).0, map(f, 1, 1, SHARED, 0), 1) });
    println!("a large one, mostly empty: {} {} {}", call!(77, f, 1u64 << 36), write_at(f, 1 << 35, "deep"), read_at(f, (1 << 35) - 2, 8));

    for (what, a) in [("nothing", map(-1, 2, 3, SHARED | 0x20, 0)), ("zeros", map(call!(2, c"/dev/zero".as_ptr(), 2), 2, 3, SHARED, 0)), ("a private nothing", map(-1, 2, 3, PRIVATE | 0x20, 0))] {
        child(|| { child(|| say(a + PAGE as i64, "grandchild")); say(a, "child"); });
        println!("shared {what}: {} {}", see(a, 6), see(a + PAGE as i64, 11));
    }
    println!("gone in one, there in the other: {}", { let a = map(-1, 1, 3, SHARED | 0x20, 0); say(a, "kept"); child(|| { call!(11, a, PAGE); }); see(a, 4) });

    std::fs::write("read", "only to be read").unwrap();
    let ro = call!(2, c"read".as_ptr(), 0);
    let a = map(ro, 1, 1, SHARED, 0);
    println!("only to be read: {} {} {} {}", map(ro, 1, 3, SHARED, 0), see(a, 7), call!(10, a, PAGE, 3), child(|| say(a, "x")));
    let rw = call!(2, c"read".as_ptr(), 2);
    let b = map(rw, 1, 3, SHARED, 0);
    say(b, "ONLY");
    println!("seen: {} {:?}, after more is written: {} {}", see(a, 7), std::fs::read_to_string("read").unwrap(), { std::fs::write("read", "new and longer than it was").unwrap(); see(a, 9) }, see(b, 9));
    println!("only to be written: {} {}", map(call!(2, c"read".as_ptr(), 1), 1, 1, SHARED, 0), map(call!(2, c"read".as_ptr(), 1), 1, 1, PRIVATE, 0));
    std::fs::remove_file("read").unwrap();
    say(b, "removed");
    println!("without a name: {} {}", see(a, 7), read_at(ro, 0, 7));
    let name = std::ffi::CString::new(format!("/dev/shm/locals-{}", std::process::id())).unwrap();
    let f = call!(2, name.as_ptr(), 0o102, 0o600);
    println!("in /dev/shm: {} {}", call!(77, f, PAGE), { let a = map(f, 1, 3, SHARED, 0); child(|| { let f = call!(2, name.as_ptr(), 2); say(map(f, 1, 3, SHARED, 0), "found"); }); see(a, 5) });
    call!(87, name.as_ptr());

    let f = memory(4 * PAGE);
    let a = map(f, 1, 3, SHARED, 1);
    say(a, "grow");
    write_at(f, 2 * PAGE, "next");
    let b = call!(25, a, PAGE, 3 * PAGE, 1);
    println!("longer: {} {} {}", see(b, 4), see(b + PAGE as i64, 4), { say(b + 2 * PAGE as i64, "end"); read_at(f, 3 * PAGE, 3) });
    let c = call!(25, b, 0, 2 * PAGE, 1);
    println!("twice: {} {}", c != b, { say(c, "both"); see(b, 4) });
}
fn size(f: i64) -> u64 { let mut s = [0u64; 18]; call!(5, f, s.as_mut_ptr()); s[6] }
/// A lock that two programs share, at different addresses in each.
fn shared_locks() {
    let f = memory(PAGE);
    let a = map(f, 1, 3, SHARED, 0);
    let p = call!(57);
    if p == 0 {
        let b = map(f, 1, 3, SHARED, 0);
        call!(11, a, PAGE);
        while at(b, 0).load(SeqCst) == 0 { call!(202, b, 0, 0, 0); }
        at(b, 4).store(7, SeqCst);
        call!(202, b + 4, 1, 1);
        // Turn by turn, with nothing but the lock between them.
        for i in 0..500 { while at(b, 8).load(SeqCst) != 2 * i { call!(202, b + 8, 0, at(b, 8).load(SeqCst) & !1 | 1, 0); } at(b, 8).store(2 * i + 1, SeqCst); call!(202, b + 8, 1, 1); }
        call!(231, 0);
    }
    soon();
    at(a, 0).store(1, SeqCst);
    println!("woke another program: {}", call!(202, a, 1, 1));
    while at(a, 4).load(SeqCst) == 0 { call!(202, a + 4, 0, 0, 0); }
    println!("was woken by it: {}", at(a, 4).load(SeqCst));
    for i in 0..500 { while at(a, 8).load(SeqCst) != 2 * i + 1 { call!(202, a + 8, 0, 2 * i, 0); } at(a, 8).store(2 * i + 2, SeqCst); call!(202, a + 8, 1, 1); }
    let mut s = 0;
    call!(61, p, &raw mut s, 0, 0);
    println!("turn by turn: {} {s}", at(a, 8).load(SeqCst));
    println!("nobody waits: {}", call!(202, a, 1, 9));
}

fn rights(files: &[i64]) -> Vec<u8> {
    let mut v = [&(16 + 4 * files.len() as u64).to_le_bytes()[..], &1u32.to_le_bytes(), &1u32.to_le_bytes()].concat();
    for f in files { v.extend((*f as i32).to_le_bytes()); }
    v.resize(v.len().next_multiple_of(8), 0);
    v
}
/// One message: its bytes, its files, how much control data came, and the flags.
fn take(fd: i64, n: usize, room: usize, flags: u64) -> (String, Vec<i64>, u64, i32) {
    let (mut b, mut c) = (vec![0u8; n], vec![0u8; room]);
    let (r, used, f) = message(fd, &mut [&mut b], &mut c, flags);
    let long = if room >= 16 && c[12] == 1 { u64::from_le_bytes(c[..8].try_into().unwrap()) as usize } else { 0 };
    (shown(r, &b), c.get(16..long).unwrap_or(&[]).chunks_exact(4).map(|f| i32::from_le_bytes(f.try_into().unwrap()) as i64).collect(), used, f)
}
fn told(m: &(String, Vec<i64>, u64, i32)) -> String { format!("{} with {} ({} {})", m.0, m.1.len(), m.2, m.3) }
fn passing() {
    let (x, y) = pair(STREAM);
    let (r, w) = { let mut p = [0i32; 2]; call!(293, p.as_mut_ptr(), LATER); (p[0] as i64, p[1] as i64) };
    let p = call!(57);
    if p == 0 { let m = take(y, 9, 99, 0); println!("a child got: {}", told(&m)); put(m.1[0], "from the child"); call!(231, 0); }
    let sent = send_message(x, &["pipe"], &rights(&[w]), None);
    call!(61, p, 0, 0, 0);
    println!("sent: {sent}"); // only now, or it could come before what the child says
    println!("through the pipe: {}", get(r, 20));
    let send = |s: &str, files: &[i64]| send_message(x, &[s], &rights(files), None);
    (send("A", &[w]), put(x, "B"));
    println!("then plain: {} {}", told(&take(y, 9, 99, 0)), told(&take(y, 9, 99, 0)));
    (put(x, "P"), send("A", &[w, r]), send("C", &[r]));
    println!("plain first: {} {}", told(&take(y, 9, 99, 0)), told(&take(y, 9, 99, 0)));
    send("long", &[w]);
    println!("in two parts: {} {}", told(&take(y, 2, 99, 0)), told(&take(y, 9, 99, 0)));
    send("look", &[w]);
    println!("looked at: {} {}", told(&take(y, 9, 99, 2)), told(&take(y, 9, 99, 0)));
    for room in [0, 15, 16, 19, 20, 24, 27, 28, 32] { send("x", &[w, w, w]); println!("room for {room}: {}", told(&take(y, 9, room, 0))); }
    println!("not open: {}, too many: {}, all: {} {}", send("x", &[w, 999]), send("x", &[w; 254]), send("x", &[w; 253]), { let m = take(y, 9, 2000, 0); let t = told(&m); m.1.iter().for_each(|f| close(*f)); t });
    println!("nothing but files: {} {}", send("", &[w]), recv(y, 9, 0x40));
    send("x", &[w]);
    let plain = take(y, 9, 99, 0).1[0];
    send("x", &[w]);
    println!("closed when a program starts: {} {}", call!(72, plain, 1), call!(72, take(y, 9, 99, 0x4000_0000).1[0], 1));
    let file = call!(2, c"offset".as_ptr(), 0o102, 0o600);
    (put(file, "one two"), call!(8, file, 0, 0), send("x", &[file]));
    println!("the same place in a file: {} {}", get(take(y, 9, 99, 0).1[0], 4), get(file, 9));

    // A pipe's writing end that is only in a message is still open. When the message is lost, so is the end.
    let lost = |how: &dyn Fn(i64, i64)| {
        let (mut p, (x, y)) = ([0i32; 2], pair(STREAM));
        call!(293, p.as_mut_ptr(), LATER);
        send_message(x, &["x"], &rights(&[p[1] as i64]), None);
        close(p[1] as i64);
        let before = poll(p[0] as i64);
        how(x, y);
        format!("{before} {}", poll(p[0] as i64))
    };
    println!("read without asking: {}", lost(&|_, y| { get(y, 9); }));
    println!("no room: {}", lost(&|_, y| { take(y, 9, 0, 0); }));
    println!("closed: {}, only the sender: {}", lost(&|x, y| { close(x); close(y); }), lost(&|x, _| close(x)));
    println!("sent again: {}", lost(&|x, y| { let f = take(y, 9, 99, 0).1; send_message(x, &["x"], &rights(&f), None); close(f[0]); close(y); }));

    for kind in [DATAGRAM, PACKET] {
        let (x, y) = pair(kind);
        println!("a whole message: {} {} {}", send_message(x, &["message"], &rights(&[w]), None), send_message(x, &[""], &rights(&[w, w]), None), send_message(x, &["n"], &[], None));
        println!("  {} {} {}", told(&take(y, 3, 99, 0)), told(&take(y, 9, 99, 0)), told(&take(y, 9, 99, 0)));
    }
    let l = server(STREAM, "passing", 5);
    let (c, (a, b)) = (client(STREAM, "passing"), pair(STREAM));
    send_message(c, &["before it is accepted"], &rights(&[a]), None);
    let got = take(accept(l), 30, 99, 0);
    println!("a socket: {} {} {}", told(&got), put(got.1[0], "through"), get(b, 9));
    let on = 1u32;
    let (x, y) = pair(STREAM);
    let mut control = [0u8; 99];
    println!("who sent it: {} {}", call!(54, y, 1, 16, &raw const on, 4), send_message(x, &["me"], &rights(&[w]), None));
    let m = message(y, &mut [&mut [0u8; 9]], &mut control, 0);
    println!("  {m:?} {} {:?} {:?}", i32::from_le_bytes(control[16..20].try_into().unwrap()) == std::process::id() as i32, &control[..16], &control[32..48]);
    let wrong = |c: &[u8]| send_message(x, &["x"], c, None);
    println!("wrong: {} {} {} {}", wrong(&[0; 16]), wrong(&[&99u64.to_le_bytes()[..], &rights(&[w])[8..]].concat()), wrong(&[&rights(&[w])[..12], &[9; 4], &[0; 8]].concat()), wrong(&[1; 15]));
}

/// For the test of saving: files whose bytes are in shared pages, moved to a place that is kept. One is mostly holes.
fn keep() {
    for (name, len) in [("shared", 10_000u64), ("sparse", 3 << 20)] {
        let (new, kept) = (format!("/tmp/{name}\0"), format!("/home/{name}\0"));
        let f = call!(2, new.as_ptr(), 0o102, 0o600);
        assert_eq!(call!(77, f, len), 0);
        let m = call!(9, 0, len, 3, 1, f, 0);
        assert!(m > 0);
        unsafe { (*(m as *mut [u8; 5]) = *b"first", *((m + len as i64 - 4) as *mut [u8; 4]) = *b"last") };
        assert_eq!(call!(82, new.as_ptr(), kept.as_ptr()), 0);
    }
}

fn main() {
    if std::env::args().nth(1).is_some_and(|a| a == "keep") { return keep(); }
    let at = std::env::temp_dir().join(format!("locals-{}", std::process::id()));
    std::fs::create_dir(&at).unwrap();
    std::env::set_current_dir(&at).unwrap();
    call!(95, 0o22);
    streams();
    ends();
    waiting();
    edges();
    messages();
    named_pipes();
    shared_memory();
    shared_locks();
    passing();
    std::fs::remove_dir_all(&at).unwrap();
}
