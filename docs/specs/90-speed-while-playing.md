# 90. Speed while playing

**Status:** Not built.
**Needs first:** nothing for stages 1 and 3; 88 (stage 1) for stage 2; 41 for stage 4.
**Needed by:** 85 and 86 (their last stages), 89, 91, 93.

## Why

Read in the code:

- `task::run_all` gives every thread one turn of 5 ticks, whoever it belongs to. A backup with four busy threads takes four fifths of
  the processor from a game with one.
- Between turns the kernel sleeps until the next tick (`arch::idle`), and `asleep` compares with that. A program that waits for 0.2 ms
  gets up to 1. At 144 pictures a second one picture has 6.9.
- `sys::futex` waits for one number. Wine and newer games wait for several at once (`futex_waitv`, 449): there is no arm for it.
- Windows' own ways of waiting (events, mutexes, semaphores, all or any of up to 64) are hard to build from futexes. Linux
  has `/dev/ntsync` for them, and Proton uses it when it is there. **Not confirmed** for which versions; 89 traces it.

## In scope

- Waking at the exact time. Waiting for many futexes. `/dev/ntsync`.
- The game in front gets the processor first, without starving anything else.
- Telling the kernel which program a window really belongs to, and holding and pausing games: the call `PLAY`.

## Out of scope

- Running on several processors at all: 41. Real-time promises, which 41 also refuses.
- "Boosters" that close programs or change settings with no measured gain. Making the processor run faster than its
  maker allows.
- Cores of two kinds in one processor. 41 leaves it out; stage 4 here takes the simplest useful step.

## Design

**Order, not power.** The game's threads come between everybody else's. Nothing is stopped or slowed on purpose, and the rest keeps at
least a tenth, so that sound, the network and a download go on.

**In front is what counts, not a list of games.** A list is always out of date. What fills the whole screen (87) or was started from
the game page (91) is a game while it is in front; everything else in front gets half of the same favour.

**`/dev/ntsync` in the kernel,** because the point of it is to change several things in one step that nothing can
get between. That is easy here: there is one kernel, and one thread in it at a time. When 41 lets more in, the objects
share one lock.

## Where it goes

| File | Change |
|---|---|
| `system/kernel/src/arch.rs` | The one timer is set for the next tick or the next due time, whichever is earlier |
| `system/kernel/src/task.rs` | `run_all` by order; `Task::futexes`, `Task::due` |
| `system/kernel/src/sys.rs` | 449, `sched_setscheduler` and its kin (142 to 148), `0xA024` `PLAY` |
| `system/kernel/src/ntsync.rs` | **new**. The objects and their rules. No kernel types; tested on the host |
| `system/kernel/src/fs.rs` | `Dev::Ntsync`; `What::Nt` |
| `system/kernel/src/desktop.rs` | Monitor marks what is played. `front_family()` is 88's |
| `system/userland/src/lib.rs` | Nothing: `PLAY` is 88's |
| `system/userland/src/bin/xserver/main.rs` | Nothing for stages 1 to 3: op 1 is 88's |
| `system/userland/src/bin/turns.rs` | **new**, for tests. Threads that work, wait and write down how late they woke |
| `tests/ntsync.rs` | **new**. The rules against a simple model, without QEMU |

## Contracts

### Waking on time

- **A processor has one such timer,** and today it runs by itself 1,000 times a second as the tick (`arch.rs`, vector 32). From now on it is set each time (TSC deadline, else one shot of the local APIC)
  for the earlier of the next tick and the next due time, not for less than 50 microseconds. The kernel keeps when the next tick is due, so ticks don't drift. **Only a real tick** calls `ps2::poll` and counts towards a turn;
  the other kind ends `idle` and, from stage 2 on,
  another family's turn when a thread of the family in front is due. 43 later leaves ticks out on a battery.
