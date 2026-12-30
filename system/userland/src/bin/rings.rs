//! Timers that send a signal, and who sent one. Nothing in it knows about AXIOM. A test runs it on this computer too and compares, so it prints
//! facts and whether times are possible, never a time or a number that the system chose. `own` is only for AXIOM: where it says no on purpose.
//! Every handler here keeps all signals away while it runs, because systems differ in the order of handlers inside each other.
use std::{arch::asm, ffi::c_void, fs, sync::atomic::{AtomicI32, AtomicU64, AtomicUsize, Ordering::SeqCst}, thread, time::{Duration, Instant}};

#[repr(C)]
struct Act { who: usize, mask: [u64; 16], flags: i32, own: usize }
unsafe extern "C" {
    fn syscall(n: i64, ...) -> i64;
    fn sigaction(n: i32, new: *const Act, old: *mut Act) -> i32;
    fn fork() -> i32;
    fn _exit(c: i32) -> !;
    fn __errno_location() -> *mut i32;
    fn timer_create(clock: i32, event: *const Event, id: *mut *mut c_void) -> i32;
    fn timer_settime(id: *mut c_void, flags: i32, new: *const [i64; 4], old: *mut [i64; 4]) -> i32;
    fn timer_delete(id: *mut c_void) -> i32;
}
/// The answer, or the error's number below 0.
macro_rules! call { ($n:expr $(, $a:expr)*) => { ask($n, &[$($a as u64),*]) } }
fn ask(n: i64, a: &[u64]) -> i64 { let g = |i: usize| a.get(i).copied().unwrap_or(0); let r = unsafe { syscall(n, g(0), g(1), g(2), g(3), g(4), g(5)) }; if r < 0 { -unsafe { *__errno_location() } as i64 } else { r } }
const NOWHERE: u64 = 1;
const MS: i64 = 1_000_000;
const ALL: u64 = u64::MAX;

/// What a handler was told: the signal, the code, two numbers, and the 8 bytes after them.
#[derive(Clone, Copy, PartialEq, Debug)]
struct Told { sig: i32, code: i32, a: i32, b: i32, v: u64, tid: i64 }
static SAID: [[AtomicU64; 5]; 64] = [const { [const { AtomicU64::new(0) }; 5] }; 64];
static COUNT: AtomicUsize = AtomicUsize::new(0);
/// How many are written down whole. Another thread may look while a handler runs.
static DONE: AtomicUsize = AtomicUsize::new(0);
extern "C" fn came(sig: i32, info: *const u64, _: usize) {
    let i = COUNT.fetch_add(1, SeqCst);
    if i >= SAID.len() { return; }
    let w = |n: usize| unsafe { *info.add(n) };
    for (to, v) in SAID[i].iter().zip([sig as u64, w(1), w(2), w(3), call!(186) as u64]) { to.store(v, SeqCst); }
    DONE.fetch_add(1, SeqCst);
}
fn told() -> Vec<Told> {
    let n = COUNT.swap(0, SeqCst).min(SAID.len());
    DONE.store(0, SeqCst);
    SAID[..n].iter().map(|s| { let [sig, code, who, v, tid] = [0, 1, 2, 3, 4].map(|i| s[i].load(SeqCst)); Told { sig: sig as i32, code: code as i32, a: who as i32, b: (who >> 32) as i32, v, tid: tid as i64 } }).collect()
}
fn act(sig: i32, who: usize) { unsafe { sigaction(sig, &Act { who, mask: [ALL; 16], flags: 4, own: 0 }, std::ptr::null_mut()); } }
fn catch(sig: i32) { act(sig, came as *const () as usize); }
fn bit(sig: i32) -> u64 { 1 << (sig - 1) }
/// 0 also keeps these away, 1 lets them in, 2 keeps away only these. The answer is what was kept away.
fn mask(how: i32, bits: u64) -> u64 { let mut old = 0u64; call!(14, how, &raw const bits, &raw mut old, 8); old }
fn start(f: impl FnOnce()) -> i32 { let p = unsafe { fork() }; if p == 0 { f(); unsafe { _exit(7) } } p }
fn wait(p: i32) -> String { let mut s = 0i32; loop { match call!(61, p, &raw mut s, 0, 0) { -4 => continue, n if n < 0 => return format!("error {}", -n), _ if s & 127 == 0 => return format!("ended with {}", s >> 8 & 255), _ => return format!("closed by {}", s & 127) } } }
fn ms(n: u64) { let end = Instant::now() + Duration::from_millis(n); while let Some(d) = end.checked_duration_since(Instant::now()) { thread::sleep(d.max(Duration::from_micros(50))); } }
/// Waits until so many signals came, for at most five seconds.
fn until(n: usize) { let end = Instant::now() + Duration::from_secs(5); while DONE.load(SeqCst) < n && Instant::now() < end { ms(1); } }

