//! The filters that a program puts over its own calls (`seccomp`, 46): checks a list, keeps it, and runs all of them for one call. Imports nothing
//! from the kernel and makes no calls: `tests/filter.rs` runs the same file beside this computer's Linux. Nothing here may panic or loop because a
//! list says so: jumps lead forwards only, so no list takes more steps than it is long.
use alloc::{boxed::Box, rc::Rc, vec};

/// One instruction, as a program writes it down: what to do, how far to jump when it is so and when it isn't, and a number.
#[derive(Clone, Copy)]
#[repr(C)]
pub struct Step { pub code: u16, pub yes: u8, pub no: u8, pub k: u32 }
/// The longest list, and what all lists over a program may come to: that many steps are taken before each of its calls, and nobody else has a turn meanwhile.
pub const MOST: usize = 4096;
const TOGETHER: usize = 32768;
/// What a list is told about a call: its number, the kind of processor, the address behind it and its six arguments, low halves first.
pub type About = [u32; 16];
pub const PROCESSOR: u32 = 0xC000_003E;
/// The same for `int 0x80`, whoever uses it: its numbers mean other calls.
pub const OLDER: u32 = 0x4000_0003;

const PROGRAM: u32 = 0x8000_0000;
const LOG: u32 = 0x7FFC_0000;
const GO: u32 = 0x7FFF_0000;
/// What becomes of a call.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Say { Go, /** It isn't made, and this is its answer. */ Error(i32), /** Signal 31 with this number, and what the handler leaves is the answer. */ Signal(u16), EndThread, EndProgram }
pub fn says(answer: u32) -> Say {
    let low = answer as u16;
    match answer & 0xFFFF_0000 {
        GO | LOG => Say::Go,
        0x5_0000 => Say::Error(low.min(4095) as i32),
        0x3_0000 => Say::Signal(low),
        // Another program would be asked. There is none.
        0x7FF0_0000 | 0x7FC0_0000 => Say::Error(38),
        0 => Say::EndThread,
        _ => Say::EndProgram,
    }
}
/// Whether AXIOM does what this answer says.
pub fn known(answer: u32) -> bool { matches!(answer, PROGRAM | 0 | 0x3_0000 | 0x5_0000 | LOG | GO) }

