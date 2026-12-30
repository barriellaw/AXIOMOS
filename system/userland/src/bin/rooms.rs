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

fn main() {
    for a in std::env::args().skip(1) {
        match &a[..] {
            "folders" => folders(),
            "moves" => { moves(std::ptr::null_mut()); }
            "where" => println!("{}", place()),
            _ => { println!("rooms: what is {a}?"); std::process::exit(2); }
        }
    }
}
