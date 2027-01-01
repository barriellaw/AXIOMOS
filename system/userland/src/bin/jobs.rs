//! Stopping programs and letting them go on, what their parent hears of it, and who may use a terminal. Nothing in it knows about
//! AXIOM. A test runs it on this computer too and compares, so it prints facts, and no numbers that depend on the computer. It runs
//! the parts that it is given the names of, in a session of its own, and signals only what it started. `at PROGRAM KEYS...` is a person at a
//! terminal: it types each of KEYS once the screen is still, and prints what the screen showed.
use std::{fs, sync::atomic::{AtomicU32, Ordering::SeqCst}, time::{Duration, Instant}};

/// As the C library has it: who is called, a mask, what else, and something of its own.
#[repr(C)]
struct Act { who: usize, mask: [u64; 16], flags: i32, own: usize }
unsafe extern "C" { fn syscall(n: i64, ...) -> i64; fn sigaction(n: i32, new: *const Act, old: *mut Act) -> i32; fn fork() -> i32; fn _exit(c: i32) -> !; fn __errno_location() -> *mut i32; }
/// The answer, or the error's number below 0.
macro_rules! call { ($n:expr $(, $a:expr)*) => {{ let r = unsafe { syscall($n $(, $a as u64)*) }; if r < 0 { -unsafe { *__errno_location() } as i64 } else { r } }} }

static CAME: [AtomicU32; 65] = [const { AtomicU32::new(0) }; 65];
extern "C" fn came(n: i32) { CAME[n as usize].fetch_add(1, SeqCst); }
const USUAL: usize = 0;
const IGNORE: usize = 1;
fn act(sig: i32, who: usize, flags: i32) { unsafe { sigaction(sig, &Act { who, mask: [0; 16], flags, own: 0 }, std::ptr::null_mut()); } }
fn count(sig: i32) { act(sig, came as *const () as usize, 0); }
fn block(sig: i32) { let m = 1u64 << (sig - 1); call!(14, 0, &raw const m, 0, 8); }
fn kill(p: i32, sig: i32) -> i64 { call!(62, p, sig) }
fn me() -> i32 { call!(39) as i32 }
fn group() -> i32 { call!(121, 0) as i32 }
fn ms(n: u64) { std::thread::sleep(Duration::from_millis(n)); }
/// Another program that does this. It ends with 7 unless it ends itself.
fn start(f: impl FnOnce()) -> i32 { let p = unsafe { fork() }; if p == 0 { f(); unsafe { _exit(7) } } p }
fn idle() -> i32 { start(|| loop { call!(34); }) }
fn line() -> [i32; 2] { let mut p = [0i32; 2]; call!(22, p.as_mut_ptr()); p }
fn tell(l: [i32; 2], v: i32) { call!(1, l[1], &raw const v, 4); }
/// Waits for a number, but not for ever.
fn hear(l: [i32; 2]) -> Option<i32> { let mut p = [l[0] as u32, 1]; let mut v = 0i32; (call!(7, p.as_mut_ptr(), 1, 3000) == 1 && call!(0, l[0], &raw mut v, 4) == 4).then_some(v) }
fn state(p: i32) -> char { fs::read_to_string(format!("/proc/{p}/stat")).ok().and_then(|s| s.rsplit(')').next().and_then(|r| r.chars().nth(1))).unwrap_or('-') }
/// Whether it has stopped, given time to; or whether it goes on.
fn stops(p: i32) -> bool { for _ in 0..600 { if state(p) == 'T' { return true; } ms(5); } false }
fn goes(p: i32) -> bool { for _ in 0..600 { if state(p) != 'T' { return true; } ms(5); } false }
fn stays(p: i32) -> bool { ms(80); state(p) != 'T' }
fn told(s: i32) -> String { match (s & 127, s >> 8 & 255) { (0, n) => format!("ended with {n}"), (127, _) if s == 0xFFFF => "goes on".into(), (127, n) => format!("stopped by {n}"), (n, _) => format!("closed by {n}") } }
/// What `wait4` says. 1: at once, 2: also when stopped, 8: also when it goes on.
fn wait(p: i32, how: i32) -> String { let mut s = 0i32; match call!(61, p, &raw mut s, how, 0) { 0 => "nothing".into(), n if n < 0 => format!("error {}", -n), _ => told(s) } }
fn end(p: i32) { kill(p, 9); call!(61, p, 0, 0, 0); }

