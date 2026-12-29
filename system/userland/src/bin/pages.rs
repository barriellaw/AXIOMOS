//! Memory that a program has together with those it starts, until one of them writes. Nothing in it knows about AXIOM. A test runs it on this
//! computer too and compares, so it prints facts, no addresses and no timings. Only `cost` is for AXIOM alone: it prints kilobytes.
use std::{fs, thread, time::Duration};

unsafe extern "C" { fn syscall(n: i64, ...) -> i64; fn __errno_location() -> *mut i32; fn posix_openpt(flags: i32) -> i32; fn grantpt(fd: i32) -> i32; fn unlockpt(fd: i32) -> i32; }
/// The answer, or the error's number below 0.
macro_rules! call { ($n:expr $(, $a:expr)*) => {{ let r = unsafe { syscall($n $(, $a as u64)*) }; if r < 0 { -unsafe { *__errno_location() } as i64 } else { r } }} }

const PAGE: u64 = 4096;
fn new(pages: u64, prot: u64) -> u64 { call!(9, 0, pages * PAGE, prot, 0x22, -1i64, 0) as u64 }
fn see(at: u64) -> u8 { unsafe { (at as *const u8).read_volatile() } }
fn put(at: u64, v: u8) { unsafe { (at as *mut u8).write_volatile(v) } }
fn pipe() -> (i64, i64) { let mut p = [0i32; 2]; call!(293, p.as_mut_ptr(), 0); (p[0] as i64, p[1] as i64) }
fn tell(w: i64) { call!(1, w, c"x".as_ptr(), 1); }
fn hear(r: i64) { let mut b = 0u8; call!(0, r, &raw mut b, 1); }
/// Starts a child that ends with what `f` says. Waits for nothing.
fn child(f: impl FnOnce() -> i32) -> i64 { let p = call!(57); if p == 0 { let n = f(); call!(231, n); } p }
fn end(p: i64) -> String { let mut s = 0i32; if call!(61, p, &raw mut s, 0, 0) != p { return "nobody".into(); } if s & 127 == 0 { format!("{}", s >> 8 & 255) } else { format!("signal {}", s & 127) } }
fn list(at: u64, n: u64) -> Vec<u8> { (0..n).map(|i| see(at + i * PAGE)).collect() }

