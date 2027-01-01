# 05. Files that survive power-off

**Status:** Stages 1 to 3 built 2026-12-26 (`91c2ea3`, `408255b`, `918ebb8`, `59bd6e2`). Stage 4, reading
files only when they are opened, is not built. Measurements are at the end.
**Needs first:** 01 (the disk driver).
**Needed by:** 14 (settings are remembered through this).

## Why

Before this was built, it was the first item on the owner's list in `docs/STATUS.md`. Everything a person makes in
AXIOM was gone at power-off:

- `fs::Data` is `Later` or `Disk` (the start-up copy, on the disk or used in place) or `Own` (a `Vec` in memory).
- System calls 74, 75, 162 and 306 (`fsync`, `fdatasync`, `sync`, `syncfs`) answer 0 and do
  nothing (the long arm of zeros in `sys::call`).
- `axiom_host::computer` starts the disk with `snapshot=on`, so even the virtual disk forgets.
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
mode, time)` with what it last wrote. New or different: write a record. In the last list but not in
the tree: write a "gone" record. Renames need no special case; they show up as one gone and
one new.

Turned down: logging each system call by path (`open`, `rename`, `unlink`...). An open file
remembers the path it was opened by (`fs::Open::path`), which is wrong after a rename, so a
write could be saved under a name that no longer exists.

Turned down: a block-based file system with files read from disk on demand. It replaces
`fs.rs` rather than adding to it. It is the right end state and stage 4 says how to get there.

**Two halves, one live.** The disk is two headers plus two equal halves. Records are appended to
the live half. When it fills, a complete, compact copy is written to the other half, and only
then does a new header make that half the live one. Power can fail at any moment and the newest
good header points at something whole.

**Changes go in batches.** One save is one batch, closed by an "end" record, and a batch without
its end does not count. Programs save by writing a new file and renaming it over the old one. If
records counted one by one, power lost between "the old name is gone" and "here are the new
contents" would lose both.

**The kernel never formats a disk.** A disk that starts with zeros is not an empty one: ext4 keeps
its first 1024 bytes zero. `axiom_host::new_save` makes the file with a header in it, and the
kernel leaves any disk without one alone.

**Nothing read from the save disk is trusted.** It is a file on this computer that anything
could have written. The format lives in one file with no kernel imports, so that
`tests/saves.rs` can throw damaged disks at it by the thousand.

**No recursion over the tree.** A path may be 2,000 folders deep, and the kernel's stack is small.
Walk with a list. Removing a folder needs the same care, because dropping an `Rc<Node>` drops
everything inside it: use `fs::scrap` (since 2026-12-26 `Drop` for `Node` does this, and `scrap` is gone).

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/save/format.rs` | **new**. Headers, records, CRC, reading a log and writing one. No kernel imports |
| `system/kernel/src/save/mod.rs` | **new**. Picks the disk, puts files back, the walk, compaction, what to tell the person |
| `system/kernel/src/fs.rs` | `Node` gains `ver: Cell<u64>`, raised in `Node::own`; a counter raised by every change; `scrap`; `Node::chmod(mode)` so mode changes have one place; `refresh_proc` reports the real state in `mounts` |
| `system/kernel/src/sys.rs` | Arms 74, 75, 162, 306 call `save::now()`; arms 90, 91, 268 use `Node::chmod` |
| `system/kernel/src/main.rs` | `mod save;` `desktop::letter()` (makes `welcome.txt`) and `save::init()` after `dev::init()`; `save::tick()` in the main loop; `save::now()` at the top of `power` |
| `system/kernel/src/desktop.rs` | `welcome.txt` moves to `letter()`; turning off waits once when saving failed (text below) |
| `src/lib.rs` | `new_save(path, bytes)`, `check_save(path)`. `computer_with(disk, data)` comes from spec 01 |
| `src/main.rs` | `--data FILE` and `--no-data`. Default `axiom-data.img` in the repository root, made with 2,560 MB of room when missing (256 until 2027-01-01). `--script` uses no save disk unless `--data` is given |
| `.gitignore` | `/axiom-data.img` |

