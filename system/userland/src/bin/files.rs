//! Asks for things that change files and folders, and prints what became of them. Nothing in it knows about
//! AXIOM. A test runs it on this computer too and compares, so it prints no times and no paths. It works in
//! the empty folder it is given. `files swap A B` only swaps two names, for a test that then turns AXIOM off.
use std::{ffi::CString, fs, os::fd::AsRawFd};

unsafe extern "C" { fn syscall(n: i64, ...) -> i64; fn __errno_location() -> *mut i32; }
/// The answer, or the error's number below 0.
macro_rules! call { ($n:expr $(, $a:expr)*) => {{ let r = unsafe { syscall($n $(, $a as u64)*) }; if r < 0 { -unsafe { *__errno_location() } as i64 } else { r } }} }

const HERE: i64 = -100;
fn rename(from: &str, to: &str, flags: u64) -> i64 {
    let (a, b) = (CString::new(from).unwrap(), CString::new(to).unwrap());
    call!(316, HERE, a.as_ptr(), HERE, b.as_ptr(), flags)
}
/// What a file holds, or what is in a folder, or a dash.
fn see(p: &str) -> String {
    if let Ok(d) = fs::read_dir(p) { let mut v: Vec<_> = d.map(|e| e.unwrap().file_name().into_string().unwrap()).collect(); v.sort(); return format!("[{}]", v.join(" ")); }
    fs::read_to_string(p).unwrap_or("-".into())
}

fn renames() {
    let put = |p: &str, s: &str| fs::write(p, s).unwrap();
    (put("a", "one"), put("b", "two"));
    println!("swap two files: {}, {} {}", rename("a", "b", 2), see("a"), see("b"));
    println!("swap with nothing: {}, nothing with it: {}, {}", rename("a", "none", 2), rename("none", "a", 2), see("a"));
    println!("swap with itself: {}, {}", rename("a", "a", 2), see("a"));
    fs::hard_link("a", "same").unwrap();
    println!("two names of one file: swap {}, move {}, {} {}", rename("a", "same", 2), rename("a", "same", 0), see("a"), see("same"));
    fs::remove_file("same").unwrap();
    fs::create_dir_all("d/in").unwrap();
    put("d/in/x", "deep");
    println!("swap a file and a folder: {}, {} {} {}", rename("a", "d", 2), see("a"), see("a/in/x"), see("d"));
    println!("swap back from inside another folder: {}, {} {}", rename("a/in/x", "b", 2), see("a/in/x"), see("b"));
    println!("a folder with what is in it: {} {}, {}", rename("a", "a/in", 2), rename("a/in", "a", 2), see("a"));
    println!("a folder into itself: {} {}, onto itself: {} {}", rename("a", "a/y", 0), rename("a", "a/in/y", 0), rename("a", "a", 0), rename("a", "a", 1));
    std::os::unix::fs::symlink("a", "link").unwrap();
    println!("a folder into itself through a link: {} {}, {} {}", rename("a", "link/y", 0), rename("a", "link/in", 2), see("."), see("a"));
    println!("the link itself: {}, {}", rename("link", "a/moved", 0), see("a"));
    println!("onto the folder it is in: {} {}", rename("a/in", "a", 0), rename("a/in/x", "a", 0));
    println!("keep what is there: {} {}, {}, {} {}", rename("b", "d", 1), rename("none", "d", 1), rename("b", "c", 1), see("c"), see("d"));
    println!("strange flags: {} {} {}", rename("c", "d", 3), rename("c", "d", 8), rename("c", "d", 1 << 31));
    println!("in the end: {} {} {}", see("."), see("a"), see("a/in"));
}

fn room() {
    let fill = |fd: i64| { call!(77, fd, 0); call!(18, fd, b"abcdefghij".as_ptr(), 10, 0); };
    let show = |name: &str| fs::read(name).unwrap().iter().map(|b| if *b == 0 { '.' } else { *b as char }).collect::<String>();
    // The same with a file whose bytes a program has in its memory, which AXIOM keeps in another way.
    for shared in [false, true] {
        let name = if shared { "mapped" } else { "plain" };
        let f = fs::File::options().read(true).write(true).create(true).open(name).unwrap();
        let fd = f.as_raw_fd() as i64;
        fill(fd);
        let m = if shared { call!(9, 0, 4096, 3, 1, fd, 0) } else { 0 };
        println!("{name}:");
        for mode in [0u64, 1, 3, 0x10, 0x11] {
            for (off, len) in [(3u64, 4u64), (8, 4), (12, 4), (0, 10)] {
                fill(fd);
                let r = call!(285, fd, mode, off, len);
                if off == 3 { println!("clear {mode:#x}: {r}, {} bytes, {}", fs::metadata(name).unwrap().len(), show(name)); }
                else { println!("  {off} and {len}: {r}, {}", show(name)); }
                if m > 0 && fs::metadata(name).unwrap().len() >= 10 { assert_eq!(unsafe { std::slice::from_raw_parts(m as *const u8, 10) }, &fs::read(name).unwrap()[..10]); }
            }
        }
        fill(fd);
        println!("across pages: {} {}", call!(285, fd, 0, 0, 20_000), { call!(18, fd, [b'x'; 20_000].as_ptr(), 20_000, 0) });
        let r = call!(285, fd, 3, 4000, 9000);
        let b = fs::read(name).unwrap();
        println!("{r}, cleared {} from {:?} to {:?}", b.iter().filter(|b| **b == 0).count(), b.iter().position(|b| *b == 0), b.iter().rposition(|b| *b == 0));
        println!("far past the end: {}, {} bytes", call!(285, fd, 3, 10_000, 1u64 << 40), fs::metadata(name).unwrap().len());
        fill(fd);
    }
    let f = fs::File::options().read(true).write(true).open("plain").unwrap();
    let fd = f.as_raw_fd() as i64;
    println!("wrong places: {} {} {} {}", call!(285, fd, 0, -1i64, 4), call!(285, fd, 0, 0, 0), call!(285, fd, 0, 0, -1i64), call!(285, fd, 3, i64::MAX, 4));
    // Which error it is depends on the file system. That nothing says yes does not.
    println!("taking a piece out: refused {}, {}", call!(285, fd, 8, 1, 3) < 0, show("plain"));
    println!("modes that don't exist: {} {}", call!(285, fd, 2, 0, 4), call!(285, fd, 0x1000, 0, 4));
    let r = fs::File::open("plain").unwrap();
    let ro = r.as_raw_fd() as i64;
    println!("open for reading only: {} {} {}, {}, {}", call!(285, ro, 0, 0, 20), call!(285, ro, 3, 0, 4), call!(285, ro, 0x10, 0, 4), call!(77, ro, 2), show("plain"));
}

