//! A text console: what programs see as their keyboard and screen. Each terminal window
//! has one, and so does the serial line used for testing.
use alloc::{collections::VecDeque, rc::Rc, vec::Vec};
use core::cell::{Cell, RefCell};
use crate::{arch::{self, Global}, draw, task, term::Term};

pub const ICRNL: u32 = 0x100;
const ONLCR: u32 = 4;
const OPOST: u32 = 1;
const ISIG: u32 = 1;
const ICANON: u32 = 2;
const ECHO: u32 = 8;
pub enum Screen { Serial, Window(RefCell<Term>) }
pub struct Tty {
    pub flags: Cell<[u32; 4]>, pub cc: Cell<[u8; 19]>,
    pub size: Cell<(u16, u16)>, pub pgrp: Cell<i32>, pub closed: Cell<bool>, pub dirty: Cell<bool>,
    /// Goes up whenever there may be something new to read; see `Open::arrivals`.
    pub arrived: Cell<u64>,
    line: RefCell<Vec<u8>>, ready: RefCell<VecDeque<u8>>, eof: Cell<bool>, pub screen: Screen,
}
impl Tty {
    pub fn new(screen: Screen, cols: u16, rows: u16) -> Rc<Tty> {
        let mut cc = [0u8; 19];
        (cc[0], cc[1], cc[2], cc[3], cc[4], cc[6], cc[10]) = (3, 28, 127, 21, 4, 1, 26);
        Rc::new(Tty { flags: Cell::new([ICRNL | 0x400, OPOST | ONLCR, 0xBF, 0x8A3B]), cc: Cell::new(cc), size: Cell::new((rows, cols)),
            pgrp: Cell::new(0), closed: Cell::new(false), dirty: Cell::new(true), arrived: Cell::new(0), line: RefCell::default(), ready: RefCell::default(), eof: Cell::new(false), screen })
    }
    fn out(&self, b: &[u8]) {
        self.dirty.set(true);
        match &self.screen { Screen::Serial => for c in b { serial(*c) }, Screen::Window(t) => t.borrow_mut().write(b) }
    }
    pub fn write(&self, b: &[u8]) {
        let f = self.flags.get()[1];
        if f & (OPOST | ONLCR) == OPOST | ONLCR {
            for (i, l) in b.split(|c| *c == b'\n').enumerate() { if i > 0 { self.out(b"\r\n"); } if !l.is_empty() { self.out(l); } }
        } else { self.out(b); }
    }
    /// Clears the letter before the cursor, which takes this many cells.
    fn rub(&self, cells: usize) { for b in [b"\x08", b" ", b"\x08"] { for _ in 0..cells { self.out(b); } } }
    pub fn readable(&self) -> bool { !self.ready.borrow().is_empty() || self.eof.get() || self.closed.get() }
    pub fn pending(&self) -> usize { self.ready.borrow().len() }
    pub fn flush(&self) { self.ready.borrow_mut().clear(); self.line.borrow_mut().clear(); }
    pub fn read(&self, out: &mut [u8]) -> usize {
        let canon = self.flags.get()[3] & ICANON != 0;
        let mut r = self.ready.borrow_mut();
        if r.is_empty() { self.eof.set(false); return 0; }
        let mut n = 0;
        while n < out.len() {
            let Some(c) = r.pop_front() else { break };
            out[n] = c;
            n += 1;
            if canon && c == b'\n' { break; }
        }
        n
    }
    pub fn close(&self) { self.closed.set(true); self.arrived.set(self.arrived.get() + 1); }
    /// Keys arriving from the keyboard.
    pub fn input(&self, keys: &[u8]) {
        self.arrived.set(self.arrived.get() + 1);
        let ([i, _, _, l], cc) = (self.flags.get(), self.cc.get());
        for &k in keys {
            let k = if k == b'\r' && i & ICRNL != 0 { b'\n' } else { k };
            if l & ISIG != 0 && k != 0 && (k == cc[0] || k == cc[1]) {
                if l & ECHO != 0 { self.out(b"^C\r\n"); }
                self.line.borrow_mut().clear();
                task::signal_group(self.pgrp.get(), if k == cc[0] { 2 } else { 3 });
                continue;
            }
            if l & ICANON == 0 {
                self.ready.borrow_mut().push_back(k);
                if l & ECHO != 0 { self.write(&[k]); }
                continue;
            }
            let mut line = self.line.borrow_mut();
            if k == cc[2] || k == 8 {
                let (n, bytes) = draw::last(&line);
                let left = line.len() - bytes;
                line.truncate(left);
                if l & ECHO != 0 { self.rub(n); }
            } else if k == cc[3] {
                while !line.is_empty() {
                    let (n, bytes) = draw::last(&line);
                    let left = line.len() - bytes;
                    line.truncate(left);
                    if l & ECHO != 0 { self.rub(n); }
                }
            } else if k == cc[4] {
                if line.is_empty() { self.eof.set(true); }
                self.ready.borrow_mut().extend(line.drain(..));
            } else {
                line.push(k);
                if l & ECHO != 0 { self.write(&[k]); }
                if k == b'\n' { self.ready.borrow_mut().extend(line.drain(..)); }
            }
        }
    }
}
pub fn serial(c: u8) {
    let mut n = 0;
    while arch::inb(0x3FD) & 0x20 == 0 && n < 100_000 { n += 1; }
    arch::outb(0x3F8, c);
}
pub fn serial_read() -> Option<u8> {
    let s = arch::inb(0x3FD);
    (s != 0xFF && s & 1 != 0).then(|| arch::inb(0x3F8))
}
pub struct Log;
/// How much the log has sent down the serial line. With a window that line fills a file on the computer
/// outside, so a program that makes the kernel complain without end must not go on for ever.
pub static SENT: Global<usize> = Global::new(0);
const SENT_MAX: usize = 16 << 20;
/// The end of the log, for programs such as `dmesg`, and how many bytes ever went in. The log is written before
/// there is memory to ask for and while the kernel is stopping, so nothing here may ask for any or fail.
static RING: Global<([u8; RING_SIZE], usize)> = Global::new(([0; RING_SIZE], 0));
pub const RING_SIZE: usize = 256 << 10;
/// How much of the log is still there.
pub fn kept() -> usize { RING.get().1.min(RING_SIZE) }
/// Fills `out` with the last bytes of the log. It may not be longer than what is `kept`.
pub fn last(out: &mut [u8]) {
    let (ring, end) = RING.get();
    let from = *end - out.len();
    for (i, b) in out.iter_mut().enumerate() { *b = ring[(from + i) % RING_SIZE]; }
}
impl core::fmt::Write for Log {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        let (ring, end) = RING.get();
        for b in s.bytes() { ring[*end % RING_SIZE] = b; *end += 1; }
        let before = core::mem::replace(SENT.get(), SENT.get().saturating_add(s.len()));
        if before < SENT_MAX || *crate::SCRIPTED.get() { for b in s.bytes() { serial(b) } }
        if before < SENT_MAX && *SENT.get() >= SENT_MAX && !*crate::SCRIPTED.get() { for b in b"\n[axiom] this log is full; busybox dmesg inside AXIOM shows what comes after\n" { serial(*b) } }
        Ok(())
    }
}
#[macro_export]
macro_rules! log { ($($a:tt)*) => {{ use core::fmt::Write; let _ = writeln!($crate::tty::Log, $($a)*); }} }
