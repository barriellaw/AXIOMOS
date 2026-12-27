//! AXIOM's boot loader: started by the computer's UEFI firmware, it finds the
//! kernel and the list of files on the start-up disk, or reads every file into memory when the
//! kernel couldn't read them later, builds the first page tables and jumps to the kernel.
#![no_std]
#![no_main]
extern crate alloc;
use alloc::{string::String, vec::Vec};
use core::{alloc::{GlobalAlloc, Layout}, arch::asm, ptr::null_mut};

#[path = "../../bootinfo.rs"]
mod bootinfo;
use bootinfo::*;
#[path = "../../list.rs"]
mod list;
#[path = "../../kept.rs"]
mod kept;

static mut ST: usize = 0;
unsafe fn at<T: Copy>(base: usize, off: usize) -> T { unsafe { *((base + off) as *const T) } }
fn st() -> usize { unsafe { ST } }
fn bs() -> usize { unsafe { at(st(), 96) } }

macro_rules! efi { ($base:expr, $off:expr, ($($t:ty),*), $($a:expr),*) => {{
    let b: usize = $base;
    let f: extern "efiapi" fn($($t),*) -> usize = unsafe { core::mem::transmute(at::<usize>(b, $off)) };
    f($($a),*)
}}; }

struct Pool;
unsafe impl GlobalAlloc for Pool {
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let mut p = null_mut();
        // Pool memory is 8-byte aligned, which covers everything allocated here.
        if efi!(bs(), 64, (u32, usize, *mut *mut u8), 2, l.size(), &mut p) != 0 { return null_mut(); }
        p
    }
    unsafe fn dealloc(&self, p: *mut u8, _: Layout) { efi!(bs(), 72, (*mut u8), p); }
}
#[global_allocator]
static POOL: Pool = Pool;

fn print(s: &str) {
    let mut w: Vec<u16> = s.encode_utf16().collect();
    w.extend([13, 10, 0]);
    let out: usize = unsafe { at(st(), 64) };
    efi!(out, 8, (usize, *const u16), out, w.as_ptr());
}
fn die(s: &str) -> ! {
    print("AXIOM could not start:");
    print(s);
    efi!(bs(), 248, (usize), 10_000_000);
    loop { unsafe { asm!("hlt") } }
}
#[panic_handler]
fn panic(_: &core::panic::PanicInfo) -> ! { die("the boot loader failed") }

fn pages(n: usize) -> u64 {
    let mut addr = 0u64;
    if efi!(bs(), 40, (u32, u32, usize, *mut u64), 0, 2, n, &mut addr) != 0 { die("not enough memory"); }
    unsafe { core::ptr::write_bytes(addr as *mut u8, 0, n * 4096) };
    addr
}

type Guid = [u8; 16];
const LOADED_IMAGE: Guid = [0xa1,0x31,0x1b,0x5b,0x62,0x95,0xd2,0x11,0x8e,0x3f,0,0xa0,0xc9,0x69,0x72,0x3b];
const FILE_SYSTEM: Guid = [0x22,0x5b,0x4e,0x96,0x59,0x64,0xd2,0x11,0x8e,0x39,0,0xa0,0xc9,0x69,0x72,0x3b];
const GRAPHICS: Guid = [0xde,0xa9,0x42,0x90,0xdc,0x23,0x38,0x4a,0x96,0xfb,0x7a,0xde,0xd0,0x80,0x51,0x6a];

const DEVICE_PATH: Guid = [0x91,0x6e,0x57,0x09,0x3f,0x6d,0xd2,0x11,0x8e,0x39,0,0xa0,0xc9,0x69,0x72,0x3b];
const PCI_IO: Guid = [0x00,0xb2,0xf5,0x4c,0xb8,0x68,0xa5,0x4c,0x9e,0xec,0xb2,0x3e,0x3f,0x50,0x02,0x9a];
const BLOCK_IO: Guid = [0x21,0x5b,0x4e,0x96,0x59,0x64,0xd2,0x11,0x8e,0x39,0,0xa0,0xc9,0x69,0x72,0x3b];

