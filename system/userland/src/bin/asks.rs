//! What a program asks for itself with `prctl`: its name, a signal when its parent ends, the children of others, and a few promises. Nothing in it
//! knows about AXIOM, except `list`. A test runs it on this computer too and compares, so it prints facts, and no numbers that depend on the
//! computer, on who runs it, or on what it was given at its start: it sets first and asks then.
use std::{ffi::CString, fs, io::Write, os::unix::ffi::OsStrExt, os::unix::process::CommandExt, process::Command, sync::atomic::{AtomicI32, Ordering::SeqCst}, time::Duration};

/// As the C library has it: who is called, a mask, what else, and something of its own.
#[repr(C)]
struct Act { who: usize, mask: [u64; 16], flags: i32, own: usize }
unsafe extern "C" { fn syscall(n: i64, ...) -> i64; fn sigaction(n: i32, new: *const Act, old: *mut Act) -> i32; fn fork() -> i32; fn _exit(c: i32) -> !; fn __errno_location() -> *mut i32; }
/// The answer, or the error's number below 0.
macro_rules! call { ($n:expr $(, $a:expr)*) => {{ let r = unsafe { syscall($n $(, $a as u64)*) }; if r < 0 { -unsafe { *__errno_location() } as i64 } else { r } }} }
/// With rubbish in what a request doesn't use.
fn ask(n: u64, a: u64) -> i64 { call!(157, n, a, 7, 8, 9) }
fn exact(n: u64, a: [u64; 4]) -> i64 { call!(157, n, a[0], a[1], a[2], a[3]) }
fn number(n: u64) -> i32 { let mut v = -7i32; let r = ask(n, &raw mut v as u64); if r < 0 { r as i32 } else { v } }

fn ms(n: u64) { std::thread::sleep(Duration::from_millis(n)); }
fn me() -> i32 { call!(39) as i32 }
fn parent() -> i32 { call!(110) as i32 }
fn kill(p: i32, sig: i32) -> i64 { call!(62, p, sig) }
/// Another program that does this. It ends with 7 unless it ends itself.
fn start(f: impl FnOnce()) -> i32 { let p = unsafe { fork() }; if p == 0 { f(); quit(7) } p }
fn quit(c: i32) -> ! { let _ = std::io::stdout().flush(); unsafe { _exit(c) } }
fn line() -> [i32; 2] { let mut p = [0i32; 2]; call!(22, p.as_mut_ptr()); p }
fn tell(l: [i32; 2], v: i32) { call!(1, l[1], &raw const v, 4); }
/// Waits for a number, but not for ever.
fn hear(l: [i32; 2]) -> i32 { let mut p = [l[0] as u32, 1]; let mut v = 0i32; if call!(7, p.as_mut_ptr(), 1, 5000) == 1 && call!(0, l[0], &raw mut v, 4) == 4 { v } else { println!("heard nothing"); quit(99) } }
fn state(p: i32) -> char { fs::read(format!("/proc/{p}/stat")).ok().and_then(|s| { let at = s.iter().rposition(|c| *c == b')')?; s.get(at + 2).map(|c| *c as char) }).unwrap_or('-') }
/// Whether it gets there, given time to.
fn becomes(p: i32, s: char) -> bool { (0..1000).any(|_| { let is = state(p) == s; if !is { ms(5); } is }) }
fn told(s: i32) -> String { match (s & 127, s >> 8 & 255) { (0, n) => format!("ended with {n}"), (127, n) => format!("stopped by {n}"), (n, _) => format!("closed by {n}") } }
fn wait(p: i32) -> String { let mut s = 0i32; match call!(61, p, &raw mut s, 0, 0) { n if n < 0 => format!("error {}", -n), _ => told(s) } }