/// The names one call gives, each with the place after it.
fn names(fd: i64, size: usize) -> Vec<(String, i64)> {
    let mut b = vec![0u8; size];
    let n = call!(217, fd, b.as_mut_ptr(), size);
    assert!(n >= 0, "{n}");
    let (mut at, mut v) = (0, vec![]);
    while at < n as usize {
        let name = std::ffi::CStr::from_bytes_until_nul(&b[at + 19..]).unwrap().to_str().unwrap();
        v.push((name.to_string(), i64::from_le_bytes(b[at + 8..at + 16].try_into().unwrap())));
        at += u16::from_le_bytes([b[at + 16], b[at + 17]]) as usize;
    }
    v
}
fn listing() {
    fs::create_dir("many").unwrap();
    for i in 0..3000 { fs::write(format!("many/{i}"), "").unwrap(); }
    let d = fs::File::open("many").unwrap();
    let fd = d.as_raw_fd() as i64;
    let mut seen = 0;
    loop {
        let v = names(fd, 1000);
        if v.is_empty() { break; }
        for (n, _) in v { if n != "." && n != ".." { fs::remove_file(format!("many/{n}")).unwrap(); seen += 1; } }
    }
    println!("deleted while listing: {} left", 3000 - seen);
    for i in 0..5 { fs::write(format!("many/{i}"), "").unwrap(); }
    println!("at the end: {}, from the start again: {}", names(fd, 1000).len(), { call!(8, fd, 0, 0); names(fd, 1000).len() });
    // Going back to a place gives what came after it the first time.
    call!(8, fd, 0, 0);
    let all = names(fd, 1000);
    call!(8, fd, all[2].1, 0);
    let rest: Vec<_> = names(fd, 1000).into_iter().map(|n| n.0).collect();
    println!("from the third on: {}", rest == all[3..].iter().map(|n| n.0.clone()).collect::<Vec<_>>());
    let anew = (0..5).all(|i| { let d = fs::File::open("many").unwrap(); let fd = d.as_raw_fd() as i64; call!(8, fd, all[i].1, 0); names(fd, 1000).len() == all.len() - 1 - i });
    println!("the same places, opened anew: {anew}");
    // Everything that was still to come is gone.
    call!(8, fd, 0, 0);
    let some = names(fd, 80).len();
    for i in 0..5 { fs::remove_file(format!("many/{i}")).unwrap(); }
    // Linux may have read ahead, so names that are gone can still come, but an end does.
    println!("a few: {}, then the end: {}", some > 0, { names(fd, 1000); names(fd, 1000).len() });
}

/// What the two calls that describe a file say about it: how many names it has, and when it was last changed.
fn about(p: &str) -> (u64, i64, i64) {
    let (c, mut s, mut x) = (CString::new(p).unwrap(), [0u64; 18], [0u32; 64]);
    assert_eq!((call!(6, c.as_ptr(), s.as_mut_ptr()), call!(332, HERE, c.as_ptr(), 0x100, 0xFFF, x.as_mut_ptr())), (0, 0), "{p}");
    let seen = (s[2], s[11] as i64, s[12] as i64);
    assert_eq!(seen, (x[4] as u64, (x[28] as u64 | (x[29] as u64) << 32) as i64, x[30] as i64), "{p}");
    seen
}
fn when(p: &str) -> String { let (_, s, n) = about(p); format!("{s}.{n:09}") }
fn times() {
    let now = |p: &str| (about(p).1 - std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_secs() as i64).abs() <= 5;
    fs::write("t", "x").unwrap();
    std::os::unix::fs::symlink("t", "tl").unwrap();
    let set = |p: &str, times: [i64; 4], flags: u64| { let c = CString::new(p).unwrap(); call!(280, HERE, c.as_ptr(), times.as_ptr(), flags) };
    const LEAVE: i64 = 0x3FFF_FFFE;
    println!("a new file is from now: {}", now("t"));
    println!("set: {}, {}", set("t", [5, 6, 1_000_000_000, 123_456_789], 0), when("t"));
    println!("leave alone: {} {}, {}", set("t", [5, 6, 7, LEAVE], 0), set("t", [5, LEAVE, 7, LEAVE], 0), when("t"));
    println!("too many nanoseconds: {} {} {}, {}", set("t", [0, 0, 1, 1_000_000_000], 0), set("t", [0, 0, 1, -1], 0), set("t", [0, 1_000_000_000, 1, 1], 0), when("t"));
    println!("through a link: {}, {}", set("tl", [0, 0, 1_100_000_000, 1], 0), when("t"));
    println!("the link itself: {}, {} {}", set("tl", [0, 0, 1_200_000_000, 2], 0x100), when("tl"), when("t"));
    println!("strange flags: {} {}", set("t", [0, 0, 1, 1], 8), set("t", [0, 0, 1, 1], 1 << 31));
    println!("not there: {} {}, {}", set("none", [0, 0, 1, 1], 0), set("", [0, 0, 1, 1], 0), set("none", [0, LEAVE, 0, LEAVE], 0));
    let (r, c, none) = (fs::File::open("t").unwrap(), CString::new("t").unwrap(), CString::new("").unwrap());
    let fd = r.as_raw_fd() as i64;
    println!("an open file: {}, {}", call!(280, fd, 0, [0i64, 0, 1_300_000_000, 3].as_ptr(), 0), when("t"));
    println!("an open file, no name: {}, {}", call!(280, fd, none.as_ptr(), [0i64, 0, 1_350_000_000, 4].as_ptr(), 0x1000), when("t"));
    println!("no file at all: {} {}", call!(280, HERE, 0, [0i64, 0, 1, 1].as_ptr(), 0), call!(280, 999, 0, [0i64, 0, 1, 1].as_ptr(), 0));
    println!("an open file with a flag: {}", call!(280, fd, 0, [0i64, 0, 1, 1].as_ptr(), 0x100));
    println!("now: {} {}", set("t", [0, 0, 1, 0x3FFF_FFFF], 0), now("t"));
    set("t", [0, 0, 1, 1], 0);
    println!("no times: {} {}", call!(280, HERE, c.as_ptr(), 0, 0), now("t"));
    // The older forms: microseconds, and whole seconds.
    println!("utimes: {}, {}", call!(235, c.as_ptr(), [0i64, 0, 1_400_000_000, 654_321].as_ptr()), when("t"));
    println!("utimes, too many: {} {}, {}", call!(235, c.as_ptr(), [0i64, 0, 1, 1_000_000].as_ptr()), call!(235, c.as_ptr(), [0i64, -1, 1, 1].as_ptr()), when("t"));
    println!("futimesat: {}, {}", call!(261, HERE, c.as_ptr(), [0i64, 0, 1_450_000_000, 7].as_ptr()), when("t"));
    println!("utime: {}, {}", call!(132, c.as_ptr(), [0i64, 1_500_000_000].as_ptr()), when("t"));
    println!("utime, no times: {} {}", call!(132, c.as_ptr(), 0), now("t"));
    set("t", [0, 0, 1, 1], 0);
    println!("utimes, no times: {} {}", call!(235, c.as_ptr(), 0), now("t"));
    set("t", [0, 0, 1, 1], 0);
    fs::write("t", "y").unwrap();
    println!("writing makes it new: {}", now("t"));
    set(".", [0, 0, 1_600_000_000, 5], 0);
    println!("a folder: {}", when("."));
}

