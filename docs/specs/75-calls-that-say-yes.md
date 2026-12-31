# 75. Calls that still say yes, and file times

**Status:** Stage 1 built 2026-12-28 (`08a09d1`, `b7b37ab`, `a7af7dc`, `ea88b39`, `3b8fb28`, `8e5718e`): names. Stages 2 to 6 aren't built. The table under "Why" says how it was before.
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
- `fadvise64` (221), `sched_setaffinity` (203), and `flock` (73) on what isn't a file.

## Out of scope

- Limits (160, 302): 24, built. Priorities (140, 141): 90. `prctl` (157): 46, stage 1. Owners (92 to 94, 260)
  and `getgroups` (115): 50. Choosing among several processors: 41.
- Two names for one file after a restart: 40.
- Futexes that lend priority (operations 6 and 7). They go on answering 38.

## Design

**Each call does it, or answers an error Linux has for it.** A third way, a yes with a note in the log,
stays only for calls another spec owns. `pretend` then has no caller without a spec's number beside
it.

**Names that aren't UTF-8 are kept, and programs get the exact bytes back.** Every name in the kernel is a `String`, and
`sys::text` puts one sign for "unknown" in place of each wrong byte, so two names become one. The kernel now keeps each wrong
byte as a sign of its own, from 128 that no letter uses, and turns them back into bytes wherever a name leaves it. So the maps of `fs`,
the save format and most of the desktop stay as they are. Refusing such names was the first plan, and the owner turned it down on 2026-12-28:
BusyBox's `unzip` stops at the first refusal and leaves out the rest, 0 files of 3 when it was tried. Names as `Vec<u8>` everywhere would be Linux's way and touches
every user of `fs`.

**The time a file was read is kept as Linux does by default ("relatime"):** only if it is older than
the last change, or than a day. Exact times would turn each read into a change to save.

**Writes through memory are found by the processor's own mark.** It sets bit 6 of a page entry when a
program writes there. Before `save` looks for changes, the kernel collects those marks. Making the
pages read-only and catching the first write was turned down: it costs a fault for each page after each
save.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/name.rs` | **new**. `kept`, `raw`, `len`, `shown`, `folds_long`. Imports nothing from the kernel; `tests/names.rs` tests it without QEMU |
| `system/kernel/src/sys.rs` | Arms 273, 274, 221, 203, 73, 26; `name`, beside `text`; `path_at`, `meta_at`, `set_times`, the text of links; `getdents`, `getcwd`, `readlink`, a link's length; `rename`, `unlink`; `mmap`; `put_stat` and arm 332 (`statx`) give three times; `robust_end` |
| `system/kernel/src/sock.rs` | `full_path` keeps names as `name` does. What `give` hands out are bytes already |
| `system/kernel/src/task.rs` | `Task::robust`; `finish` calls `sys::robust_end` **before** it lets go of the memory |
| `system/kernel/src/exec.rs` | The same before the new program's memory takes over, beside `t.clear_tid.set(0)`. A `#!` line and the name of an ELF interpreter are kept as `name` does; arguments made of paths are given as bytes |
| `system/kernel/src/fs.rs` | `Node::atime`, `Node::born`; `insert` and `take` set the folder's own time; `create` and `resolve` answer 36; what `/proc` says about paths is bytes; `Drop` for `Open` lets go of a pipe's lock |
| `system/kernel/src/mem.rs` | `Space::collect`, for a range of one program; `written`, for all programs; a helper that sets the mark on one page, for `sys::poke`, since `mem::entry` is private |
| `system/kernel/src/save/mod.rs` | `tick` and `save` call `mem::written`; `init` sets the times last |
| `system/userland/src/bin/winrun/base.rs`, `system/userland/src/bin/winrun/kernel.rs`, `system/userland/src/bin/winrun/crt.rs` | File names go through a `wstr` and an `astr` that refuse what isn't text, also where a path is handed back |
| `system/userland/src/bin/winrun/main.rs`, `system/userland/src/bin/dosrun/main.rs`, `system/userland/src/bin/shell.rs` | Arguments that aren't text no longer end them with a crash |
| `system/userland/src/bin/unpack/boxes.rs` | `clean` refuses a part over 255 bytes |
| `system/userland/src/bin/files.rs`, `system/userland/src/bin/waits.rs` | New parts, run on Linux too, so that both answers are compared |
| `tests/axiom.rs` | `file_calls_do_what_they_say`, `waiting_works_as_it_does_on_linux`, `what_a_program_misses_is_written_down`, `attack` |
| `docs/ARCHITECTURE.md`, `docs/STATUS.md` | The sentence that only files which aren't kept can be shared; the gaps that are gone |