fn offers(handle: usize, guid: &Guid) -> Option<usize> {
    let mut p = 0;
    (efi!(bs(), 152, (usize, *const Guid, *mut usize), handle, guid, &mut p) == 0 && p != 0).then_some(p)
}
fn protocol(handle: usize, guid: &Guid) -> usize { offers(handle, guid).unwrap_or_else(|| die("the start-up disk could not be opened")) }

/// Where ACPI's tables begin, from the firmware's own list of what it has: the newer entry if there are two.
fn acpi_root() -> u64 {
    const NEWER: Guid = [0x71,0xe8,0x68,0x88,0xf1,0xe4,0xd3,0x11,0xbc,0x22,0,0x80,0xc7,0x3c,0x88,0x81];
    const OLDER: Guid = [0x30,0x2d,0x9d,0xeb,0x88,0x2d,0xd3,0x11,0x9a,0x16,0,0x90,0x27,0x3f,0xc1,0x4d];
    let (n, list): (usize, usize) = unsafe { (at(st(), 104), at(st(), 112)) };
    [NEWER, OLDER].iter().find_map(|g| (0..n.min(1024)).map(|i| list + i * 24).find(|&e| unsafe { at::<Guid>(e, 0) } == *g)).map_or(0, |e| unsafe { at(e, 16) })
}
/// What AXIOM needs and this computer hasn't got. It stays on the screen.
fn refuse(what: &str, needs: &str) -> ! {
    print(&alloc::format!("AXIOM can't start on this computer: {what}. It needs {needs}."));
    loop { efi!(bs(), 248, (usize), 10_000_000); }
}
/// The memory the firmware's map says programs may use, above the first megabyte.
fn memory_for_programs() -> u64 {
    let mut map = alloc::vec![0u64; 8192];
    let (mut size, mut key, mut desc, mut version) = (8192 * 8usize, 0usize, 0usize, 0u32);
    if efi!(bs(), 56, (*mut usize, *mut u64, *mut usize, *mut usize, *mut u32), &mut size, map.as_mut_ptr(), &mut key, &mut desc, &mut version) != 0 { die("the memory layout is unreadable"); }
    let base = map.as_ptr() as usize;
    (0..size / desc).map(|i| {
        let d = base + i * desc;
        let (ty, start, n): (u32, u64, u64) = unsafe { (at(d, 0), at(d, 8), at(d, 24)) };
        if matches!(ty, 3 | 4 | 7) { (start + n * 4096).saturating_sub(start.max(1 << 20)) } else { 0 }
    }).sum()
}
/// Looked at before anything that depends on it is switched on.
fn check_computer() {
    use core::arch::x86_64::{__cpuid, __cpuid_count};
    if __cpuid(0x8000_0001).edx & 1 << 20 == 0 { refuse("the processor can't keep data from being run as a program (NX)", "a processor that can"); }
    if __cpuid_count(7, 0).ebx & 1 << 7 == 0 { refuse("the processor can't keep the system from running a program's code (SMEP)", "a processor from about 2012 or later"); }
    let cr4: u64;
    unsafe { asm!("mov {}, cr4", out(reg) cr4) }
    if cr4 & 1 << 12 != 0 { refuse("its firmware set up memory in a way AXIOM can't use (5-level paging)", "that turned off in the computer's setup"); }
    let mb = memory_for_programs() >> 20;
    if mb < 900 && !asked(b"opt/axiom/anymemory\0") { refuse(&alloc::format!("it has {mb} MB of memory for programs"), "900 MB"); }
}
/// Sets aside the memory where the kernel's messages outlive a restart, before anything else can take it.
fn keep() -> (u64, u64) {
    for mut at in kept::PLACES {
        if efi!(bs(), 40, (u32, u32, usize, *mut u64), 2, kept::KIND, kept::LEN / 4096, &mut at) != 0 { continue; }
        return (at, kept::LEN as u64);
    }
    (0, 0)
}
/// Notes there that a start begins, and gets that out of the processor's caches: this start may end with the reset button.
/// Says how many starts in a row failed before this one, as far as that is known; 3 stands for more, too.
fn note_start((at, len): (u64, u64)) -> u32 {
    if len == 0 { return 0; }
    let k = unsafe { &mut *(at as *mut kept::Kept) };
    let failed = k.starting();
    // Not left to the kernel: this start may never get that far, and has to be counted all the same.
    if failed.is_none() { k.format(); }
    // What comes before the text is 32 bytes at the start of a page, so one line of the cache.
    let changed = if failed.is_none() { len } else { 32 };
    for line in (at..at + changed).step_by(64) { unsafe { asm!("clflush [{}]", in(reg) line) } }
    unsafe { asm!("mfence") }
    failed.unwrap_or(0)
}

