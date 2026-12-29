//! The speaker of a PC: the timer's second channel makes a tone, and two bits of a port let it out. The program only says what
//! changes; a thread makes the sound of that, because the program sleeps while a tone lasts.
use std::{collections::VecDeque, fs::File, io::Write, os::fd::AsRawFd, sync::{Arc, Condvar, Mutex}, time::{Duration, Instant}};
use userland::syscall;

/// How often in a second the PC's timer counts.
const TICKS: u64 = 1_193_182;
const RATE: u64 = 48_000;
/// A piece of AXIOM's sound, 10 ms. Only whole ones are written, or the rest of one would be silent.
const PIECE: usize = 480;
/// So many silent pieces are written first. The sound is late by that, and may come late by as much.
const FIRST: usize = 6;
/// More is never kept: a program can change the speaker faster than anyone could hear.
const MOST: usize = 4096;
/// After so long without a tone nothing is written until the next one.
const REST: Duration = Duration::from_millis(300);

/// What the speaker does from a moment on: how far the wave goes from one sample to the next, of `1 << 32` for a whole one, or 0.
#[derive(Clone, Copy)]
struct Note { at: Instant, step: u32 }
#[derive(Default)]
struct Shared { notes: Mutex<(VecDeque<Note>, bool)>, news: Condvar, ended: Mutex<bool>, over: Condvar }

pub struct Speaker { shared: Option<Arc<Shared>>, failed: bool, port: u8, turn: bool, kind: u8, take: u8, low: Option<u8>, count: u64, since: Instant, step: u32 }
impl Speaker {
    pub fn new() -> Speaker { Speaker { shared: None, failed: false, port: 0, turn: false, kind: 3, take: 3, low: None, count: 65536, since: Instant::now(), step: 0 } }

    /// Port 0x43: how the timer counts. Only the second channel is the speaker's.
    pub fn control(&mut self, v: u8) {
        if v >> 6 != 2 || v >> 4 & 3 == 0 { return; }
        (self.take, self.kind, self.low) = (v >> 4 & 3, v >> 1 & 7, None);
        self.change();
    }
    /// Port 0x42: how far it counts, in one byte or two.
    pub fn divisor(&mut self, v: u8) {
        let n = match (self.take, self.low.take()) { (1, _) => v as u64, (2, _) => (v as u64) << 8, (_, None) => { self.low = Some(v); return; } (_, Some(l)) => (v as u64) << 8 | l as u64 };
        self.count = if n == 0 { 65536 } else { n };
        self.since = Instant::now();
        self.change();
    }
    /// Port 0x61: bit 0 lets the timer count, bit 1 lets the speaker hear it.
    pub fn switch(&mut self, v: u8) {
        if v & 1 > self.port & 1 { self.since = Instant::now(); }
        self.port = v;
        self.change();
    }
    /// What port 0x61 says: the two bits, one that turns over all the time, and what the timer puts out.
    pub fn state(&mut self) -> u8 {
        self.turn = !self.turn;
        let out = self.port & 1 != 0 && {
            let n = (self.since.elapsed().as_nanos() * TICKS as u128 / 1_000_000_000) as u64;
            // The waves begin high; the others are low until they have counted once.
            if self.kind & 2 != 0 { n % self.count < self.count.div_ceil(2) } else { n >= self.count }
        };
        self.port & 0x0F | (self.turn as u8) << 4 | (out as u8) << 5
    }