## Contracts

### Which disk

The first of the disks `blk::disks()` reports that has a good header (below). The start-up disk
has none, and the disk driver refuses to write to it anyway (spec 01). Any other disk is left
untouched, and the log says so.

### What is saved

Every file, folder and link whose path is not under `/tmp`, `/var/tmp`, `/proc`, `/dev`
or `/axiom`, and that differs from what `fs::init` built from the start-up disk. A start-up file that was
deleted is saved as "gone". `/axiom` is left out so that a broken or deleted system file is whole
again at the next start. `/home/welcome.txt` belongs to the start-up tree: it is made before the
saved files are put back, also when a script runs, or deleting it would not last.

### Layout

All numbers little-endian. Sector size 512.

**A header** fills a sector:

| Offset | Size | Field |
|---|---|---|
| 0 | 8 | `AXIOMSAV` |
| 8 | 4 | version, 1 |
| 12 | 4 | live half, 0 or 1 |
| 16 | 8 | generation, from 1 |
| 24 | 8 | sectors in each half |
| 32 | 4 | CRC-32 of bytes 0 to 31 |

There is room for two, in sectors 0 and 1. The one with generation `g` goes in sector `g % 2`, so
writing a header never touches the one in use. The good one with the higher generation counts.

Half 0 starts at sector 8 and half 1 follows it. The size of a half comes from the header and never
from the size of the disk: making the file bigger must not move half 1. When the disk is shorter
than its header says, read what is there and write nothing.

**A record** starts on a sector boundary:

| Offset | Size | Field |
|---|---|---|
| 0 | 4 | `0x52435841` (`AXCR`) |
| 4 | 1 | kind: 1 file, 2 folder, 3 link, 4 gone, 5 end of a batch |
| 5 | 3 | zero |
| 8 | 8 | generation (must equal the header's) |
| 16 | 4 | path length in bytes, 1 to 4096; 0 for an end |
| 20 | 4 | mode (permission bits only, `& 0o7777`) |
| 24 | 8 | data length; 0 for a folder, a gone and an end; at most 4096 for a link |
| 32 | 8 | modified time, seconds |
| 40 | 4 | CRC-32 of the 44-byte header with this field zero, then the path, then the data |
| 44 | | path, then data (a link's data is its target), then zeros to the next sector |

CRC-32 is the common one (polynomial `0xEDB88320`, start and final value `0xFFFFFFFF`), carried on
from one record to the next: each record's CRC continues from the one before it, and the first
continues from the header's. After a cut, new records may cover only part of the old ones. What is
left behind them then never fits.

One function decides which lengths are allowed, and both the reader and the writer ask it. The
writer leaves out what the reader would refuse, and logs it: one record that is refused would hide
every one after it.

### Replay, at start

Read records from the start of the live half until one fails any check: wrong magic, wrong
generation, lengths that are not allowed or run past the half, bad CRC. That is the normal end of
the log. Hold a batch's records aside until its end record, then apply them in order. New records
go after the last whole batch. For each record:

- Run the path through `fs::normalize("/", path)`. Skip it if the result is `/` or in one of the
  unsaved folders.
- File: `fs::mkdirs` the parent, insert a new `Data::Own` node. Folder: `fs::mkdirs`; one that is
  already there keeps what is in it. Link: insert `Kind::Link`. Gone: `Node::take` from the parent.
  Whatever had the name before is let go; `Drop` for `Node` does the rest.
- Set mode and modified time from the record.

**When the log could not be read to its end, write nothing to that disk until the next start**, and
tell the person. That is so after a read error, and after a good file record whose data is more
than `mem::usage().0 / 3` (the limit `Node::write_at` uses). The next save would otherwise erase
data that is still good.

Then record the state of the whole tree as "last written".

### Writing

- `save::tick()`: save when something changed and nothing has changed since for 2 seconds, or 30
  seconds after the first change. Files are saved whole, so one that keeps growing must not be
  written every few seconds. A global counter raised in `Node::own`, `Node::insert`, `Node::take`
  and `Node::chmod` skips the walk when nothing changed.
- `save::now()`: walk, append one batch, `blk::flush`. "Last written" changes only after that.
- A batch holds the gone records first, then everything new with folders before what is in them,
  then the end.
- When the batch does not fit in the live half: compact. Work out the size first. Write to the other
  half, with generation plus one, one record for everything that differs from the start-up tree
  (and one "gone" for every start-up path now missing); flush; write the header; flush.
- When a compact copy does not fit either: write nothing, log `[axiom] the save disk is full`, show
  the message below once, and try again after the next change.
- When the disk answers with an error: stop saving, say so once.
- `fsync` and `fdatasync` answer 9 for a bad file number, 28 when the disk is full, 5 when it failed
  and 30 when it is not being written to. They answer 0 when there is no save disk. `sync` always
  answers 0.
- Collect references to nodes, not copies of what is in them. The disk driver never switches tasks
  (spec 01), so nothing can change during a save.
- Never save from the panic handler: the tree may be half changed.

### What a person sees

- No save disk at start, on the desktop (`desktop::message`), title `Files won't be kept`:
  `AXIOM was started without a save disk, so new and changed files will be lost when it is
  turned off.`
- Save disk full, title `The save disk is full`:
  `There is no room left to keep new changes. Delete files you don't need; until then, new
  changes will be lost when AXIOM is turned off.`
- The disk failed, title `Saving stopped working`:
  `The save disk gave an error. Changes from now on will be lost when AXIOM is turned off.`
- Files that could not all be put back, title `Some files weren't brought back`:
  `The save disk couldn't be read completely. It won't be changed, so nothing more is lost, but new
  changes will be gone when AXIOM is turned off.`
- Turning off or restarting from the menu when saving fails and the person has not been told: show
  the message and stay on. The second time, turn off.
- No message is shown in script mode (`SCRIPTED` in `main.rs`); log them instead.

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
  batches it took, and nothing panics.

## Tests

In `tests/saves.rs`, without QEMU: damaged, cut and random logs, and logs whose last batch reached
the disk only in part and in any order. Nothing panics, what comes back is always the state after
some whole batch, and no flushed batch is lost.

In `tests/axiom.rs`: `files_survive_power_off`, `a_damaged_save_disk_is_survived`,
`a_cut_off_save_keeps_what_was_there`, `a_full_save_disk_is_explained`,
`a_strange_disk_is_left_alone`, and `the_desktop_can_be_used_with_a_mouse` makes a file, turns off
from the menu and finds it again.

- No `attack` step: no system call here takes a new address. The hostile input is the disk,
  covered above.

## Open questions

- **Saving from the main loop stops everything for a moment**, because there is no current
  task to wait in. Default: accept it; a walk and a small append take a few milliseconds.
  Measure with 100 MB changed before doing more.
- **A newer start-up disk and an older saved copy of the same file.** Default: the saved copy
  wins, because the person changed it. Files the person never changed are not saved, so new
  system files are never hidden.
- **Size of the save disk.** 2,560 MB, each half 1,280 MB, since 46 offers Brave, which takes 490 and twice that during an update; until 2027-01-01 it was 256. A bigger one has to be made new.
- **Closing the QEMU window** is like pulling the plug: up to 30 seconds of changes are lost.

## Documents to write from

- Spec 01 for the disk calls. The format above is AXIOM's own.

## Measured

On the reference machine with KVM, 2026-12-26. AXIOM stops for this long:

| What is saved | Time |
|---|---|
| One changed file of 100 MB | 130 ms |
| 10,000 new small files | 10 ms |
| One small change beside 10,000 files | under 10 ms |
| `fsync` on a 10 MB file, average of 5, two of them with a compact copy of 115 MB | 66 ms |

Building the disk, starting, running one line and turning off takes 558 ms without a save disk,
544 ms with an empty one and 702 ms with 114 MB on it.