/// Whether a list can be run at all. As Linux decides it, to the last code.
pub fn check(list: &[Step]) -> bool {
    let n = list.len();
    if n == 0 || n > MOST || !matches!(list[n - 1].code, 0x06 | 0x16) { return false; }
    // The cells that have been written on every way that leads here, one bit for each.
    let mut on_the_way = vec![0xFFFFu16; n];
    let mut written = 0u16;
    for (at, s) in list.iter().enumerate() {
        let left = n - at - 1;
        written &= on_the_way[at];
        let mut jump = |by: usize, written: u16| by < left && { on_the_way[at + 1 + by] &= written; true };
        let fine = match s.code {
            0x20 => s.k < 64 && s.k % 4 == 0,
            0x00 | 0x01 | 0x04 | 0x06 | 0x07 | 0x0C | 0x14 | 0x16 | 0x1C | 0x24 | 0x2C | 0x3C | 0x44 | 0x4C | 0x54 | 0x5C | 0x6C | 0x7C | 0x80 | 0x81 | 0x84 | 0x87 | 0xA4 | 0xAC => true,
            0x34 => s.k != 0,
            0x64 | 0x74 => s.k < 32,
            0x02 | 0x03 => s.k < 16 && { written |= 1 << s.k; true },
            0x60 | 0x61 => s.k < 16 && written & 1 << s.k != 0,
            0x05 => { let r = jump(s.k as usize, written); written = 0xFFFF; r }
            0x15 | 0x1D | 0x25 | 0x2D | 0x35 | 0x3D | 0x45 | 0x4D => { let r = jump(s.yes as usize, written) && jump(s.no as usize, written); written = 0xFFFF; r }
            _ => false,
        };
        if !fine { return false; }
    }
    true
}
/// What a list that `check` has taken answers about a call.
pub fn run(list: &[Step], about: &About) -> u32 {
    let (mut a, mut x, mut cells, mut at) = (0u32, 0u32, [0u32; 16], 0usize);
    while let Some(s) = list.get(at) {
        at += 1;
        let v = if s.code & 8 != 0 { x } else { s.k };
        let mut jump = |is: bool| at += if is { s.yes } else { s.no } as usize;
        match s.code {
            0x20 => a = about[s.k as usize / 4 % 16],
            0x00 => a = s.k,
            0x01 => x = s.k,
            0x80 => a = 64,
            0x81 => x = 64,
            0x60 => a = cells[s.k as usize % 16],
            0x61 => x = cells[s.k as usize % 16],
            0x02 => cells[s.k as usize % 16] = a,
            0x03 => cells[s.k as usize % 16] = x,
            0x07 => x = a,
            0x87 => a = x,
            0x04 | 0x0C => a = a.wrapping_add(v),
            0x14 | 0x1C => a = a.wrapping_sub(v),
            0x24 | 0x2C => a = a.wrapping_mul(v),
            // By 0: the thread ends.
            0x34 | 0x3C => match a.checked_div(v) { Some(r) => a = r, None => return 0 },
            0x44 | 0x4C => a |= v,
            0x54 | 0x5C => a &= v,
            0x64 | 0x6C => a = a.wrapping_shl(v),
            0x74 | 0x7C => a = a.wrapping_shr(v),
            0xA4 | 0xAC => a ^= v,
            0x84 => a = a.wrapping_neg(),
            0x05 => at = at.saturating_add(s.k as usize),
            0x15 | 0x1D => jump(a == v),
            0x25 | 0x2D => jump(a > v),
            0x35 | 0x3D => jump(a >= v),
            0x45 | 0x4D => jump(a & v != 0),
            0x06 => return s.k,
            0x16 => return a,
            _ => return PROGRAM,
        }
    }
    PROGRAM
}

/// A list, and those that were there before it. A thread has the newest; its children and other threads share it.
pub struct Lists { steps: Box<[Step]>, older: Option<Rc<Lists>>, /** All of them together, each with 8 more. */ cost: usize, pub count: usize }
impl Lists {
    /// Whether there is room for one of this length over these.
    pub fn fits(len: usize, older: Option<&Rc<Lists>>) -> bool { len + older.map_or(0, |o| o.cost) <= TOGETHER }
    /// `steps` have been checked, and there is room.
    pub fn add(steps: Box<[Step]>, older: Option<Rc<Lists>>) -> Rc<Lists> {
        let (cost, count) = older.as_ref().map_or((0, 0), |o| (o.cost, o.count));
        Rc::new(Lists { cost: cost + steps.len() + 8, count: count + 1, steps, older })
    }
    fn all(&self) -> impl Iterator<Item = &Lists> { core::iter::successors(Some(self), |l| l.older.as_deref()) }
    /// The strictest answer. Of equals the newest list's counts.
    pub fn answer(&self, about: &About) -> u32 {
        let mut least = GO;
        for (i, l) in self.all().enumerate() { let r = run(&l.steps, about); if i == 0 || ((r & 0xFFFF_0000) as i32) < (least & 0xFFFF_0000) as i32 { least = r; } }
        least
    }
    /// Where each of them lies, the oldest first: `has` asks that of many threads.
    pub fn places(&self) -> Box<[*const Lists]> { let mut v = vec![core::ptr::null(); self.count].into_boxed_slice(); for (p, l) in v.iter_mut().rev().zip(self.all()) { *p = l; } v }
    /// Whether these are among the lists with those `places`.
    pub fn is_in(self: &Rc<Self>, places: &[*const Lists]) -> bool { places.get(self.count - 1) == Some(&Rc::as_ptr(self)) }
}
/// Thousands can hang on each other, and the kernel's stack is small: one after the other, never one within the other.
impl Drop for Lists {
    fn drop(&mut self) { let mut next = self.older.take(); while let Some(mut l) = next.and_then(Rc::into_inner) { next = l.older.take(); } }
}
