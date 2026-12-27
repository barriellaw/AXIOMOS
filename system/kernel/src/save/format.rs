//! How the save disk is laid out, and reading and writing the log on it. The layout is described
//! in docs/specs/05-persistent-files.md.
//!
//! Nothing from the kernel is used here: the launcher makes new save disks with this file, and
//! `tests/saves.rs` throws damaged ones at it. Nothing on the disk is trusted, so no bytes may
//! make this panic.
use alloc::vec::Vec;

pub const SECTOR: usize = 512;
/// Where the first half starts. The headers are in sectors 0 and 1.
pub const FIRST: u64 = 8;
const MAGIC: &[u8; 8] = b"AXIOMSAV";
const RECORD: u32 = 0x5243_5841;
const HEAD: usize = 44;
const PIECE: usize = 128 << 10;

pub const FILE: u8 = 1;
pub const FOLDER: u8 = 2;
pub const LINK: u8 = 3;
pub const GONE: u8 = 4;
const END: u8 = 5;

static TABLE: [[u32; 256]; 8] = {
    let mut t = [[0u32; 256]; 8];
    let mut i = 0;
    while i < 256 {
        let (mut c, mut k) = (i as u32, 0);
        while k < 8 { c = if c & 1 != 0 { c >> 1 ^ 0xEDB8_8320 } else { c >> 1 }; k += 1; }
        t[0][i] = c;
        i += 1;
    }
    let mut n = 256;
    while n < 2048 { let c = t[n / 256 - 1][n % 256]; t[n / 256][n % 256] = c >> 8 ^ t[0][(c & 255) as usize]; n += 1; }
    t
};
/// CRC-32 of `b`, carried on from the CRC of what came before it (0 at the start).
pub fn crc(before: u32, b: &[u8]) -> u32 {
    let mut c = !before;
    let (words, rest) = b.as_chunks::<8>();
    for w in words {
        let (l, h) = (c ^ u32::from_le_bytes([w[0], w[1], w[2], w[3]]), u32::from_le_bytes([w[4], w[5], w[6], w[7]]));
        c = 0;
        for i in 0..4 { c ^= TABLE[7 - i][(l >> (8 * i) & 255) as usize] ^ TABLE[3 - i][(h >> (8 * i) & 255) as usize]; }
    }
    for v in rest { c = c >> 8 ^ TABLE[0][((c ^ *v as u32) & 255) as usize]; }
    !c
}
fn u32_at(b: &[u8], o: usize) -> u32 { u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]]) }
fn u64_at(b: &[u8], o: usize) -> u64 { (u32_at(b, o + 4) as u64) << 32 | u32_at(b, o) as u64 }

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Header { pub live: u32, pub generation: u64, pub half: u64 }
impl Header {
    pub fn bytes(&self) -> [u8; SECTOR] {
        let mut b = [0; SECTOR];
        b[..8].copy_from_slice(MAGIC);
        b[8..12].copy_from_slice(&1u32.to_le_bytes());
        b[12..16].copy_from_slice(&self.live.to_le_bytes());
        b[16..24].copy_from_slice(&self.generation.to_le_bytes());
        b[24..32].copy_from_slice(&self.half.to_le_bytes());
        let c = crc(0, &b[..32]);
        b[32..36].copy_from_slice(&c.to_le_bytes());
        b
    }
    fn read(b: &[u8]) -> Option<Header> {
        if b.len() < SECTOR || &b[..8] != MAGIC || u32_at(b, 8) != 1 || u32_at(b, 32) != crc(0, &b[..32]) { return None; }
        let h = Header { live: u32_at(b, 12), generation: u64_at(b, 16), half: u64_at(b, 24) };
        (h.live < 2 && h.generation > 0 && h.generation < u64::MAX && (8..1 << 40).contains(&h.half)).then_some(h)
    }
    /// The one that counts among the first two sectors. None: this isn't a save disk.
    pub fn newest(b: &[u8]) -> Option<Header> { b.chunks(SECTOR).take(2).filter_map(Header::read).max_by_key(|h| h.generation) }
    /// The header's own sector: never the one in use before it.
    pub fn sector(&self) -> u64 { self.generation % 2 }
    pub fn start(&self) -> u64 { FIRST + self.live as u64 * self.half }
    /// The size a disk needs, in sectors.
    pub fn disk(&self) -> u64 { FIRST + self.half * 2 }
    /// What takes over once the other half holds a compact copy.
    pub fn next(&self) -> Header { Header { live: 1 - self.live, generation: self.generation + 1, half: self.half } }
    fn seed(&self) -> u32 { crc(0, &self.bytes()[..32]) }
}
/// The start of a new, empty save disk that is `sectors` long. None: that's too small.
pub fn fresh(sectors: u64) -> Option<Vec<u8>> {
    let half = sectors.checked_sub(FIRST)? / 2 & !7;
    if half < 64 || half >= 1 << 40 { return None; }
    let h = Header { live: 0, generation: 1, half };
    let mut b = alloc::vec![0; FIRST as usize * SECTOR];
    b[h.sector() as usize * SECTOR..][..SECTOR].copy_from_slice(&h.bytes());
    Some(b)
}

