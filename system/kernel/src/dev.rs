//! Devices beyond the screen, keyboard and mouse: finds them and starts their drivers.
use crate::{blk, pci};

pub fn init() { pci::init(); blk::init(); }
