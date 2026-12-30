//! What waits to be told to a program: its signals, who sent each, and the timers that send some. `task` decides when a signal is sent or
//! delivered; nothing here knows which program is running.
use alloc::{boxed::Box, rc::Weak};
use core::cell::Cell;
use crate::{arch, task::Task, wait::Timer};

/// What a program is told with a signal: the code, and what lies at 16 and at 24 in Linux's record. `error` is only ever a program's own.
#[derive(Clone, Copy, Default)]
pub struct Told { pub code: i32, pub error: i32, pub at: u64, pub more: u64, /** Whose number belongs at 16, when it was AXIOM that named the sender. It is told as whoever hears it calls that program and its user. */ pub by: i32 }
impl Told {
    /// AXIOM itself: a key, an alarm, a terminal that is gone.
    pub const SYSTEM: Told = Told { code: 128, error: 0, at: 0, more: 0, by: 0 };
    pub fn by(code: i32, pid: i32) -> Told { Told { code, by: pid, ..Told::SYSTEM } }
    /// The same for whoever hears it: what the sender and its user are called there.
    pub fn heard(self, sender: impl Fn(i32) -> i32, user: u32) -> Told { if self.by == 0 { self } else { Told { at: sender(self.by) as u32 as u64 | (user as u64) << 32, ..self } } }
    /// Linux's record of 128 bytes, as words.
    pub fn record(&self, sig: i32) -> [u64; 16] { let mut w = [0; 16]; (w[0], w[1], w[2], w[3]) = (sig as u32 as u64 | (self.error as u32 as u64) << 32, self.code as u32 as u64, self.at, self.more); w }
    /// The same as a signal file says it. Which of these a record has goes by its code there too.
    pub fn file(&self, sig: i32) -> [u32; 32] {
        let mut w = [0; 32];
        let (low, high, more) = (self.at as u32, (self.at >> 32) as u32, self.more as u32);
        (w[0], w[1], w[2]) = (sig as u32, self.error as u32, self.code as u32);
        match (sig, self.code) {
            (17, 1..=6) => (w[3], w[4], w[10]) = (low, high, more),
            (4 | 5 | 7 | 8 | 11, 1..=127) => (w[18], w[19]) = (low, high),
            (_, -2) => (w[6], w[8], w[11], w[12], w[13]) = (low, high, more, more, (self.more >> 32) as u32),
            _ => (w[3], w[4], w[11], w[12], w[13]) = (low, high, more, more, (self.more >> 32) as u32),
        }
        w
    }
}

/// The signals of faults: 4, 5, 7, 8, 11 and 31. They go before the others of the same place, whoever sent them.
pub const FAULTS: u64 = 1 << 3 | 1 << 4 | 1 << 6 | 1 << 7 | 1 << 10 | 1 << 30;
pub fn bit(sig: i32) -> u64 { 1 << (sig - 1) }

/// A place where signals wait: a program's, or one thread's. One of each number, and the first sender stays. What a timer sent waits beside
/// that: the timers that rang say so themselves, and `rung` only says that there is one.
pub struct Waits { /** The thread's number, 0 for the program's place. */ pub of: i32, sent: Cell<u64>, pub rung: Cell<u64>, who: Box<[Cell<Told>; 64]> }
impl Waits {
    pub const SIZE: usize = size_of::<[Cell<Told>; 64]>();
    pub fn new(of: i32) -> Waits { Waits { of, sent: Cell::new(0), rung: Cell::new(0), who: Box::new([const { Cell::new(Told { code: 0, error: 0, at: 0, more: 0, by: 0 }) }; 64]) } }
    pub fn bits(&self) -> u64 { self.sent.get() | self.rung.get() }
    /// Whether one that was sent waits, not only one that rang.
    pub fn sent(&self, sig: i32) -> bool { self.sent.get() & bit(sig) != 0 }
    pub fn put(&self, sig: i32, told: Told) {
        // As on Linux, whose signals from 32 on don't get lost behind another one.
        let there = if sig < 32 { self.bits() } else { self.sent.get() };
        if there & bit(sig) == 0 { self.put_first(sig, told); }
    }
    /// In the place of one that waits already: a fault has to be told as it is.
    pub fn put_first(&self, sig: i32, told: Told) { self.who[sig as usize - 1].set(told); self.sent.set(self.sent.get() | bit(sig)); }
    /// What was sent, not what rang.
    pub fn take(&self, sig: i32) -> Option<Told> {
        let there = self.sent.get() & bit(sig) != 0;
        self.sent.set(self.sent.get() & !bit(sig));
        there.then(|| self.who[sig as usize - 1].get())
    }
    pub fn forget(&self, bits: u64) { self.sent.set(self.sent.get() & !bits); }
}

/// Whom a timer tells. A thread is held weakly: it may end first, and its stack is large.
pub enum To { Program, Thread(i32, Weak<Task>), Nobody }
/// A timer of a program's that sends a signal.
pub struct Ring {
    pub sig: i32, pub value: u64, pub to: To,
    /// It counts the time that the program used.
    pub used: bool,
    pub timer: Timer,
    /// It rang, and that waits to be delivered. Until then it doesn't ring again.
    pub rung: Cell<bool>,
    /// It repeats and sends 18, and the last one wasn't heard. Every 18 lets a stopped program go on, so no stop would hold if it went on ringing.
    pub rests: Cell<bool>,
    /// How many rings the last delivered one stood for, besides itself.
    pub missed: Cell<i32>,
}
/// More timers than this are no use to a program, and every one is the kernel's memory.
pub const RINGS: usize = 32;
impl Ring {
    /// Whether it may ring at all now.
    pub fn awake(&self) -> bool { self.timer.at() != 0 && !self.rung.get() && !self.rests.get() && !matches!(self.to, To::Nobody) }
    pub fn now(&self, used: u64) -> u64 { if self.used { used } else { arch::now_ns() } }
    /// Whether its ring waits, and in this place.
    pub fn waits(&self, place: &Waits, sig: i32) -> bool { self.rung.get() && self.sig == sig && self.of() == place.of }
    fn of(&self) -> i32 { if let To::Thread(tid, _) = self.to { tid } else { 0 } }
    /// Uses up all rings so far. This is what the program is told of them; `id` is the timer's number.
    pub fn tell(&self, id: usize, used: u64) -> Told {
        self.rung.set(false);
        self.missed.set(self.timer.take(self.now(used)).saturating_sub(1).min(i32::MAX as u64) as i32);
        Told { code: -2, error: 0, at: id as u64 | (self.missed.get() as u64) << 32, more: self.value, by: 0 }
    }
}
