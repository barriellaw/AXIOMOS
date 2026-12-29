//! Sound: the driver for the virtio sound card, and what plays through it. `mix.rs` does the counting.
//!
//! The card gives back a piece when it has played it, and gets the next one then. Without a card the clock says when a piece
//! would have been played, so that programs take equally long.
use alloc::{rc::Rc, vec, vec::Vec};
use core::cell::RefCell;
use crate::{arch::{self, Global}, log, mem, pci, ps2, virtio};

mod mix;
use mix::{PIECE, RATE};

/// How many pieces the card has at most. Each is 10 ms that a sound comes later; too few, and it breaks off when something here takes long.
const AHEAD: usize = 6;
const BYTES: usize = PIECE * 4;
const TEN_MS: u64 = 10_000_000;
/// A card that plays gives a piece back every 10 ms. One that has given none for so long never will.
const GONE: u64 = 500_000_000;
/// Where the parts of a piece are in its page: the stream's number, the samples, and the card's answer.
const SAMPLES: usize = 16;
const ANSWER: usize = SAMPLES + BYTES;

/// `at` has the page of every piece that the card has, by the request's number.
struct Card { dev: virtio::Device, asks: virtio::Queue, plays: virtio::Queue, page: u64, at: Vec<u64>, free: Vec<u64>, stream: u32, started: bool, /** When it gave something back, or got something after it had nothing. */ heard: u64 }
struct Sound { card: Option<Card>, voices: Vec<Rc<Voice>>, sum: [[i32; 2]; PIECE], /** Without a card: until when everything is played. */ until: u64,
    /** Whether something still waited when the card was last given all it may have, */ more: bool, /** and how often it ran out all the same. */ dry: u64, looked: u64, longest: u64, pieces: u64 }
pub struct Voice { v: RefCell<mix::Voice> }
static SOUND: Global<Sound> = Global::new(Sound { card: None, voices: Vec::new(), sum: [[0; 2]; PIECE], until: 0, more: false, dry: 0, looked: 0, longest: 0, pieces: 0 });

pub fn init() {
    let card = pci::all().iter().filter(|d| d.vendor == 0x1AF4 && d.device == 0x1059).find_map(start);
    if card.is_none() { log!("[axiom] no sound card"); }
    SOUND.get().card = card;
}
fn start(d: &pci::Device) -> Option<Card> {
    let dev = virtio::Device::open(d, 0)?;
    let no = |dev: &virtio::Device, why: &str| { log!("[axiom] the sound card at {:02x}:{:02x}.{} can't be used: {why}", d.bus, d.dev, d.func); dev.stop(); None };
    let streams = dev.config(4).min(64);
    let (Some(asks), Some(plays)) = (dev.queue(0), dev.queue(2)) else { return no(&dev, "it has no queues") };
    if plays.size() < 3 * AHEAD { return no(&dev, "its queue is too short"); }
    let (Some(page), Some(free)) = (mem::alloc_frame(), (0..AHEAD).map(|_| mem::alloc_frame()).collect::<Option<Vec<u64>>>()) else { return no(&dev, "there isn't enough memory") };
    let mut c = Card { asks, at: vec![0; plays.size()], plays, page, free, stream: 0, started: false, heard: 0, dev };
    c.dev.start();
    // What each stream can do is 32 bytes long.
    let fits = |b: &[u8]| {
        let (formats, rates) = (u64::from_le_bytes(b[8..16].try_into().unwrap()), u64::from_le_bytes(b[16..24].try_into().unwrap()));
        b[24] == 0 && formats >> 5 & 1 != 0 && rates >> 7 & 1 != 0 && b[25] <= 2 && b[26] >= 2
    };
    let mut answer = [0; 36];
    let Some(stream) = (0..streams).find(|n| c.ask(&[0x100, *n, 1, 32], &mut answer) && fits(&answer[4..])) else { return no(&c.dev, "it has no stream that AXIOM can play on") };
    c.stream = stream;
    // Two channels, format 5 (signed 16 bits), rate 7 (48000).
    if !c.ask(&[0x101, stream, (AHEAD * BYTES) as u32, BYTES as u32, 0, 0x0007_0502], &mut [0; 4]) || !c.ask(&[0x102, stream], &mut [0; 4]) { return no(&c.dev, "it didn't agree on how to play") }
    Some(c)
}
impl Card {
    /// Asks the card for something and waits for its answer, a second at most. False: none came, or it said no.
    fn ask(&mut self, words: &[u32], answer: &mut [u8]) -> bool {
        let at = mem::p2v(self.page);
        unsafe {
            for (i, w) in words.iter().enumerate() { (at.add(i * 4) as *mut u32).write_volatile(*w); }
            core::ptr::write_bytes(at.add(2048), 0, answer.len());
        }
        let Some(token) = self.asks.send(&[(self.page, words.len() as u32 * 4, false), (self.page + 2048, answer.len() as u32, true)]) else { return false };
        let end = arch::now_ns() + 1_000_000_000;
        while self.asks.done().is_none_or(|(t, _)| t != token) {
            if arch::now_ns() > end { return false; }
            ps2::listen();
            core::hint::spin_loop();
        }
        for (i, b) in answer.iter_mut().enumerate() { *b = unsafe { at.add(2048 + i).read_volatile() }; }
        answer[..4] == 0x8000u32.to_le_bytes()
    }
    fn has(&self) -> usize { AHEAD - self.free.len() }
    fn take_back(&mut self, now: u64) { while let Some((t, _)) = self.plays.done() { self.free.push(self.at[t as usize]); self.heard = now; } }
    fn give(&mut self, sum: &[[i32; 2]; PIECE], now: u64) {
        let Some(page) = self.free.pop() else { return };
        if self.has() == 1 { self.heard = now; }
        let to = mem::p2v(page);
        unsafe {
            (to as *mut u32).write_volatile(self.stream);
            for (i, f) in sum.iter().enumerate() { (to.add(SAMPLES + i * 4) as *mut [i16; 2]).write_volatile(f.map(mix::held)); }
        }
        match self.plays.send(&[(page, 4, false), (page + SAMPLES as u64, BYTES as u32, false), (page + ANSWER as u64, 8, true)]) { Some(t) => self.at[t as usize] = page, None => self.free.push(page) }
    }
}
impl Sound {
    fn waiting(&self) -> bool { self.voices.iter().any(|v| v.v.borrow().waiting() > 0) }
    /// The next 10 ms of everyone, in `sum`.
    fn mix(&mut self) {
        self.sum = [[0; 2]; PIECE];
        for v in &self.voices { v.v.borrow_mut().add(&mut self.sum); }
        self.pieces += 1;
    }
    /// Whether everything that was written has been heard.
    fn silent(&self, now: u64) -> bool { !self.waiting() && self.card.as_ref().map_or(now >= self.until, |c| c.has() == 0) }
}

