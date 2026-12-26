//! Asks for things that change files and folders, and prints what became of them. Nothing in it knows about
//! AXIOM. A test runs it on this computer too and compares, so it prints no times and no paths. It works in
//! the empty folder it is given. `files swap A B` only swaps two names, for a test that then turns AXIOM off.
use std::{ffi::CString, fs};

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

fn main() {
    let a: Vec<String> = std::env::args().collect();
    if a.len() == 4 && a[1] == "swap" { println!("swapped: {}", rename(&a[2], &a[3], 2)); return; }
    std::env::set_current_dir(&a[1]).unwrap();
    renames();
}