/// When something about a file last changed. No program can choose that, so git and backups trust it more than the other time.
fn changed() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let at = |p: &str| { let m = fs::symlink_metadata(p).unwrap(); m.ctime() * 1_000_000_000 + m.ctime_nsec() };
    let moved = |what: &str, f: &dyn Fn()| { let was = at("ch"); std::thread::sleep(std::time::Duration::from_millis(20)); f(); println!("changed by {what}: {}", at("ch") > was); };
    fs::write("ch", "one").unwrap();
    moved("setting its time", &|| { call!(280, HERE, c"ch".as_ptr(), [1000i64, 0, 1000, 0].as_ptr(), 0); });
    println!("its time: {}", fs::metadata("ch").unwrap().mtime());
    moved("its rights", &|| fs::set_permissions("ch", fs::Permissions::from_mode(0o600)).unwrap());
    moved("another name", &|| fs::hard_link("ch", "ch2").unwrap());
    moved("one name less", &|| fs::remove_file("ch2").unwrap());
    moved("writing", &|| fs::write("ch", "two").unwrap());
    moved("reading", &|| { fs::read("ch").unwrap(); });
}
fn links() {
    let n = |p: &str| about(p).0;
    for (p, t) in [("l1", "one"), ("m", "two")] { fs::write(p, t).unwrap(); }
    println!("names: {}", n("l1"));
    (fs::hard_link("l1", "l2").unwrap(), fs::hard_link("l1", "l3").unwrap());
    println!("two more: {} {} {}", n("l1"), n("l2"), n("l3"));
    println!("one onto another of the same: {}, {} {}", rename("l1", "l2", 0), n("l1"), n("l2"));
    println!("another file over one: {}, {} {}, {}", rename("m", "l2", 0), n("l1"), n("l2"), see("l2"));
    println!("moved: {}, {}", rename("l3", "l4", 0), n("l4"));
    println!("swapped: {}, {} {} {}", rename("l1", "l2", 2), n("l1"), n("l2"), n("l4"));
    fs::create_dir("ld").unwrap();
    println!("into a folder: {}, {} {}", rename("l4", "ld/l4", 0), n("l2"), n("ld/l4"));
    fs::remove_file("l2").unwrap();
    println!("one deleted: {}", n("ld/l4"));
    let f = fs::File::open("ld/l4").unwrap();
    fs::remove_file("ld/l4").unwrap();
    let mut s = [0u64; 18];
    println!("all deleted, still open: {}, {}", call!(5, f.as_raw_fd(), s.as_mut_ptr()), s[2]);
    std::os::unix::fs::symlink("l1", "l5").unwrap();
    println!("a link by name: {}", n("l5"));
    // Made anew at every look, so only one call can say something about it.
    println!("a system file: {}, {}", call!(4, c"/proc/version".as_ptr(), s.as_mut_ptr()), s[2]);
}
fn access() {
    use std::os::unix::fs::PermissionsExt;
    let may = |p: &str, mode: u64| { let c = CString::new(p).unwrap(); (call!(21, c.as_ptr(), mode), call!(269, HERE, c.as_ptr(), mode, 77), call!(439, HERE, c.as_ptr(), mode, 0)) };
    fs::write("may", "x").unwrap();
    for mode in [0o644, 0o755, 0] {
        fs::set_permissions("may", fs::Permissions::from_mode(mode)).unwrap();
        println!("{mode:o}: there {:?}, run {:?}", may("may", 0), may("may", 1));
    }
    fs::set_permissions("may", fs::Permissions::from_mode(0o644)).unwrap();
    println!("read and write: {:?}, and run: {:?}", may("may", 6), may("may", 7));
    println!("a folder: {:?}, a device: {:?}", may(".", 7), may("/dev/null", 1));
    println!("not there: {:?}, no such question: {:?} {:?}", may("none", 1), may("may", 8), may("may", 1 << 31));
    std::os::unix::fs::symlink("may", "mayl").unwrap();
    let (c, f, empty) = (CString::new("mayl").unwrap(), fs::File::open("may").unwrap(), CString::new("").unwrap());
    let ask = |flags: u64| call!(439, HERE, c.as_ptr(), 1, flags);
    println!("no name at all: {} {} {}", call!(21, 0, 0), call!(269, HERE, 0, 0), call!(439, HERE, 0, 0, 0));
    println!("a link: {}, itself: {}, as who runs it: {}, strange flags: {} {}", ask(0), ask(0x100), ask(0x200), ask(1), ask(0x400));
    println!("an open file: {} {}, without the flag: {}", call!(439, f.as_raw_fd(), empty.as_ptr(), 4, 0x1000), call!(439, f.as_raw_fd(), empty.as_ptr(), 1, 0x1000), call!(439, f.as_raw_fd(), empty.as_ptr(), 4, 0));
}