/// Gives the card what it needs next. Called between any two turns of programs, and never while something waits for a device: it asks for memory.
pub fn poll() {
    let (s, now) = (SOUND.get(), arch::now_ns());
    let Some(mut c) = s.card.take() else {
        // As far ahead as a card would have it.
        s.until = s.until.max(now);
        while s.until < now + AHEAD as u64 * TEN_MS && s.waiting() { s.mix(); s.until += TEN_MS; }
        return;
    };
    if c.has() > 0 { s.longest = s.longest.max(now - s.looked); }
    s.looked = now;
    c.take_back(now);
    if s.more && c.has() == 0 { s.dry += 1; if s.dry == 1 { log!("[axiom] sound: the card ran dry"); } }
    let mut why = (c.has() > 0 && now - c.heard > GONE).then_some("it stopped playing");
    while !c.free.is_empty() && s.waiting() { s.mix(); c.give(&s.sum, now); }
    s.more = s.waiting();
    if !c.started && c.has() > 0 {
        c.started = c.ask(&[0x104, c.stream], &mut [0; 4]);
        c.heard = arch::now_ns();
        if !c.started { why = Some("it didn't start"); }
    }
    // From here on by the clock.
    if let Some(why) = why { log!("[axiom] the sound card can't be used any more: {why}"); c.dev.stop(); } else { s.card = Some(c); }
}
/// For the log, when the computer turns off.
pub fn last_words() { let s = SOUND.get(); if s.pieces > 0 { log!("[axiom] sound: {} pieces, ran dry {} times, {} ms between two looks at most", s.pieces, s.dry, s.longest / 1_000_000); } }

/// For tests: plays 440 Hz for a second, by the same way as everything else.
pub fn tone() {
    let voice = Rc::new(Voice { v: RefCell::new(mix::Voice::new()) });
    { let mut v = voice.v.borrow_mut(); v.set_rate(RATE); v.set_wide(true); }
    SOUND.get().voices.push(voice.clone());
    // As straight lines, up and down: from -8000 to 8000 and back.
    let sample = |i: u32| { let at = (i * 440 % RATE) as i32 * 32000 / RATE as i32; if at < 16000 { at - 8000 } else { 24000 - at } };
    let bytes: Vec<u8> = (0..RATE).flat_map(|i| (sample(i) as i16).to_le_bytes()).collect();
    let (mut done, from) = (0, arch::now_ns());
    let end = from + 5_000_000_000;
    while (done < bytes.len() || !SOUND.get().silent(arch::now_ns())) && arch::now_ns() < end {
        done += voice.v.borrow_mut().write(&bytes[done..]);
        poll();
        core::hint::spin_loop();
    }
    let took = (arch::now_ns() - from) / 1_000_000;
    log!("[axiom] tone: {} in {took} ms", if done == bytes.len() { "played" } else { "not played" });
}
