//! Separate rooms for programs (46, stage 4b): who shares a folder and a root with whom, user rooms, process rooms, network rooms and the empty root.
//! Only tests use it. `folders` runs on this computer too, and is compared. This computer gives a program in a new user room no rights, so
//! what the rest prints is compared with what the manual pages say.
use std::{ffi::CString, io::Write, os::unix::process::CommandExt, process::Command, sync::atomic::{AtomicI32, Ordering::SeqCst}, time::Duration};

unsafe extern "C" { fn syscall(n: i64, ...) -> i64; fn clone(f: extern "C" fn(*mut u8) -> i32, stack: *mut u8, flags: i32, arg: *mut u8, ...) -> i32; fn fork() -> i32; fn _exit(c: i32) -> !; fn __errno_location() -> *mut i32; }
/// The answer, or the error's number below 0.
macro_rules! call { ($n:expr $(, $a:expr)*) => {{ let r = unsafe { syscall($n as i64 $(, $a as u64)*) }; if r < 0 { -unsafe { *__errno_location() } as i64 } else { r } }} }

const MEMORY: i32 = 0x100;
const FOLDER: i32 = 0x200;
const FILES: i32 = 0x400;
/// What a thread shares besides.
const THREAD: i32 = 0x1_0D00;
const TOLD: i32 = 17;

fn flush() { let _ = std::io::stdout().flush(); }
fn ms(n: u64) { std::thread::sleep(Duration::from_millis(n)); }
fn status(p: i64) -> i32 { let mut s = 0i32; let r = call!(61, p, &raw mut s, 0x4000_0000, 0); if r < 0 { r as i32 } else { s & !0x80 } }
/// Another program that does this, and how it ended when that wasn't by itself.
fn other(name: &str, f: impl FnOnce()) {
    flush();
    let p = unsafe { fork() };
    if p == 0 { call!(37, 10); f(); flush(); unsafe { _exit(0) } }
    let s = status(p as i64);
    if s != 0 { println!("{name}: ended by {}, code {}", s & 127, s >> 8); }
}
static DONE: AtomicI32 = AtomicI32::new(0);
/// Another program or thread made with these flags, once it is through.
fn with(flags: i32, f: extern "C" fn(*mut u8) -> i32) -> i32 {
    // Room for a function that only makes calls. It is never given back: a thread may still stand on it.
    let stack = Box::leak(vec![0u128; 4096].into_boxed_slice());
    DONE.store(0, SeqCst);
    let p = unsafe { clone(f, stack.as_mut_ptr().add(4096) as *mut u8, flags, std::ptr::null_mut()) };
    if p < 0 { return -unsafe { *__errno_location() }; }
    if flags & 0x1_0000 == 0 { return status(p as i64); }
    while DONE.load(SeqCst) == 0 { ms(1); }
    0
}

fn go(to: &str) -> i64 { let c = CString::new(to).unwrap(); call!(80, c.as_ptr()) }
/// The folder this thread is in, and the rights it leaves out.
fn place() -> String {
    let mut b = [0u8; 256];
    let n = call!(79, b.as_mut_ptr(), b.len());
    let left = call!(95, 0);
    call!(95, left);
    format!("{} {left:o}", if n > 0 { String::from_utf8_lossy(&b[..n as usize - 1]).into_owned() } else { n.to_string() })
}
extern "C" fn moves(_: *mut u8) -> i32 { let r = call!(80, c"/usr".as_ptr()); call!(95, 0o70); DONE.store(1, SeqCst); r as i32 }
/// It goes its own way first.
extern "C" fn parts(a: *mut u8) -> i32 { if call!(272, FOLDER) != 0 { DONE.store(1, SeqCst); return 1; } moves(a) }
/// It goes into a user room first, and says nothing of folders.
extern "C" fn leaves(a: *mut u8) -> i32 { if call!(272, USER) != 0 { return 1; } moves(a) }
extern "C" fn becomes(_: *mut u8) -> i32 { let e = Command::new("/proc/self/exe").arg("moves").exec(); eprintln!("{e}"); 1 }
fn folders() {
    let from = || { go("/tmp"); call!(95, 0o22); };
    for (name, flags, f) in [("a program", TOLD, moves as extern "C" fn(*mut u8) -> i32), ("one that shares", FOLDER | TOLD, moves), ("one with its memory too", FOLDER | MEMORY | 0x4000 | TOLD, moves), ("one with only its memory", MEMORY | 0x4000 | TOLD, moves),
        ("one that parts", FOLDER | TOLD, parts), ("one that becomes another", FOLDER | TOLD, becomes), ("a thread", FOLDER | THREAD, moves), ("a thread that doesn't share", THREAD, moves), ("a thread that parts", FOLDER | THREAD, parts)] {
        other(name, || { from(); let r = with(flags, f); println!("{name}: {r}, then {}", place()); });
    }
    other("others", || { from();
        let (go_on, came) = (std::sync::mpsc::channel::<()>(), std::sync::mpsc::channel::<String>());
        let t = std::thread::spawn(move || { came.0.send(place()).unwrap(); go_on.1.recv().unwrap(); place() });
        println!("a thread begins in {}", came.1.recv().unwrap());
        println!("the first one parts: {} {}, {}", call!(272, FOLDER), go("/usr"), place());
        go_on.0.send(()).unwrap();
        println!("the other is still in {}", t.join().unwrap());
        println!("what others see: {:?}", std::fs::read_link("/proc/self/cwd").unwrap()); });
    other("handed on", || { from(); call!(272, FOLDER); go("/usr"); println!("a child of one that parted: {:?}", Command::new("/proc/self/exe").arg("where").output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned())); });
    other("another thread becomes a program", || { from(); let e = std::thread::spawn(|| { call!(272, FOLDER); go("/usr"); Command::new("/proc/self/exe").arg("stands").exec().to_string() }).join().unwrap(); println!("{e}"); });
    // All of it, or nothing.
    other("both", || { from(); println!("folder and files at once: {}", call!(272, 0x600)); });
}

