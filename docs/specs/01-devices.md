# 01. Devices: finding them, talking to them, and a disk driver

**Status:** Not built.
**Needs first:** nothing.
**Needed by:** 05 (files that last), 06 (networking), 10 (sound), 11 (shared folder).

## Why

The kernel can use the screen it was handed, the PS/2 keyboard and mouse (`ps2.rs`), and the
serial line (`tty::serial`). It cannot find or use anything else. The loader reads the whole
start-up disk through the firmware (`read_dir` in `system/loader/src/main.rs`) because the
kernel has no disk driver. Saving files, networking and sound all need a device first.

QEMU already gives AXIOM a virtio disk (`-drive if=virtio` in `axiom_host::computer`), so the
first driver has something to talk to with no change to the virtual computer.

## In scope

- Listing the devices on the PCI bus.
- The virtio transport: setting a device up and passing buffers through its queues.
- A virtio block (disk) driver that can read, write and flush.
- A place for drivers to be polled from.

## Out of scope

- Device interrupts. Stage 4 describes them; nothing needs them at first (see Design).
- The network, sound and shared-folder devices. Specs 06, 10 and 11 add those on top of this.
- Any non-virtio device (AHCI, NVMe, USB, e1000). Deferred in `docs/ROADMAP.md`.
- A file system on the disk. Spec 05.

## Design

**Find devices through the two configuration ports** (`0xCF8` address, `0xCFC` data). It needs
no tables from the firmware and works on QEMU's `q35` machine. Turned down: the memory-mapped
method, which needs the firmware's ACPI tables, and the kernel reads none today.

**Use the modern virtio layout** (version 1, set up through capabilities in the device's
configuration space). Turned down: the older port-based layout, which is shorter to write but
is missing on newer devices such as sound.

**Poll, do not interrupt.** The kernel runs with interrupts off except in `arch::idle`, and
that rule is what makes `arch::Global` sound. The main loop in `main.rs` already runs every
millisecond at the latest, because the tick wakes `arch::idle`. A `dev::poll()` call in that
loop gives every driver a turn without changing the rule. A request therefore waits at most
about a millisecond when nothing else is running, and no time at all while programs are busy.

**Never hand a program's memory to a device.** Device buffers are whole pages from
`mem::alloc_frame`, owned by the driver. Data is copied between those and the program's buffer
by the system call, with the usual `mem::user` checks. This costs one copy and removes a whole
class of mistakes.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/arch.rs` | Add `inl(port) -> u32` and `outl(port, u32)` beside `inb`, `outb`, `outw` |
| `system/kernel/src/mem.rs` | Add `device(phys, len) -> *mut u8` (see Contracts). Keep `max_phys` from `BootInfo` in a `Global` in `mem::init` |
| `system/kernel/src/pci.rs` | **new**. Bus scan, configuration read and write, the list of devices |
| `system/kernel/src/virtio.rs` | **new**. Transport, queues, owned pages |
| `system/kernel/src/blk.rs` | **new**. The disk driver |
| `system/kernel/src/dev.rs` | **new**. `init()` and `poll()`; calls each driver |
| `system/kernel/src/main.rs` | `mod` lines; `dev::init()` after `ps2::init()`; `dev::poll()` in the main loop before `task::run_all()` |

`system/kernel/src` is already in the `cargo:rerun-if-changed` list in `build.rs`.

## Contracts

### PCI

```
address written to 0xCF8 = 0x8000_0000 | bus << 16 | device << 11 | function << 8 | (offset & 0xFC)
```

- Scan bus 0 to 255, device 0 to 31, function 0 to 7. Vendor `0xFFFF` means nothing is there.
  Check functions 1 to 7 only when bit 7 of the header type (offset `0x0E`) is set.
- `pub struct Device { bus: u8, dev: u8, func: u8, vendor: u16, device: u16, class: u32 }`
- `pub fn all() -> &'static [Device]`, `read8/16/32(&Device, off)`, `write8/16/32`.
- `pub fn bar(&Device, n) -> Option<(u64 phys, bool io)>`: a memory BAR is 64-bit when bits 1
  and 2 of its low word read `0b10`; the next BAR then holds the high half.
- Before using a device set bits 1 and 2 of the command word (offset 4): memory on, device
  may read and write memory.
- At start log one line per device: `[axiom] device 00:03.0 1af4:1001 class 010000`.

### Reaching a device's memory

`pub fn device(phys: u64, len: u64) -> *mut u8`:

- If `phys + len <= max_phys`, return `p2v(phys)`. The loader mapped that range at `PHYS`.
- Otherwise map the pages at the next free address from `0xFFFF_A040_0000_0000` upward, with
  flags present, writable and no-execute, using `entry(kernel_cr3(), va, true)`.

That address is chosen on purpose. Each program's page table copies the kernel half's
top-level entries when it is made (`Space::new`), so a top-level entry created later would be
missing from programs that already exist. `0xFFFF_A040_0000_0000` lies under the same
top-level entry as `SCREEN`, which `mem::init` creates before any program does.

### virtio

Devices have vendor `0x1AF4`. The device number is `0x1040 + kind`, or an older number:

| Kind | Meaning | Modern | Older |
|---|---|---|---|
| 1 | network | `0x1041` | `0x1000` |
| 2 | disk | `0x1042` | `0x1001` |
| 9 | shared folder (9P) | `0x1049` | `0x1009` |
| 25 | sound | `0x1059` | none |

Capabilities: walk the list that starts at configuration offset `0x34`. Entries with id `0x09`
are virtio's: `{ id u8, next u8, len u8, type u8, bar u8, _ [u8; 3], offset u32, length u32 }`.
Type 1 is the common block, 2 the notify block (followed by a `u32` multiplier), 4 the
device's own block.

