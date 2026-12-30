//! Keyboard and mouse, plus the virtual computer's absolute pointer when it offers one.
use crate::{arch::{self, Global, inb, outb}, keys, settings};
use core::arch::asm;

const N: usize = 1024;
/// What came in, in the order in which it came: a click that overtakes the key before it does something else than the person meant.
#[derive(Clone, Copy)]
enum In { /** and whether it is from the mouse */ Byte(u8, bool), /** from the virtual computer's pointer, and whether it only says a new place */ Pointer([u32; 4], bool) }
/// `n`: how far the mouse is in a message; `keep`: whether this one is kept. `held`: the buttons in the pointer's last message.
struct Ring { buf: [In; N], r: usize, w: usize, n: usize, keep: bool, held: u32 }
static RING: Global<Ring> = Global::new(Ring { buf: [In::Byte(0, false); N], r: 0, w: 0, n: 0, keep: false, held: 0 });
static VMMOUSE: Global<bool> = Global::new(false);

impl Ring {
    /// Whether to keep this byte from the mouse. Half the room is for keys. A message is kept whole or not at all, because what is left of one
    /// would be read as the start of the next.
    fn keeps(&mut self, b: u8) -> bool {
        if *VMMOUSE.get() { return false; } // `poll` asks for that pointer elsewhere
        if self.n == 0 {
            if b & 8 == 0 { return false; } // out of step: wait for the start of a message
            self.keep = self.room();
            TOOK.get().lost += !self.keep as u64;
        }
        self.n = (self.n + 1) % if WHEEL.get().0 { 4 } else { 3 };
        self.keep
    }
    /// Whether there is room for more from a mouse.
    fn room(&self) -> bool { (self.w + N - self.r) % N < N / 2 }
    /// While there is little room, a movement takes the place of the movement before it. So a click still comes in its order, however far the mouse went first.
    /// Never the place of a press or a release: those count where they happened.
    fn point(&mut self, m: [u32; 4]) {
        let held = m[0] & 0x38;
        // A place, not a way, no wheel, and the same buttons as before.
        let only = m[0] & 0x1_0000 == 0 && m[3] == 0 && held == self.held;
        self.held = held;
        if only && !self.room() && let In::Pointer(last, true) = &mut self.buf[(self.w + N - 1) % N] { *last = m; } else { self.put(In::Pointer(m, only)); }
    }
    fn put(&mut self, i: In) { if (self.w + 1) % N != self.r { self.buf[self.w] = i; self.w = (self.w + 1) % N; } else { TOOK.get().lost += 1; } }
}
/// Called from the tick: moves what waits into our own queue. Keys first: which of what was typed and clicked between two of these came first, nobody
/// can say any more. The tick isn't served in the middle of a system call, so that can be as long as the longest one.
pub fn poll() {
    let q = RING.get();
    for _ in 0..32 {
        let s = inb(0x64);
        if s & 1 == 0 || s == 0xFF { break; }
        let (b, mouse) = (inb(0x60), s & 0x20 != 0);
        crate::random::moment();
        if mouse && !q.keeps(b) { continue; }
        q.put(In::Byte(b, mouse));
    }
    // The last places are for keys. What there is no room for stays with the virtual computer, which has some of its own.
    while *VMMOUSE.get() && (q.w + N - q.r) % N < N - 64 {
        let n = vmware(40, 0)[0];
        if n >> 16 == 0xFFFF { vmware(41, 0x4541_4552); vmware(41, 0x5342_4152); break; }
        if n & 0xFFFF < 4 { break; }
        q.point(vmware(39, 4));
    }
}
/// For the loop of a driver that waits for its device on the spot. The keyboard itself keeps only a few keys, and asking it costs far more
/// than a turn of such a loop, so this does it once a millisecond.
pub fn listen() {
    static NEXT: Global<u64> = Global::new(0);
    let now = arch::now_ns();
    if now >= *NEXT.get() { poll(); *NEXT.get() = now + 1_000_000; }
}
/// A key that has just gone down (true) or up, for a kernel that has crashed: it asks the keyboard itself, because nothing else runs any
/// more. What comes before a longer code looks like letting go of a key there isn't.
pub fn raw() -> Option<(u8, bool)> {
    let s = inb(0x64);
    if s & 1 == 0 || s == 0xFF { return None; }
    let b = inb(0x60);
    (s & 0x20 == 0 && b & 0x7F != 0).then_some((b & 0x7F, b < 0x80))
}
/// What `event` has handed on since the start, for whoever asks from outside (101). `moves`: messages with another place than the last. `lost`: what there was no room for.
#[derive(Clone, Copy)]
pub struct Took { pub moves: u64, pub downs: u64, pub ups: u64, pub wheels: u64, pub keys: u64, pub lost: u64, place: (bool, i32, i32), held: u8 }
impl Took {
    pub fn all(&self) -> u64 { self.moves + self.downs + self.ups + self.wheels + self.keys }
    fn mouse(&mut self, abs: bool, x: i32, y: i32, buttons: u8, wheel: i32) {
        self.moves += if abs { (self.place != (abs, x, y)) as u64 } else { (x != 0 || y != 0) as u64 };
        self.downs += (buttons & !self.held).count_ones() as u64;
        self.ups += (self.held & !buttons).count_ones() as u64;
        self.wheels += (wheel != 0) as u64;
        (self.place, self.held) = ((abs, x, y), buttons);
    }
}
static TOOK: Global<Took> = Global::new(Took { moves: 0, downs: 0, ups: 0, wheels: 0, keys: 0, lost: 0, place: (true, -1, -1), held: 0 });
pub fn took() -> Took { *TOOK.get() }
/// Which press is lost on purpose; 0: none.
static LOSE: Global<u64> = Global::new(0);
pub fn lose(n: u64) { *LOSE.get() = n; }
/// Whether something was typed or clicked that nobody has asked for yet: here, at the keyboard, or with the virtual computer.
pub fn waits() -> bool {
    let (q, s) = (RING.get(), inb(0x64));
    q.r != q.w || s & 1 != 0 && s != 0xFF || *VMMOUSE.get() && vmware(40, 0)[0] & 0xFFFF >= 4
}
fn next() -> Option<In> { let q = RING.get(); if q.r == q.w { return None; } let v = q.buf[q.r]; q.r = (q.r + 1) % N; Some(v) }
fn ready() { for _ in 0..100_000 { if inb(0x64) & 2 == 0 { break; } } }
fn cmd(c: u8) { ready(); outb(0x64, c); }
fn data(c: u8) { ready(); outb(0x60, c); }
fn reply() -> u8 { for _ in 0..200_000 { if inb(0x64) & 1 != 0 { return inb(0x60); } } 0 }
fn mouse(c: u8) { cmd(0xD4); data(c); reply(); }

