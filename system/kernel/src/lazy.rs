//! Files of the start-up disk, read when they are needed, in pieces of 64 KB that are kept until memory runs low.
//! `docs/specs/27-disk-on-demand.md` says why it is made this way.
//!
//! `mem::alloc_frame` calls `give_back`, so any request for memory can take pieces away. That is why nothing here holds
//! on to the table or to a piece while it asks for memory or waits for the disk, and why `give_back` itself only frees pages.
use alloc::vec::Vec;
use crate::{arch::Global, blk, list, mem};

/// A file on a disk: where it begins, in sectors, and its length in bytes.
#[derive(Clone, Copy)]
pub struct Later { disk: usize, sector: u64, pub len: u64 }

pub const PIECE: u64 = 64 << 10;
const PAGES: usize = 16;
/// Pieces are given back when fewer pages than `LOW` are free, until `HIGH` are. `mem::alloc_user` stops at half of `LOW`.
pub const LOW: u64 = 8192;
const HIGH: u64 = 16384;
const WAYS: usize = 8;

/// What is in a piece: the disk, its first sector, and how many bytes of the file. The last keeps files that overlap on a
/// damaged disk from getting each other's zeros.
type Key = (usize, u64, u64);
/// A place in the table. Empty when its first page is 0. `fresh`: used since `give_back` last came by.
#[derive(Clone, Copy)]
struct Slot { key: Key, frames: [u64; PAGES], used: u64, fresh: bool }
/// `spare` takes a piece that there is no memory to keep, and `held` says which one it has: small reads mostly follow each other.
struct Cache { slots: Vec<Slot>, full: u64, clock: u64, hand: usize, spare: [u64; PAGES], held: Option<Key> }
static CACHE: Global<Option<Cache>> = Global::new(None);

/// How many pages could be given back. Those that programs have too stay with them.
pub fn droppable() -> u64 { CACHE.get().as_ref().map_or(0, |c| c.full * PAGES as u64 - mem::shown()) }

/// Gives pages back until enough are free. What was used since the last time gets a second chance. Pieces that programs have a part of go last:
/// the next program would read them again, and then they are in memory twice.
pub fn give_back() {
    let Some(c) = CACHE.get().as_mut() else { return };
    for some in [false, true] { for _ in 0..c.slots.len() * 2 {
        if mem::free_pages() >= HIGH || c.full * PAGES as u64 == mem::shown() { return; }
        c.hand = (c.hand + 1) % c.slots.len();
        let s = &mut c.slots[c.hand];
        if s.frames[0] == 0 { continue; }
        let shown = s.frames.iter().filter(|p| mem::is_shown(**p)).count();
        if shown == PAGES || shown > 0 && !some { continue; }
        if core::mem::take(&mut s.fresh) { continue; }
        for p in core::mem::take(&mut s.frames) { mem::unkeep(p); }
        c.full -= 1;
    } }
}

fn set(c: &Cache, key: Key) -> core::ops::Range<usize> {
    // Pieces that follow each other must not end up in the same few sets.
    let n = ((key.1 ^ (key.0 as u64) << 48).wrapping_mul(0x9E37_79B9_7F4A_7C15) >> 32) as usize % (c.slots.len() / WAYS);
    n * WAYS..(n + 1) * WAYS
}
fn find(key: Key) -> Option<[u64; PAGES]> {
    let c = CACHE.get().as_mut()?;
    c.clock += 1;
    if c.held == Some(key) { return Some(c.spare); }
    let (at, now) = (set(c, key), c.clock);
    let s = c.slots[at].iter_mut().find(|s| s.frames[0] != 0 && s.key == key)?;
    (s.used, s.fresh) = (now, true);
    Some(s.frames)
}
fn enter(key: Key, frames: [u64; PAGES]) {
    let Some(c) = CACHE.get().as_mut() else { return };
    let (at, now) = (set(c, key), c.clock);
    let Some(s) = c.slots[at].iter_mut().min_by_key(|s| if s.frames[0] == 0 { 0 } else { s.used }) else { return };
    if s.frames[0] == 0 { c.full += 1; } else { for p in s.frames { mem::unkeep(p); } }
    for p in frames { mem::keep(p); }
    *s = Slot { key, frames, used: now, fresh: true };
}
/// Pages for a piece that is kept, if there is memory for one.
fn room() -> Option<[u64; PAGES]> {
    if mem::free_pages() < LOW + PAGES as u64 { give_back(); }
    if mem::free_pages() < LOW + PAGES as u64 { return None; }
    let mut own = [0; PAGES];
    for i in 0..PAGES {
        let Some(p) = mem::alloc_frame() else { for p in &own[..i] { mem::free_frame(*p); } return None };
        own[i] = p;
    }
    Some(own)
}
/// The pages of a piece. They are only good until the next request for memory.
fn piece(key: Key) -> Result<[u64; PAGES], i32> {
    if let Some(f) = find(key) { return Ok(f); }
    let own = room();
    let to = match own { Some(f) => f, None => { let c = CACHE.get().as_mut().ok_or(5)?; c.held = None; c.spare } };
    if let Err(e) = blk::read_pages(key.0, key.1, (key.2 as usize).next_multiple_of(blk::SECTOR), &to) {
        for p in own.into_iter().flatten() { mem::free_frame(p); }
        return Err(e);
    }
    // Behind the file's end the disk has something else.
    let end = key.2 as usize;
    for (i, p) in to.iter().enumerate() { let from = end.saturating_sub(i * 4096).min(4096); unsafe { core::ptr::write_bytes(mem::p2v(*p).add(from), 0, 4096 - from) } }
    match own { Some(f) => enter(key, f), None => if let Some(c) = CACHE.get().as_mut() { c.held = Some(key) } }
    Ok(to)
}

