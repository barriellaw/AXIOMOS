# 24. Stopping and continuing programs, and what they used

**Status:** Stage 1 built 2026-12-28 (`f72fae8`): stopping and going on, what a child used, and jobs in AXIOM's shell. Stage 2 built the same day (`51700eb`): Control+Z, the group in front, and
`setpgid`. What a review found: `a7878b3`. Stages 3 and 4 not started.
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
| `system/kernel/src/task.rs` | `Proc::{stopped, report, most, kids, execed}`, `Task::{cpu_ns, stops}`; `run_all`, `rest`, `signal_proc`, `signal_group`, `deliverable`, `finish`, `reap`, `alarms`; later `limits`, `timers`, `sent` |
| `system/kernel/src/sys.rs` | `leave`, `wait4`, the `vfork` loop, `ioctl`; arms 98, 100, 109, 200, 234, 247; later `deliver`, 97, 160, 302, 222 to 226; `add_fd`, `clone` check limits |
| `system/kernel/src/fs.rs` | `Open::read` and `write` on a console ask who is in front; `refresh_proc` shows `T` and `R`; later the file size limit |
| `system/kernel/src/tty.rs` | `Tty::input` handles `cc[10]` |
| `system/kernel/src/main.rs` | 18 after 15 for services; which program is the watcher |
| `system/kernel/src/desktop.rs` | Monitor shows "stopped" beside the name |
| `system/userland/src/bin/shell.rs` | Groups, `jobs`, `fg`, `bg` |
| `system/userland/src/bin/services/main.rs` | 18 after 15 |
| `system/userland/src/bin/winrun/kernel.rs`, `system/userland/src/bin/winrun/crt.rs` | Control+Z while a line is read; new groups |
| `system/userland/src/bin/jobs.rs` | **new**. Prints facts, for the comparison with Linux |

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

| Number | Limit | Start value | Enforced in | When reached |
|---|---|---|---|---|
| 1 | File size | none | `Open::write`, `truncate` | signal 25, error 27 |
| 3 | Stack | 8 MB | reported only | |
| 6 | Threads and processes | 4096 | `clone` | error 11 |
| 7 | Open files | 1024, at most 4096 (89 raises the most) | `add_fd`, 33, 292 | error 24 |
| 9 | Memory | none | `mmap`, `brk` | error 12 |

Others are stored and given back. A lower limit above the upper one is 22. Children inherit
limits and `exec` keeps them. 302 works on another process by number.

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
3. **Limits.**
4. **Timers and who sent it.**

## Done when

- In BusyBox `ash` and in AXIOM's shell: `busybox sleep 100`, Control+Z, `jobs`, `bg`, `fg`, Control+C all do what they do
  on this computer. (`sleep` alone is built into `ash`, and nothing stops it, here either.)
- `time sleep 1` in BusyBox prints sensible numbers.
- A stopped program shows as `T` in `ps` and uses no processor time.

## Tests

- New sample `jobs`, in a session and a pseudo-terminal of its own, run here and inside AXIOM and compared, as `terms` is: each waiting call over a
  stop, the one place of `report`, orphaned groups, the table above. New test `stopping_works_as_it_does_on_linux`.
- `who_may_use_a_terminal`: the other half of `jobs`, for stage 2. `control_z_stops_and_fg_goes_on` types into AXIOM's shell at a pseudo-terminal, `control_z_stops_a_program_in_a_window` with the
  keyboard on the desktop, and `control_z_ends_what_a_windows_program_reads` into a Windows program.
- `tests/outside/linux/timeout.expect` must still pass once GNU `timeout` finds real timers.
- `attack`: a stopped program killed through 62 and through 234; the parent of a stopped `vfork` child killed; one thread stopping while another
  waits in a call; `waitid` with a kernel address (14) and with options 0 (22). Later `setrlimit` with a kernel address;
  33 timers; a timer of `u64::MAX` seconds; a timer number of `u64::MAX`.
- Services: 19 to the watcher and to a service, then turning off, which must not take the 15 seconds.

## Open questions

- **Measuring time in the kernel apart.** Default: no; say so in `docs/STATUS.md`.
- **A stopped program whose window closes.** Default: `Desk::close` already sends 9. A pseudo-terminal sends 1 and 18 (04).

## Documents to write from

- Linux manual pages: `signal(7)`, `wait(2)`, `getrusage(2)`, `getrlimit(2)`,
  `timer_create(2)`, `sigaction(2)`, `credentials(7)`. POSIX, "General Terminal Interface".