/// Three generations, each writing to what the others read.
fn family() {
    let (at, seen) = (new(4, 3), new(1, 3));
    for i in 0..4 { put(at + i * PAGE, 1 + i as u8); }
    // What the others see comes back through memory that is shared on purpose.
    let back = call!(9, 0, PAGE, 3, 0x21, -1i64, 0) as u64;
    let (wrote, wait) = (pipe(), pipe());
    let c = child(|| {
        put(at, 10);
        let g = child(|| { put(at + PAGE, 20); tell(wrote.1); hear(wait.0); for (i, v) in list(at, 4).into_iter().enumerate() { put(back + 8 + i as u64, v); } 0 });
        hear(wrote.0);
        tell(wait.1);
        let ended = end(g);
        for (i, v) in list(at, 4).into_iter().enumerate() { put(back + i as u64, v); }
        if ended == "0" { 0 } else { 1 }
    });
    put(at + 2 * PAGE, 30);
    let ended = end(c);
    println!("first {:?}, its child {:?}, and that one's {:?}, ended {ended}", list(at, 4), (0..4).map(|i| see(back + i)).collect::<Vec<_>>(), (8..12).map(|i| see(back + i)).collect::<Vec<_>>());
    // Alone again, and memory that was given back or moved while somebody else has it.
    put(at + 3 * PAGE, 40);
    let (go, done) = (pipe(), pipe());
    let c = child(|| { tell(done.1); hear(go.0); let l = list(at, 4); (l == [1, 2, 30, 40]) as i32 });
    hear(done.0);
    let moved = call!(25, at + PAGE, PAGE, 2 * PAGE, 1, 0) as u64;
    put(at, 50);
    call!(11, at, PAGE);
    println!("moved {}, given back {}", see(moved), { call!(28, at + 2 * PAGE, PAGE, 4); see(at + 2 * PAGE) });
    tell(go.1);
    println!("the child still has all: {}", end(c));
    put(seen, 1);
}
/// Rights that change after the start: both could write in the end, and neither may see it at the other's.
fn rights() {
    for (name, prot) in [("read only", 1u64), ("out of reach", 0), ("to run", 5)] { for first in ["child", "parent"] {
        let at = new(2, 3);
        for i in 0..2 { put(at + i * PAGE, 7); }
        call!(10, at, 2 * PAGE, prot);
        let (go, done) = (pipe(), pipe());
        let c = child(|| {
            if first == "parent" { hear(go.0); }
            let e = call!(10, at, 2 * PAGE, 3);
            let was = see(at);
            put(at, 8);
            tell(done.1);
            hear(go.0);
            (e == 0 && was == 7 && see(at) == 8 && see(at + PAGE) == 7) as i32
        });
        if first == "child" { hear(done.0); }
        let e = call!(10, at, 2 * PAGE, 3);
        let was = see(at);
        put(at, 9);
        put(at + PAGE, 9);
        tell(go.1);
        if first == "parent" { hear(done.0); }
        let now = see(at);
        tell(go.1);
        println!("{name}, {first} first: {e} {was} {now}, the child was right: {}", end(c));
    } }
    // And away again: a page that was written for oneself can't be written any more.
    let at = new(1, 3);
    put(at, 1);
    let zero = call!(2, c"/dev/zero".as_ptr(), 0);
    let c = child(|| { put(at, 2); call!(10, at, PAGE, 1); (call!(0, zero, at, 1) == -14 && see(at) == 2) as i32 });
    println!("not written against the rights: {}, here {}", end(c), see(at));
}
/// Where the system writes, not the program.
fn system() {
    let (at, p, file) = (new(6, 3), pipe(), format!("/tmp/pages-{}", std::process::id()));
    for i in 0..6 { put(at + i * PAGE, 5); }
    fs::write(&file, [6u8; 5000]).unwrap();
    let f = call!(2, std::ffi::CString::new(&file[..]).unwrap().as_ptr(), 0);
    let (go, done) = (pipe(), pipe());
    let c = child(|| { tell(done.1); hear(go.0); (list(at, 6) == [5; 6]) as i32 });
    hear(done.0);
    call!(1, p.1, [7u8; 100].as_ptr(), 100);
    // Across two pages, from a file and from a pipe, and an answer of its own.
    println!("read {} {}, time {}", call!(0, f, at + 100, 5000), call!(0, p.0, at + 3 * PAGE - 50, 100), call!(228, 1, at + 4 * PAGE));
    println!("here {:?} {:?}", [see(at), see(at + 100), see(at + 5099), see(at + 5100)], [see(at + 3 * PAGE - 50), see(at + 3 * PAGE + 49), see(at + 3 * PAGE + 50)]);
    tell(go.1);
    println!("the child saw none of it: {}", end(c));
    let _ = fs::remove_file(file);
    // The new number, for the parent and for the child.
    let (a, b) = (at + 5 * PAGE, at + 5 * PAGE + 8);
    let num = |at: u64| unsafe { (at as *const i32).read_volatile() } as i64;
    unsafe { (a as *mut [u64; 2]).write_volatile([0; 2]); }
    let c = call!(56, 0x110_0000 | 17, 0, a, b, 0);
    if c == 0 { let n = (num(b) == call!(39)) as i32; call!(231, n + 2 * (num(a) == 0) as i32); }
    println!("number here {} {}, the child knew its own: {}", num(a) == c, num(b), end(c));
}
/// One thread starts a program while others wait for something to come into their memory.
fn threads() {
    let (at, p, q) = (new(5, 3), pipe(), pipe());
    for i in 0..5 { put(at + i * PAGE, 5); }
    let mut two = [0i32; 2];
    call!(53, 1, 1, 0, two.as_mut_ptr());
    let main = unsafe { let m = posix_openpt(2 | 0o400); grantpt(m); unlockpt(m); m } as i64;
    let mut n = 0i32;
    call!(16, main, 0x8004_5430u64, &raw mut n);
    let side = call!(2, std::ffi::CString::new(format!("/dev/pts/{n}")).unwrap().as_ptr(), 2 | 0o400);
    unsafe { ((at + PAGE) as *mut [i32; 2]).write_volatile([q.0 as i32, 1]); }
    let all = [thread::spawn(move || call!(0, p.0, at, 10)), thread::spawn(move || call!(7, at + PAGE, 1, -1i64)), thread::spawn(move || call!(0, side, at + 2 * PAGE, 10)), thread::spawn(move || call!(45, two[0], at + 3 * PAGE, 10, 0, 0, 0))];
    thread::sleep(Duration::from_millis(100));
    let (go, done) = (pipe(), pipe());
    let c = child(|| { tell(done.1); hear(go.0); ([0, 2, 3, 4].iter().all(|i| see(at + i * PAGE) == 5) && see(at + PAGE + 6) == 0) as i32 });
    hear(done.0);
    for (fd, s) in [(p.1, c"abc"), (q.1, c"abc"), (main, c"ab\n"), (two[1] as i64, c"abc")] { call!(1, fd, s.as_ptr(), 3); }
    println!("they got {:?}", all.map(|t| t.join().unwrap()));
    println!("here {:?}", [see(at), see(at + PAGE + 6), see(at + 2 * PAGE), see(at + 3 * PAGE)]);
    tell(go.1);
    println!("the child saw none of it: {}", end(c));
}

