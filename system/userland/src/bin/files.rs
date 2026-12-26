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
    println!("a link: {}, itself: {}, as who runs it: {}, strange flags: {} {}", ask(0), ask(0x100), ask(0x200), ask(1), ask(0x400));
    println!("an open file: {} {}, without the flag: {}", call!(439, f.as_raw_fd(), empty.as_ptr(), 4, 0x1000), call!(439, f.as_raw_fd(), empty.as_ptr(), 1, 0x1000), call!(439, f.as_raw_fd(), empty.as_ptr(), 4, 0));
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() == 4 && a[1] == "swap" { println!("swapped: {}", rename(&a[2], &a[3], 2)); return; }
    std::env::set_current_dir(&a[1]).unwrap();
    renames();
    room();
    listing();
    times();
    links();
    access();
}
