# 108. The known differences from Linux, mended

**Status:** Not built.
**Needs first:** nothing.

## Why

`docs/STATUS.md` names more than a dozen calls that answer otherwise than Linux, each found by running or reading, most of them on 2026-12-30. Rows 20 and 21 came from `target/axiom-missing.txt`. No spec owns them: 100 finds differences and leaves mending to others, 75 has the calls that say yes and do nothing, 23 is built. So they stay, and each program that meets one is looked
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

**One table, and Linux decides.** The column "Linux" is from its manual pages and kernel source. The builder runs the row on this computer first. If this computer says something else, this computer is right, and the row is changed with the kernel's version beside it. In AXIOM every program is user 0, and on this computer the builder isn't: where Linux answers root otherwise (row 4; `timer_create` and `clock_nanosleep` on clocks 8 and 9, which are 1 for a person), the row says so, and `differs` leaves that question out.

**A row is mended where the fault is, not at the call.** Numbers opened with `O_PATH` are refused in the one function that finds an open file, not in thirty arms.

**Nothing here may open a way out of a room.** A program in a room must learn nothing about programs outside. A row that has to do with others says what a room sees; 2, 6, 7, 12 to 15 and 17 have nothing in them that isn't the program's own.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/sys.rs` | `file` and `any_file`; the arms in the table; room for signals; `limit` |
| `system/kernel/src/fs.rs` | Opening anew by number; `Pipe::number` and `pipe`; what `/proc` says; `What::Name` |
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
| 2 | `pread` and `pwrite` on what has no places: terminals, pipes, `eventfd`, `timerfd`, `signalfd`. A negative place | 29; 22 | what is there is read, and gone; 17 takes a negative place | arms 17 and 18 |
| 3 | Opening a pipe, a terminal or a device such as `/dev/null` by `/proc/self/fd/N` | a new open file, with the flags asked for now | the same one again | `open` |
| 4 | Opening a socket that way; an `eventfd`, `epoll`, `timerfd` or `signalfd` | 6; 13 for a person, **not confirmed** for root: build 6 | the same one again | `open` |
| 5 | `st_ino` of pipes and sockets, and `pipe:[N]`, `socket:[N]` | a number that is counted | bits 4 to 35 of an address in the kernel; for a pipe the link says only `pipe` | `meta_open`, `pipe` in `fs.rs`, `open` in `sock.rs` |
| 6 | A script whose first line has a path without `/` at its beginning | looked for from the current folder | doesn't start | `recognise`, `exec` |
| 7 | A script whose interpreter isn't there, a Linux program whose loader isn't | 2 | 8 | `recognise`, `exec` |
| 8 | `execveat` with an empty path for a file that was deleted, renamed over, or comes from `memfd_create` | starts | 2 | arm 322, `exec`; `refresh_proc`, `Kind::Leads`, `Pages`; `finish` |
| 9 | Writing to `/proc/self/comm`, `/proc/N/comm`, `/proc/N/task/M/comm` | sets the name, own threads only | 13 | `open`, `What::Name` |
| 10 | `getppid` and `/proc` of a program whose parent has ended | 1 | 0 | `Task::parent` |
| 11 | `Tgid` and `NSpid` in `/proc/N/status` | there | only in `/proc/N/task/M/status` | `refresh_proc` |
| 12 | The record of signal 17: `si_utime`, `si_stime` | the child's times, in hundredths | 0 | `Told`, `tell` |
| 13 | `sys` in `time`, `getrusage`, `wait4`, `times`, `/proc/N/stat` | the kernel's part | always 0 | `Task::inside` |
| 14 | `clone` with `CLONE_SIGHAND` and `CLONE_VM` but no `CLONE_THREAD` | shares the handlers | own handlers | `Proc::actions` |
| 15 | Signals 32 to 64 | each one that is sent arrives, in order | one of each waits | `Waits` |
| 16 | `clock_gettime`, `clock_getres`, `clock_nanosleep` with a clock that doesn't exist; clock 11 | 22; the time of day | the time since the start | `clock`, arms 228 to 230 |
| 17 | `timer_create` for a thread's own time (3 and -2) and for clock 11 | works | 95 | `make_timer` |
| 18 | Two sockets of different kinds with the same name without a file | allowed; connecting to one of another kind is 111 | 98; 91 | `HIDDEN`, `find` |
| 19 | `mincore` (27) | says which pages are there | 38 | a new arm |
| 20 | `mlock`, `munlock`, `mlockall`, `munlockall`, `mlock2` (149 to 152, 325) | the pages are there from then on | 38 | new arms |
| 21 | `mbind`, `set_mempolicy`, `get_mempolicy` (237 to 239) | 38 where Linux was built without NUMA | 38, and a line in the log as for a call that is missing | an arm that says no without the line |

### What needs more words

- **1.** `file(n)` answers 9 when the open file has `0o10000000` in its flags. `any_file(n)` is what `file` is today, and only these use it: `close`, `dup` and its kin, `fcntl` 0, 1, 2, 3 and 1030, `fchdir`, `fstat`, `fstatfs`, the folder of every call with one, an empty path with `0x1000`, `readlinkat` with an empty path, a number that is sent through a socket,
  and `/proc/self/fd`. Forgetting one that is allowed is a wrong 9, which a program shows at once; the other way round would be a silent hole. `poll` answers `POLLNVAL` (`0x20`) for such a number, and `select` says that it is ready (1), not 9. `futimens` (280 without a path) is 9, while an empty path with `0x1000` is allowed: `set_times` has both in one line today. `readlinkat` with an empty path is new: the text of the link for a link's number, 2 for any other file.
  **`open` itself, with `O_PATH`,** forgets all flags but `O_DIRECTORY`, `O_NOFOLLOW` and `O_CLOEXEC`, also in what `fcntl` 3 answers. So it makes nothing (2) and **empties nothing**: today `O_PATH` with `O_TRUNC` and `O_RDWR` empties the file. By a number (`/proc/self/fd/N`) it always works, for sockets too. **What it holds then is a kind of its own,** `What::Named`: it keeps the thing for `fstat` and for opening it by number, counts as no end of a pipe, and closes, hangs up and unlocks nothing when it goes. `Drop for Open` closes a socket and takes an end off a pipe: with `What::Sock` or `What::PipeR` in such an `Open`, letting go of it would cut somebody's connection. An `O_PATH` number of a pipe with a name or of a device, opened by its number, gives the real thing.
- **2.** For everything but files, folders and devices without an end, such as `/dev/null` and `/dev/zero`. `pread` also works on `What::Map` and `What::Name`, which are files of `/proc`; `pwrite` on a `What::Name` is 29. There is no arm 295 or 296 today, and none is added here (98 leaves them out too).
- **3.** A pipe: a new `Open` with an end for the rights that are asked for, whichever end the number was. `Pipe::enter` counts it. It never waits for the other side: that is for pipes with a name only. Without memory (`reserve`) 12. A terminal: a new `Open` of the same `Tty`, **never by its name:** a window's is called `/dev/tty`, which means the caller's own, and after `setsid` `echo x > /dev/stderr` would fail with 6 or reach another one. It becomes the program's own through `take_terminal`, unless `O_NOCTTY` was given or it is opened only for writing, as in `open_pty`. The controlling end of a
  pseudo-terminal, a sound voice and a window number keep giving the same open file again: Linux would make something new there that nobody asked for. That is written down in `docs/STATUS.md`.
- **5.** The number comes from the counter that files have (`NEXT_INO` in `fs.rs`), taken when the pipe or socket is made. So it can't be a file's, which matters because all have device 1. Both ends of a pipe have the same, and N in the link is the same as `st_ino`. Everything else that `special` in `meta_open` numbers by its address (terminals, `eventfd`, `epoll`) gets one in the
  same way, kept in `Open`. What was opened by a name has its node's number, or `fstat` and `stat` would disagree: pipes with a name, `/dev/null` and the other devices. **After this row no address of the kernel is in any answer:** the builder searches for `as_ptr` and `*const` in `sys.rs`, `fs.rs`, `sock.rs`, `wait.rs` and `task.rs` and says of each hit where it goes.
- **6 and 7.** `identify` gets the folder from which a path without `/` is looked up; the desktop, which has none, gives `/`, and `EXPLAIN` (`0xA005`) the caller's, or the shell would explain a script wrongly. `About` gets `missing`, set where `recognise` finds that the interpreter isn't there, and where it finds that the loader isn't. Then `exec` answers `(2, sentence)`. Both sentences stay word for word, in the shell too: it asks with `EXPLAIN`,
  not by the number. Only for what isn't there: an interpreter that is a folder is 13, and one below a file 20. A first line of only `#!` is 8, as on Linux.
