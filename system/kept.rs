//! The memory for messages that outlive a restart: its layout, and what has to be right before any of it is believed. Compiled
//! into the loader and the kernel, and imports nothing from either, so that `tests/kept.rs` can hand it damaged memory.
//! Whatever started last on this computer may have written there.

pub const LEN: usize = 65536;
pub const RING: usize = LEN - 32;
/// Another number for another layout: a newer AXIOM must not believe what an older one left.
pub const MARK: u64 = u64::from_le_bytes(*b"AXIOMK01");
/// The kind of memory, as the firmware's map calls it. Kinds from 0x80000000 on are for loaders to choose, and the kernel hands none of them out.
pub const KIND: u32 = 0x8000_4158;
/// Where it is, or else is: always the same places, because the next start looks there too.
pub const PLACES: [u64; 2] = [0x200_0000, 0x800_0000];
/// More bytes than a computer logs in its life.
const MOST: u64 = 1 << 40;

pub const STARTING: u32 = 1;
pub const DESKTOP: u32 = 2;
pub const ON_PURPOSE: u32 = 3;
pub const CRASHED: u32 = 4;

#[repr(C)]
pub struct Kept {
    pub mark: u64,
    /// How far this start came.
    pub state: u32,
    /// Starts in a row that failed, this one included until the desktop has been up for a minute. 3 stands for more, too.
    pub early: u32,
    /// Bytes ever written into the ring.
    pub end: u64,
    /// The sum of the ring's bytes.
    pub sum: u32,
    /// How the start ended whose text this is, until a kernel has taken that over. 0: there is none.
    pub last: u32,
    pub ring: [u8; RING],
}

impl Kept {
    pub fn sound(&self) -> bool {
        self.mark == MARK && matches!(self.state, STARTING..=CRASHED) && self.last <= CRASHED && self.early <= 3 && self.end <= MOST
            && self.ring.iter().fold(0u32, |s, b| s.wrapping_add(*b as u32)) == self.sum
    }
    /// The loader's part: a start begins. Gives how many starts in a row failed before it. Nothing sound there: changes nothing, and the loader
    /// begins anew with `format`, so that this start counts.
    /// If the start before never got as far as its kernel, the text is still that of the one before it, and so is `last`.
    pub fn starting(&mut self) -> Option<u32> {
        if !self.sound() { return None; }
        let failed = self.early;
        if self.last == 0 { self.last = self.state; }
        (self.state, self.early) = (STARTING, (failed + 1).min(3));
        Some(failed)
    }
    /// Begins anew. In place and field by field: the whole of it wouldn't fit on the stack the kernel starts with.
    pub fn format(&mut self) {
        self.mark = 0;
        (self.state, self.early) = (STARTING, 1);
        self.empty();
        self.mark = MARK;
    }
    /// The kernel's part, once it has a copy of the text and of `last`.
    pub fn empty(&mut self) {
        self.ring.fill(0);
        (self.end, self.sum, self.last) = (0, 0, 0);
    }
    pub fn add(&mut self, b: u8) {
        let old = &mut self.ring[(self.end % RING as u64) as usize];
        self.sum = self.sum.wrapping_sub(*old as u32).wrapping_add(b as u32);
        *old = b;
        self.end += 1;
    }
    /// What the ring holds, oldest first, and how long it is. Only plain letters and new lines come out: this ends up in a terminal.
    pub fn text(&self, out: &mut [u8; RING]) -> usize {
        let n = self.end.min(RING as u64) as usize;
        let from = self.end - n as u64;
        for (i, b) in out[..n].iter_mut().enumerate() {
            let c = self.ring[((from + i as u64) % RING as u64) as usize];
            *b = if matches!(c, b'\n' | b' '..=b'~') { c } else { b'?' };
        }
        // Of the oldest line in a full ring only the end is left.
        let cut = if from == 0 { 0 } else { out[..n].iter().position(|b| *b == b'\n').map_or(0, |at| at + 1) };
        if cut == n { return n; }
        out.copy_within(cut..n, 0);
        n - cut
    }
}
