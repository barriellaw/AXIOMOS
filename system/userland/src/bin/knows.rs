//! Checks AXIOM's cryptography against published examples, here and inside AXIOM. Only tests use it. `knows` checks everything,
//! `knows NAME` one thing. `knows memory` asks for a password at the highest cost, 4 GB, without looking whether there is so much.
use crypto::{Cost, known, known_secrets, password};
use std::{alloc::{GlobalAlloc, Layout, System}, sync::atomic::{AtomicUsize, Ordering::SeqCst}};

/// Looks into every large piece of memory that is given back, and counts the bytes in it that aren't zero.
struct Looks;
static LEFT: AtomicUsize = AtomicUsize::new(0);
static LARGE: AtomicUsize = AtomicUsize::new(0);
unsafe impl GlobalAlloc for Looks {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 { unsafe { System.alloc(l) } }
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        if l.size() >= 1 << 20 { LARGE.fetch_add(1, SeqCst); LEFT.fetch_add((0..l.size()).filter(|i| unsafe { p.add(*i).read_volatile() } != 0).count(), SeqCst); }
        unsafe { System.dealloc(p, l) }
    }
}
#[global_allocator]
static MEMORY: Looks = Looks;
/// Whoever finds the memory in which a password was worked on has the key: its last piece gives it.
fn nothing_is_left_behind() -> Result<(), &'static str> {
    password(b"a", &[1; 16], Cost { kb: 1024, rounds: 2 }).ok_or("no key")?;
    if LARGE.load(SeqCst) == 0 { return Err("it saw no memory") }
    if LEFT.load(SeqCst) == 0 { Ok(()) } else { Err("the memory for a password wasn't wiped") }
}

fn main() {
    let only = std::env::args().nth(1);
    if only.as_deref() == Some("memory") { println!("4 GB for a password: {}", if password(b"a", &[0; 16], Cost { kb: 4 << 20, rounds: 1 }).is_some() { "made" } else { "refused" }); return; }
    let mut wrong = 0;
    for (name, check) in known::ALL.iter().chain(known_secrets::ALL).chain(&[("nothing_is_left_behind", nothing_is_left_behind as known::Check)]).filter(|(n, _)| only.as_ref().is_none_or(|o| o == n)) {
        match check() { Ok(()) => println!("{name}: right"), Err(what) => { println!("{name}: wrong: {what}"); wrong += 1; } }
    }
    std::process::exit(wrong);
}
