# 01. Devices: finding them, talking to them, and a disk driver

**Status:** Built. Stage 1 `2eb341a`, stages 2 and 3 `212d5f4`. Stage 4 (device interrupts) is left until
a measurement calls for it.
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
- A place for drivers to be started from.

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

**Ask, do not interrupt.** The kernel runs with interrupts off except in `arch::idle`, and
that rule is what makes `arch::Global` sound. A driver looks at the device's answer itself. The
disk driver keeps looking until its request is finished, and nothing else in AXIOM runs
meanwhile. A device whose data arrives unasked (the network card) needs a turn in the main loop
instead: the first spec that has one adds `dev::poll()` there, before `task::run_all()`. The
loop runs every millisecond at the latest, because the tick wakes `arch::idle`.

Devices are told not to interrupt, in two places: bit 10 of the PCI command word, and the
available ring's flags. Nothing here would acknowledge an interrupt, so one that came would
stay raised.

**Do not switch tasks while waiting for a disk.** `task::try_cur()` cannot tell whether that is
safe: `task::spawn` sets the current task while it still runs on the boot stack, and
`task::yield_now` there would save the wrong stack. Whoever adds switching needs another test
for it, and a lock on the disk.

**Never hand a program's memory to a device.** Device buffers are whole pages from
`mem::alloc_frame`, owned by the driver. Data is copied between those and the program's buffer
by the system call, with the usual `mem::user` checks. This costs one copy and removes a whole
class of mistakes.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/arch.rs` | Add `inl(port) -> u32` and `outl(port, u32)` beside `inb`, `outb`, `outw` |
| `system/kernel/src/mem.rs` | Add `device(phys, len) -> Option<*mut u8>` (see Contracts) |
| `system/kernel/src/pci.rs` | **new**. Bus scan, configuration read and write, the list of devices |
| `system/kernel/src/virtio.rs` | **new**. Transport and queues |
| `system/kernel/src/blk.rs` | **new**. The disk driver |
| `system/kernel/src/dev.rs` | **new**. `init()`; calls each driver |
| `system/kernel/src/main.rs` | `mod` lines; `dev::init()` after `ps2::init()`; the disk check for the tests |
| `src/lib.rs` | `computer_with(disk, data: Option<&Path>)` (see Tests) |

`system/kernel/src` is already in the `cargo:rerun-if-changed` list in `build.rs`.

## Contracts

### PCI

```
address written to 0xCF8 = 0x8000_0000 | bus << 16 | device << 11 | function << 8 | (offset & 0xFC)
```

- Scan bus 0, device 0 to 31, function 0 to 7. Vendor `0xFFFF` means nothing is there. When the
  low 7 bits of the header type are 1 it is a bridge: scan the bus named at offset `0x19` too.
  Do not scan all 256 buses. Every read leaves the virtual machine, and this runs at every start.
  Check functions 1 to 7 only when bit 7 of the header type (offset `0x0E`) is set.
- `pub struct Device { bus: u8, dev: u8, func: u8, vendor: u16, device: u16, class: u32 }`
- `pub fn all() -> &'static [Device]`, `read8/16/32(&Device, off)`.
- `pub fn memory(&Device, n) -> Option<u64>`: the physical address in BAR `n`, or `None` when it is
  empty or names ports. It is 64-bit when bits 1 and 2 of its low word read `0b10`; the next BAR
  then holds the high half.
- `pub fn enable(&Device)`: set bits 1, 2 and 10 of the command word (offset 4): memory on, device
  may read and write memory, no interrupts.
- At start log one line per device: `[axiom] device 00:03.0 1af4:1001 class 010000`.

### Reaching a device's memory

`pub fn device(phys: u64, len: u64) -> Option<*mut u8>` maps the pages at the next free address
from `0xFFFF_A040_0000_0000` upward, with flags present, writable, no-execute and uncached
(`3 | 0x18 | NX`), using `entry(kernel_cr3(), va, true)`. `None` means memory ran out.

- Do not use the mapping at `PHYS`. It is cached, and QEMU puts a disk's registers at 56 TB
  (`0x3800_0000_0000`), far above the end of it.
- Do not use bit `0x80` as the screen does. `arch::init` made that one write-combining.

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

Set-up order: write status 0 and wait until it reads 0; then 1 (seen); then 3 (driver); read features, write back the
ones wanted, which must include bit 32 (version 1); write status 11; read it back and give up
if bit 8 is clear; set up queues; write status 15. Write 128 (failed) when giving up.

Reach 64-bit fields as two 32-bit halves. Everything the device shares, registers and rings
alike, is read and written with volatile access.

Queues (the "split" layout): queue size is at most 128, so each of the three parts fits in one
page. Write the size back before enabling the queue. Set the available ring's flags to 1.
Put a fence before raising `idx`, before telling the device, and after seeing a new used `idx`.

```
descriptor: { addr u64, len u32, flags u16, next u16 }   flags: 1 = continues at `next`, 2 = device writes here
available:  { flags u16, idx u16, ring [u16; size] }
used:       { flags u16, idx u16, ring [{ id u32, len u32 }; size] }
```

