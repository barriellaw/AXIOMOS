# 40. A file system for big disks

**Status:** Not built.
**Needs first:** 27, 39; 49, stage 1 (sums).
**Needed by:** 46 on a real PC, 47, 48, 50, 52, 53, 54, 89, 93.

## Why

Every file AXIOM works on is in memory (`fs::Data`), and the save disk is a log that is read whole
at each start. That was right for a virtual computer with a few files. A person with 200 GB of
photos can't use it. Changed files are saved whole, two names for one file come back as two files,
and nobody notices when a disk returns wrong bytes.

## In scope

- AXIOM's own format for the "AXIOM files" partition, with everything on it checked by sums.
- A cache, so that memory holds what is in use and not everything.
- Links that count, owners, times, extended attributes, holes, quotas.
- Snapshots: the whole tree as it was, cheaply.
- Bringing the files of spec 05's save disk over.

## Out of scope

- Encryption (52 adds it, below the sums), backups to another disk (54), access rules (50; this
  spec stores owners, 50 enforces them), other systems' formats (60).
- Several disks as one. Compression.

## Design

**Never write over what is in use (copy on write).** A change goes to free space; then the
pointers above it are written new, up to one root; then the root block is replaced. A power cut
leaves the old tree or the new one. Snapshots are then almost free: keep an old root.

A journal with writing in place was turned down: it needs a repair pass after a cut and gives no
snapshots, and 53, 54 and 57 want them. Using ext4 was turned down: it is a large format to write
safely, with no sums over file contents; reading it is a small job for 60.

**Sums sit in the pointer, not beside the data.** A block that is intact but in the wrong place is
caught too.

**One kind of tree for everything**: a B-tree whose keys are sorted bytes. Fewer kinds of block
means fewer kinds of mistake.

**The format can be tested without AXIOM.** It lives in one folder with no kernel types and talks
to a disk through three functions, as `save/format.rs` can be today.

## Where it goes

| File | Change |
|---|---|
| `system/files/` | **new**. The format: `layout.rs`, `tree.rs`, `space.rs`, `check.rs`, `mod.rs`. Compiled into the kernel by `#[path]`, into `src/` and into tests. Add its `cargo:rerun-if-changed` line in `build.rs` |
| `system/kernel/src/cache.rs` | **new**. Pages of files, which are changed, what to give back |
| `system/kernel/src/fs.rs` | `Data::Disk` becomes "on the disk, some of it in the cache". `Node::own`, `insert`, `take`, `chmod` stay the only doors |
| `system/kernel/src/mem.rs` | `alloc_frame` asks the cache for pages before saying "none" |
| `system/kernel/src/save/` | Stays for old save disks; reading only, once stage 5 is done |
| `system/kernel/src/sys.rs` | `0xA016` `SNAPSHOT`; `statfs`; attributes (188 to 199); quotas |
| `src/files.rs` | From spec 36: the same commands for this format |
| `tests/files_format.rs` | **new**. Everything about the format, without QEMU |

## Contracts

### On the disk

All numbers little-endian. Blocks of 4096 bytes. **The first 16 MB of the partition stay empty and
block 0 comes after them**: spec 52 puts its keys there, so a disk can be encrypted later without
moving anything.

- **Root blocks:** 0, 1, and two at the end. Each holds: mark `AXFILES1`, version `u32` (1),
  features the reader must know `u64`, features it may ignore `u64`, disk number (16 bytes), size
  in blocks `u64`, generation `u64`, pointer to the tree of trees, its own sum. A new generation
  goes to the older of 0 and 1, then to the older of the end pair. At start the newest one whose
  sum is right wins.
- **Pointer** (64 bytes): block `u64`, second block `u64` (0 for none), length in blocks `u32`,
  kind `u32`, generation `u64`, sum 32 bytes (SHA-256, whole). Tree blocks have a second copy, at
  least 64 MB away where the disk is large enough; contents of files don't. The sum is the same
  for both.
- **Tree block:** header `{ mark, level u16, count u16, tree u64, generation u64 }`, then sorted
  keys, then values. At least a third full, except the top.
- **Trees:** 1 trees and snapshots, 2 free space, 3 one for each set of files (AXIOM has
  `system-state` and `home`; `tries` for 73 and `games` for 93, which no snapshot takes in).
- **Keys in a set of files:** `(file number u64, kind u8, rest)`. Kinds: 1 the file itself (mode,
  owner, group, links, size, four times in nanoseconds, flags), 2 a name in a folder (the name's
  hash, then the name), 3 a piece of contents (offset, then a pointer; missing means a hole), 4 an
  attribute, 5 contents under 2000 bytes, kept in the tree.
- Names are bytes, 1 to 255 long, without `/` and zero. Files up to 2^63 - 1 bytes.
- **An unknown "must know" feature: refuse.** `These files were written by a newer AXIOM (<n>).
  Update AXIOM to open them.`

### Behaviour

- **Order of writing a generation:** all new blocks, both copies; flush; one root block; flush.
  Without the first flush a disk may write the root first, and a cut then leaves a root that
  points at nothing. Blocks that became free are used again only after the second flush.
- `fsync` answers 0 only when the file, its name and the root are on the disk and flushed. Several
  waiting at once share one flush.
