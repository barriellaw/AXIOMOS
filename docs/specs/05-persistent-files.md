# 05. Files that survive power-off

**Status:** Not built.
**Needs first:** 01 (the disk driver).
**Needed by:** 14 (settings are remembered through this).

## Why

This is the first item on the owner's list in `docs/STATUS.md`. Everything a person makes in
AXIOM is gone at power-off:

- `fs::Data` is `Disk` (the start-up copy, used in place) or `Own` (a `Vec` in memory).
- System calls 74, 75, 162 and 306 (`fsync`, `fdatasync`, `sync`, `syncfs`) answer 0 and do
  nothing (the long arm of zeros in `sys::call`).
- `axiom_host::computer` passes `-snapshot`, so even the virtual disk forgets.
- `/proc/mounts` says `ramfs`, truthfully.

## In scope

- A second disk, the **save disk**, that holds what changed.
- Putting changes back when AXIOM starts.
- Writing changes out on a timer, when a program asks, and at power-off.
- Telling the person when nothing will be kept.

## Out of scope

- Files bigger than memory. Files still live in memory; the save disk is a copy (stage 4).
- Writing to the start-up disk. `docs/ROADMAP.md`, decision 3.
- Sharing the save disk with this computer's file manager. Spec 11 covers moving files in
  and out.
- Hard links surviving as links. Two names for one file come back as two files.

## Design

**Save the difference from the start-up disk, as a log of whole-file records.** At start the
kernel builds the file tree from the start-up disk as now, then replays the log on top:
"this file now holds these bytes", "this folder exists", "this name is gone".

**Find changes by comparing, not by hooking every call.** Every change to a file's bytes
already goes through one function, `Node::own` in `fs.rs`. Give each node a version number
that `own` raises. The saver walks the tree and compares each path's `(node number, version,
mode)` with what it last wrote. New or different: write a record. In the last list but not in
the tree: write a "gone" record. Renames need no special case; they show up as one gone and
one new.

Turned down: logging each system call by path (`open`, `rename`, `unlink`...). An open file
remembers the path it was opened by (`fs::Open::path`), which is wrong after a rename, so a
write could be saved under a name that no longer exists.

Turned down: a block-based file system with files read from disk on demand. It replaces
`fs.rs` rather than adding to it. It is the right end state and stage 4 says how to get there.

**Two halves, one live.** The disk is a header plus two equal halves. Records are appended to
the live half. When it fills, a complete, compact copy is written to the other half, and only
then does the header switch. Power can fail at any moment and the header points at something
whole.

**Nothing read from the save disk is trusted.** It is a file on this computer that anything
could have written.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/save.rs` | **new**. Format, replay, the walk, compaction |
| `system/kernel/src/fs.rs` | `Node` gains `ver: Cell<u64>`, raised in `Node::own`; `Node::chmod(mode)` so mode changes have one place; `refresh_proc` reports the real state in `mounts` |
| `system/kernel/src/sys.rs` | Arms 74, 75, 162, 306 call `save::now()`; arms 90, 91, 268 use `Node::chmod` |
| `system/kernel/src/main.rs` | `mod save;` `save::init()` after `dev::init()`; `save::tick()` in the main loop; `save::now()` at the top of `power` |
| `system/kernel/src/desktop.rs` | One message at start when there is no save disk (text below) |
| `src/lib.rs` | `computer_with(disk, data: Option<&Path>)`; the start-up drive gets `snapshot=on` on its own `-drive` instead of the global `-snapshot`; the save drive is `if=virtio,format=raw` with no snapshot. `computer(disk)` stays and passes `None` |
| `src/main.rs` | `--data FILE` and `--no-data`. Default `axiom-data.img` in the repository root, created as 256 MB of zeros when missing |
| `.gitignore` | `/axiom-data.img` |

## Contracts

### Which disk

Of the disks `blk::disks()` reports, the start-up disk is the one whose sector 0 ends
`0x55 0xAA`. The save disk is the first other disk. A save disk whose sector 0 is all zeros
is new: write a fresh header. One whose sector 0 has neither the magic below nor all zeros is
left untouched and treated as absent.

### What is saved

Every file, folder and link whose path is not under `/tmp`, `/var/tmp`, `/proc` or `/dev`,
and that differs from what `fs::init` built from the start-up disk. A start-up file that was
deleted is saved as "gone".

### Layout

All numbers little-endian. Sector size 512.

**Sector 0, the header:**

| Offset | Size | Field |
|---|---|---|
| 0 | 8 | `AXIOMSAV` |
| 8 | 4 | version, 1 |
| 12 | 4 | live half, 0 or 1 |
| 16 | 8 | generation |
| 24 | 4 | CRC-32 of bytes 0 to 23 |

Half 0 starts at sector 8. Each half is `(sectors - 8) / 2` sectors, rounded down to a
multiple of 8. Half 1 follows half 0.

**A record** starts on a sector boundary:

