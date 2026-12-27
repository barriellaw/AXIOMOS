//! Packs AXIOM into an ISO file: a disc that UEFI firmware can start from.
//!
//! The disc (ISO 9660) holds two files anyone can see, `BUILD.TXT` and `AXIOM.IMG`. The second is
//! the FAT32 volume of the start-up disk, and the disc's start-up list (El Torito) points at it.
use crate::image;
use std::io;

const BLOCK: usize = 2048;
const CATALOG: usize = 19;
const TABLES: [usize; 2] = [20, 21]; // the list of folders, once for each byte order
const ROOT: usize = 22;
const TEXT: usize = 23;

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

/// Makes the disc. `about` is what `BUILD.TXT` says.
pub fn build(files: &image::Files, about: &str) -> io::Result<Vec<u8>> {
    let disk = image::build_plain(files)?;
    let volume = &disk[image::START * image::SECTOR..];
    let boot = TEXT + about.len().div_ceil(BLOCK).max(1);
    let blocks = boot + volume.len().div_ceil(BLOCK);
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
    // "up to the end of the disc", which is why the volume comes last.
    put(CATALOG, 40, &(boot as u32).to_le_bytes());
    put(boot, 0, volume);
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
}
