//! The filters that programs put over their own calls, beside this computer's Linux: the same lists are taken, and each says the same. No virtual
//! computer is needed: the kernel and this test use the same file.
extern crate alloc;
#[path = "../system/kernel/src/filter.rs"]
mod filter;
use filter::*;
use std::rc::Rc;

unsafe extern "C" { fn fork() -> i32; fn waitpid(p: i32, s: *mut i32, how: i32) -> i32; fn pipe(p: *mut i32) -> i32; }
/// A call of this computer's, and the address behind it. The same for all of them, because there is only one place that makes them.
#[inline(never)]
fn call(n: u64, a: [u64; 6]) -> (i64, u64) {
    let (r, behind): (i64, u64);
    unsafe { std::arch::asm!("lea {b}, [rip + 77f]", "syscall", "77:", b = out(reg) behind, inlateout("rax") n => r, in("rdi") a[0], in("rsi") a[1], in("rdx") a[2], in("r10") a[3], in("r8") a[4], in("r9") a[5], out("rcx") _, out("r11") _); }
    (r, behind)
}
struct Dice(u64);
impl Dice {
    fn next(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 }
    fn below(&mut self, n: u32) -> u32 { (self.next() >> 20) as u32 % n }
    fn pick<T: Copy>(&mut self, of: &[T]) -> T { of[self.below(of.len() as u32) as usize] }
}
const CODES: [u16; 41] = [0, 1, 2, 3, 4, 5, 6, 7, 0xc, 0x14, 0x15, 0x16, 0x1c, 0x1d, 0x20, 0x24, 0x25, 0x2c, 0x2d, 0x34, 0x35, 0x3c, 0x3d, 0x44, 0x45, 0x4c, 0x4d, 0x54, 0x5c, 0x60, 0x61, 0x64, 0x6c, 0x74, 0x7c, 0x80, 0x81, 0x84, 0x87, 0xa4, 0xac];
/// The call that the lists are about: who the parent is. Everything else goes on, or the program that tries it couldn't tell.
const ASKED: u64 = 110;
const GO: u32 = 0x7FFF_0000;
fn step(code: u16, yes: u8, no: u8, k: u32) -> Step { Step { code, yes, no, k } }