/// Which lengths a record may have. The writer asks too: one record the reader refuses would hide
/// all that follow it.
pub fn allowed(kind: u8, path: u64, data: u64) -> bool {
    let path_fits = (1..=4096).contains(&path);
    match kind { FILE => path_fits && data < 1 << 48, LINK => path_fits && data <= 4096, FOLDER | GONE => path_fits && data == 0, END => path == 0 && data == 0, _ => false }
}
/// How many sectors a record takes.
pub fn size(path: u64, data: u64) -> u64 { (HEAD as u64 + path + data).div_ceil(SECTOR as u64) }

/// How far a log goes: the next free sector of its half, and the CRC the next record carries on from.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Log { pub head: Header, pub at: u64, crc: u32 }
impl Log {
    pub fn new(head: Header) -> Log { Log { head, at: 0, crc: head.seed() } }
    pub fn room(&self) -> u64 { self.head.half.saturating_sub(self.at) }
}

pub struct Entry { pub kind: u8, pub mode: u32, pub mtime: u64, pub path: Vec<u8>, pub data: Vec<u8> }
/// What reading a log came to. Unless it is `whole`, something good may lie beyond what was read,
/// and the disk must not be written to.
pub struct Found { pub log: Log, pub batches: u64, pub whole: bool }

/// Reads through a window, so that many small records don't mean many small requests.
struct Window<R> { read: R, start: u64, end: u64, from: u64, buf: Vec<u8> }
enum Stop { End, Failed }
impl<R: FnMut(u64, &mut [u8]) -> Result<(), i32>> Window<R> {
    /// The bytes at `at`, counted from the start of the half: at least one, at most `most`.
    fn get(&mut self, at: u64, most: usize) -> Result<&[u8], Stop> {
        let s = at / SECTOR as u64;
        if s < self.from || s >= self.from + (self.buf.len() / SECTOR) as u64 {
            if s >= self.end { return Err(Stop::End); }
            self.buf.resize((self.end - s).min((PIECE / SECTOR) as u64) as usize * SECTOR, 0);
            self.from = s;
            if (self.read)(self.start + s, &mut self.buf).is_err() { self.buf.clear(); return Err(Stop::Failed); }
        }
        let o = (at - self.from * SECTOR as u64) as usize;
        Ok(&self.buf[o..self.buf.len().min(o + most)])
    }
    /// Passes `n` bytes on in pieces.
    fn each(&mut self, mut at: u64, mut n: u64, mut f: impl FnMut(&[u8])) -> Result<(), Stop> {
        while n > 0 { let b = self.get(at, n.min(PIECE as u64) as usize)?; f(b); (at, n) = (at + b.len() as u64, n - b.len() as u64); }
        Ok(())
    }
}

/// Reads the live half of a disk of `sectors`, and hands over one whole batch at a time. `room` says
/// how many bytes one file may have at the moment.
pub fn replay(head: Header, sectors: u64, read: impl FnMut(u64, &mut [u8]) -> Result<(), i32>, room: impl Fn() -> u64, mut apply: impl FnMut(Vec<Entry>)) -> Found {
    let mut found = Found { log: Log::new(head), batches: 0, whole: sectors >= head.disk() };
    let mut w = Window { read, start: head.start(), end: head.half.min(sectors.saturating_sub(head.start())), from: 0, buf: Vec::new() };
    let (mut log, mut batch) = (found.log, Vec::new());
    loop {
        // `None` is a good record that there is no memory for.
        let one = match record(&mut w, &log, &room) { Ok(r) => r, Err(Stop::End) => return found, Err(Stop::Failed) => { found.whole = false; return found; } };
        (log.at, log.crc) = (log.at + one.0, one.1);
        match one.2 {
            Some(e) if e.kind == END => { apply(core::mem::take(&mut batch)); found.log = log; found.batches += 1; }
            Some(e) => batch.push(e),
            None => found.whole = false,
        }
    }
}
fn record<R: FnMut(u64, &mut [u8]) -> Result<(), i32>>(w: &mut Window<R>, log: &Log, room: &impl Fn() -> u64) -> Result<(u64, u32, Option<Entry>), Stop> {
    let at = log.at * SECTOR as u64;
    let mut h = [0; HEAD];
    h.copy_from_slice(w.get(at, HEAD)?);
    let (kind, path, data) = (h[4], u32_at(&h, 16) as u64, u64_at(&h, 24));
    if u32_at(&h, 0) != RECORD || h[5..8] != [0; 3] || u64_at(&h, 8) != log.head.generation || !allowed(kind, path, data) || size(path, data) > log.room() { return Err(Stop::End); }
    let want = u32_at(&h, 40);
    h[40..].fill(0);
    let mut c = crc(log.crc, &h);
    let mut e = Entry { kind, mode: u32_at(&h, 20) & 0o7777, mtime: u64_at(&h, 32), path: Vec::new(), data: Vec::new() };
    w.each(at + HEAD as u64, path, |b| { c = crc(c, b); e.path.extend_from_slice(b); })?;
    // A length can't be believed before the CRC has been checked, so the memory has to be there first.
    let fits = data <= room() && e.data.try_reserve_exact(data as usize).is_ok();
    w.each(at + HEAD as u64 + path, data, |b| { c = crc(c, b); if fits { e.data.extend_from_slice(b); } })?;
    if c != want { return Err(Stop::End); }
    Ok((size(path, data), c, fits.then_some(e)))
}

