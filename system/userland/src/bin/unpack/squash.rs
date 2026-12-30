//! The file system behind the program in an AppImage: SquashFS 4.0. docs/specs/19-packages.md has its layout. It is read through a function that
//! `main.rs` gives, never whole: the file can be larger than the memory. Everything in it was downloaded. Nothing here makes a system call or
//! panics, all that can be checked is checked by `Image::open`, and no memory is taken because a number says so.
use super::{boxes::*, squeeze::{self, Sha256}};
use Bad::*;
use std::collections::{HashMap, HashSet};

/// Fills the whole piece from that place in the file. False: it can't be read.
pub type Read<'a> = dyn Fn(u64, &mut [u8]) -> bool + 'a;
const CUT: Bad = Damaged("it ends too early");
const SENSE: Bad = Damaged("its list of files makes no sense");
const DATA: Bad = Damaged("its packed data makes no sense");
/// A piece of a table, unpacked.
const PIECE: usize = 8192;
/// The most that all tables together may take, unpacked.
const TABLES: usize = 64 << 20;
/// The most that all paths, and all that links lead to, may take.
const TEXT: usize = 32 << 20;
const NONE: u32 = u32::MAX;

fn u16_at(b: &[u8], at: usize) -> usize { u16::from_le_bytes([b[at], b[at + 1]]) as usize }
fn u32_at(b: &[u8], at: usize) -> u32 { u32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]) }
fn u64_at(b: &[u8], at: usize) -> u64 { u32_at(b, at) as u64 | (u32_at(b, at + 4) as u64) << 32 }

/// Where the files begin: behind the last thing that belongs to the program.
pub fn behind(read: &Read, len: u64) -> Result<u64, Bad> {
    let mut h = [0; 64];
    if !read(0, &mut h) { return Err(CUT); }
    let (list, size, n) = (u64_at(&h, 40), u16_at(&h, 58), u16_at(&h, 60));
    if h[..6] != *b"\x7fELF\x02\x01" || size != 64 || n == 0 { return Err(Damaged("its program makes no sense")); }
    let mut end = list.checked_add(n as u64 * 64).filter(|e| *e <= len).ok_or(CUT)?;
    let mut all = vec![0; n * 64];
    if !read(list, &mut all) { return Err(CUT); }
    for s in all.chunks(64) {
        // One of kind 8 is made of zeros when the program starts, and isn't in the file.
        if u32_at(s, 4) != 8 { end = end.max(u64_at(s, 24).checked_add(u64_at(s, 32)).filter(|e| *e <= len).ok_or(CUT)?); }
    }
    Ok(end)
}

/// Where a file's bytes are. `rest` is what didn't fill a block: which fragment it is in, and where there.
pub struct Contents { pub size: u64, start: u64, blocks: Vec<u32>, rest: Option<(usize, usize)> }
/// `Hard` is another name for the file at that place in the list.
pub enum Kind { Folder, File(Contents), Link(String), Hard(usize) }
pub struct Thing { pub path: String, pub mode: u32, pub time: u64, pub what: Kind }
/// `all` has each folder before what is in it. `size` is what it will take once unpacked, at most, and `peak` the most memory it takes on the way there.
pub struct Image<'a> {
    read: &'a Read<'a>, at: u64, used: u64, way: usize, block: usize, sha256: Sha256,
    /// Pieces of tables by their place, with the place behind each.
    tables: HashMap<u64, (Vec<u8>, u64)>, taken: usize,
    /// How long all pieces and all fragments are in the file. Real ones don't lie in each other: a few bytes could stand for hours of unpacking.
    packed: u64,
    fragments: Vec<(u64, u32)>, held: Option<(usize, Vec<u8>)>,
    pub all: Vec<Thing>, pub size: u64, pub peak: u64,
}
/// A place in a table: which piece, and where in it.
type Place = (u64, usize);
/// How a block's length says that it is stored as it is, and how long it is.
fn length(v: u32) -> (usize, bool) { ((v & 0xFF_FFFF) as usize, v >> 24 & 1 == 1) }

