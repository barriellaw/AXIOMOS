# 108. The known differences from Linux, mended

**Status:** Not built.
**Needs first:** nothing.

## Why

`docs/STATUS.md` names more than a dozen calls that answer otherwise than Linux, each found by running or reading, most of them on 2026-12-30. No spec owns them: 100 finds differences and leaves mending to others, 75 has the calls that say yes and do nothing, 23 is built. So they stay, and each program that meets one is looked
into anew. Brave asks for `mincore` hundreds of times. `fexecve` fails for a program that was just written into memory, which is how some programs start their helpers. A daemon that watches whether its parent is gone never notices. And `fstat` hands out pieces of the kernel's addresses, which is a present to whoever attacks it.

## In scope

- The table below, row by row. Each row is a small piece of work with its own test.
- One program that asks all of it, here and in AXIOM, so that the two answers can be laid side by side.

## Out of scope

- Calls that say yes and do nothing (26, 73, 115, 203, 221, 273): 75, and 50 for users. Priorities and the scheduler's calls (140 to 148): 90. Setting the clock: 97. Rooms: 46 and 89. Files that are waited for: 98.
- Finding more: 100. What it finds that is as small as these may get a row here.
- The rest of a record that a program sends with 129 or 297 beyond its first 32 bytes. The C library puts nothing there, and no program that ran needs it.
- Being faster. Counting the kernel's time (row 13) must cost less than 5% of a cheap call, or it isn't built.

## Design

**One table, and Linux decides.** The column "Linux" is from its manual pages and kernel source. The builder runs the row on this computer first. If this computer says something else, this computer is right, and the row is changed with the kernel's version beside it.

**A row is mended where the fault is, not at the call.** Numbers opened with `O_PATH` are refused in the one function that finds an open file, not in thirty arms.

