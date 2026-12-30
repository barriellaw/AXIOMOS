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
    other("starts", || { enter(1000, 0); let _ = Command::new("/proc/self/exe").arg("values").status(); });
    other("starts as 0", || { enter(0, 0); let _ = Command::new("/proc/self/exe").arg("values").status(); call!(157, 38, 1, 0, 0, 0); give_up(0x20_0000, 0, 0); let _ = Command::new("/proc/self/exe").arg("values").status(); });
    other("gives up", || { call!(272, USER);
        println!("rights: {:?} then {:x?}", [give_up(0x20_0001, 0x20_0000, 0), give_up(0x20_0002, 0, 0), give_up(1, 0x20_0000, 0), give_up(0x20_0001, 0, 4)], rights());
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
        println!("the helper: {}, now in {}", empty(), place());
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

fn main() {
    for a in std::env::args().skip(1) {
        match &a[..] {
            "folders" => folders(),
            "users" => users(),
            "values" => values(),
            "root" => root(),
            "looks" => looks(),
            "numbers" => numbers(),
            "moves" => { moves(std::ptr::null_mut()); }
            "where" => println!("{}", place()),
            _ => { println!("rooms: what is {a}?"); std::process::exit(2); }
        }
    }
}