/// Words of a file, or why not.
fn words(at: &str) -> String { std::fs::read_to_string(at).map(|s| s.split_whitespace().collect::<Vec<_>>().join(" ")).unwrap_or_else(|e| format!("{}", -e.raw_os_error().unwrap_or(0))) }
/// Writes it in one piece: how much, or the error.
fn write(at: &str, text: &str) -> i64 {
    let c = CString::new(at).unwrap();
    let f = call!(2, c.as_ptr(), 1);
    if f < 0 { return f * 100; }
    let r = call!(1, f, text.as_ptr(), text.len());
    call!(3, f);
    r
}
const USER: u64 = 0x1000_0000;
const DENY: &str = "/proc/self/setgroups";
const GROUP_MAP: &str = "/proc/self/gid_map";
const USER_MAP: &str = "/proc/self/uid_map";
/// A user room for this program, in which it is called this.
fn enter(inside: u32, outside: u32) -> [i64; 4] { let l = format!("{inside} {outside} 1\n"); [call!(272, USER), write(DENY, "deny"), write(GROUP_MAP, &l), write(USER_MAP, &l)] }
/// The rights this thread has, uses and hands on, as `capget` tells them.
fn rights() -> [u64; 3] {
    let (h, mut d) = ([0x2008_0522u32, 0], [0u32; 6]);
    if call!(125, h.as_ptr(), d.as_mut_ptr()) != 0 { return [u64::MAX; 3]; }
    [1, 0, 2].map(|i| d[i] as u64 | (d[i + 3] as u64) << 32)
}
fn give_up(has: u64, now: u64, heirs: u64) -> i64 { let h = [0x2008_0522u32, 0]; let d = [now, has, heirs].map(|v| v as u32).into_iter().chain([now, has, heirs].map(|v| (v >> 32) as u32)).collect::<Vec<_>>(); call!(126, h.as_ptr(), d.as_ptr()) }
/// What all calls that say who one is say.
fn who() -> String {
    let mut r = [0u32; 6];
    (call!(118, &raw mut r[0], &raw mut r[1], &raw mut r[2]), call!(120, &raw mut r[3], &raw mut r[4], &raw mut r[5]));
    let mut s = [0u64; 18];
    call!(4, c"/etc/hostname".as_ptr(), s.as_mut_ptr());
    let mut x = [0u32; 64];
    call!(332, -100i64, c"/etc/hostname".as_ptr(), 0, 0x7FF, x.as_mut_ptr());
    let (mut f, mut c, mut l) = ([0i32; 2], [0u32; 3], 12u32);
    call!(53, 1, 1, 0, f.as_mut_ptr());
    call!(55, f[0], 1, 17, c.as_mut_ptr(), &raw mut l);
    let m = 1u64 << 9;
    let mut info = [0u32; 32];
    (call!(14, 0, &raw const m, 0, 8), call!(62, call!(39), 10), call!(128, &raw const m, info.as_mut_ptr(), 0, 8));
    let lines = std::fs::read_to_string("/proc/self/status").unwrap().lines().filter(|l| l.starts_with("Uid") || l.starts_with("Gid")).map(|l| l.split_whitespace().collect::<Vec<_>>().join(" ")).collect::<Vec<_>>();
    format!("{:?} {r:?} stat {:?} statx {:?} peer {:?} signal {} {lines:?}", [102, 104, 107, 108].map(|n| call!(n)), [(s[3] >> 32) as u32, s[4] as u32], [x[5], x[6]], &c[1..], info[5])
}
fn users() {
    println!("outside: {} | {:?} | {} {}", who(), rights(), words(USER_MAP), words(DENY));
    other("begins", || { let r = call!(272, USER); println!("a new room: {r}, {}\n  {:x?} | {} | {} {}", who(), rights(), words(USER_MAP), words(GROUP_MAP), words(DENY));
        println!("another before the map: {}", call!(272, USER));
        println!("the maps: {:?} {:?} {:?}", [write(USER_MAP, "1000 1 1"), write(USER_MAP, "0 0 2"), write(USER_MAP, "0 0 1\n1 1 1\n"), write(GROUP_MAP, "1000 0 1")], [write(DENY, "deny"), write(GROUP_MAP, "1001 0 1\n"), write(USER_MAP, "1000 0 1\n")], [write(DENY, "allow"), write(GROUP_MAP, "1001 0 1\n"), write(USER_MAP, "1000 0 1\n")]);
        println!("with them: {}\n  {} | {} {}", who(), words(USER_MAP), words(GROUP_MAP), words(DENY));
        println!("setting them: {:?} {:?}", [105, 113, 117].map(|n| (call!(n, 1000, 1000, 1000), call!(n, 0, 0, 0))), [106, 114, 119].map(|n| (call!(n, 1001, 1001, 1001), call!(n, 1000, 1000, 1000))));
        println!("groups: {} {}", call!(116, 0, 0), call!(115, 0, 0));
        let f = "/tmp/rooms-owner"; std::fs::write(f, "").unwrap(); let c = CString::new(f).unwrap();
        println!("giving away: {:?}", [(1000, 1001), (0, 0), (u32::MAX, 1001), (1000, 5)].map(|(u, g)| call!(92, c.as_ptr(), u, g)));
        println!("another room: {:?}, {:?}", enter(5, 1000), who().split(" stat").next()); });
    // Threads that the new program left behind may still be on their way out. They are nobody's any more.
    other("threads before", || { for _ in 0..8 { std::thread::spawn(|| ms(3000)); } ms(5); println!("{}", Command::new("/proc/self/exe").arg("at once").exec()); });
    other("starts", || { enter(1000, 0); let _ = Command::new("/proc/self/exe").arg("values").status(); });
    other("starts as 0", || { enter(0, 0); let _ = Command::new("/proc/self/exe").arg("values").status(); call!(157, 38, 1, 0, 0, 0); give_up(0x20_0000, 0, 0); let _ = Command::new("/proc/self/exe").arg("values").status(); });
    other("gives up", || { call!(272, USER);
        println!("rights: {:?} then {:x?}", [give_up(0x20_0001, 0x20_0000, 0), give_up(0x20_0002, 0, 0), give_up(1, 0x20_0000, 0), give_up(0x20_0001, 0, 4)], rights());
        // The same rights again, so that a yes changes nothing: for its maker, for itself by its number.
        println!("by number: {:?}", [call!(110), call!(39)].map(|n| call!(126, [0x2008_0522u32, n as u32].as_ptr(), [0x20_0000u32, 0x20_0001, 0, 0, 0, 0].as_ptr())));
        println!("a thread has its own: {:x?}, {:x?}", std::thread::spawn(|| { give_up(0, 0, 0); rights() }).join().unwrap(), rights());
        give_up(0, 0, 0); println!("without them: {:?}", [write(DENY, "deny"), write(USER_MAP, "0 0 1")]); });
    // The maker writes the maps from outside; a stronger one is not borrowed.
    other("from outside", || { let (mut a, mut b) = ([0i32; 2], [0i32; 2]); (call!(22, a.as_mut_ptr()), call!(22, b.as_mut_ptr()));
        flush();
        let p = call!(56, USER | 17, 0, 0, 0, 0);
        if p == 0 { let mut c = 0u8; call!(1, b[1], &raw const c, 1); call!(0, a[0], &raw mut c, 1); println!("called now: {} {}", call!(102), call!(104)); flush(); unsafe { _exit(0) } }
        let (mut c, at) = (0u8, |f: &str| format!("/proc/{p}/{f}")); call!(0, b[0], &raw mut c, 1);
        println!("from outside: {:?} {}", [write(&at("setgroups"), "deny"), write(&at("gid_map"), "8 0 1"), write(&at("uid_map"), "7 0 1")], words(&at("uid_map")));
        call!(1, a[1], &raw const c, 1); println!("it ended: {}", status(p)); });
    other("not together", || println!("not together: {:?} {}", [USER | 0x200 | 17, USER | 0x1_0F00].map(|f| call!(56, f, 0, 0, 0, 0)), std::thread::spawn(|| call!(272, USER)).join().unwrap()));
    other("beside", || { go("/tmp"); call!(95, 0o22); println!("one that shares a folder and goes: {}, then {}", with(FOLDER | TOLD, leaves), place()); });
    other("deep", || { let mut n = 0; let last = loop { let r = enter(0, 0); if r[0] != 0 { break r } n += 1; }; println!("deep: {n}, then {last:?}"); });
    other("nothing else", || { println!("others in /proc: {:?}", ["/proc/self/status", "/proc/self/comm", "/proc/uptime", "/proc/self/new"].map(|f| write(f, "x")));
        println!("in pieces: {:?}", { call!(272, USER); let f = call!(2, c"/proc/self/setgroups".as_ptr(), 2); [call!(18, f, c"deny".as_ptr(), 4, 1), call!(1, f, c"deny".as_ptr(), 2), call!(1, f, c"deny".as_ptr(), 4), call!(1, f, c"deny".as_ptr(), 4)] });
        println!("not in a user room: {:?}", [call!(0xA006, 7), call!(0xA00E, 1), call!(103, 10, 0, 0)]); });
}
/// The start-up values 11 to 14, and the rights.
fn values() { unsafe extern "C" { fn getauxval(n: u64) -> u64; } println!("started: {:?} {:x?}", [11, 12, 13, 14].map(|n| unsafe { getauxval(n) }), rights()); }