// ---- locks ----
/// Runs `f` in a new process, which ends with the answer's error number.
fn child(f: impl FnOnce() -> i64) -> i64 { let p = call!(57); if p == 0 { let r = f(); call!(231, r.unsigned_abs()); } p }
fn ended(p: i64) -> i64 { let mut s = 0i32; assert_eq!(call!(61, p, &raw mut s, 0, 0), p); if s & 127 == 0 { s as i64 >> 8 } else { -1000 - s as i64 } }
fn pipe() -> [i32; 2] { let mut p = [0; 2]; assert_eq!(call!(22, p.as_mut_ptr()), 0); p }
/// One byte through a pipe, for taking turns.
fn tell(p: [i32; 2]) { assert_eq!(call!(1, p[1], b"x".as_ptr(), 1), 1); }
fn hear(p: [i32; 2]) { assert_eq!(call!(0, p[0], [0u8].as_mut_ptr(), 1), 1); }
fn moment() { std::thread::sleep(std::time::Duration::from_millis(100)); }
/// Opened by hand, so that it stays open when another program takes this one's place.
fn open(p: &str, flags: u64) -> i64 { let c = CString::new(p).unwrap(); let f = call!(2, c.as_ptr(), flags, 0o600); assert!(f >= 0, "{p}: {f}"); f }
#[repr(C)]
#[derive(Clone, Copy)]
struct Range { ty: i16, whence: i16, start: i64, len: i64, pid: i32 }
fn range(fd: i64, cmd: u64, ty: i16, start: i64, len: i64) -> i64 { let r = Range { ty, whence: 0, start, len, pid: 0 }; call!(72, fd, cmd, &raw const r) }
fn ask(fd: i64, cmd: u64, ty: i16, start: i64, len: i64, holder: i64) -> String {
    let mut r = Range { ty, whence: 0, start, len, pid: if cmd == 5 { 77 } else { 0 } };
    let a = call!(72, fd, cmd, &raw mut r);
    format!("{a} {} {} {}+{} {}", r.ty, r.whence, r.start, r.len, if r.pid as i64 == holder { "holder".to_string() } else { r.pid.to_string() })
}
const RW: u64 = 2;

fn whole_locks() {
    fs::write("lk", [b'x'; 100]).unwrap();
    let (a, b) = (open("lk", RW), open("lk", 0));
    let c = call!(32, a);
    let f = |fd: i64, how: u64| call!(73, fd, how | 4);
    println!("one alone: {}, another: {} {}, its copy: {}", f(a, 2), f(b, 2), f(b, 1), f(c, 2));
    println!("shared: {} {}, one wants it alone: {}, the other: {}, the first again: {}", f(a, 1), f(b, 1), f(a, 2), f(b, 2), f(a, 1));
    println!("let go: {} {}, {}", f(b, 8), f(b, 8), f(a, 2));
    println!("strange: {} {} {} {}, not open: {}", f(a, 67), f(a, 0), f(a, 3), f(a, 16), f(999, 2));
    call!(3, a);
    println!("one copy closed: {}, the other: {} {}", f(b, 1), call!(3, c), f(b, 2));
    let n = open("lk", 0);
    println!("a new process has the same: {}, and lets go: {} {}", ended(child(|| f(b, 2))), ended(child(|| f(b, 8))), f(n, 2));
    call!(3, n);
    println!("held by one that ended: {} {}", ended(child(|| f(open("lk", 0), 2))), f(b, 2));
    let p = pipe();
    let w = child(|| { let n = open("lk", 0); tell(p); call!(73, n, 2) });
    (hear(p), moment());
    println!("waited for: {} {}", f(b, 8), ended(w));
    let d = open(".", 0o200000);
    println!("a folder: {} {}, a pipe: {}", f(d, 2), f(open(".", 0o200000), 1), f(p[0] as i64, 2));
    call!(436, 3, 1000, 0);
}

