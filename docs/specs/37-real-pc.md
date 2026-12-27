# 37. Starting on a real PC

**Status:** Stage 1 built 2026-12-27 (`77fada5`): the ISO starts as a CD and as a USB stick, in QEMU. Stage 2 built 2026-12-27 (`2352d78`): turning off and restarting through the ACPI tables, in QEMU. Stages 3 to 5 aren't.
**Needs first:** nothing.
**Needed by:** 38, 39, 41, 42, 43, 48, 68. 44 and 45 stand on 38.

## Where what was built differs

- `tests/iso.rs` changes the arguments of the virtual computer itself; `src/lib.rs` still makes every `.iso` a CD.
- The unit test of the table is in `src/iso.rs`, not in a file of its own.
- `src/image.rs` changed too: the volume's table of clusters was one sector short at some sizes.
- Stage 2: `acpi::table` takes the memory to read from and the root's address, not only the name. Later code calls it with `mem::firmware`
  and `BootInfo.acpi`; that memory is never handed out, so no table is copied or kept.

## Why

Before stage 1:

AXIOM has only ever run in QEMU (`docs/STATUS.md`). Four things stand between it and a real PC,
before any driver:

- `src/iso.rs` writes a CD with a CD's start-up list and no partition table. Copied to a USB
  stick, most PCs won't find it.
- When something goes wrong the reason goes to a serial line (`log!`), which laptops don't have.
  `panic_screen` shows some of it, once.
- Nothing reads the ACPI tables, where a PC says how many processors it has, how to turn off and
  where its devices are. `main::power` knows QEMU's way.
- `arch::init` was written for one kind of machine. Real firmware leaves the processor in other
  states.

## In scope

- Naming one reference PC and writing down what is in it.
- A stick made from the ISO starts there.
- Reading the fixed ACPI tables, and turning off and restarting through them.
- Messages that survive a restart.
- A safe start, and a check of the hardware before AXIOM relies on it.

## Out of scope

- Drivers: 38 (USB), 39 (disks), 42 (screens), 44 (networks), 45 (sound).
- The small programs inside ACPI tables (AML). Spec 43, stage 1.
- PCs without UEFI. Secure Boot: turned off by the person until spec 52.

## Design

**One PC, known well.** The reference PC is the **Lenovo ThinkPad T14 Gen 2 with an Intel
processor** (2021). It is common second hand, business PCs of that kind are repaired and
documented, and Intel publishes manuals for its graphics and chipset. This is what Lenovo's data
sheet says is in it. Other specs point here.

| Part | What it has | Spec |
|---|---|---|
| Processor | 11th generation Core i5 or i7 (Tiger Lake), 4 cores, 8 threads | 41 |
| Graphics | Built into the processor, Intel Iris Xe | 42 |
| Disk | NVMe, M.2 2280, PCIe 4.0 x4 | 39 |
| USB | Two USB4/Thunderbolt 4 sockets, two USB-A | 38 |
| Keyboard, TrackPoint, touchpad | Touchpad by Synaptics, number `06CB:CE68`. **Not confirmed:** which bus it is on | 38 |
| Wired network | Intel I219-LM or I219-V. Some models have none | 44 |
| Wi-Fi and Bluetooth | Intel AX201 or AX210 | 44, 45 |
| Sound | Intel HD Audio with a Realtek ALC3287 | 45 |
| Security chip | TPM 2.0, a separate chip | 52 |
| Sleep | A choice in its setup: Windows (S0 low power idle) or Linux (S3) | 43 |

**Not confirmed, look before building:** whether the disk sits behind Intel's VMD controller by
default. If it does, the first version asks the person to turn that off in the PC's setup.

A desktop PC as reference was turned down: easier, but it proves nothing about batteries, lids and
touchpads, and most people have laptops.

**The same file for CD and stick.** The first 32 KB of a CD are unused, so a partition table fits
there and points at the FAT32 volume that is already inside. A separate stick image was turned
down: two files to test and to explain.

**Messages are kept in memory that isn't cleared.** The loader sets aside a small piece of memory
with a mark and a checksum. After a restart without power loss it is often still there. It is a
chance, not a promise, so a crash also shows its reason on the screen. Writing to a disk while
crashing was turned down: it could damage the files.

## Where it goes

