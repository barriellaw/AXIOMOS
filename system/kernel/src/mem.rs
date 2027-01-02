//! Memory: physical pages, the kernel's own heap, and each program's private address space.
use alloc::{rc::Rc, vec::Vec};
use core::alloc::{GlobalAlloc, Layout};
use crate::{log, arch::{self, Global}, bootinfo::*, fs::NodeRef, lazy, random, task};

pub const PAGE: u64 = 4096;
const ADDR: u64 = 0x000F_FFFF_FFFF_F000;
const NX: u64 = 1 << 63;
pub const USER_TOP: u64 = 0x7FFF_FFFF_F000;
/// The same for a 32-bit program, as on Linux.
pub const NARROW_TOP: u64 = 0xFFFF_E000;
/// How much of it is the first thread's stack.
const STACK: u64 = 8 << 20;
const HEAP: u64 = 0xFFFF_C000_0000_0000;
const SCREEN: u64 = 0xFFFF_A000_0000_0000;
/// Shares the screen's top-level entry, which exists before any program copies those entries.
const DEVICES: u64 = 0xFFFF_A040_0000_0000;

pub fn p2v(p: u64) -> *mut u8 { (PHYS + p) as *mut u8 }
pub fn down(a: u64) -> u64 { a & !4095 }
pub fn up(a: u64) -> u64 { a.wrapping_add(4095) & !4095 }

struct Frames { runs: [(u64, u64); 1024], n: usize, list: u64, free: u64, total: u64 }
static FRAMES: Global<Frames> = Global::new(Frames { runs: [(0, 0); 1024], n: 0, list: 0, free: 0, total: 0 });
static KERNEL_CR3: Global<u64> = Global::new(0);
pub fn kernel_cr3() -> u64 { *KERNEL_CR3.get() }
/// Free and total memory, in bytes. What can be read from the disk again counts as free: it goes as soon as someone needs it.
pub fn usage() -> (u64, u64) { let kept = lazy::droppable(); let f = FRAMES.get(); ((f.free + kept) * PAGE, f.total * PAGE) }
/// How many pages nobody uses, not even to keep files.
pub fn free_pages() -> u64 { FRAMES.get().free }

/// For each page, how many use it beyond the first: programs' page tables, each place in one by itself. `FREE` when nobody has it. As long as
/// the highest page of memory that is handed out asks for.
static USERS: Global<&'static mut [u16]> = Global::new(&mut []);
const FREE: u16 = 0x7FFF;
/// The page also belongs to a piece that `lazy.rs` keeps, which is its first user.
const KEPT: u16 = 1 << 15;
/// How many of those programs have too. They aren't free when the piece goes.
static SHOWN: Global<u64> = Global::new(0);
pub fn shown() -> u64 { *SHOWN.get() }
/// Whether a page that `lazy.rs` keeps is also in a program.
pub fn is_shown(p: u64) -> bool { users(p).is_some_and(|u| *u > KEPT) }
pub fn keep(p: u64) { if let Some(u) = users(p) { *u |= KEPT; } }
/// `lazy.rs` doesn't keep it any more. Programs that have it still do.
pub fn unkeep(p: u64) {
    if is_shown(p) { *SHOWN.get() -= 1; }
    if let Some(u) = users(p) { *u &= !KEPT; }
    free_frame(p);
}
fn users(p: u64) -> Option<&'static mut u16> { USERS.get().get_mut((p / PAGE) as usize) }
/// Whether nobody else has this page.
fn alone(p: u64) -> bool { users(p).is_none_or(|u| *u == 0) }
/// One user more. `false`: it can't have more, and the caller makes a copy.
fn share_frame(p: u64) -> bool {
    let Some(u) = users(p) else { return false };
    if *u == FREE { lost("a free page was shared"); }
    if *u & !KEPT == FREE - 1 { return false; }
    if *u == KEPT { *SHOWN.get() += 1; }
    *u += 1;
    true
}
#[cold] #[inline(never)] fn lost(what: &str) -> ! { panic!("{what}") }