#[repr(C)]
#[derive(Clone, Copy)]
struct Event { value: u64, sig: i32, kind: i32, to: usize, rest: [u64; 5] }
fn event(sig: i32, kind: i32, value: u64) -> Event { Event { value, sig, kind, to: 0, rest: [0; 5] } }
fn make(clock: i64, e: &Event) -> i64 { let mut id = -1i32; match call!(222, clock, e as *const Event, &raw mut id) { 0 => id as i64, e => e } }
/// Only whether it could be made.
fn made(clock: i64, e: &Event) -> i64 { match make(clock, e) { id if id >= 0 => call!(226, id), e => e } }
/// First ring and gap, in nanoseconds.
fn set(id: i64, first: i64, gap: i64) -> i64 { call!(223, id, 0, times(first, gap).as_ptr(), 0) }
fn times(first: i64, gap: i64) -> [i64; 4] { [gap / 1_000_000_000, gap % 1_000_000_000, first / 1_000_000_000, first % 1_000_000_000] }
/// Gap and what is left.
fn left(id: i64) -> (i64, i64) { let mut t = [-1i64; 4]; let r = call!(224, id, t.as_mut_ptr()); if r < 0 { (r, r) } else { (t[0] * 1_000_000_000 + t[1], t[2].min(1 << 32) * 1_000_000_000 + t[3]) } }
fn line(t: &Told, who: i64) -> String {
    let user = call!(102) as i32;
    match t.code {
        -2 => format!("signal {}, code -2, its number {}, value {}", t.sig, t.a as i64 == who, t.v),
        0 | -6 | -1 | -60 => format!("signal {}, code {}, from there {}, user {}, value {}", t.sig, t.code, t.a as i64 == who, t.b == user, t.v),
        1 | 2 | 5 | 6 if t.sig == 17 => format!("signal 17, code {}, from there {}, user {}, status {}", t.code, t.a as i64 == who, t.b == user, t.v as i32),
        c => format!("signal {}, code {c}, {} {} {}", t.sig, t.a, t.b, t.v),
    }
}
fn say(what: &str, who: i64) { let t = told(); println!("{what}: {} came", t.len()); for t in t { println!("  {}", line(&t, who)); } }

fn say_first(what: &str) { let t = told(); println!("{what}: {}, {:?}", t.len() >= 3, t.first().map(|t| (t.sig, t.code, t.v))); }

