# 75. Calls that still say yes, and file times

**Status:** Not built.
**Needs first:** nothing for all stages; 40 to keep creation times after a restart.
**Needed by:** none. 47 is happier with stages 2 and 3: `make` and `git` look at folders' times.

## Why

Promise 6 of `docs/MAIN_OS.md` is that AXIOM never says it did something it didn't. Spec 23 made the
file calls true. `docs/STATUS.md`, "Known gaps", lists what was left, and says no spec has it. Run
inside AXIOM on 2026-12-26 at `02dfb36`:

| Tried | Linux | AXIOM |
|---|---|---|
| A thread ends while it holds a "robust" lock; another asks for it | Told at once: 130, the owner died | Waits for nothing, until its own time limit (110) |
| Two files whose names are `a` with byte `0xFF`, and `a` with byte `0xFE` | Two files | **One file. The second wrote over the first** |
| A new file in a folder; the folder's time | Now | As before |
| A name of 300 letters | Error 36 | Accepted |

The second row loses a file without a word, which breaks promise 2 as well. Old zip files and disks
from other systems have such names. By reading the code: `msync` asked to wait for the disk
(`sys::call`, arm `26 | 28`) says yes and doesn't.

And SQLite with a write-ahead log fails for any database in `/home`, because `sys::mmap` refuses to
share a kept file for writing (error 19). Many programs keep their data that way.

## In scope

- Robust locks: 273 and 274.
- Names: too long, and not text.
- Times: folders, when read, when made.
- `msync`, and sharing a kept file for writing.
- `fadvise64` (221) and `sched_setaffinity` (203), which can be true with a line each.

## Out of scope

- Limits (160, 302) and priorities (140, 141): 24. `prctl` (157): 46, stage 1. Owners (92 to 94, 260)
  and `getgroups` (115): 50. Choosing among several processors: 41. `flock` on what isn't a file: it
  stays listed in `docs/STATUS.md`.
- Two names for one file after a restart: 40.
- Futexes that lend priority (operations 6 and 7). They go on answering 38.

## Design

**Each call does it, or answers an error Linux has for it.** A third way, a yes with a note in the log,
stays only for calls another spec owns. `pretend` then has no caller without a spec's number beside
it.

**Names that aren't UTF-8 are refused, not changed.** Every name in the kernel is a `String`, and
`sys::text` puts a sign for "unknown" in place of each wrong byte, so two names become one. Keeping
names as bytes would be Linux's way and touches every user of `fs`, the save format and the desktop.
Turned down for now: refusing is small, loses nothing, and says so. ZFS can be set to do the same.

**The time a file was read is kept as Linux does by default ("relatime"):** only if it is older than
the last change, or than a day. Exact times would turn each read into a change to save.

