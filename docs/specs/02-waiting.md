# 02. Waiting for many things: epoll, timers, alarms

**Status:** Built 2026-12-26, stages 1 to 3 (`baf766f`, `d8b5e16`, `cd8fd47`). Stage 4, inotify, is not built.
Measurements are at the end.
**Needs first:** nothing.
**Needed by:** 03 (local sockets), 06 (networking), 07 (Linux windows).

## Why

Before this was built, `docs/STATUS.md` listed "No epoll". In `sys::call` (`system/kernel/src/sys.rs`):

- 213, 232, 233, 281, 291 (epoll), 283 (timerfd), 282 and 289 (signalfd), 253, 254, 294
  (inotify) and 222 (timers, since built with 24) sit in the "politely declined" arm and answer error 38.
- 36, 37, 38 (`getitimer`, `alarm`, `setitimer`), 286 and 287 (`timerfd_settime`,
  `timerfd_gettime`) and 441 (`epoll_pwait2`) are not known at all and log
  `asked for unknown system call`.

Programs that serve a network or a window almost all wait with epoll. Programs with a
time limit use `alarm`. `poll` (7) and `select` (23) exist, so older programs work.

## In scope

- epoll: create, add, change, remove, wait.
- timerfd: a timer that is read like a file.
- signalfd: signals read like a file.
- `alarm`, `setitimer`, `getitimer` for real time.
- Not giving a turn to a thread that is only sleeping (stage 3).

## Out of scope

- inotify (watching folders). Stage 4 sketches it; build it when a program asks.
- POSIX timers (222 to 226). They came later, with stage 4 of 24.
- Virtual and profiling timers (`setitimer` kinds 1 and 2). Answer error 22.

## Design

**Reuse the way `poll` already waits.** `sys::poll` loops: ask each open file
`readable()` / `writable()` / `hung_up()` (`fs::Open`), return if anything is ready, otherwise
`task::block()` and ask again. epoll is the same loop over a list the kernel keeps instead of
one the program passes each time. No wait queues are needed to be correct.

Turned down for now: real wait queues, where a waiting thread is skipped until something
wakes it. They are faster with many idle programs but touch every place that waits. Stage 3
takes the cheap half of that gain.

