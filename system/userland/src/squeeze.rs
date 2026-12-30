//! Decompressors: gzip and zlib (RFC 1950 to 1952), xz (the .xz file format, with LZMA2) and zstd (RFC 8878). Input is downloaded and hostile until read. Nothing here makes a system call,
//! panics, or takes memory because a file states a size: what was written so far is the window, and `limit` bounds it.

/// The answer when there is more than `limit`.
pub const BIG: &str = "it holds more than there is room for";
const CUT: &str = "it ends too early";
const BAD: &str = "its packed data makes no sense";
const SUM: &str = "its checksum doesn't fit";

type Out = Result<Vec<u8>, &'static str>;

const fn table32(poly: u32) -> [[u32; 256]; 8] {
    let mut t = [[0; 256]; 8];
    let mut i = 0;
    while i < 256 { let (mut c, mut k) = (i as u32, 0); while k < 8 { c = if c & 1 == 1 { c >> 1 ^ poly } else { c >> 1 }; k += 1; } t[0][i] = c; i += 1; }
    let mut i = 256;
    while i < 2048 { let c = t[i / 256 - 1][i % 256]; t[i / 256][i % 256] = c >> 8 ^ t[0][c as usize & 255]; i += 1; }
    t
}
static T32: [[u32; 256]; 8] = table32(0xEDB8_8320);
pub fn crc32(b: &[u8]) -> u32 {
    let mut c = !0u32;
    let mut eights = b.chunks_exact(8);
    for e in &mut eights {
        let x = u64::from_le_bytes(e.try_into().unwrap()) ^ c as u64;
        c = (0..8).fold(0, |a, i| a ^ T32[7 - i][(x >> (i * 8)) as usize & 255]);
    }
    for b in eights.remainder() { c = c >> 8 ^ T32[0][(c as u8 ^ b) as usize]; }
    !c
}

/// SHA-256, which comes from whoever calls: nothing is imported here.
pub type Sha256 = fn(&[u8]) -> [u8; 32];

/// Repeats `len` bytes from `back` bytes ago. What is repeated may reach into what is being written. `start` is where this
/// stream's own output begins: it can't reach further back.
fn again(out: &mut Vec<u8>, start: usize, back: usize, len: usize, limit: usize) -> Result<(), &'static str> {
    if back == 0 || back > out.len() - start { return Err(BAD); }
    if len > limit - out.len() { return Err(BIG); }
    let from = out.len() - back;
    let mut left = len;
    while left > 0 { let n = left.min(out.len() - from); out.extend_from_within(from..from + n); left -= n; }
    Ok(())
}
fn copy(out: &mut Vec<u8>, b: &[u8], limit: usize) -> Result<(), &'static str> {
    if b.len() > limit - out.len() { return Err(BIG); }
    out.extend_from_slice(b);
    Ok(())
}

// ---- gzip ----

/// Bits from the low end of each byte on. `more`: the pieces that follow this one, when a file has it in several.
struct Bits<'a, 'm> { b: &'a [u8], at: usize, hold: u64, n: u32, more: &'m mut dyn Iterator<Item = &'a [u8]> }
impl<'a, 'm> Bits<'a, 'm> {
    fn new(b: &'a [u8], more: &'m mut dyn Iterator<Item = &'a [u8]>) -> Bits<'a, 'm> { Bits { b, at: 0, hold: 0, n: 0, more } }
    fn fill(&mut self) {
        loop {
            while self.n <= 56 && self.at < self.b.len() { self.hold |= (self.b[self.at] as u64) << self.n; self.at += 1; self.n += 8; }
            if self.n > 56 || !self.further() { return; }
        }
    }
    /// Goes on to the next piece, if there is one.
    fn further(&mut self) -> bool { let Some(b) = self.more.next() else { return false }; (self.b, self.at) = (b, 0); true }
    /// Whole bytes that aren't packed, as they are.
    fn plain(&mut self, mut n: usize, out: &mut Vec<u8>, limit: usize) -> Result<(), &'static str> {
        // Some were read ahead.
        while n > 0 && self.n > 0 { copy(out, &[self.hold as u8], limit)?; (self.hold, self.n, n) = (self.hold >> 8, self.n - 8, n - 1); }
        while n > 0 {
            if self.at == self.b.len() && !self.further() { return Err(CUT); }
            let k = n.min(self.b.len() - self.at);
            copy(out, &self.b[self.at..self.at + k], limit)?;
            (self.at, n) = (self.at + k, n - k);
        }
        Ok(())
    }
    /// Beyond the end there are zeros; `skip` notices.
    fn skip(&mut self, n: u32) -> Result<(), &'static str> { if n > self.n { return Err(CUT); } self.hold >>= n; self.n -= n; Ok(()) }
    /// At most 32.
    fn take(&mut self, n: u32) -> Result<usize, &'static str> { if self.n < n { self.fill(); } let v = self.hold & ((1 << n) - 1); self.skip(n)?; Ok(v as usize) }
}
const QUICK: u32 = 10;
/// Codes of up to 15 bits. `quick` answers the short ones: the sign and 4 bits of length, 0 for "look the slow way".
struct Codes { quick: [u16; 1 << QUICK], count: [u16; 16], signs: Vec<u16> }
impl Codes {
    fn new(lens: &[u8]) -> Result<Codes, &'static str> {
        let mut c = Codes { quick: [0; 1 << QUICK], count: [0; 16], signs: Vec::new() };
        for l in lens { c.count[*l as usize] += 1; }
        c.count[0] = 0;
        let (mut left, mut at, mut code, mut next) = (1i32, [0u16; 16], 0u32, [0u32; 16]);
        for l in 1..16 {
            left = left * 2 - c.count[l] as i32;
            if left < 0 { return Err(BAD); }
            code = (code + c.count[l - 1] as u32) << 1;
            next[l] = code;
            if l < 15 { at[l + 1] = at[l] + c.count[l]; }
        }
        c.signs = vec![0; lens.len()];
        for (s, l) in lens.iter().enumerate().filter(|l| *l.1 > 0) {
            let l = *l as usize;
            c.signs[at[l] as usize] = s as u16;
            at[l] += 1;
            if l as u32 <= QUICK {
                let mut i = (next[l].reverse_bits() >> (32 - l)) as usize;
                while i < 1 << QUICK { c.quick[i] = (s as u16) << 4 | l as u16; i += 1 << l; }
            }
            next[l] += 1;
        }
        Ok(c)
    }
    fn next(&self, b: &mut Bits) -> Result<usize, &'static str> {
        if b.n < 15 { b.fill(); }
        let q = self.quick[b.hold as usize & ((1 << QUICK) - 1)];
        if q != 0 { b.skip(q as u32 & 15)?; return Ok(q as usize >> 4); }
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for l in 1..16 {
            code |= (b.hold >> (l - 1)) as i32 & 1;
            let n = self.count[l] as i32;
            if code - n < first { b.skip(l as u32)?; return Ok(self.signs[(index + code - first) as usize] as usize); }
            index += n;
            first = (first + n) << 1;
            code <<= 1;
        }
        Err(if b.n < 15 { CUT } else { BAD })
    }
}
/// What a length or a distance starts at, and how many more bits say the rest.
const LENGTHS: [(u16, u8); 29] = [(3, 0), (4, 0), (5, 0), (6, 0), (7, 0), (8, 0), (9, 0), (10, 0), (11, 1), (13, 1), (15, 1), (17, 1), (19, 2), (23, 2), (27, 2), (31, 2),
    (35, 3), (43, 3), (51, 3), (59, 3), (67, 4), (83, 4), (99, 4), (115, 4), (131, 5), (163, 5), (195, 5), (227, 5), (258, 0)];
