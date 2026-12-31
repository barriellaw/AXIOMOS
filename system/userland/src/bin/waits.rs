//! Waits for things in every way Linux has: epoll, timers, signals and alarms. Nothing in it knows
//! about AXIOM. A test runs it on this computer too and compares, so it prints facts and no timings.
use std::{sync::atomic::{AtomicU32, Ordering::SeqCst}, thread, time::{Duration, Instant}};

unsafe extern "C" { fn syscall(n: i64, ...) -> i64; fn signal(n: i32, h: extern "C" fn(i32)) -> usize; fn __errno_location() -> *mut i32; }
/// The answer, or the error's number below 0.
macro_rules! call { ($n:expr $(, $a:expr)*) => {{ let r = unsafe { syscall($n $(, $a as u64)*) }; if r < 0 { -unsafe { *__errno_location() } as i64 } else { r } }} }

const IN: u32 = 1;
const OUT: u32 = 4;
const ONE_SHOT: u32 = 1 << 30;
const EDGE: u32 = 1 << 31;
static RANG: AtomicU32 = AtomicU32::new(0);
extern "C" fn rang(_: i32) { RANG.fetch_add(1, SeqCst); }

fn epoll() -> i64 { call!(291, 0o2000000) }
fn control(ep: i64, op: u64, fd: i64, want: u32, data: u64) -> i64 { let e = [want, data as u32, (data >> 32) as u32]; call!(233, ep, op, fd, e.as_ptr()) }
/// What is ready, as "number:bits", or a dash.
fn wait(ep: i64, max: usize, ms: i64) -> String {
    let mut e = [[0u32; 3]; 8];
    let n = call!(232, ep, e.as_mut_ptr(), max, ms);
    if n < 0 { return format!("error {}", -n); }
    if n == 0 { return "-".into(); }
    e[..n as usize].iter().map(|e| format!("{}:{:x}", e[1] as u64 | (e[2] as u64) << 32, e[0])).collect::<Vec<_>>().join(" ")
}
fn pipe() -> (i64, i64) { let mut p = [0i32; 2]; call!(293, p.as_mut_ptr(), 0o4000); (p[0] as i64, p[1] as i64) }
fn event(n: u32, flags: u64) -> i64 { call!(290, n, 0o4000 | flags) }
fn close(fd: i64) { call!(3, fd); }
fn put(fd: i64, s: &str) -> i64 { call!(1, fd, s.as_ptr(), s.len()) }
fn get(fd: i64, n: usize) -> i64 { let mut b = [0u8; 256]; call!(0, fd, b.as_mut_ptr(), n) }
fn add(fd: i64, n: u64) -> i64 { call!(1, fd, &raw const n, 8) }
/// The number a timer or an event holds, or the error.
fn count(fd: i64) -> i64 { let mut n = 0u64; let r = call!(0, fd, &raw mut n, 8); if r < 0 { r } else { n as i64 } }
fn timer(wall: bool, flags: u64) -> i64 { call!(283, !wall, flags) }
fn set(fd: i64, time: bool, first: [u64; 2], every: [u64; 2]) -> i64 { call!(286, fd, time, [every, first].as_ptr(), 0) }
fn left(fd: i64) -> [[u64; 2]; 2] { let mut v = [[9u64; 2]; 2]; call!(287, fd, v.as_mut_ptr()); v }
fn processor_ns() -> u64 { let mut t = [0u64; 2]; call!(228, 2, t.as_mut_ptr()); t[0] * 1_000_000_000 + t[1] }
fn blocked(how: u64, signals: &[u32]) { let m = signals.iter().fold(0u64, |m, s| m | 1 << (s - 1)); call!(14, how, &raw const m, 0, 8); }