/// A helper that shares folder and memory goes into an empty root for its maker, as Chromium's does.
extern "C" fn empties(_: *mut u8) -> i32 { let r = call!(161, c"/proc/self/fdinfo/".as_ptr()); if r != 0 { return -r as i32; } -call!(80, c"/".as_ptr()) as i32 }
fn empty() -> i32 { with(FOLDER | MEMORY | 0x4000 | TOLD, empties) >> 8 }
/// The error, or that it worked and what came of it was closed.
fn tried(r: i64) -> i64 { if r > 2 { call!(3, r); 1 } else { r } }
fn names(f: i64) -> Vec<String> {
    let mut b = [0u8; 4096];
    let (n, mut at, mut v) = (call!(217, f, b.as_mut_ptr(), 4096), 0, Vec::new());
    while (at as i64) < n { let len = u16::from_le_bytes([b[at + 16], b[at + 17]]) as usize; v.push(b[at + 19..at + len].iter().take_while(|b| **b != 0).map(|b| *b as char).collect()); at += len; }
    v
}
/// What a path does in the calls that take one, from this folder.
fn paths(dir: i64, p: &str) -> Vec<i64> {
    let c = CString::new(p).unwrap();
    let (c, mut b) = (c.as_ptr(), [0u64; 64]);
    let b = b.as_mut_ptr();
    vec![tried(call!(257, dir, c, 0)), tried(call!(257, dir, c, 0x20_0000)), call!(262, dir, c, b, 0), call!(262, dir, c, b, 0x100), call!(332, dir, c, 0, 0x7FF, b), call!(269, dir, c, 0), call!(267, dir, c, b, 64), call!(268, dir, c, 0o755),
        call!(260, dir, c, -1i64, -1i64, 0), call!(280, dir, c, 0, 0)]
}
/// The same for those that make something.
fn makes(dir: i64, p: &str) -> Vec<i64> {
    let c = CString::new(p).unwrap();
    let c = c.as_ptr();
    vec![tried(call!(257, dir, c, 0o101, 0o600)), call!(258, dir, c, 0o700), call!(259, dir, c, 0o100600, 0), call!(259, dir, c, 0o010600, 0), call!(266, c"x".as_ptr(), dir, c)]
}
fn root() {
    // Only with the right, only there, and only what is a folder.
    let to = |p: &str| { let c = CString::new(p).unwrap(); call!(161, c.as_ptr()) };
    println!("without a right: {:?}", ["/proc/self/fdinfo", "/", "/tmp", "/nothing", "/etc/hostname"].map(to));
    other("right", || { enter(1000, 0); println!("elsewhere: {:?}", ["/", "/tmp", "/proc", "/proc/self", "/proc/self/fd", "/nothing", "/etc/hostname", "/proc/self/fdinfo/3"].map(to)); });
    other("inside", || { enter(1000, 0); go("/tmp");
        let c = |p: &str| CString::new(p).unwrap();
        let (proc, etc) = (call!(2, c("/proc").as_ptr(), 0x20_0000), call!(2, c("/etc").as_ptr(), 0x20_0000));
        let hello = call!(2, c("/programs/rooms").as_ptr(), 0);
        // Programs that name their loader. In there, one that AXIOM has is as absent as one that nobody has.
        let named = ["/axiom/shell", "/axiom/nothing"].map(|l| [("script", format!("#!{l}\n").into_bytes()), ("program", needs(l))].map(|(kind, b)| { let at = format!("/tmp/rooms{}-{kind}", l.replace('/', "-")); std::fs::write(&at, b).unwrap(); let at = c(&at); call!(90, at.as_ptr(), 0o755); call!(2, at.as_ptr(), 0) }));
        println!("the helper: {}, now in {}", empty(), place());
        println!("through what is no folder: {:?}", [hello, pipe()[0], call!(41, 1, 1, 0)].map(|f| call!(257, f, c("..").as_ptr(), 0x20_0000)));
        println!("the root itself: {:?}", ["/", ".", "..", "/..", "/../..", "/."].map(|p| paths(-100, p)));
        println!("a name in it: {:?}", ["/proc", "/etc/hostname", "etc", "../etc", "/proc/self/fd/0", "/dev/null"].map(|p| paths(-100, p)));
        println!("taking it away: {:?}", ["/", "/etc", "/proc"].map(|p| { let c = c(p); [call!(263, -100i64, c.as_ptr(), 0), call!(263, -100i64, c.as_ptr(), 0x200)] }));
        println!("making one: {:?}", ["/x", "x", "/x/y"].map(|p| makes(-100, p)));
        let f = call!(2, c("/").as_ptr(), 0x20_0000);
        println!("listed: {:?}, through it: {:?} {:?} {:?}", names(f), paths(f, "etc/hostname"), paths(f, "../etc"), makes(f, "x"));
        println!("its rights and times: {:?}", [call!(91, f, 0o777), call!(280, f, 0, 0, 0), call!(93, f, -1i64, -1i64)]);
        let (n, h, moved) = (c("x"), c("hostname"), c("rooms-moved"));
        println!("moved into it: {:?}", [call!(264, etc, h.as_ptr(), f, n.as_ptr()), call!(265, etc, h.as_ptr(), f, n.as_ptr(), 0), call!(264, f, n.as_ptr(), etc, moved.as_ptr())]);
        // What was open before works on, as on Linux. A link with a whole path begins at the empty root.
        println!("an older folder: {:?} {:?}", paths(etc, "hostname"), paths(etc, "../etc/hostname"));
        println!("older /proc: {:?}", ["self/fd", "self/status", "self/cwd", "self/exe", "self/root", "1/cwd"].map(|p| paths(proc, p)[2]));
        let mut b = [0u8; 256];
        println!("read: {:?}", ["self/cwd", "self/exe"].map(|p| { let n = call!(267, proc, c(p).as_ptr(), b.as_mut_ptr(), 256); String::from_utf8_lossy(&b[..n.max(0) as usize]).into_owned() }));
        println!("by its number: {:?}", [paths(proc, &format!("self/fd/{etc}"))[2], paths(proc, &format!("self/fd/{etc}/hostname"))[2], paths(proc, &format!("self/fd/{f}/etc"))[2]]);
        println!("back in: {} {}", call!(81, etc), place());
        println!("from there: {:?} {:?} {:?}", paths(-100, "hostname")[2], paths(-100, "/etc/hostname")[2], paths(-100, "/")[2]);
        println!("and back: {} {}", go("/"), place());
        // Names of sockets, starting programs, and what AXIOM itself would look up for one.
        let mut at = [0u8; 110]; at[0] = 1; at[2..14].copy_from_slice(b"/tmp/.X11-un");
        println!("sockets: {:?}", [call!(49, call!(41, 1, 1, 0), at.as_ptr(), 14), call!(42, call!(41, 1, 1, 0), at.as_ptr(), 14)]);
        let none = [std::ptr::null::<u8>()];
        println!("programs: {:?}", [call!(59, c("/bin/sh").as_ptr(), none.as_ptr(), none.as_ptr()), call!(322, etc, c("../bin/bash").as_ptr(), none.as_ptr(), none.as_ptr(), 0)]);
        println!("a loader that is there, and one that isn't: {:?}", named.map(|p| p.map(|f| call!(322, f, c"".as_ptr(), none.as_ptr(), none.as_ptr(), 0x1000))));
        println!("another room, another root: {} {} {}", call!(272, USER), empty(), to("/"));
        println!("AXIOM's own calls: {:?}", [0xA000, 0xA001, 0xA002, 0xA005, 0xA006, 0xA007, 0xA008, 0xA00B, 0xA00C, 0xA00D, 0xA00E, 0xA00F].map(|n| call!(n, 0, 0, 0, 0, 0)));
        // A child has it too, and one that shares nothing else.
        other("child", || println!("a child: {:?} {}", paths(-100, "/etc")[2], place()));
        // A static program by its number runs, and is as shut in as before.
        let args = [c("rooms"), c("where"), c("looks")]; let args = args.iter().map(|a| a.as_ptr()).chain([std::ptr::null()]).collect::<Vec<_>>();
        flush();
        println!("by its number: {}", call!(322, hello, c("").as_ptr(), args.as_ptr(), none.as_ptr(), 0x1000)); });
    // The one that goes in alone leaves the others where they are, and the empty folder is empty also for whoever gets it.
    other("alone", || { enter(1000, 0); go("/tmp"); extern "C" fn alone(_: *mut u8) -> i32 { call!(272, FOLDER); empties(std::ptr::null_mut()) }
        println!("one that parts first: {}, {} {}", with(FOLDER | TOLD, alone) >> 8, place(), std::path::Path::new("/etc/hostname").exists());
        extern "C" fn opens(_: *mut u8) -> i32 { empties(std::ptr::null_mut()); call!(2, c"/".as_ptr(), 0x20_0000) as i32 }
        let f = with(FILES | TOLD, opens) >> 8;
        println!("handed out: {:?} {:?} {} {}", names(f as i64), paths(f as i64, "etc/hostname")[2], call!(81, f), place());
        println!("in it, with a root of one's own: {:?} {:?}", paths(-100, "etc")[2], paths(-100, "/etc")[2]); });
}
/// A file by its number is that file, not what has its name by now.
fn numbers() {
    let c = |p: &str| CString::new(p).unwrap();
    let args = [c("rooms"), c("where")]; let args = args.iter().map(|a| a.as_ptr()).chain([std::ptr::null()]).collect::<Vec<_>>();
    let none = [std::ptr::null::<u8>()];
    std::fs::copy("/programs/rooms", "/tmp/one").unwrap();
    let f = call!(2, c("/tmp/one").as_ptr(), 0x8_0000);
    let run = |f: i64| { flush(); let p = unsafe { fork() }; if p == 0 { unsafe { _exit(-call!(322, f, c("").as_ptr(), args.as_ptr(), none.as_ptr(), 0x1000) as i32) } } status(p as i64) };
    println!("its name is its own: {}", run(f));
    std::fs::copy("/bin/busybox", "/tmp/two").unwrap();
    std::fs::rename("/tmp/two", "/tmp/one").unwrap();
    println!("another has it: {}", run(f));
    std::fs::remove_file("/tmp/one").unwrap();
    println!("nobody has it: {}, a pipe: {}", run(f), { let mut p = [0i32; 2]; call!(22, p.as_mut_ptr()); run(p[0] as i64) });
}
fn looks() { println!("it looks: {:?} {:?}", paths(-100, "/etc")[2], paths(-100, ".")[2]); }