const UP: u16 = 1;
const DOWN: u16 = 2;
const ESCAPE: u16 = 0x17;
const ENTER: u16 = 13;
/// A key that waits, as the firmware's number for it and its letter, and whether Shift is down. The firmware knows that also when
/// no key waits.
fn key(from: usize) -> (Option<(u16, u16)>, bool) {
    let mut k = [0u32; 3];
    let one = efi!(from, 8, (usize, *mut [u32; 3]), from, &mut k) == 0;
    (one.then_some((k[0] as u16, (k[0] >> 16) as u16)), k[1] & 1 << 31 != 0 && k[1] & 3 != 0)
}
/// A hundredth of a second.
fn moment() { efi!(bs(), 248, (usize), 10_000); }
/// Asks how to start. True: safely. Nobody is there to answer when a script is to run.
fn choose(failed: u32) -> bool {
    const KEYS: Guid = [0x34,0x75,0x9e,0xdd,0x62,0x77,0x98,0x46,0x8c,0x14,0xf5,0x85,0x17,0xa6,0x25,0xaa];
    if asked(b"opt/axiom/script\0") { return false; }
    // Some firmware only pretends to have this, and may never come back from being asked for a key. Its event for keys is no event then.
    let from = offers(unsafe { at(st(), 40) }, &KEYS).filter(|&f| efi!(bs(), 120, (usize), unsafe { at(f, 16) }) != 1 << 63 | 2);
    if failed == 3 { return menu(from, true); }
    if from.is_none() { return false; }
    print("Hold Shift for a safe start, or press Escape for choices.");
    for _ in 0..if asked(b"opt/axiom/patient\0") { 500 } else { 100 } {
        let (k, shift) = from.map_or((None, false), key);
        if shift { return true; }
        if k.is_some_and(|k| k.0 == ESCAPE) { return menu(from, false); }
        moment();
    }
    false
}
/// The choices. One that opened by itself goes on by itself: perhaps nobody is there. What the screen says to being cleared doesn't
/// matter, because lines below each other can be read as well.
fn menu(from: Option<usize>, by_itself: bool) -> bool {
    let out: usize = unsafe { at(st(), 64) };
    let key = || from.and_then(|f| key(f).0);
    // Someone may have pressed keys at whatever came before. But one that is stuck mustn't hold this up.
    for _ in 0..100 { if key().is_none() { break; } }
    efi!(out, 48, (usize), out);
    let (mut line, mut left) = (by_itself as usize, 3000);
    loop {
        efi!(out, 56, (usize, usize, usize), out, 0, 0);
        if by_itself { print("AXIOM stopped soon after it started, at least three times in a row."); }
        print("A safe start leaves the network off and the size of the screen as it is.\r\n");
        for (i, what) in ["Start AXIOM", "Safe start", "Turn off"].iter().enumerate() { print(&alloc::format!("{} {what}", if i == line { '>' } else { ' ' })); }
        print("\r\nChoose with the arrow keys, then press Enter.");
        if by_itself { print(&alloc::format!("Safe start begins in {} seconds if no key is pressed. ", left / 100)); }
        // Until there is something else to show.
        loop {
            moment();
            if let Some(k) = key() {
                left = 3000;
                match k { (UP, _) => line = line.saturating_sub(1), (DOWN, _) => line = (line + 1).min(2), (_, ENTER) if line == 2 => turn_off(), (_, ENTER) => return line == 1, _ => {} }
                break;
            }
            if by_itself { left -= 1; if left == 0 { return true; } if left % 100 == 0 { break; } }
        }
    }
}
fn turn_off() -> ! {
    let rt: usize = unsafe { at(st(), 88) };
    efi!(rt, 104, (u32, usize, usize, usize), 2, 0, 0, 0);
    print("You can turn the computer off now.");
    loop { moment(); }
}
/// Whether the person outside a virtual computer asked for this. The kernel's `setting` explains the ports.
fn asked(name: &[u8]) -> bool {
    let sel = |n: u16| unsafe { asm!("out dx, ax", in("dx") 0x510u16, in("ax") n) };
    let rd = || { let b: u8; unsafe { asm!("in al, dx", in("dx") 0x511u16, out("al") b) }; b };
    sel(0);
    if [rd(), rd(), rd(), rd()] != *b"QEMU" { return false; }
    sel(0x19);
    let n = u32::from_be_bytes([rd(), rd(), rd(), rd()]);
    (0..n.min(512)).any(|_| { let e: [u8; 64] = core::array::from_fn(|_| rd()); e[8..].starts_with(name) })
}
/// Whether the kernel will be able to read the disk that this volume is on: a virtio disk of the new kind that the kernel's
/// search of the PCI bus finds, with nothing but an ordinary partition in between. That search begins at bus 0, so the disk has to
/// be behind the first of the computer's root bridges: large computers have more.
fn kernel_can_read(volume: usize) -> Option<()> {
    let (mut path, mut bus) = (offers(volume, &DEVICE_PATH)?, 0usize);
    let root = unsafe { core::slice::from_raw_parts(path as *const u8, 12) };
    if root[..6] != [2, 1, 12, 0, 0xD0, 0x41] || !matches!(root[6..8], [3 | 8, 10]) || root[8..] != [0; 4] { return None; }
    if efi!(bs(), 184, (*const Guid, *mut usize, *mut usize), &PCI_IO, &mut path, &mut bus) != 0 { return None; }
    // What is left of the path: a partition of a disk with the old kind of partition table, and the end.
    let node = unsafe { core::slice::from_raw_parts(path as *const u8, 46) };
    if node[..4] != [4, 1, 42, 0] || !(1..=4).contains(&node[4]) || node[40] != 1 || node[42] != 0x7F { return None; }
    let io = offers(bus, &PCI_IO)?;
    let read = |at: usize| { let mut v = 0u32; (efi!(io, 48, (usize, u32, u32, usize, *mut u32), io, 2, at as u32 & 0xFC, 1, &mut v) == 0).then_some(v >> (at % 4 * 8)) };
    let (mut segment, mut b, mut d, mut f) = (1usize, 0usize, 0usize, 0usize);
    if efi!(io, 112, (usize, *mut usize, *mut usize, *mut usize, *mut usize), io, &mut segment, &mut b, &mut d, &mut f) != 0 || segment != 0 { return None; }
    if !matches!(read(0)?, 0x1001_1AF4 | 0x1042_1AF4) || read(6)? & 16 == 0 { return None; }
    let (mut at, mut kinds) = (read(0x34)? as usize & 0xFC, 0);
    for _ in 0..48 {
        if !(0x40..=0xEC).contains(&at) { break; }
        let head = read(at)?;
        let (kind, window) = (head >> 24, read(at + 4)? as usize & 0xFF);
        // These registers have to be in memory; the kernel doesn't look for them behind ports.
        if head as u8 == 9 && matches!(kind, 1 | 2) && window < 6 && read(16 + window * 4)? & 1 == 0 { kinds |= kind; }
        at = (head >> 8) as usize & 0xFC;
    }
    (kinds == 3).then_some(())
}
fn open(dir: usize, path: &str) -> Option<usize> {
    let (mut h, name) = (0usize, path.replace('/', "\\").encode_utf16().chain([0]).collect::<Vec<u16>>());
    (efi!(dir, 8, (usize, *mut usize, *const u16, u64, u64), dir, &mut h, name.as_ptr(), 1, 0) == 0).then_some(h)
}
/// A file's bytes in pages of their own. None: it isn't there, or can't be read.
fn load(root: usize, path: &str) -> Option<&'static [u8]> {
    const INFO: Guid = [0x92,0x6e,0x57,0x09,0x3f,0x6d,0xd2,0x11,0x8e,0x39,0,0xa0,0xc9,0x69,0x72,0x3b];
    let h = open(root, path)?;
    let (mut info, mut n) = ([0u64; 128], 1024usize);
    let size = if efi!(h, 64, (usize, *const Guid, *mut usize, *mut u64), h, &INFO, &mut n, info.as_mut_ptr()) == 0 { info[1] as usize } else { 0 };
    let data = if size == 0 { None } else { fill(h, size) };
    efi!(h, 16, (usize), h);
    data.map(|d| unsafe { core::slice::from_raw_parts(d as *const u8, size) })
}
fn fill(h: usize, size: usize) -> Option<u64> {
    let data = pages(size.div_ceil(4096));
    let mut got = 0;
    while got < size {
        let mut n = (size - got).min(4 << 20);
        if efi!(h, 32, (usize, *mut usize, u64), h, &mut n, data + got as u64) != 0 || n == 0 { return None; }
        got += n;
    }
    Some(data)
}
/// The list of files, if the kernel can read them by itself. Any doubt means reading them all now: once the kernel runs, there
/// is no way back.
fn files_for_later(volume: usize, root: usize) -> Option<&'static [u8]> {
    if asked(b"opt/axiom/readall\0") { return None; }
    kernel_can_read(volume)?;
    let l = load(root, list::PATH)?;
    // The volume's own number says whether this list was made for it. Files copied to another disk lie elsewhere.
    let io = offers(volume, &BLOCK_IO)?;
    let media: usize = unsafe { at(io, 8) };
    let (id, block, last): (u32, u32, u64) = unsafe { (at(media, 0), at(media, 12), at(media, 24)) };
    let first = pages(1);
    if block != 512 || efi!(io, 24, (usize, u32, u64, usize, u64), io, id, 0, 512, first) != 0 { return None; }
    let (sectors, number): (u32, u32) = unsafe { (at(first as usize, 32), (first as *const u8).add(67).cast::<u32>().read_unaligned()) };
    list::parse(l, (sectors as u64).min(last.saturating_add(1))).filter(|p| p.sum == number).map(|_| l)
}