/// Returns a zeroed page.
pub fn alloc_frame() -> Option<u64> { let p = take_frame()?; unsafe { core::ptr::write_bytes(p2v(p), 0, 4096) }; Some(p) }
/// A page with whatever was in it. The caller fills all of it.
fn take_frame() -> Option<u64> {
    if free_pages() < lazy::LOW { lazy::give_back(); } // before `FRAMES` is borrowed
    let f = FRAMES.get();
    let p = if f.list != 0 { let p = f.list; f.list = unsafe { *(p2v(p) as *const u64) }; p }
    else {
        while f.n > 0 && f.runs[f.n - 1].0 >= f.runs[f.n - 1].1 { f.n -= 1; }
        if f.n == 0 { return None; }
        let r = &mut f.runs[f.n - 1];
        r.0 += PAGE;
        r.0 - PAGE
    };
    f.free -= 1;
    if let Some(u) = users(p) { *u = 0; }
    Some(p)
}
/// One user fewer. The page is free when that was the last.
pub fn free_frame(p: u64) {
    match users(p) { Some(u) if matches!(*u, FREE | KEPT) => lost("a page was given back twice"), Some(u) if *u > 0 => { *u -= 1; if *u == KEPT { *SHOWN.get() -= 1; } return } Some(u) => *u = FREE, None => {} }
    let f = FRAMES.get();
    unsafe { *(p2v(p) as *mut u64) = f.list };
    f.list = p;
    f.free += 1;
}
/// Whether the kernel should refuse to keep `n` more bytes for a program. A failed allocation of its own would stop everything.
pub fn tight(n: usize) -> bool { usage().0 < n as u64 + (24 << 20) }
/// The same for what a file number needs. It comes out of the 16 MB below: a program that has taken all it can get may not keep the others from opening files.
pub fn scarce(n: usize) -> bool { usage().0 < n as u64 + (12 << 20) }
/// Pages for programs stop short of the last 16 MB, which the kernel keeps for itself.
pub fn alloc_user() -> Option<u64> { if usage().0 < 4096 * PAGE { None } else { alloc_frame() } }
/// Whether the running program may have some of the kernel's part, down to 12 MB: only the watcher over services. All services would end with it, and
/// turning off waits for it. No other program can make it use much.
fn needed() -> bool { !scarce(0) && crate::is_watcher(&task::cur().proc) }
/// A new page with what is in page `p`.
fn copy_frame(p: u64) -> Option<u64> {
    let new = take_frame()?;
    unsafe { core::ptr::copy_nonoverlapping(p2v(p), p2v(new), 4096) };
    Some(new)
}

pub fn init(b: &BootInfo) -> *mut u32 {
    HEAPS.get().keys = (random::for_heap(), random::for_heap()); // before anything uses the heap
    let f = FRAMES.get();
    for i in 0..b.map_len / b.map_desc {
        let d = p2v(b.map + i * b.map_desc);
        let (ty, start, n) = unsafe { (*(d as *const u32), *(d.add(8) as *const u64), *(d.add(24) as *const u64)) };
        // Low memory is left alone; the loader's own pages (type 2) hold live data.
        let (s, e) = (start.max(1 << 20), start + n * PAGE);
        if matches!(ty, 3 | 4 | 7) && s < e {
            // The loader counted this memory when it let the computer in, so losing some must not go unsaid.
            if f.n == f.runs.len() { log!("[axiom] memory: more pieces than AXIOM can keep track of; {} KB left unused", (e - s) >> 10); continue; }
            f.runs[f.n] = (s, e);
            f.n += 1;
            f.total += (e - s) / PAGE;
        }
    }
    // Before any page is handed out. Every page that ever is lies below the highest end.
    let n = f.runs[..f.n].iter().map(|r| r.1).max().unwrap_or(0) / PAGE;
    let bytes = up(n * size_of::<u16>() as u64);
    let r = f.runs[..f.n].iter_mut().find(|r| r.1 - r.0 > bytes).expect("no memory");
    *USERS.get() = unsafe { core::slice::from_raw_parts_mut(p2v(r.0) as *mut u16, n as usize) };
    USERS.get().fill(FREE);
    r.0 += bytes;
    f.total -= bytes / PAGE;
    f.free = f.total;
    let root = alloc_frame().expect("no memory");
    let (new, old) = (p2v(root) as *mut u64, p2v(b.boot_cr3) as *const u64);
    unsafe {
        for i in 256..512 { *new.add(i) = *old.add(i); }
        // The loader's tables get the same view, for the trip back to the firmware at power-off.
        for i in [320, 384] { *new.add(i) = alloc_frame().unwrap() | 3; *(old as *mut u64).add(i) = *new.add(i); }
    }
    *KERNEL_CR3.get() = root;
    arch::load_cr3(root);
    protect_kernel(root);
    let bytes = up(b.stride as u64 * b.height as u64 * 4);
    for o in (0..bytes).step_by(4096) { *entry(root, SCREEN + o, true).unwrap() = b.fb + o | 3 | 0x80 | NX; }
    SCREEN as *mut u32
}

/// Where the kernel begins (`link.ld`). Its code and its constants, up to `RODATA_END`, can't be written there.
const KERNEL: u64 = 0xFFFF_FFFF_8000_0000;
unsafe extern "C" { static RODATA_END: u8; static CALLS: u8; }
/// Only so that cargo links the kernel again when this file changes. It sees it nowhere else.
const _: &str = include_str!("../link.ld");
/// The entry for a place in the window at `PHYS`, in tables that `entry` doesn't understand: the loader mapped it in pieces of 2 MB.
fn piece(root: u64, at: u64) -> &'static mut u64 {
    let t = [3, 2].iter().fold(root, |t, lvl| unsafe { *(p2v(t) as *const u64).add((at >> (12 + 9 * lvl) & 511) as usize) } & ADDR);
    unsafe { &mut *(p2v(t) as *mut u64).add((at >> 21 & 511) as usize) }
}
/// The same for one page, where a piece was cut up.
fn page_of(root: u64, at: u64) -> &'static mut u64 { unsafe { &mut *(p2v(*piece(root, at) & ADDR) as *mut u64).add((at >> 12 & 511) as usize) } }
/// Nor in the window at `PHYS`, which shows the same memory once more. That stops accidents, not someone who can write to these tables.
fn protect_kernel(root: u64) {
    let end = &raw const RODATA_END as u64;
    let pages = || (KERNEL..end).step_by(PAGE as usize).map(|va| {
        let e = entry(root, va, false).map_or(0, |e| *e);
        assert!(e & 3 == 1, "a page of the kernel's own code isn't there, or can be written");
        PHYS + (e & ADDR)
    });
    for at in pages() {
        let e = piece(root, at);
        if *e & 0x80 == 0 { continue; }
        // Bit 7 means "large" there. In a page it would choose another kind of memory.
        let (t, first) = (alloc_frame().expect("no memory"), *e & !0x80);
        for i in 0..512 { unsafe { *(p2v(t) as *mut u64).add(i) = first + i as u64 * PAGE; } }
        *e = t | 3;
    }
    // Intel wants size and rights changed one after the other, with the old ones forgotten in between.
    arch::load_cr3(root);
    for at in pages() { *page_of(root, at) &= !2; }
    arch::load_cr3(root);
}

