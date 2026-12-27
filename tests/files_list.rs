//! The start-up disk's list of its files: written by `src/image.rs`, read by the loader and the kernel. No QEMU.
#[path = "../system/list.rs"]
mod list;
use axiom_host::image::{self, Files, START};
use list::{File, parse, size, write};

fn at(b: &[u8], o: usize) -> usize { u32::from_le_bytes(b[o..o + 4].try_into().unwrap()) as usize }
fn serial(disk: &[u8]) -> u32 { at(disk, START * 512 + 67) as u32 }
/// Follows FAT32 the way the firmware does, and gives back the file's bytes.
fn through_fat(disk: &[u8], path: &str) -> Option<Vec<u8>> {
    let p = &disk[START * 512..];
    let (per, fat, data) = (p[13] as usize * 512, 32 * 512, (32 + 2 * at(p, 36)) * 512);
    let chain = |mut c: usize| { let mut v = Vec::new(); while (2..0x0FFF_FFF8).contains(&c) { v.extend_from_slice(&p[data + (c - 2) * per..][..per]); c = at(p, fat + c * 4); } v };
    let (mut dir, mut found) = (chain(at(p, 44)), None);
    for part in path[1..].split('/') {
        let mut long: Vec<u16> = Vec::new();
        found = dir.chunks(32).take_while(|e| e[0] != 0).find_map(|e| {
            if e[11] == 0x0F { let mut v: Vec<u16> = (1..11).chain(14..26).chain(28..32).collect::<Vec<_>>().chunks(2).map(|i| u16::from_le_bytes([e[i[0]], e[i[1]]])).collect(); v.append(&mut long); long = v; return None; }
            let name = String::from_utf16_lossy(&core::mem::take(&mut long));
            (name.split('\0').next() == Some(part)).then(|| ((e[21] as usize) << 24 | (e[20] as usize) << 16 | (e[27] as usize) << 8 | e[26] as usize, at(e, 28)))
        });
        dir = chain(found?.0);
    }
    dir.truncate(found?.1);
    Some(dir)
}
fn some() -> Files {
    let mut f = Files::from([("/EFI/BOOT/BOOTX64.EFI".to_string(), vec![1; 3000]), ("/axiom/kernel.elf".into(), vec![2; 70_001]), ("/empty".into(), vec![]), ("/a/b/c/d".into(), b"deep".to_vec()), ("/a/b.x".into(), vec![3; 512]), ("/ünï/ç".into(), vec![4; 513])]);
    for i in 0..300u32 { f.insert(format!("/many/file {i}"), (0..i * 7).map(|n| (n ^ i) as u8).collect()); }
    f
}