fn read_dir(dir: usize, path: &str, out: &mut Vec<BootFile>) {
    let mut info = [0u64; 128];
    loop {
        let mut n = 1024usize;
        if efi!(dir, 32, (usize, *mut usize, *mut u64), dir, &mut n, info.as_mut_ptr()) != 0 || n == 0 { return; }
        let base = info.as_ptr() as usize;
        let size: u64 = unsafe { at(base, 8) };
        let attr: u64 = unsafe { at(base, 72) };
        let name16 = unsafe { core::slice::from_raw_parts((base + 80) as *const u16, (n - 80) / 2) };
        let name16 = &name16[..name16.iter().position(|c| *c == 0).unwrap_or(name16.len())];
        let name = String::from_utf16_lossy(name16);
        if name == "." || name == ".." || path == "/axiom" && name == "files" || (path.is_empty() && (name.eq_ignore_ascii_case("EFI") || name == "NvVars")) { continue; }
        let mut z = Vec::from(name16);
        z.push(0);
        let mut h = 0usize;
        if efi!(dir, 8, (usize, *mut usize, *const u16, u64, u64), dir, &mut h, z.as_ptr(), 1, 0) != 0 { continue; }
        let full = alloc::format!("{path}/{name}");
        if attr & 0x10 != 0 { read_dir(h, &full, out); }
        else {
            let data = if size == 0 { 0 } else { fill(h, size as usize).unwrap_or_else(|| die(&full)) };
            let p = full.leak();
            out.push(BootFile { path: p.as_ptr() as u64, path_len: p.len() as u64, data, len: size });
        }
        efi!(h, 16, (usize), h);
    }
}

