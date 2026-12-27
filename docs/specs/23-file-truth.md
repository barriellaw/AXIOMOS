# 23. File calls that tell the truth

**Status:** Built 2026-12-26: `renameat2`, `fallocate` and `getdents` in stage 1, then times (`a1c55d1`), link counts and
`access` (`9a29038`), locks (`e730508`, `7389bc2`) and copying (`496f960`), with fixes after a review (`df0d2df`).
Also fixed with stage 1, because they lose or damage files the same way:

- A folder moved into itself through a link was gone, with everything in it. Now error 22.
- `fallocate` and `ftruncate` changed files that were opened only for reading. Now errors 9 and 22.
- A mapped file moved to `/proc` lost its pages to other programs. `/proc` can't be moved, replaced or removed now
  (error 16), and nothing can be moved into or out of it (18).
- Two ways to stop the kernel, found while checking the above: listing a folder of 10,000 long names when little memory
  was left, and letting go of a deep folder that a program still had open. `attack` has a step for each.

Two answers differ from Linux on purpose: collapsing a range is always 95 (ext4 says 22 for an unaligned size), and
`renameat2` with flag 4 is always 22. A name longer than 255 bytes is still accepted, which Linux refuses with 36.

What stages 2 to 4 do that this page doesn't say, all as Linux does unless noted:

- Being refused another kind of `flock` loses the old one. Two programs that share a lock and both want it alone would
  otherwise wait for each other forever.
- A range lock for writing needs a file opened for writing, and one for reading a file opened for reading: 9. A place past
  the largest number is 75.
- A number that another thread closes while a lock is waited for: 9, and nothing is locked.
- An open file may hold 10,000 ranges of its own (36 to 38). When memory is short, no list of locks grows (37).
- `copy_file_range` wants two files (a folder is 21) and an output that isn't only added to (9; `sendfile` says 22).
  `sendfile` also reads from devices such as `/dev/zero`.
- Different from Linux: ranges of anything but a file, such as a folder, a pipe or `/dev/null`, are refused (22); `flock` with the bit for mandatory locks (32), which Linux
  accepts and ignores, is 22; with several holders in the way, 5 and 36 name the one that starts first in the file; and a
  time before 1970 becomes 1970.
- The time a file last changed (`ctime`) is AXIOM's own: programs can't choose it. `git` needs that to notice an edit whose
  other time was put back. After a restart it is the saved time.

Known differences, found by the review and left: a number opened only to name a file (`O_PATH`) is accepted by `flock`,
`utimensat` and `sendfile` (Linux: 9); `utimensat` with an empty name for the current folder is 2; `sendfile` refuses a pipe
opened for adding, and a local datagram socket when the file is larger than one message; a pipe whose reader leaves
halfway answers 32 and not how much went; two programs that share one table of files (`clone`) count as two
holders; with little memory left, copying answers 12 and doesn't try a smaller piece; and a thread with a table of its own leaves its ranges until the program ends.

**Needs first:** nothing.
**Needed by:** 32 (Windows file locks use the ones made here).

## Why

Several file calls answer "done" and don't do it. That is worse than refusing: the program
carries on, and files are lost or damaged. The same small program ran on this computer and
inside AXIOM on 2026-12-26:

| What it did | Linux | AXIOM |
|---|---|---|
| `renameat2` with "exchange" on `a` and `b` | the two swap | **`a` replaces `b`; what `b` held is gone** |
| `fallocate` "punch a hole" in the middle | those bytes read 0 | says yes, bytes unchanged |
| `fallocate` "collapse a range" of an unaligned size | error 22 | says yes, nothing done |
| `flock` the same file twice, "don't wait" | second is refused | both succeed |
| `fcntl` lock held by another process | refused; `F_GETLK` names the holder | granted; `F_GETLK` leaves the answer untouched |
| `utimensat` | sets the time | error 38; `touch -d` fails |
| Delete each of 3000 files while listing the folder | none left | **1022 left** |
| `stat` after `link` | link count 2 | link count 1 |
| `access` "may I run this", mode 0 | refused | yes |