/// How another process fares: 0 when nothing is in its way.
fn other(ty: i16, start: i64, len: i64) -> i64 { ended(child(|| range(open("lk", RW), 6, ty, start, len))) }
fn ranges() {
    let (go, back) = (pipe(), pipe());
    let f = open("lk", RW);
    let holder = child(|| { let n = open("lk", RW); let r = range(n, 6, 1, 10, 10) + range(n, 6, 0, 30, 10) + range(n, 6, 1, 90, 0); tell(go); hear(back); r });
    hear(go);
    println!("written there: {} {}, read there: {} {}, elsewhere: {} {} {}", range(f, 6, 1, 15, 1), range(f, 6, 0, 0, 11), range(f, 6, 0, 30, 5), range(f, 6, 1, 39, 1), range(f, 6, 1, 0, 10), range(f, 6, 1, 20, 10), range(f, 6, 1, 1 << 40, 1));
    println!("who: {}, {}", ask(f, 5, 1, 0, 0, holder), ask(f, 5, 1, 35, 60, holder));
    println!("who, shared: {}, at the end: {}, nobody: {}", ask(f, 5, 0, 35, 60, holder), ask(f, 5, 0, 500, 5, holder), ask(f, 5, 1, 0, 10, holder));
    range(f, 6, 2, 0, 0); // its own would be in the way of its open file, and either may be named
    println!("who, for an open file: {}", ask(f, 36, 1, 0, 0, holder));
    let from = |whence: i16, start: i64, len: i64| { let mut r = Range { ty: 1, whence, start, len, pid: 0 }; let a = call!(72, f, 5, &raw mut r); (a, r.ty, r.whence, r.start, r.len) };
    call!(8, f, 25, 0);
    println!("from here: {:?} {:?}, from the end: {:?} {:?}, back: {:?} {:?}", from(1, -10, 1), from(1, 0, 1), from(2, -85, 1), from(2, -60, 1), from(0, 21, -5), from(0, 10, -5));
    println!("wrong places: {:?} {:?} {:?} {:?} {:?}", from(0, -1, 1), from(1, -26, 1), from(0, 3, -4), from(1, i64::MAX, 1), from(0, i64::MAX, 2));
    println!("wrong: {:?} {} {} {}", from(3, 0, 1), range(f, 6, 3, 0, 1), range(f, 6, -1, 0, 1), range(f, 5, 2, 0, 1));
    tell(back);
    println!("waited for: {}, it ended with {}", range(f, 7, 1, 0, 0), ended(holder));
    // The whole file is this process's now. Pieces of it go and come.
    println!("mine: {} {}, a piece free: {} {} {} {}", range(f, 6, 1, 0, 0), other(0, 50, 1), range(f, 6, 2, 50, 10), other(1, 50, 10), other(1, 49, 1), other(1, 60, 1));
    println!("a piece shared: {} {} {}", range(f, 6, 0, 0, 10), other(0, 0, 10), other(1, 9, 1));
    // Closing any number for the file lets go of everything.
    let again = |what: &str, close: &dyn Fn()| { let r = range(f, 6, 1, 0, 0); let before = other(0, 0, 1); close(); println!("{what}: {r} {before} {}", other(0, 0, 1)); };
    again("closed another number", &|| { call!(3, open("lk", 0)); });
    again("closed a copy", &|| { let n = call!(32, f); call!(3, n); });
    again("put a copy over another", &|| { let n = open("lk", 0); call!(33, go[0], n); call!(3, n); });
    again("the same with 292", &|| { let n = open("lk", 0); call!(292, go[0], n, 0); call!(3, n); });
    again("closed many", &|| { let n = open("lk", 0); call!(436, n, n + 5, 0); });
    again("closed one that only names it", &|| { call!(3, open("lk", 0o10000000)); });
    again("closed another file", &|| { call!(3, open("may", 0)); });
    range(f, 6, 2, 0, 0);
    // Another process has the same numbers, but not the locks.
    println!("not inherited: {} {}", range(f, 6, 1, 0, 0), ended(child(|| range(f, 6, 1, 0, 1))));
    range(f, 6, 2, 0, 0);
    let me = CString::new(std::env::current_exe().unwrap().into_os_string().into_encoded_bytes()).unwrap();
    for (what, flag) in [("kept by the next program", 0), ("closed before it", 0o2000000)] {
        let (i, o) = (CString::new(back[0].to_string()).unwrap(), CString::new(go[1].to_string()).unwrap());
        let h = child(|| { let n = open("lk", RW | flag); range(n, 6, 1, 0, 0); call!(59, me.as_ptr(), [me.as_ptr(), c"hold".as_ptr(), i.as_ptr(), o.as_ptr(), std::ptr::null()].as_ptr(), [0u64].as_ptr()) });
        hear(go);
        println!("{what}: {}", range(f, 6, 1, 0, 1));
        tell(back);
        println!("  {}, {}", ended(h), range(f, 6, 1, 0, 1));
        range(f, 6, 2, 0, 0);
    }
    // Each has what the other wants. Whoever asks last is told.
    range(f, 6, 1, 0, 1);
    let w = child(|| { let n = open("lk", RW); range(n, 6, 1, 1, 1); tell(go); range(n, 7, 1, 0, 1) });
    (hear(go), moment());
    println!("in a circle: {}, {}, then {}", range(f, 7, 1, 1, 1), range(f, 6, 2, 0, 1), ended(w));
    range(f, 6, 2, 0, 0);
    // What waits in the other program is one of its open files, and the program itself goes on. That is no circle.
    range(f, 6, 1, 0, 1);
    let w = child(|| {
        let n = open("lk", RW);
        range(n, 6, 1, 1, 1);
        let waits = std::thread::spawn(|| range(open("lk", RW), 38, 1, 0, 1));
        (moment(), tell(go), moment(), moment());
        range(n, 6, 2, 1, 1);
        waits.join().unwrap()
    });
    hear(go);
    println!("only half a circle: {}, {}, then {}", range(f, 7, 1, 1, 1), range(f, 6, 2, 0, 1), ended(w));
    range(f, 6, 2, 0, 0);
    let (r, w) = (open("lk", 0), open("lk", 1));
    println!("open for reading only: {} {} {}, for writing only: {} {} {}", range(r, 6, 1, 0, 1), range(r, 6, 0, 0, 1), range(r, 6, 2, 0, 1), range(w, 6, 1, 0, 1), range(w, 6, 0, 0, 1), range(w, 6, 2, 0, 1));
    println!("not open: {}, nowhere: {}", range(999, 6, 1, 0, 1), call!(72, f, 6, 0));
    call!(436, f, 1000, 0);
}
fn open_ranges() {
    let (a, b) = (open("lk", RW), open("lk", RW));
    println!("two of one process: {} {}, elsewhere: {}", range(a, 37, 1, 0, 10), range(b, 37, 1, 9, 1), range(b, 37, 1, 10, 1));
    println!("and the process itself: {} {}", range(a, 6, 1, 0, 1), range(a, 6, 1, 20, 1));
    println!("who: {}, {}", ask(b, 36, 1, 0, 5, 0), ask(b, 5, 1, 0, 5, 0));
    let with = Range { ty: 1, whence: 0, start: 0, len: 1, pid: 5 };
    println!("with a number: {} {} {}", call!(72, a, 36, &raw const with), call!(72, a, 37, &raw const with), call!(72, a, 38, &raw const with));
    call!(3, open("lk", 0));
    println!("another number closed: {}", range(b, 37, 1, 0, 1));
    let c = call!(32, a);
    println!("a copy has it: {}, a new process too: {}", range(c, 37, 1, 0, 1), ended(child(|| range(a, 37, 1, 0, 1))));
    call!(3, a);
    println!("one copy closed: {}, both: {} {}", range(b, 37, 1, 0, 1), call!(3, c), range(b, 37, 1, 0, 1));
    let p = pipe();
    let w = child(|| { let n = open("lk", RW); tell(p); range(n, 38, 1, 0, 1) });
    (hear(p), moment());
    println!("waited for: {} {}", range(b, 37, 2, 0, 0), ended(w));
    println!("whole and part: {} {}", call!(73, b, 6), range(open("lk", RW), 37, 1, 0, 0));
    call!(436, b, 1000, 0);
}
static RANG: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
extern "C" fn rang(_: i32) { RANG.fetch_add(1, std::sync::atomic::Ordering::Relaxed); }
/// An alarm while waiting ends the waiting, unless the program asked for calls to go on.
fn interrupted() {
    unsafe extern "C" { fn sigaction(sig: i32, new: *const u64, old: *mut u64) -> i32; }
    for go_on in [false, true] {
        let mut act = [0u64; 19]; // the handler, 128 bytes of signals, flags
        (act[0], act[17]) = (rang as *const () as u64, if go_on { 0x1000_0000 } else { 0 });
        assert_eq!(unsafe { sigaction(14, act.as_ptr(), std::ptr::null_mut()) }, 0);
        for whole in [true, false] {
            let (go, f) = (pipe(), open("lk", RW));
            let h = child(|| { let n = open("lk", RW); let r = call!(73, n, 2) + range(n, 6, 1, 0, 0); tell(go); std::thread::sleep(std::time::Duration::from_millis(400)); r });
            hear(go);
            call!(38, 0, [0u64, 0, 0, 100_000].as_ptr(), 0);
            let r = if whole { call!(73, f, 2) } else { range(f, 7, 1, 0, 0) };
            println!("rang while waiting: {r}, {} times, {}", RANG.swap(0, std::sync::atomic::Ordering::Relaxed), ended(h));
            call!(436, go[0], 1000, 0);
        }
    }
}

