//! A program's filter over its own calls (46, stage 4a): what is taken and refused, what each answer does, and who inherits it. Nothing in it knows
//! about AXIOM, except `own`. A test runs it on this computer too and compares, so it prints facts, and no numbers that depend on the computer.
use std::{ffi::CString, fs, io::Write, os::unix::process::CommandExt, process::Command, sync::atomic::{AtomicI32, AtomicU64, Ordering::SeqCst}, time::Duration};

#[repr(C)]
struct Act { who: usize, mask: [u64; 16], flags: i32, own: usize }
unsafe extern "C" { fn syscall(n: i64, ...) -> i64; fn sigaction(n: i32, new: *const Act, old: *mut Act) -> i32; fn fork() -> i32; fn clone(f: extern "C" fn(*mut u8) -> i32, stack: *mut u8, flags: i32, arg: *mut u8, ...) -> i32; fn _exit(c: i32) -> !; fn __errno_location() -> *mut i32; }
/// The answer, or the error's number below 0.
macro_rules! call { ($n:expr $(, $a:expr)*) => {{ let r = unsafe { syscall($n as i64 $(, $a as u64)*) }; if r < 0 { -unsafe { *__errno_location() } as i64 } else { r } }} }

#[repr(C)] #[derive(Clone, Copy)]
struct Step { code: u16, yes: u8, no: u8, k: u32 }
#[repr(C)]
struct List { len: u16, at: *const Step }
const fn step(code: u16, yes: u8, no: u8, k: u32) -> Step { Step { code, yes, no, k } }
const GO: u32 = 0x7FFF_0000;
const ERROR: u32 = 0x5_0000;
const SIGNAL: u32 = 0x3_0000;
const PROGRAM: u32 = 0x8000_0000;
/// The call that these filters are about: who its parent is.
const ASKED: u32 = 110;

fn take(flags: u64, l: &[Step]) -> i64 { let p = List { len: l.len() as u16, at: l.as_ptr() }; call!(317, 1, flags, &raw const p) }
/// This call gets this answer, all others go on.
fn on(n: u32, answer: u32) -> i64 { take(0, &[step(0x20, 0, 0, 0), step(0x15, 0, 1, n), step(6, 0, 0, answer), step(6, 0, 0, GO)]) }
fn bound() { assert_eq!(call!(157, 38, 1, 0, 0, 0), 0); }
fn ask() -> i64 { call!(ASKED) }
fn ms(n: u64) { std::thread::sleep(Duration::from_millis(n)); }
fn flush() { let _ = std::io::stdout().flush(); }
/// Another program that does this, and how it ended when that wasn't by itself.
fn other(name: &str, f: impl FnOnce()) { let s = status(f); if s != 0 { println!("{name}: ended by {}, code {}", s & 127, s >> 8); } }
fn status(f: impl FnOnce()) -> i32 {
    flush();
    let p = unsafe { fork() };
    // No dump of its memory: this computer would look at each for a second.
    if p == 0 { call!(37, 10); call!(157, 4, 0, 0, 0, 0); f(); flush(); unsafe { _exit(0) } }
    let mut s = 0i32;
    call!(61, p, &raw mut s, 0, 0);
    // The bit that says that its memory was written to a file depends on the computer.
    s & !0x80
}

