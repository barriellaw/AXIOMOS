//! Checks AXIOM's cryptography against published examples, here and inside AXIOM. Only tests use it. `knows` checks everything,
//! `knows NAME` one thing. `knows memory` asks for a password at the highest cost, 4 GB, without looking whether there is so much.
//! `knows roots FILE` counts the roots in a list. `knows web HOST:PORT NAME TRUST NOW SECONDS` gets `/answer` from there, if it is sure that it is NAME.
//! `knows signed KEYS FILE` says what was signed in FILE, if one of KEYS did.
//! `fetch` can't be told whom to trust or what time it is; this can, which is why it isn't on AXIOM's disk.
use crypto::{Cost, Sum, known, known_secrets, password, signed::{Keys, signed}, web::{No, Trust, web}};
use std::{alloc::{GlobalAlloc, Layout, System}, io::{ErrorKind, Read, Write}, net::TcpStream, sync::atomic::{AtomicUsize, Ordering::SeqCst}, time::Duration};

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

/// What came of it, in a word or two, and whether all of the answer is there.
fn asks(a: &[String]) -> Result<String, String> {
    let line = |e: std::io::Error| if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) { "silent".to_string() } else { format!("line {:?}", e.kind()) };
    let [at, name, trust, now, seconds] = a else { return Err("typed wrong".into()) };
    let trust = Trust::read(&std::fs::read(trust).map_err(line)?).ok_or("roots none")?;
    let s = TcpStream::connect(at).map_err(line)?;
    s.set_read_timeout(Some(Duration::from_secs(seconds.parse().map_err(|_| "typed wrong")?))).map_err(line)?;
    let mut w = web(name, &trust, now.parse().map_err(|_| "typed wrong")?, s).map_err(|no| match no { No::Unsure(why) => format!("unsure {why:?}"), No::Speech => "speech".into(), No::Line(e) => line(e) })?;
    w.write_all(b"GET /answer HTTP/1.0\r\n\r\n").and_then(|_| w.flush()).map_err(line)?;
    let (mut sum, mut size, mut b) = (Sum::new(), 0, vec![0; 16384]);
    loop { match w.read(&mut b) { Ok(0) => break, Ok(n) => { sum.add(&b[..n]); size += n; } Err(e) => return Err(format!("cut after {size}: {}", line(e))) } }
    Ok(format!("sure {size} {}", sum.end().iter().map(|b| format!("{b:02x}")).collect::<String>()))
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.first().map(|a| &a[..]) {
        Some("web") => { let r = asks(&a[1..]); println!("{}", r.as_ref().unwrap_or_else(|e| e)); std::process::exit(r.is_err() as i32); }
        Some("signed") => {
            let read = |i: usize| a.get(i).and_then(|f| std::fs::read(f).ok()).unwrap_or_default();
            let Some(keys) = Keys::read(&read(1)) else { println!("keys none"); std::process::exit(1) };
            match signed(&read(2), &keys) { Some(t) => return print!("{} keys\n{t}", keys.count()), None => { println!("not signed"); std::process::exit(1) } }
        }
        Some("roots") => { let n = a.get(1).and_then(|f| Trust::read(&std::fs::read(f).ok()?)).map(|t| t.count().to_string()); return println!("roots {}", n.as_deref().unwrap_or("none")); }
        _ => {}
    }
    let only = a.into_iter().next();
    if only.as_deref() == Some("memory") { println!("4 GB for a password: {}", if password(b"a", &[0; 16], Cost { kb: 4 << 20, rounds: 1 }).is_some() { "made" } else { "refused" }); return; }
    let mut wrong = 0;
    for (name, check) in known::ALL.iter().chain(known_secrets::ALL).chain(&[("nothing_is_left_behind", nothing_is_left_behind as known::Check)]).filter(|(n, _)| only.as_ref().is_none_or(|o| o == n)) {
        match check() { Ok(()) => println!("{name}: right"), Err(what) => { println!("{name}: wrong: {what}"); wrong += 1; } }
    }
    std::process::exit(wrong);
}