fn making() {
    println!("clocks: {:?}", [0, 1, 2, 7, -6].map(|c| made(c, &event(10, 0, 0))));
    println!("no clocks: {:?}", [10, 12, 13, 99, -1].map(|c| made(c, &event(10, 0, 0))));
    println!("kinds: {:?}", [0, 1, 2, 3, 5, 6, 8, -1].map(|k| made(1, &event(10, k, 0))));
    println!("signals: {:?}, for nobody: {:?}", [0, 1, 9, 19, 64, 65, -1].map(|s| made(1, &event(s, 0, 0))), [0, 77].map(|s| made(1, &event(s, 1, 0))));
    let me = call!(186);
    println!("to a thread: {:?}", [me, 0, 1, 99_999_999, -1].map(|t| { let mut e = event(10, 4, 0); e.to = t as u32 as usize; made(1, &e) }));
    let mut id = -1i32;
    let e = event(10, 0, 0);
    println!("bad addresses: {} {}", call!(222, 1, NOWHERE, &raw mut id), call!(222, 1, &raw const e, NOWHERE));
    println!("a bad clock and a bad address: {}", call!(222, 99, NOWHERE, &raw mut id));
    let t = [0i64; 4];
    println!("no such timer: {} {} {} {}", call!(223, 12345, 0, t.as_ptr(), 0), call!(224, 12345, t.as_ptr()), call!(225, 12345), call!(226, 12345));
    let id = make(1, &event(10, 0, 0));
    println!("only 32 bits: {}, a bad address {}", call!(224, id as u64 | 1 << 40, t.as_ptr()), call!(224, id, NOWHERE));
    println!("in a child: {}", { let p = start(|| unsafe { _exit(-left(id).0 as i32) }); wait(p) });
    println!("deleted: {} {}", call!(226, id), call!(226, id));
}
fn setting() {
    let id = make(1, &event(10, 1, 0));
    let try_it = |t: [i64; 4]| call!(223, id, 0, t.as_ptr(), 0);
    println!("new one, off: {:?}", left(id));
    println!("nothing: {}, a bad address: {}", call!(223, id, 0, 0, 0), call!(223, id, 0, NOWHERE, 0));
    println!("no times: {:?}", [[0, 0, -1, 0], [0, 0, 0, 1_000_000_000], [0, 0, 0, -1], [0, 1_000_000_000, 1, 0], [-1, 0, 1, 0], [0, 0, i64::MIN, 0]].map(try_it));
    println!("the longest: {}, left {}", try_it([i64::MAX, 999_999_999, i64::MAX, 999_999_999]), left(id).1 > 1_000_000_000_000);
    set(id, 100_000 * MS, 5_000 * MS);
    let (gap, l) = left(id);
    println!("gap {gap}, left {}", l > 90_000 * MS && l <= 100_000 * MS);
    let mut old = [0i64; 4];
    println!("before: {} {} {} {}", call!(223, id, 0, times(200_000 * MS, 0).as_ptr(), old.as_mut_ptr()), old[0], old[1], (90..=100).contains(&old[2]));
    println!("a bad address for that: {}, and set {}", call!(223, id, 0, times(300_000 * MS, 7).as_ptr(), NOWHERE), { let (g, l) = left(id); g == 7 && l > 250_000 * MS });
    println!("other flags: {}, and set {}", call!(223, id, 6, times(400_000 * MS, 0).as_ptr(), 0), left(id).1 > 350_000 * MS);
    // What is left of this one is asked in `own`. One that sends a signal says it here.
    println!("off: {}", set(id, 0, 5_000 * MS));
    let loud = make(1, &event(10, 0, 0));
    println!("one that sends a signal, off: {} {}, {:?}", set(loud, 100_000 * MS, 5_000 * MS), set(loud, 0, 5_000 * MS), left(loud));
    call!(226, loud);
    set(id, MS, 0);
    ms(10);
    println!("rang once: {:?}, missed {}", left(id), call!(225, id));
    set(id, MS, 50 * MS);
    ms(10);
    let (gap, l) = left(id);
    println!("rings again: {gap}, {}", l > 0 && l <= 50 * MS);
    call!(226, id);
    // A time on the clock, not from now.
    catch(10);
    for clock in [0, 1, 7] {
        let id = make(clock, &event(10, 0, clock as u64));
        let past = call!(223, id, 1, times(1_000_000_000, 0).as_ptr(), 0);
        until(1);
        say(&format!("clock {clock}, long past, {past}"), id);
        let mut now = [0i64; 2];
        call!(228, clock, now.as_mut_ptr());
        let (began, at) = (Instant::now(), now[0] * 1_000_000_000 + now[1] + 60 * MS);
        call!(223, id, 1, times(at, 0).as_ptr(), 0);
        until(1);
        println!("in good time: {}", (30..3_000).contains(&began.elapsed().as_millis()));
        say("then", id);
        call!(226, id);
    }
    // The time that the program used. Sleeping isn't that.
    let id = make(2, &event(10, 0, 2));
    set(id, 60 * MS, 0);
    ms(150);
    println!("asleep: {} came, some left {}", told().len(), left(id).1 > 20 * MS);
    let end = Instant::now() + Duration::from_secs(10);
    while COUNT.load(SeqCst) == 0 && Instant::now() < end {}
    say("busy", id);
}
fn ringing() {
    catch(10);
    catch(14);
    let id = make(1, &event(10, 0, 0x1234_5678_9ABC));
    set(id, 5 * MS, 0);
    until(1);
    say("one", id);
    let mut n = -1i32;
    call!(222, 1, 0, &raw mut n);
    set(n as i64, 5 * MS, 0);
    until(1);
    let t = told();
    println!("without a word about how: signal {}, code {}, its number {} {}", t[0].sig, t[0].code, t[0].a == n, t[0].v == n as u64);
    call!(226, n);
    // Kept away for a while, it is one signal that says how many it stands for.
    mask(0, bit(10));
    set(id, 10 * MS, 10 * MS);
    ms(205);
    println!("while it waits: missed {}", call!(225, id));
    // One more may come before it is turned off. That one isn't looked at.
    mask(1, bit(10));
    let (t, missed) = (told()[0], call!(225, id));
    set(id, 0, 0);
    told();
    println!("missed: {} {}, value {:x}", (15..200).contains(&t.b), missed >= 0, t.v);
    // Two with one signal, and somebody else before or after them.
    let other = make(1, &event(10, 0, 2));
    mask(0, bit(10));
    set(other, MS, 0);
    ms(5);
    set(id, MS, 0);
    ms(5);
    mask(1, bit(10));
    println!("two: {:?}", told().iter().map(|t| (t.code, t.a as i64 == id, t.v)).collect::<Vec<_>>());
    let me = call!(39);
    let codes = || told().iter().map(|t| t.code).collect::<Vec<_>>();
    mask(0, bit(10));
    call!(62, me, 10);
    set(id, MS, 0);
    ms(5);
    mask(1, bit(10));
    println!("somebody, then the timer: {:?}", codes());
    mask(0, bit(10));
    set(id, MS, 0);
    ms(5);
    call!(62, me, 10);
    mask(1, bit(10));
    println!("the timer, then somebody: {:?}", codes());
    // From 32 on none gets lost behind another one. Which goes first isn't the same everywhere.
    catch(40);
    let high = make(1, &event(40, 0, 0));
    for first in [true, false] {
        mask(0, bit(40));
        if first { call!(62, me, 40); }
        set(high, MS, 0);
        ms(5);
        if !first { call!(62, me, 40); }
        mask(1, bit(40));
        let mut c = codes();
        c.sort();
        println!("signal 40, somebody first {first}: {c:?}");
    }
    mask(0, bit(10));
    set(id, MS, MS);
    ms(20);
    mask(1, bit(10));
    let missed = call!(225, id) > 5;
    set(id, 0, 0);
    println!("missed some {missed}, set again {}", call!(225, id));
    told();
    // What waits is taken back.
    mask(0, bit(10));
    set(id, MS, 0);
    set(other, MS, 0);
    ms(5);
    println!("off {}, deleted {}", set(id, 0, 0), call!(226, other));
    mask(1, bit(10));
    println!("then came {}", told().len());
    // A thread's ring taken back leaves the program's, and the other way round.
    for thread in [true, false] {
        let mut e = event(10, 4, 1);
        e.to = call!(186) as u32 as usize;
        let ids = [make(1, &e), make(1, &event(10, 0, 2))];
        mask(0, bit(10));
        for i in ids { set(i, MS, 0); }
        ms(5);
        call!(226, ids[!thread as usize]);
        mask(1, bit(10));
        println!("one of two taken back: {:?}", told().iter().map(|t| t.v).collect::<Vec<_>>());
        call!(226, ids[thread as usize]);
    }
    // Those that stop a program or let it go on, when it catches them, are signals like others.
    for sig in [18, 20, 21] {
        catch(sig);
        let ids = [1, 2].map(|v| make(1, &event(sig, 0, v)));
        for i in ids { set(i, 2 * MS, 2 * MS); }
        ms(60);
        for i in ids { set(i, 0, 0); }
        let t = told();
        println!("two on {sig}: {:?}", [1, 2].map(|v| t.iter().filter(|t| t.v == v).count() > 3));
        mask(0, bit(sig));
        for i in ids { set(i, MS, 0); }
        ms(5);
        for i in ids { call!(226, i); }
        mask(1, bit(sig));
        println!("deleted: {} came", told().len());
        act(sig, 0);
    }
    let p = start(|| { set(make(1, &event(18, 0, 0)), MS, MS); ms(5_000); });
    ms(30);
    call!(62, p, 19);
    let (mut s, mut s2) = (0i32, 0i32);
    call!(61, p, &raw mut s, 2, 0);
    ms(30);
    println!("18 from a timer, and nobody listens: {s:#x}, then {} {s2}", call!(61, p, &raw mut s2, 1 | 2 | 8, 0));
    call!(62, p, 9);
    wait(p);
    // A stopped program goes on by a timer's 18, also when it doesn't listen. One that repeats rests afterwards, or no stop would hold.
    for (how, gap) in [("at its default", 0), ("at its default", 20), ("ignored", 0), ("ignored", 20), ("set twice", 20), ("blocked", 0), ("blocked", 20)] {
        let p = start(|| {
            match how { "ignored" => act(18, 1), "blocked" => { mask(0, bit(18)); } _ => {} }
            let id = make(1, &event(18, 0, 0));
            // The first time nobody hears it, and it rests.
            if how == "set twice" { set(id, MS, MS); ms(20); }
            set(id, 80 * MS, gap * MS);
            call!(200, call!(186), 19);
            ms(5_000);
        });
        let (mut on, mut s) = (0, 0i32);
        while on < 3 {
            call!(61, p, &raw mut s, 2, 0);
            let end = Instant::now() + Duration::from_millis(250);
            while call!(61, p, &raw mut s, 1 | 8, 0) == 0 && Instant::now() < end { ms(1); }
            if s != 0xFFFF { break; }
            on += 1;
            call!(62, p, 19);
        }
        println!("stopped, 18 {how}, again after {gap}: it went on {on} times");
        call!(62, p, 9);
        wait(p);
    }
    // It rings again as soon as somebody listens.
    let p = start(|| { act(18, 1); set(make(1, &event(18, 0, 6)), MS, 2 * MS); ms(20); catch(18); until(3); say_first("heard later"); });
    wait(p);
    // Whoever stops listening loses what waits, also when it is kept away.
    for how in [0, 1] {
        mask(0, bit(10) | bit(28));
        if how == 0 { for s in [10, 28] { call!(62, me, s); } } else { set(id, MS, 0); ms(5); }
        act(10, 1);
        act(28, 0);
        for s in [10, 28] { catch(s); }
        mask(1, bit(10) | bit(28));
        println!("nobody listened for a moment: {} came", told().len());
    }
    // Nobody listens for a while. It goes on ringing.
    act(10, 1);
    set(id, 2 * MS, 2 * MS);
    ms(30);
    catch(10);
    until(1);
    set(id, 0, 0);
    println!("after it was ignored: {}", told()[0].code);
    // The same when the program is stopped, and when a timer is what stops it.
    let p = start(|| { let id = make(1, &event(10, 0, 1)); set(id, 10 * MS, 10 * MS); while COUNT.load(SeqCst) < 40 { ms(1); if told().iter().any(|t| t.b >= 12) { unsafe { _exit(3) } } } });
    ms(50);
    call!(62, p, 19);
    ms(250);
    call!(62, p, 18);
    println!("stopped for a while: it {}", wait(p));
    let p = start(|| { set(make(1, &event(9, 0, 0)), 5 * MS, 0); ms(5_000); });
    println!("9 from a timer: {}", wait(p));
    let p = start(|| { set(make(1, &event(19, 0, 0)), 5 * MS, 0); set(make(1, &event(12, 0, 0)), 60 * MS, 0); ms(5_000); });
    let mut s = 0i32;
    call!(61, p, &raw mut s, 2, 0);
    call!(62, p, 18);
    println!("19 from a timer: {s:#x}, then {}", wait(p));
    // To one thread.
    let (to, done) = (AtomicI32::new(0), AtomicI32::new(0));
    thread::scope(|s| {
        s.spawn(|| { to.store(call!(186) as i32, SeqCst); while done.load(SeqCst) == 0 { ms(1); } });
        while to.load(SeqCst) == 0 { ms(1); }
        let mut e = event(10, 4, 4);
        e.to = to.load(SeqCst) as usize;
        let id = make(1, &e);
        set(id, 5 * MS, 0);
        until(1);
        let t = told();
        println!("to a thread: {}, on it {}", line(&t[0], id), t[0].tid == to.load(SeqCst) as i64);
        done.store(1, SeqCst);
        while Instant::now().elapsed() < Duration::ZERO || fs::metadata(format!("/proc/self/task/{}", to.load(SeqCst))).is_ok() && call!(234, me, to.load(SeqCst), 0) == 0 { ms(1); }
        println!("it is gone: {} {}", set(id, 2 * MS, 2 * MS), { ms(20); told().len() });
        println!("and still there: {:?} {} {}", (left(id).0, left(id).1 > 0), call!(225, id), call!(226, id));
    });
    // Another program in the place of this one has no timers, and their signals are gone. What a person sent isn't.
    let me = std::ffi::CString::new(fs::read_link("/proc/self/exe").unwrap().to_str().unwrap()).unwrap();
    let next = |word: &std::ffi::CStr| { let env = [0u64]; call!(59, me.as_ptr(), [me.as_ptr() as u64, word.as_ptr() as u64, 0].as_ptr(), env.as_ptr()); };
    let p = start(|| { mask(0, bit(10)); let id = make(1, &event(10, 0, 0)); set(id, MS, MS); ms(10); next(c"after"); });
    println!("another program: {}", wait(p));
    let p = start(|| { mask(0, bit(10)); call!(62, call!(39), 10); next(c"after"); });
    println!("with a signal that waits: {}", wait(p));
}
fn after() { println!("  timer 0 there: {}", left(0).0); mask(2, 0); println!("  goes on"); }

