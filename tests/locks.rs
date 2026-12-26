//! Takes and lets go of file locks the way programs do. No virtual computer is needed: the kernel and this test use the
//! same file.
extern crate alloc;
#[path = "../system/kernel/src/lock.rs"]
#[allow(dead_code)]
mod lock;
use lock::*;

struct Dice(u64);
impl Dice { fn below(&mut self, n: usize) -> usize { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 >> 11) as usize % n } }
const MAX: i64 = i64::MAX;
const WHO: [Owner; 3] = [Owner::Proc(1), Owner::Proc(2), Owner::Open(1)];
fn range(owner: Owner, write: bool, from: i64, to: i64) -> Range { Range { owner, write, from, to } }

/// Byte by byte: how each owner has it. The last byte stands for everything after it, too.
type Model = [[Option<bool>; 64]; 3];
fn runs(m: &Model, who: usize) -> Vec<Range> {
    let mut v: Vec<Range> = vec![];
    for (i, b) in m[who].iter().enumerate() {
        let to = if i == 63 { MAX } else { i as i64 };
        let Some(w) = *b else { continue };
        match v.last_mut() { Some(r) if r.write == w && i > 0 && r.to == i as i64 - 1 => r.to = to, _ => v.push(range(WHO[who], w, i as i64, to)) }
    }
    v
}

#[test]
fn ranges_agree_with_a_simple_model() {
    let (mut d, mut l, mut m) = (Dice(5), Locks::default(), [[None; 64]; 3]);
    let mut refused = 0;
    for round in 0..20_000 {
        let (who, write, on, from) = (d.below(3), d.below(2) == 0, d.below(3) > 0, d.below(64));
        let last = (from + [0, 3, 20][d.below(3)]).min(63);
        let want = range(WHO[who], write, from as i64, if last == 63 { MAX } else { last as i64 });
        let first = (0..3).filter(|w| *w != who).flat_map(|w| runs(&m, w)).filter(|r| r.from <= want.to && want.from <= r.to && (write || r.write)).map(|r| r.from).min();
        let got = l.blocker(&want);
        assert_eq!(got.map(|r| r.from), first, "round {round}: {want:?}");
        if let Some(g) = got { assert!((0..3).any(|w| w != who && runs(&m, w).contains(&g)), "round {round}: {g:?}"); }
        if on && got.is_some() { refused += 1; continue; }
        assert_eq!(l.set(want, on, 1000, |_| true), Ok(()));
        m[who][from..=last].fill(on.then_some(write));
        for w in 0..3 { assert_eq!(l.held(WHO[w]), runs(&m, w).len(), "round {round}"); }
        if d.below(500) == 0 { l.release(WHO[who]); m[who] = [None; 64]; }
        assert_eq!(l.is_empty(), m.iter().flatten().all(|b| b.is_none()));
    }
    assert!((1000..19_000).contains(&refused), "{refused}");
}

#[test]
fn places_are_worked_out() {
    for (base, start, len, want) in [(0, 10, 0, Ok((10, MAX))), (5, 10, 1, Ok((15, 15))), (0, 10, -4, Ok((6, 9))), (10, -10, 3, Ok((0, 2))), (0, MAX, 1, Ok((MAX, MAX))),
        (0, 3, -4, Err(22)), (0, 0, -1, Err(22)), (0, -1, 5, Err(22)), (0, i64::MIN, i64::MIN, Err(22)), (0, 10, i64::MIN, Err(22)), (MAX, 1, 1, Err(75)), (0, MAX, 2, Err(75)), (0, 1, MAX, Ok((1, MAX)))] {
        assert_eq!(place(base, start, len), want, "{base} {start} {len}");
    }
}

#[test]
fn whole_locks() {
    let mut l = Locks::default();
    assert!(l.whole(1, false) && l.whole(2, false) && !l.whole(3, true));
    // Two that share and both want it alone: the first to ask loses what it had, so the other gets it.
    assert!(!l.whole(1, true) && l.whole(2, true) && !l.whole(1, false));
    assert!(l.whole(2, false) && l.whole(1, false));
    // The other kind of lock is another matter.
    assert_eq!(l.blocker(&range(Owner::Open(9), true, 0, MAX)), None);
    l.unlock(1);
    assert!(l.whole(2, true) && !l.is_empty());
    l.release(Owner::Open(2));
    assert!(l.is_empty());
}

#[test]
fn too_many() {
    let mut l = Locks::default();
    let me = Owner::Proc(1);
    for i in 0..10_000 { assert_eq!(l.set(range(me, true, i * 2, i * 2), true, 10_000, |_| true), Ok(())); }
    assert_eq!(l.set(range(me, true, 50_000, 50_000), true, 10_000, |_| true), Err(37));
    assert_eq!(l.held(me), 10_000);
    // What makes no more of them is fine: joining two, changing one, and letting go of all.
    assert_eq!((l.set(range(me, true, 1, 1), true, 10_000, |_| true), l.held(me)), (Ok(()), 9_999));
    assert_eq!((l.set(range(me, false, 10, 10), true, 10_000, |_| true), l.held(me)), (Ok(()), 9_999));
    assert_eq!((l.set(range(me, true, 0, MAX), false, 10_000, |_| true), l.held(me)), (Ok(()), 0));
    // A hole in the middle makes one more.
    assert_eq!((l.set(range(me, true, 0, 9), true, 1, |_| true), l.set(range(me, true, 5, 5), false, 1, |_| true), l.held(me)), (Ok(()), Err(37), 1));
}

#[test]
fn growing_asks_for_what_it_takes() {
    // Many owners share one list, so its size has nothing to do with how much one of them may have.
    let (mut l, asked) = (Locks::default(), std::cell::Cell::new(0));
    for i in 0..5000 { l.set(range(Owner::Open(i), false, 0, 9), true, 1, |n| { asked.set(n); true }).unwrap(); }
    assert!(asked.get() >= 2 * 4999 * size_of::<Range>(), "{}", asked.get());
    // Refused, it is as before. What doesn't make it longer isn't asked about.
    let one = Owner::Open(0);
    assert_eq!((l.set(range(one, false, 20, 29), true, 9, |_| false), l.set(range(one, false, 5, 5), false, 9, |_| false), l.held(one)), (Err(37), Err(37), 1));
    assert_eq!((l.set(range(one, true, 0, 9), true, 9, |_| false), l.set(range(one, true, 0, 9), false, 9, |_| false), l.held(one)), (Ok(()), Ok(()), 0));
}

#[test]
fn circles() {
    let waits = |list: &'static [(i32, i32)]| move |p: i32| list.iter().find(|w| w.0 == p).map(|w| w.1);
    assert!(circle(1, 2, waits(&[(2, 1)])) && circle(1, 2, waits(&[(2, 3), (3, 1)])));
    assert!(!circle(1, 2, waits(&[])) && !circle(1, 2, waits(&[(2, 3)])));
    assert!(!circle(1, 2, waits(&[(2, 3), (3, 2)]))); // others in a circle: not this one's trouble, and it has to end
    assert!(!circle(0, 1, |p| (p < 100).then_some(p + 1)));
}