fn arguments() {
    let go = [step(6, 0, 0, GO)];
    let l = |len: u16, at: *const Step| List { len, at };
    let list = |len, at| { let p = l(len, at); call!(317, 1, 0, &raw const p) };
    let probes = || [call!(157, 22, 2, 0, 0, 0), call!(157, 22, 2, 8, 0, 0), call!(157, 22, 3, 0, 0, 0), call!(317, 1, 0, 0), call!(317, 1, 1, 0), call!(317, 1, 4, 0), call!(317, 1, 16, 0), call!(317, 1, 17, 0), call!(317, 1, 32, 0), call!(317, 1, 1u64 << 32, 0), call!(317, 4, 0, 0), call!(317, 1u64 << 32 | 1, 0, 0)];
    let odd = |go: *const Step| [list(0, go), list(4097, go), list(1, std::ptr::null()), list(1, 8 as *const Step), list(1, u64::MAX as *const Step)];
    other("free", || println!("not bound: {:?} {:?} {}", probes(), odd(go.as_ptr()), take(0, &go)));
    other("bound", || { bound(); println!("bound: {:?} {:?}", probes(), odd(go.as_ptr()));
        println!("before: {}", call!(157, 21, 0, 0, 0, 0));
        let p = l(1, go.as_ptr());
        println!("taken: {} {} {} {}", take(0, &go), take(4, &go), take(16, &go), call!(157, 22, 2, &raw const p, 0, 0));
        println!("after: {}", call!(157, 21, 0, 0, 0, 0)); });
    let known = |a: u32| call!(317, 2, 0, &raw const a);
    println!("answers known: {:?} {} {}", [PROGRAM, 0, SIGNAL, ERROR, 0x7FFC_0000, GO].map(known), { let go = GO; call!(317, 2, 1, &raw const go) }, call!(317, 2, 0, 0));
    println!("answers unknown: {:?}", [0x1234_0000, 1, GO | 1].map(known));
}
/// Whether a list is taken. What it then does is another matter.
fn taken(l: &[Step]) -> bool {
    let p = unsafe { fork() };
    if p == 0 { bound(); let r = take(0, l); unsafe { _exit((r != 0) as i32) } }
    let mut s = 0i32;
    call!(61, p, &raw mut s, 0, 0);
    s != 256
}
fn lists() {
    let end = [step(6, 0, 0, GO); 6];
    // A cell is written first, or reading one is refused for that.
    let one = |s: Step| taken(&[&[step(2, 0, 0, 4), s][..], &end].concat());
    println!("codes: {:x?}", (0..0x200u16).filter(|c| one(step(*c, 0, 0, 4))).collect::<Vec<_>>());
    println!("codes above: {:x?}", (0x200..=0xFFFFu16).step_by(0x111).chain([0x8020, 0xFFFF, 0x1006]).filter(|c| one(step(*c, 0, 0, 4))).collect::<Vec<_>>());
    println!("places: {:?}", (0..70).chain([u32::MAX, 1 << 31, u32::MAX - 3]).filter(|k| one(step(0x20, 0, 0, *k))).collect::<Vec<_>>());
    println!("by 0: {} {} {}", one(step(0x34, 0, 0, 0)), one(step(0x3C, 0, 0, 0)), one(step(0x24, 0, 0, 0)));
    println!("shifts: {:?}", [0, 31, 32, 64, u32::MAX].map(|k| (one(step(0x64, 0, 0, k)), one(step(0x74, 0, 0, k)), one(step(0x6C, 0, 0, k)))));
    println!("cells: {:?}", [0, 4, 15, 16, u32::MAX].map(|k| (one(step(2, 0, 0, k)), one(step(3, 0, 0, k)), one(step(0x60, 0, 0, k)), one(step(0x61, 0, 0, k)))));
    println!("jumps: {:?}", [0, 5, 6, 7, u32::MAX, u32::MAX - 1].map(|k| one(step(5, 0, 0, k))));
    println!("jumps by: {:?}", [(5, 0), (6, 0), (0, 5), (0, 6), (255, 255)].map(|(y, n)| one(step(0x15, y, n, 0))));
    println!("ends: {:?}", [6u16, 0x16, 0, 5, 0x15].map(|c| taken(&[step(c, 0, 0, 0)])));
    // Written on one way only, on both, and before.
    let ways = |a: u16, b: u16| taken(&[step(0x15, 0, 2, 1), step(a, 0, 0, 3), step(5, 0, 0, 1), step(b, 0, 0, 3), step(0x60, 0, 0, 3), step(6, 0, 0, GO)]);
    println!("cells on the way: {} {} {}", ways(2, 0), ways(0, 2), ways(2, 3));
    other("many", || { bound(); let mut long = vec![step(0x20, 0, 0, 0); 4095]; long.push(step(6, 0, 0, GO));
        let mut n = 0; let last = loop { let r = take(0, &long); if r != 0 || n > 99 { break r } n += 1 }; println!("long ones: {n}, then {last}"); });
    other("many small", || { bound(); let mut n = 0; let last = loop { let r = take(0, &long_go()); if r != 0 || n > 9999 { break r } n += 1 }; println!("short ones: {n}, then {last}"); });
}
fn long_go() -> [Step; 1] { [step(6, 0, 0, GO)] }
fn answers() {
    for (name, a) in [("error 0", ERROR), ("error 4095", ERROR | 4095), ("error 4096", ERROR | 4096), ("error 65535", ERROR | 65535), ("tracer", 0x7FF0_0007), ("listener", 0x7FC0_0000)] {
        other(name, || { bound(); on(ASKED, a); println!("{name}: {}", ask()); });
    }
    other("log", || { bound(); on(ASKED, 0x7FFC_0000); println!("log: {}", ask() > 0); });
    for (name, a) in [("unknown", 0x1234_0000), ("nearly go", 0x7FFE_0000), ("thread", 0), ("program", PROGRAM), ("below go", 0xFFFF_0000)] { other(name, || { bound(); on(ASKED, a); ask(); println!("{name}: it lived"); }); }
    other("the only thread but one", || { bound(); on(ASKED, 0); let _ = std::thread::Builder::new().spawn(|| { ask(); println!("it lived"); }); ms(200); println!("the others go on"); });
    other("all threads", || { bound(); on(ASKED, PROGRAM); std::thread::spawn(|| { ask(); }); ms(5000); println!("they lived"); });
    // The strictest counts, and of equals the newest.
    for l in [[ERROR | 11, ERROR | 22], [ERROR | 11, 0x7FF0_0022], [0x7FF0_0022, ERROR | 11], [GO, ERROR | 5], [ERROR | 5, GO], [0x7FFC_0000, 0x7FC0_0000]] { other("two", || { bound(); for a in l { on(ASKED, a); } println!("{l:x?}: {}", ask()); }); }
    for l in [[ERROR | 11, SIGNAL], [SIGNAL, 0], [0, PROGRAM], [PROGRAM, GO]] { other(&format!("{l:x?}"), || { bound(); for a in l { on(ASKED, a); } ask(); println!("it lived"); }); }
    other("by X = 0", || { bound(); take(0, &[step(0x20, 0, 0, 0), step(0x15, 0, 2, ASKED), step(1, 0, 0, 0), step(0x3C, 0, 0, 0), step(6, 0, 0, GO)]); ask(); println!("it lived"); });
    // What a list sees of a call: each half of each argument.
    other("seen", || { bound();
        let args: [u64; 6] = std::array::from_fn(|i| 0x1111_1111 * (i as u64 + 1) | (0xA0 + i as u64) << 32);
        let mut l = vec![step(0x20, 0, 0, 4), step(0x15, 0, 25, 0xC000_003E)];
        for (i, a) in args.iter().enumerate() { for (half, v) in [(0, *a as u32), (4, (a >> 32) as u32)] { let left = (11 - (i * 2 + half as usize / 4)) as u8 * 2 + 1; l.extend([step(0x20, 0, 0, 16 + i as u32 * 8 + half), step(0x15, 0, left, v)]); } }
        l.extend([step(6, 0, 0, ERROR | 77), step(6, 0, 0, GO)]);
        assert_eq!(l.len(), 28);
        println!("taken: {}", take(0, &l));
        println!("all arguments: {}, others go on: {}", call!(ASKED, args[0], args[1], args[2], args[3], args[4], args[5]), call!(ASKED, args[0], args[1], args[2], args[3], args[4], 1) > 0); });
    // The number is 32 bits.
    other("numbers", || { println!("wide: {} {}", call!(39 | 7i64 << 32) == call!(39), call!(-1));
        bound(); on(39, ERROR | 7); on(39 | 0x4000_0000, ERROR | 8); on(u32::MAX, ERROR | 9);
        println!("wide, forbidden: {} {} {}", call!(39 | 7i64 << 32), call!(39 | 0x4000_0000), call!(-1)); });
    other("before its arguments", || { bound(); on(91, ERROR | 1); println!("a file that isn't open: {}", call!(91, -1i64, 0o7777)); });
    other("the end refused", || { bound(); on(231, ERROR | 13); println!("ending: {}", call!(231, 0)); flush(); call!(62, call!(39), 9); });
}