Common block, offsets in bytes:

| Offset | Size | Field |
|---|---|---|
| 0 | 4 | device feature select |
| 4 | 4 | device feature |
| 8 | 4 | driver feature select |
| 12 | 4 | driver feature |
| 18 | 2 | number of queues |
| 20 | 1 | status |
| 22 | 2 | queue select |
| 24 | 2 | queue size |
| 28 | 2 | queue enable |
| 30 | 2 | queue notify offset |
| 32 | 8 | descriptor table address |
| 40 | 8 | available ring address |
| 48 | 8 | used ring address |

Set-up order: write status 0; then 1 (seen); then 3 (driver); read features, write back the
ones wanted, which must include bit 32 (version 1); write status 11; read it back and give up
if bit 8 is clear; set up queues; write status 15.

Queues (the "split" layout): queue size is at most 128, so each of the three parts fits in one
page.

```
descriptor: { addr u64, len u32, flags u16, next u16 }   flags: 1 = continues at `next`, 2 = device writes here
available:  { flags u16, idx u16, ring [u16; size] }
used:       { flags u16, idx u16, ring [{ id u32, len u32 }; size] }
```

To tell the device, write the queue's number as a `u16` at
`notify base + queue notify offset * multiplier`.

```rust
pub struct Page { pub phys: u64 }                  // one owned page, freed on drop
impl Page { pub fn new() -> Option<Page>; pub fn bytes(&self) -> &mut [u8; 4096]; }
pub struct Device { /* common, notify, device block pointers */ }
impl Device {
    pub fn open(d: &pci::Device, want: u64) -> Option<Device>;   // None: says why in the log
    pub fn config(&self) -> *mut u8;                               // the device's own block
    pub fn queue(&mut self, n: u16) -> Option<Queue>;
}
impl Queue {
    /// Parts are (physical address, length, device writes). Returns a token, or None when full.
    pub fn send(&mut self, parts: &[(u64, u32, bool)]) -> Option<u16>;
    /// A finished request: its token and how many bytes the device wrote.
    pub fn done(&mut self) -> Option<(u16, u32)>;
}
```

### The disk driver

A request is three parts: a 16-byte header `{ kind u32, _ u32, sector u64 }` (kind 0 read,
1 write, 4 flush), the data (a multiple of 512 bytes), and one status byte the device writes
(0 means it worked). The disk's size in 512-byte sectors is the `u64` at offset 0 of the
device's own block.

```rust
pub fn disks() -> usize;
pub fn sectors(disk: usize) -> u64;
pub fn read(disk: usize, sector: u64, out: &mut [u8]) -> Result<(), i32>;   // error 5 on failure
pub fn write(disk: usize, sector: u64, data: &[u8]) -> Result<(), i32>;
pub fn flush(disk: usize) -> Result<(), i32>;
```

- Disk 0 is the start-up disk. Refuse to write to it: `write(0, ..)` answers error 30.
- `out` and `data` are kernel memory, never a program's.
- Waiting: while a request is unfinished, call `task::yield_now(true)` when there is a current
  task (`task::try_cur()`), otherwise call `dev::poll()` in a loop. Give up with error 5 after
  10 seconds by `arch::now_ns()`. Do not use `task::block()`: a signal must not abandon a
  request the device is still writing into.
- Hold no `Global::get()` reference across that wait. Take the queue out of its `Global`
  again after waking.

## Stages

1. **List devices.** `pci.rs`, `arch::inl`/`outl`, the log lines.
2. **Open a virtio device.** `virtio.rs`, `mem::device`. Log
   `[axiom] disk 0: <N> MB` from the disk's size.
3. **Read, write, flush.** `blk.rs`, `dev::poll()`. At start read sector 0 of disk 0 and log
   `[axiom] disk 0 reads` if bytes 510 and 511 are `0x55 0xAA`
   (`image::build` writes them).
4. **Later, and only if measured to matter: device interrupts (MSI-X).** Needs more entries
   in `isr_table` in `arch.rs` (it has 34), a vector per device, and a handler that only sets
   a flag for `dev::poll()` to act on. The gain is waking from `arch::idle` sooner than the
   next tick.

## Done when

- `cargo test` passes, and the serial output of any test shows the device lines, the size
  line and `disk 0 reads`.
- With a second scratch disk attached in a test, a sector written and flushed reads back the
  same after QEMU is started again on the same file.
- Writing to disk 0 is refused.

## Tests

- In `tests/axiom.rs`, add to the `has` list of `linux_windows_and_dos_programs_run`:
  `"disk 0 reads"`.
- New test `a_second_disk_keeps_what_is_written`: needs a way to attach a second disk. Add
  `pub fn computer_with(disk: &Path, data: Option<&Path>)` in `src/lib.rs` (spec 05 uses the
  same function) and a kernel self-check run only when the `fw_cfg` entry
  `opt/axiom/disktest` is present (read with `setting` in `main.rs`): write a known pattern to
  sector 8 of disk 1, flush, power off. The test then starts AXIOM again on the same file and
  the self-check logs `[axiom] disk 1 remembered` when the pattern is there.
- No `attack` step: no system call in this spec takes an address. Spec 05 adds them.

## Open questions

- **Does QEMU place a virtio BAR above `max_phys`?** Default: handle both, as `mem::device`
  does.
- **Queue size.** Default: the smaller of 128 and what the device offers.
- **More than one request at a time.** Default: one at a time per disk. Programs take turns
  anyway; revisit when a measurement says the disk is the slow part.

## Documents to write from

- The virtio specification, version 1.2 (OASIS): sections 2.7 (split queues), 3.1 (set-up),
  4.1 (PCI), 5.2 (block device).
- PCI Local Bus Specification 3.0, chapter 6 (configuration space).
