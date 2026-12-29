//! Sound as numbers: what a program writes becomes what the card plays, and many voices become one. Nothing here knows the
//! kernel, so that `tests/sound.rs` can try it. Whole numbers only: the kernel may not use the others.
use alloc::{vec, vec::Vec};

/// What the card plays: this many frames in a second, each with a left and a right sample.
pub const RATE: u32 = 48000;
/// How many of them it is given at once: 10 ms.
pub const PIECE: usize = 480;
/// How many can wait in one voice: half a second.
pub const MOST: usize = RATE as usize / 2;
pub type Frame = [i16; 2];

/// One program's sound. It is converted when it is written, so that playing it is the same little work whatever it was.
pub struct Voice {
    rate: u32, channels: u8, wide: bool,
    /// The start of a frame whose end wasn't written yet.
    part: [u8; 4], parts: usize,
    /// The frame before the next one, and how far after it the card's next frame lies: 48000 is as far as the next one.
    last: Frame, at: u64,
    ring: Vec<Frame>, first: usize, len: usize,
}
impl Voice {
    /// As such a device has always started: 8000 Hz, one channel, 8 bits.
    pub fn new() -> Voice { Voice { rate: 8000, channels: 1, wide: false, part: [0; 4], parts: 0, last: [0; 2], at: RATE as u64, ring: vec![[0; 2]; MOST], first: 0, len: 0 } }
    /// These give back what it is from now on. What was written before stays as it was meant.
    pub fn set_rate(&mut self, r: u32) -> u32 { let r = r.clamp(4000, 192_000); if r != self.rate { (self.rate, self.parts) = (r, 0); } r }
    pub fn set_channels(&mut self, n: u8) -> u8 { let n = n.clamp(1, 2); if n != self.channels { (self.channels, self.parts) = (n, 0); } n }
    pub fn set_wide(&mut self, w: bool) { if w != self.wide { (self.wide, self.parts) = (w, 0); } }
    pub fn wide(&self) -> bool { self.wide }
    /// Forgets everything that wasn't played.
    pub fn reset(&mut self) { (self.parts, self.last, self.at, self.first, self.len) = (0, [0; 2], RATE as u64, 0, 0); }
    /// Frames for the card that wait here.
    pub fn waiting(&self) -> usize { self.len }

    fn size(&self) -> usize { self.channels as usize * if self.wide { 2 } else { 1 } }
    /// The program's bytes that make this many frames for the card.
    pub fn bytes(&self, frames: usize) -> usize { (frames as u64 * self.rate as u64 / RATE as u64) as usize * self.size() }
    /// How many bytes `write` takes now, exactly.
    pub fn room(&self) -> usize { (((MOST - self.len) as u64 * self.rate as u64 + self.at) / RATE as u64) as usize * self.size() - if self.full() { 0 } else { self.parts } }
    fn full(&self) -> bool { (MOST - self.len) as u64 * self.rate as u64 + self.at < RATE as u64 }
    /// How many it takes when nothing waits.
    pub fn whole(&self) -> usize { (MOST as u64 * self.rate as u64 / RATE as u64 + 1) as usize * self.size() }
    /// How many a program should write at once: so that several of these fit.
    pub fn block(&self) -> usize { (1 << (self.bytes(MOST) / 8).max(256).ilog2()) as usize }
    pub fn delay(&self) -> usize { self.bytes(self.len) }

    /// Takes as much as there is room for, and says how much.
    pub fn write(&mut self, b: &[u8]) -> usize {
        let b = &b[..b.len().min(self.room())];
        for &x in b {
            self.part[self.parts] = x;
            self.parts += 1;
            if self.parts == self.size() { self.parts = 0; self.frame(); }
        }
        b.len()
    }
    fn frame(&mut self) {
        let p = self.part;
        let one = |i: usize| if self.wide { i16::from_le_bytes([p[2 * i], p[2 * i + 1]]) } else { (p[i] as i16 - 128) << 8 };
        let new = [one(0), one(self.channels as usize - 1)];
        while self.at < RATE as u64 {
            // `room` counted them before.
            if self.len == MOST { break; }
            let between = |i: usize| (self.last[i] as i64 + (new[i] as i64 - self.last[i] as i64) * self.at as i64 / RATE as i64) as i16;
            let f = [between(0), between(1)];
            let end = (self.first + self.len) % MOST;
            self.ring[end] = f;
            self.len += 1;
            self.at += self.rate as u64;
        }
        self.at = self.at.saturating_sub(RATE as u64);
        self.last = new;
    }
    /// Adds what comes next to `sum`, and takes it out of here.
    pub fn add(&mut self, sum: &mut [[i32; 2]; PIECE]) {
        let n = self.len.min(PIECE);
        for (i, s) in sum[..n].iter_mut().enumerate() { let f = self.ring[(self.first + i) % MOST]; s[0] += f[0] as i32; s[1] += f[1] as i32; }
        (self.first, self.len) = ((self.first + n) % MOST, self.len - n);
    }
}
/// A sum as the card can have it.
pub fn held(s: i32) -> i16 { s.clamp(i16::MIN as i32, i16::MAX as i32) as i16 }
