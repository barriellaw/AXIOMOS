//! What a program may have, and what it hears when it has all of that. Nothing in it knows about AXIOM. A test runs it on this computer too and
//! compares, so it prints facts, and no numbers that depend on the computer: each part sets its own limits first. `others` is only for AXIOM, because
//! elsewhere a limit on programs counts everything a person runs. `limit PROGRAM WHICH NUMBER` sets one for another program,
//! and `with WHICH NUMBER PROGRAM ARGUMENTS...` for the one it starts. `fill` makes programs until there are no more, and stays.
//! A script instead of a part has the parts in it: so the kernel can start this in the place of the shell.
use std::{ffi::CString, fs, sync::atomic::{AtomicU32, Ordering::SeqCst}};

#[repr(C)]
struct Act { who: usize, mask: [u64; 16], flags: i32, own: usize }
unsafe extern "C" { fn syscall(n: i64, ...) -> i64; fn sigaction(n: i32, new: *const Act, old: *mut Act) -> i32; fn fork() -> i32; fn _exit(c: i32) -> !; fn __errno_location() -> *mut i32; }
/// The answer, or the error's number below 0.
macro_rules! call { ($n:expr $(, $a:expr)*) => {{ let r = unsafe { syscall($n $(, $a as u64)*) }; if r < 0 { -unsafe { *__errno_location() } as i64 } else { r } }} }

static CAME: AtomicU32 = AtomicU32::new(0);
extern "C" fn came(n: i32) { CAME.store(n as u32, SeqCst); }
fn act(sig: i32, who: usize) { unsafe { sigaction(sig, &Act { who, mask: [0; 16], flags: 0, own: 0 }, std::ptr::null_mut()); } }
/// The signal that came since the last question.
fn signal() -> u32 { CAME.swap(0, SeqCst) }
fn set(which: u32, now: u64, most: u64) -> i64 { call!(160, which, [now, most].as_ptr()) }
fn get(which: u32) -> [u64; 2] { let mut l = [0; 2]; call!(97, which, l.as_mut_ptr()); l }
fn start(f: impl FnOnce()) -> i32 { let p = unsafe { fork() }; if p == 0 { f(); unsafe { _exit(7) } } p }
fn wait(p: i32) -> String { let mut s = 0i32; match call!(61, p, &raw mut s, 0, 0) { n if n < 0 => format!("error {}", -n), _ if s & 127 == 0 => format!("ended with {}", s >> 8 & 255), _ => format!("closed by {}", s & 127) } }
const NONE: u64 = u64::MAX;
const NOWHERE: u64 = 1;