const BACKS: [(u16, u8); 30] = [(1, 0), (2, 0), (3, 0), (4, 0), (5, 1), (7, 1), (9, 2), (13, 2), (17, 3), (25, 3), (33, 4), (49, 4), (65, 5), (97, 5), (129, 6), (193, 6),
    (257, 7), (385, 7), (513, 8), (769, 8), (1025, 9), (1537, 9), (2049, 10), (3073, 10), (4097, 11), (6145, 11), (8193, 12), (12289, 12), (16385, 13), (24577, 13)];

/// Adds what is packed at the start of `input` to `out`, and says how many bytes that took.
fn inflate(input: &[u8], out: &mut Vec<u8>, limit: usize) -> Result<usize, &'static str> {
    let mut none = std::iter::empty();
    let mut b = Bits::new(input, &mut none);
    blocks(&mut b, out, limit, usize::MAX, usize::MAX, &mut |_| true)?;
    Ok(b.at - b.n as usize / 8)
}
/// The same for a file that has it in several pieces, with zlib's wrapping, and without keeping what comes out: `to` gets it bit by bit, also what came before a mistake, and says whether it wants more.
/// The sum at the end isn't looked at: whoever has pieces has sums of them. The pieces are asked for one after another, because there can be millions.
pub fn zlib_in_parts<'a>(pieces: &mut dyn Iterator<Item = &'a [u8]>, to: &mut dyn FnMut(&[u8]) -> bool) -> Result<(), &'static str> {
    let (mut b, mut out, mut told) = (Bits::new(&[], pieces), Vec::with_capacity(PART + (1 << 16)), 0);
    zlib([b.take(8)? as u8, b.take(8)? as u8])?;
    let r = blocks(&mut b, &mut out, usize::MAX, PART, OWN, &mut |o| {
        if !to(&o[told..]) { return false; }
        // Nothing reaches further back than this.
        o.drain(..o.len() - BACK);
        told = BACK;
        true
    });
    // Whoever has enough doesn't care how it goes on.
    if r != Err(ENOUGH) && !to(&out[told..]) { return Ok(()); }
    if r == Err(ENOUGH) { Ok(()) } else { r }
}
/// How much is handed on at once, and how far back something may be repeated from.
const PART: usize = 1 << 17;
const BACK: usize = 1 << 15;
const ENOUGH: &str = "it isn't needed";
/// The most blocks with codes of their own in a picture. Each costs a microsecond or two, however little is in it, and packers begin one after thousands of signs.
const OWN: usize = 1_000_000;
/// Calls `full` whenever `out` has `mark` bytes, and stops when that says no. `most`: how many blocks may bring their own codes.
fn blocks(b: &mut Bits, out: &mut Vec<u8>, limit: usize, mark: usize, mut most: usize, full: &mut dyn FnMut(&mut Vec<u8>) -> bool) -> Result<(), &'static str> {
    let start = out.len();
    // The codes that are always the same are made once: a megabyte can ask for them 800,000 times.
    let mut fixed = None;
    loop {
        let last = b.take(1)? == 1;
        let own;
        let (signs, backs) = match b.take(2)? {
            0 => {
                b.skip(b.n % 8)?;
                let (n, m) = (b.take(16)?, b.take(16)?);
                if n ^ m != 0xFFFF { return Err(BAD); }
                b.plain(n, out, limit)?;
                if out.len() >= mark && !full(out) { return Err(ENOUGH); }
                if last { break; }
                continue;
            }
            1 => {
                if fixed.is_none() { let mut l = [8; 288]; l[144..256].fill(9); l[256..280].fill(7); fixed = Some((Codes::new(&l)?, Codes::new(&[5; 30])?)); }
                fixed.as_ref().ok_or(BAD)?
            }
            2 => {
                most = most.checked_sub(1).ok_or(BIG)?;
                let (n, m, k) = (b.take(5)? + 257, b.take(5)? + 1, b.take(4)? + 4);
                if n > 286 || m > 30 { return Err(BAD); }
                let mut l = [0; 19];
                for i in &[16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15][..k] { l[*i] = b.take(3)? as u8; }
                let (c, mut all) = (Codes::new(&l)?, Vec::with_capacity(320));
                while all.len() < n + m {
                    let (v, times) = match c.next(b)? { 16 => (*all.last().ok_or(BAD)?, 3 + b.take(2)?), 17 => (0, 3 + b.take(3)?), 18 => (0, 11 + b.take(7)?), v => (v as u8, 1) };
                    all.resize(all.len() + times, v);
                }
                if all.len() > n + m || all[256] == 0 { return Err(BAD); }
                own = (Codes::new(&all[..n])?, Codes::new(&all[n..])?);
                &own
            }
            _ => return Err(BAD),
        };
        loop {
            if out.len() >= mark && !full(out) { return Err(ENOUGH); }
            match signs.next(b)? {
                s @ 0..256 => { if out.len() >= limit { return Err(BIG); } out.push(s as u8); }
                256 => break,
                s => {
                    let (l, e) = *LENGTHS.get(s - 257).ok_or(BAD)?;
                    let l = l as usize + b.take(e as u32)?;
                    let (d, e) = *BACKS.get(backs.next(b)?).ok_or(BAD)?;
                    let d = d as usize + b.take(e as u32)?;
                    again(out, start, d, l, limit)?;
                }
            }
        }
        if last { break; }
    }
    Ok(())
}
pub fn gunzip(input: &[u8], limit: usize) -> Out {
    let (mut out, mut b) = (Vec::new(), input);
    loop {
        let h = b.get(..10).ok_or(CUT)?;
        if h[..3] != [0x1F, 0x8B, 8] || h[3] & 0xE0 != 0 { return Err("it isn't packed with gzip"); }
        let mut at = 10;
        if h[3] & 4 != 0 { let n = b.get(at..at + 2).ok_or(CUT)?; at += 2 + u16::from_le_bytes([n[0], n[1]]) as usize; }
        // A name and a remark, each up to a zero.
        for bit in [8, 16] { if h[3] & bit != 0 { at += b.get(at..).and_then(|r| r.iter().position(|c| *c == 0)).ok_or(CUT)? + 1; } }
        if h[3] & 2 != 0 { at += 2; }
        let start = out.len();
        at += inflate(b.get(at..).ok_or(CUT)?, &mut out, limit)?;
        let end = b.get(at..at + 8).ok_or(CUT)?;
        if end[..4] != crc32(&out[start..]).to_le_bytes() || end[4..] != ((out.len() - start) as u32).to_le_bytes() { return Err(SUM); }
        b = &b[at + 8..];
        // Tapes are filled up with zeros.
        if b.iter().all(|c| *c == 0) { return Ok(out); }
    }
}