- Without `fsync`, changes reach the disk within 5 seconds. A rename over an old file never shows
  an empty file after a cut.
- **A wrong sum:** the read answers 5, the kernel logs the path, 74's list gets a line of kind
  `trouble`, and the person is told once: `Part of <path> is damaged on the disk. The rest of your
  files are fine.` Never hand out the wrong bytes. If a tree block has a good second copy, that one
  is used and the bad one is written new elsewhere.
- **Full:** 64 MB are held back so that deleting always works. A write answers 28.
- **Memory:** the cache may use all memory nobody else wants; changed pages at most a quarter.
  `mem::tight` sees it as free, less the changed pages.
- A folder of a million names opens at once; finding one name reads at most 5 blocks.

### `SNAPSHOT` (`0xA016`)

`SNAPSHOT(op, name, name_len, buf, len)`: 0 make, 1 list (`name<TAB>time<TAB>bytes only it holds`),
2 remove, 3 bring one file or folder back (`buf` holds its path) beside the present one as `<name>
(from <date>)`. `/.snapshots/<name>/` shows each, read-only. AXIOM makes one an hour while files
change, named `auto-<time>`, a beginning that op 0 refuses to everybody else, and keeps 24 hours, 7 days and 4 weeks, fewer when less than a tenth of the disk is free. 4
keep all, `buf` holds `{ on u32 }`: while on, none goes, not by 2 and not for lack of room; a full
disk then answers 28. Only for `/axiom/care` (78) and `/axiom/backup`. 5
has anything of the person's changed since the snapshot `name`: 1 or 0, by the tree's own numbers. 6 the empty folder `buf` begins a part
of the set `games`: only for `/axiom/games`, and only at places a recipe names, since no snapshot takes it in. `rename`
between sets on one disk works. Ops 0, 1, 3 and 5 are also for `/axiom/games` (93), and 2 for names that begin with `game-`.
Op 2 otherwise: only AXIOM's own programs, after the person's yes. `name` may begin with `<disk>:` for another disk of this format; without it, the system's. People see them as "earlier
versions".

## Stages

1. **The format on this computer:** make, write, read and check, all in `tests/files_format.rs`.
2. **Cut at every write.** A pretend disk that forgets any set of unflushed writes. 10,000 random
   runs.
3. **In the kernel, read-only,** then writing, for the save disk, behind `--data` with a new kind
   of file.
4. **The cache.** Files bigger than memory. `stat` and 332 then give the blocks a file really has (105). A file's version, which 28 and `REPLACE` (104) compare, stays as long as AXIOM runs, also when the file has left the cache: keep it in the tree, or for each file that was asked about. Reading waits as 98 has it; writing and flushing in the background get the same form, `begin` and `collect`.
5. **Bring the old save disk over.** In a virtual computer: read the old file, write a new one
   beside it, check it, then use it; the old one is renamed and kept. **On a real disk** (39) the
   old format fills the Files partition itself, so there is no "beside": its contents, which fit
   in memory by design, are first written as one file with its sum to the recovery partition, or
   to an outside disk if they don't fit there. Read that back, then make the new file system, fill
   and check it. A small record next to the copy says how far it got, and a start after a power
   cut goes on from there. The copy is kept for 30 days.
6. **Snapshots.**
7. **`check` and mending**, from inside AXIOM and from this computer, and a slow read of
   everything once a month (stops on battery, spec 43).
8. **Quotas and attributes.**

## Done when

- AXIOM with 1 GB of memory copies a 10 GB folder and compares it.
- 100 power cuts on a real disk while files are written: every file reported saved is whole.
- The owner's `axiom-data.img` comes over with every file equal. **Try it on a copy, made by the
  owner.**

## Tests

- `tests/files_format.rs`: a simple model in memory does the same operations as the format, and
  the two are compared after each; every byte of a small disk damaged in turn, which must never
  crash or give wrong contents.
- `files_survive_power_off` and the rest of the save-disk tests, on the new format.
- Give the format 30 minutes of random operations in the nightly run on GitHub, 60 seconds in
  `cargo test`.
- `attack`: `SNAPSHOT` with addresses and lengths that wrap; paths with `..` to op 3.
- **On the reference PC, by hand. Not run yet.** 100 cuts with the power button held; fill the
  disk to the last byte and delete; 24 hours of copying with sums compared.

## Open questions

- SHA-256 for every block is slow without the processor's help. Default: use spec 49's library,
  which uses the SHA instructions the reference PC has; measure, and if it costs more than 10% of
  copying speed, use BLAKE3 only after it is on spec 49's list. **The kernel doesn't use those instructions yet,** and
  whether it can is not confirmed: 49, "careful with registers", says why. Whoever builds this begins there.
- Sum over the first 32 or fewer bytes? Default: all 32. Disk space is cheap and it lets 52 build
  on it.
- One set of files for each account, to give each its own snapshots? Default: yes, from spec 50
  on.

## Documents to write from

- Ohad Rodeh, "B-trees, Shadowing, and Clones" (2008).
- `docs/specs/05-persistent-files.md` and `system/kernel/src/save/format.rs`, for what must come
  over.
- `man 2 fsync`, `man 7 xattr`, POSIX.1-2017 on `rename`.