| File | Change |
|---|---|
| `src/iso.rs` | Writes the partition table in front |
| `system/bootinfo.rs` | `acpi`, `kept`, `kept_len`, `flags`, in the order `docs/ROADMAP.md` decision 8 gives |
| `system/loader/src/main.rs` | Finds the ACPI root table in the firmware's list; sets aside the kept memory; the start menu; checks |
| `system/kernel/src/acpi.rs` | **new**. Finds a table by name, checks its sum. No other kernel file reads raw tables |
| `system/kernel/src/arch.rs` | Sets every processor feature it relies on, instead of assuming it |
| `system/kernel/src/main.rs` | `power` through the tables; `panic` writes the kept messages |
| `system/kernel/src/pci.rs` | The larger settings area, through the `MCFG` table |
| `tests/iso.rs` | Starts the ISO as a USB stick |
| `tests/acpi_tables.rs` | **new**. Throws damaged tables at the reader, without QEMU |

## Contracts

- **Stick.** A protective old-style partition table (one entry, `0xEE`, from block 1, of the file's blocks less one), a GPT at
  block 1 and a copy at the end of the file. 128 entries of 128 bytes; the first block a partition may have is 34. One entry, attributes 0,
  of kind "EFI system partition" (`C12A7328-F81F-11D2-BA4B-00A0C93EC93B`) covering `AXIOM.IMG`: from its first block to its last, which is the
  first plus the FAT32 volume's own count of sectors, less one. The volume's "hidden sectors" says where the partition starts. The CD structures
  stay where they are. GPT blocks are 512 bytes, the CD's are 2048: the file's length is a multiple of 2048 and the volume starts on such a
  boundary. The second copy takes 9 CD blocks, which the CD's size field counts. The disk's and the partition's numbers are derived from the
  volume, differ from each other, and are the same for the same files: they name a build, not one stick.
- **Writing a stick** means block for block (`dd`, or a tool's "DD mode"), which erases it. Copying the file onto a stick doesn't work. A stick
  is larger than the file, so the second copy of the table isn't in its last block, where UEFI wants it: accepted. The first copy is used.
  Nothing on a stick is verified before spec 52, and spec 39 moves the writer of the table into `system/partitions.rs`.
- **Tables read:** `XSDT` (or `RSDT`), `FACP`, `APIC`, `HPET`, `MCFG`, `DMAR` (its presence only), and the `DSDT`, which `FACP` leads to
  (offset 140, else 40). The root comes from the firmware's list: the ACPI 2.0 entry, else the 1.0 one. No alignment is assumed. The
  root's first 20 bytes sum to zero, and from revision 2 its whole length too. A table is read only if its header, and then all of it, lie in
  memory the kernel never hands out and already maps (not device memory, and not the "reserved" kind, which can be that); its length is at most 1 MB and its sum is checked; a root table has
  at most 128 entries. `acpi::table(name: &[u8; 4])` gives the first of that name. A table that is wrong is treated as missing. What was found
  is logged once. The reader imports nothing from the kernel and gets memory through a function, so that `tests/acpi_tables.rs` can use it.
  A field of `FACP` exists only if the table's length covers it.
- **Kept messages:** 64 KB, allocated by the loader at the same address when it can be had. `{
  mark u64, len u32, sum u32, bytes }`. The kernel copies every `log!` line there. At start the
  loader checks the sum, passes the old text on, then clears it. The kernel puts it in
  `/var/log/last-start.txt` and says `AXIOM stopped unexpectedly last time. The reason is in
  /var/log/last-start.txt.`
- **Never keep** typed text, file contents or programs' output there: only the kernel's own lines.
- **Safe start:** hold Shift, or choose it in the menu that Escape opens at start. Bit 0 of
  `flags`. It uses one processor, the firmware's screen mode, no network, no programs that start
  by themselves. After three starts in a row that ended in a crash before the desktop, the menu
  opens by itself.
- **The loader refuses,** with the reason on the screen, when something AXIOM needs is missing:
  `AXIOM can't start on this computer: <what>. It needs <what it needs>.` Needed: 64-bit, SSE2,
  NX, SMEP, and 900 MB of memory that programs may use. (The tests' QEMU has `-m 1024`; AXIOM then
  counts 1000 MB.)
- **It warns and goes on** when the processor doesn't promise a steady time counter ("invariant
  TSC", CPUID `0x80000007`, bit 8 of EDX): time is then checked against the `HPET` or the ACPI
  timer every second. **Never refuse for this:** measured on 2026-12-26, QEMU as the tests start
  it doesn't promise one, with KVM or without.
- **Turn off:** first the sleep registers of `FACP`: PM1a at 64 (or the address at 176 if 172 says port space), PM1b at 68 (188, 184); 0 means
  there is none. If bit 0 (`SCI_EN`) of PM1a is clear and `SMI_CMD` (48) isn't 0, write `ACPI_ENABLE` (52) there and wait for the bit. Then keep
  the other bits, put the sleep value in bits 10 to 12 and set bit 13. Just before that, nothing that happened earlier may be left to wake the
  computer: clear the enables of both `GPE` blocks (80 and 84, lengths 92 and 93, the second half of each block) and wipe their status and
  the `PM1` status registers (56 and 60) by writing back. The values come from `_S5_` in the `DSDT`, until spec 43 reads it
  properly: `08`, optionally `5C`, `_S5_`, `12`, a length of 1 to 4 bytes, a count, then values written `00`, `01` or `0A xx`. Both values are
  below 8. No match, or two that differ: don't write, a wrong value can mean sleep. A PC with reduced hardware (bit 20 of the flags at 112) is
  treated as having none. If that did nothing: say `You can turn the computer off now.`, then ask the firmware (`ResetSystem`), which should
  not return.
- **Restart:** the reset register (at 116, value at 128, only with flag bit 10, port space only), then port `0xCF9` (2, a pause, 6), then a
  triple fault. The firmware isn't asked.
- Each attempt is logged with the way, port and value before it is made, and waited on for a few seconds. The ports are worked out once, at
  the start, so that a crashed kernel can still turn a test's computer off.
- The kernel must not write outside memory the firmware's map calls free, and must leave runtime
  areas alone.

## Stages

1. **A stick that starts.** The partition table; the ISO starts in QEMU as a USB stick with OVMF.
2. **ACPI tables, off and restart.** In QEMU. `bootinfo.rs` gets `acpi` only, the loader finds the root, `acpi.rs`, `power` and the
   turn-off of a scripted crash.
3. **Kept messages, the start menu and safe start.** Also the loader's refusals, `arch.rs` setting what it relies on, and the check of the
   time counter against the `HPET`.
4. **The reference PC.** Go through the list below and write down what happened, good or bad.
5. **Hardware report.** The larger PCI settings area (`MCFG`) comes first. `hardware` in AXIOM's terminal prints the processor, memory map, every PCI
   device with its numbers, tables found and which driver took what. No serial numbers. That text
   is what a person sends when their PC doesn't work.

## Done when

- The ISO written to a stick block for block starts the reference PC to the desktop 20 times out of 20.
- Turning off turns it off, and restarting restarts it.
- After a crash made on purpose, the next start shows its reason.

## Tests

- `tests/iso.rs`: the same file as `-cdrom` and as `usb-storage` (`qemu-xhci`, `removable=on`, read-only, so that firmware can't mend it). The
  firmware also reads the CD's start-up list from a stick, so a start with the CD's blocks 16 to 18 zeroed is what shows the partition table works.
  Also one on a copy made 64 MB longer, as on a larger stick. `sfdisk --verify` and `--dump`, or `SKIPPED` without it; it exits 0 on a damaged
  table, so what it says is read. A unit test checks both tables' sums.
- `tests/acpi_tables.rs`: every length and offset wrong in turn; tables that point at each other; a 116-byte `FACP`; `_S5_` missing, twice with
  different values, and with values of 8 or more.
- `tests/axiom.rs`: AXIOM's ports on QEMU `q35` are the ones QEMU's own power-off uses, so the log says which way was taken. Off on `-machine pc`
  (port `0xB004`), restart on `q35` (reset register `0xCF9`, value `0x0F`) with a second start seen, and restart on `pc` (no reset register).
  Asking the firmware to turn off and the triple fault are tried by hand: QEMU's firmware doesn't start without tables.
- New test `a_crash_leaves_its_reason`: `crash_on_purpose`, restart without a new QEMU, read the
  file.
- **On the reference PC, by hand. Not run yet.** For each: date, commit, firmware version, result.
  1. Start from the stick 20 times, from cold and by restart.
  2. The memory size in Monitor agrees with the PC's setup screen, less what the firmware keeps.
  3. The clock is right after an hour, to one second.
  4. Turn off, restart, hold the power button.
  5. Crash on purpose, restart, read the reason.
  6. Safe start.

## Open questions

- Which PC, if the owner has another one at hand? Default: the T14 Gen 2. Changing it means
  redoing the table above and checking that public manuals exist for each part.
- Is the kept memory still there after a restart on this PC? Default: try it in stage 4; if not,
  keep the reason in a UEFI variable of at most 4 KB, written by the loader's runtime access.

- Does the reference PC turn off without its `_PTS` program (AML, spec 43)? Default: assume it does; stage 4 tries it.

## Documents to write from

- UEFI Specification 2.10 (start-up from removable disks, GPT, memory map), uefi.org.
- ACPI Specification 6.5 (root table, `FACP`, `APIC`, `MCFG`, reset register), uefi.org.
- Intel 64 and IA-32 Software Developer's Manual, volume 3.
- ECMA-119 (CD layout) and the El Torito specification.
- Lenovo PSREF, ThinkPad T14 Gen 2 (Intel).
