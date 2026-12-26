//! Throws damaged save disks at the code that reads them. No virtual computer is needed: the
//! kernel, the launcher and this test all use the same file.
extern crate alloc;
#[path = "../system/kernel/src/save/format.rs"]
#[allow(dead_code)]
mod format;
use format::*;
use std::sync::atomic::{AtomicU64, Ordering::Relaxed};

const HALF: u64 = 200; // room for six of the largest batches `Dice` makes
const ROUNDS: u64 = 20_000;
type Item = (u8, u32, u64, Vec<u8>, Vec<u8>);

struct Dice(u64);
impl Dice {
    fn next(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 >> 11 }
    fn below(&mut self, n: u64) -> u64 { self.next() % n }
    fn bytes(&mut self, n: u64) -> Vec<u8> { (0..n).map(|_| self.next() as u8).collect() }
    fn batch(&mut self) -> Vec<Item> {
        (0..1 + self.below(4)).map(|_| {
            let kind = [FILE, FILE, FOLDER, LINK, GONE][self.below(5) as usize];
            let n = match kind { FILE => [0, 5, 468, 3000][self.below(4) as usize], LINK => 9, _ => 0 };
            let p = 1 + self.below(20);
            (kind, self.next() as u32 & 0o7777, self.next(), self.bytes(p), self.bytes(n))
        }).collect()
    }
}
/// Adds a batch, and gives back the sectors to write instead of writing them.
fn written(log: Log, items: &[Item]) -> (Log, Vec<(u64, Vec<u8>)>) {
    let mut out = vec![];
    let mut w = Writer::new(log, |at, b: &[u8]| { out.extend(b.chunks(SECTOR).enumerate().map(|(i, s)| (at + i as u64, s.to_vec()))); Ok(()) });
    for (kind, mode, time, path, data) in items { w.add(*kind, *mode, *time, path, data).unwrap(); }
    let log = w.finish().unwrap();
    (log, out)
}
fn put(disk: &mut [u8], sectors: &[(u64, Vec<u8>)]) { for (at, s) in sectors { disk[*at as usize * SECTOR..][..SECTOR].copy_from_slice(s); } }
fn read(disk: &[u8], head: Header) -> (Found, Vec<Vec<Item>>) {
    let mut got = vec![];
    let get = |at: u64, b: &mut [u8]| { b.copy_from_slice(&disk[at as usize * SECTOR..][..b.len()]); Ok(()) };
    let f = replay(head, (disk.len() / SECTOR) as u64, get, || 1 << 20, |b| got.push(b.into_iter().map(|e| (e.kind, e.mode, e.mtime, e.path, e.data)).collect()));
    assert_eq!(f.batches as usize, got.len());
    (f, got)
}
/// A disk with a few batches on it, over the remains of an older log.
fn disk(d: &mut Dice) -> (Vec<u8>, Log, Vec<Vec<Item>>) {
    let mut disk = vec![0; (FIRST + 2 * HALF) as usize * SECTOR];
    let head = Header { live: d.below(2) as u32, generation: 3, half: HALF };
    let mut log = Log::new(Header { generation: 1, ..head });
    while log.room() > 60 { let (l, s) = written(log, &d.batch()); put(&mut disk, &s); log = l; }
    let (mut log, mut all) = (Log::new(head), vec![]);
    for _ in 0..d.below(5) { let b = d.batch(); let (l, s) = written(log, &b); put(&mut disk, &s); log = l; all.push(b); }
    (disk, log, all)
}

/// Shares the rounds among this computer's processors, each share with its own dice.
fn rounds(seed: u64, f: impl Fn(u64, &mut Dice) + Sync) {
    let n = std::thread::available_parallelism().map_or(1, |n| n.get() as u64);
    std::thread::scope(|s| for t in 0..n { let f = &f; s.spawn(move || { let mut d = Dice(seed + t * 0x1_0001); for round in (t..ROUNDS).step_by(n as usize) { f(round, &mut d); } }); });
}

#[test]
fn the_sum_is_the_common_crc_32() {
    assert_eq!(crc(0, b"123456789"), 0xCBF4_3926);
    let b = Dice(9).bytes(1000);
    for cut in [0, 1, 7, 8, 500, 999] { assert_eq!(crc(crc(0, &b[..cut]), &b[cut..]), crc(0, &b)); }
}