static SEEN: [AtomicU64; 8] = [const { AtomicU64::new(0) }; 8];
static RAN: AtomicI32 = AtomicI32::new(0);
/// It leaves an answer for the call.
extern "C" fn heard(sig: i32, info: *const u32, context: *mut u64) {
    let (i, c) = (|n: usize| unsafe { *info.add(n) } as u64, |n: usize| unsafe { *context.add(5 + n) });
    // r8, r9 and r10 come first there, then rdi at 8, rsi at 9, rdx at 12, rax at 13 and rip at 16.
    for (at, v) in [i(0), i(1), i(2), (i(4) | i(5) << 32 == c(16)) as u64, i(6), i(7), c(13), (c(8) == 11 && c(9) == 22 && c(12) == 33 && c(2) == 44 && c(0) == 55 && c(1) == 66) as u64].into_iter().enumerate() { SEEN[at].store(v, SeqCst); }
    RAN.fetch_add(sig, SeqCst);
    unsafe { *context.add(5 + 13) = 4711; }
}
fn hears(sig: i32) { let a = Act { who: heard as *const () as usize, mask: [0; 16], flags: 4, own: 0 }; assert_eq!(unsafe { sigaction(sig, &a, std::ptr::null_mut()) }, 0); }
fn signal() {
    other("signal", || { bound(); hears(31); on(ASKED, SIGNAL | 0x1234); let r = call!(ASKED, 11, 22, 33, 44, 55, 66);
        println!("answer {r}, ran {}, saw {:x?}", RAN.load(SeqCst), SEEN.each_ref().map(|s| s.load(SeqCst))); println!("again {}, ran {}", ask(), RAN.load(SeqCst)); });
    other("signal in a thread", || { bound(); hears(31); on(ASKED, SIGNAL); println!("in a thread: {}", std::thread::spawn(ask).join().unwrap()); });
    other("without a handler", || { bound(); on(ASKED, SIGNAL); ask(); println!("it lived"); });
    other("blocked", || { bound(); hears(31); let m = 1u64 << 30; call!(14, 0, &raw const m, 0, 8); on(ASKED, SIGNAL); ask(); println!("it lived"); });
    other("ignored", || { bound(); let a = Act { who: 1, mask: [0; 16], flags: 0, own: 0 }; unsafe { sigaction(31, &a, std::ptr::null_mut()) }; on(ASKED, SIGNAL); ask(); println!("it lived"); });
    other("the way back from a handler", || { bound(); hears(10); on(15, PROGRAM); call!(62, call!(39), 10); println!("it lived"); });
}
/// A call through the older door, `int 0x80`, which has other numbers and takes only the lower half of each register. Any program can use it.
fn old(n: u64, a: [u64; 6]) -> i64 {
    let r: i64;
    unsafe { std::arch::asm!("push rbx", "push rbp", "mov rbx, [r8]", "mov rcx, [r8 + 8]", "mov rdx, [r8 + 16]", "mov rsi, [r8 + 24]", "mov rdi, [r8 + 32]", "mov rbp, [r8 + 40]", "int 0x80", "pop rbp", "pop rbx",
        inout("rax") n => r, inout("r8") a.as_ptr() => _, out("rcx") _, out("rdx") _, out("rsi") _, out("rdi") _, out("r9") _, out("r10") _, out("r11") _) };
    r
}
const NOTHING: [u64; 6] = [0; 6];
extern "C" fn counted(sig: i32) { RAN.fetch_add(sig, SeqCst); }
/// Who its parent is, there. In the other list that number is another call.
const ASKED_OLD: u32 = 64;
/// Lets the older door's call 20 through with this third word and no other. The rest goes on.
fn third(w: u32) -> i64 { take(0, &[step(0x20, 0, 0, 0), step(0x15, 0, 5, 20), step(0x20, 0, 0, 36), step(0x15, 0, 2, 0), step(0x20, 0, 0, 32), step(0x15, 1, 0, w), step(6, 0, 0, ERROR | 1), step(6, 0, 0, GO)]) }
fn older() {
    // Something at an address that 32 bits can say.
    let low = call!(9, 0x2000_0000, 4096, 3, 0x32, -1i64, 0) as u64;
    assert_eq!(low, 0x2000_0000);
    let put = |b: &[u8]| { unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), low as *mut u8, b.len()) }; b.len() as u64 };
    let up = 0xFFFF_FFFF_0000_0000u64;
    println!("its number: {} {}", old(20, NOTHING) == call!(39), old(20 | 1 << 40, NOTHING) == call!(39));
    flush();
    let n = put(b"written through the older door\n");
    println!("written: {} {}", old(4, [1, low, n, 0, 0, 0]), old(4 | up, [up | 1, up | low, 0, 0, 0, 0]));
    println!("nothing there: {} {}", old(4, [1, 8, 4, 0, 0, 0]), old(4, [1, 0xFFFF_FFFF_8000_0000, 4, 0, 0, 0]));
    println!("no such calls: {:?}", [9999, 0xA00A, 0xA002, 0x4000_0014, 0xFFFF_FFFF, 222].map(|n| old(n, NOTHING)));
    // The list sees which door it was, the number that was said there, and lower halves only.
    other("by the door", || { bound(); take(0, &[step(0x20, 0, 0, 4), step(0x15, 0, 1, 0x4000_0003), step(6, 0, 0, ERROR | 7), step(6, 0, 0, GO)]);
        println!("by the door: {} {}", old(20, NOTHING), ask() > 0); });
    other("the older number", || { bound(); on(ASKED_OLD, ERROR | 8); println!("the older number: {}, the same call the other way: {}", old(ASKED_OLD as u64, NOTHING), ask() > 0); });
    other("the newer number", || { bound(); on(39, ERROR | 9); println!("the newer number: {}, the same call the other way: {}", call!(39), old(20, NOTHING) > 0); });
    other("words", || { bound(); third(3); println!("words: {} {}", old(20, [0, 0, 3, 0, 0, 0]) > 0, old(20, [0, 0, 4, 0, 0, 0])); });
    other("ended", || { bound(); on(ASKED_OLD, PROGRAM); old(ASKED_OLD as u64, NOTHING); println!("it lived"); });
    other("a signal there", || { bound(); hears(31); on(ASKED_OLD, SIGNAL | 0x1234); let r = old(ASKED_OLD as u64, NOTHING);
        println!("through the older door {r}, ran {}, saw {:x?}", RAN.load(SeqCst), SEEN.each_ref().map(|s| s.load(SeqCst))); });
    // A call that a signal interrupts is made again with the number of its own door, or says that it was interrupted.
    for again in [0, 0x1000_0000] {
        other("interrupted", || { let mut p = [0i32; 2]; call!(22, &raw mut p);
            let a = Act { who: counted as *const () as usize, mask: [0; 16], flags: again, own: 0 }; assert_eq!(unsafe { sigaction(10, &a, std::ptr::null_mut()) }, 0);
            let (pid, tid) = (call!(39), call!(186));
            let t = std::thread::spawn(move || { ms(100); call!(234, pid, tid, 10); ms(100); call!(1, p[1], c"x".as_ptr(), 1) });
            put(b"-");
            let n = old(3, [p[0] as u64, low, 1, 0, 0, 0]);
            let got = unsafe { *(low as *const u8) } as char; t.join().unwrap();
            println!("interrupted, {again:x}: {n}, got {got}, ran {}", RAN.load(SeqCst)); });
    }
    other("the end", || { old(252, [9, 0, 0, 0, 0, 0]); println!("it lived"); });
}
/// The lines about it that `/proc` has of a program or a thread.
fn lines(at: &str) -> Vec<String> { fs::read_to_string(at).unwrap_or_default().lines().filter(|l| l.starts_with("Seccomp") || l.starts_with("NoNew")).map(|l| l.replace('\t', " ")).collect() }
fn heirs() {
    println!("without: {:?}", lines("/proc/self/status"));
    other("a child", || { bound(); on(ASKED, ERROR | 9); other("its child", || println!("a child: {}", ask()));
        println!("a thread: {}", std::thread::spawn(ask).join().unwrap());
        on(ASKED, ERROR | 10);
        println!("two: {:?}", lines("/proc/self/status"));
        flush();
        println!("no program: {}", Command::new("/proc/self/exe").arg("after").exec()); });
    // The first thread has ended, and the others go on: what does the program say then?
    other("the first one gone", || { bound(); on(ASKED, ERROR | 9); std::thread::spawn(|| { ms(100); println!("the first one gone: {:?}", lines("/proc/self/status")); flush(); call!(231, 0); }); call!(60, 0); });
    // A thread's own list is its own.
    other("a thread's own", || { bound(); let r = std::thread::spawn(|| { on(ASKED, ERROR | 9); ask() }).join().unwrap(); println!("a thread's own: {r}, the first one: {}", ask() > 0); });
}
fn together() {
    static NUMBER: AtomicI32 = AtomicI32::new(0);
    static GO_ON: AtomicI32 = AtomicI32::new(0);
    let thread = |own: Option<u32>| { NUMBER.store(0, SeqCst); let t = std::thread::spawn(move || { if let Some(a) = own { bound(); on(39, a); } NUMBER.store(call!(186) as i32, SeqCst); while GO_ON.load(SeqCst) == 0 { ms(2); } (ask(), call!(157, 39, 0, 0, 0, 0)) }); while NUMBER.load(SeqCst) == 0 { ms(2); } t };
    let all = |flags: u64| take(flags, &[step(0x20, 0, 0, 0), step(0x15, 0, 1, ASKED), step(6, 0, 0, ERROR | 6), step(6, 0, 0, GO)]);
    other("all at once", || { let t = [thread(None), thread(None)]; bound(); println!("all at once: {}", all(1));
        println!("{:?}", lines(&format!("/proc/self/task/{}/status", NUMBER.load(SeqCst))));
        GO_ON.store(1, SeqCst); println!("they: {:?}, this one: {}", t.map(|t| t.join().unwrap()), ask()); });
    // One has a list of its own: nobody gets the new one.
    other("one refuses", || { let free = thread(None); let t = thread(Some(ERROR | 5)); let its = NUMBER.load(SeqCst); bound(); println!("one refuses: {} {}", all(1) == its as i64, all(17));
        GO_ON.store(1, SeqCst); println!("they go on: {} {}, this one: {}", t.join().unwrap().0 > 0, free.join().unwrap().0 > 0, ask() > 0); });
    // It has one that the caller has too: that is no hindrance.
    other("the same before", || { bound(); on(39, ERROR | 5); let t = thread(None); on(39, ERROR | 6); println!("the same before: {}", all(1)); GO_ON.store(1, SeqCst); println!("it: {:?}", t.join().unwrap()); });
}
/// A signal for one thread goes only to one of the program that is named. A filter lets a program do that with its own number.
fn threads() {
    let mut p = [0i32; 2];
    call!(22, p.as_mut_ptr());
    let kid = unsafe { fork() };
    if kid == 0 { call!(37, 10); call!(0, p[0], p.as_mut_ptr(), 1); unsafe { _exit(5) } }
    let me = call!(39);
    println!("another program's thread: {:?}", [0, 10, 9].map(|s| call!(234, me, kid, s)));
    println!("its own: {} {}", call!(234, kid, kid, 0), call!(234, me, call!(186), 0));
    println!("no numbers: {:?}", [(0, 0), (-1, 1), (me, 0), (me, -1), (0, me)].map(|(a, b)| call!(234, a, b, 0)));
    println!("no signal: {} {}", call!(234, me, me, 65), call!(234, me, me, -1i64));
    println!("none such: {} {} {}", call!(200, 0, 0), call!(200, -1i64, 0), call!(234, me, i32::MAX, 0));
    call!(1, p[1], p.as_ptr(), 1);
    let mut s = 0i32;
    call!(61, kid, &raw mut s, 0, 0);
    println!("it ended with {}", s >> 8);
}
/// Memory that a program and those it starts have together.
fn shared() -> &'static [AtomicI32; 4] { unsafe { &*(call!(9, 0, 4096, 3, 0x21, -1i64, 0) as *const [AtomicI32; 4]) } }
/// What is left of a program or a thread when it ends.
fn ends() {
    // `exec` with other threads: they are gone, and how the program ends is said by the new one alone.
    let sleep = || { for _ in 0..3 { std::thread::spawn(|| loop { ms(1000) }); } ms(20); };
    let again = |what: &str| -> ! { let e = Command::new("/proc/self/exe").arg(what).exec(); panic!("{e}") };
    for (what, answer) in [("goes on", GO), ("program", PROGRAM), ("thread", 0), ("signal", SIGNAL)] {
        let ends = [false, true].map(|first| status(|| { bound(); on(ASKED, answer); sleep(); if first { again("asked") } let _ = std::thread::spawn(move || again("asked")).join(); }));
        println!("exec with other threads, {what}: {ends:?}");
    }
    println!("and it leaves with 7: {}", status(|| { sleep(); again("leaves") }));
    // One of those had a list of its own. It counts no more.
    other("all at once after exec", || { bound(); std::thread::spawn(|| { on(39, ERROR | 5); loop { ms(1000) } }); ms(20); again("all") });
    println!("the last one says it: {} {}", status(|| { std::thread::spawn(|| { ms(50); call!(60, 7); }); call!(60, 3); }), status(|| { std::thread::spawn(|| { ms(50); call!(231, 7); }); call!(60, 3); }));
    println!("the last one ended by its list: {}", status(|| { bound(); on(ASKED, 0); std::thread::spawn(|| { ms(50); ask(); }); call!(60, 3); }));
    // The end of a pipe that nobody can write to any more, though a thread with files of its own is still there.
    for first in [false, true] {
        other("files", || { let mut p = [0i32; 2]; call!(22, p.as_mut_ptr());
            std::thread::spawn(move || { if !first { call!(272, 0x400); } ms(50); call!(3, p[1]); ms(50); let mut l = [p[0] as u32, 1]; println!("the end of a pipe, {}: {}", if first { "the first one's own files" } else { "another's own" }, call!(7, l.as_mut_ptr(), 1, 3000)); flush(); call!(231, 0); });
            ms(20); if first { call!(272, 0x400); } call!(60, 0); });
    }
    let made = |f: u64| { let r = call!(56, f, 0, 0, 0, 0); if r == 0 { unsafe { _exit(0) } } if r > 0 { call!(61, r, 0, 0, 0); } r.min(1) };
    other("clone", || println!("clone, one without the other: {:?}", [0x1_0000, 0x1_0100, 0x1_0800, 0x800, 0xA00].map(|f| made(f | 17))));
    let kid = unsafe { fork() };
    if kid == 0 { bound(); on(39, ERROR | 5); on(39, ERROR | 6); unsafe { _exit(0) } }
    // It has ended, and nobody has asked for that yet.
    call!(247, 1, kid, 0, 0x0100_0004, 0);
    println!("ended, not asked for: {:?}", lines(&format!("/proc/{kid}/status")));
    call!(61, kid, 0, 0, 0);
}
/// A thread's very first act: is its program over? Then another one, which nobody waits for.
extern "C" fn newborn(at: *mut u8) -> i32 {
    let s = unsafe { &*(at as *const [AtomicI32; 4]) };
    if s[0].load(SeqCst) == 1 && call!(57) == 0 { ms(20); s[1].fetch_add(1, SeqCst); call!(231, 0); }
    loop { call!(60, 0); }
}
/// How many of 20 programs did something after their end, by a list, by signal 9 and by themselves.
fn newborns() -> [i32; 3] {
    let s = shared();
    let all = [0, 1, 2].map(|way| { s[1].store(0, SeqCst);
        for _ in 0..20 { s[0].store(0, SeqCst); status(|| { bound(); on(ASKED, PROGRAM); let stack = Box::leak(vec![0u8; 65536].into_boxed_slice());
            unsafe { clone(newborn, stack.as_mut_ptr().add(65520), 0x5_0F00, s.as_ptr() as *mut u8) };
            s[0].store(1, SeqCst); match way { 0 => { ask(); } 1 => { call!(62, call!(39), 9); } _ => { call!(231, 0); } } }); }
        ms(200); s[1].load(SeqCst) });
    all
}
/// Bits that nobody knows. Who ignores them does a call that a filter, which knows only the known ones, has let through as harmless.
fn odd() {
    // Which single bits are not simply refused, added to what is right. Those that AXIOM refuses though Linux knows them are left out: `own` has them.
    fn bits(name: &str, right: u64, wide: u32, but: &[u32], does: impl Fn(u64) -> i64) { println!("{name}: {:?}", (0..wide).filter(|b| !but.contains(b)).filter_map(|b| { let r = does(right | 1 << b); (r != -22).then_some((b, r.min(0))) }).collect::<Vec<_>>()); }
    let shut = |r: i64| { if r > 2 { call!(3, r); } r };
    let page = || call!(9, 0, 8192, 3, 0x22, -1i64, 0);
    let m = page();
    let file = call!(319, c"odd".as_ptr(), 2);
    call!(77, file, 8192);
    let (dir, path) = (c"/tmp/odd", c"/tmp/odd/file");
    call!(83, dir.as_ptr(), 0o700);
    let make = || shut(call!(2, path.as_ptr(), 0o102, 0o600));
    make();
    bits("mprotect", 1, 64, &[], |b| call!(10, m, 4096, b));
    bits("mremap", 0, 64, &[1, 2], |b| call!(25, m, 4096, 4096, b, 0));
    bits("msync", 0, 32, &[], |b| call!(26, m, 4096, b));
    println!("madvise: {:?}", [0i64, 1, 2, 3, 4, 8, 11, 19, 5, 6, 7, 26, 99, 104, 1 << 20, -1].map(|n| call!(28, page(), 4096, n)));
    bits("dup3", 0, 32, &[], |b| call!(292, 1, 800, b));
    let mut p = [0i32; 2];
    let at = p.as_mut_ptr() as u64;
    bits("pipe2", 0, 32, &[7, 14], |b| { let r = call!(293, at, b); if r == 0 { for n in unsafe { std::ptr::read(at as *const [i32; 2]) } { call!(3, n); } } r });
    bits("eventfd2", 0, 32, &[], |b| shut(call!(290, 0, b)));
    bits("epoll_create1", 0, 32, &[], |b| shut(call!(291, b)));
    let none = 0u64;
    bits("signalfd4", 0, 32, &[], |b| shut(call!(289, -1i64, &raw const none, 8, b)));
    bits("timerfd_create", 0, 32, &[], |b| shut(call!(283, 1, b)));
    let (t, zero) = (call!(283, 1, 0), [0u64; 4]);
    bits("timerfd_settime", 0, 32, &[], |b| call!(286, t, b, zero.as_ptr(), 0));
    bits("memfd_create", 0, 26, &[2], |b| shut(call!(319, c"x".as_ptr(), b)));
    let mut some = [0u8; 256];
    let some = some.as_mut_ptr() as u64;
    bits("getrandom", 0, 32, &[], |b| call!(318, some, 8, b));
    bits("close_range", 0, 32, &[], |b| call!(436, 900, 901, b));
    bits("socket", 1, 32, &[], |b| shut(call!(41, 1, b, 0)));
    bits("socketpair", 1, 32, &[], |b| { let r = call!(53, 1, b, 0, at); if r == 0 { for n in unsafe { std::ptr::read(at as *const [i32; 2]) } { call!(3, n); } } r });
    let l = call!(41, 1, 0o4001, 0);
    let name = { let mut a = [0u8; 12]; a[0] = 1; a[3..10].copy_from_slice(b"odd-one"); a };
    call!(49, l, name.as_ptr(), 10); call!(50, l, 1);
    bits("accept4", 0, 32, &[], |b| shut(call!(288, l, 0, 0, b)));
    bits("fstatat", 0, 32, &[], |b| call!(262, -100i64, path.as_ptr(), some, b));
    bits("statx", 0, 32, &[], |b| call!(332, -100i64, path.as_ptr(), b, 0x7FF, some));
    bits("faccessat2", 0, 32, &[], |b| call!(439, -100i64, path.as_ptr(), 0, b));
    bits("access", 0, 32, &[], |b| call!(21, path.as_ptr(), b));
    bits("linkat", 0, 32, &[], |b| { let r = call!(265, -100i64, path.as_ptr(), -100i64, c"/tmp/odd/two".as_ptr(), b); call!(87, c"/tmp/odd/two".as_ptr()); r });
    bits("unlinkat", 0, 32, &[], |b| { let r = call!(263, -100i64, path.as_ptr(), b); make(); r });
    bits("renameat2", 0, 32, &[2], |b| { let r = call!(316, -100i64, path.as_ptr(), -100i64, c"/tmp/odd/two".as_ptr(), b); call!(87, c"/tmp/odd/two".as_ptr()); make(); r });
    bits("fchownat", 0, 32, &[], |b| call!(260, -100i64, path.as_ptr(), -1i64, -1i64, b));
    bits("utimensat", 0, 32, &[], |b| call!(280, -100i64, path.as_ptr(), 0, b));
    bits("execveat", 0, 32, &[16], |b| call!(322, -100i64, c"/tmp/odd/none".as_ptr(), 0, 0, b));
    bits("fallocate", 0, 32, &[4], |b| call!(285, file, b, 0, 4096));
    bits("copy_file_range", 0, 32, &[], |b| call!(326, file, 0, file, 0, 0, b));
    bits("lseek", 0, 32, &[2], |b| if b == 1 { 0 } else { call!(8, file, 0, b) });
    bits("flock", 8, 32, &[5], |b| if b & 3 != 0 { 0 } else { call!(73, file, b) });
    bits("wait4", 1, 32, &[], |b| if b == 1 { 0 } else { call!(61, -1i64, 0, b, 0) });
    bits("waitid", 5, 32, &[], |b| call!(247, 0, 0, some, b, 0));
    bits("clock_nanosleep", 0, 32, &[], |b| call!(230, 1, b, zero.as_ptr(), 0));
    bits("sigaltstack", 0, 32, &[], |b| { let s = [some, b, 65536]; let r = call!(131, s.as_ptr(), 0); let off = [0u64, 2, 0]; call!(131, off.as_ptr(), 0); r });
    bits("sigprocmask", 0, 32, &[], |b| if b < 4 { 0 } else { call!(14, b, &raw const none, 0, 8) });
    bits("getrusage", 0, 32, &[], |b| call!(98, b, some));
    bits("futex", 1, 32, &[], |b| if b & 0xF != 1 { 0 } else { call!(202, some & !3, b, 1, 0, 0, 0) });
    bits("shutdown", 0, 32, &[], |b| call!(48, l, b).min(0));
    println!("two at once: {:?}", [call!(26, m, 4096, 5), call!(436, 901, 900, 0), call!(332, -100i64, path.as_ptr(), 0x6000, 0x7FF, some), call!(332, -100i64, path.as_ptr(), 0, 1u64 << 31, some)]);
    // For the stack alone there is one bit more: down to where it begins.
    println!("the stack: {} {}", call!(10, &raw const t as u64 & !4095, 4096, 3 | 1u64 << 24), call!(10, m, 4096, 3 | 1u64 << 25));
    // What a link leads to isn't started when that is asked.
    call!(88, c"/proc/self/exe".as_ptr(), c"/tmp/odd/link".as_ptr());
    println!("a link: {}", call!(322, -100i64, c"/tmp/odd/link".as_ptr(), 0, 0, 0x100));
    // A second name for a link, or for what it leads to.
    call!(88, path.as_ptr(), c"/tmp/odd/to".as_ptr());
    println!("a second name: {:?}", [0, 0x400].map(|f| { let to = c"/tmp/odd/two".as_ptr(); (call!(265, -100i64, c"/tmp/odd/to".as_ptr(), -100i64, to, f), call!(89, to, some, 64), call!(87, to)) }));
    // Files of its own, and only then some are closed: another thread has them still.
    println!("closed only here: {:?}", { let f = call!(32, file); let r = std::thread::spawn(move || call!(436, f, f, 2)).join().unwrap(); (r, call!(3, f)) });
    // These numbers are 32 bits, and what is above is nothing.
    println!("above 32 bits: {:?}", [call!(292, 1, 801, 1u64 << 32), call!(318, some, 8, 1u64 << 40), call!(21, path.as_ptr(), 1u64 << 33), call!(436, 900, 901, 1u64 << 32), call!(28, page(), 4096, 1u64 << 32 | 4)].map(|r| r.min(0)));
    let _ = fs::remove_dir_all("/tmp/odd");
}
/// What is AXIOM's own, or can't be asked of every Linux.
fn own() {
    // Linux shows a list what a 64-bit program left in the upper halves, though the call never uses it. Here the list sees what is carried out.
    other("upper halves", || { bound(); third(3); let up = 0xFFFF_FFFF_0000_0000u64; println!("upper halves: {} {}", old(20, [0, 0, up | 3, 0, 0, 0]) > 0, old(20, [0, 0, up | 4, 0, 0, 0])); });
    println!("rooms: {:?}", [0x2_0000u64, 0x200_0000, 0x400_0000, 0x800_0000, 0x1000, 0x8000].map(|f| call!(56, f | 17, 0, 0, 0, 0)));
    println!("rooms, by itself: {:?}", [0x2_0000u64, 0x80, 0x200_0000, 0x400_0000, 0x800_0000, 0x2000_0000, 1].map(|f| call!(272, f)));
    println!("by itself: {} {}", call!(272, 0), call!(272, 0x400));
    // Some Linux kernels take this for call 39 of another kind of program.
    println!("no other kinds of numbers: {}", call!(39 | 0x4000_0000));
    println!("after the end: {:?}", newborns());
    // Linux does these. To say yes and not do them would be worse than a no.
    println!("not done: {:?}", [call!(28, call!(9, 0, 4096, 3, 0x22, -1i64, 0), 4096, 18), call!(28, call!(9, 0, 4096, 3, 0x22, -1i64, 0), 4096, 10), call!(25, call!(9, 0, 4096, 3, 0x22, -1i64, 0), 4096, 8192, 3, 0x7000_0000), call!(322, -100i64, c"/programs/filters".as_ptr(), 0, 0, 1 << 16), call!(293, [0i32; 2].as_mut_ptr(), 1 << 14)]);
    bound();
    println!("not offered: {:?}", [call!(317, 0, 0, 0), call!(157, 22, 1, 0, 0, 0), call!(317, 1, 2, 0), call!(317, 1, 8, 0), call!(317, 3, 0, 0)]);
    println!("answers without anybody: {:?}", [0x7FF0_0000u32, 0x7FC0_0000].map(|a| call!(317, 2, 0, &raw const a)));
    // AXIOM's own calls go past a list like all others.
    for n in [0xA000u32, 0xA006, 0xA00B, 0xA00F] { on(n, ERROR | 40); }
    println!("AXIOM's own: {:?}", [0xA000, 0xA006, 0xA00B, 0xA00F].map(|n| call!(n, 0, 0, 0)));
    let at = CString::new("/programs/filters").unwrap();
    println!("a file is still there: {}", call!(21, at.as_ptr(), 0));
}
fn main() {
    for part in std::env::args().skip(1) {
        match part.as_str() {
            "arguments" => arguments(), "lists" => lists(), "answers" => answers(), "signal" => signal(), "older" => older(), "heirs" => heirs(), "together" => together(), "threads" => threads(), "ends" => ends(), "odd" => odd(), "own" => own(),
            "after" => println!("another program after it: {} {:?}", ask(), lines("/proc/self/status")),
            "asked" => { ask(); call!(60, 5); }
            "leaves" => { call!(60, 7); }
            "all" => println!("all at once after exec: {}", take(1, &[step(6, 0, 0, GO)])),
            // Ends itself by its own list, as a person sees it.
            "end" => { bound(); on(ASKED, PROGRAM); ask(); println!("it lived"); }
            _ => panic!("arguments, lists, answers, signal, older, heirs, together, threads, ends, odd, own, end"),
        }
    }
}