**Nothing here may open a way out of a room.** A program in a room must learn nothing about programs outside. Every row says what a room sees.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/sys.rs` | `file` and `named`; the arms in the table |
| `system/kernel/src/fs.rs` | Opening anew by number; `Pipe::number`; what `/proc` says; `What::Name` |
| `system/kernel/src/sock.rs` | `Sock::number`; `HIDDEN` with the kind |
| `system/kernel/src/task.rs` | The parent as it is told; `Proc::actions` that can be shared; the kernel's time |
| `system/kernel/src/exec.rs` | Starting an open file; the interpreter's path |
| `system/kernel/src/signal.rs` | Signals from 32 on wait one behind the other; times in the record of 17 |
| `system/userland/src/bin/differs.rs` | **new**, for tests. One name for each row; prints what came |
| `tests/axiom.rs` | Runs it here and there; steps in `attack` |

## Contracts

### The table

| # | What | Linux | AXIOM today | Change |
|---|---|---|---|---|
| 1 | Reading, writing, `ioctl`, `mmap`, `ftruncate`, `fchmod`, `flock` and so on with a number from `O_PATH` | 9 | carried out | `file` |
| 2 | `pread` and `pwrite` on a terminal | 29 | 11 or the text | arms 17, 18, 295, 296 |
| 3 | Opening a pipe or terminal by `/proc/self/fd/N` | a new open file, with the flags asked for now | the same one again | `open` |
| 4 | Opening a socket, an `eventfd`, `epoll`, `timerfd` or `signalfd` that way | 6 | the same one again | `open` |
| 5 | `st_ino` of pipes and sockets, and `pipe:[N]`, `socket:[N]` | a number that is counted | bits 4 to 35 of an address in the kernel | `meta_open`, `open` in `sock.rs` |
| 6 | A script whose first line has a path without `/` at its beginning | looked for from the current folder | doesn't start | `recognise`, `exec` |
| 7 | A script whose interpreter isn't there | 2 | 8 | `exec` |
| 8 | `execveat` with an empty path for a file that was deleted, renamed over, or comes from `memfd_create` | starts | 2 | arm 322, `exec` |
| 9 | Writing to `/proc/self/comm`, `/proc/N/comm`, `/proc/N/task/M/comm` | sets the name, own threads only | 13 | `open`, `What::Name` |
| 10 | `getppid` and `/proc` of a program whose parent has ended | 1 | 0 | `Task::parent` |
| 11 | `Tgid` and `NSpid` in `/proc/N/status` | there | only in `/proc/N/task/M/status` | `refresh_proc` |
| 12 | The record of signal 17: `si_utime`, `si_stime` | the child's times, in hundredths | 0 | `Told`, `ended` |
| 13 | `sys` in `time`, `getrusage`, `wait4`, `times`, `/proc/N/stat` | the kernel's part | always 0 | `Task::inside` |
| 14 | `clone` with `CLONE_SIGHAND` and `CLONE_VM` but no `CLONE_THREAD` | shares the handlers | own handlers | `Proc::actions` |
| 15 | Signals 32 to 64 | each one that is sent arrives, in order | one of each waits | `Waits` |
| 16 | `clock_gettime`, `clock_getres` with a clock that doesn't exist | 22 | the time since the start | `clock` |
| 17 | `timer_create` for a thread's own time (3) and for clock 11 | works | 95 | `make_timer` |
| 18 | Two sockets of different kinds with the same name without a file | allowed; connecting to one of another kind is 111 | 98; 91 | `HIDDEN`, `find` |
| 19 | `mincore` (27) | says which pages are there | 38 | a new arm |

### What needs more words

- **1.** `file(n)` answers 9 when the open file has `0o10000000` in its flags. `named(n)` is what `file` is today, and only these use it: `close`, `dup` and its kin, `fcntl` 0, 1, 2, 3 and 1030, `fchdir`, `fstat`, `fstatfs`, the folder of every call with one, an empty path with `0x1000`, a number that is sent through a socket,
  and `/proc/self/fd`. Forgetting one that is allowed is a wrong 9, which a program shows at once; the other way round would be a silent hole. `poll` answers `POLLNVAL` (`0x20`) for such a number.
- **3.** A pipe: a new `Open` with an end for the rights that are asked for, whichever end the number was. `Pipe::enter` counts it. It never waits for the other side: that is for pipes with a name only. Without memory (`reserve`) 12. A terminal: as if opened by its name, so `O_NOCTTY` counts, and it can become the program's own. The controlling end of a
  pseudo-terminal, a sound voice and a window number keep giving the same open file again: Linux would make something new there that nobody asked for. That is written down in `docs/STATUS.md`.
- **5.** The number comes from the counter that files have (`NEXT_INO` in `fs.rs`), taken when the pipe or socket is made. So it can't be a file's, which matters because all have device 1. Both ends of a pipe have the same. Everything else that `special` in `meta_open` numbers by its address (terminals, `eventfd`, `epoll`) gets one in the
  same way, kept in `Open`. **After this row no address of the kernel is in any answer:** the builder searches for `as_ptr` and `*const` in `sys.rs`, `fs.rs`, `sock.rs`, `wait.rs` and `task.rs` and says of each hit where it goes.
- **6 and 7.** `identify` gets the folder from which a path without `/` is looked up; the desktop, which has none, gives `/`. `About` gets `missing`, set together with the sentence `It needs …, which isn't on this AXIOM disk.` Then `exec` answers `(2, sentence)`. The sentence stays word for word, in the shell too: it asks with `EXPLAIN`, not by the number.
- **8.** `exec` takes either a path or an open file. For an open file the node is used as it is, and the program's name for scripts and in its list is `/dev/fd/N`. A script whose number is closed at `exec` (`O_CLOEXEC`) is 2, because its interpreter couldn't open it. `/proc/self/exe` shows the path the file had, with ` (deleted)` behind it when it has none now,
  and `/memfd:NAME (deleted)` for one from `memfd_create`. Every check that a path gets is made for the node as well: what kind it is, whether it may be started, `Elf::fits`. The name in `comm` is the last part of the path the file had. **Not confirmed:** older versions of Linux put `N` there.
- **9.** `What::Name(Weak<Task>)`, writing only. What is written becomes the name, 15 bytes at most, a line end included as on Linux; the answer is the whole length. A thread of another program: 22 at writing. One that has ended: 3. `O_TRUNC` does nothing. A room doesn't matter, because a program outside it has no folder there.
- **10.** Told as 1: a program in the outermost room whose `ppid` is 0, other than number 1 itself. Inside AXIOM it stays 0, because `finish` goes by that. In a room a parent outside is 0, as today and as on Linux. **Look at what follows from it:** programs send signals to the number that `getppid` gave them. Number 1 is the watcher over services when the desktop runs.
  A program's signal to number 1 of the outermost room counts only if it handles that signal, as Linux does for its number 1; 9 and 19 never do. The desktop and turning off send theirs as AXIOM and aren't affected. When number 1 is a script's shell (`--script`), the same holds.
- **12 and 13.** Counted in nanoseconds, told in hundredths of a second. `Task::inside` holds since when the thread has been in the kernel in this turn: set at the beginning of `syscall` and when a turn goes on inside one, added up when the call or the turn ends. Page faults count for the program. What `used()` says stays the sum of both, and clocks 2 and 3 don't change. In the record: 32 and 40; in that
  of a signal file: 56 and 64.