static CAME: [AtomicI32; 65] = [const { AtomicI32::new(0) }; 65];
static BY: AtomicI32 = AtomicI32::new(0);
static CODE: AtomicI32 = AtomicI32::new(0);
extern "C" fn came(n: i32, info: *const i32, _: usize) { unsafe { CODE.store(*info.add(2), SeqCst); BY.store(*info.add(4), SeqCst); } CAME[n as usize].fetch_add(1, SeqCst); }
fn act(sig: i32, who: usize, flags: i32) { unsafe { sigaction(sig, &Act { who, mask: [0; 16], flags, own: 0 }, std::ptr::null_mut()); } }
/// 40 is a signal that comes as often as it was sent.
fn count(sig: i32) { CAME[sig as usize].store(0, SeqCst); act(sig, came as *const () as usize, 4); }
fn times(sig: i32) -> i32 { CAME[sig as usize].load(SeqCst) }
/// How often it came, once it came this often, and a moment later.
fn after(sig: i32, n: i32) -> i32 { for _ in 0..1000 { if times(sig) >= n { break; } ms(5); } ms(60); times(sig) }

fn flags() {
    for v in [0, 1, 64, 65, u64::MAX, 0x1_0000_000F] { println!("signal {v:x}: {} then {}", ask(1, v), number(2)); }
    println!("nowhere: {} {} {}", ask(2, 8), ask(37, 8), ask(16, 8));
    println!("a request in 64 bits: {} {}", ask(0x7_0000_0001, 9), number(2));
    ask(1, 0);
    for v in [0, 2, 1, u64::MAX, 0x1_0000_0000] { println!("looked into {v:x}: {} then {}", ask(4, v), ask(3, 0)); }
    for v in [1, 2, 0, u64::MAX, 1] { println!("keeps {v:x}: {} then {}", ask(8, v), ask(7, 0)); }
    for v in [1, 0, 0x1_0000_0000, 0, 5] { println!("takes over {v:x}: {} then {}", ask(36, v), number(37)); }
    // Another thread was there before this one promised anything.
    let (go, said) = (line(), line());
    let t = std::thread::spawn(move || { let before = exact(39, [0; 4]); tell(said, 0); hear(go); before == exact(39, [0; 4]) });
    hear(said);
    for a in [[0, 0, 0, 0], [2, 0, 0, 0], [1, 1, 0, 0], [1, 0, 0, 1], [0x1_0000_0001, 0, 0, 0], [1, 0, 0, 0], [0, 0, 0, 0]] { println!("no new rights {a:x?}: {}", exact(38, a)); }
    println!("then {}, and with more {}", exact(39, [0; 4]), exact(39, [0, 0, 1, 0]));
    tell(go, 0);
    println!("another thread is as before: {}", t.join().unwrap());
    // What a child, a thread and another program get of it.
    let set = || { ask(1, 40); ask(4, 0); ask(8, 1); ask(36, 1); exact(38, [1, 0, 0, 0]); };
    act(40, 1, 0);
    set();
    println!("here:     {}", all());
    wait(start(|| { println!("child:    {}", all()); quit(0) }));
    std::thread::spawn(|| println!("thread:   {}", all())).join().unwrap();
    wait(start(|| { set(); become_program(&std::env::current_exe().unwrap(), "program:  ") }));
    wait(start(|| { std::thread::spawn(move || { set(); become_program(&std::env::current_exe().unwrap(), "from a thread: ") }).join().unwrap() }));
    // A child that has its parent's memory for a while says it for both.
    ask(4, 1);
    let p: i64;
    unsafe { std::arch::asm!("syscall", "test rax, rax", "jnz 2f", "mov eax, 157", "mov edi, 4", "xor esi, esi", "syscall", "mov eax, 60", "xor edi, edi", "syscall", "2:",
        inlateout("rax") 56i64 => p, in("rdi") 0x4111i64 & !0x11 | 17, in("rsi") 0, in("rdx") 0, in("r10") 0, in("r8") 0, out("rcx") _, out("r11") _); }
    println!("in the same memory: {}, then {}", wait(p as i32), ask(3, 0));
}
fn all() -> String { format!("signal {}, looked into {}, keeps {}, takes over {}, no new rights {}", number(2), ask(3, 0), ask(7, 0), number(37), exact(39, [0; 4])) }
fn become_program(file: &std::path::Path, word: &str) { let _ = std::io::stdout().flush(); println!("didn't start: {}", Command::new(file).args(["kept", word]).exec()); }