| Offset | Size | Field |
|---|---|---|
| 0 | 4 | `0x52435841` (`AXCR`) |
| 4 | 1 | kind: 1 file, 2 folder, 3 link, 4 gone |
| 5 | 3 | zero |
| 8 | 8 | generation (must equal the header's) |
| 16 | 4 | path length in bytes, 1 to 4096 |
| 20 | 4 | mode (permission bits only, `& 0o7777`) |
| 24 | 8 | data length |
| 32 | 8 | modified time, seconds |
| 40 | 4 | CRC-32 of the 44-byte header with this field zero, then the path, then the data |
| 44 | | path, then data (a link's data is its target), then zeros to the next sector |

CRC-32 is the common one (polynomial `0xEDB88320`, start and final value `0xFFFFFFFF`).

### Replay, at start

Read records from the start of the live half until one fails any check: wrong magic, wrong
generation, lengths that run past the half, bad CRC. Everything before that point is applied
in order; everything after is ignored. For each record:

- Run the path through `fs::normalize("/", path)`. Skip it if the result is `/` or under one
  of the four unsaved folders.
- Skip a file record whose data length is more than `mem::usage().0 / 3`, the same limit
  `Node::write_at` uses.
- File: `fs::mkdirs` the parent, insert a new `Data::Own` node. Folder: `fs::mkdirs`. Link:
  insert `Kind::Link`. Gone: `Node::take` from the parent.
- Set mode and modified time from the record.

Then record the state of the whole tree as "last written".

### Writing

- `save::tick()`: when 5 seconds have passed since the last walk and anything changed, walk
  and append. Use a global counter raised in `Node::own`, `Node::insert`, `Node::take` and
  `Node::chmod` to skip the walk when nothing changed.
- `save::now()`: walk and append at once, then `blk::flush`.
- After appending, always `blk::flush` before returning from `save::now()`.
- When the next record does not fit in the live half: compact. Write to the other half, with
  generation plus one, one record for every saved path (and one "gone" for every start-up
  path now missing); flush; write the header with the new half and generation; flush.
- When a compact copy does not fit either: stop saving, log
  `[axiom] the save disk is full`, and show the message below once.
- Collect what to write first, then write. Do not hold a borrow of any node or any
  `Global::get()` reference across `blk::write`, which waits.

### What a person sees

- No save disk at start, on the desktop (`desktop::message`), title `Files won't be kept`:
  `AXIOM was started without a save disk, so new and changed files will be lost when it is
  turned off.`
- Save disk full, title `The save disk is full`:
  `There is no room left to keep new changes. Delete files you don't need; until then, new
  changes will be lost when AXIOM is turned off.`
- Neither message is shown in script mode (`SCRIPTED` in `main.rs`); log them instead.

## Stages

1. **Read side.** Header, replay, the `(number, version, mode)` list. Test with a save disk
   image written by a host-side helper in the test.
2. **Write side.** The walk, append, `save::now()` on `sync` and at power-off.
3. **Timer, compaction, the two messages, `--data`.**
4. **Later: file contents on demand.** Add `Data::Saved { sector, len }` that reads from the
   save disk when first touched, so large saved files do not use memory until opened. This is
   the step towards a real on-disk file system and should be its own spec when its time comes.

## Done when

- Start AXIOM, make a file in `/home`, turn it off from the menu, start it again: the file is
  there with the same contents, mode and time.
- Delete a sample from `/programs`, restart: it stays deleted.
- Cut the save disk file short on this computer in the middle of the last record, start
  AXIOM: the earlier changes are there, the last one is not, nothing panics.
- Start AXIOM with a save disk of random bytes behind a valid header: it starts, logs how many
  records it took, and nothing panics.

## Tests

In `tests/axiom.rs`:

- `files_survive_power_off`: two runs of `inside` against the same save disk file (extend
  `inside` with an optional save disk path). First script: `echo kept > /home/note.txt`,
  `mkdir /home/d`, `chmod 600 /home/note.txt`, `rm /programs/hello-dos.com`, `sync`.
  Second script: `cat /home/note.txt; ls -l /home; ls /programs`. Assert `kept`, `d`,
  `rw-------`, and that `hello-dos.com` is absent.
- `a_damaged_save_disk_is_survived`: write the image from the first run, truncate it and
  flip bytes at fixed offsets, start, assert no `KERNEL PANIC` and that the script finishes.
- Path tricks in a hand-built image: records for `/proc/x`, `/tmp/x`, `../../axiom/kernel.elf`
  and a path of 5000 bytes. Assert none of them appears.
- No `attack` step: no system call here takes a new address. The hostile input is the disk,
  covered above.

## Open questions

- **Saving from the main loop stops everything for a moment**, because there is no current
  task to wait in. Default: accept it; a walk and a small append take a few milliseconds.
  Measure with 100 MB changed before doing more.
- **A newer start-up disk and an older saved copy of the same file.** Default: the saved copy
  wins, because the person changed it. Files the person never changed are not saved, so new
  system files are never hidden.
- **Size of the save disk.** Default: 256 MB, each half 128 MB. Change with a bigger file.

## Documents to write from

- Spec 01 for the disk calls. The format above is AXIOM's own.