fn numbers() {
    println!("beyond the last: {} {} {}", call!(97, 16, [0u64; 2].as_mut_ptr()), set(16, 1, 1), call!(97, -1i64, [0u64; 2].as_mut_ptr()));
    println!("bad addresses: {} {} {} {}", call!(97, 7, NOWHERE), call!(160, 7, NOWHERE), call!(160, 16, NOWHERE), call!(302, 0, 7, NOWHERE, 0));
    println!("nothing asked: {}, beyond the last {}", call!(302, 0, 7, 0, 0), call!(302, 0, 16, 0, 0));
    let nobody = 99_999_999;
    println!("nobody: {} {} {} {}", call!(302, nobody, 7, 0, 0), call!(302, nobody, 16, 0, 0), call!(302, -1i64, 7, 0, 0), call!(302, nobody, 7, NOWHERE, 0));
    println!("lower above upper: {}", set(7, 5, 4));
    println!("set: {}, then {:?}", set(7, 100, 200), get(7));
    println!("up: {} {}, more than the upper: {} {}, still {:?}", set(7, 200, 200), set(7, 50, 200), set(7, 50, 201), set(7, 201, 201), get(7));
    let mut old = [0u64; 2];
    println!("both at once: {}, before {old:?}", call!(302, 0, 7, [60u64, 150].as_ptr(), old.as_mut_ptr()));
    println!("a bad address for what was: {}, and now {:?}", call!(302, 0, 7, [61u64, 150].as_ptr(), NOWHERE), get(7));
    // One that nothing holds anybody to is kept all the same.
    println!("another: {} {:?}, {} {:?}", set(5, 5 << 20, 6 << 20), get(5), set(4, 0, 0), get(4));
    // A child has them, what it starts has them, and what it sets is its own.
    let p = start(|| { println!("a child has {:?}", get(7)); set(7, 10, 20); let me = fs::read_link("/proc/self/exe").unwrap(); let me = CString::new(me.to_str().unwrap()).unwrap(); call!(59, me.as_ptr(), [me.as_ptr(), c"told".as_ptr(), std::ptr::null()].as_ptr(), [std::ptr::null::<u8>()].as_ptr()); });
    println!("it {}, and here {:?}", wait(p), get(7));
    std::thread::spawn(|| set(7, 70, 140)).join().unwrap();
    println!("a thread set {:?}", get(7));
    let mut l = [0i32; 2];
    call!(22, l.as_mut_ptr());
    let p = start(|| { call!(0, l[0], &raw mut old, 1); println!("somebody set mine: {:?}", get(7)); });
    println!("for another: {} {}", call!(302, p, 7, [30u64, 40].as_ptr(), 0), call!(302, p, 7, 0, old.as_mut_ptr()));
    // Both would print at once: this one waits until the other has.
    let (went, ended) = (call!(1, l[1], c"x".as_ptr(), 1), wait(p));
    println!("{old:?} {went}");
    println!("{ended}, and after its end {}", call!(302, p, 7, 0, old.as_mut_ptr()));
}
/// Numbers as high as AXIOM has them.
fn high() {
    set(7, 4096, 4096);
    let null = call!(2, c"/dev/null".as_ptr(), 0, 0);
    println!("high: {} {} {}", call!(33, null, 4095), call!(33, null, 4096), call!(72, null, 0, 4000));
    let many = vec![[-1i32, 1]; 4097];
    println!("poll: {} {}", call!(7, many.as_ptr(), 4096, 0), call!(7, many.as_ptr(), 4097, 0));
    let mut select = |n: u64| { let mut bits = vec![0u64; 1024]; bits[63] = 1 << 63; let r = call!(23, n, bits.as_mut_ptr(), 0, 0, [0u64; 2].as_ptr()); (r, bits[63] == 1 << 63) };
    println!("select: {:?} {:?}", select(4096), select(65536));
}
fn files() {
    wait(start(high));
    let name = format!("/tmp/limits-files-{}", call!(39));
    fs::write(&name, "kept").unwrap();
    let other = CString::new(format!("{name}-new")).unwrap();
    let path = CString::new(name.clone()).unwrap();
    call!(436, 3, u32::MAX, 0);
    let null = || call!(2, c"/dev/null".as_ptr(), 0, 0);
    let f = null();
    set(7, 10, 20);
    println!("33: {} {} {}, 292: {}, onto itself {}", call!(33, f, 9), call!(33, f, 10), call!(33, 10, 5), call!(292, f, 10, 0), call!(33, f, f));
    println!("from: {} {} {}", call!(72, f, 0, 9), call!(72, f, 0, 10), call!(72, f, 0, -1i64));
    let got: Vec<i64> = std::iter::repeat_with(|| call!(32, f)).take(8).collect();
    println!("until there are no more: {got:?}");
    let mut two = [0i32; 2];
    println!("pipe {}, sockets {}, a file {}, 290 {}, 291 {}, 319 {}", call!(22, two.as_mut_ptr()), call!(53, 1, 1, 0, two.as_mut_ptr()), null(), call!(290, 0, 0), call!(291, 0), call!(319, c"x".as_ptr(), 0));
    // Neither made nor emptied.
    println!("made: {} {}; emptied: {}, {} bytes", call!(2, other.as_ptr(), 0o101, 0o600), call!(21, other.as_ptr(), 0), call!(2, path.as_ptr(), 0o1001, 0), fs::metadata(&name).unwrap().len());
    println!("not there {}, and a bad address {}", call!(2, c"/nowhere/x".as_ptr(), 0, 0), call!(2, NOWHERE, 0, 0));
    call!(3, 9);
    println!("one left: pipe {}, then {}, and 9 is {}", call!(22, two.as_mut_ptr()), null(), call!(3, 9));
    println!("a pipe to a bad address {}, 8 and 9 are {} {}", { call!(3, 8); call!(22, NOWHERE) }, call!(3, 8), call!(3, 9));
    // Below what is in use. High numbers go on, and low ones that are free are still given.
    set(7, 5, 20);
    println!("in use above: {} {} {}", call!(0, 7, two.as_mut_ptr(), 1), call!(72, 7, 1, 0), call!(33, 7, 7));
    println!("new: {} {}, onto one below {} {}", call!(32, f), null(), call!(33, 7, 4), call!(33, 7, 6));
    call!(3, 4);
    println!("one below is free: {} {}", null(), null());
    let many = [[7i32, 1]; 8];
    println!("poll: {} {} {}", call!(7, many.as_ptr(), 5, 0), call!(7, many.as_ptr(), 6, 0), call!(7, many.as_ptr(), u32::MAX, 0));
    let mut bits = [1u64 << 7, 0, 0, 0, 0, 0, 0, 0];
    println!("select: {} {}", call!(23, 8, bits.as_mut_ptr(), 0, 0, [0u64; 2].as_ptr()), call!(23, -1i64, 0, 0, 0, [0u64; 2].as_ptr()));
    // Somebody waits for an answer, and stays.
    let at = { let mut a = *b"\x01\0\0limits-0000000000"; let n = format!("{:010}", call!(39)); a[10..20].copy_from_slice(n.as_bytes()); a };
    set(7, 20, 20);
    let (l, c) = (call!(41, 1, 1, 0), call!(41, 1, 1, 0));
    println!("a socket: {} {}", call!(49, l, at.as_ptr(), 20), call!(50, l, 1));
    // Not only when there is somebody. Otherwise this would wait for ever.
    set(7, 3, 20);
    call!(37, 5);
    println!("nobody could be let in: {}", call!(43, l, 0, 0));
    call!(37, 0);
    println!("somebody waits: {}", call!(42, c, at.as_ptr(), 20));
    println!("nor now: {}", call!(43, l, 0, 0));
    set(7, 20, 20);
    println!("later: {}", call!(43, l, 0, 0) > 2);
    set(7, 0, 20);
    println!("none at all: {} {} {}", null(), call!(7, many.as_ptr(), 1, 0), call!(7, 0, 0, 0));
    call!(87, path.as_ptr());
}
fn size() {
    let name = format!("/tmp/limits-size-{}", call!(39));
    let path = CString::new(name).unwrap();
    let f = call!(2, path.as_ptr(), 0o1102, 0o600);
    let b = [b'x'; 4096];
    let from = CString::new(format!("/tmp/limits-from-{}", call!(39))).unwrap();
    let source = call!(2, from.as_ptr(), 0o102, 0o600);
    call!(87, from.as_ptr());
    call!(1, source, b.as_ptr(), 4096);
    call!(8, source, 0, 0);
    let len = |f: i64| call!(8, f, 0, 2);
    let at = |f: i64, n: u64, o: u64| call!(18, f, b.as_ptr(), n, o);
    (set(4, 0, 0), act(25, came as *const () as usize));
    set(1, 1000, 2000);
    println!("written: {} {}, signal {}", call!(1, f, b.as_ptr(), 600), call!(1, f, b.as_ptr(), 600), signal());
    println!("no room: {}, signal {}; nothing {}, signal {}", call!(1, f, b.as_ptr(), 1), signal(), call!(1, f, b.as_ptr(), 0), signal());
    println!("at a place: {}, signal {}; {}, signal {}; nothing {}", at(f, 10, 995), signal(), at(f, 10, 1000), signal(), at(f, 0, 3000));
    // Writing nothing makes no file longer, here or in one without a name.
    let (was, m) = (len(f), call!(319, c"e".as_ptr(), 0));
    println!("still as long: {} {} {}", at(f, 0, 900_000), len(f) == was, { call!(8, f, 5000, 0); call!(1, f, b.as_ptr(), 0); len(f) == was });
    println!("nor without a name: {} {}", at(m, 0, 5000), len(m));
    println!("longer: {} {}, signal {}; by name {}, signal {}", call!(77, f, 1000), call!(77, f, 1001), signal(), call!(76, path.as_ptr(), 1001), signal());
    println!("room: {} {}, signal {}; without longer {}, signal {}", call!(285, f, 0, 0, 1000), call!(285, f, 0, 500, 1000), signal(), call!(285, f, 1, 500, 1000), signal());
    // The limit comes when the file is longer already.
    (set(1, 2000, 2000), call!(77, f, 1800), set(1, 1000, 2000));
    println!("shorter: {}, signal {}, now {}", call!(77, f, 1500), signal(), len(f));
    println!("inside a longer file: {}, signal {}; across {}, signal {}", at(f, 10, 1200), signal(), at(f, 100, 950), signal());
    println!("wrong: {} {} {}, signal {}; a folder {}, a device {}, signal {}", call!(77, f, -1i64), call!(76, path.as_ptr(), -1i64), at(f, 10, -5i64 as u64), signal(), call!(76, c"/tmp".as_ptr(), 5000), call!(76, c"/dev/null".as_ptr(), 5000), signal());
    call!(77, f, 900);
    let parts = [[b.as_ptr() as u64, 100], [b.as_ptr() as u64, 50]];
    call!(8, f, 900, 0);
    println!("in parts: {}, signal {}; again {}, signal {}", call!(20, f, parts.as_ptr(), 2), signal(), call!(20, f, parts.as_ptr(), 2), signal());
    call!(77, f, 900);
    call!(8, f, 900, 0);
    println!("40: {} {}, signal {}", call!(40, f, source, 0, 500), call!(40, f, source, 0, 500), signal());
    let mut to = 990u64;
    println!("326: {} {}, signal {}", call!(326, source, 0, f, &raw mut to, 100, 0), call!(326, source, 0, f, &raw mut to, 100, 0), signal());
    let mut to = -5i64 as u64;
    println!("326 to a place below 0: {}, signal {}", call!(326, source, 0, f, &raw mut to, 100, 0) < 0, signal());
    let m = call!(319, c"x".as_ptr(), 0);
    println!("without a name: {}, signal {}; {}", call!(77, m, 5000), signal(), call!(1, m, b.as_ptr(), 2000));
    let mut l = [0i32; 2];
    call!(22, l.as_mut_ptr());
    println!("not files: {} {}, signal {}", call!(1, l[1], b.as_ptr(), 2000), call!(1, call!(2, c"/dev/null".as_ptr(), 1, 0), b.as_ptr(), 4096), signal());
    let end = call!(2, path.as_ptr(), 0o2001, 0);
    println!("at the end: {}, signal {}", call!(1, end, b.as_ptr(), 1), signal());
    act(25, 1);
    println!("not wanted: {}, signal {}", call!(1, end, b.as_ptr(), 1), signal());
    act(25, 0);
    println!("the usual: {}", wait(start(|| { call!(1, end, b.as_ptr(), 1); })));
    println!("in parts it goes on: {}", wait(start(|| { call!(77, f, 900); call!(8, f, 900, 0); call!(20, f, parts.as_ptr(), 2); })));
    call!(87, path.as_ptr());
}
fn memory() {
    const MB: u64 = 1 << 20;
    let map = |at: u64, n: u64, prot: u64, flags: u64| call!(9, at, n, prot, flags, -1i64, 0);
    let ok = |r: i64| if r > 0 { 1 } else { r };
    // What `mremap` is told to make larger has to be there, and be one thing. Otherwise only the difference would count, and all of it be new.
    const P: u64 = 4096;
    let a = map(0, 16 * P, 3, 0x22);
    call!(11, a as u64 + P, 15 * P);
    println!("larger than what is there: {} {}", call!(25, a, 8 * P, 16 * P, 1), call!(25, a, 8 * P, 8 * P, 1) == a);
    let a = map(0, 16 * P, 3, 0x22);
    call!(10, a as u64 + P, P, 1);
    println!("two kinds: {}", call!(25, a, 2 * P, 32 * P, 1));
    call!(10, a as u64 + P, P, 3);
    println!("one again: {}", ok(call!(25, a, 16 * P, 32 * P, 1)));
    let a = map(0, 32 * P, 0, 0x22);
    call!(11, a, 32 * P);
    map(a as u64, 4 * P, 3, 0x31);
    println!("shared, in two steps: {} {}", call!(25, a, 4 * P, 8 * P, 0) == a, call!(25, a, 8 * P, 16 * P, 0) == a);
    set(9, 64 * MB, 128 * MB);
    let a = map(0, 20 * MB, 3, 0x22);
    println!("one {}, one that nobody may touch {}, one too many {}", ok(a), ok(map(0, 20 * MB, 0, 0x22)), ok(map(0, 30 * MB, 3, 0x22)));
    println!("over old: {}, partly {}", map(a as u64, 20 * MB, 3, 0x32) == a, ok(map(a as u64 - 30 * MB, 50 * MB, 3, 0x32)));
    println!("larger: {} {}", ok(call!(25, a, 20 * MB, 50 * MB, 1)), ok(call!(25, a, 20 * MB, 25 * MB, 1)));
    let b = call!(12, 0);
    println!("12: {} {} {}", call!(12, b as u64 + 60 * MB) == b, call!(12, b as u64 + MB) == b + MB as i64, call!(12, b) == b);
    set(9, 128 * MB, 128 * MB);
    println!("shared counts too: {} {}", ok(map(0, 60 * MB, 3, 0x21)), ok(map(0, 60 * MB, 3, 0x21)));
    // Less than there is already. What is there stays.
    set(9, MB, 128 * MB);
    println!("less than in use: {}, a child {}", ok(map(0, 4096, 3, 0x22)), wait(start(|| unsafe { _exit(if map(0, 4096, 3, 0x22) == -12 { 3 } else { 4 }) })));
}
/// Memory that is private and can be written. What is only reserved is no use to anybody, and doesn't count.
fn written() {
    const MB: u64 = 1 << 20;
    const OWN: u64 = 0x22;
    let map = |at: u64, n: u64, prot: u64, flags: u64| call!(9, at, n, prot, flags, -1i64, 0);
    let ok = |r: i64| if r > 0 { 1 } else { r };
    set(2, 64 * MB, 128 * MB);
    println!("reserved {}, only read {}, shared {}", ok(map(0, 200 * MB, 0, OWN)), ok(map(0, 200 * MB, 1, OWN)), ok(map(0, 200 * MB, 3, 0x21)));
    let a = map(0, 200 * MB, 0, OWN) as u64;
    println!("made writable: {}, too much {}, the same again {}", call!(10, a, 40 * MB, 3), call!(10, a + 40 * MB, 40 * MB, 3), call!(10, a, 40 * MB, 3));
    println!("with some that is already: {}", call!(10, a + 20 * MB, 30 * MB, 3));
    println!("given back: {}, then another {}", call!(10, a, 50 * MB, 1), call!(10, a + 60 * MB, 40 * MB, 3));
    println!("new: {} {}, without reading {}", ok(map(0, 40 * MB, 3, OWN)), ok(map(0, 10 * MB, 3, OWN)), ok(map(0, 40 * MB, 2, OWN)));
    println!("over old: {}", ok(map(a + 60 * MB, 40 * MB, 3, OWN | 16)));
    let f = call!(2, c"/proc/self/exe".as_ptr(), 0, 0);
    println!("a file's: private {}, only read {}", ok(call!(9, 0, 40 * MB, 3, 2, f, 0)), ok(call!(9, 0, 40 * MB, 1, 2, f, 0)));
    let s = map(0, 40 * MB, 3, 0x21);
    println!("larger: {} {}, what is shared {}", ok(call!(25, a + 60 * MB, 40 * MB, 80 * MB, 1)), ok(call!(25, a + 60 * MB, 40 * MB, 45 * MB, 1)), ok(call!(25, s, 40 * MB, 100 * MB, 1)));
    // One that is only read may grow where it is, and the stack never counts, also when a page of it was closed for a while.
    let r = map(0, 200 * MB, 1, OWN) as u64;
    println!("only read, larger in its place: {} {}", call!(11, r + 100 * MB, 100 * MB), call!(25, r, 100 * MB, 200 * MB, 0) as u64 == r);
    println!("the stack with nothing left: {}", wait(start(|| {
        let room = [0u8; 4 * 4096];
        let page = (std::hint::black_box(&room).as_ptr() as u64 + 8191) & !4095;
        set(2, 0, 0);
        if (call!(10, page, 4096, 1), call!(10, page, 4096, 3)) != (0, 0) { unsafe { _exit(8) } }
    })));
    let b = call!(12, 0);
    println!("12: {} {}", call!(12, b as u64 + 60 * MB) == b, call!(12, b as u64 + MB) == b + MB as i64);
    // It starts all the same, and what it asks for then is refused.
    println!("something new: {}", wait(start(|| { set(2, 3 * MB, 3 * MB); let me = fs::read_link("/proc/self/exe").unwrap().to_str().unwrap().to_string(); become_it(&[me, "bare".into()]); })));
}
/// Only inside AXIOM. The sleeping ones share nothing.
fn others() {
    let idle = || start(|| loop { call!(34); });
    set(6, 0, NONE.min(get(6)[1]));
    println!("none: {} {}", call!(57), std::thread::Builder::new().spawn(|| ()).is_err());
    let all = || fs::read_dir("/proc").unwrap().flatten().filter(|e| e.file_name().to_string_lossy().bytes().all(|b| b.is_ascii_digit())).count() as u64;
    set(6, all() + 3, get(6)[1]);
    let kids = [idle(), idle(), idle()];
    println!("three more: {}, and no fourth: {}", kids.iter().all(|k| *k > 0), call!(57));
    // It has ended, but nobody has heard of it yet.
    call!(62, kids[0], 9);
    for _ in 0..200 { call!(24); }
    println!("one that ended still counts: {}, {}, and then not: {}", call!(57), wait(kids[0]), { let p = idle(); wait_for_end(p); p > 0 });
    for k in &kids[1..] { wait_for_end(*k); }
    println!("what is too large doesn't start, and this goes on: {}", { let p = start(|| { set(9, 1 << 20, NONE); let r = become_it(&["/axiom/shell".into()]); unsafe { _exit(-r as i32) } }); wait(p) });
    // `fork` doesn't copy what is shared, so there need not be room for it.
    let (m, len) = (call!(9, 0, 600u64 << 20, 3, 0x21, -1i64, 0), 600usize << 20);
    for at in (0..len).step_by(4096) { unsafe { *(m as *mut u8).add(at) = 1; } }
    println!("much of it shared: a child {}", wait(start(|| ())));
    call!(11, m, len);
    // Linux doesn't ask when new memory takes the place of something that was only reserved.
    println!("over what is reserved: {}", { let p = start(|| {
        set(2, 64 << 20, NONE);
        let a = call!(9, 0, 200 << 20, 0, 0x22, -1i64, 0);
        let new = |at: u64, n: u64| call!(9, a as u64 + (at << 20), n << 20, 3, 0x32, -1i64, 0);
        let r = (new(0, 40) == a, new(40, 40), new(20, 40) > 0, new(100, 40));
        println!("{r:?}");
    }); wait(p) });
    println!("the most is one for each MB: {}", { let kb: u64 = fs::read_to_string("/proc/meminfo").unwrap().split_whitespace().nth(1).unwrap().parse().unwrap(); get(6)[1] == (kb / 1024).clamp(256, 4096) });
}
fn become_it(line: &[String]) -> i64 {
    let words: Vec<CString> = line.iter().map(|w| CString::new(w.as_str()).unwrap()).collect();
    let all: Vec<*const i8> = words.iter().map(|w| w.as_ptr()).chain([std::ptr::null()]).collect();
    call!(59, all[0], all.as_ptr(), [c"PATH=/bin:/programs".as_ptr(), std::ptr::null()].as_ptr())
}
fn wait_for_end(p: i32) { call!(62, p, 9); wait(p); }
fn main() {
    // Started with very little: nothing here may ask for much.
    if std::env::args_os().nth(1).is_some_and(|a| a == "bare") { let r = call!(9, 0, 4 << 20, 3, 0x22, -1i64, 0); unsafe { _exit(if r == -12 { 6 } else { 8 }) } }
    let mut parts: Vec<String> = std::env::args().skip(1).collect();
    if parts == ["/tmp/script"] { parts = fs::read_to_string(&parts[0]).unwrap().split_whitespace().map(String::from).collect(); }
    if parts == ["unheard"] {
        let mut n = 0;
        // At the first no, the last ones haven't ended yet.
        for _ in 0..3 { while start(|| ()) > 0 { n += 1; } for _ in 0..200 { call!(24); } }
        println!("no more than others may: {}, but many: {}", n < get(6)[0], n > get(6)[0] / 2);
        return;
    }
    if parts == ["fill"] { while start(|| loop { call!(34); }) > 0 {} println!("all are taken"); loop { call!(34); } }
    if parts == ["told"] { println!("what it started has {:?}", get(7)); unsafe { _exit(5) } }
    if parts.len() == 4 && parts[0] == "limit" { let n = |i: usize| parts[i].parse::<u64>().unwrap(); println!("limit: {}", call!(302, n(1), n(2), [n(3), n(3)].as_ptr(), 0)); return; }
    if parts.len() > 3 && parts[0] == "with" { let n = parts[2].parse().unwrap(); set(parts[1].parse().unwrap(), n, n); println!("{}", become_it(&parts[3..])); return; }
    for a in parts {
        println!("== {a}");
        let p = start(|| { match a.as_str() { "numbers" => numbers(), "files" => files(), "size" => size(), "memory" => memory(), "written" => written(), "others" => others(), _ => panic!("no such part") } unsafe { _exit(0) } });
        println!("{}", wait(p));
    }
}