fn name(b: &[u8]) -> i64 { let mut v = b.to_vec(); v.push(0); ask(15, v.as_ptr() as u64) }
fn named() -> String { let mut b = [b'x'; 20]; let r = ask(16, b.as_mut_ptr() as u64); format!("{r} {}", b.escape_ascii()) }
fn read(p: i32, what: &str) -> Vec<u8> { fs::read(format!("/proc/{p}/{what}")).unwrap_or_default() }
fn shown(p: i32) -> String {
    let (stat, status) = (read(p, "stat"), read(p, "status"));
    let (a, b) = (stat.iter().position(|c| *c == b'(').unwrap_or(0), stat.iter().rposition(|c| *c == b')').map_or(0, |n| n + 1));
    format!("{} | {} | {}", read(p, "comm").escape_ascii(), stat[a..b].escape_ascii(), status.split(|c| *c == b'\n').next().unwrap_or_default().escape_ascii())
}
fn names() {
    for n in [&b"fourteen bytes"[..], b"fifteen bytes..", b"sixteen bytes...", b"many more than sixteen bytes", b"", b"\xff\xfe(\x01) \xc3", "zwölfter Straßenzug".as_bytes(), b"a\nVmRSS:\t9 kB", b"a\\b) R (c"] {
        println!("{}: {} then {}\n  {}", n.escape_ascii(), name(n), named(), shown(me()));
    }
    println!("lines about memory: {}", { name(b"a\nVmRSS:\t9 kB"); read(me(), "status").split(|c| *c == b'\n').filter(|l| l.starts_with(b"VmRSS:")).count() });
    // The last bytes before memory that isn't there.
    let at = call!(9, 0, 8192, 3, 0x22, -1i64, 0) as u64 + 4096;
    call!(11, at, 4096);
    unsafe { std::slice::from_raw_parts_mut((at - 15) as *mut u8, 15).copy_from_slice(b"up to the brink") };
    println!("at the end of memory: {} {}", ask(15, at - 15), named());
    println!("one byte too few: {} {} {} {}", ask(15, at - 14), ask(15, at), ask(15, 0xFFFF_8000_0000_0000), named());
    println!("no room: {} {}", ask(16, at - 15), ask(16, at - 16));
    // Each thread has its own; the program goes by its first.
    name(b"first");
    std::thread::spawn(|| { println!("a new thread: {}", named()); name(b"second"); println!("it says {} and {}", named(), shown(me())); wait(start(|| { println!("its child: {} | {}", named(), shown(me())); quit(0) })); }).join().unwrap();
    println!("the first still: {}", named());
    wait(start(|| {
        name(b"gone");
        let first = me();
        std::thread::spawn(move || { ms(50); name(b"left"); println!("without the first: {}", shown(first)); quit(0) });
        call!(60, 0);
    }));
    let p = start(|| { name(b"ended"); quit(0) });
    println!("one that has ended: {} {}", becomes(p, 'Z'), shown(p));
    wait(p);
    // Another program has the name it was asked for by.
    let dir = std::env::temp_dir().join(format!("asks-{}", me()));
    fs::create_dir(&dir).unwrap();
    let own = std::env::current_exe().unwrap();
    let (link, script, long) = (dir.join("a-link"), dir.join("a-script"), dir.join("a-link-with-a-long-name"));
    for l in [&link, &long] { std::os::unix::fs::symlink(&own, l).unwrap(); }
    fs::write(&script, [b"#!", own.as_os_str().as_bytes(), b" called\n"].concat()).unwrap();
    call!(90, CString::new(script.as_os_str().as_bytes()).unwrap().as_ptr(), 0o755);
    for f in [&link, &long, &script] { wait(start(|| become_program(f, "x"))); }
    wait(start(|| { std::thread::spawn(move || become_program(&link, "x")).join().unwrap() }));
    fs::remove_dir_all(&dir).unwrap();
}

