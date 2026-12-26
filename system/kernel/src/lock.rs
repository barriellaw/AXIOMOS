//! The locks programs put on files: on a whole file, and on ranges of its bytes. They stop nobody from reading or writing;
//! programs ask. It uses nothing else of the kernel, so that `tests/locks.rs` can include it.
use alloc::vec::Vec;

/// A range belongs to a program, or to an open file: that one is named by its address, and lets go before it is gone.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Owner { Proc(i32), Open(usize) }
/// `to` is the last byte in it; `i64::MAX` is the file's end, wherever that moves.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Range { pub owner: Owner, pub write: bool, pub from: i64, pub to: i64 }
impl Range { fn meets(&self, o: &Range) -> bool { self.from <= o.to && o.from <= self.to } }

/// The locks on one file. The two kinds don't see each other. An owner's ranges never overlap, and two of a kind never touch.
#[derive(Default)]
pub struct Locks { whole: Vec<(usize, bool)>, ranges: Vec<Range> }
impl Locks {
    /// Locks the whole file for an open one, alone or shared. Being refused loses what it had: two that share and both want
    /// it alone would otherwise wait for each other forever.
    pub fn whole(&mut self, open: usize, alone: bool) -> bool {
        if self.whole.contains(&(open, alone)) { return true; }
        self.unlock(open);
        if self.whole.iter().any(|w| alone || w.1) { return false; }
        self.whole.push((open, alone));
        true
    }
    pub fn unlock(&mut self, open: usize) { self.whole.retain(|w| w.0 != open); }
    /// The first range of someone else that is in the way.
    pub fn blocker(&self, want: &Range) -> Option<Range> {
        self.ranges.iter().filter(|r| r.owner != want.owner && (r.write || want.write) && r.meets(want)).min_by_key(|r| r.from).copied()
    }
    /// Takes a range, or lets go of it, without asking who is in the way. Error 37, and nothing done, when the owner would
    /// get more ranges by it and have more than `most`, or when there is no `room` for the bytes that a longer list takes:
    /// everyone's ranges are in it, so it can be far longer than `most`.
    pub fn set(&mut self, mut want: Range, on: bool, most: usize, room: impl Fn(usize) -> bool) -> Result<(), i32> {
        let asked = want;
        let same = |r: &Range| on && r.write == asked.write && r.from <= asked.to.saturating_add(1) && asked.from <= r.to.saturating_add(1);
        let (mut had, mut gone, mut left) = (0, 0, Vec::new());
        for r in self.ranges.iter().filter(|r| r.owner == asked.owner) {
            had += 1;
            if same(r) { (want.from, want.to) = (want.from.min(r.from), want.to.max(r.to)); gone += 1; }
            else if r.meets(&asked) {
                gone += 1;
                if r.from < asked.from { left.push(Range { to: asked.from - 1, ..*r }); }
                if r.to > asked.to { left.push(Range { from: asked.to + 1, ..*r }); }
            }
        }
        if on { left.push(want); }
        let now = had - gone + left.len();
        if now > had && (now > most || !room(2 * (self.ranges.len() + 3) * size_of::<Range>())) { return Err(37); }
        self.ranges.retain(|r| r.owner != asked.owner || !same(r) && !r.meets(&asked));
        self.ranges.append(&mut left);
        Ok(())
    }
    pub fn held(&self, owner: Owner) -> usize { self.ranges.iter().filter(|r| r.owner == owner).count() }
    /// Everything an owner has, of both kinds.
    pub fn release(&mut self, owner: Owner) {
        self.ranges.retain(|r| r.owner != owner);
        if let Owner::Open(o) = owner { self.unlock(o); }
    }
    pub fn is_empty(&self) -> bool { self.whole.is_empty() && self.ranges.is_empty() }
}

/// The first and last byte a program means, counted from `base`. A length of 0 is to the end, and one below 0 is what comes before.
pub fn place(base: i64, start: i64, len: i64) -> Result<(i64, i64), i32> {
    let from = base.checked_add(start).ok_or(75)?;
    if from < 0 { return Err(22); }
    match len {
        0 => Ok((from, i64::MAX)),
        1.. => Ok((from, from.checked_add(len - 1).ok_or(75)?)),
        _ => Ok((from.checked_add(len).filter(|f| *f >= 0).ok_or(22)?, from - 1)),
    }
}
/// Whether `me` would wait for itself by waiting for `first`. `next` says for whom a program waits. It gives up after 64 of them.
pub fn circle(me: i32, first: i32, next: impl Fn(i32) -> Option<i32>) -> bool {
    core::iter::successors(Some(first), |p| next(*p)).take(64).any(|p| p == me)
}
