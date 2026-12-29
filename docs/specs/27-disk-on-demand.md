# 27. A start-up disk that is read as needed

**Status:** Built 2026-12-27 (`047d1b7`, `40b7acb`, `5dad7f9`, `08a509f`).
**Needs first:** 01 (devices). Agree with 26, which maps start-up files directly.
**Needed by:** nothing strictly. 11, 14 and 30 put much more on the start-up disk.

## Where what was built differs

- Saving passes a start-up file on in pieces, so it doesn't have to fit in memory. A file that can't be read keeps the name and mode it had, and the rest of the
  batch is written again without it. The first version wrote down that the old name was gone, then failed to read the file: a moved file was lost.
- The piece that is read when there is no memory to keep one is remembered until the next. Without that, each small read fetched 64 KB.
- The loader also wants the disk to be behind the computer's first PCI root bridge, where the kernel looks.

## What was measured

2026-12-27, 1024 MB, KVM, medians of five starts; `bash` of three.

| | Before | After |
|---|---|---|
| Free memory at the start | 991 MB | 999 MB |
| The same with a 400 MB file more on the disk | 591 MB | 999 MB |
| Loader to `kernel ready` | 0.04 s | 0.06 s; it now includes drawing the desktop's background |
| The same with the 400 MB file | 0.16 s | 0.06 s |
| `bash -c true`, first and later | 1.6 and 1.7 ms | 2.2 and 1.8 ms |

So nothing is read ahead.

## Why

- **Every file on the start-up disk is read into memory before the kernel starts**, wanted or
  not. `read_dir` in the loader opens each one and copies it into `pages`. Run on 2026-12-26:
  adding one 400 MB file with `--add` left 602 MB of memory free instead of 1002 MB, though
  nothing ever opened it. The computer has 1024 MB.
- **It takes longer to start** for the same reason: 1.4 seconds instead of 0.6 in that run.
  Part of that is this computer building the bigger disk; the two weren't timed apart.
- **A disk with more on it than memory can't start.** `pages` stops with
  `AXIOM could not start: not enough memory`. Read in the code, not tried.

Specs 11 (support files), 14 (about 400 time zone files) and 30 (lettering for more
alphabets) all make the disk larger.

## In scope

- The loader reads only the kernel and a list of files. The kernel reads each piece of the others when it is first used.
- Giving memory back: pieces that can be read again are dropped when memory runs low.

## Out of scope

- Writing to the start-up disk (`docs/ROADMAP.md`, decision 3).
- **Starting from a CD or an ISO file.** The kernel has no driver for one, so everything is read at the start, as before. The same goes for any
  disk that isn't virtio, until 38 and 39.
- Saved files. Stage 4 of spec 05 does the same for those; it can use the cache made here.
- Putting a piece's pages straight into programs (26).
- Compressing the disk.

## Design

**The kernel gets a small list instead of learning FAT32.** `src/image.rs` writes one more
file, `/axiom/files`, naming every file with its place on the disk. The kernel reads
sectors through `blk::read`. A FAT32 reader in the kernel was turned down: it is more
code that parses outside bytes, to find out what the program that built the disk already
knows. Files are written in one unbroken run of clusters by `Fat::store`, so a start and a
length are enough.

**A cache of 64 KB pieces, not whole files.** A program of 50 MB often uses a few of them.

**The loader decides, because nobody can later.** Once it has left the firmware's services, the files can't be fetched the old way any more. It
reads everything, as it always did, unless all of this is true:

1. The setting `opt/axiom/readall` isn't there (read by the loader itself, through the same two ports as the kernel's `setting`).
2. The start-up volume lies on a device that `virtio.rs` can drive: the nearest PCI device on the volume's device path has nothing but partitions
   after it, is `1AF4:1001` or `1AF4:1042`, sits in PCI segment 0, and lists registers of the new kind (capability 9, kinds 1 and 2).
3. `/axiom/files` is there, can be read, and passes the list's own check.
4. The volume's own serial number, in its first sector, is the list's sum. Files copied to another disk lie elsewhere.

It then says `Files are read when they are needed.`, or `Reading every file now.`

**If the kernel then can't find that disk after all,** it can't go on. It says `AXIOM could not start: the start-up disk can't be read.` on the serial line and on the screen, and
a scripted start turns off. For that, `desktop::init` comes before `fs::init`; it reads no files.