/// A program (`middle`) that starts another (`last`) and ends. This one takes that over, so it can wait for it.
fn family(middle: impl FnOnce(i32, [i32; 2]), last: impl FnOnce(i32, [i32; 2])) -> String {
    ask(36, 1);
    let (l, up) = (line(), line());
    let p = start(|| { let old = me(); let q = start(|| last(old, l)); tell(up, q); middle(q, l) });
    let q = hear(up);
    let first = wait(p);
    let r = format!("{first}, the other {}", wait(q));
    for f in [l, up] { call!(3, f[0]); call!(3, f[1]); }
    r
}
fn signals() {
    // The parent waits until the child is ready, and ends.
    let ends = |_: i32, l: [i32; 2]| { hear(l); };
    println!("{}", family(ends, |old, l| { count(40); ask(1, 40); tell(l, 0); println!("the parent ended: {} times, by it {}, code {}, now with another {}, still set {}", after(40, 1), BY.load(SeqCst) == old, CODE.load(SeqCst), parent() != old, number(2)) }));
    println!("{}", family(ends, |old, l| { count(40); tell(l, 0); while parent() == old { ms(5); } ask(1, 40); ms(100); println!("asked too late: {}", times(40)) }));
    println!("{}", family(ends, |old, l| {
        for s in [10, 12, 40] { count(s); }
        ask(1, 10);
        for s in [12, 40] { let l = line(); std::thread::spawn(move || { ask(1, s); tell(l, 0); ms(9000) }); hear(l); }
        tell(l, 0);
        println!("each thread's own: {} {} {}, now with another {}", after(10, 1), after(12, 1), after(40, 1), parent() != old)
    }));
    println!("{}", family(|q, l| { hear(l); kill(q, 19); becomes(q, 'T'); }, |_, l| { ask(1, 9); tell(l, 0); ms(9000) }));
    }
/// Stopped in a group that nobody can bring back once its parent has ended: signal 1 comes only if the one it asked for didn't let it go on.
fn stopped() {
    for sig in [0, 18] {
        ask(36, 1);
        let up = line();
        let p = start(|| {
            call!(112);
            let q = start(|| { call!(109, 0, 0); count(18); ask(1, sig); tell(up, me()); for _ in 0..1000 { if times(18) > 0 { quit(8) } ms(5); } });
            hear(up);
            kill(q, 19);
            becomes(q, 'T');
            tell(up, q);
            ms(20);
            quit(0)
        });
        wait(p);
        println!("stopped, asked for {sig}: {}", wait(hear(up)));
    }
    // Its own parent is gone, and the last one in its group that somebody outside had started ends.
    ask(36, 0);
    let (up, l) = (line(), line());
    let p = start(|| {
        call!(109, 0, 0);
        let mid = start(|| { let old = me(); start(|| { count(1); while parent() == old { ms(5); } tell(up, me()); for _ in 0..1000 { if times(1) > 0 { break; } ms(5); } tell(l, times(1)); }); quit(0) });
        wait(mid);
        let q = hear(up);
        kill(q, 19);
        becomes(q, 'T');
        ms(20);
        quit(0)
    });
    wait(p);
    println!("the last of its group that counted has ended: {}", hear(l));
}
/// The parts of `signals` with threads and with more than one end.
fn makers() {
    // The thread that made it ends, and its program goes on.
    let (l, up) = (line(), line());
    let q = std::thread::spawn(move || {
        let old = me();
        let q = start(move || { count(40); ask(1, 40); tell(up, 0); println!("its thread ended: {} times, by the parent {}, still with it {}", after(40, 1), BY.load(SeqCst) == old, parent() == old); tell(up, 1); ms(9000) });
        hear(up);
        q
    }).join().unwrap();
    hear(up);
    println!("{}", { kill(q, 9); wait(q) });
    // Another thread that ends has nothing to do with it.
    let q = start(move || { count(40); ask(1, 40); tell(up, 0); hear(l); println!("another thread ended: {}", times(40)); quit(0) });
    hear(up);
    std::thread::spawn(|| ()).join().unwrap();
    ms(50);
    tell(l, 0);
    wait(q);
    // The parent becomes another program: nothing. Then that one ends.
    println!("{}", family(|_, l| { hear(l); println!("didn't start {}", Command::new(std::env::current_exe().unwrap()).arg("linger").exec()) }, |old, l| { count(40); ask(1, 40); tell(l, 0); ms(100); println!("the parent is another program: {}, still with it {}", times(40), parent() == old); println!("and ended: {}", after(40, 1)) }));
    // The thread that made it is gone because another one started a program.
    println!("{}", family_of_threads());
    for adopted in [false, true] { heirs(adopted); }
    // The one that took it over ends too.
    ask(36, 1);
    let (l, up) = (line(), line());
    let a = start(|| {
        ask(36, 1);
        let p = start(|| { let q = start(|| { let old = parent(); count(40); ask(1, 40); tell(l, 0); println!("first {}, with another {}", after(40, 1), parent() != old); tell(l, 1); println!("second {}", after(40, 2)); quit(4) }); tell(up, q); hear(l); quit(0) });
        wait(p);
        hear(l);
        quit(0)
    });
    let q = hear(up);
    println!("{} {}", wait(a), wait(q));
}
/// Threads that end one after the other, each when it is told: first the one that made a program or took it over, then the one that counted as its maker,
/// then the last.
fn heirs(adopted: bool) {
    ask(36, 1);
    let (l, up, gone, ends) = (line(), line(), line(), [line(), line(), line()]);
    // One that is taken over hears of its own maker's end too. It waits for all of them, or its end and the last signal race.
    let all = 3 + adopted as usize;
    let child = move || { count(40); ask(1, 40); for n in 1..=all as i32 { tell(l, 0); let c = after(40, n); tell(up, c); } quit(times(40)) };
    let p = start(move || {
        ask(36, adopted as u64);
        for (i, e) in ends.into_iter().enumerate() {
            std::thread::spawn(move || {
                // The program's first thread is gone by then: it would count as the maker before the others.
                if i == 0 { hear(gone); ms(50); if adopted { let p = start(|| { start(child); hear(l); quit(0) }); wait(p); } else { start(child); hear(l); } tell(up, -1); }
                hear(e);
                call!(60, 0);
            });
        }
        tell(gone, 0);
        call!(60, 0);
    });
    // The first one's end comes before or after what is heard of it.
    let mut heard = vec![];
    if adopted { for _ in 0..2 { heard.push(hear(up)); } heard.sort(); } else { heard.push(hear(up)); }
    for e in ends { tell(e, 0); heard.push(if heard.iter().filter(|n| **n > 0).count() < all { hear(up) } else { 0 }); }
    println!("threads end in turn, taken over {adopted}: {heard:?}, {} {}", wait(p), wait(-1));
}
fn family_of_threads() -> String {
    ask(36, 1);
    let (l, up) = (line(), line());
    let p = start(|| {
        let old = me();
        std::thread::spawn(move || { let q = start(move || { count(40); ask(1, 40); tell(l, 0); println!("its thread made way for a program: {}, by the parent {}, still with it {}", after(40, 1), BY.load(SeqCst) == old, parent() == old); println!("and ended: {}", after(40, 2)); quit(3) }); tell(up, q); ms(9000) });
        hear(l);
        println!("didn't start {}", Command::new(std::env::current_exe().unwrap()).arg("linger").exec())
    });
    let q = hear(up);
    format!("{} {}", wait(p), wait(q))
}