impl<'a> Image<'a> {
    /// Reads all lists and checks them. A file system that takes more than `most` is only measured: it can't be written.
    pub fn open(read: &'a Read<'a>, at: u64, len: u64, most: u64, sha256: Sha256) -> Result<Image<'a>, Bad> {
        let mut h = [0; 96];
        if len.saturating_sub(at) < 96 || !read(at, &mut h) { return Err(CUT); }
        let (block, used) = (u32_at(&h, 12) as usize, u64_at(&h, 40));
        if h[..4] != *b"hsqs" || (u16_at(&h, 28), u16_at(&h, 30)) != (4, 0) { return Err(Unknown("another file system than SquashFS 4")); }
        let way = match u16_at(&h, 20) { w @ (1 | 4 | 6) => w, 2 => return Err(Unknown("lzma")), 3 => return Err(Unknown("lzo")), 5 => return Err(Unknown("lz4")), _ => return Err(SENSE) };
        if !(4096..=1 << 20).contains(&block) || !block.is_power_of_two() || block.trailing_zeros() as usize != u16_at(&h, 22) { return Err(SENSE); }
        if used < 96 || used > len - at { return Err(CUT); }
        let mut i = Image { read, at, used, way, block, sha256, tables: HashMap::new(), taken: 0, packed: 0, fragments: Vec::new(), held: None, all: Vec::new(), size: 0, peak: 0 };
        i.pieces(u32_at(&h, 16) as usize, u64_at(&h, 80))?;
        i.tree(u64_at(&h, 32), u64_at(&h, 64), u64_at(&h, 72), most)?;
        i.tables = HashMap::new();
        // The kernel keeps a file in one piece and makes it longer by copying it, so there has to be room for each twice while it is made.
        let mut sizes: Vec<u64> = i.all.iter().filter_map(|t| if let Kind::File(f) = &t.what { Some(f.size) } else { None }).collect();
        sizes.sort_unstable_by_key(|s| std::cmp::Reverse(*s));
        let mut before = 0u64;
        i.peak = i.size;
        for s in sizes { i.peak = i.peak.max(before.saturating_add(s.saturating_mul(2))); before = before.saturating_add(s); }
        Ok(i)
    }
    /// Bytes from the file system, if they are inside it.
    fn bytes(&self, from: u64, n: usize) -> Result<Vec<u8>, Bad> {
        if from < 96 || from.checked_add(n as u64).is_none_or(|e| e > self.used) { return Err(CUT); }
        let mut b = vec![0; n];
        if (self.read)(self.at + from, &mut b) { Ok(b) } else { Err(Damaged("a part of it can't be read")) }
    }
    fn unpacked(&self, b: &[u8], limit: usize) -> Result<Vec<u8>, Bad> {
        match self.way { 1 => squeeze::unzlib(b, limit), 4 => squeeze::unxz(b, limit, self.sha256), _ => squeeze::unzstd(b, limit) }.map_err(Bad::of)
    }
    fn packed(&mut self, n: usize) -> Result<(), Bad> { self.packed += n as u64; if self.packed > self.used { Err(SENSE) } else { Ok(()) } }
    /// The next `n` bytes of a table. They may go over from one piece into the next.
    fn take(&mut self, p: &mut Place, mut n: usize) -> Result<Vec<u8>, Bad> {
        let mut out = Vec::new();
        loop {
            if !self.tables.contains_key(&p.0) {
                let h = u16_at(&self.bytes(p.0, 2)?, 0);
                // What doesn't get shorter is stored as it is.
                if h & 0x7FFF > PIECE { return Err(SENSE); }
                self.packed(h & 0x7FFF)?;
                let b = self.bytes(p.0 + 2, h & 0x7FFF)?;
                let b = if h & 0x8000 != 0 { b } else { self.unpacked(&b, PIECE)? };
                self.taken += b.len() + 64;
                if b.is_empty() || b.len() > PIECE { return Err(SENSE); }
                if self.taken > TABLES { return Err(Unsafe(CROWD)); }
                self.tables.insert(p.0, (b, p.0 + 2 + (h & 0x7FFF) as u64));
            }
            let (b, next) = self.tables.get(&p.0).ok_or(SENSE)?;
            let part = b.get(p.1..).ok_or(SENSE)?;
            let part = &part[..n.min(part.len())];
            out.extend_from_slice(part);
            n -= part.len();
            p.1 += part.len();
            if n == 0 { return Ok(out); }
            // Only the last may be shorter.
            if b.len() != PIECE { return Err(CUT); }
            *p = (*next, 0);
        }
    }
    /// The list of blocks that hold the ends of many files.
    fn pieces(&mut self, n: usize, list: u64) -> Result<(), Bad> {
        // Many entries can lie in the same place. Each holds the end of a file at least.
        if n > MANY { return Err(Unsafe(CROWD)); }
        for i in 0..n.div_ceil(512) {
            let mut p = (u64_at(&self.bytes(list.checked_add(i as u64 * 8).ok_or(CUT)?, 8)?, 0), 0);
            let b = self.take(&mut p, (n - i * 512).min(512) * 16)?;
            for e in b.chunks(16) {
                let (start, len) = (u64_at(e, 0), u32_at(e, 8));
                if length(len).0 > self.block { return Err(SENSE); }
                if start < 96 || start.checked_add(length(len).0 as u64).is_none_or(|e| e > self.used) { return Err(CUT); }
                self.packed(length(len).0)?;
                self.fragments.push((start, len));
            }
        }
        Ok(())
    }
    /// Walks through all folders, with a list of those still to look into.
    fn tree(&mut self, root: u64, inodes: u64, lists: u64, most: u64) -> Result<(), Bad> {
        // Folders that were met, and where in `all` each file is: more names for one lead to the same place.
        let (mut met, mut files, mut text) = (HashSet::new(), HashMap::<u64, usize>::new(), 0);
        let mut todo = vec![(String::new(), root)];
        while let Some((path, at)) = todo.pop() {
            if let Some(i) = files.get(&at) {
                let Thing { mode, time, what: Kind::File(Contents { size, .. }), .. } = self.all[*i] else { return Err(SENSE) };
                self.count(size);
                self.all.push(Thing { path, mode, time, what: Kind::Hard(*i) });
                continue;
            }
            let mut p = (inodes.checked_add(at >> 16).ok_or(CUT)?, (at & 0xFFFF) as usize);
            let h = self.take(&mut p, 16)?;
            let (kind, mode, time) = (u16_at(&h, 0), (u16_at(&h, 2) & 0o777) as u32, u32_at(&h, 8) as u64);
            if path.is_empty() && !matches!(kind, 1 | 8) { return Err(SENSE); }
            let what = match kind {
                1 | 8 => {
                    // Without this, a folder inside itself would have no end.
                    if !met.insert(at) { return Err(Damaged("a folder in it is in two places")); }
                    let (block, size, offset) = if kind == 1 { let b = self.take(&mut p, 16)?; (u32_at(&b, 0), u16_at(&b, 8) as u32, u16_at(&b, 10)) } else { let b = self.take(&mut p, 24)?; (u32_at(&b, 8), u32_at(&b, 4), u16_at(&b, 18)) };
                    let inside = self.folder(&path, (lists.checked_add(block as u64).ok_or(CUT)?, offset), size.saturating_sub(3) as usize)?;
                    text += inside.iter().map(|i| i.0.len()).sum::<usize>();
                    if self.all.len() + todo.len() + inside.len() > MANY || text > TEXT { return Err(Unsafe(CROWD)); }
                    // The last one is taken first.
                    todo.extend(inside.into_iter().rev());
                    if path.is_empty() { continue; }
                    Kind::Folder
                }
                2 | 9 => {
                    let (start, size, fragment, offset) = if kind == 2 { let b = self.take(&mut p, 16)?; (u32_at(&b, 0) as u64, u32_at(&b, 12) as u64, u32_at(&b, 4), u32_at(&b, 8)) } else { let b = self.take(&mut p, 40)?; (u64_at(&b, 0), u64_at(&b, 8), u32_at(&b, 28), u32_at(&b, 32)) };
                    self.count(size);
                    let (whole, rest) = (size / self.block as u64, (size % self.block as u64) as usize);
                    let mut blocks = Vec::new();
                    // As large as the list of blocks may get, it is smaller than the files.
                    if self.size <= most {
                        let mut left = usize::try_from(whole + (fragment == NONE && rest > 0) as u64).map_err(|_| SENSE)?;
                        while left > 0 { let n = left.min(PIECE / 4); blocks.extend(self.take(&mut p, n * 4)?.chunks(4).map(|b| u32_at(b, 0))); left -= n; }
                        // Nor is any block longer than what comes out of it.
                        if blocks.iter().enumerate().any(|(i, b)| length(*b).0 as u64 > (size - i as u64 * self.block as u64).min(self.block as u64)) { return Err(SENSE); }
                        let long: u64 = blocks.iter().map(|b| length(*b).0 as u64).sum();
                        if long > 0 && start < 96 || start.checked_add(long).is_none_or(|e| e > self.used) { return Err(CUT); }
                    }
                    let rest = if fragment == NONE || rest == 0 { None } else {
                        if fragment as usize >= self.fragments.len() || offset as usize > self.block - rest { return Err(SENSE); }
                        Some((fragment as usize, offset as usize))
                    };
                    files.insert(at, self.all.len());
                    Kind::File(Contents { size, start, blocks, rest })
                }
                3 | 10 => { let n = u32_at(&self.take(&mut p, 8)?, 4) as usize; text += n; if n > LENGTH { return Err(Unsafe(LONG)); } if text > TEXT { return Err(Unsafe(CROWD)); } self.count(0); Kind::Link(leads(&self.take(&mut p, n)?)?) }
                4..=7 | 11..=14 => return Err(Unsafe(STRANGE)),
                _ => return Err(SENSE),
            };
            if let Kind::Folder = what { self.count(0); }
            self.all.push(Thing { path, mode, time, what });
        }
        Ok(())
    }
    /// Files take whole pages of memory, and each name takes some too.
    fn count(&mut self, size: u64) { self.size = self.size.saturating_add(size.checked_next_multiple_of(4096).unwrap_or(u64::MAX)).saturating_add(1024); }
    /// The names in a folder, and which inode each leads to.
    fn folder(&mut self, path: &str, mut p: Place, mut left: usize) -> Result<Vec<(String, u64)>, Bad> {
        let (mut all, mut names, mut text) = (Vec::new(), HashSet::new(), 0);
        while left > 0 {
            left = left.checked_sub(12).ok_or(SENSE)?;
            let h = self.take(&mut p, 12)?;
            let (n, block) = (u32_at(&h, 0) as usize + 1, u32_at(&h, 4) as u64);
            if n > 256 { return Err(SENSE); }
            for _ in 0..n {
                let e = self.take(&mut p, 8)?;
                let len = u16_at(&e, 6) + 1;
                left = left.checked_sub(8 + len).ok_or(SENSE)?;
                let name = self.take(&mut p, len)?;
                if name.contains(&0) || name.contains(&b'/') || matches!(&name[..], b"." | b"..") { return Err(Damaged("a name in it makes no sense")); }
                let full = fitting(&if path.is_empty() { name.clone() } else { [path.as_bytes(), b"/", &name].concat() })?;
                if !names.insert(name) { return Err(Damaged(TWICE)); }
                text += full.len();
                if all.len() == MANY || text > TEXT { return Err(Unsafe(CROWD)); }
                all.push((full, block << 16 | u16_at(&e, 0) as u64));
            }
        }
        Ok(all)
    }
    /// Files are written in this order: the largest first, as `peak` reckons, and those shorter than a block by the fragment they are in, so that each is
    /// unpacked once.
    pub fn order(&self, f: &Contents) -> (std::cmp::Reverse<u64>, usize) { (std::cmp::Reverse(if f.size < self.block as u64 { 0 } else { f.size }), f.rest.map_or(0, |r| r.0 + 1)) }
    /// Hands out a file's bytes, one block at a time. False: `out` didn't want any more.
    pub fn write(&mut self, f: &Contents, out: &mut dyn FnMut(&[u8]) -> bool) -> Result<bool, Bad> {
        let (mut from, mut left) = (f.start, f.size);
        for v in &f.blocks {
            let (n, (len, stored)) = (left.min(self.block as u64) as usize, length(*v));
            let b = if len == 0 { vec![0; n] } else { let b = self.bytes(from, len)?; if stored { b } else { self.unpacked(&b, n)? } };
            if b.len() != n { return Err(DATA); }
            if !out(&b) { return Ok(false); }
            (from, left) = (from + len as u64, left - n as u64);
        }
        let Some((i, at)) = f.rest else { return if left == 0 { Ok(true) } else { Err(DATA) } };
        if self.held.as_ref().is_none_or(|h| h.0 != i) {
            let (start, v) = *self.fragments.get(i).ok_or(DATA)?;
            let (len, stored) = length(v);
            let b = self.bytes(start, len)?;
            self.held = Some((i, if stored { b } else { self.unpacked(&b, self.block)? }));
        }
        let b = self.held.as_ref().and_then(|h| h.1.get(at..at + left as usize)).ok_or(DATA)?;
        Ok(out(b))
    }
}