/// A file that other programs run from: this one. Everybody may have the same pages of it, and nobody may change them.
fn files() {
    let own = std::env::current_exe().unwrap();
    let there = fs::read(&own).unwrap();
    let f = call!(2, std::ffi::CString::new(own.to_str().unwrap()).unwrap().as_ptr(), 0);
    let len = there.len() as u64;
    let map = |prot: u64| call!(9, 0, len, prot, 2, f, 0) as u64;
    let same = |at: u64| there.iter().enumerate().all(|(i, b)| see(at + i as u64) == *b);
    let a = map(1);
    println!("the same {}, and zeros behind it {}", same(a), (len..len.next_multiple_of(PAGE)).all(|i| see(a + i) == 0));
    // A page that wasn't there yet, first touched by the system: from a pipe, and with a number for a new program.
    let (b, p, num) = (map(3), pipe(), |at: u64| unsafe { (at as *const i32).read_volatile() } as i64);
    call!(1, p.1, [7u8; 100].as_ptr(), 100);
    let got = call!(0, p.0, b + 2 * PAGE - 50, 100);
    println!("read {got}: {:?}, around it the file {}", [see(b + 2 * PAGE - 50), see(b + 2 * PAGE + 49)], see(b + 2 * PAGE - 51) == there[2 * 4096 - 51] && see(b + 2 * PAGE + 50) == there[2 * 4096 + 50]);
    let c = call!(56, 0x110_0000 | 17, 0, b + 4 * PAGE, b + 5 * PAGE, 0);
    if c == 0 { let n = (num(b + 5 * PAGE) == call!(39)) as i32; call!(231, n + 2 * (see(b + 4 * PAGE) == there[4 * 4096]) as i32); }
    println!("number here {}, the child knew its own: {}", num(b + 4 * PAGE) == c, end(c));
    // Read first, made writable later, by the one and by the other.
    let d = map(1);
    see(d); see(d + PAGE);
    let c = child(|| { let e = call!(10, d, 2 * PAGE, 3); put(d, !there[0]); (e == 0 && see(d) == !there[0] && see(d + PAGE) == there[4096]) as i32 });
    let ended = end(c);
    let e = call!(10, d, 2 * PAGE, 3);
    let was = see(d) == there[0];
    put(d, 1); put(d + PAGE, 1);
    println!("made writable {e}, still the file's {was}, the child: {ended}");
    // Writable from the start, but read first.
    let g = map(3);
    let was = see(g + PAGE) == there[4096];
    put(g + PAGE, !there[4096]);
    see(g + 2 * PAGE);
    let c = child(|| { put(g + 2 * PAGE, !there[8192]); (see(g + 2 * PAGE) == !there[8192]) as i32 });
    println!("read, then written {was} {}, and by a child {}", see(g + PAGE) == !there[4096], end(c));
    println!("nobody changed it: {} {} {}", same(a), same(map(1)), fs::read(&own).unwrap() == there);
}

