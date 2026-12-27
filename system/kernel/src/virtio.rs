//! virtio, the way virtual computers offer their devices: setting one up, and passing it buffers
//! through queues. Version 1 layout only.
//!
//! Pages handed to a device are never freed. One that stopped answering may still write into them.
use alloc::{vec, vec::Vec};
use core::sync::atomic::{Ordering, fence};
use crate::{arch, log, mem, pci};

pub unsafe fn get<T: Copy>(base: *mut u8, off: usize) -> T { unsafe { (base.add(off) as *const T).read_volatile() } }
unsafe fn set<T: Copy>(base: *mut u8, off: usize, v: T) { unsafe { (base.add(off) as *mut T).write_volatile(v) } }

pub struct Device { common: *mut u8, notify: *mut u8, notify_len: u64, step: u64, own: *mut u8, own_len: u64, agreed: u64 }

impl Device {
    /// Sets the device up as far as its queues, asking for the features in `want`. None: it can't
    /// be used, and the log says why.
    pub fn open(d: &pci::Device, want: u64) -> Option<Device> {
        let no = |why: &str| { log!("[axiom] device {:02x}:{:02x}.{} can't be used: {why}", d.bus, d.dev, d.func); None };
        // Each block of registers is described by one entry of the capability list.
        let mut blocks = [(core::ptr::null_mut::<u8>(), 0u64); 5];
        let mut step = 0;
        let mut at = if pci::read16(d, 6) & 16 != 0 { pci::read8(d, 0x34) & 0xFC } else { 0 };
        pci::enable(d);
        for _ in 0..48 {
            if at < 0x40 || at > 0xEC { break; }
            let kind = pci::read8(d, at + 3) as usize;
            if pci::read8(d, at) == 9 && matches!(kind, 1 | 2 | 4) && blocks[kind].0.is_null() {
                let (off, len) = (pci::read32(d, at + 8) as u64, pci::read32(d, at + 12) as u64);
                let Some(base) = pci::memory(d, pci::read8(d, at + 4)) else { return no("its registers aren't in memory") };
                if len == 0 || len > 16 << 20 { return no("its description makes no sense"); }
                let Some(p) = mem::device(base + off, len) else { return no("there isn't enough memory") };
                blocks[kind] = (p, len);
                if kind == 2 { step = pci::read32(d, at + 16) as u64; }
            }
            at = pci::read8(d, at + 1) & 0xFC;
        }
        let [_, (common, common_len), (notify, notify_len), _, (own, own_len)] = blocks;
        if common_len < 56 || notify.is_null() { return no("it only knows the old kind of virtio"); }
        let mut v = Device { common, notify, notify_len, step, own, own_len, agreed: 0 };
        if !v.stop() { return no("it didn't reset"); }
        unsafe {
            v.status(1);
            v.status(3);
            let mut offered = 0u64;
            for half in 0..2u32 { set(common, 0, half); offered |= (get::<u32>(common, 4) as u64) << (32 * half); }
            // 33: the device's addresses go the way the computer's own do. Nothing here translates them, so they stay the same.
            v.agreed = offered & (want | 1 << 32 | 1 << 33);
            for half in 0..2u32 { set(common, 8, half); set(common, 12, (v.agreed >> (32 * half)) as u32); }
            v.status(11);
            if !v.has(32) || get::<u8>(common, 20) & 8 == 0 { v.status(128); return no("it didn't agree on how to talk"); }
        }
        Some(v)
    }
    fn status(&self, v: u8) { unsafe { set(self.common, 20, v) } }
    /// Whether both sides agreed on a feature.
    pub fn has(&self, bit: u32) -> bool { self.agreed >> bit & 1 != 0 }
    /// A number from the device's own block; 0 when the block is too short to hold it.
    pub fn config(&self, off: usize) -> u32 { if off as u64 + 4 > self.own_len { 0 } else { unsafe { get(self.own, off) } } }
    pub fn start(&self) { self.status(15); }
    /// Resets the device, so that it lets go of every buffer. False: it didn't answer in a second.
    pub fn stop(&self) -> bool {
        self.status(0);
        let end = arch::now_ns() + 1_000_000_000;
        while unsafe { get::<u8>(self.common, 20) } != 0 { if arch::now_ns() > end { return false; } core::hint::spin_loop(); }
        true
    }
    pub fn queue(&self, n: u16) -> Option<Queue> {
        let c = self.common;
        unsafe {
            set(c, 22, n);
            let size = get::<u16>(c, 24).min(128);
            if size == 0 { return None; }
            // Each part of a queue this size fits in a page, and the size has to be a power of two.
            let size = 1 << size.ilog2();
            set::<u16>(c, 24, size);
            let bell = get::<u16>(c, 30) as u64 * self.step;
            if bell + 2 > self.notify_len { return None; }
            let parts = [mem::alloc_frame()?, mem::alloc_frame()?, mem::alloc_frame()?];
            for (i, p) in parts.iter().enumerate() { set(c, 32 + i * 8, *p as u32); set(c, 36 + i * 8, (*p >> 32) as u32); }
            let [table, ask, answer] = parts.map(mem::p2v);
            set::<u16>(ask, 0, 1); // no interrupts
            set::<u16>(c, 28, 1);
            Some(Queue { n, size, table, ask, answer, bell: self.notify.add(bell as usize), asked: 0, seen: 0, free: (0..size).collect(), held: vec![Vec::new(); size as usize] })
        }
    }
}