/// `len` bytes at `at` where firmware leaves its tables: memory that is never handed out and that `PHYS` shows. Not
/// device memory, where reading can do things, and "reserved" memory, which can be that.
pub fn firmware(b: &BootInfo, at: u64, len: usize) -> Option<&'static [u8]> {
    let end = at.checked_add(len as u64).filter(|end| *end <= b.max_phys)?;
    (0..b.map_len / b.map_desc).any(|i| {
        let d = p2v(b.map + i * b.map_desc);
        let (ty, start, n) = unsafe { (*(d as *const u32), *(d.add(8) as *const u64), *(d.add(24) as *const u64)) };
        matches!(ty, 5 | 6 | 9 | 10) && at >= start && end <= start.saturating_add(n.saturating_mul(PAGE))
    }).then(|| unsafe { core::slice::from_raw_parts(p2v(at), len) })
}
/// Makes a device's registers reachable, uncached. `PHYS` won't do: it is cached and ends long
/// before the place QEMU puts them.
pub fn device(phys: u64, len: u64) -> Option<*mut u8> {
    static NEXT: Global<u64> = Global::new(DEVICES);
    let (first, at) = (down(phys), *NEXT.get());
    let bytes = up(phys + len) - first;
    for o in (0..bytes).step_by(4096) { *entry(kernel_cr3(), at + o, true)? = first + o | 3 | 0x18 | NX; }
    *NEXT.get() += bytes;
    Some((at + phys - first) as *mut u8)
}

fn entry(root: u64, va: u64, create: bool) -> Option<&'static mut u64> {
    let mut t = root;
    for lvl in [3, 2, 1] {
        let e = unsafe { &mut *(p2v(t) as *mut u64).add((va >> (12 + 9 * lvl) & 511) as usize) };
        if *e & 1 == 0 {
            if !create { return None; }
            *e = alloc_frame()? | if va < 1 << 47 { 7 } else { 3 };
        }
        t = *e & ADDR;
    }
    Some(unsafe { &mut *(p2v(t) as *mut u64).add((va >> 12 & 511) as usize) })
}