fn zlib(h: [u8; 2]) -> Result<(), &'static str> { if h[0] & 15 != 8 || h[0] >> 4 > 7 || (h[0] as u32 * 256 + h[1] as u32) % 31 != 0 || h[1] & 32 != 0 { Err("it isn't packed with zlib") } else { Ok(()) } }
/// The same with zlib's wrapping (RFC 1950), which SquashFS calls gzip. Nothing may follow.
pub fn unzlib(input: &[u8], limit: usize) -> Out {
    zlib(*input.first_chunk().ok_or(CUT)?)?;
    let mut out = Vec::new();
    let end = 2 + inflate(&input[2..], &mut out, limit)?;
    let sum = input.get(end..end + 4).ok_or(CUT)?;
    if input.len() != end + 4 { return Err(BAD); }
    // Adler-32. After 5,552 bytes the numbers could get too large.
    let (mut a, mut b) = (1u32, 0u32);
    for c in out.chunks(5552) { for x in c { a += *x as u32; b += a; } (a, b) = (a % 65521, b % 65521); }
    if (b << 16 | a).to_be_bytes() != *sum { return Err(SUM); }
    Ok(out)
}

// ---- xz: LZMA2 in blocks, each with a checksum, and a list of the blocks at the end ----

pub const KIND: &str = "it uses a kind of checksum AXIOM doesn't have";
pub const FILTER: &str = "it uses a filter AXIOM doesn't have";

const T64: [u64; 256] = {
    let (mut t, mut i) = ([0; 256], 0);
    while i < 256 { let (mut c, mut k) = (i as u64, 0); while k < 8 { c = if c & 1 == 1 { c >> 1 ^ 0xC96C_5795_D787_0F42 } else { c >> 1 }; k += 1; } t[i] = c; i += 1; }
    t
};
fn crc64(b: &[u8]) -> u64 { !b.iter().fold(!0, |c, b| c >> 8 ^ T64[(c as u8 ^ b) as usize]) }
fn u32_at(b: &[u8], at: usize) -> Result<u32, &'static str> { Ok(u32::from_le_bytes(b.get(at..at.checked_add(4).ok_or(CUT)?).ok_or(CUT)?.try_into().unwrap())) }
/// Seven bits a byte, the lowest first, at most nine bytes.
fn varint(b: &[u8], at: &mut usize) -> Result<u64, &'static str> {
    let mut v = 0;
    for i in 0..9 {
        let c = *b.get(*at).ok_or(CUT)?;
        *at += 1;
        v |= (c as u64 & 0x7F) << (i * 7);
        if c < 0x80 { return if c == 0 && i > 0 { Err(BAD) } else { Ok(v) }; }
    }
    Err(BAD)
}