/// Writes one batch at the end of a log. Nothing counts until `finish`, and nothing is sure to
/// last until the disk has been flushed after that.
pub struct Writer<W> { log: Log, write: W, buf: Vec<u8>, done: u64 }
impl<W: FnMut(u64, &[u8]) -> Result<(), i32>> Writer<W> {
    pub fn new(log: Log, write: W) -> Self { Writer { log, write, buf: Vec::with_capacity(PIECE), done: log.at } }
    /// The caller has checked that the record is `allowed` and that there is room.
    pub fn add(&mut self, kind: u8, mode: u32, mtime: u64, path: &[u8], data: &[u8]) -> Result<(), i32> { self.add_pieces(kind, mode, mtime, path, data.len() as u64, core::iter::once(data)) }
    /// The same for data that isn't in one piece. The pieces are gone through twice and have to add up to `len`.
    pub fn add_pieces<'a>(&mut self, kind: u8, mode: u32, mtime: u64, path: &[u8], len: u64, data: impl Iterator<Item = &'a [u8]> + Clone) -> Result<(), i32> {
        let pad = self.begin(kind, mode, mtime, path, len, |c| Ok(data.clone().fold(c, crc)))?;
        for part in data { self.put(part)?; }
        self.put(&[0; SECTOR][..pad])
    }
    /// The same for data that has to be fetched, which is done twice. When that fails, nothing more can be added: the writer has to be dropped, and the batch never counts.
    pub fn add_from(&mut self, kind: u8, mode: u32, mtime: u64, path: &[u8], len: u64, mut fetch: impl FnMut(u64, &mut [u8]) -> Result<(), i32>) -> Result<(), i32> {
        let mut b = alloc::vec![0; PIECE.min(len as usize)];
        let mut all = |f: &mut dyn FnMut(&[u8]) -> Result<(), i32>| -> Result<(), i32> {
            let mut at = 0;
            while at < len { let n = (len - at).min(PIECE as u64) as usize; fetch(at, &mut b[..n])?; f(&b[..n])?; at += n as u64; }
            Ok(())
        };
        let pad = self.begin(kind, mode, mtime, path, len, |mut c| { all(&mut |b| { c = crc(c, b); Ok(()) })?; Ok(c) })?;
        all(&mut |b| self.put(b))?;
        self.put(&[0; SECTOR][..pad])
    }
    /// Writes everything that comes before the data, and says how many zeros have to follow it.
    fn begin(&mut self, kind: u8, mode: u32, mtime: u64, path: &[u8], len: u64, sum: impl FnOnce(u32) -> Result<u32, i32>) -> Result<usize, i32> {
        let n = size(path.len() as u64, len);
        if !allowed(kind, path.len() as u64, len) || n > self.log.room() { return Err(28); }
        let mut h = [0; HEAD];
        h[..4].copy_from_slice(&RECORD.to_le_bytes());
        h[4] = kind;
        h[8..16].copy_from_slice(&self.log.head.generation.to_le_bytes());
        h[16..20].copy_from_slice(&(path.len() as u32).to_le_bytes());
        h[20..24].copy_from_slice(&(mode & 0o7777).to_le_bytes());
        h[24..32].copy_from_slice(&len.to_le_bytes());
        h[32..40].copy_from_slice(&mtime.to_le_bytes());
        self.log.crc = sum(crc(crc(self.log.crc, &h), path))?;
        h[40..].copy_from_slice(&self.log.crc.to_le_bytes());
        self.log.at += n;
        self.put(&h)?;
        self.put(path)?;
        Ok((n * SECTOR as u64 - HEAD as u64 - path.len() as u64 - len) as usize)
    }
    fn put(&mut self, mut b: &[u8]) -> Result<(), i32> {
        while !b.is_empty() {
            let n = b.len().min(PIECE - self.buf.len());
            self.buf.extend_from_slice(&b[..n]);
            b = &b[n..];
            if self.buf.len() == PIECE { self.out()?; }
        }
        Ok(())
    }
    fn out(&mut self) -> Result<(), i32> {
        if self.buf.is_empty() { return Ok(()); }
        (self.write)(self.log.head.start() + self.done, &self.buf)?;
        self.done += (self.buf.len() / SECTOR) as u64;
        self.buf.clear();
        Ok(())
    }
    /// Closes the batch, and gives back where the log ends now.
    pub fn finish(mut self) -> Result<Log, i32> {
        self.add(END, 0, 0, &[], &[])?;
        self.out()?;
        Ok(self.log)
    }
}