/// A list with anything in it, mostly one that can be run. What it has worked out comes back as an error's number, 12 bits of it.
fn any(d: &mut Dice, about: &About) -> Vec<Step> {
    let n = 1 + d.below(40);
    // The cells are written first, mostly, or hardly any list would be taken.
    let mut l = vec![step(0x20, 0, 0, 0), step(0x15, 1, 0, ASKED as u32), step(6, 0, 0, GO)];
    if d.below(8) > 0 { for c in 0..16 { l.push(step(d.pick(&[2, 3]), 0, 0, c)); } }
    for i in 0..n {
        let left = n - i - 1;
        let near = |d: &mut Dice| if d.below(200) == 0 { d.below(256) as u8 } else { d.below(left.min(9) + 1) as u8 };
        let code = match d.below(100) { 0 if d.below(4) == 0 => d.next() as u16, 1..20 => 0x20, 20..45 => d.pick(&[0x15, 0x1d, 0x25, 0x2d, 0x35, 0x3d, 0x45, 0x4d]), _ => d.pick(&CODES) };
        let number = match d.below(4) { 0 => d.next() as u32, 1 => about[d.below(16) as usize], _ => d.below(40) };
        let wrong = d.below(150) == 0;
        let k = match code {
            _ if wrong => number,
            0x20 => d.below(16) * 4,
            2 | 3 | 0x60 | 0x61 => d.below(16),
            5 => near(d) as u32,
            0x64 | 0x74 => d.below(32),
            0x34 => number.max(1),
            6 => 0x5_0000 | d.below(4096),
            _ => number,
        };
        // What ends it early says something that can be told.
        let code = if code == 0x16 { 0x87 } else { code };
        l.push(step(code, near(d), near(d), k));
    }
    l.extend([step(0x74, 0, 0, d.below(21)), step(0x54, 0, 0, 0xFFF), step(0x44, 0, 0, 0x5_0000), step(0x16, 0, 0, 0)]);
    l
}
/// What this computer's Linux makes of it: whether it takes it, and then the call's answer, or none when the program ended at it.
fn linux(l: &[Step], args: [u64; 6]) -> (bool, Option<i64>) {
    let mut p = [0i32; 2];
    assert_eq!(unsafe { pipe(p.as_mut_ptr()) }, 0);
    let list = [l.len() as u64, l.as_ptr() as u64];
    let kid = unsafe { fork() };
    if kid == 0 {
        // Bound, and no dump of its memory. From here on nothing but calls.
        call(157, [38, 1, 0, 0, 0, 0]);
        call(157, [4, 0, 0, 0, 0, 0]);
        let tell = |v: i64| { call(1, [p[1] as u64, &raw const v as u64, 8, 0, 0, 0]); };
        let r = call(317, [1, 0, list.as_ptr() as u64, 0, 0, 0]).0;
        tell(r);
        if r == 0 { tell(call(ASKED, args).0); }
        loop { call(231, [0; 6]); }
    }
    call(3, [p[1] as u64, 0, 0, 0, 0, 0]);
    let mut got = [0i64; 2];
    let mut n = 0;
    while let r @ 1.. = call(0, [p[0] as u64, got.as_mut_ptr() as u64 + n, 16 - n, 0, 0, 0]).0 { n += r as u64; if n == 16 { break; } }
    call(3, [p[0] as u64, 0, 0, 0, 0, 0]);
    let mut s = 0;
    unsafe { waitpid(kid, &mut s, 0) };
    assert!(n >= 8 && (got[0] == 0 || got[0] == -22), "{got:?} {n} {s}");
    (got[0] == 0, (n == 16).then_some(got[1]))
}
#[test]
fn lists_say_what_they_say_on_linux() {
    let mut d = Dice(0x5EED_0046_0A0A_1234);
    let behind = call(39, [0; 6]).1;
    let (mut taken, mut refused, mut ended) = (0, 0, 0);
    for i in 0..4000 {
        let args: [u64; 6] = std::array::from_fn(|_| if d.below(2) == 0 { d.next() } else { d.below(50) as u64 });
        let mut about: About = [0; 16];
        (about[0], about[1], about[2], about[3]) = (ASKED as u32, PROCESSOR, behind as u32, (behind >> 32) as u32);
        for (i, a) in args.iter().enumerate() { (about[4 + i * 2], about[5 + i * 2]) = (*a as u32, (a >> 32) as u32); }
        let l = any(&mut d, &about);
        let (yes, answer) = linux(&l, args);
        let shown = || l.iter().map(|s| format!("{:x} {} {} {:x}", s.code, s.yes, s.no, s.k)).collect::<Vec<_>>().join("\n");
        assert_eq!(check(&l), yes, "list {i}:\n{}", shown());
        if !yes { refused += 1; continue; }
        taken += 1;
        match says(run(&l, &about)) {
            Say::Error(e) => assert_eq!(answer, Some(-(e as i64)), "list {i}:\n{}", shown()),
            // An answer made of any number.
            Say::Go => assert!(answer.is_some_and(|a| a > 0), "list {i}: {answer:?}\n{}", shown()),
            // One thread, and no handler for the signal.
            Say::EndThread | Say::EndProgram | Say::Signal(_) => { ended += 1; assert_eq!(answer, None, "list {i}:\n{}", shown()) }
        }
    }
    println!("{taken} taken, {refused} refused, {ended} ended the program");
    assert!(taken > 1500 && refused > 300 && ended > 20);
}
/// Any numbers at all: refused or run to an end, never a panic.
#[test]
fn nonsense_does_no_harm() {
    let mut d = Dice(0x0BAD_5EED_0000_0046);
    let mut taken = 0;
    for _ in 0..300_000 {
        let mut l: Vec<Step> = (0..d.below(12)).map(|_| step(if d.below(3) > 0 { d.pick(&CODES) } else { d.next() as u16 }, d.below(6) as u8, d.below(6) as u8, d.pick(&[0, 1, 3, 4, 15, 16, 31, 32, 60, 64, u32::MAX, 1 << 31, u32::MAX - 1]))).collect();
        if d.below(4) > 0 { l.push(step(6, 0, 0, d.next() as u32)); }
        let about: About = std::array::from_fn(|_| d.next() as u32);
        if check(&l) { taken += 1; }
        // Also one that `check` has refused: whatever got past it by a mistake must not take the kernel with it.
        run(&l, &about);
    }
    assert!(taken > 10_000, "{taken}");
    let mut long = vec![step(0x20, 0, 0, 0); MOST - 1];
    long.push(step(6, 0, 0, GO));
    assert!(check(&long) && run(&long, &[0; 16]) == GO);
    long.push(step(6, 0, 0, GO));
    assert!(!check(&long) && !check(&[]));
    // Whoever asks is told of an answer that AXIOM can give, and of no other.
    assert_eq!([0x8000_0000, 0, 0x3_0000, 0x5_0000, 0x7FC0_0000, 0x7FF0_0000, 0x7FFC_0000, GO, 1, 0x1234_0000].map(known), [true, true, true, true, false, false, true, true, false, false]);
}
#[test]
fn many_lists_over_each_other() {
    let one = |a: u32, older: Option<Rc<Lists>>| Lists::add(Box::new([step(6, 0, 0, a)]), older);
    let two = |a, b| one(b, Some(one(a, None))).answer(&[0; 16]);
    // The strictest counts, and of equals the newest.
    assert_eq!([two(0x5_000B, 0x5_0016), two(0x5_000B, 0x7FF0_0022), two(0x7FF0_0022, 0x5_000B), two(GO, 0x5_0005), two(0x5_0005, GO), two(0, 0x8000_0000), two(0x8000_0000, 0), two(0x3_0001, 0), two(0x1234_0000, 0x5_0005)],
        [0x5_0016, 0x5_000B, 0x5_000B, 0x5_0005, 0x5_0005, 0x8000_0000, 0x8000_0000, 0, 0x5_0005]);
    let mut l = None;
    let mut n = 0;
    while Lists::fits(1, l.as_ref()) { l = Some(one(GO, l)); n += 1; }
    assert_eq!((n, l.as_ref().unwrap().count), (3641, 3641));
    let all = l.unwrap();
    let places = all.places();
    let (side, new) = (one(GO, None), one(GO, Some(all.clone())));
    assert!(all.is_in(&places) && !side.is_in(&places) && !new.is_in(&places) && all.is_in(&new.places()));
    // Let go of on a stack as small as the kernel's, while somebody still has the older ones, and then all.
    std::thread::Builder::new().stack_size(64 << 10).spawn(move || { let mut many = None; for _ in 0..200_000 { many = Some(Lists::add(Box::new([]), many)); } let half = many.as_ref().unwrap().clone(); let more = Lists::add(Box::new([]), many); drop(more); assert_eq!(Rc::strong_count(&half), 1); drop(half); }).map(|t| t.join().unwrap()).unwrap();
    assert_eq!(Rc::strong_count(&all), 2);
}