/// Tells one bit after the other, each with a guess of how likely a 0 is. Beyond the end there are zeros; the end of a chunk notices.
struct Range<'a> { b: &'a [u8], at: usize, range: u32, code: u32 }
impl Range<'_> {
    fn settle(&mut self) { if self.range < 1 << 24 { self.range <<= 8; self.code = self.code << 8 | self.b.get(self.at).copied().unwrap_or(0) as u32; self.at += 1; } }
    fn bit(&mut self, p: &mut u16) -> usize {
        self.settle();
        let bound = (self.range >> 11) * *p as u32;
        if self.code < bound { self.range = bound; *p += (2048 - *p) >> 5; 0 } else { self.range -= bound; self.code -= bound; *p -= *p >> 5; 1 }
    }
    /// `n` bits, the highest first, each guessed by those before it.
    fn tree(&mut self, p: &mut [u16], n: u32) -> usize { let mut m = 1; for _ in 0..n { m = m << 1 | self.bit(&mut p[m]); } m - (1 << n) }
    fn tree_low_first(&mut self, p: &mut [u16], n: u32) -> usize { let (mut m, mut v) = (1, 0); for i in 0..n { let b = self.bit(&mut p[m]); m = m << 1 | b; v |= b << i; } v }
    /// Bits as likely one as the other.
    fn even(&mut self, n: u32) -> u32 { let mut v = 0; for _ in 0..n { self.settle(); self.range >>= 1; let b = (self.code >= self.range) as u32; if b == 1 { self.code -= self.range; } v = v << 1 | b; } v }
}
#[derive(Clone)]
struct Lengths { more: [u16; 2], low: [[u16; 8]; 16], mid: [[u16; 8]; 16], high: [u16; 256] }
const HALF: u16 = 1024;
impl Lengths {
    const NEW: Lengths = Lengths { more: [HALF; 2], low: [[HALF; 8]; 16], mid: [[HALF; 8]; 16], high: [HALF; 256] };
    fn read(&mut self, r: &mut Range, pos: usize) -> usize {
        if r.bit(&mut self.more[0]) == 0 { return 2 + r.tree(&mut self.low[pos], 3); }
        if r.bit(&mut self.more[1]) == 0 { 10 + r.tree(&mut self.mid[pos], 3) } else { 18 + r.tree(&mut self.high, 8) }
    }
}
struct Lzma {
    lc: u32, lp: u32, pb: u32, state: usize, reps: [usize; 4], literal: Vec<[u16; 0x300]>, is_match: [[u16; 16]; 12], is_rep: [u16; 12], rep0: [u16; 12], rep0_long: [[u16; 16]; 12],
    rep1: [u16; 12], rep2: [u16; 12], len: Lengths, rep_len: Lengths, slot: [[u16; 64]; 4], special: [u16; 128], align: [u16; 16],
}
impl Lzma {
    fn new(props: u8) -> Result<Lzma, &'static str> {
        let (lc, lp, pb) = (props as u32 % 9, props as u32 / 9 % 5, props as u32 / 45);
        if pb > 4 || lc + lp > 4 { return Err(BAD); }
        Ok(Lzma { lc, lp, pb, state: 0, reps: [0; 4], literal: vec![[HALF; 0x300]; 1 << (lc + lp)], is_match: [[HALF; 16]; 12], is_rep: [HALF; 12], rep0: [HALF; 12], rep0_long: [[HALF; 16]; 12],
            rep1: [HALF; 12], rep2: [HALF; 12], len: Lengths::NEW, rep_len: Lengths::NEW, slot: [[HALF; 64]; 4], special: [HALF; 128], align: [HALF; 16] })
    }
    fn props(&self) -> u8 { ((self.pb * 5 + self.lp) * 9 + self.lc) as u8 }
    /// One chunk: `n` bytes out of `input`. `start` is where the dictionary begins.
    fn chunk(&mut self, input: &[u8], out: &mut Vec<u8>, start: usize, n: usize) -> Result<(), &'static str> {
        let end = out.len() + n; // the caller has compared this with the limit
        if input.len() < 5 || input[0] != 0 { return Err(BAD); }
        let mut r = Range { b: input, at: 5, range: !0, code: u32::from_be_bytes(input[1..5].try_into().unwrap()) };
        while out.len() < end {
            let (at, s) = (out.len() - start, self.state);
            let pos = at & ((1 << self.pb) - 1);
            if r.bit(&mut self.is_match[s][pos]) == 0 {
                let before = if at == 0 { 0 } else { out[out.len() - 1] as usize };
                let p = &mut self.literal[(at & ((1 << self.lp) - 1)) << self.lc | before >> (8 - self.lc)];
                let mut m = 1;
                if s >= 7 {
                    // After a repeat the next byte is likely not the one that followed there, and that one is a hint.
                    if self.reps[0] >= at { return Err(BAD); }
                    let mut hint = out[out.len() - 1 - self.reps[0]] as usize;
                    while m < 0x100 { let h = hint >> 7 & 1; hint <<= 1; let b = r.bit(&mut p[(1 + h) << 8 | m]); m = m << 1 | b; if b != h { break; } }
                }
                while m < 0x100 { m = m << 1 | r.bit(&mut p[m]); }
                out.push(m as u8);
                self.state = match s { 0..4 => 0, 4..10 => s - 3, _ => s - 6 };
                continue;
            }
            let len = if r.bit(&mut self.is_rep[s]) == 0 {
                let len = self.len.read(&mut r, pos);
                let slot = r.tree(&mut self.slot[(len - 2).min(3)], 6);
                let back = if slot < 4 { slot } else {
                    let bits = (slot >> 1) as u32 - 1;
                    let base = (2 | slot & 1) << bits;
                    if slot < 14 { base + r.tree_low_first(&mut self.special[base - slot..], bits) } else { base + ((r.even(bits - 4) as usize) << 4) + r.tree_low_first(&mut self.align, 4) }
                };
                self.reps = [back, self.reps[0], self.reps[1], self.reps[2]];
                self.state = if s < 7 { 7 } else { 10 };
                len
            } else {
                let [a, b, c, d] = self.reps;
                if r.bit(&mut self.rep0[s]) == 0 {
                    if r.bit(&mut self.rep0_long[s][pos]) == 0 { self.state = if s < 7 { 9 } else { 11 }; again(out, start, a + 1, 1, end)?; continue; }
                } else if r.bit(&mut self.rep1[s]) == 0 { self.reps = [b, a, c, d]; }
                else if r.bit(&mut self.rep2[s]) == 0 { self.reps = [c, a, b, d]; }
                else { self.reps = [d, a, b, c]; }
                self.state = if s < 7 { 8 } else { 11 };
                self.rep_len.read(&mut r, pos)
            };
            if len > end - out.len() { return Err(BAD); }
            again(out, start, self.reps[0] + 1, len, end)?;
        }
        r.settle();
        if r.at != input.len() || r.code != 0 { return Err(BAD); }
        Ok(())
    }
}
/// Adds what the chunks at the start of `b` hold, and says how many bytes they took.
fn lzma2(b: &[u8], out: &mut Vec<u8>, limit: usize) -> Result<usize, &'static str> {
    let (mut at, mut start, mut fresh, mut lzma) = (0, out.len(), true, None::<Lzma>);
    loop {
        let c = *b.get(at).ok_or(CUT)?;
        if c == 0 { return Ok(at + 1); }
        let two = |i: usize| b.get(at + i..at + i + 2).map(|s| u16::from_be_bytes([s[0], s[1]]) as usize + 1).ok_or(CUT);
        if c == 1 || c >= 0xE0 { (start, fresh) = (out.len(), false); if c == 1 { lzma = None; } } else if fresh { return Err(BAD); }
        if c < 0x80 {
            if c > 2 { return Err(BAD); }
            let n = two(1)?;
            copy(out, b.get(at + 3..at + 3 + n).ok_or(CUT)?, limit)?;
            at += 3 + n;
            continue;
        }
        let (n, packed) = (((c as usize & 31) << 16) + two(1)?, two(3)?);
        at += 5;
        if c >= 0xC0 { lzma = Some(Lzma::new(*b.get(at).ok_or(CUT)?)?); at += 1; }
        let l = lzma.as_mut().ok_or(BAD)?;
        if c >> 5 == 5 { *l = Lzma::new(l.props())?; }
        let input = b.get(at..at + packed).ok_or(CUT)?;
        if n > limit - out.len() { return Err(BIG); }
        l.chunk(input, out, start, n)?;
        at += packed;
    }
}
/// Programs jump to places counted from the jump. Before packing, xz's x86 filter made that the same number for the same place; this
/// turns it back. `mask` remembers which of the bytes just before looked like jumps too: bit 0 for the last, and so on.
fn x86(b: &mut [u8]) {
    let outer = |b: u8| b == 0 || b == 0xFF;
    let (mut i, mut mask, mut last) = (0usize, 0u32, None::<usize>);
    while i + 5 <= b.len() {
        if b[i] & 0xFE != 0xE8 { i += 1; continue; }
        let gap = last.map_or(6, |l| i - l);
        last = Some(i);
        mask = if gap > 5 { 0 } else { (0..gap).fold(mask, |m, _| (m & 0x77) << 1) };
        let before = mask >> 1;
        if outer(b[i + 4]) && before < 16 && matches!(before & 7, 0 | 1 | 2 | 4) {
            let mut from = u32::from_le_bytes(b[i + 1..i + 5].try_into().unwrap());
            let to = loop {
                let to = from.wrapping_sub(i as u32 + 5);
                if mask == 0 { break to; }
                let k = [0, 1, 2, 2, 3, 3, 3, 3][before as usize & 7] * 8;
                if !outer((to >> (24 - k)) as u8) { break to; }
                from = to ^ ((1u64 << (32 - k)) - 1) as u32;
            };
            b[i + 1..i + 5].copy_from_slice(&(to & 0x01FF_FFFF | if to >> 24 & 1 == 1 { 0xFE00_0000 } else { 0 }).to_le_bytes());
            (i, mask) = (i + 5, 0);
        } else {
            mask |= if outer(b[i + 4]) { 0x11 } else { 1 };
            i += 1;
        }
    }
}
pub fn unxz(input: &[u8], limit: usize, sha256: Sha256) -> Out {
    let (mut out, mut at) = (Vec::new(), 0);
    loop {
        let h = input.get(at..at + 12).ok_or(CUT)?;
        if h[..7] != *b"\xFD7zXZ\0\0" { return Err("it isn't packed with xz"); }
        if u32_at(h, 8)? != crc32(&h[6..8]) { return Err(SUM); }
        let flags = [h[6], h[7]];
        let check = match h[7] { 0 => 0, 1 => 4, 4 => 8, 10 => 32, _ => return Err(KIND) };
        at += 12;
        let mut blocks = Vec::new();
        while *input.get(at).ok_or(CUT)? != 0 {
            let head = input.get(at..at + (input[at] as usize + 1) * 4).ok_or(CUT)?;
            let n = head.len() - 4;
            if u32_at(head, n)? != crc32(&head[..n]) { return Err(SUM); }
            let (f, mut i) = (head[1], 2);
            if f & 0x3C != 0 { return Err(BAD); }
            let head = &head[..n];
            let packed = if f & 0x40 != 0 { Some(varint(head, &mut i)?) } else { None };
            let plain = if f & 0x80 != 0 { Some(varint(head, &mut i)?) } else { None };
            let (last, mut jumps) = (f & 3, false);
            for k in 0..=last {
                let (id, len) = (varint(head, &mut i)?, varint(head, &mut i)?);
                let props = usize::try_from(len).ok().and_then(|l| head.get(i..i.checked_add(l)?)).ok_or(BAD)?;
                i += props.len();
                match (id, props) { (0x21, [d]) if k == last && *d <= 40 => {} (4, [] | [0, 0, 0, 0]) if k < last && !jumps => jumps = true, _ => return Err(FILTER) }
            }
            if head[i..].iter().any(|b| *b != 0) { return Err(BAD); }
            let (data, start) = (at + n + 4, out.len());
            let took = lzma2(&input[data..], &mut out, limit)?;
            if packed.is_some_and(|p| p != took as u64) || plain.is_some_and(|p| p != (out.len() - start) as u64) { return Err(BAD); }
            if jumps { x86(&mut out[start..]); }
            let end = data + took.next_multiple_of(4);
            if input.get(data + took..end).ok_or(CUT)?.iter().any(|b| *b != 0) { return Err(BAD); }
            let sum = input.get(end..end + check).ok_or(CUT)?;
            if match check { 4 => sum != crc32(&out[start..]).to_le_bytes(), 8 => sum != crc64(&out[start..]).to_le_bytes(), 32 => sum != sha256(&out[start..]), _ => false } { return Err(SUM); }
            blocks.push(((n + 4 + took + check) as u64, (out.len() - start) as u64));
            at = end + check;
        }
        let list = at;
        at += 1;
        if varint(input, &mut at)? != blocks.len() as u64 { return Err(BAD); }
        for b in blocks { if (varint(input, &mut at)?, varint(input, &mut at)?) != b { return Err(BAD); } }
        let end = list + (at - list).next_multiple_of(4);
        if input.get(at..end).ok_or(CUT)?.iter().any(|b| *b != 0) { return Err(BAD); }
        if u32_at(input, end)? != crc32(&input[list..end]) { return Err(SUM); }
        let foot = input.get(end + 4..end + 16).ok_or(CUT)?;
        if foot[10..] != *b"YZ" || foot[8..10] != flags || (u32_at(foot, 4)? as usize + 1) * 4 != end + 4 - list { return Err(BAD); }
        if u32_at(foot, 0)? != crc32(&foot[4..10]) { return Err(SUM); }
        at = end + 16;
        // Zeros, four at a time, may stand between streams and at the end.
        while input.get(at..at + 4) == Some(&[0; 4]) { at += 4; }
        if at == input.len() { return Ok(out); }
    }
}