`rm -r` implementations, databases, `git`, package managers and backup programs depend on
these. The code is in `sys.rs`: arms 316, 285, 73, 72, 21 and 269, and `getdents`, `put_stat`.
`rclone rcat` already fails on 280 (`docs/STATUS.md`).

## In scope

- Every row above, plus `sendfile` (40) and `copy_file_range` (326), which are declined today.
- File times to the nanosecond while AXIOM is on.
- `chown` and `setuid` also say yes and do nothing. Making them true needs owners and rights: spec
  50, stage 1. `prctl` does the same: spec 46, stage 1.

## Out of scope

- Enforcing permissions. One person, one user (`docs/ROADMAP.md`, "Deferred").
- Links that are still one file after a restart. The save log stores a path and its bytes, so
  two names become two files. That needs a new record kind in `save/format.rs`.
- Access and creation times: 75. Both answer the modified time, as now.
- Watching folders. Stage 4 of spec 02.

## Design

**Refuse what isn't built.** Any flag these calls don't handle gets an error. A program
usually has another way; it can't have one if it was told yes.

**Locks live on the file (`fs::Node`), not in a table by path.** A renamed file keeps its
locks, as on Linux, and they vanish with the file.

**`getdents` works from the names as they were when listing began.** Today `Open::off` is an
index into a list rebuilt on each call, so deleting moves everything up. Continuing after the
last name was turned down: `telldir` and `seekdir` need numbers that stay valid. The names
are copied into the open file at position 0; names gone since are skipped.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/fs.rs` | `Node::mtime` in nanoseconds; `Node::links: Cell<u32>`, kept by `insert` and `take`; `Node::locks`; `Node::set_time`; `Open::names: RefCell<Vec<String>>`; `Drop for Open` lets go of locks |
| `system/kernel/src/lock.rs` | **new**. The two kinds of lock and the check for conflicts, with no other kernel imports, so a host test can include it |
| `system/kernel/src/sys.rs` | The arms below; `getdents`; `put_stat`; `meta` |
| `system/kernel/src/task.rs` | `finish` lets go of the process's locks |
| `system/kernel/src/save/mod.rs` | Converts to seconds when writing and back when reading |
| `tests/locks.rs` | **new**. Includes `lock.rs` by `#[path]` |

`Open` and `Node` are built in several places (`rg "Open \{" system/kernel/src`). Give each a
constructor first, in its own commit.

## Contracts

### `renameat2` (316)

| Flags | Does |
|---|---|
| 0 | As now |
| 1 | Error 17 if the target exists |
| 2 | Both must exist, else error 2. They swap places. A folder can't go inside itself: 22 |
| 3, 4 and above | Error 22 |

Swap by taking both nodes out and putting both in, through `take` and `insert`, so `save`
sees it. `save` writes one batch per pass, so a power cut leaves both or neither.

### `fallocate` (285)

| Mode | Does |
|---|---|
| 0 | Makes the file long enough |
| 1 | Nothing, yes: AXIOM keeps no unused room |
| 3 | Fills the range with zeros, up to the end of the file |
| `0x10`, `0x11` | The same; `0x10` also makes the file long enough |
| other | Error 95 |

A length of 0 or a negative offset or length: 22. A sum that wraps: 27. `sys::call` adds the
two without checking today.

### Whole-file locks: `flock` (73)

Operation 1 shared, 2 exclusive, 8 let go, plus 4 for "don't wait" (error 11). Other: 22. The
holder is the open file (`Rc::as_ptr` of `Open`), so copies made by `dup` and `fork` share
it. Asking again changes the kind. Waiting uses `task::block` in a loop and answers 4 when a
signal comes.

### Range locks: `fcntl` 5, 6, 7 and 36, 37, 38