// ---- kernel heap: small sizes from recycled slots, large ones as their own mapped runs ----
/// `spare` leads to the runs of each size that are free. The entry of a free run's first page leads to the next one:
/// it isn't present, so the processor doesn't look at the rest of it.
///
/// `small` leads to the free slots of each size. The first word of one leads to the next, the second is a check of the first. Both
/// depend on two numbers (`keys`) and on where the slot is, so nothing a program wrote passes for a free slot. Never log them. A processor
/// without RDSEED and RDRAND leaves them guessable: then this still finds accidents.
struct Heap { small: [u64; 8], keys: (u64, u64), next: u64, spare: [u64; 32] }
static HEAPS: Global<Heap> = Global::new(Heap { small: [0; 8], keys: (0, 0), next: HEAP, spare: [0; 32] });
impl Heap {
    // A slot and the next one mostly share a page, and so nearly all of their addresses. Turned round, they hide more of the number.
    #[inline(always)] fn check(&self, v: u64, first: u64) -> u64 { first.rotate_left(23) ^ self.keys.1 ^ v.swap_bytes() }
    #[inline(always)] unsafe fn is_free(&self, v: u64) -> bool { let [a, b] = unsafe { *(v as *const [u64; 2]) }; b == self.check(v, a) }
    #[inline(always)] unsafe fn put(&mut self, c: usize, v: u64) {
        let a = self.small[c] ^ self.keys.0 ^ v.swap_bytes();
        unsafe { *(v as *mut [u64; 2]) = [a, self.check(v, a)]; }
        self.small[c] = v;
    }
}
#[cold] #[inline(never)] fn damaged(size: usize) -> ! { panic!("the heap's list of free pieces is damaged (size {size})") }
#[cold] #[inline(never)] fn twice(size: usize) -> ! { panic!("freed twice (size {size})") }
struct Kernel;
#[global_allocator] static ALLOC: Kernel = Kernel;
/// How far the heap has ever reached.
pub fn heap_bytes() -> u64 { HEAPS.get().next - HEAP }
/// What `n` bytes on this heap take at most: the next power of two, or whole pages and the tables that map them.
pub fn heap_cost(n: usize) -> u64 { if n <= 2048 { n.max(16).next_power_of_two() as u64 } else { up(n as u64) + PAGE + n as u64 / 512 } }
fn class(l: &Layout) -> usize { l.size().max(l.align()).max(16).next_power_of_two().trailing_zeros() as usize - 4 }
// The rare parts are functions of their own: inside, they would make every small slot save registers that only they need, which costs
// more than the checks. These two are never copied into their callers: that made the kernel 100 KB larger, and
// the compiler could see there that `dealloc` reads words the owner may never have written.
unsafe impl GlobalAlloc for Kernel {
    #[inline(never)]
    unsafe fn alloc(&self, l: Layout) -> *mut u8 {
        let c = class(&l);
        if c >= 8 { return more_large(l.size() as u64); }
        if HEAPS.get().small[c] == 0 && !more_small(c) { return core::ptr::null_mut(); }
        let h = HEAPS.get();
        let v = h.small[c];
        if !unsafe { h.is_free(v) } { damaged(16 << c); }
        // An owner that never writes here would give it back looking free.
        let a = unsafe { core::mem::take(&mut *(v as *mut [u64; 2])) }[0];
        h.small[c] = a ^ h.keys.0 ^ v.swap_bytes();
        v as *mut u8
    }
    #[inline(never)]
    unsafe fn dealloc(&self, p: *mut u8, l: Layout) {
        let c = class(&l);
        if c >= 8 { return free_large(p as u64, l.size() as u64); }
        let h = HEAPS.get();
        if unsafe { h.is_free(p as u64) } { twice(16 << c); }
        unsafe { h.put(c, p as u64); }
    }
}
/// Cuts a page into slots.
#[cold] #[inline(never)]
fn more_small(c: usize) -> bool {
    let Some(p) = alloc_frame() else { return false };
    let v = p2v(p) as u64;
    for o in (0..PAGE).step_by(16 << c) { unsafe { HEAPS.get().put(c, v + o); } }
    true
}
#[inline(never)]
fn more_large(size: u64) -> *mut u8 {
    let h = HEAPS.get();
    // The run is rounded up with at least one unmapped page after it, so overruns
    // (a kernel stack below, for example) fault instead of corrupting a neighbour.
    let span = (size + PAGE).next_power_of_two();
    let k = span.trailing_zeros() as usize & 31;
    let v = if h.spare[k] != 0 { let v = h.spare[k]; h.spare[k] = core::mem::take(entry(kernel_cr3(), v, false).unwrap()); v }
        else { let v = (h.next + span - 1) & !(span - 1); h.next = v + span; v };
    for o in (0..size).step_by(4096) {
        let (Some(p), Some(e)) = (alloc_frame(), entry(kernel_cr3(), v + o, true)) else { return core::ptr::null_mut() };
        *e = p | 3 | NX;
    }
    v as *mut u8
}
#[inline(never)]
fn free_large(v: u64, size: u64) {
    let h = HEAPS.get();
    if entry(kernel_cr3(), v, false).is_none_or(|e| *e & 1 == 0) { twice(size as usize); }
    for o in (0..size).step_by(4096) {
        let e = entry(kernel_cr3(), v + o, false).unwrap();
        free_frame(*e & ADDR);
        *e = 0;
        arch::invlpg(v + o);
    }
    let k = (size + PAGE).next_power_of_two().trailing_zeros() as usize & 31;
    *entry(kernel_cr3(), v, false).unwrap() = h.spare[k];
    h.spare[k] = v;
}

/// Does one wrong thing on purpose, for the test that wants it noticed. Only someone outside the virtual computer can ask for it.
pub fn hurt(how: &[u8]) {
    static CONSTANT: [u64; 4] = [0x6361_7274; 4];
    let l = |n| Layout::from_size_align(n, 8).unwrap();
    // The byte that is there already, so that a kernel that lets it happen stays whole.
    let write = |own: u64| unsafe {
        let at = p2v((*entry(kernel_cr3(), own, false).unwrap() & ADDR) + own % PAGE);
        let b = at.read_volatile();
        // Bits 3, 4 and 7 choose the kind of memory. The usual one has none of them. Nothing there may run.
        log!("[axiom] hurt: writes to {:#x}, the same byte {}, the usual memory and not to run {}", at as u64, b == (own as *const u8).read_volatile(), *page_of(kernel_cr3(), at as u64) & (NX | 0x98) == NX);
        at.write_volatile(b);
    };
    let twice = |n| unsafe { let p = ALLOC.alloc(l(n)); ALLOC.dealloc(p, l(n)); ALLOC.dealloc(p, l(n)); };
    // Taken twice: a wrong link is followed only by the one after.
    let change = |word: usize, bits: u64| unsafe {
        let p = ALLOC.alloc(l(64));
        ALLOC.dealloc(p, l(64));
        let w = (p as *mut u64).add(word);
        w.write_volatile(w.read_volatile() ^ bits);
        for _ in 0..2 { core::hint::black_box(ALLOC.alloc(l(64))); }
    };
    // Two free slots, the second one first in the list.
    let two = |change: fn([*mut u64; 2])| unsafe {
        let p = [0; 2].map(|_| ALLOC.alloc(l(64)));
        for p in p { ALLOC.dealloc(p, l(64)); }
        change(p.map(|p| p as *mut u64));
        for _ in 0..2 { core::hint::black_box(ALLOC.alloc(l(64))); }
    };
    match how {
        // What another free slot holds, and what someone would write who knows everything here but the two numbers.
        b"copied" => two(|[a, b]| unsafe { b.copy_from(a, 2) }),
        b"forged" => two(|[a, b]| unsafe { let v = (b as u64).swap_bytes(); let first = a as u64 ^ v; b.write_volatile(first); b.add(1).write_volatile(first.rotate_left(23) ^ v); }),
        b"code" => write(hurt as *const () as u64), b"constants" => write(&raw const CONSTANT as u64),
        // The addresses of functions that the kernel calls by way of a table, and the last byte that is protected.
        b"calls" => write(&raw const CALLS as u64), b"last" => write(&raw const RODATA_END as u64 - 1),
        b"twice16" => twice(16), b"twice64" => twice(64), b"twice-large" => twice(8192),
        b"first" => change(0, 0x4141_4141_4141_4141), b"first-bit" => change(0, 64), b"second" => change(1, 0x4141_4141_4141_4141), b"second-bit" => change(1, 1 << 40),
        b"page-twice" => { let p = alloc_frame().unwrap(); free_frame(p); free_frame(p); }
        b"page-shared" => { let p = alloc_frame().unwrap(); free_frame(p); share_frame(p); }
        _ => log!("[axiom] hurt: no such thing"),
    }
}