fn vmware(cmd: u32, arg: u32) -> [u32; 4] {
    let (mut a, mut b, mut c, mut d) = (0x564D_5868u32, arg as u64, cmd, 0x5658u32);
    unsafe { asm!("xchg {t}, rbx", "in eax, dx", "xchg {t}, rbx", t = inout(reg) b, inout("eax") a, inout("ecx") c, inout("edx") d,
        // The interface rewrites these two as well.
        out("rsi") _, out("rdi") _) };
    [a, b as u32, c, d]
}
pub fn init() {
    for _ in 0..64 { if inb(0x64) & 1 == 0 { break; } inb(0x60); }
    // The disks came first, and what was heard while waiting for them wasn't meant for AXIOM either.
    let q = RING.get();
    (q.r, q.n) = (q.w, 0);
    cmd(0xAE);
    cmd(0xA8);
    cmd(0x20);
    let c = reply();
    cmd(0x60);
    data(c & !0x33 | 0x40);
    mouse(0xF6);
    for r in [200, 100, 80] { mouse(0xF3); mouse(r); } // asks for the scroll wheel
    mouse(0xF2);
    WHEEL.get().0 = reply() == 3;
    mouse(0xF4);
    if vmware(10, 0)[1] == 0x564D_5868 {
        vmware(41, 0x4541_4552);
        if vmware(40, 0)[0] & 0xFFFF != 0 { vmware(39, 1); }
        vmware(41, 0x5342_4152);
        *VMMOUSE.get() = true;
    }
}
static WHEEL: Global<(bool,)> = Global::new((false,));