fn children() {
    let top = me();
    ask(36, 1);
    // The nearest that asked, also over a session's end.
    for far in [false, true] {
        let up = line();
        let a = start(|| {
            ask(36, 1);
            let near = me();
            let p = start(|| { let mid = start(|| { if far { call!(112); } let q = start(|| { let old = parent(); tell(up, me()); while parent() == old { ms(5); } println!("taken over by the nearer {}, by the farther {}", parent() == near, parent() == top); quit(5) }); hear(up); let _ = q; quit(0) }); wait(mid); quit(0) });
            println!("{}", wait(p));
            println!("{}, then {}", wait(-1), wait(-1));
            quit(0)
        });
        wait(a);
    }
    // One that had already ended is handed on, with a signal, and tells how it ended.
    let hold = 1u64 << 16;
    call!(14, 0, &raw const hold, 0, 8);
    let up = line();
    let p = start(|| { let q = start(|| quit(5)); becomes(q, 'Z'); tell(up, q); quit(3) });
    let q = hear(up);
    becomes(p, 'Z');
    let mut info = [0i32; 32];
    let sig = call!(128, &raw const hold, info.as_mut_ptr(), 0, 8);
    println!("signal {sig} for the one handed on {}, code {}, status {}", info[4] == q, info[2], info[6]);
    println!("{} and {}, then {}", wait(q), wait(p), wait(-1));
    // Who doesn't care about signal 17 keeps none.
    // Linux says that there is nobody to wait for a moment before the last trace is gone.
    let left = |q| { for _ in 0..200 { if state(q) == '-' { return "nothing"; } std::thread::sleep(std::time::Duration::from_millis(5)); } "something" };
    act(17, 1, 0);
    start(|| { act(17, 0, 0); let q = start(|| quit(5)); becomes(q, 'Z'); tell(up, q); quit(3) });
    let q = hear(up);
    println!("ignored: {}, and there is {} left of it", wait(-1), left(q));
    act(17, 0, 2);
    let _p = start(|| { act(17, 0, 0); let q = start(|| quit(5)); becomes(q, 'Z'); tell(up, q); quit(3) });
    let q = hear(up);
    println!("not kept: {}, and there is {} left of it", wait(-1), left(q));
    act(17, 0, 0);
    // Too late, and off again. Whoever is above this program gets the first.
    ask(36, 0);
    let l = line();
    let p = start(|| { let q = start(|| { let old = parent(); tell(up, me()); while parent() == old { ms(5); } tell(l, (parent() == top) as i32); quit(0) }); let _ = q; ms(20); quit(0) });
    hear(up);
    wait(p);
    let taken = hear(l);
    ask(36, 1);
    println!("without asking: {taken}, asked too late: {}", wait(-1));
    let p = start(|| { let q = start(|| { let old = parent(); tell(up, me()); while parent() == old { ms(5); } tell(l, (parent() == top) as i32); hear(up); quit(6) }); let _ = q; ms(20); quit(0) });
    let q = hear(up);
    wait(p);
    let taken = hear(l);
    ask(36, 0);
    println!("taken {taken}, may be moved {}, and stays: {}", call!(109, q, q), { tell(up, 0); wait(q) });
    ask(36, 1);
    // A stopped group: whoever took it over could let it go on, if it is in the same session.
    for far in [false, true] {
        let p = start(|| { if far { call!(112); } let q = start(|| { call!(109, 0, 0); tell(up, me()); loop { call!(34); } }); hear(up); kill(q, 19); becomes(q, 'T'); tell(up, q); ms(20); quit(0) });
        ms(1);
        wait(p);
        let q = hear(up);
        ms(50);
        println!("stopped, in {} session: {}", if far { "another" } else { "the same" }, state(q) == 'T');
        kill(q, 9);
        println!("{}", wait(q));
    }
}

