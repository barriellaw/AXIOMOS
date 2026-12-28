//! Random numbers: what is gathered, when it is enough, and what is made from it. It asks no clock and no device; `random.rs` in the
//! kernel does that and hands over what it got.
//!
//! There are two heaps. One is counted, and nobody gets to see anything made from it before it holds enough. Otherwise whoever sees many
//! early answers could guess what is on it bit by bit. The other is for those who can't wait.
use super::sum;
use chacha20::{ChaCha20, cipher::{KeyIvInit, StreamCipher}};
use zeroize::Zeroize;

/// Where something comes from, which says what it counts for.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Source {
    /** A device made for this: every bit counts. */ Device = 1,
    /** The processor's own numbers count half, and never suffice alone. */ Processor,
    /** When something happened: `moment` says what that counts. */ Moment,
    /** What another start may have too: the clock, the secret kept with the files. Counts nothing, and is for both heaps. */ Known,
    /** Only for those who can't wait. */ Early,
}
pub const ENOUGH: u32 = 256;
pub const PROCESSOR_MOST: u32 = 128;
/// How many moments count one bit. A guess, and a careful one: the time counter has steps of less than a nanosecond.
pub const MOMENTS: u32 = 16;
/// Two moments closer together than this are one: what a tick finds happened when the tick did.
pub const APART: u64 = 100_000;
/// From one key to the next that has something new in it.
pub const LASTS: u64 = 60_000_000_000;

pub struct Random { key: [u8; 32], counted: [u8; 32], early: [u8; 32], device: u32, processor: u32, moments: u32, per_bit: u32, since: Option<u64>, /** The processor's last number. */ last: u64, /** The last moment by the counter and by the clock, and how far it was from the one before. */ at: (u64, u64, u64) }

impl Random {
    pub const fn new() -> Random { Random { key: [0; 32], counted: [0; 32], early: [0; 32], device: 0, processor: 0, moments: 0, per_bit: MOMENTS, since: None, last: 0, at: (0, 0, 0) } }
    /// For tests: more moments for one bit, so that it takes longer. Never fewer.
    pub fn slower(&mut self, per_bit: u32) { self.per_bit = self.per_bit.max(per_bit); }
    /// Puts something on the heaps, however little it may be worth. Says how many bits it counted.
    pub fn mix(&mut self, from: Source, bytes: &[u8]) -> u32 {
        // Up to 22 bytes take one step of SHA-256, so this is quick enough for every tick.
        let on = |heap: &mut [u8; 32]| *heap = sum(&[heap, &[from as u8], bytes]);
        if from != Source::Early { on(&mut self.counted); }
        if matches!(from, Source::Known | Source::Early) { on(&mut self.early); }
        // The secret from the last start comes when there is a key already. It is there for a device that gives the same at every
        // start, so it can't wait for the next key.
        if from == Source::Known && self.ready() { self.key = sum(&[b"AXIOM known", &self.key, bytes]); }
        // Something broken may say yes and give the same byte or number again and again.
        if bytes.iter().all(|b| *b == bytes[0]) { return 0; }
        let bits = (bytes.len() as u32).saturating_mul(8);
        match from {
            Source::Device => { self.device = self.device.saturating_add(bits); bits }
            Source::Processor => {
                let n = bytes.iter().take(8).fold(0, |n, b| n << 8 | *b as u64);
                if core::mem::replace(&mut self.last, n) == n { return 0; }
                self.processor = self.processor.saturating_add(bits / 2);
                bits / 2
            }
            Source::Moment | Source::Known | Source::Early => 0,
        }
    }
    /// Asks the processor, four times for each heap, and says how many bits that counted. No number goes on both: whoever sees early
    /// numbers must learn nothing about what counts.
    pub fn processor(&mut self, mut ask: impl FnMut() -> Option<u64>) -> u32 {
        let mut bits = 0;
        for _ in 0..4 {
            if let Some(v) = ask() { bits += self.mix(Source::Processor, &v.to_le_bytes()); }
            if let Some(v) = ask() { self.mix(Source::Early, &v.to_le_bytes()); }
        }
        bits.min(PROCESSOR_MOST)
    }
    /// Something happened: `at` by a counter as fine as there is, `now` in nanoseconds.
    pub fn moment(&mut self, at: u64, now: u64) {
        self.mix(Source::Moment, &at.to_le_bytes());
        let (last, when, far) = self.at;
        if now.saturating_sub(when) < APART { return; }
        self.at = (at, now, at.wrapping_sub(last));
        // Ticks that come like clockwork hold nothing.
        if self.at.2 != far { self.moments = self.moments.saturating_add(1); }
    }
    /// How many bits were gathered since the last key with something new in it.
    pub fn bits(&self) -> u32 { self.device.saturating_add(self.processor.min(PROCESSOR_MOST)).saturating_add(self.moments / self.per_bit) }
    /// Whether there ever was enough.
    pub fn ready(&self) -> bool { self.since.is_some() }
    /// Looks whether there is enough by now. `now` is in nanoseconds and never goes back.
    pub fn look(&mut self, now: u64) -> bool {
        if self.bits() >= ENOUGH && self.since.is_none_or(|s| now.saturating_sub(s) >= LASTS) {
            self.key = sum(&[b"AXIOM key", &self.key, &self.counted, &self.early]);
            (self.device, self.processor, self.moments, self.since) = (0, 0, 0, Some(now));
        }
        self.ready()
    }
    /// Gives numbers, ready or not. Whoever makes a secret of them waits for `ready` first.
    pub fn fill(&mut self, now: u64, out: &mut [u8]) {
        // With the time in it, a computer that is continued twice from one saved state doesn't repeat itself.
        let mut key = if self.look(now) { sum(&[b"AXIOM use", &self.key, &now.to_le_bytes()]) } else { sum(&[b"AXIOM early", &self.key, &self.early, &now.to_le_bytes()]) };
        // The next key comes first and is never given to anyone, so that nobody can go back from it to these numbers.
        let mut from = ChaCha20::new((&key).into(), &[0; 12].into());
        // Whoever finds this one later could make the same numbers again.
        key.zeroize();
        self.key = [0; 32];
        from.apply_keystream(&mut self.key);
        out.fill(0);
        from.apply_keystream(out);
    }
    /// For the checks only: two that go on from one state give the same numbers.
    pub(crate) fn holds(&self, b: &[u8; 32]) -> bool { [&self.key, &self.counted, &self.early].contains(&b) }
    pub(crate) fn twin(&self) -> Random { Random { ..*self } }
}
impl Default for Random { fn default() -> Random { Random::new() } }