**New kinds of open file** go in `fs::What`, beside `Event`, which is how `eventfd` (284, 290)
is already done.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/wait.rs` | **new**: `Epoll`, `Item`, `Timer` and their logic |
| `system/kernel/src/fs.rs` | `What` gains `Epoll(Epoll)`, `Timer(Timer)`, `Signals(Cell<u64>)`. Arms in `Open::readable`, `writable` (never, for these three), `read`, `write` (error 22 where it makes no sense), and `Open::arrivals`. `sys::meta_open` already covers unknown kinds with its last arm |
| `system/kernel/src/sys.rs` | New arms in `call`. Remove the numbers from the declined arm. Add 36, 37, 38 |
| `system/kernel/src/task.rs` | `Proc` gains `alarm: Cell<(u64, u64)>` (when it fires in `arch::now_ns()` terms, and the repeat gap; 0 means off). New `pub fn alarms()` |
| `system/kernel/src/main.rs` | Call `task::alarms()` in the main loop before `task::run_all()` |
| `system/userland/src/bin/waits.rs` | **new** test program. `axiom_host::WAITS` says where it is. It is not on AXIOM's disk, because the menu lists every program there |

## Contracts

Numbers are Linux x86-64.

### epoll

| Number | Call | Arguments |
|---|---|---|
| 213 | `epoll_create(size)` | size must be above 0 |
| 291 | `epoll_create1(flags)` | `0o2000000` closes it on exec |
| 233 | `epoll_ctl(ep, op, fd, event)` | op 1 add, 2 remove, 3 change |
| 232 | `epoll_wait(ep, events, max, ms)` | ms -1 waits for ever |
| 281 | `epoll_pwait(ep, events, max, ms, mask, masksize)` | as 232 with a signal mask, set and put back the way arm 271 (`ppoll`) does |
| 441 | `epoll_pwait2(ep, events, max, timespec, mask, masksize)` | time limit through `sys::deadline` |

An event is 12 bytes, packed: `{ events u32, data u64 }`.

Event bits: `1` readable, `4` writable, `8` error, `0x10` hung up, `0x2000` other end stopped
writing, `1 << 30` one shot, `1 << 31` edge-triggered.

```rust
pub struct Epoll { pub items: RefCell<Vec<Item>> }
pub struct Item { fd: i32, file: Weak<Open>, want: u32, data: u64, seen: Option<(u64, u64)>, off: bool }
```

- Hold the file as a `Weak`. An item whose file is gone is dropped the next time the list is
  walked. That is how closing a file removes it, as on Linux. An item is known by its number and
  its file together: the number may be used again while a copy of the old file is still open.
- Ready bits for an item: `readable()` gives `1`, `writable()` gives `4`, `hung_up()` gives
  `0x10`, a pipe's write end that nobody reads any more gives `8`. `0x10` and `8` are reported
  even when not asked for. `poll` reports `8` too.
- Edge-triggered: every source counts what arrived and what room appeared (`Open::arrivals`). An
  item is reported when a count it cares about has moved since it was last reported, or it was
  never reported, and the file is ready now. Comparing ready bits with the last ones is not enough:
  data read and followed by more data between two waits would never be reported. Linux also reports
  a second write when the first was never read, and some programs wake themselves that way.
- One shot: after reporting, set `off`. A change (op 3) clears `off` and `seen`.
- Only `epoll_wait` uses up an edge or a one shot, and only for events it handed over. Asking
  whether an epoll is readable only looks.
- Reported items move to the end of the list, so that a small `max` starves nobody.
- The list is never borrowed across `task::block()`: another thread may change it meanwhile.
- Errors from `epoll_ctl`: 9 bad number, 22 `ep` is not an epoll or `fd == ep`, 17 already
  added, 2 not there, 28 above 4,096 items, 1 when `fd` is a plain file, a folder, `/dev/null`,
  `/dev/zero`, `/dev/full` or `/dev/urandom` (`/dev/random` is allowed, as on Linux). Op 2 never
  reads the event.
- `max` must be 1 to `i32::MAX / 12`, otherwise error 22. `events + max * 12` must lie below
  `USER_TOP`, otherwise error 14. The memory itself is checked with `mem::user_mut` after the wait,
  for the events there are, before any is used up.
- `masksize` must be 8 when a mask is given. Go gives none, with size 0.
- `Open::readable` for an `Epoll` is true when any item is ready. An epoll inside an epoll is
  allowed one level deep; deeper answers error 40. Both ends are checked: the one being added may
  not hold an epoll, and the one it is added to may not be inside another. Otherwise adding an empty
  one to the innermost, again and again, makes a chain that overflows the kernel's stack.

### timerfd

| Number | Call |
|---|---|
| 283 | `timerfd_create(clock, flags)`: clock 0 (wall) or 1 (since start); flags `0o4000` non-blocking, `0o2000000` close on exec |
| 286 | `timerfd_settime(fd, flags, new, old)`: flag 1 means `new.value` is a clock time, not a delay |
| 287 | `timerfd_gettime(fd, cur)` |

Layout, 32 bytes: `{ interval { s u64, ns u64 }, value { s u64, ns u64 } }`. A zero `value`
stops the timer.

Nanoseconds of 1,000,000,000 or more, or seconds below 0, answer 22. A clock time already past
fires at once. Missed firings are counted by division, never by a loop.

`pub struct Timer { at: Cell<u64>, every: Cell<u64>, wall: bool }`. Reading gives a `u64`
count of how many times it fired since the last read and waits when that is 0 (error 11 when
non-blocking). A read buffer under 8 bytes answers error 22. `readable()` is true when
`arch::now_ns() >= at` and `at != 0`.

### signalfd

| Number | Call |
|---|---|
| 282 | `signalfd(fd, mask, masksize)` |
| 289 | `signalfd4(fd, mask, masksize, flags)` |

`fd` -1 makes a new one; otherwise replace the mask of the one given. `masksize` must be 8.
Reading takes pending signals that are in the mask off `Task::pending` or `Proc::pending`, as many
as fit, and writes 128 bytes for each, all zero except the signal number as a `u32` at offset 0. `readable()`
is true when such a signal is pending. Signals 9 and 19 are removed from the mask silently.

### alarm and setitimer

| Number | Call | Answer |
|---|---|---|
| 37 | `alarm(seconds)` | Seconds left on the old alarm, to the nearest second but never 0 while one is set (9.3 gives 9, 0.3 gives 1). 0 seconds cancels |
| 38 | `setitimer(which, new, old)` | `which` must be 0 and microseconds below 1,000,000, else error 22 |
| 36 | `getitimer(which, cur)` | |

Layout, 32 bytes: `{ interval { s u64, us u64 }, value { s u64, us u64 } }`.

`task::alarms()` walks `task::procs()`; for each whose alarm time has passed it calls
`task::signal_proc(p, 14)` and sets the next time (`at + every`, or 0). It collects the list
first and takes no reference that lasts across the calls.

Linux keeps an alarm across `exec`, so `exec::exec` leaves `Proc::alarm` alone. A child does
not inherit it: `task::new_proc` starts it at `(0, 0)`.

## Stages

1. **alarm, setitimer, getitimer.** Sample prints `alarm ok` after catching signal 14.
2. **epoll, timerfd, signalfd.** Sample prints `epoll ok`, `timerfd ok`, `signalfd ok`.
3. **Sleeping threads get no turn.** `Task` gains `wake_at: Cell<u64>`, set and cleared by
   `task::doze`, which wraps `task::block()`. Used by `sys::sleep_until`, `pause`, `sigsuspend`,
   `poll` and `select` with nothing to watch, and futex waits, where `futex_wake` clears it.
   `task::run_all` skips a thread when `wake_at > arch::now_ns()`, it is not `killed`, and
   `deliverable()` is 0. A thread in `poll` waiting on a file, or in `0xA002` waiting for a window,
   must still get its turn.
4. **Later: inotify.** `What::Watch`, with `fs::notify(folder, what, name)` called from
   `sys::open` (create), `unlink`, `rename`, `mkdir` and `Open::write`. Until a program needs
   it, 253, 254 and 294 stay declined.

## Done when

- `/programs/waits` prints its four `ok` lines and exits 0.
- A perl one-liner using `alarm` prints the same inside AXIOM as on this computer.
- The `attack` steps below are refused.
- After stage 3, the Monitor shows a program that sleeps for ten seconds using no processor
  time while it sleeps.

## Tests

- `linux_windows_and_dos_programs_run`: run `/programs/waits`; assert the four lines.
- `everyday_linux_programs_agree_with_this_computer`: add to the perl script
  `$SIG{ALRM} = sub { print "rang\n" }; alarm 1; sleep 3; print "after\n";`
- `attack`, each expecting error 14 or 22 and no panic:
  - `epoll_wait` with `events` at a kernel address; with `max` so large that `max * 12` wraps.
  - `epoll_ctl` with the event at a kernel address.
  - `timerfd_settime` and `setitimer` with `new` and `old` at kernel addresses.
  - `signalfd` with the mask at a kernel address.
  - `read` on a timerfd into a kernel address.
  - A chain of epolls, each added to the last (error 40), and an epoll added to itself (22).
- A program that was not written for this: candidates are coreutils `timeout` (falls back to
  `alarm` when 222 is declined) and any Go program for Linux. Record in `docs/STATUS.md` which
  ran.

## Open questions

- **Wake order when several threads wait on one epoll.** Default: all see it ready; the first
  to read wins, the rest wait again. The exclusive flag (`1 << 28`) is accepted and ignored.
- **Wall-clock timers when the clock is set.** AXIOM has no call that sets the clock, so
  default: treat both clocks alike after converting once. 97 brings such calls, and says what becomes of timers then.

## Documents to write from

- Linux manual pages: `epoll(7)`, `epoll_ctl(2)`, `epoll_wait(2)`, `timerfd_create(2)`,
  `signalfd(2)`, `alarm(2)`, `setitimer(2)`.

## Measured

On the reference machine, 2026-12-26. Processor time a program's own clock shows for two threads
waiting ten seconds, one asleep and one waiting for the other:

| | Every thread gets a turn | Sleepers get none |
|---|---|---|
| With KVM | 19.5 ms | 0.01 ms |
| Without KVM | 166 ms | 0.18 ms |

`hello-linux`, which starts four threads, takes 30 ms either way.
