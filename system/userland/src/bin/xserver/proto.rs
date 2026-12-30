//! The X11 protocol's bytes: reading what a program sent, where nothing may be believed, and writing answers, events
//! and errors. Written from "X Window System Protocol", version 11.

/// The server's own numbers. Those a program may give out begin at `RANGE`.
pub const ROOT: u32 = 0x10;
pub const COLOURS: u32 = 0x11;
pub const VISUAL: u32 = 0x12;
/// The window that says a window manager is there.
pub const MANAGER: u32 = 0x13;
/// The window that asks programs what they copied, and answers for everybody else.
pub const COPIER: u32 = 0x14;
pub const RANGE: u32 = 0x20_0000;
/// The longest request, in bytes.
pub const LONGEST: usize = 16 << 20;
/// The requests of the extensions BIG-REQUESTS, XInputExtension, XFIXES, RANDR, XKEYBOARD and Present, and the first events of those that have some.
pub const BIG: u8 = 128;
pub const XI: u8 = 129;
pub const FIXES: u8 = 130;
pub const RANDR: u8 = 131;
pub const XKB: u8 = 132;
pub const PRESENT: u8 = 133;
pub const FIXED: u8 = 81;
pub const KEYED: u8 = 85;
pub const TURNED: u8 = 89;

// Errors, by the protocol's numbers.
pub const REQUEST: u8 = 1;
pub const VALUE: u8 = 2;
pub const WINDOW: u8 = 3;
pub const PIXMAP: u8 = 4;
pub const ATOM: u8 = 5;
pub const FONT: u8 = 7;
pub const MATCH: u8 = 8;
pub const DRAWABLE: u8 = 9;
pub const ACCESS: u8 = 10;
pub const ALLOC: u8 = 11;
pub const COLORMAP: u8 = 12;
pub const CONTEXT: u8 = 13;
pub const CHOICE: u8 = 14;
pub const NAME: u8 = 15;
pub const LENGTH: u8 = 16;
pub const MISSING: u8 = 17;
/// XInput's own: there is no such device.
pub const DEVICE: u8 = 128;
/// XFIXES' own: there is no such region. Nothing here says so.
pub const REGION: u8 = 133;
/// XKEYBOARD's own: there is no such keyboard. And the first of RANDR's: no such output, then no such thing that shows it, no such size.
pub const NO_KEYBOARD: u8 = 137;
pub const NO_SCREEN: u8 = 140;

// Names that have a number in the protocol itself.
pub const PRIMARY: u32 = 1;
pub const ATOM_ATOM: u32 = 4;
pub const INTEGER: u32 = 19;
pub const STRING: u32 = 31;

/// What went wrong: the error's number and the value it is about.
pub type No = (u8, u32);
pub type Res<T = ()> = Result<T, No>;

/// Reads a request from its start. Asking for more than there is gives the error "wrong length".
#[derive(Clone, Copy)]
pub struct R<'a>(pub &'a [u8]);
impl<'a> R<'a> {
    pub fn take(&mut self, n: usize) -> Res<&'a [u8]> { let (a, b) = self.0.split_at_checked(n).ok_or((LENGTH, 0))?; self.0 = b; Ok(a) }
    fn first<const N: usize>(&mut self) -> Res<[u8; N]> { let (a, b) = self.0.split_first_chunk().ok_or((LENGTH, 0))?; self.0 = b; Ok(*a) }
    pub fn u8(&mut self) -> Res<u8> { Ok(self.first::<1>()?[0]) }
    pub fn u16(&mut self) -> Res<u16> { self.first().map(u16::from_le_bytes) }
    pub fn u32(&mut self) -> Res<u32> { self.first().map(u32::from_le_bytes) }
    /// A place or a distance.
    pub fn i(&mut self) -> Res<i32> { self.first().map(|b| i16::from_le_bytes(b) as i32) }
    /// A width or a height.
    pub fn n(&mut self) -> Res<i32> { self.u16().map(|v| v as i32) }
    /// All that is left, as groups of numbers. Bytes that make no whole group are a wrong length.
    pub fn all<const N: usize>(self) -> Res<impl ExactSizeIterator<Item = [i32; N]> + 'a> {
        if self.0.len() % (2 * N) != 0 { return Err((LENGTH, 0)); }
        Ok(self.0.chunks_exact(2 * N).map(|c| std::array::from_fn(|i| c.get(2 * i..2 * i + 2).map_or(0, |b| i16::from_le_bytes([b[0], b[1]]) as i32))))
    }
}
/// The values that follow a mask: one for each bit that is set.
pub fn values(r: &mut R, mask: u32) -> Res<Vec<(u32, u32)>> { (0..32).filter(|b| mask >> b & 1 == 1).map(|b| Ok((b, r.u32()?))).collect() }

