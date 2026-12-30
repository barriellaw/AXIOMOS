//! Memory with seals, numbers of files opened again, and the list of a program's threads. Nothing in it knows about AXIOM: a test runs it on this
//! computer too and compares, so it prints facts, and no numbers that depend on the computer.
use std::{ffi::CString, fs, io::Write, sync::mpsc, time::Duration};

unsafe extern "C" { fn syscall(n: i64, ...) -> i64; fn fork() -> i32; fn getppid() -> i32; fn _exit(c: i32) -> !; fn __errno_location() -> *mut i32; }
/// The answer, or the error's number below 0.
macro_rules! call { ($n:expr $(, $a:expr)*) => {{ let r = unsafe { syscall($n $(, $a as u64)*) }; if r < 0 { -unsafe { *__errno_location() } as i64 } else { r } }} }

const PAGE: u64 = 4096;
const NOW: i32 = -100;
fn memory(flags: u64) -> i64 { call!(319, c"some".as_ptr(), flags) }
fn add(f: i64, seals: u64) -> i64 { call!(72, f, 1033, seals) }
fn seals(f: i64) -> i64 { call!(72, f, 1034, 0) }
fn map(f: i64, prot: u64, flags: u64) -> i64 { call!(9, 0, 2 * PAGE, prot, flags, f, 0) }
fn unmap(at: i64) { call!(11, at, 2 * PAGE); }
fn open(at: &str, flags: u64) -> i64 { let at = CString::new(at).unwrap(); call!(257, NOW, at.as_ptr(), flags, 0o600) }
fn again(f: i64, flags: u64) -> i64 { open(&format!("/proc/self/fd/{f}"), flags) }
fn close(f: i64) { call!(3, f); }
fn len(f: i64) -> i64 { call!(8, f, 0, 2) }
/// 0 when it worked, whatever it gave.
fn worked(r: i64) -> i64 { r.min(0) }
/// What another program that does this ends with.
fn other(f: impl FnOnce() -> i32) -> i32 { let _ = std::io::stdout().flush(); let p = unsafe { fork() }; if p == 0 { let c = f(); unsafe { _exit(c) } } let mut s = 0i32; call!(61, p, &raw mut s, 0, 0); s >> 8 & 255 }

