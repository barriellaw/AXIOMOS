//! One program as the keyboard and screen of another: both ends of pseudo-terminals. Nothing in it knows about AXIOM. A test
//! runs it on this computer too and compares, so it prints facts, and no numbers that depend on what else is open. It runs the
//! parts that it is given the names of.
use std::{fs, os::unix::fs::MetadataExt, sync::atomic::{AtomicU32, Ordering::SeqCst}, time::{Duration, Instant}};

unsafe extern "C" { fn syscall(n: i64, ...) -> i64; fn signal(n: i32, h: usize) -> usize; fn fork() -> i32; fn _exit(c: i32) -> !; fn __errno_location() -> *mut i32; }
/// The answer, or the error's number below 0.
macro_rules! call { ($n:expr $(, $a:expr)*) => {{ let r = unsafe { syscall($n $(, $a as u64)*) }; if r < 0 { -unsafe { *__errno_location() } as i64 } else { r } }} }

const RW: u64 = 2;
/// Opening it doesn't make it the program's own terminal.
const NOT_MINE: u64 = 0o400;
const LATER: u64 = 0o4000;
const GET: u64 = 0x5401;
const SET: u64 = 0x5402;
const TAKE: u64 = 0x540E;
const GROUP: u64 = 0x540F;
const SET_GROUP: u64 = 0x5410;
const SIZE: u64 = 0x5413;
const SET_SIZE: u64 = 0x5414;
const WAITING: u64 = 0x541B;
const GIVE_UP: u64 = 0x5422;
const SESSION: u64 = 0x5429;
const FORGET: u64 = 0x540B;
const UNPRINTED: u64 = 0x5411;
const NUMBER: u64 = 0x80045430;
const LOCK: u64 = 0x40045431;
const OTHER_END: u64 = 0x5441;

fn open(p: &str, flags: u64) -> i64 { let p = [p.as_bytes(), b"\0"].concat(); call!(2, p.as_ptr(), flags, 0) }
fn close(fd: i64) -> i64 { call!(3, fd) }
fn put(fd: i64, s: impl AsRef<[u8]>) -> i64 { call!(1, fd, s.as_ref().as_ptr(), s.as_ref().len()) }
/// The same for keys: Linux deals with those a moment later.
fn keys(fd: i64, s: impl AsRef<[u8]>) -> i64 { let n = put(fd, s); rest(); n }
/// What a read gives, or the error.
fn get(fd: i64) -> String { let mut b = [0u8; 8192]; let n = call!(0, fd, b.as_mut_ptr(), 8192); if n < 0 { format!("error {}", -n) } else { format!("{:?}", String::from_utf8_lossy(&b[..n as usize])) } }
fn ask(fd: i64, what: u64) -> (i64, u32) { let mut v = 99u32; (call!(16, fd, what, &raw mut v), v) }
fn tell(fd: i64, what: u64, v: u32) -> i64 { call!(16, fd, what, &raw const v) }
/// What poll says at once.
fn ready(fd: i64) -> String { let mut p = [fd as u32, 0x5]; let n = call!(7, p.as_mut_ptr(), 1, 0); format!("{n}:{:x}", p[1] >> 16) }
fn size(fd: i64) -> String { let mut v = [9u16; 4]; let r = call!(16, fd, SIZE, v.as_mut_ptr()); format!("{r} {}x{} {}x{}", v[0], v[1], v[2], v[3]) }
fn set_size(fd: i64, r: u16, c: u16) -> i64 { call!(16, fd, SET_SIZE, [r, c, 7, 8].as_ptr()) }
/// Changes the letters' way through: `off` is taken out of the local modes.
fn modes(fd: i64, off: u32) -> i64 { let mut m = [0u8; 60]; call!(16, fd, GET, m.as_mut_ptr()); let l = u32::from_le_bytes(m[12..16].try_into().unwrap()) & !off; m[12..16].copy_from_slice(&l.to_le_bytes()); call!(16, fd, SET, m.as_ptr()) }
const LINES: u32 = 2;
const ECHO: u32 = 8;
/// A new one, unlocked, with the path of its other end.
fn pair() -> (i64, String) { let m = open("/dev/ptmx", RW | NOT_MINE | LATER); tell(m, LOCK, 0); (m, format!("/dev/pts/{}", ask(m, NUMBER).1)) }
fn rest() { std::thread::sleep(Duration::from_millis(60)); }