## Where it goes

| File | Change |
|---|---|
| `system/list.rs` | **new**. The list's layout, for the host, the loader and the kernel: `size`, `write`, `parse`. Without `std`; takes no memory |
| `system/kernel/src/blk.rs` | `read_pages`: one request into the driver's pages, copied to 16 frames that don't lie side by side |
| `src/image.rs`, `src/iso.rs` | `Fat::store` reports where it put a file; `build` keeps room for `/axiom/files` and fills it in when every place is known. An ISO gets none |
| `src/lib.rs` | `computer_on` hands `AXIOM_READ_ALL=1` on as the setting |
| `system/loader/src/main.rs` | The decision above; opens `/axiom/kernel.elf` and the list by name |
| `system/bootinfo.rs` | `BootInfo::list`, `BootInfo::list_len`: 0 when everything was read |
| `system/kernel/src/lazy.rs` | **new**. Finding the disk, the pieces, giving back |
| `system/kernel/src/fs.rs` | `Data::Later(Later)`; `init` takes either form; `bytes`, `change`, `share`, `read_at`, `on_disk`, `len` |
| `system/kernel/src/mem.rs` | `usage`, `tight`, `alloc_frame`, `alloc_user`; `Fault::Unreadable` |
| `system/kernel/src/exec.rs` | `identify` and `Elf::parse` look at a file by offset, and know its real length |
| `system/kernel/src/main.rs`, `system/kernel/src/dev.rs` | `pci` and `blk` start before `fs::init`, which reads `/axiom/links`. The network starts after it, because it writes files |
| `system/kernel/src/arch.rs`, `system/kernel/src/sys.rs`, `system/kernel/src/desktop.rs`, `system/kernel/src/save/mod.rs` | Whatever read whole files, or took a failed read for an empty file |
| `tests/files_list.rs` | **new**. Includes `system/list.rs` by `#[path]` |

`Node::with` hands out a file as one slice. Whatever needs only a part uses `read_at`.

## Contracts

### `/axiom/files`

Text numbers would be simpler to read but slower to check. All little-endian:

| Offset | Size | Holds |
|---|---|---|
| 0 | 8 | `AXLIST01` (spec 40 uses `AXFILES1`) |
| 8 | 4 | How many files |
| 12 | 4 | CRC-32 of everything from offset 16 on |
| 16 | 8 | A number made from the contents of all files. Two disks that differ only inside a file differ here, and so in the sum. Nobody else reads it |
| 24 | | Files, in the order of their paths, compared byte by byte |

Each file: first sector `u64`, counted from the start of the **volume**, so that spec 39 can put the volume elsewhere; length `u64`; path length
`u16`; path. The list names every file but itself and those in `/EFI`, which the old way leaves out too. A zero-length file has sector 0.

The reader refuses the whole list if the sum is wrong, bytes are missing or left over, a path is empty, longer than 4096, not UTF-8, not after the one
before it, or doesn't start with `/`, or a file starts at sector 0 though it has bytes, or runs past the end of the volume. It never panics, and never takes memory because of a
number in the list.

**Which disk?** The FAT32 serial number at offset 67 of the partition is the list's sum, so a list and its disk belong together. The kernel takes the first disk with a
partition table and a partition that has that number, and adds where the partition begins. An exact copy of the disk has the same number and the same files, so either will do. `save::init` finds its own disk by its
own mark, so the two can't be mixed up.

### Reading