/// Two pages with something in them, and seals.
fn sealed(flags: u64, with: u64) -> i64 { let f = memory(flags); assert_eq!(call!(1, f, [7u8; 8192].as_ptr(), 8192), 8192); assert_eq!(add(f, with), 0); f }
type Try = (&'static str, fn(i64) -> i64);
const TRIES: [Try; 24] = [
    ("shorter", |f| call!(77, f, PAGE)), ("to nothing", |f| call!(77, f, 0)), ("the same", |f| call!(77, f, 2 * PAGE)), ("longer", |f| call!(77, f, 2 * PAGE + 1)),
    ("write", |f| worked(call!(18, f, b"abc".as_ptr(), 3, 5))), ("behind", |f| worked(call!(18, f, b"abc".as_ptr(), 3, 2 * PAGE))), ("nothing behind", |f| call!(18, f, b"".as_ptr(), 0, 3 * PAGE)),
    ("room", |f| call!(285, f, 0, 0, PAGE)), ("more room", |f| call!(285, f, 0, 0, 3 * PAGE)), ("room kept", |f| call!(285, f, 1, 0, 3 * PAGE)), ("a hole", |f| call!(285, f, 3, 0, PAGE)),
    ("shared", |f| worked(map(f, 3, 1))), ("shared to read", |f| worked(map(f, 1, 1))), ("read, then written", |f| { let at = map(f, 1, 1); if at < 0 { at } else { call!(10, at, PAGE, 3) } }), ("own", |f| worked(map(f, 3, 2))),
    ("emptied again", |f| worked(again(f, 0o1001))), ("no program", |f| call!(91, f, 0o600)), ("a program", |f| call!(91, f, 0o711)),
    ("across the end", |f| call!(18, f, [9u8; 6000].as_ptr(), 6000, PAGE)), ("just across the end", |f| call!(18, f, [9u8; 100].as_ptr(), 100, 2 * PAGE - 50)), ("a hole behind", |f| call!(285, f, 3, 3 * PAGE, PAGE)),
    ("opened again and written", |f| { let n = again(f, 1); let r = call!(1, n, b"abc".as_ptr(), 3); close(n); r }), ("mapped by another number", |f| { let n = again(f, 2); let r = worked(map(n, 3, 1)); close(n); r }),
    ("copied into", |f| { let from = memory(0); call!(1, from, b"abc".as_ptr(), 3); call!(8, from, 0, 0); call!(8, f, 0, 0); let r = worked(call!(40, f, from, 0, 3)); close(from); r }),
];
fn all_seals() {
    // 4 asks for large pages, which AXIOM has none of.
    println!("made: {:?}", (0..36).filter(|f| f & 4 == 0).map(|f| { let m = memory(f); let r = if m < 0 { (m, 0, 0) } else { (0, seals(m), call!(72, m, 1, 0)) }; close(m); r }).collect::<Vec<_>>());
    let long = |n: usize| { let s = CString::new(vec![b'a'; n]).unwrap(); let m = call!(319, s.as_ptr(), 0); close(m); worked(m) };
    println!("names: {} {} {}", call!(319, 8, 0), long(249), long(250));
    for (flags, what) in [(2, "may be a program"), (10, "never a program")] {
        println!("{what}:");
        for with in 0..64 {
            // Every try gets memory of its own, so none depends on another.
            let r: Vec<i64> = TRIES.iter().map(|(_, t)| { let f = sealed(flags, with); let r = t(f); close(f); r }).collect();
            let f = sealed(flags, with);
            println!("{with}: {r:?} has {} more {} {} has {}", seals(f), add(f, 0), add(f, 4), seals(f));
            close(f);
        }
    }
    println!("tried: {:?}", TRIES.map(|t| t.0));
    let f = sealed(2, 0);
    println!("other bits: {} {}", add(f, 64), add(f, 1 << 31));
    let r = again(f, 0);
    println!("by one that only reads: {} {}", add(r, 2), seals(r));
    let mut p = [0i32; 2];
    call!(22, p.as_mut_ptr());
    println!("others: {:?}", [p[0] as i64, open("/", 0), open("/dev/null", 2), open("/proc/self/stat", 0), 99].map(|f| (seals(f), add(f, 2))));
}
/// Who has the memory while it is sealed.
fn busy() {
    let f = sealed(2, 0);
    let at = map(f, 3, 1);
    println!("while it can be written: {} {}", add(f, 8), seals(f));
    println!("other seals: {} {}", add(f, 6), seals(f));
    call!(10, at, 2 * PAGE, 1);
    println!("only reads now: {}", add(f, 8));
    unmap(at);
    let at = map(f, 1, 1);
    println!("only ever read: {}", add(f, 8));
    unmap(at);
    let r = again(f, 0);
    let (ro, own) = (map(r, 1, 1), map(f, 3, 2));
    println!("opened to read, and one's own: {} {}", add(f, 8), seals(f));
    println!("what is one's own is written: {}", unsafe { *(own as *mut u8) = 9; (*(own as *const u8), *(ro as *const u8)) == (9, 7) });
    // An end in the middle of a page, over which is written. What comes with a refusal is a part or nothing.
    let long = |f: i64| fs::File::open(format!("/proc/self/fd/{f}")).unwrap().metadata().unwrap().len();
    for (n, at) in [(6000, 0), (100, 4950), (904, 4096), (1000, 4096), (6000, PAGE), (1, 5000), (1, 9000)] {
        let f = sealed(2, 0);
        call!(77, f, 5000);
        add(f, 4);
        println!("{n} at {at} of 5000: {} {}", call!(18, f, [5u8; 6000].as_ptr(), n, at), long(f));
    }
    // A place that is only read, from before and from afterwards.
    let f = sealed(2, 0);
    let before = map(f, 1, 1);
    add(f, 16);
    let after = map(f, 1, 1);
    println!("made to write after all: {} {}", call!(10, before, PAGE, 3), call!(10, after, PAGE, 3));
    // A program may lose the right to be run only with all others, and all or none of it.
    let f = sealed(2, 0);
    let at = map(f, 3, 1);
    println!("no other mode while it can be written: {} {}", add(f, 32), seals(f));
    unmap(at);
    println!("and then: {} {}", add(f, 32), seals(f));
    // The other program has it from before, or by itself.
    let f = sealed(2, 0);
    let ([a, b], [c, d]) = (line(), line());
    let p = unsafe { fork() };
    if p == 0 { let at = map(f, 3, 1); say(b); hear(c); unmap(at); say(b); hear(c); unsafe { _exit(0) } }
    hear(a);
    println!("another program has it: {}", add(f, 8));
    say(d); hear(a);
    println!("it let go: {}", add(f, 8));
    say(d); call!(61, p, 0, 0, 0);
    let f = sealed(2, 0);
    let at = map(f, 3, 1);
    println!("ended with it: {} {}", other(|| { map(f, 3, 1); 5 }), { unmap(at); add(f, 8) });
    // It has ended, and nobody has asked how.
    let f = sealed(2, 0);
    let l = line();
    let p = unsafe { fork() };
    if p == 0 { map(f, 3, 1); say(l[1]); unsafe { _exit(0) } }
    hear(l[0]);
    println!("ended, and nobody asked: {}", (0..1000).any(|_| { let is = add(f, 8) == 0; if !is { std::thread::sleep(Duration::from_millis(5)); } is }));
    let f = sealed(2, 0);
    let at = map(f, 3, 1);
    println!("no new places: {} {} {}", add(f, 16), worked(map(f, 3, 1)), call!(18, f, b"a".as_ptr(), 1, 0));
    unsafe { *(at as *mut u8) = 42; }
    let mut b = [0u8; 2];
    println!("the old one goes on: {}", call!(17, f, b.as_mut_ptr(), 2, 0));
    // It may lie elsewhere afterwards.
    let moved = call!(25, at, 2 * PAGE, 3 * PAGE, 1);
    println!("bytes: {b:?}, longer place: {}", worked(moved));
    let at = if moved < 0 { at } else { moved };
    println!("in another program: {}", other(|| { unsafe { *(at as *mut u8) = 43; } add(f, 8) as i32 & 63 }));
    println!("here: {}", unsafe { *(at as *const u8) });
}
fn line() -> [i32; 2] { let mut p = [0i32; 2]; call!(22, p.as_mut_ptr()); p }
fn say(f: i32) { call!(1, f, b"x".as_ptr(), 1); }
/// Waits for the other one, but not for ever.
fn hear(f: i32) { let (mut p, mut b) = ([f as u32, 1], 0u8); if call!(7, p.as_mut_ptr(), 1, 5000) != 1 || call!(0, f, &raw mut b, 1) != 1 { println!("heard nothing"); } }

/// A number opened again: a new opening, with its own rights and its own place.
fn opened(dir: &str) {
    let at = format!("{dir}/opened");
    fs::write(&at, "one two three").unwrap();
    let f = open(&at, 2);
    let read = |f: i64, n: usize| { let mut b = vec![0u8; n]; let r = call!(0, f, b.as_mut_ptr(), n); if r < 0 { format!("{r}") } else { String::from_utf8_lossy(&b[..r as usize]).into() } };
    let how = |f: i64| call!(72, f, 3, 0) & 0o2003;
    println!("first: {:?}", read(f, 4));
    let r = again(f, 0o2000000);
    println!("to read: {:?} {} {} {} then {:?}", read(r, 3), how(r), call!(1, r, b"x".as_ptr(), 1), call!(72, r, 1, 0), read(f, 3));
    let w = again(f, 1);
    println!("to write: {} {} {}", how(w), call!(1, w, b"ONE".as_ptr(), 3), read(w, 3));
    let a = again(f, 0o2001);
    println!("behind: {} {}", how(a), call!(1, a, b"!".as_ptr(), 1));
    println!("now: {}", fs::read_to_string(&at).unwrap());
    println!("refused: {:?}", [0o200000, 0o400000, 0o302].map(|n| again(f, n)));
    let d = open(dir, 0o200000);
    println!("a folder: {} {} {}", worked(again(d, 0)), worked(again(d, 0o200000)), again(d, 2));
    fs::remove_file(&at).unwrap();
    let g = again(f, 0);
    println!("without a name: {:?}", read(g, 7));
    let e = again(f, 0o1002);
    println!("emptied: {} {} {:?}", worked(e), len(f), read(g, 7));
    println!("no such number: {} {} {}", open("/proc/self/fd/77", 0), open("/dev/fd/77", 0), again(-1, 0));
    call!(1, f, b"abc".as_ptr(), 3);
    call!(33, f, 0);
    println!("by its other names: {:?} {:?} {:?}", read(open("/dev/stdin", 0), 40).trim_start_matches('\0'), read(open(&format!("/dev/fd/{f}"), 0), 40).trim_start_matches('\0'), read(open("/proc/self/fd/0", 0), 40).trim_start_matches('\0'));
    // Through a pipe, by the name that programs write to. That name stays what it is.
    let l = line();
    let said = other(|| { call!(33, l[1], 1); let o = open("/dev/stdout", 0o1101); call!(1, o, b"through".as_ptr(), 7); 0 });
    println!("a pipe: {said} {:?} {:?}", read(l[0] as i64, 20), fs::read_link("/dev/stdout").unwrap());
    println!("only its name: {}", worked(again(f, 0o10000000)));
    // The same through a person's own link. The link stays, and so does one that leads nowhere: what it names is made.
    let [log, far, gone] = ["log", "far", "gone"].map(|n| format!("{dir}/{n}"));
    std::os::unix::fs::symlink("/dev/stdout", &log).unwrap();
    std::os::unix::fs::symlink("gone", &far).unwrap();
    let kind = |p: &str| fs::symlink_metadata(p).map_or("nothing", |m| if m.is_symlink() { "a link" } else { "a file" });
    let l = line();
    let said = other(|| { call!(33, l[1], 1); let o = open(&log, 0o1101); call!(1, o, b"by link".as_ptr(), 7); 0 });
    println!("by one's own link: {said} {:?} {}", read(l[0] as i64, 20), kind(&log));
    println!("with nothing open there: {} {}", other(|| { call!(3, 1); -open(&log, 0o1101) as i32 }), kind(&log));
    println!("a link to nothing: {} {} {} {}", open(&far, 0), open(&far, 0o301), kind(&far), kind(&gone));
    println!("made: {} {} {}", worked(open(&far, 0o101)), kind(&far), kind(&gone));
    println!("a pipe as a folder, and not followed: {} {}", again(l[0] as i64, 0o200000), again(l[0] as i64, 0o400000));
    let me = std::process::id();
    println!("other ways to write it: {:?}", ["0", "+", " "].map(|c| open(&format!("/proc/{c}{me}/fd/{f}"), 0)));
    // Memory has no name to be found by.
    let m = memory(2);
    let link = format!("{dir}/memory");
    std::os::unix::fs::symlink(format!("/proc/self/fd/{m}"), &link).unwrap();
    let name = CString::new(link.as_str()).unwrap();
    println!("memory by a link: {} {} {}", worked(open(&link, 2)), call!(90, name.as_ptr(), 0o600), fs::metadata(&link).map_or(0, |m| { use std::os::unix::fs::MetadataExt; m.mode() & 0o777 }));
    // Folders of /proc that are held, one's own and somebody else's: what is in them is found through any of their names.
    let ppid = unsafe { getppid() };
    for at in [format!("/proc/{ppid}"), format!("/proc/{me}/task"), format!("/proc/{me}/task/{me}")] {
        let d = open(&at, 0o200000);
        let inside = if at.ends_with("task") { format!("{me}/comm") } else { "comm".into() };
        let short = CString::new(inside.as_str()).unwrap();
        println!("held: {} {} {}", worked(open(&format!("/proc/self/fd/{d}/{inside}"), 0)), worked(open(&format!("/dev/fd/{d}/{inside}"), 0)), worked(call!(257, d, short.as_ptr(), 0)));
        println!("as the folder: {}", other(|| { call!(81, d); let me = std::process::id(); open(&format!("/proc/{me}/cwd/{inside}"), 0).min(0) as i32 }));
    }
}
fn threads() {
    let me = std::process::id();
    let links = |p: &str| { use std::os::unix::fs::MetadataExt; fs::metadata(p).map_or(0, |m| m.nlink()) };
    let list = || { let mut l: Vec<u32> = fs::read_dir("/proc/self/task").unwrap().map(|e| e.unwrap().file_name().to_str().unwrap().parse().unwrap()).collect(); l.sort(); l };
    println!("alone: {} {}", links("/proc/self/task"), list() == [me]);
    let (say, hear) = mpsc::channel();
    let mut all = vec![];
    let mut let_go = vec![];
    for n in 0..3 {
        let say = say.clone();
        let (go, wait) = mpsc::channel::<()>();
        let_go.push(go);
        all.push(std::thread::spawn(move || { let name = CString::new(format!("t) {n}\n")).unwrap(); call!(157, 15, name.as_ptr(), 0, 0, 0); say.send(call!(186) as u32).unwrap(); let _ = wait.recv(); }));
    }
    let mut ids: Vec<u32> = (0..3).map(|_| hear.recv().unwrap()).collect();
    ids.push(me);
    ids.sort();
    println!("four: {} {}", links("/proc/self/task"), list() == ids);
    // Held, it says the same however often somebody looks at /proc.
    let held = fs::File::open("/proc/self/task").unwrap();
    let count = || { use std::os::unix::fs::MetadataExt; held.metadata().unwrap().nlink() };
    println!("held: {} {} {}", count(), { for _ in 0..3 { let _ = fs::metadata("/proc/self/stat"); } count() }, { let _ = fs::metadata("/proc/self/task/1"); count() });
    let mut names: Vec<String> = ids.iter().filter(|i| **i != me).map(|i| fs::read_to_string(format!("/proc/{me}/task/{i}/comm")).unwrap()).collect();
    names.sort();
    println!("names: {names:?}");
    let has = |i: u32| { let s = fs::read_to_string(format!("/proc/self/task/{i}/status")).unwrap(); ["Tgid", "Pid", "NSpid"].map(|k| s.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix(":\t")?.parse::<u32>().ok())) };
    println!("numbers: {}", ids.iter().all(|i| has(*i) == [Some(me), Some(*i), Some(*i)]));
    println!("begins with its name: {}", ids.iter().filter(|i| **i != me).all(|i| fs::read_to_string(format!("/proc/self/task/{i}/status")).unwrap().starts_with("Name:\tt) ")));
    println!("stat: {}", ids.iter().all(|i| fs::read_to_string(format!("/proc/self/task/{i}/stat")).unwrap().starts_with(&format!("{i} ("))));
    println!("sees itself: {}", other(|| (links("/proc/self/task") == 3 && fs::read_dir(format!("/proc/{me}/task")).unwrap().count() == 4) as i32));
    let nobody = fs::metadata("/proc/self/task/99999999").unwrap_err().raw_os_error();
    let theirs = fs::metadata("/proc/1/task/99999999").unwrap_err().raw_os_error();
    println!("nobody's: {nobody:?} {theirs:?}");
    drop(let_go);
    for t in all { t.join().unwrap(); }
    println!("alone again: {}", (0..200).any(|_| { let is = links("/proc/self/task") == 3 && list() == [me]; if !is { std::thread::sleep(Duration::from_millis(5)); } is }));
}
fn main() {
    for a in std::env::args().skip(1) {
        println!("== {a}");
        match a.as_str() {
            "seals" => all_seals(),
            "busy" => busy(),
            "opened" => { let d = format!("/tmp/seals-{}", std::process::id()); fs::create_dir(&d).unwrap(); opened(&d); fs::remove_dir_all(&d).unwrap(); }
            "threads" => threads(),
            _ => { eprintln!("seals seals|busy|opened|threads"); std::process::exit(2) }
        }
    }
}