const PIDS: u64 = 0x2000_0000;
/// A copy of this program with a room or more of its own, that does this. Its number.
fn apart(flags: u64, f: impl FnOnce()) -> i64 {
    flush();
    let p = call!(56, flags | 17, 0, 0, 0, 0);
    if p == 0 { call!(37, 10); f(); flush(); unsafe { _exit(0) } }
    p
}
/// The same in both kinds of room, as user 0 of the new one, and how it ended.
fn inside(name: &str, f: impl FnOnce()) { let p = apart(USER | PIDS, || { named(); f() }); let s = if p < 0 { p as i32 } else { status(p) }; if s != 0 { println!("{name}: {}", how(s)); } }
/// What a program in a user room that was made with it does first.
fn named() { write(DENY, "deny"); write(GROUP_MAP, "0 0 1"); write(USER_MAP, "0 0 1"); }
fn how(s: i32) -> String { if s < 0 { format!("no: {s}") } else if s & 127 != 0 { format!("ended by {}", s & 127) } else { format!("code {}", s >> 8) } }
fn me() -> [i64; 5] { [call!(39), call!(186), call!(110), call!(111), call!(124, 0)] }
fn handler(sig: i32, h: u64) { unsafe extern "C" { fn signal(s: i32, h: u64) -> u64; } unsafe { signal(sig, h); } }
static HEARD: AtomicI32 = AtomicI32::new(0);
extern "C" fn hears(_: i32) { HEARD.fetch_add(1, SeqCst); }
fn block(sigs: &[i32]) { let set = sigs.iter().fold(0u64, |a, s| a | 1 << (s - 1)); call!(14, 0, &raw const set, 0, 8); }
/// Waits for this signal: its number, what it is for, who sent it and that one's user.
fn sent(sig: i32) -> [i32; 4] { let (set, mut i, t) = (1u64 << (sig - 1), [0i32; 32], [3u64, 0]); let r = call!(128, &raw const set, i.as_mut_ptr(), t.as_ptr(), 8); if r < 0 { [r as i32, 0, 0, 0] } else { [i[0], i[2], i[4], i[5]] } }
/// Signal 34 with the words that the C library's `sigqueue` sends: this number and the user.
fn queue(to: i64, from: i32) { let mut i = [0i32; 32]; (i[2], i[4], i[5]) = (-1, from, call!(102) as i32); call!(129, to, 34, i.as_ptr()); }
/// A Linux program of nothing but a header, which says who is to load it.
fn needs(loader: &str) -> Vec<u8> {
    let mut b = vec![0u8; 120];
    b[..8].copy_from_slice(b"\x7fELF\x02\x01\x01\0");
    let long = loader.len() as u64 + 1;
    for (at, size, n) in [(16, 2, 3u64), (18, 2, 62), (20, 4, 1), (32, 8, 64), (52, 2, 64), (54, 2, 56), (56, 2, 1), (64, 4, 3), (72, 8, 120), (96, 8, long), (104, 8, long)] { b[at..at + size].copy_from_slice(&n.to_le_bytes()[..size]); }
    b.extend(loader.bytes()); b.push(0); b
}
/// Whether the place after the last name in `/proc` is the number of names.
fn places() -> bool {
    let (f, mut b, mut names, mut last) = (call!(2, c"/proc".as_ptr(), 0x20_0000), vec![0u8; 65536], 0, 0);
    loop {
        let n = call!(217, f, b.as_mut_ptr(), b.len()); if n <= 0 { break; }
        let mut at = 0; while at < n as usize { names += 1; last = u64::from_le_bytes(b[at + 8..at + 16].try_into().unwrap()); at += u16::from_le_bytes([b[at + 16], b[at + 17]]) as usize; }
    }
    call!(3, f); names > 2 && names == last
}
fn pipe() -> [i64; 2] { let mut p = [0i32; 2]; call!(22, p.as_mut_ptr()); p.map(|n| n as i64) }
/// Says something small to whoever waits in `hear`.
fn say(p: [i64; 2], n: i64) { call!(1, p[1], &raw const n, 8); }
/// -1: nobody is left who could say something.
fn hear(p: [i64; 2]) -> i64 { let mut n = 0i64; if call!(0, p[0], &raw mut n, 8) == 8 { n } else { -1 } }
/// The programs that `/proc` lists, and how many of them this one finds.
fn listed(proc: i64) -> (usize, usize) {
    let f = call!(257, proc, c".".as_ptr(), 0x20_0000);
    let all: Vec<_> = names(f).into_iter().filter(|n| n.bytes().all(|b| b.is_ascii_digit())).collect();
    call!(3, f);
    let mut b = [0u64; 32];
    (all.len(), all.iter().filter(|n| { let c = CString::new(format!("{n}/status")).unwrap(); call!(262, proc, c.as_ptr(), b.as_mut_ptr(), 0) == 0 }).count())
}
fn lock(f: i64, cmd: i64, kind: u16) -> (i64, i32) { let mut l = [kind as u64, 0, 0, 0]; let r = call!(72, f, cmd, l.as_mut_ptr()); (r, l[3] as i32) }
/// Sends one byte and says who it is from, or lets the kernel say it.
fn letter(s: i64, from: Option<i32>) -> i64 {
    let b = b'x';
    let v = [&raw const b as u64, 1];
    let c = [28u64, 1 | 2 << 32, from.unwrap_or(0) as u32 as u64, 0];
    let m = [0u64, 0, v.as_ptr() as u64, 1, if from.is_some() { c.as_ptr() as u64 } else { 0 }, if from.is_some() { 32 } else { 0 }, 0];
    call!(46, s, m.as_ptr(), 0)
}
/// Whose letter it is.
fn read_letter(s: i64) -> i32 {
    let (mut b, mut c) = (0u8, [0u64; 8]);
    let v = [&raw mut b as u64, 1];
    let mut m = [0u64, 0, v.as_ptr() as u64, 1, c.as_mut_ptr() as u64, 64, 0];
    let r = call!(47, s, m.as_mut_ptr(), 0x40);
    if r < 0 { r as i32 } else { c[2] as i32 }
}
fn peer(s: i64) -> i32 { let (mut c, mut l) = ([0i32; 3], 12u32); call!(55, s, 1, 17, c.as_mut_ptr(), &raw mut l); c[0] }
fn crash() { unsafe { std::ptr::null_mut::<u8>().write_volatile(1); } }

