# 24. Stopping and continuing programs, and what they used

**Status:** Not built.
**Needs first:** nothing. 04 (pseudo-terminals) before `tmux` or a terminal window can use it.
**Needed by:** 25 (`fg`, `bg`, `jobs`).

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

## Out of scope

- `ptrace`-style stops.
- Priorities (140, 141) and choosing a processor. `run_all` treats all threads alike.
- Real-time signals that queue. Several of one number still arrive as one.
- The shell commands. Spec 25.

## Design

**A stopped process is skipped by the scheduler.** `Proc::stopped` holds the signal that
stopped it, and `run_all` passes over its threads. Parking each thread inside `sys::leave`
was turned down: threads waiting in system calls would need waking first, only to park again.

**Stopping happens when the signal is acted on, continuing when it is sent.** A stopped
program can't act on anything, so `signal_proc` itself must clear `stopped` for 18 and for 9.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/task.rs` | `Proc::{stopped, report, limits, used, kids_used, timers}`; `run_all`, `signal_proc`, `signal_group`, `deliverable`, `finish`, `alarms` |
| `system/kernel/src/sys.rs` | `leave`, `deliver`, `wait4`; arms 98, 97, 160, 302, 222 to 226, 247; `add_fd`, `clone` check limits |
| `system/kernel/src/fs.rs` | `write` checks the file size limit; `Open::read` on a console checks who is asking; `refresh_proc` shows `T` and `R` |
| `system/kernel/src/tty.rs` | `Tty::input` handles `cc[10]` |
| `system/kernel/src/desktop.rs` | Monitor shows "stopped" beside the name |

## Contracts

### Signals

| Signal | Default action |
|---|---|
| 19 | Stops. Can't be caught, blocked or ignored |
| 20, 21, 22 | Stop, if not caught or ignored. Dropped when the process group is orphaned: no member's parent is in another group of the same session |
| 18 | Continues, even when blocked or ignored; then the handler runs, if there is one |

Sending 18 removes waiting 19 to 22; sending any of those removes a waiting 18. Signal 9
continues a stopped process so that it can end. The parent gets 17 on a stop and on a
continue, unless its action for 17 has flag 1.

### `wait4` (61)

- Option 2 also reports stopped children: status `signal << 8 | 0x7F`. Option 8 also reports
  continued ones: `0xFFFF`. Each change is reported once (`Proc::report`). Option bits outside
  `0xE000_000B`: error 22.
- The last argument gets `rusage`, 144 bytes: two `{ seconds, microseconds }`, then 14 words,
  of which the first is the largest memory use in KB. The rest are 0. Time in the kernel isn't
  measured apart, so all of it counts as the program's own and the second time is 0.
- 98: 0 is the caller, -1 the children that were waited for, 1 the thread. Other: 22.
- `times` (100) fills all four words.

### `waitid` (247)

`(kind, id, info address, options, rusage address)`. Kinds: 0 all, 1 one process, 2 a group.
At least one of 4 (ended), 2 (stopped), 8 (continued), else 22. `0x01000000` leaves the child
to be waited for again; 1 doesn't wait and then answers 0 with `info` zeroed. `info` is 128
bytes: signal 17 at 0, code at 8 (1 ended, 2 killed, 5 stopped, 6 continued), child at 16,
user 0 at 20, status at 24.

### From the keyboard

- `cc[10]` with `ISIG` on sends 20 to the front group and prints `^Z`.
- Reading a console from a group that isn't in front sends that group 21 and starts the call
  again. If 21 is ignored or blocked, or the group is orphaned: error 5.
- Writing from the back is allowed unless the console's fourth flag word (`flags[3]`) has `0x100`; then
  the group gets 22.
- When the front group's last process ends, the group stays as it is; the shell sets it.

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

1. **Stop and continue, `wait4`, `waitid`, time used.**
2. **The keyboard and the back group.**
3. **Limits.**
4. **Timers and who sent it.**

## Done when

- In BusyBox `ash`: `sleep 100`, Control+Z, `jobs`, `bg`, `fg`, Control+C all do what they do
  on this computer.
- `time sleep 1` in BusyBox prints sensible numbers.
- A stopped program shows as `T` in `ps` and uses no processor time.

## Tests

- New sample `jobs`, run here and inside AXIOM and compared, as `waits` is. New test
  `stopping_works_as_it_does_on_linux`.
- `the_desktop_can_be_used_with_a_mouse`: type `sleep 100`, Control+Z, `echo back`.
- `tests/outside/linux/timeout.expect` must still pass once GNU `timeout` finds real timers.
- `attack`: `waitid` with a kernel address and options 0; `setrlimit` with a kernel address;
  33 timers; a timer of `u64::MAX` seconds; a timer number of `u64::MAX`; a process that stops
  itself and is then killed must be gone; a `vfork` child that stops must not leave the
  parent stuck once it is killed.

## Open questions

- **Measuring time in the kernel apart.** Default: no; say so in `docs/STATUS.md`.
- **A stopped program whose terminal closes.** Default: `Desk::close` already sends 9.

## Documents to write from

- Linux manual pages: `signal(7)`, `wait(2)`, `getrusage(2)`, `getrlimit(2)`,
  `timer_create(2)`, `sigaction(2)`, `credentials(7)`. POSIX, "General Terminal Interface".