fn map(root: u64, va: u64, pa: u64, flags: u64, large: bool) {
    let mut t = root;
    let last = if large { 1 } else { 0 };
    for lvl in (last + 1..4).rev() {
        let e = unsafe { &mut *((t + (va >> (12 + 9 * lvl) & 511) * 8) as *mut u64) };
        if *e == 0 { *e = pages(1) | 3; }
        t = *e & 0x000F_FFFF_FFFF_F000;
    }
    let e = unsafe { &mut *((t + (va >> (12 + 9 * last) & 511) * 8) as *mut u64) };
    *e = pa | flags | if large { 0x80 } else { 0 };
}

fn screen(safe: bool) -> (u64, u32, u32, u32, u32) {
    let mut gop = 0usize;
    if efi!(bs(), 320, (*const Guid, usize, *mut usize), &GRAPHICS, 0, &mut gop) != 0 { die("no display found"); }
    let mode: usize = unsafe { at(gop, 24) };
    let (max, cur): (u32, u32) = unsafe { (at(mode, 0), at(mode, 4)) };
    // Prefer a comfortable size close to 1280x800 when the firmware offers a choice and
    // the current mode is tiny; otherwise keep what the screen is already using.
    let info: usize = unsafe { at(mode, 8) };
    let (cw, ch, kind): (u32, u32, u32) = unsafe { (at(info, 4), at(info, 8), at(info, 12)) };
    // A safe start keeps a small one, too, if AXIOM can draw on it and a person can use it.
    if (cw < 1024 || ch < 700) && !(safe && kind <= 1 && cw >= 640 && ch >= 480) {
        let (mut best, mut pick) = (0u32, cur);
        for m in 0..max {
            let (mut sz, mut inf) = (0usize, 0usize);
            if efi!(gop, 0, (usize, u32, *mut usize, *mut usize), gop, m, &mut sz, &mut inf) != 0 { continue; }
            let (w, h, f): (u32, u32, u32) = unsafe { (at(inf, 4), at(inf, 8), at(inf, 12)) };
            if f <= 1 && w <= 1280 && h <= 1024 && w * h > best { best = w * h; pick = m; }
        }
        efi!(gop, 8, (usize, u32), gop, pick);
    }
    let mode: usize = unsafe { at(gop, 24) };
    let info: usize = unsafe { at(mode, 8) };
    unsafe { (at(mode, 24), at(info, 4), at(info, 8), at(info, 32), (at::<u32>(info, 12) == 1) as u32) }
}