## Contracts

### Robust locks

- `set_robust_list(head, length)` (273): `length` must be 24, else 22. The address is kept in
  `Task::robust` and not looked at before the thread ends. A new thread or process starts with none.
- `get_robust_list(pid, head, length)` (274), before any was set: head 0, length 24. For 0 or a thread of the same program, writes both
  words. Another program's: 1. No such thread: 3.
- The head is three words: the first entry; a signed distance from an entry to its lock; an entry being
  added or taken out just now, or 0. An entry's first word leads to the next; the last leads back to
  the head. The lowest bit of a pointer marks the kind of futex this spec leaves out: skip that entry's
  lock, and take the bit off before going on.
- **When a thread ends**, for each entry and then for the third word: read the lock (a `u32`). If its
  low 30 bits are this thread's number, write `lock & 0x8000_0000 | 0x4000_0000`, and if bit 31 was set,
  `futex_wake(lock, 1)`. Else leave it, with one exception: the **third** word's lock is 0. Then the thread was
  stopped between letting go and waking, so `futex_wake(lock, 1)`. Linux does so too (tried on 2026-12-26); its paper doesn't say it.
- **This list is the program's own and may be a lie.** Read and write with `mem::get` and `mem::put`
  only. Stop at the first error, at an address that isn't a multiple of 4 for a lock or 8 for an
  entry, and after 2048 entries (Linux's `ROBUST_LIST_LIMIT`). No message.
- Every way a thread ends goes through `task::finish`: its own exit, `exit_group`, a signal, a fault.
- `finish` runs with the dying program's memory still in place. After
  `arch::load_cr3(mem::kernel_cr3())` it is too late.

### Names

- **A wrong byte `b` (always 0x80 to 0xFF) is kept as the sign U+10FE00 + `b`:** U+10FE80 to U+10FEFF, which are nobody's letters.
  **If a name has one of these signs itself, its four bytes are kept one by one like wrong ones.** Without that, a name with the sign and one with the
  byte would be the same file. `raw(kept(x)) == x` for all bytes `x`.
- **A path is read by `sys::path`, not by `text`.** `text` also reads window titles, messages and arguments, and goes on as it is. `path` is used
  for every path and for the text of a link: in `at`, `meta_at`, `set_times`, arms 88 and 266, and by `kept` for sockets, `#!` lines and
  ELF interpreters. It reads at most 4096 bytes itself, and not through `mem::cstr`, which would hold a megabyte: no end among them is 36. Memory that ends before that is 14.
- **Every way out gives bytes:** `getdents64` (its record's length too), `getcwd`, `readlink`, a link's size, the arguments and `AT_EXECFN` that
  `exec` makes from paths, the links in `/proc`, and `cmdline` there. The desktop and AXIOM's messages show U+FFFD for each such sign.
- **Lengths count bytes as the program gave them,** never the kernel's signs, which are four bytes each.
- A part longer than 255 bytes: 36, unless that very name is there. In `resolve`, exactly where it answers 2 today, so that `missing/<long>` is 2 and `file/<long>` 20 as on Linux;
  in `create`, in `unlink`, and in `rename` for the new name, **after** both folders and the old file were found.
- A long part that `..` folds away, in a program's own path or in a link's text: 36, since nobody sees it afterwards. The parts of the current folder don't count. Linux
  answers 2 for `missing/<long>/../../f`; that difference is accepted.
- On a save disk the kernel's own form is written, so `save/format.rs` doesn't change, and an older AXIOM reads it and shows strange signs. A record's path is brought into the one right form with `kept(raw(x))` when it is put back.
  A path over 4096 bytes in that form isn't saved, as today, and the desktop says so.
- A name that an older AXIOM made one out of two stays what it became, with U+FFFD in it. Its program no longer finds it under the old bytes; `ls` shows it. `docs/STATUS.md` says so.
- A name that is too long, from an older AXIOM, is put back and can be opened, renamed and deleted.
- `winrun` turns 36 into 206. Windows names are pairs of bytes, and half a letter among them can't be written as bytes that Linux programs would know;
  `wstr` puts one sign for all of them, so two names become one there too. `astr` does the same for the calls that end in `A` and for the C functions. For file names all
  refuse, libraries and programs to start included: 123 (`GetLastError`), and C functions `EILSEQ` (42 there). **The A forms check before they widen, and what hands a path back refuses too:** `GetFullPathName`,
  `GetLongPathName`, `GetShortPathName`, `GetTempFileName`, `SearchPath`, `PathCombineW`, `_wsplitpath`, `_splitpath`, `_makepath`, `_fullpath`. Rust's own library sends every name through `GetFullPathNameW` before it opens it, so
  without these the check in `CreateFileW` sees nothing. The C functions that always answer 2 or 17 take the number from what failed.
- A name on AXIOM's disk that isn't text is shown to Windows programs with U+FFFD, and they can't open it: not found, never another file. If another file really has that name, only that one is listed (`userland::listed`). DOS programs aren't shown it.
- Windows and DOS programs know names as text only. Bytes that are none in their own path, in a word after it or in the folder they start in would make two files look the same to them, so they
  aren't started, and the message says which part (`userland::words`). Nor can they go into such a folder through a link (`userland::enter`), nor start a program with half a letter anywhere on its command line:
  a word there can be a file's name. A variable that is no text doesn't stop them, because bash keeps the last folder in one; it reaches them with U+FFFD in it,
  never as empty, and in PATH only that entry is left out.
- AXIOM's own shell keeps names and the values of variables the kernel's way (it includes `name.rs`), so that `rm a*` deletes what `*` found, and a script or a word after `-c` may hold any bytes. A file with a zero byte in it is no script and isn't run: before, a file that wasn't UTF-8 was refused, which kept programs out by chance.
- For a person: 36 is `That name is too long. AXIOM keeps names of up to 255 bytes, about 255 plain letters.` in `explain`, in `trouble` and in the shell. Notes passes it on
  when a file can't be saved, and doesn't say that the folder is gone.

### Times

| Time | Set to now when |
|---|---|
| Folder, changed (`mtime`, `ctime`) | A name is added, taken away or renamed in it; for a move, both folders. Not when nothing was there to take |
| File, read (`atime`) | `read` and its kin, also at the end when they give nothing (tried on Linux on 2026-12-26), or `execve` starts it, **and** it is not newer than `mtime` or `ctime`, or is older than 24 hours. Not with `O_NOATIME` (`0o1000000`) |
| Folder, read | `getdents64`, by the same rule |
| Made (`born`) | `Node::new`, **once `save::init` has ended**. Before that it is 0, "unknown": what comes from the start-up disk or the save disk wasn't made at the start. Never changed by a program |

- `utimensat` (280) and the older forms set `atime` as well as `mtime`. Today they check it and drop it.
- `statx`: bit `0x800` ("made") is in the answer's mask only while it is known. For a file put back from
  the save disk it isn't, until 40, and the field is 0.
- `atime` raises no version and no count: reading alone saves nothing. After a restart it is the
  time of the last change, as now. **`save/format.rs` doesn't change.**
- A folder's new time is part of `save::State`, so a new file in a folder writes the folder's entry
  again. That is one entry of 512 bytes. `put_back` must not set times at once, or the next file put
  back would make its folder new: `init` keeps a list of **folders** and their times, and sets them after `replay` and
  before `last` is worked out. The list holds them by `Weak`: with `Rc` it would keep everything in folders that were
  replaced, and the start could run out of memory. A file's time is set at once. The outermost folder, `/`, isn't saved, so its time is that of the start.

### Memory and the disk

- `msync(address, length, flags)` (26): address not on a page, bits other than 1, 2 and 4, or 1 with 4: 22.
  Tried on Linux on 2026-12-26: 0, 3 and 6 are fine. A length that wraps: 12. Length 0: 0. Flag 4: write out what
  is mapped in the range, then 12 if some of it wasn't. Else 0.
- With flag 4, for a shared part of a file: `mem::written()`, then `save::now()`, and its answer. **After 0, what was
  written before is on the disk,** if the file is one that is kept and there is a save disk. Without one, or for
  a file in `/tmp`, 0 means what it means there for `fsync`: nothing is kept, and `/proc/mounts` says so.
- `mmap`, shared, for a file opened for reading and writing: works everywhere. **Three places in that arm change
  together:** the line that answers 19 goes; `!(n.on_disk() && (ro || kept))` becomes `!(n.on_disk() && ro)`; and
  `ro: ro || kept` becomes `ro`. With only the first changed, a file of the start-up disk would be mapped as a
  private copy and every write lost without a word. Error 13 stays for a file not opened for writing.
- **Two functions collect the marks, because one would stop the kernel.**
  - `Space::collect(start, end)`: for this program's writable `Back::Shared` ranges, clears bit 6 where it is set,
    calls `arch::invlpg`, and once for each file sets `mtime` and `ctime` and raises its version and
    `fs::changes()`. It touches only this `Space` and cells of the nodes, so it can run while the `Space` is
    borrowed. It skips nodes without a name (`links` 0): shared memory without a file is a node too, and each write
    to it would otherwise make `save` walk the whole tree. Called inside whatever drops or changes pages: unmapping, also by `mmap` at a fixed place,
    `mremap`, `discard`, `protect`, and `Drop` for `Space` (which covers `exec` and the end of a program).
  - `mem::written()`: `collect` for all of every program. It borrows each `Space`, so **nobody may call it while
    holding one.** Only `save::tick`, `Save::save`, `msync` and `fsync` do.
- `poke` writes by another address, so the processor sets no mark: `poke` sets bit 6 itself.
- **How often:** `save::tick` calls `written` once a second, before it compares counts; `Save::save` always does.
  Skip programs without a writable shared range of a file: ask each `Space` for that when its regions change, not by a
  counter for all, which `fork`, splitting and dropping would put wrong.
- It goes by the file and not by its path: a file mapped in `/tmp` and moved to `/home` afterwards is saved too,
  which closes the gap in `docs/STATUS.md`.
- With more than one processor the other processors' copies must be forgotten too, and a program can write while
  the file is saved: 41 lists both. Today neither can happen.

### Advice and processors

- `fadvise64`: not open: 9. A pipe: 29. Advice above 5, or a negative length: 22. Else 0, for a socket too. It is advice; Linux too
  may do nothing. No note in the log.
- `sched_setaffinity`: a list with processor 0 in it: 0. Without: 22. An address that isn't
  the program's: 14, asked first; no such thread: 3, asked next. True while
  there is one processor; 41 takes it over.
- `flock` on a pipe, socket or device is a real lock on Linux (tried on 2026-12-26: 0), so it is one here: a
  table in `sys.rs` from the thing's own address to a set of locks from `lock.rs`. `Drop` for `Open`
  in `fs.rs`, where locks on files go too, lets go of it. Not `sys::shut`: that sees a number closed, but a program's
  end, a `fork` and a socket's queue keep or drop files without it. A device has no address of its own; its key
  is its kind (`Dev`).

## Stages

1. **Names.** The only one that loses a file, so the first.
2. **Folder times.**
3. **Read and made times.**
4. **Robust locks.**
5. **`fadvise64`, `sched_setaffinity`, `flock`.** Every caller of `pretend` that is left has a comment with the
   spec that owns it.
6. **Sharing kept files, and `msync`.** Read 26 first: both change `mem.rs`.

## Done when

- The four rows of the table above answer as Linux does inside AXIOM.
- `target/axiom-missing.txt` after `cargo test` names no call as "told yes" that no spec owns.
- SQLite with `journal_mode=wal` works on a database in `/home`, and after a power cut every
  transaction it reported is there.

## Tests

- `tests/names.rs`, new, without QEMU: `raw(kept(x)) == x` for every byte, every pair, the 128 signs themselves, cut-off letters and 100,000 random names; no two of them share a kept form; `folds_long`.
- `file_calls_do_what_they_say`: `files` gets `odd_names` and, with stage 2, `more_times`. Same lines on Linux: two names that differ in one wrong byte are two files with their own contents, listed byte for
  byte; the byte 0x80 and its sign are two files; one wrong byte through each way in (`open`, `stat`, `access`, `utimensat`, a link's text and its name, `rename` both ways, `link`, `mkdir`, `unlink`, `rmdir`, `chdir`, `getcwd`, `readlink`, `execve`,
  `truncate`, `statfs`, `mknod`, `bind`, `connect`); 255 wrong bytes work and 256 are 36, the same with letters of two bytes; `<long>/../f`; the order of errors in `rename`; 4095 and 4096 bytes of `./`. It deletes its files before anything lists the folder.
- `old_zip_comes_out_whole`, new: BusyBox's `unzip` in AXIOM brings out 3 files of 3.
- `odd_names_survive_a_restart`, new: with a save disk; and one record with a name of 300 bytes, written with `save::Writer`, is opened, renamed and deleted.
- `windows_names_that_are_not_text_are_refused`, new: `GetFullPathNameW` and then `CreateFileW` with two halves of letters: 123, and no file.
- `programs_with_odd_names_start`, new: a Linux program, a script and the shell, with such a name and such a word after it. A Windows and a DOS program are refused.
- `the_shell_runs_no_programs_as_scripts`, new.
- `the_shell_keeps_odd_values`, new: `rm -r $PLACE/old` with a value that is no text deletes that folder, not `/old`.
- `a_harmful_package_does_nothing` gets a part of 256 bytes.
- `waiting_works_as_it_does_on_linux`: `waits` gets `the owner died`: a thread ends with the lock; a
  program that is killed ends with one in shared memory; both must print 130, on Linux too.
- `outside/linux/sqlite.expect`, new: a write-ahead log in `/home`, and one in `/tmp`.
- `sqlite_survives_power_off`, new: a save disk, `synchronous=FULL`, the plug pulled after the last answer.
- `shared_files_survive_power_off`: bytes written through memory with `msync`, power off without
  warning, start again. And a folder whose time was 2020 still says 2020 after two starts.
- `what_a_program_misses_is_written_down` counts on 221 being a false yes. Give it another call that is one.
- `attack` says today that a kept file can't be shared for writing (`/home/attack-shared`). Stage 6 turns that
  step round: it can, and what was written is there afterwards.
- `attack`: 273 with a kernel address, a list that leads to itself, one that leads into the kernel, a
  distance that wraps round, a lock on the last bytes before unmapped memory, a lock with another
  thread's number (must stay as it is); 26 with a length that wraps; a path of 4096 bytes made of `./` and one of 3 MB, where stopping late takes the kernel's memory; a shared kept file made shorter while it is written. **Take the check out and see each step
  fail.**

## Open questions

- Does a program exist that counts on `flock` between the two ends of a pipe? None is known. Default: it works
  all the same, because Linux does it.
- Does a program notice that reading times are lost at a restart? Default: no; mail programs that use
  them compare with the time of the last change, which is right after a start.

## Documents to write from

- `Documentation/locking/robust-futex-ABI.rst` at kernel.org (read on 2026-12-26). Its words, not Linux's
  code.
- Manual pages: `set_robust_list(2)`, `futex(2)`, `msync(2)`, `posix_fadvise(2)`, `sched_setaffinity(2)`,
  `path_resolution(7)`, `inode(7)`, `statx(2)`, `mount(8)` for "relatime".
- Intel's Software Developer's Manual, volume 3, on the "dirty" bit in paging structures.