- `run_all` answers the earliest due time. `wake_at` holds it only for plain sleeping. Waits that also watch files (`poll`, `select`, `epoll_wait`, `WIN_EVENT`) call `task::block()` and keep their end in a variable; they write it into
  `Task::due`, **new**, which sets the timer and never keeps the thread from its turn. `wake_at` would: `asleep()` would skip it when a file becomes ready. It is cleared whenever the wait ends,
  also by a signal. Timers read as files, `Proc::alarm` and `Proc::next` (24) count too. The second number in `next` is time that the program used, not a time on the clock: while it runs, that time comes at the earliest when it has used what is missing.
- **Only times still ahead count.** `Timer::at` stays where it is until the firing is read (`wait.rs`): a timer that has fired and wasn't read counts with its next firing, or not at all if it has none. Else
  one forgotten timer would wake the processor every 50 microseconds for good.
- A thread may be late by 100 microseconds when nothing else runs. A busy loop in the kernel to get there is not allowed.

### `futex_waitv` (449)

`(list, count, flags, until, clock)`. Up to 128 entries of 24 bytes: `val u64, uaddr u64, flags u32, reserved u32`. Entry flags: 2 (32
bits) must be set, 0x80 (private) may be; others, or `reserved` not 0: 22. `flags`: 0. `clock` 0 or 1.
Any number that has changed already: 11. It answers which one woke it. Too late: 110. All are looked up before any is waited for; after
waking, none is left behind. `futex_wake` counts a thread once, however many of its entries fit.

### `/dev/ntsync`

Character device, mode 666. All numbers and layouts are in `linux/ntsync.h`; on this PC in `/usr/src/linux-hwe-7.0-headers-*/include/uapi/linux/`.
Magic `'N'`: create semaphore 0x80, mutex 0x84, event 0x87; wait for any 0x82, for all 0x83; the rest act on an object.

- An opening of the device is a world of its own: objects of two openings in one wait: 22. Each object is an open file.
- Semaphore: count at most `max` (22); adding past it: 75. Mutex: owner 0 exactly when its count is 0 (22); given back by someone else:
  1. `MUTEX_KILL`: the next owner gets it with error 130, once.
- The same object twice, or also as `alert`: 22 for "all", allowed for "any". A mutex can be taken again by its owner, and its count rises. `MUTEX_KILL` with owner 0: 22; with someone who isn't the owner: 1.
- Waiting: at most 64 objects, and `alert`, an event that ends the wait with the number `count`. `owner` 0: 22. `timeout` is a time in
  nanoseconds, `u64::MAX` for none; flag 1 is the wall clock. Too late: 110.
- **For all:** nothing is taken until all can be, then all in one step. Any: the first in the list that is ready.
- Who waited longest gets it. A pulse wakes who waits now and leaves the event off.

### Turns

- `run_all` goes through two lists. First every thread of the family in front, then others. **The time of the others is added up by the clock, looking included, whatever `idle` says** (a thread that worked for 0.9 ms and then waits has it set too).
  Once they have used 1 ms since the front family's last turn, that family gets its turn again; then the others go on where they stopped.
- **`run_all` returns to `main` after at most 5 ms** and goes on next time where it stopped: keys, painting, the network and saving run only there. A pass that was cut off counts as busy, or `main`
  would sleep with threads not yet looked at.
- **The share is of time, not of turns:** when they want it, the others together get at least 10 ms of each 100, measured by the clock. A turn of theirs is 1 tick while a game plays.
- A game has the full favour. Another window in front: its threads come first, once for each round.
- `nice` (140, 141), `sched_setscheduler`: kept, told back truthfully, and used only among threads of the same family. No program can
  put itself before other families. Asking for real time (policies 1 and 2): error 1. Mesa asked on this PC and goes on without.
- `/axiom/xserver`, and the one program that mixes sound for all (10), if there is one, count as in front for at most 1 ms in each 10, by the clock. A program that merely opened sound gets nothing extra, or every program would.

### `PLAY(op, a, b)` (`0xA024`)