fn epoch() -> u64 {
    let mut t = [0u8; 16];
    let rt: usize = unsafe { at(st(), 88) };
    if efi!(rt, 24, (*mut u8, usize), t.as_mut_ptr(), 0) != 0 { return 0; }
    let (y, m, d) = (u16::from_le_bytes([t[0], t[1]]) as i64, t[2] as i64, t[3] as i64);
    let (y2, m2) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let days = y2 * 365 + y2 / 4 - y2 / 100 + y2 / 400 + (m2 * 306 + 5) / 10 + d - 1 - 719468;
    (days * 86400 + t[4] as i64 * 3600 + t[5] as i64 * 60 + t[6] as i64) as u64
}

fn rdtsc() -> u64 { unsafe { core::arch::x86_64::_rdtsc() } }

#[unsafe(no_mangle)]
extern "efiapi" fn efi_main(image: usize, system: usize) -> usize {
    unsafe { ST = system };
    efi!(bs(), 256, (usize, u64, usize, usize), 0, 0, 0, 0); // no watchdog
    print("Starting AXIOM...");
    let (kept, kept_len) = keep();
    check_computer();
    // Not before: a computer that is refused has been told why, and that is no start that failed.
    let safe = choose(note_start((kept, kept_len)));
    if safe { print("This is a safe start."); }
    let dev: usize = unsafe { at(protocol(image, &LOADED_IMAGE), 24) };
    let fs = protocol(dev, &FILE_SYSTEM);
    let mut root = 0usize;
    if efi!(fs, 8, (usize, *mut usize), fs, &mut root) != 0 { die("the start-up disk could not be read"); }
    let mut files = Vec::new();
    let list = files_for_later(dev, root);
    print(if list.is_some() { "Files are read when they are needed." } else { "Reading every file now." });
    if list.is_none() { read_dir(root, "", &mut files); }
    let Some(kernel) = load(root, "/axiom/kernel.elf") else { die("the AXIOM kernel is missing or can't be read") };

    let (fb, width, height, stride, bgr) = screen(safe);
    let t0 = rdtsc();
    efi!(bs(), 248, (usize), 20_000);
    let tsc_hz = (rdtsc() - t0) * 50;

    let mapp = pages(16) as usize;
    let (mut size, mut key, mut desc) = (0usize, 0usize, 0usize);
    let get = |size: &mut usize, key: &mut usize, desc: &mut usize| {
        let mut ver = 0u32;
        *size = 64 << 10;
        efi!(bs(), 56, (*mut usize, usize, *mut usize, *mut usize, *mut u32), size, mapp, key, desc, &mut ver)
    };
    if get(&mut size, &mut key, &mut desc) != 0 { die("the memory layout is unreadable"); }
    let mut max_phys = 4u64 << 30;
    for i in 0..size / desc {
        let d = mapp + i * desc;
        let (ty, start, n): (u32, u64, u64) = unsafe { (at(d, 0), at(d, 8), at(d, 24)) };
        if matches!(ty, 1..=7 | 9 | 10) { max_phys = max_phys.max(start + n * 4096); }
    }
    let cr3 = pages(1);
    let mut p = 0;
    while p < max_phys { map(cr3, p, p, 3, true); map(cr3, PHYS + p, p, 3 | 1 << 63, true); p += 2 << 20; }
    let elf = kernel.as_ptr() as usize;
    let (entry, phoff, phnum): (u64, u64, u16) = unsafe { (at(elf, 24), at(elf, 32), at(elf, 56)) };
    for i in 0..phnum as usize {
        let ph = elf + phoff as usize + i * 56;
        let (ty, fl, off, va, fsz, msz): (u32, u32, u64, u64, u64, u64) =
            unsafe { (at(ph, 0), at(ph, 4), at(ph, 8), at(ph, 16), at(ph, 32), at(ph, 40)) };
        if ty != 1 || msz == 0 { continue; }
        let skew = va & 4095;
        let n = (skew + msz).div_ceil(4096);
        let mem = pages(n as usize);
        unsafe { core::ptr::copy_nonoverlapping((elf as u64 + off) as *const u8, (mem + skew) as *mut u8, fsz as usize) };
        let flags = 1 | if fl & 2 != 0 { 2 } else { 0 } | if fl & 1 == 0 { 1 << 63 } else { 0 };
        for j in 0..n { map(cr3, va - skew + j * 4096, mem + j * 4096, flags, false); }
    }
    let info = pages(1) as *mut BootInfo;
    let (fptr, fcount) = (files.as_ptr() as u64, files.len() as u64);
    core::mem::forget(files);
    let when = epoch();
    let acpi = acpi_root();
    // The memory map must be fresh when boot services end; retry once if it moved.
    loop {
        if get(&mut size, &mut key, &mut desc) != 0 { die("the memory layout is unreadable"); }
        if efi!(bs(), 232, (usize, usize), image, key) == 0 { break; }
    }
    unsafe {
        *info = BootInfo { fb, width, height, stride, bgr, map: mapp as u64, map_len: size as u64, map_desc: desc as u64,
            files: fptr, file_count: fcount, tsc_hz, epoch: when, system_table: system as u64, boot_cr3: cr3, max_phys, list: list.map_or(0, |l| l.as_ptr() as u64), list_len: list.map_or(0, |l| l.len() as u64), acpi, kept, kept_len, flags: if safe { SAFE } else { 0 } };
        asm!("cli", "mov ecx, 0xC0000080", "rdmsr", "or eax, 0x800", "wrmsr", "mov cr3, r8", "jmp r9",
            in("r8") cr3, in("r9") entry, in("rdi") info, options(noreturn));
    }
}