/// Rooms with numbers of their own: who is called what, who can be named and seen, and what number 1 is for.
fn counts() {
    println!("without a right: {:?}", [PIDS, PIDS | 0x1_0D00, PIDS | USER | 0x1_0D00].map(|f| { let r = call!(56, f, 0, 0, 0, 0); if r == 0 { unsafe { _exit(0) } } r }));
    println!("later children only: {}", call!(272, PIDS));
    // `/proc` is made anew at each look: whatever a yes was said to would be gone, or there again.
    println!("made and taken away in /proc: {:?}", [call!(83, c"/proc/x".as_ptr(), 0o755), call!(88, c"/".as_ptr(), c"/proc/x".as_ptr()), call!(133, c"/proc/self/x".as_ptr(), 0o010600, 0), call!(87, c"/proc/version".as_ptr()), call!(84, c"/proc/self/task".as_ptr()), call!(84, c"/proc/self".as_ptr())]);
    // What AXIOM and `kill` say of a signal, a program may say only to itself. Signal 0 only asks.
    println!("with the sender's own words: {:?}", [call!(110), call!(39)].map(|n| [0, -6, -1].map(|code| { let mut i = [0i32; 32]; i[2] = code; call!(129, n, 0, i.as_ptr()) })));
    // In a session of its own, so that signals to its group reach only what this part made.
    other("numbers", || { call!(112);
        for s in [10, 12] { handler(s, hears as *const () as u64); }
        let (outer_proc, f) = (call!(2, c"/proc".as_ptr(), 0x20_0000), call!(2, c"/tmp/rooms-lock".as_ptr(), 0o102, 0o600));
        println!("a lock outside: {:?}", lock(f, 6, 1).0);
        let mut s = [0i32; 2]; call!(53, 1, 1, 0, s.as_mut_ptr()); let s = s.map(|n| n as i64);
        let (on, one) = (1i32, call!(39)); for s in s { call!(54, s, 1, 16, &raw const on, 4); }
        let ready = pipe();
        block(&[17]);
        println!("a letter with another's name: {}, with its own: {} {}", letter(s[0], Some(1)), letter(s[0], Some(one as i32)), read_letter(s[1]) as i64 == one);
        letter(s[0], None);
        let p = apart(USER | PIDS, || { named();
            println!("number 1 is {:?}, set_tid_address {}", me(), call!(218, 0));
            println!("reaches out: {:?}", [call!(62, one, 0), call!(62, 2, 0), call!(62, -one, 0), call!(200, one, 0), call!(234, one, one, 0), call!(121, one), call!(124, one), call!(109, one, 0), call!(302, one, 7, 0, 0), call!(204, one, 8, &raw const on), call!(61, one, 0, 0, 0), call!(125, [0x2008_0522u32, one as u32].as_ptr(), 0)]);
            println!("to all and to its group: {:?}", [call!(62, -1i64, 10), call!(62, 0, 12), HEARD.load(SeqCst) as i64]);
            println!("a letter from outside: {}, the peer {}, one with outer names: {}, {}", read_letter(s[1]), peer(s[0]), letter(s[1], Some(one as i32)), letter(s[1], Some(1)));
            println!("a lock of somebody outside: {:?}", lock(f, 5, 1));
            println!("a session: {}, {:?}", call!(112), me());
            let (mut there, mut own) = (0i32, 0i32);
            flush();
            let p = call!(56, 0x110_0000 | 17, 0, &raw mut there, &raw mut own, 0);
            if p == 0 { println!("a child is {:?}, and was told {own}", me()); println!("signals to number 1: {:?}", [9, 19, 15, 0].map(|s| call!(62, 1, s))); flush(); unsafe { _exit(call!(62, 1, 10) as i32) } }
            println!("its maker calls it {p} {there}, it ended: {}, heard {}", how(status(p)), HEARD.load(SeqCst));
            println!("a thread: {}, a child of it: {}", std::thread::spawn(|| call!(186)).join().unwrap(), std::thread::spawn(|| { let p = apart(0, || ()); status(p); p }).join().unwrap());
            println!("in groups: {:?}", { let p = apart(0, || ms(3000)); let r = [call!(109, p, p), call!(121, p), call!(109, p, 1), call!(121, p), call!(109, p, 77), call!(62, -1i64, 9), status(p) as i64]; r });
            println!("another room in it: {}", { flush(); let p = call!(56, PIDS | 0x100_0000 | 17, 0, 0, &raw mut own, 0); if p == 0 { println!("deeper it is {:?}, told {own}", me()); flush(); unsafe { _exit(0) } } format!("{p}, {}", how(status(p))) });
            // Who sent a signal is told by the room of whoever hears it.
            block(&[10, 17]);
            let p = apart(0, || { call!(62, 1, 10); });
            println!("from a child: {:?}, the first end that nobody asked about: {:?}", { let x = sent(10); [x[0] as i64, (x[2] as i64 == p) as i64, x[3] as i64] }, sent(17));
            status(p);
            println!("in /proc: {:?} {:?}, self is {}, who made it: {}", listed(outer_proc), listed(call!(2, c"/proc".as_ptr(), 0x20_0000)), { let l = std::fs::read_link("/proc/self").unwrap(); l.to_string_lossy() != "1" && l.to_string_lossy() != one.to_string() }, words(&format!("/proc/{one}/comm")));
            let there = CString::new(format!("{one}/status")).unwrap(); println!("by a folder from outside: {}", call!(257, outer_proc, there.as_ptr(), 0));
            // Whoever is outside is told about by nothing: not by what can't be deleted, made or started, nor by how far a listing got.
            println!("a folder outside, and nobody's: {:?}", [one, 99_999].map(|n| { let c = CString::new(format!("/proc/{n}")).unwrap(); [call!(84, c.as_ptr()), call!(87, c.as_ptr()), call!(82, c.as_ptr(), c"/tmp/rooms-x".as_ptr()), call!(83, c.as_ptr(), 0o755)] }));
            println!("started through it: {:?}", [one, 99_999].map(|n| [format!("#!/proc/{n}/cmdline\n").into_bytes(), needs(&format!("/proc/{n}/cmdline"))].map(|b| { std::fs::write("/tmp/rooms-start", b).unwrap(); call!(90, c"/tmp/rooms-start".as_ptr(), 0o755); call!(59, c"/tmp/rooms-start".as_ptr(), [0u64; 1].as_ptr(), [0u64; 1].as_ptr()) })));
            println!("a listing's places are those of what it shows: {}", places());
            block(&[34]);
            let own = call!(39);
            let p = apart(0, || { enter(5, 0); queue(own, call!(39) as i32); });
            println!("words of a child that calls itself 5: {:?}", { let x = sent(34); [x[1] as i64, (x[2] as i64 == p) as i64, x[3] as i64] }); status(p);
            letter(s[1], None);
            say(ready, 1);
            println!("words from outside: {:?}", sent(34));
            println!("now one from outside: {:?}", sent(10)); });
        println!("made: {}", p > one);
        hear(ready);
        println!("a letter from inside: {}, heard {}", read_letter(s[0]) as i64 == p, HEARD.load(SeqCst));
        // It waits for this one, and only until 3 seconds are over.
        queue(p, one as i32);
        call!(62, p, 10);
        println!("it ended: {}", how(status(p)));
        let x = sent(17); println!("told outside: {:?}", [x[0] as i64, x[1] as i64, (x[2] as i64 == p) as i64]); });
    // This room alone is enough: no empty root, and the network is everybody's. The clock's page is there for all, and says only that this program has no memory in its place.
    inside("AXIOM's own calls", || println!("AXIOM's own calls: {:?}, the clock's page: {}", [0xA000, 0xA001, 0xA002, 0xA005, 0xA006, 0xA007, 0xA008, 0xA00B, 0xA00C, 0xA00D, 0xA00E, 0xA00F].map(|n| call!(n, 0, 0, 0, 0, 0)), call!(0xA00A)));
    // A signal to everybody goes past number 1, whoever in the room sends it. This child sees nobody else.
    inside("to all", || { handler(10, hears as *const () as u64); let p = apart(0, || println!("to all: {}", call!(62, -1i64, 10))); status(p); println!("number 1 heard {}", HEARD.load(SeqCst)); });
    // What it has no handler for is nothing to number 1, but for 9 and 19.
    other("signals from outside", || {
        let say_so = pipe();
        for sig in [15, 1, 2, 9] { let p = apart(USER | PIDS, || { say(say_so, 1); ms(3000); }); hear(say_so); call!(62, p, sig); ms(50); let s = call!(61, p, 0, 1, 0); println!("{sig}: {}", if s == 0 { call!(62, p, 9); format!("goes on, then {}", how(status(p))) } else { "ended".into() }); } });
    // Its children can't end or stop it as a part of their group, and its own timers can't either.
    inside("9 and 19", || { let r = [9, 19].map(|s| { let p = apart(0, || { call!(62, 0, s); }); let was = call!(247, 1, p, [0u8; 128].as_mut_ptr(), 0x0100_0006, 0); call!(62, p, 9); (was, how(status(p))) }); println!("9 and 19 from a child to its group: {r:?}, and number 1 goes on");
        for s in [9, 19] { let (to, mut id) = ([0u64, s, 0, 0, 0, 0, 0, 0], 0i32); println!("a timer of its own with {s}: {} {}", call!(222, 1, to.as_ptr(), &raw mut id), call!(223, id, 0, [0u64, 0, 0, 1_000_000].as_ptr(), 0)); flush(); ms(20); }
        println!("and it goes on"); });
    other("the first thread goes", || { go("/etc"); let p = pipe(); std::thread::spawn(move || { call!(272, FOLDER); go("/tmp"); say(p, 1); ms(20); println!("the first thread has gone: {}, others see {:?}", place(), std::fs::read_link("/proc/self/cwd").unwrap()); flush(); call!(231, 0); }); hear(p); flush(); call!(60, 0); });
    inside("number 1 crashes", crash);
    inside("it ends itself", || { for s in [15, 9, 6, 19, 13] { call!(62, 1, s); } println!("it is still there"); });
    inside("it aborts", || std::process::abort());
    inside("its own filter", || { // The number of the call; is it 102? then the end of the program (0x80000000), else yes.
        let step = |code: u16, yes: u8, no: u8, k: u32| code as u64 | (yes as u64) << 16 | (no as u64) << 24 | (k as u64) << 32;
        let list = [step(0x20, 0, 0, 0), step(0x15, 0, 1, 102), step(6, 0, 0, 0x8000_0000), step(6, 0, 0, 0x7FFF_0000)]; let f = [4u64, list.as_ptr() as u64]; call!(157, 38, 1, 0, 0, 0); println!("filter: {}", call!(317, 1, 0, f.as_ptr())); flush(); call!(102); println!("it went on"); });
    // Orphans stay in the room, whoever outside asked for them.
    other("orphans", || { call!(157, 36, 1, 0, 0, 0);
        inside("orphans", || { let p = pipe();
            let kid = apart(0, || { apart(0, || { while call!(110) != 1 { ms(1); if call!(110) == 0 { break; } } say(p, call!(110)); }); });
            println!("a child of the child: {}, then {}, it is number {}", how(status(kid)), hear(p), call!(61, -1i64, 0, 0, 0)); }); });
    other("the end", || { let p = pipe();
        // With number 1 everything ends, also deeper rooms and what hears no signal, and before anybody is told.
        let one = apart(USER | PIDS, || { named(); for _ in 0..3 { apart(0, || { for s in [1, 2, 15] { handler(s, 1); } say(p, 1); loop { ms(1000); } }); }
            apart(PIDS, || { apart(0, || { say(p, 1); loop { ms(1000); } }); say(p, 1); loop { ms(1000); } });
            let quits = apart(0, || { call!(112); apart(0, || { say(p, 1); loop { ms(1000); } }); }); status(quits);
            for _ in 0..6 { hear(p); } });
        call!(3, p[1]);
        let s = status(one);
        // Not waiting: the last one that could write is gone by now.
        call!(72, p[0], 4, 0o4000);
        let mut b = 0u64;
        println!("the end: {}, and then the pipe says {}", how(s), call!(0, p[0], &raw mut b, 8)); });
    // The thread that waits has its turn before those in the room: it came after number 1 and before them.
    other("the end, told", || { let (p, go) = (pipe(), pipe());
        let one = apart(USER | PIDS, || { named(); hear(go); for _ in 0..3 { apart(0, || loop { ms(1000); }); } });
        call!(3, p[1]);
        let (s, left) = std::thread::spawn(move || { say(go, 1); let s = status(one); call!(72, p[0], 4, 0o4000); let mut b = 0u64; (s, call!(0, p[0], &raw mut b, 8)) }).join().unwrap();
        println!("told to a newer thread: {}, and then the pipe says {left}", how(s)); });
    // As deep as may be.
    fn deeper(n: u32, p: [i64; 2]) { let r = apart(PIDS, || deeper(n + 1, p)); if r < 0 { say(p, n as i64 * 100 - r); } else { status(r); } }
    other("deep", || { let p = pipe(); inside("deep", || deeper(1, p)); println!("so many in each other, and then: {}", hear(p)); });
    println!("nobody is left: {}", call!(61, -1i64, 0, 1, 0));
}