To tell the device, write the queue's number as a `u16` at
`notify base + queue notify offset * multiplier`.

```rust
pub struct Device { /* common, notify, device block pointers */ }
impl Device {
    pub fn open(d: &pci::Device, want: u64) -> Option<Device>;   // None: says why in the log
    pub fn config(&self, off: usize) -> u32;                       // from the device's own block; 0 past its end
    pub fn has(&self, bit: u32) -> bool;                           // a feature both sides agreed on
    pub fn queue(&self, n: u16) -> Option<Queue>;
    pub fn start(&self);                                           // status 15
    pub fn stop(&self) -> bool;                                    // reset; false: no answer in a second
}
impl Queue {
    pub fn size(&self) -> usize;
    /// Parts are (physical address, length, device writes). Returns a token, or None when full.
    pub fn send(&mut self, parts: &[(u64, u32, bool)]) -> Option<u16>;
    /// A finished request: its token and how many bytes the device wrote.
    pub fn done(&mut self) -> Option<(u16, u32)>;
}
```

Pages given to a device come from `mem::alloc_frame` and are never freed. A device that stopped
answering may still write into them later, and a freed page may hold anything by then.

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

- Ask for features 2 (parts per request, `u32` at offset 12), 5 (read-only) and 9 (flush). Without
  2, send one page of data per request. Without 9 the device has no cache to empty, and `flush`
  has nothing to do.
- Each disk owns 32 data pages, so a request carries up to 128 KB. Longer ones are split.
- At start read sector 0 of every disk. One that ends `0x55 0xAA` is a start-up disk
  (`image::build` writes that). Writing to it answers error 30, and so does writing to a disk that
  is read-only or whose sector 0 could not be read. Spec 05 finds the start-up disk the same way.
- A length that is not a multiple of 512, or a range that wraps or passes the end, answers
  error 22. A disk number nobody has answers error 19.
- `out` and `data` are kernel memory, never a program's.
- Waiting: look for the answer in a loop, without switching tasks (see Design). After 10 seconds
  by `arch::now_ns()` reset the device and mark the disk dead. This request and every later one
  then answers error 5.
- A disk that is missing or cannot be used logs a line. AXIOM starts anyway.

## Stages

1. **List devices.** `pci.rs`, `arch::inl`/`outl`, the log lines.
2. **Open a virtio device.** `virtio.rs`, `mem::device`. Log
   `[axiom] disk 0: <N> MB` from the disk's size.
3. **Read, write, flush.** `blk.rs`. At start read sector 0 of disk 0 and log
   `[axiom] disk 0 reads` if bytes 510 and 511 are `0x55 0xAA`.
4. **Later, and only if measured to matter: device interrupts (MSI-X).** Needs more entries
   in `isr_table` in `arch.rs` (it has 34), a vector per device, and a handler that only sets
   a flag for the main loop to act on. The gain is waking from `arch::idle` sooner than the
   next tick.

## Done when

- `cargo test` passes, and the serial output of any test shows the device lines, the size
  line and `disk 0 reads`.
- With a second scratch disk attached in a test, what AXIOM wrote is in the disk's file, in the
  right place and nowhere else, and AXIOM finds it after QEMU is started again on that file.
- Writing to the start-up disk is refused.

## Tests

- In `tests/axiom.rs`, add to the `has` list of `linux_windows_and_dos_programs_run`:
  `"disk 0 reads"`.
- New test `a_second_disk_keeps_what_is_written`: needs a way to attach a second disk. Add
  `pub fn computer_with(disk: &Path, data: Option<&Path>)` in `src/lib.rs` (spec 05 uses the
  same function). It puts `snapshot=on` on the start-up disk alone, because the `-snapshot` option
  would also throw away what is written to the second disk.
- The kernel checks itself only when the `fw_cfg` entry `opt/axiom/disktest` is present (read with
  `setting` in `main.rs`). The test looks at the file itself: AXIOM reading back its own writes
  would not notice a mistake made the same way both times.
  1. The test fills the disk with a pattern that differs in every sector.
  2. AXIOM reads more than one request's worth and logs a checksum, which the test compares.
  3. AXIOM writes its own pattern in the middle and in the last sector, flushes, turns off.
  4. The test reads the file: those sectors match and every other one is unchanged.
  5. AXIOM starts again on the file and logs `[axiom] disk 1 remembered`.
- The same check logs that three things were refused: writing to the start-up disk, going past
  the end, and a length that is not a multiple of 512.
- No `attack` step: no system call in this spec takes an address. Spec 05 adds them.

## Open questions

- **Does QEMU place a virtio BAR above the memory the loader mapped?** Yes, with KVM on QEMU
  8.2: at `0x3800_0000_0000`. `mem::device` does not depend on it.
- **Queue size.** Default: the smaller of 128 and what the device offers.
- **More than one request at a time.** Default: one at a time per disk. Programs take turns
  anyway; revisit when a measurement says the disk is the slow part.

## Documents to write from

- The virtio specification, version 1.2 (OASIS): sections 2.7 (split queues), 3.1 (set-up),
  4.1 (PCI), 5.2 (block device).
- PCI Local Bus Specification 3.0, chapter 6 (configuration space).