// ---- a program's address space ----
pub const R: u8 = 1;
pub const W: u8 = 2;
pub const X: u8 = 4;
#[derive(Clone)]
pub enum Back {
    Anon, File { node: NodeRef, off: u64, len: u64 },
    /// The file's own pages. `ro`: the program may never write to them, whatever it asks for later.
    Shared { node: NodeRef, off: u64, ro: bool },
}
/// Marks a page that belongs to a shared file, or to a start-up file that the loader read, and not to the space it is in. Never free or count it there.
const NOT_OURS: u64 = 1 << 10;
/// Marks a page that others may see. It never has bit 1 (may be written), whatever its region allows, because that can change later: whoever may
/// write gets a copy first, or the page itself when nobody else has it any more.
const COPY: u64 = 1 << 11;
#[derive(PartialEq)]
pub enum Fault { Ready, /** Nothing of the program's is there. */ Nothing, /** Something is there, but not for this. */ Refused, /** The program may use the address, but the file behind it ends earlier. */ PastEnd, /** The same, but that part of the file can't be read. */ Unreadable, /** There is no memory for it. */ NoMemory }
pub const CLOCK: u64 = 0x7FFE_0000;
#[derive(Clone)]
pub struct Region { pub start: u64, pub end: u64, pub prot: u8, pub back: Back, /** Making it writable asks for nothing new: it was so before, or the program said that it won't use all of it. */ pub asked: bool }
pub struct Space { pub cr3: u64, /** Where the program's addresses end. */ pub top: u64, pub regions: Vec<Region>, pub brk0: u64, pub brk: u64, pub clock: bool, /** Pages in use, and the most there ever were. */ pub pages: (u64, u64), /** What the program said about being looked into. Nobody can do that here. */ pub shy: bool }