`struct { type i16, whence i16, pad i32, start i64, len i64, pid i32, pad i32 }`, 32 bytes.
Types: 0 read, 1 write, 2 let go. Length 0 means to the end, however far that moves; a
negative length counts back from `start`.

- 5 asks who is in the way: writes back that lock, or type 2 when nobody is. The holder's
  number is -1 for locks taken with 37 and 38.
- 6 and 37 answer 11 when refused. 7 and 38 wait. Waiting in a circle answers 35: before
  sleeping, follow holder to what the holder waits for, at most 64 steps.
- 5 to 7 belong to the process and go when it closes **any** number for that file, or ends.
  36 to 38 belong to the open file and need `pid` 0 on the way in, else 22.
- A process may hold at most 10,000 ranges: error 37.

`flock` and range locks don't see each other.

### Times

- 280 `utimensat(dir, path or 0, times, flags)`: two `{ seconds, nanoseconds }`; the second is
  the modified time. No `times` means now. Nanoseconds `0x3FFFFFFF` means now, `0x3FFFFFFE`
  means leave alone, above 999,999,999 otherwise 22. Flag `0x100` acts on the link itself.
  A path of 0 acts on the open file.
- 235 `utimes`, 132 `utime` and 261 `futimesat`: the older forms, through the same function.
- `put_stat` fills words 10, 12 and 14 with nanoseconds, and 332 the matching fields.
- The save log keeps seconds, so its format doesn't change. After a restart the fraction is 0.

### The rest

- **Link count.** Files report the number of names. Folders stay at 1, which `find` reads as
  "not counted".
- **`access` (21, 269, 439).** Mode bit 1 ("run") on a file with no run bits answers 13. A
  mode above 7 answers 22.
- **`sendfile(out, in, offset address or 0, count)`** and **`copy_file_range(in, its offset
  address, out, its offset address, count, flags 0)`**: copy at most 1 MB per call through a
  kernel buffer and answer how much. `in` must be a file, else 22. Writing may be short; move
  the offsets by what was written. Same file and overlapping ranges: 22 for 326.

## Stages

1. **Nothing is lost:** 316, 285, `getdents`.
2. **Times, link count, `access`.**
3. **Locks.** Host test first, then the kernel.
4. **`sendfile`, `copy_file_range`.**

## Done when

- The table above has two equal columns.
- `git init`, `git add` and `git commit` work from a script, if this computer has `git`. This
  hasn't been tried.
- `rclone rcat` gets past call 280.

## Tests

- New sample `files` in `system/userland/src/bin/`, built like `waits` and handed to the test
  as an extra file. It does each row and prints one line for each. New test
  `file_calls_do_what_they_say` runs it on this computer and inside AXIOM and compares.
- `files_survive_power_off`: swap two files, turn off, check both.
- `everyday_linux_programs_agree_with_this_computer`: `touch -d @1000000000 x; stat -c %Y x`;
  `ln a b; stat -c %h a`.
- `attack`: `fallocate` with an offset and length that wrap; `flock` with operation 99; 7
  with a kernel address, a `start` of `i64::MIN` and a length of `i64::MIN`; 10,001 ranges;
  `sendfile` from a file to itself; `utimensat` with a kernel address and with nanoseconds of
  `u64::MAX`; a thread that unmaps the lock structure while another waits on it.

## Open questions

- **Should a lock request on a pipe or console work?** Default: `flock` yes, ranges error 22.
- **Is zeroing enough for a hole?** The bytes are right but no memory is given back.
  Default: yes. Spec 26 can improve it once files are kept in pages.

## Documents to write from

- Linux manual pages: `rename(2)`, `fallocate(2)`, `flock(2)`, `fcntl(2)` ("Advisory record
  locking", "Open file description locks"), `utimensat(2)`, `getdents(2)`, `sendfile(2)`,
  `copy_file_range(2)`.