/// Each call that waits is stopped after a tenth of a second and goes on when its time is over. One that began anew would take twice as long.
fn calls() {
    let names = ["nanosleep", "clock_nanosleep", "poll", "futex", "pause", "sigsuspend", "read", "epoll_wait", "epoll_pwait", "ppoll", "select", "wait4"];
    let one = |k: usize| -> i64 {
        let (t, long) = ([1u64, 0], 1000);
        let (l, none, word) = (line(), 0u64, 0u32);
        let mut e = [0u32; 3];
        let many = call!(291, 0);
        if (4..7).contains(&k) { count(14); call!(37, 1); }
        match k {
            0 => call!(35, t.as_ptr(), 0), 1 => call!(230, 1, 0, t.as_ptr(), 0), 2 => call!(7, 0, 0, long), 3 => call!(202, &raw const word, 0, 0, t.as_ptr(), 0, 0),
            4 => call!(34), 5 => call!(130, &raw const none, 8), 6 => call!(0, l[0], e.as_mut_ptr(), 1),
            7 => call!(232, many, e.as_mut_ptr(), 1, long), 8 => call!(281, many, e.as_mut_ptr(), 1, long, 0, 8),
            9 => call!(271, 0, 0, t.as_ptr(), 0, 8), 10 => call!(23, 0, 0, 0, 0, t.as_ptr()), _ => { let p = start(|| ms(1000)); let r = call!(61, p, 0, 0, 0); if r > 0 { r - p as i64 } else { r } }
        }
    };
    for minds in [false, true] {
        let kids: Vec<_> = (0..names.len()).map(|k| { let l = line(); (l, start(|| { if minds { count(18); } let at = Instant::now(); let r = one(k); tell(l, r as i32); tell(l, at.elapsed().as_millis() as i32); })) }).collect();
        ms(100);
        for (_, p) in &kids { kill(*p, 19); }
        ms(1200);
        for (_, p) in &kids { kill(*p, 18); }
        for (k, (l, p)) in kids.iter().enumerate() {
            let (r, t) = (hear(*l), hear(*l).unwrap_or(9999));
            // Linux gives these two the time that was left.
            println!("{}{}: {r:?}{}", names[k], if minds { ", with a handler for 18" } else { "" }, if k == 9 || k == 10 { "" } else if t < 1800 { ", in time" } else { ", late" });
            end(*p);
        }
    }
}
fn reports() {
    let p = idle();
    kill(p, 19);
    println!("stopped {}: {}, {}, again {}", stops(p), wait(p, 1), wait(p, 3), wait(p, 3));
    kill(p, 18);
    println!("goes on {}: {}, {}, again {}", goes(p), wait(p, 3), wait(p, 9), wait(p, 9));
    kill(p, 18);
    println!("18 to one that runs: {}", wait(p, 9));
    kill(p, 19); stops(p); kill(p, 18);
    println!("a stop nobody asked about: {} {}", wait(p, 3), wait(p, 9));
    kill(p, 19); stops(p); kill(p, 18); kill(p, 19); stops(p);
    println!("stopped again: {} {}", wait(p, 11), wait(p, 11));
    kill(p, 15);
    println!("15 to a stopped one: {} {}", !stays(p), wait(p, 1));
    kill(p, 18);
    println!("after 18: {}", wait(p, 0));
    let p = idle();
    kill(p, 19); stops(p); kill(p, 9);
    println!("9 to a stopped one: {} {}", wait(p, 10), wait(p, 10));
    let p = idle();
    call!(234, p, p, 19);
    println!("sent to a thread, 19: {}", stops(p));
    call!(200, p, 18);
    println!("18: {}", goes(p));
    kill(p, 19); stops(p); call!(234, p, p, 9);
    println!("9: {}", wait(p, 0));
    println!("options and groups that aren't there: {} {}", wait(-1, 16), wait(i32::MIN, 1));
    let ready = line();
    let p = start(|| { let m = !0u64; call!(14, 2, &raw const m, 0, 8); act(18, IGNORE, 0); act(20, IGNORE, 0); tell(ready, 1); loop { call!(34); } });
    hear(ready);
    kill(p, 20);
    println!("20 ignored: {}", stays(p));
    kill(p, 19);
    println!("all blocked and ignored, 19: {}", stops(p));
    kill(p, 18);
    println!("18: {}", goes(p));
    end(p);
    // Two threads: one waits in a call, the other stops them all.
    let l = line();
    let p = start(|| { let t = std::thread::spawn(move || { ms(300); tell(l, 5); }); kill(me(), 19); t.join().unwrap(); });
    println!("both threads stopped: {}, {}", stops(p), { ms(400); let mut q = [l[0] as u32, 1]; call!(7, q.as_mut_ptr(), 1, 0) });
    kill(p, 18);
    println!("both go on: {:?} {}", hear(l), wait(p, 0));
}
/// What a signal 17 says, read as a file, and the calls that say more than `wait4`.
fn details() {
    block(17);
    let m = 1u64 << 16;
    let f = call!(289, -1i64, &raw const m, 8, 0o4000);
    let read = |p: i32| { let mut b = [0u32; 32]; let n = call!(0, f, b.as_mut_ptr(), 128); if n < 0 { "none".into() } else { format!("signal {}, code {}, that program {}, status {}", b[0], b[2], b[3] == p as u32, b[10]) } };
    let p = idle();
    kill(p, 19); stops(p); ms(20);
    println!("a stop: {}", read(p));
    kill(p, 18); goes(p); ms(20);
    println!("going on: {}", read(p));
    act(17, came as *const () as usize, 1);
    kill(p, 19); stops(p); ms(20);
    println!("a stop, not wanted: {}, but {}", read(p), wait(p, 3));
    kill(p, 9);
    println!("the end: {} {}", wait(p, 0), { ms(20); read(p) });
    act(17, USUAL, 0);
    let p = idle();
    kill(p, 19); stops(p); ms(20); kill(p, 9); ms(50);
    println!("a stop and the end, read late: {}", read(p));
    end(p);
    let id = |what: &str, kind: i32, id: i32, how: i32, p: i32| {
        let mut b = [0x5A5A_5A5Au32; 32];
        let r = call!(247, kind, id, b.as_mut_ptr(), how, 0);
        println!("{what}: {r}, {} {} {}, that program {}, {}, the rest untouched {}", b[0], b[1], b[2], if b[4] == 0 { "none" } else if b[4] == p as u32 { "yes" } else { "no" }, b[6], b[3] == 0x5A5A_5A5A && b[7..].iter().all(|w| *w == 0x5A5A_5A5A));
    };
    id("no children", 0, 0, 5, 0);
    let p = idle();
    for (what, kind, n, how) in [("nothing yet", 0, 0, 5), ("nothing asked", 0, 0, 1), ("unknown option", 0, 0, 4 | 16), ("unknown kind", 7, 0, 4), ("one: 0", 1, 0, 5), ("my group", 2, 0, 5), ("group -1", 2, -1, 5)] { id(what, kind, n, how, p); }
    kill(p, 19); stops(p);
    id("stopped, and kept", 1, p, 2 | 0x100_0000, p);
    id("stopped", 1, p, 3, p);
    id("stopped, again", 1, p, 3, p);
    kill(p, 18); goes(p);
    id("goes on", 1, p, 9, p);
    kill(p, 9); ms(50);
    id("ended, but only stops asked", 1, p, 3, p);
    id("ended, but only going on asked", 1, p, 9, p);
    id("closed", 1, p, 4, p);
    let p = start(|| ());
    id("ended", 1, p, 4, p);
    let p = start(|| ());
    println!("nowhere to put it: {}", call!(247, 1, p, 0, 4, 0));
    let p = start(|| ());
    println!("a bad place: {}, then {}", call!(247, 1, p, 1u64 << 63, 4, 0), wait(p, 0));
    let p = start(|| ());
    println!("a bad place for wait4: {}, then {}", call!(61, p, 1u64 << 63, 0, 0), wait(p, 0));
    // While both wait, what lets go on takes away what stops.
    let l = line();
    let p = start(|| { call!(109, 0, 0); block(20); kill(me(), 20); kill(me(), 18); let m = 1u64 << 19; call!(14, 1, &raw const m, 0, 8); tell(l, 1); loop { call!(34); } });
    println!("a stop taken back before it came: {:?}", hear(l));
    end(p);
    // A program with two threads that is just being stopped, or is stopped and shall be again, and 9 for one of them.
    let soon = |p: i32| { for _ in 0..200 { let r = wait(p, 1); if r != "nothing" { return r; } ms(10); } end(p); "nothing, for two seconds".into() };
    for (again, second) in [(false, true), (false, false), (true, true), (true, false)] {
        let l = line();
        let p = start(|| { std::thread::spawn(move || { tell(l, call!(186) as i32); loop { call!(34); } }); loop { call!(34); } });
        let t = hear(l).unwrap_or(p);
        kill(p, 19);
        if again { wait(p, 2); kill(p, 19); }
        call!(234, p, if second { t } else { p }, 9);
        println!("stopped {}, then 9 to the {} thread: {}", if again { "twice" } else { "once" }, if second { "second" } else { "first" }, soon(p));
    }
    // The signal about a child comes with the child, also for whoever has a handler and doesn't want to go on waiting.
    count(17);
    let p = start(|| { ms(150); kill(me(), 19); });
    println!("handled 17, a stop: {}", wait(p, 2));
    end(p);
    let p = start(|| ms(150));
    println!("an end: {}", wait(p, 0));
    let p = start(|| ms(150));
    println!("an end, for waitid: {}", call!(247, 1, p, 0, 4, 0));
    act(17, USUAL, 0);
}
fn spin(n: u128) { let t = Instant::now(); while t.elapsed().as_millis() < n { std::hint::spin_loop(); } }
fn used() {
    let own = |b: &[u64; 18]| b[0] * 1_000_000 + b[1] + b[2] * 1_000_000 + b[3];
    let ask = |who: i32| { let mut b = [0u64; 18]; call!(98, who, b.as_mut_ptr()); own(&b) };
    let work = || start(|| { let mut v = vec![1u8; 60 << 20]; v[5] = 2; std::hint::black_box(&v); drop(v); while ask(0) < 200_000 { std::hint::spin_loop(); } });
    let p = work();
    let mut b = [0u64; 18];
    call!(247, 1, p, 0, 4 | 0x100_0000, 0);
    println!("not waited for: {}", ask(-1) < 50_000);
    println!("waited for {}: time {}, most memory {}", call!(61, p, 0, 0, b.as_mut_ptr()) == p as i64, own(&b) > 100_000, b[4] > 55_000);
    println!("now it counts: {}", ask(-1) > 100_000);
    let before = ask(-1);
    act(17, IGNORE, 0);
    let p = work();
    println!("nobody waits: {}, counted {}", wait(p, 0), ask(-1) > before + 50_000);
    act(17, USUAL, 0);
    let p = start(|| { let q = work(); call!(61, q, 0, 0, 0); });
    call!(61, p, 0, 0, b.as_mut_ptr());
    println!("a child's child: {}", own(&b) > 100_000);
    let p = start(|| for _ in 0..6 { let mut v = vec![1u8; 30 << 20]; v[5] = 2; std::hint::black_box(&v); });
    call!(61, p, 0, 0, b.as_mut_ptr());
    println!("six times the same memory: {}", (28_000..60_000).contains(&b[4]));
    b = [9; 18];
    let p = idle();
    println!("nothing to tell: {}, untouched {}", call!(61, p, 0, 1, b.as_mut_ptr()), b == [9; 18]);
    end(p);
    let mut seen = std::collections::BTreeSet::new();
    let t = Instant::now();
    while seen.len() < 40 && t.elapsed().as_secs() < 3 { seen.insert(ask(0)); spin(1); }
    println!("small steps: {}, and of a thread: {}, unknown: {}", seen.len() >= 40, ask(1) > 20_000 && ask(1) <= ask(0), call!(98, 5, b.as_mut_ptr()));
    // By its own time: on a busy computer it may get little of it.
    std::thread::scope(|s| { s.spawn(|| { let t = ask(1); while ask(1) < t + 100_000 { std::hint::spin_loop(); } }); });
    println!("another thread's time isn't mine: {}", ask(0) > ask(1) + 50_000);
    let mut w = [0u64; 4];
    println!("times {}: mine {}, my children's {}", call!(100, w.as_mut_ptr()) > 0, w[0] + w[1] > 0, w[2] + w[3] > 20);
}
fn orphans() {
    // The parent waits for its vfork child, which has stopped.
    let l = line();
    let p = start(|| {
        let c: i64;
        // Without a function around it: both would come back from that one through the same stack.
        unsafe { std::arch::asm!("syscall", inlateout("rax") 58i64 => c, out("rcx") _, out("r11") _); }
        if c == 0 { let me = me(); tell(l, me); kill(me, 19); }
        unsafe { _exit(3) }
    });
    let c = hear(l).unwrap_or(0);
    println!("a vfork child stops: {}, 19 to its parent: {}", stops(c), { kill(p, 19); stays(p) });
    kill(p, 9);
    println!("9 to its parent: {}", { let mut s = String::new(); for _ in 0..400 { s = wait(p, 1); if s != "nothing" { break; } ms(5); } s });
    kill(c, 9);
    for stopped in [true, false] {
        let l = line();
        let p = start(|| {
            call!(109, 0, 0);
            let go = line();
            let c = start(|| { call!(109, 0, 0); count(1); count(18); tell(l, me()); tell(go, 1); if stopped { kill(me(), 19); } ms(if stopped { 60 } else { 400 }); tell(l, CAME[1].load(SeqCst) as i32); tell(l, CAME[18].load(SeqCst) as i32); });
            hear(go);
            if stopped { stops(c); } else { ms(50); }
        });
        call!(61, p, 0, 0, 0);
        let c = hear(l).unwrap_or(0);
        println!("its shell ended, {}: 1 came {:?}, 18 came {:?}", if stopped { "stopped" } else { "running" }, hear(l), hear(l));
        kill(c, 9);
    }
    for sig in [19, 20, 21, 22] {
        let (l, go) = (line(), line());
        let p = start(|| { start(|| { call!(109, 0, 0); tell(l, me()); tell(go, 1); loop { call!(34); } }); hear(go); });
        call!(61, p, 0, 0, 0);
        let c = hear(l).unwrap_or(0);
        kill(c, sig);
        println!("nobody can bring it back, {sig}: stopped {}", if sig == 19 { stops(c) } else { !stays(c) });
        kill(c, 9);
    }
    for sig in [20, 19] {
        let l = line();
        let p = start(|| { call!(112); tell(l, 1); loop { call!(34); } });
        hear(l);
        kill(-p, sig);
        println!("the leader of a session, {sig}: stopped {}", if sig == 19 { stops(p) } else { !stays(p) });
        end(p);
    }
}

