# 48. Speed and staying up

**Status:** Not built.
**Needs first:** nothing for stages 1 and 2; 37, 40, 41 for the full targets; 63 for services.

## Why

The longest AXIOM has run is a test. `docs/STATUS.md` says the kernel stops when it runs out of
memory, and that is a rule in `AGENTS.md`. There are no figures for how fast anything should be,
so nobody would notice a change that made it half as fast. A main OS runs for weeks.

## In scope

- Targets for speed, and a test that sees when one is missed.
- Long runs, on purpose, with damage and shortage.
- Surviving: out of memory, a crashed desktop, a device that fails.
- Knowing what happened afterwards.

## Out of scope

- Making each part fast: its own spec does that. Sending reports to anyone: 62. Who starts services
  and where their messages go: 63.

## Design

**Measure the same few things every night, on the same computer, and keep the numbers.** One slow
run says nothing; seven in a row do. Times on GitHub's computers vary too much, so there only
counts are compared (calls, page faults, wakes, bytes written), which don't.

**Failing small.** Where the kernel stops today, it should let go of one program. A kernel that
goes on after its own mistake was turned down: it could write damage to the disk. It stops, says
why, and starts again by itself.

## Where it goes

| File | Change |
|---|---|
| `tests/speed.rs` | **new**. The measurements; ignored in a normal `cargo test` |
| `tests/long.rs` | **new**. The long runs; ignored too |
| `docs/SPEED.md` | **new**. One line for each week, with commit and computer |
| `system/kernel/src/mem.rs` | A reserve; who to stop when memory is out |
| `system/kernel/src/main.rs` | Restart by itself after a crash; a watchdog |
| `system/kernel/src/desktop.rs` | `This program isn't answering` |
| `.github/workflows/nightly.yml` | **new**. The counts, and what may take longer |

## Contracts

### Targets on the reference PC

| What | At most |
|---|---|
| From the firmware's logo to the desktop | 8 s |
| A key press until its letter shows, half of all / 99 of 100 | 20 ms / 50 ms |
| Moving a window | 60 pictures a second, none longer than 33 ms |
| Notes opens | 0.3 s |
| Brave opens, second time | 2 s |
| Memory with an empty desktop | 400 MB |
| Copying a 10 GB file | Half the disk's own speed or better |
| Sleep to ready | 2 s |

### Memory runs out

1. The cache gives pages back (40). 2. 32 MB are kept for the kernel alone. 3. At 3% free, once:
   `Memory is almost full. The biggest are <a>, <b> and <c>.` with a button to close each. 4. At
   nothing free: the program that uses most and isn't the desktop, the window server, the sound or
   the sign-in is stopped: `<name> was closed because the computer ran out of memory. It was using
   <n> GB.` Never a message that blames it for something else (26, which until then closes the program that asks). 5. The kernel stops only if
   its own reserve is gone.

### A program or part hangs

- A window that takes no event for 5 seconds is greyed: `<name> isn't answering.` `Wait`, `Close
  it`. Closing keeps what it had on the disk.
- `/axiom/sound`, `network` and other services of AXIOM are started again by 63. After six ends in a
  row with less than a minute of running before each, one is left off with a message.
- **Watchdog:** if the tick stops for 10 seconds, the processor's own counter interrupt writes the
  kept message (37) and restarts.
- After a kernel crash: the message on the screen for 30 seconds or until a key (37), then a restart. Three starts in
  a row that crash before the desktop has been up for a minute: safe start (37).

## Stages

1. **Measuring:** counts in `cargo test`, times on one named computer. The first figures go in
   `docs/SPEED.md` before anything is made faster.
2. **Out of memory** lets go of one program.
3. **Windows that don't answer, services that start again, the watchdog.**
4. **A long run in QEMU:** 24 hours, every night another mix: files, programs starting and ending,
   network, windows. Memory at the end within 1% of what it was after the first hour.
5. **Seven days** on the reference PC, without a person.
6. **Thirty days of use** by a person, for gate 1. A diary: every annoyance is one line, and each
   gets a fix or a spec.

## Done when

- Every target above is met, or its line says by how much it is missed and why.
- The thirty days are done, and the diary is in `docs/STATUS.md` as a summary.

## Tests

- `memory_runs_out`: a program that takes everything is closed, by name; Notes, open beside it,
  keeps its text.
- `nothing_leaks`: start and end 10,000 programs, open and close 10,000 files, windows and
  sockets; free memory and `Rc` counts are as before.
- `the_watchdog_bites`: `crash_on_purpose` with an endless loop.
- Failures on purpose: the disk answers errors, the card goes away, every hundredth `alloc_frame`
  says no.
- **On the reference PC, by hand. Not run yet.** The table, measured with a phone's slow-motion
  camera for keys and windows; the seven and the thirty days.

## Open questions

- Who does the thirty days? Default: the owner, once the seven days have passed, with a backup
  made every day by the other system until then.
- Swap to disk? Default: no; look again if the diary has more than two "closed because memory ran
  out".

## Documents to write from

- `docs/STATUS.md`, "Known gaps".
- Intel Software Developer's Manual, volume 3, performance counters and non-maskable interrupts.
- Dan Luu, "Computer latency: 1977-2017", for how keys are measured.
