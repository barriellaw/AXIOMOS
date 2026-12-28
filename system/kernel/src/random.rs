//! Random numbers for the kernel and for programs: where they come from, and when there are enough. How they are made is in
//! `system/crypto/src/random.rs`.
//!
//! The log names sources and what they count, never a number: it ends up in a file that every program can read.
use alloc::vec::Vec;
use core::arch::{asm, x86_64::{__cpuid, __cpuid_count}};
use crypto::random::{PROCESSOR_MOST, Random, Source};
use crate::{arch, arch::Global, fs, log, mem, pci, save, virtio};

static ALL: Global<Random> = Global::new(Random::new());
/// Whether the log says already that there are enough.
static SAID: Global<bool> = Global::new(false);
const SECRET: &str = "/var/lib/axiom/random";

/// Fills `out`, also before there are enough. Whoever hands it to a program that may make keys of it asks `ready` first.
pub fn fill(out: &mut [u8]) {
    let all = ALL.get();
    if !all.ready() { all.mix(Source::Early, &arch::rdtsc().to_le_bytes()); }
    all.fill(arch::now_ns(), out);
}
pub fn ready() -> bool { ALL.get().look(arch::now_ns()) }
/// Something happened that nobody can foretell to the nanosecond. Never say what: which key it was is nobody's business.
/// The tick calls this too, so it asks for no memory and says nothing.
pub fn moment() { ALL.get().mix(Source::Moment, &arch::rdtsc().to_le_bytes()); }

/// Eight bytes from the processor. It says each time whether it had some.
fn processor(seed: bool) -> Option<u64> {
    for _ in 0..10 {
        let (v, ok): (u64, u8);
        unsafe {
            if seed { asm!("rdseed {}", "setc {}", out(reg) v, out(reg_byte) ok, options(nomem, nostack)) }
            else { asm!("rdrand {}", "setc {}", out(reg) v, out(reg_byte) ok, options(nomem, nostack)) }
        }
        if ok == 1 { return Some(v); }
        core::hint::spin_loop();
    }
    None
}
/// 64 bytes from the virtual computer's device for this. None: it has none, or that one doesn't do what it should.
fn device() -> Option<[u8; 64]> {
    let d = pci::all().iter().find(|d| d.vendor == 0x1AF4 && matches!(d.device, 0x1005 | 0x1044))?;
    let dev = virtio::Device::open(d, 0)?;
    let page = mem::alloc_frame();
    let (Some(mut q), Some(page)) = (dev.queue(0), page) else { dev.stop(); log!("[axiom] the device for random numbers can't be used"); return None };
    dev.start();
    let mut out = [0; 64];
    let token = q.send(&[(page, out.len() as u32, true)]);
    let end = arch::now_ns() + 1_000_000_000;
    let got = loop {
        if let Some((t, len)) = q.done() && Some(t) == token { break len as usize; }
        if token.is_none() || arch::now_ns() > end { break 0; }
        crate::ps2::listen();
        core::hint::spin_loop();
    };
    // Its page stays its own, but what was in it doesn't stay there.
    let at = mem::p2v(page) as *mut [u8; 64];
    unsafe { out = at.read_volatile(); }
    dev.stop();
    unsafe { at.write_volatile([0; 64]); }
    // Less than was asked for would leave zeros that count.
    if got < out.len() { log!("[axiom] the device for random numbers doesn't answer"); return None; }
    Some(out)
}

/// Asks everything there is once. `slower`: a test wants it to take longer.
pub fn init(epoch: u64, slower: Option<u32>) {
    let all = ALL.get();
    if let Some(n) = slower { all.slower(n); }
    all.mix(Source::Known, &epoch.to_le_bytes());
    all.mix(Source::Known, &arch::rdtsc().to_le_bytes());
    let (seeds, rands) = (__cpuid(0).eax >= 7 && __cpuid_count(7, 0).ebx & 1 << 18 != 0, __cpuid(1).ecx & 1 << 30 != 0);
    let ask = || seeds.then(|| processor(true)).flatten().or_else(|| rands.then(|| processor(false)).flatten());
    // Four for each heap, and never the same: whoever sees early numbers must learn nothing about what counts.
    let mut bits = 0;
    for _ in 0..4 {
        if let Some(v) = ask() { all.mix(Source::Processor, &v.to_le_bytes()); bits += 64; }
        if let Some(v) = ask() { all.mix(Source::Early, &v.to_le_bytes()); }
    }
    // A new driver, so a safe start does without it.
    let from = if crate::safe() { None } else { device() };
    if let Some(b) = &from { all.mix(Source::Device, b); }
    *SAID.get() = ready();
    log!("[axiom] random numbers: device {}, processor {}, {}", from.map_or(0, |b| b.len() * 8), bits.min(PROCESSOR_MOST), if ready() { "ready at once" } else { "not ready yet" });
}
/// Called all the time from the main loop.
pub fn tick() {
    if !*SAID.get() && ready() { *SAID.get() = true; log!("[axiom] random numbers: ready after {} ms", arch::now_ns() / 1_000_000); }
}

/// Mixes in what the last start left for this one, and leaves something else for the next. Call it once kept files are back.
/// It counts nothing: a copied disk has the same, and every program can read it.
pub fn keep() {
    let old = fs::lookup(SECRET).ok().filter(|n| n.is_file() && n.len() == 32);
    let mut b = [0; 32];
    let found = old.is_some_and(|n| n.read_at(0, &mut b) == Ok(32));
    if found { ALL.get().mix(Source::Known, &b); }
    log!("[axiom] random numbers: the last start left {}", if found { "a secret" } else { "no secret" });
    // With its folders it takes four sectors of 512 bytes at most. As with `last-start.txt`, it may never be what fills the disk.
    if !save::working() || save::space(SECRET).is_none_or(|(free, _)| 2048 > free / 8) { return; }
    fill(&mut b);
    if fs::put(SECRET, Vec::from(b)) && let Ok(n) = fs::lookup(SECRET) { n.chmod(0o600); }
}
