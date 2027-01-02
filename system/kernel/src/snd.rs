//! Sound: the driver for the virtio sound card, and what plays through it. `mix.rs` does the counting.
//!
//! The card gives back a piece when it has played it, and gets the next one then. Without a card the clock says when a piece
//! would have been played, so that programs take equally long.
use alloc::{rc::Rc, vec, vec::Vec};
use core::cell::{Cell, RefCell};
use crate::{arch::{self, Global}, log, mem, pci, ps2, task, virtio};

mod mix;
use mix::{PIECE, RATE};

/// How many pieces the card has at most. Each is 10 ms that a sound comes later; too few, and it breaks off when something here takes long.
const AHEAD: usize = 6;
/// So many pieces of silence when nobody plays: what comes next has to wait for them.
const QUIET: usize = 2;
const BYTES: usize = PIECE * 4;
const TEN_MS: u64 = 10_000_000;
/// A card that plays gives a piece back every 10 ms. After so long without one, sound goes on by the clock, until the card gives something back after all.
const GONE: u64 = 500_000_000;
/// Where the parts of a piece are in its page: the stream's number, the samples, and the card's answer.
const SAMPLES: usize = 16;
const ANSWER: usize = SAMPLES + BYTES;

/// `at` has the page of every piece that the card has, by the request's number.
struct Card { dev: virtio::Device, asks: virtio::Queue, plays: virtio::Queue, page: u64, at: Vec<u64>, free: Vec<u64>, stream: u32, started: bool, lost: bool, /** When it gave something back, or got something after it had nothing. */ heard: u64 }
struct Sound { card: Option<Card>, voices: Vec<Rc<Voice>>, sum: [[i32; 2]; PIECE], /** Without a card: until when everything is played. */ until: u64,
    /** Whether something still waited when the card was last given all it may have, */ more: bool, /** and how often it ran out all the same. */ dry: u64, looked: u64, longest: u64, pieces: u64 }
/// What one open file plays.
pub struct Voice { v: RefCell<mix::Voice>, /** Who opened it. */ of: i32, /** Nobody can write to it any more. It goes when all of it was heard. */ pub closed: Cell<bool>,
    /** The number of the last piece that had something of it. */ last: Cell<u64>, /** Counts how often there was new room, for `arrivals`. */ pub played: Cell<u64> }
/// How many there can be, and how many of them one program can have: each takes 96 KB, and a few ms of the processor's time in a second.
const VOICES: usize = 32;
const EACH: usize = 8;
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
    let mut c = Card { asks, at: vec![0; plays.size()], plays, page, free, stream: 0, started: false, lost: false, heard: 0, dev };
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
    /// Whether there was anything.
    fn take_back(&mut self, now: u64) -> bool { let had = self.free.len(); while let Some((t, _)) = self.plays.done() { self.free.push(self.at[t as usize]); self.heard = now; } self.free.len() > had }
    fn give(&mut self, sum: &[[i32; 2]; PIECE], now: u64) -> bool {
        let Some(page) = self.free.pop() else { return false };
        if self.has() == 1 { self.heard = now; }
        let to = mem::p2v(page);
        unsafe {
            (to as *mut u32).write_volatile(self.stream);
            for (i, f) in sum.iter().enumerate() { (to.add(SAMPLES + i * 4) as *mut [i16; 2]).write_volatile(f.map(mix::held)); }
        }
        match self.plays.send(&[(page, 4, false), (page + SAMPLES as u64, BYTES as u32, false), (page + ANSWER as u64, 8, true)]) { Some(t) => { self.at[t as usize] = page; true } None => { self.free.push(page); false } }
    }
}
impl Sound {
    fn waiting(&self) -> bool { self.voices.iter().any(|v| v.waiting() > 0) }
    /// Whether there is nobody whose next piece should wait for its rest. To a closed one nothing comes any more.
    fn whole(&self) -> bool { self.voices.iter().all(|v| v.closed.get() || !v.v.borrow().short()) }
    /// The next 10 ms of everyone, in `sum`.
    fn mix(&mut self) {
        self.sum = [[0; 2]; PIECE];
        self.pieces += 1;
        for v in self.voices.iter().filter(|v| v.waiting() > 0) { v.v.borrow_mut().add(&mut self.sum); v.last.set(self.pieces); v.played.set(v.played.get() + 1); }
        self.voices.retain(|v| !v.closed.get() || v.waiting() > 0);
    }
    /// Without a card, as far ahead as one would have it.
    fn by_clock(&mut self, now: u64) {
        self.until = self.until.max(now);
        while self.until < now + AHEAD as u64 * TEN_MS && self.waiting() { self.mix(); self.until += TEN_MS; }
    }
    /// How many pieces have been heard.
    fn heard(&self) -> u64 { self.pieces - self.card.as_ref().filter(|c| !c.lost).map_or_else(|| self.until.saturating_sub(arch::now_ns()).div_ceil(TEN_MS), |c| c.has() as u64) }
}