#[derive(Clone, Copy, Default)]
/// `ctrl` and `alt` are up for a key whose character came from the third level: it is text. `third`: right Alt is down, on a layout where that isn't Alt.
pub struct Key { pub code: u8, pub ch: char, pub down: bool, pub ctrl: bool, pub alt: bool, pub shift: bool, pub third: bool, pub caps: bool, pub layout: u8 }
pub enum Event { Key(Key), /** x, y in 0..=65535 or a movement; buttons; wheel */ Mouse { abs: bool, x: i32, y: i32, buttons: u8, wheel: i32 } }
/// The left and the right one of each are kept by themselves. What right Alt means is asked at every key, or a new layout would leave it stuck.
struct State { ext: bool, shift: [bool; 2], ctrl: [bool; 2], alt: [bool; 2], caps: bool, pkt: [u8; 4], n: usize }
static STATE: Global<State> = Global::new(State { ext: false, shift: [false; 2], ctrl: [false; 2], alt: [false; 2], caps: false, pkt: [0; 4], n: 0 });
// Codes for keys without a character: the set-1 scan code with the top bit set.
pub const UP: u8 = 0xC8; pub const DOWN: u8 = 0xD0; pub const LEFT: u8 = 0xCB; pub const RIGHT: u8 = 0xCD;
pub const HOME: u8 = 0xC7; pub const END: u8 = 0xCF; pub const PGUP: u8 = 0xC9; pub const PGDN: u8 = 0xD1; pub const DEL: u8 = 0xD3; pub const INS: u8 = 0xD2;

pub fn event() -> Option<Event> {
    poll();
    let s = STATE.get();
    while let Some(i) = next() {
        let (b, aux) = match i {
            In::Byte(b, aux) => (b, aux),
            In::Pointer([s, x, y, z], _) => {
                let b = (s >> 5 & 1 | s >> 3 & 2 | s >> 1 & 4) as u8;
                let t = TOOK.get();
                if *LOSE.get() != 0 && b & !t.held != 0 && t.downs + 1 == *LOSE.get() { *LOSE.get() = 0; continue; }
                t.mouse(s >> 16 & 1 == 0, x as i32, y as i32, b, z as i32);
                return Some(Event::Mouse { abs: s >> 16 & 1 == 0, x: x as i32, y: y as i32, buttons: b, wheel: z as i32 });
            }
        };
        if aux {
            s.pkt[s.n] = b;
            s.n += 1;
            if s.n < if WHEEL.get().0 { 4 } else { 3 } { continue; }
            s.n = 0;
            let p = s.pkt;
            let (x, y) = (p[1] as i32 - ((p[0] as i32) << 4 & 256), p[2] as i32 - ((p[0] as i32) << 3 & 256));
            let wheel = if WHEEL.get().0 { p[3] as i8 as i32 } else { 0 };
            TOOK.get().mouse(false, x, -y, p[0] & 7, wheel);
            return Some(Event::Mouse { abs: false, x, y: -y, buttons: p[0] & 7, wheel });
        }
        if b == 0xE0 { s.ext = true; continue; }
        if b == 0xE1 || b == 0xFA { continue; }
        let (down, c, ext) = (b & 0x80 == 0, b & 0x7F, core::mem::take(&mut s.ext));
        match c {
            // With E0 first it is no Shift, but comes with some other keys.
            0x2A | 0x36 => { if !ext { s.shift[(c == 0x36) as usize] = down; } }
            0x1D => s.ctrl[ext as usize] = down,
            0x38 => s.alt[ext as usize] = down,
            0x3A => if down { s.caps = !s.caps },
            _ => {}
        }
        let (layout, code) = (settings::layout(), if ext { c | 0x80 } else { c });
        let third = s.alt[1] && keys::has_third(layout);
        let h = keys::Held { shift: s.shift != [false; 2], ctrl: s.ctrl != [false; 2], alt: s.alt[0] || s.alt[1] && !third, third, caps: s.caps };
        let (ch, text) = keys::gives(layout, code, h);
        TOOK.get().keys += 1;
        return Some(Event::Key(Key { code, ch, down, ctrl: h.ctrl && !text, alt: h.alt && !text, shift: h.shift, third, caps: h.caps, layout }));
    }
    None
}