fn opening() {
    let m = open("/dev/ptmx", RW | NOT_MINE | LATER);
    let (r, n) = ask(m, NUMBER);
    let path = format!("/dev/pts/{n}");
    println!("made: {}, number {r}, there: {}, locked: {}", m > 0, fs::exists(&path).unwrap(), open(&path, RW | NOT_MINE));
    println!("before the other end was ever open: read {}, ready {}, write {}", get(m), ready(m), keys(m, "early\n"));
    println!("echo of that: {}", get(m));
    println!("unlock {}, lock what is no end: {}", tell(m, LOCK, 0), tell(1, LOCK, 0));
    let s = open(&path, RW | NOT_MINE);
    let by_path = fs::metadata(&path).unwrap();
    let by_number = fs::metadata(format!("/proc/self/fd/{s}")).unwrap();
    println!("other end: {}, same file by path and number: {}, device {:x}, kind {:o}", s > 0, (by_path.ino(), by_path.dev(), by_path.rdev()) == (by_number.ino(), by_number.dev(), by_number.rdev()), by_path.rdev() - n as u64, by_path.mode() & 0o170000);
    println!("its name: {}, the first end's: {:?}, device {:x}", fs::read_link(format!("/proc/self/fd/{s}")).unwrap().to_str() == Some(&path), fs::read_link(format!("/proc/self/fd/{m}")).unwrap(), fs::metadata("/dev/ptmx").unwrap().rdev());
    println!("listed: {}", fs::read_dir("/dev/pts").unwrap().flatten().any(|e| e.file_name().to_str() == Some(&n.to_string())));
    println!("number and lock at the other end: {} {}", ask(s, NUMBER).0, tell(s, LOCK, 0));
    println!("read early: {}", get(s));
    let shut = open("/dev/ptmx", RW | NOT_MINE);
    println!("other end of a locked one: {}", call!(16, shut, OTHER_END, RW | NOT_MINE));
    let name = [path.as_bytes(), b"\0"].concat();
    println!("deleting, moving and linking it work: {} {} {}", call!(87, name.as_ptr()) == 0, call!(82, name.as_ptr(), c"/tmp/terms-moved".as_ptr()) == 0, call!(86, name.as_ptr(), c"/tmp/terms-linked".as_ptr()) == 0);
    let two = pair();
    println!("a second one has another number: {}", two.1 != path);
    let by_first = call!(16, two.0, OTHER_END, RW | NOT_MINE);
    println!("other end by the first: {}, name {}, at the other end: {}", by_first > 0, fs::read_link(format!("/proc/self/fd/{by_first}")).unwrap().to_str() == Some(&two.1), call!(16, by_first, OTHER_END, RW));
    println!("closed: {} {}, gone: {}", close(two.0), get(by_first), !fs::exists(&two.1).unwrap());
    println!("seek {} {}", call!(8, m, 0, 0), call!(8, s, 0, 0));
}
fn talking() {
    let (m, path) = pair();
    let s = open(&path, RW | NOT_MINE | LATER);
    println!("nothing: {} {}, ready {} {}", get(m), get(s), ready(m), ready(s));
    println!("print {}: ready {}, waiting {:?}, {}", put(s, "hello\n"), ready(m), ask(m, WAITING), get(m));
    println!("type {}: {}, half a line: {}", keys(m, "ab"), get(m), get(s));
    println!("the rest {}: ready {}, waiting {:?}, {}, screen {}", keys(m, "c\r"), ready(s), ask(s, WAITING), get(s), get(m));
    println!("rub out {}: {}, {}", keys(m, "xy\x7fz\n"), get(s), get(m));
    println!("two lines {}: {} {} {}", keys(m, "1\n2\n"), get(s), get(s), get(s));
    get(m);
    println!("end {}: ready {}, {} {}", keys(m, "\x04"), ready(s), get(s), get(s));
    println!("modes at the first end: {}, letters: {} {}, {}", modes(m, LINES | ECHO), keys(m, "q"), get(s), get(m));
    modes(m, 0);
    let (m, path) = pair();
    let s = open(&path, RW | NOT_MINE | LATER);
    println!("half a line {}: {}, without lines {}: ready {}, {}", keys(m, "part"), get(s), modes(s, LINES), ready(s), get(s));
    let (m, path) = pair();
    let s = open(&path, RW | NOT_MINE | LATER);
    let (long, mut got, mut b) = ("l".repeat(5000) + "\n", 0, [0u8; 8192]);
    modes(s, ECHO);
    let mut sent = 0;
    while sent < long.len() { let n = put(m, &long[sent..]); if n <= 0 { break; } sent += n as usize; }
    rest();
    let n = call!(0, s, b.as_mut_ptr(), 8192);
    if n > 0 { got = n; }
    println!("a line of 5000: {got}, ends with its end: {}, then {}", b[got as usize - 1] == b'\n', get(s));
}
/// Without line editing: how many letters a read waits for, and how many tenths of a second.
fn letters(fd: i64, least: u8, tenths: u8) -> i64 { let mut m = [0u8; 60]; call!(16, fd, GET, m.as_mut_ptr()); (m[12], m[17 + 6], m[17 + 5]) = (m[12] & !(LINES | ECHO) as u8, least, tenths); call!(16, fd, SET, m.as_ptr()) }
fn typing() {
    let (m, path) = pair();
    let s = open(&path, RW | NOT_MINE | LATER);
    println!("an end between lines {}: {} {} {} {}", keys(m, "one\n\x04two\n"), get(s), get(s), get(s), get(s));
    println!("an end inside a line {}: {} {} {}", keys(m, "ab\x04cd\n"), get(s), get(s), get(s));
    println!("two ends {}: ready {}, waiting {:?}, {} {} {}", keys(m, "\x04\x04"), ready(s), ask(s, WAITING), get(s), get(s), get(s));
    let mut two = [0u8; 2];
    println!("an end just after a full read {}: {}, {}", keys(m, "ab\x04"), call!(0, s, two.as_mut_ptr(), 2), get(s));
    get(m);
    println!("typed ahead of Control+C {}: {}, screen {}", keys(m, "ahead\nhalf\x03"), get(s), get(m));
    println!("Control+\\ {}: screen {}, then {} {}", keys(m, "\x1c"), get(m), keys(m, "x\n"), get(s));
    get(m);
    println!("forget what was typed {}: {} {}", keys(m, "left\nha"), call!(16, s, FORGET, 0), get(s));
    println!("the rest of that line {}: {}", keys(m, "lf\n"), get(s));
    println!("forget both {}: {} {}, neither: {}, still to print: {:?}", keys(m, "left\n"), call!(16, s, FORGET, 2), get(s), call!(16, s, FORGET, 7), ask(s, UNPRINTED));
    let s = open(&path, RW | NOT_MINE);
    println!("wait for nothing {}: {}", letters(s, 0, 0), get(s));
    let before = Instant::now();
    println!("for two tenths {}: {}, waited {}", letters(s, 0, 2), get(s), (150..1500).contains(&before.elapsed().as_millis()));
    println!("with a letter there {}: {}", keys(m, "k"), get(s));
}
/// Without a free number for the file nothing may happen to the terminal.
fn numbers() {
    println!("ended with {:x}", other(|| {
        call!(112);
        let (m, path) = pair();
        // Not more than there are at least; without a limit of its own this would take long here.
        let mut limit = [0u64; 2];
        call!(97, 7, limit.as_mut_ptr());
        limit[0] = limit[0].min(1024);
        call!(160, 7, limit.as_ptr());
        let mut all = vec![];
        let last = loop { let f = call!(32, 0); if f < 0 { break f; } all.push(f); };
        println!("no more: {last}, by name {}, by the first end {}, a new one {}", open(&path, RW), call!(16, m, OTHER_END, RW), open("/dev/ptmx", RW));
        println!("the first end: {} {}", ready(m), get(m));
        for f in all { close(f); }
        println!("mine: {}, by name again: {}, and now: {}", mine(), open(&path, RW) > 0, mine());
    }));
}
fn sizes() {
    let (m, path) = pair();
    let s = open(&path, RW | NOT_MINE | LATER);
    println!("size at first: {} {}", size(m), size(s));
    println!("set {}: {} {}, at the other end {}: {}", set_size(m, 30, 100), size(m), size(s), set_size(s, 31, 101), size(m));
    println!("what only a terminal has: {} {}", call!(16, open("/dev/null", RW), SET_SIZE, [0u16; 4].as_ptr()), size(open("/dev/null", RW)));
}
fn closing() {
    let (m, path) = pair();
    let s = open(&path, RW | NOT_MINE);
    let s2 = call!(32, s);
    println!("one of two: {} {}", { put(s, "last"); close(s) }, ready(m));
    println!("both: {}, ready {}, {}, {}, ready {}", close(s2), ready(m), get(m), get(m), ready(m));
    println!("write without anybody: {}", keys(m, "x"));
    get(m);
    let s = open(&path, RW | NOT_MINE | LATER);
    println!("open again: {}, ready {}, {}", s > 0, ready(m), get(m));
    keys(m, "\x15left\n");
    rest();
    println!("first end closed: {}, ready {}, {} {}, write {}, ready {}", close(m), ready(s), get(s), get(s), put(s, "x"), ready(s));
    println!("asking then: {} {} {}, open again {}", size(s), ask(s, GROUP).0, modes(s, 0), open(&path, RW | NOT_MINE));
}
static STEPS: AtomicU32 = AtomicU32::new(0);
/// Until nothing has gone on for a while, after something did: then the others wait in the kernel.
fn stuck() { let mut last = 0; loop { std::thread::sleep(Duration::from_millis(250)); let now = STEPS.load(SeqCst); if now != 0 && now == last { break; } last = now; } STEPS.store(0, SeqCst); }
fn step() { STEPS.fetch_add(1, SeqCst); }
fn waiting_while_it_closes() {
    let (m, path) = pair();
    let s = open(&path, RW | NOT_MINE);
    let t = std::thread::spawn(move || { step(); let a = get(s); format!("{a} {}", get(s)) });
    stuck();
    close(m);
    println!("reading: {}", t.join().unwrap());
    let (m, path) = pair();
    let s = open(&path, RW | NOT_MINE);
    let t = std::thread::spawn(move || { let mut n = 0; loop { step(); let r = put(s, [b'x'; 5000]); if r < 5000 { return format!("{} {}", n > 1000, if r < 0 { r } else { put(s, "x") }); } n += r; } });
    stuck();
    close(m);
    println!("printing: {}", t.join().unwrap());
    let (m, path) = pair();
    call!(72, m, 4, RW);
    let t = std::thread::spawn(move || { step(); format!("{} {}", get(m), get(m)) });
    stuck();
    let s = open(&path, RW | NOT_MINE);
    put(s, "x");
    close(s);
    println!("the first end waited from before it was open: {}", t.join().unwrap());
}
fn control(ep: i64, fd: i64, want: u32) { let e = [want, fd as u32, 0]; call!(233, ep, 1, fd, e.as_ptr()); }
fn wait(ep: i64, ms: i64) -> String { let mut e = [0u32; 12]; let n = call!(232, ep, e.as_mut_ptr(), 4, ms); if n <= 0 { format!("{n}") } else { format!("{:x}", e[0]) } }
fn filling() {
    let (m, path) = pair();
    let s = open(&path, RW | NOT_MINE | LATER);
    let (em, es) = (call!(291, 0), call!(291, 0));
    control(em, m, 5 | 1 << 31);
    control(es, s, 5 | 1 << 31);
    println!("edges at first: {} {}, again {} {}", wait(em, 0), wait(es, 0), wait(em, 0), wait(es, 0));
    println!("printed {}: {}, again {}, more {}: {}", put(s, "a"), wait(em, 100), wait(em, 0), put(s, "b"), wait(em, 100));
    println!("typed {}: {}, again {}", keys(m, "c\n"), wait(es, 100), wait(es, 0));
    get(m);
    get(s);
    let fill = |fd| { let mut n = 0; loop { let r = put(fd, [b'x'; 1000]); if r < 0 { return (n > 2000, r); } n += r; } };
    (wait(em, 0), wait(es, 0));
    println!("printed until full: {:?}, ready {}", fill(s), ready(s));
    // Nobody asked while it was full, so only a count of what was taken can tell.
    while !get(m).starts_with("error") {}
    println!("room again: {}, ready {}", wait(es, 100), ready(s));
    modes(s, LINES | ECHO);
    (wait(em, 0), wait(es, 0));
    println!("typed until full: {:?}, ready {}", fill(m), ready(m));
    while !get(s).starts_with("error") {}
    rest();
    while !get(s).starts_with("error") {}
    println!("room again: {}, ready {}", wait(em, 100), ready(m));
}