| Op | Does | Who may |
|---|---|---|
| 0 | Answers the family in front, plus `1 << 32` when it is playing | Anyone |
| 1 | Window `a` belongs to the program at the other end of the open socket `b`, a file number of the server's | `/axiom/xserver`, for its own windows (9). The kernel takes `peer_family` (88) from the socket, so a program can't lie about it, and it holds when that process has ended. Not a connected local socket: 9 |
| 2 | Hold the pointer in window `a` (`b` 1) or let go (0). Spec 88 | The window's program; 16 when it isn't in front |
| 3 | The caller's family is a game (`b` 1) or not (0) | Anyone, for itself |
| 4 | Family `a` pauses (`b` 1) or goes on (0). Spec 91 | `/axiom/games` |
| 5 | The caller begins a family of its own inside the one it was in; answers its number. Before `exec` of a game (91, 89's helper) | A process of `/axiom/games`, for itself |

Anyone else: 1. Another op: 22. "Playing" is a family that said op 3, or whose window fills the whole screen (87, `FRAMES` op 5), while in front. Until 87 is built: op 3 only.
**Who builds what:** 88, stage 1: `Proc::family`, `front_family()`, the arm for `0xA024`, op 1. 88, stage 2: op 2. This spec, stage 2: ops 0, 3 and 5. 91: op 4.
Who `/axiom/xserver` and `/axiom/games` are goes by the file itself that they were started from (`Proc::file`, 88), not by its path (89 says why). Until 52 is built, a program
that changes that file can pretend, as it can do everything else today.

## Stages

1. **Exact waking and `futex_waitv`.** Numbers before and after into `docs/STATUS.md`.
2. **Turns,** with `PLAY` ops 0, 3 and 5. **Waits until 88's stage 1 is in `dev`;** stage 3 can go before it. A made-up game beside four busy threads.
3. **`/dev/ntsync`.** `turns` makes every `ioctl` in AXIOM, and the answers are compared with the model. Wine's own tests of waiting come in 89, stage 4, when Wine runs.
4. **On several processors** (41): the game's threads stay where they were; other families' are moved off first; on processors
   with two kinds of core the game gets the fast ones. That needs which core is which (CPUID leaf 0x1A).

## Done when

- `turns` in front beside four busy threads of another family, with rounds like a game's (4 ms of work, then sleep until the next 16.7 ms): its slowest hundredth of rounds ends at most 1.7 ms later than alone; the busy ones
  still get a tenth of the time.
- 1,000 waits of 0.5 ms on an idle AXIOM: 99 in 100 end within 0.1 ms of the time.
- A file copied during a game arrives whole, and sound doesn't break.

## Tests

- `the_program_in_front_goes_first`, `waits_end_on_time`: with `turns`, in two Terminals
  opened through `desk_with`. Never through `inside`: a script is one family, which would be compared with itself. In QEMU without KVM the numbers mean nothing: `SKIPPED: exact times`.
- `tests/ntsync.rs`: 100,000 random orders with 8 made-up threads against a model that tries everything; no object is ever taken
  twice, and nobody waits for what is free.
- The same program with `futex_waitv` on Linux and in AXIOM gives the same answers.
- `attack`: 449 with 129 entries, a list across a page that isn't there, a kernel address in an entry; `ntsync` with 65 objects, an object
  of another opening, an object closed while someone waits for it; `PLAY` op 5 from a program that isn't `/axiom/games` (1; that program comes with 91 or 93, and whoever builds it first must see op 5 succeed from it); a timer that has fired and is never read: the processor still sleeps.
- `many_small_threads_dont_stop_a_game`, with `desk_with`: 1,000 threads that only look and wait, then 1,000 that work 0.5 ms and wait, in another family: the desktop still paints **and the game's rounds stay on time**.

## Open questions

- **Is a turn of 5 ms right for a game's own threads?** Default: yes. Measure 2 as well.
- **Should a game lose its favour when the person is on a battery?** Default: no; 43's plan sets the speed.

## Documents to write from

- `man 2 futex_waitv`, `man 7 sched`, "futex2" and "NT synchronization primitive driver" on docs.kernel.org.
- Microsoft's pages on `WaitForMultipleObjects`, `PulseEvent` and abandoned mutexes.
- Intel Software Developer's Manual, volume 3: local APIC timer, TSC deadline; volume 2: CPUID.