fn who() {
    for s in [2, 10, 12, 13, 14, 17, 18, 25, 28, 40] { catch(s); }
    let me = call!(39);
    call!(62, me, 10);
    say("62", me);
    call!(200, call!(186), 10);
    say("200", me);
    call!(234, me, call!(186), 10);
    say("234", me);
    // A record of one's own.
    let record = |code: i32| { let mut r = [0u32; 32]; (r[0], r[2], r[4], r[5], r[6], r[7]) = (10, code as u32, me as u32, call!(102) as u32, 77, 1); r };
    println!("129: {}", call!(129, me, 10, record(-1).as_ptr()));
    say("129", me);
    println!("297: {}", call!(297, me, call!(186), 10, record(-60).as_ptr()));
    say("297", me);
    println!("to oneself, lies: {} {} {}", call!(129, me, 10, record(0).as_ptr()), { say("lie", me); call!(129, me, 10, record(-6).as_ptr()) }, { say("lie", me); call!(129, me, 0, record(5).as_ptr()) });
    let p = start(|| ms(5_000));
    println!("to another: {:?}, {:?}", [0, 5, 128, -6, -1].map(|c| call!(129, p, 0, record(c).as_ptr())), [0, -6, -1].map(|c| call!(297, p, p, 0, record(c).as_ptr())));
    // From another thread: it speaks for itself only, not for the program.
    let main = call!(186);
    thread::scope(|s| s.spawn(|| {
        let own = call!(186);
        println!("a thread: {:?}", [(297, own, 0), (297, own, -6), (297, main, 0), (297, main, -1), (129, me, 0), (129, me, -1)].map(|(n, to, code)| if n == 297 { call!(297, me, to, 0, record(code).as_ptr()) } else { call!(129, to, 0, record(code).as_ptr()) }));
        call!(297, me, own, 10, record(-1).as_ptr());
        let t = told();
        println!("297 to itself: {} came, on it {}", t.len(), t[0].tid == own);
        call!(297, me, main, 10, record(-1).as_ptr());
        until(1);
        let t = told();
        println!("297 to the first: {} came, on it {}", t.len(), t[0].tid == main);
    }).join().unwrap());
    println!("nobody: {}, no signal: {}, a bad address: {}", call!(129, 99_999_999, 10, record(-1).as_ptr()), call!(129, me, 65, record(-1).as_ptr()), call!(129, me, 10, NOWHERE));
    call!(62, p, 9);
    wait(p);
    until(1);
    say("17, closed", p as i64);
    let p = start(|| unsafe { _exit(3) });
    until(1);
    wait(p);
    say("17, ended", p as i64);
    let p = start(|| ms(5_000));
    ms(20);
    call!(62, p, 19);
    until(1);
    say("17, stopped", p as i64);
    call!(62, p, 18);
    until(1);
    say("17, goes on", p as i64);
    act(17, 0);
    call!(62, p, 9);
    wait(p);
    // What the system sends.
    call!(38, 0, [0i64, 0, 0, 5_000].as_ptr(), 0);
    until(1);
    say("38", me);
    let mut l = [0i32; 2];
    call!(22, l.as_mut_ptr());
    call!(3, l[0]);
    println!("a pipe nobody reads: {}", call!(1, l[1], c"x".as_ptr(), 1));
    say("13", me);
    let f = call!(319, c"".as_ptr(), 0);
    // The limit is for what this prints too, so it goes first.
    call!(160, 1, [100u64, u64::MAX].as_ptr());
    let r = call!(18, f, c"x".as_ptr(), 1, 100);
    call!(160, 1, [u64::MAX, u64::MAX].as_ptr());
    println!("too long: {r}");
    say("25", me);
    // The first one stays.
    let codes = || told().iter().map(|t| (t.sig, t.code)).collect::<Vec<_>>();
    mask(0, bit(10));
    call!(129, me, 10, record(-1).as_ptr());
    call!(62, me, 10);
    mask(1, bit(10));
    println!("two of one: {:?}", codes());
    mask(0, bit(10));
    call!(62, me, 10);
    call!(200, call!(186), 10);
    mask(1, bit(10));
    println!("for the program and for the thread: {:?}", codes());
    thread::scope(|s| for _ in 0..2 { s.spawn(|| { let me = call!(186); call!(200, me, 10); }).join().unwrap(); });
    let t = told();
    println!("two threads: {} {}", t.len(), t.iter().all(|t| t.code == -6) && t[0].tid != t[1].tid);
    // A terminal: Control+C, another size, nobody on the other side any more.
    let p = start(|| {
        call!(112);
        let m = call!(2, c"/dev/ptmx".as_ptr(), 0o2);
        let mut n = 0u32;
        call!(16, m, 0x40045431, [0i32].as_ptr());
        call!(16, m, 0x80045430, &raw mut n);
        let s = std::ffi::CString::new(format!("/dev/pts/{n}")).unwrap();
        call!(2, s.as_ptr(), 0o2);
        catch(1);
        call!(1, m, c"\x03".as_ptr(), 1);
        until(1);
        say("Control+C", 0);
        call!(16, m, 0x5414, [7u16, 9, 0, 0].as_ptr());
        until(1);
        say("another size", 0);
        call!(3, m);
        until(2);
        say("hung up", 0);
    });
    wait(p);
}
fn waiting() {
    let me = call!(39);
    catch(10);
    catch(12);
    let both = bit(10) | bit(12);
    let mut info = [0u64; 16];
    let mut wait_for = |which: u64, t: Option<[i64; 2]>| {
        info = [9; 16];
        let r = call!(128, &raw const which, info.as_mut_ptr(), t.as_ref().map_or(0, |t| t.as_ptr() as u64), 8);
        (r, if r > 0 { line(&Told { sig: info[0] as i32, code: info[1] as i32, a: info[2] as i32, b: (info[2] >> 32) as i32, v: info[3], tid: 0 }, me) } else { String::new() })
    };
    mask(0, both);
    // The thread's own goes first, whatever its number.
    call!(62, me, 10);
    call!(200, call!(186), 12);
    println!("both: {:?}", wait_for(both, Some([0, 0])));
    println!("the other: {:?}", wait_for(both, None));
    println!("none: {:?}", wait_for(both, Some([0, 0])));
    let began = Instant::now();
    println!("none for a while: {:?}, {}", wait_for(both, Some([0, 30 * MS])), (30..3_000).contains(&began.elapsed().as_millis()));
    println!("no times: {} {}", wait_for(both, Some([0, 1_000_000_000])).0, wait_for(both, Some([-1, 0])).0);
    println!("wrong: {} {} {}", call!(128, &raw const both, 0, 0, 4), call!(128, NOWHERE, 0, 0, 8), call!(128, &raw const both, 0, NOWHERE, 8));
    call!(62, me, 10);
    println!("a bad place for the record: {}, and it is used up {}", call!(128, &raw const both, NOWHERE, [0i64, 0].as_ptr(), 8), wait_for(both, Some([0, 0])).0);
    // Ten at once, and in which order they are taken.
    let ten = [1, 2, 3, 4, 5, 7, 8, 10, 11, 31];
    let all = ten.iter().fold(0, |b, s| b | bit(*s));
    mask(0, all);
    for to in [62, 200] {
        for s in ten { call!(to, me, s); }
        println!("ten by {to}: {:?}", ten.map(|_| wait_for(all, Some([0, 0])).0));
    }
    mask(1, all & !both);
    // While it waits. Signals that aren't kept away are the answer too, and don't go to the handler.
    let later = |sig: i32| start(move || { ms(30); call!(62, me, sig); });
    let p = later(10);
    println!("later: {}", wait_for(both, None).0);
    wait(p);
    mask(1, both);
    let p = later(10);
    println!("not kept away: {}, came {}", wait_for(bit(10), None).0, told().len());
    wait(p);
    let p = later(12);
    println!("another one: {}, came {}", wait_for(bit(10), None).0, told().len());
    wait(p);
    let p = later(9);
    let id = make(1, &event(10, 0, 5));
    mask(0, both);
    set(id, 5 * MS, 0);
    call!(62, p, 9);
    wait(p);
    let (r, _) = wait_for(both, None);
    println!("a timer: {r}, code {}, its number {}, value {}", info_code(&info), info[2] as i32 as i64 == id, info[3]);
    // What waits, without taking it.
    let mut bits = 0u64;
    call!(62, me, 10);
    println!("127: {}, only this one {}", call!(127, &raw mut bits, 8), bits == bit(10));
    println!("127, wrong: {} {}", call!(127, &raw mut bits, 9), call!(127, NOWHERE, 8));
    mask(1, both);
    println!("then came {}", told().len());
    // A signal file says the same.
    mask(0, both | bit(17));
    let which = both | bit(17);
    let f = call!(289, -1i64, &raw const which, 8, 0);
    let read = || { let mut b = [0i32; 32]; let n = call!(0, f, b.as_mut_ptr(), 128); (n, b) };
    call!(62, me, 10);
    let (n, b) = read();
    println!("file, 62: {n}, {:?}, from me {}, user {}, rest {:?}", (b[0], b[2]), b[3] as i64 == me, b[4] as i64 == call!(102), &b[5..16]);
    let mut r = [0u32; 32];
    (r[1], r[2], r[4], r[6], r[7]) = (5, -1i32 as u32, me as u32, 77, 1);
    call!(129, me, 10, r.as_ptr());
    let (_, b) = read();
    println!("file, 129: {:?}, error {}, from me {}, value {} {:?}", (b[0], b[2]), b[1], b[3] as i64 == me, b[11], &b[12..14]);
    set(id, MS, MS);
    ms(20);
    let (_, b) = read();
    set(id, 0, 0);
    call!(128, &raw const both, 0, [0i64, 0].as_ptr(), 8);
    println!("file, a timer that rang often: missed {}", b[8] > 5);
    set(id, MS, 0);
    let (_, b) = read();
    println!("file, a timer: {:?}, from {} {}, its number {}, missed {}, value {} {:?}", (b[0], b[2]), b[3], b[4], b[6] as i64 == id, b[8], b[11], &b[12..14]);
    let p = start(|| unsafe { _exit(5) });
    let (_, b) = read();
    println!("file, 17: {:?}, from it {}, status {}", (b[0], b[2]), b[3] == p, b[10]);
    wait(p);
    mask(1, which);
    // The C library's timers that call a function. They need a thread of its own that waits.
    static CALLS: AtomicU64 = AtomicU64::new(0);
    extern "C" fn called(v: u64) { CALLS.fetch_add(v, SeqCst); }
    let mut e = event(0, 2, 7);
    // Kind 2 there: the function lies where the kernel's records have the thread.
    e.to = called as *const () as usize;
    let mut id = std::ptr::null_mut();
    let r = unsafe { (timer_create(1, &e, &mut id), timer_settime(id, 0, &times(5 * MS, 5 * MS), std::ptr::null_mut())) };
    let end = Instant::now() + Duration::from_secs(5);
    while CALLS.load(SeqCst) < 21 && Instant::now() < end { ms(1); }
    println!("a function: {r:?}, three times {}, deleted {}", CALLS.load(SeqCst) >= 21, unsafe { timer_delete(id) });
}
fn info_code(i: &[u64; 16]) -> i32 { i[1] as i32 }