#[test]
fn every_file_lies_where_the_list_says() {
    // The second disk is large enough for clusters of 4 kB.
    for large in [false, true] {
        let mut files = some();
        if large { files.insert("/large".into(), vec![9; 201 << 20]); }
        let disk = image::build(&files).unwrap();
        let bytes = through_fat(&disk, list::PATH).unwrap();
        let l = parse(&bytes, (disk.len() / 512 - START) as u64).expect("the list on the disk is refused");
        assert_eq!(l.sum, serial(&disk));
        let found: Vec<File> = l.files().collect();
        assert_eq!(found.iter().map(|f| f.path).collect::<Vec<_>>(), files.keys().filter(|p| !p.starts_with("/EFI")).map(|p| &p[..]).collect::<Vec<_>>());
        for f in found {
            let own = &files[f.path];
            assert_eq!(f.len, own.len() as u64);
            assert!(f.len == 0 && f.sector == 0 || disk[(START + f.sector as usize) * 512..][..own.len()] == own[..], "{}", f.path);
            assert!(large || through_fat(&disk, f.path).unwrap() == *own, "{}", f.path);
        }
    }
}
#[test]
fn a_list_belongs_to_one_disk() {
    let (one, mut files) = (image::build(&some()).unwrap(), some());
    assert_eq!(serial(&one), serial(&image::build(&files).unwrap()));
    files.insert("/one more".into(), vec![]);
    assert_ne!(serial(&one), serial(&image::build(&files).unwrap()));
    // The same names and lengths, but something else inside.
    let (before, mut other) = (image::build(&files).unwrap(), files.clone());
    other.get_mut("/a/b.x").unwrap()[5] ^= 1;
    assert_ne!(serial(&before), serial(&image::build(&other).unwrap()));
    // On a disc the volume lies elsewhere, and the kernel couldn't read it anyway.
    let disc = axiom_host::iso::build(&files, "").unwrap();
    assert!(!disc.windows(8).any(|w| w == b"AXLIST01"));
    files.insert(list::PATH.into(), vec![]);
    assert!(image::build(&files).is_err());
}
/// A list with these files, whatever they are.
fn made(files: &[(&str, u64, u64)]) -> Vec<u8> {
    let mut b = vec![0; size(files.iter().map(|f| f.0))];
    write(&mut b, 7, files.iter().map(|&(path, sector, len)| File { path, sector, len }));
    b
}
#[test]
fn a_list_that_makes_no_sense_is_refused() {
    let good = made(&[("/a", 1, 512), ("/a/b", 0, 0), ("/b", 9, 513)]);
    assert_eq!(parse(&good, 11).unwrap().files().count(), 3);
    assert!(parse(&good, 10).is_none(), "past the end");
    for n in 0..good.len() { assert!(parse(&good[..n], 11).is_none(), "cut to {n}"); }
    assert!(parse(&[&good[..], &[0]].concat(), 11).is_none(), "something left over");
    for n in 0..good.len() * 8 { let mut b = good.clone(); b[n / 8] ^= 1 << (n % 8); assert!(parse(&b, 11).is_none(), "bit {n}"); }
    let mut b = good.clone(); b[8..12].fill(0xFF); assert!(parse(&b, 11).is_none(), "too many");
    let long = format!("/{}", "x".repeat(4096));
    assert!(parse(&made(&[(&long[..4096], 0, 0)]), 11).is_some());
    for (what, files) in [("empty", &[("", 0, 0)][..]), ("too long", &[(&long[..], 0, 0)]), ("no slash", &[("a", 0, 0)]), ("up", &[("/a/../b", 0, 0)]), ("two slashes", &[("//a", 0, 0)]), ("a folder", &[("/a/", 0, 0)]), ("order", &[("/b", 0, 0), ("/a", 0, 0)]),
        ("twice", &[("/a", 0, 0), ("/a", 0, 0)]), ("nowhere", &[("/a", 0, 1)]), ("empty somewhere", &[("/a", 5, 0)]), ("wraps", &[("/a", u64::MAX, 512)]), ("wraps too", &[("/a", 1, u64::MAX)])] { assert!(parse(&made(files), 11).is_none(), "{what}"); }
}
/// The sum would hide nearly every mistake from the rest of the checks, so it is put right again.
#[test]
fn nonsense_in_a_list_does_no_harm() {
    let good = made(&[("/a", 1, 512), ("/a/b", 0, 0), ("/b", 9, 513), ("/programs/x", 2, 4096)]);
    let (mut seed, mut fine) = (0x9E37_79B9_7F4A_7C15u64, 0);
    let mut random = || { seed ^= seed << 13; seed ^= seed >> 7; seed ^= seed << 17; seed };
    for i in 0..200_000 {
        let mut b = if i % 4 == 0 { (0..random() % 90).map(|_| random() as u8).collect() } else { good.clone() };
        if b.len() < 24 { assert!(parse(&b, 100).is_none()); continue; }
        for _ in 0..random() % 4 { let n = random() as usize % b.len(); b[n] = random() as u8; }
        b[..8].copy_from_slice(b"AXLIST01");
        let sum = !b[16..].iter().fold(!0u32, |c, b| (0..8).fold(c ^ *b as u32, |c, _| c >> 1 ^ (c & 1) * 0xEDB8_8320));
        b[12..16].copy_from_slice(&sum.to_le_bytes());
        if let Some(l) = parse(&b, 100) { fine += 1; for f in l.files() { assert!(f.path.starts_with('/') && f.sector + f.len.div_ceil(512) <= 100); } }
    }
    assert!(fine > 1000, "only {fine} got through, so little was tested");
}
