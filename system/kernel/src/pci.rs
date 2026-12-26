//! The PCI bus: which devices the computer has, and the registers that describe each one.
use alloc::vec::Vec;
use crate::{arch::{self, Global}, log};

pub struct Device { pub bus: u8, pub dev: u8, pub func: u8, pub vendor: u16, pub device: u16, pub class: u32 }
static ALL: Global<Vec<Device>> = Global::new(Vec::new());
pub fn all() -> &'static [Device] { ALL.get() }

fn select(bus: u8, dev: u8, func: u8, off: u8) { arch::outl(0xCF8, 1 << 31 | (bus as u32) << 16 | (dev as u32) << 11 | (func as u32) << 8 | off as u32 & 0xFC); }
fn read(bus: u8, dev: u8, func: u8, off: u8) -> u32 { select(bus, dev, func, off); arch::inl(0xCFC) }

/// Finds everything on `bus` and on the buses behind its bridges. Trying all 256 buses would be
/// simpler, but every read leaves the virtual computer and this runs at every start.
fn scan(bus: u8) {
    for dev in 0..32 {
        for func in 0..8 {
            let id = read(bus, dev, func, 0);
            if id as u16 == 0xFFFF { if func == 0 { break; } continue; }
            let d = Device { bus, dev, func, vendor: id as u16, device: (id >> 16) as u16, class: read(bus, dev, func, 8) >> 8 };
            log!("[axiom] device {bus:02x}:{dev:02x}.{func} {:04x}:{:04x} class {:06x}", d.vendor, d.device, d.class);
            let head = (read(bus, dev, func, 12) >> 16) as u8;
            ALL.get().push(d);
            // A bridge's far side always has a higher number, so this ends.
            let far = (read(bus, dev, func, 24) >> 8) as u8;
            if head & 0x7F == 1 && far > bus { scan(far); }
            if func == 0 && head & 0x80 == 0 { break; }
        }
    }
}
pub fn init() { scan(0); }

pub fn read32(d: &Device, off: u8) -> u32 { read(d.bus, d.dev, d.func, off) }
pub fn read16(d: &Device, off: u8) -> u16 { (read32(d, off) >> (off as u32 % 4 * 8)) as u16 }
pub fn read8(d: &Device, off: u8) -> u8 { (read32(d, off) >> (off as u32 % 4 * 8)) as u8 }
/// Where in physical memory the device answers for its `n`th window. None: the window is unused,
/// or is reached through ports.
pub fn memory(d: &Device, n: u8) -> Option<u64> {
    if n > 5 { return None; }
    let low = read32(d, 16 + n * 4);
    if low & 1 != 0 { return None; }
    let high = match low >> 1 & 3 { 0 => 0, 2 if n < 5 => read32(d, 20 + n * 4), _ => return None };
    let at = (high as u64) << 32 | low as u64 & !15;
    (at != 0).then_some(at)
}
/// Lets the device answer at its windows and use memory, and keeps it from interrupting: nothing
/// in the kernel would acknowledge that, so the line would stay raised.
pub fn enable(d: &Device) {
    let now = read16(d, 4) as u32;
    select(d.bus, d.dev, d.func, 4);
    arch::outl(0xCFC, now | 2 | 4 | 1 << 10);
}