/// Free memory in KB. What was let go a moment ago is counted first.
fn free() -> i64 { thread::sleep(Duration::from_millis(30)); word("MemFree:") }
fn word(what: &str) -> i64 { fs::read_to_string("/proc/meminfo").unwrap().lines().find_map(|l| l.strip_prefix(what)?.trim_end_matches("kB").trim().parse().ok()).unwrap() }
fn cost() {
    const MB: u64 = 256;
    let at = new(128 * MB, 3);
    for i in 0..128 * MB { put(at + i * PAGE, 1); }
    let (go, done) = (pipe(), pipe());
    let before = free();
    let c = child(|| { hear(go.0); let n: u64 = (0..128 * MB).map(|i| see(at + i * PAGE) as u64).sum(); tell(done.1); hear(go.0); for i in 0..4 * MB { put(at + i * PAGE, 2); } tell(done.1); hear(go.0); (n == 128 * MB) as i32 });
    let started = before - free();
    tell(go.1); hear(done.0);
    let read = before - free();
    tell(go.1); hear(done.0);
    let wrote = before - free();
    tell(go.1);
    println!("child {started} read {read} wrote {wrote} right {} left {}", end(c), before - free());
    call!(11, at, 128 * MB * PAGE);
    // Many, in every way there is. The first round fills what is kept for the next.
    let own = std::ffi::CString::new(std::env::args().next().unwrap()).unwrap();
    let at = new(64, 3);
    let mut was = 0;
    let mut lost = vec![];
    for _ in 0..4 {
        for n in 0..250u64 {
            for i in 0..64 { put(at + i * PAGE, n as u8); }
            let c = child(|| { if n % 3 == 0 { for i in 0..64 { put(at + i * PAGE, 1); } } if n % 3 == 1 { call!(59, own.as_ptr(), [own.as_ptr(), std::ptr::null()].as_ptr(), [std::ptr::null::<u8>()].as_ptr()); } 0 });
            end(c);
        }
        let now = free();
        lost.push(was - now);
        was = now;
    }
    println!("lost {} {} {}", lost[1], lost[2], lost[3]);
    // Ten that wait, of a program with libraries. The first brings the files in.
    if fs::metadata("/programs/bash").is_ok() {
        let (mut was, mut each, mut all) = (free(), vec![], vec![]);
        for _ in 0..10 {
            all.push(std::process::Command::new("/programs/bash").args(["-c", "read x"]).stdin(std::process::Stdio::piped()).spawn().unwrap());
            thread::sleep(Duration::from_millis(200));
            let now = free();
            each.push(was - now);
            was = now;
        }
        println!("each {}", each.iter().map(|n| n.to_string()).collect::<Vec<_>>().join(" "));
        for mut c in all { drop(c.stdin.take()); c.wait().unwrap(); }
    }
    // Nearly everything there is.
    let most = word("MemTotal:") as u64 / 4 * 88 / 100;
    let at = new(most, 3);
    for i in 0..most { put(at + i * PAGE, 1); }
    let c = child(|| { put(at, 2); see(at + PAGE) as i32 });
    println!("large {}", if c < 0 { format!("error {}", -c) } else { end(c) });
}

fn main() {
    for part in std::env::args().skip(1) {
        println!("-- {part}");
        match &part[..] { "family" => family(), "rights" => rights(), "system" => system(), "threads" => threads(), "files" => files(), "cost" => cost(), _ => println!("no such part") }
    }
}