**Writes through memory are found by the processor's own mark.** It sets bit 6 of a page entry when a
program writes there. Before `save` looks for changes, the kernel collects those marks. Making the
pages read-only and catching the first write was turned down: it costs a fault for each page after each
save.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/sys.rs` | Arms 273, 274, 221, 203, 26; `text`; `mmap` stops answering 19; `put_stat` and arm 332 (`statx`) give three times; `robust_end` |
| `system/kernel/src/task.rs` | `Task::robust`; `finish` calls `sys::robust_end` **before** it lets go of the memory |
| `system/kernel/src/exec.rs` | The same before the new program's memory takes over, beside `t.clear_tid.set(0)` |
| `system/kernel/src/fs.rs` | `Node::atime`, `Node::born`; `insert` and `take` set the folder's own time; `resolve` and `create` measure names |
| `system/kernel/src/mem.rs` | `written`: collects the marks; `let_go`'s callers collect them before a page leaves a program |
| `system/kernel/src/save/mod.rs` | Calls `mem::written` before `fs::changes()` is read |
| `system/userland/src/bin/files.rs`, `system/userland/src/bin/waits.rs` | New parts, run on Linux too, so that both answers are compared |
| `tests/axiom.rs` | `file_calls_do_what_they_say`, `waiting_works_as_it_does_on_linux`, `attack` |
| `docs/ARCHITECTURE.md`, `docs/STATUS.md` | The sentence that only files which aren't kept can be shared; the gaps that are gone |

## Contracts

### Robust locks

- `set_robust_list(head, length)` (273): `length` must be 24, else 22. The address is kept in
  `Task::robust` and not looked at before the thread ends. A new thread or process starts with none.
- `get_robust_list(pid, head, length)` (274): for 0 or a thread of the same program, writes both
  words. Another program's: 1. No such thread: 3.
- The head is three words: the first entry; a signed distance from an entry to its lock; an entry being
  added or taken out just now, or 0. An entry's first word leads to the next; the last leads back to
  the head. The lowest bit of a pointer marks the kind of futex this spec leaves out: skip that entry's
  lock, and take the bit off before going on.
- **When a thread ends**, for each entry and then for the third word: read the lock (a `u32`). If its
  low 30 bits are this thread's number, write `lock & 0x8000_0000 | 0x4000_0000`, and if bit 31 was set,
  `futex_wake(lock, 1)`. Else leave it.
- **This list is the program's own and may be a lie.** Read and write with `mem::get` and `mem::put`
  only. Stop at the first error, at an address that isn't a multiple of 4 for a lock or 8 for an
  entry, and after 2048 entries. No message.
- Every way a thread ends goes through `task::finish`: its own exit, `exit_group`, a signal, a fault.
- `finish` runs with the dying program's memory still in place. After
  `arch::load_cr3(mem::kernel_cr3())` it is too late.

### Names

- A part of a path longer than 255 bytes: 36. A whole path of 4096 bytes or more: 36. For every call that
  takes a path, also when it only looks.
- Not UTF-8: 84 ("illegal byte sequence"), for every path, for the text of a link, and for the names of
  sockets. The kernel logs once for each program:
  `[axiom] <program> used a file name that isn't text, which AXIOM can't keep yet`.
- `winrun` turns 36 into 206 and 84 into 123 (`GetLastError`).
- Nothing on a save disk can break this: names there were made by the kernel. One that is too long,
  from an older AXIOM, is put back and can be opened, renamed and deleted: `resolve` asks the length
  only of names it doesn't find.

### Times

| Time | Set to now when |
|---|---|
| Folder, changed (`mtime`, `ctime`) | A name is added, taken away or renamed in it. For a move, both folders |
| File, read (`atime`) | `read` and its kin give at least one byte, or `execve` starts it, **and** it is not newer than `mtime` or `ctime`, or is older than 24 hours. Not with `O_NOATIME` (`0o1000000`) |
| Folder, read | `getdents64`, by the same rule |
| Made (`born`) | `Node::new`. Never changed by a program |

- `utimensat` (280) and the older forms set `atime` as well as `mtime`. Today they check it and drop it.
- `statx`: bit `0x800` ("made") is in the answer's mask only while it is known. For a file put back from
  the save disk it isn't, until 40, and the field is 0.
- `atime` raises no version and no count: reading alone saves nothing. After a restart it is the
  time of the last change, as now. **`save/format.rs` doesn't change.**
- A folder's new time is part of `save::State`, so a new file in a folder writes the folder's entry
  again. That is one entry of a few bytes. `put_back` must set the times **after** all entries of the
  start are in, or putting a file back would make its folder new.

### Memory and the disk

- `msync(address, length, flags)` (26): address not on a page, flags other than 1, 2, 4, or 1 with 4:
  22. Any page in it not mapped: 12. Flag 4 and a shared part of a kept file in it: collect the marks,
  then `save::now()`, and answer what that answers. Else 0.
- `mmap`, shared, writable, for a kept file: works. Error 13 stays when the file wasn't opened for
  writing.
- `mem::written()`: for each program's writable `Back::Shared` part of a kept file, clears bit 6 where
  it is set, forgets the processor's copy (`arch::invlpg`), and once for each such file sets `mtime` and
  raises its version and the count. Called by `save` before it looks, by `msync` and `fsync`, and by
  `munmap`, `mremap`, `mprotect`, `fork` and the end of a program for the pages concerned.
- While no such part exists, `written` costs one comparison. Keep a count of them.
- Pages that several programs share: whoever's mark is set counts. With more than one processor the
  other processors' copies must be forgotten too: 41 lists this function.
- `save` reads such a file with `Node::read`, page by page. A program may write meanwhile, so what is
  saved can be a mixture, as on Linux without `msync`. **After `msync` with flag 4 has answered 0, what
  was written before it is on the disk.**

### Advice and processors

- `fadvise64`: advice 0 to 5: 0. Other: 22. A pipe or socket: 29. Not open: 9. It is advice; Linux too
  may do nothing. No note in the log.
- `sched_setaffinity`: a list with processor 0 in it: 0. Without: 22. No such thread: 3. True while
  there is one processor; 41 takes it over.

## Stages

1. **Names.** The only one that loses a file, so the first.
2. **Folder times.**
3. **Read and made times.**
4. **Robust locks.**
5. **`fadvise64`, `sched_setaffinity`.** Every caller of `pretend` that is left has a comment with the
   spec that owns it.
6. **Sharing kept files, and `msync`.** Read 26 first: both change `mem.rs`.

## Done when

- The four rows of the table above answer as Linux does, or refuse, inside AXIOM.
- `target/axiom-missing.txt` after `cargo test` names no call as "told yes" that no spec owns.
- SQLite with `journal_mode=wal` works on a database in `/home`, and after a power cut every
  transaction it reported is there.

## Tests

- `file_calls_do_what_they_say`: `files` gets `names` and `more_times`. The two bad names give
  `not text: 84 84, files: 0`; on Linux that line differs, so the test names it as a known difference.
- `waiting_works_as_it_does_on_linux`: `waits` gets `the owner died`: a thread ends with the lock; a
  program that is killed ends with one in shared memory; both must print 130, on Linux too.
- `outside/`: an `.expect` file for `sqlite3` with a write-ahead log in `/home`. The one in `/tmp` stays.
- `a_second_disk_keeps_what_is_written`: bytes written through memory with `msync`, power off without
  warning, start again. And a folder whose time was 2020 still says 2020 after two starts.
- `attack`: 273 with a kernel address, a list that leads to itself, one that leads into the kernel, a
  distance that wraps round, a lock on the last bytes before unmapped memory, a lock with another
  thread's number (must stay as it is); 26 with a length that wraps; a path of 4096 bytes and one of a
  million; a shared kept file made shorter while it is written. **Take the check out and see each step
  fail.**

## Open questions

- Names as bytes, as Linux has them? Default: not here. 40 stores bytes on the disk, so it can be done
  later without a new format. Until then `unpack` (19) offers to give such files readable names.
- How many robust locks may one thread hold? Default: 2048. The kernel's own paper says a million;
  AXIOM can't be stopped while it walks, and no program that holds more is known.
- Does a program notice that reading times are lost at a restart? Default: no; mail programs that use
  them compare with the time of the last change, which is right after a start.

## Documents to write from

- `Documentation/locking/robust-futex-ABI.rst` at kernel.org (read on 2026-12-26). Its words, not Linux's
  code.
- Manual pages: `set_robust_list(2)`, `futex(2)`, `msync(2)`, `posix_fadvise(2)`, `sched_setaffinity(2)`,
  `path_resolution(7)`, `inode(7)`, `statx(2)`, `mount(8)` for "relatime".
- Intel's Software Developer's Manual, volume 3, on the "dirty" bit in paging structures.
