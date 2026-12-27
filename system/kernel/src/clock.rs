//! The processor's counter, measured against a clock whose rate is known: the `HPET`, else the ACPI timer. The loader's own
//! figure can be 300 parts in a million off, and a processor that doesn't promise a steady counter is compared again every second.
use crate::{acpi::Clocks, arch::{self, Global}, log, mem};

#[derive(Clone, Copy)]
enum Source { Hpet(*const u32), Port(u16) }
#[derive(Clone, Copy)]
struct Reference { source: Source, hz: u64, mask: u64, name: &'static str }
/// The reference, both counters when it was last compared, when to compare again, and whether the last comparison was far off.
static WATCH: Global<Option<(Reference, (u64, u64), u64, bool)>> = Global::new(None);

impl Reference {
    fn read(self) -> u64 { match self.source { Source::Hpet(m) => unsafe { m.add(0xF0 / 4).read_volatile() as u64 }, Source::Port(p) => arch::inl(p) as u64 & self.mask } }
    /// The processor's counter and this one at one moment, and how far apart the two readings may lie.
    fn both(self) -> ((u64, u64), u64) {
        let mut best = ((0, 0), u64::MAX);
        for _ in 0..8 {
            let a = arch::rdtsc();
            let r = self.read();
            let gap = arch::rdtsc() - a;
            if gap < best.1 { best = ((a + gap / 2, r), gap); }
        }
        best
    }
    /// Ticks of the processor's counter in a second, going by two of the above.
    fn rate(self, from: (u64, u64), to: (u64, u64)) -> Option<u64> {
        let n = to.1.wrapping_sub(from.1) & self.mask;
        (n > 0).then(|| ((to.0 - from.0) as u128 * self.hz as u128 / n as u128) as u64).filter(|hz| *hz > 1_000_000)
    }
}

/// The `HPET`, switched on. It must say how long its ticks are, in femtoseconds, before anything is written to it.
fn hpet(at: u64) -> Option<Reference> {
    let m = mem::device(at, 0x400)? as *mut u32;
    let (id, period) = unsafe { (m.read_volatile(), m.add(1).read_volatile()) };
    if id == u32::MAX || period == 0 || period > 100_000_000 { return None; }
    unsafe {
        // AXIOM takes no interrupts from it. One the firmware left switched on would fire again and stop the tick for good.
        for n in 0..=(id >> 8 & 31) as usize {
            let timer = m.add((0x100 + 0x20 * n) / 4);
            timer.write_volatile(timer.read_volatile() & !4);
        }
        m.add(4).write_volatile(m.add(4).read_volatile() | 1)
    }
    Some(Reference { source: Source::Hpet(m), hz: 1_000_000_000_000_000 / period as u64, mask: 0xFFFF_FFFF, name: "the HPET" })
}

/// Sets the rate by measuring for a tenth of a second. `said` is the loader's figure; `drift` is a test's wrong rate, in percent.
pub fn init(c: Clocks, said: u64, drift: Option<u64>) {
    arch::set_rate(said);
    let top = core::arch::x86_64::__cpuid(0x8000_0000).eax;
    let steady = top >= 0x8000_0007 && core::arch::x86_64::__cpuid(0x8000_0007).edx & 1 << 8 != 0;
    if !steady { log!("[axiom] clock: the processor doesn't promise a steady counter"); }
    let timer = c.timer.map(|(p, bits)| Reference { source: Source::Port(p), hz: 3_579_545, mask: (1u64 << bits) - 1, name: "the ACPI timer" });
    let found = c.hpet.and_then(hpet).into_iter().chain(timer).find_map(|r| {
        let from = r.both().0;
        // A clock that stands still must not hold up the start.
        while r.read().wrapping_sub(from.1) & r.mask < r.hz / 10 { if arch::rdtsc() - from.0 > 1 << 34 { return None; } }
        r.rate(from, r.both().0).map(|hz| (r, hz))
    });
    let Some((r, hz)) = found else { return log!("[axiom] clock: nothing to check the processor's counter against") };
    arch::set_rate(hz);
    // The rate that is now in use, so that a test sees if the measurement never got there.
    log!("[axiom] clock: {} kHz by {} (the start said {} kHz)", arch::rate() / 1000, r.name, said / 1000);
    if steady { return; }
    if let Some(percent) = drift { arch::set_rate(hz * percent / 100); }
    *WATCH.get() = Some((r, r.both().0, arch::now_ns() + 1_000_000_000, false));
}

/// Year, month and day of a time in seconds since 1970. Counts in years that begin in March, so that the odd day comes last.
pub fn date(unix: u64) -> (u64, u64, u64) {
    let days = unix / 86400 + 719_468;
    let (age, day) = (days / 146_097, days % 146_097);
    let year = (day - day / 1460 + day / 36_524 - day / 146_096) / 365;
    let day = day - (365 * year + year / 4 - year / 100);
    let month = (5 * day + 2) / 153;
    (age * 400 + year + (month > 9) as u64, if month > 9 { month - 9 } else { month + 3 }, day - (153 * month + 2) / 5 + 1)
}

/// Called from the main loop. A new rate is taken when it is more than 200 parts in a million away; one more than a tenth
/// away only when the next comparison says so too, as a virtual computer that was paused gives absurd ones.
pub fn check() {
    let Some((r, from, at, doubted)) = *WATCH.get() else { return };
    if arch::now_ns() < at { return; }
    let used = arch::rate();
    let (to, gap) = r.both();
    let mut doubt = false;
    // Readings that something got between say nothing, and after 3 seconds a 24-bit timer may have wrapped.
    if gap < used / 10_000 && to.0 - from.0 < used * 3 {
        if let Some(hz) = r.rate(from, to).filter(|hz| hz.abs_diff(used) > used / 5000) {
            doubt = !doubted && hz.abs_diff(used) > used / 10;
            if !doubt {
                arch::set_rate(hz);
                log!("[axiom] clock: now {} kHz", hz / 1000);
            }
        }
    }
    *WATCH.get() = Some((r, to, arch::now_ns() + 1_000_000_000, doubt));
}