static AT: AtomicU64 = AtomicU64::new(0);
extern "C" fn quiet(_: i32) { for _ in 0..3 { call!(39); } }
/// Goes wrong at a place it notes.
extern "C" fn hurt(_: i32) { unsafe { asm!("lea {a}, [rip + 2f]", "mov [{at}], {a}", "xor ecx, ecx", "mov eax, 1", "xor edx, edx", "2: div ecx", a = out(reg) _, at = in(reg) AT.as_ptr(), out("ecx") _, out("eax") _, out("edx") _) } }
extern "C" fn broke(sig: i32, info: *const u64, all: *const u64) {
    let (code, at, rest) = unsafe { (*info.add(1) as i32, *info.add(2), *info.add(3)) };
    println!("  signal {sig}, code {code}, there {}, zero {}, {rest}", at == AT.load(SeqCst), at == 0);
    // The registers are those of the fault, too.
    if matches!(sig, 4 | 8) { println!("  it was there {}", unsafe { *all.add(21) } == at); }
    unsafe { _exit(0) }
}
fn one(what: &str, f: &dyn Fn()) { println!("{what}"); let p = start(|| { for s in [4, 5, 7, 8, 11] { act(s, broke as *const () as usize); } f(); }); let r = wait(p); if r != "ended with 0" { println!("  {r}"); } }
fn read(at: u64) { AT.store(at, SeqCst); unsafe { (at as *const u8).read_volatile() }; }
fn faults() {
    let map = |prot: u64, flags: u64, f: i64| call!(9, 0, 4096, prot, flags, f, 0) as u64;
    let write = |at: u64| { AT.store(at, SeqCst); unsafe { (at as *mut u8).write_volatile(1) }; };
    one("nothing there", &|| read(0x123));
    one("nothing there, written", &|| write(0x123));
    one("only read, never touched", &|| write(map(1, 0x22, -1) + 5));
    one("only read, touched", &|| { let a = map(1, 0x22, -1); read(a); write(a + 5) });
    one("closed", &|| read(map(0, 0x22, -1) + 5));
    one("the kernel's", &|| read(0xFFFF_FFFF_8000_0000));
    one("past the end of a file", &|| { let f = call!(319, c"".as_ptr(), 0); read(map(3, 1, f) + 5) });
    one("an instruction only the system may use", &|| unsafe { asm!("hlt") });
    one("a stop for a debugger", &|| unsafe { asm!("int3") });
    one("no instruction", &|| unsafe { asm!("lea {a}, [rip + 2f]", "mov [{at}], {a}", "2: ud2", a = out(reg) _, at = in(reg) AT.as_ptr()) });
    one("divided by zero, with another signal waiting", &|| {
        // Both numbers are lower than the fault's, both are of the kind that goes first, and both are for this thread.
        for (s, who) in [(4, hurt as *const () as usize), (5, quiet as *const () as usize)] { unsafe { sigaction(s, &Act { who, mask: [0; 16], flags: 0, own: 0 }, std::ptr::null_mut()); } }
        mask(0, bit(4) | bit(5));
        for s in [4, 5] { call!(200, call!(186), s); }
        mask(1, bit(4) | bit(5));
    });
    one("divided by zero, with a point, the old way", &|| unsafe {
        let how = 0x37Bu16;
        asm!("fldcw [{h}]", "lea {a}, [rip + 2f]", "mov [{at}], {a}", "fld1", "fldz", "fdivp", "2: fwait", h = in(reg) &how, a = out(reg) _, at = in(reg) AT.as_ptr());
    });
    one("divided by zero", &|| unsafe { asm!("lea {a}, [rip + 2f]", "mov [{at}], {a}", "xor ecx, ecx", "mov eax, 1", "xor edx, edx", "2: div ecx", a = out(reg) _, at = in(reg) AT.as_ptr(), out("ecx") _, out("eax") _, out("edx") _) });
}
/// What only a real processor does. QEMU's own, without KVM, takes the first for a page that isn't there and lets the second pass.
fn chip() {
    one("no address", &|| read(1 << 60));
    one("divided by zero, with a point", &|| unsafe {
        let (how, zero, one) = (0x1D80u32, 0f64, 1f64);
        asm!("ldmxcsr [{h}]", "movsd xmm0, [{o}]", "lea {a}, [rip + 2f]", "mov [{at}], {a}", "2: divsd xmm0, [{z}]", h = in(reg) &how, o = in(reg) &one, z = in(reg) &zero, a = out(reg) _, at = in(reg) AT.as_ptr(), out("xmm0") _);
    });
}
/// Where AXIOM says no on purpose.
fn own() {
    println!("clocks: {:?}, {:?}", [3, 4, 5, 6, 11, -2].map(|c| made(c, &event(10, 0, 0))), [8, 9].map(|c| made(c, &event(10, 0, 0))));
    let all: Vec<i64> = (0..33).map(|_| make(1, &event(10, 1, 0))).collect();
    // Linux says so only since October 2026 (141a27750ec3). Before, it gave what was left when this one was turned off.
    set(all[7], 100_000 * MS, 0);
    println!("silent and off: {}, {:?}", set(all[7], 0, 0), left(all[7]));
    println!("the most: {:?} {:?} {}, one place free again: {} {}", all[0], all[31], all[32], call!(226, 5), make(1, &event(10, 1, 0)));
}