#[test]
fn a_save_cut_off_at_any_point_leaves_whole_batches() {
    let both = [const { AtomicU64::new(0) }; 2];
    rounds(0x5EED_0001, |round, d| {
        let (mut disk, log, mut want) = disk(d);
        assert_eq!((read(&disk, log.head).1, read(&disk, log.head).0.log), (want.clone(), log), "round {round}");
        // Before a flush, a disk may have written any of the sectors, in any order.
        let last = d.batch();
        let (_, mut sectors) = written(log, &last);
        let odds = d.below(5);
        sectors.retain(|_| d.below(5) >= odds);
        put(&mut disk, &sectors);
        let (f, got) = read(&disk, log.head);
        let came = got.len() > want.len();
        both[came as usize].fetch_add(1, Relaxed);
        if came { want.push(last); }
        assert_eq!(got, want, "round {round}");
        assert!(f.whole);
        // The next save goes over what was left, and nothing of that may come back.
        let more = d.batch();
        let (l, s) = written(f.log, &more);
        put(&mut disk, &s);
        want.push(more);
        let (f, got) = read(&disk, log.head);
        assert_eq!((got, f.log), (want, l), "round {round}");
    });
    assert!(both.iter().all(|n| n.load(Relaxed) > 1000), "{both:?}");
}

#[test]
fn damage_never_gets_past_a_good_batch() {
    rounds(0x5EED_0002, |round, d| {
        let (mut disk, log, want) = disk(d);
        let start = log.head.start() as usize * SECTOR;
        match round % 4 {
            0 => for _ in 0..1 + d.below(6) { let at = start + d.below(log.at * 512 + 512) as usize; disk[at] ^= 1 << d.below(8); },
            1 => { let from = start + d.below(log.at * 512 + 512) as usize; let n = d.below(2000) as usize; let end = (from + n).min(disk.len()); let b = d.bytes((end - from) as u64); disk[from..end].copy_from_slice(&b); }
            2 => disk.truncate((d.below((disk.len() / SECTOR) as u64 + 1)) as usize * SECTOR),
            // Lengths are the dangerous part of a record.
            _ => { let at = start + d.below(log.at + 1) as usize * SECTOR + [16, 24, 28, 4][d.below(4) as usize]; let b = d.bytes(4); disk[at..at + 4].copy_from_slice(&b); }
        }
        let (f, got) = read(&disk, log.head);
        assert!(got.len() <= want.len() && got[..] == want[..got.len()], "round {round}");
        assert_eq!(f.whole, disk.len() as u64 >= log.head.disk() * SECTOR as u64, "round {round}");
    });
}

#[test]
fn what_cannot_be_read_now_is_not_given_up() {
    let mut d = Dice(0x5EED_0003);
    let head = Header { live: 0, generation: 1, half: HALF };
    let mut disk = vec![0; head.disk() as usize * SECTOR];
    let items: Vec<Item> = vec![(FILE, 0o644, 1, b"/a".to_vec(), d.bytes(50_000)), (FILE, 0o644, 1, b"/b".to_vec(), d.bytes(10))];
    let (_, s) = written(Log::new(head), &items);
    put(&mut disk, &s);
    let mut got = vec![];
    let f = replay(head, head.disk(), |at, b| { b.copy_from_slice(&disk[at as usize * SECTOR..][..b.len()]); Ok(()) }, || 40_000, |b| got.extend(b.into_iter().map(|e| e.path)));
    assert!(!f.whole && got == [b"/b".to_vec()], "a file too big for memory");
    let f = replay(head, head.disk(), |_, _| Err(5), || 1 << 20, |_| panic!("nothing was read"));
    assert!(!f.whole, "a disk that can't be read");
}

#[test]
fn only_a_disk_made_for_saving_counts() {
    let new = fresh(1000).unwrap();
    let h = Header::newest(&new).unwrap();
    assert_eq!((h.live, h.generation, h.half), (0, 1, 496));
    assert!(h.disk() <= 1000 && fresh(100).is_none());
    // The next header goes in the other sector, and until it is whole the old one counts.
    let (n, mut b) = (h.next(), new.clone());
    assert_ne!(n.sector(), h.sector());
    b[n.sector() as usize * SECTOR..][..SECTOR].copy_from_slice(&n.bytes());
    assert_eq!(Header::newest(&b), Some(n));
    b[n.sector() as usize * SECTOR + 17] ^= 1;
    assert_eq!(Header::newest(&b), Some(h));
    let mut d = Dice(4);
    for other in [vec![], vec![0; 1024], d.bytes(1024), new[..100].to_vec()] { assert_eq!(Header::newest(&other), None); }
}
