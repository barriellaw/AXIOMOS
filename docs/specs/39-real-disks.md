# 39. Real disks and partitions

**Status:** Not built.
**Needs first:** 37.
**Needed by:** 40, 52, 53, 65. 55 stands on 52 and 53.

## Why

`blk.rs` knows one kind of disk, virtio, which exists only in virtual computers. The reference PC
has an NVMe disk. Nothing in AXIOM reads a partition table, so it can't share a disk with another
system without the risk of writing over it.

## In scope

- NVMe disks, and SATA disks through AHCI.
- Reading, checking and writing partition tables.
- A plain command that puts AXIOM on a whole disk, for techies, before spec 55 has an installer.
- What a disk says about its own health.

## Out of scope

- The file system in the partition: 40. Encryption: 52. Installing beside Windows with a window to
  click in: 55. Several disks as one (RAID): `docs/ROADMAP.md`,
  "Deferred". Disks behind Intel VMD (spec 37 says why).

## Design

**`blk` stays the only door.** `blk::read`, `write` and `flush` keep their shape; behind them a
disk is virtio, NVMe, AHCI or USB. Everything above, `save` included, notices nothing.

**One queue pair for each processor, later.** The first version has one queue and waits for each
request, as `blk.rs` does now. 98 lets other programs run meanwhile, and this
driver then gives `begin`, `poll` and `collect` as 98 has them. More queues than one: 41, when somebody measures a need.

**A partition is a disk with a fence.** `blk` hands out a partition as its own disk number with a
start and a length, and checks every request against them in one place.

**Nothing is written to a disk nobody chose.** Disks are read-only until a person or a mark on the
disk says otherwise. This is what keeps someone's Windows alive while AXIOM is young.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/nvme.rs` | **new**. The controller, its admin queue and one queue for reading and writing |
| `system/kernel/src/ahci.rs` | **new**. SATA disks |
| `system/kernel/src/blk.rs` | Kinds of disk, partitions, the read-only rule |
| `system/partitions.rs` | **new**. Reads and writes GPT. Shared by the kernel, the loader and `src/`, as `system/bootinfo.rs` is; no other code in it |
| `system/kernel/src/sys.rs` | `0xA01C` `DISKS` |
| `system/userland/src/bin/disks.rs` | **new**. The command, at `/axiom/disks` |
| `system/loader/src/main.rs` | Fills in `part` |
| `tests/partitions.rs` | **new**. Damaged tables, without QEMU |

## Contracts

- **NVMe:** found by PCI class `01 08 02`. Admin queue of 32, one I/O queue of 64, 4 KB pages, the
  first namespace of each controller that has one. Transfers of at most the smaller of 1 MB and
  what the controller allows. `flush` sends Flush and waits. Limit 10 s, then the controller is
  reset once, then the disk is given up, as `blk.rs` does today.
- **Block size** 512 or 4096. `blk` keeps counting in 512-byte sectors and refuses a request that
  doesn't fit the disk's own size.
- **AHCI:** class `01 06 01`, each port with a disk (signature `0x101`), one command at a time,
  `READ` and `WRITE DMA EXT`, `FLUSH CACHE EXT`.
- **GPT:** check the sums of the header and the list; use the copy at the end if the first is
  wrong, and say so. Entries that overlap or leave the disk: refuse the whole table. An old-style
  table without GPT is shown and never changed.
- **Changing a table:** write the copy at the end, flush, the list, flush, the header, flush.
  AXIOM changes only entries of its own kinds (`docs/ROADMAP.md`, decision 9) and free space.
- **Read-only rule:** a write to a disk or partition answers 30 unless it is one of AXIOM's kinds,
  or was opened for writing through `DISKS` in this start.

`DISKS(op, disk, buf, len)`: 0 list, one line for each disk and partition with size, model, kind
and state. 1 open for writing (needs `admin`, spec 51; until then any program, and the kernel logs
it). 2 read, 3 write, in whole sectors. 4 health.

The start partition of the running system can be written only by `/axiom/update`, and the sectors of
53's record on it by nobody but the kernel: 1.

### Laying out a whole disk

| Part | Kind | Size |
|---|---|---|
| Start | EFI system partition, FAT32 | 512 MB |
| System A, System B | AXIOM system | 8 GB each, or an eighth of a disk under 128 GB |
| Recovery | AXIOM recovery | 2 GB |
| Files | AXIOM files | the rest |

**What is in a system partition:** the FAT32 picture that `src/image.rs` makes today, block for
block, never written while in use; behind it, once 52 is built, the tree of sums and the
signature. Its size is in the first sector. The loader finds the partition by its kind and reads
it itself through the firmware's block interface, with a small read-only FAT reader
(`system/fat.rs`, **new**, shared with the kernel), because firmware only has to understand the
start partition.

**What is on the start partition:** the loader, in two copies once 53 is built, and the record of
53. No kernel. **On Files:** everything that changes, also `/apps`, so apps outlive updates.

`disks install DISK` prints the disk's model, size, and every partition on it, then: `This erases
everything on <model>, <size>. Type the word ERASE to go on.` It refuses the disk AXIOM started
from. Until 53 is built, System B and Recovery are made and left empty. Until 40 is built, Files
holds the format of spec 05.

## Stages

1. **GPT**, read by `disks list`, with virtio disks.
2. **NVMe** in QEMU.
3. **`disks install`** in QEMU: start from the ISO, install, start from the disk alone.
4. **AHCI** in QEMU.
5. **The reference PC**: read-only for a week first, then install.
6. **Health:** NVMe's SMART page. `Your disk says it is wearing out (<n>% used). Copy your files
   somewhere safe.` at 90% or when the disk itself warns.

## Done when

- AXIOM installed by `disks install` starts from the reference PC's own disk, without the stick.
- A disk with Windows on it is the same, byte for byte, after a day of AXIOM running from a stick.

## Tests

- The save-disk tests a second time with `-device nvme` and with `ich9-ahci`.
- `a_foreign_disk_is_never_written`: a disk with a foreign partition table; use AXIOM; compare the
  file from outside.
- Power cuts at every write of `disks install`: afterwards the disk either starts or has no valid
  table. It never starts half.
- `tests/partitions.rs`: every field wrong in turn; compare a good table with `sfdisk --json`.
- `attack`: writing 53's record through `DISKS`, also as administrator; `DISKS` with addresses,
  sectors and lengths that wrap; op 3 without op 1.
- **On the reference PC, by hand. Not run yet.** Read the whole disk and compare its sum with one
  made by another system; install; 1000 files written, power held off, start again.

## Open questions

- 4 KB pages only, or longer lists for big transfers? Default: lists of pages (PRP), no SGL.
- Room for an existing system's start-up files: use its EFI partition? Default: not here. Spec 55
  decides.

## Documents to write from

- NVM Express Base Specification 2.0 and NVM Command Set Specification 1.0, nvmexpress.org.
- Serial ATA AHCI 1.3.1, intel.com; the published drafts of ACS-3.
- UEFI Specification 2.10, chapter 5 (GPT).
