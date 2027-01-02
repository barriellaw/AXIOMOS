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
    /// How many blocks of what size the program wants to wait here at most. Without that, as many as there is room for.
    shape: Option<(usize, usize)>,
    /// The program's bytes since the start, and how many of them it was last told about.
    came: u64, told: u64,
    /// Where the place was the last time, in the program's bytes and what was left of one, and when that was. Nothing as long as nobody asks for it.
    even: Option<(u64, u64, u64)>,
    /// Whether the last piece it gave was a whole one.
    whole: bool,
}
impl Voice {
    /// As such a device has always started: 8000 Hz, one channel, 8 bits.
    pub fn new() -> Voice { Voice { rate: 8000, channels: 1, wide: false, part: [0; 4], parts: 0, last: [0; 2], at: RATE as u64, ring: vec![[0; 2]; MOST], first: 0, len: 0, shape: None, came: 0, told: 0, even: None, whole: true } }
    /// These give back what it is from now on. What was written before stays as it was meant.
    pub fn set_rate(&mut self, r: u32) -> u32 { let r = r.clamp(4000, 192_000); if r != self.rate { (self.rate, self.parts) = (r, 0); } r }
    pub fn set_channels(&mut self, n: u8) -> u8 { let n = n.clamp(1, 2); if n != self.channels { (self.channels, self.parts) = (n, 0); } n }
    pub fn set_wide(&mut self, w: bool) { if w != self.wide { (self.wide, self.parts) = (w, 0); } }
    pub fn wide(&self) -> bool { self.wide }
    /// Forgets everything that wasn't played.
    pub fn reset(&mut self) { (self.came, self.told, self.even) = (0, 0, None); (self.parts, self.last, self.at, self.first, self.len) = (0, [0; 2], RATE as u64, 0, 0); }
    /// Frames for the card that wait here.
    pub fn waiting(&self) -> usize { self.len }

