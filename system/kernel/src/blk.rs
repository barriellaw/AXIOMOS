//! The disk driver: reads and writes virtio disks in sectors of 512 bytes.
//!
//! A request is waited for on the spot and nothing else runs meanwhile, but keys are still heard. Switching tasks here
//! would need a way to tell that a task's own stack is in use: `task::spawn` names a current task
//! while it still runs on the boot stack.
use alloc::{vec, vec::Vec};
use crate::{arch::{self, Global}, log, mem, pci, ps2, virtio};

pub const SECTOR: usize = 512;
const PAGES: usize = 32;
const PATIENCE: u64 = 10_000_000_000;

/// `head` holds a request's header and, 16 bytes in, the byte the disk answers with.
struct Disk { dev: virtio::Device, q: virtio::Queue, head: u64, data: Vec<u64>, sectors: u64, locked: bool, dead: bool }
static DISKS: Global<Vec<Disk>> = Global::new(Vec::new());

const PARTS: u32 = 2;
const READ_ONLY: u32 = 5;
const FLUSH: u32 = 9;

fn open(d: &pci::Device) -> Option<Disk> {
    let dev = virtio::Device::open(d, 1 << PARTS | 1 << READ_ONLY | 1 << FLUSH)?;
    let no = |why: &str| { log!("[axiom] the disk at {:02x}:{:02x}.{} can't be used: {why}", d.bus, d.dev, d.func); dev.stop(); None };
    let Some(q) = dev.queue(0) else { return no("it has no queue") };
    if q.size() < 3 { return no("its queue is too short"); }
    // Two parts of every request are the header and the answer; the rest can be data.
    let most = if dev.has(PARTS) { dev.config(12).max(1) as usize } else { 1 };
    let Some(head) = mem::alloc_frame() else { return no("there isn't enough memory") };
    let Some(data) = (0..PAGES.min(most).min(q.size() - 2)).map(|_| mem::alloc_frame()).collect() else { return no("there isn't enough memory") };
    dev.start();
    let sectors = (dev.config(4) as u64) << 32 | dev.config(0) as u64;
    Some(Disk { locked: dev.has(READ_ONLY), dev, q, head, data, sectors, dead: false })
}

/// Finds the disks. One with a start-up sector is never written to, and neither is one whose
/// first sector can't be read, because it might be the same.
pub fn init() {
    for d in pci::all().iter().filter(|d| d.vendor == 0x1AF4 && matches!(d.device, 0x1001 | 0x1042)) { if let Some(k) = open(d) { DISKS.get().push(k); } }
    for i in 0..disks() {
        log!("[axiom] disk {i}: {} MB", sectors(i) >> 11);
        let mut first = [0; SECTOR];
        let r = read(i, 0, &mut first);
        match r {
            Ok(()) if first[510..] == [0x55, 0xAA] => log!("[axiom] disk {i} reads"),
            Ok(()) => continue,
            Err(e) => log!("[axiom] disk {i} can't be read: error {e}"),
        }
        DISKS.get()[i].locked = true;
    }
}

pub fn disks() -> usize { DISKS.get().len() }
/// The size of a disk; 0 when there is no such disk.
pub fn sectors(disk: usize) -> u64 { DISKS.get().get(disk).map_or(0, |d| d.sectors) }

/// Whether a disk may not be written to.
pub fn locked(disk: usize) -> bool { DISKS.get().get(disk).is_none_or(|d| d.locked) }

/// The disk, once it is clear that it can do what is asked.
fn check(disk: usize, sector: u64, len: usize) -> Result<&'static mut Disk, i32> {
    let d = DISKS.get().get_mut(disk).ok_or(19)?;
    if len % SECTOR != 0 || sector.checked_add((len / SECTOR) as u64).is_none_or(|end| end > d.sectors) { return Err(22); }
    if d.dead { Err(5) } else { Ok(d) }
}

impl Disk {
    /// Sends one request about the first `len` bytes of the data pages and waits for the answer.
    fn ask(&mut self, kind: u32, sector: u64, len: usize) -> Result<(), i32> {
        let head = mem::p2v(self.head);
        unsafe {
            (head as *mut [u32; 2]).write_volatile([kind, 0]);
            (head.add(8) as *mut u64).write_volatile(sector);
            head.add(16).write_volatile(0xFF);
        }
        let mut parts = vec![(self.head, 16, false)];
        parts.extend(self.data.iter().take(len.div_ceil(4096)).enumerate().map(|(i, p)| (*p, (len - i * 4096).min(4096) as u32, kind == 0)));
        parts.push((self.head + 16, 1, true));
        let token = self.q.send(&parts).ok_or(5)?;
        let end = arch::now_ns() + PATIENCE;
        while self.q.done().is_none_or(|(t, _)| t != token) {
            if arch::now_ns() > end {
                self.dead = true;
                log!("[axiom] a disk stopped answering and won't be used again");
                self.dev.stop();
                return Err(5);
            }
            ps2::listen();
            // Sound can't wait for a long save. Only then: while something is read, `lazy` may hold on to memory that asking for some takes back.
            if kind != 0 { crate::snd::poll(); }
            core::hint::spin_loop();
        }
        crate::random::moment();
        if unsafe { head.add(16).read_volatile() } == 0 { Ok(()) } else { Err(5) }
    }
}