- **15.** From 32 on each place has a row of what waits, in the order in which it came; lower numbers are delivered first. A program has at most what `limit(11)` says, 1,024 at first and never more, over all its places. Beyond that 129, 297 and `tgkill` answer 11, and `kill` still sets the bit, without a record. Room is asked for before anything is changed. 9, a program's end and `Proc::forget` empty the rows. Timers
  don't use them: they say themselves that they rang (`rung`). Nothing here may use `task::cur()`, as everywhere below `send`.
- **16 and 17.** Known clocks: 0 to 9 and 11. Negative numbers are a program's (`clock_getcpuclockid`) or a thread's time: `!(id >> 3)` is its number, bit 2 says that it is a thread's, and the lowest two bits must be 2, or 0 and 1, which mean the same here. 0 is the caller. Somebody else's time only for a program or thread that the caller can see, otherwise 22, the same as for
  none. A timer on 3 or 11 works like those on 2 and 0. For 4, 5 and 6 the answer 95 is right: Linux says it too.
- **18.** The key becomes room, kind, name. A path with a file stays as it is: there Linux has 98 and 91 as well.
- **19.** The address must be a whole page, otherwise 22; a page that belongs to no region, 12; no room for the answer, 14. One byte for each page: 1 when the caller's own page table has the page now, otherwise 0. It never says whether *AXIOM* has the page of a file in memory: that would tell one program what another one has read. At most 1 GB is looked at in one call without a pause; more goes through 106's
  `pause` if it is there, or else `give_way`.

### `differs`

`differs ROW` does what the row says and prints one line: the row's number, and each answer as a number or a text, nothing that changes from run to run (no number of a program, no time, no address). `differs all` does all, each in a child of its own. It is a static Linux program, so the same file runs on this computer. The test compares line by line.

## Stages

Each row can be built and committed alone. In this order, because rows of a stage touch the same functions:

1. **`differs`, and open numbers:** 1 to 5. 5 first, for safety.
2. **Starting programs:** 6 to 8.
3. **Programs about each other:** 9 to 14. 13 last, after measuring.
4. **Signals and clocks:** 15 to 17.
5. **Names and memory:** 18 and 19.

With a row goes its line in `docs/STATUS.md`, and its line in `tests/answers/known.txt`, if 100 is built.

## Done when

- `differs all` prints the same here and in AXIOM, but for the exceptions that `docs/STATUS.md` names with a reason.
- Brave's start has no `mincore` in `target/axiom-missing.txt`, and `/proc/N/fd` of no program shows a number above a million on a fresh start.
- A cheap call (`getppid`) a million times takes at most 5% longer than before row 13.

## Tests

- `known_differences_are_gone`: the comparison. On a computer whose Linux is older than 6.6 the test says which rows it leaves out.
- `an_open_file_can_be_started`: a deleted one, one from `memfd_create`, a script by number with and without `O_CLOEXEC`.
- `every_signal_from_32_on_arrives`: 1,000 of three kinds with a number in each, in order; then 2,000 without anybody who takes them.
- `the_kernels_time_is_counted`: a program that only calls has more `sys` than `user`, one that only calculates the opposite; the sum is what clock 2 says.
- `attack`: every call with an `O_PATH` number; a pipe opened anew ten thousand times until numbers run out, and its counts afterwards; signals of 64 kinds to a program that ends; a file that is made shorter between `execveat` and the first page; a name written into a thread that has just ended; `mincore` over the whole address space and with an answer that lies in the pages asked about; signals 1 to 64 from a
  program to number 1, after which services still run.
- In `rooms holds`: rows 5, 9, 10, 16 and 18 from inside a room name nothing outside it.

## Open questions

- Should `/proc/self/fd/N` of the controlling end of a pseudo-terminal make a new pair, as on Linux? Default: no; nobody means that.
- Row 14 has no program that needs it. Default: built last in its stage, and dropped if `Proc::actions` as something shared makes `exec` or `fork` harder to read.
- May a program see its own `limit(11)` as more than 1,024? Default: no; it is told what holds.
- What about `/proc/N/stat`, whose user and kernel times are in fields 14 to 17? Default: row 13 fills them too, for whole programs and single threads.

## Documents to write from

- Linux manual pages: `open(2)` (`O_PATH`), `execveat(2)`, `proc(5)`, `signal(7)`, `sigqueue(3)`, `clock_getres(2)`, `clock_getcpuclockid(3)`, `timer_create(2)`, `unix(7)`, `mincore(2)`, `clone(2)`.
- `docs/STATUS.md`; [100, the same answers](100-same-answers.md); [75](75-calls-that-say-yes.md); [46](46-browser-and-office.md), "rooms", for `Task::shown` and `Task::meant`.