static CAME: [AtomicU32; 32] = [const { AtomicU32::new(0) }; 32];
extern "C" fn came(n: i32) { CAME[n as usize].fetch_add(1, SeqCst); }
/// Which of the signals about terminals came since the last time.
fn signals() -> String { rest(); [1, 2, 3, 18, 28].iter().filter(|n| CAME[**n].swap(0, SeqCst) > 0).map(|n| n.to_string()).collect::<Vec<_>>().join("+") }
/// Another program does it, and this one goes on when it has ended.
fn other(f: impl FnOnce()) -> i32 { let p = start(f); let mut s = 0i32; call!(61, p, &raw mut s, 0, 0); s }
fn start(f: impl FnOnce()) -> i32 { let p = unsafe { fork() }; if p == 0 { f(); unsafe { _exit(7) } } p }
/// A line between two programs: one says that it is ready, the other waits for that.
fn line() -> [i64; 2] { let mut p = [0i32; 2]; call!(22, p.as_mut_ptr()); [p[0] as i64, p[1] as i64] }
fn say(l: [i64; 2]) { put(l[1], "r"); }
fn hear(l: [i64; 2]) { let mut b = 0u8; call!(0, l[0], &raw mut b, 1); }
/// Until this signal came, but not for ever.
fn until(n: usize) { for _ in 0..600 { if CAME[n].load(SeqCst) > 0 { return; } std::thread::sleep(Duration::from_millis(5)); } }
fn mine() -> i64 { let t = open("/dev/tty", RW); if t > 0 { close(t); 0 } else { t } }
fn owning() {
    for n in [1, 2, 3, 18, 28] { unsafe { signal(n, came as *const () as usize); } }
    // Not to be stopped for changing a terminal from the back, as shells do.
    unsafe { signal(22, 1); }
    let (m, path) = pair();
    println!("group and session of one that nobody has: {:?} {}", ask(m, GROUP), ask(m, SESSION).0);
    println!("not a leader: {}", { let s = open(&path, RW | NOT_MINE); let r = call!(16, s, TAKE, 0); close(s); if r == 0 { "yes" } else { "no" } });
    println!("ended with {:x}", other(|| {
        let me = call!(112);
        println!("new session: {}, terminal {}", me > 0, mine());
        let s = open(&path, RW | NOT_MINE);
        println!("opened, but not as mine: {}, group {}, session {}", mine(), ask(s, GROUP).0, ask(s, SESSION).0);
        println!("take {}: {}, group is mine: {}, session is mine: {}", call!(16, s, TAKE, 0), mine(), ask(s, GROUP) == (0, me as u32), ask(s, SESSION) == (0, me as u32));
        println!("seen from the first end: group is mine {}, session is mine {}", ask(m, GROUP) == (0, me as u32), ask(m, SESSION) == (0, me as u32));
        println!("Control+C {}: {}, Control+\\ {}: {}", keys(m, "\x03"), signals(), keys(m, "\x1c"), signals());
        println!("size {}: {}, the same size {}: {:?}", set_size(m, 40, 90), signals(), set_size(m, 40, 90), signals());
        let p = pair();
        let two = open(&p.1, RW);
        println!("a second terminal isn't mine: {}, take it: {}", ask(two, SESSION).0, call!(16, two, TAKE, 0));
        println!("another session wants it: {:x}", other(|| { call!(112); println!("  {} {}, by opening: {} {}, given up {}", call!(16, s, TAKE, 0), mine(), open(&path, RW) > 0, mine(), call!(16, s, GIVE_UP, 0)); }));
        println!("another group in front: {:x}", other(|| {
            call!(109, 0, 0);
            println!("  {}: {}", tell(s, SET_GROUP, call!(39) as u32), { keys(m, "\x03"); signals() });
        }));
        println!("the first group heard nothing: {:?}", signals());
        println!("groups that can't be in front: {} {} {}", { let parent = call!(110); tell(s, SET_GROUP, call!(121, parent) as u32) }, tell(s, SET_GROUP, 0x7FFF_FFF0), tell(s, SET_GROUP, -5i32 as u32));
        println!("back {}: give up {}, {}, {}", tell(s, SET_GROUP, me as u32), call!(16, s, GIVE_UP, 0), signals(), mine());
        println!("asking then: {} {}, twice {}", ask(s, GROUP).0, tell(s, SET_GROUP, me as u32), call!(16, s, GIVE_UP, 0));
        println!("open takes it: {}, {}", open(&p.1, RW) > 0, mine());
        println!("its first end closes {}: {}, {}", close(p.0), signals(), mine());
    }));
    println!("closed here too: {}", close(m));
}
fn leaving() {
    for n in [1, 2, 3, 18, 28] { unsafe { signal(n, came as *const () as usize); } }
    unsafe { signal(22, 1); }
    let last = line();
    println!("two groups when it closes: {:x}", other(|| {
        call!(112);
        let p = pair();
        println!("  only for writing: {} {}", open(&p.1, 1) > 0, mine());
        let s = open(&p.1, RW);
        let (ready, look, looked) = (line(), line(), line());
        let front = start(|| {
            call!(109, 0, 0); tell(s, SET_GROUP, call!(39) as u32); close(p.0); say(ready);
            hear(look); println!("  in front: {:?}, {}", signals(), mine()); say(looked);
            until(1); put(last[1], signals());
        });
        hear(ready);
        let back = start(|| { call!(109, 0, 0); close(p.0); say(ready); hear(look); println!("  behind: {:?}, {}", signals(), mine()); say(looked); });
        hear(ready);
        println!("  the leader {}: {}", close(p.0), signals());
        say(look); hear(looked); say(look); hear(looked);
        call!(61, back, 0, 0, 0);
        assert!(front > 0);
    }));
    close(last[1]);
    println!("in front, when the leader has ended: {}", get(last[0]));
    let (told, go) = (line(), line());
    let next = pair();
    println!("one after the other: {:x}", other(|| {
        call!(112);
        let p = pair();
        let s = open(&p.1, RW);
        let ready = line();
        start(|| { call!(109, 0, 0); tell(s, SET_GROUP, call!(39) as u32); CAME[1].store(0, SeqCst); close(p.0); say(ready); hear(go); put(told[1], format!("{:?}", signals())); });
        hear(ready);
        println!("  the first closes {}: {}, the next is mine: {} {}", close(p.0), signals(), open(&next.1, RW) > 0, mine());
    }));
    say(go);
    close(told[1]);
    println!("who was in front of the first hears {}", get(told[0]));
    close(next.0);
    let (m, path) = pair();
    let (ready, told) = (line(), line());
    let p = start(|| {
        call!(112);
        let s = open(&path, RW);
        start(|| { CAME[1].store(0, SeqCst); say(ready); until(1); let t = format!("who stays hears {}, terminal {}, writes {}", signals(), mine(), put(s, "still here\n")); put(told[1], t); });
        hear(ready);
    });
    call!(61, p, 0, 0, 0);
    close(told[1]);
    println!("the leader ended: {}", get(told[0]));
    println!("the first end: {} {}", get(m), { rest(); get(m) });
}
/// A signal read as a file says which program ended, and how.
fn ended() {
    let m = 1u64 << 16;
    call!(14, 0, &raw const m, 0, 8);
    let f = call!(289, -1i64, &raw const m, 8, LATER);
    for how in [0, 7, 9] {
        let p = start(|| if how == 9 { let me = call!(39); call!(62, me, 9); } else { unsafe { _exit(how) } });
        rest();
        let mut b = [0u32; 32];
        println!("{how}: read {}, signal {}, code {}, that program {}, status {}", call!(0, f, b.as_mut_ptr(), 128), b[0], b[2], b[3] == p as u32, b[10]);
        call!(61, p, 0, 0, 0);
    }
}
fn main() {
    for a in std::env::args().skip(1) {
        println!("== {a}");
        match a.as_str() {
            "opening" => opening(), "talking" => talking(), "closing" => closing(), "waiting" => waiting_while_it_closes(), "filling" => filling(), "typing" => typing(), "numbers" => numbers(),
            "sizes" => sizes(), "owning" => owning(), "leaving" => leaving(), "ended" => ended(), _ => panic!("no such part"),
        }
    }
}
