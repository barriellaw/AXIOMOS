//! `/axiom/files`: where each file lies on the start-up disk. Compiled into the host, the loader and the kernel. `docs/specs/27-disk-on-demand.md`
//! has the layout.
//!
//! The list comes from a disk, so nothing here may panic, or take memory because of a number in it.

pub const PATH: &str = "/axiom/files";
const MAGIC: &[u8; 8] = b"AXLIST01";
const HEAD: usize = 24;
const SUMMED: usize = 16;
const SECTOR: u64 = 512;
pub const LONGEST: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct File<'a> { pub path: &'a str, /** Counted from the start of the volume. 0 for an empty file. */ pub sector: u64, pub len: u64 }

pub fn crc(b: &[u8]) -> u32 { !b.iter().fold(!0u32, |c, b| (0..8).fold(c ^ *b as u32, |c, _| c >> 1 ^ (c & 1) * 0xEDB8_8320)) }
fn number(b: &[u8]) -> u64 { b.iter().rev().fold(0, |n, b| n << 8 | *b as u64) }

/// How long the list of files with these paths is.
#[allow(dead_code)]
pub fn size<'a>(paths: impl Iterator<Item = &'a str>) -> usize { HEAD + paths.map(|p| 18 + p.len()).sum::<usize>() }
/// Fills `out`, which is as long as `size` says, and gives back the list's sum. `contents` stands for what is in the files. The files come in the order of their paths, none longer than `LONGEST`.
#[allow(dead_code)]
pub fn write<'a>(out: &mut [u8], contents: u64, files: impl Iterator<Item = File<'a>>) -> u32 {
    let (mut at, mut n) = (HEAD, 0u32);
    for f in files {
        for b in [&f.sector.to_le_bytes()[..], &f.len.to_le_bytes(), &(f.path.len() as u16).to_le_bytes(), f.path.as_bytes()] { out[at..at + b.len()].copy_from_slice(b); at += b.len(); }
        n += 1;
    }
    out[SUMMED..HEAD].copy_from_slice(&contents.to_le_bytes());
    let sum = crc(&out[SUMMED..]);
    out[..8].copy_from_slice(MAGIC);
    out[8..12].copy_from_slice(&n.to_le_bytes());
    out[12..16].copy_from_slice(&sum.to_le_bytes());
    sum
}

/// Takes one file off the front.
fn next<'a>(b: &mut &'a [u8]) -> Option<File<'a>> {
    let (head, rest) = b.split_at_checked(18)?;
    let (path, rest) = rest.split_at_checked(number(&head[16..]) as usize)?;
    *b = rest;
    Some(File { path: core::str::from_utf8(path).ok()?, sector: number(&head[..8]), len: number(&head[8..16]) })
}
/// A list that was checked as a whole.
#[derive(Clone, Copy)]
pub struct List<'a> { files: &'a [u8], pub sum: u32 }
impl<'a> List<'a> { pub fn files(&self) -> impl Iterator<Item = File<'a>> + use<'a> { let mut b = self.files; core::iter::from_fn(move || next(&mut b)) } }

/// The list, if everything in it makes sense in a volume with this many sectors.
pub fn parse(b: &[u8], sectors: u64) -> Option<List<'_>> {
    let (head, files) = b.split_at_checked(HEAD)?;
    let sum = number(&head[12..16]) as u32;
    if head[..8] != *MAGIC || crc(&b[SUMMED..]) != sum { return None; }
    let (mut rest, mut last) = (files, "");
    for _ in 0..number(&head[8..12]) {
        let f = next(&mut rest)?;
        let named = f.path.len() <= LONGEST && f.path.strip_prefix('/')?.split('/').all(|p| !matches!(p, "" | "." | ".."));
        let there = if f.len == 0 { f.sector == 0 } else { f.sector != 0 && f.sector.checked_add(f.len.div_ceil(SECTOR)).is_some_and(|end| end <= sectors) };
        if !named || !there || f.path <= last { return None; }
        last = f.path;
    }
    rest.is_empty().then_some(List { files, sum })
}