// ---- copying without the program in between ----
fn copying() {
    let text: Vec<u8> = (0..300_000u32).map(|i| (i.wrapping_mul(2_654_435_761) >> 13) as u8).collect();
    fs::write("big", &text).unwrap();
    let same = |p: &str| fs::read(p).unwrap() == text;
    let place = |f: i64| call!(8, f, 0, 1);
    let new = |p: &str| open(p, 0o1102);
    for (what, n) in [("sendfile", 40), ("copy_file_range", 326)] {
        // From `i` to `o`; a place of -1 is the file's own.
        let copy = |i: i64, at: &mut i64, o: i64, len: u64| { let a = if *at < 0 { 0 } else { at as *mut i64 as u64 }; if n == 40 { call!(40, o, i, a, len) } else { call!(326, i, a, o, 0, len, 0) } };
        let all = |i: i64, o: i64| { let mut sum = 0; loop { match copy(i, &mut -1, o, 1_000_000) { 0 => break sum, r if r < 0 => break r, r => sum += r } } };
        let (i, o) = (open("big", 0), new("c1"));
        println!("{what}: {} {}, places {} {}, at the end {}", all(i, o), same("c1"), place(i), place(o), copy(i, &mut -1, o, 10));
        let (mut at, o) = (299_990i64, new("c2"));
        println!("  from a place: {}, now {at}, places {} {}, {}", copy(i, &mut at, o, 100), place(i), place(o), fs::read("c2").unwrap() == text[299_990..]);
        println!("  past the end: {} {}, nothing asked: {}", copy(i, &mut 300_000, o, 5), copy(i, &mut (1 << 40), o, 5), copy(i, &mut 0, o, 0));
        call!(8, i, 7, 0);
        println!("  from where it was: {}, places {} {}, {}", copy(i, &mut -1, o, 5), place(i), place(o), fs::read("c2").unwrap()[10..] == text[7..12]);
        let mut low = i64::MIN;
        let bad = |a: *mut i64| if n == 40 { call!(40, o, i, a, 5) } else { call!(326, i, a, o, 0, 5, 0) };
        println!("  a place below 0: {}, nowhere: {}", bad(&mut low), bad(8 as *mut i64));
        let (r, w, add) = (open("c2", 0), open("big", 1), open("c2", 0o2001));
        println!("  output for reading: {}, input for writing: {}, output for adding: {}", copy(i, &mut 0, r, 5), copy(w, &mut 0, o, 5), copy(i, &mut 0, add, 5));
        println!("  not open: {} {}", copy(999, &mut -1, o, 5), copy(i, &mut -1, 999, 5));
        let p = pipe();
        call!(1, p[1], b"abc".as_ptr(), 3);
        println!("  from a pipe: {}, from a folder: {}", copy(p[0] as i64, &mut -1, o, 3), copy(open(".", 0o200000), &mut -1, o, 3));
        println!("  into a device: {}, out of one: {}", copy(i, &mut 0, open("/dev/null", 1), 5), copy(open("/dev/zero", 0), &mut -1, o, 5));
        call!(436, 3, 1000, 0);
    }
    // Within one file.
    fs::copy("big", "one").unwrap();
    println!("copied by the library: {}", same("one"));
    let f = open("one", RW);
    let within = |from: i64, to: i64, len: u64| { let (mut a, mut b) = (from, to); (call!(326, f, &raw mut a, f, &raw mut b, len, 0), a, b) };
    println!("within one file: {:?}, over itself: {:?} {:?}, up to itself: {:?}", within(0, 1000, 1000), within(0, 999, 1000), within(1000, 1, 1000), within(299_000, 300_000, 5000));
    println!("both places nowhere: {} {}, too far: {:?} {:?}", call!(326, f, 8, f, 0, 5, 0), call!(326, f, 0, f, 8, 5, 0), within(i64::MAX, 0, 1), within(0, i64::MAX, 10));
    println!("a strange flag: {}", call!(326, f, 0, f, 0, 5, 1));
    let now = fs::read("one").unwrap();
    println!("{} {} {} {}", now.len(), now[1000..2000] == text[..1000], now[2000..300_000] == text[2000..], now[300_000..] == text[299_000..]);
    // Into something that has less room than is sent. The other side reads slowly.
    let i = open("big", 0);
    let into = |what: &str, ends: [i32; 2]| {
        let h = child(|| { call!(3, ends[1]); let mut f = unsafe { <fs::File as std::os::fd::FromRawFd>::from_raw_fd(ends[0]) }; let mut got = vec![]; let mut b = [0u8; 7001]; loop { match std::io::Read::read(&mut f, &mut b).unwrap() { 0 => break, n => got.extend_from_slice(&b[..n]) } if got.len() < 50_000 { std::thread::sleep(std::time::Duration::from_millis(5)); } } if got == text { 0 } else { 1 } });
        call!(3, ends[0]);
        call!(8, i, 0, 0);
        let mut sum = 0;
        let last = loop { match call!(40, ends[1], i, 0, 1_000_000) { r if r <= 0 => break r, r => sum += r } };
        let at = place(i);
        call!(3, ends[1]);
        println!("into {what}: {sum}, {last}, place {at}, the same there: {}", ended(h) == 0);
    };
    into("a pipe", pipe());
    let mut s = [0i32; 2];
    assert_eq!(call!(53, 1, 1, 0, s.as_mut_ptr()), 0);
    into("a socket", s);
    // Nobody waits here: only what fits goes, and the place moves by that much.
    let p = pipe();
    call!(72, p[1], 4, 0o4000);
    call!(8, i, 0, 0);
    let n = call!(40, p[1], i, 0, 200_000);
    println!("into a full pipe: {} {}, then {}", n > 0 && n < 200_000, place(i) == n, call!(40, p[1], i, 0, 200_000));
    // The same from a place the program keeps itself.
    let (p, mut at) = (pipe(), 1000i64);
    call!(72, p[1], 4, 0o4000);
    let n = call!(40, p[1], i, &raw mut at, 200_000);
    let mut got = vec![0u8; n as usize];
    println!("from a place into a full pipe: {} {}, {}", n < 200_000, at == 1000 + n, call!(0, p[0], got.as_mut_ptr(), n) == n && got == text[1000..][..n as usize]);
    call!(436, 3, 1000, 0);
}