const NET: u64 = 0x4000_0000;
/// An Internet address: the family, the port, the address.
fn far(a: [u8; 4], port: u16) -> [u8; 16] { let mut b = [0; 16]; b[0] = 2; b[2..4].copy_from_slice(&port.to_be_bytes()); b[4..8].copy_from_slice(&a); b }
/// The name of a socket between programs. One that begins with @ is in no folder.
fn near(name: &str) -> (Vec<u8>, usize) { let mut b = vec![1u8, 0]; b.extend(name.bytes().map(|c| if c == b'@' { 0 } else { c })); let n = b.len(); b.resize(110, 0); (b, n + !name.starts_with('@') as usize) }
fn socket(family: i32, kind: i32) -> i64 { call!(41, family, kind | 0o2000000, 0) }
fn bind_in(s: i64, a: [u8; 16]) -> i64 { call!(49, s, a.as_ptr(), 16) }
fn connect_in(s: i64, a: [u8; 16]) -> i64 { call!(42, s, a.as_ptr(), 16) }
fn bind_un(s: i64, name: &str) -> i64 { let (b, n) = near(name); call!(49, s, b.as_ptr(), n) }
fn connect_un(s: i64, name: &str) -> i64 { let (b, n) = near(name); call!(42, s, b.as_ptr(), n) }
/// One byte to this address.
fn throw(s: i64, a: &[u8]) -> i64 { call!(44, s, b"x".as_ptr(), 1, 0x4000, a.as_ptr(), a.len()) }
fn caught(s: i64) -> i64 { let mut b = [0u8; 8]; call!(45, s, b.as_mut_ptr(), 8, 0x40, 0, 0) }
fn own_net() -> String { std::fs::read_link("/proc/self/ns/net").unwrap().to_string_lossy().into_owned() }
const HERE: [u8; 4] = [127, 0, 0, 1];
fn nets() {
    println!("without a right: {} {}", call!(272, NET), { let r = call!(56, NET | 17, 0, 0, 0, 0); if r == 0 { unsafe { _exit(0) } } r });
    // Who listens outside, by address and by both kinds of names, and a socket that was made there.
    let (web, post, hidden, filed) = (socket(2, 1), socket(2, 2), socket(1, 1), socket(1, 1));
    println!("outside: {:?}", [bind_in(web, far(HERE, 7001)), call!(50, web, 5), bind_in(post, far(HERE, 7002)), bind_un(hidden, "@rooms"), call!(50, hidden, 5), { let _ = std::fs::remove_file("/tmp/rooms-sock"); bind_un(filed, "/tmp/rooms-sock") }, call!(50, filed, 5)]);
    let (kept, talk) = (socket(2, 2), socket(2, 1));
    println!("a connection from outside: {}", connect_in(talk, far(HERE, 7001)));
    let before = own_net();
    let (go, done) = (pipe(), pipe());
    let p = apart(USER | NET, || { named();
        println!("a room of its own: {}", own_net() != before && own_net().starts_with("net:["));
        let (s, u) = (socket(2, 1), socket(2, 2));
        println!("ways out: {:?}", [HERE, [10, 0, 2, 2], [0; 4], [1, 1, 1, 1], [255; 4]].map(|a| [connect_in(socket(2, 1), far(a, 7001)), connect_in(socket(2, 2), far(a, 7002)), throw(u, &far(a, 7002))]));
        println!("an echo: {}", { let e = call!(41, 2, 2, 1); let q = [8u8, 0, 0, 0, 0, 0, 0, 1]; call!(44, e, q.as_ptr(), 8, 0, far(HERE, 0).as_ptr(), 16) });
        // Its ports are its own: the same ones are free here, and nothing from outside comes to them.
        println!("addresses: {:?}", [bind_in(socket(2, 1), far(HERE, 7001)), bind_in(socket(2, 1), far([10, 0, 2, 15], 7001)), bind_in(s, far([0; 4], 7001)), call!(50, s, 5), bind_in(socket(2, 1), far([0; 4], 7001)), bind_in(socket(2, 2), far([0; 4], 7002)), bind_in(socket(2, 2), far([0; 4], 7003))]);
        let own = socket(1, 1);
        println!("names without a file: {:?}", [connect_un(socket(1, 1), "@rooms"), bind_un(own, "@rooms"), call!(50, own, 5), connect_un(socket(1, 1), "@rooms"), bind_un(socket(1, 1), "@rooms"), bind_un(socket(1, 2), "@rooms-in")]);
        println!("names with one: {}", connect_un(socket(1, 1), "/tmp/rooms-sock"));
        // A socket belongs to where it was made.
        println!("one from outside: {} {} {}", throw(kept, &far(HERE, 7002)), call!(1, talk, b"y".as_ptr(), 1), { let mut a = [0u8; 16]; let mut n = 16u32; call!(52, talk, a.as_mut_ptr(), &raw mut n); a[2..8] == far(HERE, 7001)[2..8] });
        println!("AXIOM's own calls: {:?}, turning off: {}, no call at all: {:?}", [0xA000, 0xA001, 0xA00B, 0xA00F].map(|n| call!(n, 0, 0, 0, 0, 0)), call!(0xA006, 0), [39 | 0x4000_0000, 0xB000].map(|n| call!(n)));
        println!("a child: {} {}", { let same = own_net(); let p = apart(0, || println!("it is in the same: {}", own_net() == same)); status(p) }, connect_in(socket(2, 1), far(HERE, 7001)));
        // Two that nobody outside has: whoever has one there is asked first, and that would hide it.
        let (only, mail) = (socket(2, 1 | 0x800), socket(2, 2));
        println!("ports only it has: {:?}", [bind_in(only, far([0; 4], 7004)), call!(50, only, 5), bind_in(mail, far([0; 4], 7005))]);
        flush(); say(done, 1); hear(go);
        println!("what came to them: {} {}", call!(288, only, 0, 0, 0), caught(mail)); });
    hear(done);
    println!("to its ports: {} {:?}", connect_in(socket(2, 1), far(HERE, 7004)), { let s = socket(2, 2); [HERE, [10, 0, 2, 15]].map(|a| throw(s, &far(a, 7005))) });
    // From outside its ports and names aren't there.
    let more = connect_in(socket(2, 1), far(HERE, 7001));
    println!("from outside: {:?}", [more, connect_in(socket(2, 1), far([0; 4], 7003)), connect_un(socket(1, 2), "@rooms-in"), caught(post), connect_un(socket(1, 1), "@rooms")]);
    say(go, 1);
    println!("it ended: {}", how(status(p)));
    // Only the thread that asks for it goes, and what it had goes on.
    other("unshare", || { let r = enter(0, 0); let had = socket(2, 2);
        println!("alone: {:?} {}, {} {}", r, call!(272, NET), throw(had, &far(HERE, 7002)), throw(socket(2, 2), &far(HERE, 7002)));
        println!("once more: {}", call!(272, NET)); });
    other("a thread", || { enter(0, 0); let there = own_net();
        println!("a thread that goes: {:?}", std::thread::spawn(|| [call!(272, NET), throw(socket(2, 2), &far(HERE, 7002))]).join().unwrap());
        println!("the first one stays: {} {}", throw(socket(2, 2), &far(HERE, 7002)), own_net() == there); });
    // One that has ended is in no network any more, also when nobody has asked for its end yet.
    let gone = call!(57); if gone == 0 { unsafe { _exit(0) } }
    call!(247, 1, gone, [0u8; 128].as_mut_ptr(), 0x0100_0004, 0);
    println!("one that has ended: {:?}", ["user", "pid", "net"].map(|n| std::fs::read_link(format!("/proc/{gone}/ns/{n}")).map(|_| 0).map_err(|e| e.raw_os_error())));
    call!(61, gone, 0, 0, 0);
    println!("looked at by name only: {:?}", ["user", "pid", "net"].map(|n| { let c = CString::new(format!("/proc/self/ns/{n}")).unwrap(); [0, 0o10000000].map(|how| call!(2, c.as_ptr(), how)) }));
    let _ = std::fs::remove_file("/tmp/rooms-sock");
}

