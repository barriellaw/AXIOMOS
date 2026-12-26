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

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() == 4 && a[1] == "swap" { println!("swapped: {}", rename(&a[2], &a[3], 2)); return; }
    std::env::set_current_dir(&a[1]).unwrap();
    renames();
    room();
    listing();
}
