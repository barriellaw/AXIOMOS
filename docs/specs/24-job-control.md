# 24. Stopping and continuing programs, and what they used

**Status:** Stage 1 built 2026-12-28 (`f72fae8`): stopping and going on, what a child used, and jobs in AXIOM's shell. Stage 2 built the same day (`51700eb`): Control+Z, the group in front, and
`setpgid`. What a review found: `a7878b3`. Stage 3 built 2026-12-28 (`cec3e06`, `5b2cf69`, `dd28698`, `078cc6e`): limits. Stage 4 not started.
**Needs first:** nothing.
**Needed by:** 47, 63.

## Why

- **Nothing can be stopped.** Run on 2026-12-26: a child sent signal 19 kept running, and
  `waitpid` with "tell me about stopped ones" answered 0. A child that sent itself signal 20
  printed its next line. `sys::leave` skips 19 on purpose, and `Task::deliverable` throws 20,
  21 and 22 away.
- **Control+Z does nothing.** `Tty::new` stores 26 in `cc[10]`, but `Tty::input` compares
  keys only with `cc[0]` and `cc[1]`.
- **A program can't learn what its child used.** `wait4` ignores its last argument: the
  buffer still held the filler the test put there. BusyBox `time` prints nonsense
  (`docs/STATUS.md`). `waitid` (247) is unknown.
- **Limits are accepted and ignored.** `setrlimit` said yes to at most 16 open files; the
  program then opened 100 more.
- **No POSIX timers.** 222 to 226 are missing, so GNU `timeout` falls back to an alarm
  (`tests/outside/linux/timeout.expect`).
- A signal handler can't tell who sent the signal: `deliver` fills in only the number.

## In scope

- Stop and continue, from another program and from the keyboard.
- `wait4` and `waitid` reports of stopped and continued children, and time used.
- The limits on open files, processes, file size and stack.
- POSIX timers. Who sent a signal.
- In `/axiom/shell`: a group for each line that is typed, `jobs`, `fg` and `bg`. Without them a program that stops would freeze it, and one
  stopped by mistake would be lost.

## Out of scope

- `ptrace`-style stops.
- Priorities (140, 141) and choosing a processor. `run_all` treats all threads alike.
- Real-time signals that queue. Several of one number still arrive as one.
- Groups that nobody can leave, which 63 would need to find everything a service started. No spec has them yet.
- The rest of the shell. Spec 25.

## Design

**A stopped process is skipped by the scheduler.** `Proc::stopped` holds the signal that
stopped it, and `run_all` passes over its threads. Parking each thread inside `sys::leave`
was turned down: threads waiting in system calls would need waking first, only to park again.

**Stopping happens when the signal is acted on, continuing when it is sent.** A stopped
program can't act on anything, so whoever sends 18 or 9 must clear `stopped`.

**A stop doesn't end a call that waits.** `task::rest` acts on it in the middle: it stops, gives its turns away, and
then goes on waiting with its old deadline. So `sleep 100`, Control+Z and `fg` still sleeps 100 seconds. That is done only when no other signal
is to be acted on; otherwise the call answers 4 as before and `sys::leave` acts on all of them. Asked of Linux 7.0 on 2026-12-28: `nanosleep`,
`poll`, futexes, `pause` and reads go on; 232 and 281 answer 4 after a stop, so they do here. Raw `ppoll` and `select` go on there with the
time that was left; here they keep their deadline.

