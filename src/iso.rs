//! Packs AXIOM into an ISO file: a disc that UEFI firmware can start from.
//!
//! The disc (ISO 9660) holds two files anyone can see, `BUILD.TXT` and `AXIOM.IMG`. The second is
//! the FAT32 volume of the start-up disk, and the disc's start-up list (El Torito) points at it.
//!
//! Written to a USB stick block for block, the same file has to start too, and a stick is read as a disk. So the first
//! 32 KB, which a CD leaves unused, hold a partition table (GPT) that points at the same volume, and
//! a second copy of it ends the file.
use crate::image::{self, list::crc};
use std::{hash::{DefaultHasher, Hasher}, io};

const BLOCK: usize = 2048;
const CATALOG: usize = 19;
const TABLES: [usize; 2] = [20, 21]; // the list of folders, once for each byte order
const ROOT: usize = 22;
const TEXT: usize = 23;
const SECTOR: usize = 512; // a stick's blocks
const ENTRIES: usize = 128 * 128; // what a partition table's list takes
const TAIL: usize = (ENTRIES + SECTOR).div_ceil(BLOCK); // blocks for its second copy
/// The kind "EFI system partition", as it lies on a disk.
const EFI: [u8; 16] = [0x28, 0x73, 0x2A, 0xC1, 0x1F, 0xF8, 0xD2, 0x11, 0xBA, 0x4B, 0x00, 0xA0, 0xC9, 0x3E, 0xC9, 0x3B];

/// Numbers are written twice, in both byte orders.
fn both(n: u32) -> [u8; 8] { let mut b = [0; 8]; b[..4].copy_from_slice(&n.to_le_bytes()); b[4..].copy_from_slice(&n.to_be_bytes()); b }
fn both16(n: u16) -> [u8; 4] { let mut b = [0; 4]; b[..2].copy_from_slice(&n.to_le_bytes()); b[2..].copy_from_slice(&n.to_be_bytes()); b }

/// One line of a folder. The dates stay empty, so the same files always give the same disc.
fn record(name: &[u8], at: usize, len: usize, folder: bool) -> Vec<u8> {
    let mut r = vec![0u8; (33 + name.len()).next_multiple_of(2)];
    r[0] = r.len() as u8;
    r[2..10].copy_from_slice(&both(at as u32));
    r[10..18].copy_from_slice(&both(len as u32));
    r[25] = if folder { 2 } else { 0 };
    r[28..32].copy_from_slice(&both16(1));
    r[32] = name.len() as u8;
    r[33..33 + name.len()].copy_from_slice(name);
    r
}

/// The number of the disk or of its partition. The same files give the same one.
fn id(volume: &[u8], which: u8) -> [u8; 16] {
    let mut b = [0; 16];
    for (i, half) in b.chunks_mut(8).enumerate() {
        let mut h = DefaultHasher::new();
        h.write(&[which, i as u8]);
        h.write(volume);
        half.copy_from_slice(&h.finish().to_le_bytes());
    }
    // Version 8, a UUID made in one's own way.
    b[7] = b[7] & 0x0F | 0x80;
    b[8] = b[8] & 0x3F | 0x80;
    b
}
/// The partition table of a stick: one partition, `len` bytes of the volume from byte `from`.
fn partitions(out: &mut [u8], from: usize, len: usize) {
    let n = out.len() / SECTOR;
    let (disk, part) = (id(&out[from..from + len], 0), id(&out[from..from + len], 1));
    let mut list = vec![0; ENTRIES];
    list[..16].copy_from_slice(&EFI);
    list[16..32].copy_from_slice(&part);
    list[32..40].copy_from_slice(&((from / SECTOR) as u64).to_le_bytes());
    list[40..48].copy_from_slice(&((from / SECTOR + len.div_ceil(SECTOR) - 1) as u64).to_le_bytes());
    for (at, other, entries) in [(1, n - 1, 2), (n - 1, 1, n - 1 - ENTRIES / SECTOR)] {
        out[entries * SECTOR..][..ENTRIES].copy_from_slice(&list);
        let h = &mut out[at * SECTOR..][..92];
        h[..16].copy_from_slice(b"EFI PART\0\0\x01\0\x5c\0\0\0");
        // Where this header is, where the other one is, and the first and last blocks a partition may have.
        for (o, v) in [(24, at), (32, other), (40, 2 + ENTRIES / SECTOR), (48, n - 2 - ENTRIES / SECTOR), (72, entries)] { h[o..o + 8].copy_from_slice(&(v as u64).to_le_bytes()); }
        h[56..72].copy_from_slice(&disk);
        for (o, v) in [(80, 128), (84, 128), (88, crc(&list))] { h[o..o + 4].copy_from_slice(&u32::to_le_bytes(v)); }
        let sum = crc(h);
        h[16..20].copy_from_slice(&sum.to_le_bytes());
    }
    // The old kind of table, with one entry over everything, so that nobody takes the disk for empty.
    out[446..462].copy_from_slice(&[0, 0, 2, 0, 0xEE, 0xFF, 0xFF, 0xFF, 1, 0, 0, 0, 0, 0, 0, 0]);
    out[458..462].copy_from_slice(&u32::try_from(n - 1).unwrap_or(u32::MAX).to_le_bytes());
    out[510..512].copy_from_slice(&[0x55, 0xAA]);
}

