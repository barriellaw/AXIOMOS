// What the boot loader tells the kernel. Shared source, compiled into both.
// All addresses are physical.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct BootInfo {
    pub fb: u64, pub width: u32, pub height: u32, pub stride: u32, pub bgr: u32,
    pub map: u64, pub map_len: u64, pub map_desc: u64,
    pub files: u64, pub file_count: u64,
    pub tsc_hz: u64, pub epoch: u64,
    pub system_table: u64, pub boot_cr3: u64, pub max_phys: u64,
    /// The start-up disk's list of files. A length of 0: `files` has them all, already read.
    pub list: u64, pub list_len: u64,
    /// Where the firmware says its ACPI tables begin (the RSDP). 0: it names none.
    pub acpi: u64,
    /// Memory for messages that outlive a restart (`kept.rs`). A length of 0: there is none.
    pub kept: u64, pub kept_len: u64,
    /// How to start: `SAFE`, or 0.
    pub flags: u64,
}
/// With as little as possible: the screen as the firmware left it, and no network.
pub const SAFE: u64 = 1;
#[repr(C)]
#[derive(Clone, Copy)]
pub struct BootFile { pub path: u64, pub path_len: u64, pub data: u64, pub len: u64 }
pub const PHYS: u64 = 0xFFFF_8000_0000_0000;