impl Space {
    pub fn new() -> Option<Space> {
        let cr3 = alloc_user()?;
        let (new, k) = (p2v(cr3) as *mut u64, p2v(kernel_cr3()) as *const u64);
        unsafe { for i in 256..512 { *new.add(i) = *k.add(i); } }
        Some(Space { cr3, top: USER_TOP, regions: Vec::new(), brk0: 0, brk: 0, clock: false, pages: (0, 0), shy: false })
    }
    /// Whether a 32-bit program is in here. Nothing else says so.
    pub fn narrow(&self) -> bool { self.top != USER_TOP }
    /// Where the first thread's stack begins. It ends where the program's addresses do.
    pub fn stack(&self) -> u64 { self.top - STACK }
    /// Whether the program could write to this file through its memory, now or after asking for it.
    pub fn writes(&self, n: &NodeRef) -> bool { self.regions.iter().any(|r| matches!(&r.back, Back::Shared { node, ro: false, .. } if Rc::ptr_eq(node, n))) }
    pub fn find(&self, a: u64) -> Option<&Region> {
        let i = self.regions.partition_point(|r| r.end <= a);
        self.regions.get(i).filter(|r| r.start <= a)
    }
    pub fn is_free(&self, s: u64, e: u64) -> bool { !self.regions.iter().any(|r| r.start < e && r.end > s) }
    /// Whether all of this is there and one thing. It may lie here in pieces that go on where the last one ended.
    pub fn is_one(&self, start: u64, end: u64) -> bool {
        let Some(mut last) = self.find(start) else { return false };
        while last.end < end {
            let Some(r) = self.find(last.end) else { return false };
            let goes_on = match (&last.back, &r.back) {
                (Back::Anon, Back::Anon) => true,
                (Back::Shared { node: a, off, ro }, Back::Shared { node: b, off: next, ro: also }) => Rc::ptr_eq(a, b) && off + last.end - last.start == *next && ro == also,
                _ => false,
            };
            if !goes_on || r.prot != last.prot { return false; }
            last = r;
        }
        true
    }
    /// How much of these addresses is in use, whether there are pages yet or not.
    pub fn within(&self, start: u64, end: u64) -> u64 { self.sum(start, end, |_| true) }
    /// The same for what is private and can be written, or with `false` for what could become that.
    pub fn private(&self, start: u64, end: u64, written: bool) -> u64 { self.sum(start, end, |r| !matches!(r.back, Back::Shared { .. }) && (r.prot & W != 0) == written) }
    /// How much would be asked for anew if all of it became writable.
    pub fn unasked(&self, start: u64, end: u64) -> u64 { self.sum(start, end, |r| !matches!(r.back, Back::Shared { .. }) && !r.asked) }
    fn sum(&self, start: u64, end: u64, which: impl Fn(&Region) -> bool) -> u64 { self.regions.iter().filter(|r| which(r)).map(|r| r.end.min(end).saturating_sub(r.start.max(start))).sum() }
    /// Highest gap of `len` bytes, leaving room for the stack at the very top.
    pub fn gap(&self, len: u64) -> Option<u64> {
        let mut top = if self.narrow() { 0xF800_0000 } else { 0x7FFF_E000_0000 };
        for r in self.regions.iter().rev() {
            if r.start >= top { continue; }
            if r.end <= top && top - r.end >= len { return Some(top - len); }
            top = r.start;
        }
        (top >= len + 0x10000).then(|| top - len)
    }
    pub fn add(&mut self, start: u64, end: u64, prot: u8, back: Back) {
        // The upper half belongs to the kernel in every address space, and a 32-bit program can't reach more than 4 GB.
        if start >= end || end > self.top { return; }
        self.remove(start, end);
        let i = self.regions.partition_point(|r| r.end <= start);
        // Growing an existing plain run keeps the list short for programs that allocate a lot.
        if let (Back::Anon, true) = (&back, i > 0) {
            let p = &mut self.regions[i - 1];
            if p.end == start && p.prot == prot && p.asked == (prot & W != 0) && matches!(p.back, Back::Anon) { p.end = end; return; }
        }
        self.regions.insert(i, Region { start, end, prot, back, asked: prot & W != 0 });
    }
    /// Notes that making this part writable later needs no question.
    pub fn set_aside(&mut self, start: u64, end: u64) {
        self.split(start);
        self.split(end);
        for r in self.regions.iter_mut().filter(|r| r.start >= start && r.end <= end) { r.asked = true; }
    }
    fn split(&mut self, at: u64) {
        let i = self.regions.partition_point(|r| r.end <= at);
        let Some(r) = self.regions.get_mut(i) else { return };
        if r.start >= at { return; }
        let mut tail = r.clone();
        if let Back::File { off, len, .. } = &mut tail.back { let d = at - r.start; *off += d; *len = len.saturating_sub(d); }
        if let Back::Shared { off, .. } = &mut tail.back { *off += at - r.start; }
        tail.start = at;
        r.end = at;
        self.regions.insert(i + 1, tail);
    }
    pub fn remove(&mut self, start: u64, end: u64) {
        if start >= end || end > USER_TOP || self.is_free(start, end) { return; }
        self.split(start);
        self.split(end);
        let (cr3, pages) = (self.cr3, &mut self.pages.0);
        self.regions.retain(|r| {
            let gone = r.start >= start && r.end <= end;
            if gone { each_page(cr3, r.start, r.end, &mut |e, va| { let_go(*e); *e = 0; *pages -= 1; arch::invlpg(va); }); }
            !gone
        });
    }
    /// Drops the contents but keeps the range (they read as fresh pages afterwards).
    pub fn discard(&mut self, start: u64, end: u64) {
        each_page(self.cr3, start, end, &mut |e, va| { let_go(*e); *e = 0; self.pages.0 -= 1; arch::invlpg(va); });
    }
    fn one_more(&mut self) { self.pages.0 += 1; self.pages.1 = self.pages.1.max(self.pages.0); }
    pub fn protect(&mut self, start: u64, end: u64, prot: u8) -> Result<(), i32> {
        let mut a = start;
        while a < end {
            let r = self.find(a).ok_or(12)?;
            if prot & W != 0 && matches!(r.back, Back::Shared { ro: true, .. }) { return Err(13); }
            a = r.end;
        }
        self.split(start);
        self.split(end);
        for r in self.regions.iter_mut().filter(|r| r.start >= start && r.end <= end) { r.prot = prot; r.asked |= prot & W != 0; }
        each_page(self.cr3, start, end, &mut |e, va| { *e = *e & (ADDR | NOT_OURS | COPY) | bits(prot); if *e & COPY != 0 { *e &= !2; } arch::invlpg(va); });
        Ok(())
    }
    /// Brings in the page at `a` if the program may use it that way. For a write, `Ready` means that it can be written now: the kernel obeys
    /// pages that can't be, and `poke` goes past the entry.
    pub fn fault(&mut self, a: u64, write: bool, exec: bool) -> Fault {
        use Fault::*;
        if a >= USER_TOP { return Nothing; }
        let Some(r) = self.find(a) else { return Nothing };
        if r.prot == 0 || write && r.prot & W == 0 || exec && r.prot & X == 0 { return Refused; }
        let page = down(a);
        // Page tables come out of the same memory. Many spaces could share one page and still use up the kernel's part.
        let Some(e) = entry(self.cr3, page, !tight(0) || needed()) else { return NoMemory };
        let enough = || usage().0 >= 4096 * PAGE || needed();
        if *e & 1 != 0 {
            // Already present with the right permission: a stale translation, just retry.
            let answer = if !write || *e & 2 != 0 { Ready } else if *e & COPY == 0 { Refused } else {
                let old = *e & ADDR;
                if *e & NOT_OURS == 0 && alone(old) { *e = *e & !COPY | 2; } else {
                    let Some(p) = enough().then(|| copy_frame(old)).flatten() else { return NoMemory };
                    let_go(*e);
                    *e = p | bits(r.prot);
                }
                Ready
            };
            arch::invlpg(page);
            return answer;
        }
        if let Back::Shared { node, off, .. } = &r.back {
            return match node.page((off + page - r.start) / PAGE) { Some(Some(p)) => { *e = p | bits(r.prot) | NOT_OURS; self.one_more(); Ready } Some(None) => NoMemory, None => PastEnd };
        }
        // A whole page of a start-up file is there once for everybody. The rest of a last page has to read as zeros, so that one is copied. The place in
        // the table was found before the page, and nothing asks for memory after it: that could take the page away.
        if let Back::File { node, off, len } = &r.back && !write && page - r.start + PAGE <= *len
            && let Some((p, counted)) = node.frame(off + page - r.start) && (!counted || share_frame(p)) {
            *e = p | bits(r.prot) & !2 | COPY | if counted { 0 } else { NOT_OURS };
            self.one_more();
            return Ready;
        }
        let Some(p) = enough().then(alloc_frame).flatten() else { return NoMemory };
        if let Back::File { node, off, len } = &r.back {
            let d = page - r.start;
            if d < *len && node.read_at(off + d, unsafe { core::slice::from_raw_parts_mut(p2v(p), (len - d).min(4096) as usize) }).is_err() {
                free_frame(p); // a program can come back here as often as it likes
                return Unreadable;
            }
        }
        *e = p | bits(r.prot);
        self.one_more();
        Ready
    }
    pub fn lookup(&self, a: u64) -> Option<u64> { if a >= USER_TOP { return None; } entry(self.cr3, a, false).filter(|e| **e & 1 != 0).map(|e| (*e & ADDR) + a % PAGE) }
    /// A space with the same in it. Both have the same pages until one of them writes. It takes page tables only, and only while the kernel has
    /// more than it needs: with pages far apart they are as much as the pages.
    pub fn fork(&mut self) -> Option<Space> {
        let mut s = Space::new()?;
        s.regions = self.regions.clone();
        (s.top, s.brk0, s.brk, s.clock, s.shy) = (self.top, self.brk0, self.brk, self.clock, self.shy);
        let mut ok = true;
        // The new space finds the pages of shared files by itself when it needs them. Only those: a private one may have changed on the disk since.
        for r in self.regions.iter().filter(|r| !matches!(r.back, Back::Shared { .. })) {
            each_page(self.cr3, r.start, r.end, &mut |e, va| {
                if !ok { return; }
                let Some(n) = entry(s.cr3, va, !tight(0)) else { ok = false; return };
                // `show_time` writes to its page from the kernel, so each space needs its own.
                if *e & NOT_OURS != 0 { *n = *e; }
                else if va != CLOCK && share_frame(*e & ADDR) { *e = *e & !2 | COPY; *n = *e; }
                else if !tight(0) && let Some(p) = copy_frame(*e & ADDR) { *n = p | *e & !ADDR; }
                else { ok = false; return }
                s.one_more();
            });
        }
        // This one has lost the right to write, also when there is no new one.
        if arch::read_cr3() == self.cr3 { arch::load_cr3(self.cr3); }
        ok.then_some(s)
    }
    /// Windows programs read the time from a fixed page instead of asking; keep it going.
    pub fn show_time(&self) {
        if !self.clock { return; }
        // Only where the program could write itself. Something else may have taken the page's place, such as a file that may only be read.
        let Some(p) = entry(self.cr3, CLOCK, false).filter(|e| **e & 3 == 3).map(|e| *e & ADDR) else { return };
        let up = crate::arch::now_ns();
        let put = |at: u64, v: u64| unsafe { let q = p2v(p + at) as *mut u32; q.add(2).write_volatile((v >> 32) as u32); q.write_volatile(v as u32); q.add(1).write_volatile((v >> 32) as u32); };
        put(8, up / 100);
        put(0x14, crate::fs::unix_ns() / 100 + 116_444_736_000_000_000);
        // What has to be added to local time to get UTC.
        put(0x20, (-crate::settings::offset() * 10_000_000) as u64);
        unsafe { (p2v(p + 0x320) as *mut u64).write_volatile(up / 1_000_000 * 64 / 1000) };
    }
    pub fn resident(&self) -> u64 { self.pages.0 * PAGE }
    pub fn most(&self) -> u64 { self.pages.1 * PAGE }
}
fn bits(prot: u8) -> u64 {
    if prot == 0 { return 0x200; } // kept, but unreachable (bit 9 marks "page is still owned")
    0x201 | 4 | if prot & W != 0 { 2 } else { 0 } | if prot & X == 0 { NX } else { 0 }
}
fn let_go(e: u64) { if e & NOT_OURS == 0 { free_frame(e & ADDR); } }
/// Visits the pages actually in use between two addresses, skipping empty stretches.
fn each_page(root: u64, start: u64, end: u64, f: &mut dyn FnMut(&mut u64, u64)) {
    let (mut a, end) = (start, end.min(USER_TOP));
    'next: while a < end {
        let mut t = root;
        for lvl in [3u64, 2, 1] {
            let e = unsafe { *(p2v(t) as *const u64).add((a >> (12 + 9 * lvl) & 511) as usize) };
            if e & 1 == 0 { let span = 1u64 << (12 + 9 * lvl); a = (a & !(span - 1)) + span; continue 'next; }
            t = e & ADDR;
        }
        let e = unsafe { &mut *(p2v(t) as *mut u64).add((a >> 12 & 511) as usize) };
        if *e & ADDR != 0 { f(e, a); }
        a += PAGE;
    }
}
impl Drop for Space {
    fn drop(&mut self) {
        if arch::read_cr3() == self.cr3 { arch::load_cr3(kernel_cr3()); }
        fn free(t: u64, lvl: u32) {
            let n = if lvl == 3 { 256 } else { 512 };
            for i in 0..n {
                let e = unsafe { *(p2v(t) as *const u64).add(i) };
                if e & ADDR == 0 { continue; }
                if lvl > 0 { free(e & ADDR, lvl - 1) } else { let_go(e) }
            }
            free_frame(t);
        }
        free(self.cr3, 3);
    }
}