/// Reads whole sectors. `out` is the kernel's own memory, never a program's.
pub fn read(disk: usize, sector: u64, out: &mut [u8]) -> Result<(), i32> {
    let d = check(disk, sector, out.len())?;
    let most = d.data.len() * 4096;
    for (i, part) in out.chunks_mut(most).enumerate() {
        d.ask(0, sector + (i * most / SECTOR) as u64, part.len())?;
        for (to, p) in part.chunks_mut(4096).zip(&d.data) { unsafe { core::ptr::copy_nonoverlapping(mem::p2v(*p), to.as_mut_ptr(), to.len()) } }
    }
    Ok(())
}
/// The same into pages that needn't lie side by side.
pub fn read_pages(disk: usize, sector: u64, len: usize, out: &[u64]) -> Result<(), i32> {
    let d = check(disk, sector, len)?;
    let (most, mut done) = (d.data.len(), 0);
    for part in out[..len.div_ceil(4096)].chunks(most) {
        let n = (len - done).min(part.len() * 4096);
        d.ask(0, sector + (done / SECTOR) as u64, n)?;
        for (to, p) in part.iter().zip(&d.data) { unsafe { core::ptr::copy_nonoverlapping(mem::p2v(*p), mem::p2v(*to), 4096) } }
        done += n;
    }
    Ok(())
}
/// Writes whole sectors from the kernel's own memory. Only `flush` makes them last.
pub fn write(disk: usize, sector: u64, data: &[u8]) -> Result<(), i32> {
    if DISKS.get().get(disk).is_some_and(|d| d.locked) { return Err(30); }
    let d = check(disk, sector, data.len())?;
    let most = d.data.len() * 4096;
    for (i, part) in data.chunks(most).enumerate() {
        for (from, p) in part.chunks(4096).zip(&d.data) { unsafe { core::ptr::copy_nonoverlapping(from.as_ptr(), mem::p2v(*p), from.len()) } }
        d.ask(1, sector + (i * most / SECTOR) as u64, part.len())?;
    }
    Ok(())
}
/// Has the disk put everything written so far where it lasts.
pub fn flush(disk: usize) -> Result<(), i32> {
    let d = check(disk, 0, 0)?;
    if d.dev.has(FLUSH) { d.ask(4, 0, 0) } else { Ok(()) }
}

/// For the test that attaches a second disk. Only someone outside the virtual computer can ask for
/// it. What it writes is worked out again in `a_second_disk_keeps_what_is_written`.
pub fn self_check() {
    let code = |r: Result<(), i32>| r.err().unwrap_or(0);
    let (n, start) = (sectors(1), DISKS.get().iter().position(|d| d.locked).unwrap_or(0));
    if n < 2048 { log!("[axiom] the disk check needs a second disk of 1 MB or more"); return; }
    let own = |from: u64, count: u64| -> Vec<u8> { (from * 64..(from + count) * 64).flat_map(|w| (w ^ 0x4158_494F_4D00_0000).to_le_bytes()).collect() };
    let (middle, last) = (own(n / 2, 299), own(n - 1, 1));
    let (mut a, mut b) = (vec![0; middle.len()], vec![0; last.len()]);
    let r = read(1, n / 2, &mut a).and_then(|_| read(1, n - 1, &mut b));
    if let Err(e) = r { log!("[axiom] disk 1 failed: error {e}"); return; }
    if a == middle && b == last { log!("[axiom] disk 1 remembered"); return; }
    let mut lots = vec![0; 601 * SECTOR];
    let r = read(1, 3, &mut lots);
    log!("[axiom] disk 1 sum {:016x}, error {}", lots.iter().fold(0xCBF2_9CE4_8422_2325u64, |h, b| (h ^ *b as u64).wrapping_mul(0x100_0000_01B3)), code(r));
    log!("[axiom] disk refusals: start-up {}, past the end {}, wrapped {}, odd length {}, missing {}",
        code(write(start, 0, &last)), code(write(1, n - 1, &middle)), code(write(1, u64::MAX, &last)), code(write(1, 0, &last[1..])), code(write(9, 0, &last)));
    let r = write(1, n / 2, &middle).and_then(|_| write(1, n - 1, &last)).and_then(|_| flush(1));
    log!("[axiom] disk 1 written: error {}", code(r));
}
