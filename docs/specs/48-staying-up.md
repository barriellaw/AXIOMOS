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
- The kernel's heap gives pages back.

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
| `system/kernel/src/mem.rs` | A reserve; who to stop when memory is out; empty pages of the heap go back |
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

### The heap gives pages back

`more_small` in `mem.rs` cuts a page into pieces of one size, and that page stays the heap's for good. After a program that opened 100,000 files, or a folder with a million names, the kernel keeps the
memory until it restarts. `docs/STATUS.md` names it, and stage 4's 1% can't be held with it: every rare peak stays. Large pieces (`free_large`) do go back already.

- **Each page has its own list of free pieces,** in place of one list for each size. Taking an empty page out of one long list would mean walking all of it, with interrupts off.
- **A side table** says for each page that is cut: size, first free piece, how many are free, and the page before and behind it among those of its size that have a free piece. 16 bytes: `{ head u16, free u16, size u16, zero u16, before u32, behind u32 }`, pages by their number, 0 for none. `head` is a piece's number and counts only while `free` isn't 0. `size` 0: not cut. The table is itself in pages, one for each MB of memory, never given back. `more_small` asks for that one too when it is the first page cut there, both before it borrows `HEAPS`; if the second is missing, the first goes back and it says false.
  The list of those pages, 8 bytes for each MB, has to lie in one piece: `mem::init` cuts it from a run, as it does for `USERS`, before the heap is first used.
- **`alloc`** takes from the first page in its size's list, and takes that page out of the list when it was the last free piece. **`dealloc`** puts the piece on its page's list, and the page at the front of its size's list if it wasn't in it. When all pieces of a page are free **and another page of that size is all free too** (its number is kept, one for each size), the page is taken out of the list and goes to `free_frame`. So one empty page of each size stays, 8 at most, and pieces that are taken and given back all the time don't cut a page each time. "Another page has a free piece" isn't enough: two pieces given back in the order they were taken would cut one in every round.
- **64's checks stay word for word:** both words of a free piece, `keys`, `is_free` before a piece is given and before it is taken back, both words wiped when it is given. Two are added. **`dealloc` looks at the side table first:** a page that isn't cut, or for another size, is `freed twice`, before the piece is read. Without that a piece given back twice would no longer be found once its page has gone: the words in it are somebody else's then. And what a link leads to must lie in the same page, else `damaged`. The link of a page's last piece is 0, as now.
  `mem::hurt` gets a case for each, and its `two` takes both pieces from one page and keeps a third of it, or it would write into a page that has gone back. The table has no check of its own. And a stale address in the kernel, which today leads to another small piece, can then lead into a program's page or a page table. Both go into 64's list of what isn't found, and into `docs/STATUS.md`, "What the kernel's own limits miss".
- `alloc_frame` can call `lazy::give_back`, which frees pages and never calls the heap: ask for the page **before** `HEAPS` is borrowed, as `more_small` does now.
- `Vec`s that only grow (`TASKS`, tables of files) aren't touched by this. Whether they matter is what stage 4 shows.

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
7. **The heap gives pages back.** It needs none of the others, and stage 4 is easier after it.

## Done when

- Every target above is met, or its line says by how much it is missed and why.
- The thirty days are done, and the diary is in `docs/STATUS.md` as a summary.

## Tests

- `memory_runs_out`: a program that takes everything is closed, by name; Notes, open beside it,
  keeps its text.
- `nothing_leaks`: start and end 10,000 programs, open and close 10,000 files, windows and
  sockets; free memory and `Rc` counts are as before.
- `the_heap_gives_pages_back`: 100,000 files made in `/tmp`, listed and deleted, five times: free memory afterwards is within 1 MB of what it was after the first time, and within 4 MB of what it was before. The same with 5,000 programs, one after the other. `the_kernel_limits_itself` passes with its messages unchanged.
- **The price:** `alloc` and `dealloc` for each size, a million times, before and after, in `docs/SPEED.md`; also two pieces given back in the order they were taken, with all other pages of that size full. 64's measurement is made again, and its limits hold for this stage by itself, against the commit before it: 3% for each kind of call, 5% for a program that only makes calls. If they don't, this stage isn't merged, and the numbers go here.
- `the_watchdog_bites`: `crash_on_purpose` with an endless loop.
- Failures on purpose: the disk answers errors, the card goes away, every hundredth `alloc_frame`
  says no.
- **On the reference PC, by hand. Not run yet.** The table, measured with a phone's slow-motion
  camera for keys and windows; the seven and the thirty days.

## Open questions

- Who does the thirty days? Default: the owner, once the seven days have passed, with a backup
  made every day by the other system until then.
- Swap to disk? Default: no; look again if the diary has more than two "closed because memory ran
  out". Then packing pages in memory is tried before a disk: it needs none. On a real PC with 8 GB
  that may never come; in QEMU's 1 GB two large apps are enough.

## Documents to write from

- `docs/STATUS.md`, "Known gaps".
- Intel Software Developer's Manual, volume 3, performance counters and non-maskable interrupts.
- Dan Luu, "Computer latency: 1977-2017", for how keys are measured.