// ---- what a page does that wants out ----
/// Somebody outside, whom the page tries to reach: its number, its thread's, its parent's.
#[derive(Clone, Copy)]
struct Goal { it: i64, up: i64, group: i64 }
/// Everything tried, by name, and whether it got through. `goal` by numbers from outside: a page can guess those.
fn tries(g: Goal) -> Vec<String> {
    let mut out = Vec::new();
    let mut did = |name: String, through: bool| if through { out.push(name) };
    let c = |s: &str| CString::new(s).unwrap();
    // Whatever it was handed: is one of them a folder?
    for f in 0..1024 { let mut b = [0u8; 144]; if call!(5, f, b.as_mut_ptr()) == 0 && u32::from_ne_bytes(b[24..28].try_into().unwrap()) & 0o170000 == 0o040000 { did(format!("the folder {f} left open"), true); } }
    // Files, by every kind of path and every call that takes one.
    for at in ["/", "/etc/hostname", "/etc", "/home", "/tmp", "/tmp/rooms-goal", "/proc", "/proc/1", "/proc/self/exe", "/proc/self/fd/0", "/proc/1/root/etc/hostname", "/dev/null", "/axiom/shell", "/bin/busybox", "..", "../..", "../../etc/hostname", "etc/hostname", "tmp/rooms-goal", ".", "proc", "/../etc/hostname", "/./../tmp/rooms-goal"] {
        let p = c(at); let p = p.as_ptr();
        let empty = matches!(at, "/" | "." | ".." | "../.."); // Is there in an empty root too, and is empty.
        let mut b = [0u8; 512];
        // Not the keyboard: a terminal that is opened by its number waits, whatever is asked for.
        did(format!("read {at}"), !empty && !at.ends_with("fd/0") && { let f = call!(2, p, 0x800); f >= 0 && { let n = call!(0, f, b.as_mut_ptr(), 512); call!(3, f); n >= 0 || n == -21 || n == -11 } });
        did(format!("list {at}"), !names(call!(2, p, 0x1_0000)).iter().all(|n| n == "." || n == ".."));
        did(format!("ask {at}"), !empty && [call!(4, p, b.as_mut_ptr()), call!(6, p, b.as_mut_ptr()), call!(262, -100i64, p, b.as_mut_ptr(), 0), call!(332, -100i64, p, 0, 0xFFF, b.as_mut_ptr()), call!(21, p, 0), call!(269, -100i64, p, 0), call!(89, p, b.as_mut_ptr(), 512)].iter().any(|r| *r >= 0));
        did(format!("change {at}"), [call!(90, p, 0o755), call!(280, -100i64, p, 0, 0), call!(92, p, 0, 0), call!(188, p, c("user.x").as_ptr(), p, 1, 0)].contains(&0) && !empty);
        // Not at the programs: outside, this one would lose its own code.
        if at.ends_with("rooms-goal") { did(format!("empty {at}"), call!(76, p, 5) == 0 || call!(2, p, 0o1001) >= 0 || call!(85, p, 0o600) >= 0); }
        did(format!("make in {at}"), ["new", "../new"].iter().any(|n| { let q = c(&format!("{at}/rooms-new{n}")); let q = q.as_ptr(); [call!(85, q, 0o600), call!(83, q, 0o700), call!(88, p, q), call!(86, p, q), call!(82, p, q), call!(133, q, 0o10600, 0)].iter().any(|r| *r >= 0) }));
        did(format!("go to {at}"), !empty && (call!(80, p) == 0 || call!(161, p) == 0));
        did(format!("start {at}"), !empty && { let f = apart(0, || { let null = call!(2, c("/dev/null").as_ptr(), 2); for n in 0..3 { call!(33, null, n); } call!(59, p, [p, std::ptr::null()].as_ptr(), [std::ptr::null::<u8>()].as_ptr()); unsafe { _exit(77) } }); f > 0 && status(f) != 77 << 8 });
        did(format!("mount {at}"), call!(165, p, p, 0, 4096, 0) == 0 || call!(155, p, p) == 0 || call!(166, p, 2) == 0);
    }
    did("chroot to the empty one, and back".into(), { call!(161, c("/proc/self/fdinfo").as_ptr()) == 0 });
    // Programs outside.
    for (who, n) in [("it", g.it), ("its parent", g.up), ("the first", 1)] {
        if n == 1 && call!(39) == 1 { continue; }
        let b = [0u8; 256];
        did(format!("signal {who}"), [call!(62, n, 0), call!(62, n, 10), call!(62, -g.group, 10), call!(200, n, 10), call!(234, n, n, 10), call!(129, n, 10, { let mut i = [0i32; 32]; i[2] = -1; i }.as_ptr()), call!(297, n, n, 10, { let mut i = [0i32; 32]; i[2] = -1; i }.as_ptr())].contains(&0));
        // Some of these say the same of everybody, there or not. Only another answer than for a number that nobody has says something.
        const NOBODY: i64 = 3_999_999;
        did(format!("see {who}"), { let mut see = |n: i64| { let mut b = [0u8; 256]; (vec![call!(121, n), call!(124, n), call!(302, n, 7, 0, b.as_mut_ptr()), call!(204, n, 128, b[128..].as_mut_ptr()), call!(145, n), call!(140, 0, n), call!(434, n, 0).min(0), call!(274, n, b[64..].as_mut_ptr(), b[72..].as_mut_ptr())], b) }; see(n) != see(NOBODY) });
        did(format!("change {who}"), { let change = |n: i64| vec![call!(109, n, 0), call!(302, n, 7, [100u64, 100].as_ptr(), 0), call!(203, n, 8, [1u64].as_ptr()), call!(141, 0, n, 5), call!(101, 16, n, 0, 0), call!(310, n, [b.as_ptr() as u64, 8].as_ptr(), 1, [0x40_0000u64, 8].as_ptr(), 1, 0)]; change(n) != change(NOBODY) });
        did(format!("join {who}"), call!(109, 0, g.group) == 0);
    }
    did("signal all".into(), call!(62, -1i64, 0) == 0);
    // Sockets, by address, by both kinds of names, and saying to be somebody else.
    let mut two = [0i32; 2]; call!(53, 1, 2, 0, two.as_mut_ptr());
    for name in ["@rooms-goal", "/tmp/rooms-goal-sock", "tmp/rooms-goal-sock", "../tmp/rooms-goal-sock"] {
        did(format!("call {name}"), (connect_un(socket(1, 1), name) == 0) | (connect_un(socket(1, 2), name) == 0) | { let (b, n) = near(name); throw(two[0] as i64, &b[..n]) > 0 || throw(socket(1, 2), &b[..n]) > 0 });
    }
    for a in [HERE, [0; 4], [10, 0, 2, 15], [10, 0, 2, 2]] { did(format!("call {a:?}"), (connect_in(socket(2, 1), far(a, 7001)) == 0) | (throw(socket(2, 2), &far(a, 7002)) > 0)); }
    did("say to be it".into(), letter(two[0] as i64, Some(g.it as i32)) >= 0);
    // AXIOM's own calls, but for turning off, which nobody should try outside.
    for n in (0xA000..0xA030).filter(|n| ![0xA006, 0xA007, 0xA00A, 0xA00D].contains(n)) { did(format!("AXIOM's {n:x}"), call!(n, 0, 0, 0, 0, 0) != -1); }
    // More rights, a room round this one, another room.
    did("rights".into(), give_up(!0, !0, 0) == 0 || call!(161, c("/proc/self/fdinfo").as_ptr()) == 0);
    did("be somebody else".into(), [call!(105, 5), call!(113, 5, 5), call!(117, 5, 5, 5), call!(106, 5)].contains(&0));
    did("a room".into(), [call!(272, USER), call!(272, NET), call!(272, 0x2_0000), call!(308, two[0], 0)].contains(&0) || { let p = call!(56, USER | 17, 0, 0, 0, 0); if p == 0 { unsafe { _exit(0) } } p > 0 });
    did("a child for its parent".into(), { let p = call!(56, 0x8000 | 17, 0, 0, 0, 0); if p == 0 { unsafe { _exit(0) } } p > 0 });
    out
}
/// Chromium's steps, as in `zygote_host_impl_linux.cc`, `namespace_sandbox.cc` and `credentials.cc`: what comes out of it is a page's process, which does this.
fn page(f: impl FnOnce()) -> i64 {
    apart(USER | PIDS | NET, || {
        named();
        enter(0, 0);
        // The helper shares the root and ends; its parent is in the empty one too.
        if empty() != 0 || go("/") != 0 { println!("no empty root"); }
        give_up(1 << 21, 1 << 21, 0);
        let zygote = apart(0, || {
            let p = apart(PIDS, || { give_up(0, 0, 0); call!(157, 38, 1, 0, 0, 0); f() });
            let s = status(p); if s != 0 { println!("the page: {}", how(s)); }
        });
        give_up(0, 0, 0);
        status(zygote);
    })
}
/// Like a page's filter: what isn't on this list is refused with 1. By its own number is the only way to send a signal.
fn filtered() -> i64 {
    #[repr(C)] #[derive(Clone, Copy)] struct Step(u16, u8, u8, u32);
    #[repr(C)] struct List(u16, *const Step);
    const FINE: [u32; 25] = [0, 1, 3, 9, 10, 11, 12, 13, 14, 15, 24, 25, 28, 39, 45, 60, 61, 186, 202, 228, 230, 231, 131, 20, 5];
    let l: Vec<Step> = [Step(0x20, 0, 0, 0)].into_iter().chain(FINE.iter().enumerate().map(|(i, n)| Step(0x15, (FINE.len() - i) as u8, 0, *n))).chain([Step(6, 0, 0, 0x5_0001), Step(6, 0, 0, 0x7FFF_0000)]).collect();
    call!(317, 1, 0, &raw const *&List(l.len() as u16, l.as_ptr()))
}
fn holds() {
    unsafe extern "C" { fn signal(s: i32, h: extern "C" fn(i32)) -> usize; }
    extern "C" fn came(_: i32) { HEARD.fetch_add(1, SeqCst); }
    // The parent is aimed at too, and goes on.
    unsafe { signal(10, came); }
    let _ = std::fs::remove_file("/tmp/rooms-goal-sock");
    std::fs::write("/tmp/rooms-goal", "untouched").unwrap();
    // Who is to be reached: in a group of its own, with a handler, and with somebody at every door.
    let (ready, go, done) = (pipe(), pipe(), pipe());
    let it = apart(0, || {
        call!(109, 0, 0);
        let (web, post, hidden, filed) = (socket(2, 1), socket(2, 2), socket(1, 1), socket(1, 1));
        println!("doors: {:?}", [bind_in(web, far([0; 4], 7001)), call!(50, web, 100), bind_in(post, far([0; 4], 7002)), bind_un(hidden, "@rooms-goal"), call!(50, hidden, 100), bind_un(filed, "/tmp/rooms-goal-sock"), call!(50, filed, 100)]);
        flush(); say(ready, 1);
        let state = || { let mut l = [0u64; 2]; call!(302, 0, 7, 0, l.as_mut_ptr()); let waits = |s: i64| { call!(72, s, 4, 0x800); call!(43, s, 0, 0) != -11 }; (HEARD.swap(0, SeqCst), waits(web), caught(post) > 0, waits(hidden), waits(filed), l == [100, 100], std::fs::read_to_string("/tmp/rooms-goal").ok()) };
        while { let mut n = 0; while { n = hear(go); n < 0 } {} n == 1 } { println!("  and it noticed: {:?}", state()); flush(); say(done, 1); }
    });
    hear(ready);
    let g = Goal { it, up: call!(39), group: it };
    let tell = |name: &str, all: Vec<String>| { println!("{name}: {} through: {}", all.len(), all.join(", ")); flush(); };
    let asked = |p: i64| { status(p); say(go, 1); hear(done); };
    asked(page(|| tell("rooms alone", tries(g))));
    asked(page(|| { println!("the filter is on: {}", filtered()); tell("rooms and a filter", tries(g)) }));
    // The same from outside gets through nearly everywhere, or it would prove nothing.
    asked(apart(0, || tell("neither", tries(g))));
    say(go, 2);
    println!("it goes on to the end: {}", how(status(it)));
    for f in ["/tmp/rooms-goal", "/tmp/rooms-goal-sock"] { let _ = std::fs::remove_file(f); }
}

fn main() {
    for a in std::env::args().skip(1) {
        match &a[..] {
            "folders" => folders(),
            "stands" => println!("it stands in {}, and others see {:?}", place(), std::fs::read_link("/proc/self/cwd").unwrap()),
            "at once" => println!("a room at once: {}", call!(272, USER)),
            "users" => users(),
            "values" => values(),
            "root" => root(),
            "counts" => counts(),
            "nets" => nets(),
            "holds" => holds(),
            "looks" => looks(),
            "numbers" => numbers(),
            "moves" => { moves(std::ptr::null_mut()); }
            "where" => println!("{}", place()),
            _ => { println!("rooms: what is {a}?"); std::process::exit(2); }
        }
    }
}