/// Waiting until a time so far ahead that it doesn't fit into nanoseconds: an alarm ends it, not the time. And times that aren't any.
fn far() {
    catch(14);
    let zero = 0u32;
    let wait = |way: usize, t: [i64; 2]| {
        call!(38, 0, &raw const *&[0i64, 0, 0, 60_000], 0);
        let r = match way {
            0 => call!(202, &raw const zero, 0x89, 0, &raw const t, 0, ALL),
            1 => call!(202, &raw const zero, 0x189, 0, &raw const t, 0, ALL),
            2 => call!(202, &raw const zero, 0x80, 0, &raw const t),
            3 => call!(23, 0, 0, 0, 0, &raw const t),
            4 => call!(270, 0, 0, 0, 0, &raw const t, 0),
            5 => call!(271, 0, 0, &raw const t, 0, 8),
            6 => call!(230, 1, 1, &raw const t, 0),
            7 => call!(230, 1, 0, &raw const t, 0),
            _ => call!(35, &raw const t, 0),
        };
        call!(38, 0, &raw const *&[0i64; 4], 0);
        (r, told().len())
    };
    for (i, name) in ["a number, until", "a number, until by the clock", "a number, for", "select", "pselect", "ppoll", "sleep until", "sleep for", "nanosleep"].iter().enumerate() {
        // The third runs over when it is counted in nanoseconds, and is a moment after 1970 then.
        println!("{name}: far {:?}, no time {:?}", [[i64::MAX, 0], [9223372036, 854_775], [18_446_744_074, 0]].map(|t| wait(i, t)), [[-1, 0], [0, -1]].map(|t| wait(i, t)));
    }
    println!("too many small ones: {:?}", [0, 1, 2, 4, 5, 6, 7, 8].map(|i| wait(i, [0, 1_000_000_000]).0));
    // `select` adds the whole seconds among the small ones first, also those below nothing.
    println!("select, odd: {:?}", [[-1, 1_050_000], [1, -1_000_000], [1, -1_000_001], [0, 2_000_000 - 1_950_000], [i64::MAX, 1_000_000]].map(|t| wait(3, t)));
    // Timers: far away first, and near first and then far away. `t` is what to ring every, and when first, in seconds and small ones.
    // Two that ring with one signal at the same moment may ring once, so each has its own.
    catch(10);
    let (timer, file) = (make(1, &event(10, 0, 0)), call!(283, 1, 0o4000));
    for t in [[0, 0, i64::MAX, 0], [0, 0, 18_446_744_074, 0], [i64::MAX, 0, 0, 10_000], [18_446_744_074, 0, 0, 10_000]] {
        let small = [t[0], t[1], t[2], t[3] * 1000];
        let set = [call!(38, 0, &raw const t, 0), call!(223, timer, 0, &raw const small, 0), call!(286, file, 0, &raw const small, 0)];
        for _ in 0..4 { call!(35, &raw const *&[0i64, 20_000_000], 0); }
        let mut n = 0u64;
        println!("timers {t:?}: {set:?}, rang {}, {} {n}", told().len(), call!(0, file, &raw mut n, 8));
        call!(38, 0, &raw const *&[0i64; 4], 0);
    }
}
fn main() {
    for a in std::env::args().skip(1) {
        if a == "after" { return after(); }
        println!("== {a}");
        let p = start(|| { match a.as_str() { "making" => making(), "setting" => setting(), "ringing" => ringing(), "who" => who(), "waiting" => waiting(), "far" => far(), "faults" => faults(), "chip" => chip(), "own" => own(), _ => panic!("no such part") } unsafe { _exit(0) } });
        println!("{}", wait(p));
    }
}