    fn size(&self) -> usize { self.channels as usize * if self.wide { 2 } else { 1 } }
    /// The program's bytes that make this many frames for the card.
    pub fn bytes(&self, frames: usize) -> usize { (frames as u64 * self.rate as u64 / RATE as u64) as usize * self.size() }
    /// `n` says how many blocks in its upper half and how large in its lower, as a power of two. A program that wants to be heard soon asks for few and small ones.
    pub fn set_shape(&mut self, n: u32) { self.shape = Some((((n >> 16) as usize).max(2), 1 << (n & 0xFFFF).clamp(4, 16))); }
    /// How many frames for the card may wait here. At least two pieces, or it would run dry between two looks.
    fn most(&self) -> usize { self.shape.map_or(MOST, |(n, size)| ((n * size / self.size()) as u64 * RATE as u64).div_ceil(self.rate as u64).clamp(PIECE as u64 * 2, MOST as u64) as usize) }
    fn left(&self) -> usize { self.most().saturating_sub(self.len) }
    /// How many bytes `write` takes now, exactly.
    pub fn room(&self) -> usize { ((self.left() as u64 * self.rate as u64 + self.at) / RATE as u64) as usize * self.size() - if self.full() { 0 } else { self.parts } }
    fn full(&self) -> bool { self.left() as u64 * self.rate as u64 + self.at < RATE as u64 }
    /// How many it takes when nothing waits.
    pub fn whole(&self) -> usize { (self.most() as u64 * self.rate as u64 / RATE as u64 + 1) as usize * self.size() }
    /// How many a program should write at once: so that several of these fit.
    pub fn block(&self) -> usize { let all = self.bytes(MOST); self.shape.map_or(1 << (all / 8).max(256).ilog2(), |(_, size)| size.min(1 << (all / 2).ilog2())) }
    pub fn blocks(&self) -> usize { (self.whole() / self.block()).min(self.shape.map_or(MOST, |s| s.0)) }
    /// The program's bytes that the card took.
    fn taken(&self) -> u64 { self.came - (self.delay() + self.parts).min(self.came as usize) as u64 }
    /// The same, but it goes on evenly, though the card takes whole pieces and sometimes two at once: with the clock, and drawn to the middle of what it may be. In whole bytes, and what is left of one in parts of `SECOND`.
    fn evenly(&self, now: u64) -> (u64, u64) {
        const SECOND: u64 = 1_000_000_000;
        let (taken, a_second) = (self.taken(), self.rate as u64 * self.size() as u64);
        // Nobody who asks for the first time, or not for a second, has anything that it could go on from.
        let Some((at, part, then)) = self.even.filter(|e| now.saturating_sub(e.2) < SECOND) else { return (taken, 0) };
        // At most 20 ms, and only with what the program has beyond 20 ms: with less it would hear of room too late.
        let most = a_second / 50;
        let behind = most.min(self.round().saturating_sub(most));
        let past = now.saturating_sub(then);
        // Half of what is missing in each second, so that a single piece hardly moves it.
        let off = taken as i64 - behind as i64 / 2 - at as i64;
        let most = a_second as i64 / 2;
        let ran = (a_second as i64 + (off / 2).clamp(-most, most)) as u64 * past + part;
        let to = at + ran / SECOND;
        if to >= taken { (taken, 0) } else if to < taken.saturating_sub(behind) { (taken - behind, 0) } else { (to, ran % SECOND) }
    }
    /// How many of the program's bytes the place goes round in.
    fn round(&self) -> u64 { self.shape.filter(|s| s.0 < 0x7FFF).map_or((self.block() * self.blocks()) as u64, |(n, size)| (n * size) as u64) }
    /// The place in whole frames, as a program is told it.
    fn framed(&self, at: u64) -> u64 { at / self.size() as u64 * self.size() as u64 }
    /// Whether a program that waits for room should go on. One that goes by the place has to find some there too, counted as it counts.
    pub fn ready(&self, now: u64) -> bool {
        let block = self.block();
        self.room() >= block && (self.even.is_none() || self.came - self.framed(self.evenly(now).0) + block as u64 <= self.round())
    }
    /// How far the card has got: the bytes it took, the whole blocks of them since the last time this was asked, and where that is in the blocks, one behind the other and round again.
    pub fn place(&mut self, now: u64) -> [usize; 3] {
        let size = self.block() as u64;
        let round = self.round();
        // What waits is rounded, so this could go back by a frame, and a block would count twice.
        let before = self.told;
        let (at, part) = self.evenly(now);
        self.even = Some((at, part, now));
        let mut took = self.framed(at).max(before);
        // The card can take everything at once. Exactly once round looks as if nothing had moved, and ALSA would wait for ever: the last block is told the next time.
        if took > before && (took - before) % round == 0 { took -= size; }
        self.told = took;
        [took as usize & 0x7FFF_FFFF, (took / size).saturating_sub(before / size) as usize, (took % round) as usize]
    }
    pub fn delay(&self) -> usize { self.bytes(self.len) }

    /// Takes as much as there is room for, and says how much.
    pub fn write(&mut self, b: &[u8]) -> usize {
        let b = &b[..b.len().min(self.room())];
        self.came += b.len() as u64;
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
    /// Whether it is worth waiting for the rest of its next piece. That costs all others a part of what they have ahead, so not for one that never has a whole piece.
    pub fn short(&self) -> bool { self.whole && (1..PIECE).contains(&self.len) }
    /// Adds what comes next to `sum`, and takes it out of here.
    pub fn add(&mut self, sum: &mut [[i32; 2]; PIECE]) {
        let n = self.len.min(PIECE);
        self.whole = n == PIECE;
        for (i, s) in sum[..n].iter_mut().enumerate() { let f = self.ring[(self.first + i) % MOST]; s[0] += f[0] as i32; s[1] += f[1] as i32; }
        (self.first, self.len) = ((self.first + n) % MOST, self.len - n);
    }
}
/// A sum as the card can have it.
pub fn held(s: i32) -> i16 { s.clamp(i16::MIN as i32, i16::MAX as i32) as i16 }