/// Makes the disc. `about` is what `BUILD.TXT` says.
pub fn build(files: &image::Files, about: &str) -> io::Result<Vec<u8>> {
    let disk = image::build_plain(files)?;
    let volume = &disk[image::START * image::SECTOR..];
    let boot = TEXT + about.len().div_ceil(BLOCK).max(1);
    let blocks = boot + volume.len().div_ceil(BLOCK) + TAIL;
    // A folder's line has 32 bits for a file's size.
    if volume.len() as u64 > u32::MAX as u64 { return Err(io::Error::other("AXIOM and its programs are too big for one disc (4 GB or more)")); }
    let mut out = vec![0u8; blocks * BLOCK];
    let mut put = |block: usize, at: usize, b: &[u8]| out[block * BLOCK + at..][..b.len()].copy_from_slice(b);

    for (block, kind) in [(16, 1u8), (17, 0), (18, 255)] { put(block, 0, &[kind]); put(block, 1, b"CD001\x01"); }
    // The disc's description. Text fields are filled up with spaces, dates with "not given".
    for (at, len) in [(8, 64), (190, 623)] { put(16, at, &vec![b' '; len]); }
    put(16, 40, b"AXIOM");
    put(16, 80, &both(blocks as u32));
    for at in [120, 124] { put(16, at, &both16(1)); }
    put(16, 128, &both16(BLOCK as u16));
    put(16, 132, &both(10));
    put(16, 140, &(TABLES[0] as u32).to_le_bytes());
    put(16, 148, &(TABLES[1] as u32).to_be_bytes());
    put(16, 156, &record(&[0], ROOT, BLOCK, true));
    for i in 0..4 { put(16, 813 + i * 17, b"0000000000000000\0"); }
    put(16, 881, &[1]);
    put(TABLES[0], 0, &[1, 0, ROOT as u8, 0, 0, 0, 1, 0, 0, 0]);
    put(TABLES[1], 0, &[1, 0, 0, 0, 0, ROOT as u8, 0, 1, 0, 0]);
    let list = [record(&[0], ROOT, BLOCK, true), record(&[1], ROOT, BLOCK, true), record(b"AXIOM.IMG;1", boot, volume.len(), false), record(b"BUILD.TXT;1", TEXT, about.len(), false)];
    put(ROOT, 0, &list.concat());
    put(TEXT, 0, about.as_bytes());

    // Where to start from.
    put(17, 7, b"EL TORITO SPECIFICATION");
    put(17, 71, &(CATALOG as u32).to_le_bytes());
    let mut check = [0u8; 32];
    (check[0], check[1], check[30], check[31]) = (1, 0xEF, 0x55, 0xAA); // 0xEF: for UEFI
    check[4..9].copy_from_slice(b"AXIOM");
    let sum = check.chunks(2).fold(0u16, |s, c| s.wrapping_add(u16::from_le_bytes([c[0], c[1]])));
    check[28..30].copy_from_slice(&sum.wrapping_neg().to_le_bytes());
    put(CATALOG, 0, &check);
    put(CATALOG, 32, &[0x88]);
    // The volume's length stays 0. The field is too small for it, and UEFI takes 0 to mean
    // "up to the end of the disc", which is why only the table's second copy follows the volume: the
    // volume says its own size, so what comes after it isn't taken for part of it.
    put(CATALOG, 40, &(boot as u32).to_le_bytes());
    put(boot, 0, volume);
    // "Hidden sectors", in the boot sector and its spare: a CD has no use for it, a stick's partition begins here.
    for sector in [0, 6] { put(boot, sector * SECTOR + 28, &((boot * BLOCK / SECTOR) as u32).to_le_bytes()); }
    partitions(&mut out, boot * BLOCK, volume.len());
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn at(b: &[u8], o: usize) -> usize { u32::from_le_bytes(b[o..o + 4].try_into().unwrap()) as usize }
    #[test]
    fn the_disc_leads_to_its_text_and_its_volume() {
        let files = image::Files::from([("/a".to_string(), b"x".to_vec())]);
        for len in [0, 5, 2048, 5000] {
            let about = "t".repeat(len);
            let d = build(&files, &about).unwrap();
            assert_eq!(&d[16 * BLOCK..16 * BLOCK + 7], b"\x01CD001\x01");
            assert_eq!(at(&d, 16 * BLOCK + 80) * BLOCK, d.len());
            let (mut o, mut found) = (at(&d, 16 * BLOCK + 156 + 2) * BLOCK, vec![]);
            while d[o] != 0 { found.push((d[o + 33..o + 33 + d[o + 32] as usize].to_vec(), at(&d, o + 2) * BLOCK, at(&d, o + 10))); o += d[o] as usize; }
            assert_eq!(found[3].0, b"BUILD.TXT;1");
            assert_eq!(&d[found[3].1..][..found[3].2], about.as_bytes());
            let c = at(&d, 17 * BLOCK + 71) * BLOCK;
            assert_eq!(d[c..c + 32].chunks(2).fold(0u16, |s, c| s.wrapping_add(u16::from_le_bytes([c[0], c[1]]))), 0);
            let boot = at(&d, c + 40) * BLOCK;
            assert_eq!((boot, &d[boot + 82..boot + 87]), (found[2].1, &b"FAT32"[..]));
        }
    }
    /// What a stick is found by: the partition table, which the CD's own lists know nothing of.
    #[test]
    fn the_partition_table_leads_to_the_volume() {
        let files = image::Files::from([("/a".to_string(), b"x".to_vec())]);
        for len in [0, 5, 2048, 5000] {
            let d = build(&files, &"t".repeat(len)).unwrap();
            assert_eq!(d, build(&files, &"t".repeat(len)).unwrap(), "the same files give another file");
            let n = d.len() / 512;
            assert_eq!(d.len() % BLOCK, 0);
            let wide = |o: usize| u64::from_le_bytes(d[o..o + 8].try_into().unwrap()) as usize;
            // The old-style table, which says only that there is a newer one.
            assert_eq!((d[446 + 4], at(&d, 446 + 8), at(&d, 446 + 12), &d[510..512]), (0xEE, 1, n - 1, &[0x55, 0xAA][..]));
            assert!(d[462..510].iter().all(|&b| b == 0));
            let header = |block: usize, other: usize, entries: usize| {
                let h = &d[block * 512..][..512];
                assert_eq!((&h[..8], at(h, 8), at(h, 12)), (&b"EFI PART"[..], 0x10000, 92));
                let mut own = h[..92].to_vec();
                own[16..20].fill(0);
                assert_eq!(at(h, 16) as u32, image::list::crc(&own));
                assert_eq!([24, 32, 40, 48, 72].map(|o| wide(block * 512 + o)), [block, other, 34, n - 34, entries]);
                assert_eq!((at(h, 80), at(h, 84)), (128, 128));
                assert_eq!(at(h, 88) as u32, image::list::crc(&d[entries * 512..][..128 * 128]));
                h[56..72].to_vec()
            };
            assert_eq!(header(1, n - 1, 2), header(n - 1, 1, n - 33));
            let e = &d[1024..1024 + 128];
            assert_eq!(d[1024..1024 + 16384], d[(n - 33) * 512..][..16384]);
            assert!(d[1024 + 128..1024 + 16384].iter().all(|&b| b == 0));
            // EFI system partition: C12A7328-F81F-11D2-BA4B-00A0C93EC93B, the first three parts backwards.
            assert_eq!(e[..16], [0x28, 0x73, 0x2A, 0xC1, 0x1F, 0xF8, 0xD2, 0x11, 0xBA, 0x4B, 0x00, 0xA0, 0xC9, 0x3E, 0xC9, 0x3B]);
            assert!(e[16..32] != [0; 16] && e[16..32] != header(1, n - 1, 2)[..]);
            let (first, last) = (wide(1024 + 32), wide(1024 + 40));
            // Where the CD's start-up list points, and as long as the volume says it is.
            let c = at(&d, 17 * BLOCK + 71) * BLOCK;
            assert_eq!(first * 512, at(&d, c + 40) * BLOCK);
            assert_eq!(last - first + 1, at(&d, first * 512 + 32));
            // The volume, and its spare copy of the first sector, say where the partition begins.
            assert_eq!([first, first + 6].map(|s| at(&d, s * 512 + 28)), [first; 2]);
            assert!(last <= n - 34);
        }
    }
}