/// Writes numbers one after the other.
#[derive(Default)]
pub struct W(pub Vec<u8>);
impl W {
    pub fn b(mut self, v: &[u8]) -> W { self.0.extend_from_slice(v); self }
    pub fn u8(self, v: u8) -> W { self.b(&[v]) }
    pub fn h(self, v: i32) -> W { self.b(&(v as u16).to_le_bytes()) }
    pub fn w(self, v: u32) -> W { self.b(&v.to_le_bytes()) }
    pub fn zeros(mut self, n: usize) -> W { self.0.resize(self.0.len() + n, 0); self }
    pub fn pad(mut self) -> W { self.0.resize(self.0.len().next_multiple_of(4), 0); self }
}
/// An answer: the byte after its kind, and all that comes after the first 8 bytes.
pub fn reply(d: u8, body: W) -> Vec<u8> {
    let body = body.pad().0;
    let n = (body.len().saturating_sub(24) / 4) as u32;
    let mut v = W(Vec::with_capacity(body.len() + 32)).b(&[1, d, 0, 0]).w(n).b(&body).0;
    if v.len() < 32 { v.resize(32, 0); }
    v
}
/// An event: its kind, the byte after that, and up to 28 bytes.
pub fn event(kind: u8, d: u8, body: W) -> [u8; 32] {
    let mut e = [0; 32];
    (e[0], e[1]) = (kind, d);
    let k = body.0.len().min(28);
    e[4..4 + k].copy_from_slice(&body.0[..k]);
    e
}
pub fn error((code, about): No, op: u8, minor: u16) -> [u8; 32] {
    let mut e = event(0, code, W::default().w(about).h(minor as i32));
    e[10] = op;
    e
}

/// In millimetres the screen has the size it would have at 96 dots an inch.
pub fn mm(n: i32) -> i32 { (n * 254 + 480) / 960 }

pub enum Hello { More, No(Vec<u8>), Yes(usize) }
/// What a program says first. Which name it gives and how it proves it isn't looked at.
pub fn hello(b: &[u8]) -> Hello {
    let Some(h) = b.first_chunk::<12>() else { return Hello::More };
    let no = |big: bool, why: &str| {
        let n = why.len().next_multiple_of(4);
        let two = |v: u16| if big { v.to_be_bytes() } else { v.to_le_bytes() };
        Hello::No(W::default().b(&[0, why.len() as u8]).b(&two(11)).b(&two(0)).b(&two(n as u16 / 4)).b(why.as_bytes()).pad().0)
    };
    match h[0] { b'l' => {} b'B' => return no(true, "big-endian programs are not supported"), _ => return no(false, "this isn't X11") }
    if h[2..4] != [11, 0] { return no(false, "only version 11 is spoken here"); }
    let n = |i: usize| (u16::from_le_bytes([h[i], h[i + 1]]) as usize).next_multiple_of(4);
    let all = 12 + n(6) + n(8);
    if b.len() < all { Hello::More } else { Hello::Yes(all) }
}
/// The answer to it: what there is to draw on. `base` begins the program's own numbers.
pub fn welcome(base: u32, (w, h): (u16, u16)) -> Vec<u8> {
    let v = W::default().w(1).w(base).w(RANGE - 1).w(0).h(5).h(65535).b(&[1, 3, 0, 0, 32, 32, 8, 255]).w(0).b(b"AXIOM").pad();
    let v = [(1, 1), (24, 32), (32, 32)].iter().fold(v, |v, (d, b)| v.b(&[*d, *b, 32, 0, 0, 0, 0, 0]));
    let v = v.w(ROOT).w(COLOURS).w(0xFFFFFF).w(0).w(0).h(w as i32).h(h as i32).h(mm(w as i32)).h(mm(h as i32)).h(1).h(1).w(VISUAL).b(&[0, 0, 24, 3]);
    let v = v.b(&[24, 0]).h(1).w(0).w(VISUAL).b(&[4, 8]).h(256).w(0xFF0000).w(0xFF00).w(0xFF).w(0);
    let v = [1, 32].iter().fold(v, |v, d| v.b(&[*d, 0]).h(0).w(0));
    let n = v.0.len() as i32 / 4;
    W::default().b(&[1, 0]).h(11).h(0).h(n).b(&v.0).0
}