- `Later { sector, len }`. A piece is 64 KB of a file, held as 16 page frames, so that spec 26 can map them. (An `Rc<[u8]>` can't: its counts come first, so its bytes never start on a page.)
  What lies after the file's end in its last page is zeroed: on the disk the list or another file's bytes could follow.
- The cache is one table, made at the start, for at most half of memory. A piece is found by its first sector, in sets of eight chosen by a hash of it (neighbours would otherwise share a few sets); a full set lets go of the one unused longest.
  Its key is disk, sector and how many bytes of the file it holds, so files that overlap on a damaged disk don't get each other's zeros. Spec 05, stage 4, needs an offset of its
  own: its files don't begin at a sector.
- **Nothing may ask for memory between finding a piece and having copied from it,** or the piece could be given away meanwhile. So the room comes first, then the copy.
- One more piece is set aside at the start. When there is no memory to keep a piece, it is read into that one, and nothing else changes: reading always works.
- A device writes into the driver's own pages, as before. The cache gets a copy.
- `blk::read` waits for the device without switching tasks (`AGENTS.md`), so a page fault can
  read from disk safely.
- The first write reads the whole file, as it copies the whole file today. If there
  isn't room, error 28, as today. Cutting a file to nothing (`O_TRUNC`) reads nothing.
- `read_at` returns a `Result`: a failed read is error 5, never a short file. In a page fault it is signal 7 with the story
  `<name> needed a part of its file that couldn't be read from the disk and was closed.` The page taken for it goes back first: a program can try for ever.
- A start-up file that got a new mode is saved with its contents. If those can't be read, or there is no memory for them, `save` leaves out that file only, says so once, and tries again with the
  next change. It must not end all saving, and must not save an empty file.
- The name of a program's loader (`PT_INTERP`) and the `#!` line are looked at up to 4096 bytes: a file can be larger than memory.

### Giving back

When fewer than 8192 pages are free, pieces are dropped, longest unused first as far as that is cheap to know, until
16384 are free. A new piece isn't kept when that few are free. How many could be dropped is counted, so that nobody searches an empty cache. The numbers sit above the 4096 pages at which `alloc_user` refuses.

- Dropping calls `free_frame` and nothing else: no allocation, no `drop`. `alloc_frame` can therefore ask for it even in the middle of the kernel's own `alloc`,
  before it borrows `FRAMES`.
- Pages that can be dropped count as free in `usage`, and so in `tight`, `/proc/meminfo`, `statfs` and the Monitor. Otherwise reading one large
  file would make AXIOM refuse to save.
- Filling a piece: take the frames, read the disk, then enter it in the table. Nothing holds the table meanwhile.
- When spec 26 maps a piece's pages, dropping the piece leaves those with the programs. They don't count as free. (Until 2026-12-29 this said that such a piece can't be dropped. Then one page would hold 64 KB.)

## Stages

1. **The list**, written by the host and checked by a host test. Nothing reads it yet.
2. **The kernel reads files by piece, and gives them back**, with the loader's way still there. Together, because a cache that never gives back ends in a stopped kernel.

## Done when

- Adding a 400 MB file changes free memory at the start by under 2 MB.
- A 1500 MB file can be on the disk and `md5sum` of it is right (by hand: building that disk takes several times as much memory on this computer).
- All tests pass in both ways of starting.

## Tests

- `tests/files_list.rs`: a real list; a cut one at every length; random bytes.
- `large_and_odd_programs_are_recognised`: headers far into a file, and lengths that matter.
- `a_disk_larger_than_memory_starts`, in a virtual computer with less memory. `cksum` twice, then programs.
- `memory_comes_back_from_the_disk_cache`: free memory from `/proc/meminfo` after reading a lot, then a program that fills memory.
- `a_start_up_disk_that_fails_is_explained`, with QEMU's `blkdebug`.
- `everyday_linux_programs_agree_with_this_computer` covers ordinary reading.
- `a_file_that_cannot_be_read_does_not_end_saving`.
- `attack`: a mapping of a start-up file read past its end; `read` with an offset near
  `u64::MAX`; the bytes after a file's end in its last page.
- `AXIOM_READ_ALL=1 cargo test` runs everything the old way.

## Open questions

- **Is a page fault that reads 64 KB noticeable?** Default: read one piece; add
  reading ahead only if starting `bash` takes over twice as long as before. Before, on 2026-12-27: under 10 ms the first time, 1.4 ms later.
- **Building the image holds it all in memory on this computer.** `image::build` returns a
  `Vec`. Default: leave it until someone needs a disk over 2 GB.

## Documents to write from

- `docs/ARCHITECTURE.md`, "From power-on to desktop" and "Files". Spec 01 for `blk`. Spec 05, stage 4.
- Microsoft's FAT32 specification, for the serial number and the partition layout.
- The UEFI specification: device paths, `LocateDevicePath`, the PCI I/O protocol. The virtio 1.2 specification, 4.1.4, for the capabilities.