pub fn user_fault(a: u64, write: bool, exec: bool) -> Fault {
    if a < USER_TOP { task::cur().space().borrow_mut().fault(a, write, exec) } else { Fault::Nothing }
}

// ---- reaching into the running program's memory, always checked first ----
pub const EFAULT: i32 = 14;
fn check(a: u64, len: u64, write: bool) -> Result<(), i32> {
    if len == 0 { return Ok(()); }
    let end = a.checked_add(len).ok_or(EFAULT)?;
    if a < 4096 || end > USER_TOP { return Err(EFAULT); }
    let space = task::cur().space();
    let mut s = space.borrow_mut();
    let mut p = down(a);
    while p < end {
        let ok = entry(s.cr3, p, false).is_some_and(|e| *e & 5 == 5 && (!write || *e & 2 != 0));
        if !ok { match s.fault(p, write, false) { Fault::Ready => {} Fault::Unreadable => return Err(5), Fault::NoMemory => return Err(12), _ => return Err(EFAULT) } }
        p += PAGE;
    }
    Ok(())
}
/// For a call that uses something up before it answers: error 12 while nothing is lost yet, if there is no memory for the answer. Ask after the last wait.
/// An address that isn't the program's is no reason to stop here. Linux loses the answer then, too.
pub fn room(a: u64, len: u64) -> Result<(), i32> { if a == 0 { return Ok(()); } check(a, len, true).or_else(|e| if e == 12 { Err(12) } else { Ok(()) }) }
/// Checks a program's buffer again after waiting: another of its threads may have given the memory back.
pub fn still(b: &[u8], write: bool) -> Result<(), i32> {
    let a = b.as_ptr() as u64;
    if a < USER_TOP { check(a, b.len() as u64, write) } else { Ok(()) }
}
pub fn user(a: u64, len: usize) -> Result<&'static [u8], i32> {
    check(a, len as u64, false)?;
    Ok(if len == 0 { &[] } else { unsafe { core::slice::from_raw_parts(a as *const u8, len) } })
}
pub fn user_mut(a: u64, len: usize) -> Result<&'static mut [u8], i32> {
    check(a, len as u64, true)?;
    Ok(if len == 0 { &mut [] } else { unsafe { core::slice::from_raw_parts_mut(a as *mut u8, len) } })
}
pub fn get<T: Copy>(a: u64) -> Result<T, i32> { Ok(unsafe { (user(a, size_of::<T>())?.as_ptr() as *const T).read_unaligned() }) }
pub fn put<T: Copy>(a: u64, v: T) -> Result<(), i32> { unsafe { (user_mut(a, size_of::<T>())?.as_mut_ptr() as *mut T).write_unaligned(v) }; Ok(()) }
pub fn cstr(mut a: u64) -> Result<Vec<u8>, i32> {
    let mut v = Vec::new();
    loop {
        let n = (PAGE - a % PAGE) as usize;
        let s = user(a, n)?;
        if let Some(i) = s.iter().position(|b| *b == 0) { v.extend_from_slice(&s[..i]); return Ok(v); }
        v.extend_from_slice(s);
        if v.len() > 1 << 20 { return Err(7); }
        a += n as u64;
    }
}
pub type SpaceRef = Rc<core::cell::RefCell<Space>>;