/// Many at once, and some that mean harm. How often the first of these is told differs on Linux.
fn crowd() {
    ask(36, 1);
    let (up, l) = (line(), line());
    // Twenty threads with a child each, all ended at once: each child hears of it once.
    let p = start(|| {
        for _ in 0..20 { std::thread::spawn(move || { start(|| { count(40); ask(1, 40); tell(up, 0); quit(after(40, 1) + 10) }); ms(9000) }); hear(up); }
        quit(0)
    });
    println!("{}: {:?}", wait(p), { let mut all: Vec<String> = (0..20).map(|_| wait(-1)).collect(); all.sort(); all.dedup(); all });
    // One starts the next, 300 deep, and each takes over what is below it, or only the first does. Ended from the top, from the bottom, and all at once.
    fn deeper(n: i32, up: [i32; 2], adopts: bool) { if adopts { ask(36, 1); } tell(up, me()); if n > 0 { start(|| deeper(n - 1, up, adopts)); } loop { call!(34); } }
    for adopts in [true, false] {
        for how in ["top", "bottom", "all"] {
            let first = start(|| { call!(109, 0, 0); deeper(299, up, adopts) });
            let all: Vec<i32> = (0..300).map(|_| hear(up)).collect();
            match how { "top" => for p in &all { kill(*p, 9); }, "bottom" => for p in all.iter().rev() { kill(*p, 9); }, _ => { kill(-first, 9); } }
            let mut got = 0;
            while !wait(-1).starts_with("error") { got += 1; }
            println!("{how}, {adopts}: {got}, left {}", all.iter().filter(|p| state(**p) != '-').count());
        }
    }
    // One that takes over and never asks. Others go on, and when it ends there is room again.
    let p = start(|| {
        ask(36, 1);
        let mut n = 0;
        loop { match unsafe { fork() } { 0 => { if unsafe { fork() } == 0 { quit(0) } quit(0) } p if p < 0 => break, _ => n += 1 } if n % 64 == 0 { ms(1); } }
        ms(100);
        tell(up, n);
        hear(l);
        quit(0)
    });
    let mut poll = [up[0] as u32, 1];
    println!("until there were no more: {}", call!(7, poll.as_mut_ptr(), 1, 60000) == 1 && hear(up) > 100);
    println!("the others go on: {} {}", me() > 0, fs::read("/proc/self/comm").is_ok());
    tell(l, 0);
    println!("{}", wait(p));
    println!("room again: {}", wait(start(|| quit(5))));
}

