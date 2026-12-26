//! The driver for the virtio network card: whole frames in and out. It is asked, and never interrupts.
use alloc::{vec, vec::Vec};
use crate::{log, mem, pci, virtio};
use super::wire::{HEAD, MOST, Mac};

const ADDRESS: u32 = 5;
/// Every frame has this much in front of it, for features AXIOM doesn't use.
const EXTRA: usize = 12;

/// `at` has the page of every request under way, by the request's number.
struct Way { q: virtio::Queue, at: Vec<u64> }
pub struct Card { dev: virtio::Device, from: Way, to: Way, free: Vec<u64>, pub mac: Mac }

impl Way {
    fn give(&mut self, page: u64, len: usize, writes: bool) { if let Some(t) = self.q.send(&[(page, len as u32, writes)]) { self.at[t as usize] = page; } }
    fn done(&mut self) -> Option<(u64, usize)> { let (t, n) = self.q.done()?; Some((self.at[t as usize], n as usize)) }
}
pub fn open() -> Option<Card> { pci::all().iter().filter(|d| d.vendor == 0x1AF4 && matches!(d.device, 0x1000 | 0x1041)).find_map(start) }
fn start(d: &pci::Device) -> Option<Card> {
    let dev = virtio::Device::open(d, 1 << ADDRESS)?;
    let no = |why: &str| { log!("[axiom] the network card at {:02x}:{:02x}.{} can't be used: {why}", d.bus, d.dev, d.func); dev.stop(); None };
    if !dev.has(ADDRESS) { return no("it has no address"); }
    let ([a, b, c, e], [f, g, ..]) = (dev.config(0).to_le_bytes(), dev.config(4).to_le_bytes());
    let (Some(from), Some(to)) = (dev.queue(0), dev.queue(1)) else { return no("it has no queues") };
    let pages = |n: usize| (0..n).map(|_| mem::alloc_frame()).collect::<Option<Vec<u64>>>();
    let (Some(spare), Some(free)) = (pages(from.size()), pages(to.size())) else { return no("there isn't enough memory") };
    let way = |q: virtio::Queue| Way { at: vec![0; q.size()], q };
    let mut card = Card { from: way(from), to: way(to), free, mac: [a, b, c, e, f, g], dev };
    card.dev.start();
    for p in spare { card.from.give(p, 4096, true); }
    Some(card)
}
impl Card {
    /// The next frame that arrived.
    pub fn receive(&mut self) -> Option<Vec<u8>> {
        let (page, n) = self.from.done()?;
        // The card says how much it wrote; it can't have been more than a page.
        let frame = unsafe { core::slice::from_raw_parts(mem::p2v(page), n.min(4096)) }.get(EXTRA..).unwrap_or(&[]).to_vec();
        self.from.give(page, 4096, true);
        Some(frame)
    }
    /// Whether another frame can go out now.
    pub fn free(&mut self) -> bool { while let Some((p, _)) = self.to.done() { self.free.push(p); } !self.free.is_empty() }
    /// Sends a frame. False: there is no room, or it is too long.
    pub fn send(&mut self, frame: &[u8]) -> bool {
        if frame.len() > HEAD + MOST || !self.free() { return false; }
        let Some(page) = self.free.pop() else { return false };
        let to = mem::p2v(page);
        unsafe {
            core::ptr::write_bytes(to, 0, EXTRA);
            core::ptr::copy_nonoverlapping(frame.as_ptr(), to.add(EXTRA), frame.len());
        }
        self.to.give(page, EXTRA + frame.len(), false);
        true
    }
}