// ---- zstd ----

/// Bits from the end of a piece to its start. The last byte's highest 1 only marks where they begin.
struct Back<'a> { b: &'a [u8], left: isize }
impl Back<'_> {
    fn new(b: &[u8]) -> Result<Back<'_>, &'static str> { let l = *b.last().ok_or(BAD)?; if l == 0 { return Err(BAD); } Ok(Back { b, left: b.len() as isize * 8 - 1 - l.leading_zeros() as isize }) }
    /// At most 32. Beyond the start there are zeros, and `left` is below 0.
    fn peek(&self, n: u32) -> usize {
        let from = self.left - n as isize;
        if from < 0 { return if self.left <= 0 { 0 } else { (self.load(0) & ((1 << self.left) - 1)) as usize } << from.unsigned_abs().min(63); }
        ((self.load(from as usize / 8) >> (from & 7)) & ((1 << n) - 1)) as usize
    }
    fn load(&self, at: usize) -> u64 { match self.b.get(at..at + 8) { Some(b) => u64::from_le_bytes(b.try_into().unwrap()), None => self.b[at..].iter().rev().fold(0, |v, b| v << 8 | *b as u64) } }
    fn take(&mut self, n: u32) -> usize { let v = self.peek(n); self.left -= n as isize; v }
}
/// A table of states: each stands for a sign, and some bits lead to the next one.
#[derive(Clone, Default)]
struct States { log: u32, all: Vec<(u8, u8, u16)> }
impl States {
    fn new(shares: &[i16], log: u32) -> Result<States, &'static str> {
        let size = 1usize << log;
        let (mut all, mut next, mut high, mut at) = (vec![(0u8, 0u8, 0u16); size], vec![0u32; shares.len()], size, 0);
        for (s, n) in shares.iter().enumerate() { if *n < 0 { high -= 1; all[high].0 = s as u8; next[s] = 1; } else { next[s] = *n as u32; } }
        for (s, n) in shares.iter().enumerate() {
            for _ in 0..(*n).max(0) { all[at].0 = s as u8; loop { at = (at + (size >> 1) + (size >> 3) + 3) & (size - 1); if at < high { break; } } }
        }
        if at != 0 { return Err(BAD); }
        for e in &mut all { let n = next[e.0 as usize]; next[e.0 as usize] += 1; let bits = log - n.ilog2(); (e.1, e.2) = (bits as u8, ((n << bits) - size as u32) as u16); }
        Ok(States { log, all })
    }
    fn one(sign: u8) -> States { States { log: 0, all: vec![(sign, 0, 0)] } }
    /// How often each sign comes, as a piece states it. Says also how many bytes that took.
    fn read(b: &[u8], most_log: u32, signs: usize) -> Result<(States, usize), &'static str> {
        let mut none = std::iter::empty();
        let mut r = Bits::new(b, &mut none);
        let log = r.take(4)? as u32 + 5;
        if log > most_log { return Err(BAD); }
        let (mut left, mut shares) = (1i32 << log, Vec::with_capacity(signs));
        while left > 0 {
            if shares.len() >= signs { return Err(BAD); }
            // Small numbers take one bit less, because not all with that many bits are possible.
            let bits = (left as u32 + 1).ilog2() + 1;
            let (low, spare) = ((1usize << (bits - 1)) - 1, (1usize << bits) - 2 - left as usize);
            r.fill();
            let v = r.hold as usize & ((1 << bits) - 1);
            let v = if v & low < spare { r.skip(bits - 1)?; v & low } else { r.skip(bits)?; if v > low { v - spare } else { v } };
            let n = v as i32 - 1;
            left -= n.abs();
            shares.push(n as i16);
            if n == 0 { loop { let z = r.take(2)?; shares.resize(shares.len() + z, 0); if z < 3 { break; } if shares.len() > signs { return Err(BAD); } } }
        }
        if left < 0 || shares.len() > signs { return Err(BAD); }
        Ok((States::new(&shares, log)?, r.at - r.n as usize / 8))
    }
}
/// Codes for literals: the next `log` bits point to a sign and how many of the bits it took.
#[derive(Clone, Default)]
struct Tree { log: u32, all: Vec<(u8, u8)> }
impl Tree {
    fn read(b: &[u8]) -> Result<(Tree, usize), &'static str> {
        let h = *b.first().ok_or(CUT)? as usize;
        let mut w: Vec<u8> = Vec::with_capacity(256);
        let took = if h >= 128 {
            let n = h - 127;
            let p = b.get(1..1 + n.div_ceil(2)).ok_or(CUT)?;
            w.extend((0..n).map(|i| if i % 2 == 0 { p[i / 2] >> 4 } else { p[i / 2] & 15 }));
            1 + p.len()
        } else {
            let p = b.get(1..1 + h).ok_or(CUT)?;
            let (t, n) = States::read(p, 6, 256)?;
            let mut r = Back::new(&p[n..])?;
            // Two states take turns until the bits run out; the other one then still stands for a sign.
            let mut s = [r.take(t.log), r.take(t.log)];
            if r.left < 0 { return Err(BAD); }
            loop {
                let e = t.all[s[0]];
                w.push(e.0);
                s[0] = e.2 as usize + r.take(e.1 as u32);
                if w.len() > 254 { return Err(BAD); }
                if r.left < 0 { w.push(t.all[s[1]].0); break; }
                s.swap(0, 1);
            }
            1 + h
        };
        // The last weight isn't stated: it fills the sum up to a power of two.
        if w.iter().any(|w| *w > 11) { return Err(BAD); }
        let sum: u32 = w.iter().map(|w| 1u32 << w >> 1).sum();
        if sum == 0 { return Err(BAD); }
        let log = sum.ilog2() + 1;
        let rest = (1 << log) - sum;
        if log > 11 || !rest.is_power_of_two() { return Err(BAD); }
        w.push(rest.ilog2() as u8 + 1);
        let mut all = Vec::with_capacity(1 << log);
        for v in 1..=log as u8 { for (s, _) in w.iter().enumerate().filter(|x| *x.1 == v) { all.resize(all.len() + (1 << (v - 1)), (s as u8, log as u8 + 1 - v)); } }
        if all.len() != 1 << log { return Err(BAD); }
        Ok((Tree { log, all }, took))
    }
    fn stream(&self, b: &[u8], n: usize, out: &mut Vec<u8>) -> Result<(), &'static str> {
        let mut r = Back::new(b)?;
        for _ in 0..n { let (s, bits) = self.all[r.peek(self.log)]; r.left -= bits as isize; out.push(s); }
        if r.left != 0 { Err(BAD) } else { Ok(()) }
    }
}
const LITERALS: [(u32, u8); 36] = [(0, 0), (1, 0), (2, 0), (3, 0), (4, 0), (5, 0), (6, 0), (7, 0), (8, 0), (9, 0), (10, 0), (11, 0), (12, 0), (13, 0), (14, 0), (15, 0), (16, 1), (18, 1), (20, 1), (22, 1), (24, 2), (28, 2),
    (32, 3), (40, 3), (48, 4), (64, 6), (128, 7), (256, 8), (512, 9), (1024, 10), (2048, 11), (4096, 12), (8192, 13), (16384, 14), (32768, 15), (65536, 16)];