    fn change(&mut self) {
        let hz = TICKS / self.count;
        let step = if self.port & 3 == 3 && self.kind & 2 != 0 && hz <= 20_000 { ((TICKS << 32) / (RATE * self.count)) as u32 } else { 0 };
        if step == self.step || self.failed { return; }
        self.step = step;
        // Before anything that takes a while, such as opening the voice.
        let at = Instant::now();
        let shared = match &self.shared { Some(s) => s, None => {
            // Only now: a program that never makes a sound takes no voice.
            let Ok(voice) = open() else { self.failed = true; return };
            let s = Arc::new(Shared::default());
            let its = s.clone();
            if std::thread::Builder::new().spawn(move || { play(voice, &its); *its.ended.lock().unwrap() = true; its.over.notify_all(); }).is_err() { self.failed = true; return; }
            self.shared.insert(s)
        } };
        let mut n = shared.notes.lock().unwrap();
        if n.0.len() >= MOST { n.0.pop_back(); }
        n.0.push_back(Note { at, step });
        shared.news.notify_all();
    }
    /// The program ends, and the tone with it. What came before is still played.
    pub fn end(&mut self) {
        let Some(s) = self.shared.take() else { return };
        s.notes.lock().unwrap().1 = true;
        s.news.notify_all();
        let _ = s.over.wait_timeout_while(s.ended.lock().unwrap(), Duration::from_millis(200), |e| !*e);
    }
}

fn ask(f: &File, what: u64, n: i32) -> Option<i32> { let mut n = n; (syscall(16, [f.as_raw_fd() as u64, what, &raw mut n as u64, 0, 0, 0]) >= 0).then_some(n) }
fn open() -> std::io::Result<File> {
    let f = std::fs::OpenOptions::new().write(true).open("/dev/dsp")?;
    for (what, n) in [(0xC0045005, 16), (0xC0045006, 1), (0xC0045002, RATE as i32)] { if ask(&f, what, n) != Some(n) { return Err(std::io::Error::from_raw_os_error(22)); } }
    Ok(f)
}
fn play(mut f: File, s: &Shared) {
    let (mut step, mut wave) = (0u32, 0u32);
    let unheard = |f: &File| ask(f, 0x80045017, 0).unwrap_or(0) as usize / 2;
    loop {
        // Nothing sounds: wait for the next note, and begin at its time.
        let begin = { let mut n = s.notes.lock().unwrap(); loop { if let Some(x) = n.0.front() { break x.at; } if n.1 { return; } n = s.news.wait(n).unwrap(); } };
        let mut done = 0u64;
        let mut quiet = begin;
        loop {
            let at = |i: u64| begin + Duration::from_nanos(i * 1_000_000_000 / RATE);
            let end = at(done + PIECE as u64);
            // Whole pieces only, once their time is over. At the end of the program the last one is filled up.
            let closing = loop {
                let n = s.notes.lock().unwrap();
                if Instant::now() >= end { break false; }
                if n.1 && n.0.back().is_none_or(|x| x.at < end) { break true; }
                drop(s.news.wait_timeout(n, end.saturating_duration_since(Instant::now())).unwrap());
            };
            let mut b = [0u8; PIECE * 2];
            { let mut n = s.notes.lock().unwrap();
              for i in 0..PIECE {
                  let now = at(done + i as u64);
                  while n.0.front().is_some_and(|x| x.at <= now) { step = n.0.pop_front().unwrap().step; }
                  if step != 0 { quiet = now; }
                  let v: i16 = if step == 0 { 0 } else if wave < 1 << 31 { 8192 } else { -8192 };
                  wave = wave.wrapping_add(step);
                  b[i * 2..i * 2 + 2].copy_from_slice(&v.to_le_bytes());
              }
              // Changes in the last moment of the piece count from the next one on.
              if closing && let Some(x) = n.0.drain(..).last() { step = x.step; } }
            done += PIECE as u64;
            let wait = unheard(&f);
            if wait == 0 { let _ = f.write_all(&[0; PIECE * 2 * FIRST]); }
            // Behind by more than anybody should wait: the computer was busy for long. This piece is left out.
            if wait < PIECE * 30 { let _ = f.write_all(&b); }
            // Until it was heard: the computer may be turned off right after the program.
            if closing { ask(&f, 0x5001, 0); return; }
            if step == 0 && end.saturating_duration_since(quiet) > REST && s.notes.lock().unwrap().0.is_empty() { wave = 0; break; }
        }
    }
}
