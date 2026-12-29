//! Devices beyond the screen, keyboard and mouse: finds them and starts their drivers.
use crate::{blk, log, net, pci, snd};

/// Comes before there are files, because they are on a disk.
pub fn disks() { pci::init(); blk::init(); }
/// Comes after: it writes some.
pub fn network() { if crate::safe() { log!("[axiom] safe start: no network"); } else { net::init(); } }
pub fn sound() { if crate::safe() { log!("[axiom] safe start: no sound"); } else { snd::init(); } }
/// Called from the main loop between turns of programs. True: there is more to do at once.
pub fn poll() -> bool { snd::poll(); net::poll() }