// ---- names that aren't text, and long ones ----
/// The calls below take a name's bytes as they are.
fn name(b: &[u8]) -> CString { CString::new(b).unwrap() }
/// What a new program made from this file ends with, or the error that kept it from starting.
fn run(p: &CString) -> i64 { ended(child(|| { let argv = [p.as_ptr(), std::ptr::null()]; call!(59, p.as_ptr(), argv.as_ptr(), [std::ptr::null::<u8>()].as_ptr()) })) }
fn odd_names() {
    use std::os::unix::{ffi::{OsStrExt, OsStringExt}, fs::PermissionsExt, net::{UnixListener, UnixStream}};
    let os = |b: &[u8]| std::ffi::OsStr::from_bytes(b).to_owned();
    let here = || { let mut v: Vec<Vec<u8>> = fs::read_dir(".").unwrap().map(|e| e.unwrap().file_name().into_vec()).collect(); v.sort(); v };
    let last = |b: Vec<u8>| b.rsplit(|c| *c == b'/').next().unwrap().to_vec();
    fs::create_dir("odd").unwrap();
    std::env::set_current_dir("odd").unwrap();
    (fs::write(os(b"a\xff"), "one").unwrap(), fs::write(os(b"a\xfe"), "two").unwrap());
    println!("two names: {:?} {:?}, {:x?}", fs::read_to_string(os(b"a\xff")), fs::read_to_string(os(b"a\xfe")), here());
    (fs::write(os(b"\x80"), "a byte").unwrap(), fs::write("\u{10fe80}", "a sign").unwrap());
    println!("a byte and its sign: {:?} {:?}, {:x?}", fs::read_to_string(os(b"\x80")), fs::read_to_string("\u{10fe80}"), here());
    for n in here() { fs::remove_file(os(&n)).unwrap(); }

    // One is there, the other isn't. Each call has to know which.
    let (yes, no) = (name(b"b\xfe"), name(b"b\xff"));
    fs::write(os(b"b\xfe"), "x").unwrap();
    let mut s = [0u64; 64];
    let mut both = |what: &str, f: &dyn Fn(&CString, *mut u64) -> i64| println!("{what}: {} {}", f(&yes, s.as_mut_ptr()), f(&no, s.as_mut_ptr()));
    both("open", &|p, _| { let f = call!(2, p.as_ptr(), 0); if f >= 0 { call!(3, f) } else { f } });
    both("stat", &|p, s| call!(4, p.as_ptr(), s));
    both("lstat", &|p, s| call!(6, p.as_ptr(), s));
    both("fstatat", &|p, s| call!(262, HERE, p.as_ptr(), s, 0));
    both("statx", &|p, s| call!(332, HERE, p.as_ptr(), 0, 0x7ff, s));
    both("access", &|p, _| call!(21, p.as_ptr(), 0));
    both("faccessat", &|p, _| call!(269, HERE, p.as_ptr(), 0));
    both("utimensat", &|p, _| call!(280, HERE, p.as_ptr(), 0, 0));
    both("utimes", &|p, _| call!(235, p.as_ptr(), 0));
    both("futimesat", &|p, _| call!(261, HERE, p.as_ptr(), 0));
    both("truncate", &|p, _| call!(76, p.as_ptr(), 1));
    both("chmod", &|p, _| call!(90, p.as_ptr(), 0o644));
    both("statfs", &|p, s| call!(137, p.as_ptr(), s));
    both("readlink", &|p, s| call!(89, p.as_ptr(), s, 64));
    both("link", &|p, _| call!(86, p.as_ptr(), c"second".as_ptr()));
    both("rename", &|p, _| call!(82, p.as_ptr(), p.as_ptr()));
    println!("to another odd name: {} {}, {:x?}", call!(82, yes.as_ptr(), no.as_ptr()), call!(82, yes.as_ptr(), no.as_ptr()), here());
    println!("unlink: {} {}", call!(87, yes.as_ptr(), 0), call!(87, no.as_ptr(), 0));
    println!("mkdir: {} {}, rmdir: {} {}", call!(83, yes.as_ptr(), 0o755), call!(83, no.as_ptr(), 0o755), call!(84, no.as_ptr(), 0), call!(84, no.as_ptr(), 0));
    println!("mknod: {} {}, {:x?}", call!(133, no.as_ptr(), 0o010644, 0), call!(133, no.as_ptr(), 0o010644, 0), here());

    println!("chdir: {} {}", call!(80, name(b"b\xfd").as_ptr(), 0), call!(80, yes.as_ptr(), 0));
    let mut b = [0u8; 4096];
    let n = call!(79, b.as_mut_ptr(), 4096);
    println!("getcwd: {:x?}", last(b[..n as usize - 1].to_vec()));
    let f = fs::File::create(os(b"open\xe9")).unwrap();
    let link = |p: String| last(fs::read_link(p).unwrap().into_os_string().into_vec());
    println!("in /proc: {:x?} {:x?}", link("/proc/self/cwd".into()), link(format!("/proc/self/fd/{}", f.as_raw_fd())));
    std::env::set_current_dir("..").unwrap();

    println!("a link's text: {} {}", call!(88, c"to".as_ptr(), name(b"l\xff").as_ptr()), call!(88, name(b"t\xff").as_ptr(), c"l".as_ptr()));
    fs::write(os(b"t\xfe"), "wrong").unwrap();
    println!("{:x?}, {} bytes, leads to {:?}", fs::read_link("l").unwrap().into_os_string().into_vec(), fs::symlink_metadata("l").unwrap().len(), fs::read_to_string("l").map_err(|e| e.raw_os_error()));
    fs::write(os(b"t\xff"), "right").unwrap();
    println!("then to {:?}", fs::read_to_string("l").map_err(|e| e.raw_os_error()));
    let l = UnixListener::bind(os(b"s\xff")).unwrap();
    println!("a socket: {:x?}, {:?} {:?}", l.local_addr().unwrap().as_pathname().unwrap().as_os_str().as_bytes(), UnixStream::connect(os(b"s\xff")).map(|_| 0).map_err(|e| e.raw_os_error()), UnixStream::connect(os(b"s\xfe")).map(|_| 0).map_err(|e| e.raw_os_error()));
    let by = |x: &[u8]| [b"#!", std::env::current_dir().unwrap().as_os_str().as_bytes(), x].concat();
    for (p, text) in [(&b"x\xff"[..], &b"#!/bin/sh\nexit 7\n"[..]), (b"y", &by(b"/x\xff\n")), (b"z", &by(b"/x\xfe\n"))] { fs::write(os(p), text).unwrap(); fs::set_permissions(os(p), fs::Permissions::from_mode(0o755)).unwrap(); }
    println!("run: {} {}, by what a script names: {} {}", run(&name(b"x\xff")), run(&name(b"x\xfe")), run(&name(b"y")), run(&name(b"z")) == 7);
    // What a program is told about its own file, by the name it was started with.
    fs::copy(std::env::current_exe().unwrap(), os(b"e\xff")).unwrap();
    let e = name(b"e\xff");
    println!("told its name: {}", ended(child(|| { let argv = [e.as_ptr(), c"named".as_ptr(), std::ptr::null()]; call!(59, e.as_ptr(), argv.as_ptr(), [std::ptr::null::<u8>()].as_ptr()) })));
    std::env::set_current_dir("..").unwrap();
    fs::remove_dir_all("odd").unwrap();
}
fn long_names() {
    fs::create_dir("long").unwrap();
    std::env::set_current_dir("long").unwrap();
    let make = |b: &[u8]| { let f = call!(2, name(b).as_ptr(), 0o101, 0o644); if f >= 0 { call!(3, f) } else { f } };
    for (what, fits, long) in [("plain", vec![b'x'; 255], vec![b'x'; 256]), ("two bytes each", ["é".repeat(127).as_bytes(), b"x"].concat(), "é".repeat(128).into_bytes()), ("not text", vec![0xff; 255], vec![0xff; 256])] {
        println!("{what}: {} {}, listed {:?}", make(&fits), make(&long), fs::read_dir(".").unwrap().map(|e| e.unwrap().file_name().len()).collect::<Vec<_>>());
        println!("gone: {}", call!(87, name(&fits).as_ptr(), 0));
    }
    make(b"f");
    let (long, f, none) = (name(&[b'x'; 256]), name(b"f"), name(b"none"));
    let mut s = [0u64; 64];
    println!("look {}, folder {}, delete {} {}, pipe {}", call!(4, long.as_ptr(), s.as_mut_ptr()), call!(83, long.as_ptr(), 0o755), call!(87, long.as_ptr(), 0), call!(84, long.as_ptr(), 0), call!(133, long.as_ptr(), 0o010644, 0));
    println!("link to it {}, as a link {}, a second name {}, of nothing {}", call!(88, long.as_ptr(), c"l".as_ptr()), call!(88, f.as_ptr(), long.as_ptr()), call!(86, f.as_ptr(), long.as_ptr()), call!(86, none.as_ptr(), long.as_ptr()));
    let at = |a: &[u8], b: &[u8]| name(&[a, &[b'x'; 256], b].concat());
    println!("rename to it {}, of nothing {}, into nothing {}, of it {}, swap {}", call!(82, f.as_ptr(), long.as_ptr()), call!(82, none.as_ptr(), long.as_ptr()), call!(82, long.as_ptr(), c"none/x".as_ptr()), call!(82, long.as_ptr(), c"new".as_ptr()), call!(316, HERE, f.as_ptr(), HERE, long.as_ptr(), 2));
    println!("in nothing {}, in a file {}, in it {}", make(at(b"none/", b"").as_bytes()), make(at(b"f/", b"").as_bytes()), make(at(b"", b"/f").as_bytes()));
    println!("folded away: {}, by a link: {} {}", make(at(b"", b"/../f").as_bytes()), call!(88, at(b"", b"/../f").as_ptr(), c"m".as_ptr()), call!(4, c"m".as_ptr(), s.as_mut_ptr()));
    let folded = [b"#!/", &[b'x'; 256][..], b"/../bin/sh\n"].concat();
    fs::write("script", folded).unwrap();
    fs::set_permissions("script", std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    println!("folded away by a script: {}", run(&name(b"script")));
    println!("whole paths: {} {} {}", make(&[&b"./".repeat(2047)[..], b"f"].concat()), make(&[&b"./".repeat(2047)[..], b"/f"].concat()), make(&vec![b'/'; 3 << 20]));
    // The memory ends where the path does.
    let p = call!(9, 0, 8192, 3, 0x22, -1i64, 0);
    call!(11, p + 4096, 4096);
    let page = unsafe { std::slice::from_raw_parts_mut(p as *mut u8, 4096) };
    page.copy_from_slice(&b"./".repeat(2048));
    println!("without an end: {} {}", call!(4, p, s.as_mut_ptr()), call!(4, p + 1, s.as_mut_ptr()));
    std::env::set_current_dir("..").unwrap();
    fs::remove_dir_all("long").unwrap();
}

fn main() {
    let a: Vec<String> = std::env::args_os().map(|x| x.to_string_lossy().into_owned()).collect();
    if a.len() == 4 && a[1] == "hold" { let n = |i: usize| a[i].parse().unwrap(); (tell([0, n(3)]), hear([n(2), 0])); return; }
    if a.len() == 4 && a[1] == "swap" { println!("swapped: {}", rename(&a[2], &a[3], 2)); return; }
    if a.last().is_some_and(|x| x == "named") { unsafe extern "C" { fn getauxval(n: u64) -> *const std::ffi::c_char; } println!("{:x?} {:x?}", unsafe { std::ffi::CStr::from_ptr(getauxval(31)) }.to_bytes().rsplit(|c| *c == b'/').next().unwrap(), fs::read("/proc/self/cmdline").unwrap()); return; }
    std::env::set_current_dir(&a[1]).unwrap();
    renames();
    room();
    listing();
    times();
    changed();
    links();
    access();
    whole_locks();
    ranges();
    open_ranges();
    interrupted();
    copying();
    odd_names();
    long_names();
}
