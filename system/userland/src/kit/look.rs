//! How AXIOM's apps look: the desktop's own colours and sizes, or a window of a program would stand out. `tests/kit.rs` compares them with `desktop.rs`.
use crate::text::Look;

pub const PANEL: u32 = 0x151C2F;
pub const RAISED: u32 = 0x212B45;
pub const EDGE: u32 = 0x35415F;
pub const TEXT: u32 = 0xE9EDF8;
pub const MUTED: u32 = 0x93A0BE;
pub const ACCENT: u32 = 0x5B8CFF;
/// Where something is typed or listed.
pub const DEEP: u32 = 0x111729;

pub const PLAIN: Look = Look { line: 20, letters: 0, wide: 0, bold: false, slanted: false, fixed: false, file: 0 };
pub const BOLD: Look = Look { bold: true, ..PLAIN };

/// Beside everything, and between two things.
pub const MARGIN: i32 = 16;
pub const GAP: i32 = 10;
/// How high a button and a line of a list are.
pub const HIGH: i32 = 30;
pub const LINE: i32 = 26;
