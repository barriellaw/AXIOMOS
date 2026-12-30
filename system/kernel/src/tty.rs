//! A text console: what programs see as their keyboard and screen. Each terminal window
//! has one, and so does the serial line used for testing. A program can be the other end of one too (`Pty`).
use alloc::{collections::VecDeque, rc::Rc, vec::Vec};
use core::cell::{Cell, RefCell};
use crate::{arch::{self, Global}, bootinfo::BootInfo, draw, kept::{self, Kept}, fs::NodeRef, mem, task, term::Term};

pub const ICRNL: u32 = 0x100;
const ONLCR: u32 = 4;
const OPOST: u32 = 1;
const ISIG: u32 = 1;
const ICANON: u32 = 2;
const ECHO: u32 = 8;
/// Leave what was typed alone when a signal is sent.
const NOFLSH: u32 = 0x80;
pub enum Screen { Serial, Window(RefCell<Term>), Pty(Pty) }
/// What waits at either end of a pseudo-terminal at most: bytes printed, bytes typed, and those of a line that isn't finished with the end it will
/// get. Room for all of it is asked for once, when it is made, so that no program can make the kernel ask when there is none.
const PTY_MAX: usize = 65536;
const TYPED_MAX: usize = 16384;
const LINE_MAX: usize = 4096;
/// How much is typed at a pseudo-terminal in one go, and the room it takes for one to be ready for printing.
pub const PIECE: usize = 4096;
/// Among what was typed: Control+D. A read stops here, and one that finds nothing before it has come to the end.
const END: u16 = 256;
/// A screen that is another program: what is printed waits here until that program reads it.
pub struct Pty {
    queue: RefCell<VecDeque<u8>>,
    /// Its name in `/dev/pts`, which goes with the controlling end.
    pub node: NodeRef, pub number: u32, pub locked: Cell<bool>, /** What the size says besides rows and columns. */ pub pixels: Cell<(u16, u16)>,
    /// How many terminal ends are open, and whether the last one was closed since one was opened.
    pub ends: Cell<u32>, pub hung: Cell<bool>,
    /// These go up with everything that may let the controlling end read, the terminal end write and the controlling end write; see `Open::arrivals`.
    pub wrote: Cell<u64>, pub room: Cell<u64>, pub taken: Cell<u64>,
}
impl Pty {
    pub fn new(node: NodeRef, number: u32) -> Pty { Pty { queue: RefCell::default(), node, number, locked: Cell::new(true), pixels: Cell::new((0, 0)), ends: Cell::new(0), hung: Cell::new(false), wrote: Cell::new(0), room: Cell::new(0), taken: Cell::new(0) } }
    /// What has no room is dropped. Whoever can wait asks `room` first.
    fn print(&self, b: &[u8]) { let n = b.len().min(self.room()); self.queue.borrow_mut().extend(&b[..n]); up(&self.wrote); }
    pub fn room(&self) -> usize { PTY_MAX.saturating_sub(self.queue.borrow().len()) }
    pub fn printed(&self) -> usize { self.queue.borrow().len() }
    pub fn read(&self, out: &mut [u8]) -> usize {
        let mut q = self.queue.borrow_mut();
        let n = out.len().min(q.len());
        for (o, v) in out.iter_mut().zip(q.drain(..n)) { *o = v; }
        up(&self.room);
        n
    }
    pub fn enter(&self) { self.ends.set(self.ends.get() + 1); self.hung.set(false); up(&self.wrote); }
    pub fn leave(&self) { self.ends.set(self.ends.get() - 1); if self.ends.get() == 0 { self.hung.set(true); up(&self.wrote); } }
}
fn up(c: &Cell<u64>) { c.set(c.get() + 1); }
pub struct Tty {
    pub flags: Cell<[u32; 4]>, pub cc: Cell<[u8; 19]>,
    pub size: Cell<(u16, u16)>, pub pgrp: Cell<i32>, pub closed: Cell<bool>, pub dirty: Cell<bool>,
    /// Goes up whenever there may be something new to read; see `Open::arrivals`.
    pub arrived: Cell<u64>,
    /// The round in which a program last looked for something to read and found nothing. For `windows` (101).
    pub looked: Cell<u64>,
    /// The job that last asked for marked pastes while it was in front, or 0, and the job that began what was printed last.
    marks: Cell<i32>, began: Cell<i32>,
    line: RefCell<Vec<u8>>, /** The letter that comes had no room, so the rest of it goes too. */ cut: Cell<bool>, ready: RefCell<VecDeque<u16>>, pub screen: Screen,
}
impl Tty {
    pub fn new(screen: Screen, cols: u16, rows: u16) -> Rc<Tty> {
        let mut cc = [0u8; 19];
        (cc[0], cc[1], cc[2], cc[3], cc[4], cc[6], cc[10]) = (3, 28, 127, 21, 4, 1, 26);
        Rc::new(Tty { flags: Cell::new([ICRNL | 0x400, OPOST | ONLCR, 0xBF, 0x8A3B]), cc: Cell::new(cc), size: Cell::new((rows, cols)),
            pgrp: Cell::new(0), closed: Cell::new(false), dirty: Cell::new(true), arrived: Cell::new(0), looked: Cell::new(0), marks: Cell::new(0), began: Cell::new(0), line: RefCell::default(), cut: Cell::new(false), ready: RefCell::default(), screen })
    }
    /// Asks for all the memory a pseudo-terminal will ever need. False: there isn't enough.
    pub fn reserve(&self) -> bool {
        let Some(p) = self.pty() else { return true };
        // Keys are taken while there is room for one more: a piece, and the line that was waiting for its end.
        let typed = TYPED_MAX + PIECE + LINE_MAX;
        !mem::tight([PTY_MAX, typed * 2, LINE_MAX].iter().map(|n| mem::heap_cost(*n)).sum::<u64>() as usize)
            && p.queue.borrow_mut().try_reserve_exact(PTY_MAX).is_ok() && self.ready.borrow_mut().try_reserve_exact(typed).is_ok() && self.line.borrow_mut().try_reserve_exact(LINE_MAX).is_ok()
    }
    fn out(&self, b: &[u8], who: i32) {
        self.dirty.set(true);
        match &self.screen { Screen::Serial => for c in b { serial(*c) }, Screen::Window(t) => {
            let mut t = t.borrow_mut();
            // One that only completes what another left half said didn't say it.
            if !t.half() { self.began.set(who); }
            t.write(b);
            if core::mem::take(&mut t.told) { self.marks.set(if self.keys() && who == self.pgrp.get() && who == self.began.get() { who } else { 0 }); }
        } Screen::Pty(p) => if !self.closed.get() { p.print(b) } }
    }
    /// Whether the program in front wants to be told what is pasted. What another one said, or one in the background, or a file that was
    /// only shown, doesn't count: the shell in front would take the marks for keys and run every line. Nor does one from a program that
    /// takes whole lines, such as a shell that shows a file: whoever knows of marks asks for single keys first.
    pub fn marked(&self) -> bool { self.keys() && matches!(&self.screen, Screen::Window(t) if t.borrow().paste) && self.marks.get() == self.pgrp.get() }
    /// Whether the program wants each key as it comes, and not whole lines.
    fn keys(&self) -> bool { self.flags.get()[3] & ICANON == 0 }
    pub fn pty(&self) -> Option<&Pty> { match &self.screen { Screen::Pty(p) => Some(p), _ => None } }
    /// Whether more may be typed at a pseudo-terminal. The desktop can't wait, and what a person types has no limit.
    pub fn takes_keys(&self) -> bool { self.closed.get() || self.ready.borrow().len() < TYPED_MAX }
    pub fn write(&self, b: &[u8]) { self.print(b, 0) }
    /// `who`: the job of the program that prints this; 0: the kernel does.
    pub fn print(&self, b: &[u8], who: i32) {
        let f = self.flags.get()[1];
        if f & (OPOST | ONLCR) == OPOST | ONLCR {
            for (i, l) in b.split(|c| *c == b'\n').enumerate() { if i > 0 { self.out(b"\r\n", who); } if !l.is_empty() { self.out(l, who); } }
        } else { self.out(b, who); }
    }
    /// Clears the letter before the cursor, which takes this many cells.
    fn rub(&self, cells: usize) { for b in [b"\x08", b" ", b"\x08"] { for _ in 0..cells { self.out(b, 0); } } }
    /// Every way to wait for a terminal comes through here once a round.
    pub fn readable(&self) -> bool {
        let is = !self.ready.borrow().is_empty() || self.closed.get();
        self.looked.set(if is { 0 } else { crate::driven::round() });
        is
    }
    pub fn pending(&self) -> usize { self.ready.borrow().iter().filter(|c| **c != END).count() }
    /// The letter that begins with this byte doesn't fit into the line that is being typed.
    pub fn full(&self, k: u8) -> bool { self.line.borrow().len() + long(k) > LINE_MAX - 1 }
    pub fn flush(&self) { self.ready.borrow_mut().clear(); self.line.borrow_mut().clear(); self.taken(); }
    /// Forgets what was printed and not read yet.
    pub fn unprint(&self) { if let Some(p) = self.pty() { p.queue.borrow_mut().clear(); up(&p.room); } }
    /// Until when a read waits for a key, when the program has said how long that may be.
    pub fn until(&self) -> Option<u64> { let cc = self.cc.get(); (self.flags.get()[3] & ICANON == 0 && cc[6] == 0).then(|| arch::now_ns() + cc[5] as u64 * 100_000_000) }
    fn taken(&self) { if let Some(p) = self.pty() { up(&p.taken); } }
    pub fn set_modes(&self, flags: [u32; 4], cc: [u8; 19]) {
        let lines = self.flags.replace(flags)[3] & ICANON != 0;
        self.cc.set(cc);
        // Without lines nobody finishes the one that was begun, so what there is of it can be read now.
        if lines && flags[3] & ICANON == 0 { self.ready.borrow_mut().extend(self.line.borrow_mut().drain(..).map(u16::from)); up(&self.arrived); }
    }
    pub fn read(&self, out: &mut [u8]) -> usize {
        let canon = self.flags.get()[3] & ICANON != 0;
        let mut r = self.ready.borrow_mut();
        let mut n = 0;
        while let Some(&c) = r.front() {
            // The end that comes right after what was asked for goes with it, or the next read would take it for the end of everything.
            if n == out.len() && !(canon && c == END) { break; }
            r.pop_front();
            if canon && c == END { break; }
            out[n] = if c == END { 0 } else { c as u8 };
            n += 1;
            if canon && c == b'\n' as u16 { break; }
        }
        self.taken();
        n
    }
    pub fn close(&self) {
        self.closed.set(true);
        up(&self.arrived);
        if let Some(p) = self.pty() {
            *p.queue.borrow_mut() = VecDeque::new();
            (*self.ready.borrow_mut(), *self.line.borrow_mut()) = (VecDeque::new(), Vec::new());
            up(&p.room);
        }
    }
    /// Keys arriving from the keyboard, or from the program that is one.
    pub fn input(&self, keys: &[u8]) {
        up(&self.arrived);
        let ([i, _, _, l], cc) = (self.flags.get(), self.cc.get());
        for &k in keys {
            let k = if k == b'\r' && i & ICRNL != 0 { b'\n' } else { k };
            if l & ISIG != 0 && k != 0 && (k == cc[0] || k == cc[1] || k == cc[10]) {
                // What was typed ahead was meant for the program that is being stopped.
                if l & NOFLSH == 0 { self.flush(); self.unprint(); } else { self.line.borrow_mut().clear(); }
                if l & ECHO != 0 { self.out(if k == cc[10] { b"^Z" } else if self.pty().is_none() { b"^C\r\n" } else if k == cc[0] { b"^C" } else { b"^\\" }, 0); }
                task::signal_group(self.pgrp.get(), if k == cc[0] { 2 } else if k == cc[1] { 3 } else { 20 }, crate::signal::Told::SYSTEM);
                continue;
            }
            if l & ICANON == 0 {
                self.ready.borrow_mut().push_back(k as u16);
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
                let mut r = self.ready.borrow_mut();
                r.extend(line.drain(..).map(u16::from));
                r.push_back(END);
            } else {
                // Letters without room are dropped whole, also when the rest of one comes later, but the end of the line is not: the reader waits for it.
                let more = k & 0xC0 == 0x80;
                if more && self.cut.get() { continue; }
                self.cut.set(k != b'\n' && line.len() + long(k) > LINE_MAX - 1);
                if self.cut.get() { continue; }
                line.push(k);
                if l & ECHO != 0 { self.write(&[k]); }
                if k == b'\n' { self.ready.borrow_mut().extend(line.drain(..).map(u16::from)); }
            }
        }
    }
}
/// How many bytes the letter has that begins with this one.
fn long(k: u8) -> usize { match k { 0xC0..0xE0 => 2, 0xE0..0xF0 => 3, 0xF0.. => 4, _ => 1 } }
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
/// The same, but not kept: for lines with a program's or a file's name, or a person's words. What is kept goes into a file, and from there
/// to the save disk.
pub struct Passing;
/// Where the log outlives a restart.
static KEPT: Global<Option<&'static mut Kept>> = Global::new(None);
/// What the start before this one left there, how long that is, how it ended (0: nothing was kept), and how many failed starts that makes.
static BEFORE: Global<([u8; kept::RING], usize, u32, u32)> = Global::new(([0; kept::RING], 0, 0, 0));
/// Call it before anything is logged or can go wrong. The loader's view of memory is enough.
pub fn keep(b: &BootInfo) {
    if b.kept_len != kept::LEN as u64 { return; }
    let k = unsafe { &mut *(mem::p2v(b.kept) as *mut Kept) };
    if k.sound() {
        let (text, len, end, early) = BEFORE.get();
        (*len, *end, *early) = (k.text(text), k.last, k.early);
        k.empty();
    } else { k.format(); }
    arch::flush(k as *const Kept as *const u8, kept::LEN);
    *KEPT.get() = Some(k);
}
/// Notes how far this start came, for the next one.
pub fn state(s: u32) {
    let Some(k) = KEPT.get() else { return };
    if k.state == s { return; }
    k.state = s;
    if s == kept::ON_PURPOSE { k.early = 0; }
    arch::flush(*k as *const Kept as *const u8, kept::LEN - kept::RING);
}
/// This start went well: the desktop has been up for a minute.
pub fn settled() {
    let Some(k) = KEPT.get() else { return };
    k.early = 0;
    arch::flush(*k as *const Kept as *const u8, kept::LEN - kept::RING);
}
/// How the start before this one ended, how many starts in a row failed with this one counted in, and what the last one said, if that was kept.
pub fn last_start() -> Option<(u32, u32, &'static [u8])> { let (text, len, end, early) = BEFORE.get(); (*end != 0).then(|| (*end, *early, &text[..*len])) }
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
        if let Some(k) = KEPT.get() {
            let from = (k.end % kept::RING as u64) as usize;
            for b in s.bytes() { k.add(b); }
            // At once, because someone may press the reset button: a sum without its bytes would make all of it worthless.
            let (at, len) = if from + s.len() <= kept::RING { (from, s.len()) } else { (0, kept::RING) };
            arch::flush(k.ring[at..].as_ptr(), len);
            arch::flush(*k as *const Kept as *const u8, kept::LEN - kept::RING);
        }
        Passing.write_str(s)
    }
}
impl core::fmt::Write for Passing {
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
/// For a line that must not be kept over a restart; see `Passing`.
#[macro_export]
macro_rules! log_passing { ($($a:tt)*) => {{ use core::fmt::Write; let _ = writeln!($crate::tty::Passing, $($a)*); }} }