/// From sign 32 on; those before stand for 3 to 34.
const MATCHES: [(u32, u8); 21] = [(35, 1), (37, 1), (39, 1), (41, 1), (43, 2), (47, 2), (51, 3), (59, 3), (67, 4), (83, 4), (99, 5), (131, 7), (259, 8), (515, 9), (1027, 10), (2051, 11), (4099, 12), (8195, 13), (16387, 14), (32771, 15), (65539, 16)];
/// How often each sign comes when a block doesn't say: literals, offsets, matches.
const USUAL: [(&[i16], u32); 3] = [
    (&[4, 3, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 1, 1, 1, 2, 2, 2, 2, 2, 2, 2, 2, 2, 3, 2, 1, 1, 1, 1, 1, -1, -1, -1, -1], 6),
    (&[1, 1, 1, 1, 1, 1, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, -1, -1, -1, -1, -1], 5),
    (&[1, 4, 3, 2, 2, 2, 2, 2, 2, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, -1, -1, -1, -1, -1, -1, -1], 6),
];
/// The most a block may hold once unpacked.
const BLOCK: usize = 128 << 10;
/// What a block may take over from those before it in its frame.
struct Frame { start: usize, tree: Option<Tree>, tables: [Option<States>; 3], reps: [usize; 3], literals: Vec<u8> }
impl Frame {
    /// Puts the block's literals into `self.literals`, and says how many bytes that took.
    fn read_literals(&mut self, b: &[u8]) -> Result<usize, &'static str> {
        let h = *b.first().ok_or(CUT)? as usize;
        let le = |n: usize| b.get(..n).map(|b| b.iter().rev().fold(0usize, |v, b| v << 8 | *b as usize)).ok_or(CUT);
        self.literals.clear();
        let (kind, form) = (h & 3, h >> 2 & 3);
        if kind < 2 {
            let (at, n) = match form { 1 => (2, le(2)? >> 4), 3 => (3, le(3)? >> 4), _ => (1, h >> 3) };
            if n > BLOCK { return Err(BAD); }
            return if kind == 0 { self.literals.extend_from_slice(b.get(at..at + n).ok_or(CUT)?); Ok(at + n) } else { let v = *b.get(at).ok_or(CUT)?; self.literals.resize(n, v); Ok(at + 1) };
        }
        let (at, bits) = match form { 2 => (4, 14), 3 => (5, 18), _ => (3, 10) };
        let v = le(at)? >> 4;
        let (n, packed) = (v & ((1 << bits) - 1), v >> bits & ((1 << bits) - 1));
        if n > BLOCK { return Err(BAD); }
        let mut p = b.get(at..at + packed).ok_or(CUT)?;
        if kind == 2 { let (t, took) = Tree::read(p)?; self.tree = Some(t); p = &p[took..]; }
        let tree = self.tree.as_ref().ok_or(BAD)?;
        if form == 0 { tree.stream(p, n, &mut self.literals)?; } else {
            let (sizes, mut p) = p.split_at_checked(6).ok_or(CUT)?;
            let each = n.div_ceil(4);
            if each * 3 > n { return Err(BAD); }
            for s in sizes.chunks(2) { let (one, rest) = p.split_at_checked(u16::from_le_bytes([s[0], s[1]]) as usize).ok_or(CUT)?; tree.stream(one, each, &mut self.literals)?; p = rest; }
            tree.stream(p, n - each * 3, &mut self.literals)?;
        }
        Ok(at + packed)
    }
    fn block(&mut self, b: &[u8], out: &mut Vec<u8>, limit: usize) -> Result<(), &'static str> {
        let mut at = self.read_literals(b)?;
        let full = out.len() + BLOCK;
        let mut byte = || { let v = b.get(at).copied().ok_or(CUT); at += 1; v.map(|v| v as usize) };
        let count = match byte()? { n @ 0..128 => n, n @ 128..255 => (n - 128 << 8) + byte()?, _ => byte()? + (byte()? << 8) + 0x7F00 };
        if count == 0 { if at != b.len() { return Err(BAD); } return copy(out, &self.literals, limit); }
        let modes = byte()?;
        if modes & 3 != 0 { return Err(BAD); }
        for (i, (most_log, signs)) in [(9, 36), (8, 32), (9, 53)].into_iter().enumerate() {
            match modes >> (6 - i * 2) & 3 {
                0 => self.tables[i] = Some(States::new(USUAL[i].0, USUAL[i].1)?),
                1 => { let s = *b.get(at).ok_or(CUT)?; if s as usize >= signs { return Err(BAD); } self.tables[i] = Some(States::one(s)); at += 1; }
                2 => { let (t, took) = States::read(b.get(at..).ok_or(CUT)?, most_log, signs)?; self.tables[i] = Some(t); at += took; }
                _ => if self.tables[i].is_none() { return Err(BAD); },
            }
        }
        let [Some(ll), Some(of), Some(ml)] = &self.tables else { return Err(BAD) };
        let mut r = Back::new(b.get(at..).ok_or(CUT)?)?;
        let (mut l, mut o, mut m) = (r.take(ll.log), r.take(of.log), r.take(ml.log));
        let mut used = 0;
        for i in 0..count {
            let (le, oe, me) = (ll.all[l], of.all[o], ml.all[m]);
            let off = (1usize << oe.0) + r.take(oe.0 as u32);
            let (base, bits) = if me.0 < 32 { (me.0 as u32 + 3, 0) } else { MATCHES[me.0 as usize - 32] };
            let len = base as usize + r.take(bits as u32);
            let (base, bits) = LITERALS[le.0 as usize];
            let lits = base as usize + r.take(bits as u32);
            if i + 1 < count { l = le.2 as usize + r.take(le.1 as u32); m = me.2 as usize + r.take(me.1 as u32); o = oe.2 as usize + r.take(oe.1 as u32); }
            if r.left < 0 { return Err(BAD); }
            // 1 to 3 stand for the last three offsets, moved on by one when no literal comes between.
            let [a, b, c] = self.reps;
            self.reps = match if off > 3 { 9 } else { off - (lits > 0) as usize } { 9 => [off - 3, a, b], 0 => [a, b, c], 1 => [b, a, c], 2 => [c, a, b], _ => [a - 1, a, b] };
            if self.reps[0] == 0 || out.len() + lits + len > full { return Err(BAD); }
            copy(out, self.literals.get(used..used + lits).ok_or(BAD)?, limit)?;
            used += lits;
            again(out, self.start, self.reps[0], len, limit)?;
        }
        if r.left != 0 || out.len() + self.literals.len() - used > full { return Err(BAD); }
        copy(out, &self.literals[used..], limit)
    }
}
/// XXH64 with 0 as its seed.
fn xxh64(b: &[u8]) -> u64 {
    const P: [u64; 5] = [0x9E37_79B1_85EB_CA87, 0xC2B2_AE3D_27D4_EB4F, 0x1656_67B1_9E37_79F9, 0x85EB_CA77_C2B2_AE63, 0x27D4_EB2F_1656_67C5];
    let round = |a: u64, v: u64| a.wrapping_add(v.wrapping_mul(P[1])).rotate_left(31).wrapping_mul(P[0]);
    let eight = |b: &[u8]| u64::from_le_bytes(b[..8].try_into().unwrap());
    let mut parts = b.chunks_exact(32);
    let mut h = if b.len() < 32 { P[4] } else {
        let mut v = [P[0].wrapping_add(P[1]), P[1], 0, 0u64.wrapping_sub(P[0])];
        for p in &mut parts { for (v, p) in v.iter_mut().zip(p.chunks_exact(8)) { *v = round(*v, eight(p)); } }
        let h = v[0].rotate_left(1).wrapping_add(v[1].rotate_left(7)).wrapping_add(v[2].rotate_left(12)).wrapping_add(v[3].rotate_left(18));
        v.iter().fold(h, |h, v| (h ^ round(0, *v)).wrapping_mul(P[0]).wrapping_add(P[3]))
    };
    h = h.wrapping_add(b.len() as u64);
    let mut r = if b.len() < 32 { b } else { parts.remainder() };
    while r.len() >= 8 { h = (h ^ round(0, eight(r))).rotate_left(27).wrapping_mul(P[0]).wrapping_add(P[3]); r = &r[8..]; }
    if r.len() >= 4 { h = (h ^ (u32::from_le_bytes(r[..4].try_into().unwrap()) as u64).wrapping_mul(P[0])).rotate_left(23).wrapping_mul(P[1]).wrapping_add(P[2]); r = &r[4..]; }
    for b in r { h = (h ^ (*b as u64).wrapping_mul(P[4])).rotate_left(11).wrapping_mul(P[0]); }
    h = (h ^ h >> 33).wrapping_mul(P[1]);
    h = (h ^ h >> 29).wrapping_mul(P[2]);
    h ^ h >> 32
}
pub fn unzstd(input: &[u8], limit: usize) -> Out {
    let (mut out, mut b, mut any) = (Vec::new(), input, false);
    while !b.is_empty() || !any {
        let magic = u32_at(b, 0)?;
        if magic & !15 == 0x184D_2A50 { b = b.get(8..).and_then(|r| r.get(u32_at(b, 4).ok()? as usize..)).ok_or(CUT)?; continue; }
        if magic != 0xFD2F_B528 { return Err("it isn't packed with zstd"); }
        any = true;
        let h = *b.get(4).ok_or(CUT)?;
        if h & 8 != 0 { return Err(BAD); }
        let (one, sum) = (h & 0x20 != 0, h & 4 != 0);
        let mut at = 5 + !one as usize;
        let mut le = |n: usize| { let v = b.get(at..at + n).map(|b| b.iter().rev().fold(0u64, |v, b| v << 8 | *b as u64)).ok_or(CUT); at += n; v };
        if le([0, 1, 2, 4][h as usize & 3])? != 0 { return Err("it was packed with a dictionary that isn't in it"); }
        let size = match h >> 6 { 0 if !one => None, 0 => Some(le(1)?), 1 => Some(le(2)? + 256), 2 => Some(le(4)?), _ => Some(le(8)?) };
        let mut f = Frame { start: out.len(), tree: None, tables: [None, None, None], reps: [1, 4, 8], literals: Vec::new() };
        loop {
            let h = b.get(at..at + 3).ok_or(CUT)?;
            let h = u32::from_le_bytes([h[0], h[1], h[2], 0]) as usize;
            let (last, n) = (h & 1 == 1, h >> 3);
            at += 3;
            if n > BLOCK { return Err(BAD); }
            match h >> 1 & 3 {
                0 => { copy(&mut out, b.get(at..at + n).ok_or(CUT)?, limit)?; at += n; }
                1 => { let v = *b.get(at).ok_or(CUT)?; if n > limit - out.len() { return Err(BIG); } out.resize(out.len() + n, v); at += 1; }
                2 => { f.block(b.get(at..at + n).ok_or(CUT)?, &mut out, limit)?; at += n; }
                _ => return Err(BAD),
            }
            if last { break; }
        }
        if size.is_some_and(|s| s != (out.len() - f.start) as u64) { return Err(BAD); }
        if sum { if u32_at(b, at)? != xxh64(&out[f.start..]) as u32 { return Err(SUM); } at += 4; }
        b = &b[at..];
    }
    Ok(out)
}
