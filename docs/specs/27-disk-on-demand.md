# 27. A start-up disk that is read as needed

**Status:** Not built.
**Needs first:** 01 (devices). Agree with 26, which maps start-up files directly.
**Needed by:** nothing strictly. 11, 14 and 30 put much more on the start-up disk.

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

- The loader reads only the kernel. The kernel finds the other files itself and reads each
  piece when it is first used.
- Giving memory back: pieces that can be read again are dropped when memory runs low.

## Out of scope

- Writing to the start-up disk (`docs/ROADMAP.md`, decision 3).
- Saved files. Stage 4 of spec 05 does the same for those; it can use the cache made here.
- Compressing the disk.

## Design

**The kernel gets a small list instead of learning FAT32.** `src/image.rs` writes one more
file, `/axiom/files`, naming every file with its place on the disk. The kernel reads that and
then sectors through `blk::read`. A FAT32 reader in the kernel was turned down: it is more
code that parses outside bytes, to find out what the program that built the disk already
knows. Files are written in one unbroken run of clusters by `Fat::store`, so a start and a
length are enough.

**A cache of 64 KB pieces, not whole files.** A program of 50 MB often uses a few of them.

**The old way stays as the way back.** If the list is missing or doesn't fit the disk, or
there is no disk driver for it, the loader reads everything as it does today.

## Where it goes

| File | Change |
|---|---|
| `src/image.rs` | `Fat::store` reports where it put a file; `build` writes `/axiom/files` last |
| `system/loader/src/main.rs` | `read_dir` skips reading when the list is there; reads only `/axiom/kernel.elf` and the list |
| `system/bootinfo.rs` | `BootInfo::list`, `BootInfo::list_len`: 0 when everything was read |
| `system/kernel/src/fs.rs` | `Data::Later(Later)`; `init` takes either form; `bytes`, `own`, `read_at`, `with`, `len` |
| `system/kernel/src/lazy.rs` | **new**. The list, the pieces, the cache |
| `system/kernel/src/mem.rs` | `alloc_frame` asks `lazy::give_back` before answering "none" |
| `system/kernel/src/exec.rs` | `identify` gets the first 64 KB, and the whole file only where it needs it |
| `tests/files_list.rs` | **new**. Includes the reader by `#[path]` |

`Node::with` hands out a file as one slice, and many callers use it. List them first
(`rg "\.with\(" system/kernel/src`) and change those that need only a part to `read_at`.

## Contracts

### `/axiom/files`

Text numbers would be simpler to read but slower to check. All little-endian:

| Offset | Size | Holds |
|---|---|---|
| 0 | 8 | `AXFILES1` |
| 8 | 4 | How many files |
| 12 | 4 | CRC-32 of everything from offset 16 on |
| 16 | | Files, in the order of their paths |

Each file: first sector `u64`, counted from the start of the disk; length `u64`; path length
`u16`; path. The list names every file but itself. A zero-length file has sector 0.

The reader refuses the whole list if the sum is wrong, a path is empty, longer than 4096 or
doesn't start with `/`, or a file runs past `blk::sectors`. It never panics.

Which disk? The one whose sector 0 has the partition table and whose FAT32 serial number is
the one `build` writes at offset 67 of the partition. `save::init` finds its own disk by its
own mark, so the two can't be mixed up.

### Reading

- `Later { disk, sector, len }`. A piece is 64 KB of a file, held as an `Rc<[u8]>` made of
  whole pages, in a map by `(sector, piece)`.
- `blk::read` waits for the device without switching tasks (`AGENTS.md`), so a page fault can
  read from disk safely.
- `own`, the first write, reads the whole file, as it copies the whole file today. If there
  isn't room, error 12.
- A failed read is error 5. In a page fault it is signal 7 with the story
  `<name> needed a part of its file that couldn't be read from the disk, and was closed.`

### Giving back

When fewer than 8192 pages are free, drop pieces nobody holds, longest unused first, until
16384 are free. A page mapped into a program (spec 26, stage 3) counts as held. The numbers
sit above the 4096 pages at which `alloc_user` refuses.

## Stages

1. **The list**, written by the host and checked by a host test. Nothing reads it yet.
2. **The kernel reads files by piece**, with the loader's way still there as a setting,
   `opt/axiom/readall`, read like the other settings in `main.rs`.
3. **Giving back.**

## Done when

- Adding a 400 MB file changes free memory at the start by under 2 MB.
- A 1500 MB file can be on the disk and `md5sum` of it is right.
- All tests pass in both ways of starting.

## Tests

- `tests/files_list.rs`: a real list; a cut one at every length; random bytes.
- New test `a_big_disk_starts`: a 1200 MB file of a repeating pattern, made with a hole-free
  write in the temporary folder; free memory from `/proc/meminfo`, then `cksum`. Skip it, and
  say so, when the temporary folder has under 4 GB free.
- `everyday_linux_programs_agree_with_this_computer` covers ordinary reading.
- `attack`: a mapping of a start-up file read past its end; `read` with an offset near
  `u64::MAX`. Both exist for `Data::Disk`; run them for `Later`.

## Open questions

- **Is a page fault that reads 64 KB noticeable?** Not measured. Default: read one piece; add
  reading ahead only if starting `bash` takes over twice as long as now.
- **Building the image holds it all in memory on this computer.** `image::build` returns a
  `Vec`. Default: leave it until someone needs a disk over 2 GB.

## Documents to write from

- `docs/ARCHITECTURE.md`, "Start-up" and "Files". Spec 01 for `blk`. Spec 05, stage 4.
- Microsoft's FAT32 specification, for the serial number and the partition layout.
