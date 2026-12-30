//! Separate rooms for programs (46, stage 4b): who shares a folder and a root with whom, user rooms, process rooms, network rooms and the empty root.
//! Only tests use it. `folders` runs on this computer too, and is compared. This computer gives a program in a new user room no rights, so
//! what the rest prints is compared with what the manual pages say.
use std::{ffi::CString, io::Write, os::unix::process::CommandExt, process::Command, sync::atomic::{AtomicI32, Ordering::SeqCst}, time::Duration};

unsafe extern "C" { fn syscall(n: i64, ...) -> i64; fn clone(f: extern "C" fn(*mut u8) -> i32, stack: *mut u8, flags: i32, arg: *mut u8, ...) -> i32; fn fork() -> i32; fn _exit(c: i32) -> !; fn __errno_location() -> *mut i32; }
/// The answer, or the error's number below 0.
macro_rules! call { ($n:expr $(, $a:expr)*) => {{ let r = unsafe { syscall($n as i64 $(, $a as u64)*) }; if r < 0 { -unsafe { *__errno_location() } as i64 } else { r } }} }

const MEMORY: i32 = 0x100;
const FOLDER: i32 = 0x200;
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

fn main() {
    for a in std::env::args().skip(1) {
        match &a[..] {
            "folders" => folders(),
            "users" => users(),
            "values" => values(),
            "moves" => { moves(std::ptr::null_mut()); }
            "where" => println!("{}", place()),
            _ => { println!("rooms: what is {a}?"); std::process::exit(2); }
        }
    }
}