- **8.** `exec` takes either a path or an open file. For an open file the node is used as it is, and what a script gets as its path, and value 31 (`AT_EXECFN`) of the list behind the variables, is `/dev/fd/N`. The first argument stays what the caller gave. What kind of program it is, `recognise` decides by the name that the file had, or a `.com` file wouldn't be known. A script, and a program for Windows or DOS or a package, is opened again by its translator through that name: with `O_CLOEXEC` it is 2.
  - **One from `memfd_create` without an `x` in its mode** is 13, by number and by `/proc/self/fd/N`: 46 promises that a file made with 8 is never a program, and only its missing path keeps that promise today. This isn't one of the two differences below.
  - **The name from `memfd_create`** is kept in the file itself, in `Pages` beside its seals, not in `Open`: who opens it again by number gets a new `Open`, and `Proc` keeps only the node. `mmap` asks for the path `memfd` today before it lets such a file be shared for writing, which browsers need; it asks `n.seals().is_some()` instead.
  - **`/proc/self/exe`:** `Proc` keeps the node, and the link becomes a `Kind::Leads`, so that opening it works without a path. It shows the path when that still leads to this node, otherwise the path with ` (deleted)`, and `/memfd:NAME (deleted)` for one from `memfd_create`. Linux knows a file's new name after it was renamed; AXIOM says ` (deleted)` there, which goes into `docs/STATUS.md`.
    - **Whether the path still leads there** is found by going down the tree from `root()` by its names, following no link and never entering `/proc`. The text is made in `refresh_proc`, which every path under `/proc` calls: with `walk` in it, a program that puts a link to `/proc/self/exe` in its own place would send the kernel round until its stack of 40 KB ends.
    - **Going through this link gives the program's own path** as the real one, not `/proc/N/exe`, or a program started by it would have that as its path, and `Proc::name` would be wrong. Only for `exe`: the links in `ns` need theirs for `of_a_room`.
    - **When it lets go:** `fork` copies the node. `finish` lets it go together with the program's memory, and from then on `exe` is 2, as on Linux: a thousand programs that ended and that nobody asked about would keep a thousand deleted files. `Leads` holds what it leads to for good today; for `exe` it must hold it weakly, because the folder in `/proc` stays until somebody looks again.
  - The name in `comm` is the last part of the path the file had, or `memfd:NAME`, as Linux 7.0 has it. For a script started by number it is the interpreter's, for one started by its path the script's.
  - **Two more differences stay,** for paths and numbers alike, and go into `docs/STATUS.md`: AXIOM doesn't ask whether a file may be started (Linux: 13 without an `x`), because Windows programs that were just copied have none and a double-click should start them; and it starts one that is still open for writing (Linux: 26).