/// The page that has this page of a file. None: it can't be read, or there is no memory to keep its piece, and the next one takes its place.
pub fn frame(f: Later, off: u64) -> Option<u64> {
    let from = off / PIECE * PIECE;
    let p = piece((f.disk, f.sector + from / blk::SECTOR as u64, (f.len - from).min(PIECE))).ok()?[((off - from) / 4096) as usize];
    CACHE.get().as_ref().is_some_and(|c| !c.spare.contains(&p)).then_some(p)
}
/// Copies a part of a file. Less than asked for only where the file ends.
pub fn read(f: Later, off: u64, out: &mut [u8]) -> Result<usize, i32> {
    let len = (out.len() as u64).min(f.len.saturating_sub(off)) as usize;
    let mut done = 0;
    while done < len {
        let at = off + done as u64;
        let from = at / PIECE * PIECE;
        let frames = piece((f.disk, f.sector + from / blk::SECTOR as u64, (f.len - from).min(PIECE)))?;
        // From here on nothing asks for memory until the piece is copied.
        let mut skip = (at - from) as usize;
        while done < len && skip < PIECE as usize {
            let k = (4096 - skip % 4096).min(len - done);
            unsafe { core::ptr::copy_nonoverlapping(mem::p2v(frames[skip / 4096]).add(skip % 4096), out.as_mut_ptr().add(done), k) };
            (done, skip) = (done + k, skip + k);
        }
    }
    Ok(len)
}

/// Finds the disk that `list` belongs to, by the number both have, and makes the table. None: it isn't there, or the list
/// makes no sense on it.
pub fn init(list: &'static [u8]) -> Option<impl Iterator<Item = (&'static str, Later)>> {
    let word = |b: &[u8], o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    let sum = list.get(12..16).map(|b| word(b, 0))?;
    let mut found = None;
    'disks: for disk in 0..blk::disks() {
        let mut first = [0; blk::SECTOR];
        if blk::read(disk, 0, &mut first).is_err() || first[510..] != [0x55, 0xAA] { continue; }
        for i in 0..4 {
            let (start, mut b) = (word(&first, 454 + i * 16) as u64, [0; blk::SECTOR]);
            if start == 0 || blk::read(disk, start, &mut b).is_err() || b[510..] != [0x55, 0xAA] || word(&b, 67) != sum { continue; }
            found = Some((disk, start, (word(&b, 32) as u64).min(blk::sectors(disk).saturating_sub(start))));
            break 'disks;
        }
    }
    let (disk, start, sectors) = found?;
    let l = list::parse(list, sectors)?;
    let mut spare = [0; PAGES];
    for p in &mut spare { *p = mem::alloc_frame()?; }
    // At most half of memory.
    let n = (mem::usage().1 / 2 / PIECE) as usize / WAYS * WAYS;
    let slots = alloc::vec![Slot { key: (0, 0, 0), frames: [0; PAGES], used: 0, fresh: false }; n.max(WAYS)];
    *CACHE.get() = Some(Cache { slots, full: 0, clock: 0, hand: 0, spare, held: None });
    Some(l.files().map(move |f| (f.path, Later { disk, sector: start + f.sector, len: f.len })))
}
