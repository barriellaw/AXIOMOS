//! Devices beyond the screen, keyboard and mouse: finds them and starts their drivers.
use crate::{blk, net, pci};

pub fn init() { pci::init(); blk::init(); net::init(); }
/// Called from the main loop between turns of programs. True: there is more to do at once.
pub fn poll() -> bool { net::poll() }