- **9.** `What::Name(Weak<Task>)`, for writing or for both: the C library's `pthread_setname_np` opens it with `O_RDWR`. Reading gives the name as it is then. What is written becomes the name, 15 bytes at most, a line end included as on Linux; the answer is the whole length. A thread of another program: 22 at writing. One that has ended: 3. `O_TRUNC` does nothing. The first thread's name is also `Proc::comm`, as in `prctl`. A room doesn't matter, because a program outside it has no folder there.
- **10.** Told as 1: a program in the outermost room whose `ppid` is 0, also one that the desktop or the kernel started and that never had a parent (`Proc::starter` is 0 there): on Linux everything has one. Inside AXIOM it stays 0, because `finish` goes by that. In a room `getppid` for a parent outside is 0, as today and as on Linux.
  - **Nobody has the number 1.** The first program is number 2, there is no `/proc/1`, and the watcher over services has some number of its own, a new one after each restart. It stays so: whoever sends a signal to what `getppid` gave them gets 3, and nothing happens to the watcher. A daemon that asks `getppid() == 1` gets its answer. `docs/STATUS.md` says so.
  - `/proc/N/stat` and `status` show the outermost numbers to everybody (46), a room's first program also its parent's outside. With this row a parent that the reader can't see is 0 there.
- **12 and 13.** Counted in ticks of the processor's counter, told in hundredths of a second: `now_ns` divides 128 bits, and twice that for each call could cost more than the 5% allowed. `Task::inside` holds since when the thread has been in the kernel in this turn: set at the beginning of `syscall` and when a turn goes on inside one, added up when the call or the turn ends. Page faults count for the program. What `used()` says stays the sum of both, and clocks 2 and 3 don't change. In the record: 32 and 40; in that
  of a signal file: 56 and 64. Also when a child was stopped or goes on (5 and 6), so the change belongs into `tell` in `task.rs`.
  - `Proc::kids`, `whole` and `usage` keep one sum today and need two, or `wait4` and `times` say nothing about children.
