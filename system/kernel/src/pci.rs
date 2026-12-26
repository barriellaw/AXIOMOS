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