/// A new voice for the running program.
pub fn open(flags: u32) -> Result<Rc<Voice>, i32> {
    // There is nothing to record with.
    if flags & 3 == 0 { return Err(19); }
    let (s, of) = (SOUND.get(), task::cur().proc.pid);
    s.voices.retain(|v| !v.closed.get() || v.waiting() > 0);
    if s.voices.len() >= VOICES || s.voices.iter().filter(|v| v.of == of).count() >= EACH { return Err(16); }
    if mem::tight(mix::MOST * 4) { return Err(12); }
    let v = Rc::new(Voice::new(of));
    s.voices.push(v.clone());
    Ok(v)
}
impl Voice {
    fn new(of: i32) -> Voice { Voice { v: RefCell::new(mix::Voice::new()), of, closed: Cell::new(false), last: Cell::new(0), played: Cell::new(0) } }
    fn waiting(&self) -> usize { self.v.borrow().waiting() }
    pub fn room(&self) -> usize { self.v.borrow().room() }
    pub fn block(&self) -> usize { self.v.borrow().block() }
    pub fn ready(&self) -> bool { self.v.borrow().ready(arch::now_ns()) }
    pub fn write(&self, b: &[u8]) -> usize { self.v.borrow_mut().write(b) }
    /// Whether everything that was written has been heard.
    fn silent(&self) -> bool { self.waiting() == 0 && SOUND.get().heard() >= self.last.get() }
    /// The control calls of the Open Sound System. What it answers is one number, or four about the room.
    pub fn ask(&self, req: u64, n: i32) -> Result<[i32; 4], i32> {
        let mut v = self.v.borrow_mut();
        // What empties it or changes what it is can make room, and nobody plays anything that would say so later.
        if matches!(req, 0x5000 | 0x40045010 | 0xC0045002..=0xC0045006 | 0xC004500A) { self.played.set(self.played.get() + 1); }
        let one = |n: usize| [n as i32, 0, 0, 0];
        Ok(match req {
            0x5000 => { v.reset(); one(0) }
            0x5001 => {
                drop(v);
                if self.silent() { return Ok(one(0)); }
                while !self.silent() { task::block()?; }
                // What the card gave back may still be on its way to the ear.
                let end = arch::now_ns() + 3 * TEN_MS;
                while arch::now_ns() < end { task::block()?; }
                one(0)
            }
            0xC0045002 => one(v.set_rate(n.max(0) as u32) as usize),
            0xC0045003 => one(v.set_channels(if n != 0 { 2 } else { 1 }) as usize - 1),
            0xC0045006 => one(v.set_channels(n.clamp(1, 2) as u8) as usize),
            // 0 only asks.
            0xC0045005 => { if n != 0 { v.set_wide(n != 8); } one(if v.wide() { 16 } else { 8 }) }
            0xC0045004 => one(v.block()),
            0xC004500A => { v.set_shape(n as u32); [n, 0, 0, 0] }
            0x800C5012 => { let [all, blocks, at] = v.place(arch::now_ns()); [all, blocks, at, 0].map(|n| n as i32) }
            // It plays as soon as something was written, and can't be held. Without the bit for playing, ALSA wants it to stop at once.
            0x40045010 => { if n & 2 == 0 { v.reset(); } one(0) }
            0x80045010 => one(2),
            0x8004500F => one(0x1001),
            0x8010500C => { let (size, all) = (v.block(), v.blocks()); let free = v.room().min(size * all); [free / size, all, size, free].map(|n| n as i32) }
            0x80045017 => one(v.delay() + v.bytes(self.last.get().saturating_sub(SOUND.get().heard()) as usize * PIECE)),
            0x8004500B => one(0x18),
            0x5008 | 0x500E => one(0),
            _ => return Err(22),
        })
    }
}

/// Gives the card what it needs next. Called between any two turns of programs, and never while something waits for a device: it asks for memory.
pub fn poll() {
    let (s, now) = (SOUND.get(), arch::now_ns());
    let Some(mut c) = s.card.take() else { return s.by_clock(now) };
    if c.has() > 0 { s.longest = s.longest.max(now - s.looked); }
    // Nobody looked for long: this computer slept, or stood still. That says nothing about the card.
    if now - s.looked > GONE / 5 { c.heard = now; }
    s.looked = now;
    if c.take_back(now) && c.lost { c.lost = false; log!("[axiom] the sound card plays again"); }
    if !c.lost && c.has() > 0 && now - c.heard > GONE { c.lost = true; log!("[axiom] the sound card stopped playing: sound goes on without it, unheard, until it plays again"); }
    if c.lost { s.card = Some(c); return s.by_clock(now); }
    if s.more && c.has() == 0 { s.dry += 1; if s.dry == 1 { log!("[axiom] sound: the card ran dry"); } }
    // A card that got nothing for a while takes what comes next faster than it plays, to make up for it. So once it runs, it gets a little silence.
    // And a voice with less than a piece gets time for the rest while the card has enough, or its sound would have a hole there.
    while !c.free.is_empty() && if c.has() < QUIET { s.waiting() || c.started } else { s.waiting() && s.whole() } { s.mix(); if !c.give(&s.sum, now) { break; } }
    s.more = s.waiting();
    let mut why = None;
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
    let voice = Rc::new(Voice::new(0));
    { let mut v = voice.v.borrow_mut(); v.set_rate(RATE); v.set_wide(true); }
    SOUND.get().voices.push(voice.clone());
    // As straight lines, up and down: from -8000 to 8000 and back.
    let sample = |i: u32| { let at = (i * 440 % RATE) as i32 * 32000 / RATE as i32; if at < 16000 { at - 8000 } else { 24000 - at } };
    let bytes: Vec<u8> = (0..RATE).flat_map(|i| (sample(i) as i16).to_le_bytes()).collect();
    let (mut done, from) = (0, arch::now_ns());
    let end = from + 5_000_000_000;
    while (done < bytes.len() || !voice.silent()) && arch::now_ns() < end {
        done += voice.write(&bytes[done..]);
        poll();
        core::hint::spin_loop();
    }
    let took = (arch::now_ns() - from) / 1_000_000;
    log!("[axiom] tone: {} in {took} ms", if done == bytes.len() { "played" } else { "not played" });
}