- **14.** `exec` first takes a copy of the handlers for itself, before the point of no return and with its memory asked for: it sets them back to nothing, and the parent would lose its own.
- **15.** From 32 on each place has a row of what waits, in the order in which it came; lower numbers are delivered first, and what was sent to the thread before what was sent to its program. A program has at most what `limit(11)` says, 1,024 at first and never more, over all its places. `limit` stops counting 11 among those that aren't kept.
  - **Who says 11:** `send` and `signal_proc` answer nothing, so 129, 297, 200 and 234 ask for room before they call them, only for signals from 32 on: 11 when the row is full or `mem::tight` says so. A thousand programs with full rows would take more than 100 MB. `kill`, and the kernel itself (a parent's end, `mourners`), put a record into the row like the others. Only when it is full or memory is short do they set the bit alone: `kill` never fails. `take` gives code 0 and sender 0 for a bit without a record. What waited for a thread that ends is taken off the program's count.
  - 9, a program's end and `Proc::forget` empty the rows. Timers don't use them: they say themselves that they rang (`rung`). Nothing here may use `task::cur()`, as everywhere below `send`.
- **16 and 17.** Known clocks: 0 to 9 and 11. **8 and 11 are the time of day, like 0;** 8 gives the time since the start today. 11 is so on Linux as long as nobody set the difference. A clock's number is cut to an `i32` first: the arms pass 64 bits on. Negative numbers are a program's (`clock_getcpuclockid`) or a thread's time: `!(id >> 3)` is its number, bit 2 says that it is a thread's, and the lowest two bits must be 2, or 0 and 1, which mean the same here. 0 is the caller.
  - **`Task::used` adds the turn that is running only for the thread that has it,** as `Proc::used` does. Today it adds the caller's turn to whatever thread is asked about.
  - A program's time: any that the caller can see. A thread's: only one of its own program. All else is 22, the same as for none.
  - `clock_nanosleep` (230) uses `clock` too: 95 for 3 to 6, 22 for -2 and for what doesn't exist.
  - A timer on 11 works like one on 0. One on 3 or -2 needs more than `Ring::used`, which means the program: it keeps the thread it was made by, is looked at when that thread's turn ends, and never rings again once the thread has ended. `Ring::now` gets the program's time from every caller today; for these it needs the thread's. A timer on the number of another thread of one's own program works in the same way. One on another program's time is 95; Linux has it, so that goes into `docs/STATUS.md`. For 4, 5 and 6 the answer 95 is right: Linux says it too.
- **18.** The key becomes room, kind, name, in all three places in `sock.rs` where it is used: `find`, `bind`, and the search for a name when a program leaves it to the kernel. `Kind` needs an order for that. A path with a file stays as it is: there Linux has 98 and 91 as well.
- **19.** The address must be a whole page, otherwise 22; a length of 0 is 0; a page that belongs to no region, 12; then no room for the answer, 14. One byte for each page: 1 when the caller's own page table has the page now, otherwise 0. It never says whether *AXIOM* has the page of a file in memory: that would tell one program what another one has read. After each 1 GB that was looked at it lets others go on, with 106's `pause` if that is there. `give_way` is wrong here:
  it fails with 4 when a signal waits, and `mincore` has no such answer. Without 106 one call looks at 1 GB at most, and a longer one is 12, which goes into `docs/STATUS.md`. After each pause the answer's place is checked again (`still(.., true)`).
- **20.** Asked for by `ffplay` (`target/axiom-missing.txt`). AXIOM never takes a page away from a program, so "stays" is true already, and what is left is "is there": each page of the range is fetched as a first touch would (`Space::fault`), 12 for a hole or when memory is short, and then those that were fetched stay. The address goes down to a whole page. `mlock2` knows bit 1 (fetch nothing now); `mlockall` 1, 2 and 4, where 0, 4 alone and more are 22. 2 means also what comes later: it is refused with 12, because nobody would keep that promise. Limit 8 isn't asked before 50, since all are user 0. The two that take it back check the range and say 0.
  Pauses as in 19.
- **21.** The answer is right as it is: with one processor and one piece of memory there is nothing to choose. libnuma asks once and does without.

### `differs`

`differs ROW` does what the row says and prints one line: the row's number, and each answer as a number or a text, nothing that changes from run to run or with how a kernel was built (no number of a program, no time, no address, no `clock_getres` of 5 and 6). Of each clock it says whether it is within a day of clock 0: without that, a clock that tells the wrong kind of time would pass. As a clock that doesn't exist it asks for 10, 12 and 99: newer versions of Linux know some between 16 and 23. `differs all` does all, each in a child of its own. It is a static Linux program, so the same file runs on this computer. The test compares line by line.

## Stages

Each row can be built and committed alone. In this order, because rows of a stage touch the same functions:

1. **`differs`, and open numbers:** 1 to 5. 5 first, for safety.
2. **Starting programs:** 6 to 8.
3. **Programs about each other:** 9 to 14. 13 last, after measuring.
4. **Signals and clocks:** 15 to 17.
5. **Names and memory:** 18 to 21.

With a row goes its line in `docs/STATUS.md`, and its line in `tests/answers/known.txt`, if 100 is built.

## Done when

- `differs all` prints the same here and in AXIOM, but for the exceptions that `docs/STATUS.md` names with a reason.
- Brave's start has no `mincore` in `target/axiom-missing.txt`, and `/proc/N/fd` of no program shows a number above a million on a fresh start.
- A cheap call (`getppid`) a million times takes at most 5% longer than before row 13.

## Tests

- `known_differences_are_gone`: the comparison. On a computer whose Linux is older than 6.6 the test says which rows it leaves out.
- `an_open_file_can_be_started`: a deleted one, one from `memfd_create`, a script and a `.com` file by number with and without `O_CLOEXEC`; `/proc/self/exe` of each can be opened. One from `memfd_create` with 8 is 13 by both ways. One opened again by number still has its name. A `memfd` can still be shared for writing.
- `a_number_to_look_at_holds_nothing`: an `O_PATH` number of a socket and of each end of a pipe, closed while the real ones are in use: the connection goes on, the pipe neither hangs up nor stays open. After `setsid`, `echo x > /dev/stderr` still reaches the window.
- `looking_changes_nothing`: `O_PATH` with `O_TRUNC`, with `O_CREAT`; the file is as long as before, and none is made.
- `a_childs_exec_keeps_the_parents_handlers`: row 14.
- `every_signal_from_32_on_arrives`: 1,000 of three kinds with a number in each, in order; three by `kill`, each with its sender; then 2,000 without anybody who takes them.
- `the_kernels_time_is_counted`: a program that only calls has more `sys` than `user`, one that only calculates the opposite; the sum is what clock 2 says.
- `attack`: every call with an `O_PATH` number; a program that puts a link to `/proc/self/exe` in the place of its own file, and of a folder on the way to it, and then reads that link, opens it and starts it; 1,000 programs that ended, each started from a deleted file of its own, and the memory given back; a pipe opened anew ten thousand times until numbers run out, and its counts afterwards; signals of 64 kinds to a program that ends; a file that is made shorter between `execveat` and the first page; a name written into a thread that has just ended; `mincore` over the whole address space and with an answer that lies in the pages asked about; signals 1 to 64 to number 1, each answered with 3, and to the watcher's real number from a room, the same.
- In `rooms holds`: rows 5, 9, 10, 16 and 18 from inside a room name nothing outside it.

## Open questions

- Should `/proc/self/fd/N` of the controlling end of a pseudo-terminal make a new pair, as on Linux? Default: no; nobody means that.
- Row 14 has no program that needs it. Default: built last in its stage, and dropped if `Proc::actions` as something shared makes `exec` or `fork` harder to read.
- May a program see its own `limit(11)` as more than 1,024? Default: no; it is told what holds.
- What about `/proc/N/stat`, whose user and kernel times are in fields 14 to 17? Default: row 13 fills them too, for whole programs and single threads.

## Documents to write from

- Linux manual pages: `open(2)` (`O_PATH`), `execveat(2)`, `proc(5)`, `signal(7)`, `sigqueue(3)`, `clock_getres(2)`, `clock_getcpuclockid(3)`, `timer_create(2)`, `unix(7)`, `mincore(2)`, `clone(2)`.
- `docs/STATUS.md`; [100, the same answers](100-same-answers.md); [75](75-calls-that-say-yes.md); [46](46-browser-and-office.md), "rooms", for `Task::shown` and `Task::meant`.