**One function sends every signal:** for 62, 200, 234 and the kernel. It clears `stopped` for 9 and 18 and takes opposite signals away from the
program and from each of its threads. It tells the parent of a continue, so it looks into `PROCS`: callers collect the programs first and walk
`PROCS` no more while sending. It may run without a current program (keys arrive in `dev::poll`).

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/task.rs` | `Proc::{stopped, report, most, kids, execed}`, `Task::{cpu_ns, stops}`; `run_all`, `rest`, `signal_proc`, `signal_group`, `deliverable`, `finish`, `reap`, `alarms`; then `limits`, `first`, `threads_most`; later `timers`, `sent` |
| `system/kernel/src/sys.rs` | `leave`, `wait4`, the `vfork` loop, `ioctl`; arms 98, 100, 109, 200, 234, 247; then 97, 160, 302, `room_for`, `add_fd`, `clone`, `open`, `mmap`, `mremap`, 12, 76, 77, 285; later `deliver`, 222 to 226 |
| `system/kernel/src/fs.rs` | `Open::read` and `write` on a console ask who is in front; `refresh_proc` shows `T` and `R`; later the file size limit |
| `system/kernel/src/exec.rs`, `system/kernel/src/sock.rs` | The memory limit before the point of no return; `accept` |
| `system/kernel/src/tty.rs` | `Tty::input` handles `cc[10]` |
| `system/kernel/src/main.rs` | 18 after 15 for services; which program is the watcher |
| `system/kernel/src/desktop.rs` | Monitor shows "stopped" beside the name |
| `system/userland/src/bin/shell.rs` | Groups, `jobs`, `fg`, `bg` |
| `system/userland/src/bin/services/main.rs` | 18 after 15 |
| `system/userland/src/bin/winrun/kernel.rs`, `system/userland/src/bin/winrun/crt.rs` | Control+Z while a line is read; new groups |
| `system/userland/src/bin/jobs.rs`, `system/userland/src/bin/limits.rs` | **new**. Print facts, for the comparison with Linux |

## Contracts

### Signals

| Signal | Default action |
|---|---|
| 19 | Stops. Can't be caught, blocked or ignored, and isn't given to `signalfd`; the same goes for 9 |
| 20, 21, 22 | Stop, if not caught or ignored. Forgotten in `deliverable`, and interrupt nothing, when the group is orphaned: no living member has a living parent in another group of the same session |
| 18 | Continues, even when blocked or ignored; then the handler runs, if there is one |

Sending 18 removes waiting 19 to 22; sending any of those removes a waiting 18. Signal 9
continues a stopped process so that it can end. Any other signal to a stopped process waits until 18.
The parent gets 17 on a stop and on a continue, unless its action for 17 has flag 1. `Proc::ended`, which `signalfd` reads, is filled then
too, if no 17 waits already: 5 and the signal for a stop, 6 and 18 for a continue.

**When a program ends,** look at its own group and at each group its children are in. If one was not orphaned before, is now, and has a
stopped member, all of it gets 1, then 18. Otherwise what was stopped would stay for ever.

**`vfork`:** 19 doesn't stop the parent while it waits for the child. 9 ends it at once, also while the child is stopped.

**The watcher over services** isn't stopped by 19 to 22: nobody would continue it. When it sends 15 to end a service, 18
follows: a stopped one would hear nothing.

### `wait4` (61)

- Option 2 also reports stopped children: status `signal << 8 | 0x7F`. Option 8 also reports
  continued ones: `0xFFFF`. `Proc::report` holds the last change only, and each is reported once; ending clears it. 18 to a program that
  isn't stopped reports nothing. Flag 1 and an ignored 17 silence the signal, never what `wait4` says. Option bits outside
  `0xE000_000B`: error 22.
- The last argument gets `rusage`, 144 bytes: two `{ seconds, microseconds }`, then 14 words,
  of which the first is the largest memory use in KB. The rest are 0. Time in the kernel isn't
  measured apart, so all of it counts as the program's own and the second time is 0. It is filled for a stopped child too, and left alone when the answer is 0.
- A bad address answers 14, and the child is used up all the same.
- 98: 0 is the caller, -1 the children that were waited for, 1 the thread. Other: 22.
- `times` (100) fills the first and the third word: the program and its children.
- Time includes the turn that is running. Children count when they are waited for, with their own children's time; never when 17 is ignored.
  The largest memory use outlives the memory. It is looked at when memory is given back and when the program ends or starts another in its place.

### `waitid` (247)

`(kind, id, info address, options, rusage address)`. Kinds: 0 all, 1 one process, 2 a group (0: the caller's).
At least one of 4 (ended), 2 (stopped), 8 (continued), else 22. `0x01000000` leaves the child
to be waited for again; 1 doesn't wait and then answers 0. Unknown kinds and options, one process with an id of 0 or below, and a group below 0: 22.
`info` may be 0. Otherwise six words of 4 bytes are written, all 0 if there is nothing to tell or on an error: signal 17 at 0, 0 at 4, code at 8
(1 ended, 2 killed, 5 stopped, 6 continued), child at 16, user 0 at 20, exit code or signal at 24. The other bytes stay as they were.

### `setpgid` (109)

Error 3 unless it is the caller or its child; 13 for a child after `exec`; 1 for the leader of a session, a child in another session, or a
group that nobody in the caller's session is in (except a program's own number); 22 below 0. Without this one program could make another's group orphaned, or stopped.

### From the keyboard

- `cc[10]` with `ISIG` on sends 20 to the front group, prints `^Z` without a new line if `ECHO` is on, and forgets what was typed as Control+C does.
- What follows applies only to the caller's own terminal, while a group is in front (not 0) that isn't the caller's.
- **Reading** sends the caller's group 21 and starts the call again. If 21 is ignored or blocked, or the group is orphaned: error 5. A read asks when
  it begins, and again when it goes on after a stop. A change of the front group alone doesn't disturb one that waits.
- **Changing** the terminal, from either end, sends the caller's group 22 and starts the call again:

| Call | 22 not caught | ignored or blocked | with a handler | orphaned |
|---|---|---|---|---|
| `0x5402` to `0x5404`, `0x5409` to `0x540B` | stops | goes ahead | 4 | 5 |
| `0x5410` | stops | goes ahead | 4 | 25 |
| writing, if `flags[3]` has `0x100` | stops | goes ahead | 4 | 5 |
| asking, `0x5414`, writing otherwise | works | works | works | works |

- When the front group's last process ends, the group stays as it is; the shell sets it.
- While a Windows program reads a line from the console, `winrun` makes Control+Z the end of the input (`cc[4]` 26, `cc[10]` 0). `dosrun` takes every key itself, so there it reaches the
  program. A Windows program started as a new group stays in the old one if it can read from the console: in Windows it may, here it would be stopped.

### In AXIOM's own shell

Only for lines typed at a terminal. Scripts, `-c` and lines from a pipe work as before, in the shell's own group.

Each line's programs get a group of their own, set by the shell and by the child before it starts the program, and are put in front. The shell waits
with option 2 and takes the front back. It ignores 20 and 22; what it starts gets the default back. 21 stays as it is, so that a shell started with `&` waits
until it is brought in front. A program that ended by a signal or
stopped may have left the terminal in a strange state, so the shell puts back the modes it had.

A line with `&` says `[1] running  NAME`, and one that stopped behind is named before the next line is typed. `NAME` is what was typed, without
`<` and `>`.

`jobs` lists what is stopped or behind. `fg` and `bg` take a number or, without one, the last. Words:

```
NAME is stopped.
Type fg to go on with it, or bg to let it go on in the background.
[1] stopped  NAME
[1] running  NAME
There is nothing to go on with.
There is no job 7. Type jobs for a list.
```

`exit` with something stopped says `NAME is stopped and would be closed. Type exit again to close it.` once.

### Limits

97, 160 and 302. Asked of Linux 7.0 on 2026-12-28, but for limit 6 and what is marked with a star.

| Number | Limit | Start value | Enforced in | When reached |
|---|---|---|---|---|
| 1 | File size | none | `Open::write`, 76, 77, 285 when it makes a file longer | signal 25, error 27 |
| 2 | Memory that can be written | none | `mmap`, `mprotect`, `mremap`, `brk`, `exec` | error 12 |
| 3 | Stack | 8 MB | reported only | |
| 4 | What a crash leaves | 0 | AXIOM leaves nothing | |
| 6 | Threads and programs | one for each MB of memory, 256 to 4096* | `clone` | error 11 |
| 7 | Open files | 1024, at most 4096 (89 raises the most) | whatever makes a number, 33, 292, 72, `poll` | error 24 |
| 9 | Memory | none | `mmap`, `mremap`, `brk`, `exec` | error 12 |

Others, 0 to 15, are stored and given back. Threads of a program share them, children inherit them and `exec` keeps them.

**Setting.** In this order: a bad address for the new value is 14; with 302, no such program is 3; a number above 15 is 22; a lower limit above the upper one is 22; raising the
upper one is 1, for everybody*: Linux lets user 0, and here everybody is that, so a service could undo what 63 set. A bad address for the old value is 14, after the new one was set. 302 changes any
program but the watcher (1)*: whoever may end a program may also limit it. Everybody may read.

**Threads and programs.** All threads in AXIOM are counted, and programs that ended and weren't waited for, against the limit of the one that calls. 4096 for everybody would be no protection: a small program takes about 0.5 MB, and memory would be
gone first. When all of it is used, 64 more are there for whoever has to put things right*: the watcher, and programs that the kernel started itself, such as the shell of a new terminal, up to 8 children each, also counting those that ended and that nobody asked about: otherwise one program that never asks uses up all 64. The mark comes
from `task::spawn`, isn't inherited, and has nothing to do with the parent: orphans have parent 0 too.

**`clone` asks for everything before it makes anything:** first the count (11), then `mem::tight` (12) for all it copies: the stack in the kernel, the command line, the table of files, the
regions and, without flag `0x100`, the pages that are its own. Shared ones aren't copied and don't count. Until 2026-12-28 it didn't ask, and 24,000 threads stopped the kernel. A bad address for the new thread's number is ignored, as on Linux; it left a program without threads that never ended.

**Open files.**
- The question is always whether there is a free number below the limit, not how many are open. Numbers above a limit that was lowered go on working.
- It is asked before anything happens. `open` with a full table neither makes a file nor empties one, `accept` answers at once and leaves the connection waiting, and `pipe` keeps no number when the second is missing.
- 33 and 292 to a number at or above the limit: 9. 72 with a start at or above it: 22. `poll` with more entries than the limit: 22. `select` looks at no more numbers than the table has.
- An open file is the kernel's memory: its number, and its whole path. `room_for` asks `mem::scarce` for that too (12)*, and makes the table long enough, before anything is made, emptied or taken. `scarce` says no at 12 MB.
  Programs can take all but 16 MB, and one that does may not keep the others from opening files: at 20 MB, tried first, it did. What an epoll watches is asked about in the same way.

**File size.** Only files count, also those without a name (319), not pipes, sockets and devices. A write that crosses the limit is short and says so. One that begins at or above it, and isn't empty, gets 25 and 27, also in the middle of
a longer file. The signal belongs to the answer of the whole call: `writev` whose first part fits answers with that part, without a signal. Making a file shorter always works. A length or a place below 0 (22), a folder (21) and a device (22) get their own errors, without a signal. The kernel's own error 27, for a file too long for AXIOM, comes without a signal.

**Memory** (9) is the sum of a program's regions, whatever they are for, but without the 8 MB of stack that `exec` sets aside*: Linux counts only what the stack has used. New memory over old counts once. What `mremap` makes larger has to be there and be one thing (14), or a program could name a longer piece than it has and pay only for the difference. `brk` answers with the old end.
`exec` of something that doesn't fit fails with 12 and the old program goes on*. The limit holds for one program, not for its children together, and not for files in `/tmp`.

**Memory that can be written** (2) is the part of it that is private and may be written to: not what is only reserved, only read, or shared, and not the stack from `exec`. It is asked in the same places, and in `mprotect` when something that couldn't
be written becomes writable, except in that stack: all of that counts before any of it changes*, where Linux may have changed a part. New memory in the place of something that was only reserved counts too*; Linux doesn't ask then, and a program gets past the limit that way.
`exec` of a program that is larger fails with 12 and the old one goes on*; Linux ends it with signal 11.
Added 2026-12-28 for 63: programs made with Go, and Node, reserve far more addresses than they use. With 9 at 512 MB `gh` and Node end at once, and with 2 at 200 MB both start. All four were tried inside AXIOM.
It stops mistakes, not attackers: what is made read-only after it was filled, shared memory, files in `/tmp` and other programs started for it don't count.

### Timers (222 to 226)

Create, set, read, overruns, delete, on clocks 0, 1 and 2. At most 32 for a process (error
11). `sigevent`, 64 bytes: value at 0, signal at 8, kind at 12 (0 signal, 1 nothing, 4 to one
thread, whose number is at 16). Rung from `task::alarms`. Reuse the arithmetic of
`wait::Timer`; don't write a third copy. `exec` deletes them; `fork` doesn't copy them.

### Who sent it

`Proc::sent` keeps, for each signal number, the last sender and the code: 0 for `kill`, -6
for 200 and 234, -2 for a timer, 1 for a child's 17. `deliver` writes code at 8, sender at 16,
user at 20, and the timer's value at 24. A fault keeps what it has now, plus code 1 or 2 for
signal 11 ("nothing there" or "not allowed").

## Stages

1. **Stop and continue, `wait4`, `waitid`, time used, and AXIOM's shell.** The shell belongs here: a program that sends itself 19, as `vi` does, would freeze it.
2. **The keyboard, the back group and `setpgid`.**
3. **Limits,** and the desktop still answers while a program starts others without end.
4. **Timers and who sent it.**

## Done when

- In BusyBox `ash` and in AXIOM's shell: `busybox sleep 100`, Control+Z, `jobs`, `bg`, `fg`, Control+C all do what they do
  on this computer. (`sleep` alone is built into `ash`, and nothing stops it, here either.)
- `time sleep 1` in BusyBox prints sensible numbers.
- A stopped program shows as `T` in `ps` and uses no processor time.
- While a program starts others without end, the desktop answers within a second, a new terminal runs a command, closing the culprit's terminal ends it, and AXIOM turns off.

## Tests

- New sample `jobs`, in a session and a pseudo-terminal of its own, run here and inside AXIOM and compared, as `terms` is: each waiting call over a
  stop, the one place of `report`, orphaned groups, the table above. Test `stopping_works_as_it_does_on_linux`.
- `who_may_use_a_terminal`: the other half of `jobs`, for stage 2. `control_z_stops_and_fg_goes_on` types into AXIOM's shell at a pseudo-terminal, `control_z_stops_a_program_in_a_window` with the
  keyboard on the desktop, and `control_z_ends_what_a_windows_program_reads` into a Windows program.
- `tests/outside/linux/timeout.expect` must still pass once GNU `timeout` finds real timers.
- `attack`: a stopped program killed through 62 and through 234; the parent of a stopped `vfork` child killed; one thread stopping while another
  waits in a call; `waitid` with a kernel address (14) and with options 0 (22). A kernel address for 97, 160 and 302;
  threads until there are no more, once with memory nearly full, where the count hides nothing; `clone` with a bad address for the number, and no program left over; a limit below what is in use, then
  `/dev/ptmx`; opening files when programs have all memory they can get; then folders with long paths, and epolls, until there is no more; `open` and `accept` after that, and nothing lost by it; one long text five thousand times in the list for `exec`; 302 on the watcher. Later 33 timers; a timer of `u64::MAX` seconds; a timer number of `u64::MAX`.
- `limits`, a sample as `jobs` is: `limits_work_as_they_do_on_linux`. It sets its own limits before it says anything, because the start values differ from computer to computer. Limit 6 is tried only inside AXIOM: Linux counts all a user's programs.
  `programs_and_threads_have_a_limit` also puts `limits` in the place of the first shell, because only the kernel gives the mark. `a_program_that_starts_others_without_end` with a desktop.
- Services: 19 to the watcher and to a service, then turning off, which must not take the 15 seconds.

## Open questions

- **Measuring time in the kernel apart.** Default: no; say so in `docs/STATUS.md`.
- **A stopped program whose window closes.** Default: `Desk::close` already sends 9. A pseudo-terminal sends 1 and 18 (04).

## Documents to write from

- Linux manual pages: `signal(7)`, `wait(2)`, `getrusage(2)`, `getrlimit(2)`,
  `timer_create(2)`, `sigaction(2)`, `credentials(7)`. POSIX, "General Terminal Interface".