const GET: u64 = 0x5401;
const SET: u64 = 0x5402;
const FRONT: u64 = 0x5410;
fn ioctl(fd: i64, what: u64, v: u32) -> i64 { call!(16, fd, what, &raw const v) }
fn modes(fd: i64) -> [u8; 60] { let mut m = [0u8; 60]; call!(16, fd, GET, m.as_mut_ptr()); m }
/// Takes `off` out of the local modes and puts `on` in.
fn change(m: &[u8; 60], off: u32, on: u32) -> [u8; 60] { let mut m = *m; let l = u32::from_le_bytes(m[12..16].try_into().unwrap()) & !off | on; m[12..16].copy_from_slice(&l.to_le_bytes()); m }
const SUSPEND: usize = 17 + 10;
const FROM_BEHIND: u32 = 0x100;
/// Lines as a person sees them: with what a program wrote over or wiped away gone.
fn screen(b: &[u8]) -> Vec<String> {
    let (mut all, mut line, mut x) = (vec![], Vec::<char>::new(), 0);
    let text: Vec<char> = String::from_utf8_lossy(b).chars().collect();
    let mut i = 0;
    while i < text.len() {
        match text[i] {
            '\r' => x = 0, '\n' => { all.push(line.drain(..).collect::<String>()); x = 0; } '\x08' => x -= 1.min(x),
            '\x1b' => {
                let from = i + 2;
                i = from;
                while i < text.len() && !text[i].is_ascii_alphabetic() { i += 1; }
                let n = text[from.min(i)..i].iter().collect::<String>().parse().unwrap_or(1);
                match text.get(i) { Some('J' | 'K') => line.truncate(x), Some('C') => x += n, Some('D') => x -= n.min(x), _ => {} }
            }
            c => { if x < line.len() { line[x] = c } else { line.resize(x, ' '); line.push(c); } x += 1; }
        }
        i += 1;
    }
    all.push(line.into_iter().collect());
    all
}
fn at(program: &str, keys: &[String]) {
    let (m, s) = terminal(0o400);
    act(22, USUAL, 0);
    let size = [30u16, 200, 0, 0];
    call!(16, m, 0x5414, size.as_ptr());
    let path = format!("{program}\0");
    let p = start(|| {
        call!(112);
        call!(16, s, 0x540E, 0);
        for n in 0..3 { call!(33, s, n); }
        call!(3, m);
        call!(3, s);
        let words = [path.as_ptr() as usize, 0];
        unsafe extern "C" { static environ: usize; }
        call!(59, path.as_ptr(), words.as_ptr(), environ);
    });
    call!(3, s);
    let mut all = vec![];
    // Still means nothing new for a while, and at least something at first.
    let mut rest = || { let (mut still, mut waited) = (0, 0); while still < 12 && waited < 200 { ms(25); waited += 1; let mut b = [0u8; 4096]; let n = call!(0, m, b.as_mut_ptr(), 4096); if n > 0 { all.extend(&b[..n as usize]); still = 0; } else if !all.is_empty() { still += 1; } if n == -5 { break; } } };
    rest();
    for k in keys { let k = k.replace("\\r", "\r").replace("^Z", "\x1a").replace("^C", "\x03").replace("^D", "\x04"); call!(1, m, k.as_ptr(), k.len()); rest(); }
    println!("{}", screen(&all).join("\n"));
    println!("the shell: {}", wait(p, 1));
    call!(3, m);
    call!(61, p, 0, 0, 0);
}
/// A terminal: the end that types, and the other one. It becomes this session's, unless `how` has 0o400.
fn terminal(how: i32) -> (i64, i64) {
    let m = call!(2, c"/dev/ptmx".as_ptr(), 0o4402);
    let (mut n, zero) = (0u32, 0u32);
    call!(16, m, 0x80045430u64, &raw mut n);
    call!(16, m, 0x40045431, &raw const zero);
    let path = format!("/dev/pts/{n}\0");
    let s = call!(2, path.as_ptr(), 2 | how);
    act(22, IGNORE, 0);
    (m, s)
}
fn typed(m: i64, k: &str) { call!(1, m, k.as_ptr(), k.len()); ms(60); }
fn printed(m: i64) -> String { ms(60); let mut b = [0u8; 4096]; let n = call!(0, m, b.as_mut_ptr(), 4096); if n < 0 { "nothing".into() } else { format!("{:?}", String::from_utf8_lossy(&b[..n as usize])) } }
fn keys() {
    let (m, s) = terminal(0);
    let old = modes(s);
    // Without 0x200, so that a control letter that means nothing is printed as it is.
    let mut off = change(&old, 0x200, 0);
    off[SUSPEND] = 0;
    for (what, set) in [("as usual", old), ("keeping what was typed", change(&old, 0, 0x80)), ("no signals", change(&old, 0x201, 0)), ("no key for it", off), ("no echo", change(&old, 8, 0))] {
        call!(16, s, SET, set.as_ptr());
        let p = start(|| { call!(109, 0, 0); act(22, USUAL, 0); loop { call!(34); } });
        call!(109, p, p);
        ioctl(s, FRONT, p as u32);
        typed(m, "one\ntw");
        let before = printed(m);
        typed(m, "\x1a");
        ms(60);
        let (mut left, text) = (0u32, format!("{before} {}", printed(m)));
        call!(16, s, 0x541B, &raw mut left);
        println!("Control+Z, {what}: {}, printed {text}, left to read {left}", wait(p, 3));
        end(p);
        ioctl(s, FRONT, group() as u32);
        call!(16, s, 0x540B, 2);
    }
    call!(16, s, SET, old.as_ptr());
    // A read that waits, and is stopped, moved behind or both. It begins only in front, or a slow computer stops it with 21 before anything was typed; and nothing goes on
    // before it waits, or it is moved behind first and stays stopped for ever.
    let reader = |l: [i32; 2]| {
        let p = start(|| { call!(109, 0, 0); let mut f = 0u32; while f != me() as u32 { ms(1); call!(16, s, 0x540F, &raw mut f); } let mut b = [0u8; 64]; tell(l, 0); tell(l, call!(0, s, b.as_mut_ptr(), 64) as i32); });
        call!(109, p, p);
        ioctl(s, FRONT, p as u32);
        hear(l);
        for _ in 0..600 { if state(p) == 'S' { break; } ms(5); }
        ms(60);
        p
    };
    let l = line();
    let p = reader(l);
    ioctl(s, FRONT, group() as u32);
    typed(m, "hello\n");
    println!("moved behind while it waits: read {:?}, {}", hear(l), wait(p, 0));
    let p = reader(l);
    typed(m, "\x1a");
    println!("a read and Control+Z: {}", wait(p, 2));
    ioctl(s, FRONT, group() as u32);
    kill(-p, 18);
    println!("goes on behind: {}", wait(p, 2));
    ioctl(s, FRONT, p as u32);
    kill(-p, 18);
    ms(60);
    typed(m, "abc\n");
    println!("goes on in front: read {:?}, {}", hear(l), wait(p, 0));
    // The front group has ended.
    ioctl(s, FRONT, p as u32);
    println!("nobody in front any more: read {}", call!(0, s, [0u8; 9].as_mut_ptr(), 9));
}
/// What may be done from behind, depending on what the program does about the signal.
fn behind() {
    let (_, s) = terminal(0);
    let m = call!(2, c"/dev/ptmx".as_ptr(), 0o4402);
    let old = modes(s);
    let front = || ioctl(s, FRONT, group() as u32);
    let job = |sig: i32, how: usize, f: &dyn Fn() -> i64| {
        let l = line();
        let p = start(|| { call!(109, 0, 0); act(22, USUAL, 0); match how { 1 => act(sig, IGNORE, 0), 2 => block(sig), 3 => count(sig), _ => {} } hear(l); let r = f(); let code = if r < 0 { -r as i32 } else { 200 }; unsafe { _exit(code) } });
        call!(109, p, p);
        tell(l, 1);
        let r = wait(p, 2);
        end(p);
        front();
        r.replace("ended with 200", "works").replace("ended with", "error")
    };
    let orphan = |f: &dyn Fn() -> i64| {
        let l = line();
        let p = start(|| { let go = line(); start(|| { call!(109, 0, 0); act(22, USUAL, 0); tell(go, 1); ms(100); let r = f(); tell(l, if r < 0 { r as i32 } else { 0 }); }); hear(go); });
        call!(61, p, 0, 0, 0);
        let r = hear(l);
        front();
        r
    };
    let all = |what: &str, sig: i32, f: &dyn Fn() -> i64| println!("{what}: {}; ignored: {}; blocked: {}; handled: {}; nobody to bring it back: {:?}", job(sig, 0, f), job(sig, 1, f), job(sig, 2, f), job(sig, 3, f), orphan(f));
    let mut v = [0u32; 32];
    let at = v.as_mut_ptr() as u64;
    all("reading", 21, &|| call!(0, s, at, 1));
    all("writing", 22, &|| call!(1, s, c"x".as_ptr(), 1));
    call!(16, s, SET, change(&old, 0, FROM_BEHIND).as_ptr());
    all("writing where that is refused", 22, &|| call!(1, s, c"x".as_ptr(), 1));
    call!(16, s, SET, old.as_ptr());
    let place = old.as_ptr() as u64;
    for (what, n, a) in [("asking for modes", GET, at), ("setting modes", SET, place), ("setting them after what was printed", 0x5403, place), ("and forgetting what was typed", 0x5404, place), ("forgetting", 0x540B, 0), ("holding up", 0x540A, 1), ("who is in front", 0x540F, at), ("whose session", 0x5429, at), ("how much to read", 0x541B, at)] {
        all(what, 22, &|| call!(16, s, n, a));
    }
    all("coming in front", 22, &|| ioctl(s, FRONT, group() as u32));
    let l = line();
    let p = start(|| { act(22, USUAL, 0); hear(l); let r = call!(16, s, SET, place); unsafe { _exit(if r < 0 { -r as i32 } else { 0 }) } });
    call!(109, p, p);
    tell(l, 1);
    let first = wait(p, 2);
    ioctl(s, FRONT, p as u32);
    kill(p, 18);
    println!("changing modes: {first}, and brought in front: {}", wait(p, 0));
    front();
    // A terminal of nobody isn't minded.
    let zero = 0u32;
    call!(16, m, 0x40045431, &raw const zero);
    let t = call!(16, m, 0x5441, 0o4402);
    println!("somebody else's terminal: read {}, modes {}, front {}", job(21, 0, &|| call!(0, t, at, 1)), job(22, 0, &|| call!(16, t, SET, place)), job(22, 0, &|| ioctl(t, FRONT, group() as u32)));
}
fn groups() {
    let set = |p: i32, g: i32| call!(109, p, g);
    let p = idle();
    println!("a child: its own group {}, mine {}, one that isn't there {}, below 0 {}", set(p, p), set(p, group()), set(p, 0x3FFF_FFF0), set(p, -5));
    println!("not my child: {}, not there: {}", set(call!(110) as i32, 0), set(0x3FFF_FFF0, 0));
    let l = line();
    let q = start(|| { call!(112); tell(l, 1); loop { call!(34); } });
    hear(l);
    println!("a child that leads a session: {}, its group for another child: {}, for me: {}", set(q, group()), set(p, q), set(0, q));
    end(q);
    let q = start(|| { let c = idle(); call!(112); let r = set(c, c); end(c); tell(l, r as i32); });
    println!("a child that stayed in the session I left: {:?}", hear(l));
    end(q);
    let q = start(|| { let args = [c"/proc/self/exe".as_ptr(), c"idle".as_ptr(), std::ptr::null()]; call!(59, args[0], args.as_ptr(), args.as_ptr().wrapping_add(2)); });
    for _ in 0..600 { if fs::read(format!("/proc/{q}/cmdline")).is_ok_and(|c| c.ends_with(b"\0idle\0")) { break; } ms(5); }
    println!("a child that runs another program: {}", set(q, q));
    end(q);
    end(p);
    println!("me, who leads the session: {}", set(0, 0));
}
fn main() {
    let parts: Vec<String> = std::env::args().skip(1).collect();
    if parts == ["idle"] { loop { call!(34); } }
    if parts == ["stops"] { println!("it stops"); kill(me(), 19); println!("it goes on"); return; }
    if parts.len() > 2 && parts[0] == "at" { let p = start(|| { call!(112); at(&parts[1], &parts[2..]); unsafe { _exit(0) } }); wait(p, 0); return; }
    // Terminals belong to sessions, and each part that has one needs its own.
    for a in parts {
        println!("== {a}");
        let p = start(|| {
            call!(112);
            match a.as_str() { "calls" => calls(), "reports" => reports(), "details" => details(), "used" => used(), "orphans" => orphans(), "keys" => keys(), "behind" => behind(), "groups" => groups(), _ => panic!("no such part") }
            unsafe { _exit(0) }
        });
        println!("{}", wait(p, 0));
    }
}