/// The longest that this program had no turn, in thousandths of a second, while this happens and until it is over.
fn longest(does: impl FnOnce(), over: impl Fn() -> bool) -> u128 {
    does();
    let mut most = 0;
    for _ in 0..3000 { let t = std::time::Instant::now(); ms(1); most = most.max(t.elapsed().as_millis()); if over() { break; } }
    most
}
fn small(f: impl FnOnce() + Send + 'static) { std::thread::Builder::new().stack_size(16384).spawn(f).unwrap(); }
/// Threads that end one after the other, and a child of theirs with many threads that want to hear of it.
fn threads_that_end(threads: usize, childs: usize, sig: u64) -> u128 {
    ask(36, 1);
    let (up, go, top) = (line(), line(), line());
    let p = start(|| {
        call!(3, go[1]);
        let q = start(|| { call!(3, go[0]); for _ in 0..childs { small(move || { ask(1, sig); tell(up, 0); loop { call!(34); } }); } loop { call!(34); } });
        for _ in 0..childs { hear(up); }
        for _ in 0..threads { small(move || { tell(up, 0); let mut b = 0u8; call!(0, go[0], &raw mut b, 1); call!(60, 0); }); }
        for _ in 0..threads { hear(up); }
        tell(top, q);
        let mut b = 0u8;
        call!(0, go[0], &raw mut b, 1);
        call!(60, 0);
    });
    let q = hear(top);
    ms(50);
    let most = longest(|| { call!(3, go[1]); }, || state(p) == 'Z');
    (kill(q, 9), wait(p), wait(q));
    for n in [up[0], up[1], go[0], top[0], top[1]] { call!(3, n); }
    most
}
/// Programs deep in each other that take over what is below them, and end from the bottom up. The lowest has many children, each in a group of its own, which
/// want this signal.
fn programs_that_end(depth: i32, childs: i32, adopts: bool, sig: u64) -> u128 {
    ask(36, 1);
    let up = line();
    fn level(n: i32, childs: i32, adopts: bool, sig: u64, up: [i32; 2]) {
        ask(36, adopts as u64);
        if n > 0 {
            let l = line();
            start(|| { call!(3, l[0]); level(n - 1, childs, adopts, sig, up); tell(l, 0); call!(3, l[1]); call!(60, 0); });
            call!(3, l[1]);
            hear(l);
            call!(3, l[0]);
        } else { for _ in 0..childs { start(|| { call!(109, 0, 0); ask(1, sig); tell(up, me()); loop { call!(34); } }); } }
        // Those started last have their turn last. So the lowest one's goes first when all are ended.
        small(move || { tell(up, 0); loop { call!(34); } });
    }
    let first = start(|| { call!(109, 0, 0); level(depth, childs, adopts, sig, up); call!(60, 0); });
    let all: Vec<i32> = (0..childs + depth + 1).map(|_| hear(up)).filter(|p| *p > 0).collect();
    ms(50);
    let most = longest(|| { kill(-first, 9); }, || state(first) == 'Z');
    for p in all { kill(p, 9); }
    while !wait(-1).starts_with("error") {}
    for n in up { call!(3, n); }
    most
}
/// Programs that each have as many filters over their calls as there may be, one hanging on the other. Made one after the other: together all would be
/// ready only at the very end, and `hear` doesn't wait that long.
fn filters_that_end(childs: i32) -> u128 {
    let (up, next) = (line(), line());
    let first = start(|| {
        call!(109, 0, 0);
        for _ in 0..childs { start(|| { let goes = 0x7FFF_0000_0000_0006u64; let list = [1u64, &raw const goes as u64]; call!(157, 38, 1, 0, 0, 0); while call!(317, 1, 0, list.as_ptr()) == 0 {} tell(up, me()); tell(next, 0); loop { call!(34); } }); hear(next); }
        loop { call!(34); }
    });
    let all: Vec<i32> = (0..childs).map(|_| hear(up)).collect();
    let most = longest(|| { kill(-first, 9); }, || all.iter().all(|p| !std::path::Path::new(&format!("/proc/{p}")).exists() || state(*p) == 'Z'));
    while !wait(-1).starts_with("error") {}
    for n in up.into_iter().chain(next) { call!(3, n); }
    most
}
/// How long everybody else waits meanwhile. The computer may be busy with something else, so the best of three counts.
fn others_wait() {
    let best = |what: &str, f: &dyn Fn() -> u128| { let all = [f(), f(), f()]; let n = *all.iter().min().unwrap(); println!("{what}: {}", if n < 100 { "no wait".into() } else { format!("others had no turn for {n} ms, {all:?}") }); };
    best("threads", &|| threads_that_end(300, 550, 0));
    best("threads and 18", &|| threads_that_end(300, 550, 18));
    best("programs", &|| programs_that_end(300, 500, false, 0));
    best("programs that take over", &|| programs_that_end(300, 500, true, 0));
    best("programs that take over, and 18", &|| programs_that_end(300, 500, true, 18));
    best("filters", &|| filters_that_end(300));
}

/// What is only true in AXIOM: nobody has rights there. See 46, stage 1. Linux ends a program that does this.
fn list() {
    let code: [u64; 1] = [0x7FFF_0000_0000_0006]; // "allow", as a list of one
    let good = [1u64, code.as_ptr() as u64];
    println!("filters: {} {} {} {} {} {}", exact(21, [0; 4]), exact(22, [2, 0, 0, 0]), exact(22, [2, good.as_ptr() as u64, 0, 0]), exact(22, [2, 0xFFFF_8000_0000_0000, 0, 0]), exact(22, [1, 0, 0, 0]), call!(317, 1, 0, good.as_ptr()));
    println!("still answered: {}", call!(110) >= 0);
    println!("rights: {:?}", [0, 40, 41, u64::MAX, 0x1_0000_0000].map(|n| (exact(23, [n, 0, 0, 0]), exact(24, [n, 0, 0, 0]))));
    for n in [23, 47] { println!("counted with {n}: {}", (0..100).find(|i| if n == 23 { exact(23, [*i, 0, 0, 0]) } else { exact(47, [1, *i, 0, 0]) } < 0).unwrap()); }
    ask(8, 0);
    println!("bits: {} {} {} {}", exact(27, [0; 4]), exact(28, [0; 4]), { ask(8, 1); exact(27, [0; 4]) }, exact(28, [16, 0, 0, 0]));
    println!("rights that stay: {:?}", [[1, 40, 0, 0], [1, 41, 0, 0], [2, 0, 0, 0], [2, 41, 0, 0], [3, 0, 0, 0], [3, 41, 0, 0], [4, 0, 0, 0], [4, 1, 0, 0], [0, 0, 0, 0], [5, 0, 0, 0], [1, 0, 1, 0], [1, 0, 0, 1]].map(|a| exact(47, a)));
    let known: Vec<u64> = (0..=100).chain([0x53564D41, 0x59616D61, 0x41555856, u32::MAX as u64]).filter(|n| exact(*n, [0; 4]) != -22).collect();
    println!("answered otherwise than 22: {known:?}");
}

fn main() {
    let a: Vec<String> = std::env::args().collect();
    match a.get(1).map(|s| s.as_str()) {
        Some("kept") if a[2] == "x" => { println!("started as {} | {}", named(), shown(me())); name(b"renamed"); return println!("then {}", shown(me())); }
        Some("kept") => return println!("{}{}", a[2], all()),
        Some("called") => return println!("by a script: {} | {}", named(), shown(me())),
        Some("linger") => return ms(300),
        // A service whose name isn't text, cut in the middle of a letter, or looks like a line about its memory.
        Some("poses") => { name(if a[2] == "half" { "zwölfter Straßenzug".as_bytes() } else { b"a\nVmRSS:\t9 kB" }); println!("posing"); loop { call!(34); } }
        _ => {}
    }
    for part in &a[1..] { match part.as_str() { "flags" => flags(), "names" => names(), "signals" => { signals(); stopped() } "makers" => makers(), "children" => children(), "list" => list(), "crowd" => crowd(), "others" => others_wait(), _ => panic!("{part}?") } }
}