/// The three shared parts are the table of buffers, the ring of requests and the ring of answers.
pub struct Queue { n: u16, size: u16, table: *mut u8, ask: *mut u8, answer: *mut u8, bell: *mut u8, asked: u16, seen: u16, free: Vec<u16>, held: Vec<Vec<u16>> }

impl Queue {
    pub fn size(&self) -> usize { self.size as usize }
    /// Passes on one request. Its parts are (physical address, length, whether the device writes
    /// there). Returns the token that `done` gives back, or None when the queue is full.
    pub fn send(&mut self, parts: &[(u64, u32, bool)]) -> Option<u16> {
        if parts.is_empty() || parts.len() > self.free.len() { return None; }
        let own = self.free.split_off(self.free.len() - parts.len());
        for (i, (at, len, writes)) in parts.iter().enumerate() {
            let next = own.get(i + 1);
            let o = own[i] as usize * 16;
            unsafe {
                set(self.table, o, *at);
                set(self.table, o + 8, *len);
                set::<u16>(self.table, o + 12, next.is_some() as u16 | (*writes as u16) << 1);
                set::<u16>(self.table, o + 14, next.copied().unwrap_or(0));
            }
        }
        let head = own[0];
        self.held[head as usize] = own;
        unsafe {
            set(self.ask, 4 + (self.asked % self.size) as usize * 2, head);
            fence(Ordering::SeqCst);
            self.asked = self.asked.wrapping_add(1);
            set(self.ask, 2, self.asked);
            fence(Ordering::SeqCst);
            set(self.bell, 0, self.n);
        }
        Some(head)
    }
    /// A finished request: its token, and how many bytes the device wrote.
    pub fn done(&mut self) -> Option<(u16, u32)> {
        if unsafe { get::<u16>(self.answer, 2) } == self.seen { return None; }
        fence(Ordering::SeqCst);
        let o = 4 + (self.seen % self.size) as usize * 8;
        let (id, len): (u32, u32) = unsafe { (get(self.answer, o), get(self.answer, o + 4)) };
        self.seen = self.seen.wrapping_add(1);
        // An answer to something never asked is ignored.
        let own = core::mem::take(self.held.get_mut(id as usize)?);
        if own.is_empty() { return None; }
        self.free.extend(own);
        Some((id as u16, len))
    }
}