fn edges() {
    let ep = epoll();
    let e = event(0, 0);
    control(ep, 1, e, IN | EDGE, 1);
    println!("edge, nothing written: {}", wait(ep, 8, 0));
    add(e, 1);
    println!("edge, written: {}, again: {}", wait(ep, 8, 0), wait(ep, 8, 0));
    add(e, 1);
    println!("edge, written again without reading: {}", wait(ep, 8, 0));
    println!("edge, read {}, then written: {} {}", count(e), add(e, 1), wait(ep, 8, 0));
    println!("change makes it report again: {} {}", control(ep, 3, e, IN | EDGE, 1 << 40), wait(ep, 8, 0));
    println!("remove: {} {}, twice: {}, change: {}", control(ep, 2, e, 0, 0), wait(ep, 8, 0), control(ep, 2, e, 0, 0), control(ep, 3, e, IN, 0));
    let (r, w) = pipe();
    control(ep, 1, r, IN | EDGE, 2);
    put(w, "abcd");
    println!("pipe: {}, half read {}: {}, more: {} {}", wait(ep, 8, 0), get(r, 2), wait(ep, 8, 0), put(w, "x"), wait(ep, 8, 0));
    close(w);
    println!("writer gone: {}, again: {}", wait(ep, 8, 0), wait(ep, 8, 0));
    let (r, w) = pipe();
    control(ep, 1, w, OUT | EDGE, 3);
    println!("room: {}, again: {}", wait(ep, 8, 0), wait(ep, 8, 0));
    while put(w, &"x".repeat(4096)) > 0 {}
    println!("full: {}", wait(ep, 8, 0));
    while get(r, 256) > 0 {}
    println!("emptied: {}", wait(ep, 8, 0));
    close(r);
    println!("reader gone: {}", wait(ep, 8, 0));
}
fn lists() {
    let ep = epoll();
    let (a, b) = (event(1, 0), event(1, 0));
    println!("add: {}, twice: {}, itself: {}, no such file: {}", control(ep, 1, a, IN, 1), control(ep, 1, a, IN, 1), control(ep, 1, ep, IN, 1), control(ep, 1, 999, IN, 1));
    control(ep, 1, b, IN, 2);
    let turns: std::collections::BTreeSet<_> = (0..4).map(|_| wait(ep, 1, 0)).collect();
    println!("two ready, one at a time: {turns:?}");
    println!("room for none: {}, not an epoll: {}", wait(ep, 0, 0), wait(a, 8, 0));
    control(ep, 2, b, 0, 0);
    control(ep, 3, a, IN | ONE_SHOT, 1);
    println!("one shot: {}, again: {}, changed: {} {}", wait(ep, 8, 0), wait(ep, 8, 0), control(ep, 3, a, IN | ONE_SHOT, 5), wait(ep, 8, 0));
    control(ep, 3, a, IN, 1);
    // The file stays open through its copy, so it's still watched when its number means another.
    let copy = call!(32, a);
    close(a);
    let again = event(1, 0);
    println!("number used again: {}, add: {}, ready: {}", again == a, control(ep, 1, again, IN, 7), sorted(&wait(ep, 8, 0)));
    close(copy);
    println!("last copy closed: {}", wait(ep, 8, 0));
    close(again);
    println!("closed: {}", wait(ep, 8, 0));
    for f in ["/dev/null", "/dev/zero", "/dev/random", "/tmp"] {
        let f = std::ffi::CString::new(f).unwrap();
        let fd = call!(2, f.as_ptr(), 0);
        println!("add {f:?}: {}", control(ep, 1, fd, IN, 1));
        close(fd);
    }
    let (outer, inner, e) = (epoll(), epoll(), event(0, 0));
    println!("one inside another: {} {}", control(outer, 1, inner, IN, 8), control(inner, 1, e, IN, 9));
    println!("nothing: {}", wait(outer, 8, 0));
    add(e, 1);
    println!("something: {}, {}", wait(outer, 8, 0), wait(inner, 8, 0));
    println!("a circle: {}", control(inner, 1, outer, IN, 1));
    // A watched file that closes must not hide what happens to another.
    let (outer, inner, a, b) = (epoll(), epoll(), event(0, 0), event(0, 0));
    (control(inner, 1, a, IN, 1), control(inner, 1, b, IN, 2), control(outer, 1, inner, IN | EDGE, 8));
    println!("edge of one inside: {} {}", add(a, 1), wait(outer, 8, 0));
    println!("one closed, then the other: {} {} {}", { let n = count(a); close(a); n }, add(b, 1), wait(outer, 8, 0));
}
fn sorted(s: &str) -> String { let mut v: Vec<_> = s.split(' ').collect(); v.sort(); v.join(" ") }
fn threads() {
    let ep = epoll();
    let (e, back) = (event(0, 0), event(0, 0));
    let t = thread::spawn(move || (0..200).filter(|_| { let r = wait(ep, 8, 10_000); count(e); add(back, 1); r == "4:1" }).count());
    thread::sleep(Duration::from_millis(50));
    control(ep, 1, e, IN | EDGE, 4);
    let answers = epoll();
    control(answers, 1, back, IN, 1);
    for _ in 0..200 { add(e, 1); wait(answers, 8, 10_000); count(back); }
    println!("added while another thread waits, then woken: {} times", t.join().unwrap());
    let t = Instant::now();
    let none = wait(ep, 8, 60);
    println!("time ran out: {none} {}", t.elapsed() >= Duration::from_millis(60));
}
fn events() {
    let e = event(3, 1);
    println!("one at a time: {} {} {} {}", count(e), count(e), count(e), count(e));
    println!("too much: {}, the most: {}, one more: {}, all: {}", add(e, u64::MAX), add(e, u64::MAX - 1), add(e, 1), count(e));
    println!("too short: {} {}", put(e, "abc"), get(e, 4));
    let (r, w) = pipe();
    close(r);
    let mut p = [w as u32, 4];
    println!("poll without a reader: {} {:x}", call!(7, p.as_mut_ptr(), 1, 0), p[1] >> 16);
}
fn timers() {
    let (t, ep) = (timer(false, 0o4000), epoll());
    control(ep, 1, t, IN, 6);
    println!("not set: {} {:?}", count(t), left(t));
    println!("once: {} {} {} {}", set(t, false, [0, 20_000_000], [0, 0]), wait(ep, 8, 10_000), count(t), count(t));
    set(t, false, [100, 0], [7, 5]);
    println!("time left: {:?}", (left(t)[0], left(t)[1][0]));
    println!("stopped: {} {} {:?}", set(t, false, [0, 0], [0, 0]), wait(ep, 8, 0), left(t)[1]);
    set(t, false, [0, 5_000_000], [0, 5_000_000]);
    thread::sleep(Duration::from_millis(40));
    println!("again and again: {} {}", count(t) >= 7, wait(ep, 8, 10_000));
    println!("a billion times a second: {} {}", set(t, false, [0, 1], [0, 1]), { thread::sleep(Duration::from_millis(2)); count(t) > 1_000_000 });
    println!("long ago: {} {}", set(t, true, [0, 1], [0, 0]), count(t));
    println!("wrong: {} {} {}", set(t, false, [0, 1_000_000_000], [0, 0]), set(t, false, [u64::MAX, 0], [0, 0]), get(t, 7));
    println!("written to: {}, room: {}", put(t, "12345678"), { control(ep, 3, t, OUT, 6); wait(ep, 8, 0) });
    let w = timer(true, 0);
    let mut now = [0u64; 2];
    call!(228, 0, now.as_mut_ptr());
    let at = Instant::now();
    println!("at a time of day: {} {} {}", set(w, true, [now[0] + 1, now[1]], [0, 0]), count(w), (900..5000).contains(&at.elapsed().as_millis()));
    println!("no such clock: {}, not a timer: {}", call!(283, 77, 0), set(ep, false, [1, 0], [0, 0]));
}
fn signals() {
    let me = std::process::id();
    blocked(0, &[10, 12]);
    let mask = 1u64 << 9 | 1 << 11;
    let (s, ep) = (call!(289, -1i64, &raw const mask, 8, 0o4000), epoll());
    control(ep, 1, s, IN | EDGE, 3);
    println!("no signal: {} {}", wait(ep, 8, 0), get(s, 128));
    call!(62, me, 12);
    call!(62, me, 10);
    println!("signals: {} short: {}", wait(ep, 8, 0), get(s, 100));
    let mut b = [0u32; 96];
    println!("read: {} {} {}", call!(0, s, b.as_mut_ptr(), 384), b[0], b[32]);
    let one = 1u64 << 9;
    println!("other signals now: {}, not a signal file: {}", call!(289, s, &raw const one, 8, 0) == s, call!(289, ep, &raw const one, 8, 0));
    call!(62, me, 12);
    println!("one it doesn't take: {}", get(s, 128));
    call!(62, me, 10);
    println!("one it does: {}", wait(ep, 8, 0));
    // The mask that holds only while waiting lets the other one through.
    unsafe { signal(12, rang) };
    let (only, mut e) = (one, [0u32; 3]);
    control(ep, 2, s, 0, 0);
    println!("let through while waiting: {} {}", call!(281, ep, e.as_mut_ptr(), 1, 10_000, &raw const only, 8), RANG.swap(0, SeqCst));
    println!("wrong size of mask: {}", call!(281, ep, e.as_mut_ptr(), 1, 0, &raw const only, 4));
    println!("with a precise time: {}", call!(441, ep, e.as_mut_ptr(), 1, [0u64, 1000].as_ptr(), 0, 0));
}
fn alarms() {
    unsafe { signal(14, rang) };
    let every = |first: [u64; 2], every: [u64; 2]| call!(38, 0, [every, first].as_ptr(), 0);
    println!("no alarm: {}", call!(37, 100));
    println!("a hundred seconds: {}", call!(37, 0));
    for (s, us) in [(9, 300_000), (9, 700_000), (0, 300_000)] { every([s, us], [0, 0]); println!("{s}.{us} left: {}", call!(37, 0)); }
    every([0, 10_000], [0, 10_000]);
    while RANG.load(SeqCst) < 3 { std::hint::spin_loop(); }
    let mut v = [[0u64; 2]; 2];
    println!("rang while busy, and will again: {} {:?}", call!(36, 0, v.as_mut_ptr()), v[0]);
    every([0, 0], [0, 0]);
    RANG.store(0, SeqCst);
    call!(37, 1);
    println!("rang while waiting: {} {}", call!(34), RANG.load(SeqCst));
    println!("wrong: {} {}", every([0, 1_000_000], [0, 0]), call!(38, 9, [0u64; 4].as_ptr(), 0));
}
/// With a number, waits that many seconds and also says how much processor time went.
fn sleeping() {
    let long = std::env::args().nth(1).and_then(|n| n.parse().ok());
    let used = thread::spawn(move || {
        thread::sleep(Duration::from_millis(50)); // by now the first thread waits for this one
        let before = processor_ns();
        thread::sleep(Duration::from_secs(long.unwrap_or(2)));
        processor_ns() - before
    }).join().unwrap();
    println!("two threads waited and used next to no processor time: {}", used < 2_000_000);
    if long.is_some() { println!("{used} ns"); }
}
/// One call that changes a number, wakes whoever waits for one address and, if the old number was right, for another.
fn wake_two() {
    let code = |op: u32, with: i32, cmp: u32, than: i32| op << 28 | cmp << 24 | (with as u32 & 0xFFF) << 12 | than as u32 & 0xFFF;
    let (first, second) = (AtomicU32::new(0), AtomicU32::new(0));
    let both = |c: u32| call!(202, first.as_ptr(), 5 | 128, 1, 1, second.as_ptr(), c);
    // Bit 3 of the operation makes the number a bit's place.
    for (name, op, with) in [("set", 0, 7), ("set below 0", 0, -2), ("add", 1, 5), ("add below 0", 1, -20), ("or", 2, 0x15), ("and not", 3, 6), ("xor", 4, 0xFF), ("set a bit", 8, 5), ("or a bit", 10, 31), ("a bit too far", 8, 33), ("a bit much too far", 9, -1)] {
        second.store(10, SeqCst);
        println!("wake two, {name}: {} {:x}", both(code(op, with, 0, 0)), second.load(SeqCst));
    }
    for (op, cmp) in [(5, 0), (7, 0), (0, 6), (0, 15)] { println!("wake two, nonsense {op} {cmp}: {}", both(code(op, 1, cmp, 0))); }
    println!("wake two, crooked: {}", call!(202, first.as_ptr(), 5 | 128, 1, 1, second.as_ptr() as u64 + 1, 0));
    // Equal, not, less, at most, more, at least: against a number below, the same and above. All wait at once.
    let tries: Vec<(u32, i32)> = (0..6).flat_map(|c| [-3, -2, -1].map(|n| (c, n))).collect();
    let spots: Vec<[AtomicU32; 2]> = tries.iter().map(|_| [AtomicU32::new(0), AtomicU32::new(-2i32 as u32)]).collect();
    thread::scope(|s| {
        for p in spots.iter().flatten() { let was = p.load(SeqCst); thread::Builder::new().stack_size(1 << 16).spawn_scoped(s, move || call!(202, p.as_ptr(), 128, was, 0, 0, 0)).unwrap(); }
        thread::sleep(Duration::from_millis(300));
        for ((c, n), [a, b]) in tries.iter().zip(&spots) {
            let r = call!(202, a.as_ptr(), 5 | 128, 9, 9, b.as_ptr(), code(1, 1, *c, *n));
            println!("wake two, -2 against {n} by {c}: {r}, then {}", b.load(SeqCst) as i32);
            call!(202, b.as_ptr(), 1 | 128, 9, 0, 0, 0);
        }
    });
}
/// Sessions, groups and signals to a group. In processes of their own, because it can't be undone.
fn groups() {
    let child = |f: &dyn Fn()| { let p = call!(57); if p == 0 { f(); call!(231, 0); } p };
    let wait = |p: i64| { let mut s = 0i32; call!(61, p, &raw mut s, 0, 0); s };
    let tty = || call!(2, c"/dev/tty".as_ptr(), 2);
    let p = child(&|| { println!("lead a group: {}, then a session: {}", call!(109, 0, 0), call!(112)); });
    println!("ended with {}", wait(p));
    let p = child(&|| {
        let me = call!(39);
        println!("a session of its own: {} {} {}", call!(112) == me, call!(111) == me, call!(124, 0) == me);
        println!("once more: {}, no terminal: {}, one that is none: {}", call!(112), tty(), call!(16, pipe().0, 0x540E, 0));
    });
    println!("ended with {}", wait(p));
    let (r, w) = pipe();
    let p = child(&|| { close(w); let e = epoll(); control(e, 1, r, IN, 1); wait_long(e); });
    println!("a group of one: {}, asked {}", call!(109, p, p), call!(62, -p, 0));
    println!("signal 15: {}, ended with {}", call!(62, -p, 15), wait(p));
    println!("nobody is in it: {} {}", call!(62, -p, 0), call!(62, -p, 15));
}
fn wait_long(ep: i64) { call!(232, ep, [[0u32; 3]; 8].as_mut_ptr(), 8, 10_000); }
/// `waits pick MODE FOLDER NAME ENDING FLAGS HOW`: asks the person for a file, and says what came back.
fn pick(a: &[String]) {
    let c = |i: usize| std::ffi::CString::new(a[i].as_str()).unwrap();
    let (folder, name, ending) = (c(1), c(2), c(3));
    let ask = [0u64, folder.as_ptr() as u64, name.as_ptr() as u64, ending.as_ptr() as u64, a[4].parse().unwrap(), 0];
    let (mode, room) = (a[0].parse::<u64>().unwrap(), call!(9, 0, 4096, 3, 0x22, -1i64, 0));
    let later = |f: fn(u64, [u64; 6], i64)| { thread::spawn(move || { thread::sleep(Duration::from_millis(1500)); f(mode, ask, room) }); };
    match a[5].as_str() {
        "unmap" => later(|_, _, room| { call!(11, room, 4096); }),
        "twice" => later(|mode, ask, room| println!("the second: {}", call!(0xA00D, mode, ask.as_ptr(), room, 4096))),
        "window" => later(|mode, ask, room| { call!(0xA000, c"late".as_ptr(), 200, 100, 0, 0, 0); println!("the second: {}", call!(0xA00D, mode, ask.as_ptr(), room, 4096)); let mut e = [0u32; 6]; loop { call!(0xA002, e.as_mut_ptr(), 1000); } }),
        "leave" => later(|_, _, _| { call!(231, 0); }),
        "signal" | "signals" => { unsafe { signal(14, rang) }; call!(37, 2); }
        _ => {}
    }
    let n = call!(0xA00D, mode, ask.as_ptr(), room, 4096);
    if n > 0 { println!("picked {}", unsafe { std::slice::from_raw_parts(room as *const u8, n as usize) }.escape_ascii()); } else { println!("picked nothing: {n}"); }
    if a[5] == "signals" { pick(&[&a[..5], &["signal".to_string()]].concat()); }
}
/// A message with a title that is too long, and one when there is hardly any memory left.
fn says() {
    let title = std::ffi::CString::new("v".repeat(3000)).unwrap();
    println!("long: {}", call!(0xA007, title.as_ptr(), c"long".as_ptr()));
    // Up to where the kernel keeps the rest for itself (24 MB), and half of one more. Whoever goes on is ended.
    let free = || { let mut s = [0u64; 14]; call!(99, s.as_mut_ptr()); s[5] };
    while free() > (24 << 20) + (1 << 19) {
        let at = call!(9, 0, 1 << 16, 3, 0x22, -1i64, 0);
        if at < 0 { return println!("no more: {at}"); }
        for i in 0..16 { unsafe { (at as *mut u8).add(i * 4096).write_volatile(1) } }
    }
    println!("full: {}", call!(0xA007, c"full".as_ptr(), c"full".as_ptr()));
}
fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.get(1).is_some_and(|a| a == "pick") { return pick(&a[2..]); }
    if a.get(1).is_some_and(|a| a == "says") { return says(); }
    if a.get(1).is_some_and(|a| a == "settings") { return println!("read: {}, layout {}", call!(0xA00E, 0), call!(0xA00E, 1)); }
    groups();
    edges();
    lists();
    threads();
    events();
    timers();
    signals();
    alarms();
    sleeping();
    wake_two();
}
